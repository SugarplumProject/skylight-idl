//! Reads the text of a recording.

use std::collections::BTreeMap;

use crate::diagnostic::Diagnostic;
use crate::source::Span;

/// A request, what the server answered, and the out-of-line memory of each by the index of its descriptor.
#[derive(Clone, Debug, Default)]
pub(super) struct RecordedCall {
    /// The name of the routine, or `None` for a message that the server sends by itself, such as a wakeup.
    pub(super) routine: Option<String>,
    pub(super) request: Vec<u8>,
    /// Whether the client named no port for a reply.
    pub(super) is_one_way: bool,
    pub(super) reply: Option<Vec<u8>>,
    pub(super) request_memory: BTreeMap<usize, Vec<u8>>,
    pub(super) reply_memory: BTreeMap<usize, Vec<u8>>,
}

/// Where the bytes go that follow a line.
#[derive(Clone, Copy)]
enum Target {
    Nowhere,
    Request(usize),
    Reply(usize),
    RequestMemory(usize, usize),
    ReplyMemory(usize, usize),
}

/// A line that starts a record, such as `12 req _XGetThing tid=1 size=36 remote=0x1c`.
struct Record<'t> {
    kind: &'t str,
    routine: Option<&'t str>,
    fields: &'t str,
}

impl<'t> Record<'t> {
    fn read(line: &'t str) -> Option<Self> {
        let (stamp, rest) = line.split_once(' ')?;
        if stamp.is_empty() || !stamp.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let (kind, rest) = rest.split_once(' ')?;
        if !["req", "rep", "ool", "send", "rool"].contains(&kind) {
            return None;
        }
        let named = rest
            .strip_prefix("_X")
            .and_then(|rest| rest.split_once(' '));
        Some(Self {
            kind,
            routine: named.map(|(routine, _)| routine),
            fields: named.map_or(rest, |(_, fields)| fields),
        })
    }

    fn field(&self, name: &str) -> Option<&'t str> {
        let mut fields = self.fields.split_ascii_whitespace();
        fields.find_map(|field| field.strip_prefix(name)?.strip_prefix('='))
    }
}

/// The bytes of a line such as `    10: 00 01 02  ...`, whose rest has them as text.
fn bytes(line: &str) -> Option<Vec<u8>> {
    let (offset, rest) = line.split_once(':')?;
    let digits = offset.trim_start();
    let is_hex = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_hexdigit());
    if digits.len() == offset.len() || !is_hex(digits) {
        return None;
    }
    let mut found = Vec::new();
    let mut rest = rest;
    while let Some(byte) = rest.strip_prefix(' ').and_then(|rest| rest.get(..2)) {
        if !is_hex(byte) {
            break;
        }
        found.push(u8::from_str_radix(byte, 16).ok()?);
        rest = &rest[3..];
    }
    (!found.is_empty()).then_some(found)
}

/// The calls of one recording, in order. A call's records are on one thread, before the next request on it.
pub(super) fn read_calls(text: &str) -> Result<Vec<RecordedCall>, Diagnostic> {
    let mut calls: Vec<RecordedCall> = Vec::new();
    let mut open: BTreeMap<&str, usize> = BTreeMap::new();
    let mut target = Target::Nowhere;
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        let span = Span::new(start, start + line.trim_end().len());
        start += line.len();
        let line = line.trim_end_matches(['\n', '\r']);
        if let Some(bytes) = bytes(line) {
            let into = match target {
                Target::Nowhere => None,
                Target::Request(call) => Some(&mut calls[call].request),
                Target::Reply(call) => calls[call].reply.as_mut(),
                Target::RequestMemory(call, index) => calls[call].request_memory.get_mut(&index),
                Target::ReplyMemory(call, index) => calls[call].reply_memory.get_mut(&index),
            };
            if let Some(into) = into {
                into.extend(bytes);
            }
            continue;
        }
        let Some(record) = Record::read(line) else {
            continue;
        };
        let needed = |name: &str| {
            let missing = || Diagnostic::error(span, format!("this has no `{name}`"));
            record.field(name).ok_or_else(missing)
        };
        let index = || {
            let index = needed("index")?;
            let error = |_| Diagnostic::error(span, format!("the index `{index}` is no number"));
            index.parse::<usize>().map_err(error)
        };
        target = Target::Nowhere;
        match record.kind {
            "req" => {
                let port = needed("remote")?;
                let digits = port.strip_prefix("0x").unwrap_or(port);
                let port = u64::from_str_radix(digits, 16).map_err(|_| {
                    Diagnostic::error(span, format!("the port `{port}` is no number"))
                })?;
                open.insert(needed("tid")?, calls.len());
                target = Target::Request(calls.len());
                calls.push(RecordedCall {
                    routine: record.routine.map(str::to_owned),
                    is_one_way: port == 0,
                    ..RecordedCall::default()
                });
                continue;
            }
            "send" => {
                target = Target::Request(calls.len());
                calls.push(RecordedCall {
                    is_one_way: true,
                    ..RecordedCall::default()
                });
                continue;
            }
            _ => {}
        }
        let call = record.field("tid").and_then(|thread| open.get(thread));
        let Some(&number) = call else { continue };
        let call = &mut calls[number];
        if call.routine.as_deref() != record.routine {
            continue;
        }
        match record.kind {
            "rep" if call.reply.is_none() => {
                call.reply = Some(Vec::new());
                target = Target::Reply(number);
            }
            "ool" => {
                let index = index()?;
                call.request_memory.insert(index, Vec::new());
                target = Target::RequestMemory(number, index);
            }
            "rool" => {
                let index = index()?;
                call.reply_memory.insert(index, Vec::new());
                target = Target::ReplyMemory(number, index);
            }
            _ => {}
        }
    }
    Ok(calls)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_with_bytes_ends_where_its_text_starts() {
        assert_eq!(bytes("    10: 00 ff 1a  ab "), Some(vec![0, 0xff, 0x1a]));
        assert_eq!(bytes("     0: 7f"), Some(vec![0x7f]));
        for other in [
            "10: 00",
            "     0  1  2  3",
            "    10: zz",
            "   zz: 00",
            "",
            "    10:",
        ] {
            assert_eq!(bytes(other), None, "{other}");
        }
    }

    #[test]
    fn a_reply_belongs_to_the_last_request_of_its_thread() {
        let text = "\
1 begin
2 req _XGetThing tid=1 remote=0x1c
         0: 01
2 req _XGetOther tid=2 remote=0x0
         0: 02
3 rep _XGetThing tid=1 retcode=0
         0: 03
        10: 04
3 rool _XGetThing tid=1 index=1
         0: 05
4 rep _XGetThing tid=1 retcode=0
         0: 06
5 rep _XGetThing tid=2 retcode=0
         0: 07
6 ool _XGetOther tid=2 index=0
         0: 08
7 send tid=1 remote=0x5
         0: 09
";
        let calls = read_calls(text).unwrap();
        let [thing, other, sent] = &calls[..] else {
            panic!("{calls:?}");
        };
        assert_eq!(thing.routine.as_deref(), Some("GetThing"));
        assert_eq!((&thing.request[..], thing.is_one_way), (&[1][..], false));
        assert_eq!(thing.reply.as_deref(), Some(&[3, 4][..]));
        assert_eq!(thing.reply_memory, BTreeMap::from([(1, vec![5])]));
        assert_eq!((other.is_one_way, &other.reply), (true, &None));
        assert_eq!(other.request_memory, BTreeMap::from([(0, vec![8])]));
        assert_eq!((&sent.routine, &sent.request[..]), (&None, &[9][..]));
    }

    #[test]
    fn a_line_without_what_it_needs_is_an_error() {
        for (line, wanted) in [
            ("1 req _XGetThing tid=1", "this has no `remote`"),
            ("1 req _XGetThing remote=0x1", "this has no `tid`"),
            (
                "1 req _XGetThing tid=1 remote=x",
                "the port `x` is no number",
            ),
            (
                "1 req _XA tid=1 remote=0\n2 ool _XA tid=1 index=x",
                "the index `x` is no number",
            ),
        ] {
            assert_eq!(read_calls(line).unwrap_err().message, wanted);
        }
    }
}

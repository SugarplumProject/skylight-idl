//! Routines: what comes back, their errors, what the conditions of their facts name, and the comparison with the table (C7).

use std::collections::BTreeMap;

use super::Checker;
use crate::ast::{Answer, Common, Condition, ErrorStatus, List, Path, Routine, RoutineBlock};
use crate::definitions::{Row, Status, Way};
use crate::diagnostic::Diagnostic;
use crate::layout::{Message, Role, Types};
use crate::source::Span;
use crate::words::{AttributeWord, Keyword};

/// The layouts of both messages. A reply that is not sent has none, and one that can't be laid out has an error.
struct Messages<'a> {
    request: Option<Message<'a>>,
    reply: Option<Message<'a>>,
    has_error: bool,
}

impl<'a> Messages<'a> {
    /// Whether there is such a field, or such a field in a struct. With `reply.` in front it is the one of the reply.
    fn has(&self, types: &Types<'a>, path: &Path) -> bool {
        let is_in = |message: &Option<Message<'a>>, path: &str| {
            let mut words = path.split('.');
            let name = words.next().unwrap_or_default();
            let mut fields = message.iter().flat_map(Message::fields);
            let Some((_, field)) = fields.find(|(part, _)| part.name == name) else {
                return false;
            };
            // A port has nothing in it that a path could name.
            let mut items = field.items();
            words.all(|word| {
                items = items.take().and_then(|items| types.field_of(&items, word));
                items.is_some()
            })
        };
        match path.value.split_once('.') {
            Some(("request", rest)) => is_in(&self.request, rest),
            Some(("reply", rest)) => is_in(&self.reply, rest),
            _ => is_in(&self.request, &path.value) || is_in(&self.reply, &path.value),
        }
    }
}

impl<'a> Checker<'a> {
    pub(super) fn of_routine(&self, routine: &'a Routine) -> Vec<Diagnostic> {
        let mut found = Vec::new();
        self.no_reply(routine, &mut found);
        self.errors(routine, &mut found);
        let wrong = Way::ALL.map(|way| self.message_fields(routine, way, &mut found));
        let wrong = wrong.concat();
        let mut lay_out = |way| {
            let message = self.layouts.message(routine, way);
            message.map_err(|error| found.extend(Self::not_said_yet(error, &wrong)))
        };
        let (request, reply) = (lay_out(Way::Request), lay_out(Way::Reply));
        let messages = Messages {
            has_error: request.is_err() || reply.is_err(),
            request: request.unwrap_or_default(),
            reply: reply.unwrap_or_default(),
        };
        self.conditions(routine, &messages, &mut found);
        self.compare_with_table(routine, &messages, &mut found);
        self.rules(routine, &mut found);
        self.texts(routine.texts(), &mut found);
        found
    }

    /// If all recordings were counted and none has the routine, they can't say that there is no reply.
    fn no_reply(&self, routine: &Routine, found: &mut Vec<Diagnostic>) {
        let Some(answer) = &routine.answer else {
            return;
        };
        let definitions = self.definitions();
        let name = &routine.name.value;
        let is_counted = definitions.counted(name).count() == definitions.recordings.content.len();
        let is_recorded = definitions.samples(name).next().is_some();
        if matches!(answer.value, Answer::None(None)) && is_counted && !is_recorded {
            let word = Keyword::None;
            let message = format!("no evidence: no recording has it, so write `-> #[…] {word}`");
            found.push(Diagnostic::error(answer.span, message));
        }
    }

    /// Of several errors with one code, one is that of the recordings.
    fn errors(&self, routine: &Routine, found: &mut Vec<Diagnostic>) {
        let mut by_code: BTreeMap<i128, Vec<&ErrorStatus>> = BTreeMap::new();
        for error in routine.errors().into_iter().flat_map(List::values) {
            by_code.entry(error.code.value).or_default().push(error);
        }
        for (code, errors) in by_code {
            let is_marked = |error: &&&ErrorStatus| {
                let attributes = &error.front.attributes;
                attributes.has(AttributeWord::InRecordings)
            };
            let marked = errors.iter().filter(is_marked).count();
            let mut refused = self
                .definitions()
                .refused(&routine.name.value, Status(code));
            if marked > 1 || marked == 0 && errors.len() > 1 && refused.next().is_some() {
                let message = format!(
                    "several errors have the code {code}, and one needs `{}`: the one that the \
                     recordings have",
                    AttributeWord::InRecordings
                );
                let place = errors
                    .last()
                    .map_or(routine.name.span, |error| error.code.span);
                found.push(Diagnostic::error(place, message));
            }
        }
    }

    /// The conditions of a fact are about fields that are there, in recordings that have the routine.
    fn conditions(&self, routine: &Routine, messages: &Messages<'a>, found: &mut Vec<Diagnostic>) {
        let samples: Vec<_> = self
            .definitions()
            .samples(&routine.name.value)
            .map(|(recording, _)| recording)
            .collect();
        let lists = routine.facts().filter_map(|fact| fact.holds.as_ref());
        for condition in lists.flat_map(List::values) {
            let Condition {
                when,
                then,
                recording,
                ..
            } = condition;
            for property in when.iter().chain(then) {
                let path = &property.path;
                if !messages.has_error && !messages.has(&self.layouts.types, path) {
                    let message = format!("`{}` names no field", path.value);
                    found.push(Diagnostic::error(path.span, message));
                }
            }
            if let Some(recording) = recording
                && !samples.is_empty()
                && !samples.contains(&recording.value.as_str())
            {
                let message = format!("`{}` has no samples of this routine", recording.value);
                found.push(Diagnostic::error(recording.span, message));
            }
        }
    }

    fn compare_with_table(
        &self,
        routine: &Routine,
        messages: &Messages<'_>,
        found: &mut Vec<Diagnostic>,
    ) {
        let name = &routine.name;
        let Some(row) = self.table.rows.get(&name.value) else {
            found.push(Diagnostic::error(
                name.span,
                "the table has no such routine",
            ));
            return;
        };
        if i128::from(row.id) != routine.id.value {
            let message = format!("the table has the id {}, not {}", row.id, routine.id.value);
            found.push(Diagnostic::error(routine.id.span, message));
        }
        let Row {
            least,
            most,
            most_reply,
            ..
        } = *row;
        let mut compare = |way: Way, which: &str, size: u64, wanted: Option<u64>| {
            let message = match wanted {
                Some(wanted) if wanted == size => return,
                Some(wanted) => {
                    format!("the {way} is {size} bytes at {which}, and the table has {wanted}")
                }
                None => format!("the table does not know the size of the {way} at {which}"),
            };
            found.push(Diagnostic::error(way_place(routine, way), message));
        };
        if let Some(request) = &messages.request {
            compare(Way::Request, "least", request.least, least);
            compare(Way::Request, "most", request.most, most);
        }
        if let Some(reply) = &messages.reply {
            compare(Way::Reply, "most", reply.most, Some(most_reply));
        }
        if let Some(request) = &messages.request {
            let mut parts = request.parts.iter();
            let has_descriptors = parts.any(|part| part.role == Role::DescriptorCount);
            if has_descriptors != (row.is_complex == Some(true)) {
                let message =
                    "the table says something else about whether the request has memory or ports";
                let place = way_place(routine, Way::Request);
                found.push(Diagnostic::error(place, message));
            }
        }
    }
}

/// The word that starts the fields of a message, or the name of a routine without them.
fn way_place(routine: &Routine, way: Way) -> Span {
    let blocks = routine.blocks.iter().flat_map(List::values);
    let mut words = blocks.map(RoutineBlock::word);
    let word = words.find(|(word, _)| word.to_string() == way.to_string());
    word.map_or(routine.name.span, |(_, span)| span)
}

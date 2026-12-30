//! `count` and `verify` with recordings. Those are made up too: they have the calls of the examples in `tests/data`.

use std::fmt::Write;
use std::fs;

use skylight_idl::definitions::{Bytes, Vector};
use skylight_idl::folder::load;

use crate::everything::copy;
use crate::folder::{Folder, short};

const COUNTED: &str = include_str!("counted.toml");
const BOTH: [&str; 2] = ["rec-a", "rec-b/ws-dtrace.txt"];
const FINE: &str = "verify: ok, 9 routines\n";

/// The names that ports had, and the addresses of memory: an example has 0 in place of them.
fn with_names(message: &[u8]) -> Vec<u8> {
    let mut message = message.to_vec();
    message[8] = 0x1c;
    message[12] = 0xaa;
    // The only message with a descriptor has one.
    if message[3] == 0x80 && message.len() > 36 {
        message[29] = 0x70;
    }
    message
}

fn dump(bytes: &[u8]) -> String {
    let mut text = String::from(
        "             0  1  2  3  4  5  6  7  8  9  a  b  c  d  e  f  0123456789abcdef\n",
    );
    for (row, line) in bytes.chunks(16).enumerate() {
        let hex: String = line.iter().map(|byte| format!(" {byte:02x}")).collect();
        writeln!(text, "{:>10x}:{hex:<48}  ab 12 \"text\"", 16 * row).unwrap();
    }
    text
}

/// The records of one call. `whole` is the memory that an example has only the start of.
fn records(routine: &str, vector: &Vector, whole: &[Bytes]) -> String {
    let mut text = String::new();
    if let Some(Bytes(message)) = &vector.message {
        write!(
            text,
            "9 send tid=2 id=0 size=24\n{}",
            dump(&with_names(message))
        )
        .unwrap();
        return text;
    }
    let Bytes(request) = vector.request.as_ref().unwrap();
    // A client asks for a reply with a right in the first byte.
    let port = if request[0] == 0x12 { "0x1c" } else { "0x0" };
    let head = |kind| format!("9 {kind} _X{routine} tid=1");
    write!(
        text,
        "{} remote={port}\n{}",
        head("req"),
        dump(&with_names(request))
    )
    .unwrap();
    let is_cut = vector.cut == Some(true);
    let memory = if is_cut {
        whole
    } else {
        &vector.request_memory
    };
    for Bytes(memory) in memory {
        write!(text, "{} index=0\n{}", head("ool"), dump(memory)).unwrap();
    }
    let refused = vector.status.is_some().then(|| {
        let mut reply = [0; 36];
        (reply[0], reply[4]) = (0x12, 36);
        reply[32..].copy_from_slice(&1000_i32.to_le_bytes());
        reply.to_vec()
    });
    let reply = vector.reply.as_ref().map(|Bytes(reply)| reply.clone());
    if let Some(reply) = reply.or(refused) {
        write!(
            text,
            "{} retcode=0\n{}",
            head("rep"),
            dump(&with_names(&reply))
        )
        .unwrap();
    }
    for Bytes(memory) in &vector.reply_memory {
        write!(text, "{} index=0\n{}", head("rool"), dump(memory)).unwrap();
    }
    text
}

/// The definitions with a recording of each run that they name, and with its counts.
fn recorded(name: &str) -> Folder {
    let folder = copy(name);
    let loaded = load(&folder.0.join("definitions"), None).expect("the definitions");
    let (mut first, mut second) = ("1 begin\n".to_owned(), "1 begin\n".to_owned());
    for (routine, document) in &loaded.definitions.vectors {
        let vectors = &document.content;
        for vector in vectors {
            let Some(run) = &vector.recording else {
                continue;
            };
            let records = records(routine, vector, &vectors[0].request_memory);
            let run = if run.get_ref() == "rec-a" {
                &mut first
            } else {
                &mut second
            };
            *run += &records;
            if routine == "GetThing" {
                second += &records;
            }
        }
    }
    for (run, text) in [("rec-a", first), ("rec-b", second)] {
        fs::create_dir(folder.0.join(run)).expect("a new folder");
        fs::write(folder.0.join(run).join("ws-dtrace.txt"), text).expect("a recording");
    }
    fs::write(folder.0.join("definitions/counts/one.toml"), COUNTED).expect("the counts");
    folder
}

impl Folder {
    fn with(&self, command: &str, runs: &[&str]) -> (bool, String, String) {
        self.run(&[&[command, "definitions"], runs].concat(), "")
    }

    /// The errors of `verify`.
    #[track_caller]
    fn wrong(&self) -> String {
        let (is_fine, output, errors) = self.with("verify", &BOTH);
        assert!(!is_fine && output.is_empty(), "{output}");
        short(&errors).join("\n")
    }
}

#[test]
fn true_counts_pass() {
    let folder = recorded("true_counts");
    assert_eq!(folder.with("verify", &BOTH), crate::folder::done(FINE));
}

#[test]
fn the_counts_are_written() {
    let folder = recorded("written_counts");
    let path = "definitions/counts/one.toml";
    fs::write(folder.0.join(path), "").unwrap();
    assert!(
        folder
            .wrong()
            .contains("error: not counted yet: DrawArea, SetArea, GetBoard, GetEvents, ")
    );
    fs::remove_file(folder.0.join(path)).unwrap();
    assert!(folder.wrong().contains("error: not counted yet: one"));
    // A second run changes nothing.
    for _ in 0..2 {
        let wanted = format!("wrote {path}\n{FINE}");
        assert_eq!(folder.with("count", &BOTH), crate::folder::done(&wanted));
        assert_eq!(folder.read(path), COUNTED);
    }
}

#[test]
fn wrong_counts_do_not_pass() {
    let folder = recorded("wrong_counts");
    let path = "definitions/counts/one.toml";
    folder.replace(path, "refused = { 1000 = 1 }\n", "");
    folder.replace(
        path,
        "mode = { values = [[1, 2]] }",
        "mode = { values = [[1, 3]] }",
    );
    folder.replace(
        path,
        "samples = 1\nsizes = [52]",
        "samples = 2\nsizes = [48, 52]",
    );
    let errors = folder.wrong();
    for wanted in [
        "error: GetName: `refused` is {1000: 1}, and this file has {}",
        "error: GetThing: reply `mode` is 1 (2), and this file has 1 (3)",
        "error: DrawArea: `samples` is 1, and this file has 2",
        "error: DrawArea: `sizes` is [52], and this file has [48, 52]",
    ] {
        assert!(errors.contains(wanted), "{errors}");
    }
    assert_eq!(
        errors.matches("--> definitions/counts/one.toml:").count(),
        4
    );
}

#[test]
fn wrong_definitions_do_not_pass() {
    let folder = recorded("wrong_definitions");
    let routine = |name| format!("definitions/routines/things/{name}.sky");
    folder.replace(&routine("GetThing"), "count 2", "count 3");
    folder.replace(&routine("SetName"), "-> #[tested] none", "-> status");
    folder.replace(
        "definitions/routines/drawing/SetArea.sky",
        "-> status",
        "-> none",
    );
    folder.replace("definitions/vectors/GetThing.toml", "01aaaaaa", "01000000");
    folder.replace("definitions/vectors/Wakeup.toml", "18000000", "19000000");
    // The memory of an example that is cut has to start like the one in the recording.
    let cut = "request_memory = [\"\"\"\n62706c69 73743030\n";
    folder.replace(
        "definitions/vectors/SetName.toml",
        cut,
        &cut.replace("30\n", "31\n"),
    );
    let errors = folder.wrong();
    for wanted in [
        "error: 2 of 2 samples fit this, and not 3 of them",
        "error: some of the samples ask for no reply",
        "error: some of the samples ask for a reply",
        "error: `seven`: rec-a has no such call",
        "error: `wakeup`: rec-b has no such call",
        "error: `cut`: rec-a has no such call",
    ] {
        assert_eq!(errors.matches(wanted).count(), 1, "{wanted}\n{errors}");
    }
}

#[test]
fn a_sample_that_does_not_fit_a_condition_is_told() {
    let folder = recorded("other_sample");
    let path = "definitions/routines/things/GetThing.sky";
    folder.replace(path, "{ mode: 1 } count 2", "{ reply.mode: 2 } count 2");
    let errors = folder.wrong();
    assert!(errors.contains("error: 0 of 2 samples fit this, and not 2 of them"));
    folder.replace(path, "reply.mode", "request.mode");
    assert!(
        folder
            .wrong()
            .contains("error: `request.mode` names no field")
    );
    folder.replace(path, "request.mode: 2 }", "mode: 1 }");
    let result = folder.with("verify", &BOTH);
    assert!(result.0, "{}", result.2);
}

#[test]
fn memory_that_was_not_saved_does_not_count() {
    let folder = recorded("not_saved");
    let routine = "definitions/routines/things/GetPoints.sky";
    folder.replace(routine, "#[recorded] points", "#[recorded, tally] points");
    let path = "definitions/counts/one.toml";
    let counted = "[GetPoints.reply]\npoints = { values = [[[[1, 2], [3, -1]], 1]] }\n";
    folder.replace(path, "[GetPoints.reply]\n", counted);
    assert!(folder.with("verify", &BOTH).0);
    let trace = "rec-a/ws-dtrace.txt";
    folder.replace(trace, "9 rool _XGetPoints", "9 rool _XGetOther");
    let errors = folder.wrong();
    // The example has the memory, and the recording does not.
    assert_eq!(errors.matches("error").count(), 2, "{errors}");
    assert!(errors.contains("`two`: rec-a has no such call"));
    let error = "`points` is 1 not saved, and this file has [[1, 2], [3, -1]] (1)";
    assert!(errors.contains(error), "{errors}");
    assert!(folder.with("count", &BOTH).1.starts_with("wrote"));
    assert!(
        folder
            .read(path)
            .contains("points = { values = [], not_saved = 1 }")
    );
}

#[test]
fn a_recording_needs_all_of_its_runs() {
    let folder = recorded("incomplete");
    let before = folder.read("definitions/counts/one.toml");
    for command in ["count", "verify"] {
        let (is_fine, _, errors) = folder.with(command, &["rec-a"]);
        assert!(!is_fine);
        assert_eq!(short(&errors), ["error: `one` needs all of rec-a, rec-b"]);
    }
    assert_eq!(folder.read("definitions/counts/one.toml"), before);
}

#[test]
fn a_recording_that_nothing_names_is_an_error() {
    let folder = recorded("unknown_run");
    fs::rename(folder.0.join("rec-b"), folder.0.join("rec-c")).unwrap();
    let (_, _, errors) = folder.with("verify", &["rec-a", "rec-c", "rec-d"]);
    let errors = short(&errors).join("\n");
    assert!(
        errors.contains("error: `recordings.toml` has no file `rec-c`"),
        "{errors}"
    );
    assert!(errors.contains("error: can't read this: "), "{errors}");
}

#[test]
fn the_other_recordings_are_compared_after_a_problem() {
    let folder = recorded("one_of_two");
    let recordings = "definitions/recordings.toml";
    let text = folder.read(recordings);
    let second = text.replace("[one]", "[two]").replace("rec-", "other-");
    fs::write(folder.0.join(recordings), format!("{text}\n{second}")).unwrap();
    let path = "definitions/counts/one.toml";
    folder.replace(
        path,
        "mode = { values = [[1, 2]] }",
        "mode = { values = [[\"1\", 2]] }",
    );
    let before = folder.read(path);
    let runs = ["other-a", BOTH[0], BOTH[1]];
    let (is_fine, output, errors) = folder.with("verify", &runs);
    assert!(!is_fine && output.is_empty(), "{output}");
    // Values are compared as what they are: a text is no number.
    for wanted in [
        "error: can't read this: ",
        "error: GetThing: reply `mode` is 1 (2), and this file has \"1\" (2)",
    ] {
        assert!(errors.contains(wanted), "{errors}");
    }
    // The counts are not written by halves.
    let (is_fine, output, _) = folder.with("count", &runs);
    assert!(!is_fine && output.is_empty(), "{output}");
    assert_eq!(folder.read(path), before);
    // If nothing else is wrong, it still fails.
    folder.replace(path, "\"1\"", "1");
    let (is_fine, output, errors) = folder.with("verify", &runs);
    assert!(!is_fine && output.is_empty(), "{output}");
    assert_eq!(errors.matches("error: ").count(), 1, "{errors}");
}

#[test]
fn a_call_with_another_layout_is_an_error() {
    let folder = recorded("other_layout");
    let path = "definitions/routines/things/GetThing.sky";
    folder.replace(
        path,
        "thing: ThingId,",
        "thing: ThingId,\n        #[recorded, unknown] _: u32,",
    );
    let errors = folder.wrong();
    assert!(
        errors.contains("error: can't read a call in `rec-a`: "),
        "{errors}"
    );
    // Once for the routine, and not for each of its calls.
    assert_eq!(errors.matches("error").count(), 1, "{errors}");
}

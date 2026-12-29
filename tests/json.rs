//! Tests of the JSON output (section 13 of the specification). They go with it, in SugarplumProject/sugarplum#225.

use serde_json::{Value, json};
use skylight_idl::ast::Content;
use skylight_idl::json::data;
use skylight_idl::parser::parse;
use skylight_idl::source::Source;

fn read(text: &str) -> Value {
    let file = parse(&Source::new("test.sky", text)).expect("a definition");
    match &file.content.value {
        Content::Item(item) => data(item),
        Content::Version(_) => panic!("no definition"),
    }
}

/// Compares the data. A number keeps its spelling in it, so `24` and `24.0` are not the same (D2).
#[track_caller]
fn check(text: &str, wanted: &Value) {
    let found = read(text);
    assert_eq!(found, *wanted, "{found:#}");
}

#[test]
fn a_routine() {
    check(
        r#"
/// Moves a thing.
#[inferred]
routine MoveThing = 0x64 on service, session -> #[binary] none {
    request {
        /// The thing.
        #[recorded, hex = false, tally, max = 0x10, note = "Often 1."] thing: ThingId,
        /// Perhaps a flag.
        #[binary, unknown, hex] _: u32,
        #[binary, unknown] a: u8,
        #[tested, ignored] b: [u32; 6],
        #[header, tally = false] c: [ThingId],
        #[binary] d: Memory<[ThingId]>,
        #[binary] e: Memory<bytes>,
        #[binary] f: Port<MOVE_SEND>,
        #[binary] g: MemoryEntry<COPY_SEND>,
        #[binary] h: Semaphore<MAKE_SEND>,
        #[binary] i: SizeOf<c>,
        #[binary] j: CountOf<d>,
    }
    errors {
        /// It is gone.
        #[binary] 1000,
        /// It is new.
        #[recorded, in_recordings] 1000,
    }
    facts {
        #[recorded] "It moves." holds {
            { thing: 0x10, reply.x: 24.0 } => { b: -0.50, a: "x" } count 3,
            { thing: 24 } => { a: 1 } count 4 in "dock",
        },
        #[binary] "It has \"no\" status.",
    }
    rules {
        /// It waits.
        #[tested]
        client must not move_it_twice { "move it twice" }
        /// It is slow.
        #[tested]
        server should not stop { "stop" }
    }
    unknowns { "Why.", "When." }
}
"#,
        &json!({
            "id": 100,
            "port": ["service", "session"],
            "summary": "Moves a thing.",
            "summary_evidence": "inferred",
            "one_way": true,
            "one_way_evidence": "binary",
            "request": [
                {"name": "thing", "type": "ThingId", "meaning": "The thing.", "hex": false, "counted": true, "max": 16,
                 "note": "Often 1.", "evidence": "mac"},
                {"type": "u32", "unknown": "Perhaps a flag.", "hex": true, "evidence": "binary"},
                {"name": "a", "type": "u8", "unknown": "", "evidence": "binary"},
                {"name": "b", "type": "u32", "times": 6, "ignored": "", "evidence": "run"},
                {"name": "c", "type": "ThingId", "list": true, "counted": false, "evidence": "public"},
                {"name": "d", "type": "ThingId", "in": "memory", "list": true, "evidence": "binary"},
                {"name": "e", "type": "bytes", "in": "memory", "evidence": "binary"},
                {"name": "f", "type": "port", "in": "port", "right": "MOVE_SEND", "evidence": "binary"},
                {"name": "g", "type": "memory entry", "in": "port", "right": "COPY_SEND", "evidence": "binary"},
                {"name": "h", "type": "semaphore", "in": "port", "right": "MAKE_SEND", "evidence": "binary"},
                {"name": "i", "type": "u32", "size_of": "c", "evidence": "binary"},
                {"name": "j", "type": "u32", "count_of": "d", "evidence": "binary"},
            ],
            "error": [
                {"code": 1000, "when": "It is gone.", "evidence": "binary"},
                {"code": 1000, "when": "It is new.", "recorded": true, "evidence": "mac"},
            ],
            "fact": [
                {"text": "It moves.", "evidence": "mac", "holds": [
                    {"when": {"thing": 16, "reply.x": 24.0}, "then": {"b": number("-0.50"), "a": "x"}, "count": 3},
                    {"when": {"thing": 24}, "then": {"a": 1}, "count": 4, "in": "dock"},
                ]},
                {"text": "It has \"no\" status.", "evidence": "binary"},
            ],
            "rule": [{
                "id": "move-it-twice", "who": "client", "level": "MUST NOT", "text": "move it twice", "why": "It waits.",
                "evidence": "run",
            }, {
                "id": "stop", "who": "server", "level": "SHOULD NOT", "text": "stop", "why": "It is slow.", "evidence": "run",
            }],
            "unknown": [{"text": "Why."}, {"text": "When."}],
        }),
    );
}

/// A number with this spelling.
fn number(spelling: &str) -> Value {
    serde_json::from_str(spelling).expect("a number")
}

#[test]
fn how_strong_a_rule_is() {
    for level in ["must", "must not", "should", "should not", "may"] {
        let rule = format!("/// W.\n#[binary]\nserver {level} do_it {{ \"do it\" }}");
        let data = read(&format!(
            "/// A.\nroutine MoveThing = 1 on session -> none {{ rules {{ {rule} }} }}"
        ));
        assert_eq!(data["rule"][0]["level"], level.to_uppercase());
    }
}

#[test]
fn what_comes_back() {
    let routine = |rest: &str| read(&format!("/// A.\nroutine MoveThing = 1 on session{rest}"));
    assert_eq!(
        routine(" -> status;"),
        json!({"id": 1, "port": "session", "summary": "A.", "status_only": true})
    );
    assert_eq!(
        routine(" -> none;"),
        json!({"id": 1, "port": "session", "summary": "A.", "one_way": true})
    );
    assert_eq!(
        routine(" { reply { #[binary] a: f64 } }"),
        json!({
            "id": 1, "port": "session", "summary": "A.",
            "reply": [{"name": "a", "type": "f64", "evidence": "binary"}],
        })
    );
}

#[test]
fn types() {
    check(
        r#"
/// How it is.
#[header, hex, tally = false]
#[apple = "ThingMode", source = header, found_in = "Thing.h"]
enum ThingMode: i32 {
    /// On.
    #[header, apple = "kThingOn"] ON = 0x1,
    #[binary, unknown] _ = -2,
    #[binary] NAME = "a-b",
    /// Refused.
    #[binary] others,
    #[recorded]
    lifetime { after_end: "C.", ends_with: "B.", made_by: "A." }
    facts { #[binary] "A fact." }
}
"#,
        &json!({
            "kind": "enum", "wire": "i32", "summary": "How it is.", "evidence": "public", "hex": true, "counted": false,
            "apple": {"name": "ThingMode", "source": "public", "where": "Thing.h"},
            "value": [
                {"value": 1, "name": "ON", "apple": "kThingOn", "meaning": "On.", "evidence": "public"},
                {"value": -2, "unknown": "", "evidence": "binary"},
                {"value": "a-b", "name": "NAME", "evidence": "binary"},
            ],
            "other_values": "Refused.", "other_values_evidence": "binary",
            "life": {"made_by": "A.", "ends_with": "B.", "after": "C.", "evidence": "mac"},
            "fact": [{"text": "A fact.", "evidence": "binary"}],
        }),
    );
    check(
        "/// A.\n#[binary]\nflags Tags: u64 { #[binary] STICKY = 1 << 11 }",
        &json!({
            "kind": "flags", "wire": "u64", "summary": "A.", "evidence": "binary",
            "value": [{"bit": 11, "name": "STICKY", "evidence": "binary"}],
        }),
    );
    check(
        "/// A.\n#[binary]\nstruct Frame { #[binary] a: [f32; 2] }",
        &json!({
            "kind": "struct", "summary": "A.", "evidence": "binary",
            "field": [{"name": "a", "type": "f32", "times": 2, "evidence": "binary"}],
        }),
    );
    for (written, kind, wire) in [
        ("id ThingId: [u8; 0x10]", "id", "u8[16]"),
        ("quantity Time: u64", "number", "u64"),
        ("blob Data: [i32]", "bytes", "i32[]"),
        ("blob Data: bplist00", "bytes", "bplist00"),
    ] {
        check(
            &format!("/// A.\n#[binary]\n{written};"),
            &json!({"kind": kind, "wire": wire, "summary": "A.", "evidence": "binary"}),
        );
    }
}

/// `protospec.py export` copies these two tables as they are (D3).
#[test]
fn d3_the_order_of_the_keys() {
    let text = "/// A.\n#[binary, source = binary, found_in = \"W\", apple = \"N\"]\nid ThingId: u32 { #[binary] lifetime { \
                ends_with: \"B.\", after_end: \"C.\", made_by: \"A.\" } }";
    let data = read(text);
    let text = data.to_string();
    assert!(
        text.contains(r#""apple":{"name":"N","source":"binary","where":"W"}"#),
        "{text}"
    );
    let life = r#""life":{"made_by":"A.","ends_with":"B.","after":"C.","evidence":"binary"}"#;
    assert!(text.contains(life), "{text}");
}

#[test]
fn formats() {
    check(
        r#"
/// A record.
#[recorded]
record Thing from server, client {
    /// All of it.
    #[folded]
    layout "All" {
        #[recorded, events = "all", seen = "0", offset = 0x10] a: [Be<f32>; 2],
        /// B.
        #[recorded] b: Be<u32> = 56,
        #[recorded, bits(12..=15)] c {
            /// One.
            #[binary] 0x1,
        },
        #[recorded] d: ["Each"],
        #[recorded] _ = 67,
        #[recorded] e: SizeOf<f>,
        #[recorded] f: [u32],
    }
    layout "Each" { #[recorded] a: bytes }
    examples { "One.two", "Two.three" }
}
"#,
        &json!({
            "kind": "record", "sent_by": "both", "summary": "A record.", "summary_evidence": "mac",
            "panel": [
                {"title": "All", "summary": "All of it.", "closed": true, "field": [
                    {"name": "a", "type": "f32", "times": 2, "big_endian": true, "at": 16, "events": "all", "seen": "0",
                     "evidence": "mac"},
                    {"name": "b", "type": "u32", "big_endian": true, "key": 56, "meaning": "B.", "evidence": "mac"},
                    {"name": "c", "bits": [12, 15], "evidence": "mac",
                     "value": [{"value": 1, "meaning": "One.", "evidence": "binary"}]},
                    {"name": "d", "repeats": "Each", "evidence": "mac"},
                    {"key": 67, "evidence": "mac"},
                    {"name": "e", "type": "u32", "size_of": "f", "evidence": "mac"},
                    {"name": "f", "type": "u32", "list": true, "evidence": "mac"},
                ]},
                {"title": "Each", "field": [{"name": "a", "type": "bytes", "evidence": "mac"}]},
            ],
            "examples": ["One.two", "Two.three"],
        }),
    );
    check(
        "shmem Board from server { #[binary, our_size] page { access: read_write, port: GetBoard.page, size: 0x400, mapped: 64 } }",
        &json!({
            "kind": "memory", "sent_by": "server", "from": "GetBoard.page", "size": 1024, "size_chosen": true, "mapped": 64,
            "access": "read and write", "evidence": "binary",
        }),
    );
    for (word, kind) in [("message", "message"), ("encoding", "data")] {
        check(
            &format!("{word} Thing from client;"),
            &json!({"kind": kind, "sent_by": "client"}),
        );
    }
}

#[test]
fn d2_numbers_keep_their_kind_and_their_size() {
    let condition = "{ a: 18446744073709551615, b: -9223372036854775808, c: 100000.0, d: 0xffffffffffffffff, e: 24, f: 24.0 }";
    let text = format!(
        "/// A.\nroutine MoveThing = 1 on session -> none {{ facts {{ #[binary] \"A.\" holds {{ {condition} => {{ a: 1 }} \
         count 1 }} }} }}"
    );
    let when = read(&text)["fact"][0]["holds"][0]["when"].to_string();
    assert_eq!(
        when,
        r#"{"a":18446744073709551615,"b":-9223372036854775808,"c":100000.0,"d":18446744073709551615,"e":24,"f":24.0}"#
    );
}

#[test]
fn types_with_an_argument() {
    check(
        r#"
/// Moves a thing.
#[client = "SLSMoveThing"]
routine MoveThing = 1 on session -> none {
    request {
        #[binary, none = 0xffff] a: Pid<u32>,
        #[binary, none = min] b: Rect<Points<f32>>,
        #[binary] c: Memory<Region<Points>>,
        #[binary] d: [Bool<u8>; 2],
        #[binary, plain, none = max] e: Memory<[u32]>,
    }
}
"#,
        &json!({
            "id": 1, "port": "session", "summary": "Moves a thing.", "client": "SLSMoveThing", "one_way": true,
            "request": [
                {"name": "a", "type": "Pid<u32>", "none": 65535, "evidence": "binary"},
                {"name": "b", "type": "Rect<Points<f32>>", "none": "min", "evidence": "binary"},
                {"name": "c", "type": "Region<Points>", "in": "memory", "evidence": "binary"},
                {"name": "d", "type": "Bool<u8>", "times": 2, "evidence": "binary"},
                {"name": "e", "type": "u32", "in": "memory", "list": true, "plain": true, "none": "max",
                 "evidence": "binary"},
            ],
        }),
    );
    check(
        "/// A.\n#[binary]\nunit Points;",
        &json!({"kind": "unit", "summary": "A.", "evidence": "binary"}),
    );
    check(
        "/// A.\n#[binary]\nblob Region<U>: [i32];",
        &json!({"kind": "bytes", "wire": "i32[]", "parameter": "U", "summary": "A.", "evidence": "binary"}),
    );
    check(
        "/// A.\n#[binary]\nstruct Point<T> { #[binary] x: T }",
        &json!({
            "kind": "struct", "parameter": "T", "summary": "A.", "evidence": "binary",
            "field": [{"name": "x", "type": "T", "evidence": "binary"}],
        }),
    );
    check(
        "record Thing from server { #[events = \"keys\"] layout \"A\" { #[binary, plain, none = 0] a: Be<u32> = 1 } }",
        &json!({
            "kind": "record", "sent_by": "server",
            "panel": [{"title": "A", "events": "keys", "field": [
                {"name": "a", "type": "u32", "big_endian": true, "key": 1, "plain": true, "none": 0, "evidence": "binary"},
            ]}],
        }),
    );
}

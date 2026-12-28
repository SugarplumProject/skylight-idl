//! That every check fires on a bad definition. The tests of formats are in a module of their own.

use crate::support::{Set, broken};

const GET_THING: &str = "routines/things/GetThing.sky";
const SET_NAME: &str = "routines/things/SetName.sky";
const SET_THINGS: &str = "routines/things/SetThings.sky";
const COUNTS: &str = "counts/one.toml";

#[test]
fn unknown_keys() {
    broken(GET_THING, "reply {", "answer {", "GetThing.sky: ");
    broken(
        GET_THING,
        "#[recorded] thing",
        "#[recorded, seem = 1] thing",
        "no attribute `seem`",
    );
    broken(
        SET_NAME,
        "SizeOf<value>",
        "LengthOf<value>",
        "SetName.sky: expected `,` or `}`, found `<`",
    );
}

#[test]
fn evidence() {
    broken(GET_THING, "#[recorded] thing", "thing", "no evidence");
    broken(
        GET_THING,
        "#[recorded] thing",
        "#[sure] thing",
        "no attribute `sure`",
    );
    for word in ["mac", "recorded", "public", "header"] {
        broken(
            GET_THING,
            "How it is",
            &format!("How [{word}] it is"),
            "evidence goes in the attributes",
        );
    }
    broken(
        SET_NAME,
        "#[tested] none",
        "none",
        "no evidence: no recording has it",
    );
    // That is only known if all recordings were counted, and if none has it.
    let set = Set::new().replace(SET_NAME, "#[tested] none", "none");
    let counted = set
        .clone()
        .replace(COUNTS, "[SetName]\nsamples = 0", "[SetName]\nsamples = 1");
    assert_eq!(counted.problems(), [""; 0]);
    let not_counted = set.replace(COUNTS, "[SetName]\nsamples = 0", "");
    assert_eq!(not_counted.problems(), [""; 0]);
}

#[test]
fn keywords_need_evidence_and_a_rule() {
    let weak = |level: &str, evidence: &str, expected: &str| {
        let old = "#[binary]\n        server must answer";
        let new = format!("#[{evidence}]\n        server {level} answer");
        broken(GET_THING, old, &new, expected);
    };
    weak("must", "inferred", "a `must` can't rest on `inferred`");
    weak("must", "recorded", "a `must` can't rest on `recorded`");
    weak("must not", "recorded", "a `must` can't rest on `recorded`");
    weak("shall", "binary", "GetThing.sky: ");
    weak(
        "should",
        "recorded",
        "has to say in its reason what is not known",
    );
    weak(
        "should not",
        "recorded",
        "has to say in its reason what is not known",
    );
    weak("may", "inferred", "a `may` can't rest on `inferred`");
    broken(GET_THING, "server must", "display must", "GetThing.sky: ");
    broken(
        GET_THING,
        "It answers.",
        "Big Sur MUST answer.",
        "`MUST` stands outside of a rule's level",
    );
    broken(
        GET_THING,
        "{ \"answer\" }",
        "{ \"answer.\" }",
        "no period at its end",
    );
    broken(
        GET_THING,
        "\"answer\"",
        "\"answer\" }\n/// A.\n#[binary] client may answer { \"a\"",
        "`answer` is there twice",
    );

    let fine = |level: &str, evidence: &str, reason: &str| {
        let set = Set::new()
            .replace(GET_THING, "The client waits.", reason)
            .replace(
                GET_THING,
                "#[binary]\n        server must",
                &format!("#[{evidence}]\n        server {level}"),
            );
        assert_eq!(set.problems(), [""; 0], "{level} {evidence}");
    };
    fine("must", "tested", "The client waits.");
    fine("must not", "header", "The client waits.");
    fine("should", "recorded", "It is not known who waits.");
    fine("should", "inferred", "The client waits.");
    fine("may", "recorded", "The client waits.");
}

#[test]
fn links() {
    broken(
        GET_THING,
        "[Mode]",
        "[Mood]",
        "`[Mood]` is neither a type nor a routine",
    );
    broken(
        GET_THING,
        "It answers.",
        "See [this](flow:Bad Name).",
        "a link goes to a `[Name]`",
    );
    broken(
        GET_THING,
        "It answers.",
        "See [this](../src/a.md).",
        "a path out of the definitions",
    );
    broken(
        GET_THING,
        "It answers.",
        "A `code that never ends.",
        "does not end",
    );
    broken(
        GET_THING,
        "It answers.",
        "A [link](that never ends.",
        "does not end",
    );
    broken(GET_THING, "It answers.", "It — answers.", "a long dash");
    // A routine without a definition is in the table.
    let set = Set::new().replace(
        GET_THING,
        "It answers.",
        "See [GetMost] and [it](flow:drawing).",
    );
    assert_eq!(set.problems(), [""; 0]);
}

#[test]
fn fields() {
    broken(
        SET_NAME,
        "SizeOf<value>",
        "SizeOf<valve>",
        "no other field `valve` in this `request`",
    );
    broken(
        SET_NAME,
        ", max = 16",
        "",
        "a `str` needs a name and a `max`",
    );
    broken(
        SET_NAME,
        "SizeOf<value>",
        "u32",
        "one field has to have the size of this memory",
    );
    broken(
        SET_NAME,
        "/// Which one.\n",
        "",
        "it can do without a `///` text only if",
    );
    broken(SET_NAME, "Which one.", "The key.", "only repeats the name");
    broken(
        GET_THING,
        "{ thing: 7 }",
        "{ thong: 7 }",
        "`thong` names no field",
    );
    broken(
        GET_THING,
        "{ thing: 7 }",
        "{ reply.thing: 7 }",
        "`reply.thing` names no field",
    );
    broken(
        GET_THING,
        "{ thing: 7 }",
        "{ answer.mode: 7 }",
        "`answer.mode` names no field",
    );
    broken(
        GET_THING,
        "count 2",
        "count 2 in \"two\"",
        "`two` has no samples of this routine",
    );
    broken(
        GET_THING,
        "mode: Mode",
        "_: Mode",
        "only an `unknown` field can be without a name",
    );
    broken(
        SET_NAME,
        "Memory<PropertyList>",
        "Memory<ThingId>",
        "no single value",
    );
    broken(
        SET_NAME,
        "Memory<PropertyList>",
        "Memory<[PropertyList]>",
        "a list has numbers or structs in it",
    );
    broken(
        SET_NAME,
        "Memory<PropertyList>",
        "Memory<[Mood]>",
        "no type `Mood`",
    );
    broken(
        SET_NAME,
        "SizeOf<value>",
        "CountOf<value>",
        "`value` is no list `[…]`",
    );
    broken(
        SET_NAME,
        "SizeOf<value>",
        "SizeOf<key>",
        "`key` is neither memory nor inline bytes",
    );
    broken(
        SET_NAME,
        "value_size:",
        "key_length:",
        "two fields are named `key_length`",
    );
    broken(
        SET_THINGS,
        ", max = 8",
        "",
        "`things` needs a field `CountOf<things>` before it",
    );
    broken(
        SET_THINGS,
        "_: u32",
        "again: CountOf<things>",
        "two fields have the size of `things`",
    );
    let after =
        "_: u32,\n#[recorded] late: Memory<PropertyList>,\n/// A.\n#[recorded] size: SizeOf<late>";
    broken(
        SET_THINGS,
        "_: u32",
        after,
        "memory and ports come before all other fields",
    );
    // Paths with the name of the message, and one that is only in the reply.
    let set = Set::new().replace(
        GET_THING,
        "{ thing: 7 }",
        "{ request.thing: 7, reply.mode: 1 }",
    );
    assert_eq!(set.problems(), [""; 0]);
}

#[test]
fn types() {
    let mode = "types/Mode.sky";
    broken(
        mode,
        "/// On.\n    #[binary] ON",
        "#[binary] _",
        "either a name or a meaning, or it is `unknown`",
    );
    broken(
        mode,
        "unknown] _",
        "unknown] OFF",
        "either a name or a meaning, or it is `unknown`",
    );
    broken(
        mode,
        "Mode: u8",
        "Mode: u9",
        "a `enum` is a number or `[…; n]` on the wire, and not `u9`",
    );
    broken(
        "types/Point.sky",
        "y: i32",
        "y: Region",
        "`Region` is a `blob`, whose size varies",
    );
    broken("types/Point.sky", "y: i32", "y: Mood", "no type `Mood`");
    broken(
        "types/Point.sky",
        "y: i32",
        "_: i32",
        "a field without a name needs a `///` text",
    );
    let name = "/// A.\n#[binary]\nid GetMost: u32;\n";
    assert_eq!(
        Set::new().with("types/GetMost.sky", name).problems(),
        ["types/GetMost.sky: a routine has the same name, so a link to it could be either"]
    );
}

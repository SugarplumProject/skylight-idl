//! That every check fires on a bad definition. The tests of formats are in a module of their own.

use crate::support::{Set, TABLE, broken};

const GET_THING: &str = "routines/things/GetThing.sky";
const SET_NAME: &str = "routines/things/SetName.sky";
const SET_THINGS: &str = "routines/things/SetThings.sky";
const DRAW_AREA: &str = "routines/drawing/DrawArea.sky";
const COUNTS: &str = "counts/one.toml";
const VECTORS: &str = "vectors/GetThing.toml";

#[test]
fn the_layout_is_compared_with_the_table() {
    broken(
        GET_THING,
        "thing: ThingId",
        "thing: Tags",
        "the request is 40 bytes at least",
    );
    broken(
        GET_THING,
        "mode: Mode",
        "mode: Mood",
        "GetThing.sky: no type `Mood`",
    );
    broken(
        GET_THING,
        "= 100",
        "= 99",
        "the table has the id 100, not 99",
    );
    broken(
        SET_THINGS,
        "max = 8",
        "max = 9",
        "the request is 76 bytes at most",
    );
    broken(
        COUNTS,
        "[SetName]\nsamples = 0",
        "[SetName]\nsamples = 1\nsizes = [84]",
        "a request of 84 bytes was recorded, outside of 64 to 80",
    );
    broken(
        TABLE,
        "GetThing",
        "GetThings",
        "GetThing.sky: the table has no such routine",
    );
    broken(
        TABLE,
        "\t40\t36\t36",
        "\t44\t36\t36",
        "the reply is 40 bytes at most, and the table has 44",
    );
    broken(
        TABLE,
        "\t80\tvariable\tyes",
        "\t80\tvariable\tno",
        "whether the request has memory or ports",
    );
    broken(
        TABLE,
        "\t36\t36\tfixed",
        "\t36\t\tvariable",
        "does not know the size of the request at most",
    );
    broken(
        COUNTS,
        "[SetArea]",
        "[SetArea]\nreply_sizes = [40]",
        "a reply of 40 bytes",
    );
    broken(
        COUNTS,
        "[DrawArea]",
        "[DrawArea]\nreply_sizes = [36]",
        "a reply of 36 bytes was recorded, and there is none",
    );
}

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
        "SetName.sky: no type `value`: the name of a type starts with a capital letter",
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
fn every_text_is_checked() {
    let places = [
        ("types/ThingId.sky", "Names a thing"),
        ("types/Tags.sky", "Ignored."),
        ("types/Tags.sky", "It stays."),
        ("types/Tags.sky", "The server."),
        ("types/Tags.sky", "Never."),
        ("types/Tags.sky", "What the other bits do."),
        (GET_THING, "Gets a thing."),
        (GET_THING, "No such `thing`."),
        (GET_THING, "The client waits."),
        (GET_THING, "\"answer"),
        (SET_THINGS, "Perhaps 1."),
        ("formats/Region.sky", "An area"),
        ("formats/Region.sky", "A region"),
        ("formats/Event.sky", "These are always first."),
        ("formats/Event.sky", "3 in every sample"),
        ("formats/Event.sky", "\"all"),
        ("formats/Event.sky", "Whole numbers."),
        ("formats/Event.sky", "Apple has another name"),
        ("formats/Wakeup.sky", "It has nothing else"),
        (VECTORS, "thing 7"),
    ];
    for (path, old) in places {
        broken(
            path,
            old,
            &format!("{old} MAY"),
            "`MAY` stands outside of a rule's level",
        );
    }
}

#[test]
fn counts() {
    broken(
        COUNTS,
        "[[1, 2]]",
        "[[1, 3]]",
        "the values add up to 3, and there are 2 samples",
    );
    broken(
        COUNTS,
        "[[1, 2]]",
        "[[1, 1]], not_saved = 2",
        "the values add up to 3",
    );
    broken(
        COUNTS,
        "[[1, 2]]",
        "[[3, 2]]",
        "3 was seen, and Mode does not list it",
    );
    broken(
        COUNTS,
        "mode =",
        "mood =",
        "GetThing, reply `mood`: no such field",
    );
    broken(
        COUNTS,
        "1000 = 1",
        "1001 = 1",
        "the status 1001 was seen, and no error of the routine has it",
    );
    for key in ["many", "01", "\"+1\"", "\"1.5\""] {
        broken(COUNTS, "1000 = 1", &format!("{key} = 1"), "is no number");
    }
    let ids = "[GetThing.request]\nthing = { values = [[7, 3]] }\n\n[GetThing.reply]";
    broken(
        COUNTS,
        "[GetThing.reply]",
        ids,
        "not to be written down (`tally`)",
    );
    broken(COUNTS, "[SetName]", "[SetNames]", "no routine `SetNames`");
    broken(
        GET_THING,
        "How it is, see",
        "1 in every sample, see",
        "the values that were seen are in `counts/`",
    );
    broken(
        GET_THING,
        "How it is, see",
        "It is always 1, see",
        "the values that were seen are in `counts/`",
    );
    let two = "errors {\n/// Not yours.\n#[binary] 1000,";
    broken(
        GET_THING,
        "errors {",
        two,
        "several errors have the code 1000, and one needs `in_recordings`",
    );
    broken(
        "routines/things/GetName.sky",
        "#[binary] 1000",
        "#[binary, in_recordings] 1000",
        "several errors have the code 1000",
    );
    let other = Set::new().with("counts/two.toml", "[GetThing]\nsamples = 0\n");
    assert_eq!(
        other.problems(),
        ["counts/two.toml: `recordings.toml` has no recording `two`"]
    );
}

#[test]
fn a_text_is_not_written_unless_a_definition_says_so() {
    broken(
        "routines/things/GetName.sky",
        ", tally",
        "",
        "not to be written down",
    );
    broken(DRAW_AREA, ", tally", "", "not to be written down");
    broken(
        GET_THING,
        "#[binary] mode",
        "#[binary, tally = false] mode",
        "not to be written down",
    );
    let counted = |fields: &str| {
        Set::new()
            .replace(
                COUNTS,
                "[SetName]\nsamples = 0",
                &format!("[SetName]\nsamples = 1\n[SetName.request]\n{fields}"),
            )
            .problems()
    };
    assert_eq!(counted("key_offset = { values = [[0, 1]] }"), [""; 0]);
    for name in ["key", "key_length", "value", "value_size"] {
        let problems = counted(&format!("{name} = {{ values = [[0, 1]] }}"));
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].contains("not to be written down"),
            "{problems:?}"
        );
    }
}

#[test]
fn a_routine_without_counts_is_only_noted() {
    let notes = |set: &Set| set.loaded().0.not_counted().collect::<Vec<_>>();
    assert_eq!(notes(&Set::new()), [""; 0]);
    let set = Set::new().with(COUNTS, "");
    assert_eq!(set.problems(), [""; 0]);
    assert_eq!(
        notes(&set),
        [
            "not counted in `one`: DrawArea, SetArea, GetBoard and 6 more. `skylight-idl count` does it"
        ]
    );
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
        "ThingId",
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
        "#[recorded, plain] y: i32",
        "#[recorded] y: Region",
        "`Region` is a `blob`, whose size varies",
    );
    broken(
        "types/Point.sky",
        ", plain] y: i32",
        "] y: Mood",
        "no type `Mood`",
    );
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

#[test]
fn vectors() {
    broken(
        VECTORS,
        "24000000",
        "28000000",
        "`seven`: the request is 36 bytes, and its header says 40",
    );
    broken(
        VECTORS,
        "64000000",
        "65000000",
        "the request has the id 101",
    );
    broken(
        VECTORS,
        "24000000 00000000",
        "24000000 1c000000",
        "a port name or an address",
    );
    broken(
        VECTORS,
        "01aaaaaa",
        "05aaaaaa",
        "`mode` is 5, which its type does not list",
    );
    broken(
        VECTORS,
        "\n07000000",
        "",
        "can't read it: the message ends before `thing` does",
    );
    broken(
        VECTORS,
        "rec-a",
        "rec-z",
        "`recordings.toml` has no file `rec-z`",
    );
    broken(
        VECTORS,
        "recording = \"rec-a\"\n",
        "",
        "`recordings.toml` has no file ``",
    );
    broken(
        VECTORS,
        "recording = \"rec-a\"",
        "recording = \"rec-a\"\nno_reply = true",
        "it has a `reply`, or",
    );
    broken(
        VECTORS,
        "recording = \"rec-a\"",
        "recording = \"rec-a\"\nstatus = 1000",
        "it has a `reply`, or",
    );
    broken(
        VECTORS,
        "recording =",
        "message = \"\"\nrecording =",
        "only the vector of a format has a `message`",
    );
    broken(
        "vectors/SetThings.toml",
        "evidence = \"binary\"\n",
        "",
        "no evidence",
    );
    broken(
        "vectors/SetThings.toml",
        "\"constructed\"",
        "\"recorded\"",
        "has no file",
    );
    broken(
        "vectors/GetName.toml",
        "no_reply = true\n",
        "",
        "`lost`: it has a `reply`, or",
    );
    broken(
        "vectors/GetName.toml",
        "\"gone\"",
        "\"ab\"",
        "`ab`: it is there twice",
    );
    let text = Set::new().text(VECTORS);
    let other = Set::new().with("vectors/GetThings.toml", &text);
    assert_eq!(
        other.problems(),
        ["vectors/GetThings.toml: no routine and no format `GetThings`"]
    );
}

#[test]
fn the_memory_of_a_vector_fits() {
    let points = "vectors/GetPoints.toml";
    let name = "vectors/SetName.toml";
    broken(
        points,
        "ffffffff",
        "",
        "`points` has 12 bytes, and its descriptor says 16",
    );
    broken(
        points,
        "02000000\n\"\"\"\nreply_memory",
        "03000000\n\"\"\"\nreply_memory",
        "`count` is 3, and `points` has 16 bytes",
    );
    broken(
        points,
        "reply_memory = [",
        "reply_memory = [\"\", ",
        "the reply has 1 pieces of memory, and the vector the bytes of 2",
    );
    broken(
        name,
        "\n2a000000\n",
        "\n2b000000\n",
        "`value_size` is 43, and `value` has 42 bytes",
    );
    broken(
        name,
        "cut = true\n",
        "",
        "can't read it: this is no property list",
    );
    broken(
        name,
        "62706c69 73743030\n\"",
        "62706c69 73743030 62706c69 73743030 62706c69 73743030 62706c69 73743030 62706c69 73743030 62706c69\n\"",
        "`value` has 44 bytes, and its descriptor says 42",
    );
    broken(
        name,
        "00000000 01010001",
        "01000000 01010001",
        "a port name or an address",
    );
    // The number in front of the descriptors is their number.
    broken(
        points,
        "cb000000 01000000",
        "cb000000 02000000",
        "the reply says that it has 2 pieces of memory and ports, and it has 1",
    );
    broken(
        name,
        "62706c69 73743030 09",
        "62706869 73743030 09",
        "this is no property list in the binary form",
    );
}

#[test]
fn a_float_is_listed_by_its_number() {
    let set = Set::new().replace("types/Mode.sky", "Mode: u8", "Mode: f32");
    let set = set.replace(COUNTS, "[[1, 2]]", "[[1.0, 1], [1.5, 1]]");
    let problems = set.problems();
    let listed = |value: &str| {
        problems
            .iter()
            .any(|each| each.contains(&format!("{value} was seen")))
    };
    assert!(listed("1.5") && !listed("1.0"), "{problems:?}");
}

#[test]
fn a_header_says_whether_there_are_descriptors() {
    let none = "says that it has memory or ports, and it has none";
    let not_said = "has memory or ports, and its header does not say so";
    // A request and a reply without, and both with one.
    broken(VECTORS, "12110000", "12110080", none);
    broken(VECTORS, "\n12000000", "\n12000080", none);
    broken("vectors/SetName.toml", "11000080", "11000000", not_said);
    broken("vectors/GetPoints.toml", "12000080", "12000000", not_said);
    // With a number that is too large, the message ends first.
    broken(
        "vectors/GetPoints.toml",
        "cb000000 01000000",
        "cb000000 04000000",
        "the reply ends before its memory and ports do",
    );
    // A refused request has no reply, and so no descriptors.
    broken(
        "vectors/GetName.toml",
        "status = 1000",
        "status = 1000\nreply = \"12000080\"",
        "it has a `reply`, or",
    );
}

#[test]
fn no_more_is_refused_than_was_asked() {
    broken(
        COUNTS,
        "refused = { 1000 = 1 }",
        "refused = { 1000 = 4 }",
        "GetThing: 4 of 3 samples were refused",
    );
    let largest = i64::MAX;
    let codes = format!("refused = {{ 1000 = {largest}, 1001 = {largest}, 1002 = {largest} }}");
    broken(
        COUNTS,
        "refused = { 1000 = 1 }",
        &codes,
        "of 3 samples were refused",
    );
    let set = Set::new().replace(COUNTS, "refused = { 1000 = 1 }", "refused = { 1000 = 3 }");
    let set = set.replace(COUNTS, "mode = { values = [[1, 2]] }", "");
    assert_eq!(set.problems(), [""; 0]);
}

#[test]
fn an_error_is_only_marked_if_it_was_recorded() {
    let two = "errors {\n/// Not yours.\n#[binary] 1000,";
    let set = Set::new().replace(GET_THING, "errors {", two);
    let set = set
        .replace(COUNTS, "refused = { 1000 = 1 }", "")
        .replace(COUNTS, "[[1, 2]]", "[[1, 3]]");
    assert_eq!(set.problems(), [""; 0]);
}

//! What a program gets.

use std::collections::BTreeSet;

use serde_json::{Value as Json, json};

use skylight_idl::definitions::Definitions;

use crate::support::{Set, TABLE};

const COUNTS: &str = "counts/one.toml";

#[test]
fn the_export_has_layouts_and_texts() {
    let export = Set::new().export();
    assert_eq!(
        (&export["format"], &export["build"]),
        (&json!(8), &json!("made-up"))
    );
    let routine = &export["routines"]["GetThing"];
    assert_eq!(routine["summary"], "Gets a thing.");
    assert_eq!(
        (&routine["subject"], &routine["ports"]),
        (&json!("things"), &json!(["connection"]))
    );
    assert_eq!(
        routine["errors"],
        json!([{"code": 1000, "when": "No such `thing`.", "evidence": "mac", "refused": {"one": 1}}])
    );
    let mode = json!({
        "name": "mode", "at": 36, "type": "Mode", "wire": "u8", "meaning": "How it is, see [Mode].",
        "evidence": "binary", "seen": {"values": [[1, 2]]},
    });
    assert_eq!(routine["reply"], json!({"size": 40, "fields": [mode]}));
    let thing =
        json!({"name": "thing", "at": 32, "type": "ThingId", "wire": "u32", "evidence": "mac"});
    assert_eq!(routine["request"]["fields"], json!([thing]));
    assert_eq!(
        routine["facts"],
        json!([{"text": "It answers.", "evidence": "mac"}])
    );
    let rule = json!({
        "id": "answer", "who": "server", "level": "MUST", "text": "answer",
        "why": "The client waits.", "evidence": "binary",
    });
    assert_eq!(routine["rules"], json!([rule]));
    assert_eq!(
        (&routine["unknowns"], &routine["samples"]),
        (&json!([]), &json!({"one": 3}))
    );
    assert_eq!(routine["vectors"][0]["title"], "thing 7");
    let last = &export["routines"]["SetThings"]["request"]["fields"][2];
    assert_eq!(
        (&last["unknown"], &last["note"]),
        (&json!(""), &json!("Perhaps 1."))
    );
    let name = &export["routines"]["SetName"];
    let offset = name["request"]["fields"][1]["ignored"]
        .as_str()
        .expect("a text");
    assert!(offset.contains("does not read it"));
    assert_eq!(
        (&name["one_way_evidence"], &name["samples"]),
        (&json!("run"), &json!({}))
    );
    assert_eq!(
        (&name["one_way"], &name["reply"]),
        (&json!(true), &Json::Null)
    );
}

#[test]
fn an_inline_string_has_its_length_in_front() {
    let export = Set::new().export();
    let reply = &export["routines"]["GetName"]["reply"];
    let wanted = json!({
        "size": [52, 60],
        "fields": [
            {
                "name": "name_offset", "at": 36, "type": "u32", "wire": "u32",
                "ignored": "The string's offset word. It is not initialized.", "evidence": "binary",
            },
            {
                "name": "name_length", "at": 40, "type": "u32", "wire": "u32", "length_of": "name", "max": 8,
                "meaning": "Length of `name` with its NUL, at most 8.", "evidence": "binary",
            },
            {
                "name": "name", "at": 44, "type": "str", "wire": "text", "max": 8,
                "meaning": "The name. It can be empty.", "evidence": "mac",
                "seen": {"values": [["", 2], ["ab", 1]]},
            },
            {
                "name": "tags", "at": 44, "type": "Tags",
                "after": [{"count": "name_length", "each": 1, "padded": true}],
                "wire": "u64", "meaning": "Its tags.", "evidence": "mac", "hex": true,
            },
        ],
        "recorded_sizes": [52, 56],
    });
    assert_eq!(*reply, wanted);
    // Of two errors with one code, the recordings have the first.
    let errors = &export["routines"]["GetName"]["errors"];
    assert_eq!(
        (&errors[0]["refused"], errors[1].get("refused")),
        (&json!({"one": 1}), None)
    );
}

#[test]
fn the_export_has_the_messages_of_a_vector() {
    let export = Set::new().export();
    let vector = &export["routines"]["GetPoints"]["vectors"][0];
    assert_eq!(
        vector["reply_memory"],
        json!(["010000000200000003000000ffffffff"])
    );
    assert_eq!(
        vector["request_values"],
        json!({"from": [1, 2], "unknown_40": [0, 0]})
    );
    assert_eq!(
        vector["reply_values"],
        json!({"points": [[1, 2], [3, -1]], "count": 2})
    );
    let cut = &export["routines"]["SetName"]["vectors"][1];
    assert_eq!(
        (&cut["cut"], cut["request_values"].get("value")),
        (&json!(true), None)
    );
    // The numbers are written as Python writes them, and JSON has no infinity.
    let scale = &export["routines"]["DrawArea"]["request"]["fields"][2]["seen"];
    assert_eq!(scale.to_string(), r#"{"values":[[0.44,11],["inf",1]]}"#);
}

#[test]
fn the_export_has_the_table() {
    let table = &Set::new().export()["table"];
    let first =
        json!({"subsystem": "S", "id": 100, "routine": "GetThing", "size": 36, "complex": false});
    assert_eq!(table[0], first);
    let rows: Vec<_> = [1, 2, 9, 10]
        .map(|index| json!([table[index]["size"], table[index]["complex"]]))
        .into();
    assert_eq!(
        rows,
        [
            json!([[64, 80], true]),
            json!([[40, 72], false]),
            json!([[48, null], true]),
            json!([null, null])
        ]
    );
}

#[test]
fn the_export_has_what_is_said_about_a_type() {
    let point = "types/Point.sky";
    let export = Set::new()
        .replace(
            point,
            "#[recorded, plain] x: i32,",
            "/// In points.\n#[recorded, plain] x: i32,",
        )
        .replace(point, "y: i32,", "y: i32,\nunknowns { \"Why.\" }")
        .export();
    let types = &export["types"];
    let values = json!([
        {"value": 1, "name": "ON", "meaning": "On.", "evidence": "binary"},
        {"value": 2, "name": null, "unknown": "Taken.", "evidence": "binary"},
    ]);
    let mode = &types["Mode"];
    assert_eq!(
        (&mode["values"], &mode["summary"], &mode["evidence"]),
        (&values, &json!("How it is."), &json!("binary"))
    );
    let point = json!({
        "kind": "struct", "summary": "A point.", "evidence": "mac", "size": 8,
        "fields": [
            {"name": "x", "type": "i32", "plain": true, "at": 0, "meaning": "In points.", "evidence": "mac"},
            {"name": "y", "type": "i32", "plain": true, "at": 4, "evidence": "mac"},
        ],
        "facts": [], "rules": [], "unknowns": ["Why."],
    });
    assert_eq!(types["Point"], point);
    let tags = json!({
        "kind": "flags", "summary": "What a thing can do.", "evidence": "binary",
        "apple": {"name": "CGThingTags", "source": "community", "where": "CGSThing.h"},
        "hex": true, "wire": "u64",
        "values": [{"bit": 11, "name": "STICKY", "apple": "kCGStay", "meaning": "It stays.", "evidence": "public"}],
        "other_values": "Ignored.", "other_values_evidence": "inferred",
        "life": {"made_by": "The server.", "ends_with": "Never.", "after": "Nothing.", "evidence": "mac"},
        "facts": [{"text": "A thing has them from the start.", "evidence": "run"}],
        "rules": [], "unknowns": ["What the other bits do."],
    });
    // The order of the keys counts too.
    assert_eq!(types["Tags"].to_string(), tags.to_string());
}

#[test]
fn the_export_has_the_formats() {
    let found = &Set::new().export()["formats"];
    let event = &found["Event"]["panels"];
    let kind = json!({
        "name": "type", "key": 55, "type": "EventType", "wire": "u32", "meaning": "What happened.",
        "evidence": "mac",
    });
    assert_eq!(event[3]["fields"][0], kind);
    let nameless = json!({
        "name": "unknown_53", "key": 53, "type": "u32", "wire": "u32", "unknown": "",
        "seen": "0 in every sample", "evidence": "mac",
    });
    assert_eq!(event[3]["fields"][1], nameless);
    let bits = json!({"name": "field_id", "bits": [0, 11], "meaning": "The id of the field.", "evidence": "mac"});
    assert_eq!(event[2]["fields"][0], bits);
    let bands = json!({
        "name": "bands", "at": 4, "repeats": "Each band",
        "meaning": "The bands, with a y between each two.", "evidence": "mac",
    });
    let region = &found["Region"]["panels"][0]["fields"];
    assert_eq!((&region[1], &region[2]["at"]), (&bands, &Json::Null));
    assert_eq!(
        found["EventStream"]["panels"][0]["fields"][0]["values"][1],
        json!({"value": 1, "meaning": "A [notification](format:notification).", "evidence": "mac"})
    );
    let wakeup = &found["Wakeup"]["examples"][0];
    assert_eq!(wakeup["values"][1], json!(["size", 24]));
    assert_eq!(wakeup["values"][2], json!(["ports", [0, 0, 0]]));
    let board = &found["Board"];
    assert_eq!(
        json!([
            board["from"],
            board["size"],
            board["size_chosen"],
            board["mapped"],
            board["access"]
        ]),
        json!(["GetBoard.board", 64, true, 32, "read"])
    );
    assert_eq!(board["panels"][0]["fields"][0]["at"], 16);
}

/// Every text in the JSON, and every key.
fn all_texts(value: &Json, found: &mut BTreeSet<String>) {
    match value {
        Json::String(text) => {
            found.insert(text.clone());
        }
        Json::Array(values) => values.iter().for_each(|value| all_texts(value, found)),
        Json::Object(table) => table.values().for_each(|value| all_texts(value, found)),
        _ => {}
    }
}

#[test]
fn no_text_is_missing_from_the_export() {
    let set = Set::new();
    let mut there = BTreeSet::new();
    all_texts(&set.export(), &mut there);
    let (definitions, _) = set.loaded();
    let Definitions {
        routines,
        types,
        formats,
        vectors,
        ..
    } = &definitions;
    let routines = routines
        .values()
        .flat_map(|each| each.content.routine.texts());
    let types = types.values().flat_map(|each| each.content.texts());
    let formats = formats.values().flat_map(|each| each.content.texts());
    let texts = routines.chain(types).chain(formats).map(|text| &text.value);
    let titles = vectors.values().flat_map(|each| &each.content);
    let titles = titles.map(|vector| vector.title.get_ref());
    let mut count = 0;
    for text in texts.chain(titles) {
        assert!(there.contains(text), "{text}");
        count += 1;
    }
    assert!(count > 80, "{count} texts");
}

#[test]
fn what_was_seen_is_put_together_from_all_recordings() {
    let seen = |recordings: &[&str]| {
        let mut set = Set::new();
        let mut names = String::new();
        for (index, found) in recordings.iter().enumerate() {
            let name = ["one", "two"][index];
            names += &format!(
                "[{name}]\nfiles = [\"rec-a\", \"rec-b\"]\nrecorded = 2026-12-21\nabout = \"A.\"\n"
            );
            let counts = format!("[GetThing]\nsamples = 1\n[GetThing.reply]\nmode = {found}\n");
            set = set.with(&format!("counts/{name}.toml"), &counts);
        }
        let export = set.with("recordings.toml", &names).export();
        export["routines"]["GetThing"]["reply"]["fields"][0]
            .get("seen")
            .cloned()
    };
    let values = |numbers: std::ops::Range<u32>| {
        let values: Vec<_> = numbers.map(|number| format!("[{number}, 1]")).collect();
        format!("{{ values = [{}] }}", values.join(", "))
    };
    assert_eq!(
        seen(&[
            "{ values = [[1, 2], [3, 4]] }",
            "{ values = [[1, 5]], not_saved = 2 }"
        ]),
        Some(json!({"values": [[1, 7], [3, 4]], "not_saved": 2}))
    );
    assert_eq!(seen(&["{ distinct = 12 }"]), Some(json!({"distinct": 12})));
    assert_eq!(
        seen(&["{ distinct = 12 }", "{ values = [[1, 5]] }"]),
        Some(json!({"distinct": 12, "at_least": true}))
    );
    assert_eq!(
        seen(&[&values(0..5), &values(4..9)]),
        Some(json!({"distinct": 9}))
    );
    let nothing = Set::new()
        .replace(COUNTS, "mode = { values = [[1, 2]] }", "")
        .export();
    let mode = &nothing["routines"]["GetThing"]["reply"]["fields"][0];
    assert_eq!(mode.get("seen"), None);
}

#[test]
fn the_build_is_the_name_of_the_table() {
    let (_, table) = Set::new().with(TABLE, &Set::new().text(TABLE)).loaded();
    assert_eq!(table.build, "made-up");
}

#[test]
fn the_export_has_types_with_an_argument() {
    let point = "types/Point.sky";
    let event = "formats/Event.sky";
    let set = Set::new()
        .with(
            "types/Points.sky",
            "/// A length.\n#[binary]\nunit Points;\n",
        )
        .replace(point, "struct Point {", "struct Point<T> {")
        .replace(point, "#[recorded, plain] x: i32", "#[recorded] x: T")
        .replace(point, "#[recorded, plain] y: i32", "#[recorded] y: T")
        .replace(
            "routines/things/GetPoints.sky",
            "[Point]",
            "[Point<Points<i32>>]",
        )
        .replace(
            "routines/things/GetPoints.sky",
            "from: Point",
            "from: Point<Points<f32>>",
        )
        .replace(
            "routines/things/GetThing.sky",
            "/// Gets a thing.\n",
            "/// Gets a thing.\n#[client = \"SLSGetThing\"]\n",
        )
        .replace(
            "routines/things/GetThing.sky",
            "#[recorded] thing",
            "#[recorded, none = max] thing",
        )
        .replace(event, "#[folded]", "#[folded, events = \"all\"]")
        .replace(
            event,
            "#[recorded] type: EventType",
            "#[recorded, none = 8] type: EventType",
        );
    assert_eq!(set.problems(), [""; 0]);
    let export = set.export();
    // It has no size and no offsets, because they depend on the argument.
    let point = json!({
        "kind": "struct", "parameter": "T", "summary": "A point.", "evidence": "mac",
        "fields": [
            {"name": "x", "type": "T", "evidence": "mac"},
            {"name": "y", "type": "T", "evidence": "mac"},
        ],
        "facts": [], "rules": [], "unknowns": [],
    });
    assert_eq!(export["types"]["Point"], point);
    let points = json!({
        "kind": "unit", "summary": "A length.", "evidence": "binary", "values": [], "facts": [], "rules": [], "unknowns": [],
    });
    assert_eq!(export["types"]["Points"], points);
    let from = &export["routines"]["GetPoints"]["request"]["fields"][0];
    assert_eq!(
        json!([from["type"], from["wire"]]),
        json!(["Point<Points<f32>>", "f32[2]"])
    );
    let routine = &export["routines"]["GetThing"];
    assert_eq!(routine["client"], "SLSGetThing");
    assert_eq!(routine["request"]["fields"][0]["none"], "max");
    assert_eq!(export["formats"]["Event"]["panels"][3]["events"], "all");
    // A field with only a key has it from the event's field.
    let moved = &export["formats"]["ThingEvents"]["panels"][0]["fields"][0];
    assert_eq!(
        json!([moved["type"], moved["none"]]),
        json!(["EventType", 8])
    );
}

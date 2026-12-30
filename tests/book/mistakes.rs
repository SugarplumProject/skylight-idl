//! Pages that don't fit the definitions.

use std::fs;
use std::path::Path;

use serde_json::json;

use crate::{Book, entry};

#[test]
fn every_definition_is_on_one_page() {
    let (get, wakeup) = (
        entry("routine", "GetThing", "GetThing"),
        entry("format", "Wakeup", "Wakeup"),
    );
    for (old, new, expected) in [
        ("{{routine SetName}}", "", "no page shows SetName"),
        (&*wakeup, "", "no page shows Wakeup"),
        (
            "## GetThing",
            "## Get",
            "things/a.md: GetThing needs a heading `## GetThing` right before it",
        ),
        (
            "## Event stream",
            "## EventStream",
            "formats.md: EventStream needs a heading `## Event stream`",
        ),
        (
            &*get,
            &*get.repeat(2),
            "things/a.md: GetThing is on things/a.md already",
        ),
        (
            "{{format Wakeup}}",
            "{{format Letter}}",
            "formats.md: no definition of Letter",
        ),
        (
            "{{routine GetName}}",
            "{{routine}}",
            "things/a.md: no definition of ",
        ),
        ("{{types}}", "", "a link to ThingId, which no page has"),
    ] {
        Book::new().replace(old, new).fails(expected);
    }
}

#[test]
fn a_note_starts_with_a_status() {
    let book = |note: &str| {
        let line = format!("{{{{routine GetThing}}}}\n\n> **Our server:** {note}");
        Book::new().replace("{{routine GetThing}}", &line)
    };
    book("fine.")
        .fails("things/a.md: the note of GetThing starts with `fine`, not with done, open");
    let list = "# List\n\n{{our-server open}}";
    book("done.")
        .with("list.md", list)
        .fails("list.md: no note of our server starts with `open`");
}

#[test]
fn the_page_about_what_is_not_typed_is_checked() {
    for (text, expected) in [
        (
            "[mac]\n\n| 100 | GetThing |",
            "GetThing has a definition, so it is typed",
        ),
        (
            "Seen.\n\n| 109 | GetMost |",
            "the text above the table with GetMost has no mark",
        ),
        (
            "[inferred]\n\n| 109 | GetMost |",
            "the text above the table with GetMost has no mark",
        ),
        (
            "[mac]\n\n| 110 | GetMost |",
            "the message table has no GetMost with the id 110",
        ),
    ] {
        let expected = format!("not-typed.md: {expected}");
        Book::new().with("not-typed.md", text).fails(&expected);
    }
}

#[test]
fn the_options_are_checked() {
    let with = |key: &str, value: serde_json::Value| {
        let mut book = Book::new().with("all.md", "{{routines}}");
        book.options[key] = value;
        book
    };
    with(
        "subsystems",
        json!([{ "name": "S", "port": "connection" }, { "name": "T" }]),
    )
    .fails("all.md: the message table has no part T");
    with("subsystems", json!([{ "name": "S", "port": "other" }])).fails("no port `other`: it is ");
    let has = |port: &str| {
        format!(
            "all.md: `subsystems` in book.toml has {port} for T, and its routines are on connection"
        )
    };
    // A part with a single routine that has a definition, beside the other one.
    let table = Path::new(env!("CARGO_TARGET_TMPDIR")).join("two_parts.tsv");
    let rows = include_str!("../data/made-up.tsv").replace("S\t100", "T\t100");
    fs::write(&table, rows).unwrap();
    let mut book = Book::new().with("all.md", "{{routines}}");
    book.options["table"] = table.to_str().unwrap().into();
    for (part, wanted) in [
        (json!({ "name": "T", "port": "session" }), has("session")),
        (json!({ "name": "T" }), has("no port")),
    ] {
        book.options["subsystems"] = json!([{ "name": "S", "port": "connection" }, part]);
        book.fails(&wanted);
    }
    // One of the ports is enough.
    let parts = json!([{ "name": "S", "port": "session" }, { "name": "T", "port": "connection" }]);
    book.options["subsystems"] = parts;
    book.page("all.md");
    with("subsystems", json!([])).fails("all.md: `subsystems` in book.toml leaves out S, which ");
    with("definitions", json!("nowhere")).fails("nowhere");
    with("definitions", json!(null)).fails("[preprocessor.definitions]: ");
}

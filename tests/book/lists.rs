//! The lists on pages of their own.

use std::fs;
use std::path::Path;

use crate::{Book, below, has};

#[test]
fn every_routine_of_the_table_is_listed() {
    let not_typed =
        "# Others\n\nSeen. [mac]\n\n| Id | Routine |\n| --- | --- |\n| 109 | GetMost |\n";
    let book = Book::new().with("not-typed.md", not_typed);
    let page = book.with("all.md", "# All\n\n{{routines}}").page("all.md");
    has(&page, "\n9 of 11 are documented.");
    let rows: Vec<_> = below(&page, "S").split("<li id=\"").skip(1).collect();
    assert_eq!(rows.len(), 11);
    let row = |id: &str| *rows.iter().find(|row| row.starts_with(id)).unwrap();
    has(
        row("100"),
        "\" data-documented=\"\"><span class=\"number\">100</span>",
    );
    has(
        row("100"),
        "<a class=\"name\" href=\"things/a.md#getthing\">GetThing</a> <small>Gets a thing.</small>",
    );
    has(
        row("109"),
        "<a class=\"name\" href=\"not-typed.md#seen\">GetMost</a> <small>48 bytes or more, has descriptors</small>",
    );
    has(row("110"), "<span class=\"name\">GetLost</span>");
    has(
        &page,
        "<span class=\"pill connection\">connection port</span><span class=\"samples\">100 to 110</span><span class=\"samples\">9 of 11 documented</span>",
    );
    for (id, marks) in [
        ("100", &["mac", "binary"][..]),
        // It is only in the facts of a type that our runs had something.
        ("104", &["mac", "binary", "inferred"]),
        ("109", &["mac", "binary"]),
        ("110", &["binary"]),
    ] {
        let found = row(id).split("title=\"").skip(1);
        let found: Vec<_> = found
            .filter_map(|text| Some(text.split_once(':')?.0))
            .collect();
        assert_eq!(found, marks, "{id}");
    }
    // The legend is about whole routines, and there is no other.
    assert_eq!(page.matches("class=\"legend\"").count(), 1);
}

#[test]
fn the_messages_to_a_client_have_names_of_their_own() {
    let table = Path::new(env!("CARGO_TARGET_TMPDIR")).join("with_a_client.tsv");
    let rows = include_str!("../data/made-up.tsv");
    let sent = "CGYThing_subsystem\t110\t0\tSendThing\t1\t0\t0\t24\t24\tfixed\tno\n";
    fs::write(&table, format!("{rows}{sent}")).unwrap();
    let mut book = Book::new().with("all.md", "{{routines}}");
    book.options["table"] = table.to_str().unwrap().into();
    let server = serde_json::json!({ "name": "S", "port": "connection" });
    book.options["subsystems"] = serde_json::json!([server]);
    book.fails("leaves out CGYThing_subsystem, which the message table has");
    book.options["subsystems"] = serde_json::json!([server, { "name": "CGYThing" }]);
    let page = book.page("all.md");
    has(&page, "<li id=\"cgything-110\">");
    has(&page, "<span class=\"pill plain\">sent to a client</span>");
}

#[test]
fn notes_are_listed_by_their_word() {
    let issue = "[#7](https://example.org/issues/7)";
    let get = format!(
        "{{{{routine GetThing}}}}\n\n> **Our server:** done. As [there](#getname), [here](../types.md#mode). [binary] {issue}.\n"
    );
    let set = "{{routine SetName}}\n\n> **Our server:** done, or [so](b.md).\n";
    let book = Book::new().replace("{{routine GetThing}}", &get);
    let book = book.replace("{{routine SetName}}", set);
    let book = book
        .with("things.md", "# Things\n")
        .with("more/list.md", "# List\n\n{{our-server done}}\n");
    let page = book.page("more/list.md");
    has(
        &page,
        "<div class=\"notes\">\n\n<p class=\"label\">The page things.md</p>\n\n- [GetThing](../things/a.md#getthing): \
        As [there](../things/a.md#getname), [here](../types.md#mode).&nbsp;<span class=\"ev\"",
    );
    has(
        &page,
        &format!(
            "</span> {issue}\n- [SetName](../things/a.md#setname): or [so](../things/b.md).\n\n</div>"
        ),
    );
    // On its own page the word is a label.
    has(
        &book.page("things/a.md"),
        "<div class=\"our-server\">\n\n<span class=\"pill server done\">Our server: done</span> As [there]",
    );
}

#[test]
fn every_name_has_its_place() {
    let mut book = Book::new().with("ref/find.md", "{{find}}");
    book.options["topics"]["flow:drawing"] = "types.md#drawing".into();
    let page = book.page("ref/find.md");
    for (name, address, text) in [
        ("GetThing", "../things/a.md#getthing", "GetThing"),
        ("Region", "../types.md#region", "Region"),
        ("format:region", "../formats.md#region", "Region"),
        (
            "format:lists",
            "https://example.org/lists#here",
            "format:lists",
        ),
        ("flow:drawing", "../types.md#drawing", "flow:drawing"),
    ] {
        has(
            &page,
            &format!("<li id=\"{name}\"><a href=\"{address}\">{text}</a></li>"),
        );
        assert_eq!(page.matches(&format!("id=\"{name}\"")).count(), 1);
    }
    assert!(!page.contains("page:marks"));
}

#[test]
fn everything_unknown_is_listed() {
    let book = Book::new().with("things.md", "# Things\n");
    let page = book
        .with("unknown.md", "# Unknown\n\n{{unknowns}}")
        .page("unknown.md");
    has(
        &page,
        "<details class=\"fold unknowns\"><summary>The page things.md <span class=\"count\">3</span></summary>",
    );
    has(
        &page,
        "GetPoints</a><ul><li>Request: the field at 40.</li></ul>",
    );
    has(&page, "GetName</a><ul><li>Who names it.</li></ul>");
    has(
        &page,
        "SetThings</a><ul><li>Request: the field at 36 + 4n.</li></ul>",
    );
    has(
        &page,
        "Mode</a><ul><li>Values, <code>2</code>: Taken.</li></ul>",
    );
    has(&page, "Tags</a><ul><li>What the other bits do.</li></ul>");
}

#[test]
fn the_pages_are_listed_by_what_hands_them_out() {
    let page = Book::new().with("pages.md", "{{pages}}").page("pages.md");
    has(
        &page,
        "<li><span><a href=\"things/a.md#getboard\">GetBoard</a><span class=\"pill session\">session port</span></span>\
        <ul><li><a href=\"formats.md#board\">Board</a></li></ul></li>",
    );
}

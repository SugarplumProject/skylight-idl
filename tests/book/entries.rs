//! The entries of routines, types and formats, and what every page gets.

use crate::{Book, FORMATS, ROUTINES, below, entry, has};

fn routine(name: &str) -> String {
    below(&Book::new().page("things/a.md"), name).to_owned()
}

fn ty(name: &str) -> String {
    below(&Book::new().page("types.md"), name).to_owned()
}

fn format(name: &str) -> String {
    below(&Book::new().page("formats.md"), name).to_owned()
}

#[test]
fn a_page_gets_its_entries() {
    let pages = Book::new().build().unwrap().concat();
    assert!(!pages.contains("{{"));
    assert_eq!(
        pages.matches("<div class=\"entry\">").count(),
        ROUTINES.len() + FORMATS.len() + 7
    );
    // A theme of mdBook has these names.
    for text in pages.split("class=\"").skip(1) {
        let (names, _) = text.split_once('"').unwrap();
        let taken = [
            "light", "rust", "coal", "navy", "ayu", "js", "content", "page", "header", "section",
        ];
        assert!(
            names.split(' ').all(|name| !taken.contains(&name)),
            "{names}"
        );
    }
}

#[test]
fn a_routine_says_what_it_is() {
    let get = routine("GetThing");
    has(
        &get,
        "<div class=\"chips\"><code>100</code><span class=\"pill connection\">connection port</span><span class=\"samples\">3 samples</span></div>\n<p>Gets a thing.</p>",
    );
    has(
        &get,
        "<p class=\"head\"><span class=\"dir\" aria-hidden=\"true\">→</span> Request <span class=\"size\">36 bytes</span></p>",
    );
    has(
        &get,
        "<b>Thing</b> <samp><a href=\"../types.md#thingid\">ThingId</a></samp><samp>u32</samp></span>",
    );
    has(
        &get,
        "<details class=\"seen\"><summary>Seen</summary><small>1 in all 2</small></details>",
    );
    has(
        &get,
        "<ul><li><code>1000</code><span>No such <b>Thing</b>.&nbsp;<span class=\"ev\"",
    );
    has(&get, "<small>Seen: 1 of 3</small>");
    has(
        &get,
        "<li id=\"getthing-answer\">A server <strong>MUST</strong> answer. The client waits.&nbsp;<span",
    );
    has(
        &get,
        "<summary>What Big Sur does <span class=\"count\">1</span></summary>",
    );
    // Nothing answers it.
    has(
        &routine("SetName"),
        "<span class=\"pill plain\">one-way, no reply</span><span class=\"ev\" role=\"img\" aria-label=\"run: ",
    );
    has(
        &routine("GetBoard"),
        "Request <span class=\"size\">no arguments · 24 bytes",
    );
    has(&routine("GetBoard"), "Sent with <code>MOVE_SEND</code>.");
    has(
        &routine("SetArea"),
        "Reply <span class=\"size\">status only · 36 bytes",
    );
}

#[test]
fn a_length_that_varies_moves_the_next_fields() {
    let set = routine("SetThings");
    has(
        &set,
        "<span class=\"off\">36 + 4n</span><span class=\"what\"><b class=\"nameless\">Unknown</b> <samp>u32</samp></span>\
        <span class=\"means\">Not known.<details class=\"seen\"><summary>Notes</summary><small>Perhaps 1.</small></details></span>",
    );
    has(&set, "<p class=\"wire note\"><i>n</i> is <b>Count</b>.</p>");
    has(
        &routine("DrawArea"),
        "<div class=\"b num\" style=\"flex-grow:24\" title=\"Shape, length varies at 36\">",
    );
    // The numbers in front of a string are fields too.
    let get = routine("GetName");
    for name in ["Name offset", "Name length", "Name"] {
        has(&get, &format!("<b>{name}</b>"));
    }
    has(&get, "<small>ab in 1, empty in 2</small>");
}

#[test]
fn an_example_is_taken_apart() {
    let get = routine("GetThing");
    has(
        &get,
        "<details class=\"ex\"><summary>Example</summary><p class=\"note\">",
    );
    has(&get, "<small>Header: <b>id 100</b></small></div>");
    has(&get, "<small>Thing: <b>7</b></small></div>");
    has(&routine("SetArea"), "<div class=\"x mem wide\"><samp>");
}

#[test]
fn a_type_says_what_it_is() {
    has(
        &ty("Mode"),
        "<div class=\"chips\"><span class=\"pill plain\">enum</span><code>u8</code></div>",
    );
    has(
        &ty("Mode"),
        "<li class=\"unk\"><span class=\"off\">2</span><span class=\"what\"><b class=\"nameless\">Not known</b></span><span class=\"means\">Taken.</span>",
    );
    has(
        &ty("Mode"),
        "Used by <span class=\"count\">1</span></summary><ul><li><a href=\"things/a.md#getthing\">GetThing</a></li></ul>",
    );
    let tags = ty("Tags");
    has(
        &tags,
        "Called <code>CGThing&lt;Tags&gt;</code> in a header from the community, CGS&amp;Thing.h",
    );
    has(
        &tags,
        "<p class=\"head\">Bits</p><ul class=\"wire values\"><li class=\"num\"><span class=\"off\">11</span><span class=\"what\"><b>STICKY</b> <samp>kCGStay</samp></span>",
    );
    has(
        &tags,
        "<dl class=\"life\"><dt>Made by</dt><dd>The server.</dd><dt>Ends with</dt><dd>Never.</dd><dt>After that</dt><dd>Nothing.&nbsp;<span",
    );
    has(
        &ty("Point"),
        "Fields <span class=\"size\">8 bytes</span></p><ul class=\"wire\"><li class=\"num\"><span class=\"off\">0</span><span class=\"what\"><b>X</b> <samp>i32</samp></span>",
    );
    has(&ty("PropertyList"), "<code>bplist00</code>");
    has(
        &ty("PropertyList"),
        "<a href=\"https://example.org/lists#here\">list</a>",
    );
}

#[test]
fn a_format_has_its_parts() {
    let board = format("Board");
    has(
        &board,
        "<div class=\"chips\"><span class=\"pill plain\">memory</span><span class=\"pill plain\">server → client</span><span class=\"samples\">0x40 bytes</span></div>",
    );
    has(
        &board,
        "<dt>Size we make</dt><dd>0x40, our choice</dd><dt>Bytes the client maps</dt><dd>0x20&nbsp;<span",
    );
    has(&board, "<i>0x1c</i><span>Not decoded</span>");
    has(
        &format("Event stream"),
        "<ul class=\"cases\"><li><code>0</code><span>An <a href=\"#event\">event</a>.&nbsp;<span",
    );
    has(&format("Wakeup"), "<b>Header bits</b>");
    let region = format("Region");
    has(&region, "aria-label=\"A rectangle from x ");
    has(&region, "<strong>INT_MIN</strong>");
}

#[test]
fn a_page_with_two_views_has_a_switch() {
    let page = Book::new().page("things/a.md");
    let (before, _) = page.split_once("\n## ").unwrap();
    assert!(
        before.starts_with("# Things\n\n<fieldset class=\"view\">"),
        "{before}"
    );
    assert_eq!(
        (
            page.matches("<fieldset").count(),
            page.matches("class=\"legend\"").count()
        ),
        (1, 1)
    );
    // The notes, and not the events, start with fields at offsets.
    for (name, number) in [("Wakeup", 0), ("Notification", 1)] {
        let old = entry("format", name, name);
        let book = Book::new()
            .replace(&old, "")
            .with("alone.md", &format!("# Alone\n\n{old}"));
        let page = book.page("alone.md");
        assert_eq!(
            (
                page.matches("<fieldset").count(),
                page.matches("class=\"legend\"").count()
            ),
            (number, 1),
            "{name}"
        );
    }
}

#[test]
fn every_page_with_a_mark_has_the_legend() {
    let text = "# Page\n\nSeen. [mac]\n";
    let book = Book::new()
        .with("other.md", text)
        .with("reading.md", text)
        .with("without.md", "# Page\n\nSeen.\n");
    let page = book.page("other.md");
    assert!(
        page.starts_with("# Page\n\n<p class=\"legend\"><span><span class=\"ev\""),
        "{page}"
    );
    has(
        &page,
        "<a href=\"reading.md#marks\">More</a></p>\n\nSeen.&nbsp;<span",
    );
    // This one explains them itself.
    assert!(
        book.page("reading.md")
            .starts_with("# Page\n\nSeen.&nbsp;<span")
    );
    assert_eq!(book.page("without.md"), "# Page\n\nSeen.\n");
}

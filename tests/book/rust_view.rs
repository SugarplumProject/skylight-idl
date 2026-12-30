//! The view of a message as a struct of Rust.

use std::fs;
use std::path::Path;

use crate::{Book, below, has};

/// The Rust views in a page without their tags, one line for each of their lines. An offset is in front of a field.
fn lines(page: &str) -> String {
    /// The text of some HTML.
    fn text(html: &str) -> String {
        let (first, rest) = html.split_once('<').unwrap_or((html, ""));
        let behind = |tag: &str| tag.split_once('>').map(|(_, text)| text.to_owned());
        let rest: String = rest.split('<').filter_map(behind).collect();
        let text = first.to_owned() + &rest;
        text.replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
    }

    let views = page.split("<div class=\"rust-view\"><samp").skip(1);
    let lines = views.flat_map(|view| {
        let (code, _) = view.split_once("</samp>").unwrap();
        let lines = code.split("<span class=\"ln").skip(1);
        lines.map(|line| text(line.split_once('>').unwrap().1).trim_end().to_owned() + "\n")
    });
    lines.collect()
}

fn view(path: &str, name: &str) -> String {
    lines(below(&Book::new().page(path), name))
}

fn routine(name: &str) -> String {
    view("things/a.md", name)
}

#[test]
fn a_message_is_a_struct() {
    assert_eq!(
        routine("GetThing"),
        "pub struct GetThing {\n32pub thing: ThingId,\n}\n\
         GetThing {\nthing: ThingId(7),\n}\n\
         pub struct GetThingReply {\n36pub mode: Mode,\n}\n\
         GetThingReply {\nmode: Mode::ON,\n}\n"
    );
    // One with nothing in it has no braces, and an empty reply is no struct.
    has(&routine("GetBoard"), "pub struct GetBoard;\n");
    has(&routine("SetArea"), "\n()\n");
}

#[test]
fn a_number_for_another_field_is_none() {
    let set = routine("SetThings");
    has(
        &set,
        "{\n36pub things: Vec<ThingId>, // count at 32\n36 + 4npub unknown_36: u32, // not known\n}\n",
    );
    let get = routine("GetName");
    has(&get, "pub name: String, // length at 40\n");
    has(&get, "pub tags: Tags,\n");
    has(&get, "\nname: \"ab\".into(),\n");
    has(&get, "\ntags: Tags::from_bits_retain(");
    let get = routine("GetPoints");
    has(&get, "pub unknown_40: [u32; 2], // not known\n");
    has(&get, "\nfrom: Point { x: ");
    has(&get, "pub points: Vec<Point>, // in memory; count at ");
    has(
        &routine("SetArea"),
        "pub area: Region, // in memory; size at 52\n",
    );
}

#[test]
fn a_record_is_a_struct_of_its_first_fields() {
    let page = view("formats.md", "Notification");
    has(
        &page,
        "pub struct NotificationRecord {\n0pub kind: u32, // `type` in the definition\n4pub sequence: u32,\n8pub rest: Vec<u8>,\n}\n",
    );
    has(&page, "\nrest: /* the rest */,\n}\n");
    assert_eq!(view("formats.md", "Wakeup"), "");
}

/// The view of a reply with these fields. `words` is what an example has in them.
#[track_caller]
fn reply(folder: &str, fields: &str, words: &[&str]) -> String {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(folder);
    let _ = fs::remove_dir_all(&root);
    let size = 36 + 4 * words.len();
    let routine =
        format!("/// Gets.\nroutine Get = 1 on session {{\n    reply {{\n{fields}\n    }}\n}}\n");
    let vector = format!(
        "[[vector]]\nname = \"one\"\ntitle = \"one\"\nfrom = \"constructed\"\nevidence = \"binary\"\n\
         request = \"12110000 18000000 00000000 00000000 00000000 01000000\"\n\
         reply = \"12000000 {size:02x}000000 {} 65000000 00000000 01000000 00000000 {}\"\n",
        ["00000000"; 3].join(" "),
        words.join(" ")
    );
    let mode = "/// How.\n#[binary]\nenum Mode: i32 {\n    #[binary] ON = 1,\n    /// Off.\n    #[binary] _ = 2,\n    /// Any.\n    #[binary] others,\n}\n";
    let table = "subsystem\tmsgh_id\treply_id\troutine\targc\tdescr_count\tmax_reply_size\tmin_request_size\tmax_request_size\trequest_size_kind\trequest_complex\n";
    let row = format!("S\t1\t101\tGet\t1\t0\t{size}\t24\t24\tfixed\tno\n");
    for (path, text) in [
        ("definitions/syntax.sky", "syntax 2;\n".to_owned()),
        ("definitions/recordings.toml", String::new()),
        ("definitions/routines/things/Get.sky", routine),
        ("definitions/types/Mode.sky", mode.to_owned()),
        (
            "definitions/types/Level.sky",
            "/// Which.\n#[binary]\nid Level: i32;\n".to_owned(),
        ),
        ("definitions/vectors/Get.toml", vector),
        ("table.tsv", format!("{table}{row}")),
    ] {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let mut book = Book::new();
    book.root = root.to_str().unwrap().to_owned();
    book.pages = vec![
        ("a.md".to_owned(), "## Get\n\n{{routine Get}}\n".to_owned()),
        ("types.md".to_owned(), "{{types}}".to_owned()),
    ];
    book.options["topics"] = serde_json::json!({"page:marks": "a.md#marks"});
    let lines = lines(&book.page("a.md"));
    lines.replace("pub struct Get;\nGet\n", "")
}

#[test]
fn a_reply_of_one_bool_is_one() {
    let shown = reply(
        "one_bool",
        "/// Whether there is one.\n#[recorded] is: Bool<u8>,",
        &["01000000"],
    );
    assert_eq!(shown, "bool\ntrue\n");
    // With another field it is not alone.
    let fields = "/// Whether there is one.\n#[recorded] is: Bool<u32>,\n#[recorded] mode: Mode,";
    let shown = reply("two_fields", fields, &["00000000", "02000000"]);
    has(&shown, "36pub is: bool,\n40pub mode: Mode,\n");
    // A value without a name is a number.
    has(&shown, "\nis: false,\nmode: Mode(2),\n");
}

#[test]
fn a_number_that_can_mean_none_is_an_option() {
    let fields = "#[recorded, none = -1] one: Level,\n#[recorded, none = min] two: Mode,\n/// It.\n#[recorded, plain, none = max] three: f32,\n/// It.\n#[recorded, plain] all: [f32; 2],";
    let words = ["ffffffff", "01000000", "ffff7f7f", "0000803f", "0000807f"];
    let shown = reply("none", fields, &words);
    has(
        &shown,
        "36pub one: Option<Level>, // None is -1\n40pub two: Option<Mode>, // None is -2147483648\n",
    );
    has(
        &shown,
        "\none: None,\ntwo: Some(Mode::ON),\nthree: None,\nall: [1.0, f32::INFINITY],\n",
    );
}

#[test]
fn a_struct_has_a_link_to_ours() {
    let mut book = Book::new();
    assert!(!book.page("things/a.md").contains("search="));
    book.options["rust-docs"] = "https://example.org/index.html".into();
    has(
        &book.page("things/a.md"),
        "<p class=\"note\">In our code: <a href=\"https://example.org/index.html?search=struct:GetThingReply&amp;go_to_first=true\">GetThingReply</a></p>",
    );
}

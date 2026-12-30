//! The preprocessor of mdBook, with a made-up book about the definitions in `tests/data`.

mod entries;
mod lists;
mod mistakes;
mod rust_view;

use serde_json::{Value, json};
use skylight_idl::book::{BookError, preprocess, supports};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data");

const ROUTINES: [&str; 9] = [
    "DrawArea",
    "SetArea",
    "GetBoard",
    "GetEvents",
    "GetName",
    "GetPoints",
    "GetThing",
    "SetName",
    "SetThings",
];
/// The formats, and their headings.
const FORMATS: [(&str, &str); 7] = [
    ("Board", "Board"),
    ("Event", "Event"),
    ("EventStream", "Event stream"),
    ("Notification", "Notification"),
    ("Region", "Region"),
    ("ThingEvents", "Thing events"),
    ("Wakeup", "Wakeup"),
];

/// A book, with the paths of its pages and their texts.
#[derive(Clone)]
struct Book {
    /// The folder that has the definitions.
    root: String,
    pages: Vec<(String, String)>,
    options: Value,
}

fn entry(kind: &str, name: &str, heading: &str) -> String {
    format!("## {heading}\n\n{{{{{kind} {name}}}}}\n\n")
}

impl Book {
    /// A book that shows every definition once.
    fn new() -> Self {
        let routines = ROUTINES.map(|name| entry("routine", name, name));
        let formats = FORMATS.map(|(name, heading)| entry("format", name, heading));
        let options = json!({
            "command": "skylight-idl book",
            "definitions": "definitions",
            "topics": {
                "format:lists": "https://example.org/lists#here",
                "page:marks": "reading.md#marks",
                "page:not-typed": "not-typed.md#seen",
            },
            "statuses": ["done", "open"],
            "subsystems": [{ "name": "S", "port": "connection" }],
        });
        let pages = [
            ("things/a.md", format!("# Things\n\n{}", routines.concat())),
            ("types.md", "# Types\n\n{{types}}".to_owned()),
            ("formats.md", format!("# Formats\n\n{}", formats.concat())),
        ];
        Self {
            root: ROOT.to_owned(),
            pages: pages.map(|(path, text)| (path.to_owned(), text)).to_vec(),
            options,
        }
    }

    /// The same with one more page.
    fn with(mut self, path: &str, text: &str) -> Self {
        self.pages.push((path.to_owned(), text.to_owned()));
        self
    }

    /// The same with another text in one place.
    #[track_caller]
    fn replace(mut self, old: &str, new: &str) -> Self {
        let mut pages = self.pages.iter_mut();
        let page = pages.find(|(_, text)| text.contains(old));
        let (_, text) = page.expect("a page with this text");
        *text = text.replacen(old, new, 1);
        self
    }

    /// What mdBook sends.
    fn sent(&self) -> Value {
        let chapters = self.pages.iter().map(|(path, text)| {
            json!({"Chapter": {"name": format!("The page {path}"), "content": text, "path": path, "sub_items": []}})
        });
        json!([
            {"root": self.root, "config": {"preprocessor": {"definitions": self.options}}, "renderer": "html"},
            {"items": chapters.collect::<Vec<_>>(), "other": 1.0},
        ])
    }

    fn build(&self) -> Result<Vec<String>, String> {
        let error = |error: BookError| match error {
            BookError::Definitions(problems) => format!("{problems:?}"),
            other => other.to_string(),
        };
        let book = preprocess(&self.sent().to_string()).map_err(error)?;
        let book: Value = serde_json::from_str(&book).expect("JSON");
        assert_eq!(book["other"], json!(1.0));
        let items = book["items"].as_array().expect("the pages");
        let text = |item: &Value| {
            item["Chapter"]["content"]
                .as_str()
                .expect("a text")
                .to_owned()
        };
        Ok(items.iter().map(text).collect())
    }

    /// The new text of a page.
    #[track_caller]
    fn page(&self, path: &str) -> String {
        let pages = self.build().expect("a book");
        let index = self.pages.iter().position(|(own, _)| own == path);
        pages[index.expect("a page with this path")].clone()
    }

    #[track_caller]
    fn fails(&self, expected: &str) {
        let error = self.build().expect_err("an error");
        assert!(error.contains(expected), "{expected:?} is not in {error:?}");
    }
}

/// The part of a page below one heading.
#[track_caller]
fn below<'a>(page: &'a str, heading: &str) -> &'a str {
    let start = format!("## {heading}\n\n");
    let (_, text) = page.split_once(&start).expect("this heading");
    text.split_once("\n## ").map_or(text, |(text, _)| text)
}

#[track_caller]
fn has(page: &str, text: &str) {
    assert!(page.contains(text), "{text} is not in {page}");
}

#[test]
fn only_html_can_show_it() {
    assert!(supports("html"));
    assert!(!supports("markdown"));
}

#[test]
fn other_items_and_unwritten_chapters_stay() {
    let mut sent = Book::new().sent();
    let items = sent[1]["items"].as_array_mut().unwrap();
    // Pages below another one are found too.
    let below = std::mem::replace(
        items,
        vec![
            json!("Separator"),
            json!({"PartTitle": "A part"}),
            json!({"Chapter": {"name": "Not written", "content": "[mac]", "path": null, "sub_items": []}}),
        ],
    );
    items.push(json!({"Chapter": {"name": "Top", "content": "[mac]", "path": "top.md", "sub_items": below}}));
    let book: Value = serde_json::from_str(&preprocess(&sent.to_string()).unwrap()).unwrap();
    let items = book["items"].as_array().unwrap();
    assert_eq!(items[..3], sent[1]["items"].as_array().unwrap()[..3]);
    has(
        items[3]["Chapter"]["content"].as_str().unwrap(),
        "class=\"ev\"",
    );
    let below = &items[3]["Chapter"]["sub_items"][0]["Chapter"]["content"];
    has(below.as_str().unwrap(), "<div class=\"entry\">");
}

#[test]
fn what_is_no_book_is_an_error() {
    for (input, expected) in [
        ("", "can't read what mdBook sent: "),
        ("{}", "it is no list"),
        ("[1]", "it is no pair"),
        ("[{}, {}]", "[preprocessor.definitions]: "),
    ] {
        let error = preprocess(input).unwrap_err().to_string();
        assert!(error.contains(expected), "{error}");
    }
}

/// mdBook and its themes have styles for these classes, which would change an entry.
#[test]
fn no_class_is_the_name_of_a_theme() {
    const TAKEN: [&str; 10] = [
        "light", "rust", "coal", "navy", "ayu", "js", "content", "page", "header", "section",
    ];
    let lists = "{{routines}}\n\n{{pages}}\n\n{{unknowns}}\n\n{{find}}";
    let pages = Book::new().with("lists.md", lists).build().expect("a book");
    let pages = pages.concat();
    let classes = pages.split("class=\"").skip(1);
    let classes: Vec<_> = classes
        .filter_map(|text| text.split_once('"'))
        .flat_map(|(names, _)| names.split(' '))
        .collect();
    assert!(classes.contains(&"entry") && classes.contains(&"find"));
    for name in TAKEN {
        assert!(!classes.contains(&name), "{name}");
    }
}

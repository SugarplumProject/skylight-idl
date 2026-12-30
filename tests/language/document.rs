//! The examples of the specification itself, read out of the document.

use skylight_idl::diagnostic::Color;
use skylight_idl::source::Source;

use crate::support::Place::{self, *};
use crate::support::{diagnostics, errors, examples, formatted, parsed};

fn document() -> String {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/SYNTAX.md");
    std::fs::read_to_string(path).expect("the specification")
}

/// The code blocks of a part of the document, each with its language.
fn blocks(text: &str) -> Vec<(&str, &str)> {
    let mut blocks = Vec::new();
    let mut rest = text;
    while let Some((_, after)) = rest.split_once("\n```") {
        let (language, after) = after.split_once('\n').expect("a code block has a line");
        let (block, after) = after.split_once("```").expect("a code block has an end");
        blocks.push((language, block));
        rest = after;
    }
    blocks
}

/// The part from one text up to another one.
fn part<'a>(document: &'a str, from: &str, to: &str) -> &'a str {
    let (_, part) = document.split_once(from).expect(from);
    part.split_once(to).expect(to).0
}

#[test]
fn section_12_each_error_is_the_one_in_the_document() {
    let document = document();
    let part = part(
        &document,
        "\nSome errors, each with its file.",
        "\nThe checks of **C2**",
    );
    let blocks = blocks(part);
    assert_eq!(blocks.len(), 34);
    for pair in blocks.chunks(2) {
        let [("rust", file), ("text", error)] = pair else {
            panic!("a file and then its error: {pair:?}");
        };
        let found: Vec<_> = errors(file)
            .iter()
            .map(|error| error.replacen(": ", ": error: ", 1))
            .collect();
        assert_eq!(found, [error.trim_end()], "{file}");
    }
}

#[test]
fn e1_the_errors_are_shown_as_in_the_document() {
    let document = document();
    let part = part(&document, "\n**E1**", "\n**E2**");
    let field = "#[recorded] x: Points<f32>,";
    for ((_, shown), piece) in blocks(part).into_iter().zip([
        format!("#[recorded] thing: ThingId\n{field}"),
        format!("#[recorded] thing: ThingId,\n{field}\n{field}"),
    ]) {
        let source = Source::new("routines/things/MoveThing.sky", Request.file(&piece));
        let found = diagnostics(source.text());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].render(&source, Color::Off), shown);
    }
}

/// Each piece of code before section 12, put into a place where it fits, is in the form that the formatter writes.
#[test]
fn the_code_in_the_document_is_formatted() {
    const HOLDS: &str = "#[binary] \"A.\" holds {\n    ";
    let document = document();
    let part = part(&document, "\n## 1 ", "\n## 12 ");
    let mut not_found = Vec::new();
    for (language, block) in blocks(part) {
        // A piece with an ellipsis is only a sketch.
        if language != "rust" || block.contains('…') {
            continue;
        }
        let places = [
            File, Routine, Request, Rules, Enum, Layout, Record, Shmem, Facts,
        ];
        let condition = format!("{HOLDS}{}\n}},", block.trim_end().replace('\n', "\n    "));
        let found = places
            .iter()
            .map(|place: &Place| place.file(block))
            .chain([Facts.file(&condition)])
            .find(|text| {
                errors(text).iter().all(|error| {
                    // A piece is not a whole definition.
                    ["no other field", "no layout", "say what comes back"]
                        .iter()
                        .any(|known| error.contains(known))
                })
            });
        match found {
            Some(text) => assert_eq!(formatted(&text), text),
            None => not_found.push(block),
        }
    }
    assert!(
        not_found.is_empty(),
        "no place for:\n{}",
        not_found.join("\n---\n")
    );
}

#[test]
fn the_examples_are_right_and_formatted() {
    let examples = examples();
    assert_eq!(examples.len(), 24);
    for (name, text) in examples {
        let file = parsed(&text);
        assert_eq!(
            skylight_idl::checks::check(&file, Some(&name)),
            [],
            "{name}"
        );
        assert_eq!(formatted(&text), text, "{name}");
    }
}

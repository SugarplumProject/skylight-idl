//! What can stand where: each text, evidence, attribute and block in each place (rules A3, A6, G3 and M6). The tables say
//! it once more, as the document does.

use skylight_idl::parser::parse;
use skylight_idl::source::Source;
use skylight_idl::words::AttributeWord::{self, *};
use skylight_idl::words::BlockWord::{self, *};
use skylight_idl::words::Word;

use crate::support::Place;
use crate::support::errors;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Need {
    Needed,
    Optional,
    Never,
}

/// Something with a front: where it is, what is before and behind its front, its text, its evidence and its attributes.
type Row = (
    Place,
    (&'static str, &'static str),
    Need,
    Need,
    &'static [AttributeWord],
);

const FRONTS: &[Row] = {
    use Need::{Needed, Never, Optional};
    &[
        (
            Place::File,
            ("", "routine MoveThing = 1 on session -> none;"),
            Needed,
            Optional,
            &[Client],
        ),
        (
            Place::File,
            ("/// A.\nroutine MoveThing = 1 on session -> ", "none;"),
            Never,
            Optional,
            &[],
        ),
        (
            Place::File,
            ("", "id ThingId: u32;"),
            Needed,
            Needed,
            &[Hex, Tally, Apple, Source, FoundIn],
        ),
        (
            Place::File,
            ("", "unit Points;"),
            Needed,
            Needed,
            &[Hex, Tally, Apple, Source, FoundIn],
        ),
        (
            Place::File,
            ("", "record Thing from server;"),
            Optional,
            Optional,
            &[],
        ),
        (
            Place::Request,
            ("", "a: u32,"),
            Optional,
            Needed,
            &[Unknown, Ignored, Plain, Hex, Tally, Max, None, Note],
        ),
        (
            Place::Struct,
            ("", "a: u32,"),
            Optional,
            Needed,
            &[Unknown, Plain, Hex, None],
        ),
        (
            Place::Layout,
            ("", "a: u32,"),
            Optional,
            Needed,
            &[Unknown, Plain, Hex, None, Offset, Bits, Events, Seen, Note],
        ),
        (
            Place::Layout,
            ("#[binary] a: u32 { ", "1 },"),
            Needed,
            Needed,
            &[],
        ),
        (
            Place::Enum,
            ("", "A = 1,"),
            Optional,
            Needed,
            &[Unknown, Apple],
        ),
        (
            Place::Flags,
            ("", "A = 1 << 1,"),
            Optional,
            Needed,
            &[Unknown, Apple],
        ),
        (Place::Enum, ("", "others,"), Needed, Needed, &[]),
        (Place::Errors, ("", "1,"), Needed, Needed, &[InRecordings]),
        (Place::Facts, ("", "\"A.\","), Never, Needed, &[]),
        (
            Place::Rules,
            ("", "server may a { \"A.\" }"),
            Needed,
            Needed,
            &[],
        ),
        (
            Place::Enum,
            ("", "lifetime { made_by: \"A.\" }"),
            Never,
            Needed,
            &[],
        ),
        (
            Place::Shmem,
            ("", "page { port: MoveThing.a }"),
            Never,
            Needed,
            &[OurSize],
        ),
        (
            Place::Record,
            ("", "layout \"A\" { #[binary] a: u32 }"),
            Optional,
            Never,
            &[Folded, Events],
        ),
        // The other blocks, and what has nothing in front of it but comments.
        (
            Place::Routine,
            ("", "request { #[binary] a: u32 }"),
            Never,
            Never,
            &[],
        ),
        (
            Place::Routine,
            ("", "errors { /// A.\n#[binary] 1 }"),
            Never,
            Never,
            &[],
        ),
        (
            Place::Routine,
            ("", "facts { #[binary] \"A.\" }"),
            Never,
            Never,
            &[],
        ),
        (
            Place::Routine,
            ("", "rules { /// A.\n#[binary] server may a { \"A.\" } }"),
            Never,
            Never,
            &[],
        ),
        (
            Place::Routine,
            ("", "unknowns { \"A.\" }"),
            Never,
            Never,
            &[],
        ),
        (Place::Record, ("", "examples { \"A\" }"), Never, Never, &[]),
        (
            Place::Routine,
            ("unknowns { ", "\"A.\" }"),
            Never,
            Never,
            &[],
        ),
        (Place::Record, ("examples { ", "\"A\" }"), Never, Never, &[]),
        (
            Place::Facts,
            (
                "#[binary] \"A.\" holds { ",
                "{ a: 1 } => { b: 2 } count 3 },",
            ),
            Never,
            Never,
            &[],
        ),
    ]
};

/// An attribute as it is written, with the ones that have to come with it.
const fn written(word: AttributeWord) -> &'static str {
    match word {
        Unknown => "unknown",
        Ignored => "ignored",
        Plain => "plain",
        InRecordings => "in_recordings",
        Hex => "hex",
        Tally => "tally",
        Max => "max = 1",
        None => "none = 1",
        Offset => "offset = 1",
        Bits => "bits(0..=1)",
        OurSize => "our_size",
        Folded => "folded",
        Apple => "apple = \"A\"",
        Source => "source = header",
        FoundIn => "found_in = \"A\"",
        Client => "client = \"A\"",
        Events => "events = \"A\"",
        Seen => "seen = \"A\"",
        Note => "note = \"A\"",
    }
}

#[test]
fn a3_and_a6_what_stands_in_front_of_what() {
    for (place, (before, behind), text, evidence, attributes) in FRONTS {
        let text_of = |is_there: bool| if is_there { "\n/// T.\n" } else { "" };
        let with = |has_text: bool, attributes: &[&str]| {
            let attributes = if attributes.is_empty() {
                String::new()
            } else {
                format!("#[{}] ", attributes.join(", "))
            };
            let front = text_of(has_text).to_owned() + &attributes;
            errors(&place.file(&format!("{before}{front}{behind}")))
        };
        let has_text = *text == Need::Needed;
        let words: &[&str] = if *evidence == Need::Needed {
            &["binary"]
        } else {
            &[]
        };
        assert_eq!(with(has_text, words), [""; 0], "{behind}");
        // The text and the evidence, there and not there.
        assert_eq!(
            with(!has_text, words).is_empty(),
            *text == Need::Optional,
            "{behind}"
        );
        let other: &[&str] = if words.is_empty() { &["binary"] } else { &[] };
        assert_eq!(
            with(has_text, other).is_empty(),
            *evidence == Need::Optional,
            "{behind}"
        );
        for attribute in AttributeWord::ALL {
            let all = [words, &[written(*attribute)]].concat();
            let errors = with(has_text, &all);
            if attributes.contains(attribute) {
                // Some need another one, or no type, but none is in the wrong place.
                let wrong = format!("has no `{attribute}`");
                assert!(
                    errors.iter().all(|error| !error.ends_with(&wrong)),
                    "{behind}: {errors:?}"
                );
            } else {
                assert!(!errors.is_empty(), "`{attribute}` in front of {behind}");
            }
        }
    }
}

/// A block as it is written.
const fn block(word: BlockWord) -> &'static str {
    match word {
        Request => "request { #[binary] a: u32 }",
        Reply => "reply { #[binary] a: u32 }",
        Errors => "errors { /// A.\n#[binary] 1 }",
        Facts => "facts { #[binary] \"A.\" }",
        Rules => "rules { /// A.\n#[binary] server may a { \"A.\" } }",
        Unknowns => "unknowns { \"A.\" }",
        Lifetime => "#[binary] lifetime { made_by: \"A.\" }",
        Page => "#[binary] page { port: MoveThing.a }",
        Layout => "layout \"A\" { #[binary] a: u32 }",
        Examples => "examples { \"A\" }",
    }
}

#[test]
fn which_blocks_are_in_what() {
    let of_type: &[BlockWord] = &[Lifetime, Facts, Rules, Unknowns];
    let of_format: &[BlockWord] = &[Layout, Examples, Facts, Rules, Unknowns];
    let routine = "/// A.\nroutine MoveThing = 1 on session";
    let rows: [(&str, &[BlockWord]); 10] = [
        (routine, &[Request, Reply, Errors, Facts, Rules, Unknowns]),
        ("/// A.\n#[binary]\nstruct Frame", of_type),
        ("/// A.\n#[binary]\nid ThingId: u32", of_type),
        ("/// A.\n#[binary]\nflags Tags: u32", of_type),
        ("/// A.\n#[binary]\nblob Data: bplist00", of_type),
        ("/// A.\n#[binary]\nunit Points", &[Facts, Rules, Unknowns]),
        ("message Thing from server", of_format),
        ("record Thing from server", of_format),
        ("encoding Thing from server", of_format),
        (
            "shmem Board from server",
            &[Page, Layout, Examples, Facts, Rules, Unknowns],
        ),
    ];
    for (head, allowed) in rows {
        for word in BlockWord::ALL {
            // Only the grammar, as some of these files have too little in them.
            let text = format!("{head} {{\n{}\n}}\n", block(*word));
            let result = parse(&Source::new("test.sky", text.as_str()));
            assert_eq!(result.is_ok(), allowed.contains(word), "{text}");
        }
    }
}

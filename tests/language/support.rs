//! What the tests share.

use skylight_idl::ast::File;
use skylight_idl::checks::check as check_file;
use skylight_idl::diagnostic::{Color, Diagnostic};
use skylight_idl::formatter::format;
use skylight_idl::parser::parse;
use skylight_idl::source::Source;

/// Where in a file a piece of it stands.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Place {
    File,
    Routine,
    Request,
    Errors,
    Facts,
    Rules,
    Struct,
    Enum,
    Flags,
    Record,
    Layout,
    Shmem,
}

impl Place {
    /// The lines around the piece. Each level has four spaces more.
    const fn around(self) -> &'static [&'static str] {
        const ROUTINE: &str = "/// Moves.\nroutine MoveThing = 1 on session -> none {";
        const RECORD: &str = "record Thing from server {";
        match self {
            Self::File => &[],
            Self::Routine => &[ROUTINE],
            Self::Request => &[ROUTINE, "request {"],
            Self::Errors => &[ROUTINE, "errors {"],
            Self::Facts => &[ROUTINE, "facts {"],
            Self::Rules => &[ROUTINE, "rules {"],
            Self::Struct => &["/// A frame.\n#[binary]\nstruct Frame {"],
            Self::Enum => &["/// A mode.\n#[binary]\nenum Mode: u32 {"],
            Self::Flags => &["/// Tags.\n#[binary]\nflags Tags: u32 {"],
            Self::Record => &[RECORD],
            Self::Layout => &[RECORD, "layout \"All\" {"],
            Self::Shmem => &["shmem Board from server {"],
        }
    }

    /// A whole file with the piece in it.
    pub(crate) fn file(self, piece: &str) -> String {
        let around = self.around();
        let mut lines = Vec::new();
        let mut add = |text: &str, depth: usize| {
            for line in text.lines() {
                let indent = if line.is_empty() { 0 } else { depth * 4 };
                lines.push(format!("{:indent$}{line}", ""));
            }
        };
        for (depth, opening) in around.iter().enumerate() {
            add(opening, depth);
        }
        add(piece, around.len());
        for depth in (0..around.len()).rev() {
            add("}", depth);
        }
        lines.join("\n") + "\n"
    }
}

/// The tree of a text without errors.
#[track_caller]
pub(crate) fn parsed(text: &str) -> File {
    let source = Source::new("test.sky", text);
    match parse(&source) {
        Ok(file) => file,
        Err(error) => panic!("{}\n{text}", error.render(&source, Color::Off)),
    }
}

/// Everything that is wrong with a text: one error in its grammar, or all that the checks find.
pub(crate) fn diagnostics(text: &str) -> Vec<Diagnostic> {
    match parse(&Source::new("test.sky", text)) {
        Ok(file) => check_file(&file, None),
        Err(error) => vec![error],
    }
}

/// The same, written short.
pub(crate) fn errors(text: &str) -> Vec<String> {
    let source = Source::new("test.sky", text);
    let short = |error: &Diagnostic| {
        let at = source.position(error.primary.span.start);
        format!("{}:{}: {}", at.line, at.column, error.message)
    };
    diagnostics(text).iter().map(short).collect()
}

/// Checks that each piece has these errors. A piece without any also has to survive the formatter.
#[track_caller]
pub(crate) fn check(cases: &[(Place, &str, &[&str])]) {
    for (place, piece, wanted) in cases {
        let text = place.file(piece);
        assert_eq!(errors(&text), *wanted, "{place:?}: {piece}");
        if wanted.is_empty() {
            formatted(&text);
        }
    }
}

/// The formatted text. It says the same, and formatting it again changes nothing.
#[track_caller]
pub(crate) fn formatted(text: &str) -> String {
    let file = parsed(text);
    let once = format(&file);
    let again = parsed(&once);
    assert_eq!(format(&again), once, "not stable:\n{text}");
    once
}

/// What a file says, without the places, the empty lines and the comments. No comment may have a `}` in it.
pub(crate) fn said(text: &str) -> String {
    let without = |text: &str, start: &str| {
        let mut parts = text.split(start);
        let first = parts.next().unwrap_or_default().to_owned();
        parts.fold(first, |all, part| {
            all + part.split_once('}').map_or("", |(_, rest)| rest)
        })
    };
    let tree = format!("{:?}", parsed(text)).replace("empty_line: true", "empty_line: false");
    let mut said =
        without(&without(&tree, "Span { "), "Comment { ").replace("behind: Some()", "behind: None");
    // What stays of a list of comments.
    while said.contains("[, ") {
        said = said.replace("[, ", "[");
    }
    said
}

/// The definitions in `docs/examples`, by their file names.
pub(crate) fn examples() -> Vec<(String, String)> {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/examples");
    let mut files: Vec<_> = std::fs::read_dir(folder)
        .expect("the folder with the examples")
        .map(|entry| entry.expect("an example").path())
        .collect();
    files.sort();
    files
        .iter()
        .map(|path| {
            let name = path.file_name().expect("a name").to_string_lossy();
            let text = std::fs::read_to_string(path).expect("an example");
            (name.into_owned(), text)
        })
        .collect()
}

/// The smallest pieces of a text without errors: words, numbers, symbols, texts and comments, but no spaces.
pub(crate) fn pieces(text: &str) -> Vec<&str> {
    const SYMBOLS: [&str; 5] = ["#[", "=>", "->", "<<", "..="];
    let mut pieces = Vec::new();
    let mut rest = text.trim_start();
    while let Some(first) = rest.chars().next() {
        let is_word = |character: char| character.is_ascii_alphanumeric() || character == '_';
        let length = if rest.starts_with("//") {
            rest.find('\n').unwrap_or(rest.len())
        } else if first == '"' {
            let mut is_escaped = false;
            let end = rest[1..].find(|character| {
                let is_end = character == '"' && !is_escaped;
                is_escaped = character == '\\' && !is_escaped;
                is_end
            });
            end.expect("a text has an end") + 2
        } else if let Some(symbol) = SYMBOLS.iter().find(|symbol| rest.starts_with(**symbol)) {
            symbol.len()
        } else if is_word(first) || first == '-' {
            let word = |from: usize| {
                rest[from..]
                    .find(|character| !is_word(character))
                    .map_or(rest.len(), |length| from + length)
            };
            let end = word(1);
            let is_float = first != '_'
                && !first.is_ascii_alphabetic()
                && rest[end..].starts_with('.')
                && rest[end + 1..].starts_with(|character: char| character.is_ascii_digit());
            if is_float { word(end + 1) } else { end }
        } else {
            first.len_utf8()
        };
        pieces.push(&rest[..length]);
        rest = rest[length..].trim_start();
    }
    pieces
}

/// Numbers that look random and are the same in every run.
pub(crate) struct Random(u64);

impl Random {
    pub(crate) const fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// A number below `end` (SplitMix64).
    pub(crate) const fn below(&mut self, end: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((mixed ^ (mixed >> 31)) % end as u64) as usize
    }

    pub(crate) const fn one_of<'a>(&mut self, all: &[&'a str]) -> &'a str {
        all[self.below(all.len())]
    }
}

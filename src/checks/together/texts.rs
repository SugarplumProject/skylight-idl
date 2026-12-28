//! What a text must not have in it, and where its links go (C4).

use super::Checker;
use crate::ast::Text;
use crate::diagnostic::Diagnostic;
use crate::old_words::OldWord;
use crate::source::Span;
use crate::words::{Evidence, Word};

/// The words of RFC 2119, which only the level of a rule can say.
const KEYWORDS: [&str; 7] = [
    "MUST",
    "SHALL",
    "SHOULD",
    "REQUIRED",
    "RECOMMENDED",
    "MAY",
    "OPTIONAL",
];
/// What a link can go to, other than a `[Name]`.
const TOPICS: [&str; 3] = ["flow", "format", "note"];

/// A piece of a text.
#[derive(Debug, PartialEq, Eq)]
enum Piece<'t> {
    Text(&'t str),
    Code(&'t str),
    /// The place that a link goes to.
    Link(&'t str),
    /// `[Name]`: a type or a routine.
    Name(&'t str),
}

/// Code, a link or a name at the start of a text, and what follows it.
fn marked(text: &str) -> Option<(Piece<'_>, &str)> {
    if let Some(rest) = text.strip_prefix('`') {
        let (code, rest) = rest.split_once('`')?;
        return (!code.is_empty()).then_some((Piece::Code(code), rest));
    }
    let inside = text.strip_prefix('[')?;
    let (label, rest) = inside.split_at_checked(inside.find([']', '`'])?)?;
    let rest = rest.strip_prefix(']')?;
    if !label.is_empty()
        && let Some(target) = rest.strip_prefix('(')
        && let Some((target, rest)) = target.split_once(')')
    {
        return Some((Piece::Link(target), rest));
    }
    let is_name = label.starts_with(|first: char| first.is_ascii_uppercase())
        && label.chars().all(is_word_character);
    is_name.then_some((Piece::Name(label), rest))
}

fn pieces(text: &str) -> Vec<Piece<'_>> {
    let mut pieces = Vec::new();
    // `start` is where the text begins that is no piece yet.
    let (mut start, mut at) = (0, 0);
    while let Some(next) = text[at..].find(['`', '[']) {
        at += next;
        let Some((piece, rest)) = marked(&text[at..]) else {
            at += 1;
            continue;
        };
        if at > start {
            pieces.push(Piece::Text(&text[start..at]));
        }
        pieces.push(piece);
        at = text.len() - rest.len();
        start = at;
    }
    if start < text.len() {
        pieces.push(Piece::Text(&text[start..]));
    }
    pieces
}

fn is_word_character(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

/// Whether these words are in the text, and not only as a part of other words.
pub(super) fn has_words(text: &str, words: &str) -> bool {
    text.match_indices(words).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let behind = text[at + words.len()..].chars().next();
        ![before, behind]
            .into_iter()
            .flatten()
            .any(is_word_character)
    })
}

/// Whether a text says how often something was seen, which others count.
pub(super) fn says_always(text: &str) -> bool {
    ["always", "every sample"]
        .iter()
        .any(|words| has_words(text, words))
}

fn is_topic(target: &str) -> bool {
    target.split_once(':').is_some_and(|(kind, name)| {
        TOPICS.contains(&kind)
            && name.starts_with(|first: char| first.is_ascii_lowercase())
            && name
                .chars()
                .all(|character| character.is_ascii_lowercase() || character == '-')
    })
}

impl Checker<'_> {
    /// Checks texts of the definitions.
    pub(super) fn texts<'t>(
        &self,
        texts: impl Iterator<Item = &'t Text>,
        found: &mut Vec<Diagnostic>,
    ) {
        for text in texts {
            self.text(&text.value, text.span, found);
        }
    }

    pub(super) fn text(&self, text: &str, span: Span, found: &mut Vec<Diagnostic>) {
        let mut bad = |message: String| found.push(Diagnostic::error(span, message));
        if let Some(word) = KEYWORDS.iter().find(|word| has_words(text, word)) {
            bad(format!("`{word}` stands outside of a rule's level"));
        }
        let is_evidence = |evidence: &Evidence| {
            [evidence.word(), evidence.old_word()]
                .iter()
                .any(|word| text.contains(&format!("[{word}]")))
        };
        if Evidence::ALL.iter().any(is_evidence) {
            bad("evidence goes in the attributes, not in the text".to_owned());
        }
        if text.contains("../") {
            bad("a path out of the definitions is in this text".to_owned());
        }
        if text.contains('—') {
            bad("a long dash is in this text".to_owned());
        }
        for piece in pieces(text) {
            match piece {
                Piece::Name(name) if !self.is_type(name) && !self.table.rows.contains_key(name) => {
                    bad(format!("`[{name}]` is neither a type nor a routine"));
                }
                Piece::Link(target) if !is_topic(target) => {
                    let topics = TOPICS.map(|topic| format!("`{topic}:…`")).join(", ");
                    bad(format!(
                        "a link goes to a `[Name]`, {topics}, and not to `{target}`"
                    ));
                }
                Piece::Text(text) if text.contains("](") || text.contains('`') => {
                    bad("a link or a piece of code in this text does not end".to_owned());
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_has_code_links_and_names() {
        assert_eq!(
            pieces("See [Mode], `a [b]` and [the list](format:lists)."),
            [
                Piece::Text("See "),
                Piece::Name("Mode"),
                Piece::Text(", "),
                Piece::Code("a [b]"),
                Piece::Text(" and "),
                Piece::Link("format:lists"),
                Piece::Text("."),
            ]
        );
        for plain in [
            "[lower]", "[a `b", "``", "[]", "[](x)", "a [b](c", "`a", "[A b]",
        ] {
            assert_eq!(pieces(plain), [Piece::Text(plain)], "{plain}");
        }
        assert_eq!(pieces("[[Mode]"), [Piece::Text("["), Piece::Name("Mode")]);
        assert_eq!(pieces("``a`"), [Piece::Text("`"), Piece::Code("a")]);
    }

    #[test]
    fn a_word_is_not_a_part_of_another_one() {
        assert!(has_words("It MUST.", "MUST"));
        assert!(has_words("MUSTER or MUST", "MUST"));
        assert!(!has_words("MUSTER, éMUST, MUST_NOT and 1MUST", "MUST"));
        assert!(says_always("0 in every sample"));
        assert!(!says_always("0 in every samples"));
    }

    #[test]
    fn a_link_goes_to_a_topic() {
        assert!(is_topic("flow:drawing") && is_topic("note:key-characters"));
        for wrong in [
            "flow:Bad Name",
            "flow:",
            "flow:-a",
            "book:a",
            "flow",
            "flow:a1",
            "",
        ] {
            assert!(!is_topic(wrong), "{wrong}");
        }
    }
}

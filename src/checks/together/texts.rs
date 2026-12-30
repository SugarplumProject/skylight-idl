//! What a text must not have in it, and where its links go (C4).

use super::Checker;
use crate::ast::Text;
use crate::diagnostic::Diagnostic;
use crate::pieces::{Piece, is_word_character, pieces};
use crate::source::Span;
use crate::words::{Evidence, Word};

/// The marks that the pages of the book have in place of some of the words for evidence. A text can come from there.
const PAGE_MARKS: [&str; 3] = ["mac", "run", "public"];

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
        let mut evidence = Evidence::ALL
            .iter()
            .map(|evidence| evidence.word())
            .chain(PAGE_MARKS);
        if evidence.any(|word| text.contains(&format!("[{word}]"))) {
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
                Piece::Link(_, target) if !is_topic(target) => {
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

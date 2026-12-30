//! What a page asks for, and its headings.

/// A line in `{{…}}`. The name is empty if none is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Directive<'t> {
    Routine(&'t str),
    Format(&'t str),
    Routines,
    Types,
    Pages,
    OurServer(&'t str),
    Unknowns,
    Find,
}

impl<'t> Directive<'t> {
    /// What a line asks for. A line with other words in the braces is for another preprocessor.
    pub(super) fn read(line: &'t str) -> Option<Self> {
        let line = line.trim_end_matches([' ', '\t', '\r']);
        let inside = line.strip_prefix("{{")?.strip_suffix("}}")?;
        let (word, name) = inside.split_once(' ').unwrap_or((inside, ""));
        let name = name.trim_start_matches(' ');
        if !name.chars().all(is_word_character) {
            return None;
        }
        Some(match word {
            "routine" => Self::Routine(name),
            "format" => Self::Format(name),
            "routines" => Self::Routines,
            "types" => Self::Types,
            "pages" => Self::Pages,
            "our-server" => Self::OurServer(name),
            "unknowns" => Self::Unknowns,
            "find" => Self::Find,
            _ => return None,
        })
    }
}

/// Everything that a page asks for.
pub(super) fn directives(text: &str) -> impl Iterator<Item = Directive<'_>> {
    text.lines().filter_map(Directive::read)
}

/// The text of a heading of the second level.
pub(super) fn heading(line: &str) -> Option<&str> {
    let text = line.strip_prefix("## ")?.trim_matches([' ', '\t', '\r']);
    (!text.is_empty()).then_some(text)
}

pub(super) fn is_word_character(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

/// The word that a text starts with, and what is behind it.
pub(super) fn first_word(text: &str) -> Option<(&str, &str)> {
    let end = text.find(|character| !is_word_character(character));
    let (word, rest) = text.split_at(end.unwrap_or(text.len()));
    (!word.is_empty()).then_some((word, rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_asks_for_one_thing() {
        for (line, wanted) in [
            ("{{routine  Get}} \t", Some(Directive::Routine("Get"))),
            ("{{routines}}", Some(Directive::Routines)),
            (
                "{{our-server recorded}}",
                Some(Directive::OurServer("recorded")),
            ),
            (" {{types}}", None),
            ("{{types}} x", None),
            ("{{#include a.md}}", None),
            ("{{routine a b}}", None),
        ] {
            assert_eq!(Directive::read(line), wanted, "{line}");
        }
        assert_eq!(heading("##  A b \t"), Some("A b"));
        assert_eq!((heading("### A"), heading("## ")), (None, None));
    }
}

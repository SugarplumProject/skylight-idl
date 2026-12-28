//! Lines, and where they can break (F2, F6, F7).

/// The most characters in a line (F2).
pub(super) const WIDTH: usize = 100;

pub(super) fn width(text: &str) -> usize {
    text.chars().count()
}

/// The words of a text. Code and links count as one word, together with what touches them (F6).
pub(super) fn words(text: &str) -> Vec<&str> {
    /// Behind `[…]` or `[…](…)`, which starts at `start` and has no other `[` in it. What is code in it is only code.
    fn link_end(text: &str, start: usize) -> Option<usize> {
        let bracket = closed(text, start + 1, b']')?;
        let place = (text.as_bytes().get(bracket) == Some(&b'('))
            .then(|| closed(text, bracket + 1, b')'))
            .flatten();
        Some(place.unwrap_or(bracket))
    }

    /// Behind the next `close`, if no `[` comes before it.
    fn closed(text: &str, start: usize, close: u8) -> Option<usize> {
        let mut at = start;
        while let Some(byte) = text.as_bytes().get(at) {
            at = match byte {
                b'[' => return None,
                b'`' => code_end(text, at).unwrap_or(at + 1),
                found if *found == close => return Some(at + 1),
                _ => at + 1,
            };
        }
        None
    }

    /// Behind the backtick that closes the one at `start`.
    fn code_end(text: &str, start: usize) -> Option<usize> {
        let inside = start + 1;
        text[inside..].find('`').map(|length| inside + length + 1)
    }

    let mut words = Vec::new();
    let mut start = 0;
    let mut at = 0;
    while at < text.len() {
        match text.as_bytes()[at] {
            b' ' => {
                words.push(&text[start..at]);
                at += 1;
                start = at;
            }
            b'`' => at = code_end(text, at).unwrap_or(at + 1),
            b'[' => at = link_end(text, at).unwrap_or(at + 1),
            // Only these three matter, and they are never part of another character.
            _ => at += 1,
        }
    }
    words.push(&text[start..]);
    words
}

/// A line that can break in its texts, and nowhere else.
#[derive(Clone, Debug, Default)]
pub(super) struct Line(Vec<Piece>);

#[derive(Clone, Debug)]
enum Piece {
    Plain(String),
    /// A text, without its quotation marks and its escapes.
    Text(String),
}

impl From<String> for Line {
    fn from(text: String) -> Self {
        Self(vec![Piece::Plain(text)])
    }
}

impl From<&str> for Line {
    fn from(text: &str) -> Self {
        text.to_owned().into()
    }
}

impl Line {
    /// The same with something behind it that never breaks.
    pub(super) fn plain(mut self, text: impl Into<String>) -> Self {
        self.0.push(Piece::Plain(text.into()));
        self
    }

    /// The same with a text in quotation marks behind it.
    pub(super) fn text(mut self, text: &str) -> Self {
        self.0.push(Piece::Text(text.to_owned()));
        self
    }

    /// The same with another line behind it.
    pub(super) fn then(mut self, other: Self) -> Self {
        self.0.extend(other.0);
        self
    }

    /// All of it without a break.
    pub(super) fn whole(&self) -> String {
        let mut all = String::new();
        for piece in &self.0 {
            match piece {
                Piece::Plain(text) => all.push_str(text),
                Piece::Text(text) => {
                    all.push('"');
                    all.push_str(&escaped(text));
                    all.push('"');
                }
            }
        }
        all
    }

    /// Whether it fits into one line behind that many spaces.
    pub(super) fn fits(&self, indent: usize) -> bool {
        indent + width(&self.whole()) <= WIDTH
    }

    /// The lines that it needs behind that many spaces. A text goes on under its first character, and what follows it has to fit
    /// on its last line (F7).
    pub(super) fn filled(&self, indent: usize) -> Vec<String> {
        let mut filled = Filled {
            lines: Vec::new(),
            line: " ".repeat(indent),
            text_start: indent,
        };
        // What can't be broken: the end of a text, what follows it, and the start of the next text.
        let mut unit = Unit::default();
        for piece in &self.0 {
            match piece {
                Piece::Plain(text) => unit.text.push_str(text),
                Piece::Text(text) => {
                    unit.text.push('"');
                    unit.text_start = Some(width(&unit.text));
                    for (index, word) in words(text).into_iter().enumerate() {
                        if index > 0 {
                            filled.push(std::mem::take(&mut unit));
                            unit.has_space = true;
                        }
                        unit.text.push_str(&escaped(word));
                    }
                    unit.text.push('"');
                }
            }
        }
        filled.push(unit);
        filled.lines.push(filled.line);
        filled.lines
    }
}

#[derive(Default)]
struct Unit {
    text: String,
    /// Whether a space is in front of it, where the line can break.
    has_space: bool,
    /// How many characters come before the first one of a text that starts in it.
    text_start: Option<usize>,
}

struct Filled {
    lines: Vec<String>,
    line: String,
    /// How many spaces the next line has.
    text_start: usize,
}

impl Filled {
    fn push(&mut self, unit: Unit) {
        if unit.has_space {
            if width(&self.line) + 1 + width(&unit.text) > WIDTH {
                let next = " ".repeat(self.text_start);
                self.lines.push(std::mem::replace(&mut self.line, next));
            } else {
                self.line.push(' ');
            }
        }
        if let Some(start) = unit.text_start {
            self.text_start = width(&self.line) + start;
        }
        self.line.push_str(&unit.text);
    }
}

/// With a backslash in front of each quotation mark and backslash (L7).
fn escaped(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn f6_code_and_links_are_one_word() {
        for (text, wanted) in [
            ("a b", vec!["a", "b"]),
            ("a `b c`d e", vec!["a", "`b c`d", "e"]),
            ("see ([a b](c d)), e", vec!["see", "([a b](c d)),", "e"]),
            ("[a b] [c d]", vec!["[a b]", "[c d]"]),
            // Without a partner.
            ("a ` b", vec!["a", "`", "b"]),
            ("a [ b", vec!["a", "[", "b"]),
            ("a ] b", vec!["a", "]", "b"]),
            ("[a b](c d", vec!["[a b](c", "d"]),
            // Another bracket in it.
            ("[a [b c] d]", vec!["[a", "[b c]", "d]"]),
            ("[a b](c [d e] f)", vec!["[a b](c", "[d e]", "f)"]),
            // A bracket in code is only code.
            ("`[` b ]", vec!["`[`", "b", "]"]),
            ("[`a[0] b` c](d)", vec!["[`a[0] b` c](d)"]),
            ("[a `]` b] c", vec!["[a `]` b]", "c"]),
            ("ä `ö ü` 漢", vec!["ä", "`ö ü`", "漢"]),
        ] {
            assert_eq!(words(text), wanted, "{text}");
        }
    }

    #[test]
    fn f7_a_text_goes_on_under_its_first_character() {
        let long = "word ".repeat(19);
        let line = Line::from("name: ").text(long.trim_end()).plain(",");
        let lines = line.filled(4);
        assert_eq!(lines.len(), 2);
        assert_eq!(width(&lines[0]), 4 + 7 + 18 * 5 - 1);
        assert_eq!(lines[1], format!("{}word\",", " ".repeat(11)));
    }

    #[test]
    fn f7_what_follows_the_text_fits_on_its_last_line() {
        // 95 characters up to the last word, which would fit without the comma.
        let text = format!("{} end", "x".repeat(94));
        let fits = Line::default().text(&text).filled(0);
        assert_eq!(fits.len(), 1);
        let line = Line::default().text(&text).plain(",").filled(0);
        assert_eq!(
            line,
            [format!("\"{}", "x".repeat(94)), " end\",".to_owned()]
        );
    }

    #[test]
    fn a_second_text_has_its_own_start() {
        let line = Line::from("a = ")
            .text("one two")
            .plain(", b = ")
            .text(&format!("three {} four", "x".repeat(90)));
        let lines = line.filled(0);
        assert_eq!(lines[0], "a = \"one two\", b = \"three");
        assert!(lines[1].starts_with(&format!("{}x", " ".repeat(20))));
        assert_eq!(lines[2], format!("{}four\"", " ".repeat(20)));
    }

    #[test]
    fn a_long_word_has_a_line_of_its_own() {
        let word = "x".repeat(120);
        let lines = Line::default().text(&format!("a {word} b")).filled(0);
        assert_eq!(
            lines,
            ["\"a".to_owned(), format!(" {word}"), " b\"".to_owned()]
        );
    }
}

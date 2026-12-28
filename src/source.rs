//! The text of a file, and places in it.

use std::ops::Range;

/// A piece of a file, in bytes from its start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Span {
    /// The first byte.
    pub start: usize,
    /// One byte behind the last one.
    pub end: usize,
}

impl Span {
    /// The bytes from `start` up to `end`, which is not part of it.
    #[must_use]
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    /// From the start of this piece to the end of the other one.
    #[must_use]
    pub const fn to(self, last: Self) -> Self {
        Self::new(self.start, last.end)
    }

    /// The same bytes as a range.
    #[must_use]
    pub const fn range(self) -> Range<usize> {
        self.start..self.end
    }
}

impl From<Range<usize>> for Span {
    fn from(range: Range<usize>) -> Self {
        Self::new(range.start, range.end)
    }
}

/// A line and a column as a reader counts them (E2). Both start at 1, and a column is one character, also for a tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position {
    /// The line.
    pub line: usize,
    /// The column.
    pub column: usize,
}

/// A file: how it is called in messages, and its text.
#[derive(Clone, Debug)]
pub struct Source {
    name: String,
    text: String,
    /// The byte where each line starts.
    lines: Vec<usize>,
}

impl Source {
    /// A text with the name that messages use for it.
    pub fn new(name: impl Into<String>, text: impl Into<String>) -> Self {
        let text = text.into();
        let lines = std::iter::once(0)
            .chain(text.match_indices('\n').map(|(at, _)| at + 1))
            .collect();
        Self {
            name: name.into(),
            text,
            lines,
        }
    }

    /// The name for messages.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The whole text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The line and the column of a byte.
    #[must_use]
    pub fn position(&self, offset: usize) -> Position {
        let line = self.line_of(offset);
        let before = self.lines[line]..offset.min(self.text.len());
        Position {
            line: line + 1,
            column: self.text.get(before).map_or(0, |text| text.chars().count()) + 1,
        }
    }

    /// The bytes of all lines that hold the piece, without the last line break.
    #[must_use]
    pub fn whole_lines(&self, span: Span) -> Span {
        let start = self.lines[self.line_of(span.start)];
        let rest = self.text.get(span.end..).unwrap_or_default();
        let end = rest.find('\n').map_or(self.text.len(), |at| span.end + at);
        let line_break = usize::from(self.text[start..end].ends_with('\r'));
        Span::new(start, end - line_break)
    }

    /// Which line a byte is in, from 0.
    fn line_of(&self, offset: usize) -> usize {
        self.lines.partition_point(|start| *start <= offset) - 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn e2_a_column_is_one_character() {
        let source = Source::new("x", "a\n\tö漢b\r\nc");
        let at = |text: &str| {
            let place = source.position(source.text().find(text).unwrap());
            (place.line, place.column)
        };
        assert_eq!(at("a"), (1, 1));
        assert_eq!(at("ö"), (2, 2));
        assert_eq!(at("漢"), (2, 3));
        assert_eq!(at("b"), (2, 4));
        assert_eq!(at("c"), (3, 1));
        assert_eq!(
            source.position(source.text().len()),
            Position { line: 3, column: 2 }
        );
    }

    #[test]
    fn whole_lines_have_no_line_break_at_the_end() {
        let source = Source::new("x", "one\r\ntwo\r\nthree\n");
        let lines = |start, end| &source.text()[source.whole_lines(Span::new(start, end)).range()];
        assert_eq!(lines(1, 2), "one");
        assert_eq!(lines(6, 6), "two");
        assert_eq!(lines(1, 12), "one\r\ntwo\r\nthree");
        assert_eq!(lines(16, 16), "");
    }
}

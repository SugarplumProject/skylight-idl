//! Attributes in front of a declaration or above a block (F8, F9).

use super::fill::Line;
use super::writer::Writer;
use crate::ast::{Attribute, Attributes, Bits, Front, Integer, NoneValue};

/// A number with small hexadecimal digits (F16).
pub(super) fn number(number: &Integer) -> String {
    number.spelling.to_ascii_lowercase()
}

/// The attributes in their order: those without a text, and then each one with a text.
struct Parts {
    short: Vec<String>,
    long: Vec<Line>,
}

impl Parts {
    fn new(attributes: &Attributes) -> Self {
        let evidence = attributes.evidence.iter();
        let mut short: Vec<_> = evidence.map(|word| word.value.to_string()).collect();
        let mut long: Vec<Line> = Vec::new();
        let mut others: Vec<_> = attributes.others.iter().map(|each| &each.value).collect();
        others.sort_by_key(|attribute| attribute.word());
        for attribute in others {
            let word = attribute.word();
            match attribute {
                Attribute::Unknown
                | Attribute::Ignored
                | Attribute::Plain
                | Attribute::InRecordings
                | Attribute::OurSize
                | Attribute::Folded
                | Attribute::Hex(true)
                | Attribute::Tally(true) => short.push(word.to_string()),
                Attribute::Hex(false) | Attribute::Tally(false) => {
                    short.push(format!("{word} = false"));
                }
                Attribute::Max(value)
                | Attribute::None(NoneValue::Integer(value))
                | Attribute::Offset(value) => {
                    short.push(format!("{word} = {}", number(value)));
                }
                Attribute::None(NoneValue::Limit(limit)) => {
                    short.push(format!("{word} = {limit}"));
                }
                Attribute::Bits(Bits { first, last }) => {
                    short.push(format!("{word}({}..={})", number(first), number(last)));
                }
                // These two stay with Apple's name.
                Attribute::Source(source) => {
                    let line = long.pop().unwrap_or_default();
                    long.push(line.plain(format!(", {word} = {source}")));
                }
                Attribute::FoundIn(text) => {
                    let line = long.pop().unwrap_or_default();
                    long.push(line.plain(format!(", {word} = ")).text(&text.value));
                }
                Attribute::Apple(text)
                | Attribute::Client(text)
                | Attribute::Events(text)
                | Attribute::Seen(text)
                | Attribute::Note(text) => {
                    long.push(Line::from(format!("{word} = ")).text(&text.value));
                }
            }
        }
        Self { short, long }
    }

    /// All in one `#[…]` with a space behind it, or nothing.
    fn in_line(&self) -> Line {
        let short = self.short.iter().map(|text| Line::from(text.as_str()));
        let mut parts = short.chain(self.long.iter().cloned());
        let Some(first) = parts.next() else {
            return Line::default();
        };
        parts
            .fold(Line::from("#[").then(first), |line, part| {
                line.plain(", ").then(part)
            })
            .plain("] ")
    }
}

impl Writer {
    /// The text and the attributes, each on lines of their own.
    pub(super) fn front_above(&mut self, front: &Front) {
        self.doc(front.text.as_ref());
        self.attributes_above(&Parts::new(&front.attributes));
    }

    fn attributes_above(&mut self, parts: &Parts) {
        if !parts.short.is_empty() {
            self.line(&format!("#[{}]", parts.short.join(", ")));
        }
        for line in &parts.long {
            self.fill(&Line::from("#[").then(line.clone()).plain("]"));
        }
    }

    /// Writes what stands in front of a declaration. If all of it fits on one line with `end` behind it, that is only the text,
    /// and this gives the line, without `end`. If not, the attributes are above the declaration, and this gives `None` (F8).
    pub(super) fn front_of(&mut self, front: &Front, line: &Line, end: &str) -> Option<Line> {
        self.doc(front.text.as_ref());
        let parts = Parts::new(&front.attributes);
        let whole = parts.in_line().then(line.clone());
        if whole.clone().plain(end).fits(self.indent()) {
            return Some(whole);
        }
        self.attributes_above(&parts);
        None
    }

    /// A declaration that ends with a comma.
    pub(super) fn declaration(&mut self, front: &Front, line: Line) {
        let line = self.front_of(front, &line, ",").unwrap_or(line);
        self.fill(&line.plain(","));
    }
}

//! Values, texts and types for a reader.

use super::PageError;
use super::html::{classed, escape, human, link, tag};
use super::links::View;
use super::marks::mark_in_text;
use crate::ast::{FieldType, Front, PortKind, Shape};
use crate::layout::{ItemType, Layouts};
use crate::pieces::{Piece, pieces};
use crate::value::Value;
use crate::words::{Evidence, NumberType, PlainType, Word};

/// Everything that an entry needs.
#[derive(Clone, Copy, Debug)]
pub(super) struct Entries<'a> {
    pub(super) layouts: &'a Layouts<'a>,
    pub(super) view: View<'a>,
    /// The documentation of our Rust code, for a search in it.
    pub(super) rust_docs: Option<&'a str>,
}

/// The names of fields that a text can have in backticks. It then shows them as the panels do.
pub(super) type Names = [String];

/// A value as the book writes it. A number near the end of its range is easier to read in hexadecimal.
pub(super) fn show(value: &Value, in_hex: bool) -> String {
    match value {
        Value::Integer(number) if in_hex && *number != 0 || *number >= 1 << 31 => {
            let sign = if *number < 0 { "-" } else { "" };
            format!("{sign}{:#x}", number.unsigned_abs())
        }
        Value::Float(number) if *number == f64::INFINITY => "infinity".to_owned(),
        Value::Float(number) if *number == f64::from(f32::MAX) => "the largest f32".to_owned(),
        Value::Integer(_) | Value::Float(_) => {
            let text = value.to_string();
            text.strip_suffix(".0").unwrap_or(&text).to_owned()
        }
        Value::Text(text) if text.is_empty() => "empty".to_owned(),
        Value::Text(text) => text.clone(),
        Value::List(values) if values.is_empty() => "none".to_owned(),
        Value::List(values) => {
            let values = values.iter().map(|value| {
                let text = show(value, in_hex);
                if matches!(value, Value::List(_)) {
                    format!("({text})")
                } else {
                    text
                }
            });
            values.collect::<Vec<_>>().join(", ")
        }
    }
}

/// The words of a name in one piece: `EventStream` is "Event stream".
pub(super) fn words(name: &str) -> String {
    let mut words = String::new();
    for character in name.chars() {
        if character.is_ascii_uppercase() && words.ends_with(|last: char| last.is_ascii_lowercase())
        {
            words.push(' ');
            words.push(character.to_ascii_lowercase());
        } else {
            words.push(character);
        }
    }
    words
}

/// How a text links to a format: `EventStream` is `format:event-stream`.
pub(super) fn topic(name: &str) -> String {
    let words = words(name).to_lowercase().replace(' ', "-");
    format!("format:{words}")
}

/// The text of something, or an empty one.
pub(super) fn text_of(front: &Front) -> &str {
    front.text.as_ref().map_or("", |text| &text.value)
}

pub(super) fn evidence_of(front: &Front) -> Result<Evidence, PageError> {
    front
        .evidence()
        .ok_or_else(|| PageError::new("something has no evidence"))
}

impl<'a> Entries<'a> {
    /// A text of a definition.
    pub(super) fn text(&self, text: &str, names: &Names) -> Result<String, PageError> {
        let mut out = String::new();
        for piece in pieces(text) {
            out += &match piece {
                Piece::Text(text) => escape(text),
                Piece::Code(name) if names.iter().any(|own| own == name) => tag("b", human(name)),
                Piece::Code(code) => tag("code", escape(code)),
                Piece::Name(name) => link(&self.view.link(name)?, escape(name)),
                Piece::Link(label, target) => link(&self.view.link(target)?, escape(label)),
            };
        }
        Ok(out)
    }

    /// A text with its mark.
    pub(super) fn fact(
        &self,
        text: &str,
        evidence: Evidence,
        names: &Names,
    ) -> Result<String, PageError> {
        let text = self.text(text, names)?;
        Ok(format!("{text}&nbsp;{}", mark_in_text(evidence)))
    }

    /// What a field has, and on a line of its own what a named type is on the wire.
    pub(super) fn type_of(&self, ty: &'a FieldType) -> Result<String, PageError> {
        let samp = |text: &str| tag("samp", text);
        let (shape, is_memory) = match ty {
            FieldType::Inline(shape) => (shape, false),
            FieldType::Memory(shape) => (shape, true),
            FieldType::Port { kind, .. } => {
                return Ok(samp(match kind {
                    PortKind::Port => "port",
                    PortKind::MemoryEntry => "memory entry",
                    PortKind::Semaphore => "semaphore",
                }));
            }
            FieldType::SizeOf(_) | FieldType::CountOf(_) => {
                return Ok(samp(NumberType::U32.word()));
            }
            FieldType::Layout(_) => return Ok(samp("repeated")),
        };
        let element = shape.element();
        let times = match shape {
            Shape::One(_) => String::new(),
            Shape::Times(_, times) => format!("[{}]", times.value),
            Shape::List(_) => "[]".to_owned(),
        };
        let order = if element.big_endian {
            " big-endian"
        } else {
            ""
        };
        let many = format!("{times}{order}");
        let ty = ItemType::of(&element.name);
        let types = &self.layouts.types;
        // The parameter of a struct has no definition.
        let is_named = matches!(ty, ItemType::Bool(_)) || types.definition(&ty).is_some();
        let (shown, wire) = if is_named {
            let wire = if types.is_bytes(&ty) {
                "bytes".to_owned()
            } else if is_memory {
                String::new()
            } else {
                format!("{}{many}", types.on_wire(&ty)?)
            };
            (self.linked_type(&ty, &many)?, wire)
        } else {
            let name = match &ty {
                ItemType::Plain(PlainType::Str) => "string".to_owned(),
                other => escape(&other.to_string()),
            };
            (format!("{name}{many}"), String::new())
        };
        let wire = if is_memory { "memory".to_owned() } else { wire };
        let below = if wire.is_empty() { wire } else { samp(&wire) };
        Ok(samp(&shown) + &below)
    }

    /// A type as the definition writes it, with a link to each type in it: `Rect<DesktopPoints<f64>>` has two.
    fn linked_type(&self, ty: &ItemType<'a>, many: &str) -> Result<String, PageError> {
        let base = |name: &str, many: &str| -> Result<String, PageError> {
            if self.layouts.definitions.types.contains_key(name) {
                Ok(link(&self.view.link(name)?, format!("{name}{many}")))
            } else {
                Ok(format!("{}{many}", escape(name)))
            }
        };
        match ty {
            ItemType::With(name, argument) => {
                let argument = self.linked_type(argument, "")?;
                Ok(format!("{}&lt;{argument}&gt;{many}", base(name, "")?))
            }
            ItemType::Named(name) => base(name, many),
            other => Ok(format!("{}{many}", escape(&other.to_string()))),
        }
    }
}

/// The mark of a row, which can be without one in a message.
pub(super) fn mark_or_nothing(evidence: Option<Evidence>) -> String {
    evidence.map_or_else(|| tag("span", ""), super::marks::mark)
}

/// The name of a field, or that it has none.
pub(super) fn field_name(name: Option<&str>) -> String {
    name.map_or_else(
        || classed("b", "nameless", "Unknown"),
        |name| tag("b", human(name)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_easy_to_read() {
        let list =
            |values: &[i128]| Value::List(values.iter().copied().map(Value::Integer).collect());
        for (value, in_hex, wanted) in [
            (Value::Integer(0), true, "0"),
            (Value::Integer(-5), true, "-0x5"),
            (Value::Integer(1 << 31), false, "0x80000000"),
            (Value::Float(1.0), false, "1"),
            (Value::Float(0.5), false, "0.5"),
            (Value::Float(f64::INFINITY), false, "infinity"),
            (Value::Float(f32::MAX.into()), false, "the largest f32"),
            (Value::Text(String::new()), false, "empty"),
            (list(&[1, 2]), false, "1, 2"),
            (list(&[]), false, "none"),
            (
                Value::List(vec![list(&[1, 2]), list(&[3])]),
                false,
                "(1, 2), (3)",
            ),
        ] {
            assert_eq!(show(&value, in_hex), wanted);
        }
    }

    #[test]
    fn a_format_has_words() {
        assert_eq!(words("EventStream"), "Event stream");
        assert_eq!(topic("StatusItemEvents"), "format:status-item-events");
    }
}

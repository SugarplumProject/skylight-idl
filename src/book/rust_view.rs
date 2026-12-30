//! A message as a struct of Rust, with the names and the types of its definition.
//!
//! What only says something about another field is no field here: the size of a list or of memory, and where a string is. A
//! comment says where that number is.

mod values;

use std::fmt::Display;

use indexmap::IndexMap;

use super::PageError;
use super::html::{classed, escape, link, tag, upper_first};
use super::parts::{Cell, offset};
use super::show::Entries;
use crate::ast::{Field, FieldType, NoneValue, PortKind, Shape};
use crate::decode::{Descriptor, FormatPiece, Piece, ReadMessage};
use crate::definitions::Way;
use crate::layout::{Block, ItemType, Length, Message, Part, PartField};
use crate::rust_names;
use crate::words::PlainType;

/// What a message is in Rust.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Declared {
    /// `()`, for a reply with nothing in it.
    Nothing,
    /// `bool`, for a reply with one.
    Bool,
    /// A struct with this name.
    Struct(String),
}

/// A field that says where the number of another one is.
type Counts<'m> = IndexMap<&'m str, (&'static str, String)>;

/// Whether a field is only a number for another one.
const fn is_count(field: PartField<'_>) -> bool {
    match field {
        PartField::TextOffset(_) | PartField::TextLength(_) => true,
        PartField::Written(field) => {
            matches!(field.ty, Some(FieldType::SizeOf(_) | FieldType::CountOf(_)))
        }
    }
}

/// The fields that are one in Rust too.
fn own_fields<'m, 'a>(message: &'m Message<'a>) -> impl Iterator<Item = (&'m Part<'a>, &'a Field)> {
    let fields = message.fields().filter(|(_, field)| !is_count(*field));
    fields.filter_map(|(part, field)| Some((part, field.written()?)))
}

fn counts<'m>(message: &'m Message<'_>) -> Counts<'m> {
    let counts = message.fields().filter_map(|(part, field)| {
        let (name, says) = match field {
            PartField::TextOffset(_) => return None,
            PartField::TextLength(text) => (text.name.as_ref()?, "length"),
            PartField::Written(field) => match &field.ty {
                Some(FieldType::SizeOf(name)) => (name, "size"),
                Some(FieldType::CountOf(name)) => (name, "count"),
                _ => return None,
            },
        };
        Some((name.value.as_str(), (says, offset(part))))
    });
    counts.collect()
}

fn declared(routine: &str, way: Way, message: &Message<'_>) -> Declared {
    if way == Way::Request {
        return Declared::Struct(routine.to_owned());
    }
    let mut fields = own_fields(message);
    match (fields.next(), fields.next()) {
        (None, _) => Declared::Nothing,
        (Some((_, field)), None) if is_bool(field) => Declared::Bool,
        _ => Declared::Struct(rust_names::reply(routine)),
    }
}

fn is_bool(field: &Field) -> bool {
    let ty = match &field.ty {
        Some(FieldType::Inline(Shape::One(element))) => &element.name,
        _ => return false,
    };
    matches!(ItemType::of(ty), ItemType::Bool(_)) && field.front.attributes.none().is_none()
}

/// A line of code.
fn line(code: impl Display) -> String {
    classed("span", "ln", code)
}

/// A line with a field and its value.
fn value_line(name: &str, value: &str) -> String {
    let value = tag("u", escape(value));
    classed("span", "ln in", format!("{name}: {value},"))
}

fn comment(notes: &[String]) -> String {
    if notes.is_empty() {
        return String::new();
    }
    tag("s", format!("// {}", escape(&notes.join("; "))))
}

/// The line that declares a field, at its offset.
fn field_line(cell: &Cell, name: &str, ty: &str, notes: &[String]) -> String {
    let code = format!(
        "{} {name}: {}, {}",
        tag("em", "pub"),
        tag("u", ty),
        comment(notes)
    );
    let class = format!("ln f {}", cell.kind.class());
    classed(
        "span",
        &class,
        classed("span", "off", &cell.place) + &tag("span", code),
    )
}

fn block_of(code: &str, varies: bool, below: &str) -> String {
    let class = if varies { "code varies" } else { "code" };
    classed("div", "rust-view", classed("samp", class, code) + below)
}

/// A struct with these lines. `end` is behind one that has none.
fn structure(start: &str, lines: &str, end: &str) -> String {
    if lines.is_empty() {
        return line(format!("{start}{end}"));
    }
    line(format!("{start} {{")) + lines + &line("}")
}

/// What there is to say about a field besides its name and its type.
fn notes_of(field: &Field, name: &str, big_endian: bool) -> Vec<String> {
    let mut notes = Vec::new();
    if field.front.is_unknown() {
        notes.push("not known".to_owned());
    }
    if field.front.is_ignored() {
        notes.push("ignored".to_owned());
    }
    if rust_names::field(name) != name {
        notes.push(format!("`{name}` in the definition"));
    }
    if big_endian {
        notes.push("big-endian".to_owned());
    }
    notes
}

const fn port_type(kind: PortKind) -> &'static str {
    match kind {
        PortKind::Port => "Port",
        PortKind::MemoryEntry => "MemoryEntry",
        PortKind::Semaphore => "Semaphore",
    }
}

/// Whether the numbers of a field are in the other order.
const fn is_big_endian(ty: &FieldType) -> bool {
    match ty {
        FieldType::Inline(shape) | FieldType::Memory(shape) => shape.element().big_endian,
        _ => false,
    }
}

/// What Rust would call one item of another layout: `Each field` is `Field`.
fn item_name(title: &str) -> String {
    let mut words: Vec<_> = title.split_whitespace().collect();
    if words.len() > 1 && ["A", "An", "Each", "The"].contains(&words[0]) {
        words.remove(0);
    }
    words.into_iter().map(upper_first).collect()
}

impl<'a> Entries<'a> {
    /// The declaration of a message, and a link to our type for it.
    pub(super) fn declaration(
        &self,
        routine: &str,
        way: Way,
        message: &Message<'a>,
    ) -> Result<String, PageError> {
        let varies = message
            .parts
            .iter()
            .any(|part| matches!(part.length, Length::Varies(_)));
        let name = match declared(routine, way, message) {
            Declared::Nothing => return Ok(block_of(&line(tag("u", "()")), varies, "")),
            Declared::Bool => return Ok(block_of(&line(tag("u", "bool")), varies, "")),
            Declared::Struct(name) => name,
        };
        let counts = counts(message);
        let mut lines = String::new();
        for (part, field) in own_fields(message) {
            let Some(ty) = &field.ty else { continue };
            let mut notes = notes_of(field, &part.name, is_big_endian(ty));
            if matches!(ty, FieldType::Memory(_)) {
                notes.push("in memory".to_owned());
            }
            if let Some((says, at)) = counts.get(part.name.as_str()) {
                notes.push(format!("{says} at {at}"));
            }
            let none = field.front.attributes.none();
            if let Some(none) = none {
                notes.push(format!("None is {}", self.none(ty, none)?));
            }
            let ty = self.rust_type(ty, none.is_some())?;
            let name = rust_names::field(&part.name);
            lines += &field_line(&Cell::of_part(part), name, &ty, &notes);
        }
        Ok(self.with_link(&name, &lines, varies))
    }

    /// The declaration of a record from its first layout.
    pub(super) fn record_declaration(
        &self,
        format: &str,
        parts: &Block<'a>,
    ) -> Result<String, PageError> {
        let mut lines = String::new();
        for part in parts {
            let Some((field, ty)) = part.field.and_then(|field| Some((field, field.ty()?))) else {
                continue;
            };
            let notes = notes_of(field.written, &part.name, is_big_endian(ty));
            let ty = self.rust_type(ty, field.none().is_some())?;
            let name = rust_names::field(&part.name);
            lines += &field_line(&Cell::of_block_part(part, false), name, &ty, &notes);
        }
        Ok(self.with_link(&rust_names::record(format), &lines, false))
    }

    /// The struct with a link to the documentation of ours, if the options say where that is.
    fn with_link(&self, name: &str, lines: &str, varies: bool) -> String {
        let code = structure(&format!("{} {name}", tag("em", "pub struct")), lines, ";");
        let search = self.rust_docs.map(|docs| {
            let address = format!("{docs}?search=struct:{name}&go_to_first=true");
            classed(
                "p",
                "note",
                format!("In our code: {}", link(&address, name)),
            )
        });
        block_of(&code, varies, &search.unwrap_or_default())
    }

    /// The type of a field, with a link to each type that has a definition.
    fn rust_type(&self, ty: &FieldType, has_none: bool) -> Result<String, PageError> {
        let shape = match ty {
            FieldType::Inline(shape) | FieldType::Memory(shape) => shape,
            FieldType::Port { kind, .. } => {
                return Ok(port_type(*kind).to_owned());
            }
            FieldType::SizeOf(_) | FieldType::CountOf(_) => return Ok("u32".to_owned()),
            FieldType::Layout(title) => {
                return Ok(format!("Vec&lt;{}&gt;", escape(&item_name(&title.value))));
            }
        };
        let item = self.rust_item(&ItemType::of(&shape.element().name))?;
        Ok(match shape {
            Shape::One(_) if has_none => format!("Option&lt;{item}&gt;"),
            Shape::One(_) => item,
            Shape::Times(_, times) => format!("[{item}; {}]", times.value),
            Shape::List(_) => format!("Vec&lt;{item}&gt;"),
        })
    }

    fn rust_item(&self, ty: &ItemType<'_>) -> Result<String, PageError> {
        let named = |name: &str| Ok::<_, PageError>(link(&self.view.link(name)?, escape(name)));
        Ok(match ty {
            ItemType::Number(number) => number.to_string(),
            ItemType::Bool(_) => "bool".to_owned(),
            ItemType::Plain(PlainType::Str) => "String".to_owned(),
            ItemType::Plain(PlainType::Bytes) => "Vec&lt;u8&gt;".to_owned(),
            ItemType::Named(name) => named(name)?,
            ItemType::With(name, argument) => {
                format!("{}&lt;{}&gt;", named(name)?, self.rust_item(argument)?)
            }
        })
    }

    /// An example of a message as a value.
    pub(super) fn message_value(
        &self,
        routine: &str,
        way: Way,
        read: &ReadMessage<'a>,
    ) -> Result<String, PageError> {
        let declared = declared(routine, way, &read.message);
        let mut fields = Vec::new();
        for (part, piece) in read.parts() {
            let field = part.field.filter(|field| !is_count(*field));
            let Some((field, is_hex)) =
                field.and_then(|own| Some((own.written()?, self.layouts.is_hex(own))))
            else {
                continue;
            };
            let Some(ty) = &field.ty else { continue };
            let none = field.front.attributes.none();
            let size = size_of(piece);
            let value = self.value((ty, none), piece.value.as_ref(), is_hex, size)?;
            fields.push((rust_names::field(&part.name), value));
        }
        let code = match declared {
            Declared::Nothing => line(tag("u", "()")),
            Declared::Bool => {
                let values = fields.iter().map(|(_, value)| line(tag("u", value)));
                values.collect()
            }
            Declared::Struct(name) => {
                let lines = fields.iter().map(|(name, value)| value_line(name, value));
                structure(&name, &lines.collect::<String>(), "")
            }
        };
        Ok(block_of(&code, false, ""))
    }

    /// An example of a record as a value. What is behind the fields of its first layout is one of them.
    pub(super) fn record_value(
        &self,
        format: &str,
        parts: &Block<'a>,
        pieces: &[FormatPiece<'_, '_>],
    ) -> Result<String, PageError> {
        let mut lines = String::new();
        for part in parts {
            let Some((field, ty)) = part.field.and_then(|field| Some((field, field.ty()?))) else {
                continue;
            };
            let piece = pieces.iter().find(|piece| piece.name == part.name);
            let value = match piece {
                Some(piece) if piece.value.is_some() => {
                    let is_hex = self.layouts.is_block_hex(field);
                    let size = piece.data.len();
                    self.value((ty, field.none()), piece.value.as_ref(), is_hex, size)?
                }
                _ => "/* the rest */".to_owned(),
            };
            lines += &value_line(rust_names::field(&part.name), &value);
        }
        let code = structure(&rust_names::record(format), &lines, "");
        Ok(block_of(&code, false, ""))
    }

    fn none(&self, ty: &'a FieldType, none: &NoneValue) -> Result<String, PageError> {
        let (value, _) = self.value_of_none(ty, none)?;
        Ok(value.to_string())
    }
}

/// How many bytes a field has. Those of memory are not in the message.
const fn size_of(piece: &Piece<'_>) -> usize {
    match piece.descriptor {
        Some(Descriptor::Memory { size, .. }) => size as usize,
        _ => piece.data.len(),
    }
}

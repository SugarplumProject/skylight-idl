//! The parts of a message and of a layout as one draws them.

use super::html::{classed, count, human, tag, with};
use crate::decode::FormatPiece;
use crate::layout::{BlockField, BlockPart, Length, Message, Part, PartField, Place, Role};

/// The letters for lengths that vary, in the order in which a message has them.
const LETTERS: [char; 4] = ['n', 'm', 'k', 'j'];
/// A part that is larger is not drawn to scale.
const LARGEST_WIDTH: u64 = 48;
/// The width of one whose size varies.
const OPEN_WIDTH: u64 = 24;

/// The class of a part, which gives it its color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Number,
    Memory,
    Port,
    Unknown,
    /// The same in every message, or ignored.
    Fixed,
    Padding,
    Gap,
}

impl Kind {
    pub(super) const fn class(self) -> &'static str {
        match self {
            Self::Number => "num",
            Self::Memory => "mem",
            Self::Port => "port",
            Self::Unknown => "unk",
            Self::Fixed => "fix",
            Self::Padding => "pad",
            Self::Gap => "gap",
        }
    }
}

/// A part as it is drawn.
#[derive(Clone, Debug)]
pub(super) struct Cell {
    /// The offset, or what else says where it is.
    pub(super) place: String,
    /// The name for a reader. Padding has none.
    pub(super) label: String,
    pub(super) kind: Kind,
    /// In bytes or bits. `None` if it varies.
    pub(super) size: Option<u64>,
}

impl Cell {
    /// A part of a message.
    pub(super) fn of_part(part: &Part<'_>) -> Self {
        let label = match part.role {
            Role::Header => "Header".to_owned(),
            Role::DescriptorCount => "Count".to_owned(),
            Role::Ndr => "NDR".to_owned(),
            Role::Status => "Status".to_owned(),
            Role::Padding => String::new(),
            _ if part.field.is_some_and(is_nameless) => "Unknown".to_owned(),
            _ => human(&part.name),
        };
        let kind = match (part.role, part.field) {
            (Role::Port, _) => Kind::Port,
            (Role::Memory, _) => Kind::Memory,
            (Role::Padding, _) => Kind::Padding,
            (_, None) => Kind::Fixed,
            (_, Some(PartField::TextOffset(_))) => Kind::Fixed,
            (_, Some(PartField::TextLength(_))) => Kind::Number,
            (_, Some(PartField::Written(field))) => {
                kind_of(field.front.is_unknown(), field.front.is_ignored())
            }
        };
        Self {
            place: offset(part),
            label,
            kind,
            size: match part.length {
                Length::Fixed(size) => Some(size),
                Length::Varies(_) => None,
            },
        }
    }

    /// A part of a layout of a format. The offsets of a page are in hexadecimal.
    pub(super) fn of_block_part(part: &BlockPart<'_>, in_hex: bool) -> Self {
        let place = match part.place {
            Place::Offset(Some(at)) if in_hex => format!("{at:#x}"),
            Place::Bits { first, last } => format!("{first}–{last}"),
            place => at(place),
        };
        let bits = match part.place {
            Place::Bits { first, last } => u64::try_from(last - first + 1).ok(),
            _ => None,
        };
        Self {
            place,
            label: label(&part.name, part.place, part.field),
            kind: kind(part.place, part.field),
            size: part.size.or(bits),
        }
    }

    /// A piece of an example of a format.
    pub(super) fn of_piece(piece: &FormatPiece<'_, '_>) -> Self {
        Self {
            place: at(piece.place),
            label: label(&piece.name, piece.place, piece.field),
            kind: kind(piece.place, piece.field),
            size: u64::try_from(piece.data.len()).ok(),
        }
    }
}

fn is_nameless(field: PartField<'_>) -> bool {
    field.written().is_some_and(|field| field.name.is_none())
}

/// An offset or a key. After something whose length is not in a field there is no offset.
fn at(place: Place) -> String {
    match place {
        Place::Offset(Some(at)) => at.to_string(),
        Place::Offset(None) => "…".to_owned(),
        Place::Key(number) | Place::Bits { first: number, .. } => number.to_string(),
    }
}

/// A field of an event without a name has its number, which tells more.
fn label(name: &str, place: Place, field: Option<BlockField<'_>>) -> String {
    match (place, field) {
        (_, Some(field)) if field.name().is_some() => human(name),
        (_, None) => human(name),
        (Place::Key(number), Some(_)) => format!("Field {number}"),
        (_, Some(_)) => "Unknown".to_owned(),
    }
}

fn kind(place: Place, field: Option<BlockField<'_>>) -> Kind {
    match (place, field) {
        (Place::Key(_), None) => Kind::Unknown,
        (_, None) => Kind::Gap,
        (_, Some(field)) => {
            let front = &field.written.front;
            kind_of(front.is_unknown(), front.is_ignored())
        }
    }
}

const fn kind_of(is_unknown: bool, is_ignored: bool) -> Kind {
    match (is_unknown, is_ignored) {
        (true, _) => Kind::Unknown,
        (_, true) => Kind::Fixed,
        _ => Kind::Number,
    }
}

/// The offset as a reader sees it, such as `36 + 4n`.
pub(super) fn offset(part: &Part<'_>) -> String {
    let mut offset = part.at.to_string();
    for (varying, letter) in part.after.iter().zip(LETTERS) {
        let each = match varying.each {
            1 => String::new(),
            each => each.to_string(),
        };
        offset += &format!(" + {each}{letter}");
    }
    offset
}

/// What the letters of the offsets stand for.
pub(super) fn letters(message: &Message<'_>) -> Vec<String> {
    let longest = message.parts.iter().map(|part| &part.after);
    let all = longest
        .max_by_key(|after| after.len())
        .into_iter()
        .flatten();
    let all = all.zip(LETTERS).map(|(varying, letter)| {
        let counted = tag("b", human(&message.parts[varying.count].name));
        let padded = if varying.is_padded {
            ", rounded up to a multiple of 4"
        } else {
            ""
        };
        format!("{} is {counted}{padded}", tag("i", letter))
    });
    all.collect()
}

/// The parts side by side. `unit` is that of their sizes.
pub(super) fn strip(cells: &[Cell], unit: &str) -> String {
    let blocks = cells.iter().map(|cell| {
        let Cell {
            place, label, size, ..
        } = cell;
        let says = size.map_or_else(|| "length varies".to_owned(), |size| count(size, unit));
        let width = match size {
            None | Some(0) => OPEN_WIDTH,
            Some(size) => (*size).min(LARGEST_WIDTH),
        };
        let (shown, name) = if label.is_empty() {
            ("&nbsp;", "Padding, not initialized")
        } else {
            (label.as_str(), label.as_str())
        };
        let attributes = [
            ("class", format!("b {}", cell.kind.class())),
            ("style", format!("flex-grow:{width}")),
            ("title", format!("{name}, {says} at {place}")),
        ];
        let attributes = attributes
            .each_ref()
            .map(|(key, value)| (*key, value.as_str()));
        with("div", &attributes, tag("i", place) + &tag("span", shown))
    });
    let blocks: String = blocks.collect();
    with(
        "div",
        &[("class", "strip"), ("aria-hidden", "true")],
        blocks,
    )
}

/// The bytes of a part with what they say.
pub(super) fn dumped(cell: &Cell, bytes: &str, says: &str) -> String {
    let class = format!("x {}", cell.kind.class());
    classed("div", &class, tag("samp", bytes) + &tag("small", says))
}

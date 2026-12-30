//! Events, and the stream in which the server sends them with the notifications.

use super::{EVENT, EVENT_STREAM, NOTIFICATION};
use crate::ast::FieldType;
use crate::decode::{FormatPiece, first_layout, read_format, read_numbers, read_u32};
use crate::definitions::Bytes;
use crate::layout::{BlockPart, Items, Layouts, Members, Misfit, Place, number_size};
use crate::value::Value;
use crate::words::NumberType;

/// What a record of a stream is, which the number in front of it says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RecordKind {
    Event,
    Notification,
    /// A number that is not known.
    Other(u32),
}

impl RecordKind {
    /// The kind of the records of this format, if they are in a stream.
    pub(super) fn of_format(format: &str) -> Option<Self> {
        let mut known = [Self::Event, Self::Notification].into_iter();
        known.find(|kind| kind.format() == Some(format))
    }

    /// The format that such a record has.
    const fn format(self) -> Option<&'static str> {
        match self {
            Self::Event => Some(EVENT),
            Self::Notification => Some(NOTIFICATION),
            Self::Other(_) => None,
        }
    }
}

impl From<u32> for RecordKind {
    fn from(number: u32) -> Self {
        match number {
            0 => Self::Event,
            1 => Self::Notification,
            other => Self::Other(other),
        }
    }
}

/// The number that stands for it.
impl From<RecordKind> for u32 {
    fn from(kind: RecordKind) -> Self {
        match kind {
            RecordKind::Event => 0,
            RecordKind::Notification => 1,
            RecordKind::Other(number) => number,
        }
    }
}

/// The format word, and then each field with its key in front. A field without a definition is named after its number.
pub(super) fn read_event<'a, 'd>(
    layouts: &Layouts<'a>,
    data: &'d [u8],
) -> Result<Vec<FormatPiece<'a, 'd>>, Misfit> {
    let first = layouts.block(first_layout(layouts.definitions, EVENT)?, None)?;
    let first = first.first().ok_or_else(|| Misfit("no field".to_owned()))?;
    let (word, mut rest) = data
        .split_at_checked(4)
        .ok_or_else(|| Misfit("the event ends before its format word does".to_owned()))?;
    let mut pieces = vec![FormatPiece {
        name: first.name.clone(),
        place: first.place,
        field: first.field,
        data: word,
        value: read_numbers(NumberType::U32, 1, true, word),
    }];
    while !rest.is_empty() {
        let (piece, behind) = read_field(layouts, rest)?;
        pieces.push(piece);
        rest = behind;
    }
    Ok(pieces)
}

/// One field of an event, and what is behind it.
fn read_field<'a, 'd>(
    layouts: &Layouts<'a>,
    data: &'d [u8],
) -> Result<(FormatPiece<'a, 'd>, &'d [u8]), Misfit> {
    /// The numbers that an event's field can have, by the number in its key, and whether they are big-endian. A key does not say
    /// whether an integer has a sign, so a definition can have `i32` for `u32`. Bytes (`u8`) have no padding.
    const fn value_type(kind: u32) -> Option<(NumberType, bool)> {
        match kind {
            0 => Some((NumberType::U64, false)),
            1 => Some((NumberType::U8, false)),
            4 => Some((NumberType::U32, false)),
            12 => Some((NumberType::F32, true)),
            _ => None,
        }
    }

    let key = read_u32(data, 0).ok_or_else(|| Misfit("the event ends in a key".to_owned()))?;
    let (number, kind, count) = (key & 0xfff, key >> 12 & 0xf, u64::from(key >> 16));
    let (wire, big_endian) = value_type(kind)
        .ok_or_else(|| Misfit(format!("field {number} has values of type {kind}")))?;
    let end = usize::try_from(4 + number_size(wire) * count).unwrap_or(usize::MAX);
    let (own, rest) = data
        .split_at_checked(end)
        .ok_or_else(|| Misfit(format!("the event ends before its field {number} does")))?;

    let mut name = format!("field_{number}");
    let mut wire_type = wire;
    if let Some(field) = layouts.event_fields.get(&number.into()) {
        let own_name = field.name.as_ref().map(|name| name.value.clone());
        name = own_name.unwrap_or_else(|| format!("unknown_{number}"));
        let items = field.ty.as_ref().map(Items::of).transpose()?.flatten();
        let items = items.ok_or_else(|| Misfit(format!("field {number} has no type")))?;
        let (declared, times) = if layouts.types.is_bytes(&items.ty) {
            (NumberType::U8, count)
        } else {
            match layouts.types.members(&items.ty)? {
                Members::Numbers(declared, _) if items.is_list => (declared, count),
                Members::Numbers(declared, times) => (declared, times * items.times),
                Members::Fields(_) => {
                    let message =
                        format!("field {number} has numbers, and its definition a struct");
                    return Err(Misfit(message));
                }
            }
        };
        if (declared, wire) == (NumberType::I32, NumberType::U32) {
            wire_type = declared;
        }
        if (declared, times, items.big_endian) != (wire_type, count, big_endian) {
            let order = |big_endian| if big_endian { "big-endian " } else { "" };
            return Err(Misfit(format!(
                "field {number} has {count} {}{wire_type}, and its definition says {times} {}{declared}",
                order(big_endian),
                order(items.big_endian),
            )));
        }
    }
    let values = &own[4..];
    let value = if wire == NumberType::U8 {
        Some(Value::Text(Bytes(values.to_vec()).to_string()))
    } else {
        read_numbers(wire_type, count, big_endian, values)
    };
    let field = layouts.event_fields.get(&number.into());
    let piece = FormatPiece {
        name,
        place: Place::Key(number.into()),
        field: field.map(|field| layouts.block_field(field)),
        data: own,
        value,
    };
    Ok((piece, rest))
}

/// One record of a stream.
pub(super) struct Record<'a, 'd> {
    /// What it is.
    pub(super) kind: RecordKind,
    /// The pieces in front of it.
    head: [FormatPiece<'a, 'd>; 2],
    /// What is in it.
    pub(super) body: &'d [u8],
}

/// The records of an event stream, also those of a kind that is not known.
pub(super) fn records<'a, 'd>(
    layouts: &Layouts<'a>,
    mut data: &'d [u8],
) -> Result<Vec<Record<'a, 'd>>, Misfit> {
    let head = layouts.block(first_layout(layouts.definitions, EVENT_STREAM)?, None)?;
    let is_number = |part: &BlockPart<'_>| part.size == Some(4);
    let is_size = |part: &BlockPart<'_>| {
        let ty = part.field.and_then(|field| field.written.ty.as_ref());
        matches!(ty, Some(FieldType::SizeOf(_)))
    };
    let (kind_name, length_name) = match &head[..] {
        [kind, length, record]
            if is_number(kind) && is_number(length) && is_size(length) && record.size.is_none() =>
        {
            (kind, length)
        }
        _ => {
            let message =
                format!("{EVENT_STREAM} has other fields than a kind, a length and a record");
            return Err(Misfit(message));
        }
    };
    let mut records = Vec::new();
    while !data.is_empty() {
        let record = || {
            let (kind, length) = (RecordKind::from(read_u32(data, 0)?), read_u32(data, 4)?);
            let (head, rest) = data.split_at_checked(8)?;
            let (body, rest) = rest.split_at_checked(usize::try_from(length).ok()?)?;
            let piece = |part: &BlockPart<'a>, data, value: u32| FormatPiece {
                name: part.name.clone(),
                place: part.place,
                field: part.field,
                data,
                value: Some(value.into()),
            };
            let head = [
                piece(kind_name, &head[..4], kind.into()),
                piece(length_name, &head[4..], length),
            ];
            Some((Record { kind, head, body }, rest))
        };
        let (record, rest) = record()
            .ok_or_else(|| Misfit("the stream ends in the middle of a record".to_owned()))?;
        records.push(record);
        data = rest;
    }
    Ok(records)
}

/// All records, one after another.
pub(super) fn read_stream<'a, 'd>(
    layouts: &Layouts<'a>,
    data: &'d [u8],
) -> Result<Vec<FormatPiece<'a, 'd>>, Misfit> {
    let mut pieces = Vec::new();
    for Record { kind, head, body } in records(layouts, data)? {
        let Some(format) = kind.format() else {
            let number = u32::from(kind);
            return Err(Misfit(format!("no kind of record {number}")));
        };
        pieces.extend(head);
        pieces.extend(read_format(layouts, format, body)?);
    }
    Ok(pieces)
}

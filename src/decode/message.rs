//! Reads one message.

use super::numbers::{padded_length, read_items};
use super::property_list::{self, PROPERTY_LIST};
use super::raw::Descriptor;
use crate::definitions::Bytes;
use crate::known::{REGION, region_text};
use crate::layout::{ItemType, Items, Length, Message, Misfit, Part, Role, Types};
use crate::value::Value;
use crate::words::NumberType;

/// The bytes of a part, and what they say. `value` is `None` where that is nothing one can compare.
#[derive(Clone, Debug)]
pub struct Piece<'d> {
    /// The bytes.
    pub data: &'d [u8],
    /// What they say. For memory it is what is in it, and not what the descriptor says.
    pub value: Option<Value>,
    /// What the descriptor of a port or of memory says.
    pub descriptor: Option<Descriptor>,
}

/// The offset of a part and its length, in a message with these pieces in front of it.
fn place(part: &Part<'_>, pieces: &[Piece<'_>]) -> Option<(usize, usize)> {
    let length = |length: Length| match length {
        Length::Fixed(size) => usize::try_from(size).ok(),
        Length::Varies(varying) => {
            let count = pieces.get(varying.count)?.value.as_ref()?.as_length()?;
            let bytes = count.checked_mul(usize::try_from(varying.each).ok()?)?;
            if varying.is_padded {
                padded_length(bytes)
            } else {
                Some(bytes)
            }
        }
    };
    let start = usize::try_from(part.at).ok()?;
    let at = part.after.iter().try_fold(start, |at, varying| {
        at.checked_add(length(Length::Varies(*varying))?)
    })?;
    Some((at, length(part.length)?))
}

/// Takes one message apart: a piece for each part, in their order. `memory` has the bytes of its out-of-line memory, as far as
/// they are there.
///
/// # Errors
///
/// If the message ends too early or too late, or if its memory has no property list where there should be one.
pub fn decode<'d>(
    types: &Types<'_>,
    message: &Message<'_>,
    data: &'d [u8],
    memory: &[Bytes],
) -> Result<Vec<Piece<'d>>, Misfit> {
    /// What out-of-line memory holds, if it is short enough to say it.
    fn memory_value(
        types: &Types<'_>,
        items: Items<'_>,
        data: &[u8],
    ) -> Result<Option<Value>, Misfit> {
        if items.is_list {
            return Ok(read_items(types, items, data));
        }
        let text = match items.ty {
            ItemType::Named(REGION) => region_text(data),
            ItemType::Named(PROPERTY_LIST) if !data.is_empty() => property_list::text(data)?,
            _ => None,
        };
        Ok(text.map(Value::Text))
    }

    let mut memory = memory.iter();
    let mut pieces: Vec<Piece<'d>> = Vec::new();
    let mut end = 0;
    for part in &message.parts {
        let found = place(part, &pieces).and_then(|(at, length)| {
            end = at.checked_add(length)?;
            data.get(at..end)
        });
        let own =
            found.ok_or_else(|| Misfit(format!("the message ends before `{}` does", part.name)))?;
        let items = part.field.and_then(|field| field.items());
        let value = match (part.role, items) {
            (Role::Number | Role::List, Some(items)) => read_items(types, items, own),
            (Role::Status, _) => read_items(types, Items::one(NumberType::I32), own),
            (Role::Text, _) => {
                let text = own.split(|byte| *byte == 0).next().unwrap_or_default();
                Some(Value::Text(String::from_utf8_lossy(text).into_owned()))
            }
            (Role::Bytes, Some(items)) if items.ty == ItemType::Named(REGION) => {
                let length = match part.length {
                    Length::Varies(varying) => pieces[varying.count].value.as_ref(),
                    Length::Fixed(_) => None,
                };
                let length = length.and_then(Value::as_length).unwrap_or(own.len());
                region_text(own.get(..length).unwrap_or(own)).map(Value::Text)
            }
            (Role::Memory, Some(items)) => match memory.next() {
                Some(Bytes(data)) => memory_value(types, items, data)?,
                None => None,
            },
            _ => None,
        };
        let descriptor = match part.role {
            Role::Port | Role::Memory => Descriptor::read(own).map(|(descriptor, _)| descriptor),
            _ => None,
        };
        pieces.push(Piece {
            data: own,
            value,
            descriptor,
        });
    }
    if end != data.len() {
        let message = format!("the fields end at {end}, the message at {}", data.len());
        return Err(Misfit(message));
    }
    Ok(pieces)
}

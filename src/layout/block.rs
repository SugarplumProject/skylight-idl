//! The places of the fields in one `layout` of a format.

use super::{Items, Layouts, Misfit, limited, limited_integer};
use crate::ast::{self, Field, FieldType, NoneValue};
use crate::diagnostic::Diagnostic;
use crate::rust_names;

/// A field of a layout. One with only a key has the rest from the format with the fields of an event.
#[derive(Clone, Copy, Debug)]
pub struct BlockField<'a> {
    /// What is written here.
    pub written: &'a Field,
    /// The field with the same key there, if this one has no type.
    pub event: Option<&'a Field>,
}

impl<'a> BlockField<'a> {
    /// Its name.
    #[must_use]
    pub fn name(self) -> Option<&'a str> {
        let name = |field: &'a Field| field.name.as_ref().map(|name| name.value.as_str());
        name(self.written).or_else(|| self.event.and_then(name))
    }

    /// Its type.
    #[must_use]
    pub fn ty(self) -> Option<&'a FieldType> {
        let there = self.event.and_then(|field| field.ty.as_ref());
        self.written.ty.as_ref().or(there)
    }

    /// The value that means that there is none, if that is written.
    #[must_use]
    pub fn none(self) -> Option<&'a NoneValue> {
        let none = |field: &'a Field| field.front.attributes.none();
        none(self.written).or_else(|| self.event.and_then(none))
    }

    /// Whether the number is shown in hexadecimal, if that is written.
    #[must_use]
    pub fn hex(self) -> Option<bool> {
        let hex = |field: &Field| field.front.attributes.hex();
        hex(self.written).or_else(|| self.event.and_then(hex))
    }
}

/// Where a part of a layout is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// At this offset, or at none that is known because something in front of it has no fixed size.
    Offset(Option<u64>),
    /// Wherever its key is.
    Key(i128),
    /// In these bits of a word.
    Bits {
        /// The lowest one.
        first: i128,
        /// The highest one, which is one of them.
        last: i128,
    },
}

/// One part of a layout: a field, or bytes that no field explains.
#[derive(Clone, Debug)]
pub struct BlockPart<'a> {
    /// The name of the field. One without a name has that of its place, such as `unknown_54`.
    pub name: String,
    /// Where it is.
    pub place: Place,
    /// Its size, if that is fixed. Bits have none.
    pub size: Option<u64>,
    /// The field, or `None` for a gap.
    pub field: Option<BlockField<'a>>,
}

/// The parts of a layout.
pub type Block<'a> = Vec<BlockPart<'a>>;

impl<'a> Layouts<'a> {
    /// The field with what it has from an event's.
    #[must_use]
    pub fn block_field(&self, written: &'a Field) -> BlockField<'a> {
        let key = written.key.as_ref().filter(|_| written.ty.is_none());
        let event = key.and_then(|key| self.event_fields.get(&key.value).copied());
        BlockField { written, event }
    }

    /// Whether the values of a field of a format are easier to read in hexadecimal.
    #[must_use]
    pub fn is_block_hex(&self, field: BlockField<'a>) -> bool {
        let of_type = || {
            let items = Items::of(field.ty()?).ok()??;
            self.types.is_hex(&items.ty)
        };
        field.hex().or_else(of_type).unwrap_or(false)
    }

    /// Lays out one layout of a format. A field is behind the one in front of it, or at its `offset` with a gap before it. `size`
    /// is that of a page, which can end with a gap.
    ///
    /// # Errors
    ///
    /// If a field has no size, or starts before the one in front of it ends, or is behind the end of the page.
    pub fn block(
        &self,
        layout: &'a ast::Layout,
        size: Option<&ast::Integer>,
    ) -> Result<Block<'a>, Diagnostic> {
        let mut parts = Vec::new();
        let mut at = Some(0);
        for field in layout.fields.values() {
            self.add_to_block(&mut parts, &mut at, field)
                .map_err(|Misfit(message)| {
                    let name = field.named_type().map(|name| name.span);
                    Diagnostic::error(name.unwrap_or_else(|| field.place()), message)
                })?;
        }
        if let (Some(size), Some(end)) = (size, at) {
            let bytes = limited_integer(size)
                .map_err(|Misfit(message)| Diagnostic::error(size.span, message))?;
            if end > bytes {
                let message = format!("the fields end at {end}, and there are {bytes} bytes");
                return Err(Diagnostic::error(layout.title.span, message).also(size.span, "here"));
            }
            gap(&mut parts, end, bytes);
        }
        Ok(parts)
    }

    fn add_to_block(
        &self,
        parts: &mut Block<'a>,
        at: &mut Option<u64>,
        written: &'a Field,
    ) -> Result<(), Misfit> {
        let field = self.block_field(written);
        let name = |place: Option<i128>| {
            let of_place = || {
                let place = place.map_or_else(|| "later".to_owned(), |place| place.to_string());
                rust_names::nameless(place)
            };
            field.name().map_or_else(of_place, str::to_owned)
        };
        let attributes = &written.front.attributes;
        if let Some(bits) = attributes.bits() {
            parts.push(BlockPart {
                name: name(at.map(i128::from)),
                place: Place::Bits {
                    first: bits.first.value,
                    last: bits.last.value,
                },
                size: None,
                field: Some(field),
            });
            return Ok(());
        }

        let ty = field.ty().ok_or_else(|| {
            let key = written.key.as_ref().map_or("?", |key| &key.spelling);
            Misfit(format!(
                "`{}` has no field {key} with a type, so this one needs a name and a type",
                crate::known::EVENT
            ))
        })?;
        let items = Items::of(ty)?;
        let fixed = items
            .as_ref()
            .filter(|items| !items.is_list && !self.types.is_bytes(&items.ty));
        let size = fixed.map(|items| self.types.size(items)).transpose()?;
        let place = if let Some(key) = &written.key {
            parts.push(BlockPart {
                name: name(Some(key.value)),
                place: Place::Key(key.value),
                size,
                field: Some(field),
            });
            return Ok(());
        } else if let Some(offset) = attributes.offset() {
            let offset = limited_integer(offset)?;
            let Some(end) = at.filter(|end| *end <= offset) else {
                let name = name(at.map(i128::from));
                let message = format!("`{name}` starts before the field in front of it ends");
                return Err(Misfit(message));
            };
            gap(parts, end, offset);
            Some(offset)
        } else {
            *at
        };
        parts.push(BlockPart {
            name: name(place.map(i128::from)),
            place: Place::Offset(place),
            size,
            field: Some(field),
        });
        *at = match (place, size) {
            (Some(place), Some(size)) => Some(limited(Some(place + size))?),
            _ => None,
        };
        Ok(())
    }
}

/// Bytes that no field explains.
fn gap(parts: &mut Block<'_>, from: u64, to: u64) {
    if to > from {
        parts.push(BlockPart {
            name: "not_decoded".to_owned(),
            place: Place::Offset(Some(from)),
            size: Some(to - from),
            field: None,
        });
    }
}

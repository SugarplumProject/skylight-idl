//! Where everything is in a message, a struct and a layout of a format. No definition says it: it follows from the order and the
//! types of the fields.

mod block;
mod message;
mod string;
mod types;

pub use block::{Block, BlockField, BlockPart, Place};
pub(crate) use message::written;
pub use message::{Length, Message, Part, PartField, Role, Varying};
pub use string::StringWord;
pub use types::{ItemType, Items, Members, OnWire, StructField, Types, number_size};

use std::collections::BTreeMap;

use crate::ast::{Field, Integer};
use crate::definitions::Definitions;
use crate::diagnostic::Diagnostic;
use crate::known;

/// The largest size and offset. The header of a message has its size in a `u32`.
const LARGEST: u64 = u32::MAX as u64;

/// Something that has no layout, or bytes that don't have the one of their definition.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct Misfit(pub String);

impl From<Diagnostic> for Misfit {
    fn from(error: Diagnostic) -> Self {
        Self(error.message)
    }
}

/// The definitions with what is needed to lay them out: the sizes of the types and the fields of an event.
#[derive(Clone, Debug)]
pub struct Layouts<'a> {
    /// The definitions.
    pub definitions: &'a Definitions,
    /// The types.
    pub types: Types<'a>,
    /// The fields of an event by their keys, which other formats name without their types.
    pub event_fields: BTreeMap<i128, &'a Field>,
}

impl<'a> Layouts<'a> {
    /// Works out the sizes of all types. A type without one is no error here, only where it is used.
    #[must_use]
    pub fn new(definitions: &'a Definitions) -> Self {
        Self {
            definitions,
            types: Types::new(&definitions.types),
            event_fields: known::event_fields(definitions),
        }
    }
}

/// The size with the padding behind it.
#[must_use]
pub const fn padded(size: u64) -> u64 {
    size.next_multiple_of(4)
}

/// A size or an offset, if it is not too large.
fn limited(size: Option<u64>) -> Result<u64, Misfit> {
    size.filter(|size| *size <= LARGEST)
        .ok_or_else(|| Misfit(format!("this is larger than {LARGEST} bytes")))
}

fn limited_integer(number: &Integer) -> Result<u64, Misfit> {
    limited(u64::try_from(number.value).ok())
}

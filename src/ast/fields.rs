//! Fields of messages, structs and layouts, and their types.

use super::{Front, Integer, List, Name, Text};
use crate::words::{NumberType, PlainType, Right};

/// A field of a message, a struct or a layout.
#[derive(Clone, Debug)]
pub struct Field {
    /// Its text and its attributes.
    pub front: Front,
    /// Its name, or `None` for `_`.
    pub name: Option<Name>,
    /// Its type. Only the field of a layout can be without one.
    pub ty: Option<FieldType>,
    /// The key of an event's field, only in a layout.
    pub key: Option<Integer>,
    /// The values that it can have, only in a layout.
    pub values: Option<List<FieldValue>>,
}

/// A number that the field of a layout can have.
#[derive(Clone, Debug)]
pub struct FieldValue {
    /// Its text and its evidence.
    pub front: Front,
    /// The number.
    pub number: Integer,
}

/// What a field has on the wire (T1).
#[derive(Clone, Debug)]
pub enum FieldType {
    /// In the message itself.
    Inline(Shape),
    /// `Memory<…>`: out-of-line memory.
    Memory(Shape),
    /// `Port<…>` and the like.
    Port {
        /// What the port is.
        kind: PortKind,
        /// The right that comes with it.
        right: Right,
    },
    /// `SizeOf<…>`: the size of another field in bytes.
    SizeOf(Name),
    /// `CountOf<…>`: the number of items of another field.
    CountOf(Name),
    /// `["…"]`: another layout, as many times as there are.
    Layout(Text),
}

/// What a port is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortKind {
    /// Any port.
    Port,
    /// The port of a memory entry.
    MemoryEntry,
    /// The port of a semaphore.
    Semaphore,
}

/// How many there are.
#[derive(Clone, Debug)]
pub enum Shape {
    /// One.
    One(Element),
    /// `[T; 6]`: that many in a row.
    Times(Element, Integer),
    /// `[T]`: as many as another field says.
    List(Element),
}

/// One item of a field.
#[derive(Clone, Debug)]
pub struct Element {
    /// Its type.
    pub name: TypeName,
    /// `Be<…>`.
    pub big_endian: bool,
}

/// The type of one item.
#[derive(Clone, Debug)]
pub enum TypeName {
    /// A number.
    Number(NumberType),
    /// `str` or `bytes`.
    Plain(PlainType),
    /// A type with a definition.
    Named(Name),
}

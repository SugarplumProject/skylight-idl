//! Fields of messages, structs and layouts, and their types.

use super::{Front, Integer, List, Name, Text};
use crate::source::Span;
use crate::words::{GenericType, NumberType, PlainType, Right, Word};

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

/// The type of one item. As a text it is how it is written.
#[derive(Clone, Debug)]
pub enum TypeName {
    /// A number.
    Number(NumberType),
    /// `Bool<…>`: a yes or no. The `u8` or `u32` is how much of it is read, or written if the server sends it.
    Bool(NumberType),
    /// `str` or `bytes`.
    Plain(PlainType),
    /// A type with a definition, or the parameter of the struct that the field is in.
    Named(Name),
    /// `Name<…>`: a type with a definition and its argument.
    With(Name, Box<Argument>),
}

/// What stands in the `<…>` behind the name of a type.
#[derive(Clone, Debug)]
pub struct Argument {
    /// The type, which is never `str` or `bytes`.
    pub ty: TypeName,
    /// Where it is.
    pub span: Span,
}

impl std::fmt::Display for TypeName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Number(number) => f.write_str(number.word()),
            Self::Bool(number) => write!(f, "{}<{number}>", GenericType::Bool),
            Self::Plain(plain) => f.write_str(plain.word()),
            Self::Named(name) => f.write_str(&name.value),
            Self::With(name, argument) => write!(f, "{}<{}>", name.value, argument.ty),
        }
    }
}

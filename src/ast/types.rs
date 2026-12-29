//! Types.

use super::{CommonBlock, Field, Front, Integer, List, Name, Text};
use crate::source::Span;
use crate::words::{BlockWord, LifetimeKey, NumberType, TypeKind, Word};

/// The definition of a type.
#[derive(Clone, Debug)]
pub struct Type {
    /// Its text and its attributes.
    pub front: Front,
    /// Which kind of type it is.
    pub kind: TypeKind,
    /// What it is called.
    pub name: Name,
    /// What stands in the `<…>` behind the name of a struct or a blob. Each use has an argument for it.
    pub parameter: Option<Name>,
    /// What is on the wire (Y1). Only a struct and a unit have none.
    pub wire: Option<Wire>,
    /// What it holds, or `None` for a `;`.
    pub members: Option<List<TypeMember>>,
}

/// What a type is on the wire.
#[derive(Clone, Debug)]
pub enum Wire {
    /// `u32`.
    One(WireItem),
    /// `[u8; 16]`.
    Times(WireItem, Integer),
    /// `[i32]`.
    List(WireItem),
}

/// One item on the wire.
#[derive(Clone, Debug)]
pub enum WireItem {
    /// A number.
    Number(NumberType),
    /// Another word, such as `bplist00`.
    Other(Name),
}

impl WireItem {
    /// How it is written.
    #[must_use]
    pub fn word(&self) -> &str {
        match self {
            Self::Number(number) => number.word(),
            Self::Other(name) => &name.value,
        }
    }
}

/// What the braces of a type hold. A block has the place of its word.
#[derive(Clone, Debug)]
pub enum TypeMember {
    /// A field of a struct.
    Field(Field),
    /// A value or a bit.
    Value(Value),
    /// What happens with all other values (Y5).
    Others(Span, Front),
    /// How it comes and goes.
    Lifetime(Span, Lifetime),
    /// Facts, rules or unknowns.
    Common(Span, CommonBlock),
}

impl TypeMember {
    /// The word it starts with and its place, if it is a block.
    #[must_use]
    pub const fn word(&self) -> Option<(BlockWord, Span)> {
        match self {
            Self::Field(_) | Self::Value(_) | Self::Others(..) => None,
            Self::Lifetime(span, _) => Some((BlockWord::Lifetime, *span)),
            Self::Common(span, block) => Some((block.word(), *span)),
        }
    }
}

/// A value of an enum or a bit of flags.
#[derive(Clone, Debug)]
pub struct Value {
    /// Its text and its attributes.
    pub front: Front,
    /// Its name, or `None` for `_`.
    pub name: Option<Name>,
    /// What it is.
    pub number: ValueNumber,
}

/// The value behind the `=`.
#[derive(Clone, Debug)]
pub enum ValueNumber {
    /// A number.
    Integer(Integer),
    /// A text, such as a UUID (Y3).
    Text(Text),
    /// `1 << 11` (Y4).
    Bit(Integer),
}

/// How a thing with this id comes and goes (Y7).
#[derive(Clone, Debug)]
pub struct Lifetime {
    /// Its evidence.
    pub front: Front,
    /// The properties, each at most once, in the order of the author.
    pub properties: Vec<(LifetimeKey, Text)>,
}

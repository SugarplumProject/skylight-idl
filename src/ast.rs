//! What a file says, close to how it is written: with the place of each part, the comments, the empty lines of the author and
//! the spelling of the numbers, so that the [formatter](crate::formatter) can write the file again.
//!
//! The types are named after the words of the language. A program that only wants to know what a definition says doesn't need
//! their lists: [`Routine::request`], [`Type::values`] or [`Attributes::max`] give one part, or nothing if it is not there.

mod access;
mod attributes;
mod common;
mod fields;
mod formats;
mod routine;
mod texts;
mod types;

pub use access::Common;
pub use attributes::{Attribute, Attributes, Bits, Front, NoneValue, Spanned};
pub use common::{CommonBlock, Condition, Fact, Level, Literal, Path, Property, Rule};
pub use fields::{Argument, Element, Field, FieldType, FieldValue, PortKind, Shape, TypeName};
pub use formats::{Format, FormatBlock, Layout, Page, PortPath, Senders};
pub use routine::{Answer, ErrorStatus, Routine, RoutineBlock};
pub use types::{Lifetime, Type, TypeMember, Value, ValueNumber, Wire, WireItem};

use crate::source::Span;

/// A whole file.
#[derive(Clone, Debug)]
pub struct File {
    /// The one thing it holds.
    pub content: Entry<Content>,
    /// The comments after it.
    pub end: Vec<Comment>,
}

/// What a file holds.
#[derive(Clone, Debug)]
pub enum Content {
    /// The version of the syntax, in `syntax.sky`.
    Version(Integer),
    /// A definition.
    Item(Box<Item>),
}

/// A definition.
#[derive(Clone, Debug)]
pub enum Item {
    /// A routine.
    Routine(Routine),
    /// A type.
    Type(Type),
    /// A format.
    Format(Format),
}

impl Item {
    /// What it is called.
    #[must_use]
    pub const fn name(&self) -> &Name {
        match self {
            Self::Routine(routine) => &routine.name,
            Self::Type(definition) => &definition.name,
            Self::Format(format) => &format.name,
        }
    }
}

/// An item, a block or a declaration, with the comments that belong to it (L5).
#[derive(Clone, Debug)]
pub struct Entry<T> {
    /// The comments on lines of their own above it.
    pub before: Vec<Comment>,
    /// Whether the author left an empty line between it and what is above it, which can be a comment.
    pub empty_line: bool,
    /// The thing itself.
    pub value: T,
    /// The comment on the line where it ends.
    pub behind: Option<Comment>,
}

/// What stands in a pair of braces. It is never empty (G2).
#[derive(Clone, Debug)]
pub struct List<T> {
    /// The things in it.
    pub entries: Vec<Entry<T>>,
    /// The comments before the closing brace.
    pub end: Vec<Comment>,
}

impl<T> List<T> {
    /// The things without their comments.
    pub fn values(&self) -> impl Iterator<Item = &T> {
        self.entries.iter().map(|entry| &entry.value)
    }
}

/// A comment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comment {
    /// All of it from the `//` on, without spaces at its end.
    pub text: String,
    /// Whether the author left an empty line above it.
    pub empty_line: bool,
}

/// A text that a reader sees: the lines of a `///` text or one in quotation marks, as one line and without escapes.
#[derive(Clone, Debug)]
pub struct Text {
    /// What it says.
    pub value: String,
    /// Where it is.
    pub span: Span,
}

/// The name of something in the definitions.
#[derive(Clone, Debug)]
pub struct Name {
    /// How it is written.
    pub value: String,
    /// Where it is.
    pub span: Span,
}

/// An integer from -2⁶³ to 2⁶⁴ - 1 (L14).
#[derive(Clone, Debug)]
pub struct Integer {
    /// The number.
    pub value: i128,
    /// How it is written. The base is only for the reader (L15).
    pub spelling: String,
    /// Where it is.
    pub span: Span,
}

/// A number with a point (L16).
#[derive(Clone, Debug)]
pub struct Float {
    /// The number.
    pub value: f64,
    /// How it is written, which is also how JSON writes it.
    pub spelling: String,
    /// Where it is.
    pub span: Span,
}

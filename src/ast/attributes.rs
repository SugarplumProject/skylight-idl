//! What stands in front of a declaration: its text and its attributes.

use super::{Integer, Text};
use crate::source::Span;
use crate::value::Value;
use crate::words::{AttributeWord, Evidence, Limit, NameSource, NumberType};

/// Something with its place.
#[derive(Clone, Copy, Debug)]
pub struct Spanned<T> {
    /// The thing.
    pub value: T,
    /// Its place.
    pub span: Span,
}

/// Some bits in a row.
#[derive(Clone, Debug)]
pub struct Bits {
    /// The first bit.
    pub first: Integer,
    /// The last bit, which is one of them.
    pub last: Integer,
}

/// The value of a number that means that there is none.
#[derive(Clone, Debug)]
pub enum NoneValue {
    /// This one.
    Integer(Integer),
    /// The smallest or the largest one that the number can have. For a float it is a finite one.
    Limit(Limit),
}

impl NoneValue {
    /// The value, for a number of this kind.
    #[must_use]
    pub fn of(&self, number: NumberType) -> Value {
        let of = |least: i128, most: i128| match self {
            Self::Integer(integer) => Value::Integer(integer.value),
            Self::Limit(Limit::Min) => Value::Integer(least),
            Self::Limit(Limit::Max) => Value::Integer(most),
        };
        let of_float = |most: f64| match self {
            Self::Integer(integer) => Value::Float(integer.value as f64),
            Self::Limit(Limit::Min) => Value::Float(-most),
            Self::Limit(Limit::Max) => Value::Float(most),
        };
        match number {
            NumberType::U8 => of(0, u8::MAX.into()),
            NumberType::U16 => of(0, u16::MAX.into()),
            NumberType::U32 => of(0, u32::MAX.into()),
            NumberType::U64 => of(0, u64::MAX.into()),
            NumberType::I32 => of(i32::MIN.into(), i32::MAX.into()),
            NumberType::I64 => of(i64::MIN.into(), i64::MAX.into()),
            NumberType::F32 => of_float(f32::MAX.into()),
            NumberType::F64 => of_float(f64::MAX),
        }
    }
}

/// An attribute other than the evidence (A3).
#[derive(Clone, Debug)]
pub enum Attribute {
    /// The text says what is not known.
    Unknown,
    /// The text says what nobody reads.
    Ignored,
    /// The number is no more than a number, so it has no type.
    Plain,
    /// The recordings have this error.
    InRecordings,
    /// Whether the number is shown in hexadecimal.
    Hex(bool),
    /// Whether the values are counted in the recordings.
    Tally(bool),
    /// The largest value.
    Max(Integer),
    /// The value that means that there is none.
    None(NoneValue),
    /// The offset of a layout's field.
    Offset(Integer),
    /// The bits of a layout's field.
    Bits(Bits),
    /// The size is only our choice.
    OurSize,
    /// The layout is folded.
    Folded,
    /// Apple's name.
    Apple(Text),
    /// Where Apple's name comes from.
    Source(NameSource),
    /// The place of Apple's name.
    FoundIn(Text),
    /// The function of SkyLight that sends the message.
    Client(Text),
    /// Which events have the field, or those fields of a layout that don't say it themselves.
    Events(Text),
    /// Which values were seen.
    Seen(Text),
    /// Something else to know.
    Note(Text),
}

impl Attribute {
    /// The word it starts with.
    #[must_use]
    pub const fn word(&self) -> AttributeWord {
        match self {
            Self::Unknown => AttributeWord::Unknown,
            Self::Ignored => AttributeWord::Ignored,
            Self::Plain => AttributeWord::Plain,
            Self::InRecordings => AttributeWord::InRecordings,
            Self::Hex(_) => AttributeWord::Hex,
            Self::Tally(_) => AttributeWord::Tally,
            Self::Max(_) => AttributeWord::Max,
            Self::None(_) => AttributeWord::None,
            Self::Offset(_) => AttributeWord::Offset,
            Self::Bits(_) => AttributeWord::Bits,
            Self::OurSize => AttributeWord::OurSize,
            Self::Folded => AttributeWord::Folded,
            Self::Apple(_) => AttributeWord::Apple,
            Self::Source(_) => AttributeWord::Source,
            Self::FoundIn(_) => AttributeWord::FoundIn,
            Self::Client(_) => AttributeWord::Client,
            Self::Events(_) => AttributeWord::Events,
            Self::Seen(_) => AttributeWord::Seen,
            Self::Note(_) => AttributeWord::Note,
        }
    }
}

/// All attributes of a declaration, as if they were in one `#[…]`.
#[derive(Clone, Debug, Default)]
pub struct Attributes {
    /// The evidence, which comes first.
    pub evidence: Option<Spanned<Evidence>>,
    /// The others in the order of the author, each at most once.
    pub others: Vec<Spanned<Attribute>>,
    /// The first `#[…]`, if there is one.
    pub first: Option<Span>,
}

impl Attributes {
    /// The attribute with this word.
    #[must_use]
    pub fn get(&self, word: AttributeWord) -> Option<&Spanned<Attribute>> {
        self.others.iter().find(|each| each.value.word() == word)
    }

    /// Whether the attribute with this word is there.
    #[must_use]
    pub fn has(&self, word: AttributeWord) -> bool {
        self.get(word).is_some()
    }
}

/// What stands in front of nearly everything.
#[derive(Clone, Debug, Default)]
pub struct Front {
    /// The `///` text.
    pub text: Option<Text>,
    /// The attributes.
    pub attributes: Attributes,
}

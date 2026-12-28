//! What stands in front of a declaration: its text and its attributes.

use super::{Integer, Text};
use crate::source::Span;
use crate::words::{AttributeWord, Evidence, NameSource};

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

/// An attribute other than the evidence (A3).
#[derive(Clone, Debug)]
pub enum Attribute {
    /// The text says what is not known.
    Unknown,
    /// The text says what nobody reads.
    Ignored,
    /// The recordings have this error.
    InRecordings,
    /// Whether the number is shown in hexadecimal.
    Hex(bool),
    /// Whether the values are counted in the recordings.
    Tally(bool),
    /// The largest value.
    Max(Integer),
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
    /// Which events have the field.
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
            Self::InRecordings => AttributeWord::InRecordings,
            Self::Hex(_) => AttributeWord::Hex,
            Self::Tally(_) => AttributeWord::Tally,
            Self::Max(_) => AttributeWord::Max,
            Self::Offset(_) => AttributeWord::Offset,
            Self::Bits(_) => AttributeWord::Bits,
            Self::OurSize => AttributeWord::OurSize,
            Self::Folded => AttributeWord::Folded,
            Self::Apple(_) => AttributeWord::Apple,
            Self::Source(_) => AttributeWord::Source,
            Self::FoundIn(_) => AttributeWord::FoundIn,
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

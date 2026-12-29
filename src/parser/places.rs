//! What can have a text, an evidence and which attributes (A3 and A6).

use super::input::{Parsed, article, error};
use crate::ast::{Attributes, Front};
use crate::diagnostic::Diagnostic;
use crate::lexer::stop;
use crate::source::Span;
use crate::words::{AttributeWord, BlockWord, Evidence, Keyword, TypeKind, Word, any_of};

/// Something that a text or attributes can stand in front of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    Routine,
    NoReply,
    Type,
    Format,
    MessageField,
    StructField,
    LayoutField,
    FieldValue,
    Value,
    Others,
    Error,
    Fact,
    Rule,
    Lifetime,
    Page,
    Layout,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Need {
    Needed,
    Optional,
    Never,
}

impl Place {
    /// What it is called in a message.
    pub(super) fn describe(self) -> String {
        let field_of = |word: &str| format!("{} {word} field", article(word));
        match self {
            Self::Routine => "a routine".to_owned(),
            Self::NoReply => format!("`{}`", Keyword::None),
            Self::Type => "a type".to_owned(),
            Self::Format => "a format".to_owned(),
            Self::MessageField => field_of("message"),
            Self::StructField => field_of(TypeKind::Struct.word()),
            Self::LayoutField => field_of(BlockWord::Layout.word()),
            Self::FieldValue => "a value of a field".to_owned(),
            Self::Value => "a value".to_owned(),
            Self::Others => format!("`{}`", Keyword::Others),
            Self::Error => "an error".to_owned(),
            Self::Fact => "a fact".to_owned(),
            Self::Rule => "a rule".to_owned(),
            Self::Lifetime => format!("a {}", BlockWord::Lifetime),
            Self::Page => format!("a {}", BlockWord::Page),
            Self::Layout => format!("a {}", BlockWord::Layout),
        }
    }

    const fn text(self) -> Need {
        match self {
            Self::Routine
            | Self::Type
            | Self::FieldValue
            | Self::Others
            | Self::Error
            | Self::Rule => Need::Needed,
            Self::Format
            | Self::MessageField
            | Self::StructField
            | Self::LayoutField
            | Self::Value
            | Self::Layout => Need::Optional,
            Self::NoReply | Self::Fact | Self::Lifetime | Self::Page => Need::Never,
        }
    }

    const fn evidence(self) -> Need {
        match self {
            Self::Routine | Self::NoReply | Self::Format => Need::Optional,
            Self::Layout => Need::Never,
            _ => Need::Needed,
        }
    }

    /// The attributes other than the evidence.
    const fn attributes(self) -> &'static [AttributeWord] {
        use AttributeWord as A;

        match self {
            Self::MessageField => &[
                A::Unknown,
                A::Ignored,
                A::Plain,
                A::Hex,
                A::Tally,
                A::Max,
                A::None,
                A::Note,
            ],
            Self::StructField => &[A::Unknown, A::Plain, A::Hex, A::None],
            Self::LayoutField => &[
                A::Unknown,
                A::Plain,
                A::Hex,
                A::None,
                A::Offset,
                A::Bits,
                A::Events,
                A::Seen,
                A::Note,
            ],
            Self::Value => &[A::Unknown, A::Apple],
            Self::Error => &[A::InRecordings],
            Self::Type => &[A::Hex, A::Tally, A::Apple, A::Source, A::FoundIn],
            Self::Page => &[A::OurSize],
            Self::Layout => &[A::Folded, A::Events],
            Self::Routine => &[A::Client],
            Self::NoReply
            | Self::Format
            | Self::FieldValue
            | Self::Others
            | Self::Fact
            | Self::Rule
            | Self::Lifetime => &[],
        }
    }

    /// Checks what stands in front of a declaration. What is missing is reported at the declaration (E3).
    pub(super) fn check(self, front: &Front, declaration: Span) -> Parsed<()> {
        let what = self.describe();
        match (&front.text, self.text()) {
            (Some(text), Need::Never) => {
                return error(text.span, format!("{what} has no `///` text"));
            }
            (None, Need::Needed) => {
                return error(
                    declaration,
                    format!("no text: {what} starts with a `///` text"),
                );
            }
            _ => {}
        }
        self.check_attributes(&front.attributes, declaration)
    }

    fn check_attributes(self, attributes: &Attributes, declaration: Span) -> Parsed<()> {
        let what = self.describe();
        match (&attributes.evidence, attributes.first, self.evidence()) {
            (Some(evidence), Some(first), Need::Never) => {
                let error = Diagnostic::error(first, format!("{what} has no evidence"));
                return Err(stop(error.help(format!("remove `{}`", evidence.value))));
            }
            (None, _, Need::Needed) => {
                let forms = Evidence::ALL.iter().map(|word| format!("`#[{word}]`"));
                let message = format!("no evidence: {what} starts with {}", any_of(forms));
                return error(declaration, message);
            }
            _ => {}
        }
        let allowed = self.attributes();
        let wrong = attributes
            .others
            .iter()
            .find(|each| !allowed.contains(&each.value.word()));
        let Some(wrong) = wrong else {
            return Ok(());
        };
        let word = wrong.value.word();
        let error = Diagnostic::error(wrong.span, format!("{what} has no `{word}`"));
        Err(stop(if allowed.is_empty() {
            error.help(format!("{what} has no attributes other than the evidence"))
        } else {
            let allowed = allowed.iter().map(|word| format!("`{word}`"));
            error.help(format!("{what} can have {}", any_of(allowed)))
        }))
    }
}

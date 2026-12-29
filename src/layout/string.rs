//! What is known about the two numbers in front of an inline string. No definition has them, so their texts are here.

use super::PartField;
use crate::definitions::Way;
use crate::words::Evidence;

/// What the offset word or the length of an inline string says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StringWord {
    /// What it means, or for the offset word who does not read it.
    pub text: String,
    /// Whether the text says what nobody reads, as `#[ignored]` does.
    pub is_ignored: bool,
    /// How we know it.
    pub evidence: Evidence,
}

impl PartField<'_> {
    /// The text of one of the numbers in front of an inline string, or `None` for a field that is in a definition.
    #[must_use]
    pub fn string_word(self, way: Way) -> Option<StringWord> {
        let (text, is_ignored) = match self {
            Self::Written(_) => return None,
            Self::TextOffset(_) => {
                let ignored = match way {
                    Way::Request => "The server does not read it.",
                    Way::Reply => "It is not initialized.",
                };
                (format!("The string's offset word. {ignored}"), true)
            }
            Self::TextLength(string) => {
                let name = string.name.as_ref().map_or("", |name| &name.value);
                // A string without one has no layout.
                let max = string.front.attributes.max();
                let max = max.map_or(0, |max| max.value);
                let text = format!("Length of `{name}` with its NUL, at most {max}.");
                (text, false)
            }
        };
        Some(StringWord {
            text,
            is_ignored,
            evidence: Evidence::Binary,
        })
    }
}

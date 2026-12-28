//! The examples of messages, with their bytes.

use serde::Deserialize;
use serde::de::{Deserializer, Error};
use toml::Spanned;

use super::counts::Way;
use super::status::Status;
use crate::old_words::{OldWord, old_evidence};
use crate::words::{Evidence, Word, any_of};

/// A whole file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct File {
    #[serde(default)]
    pub(super) vector: Vec<Vector>,
}

/// One example: a call of a routine, or a message that is none.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vector {
    /// What it is called.
    pub name: Spanned<String>,
    /// What it shows.
    pub title: Spanned<String>,
    /// Where it comes from.
    #[serde(rename = "from")]
    pub origin: Origin,
    /// The run that has it.
    pub recording: Option<Spanned<String>>,
    /// How we know it, if it was not recorded. The file has the old word for it.
    #[serde(default, deserialize_with = "evidence")]
    pub evidence: Option<Evidence>,
    /// The status of a request that was refused.
    pub status: Option<Status>,
    /// Whether the memory has only its first bytes.
    pub cut: Option<bool>,
    /// Whether no reply was recorded.
    pub no_reply: Option<bool>,
    /// The bytes of the request.
    pub request: Option<Bytes>,
    /// The bytes of each piece of its memory.
    #[serde(default)]
    pub request_memory: Vec<Bytes>,
    /// The bytes of the reply.
    pub reply: Option<Bytes>,
    /// The bytes of each piece of its memory.
    #[serde(default)]
    pub reply_memory: Vec<Bytes>,
    /// The bytes of a message that is no call.
    pub message: Option<Bytes>,
}

/// Where a vector comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    /// A recording has it.
    Recorded,
    /// Somebody made it.
    Constructed,
}

/// As it is written.
impl std::fmt::Display for Origin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Recorded => "recorded",
            Self::Constructed => "constructed",
        })
    }
}

impl Vector {
    /// The bytes of one message.
    #[must_use]
    pub const fn bytes(&self, way: Way) -> Option<&Bytes> {
        match way {
            Way::Request => self.request.as_ref(),
            Way::Reply => self.reply.as_ref(),
        }
    }

    /// The bytes of its memory.
    #[must_use]
    pub fn memory(&self, way: Way) -> &[Bytes] {
        match way {
            Way::Request => &self.request_memory,
            Way::Reply => &self.reply_memory,
        }
    }
}

/// Bytes, written as two hexadecimal digits for each, with spaces and line breaks between them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bytes(pub Vec<u8>);

impl Bytes {
    /// The bytes that a text stands for, or `None` if it has anything else in it.
    #[must_use]
    pub fn from_hex(text: &str) -> Option<Self> {
        let digit = |byte: u8| char::from(byte).to_digit(16);
        let mut bytes = Vec::new();
        for word in text.split_ascii_whitespace() {
            for pair in word.as_bytes().chunks(2) {
                let [high, low] = *pair else {
                    return None;
                };
                bytes.push(u8::try_from(digit(high)? * 16 + digit(low)?).ok()?);
            }
        }
        Some(Self(bytes))
    }
}

/// Without spaces.
impl std::fmt::Display for Bytes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

impl<'de> Deserialize<'de> for Bytes {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::from_hex(&text)
            .ok_or_else(|| D::Error::custom("bytes are pairs of hexadecimal digits"))
    }
}

fn evidence<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Evidence>, D::Error> {
    let word = String::deserialize(deserializer)?;
    let evidence = old_evidence(&word).ok_or_else(|| {
        let words = Evidence::ALL
            .iter()
            .map(|evidence| format!("`{}`", evidence.old_word()));
        D::Error::custom(format!("no evidence `{word}`: it is {}", any_of(words)))
    })?;
    Ok(Some(evidence))
}

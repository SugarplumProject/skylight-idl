//! The status with which the server refuses a request.

use indexmap::IndexMap;
use serde::{Deserialize, Deserializer};
use toml::Spanned;

/// The number that a refused request gets in its reply, which is the code of one of the routine's errors.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(from = "i64")]
pub struct Status(pub i128);

impl From<i64> for Status {
    fn from(status: i64) -> Self {
        Self(status.into())
    }
}

impl std::fmt::Display for Status {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// A status as a key of a table. Keys are texts in TOML, so it has to be a number as it is usually written.
#[derive(PartialEq, Eq, Hash, Deserialize)]
#[serde(try_from = "String")]
struct Key(Status);

impl TryFrom<String> for Key {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        let status = text.parse().ok().map(Status);
        let status = status.filter(|status| status.to_string() == text);
        let status = status.ok_or_else(|| format!("the status `{text}` is no number"))?;
        Ok(Self(status))
    }
}

/// Reads a table with a status as each key.
pub(super) fn by_status<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<IndexMap<Spanned<Status>, u64>, D::Error> {
    let by_key = IndexMap::<Spanned<Key>, u64>::deserialize(deserializer)?;
    let by_status = by_key.into_iter().map(|(key, count)| {
        let span = key.span();
        (Spanned::new(span, key.into_inner().0), count)
    });
    Ok(by_status.collect())
}

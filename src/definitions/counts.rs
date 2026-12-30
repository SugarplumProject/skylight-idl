//! The recordings, and what was seen in them.

use indexmap::IndexMap;
use serde::Deserialize;
use serde::de::{Deserializer, Error};
use toml::Spanned;
use toml::value::Datetime;

use super::Definitions;
use super::status::{Status, by_status};
use crate::ast::{ErrorStatus, List, Routine};
use crate::value::Value;
use crate::words::{AttributeWord, BlockWord};

/// One or more runs that are counted together.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recording {
    /// The names of the runs.
    pub files: Vec<String>,
    /// The day.
    pub recorded: Datetime,
    /// What happens in them.
    pub about: String,
}

/// What one recording has of a routine.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoutineCounts {
    /// How many requests.
    pub samples: u64,
    /// The sizes of the requests, if they can vary.
    #[serde(default)]
    pub sizes: Vec<u64>,
    /// The sizes of the replies, if they can vary.
    #[serde(default)]
    pub reply_sizes: Vec<u64>,
    /// How many requests got a status other than 0, by the status.
    #[serde(default, deserialize_with = "by_status")]
    pub refused: IndexMap<Spanned<Status>, u64>,
    /// The values of the request's fields.
    #[serde(default)]
    pub request: IndexMap<Spanned<String>, Seen>,
    /// The values of the reply's fields.
    #[serde(default)]
    pub reply: IndexMap<Spanned<String>, Seen>,
}

/// The values of one field: each of them, or only how many they are.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Seen {
    /// Each value, and how many samples have it.
    #[serde(default, deserialize_with = "pairs")]
    pub values: Vec<(Value, u64)>,
    /// How many different values there are.
    pub distinct: Option<u64>,
    /// How many samples have memory whose bytes were not saved.
    #[serde(default)]
    pub not_saved: u64,
}

/// Lists with a value and a number. Serde's own pairs would leave out what else such a list has.
fn pairs<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<(Value, u64)>, D::Error> {
    let lists = Vec::<Vec<Value>>::deserialize(deserializer)?;
    let pair = |list: Vec<Value>| {
        let [value, Value::Integer(count)] = <[Value; 2]>::try_from(list).ok()? else {
            return None;
        };
        Some((value, u64::try_from(count).ok()?))
    };
    lists
        .into_iter()
        .map(|list| pair(list).ok_or_else(|| D::Error::custom("each value is `[VALUE, SAMPLES]`")))
        .collect()
}

/// One of the two messages of a routine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// From the client to the server.
    Request,
    /// And back.
    Reply,
}

impl Way {
    /// Both, in their order.
    pub const ALL: [Self; 2] = [Self::Request, Self::Reply];
}

/// The word that starts its fields.
impl std::fmt::Display for Way {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Request => BlockWord::Request.fmt(f),
            Self::Reply => BlockWord::Reply.fmt(f),
        }
    }
}

impl RoutineCounts {
    /// How many requests were refused. A sum that is too large for the type is more than there can be samples.
    #[must_use]
    pub fn all_refused(&self) -> u64 {
        self.refused.values().copied().fold(0, u64::saturating_add)
    }

    /// The values of the fields of one message.
    #[must_use]
    pub const fn seen(&self, way: Way) -> &IndexMap<Spanned<String>, Seen> {
        match way {
            Way::Request => &self.request,
            Way::Reply => &self.reply,
        }
    }

    /// The sizes of one message.
    #[must_use]
    pub fn sizes(&self, way: Way) -> &[u64] {
        match way {
            Way::Request => &self.sizes,
            Way::Reply => &self.reply_sizes,
        }
    }
}

/// What the recordings have of one routine. All of it is in the order of `recordings.toml`.
impl Definitions {
    /// The recordings in which the routine was counted, also if there was nothing to count.
    pub fn counted(&self, routine: &str) -> impl Iterator<Item = (&str, &RoutineCounts)> {
        self.recordings.content.keys().filter_map(move |recording| {
            let counts = self.counts.get(recording)?.content.get(routine)?;
            Some((recording.as_str(), counts))
        })
    }

    /// How many requests each recording has, without those that have none.
    pub fn samples(&self, routine: &str) -> impl Iterator<Item = (&str, u64)> {
        self.counted(routine)
            .map(|(recording, counts)| (recording, counts.samples))
            .filter(|(_, samples)| *samples > 0)
    }

    /// How many requests got this status, without the recordings that have none.
    pub fn refused(&self, routine: &str, status: Status) -> impl Iterator<Item = (&str, u64)> {
        self.counted(routine)
            .filter_map(move |(recording, counts)| {
                let mut all = counts.refused.iter();
                let (_, refused) = all.find(|(own, _)| *own.get_ref() == status)?;
                (*refused > 0).then_some((recording, *refused))
            })
    }

    /// How many requests got this error, by recording. If several errors of the routine have the same code, the number is with the
    /// one that has `in_recordings`, and all others get nothing.
    pub fn refused_with<'d>(
        &'d self,
        routine: &'d Routine,
        error: &ErrorStatus,
    ) -> impl Iterator<Item = (&'d str, u64)> {
        let has_code = |other: &&ErrorStatus| other.code.value == error.code.value;
        let all = routine.errors().into_iter().flat_map(List::values);
        let is_the_one = error.front.attributes.has(AttributeWord::InRecordings)
            || all.filter(has_code).count() == 1;
        let refused = self.refused(&routine.name.value, Status(error.code.value));
        refused.filter(move |_| is_the_one)
    }

    /// The sizes that the messages had, from the smallest to the largest, if they can vary.
    #[must_use]
    pub fn recorded_sizes(&self, routine: &str, way: Way) -> Vec<u64> {
        let mut sizes: Vec<_> = self
            .counted(routine)
            .flat_map(|(_, counts)| counts.sizes(way))
            .copied()
            .collect();
        sizes.sort_unstable();
        sizes.dedup();
        sizes
    }

    /// The names of the first routines that a recording was not counted for, and how many more there are.
    pub fn not_counted(&self) -> impl Iterator<Item = String> {
        /// How many names are shown.
        const MOST_NAMES: usize = 3;

        self.recordings.content.keys().filter_map(|recording| {
            let counts = self.counts.get(recording).map(|counts| &counts.content);
            let is_missing =
                |name: &&String| !counts.is_some_and(|counts| counts.contains_key(name.as_str()));
            let missing: Vec<_> = self
                .routines
                .keys()
                .filter(is_missing)
                .map(String::as_str)
                .collect();
            let some = missing[..missing.len().min(MOST_NAMES)].join(", ");
            let more = match missing.len().saturating_sub(MOST_NAMES) {
                0 => String::new(),
                more => format!(" and {more} more"),
            };
            (!missing.is_empty()).then(|| {
                format!("not counted in `{recording}`: {some}{more}. `skylight-idl count` does it")
            })
        })
    }
}

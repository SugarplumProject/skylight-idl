//! What was seen in all recordings together.

use indexmap::IndexMap;

use super::{Definitions, Way};
use crate::value::Value;

/// A field with more different values has only their number, as in the files of the counts.
const MOST_VALUES: usize = 8;

/// What a field had in all recordings that counted it.
#[derive(Clone, Debug, PartialEq)]
pub struct AllSeen<'a> {
    /// Its values.
    pub values: SeenValues<'a>,
    /// How many samples have memory whose bytes were not saved.
    pub not_saved: u64,
}

/// The values of a field, or only how many they are.
#[derive(Clone, Debug, PartialEq)]
pub enum SeenValues<'a> {
    /// Each value with the number of samples that have it, the most frequent first.
    Each(Vec<(&'a Value, u64)>),
    /// They are too many to name them.
    Distinct {
        /// How many different ones there are.
        number: u64,
        /// Whether there can be more, because several recordings have the field and one of them has only a number.
        at_least: bool,
    },
}

impl Definitions {
    /// What a field of a message had in all recordings, or `None` if no recording counted it. `field` is the name of the part in
    /// its [layout](crate::layout::Part::name).
    #[must_use]
    pub fn seen(&self, routine: &str, way: Way, field: &str) -> Option<AllSeen<'_>> {
        let counted = self.counted(routine);
        let all: Vec<_> = counted
            .filter_map(|(_, counts)| counts.seen(way).get(field))
            .collect();
        if all.is_empty() {
            return None;
        }
        let mut counts: IndexMap<String, (&Value, u64)> = IndexMap::new();
        for (value, count) in all.iter().flat_map(|seen| &seen.values) {
            let (_, sum) = counts.entry(value.to_string()).or_insert((value, 0));
            *sum = sum.saturating_add(*count);
        }
        let most = all.iter().filter_map(|seen| seen.distinct).max();
        let different = u64::try_from(counts.len()).unwrap_or(u64::MAX);
        let values = if most.is_some() || counts.len() > MOST_VALUES {
            SeenValues::Distinct {
                number: most.unwrap_or_default().max(different),
                at_least: most.is_some() && all.len() > 1,
            }
        } else {
            // Those with the same number of samples stay in their order.
            let mut values: Vec<_> = counts.into_values().collect();
            values.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
            SeenValues::Each(values)
        };
        let not_saved = all.iter().map(|seen| seen.not_saved);
        Some(AllSeen {
            values,
            not_saved: not_saved.fold(0, u64::saturating_add),
        })
    }
}

//! What was seen in all recordings together.

use indexmap::IndexMap;
use serde_json::{Value as Json, json};

use super::value_data;
use crate::definitions::{Definitions, Way};
use crate::json::{Table, put};
use crate::value::Value;

/// A field with more different values has only their number, as in the files of the counts.
const MOST_VALUES: usize = 8;

/// The values of a field with the number of samples for each, the most frequent first, or how many they are if they are many. That
/// is `at_least` so many if several recordings have the field and one of them has only a number. `not_saved` counts the samples
/// whose memory is missing. `None` if nothing was written down.
pub(super) fn seen_data(
    definitions: &Definitions,
    routine: &str,
    way: Way,
    field: &str,
) -> Option<Json> {
    let counted = definitions.counted(routine);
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
    let mut table = Table::new();
    let most = all.iter().filter_map(|seen| seen.distinct).max();
    let different = u64::try_from(counts.len()).unwrap_or(u64::MAX);
    if most.is_some() || counts.len() > MOST_VALUES {
        put(
            &mut table,
            "distinct",
            most.unwrap_or_default().max(different),
        );
        if most.is_some() && all.len() > 1 {
            put(&mut table, "at_least", true);
        }
    } else {
        // Those with the same number of samples stay in their order.
        let mut values: Vec<_> = counts.into_values().collect();
        values.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        let values = values
            .iter()
            .map(|(value, count)| json!([value_data(value), count]));
        put(&mut table, "values", values.collect::<Vec<_>>());
    }
    let missing = all.iter().map(|seen| seen.not_saved);
    let missing = missing.fold(0, u64::saturating_add);
    if missing > 0 {
        put(&mut table, "not_saved", missing);
    }
    Some(table.into())
}

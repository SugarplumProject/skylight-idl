//! What was seen in all recordings together.

use serde_json::{Value as Json, json};

use super::value_data;
use crate::definitions::{AllSeen, SeenValues};
use crate::json::{Table, put};

/// `values`, or `distinct` with `at_least` if there can be more. `not_saved` is left out if it is 0.
pub(super) fn seen_data(seen: &AllSeen<'_>) -> Json {
    let mut table = Table::new();
    match &seen.values {
        SeenValues::Each(values) => {
            let values = values
                .iter()
                .map(|(value, count)| json!([value_data(value), count]));
            put(&mut table, "values", values.collect::<Vec<_>>());
        }
        SeenValues::Distinct { number, at_least } => {
            put(&mut table, "distinct", *number);
            if *at_least {
                put(&mut table, "at_least", true);
            }
        }
    }
    if seen.not_saved > 0 {
        put(&mut table, "not_saved", seen.not_saved);
    }
    table.into()
}

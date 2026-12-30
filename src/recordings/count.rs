//! Counts the samples of a routine and the values of its fields.

use std::cmp::{Ordering, Reverse};
use std::collections::BTreeMap;

use indexmap::IndexMap;

use super::samples::{RecordedRoutine, Sample};
use crate::definitions::{RoutineCounts, Seen, Way};
use crate::layout::{Layouts, Message};
use crate::value::Value;

/// A field with more values than this has only their number written down.
pub(super) const MOST_VALUES: usize = 8;
/// The value of memory that there are no words for, such as a region of several rectangles.
const SOMETHING_ELSE: &str = "something else";

/// What one recording has of a routine, as its file in `counts/` says it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Counted {
    pub(super) samples: u64,
    /// The different sizes, or `None` if they can't vary.
    pub(super) sizes: Option<Vec<u64>>,
    pub(super) reply_sizes: Option<Vec<u64>>,
    /// How many requests got a status, by the status.
    pub(super) refused: BTreeMap<i128, u64>,
    pub(super) request: IndexMap<String, Seen>,
    pub(super) reply: IndexMap<String, Seen>,
}

impl Counted {
    pub(super) fn new(
        layouts: &Layouts<'_>,
        routine: &RecordedRoutine<'_>,
        samples: &[Sample],
    ) -> Self {
        let mut counted = Self {
            samples: number(samples.len()),
            ..Self::default()
        };
        if samples.is_empty() {
            return counted;
        }
        for sample in samples.iter().filter(|sample| sample.status != 0) {
            *counted.refused.entry(sample.status.into()).or_default() += 1;
        }
        let messages = &routine.messages;
        let request_sizes = samples.iter().map(|sample| sample.request_size);
        counted.sizes = sizes(messages.of(Way::Request), request_sizes);
        let reply_sizes = samples.iter().filter_map(|sample| sample.reply_size);
        counted.reply_sizes = sizes(messages.of(Way::Reply), reply_sizes);
        counted.request = seen(layouts, messages.of(Way::Request), samples, Way::Request);
        counted.reply = seen(layouts, messages.of(Way::Reply), samples, Way::Reply);
        counted
    }

    pub(super) const fn seen(&self, way: Way) -> &IndexMap<String, Seen> {
        match way {
            Way::Request => &self.request,
            Way::Reply => &self.reply,
        }
    }
}

/// What a file says, in the same form.
impl From<&RoutineCounts> for Counted {
    fn from(counts: &RoutineCounts) -> Self {
        let sizes = |way| {
            let sizes = counts.sizes(way);
            (!sizes.is_empty()).then(|| sizes.to_vec())
        };
        let seen = |way| {
            let seen = counts.seen(way).iter();
            seen.map(|(name, seen)| (name.get_ref().clone(), seen.clone()))
                .collect()
        };
        let refused = counts.refused.iter();
        Self {
            samples: counts.samples,
            sizes: sizes(Way::Request),
            reply_sizes: sizes(Way::Reply),
            refused: refused
                .map(|(status, count)| (status.get_ref().0, *count))
                .collect(),
            request: seen(Way::Request),
            reply: seen(Way::Reply),
        }
    }
}

fn number(count: usize) -> u64 {
    u64::try_from(count).unwrap_or(u64::MAX)
}

fn sizes(message: Option<&Message<'_>>, sizes: impl Iterator<Item = usize>) -> Option<Vec<u64>> {
    message.filter(|message| message.least != message.most)?;
    let mut sizes: Vec<_> = sizes.map(number).collect();
    sizes.sort_unstable();
    sizes.dedup();
    Some(sizes)
}

/// The values of all fields that are worth it, in the order of the message.
fn seen(
    layouts: &Layouts<'_>,
    message: Option<&Message<'_>>,
    samples: &[Sample],
    way: Way,
) -> IndexMap<String, Seen> {
    // What was refused has no fields in its reply.
    let samples: Vec<_> = samples
        .iter()
        .map(|sample| sample.fields(way))
        .filter(|fields| !fields.values.is_empty())
        .collect();
    if samples.is_empty() {
        return IndexMap::new();
    }
    let fields = message.into_iter().flat_map(Message::fields);
    let fields = fields.filter(|(part, field)| layouts.is_counted(part.role, *field));
    fields
        .map(|(part, _)| {
            let is_saved = samples
                .iter()
                .filter(|sample| !sample.not_saved.contains(&part.name));
            let values = is_saved.map(|sample| {
                let value = sample.values.get(&part.name).cloned().flatten();
                value.unwrap_or_else(|| Value::Text(SOMETHING_ELSE.to_owned()))
            });
            (part.name.clone(), count_values(values, samples.len()))
        })
        .collect()
}

/// The different values, the most frequent first. `all` is the number of samples, also of those whose memory was not saved.
fn count_values(values: impl Iterator<Item = Value>, all: usize) -> Seen {
    let mut values: Vec<_> = values.collect();
    values.sort_by(order);
    let saved = values.len();
    let mut counts: Vec<(Value, u64)> = Vec::new();
    for value in values {
        match counts.last_mut() {
            Some((last, count)) if order(last, &value) == Ordering::Equal => *count += 1,
            _ => counts.push((value, 1)),
        }
    }
    let not_saved = number(all - saved);
    if counts.len() > MOST_VALUES {
        return Seen {
            values: Vec::new(),
            distinct: Some(number(counts.len())),
            not_saved,
        };
    }
    // Those with the same number stay in the order of the values.
    counts.sort_by_key(|(_, count)| Reverse(*count));
    Seen {
        values: counts,
        distinct: None,
        not_saved,
    }
}

/// Whether a field has the same values as often, in the same order.
pub(super) fn is_same(one: &Seen, other: &Seen) -> bool {
    let mut pairs = one.values.iter().zip(&other.values);
    one.distinct == other.distinct
        && one.not_saved == other.not_saved
        && one.values.len() == other.values.len()
        && pairs.all(|((one, count), (other, times))| count == times && order(one, other).is_eq())
}

/// The order of two values. An integer and a float are equal if they are the same number.
pub(super) fn order(one: &Value, other: &Value) -> Ordering {
    /// The place of a kind among the others.
    const fn kind(value: &Value) -> u8 {
        match value {
            Value::Integer(_) | Value::Float(_) => 0,
            Value::Text(_) => 1,
            Value::List(_) => 2,
        }
    }

    let floats = |one: f64, other: f64| {
        let order = one.partial_cmp(&other);
        order.unwrap_or_else(|| one.total_cmp(&other))
    };
    match (one, other) {
        (Value::Integer(one), Value::Integer(other)) => one.cmp(other),
        (Value::Float(one), Value::Float(other)) => floats(*one, *other),
        (Value::Integer(one), Value::Float(other)) => floats(*one as f64, *other),
        (Value::Float(one), Value::Integer(other)) => floats(*one, *other as f64),
        (Value::Text(one), Value::Text(other)) => one.cmp(other),
        (Value::List(one), Value::List(other)) => {
            let mut pairs = one.iter().zip(other);
            let first = pairs.find_map(|(one, other)| {
                let order = order(one, other);
                order.is_ne().then_some(order)
            });
            first.unwrap_or_else(|| one.len().cmp(&other.len()))
        }
        _ => kind(one).cmp(&kind(other)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn integers(values: impl IntoIterator<Item = i128>) -> impl Iterator<Item = Value> {
        values.into_iter().map(Value::Integer)
    }

    #[test]
    fn a_field_with_many_values_has_only_their_number() {
        let seen = count_values(integers(0..9), 9);
        assert_eq!((seen.distinct, seen.values.len()), (Some(9), 0));
        let seen = count_values(integers(0..8), 8);
        assert_eq!((seen.distinct, seen.values.len()), (None, 8));
    }

    #[test]
    fn the_most_frequent_value_comes_first() {
        let seen = count_values(integers([3, 1, 2, 2, 1]), 7);
        let wanted = [(1, 2), (2, 2), (3, 1)].map(|(value, count)| (Value::Integer(value), count));
        assert_eq!((&seen.values[..], seen.not_saved), (&wanted[..], 2));
    }

    #[test]
    fn values_are_compared_as_what_they_are() {
        let seen = |value: Value| Seen {
            values: vec![(value, 2)],
            ..Seen::default()
        };
        let text = || Value::Text("1".to_owned());
        let one = seen(Value::Integer(1));
        assert!(is_same(&one, &seen(Value::Integer(1))));
        assert!(is_same(&one, &seen(Value::Float(1.0))));
        assert!(!is_same(&one, &seen(text())));
        let list = |value| seen(Value::List(vec![value]));
        assert!(!is_same(&list(text()), &list(Value::Integer(1))));
        assert!(!is_same(&one, &Seen::default()));
        let missing = Seen {
            not_saved: 1,
            ..one.clone()
        };
        assert!(!is_same(&one, &missing));
    }

    #[test]
    fn values_have_an_order() {
        let list = |values: &[i128]| Value::List(integers(values.iter().copied()).collect());
        for (one, other, wanted) in [
            (Value::Integer(1), Value::Float(1.0), Ordering::Equal),
            (Value::Float(0.0), Value::Float(-0.0), Ordering::Equal),
            (
                Value::Float(f64::NAN),
                Value::Float(f64::NAN),
                Ordering::Equal,
            ),
            (Value::Integer(2), Value::Float(1.5), Ordering::Greater),
            (
                Value::Text("a".to_owned()),
                Value::Text("b".to_owned()),
                Ordering::Less,
            ),
            (list(&[1, 2]), list(&[1, 3]), Ordering::Less),
            (list(&[1]), list(&[1, 0]), Ordering::Less),
        ] {
            assert_eq!(order(&one, &other), wanted, "{one:?} {other:?}");
            assert_eq!(order(&other, &one), wanted.reverse());
        }
    }
}

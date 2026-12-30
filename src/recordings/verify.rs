//! Compares the counts, the facts with conditions, the routines without a reply and the examples with the recordings.

use toml::Spanned;

use super::count::{Counted, is_same, order};
use super::samples::{Recorded, RecordedRoutine, Sample, status};
use super::trace::RecordedCall;
use crate::ast::{Answer, Common, Condition, List, Literal, Path, Property};
use crate::decode::neutral;
use crate::definitions::{Bytes, Origin, Seen, Vector, Way};
use crate::diagnostic::Diagnostic;
use crate::layout::Members;
use crate::source::{Source, Span};
use crate::value::Value;

/// What `verify` finds in one file.
type InFile<'a> = (&'a Source, Vec<Diagnostic>);

/// A field of a message, or of a struct in one.
struct FieldPlace<'p> {
    way: Way,
    field: &'p str,
    /// Where it is in the value of the field: an index for each struct on the way.
    inside: Vec<usize>,
}

impl FieldPlace<'_> {
    fn value<'s>(&self, sample: &'s Sample) -> Option<&'s Value> {
        let value = sample.fields(self.way).values.get(self.field)?.as_ref();
        self.inside.iter().fold(value, |value, index| match value? {
            Value::List(values) => values.get(*index),
            _ => None,
        })
    }

    fn is_saved(&self, sample: &Sample) -> bool {
        !sample.fields(self.way).not_saved.contains(self.field)
    }
}

impl<'a> Recorded<'a> {
    /// Where the definitions differ from the recordings, by file. A file without an error is left out.
    #[must_use]
    pub fn verify(&self) -> Vec<InFile<'a>> {
        let mut found = self.counts_that_differ();
        for routine in self.routines.values() {
            let mut errors = Vec::new();
            errors.extend(one_way_that_differs(routine));
            let facts = routine.routine.facts();
            let conditions = facts.filter_map(|fact| fact.holds.as_ref());
            for condition in conditions.flat_map(List::values) {
                self.condition(routine, condition, &mut errors);
            }
            found.push((routine.source, errors));
        }
        found.extend(self.vectors_without_a_call());
        found.retain(|(_, errors)| !errors.is_empty());
        found
    }

    fn counts_that_differ(&self) -> Vec<InFile<'a>> {
        let definitions = self.layouts.definitions;
        let mut found = Vec::new();
        for recording in self.traces.recordings.keys() {
            let not_counted = |what: &str| {
                let message = format!("not counted yet: {what}");
                Diagnostic::error(Span::default(), message).help("run `skylight-idl count`")
            };
            let Some(document) = definitions.counts.get(recording) else {
                let error = not_counted(recording);
                found.push((&definitions.recordings.source, vec![error]));
                continue;
            };
            let mut errors = Vec::new();
            let mut missing = Vec::new();
            for (name, routine) in &self.routines {
                let samples = &routine.samples[recording.as_str()];
                let counted = Counted::new(self.layouts, routine, samples);
                match document.content.get_key_value(*name) {
                    None => missing.push(*name),
                    Some((place, written)) => {
                        compare(place, &written.into(), &counted, &mut errors);
                    }
                }
            }
            if !missing.is_empty() {
                errors.push(not_counted(&missing.join(", ")));
            }
            found.push((&document.source, errors));
        }
        found
    }

    /// Whether every sample with the values of `when` has those of `then`, and how many there are. A sample that did not save the
    /// memory it is about does not count.
    fn condition(
        &self,
        routine: &RecordedRoutine<'a>,
        condition: &Condition,
        found: &mut Vec<Diagnostic>,
    ) {
        let recordings = &self.layouts.definitions.recordings.content;
        let all: Vec<_> = match &condition.recording {
            Some(recording) => vec![recording.value.as_str()],
            None => recordings.keys().map(String::as_str).collect(),
        };
        let samples: Option<Vec<_>> = all
            .into_iter()
            .map(|name| routine.samples.get(name))
            .collect();
        let Some(samples) = samples else {
            return;
        };
        let when = self.places_of(routine, &condition.when, found);
        let then = self.places_of(routine, &condition.then, found);
        let matches = |sample: &Sample, wanted: &[(FieldPlace<'_>, Value)]| {
            wanted.iter().all(|(place, wanted)| {
                let value = place.value(sample);
                value.is_some_and(|value| order(value, wanted).is_eq())
            })
        };
        let is_saved = |sample: &&Sample| {
            let mut places = when.iter().chain(&then);
            places.all(|(place, _)| place.is_saved(sample))
        };
        let samples = samples.into_iter().flatten();
        let chosen = samples.filter(is_saved);
        let chosen: Vec<_> = chosen.filter(|sample| matches(sample, &when)).collect();
        let right = chosen.iter().filter(|sample| matches(sample, &then));
        let (right, chosen) = (right.count(), chosen.len());
        let count = &condition.count;
        if right != chosen || i128::try_from(chosen) != Ok(count.value) {
            let message = format!(
                "{right} of {chosen} samples fit this, and not {} of them",
                count.value
            );
            found.push(Diagnostic::error(count.span, message));
        }
    }

    /// The fields that a condition names, each with its value there.
    fn places_of<'p>(
        &self,
        routine: &RecordedRoutine<'a>,
        properties: &'p [Property],
        found: &mut Vec<Diagnostic>,
    ) -> Vec<(FieldPlace<'p>, Value)> {
        let mut places = Vec::new();
        for Property { path, value } in properties {
            if let Some(place) = self.place_of(routine, path) {
                places.push((place, literal(value)));
            } else {
                let message = format!("`{}` names no field", path.value);
                found.push(Diagnostic::error(path.span, message));
            }
        }
        places
    }

    /// The field that a path names. `reply.` before it means the reply's of two.
    fn place_of<'p>(
        &self,
        routine: &RecordedRoutine<'a>,
        path: &'p Path,
    ) -> Option<FieldPlace<'p>> {
        let named = |way: Way| {
            let rest = path.value.strip_prefix(&way.to_string())?;
            Some((way, rest.strip_prefix('.')?))
        };
        let one = Way::ALL.into_iter().find_map(named);
        let ways = match one {
            Some(one) => vec![one],
            None => Way::ALL.map(|way| (way, path.value.as_str())).to_vec(),
        };
        ways.into_iter().find_map(|(way, path)| {
            let mut words = path.split('.');
            let name = words.next()?;
            let mut fields = routine.messages.of(way)?.fields();
            let (_, field) = fields.find(|(part, _)| part.name == name)?;
            let mut inside = Vec::new();
            let mut items = field.items();
            for word in words {
                let Members::Fields(members) = self.layouts.types.members(&items?.ty).ok()? else {
                    return None;
                };
                let is_named =
                    |name: Option<&crate::ast::Name>| name.is_some_and(|name| name.value == word);
                let index = members
                    .iter()
                    .position(|member| is_named(member.field.name.as_ref()))?;
                inside.push(index);
                items = members.into_iter().nth(index).map(|member| member.items);
            }
            Some(FieldPlace {
                way,
                field: name,
                inside,
            })
        })
    }

    fn vectors_without_a_call(&self) -> Vec<InFile<'a>> {
        let mut found = Vec::new();
        for (name, document) in &self.layouts.definitions.vectors {
            let mut errors = Vec::new();
            for vector in &document.content {
                let run = vector.recording.as_ref().map(Spanned::get_ref);
                let Some((run, calls)) = run.and_then(|run| self.traces.runs.get_key_value(run))
                else {
                    continue;
                };
                let is_there = calls.iter().any(|call| is_that_call(name, vector, call));
                if vector.origin == Origin::Recorded && !is_there {
                    let message = format!("`{}`: {run} has no such call", vector.name.get_ref());
                    errors.push(Diagnostic::error(vector.name.span().into(), message));
                }
            }
            found.push((&document.source, errors));
        }
        found
    }
}

fn literal(value: &Literal) -> Value {
    match value {
        Literal::Integer(number) => Value::Integer(number.value),
        Literal::Float(number) => Value::Float(number.value),
        Literal::Text(text) => Value::Text(text.value.clone()),
    }
}

/// Whether the samples have no port for a reply if and only if the definition says that there is none.
fn one_way_that_differs(routine: &RecordedRoutine<'_>) -> Option<Diagnostic> {
    let answer = routine.routine.answer.as_ref();
    let is_one_way = answer.is_some_and(|answer| matches!(answer.value, Answer::None(_)));
    let mut samples = routine.samples.values().flatten();
    if samples.all(|sample| sample.is_one_way == is_one_way) {
        return None;
    }
    let place = answer.map_or(routine.routine.name.span, |answer| answer.span);
    let message = if is_one_way {
        "some of the samples ask for a reply"
    } else {
        "some of the samples ask for no reply"
    };
    Some(Diagnostic::error(place, message))
}

/// Every difference, by the name of what differs.
fn compare(
    name: &Spanned<String>,
    written: &Counted,
    counted: &Counted,
    found: &mut Vec<Diagnostic>,
) {
    let routine = Span::from(name.span());
    let name = name.get_ref();
    let mut differ = |what: &str, counted: String, written: String| {
        let message = format!("{name}: {what} is {counted}, and this file has {written}");
        found.push(Diagnostic::error(routine, message));
    };
    if counted.samples != written.samples {
        let (counted, written) = (counted.samples, written.samples);
        differ("`samples`", counted.to_string(), written.to_string());
    }
    for (what, counted, written) in [
        ("`sizes`", &counted.sizes, &written.sizes),
        ("`reply_sizes`", &counted.reply_sizes, &written.reply_sizes),
    ] {
        // A file does not tell none from an empty list.
        let sizes = |sizes: &'_ Option<Vec<u64>>| sizes.clone().unwrap_or_default();
        let (counted, written) = (sizes(counted), sizes(written));
        if counted != written {
            differ(what, format!("{counted:?}"), format!("{written:?}"));
        }
    }
    if counted.refused != written.refused {
        let shown = |counted: &Counted| format!("{:?}", counted.refused);
        differ("`refused`", shown(counted), shown(written));
    }
    for way in Way::ALL {
        let (counted, written) = (counted.seen(way), written.seen(way));
        let more = written.keys().filter(|field| !counted.contains_key(*field));
        for field in counted.keys().chain(more) {
            let (counted, written) = (counted.get(field), written.get(field));
            let is_right = match (counted, written) {
                (Some(counted), Some(written)) => is_same(counted, written),
                _ => false,
            };
            if !is_right {
                let shown = |seen: Option<&Seen>| seen.map_or_else(|| "nothing".to_owned(), say);
                let what = format!("{way} `{field}`");
                differ(&what, shown(counted), shown(written));
            }
        }
    }
}

/// The values of a field in one line.
fn say(seen: &Seen) -> String {
    /// A text is in quotes, so that `"1"` is not taken for `1`.
    fn shown(value: &Value) -> String {
        match value {
            Value::Text(text) => format!("{text:?}"),
            Value::List(values) => {
                let values: Vec<_> = values.iter().map(shown).collect();
                format!("[{}]", values.join(", "))
            }
            Value::Integer(_) | Value::Float(_) => value.to_string(),
        }
    }

    let mut parts: Vec<_> = seen
        .values
        .iter()
        .map(|(value, count)| format!("{} ({count})", shown(value)))
        .collect();
    parts.extend(
        seen.distinct
            .map(|distinct| format!("{distinct} different values")),
    );
    if seen.not_saved > 0 {
        parts.push(format!("{} not saved", seen.not_saved));
    }
    parts.join(", ")
}

/// Whether a recorded call is the one of a vector, or the message of the server. Of memory that the vector cuts, only the first
/// bytes have to be the same.
fn is_that_call(name: &str, vector: &Vector, call: &RecordedCall) -> bool {
    if let Some(Bytes(message)) = &vector.message {
        return call.routine.is_none() && neutral(&call.request, true).as_ref() == Some(message);
    }
    let same_memory = |way: Way, saved: &std::collections::BTreeMap<usize, Vec<u8>>| {
        let given: Vec<_> = vector
            .memory(way)
            .iter()
            .filter(|Bytes(data)| !data.is_empty())
            .collect();
        let is_same = |(Bytes(given), saved): (&Bytes, &Vec<u8>)| match vector.cut {
            Some(true) => saved.starts_with(given),
            _ => given == saved,
        };
        given.len() == saved.len() && given.into_iter().zip(saved.values()).all(is_same)
    };
    let same_bytes = |way: Way, data: &[u8]| {
        let given = vector.bytes(way);
        given.is_some_and(|Bytes(given)| neutral(data, false).as_ref() == Some(given))
    };
    let status_is_right = vector.status.is_none_or(|wanted| {
        let status = call.reply.as_deref().and_then(status);
        status.is_some_and(|status| i128::from(status) == wanted.0)
    });
    let reply_is_right = vector.reply.is_none()
        || call.reply.as_ref().is_some_and(|reply| {
            same_bytes(Way::Reply, reply) && same_memory(Way::Reply, &call.reply_memory)
        });
    call.routine.as_deref() == Some(name)
        && status_is_right
        && same_bytes(Way::Request, &call.request)
        && same_memory(Way::Request, &call.request_memory)
        && reply_is_right
}

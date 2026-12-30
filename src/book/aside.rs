//! What was seen in the recordings. The first recording of `recordings.toml` is the main one: a count that names none is for it.

use indexmap::IndexMap;

use super::PageError;
use super::html::{count, escape, tag, with};
use super::show::{Entries, Names, show};
use crate::definitions::{Seen, Way};
use crate::layout::{Part, PartField};
use crate::value::Value;

impl<'a> Entries<'a> {
    /// The name of the main recording.
    pub(super) fn main_recording(&self) -> &'a str {
        let mut recordings = self.layouts.definitions.recordings.content.keys();
        recordings.next().map_or("", String::as_str)
    }

    /// How many samples a routine has.
    pub(super) fn samples(&self, routine: &str) -> String {
        let definitions = self.layouts.definitions;
        let samples: Vec<_> = definitions.samples(routine).collect();
        let main = self.main_recording();
        let is_main = |(recording, _): &&(&str, u64)| *recording == main;
        let Some((_, first)) = samples.iter().find(is_main) else {
            if samples.is_empty() {
                let is_counted = definitions.counted(routine).next().is_some();
                let text = if is_counted {
                    "no samples"
                } else {
                    "not counted yet"
                };
                return text.to_owned();
            }
            let samples = samples.iter().map(|(recording, number)| {
                format!("{} in {}", count(*number, "sample"), tag("i", recording))
            });
            return samples.collect::<Vec<_>>().join(", ");
        };
        let first = count(*first, "sample");
        let others = samples.iter().filter(|sample| !is_main(sample));
        let details: Vec<_> = others
            .clone()
            .map(|(recording, number)| format!("{number} in {recording}"))
            .collect();
        if details.is_empty() {
            return first;
        }
        let more: u64 = others.map(|(_, number)| number).sum();
        let title = [("title", &*details.join(", "))];
        let more = with("span", &title, format!("{more} more in other recordings"));
        format!("{first}, {more}")
    }

    /// The values that were recorded: those of the main recording, and what the others add to them.
    fn seen(&self, routine: &str, way: Way, part: &Part<'a>, field: PartField<'a>) -> Vec<String> {
        let definitions = self.layouts.definitions;
        let counted = definitions.counted(routine);
        let seen: Vec<_> = counted
            .filter_map(|(_, counts)| Some((counts, counts.seen(way).get(part.name.as_str())?)))
            .collect();
        let Some((counts, first)) = seen.first() else {
            return Vec::new();
        };
        let refused = match way {
            Way::Request => 0,
            Way::Reply => counts.all_refused(),
        };
        let total = counts.samples.saturating_sub(refused);
        if let Some(distinct) = first.distinct {
            return vec![format!("{distinct} different values in {total}")];
        }
        let in_hex = self.layouts.is_hex(field);
        let pair =
            |value: &Value, number: u64| format!("{} in {number}", escape(&show(value, in_hex)));
        let Seen {
            values, not_saved, ..
        } = first;
        let mut lines = Vec::new();
        lines.push(if let ([(value, _)], 0) = (&values[..], *not_saved) {
            let all = if total > 1 { "all " } else { "" };
            format!("{} in {all}{total}", escape(&show(value, in_hex)))
        } else {
            let mut parts: Vec<_> = values
                .iter()
                .map(|(value, number)| pair(value, *number))
                .collect();
            if *not_saved > 0 {
                parts.push(format!("not saved in {not_saved}"));
            }
            parts.join(", ")
        });

        // Values are the same if they are written in the same way.
        let known: Vec<_> = values.iter().map(|(value, _)| value.to_string()).collect();
        let mut more: IndexMap<String, (&Value, u64)> = IndexMap::new();
        for (value, number) in seen.iter().flat_map(|(_, seen)| &seen.values) {
            let key = value.to_string();
            if !known.contains(&key) {
                more.entry(key).or_insert((value, 0)).1 += number;
            }
        }
        let mut more: Vec<_> = more.into_values().collect();
        more.sort_by_key(|(_, number)| std::cmp::Reverse(*number));
        let mut added: Vec<_> = more
            .into_iter()
            .map(|(value, number)| pair(value, number))
            .collect();
        if seen.iter().any(|(_, seen)| seen.distinct.is_some()) {
            added.push("many different values".to_owned());
        }
        if !added.is_empty() {
            lines.push(format!("In other recordings: {}", added.join(", ")));
        }
        lines
    }

    /// What a reader does not need to read the field: the values seen, and a note. It is closed, and quiet.
    pub(super) fn aside(
        &self,
        routine: &str,
        way: Way,
        (part, field): (&Part<'a>, PartField<'a>),
        names: &Names,
    ) -> Result<String, PageError> {
        let mut lines = self.seen(routine, way, part, field);
        let title = if lines.is_empty() { "Notes" } else { "Seen" };
        let note = field
            .written()
            .and_then(|field| field.front.attributes.note());
        if let Some(note) = note {
            lines.push(self.text(&note.value, names)?);
        }
        Ok(quiet(title, &lines))
    }
}

/// A closed part with these lines, or nothing if there are none.
pub(super) fn quiet(title: &str, lines: &[String]) -> String {
    if lines.is_empty() {
        return String::new();
    }
    let lines: String = lines.iter().map(|line| tag("small", line)).collect();
    with(
        "details",
        &[("class", "seen")],
        tag("summary", title) + &lines,
    )
}

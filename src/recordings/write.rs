//! Writes what was counted as the files in `counts/`.

use indexmap::IndexMap;

use super::count::{Counted, MOST_VALUES};
use super::samples::{Recorded, RecordedRoutine};
use crate::definitions::{Seen, Way};
use crate::layout::{Layouts, Message};
use crate::value::Value;

impl Recorded<'_> {
    /// The file of each recording in `counts/`: the name of the recording, and the text.
    pub fn counts(&self) -> impl Iterator<Item = (&str, String)> {
        self.traces.recordings.keys().map(|recording| {
            let mut text = format!(
                "# What was seen in the recording `{recording}`. Written by `skylight-idl count`: do not edit.\n\
                 # `values` has each value and the number of samples with it. A field with more than {MOST_VALUES} has only their number, \
                 `distinct`.\n"
            );
            let mut names: Vec<_> = self.routines.keys().collect();
            names.sort_unstable();
            for name in names {
                let routine = &self.routines[name];
                let samples = routine.samples.get(recording.as_str());
                let samples = samples.map_or(&[][..], Vec::as_slice);
                let counted = Counted::new(self.layouts, routine, samples);
                text += "\n";
                write_routine(self.layouts, name, routine, &counted, &mut text);
            }
            (recording.as_str(), text)
        })
    }
}

/// One routine. Each field has a line of its own, so that a change of one shows as one line.
fn write_routine(
    layouts: &Layouts<'_>,
    name: &str,
    routine: &RecordedRoutine<'_>,
    counted: &Counted,
    text: &mut String,
) {
    let Counted {
        samples,
        sizes,
        reply_sizes,
        refused,
        ..
    } = counted;
    *text += &format!("[{name}]\nsamples = {samples}\n");
    for (key, sizes) in [("sizes", sizes), ("reply_sizes", reply_sizes)] {
        if let Some(sizes) = sizes {
            *text += &format!("{key} = {sizes:?}\n");
        }
    }
    if !refused.is_empty() {
        let refused = refused.iter();
        let refused = refused.map(|(status, count)| format!("{status} = {count}"));
        *text += &format!("refused = {{ {} }}\n", joined(refused));
    }
    for way in Way::ALL {
        let seen: &IndexMap<_, _> = counted.seen(way);
        if seen.is_empty() {
            continue;
        }
        *text += &format!("\n[{name}.{way}]\n");
        let fields = routine.messages.of(way).into_iter();
        for (part, field) in fields.flat_map(Message::fields) {
            if let Some(seen) = seen.get(&part.name) {
                *text += &format!(
                    "{} = {{ {} }}\n",
                    part.name,
                    shown(seen, layouts.is_hex(field))
                );
            }
        }
    }
}

/// The values of a field, or their number.
fn shown(seen: &Seen, in_hex: bool) -> String {
    let mut parts = Vec::new();
    match seen.distinct {
        Some(distinct) => parts.push(format!("distinct = {distinct}")),
        None => {
            // The number of samples is in decimal in any case.
            let pairs = seen.values.iter();
            let pairs = pairs.map(|(value, count)| format!("[{}, {count}]", toml(value, in_hex)));
            parts.push(format!("values = [{}]", joined(pairs)));
        }
    }
    if seen.not_saved > 0 {
        parts.push(format!("not_saved = {}", seen.not_saved));
    }
    parts.join(", ")
}

fn joined(parts: impl Iterator<Item = String>) -> String {
    parts.collect::<Vec<_>>().join(", ")
}

fn toml(value: &Value, in_hex: bool) -> String {
    match value {
        Value::Integer(number) if in_hex && *number != 0 => {
            let sign = if *number < 0 { "-" } else { "" };
            format!("{sign}{:#x}", number.unsigned_abs())
        }
        // A basic string has the escapes of JSON.
        Value::Text(text) => serde_json::Value::from(text.as_str()).to_string(),
        Value::List(values) => {
            let values = values.iter().map(|value| toml(value, in_hex));
            format!("[{}]", joined(values))
        }
        Value::Integer(_) | Value::Float(_) => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_written_as_toml() {
        let list = Value::List(vec![Value::Integer(0), Value::Integer(-255)]);
        for (value, in_hex, wanted) in [
            (Value::Integer(255), false, "255"),
            (Value::Integer(255), true, "0xff"),
            (list, true, "[0, -0xff]"),
            (Value::Float(1.0), true, "1.0"),
            (Value::Float(f64::INFINITY), false, "inf"),
            (
                Value::Text("a \"b\"\né".to_owned()),
                false,
                r#""a \"b\"\né""#,
            ),
        ] {
            assert_eq!(toml(&value, in_hex), wanted);
        }
    }
}

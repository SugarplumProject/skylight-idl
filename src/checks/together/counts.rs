//! What was seen in a recording (C9). A tool writes these files, so an error here is an edit by hand, or a definition that
//! changed since.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use toml::Spanned;

use super::Checker;
use crate::ast::{FieldType, List, ValueNumber};
use crate::definitions::{Counts, RoutineCounts, Seen, Status, Way};
use crate::diagnostic::Diagnostic;
use crate::layout::{ItemType, Message, PartField, Role};
use crate::source::Span;
use crate::value::Value;
use crate::words::{PlainType, TypeKind};

impl<'a> Checker<'a> {
    pub(super) fn of_counts(&self, recording: &str, counts: &Counts) -> Vec<Diagnostic> {
        let mut found = Vec::new();
        if !self
            .definitions()
            .recordings
            .content
            .contains_key(recording)
        {
            let message = format!("`recordings.toml` has no recording `{recording}`");
            return vec![Diagnostic::error(Span::default(), message)];
        }
        for (name, counts) in counts {
            self.routine_counts(name, counts, &mut found);
        }
        found
    }

    fn routine_counts(
        &self,
        name: &Spanned<String>,
        counts: &RoutineCounts,
        found: &mut Vec<Diagnostic>,
    ) {
        let place = Span::from(name.span());
        let name = name.get_ref();
        let Some(document) = self.definitions().routines.get(name) else {
            found.push(Diagnostic::error(place, format!("no routine `{name}`")));
            return;
        };
        let routine = &document.content.routine;
        let codes: Vec<_> = routine
            .errors()
            .into_iter()
            .flat_map(List::values)
            .map(|error| Status(error.code.value))
            .collect();
        for status in counts.refused.keys() {
            if !codes.contains(status.get_ref()) {
                let message = format!(
                    "{name}: the status {} was seen, and no error of the routine has it",
                    status.get_ref()
                );
                found.push(Diagnostic::error(status.span().into(), message));
            }
        }
        let (refused, samples) = (counts.all_refused(), counts.samples);
        if refused > samples {
            let message = format!("{name}: {refused} of {samples} samples were refused");
            found.push(Diagnostic::error(place, message));
        }
        for way in Way::ALL {
            // The error of a layout is in the file of the routine.
            let Ok(message) = self.layouts.message(routine, way) else {
                continue;
            };
            // A request that was refused has a reply without fields.
            let answered = match way {
                Way::Request => counts.samples,
                Way::Reply => counts.samples.saturating_sub(counts.all_refused()),
            };
            self.seen_fields(name, way, message.as_ref(), counts, answered, found);
            for size in counts.sizes(way) {
                let is_possible = message
                    .as_ref()
                    .is_some_and(|message| (message.least..=message.most).contains(size));
                if !is_possible {
                    let range = message.as_ref().map_or_else(
                        || ", and there is none".to_owned(),
                        |message| format!(", outside of {} to {}", message.least, message.most),
                    );
                    let message = format!("{name}: a {way} of {size} bytes was recorded{range}");
                    found.push(Diagnostic::error(place, message));
                }
            }
        }
    }

    fn seen_fields(
        &self,
        routine: &str,
        way: Way,
        message: Option<&Message<'a>>,
        counts: &RoutineCounts,
        answered: u64,
        found: &mut Vec<Diagnostic>,
    ) {
        let fields: BTreeMap<_, _> = message
            .into_iter()
            .flat_map(Message::fields)
            .map(|(part, field)| (part.name.as_str(), (part.role, field)))
            .collect();
        for (name, seen) in counts.seen(way) {
            let place = Span::from(name.span());
            let mut bad = |message: String| {
                let message = format!("{routine}, {way} `{}`: {message}", name.get_ref());
                found.push(Diagnostic::error(place, message));
            };
            match fields.get(name.get_ref().as_str()) {
                None => bad("no such field".to_owned()),
                Some((role, field)) => self.seen(*role, *field, seen, answered, &mut bad),
            }
        }
    }

    /// Whether the values of a field are worth writing down, and may be. A text could name a person or a file, so it is written
    /// only where a definition says so.
    fn is_counted(&self, role: Role, field: PartField<'_>) -> bool {
        let (Some(field), Some(items)) = (field.written(), field.items()) else {
            // A string's offset word is counted, and its length is not.
            return matches!(field, PartField::TextOffset(_));
        };
        if role == Role::Port || matches!(field.ty, Some(FieldType::SizeOf(_))) {
            return false;
        }
        let definition = self.layouts.types.definition(items.ty);
        let of_type = definition.and_then(|definition| definition.front.attributes.tally());
        let is_plain = !matches!(items.ty, ItemType::Plain(PlainType::Str | PlainType::Bytes))
            && !definition.is_some_and(|definition| {
                matches!(definition.kind, TypeKind::Blob | TypeKind::Struct)
            });
        let of_field = field.front.attributes.tally();
        of_field.or(of_type).unwrap_or(is_plain)
    }

    fn seen(
        &self,
        role: Role,
        field: PartField<'_>,
        seen: &Seen,
        answered: u64,
        bad: &mut impl FnMut(String),
    ) {
        if !self.is_counted(role, field) {
            bad("its values are not to be written down (`tally`)".to_owned());
        }
        if seen.distinct.is_some() {
            return;
        }
        let counts = seen.values.iter().map(|(_, count)| *count);
        let total = counts.fold(seen.not_saved, u64::saturating_add);
        if total != answered {
            bad(format!(
                "the values add up to {total}, and there are {answered} samples"
            ));
        }
        let Some(items) = field.items() else {
            return;
        };
        for (value, _) in &seen.values {
            for one in self.not_listed(items.ty, value) {
                bad(format!(
                    "{one} was seen, and {} does not list it",
                    items.ty.word()
                ));
            }
        }
    }

    /// The values that an `enum` does not have. Several in a row are looked at one after another.
    pub(super) fn not_listed<'v>(&self, ty: ItemType<'_>, value: &'v Value) -> Vec<&'v Value> {
        let definition = self.layouts.types.definition(ty);
        let Some(definition) = definition.filter(|each| each.kind == TypeKind::Enum) else {
            return Vec::new();
        };
        let is_listed = |value: &Value| {
            definition.values().any(|each| match (&each.number, value) {
                (ValueNumber::Integer(number), Value::Integer(value)) => number.value == *value,
                (ValueNumber::Integer(number), Value::Float(value)) => {
                    let number = i32::try_from(number.value).map(f64::from);
                    number.is_ok_and(|number| number.partial_cmp(value) == Some(Ordering::Equal))
                }
                (ValueNumber::Text(text), Value::Text(value)) => text.value == *value,
                _ => false,
            })
        };
        match value {
            Value::List(values) => values.iter().filter(|value| !is_listed(value)).collect(),
            value => [value]
                .into_iter()
                .filter(|value| !is_listed(value))
                .collect(),
        }
    }
}

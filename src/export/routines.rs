//! The routines in the export.

use serde_json::{Value as Json, json};

use super::formats::vector_data;
use super::seen::seen_data;
use super::{Exporter, at, said, some, tables, value_data};
use crate::ast::{Answer, ErrorStatus, List, Routine};
use crate::decode::{ReadMessage, read_vector};
use crate::definitions::{FiledRoutine, Status, Vector, Way};
use crate::diagnostic::Diagnostic;
use crate::json::{Table, field_data, number, put, routine_data};
use crate::layout::{Misfit, Part, PartField, Role};
use crate::old_words::OldWord;
use crate::words::{AttributeWord, Evidence, NumberType, Word};

impl<'a> Exporter<'a> {
    pub(super) fn of_routine(
        &self,
        name: &str,
        filed: &'a FiledRoutine,
    ) -> Result<Table, Diagnostic> {
        let definitions = self.layouts.definitions;
        let FiledRoutine { subject, routine } = filed;
        let data = routine_data(routine);
        let mut table = some(&data, &["id"]);
        let ports: Vec<_> = routine.ports.iter().map(|port| port.value.word()).collect();
        put(&mut table, "ports", ports);
        put(&mut table, "subject", subject.as_str());
        table.extend(some(&data, &["summary", "summary_evidence"]));
        let is_one_way =
            matches!(&routine.answer, Some(answer) if matches!(answer.value, Answer::None(_)));
        put(&mut table, "one_way", is_one_way);
        table.extend(some(&data, &["one_way_evidence"]));
        if definitions.counted(name).next().is_some() {
            put(
                &mut table,
                "samples",
                by_recording(definitions.samples(name)),
            );
        }
        for way in Way::ALL {
            put(&mut table, &way.to_string(), self.message(routine, way)?);
        }
        put(&mut table, "errors", self.errors(routine, &data));
        table.extend(said(&data));
        let vectors = definitions.vectors_of(name);
        let vectors = vectors.map(|vector| {
            let data = self.vector(routine, vector);
            data.map_err(|Misfit(message)| {
                let message = format!(
                    "can't read its vector `{}`: {message}",
                    vector.name.get_ref()
                );
                Diagnostic::error(routine.name.span, message)
            })
        });
        put(
            &mut table,
            "vectors",
            vectors.collect::<Result<Vec<_>, _>>()?,
        );
        Ok(table)
    }

    /// The layout of a message, or `null` for a reply that is not sent.
    fn message(&self, routine: &'a Routine, way: Way) -> Result<Json, Diagnostic> {
        let Some(message) = self.layouts.message(routine, way)? else {
            return Ok(Json::Null);
        };
        let name = &routine.name.value;
        let mut fields = Vec::new();
        for (part, field) in message.fields() {
            let entry = self.message_field(part, field, way, |index| &message.parts[index].name);
            let mut entry = entry.map_err(at(routine.name.span))?;
            if let Some(seen) = seen_data(self.layouts.definitions, name, way, &part.name) {
                put(&mut entry, "seen", seen);
            }
            fields.push(entry);
        }
        let mut table = Table::new();
        let size = if message.least == message.most {
            message.least.into()
        } else {
            json!([message.least, message.most])
        };
        put(&mut table, "size", size);
        put(&mut table, "fields", fields);
        let sizes = self.layouts.definitions.recorded_sizes(name, way);
        if !sizes.is_empty() {
            put(&mut table, "recorded_sizes", sizes);
        }
        Ok(table.into())
    }

    /// `name_of` gives the name of a part by its index.
    fn message_field<'m>(
        &self,
        part: &Part<'_>,
        field: PartField<'_>,
        way: Way,
        name_of: impl Fn(usize) -> &'m String,
    ) -> Result<Table, Misfit> {
        /// What the numbers in front of an inline string say. No definition has them, so their texts are here.
        fn field_table(field: PartField<'_>, way: Way) -> Table {
            let mut table = Table::new();
            let (string, is_length) = match field {
                PartField::Written(field) => return field_data(field),
                PartField::TextOffset(string) => (string, false),
                PartField::TextLength(string) => (string, true),
            };
            put(&mut table, "type", NumberType::U32.word());
            if is_length {
                let name = string.name.as_ref().map_or("", |name| &name.value);
                put(&mut table, "length_of", name);
                if let Some(max) = string.front.attributes.max() {
                    put(&mut table, "max", number(max));
                    let meaning =
                        format!("Length of `{name}` with its NUL, at most {}.", max.value);
                    put(&mut table, "meaning", meaning);
                }
            } else {
                let ignored = match way {
                    Way::Request => "The server does not read it.",
                    Way::Reply => "It is not initialized.",
                };
                let ignored = format!("The string's offset word. {ignored}");
                put(&mut table, "ignored", ignored);
            }
            put(&mut table, "evidence", Evidence::Binary.old_word());
            table
        }

        let data = field_table(field, way);
        let ty = field.items().map(|items| items.ty);
        let mut table = Table::new();
        put(&mut table, "name", part.name.as_str());
        put(&mut table, "at", part.at);
        table.extend(some(&data, &["type"]));
        if !part.after.is_empty() {
            let after = part.after.iter().map(|varying| {
                json!({
                    "count": name_of(varying.count),
                    "each": varying.each,
                    "padded": varying.is_padded,
                })
            });
            put(&mut table, "after", after.collect::<Vec<_>>());
        }
        match (part.role, ty) {
            (Role::Memory | Role::Port, _) => table.extend(some(&data, &["in", "right"])),
            (Role::Text, _) => put(&mut table, "wire", "text"),
            (Role::Bytes, _) => put(&mut table, "wire", "bytes"),
            (_, Some(ty)) => put(&mut table, "wire", self.layouts.types.on_wire(ty)?),
            (_, None) => {}
        }
        let keys = ["list", "times", "size_of", "length_of", "count_of", "max"];
        table.extend(some(&data, &keys));
        table.extend(self.texts(&data, ty));
        Ok(table)
    }

    /// The errors in their order. `refused` has how many requests got the status, by recording. If several errors have the same
    /// code, it is with the one that was recorded.
    fn errors(&self, routine: &Routine, data: &Table) -> Vec<Json> {
        let errors = || routine.errors().into_iter().flat_map(List::values);
        let is_the_one = |error: &ErrorStatus| {
            let has_code = |other: &&ErrorStatus| other.code.value == error.code.value;
            error.front.attributes.has(AttributeWord::InRecordings)
                || errors().filter(has_code).count() == 1
        };
        let entries = errors().zip(tables(data, "error")).map(|(error, data)| {
            let mut entry = some(data, &["code", "when", "evidence"]);
            if is_the_one(error) {
                let name = &routine.name.value;
                let refused = self
                    .layouts
                    .definitions
                    .refused(name, Status(error.code.value));
                let refused = by_recording(refused);
                if !refused.is_empty() {
                    put(&mut entry, "refused", refused);
                }
            }
            Json::Object(entry)
        });
        entries.collect()
    }

    fn vector(&self, routine: &'a Routine, vector: &'a Vector) -> Result<Json, Misfit> {
        let call = read_vector(&self.layouts, routine, vector)?;
        let mut table = vector_data(vector);
        for (way, memory_key) in [
            (Way::Request, "request_memory"),
            (Way::Reply, "reply_memory"),
        ] {
            let Some(bytes) = vector.bytes(way) else {
                continue;
            };
            put(&mut table, &way.to_string(), bytes.to_string());
            let memory: Vec<_> = vector.memory(way).iter().map(ToString::to_string).collect();
            if !memory.is_empty() {
                put(&mut table, memory_key, memory);
            }
        }
        for (way, key) in [
            (Way::Request, "request_values"),
            (Way::Reply, "reply_values"),
        ] {
            let parts = call.message(way).into_iter().flat_map(ReadMessage::parts);
            let values = parts.filter_map(|(part, piece)| {
                let value = piece.value.as_ref().filter(|_| part.field.is_some())?;
                Some((part.name.clone(), value_data(value)))
            });
            put(&mut table, key, values.collect::<Table>());
        }
        Ok(table.into())
    }
}

fn by_recording<'r>(numbers: impl Iterator<Item = (&'r str, u64)>) -> Table {
    numbers
        .map(|(recording, number)| (recording.to_owned(), number.into()))
        .collect()
}

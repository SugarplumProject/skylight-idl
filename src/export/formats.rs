//! The formats in the export.

use serde_json::{Number, Value as Json, json};

use super::{Exporter, at, said, some, tables, value_data};
use crate::ast::Format;
use crate::decode::{examples, read_format};
use crate::definitions::{Bytes, Vector};
use crate::diagnostic::Diagnostic;
use crate::json::{Table, field_data, format_data, number, put};
use crate::layout::{BlockField, BlockPart, Items, Misfit, Place};
use crate::old_words::OldWord;

/// What a field has from that of an event if it has only its key.
const OF_EVENT: [&str; 8] = [
    "name",
    "type",
    "times",
    "list",
    "big_endian",
    "plain",
    "hex",
    "none",
];

/// Where a vector comes from, and its evidence and all else that it can have.
pub(super) fn vector_data(vector: &Vector) -> Table {
    let mut table = Table::new();
    put(&mut table, "name", vector.name.get_ref().as_str());
    put(&mut table, "title", vector.title.get_ref().as_str());
    put(&mut table, "from", vector.origin.to_string());
    if let Some(recording) = &vector.recording {
        put(&mut table, "recording", recording.get_ref().as_str());
    }
    if let Some(evidence) = vector.evidence {
        put(&mut table, "evidence", evidence.old_word());
    }
    if let Some(status) = vector.status {
        put(&mut table, "status", Number::from_i128(status.0));
    }
    if let Some(cut) = vector.cut {
        put(&mut table, "cut", cut);
    }
    if let Some(no_reply) = vector.no_reply {
        put(&mut table, "no_reply", no_reply);
    }
    table
}

impl<'a> Exporter<'a> {
    pub(super) fn of_format(&self, name: &str, format: &'a Format) -> Result<Table, Diagnostic> {
        let data = format_data(format);
        let mut table = some(
            &data,
            &[
                "kind",
                "sent_by",
                "summary",
                "summary_evidence",
                "from",
                "size",
                "size_chosen",
                "mapped",
                "access",
                "evidence",
            ],
        );
        let panels = format.layouts().zip(tables(&data, "panel"));
        let panels = panels.map(|(layout, data)| {
            let block = self.layouts.block(layout, None)?;
            let fields = block.iter().filter_map(|part| Some((part, part.field?)));
            let fields: Result<Vec<_>, _> = fields
                .map(|(part, field)| self.placed(part, field).map(Json::Object))
                .map(|field| field.map_err(at(layout.title.span)))
                .collect();
            let mut panel = some(data, &["title", "summary", "events"]);
            put(&mut panel, "fields", fields?);
            Ok(Json::Object(panel))
        });
        put(
            &mut table,
            "panels",
            panels.collect::<Result<Vec<_>, Diagnostic>>()?,
        );
        let examples = self.examples(name).map_err(at(format.name.span))?;
        put(&mut table, "examples", examples);
        table.extend(said(&data));
        Ok(table)
    }

    fn examples(&self, format: &str) -> Result<Vec<Json>, Misfit> {
        let examples = examples(&self.layouts, format)?.into_iter();
        examples
            .map(|(vector, data)| {
                let mut table = some(
                    &vector_data(vector),
                    &["name", "title", "from", "recording"],
                );
                put(&mut table, "bytes", Bytes(data.to_vec()).to_string());
                let pieces = read_format(&self.layouts, format, data)?;
                let values = pieces
                    .iter()
                    .map(|piece| json!([piece.name, piece.value.as_ref().map(value_data)]));
                put(&mut table, "values", values.collect::<Vec<_>>());
                Ok(Json::Object(table))
            })
            .collect()
    }

    /// A field of a format, at its offset, with its key in an event, or with its bits. `wire` is one of its numbers.
    fn placed(&self, part: &BlockPart<'a>, field: BlockField<'a>) -> Result<Table, Misfit> {
        /// The data of a field with what it has from that of an event.
        fn whole_data(field: BlockField<'_>) -> Table {
            let mut data = field_data(field.written);
            if let Some(event) = field.event {
                for (key, value) in some(&field_data(event), &OF_EVENT) {
                    data.entry(key).or_insert(value);
                }
            }
            data
        }

        let data = whole_data(field);
        let mut table = Table::new();
        put(&mut table, "name", part.name.as_str());
        match part.place {
            Place::Offset(at) => put(&mut table, "at", at),
            Place::Key(_) => put(&mut table, "key", field.written.key.as_ref().map(number)),
            Place::Bits { .. } => table.extend(some(&data, &["bits"])),
        }
        let keys = [
            "type",
            "list",
            "times",
            "size_of",
            "repeats",
            "big_endian",
            "plain",
            "none",
            "events",
            "seen",
        ];
        table.extend(some(&data, &keys));
        let items = field.ty().map(Items::of).transpose()?.flatten();
        let ty = items.map(|items| items.ty);
        if let Some(ty) = ty.as_ref().filter(|ty| !self.layouts.types.is_bytes(ty)) {
            put(
                &mut table,
                "wire",
                self.layouts.types.on_wire(ty)?.to_string(),
            );
        }
        table.extend(self.texts(&data, ty.as_ref()));
        if field.written.values.is_some() {
            let values = tables(&data, "value");
            let values = values.map(|value| some(value, &["value", "meaning", "evidence"]));
            put(&mut table, "values", values.collect::<Vec<_>>());
        }
        Ok(table)
    }
}

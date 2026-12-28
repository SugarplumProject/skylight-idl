//! The types in the export.

use serde_json::{Value as Json, json};

use super::{Exporter, at, said, some, tables};
use crate::ast::Type;
use crate::diagnostic::Diagnostic;
use crate::json::{Table, put, type_data};
use crate::layout::{ItemType, Members};
use crate::words::TypeKind;

impl Exporter<'_> {
    pub(super) fn of_type(&self, name: &str, definition: &Type) -> Result<Table, Diagnostic> {
        let data = type_data(definition);
        let mut table = some(&data, &["kind", "summary", "evidence", "apple"]);
        if definition.front.attributes.hex() == Some(true) {
            put(&mut table, "hex", true);
        }
        if definition.kind == TypeKind::Struct {
            let types = &self.layouts.types;
            let ty = ItemType::Named(name);
            let size = types.item_size(ty).map_err(at(definition.name.span))?;
            put(&mut table, "size", size);
            let Members::Fields(fields) = types.members(ty).map_err(at(definition.name.span))?
            else {
                return Ok(table);
            };
            let fields = fields.iter().zip(tables(&data, "field"));
            let fields = fields.map(|(field, data)| {
                let mut entry = some(data, &["name", "type", "times"]);
                put(&mut entry, "at", field.at);
                entry.extend(self.texts(data, Some(field.items.ty)));
                Json::Object(entry)
            });
            put(&mut table, "fields", fields.collect::<Vec<_>>());
        } else {
            table.extend(some(&data, &["wire"]));
            let key = match definition.kind {
                TypeKind::Flags => "bit",
                _ => "value",
            };
            let values = tables(&data, "value").map(|value| {
                // `null` is a value without a name.
                let mut entry = Table::new();
                put(&mut entry, key, json!(value.get(key)));
                put(&mut entry, "name", json!(value.get("name")));
                entry.extend(some(value, &["apple", "meaning", "unknown", "evidence"]));
                Json::Object(entry)
            });
            put(&mut table, "values", values.collect::<Vec<_>>());
        }
        let others = ["other_values", "other_values_evidence", "life"];
        table.extend(some(&data, &others));
        table.extend(said(&data));
        Ok(table)
    }
}

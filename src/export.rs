//! Everything that a program needs to build, read and test the messages, as JSON: the layouts, the values, the examples, what was
//! seen, every text with its evidence, and the table of the server's messages.
//!
//! The keys and the words are those that the TOML files had, because the programs that read the export know them. This module is
//! temporary and goes with SugarplumProject/sugarplum#225, together with the `export` command and [`json`](crate::json).

mod formats;
mod routines;
mod seen;
mod types;

use serde_json::{Number, Value as Json, json};

use crate::definitions::{Definitions, Row, Table as MessageTable};
use crate::diagnostic::Diagnostic;
use crate::json::Table;
use crate::layout::{ItemType, Layouts, Misfit};
use crate::source::{Source, Span};
use crate::value::Value;

/// The version of the export. It goes up when a program that reads it has to change.
const EXPORT_FORMAT: u32 = 8;

/// Why there is no export.
#[derive(Clone, Debug, thiserror::Error)]
#[error("{}: {error}", file.name())]
pub struct Problem<'a> {
    /// The file of the definition that it is about.
    pub file: &'a Source,
    /// What is wrong.
    pub error: Box<Diagnostic>,
}

/// The export.
///
/// # Errors
///
/// If something has no layout, or if an example can't be read. [`check_all`](crate::checks::check_all) finds this and more.
pub fn export<'a>(definitions: &'a Definitions, table: &MessageTable) -> Result<Json, Problem<'a>> {
    let exporter = Exporter {
        layouts: Layouts::new(definitions),
    };
    let types = definitions.types.iter().map(|(name, document)| {
        let data = exporter.of_type(name, &document.content);
        named(name, &document.source, data)
    });
    let formats = definitions.formats.iter().map(|(name, document)| {
        let data = exporter.of_format(name, &document.content);
        named(name, &document.source, data)
    });
    let routines = definitions.routines.iter().map(|(name, document)| {
        let data = exporter.of_routine(name, &document.content);
        named(name, &document.source, data)
    });
    Ok(json!({
        "format": EXPORT_FORMAT,
        "build": table.build,
        "types": types.collect::<Result<Table, _>>()?,
        "formats": formats.collect::<Result<Table, _>>()?,
        "routines": routines.collect::<Result<Table, _>>()?,
        "table": table.rows.iter().map(row).collect::<Vec<_>>(),
    }))
}

/// A definition under its name, or its error with its file.
fn named<'a>(
    name: &str,
    source: &'a Source,
    data: Result<Table, Diagnostic>,
) -> Result<(String, Json), Problem<'a>> {
    data.map(|data| (name.to_owned(), data.into()))
        .map_err(|error| Problem {
            file: source,
            error: Box::new(error),
        })
}

/// What was not read out of the server's program is `null`: how large a request can be, or its size and whether it is complex.
fn row((name, row): (&String, &Row)) -> Json {
    let size = match row.least {
        None => Json::Null,
        Some(least) if row.is_fixed => least.into(),
        Some(least) => json!([least, row.most]),
    };
    json!({
        "subsystem": row.subsystem,
        "id": row.id,
        "routine": name,
        "size": size,
        "complex": row.is_complex,
    })
}

struct Exporter<'a> {
    layouts: Layouts<'a>,
}

impl Exporter<'_> {
    /// The texts of a field with their evidence. `field` is its data.
    fn texts(&self, field: &Table, ty: Option<&ItemType<'_>>) -> Table {
        let mut texts = some(
            field,
            &["meaning", "unknown", "ignored", "note", "evidence"],
        );
        let of_type = ty.and_then(|ty| self.layouts.types.definition(ty));
        let of_type = of_type.and_then(|definition| definition.front.attributes.hex());
        if field.get("hex").and_then(Json::as_bool).or(of_type) == Some(true) {
            texts.insert("hex".to_owned(), true.into());
        }
        texts
    }
}

/// These keys of a table, those that it has.
fn some(table: &Table, keys: &[&str]) -> Table {
    let found = keys.iter().filter_map(|key| table.get_key_value(*key));
    found
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

/// All tables in the list with this key.
fn tables<'t>(table: &'t Table, key: &str) -> impl Iterator<Item = &'t Table> {
    let list = table.get(key).and_then(Json::as_array);
    list.into_iter().flatten().filter_map(Json::as_object)
}

/// What a routine, a type and a format can all have.
fn said(definition: &Table) -> Table {
    let facts = tables(definition, "fact").map(|fact| some(fact, &["text", "evidence"]));
    let rules = tables(definition, "rule")
        .map(|rule| some(rule, &["id", "who", "level", "text", "why", "evidence"]));
    let unknowns = tables(definition, "unknown").filter_map(|unknown| unknown.get("text"));
    [
        ("facts", facts.collect::<Vec<_>>().into()),
        ("rules", rules.collect::<Vec<_>>().into()),
        ("unknowns", unknowns.cloned().collect::<Vec<_>>().into()),
    ]
    .map(|(key, list): (&str, Json)| (key.to_owned(), list))
    .into_iter()
    .collect()
}

/// JSON has no infinity, so that is a text. All other floats have the form that Python gives them.
fn value_data(value: &Value) -> Json {
    match value {
        Value::Integer(number) => {
            Number::from_i128(*number).map_or_else(|| number.to_string().into(), Json::Number)
        }
        Value::Float(_) => {
            let text = value.to_string();
            text.parse().map_or(Json::String(text), Json::Number)
        }
        Value::Text(text) => text.as_str().into(),
        Value::List(values) => values.iter().map(value_data).collect(),
    }
}

/// An error that has no place of its own in the file of a definition.
fn at(place: Span) -> impl Fn(Misfit) -> Diagnostic {
    move |Misfit(message)| Diagnostic::error(place, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_float_stays_as_it_is_written() {
        for (value, text) in [
            (1.0, "1.0"),
            (0.000_01, "1e-05"),
            (f64::MAX, "1.7976931348623157e+308"),
            (f64::NEG_INFINITY, "\"-inf\""),
            (f64::NAN, "\"nan\""),
        ] {
            assert_eq!(value_data(&Value::Float(value)).to_string(), text);
        }
    }
}

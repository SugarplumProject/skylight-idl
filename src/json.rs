//! What a file says in the form that its TOML file had, for the tools that still read that (section 13 of the specification).
//!
//! This module is temporary and goes with SugarplumProject/sugarplum#225, together with the `json` command, `tests/json.rs` and
//! the dependency on `serde_json`. Only that command uses it, and nothing else knows a key of this form.

use serde_json::{Map, Number, Value as Json, json};

use crate::ast::{
    Answer, Attribute, CommonBlock, Condition, Element, Fact, Field, FieldType, FieldValue, Format,
    FormatBlock, Front, Integer, Item, Layout, Level, Lifetime, Literal, Name, Page, PortKind,
    PortPath, Property, Routine, RoutineBlock, Rule, Senders, Shape, Type, TypeMember, TypeName,
    Value, ValueNumber, Wire,
};
use crate::words::{
    Access, Evidence, FormatKind, LifetimeKey, NameSource, NumberType, TypeKind, Who, Word,
};

type Table = Map<String, Json>;

/// The data of a definition. A key is in it only if its form is in the file (D1).
#[must_use]
pub fn data(item: &Item) -> Json {
    Json::Object(match item {
        Item::Routine(routine) => routine_data(routine),
        Item::Type(definition) => type_data(definition),
        Item::Format(format) => format_data(format),
    })
}

fn put(table: &mut Table, key: &str, value: impl Into<Json>) {
    table.insert(key.to_owned(), value.into());
}

/// Adds to the list with this key.
fn push(table: &mut Table, key: &str, value: Table) {
    let list = table.entry(key).or_insert_with(|| json!([]));
    if let Json::Array(list) = list {
        list.push(Json::Object(value));
    }
}

fn number(number: &Integer) -> Json {
    // No integer of the language is too large for this (L14).
    Number::from_i128(number.value).into()
}

fn put_name(table: &mut Table, name: Option<&Name>) {
    if let Some(name) = name {
        put(table, "name", name.value.as_str());
    }
}

const fn evidence_word(evidence: Evidence) -> &'static str {
    match evidence {
        Evidence::Recorded => "mac",
        Evidence::Binary => "binary",
        Evidence::Tested => "run",
        Evidence::Inferred => "inferred",
        Evidence::Header => "public",
    }
}

fn put_evidence(table: &mut Table, key: &str, evidence: Option<Evidence>) {
    if let Some(evidence) = evidence {
        put(table, key, evidence_word(evidence));
    }
}

fn put_text(table: &mut Table, key: &str, front: &Front) {
    if let Some(text) = &front.text {
        put(table, key, text.value.as_str());
    }
}

/// The text, as what it is (A5).
fn put_meaning(table: &mut Table, front: &Front) {
    let key = if front.is_unknown() {
        "unknown"
    } else if front.is_ignored() {
        "ignored"
    } else {
        put_text(table, "meaning", front);
        return;
    };
    let text = front.text.as_ref().map_or("", |text| &text.value);
    put(table, key, text);
}

/// The attributes other than those of [`put_meaning`] and those of a type's name.
fn put_attributes(table: &mut Table, front: &Front) {
    for attribute in &front.attributes.others {
        let (key, value) = match &attribute.value {
            Attribute::Unknown
            | Attribute::Ignored
            | Attribute::Source(_)
            | Attribute::FoundIn(_) => continue,
            Attribute::InRecordings => ("recorded", true.into()),
            Attribute::Hex(value) => ("hex", (*value).into()),
            Attribute::Tally(value) => ("counted", (*value).into()),
            Attribute::Max(value) => ("max", number(value)),
            Attribute::Offset(value) => ("at", number(value)),
            Attribute::Bits(bits) => ("bits", json!([number(&bits.first), number(&bits.last)])),
            Attribute::OurSize => ("size_chosen", true.into()),
            Attribute::Folded => ("closed", true.into()),
            Attribute::Apple(text) => ("apple", text.value.as_str().into()),
            Attribute::Events(text) => ("events", text.value.as_str().into()),
            Attribute::Seen(text) => ("seen", text.value.as_str().into()),
            Attribute::Note(text) => ("note", text.value.as_str().into()),
        };
        put(table, key, value);
    }
}

/// A table with the text under `key`, the attributes and the evidence.
fn front_data(front: &Front, key: &str) -> Table {
    let mut table = Table::new();
    put_text(&mut table, key, front);
    put_attributes(&mut table, front);
    put_evidence(&mut table, "evidence", front.evidence());
    table
}

fn routine_data(routine: &Routine) -> Table {
    let mut table = Table::new();
    put(&mut table, "id", number(&routine.id));
    let ports: Vec<_> = routine.ports.iter().map(|port| port.value.word()).collect();
    let port: Json = match ports[..] {
        [port] => port.into(),
        _ => ports.into(),
    };
    put(&mut table, "port", port);
    put_text(&mut table, "summary", &routine.front);
    put_evidence(&mut table, "summary_evidence", routine.front.evidence());
    match routine.answer.map(|answer| answer.value) {
        Some(Answer::Status) => put(&mut table, "status_only", true),
        Some(Answer::None(evidence)) => {
            put(&mut table, "one_way", true);
            put_evidence(&mut table, "one_way_evidence", evidence);
        }
        None => {}
    }
    for block in routine.blocks.iter().flat_map(|blocks| blocks.values()) {
        match block {
            RoutineBlock::Request(_, fields) => {
                fields
                    .values()
                    .for_each(|field| push(&mut table, "request", field_data(field)));
            }
            RoutineBlock::Reply(_, fields) => {
                fields
                    .values()
                    .for_each(|field| push(&mut table, "reply", field_data(field)));
            }
            RoutineBlock::Errors(_, errors) => {
                for error in errors.values() {
                    let mut data = front_data(&error.front, "when");
                    put(&mut data, "code", number(&error.code));
                    push(&mut table, "error", data);
                }
            }
            RoutineBlock::Common(_, block) => put_common(&mut table, block),
        }
    }
    table
}

fn type_data(definition: &Type) -> Table {
    let mut table = Table::new();
    let kind = match definition.kind {
        TypeKind::Id => "id",
        TypeKind::Enum => "enum",
        TypeKind::Flags => "flags",
        TypeKind::Quantity => "number",
        TypeKind::Struct => "struct",
        TypeKind::Blob => "bytes",
    };
    put(&mut table, "kind", kind);
    match &definition.wire {
        None => {}
        Some(Wire::One(item)) => put(&mut table, "wire", item.word()),
        Some(Wire::Times(item, times)) => {
            put(
                &mut table,
                "wire",
                format!("{}[{}]", item.word(), times.value),
            );
        }
        Some(Wire::List(item)) => put(&mut table, "wire", format!("{}[]", item.word())),
    }
    let front = &definition.front;
    table.extend(front_data(front, "summary"));
    // A type has a table for Apple's name, and its keys have this order (D3).
    let attributes = &front.attributes;
    if let (Some(name), Some(source), Some(place)) = (
        attributes.apple(),
        attributes.source(),
        attributes.found_in(),
    ) {
        let source = match source {
            NameSource::Header => "public",
            NameSource::Binary => "binary",
            NameSource::Community => "community",
        };
        let apple = json!({"name": name.value, "source": source, "where": place.value});
        put(&mut table, "apple", apple);
    }
    for member in definition
        .members
        .iter()
        .flat_map(|members| members.values())
    {
        match member {
            TypeMember::Field(field) => push(&mut table, "field", field_data(field)),
            TypeMember::Value(value) => push(&mut table, "value", value_data(value)),
            TypeMember::Others(_, front) => {
                put_text(&mut table, "other_values", front);
                put_evidence(&mut table, "other_values_evidence", front.evidence());
            }
            TypeMember::Lifetime(_, lifetime) => {
                put(&mut table, "life", Json::Object(lifetime_data(lifetime)));
            }
            TypeMember::Common(_, block) => put_common(&mut table, block),
        }
    }
    table
}

/// The keys have this order (D3).
fn lifetime_data(lifetime: &Lifetime) -> Table {
    let mut table = Table::new();
    for (word, key) in [
        (LifetimeKey::MadeBy, "made_by"),
        (LifetimeKey::EndsWith, "ends_with"),
        (LifetimeKey::AfterEnd, "after"),
    ] {
        let text = lifetime.properties.iter().find(|(found, _)| *found == word);
        if let Some((_, text)) = text {
            put(&mut table, key, text.value.as_str());
        }
    }
    put_evidence(&mut table, "evidence", lifetime.front.evidence());
    table
}

fn value_data(value: &Value) -> Table {
    let mut table = Table::new();
    put_name(&mut table, value.name.as_ref());
    match &value.number {
        ValueNumber::Integer(value) => put(&mut table, "value", number(value)),
        ValueNumber::Text(text) => put(&mut table, "value", text.value.as_str()),
        ValueNumber::Bit(bit) => put(&mut table, "bit", number(bit)),
    }
    put_meaning(&mut table, &value.front);
    put_attributes(&mut table, &value.front);
    put_evidence(&mut table, "evidence", value.front.evidence());
    table
}

fn format_data(format: &Format) -> Table {
    let mut table = Table::new();
    let kind = match format.kind {
        FormatKind::Message => "message",
        FormatKind::Record => "record",
        FormatKind::Encoding => "data",
        FormatKind::Shmem => "memory",
    };
    put(&mut table, "kind", kind);
    let senders = match format.senders {
        Senders::Server => "server",
        Senders::Client => "client",
        Senders::Both => "both",
    };
    put(&mut table, "sent_by", senders);
    put_text(&mut table, "summary", &format.front);
    put_evidence(&mut table, "summary_evidence", format.front.evidence());
    for block in format.blocks.iter().flat_map(|blocks| blocks.values()) {
        match block {
            FormatBlock::Page(_, page) => put_page(&mut table, page),
            FormatBlock::Layout(_, layout) => push(&mut table, "panel", layout_data(layout)),
            FormatBlock::Examples(_, names) => {
                let names: Vec<_> = names.values().map(|name| name.value.as_str()).collect();
                put(&mut table, "examples", names);
            }
            FormatBlock::Common(_, block) => put_common(&mut table, block),
        }
    }
    table
}

/// The keys of the shared memory are those of the format itself.
fn put_page(table: &mut Table, page: &Page) {
    let PortPath { routine, field } = &page.port;
    put(table, "from", format!("{}.{}", routine.value, field.value));
    if let Some(size) = &page.size {
        put(table, "size", number(size));
    }
    if let Some(mapped) = &page.mapped {
        put(table, "mapped", number(mapped));
    }
    match page.access {
        Some(Access::Read) => put(table, "access", "read"),
        Some(Access::ReadWrite) => put(table, "access", "read and write"),
        None => {}
    }
    put_attributes(table, &page.front);
    put_evidence(table, "evidence", page.front.evidence());
}

fn layout_data(layout: &Layout) -> Table {
    let mut table = front_data(&layout.front, "summary");
    put(&mut table, "title", layout.title.value.as_str());
    for field in layout.fields.values() {
        push(&mut table, "field", field_data(field));
    }
    table
}

fn field_data(field: &Field) -> Table {
    let mut table = Table::new();
    put_name(&mut table, field.name.as_ref());
    if let Some(ty) = &field.ty {
        put_type(&mut table, ty);
    }
    if let Some(key) = &field.key {
        put(&mut table, "key", number(key));
    }
    put_meaning(&mut table, &field.front);
    put_attributes(&mut table, &field.front);
    put_evidence(&mut table, "evidence", field.front.evidence());
    for FieldValue {
        front,
        number: value,
    } in field.values.iter().flat_map(|values| values.values())
    {
        let mut data = front_data(front, "meaning");
        put(&mut data, "value", number(value));
        push(&mut table, "value", data);
    }
    table
}

fn put_type(table: &mut Table, ty: &FieldType) {
    match ty {
        FieldType::Inline(shape) => put_shape(table, shape),
        FieldType::Memory(shape) => {
            put_shape(table, shape);
            put(table, "in", "memory");
        }
        FieldType::Port { kind, right } => {
            let kind = match kind {
                PortKind::Port => "port",
                PortKind::MemoryEntry => "memory entry",
                PortKind::Semaphore => "semaphore",
            };
            put(table, "type", kind);
            put(table, "in", "port");
            put(table, "right", right.word());
        }
        // These are always the same number (T2).
        FieldType::SizeOf(field) => {
            put(table, "type", NumberType::U32.word());
            put(table, "size_of", field.value.as_str());
        }
        FieldType::CountOf(field) => {
            put(table, "type", NumberType::U32.word());
            put(table, "count_of", field.value.as_str());
        }
        FieldType::Layout(title) => put(table, "repeats", title.value.as_str()),
    }
}

fn put_shape(table: &mut Table, shape: &Shape) {
    let (Shape::One(element) | Shape::Times(element, _) | Shape::List(element)) = shape;
    let Element { name, big_endian } = element;
    let name = match name {
        TypeName::Number(word) => word.word(),
        TypeName::Plain(word) => word.word(),
        TypeName::Named(name) => &name.value,
    };
    put(table, "type", name);
    if *big_endian {
        put(table, "big_endian", true);
    }
    match shape {
        Shape::One(_) => {}
        Shape::Times(_, times) => put(table, "times", number(times)),
        Shape::List(_) => put(table, "list", true),
    }
}

fn put_common(table: &mut Table, block: &CommonBlock) {
    match block {
        CommonBlock::Facts(facts) => {
            facts
                .values()
                .for_each(|fact| push(table, "fact", fact_data(fact)));
        }
        CommonBlock::Rules(rules) => {
            rules
                .values()
                .for_each(|rule| push(table, "rule", rule_data(rule)));
        }
        CommonBlock::Unknowns(texts) => {
            for text in texts.values() {
                let mut data = Table::new();
                put(&mut data, "text", text.value.as_str());
                push(table, "unknown", data);
            }
        }
    }
}

fn fact_data(fact: &Fact) -> Table {
    let mut table = Table::new();
    put(&mut table, "text", fact.text.value.as_str());
    put_evidence(&mut table, "evidence", fact.front.evidence());
    for condition in fact.holds.iter().flat_map(|conditions| conditions.values()) {
        push(&mut table, "holds", condition_data(condition));
    }
    table
}

fn condition_data(condition: &Condition) -> Table {
    let properties = |all: &[Property]| {
        let values = all.iter().map(|each| {
            let value = match &each.value {
                Literal::Integer(value) => number(value),
                // The spelling is that of JSON, so the number keeps its point (D2).
                Literal::Float(value) => value
                    .spelling
                    .parse::<Number>()
                    .map_or(Json::Null, Json::Number),
                Literal::Text(text) => text.value.as_str().into(),
            };
            (each.path.value.clone(), value)
        });
        Json::Object(values.collect())
    };
    let mut table = Table::new();
    put(&mut table, "when", properties(&condition.when));
    put(&mut table, "then", properties(&condition.then));
    put(&mut table, "count", number(&condition.count));
    if let Some(recording) = &condition.recording {
        put(&mut table, "in", recording.value.as_str());
    }
    table
}

fn rule_data(rule: &Rule) -> Table {
    let mut table = Table::new();
    put(&mut table, "id", rule.id.value.replace('_', "-"));
    let who = match rule.who {
        Who::Server => "server",
        Who::Client => "client",
    };
    put(&mut table, "who", who);
    let level = match rule.level {
        Level::Must => "MUST",
        Level::MustNot => "MUST NOT",
        Level::Should => "SHOULD",
        Level::ShouldNot => "SHOULD NOT",
        Level::May => "MAY",
    };
    put(&mut table, "level", level);
    put(&mut table, "text", rule.text.value.as_str());
    put_text(&mut table, "why", &rule.front);
    put_evidence(&mut table, "evidence", rule.front.evidence());
    table
}

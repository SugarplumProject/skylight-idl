//! The entry of a type.

use super::PageError;
use super::html::{block, classed, count, escape, fold, tag};
use super::marks::{mark, mark_in_text};
use super::panels::not_known;
use super::parts::Kind;
use super::show::{Entries, evidence_of, field_name, mark_or_nothing, show, text_of};
use crate::ast::{Field, List, Type, TypeName, ValueNumber, Wire};
use crate::layout::{ItemType, Members, padded};
use crate::value::Value;
use crate::words::{Evidence, LifetimeKey, NameSource, TypeKind};

/// What a kind of type is called in the book.
const fn kind_word(kind: TypeKind) -> &'static str {
    match kind {
        TypeKind::Id => "id",
        TypeKind::Enum => "enum",
        TypeKind::Flags => "flags",
        TypeKind::Quantity => "number",
        TypeKind::Unit => "unit",
        TypeKind::Struct => "struct",
        TypeKind::Blob => "bytes",
    }
}

/// Whether the type has a size of its own. A unit gets one from its number, and a struct with a parameter from its argument.
pub(super) fn has_size(definition: &Type) -> bool {
    definition.kind != TypeKind::Unit
        && !(definition.kind == TypeKind::Struct && definition.parameter.is_some())
}

/// The number or the bit of a value of a type.
pub(super) fn number(definition: &Type, value: &ValueNumber) -> String {
    let in_hex = definition.front.attributes.hex() == Some(true);
    match value {
        ValueNumber::Integer(number) => show(&Value::Integer(number.value), in_hex),
        ValueNumber::Text(text) => escape(&text.value),
        ValueNumber::Bit(bit) => bit.value.to_string(),
    }
}

impl<'a> Entries<'a> {
    pub(super) fn ty(&self, definition: &'a Type) -> Result<String, PageError> {
        let name = &definition.name.value;
        let summary = text_of(&definition.front);
        let summary = self.fact(summary, evidence_of(&definition.front)?, &[])?;
        let mut parts = vec![
            classed("div", "chips", self.type_chips(definition)?),
            tag("p", summary),
            self.type_fields(definition)?,
            self.type_values(definition)?,
            self.lifetime(definition)?,
        ];
        parts.extend(self.said(name, definition, &[])?);
        let routines = self.layouts.definitions.routines.values();
        let routines = routines.map(|document| &document.content.routine);
        let users = routines.filter(|routine| {
            let fields = [routine.request(), routine.reply()].into_iter().flatten();
            let mut types = fields.flat_map(List::values).filter_map(Field::type_name);
            types.any(|ty| self.has(ty, name))
        });
        let users = users.map(|routine| self.text(&format!("[{}]", routine.name.value), &[]));
        parts.push(fold("Used by", &users.collect::<Result<Vec<_>, _>>()?));
        block(&parts)
    }

    fn type_chips(&self, definition: &'a Type) -> Result<String, PageError> {
        let mut chips = classed("span", "pill plain", kind_word(definition.kind));
        if definition.kind == TypeKind::Blob {
            let wire = match &definition.wire {
                None => String::new(),
                Some(Wire::One(item)) => item.word().to_owned(),
                Some(Wire::Times(item, times)) => format!("{}[{}]", item.word(), times.value),
                Some(Wire::List(item)) => format!("{}[]", item.word()),
            };
            chips += &tag("code", wire);
        } else if has_size(definition) {
            let ty = ItemType::Named(&definition.name.value);
            chips += &tag("code", self.layouts.types.on_wire(&ty)?);
        }
        let attributes = &definition.front.attributes;
        if let (Some(name), Some(source), Some(place)) = (
            attributes.apple(),
            attributes.source(),
            attributes.found_in(),
        ) {
            let (called, place) = (tag("code", escape(&name.value)), escape(&place.value));
            let known = |evidence| format!("Apple's name: {called} {} {place}", mark(evidence));
            let says = match source {
                NameSource::Header => known(Evidence::Header),
                NameSource::Binary => known(Evidence::Binary),
                NameSource::Community => {
                    format!("Called {called} in a header from the community, {place}")
                }
            };
            chips += &classed("span", "samples", says);
        }
        Ok(chips)
    }

    fn lifetime(&self, definition: &Type) -> Result<String, PageError> {
        let Some(lifetime) = definition.lifetime() else {
            return Ok(String::new());
        };
        let mut lines = Vec::new();
        for (key, title) in [
            (LifetimeKey::MadeBy, "Made by"),
            (LifetimeKey::EndsWith, "Ends with"),
            (LifetimeKey::AfterEnd, "After that"),
        ] {
            let mut properties = lifetime.properties.iter();
            if let Some((_, text)) = properties.find(|(own, _)| *own == key) {
                lines.push((title, self.text(&text.value, &[])?));
            }
        }
        // The mark is for all of them.
        if let Some((_, last)) = lines.last_mut() {
            *last += &format!("&nbsp;{}", mark_in_text(evidence_of(&lifetime.front)?));
        }
        let lines = lines
            .iter()
            .map(|(title, text)| tag("dt", title) + &tag("dd", text));
        Ok(classed("dl", "life", lines.collect::<String>()))
    }

    /// Whether a type is this one, has it as an argument, or is a struct with it.
    fn has(&self, ty: &TypeName, name: &str) -> bool {
        let types = &self.layouts.definitions.types;
        ty.levels().filter_map(TypeName::name).any(|each| {
            let inside = types.get(&each.value).into_iter();
            let mut inside = inside
                .flat_map(|document| document.content.fields())
                .filter_map(Field::type_name);
            each.value == name || inside.any(|ty| self.has(ty, name))
        })
    }

    /// The offsets of the fields of a struct that has a size, and that size.
    pub(super) fn offsets(&self, definition: &'a Type) -> Result<(Vec<u64>, u64), PageError> {
        let types = &self.layouts.types;
        let ty = ItemType::Named(&definition.name.value);
        let Members::Fields(fields) = types.members(&ty)? else {
            return Ok((Vec::new(), 0));
        };
        let end = match fields.last() {
            Some(last) => last.at + padded(types.size(&last.items)?),
            None => 0,
        };
        Ok((fields.iter().map(|field| field.at).collect(), end))
    }

    /// The fields of a struct, each at its offset in it.
    fn type_fields(&self, definition: &'a Type) -> Result<String, PageError> {
        if definition.kind != TypeKind::Struct {
            return Ok(String::new());
        }
        let (offsets, size) = match &definition.parameter {
            None => {
                let (offsets, size) = self.offsets(definition)?;
                (offsets, count(size, "byte"))
            }
            Some(parameter) => {
                let size = format!("each {} is the type in <…>", parameter.value);
                (Vec::new(), size)
            }
        };
        let names = definition.fields().filter_map(|field| field.name.as_ref());
        let names: Vec<_> = names.map(|name| name.value.clone()).collect();
        let mut offsets = offsets.iter().map(u64::to_string);
        let mut rows = String::new();
        for field in definition.fields() {
            let front = &field.front;
            let mut text = String::new();
            if !front.is_ignored() {
                text = self.text(text_of(front), &names)?;
            }
            let mut kind = Kind::Number;
            if front.is_unknown() {
                text = not_known(&text);
                kind = Kind::Unknown;
            }
            let ty = field.ty.as_ref().map(|ty| self.type_of(ty)).transpose()?;
            let name = field_name(field.name.as_ref().map(|name| name.value.as_str()));
            let row = [
                classed("span", "off", offsets.next().unwrap_or_default()),
                classed("span", "what", format!("{name} {}", ty.unwrap_or_default())),
                classed("span", "means", text),
                mark_or_nothing(front.evidence()),
            ];
            rows += &classed("li", kind.class(), row.concat());
        }
        let head = format!("Fields {}", classed("span", "size", escape(&size)));
        let head = classed("p", "head", head);
        Ok(classed(
            "section",
            "msg",
            head + &classed("ul", "wire", rows),
        ))
    }

    fn type_values(&self, definition: &Type) -> Result<String, PageError> {
        let mut rows = String::new();
        for value in definition.values() {
            let front = &value.front;
            let is_known = front.text.is_some() && !front.is_unknown() && !front.is_ignored();
            let mut name = match &value.name {
                Some(name) => tag("b", escape(&name.value)),
                None if is_known => classed("b", "nameless", "No name"),
                None => classed("b", "nameless", "Not known"),
            };
            if let Some(apple) = front.attributes.apple() {
                name += &format!(" {}", tag("samp", escape(&apple.value)));
            }
            let row = [
                classed("span", "off", number(definition, &value.number)),
                classed("span", "what", name),
                classed("span", "means", self.text(text_of(front), &[])?),
                mark(evidence_of(front)?),
            ];
            let kind = if is_known {
                Kind::Number
            } else {
                Kind::Unknown
            };
            rows += &classed("li", kind.class(), row.concat());
        }
        if let Some(others) = definition.others().filter(|others| others.text.is_some()) {
            let row = [
                classed("span", "off", ""),
                classed("span", "what", classed("b", "nameless", "Any other")),
                classed("span", "means", self.text(text_of(others), &[])?),
                mark(evidence_of(others)?),
            ];
            rows += &classed("li", Kind::Fixed.class(), row.concat());
        }
        if rows.is_empty() {
            return Ok(rows);
        }
        let head = classed("p", "head", values_title(definition));
        Ok(classed(
            "section",
            "msg",
            head + &classed("ul", "wire values", rows),
        ))
    }
}

/// What the values of a type are called.
pub(super) const fn values_title(definition: &Type) -> &'static str {
    match definition.kind {
        TypeKind::Flags => "Bits",
        _ => "Values",
    }
}

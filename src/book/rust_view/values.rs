//! Values as Rust would write them.

use super::{Entries, port_type};
use crate::ast::{FieldType, NoneValue, Shape, Type, ValueNumber};
use crate::book::PageError;
use crate::book::html::count;
use crate::book::show::show;
use crate::layout::{ItemType, Members, OnWire};
use crate::rust_names;
use crate::value::Value;
use crate::words::{NumberType, PlainType, TypeKind};

/// What can't be written as a value.
fn said(text: &str) -> String {
    format!("/* {} */", text.replace("*/", "* /"))
}

/// A number as a literal.
fn number(value: &Value, ty: NumberType, in_hex: bool) -> String {
    let largest = match ty {
        NumberType::F32 => f64::from(f32::MAX),
        _ => f64::MAX,
    };
    match value {
        Value::Float(float) if float.is_nan() => format!("{ty}::NAN"),
        Value::Float(float) if *float == f64::INFINITY => format!("{ty}::INFINITY"),
        Value::Float(float) if *float == f64::NEG_INFINITY => format!("{ty}::NEG_INFINITY"),
        Value::Float(float) if *float == largest => format!("{ty}::MAX"),
        Value::Float(float) if *float == -largest => format!("{ty}::MIN"),
        Value::Float(_) => value.to_string(),
        _ => show(value, in_hex),
    }
}

/// The name of a value of an enum.
fn name_of<'d>(definition: &'d Type, value: &Value) -> Option<&'d str> {
    let mut values = definition.values();
    let found = values.find(|each| match (&each.number, value) {
        (ValueNumber::Integer(number), Value::Integer(value)) => number.value == *value,
        (ValueNumber::Text(text), Value::Text(value)) => text.value == *value,
        _ => false,
    })?;
    Some(&found.name.as_ref()?.value)
}

impl<'a> Entries<'a> {
    /// The number that means that there is none, and what kind of number it is.
    pub(super) fn value_of_none(
        &self,
        ty: &'a FieldType,
        none: &NoneValue,
    ) -> Result<(Value, NumberType), PageError> {
        let number = match ty {
            FieldType::Inline(Shape::One(element)) => {
                match self.layouts.types.on_wire(&ItemType::of(&element.name))? {
                    OnWire::One(number) => Some(number),
                    _ => None,
                }
            }
            _ => None,
        };
        let number = number.ok_or_else(|| PageError::new("only one number has a `none`"))?;
        Ok((none.of(number), number))
    }

    /// The value of a field. `size` is how many bytes it has, for one that says nothing.
    pub(super) fn value(
        &self,
        (ty, none): (&'a FieldType, Option<&NoneValue>),
        value: Option<&Value>,
        in_hex: bool,
        size: usize,
    ) -> Result<String, PageError> {
        let shape = match ty {
            FieldType::Inline(shape) | FieldType::Memory(shape) => shape,
            // A port has another name in each process, so an example has none.
            FieldType::Port { kind, .. } => return Ok(format!("{}(0)", port_type(*kind))),
            FieldType::SizeOf(_) | FieldType::CountOf(_) | FieldType::Layout(_) => {
                return Ok(said("more"));
            }
        };
        let size = u64::try_from(size).unwrap_or(u64::MAX);
        let Some(value) = value else {
            return Ok(match shape {
                Shape::List(_) if size == 0 => "vec![]".to_owned(),
                _ => said(&count(size, "byte")),
            });
        };
        let item = ItemType::of(&shape.element().name);
        let all = |values: &[Value]| -> Result<String, PageError> {
            let values = values.iter().map(|value| self.item(&item, value, in_hex));
            Ok(values.collect::<Result<Vec<_>, _>>()?.join(", "))
        };
        Ok(match (shape, value) {
            (Shape::List(_), Value::List(values)) => format!("vec![{}]", all(values)?),
            (Shape::Times(_, times), Value::List(values)) if times.value != 1 => {
                format!("[{}]", all(values)?)
            }
            (Shape::Times(..), value) => format!("[{}]", self.item(&item, value, in_hex)?),
            (_, value) => {
                let shown = self.item(&item, value, in_hex)?;
                match none {
                    None => shown,
                    Some(none) if self.value_of_none(ty, none)?.0 == *value => "None".to_owned(),
                    Some(_) => format!("Some({shown})"),
                }
            }
        })
    }

    /// The value of one item.
    fn item(&self, ty: &ItemType<'a>, value: &Value, in_hex: bool) -> Result<String, PageError> {
        let types = &self.layouts.types;
        let name = match ty {
            ItemType::Number(kind) => return Ok(number(value, *kind, in_hex)),
            ItemType::Bool(_) => return Ok((*value != Value::Integer(0)).to_string()),
            ItemType::Plain(PlainType::Str) => {
                return Ok(match value {
                    Value::Text(text) => format!("{text:?}.into()"),
                    other => other.to_string(),
                });
            }
            ItemType::Plain(PlainType::Bytes) => return Ok(said(&value.to_string())),
            ItemType::Named(name) | ItemType::With(name, _) => name,
        };
        let Some(definition) = types.definition(ty) else {
            return Err(PageError::new(format!("no definition of {name}")));
        };
        if types.is_bytes(ty) {
            return Ok(said(&value.to_string()));
        }
        if definition.kind == TypeKind::Enum
            && let Some(known) = name_of(definition, value)
        {
            return Ok(format!("{name}::{known}"));
        }
        let members = types.members(ty)?;
        let inside = match (&members, value) {
            (Members::Fields(fields), Value::List(values)) => {
                let fields = fields.iter().zip(values).map(|(field, value)| {
                    let name = match &field.field.name {
                        Some(name) => rust_names::field(&name.value).to_owned(),
                        None => rust_names::nameless(field.at),
                    };
                    let in_hex = types.is_hex(&field.items.ty).unwrap_or(false);
                    let value = match (field.items.times, value) {
                        (1, value) => self.item(&field.items.ty, value, in_hex)?,
                        (_, Value::List(values)) => {
                            let values = values.iter();
                            let values =
                                values.map(|value| self.item(&field.items.ty, value, in_hex));
                            let values = values.collect::<Result<Vec<_>, _>>()?;
                            format!("[{}]", values.join(", "))
                        }
                        (_, value) => value.to_string(),
                    };
                    Ok(format!("{name}: {value}"))
                });
                let fields = fields.collect::<Result<Vec<_>, PageError>>()?;
                return Ok(format!("{name} {{ {} }}", fields.join(", ")));
            }
            (Members::Numbers(kind, _), Value::List(values)) => {
                let values = values.iter().map(|value| number(value, *kind, in_hex));
                format!("[{}]", values.collect::<Vec<_>>().join(", "))
            }
            // Such as a UUID.
            (_, Value::Text(text)) => format!("{text:?}"),
            (Members::Numbers(kind, _), value) => number(value, *kind, in_hex),
            (Members::Fields(_), value) => value.to_string(),
        };
        Ok(match definition.kind {
            TypeKind::Flags => format!("{name}::from_bits_retain({inside})"),
            _ => format!("{name}({inside})"),
        })
    }
}

//! What a field says about its number: that it is no more than a number, and which value means that there is none.

use crate::ast::{Field, FieldType, Integer, Name, NoneValue, Shape, TypeName};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::words::{AttributeWord, NumberType};

/// Whether a number has a type.
pub(super) enum Bare<'a> {
    /// It has none, as in `[u32; 6]`.
    Yes,
    /// It has one, or it is no number.
    No,
    /// It is the argument of this type. Only a struct has it as the number of its fields.
    ArgumentOf(&'a Name),
}

impl<'a> Bare<'a> {
    pub(super) fn of(field: &'a Field) -> Self {
        let mut found = Self::No;
        // The innermost one decides: `Rect<Points<f32>>` has points, and `Rect<Size<f32>>` numbers.
        for ty in field.type_name().into_iter().flat_map(TypeName::levels) {
            found = match (ty, found) {
                (TypeName::Number(_), Self::ArgumentOf(name)) => Self::ArgumentOf(name),
                (TypeName::Number(_), _) => Self::Yes,
                (TypeName::With(name, _), _) => Self::ArgumentOf(name),
                (TypeName::Bool(_) | TypeName::Plain(_) | TypeName::Named(_), _) => Self::No,
            };
        }
        found
    }
}

/// `plain` is there, and the number has a type.
pub(super) fn not_plain(field: &Field) -> Option<Diagnostic> {
    let word = AttributeWord::Plain;
    let plain = field.front.attributes.get(word)?;
    let message = format!("only a number without a type is `{word}`");
    Some(Diagnostic::error(plain.span, message))
}

/// `none` is there, and the field has something else than one number.
pub(super) fn not_one_number(field: &Field) -> Option<Diagnostic> {
    let word = AttributeWord::None;
    let none = field.front.attributes.get(word)?;
    let message = format!("only a field with one number has `{word}`");
    Some(Diagnostic::error(none.span, message))
}

/// The value of `none` is none that the number can have. A float can have every integer of the language.
pub(super) fn out_of_range(none: &NoneValue, number: NumberType) -> Option<Diagnostic> {
    let (least, most): (i128, i128) = match number {
        NumberType::U8 => (u8::MIN.into(), u8::MAX.into()),
        NumberType::U16 => (u16::MIN.into(), u16::MAX.into()),
        NumberType::U32 => (u32::MIN.into(), u32::MAX.into()),
        NumberType::I32 => (i32::MIN.into(), i32::MAX.into()),
        NumberType::U64 => (u64::MIN.into(), u64::MAX.into()),
        NumberType::I64 => (i64::MIN.into(), i64::MAX.into()),
        NumberType::F32 | NumberType::F64 => return None,
    };
    let NoneValue::Integer(Integer { value, span, .. }) = none else {
        return None;
    };
    let message = format!("a `{number}` is from {least} to {most}");
    (!(least..=most).contains(value)).then(|| Diagnostic::error(*span, message))
}

/// What the file alone says about the number of a field. The rest needs the definition of its type. `parameter` is that of the
/// struct that the field is in.
pub(super) fn check_number(field: &Field, parameter: Option<&Name>, found: &mut Vec<Diagnostic>) {
    if matches!(Bare::of(field), Bare::No) {
        found.extend(not_plain(field));
    }
    let Some(none) = field.front.attributes.none() else {
        return;
    };
    found.extend(match &field.ty {
        Some(FieldType::Inline(Shape::One(element))) => match &element.name {
            TypeName::Number(number) | TypeName::Bool(number) => out_of_range(none, *number),
            TypeName::Plain(_) => not_one_number(field),
            TypeName::Named(name) if is_parameter(name, parameter) => not_one_number(field),
            TypeName::Named(_) | TypeName::With(..) => None,
        },
        Some(FieldType::SizeOf(_) | FieldType::CountOf(_)) => out_of_range(none, NumberType::U32),
        // With a key, the type can be that of an event's field.
        None if field.key.is_some() => None,
        _ => not_one_number(field),
    });
}

/// Whether a name in a field is the parameter of its struct.
pub(super) fn is_parameter(name: &Name, parameter: Option<&Name>) -> bool {
    parameter.is_some_and(|parameter| parameter.value == name.value)
}

/// The parameter of a struct is the type of a field, or in it, and has no argument itself. `at` is where the struct has its name.
pub(super) fn check_parameter(parameter: &Name, fields: &[&Field], found: &mut Vec<Diagnostic>) {
    let mut is_used = false;
    let types = fields.iter().filter_map(|field| field.type_name());
    for ty in types.flat_map(TypeName::levels) {
        let Some(name) = ty.name().filter(|name| name.value == parameter.value) else {
            continue;
        };
        is_used = true;
        if let Some(argument) = ty.argument() {
            let message = format!("`{}` is the parameter, and has no argument", name.value);
            let place: Span = name.span.to(argument.span);
            found.push(Diagnostic::error(place, message));
        }
    }
    if !is_used {
        let message = format!("no field has the type `{}`", parameter.value);
        found.push(Diagnostic::error(parameter.span, message));
    }
}

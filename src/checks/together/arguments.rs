//! The types of fields with their arguments (C6), and what a field says about its number.

use super::Checker;
use crate::ast::{Argument, Field, FieldType, Name, Type, TypeName, Wire, WireItem};
use crate::checks::numbers::{
    Bare, is_parameter, no_type, not_one_number, not_plain, out_of_range,
};
use crate::diagnostic::Diagnostic;
use crate::layout::{Items, Members};
use crate::source::Span;
use crate::words::{NumberType, TypeKind};

/// The number that a type is, if it is a single one that its definition names.
const fn own_number(definition: &Type) -> Option<NumberType> {
    match definition.wire {
        Some(Wire::One(WireItem::Number(number))) => Some(number),
        _ => None,
    }
}

impl Checker<'_> {
    fn definition(&self, name: &Name) -> Option<&Type> {
        let document = self.definitions().types.get(&name.value)?;
        Some(&document.content)
    }

    /// What is wrong with the type of a field and with its arguments. `parameter` is that of the struct that the field is in.
    pub(super) fn type_errors(&self, field: &Field, parameter: Option<&Name>) -> Vec<Diagnostic> {
        let mut found = Vec::new();
        // The type that has this one as its argument.
        let mut outer = None;
        let types = field.type_name().into_iter().flat_map(TypeName::levels);
        for ty in types {
            if let Some((definition, argument)) = outer {
                let wrong = self.wrong_argument(definition, argument, parameter);
                if let Some(wrong) = wrong {
                    found.push(wrong);
                    break;
                }
            }
            let name = ty.name().filter(|name| !is_parameter(name, parameter));
            let in_blob = outer.is_some_and(|(definition, _)| definition.kind == TypeKind::Blob);
            if let Some(wrong) = name.and_then(|name| self.wrong_use(name, ty.argument(), in_blob))
            {
                found.push(wrong);
                break;
            }
            let definition = name.and_then(|name| self.definition(name));
            outer = definition.zip(ty.argument());
        }
        found
    }

    /// A type that has no definition, or an argument that it can't have, or none that it needs.
    fn wrong_use(
        &self,
        name: &Name,
        argument: Option<&Argument>,
        in_blob: bool,
    ) -> Option<Diagnostic> {
        let Some(definition) = self.definition(name) else {
            return self.type_exists(Some(name));
        };
        let (name, at) = (&name.value, name.span);
        let has_parameter = definition.parameter.is_some();
        let message = match (definition.kind, argument) {
            (TypeKind::Unit, None) if !in_blob => format!(
                "`{name}` is a `{}`, and needs a number: `{name}<{}>`",
                TypeKind::Unit,
                NumberType::F32
            ),
            (TypeKind::Struct, None) if has_parameter => {
                format!(
                    "`{name}` needs a type for its fields, such as `{name}<{}>`",
                    NumberType::F32
                )
            }
            (TypeKind::Blob, None) if has_parameter => {
                format!("`{name}` needs a `{}` in `<…>` behind it", TypeKind::Unit)
            }
            (TypeKind::Struct | TypeKind::Blob, Some(_)) if !has_parameter => {
                format!("`{name}` has no parameter, so nothing in `<…>` can stand behind it")
            }
            (TypeKind::Id | TypeKind::Enum | TypeKind::Flags | TypeKind::Quantity, Some(_))
                if own_number(definition).is_none() =>
            {
                format!("`{name}` is not one number, so it can't have another size")
            }
            _ => return None,
        };
        Some(Diagnostic::error(at, message))
    }

    /// An argument that this type can't have. That the argument itself is a type that is written as it should be is for
    /// [`wrong_use`](Self::wrong_use).
    fn wrong_argument(
        &self,
        definition: &Type,
        argument: &Argument,
        parameter: Option<&Name>,
    ) -> Option<Diagnostic> {
        let Argument { ty, span } = argument;
        let name = &definition.name.value;
        let inner = ty
            .name()
            .filter(|name| !is_parameter(name, parameter))
            .map(|name| self.definition(name));
        if matches!(inner, Some(None)) {
            // It has no definition.
            return None;
        }
        let kind = inner.flatten().map(|definition| definition.kind);
        let message = match definition.kind {
            TypeKind::Struct if kind == Some(TypeKind::Blob) => {
                format!("the size of `{ty}` varies, and the fields of `{name}` need a fixed one")
            }
            TypeKind::Struct => return None,
            TypeKind::Blob if kind == Some(TypeKind::Unit) && ty.argument().is_none() => {
                return None;
            }
            TypeKind::Blob => format!(
                "`{name}` needs a `{}` without a number, and not `{ty}`",
                TypeKind::Unit
            ),
            _ => match ty {
                TypeName::Number(number) if own_number(definition) == Some(*number) => {
                    format!("that is its own size: write `{name}`")
                }
                TypeName::Number(_) => return None,
                _ => format!("`{name}` needs a number, and not `{ty}`"),
            },
        };
        Some(Diagnostic::error(*span, message))
    }

    /// What a field says about its number, if its type is one that can be used so. `ty` is its type, or for a field with only a
    /// key that of the event's field.
    pub(super) fn number_errors(
        &self,
        field: &Field,
        ty: Option<&FieldType>,
        found: &mut Vec<Diagnostic>,
    ) {
        if let Bare::ArgumentOf(name, at) = Bare::of(field) {
            let kind = self.definition(name).map(|definition| definition.kind);
            found.extend(match kind {
                Some(TypeKind::Struct) => no_type(field, at),
                _ => not_plain(field),
            });
        }
        let Some(none) = field.front.attributes.none() else {
            return;
        };
        let items = ty.and_then(|ty| Items::of(ty).ok().flatten());
        let one = items.filter(|items| items.times == 1 && !items.is_list);
        let members = one.map(|items| self.layouts.types.members(&items.ty));
        found.extend(match members {
            Some(Ok(Members::Numbers(number, 1))) => out_of_range(none, number),
            _ => not_one_number(field),
        });
    }

    /// Errors of the layout, without those that are at a type for which there is an error already.
    pub(super) fn not_said_yet(error: Diagnostic, wrong: &[Span]) -> Option<Diagnostic> {
        (!wrong.contains(&error.primary.span)).then_some(error)
    }
}

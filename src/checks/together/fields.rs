//! The fields of a request and of a reply (C7).

use super::Checker;
use super::texts::says_always;
use crate::ast::{Field, FieldType, Name, Routine, Shape};
use crate::definitions::Way;
use crate::diagnostic::Diagnostic;
use crate::layout::{Items, written};
use crate::source::Span;
use crate::words::GenericType;

/// Whether a text says nothing but the name of its field.
fn only_repeats(text: &str, name: &str) -> bool {
    let text = text.strip_prefix("The ").unwrap_or(text);
    let text = text.trim_end_matches('.').to_lowercase();
    !text.is_empty() && text == name.replace('_', " ")
}

impl<'a> Checker<'a> {
    /// Gives the places of the types that are wrong.
    pub(super) fn message_fields(
        &self,
        routine: &'a Routine,
        way: Way,
        found: &mut Vec<Diagnostic>,
    ) -> Vec<Span> {
        let fields: Vec<_> = written(routine, way).collect();
        let mut wrong = Vec::new();
        for field in &fields {
            if !self.message_field(field, found) {
                wrong.extend(field.named_type().map(|name| name.span));
            }
            self.counted_once(field, &fields, found);
        }
        wrong
    }

    /// Whether the type of the field is right.
    fn message_field(&self, field: &Field, found: &mut Vec<Diagnostic>) -> bool {
        let front = &field.front;
        let wrong_type = self.type_errors(field, None);
        let is_right = wrong_type.is_empty();
        let has_text = front.text.is_some() || front.is_unknown() || front.is_ignored();
        if !has_text && field.named_type().is_none() {
            let message = "it can do without a `///` text only if its type has a definition";
            found.push(Diagnostic::error(field.place(), message));
        }
        found.extend(wrong_type);
        if is_right {
            self.number_errors(field, field.ty.as_ref(), found);
        }
        if let (Some(text), Some(name)) = (&front.text, &field.name)
            && !front.is_unknown()
            && !front.is_ignored()
            && only_repeats(&text.value, &name.value)
        {
            let message = "the text only repeats the name of the field: leave it out";
            found.push(Diagnostic::error(text.span, message));
        }
        if field.name.is_none() && !front.is_unknown() {
            let message = "only an `unknown` field can be without a name";
            found.push(Diagnostic::error(field.place(), message));
        }
        for text in field.texts().filter(|text| says_always(&text.value)) {
            let message = "the values that were seen are in `counts/`, not in a text";
            found.push(Diagnostic::error(text.span, message));
        }

        let items = field.ty.as_ref();
        let items = items.and_then(|ty| Items::of(ty).ok().flatten());
        let is_bytes = items.is_some_and(|items| self.layouts.types.is_bytes(&items.ty));
        let place = field.named_type().map_or(field.place(), |name| name.span);
        let shape = match &field.ty {
            Some(FieldType::Inline(shape) | FieldType::Memory(shape)) => shape,
            _ => return is_right,
        };
        if matches!(shape, Shape::List(_) | Shape::Times(..)) && is_bytes {
            let message = "a list has numbers or structs in it, and no bytes";
            found.push(Diagnostic::error(place, message));
        }
        if let Some(FieldType::Memory(Shape::One(_))) = &field.ty
            && !is_bytes
            && is_right
        {
            let message = "memory has `bytes`, a `blob` or a list `[…]` in it, and no single value";
            found.push(Diagnostic::error(place, message));
        }
        is_right
    }

    /// One field says how large each memory is, and a field that counts names something that it can count.
    fn counted_once(&self, field: &Field, all: &[&Field], found: &mut Vec<Diagnostic>) {
        /// The word and the name of a field that counts another one.
        const fn count(field: &Field) -> Option<(GenericType, &Name)> {
            match &field.ty {
                Some(FieldType::SizeOf(of)) => Some((GenericType::SizeOf, of)),
                Some(FieldType::CountOf(of)) => Some((GenericType::CountOf, of)),
                _ => None,
            }
        }

        if let Some((word, of)) = count(field) {
            let mut named = all
                .iter()
                .filter_map(|field| Some((field, field.name.as_ref()?)));
            let target = named.find(|(_, name)| name.value == of.value);
            let can_count = target.is_none_or(|(target, _)| self.can_count(word, target));
            if !can_count {
                let message = match word {
                    GenericType::CountOf => format!("`{}` is no list `[…]`", of.value),
                    _ => format!("`{}` is neither memory nor inline bytes", of.value),
                };
                found.push(Diagnostic::error(of.span, message));
            }
            let mut others = all.iter().filter_map(|other| count(other));
            if let Some((_, first)) = others.find(|(_, other)| other.value == of.value)
                && first.span != of.span
            {
                let message = format!("two fields have the size of `{}`", of.value);
                let error = Diagnostic::error(of.span, message);
                found.push(error.also(first.span, "the first one"));
            }
        }
        if matches!(field.ty, Some(FieldType::Memory(_))) {
            let name = field.name.as_ref().map(|name| &name.value);
            let mut counts = all.iter().filter_map(|other| count(other));
            if !counts.any(|(_, of)| Some(&of.value) == name) {
                let message = format!(
                    "one field has to have the size of this memory in bytes (`{}<…>`) or in items \
                     (`{}<…>`)",
                    GenericType::SizeOf,
                    GenericType::CountOf
                );
                found.push(Diagnostic::error(field.place(), message));
            }
        }
    }

    /// Whether a `SizeOf` or a `CountOf` can be about this field.
    fn can_count(&self, word: GenericType, target: &Field) -> bool {
        let Some(FieldType::Inline(shape) | FieldType::Memory(shape)) = &target.ty else {
            return false;
        };
        let is_list = matches!(shape, Shape::List(_));
        if word == GenericType::CountOf {
            return is_list;
        }
        let items = target
            .ty
            .as_ref()
            .and_then(|ty| Items::of(ty).ok().flatten());
        matches!(target.ty, Some(FieldType::Memory(_)))
            || items.is_some_and(|items| self.layouts.types.is_bytes(&items.ty))
    }
}

#[cfg(test)]
mod tests {
    use super::only_repeats;

    #[test]
    fn a_text_says_more_than_the_name() {
        assert!(only_repeats("The window id.", "window_id"));
        assert!(only_repeats("Window ID", "window_id"));
        assert!(!only_repeats("The window's id.", "window_id"));
        assert!(!only_repeats("The .", ""));
    }
}

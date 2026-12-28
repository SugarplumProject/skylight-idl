//! Types (C6).

use super::Checker;
use crate::ast::{Type, Wire, WireItem};
use crate::diagnostic::Diagnostic;
use crate::layout::{Items, Misfit};
use crate::words::TypeKind;

impl Checker<'_> {
    pub(super) fn of_type(&self, definition: &Type) -> Vec<Diagnostic> {
        let mut found = Vec::new();
        let name = &definition.name;
        if self.table.rows.contains_key(&name.value) {
            let message = "a routine has the same name, so a link to it could be either";
            found.push(Diagnostic::error(name.span, message));
        }
        match &definition.wire {
            None | Some(Wire::One(WireItem::Number(_)) | Wire::Times(WireItem::Number(_), _)) => {}
            Some(Wire::One(item) | Wire::Times(item, _) | Wire::List(item)) => {
                if definition.kind != TypeKind::Blob {
                    let message = format!(
                        "a `{}` is a number or `[…; n]` on the wire, and not `{}`",
                        definition.kind,
                        item.word()
                    );
                    found.push(Diagnostic::error(name.span, message));
                }
            }
        }
        for field in definition.fields() {
            let unknown = self.type_exists(field.named_type());
            let is_unknown = unknown.is_some();
            found.extend(unknown);
            let items = field.ty.as_ref().map(Items::of).transpose();
            let size = items.and_then(|items| match items.flatten() {
                Some(items) => self.layouts.types.size(items).map(|_| ()),
                None => Ok(()),
            });
            if let (Err(Misfit(message)), false) = (size, is_unknown) {
                found.push(Diagnostic::error(field.place(), message));
            }
            if field.name.is_none() && field.front.text.is_none() && !field.front.is_unknown() {
                let message = "a field without a name needs a `///` text or `unknown`";
                found.push(Diagnostic::error(field.place(), message));
            }
        }
        for value in definition.values() {
            let is_unknown = value.front.is_unknown();
            let is_said = value.name.is_some() || value.front.text.is_some() && !is_unknown;
            if is_unknown == is_said {
                let place = value.name.as_ref().map(|name| name.span);
                let place = place.or(value.front.attributes.first).unwrap_or_default();
                let message = "a value has either a name or a meaning, or it is `unknown`";
                found.push(Diagnostic::error(place, message));
            }
        }
        self.rules(definition, &mut found);
        self.texts(definition.texts(), &mut found);
        found
    }
}

//! Formats (C8).

use std::collections::BTreeMap;

use super::Checker;
use super::texts::says_always;
use crate::ast::{Field, FieldType, Format, List, Page, PortPath};
use crate::decode::{examples, read_format};
use crate::definitions::Way;
use crate::diagnostic::Diagnostic;
use crate::known::EVENT;
use crate::layout::{Misfit, written};

impl<'a> Checker<'a> {
    pub(super) fn of_format(&self, format: &'a Format) -> Vec<Diagnostic> {
        /// A key is there once in all layouts, and not only in its own.
        fn keys_once(format: &Format, found: &mut Vec<Diagnostic>) {
            let mut first = BTreeMap::new();
            let fields = format.layouts().map(|layout| &layout.fields);
            for key in fields
                .flat_map(List::values)
                .filter_map(|field| field.key.as_ref())
            {
                if let Some(first) = first.get(&key.value) {
                    let what = format!("the field {}", key.value);
                    found.push(Diagnostic::twice(what, *first, key.span));
                } else {
                    first.insert(key.value, key.span);
                }
            }
        }

        /// So is a name, because a program that reads events has one list of all fields.
        fn names_once(format: &Format, found: &mut Vec<Diagnostic>) {
            let mut first = BTreeMap::new();
            let fields = format.layouts().flat_map(|layout| layout.fields.values());
            for name in fields
                .filter(|field| field.key.is_some())
                .filter_map(|field| field.name.as_ref())
            {
                if let Some(first) = first.get(&name.value) {
                    let what = format!("the field `{}`", name.value);
                    found.push(Diagnostic::twice(what, *first, name.span));
                } else {
                    first.insert(&name.value, name.span);
                }
            }
        }

        let mut found = Vec::new();
        if let Some(page) = format.page() {
            found.extend(self.page_port(page));
        }
        let size = format.page().and_then(|page| page.size.as_ref());
        for layout in format.layouts() {
            let mut wrong = Vec::new();
            for field in layout.fields.values() {
                if !self.layout_field(field, &mut found) {
                    wrong.extend(field.named_type().map(|name| name.span));
                }
            }
            let error = self.layouts.block(layout, size).err();
            found.extend(error.and_then(|error| Self::not_said_yet(error, &wrong)));
        }
        if format.name.value == EVENT {
            keys_once(format, &mut found);
            names_once(format, &mut found);
        }
        if let Err(Misfit(message)) = self.read_examples(&format.name.value) {
            found.push(Diagnostic::error(format.name.span, message));
        }
        self.rules(format, &mut found);
        self.texts(format.texts(), &mut found);
        found
    }

    /// The page is handed out by a port in a reply.
    fn page_port(&self, page: &Page) -> Option<Diagnostic> {
        let PortPath { routine, field } = &page.port;
        let definition = self.definitions().routines.get(&routine.value);
        let mut fields = definition
            .into_iter()
            .flat_map(|document| written(&document.content.routine, Way::Reply));
        let is_port = fields.any(|each| {
            let is_named = each
                .name
                .as_ref()
                .is_some_and(|name| name.value == field.value);
            is_named && matches!(each.ty, Some(FieldType::Port { .. }))
        });
        (!is_port).then(|| {
            let message = format!("`{}.{}` is no port in a reply", routine.value, field.value);
            Diagnostic::error(routine.span.to(field.span), message)
        })
    }

    /// Whether the type of the field is right.
    fn layout_field(&self, written: &'a Field, found: &mut Vec<Diagnostic>) -> bool {
        let front = &written.front;
        let field = self.layouts.block_field(written);
        let wrong_type = self.type_errors(written, None);
        let is_right = wrong_type.is_empty();
        found.extend(wrong_type);
        // A key that no event has is an error of the layout.
        if is_right && field.ty().is_some() {
            self.number_errors(written, field.ty(), found);
        }
        let has_type = [Some(written), field.event]
            .into_iter()
            .flatten()
            .any(|field| field.named_type().is_some());
        let is_said = front.text.is_some() || front.is_unknown() || written.values.is_some();
        if !is_said && !has_type {
            let message = "it needs a `///` text, `unknown`, values, or a type with a definition";
            found.push(Diagnostic::error(written.place(), message));
        }
        if field.name().is_none() && !front.is_unknown() {
            let message = "only an `unknown` field can be without a name";
            found.push(Diagnostic::error(written.place(), message));
        }
        if let Some(text) = &front.text
            && !front.is_unknown()
            && says_always(&text.value)
        {
            let message = "the values that were seen go in `seen`";
            found.push(Diagnostic::error(text.span, message));
        }
        is_right
    }

    /// Reads each example to its last byte.
    fn read_examples(&self, format: &str) -> Result<(), Misfit> {
        for (vector, data) in examples(&self.layouts, format)? {
            read_format(&self.layouts, format, data).map_err(|Misfit(message)| {
                let name = vector.name.get_ref();
                Misfit(format!("can't read the example `{name}`: {message}"))
            })?;
        }
        Ok(())
    }
}

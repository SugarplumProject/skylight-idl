//! What can be wrong with all definitions together (C3 to C9). These checks need other files, or know something about the content.

mod arguments;
mod counts;
mod fields;
mod formats;
mod routines;
mod said;
mod texts;
mod types;
mod vectors;

use crate::ast::Name;
use crate::definitions::{Definitions, Table};
use crate::diagnostic::Diagnostic;
use crate::layout::Layouts;
use crate::source::Source;

/// Everything that is wrong, by file. A file without an error is left out. The files themselves have to be fine: each was read,
/// and [`check`](super::check) found nothing in it.
#[must_use]
pub fn check_all<'a>(
    definitions: &'a Definitions,
    table: &'a Table,
) -> Vec<(&'a Source, Vec<Diagnostic>)> {
    let checker = Checker {
        layouts: Layouts::new(definitions),
        table,
    };
    let mut all = Vec::new();
    let mut file = |source, mut errors: Vec<Diagnostic>| {
        // An unknown type is found by its field and by the layout.
        errors.sort_by(|one, other| {
            let key = |error: &Diagnostic| (error.primary.span, error.message.clone());
            key(one).cmp(&key(other))
        });
        errors.dedup();
        if !errors.is_empty() {
            all.push((source, errors));
        }
    };
    for document in definitions.types.values() {
        file(&document.source, checker.of_type(&document.content));
    }
    for document in definitions.routines.values() {
        let routine = &document.content.routine;
        file(&document.source, checker.of_routine(routine));
    }
    for document in definitions.formats.values() {
        file(&document.source, checker.of_format(&document.content));
    }
    for (recording, document) in &definitions.counts {
        let errors = checker.of_counts(recording, &document.content);
        file(&document.source, errors);
    }
    for (name, document) in &definitions.vectors {
        file(
            &document.source,
            checker.of_vectors(name, &document.content),
        );
    }
    all
}

/// What the checks need.
struct Checker<'a> {
    layouts: Layouts<'a>,
    table: &'a Table,
}

impl<'a> Checker<'a> {
    const fn definitions(&self) -> &'a Definitions {
        self.layouts.definitions
    }

    fn is_type(&self, name: &str) -> bool {
        self.definitions().types.contains_key(name)
    }

    /// The type that a field names has a definition.
    fn type_exists(&self, name: Option<&Name>) -> Option<Diagnostic> {
        let name = name.filter(|name| !self.is_type(&name.value))?;
        let message = format!("no type `{}`", name.value);
        Some(Diagnostic::error(name.span, message))
    }
}

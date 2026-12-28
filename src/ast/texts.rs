//! The texts of a definition.

use super::{Attribute, Common, Field, Format, Front, List, Routine, Text, Type};

/// The `///` text and those attributes that are texts for a reader. Apple's names are none.
fn of_front(front: &Front) -> impl Iterator<Item = &Text> {
    let attributes = front.attributes.others.iter();
    let attributes = attributes.filter_map(|attribute| match &attribute.value {
        Attribute::Events(text) | Attribute::Seen(text) | Attribute::Note(text) => Some(text),
        _ => None,
    });
    front.text.iter().chain(attributes)
}

fn of_common(definition: &impl Common) -> impl Iterator<Item = &Text> {
    let facts = definition.facts().map(|fact| &fact.text);
    let rules = definition.rules();
    let rules = rules.flat_map(|rule| of_front(&rule.front).chain([&rule.text]));
    facts.chain(rules).chain(definition.unknowns())
}

impl Field {
    /// Every text that a reader sees, without those of its values.
    pub fn texts(&self) -> impl Iterator<Item = &Text> {
        of_front(&self.front)
    }

    fn all_texts(&self) -> impl Iterator<Item = &Text> {
        let values = self.values.iter().flat_map(List::values);
        self.texts()
            .chain(values.flat_map(|value| of_front(&value.front)))
    }
}

impl Routine {
    /// Every text that a reader sees.
    pub fn texts(&self) -> impl Iterator<Item = &Text> {
        let fields = [self.request(), self.reply()].into_iter().flatten();
        let fields = fields.flat_map(List::values).flat_map(Field::all_texts);
        let errors = self.errors().into_iter().flat_map(List::values);
        of_front(&self.front)
            .chain(fields)
            .chain(errors.flat_map(|error| of_front(&error.front)))
            .chain(of_common(self))
    }
}

impl Type {
    /// Every text that a reader sees.
    pub fn texts(&self) -> impl Iterator<Item = &Text> {
        let lifetime = self.lifetime().into_iter();
        let lifetime = lifetime.flat_map(|lifetime| &lifetime.properties);
        of_front(&self.front)
            .chain(self.fields().flat_map(Field::all_texts))
            .chain(self.values().flat_map(|value| of_front(&value.front)))
            .chain(self.others().into_iter().flat_map(of_front))
            .chain(lifetime.map(|(_, text)| text))
            .chain(of_common(self))
    }
}

impl Format {
    /// Every text that a reader sees.
    pub fn texts(&self) -> impl Iterator<Item = &Text> {
        let layouts = self.layouts().flat_map(|layout| {
            let fields = layout.fields.values().flat_map(Field::all_texts);
            of_front(&layout.front).chain([&layout.title]).chain(fields)
        });
        of_front(&self.front).chain(layouts).chain(of_common(self))
    }
}

//! Fields, values, facts, rules and the other things in a list.

use super::fill::Line;
use super::front::number;
use super::writer::{Above, Writer};
use crate::ast::{
    Condition, Element, Fact, Field, FieldType, FieldValue, Level, List, Literal, Name, PortKind,
    Property, Rule, Shape, Text, TypeName, Value, ValueNumber,
};
use crate::words::{GenericType, Keyword, Strength, Word};

/// Entries that stay in their order and are no blocks.
const fn declaration<T>(_: &T) -> (Above, usize) {
    (Above::Declaration, 0)
}

const fn block<T>(_: &T) -> (Above, usize) {
    (Above::Block, 0)
}

/// `_` for one without a name (L11).
fn name(name: Option<&Name>) -> &str {
    name.map_or("_", |name| &name.value)
}

impl Writer {
    /// A list of declarations behind `head`.
    pub(super) fn list<T>(
        &mut self,
        head: &Line,
        list: &List<T>,
        close: &str,
        write: impl FnMut(&mut Self, &T),
    ) {
        self.braces(head, list, close, declaration, write);
    }

    /// A list of rules behind `head`.
    pub(super) fn rules(&mut self, head: &Line, rules: &List<Rule>) {
        self.braces(head, rules, "}", block, Self::rule);
    }

    pub(super) fn field(&mut self, field: &Field) {
        let mut line = Line::from(name(field.name.as_ref()));
        if let Some(ty) = &field.ty {
            line = line.plain(": ").then(field_type(ty));
        }
        if let Some(key) = &field.key {
            line = line.plain(format!(" = {}", number(key)));
        }
        let Some(values) = &field.values else {
            self.declaration(&field.front, line);
            return;
        };
        let line = self.front_of(&field.front, &line, " {").unwrap_or(line);
        let head = line.plain(" ");
        self.list(&head, values, "},", |writer, value: &FieldValue| {
            writer.declaration(&value.front, number(&value.number).into());
        });
    }

    pub(super) fn value(&mut self, value: &Value) {
        let line = Line::from(format!("{} = ", name(value.name.as_ref())));
        let line = match &value.number {
            ValueNumber::Integer(value) => line.plain(number(value)),
            ValueNumber::Text(text) => line.text(&text.value),
            ValueNumber::Bit(bit) => line.plain(format!("1 << {}", number(bit))),
        };
        self.declaration(&value.front, line);
    }

    /// A text without anything in front of it.
    pub(super) fn plain_text(&mut self, text: &Text) {
        self.fill(&Line::default().text(&text.value).plain(","));
    }

    /// A fact is on one line with everything up to the comma or the brace, or its text and `holds` are on lines of their own
    /// (F13).
    pub(super) fn fact(&mut self, fact: &Fact) {
        let text = Line::default().text(&fact.text.value);
        let Some(conditions) = &fact.holds else {
            self.declaration(&fact.front, text);
            return;
        };
        let holds = Line::from(format!("{} ", Keyword::Holds));
        let line = text.clone().plain(" ").then(holds.clone());
        let whole = self.front_of(&fact.front, &line, "{");
        let head = whole.unwrap_or_else(|| {
            self.fill(&text);
            holds
        });
        self.list(&head, conditions, "},", Self::condition);
    }

    /// On one line, or with each property behind `=>` on its own, or with all of them (F14).
    fn condition(&mut self, condition: &Condition) {
        /// `{ a: 1, b: 2 }`.
        fn in_line(properties: &[Property]) -> Line {
            let mut line = Line::from("{ ");
            for (index, each) in properties.iter().enumerate() {
                let comma = if index > 0 { ", " } else { "" };
                line = line.plain(comma).then(property(each));
            }
            line.plain(" }")
        }

        let end = Line::from(format!(" {} {}", Keyword::Count, number(&condition.count)));
        let end = match &condition.recording {
            Some(recording) => end
                .plain(format!(" {} ", Keyword::In))
                .text(&recording.value),
            None => end,
        };
        let end = end.plain(",");
        let when = in_line(&condition.when).plain(" => ");
        let whole = when
            .clone()
            .then(in_line(&condition.then))
            .then(end.clone());
        if whole.fits(self.indent()) {
            self.fill(&whole);
            return;
        }
        let when = when.plain("{");
        if when.fits(self.indent()) {
            self.fill(&when);
        } else {
            self.line("{");
            self.properties(&condition.when);
            self.line("} => {");
        }
        self.properties(&condition.then);
        self.fill(&Line::from("}").then(end));
    }

    /// Each on a line of its own.
    fn properties(&mut self, properties: &[Property]) {
        self.deeper(|writer| {
            for each in properties {
                writer.fill(&property(each).plain(","));
            }
        });
    }

    /// On one line, or with its text on lines of its own (F12).
    fn rule(&mut self, rule: &Rule) {
        self.front_above(&rule.front);
        let (strength, is_not) = match rule.level {
            Level::Must => (Strength::Must, false),
            Level::MustNot => (Strength::Must, true),
            Level::Should => (Strength::Should, false),
            Level::ShouldNot => (Strength::Should, true),
            Level::May => (Strength::May, false),
        };
        let not = if is_not {
            format!(" {}", Keyword::Not)
        } else {
            String::new()
        };
        let head = format!("{} {strength}{not} {} {{", rule.who, rule.id.value);
        let head = Line::from(head);
        let whole = head.clone().plain(" ").text(&rule.text.value).plain(" }");
        if rule.end.is_empty() && whole.fits(self.indent()) {
            self.fill(&whole);
            return;
        }
        self.fill(&head);
        self.deeper(|writer| {
            writer.fill(&Line::default().text(&rule.text.value));
            writer.comments(&rule.end, &mut Above::Declaration);
        });
        self.line("}");
    }
}

fn property(property: &Property) -> Line {
    let line = Line::from(format!("{}: ", property.path.value));
    match &property.value {
        Literal::Integer(value) => line.plain(number(value)),
        Literal::Float(value) => line.plain(value.spelling.as_str()),
        Literal::Text(text) => line.text(&text.value),
    }
}

fn field_type(ty: &FieldType) -> Line {
    fn shape(shape: &Shape) -> String {
        match shape {
            Shape::One(item) => element(item),
            Shape::Times(item, times) => format!("[{}; {}]", element(item), number(times)),
            Shape::List(item) => format!("[{}]", element(item)),
        }
    }

    fn element(element: &Element) -> String {
        let name = match &element.name {
            TypeName::Number(number) => number.word(),
            TypeName::Plain(plain) => plain.word(),
            TypeName::Named(name) => &name.value,
        };
        if element.big_endian {
            format!("{}<{name}>", GenericType::Be)
        } else {
            name.to_owned()
        }
    }

    let generic = |word: GenericType, inside: &str| format!("{word}<{inside}>").into();
    match ty {
        FieldType::Inline(inside) => shape(inside).into(),
        FieldType::Memory(inside) => generic(GenericType::Memory, &shape(inside)),
        FieldType::Port { kind, right } => {
            let word = match kind {
                PortKind::Port => GenericType::Port,
                PortKind::MemoryEntry => GenericType::MemoryEntry,
                PortKind::Semaphore => GenericType::Semaphore,
            };
            generic(word, right.word())
        }
        FieldType::SizeOf(field) => generic(GenericType::SizeOf, &field.value),
        FieldType::CountOf(field) => generic(GenericType::CountOf, &field.value),
        FieldType::Layout(title) => Line::from("[").text(&title.value).plain("]"),
    }
}

//! What a file that can be read may still have wrong (C2). These checks need nothing but the file, and report all they find.

mod numbers;
mod together;

pub use together::check_all;

use std::collections::BTreeMap;

use crate::ast::{
    Answer, Bits, Common, Content, Field, FieldType, File, Format, FormatBlock, Integer, Item,
    List, Name, Routine, RoutineBlock, Type, TypeMember, ValueNumber,
};
use crate::diagnostic::Diagnostic;
use crate::parser::VERSION;
use crate::source::Span;
use crate::words::{BlockWord, FormatKind, Keyword, TypeKind, Word};

/// The end of a file's name.
const EXTENSION: &str = ".sky";
/// The file with the version, without its folder (V1).
pub const VERSION_FILE: &str = "syntax.sky";

/// Everything that is wrong, in the order of the file. `file_name` is the name without the folder, or `None` for a text that is
/// no file.
#[must_use]
pub fn check(file: &File, file_name: Option<&str>) -> Vec<Diagnostic> {
    /// The name of the file is the name of the item.
    fn wrong_file_name(item: &Item, file_name: &str) -> Option<Diagnostic> {
        let name = item.name();
        let wanted = format!("{}{EXTENSION}", name.value);
        if file_name == VERSION_FILE {
            let message = format!(
                "`{VERSION_FILE}` holds only the version, such as `{} {VERSION};`",
                Keyword::Syntax
            );
            return Some(Diagnostic::error(name.span, message));
        }
        (file_name != wanted).then(|| {
            let message = format!(
                "the file is named `{file_name}`, and its item `{}`",
                name.value
            );
            let error = Diagnostic::error(name.span, message);
            if file_name.ends_with(EXTENSION) {
                error
            } else {
                error.help(format!(
                    "the name of a file is that of its item with `{EXTENSION}` behind it"
                ))
            }
        })
    }

    let mut found = Vec::new();
    match &file.content.value {
        Content::Version(version) => {
            if file_name.is_some_and(|name| name != VERSION_FILE) {
                let message = format!("the version is in a file of its own, `{VERSION_FILE}`");
                found.push(Diagnostic::error(version.span, message));
            }
        }
        Content::Item(item) => {
            if let Some(name) = file_name {
                found.extend(wrong_file_name(item, name));
            }
            match &**item {
                Item::Routine(routine) => check_routine(routine, &mut found),
                Item::Type(definition) => check_type(definition, &mut found),
                Item::Format(format) => check_format(format, &mut found),
            }
            let mut ids = Unique::new(None);
            for rule in item.rules() {
                ids.see(&rule.id.value, format!("`{}`", rule.id.value), rule.id.span);
            }
            found.append(&mut ids.found);
        }
    }
    found.sort_by_key(|error| error.primary.span);
    found
}

/// Finds what is there twice. Each one is reported with the first one.
struct Unique<K> {
    first: BTreeMap<K, Span>,
    found: Vec<Diagnostic>,
    help: Option<String>,
}

impl<K: Ord + Clone> Unique<K> {
    const fn new(help: Option<String>) -> Self {
        Self {
            first: BTreeMap::new(),
            found: Vec::new(),
            help,
        }
    }

    /// One more. `what` is what the message calls it.
    fn see<Q>(&mut self, key: &Q, what: String, span: Span)
    where
        Q: ToOwned<Owned = K> + ?Sized,
    {
        let key = key.to_owned();
        let Some(first) = self.first.get(&key) else {
            self.first.insert(key, span);
            return;
        };
        let mut error = Diagnostic::twice(what, *first, span);
        error.help.clone_from(&self.help);
        self.found.push(error);
    }
}

/// No block is there twice (G3), other than a layout.
fn check_blocks(words: impl Iterator<Item = (BlockWord, Span)>, found: &mut Vec<Diagnostic>) {
    let mut blocks = Unique::new(None);
    for (word, span) in words {
        if word != BlockWord::Layout {
            blocks.see(&word, format!("`{word}`"), span);
        }
    }
    found.append(&mut blocks.found);
}

fn check_routine(routine: &Routine, found: &mut Vec<Diagnostic>) {
    let blocks = || routine.blocks.iter().flat_map(List::values);
    check_blocks(blocks().map(RoutineBlock::word), found);
    let mut ports = Unique::new(None);
    for port in &routine.ports {
        ports.see(&port.value.word(), format!("`{}`", port.value), port.span);
    }
    found.append(&mut ports.found);
    for block in blocks() {
        if let RoutineBlock::Request(_, fields) | RoutineBlock::Reply(_, fields) = block {
            let fields: Vec<_> = fields.values().collect();
            check_fields(&fields, block.word().0, None, found);
        }
    }

    // What comes back (R3).
    let reply = blocks().find_map(|block| match block {
        RoutineBlock::Reply(span, _) => Some(*span),
        _ => None,
    });
    if reply.is_some() == routine.answer.is_some() {
        let (reply_word, status, none) = (BlockWord::Reply, Keyword::Status, Keyword::None);
        let message = format!(
            "say what comes back in one way: a `{reply_word}` block, `-> {status}` or `-> {none}`"
        );
        let mut error = Diagnostic::error(routine.name.span, message);
        if let (Some(reply), Some(answer)) = (reply, &routine.answer) {
            let word = match answer.value {
                Answer::Status => status,
                Answer::None(_) => none,
            };
            error = error
                .also(answer.span, format!("`{word}` says one thing"))
                .also(reply, format!("and `{reply_word}` another one"));
        }
        found.push(error);
    }
}

fn check_type(definition: &Type, found: &mut Vec<Diagnostic>) {
    let members = || definition.members.iter().flat_map(List::values);
    check_blocks(members().filter_map(TypeMember::word), found);

    let fields: Vec<_> = definition.fields().collect();
    let parameter = definition.parameter.as_ref();
    check_fields(&fields, definition.kind, parameter, found);
    if definition.kind == TypeKind::Struct && fields.is_empty() {
        let message = format!("a {} has fields", TypeKind::Struct);
        found.push(Diagnostic::error(definition.name.span, message));
    } else if let (TypeKind::Struct, Some(parameter)) = (definition.kind, parameter) {
        numbers::check_parameter(parameter, &fields, found);
    }

    let mut others = Unique::new(None);
    let mut names = Unique::new(Some("use `_` for a value that has no name".to_owned()));
    let mut numbers = Unique::new(None);
    let mut texts = Unique::new(None);
    for member in members() {
        match member {
            TypeMember::Others(span, _) => others.see(&(), format!("`{}`", Keyword::Others), *span),
            TypeMember::Value(value) => {
                if let Some(name) = &value.name {
                    names.see(&name.value, format!("`{}`", name.value), name.span);
                }
                match &value.number {
                    ValueNumber::Integer(number) | ValueNumber::Bit(number) => {
                        see_number(&mut numbers, number);
                    }
                    ValueNumber::Text(text) => {
                        texts.see(&text.value, format!("\"{}\"", text.value), text.span);
                    }
                }
            }
            _ => {}
        }
    }
    found.append(&mut others.found);
    found.append(&mut names.found);
    found.append(&mut numbers.found);
    found.append(&mut texts.found);
}

fn check_format(format: &Format, found: &mut Vec<Diagnostic>) {
    let blocks = format.blocks.iter().flat_map(List::values);
    check_blocks(blocks.map(FormatBlock::word), found);

    if format.kind == FormatKind::Shmem && format.page().is_none() {
        let message = format!("a `{}` has a `{}`", format.kind, BlockWord::Page);
        found.push(Diagnostic::error(format.name.span, message));
    }

    let mut titles = Unique::new(None);
    for title in format.layouts().map(|layout| &layout.title) {
        titles.see(&title.value, format!("\"{}\"", title.value), title.span);
    }
    found.append(&mut titles.found);

    for layout in format.layouts() {
        let fields: Vec<_> = layout.fields.values().collect();
        check_fields(&fields, BlockWord::Layout, None, found);
        for field in fields {
            if let Some(FieldType::Layout(title)) = &field.ty
                && !titles.first.contains_key(&title.value)
            {
                let word = BlockWord::Layout;
                let message = format!("no {word} \"{}\" in this file", title.value);
                found.push(Diagnostic::error(title.span, message));
            }
        }
    }
}

/// The fields of one list. `owner` is what the list is, and `parameter` that of a struct.
fn check_fields(
    fields: &[&Field],
    owner: impl std::fmt::Display,
    parameter: Option<&Name>,
    found: &mut Vec<Diagnostic>,
) {
    let mut names = Unique::new(Some("use `_` for a field that has no name".to_owned()));
    let mut keys = Unique::new(None);
    for field in fields {
        if let Some(name) = &field.name {
            names.see(&name.value, format!("`{}`", name.value), name.span);
        }
        if let Some(key) = &field.key {
            see_number(&mut keys, key);
        }
        let mut values = Unique::new(None);
        for value in field.values.iter().flat_map(List::values) {
            see_number(&mut values, &value.number);
        }
        found.append(&mut values.found);
        if let Some(Bits { first, last }) = field.front.attributes.bits()
            && last.value < first.value
        {
            let message = "the last bit comes before the first one";
            found.push(Diagnostic::error(last.span, message).also(first.span, "the first one"));
        }
        numbers::check_number(field, parameter, found);
    }
    for field in fields {
        let Some(FieldType::SizeOf(other) | FieldType::CountOf(other)) = &field.ty else {
            continue;
        };
        let own = field
            .name
            .as_ref()
            .is_some_and(|name| name.value == other.value);
        if own || !names.first.contains_key(&other.value) {
            let message = format!("no other field `{}` in this `{owner}`", other.value);
            found.push(Diagnostic::error(other.span, message));
        }
    }
    found.append(&mut names.found);
    found.append(&mut keys.found);
}

/// The base of a number does not matter (L15).
fn see_number(numbers: &mut Unique<i128>, number: &Integer) {
    numbers.see(&number.value, format!("`{}`", number.spelling), number.span);
}

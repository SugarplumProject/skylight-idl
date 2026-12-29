//! Items and their blocks, in their order (F5).

use super::fill::Line;
use super::front::number;
use super::writer::{Above, Writer};
use crate::ast::{
    Answer, CommonBlock, Field, Format, FormatBlock, Item, Lifetime, List, Page, PortPath, Routine,
    RoutineBlock, Senders, Type, TypeMember, Wire,
};
use crate::words::{BlockWord, Keyword, PageKey, Who};

/// The order of the blocks in every item.
const fn rank(block: BlockWord) -> usize {
    match block {
        BlockWord::Request | BlockWord::Page => 1,
        BlockWord::Reply | BlockWord::Layout => 2,
        BlockWord::Errors | BlockWord::Lifetime | BlockWord::Examples => 3,
        BlockWord::Facts => 4,
        BlockWord::Rules => 5,
        BlockWord::Unknowns => 6,
    }
}

/// `word ` in front of a brace.
fn head_of(word: BlockWord) -> Line {
    format!("{word} ").into()
}

impl Writer {
    pub(super) fn item(&mut self, item: &Item) {
        match item {
            Item::Routine(routine) => self.routine(routine),
            Item::Type(definition) => self.definition(definition),
            Item::Format(format) => self.format(format),
        }
    }

    /// The braces of an item, or `;` if it has none (G2).
    fn body<T>(
        &mut self,
        head: Line,
        list: Option<&List<T>>,
        rank: impl Fn(&T) -> (Above, usize),
        write: impl FnMut(&mut Self, &T),
    ) {
        match list {
            Some(list) => self.braces(&head.plain(" "), list, "}", rank, write),
            None => self.fill(&head.plain(";")),
        }
    }

    fn routine(&mut self, routine: &Routine) {
        self.front_above(&routine.front);
        let ports: Vec<_> = routine
            .ports
            .iter()
            .map(|port| port.value.to_string())
            .collect();
        let mut head = format!(
            "{} {} = {} {} {}",
            Keyword::Routine,
            routine.name.value,
            number(&routine.id),
            Keyword::On,
            ports.join(", ")
        );
        match routine.answer.map(|answer| answer.value) {
            Some(Answer::Status) => head.push_str(&format!(" -> {}", Keyword::Status)),
            Some(Answer::None(None)) => head.push_str(&format!(" -> {}", Keyword::None)),
            Some(Answer::None(Some(evidence))) => {
                head.push_str(&format!(" -> #[{evidence}] {}", Keyword::None));
            }
            None => {}
        }
        let rank = |block: &RoutineBlock| (Above::Block, rank(block.word().0));
        self.body(
            head.into(),
            routine.blocks.as_ref(),
            rank,
            |writer, block| {
                let head = head_of(block.word().0);
                match block {
                    RoutineBlock::Request(_, fields) | RoutineBlock::Reply(_, fields) => {
                        writer.list(&head, fields, "}", Self::field);
                    }
                    RoutineBlock::Errors(_, errors) => {
                        writer.list(&head, errors, "}", |writer, error| {
                            writer.declaration(&error.front, number(&error.code).into());
                        });
                    }
                    RoutineBlock::Common(_, block) => writer.common(block),
                }
            },
        );
    }

    fn definition(&mut self, definition: &Type) {
        self.front_above(&definition.front);
        let wire = match &definition.wire {
            None => String::new(),
            Some(Wire::One(item)) => format!(": {}", item.word()),
            Some(Wire::Times(item, times)) => format!(": [{}; {}]", item.word(), number(times)),
            Some(Wire::List(item)) => format!(": [{}]", item.word()),
        };
        let parameter = definition.parameter.as_ref();
        let parameter = parameter.map_or_else(String::new, |name| format!("<{}>", name.value));
        let name = &definition.name.value;
        let head = format!("{} {name}{parameter}{wire}", definition.kind);
        let rank = |member: &TypeMember| match member.word() {
            Some((word, _)) => (Above::Block, 1 + rank(word)),
            None => (
                Above::Declaration,
                usize::from(matches!(member, TypeMember::Others(..))),
            ),
        };
        let members = definition.members.as_ref();
        self.body(head.into(), members, rank, |writer, member| match member {
            TypeMember::Field(field) => writer.field(field),
            TypeMember::Value(value) => writer.value(value),
            TypeMember::Others(_, front) => {
                writer.declaration(front, Keyword::Others.to_string().into());
            }
            TypeMember::Lifetime(_, lifetime) => writer.lifetime(lifetime),
            TypeMember::Common(_, block) => writer.common(block),
        });
    }

    fn format(&mut self, format: &Format) {
        self.front_above(&format.front);
        let senders = match format.senders {
            Senders::Server => Who::Server.to_string(),
            Senders::Client => Who::Client.to_string(),
            Senders::Both => format!("{}, {}", Who::Server, Who::Client),
        };
        let head = format!(
            "{} {} {} {}",
            format.kind,
            format.name.value,
            Keyword::From,
            senders
        );
        let rank = |block: &FormatBlock| (Above::Block, rank(block.word().0));
        self.body(
            head.into(),
            format.blocks.as_ref(),
            rank,
            |writer, block| {
                let head = head_of(block.word().0);
                match block {
                    FormatBlock::Page(_, page) => writer.page(page),
                    FormatBlock::Layout(_, layout) => {
                        writer.front_above(&layout.front);
                        let head = head.text(&layout.title.value).plain(" ");
                        writer.list(&head, &layout.fields, "}", |writer, field: &Field| {
                            writer.field(field);
                        });
                    }
                    FormatBlock::Examples(_, names) => {
                        writer.list(&head, names, "}", Self::plain_text);
                    }
                    FormatBlock::Common(_, block) => writer.common(block),
                }
            },
        );
    }

    fn common(&mut self, block: &CommonBlock) {
        let head = head_of(block.word());
        match block {
            CommonBlock::Facts(facts) => self.list(&head, facts, "}", Self::fact),
            CommonBlock::Rules(rules) => self.rules(&head, rules),
            CommonBlock::Unknowns(texts) => self.list(&head, texts, "}", Self::plain_text),
        }
    }

    fn lifetime(&mut self, lifetime: &Lifetime) {
        self.front_above(&lifetime.front);
        let mut properties: Vec<_> = lifetime.properties.iter().collect();
        properties.sort_by_key(|(key, _)| *key);
        let lines = properties
            .into_iter()
            .map(|(key, text)| Line::from(format!("{key}: ")).text(&text.value));
        self.block_of_properties(BlockWord::Lifetime, &lines.collect::<Vec<_>>());
    }

    fn page(&mut self, page: &Page) {
        self.front_above(&page.front);
        let PortPath { routine, field } = &page.port;
        let port = format!("{}.{}", routine.value, field.value);
        let size = page.size.as_ref().map(number);
        let mapped = page.mapped.as_ref().map(number);
        let access = page.access.map(|access| access.to_string());
        let lines: Vec<_> = [
            (PageKey::Port, Some(port)),
            (PageKey::Size, size),
            (PageKey::Mapped, mapped),
            (PageKey::Access, access),
        ]
        .into_iter()
        .filter_map(|(key, value)| Some(format!("{key}: {}", value?).into()))
        .collect();
        self.block_of_properties(BlockWord::Page, &lines);
    }

    /// On one line, or each property on lines of its own (F11).
    fn block_of_properties(&mut self, word: BlockWord, properties: &[Line]) {
        let mut whole = head_of(word).plain("{ ");
        for (index, property) in properties.iter().enumerate() {
            let comma = if index > 0 { ", " } else { "" };
            whole = whole.plain(comma).then(property.clone());
        }
        let whole = whole.plain(" }");
        if whole.fits(self.indent()) {
            self.fill(&whole);
            return;
        }
        self.fill(&head_of(word).plain("{"));
        self.deeper(|writer| {
            for property in properties {
                writer.fill(&property.clone().plain(","));
            }
        });
        self.line("}");
    }
}

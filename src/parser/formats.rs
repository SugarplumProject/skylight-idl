//! Formats (section 8 of the specification).

use super::a_kind;
use super::attributes::{front, nothing_in_front};
use super::common::{block_word, common, plain_text};
use super::fields::{Owner, field};
use super::input::{
    Form, Parsed, Tokens, choice, eat, error, expect_word, expected, integer_from, name, peek,
    since, text,
};
use super::lists::{Kind, body, list};
use super::places::Place;
use super::properties::{joined, path_words, properties};
use super::types::no_property;
use crate::ast::{Attribute, Format, FormatBlock, Front, Integer, Layout, Page, PortPath, Senders};
use crate::lexer::{Symbol, TokenKind};
use crate::source::Span;
use crate::words::{Access, AttributeWord, BlockWord, FormatKind, Keyword, PageKey, Who, Word};

/// `kind Name from server { … }`.
pub(super) fn format(input: &mut Tokens<'_>, front: Front, kind: FormatKind) -> Parsed<Format> {
    let at = choice::<FormatKind>(input)?.1;
    Place::Format.check(&front, at)?;
    let name = name(input, Form::Upper, "the name of a format")?;
    expect_word(input, Keyword::From)?;
    let senders = senders(input)?;
    let blocks = body(input, |input| Ok((block(input, kind)?, Kind::Block)))?;
    Ok(Format {
        front,
        kind,
        name,
        senders,
        blocks,
    })
}

/// `server`, `client` or `server, client` (M1).
fn senders(input: &mut Tokens<'_>) -> Parsed<Senders> {
    let (first, at) = choice::<Who>(input)?;
    let second = match eat(input, Symbol::Comma) {
        Some(_) => Some(choice::<Who>(input)?.0),
        None => None,
    };
    match (first, second) {
        (Who::Server, None) => Ok(Senders::Server),
        (Who::Client, None) => Ok(Senders::Client),
        (Who::Server, Some(Who::Client)) => Ok(Senders::Both),
        _ => {
            let message = format!("both sides are written `{}, {}`", Who::Server, Who::Client);
            error(at, message)
        }
    }
}

fn block(input: &mut Tokens<'_>, kind: FormatKind) -> Parsed<FormatBlock> {
    /// The blocks that each kind can have (M6).
    const fn blocks_of(kind: FormatKind) -> &'static [BlockWord] {
        use BlockWord as B;

        match kind {
            FormatKind::Shmem => &[
                B::Page,
                B::Layout,
                B::Examples,
                B::Facts,
                B::Rules,
                B::Unknowns,
            ],
            FormatKind::Message | FormatKind::Record | FormatKind::Encoding => {
                &[B::Layout, B::Examples, B::Facts, B::Rules, B::Unknowns]
            }
        }
    }

    let front = front(input)?;
    let (word, at) = block_word(input, &a_kind(kind), blocks_of(kind))?;
    Ok(match word {
        BlockWord::Page => FormatBlock::Page(at, page(input, front, at)?),
        BlockWord::Layout => {
            Place::Layout.check(&front, at)?;
            let layout = Layout {
                front,
                title: text(input, "the title of the layout in quotation marks")?,
                fields: list(input, |input| field(input, Owner::Layout))?,
            };
            FormatBlock::Layout(at, layout)
        }
        BlockWord::Examples => {
            nothing_in_front(&front, &format!("`{word}`"))?;
            FormatBlock::Examples(at, list(input, |input| plain_text(input, "an example"))?)
        }
        _ => FormatBlock::Common(at, common(input, word, &front, false)?),
    })
}

/// `{ port: Routine.field, size: 0x1000 }` (M6), behind the word at `at`.
fn page(input: &mut Tokens<'_>, front: Front, at: Span) -> Parsed<Page> {
    /// `Routine.field`.
    fn port_path(input: &mut Tokens<'_>) -> Parsed<PortPath> {
        let what = "a routine and its field, such as `GetThing.port`";
        if !matches!(peek(input).kind, TokenKind::Word(_)) {
            return expected(input, what);
        }
        let start = peek(input).span;
        let words = path_words(input)?;
        if let [routine, field] = &words[..]
            && Form::Upper.fits(&routine.value)
            && Form::Lower.fits(&field.value)
        {
            return Ok(PortPath {
                routine: routine.clone(),
                field: field.clone(),
            });
        }
        if matches!(peek(input).kind, TokenKind::Comment(_)) {
            return expected(input, "`.` and a field");
        }
        let path = joined(&words);
        error(since(input, start), format!("`{path}` is not {what}"))
    }

    let word = BlockWord::Page;
    Place::Page.check(&front, at)?;
    let (mut port, mut size, mut mapped, mut access) = (None, None, None, None);
    properties(input, |input, name| {
        let Some(key) = PageKey::from_word(&name.value) else {
            return error(
                name.span,
                no_property(word, &name.value, &PageKey::choice()),
            );
        };
        let number = |input: &mut Tokens<'_>| -> Parsed<Option<Integer>> {
            integer_from(input, 0, &format!("an integer for `{key}`")).map(Some)
        };
        match key {
            PageKey::Port => port = Some(port_path(input)?),
            PageKey::Size => size = number(input)?,
            PageKey::Mapped => mapped = number(input)?,
            PageKey::Access => access = Some(choice::<Access>(input)?.0),
        }
        Ok(())
    })?;
    let Some(port) = port else {
        return error(at, format!("a {word} needs `{}`", PageKey::Port));
    };
    let our_size = front.attributes.get(AttributeWord::OurSize);
    if let (Some(our_size), None) = (our_size, &size) {
        let message = format!(
            "`{}` needs a `{}`",
            Attribute::OurSize.word(),
            PageKey::Size
        );
        return error(our_size.span, message);
    }
    Ok(Page {
        front,
        port,
        size,
        mapped,
        access,
    })
}

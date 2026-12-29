//! Reads a file (sections 3 to 9 of the specification, and C1).
//!
//! The grammar needs the word it is at and at most one more, so no parser here goes back. Each one either reads its part or stops
//! with a [`Diagnostic`] that says what was expected.

mod attributes;
mod common;
mod fields;
mod formats;
mod input;
mod lists;
mod places;
mod properties;
mod routine;
mod types;

use winnow::prelude::*;
use winnow::stream::TokenSlice;

use crate::ast::{Content, Entry, File, Integer, Item};
use crate::diagnostic::Diagnostic;
use crate::lexer::{self, Symbol, TokenKind};
use crate::source::Source;
use crate::words::{FormatKind, Keyword, TypeKind, Word, any_of};
use input::{Parsed, Tokens, article, eat_word, error, expect, integer, is_end, peek, unexpected};

/// The version of the syntax that this crate knows (V3).
pub const VERSION: i128 = 2;

/// Reads a whole file. It stops at the first error (E4).
///
/// # Errors
///
/// What is wrong with the file, and where.
pub fn parse(source: &Source) -> Result<File, Diagnostic> {
    let tokens = lexer::tokens(source);
    let mut input = TokenSlice::new(tokens.as_slice());
    file.parse_next(&mut input)
        .map_err(|error| *lexer::diagnostic(error, peek(&input).span))
}

fn file(input: &mut Tokens<'_>) -> Parsed<File> {
    let before = lists::comments(input)?;
    let empty_line = peek(input).empty_line;
    let value = content(input)?;
    let behind = lists::comment_behind(input);
    let end = lists::comments(input)?;
    if !is_end(input) {
        let error = unexpected(input, "the end of the file");
        return Err(lexer::stop(match peek(input).kind {
            TokenKind::Invalid(_) => error,
            _ => error.help("a file has one item"),
        }));
    }
    let content = Entry {
        before,
        empty_line,
        value,
        behind,
    };
    Ok(File { content, end })
}

fn content(input: &mut Tokens<'_>) -> Parsed<Content> {
    let front = attributes::front(input)?;
    let TokenKind::Word(word) = peek(input).kind else {
        return Err(lexer::stop(unexpected(
            input,
            "a routine, a type or a format",
        )));
    };
    let at = peek(input).span;
    if word == Keyword::Syntax.word() {
        attributes::nothing_in_front(&front, "the version")?;
        eat_word(input, Keyword::Syntax);
        return version(input).map(Content::Version);
    }
    let item = if word == Keyword::Routine.word() {
        Item::Routine(routine::routine(input, front)?)
    } else if let Some(kind) = TypeKind::from_word(word) {
        Item::Type(types::definition(input, front, kind)?)
    } else if let Some(kind) = FormatKind::from_word(word) {
        Item::Format(formats::format(input, front, kind)?)
    } else {
        let types = TypeKind::ALL.iter().map(|kind| format!("`{kind}`"));
        let formats = FormatKind::ALL.iter().map(|kind| format!("`{kind}`"));
        let error = Diagnostic::error(at, format!("no item starts with `{word}`"));
        return Err(lexer::stop(error.help(format!(
            "a routine starts with `{}`, a type with {}, and a format with {}",
            Keyword::Routine,
            any_of(types),
            any_of(formats)
        ))));
    };
    Ok(Content::Item(Box::new(item)))
}

/// `2;` (V1, V4).
fn version(input: &mut Tokens<'_>) -> Parsed<Integer> {
    let version = integer(input, "the number of the version")?;
    if version.value != VERSION {
        let found = &version.spelling;
        let another = |age: &str| {
            format!(
                "these definitions use version {found} of the syntax, and this tool knows version {VERSION}: use {age} \
                 skylight-idl"
            )
        };
        let message = if version.value > VERSION {
            another("a newer")
        } else if version.value > 0 {
            another("an older")
        } else {
            format!("the syntax has no version {found}: this tool knows version {VERSION}")
        };
        return error(version.span, message);
    }
    expect(input, Symbol::Semicolon)?;
    Ok(version)
}

/// What a kind of item is called in a message, such as "a `record`".
fn a_kind(kind: impl std::fmt::Display) -> String {
    let word = kind.to_string();
    format!("{} `{word}`", article(&word))
}

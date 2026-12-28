//! What stands in braces, with its commas and its comments (L5, G1, G2).

use winnow::combinator::repeat;
use winnow::prelude::*;
use winnow::stream::Stream;
use winnow::token::one_of;

use super::input::{
    Parsed, Tokens, eat, error, expect, expected, is_end, is_symbol, peek, unexpected,
};
use crate::ast::{Comment, Entry, List};
use crate::diagnostic::Diagnostic;
use crate::lexer::{Symbol, Token, TokenKind, stop};
use crate::source::Span;

/// What an entry of a list is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// It has a comma behind it.
    Declaration,
    /// It ends with a brace.
    Block,
}

/// All comments up to the next other token.
pub(super) fn comments(input: &mut Tokens<'_>) -> Parsed<Vec<Comment>> {
    repeat(0.., comment).parse_next(input)
}

fn comment(input: &mut Tokens<'_>) -> Parsed<Comment> {
    one_of(|token: &Token<'_>| matches!(token.kind, TokenKind::Comment(_)))
        .map(|token: &Token<'_>| Comment {
            text: match token.kind {
                TokenKind::Comment(text) => text.to_owned(),
                _ => String::new(),
            },
            empty_line: token.empty_line,
        })
        .parse_next(input)
}

/// The comment on the same line, if there is one.
pub(super) fn comment_behind(input: &mut Tokens<'_>) -> Option<Comment> {
    if peek(input).starts_line {
        None
    } else {
        comment.parse_next(input).ok()
    }
}

/// `{ x, x, }`, where each `x` is a declaration.
pub(super) fn list<'a, T>(
    input: &mut Tokens<'a>,
    mut entry: impl FnMut(&mut Tokens<'a>) -> Parsed<T>,
) -> Parsed<List<T>> {
    members(
        input,
        "a block without anything in it is left out",
        |input| entry(input).map(|value| (value, Kind::Declaration)),
    )
}

/// `{ x x }`, where each `x` is a block.
pub(super) fn blocks<'a, T>(
    input: &mut Tokens<'a>,
    empty: &str,
    mut entry: impl FnMut(&mut Tokens<'a>) -> Parsed<T>,
) -> Parsed<List<T>> {
    members(input, empty, |input| {
        entry(input).map(|value| (value, Kind::Block))
    })
}

/// The braces of an item, or `;` if it has nothing in it.
pub(super) fn body<'a, T>(
    input: &mut Tokens<'a>,
    entry: impl FnMut(&mut Tokens<'a>) -> Parsed<(T, Kind)>,
) -> Parsed<Option<List<T>>> {
    if eat(input, Symbol::Semicolon).is_some() {
        return Ok(None);
    }
    if !is_symbol(peek(input), Symbol::OpenBrace) {
        return Err(stop(unexpected(input, "`{` or `;`")));
    }
    members(input, "an item without anything in it ends with `;`", entry).map(Some)
}

/// Declarations and blocks. `empty` says what to do if there are none.
fn members<'a, T>(
    input: &mut Tokens<'a>,
    empty: &str,
    mut entry: impl FnMut(&mut Tokens<'a>) -> Parsed<(T, Kind)>,
) -> Parsed<List<T>> {
    /// `,` and a comment behind it. The last declaration needs no comma.
    fn declaration_end(input: &mut Tokens<'_>, open: Span) -> Parsed<Option<Comment>> {
        let has_comma = eat(input, Symbol::Comma).is_some();
        let end = input.clone();
        let behind = comment_behind(input);
        if has_comma {
            return Ok(behind);
        }
        let mut ahead = input.clone();
        let has_comment = !comments(&mut ahead)?.is_empty() || behind.is_some();
        let next = peek(&ahead);
        if is_symbol(next, Symbol::CloseBrace) {
            return Ok(behind);
        }
        if has_comment {
            if is_symbol(next, Symbol::Comma) {
                return error(next.span, "the comma comes before the comment behind it");
            }
            // Then the declaration goes on, and it is not a comma that is missing.
            if matches!(
                next.kind,
                TokenKind::Word(_) | TokenKind::Symbol(Symbol::Equals)
            ) {
                return expected(&end, "`,`");
            }
        }
        Err(stop(not_closed(&ahead, "`,` or `}`", open)))
    }

    /// Something else than `what`. If it is the end of the file, the brace that is still open explains it.
    fn not_closed(input: &Tokens<'_>, what: &str, open: Span) -> Diagnostic {
        let error = unexpected(input, what);
        if is_end(input) {
            error.also(open, "this brace is still open")
        } else {
            error
        }
    }

    let open = expect(input, Symbol::OpenBrace)?;
    let mut entries = Vec::new();
    loop {
        let before = comments(input)?;
        if eat(input, Symbol::CloseBrace).is_some() {
            if entries.is_empty() {
                let error = Diagnostic::error(open, "nothing is in these braces");
                return Err(stop(error.help(empty)));
            }
            return Ok(List {
                entries,
                end: before,
            });
        }
        if is_end(input) {
            return Err(stop(not_closed(input, "`}`", open)));
        }
        let empty_line = peek(input).empty_line;
        let (value, kind) = entry(input)?;
        let behind = match kind {
            Kind::Declaration => declaration_end(input, open)?,
            // Only a comment (G1).
            Kind::Block if is_symbol(peek(input), Symbol::Comma) => {
                return error(peek(input).span, "a block has no comma behind it");
            }
            Kind::Block => comment_behind(input),
        };
        entries.push(Entry {
            before,
            empty_line,
            value,
            behind,
        });
    }
}

/// Stops if comments stand in front of the symbol. Without this, the declaration would seem to end before them.
pub(super) fn comment_before(input: &Tokens<'_>, symbol: Symbol) -> Parsed<()> {
    let is_comment = matches!(peek(input).kind, TokenKind::Comment(_));
    if is_comment && second(input).is_some_and(|token| is_symbol(token, symbol)) {
        return expected(input, &format!("`{}`", symbol.text()));
    }
    Ok(())
}

/// The next token that is no comment, behind the one that is next. Only a look: it takes nothing.
pub(super) fn second<'a>(input: &Tokens<'a>) -> Option<&'a Token<'a>> {
    let mut ahead = input.clone();
    ahead.next_token();
    std::iter::from_fn(|| ahead.next_token())
        .find(|token| !matches!(token.kind, TokenKind::Comment(_)))
}

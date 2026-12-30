//! The smallest parsers: one token, and what a message says if it is another one.

use winnow::combinator::opt;
use winnow::prelude::*;
use winnow::stream::{Stream, TokenSlice};
use winnow::token::one_of;

use crate::ast::{Integer, Name, Text};
use crate::diagnostic::Diagnostic;
use crate::lexer::{Failure, Symbol, Token, TokenKind, stop};
use crate::source::Span;
use crate::words::Word;

pub(super) type Tokens<'a> = TokenSlice<'a, Token<'a>>;
pub(super) type Parsed<T> = winnow::ModalResult<T, Failure>;

/// Stands behind the last token, which nobody takes.
static END: Token<'static> = Token {
    kind: TokenKind::End,
    span: Span::new(0, 0),
    starts_line: true,
    empty_line: false,
};

/// The next token, without taking it.
pub(super) fn peek<'a>(input: &Tokens<'a>) -> &'a Token<'a> {
    input.peek_token().unwrap_or(&END)
}

pub(super) fn is_end(input: &Tokens<'_>) -> bool {
    matches!(peek(input).kind, TokenKind::End)
}

/// The place of what was read since the token at `start`.
pub(super) fn since(input: &Tokens<'_>, start: Span) -> Span {
    input
        .previous_tokens()
        .next()
        .map_or(start, |last| start.to(last.span))
}

/// Stops with a message about a place.
pub(super) fn error<T>(span: Span, message: impl Into<String>) -> Parsed<T> {
    Err(stop(Diagnostic::error(span, message)))
}

/// Stops at the next token, which is not what was expected.
pub(super) fn expected<T>(input: &Tokens<'_>, what: &str) -> Parsed<T> {
    Err(stop(unexpected(input, what)))
}

/// What is wrong with the next token, if `what` was expected.
pub(super) fn unexpected(input: &Tokens<'_>, what: &str) -> Diagnostic {
    let found = peek(input);
    match &found.kind {
        TokenKind::Invalid(error) => return (**error).clone(),
        TokenKind::Comment(_) => {
            let message = "a comment can't stand here; put it above the declaration";
            return Diagnostic::error(found.span, message);
        }
        _ => {}
    }
    // A text that ends in the middle of a word is one without its closing `"`: it ended at the start of the next text (E5).
    if let Some(Token {
        kind: TokenKind::Text(text),
        ..
    }) = input.previous_tokens().next()
        && text.span.end == found.span.start
        && matches!(
            found.kind,
            TokenKind::Word(_) | TokenKind::Integer(_) | TokenKind::Float(_)
        )
    {
        let end = Span::new(text.span.end - 1, text.span.end);
        return Diagnostic::error(text.span, "this text has no closing `\"`")
            .also(end, "it ends here, where the next text starts");
    }
    Diagnostic::error(
        found.span,
        format!("expected {what}, found {}", found.describe()),
    )
    .label(format!("expected {what}"))
}

/// The symbol, if it is next.
pub(super) fn eat(input: &mut Tokens<'_>, symbol: Symbol) -> Option<Span> {
    take(input, |token| is_symbol(token, symbol)).map(|token| token.span)
}

/// The word, if it is next.
pub(super) fn eat_word(input: &mut Tokens<'_>, word: impl Word) -> Option<Span> {
    take(input, |token| is_word(token, word)).map(|token| token.span)
}

fn take<'a>(
    input: &mut Tokens<'a>,
    is_wanted: impl Fn(&Token<'a>) -> bool,
) -> Option<&'a Token<'a>> {
    let wanted = one_of(|token: &'a Token<'a>| is_wanted(token));
    let found: Parsed<_> = opt(wanted).parse_next(input);
    found.unwrap_or_default()
}

pub(super) fn is_symbol(token: &Token<'_>, symbol: Symbol) -> bool {
    matches!(token.kind, TokenKind::Symbol(found) if found == symbol)
}

pub(super) fn is_word(token: &Token<'_>, word: impl Word) -> bool {
    matches!(token.kind, TokenKind::Word(found) if found == word.word())
}

/// The symbol, which has to be next.
pub(super) fn expect(input: &mut Tokens<'_>, symbol: Symbol) -> Parsed<Span> {
    let found = eat(input, symbol);
    found.map_or_else(|| expected(input, &format!("`{}`", symbol.text())), Ok)
}

/// The word, which has to be next.
pub(super) fn expect_word(input: &mut Tokens<'_>, word: impl Word) -> Parsed<Span> {
    let found = eat_word(input, word);
    found.map_or_else(|| expected(input, &format!("`{}`", word.word())), Ok)
}

/// One of a list of words.
pub(super) fn choice<W: Word>(input: &mut Tokens<'_>) -> Parsed<(W, Span)> {
    let token = peek(input);
    let TokenKind::Word(word) = token.kind else {
        return expected(input, &W::choice());
    };
    let Some(found) = W::from_word(word) else {
        return expected(input, &W::choice());
    };
    input.next_token();
    Ok((found, token.span))
}

/// Any word.
pub(super) fn word<'a>(input: &mut Tokens<'a>, what: &str) -> Parsed<(&'a str, Span)> {
    let token = peek(input);
    let TokenKind::Word(word) = token.kind else {
        return expected(input, what);
    };
    input.next_token();
    Ok((word, token.span))
}

pub(super) fn integer(input: &mut Tokens<'_>, what: &str) -> Parsed<Integer> {
    let TokenKind::Integer(number) = &peek(input).kind else {
        return expected(input, what);
    };
    input.next_token();
    Ok(number.clone())
}

/// An integer that makes no sense below `least` (C1).
pub(super) fn integer_from(input: &mut Tokens<'_>, least: i128, what: &str) -> Parsed<Integer> {
    let number = integer(input, what)?;
    if number.value < least {
        return error(
            number.span,
            format!("this number can't be less than {least}"),
        );
    }
    Ok(number)
}

pub(super) fn text(input: &mut Tokens<'_>, what: &str) -> Parsed<Text> {
    let TokenKind::Text(text) = &peek(input).kind else {
        return expected(input, what);
    };
    input.next_token();
    Ok(text.clone())
}

/// How a name looks (L10).
#[derive(Clone, Copy)]
pub(super) enum Form {
    Upper,
    Lower,
    Caps,
}

impl Form {
    pub(super) fn fits(self, word: &str) -> bool {
        let mut rest = word.bytes();
        let first = rest.next().unwrap_or(b'_');
        match self {
            Self::Upper => first.is_ascii_uppercase() && rest.all(|byte| byte != b'_'),
            Self::Lower => {
                first.is_ascii_lowercase() && !rest.any(|byte| byte.is_ascii_uppercase())
            }
            Self::Caps => first.is_ascii_uppercase() && !rest.any(|byte| byte.is_ascii_lowercase()),
        }
    }

    const fn describe(self) -> &'static str {
        match self {
            Self::Upper => "it starts with a capital letter, and has only letters and digits",
            Self::Lower => {
                "it starts with a small letter, and has only small letters, digits and `_`"
            }
            Self::Caps => {
                "it starts with a capital letter, and has only capital letters, digits and `_`"
            }
        }
    }
}

/// A name of a form. `what` is what it names, such as "the name of a field".
pub(super) fn name(input: &mut Tokens<'_>, form: Form, what: &str) -> Parsed<Name> {
    let (word, span) = word(input, what)?;
    if !form.fits(word) {
        return error(
            span,
            format!("`{word}` can't be {what}: {}", form.describe()),
        );
    }
    Ok(Name {
        value: word.to_owned(),
        span,
    })
}

/// A name, or `None` for `_` (L11).
pub(super) fn optional_name(
    input: &mut Tokens<'_>,
    form: Form,
    what: &str,
) -> Parsed<Option<Name>> {
    if matches!(peek(input).kind, TokenKind::Word("_")) {
        input.next_token();
        return Ok(None);
    }
    name(input, form, what).map(Some)
}

/// "a" or "an". A unit starts with the sound of a "y".
pub(super) fn article(word: &str) -> &'static str {
    if word.starts_with(['a', 'e', 'i', 'o', 'u']) && word != "unit" {
        "an"
    } else {
        "a"
    }
}

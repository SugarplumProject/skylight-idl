//! Names with values in braces.

use std::collections::BTreeMap;

use super::input::{Parsed, Tokens, eat, expect, expected, is_symbol, peek, since, word};
use crate::ast::{Name, Path};
use crate::diagnostic::Diagnostic;
use crate::lexer::{Symbol, stop};

/// `{ name: value, name: value }`. `read` reads the value of a name. No name is there twice.
pub(super) fn properties<'a, T>(
    input: &mut Tokens<'a>,
    mut read: impl FnMut(&mut Tokens<'a>, Path) -> Parsed<T>,
) -> Parsed<Vec<T>> {
    let open = expect(input, Symbol::OpenBrace)?;
    if is_symbol(peek(input), Symbol::CloseBrace) {
        return Err(stop(Diagnostic::error(open, "nothing is in these braces")));
    }
    let mut seen = BTreeMap::new();
    let mut all = Vec::new();
    loop {
        let name = path(input)?;
        if let Some(first) = seen.insert(name.value.clone(), name.span) {
            let what = format!("`{}`", name.value);
            return Err(stop(Diagnostic::twice(what, first, name.span)));
        }
        expect(input, Symbol::Colon)?;
        all.push(read(input, name)?);
        let has_comma = eat(input, Symbol::Comma).is_some();
        if eat(input, Symbol::CloseBrace).is_some() {
            return Ok(all);
        }
        if !has_comma {
            return expected(input, "`,` or `}`");
        }
    }
}

/// `a` or `a.b`.
fn path(input: &mut Tokens<'_>) -> Parsed<Path> {
    let start = peek(input).span;
    let value = joined(&path_words(input)?);
    Ok(Path {
        value,
        span: since(input, start),
    })
}

/// The words between the points of a path. There is at least one.
pub(super) fn path_words(input: &mut Tokens<'_>) -> Parsed<Vec<Name>> {
    let mut words = Vec::new();
    loop {
        let (value, span) = word(input, "a name")?;
        words.push(Name {
            value: value.to_owned(),
            span,
        });
        if eat(input, Symbol::Point).is_none() {
            return Ok(words);
        }
    }
}

/// A path as it is written.
pub(super) fn joined(words: &[Name]) -> String {
    let words: Vec<_> = words.iter().map(|word| word.value.as_str()).collect();
    words.join(".")
}

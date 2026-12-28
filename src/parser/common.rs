//! Facts, rules and unknowns (section 9 of the specification), and the words that start a block.

use winnow::stream::Stream;

use super::attributes::front;
use super::input::{
    Form, Parsed, Tokens, choice, eat_word, error, expect, expect_word, integer_from, name, peek,
    text,
};
use super::lists::{blocks, comments, list};
use super::places::Place;
use super::properties::properties;
use crate::ast::{CommonBlock, Condition, Fact, Front, Level, Literal, Path, Property, Rule, Text};
use crate::diagnostic::Diagnostic;
use crate::lexer::{Symbol, TokenKind, stop};
use crate::source::Span;
use crate::words::{BlockWord, Keyword, Strength, Who, Word, any_of};

/// The word of a block, which has to be one of `allowed`. `owner` is what has the blocks.
pub(super) fn block_word(
    input: &mut Tokens<'_>,
    owner: &str,
    allowed: &[BlockWord],
) -> Parsed<(BlockWord, Span)> {
    let token = peek(input);
    let forms = || any_of(allowed.iter().map(|word| format!("`{word}`")));
    let found = match token.kind {
        TokenKind::Word(word) => BlockWord::from_word(word),
        _ => None,
    };
    match found {
        Some(word) if allowed.contains(&word) => {
            input.next_token();
            Ok((word, token.span))
        }
        Some(word) => {
            let error = Diagnostic::error(token.span, format!("{owner} has no `{word}`"));
            Err(stop(error.help(format!("{owner} can have {}", forms()))))
        }
        None => super::input::expected(input, &forms()),
    }
}

/// `facts`, `rules` or `unknowns`, behind the word. Only the facts of a routine have conditions (K2).
pub(super) fn common(
    input: &mut Tokens<'_>,
    word: BlockWord,
    front: &Front,
    is_routine: bool,
) -> Parsed<CommonBlock> {
    super::attributes::nothing_in_front(front, &format!("`{word}`"))?;
    match word {
        BlockWord::Rules => {
            let empty = "a block without anything in it is left out";
            Ok(CommonBlock::Rules(blocks(input, empty, rule)?))
        }
        BlockWord::Unknowns => Ok(CommonBlock::Unknowns(list(input, |input| {
            plain_text(input, "an unknown")
        })?)),
        _ => Ok(CommonBlock::Facts(list(input, |input| {
            fact(input, is_routine)
        })?)),
    }
}

/// A text with nothing in front of it.
pub(super) fn plain_text(input: &mut Tokens<'_>, what: &str) -> Parsed<Text> {
    let front = front(input)?;
    super::attributes::nothing_in_front(&front, what)?;
    text(input, &format!("{what} in quotation marks"))
}

fn fact(input: &mut Tokens<'_>, is_routine: bool) -> Parsed<Fact> {
    let front = front(input)?;
    let text = text(input, "a fact in quotation marks")?;
    Place::Fact.check(&front, text.span)?;
    let mut fact = Fact {
        front,
        text,
        holds: None,
    };
    if let Some(at) = eat_word(input, Keyword::Holds) {
        if !is_routine {
            let message = format!("only a fact of a routine has `{}`", Keyword::Holds);
            return error(at, message);
        }
        fact.holds = Some(list(input, condition)?);
    }
    Ok(fact)
}

/// `{ … } => { … } count 7 in "dock"`.
fn condition(input: &mut Tokens<'_>) -> Parsed<Condition> {
    let front = front(input)?;
    super::attributes::nothing_in_front(&front, "a condition")?;
    let when = properties(input, property)?;
    expect(input, Symbol::FatArrow)?;
    let then = properties(input, property)?;
    expect_word(input, Keyword::Count)?;
    let count = integer_from(input, 0, "the number of samples")?;
    let recording = match eat_word(input, Keyword::In) {
        Some(_) => Some(text(input, "the name of a recording in quotation marks")?),
        None => None,
    };
    Ok(Condition {
        when,
        then,
        count,
        recording,
    })
}

fn property(input: &mut Tokens<'_>, path: Path) -> Parsed<Property> {
    let value = match &peek(input).kind {
        TokenKind::Integer(number) => Literal::Integer(number.clone()),
        TokenKind::Float(number) => Literal::Float(number.clone()),
        TokenKind::Text(text) => Literal::Text(text.clone()),
        _ => return super::input::expected(input, "a number or a text in quotation marks"),
    };
    input.next_token();
    Ok(Property { path, value })
}

/// `server must some_id { "…" }`.
fn rule(input: &mut Tokens<'_>) -> Parsed<Rule> {
    let front = front(input)?;
    let (who, at) = choice::<Who>(input)?;
    Place::Rule.check(&front, at)?;
    let (strength, _) = choice::<Strength>(input)?;
    let level = match (strength, eat_word(input, Keyword::Not)) {
        (Strength::Must, None) => Level::Must,
        (Strength::Must, Some(_)) => Level::MustNot,
        (Strength::Should, None) => Level::Should,
        (Strength::Should, Some(_)) => Level::ShouldNot,
        (Strength::May, None) => Level::May,
        (may, Some(at)) => {
            let (must, not) = (Strength::Must, Keyword::Not);
            let message = format!("no rule says `{may} {not}`: write `{must} {not}`");
            return error(at, message);
        }
    };
    let id = name(input, Form::Lower, "the id of a rule")?;
    if id.value == Keyword::Not.word() {
        return error(id.span, format!("no rule can have the id `{}`", id.value));
    }
    expect(input, Symbol::OpenBrace)?;
    let text = text(input, "what to do, in quotation marks")?;
    if !peek(input).starts_line && matches!(peek(input).kind, TokenKind::Comment(_)) {
        return super::input::expected(input, "`}`");
    }
    let end = comments(input)?;
    expect(input, Symbol::CloseBrace)?;
    Ok(Rule {
        front,
        who,
        level,
        id,
        text,
        end,
    })
}

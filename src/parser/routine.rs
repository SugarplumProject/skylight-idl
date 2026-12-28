//! Routines (section 6 of the specification).

use super::attributes::{attributes, front, nothing_in_front};
use super::common::{block_word, common};
use super::fields::{Owner, field};
use super::input::{
    Form, Parsed, Tokens, choice, eat, eat_word, expect, expect_word, expected, integer,
    integer_from, name, peek, since,
};
use super::lists::{Kind, body, list};
use super::places::Place;
use crate::ast::{Answer, ErrorStatus, Front, Routine, RoutineBlock, Spanned};
use crate::lexer::Symbol;
use crate::words::{BlockWord, Keyword, PortName};

const BLOCKS: &[BlockWord] = &[
    BlockWord::Request,
    BlockWord::Reply,
    BlockWord::Errors,
    BlockWord::Facts,
    BlockWord::Rules,
    BlockWord::Unknowns,
];

/// `routine Name = 1 on session -> none { … }`.
pub(super) fn routine(input: &mut Tokens<'_>, front: Front) -> Parsed<Routine> {
    let at = expect_word(input, Keyword::Routine)?;
    Place::Routine.check(&front, at)?;
    let name = name(input, Form::Upper, "the name of a routine")?;
    expect(input, Symbol::Equals)?;
    let id = integer_from(input, 0, "the id of the routine")?;
    expect_word(input, Keyword::On)?;
    let mut ports = Vec::new();
    loop {
        let (value, span) = choice::<PortName>(input)?;
        ports.push(Spanned { value, span });
        if eat(input, Symbol::Comma).is_none() {
            break;
        }
    }
    let answer = match eat(input, Symbol::Arrow) {
        Some(_) => Some(answer(input)?),
        None => None,
    };
    let blocks = body(input, |input| Ok((block(input)?, Kind::Block)))?;
    Ok(Routine {
        front,
        name,
        id,
        ports,
        answer,
        blocks,
    })
}

/// `status` or `#[…] none` (R3).
fn answer(input: &mut Tokens<'_>) -> Parsed<Spanned<Answer>> {
    let at = peek(input).span;
    let front = Front {
        text: None,
        attributes: attributes(input)?,
    };
    let value = if eat_word(input, Keyword::Status).is_some() {
        nothing_in_front(&front, &format!("`{}`", Keyword::Status))?;
        Answer::Status
    } else if let Some(word) = eat_word(input, Keyword::None) {
        Place::NoReply.check(&front, word)?;
        Answer::None(front.attributes.evidence.map(|evidence| evidence.value))
    } else {
        return expected(
            input,
            &format!("`{}` or `{}`", Keyword::Status, Keyword::None),
        );
    };
    Ok(Spanned {
        value,
        span: since(input, at),
    })
}

fn block(input: &mut Tokens<'_>) -> Parsed<RoutineBlock> {
    let front = front(input)?;
    let (word, at) = block_word(input, "a routine", BLOCKS)?;
    let message_field = |input: &mut Tokens<'_>| field(input, Owner::Message);
    Ok(match word {
        BlockWord::Request | BlockWord::Reply | BlockWord::Errors => {
            nothing_in_front(&front, &format!("`{word}`"))?;
            match word {
                BlockWord::Request => RoutineBlock::Request(at, list(input, message_field)?),
                BlockWord::Reply => RoutineBlock::Reply(at, list(input, message_field)?),
                _ => RoutineBlock::Errors(at, list(input, error_status)?),
            }
        }
        _ => RoutineBlock::Common(at, common(input, word, &front, true)?),
    })
}

fn error_status(input: &mut Tokens<'_>) -> Parsed<ErrorStatus> {
    let front = front(input)?;
    let code = integer(input, "the number of an error")?;
    Place::Error.check(&front, code.span)?;
    Ok(ErrorStatus { front, code })
}

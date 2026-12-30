//! Types (section 7 of the specification).

use winnow::stream::Stream;

use super::a_kind;
use super::attributes::{apple_together, front};
use super::common::{block_word, common};
use super::fields::{Owner, field_behind};
use super::input::{
    Form, Parsed, Tokens, choice, eat, eat_word, error, expect, integer, integer_from, is_symbol,
    name, optional_name, peek, text, word,
};
use super::lists::{Kind, body, comment_before, second};
use super::places::Place;
use super::properties::properties;
use crate::ast::{Front, Lifetime, Name, Type, TypeMember, Value, ValueNumber, Wire, WireItem};
use crate::diagnostic::Diagnostic;
use crate::lexer::{Symbol, TokenKind, stop};
use crate::source::Span;
use crate::words::{BlockWord, GenericType, Keyword, LifetimeKey, NumberType, TypeKind, Word};

const BLOCKS: &[BlockWord] = &[
    BlockWord::Lifetime,
    BlockWord::Facts,
    BlockWord::Rules,
    BlockWord::Unknowns,
];

/// Those of a unit, which does not come and go.
const UNIT_BLOCKS: &[BlockWord] = &[BlockWord::Facts, BlockWord::Rules, BlockWord::Unknowns];

/// `kind Name<T>: wire { … }`.
pub(super) fn definition(input: &mut Tokens<'_>, front: Front, kind: TypeKind) -> Parsed<Type> {
    let at = choice::<TypeKind>(input)?.1;
    Place::Type.check(&front, at)?;
    apple_together(&front.attributes, at)?;
    let name = name(input, Form::Upper, "the name of a type")?;
    not_built_in(&name, "definition")?;
    let parameter = parameter(input, kind, &name)?;
    let without_wire = match kind {
        TypeKind::Struct => Some("it follows from the fields".to_owned()),
        TypeKind::Unit => Some(format!(
            "each use says its number, such as `{}<{}>`",
            name.value,
            NumberType::F32
        )),
        _ => None,
    };
    let wire = if let Some(why) = without_wire {
        if is_symbol(peek(input), Symbol::Colon) {
            let message = format!("a {kind} has no type behind its name: {why}");
            return error(peek(input).span, message);
        }
        None
    } else {
        expect(input, Symbol::Colon)?;
        Some(wire(input)?)
    };
    let members = body(input, |input| member(input, kind))?;
    Ok(Type {
        front,
        kind,
        name,
        parameter,
        wire,
        members,
    })
}

/// The name is not one of the types that are part of the language. `what` is what has the name.
fn not_built_in(name: &Name, what: &str) -> Parsed<()> {
    if GenericType::from_word(&name.value).is_none() {
        return Ok(());
    }
    let message = format!("no {what} can have the name `{}`", name.value);
    let error = Diagnostic::error(name.span, message);
    Err(stop(
        error.help("it is a type that is part of the language"),
    ))
}

/// `<T>` behind the name of a struct or a blob (Y9, Y10).
fn parameter(input: &mut Tokens<'_>, kind: TypeKind, of: &Name) -> Parsed<Option<Name>> {
    comment_before(input, Symbol::Less)?;
    let Some(open) = eat(input, Symbol::Less) else {
        return Ok(None);
    };
    if !matches!(kind, TypeKind::Struct | TypeKind::Blob) {
        let message = format!(
            "{} has no parameter: only a `{}` and a `{}` can have one",
            a_kind(kind),
            TypeKind::Struct,
            TypeKind::Blob
        );
        return error(open, message);
    }
    let parameter = name(input, Form::Upper, "the name of a parameter")?;
    not_built_in(&parameter, "parameter")?;
    if parameter.value == of.value {
        return error(parameter.span, "the parameter has the name of its type");
    }
    expect(input, Symbol::Greater)?;
    Ok(Some(parameter))
}

/// `u32`, `[u8; 16]` or `[i32]` (Y1).
fn wire(input: &mut Tokens<'_>) -> Parsed<Wire> {
    let item = |input: &mut Tokens<'_>| -> Parsed<WireItem> {
        let (word, span) = word(input, "what is on the wire")?;
        let other = || {
            WireItem::Other(Name {
                value: word.to_owned(),
                span,
            })
        };
        Ok(NumberType::from_word(word).map_or_else(other, WireItem::Number))
    };
    if eat(input, Symbol::OpenBracket).is_none() {
        return Ok(Wire::One(item(input)?));
    }
    let item = item(input)?;
    let wire = if eat(input, Symbol::Semicolon).is_some() {
        Wire::Times(item, integer_from(input, 1, "how many there are")?)
    } else {
        Wire::List(item)
    };
    expect(input, Symbol::CloseBracket)?;
    Ok(wire)
}

/// A field, a value or a block.
fn member(input: &mut Tokens<'_>, kind: TypeKind) -> Parsed<(TypeMember, Kind)> {
    let front = front(input)?;
    // A field can have the name of a block, so the brace decides (L12).
    let is_block = matches!(peek(input).kind, TokenKind::Word(word) if BlockWord::from_word(word).is_some())
        && second(input).is_some_and(|token| is_symbol(token, Symbol::OpenBrace));
    if is_block || matches!(kind, TypeKind::Blob | TypeKind::Unit) {
        let blocks = match kind {
            TypeKind::Unit => UNIT_BLOCKS,
            _ => BLOCKS,
        };
        let (word, at) = block_word(input, &a_kind(kind), blocks)?;
        let block = if word == BlockWord::Lifetime {
            TypeMember::Lifetime(at, lifetime(input, front, at)?)
        } else {
            TypeMember::Common(at, common(input, word, &front, false)?)
        };
        return Ok((block, Kind::Block));
    }
    let declaration = if kind == TypeKind::Struct {
        TypeMember::Field(field_behind(input, Owner::Struct, front)?)
    } else if let Some(at) = eat_word(input, Keyword::Others) {
        Place::Others.check(&front, at)?;
        TypeMember::Others(at, front)
    } else {
        TypeMember::Value(value(input, front, kind == TypeKind::Flags)?)
    };
    Ok((declaration, Kind::Declaration))
}

/// `NAME = 2`, `NAME = "…"` or `NAME = 1 << 11` (Y3, Y4).
fn value(input: &mut Tokens<'_>, front: Front, is_flags: bool) -> Parsed<Value> {
    let at = peek(input).span;
    let name = optional_name(input, Form::Caps, "the name of a value")?;
    Place::Value.check(&front, at)?;
    expect(input, Symbol::Equals)?;
    let number = number(input, is_flags)?;
    Ok(Value {
        front,
        name,
        number,
    })
}

fn number(input: &mut Tokens<'_>, is_flags: bool) -> Parsed<ValueNumber> {
    let token = peek(input);
    if matches!(token.kind, TokenKind::Text(_)) {
        if is_flags {
            return error(
                token.span,
                "a bit is written `1 << 0`, with the number of the bit",
            );
        }
        return Ok(ValueNumber::Text(text(input, "a value")?));
    }
    let what = if is_flags {
        "a bit"
    } else {
        "a number or a text"
    };
    let number = integer(input, what)?;
    comment_before(input, Symbol::Shift)?;
    let shift = peek(input);
    if !is_symbol(shift, Symbol::Shift) {
        if is_flags {
            let message = format!("a bit is written `1 << {}`", number.spelling);
            return error(number.span, message);
        }
        return Ok(ValueNumber::Integer(number));
    }
    if !is_flags {
        return error(shift.span, format!("only `{}` have bits", TypeKind::Flags));
    }
    input.next_token();
    let bit = integer(input, "the number of a bit")?;
    if number.spelling != "1" {
        return error(
            number.span,
            format!("a bit is written `1 << {}`", bit.spelling),
        );
    }
    if !(0..64).contains(&bit.value) {
        return error(bit.span, "a bit is from 0 to 63");
    }
    Ok(ValueNumber::Bit(bit))
}

/// `{ made_by: "…" }` (Y7), behind the word at `at`.
fn lifetime(input: &mut Tokens<'_>, front: Front, at: Span) -> Parsed<Lifetime> {
    Place::Lifetime.check(&front, at)?;
    let properties = properties(input, |input, name| {
        let Some(key) = LifetimeKey::from_word(&name.value) else {
            return error(
                name.span,
                no_property(BlockWord::Lifetime, &name.value, &LifetimeKey::choice()),
            );
        };
        let text = text(input, "a text in quotation marks")?;
        Ok((key, text))
    })?;
    let needed = LifetimeKey::MadeBy;
    if !properties.iter().any(|(key, _)| *key == needed) {
        return error(at, format!("a {} needs `{needed}`", BlockWord::Lifetime));
    }
    Ok(Lifetime { front, properties })
}

/// The message for a name that a block does not have.
pub(super) fn no_property(block: BlockWord, name: &str, all: &str) -> String {
    format!("a {block} has no `{name}`: it can have {all}")
}

//! Fields and their types (sections 5, 6 and 8 of the specification).

use winnow::stream::Stream;

use super::attributes::front;
use super::input::{
    Form, Parsed, Tokens, choice, eat, eat_word, error, expect, expected, integer, integer_from,
    is_symbol, is_word, name, optional_name, peek, since, text, word,
};
use super::lists::{comment_before, list};
use super::places::Place;
use crate::ast::{
    Argument, Element, Field, FieldType, FieldValue, Front, Name, PortKind, Shape, TypeName,
};
use crate::diagnostic::Diagnostic;
use crate::lexer::{Symbol, TokenKind, stop};
use crate::source::Span;
use crate::words::{
    AttributeWord, BlockWord, GenericType, NumberType, PlainType, Right, TypeKind, Word, any_of,
};

/// How many types can stand in each other, as in `Rect<Points<f32>>`. No definition needs more.
const DEEPEST: usize = 8;

/// Where a field is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Owner {
    Message,
    Struct,
    Layout,
}

/// A field with what stands in front of it.
pub(super) fn field(input: &mut Tokens<'_>, owner: Owner) -> Parsed<Field> {
    let front = front(input)?;
    field_behind(input, owner, front)
}

/// `name: type`, and in a layout `name: type = key { values }`.
pub(super) fn field_behind(input: &mut Tokens<'_>, owner: Owner, front: Front) -> Parsed<Field> {
    let at = peek(input).span;
    let name = optional_name(input, Form::Lower, "the name of a field")?;
    let place = match owner {
        Owner::Message => Place::MessageField,
        Owner::Struct => Place::StructField,
        Owner::Layout => Place::LayoutField,
    };
    place.check(&front, at)?;

    let is_layout = owner == Owner::Layout;
    let mut type_at = at;
    let ty = if eat(input, Symbol::Colon).is_some() {
        type_at = peek(input).span;
        let ty = field_type(input)?;
        type_at = since(input, type_at);
        can_stand(&ty, owner, type_at)?;
        Some(ty)
    } else if is_layout {
        None
    } else {
        return expected(input, "`:` and a type");
    };

    let mut field = Field {
        front,
        name,
        ty,
        key: None,
        values: None,
    };
    let next = peek(input);
    if !is_layout {
        let only = |what| format!("only the field of a {} has {what}", BlockWord::Layout);
        return match next.kind {
            TokenKind::Symbol(Symbol::Equals) => error(next.span, only("a key")),
            TokenKind::Symbol(Symbol::OpenBrace) => error(next.span, only("values")),
            _ => Ok(field),
        };
    }
    if eat(input, Symbol::Equals).is_some() {
        field.key = Some(integer(input, "the key of the field")?);
    }
    let values_at = peek(input).span;
    comment_before(input, Symbol::OpenBrace)?;
    if is_symbol(peek(input), Symbol::OpenBrace) {
        field.values = Some(list(input, field_value)?);
    }
    let has_place = field.key.is_some() || field.front.attributes.has(AttributeWord::Bits);
    let is_over = [Symbol::Comma, Symbol::CloseBrace].map(|end| is_symbol(peek(input), end));
    if field.ty.is_none() && !has_place && !is_over.contains(&true) {
        return expected(input, "`:` and a type, or `=` and a key");
    }
    check_layout_field(&field, at, type_at, values_at)?;
    Ok(field)
}

/// What only the parts of a layout's field together can break (M3, M4).
fn check_layout_field(field: &Field, name: Span, ty: Span, values: Span) -> Parsed<()> {
    let attributes = &field.front.attributes;
    let (offset, bits) = (AttributeWord::Offset, AttributeWord::Bits);
    if let (Some(bits_at), Some(_)) = (attributes.get(bits), &field.ty) {
        let error = Diagnostic::error(ty, format!("a field with `{bits}` has no type"));
        return Err(stop(error.also(bits_at.span, format!("`{bits}` is here"))));
    }
    if field.ty.is_none() && field.key.is_none() && !attributes.has(bits) {
        return error(name, format!("a field needs a type, a key or `{bits}(…)`"));
    }
    let mut places: Vec<Span> = [offset, bits]
        .iter()
        .filter_map(|word| attributes.get(*word).map(|each| each.span))
        .chain(field.key.iter().map(|key| key.span))
        .collect();
    places.sort();
    if let [first, second, ..] = places[..] {
        let message = format!("a field has only one of a key, `{offset}` and `{bits}`");
        let error = Diagnostic::error(second, message);
        return Err(stop(error.also(first, "the first one")));
    }
    if field.values.is_some() {
        let unknown = AttributeWord::Unknown;
        let own = field.front.text.as_ref().map(|text| text.span);
        let own = own.or_else(|| attributes.get(unknown).map(|each| each.span));
        if let Some(own) = own {
            let message =
                format!("a field has a `///` text or `{unknown}`, or values, and not both");
            let error = Diagnostic::error(own, message);
            return Err(stop(error.also(values, "the values are here")));
        }
    }
    Ok(())
}

/// A number that a field can have.
fn field_value(input: &mut Tokens<'_>) -> Parsed<FieldValue> {
    let front = front(input)?;
    let number = integer(input, "a number that the field can have")?;
    Place::FieldValue.check(&front, number.span)?;
    Ok(FieldValue { front, number })
}

fn field_type(input: &mut Tokens<'_>) -> Parsed<FieldType> {
    let token = peek(input);
    let generic = match token.kind {
        TokenKind::Word(word) => GenericType::from_word(word),
        _ => None,
    };
    let kind = match generic {
        None | Some(GenericType::Be | GenericType::Bool) => return shape(input),
        Some(kind) => kind,
    };
    input.next_token();
    open_angle(input, kind, token.span)?;
    let port = |kind, input: &mut Tokens<'_>| {
        let right = choice::<Right>(input)?.0;
        Ok(FieldType::Port { kind, right })
    };
    let ty = match kind {
        GenericType::Memory | GenericType::Be | GenericType::Bool => memory(input)?,
        GenericType::SizeOf => FieldType::SizeOf(name(input, Form::Lower, "the name of a field")?),
        GenericType::CountOf => {
            FieldType::CountOf(name(input, Form::Lower, "the name of a field")?)
        }
        GenericType::Port => port(PortKind::Port, input)?,
        GenericType::MemoryEntry => port(PortKind::MemoryEntry, input)?,
        GenericType::Semaphore => port(PortKind::Semaphore, input)?,
    };
    expect(input, Symbol::Greater)?;
    Ok(ty)
}

fn open_angle(input: &mut Tokens<'_>, kind: GenericType, at: Span) -> Parsed<()> {
    if is_symbol(peek(input), Symbol::Less) {
        input.next_token();
        return Ok(());
    }
    if matches!(
        peek(input).kind,
        TokenKind::Comment(_) | TokenKind::Invalid(_)
    ) {
        return expected(input, "`<`");
    }
    error(at, format!("`{kind}` needs a `<…>` behind it"))
}

/// What is in out-of-line memory (T4).
fn memory(input: &mut Tokens<'_>) -> Parsed<FieldType> {
    let at = peek(input).span;
    let found = shape(input)?;
    let is_wrong = match &found {
        FieldType::Inline(Shape::One(element)) => {
            element.big_endian || matches!(element.name, TypeName::Plain(PlainType::Str))
        }
        FieldType::Inline(Shape::List(element)) => element.big_endian,
        _ => true,
    };
    match found {
        FieldType::Inline(shape) if !is_wrong => Ok(FieldType::Memory(shape)),
        _ => error(
            since(input, at),
            format!(
                "`{}` holds a number, a name, `{}` or a list of numbers or names",
                GenericType::Memory,
                PlainType::Bytes
            ),
        ),
    }
}

/// `T`, `[T]`, `[T; 6]` or `["…"]`.
fn shape(input: &mut Tokens<'_>) -> Parsed<FieldType> {
    if eat(input, Symbol::OpenBracket).is_none() {
        return Ok(FieldType::Inline(Shape::One(element(input)?)));
    }
    if matches!(peek(input).kind, TokenKind::Text(_)) {
        let title = text(input, "a title")?;
        expect(input, Symbol::CloseBracket)?;
        return Ok(FieldType::Layout(title));
    }
    let at = peek(input).span;
    let element = element(input)?;
    if let TypeName::Plain(word) = element.name {
        return error(
            at,
            format!("a list has numbers or names in it, and no `{word}`"),
        );
    }
    let shape = if eat(input, Symbol::Semicolon).is_some() {
        Shape::Times(element, integer_from(input, 1, "how many there are")?)
    } else {
        Shape::List(element)
    };
    expect(input, Symbol::CloseBracket)?;
    Ok(FieldType::Inline(shape))
}

/// `T` or `Be<T>`.
fn element(input: &mut Tokens<'_>) -> Parsed<Element> {
    let token = peek(input);
    let big_endian = is_word(token, GenericType::Be);
    if big_endian {
        input.next_token();
        open_angle(input, GenericType::Be, token.span)?;
    }
    let at = peek(input).span;
    let name = type_name(input, 1)?;
    if big_endian {
        if let TypeName::Plain(word) = name {
            return error(
                at,
                format!("`{}` holds a number, and no `{word}`", GenericType::Be),
            );
        }
        expect(input, Symbol::Greater)?;
    }
    Ok(Element { name, big_endian })
}

/// A type with its argument (T5 to T7). `depth` is 1 for one that is in no other type.
fn type_name(input: &mut Tokens<'_>, depth: usize) -> Parsed<TypeName> {
    /// The `u8` or `u32` of a `Bool`.
    fn bool_number(input: &mut Tokens<'_>) -> Parsed<NumberType> {
        let numbers = [NumberType::U8, NumberType::U32];
        for number in numbers {
            if eat_word(input, number).is_some() {
                return Ok(number);
            }
        }
        expected(input, &any_of(numbers.map(|number| format!("`{number}`"))))
    }

    fn argument(input: &mut Tokens<'_>, depth: usize) -> Parsed<Argument> {
        let at = peek(input).span;
        if depth > DEEPEST {
            return error(at, format!("more than {DEEPEST} types are in each other"));
        }
        let ty = type_name(input, depth)?;
        if let TypeName::Plain(word) = ty {
            let message = format!("the argument of a type is a number or a name, and no `{word}`");
            return error(at, message);
        }
        let span = since(input, at);
        Ok(Argument { ty, span })
    }

    let (word, span) = word(input, "a type")?;
    if let Some(number) = NumberType::from_word(word) {
        return Ok(TypeName::Number(number));
    }
    if let Some(plain) = PlainType::from_word(word) {
        return Ok(TypeName::Plain(plain));
    }
    let generic = GenericType::from_word(word);
    if generic == Some(GenericType::Bool) {
        open_angle(input, GenericType::Bool, span)?;
        let number = bool_number(input)?;
        expect(input, Symbol::Greater)?;
        return Ok(TypeName::Bool(number));
    }
    if generic.is_some() {
        return error(span, format!("`{word}<…>` can't stand in another type"));
    }
    if Form::Upper.fits(word) {
        let name = Name {
            value: word.to_owned(),
            span,
        };
        comment_before(input, Symbol::Less)?;
        if eat(input, Symbol::Less).is_none() {
            return Ok(TypeName::Named(name));
        }
        let argument = argument(input, depth + 1)?;
        expect(input, Symbol::Greater)?;
        return Ok(TypeName::With(name, Box::new(argument)));
    }
    let why = if word.starts_with(|first: char| first.is_ascii_uppercase()) {
        "the name of a type has only letters and digits"
    } else {
        "the name of a type starts with a capital letter"
    };
    let numbers = NumberType::choice();
    let error = Diagnostic::error(span, format!("no type `{word}`: {why}"));
    Err(stop(error.help(format!("a number is {numbers}"))))
}

/// Which types can stand in which fields (T4).
fn can_stand(ty: &FieldType, owner: Owner, at: Span) -> Parsed<()> {
    let (written, owners): (String, &[Owner]) = match ty {
        FieldType::Inline(
            Shape::One(element) | Shape::Times(element, _) | Shape::List(element),
        ) if element.big_endian => (format!("`{}<…>`", GenericType::Be), &[Owner::Layout]),
        FieldType::Inline(Shape::One(element)) => match element.name {
            TypeName::Plain(word @ PlainType::Str) => (format!("`{word}`"), &[Owner::Message]),
            TypeName::Plain(word @ PlainType::Bytes) => {
                (format!("`{word}`"), &[Owner::Message, Owner::Layout])
            }
            TypeName::Number(_) | TypeName::Bool(_) | TypeName::Named(_) | TypeName::With(..) => {
                return Ok(());
            }
        },
        FieldType::Inline(Shape::Times(..)) => return Ok(()),
        FieldType::Inline(Shape::List(_)) => {
            ("a list `[…]`".to_owned(), &[Owner::Message, Owner::Layout])
        }
        FieldType::SizeOf(_) => (
            format!("`{}<…>`", GenericType::SizeOf),
            &[Owner::Message, Owner::Layout],
        ),
        FieldType::CountOf(_) => (format!("`{}<…>`", GenericType::CountOf), &[Owner::Message]),
        FieldType::Memory(_) => (format!("`{}<…>`", GenericType::Memory), &[Owner::Message]),
        FieldType::Port { .. } => ("a port".to_owned(), &[Owner::Message]),
        FieldType::Layout(_) => ("`[\"…\"]`".to_owned(), &[Owner::Layout]),
    };
    if owners.contains(&owner) {
        return Ok(());
    }
    let owner = match owner {
        Owner::Message => "a message".to_owned(),
        Owner::Struct => format!("a {}", TypeKind::Struct),
        Owner::Layout => format!("a {}", BlockWord::Layout),
    };
    error(at, format!("{written} can't stand in {owner}"))
}

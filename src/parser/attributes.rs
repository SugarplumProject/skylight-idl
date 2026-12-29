//! The text and the attributes in front of a declaration (section 4 of the specification).

use super::input::{
    Parsed, Tokens, choice, eat, eat_word, error, expect, expected, integer, integer_from, peek,
    since, text, word,
};
use crate::ast::{Attribute, Attributes, Bits, Front, Integer, NoneValue, Spanned, Text};
use crate::diagnostic::Diagnostic;
use crate::lexer::{Symbol, TokenKind, stop};
use crate::source::Span;
use crate::words::{AttributeWord, Evidence, Limit, NameSource, Word};
use winnow::stream::Stream;

/// The words for a boolean that somebody may write.
const TRUE: &str = "true";
const FALSE: &str = "false";

/// The attributes of which a field has only one: each says something else about what is known.
const EXCLUSIVE: [AttributeWord; 3] = [
    AttributeWord::Unknown,
    AttributeWord::Ignored,
    AttributeWord::Plain,
];

/// `/// …` and `#[…]`, as many as there are.
pub(super) fn front(input: &mut Tokens<'_>) -> Parsed<Front> {
    /// The lines of one text (L6).
    fn doc(input: &mut Tokens<'_>) -> Parsed<Option<Text>> {
        let mut all: Option<Text> = None;
        while let TokenKind::Doc(line) = &peek(input).kind {
            match &mut all {
                None => all = Some(line.clone()),
                Some(_) if peek(input).empty_line => {
                    return error(line.span, "a text has no empty line");
                }
                Some(text) => {
                    text.value.push(' ');
                    text.value.push_str(&line.value);
                    text.span = text.span.to(line.span);
                }
            }
            input.next_token();
        }
        Ok(all)
    }

    let text = doc(input)?;
    let attributes = attributes(input)?;
    if let TokenKind::Doc(text) = &peek(input).kind
        && attributes.first.is_some()
    {
        return error(text.span, "the `///` text comes before the attributes");
    }
    Ok(Front { text, attributes })
}

/// Nothing may stand in front of `what`.
pub(super) fn nothing_in_front(front: &Front, what: &str) -> Parsed<()> {
    if let Some(text) = &front.text {
        return error(text.span, format!("{what} has no `///` text"));
    }
    if let Some(first) = front.attributes.first {
        return error(first, format!("{what} has no attributes"));
    }
    Ok(())
}

/// `#[…]`, as many as there are (A1).
pub(super) fn attributes(input: &mut Tokens<'_>) -> Parsed<Attributes> {
    let mut all = Attributes::default();
    while let Some(open) = eat(input, Symbol::OpenAttribute) {
        loop {
            attribute(input, &mut all)?;
            let has_comma = eat(input, Symbol::Comma).is_some();
            if eat(input, Symbol::CloseBracket).is_some() {
                break;
            }
            if !has_comma {
                return expected(input, "`,` or `]`");
            }
        }
        let span = since(input, open);
        all.first.get_or_insert(span);
    }
    Ok(all)
}

/// The evidence or another attribute (A2 to A4).
fn attribute(input: &mut Tokens<'_>, all: &mut Attributes) -> Parsed<()> {
    let (name, at) = word(input, "an attribute")?;
    if let Some(evidence) = Evidence::from_word(name) {
        if let Some(first) = &all.evidence {
            let message = "there is one evidence for each declaration";
            let error = Diagnostic::error(at, message).also(first.span, "the first one");
            return Err(stop(error));
        }
        if !all.others.is_empty() {
            return error(
                at,
                format!("the evidence comes first: write `#[{name}, …]`"),
            );
        }
        all.evidence = Some(Spanned {
            value: evidence,
            span: at,
        });
        return Ok(());
    }
    let Some(word) = AttributeWord::from_word(name) else {
        return error(at, format!("no attribute `{name}`"));
    };
    let value = argument(input, word)?;
    let span = since(input, at);
    if let Some(first) = all.get(word) {
        let error = Diagnostic::twice(format_args!("`{word}`"), first.span, at);
        return Err(stop(error));
    }
    let mut exclusive = EXCLUSIVE.into_iter();
    if EXCLUSIVE.contains(&word)
        && let Some(first) = exclusive.find_map(|other| all.get(other))
    {
        let message = format!("`{}` and `{word}` exclude each other", first.value.word());
        let error = Diagnostic::error(at, message).also(first.span, "the first one");
        return Err(stop(error));
    }
    all.others.push(Spanned { value, span });
    Ok(())
}

/// What follows the word.
fn argument(input: &mut Tokens<'_>, word: AttributeWord) -> Parsed<Attribute> {
    /// An attribute without a value (A4).
    fn flag(input: &mut Tokens<'_>, word: AttributeWord, value: Attribute) -> Parsed<Attribute> {
        if eat(input, Symbol::Equals).is_some() {
            let at = peek(input).span;
            return if is_plain_word(input, FALSE) {
                error(at, format!("leave `{word}` out"))
            } else if is_plain_word(input, TRUE) {
                error(at, format!("write `{word}` alone"))
            } else {
                error(at, format!("`{word}` has no value"))
            };
        }
        Ok(value)
    }

    /// An attribute that can be `= false` (A4).
    fn switch(input: &mut Tokens<'_>, word: AttributeWord) -> Parsed<bool> {
        if eat(input, Symbol::Equals).is_none() {
            return Ok(true);
        }
        if is_plain_word(input, TRUE) {
            return error(peek(input).span, format!("write `{word}` alone"));
        }
        if !is_plain_word(input, FALSE) {
            return expected(input, "`false`");
        }
        input.next_token();
        Ok(false)
    }

    fn is_plain_word(input: &Tokens<'_>, word: &str) -> bool {
        matches!(peek(input).kind, TokenKind::Word(found) if found == word)
    }

    fn number(input: &mut Tokens<'_>, word: AttributeWord) -> Parsed<Integer> {
        expect(input, Symbol::Equals)?;
        integer_from(input, 0, &format!("an integer for `{word}`"))
    }

    fn quoted(input: &mut Tokens<'_>, word: AttributeWord) -> Parsed<Text> {
        expect(input, Symbol::Equals)?;
        text(input, &format!("a text for `{word}` in quotation marks"))
    }

    /// `= -1`, `= min` or `= max`.
    fn none_value(input: &mut Tokens<'_>) -> Parsed<NoneValue> {
        expect(input, Symbol::Equals)?;
        for limit in Limit::ALL {
            if eat_word(input, *limit).is_some() {
                return Ok(NoneValue::Limit(*limit));
            }
        }
        let what = format!("an integer, `{}` or `{}`", Limit::Min, Limit::Max);
        integer(input, &what).map(NoneValue::Integer)
    }

    Ok(match word {
        AttributeWord::Unknown => flag(input, word, Attribute::Unknown)?,
        AttributeWord::Ignored => flag(input, word, Attribute::Ignored)?,
        AttributeWord::Plain => flag(input, word, Attribute::Plain)?,
        AttributeWord::InRecordings => flag(input, word, Attribute::InRecordings)?,
        AttributeWord::OurSize => flag(input, word, Attribute::OurSize)?,
        AttributeWord::Folded => flag(input, word, Attribute::Folded)?,
        AttributeWord::Hex => Attribute::Hex(switch(input, word)?),
        AttributeWord::Tally => Attribute::Tally(switch(input, word)?),
        AttributeWord::Max => Attribute::Max(number(input, word)?),
        AttributeWord::None => Attribute::None(none_value(input)?),
        AttributeWord::Offset => Attribute::Offset(number(input, word)?),
        AttributeWord::Bits => {
            expect(input, Symbol::OpenParenthesis)?;
            let first = integer_from(input, 0, "the first bit")?;
            expect(input, Symbol::Range)?;
            let last = integer_from(input, 0, "the last bit")?;
            expect(input, Symbol::CloseParenthesis)?;
            Attribute::Bits(Bits { first, last })
        }
        AttributeWord::Source => {
            expect(input, Symbol::Equals)?;
            Attribute::Source(choice::<NameSource>(input)?.0)
        }
        AttributeWord::Apple => Attribute::Apple(quoted(input, word)?),
        AttributeWord::FoundIn => Attribute::FoundIn(quoted(input, word)?),
        AttributeWord::Client => Attribute::Client(quoted(input, word)?),
        AttributeWord::Events => Attribute::Events(quoted(input, word)?),
        AttributeWord::Seen => Attribute::Seen(quoted(input, word)?),
        AttributeWord::Note => Attribute::Note(quoted(input, word)?),
    })
}

/// The three attributes about Apple's name for a type come together (A4).
pub(super) fn apple_together(attributes: &Attributes, declaration: Span) -> Parsed<()> {
    let words = [
        AttributeWord::Apple,
        AttributeWord::Source,
        AttributeWord::FoundIn,
    ];
    let first = words.iter().find_map(|word| attributes.get(*word));
    let missing = words.iter().find(|word| !attributes.has(**word));
    let (Some(first), Some(missing)) = (first, missing) else {
        return Ok(());
    };
    let [apple, source, found_in] = words;
    let message = format!("no `{missing}`: `{apple}`, `{source}` and `{found_in}` come together");
    let error = Diagnostic::error(declaration, message);
    Err(stop(error.also(
        first.span,
        format!("`{}` is here", first.value.word()),
    )))
}

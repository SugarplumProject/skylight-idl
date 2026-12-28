//! Texts (L6 to L9).

use winnow::combinator::{alt, delimited, opt, repeat};
use winnow::error::ErrMode;
use winnow::prelude::*;
use winnow::stream::Location;
use winnow::token::{any, take_till};

use super::{Characters, Failure, Lexed, stop};
use crate::ast::Text;
use crate::diagnostic::Diagnostic;
use crate::source::{Source, Span};

const BLANK: [char; 2] = [' ', '\t'];

/// `"…"`, which can go over several lines.
pub(super) fn quoted(input: &mut Characters<'_>) -> Lexed<Text> {
    let source = input.state;
    let start = input.current_token_start();
    let rest: &str = input.input.as_ref();
    let escape = ('\\', any).void();
    let plain = take_till(1.., ['"', '\\']).void();
    let inside = repeat::<_, _, (), _, _>(0.., alt((plain, escape))).take();
    let Some(raw) = opt(delimited('"', inside, '"')).parse_next(input)? else {
        let span = Span::new(start, start + rest.len());
        return Err(stop(open_text(source, &rest[1..], span)));
    };
    let span = Span::new(start, start + raw.len() + 2);
    read(source, raw, span)
}

/// The message for a text that has no end (E5).
fn open_text(source: &Source, raw: &str, span: Span) -> Diagnostic {
    let message = match empty_line(raw) {
        Some(at) => {
            let line = source.position(span.start + 1 + at).line;
            format!("this text has no closing `\"` before the empty line {line}")
        }
        None => "this text has no closing `\"`".to_owned(),
    };
    Diagnostic::error(span, message)
}

/// Where the first empty line starts.
fn empty_line(raw: &str) -> Option<usize> {
    let mut at = 0;
    for (index, line) in raw.split('\n').enumerate() {
        // The first piece is behind the quotation mark, and the last one is not a whole line.
        let whole = index > 0 && at + line.len() < raw.len();
        if whole && line.trim_matches([' ', '\t', '\r']).is_empty() {
            return Some(at);
        }
        at += line.len() + 1;
    }
    None
}

/// What stands between the quotation marks, as one line and without escapes.
fn read(source: &Source, raw: &str, span: Span) -> Lexed<Text> {
    fn unescape(piece: &str, start: usize, value: &mut String) -> Lexed<()> {
        let mut characters = piece.char_indices();
        while let Some((at, character)) = characters.next() {
            if character != '\\' {
                value.push(character);
                continue;
            }
            match characters.next() {
                Some((_, escaped @ ('"' | '\\'))) => value.push(escaped),
                other => {
                    let length = other.map_or(1, |(_, escaped)| 1 + escaped.len_utf8());
                    let span = Span::new(start + at, start + at + length);
                    let error =
                        Diagnostic::error(span, "a backslash is only for `\\\"` and `\\\\`");
                    return Err(stop(error.help("write `\\\\` for a backslash")));
                }
            }
        }
        Ok(())
    }

    let error = |message: &str| Err(stop(Diagnostic::error(span, message)));
    if empty_line(raw).is_some() {
        return Err(stop(open_text(source, raw, span)));
    }
    if raw.is_empty() {
        return error("a text is never empty");
    }
    if raw.ends_with([' ', '\t', '\n']) {
        return error("this text ends with a space: is its closing `\"` missing?");
    }
    if raw.starts_with([' ', '\t', '\n']) || raw.starts_with("\r\n") {
        return error("a text has no space at its start");
    }

    let mut value = String::with_capacity(raw.len());
    let mut at = span.start + 1;
    for (index, line) in raw.split('\n').enumerate() {
        let mut piece = line;
        if index > 0 {
            value.push(' ');
            piece = piece.trim_start_matches(BLANK);
        }
        let start = at + line.len() - piece.len();
        let has_break = at + line.len() < span.end - 1;
        if has_break {
            piece = piece.strip_suffix('\r').unwrap_or(piece);
            piece = piece.trim_end_matches(BLANK);
        }
        no_control(piece, start)?;
        one_space(piece, start)?;
        unescape(piece, start, &mut value)?;
        at += line.len() + 1;
    }
    Ok(Text { value, span })
}

/// One line with `///`. `rest` is what follows the slashes.
pub(super) fn line(rest: &str, span: Span) -> Lexed<Text> {
    let value = rest.trim_matches(BLANK);
    if value.is_empty() {
        return Err(stop(Diagnostic::error(span, "a `///` line needs a text")));
    }
    let start = span.end - rest.trim_start_matches(BLANK).len();
    one_space(value, start)?;
    Ok(Text {
        value: value.to_owned(),
        span: Span::new(span.start, start + value.len()),
    })
}

/// No tab, and no two spaces in a row.
fn one_space(piece: &str, start: usize) -> Lexed<()> {
    let error = |at: usize, length, message: &str| {
        let span = Span::new(start + at, start + at + length);
        Err(stop(Diagnostic::error(span, message)))
    };
    if let Some(at) = piece.find('\t') {
        return error(at, 1, "a text has no tab");
    }
    if let Some(at) = piece.find("  ") {
        let length = piece[at..].len() - piece[at..].trim_start_matches(' ').len();
        return error(at, length, "a text has no two spaces in a row");
    }
    Ok(())
}

/// No control character other than a tab (L1).
pub(super) fn no_control(piece: &str, start: usize) -> Lexed<()> {
    let found = piece
        .char_indices()
        .find(|(_, character)| character.is_control() && *character != '\t');
    found.map_or(Ok(()), |(at, character)| {
        Err(control(character, start + at))
    })
}

pub(super) fn control(character: char, start: usize) -> ErrMode<Failure> {
    let code = u32::from(character);
    stop(Diagnostic::error(
        Span::new(start, start + character.len_utf8()),
        format!("a control character (U+{code:04X}) can't stand here"),
    ))
}

#[cfg(test)]
mod tests {
    use super::super::{TokenKind, tokens};
    use super::*;

    /// The value of the first token, or the place and the message of its error.
    fn first(text: &str) -> Result<String, String> {
        let source = Source::new("x", text);
        match &tokens(&source)[0].kind {
            TokenKind::Text(text) | TokenKind::Doc(text) => Ok(text.value.clone()),
            TokenKind::Invalid(error) => {
                let place = source.position(error.primary.span.start);
                Err(format!("{}:{}: {error}", place.line, place.column))
            }
            other => panic!("{other:?}"),
        }
    }

    fn error(text: &str) -> String {
        first(text).unwrap_err()
    }

    #[test]
    fn l6_a_line_with_slashes() {
        assert_eq!(first("///a \"b\\n\" \t\n").as_deref(), Ok("a \"b\\n\""));
        assert_eq!(first("///   a").as_deref(), Ok("a"));
        for empty in ["///", "///  \t", "///\r\n"] {
            assert_eq!(error(empty), "1:1: a `///` line needs a text");
        }
        assert_eq!(error("/// a  b"), "1:6: a text has no two spaces in a row");
        assert_eq!(error("/// a\tb"), "1:6: a text has no tab");
    }

    #[test]
    fn l7_escapes() {
        assert_eq!(first(r#""a \"b\" \\n""#).as_deref(), Ok(r#"a "b" \n"#));
        assert_eq!(first(r#""\\""#).as_deref(), Ok("\\"));
        assert_eq!(
            error(r#""ab \n""#),
            r#"1:5: a backslash is only for `\"` and `\\`"#
        );
        assert!(error("\"a\\\n b\"").starts_with("1:3: a backslash"));
    }

    #[test]
    fn l8_a_line_break_is_one_space() {
        assert_eq!(first("\"a \t\r\n\t b\n c\"").as_deref(), Ok("a b c"));
    }

    #[test]
    fn l9_what_a_text_can_not_have() {
        assert_eq!(error("\"\""), "1:1: a text is never empty");
        for start in ["\" a\"", "\"\n a\"", "\"\r\na\""] {
            assert_eq!(error(start), "1:1: a text has no space at its start");
        }
        for open in ["\"a \"", "\"a\n\"", "\"a\n  \""] {
            assert_eq!(
                error(open),
                "1:1: this text ends with a space: is its closing `\"` missing?"
            );
        }
        assert_eq!(
            error("\"a\n b  c\""),
            "2:3: a text has no two spaces in a row"
        );
        assert_eq!(error("\"a\tb\""), "1:3: a text has no tab");
    }

    #[test]
    fn e5_a_text_without_an_end() {
        for text in ["\"a", "\"", "\"a\\"] {
            assert_eq!(error(text), "1:1: this text has no closing `\"`");
        }
        for text in ["\"a\n\n b\"", "\"a\r\n \t\r\n b\"", "\"a\n\n"] {
            assert_eq!(
                error(text),
                "1:1: this text has no closing `\"` before the empty line 2"
            );
        }
    }
}

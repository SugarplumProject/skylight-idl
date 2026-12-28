//! Cuts a file into words, numbers, texts, symbols and comments (section 2 of the specification).

mod number;
mod text;
mod token;

use winnow::ascii::digit1;
use winnow::combinator::{alt, opt, peek, repeat};
use winnow::error::{ErrMode, ParserError};
use winnow::prelude::*;
use winnow::stream::{LocatingSlice, Location, Stateful, Stream};
use winnow::token::{any, take_till, take_while};

use crate::diagnostic::Diagnostic;
use crate::source::{Source, Span};

pub(crate) use token::{Symbol, Token, TokenKind};

/// Why a parser stopped. A parser that found something wrong has a diagnostic, and one that was only tried has none.
#[derive(Clone, Debug, Default)]
pub(crate) struct Failure(pub(crate) Option<Box<Diagnostic>>);

impl<I: Stream> ParserError<I> for Failure {
    type Inner = Self;

    fn from_input(_: &I) -> Self {
        Self(None)
    }

    fn into_inner(self) -> Result<Self::Inner, Self> {
        Ok(self)
    }
}

/// An error that no other parser can get around.
pub(crate) fn stop(diagnostic: Diagnostic) -> ErrMode<Failure> {
    ErrMode::Cut(Failure(Some(Box::new(diagnostic))))
}

/// The diagnostic of a parser that stopped. `else_at` is the place if it has none, which only one that was tried has.
pub(crate) fn diagnostic(error: ErrMode<Failure>, else_at: Span) -> Box<Diagnostic> {
    let found = match error {
        ErrMode::Backtrack(failure) | ErrMode::Cut(failure) => failure.0,
        ErrMode::Incomplete(_) => None,
    };
    found.unwrap_or_else(|| Box::new(Diagnostic::error(else_at, "this can't stand here")))
}

type Characters<'a> = Stateful<LocatingSlice<&'a str>, &'a Source>;
type Lexed<T> = winnow::ModalResult<T, Failure>;

/// All tokens of a file. The last one is the end of the file, or the first thing that is no token: the parser reports that when
/// it gets there, so that the first error in the file wins.
pub(crate) fn tokens(source: &Source) -> Vec<Token<'_>> {
    /// Spaces, tabs and line breaks (L2). Gives the number of line breaks.
    fn space(input: &mut Characters<'_>) -> Lexed<usize> {
        let line_break = alt(("\n", "\r\n")).value(1_usize);
        let blank = take_while(1.., (' ', '\t')).value(0);
        repeat(0.., alt((blank, line_break)))
            .fold(|| 0, |all, one| all + one)
            .parse_next(input)
    }

    let mut input = Characters {
        input: LocatingSlice::new(source.text()),
        state: source,
    };
    let mut tokens: Vec<Token<'_>> = Vec::new();
    let mut breaks = 0;
    loop {
        let result = space.parse_next(&mut input).and_then(|found| {
            breaks = found;
            kind.with_span().parse_next(&mut input)
        });
        let (kind, span) = match result {
            // The end is right behind the last token, and not behind the empty lines after it.
            Ok((TokenKind::End, _)) => {
                let end = tokens.last().map_or(0, |last| last.span.end);
                (TokenKind::End, Span::new(end, end))
            }
            Ok((kind, range)) => (kind, range.into()),
            Err(error) => {
                let at = input.current_token_start();
                let error = diagnostic(error, Span::new(at, at));
                let span = error.primary.span;
                (TokenKind::Invalid(error), span)
            }
        };
        let is_last = matches!(kind, TokenKind::End | TokenKind::Invalid(_));
        tokens.push(Token {
            kind,
            span,
            starts_line: breaks > 0 || tokens.is_empty(),
            empty_line: breaks > 1,
        });
        if is_last {
            return tokens;
        }
    }
}

fn kind<'a>(input: &mut Characters<'a>) -> Lexed<TokenKind<'a>> {
    let Some(first) = input.peek_token() else {
        return Ok(TokenKind::End);
    };
    let second = input.input.chars().nth(1);
    match first {
        '/' => comment_or_text.parse_next(input),
        '"' => text::quoted.map(TokenKind::Text).parse_next(input),
        'A'..='Z' | 'a'..='z' | '_' => word.map(TokenKind::Word).parse_next(input),
        '0'..='9' => number.parse_next(input),
        '-' if second.is_some_and(|next| next.is_ascii_digit()) => number.parse_next(input),
        _ => alt((symbol.map(TokenKind::Symbol), unexpected)).parse_next(input),
    }
}

fn word<'a>(input: &mut Characters<'a>) -> Lexed<&'a str> {
    take_while(1.., ('A'..='Z', 'a'..='z', '0'..='9', '_')).parse_next(input)
}

/// `// …` and `/// …` (L4, L6). A `////` starts a comment too.
fn comment_or_text<'a>(input: &mut Characters<'a>) -> Lexed<TokenKind<'a>> {
    let start = input.current_token_start();
    let Some(slashes) = opt(take_while(2.., '/')).parse_next(input)? else {
        return unexpected.parse_next(input);
    };
    let rest = take_till(0.., '\n').parse_next(input)?;
    let rest = rest.strip_suffix('\r').unwrap_or(rest);
    let end = start + slashes.len() + rest.len();
    text::no_control(rest, end - rest.len())?;
    if slashes.len() == 3 {
        text::line(rest, Span::new(start, end)).map(TokenKind::Doc)
    } else {
        let all = &input.state.text()[start..end];
        Ok(TokenKind::Comment(all.trim_end_matches([' ', '\t'])))
    }
}

fn number<'a>(input: &mut Characters<'a>) -> Lexed<TokenKind<'a>> {
    let start = input.current_token_start();
    let fraction = ('.', peek(digit1), word);
    let spelling = (opt('-'), word, opt(fraction)).take().parse_next(input)?;
    let span = Span::new(start, start + spelling.len());
    number::read(spelling, span).map_err(|message| stop(Diagnostic::error(span, message)))
}

/// The longest symbol wins (L3), so the longer ones come first.
fn symbol(input: &mut Characters<'_>) -> Lexed<Symbol> {
    for each in Symbol::ALL {
        if opt(each.text()).parse_next(input)?.is_some() {
            return Ok(*each);
        }
    }
    Err(ErrMode::Backtrack(Failure(None)))
}

/// Everything that can't start a token.
fn unexpected<'a>(input: &mut Characters<'a>) -> Lexed<TokenKind<'a>> {
    let start = input.current_token_start();
    let rest: &str = input.input.as_ref();
    let found = any.parse_next(input)?;
    let span = Span::new(start, start + found.len_utf8());
    let error = |message: &str| Diagnostic::error(span, message);
    Err(stop(match found {
        '/' if rest.starts_with("/*") => {
            Diagnostic::error(Span::new(start, start + 2), "a comment starts with `//`")
        }
        '#' => error("an attribute is written `#[…]`"),
        '-' if rest[1..].starts_with(|next: char| next.is_ascii_alphabetic()) => {
            error("a name has no hyphen").help("write `_` for it, or the whole name as a text")
        }
        '\'' | '“' | '”' | '„' => error("a text is written `\"…\"`"),
        '\u{feff}' => {
            error("the file starts with a byte order mark").help("save it as UTF-8 without one")
        }
        _ if found.is_control() => return Err(text::control(found, start)),
        _ => error(&format!("unexpected `{}`", found.escape_debug())),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tokens as a reader would name them, and the message of an error.
    fn read(text: &str) -> Vec<String> {
        let source = Source::new("x", text);
        tokens(&source)
            .iter()
            .map(|token| match &token.kind {
                TokenKind::Word(word) => format!("word {word}"),
                TokenKind::Symbol(symbol) => symbol.text().to_owned(),
                TokenKind::Integer(number) => format!("{} = {}", number.spelling, number.value),
                TokenKind::Float(number) => format!("float {}", number.spelling),
                TokenKind::Text(text) => format!("\"{}\"", text.value),
                TokenKind::Doc(text) => format!("///{}", text.value),
                TokenKind::Comment(text) => format!("comment {text}"),
                TokenKind::Invalid(error) => {
                    let place = source.position(error.primary.span.start);
                    format!("{}:{}: {error}", place.line, place.column)
                }
                TokenKind::End => "end".to_owned(),
            })
            .collect()
    }

    #[test]
    fn l1_crlf_is_lf_and_other_control_characters_are_errors() {
        assert_eq!(read("a\r\n// b\r\n"), ["word a", "comment // b", "end"]);
        for (text, place, code) in [
            ("a\rb", "1:2", "U+000D"),
            ("// a\u{7}", "1:5", "U+0007"),
            ("/// a\u{85}b", "1:6", "U+0085"),
            ("\"a\rb\"", "1:3", "U+000D"),
            ("\u{0}", "1:1", "U+0000"),
        ] {
            let wanted = format!("{place}: a control character ({code}) can't stand here");
            assert_eq!(read(text).last(), Some(&wanted));
        }
        assert_eq!(
            read("\u{feff}a"),
            ["1:1: the file starts with a byte order mark"]
        );
    }

    #[test]
    fn l3_the_longest_symbol_wins() {
        let symbols = "#[ ] { } ( ) < > , ; : . = => -> << ..= <";
        let wanted: Vec<_> = symbols.split(' ').chain(["end"]).collect();
        assert_eq!(read(&symbols.replace(' ', "")), wanted);
    }

    #[test]
    fn l4_comments_and_texts() {
        assert_eq!(
            read("// a \n//// b\n/// c \n//"),
            [
                "comment // a",
                "comment //// b",
                "///c",
                "comment //",
                "end"
            ]
        );
        assert_eq!(read("/* a */"), ["1:1: a comment starts with `//`"]);
        assert_eq!(read("/ a"), ["1:1: unexpected `/`"]);
    }

    #[test]
    fn l5_a_token_knows_the_lines_around_it() {
        let source = Source::new("x", "a // b\n\n// c\n\r\n \t\n// d");
        let lines: Vec<_> = tokens(&source)
            .iter()
            .map(|token| (token.starts_line, token.empty_line))
            .collect();
        assert_eq!(
            lines,
            [
                (true, false),
                (false, false),
                (true, true),
                (true, true),
                (false, false)
            ]
        );
    }

    #[test]
    fn l10_words() {
        assert_eq!(read("_ a_1 B"), ["word _", "word a_1", "word B", "end"]);
        assert_eq!(read("ä"), ["1:1: unexpected `ä`"]);
    }

    #[test]
    fn a_number_stops_where_a_symbol_starts() {
        assert_eq!(read("0..=11"), ["0 = 0", "..=", "11 = 11", "end"]);
        assert_eq!(read("-1->"), ["-1 = -1", "->", "end"]);
        assert_eq!(read("1.x"), ["1 = 1", ".", "word x", "end"]);
        assert_eq!(read("-a"), ["1:1: a name has no hyphen"]);
    }

    #[test]
    fn the_first_error_is_the_last_token() {
        assert_eq!(read("a $ $"), ["word a", "1:3: unexpected `$`"]);
    }
}

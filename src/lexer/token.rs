//! The pieces of a file.

use crate::ast::{Float, Integer, Text};
use crate::diagnostic::Diagnostic;
use crate::source::Span;

/// One piece, with what is known about the lines around it.
#[derive(Clone, Debug)]
pub(crate) struct Token<'a> {
    pub(crate) kind: TokenKind<'a>,
    pub(crate) span: Span,
    /// Whether nothing is in front of it on its line.
    pub(crate) starts_line: bool,
    /// Whether an empty line is above it.
    pub(crate) empty_line: bool,
}

/// What it is.
#[derive(Clone, Debug)]
pub(crate) enum TokenKind<'a> {
    Word(&'a str),
    Symbol(Symbol),
    Integer(Integer),
    Float(Float),
    /// `"…"`.
    Text(Text),
    /// One line with `///`.
    Doc(Text),
    /// `// …`.
    Comment(&'a str),
    /// No token at all, and why. Nothing follows it.
    Invalid(Box<Diagnostic>),
    /// The end of the file.
    End,
}

/// The symbols (L3).
macro_rules! symbols {
    ($($name:ident = $text:literal,)+) => {
        /// A symbol (L3).
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum Symbol {
            $($name,)+
        }

        impl Symbol {
            /// All of them. One that starts with another one comes before it.
            pub(crate) const ALL: &'static [Self] = &[$(Self::$name,)+];

            /// How it is written.
            pub(crate) const fn text(self) -> &'static str {
                match self {
                    $(Self::$name => $text,)+
                }
            }
        }
    };
}

symbols! {
    Range = "..=",
    OpenAttribute = "#[",
    FatArrow = "=>",
    Arrow = "->",
    Shift = "<<",
    OpenBracket = "[",
    CloseBracket = "]",
    OpenBrace = "{",
    CloseBrace = "}",
    OpenParenthesis = "(",
    CloseParenthesis = ")",
    Less = "<",
    Greater = ">",
    Comma = ",",
    Semicolon = ";",
    Colon = ":",
    Point = ".",
    Equals = "=",
}

impl Token<'_> {
    /// What it is, for the "found" of a message.
    pub(crate) fn describe(&self) -> String {
        match &self.kind {
            TokenKind::Word(word) => format!("`{word}`"),
            TokenKind::Symbol(symbol) => format!("`{}`", symbol.text()),
            TokenKind::Integer(Integer { spelling, .. })
            | TokenKind::Float(Float { spelling, .. }) => format!("`{spelling}`"),
            TokenKind::Text(_) => "a text in quotation marks".to_owned(),
            TokenKind::Doc(_) => "a `///` text".to_owned(),
            TokenKind::Comment(_) => "a comment".to_owned(),
            TokenKind::Invalid(error) => error.message.clone(),
            TokenKind::End => "the end of the file".to_owned(),
        }
    }
}

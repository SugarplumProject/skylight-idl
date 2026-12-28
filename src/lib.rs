//! The language that the definitions of the SkyLight protocol are written in. This crate knows the language and none of the
//! content.
//!
//! The specification is `docs/SYNTAX.md` in the repository. Its rules have numbers such as L4, which this code names.

pub mod ast;
pub mod checks;
pub mod diagnostic;
mod lexer;
pub mod parser;
pub mod source;
pub mod words;

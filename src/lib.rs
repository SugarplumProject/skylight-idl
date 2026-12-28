//! The language that the definitions of the SkyLight protocol are written in. This crate knows the language and none of the
//! content.
//!
//! The specification is `docs/SYNTAX.md` in the repository. Its rules have numbers such as L4, which this code names.
//!
//! ```
//! use skylight_idl::source::Source;
//!
//! let source = Source::new("MoveThing.sky", "/// Moves it.\nroutine MoveThing = 0x64 on session->none;");
//! let file = skylight_idl::parser::parse(&source)?;
//! assert!(skylight_idl::checks::check(&file, Some("MoveThing.sky")).is_empty());
//! assert_eq!(
//!     skylight_idl::formatter::format(&file),
//!     "/// Moves it.\nroutine MoveThing = 0x64 on session -> none;\n"
//! );
//! # Ok::<(), skylight_idl::diagnostic::Diagnostic>(())
//! ```

pub mod ast;
pub mod checks;
pub mod decode;
pub mod definitions;
pub mod diagnostic;
pub mod formatter;
pub mod json;
mod known;
pub mod layout;
mod lexer;
mod old_words;
pub mod parser;
pub mod source;
pub mod value;
pub mod words;

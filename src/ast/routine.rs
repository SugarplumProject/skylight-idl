//! Routines.

use super::{CommonBlock, Field, Front, Integer, List, Name, Spanned};
use crate::source::Span;
use crate::words::{BlockWord, Evidence, PortName};

/// A message and what comes back.
#[derive(Clone, Debug)]
pub struct Routine {
    /// Its text and its evidence.
    pub front: Front,
    /// What it is called.
    pub name: Name,
    /// Its number.
    pub id: Integer,
    /// The ports that serve it (R2). There is at least one.
    pub ports: Vec<Spanned<PortName>>,
    /// What comes back, if that is not a `reply` block.
    pub answer: Option<Spanned<Answer>>,
    /// Its blocks, or `None` for a `;`.
    pub blocks: Option<List<RoutineBlock>>,
}

/// What stands behind `->` (R3).
#[derive(Clone, Copy, Debug)]
pub enum Answer {
    /// A reply with only a status.
    Status,
    /// No reply. The evidence says how we know it.
    None(Option<Evidence>),
}

/// A block of a routine, with the place of its word.
#[derive(Clone, Debug)]
pub enum RoutineBlock {
    /// The fields of the request.
    Request(Span, List<Field>),
    /// The fields of the reply.
    Reply(Span, List<Field>),
    /// The errors.
    Errors(Span, List<ErrorStatus>),
    /// Facts, rules or unknowns.
    Common(Span, CommonBlock),
}

impl RoutineBlock {
    /// The word it starts with, and its place.
    #[must_use]
    pub const fn word(&self) -> (BlockWord, Span) {
        match self {
            Self::Request(span, _) => (BlockWord::Request, *span),
            Self::Reply(span, _) => (BlockWord::Reply, *span),
            Self::Errors(span, _) => (BlockWord::Errors, *span),
            Self::Common(span, block) => (block.word(), *span),
        }
    }
}

/// A status that says what went wrong (R6).
#[derive(Clone, Debug)]
pub struct ErrorStatus {
    /// When it comes, and how we know that.
    pub front: Front,
    /// The number.
    pub code: Integer,
}

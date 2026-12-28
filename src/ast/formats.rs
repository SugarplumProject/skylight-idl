//! Formats.

use super::{CommonBlock, Field, Front, Integer, List, Name, Text};
use crate::source::Span;
use crate::words::{Access, BlockWord, FormatKind};

/// The definition of a format.
#[derive(Clone, Debug)]
pub struct Format {
    /// Its text and its evidence.
    pub front: Front,
    /// Which kind of format it is.
    pub kind: FormatKind,
    /// What it is called.
    pub name: Name,
    /// Who sends it.
    pub senders: Senders,
    /// Its blocks, or `None` for a `;`.
    pub blocks: Option<List<FormatBlock>>,
}

/// Who sends a format (M1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Senders {
    /// `server`.
    Server,
    /// `client`.
    Client,
    /// `server, client`.
    Both,
}

/// A block of a format, with the place of its word.
#[derive(Clone, Debug)]
pub enum FormatBlock {
    /// The shared memory.
    Page(Span, Page),
    /// One layout.
    Layout(Span, Layout),
    /// Recorded examples.
    Examples(Span, List<Text>),
    /// Facts, rules or unknowns.
    Common(Span, CommonBlock),
}

impl FormatBlock {
    /// The word it starts with, and its place.
    #[must_use]
    pub const fn word(&self) -> (BlockWord, Span) {
        match self {
            Self::Page(span, _) => (BlockWord::Page, *span),
            Self::Layout(span, _) => (BlockWord::Layout, *span),
            Self::Examples(span, _) => (BlockWord::Examples, *span),
            Self::Common(span, block) => (block.word(), *span),
        }
    }
}

/// Shared memory (M6).
#[derive(Clone, Debug)]
pub struct Page {
    /// Its evidence, and whether the size is only our choice.
    pub front: Front,
    /// The port that hands it out.
    pub port: PortPath,
    /// Its size.
    pub size: Option<Integer>,
    /// How much of it is mapped.
    pub mapped: Option<Integer>,
    /// What the client may do with it.
    pub access: Option<Access>,
}

/// `Routine.field`: the port in one field of a routine.
#[derive(Clone, Debug)]
pub struct PortPath {
    /// The routine.
    pub routine: Name,
    /// The field with the port.
    pub field: Name,
}

/// One layout (M2).
#[derive(Clone, Debug)]
pub struct Layout {
    /// Its text, and whether it is folded.
    pub front: Front,
    /// Its title.
    pub title: Text,
    /// Its fields.
    pub fields: List<Field>,
}

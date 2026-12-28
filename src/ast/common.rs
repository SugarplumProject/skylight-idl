//! What a routine, a type and a format can all have: facts, rules and unknowns.

use super::{Comment, Float, Front, Integer, List, Name, Text};
use crate::source::Span;
use crate::words::{BlockWord, Who};

/// One of the three blocks.
#[derive(Clone, Debug)]
pub enum CommonBlock {
    /// What is known.
    Facts(List<Fact>),
    /// What the sides have to do.
    Rules(List<Rule>),
    /// What is not known.
    Unknowns(List<Text>),
}

impl CommonBlock {
    /// The word it starts with.
    #[must_use]
    pub const fn word(&self) -> BlockWord {
        match self {
            Self::Facts(_) => BlockWord::Facts,
            Self::Rules(_) => BlockWord::Rules,
            Self::Unknowns(_) => BlockWord::Unknowns,
        }
    }
}

/// Something that is known (K1).
#[derive(Clone, Debug)]
pub struct Fact {
    /// Its evidence.
    pub front: Front,
    /// What it says.
    pub text: Text,
    /// The conditions that a tool can count (K2).
    pub holds: Option<List<Condition>>,
}

/// Every sample with these values also has those values.
#[derive(Clone, Debug)]
pub struct Condition {
    /// These values.
    pub when: Vec<Property>,
    /// Those values.
    pub then: Vec<Property>,
    /// In how many samples.
    pub count: Integer,
    /// In which recording. Without it all are meant.
    pub recording: Option<Text>,
}

/// A name with a value.
#[derive(Clone, Debug)]
pub struct Property {
    /// The name of a field.
    pub path: Path,
    /// Its value.
    pub value: Literal,
}

/// Words with points between them, such as `reply.events`.
#[derive(Clone, Debug)]
pub struct Path {
    /// The words with their points.
    pub value: String,
    /// Where it is.
    pub span: Span,
}

/// The value of a field in a condition (K3).
#[derive(Clone, Debug)]
pub enum Literal {
    /// An integer.
    Integer(Integer),
    /// A number with a point.
    Float(Float),
    /// A text.
    Text(Text),
}

/// What one side has to do (K4).
#[derive(Clone, Debug)]
pub struct Rule {
    /// Its reason and its evidence.
    pub front: Front,
    /// Who has to do it.
    pub who: Who,
    /// How strong it is.
    pub level: Level,
    /// Its id, with `_` for each `-`.
    pub id: Name,
    /// What to do.
    pub text: Text,
    /// The comments before its closing brace.
    pub end: Vec<Comment>,
}

/// How strong a rule is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// `must`.
    Must,
    /// `must not`.
    MustNot,
    /// `should`.
    Should,
    /// `should not`.
    ShouldNot,
    /// `may`. The language has no `may not`.
    May,
}

//! Reads the recorded examples of a routine.

use super::message::{Piece, decode};
use super::raw::{Descriptor, Header, descriptors};
use crate::ast::Routine;
use crate::definitions::{Bytes, Vector, Way};
use crate::layout::{Layouts, Message, Misfit, Part};

/// A message with its layout. There is one piece for each part.
#[derive(Clone, Debug)]
pub struct ReadMessage<'a> {
    /// The layout.
    pub message: Message<'a>,
    /// What it says.
    pub pieces: Vec<Piece<'a>>,
}

impl<'a> ReadMessage<'a> {
    /// Each part with its piece.
    pub fn parts(&self) -> impl Iterator<Item = (&Part<'a>, &Piece<'a>)> {
        self.message.parts.iter().zip(&self.pieces)
    }
}

/// A vector whose bytes were read.
#[derive(Clone, Debug)]
pub struct Call<'a> {
    /// The request.
    pub request: Option<ReadMessage<'a>>,
    /// The reply, if there is one.
    pub reply: Option<ReadMessage<'a>>,
}

impl<'a> Call<'a> {
    /// One of the two.
    #[must_use]
    pub const fn message(&self, way: Way) -> Option<&ReadMessage<'a>> {
        match way {
            Way::Request => self.request.as_ref(),
            Way::Reply => self.reply.as_ref(),
        }
    }
}

/// Reads both messages of a vector. The memory of one that is cut has only its first bytes, so it has no value.
///
/// # Errors
///
/// If the bytes don't have the layout of the definition.
pub fn read_vector<'a>(
    layouts: &Layouts<'a>,
    routine: &'a Routine,
    vector: &'a Vector,
) -> Result<Call<'a>, Misfit> {
    let read = |way: Way| -> Result<Option<ReadMessage<'a>>, Misfit> {
        let Some(Bytes(data)) = vector.bytes(way) else {
            return Ok(None);
        };
        let message = layouts
            .message(routine, way)?
            .ok_or_else(|| Misfit(format!("the routine has no {way}")))?;
        let memory = if vector.cut == Some(true) {
            &[]
        } else {
            vector.memory(way)
        };
        let pieces = decode(&layouts.types, &message, data, memory)?;
        Ok(Some(ReadMessage { message, pieces }))
    };
    Ok(Call {
        request: read(Way::Request)?,
        reply: read(Way::Reply)?,
    })
}

/// Whether a message has the name of a port or an address in it. They are only good in the process that sent it, so a vector has
/// 0 in their places. What is behind descriptors that are cut off is not looked at.
pub(crate) fn names_port(message: &[u8]) -> bool {
    let is_name = |descriptor| match descriptor {
        Descriptor::Port(name) => name != 0,
        Descriptor::Memory { address, .. } => address != 0,
    };
    Header::read(message).is_some_and(|header| header.ports != [0, 0])
        || descriptors(message).is_some_and(|all| all.into_iter().any(is_name))
}

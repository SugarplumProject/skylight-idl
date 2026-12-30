//! The recorded examples of a message, taken apart.

use super::PageError;
use super::html::{classed, escape, hex, tag, upper_first};
use super::parts::{Cell, dumped};
use super::show::{Entries, show};
use crate::ast::Routine;
use crate::decode::{Descriptor, ReadMessage, read_u32, read_vector};
use crate::definitions::{Bytes, Origin, Vector, Way};
use crate::layout::{Misfit, Role};

/// Where the id of a message is in its header.
const ID_AT: usize = 20;

/// The title of a fold with so many examples.
pub(super) fn title(number: usize) -> String {
    if number == 1 {
        "Example".to_owned()
    } else {
        format!("{number} examples")
    }
}

/// The title of a vector, and where it comes from.
pub(super) fn caption(title: &str, origin: Origin) -> String {
    let origin = match origin {
        Origin::Recorded => "Recorded on Big Sur",
        Origin::Constructed => "Made up, not recorded",
    };
    format!("{}. {origin}", upper_first(title))
}

impl<'a> Entries<'a> {
    pub(super) fn examples(&self, routine: &'a Routine, way: Way) -> Result<String, PageError> {
        let vectors = self.layouts.definitions.vectors_of(&routine.name.value);
        let mut examples = Vec::new();
        for vector in vectors.filter(|vector| vector.bytes(way).is_some()) {
            let call = read_vector(self.layouts, routine, vector)
                .map_err(|Misfit(message)| PageError::new(message).of(vector.name.get_ref()))?;
            if let Some(message) = call.message(way) {
                examples.push(self.example((&routine.name.value, way), vector, message)?);
            }
        }
        if examples.is_empty() {
            return Ok(String::new());
        }
        let summary = tag("summary", title(examples.len()));
        Ok(classed("details", "ex", summary + &examples.concat()))
    }

    fn example(
        &self,
        (routine, way): (&str, Way),
        vector: &Vector,
        message: &ReadMessage<'a>,
    ) -> Result<String, PageError> {
        let mut memory = vector.memory(way).iter();
        let mut is_cut = false;
        let (mut blocks, mut below) = (String::new(), String::new());
        for (part, piece) in message.parts() {
            let cell = Cell::of_part(part);
            let value = piece.value.as_ref().map(|value| {
                let in_hex = part.field.is_some_and(|field| self.layouts.is_hex(field));
                escape(&show(value, in_hex))
            });
            let says = match part.role {
                Role::Header => {
                    let id = read_u32(piece.data, ID_AT).unwrap_or_default();
                    Some(format!("id {id}"))
                }
                Role::DescriptorCount => read_u32(piece.data, 0).map(|count| count.to_string()),
                Role::Memory => {
                    let size = match piece.descriptor {
                        Some(Descriptor::Memory { size, .. }) => size,
                        _ => 0,
                    };
                    let data = memory.next().map_or(&[][..], |Bytes(data)| data);
                    if size == 0 {
                        Some("0 bytes".to_owned())
                    } else {
                        let mut meaning = value.map(|value| format!(": {}", tag("b", value)));
                        if data.len() < size as usize {
                            is_cut = true;
                            meaning = Some(format!(": the first {} of {size} bytes", data.len()));
                        }
                        let says = format!("{}{}", cell.label, meaning.unwrap_or_default());
                        let bytes = tag("samp", hex(data)) + &tag("small", says);
                        below += &classed("div", "x mem wide", bytes);
                        Some(format!("{size} bytes, below"))
                    }
                }
                _ => value,
            };
            let says = says.map(|says| format!(": {}", tag("b", says)));
            let name = if cell.label.is_empty() {
                "Padding"
            } else {
                &cell.label
            };
            let says = format!("{name}{}", says.unwrap_or_default());
            blocks += &dumped(&cell, &hex(piece.data), &says);
        }

        let title = self.text(vector.title.get_ref(), &[])?;
        let mut caption = caption(&title, vector.origin);
        caption += ", with port names and addresses set to 0.";
        if is_cut {
            caption += " The memory is cut short.";
        }
        if let Some(status) = vector.status {
            caption += &format!(" The server answered with status {status}.");
        }
        if vector.no_reply == Some(true) {
            caption += " The recording lacks the reply.";
        }
        let dump = classed("div", "wire dump", blocks + &below);
        let value = self.message_value(routine, way, message)?;
        Ok(classed("p", "note", caption) + &dump + &value)
    }
}

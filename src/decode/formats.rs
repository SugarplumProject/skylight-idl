//! Reads the examples of a format.

use super::numbers::read_items;
use crate::ast::Layout;
use crate::definitions::{Bytes, Definitions, Vector, Way};
use crate::known;
use crate::layout::{BlockField, Items, Layouts, Misfit, Place};
use crate::value::Value;

/// Some bytes of an example, and what they say.
#[derive(Clone, Debug)]
pub struct FormatPiece<'a, 'd> {
    /// The name of the field, or `not_decoded`.
    pub name: String,
    /// Where it is. A field of an event has its key.
    pub place: Place,
    /// The field, or `None` for bytes that no definition explains.
    pub field: Option<BlockField<'a>>,
    /// The bytes.
    pub data: &'d [u8],
    /// What they say, or `None` where that is nothing one can compare.
    pub value: Option<Value>,
}

/// The first layout of a format.
pub(crate) fn first_layout<'a>(
    definitions: &'a Definitions,
    format: &str,
) -> Result<&'a Layout, Misfit> {
    let definition = definitions
        .formats
        .get(format)
        .ok_or_else(|| Misfit(format!("no format `{format}`")))?;
    let layout = definition.content.layouts().next();
    layout.ok_or_else(|| Misfit(format!("{format} has no layout")))
}

/// Takes one example of a format apart. Every byte is in one of the pieces.
///
/// # Errors
///
/// If the bytes don't have the layout of the definition.
pub fn read_format<'a, 'd>(
    layouts: &Layouts<'a>,
    format: &str,
    data: &'d [u8],
) -> Result<Vec<FormatPiece<'a, 'd>>, Misfit> {
    /// A format with one layout, whose last field can take all that is left.
    fn read_in_order<'a, 'd>(
        layouts: &Layouts<'a>,
        format: &str,
        data: &'d [u8],
    ) -> Result<Vec<FormatPiece<'a, 'd>>, Misfit> {
        let block = layouts.block(first_layout(layouts.definitions, format)?, None)?;
        let mut pieces = Vec::new();
        for part in block {
            let Place::Offset(Some(at)) = part.place else {
                return Err(Misfit(format!("it is not known where `{}` is", part.name)));
            };
            let own = usize::try_from(at).ok().and_then(|at| {
                let rest = data.get(at..)?;
                match part.size {
                    Some(size) => rest.get(..usize::try_from(size).ok()?),
                    None => Some(rest),
                }
            });
            let own = own.ok_or_else(|| Misfit(format!("it ends before `{}` does", part.name)))?;
            // Only what has a fixed size is read.
            let ty = part
                .field
                .filter(|_| part.size.is_some())
                .and_then(|field| field.ty());
            let items = ty.map(Items::of).transpose()?.flatten();
            pieces.push(FormatPiece {
                name: part.name,
                place: part.place,
                field: part.field,
                data: own,
                value: items.and_then(|items| read_items(&layouts.types, &items, own)),
            });
        }
        Ok(pieces)
    }

    let pieces = match known::reader(format) {
        Some(read) => read(layouts, data)?,
        None => read_in_order(layouts, format, data)?,
    };
    let covered = pieces.iter().flat_map(|piece| piece.data);
    if !covered.eq(data) {
        let message = format!(
            "the definition of {format} does not cover all of its {} bytes",
            data.len()
        );
        return Err(Misfit(message));
    }
    Ok(pieces)
}

/// Each example of a format: its vector and its bytes. They are in the memory of a routine's message, or a message of its own.
///
/// # Errors
///
/// If an example names no vector, or one without exactly one piece of memory.
pub fn examples<'a>(
    layouts: &Layouts<'a>,
    format: &str,
) -> Result<Vec<(&'a Vector, &'a [u8])>, Misfit> {
    let definitions = layouts.definitions;
    let mut examples = Vec::new();
    for vector in definitions.vectors_of(format) {
        let Some(Bytes(message)) = &vector.message else {
            return Err(Misfit("a vector of a format has a `message`".to_owned()));
        };
        examples.push((vector, &message[..]));
    }
    let names = definitions.formats.get(format).into_iter();
    for example in names.flat_map(|format| format.content.examples()) {
        let (routine, name) = example
            .value
            .split_once('.')
            .unwrap_or((&example.value, ""));
        let vectors = definitions
            .vectors_of(routine)
            .filter(|vector| vector.name.get_ref() == name);
        let mut memory = vectors.flat_map(|vector| {
            let all = Way::ALL.into_iter().flat_map(|way| vector.memory(way));
            all.map(move |Bytes(data)| (vector, &data[..]))
        });
        let (Some((vector, data)), None) = (memory.next(), memory.next()) else {
            let message = format!("`{}` is no vector with one piece of memory", example.value);
            return Err(Misfit(message));
        };
        match known::records_of(layouts, format, data) {
            Some(records) => examples.extend(records?.into_iter().map(|record| (vector, record))),
            None => examples.push((vector, data)),
        }
    }
    Ok(examples)
}

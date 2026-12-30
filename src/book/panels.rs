//! The panel of a request or a reply.

use super::PageError;
use super::html::{classed, listing, tag, with};
use super::parts::{Cell, letters, strip};
use super::show::{Entries, Names, field_name, mark_or_nothing, text_of};
use crate::ast::{FieldType, Routine};
use crate::definitions::Way;
use crate::layout::{Message, Part, PartField};
use crate::words::{NumberType, Word};

/// Up to this many recorded sizes are listed.
const MOST_SIZES: usize = 3;

/// The names of all fields of a routine.
pub(super) fn names_of(messages: &[Option<Message<'_>>; 2]) -> Vec<String> {
    let fields = messages.iter().flatten().flat_map(Message::fields);
    fields.map(|(part, _)| part.name.clone()).collect()
}

impl<'a> Entries<'a> {
    /// The layouts of the request and of the reply.
    pub(super) fn messages(
        &self,
        routine: &'a Routine,
    ) -> Result<[Option<Message<'a>>; 2], PageError> {
        let [request, reply] = Way::ALL.map(|way| self.layouts.message(routine, way));
        Ok([request?, reply?])
    }

    pub(super) fn panel(
        &self,
        routine: &'a Routine,
        way: Way,
        message: &Message<'a>,
        names: &Names,
    ) -> Result<String, PageError> {
        let name = &routine.name.value;
        let mut size = if message.least == message.most {
            format!("{} bytes", message.least)
        } else {
            format!("{} to {} bytes", message.least, message.most)
        };
        let sizes = self.layouts.definitions.recorded_sizes(name, way);
        if let (Some(least), Some(most)) = (sizes.first(), sizes.last()) {
            let recorded = if sizes.len() <= MOST_SIZES {
                listing(&sizes.iter().map(u64::to_string).collect::<Vec<_>>())
            } else {
                format!("{least} to {most}")
            };
            size += &format!(" ({recorded} recorded)");
        }
        let (arrow, title, nothing) = match way {
            Way::Request => ("→", "Request", "no arguments"),
            Way::Reply => ("←", "Reply", "status only"),
        };
        let mut inner = String::new();
        if message.fields().next().is_none() {
            size = format!("{nothing} · {size}");
        } else {
            let cells: Vec<_> = message.parts.iter().map(Cell::of_part).collect();
            inner += &strip(&cells, "byte");
            inner += &self.rows(name, way, message, names)?;
        }
        inner += &self.declaration(name, way, message)?;
        inner += &self.examples(routine, way)?;
        let arrow = with("span", &[("class", "dir"), ("aria-hidden", "true")], arrow);
        let head = format!("{arrow} {title} {}", classed("span", "size", size));
        let head = classed("p", "head", head);
        Ok(classed("section", &format!("msg {way}"), head + &inner))
    }

    fn rows(
        &self,
        routine: &str,
        way: Way,
        message: &Message<'a>,
        names: &Names,
    ) -> Result<String, PageError> {
        let mut rows = String::new();
        for (part, field) in message.fields() {
            rows += &self.row(routine, way, (part, field), names)?;
        }
        let letters = letters(message);
        let letters = if letters.is_empty() {
            String::new()
        } else {
            classed("p", "wire note", format!("{}.", listing(&letters)))
        };
        Ok(classed("ul", "wire", rows) + &letters)
    }

    fn row(
        &self,
        routine: &str,
        way: Way,
        (part, field): (&Part<'a>, PartField<'a>),
        names: &Names,
    ) -> Result<String, PageError> {
        let (name, ty, mut text, evidence);
        match (field.string_word(way), field.written()) {
            // The numbers in front of a string are in no definition.
            (Some(word), _) => {
                name = Some(part.name.as_str());
                ty = tag("samp", NumberType::U32.word());
                text = self.text(&word.text, names)?;
                evidence = Some(word.evidence);
            }
            (None, Some(written)) => {
                let front = &written.front;
                name = written.name.as_ref().map(|name| name.value.as_str());
                ty = written
                    .ty
                    .as_ref()
                    .map(|ty| self.type_of(ty))
                    .transpose()?
                    .unwrap_or_default();
                text = self.text(text_of(front), names)?;
                if front.is_unknown() {
                    text = not_known(&text);
                }
                if let Some(FieldType::Port { right, .. }) = &written.ty {
                    // What the server gets is a right that has arrived, whatever the client sent it with.
                    let how = match way {
                        Way::Request => "Arrives as",
                        Way::Reply => "Sent with",
                    };
                    let right = format!("{how} {}.", tag("code", right.word()));
                    text = format!("{text} {right}").trim_start().to_owned();
                }
                evidence = front.evidence();
            }
            (None, None) => return Err(PageError::new("a field is nowhere")),
        }
        let cell = Cell::of_part(part);
        let aside = self.aside(routine, way, (part, field), names)?;
        let row = [
            classed("span", "off", &cell.place),
            classed("span", "what", format!("{} {ty}", field_name(name))),
            classed("span", "means", text + &aside),
            mark_or_nothing(evidence),
        ];
        Ok(classed("li", cell.kind.class(), row.concat()))
    }
}

/// The text of something unknown, which can be empty.
pub(super) fn not_known(text: &str) -> String {
    format!("Not known. {text}").trim_end().to_owned()
}

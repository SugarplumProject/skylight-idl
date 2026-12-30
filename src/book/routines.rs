//! The entry of a routine.

use super::PageError;
use super::html::{block, classed, tag};
use super::marks::{mark, mark_in_text};
use super::panels::names_of;
use super::show::{Entries, Names, evidence_of, text_of};
use crate::ast::{Answer, List, Routine};
use crate::definitions::Way;
use crate::words::{Evidence, PortName};

/// The ports that serve a routine.
pub(super) fn port_pills(ports: impl Iterator<Item = PortName>) -> String {
    ports
        .map(|port| classed("span", &format!("pill {port}"), format!("{port} port")))
        .collect()
}

pub(super) fn ports(routine: &Routine) -> impl Iterator<Item = PortName> {
    routine.ports.iter().map(|port| port.value)
}

/// Whether nothing answers the routine, and how we know that.
fn one_way(routine: &Routine) -> Option<Option<Evidence>> {
    match routine.answer.as_ref()?.value {
        Answer::None(evidence) => Some(evidence),
        Answer::Status => None,
    }
}

impl<'a> Entries<'a> {
    pub(super) fn routine(&self, routine: &'a Routine) -> Result<String, PageError> {
        let name = &routine.name.value;
        let messages = self.messages(routine)?;
        let names = names_of(&messages);
        let mut chips = tag("code", routine.id.value) + &port_pills(ports(routine));
        if let Some(evidence) = one_way(routine) {
            chips += &classed("span", "pill plain", "one-way, no reply");
            chips += &evidence.map(mark).unwrap_or_default();
        }
        chips += &classed("span", "samples", self.samples(name));
        let mut summary = self.text(text_of(&routine.front), &names)?;
        if let Some(evidence) = routine.front.evidence() {
            summary += &format!("&nbsp;{}", mark_in_text(evidence));
        }

        let mut parts = vec![classed("div", "chips", chips), tag("p", summary)];
        for (way, message) in Way::ALL.into_iter().zip(&messages) {
            if let Some(message) = message {
                parts.push(self.panel(routine, way, message, &names)?);
            }
        }
        parts.push(self.errors(routine, &names)?);
        parts.extend(self.said(name, routine, &names)?);
        block(&parts)
    }

    fn errors(&self, routine: &Routine, names: &Names) -> Result<String, PageError> {
        let definitions = self.layouts.definitions;
        let mut items = String::new();
        for error in routine.errors().into_iter().flat_map(List::values) {
            let mut text = self.fact(text_of(&error.front), evidence_of(&error.front)?, names)?;
            let refused = definitions.refused_with(routine, error);
            let seen: Vec<_> = refused
                .map(|(recording, number)| {
                    let mut samples = definitions.samples(&routine.name.value);
                    let all = samples.find(|(other, _)| *other == recording);
                    let all = all.map_or(0, |(_, all)| all);
                    let place = if recording == self.main_recording() {
                        String::new()
                    } else {
                        format!(" in {}", tag("i", recording))
                    };
                    format!("{number} of {all}{place}")
                })
                .collect();
            if !seen.is_empty() {
                text += &tag("small", format!("Seen: {}", seen.join(", ")));
            }
            items += &tag("li", tag("code", error.code.value) + &tag("span", text));
        }
        if items.is_empty() {
            return Ok(items);
        }
        let title = if one_way(routine).is_some() {
            "Errors, which no reply carries"
        } else {
            "Errors"
        };
        let title = classed("p", "label", title);
        Ok(classed("div", "errors", title + &tag("ul", items)))
    }
}

//! The list of all routines.

use indexmap::{IndexMap, IndexSet};

use super::PageError;
use super::Subsystem;
use super::html::{block, classed, escape, listing, tag, with};
use super::marks::{legend_of_routines, marks_of_routine};
use super::routines::{port_pills, ports};
use super::show::{Entries, text_of};
use crate::ast::{Answer, Common, List, Routine};
use crate::definitions::{Row, Table};
use crate::words::{Evidence, Word};

/// The filter of the list. It is hidden until a script makes it work.
fn finder() -> String {
    let choices = [
        ("all", "All", " checked"),
        ("documented", "Documented", ""),
        ("other", "Not documented", ""),
    ];
    let choices = choices.map(|(value, text, checked)| {
        format!(
            "<label><input type=\"radio\" name=\"kind\" value=\"{value}\"{checked}><span>{text}</span></label>"
        )
    });
    let field = "<input type=\"search\" placeholder=\"Name or id\" aria-label=\"Find a routine by its name or id\" \
                 autocomplete=\"off\" autocapitalize=\"off\" spellcheck=\"false\">";
    format!(
        "<div class=\"finder\" role=\"search\" hidden>{field}<fieldset><legend>Show</legend>{}</fieldset><output></output></div>",
        choices.concat()
    )
}

impl<'a> Entries<'a> {
    /// How we know a routine as a whole, and not every fact in it.
    pub(super) fn marks_of(&self, routine: &'a Routine) -> Result<String, PageError> {
        let name = &routine.name.value;
        let mut known = Vec::new();
        if self.layouts.definitions.samples(name).next().is_some() {
            known.push(Evidence::Recorded);
        } else if routine
            .facts()
            .any(|fact| fact.front.evidence() == Some(Evidence::Tested))
        {
            known.push(Evidence::Tested);
        }
        let answer = routine
            .answer
            .as_ref()
            .and_then(|answer| match answer.value {
                Answer::None(evidence) => evidence,
                Answer::Status => None,
            });
        let messages = self.messages(routine)?;
        let fields = messages
            .iter()
            .flatten()
            .flat_map(|message| message.fields());
        let mut fields = fields.map(|(_, field)| match field.written() {
            Some(field) => field.front.evidence(),
            // The numbers in front of a string were read there.
            None => Some(Evidence::Binary),
        });
        let mut errors = routine.errors().into_iter().flat_map(List::values);
        let binary = Some(Evidence::Binary);
        if answer == binary
            || fields.any(|evidence| evidence == binary)
            || errors.any(|error| error.front.evidence() == binary)
        {
            known.push(Evidence::Binary);
        }
        if routine.front.evidence() == Some(Evidence::Inferred) {
            known.push(Evidence::Inferred);
        }
        if known.is_empty() {
            let message = "nothing in its definition says how we know it";
            return Err(PageError::new(message).of(name));
        }
        Ok(marks_of_routine(&known))
    }

    /// Every routine of the message table, by its part and its id, and the filter for them. `not_typed` has those that were seen and
    /// have no definition.
    pub(super) fn all_routines(
        &self,
        table: &Table,
        subsystems: &[Subsystem],
        not_typed: &IndexMap<&str, Evidence>,
    ) -> Result<String, PageError> {
        let definitions = self.layouts.definitions;
        let routines = definitions.routines.len();
        let mut intro = format!("{routines} of {} are documented.", table.rows.len());
        // The routines that only one recording has, by that recording.
        let mut only: IndexMap<&str, usize> = IndexMap::new();
        for name in definitions.routines.keys() {
            let mut samples = definitions.samples(name);
            if let (Some((recording, _)), None) = (samples.next(), samples.next()) {
                *only.entry(recording).or_default() += 1;
            }
        }
        let recordings = definitions.recordings.content.iter();
        let later = recordings.filter(|(_, recording)| recording.files.len() == 1);
        let later = later.filter_map(|(name, _)| Some((name, only.get(name.as_str())?)));
        let later: Vec<_> = later.collect();
        if !later.is_empty() {
            let sum: usize = later.iter().map(|(_, number)| *number).sum();
            let each = later.iter();
            let each = each.map(|(name, number)| format!("{number} in `{name}`"));
            intro += &format!(
                " {sum} of these are only in one of the later recordings: {}.",
                listing(&each.collect::<Vec<_>>())
            );
        }
        let left_out = table.rows.values().map(|row| row.subsystem.as_str());
        let left_out = left_out.filter(|part| !subsystems.iter().any(|each| each.is(part)));
        let left_out: IndexSet<_> = left_out.collect();
        if !left_out.is_empty() {
            let left_out: Vec<_> = left_out.into_iter().map(ToOwned::to_owned).collect();
            return Err(PageError::new(format!(
                "`subsystems` in book.toml leaves out {}, which the message table has",
                listing(&left_out)
            )));
        }
        let mut parts = vec![intro, legend_of_routines(), finder()];
        for subsystem in subsystems {
            let rows = self.subsystem(table, subsystem, not_typed)?;
            let name = &subsystem.name;
            parts.push(format!(
                "<section class=\"routines\">\n\n## {name}\n\n{rows}\n\n</section>"
            ));
        }
        Ok(parts.join("\n\n"))
    }

    /// Whether the port of a part is one that its routines are on. Not all of them have to be: a part can have two ports. Without a
    /// definition of a routine nobody knows.
    fn check_port(
        &self,
        Subsystem { name: title, port }: &Subsystem,
        rows: &[(&String, &Row)],
    ) -> Result<(), PageError> {
        let routines = &self.layouts.definitions.routines;
        let defined = rows.iter().filter_map(|(name, _)| routines.get(*name));
        let defined = defined.flat_map(|document| ports(&document.content.routine));
        let defined: IndexSet<_> = defined.map(|port| port.word()).collect();
        if defined.is_empty() || port.is_some_and(|port| defined.contains(port.word())) {
            return Ok(());
        }
        let own = port.map_or("no port", Word::word);
        let defined: Vec<_> = defined.into_iter().map(ToOwned::to_owned).collect();
        Err(PageError::new(format!(
            "`subsystems` in book.toml has {own} for {title}, and its routines are on {}",
            listing(&defined)
        )))
    }

    fn subsystem(
        &self,
        table: &Table,
        subsystem: &Subsystem,
        not_typed: &IndexMap<&str, Evidence>,
    ) -> Result<String, PageError> {
        let Subsystem { name: title, port } = subsystem;
        let rows = table.rows.iter();
        let rows = rows.filter(|(_, row)| subsystem.is(&row.subsystem));
        let mut rows: Vec<_> = rows.collect();
        rows.sort_by_key(|(_, row)| row.id);
        let (Some((_, first)), Some((_, last))) = (rows.first(), rows.last()) else {
            return Err(PageError::new(format!(
                "the message table has no part {title}"
            )));
        };
        self.check_port(subsystem, &rows)?;
        let ids = format!("{} to {}", first.id, last.id);
        let mut documented = 0;
        let mut items = String::new();
        for (name, row) in &rows {
            let definition = self.layouts.definitions.routines.get(*name);
            documented += usize::from(definition.is_some());
            let (known, shown, says) = match definition {
                Some(document) => {
                    let routine = &document.content.routine;
                    (
                        self.marks_of(routine)?,
                        named(&self.view.link(name)?, name),
                        self.text(text_of(&routine.front), &[])?,
                    )
                }
                None => match not_typed.get(name.as_str()) {
                    Some(evidence) => (
                        marks_of_routine(&[Evidence::Binary, *evidence]),
                        named(&self.view.link("page:not-typed")?, name),
                        says_table(row),
                    ),
                    None => (
                        marks_of_routine(&[Evidence::Binary]),
                        classed("span", "name", name),
                        says_table(row),
                    ),
                },
            };
            // The ids of the parts that are sent to a client are the same.
            let anchor = match port {
                Some(_) => row.id.to_string(),
                None => format!("{}-{}", title.to_lowercase(), row.id),
            };
            let mut attributes = vec![("id", anchor.as_str())];
            if definition.is_some() {
                attributes.push(("data-documented", ""));
            }
            let row = [
                classed("span", "number", row.id),
                classed("span", "how", known),
                tag("span", format!("{shown} {}", tag("small", says))),
            ];
            items += &with("li", &attributes, row.concat());
        }
        let chips = if port.is_some() {
            port_pills(port.iter().copied())
        } else {
            classed("span", "pill plain", "sent to a client")
        };
        let chips = chips
            + &classed("span", "samples", ids)
            + &classed(
                "span",
                "samples",
                format!("{documented} of {} documented", rows.len()),
            );
        block(&[classed("div", "chips", chips), tag("ul", items)])
    }
}

fn named(address: &str, name: &str) -> String {
    let attributes = [("class", "name"), ("href", address)];
    with("a", &attributes, escape(name))
}

/// What the message table says of a request.
fn says_table(row: &Row) -> String {
    let size = |size: Option<u64>| size.map(|size| size.to_string()).unwrap_or_default();
    let (least, most) = (size(row.least), size(row.most));
    let mut says = if row.least == row.most {
        format!("{least} bytes")
    } else if row.most.is_some() {
        format!("{least} to {most} bytes")
    } else {
        format!("{least} bytes or more")
    };
    if row.is_complex == Some(true) {
        says += ", has descriptors";
    }
    says
}

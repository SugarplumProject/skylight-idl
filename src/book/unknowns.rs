//! Everything that is not known, in one list.

use super::PageError;
use super::html::{block, classed, escape, human, list_items, listing, tag, upper_first};
use super::panels::names_of;
use super::parts::offset;
use super::show::{Entries, Names, text_of, topic, words};
use super::types::{number, values_title};
use crate::ast::{Common, Format, Front, Routine, Type};
use crate::definitions::{Document, Way};
use crate::layout::{Part, PartField, Place};

/// Something that is unknown in one place.
struct Unknown<'a> {
    /// The name of the field or the number of the value, as HTML. It can have none.
    name: Option<String>,
    /// Where it is, such as `at 36`. A field of an event has a number instead.
    at: String,
    /// What is said about it, which can be nothing.
    text: &'a str,
}

/// All of one message, layout or struct.
struct Group<'a> {
    title: String,
    unknown: Vec<Unknown<'a>>,
}

/// The lines for one definition, and how many unknowns they are.
type Lines = (Vec<String>, usize);

fn unknown<'a>(front: &'a Front, name: Option<&str>, at: String) -> Option<Unknown<'a>> {
    front.is_unknown().then(|| Unknown {
        name: name.map(|name| tag("b", human(name))),
        at,
        text: text_of(front),
    })
}

/// What is unknown in a message.
fn of_part<'a>((part, field): (&Part<'a>, PartField<'a>)) -> Option<Unknown<'a>> {
    let field = field.written()?;
    let name = field.name.as_ref().map(|name| name.value.as_str());
    let at = format!("at {}", offset(part));
    unknown(&field.front, name, at)
}

impl<'a> Entries<'a> {
    /// A fold for each subject. `subjects` has the title and the routines of each.
    pub(super) fn unknowns(
        &self,
        subjects: &[(String, Vec<&'a str>)],
    ) -> Result<String, PageError> {
        let definitions = self.layouts.definitions;
        let mut out = Vec::new();
        for (title, routines) in subjects {
            let rows = routines.iter().filter_map(|name| {
                let routine = &definitions.routines.get(*name)?.content.routine;
                Some((format!("[{name}]"), self.unknown_of_routine(routine)))
            });
            out.push(self.group(title, rows)?);
        }
        let formats = definitions.formats.iter().map(|(name, document)| {
            let link = format!("[{}]({})", words(name), topic(name));
            (link, self.unknown_of_format(&document.content))
        });
        out.push(self.group("Shared formats", formats)?);
        let types = definitions.types.iter();
        let types = types.map(|(name, Document { content, .. })| {
            (format!("[{name}]"), self.unknown_of_type(content))
        });
        out.push(self.group("Types", types)?);
        block(&out)
    }

    /// The fold of one group, or nothing if all of it is known.
    fn group(
        &self,
        title: &str,
        rows: impl Iterator<Item = (String, Result<Lines, PageError>)>,
    ) -> Result<String, PageError> {
        let (mut inner, mut total) = (String::new(), 0);
        for (link, lines) in rows {
            let (lines, number) = lines?;
            if number > 0 {
                let lines = tag("ul", list_items(&lines));
                inner += &tag("li", self.text(&link, &[])? + &lines);
                total += number;
            }
        }
        if total == 0 {
            return Ok(String::new());
        }
        let title = format!("{} {}", escape(title), classed("span", "count", total));
        let inner = tag("summary", title) + &tag("ul", inner);
        Ok(classed("details", "fold unknowns", inner))
    }

    /// Those of which nothing is said are on one line for each group.
    fn lines(
        &self,
        definition: &impl Common,
        groups: &[Group<'_>],
        names: &Names,
    ) -> Result<Lines, PageError> {
        let texts = definition.unknowns();
        let texts = texts.map(|text| self.text(&text.value, names));
        let mut lines = texts.collect::<Result<Vec<_>, _>>()?;
        let number = groups
            .iter()
            .map(|group| group.unknown.len())
            .sum::<usize>()
            + lines.len();
        for Group { title, unknown } in groups {
            let (bare, said): (Vec<_>, Vec<_>) =
                unknown.iter().partition(|unknown| unknown.text.is_empty());
            let mut named: Vec<_> = bare.iter().filter_map(|each| each.name.clone()).collect();
            let nameless = bare.iter().filter(|each| each.name.is_none());
            let nameless: Vec<_> = nameless.map(|each| each.at.as_str()).collect();
            if let Some(first) = nameless.first() {
                let at = if first.starts_with("at ") { "at " } else { "" };
                let end = if nameless.len() > 1 { "s" } else { "" };
                let places = nameless.iter();
                let places = places.map(|each| each.strip_prefix(at).unwrap_or(each).to_owned());
                let places = listing(&places.collect::<Vec<_>>());
                named.push(format!("the field{end} {at}{places}"));
            }
            if !named.is_empty() {
                lines.push(format!("{title}: {}.", listing(&named)));
            }
            for Unknown { name, at, text } in said {
                let name = name.clone().unwrap_or_else(|| format!("the field {at}"));
                lines.push(format!("{title}, {name}: {}", self.text(text, names)?));
            }
        }
        Ok((lines, number))
    }

    fn unknown_of_routine(&self, routine: &'a Routine) -> Result<Lines, PageError> {
        let messages = self.messages(routine)?;
        let names = names_of(&messages);
        let groups = Way::ALL
            .into_iter()
            .zip(&messages)
            .map(|(way, message)| Group {
                title: upper_first(&way.to_string()),
                unknown: message
                    .iter()
                    .flat_map(|message| message.fields().filter_map(of_part))
                    .collect(),
            });
        self.lines(routine, &groups.collect::<Vec<_>>(), &names)
    }

    fn unknown_of_format(&self, format: &'a Format) -> Result<Lines, PageError> {
        let size = format.page().and_then(|page| page.size.as_ref());
        let mut groups = Vec::new();
        for layout in format.layouts() {
            let parts = self.layouts.block(layout, size)?;
            let unknown = parts.iter().filter_map(|part| {
                let field = part.field?;
                let at = match part.place {
                    Place::Key(number) => number.to_string(),
                    Place::Offset(Some(at)) => format!("at {at}"),
                    Place::Offset(None) => "at …".to_owned(),
                    Place::Bits { first, .. } => format!("at {first}"),
                };
                unknown(&field.written.front, field.name(), at)
            });
            groups.push(Group {
                title: escape(&layout.title.value),
                unknown: unknown.collect(),
            });
        }
        self.lines(format, &groups, &[])
    }

    fn unknown_of_type(&self, definition: &'a Type) -> Result<Lines, PageError> {
        let is_struct = definition.fields().next().is_some();
        let offsets = if is_struct && definition.parameter.is_none() {
            self.offsets(definition)?.0
        } else {
            Vec::new()
        };
        let mut offsets = offsets.into_iter();
        let fields = definition.fields().filter_map(|field| {
            let at = format!("at {}", offsets.next().unwrap_or_default());
            let name = field.name.as_ref().map(|name| name.value.as_str());
            unknown(&field.front, name, at)
        });
        let values = definition.values();
        let values = values
            .filter(|value| value.front.is_unknown())
            .map(|value| Unknown {
                name: Some(tag("code", number(definition, &value.number))),
                at: String::new(),
                text: text_of(&value.front),
            });
        let groups = [
            Group {
                title: "Fields".to_owned(),
                unknown: fields.collect(),
            },
            Group {
                title: values_title(definition).to_owned(),
                unknown: values.collect(),
            },
        ];
        self.lines(definition, &groups, &[])
    }
}

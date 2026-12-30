//! The pages, and what is put into them.

use indexmap::IndexMap;

use super::directives::{Directive, directives, heading};
use super::links::{Places, View, folder, split};
use super::marks::{legend, with_marks};
use super::notes::{self, Note};
use super::show::{Entries, topic, words};
use super::{Options, PageError, not_typed};
use crate::ast::Format;
use crate::definitions::{Definitions, Table};
use crate::layout::Layouts;
use crate::words::{Evidence, FormatKind};

/// A page as somebody wrote it.
#[derive(Clone, Debug)]
pub(super) struct Page {
    /// Its title.
    pub(super) name: String,
    pub(super) path: String,
    pub(super) content: String,
}

/// The whole book.
#[derive(Clone, Debug)]
pub(super) struct Site<'a> {
    options: &'a Options,
    layouts: &'a Layouts<'a>,
    table: &'a Table,
    pages: &'a [Page],
    places: Places,
    notes: IndexMap<&'a str, Note<'a>>,
    /// The routines that were seen and have no definition.
    not_typed: IndexMap<&'a str, Evidence>,
}

/// The switch between the views. It works without a script.
const fn switch() -> &'static str {
    "<fieldset class=\"view\"><legend>Show messages as</legend>\
     <label><input type=\"radio\" name=\"view\" value=\"bytes\" class=\"view-bytes\" checked><span>Bytes</span></label>\
     <label><input type=\"radio\" name=\"view\" value=\"rust\" class=\"view-rust\"><span>Rust</span></label></fieldset>"
}

/// Whether a format has a second view.
fn has_rust_view(format: &Format) -> bool {
    let first = format.layouts().next();
    let first = first.and_then(|layout| layout.fields.values().next());
    format.kind == FormatKind::Record && first.is_some_and(|field| field.key.is_none())
}

impl<'a> Site<'a> {
    pub(super) fn new(
        options: &'a Options,
        layouts: &'a Layouts<'a>,
        table: &'a Table,
        pages: &'a [Page],
    ) -> Result<Self, PageError> {
        let definitions = layouts.definitions;
        let mut places = Places {
            named: IndexMap::new(),
            topics: options.topics.clone(),
        };
        for Page { path, content, .. } in pages {
            let place = |name: &str| format!("{path}#{}", name.to_lowercase());
            for name in content.lines().filter_map(heading) {
                let entry = places.named.entry(name.to_owned());
                entry.or_insert_with(|| place(name));
            }
            for directive in directives(content) {
                match directive {
                    Directive::Format(name) => {
                        let topic = topic(name);
                        let (_, anchor) = topic.split_once(':').unwrap_or_default();
                        let place = format!("{path}#{anchor}");
                        places.topics.insert(topic, place);
                    }
                    Directive::Types => {
                        for name in definitions.types.keys() {
                            places.named.insert(name.clone(), place(name));
                        }
                    }
                    _ => {}
                }
            }
        }
        let not_typed_page = options.topics.get("page:not-typed");
        let not_typed_page = not_typed_page.map(|place| split(place).0);
        let not_typed_page = pages
            .iter()
            .find(|page| Some(&*page.path) == not_typed_page);
        let not_typed = not_typed_page.map(|page| not_typed::read(page, definitions, table));
        Ok(Self {
            options,
            layouts,
            table,
            pages,
            places,
            notes: notes::find(pages, &options.statuses)?,
            not_typed: not_typed.transpose()?.unwrap_or_default(),
        })
    }

    /// The new text of each page.
    pub(super) fn contents(&self) -> Result<Vec<String>, PageError> {
        let mut shown = IndexMap::new();
        let contents = self.pages.iter().map(|page| self.convert(page, &mut shown));
        let contents = contents.collect::<Result<Vec<_>, _>>()?;
        let Definitions {
            routines, formats, ..
        } = self.layouts.definitions;
        let mut missing: Vec<_> = routines
            .keys()
            .chain(formats.keys())
            .map(String::as_str)
            .filter(|name| !shown.contains_key(name))
            .collect();
        if !missing.is_empty() {
            missing.sort_unstable();
            let message = format!("no page shows {}", missing.join(", "));
            return Err(PageError::new(message));
        }
        Ok(contents)
    }

    /// `shown` has the page of each routine and format so far.
    fn convert(
        &self,
        page: &'a Page,
        shown: &mut IndexMap<&'a str, &'a str>,
    ) -> Result<String, PageError> {
        let in_page = |error: PageError| error.of(&page.path);
        let view = View {
            places: &self.places,
            page: &page.path,
        };
        let entries = Entries {
            layouts: self.layouts,
            view,
        };
        let legend = || legend(&view).map_err(in_page);
        let marked = with_marks(&page.content);
        let mut lines: Vec<_> = marked.split('\n').map(str::to_owned).collect();

        let has_entries = lines.iter().any(|line| Directive::read(line).is_some());
        if has_entries {
            for line in &mut lines {
                if let Some(note) = notes::labeled(line) {
                    *line = note;
                }
            }
        }
        if let Some(first) = self.first_entry_with_views(&lines) {
            let top = lines[..first]
                .iter()
                .rposition(|line| line.starts_with("## "));
            let new = [switch().to_owned(), String::new(), legend()?, String::new()];
            let top = top.unwrap_or_default();
            lines.splice(top..top, new);
        }
        let mut last_heading = None;
        let mut out = Vec::new();
        for line in &lines {
            last_heading = heading(line).or(last_heading);
            out.push(match Directive::read(line) {
                Some(directive) => {
                    let found = self.replace(directive, last_heading, &entries, page, shown);
                    found.map_err(in_page)?
                }
                None => line.clone(),
            });
        }
        let text = out.join("\n");
        let has_legend = text.contains("class=\"legend\"");
        let explains_marks = self.options.topics.get("page:marks");
        let explains_marks = explains_marks.is_some_and(|place| split(place).0 == page.path);
        if text.contains("class=\"ev\"")
            && !has_legend
            && !explains_marks
            && text.starts_with("# ")
            && let Some((title, rest)) = text.split_once('\n')
        {
            return Ok(format!("{title}\n\n{}\n{rest}", legend()?));
        }
        Ok(text)
    }

    /// The first entry on a page, if one of all its entries has two views.
    fn first_entry_with_views(&self, lines: &[String]) -> Option<usize> {
        let mut first = None;
        let mut has_views = false;
        for (index, line) in lines.iter().enumerate() {
            has_views |= match Directive::read(line) {
                Some(Directive::Routine(_)) => true,
                Some(Directive::Format(name)) => {
                    let format = self.layouts.definitions.formats.get(name);
                    format.is_some_and(|format| has_rust_view(&format.content))
                }
                _ => continue,
            };
            first = first.or(Some(index));
        }
        first.filter(|_| has_views)
    }

    fn replace(
        &self,
        directive: Directive<'_>,
        heading: Option<&str>,
        entries: &Entries<'_>,
        page: &'a Page,
        shown: &mut IndexMap<&'a str, &'a str>,
    ) -> Result<String, PageError> {
        let Definitions {
            routines,
            formats,
            types,
            ..
        } = self.layouts.definitions;
        let mut once = |name: &'a str, wanted: &str| {
            if heading != Some(wanted) {
                let message = format!("{name} needs a heading `## {wanted}` right before it");
                return Err(PageError::new(message));
            }
            match shown.insert(name, &page.path) {
                Some(first) => Err(PageError::new(format!("{name} is on {first} already"))),
                None => Ok(()),
            }
        };
        let unknown = |name: &str| PageError::new(format!("no definition of {name}"));
        match directive {
            Directive::Routine(name) => {
                let (name, document) = routines.get_key_value(name).ok_or_else(|| unknown(name))?;
                once(name, name)?;
                let entry = entries.routine(&document.content.routine);
                entry.map_err(|error| error.of(name))
            }
            Directive::Format(name) => {
                let (name, document) = formats.get_key_value(name).ok_or_else(|| unknown(name))?;
                once(name, &words(name))?;
                let entry = entries.format(&document.content);
                entry.map_err(|error| error.of(name))
            }
            Directive::Types => {
                let types = types.iter().map(|(name, document)| {
                    let entry = entries.ty(&document.content);
                    let entry = entry.map_err(|error| error.of(name))?;
                    Ok(format!("## {name}\n\n{entry}"))
                });
                Ok(types.collect::<Result<Vec<_>, PageError>>()?.join("\n\n"))
            }
            Directive::Pages => entries.pages(),
            Directive::Routines => {
                entries.all_routines(self.table, &self.options.subsystems, &self.not_typed)
            }
            Directive::Unknowns => {
                entries.unknowns(&self.by_subject(routines.keys().map(String::as_str)))
            }
            Directive::OurServer(status) => {
                let notes = self.notes.iter();
                let names = notes.filter(|(_, note)| note.status == status);
                let subjects = self.by_subject(names.map(|(name, _)| *name));
                if subjects.is_empty() {
                    let message = format!("no note of our server starts with `{status}`");
                    return Err(PageError::new(message));
                }
                notes::listed(&entries.view, &self.notes, &subjects)
            }
        }
    }

    /// The routines by subject, both in the order of the book: the title of each subject's page, and its routines. The pages of a
    /// subject are in the folder with the name of that page.
    fn by_subject<'n>(&self, names: impl Iterator<Item = &'n str>) -> Vec<(String, Vec<&'n str>)> {
        let places = &self.places.named;
        let mut names: Vec<_> = names.collect();
        names.sort_by_key(|name| places.get_index_of(*name));
        let mut subjects: IndexMap<&str, Vec<&str>> = IndexMap::new();
        for name in names {
            // A routine without a place is told as missing.
            if let Some(place) = places.get(name) {
                let subject = folder(split(place).0);
                subjects.entry(subject).or_default().push(name);
            }
        }
        let title = |folder: &str| {
            let path = format!("{folder}.md");
            let page = self.pages.iter().find(|page| page.path == path);
            page.map_or_else(|| folder.to_owned(), |page| page.name.clone())
        };
        subjects
            .into_iter()
            .map(|(folder, routines)| (title(folder), routines))
            .collect()
    }
}

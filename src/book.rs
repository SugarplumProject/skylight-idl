//! A preprocessor of mdBook that puts the definitions into the pages of a book.
//!
//! A page names what it wants, each on a line of its own:
//!
//! ```text
//! {{routine CreateWindow}}   the entry of a routine, under a heading `## CreateWindow` that the page writes itself
//! {{format EventStream}}     a shared format, under a heading `## Event stream`
//! {{pages}}                  which request hands out which shared page
//! {{types}}                  every type, with their headings
//! {{routines}}               every routine of the message table, by its id, with how we know it
//! {{our-server recorded}}    the routines whose "Our server" note starts with that word, and what it says
//! {{unknowns}}               everything that the definitions call unknown
//! {{find}}                   every name with a link to its place, at an anchor with that name
//! ```
//!
//! On every page, `[mac]`, `[binary]`, `[run]`, `[inferred]` and `[public]` become the marks of how we know something. A page with
//! marks also gets the legend: under its title, or before the first entry that has two views. The page that explains the marks has
//! none. On a page with entries, an "Our server" or an "Apps" note gets its label.
//!
//! The options are in `book.toml`, see [`Options`].

mod aside;
mod directives;
mod examples;
mod find;
mod formats;
mod html;
mod index;
mod links;
mod marks;
mod not_typed;
mod notes;
mod options;
mod panels;
mod parts;
mod routines;
mod rust_view;
mod said;
mod show;
mod site;
mod types;
mod unknowns;

pub use options::{Options, Subsystem};

use std::path::Path;

use serde_json::Value as Json;
use site::{Page, Site};

use crate::checks::check_all;
use crate::diagnostic::Diagnostic;
use crate::folder::{Loaded, Problem, load};
use crate::layout::{Layouts, Misfit};

/// What a page can't show, with the page or the definition that it is about.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct PageError(String);

impl From<Misfit> for PageError {
    fn from(Misfit(message): Misfit) -> Self {
        Self(message)
    }
}

impl From<Diagnostic> for PageError {
    fn from(error: Diagnostic) -> Self {
        Self(error.message)
    }
}

impl PageError {
    fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }

    /// The same with the name of what it is about.
    fn of(self, name: &str) -> Self {
        Self(format!("{name}: {}", self.0))
    }
}

/// Why there is no book.
#[derive(Clone, Debug, thiserror::Error)]
pub enum BookError {
    /// The definitions are wrong. There is at least one problem.
    #[error("the definitions are wrong")]
    Definitions(Vec<Problem>),
    /// The pages don't fit the definitions.
    #[error(transparent)]
    Page(#[from] PageError),
    /// This is not what mdBook sends.
    #[error("can't read what mdBook sent: {0}")]
    Input(String),
}

/// Whether the pages can be for this renderer of mdBook. They have HTML in them.
#[must_use]
pub fn supports(renderer: &str) -> bool {
    renderer == "html"
}

/// Takes what mdBook sends to a preprocessor, and gives the book with its new pages as mdBook wants it back.
///
/// # Errors
///
/// If the definitions are wrong, or if a page wants something that is not there.
pub fn preprocess(input: &str) -> Result<String, BookError> {
    let bad_input = |message: &str| BookError::Input(message.to_owned());
    let input: Json =
        serde_json::from_str(input).map_err(|error| BookError::Input(error.to_string()))?;
    let Json::Array(parts) = input else {
        return Err(bad_input("it is no list"));
    };
    let Ok([context, mut book]) = <[Json; 2]>::try_from(parts) else {
        return Err(bad_input("it is no pair"));
    };
    let root = context["root"].as_str().unwrap_or_default();
    let options = &context["config"]["preprocessor"]["definitions"];
    let options = Options::read(options)
        .map_err(|error| BookError::Input(format!("[preprocessor.definitions]: {error}")))?;

    let mut pages = Vec::new();
    let items = book
        .get_mut("items")
        .ok_or_else(|| bad_input("the book has no `items`"))?;
    each_chapter(items, &mut |chapter| {
        let text = |key: &str| chapter[key].as_str().unwrap_or_default().to_owned();
        // A chapter that is not written yet has no file.
        if chapter["path"].is_string() {
            pages.push(Page {
                name: text("name"),
                path: text("path"),
                content: text("content"),
            });
        }
    });
    let mut contents = contents(Path::new(root), &options, &pages)?.into_iter();
    each_chapter(items, &mut |chapter| {
        if chapter["path"].is_string()
            && let Some(content) = contents.next()
        {
            chapter["content"] = content.into();
        }
    });
    Ok(book.to_string())
}

/// Every chapter, before those that are below it.
fn each_chapter(items: &mut Json, each: &mut impl FnMut(&mut Json)) {
    for item in items.as_array_mut().into_iter().flatten() {
        // The others are separators and the titles of parts.
        if let Some(chapter) = item.get_mut("Chapter") {
            each(chapter);
            if let Some(below) = chapter.get_mut("sub_items") {
                each_chapter(below, each);
            }
        }
    }
}

/// The new text of each page.
fn contents(root: &Path, options: &Options, pages: &[Page]) -> Result<Vec<String>, BookError> {
    let table = options.table.as_ref().map(|table| root.join(table));
    let Loaded {
        definitions, table, ..
    } = load(&root.join(&options.definitions), table.as_deref()).map_err(BookError::Definitions)?;
    let problems = check_all(&definitions, &table);
    if !problems.is_empty() {
        let problems = problems.into_iter();
        let problems = problems.map(|(file, errors)| Problem::InFile {
            file: file.clone(),
            errors,
        });
        return Err(BookError::Definitions(problems.collect()));
    }
    let layouts = Layouts::new(&definitions);
    let site = Site::new(options, &layouts, &table, pages)?;
    Ok(site.contents()?)
}

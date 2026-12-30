//! The page that has every name with its place, for links from elsewhere that know only the name.

use super::PageError;
use super::html::{block, classed, escape, link, with};
use super::links::View;
use super::show::{topic, words};
use crate::definitions::Definitions;

/// The kinds of topics that somebody can link to. The others are for the pages of the book itself.
const TOPICS: [&str; 3] = ["flow:", "format:", "note:"];

/// A list with a title. Each item has its anchor, which is the target of a link, and its text.
fn list(
    view: &View<'_>,
    title: &str,
    mut names: Vec<(String, String)>,
) -> Result<[String; 2], PageError> {
    names.sort();
    let items = names.iter().map(|(target, says)| {
        let shown = link(&view.link(target)?, escape(says));
        Ok(with("li", &[("id", target.as_str())], shown))
    });
    let items = items.collect::<Result<String, PageError>>()?;
    Ok([classed("p", "label", title), classed("ul", "find", items)])
}

/// Every routine, type, format and topic. The anchor of a format is that of its topic, because a type can have the same name.
pub(super) fn find(view: &View<'_>, definitions: &Definitions) -> Result<String, PageError> {
    let same = |name: &String| (name.clone(), name.clone());
    let formats = definitions.formats.keys();
    let formats: Vec<_> = formats.map(|name| (topic(name), words(name))).collect();
    let is_other = |topic: &&String| {
        TOPICS.iter().any(|kind| topic.starts_with(kind))
            && !formats.iter().any(|(format, _)| format == *topic)
    };
    let topics = view.places.topics.keys().filter(is_other);
    let topics = topics.map(same).collect();
    let lists = [
        list(
            view,
            "Routines",
            definitions.routines.keys().map(same).collect(),
        )?,
        list(view, "Types", definitions.types.keys().map(same).collect())?,
        list(view, "Shared formats", formats)?,
        list(view, "Topics", topics)?,
    ];
    block(&lists.concat())
}

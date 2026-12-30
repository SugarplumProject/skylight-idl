//! The notes of the pages: "Our server" says what Sugarplum does with a routine, and "Apps" which apps send it, and when.

use indexmap::IndexMap;

use super::PageError;
use super::directives::{Directive, first_word};
use super::html::classed;
use super::links::{View, address, folder, join, split};
use super::marks::with_marks;
use super::site::Page;

const START: &str = "> **Our server:** ";
const APPS: &str = "> **Apps:** ";

/// The note of a routine. Its first word is a status.
#[derive(Clone, Copy, Debug)]
pub(super) struct Note<'a> {
    pub(super) status: &'a str,
    /// What is behind the word.
    text: &'a str,
    /// The page that has it.
    page: &'a str,
}

/// The notes of all routines. That of a format or of a part of an entry is about something else, and has no status.
pub(super) fn find<'a>(
    pages: &'a [Page],
    statuses: &[String],
) -> Result<IndexMap<&'a str, Note<'a>>, PageError> {
    let mut notes = IndexMap::new();
    for page in pages {
        // The routine whose entry this is.
        let mut routine = None;
        for line in page.content.lines() {
            if let Some(directive) = Directive::read(line) {
                routine = match directive {
                    Directive::Routine(name) => Some(name),
                    _ => None,
                };
            } else if line.starts_with('#') || line.starts_with("{{") {
                routine = None;
            } else if let Some(text) = line.strip_prefix(START)
                && let Some(routine) = routine.take()
                && let Some((status, text)) = first_word(text)
            {
                if !statuses.iter().any(|known| known == status) {
                    return Err(PageError::new(format!(
                        "{}: the note of {routine} starts with `{status}`, not with {}",
                        page.path,
                        statuses.join(", ")
                    )));
                }
                let text = text.strip_prefix(['.', ',', ':']).unwrap_or(text);
                let note = Note {
                    status,
                    text: text.trim_start_matches([' ', '\t']),
                    page: &page.path,
                };
                notes.insert(routine, note);
            }
        }
    }
    Ok(notes)
}

/// A note with its first words as a label, or `None` for a line that is none.
pub(super) fn labeled(line: &str) -> Option<String> {
    if let Some(text) = line.strip_prefix(APPS) {
        let label = classed("span", "pill apps", "Apps");
        return Some(format!("<div class=\"apps\">\n\n{label} {text}\n\n</div>"));
    }
    let (status, text) = first_word(line.strip_prefix(START)?)?;
    let text = text.strip_prefix('.')?.trim_start_matches([' ', '\t']);
    let says = format!("Our server: {status}");
    let label = classed("span", &format!("pill server {status}"), says);
    Some(format!(
        "<div class=\"our-server\">\n\n{label} {text}\n\n</div>"
    ))
}

/// A link to an issue at the start of a text, and what is behind it.
fn issue(text: &str) -> Option<(&str, &str)> {
    let is_number = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    let (number, rest) = text.strip_prefix("[#")?.split_once("](")?;
    let (address, rest) = rest.split_once(')')?;
    let (_, last) = address.rsplit_once("/issues/")?;
    let length = text.len() - rest.len();
    (is_number(number) && is_number(last)).then_some((&text[..length], rest))
}

/// The text without its links to issues, and these.
fn without_issues(text: &str) -> (String, Vec<&str>) {
    let mut out = String::new();
    let mut issues = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("[#") {
        let (before, from) = rest.split_at(at);
        if let Some((issue, behind)) = issue(from) {
            out += before.trim_end();
            issues.push(issue);
            rest = behind.strip_prefix('.').unwrap_or(behind);
        } else {
            out += before;
            out += "[#";
            rest = &from[2..];
        }
    }
    (out + rest, issues)
}

/// The Markdown of one page as another page can have it: its links go to the same places.
fn moved(text: &str, source: &str, page: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, behind)) = rest.split_once("](") {
        out += before;
        out += "](";
        rest = behind;
        let is_elsewhere = first_word(rest).is_some_and(|(_, behind)| behind.starts_with(':'));
        if let Some((place, behind)) = rest.split_once(')')
            && !is_elsewhere
            && !place.is_empty()
        {
            let (path, anchor) = split(place);
            let path = if path.is_empty() {
                source.to_owned()
            } else {
                join(folder(source), path)
            };
            out += &address(page, &(path + anchor));
            out += ")";
            rest = behind;
        }
    }
    with_marks(&(out + rest))
}

/// The notes with one status, in Markdown: the routine, what the note says after its word, and its issues. `subjects` has the
/// routines with it by subject.
pub(super) fn listed(
    view: &View<'_>,
    notes: &IndexMap<&str, Note<'_>>,
    subjects: &[(String, Vec<&str>)],
) -> Result<String, PageError> {
    let mut out = String::new();
    for (title, routines) in subjects {
        out += &format!("{}\n\n", classed("p", "label", title));
        for name in routines {
            let Some(note) = notes.get(name) else {
                continue;
            };
            let (text, issues) = without_issues(note.text);
            let line = format!(
                "- [{name}]({}): {} {}",
                view.link(name)?,
                moved(&text, note.page, view.page),
                issues.join(" ")
            );
            out += line.trim_end();
            out += "\n";
        }
        out += "\n";
    }
    Ok(format!("<div class=\"notes\">\n\n{out}</div>"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_to_an_issue_is_taken_out() {
        let issue = "[#7](https://example.org/issues/7)";
        assert_eq!(
            without_issues(&format!("As [#x](y). {issue}. Or {issue}, so.")),
            ("As [#x](y). Or, so.".to_owned(), vec![issue, issue])
        );
    }

    #[test]
    fn a_note_gets_a_label() {
        let shown = labeled("> **Our server:** done. All.").unwrap();
        assert!(shown.contains("<span class=\"pill server done\">Our server: done</span> All."));
        let shown = labeled("> **Apps:** One asks.").unwrap();
        assert!(shown.contains("<span class=\"pill apps\">Apps</span> One asks."));
        for other in [
            "> **Our server:** done, all.",
            "> **Others:** done.",
            "Apps:",
        ] {
            assert_eq!(labeled(other), None);
        }
    }

    #[test]
    fn a_link_goes_to_the_same_place_from_another_page() {
        let text = "[a](b.md#x), [c](#y), [d](../e.md), [f](https://example.org) and [g]()";
        assert_eq!(
            moved(text, "r/w/one.md", "more/list.md"),
            "[a](../r/w/b.md#x), [c](../r/w/one.md#y), [d](../r/e.md), [f](https://example.org) and [g]()"
        );
    }

    #[test]
    fn a_heading_ends_an_entry() {
        let page = |content: &str| {
            [Page {
                name: String::new(),
                path: "a.md".to_owned(),
                content: content.to_owned(),
            }]
        };
        let statuses = ["done".to_owned()];
        let pages = page(
            "{{routine A}}\n\nText.\n\n> **Our server:** done, as [b](c).\n> **Our server:** other.\n",
        );
        let notes = find(&pages, &statuses).unwrap();
        assert_eq!((notes["A"].status, notes["A"].text), ("done", "as [b](c)."));
        for other in [
            "{{routine A}}\n### Part\n> **Our server:** other.",
            "{{format A}}\n> **Our server:** other.",
        ] {
            assert!(find(&page(other), &statuses).unwrap().is_empty());
        }
        let pages = page("{{routine A}}\n> **Our server:** other.");
        let error = find(&pages, &statuses);
        assert_eq!(
            error.unwrap_err().to_string(),
            "a.md: the note of A starts with `other`, not with done"
        );
    }
}

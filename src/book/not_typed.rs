//! The page about the routines that were seen and have no definition.

use indexmap::IndexMap;

use super::PageError;
use super::marks::from_word;
use super::site::Page;
use crate::definitions::{Definitions, Table};
use crate::words::Evidence;

/// The routines in the tables of the page, each with how we know it. The text above a table has the mark for all its rows.
pub(super) fn read<'a>(
    page: &'a Page,
    definitions: &Definitions,
    table: &Table,
) -> Result<IndexMap<&'a str, Evidence>, PageError> {
    /// The first mark in a text that is about seeing a routine.
    fn first_mark(text: &str) -> Option<Evidence> {
        let words = text.split('[').skip(1);
        let mut marks = words.filter_map(|word| from_word(word.split_once(']')?.0));
        marks.find(|mark| !matches!(mark, Evidence::Inferred | Evidence::Header))
    }

    /// The id and the name in a row.
    fn row(line: &str) -> Option<(&str, &str)> {
        let mut cells = line.strip_prefix("| ")?.split(" | ");
        let (id, name) = (cells.next()?, cells.next()?);
        let name = name.trim_end_matches([' ', '|']);
        let is_number = !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit());
        is_number.then_some((id, name))
    }

    let mut found = IndexMap::new();
    let blocks: Vec<_> = page.content.split("\n\n").collect();
    for blocks in blocks.windows(2) {
        let [text, rows] = blocks else { continue };
        for (id, name) in rows.lines().filter_map(row) {
            let error = |message: String| Err(PageError::new(format!("{}: {message}", page.path)));
            let Some(mark) = first_mark(text) else {
                return error(format!("the text above the table with {name} has no mark"));
            };
            if definitions.routines.contains_key(name) {
                return error(format!("{name} has a definition, so it is typed"));
            }
            let own = table.rows.get(name).map(|row| row.id.to_string());
            if own.as_deref() != Some(id) {
                return error(format!("the message table has no {name} with the id {id}"));
            }
            found.insert(name, mark);
        }
    }
    Ok(found)
}

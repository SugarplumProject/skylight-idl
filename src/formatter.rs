//! Writes a file in the one form that it has (section 11 of the specification).

mod declarations;
mod fill;
mod front;
mod items;
mod writer;

use crate::ast::{Content, File};
use fill::Line;
use writer::{Above, Writer};

/// The file as text. Formatting that again changes nothing, and what the file says and its comments are the same.
#[must_use]
pub fn format(file: &File) -> String {
    let mut writer = Writer::default();
    let mut above = Above::Opening;
    writer.comments(&file.content.before, &mut above);
    writer.author_line(file.content.empty_line, above);
    match &file.content.value {
        Content::Version(version) => {
            let word = crate::words::Keyword::Syntax;
            writer.fill(&Line::from(format!("{word} {};", version.spelling)));
        }
        Content::Item(item) => writer.item(item),
    }
    let mut above = writer.behind(file.content.behind.as_ref(), Above::Block);
    writer.comments(&file.end, &mut above);
    writer.finish()
}

//! Collects the lines, with the comments and the empty lines between them (F1, F4, F15).

use super::fill::{Line, WIDTH, width, words};
use crate::ast::{Comment, Entry, List, Text};

/// What is above the place where something is written next.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Above {
    /// An opening brace, or the start of the file.
    Opening,
    Comment,
    Declaration,
    Block,
}

/// The file so far.
#[derive(Default)]
pub(super) struct Writer {
    lines: Vec<String>,
    /// How many braces are open.
    depth: usize,
}

impl Writer {
    /// How many spaces a line starts with (F1).
    pub(super) const fn indent(&self) -> usize {
        self.depth * 4
    }

    /// A line that never breaks.
    pub(super) fn line(&mut self, text: &str) {
        self.lines.push(format!("{:1$}{text}", "", self.indent()));
    }

    /// As many lines as it needs.
    pub(super) fn fill(&mut self, line: &Line) {
        let lines = line.filled(self.indent());
        self.lines.extend(lines);
    }

    /// Lines with `///`.
    pub(super) fn doc(&mut self, text: Option<&Text>) {
        let Some(text) = text else {
            return;
        };
        let room = WIDTH.saturating_sub(self.indent());
        let mut line = "///".to_owned();
        for word in words(&text.value) {
            // The first word stays, however long it is.
            if line.len() > 3 && width(&line) + 1 + width(word) > room {
                self.line(&line);
                "///".clone_into(&mut line);
            }
            line.push(' ');
            line.push_str(word);
        }
        self.line(&line);
    }

    /// An empty line of the author, if one can be there (F4).
    pub(super) fn author_line(&mut self, is_wanted: bool, above: Above) {
        if is_wanted && above != Above::Opening {
            self.lines.push(String::new());
        }
    }

    /// Comments on lines of their own.
    pub(super) fn comments(&mut self, comments: &[Comment], above: &mut Above) {
        for comment in comments {
            self.author_line(comment.empty_line, *above);
            self.line(&comment.text);
            *above = Above::Comment;
        }
    }

    /// The comment on the line of what was written last. Gives what is above now.
    pub(super) fn behind(&mut self, comment: Option<&Comment>, written: Above) -> Above {
        let Some(comment) = comment else {
            return written;
        };
        if let Some(last) = self.lines.last_mut() {
            last.push(' ');
            last.push_str(&comment.text);
        }
        Above::Comment
    }

    /// `{`, everything in a list, and what `close` is, such as `},`. `head` is what stands in front of the brace.
    pub(super) fn braces<T>(
        &mut self,
        head: &Line,
        list: &List<T>,
        close: &str,
        rank: impl Fn(&T) -> (Above, usize),
        mut write: impl FnMut(&mut Self, &T),
    ) {
        self.fill(&head.clone().plain("{"));
        self.depth += 1;
        let mut entries: Vec<&Entry<T>> = list.entries.iter().collect();
        entries.sort_by_key(|entry| rank(&entry.value).1);
        let mut above = Above::Opening;
        let mut before = Above::Opening;
        for entry in entries {
            let kind = rank(&entry.value).0;
            let is_block = kind == Above::Block || before == Above::Block;
            if before != Above::Opening {
                let first = entry.before.first();
                let is_wanted = first.map_or(entry.empty_line, |comment| comment.empty_line);
                if is_block || is_wanted {
                    self.lines.push(String::new());
                }
                above = Above::Opening;
            }
            self.comments(&entry.before, &mut above);
            if !entry.before.is_empty() {
                self.author_line(entry.empty_line, above);
            }
            write(self, &entry.value);
            above = self.behind(entry.behind.as_ref(), kind);
            before = kind;
        }
        self.comments(&list.end, &mut above);
        self.depth -= 1;
        self.line(close);
    }

    /// One level deeper.
    pub(super) fn deeper(&mut self, write: impl FnOnce(&mut Self)) {
        self.depth += 1;
        write(self);
        self.depth -= 1;
    }

    /// The whole text, with a line break at its end.
    pub(super) fn finish(self) -> String {
        let mut text = self.lines.join("\n");
        text.push('\n');
        text
    }
}

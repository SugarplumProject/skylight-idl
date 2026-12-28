//! The table of the server's messages, which a tool read out of the server's program.

use indexmap::IndexMap;

use crate::diagnostic::Diagnostic;
use crate::source::{Source, Span};

/// All routines of the server, also those without a definition, in the order of the file.
#[derive(Clone, Debug)]
pub struct Table {
    /// The build that it is of, which is the name of the file.
    pub build: String,
    /// The routines by their names.
    pub rows: IndexMap<String, Row>,
}

/// What the server checks before it reads a request. What was not found out is `None`.
#[derive(Clone, Debug)]
pub struct Row {
    /// The part of the server that has the routine.
    pub subsystem: String,
    /// The number of the request.
    pub id: i64,
    /// The size of the smallest request.
    pub least: Option<u64>,
    /// The size of the largest one.
    pub most: Option<u64>,
    /// Whether all requests have the same size.
    pub is_fixed: bool,
    /// Whether the request has descriptors.
    pub is_complex: Option<bool>,
    /// The size of the largest reply.
    pub most_reply: u64,
}

/// The columns that this reads. The file has more.
const COLUMNS: [&str; 8] = [
    "subsystem",
    "msgh_id",
    "routine",
    "min_request_size",
    "max_request_size",
    "request_size_kind",
    "request_complex",
    "max_reply_size",
];

impl Table {
    /// Reads the file: a line with the names of the columns, and one for each routine, with tabs between the columns. A line that
    /// starts with `#` is a comment.
    ///
    /// # Errors
    ///
    /// If a column is missing, or a line has something else than it should have. The first such line is reported.
    pub fn parse(build: &str, source: &Source) -> Result<Self, Diagnostic> {
        let mut start = 0;
        let mut lines = source.text().split_inclusive('\n').filter_map(|line| {
            let text = line.trim_end_matches(['\n', '\r']);
            let span = Span::new(start, start + text.len());
            start += line.len();
            (!text.starts_with("# ")).then_some((text, span))
        });
        let (head, head_span) = lines.next().unwrap_or_default();
        let names: Vec<_> = head.split('\t').collect();
        let mut columns = [0; COLUMNS.len()];
        for (column, wanted) in columns.iter_mut().zip(COLUMNS) {
            *column = names
                .iter()
                .position(|name| *name == wanted)
                .ok_or_else(|| {
                    Diagnostic::error(head_span, format!("the table has no column `{wanted}`"))
                })?;
        }
        let mut rows = IndexMap::new();
        for (line, span) in lines {
            let cells: Vec<_> = line.split('\t').collect();
            let [
                subsystem,
                id,
                routine,
                least,
                most,
                kind,
                complex,
                most_reply,
            ] = columns.map(|column| cells.get(column).copied().unwrap_or_default());
            let number = |text: &str| -> Result<u64, Diagnostic> {
                text.parse()
                    .map_err(|_| Diagnostic::error(span, format!("`{text}` is no number")))
            };
            let optional = |text: &str| (!text.is_empty()).then(|| number(text)).transpose();
            let row = Row {
                subsystem: subsystem.to_owned(),
                id: id
                    .parse()
                    .map_err(|_| Diagnostic::error(span, format!("`{id}` is no number")))?,
                least: optional(least)?,
                most: optional(most)?,
                is_fixed: kind == "fixed",
                is_complex: match complex {
                    "yes" => Some(true),
                    "no" => Some(false),
                    _ => None,
                },
                most_reply: number(most_reply)?,
            };
            if rows.insert(routine.to_owned(), row).is_some() {
                let message = format!("`{routine}` is there twice");
                return Err(Diagnostic::error(span, message));
            }
        }
        Ok(Self {
            build: build.to_owned(),
            rows,
        })
    }
}

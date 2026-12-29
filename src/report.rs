//! Shows errors on standard error, and remembers that there were some.

use std::io::{IsTerminal, Write};
use std::path::Path;

use skylight_idl::diagnostic::{Color, Diagnostic, Severity, render_without_place};
use skylight_idl::folder::Problem;
use skylight_idl::source::Source;

/// How many errors of one file are shown (E4).
const MOST_ERRORS: usize = 20;

pub(crate) struct Report {
    color: Color,
    errors: usize,
}

impl Report {
    /// With color only on a terminal, and only if `NO_COLOR` is not set.
    pub(crate) fn new() -> Self {
        let is_set = |name| std::env::var_os(name).is_some_and(|value| !value.is_empty());
        let is_dumb = std::env::var_os("TERM").is_some_and(|value| value == "dumb");
        let has_color = std::io::stderr().is_terminal() && !is_set("NO_COLOR") && !is_dumb;
        Self {
            color: if has_color { Color::On } else { Color::Off },
            errors: 0,
        }
    }

    /// How many errors there were so far.
    pub(crate) const fn errors(&self) -> usize {
        self.errors
    }

    pub(crate) fn show(&mut self, diagnostic: &Diagnostic, source: &Source) {
        self.errors += usize::from(diagnostic.severity == Severity::Error);
        write(&diagnostic.render(source, self.color));
    }

    /// The first errors of a file, and how many more there are (E4).
    pub(crate) fn show_all(&mut self, errors: &[Diagnostic], source: &Source) {
        for error in errors.iter().take(MOST_ERRORS) {
            self.show(error, source);
        }
        let message = match errors.len().saturating_sub(MOST_ERRORS) {
            0 => return,
            1 => "1 more error is in this file".to_owned(),
            more => format!("{more} more errors are in this file"),
        };
        self.show_without_place(&message, Some(source.name().as_ref()), None);
    }

    /// Problems with files, in the order in which they were found.
    pub(crate) fn show_problem(&mut self, problem: &Problem) {
        match problem {
            Problem::InFile { file, errors } => self.show_all(errors, file),
            Problem::Whole {
                message,
                path,
                help,
            } => self.show_without_place(message, path.as_deref(), help.as_deref()),
        }
    }

    /// The value, or nothing after its problems were shown.
    pub(crate) fn ok<T>(&mut self, result: Result<T, Vec<Problem>>) -> Option<T> {
        let show = |problems: Vec<Problem>| {
            problems
                .iter()
                .for_each(|problem| self.show_problem(problem));
        };
        result.map_err(show).ok()
    }

    /// An error of a whole file or folder.
    pub(crate) fn show_without_place(
        &mut self,
        message: &str,
        path: Option<&Path>,
        help: Option<&str>,
    ) {
        self.errors += 1;
        let path = path.map(|path| path.display().to_string());
        write(&render_without_place(
            message,
            path.as_deref(),
            help,
            self.color,
        ));
    }
}

/// With an empty line behind it. Nobody may read this any more, as in `2>&1 | head`. The exit status still tells that there was
/// an error.
fn write(text: &str) {
    let _ = std::io::stderr().write_all(format!("{text}\n").as_bytes());
}

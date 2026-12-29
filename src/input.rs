//! What the command line names: files, folders or standard input.

use std::io::Read;
use std::path::{Path, PathBuf};

use skylight_idl::ast::File;
use skylight_idl::folder::{FoundFile, Problem, Reader, read_alone, text};
use skylight_idl::source::Source;

use crate::report::Report;

/// What stands for standard input.
const STANDARD_INPUT: &str = "-";

/// One thing to read.
pub(crate) enum Input {
    Standard,
    File(FoundFile),
}

impl Input {
    pub(crate) fn path(&self) -> Option<&Path> {
        match self {
            Self::Standard => None,
            Self::File(file) => Some(&file.path),
        }
    }

    /// What the file is called in the JSON output.
    pub(crate) const fn key(&self) -> Option<&String> {
        match self {
            Self::Standard => None,
            Self::File(file) => Some(&file.key),
        }
    }
}

/// All things to read, each once, or nothing after an error with their version.
pub(crate) fn find(paths: &[PathBuf], report: &mut Report) -> Vec<Input> {
    if paths.iter().any(|path| path.as_os_str() == STANDARD_INPUT) {
        if paths.len() == 1 {
            return vec![Input::Standard];
        }
        let message = format!("`{STANDARD_INPUT}` stands alone, without other paths");
        report.show_without_place(&message, None, None);
        return Vec::new();
    }
    let mut reader = Reader::new();
    let files = reader.find(paths).unwrap_or_default();
    for problem in reader.take_problems() {
        report.show_problem(&problem);
    }
    files.into_iter().map(Input::File).collect()
}

/// Reads a file and checks it alone. If it has an error, that is reported.
pub(crate) fn read_one(input: &Input, report: &mut Report) -> Option<(Source, File)> {
    fn read_standard() -> Result<(Source, File), Problem> {
        let mut bytes = Vec::new();
        let result = std::io::stdin().read_to_end(&mut bytes).map(|_| bytes);
        let source = text("<stdin>".to_owned(), result)?;
        let file = read_alone(&source, None)?;
        Ok((source, file))
    }

    let result = match input {
        Input::Standard => read_standard().map_err(|problem| vec![problem]),
        Input::File(file) => {
            let mut reader = Reader::new();
            let read = reader.read_definition(file);
            read.ok_or_else(|| reader.take_problems())
        }
    };
    report.ok(result)
}

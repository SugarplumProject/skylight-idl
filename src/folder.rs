//! Reads the files of definitions from a disk: a whole folder with the table beside it by [`load`], or some files by a [`Reader`].
//!
//! ```no_run
//! use skylight_idl::folder::load;
//!
//! match load("definitions".as_ref(), None) {
//!     Ok(loaded) => println!("{} routines", loaded.definitions.routines.len()),
//!     Err(problems) => {
//!         for problem in &problems {
//!             eprintln!("{problem}");
//!         }
//!     }
//! }
//! ```

mod files;

pub use files::{FoundFile, Reader, read_alone, text};

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::definitions::{Definitions, Table};
use crate::diagnostic::Diagnostic;
use crate::source::{Position, Source};

/// The file that a folder with all definitions has.
pub const RECORDINGS: &str = "recordings.toml";
const COUNTS: &str = "counts";
const VECTORS: &str = "vectors";
const TOML: &str = "toml";
const TABLE: &str = "tsv";

/// Something that is wrong with files. As a text, it is the first error of a file and how many more there are.
#[derive(Clone, Debug, thiserror::Error)]
pub enum Problem {
    /// Some places in one file are wrong.
    #[error("{}", first_of(file, errors))]
    InFile {
        /// The file.
        file: Source,
        /// What is wrong in it. There is at least one.
        errors: Vec<Diagnostic>,
    },
    /// A whole file or folder is wrong, or is missing.
    #[error("{}{message}", path.as_ref().map(|path| format!("{}: ", path.display())).unwrap_or_default())]
    Whole {
        /// What is wrong, as in a [`Diagnostic`].
        message: String,
        /// The file or the folder.
        path: Option<PathBuf>,
        /// How to go on.
        help: Option<String>,
    },
}

/// The first error of a file with its place, and how many more there are.
fn first_of(file: &Source, errors: &[Diagnostic]) -> String {
    let Some(first) = errors.first() else {
        return file.name().to_owned();
    };
    let Position { line, column } = file.position(first.primary.span.start);
    let more = match errors.len() - 1 {
        0 => String::new(),
        more => format!(" (and {more} more in this file)"),
    };
    format!("{}:{line}:{column}: {first}{more}", file.name())
}

impl Problem {
    fn in_file(file: &Source, errors: Vec<Diagnostic>) -> Self {
        let file = file.clone();
        Self::InFile { file, errors }
    }

    fn of_path(path: &Path, message: impl Into<String>) -> Self {
        Self::Whole {
            message: message.into(),
            path: Some(path.to_owned()),
            help: None,
        }
    }

    fn unreadable(path: &Path, error: &std::io::Error) -> Self {
        Self::of_path(path, format!("can't read this: {error}"))
    }

    /// The same with a line that says how to go on. Errors with a place have their own.
    #[must_use]
    pub fn with_help(mut self, text: impl Into<String>) -> Self {
        if let Self::Whole { help, .. } = &mut self {
            *help = Some(text.into());
        }
        self
    }
}

/// Everything in a folder of definitions, and the table beside it.
#[derive(Clone, Debug)]
pub struct Loaded {
    /// The definitions.
    pub definitions: Definitions,
    /// The table of the server's messages.
    pub table: Table,
    /// Each file that was read, for a build script that has to run again if one changes. One that is added later changes the
    /// folder that it is in.
    pub files: Vec<PathBuf>,
}

/// Whether this is a folder with everything, and not only one with some files.
#[must_use]
pub fn has_everything(path: &Path) -> bool {
    path.join(RECORDINGS).is_file()
}

/// That the recordings of a folder are missing, which makes it one without everything.
#[must_use]
pub fn without_recordings(folder: &Path) -> Problem {
    let message = format!("no `{RECORDINGS}` in this folder, so it has not all definitions");
    Problem::of_path(folder, message)
}

/// Reads all definitions, and the table: the one `.tsv` file beside the folder, or the one behind the path `table`. Each file is
/// checked alone, and [`check_all`](crate::checks::check_all) compares them.
///
/// # Errors
///
/// Everything that is wrong with single files and folders.
pub fn load(folder: &Path, table: Option<&Path>) -> Result<Loaded, Vec<Problem>> {
    if !has_everything(folder) {
        return Err(vec![without_recordings(folder)]);
    }
    let mut reader = Reader::new();
    let table = read_table(folder, table, &mut reader);
    let definitions = read_definitions(folder, &mut reader);
    match (definitions, table) {
        (Some(definitions), Some(table)) if reader.problems() == 0 => Ok(Loaded {
            definitions,
            table,
            files: reader.into_files(),
        }),
        _ => Err(reader.take_problems()),
    }
}

fn read_definitions(folder: &Path, reader: &mut Reader) -> Option<Definitions> {
    let files = reader.find(&[folder.to_owned()])?;
    let recordings = reader.read(&folder.join(RECORDINGS));
    let definitions = recordings.and_then(|recordings| {
        let definitions = Definitions::new(recordings.clone());
        ok(definitions, &recordings, reader)
    });
    // After an error, the other files are still read for theirs.
    let mut definitions = match definitions {
        Some(definitions) => definitions,
        None => Definitions::new(Source::new(RECORDINGS, "")).ok()?,
    };
    for found in &files {
        if let Some((source, file)) = reader.read_definition(found) {
            let below = folder_below(folder, &found.path);
            let added = definitions.add(&below, source.clone(), file);
            ok(added, &source, reader);
        }
    }
    for name in ["routines", "types", "formats"] {
        for path in toml_files(&folder.join(name), reader) {
            let message = "this is not read: the definitions are `.sky` files now";
            reader.found(Problem::of_path(&path, message));
        }
    }
    for path in toml_files_in(folder, COUNTS, reader) {
        if let Some(source) = reader.read(&path) {
            let added = definitions.add_counts(&stem(&path), source.clone());
            ok(added, &source, reader);
        }
    }
    for path in toml_files_in(folder, VECTORS, reader) {
        if let Some(source) = reader.read(&path) {
            let added = definitions.add_vectors(&stem(&path), source.clone());
            ok(added, &source, reader);
        }
    }
    Some(definitions)
}

/// The path of a file's folder below that of the definitions.
fn folder_below(definitions: &Path, file: &Path) -> String {
    let folder = file.parent();
    let below = folder.and_then(|folder| folder.strip_prefix(definitions).ok());
    let names = below.into_iter().flat_map(Path::iter);
    let names: Vec<_> = names.map(OsStr::to_string_lossy).collect();
    names.join("/")
}

/// The value, or nothing after its error was noted.
fn ok<T>(result: Result<T, Diagnostic>, source: &Source, reader: &mut Reader) -> Option<T> {
    reader.ok(result.map_err(|error| Problem::in_file(source, vec![error])))
}

/// The name of a file without its extension.
fn stem(path: &Path) -> String {
    let stem = path.file_stem().unwrap_or_default();
    stem.to_string_lossy().into_owned()
}

/// The TOML files in a folder, which does not have to be there.
fn toml_files(folder: &Path, reader: &mut Reader) -> Vec<PathBuf> {
    let mut files = Vec::new();
    if folder.is_dir() {
        reader.collect(folder, TOML, &mut files);
    }
    files
}

/// The TOML files of the folder with this name. One in a folder below it is a problem.
fn toml_files_in(definitions: &Path, name: &str, reader: &mut Reader) -> Vec<PathBuf> {
    let folder = definitions.join(name);
    let mut files = toml_files(&folder, reader);
    files.retain(|path| {
        let is_there = path.parent() == Some(&folder);
        if !is_there {
            let message = format!("this is not read: the files are in `{name}/` itself");
            reader.found(Problem::of_path(path, message));
        }
        is_there
    });
    files
}

/// The table that was asked for, or the only one beside the folder.
fn read_table(folder: &Path, given: Option<&Path>, reader: &mut Reader) -> Option<Table> {
    fn find_table(folder: &Path, reader: &mut Reader) -> Option<PathBuf> {
        // `.` has no name, and so it does not say what it is in.
        let full = if folder.file_name().is_some() {
            folder.to_owned()
        } else {
            let full = folder.canonicalize();
            reader.ok(full.map_err(|error| Problem::unreadable(folder, &error)))?
        };
        let beside = full.parent().unwrap_or(&full);
        let here = if beside.as_os_str().is_empty() {
            Path::new(".")
        } else {
            beside
        };
        let is_table =
            |path: &PathBuf| path.extension() == Some(OsStr::new(TABLE)) && path.is_file();
        let entries = here.read_dir().into_iter().flatten().flatten();
        let entries = entries.map(|entry| beside.join(entry.file_name()));
        let mut tables: Vec<_> = entries.filter(is_table).collect();
        tables.sort();
        if let [table] = &tables[..] {
            return Some(table.clone());
        }
        let found = if tables.is_empty() {
            "no"
        } else {
            "more than one"
        };
        let message = format!("{found} `.{TABLE}` file with the table is beside the definitions");
        reader.found(Problem::of_path(here, message).with_help("name it with `--table`"));
        None
    }

    let path = match given {
        Some(path) => path.to_owned(),
        None => find_table(folder, reader)?,
    };
    let source = reader.read(&path)?;
    ok(Table::parse(&stem(&path), &source), &source, reader)
}

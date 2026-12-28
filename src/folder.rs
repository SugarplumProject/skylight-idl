//! Reads a folder with all definitions, and the table beside it.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use skylight_idl::checks::VERSION_FILE;
use skylight_idl::definitions::{Definitions, Table};
use skylight_idl::diagnostic::Diagnostic;
use skylight_idl::source::Source;

use crate::inputs::{Input, Inputs, collect, read_file};
use crate::read_one;
use crate::report::Report;

/// The file that a folder with all definitions has.
pub(crate) const RECORDINGS: &str = "recordings.toml";
const COUNTS: &str = "counts";
const VECTORS: &str = "vectors";
const TOML: &str = "toml";
const TABLE: &str = "tsv";

/// Whether this is a folder with everything, and not only one with some files.
pub(crate) fn has_everything(path: &Path) -> bool {
    path.join(RECORDINGS).is_file()
}

/// Reports the top folder of the definitions if its recordings are missing.
pub(crate) fn find_recordings(path: &Path, report: &mut Report) {
    if path.join(VERSION_FILE).is_file() && !has_everything(path) {
        let help = "to check files alone, name them or a folder below this one";
        report.show_without_place(&no_recordings(), Some(path), Some(help));
    }
}

fn no_recordings() -> String {
    format!("no `{RECORDINGS}` in this folder, so it has not all definitions")
}

/// Reads everything. What is wrong in single files is reported, and then there is nothing to go on with.
pub(crate) fn load(
    folder: &Path,
    table: Option<&Path>,
    report: &mut Report,
) -> Option<(Definitions, Table)> {
    if !has_everything(folder) {
        report.show_without_place(&no_recordings(), Some(folder), None);
        return None;
    }
    let before = report.errors();
    let table = read_table(folder, table, report);
    let definitions = read_definitions(folder, report);
    (report.errors() == before).then_some((definitions?, table?))
}

fn read_definitions(folder: &Path, report: &mut Report) -> Option<Definitions> {
    let inputs = Inputs::find(&[folder.to_owned()], report)?;
    let recordings = read_file(&folder.join(RECORDINGS), report);
    let definitions = recordings.and_then(|recordings| {
        let definitions = Definitions::new(recordings.clone());
        show(definitions, &recordings, report)
    });
    // After an error, the other files are still read for theirs.
    let mut definitions = match definitions {
        Some(definitions) => definitions,
        None => Definitions::new(Source::new(RECORDINGS, "")).ok()?,
    };
    for input in inputs.all() {
        if let Some((source, file)) = read_one(input, report) {
            let added = definitions.add(&folder_below(folder, input), source.clone(), file);
            show(added, &source, report);
        }
    }
    for name in ["routines", "types", "formats"] {
        for path in toml_files(&folder.join(name), report) {
            let message = "this is not read: the definitions are `.sky` files now";
            report.show_without_place(message, Some(&path), None);
        }
    }
    for path in toml_files_in(folder, COUNTS, report) {
        if let Some(source) = read_file(&path, report) {
            let added = definitions.add_counts(&stem(&path), source.clone());
            show(added, &source, report);
        }
    }
    for path in toml_files_in(folder, VECTORS, report) {
        if let Some(source) = read_file(&path, report) {
            let added = definitions.add_vectors(&stem(&path), source.clone());
            show(added, &source, report);
        }
    }
    Some(definitions)
}

/// The path of a file's folder below that of the definitions.
fn folder_below(definitions: &Path, input: &Input) -> String {
    let folder = input.path().and_then(Path::parent);
    let below = folder.and_then(|folder| folder.strip_prefix(definitions).ok());
    let names = below.into_iter().flat_map(Path::iter);
    let names: Vec<_> = names.map(OsStr::to_string_lossy).collect();
    names.join("/")
}

/// The value, or nothing after its error was reported.
fn show<T>(result: Result<T, Diagnostic>, source: &Source, report: &mut Report) -> Option<T> {
    result.map_err(|error| report.show(&error, source)).ok()
}

/// The name of a file without its extension.
fn stem(path: &Path) -> String {
    let stem = path.file_stem().unwrap_or_default();
    stem.to_string_lossy().into_owned()
}

/// The TOML files in a folder, which does not have to be there.
fn toml_files(folder: &Path, report: &mut Report) -> Vec<PathBuf> {
    let mut files = Vec::new();
    if folder.is_dir() {
        collect(folder, TOML, &mut files, report);
    }
    files
}

/// The TOML files of the folder with this name. One in a folder below it is reported.
fn toml_files_in(definitions: &Path, name: &str, report: &mut Report) -> Vec<PathBuf> {
    let folder = definitions.join(name);
    let mut files = toml_files(&folder, report);
    files.retain(|path| {
        let is_there = path.parent() == Some(&folder);
        if !is_there {
            let message = format!("this is not read: the files are in `{name}/` itself");
            report.show_without_place(&message, Some(path), None);
        }
        is_there
    });
    files
}

/// The table that was asked for, or the only one beside the folder.
fn read_table(folder: &Path, given: Option<&Path>, report: &mut Report) -> Option<Table> {
    fn find_table(folder: &Path, report: &mut Report) -> Option<PathBuf> {
        // `.` has no name, and so it does not say what it is in.
        let full = if folder.file_name().is_some() {
            folder.to_owned()
        } else {
            folder.canonicalize().ok()?
        };
        let beside = full.parent()?;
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
        let help = "name it with `--table`";
        report.show_without_place(&message, Some(here), Some(help));
        None
    }

    let path = match given {
        Some(path) => path.to_owned(),
        None => find_table(folder, report)?,
    };
    let source = read_file(&path, report)?;
    show(Table::parse(&stem(&path), &source), &source, report)
}

//! Finds the files that the command line names, and the version that they are written in (V1 to V4).

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};

use skylight_idl::checks::{VERSION_FILE, check};
use skylight_idl::diagnostic::Diagnostic;
use skylight_idl::parser::{VERSION, parse};
use skylight_idl::source::{Source, Span};

use crate::report::Report;

/// What stands for standard input.
const STANDARD_INPUT: &str = "-";
/// The extension of a file with a definition.
const EXTENSION: &str = "sky";

/// One thing to read.
pub(crate) enum Input {
    Standard,
    File {
        /// The path as the user would write it.
        path: PathBuf,
        /// The path below the folder with the version, without its extension.
        key: String,
    },
}

/// All things to read, each once.
pub(crate) struct Inputs(Vec<Input>);

impl Input {
    pub(crate) fn path(&self) -> Option<&Path> {
        match self {
            Self::Standard => None,
            Self::File { path, .. } => Some(path),
        }
    }

    /// `None` is standard input. The name of a file is always UTF-8.
    pub(crate) fn file_name(&self) -> Option<&str> {
        self.path()?.file_name()?.to_str()
    }

    /// What the file is called in the JSON output.
    pub(crate) const fn key(&self) -> Option<&String> {
        match self {
            Self::Standard => None,
            Self::File { key, .. } => Some(key),
        }
    }

    /// The text. If it can't be read, that is reported.
    pub(crate) fn read(&self, report: &mut Report) -> Option<Source> {
        let Some(path) = self.path() else {
            let mut bytes = Vec::new();
            let result = std::io::stdin().read_to_end(&mut bytes).map(|_| bytes);
            return source("<stdin>".to_owned(), result, report);
        };
        read_file(path, report)
    }
}

pub(crate) fn read_file(path: &Path, report: &mut Report) -> Option<Source> {
    source(path.display().to_string(), std::fs::read(path), report)
}

fn source(name: String, bytes: std::io::Result<Vec<u8>>, report: &mut Report) -> Option<Source> {
    let bytes = match bytes {
        Ok(bytes) => bytes,
        Err(error) => {
            report.show_without_place(
                &format!("can't read this: {error}"),
                Some(name.as_ref()),
                None,
            );
            return None;
        }
    };
    let error = match String::from_utf8(bytes) {
        Ok(text) => return Some(Source::new(name, text)),
        Err(error) => error,
    };
    // Up to the wrong byte the text stays the same, and there it has a character that stands for it.
    let at = error.utf8_error().valid_up_to();
    let span = Span::new(at, at + char::REPLACEMENT_CHARACTER.len_utf8());
    let source = Source::new(name, String::from_utf8_lossy(error.as_bytes()));
    report.show(&Diagnostic::error(span, "this is not UTF-8"), &source);
    None
}

impl Inputs {
    pub(crate) fn all(&self) -> impl Iterator<Item = &Input> {
        self.0.iter()
    }

    /// Finds the files and reads their version. If that has an error, nothing else is read (V4).
    pub(crate) fn find(paths: &[PathBuf], report: &mut Report) -> Option<Self> {
        if paths.iter().any(|path| path.as_os_str() == STANDARD_INPUT) {
            if paths.len() == 1 {
                return Some(Self(vec![Input::Standard]));
            }
            let message = format!("`{STANDARD_INPUT}` stands alone, without other paths");
            report.show_without_place(&message, None, None);
            return None;
        }

        let mut files = Vec::new();
        for path in paths {
            let before = files.len();
            if collect(path, EXTENSION, &mut files, report) && files.len() == before {
                report.show_without_place("no `.sky` file is in this folder", Some(path), None);
            }
        }

        let mut inputs = Vec::new();
        let mut seen = BTreeSet::new();
        // For each folder with a version whether that is fine, and the folders without one.
        let mut roots = BTreeMap::new();
        let mut without_version = BTreeSet::new();
        let mut can_go_on = true;
        for path in files {
            let full = match path.canonicalize() {
                Ok(full) => full,
                Err(error) => {
                    report.show_without_place(
                        &format!("can't read this: {error}"),
                        Some(&path),
                        None,
                    );
                    continue;
                }
            };
            // One file can have two names by a link, and only one of them can be right (C2).
            if !seen.insert((full.clone(), path.file_name().map(OsStr::to_owned))) {
                continue;
            }
            if path.file_name().and_then(OsStr::to_str).is_none() {
                report.show_without_place("the name of this file is not UTF-8", Some(&path), None);
                continue;
            }
            let folder = full.parent().unwrap_or(&full).to_owned();
            let root = folder
                .ancestors()
                .find(|folder| folder.join(VERSION_FILE).is_file());
            let Some(root) = root else {
                if without_version.insert(folder.clone()) {
                    can_go_on = false;
                    let message = format!("no `{VERSION_FILE}` in this folder or above it");
                    let help = format!(
                        "the top folder of the definitions has this file, with `syntax {VERSION};` in it"
                    );
                    let shown = path
                        .parent()
                        .filter(|parent| !parent.as_os_str().is_empty());
                    let shown = shown.unwrap_or_else(|| Path::new("."));
                    report.show_without_place(&message, Some(shown), Some(&help));
                }
                continue;
            };
            let is_fine = roots
                .entry(root.to_owned())
                .or_insert_with(|| check_version(root, &folder, &path, report));
            can_go_on &= *is_fine;
            let below = full.strip_prefix(root).unwrap_or(&full).with_extension("");
            let parts: Vec<_> = below.iter().map(OsStr::to_string_lossy).collect();
            inputs.push(Input::File {
                path,
                key: parts.join("/"),
            });
        }
        can_go_on.then_some(Self(inputs))
    }
}

/// Whether the version in the folder `root` is one that this tool knows. An error is reported. `file` in `folder` needs it.
fn check_version(root: &Path, folder: &Path, file: &Path, report: &mut Report) -> bool {
    /// The path of the version, as near to the path of the file that needs it as possible.
    fn short_path(root: &Path, folder: &Path, file: &Path) -> PathBuf {
        let full = root.join(VERSION_FILE);
        let levels = folder
            .strip_prefix(root)
            .map_or(0, |below| below.iter().count());
        let mut short = file.parent().unwrap_or(file).to_owned();
        for _ in 0..levels {
            if !short.pop() {
                return full;
            }
        }
        short.push(VERSION_FILE);
        let is_same = short.canonicalize().is_ok_and(|found| found == full);
        if is_same { short } else { full }
    }

    let Some(source) = read_file(&short_path(root, folder, file), report) else {
        return false;
    };
    let errors = match parse(&source) {
        Ok(file) => check(&file, Some(VERSION_FILE)),
        Err(error) => vec![error],
    };
    report.show_all(&errors, &source);
    errors.is_empty()
}

/// A file as it is, or all files with this extension in a folder and those below it, in the order of their names. What can't be
/// read is reported, and then this gives `false`.
pub(crate) fn collect(
    path: &Path,
    extension: &str,
    files: &mut Vec<PathBuf>,
    report: &mut Report,
) -> bool {
    /// The files and the folders in one folder.
    fn look_into(
        folder: &Path,
        extension: &str,
        folders: &mut Vec<PathBuf>,
        files: &mut Vec<PathBuf>,
    ) -> std::io::Result<()> {
        for entry in folder.read_dir()? {
            let entry = entry?;
            if entry.file_name().as_encoded_bytes().starts_with(b".") {
                continue;
            }
            let path = entry.path();
            // This does not follow a link, so there is no way to go around in circles.
            if entry.file_type()?.is_dir() {
                folders.push(path);
                continue;
            }
            let has_extension = path.extension().is_some_and(|found| found == extension);
            // Reading something else, such as a pipe, could wait forever. A link to nothing stays, as reading it gives the error.
            if has_extension && path.metadata().map_or(true, |data| data.is_file()) {
                files.push(path);
            }
        }
        Ok(())
    }

    if path.metadata().is_ok_and(|data| !data.is_dir()) {
        files.push(path.to_owned());
        return true;
    }
    let first = files.len();
    let mut errors = Vec::new();
    let mut folders = vec![path.to_owned()];
    while let Some(folder) = folders.pop() {
        if let Err(error) = look_into(&folder, extension, &mut folders, files) {
            errors.push((folder, error));
        }
    }
    files[first..].sort();
    errors.sort_by(|(one, _), (other, _)| one.cmp(other));
    for (path, error) in &errors {
        report.show_without_place(&format!("can't read this: {error}"), Some(path), None);
    }
    errors.is_empty()
}

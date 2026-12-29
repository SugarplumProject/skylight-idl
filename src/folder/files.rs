//! Finds the files of definitions, and the version that they are written in (V1 to V4).

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use super::Problem;
use crate::ast::File;
use crate::checks::{VERSION_FILE, check};
use crate::diagnostic::Diagnostic;
use crate::parser::{VERSION, parse};
use crate::source::{Source, Span};

/// The extension of a file with a definition.
const EXTENSION: &str = "sky";

/// A file with a definition, or the one with the version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundFile {
    /// The path as the user would write it.
    pub path: PathBuf,
    /// The path below the folder with the version, without its extension.
    pub key: String,
}

impl FoundFile {
    /// The name without the folder. It is always UTF-8.
    #[must_use]
    pub fn file_name(&self) -> Option<&str> {
        self.path.file_name()?.to_str()
    }
}

/// What reads files. It keeps going after a problem, so that all of them can be shown.
#[derive(Debug, Default)]
pub struct Reader {
    problems: Vec<Problem>,
    files: BTreeSet<PathBuf>,
}

impl Reader {
    /// Nothing is read yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The problems since this was last asked, in the order in which they were found.
    pub fn take_problems(&mut self) -> Vec<Problem> {
        std::mem::take(&mut self.problems)
    }

    /// How many problems there are that nobody took.
    pub(super) const fn problems(&self) -> usize {
        self.problems.len()
    }

    /// Each file that was read, once.
    pub(super) fn into_files(self) -> Vec<PathBuf> {
        self.files.into_iter().collect()
    }

    pub(super) fn found(&mut self, problem: Problem) {
        self.problems.push(problem);
    }

    /// The value, or nothing after its problem was noted.
    pub(super) fn ok<T>(&mut self, result: Result<T, Problem>) -> Option<T> {
        result.map_err(|problem| self.problems.push(problem)).ok()
    }

    /// The text of a file.
    pub fn read(&mut self, path: &Path) -> Option<Source> {
        self.files.insert(path.to_owned());
        let text = text(path.display().to_string(), std::fs::read(path));
        self.ok(text)
    }

    /// A file that was found, if nothing is wrong with it alone.
    pub fn read_definition(&mut self, file: &FoundFile) -> Option<(Source, File)> {
        let source = self.read(&file.path)?;
        let content = read_alone(&source, file.file_name());
        Some((source, self.ok(content)?))
    }

    /// Finds the files that these paths name, each once, and reads their version. If that has an error, nothing else should be
    /// read, so this gives nothing (V4).
    pub fn find(&mut self, paths: &[PathBuf]) -> Option<Vec<FoundFile>> {
        let mut files = Vec::new();
        for path in paths {
            let before = files.len();
            if self.collect(path, EXTENSION, &mut files) && files.len() == before {
                self.found(Problem::of_path(path, "no `.sky` file is in this folder"));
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
                    self.found(Problem::unreadable(&path, &error));
                    continue;
                }
            };
            // One file can have two names by a link, and only one of them can be right (C2).
            if !seen.insert((full.clone(), path.file_name().map(OsStr::to_owned))) {
                continue;
            }
            if path.file_name().and_then(OsStr::to_str).is_none() {
                self.found(Problem::of_path(
                    &path,
                    "the name of this file is not UTF-8",
                ));
                continue;
            }
            let folder = full.parent().unwrap_or(&full).to_owned();
            let root = folder
                .ancestors()
                .find(|folder| folder.join(VERSION_FILE).is_file());
            let Some(root) = root else {
                if without_version.insert(folder.clone()) {
                    can_go_on = false;
                    let shown = path
                        .parent()
                        .filter(|parent| !parent.as_os_str().is_empty());
                    let shown = shown.unwrap_or_else(|| Path::new("."));
                    let message = format!("no `{VERSION_FILE}` in this folder or above it");
                    self.found(Problem::of_path(shown, message).with_help(format!(
                        "the top folder of the definitions has this file, with `syntax {VERSION};` in it"
                    )));
                }
                continue;
            };
            let is_fine = roots
                .entry(root.to_owned())
                .or_insert_with(|| self.check_version(root, &folder, &path));
            can_go_on &= *is_fine;
            let below = full.strip_prefix(root).unwrap_or(&full).with_extension("");
            let parts: Vec<_> = below.iter().map(OsStr::to_string_lossy).collect();
            inputs.push(FoundFile {
                path,
                key: parts.join("/"),
            });
        }
        can_go_on.then_some(inputs)
    }

    /// Whether the version in the folder `root` is one that this crate knows. `file` in `folder` needs it.
    fn check_version(&mut self, root: &Path, folder: &Path, file: &Path) -> bool {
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

        let Some(source) = self.read(&short_path(root, folder, file)) else {
            return false;
        };
        let version = read_alone(&source, Some(VERSION_FILE));
        self.ok(version).is_some()
    }

    /// Adds a file as it is, or all files with this extension in a folder and those below it, in the order of their names. Gives
    /// `false` if something can't be read.
    pub(super) fn collect(
        &mut self,
        path: &Path,
        extension: &str,
        files: &mut Vec<PathBuf>,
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
                // Reading something else, such as a pipe, could wait forever. A link to nothing stays, as reading it gives the
                // error.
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
            self.found(Problem::unreadable(path, error));
        }
        errors.is_empty()
    }
}

/// The text of the bytes that were read. `name` is what messages call it.
///
/// # Errors
///
/// If reading failed, or if the bytes are not UTF-8.
pub fn text(name: String, bytes: std::io::Result<Vec<u8>>) -> Result<Source, Problem> {
    let bytes = bytes.map_err(|error| Problem::unreadable(name.as_ref(), &error))?;
    let error = match String::from_utf8(bytes) {
        Ok(text) => return Ok(Source::new(name, text)),
        Err(error) => error,
    };
    // Up to the wrong byte the text stays the same, and there it has a character that stands for it.
    let at = error.utf8_error().valid_up_to();
    let span = Span::new(at, at + char::REPLACEMENT_CHARACTER.len_utf8());
    let source = Source::new(name, String::from_utf8_lossy(error.as_bytes()));
    let error = Diagnostic::error(span, "this is not UTF-8");
    Err(Problem::in_file(&source, vec![error]))
}

/// What one file says. `file_name` is as for [`check`].
///
/// # Errors
///
/// If it can't be read, or if something is wrong with it alone.
pub fn read_alone(source: &Source, file_name: Option<&str>) -> Result<File, Problem> {
    let file = parse(source).map_err(|error| Problem::in_file(source, vec![error]))?;
    let errors = check(&file, file_name);
    if errors.is_empty() {
        Ok(file)
    } else {
        Err(Problem::in_file(source, errors))
    }
}

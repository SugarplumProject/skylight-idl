//! Counts what was seen in recordings of WindowServer, and compares the definitions with it.
//!
//! A recording is a `ws-dtrace.txt` of Sugarplum's `harness/macos-probe/ws-mig.d`, in a folder with the recording's name. The
//! recordings are private, so `check` never needs them. [`Traces::read`] reads them, [`Recorded::new`] takes their messages apart
//! with the layouts of the definitions, and that is counted or compared.

mod count;
mod samples;
mod trace;
mod verify;
mod write;

pub use samples::Recorded;

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use trace::{RecordedCall, read_calls};

use crate::definitions::Definitions;
use crate::folder::Problem;
use crate::source::Source;

/// The file in the folder of a recording.
const TRACE: &str = "ws-dtrace.txt";

/// The calls of some recordings.
#[derive(Clone, Debug)]
pub struct Traces {
    /// The calls by the name of the run.
    runs: IndexMap<String, Vec<RecordedCall>>,
    /// The runs of each recording that is there with all of them.
    recordings: IndexMap<String, Vec<String>>,
}

impl Traces {
    /// Reads recordings. A path is a `ws-dtrace.txt` or its folder.
    ///
    /// # Errors
    ///
    /// If one can't be read, if `recordings.toml` does not have it, or if only a part of the runs is there that are counted together.
    pub fn read(definitions: &Definitions, paths: &[PathBuf]) -> Result<Self, Vec<Problem>> {
        let recordings = &definitions.recordings.content;
        let mut problems = Vec::new();
        let mut runs = IndexMap::new();
        for path in paths {
            let path = if path.is_dir() {
                Cow::Owned(path.join(TRACE))
            } else {
                Cow::Borrowed(path)
            };
            match read_one(definitions, &path) {
                Ok((name, calls)) => {
                    runs.insert(name, calls);
                }
                Err(problem) => problems.push(problem),
            }
        }
        let mut complete = IndexMap::new();
        for (name, recording) in recordings {
            let mut given = recording
                .files
                .iter()
                .filter(|file| runs.contains_key(*file));
            if given.next().is_none() {
                continue;
            }
            if recording.files.iter().all(|file| runs.contains_key(file)) {
                complete.insert(name.clone(), recording.files.clone());
            } else if problems.is_empty() {
                let message = format!("`{name}` needs all of {}", recording.files.join(", "));
                problems.push(Problem::Whole {
                    message,
                    path: None,
                    help: None,
                });
            }
        }
        if problems.is_empty() {
            Ok(Self {
                runs,
                recordings: complete,
            })
        } else {
            Err(problems)
        }
    }

    /// The calls of a recording, in all of its runs. Each comes with the name of its run.
    fn calls<'t>(
        &'t self,
        runs: &'t [String],
    ) -> impl Iterator<Item = (&'t str, &'t RecordedCall)> {
        runs.iter().flat_map(|run| {
            let calls = self.runs.get(run).into_iter().flatten();
            calls.map(move |call| (run.as_str(), call))
        })
    }
}

/// One run with its name, which is that of its folder.
fn read_one(
    definitions: &Definitions,
    path: &Path,
) -> Result<(String, Vec<RecordedCall>), Problem> {
    let problem = |message: String| Problem::Whole {
        message,
        path: Some(path.to_owned()),
        help: None,
    };
    let unreadable = |error: std::io::Error| problem(format!("can't read this: {error}"));
    let whole = path.canonicalize().map_err(unreadable)?;
    let folder = whole.parent().and_then(Path::file_name);
    let name = folder.unwrap_or_default().to_string_lossy().into_owned();
    let mut all = definitions.recordings.content.values();
    if !all.any(|recording| recording.files.contains(&name)) {
        return Err(problem(format!("`recordings.toml` has no file `{name}`")));
    }
    let bytes = std::fs::read(path).map_err(unreadable)?;
    // The texts of a message are there too, and can have any bytes.
    let source = Source::new(path.display().to_string(), String::from_utf8_lossy(&bytes));
    let calls = read_calls(source.text()).map_err(|error| Problem::InFile {
        file: source.clone(),
        errors: vec![error],
    })?;
    Ok((name, calls))
}

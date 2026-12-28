//! What the tests share.

use std::collections::BTreeMap;
use std::path::Path;

use skylight_idl::checks::{check, check_all};
use skylight_idl::decode::{Call, read_vector};
use skylight_idl::definitions::{Bytes, Definitions, Table};
use skylight_idl::diagnostic::Diagnostic;
use skylight_idl::export::export;
use skylight_idl::layout::{Layouts, Length, Message, Part};
use skylight_idl::parser::parse;
use skylight_idl::source::Source;
use skylight_idl::value::Value;

/// The name of the table in the set.
pub(crate) const TABLE: &str = "made-up.tsv";
const RECORDINGS: &str = "recordings.toml";

/// The texts of all files, by their paths in the folder of the definitions.
#[derive(Clone)]
pub(crate) struct Set(BTreeMap<String, String>);

fn read(folder: &Path, below: &str, files: &mut BTreeMap<String, String>) {
    for entry in std::fs::read_dir(folder.join(below)).expect("a folder with test data") {
        let entry = entry.expect("a file");
        let name = entry.file_name().into_string().expect("a name");
        let path = if below.is_empty() {
            name
        } else {
            format!("{below}/{name}")
        };
        if entry.path().is_dir() {
            read(folder, &path, files);
        } else {
            let text = std::fs::read_to_string(entry.path()).expect("a text");
            files.insert(path, text);
        }
    }
}

impl Set {
    /// The definitions in `tests/data`.
    pub(crate) fn new() -> Self {
        let data = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data"));
        let mut files = BTreeMap::new();
        read(&data.join("definitions"), "", &mut files);
        let table = std::fs::read_to_string(data.join(TABLE)).expect("the table");
        files.insert(TABLE.to_owned(), table);
        Self(files)
    }

    pub(crate) fn text(&self, path: &str) -> String {
        self.0[path].clone()
    }

    /// The same without one of the files.
    #[track_caller]
    pub(crate) fn without(mut self, path: &str) -> Self {
        self.0.remove(path).expect("a file");
        self
    }

    /// The same with another file.
    pub(crate) fn with(mut self, path: &str, text: &str) -> Self {
        self.0.insert(path.to_owned(), text.to_owned());
        self
    }

    /// The same with another text in one place of a file.
    #[track_caller]
    pub(crate) fn replace(mut self, path: &str, old: &str, new: &str) -> Self {
        let text = self.0.get_mut(path).expect("a file");
        assert!(text.contains(old), "{old:?} is not in {path}");
        *text = text.replacen(old, new, 1);
        self
    }

    /// Everything, or what is wrong with single files.
    pub(crate) fn load(&self) -> Result<(Definitions, Table), Vec<String>> {
        let source = |path: &str| Source::new(path, self.0[path].as_str());
        let mut problems = Vec::new();
        let recordings = Definitions::new(source(RECORDINGS));
        let mut definitions = recordings.map_err(|error| vec![shown(RECORDINGS, &error)])?;
        for path in self.0.keys() {
            let source = source(path);
            let (folder, file) = path.rsplit_once('/').unwrap_or(("", path));
            let subject = folder.rsplit('/').next().unwrap_or_default();
            let (name, extension) = file.rsplit_once('.').expect("an extension");
            let added = match (extension, subject) {
                ("sky", _) => match parse(&source) {
                    Ok(parsed) => {
                        let errors = check(&parsed, Some(file));
                        problems.extend(errors.iter().map(|error| shown(path, error)));
                        definitions.add(folder, source, parsed)
                    }
                    Err(error) => Err(error),
                },
                ("toml", "counts") => definitions.add_counts(name, source),
                ("toml", "vectors") => definitions.add_vectors(name, source),
                _ => Ok(()),
            };
            problems.extend(added.err().map(|error| shown(path, &error)));
        }
        let table = Table::parse("made-up", &source(TABLE));
        let table = table.map_err(|error| vec![shown(TABLE, &error)])?;
        if problems.is_empty() {
            Ok((definitions, table))
        } else {
            Err(problems)
        }
    }

    /// Everything, which has to be fine as single files.
    #[track_caller]
    pub(crate) fn loaded(&self) -> (Definitions, Table) {
        self.load().expect("files without an error")
    }

    /// Everything that is wrong, as `path: message`.
    pub(crate) fn problems(&self) -> Vec<String> {
        let (definitions, table) = match self.load() {
            Ok(loaded) => loaded,
            Err(problems) => return problems,
        };
        let problems = check_all(&definitions, &table);
        let shown = problems.iter().flat_map(|(source, errors)| {
            assert!(!errors.is_empty());
            errors.iter().map(|error| shown(source.name(), error))
        });
        shown.collect()
    }

    /// The export as a program reads it.
    #[track_caller]
    pub(crate) fn export(&self) -> serde_json::Value {
        let (definitions, table) = self.loaded();
        match export(&definitions, &table) {
            Ok(data) => data,
            Err(problem) => panic!("{}", shown(problem.file.name(), &problem.error)),
        }
    }
}

fn shown(path: &str, error: &Diagnostic) -> String {
    format!("{path}: {}", error.message)
}

/// Changes one text in a file, and expects a problem of that file or of another one that says so.
#[track_caller]
pub(crate) fn broken(path: &str, old: &str, new: &str, expected: &str) {
    let problems = Set::new().replace(path, old, new).problems();
    assert!(
        problems.iter().any(|problem| problem.contains(expected)),
        "{expected:?} is not in {problems:#?}"
    );
}

/// The layouts of the definitions, for as long as the closure runs.
#[track_caller]
pub(crate) fn with_layouts<T>(set: &Set, run: impl FnOnce(&Layouts<'_>) -> T) -> T {
    let (definitions, _) = set.loaded();
    run(&Layouts::new(&definitions))
}

/// Each part with its offset as a reader sees it, such as `36 + 4n`.
pub(crate) fn offsets(message: &Message<'_>) -> Vec<(String, String)> {
    let offset = |part: &Part<'_>| {
        let mut text = part.at.to_string();
        for (varying, letter) in part.after.iter().zip(["n", "m", "k"]) {
            let each = match varying.each {
                1 => String::new(),
                each => each.to_string(),
            };
            text += &format!(" + {each}{letter}");
        }
        text
    };
    let parts = message.parts.iter();
    parts
        .map(|part| (part.name.clone(), offset(part)))
        .collect()
}

/// The size of a part, if it is fixed.
pub(crate) const fn size(part: &Part<'_>) -> Option<u64> {
    match part.length {
        Length::Fixed(size) => Some(size),
        Length::Varies(_) => None,
    }
}

/// What the fields of a routine's vector say.
#[track_caller]
pub(crate) fn values(set: &Set, routine: &str, vector: usize) -> BTreeMap<String, Value> {
    let (definitions, _) = set.loaded();
    let layouts = Layouts::new(&definitions);
    let vector = definitions
        .vectors_of(routine)
        .nth(vector)
        .expect("a vector");
    let routine = &definitions.routines[routine].content.routine;
    let Call { request, reply } = read_vector(&layouts, routine, vector).expect("its messages");
    let mut values = BTreeMap::new();
    for (part, piece) in request
        .iter()
        .chain(&reply)
        .flat_map(|message| message.parts())
    {
        values.extend(piece.value.clone().map(|value| (part.name.clone(), value)));
    }
    values
}

#[track_caller]
pub(crate) fn bytes(hex: &str) -> Vec<u8> {
    Bytes::from_hex(hex).expect("hexadecimal digits").0
}

pub(crate) fn text(text: &str) -> Value {
    Value::Text(text.to_owned())
}

pub(crate) fn list<const N: usize>(values: [Value; N]) -> Value {
    Value::List(values.into())
}

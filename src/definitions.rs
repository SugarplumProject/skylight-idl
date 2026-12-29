//! All definitions together, with what was seen in the recordings and the recorded examples.
//!
//! The routines, types and formats are in the language of this crate. These stay TOML:
//! `recordings.toml`, `counts/RECORDING.toml` and `vectors/NAME.toml`. This module reads no files itself. It takes their texts,
//! each with the name of its file.

mod counts;
mod seen;
mod status;
mod table;
mod vectors;

pub use counts::{Recording, RoutineCounts, Seen, Way};
pub use seen::{AllSeen, SeenValues};
pub use status::Status;
pub use table::{Row, Table};
pub use vectors::{Bytes, Origin, Vector};

use indexmap::IndexMap;
use serde::de::DeserializeOwned;
use toml::Spanned;

use crate::ast::{Content, File, Format, Item, Name, Routine, Type};
use crate::diagnostic::Diagnostic;
use crate::source::{Source, Span};

/// What a file says, together with its text.
#[derive(Clone, Debug)]
pub struct Document<T> {
    /// The file.
    pub source: Source,
    /// What it says.
    pub content: T,
}

/// A routine with its subject, which is the name of the folder that its file is in.
#[derive(Clone, Debug)]
pub struct FiledRoutine {
    /// The folder.
    pub subject: String,
    /// The routine.
    pub routine: Routine,
}

/// What each recording has of the routines, by their names.
pub type Counts = IndexMap<Spanned<String>, RoutineCounts>;

/// Everything in a folder of definitions, by name. The order is the one in which it was added.
#[derive(Clone, Debug)]
pub struct Definitions {
    /// The routines.
    pub routines: IndexMap<String, Document<FiledRoutine>>,
    /// The types.
    pub types: IndexMap<String, Document<Type>>,
    /// The formats.
    pub formats: IndexMap<String, Document<Format>>,
    /// The recordings.
    pub recordings: Document<IndexMap<String, Recording>>,
    /// What was seen, by recording.
    pub counts: IndexMap<String, Document<Counts>>,
    /// The examples, by the routine or the format that they are of.
    pub vectors: IndexMap<String, Document<Vec<Vector>>>,
}

impl Definitions {
    /// Nothing but the recordings. `source` is `recordings.toml`.
    ///
    /// # Errors
    ///
    /// If the file can't be read.
    pub fn new(source: Source) -> Result<Self, Diagnostic> {
        Ok(Self {
            routines: IndexMap::new(),
            types: IndexMap::new(),
            formats: IndexMap::new(),
            recordings: Document {
                content: from_toml(&source)?,
                source,
            },
            counts: IndexMap::new(),
            vectors: IndexMap::new(),
        })
    }

    /// Adds a file in the language of this crate. `folder` is the path of its folder below that of the definitions, such as
    /// `routines/windows`. The version is left out.
    ///
    /// # Errors
    ///
    /// If this is not the folder for its kind (C3), or if something of the same kind and name is there already.
    pub fn add(&mut self, folder: &str, source: Source, file: File) -> Result<(), Diagnostic> {
        /// Adds one, or gives its error.
        fn insert<T>(
            all: &mut IndexMap<String, Document<T>>,
            name: &Name,
            source: Source,
            content: T,
        ) -> Result<(), Diagnostic> {
            if let Some(first) = all.get(&name.value) {
                let message = format!("`{}` is in `{}` too", name.value, first.source.name());
                return Err(Diagnostic::error(name.span, message));
            }
            all.insert(name.value.clone(), Document { source, content });
            Ok(())
        }

        let Content::Item(item) = file.content.value else {
            return Ok(());
        };
        let name = item.name().clone();
        let subject = folder.strip_prefix("routines/");
        let subject = subject.filter(|subject| !subject.is_empty() && !subject.contains('/'));
        let (kind, wanted, is_there) = match &*item {
            Item::Routine(_) => ("routine", "routines/SUBJECT/", subject.is_some()),
            Item::Type(_) => ("type", "types/", folder == "types"),
            Item::Format(_) => ("format", "formats/", folder == "formats"),
        };
        if !is_there {
            let message = format!("the file of a {kind} is in `{wanted}`");
            return Err(Diagnostic::error(name.span, message));
        }
        match *item {
            Item::Routine(routine) => {
                let subject = subject.unwrap_or_default().to_owned();
                let content = FiledRoutine { subject, routine };
                insert(&mut self.routines, &name, source, content)
            }
            Item::Type(definition) => insert(&mut self.types, &name, source, definition),
            Item::Format(format) => insert(&mut self.formats, &name, source, format),
        }
    }

    /// Adds what was seen in one recording.
    ///
    /// # Errors
    ///
    /// If the file can't be read.
    pub fn add_counts(&mut self, recording: &str, source: Source) -> Result<(), Diagnostic> {
        let content = from_toml(&source)?;
        let document = Document { source, content };
        self.counts.insert(recording.to_owned(), document);
        Ok(())
    }

    /// Adds the examples of a routine or a format.
    ///
    /// # Errors
    ///
    /// If the file can't be read.
    pub fn add_vectors(&mut self, name: &str, source: Source) -> Result<(), Diagnostic> {
        let vectors::File { vector: content } = from_toml(&source)?;
        let document = Document { source, content };
        self.vectors.insert(name.to_owned(), document);
        Ok(())
    }

    /// The examples of a routine or a format, or nothing if it has none.
    pub fn vectors_of(&self, name: &str) -> impl Iterator<Item = &Vector> {
        self.vectors
            .get(name)
            .into_iter()
            .flat_map(|document| &document.content)
    }
}

/// What a TOML file says. The error is at the place that it is about.
fn from_toml<T: DeserializeOwned>(source: &Source) -> Result<T, Diagnostic> {
    toml::from_str(source.text()).map_err(|error| {
        let span = error.span().map(Span::from).unwrap_or_default();
        Diagnostic::error(span, error.message())
    })
}

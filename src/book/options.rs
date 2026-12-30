//! The options in `book.toml`.

use std::path::PathBuf;

use indexmap::IndexMap;
use serde::Deserialize;
use serde_json::Value as Json;

use crate::words::{PortName, Word};

/// The table `[preprocessor.definitions]` of `book.toml`. The paths start at the folder of that file. mdBook has keys of its own
/// in it, which are not here.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Options {
    /// The folder with all definitions.
    pub definitions: PathBuf,
    /// The table of the server's messages, if it is not the one `.tsv` file beside the folder.
    pub table: Option<PathBuf>,
    /// Where a `flow:`, a `format:` or a `note:` is explained: a page with its anchor, or a whole address. A format with a
    /// definition needs no entry, because the page with it is known. `page:marks` explains the marks, and `page:not-typed` has the
    /// routines that were seen and have no definition.
    #[serde(default)]
    pub topics: IndexMap<String, String>,
    /// The page of the documentation of our Rust code that can be searched. Without it the Rust view of a message has no link.
    pub rust_docs: Option<String>,
    /// The words that an "Our server" note can start with.
    #[serde(default)]
    pub statuses: Vec<String>,
    /// The parts of the message table, in the order of the list of all routines. It needs all of them.
    #[serde(default)]
    pub subsystems: Vec<Subsystem>,
}

/// A part of the message table.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Subsystem {
    /// Its name, which is the end of the one in the table without `_subsystem`.
    pub name: String,
    /// The port that serves it, or the main one of several: some routine of it has to be on that port. The messages of one without a
    /// port go to a client.
    #[serde(default, deserialize_with = "port")]
    pub port: Option<PortName>,
}

impl Subsystem {
    /// Whether it is this part of the table.
    pub(super) fn is(&self, part: &str) -> bool {
        let part = part.strip_suffix("_subsystem").unwrap_or(part);
        part.ends_with(&self.name)
    }
}

impl Options {
    pub(super) fn read(options: &Json) -> serde_json::Result<Self> {
        Self::deserialize(options)
    }
}

fn port<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<PortName>, D::Error> {
    let word = String::deserialize(deserializer)?;
    let port = PortName::from_word(&word);
    let error =
        || serde::de::Error::custom(format!("no port `{word}`: it is {}", PortName::choice()));
    port.map(Some).ok_or_else(error)
}

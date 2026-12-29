//! The words that the TOML files had for some of the words of the language (section 13 of the specification). The JSON output, the
//! export and the evidence of a vector still use them.
//!
//! This module is temporary and goes with SugarplumProject/sugarplum#225.

use crate::ast::{Level, PortKind, Senders};
use crate::words::{Access, Evidence, FormatKind, NameSource, TypeKind, Word};

/// Something with another word in the old form.
pub(crate) trait OldWord {
    fn old_word(self) -> &'static str;
}

impl OldWord for Evidence {
    fn old_word(self) -> &'static str {
        match self {
            Self::Recorded => "mac",
            Self::Binary => "binary",
            Self::Tested => "run",
            Self::Inferred => "inferred",
            Self::Header => "public",
        }
    }
}

/// The evidence with this old word.
pub(crate) fn old_evidence(word: &str) -> Option<Evidence> {
    Evidence::ALL
        .iter()
        .copied()
        .find(|evidence| evidence.old_word() == word)
}

impl OldWord for NameSource {
    fn old_word(self) -> &'static str {
        match self {
            Self::Header => "public",
            Self::Binary => "binary",
            Self::Community => "community",
        }
    }
}

impl OldWord for TypeKind {
    fn old_word(self) -> &'static str {
        match self {
            Self::Id => "id",
            Self::Enum => "enum",
            Self::Flags => "flags",
            Self::Quantity => "number",
            Self::Unit => "unit",
            Self::Struct => "struct",
            Self::Blob => "bytes",
        }
    }
}

impl OldWord for FormatKind {
    fn old_word(self) -> &'static str {
        match self {
            Self::Message => "message",
            Self::Record => "record",
            Self::Encoding => "data",
            Self::Shmem => "memory",
        }
    }
}

impl OldWord for Senders {
    fn old_word(self) -> &'static str {
        match self {
            Self::Server => "server",
            Self::Client => "client",
            Self::Both => "both",
        }
    }
}

impl OldWord for Access {
    fn old_word(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::ReadWrite => "read and write",
        }
    }
}

impl OldWord for PortKind {
    fn old_word(self) -> &'static str {
        match self {
            Self::Port => "port",
            Self::MemoryEntry => "memory entry",
            Self::Semaphore => "semaphore",
        }
    }
}

impl OldWord for Level {
    fn old_word(self) -> &'static str {
        match self {
            Self::Must => "MUST",
            Self::MustNot => "MUST NOT",
            Self::Should => "SHOULD",
            Self::ShouldNot => "SHOULD NOT",
            Self::May => "MAY",
        }
    }
}

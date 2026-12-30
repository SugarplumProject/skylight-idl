//! Every word of the language, and nothing else about it. This is the only place that knows how one is spelled: the parser, the
//! formatter and the messages take it from here.

use std::fmt;

/// A list of words, one of which can stand in some place.
pub trait Word: Copy + 'static {
    /// All of them, in the order of the specification.
    const ALL: &'static [Self];

    /// How it is written in a file.
    fn word(self) -> &'static str;

    /// The one that is written this way.
    fn from_word(word: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|each| each.word() == word)
    }

    /// All of them for a message, such as "`a`, `b` or `c`".
    fn choice() -> String {
        any_of(Self::ALL.iter().map(|each| format!("`{}`", each.word())))
    }
}

/// Things for a message, with commas and an "or".
pub(crate) fn any_of(things: impl IntoIterator<Item = String>) -> String {
    let mut things: Vec<_> = things.into_iter().collect();
    let last = things.pop().unwrap_or_default();
    if things.is_empty() {
        last
    } else {
        format!("{} or {last}", things.join(", "))
    }
}

/// An enum whose variants are words. As a text it is the word.
macro_rules! words {
    ($($(#[$doc:meta])* $name:ident { $($(#[$variant_doc:meta])* $variant:ident = $word:literal,)+ })+) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
        pub enum $name {
            $($(#[$variant_doc])* $variant,)+
        }

        impl Word for $name {
            const ALL: &'static [Self] = &[$(Self::$variant,)+];

            fn word(self) -> &'static str {
                match self {
                    $(Self::$variant => $word,)+
                }
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.word())
            }
        }
    )+};
}

words! {
    /// A word with one fixed place in the grammar.
    Keyword {
        /// Starts the file with the version.
        Syntax = "syntax",
        /// Starts a routine.
        Routine = "routine",
        /// In front of the ports of a routine.
        On = "on",
        /// Behind `->`: a reply with only a status.
        Status = "status",
        /// Behind `->`: no reply.
        None = "none",
        /// In front of who sends a format.
        From = "from",
        /// Stands for all other values.
        Others = "others",
        /// In front of the conditions of a fact.
        Holds = "holds",
        /// In front of the count of a condition.
        Count = "count",
        /// In front of the recording of a condition.
        In = "in",
        /// Turns a level around.
        Not = "not",
    }

    /// The word that starts a block.
    BlockWord {
        /// The fields of a request.
        Request = "request",
        /// The fields of a reply.
        Reply = "reply",
        /// The errors of a routine.
        Errors = "errors",
        /// The shared memory of a format.
        Page = "page",
        /// One layout of a format.
        Layout = "layout",
        /// How a thing comes and goes.
        Lifetime = "lifetime",
        /// Recorded examples of a format.
        Examples = "examples",
        /// What is known.
        Facts = "facts",
        /// What the sides have to do.
        Rules = "rules",
        /// What is not known.
        Unknowns = "unknowns",
    }

    /// The kinds of types, which start one.
    TypeKind {
        /// A number that names something.
        Id = "id",
        /// One of several values.
        Enum = "enum",
        /// Bits.
        Flags = "flags",
        /// A number that counts or measures.
        Quantity = "quantity",
        /// What a number is measured in. Each use says which number that is.
        Unit = "unit",
        /// Several fields.
        Struct = "struct",
        /// Bytes with a layout of their own.
        Blob = "blob",
    }

    /// The kinds of formats, which start one.
    FormatKind {
        /// A Mach message.
        Message = "message",
        /// A record in a stream.
        Record = "record",
        /// Bytes in a field.
        Encoding = "encoding",
        /// Shared memory.
        Shmem = "shmem",
    }

    /// How we know something (A2).
    Evidence {
        /// From the messages that were recorded on a Mac.
        Recorded = "recorded",
        /// From the code of the server or the client.
        Binary = "binary",
        /// From a run of our own.
        Tested = "tested",
        /// By a conclusion.
        Inferred = "inferred",
        /// From Apple's public headers.
        Header = "header",
    }

    /// The other attributes (A3). This is also the order in which the formatter writes them.
    AttributeWord {
        /// The text says what is not known.
        Unknown = "unknown",
        /// The text says what nobody reads.
        Ignored = "ignored",
        /// The number is no more than a number, so it has no type.
        Plain = "plain",
        /// The recordings have this error.
        InRecordings = "in_recordings",
        /// The number is shown in hexadecimal.
        Hex = "hex",
        /// The values are counted in the recordings.
        Tally = "tally",
        /// The largest value.
        Max = "max",
        /// The value that means that there is none.
        None = "none",
        /// The offset.
        Offset = "offset",
        /// The first and the last bit.
        Bits = "bits",
        /// The size is only our choice.
        OurSize = "our_size",
        /// The layout is folded.
        Folded = "folded",
        /// Apple's name.
        Apple = "apple",
        /// Where Apple's name comes from.
        Source = "source",
        /// The place of Apple's name.
        FoundIn = "found_in",
        /// The function that sends the message.
        Client = "client",
        /// Which events have the field, or the fields.
        Events = "events",
        /// Which values were seen.
        Seen = "seen",
        /// Something else to know.
        Note = "note",
    }

    /// The smallest or the largest value of a number, in place of the value itself.
    Limit {
        /// The smallest one.
        Min = "min",
        /// The largest one.
        Max = "max",
    }

    /// Where Apple's name for a type comes from.
    NameSource {
        /// A public header.
        Header = "header",
        /// The code.
        Binary = "binary",
        /// A header that other people wrote.
        Community = "community",
    }

    /// The type of a number.
    NumberType {
        /// 8 bits.
        U8 = "u8",
        /// 16 bits.
        U16 = "u16",
        /// 32 bits.
        U32 = "u32",
        /// 32 bits with a sign.
        I32 = "i32",
        /// 64 bits.
        U64 = "u64",
        /// 64 bits with a sign.
        I64 = "i64",
        /// 32 bits with a point.
        F32 = "f32",
        /// 64 bits with a point.
        F64 = "f64",
    }

    /// The other types that are part of the language and stand alone.
    PlainType {
        /// An inline string.
        Str = "str",
        /// Inline bytes.
        Bytes = "bytes",
    }

    /// The types that need `<…>`.
    GenericType {
        /// Out-of-line memory.
        Memory = "Memory",
        /// The size of another field.
        SizeOf = "SizeOf",
        /// The number of items of another field.
        CountOf = "CountOf",
        /// A port.
        Port = "Port",
        /// The port of a memory entry.
        MemoryEntry = "MemoryEntry",
        /// The port of a semaphore.
        Semaphore = "Semaphore",
        /// A big-endian number.
        Be = "Be",
        /// A yes or no.
        Bool = "Bool",
    }

    /// The right that comes with a port (T3).
    Right {
        /// It moves to the receiver.
        MoveSend = "MOVE_SEND",
        /// The receiver gets a copy.
        CopySend = "COPY_SEND",
        /// It is made from a receive right.
        MakeSend = "MAKE_SEND",
    }

    /// A port of the server (R2).
    PortName {
        /// The one that everybody finds by its name.
        Service = "service",
        /// The one of the login session.
        Session = "session",
        /// The one of a connection.
        Connection = "connection",
    }

    /// One of the two sides.
    Who {
        /// The server.
        Server = "server",
        /// The client.
        Client = "client",
    }

    /// The first word of a level (K4).
    Strength {
        /// It has to be so.
        Must = "must",
        /// It is better so.
        Should = "should",
        /// It is allowed.
        May = "may",
    }

    /// The names in a `lifetime`, in the order in which the formatter writes them.
    LifetimeKey {
        /// Who makes it.
        MadeBy = "made_by",
        /// What ends it.
        EndsWith = "ends_with",
        /// What happens after that.
        AfterEnd = "after_end",
    }

    /// The names in a `page`, in the order in which the formatter writes them.
    PageKey {
        /// The port that hands it out.
        Port = "port",
        /// Its size.
        Size = "size",
        /// How much of it is mapped.
        Mapped = "mapped",
        /// What the client may do with it.
        Access = "access",
    }

    /// What the client may do with shared memory.
    Access {
        /// Only read it.
        Read = "read",
        /// Read and write it.
        ReadWrite = "read_write",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[track_caller]
    fn check<W: Word + PartialEq + fmt::Debug>() {
        for word in W::ALL {
            // The first one with the same spelling, so this also finds two of them.
            assert_eq!(W::from_word(word.word()), Some(*word));
        }
        assert_eq!(W::from_word(""), None);
    }

    #[test]
    fn each_word_has_one_meaning_in_its_list() {
        check::<Keyword>();
        check::<BlockWord>();
        check::<TypeKind>();
        check::<FormatKind>();
        check::<Evidence>();
        check::<AttributeWord>();
        check::<Limit>();
        check::<NameSource>();
        check::<NumberType>();
        check::<PlainType>();
        check::<GenericType>();
        check::<Right>();
        check::<PortName>();
        check::<Who>();
        check::<Strength>();
        check::<LifetimeKey>();
        check::<PageKey>();
        check::<Access>();
    }

    #[test]
    fn a_choice_reads_as_a_sentence() {
        assert_eq!(Who::choice(), "`server` or `client`");
        assert_eq!(Strength::choice(), "`must`, `should` or `may`");
    }
}

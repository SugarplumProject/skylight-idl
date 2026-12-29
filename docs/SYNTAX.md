# The syntax, version 2

This is the specification of the language that the [definitions](https://github.com/SugarplumProject/skylight-protocol/tree/main/definitions) of WindowServer's messages are written in: their types, routines and formats. It replaced the TOML files that these had. The other files of the definitions stay TOML: the list of the recordings, the counts of what was seen in them, which a tool writes, and the vectors, which are mostly bytes. The design and its reasons are in [SugarplumProject/sugarplum#213](https://github.com/SugarplumProject/sugarplum/issues/213), and this first part is [SugarplumProject/sugarplum#221](https://github.com/SugarplumProject/sugarplum/issues/221). What each fact means is in the [README of the definitions](https://github.com/SugarplumProject/skylight-protocol/blob/main/definitions/README.md). This document only says how it is written.

A definition describes a message, a type or a data format of the protocol. How a client uses several of them together is not part of it: that is in the [book](https://github.com/SugarplumProject/macos-internals).

The files in [`examples/`](examples) are whole definitions in this syntax.

**How to read this document**

- A rule that a tool has to follow has a number, such as **L4**. A test can name it. All other text explains.
- **Checked** marks what a script found to be true for all 252 definitions in version 1: 190 routines, 47 types and 15 formats. [What was checked](#16-what-was-checked) says how, and [Versions](#versions) what has changed since.
- Everything else is a proposal. [Where this differs from the issue](#14-where-this-differs-from-the-issue) and [Open questions](#15-open-questions) list what still needs a decision.
- "The data" is what a file says, as the `json` command writes it. It has the form that the TOML files had.

**Contents**: [1 Overview](#1-overview) · [2 Characters and words](#2-characters-and-words) · [3 Grammar](#3-grammar) · [4 Attributes](#4-attributes) · [5 Types of fields](#5-types-of-fields) · [6 Routines](#6-routines) · [7 Types](#7-types) · [8 Formats](#8-formats) · [9 Facts, rules and unknowns](#9-facts-rules-and-unknowns) · [10 Checks](#10-checks) · [11 Formatting](#11-formatting) · [12 Versions and errors](#12-versions-and-errors) · [13 From TOML to the new form](#13-from-toml-to-the-new-form) · [14 Where this differs from the issue](#14-where-this-differs-from-the-issue) · [15 Open questions](#15-open-questions) · [16 What was checked](#16-what-was-checked)

## 1 Overview

```rust
/// Names the notification kinds the connection wants.
routine SetConnectionNotifyInterests = 29579 on connection -> status {
    request {
        /// Number of kinds. The request's size sets the limit.
        #[recorded, max = 1024] count: CountOf<kinds>,
        #[recorded] kinds: [NotificationKind],
    }

    errors {
        /// The list is not the kept one with one kind more or one kind less. A connection starts
        /// with an empty list.
        #[binary] 1010,
    }

    facts {
        #[recorded] "The client sends the whole list again each time it changes by one kind.",
    }
}
```

Nearly everything has one pattern:

| Part | Says | Looks like |
| --- | --- | --- |
| Text | What it means | `/// Number of kinds.` |
| Attributes | How we know it, and how to read or show it | `#[recorded, max = 1024]` |
| Declaration | What it is | `count: CountOf<kinds>` |

The language has few kinds of things:

| Name | What it is | Ends with |
| --- | --- | --- |
| **Item** | What a file holds: one routine, one type or one format | `}` or `;` |
| **Block** | A word and braces, such as `request { … }`, `layout "Mouse" { … }` or `lifetime { … }`. A rule is a block too | `}` |
| **Declaration** | One thing in a list, such as a field, a value, an error or a fact | `,` |
| **Properties** | Names with values in braces, as in a Rust struct literal: `{ flags: 0x94, backing: 2 }` | |

Four habits help to guess how something is written:

- A number after `=` says which one it is: the id of a routine, the key of an event's field, the value of a name.
- A type says what the bytes are and what is meant by them: `Seconds<f32>` is an `f32` that has seconds. The rest is in the attributes.
- What is only true or not is an attribute without a value, such as `hex` or `folded`.
- What is not written is not in the data. There are no hidden defaults.

## 2 Characters and words

**L1** A file is UTF-8 without a byte order mark. A line ends with LF. CRLF is read as LF. Other control characters than tab are an error.

**L2** Spaces, tabs and line breaks only separate words. They have no other meaning, except in a text.

**L3** The longest symbol wins. The symbols are `#[` `[` `]` `{` `}` `(` `)` `<` `>` `,` `;` `:` `.` `=` `=>` `->` `<<` `..=`.

### Comments

**L4** A comment starts with `//` and goes to the end of the line. `////` starts a comment too, and `///` a text. There is no `/* … */`.

**L5** A comment is never part of the data. It can stand in these places only, and elsewhere it is an error:

| Place | It belongs to |
| --- | --- |
| On lines of its own in front of an item, a block or a declaration, above its `///` text | What follows |
| Behind an item, a block or a declaration, on the line where that ends | What is in front of it |
| On lines of its own before a closing brace | The end of that block |
| On lines of its own after the item | The end of the file |

A comment behind an opening brace belongs to the first thing in the braces. The comma of a declaration comes before the comment behind it. There are no comments inside of properties, attributes and types: put it above the declaration.

```rust
// Belongs to the field.
/// Without the shadow.
#[binary] width: Points<f32>, // Belongs to the field too.
// Belongs to the end of the block.
```

### Texts

Texts are what a reader sees. There are two forms, and one rule for line breaks.

**L6** `///` starts a text that goes to the end of the line. The lines of one text follow each other without anything in between. Spaces after `///` and at the end of a line are not part of it. There are no escapes. A `///` without a text is an error.

**L7** `"…"` is a text too. In it, `\"` is a quotation mark and `\\` is a backslash. A backslash in front of anything else is an error.

**L8** A text can go over several lines. A line break is one space, together with the spaces and tabs around it.

**L9** A text has no empty line, no two spaces in a row, no tab, and no space at its start or end. It is never empty. **Checked**: no text needs one of these. The only empty texts are those of `unknown`, which have a form of their own ([A5](#4-attributes)).

Links such as `[CreateWindow]` and `[drawing](flow:drawing)` and code between backticks are part of the text. The parser does not look at them.

### Names

**L10** A word has ASCII letters, digits and underscores, and does not start with a digit. What it names decides how it looks:

| Kind | Form | Names |
| --- | --- | --- |
| `UPPER` | `[A-Z][A-Za-z0-9]*` | Routines, types and formats |
| `LOWER` | `[a-z][a-z0-9_]*` | Fields and rules |
| `CAPS` | `[A-Z][A-Z0-9_]*` | Values of an enum, bits of flags |

**Checked**: every name in the definitions fits.

**L11** `_` stands for a field or a value without a name.

**L12** No word is reserved as the name of a field, so `type`, `size`, `record` and `facts` are good names. What a word means follows from its place. In the place of a type, these are part of the language: `u8`, `u16`, `u32`, `i32`, `u64`, `i64`, `f32`, `f64`, `str`, `bytes`, `Memory`, `SizeOf`, `CountOf`, `Port`, `MemoryEntry`, `Semaphore`, `Be` and `Bool`. No definition of a type and no parameter can have one of these names, and a rule cannot be named `not`.

**L13** A name with hyphens is written as a text, such as `"status-items"`, because a word has no hyphen. The id of a rule is the exception: `state_page` is `state-page` in the data and in links. The hyphen always comes back, because no id has an underscore.

### Numbers

**L14** An integer is decimal (`0`, `1001`, `-50`) or hexadecimal (`0x3c8`). A decimal one has no zeros in front. A hexadecimal one has no sign. There are no separators and no suffixes. It is from -2⁶³ to 2⁶⁴ - 1.

**L15** The base is only for the reader. `0x28` and `40` are the same data. The formatter keeps the base.

**L16** A float has digits on both sides of its point: `24.0`, `-0.5`. `24` is an integer and `24.0` is a float, and the data keeps that difference. **Checked**: the definitions have 12 floats, all in `holds`, and none has an exponent or is infinite. So the language has neither.

## 3 Grammar

`"x"` is the word or symbol x. `|` is a choice, `[ … ]` can be left out, `{ … }` is there any number of times, and `( … )` groups. A rule with a parameter, such as `list(x)`, stands for its body with that parameter put in.

The names in capitals are `UPPER`, `LOWER` and `CAPS` (**L10**), `WORD` (any word), `INTEGER`, `FLOAT`, `TEXT` (`"…"`) and `DOC` (one line with `///`). Comments are left out: they can stand where **L5** says.

```ebnf
file          = item | version ;
version       = "syntax" INTEGER ";" ;
item          = routine | type | format ;

(* In front of nearly everything *)
front         = { DOC } attributes ;
attributes    = { "#[" attribute { "," attribute } [ "," ] "]" } ;
attribute     = WORD [ "=" argument | "(" INTEGER "..=" INTEGER ")" ] ;
argument      = INTEGER | TEXT | WORD ;

(* The three kinds of braces *)
list(x)       = "{" x { "," x } [ "," ] "}" ;
blocks(x)     = "{" x { x } "}" | ";" ;
members(x)    = "{" { x "," | type-block } [ x ] "}" | ";" ;

routine       = front "routine" UPPER "=" INTEGER "on" WORD { "," WORD } [ "->" no-fields ] blocks(routine-block) ;
no-fields     = "status" | attributes "none" ;
routine-block = ( "request" | "reply" ) list(field) | "errors" list(number) | common ;
field         = front ( LOWER | "_" ) ":" field-type ;
number        = front INTEGER ;

type          = front "struct" UPPER [ parameter ] members(field)
              | front ( "id" | "enum" | "flags" | "quantity" ) UPPER ":" wire members(value)
              | front "unit" UPPER blocks(common)
              | front "blob" UPPER [ parameter ] ":" wire blocks(type-block) ;
parameter     = "<" UPPER ">" ;
wire          = WORD | "[" WORD [ ";" INTEGER ] "]" ;
value         = front ( CAPS | "_" ) "=" ( INTEGER | TEXT | "1" "<<" INTEGER ) | front "others" ;
type-block    = attributes "lifetime" properties | common ;

format        = front ( "message" | "record" | "encoding" ) UPPER from blocks(format-block)
              | front "shmem" UPPER from blocks(page | format-block) ;
from          = "from" ( "server" [ "," "client" ] | "client" ) ;
page          = attributes "page" properties ;
format-block  = layout | "examples" list(TEXT) | common ;
layout        = front "layout" TEXT list(layout-field) ;
layout-field  = front ( LOWER | "_" ) [ ":" field-type ] [ "=" INTEGER ] [ list(number) ] ;

common        = "facts" list(fact) | "rules" "{" rule { rule } "}" | "unknowns" list(TEXT) ;
fact          = attributes TEXT [ "holds" list(condition) ] ;
condition     = properties "=>" properties "count" INTEGER [ "in" TEXT ] ;
rule          = front ( "server" | "client" ) level LOWER "{" TEXT "}" ;
level         = ( "must" | "should" ) [ "not" ] | "may" ;
properties    = list(property) ;
property      = path ":" ( INTEGER | FLOAT | TEXT | path ) ;
path          = WORD { "." WORD } ;

field-type    = "Memory" "<" shape ">"
              | ( "Port" | "MemoryEntry" | "Semaphore" ) "<" WORD ">"
              | ( "SizeOf" | "CountOf" ) "<" LOWER ">"
              | shape ;
shape         = element | "[" element [ ";" INTEGER ] "]" | "[" TEXT "]" ;
element       = "Be" "<" type-name ">" | type-name ;
type-name     = "str" | "bytes" | number-type | named-type ;
number-type   = "u8" | "u16" | "u32" | "i32" | "u64" | "i64" | "f32" | "f64" ;
named-type    = "Bool" "<" ( "u8" | "u32" ) ">" | UPPER [ "<" ( number-type | named-type ) ">" ] ;
```

**G1** Commas stand between declarations. After the last one it can be missing. A block and an item have no comma behind them.

**G2** Braces are never empty, also if a comment is in them. A block without anything in it is left out, and an item without anything in it ends with `;`.

**G3** The order of the blocks is free, and so is the order of declarations and blocks in a type. The formatter puts them in one order ([F5](#order)). A block is there at most once, except `layout`.

**G4** The order in a list is part of the data: fields, values, errors, facts, rules, unknowns, layouts, examples and conditions keep theirs.

A parser never has to go back. It needs the word it is at and at most one more:

- In a type, `lifetime` or `facts` starts a block only if `{` follows. So a field can have that name.
- `Memory`, `Port` and the others are followed by `<`. Behind the name of a type, `<` starts its argument.

**Checked**: each of the 252 files has exactly one parse with this grammar.

## 4 Attributes

**A1** Attributes stand between the text and the declaration, in `#[…]`. There can be several `#[…]` in a row. They mean the same as one with all the parts.

**A2** The evidence comes first. It is one of five words, and is always written out: nothing takes over the evidence of what is around it.

| Word | In the data | We know it from |
| --- | --- | --- |
| `recorded` | `mac` | The messages that were recorded on a Mac |
| `binary` | `binary` | The code of the server or the client |
| `tested` | `run` | A run of our own |
| `inferred` | `inferred` | A conclusion |
| `header` | `public` | Apple's public headers |

**A3** The other attributes. Each has the places where it is allowed, and is an error elsewhere. The order in this table is the order in which the formatter writes them.

| Attribute | Place | In the data |
| --- | --- | --- |
| `unknown` | Field, value | The text is `unknown`, in place of `meaning` |
| `ignored` | Field of a message | The text is `ignored`, in place of `meaning` |
| `plain` | Field | `plain = true`: the number is only a number, such as how many frames there are ([A7](#4-attributes)) |
| `in_recordings` | Error | `recorded = true`: of the errors with this code, the recordings have this one |
| `hex`, `hex = false` | Field, type | `hex = true` or `false` |
| `tally`, `tally = false` | Field of a message, type | `counted = true` or `false` |
| `max = 1024` | Field of a message | `max` |
| `none = 0xffff`, `none = min`, `none = max` | Field | `none`: with this value there is none ([A8](#4-attributes)) |
| `offset = 0x194` | Field of a layout | `at` |
| `bits(0..=11)` | Field of a layout | `bits = [0, 11]`: the first and the last bit |
| `our_size` | `page` | `size_chosen = true` |
| `folded` | Layout | `closed = true` |
| `apple = "…"` | Value, type | `apple`, or `apple.name` for a type |
| `source = header`, `found_in = "…"` | Type | `apple.source` (`header` is `public` there, `binary` and `community` stay) and `apple.where` |
| `client = "…"` | Routine | `client`: the function of SkyLight that sends the message, if it is known |
| `events = "…"` | Field of a layout, layout | `events`: which events have the field. On a layout, it is about the fields that don't say it themselves |
| `seen = "…"` | Field of a layout | `seen` |
| `note = "…"` | Field of a message or a layout | `note` |

A field of a message is one in `request` or `reply`. A field of a struct can only have `unknown`, `plain`, `hex` and `none`.

**A4** An attribute is there at most once. `unknown`, `ignored` and `plain` exclude each other. In a type, `apple`, `source` and `found_in` come together. Only `hex` and `tally` can be `= false`, and none can be `= true`. Without `hex` or `tally` the data has no such key, which is not the same as `false`: the default then comes from the type of the field.

**A5** `unknown` and `ignored` say what the `///` text is. Without a text the data has an empty one:

| Written | Data |
| --- | --- |
| `/// The psn.` and `#[recorded]` | `meaning = "The psn."` |
| `/// Perhaps a version.` and `#[recorded, unknown]` | `unknown = "Perhaps a version."` |
| `#[recorded, unknown]` | `unknown = ""` |
| `#[recorded]` | None of the three |

**A6** What can have a text and an evidence, and where they go:

| In front of | `///` | Goes to | Evidence | Goes to |
| --- | --- | --- | --- | --- |
| Routine | needed | `summary` | optional | `summary_evidence` |
| `none` after `->` | never | | optional | `one_way_evidence` |
| Type | needed | `summary` | needed | `evidence` |
| Format | optional | `summary` | optional | `summary_evidence` |
| Field of a message, a struct or a layout | optional | see **A5** | needed | `evidence` |
| Number of a field's value | needed | `meaning` | needed | `evidence` |
| Value, bit | optional | see **A5** | needed | `evidence` |
| `others` | needed | `other_values` | needed | `other_values_evidence` |
| Error | needed | `when` | needed | `evidence` |
| Fact | never | | needed | `evidence` |
| Rule | needed | `why` | needed | `evidence` |
| `lifetime` | never | | needed | `life.evidence` |
| `page` | never | | needed | `evidence` of the format |
| Layout | optional | `summary` | never | |

All other blocks (`request`, `reply`, `errors`, `facts`, `rules`, `unknowns` and `examples`), unknowns, examples and conditions have nothing in front of them but comments.

**Checked**: everything that needs a text or an evidence here has it in all files.

**A7** `plain` says that we know what a number is, and that it is no more than a number. It is only allowed where the number has no type: `u32`, `[u32; 6]`, `Memory<[u32]>`, `Be<u32>`, or a struct with such a number in it, `Size<u32>`.

**A8** `none` names the value which says that there is none, such as no owner or no limit. It is an integer that the number of the field can have exactly, or `min` or `max` for its smallest or its largest value. For a float, the smallest value is the most negative one that is finite. Only a field with one number can have it: no list, no `[…; n]`, no struct, no bytes and no port.

```rust
/// The process that gets the keys.
#[binary, none = 0] target: Pid<u32>,
/// How long it takes.
#[binary, none = max] duration: Seconds<f64>,
/// The number of frames.
#[binary, plain] frame_count: u32,
```

## 5 Types of fields

**T1** The type of a field says what is on the wire:

| Written | Data | Meaning |
| --- | --- | --- |
| `u32`, `f64` | `type = "u32"` | A number |
| `WindowId` | `type = "WindowId"` | A type with a definition |
| `Pid<u32>`, `Rect<Points<f32>>` | `type = "Pid<u32>"` | A type with an argument, see **T5** |
| `Bool<u8>` | `type = "Bool<u8>"` | A yes or no, see **T6** |
| `str` | `type = "str"` | An inline string. `max` is its longest length with the NUL |
| `bytes`, `Region` | `type = "bytes"` | Inline bytes. A field in front of them has their size and a `max` |
| `[u32; 6]` | `type = "u32"`, `times = 6` | That many in a row |
| `[u32]` | `type = "u32"`, `list = true` | An inline list. A field in front of it has the number of items and a `max` |
| `Memory<Region>` | `type = "Region"`, `in = "memory"` | Out-of-line memory |
| `Memory<[WindowId]>` | `type = "WindowId"`, `in = "memory"`, `list = true` | A list in out-of-line memory |
| `Port<MOVE_SEND>` | `type = "port"`, `in = "port"`, `right = "MOVE_SEND"` | A port, and the right that comes with it |
| `MemoryEntry<MOVE_SEND>` | `type = "memory entry"`, `in = "port"`, `right = …` | The same for a memory entry |
| `Semaphore<MOVE_SEND>` | `type = "semaphore"`, `in = "port"`, `right = …` | The same for a semaphore |
| `SizeOf<shape>` | `type = "u32"`, `size_of = "shape"` | The size of another field in bytes |
| `CountOf<windows>` | `type = "u32"`, `count_of = "windows"` | The number of items of another field |
| `Be<f32>` | `type = "f32"`, `big_endian = true` | A big-endian number |
| `[Be<f32>; 2]` | `type = "f32"`, `times = 2`, `big_endian = true` | Two of them |
| `["Each band"]` | `repeats = "Each band"` | Another layout of this format, as many times as there are |

**T2** `SizeOf` and `CountOf` are always a `u32`. **Checked**: so are all 63 fields with `size_of` or `count_of`.

**T3** The right is `MOVE_SEND`, `COPY_SEND` or `MAKE_SEND`.

**T4** Where each can stand:

| Type | Message | Struct | Layout |
| --- | --- | --- | --- |
| Number, name, `[T; n]` | yes | yes | yes |
| `bytes`, `[T]`, `SizeOf` | yes | | yes |
| `str`, `CountOf`, `Memory`, `Port`, `MemoryEntry`, `Semaphore` | yes | | |
| `Be`, `["…"]` | | | yes |

`Memory<…>` holds a number, a name, `bytes` or a list of numbers or names.

**T5** A type with a definition can have one argument in `<…>`: a number, or again a type with or without an argument. It stands wherever the name of a type can, also in `Be<…>`, `Memory<…>`, `[…]` and `[…; n]`. At most 8 types are in each other, and a type has at most 4096 structs in it. What the argument says depends on the kind of the type:

| Kind | Argument | Example |
| --- | --- | --- |
| `unit` | Needed: a number (**Y8**) | `Points<f32>` |
| `id`, `enum`, `flags`, `quantity` | A number of another size (**T7**) | `Pid<u32>` |
| `struct` with a parameter | Needed: a type that has a size (**Y9**) | `Rect<Points<f32>>` |
| `blob` with a parameter | Needed: a `unit` without its number (**Y10**) | `Memory<Region<Points>>` |
| `struct` or `blob` without a parameter | None | `DockFrame` |

A field has the bytes of the numbers that it is made of. `Rect<Points<f32>>` is four `f32`, so 16 bytes.

**T6** `Bool<u8>` and `Bool<u32>` are a yes or no. They are part of the language and have no definition. The number says how much of it is read, or how much is written if the server sends it. It is needed, and there are no others.

**T7** An `id`, an `enum`, `flags` or a `quantity` is not always as large as its definition says. With `id Pid: i32`, a field that has it as a `u32` is `Pid<u32>`. That needs a type that is one number, so a UUID can't have it. The number of the definition itself is an error: that is `Pid`.

The offset word and the length of a `str`, the padding after a `u8` and all offsets are not written. The later layout step works them out, as today.

## 6 Routines

```rust
/// Opens a connection. The request carries the port that the server later wakes the client on.
routine NewConnectionPort = 29800 on session {
    request { … }
    reply { … }
    facts { … }
    rules { … }
}
```

Whole files: [`CreateWindow.sky`](examples/CreateWindow.sky), [`GetCoreGraphicsServerVersion.sky`](examples/GetCoreGraphicsServerVersion.sky), [`SetMenuBars.sky`](examples/SetMenuBars.sky), [`NewConnectionPort.sky`](examples/NewConnectionPort.sky), [`RegisterCursorImages.sky`](examples/RegisterCursorImages.sky), [`AddStructuralRegionOfType.sky`](examples/AddStructuralRegionOfType.sky), [`SetConnectionNotifyInterests.sky`](examples/SetConnectionNotifyInterests.sky), [`SetWindowListAlpha.sky`](examples/SetWindowListAlpha.sky), [`PackagesSetWindowConstraints.sky`](examples/PackagesSetWindowConstraints.sky).

**R1** The number after `=` is `id`.

**R2** `on` names the ports that serve the routine: `service`, `session` or `connection`. One port is a string in the data, and several are a list in the order in which they are written: `on service, session` is `port = ["service", "session"]`. **Checked**: no definition has a list of one port.

**R3** What comes back is written in one of three ways, and exactly one of them has to be there:

| Written | Data | Meaning |
| --- | --- | --- |
| A `reply` block | `reply` | A reply with fields |
| `-> status` | `status_only = true` | A reply with only a status |
| `-> none` | `one_way = true` | No reply |

If no recording has the routine, an evidence says how we know that there is no reply: `-> #[binary] none` is `one_way = true` with `one_way_evidence = "binary"`.

**Checked**: 90 routines have a reply with fields, 27 only a status and 73 no reply.

### `request` and `reply`

**R4** The fields are in the order of the message. A field is `name: type`, or `_: type` if we do not know what it is.

```rust
request {
    /// The pixels of all images.
    #[recorded, plain] pixels: Memory<[u32]>,
    /// The cursor's name.
    #[recorded, tally, max = 128] name: str,
    /// Number of words in `images`: four for each image.
    #[binary, max = 256] word_count: CountOf<images>,
    /// For each image its width, its height, its first pixel and its number of pixels. The last
    /// one is not read.
    #[binary, plain] images: [u32],
    /// Number of pixels, not of bytes.
    #[binary] pixel_count: CountOf<pixels>,
}
```

**R5** `max` stands with the number: at the `CountOf` or `SizeOf` field of an inline list or of inline bytes, and at the `str` itself.

### `errors`

**R6** Each is a status, in the order in which the server checks. The text is `when`. The same code can be there more than once. Then `in_recordings` marks the one that the recordings have:

```rust
errors {
    /// The window does not exist. The recorded ones asked for 0xffffffff.
    #[recorded, in_recordings] 1000,
    /// The caller has no access bits, unless a flag on its connection is set.
    #[binary] 1000,
}
```

## 7 Types

The first word is the `kind`.

| Kind | Written | Holds |
| --- | --- | --- |
| `id`, `enum`, `quantity` | `enum OrderMode: i32 { … }` | Values |
| `flags` | `flags WindowTags: u64 { … }` | Bits |
| `unit` | `unit Points;` | Only blocks |
| `struct` | `struct DockFrame { … }`, `struct Size<T> { … }` | Fields |
| `blob` | `blob Region<U>: [i32];` | Only blocks |

Whole files: [`WindowTags.sky`](examples/WindowTags.sky), [`DisplayUuid.sky`](examples/DisplayUuid.sky), [`DockFrame.sky`](examples/DockFrame.sky), [`WindowId.sky`](examples/WindowId.sky), [`BackingType.sky`](examples/BackingType.sky), [`HostTime.sky`](examples/HostTime.sky), [`Points.sky`](examples/Points.sky), [`Size.sky`](examples/Size.sky).

**Y1** What follows the colon is `wire`, what is on the wire. `u32` stays `u32`, `[u8; 16]` is `u8[16]` in the data, and `[i32]` is `i32[]`. It can be another word, such as `bplist00`. A struct has none: it follows from the fields. A unit has none either (**Y8**).

**Y2** Apple's name for the type goes in the attributes, with its source and the place where it is:

```rust
/// How a window's pixels are kept.
#[header]
#[apple = "CGWindowBackingType", source = header, found_in = "CGWindow.h"]
enum BackingType: u32 {
    /// Buffered. The only type that AppKit's header does not mark as deprecated.
    #[header, apple = "kCGBackingStoreBuffered"] BUFFERED = 2,
    /// The server takes it. It has no public name. Dock, SystemUIServer and ControlCenter use it.
    #[binary, unknown] _ = 3,
    /// Refused with status 1001.
    #[binary] others,
}
```

(Shortened.)

**Y3** A value is `NAME = number`, or `_ = number` without a name. It can be a text, as for a UUID: `MAIN = "FFFFFFFF-FFFF-FFFF-FFFF-FFFFFFFFFFFF"`.

**Y4** In `flags`, each is a bit: `STICKY = 1 << 11` is `bit = 11`. Everywhere else a plain number is `value`. Neither can stand for the other. The bit is from 0 to 63.

**Y5** `others` says what happens with all other values. It is there at most once.

**Y6** The fields of a struct stand directly in its braces, as in Rust. They are written like those of a message, with the types that **T4** allows.

**Y7** `lifetime` has properties. Each is a text. `made_by` is needed, `ends_with` and `after_end` are optional. One evidence covers all of them.

```rust
#[recorded]
lifetime {
    made_by: "The server, in the reply to [CreateWindow].",
    ends_with: "[TerminateWindow].",
    after_end: "An app that asked [GetWindowRightHolder] about a window it had just closed got
                status 1000, in all 8 samples.",
}
```

A type without values and blocks ends with a semicolon: `quantity HostTime: u64;`.

**Y8** A `unit` is what a number counts or measures, such as points or seconds. It has no number of its own, because the same unit is an `i32` in one message and an `f32` in another. Each use says it: `Points<f32>`. Only as the argument of a `blob` it has none (**Y10**). It can have `facts`, `rules` and `unknowns`, and no values and no `lifetime`.

```rust
/// Points on the desktop, from its top left corner.
#[recorded]
unit DesktopPoints;
```

**Y9** A `struct` can have one parameter in `<…>` behind its name. It looks like the name of a type, and stands in the fields in place of one, also as the argument of another struct. At least one field has it. It has no argument itself, and not the name of the struct, of another type or of one that is part of the language. Each use of the struct needs an argument: a number, a `unit` with its number, or another type with a size.

```rust
/// A place.
#[recorded]
struct Point<T> {
    #[recorded] x: T,
    #[recorded] y: T,
}
```

**Y10** A `blob` can have one parameter too, for a `unit`. Nobody but its reader knows the numbers in a blob, so the argument is the unit alone: `Memory<Region<DesktopPoints>>`. It says how they are meant, and changes nothing on the wire. Each use needs it.

```rust
/// An area made of rectangles.
#[recorded]
blob Region<U>: [i32];
```

## 8 Formats

The first word is the `kind`: `message`, `record`, `encoding` or `shmem`.

Whole files: [`Event.sky`](examples/Event.sky), [`Region.sky`](examples/Region.sky), [`EventSource.sky`](examples/EventSource.sky), [`EventStream.sky`](examples/EventStream.sky), [`KeyFocusEvents.sky`](examples/KeyFocusEvents.sky), [`RealtimeDisplayData.sky`](examples/RealtimeDisplayData.sky).

**M1** `from` says who sends it: `from server`, `from client`, or `from server, client` for `sent_by = "both"`.

### `layout`

**M2** A layout is a list of fields with a title. A format has several if its bytes do not always look the same, or if one part of them holds others. Its `///` text is the `summary`. `folded` folds it, and `events` says which events have its fields.

```rust
layout "The bits of a key" {
    /// The id of the field.
    #[recorded, bits(0..=11)] field_id,
    #[recorded, bits(12..=15)] value_type {
        /// An 8-byte integer.
        #[recorded] 0,
        /// A 4-byte integer.
        #[recorded] 4,
    },
}

layout "Every event" {
    /// The pointer on the desktop, from the top left.
    #[recorded] location: [Be<DesktopPoints<f32>>; 2] = 56,
    #[recorded, unknown, seen = "0 in every sample"] _: u32 = 54,
}
```

(Shortened.)

**M3** A field of a layout is `name: type = key { values }`. Only the name is always there:

- The number after `=` is the `key` of an event's field, as the number of a field in Protocol Buffers.
- Outside of the format that defines the keys, name and type can be left out: `#[binary] _ = 67` or `#[binary] kind = 64`. They are not in the data then. The layout ([section 10](#10-checks)) takes them from the format `Event`, together with `big_endian`, `plain`, `hex`, `none` and the number of items.
- With `bits(…)` there is no type.
- A field has at least one of a type, a key and `bits`, and at most one of a key, `offset` and `bits`.

**M4** The numbers in the braces are the values of the field, each with its `meaning`. They take the place of the field's own text, so a field has a `///` text or `unknown`, or values, and not both.

**M5** `["Each band"]` as a type means that this layout comes there as often as needed. The title is that of a layout in the same file.

### `page`

**M6** A format of the kind `shmem`, memory that both sides map, has one `page`, and no other format has one. Its evidence is the `evidence` of the format.

```rust
shmem RealtimeDisplayData from server {
    #[binary, our_size]
    page { port: GetRealtimeDisplayDataShmemPort.page, size: 0x1000, mapped: 0x40, access: read }
}
```

| Property | Value | In the data |
| --- | --- | --- |
| `port`, needed | `Routine.field` | `from`: the port that hands the page out |
| `size` | Integer | `size` |
| `mapped` | Integer | `mapped` |
| `access` | `read` or `read_write` | `access = "read"` or `"read and write"` |

`our_size` says that the size is only our choice, and needs a `size`.

### `examples`

**M7** The names of recorded examples, each as a text: `"CreateWindow.menu-bar-window"`.

## 9 Facts, rules and unknowns

A routine, a type and a format can have these three blocks.

### `facts`

**K1** A fact is a text with its evidence.

**K2** With `holds`, a tool can count the fact in the recordings. Each condition reads "every sample with these values also has those values, and there are so many of them". `in` names one recording, and without it all are meant. Only a fact of a routine can have `holds`, because the names are those of its fields.

```rust
facts {
    #[recorded]
    "The color space is 0 for every window of type 3, 14 in all, and 0xdf7d28d9 for the other
     136."
    holds {
        { backing: 3 } => { color_space: 0 } count 14,
        { backing: 2 } => { color_space: 0xdf7d28d9 } count 85,
        { backing: 5 } => { color_space: 0xdf7d28d9 } count 51,
    },
    #[recorded]
    "Access was 0x30007 once, for a test program that asked about the menu bar."
    holds {
        { access: 0x30007 } => { window: 3, owner: 0, sharing: 1 } count 1 in "dock",
    },
}
```

| Written | In the data |
| --- | --- |
| The first properties | `when` |
| The second properties | `then` |
| `count 14` | `count = 14` |
| `in "dock"` | `in = "dock"` |

**K3** The names are those of fields. `reply.events` means the one in the reply if both have it. A point behind the name of a struct leads to one of its fields: `size.width`, or `reply.frame.size.width` in a struct in a struct. A value is an integer, a float or a text.

```rust
facts {
    #[recorded] "For a window of 232×321 the smallest size was 220×170." holds {
        { size.width: 232.0, size.height: 321.0 } => {
            min.width: 220.0,
            min.height: 170.0,
        } count 12,
    },
}
```

### `rules`

**K4** A rule reads as a sentence: who, how strong, the id, and what. The `///` text is `why`.

```rust
/// The client reads the page before each drawing.
#[binary]
server must state_page { "send a memory entry that the client can map and read" }
```

| Written | In the data |
| --- | --- |
| `server` or `client` | `who` |
| `must`, `must not`, `should`, `should not` or `may` | `level`, in capitals |
| `state_page` | `id = "state-page"` |
| The text in the braces | `text` |

### `unknowns`

**K5** Each is a text without an evidence: `"What the flags do.",`. In the data each is a table with that `text`.

## 10 Checks

Three kinds of checks, by what they need to know:

**C1** The parser checks the grammar, and all rules above that one declaration alone can break: attributes in the wrong place, a missing evidence or text, a type in the wrong place, a word that is not in a list, a number that makes no sense in its place. The `n` of `[T; n]` is at least 1, also in the size of a type, and `max`, `offset`, `count`, `size`, `mapped`, both numbers of `bits` and a routine's id are not negative.

**C2** After a file is parsed, these need nothing but the file:

- The name of the file is the name of the item, and it ends with `.sky`.
- A routine has exactly one of a `reply` block, `-> status` and `-> none`.
- A struct has fields, and a `shmem` has a `page`.
- Nothing is there twice: a field name in one `request`, `reply`, struct or layout, a key in one layout, the name or the number of a value, the title of a layout, the id of a rule, a port behind `on`.
- `SizeOf` and `CountOf` name another field of the same list.
- `["…"]` names a layout of the same file.
- In `bits(a..=b)`, b is not less than a.
- A number has a type that says what it is, such as `Seconds<f32>`, `Pid<u32>` or `Bool<u8>`. This is about every field of a message, a struct or a layout that has a number type, also in a list, as in `[u32; 6]`, `Memory<[u32]>` and `Be<u32>`. A field without a type needs `plain`, `unknown` or `ignored`. If the values are named behind it, it needs a type too. `SizeOf`, `CountOf`, `bits` and a field with only a key are fine as they are.
- The parameter of a struct is the type of a field, or in it, and has no argument.
- `plain` is on a field whose number has no type. `none` is on a field with one number, and is a value of it. If the number depends on a type with a definition, the checks below look at it.

**Checked**: no file breaks one of them.

**C3** The checks from here on need other files, or know something about the content. They only run for the top folder of the definitions, and only if no file breaks **C1** or **C2**. Without a `recordings.toml` in that folder, `check` gives an error. A folder below it and a single file are only checked for **C1** and **C2**, and a note says so. They compare the definitions with the recordings (`recordings.toml`), the counts (`counts/RECORDING.toml`), the vectors (`vectors/NAME.toml`), and the table of the server's messages (a `.tsv` file, such as `20G1443.tsv`).

- A routine is in `routines/SUBJECT/`, a type in `types/` and a format in `formats/`, and not in a folder below that. No two routines have the same name.
- A TOML file in one of these three is an error, because the definitions are `.sky` files now. So is one in a folder below `counts/` or `vectors/`.
- In the TOML files every key has to be known.

**C4** Texts, of every kind and in every place, also the titles of the vectors:

- None of the words of RFC 2119 in capitals (MUST, SHALL, SHOULD, REQUIRED, RECOMMENDED, MAY, OPTIONAL). Only the level of a rule says that.
- No evidence in brackets, such as `[recorded]` or `[mac]`. It goes in the attributes.
- No `../` and no long dash.
- `[Name]` is a type, or a routine that has a definition or is in the table. Any other link goes to `flow:…`, `format:…` or `note:…`, with small letters and `-` behind it.
- Each link and each piece of code ends.

**C5** Rules:

- The text of a rule has no period at its end.
- The evidence can carry the level. `must` and `must not` need `binary`, `tested` or `header`. `may` can't rest on `inferred`. A `should` or `should not` that rests on `recorded` says in its reason what is "not known".

**C6** Types:

- Every type that is named anywhere has a definition, and the argument that its kind needs (**T5**, **T7**, **Y8**, **Y9**, **Y10**), and no other one. A type that nothing uses is no error.
- A type has not the name of a routine in the table, and no parameter has that of a type.
- Only a `blob` has something else on the wire than a number or `[…; n]`. A `unit` has nothing.
- A field of a struct has a fixed size. No struct is a part of itself, also not by an argument.
- A number that is the argument of a struct needs a type like any other (**C2**): `Size<f32>` is an error without `plain`, `unknown` or `ignored`, and `Size<Points<f32>>` is not. This needs the definition, because `Points<f32>` looks the same.
- A field without a name has a text or `unknown`.
- A value has either a name or a meaning, or it is `unknown`.

**C7** Routines:

- `none` needs an evidence if all recordings were counted and none has the routine.
- If a recording has a status that several errors have as their code, `in_recordings` marks one of them. More than one never has it.
- The paths in `when` and `then` name fields of the messages, or of a struct in one (**K3**), and the recording behind `in` has samples of the routine. A list or `[…; n]` of structs has no such path. Whether the condition is true is checked where the recordings are, and not here.
- A field needs a text, `unknown` or `ignored`, unless its type has a definition. The text says more than the name does. Only an `unknown` field has no name. What is "always" so, or in "every sample", is in the counts and not in a text.
- `Memory<…>` holds `bytes`, a `blob` or a list. A list holds numbers or structs.
- Exactly one field has the size of each `Memory<…>`. `CountOf` is about a list, and `SizeOf` about memory or inline bytes. An inline list or an inline `blob` has the field with its size in front of it, with a `max`.
- Memory and ports come before all other fields. An inline `str` has a name and a `max`.
- No message and no type is larger than 4294967295 bytes.
- The table has the routine, with the same id. The smallest and the largest request and the largest reply have the sizes in the table, and the request has memory or ports if the table says so.

**C8** Formats:

- `port` in `page` is a port in the reply of a routine.
- A field needs a text, `unknown`, values, or a type with a definition. Only an `unknown` field has no name. What is "always" so goes in `seen`.
- In a layout with offsets, no field starts before the one in front of it ends, and the last one ends inside of the page.
- A field that has only a key is in `Event`, with a type. There, a key is in only one layout, and so is the name of a field with a key.
- Each example is a vector with one piece of memory, and the format describes it to its last byte.

**C9** Counts and vectors:

- They are about recordings, files, routines, formats and fields that are there.
- A field has the values of the numbers that it is made of, so `Points<f32>` has floats and `Bool<u8>` has 0 and 1. A struct is a list with the value of each field in order, and a struct in it is a list of its own: `[[10.0, 20.0], [100.0, 50.0]]` for a `Rect<Points<f32>>`.
- The values of a field add up to the samples that have it. An `enum` has only values that its type lists. A status is one of the routine's errors, and no more samples are refused than there are. A size is one that the message can have.
- Values are only written down where that is allowed: for numbers unless `tally = false` is on the field or its type, and for `str`, `bytes`, a `blob` and a struct only with `tally`, because a text could name a person or a file. Never for a port or a `SizeOf`.
- A vector is recorded and names its file, or is constructed and has an evidence. It has a reply, or says why there is none.
- Its messages have the size and the id that their headers say, and as many pieces of memory and ports as they say. The header says that there are some if and only if the routine has them. The routine's fields cover them to the last byte. The memory has the size that its descriptor and the field with the size say, unless the vector is `cut`. No port name and no address is in it.
- The vector of a format has only a `message`. If its header says that it has memory or ports, they are there.

That a routine was not counted in a recording is no error. The tool only notes it.

Three formats are read by name: `Region`, `Event` and `EventStream`, the latter with `Notification` as one of its records. The language can't describe yet how to read them ([SugarplumProject/sugarplum#224](https://github.com/SugarplumProject/sugarplum/issues/224)). The type `PropertyList` is known by name too, as a property list in Apple's binary form.

## 11 Formatting

The formatter has one output for each file. It has no options. Formatting twice changes nothing more, and it changes neither the data nor a comment.

### Lines

**F1** Four spaces for each brace that is open. No tabs, no spaces at the end of a line, LF, and one line break at the end of the file.

**F2** A line has at most 100 characters, counted as Unicode scalar values. A comment is never broken and does not count. A line that has no place to break can be longer.

**F3** Every declaration ends with a comma, also the last one. Properties on one line have no comma at the end. If each is on a line of its own, each has one. An attribute list has none at its end.

**F4** One empty line stands between two blocks, between two rules, and between the declarations and the blocks of a type. Between two declarations, after a comment, and in front of a comment on a line of its own, an empty line of the author stays, and several become one. It belongs to what follows it, and moves with it. There is none behind an opening or before a closing brace, and none between a `///` text, its attributes and its declaration. All other empty lines go.

### Order

**F5** The order in an item:

| Item | Order |
| --- | --- |
| Routine | `request`, `reply`, `errors`, `facts`, `rules`, `unknowns` |
| Type | Fields or values, `others`, `lifetime`, `facts`, `rules`, `unknowns` |
| Format | `page`, layouts, `examples`, `facts`, `rules`, `unknowns` |

What is in a list keeps its order. A comment moves with what it belongs to. Attributes have the order of **A3**, and properties that of their table (`made_by`, `ends_with`, `after_end`, and `port`, `size`, `mapped`, `access`). Those of a condition keep theirs.

### Texts

**F6** A `///` text is filled again: as many words on a line as fit, each line with `/// ` in front. A line never breaks inside of these, which count as one word together with what touches them:

- code, from one backtick to the next one
- a link, `[…]` or `[…](…)`, without another `[` in it

A backtick or a bracket without its partner is an ordinary character. A word that is longer than a line has a line of its own.

**F7** A text in quotation marks is filled in the same way. Its second line and all others start under its first character, which is one behind the quotation mark. What follows the text, such as `",`, has to fit on its last line.

```rust
#[binary]
lifetime {
    made_by: "Given in [CreateWindow], changed with [SetWindowListTags]. Bit 7 is the
              server's.",
}
```

### Attributes

**F8** A declaration is on one line with all its attributes in one `#[…]`, if that fits. The line ends with the comma, or with the `{` after it. If it does not fit:

1. The evidence and the attributes without a text are on a line of their own.
2. Each attribute with a text (`apple`, `client`, `events`, `seen = …`, `note`) is in a `#[…]` of its own on the next lines. `source` and `found_in` stay with `apple`.
3. The declaration is on the line after that.

```rust
#[recorded, unknown, seen = "0 in every sample"] _: u32 = 54,
/// The button: 0 left, 1 right, 2 middle, then the others.
#[header]
#[seen = "0 on moves and for the left button, and 1 and 2 once each"]
button: MouseButton = 3,
```

**F9** The attributes of an item and of a block always stand above it, in the way of **F8**. The evidence of `none` stays in its line.

### Braces

**F10** Lists and blocks always have each entry on lines of its own.

**F11** `lifetime` and `page` are on one line if they fit, and otherwise each property is on a line of its own.

**F12** A rule is on one line if it fits, and otherwise its text is on lines of its own in the braces. Its attributes always stand above it.

**F13** A fact that is too long has its text on lines of its own. Then `holds {` is on a line of its own too.

**F14** A condition is on one line if it fits. If not, each property after `=>` is on a line of its own. If the line up to `=> {` is still too long, the properties before it are too.

```rust
{ size.width: 232.0, size.height: 321.0 } => {
    min.width: 220.0,
    min.height: 170.0,
    max.width: 100000.0,
    max.height: 100000.0,
} count 12 in "paired",
```

### Comments

**F15** A comment keeps its text, and gets the indentation of its place. A comment behind a declaration stays behind its last line, one space after it. A comment behind an opening brace moves to the next line.

**F16** Hexadecimal digits become lowercase. Apart from that a number keeps its form.

## 12 Versions and errors

### Versions

**V1** The definitions name the version of the syntax once, in the file `syntax.sky` in their top folder:

```rust
syntax 2;
```

**V2** A tool reads this file before all others. For a single file it takes the nearest `syntax.sky` in the folders above it. If there is none, that is an error. What comes from standard input is read as the newest version that the tool knows.

**V3** The version is one number. It goes up with each change after which an older tool would refuse a file or read it in another way. A new attribute is such a change. A change of the formatting alone is not.

**V4** A tool that does not know the version stops before it reads anything else, and says which one it knows. This tool only knows version 2.

**V5** What each version changed:

| Version | Changes |
| --- | --- |
| 2 | Types have arguments (**T5**), and with them another size (**T7**). New are `Bool<…>` (**T6**), the kind `unit` (**Y8**), a parameter of a `struct` (**Y9**) and of a `blob` (**Y10**), the attributes `plain`, `none` and `client` (**A3**), `events` on a layout, and the path to a field of a struct (**K3**). `Bool` can't be the name of a type any more, and a number without a type is an error (**C2**) |
| 1 | The first one |

What a file of version 1 says means the same in version 2, but its numbers need types.

### Files

The definitions stay in their folders: `routines/SUBJECT/NAME.sky`, `types/NAME.sky` and `formats/NAME.sky`. A line in `.gitattributes` makes GitHub color them as Rust: `*.sky linguist-language=Rust`.

### Errors

**E1** An error is shown as the Rust compiler shows one: what is wrong, the file with the line and the column, and the line itself with a mark under the place. [annotate-snippets](https://docs.rs/annotate-snippets) draws it, in color if the output is a terminal.

```text
error: expected `,` or `}`, found `#[`
 --> routines/things/MoveThing.sky:5:9
  |
5 |         #[recorded] x: Points<f32>,
  |         ^^ expected `,` or `}`
```

If a second place explains the first, it is marked too. If it is clear how to go on, a line with `help` says so:

```text
error: `x` is there twice
 --> routines/things/MoveThing.sky:6:21
  |
5 |         #[recorded] x: Points<f32>,
  |                     - the first one
6 |         #[recorded] x: Points<f32>,
  |                     ^ the second one
  |
help: use `_` for a field that has no name
```

**E2** Lines and columns start at 1. A column is a Unicode scalar value, also for a tab.

**E3** The place is the first character of the word that is wrong. If something is missing in front of a declaration, it is the declaration itself.

**E4** After an error in the grammar the tool goes on with the next file. The checks of **C2** and all later ones go on in the same file. The tool shows the first 20 errors of a file and then says how many more there are (`error: 12 more errors are in this file`), so a file with thousands of them stays quick.

**E5** A text without its closing `"` is reported where it starts, not where the file stops making sense. Such a text runs into the next one, or over an empty line. **L9** forbids both: the text then ends with a space, or has an empty line.

**E6** A message says what was expected, in words of this document. If it is clear what was meant, it says how to write it.

Some errors, each with its file. They are written short here, as line, column and message, without the marks and the help:

```rust
/// Moves a thing.
routine MoveThing = 100 on connection -> none {
    request {
        #[recorded] thing: ThingId
        #[recorded] x: Points<f32>,
    }
}
```

```text
5:9: error: expected `,` or `}`, found `#[`
```

```rust
/// Moves a thing.
routine MoveThing = 100 on connection -> none {
    request {
        #[mac] thing: ThingId,
    }
}
```

```text
4:11: error: no attribute `mac`
```

```rust
/// Moves a thing.
routine MoveThing = 100 on connection -> none {
    request {
        /// The thing.
        thing: ThingId,
    }
}
```

```text
5:9: error: no evidence: a message field starts with `#[recorded]`, `#[binary]`, `#[tested]`, `#[inferred]` or `#[header]`
```

```rust
/// Moves a thing.
routine MoveThing = 100 on connection -> none {
    request {
        #[recorded] x: float,
    }
}
```

```text
4:24: error: no type `float`: the name of a type starts with a capital letter
```

```rust
/// Moves a thing.
routine MoveThing = 100 on connection -> none {
    facts {
        #[recorded] "It moves.,
        #[binary] "It has no status.",
    }
}
```

```text
4:21: error: this text ends with a space: is its closing `"` missing?
```

```rust
/// Moves a thing.
routine MoveThing = 100 on connection -> none {
    facts {
        #[recorded] "It moves.,
    }

    unknowns { "What it does for a thing that is gone." }
}
```

```text
4:21: error: this text has no closing `"` before the empty line 6
```

```rust
/// Moves a thing.
routine MoveThing = 100 on connection -> none {
    request {
        #[recorded] x: /* on the desktop */ Points<f32>,
    }
}
```

```text
4:24: error: a comment starts with `//`
```

```rust
/// Moves a thing.
routine MoveThing = 100 on connection -> none {
    request {
        #[recorded]
        // On the desktop.
        x: Points<f32>,
    }
}
```

```text
5:9: error: a comment can't stand here; put it above the declaration
```

```rust
/// Properties of a thing.
#[recorded]
flags ThingTags: u64 {
    /// In every Space.
    #[binary] STICKY = 11,
}
```

```text
5:24: error: a bit is written `1 << 11`
```

```rust
/// Where a thing is.
#[recorded, hex = true]
struct ThingFrame {
    #[recorded] x: Points<f32>,
}
```

```text
2:19: error: write `hex` alone
```

```rust
/// A record.
record Thing from server {
    #[recorded]
    layout "Mouse" {
        #[recorded] button: MouseButton = 3,
    }
}
```

```text
3:5: error: a layout has no evidence
```

```rust
/// A length on the desktop.
#[recorded]
unit DesktopPoints: f32;
```

```text
3:19: error: a unit has no type behind its name: each use says its number, such as `DesktopPoints<f32>`
```

```rust
/// Moves a thing.
routine MoveThing = 100 on connection -> none {
    request {
        #[recorded] is_slow: Bool,
    }
}
```

```text
4:30: error: `Bool` needs a `<…>` behind it
```

```rust
/// Moves a thing.
routine MoveThing = 100 on connection -> none {
    request {
        /// In how many steps.
        #[recorded, plain, none = -1] steps: u32,
    }
}
```

```text
5:35: error: a `u32` is from 0 to 4294967295
```

```rust
/// Moves a thing.
routine MoveThing = 100 on connection -> none {
    request {
        /// How long it takes, in seconds.
        #[recorded] duration: f32,
    }
}
```

```text
5:21: error: a number needs a type that says what it is
```

```rust
syntax 3;
```

```text
1:8: error: these definitions use version 3 of the syntax, and this tool knows version 2: use a newer skylight-idl
```

```rust
syntax 1;
```

```text
1:8: error: these definitions use version 1 of the syntax, and this tool knows version 2: use an older skylight-idl
```

The checks of **C2** point at these places:

| What is wrong | Place | Message |
| --- | --- | --- |
| The name of the file | The name of the item | the file is named `MoveThing.sky`, and its item `MoveThings` |
| No reply, or two forms of it | The name of the routine | say what comes back in one way: a `reply` block, `-> status` or `-> none` |
| Something is there twice | The second one, and the first one as a second place | `x` is there twice |
| The field of a `SizeOf` or `CountOf` | The name in `<…>` | no other field `shape` in this `request` |
| The layout in `["…"]` | The text | no layout "Each band" in this file |
| A number without a type | The field, or the argument of a struct | a number needs a type that says what it is |
| A parameter without a use | The parameter | no field has the type `T` |
| `plain` on a number with a type | The attribute | only a number without a type is `plain` |
| `none` on something else than one number | The attribute | only a field with one number has `none` |
| `none` with a value that the number can't have | The value | a `u8` is from 0 to 255 |

## 13 From TOML to the new form

This section is only for the time of the move. The TOML files of types, routines and formats are gone since [SugarplumProject/sugarplum#222](https://github.com/SugarplumProject/sugarplum/issues/222). The JSON output, of `json` and of `export`, goes with all that reads it in [SugarplumProject/sugarplum#225](https://github.com/SugarplumProject/sugarplum/issues/225). Then this section goes too, with the columns above that say what is in the data.

**D1** A key is in the data if and only if its form is in the file. The tool never writes a default, and never leaves out a key because it has the default value.

**D2** Integers, floats and booleans keep their kind. An integer has no point in the JSON, and a float always has one: `24` and `24.0`.

**D3** The order of lists is that of the file. The order of the keys in a table is free, with two exceptions: `apple` has `name`, `source`, `where`, and `life` has `made_by`, `ends_with`, `after`, `evidence`. `protospec.py export` copies these two tables as they are, so another order would change its bytes. **Checked**: all files have this order today.

**D4** Some words differ from their keys in the data, because the data keeps the ones that the TOML files had. The tables below have all of them. The evidence `recorded`, `tested` and `header` is `mac`, `run` and `public` there.

The two files of the kind `sequence`, `WindowBacking.toml` and `Connecting.toml`, have no form here: they say how a client uses several messages. The move leaves them out.

These tables have every key that `protospec.py` allows in the others. "Not used" is a key that it allows and that no file has. "New" is a key of version 2, which no TOML file had and `protospec.py` does not know.

### Routine

| Key | Value | New form |
| --- | --- | --- |
| `id` | integer | `routine NAME = 29463` |
| `port` | string | `on connection` |
| `port` | list of strings | `on service, session` |
| `one_way` | boolean | `-> none`. Never `false` |
| `one_way_evidence` | string | `-> #[binary] none` |
| `status_only` | boolean | `-> status`. Never `false` |
| `summary` | string | `///` in front of `routine` |
| `summary_evidence` | string | `#[inferred]` in front of `routine` |
| `client` | string | `#[client = "…"]`. New |
| `request` | list of tables | `request { … }` |
| `reply` | list of tables | `reply { … }` |
| `error` | list of tables | `errors { … }` |
| `fact` | list of tables | `facts { … }` |
| `rule` | list of tables | `rules { … }` |
| `unknown` | list of tables | `unknowns { … }` |

### `[[request]]` and `[[reply]]`

| Key | Value | New form |
| --- | --- | --- |
| `name` | string | `NAME: …`, or `_: …` without one |
| `type` | string | The type, see [T1](#5-types-of-fields). With `size_of` and `count_of` it is `u32`, and not written |
| `in` | string | `"memory"`: `Memory<…>`. `"port"`: `Port<…>`, `MemoryEntry<…>` or `Semaphore<…>` |
| `right` | string | `Port<MOVE_SEND>` |
| `list` | boolean | `[T]`. Never `false` |
| `times` | integer | `[T; 6]` |
| `size_of` | string | `SizeOf<shape>` |
| `count_of` | string | `CountOf<windows>` |
| `max` | integer | `#[max = 1024]` |
| `meaning` | string | `///` |
| `unknown` | string | `#[unknown]`, with `///` if it is not empty |
| `ignored` | string | `#[ignored]`, with `///` if it is not empty. Not used |
| `evidence` | string | `#[recorded]` and so on |
| `note` | string | `#[note = "…"]`. Not used |
| `hex` | boolean | `#[hex]` or `#[hex = false]` |
| `counted` | boolean | `#[tally]` or `#[tally = false]` |
| `plain` | boolean | `#[plain]`. Never `false`. New |
| `none` | integer or string | `#[none = 0]`, or `#[none = min]` for `"min"` and `#[none = max]` for `"max"`. New |

### `[[error]]`

| Key | Value | New form |
| --- | --- | --- |
| `code` | integer | The number, such as `1001` |
| `when` | string | `///` |
| `evidence` | string | `#[binary]` and so on |
| `recorded` | boolean | `#[in_recordings]`. Never `false` |

### `[[fact]]` of a routine, a type or a format

| Key | Value | New form |
| --- | --- | --- |
| `text` | string | `"…"` |
| `evidence` | string | `#[recorded]` and so on |
| `holds` | list of tables | `"…" holds { … }`. Only in a routine |

### `holds`

| Key | Value | New form |
| --- | --- | --- |
| `when` | table | The properties before `=>` |
| `then` | table | The properties after `=>` |
| `count` | integer | `count 60` |
| `in` | string | `in "dock"` |

### `when` and `then`

| Key | Value | New form |
| --- | --- | --- |
| The name of a field | integer | `flags: 0x94` |
| The name of a field | float | `width: 232.0` |
| The name of a field | string | `shape: "empty"` |

### `[[rule]]` of a routine, a type or a format

| Key | Value | New form |
| --- | --- | --- |
| `id` | string | `state_page`, with `_` for each `-` |
| `who` | string | `server` or `client` |
| `level` | string | `must`, `must not`, `should`, `should not` or `may` |
| `text` | string | `{ "…" }` |
| `why` | string | `///` |
| `evidence` | string | `#[binary]` and so on |

No format has a rule yet.

### `[[unknown]]` of a routine, a type or a format

| Key | Value | New form |
| --- | --- | --- |
| `text` | string | `"…"` |

### Type

| Key | Value | New form |
| --- | --- | --- |
| `kind` | string | The first word: `id`, `enum`, `flags`, `quantity` for `number`, `struct`, `blob` for `bytes`, or `unit`, which is new |
| `parameter` | string | `struct Size<T>` or `blob Region<U>`. New |
| `wire` | string | `: u32`, `: [u8; 16]` for `u8[16]`, `: [i32]` for `i32[]` |
| `summary` | string | `///` in front of the first word |
| `evidence` | string | `#[header]` in front of the first word |
| `hex` | boolean | `#[hex]` or `#[hex = false]` |
| `counted` | boolean | `#[tally]` or `#[tally = false]` |
| `apple` | table | `#[apple = "…", source = header, found_in = "…"]` |
| `field` | list of tables | The fields in the braces of a `struct` |
| `value` | list of tables | The values in the braces of all others |
| `other_values` | string | `///` in front of `others` |
| `other_values_evidence` | string | `#[binary]` in front of `others` |
| `life` | table | `lifetime { … }` |
| `fact` | list of tables | `facts { … }` |
| `rule` | list of tables | `rules { … }` |
| `unknown` | list of tables | `unknowns { … }` |

### `apple` of a type

| Key | Value | New form |
| --- | --- | --- |
| `name` | string | `apple = "…"` |
| `source` | string | `source = header`, `binary` or `community` |
| `where` | string | `found_in = "…"` |

### `[[field]]` of a struct

| Key | Value | New form |
| --- | --- | --- |
| `name` | string | `NAME: …` |
| `type` | string | The type, or the parameter |
| `times` | integer | `[T; 2]`. Not used |
| `plain`, `none` | | As in a message. New |
| `meaning` | string | `///` |
| `unknown` | string | `#[unknown]`, with `///` if it is not empty |
| `hex` | boolean | `#[hex]` or `#[hex = false]`. Not used |
| `evidence` | string | `#[header]` and so on |

### `[[value]]` of a type

| Key | Value | New form |
| --- | --- | --- |
| `value` | integer | `NAME = 2` |
| `value` | string | `NAME = "…"` |
| `bit` | integer | `NAME = 1 << 11` |
| `name` | string | `NAME = …`, or `_ = …` without one |
| `apple` | string | `#[apple = "…"]` |
| `meaning` | string | `///` |
| `unknown` | string | `#[unknown]`, with `///` if it is not empty |
| `evidence` | string | `#[header]` and so on |

### `[life]`

| Key | Value | New form |
| --- | --- | --- |
| `made_by` | string | `made_by: "…"` |
| `ends_with` | string | `ends_with: "…"` |
| `after` | string | `after_end: "…"` |
| `evidence` | string | `#[recorded]` in front of `lifetime` |

### Format

| Key | Value | New form |
| --- | --- | --- |
| `kind` | string | The first word: `message`, `record`, `encoding` for `data`, or `shmem` for `memory` |
| `sent_by` | string | `from server`, `from client`, or `from server, client` for `both` |
| `summary` | string | `///` in front of the first word |
| `summary_evidence` | string | `#[recorded]` in front of the first word |
| `panel` | list of tables | `layout "…" { … }`, one after another |
| `from` | string | `page { port: GetEventShmem.scoreboard }` |
| `size` | integer | `page { size: 0x400 }` |
| `size_chosen` | boolean | `#[our_size]` in front of `page`. Never `false` |
| `mapped` | integer | `page { mapped: 0x400 }` |
| `access` | string | `page { access: read }`, or `read_write` for `read and write` |
| `evidence` | string | `#[binary]` in front of `page` |
| `examples` | list of strings | `examples { "…", }` |
| `fact` | list of tables | `facts { … }` |
| `rule` | list of tables | `rules { … }`. Not used |
| `unknown` | list of tables | `unknowns { … }` |

### `[[panel]]`

| Key | Value | New form |
| --- | --- | --- |
| `title` | string | `layout "…"` |
| `summary` | string | `///` |
| `closed` | boolean | `#[folded]`. Never `false` |
| `events` | string | `#[events = "…"]`. New |
| `field` | list of tables | The fields in its braces |

### `[[panel.field]]`

| Key | Value | New form |
| --- | --- | --- |
| `name` | string | `NAME`, or `_` without one |
| `type` | string | The type, or nothing if there is none. With `size_of` it is `u32`, and not written |
| `list` | boolean | `[T]`. Never `false` |
| `times` | integer | `[T; 2]` |
| `size_of` | string | `SizeOf<record>` |
| `big_endian` | boolean | `Be<T>`. Never `false` |
| `repeats` | string | `["Each band"]` |
| `key` | integer | `= 56` |
| `at` | integer | `#[offset = 0x194]` |
| `plain`, `none` | | As in a message. New |
| `bits` | list of integers | `#[bits(0..=11)]` |
| `hex` | boolean | `#[hex]` or `#[hex = false]` |
| `meaning` | string | `///` |
| `unknown` | string | `#[unknown]`, with `///` if it is not empty |
| `evidence` | string | `#[recorded]` and so on |
| `events` | string | `#[events = "…"]` |
| `seen` | string | `#[seen = "…"]` |
| `note` | string | `#[note = "…"]` |
| `value` | list of tables | The numbers in the braces of the field |

### `[[panel.field.value]]`

| Key | Value | New form |
| --- | --- | --- |
| `value` | integer | The number, such as `12` |
| `meaning` | string | `///` |
| `evidence` | string | `#[recorded]` and so on |

## 14 Where this differs from the issue

The issue decided most of the syntax with short examples. Its examples are valid here, apart from where their lines break and from the words in this table. These are additions and changes:

| What | Why |
| --- | --- |
| `recorded = true` on an error is `#[in_recordings]` | `recorded` is the evidence now, and an error can have both |
| `count 7 in "dock"`, not `in 7` | Five conditions name a recording, and "in 7 of dock" reads as a part of the dock |
| The evidence `run` and `public` is `tested` and `header` | `public` looks like the visibility of an item in Rust, and `run` does not say what was run |
| Other words than the keys of the TOML files, such as `layout` for `panel` | A key there was often named after how the book shows something. Here the word says what it is |
| Several `#[…]` in a row | The issue wants the parts of a long attribute on lines of their own. This does it as Rust does, without a line for each bracket |
| Apple's name for a type has `source` and `found_in` next to it | The issue only has `apple = "…"`, which stays the form for a value |
| The key of an event's field is `= 56`, not `= key 56` as in a later sketch | The issue says that a number after `=` identifies the thing. An offset only says where a field is, so it is `#[offset = 0x194]`, as `bits` is. Then `=` never needs a word behind it |

This version is stricter than `protospec.py` in some points. All files are fine with them:

- A field with `unknown` and no text needs an evidence too. The issue wants it always written out. `protospec.py` did not, and its tests had such fields without one.
- `holds` is only for a routine. `protospec.py` takes it in a type and a format as well, and then never verifies it.
- `access` is one of two words. `protospec.py` takes any text.
- The names of values are in capitals (**L10**), and a text has no empty line and no two spaces in a row (**L9**).

## 15 Open questions

The first seven are decided. The others have a recommendation.

### Decided

1. The key of an event's field is `= 56`, not `= key 56`.
2. The error that the recordings have is marked with `in_recordings`.
3. The version is in one file, `syntax.sky`, and not in a line of each file.
4. The formatter breaks texts again. A changed word can move the breaks of its whole text, but nobody has to break lines by hand. It never breaks inside of code or a link.
5. The formatter keeps an empty line of the author between two declarations, as `rustfmt` does. So the same data can have more than one form, which only differs in empty lines. Without them, long lists such as "Scrolling" in [`Event.sky`](examples/Event.sky) are hard to read.
6. There are no comments inside of properties. Allow them when somebody misses them.
7. The words need not be the keys of the TOML files. They say what a thing is to somebody who never saw those.

### Later, because they change the content

8. **`events` as names.** Two of its six texts are names of event types (`key` and `key, flags-changed`), one is numbers of types, and three are words (`all`, `posted events`, `events the server or a device made`). So a list of names cannot hold all of them today. Recommended: first give the texts that are no names another place, and then add `events(KEY_DOWN, KEY_UP)` with a type in which the names are looked up.
9. **Headings of `struct` and `bits` blocks by the book.** A layout needs its title now, because the data has it and `["Each band"]` uses it. Recommended: when the book makes the headings, make the title optional and give a repeated layout a name.
10. **`folded`** is about the look of the book. Recommended: drop it when the book makes its entries with this tool. It is one attribute, and nothing else depends on it.
11. **Texts that only repeat the type.** Most fields with `SizeOf` and `CountOf` have a text such as "Byte count of `shape`.". The type says that now. Recommended: remove them once the book can write that sentence itself.
12. **`mac` in the data.** Recommended: keep it until the Python tools are gone, and then use `recorded` there too.
13. **Exponents and infinity.** The largest `f64` and infinite bounds are values that a condition could need one day. JSON has no infinity, so that needs a decision about the output too. Recommended: add them when a fact needs them.
14. **Layouts that depend on a value**, such as `match kind { 1 => { … }, 2 => { … } }`, belong to [SugarplumProject/sugarplum#224](https://github.com/SugarplumProject/sugarplum/issues/224). In this grammar no field starts with a word and then another word, so there is room for it. Recommended: leave it out until then.

## 16 What was checked

All of this was done with version 1. The tool in Rust was checked with the definitions of build `20G1443`: 190 routines, 47 types and 15 formats. The two TOML files that have no form here ([section 13](#13-from-toml-to-the-new-form)) are not among them.

| Claim | How | Result |
| --- | --- | --- |
| Nothing is lost | `just compare-sky` in `skylight-protocol`, and a second comparison written on its own. Both compare the data with that of `tomllib`, with the kind of each number and the order of each list | 252 of 252 are the same |
| Nothing after it changes | `protospec.py export` with the data from the new files, without the two files on both sides | The same bytes, 641,283 of them |
| Every key has a form | A script listed each key with its place and the kind of its value, and looked for it in the tables of [section 13](#13-from-toml-to-the-new-form) | All are there, and each row of the tables is a key that `protospec.py` allows |
| The grammar is right and unambiguous | A script read the grammar out of this document and counted the parses of each file | Exactly one for each of the 252, and for each example |
| The checks find what `protospec.py` found | 4,200 changed definitions, each with one thing changed in the TOML form and in the new one | It finds all that `protospec.py` finds, apart from one change that the converter turned into something valid |
| The parser accepts nothing else | 3,000 changed files against the same grammar | It accepted none that the grammar refuses |
| No file breaks the tool | 100,000 files with other words, texts, spaces and comments | No panic. Each file that it accepted was formatted, parsed again and compared: no data and no comment was lost, and formatting again changed nothing |
| The checks of **C2** | `skylight-idl check` on all files | None is broken |
| The errors of [section 12](#12-versions-and-errors) and the code in this document | Tests read them out of this document | The place and the message are those written here, and the code has the form that the formatter writes |

Before that, a throwaway parser, formatter and converter in Python were written along with this document, to test it. They are not part of the repository. They knew an earlier version, with other words, with a form for the two files, and without **F4** and **F6** as they are now. These checks were only done with them:

| Claim | How | Result |
| --- | --- | --- |
| The book does not change | The book's renderer with the new parser in place of `read_toml`, for the entry of each routine, type and format | The same HTML |
| One output | Each file was given other spaces, line breaks and empty lines, three times, and formatted. The same with the blocks of 121 files in another order | The same text as before |

The examples in [`examples/`](examples) were written by the converter with this tool. Those that use something of version 2 were changed by hand.

**Not checked**: how GitHub colors the files, a full build of the book, and the generator of the Rust code. That one reads only the export, so it should see no difference.

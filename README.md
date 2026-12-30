# skylight-idl

The language that the [definitions of the SkyLight protocol](https://github.com/SugarplumProject/skylight-protocol) are written in, and the tool that checks and formats them, compares them with recordings and puts them into a book. It is part of [Sugarplum](https://github.com/SugarplumProject/sugarplum), which runs the macOS UI on Linux.

The tool knows the language and none of the content: the definitions are in a repository of their own. They use it for their checks, the [book](https://github.com/SugarplumProject/macos-internals) about WindowServer has its reference from it, and the build of our [Rust code](https://github.com/SugarplumProject/rust) uses its library. The plan is in [SugarplumProject/sugarplum#213](https://github.com/SugarplumProject/sugarplum/issues/213).

The language is described in [`docs/SYNTAX.md`](docs/SYNTAX.md). The tool knows its version 2, and no older one. [`docs/examples`](docs/examples) has whole definitions.

## Use

```bash
skylight-idl check definitions            # tell what is wrong
skylight-idl fmt definitions              # write each file in its one form
skylight-idl fmt --check definitions      # only tell which files have another form
skylight-idl verify definitions RECORDING…  # compare the counts, facts and examples with recordings
skylight-idl count definitions RECORDING…   # write what recordings have to `counts/`, then verify
skylight-idl book                         # put them into the pages of a book, as a preprocessor of mdBook
```

A path is a file, or a folder that is searched for `.sky` files. `-` is standard input. The top folder of the definitions needs a file `syntax.sky` with the version of the language in it. The top folder of the definitions has a `recordings.toml`. For that folder, `check` also compares the files with each other, with the counts and the vectors in TOML, and with the table of the server's messages. For a folder below it or a single file it checks only each file alone, and says so. The table is the one `.tsv` file beside the folder, or the one behind `--table`. The tool names a routine that was not counted in a recording, which is no error.

`verify` and `count` need recordings of WindowServer's messages, which are private. Each is the `ws-dtrace.txt` of Sugarplum's probe in a folder that `recordings.toml` names, or that folder. Those that are counted together have to be there together. If one can't be read, `verify` still compares the others and then fails, and `count` writes nothing.

Errors go to standard error, and the exit status is 1 if there are any. Of each file, the first 20 errors are shown, and how many more there are. `NO_COLOR` turns the colors off.

## In a book

`skylight-idl book` is a preprocessor of [mdBook](https://rust-lang.github.io/mdBook/), so `mdbook build` runs it. Its settings are in `book.toml`:

```toml
[preprocessor.definitions]
command = "skylight-idl book"
definitions = "definitions"                     # the folder, from where book.toml is
table = "20G1443.tsv"                           # if it is not the one beside the folder
rust-docs = "https://…/my_crate/index.html"     # documentation that finds a type by its name
statuses = ["done", "to do"]                    # the words that an "Our server" line can start with

[preprocessor.definitions.topics]               # where the links in the definitions go
"note:levels" = "windows.md#levels"

[[preprocessor.definitions.subsystems]]         # each part of the table, in the order of the list
name = "CGXWindowServer"
port = "session"                                # none if its messages go to a client
```

A page has directives, each in a line of its own, such as `{{routine CreateWindow}}` for an entry under the heading with that name. The documentation of [`book`](src/book.rs) lists them, and [`options.rs`](src/book/options.rs) says more about each setting. A line `> **Our server:** done. …` or `> **Apps:** …` gets a label. If a name has no page, or a page names something that is not there, the build fails and says where.

## The library

A Rust program can read the definitions. The program itself and the book are behind the features `cli` and `book`, which are on by default, so leave them out:

```toml
[dependencies]
skylight-idl = { git = "https://github.com/SugarplumProject/skylight-idl", rev = "…", default-features = false }
```

```rust
use skylight_idl::definitions::Way;
use skylight_idl::folder::load;
use skylight_idl::layout::Layouts;

let loaded = load("definitions".as_ref(), None)?; // or everything that is wrong with the files
let layouts = Layouts::new(&loaded.definitions);
for (name, document) in &loaded.definitions.routines {
    let message = layouts.message(&document.content.routine, Way::Request)?;
    …
}
```

- `folder` reads a folder with its table and says which files that were, for a build script. It checks each file alone, and `checks::check_all` compares them.
- `parser` reads one file into the types of `ast`, `checks` finds what is wrong with it, and `formatter` writes it again.
- `definitions` holds all files together. It also says what was seen in all recordings (`Definitions::seen`).
- `recordings` reads recordings, counts what they have of each routine, and compares the definitions with them.
- `layout` says where each field is, and `decode` reads bytes with that. `layout::Types` also answers for a type with an argument, such as `Rect<Points<f32>>`: its size, its numbers, and its fields with the argument in place of the parameter.
- `rust_names` has the rules for names in Rust, such as those of a field that nobody understands. The book and the generator of our Rust code share them.

## Checks

`just check` runs all of them. The dev shell (`nix develop`, or direnv) has what it needs. Run `just install-git-hooks` once per clone.

## Issues

Issues are kept in one place, the [Sugarplum repository](https://github.com/SugarplumProject/sugarplum/issues). In a commit message, name an issue in full: `SugarplumProject/sugarplum#213`.

## License

[Mozilla Public License 2.0](LICENSE).

_Not affiliated with, authorized, sponsored or endorsed by Apple Inc. macOS and SkyLight are Apple's._

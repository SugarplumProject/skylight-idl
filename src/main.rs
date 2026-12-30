//! The command line tool: checks, formats and converts definitions, and compares them with recordings.

mod input;
mod replace;
mod report;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use input::{Input, find, read_one};
use replace::replace;
use report::Report;
use serde::Serialize;
use serde_json::ser::PrettyFormatter;
use skylight_idl::ast::{Content, File};
use skylight_idl::checks::{VERSION_FILE, check_all};
use skylight_idl::diagnostic::Diagnostic;
use skylight_idl::export::{Problem, export};
use skylight_idl::folder::{Loaded, RECORDINGS, has_everything, load, without_recordings};
use skylight_idl::formatter::format;
use skylight_idl::json;
use skylight_idl::layout::Layouts;
use skylight_idl::recordings::{Recorded, Traces};
use skylight_idl::source::{Source, Span};

/// Reads the definitions of the SkyLight protocol.
#[derive(Parser)]
#[command(version)]
struct Arguments {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Put the definitions into the pages of a book: mdBook runs this as a preprocessor
    #[cfg(feature = "book")]
    Book {
        #[command(subcommand)]
        question: Option<BookQuestion>,
    },
    /// Tell what is wrong with the files. For a folder with a `recordings.toml` that is everything: what the files say about
    /// each other, the counts, the examples and the server's table
    Check {
        /// The table of the server's messages, if it is not the one `.tsv` file beside the folder
        #[arg(long)]
        table: Option<PathBuf>,
        #[command(flatten)]
        paths: Paths,
    },
    /// Write what the recordings have of each routine to `counts/`, and then do what `verify` does
    Count(Recordings),
    // Temporary, see the `export` module of the library.
    /// Write everything about the messages as JSON, with their layouts
    Export {
        /// The table of the server's messages, if it is not the one `.tsv` file beside the folder
        #[arg(long)]
        table: Option<PathBuf>,
        /// The folder with all definitions
        definitions: PathBuf,
    },
    /// Write the files in their one form
    Fmt {
        /// Only tell which files have another form
        #[arg(long)]
        check: bool,
        #[command(flatten)]
        paths: Paths,
    },
    // Temporary, see the `json` module of the library.
    /// Write what the files say as JSON
    Json {
        #[command(flatten)]
        paths: Paths,
    },
    /// Compare the counts, the facts with conditions and the examples with the recordings
    Verify(Recordings),
}

/// What mdBook asks before it sends a book.
#[cfg(feature = "book")]
#[derive(Subcommand)]
enum BookQuestion {
    /// Tell by the exit status whether the pages can be for this renderer
    Supports {
        /// The name of the renderer
        renderer: String,
    },
}

#[derive(clap::Args)]
struct Recordings {
    /// The table of the server's messages, if it is not the one `.tsv` file beside the folder
    #[arg(long)]
    table: Option<PathBuf>,
    /// The folder with all definitions
    definitions: PathBuf,
    /// Recordings: each is a `ws-dtrace.txt`, or its folder
    #[arg(required = true, value_name = "RECORDING")]
    recordings: Vec<PathBuf>,
}

#[derive(clap::Args)]
struct Paths {
    /// Files, or folders with `.sky` files; `-` is standard input
    #[arg(required = true, value_name = "PATH")]
    paths: Vec<PathBuf>,
}

fn main() -> anyhow::Result<ExitCode> {
    let mut report = Report::new();
    match Arguments::parse().command {
        #[cfg(feature = "book")]
        Command::Book { question } => return book(question, &mut report),
        Command::Check { table, paths } => {
            check_paths(&paths.paths, table.as_deref(), &mut report)?;
        }
        Command::Count(recordings) => {
            if write_counts(&recordings, &mut report)? {
                verify(&recordings, &mut report)?;
            }
        }
        Command::Verify(recordings) => verify(&recordings, &mut report)?,
        Command::Export { table, definitions } => {
            write_export(&definitions, table.as_deref(), &mut report)?;
        }
        Command::Fmt { check, paths } => {
            read_all(&paths.paths, &mut report, |report, input, source, file| {
                format_one(report, input, source, &format(file), check)
            })?;
        }
        Command::Json { paths } => write_json(&paths.paths, &mut report)?,
    }
    Ok(status(report.errors() == 0))
}

const fn status(is_fine: bool) -> ExitCode {
    if is_fine {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Answers mdBook, or gives it the book with its new pages.
#[cfg(feature = "book")]
fn book(question: Option<BookQuestion>, report: &mut Report) -> anyhow::Result<ExitCode> {
    use skylight_idl::book::{BookError, preprocess, supports};

    if let Some(BookQuestion::Supports { renderer }) = question {
        return Ok(status(supports(&renderer)));
    }
    let input = std::io::read_to_string(std::io::stdin())?;
    match preprocess(&input) {
        Ok(book) => std::io::stdout().write_all(book.as_bytes())?,
        Err(BookError::Definitions(problems)) => {
            problems
                .iter()
                .for_each(|problem| report.show_problem(problem));
        }
        Err(error) => report.show_without_place(&error.to_string(), None, None),
    }
    Ok(status(report.errors() == 0))
}

/// Reads and checks each file, and gives those without an error to `each`.
fn read_all(
    paths: &[PathBuf],
    report: &mut Report,
    mut each: impl FnMut(&mut Report, &Input, &Source, &File) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    for input in find(paths, report) {
        if let Some((source, file)) = read_one(&input, report) {
            each(report, &input, &source, &file)?;
        }
    }
    Ok(())
}

/// Checks each folder with all definitions as a whole, and each other file alone. The top folder of the definitions is never
/// checked in only that way, because one could take that for everything.
fn check_paths(paths: &[PathBuf], table: Option<&Path>, report: &mut Report) -> anyhow::Result<()> {
    let (folders, others): (Vec<_>, Vec<_>) =
        paths.iter().cloned().partition(|path| has_everything(path));
    let before = report.errors();
    for path in &others {
        if path.join(VERSION_FILE).is_file() {
            let help = "to check files alone, name them or a folder below this one";
            report.show_problem(&without_recordings(path).with_help(help));
        }
    }
    if folders.is_empty() && report.errors() == before && table.is_some() {
        let message = format!("a table is only for a folder with a `{RECORDINGS}`");
        report.show_without_place(&message, table, None);
        return Ok(());
    }
    if !others.is_empty() {
        read_all(&others, report, |_, _, _, _| Ok(()))?;
        if report.errors() == before {
            let note = format!(
                "note: only each file alone was checked. For the rest, name the folder with \
                 `{RECORDINGS}`"
            );
            writeln!(std::io::stdout(), "{note}")?;
        }
    }
    for folder in folders {
        let Some(Loaded {
            definitions, table, ..
        }) = report.ok(load(&folder, table))
        else {
            continue;
        };
        let mut output = std::io::stdout().lock();
        for note in definitions.not_counted() {
            writeln!(output, "note: {note}")?;
        }
        let problems = check_all(&definitions, &table);
        for (source, errors) in &problems {
            report.show_all(errors, source);
        }
        if problems.is_empty() {
            writeln!(
                output,
                "check: ok, {} routines, {} types, {} formats",
                definitions.routines.len(),
                definitions.types.len(),
                definitions.formats.len()
            )?;
        }
    }
    Ok(())
}

/// Gives `each` what the recordings have, with the definitions.
fn with_recordings(
    Recordings {
        table,
        definitions,
        recordings,
    }: &Recordings,
    report: &mut Report,
    each: impl FnOnce(&mut Report, &Recorded<'_>) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let Some(Loaded { definitions, .. }) = report.ok(load(definitions, table.as_deref())) else {
        return Ok(());
    };
    let Some(traces) = report.ok(Traces::read(&definitions, recordings)) else {
        return Ok(());
    };
    let layouts = Layouts::new(&definitions);
    match Recorded::new(&layouts, &traces) {
        Ok(recorded) => each(report, &recorded),
        Err(problems) => {
            for (source, errors) in &problems {
                report.show_all(errors, source);
            }
            Ok(())
        }
    }
}

/// Writes the files in `counts/`. Tells whether all of them are written.
fn write_counts(recordings: &Recordings, report: &mut Report) -> anyhow::Result<bool> {
    let folder = recordings.definitions.join("counts");
    let before = report.errors();
    with_recordings(recordings, report, |report, recorded| {
        for (name, text) in recorded.counts() {
            let path = folder.join(format!("{name}.toml"));
            let result = if path.exists() {
                replace(&path, &text)
            } else {
                std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(&path, &text))
            };
            match result {
                Ok(()) => writeln!(std::io::stdout(), "wrote {}", path.display())?,
                Err(error) => {
                    let message = format!("can't write this: {error}");
                    report.show_without_place(&message, Some(&path), None);
                }
            }
        }
        Ok(())
    })?;
    Ok(report.errors() == before)
}

fn verify(recordings: &Recordings, report: &mut Report) -> anyhow::Result<()> {
    with_recordings(recordings, report, |report, recorded| {
        let problems = recorded.verify();
        for (source, errors) in &problems {
            report.show_all(errors, source);
        }
        if problems.is_empty() {
            let routines = recorded.routines();
            writeln!(std::io::stdout(), "verify: ok, {routines} routines")?;
        }
        Ok(())
    })
}

/// Writes everything as JSON, or nothing after an error.
fn write_export(folder: &Path, table: Option<&Path>, report: &mut Report) -> anyhow::Result<()> {
    let Some(Loaded {
        definitions, table, ..
    }) = report.ok(load(folder, table))
    else {
        return Ok(());
    };
    match export(&definitions, &table) {
        Ok(data) => write_pretty(&data, b" "),
        Err(Problem { file, error }) => {
            report.show(&error, file);
            Ok(())
        }
    }
}

/// Writes JSON with this indentation, and a line break at its end.
fn write_pretty(data: &serde_json::Value, indent: &[u8]) -> anyhow::Result<()> {
    let mut output = std::io::BufWriter::new(std::io::stdout().lock());
    let formatter = PrettyFormatter::with_indent(indent);
    data.serialize(&mut serde_json::Serializer::with_formatter(
        &mut output,
        formatter,
    ))?;
    writeln!(output)?;
    output.flush()?;
    Ok(())
}

/// Writes a file that has another form, or only tells that it has.
fn format_one(
    report: &mut Report,
    input: &Input,
    source: &Source,
    formatted: &str,
    only_check: bool,
) -> anyhow::Result<()> {
    /// Points at the first character that the formatter would change.
    fn other_form(text: &str, formatted: &str) -> Diagnostic {
        let same: usize = text
            .chars()
            .zip(formatted.chars())
            .take_while(|(old, new)| old == new)
            .map(|(character, _)| character.len_utf8())
            .sum();
        let next = text[same..].chars().next().map_or(0, char::len_utf8);
        Diagnostic::error(
            Span::new(same, same + next),
            "the formatter writes this in another way",
        )
        .help("run `skylight-idl fmt`")
    }

    let is_same = source.text() == formatted;
    if only_check {
        if !is_same {
            report.show(&other_form(source.text(), formatted), source);
        }
        return Ok(());
    }
    match input.path() {
        None => std::io::stdout().write_all(formatted.as_bytes())?,
        Some(path) if !is_same => {
            // The other files can still be written.
            if let Err(error) = replace(path, formatted) {
                report.show_without_place(&format!("can't write this: {error}"), Some(path), None);
            }
        }
        Some(_) => {}
    }
    Ok(())
}

/// One object with the data of each file, or only the data for standard input. After an error it writes nothing.
fn write_json(paths: &[PathBuf], report: &mut Report) -> anyhow::Result<()> {
    let mut all = serde_json::Map::new();
    let mut from_standard_input = None;
    read_all(paths, report, |report, input, _, file| {
        let Content::Item(item) = &file.content.value else {
            return Ok(());
        };
        let data = json::data(item);
        let Some(key) = input.key() else {
            from_standard_input = Some(data);
            return Ok(());
        };
        if all.insert(key.clone(), data).is_some() {
            let message = format!("two of the folders have the definition `{key}`");
            report.show_without_place(&message, input.path(), None);
        }
        Ok(())
    })?;
    if report.errors() > 0 {
        return Ok(());
    }
    write_pretty(&from_standard_input.unwrap_or(all.into()), b"  ")
}

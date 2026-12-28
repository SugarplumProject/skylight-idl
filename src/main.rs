//! The command line tool: checks, formats and converts definitions.

mod inputs;
mod replace;
mod report;

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use inputs::{Input, Inputs};
use replace::replace;
use report::Report;
use skylight_idl::ast::{Content, File};
use skylight_idl::checks::check;
use skylight_idl::diagnostic::Diagnostic;
use skylight_idl::formatter::format;
use skylight_idl::json;
use skylight_idl::parser::parse;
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
    /// Tell what is wrong with the files
    Check {
        #[command(flatten)]
        paths: Paths,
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
        Command::Check { paths } => {
            read_all(&paths.paths, &mut report, |_, _, _, _| Ok(()))?;
        }
        Command::Fmt { check, paths } => {
            read_all(&paths.paths, &mut report, |report, input, source, file| {
                format_one(report, input, source, &format(file), check)
            })?;
        }
        Command::Json { paths } => write_json(&paths.paths, &mut report)?,
    }
    Ok(if report.has_errors() {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

/// Reads and checks each file, and gives those without an error to `each`.
fn read_all(
    paths: &[PathBuf],
    report: &mut Report,
    mut each: impl FnMut(&mut Report, &Input, &Source, &File) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let Some(inputs) = Inputs::find(paths, report) else {
        return Ok(());
    };
    for input in inputs.all() {
        let Some(source) = input.read(report) else {
            continue;
        };
        let file = match parse(&source) {
            Ok(file) => file,
            Err(error) => {
                report.show(&error, &source);
                continue;
            }
        };
        let errors = check(&file, input.file_name());
        report.show_all(&errors, &source);
        if errors.is_empty() {
            each(report, input, &source, &file)?;
        }
    }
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
    if report.has_errors() {
        return Ok(());
    }
    let mut output = std::io::stdout().lock();
    serde_json::to_writer_pretty(&mut output, &from_standard_input.unwrap_or(all.into()))?;
    writeln!(output)?;
    Ok(())
}

//! `check` and `export` with a folder of all definitions. The folder is the one in `tests/data`.

use std::fs;
use std::path::{Path, PathBuf};

use crate::folder::{ALONE, Folder, done, short};

const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data");
const FINE: &str = "check: ok, 9 routines, 7 types, 7 formats\n";

/// All files below a folder.
fn files(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).expect("a folder with test data");
    let entries = entries.map(|entry| entry.expect("a file").path());
    entries
        .flat_map(|path| {
            if path.is_dir() {
                files(&path)
            } else {
                vec![path]
            }
        })
        .collect()
}

/// A copy of the folder with the definitions and the table.
pub(crate) fn copy(name: &str) -> Folder {
    let texts: Vec<_> = files(Path::new(DATA))
        .into_iter()
        .map(|path| {
            let text = fs::read_to_string(&path).expect("a text");
            let below = path.strip_prefix(DATA).expect("a path below it");
            (below.to_str().expect("a name").to_owned(), text)
        })
        .collect();
    let texts: Vec<_> = texts
        .iter()
        .map(|(path, text)| (path.as_str(), text.as_str()))
        .collect();
    Folder::new(name, &texts)
}

impl Folder {
    /// Puts another text in one place of a file.
    #[track_caller]
    pub(crate) fn replace(&self, path: &str, old: &str, new: &str) {
        let text = self.read(path);
        assert!(text.contains(old), "{old:?} is not in {path}");
        fs::write(self.0.join(path), text.replacen(old, new, 1)).expect("the file");
    }
}

#[test]
fn everything_is_fine() {
    let folder = copy("everything");
    assert_eq!(folder.run(&["check", "definitions"], ""), done(FINE));
    // The table is beside the folder, wherever the program runs.
    let inside = Folder(folder.0.join("definitions"));
    assert_eq!(inside.run(&["check", "."], ""), done(FINE));
    // A part of it is checked by itself, and not with the others.
    assert_eq!(folder.run(&["check", "definitions/types"], ""), done(ALONE));
}

#[test]
fn what_was_not_counted_is_noted() {
    let folder = copy("not_counted");
    folder.replace(
        "definitions/counts/one.toml",
        "[SetArea]\nsamples = 1\n",
        "",
    );
    let note = "note: not counted in `one`: SetArea. `skylight-idl count` does it\n";
    assert_eq!(
        folder.run(&["check", "definitions"], ""),
        done(&format!("{note}{FINE}"))
    );
    let (is_fine, output, errors) = folder.run(&["export", "definitions"], "");
    assert!(is_fine && errors.is_empty());
    assert!(
        output.starts_with("{\n \"format\": 8,\n \"build\": \"made-up\",\n"),
        "{output}"
    );
    assert!(output.ends_with("\n}\n"));
}

#[test]
fn the_errors_of_all_files_are_shown() {
    let folder = copy("all_files");
    folder.replace("definitions/recordings.toml", "about", "abuot");
    folder.replace("definitions/types/Mode.sky", "ON = 1", "ON = x");
    folder.replace("definitions/vectors/GetThing.toml", "title", "titel");
    folder.replace("made-up.tsv", "msgh_id", "id");
    for command in ["check", "export"] {
        let (is_fine, output, errors) = folder.run(&[command, "definitions"], "");
        assert!(!is_fine);
        assert_eq!(output, "");
        let places: Vec<_> = short(&errors)
            .into_iter()
            .filter(|line| line.starts_with("-->"))
            .map(|line| line.split(':').next().unwrap_or_default().to_owned())
            .collect();
        assert_eq!(
            places,
            [
                "--> made-up.tsv",
                "--> definitions/recordings.toml",
                "--> definitions/types/Mode.sky",
                "--> definitions/vectors/GetThing.toml",
            ],
            "{errors}"
        );
    }
}

#[test]
fn a_problem_between_files_points_at_its_place() {
    let folder = copy("between");
    folder.replace(
        "definitions/routines/things/GetThing.sky",
        "thing: ThingId",
        "thing: Tags",
    );
    folder.replace("definitions/counts/one.toml", "[[1, 2]]", "[[3, 2]]");
    let (is_fine, output, errors) = folder.run(&["check", "definitions"], "");
    assert!(!is_fine);
    assert_eq!(output, "");
    let shown = short(&errors);
    assert!(
        shown.contains(&"--> definitions/counts/one.toml:6:1"),
        "{errors}"
    );
    assert!(
        shown
            .iter()
            .any(|line| line.starts_with("--> definitions/routines/things/GetThing.sky:")),
        "{errors}"
    );
}

#[test]
fn the_table_is_the_only_one_or_named() {
    let folder = copy("table");
    fs::write(folder.0.join("other.tsv"), folder.read("made-up.tsv")).expect("a new file");
    for command in ["check", "export"] {
        let (is_fine, output, errors) = folder.run(&[command, "definitions"], "");
        assert!(!is_fine);
        assert_eq!(output, "");
        assert!(
            errors.starts_with("error: more than one `.tsv` file with the table is beside"),
            "{errors}"
        );
    }
    let arguments = ["check", "definitions", "--table", "other.tsv"];
    assert_eq!(folder.run(&arguments, ""), done(FINE));
    let (_, output, _) = folder.run(&["export", "--table", "other.tsv", "definitions"], "");
    assert!(output.contains("\"build\": \"other\""));

    for table in ["made-up.tsv", "other.tsv"] {
        fs::remove_file(folder.0.join(table)).expect("the table");
    }
    let (is_fine, _, errors) = folder.run(&["check", "definitions"], "");
    assert!(!is_fine);
    assert!(
        errors.starts_with("error: no `.tsv` file with the table is beside"),
        "{errors}"
    );
    let (is_fine, _, errors) = folder.run(&arguments, "");
    assert!(!is_fine && errors.contains("other.tsv"), "{errors}");
}

#[test]
fn only_all_definitions_have_a_table_and_an_export() {
    let folder = copy("not_all");
    let (is_fine, _, errors) = folder.run(
        &["check", "definitions/types", "--table", "made-up.tsv"],
        "",
    );
    assert!(!is_fine);
    assert!(
        errors.contains("a table is only for a folder with a `recordings.toml`"),
        "{errors}"
    );
    let (is_fine, output, errors) = folder.run(&["export", "definitions/types"], "");
    assert!(!is_fine);
    assert_eq!(output, "");
    assert!(
        errors.contains("no `recordings.toml` in this folder"),
        "{errors}"
    );
}

#[test]
fn nothing_else_reads_the_toml_files() {
    let folder = copy("toml_files");
    fs::write(folder.0.join("definitions/recordings.toml"), "no TOML").expect("the file");
    let (is_fine, output, errors) = folder.run(&["json", "definitions"], "");
    assert!(is_fine, "{errors}");
    assert!(!output.contains("Two runs."));
    assert_eq!(folder.run(&["fmt", "--check", "definitions"], ""), done(""));
}

#[test]
fn the_top_folder_is_never_checked_by_halves() {
    let folder = copy("by_halves");
    fs::remove_file(folder.0.join("definitions/recordings.toml")).expect("the recordings");
    let missing = "error: no `recordings.toml` in this folder, so it has not all definitions";
    for arguments in [
        &["check", "definitions"][..],
        &["check", "definitions/types", "definitions"],
        &["check", "definitions", "--table", "made-up.tsv"],
        &["export", "definitions"],
    ] {
        let (is_fine, output, errors) = folder.run(arguments, "");
        assert!(!is_fine && output.is_empty(), "{output}");
        assert_eq!(short(&errors), [missing, "--> definitions"], "{errors}");
    }
    let alone = [
        "check",
        "definitions/types",
        "definitions/routines/things/GetThing.sky",
    ];
    assert_eq!(folder.run(&alone, ""), done(ALONE));
}

#[test]
fn a_toml_file_in_a_wrong_folder_is_an_error() {
    let folder = copy("wrong_folders");
    let now = "error: this is not read: the definitions are `.sky` files now";
    let below = |name| format!("error: this is not read: the files are in `{name}/` itself");
    let mut wanted = Vec::new();
    for (path, message) in [
        ("routines/things/GetOld.toml", now.to_owned()),
        ("routines/GetOld.toml", now.to_owned()),
        ("types/Old.toml", now.to_owned()),
        ("formats/deep/Old.toml", now.to_owned()),
        ("counts/deep/one.toml", below("counts")),
        ("vectors/things/GetThing.toml", below("vectors")),
    ] {
        let path = format!("definitions/{path}");
        let full = folder.0.join(&path);
        fs::create_dir_all(full.parent().expect("a folder")).expect("a new folder");
        fs::write(full, "").expect("a new file");
        wanted.extend([message, format!("--> {path}")]);
    }
    for command in ["check", "export"] {
        let (is_fine, output, errors) = folder.run(&[command, "definitions"], "");
        assert!(!is_fine && output.is_empty(), "{output}");
        let mut found = short(&errors);
        // The files of one folder are in the order of their names.
        found[..4].rotate_left(2);
        assert_eq!(found, wanted, "{errors}");
    }
}

#[test]
fn a_definition_in_a_wrong_folder_is_an_error() {
    let folder = copy("wrong_place");
    let path = |name: &str| folder.0.join("definitions").join(name);
    fs::rename(path("types/Mode.sky"), path("formats/Mode.sky")).expect("another place");
    let inside = Folder(folder.0.join("definitions"));
    for (folder, arguments, place) in [
        (
            &folder,
            ["check", "definitions"],
            "--> definitions/formats/Mode.sky:3:6",
        ),
        (&inside, ["check", "."], "--> ./formats/Mode.sky:3:6"),
    ] {
        let (is_fine, _, errors) = folder.run(&arguments, "");
        assert!(!is_fine);
        assert_eq!(
            short(&errors),
            ["error: the file of a type is in `types/`", place]
        );
    }
}

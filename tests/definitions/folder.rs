//! Everything read from a disk. How the errors are shown is in the tests of the program.

use std::path::Path;

use skylight_idl::folder::{Problem, load};

const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data");

#[test]
fn a_folder_is_read_with_its_table() {
    let folder = Path::new(DATA).join("definitions");
    let loaded = load(&folder, None).expect("no problem");
    assert_eq!(loaded.definitions.routines.len(), 9);
    assert_eq!(loaded.table.build, "made-up");
    let names: Vec<_> = loaded
        .files
        .iter()
        .map(|path| path.strip_prefix(DATA).expect("a file below it"))
        .collect();
    for name in [
        "made-up.tsv",
        "definitions/syntax.sky",
        "definitions/recordings.toml",
        "definitions/counts/one.toml",
        "definitions/vectors/GetThing.toml",
        "definitions/types/Mode.sky",
        "definitions/routines/things/GetThing.sky",
    ] {
        let found = names.iter().filter(|found| **found == Path::new(name));
        assert_eq!(found.count(), 1, "{name}");
    }
    // The table can be another one.
    let table = Path::new(DATA).join("made-up.tsv");
    assert!(load(&folder, Some(&table)).is_ok());
}

#[test]
fn all_problems_are_given() {
    let folder = Path::new(DATA).join("definitions/types");
    let problems = load(&folder, None).expect_err("a problem");
    let [Problem::Whole { path, .. }] = &problems[..] else {
        panic!("{problems:?}");
    };
    assert_eq!(path.as_deref(), Some(&*folder));
    let shown = problems[0].to_string();
    assert!(
        shown.starts_with(&format!("{}: ", folder.display())),
        "{shown}"
    );

    let table = Path::new(DATA).join("definitions/recordings.toml");
    let problems = load(&Path::new(DATA).join("definitions"), Some(&table));
    let problems = problems.expect_err("a problem");
    let [Problem::InFile { file, errors }] = &problems[..] else {
        panic!("{problems:?}");
    };
    assert!(file.name().ends_with("recordings.toml"));
    assert!(errors[0].message.contains("no column"), "{errors:?}");
    let shown = problems[0].to_string();
    let start = format!("{}:2:1: {}", file.name(), errors[0].message);
    assert!(shown.starts_with(&start), "{shown}");
}

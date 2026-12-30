//! What can be read: the files of the recordings, and the table.

use crate::support::{Set, TABLE, broken};

#[test]
fn a_toml_file_has_only_keys_that_are_known() {
    broken(
        "recordings.toml",
        "about =",
        "abuot =",
        "recordings.toml: unknown field `abuot`",
    );
    broken(
        "recordings.toml",
        "about = \"Two runs.\"",
        "",
        "missing field `about`",
    );
    broken(
        "counts/one.toml",
        "samples = 3",
        "",
        "counts/one.toml: missing field `samples`",
    );
    broken(
        "counts/one.toml",
        "mode = { values",
        "mode = { valves",
        "unknown field `valves`",
    );
    broken(
        "counts/one.toml",
        "refused =",
        "refuse =",
        "unknown field `refuse`",
    );
    broken(
        "vectors/GetThing.toml",
        "title =",
        "titel =",
        "unknown field `titel`",
    );
    broken(
        "vectors/GetThing.toml",
        "title = \"thing 7\"",
        "",
        "missing field `title`",
    );
    broken(
        "vectors/GetThing.toml",
        "[[vector]]",
        "[[vectors]]",
        "unknown field `vectors`",
    );
    broken(
        "vectors/GetThing.toml",
        "\"recorded\"",
        "\"heard\"",
        "unknown variant `heard`",
    );
    broken("recordings.toml", "[one]", "[one", "recordings.toml: ");
}

#[test]
fn a_value_is_there_with_its_number() {
    for wrong in ["[[1]]", "[[1, 2, 3]]", "[[1, -2]]", "[[1, \"2\"]]"] {
        broken(
            "counts/one.toml",
            "[[1, 2]]",
            wrong,
            "each value is `[VALUE, SAMPLES]`",
        );
    }
}

#[test]
fn bytes_are_pairs_of_digits() {
    for wrong in ["1211000", "121100zz", "1 2110000"] {
        broken(
            "vectors/GetThing.toml",
            "12110000",
            wrong,
            "pairs of hexadecimal digits",
        );
    }
}

#[test]
fn a_vector_has_the_words_of_the_language_for_its_evidence() {
    broken(
        "vectors/SetThings.toml",
        "\"binary\"",
        "\"mac\"",
        "no evidence `mac`: it is `recorded`, `binary`, `tested`, `inferred` or `header`",
    );
}

#[test]
fn a_name_is_there_once() {
    let text = "/// A.\nroutine GetThing = 100 on session -> status;\n";
    assert_eq!(
        Set::new()
            .with("routines/things2/GetThing.sky", text)
            .problems(),
        ["routines/things2/GetThing.sky: `GetThing` is in `routines/things/GetThing.sky` too"]
    );
    // A type and a format can have the same name: both are a `Region` here.
    assert_eq!(Set::new().problems(), [""; 0]);
}

#[test]
fn a_definition_is_in_the_folder_of_its_kind() {
    let fine = Set::new();
    for (file, places, folder) in [
        (
            "types/Mode.sky",
            &["routines/things", "formats", "types/a", ""][..],
            "a type is in `types/`",
        ),
        (
            "formats/Board.sky",
            &["types", "routines/things", "formats/a", ""],
            "a format is in `formats/`",
        ),
        (
            "routines/things/GetThing.sky",
            &["types", "formats", "routines", "routines/a/b", "things", ""],
            "a routine is in `routines/SUBJECT/`",
        ),
    ] {
        let name = file.rsplit('/').next().expect("a name");
        for place in places {
            let path = if place.is_empty() {
                name.to_owned()
            } else {
                format!("{place}/{name}")
            };
            let problems = fine
                .clone()
                .without(file)
                .with(&path, &fine.text(file))
                .problems();
            assert_eq!(problems, [format!("{path}: the file of {folder}")]);
        }
    }
}

#[test]
fn a_table_that_can_not_be_read() {
    broken(TABLE, "msgh_id", "id", "the table has no column `msgh_id`");
    broken(TABLE, "S\t100", "S\tx", "`x` is no number");
    broken(TABLE, "\t40\t36\t36", "\t\t36\t36", "`` is no number");
    broken(TABLE, "SetName", "GetThing", "`GetThing` is there twice");
    assert_eq!(
        Set::new().with(TABLE, "").problems(),
        ["made-up.tsv: the table has no column `subsystem`"]
    );
}

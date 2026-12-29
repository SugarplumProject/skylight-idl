//! What the program writes: the files that it formats, and the text or data on standard output.

use std::fs;

use crate::folder::{ALONE, BAD, Folder, GOOD, done, short};

#[test]
fn fmt_writes_only_what_changes() {
    let messy = "/// Moves.\nroutine MoveOther=1 on session->none;";
    let folder = Folder::new(
        "fmt",
        &[
            ("syntax.sky", "syntax 2;\n"),
            ("MoveThing.sky", GOOD),
            ("MoveOther.sky", messy),
            ("Bad.sky", BAD),
            ("Wrong.sky", messy),
        ],
    );
    let time = |name: &str| {
        let data = fs::metadata(folder.0.join(name)).expect("a file");
        data.modified().expect("a time")
    };
    let before = time("MoveThing.sky");
    let (is_fine, output, errors) =
        folder.run(&["fmt", "--check", "MoveThing.sky", "MoveOther.sky"], "");
    assert!(!is_fine && output.is_empty());
    assert_eq!(
        short(&errors),
        [
            "error: the formatter writes this in another way",
            "--> MoveOther.sky:2:18"
        ]
    );
    assert_eq!(folder.read("MoveOther.sky"), messy);

    assert!(!folder.run(&["fmt", "."], "").0);
    assert_eq!(
        folder.read("MoveOther.sky"),
        GOOD.replace("MoveThing", "MoveOther")
    );
    // A file with an error stays as it is.
    assert_eq!(
        (folder.read("Bad.sky"), folder.read("Wrong.sky")),
        (BAD.to_owned(), messy.to_owned())
    );
    assert_eq!(time("MoveThing.sky"), before);
    assert_eq!(
        folder.run(&["fmt", "--check", "MoveThing.sky", "MoveOther.sky"], ""),
        done("")
    );
}

#[test]
fn standard_input() {
    let folder = Folder::new("input", &[("MoveThing.sky", GOOD)]);
    let messy = "/// Moves.\nroutine MoveThing=1 on session->none;";
    assert_eq!(folder.run(&["fmt", "-"], messy), done(GOOD));
    assert_eq!(folder.run(&["check", "-"], messy), done(ALONE));
    assert!(!folder.run(&["fmt", "--check", "-"], messy).0);
    let (is_fine, output, errors) = folder.run(&["fmt", "-"], BAD);
    assert!(!is_fine && output.is_empty());
    assert_eq!(short(&errors)[1], "--> <stdin>:2:33");
    // It is one text, so it stands alone.
    let (is_fine, _, errors) = folder.run(&["check", "-", "MoveThing.sky"], GOOD);
    assert!(!is_fine);
    assert_eq!(
        short(&errors),
        ["error: `-` stands alone, without other paths"]
    );
}

/// This goes with the `json` command, in SugarplumProject/sugarplum#225.
#[test]
fn json_names_each_file_by_its_path_below_the_version() {
    let folder = Folder::new(
        "json",
        &[
            ("a/syntax.sky", "syntax 2;\n"),
            ("a/routines/things/MoveThing.sky", GOOD),
            ("b/syntax.sky", "syntax 2;\n"),
            ("b/routines/things/MoveThing.sky", GOOD),
            ("b/routines/Bad.sky", BAD),
        ],
    );
    let data = "{\n  \"id\": 1,\n  \"port\": \"session\",\n  \"summary\": \"Moves.\",\n  \"one_way\": true\n}";
    let all = format!(
        "{{\n  \"routines/things/MoveThing\": {}\n}}\n",
        data.replace('\n', "\n  ")
    );
    assert_eq!(folder.run(&["json", "a"], ""), done(&all));
    assert_eq!(
        folder.run(&["json", "a/routines/things/MoveThing.sky", "a"], ""),
        done(&all)
    );
    assert_eq!(folder.run(&["json", "-"], GOOD), done(&format!("{data}\n")));
    // After an error there is no output.
    let (is_fine, output, _) = folder.run(&["json", "a", "b/routines/Bad.sky"], "");
    assert!(!is_fine && output.is_empty());
    let (is_fine, output, errors) = folder.run(&["json", "a", "b/routines/things"], "");
    assert!(!is_fine && output.is_empty());
    assert_eq!(
        short(&errors)[0],
        "error: two of the folders have the definition `routines/things/MoveThing`"
    );
}

#[cfg(unix)]
mod on_unix {
    use std::fs::{OpenOptions, Permissions};
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::process::Command;

    use super::*;
    use crate::folder::PROGRAM;

    /// The definition with another name, and in another form.
    fn messy(name: &str) -> String {
        GOOD.replace("MoveThing", name).replace(" = ", "=")
    }

    /// The names of all files in the folder.
    fn names(folder: &Folder) -> Vec<String> {
        let entries = folder.0.read_dir().expect("a folder");
        let mut names: Vec<_> = entries
            .map(|entry| {
                entry
                    .expect("a file")
                    .file_name()
                    .into_string()
                    .expect("a name")
            })
            .collect();
        names.sort();
        names
    }

    /// A limit for the size of a file is like a full disk, and it also holds for root.
    #[test]
    fn a_file_that_can_not_be_written_stays_and_the_others_are_written() {
        let large = messy("B").replace("Moves.", &"It moves. ".repeat(1_000));
        let (first, last) = (messy("A"), messy("C"));
        let folder = Folder::new(
            "full",
            &[
                ("syntax.sky", "syntax 2;\n"),
                ("A.sky", &first),
                ("B.sky", &large),
                ("C.sky", &last),
            ],
        );
        // Without the `trap`, the signal for a file that is too large would end the program.
        let script = "trap '' XFSZ; ulimit -f 1; exec \"$@\"";
        let output = Command::new("sh")
            .args(["-c", script, "sh", PROGRAM, "fmt", "."])
            .current_dir(&folder.0)
            .output()
            .expect("the program");
        assert_eq!(output.status.code(), Some(1));
        let errors = String::from_utf8(output.stderr).expect("text");
        let errors = short(&errors);
        assert!(
            errors[0].starts_with("error: can't write this: "),
            "{errors:?}"
        );
        assert_eq!(errors[1..], ["--> ./B.sky"]);
        assert!(folder.read("B.sky") == large);
        for name in ["A", "C"] {
            let wanted = GOOD.replace("MoveThing", name);
            assert_eq!(folder.read(&format!("{name}.sky")), wanted);
        }
        assert_eq!(names(&folder), ["A.sky", "B.sky", "C.sky", "syntax.sky"]);
    }

    /// Not tested for root, who can write all files.
    #[test]
    fn a_file_that_is_read_only_stays() {
        let old = messy("MoveThing");
        let folder = Folder::new(
            "read_only",
            &[("syntax.sky", "syntax 2;\n"), ("MoveThing.sky", &old)],
        );
        let path = folder.0.join("MoveThing.sky");
        fs::set_permissions(&path, Permissions::from_mode(0o444)).expect("new permissions");
        if OpenOptions::new().write(true).open(&path).is_ok() {
            return;
        }
        let (is_fine, _, errors) = folder.run(&["fmt", "MoveThing.sky"], "");
        assert!(!is_fine);
        let errors = short(&errors);
        assert!(
            errors[0].starts_with("error: can't write this: "),
            "{errors:?}"
        );
        assert_eq!(errors[1..], ["--> MoveThing.sky"]);
        assert_eq!(folder.read("MoveThing.sky"), old);
        assert_eq!(names(&folder), ["MoveThing.sky", "syntax.sky"]);
    }

    #[test]
    fn a_link_stays_a_link_and_the_permissions_stay() {
        let folder = Folder::new(
            "link",
            &[
                ("syntax.sky", "syntax 2;\n"),
                ("a/MoveThing.sky", &messy("MoveThing")),
                ("b/notes.txt", ""),
            ],
        );
        let (file, link) = (
            folder.0.join("a/MoveThing.sky"),
            folder.0.join("b/MoveThing.sky"),
        );
        symlink("../a/MoveThing.sky", &link).expect("a link");
        fs::set_permissions(&file, Permissions::from_mode(0o751)).expect("new permissions");
        assert_eq!(folder.run(&["fmt", "b"], ""), done(""));
        assert_eq!(folder.read("a/MoveThing.sky"), GOOD);
        assert_eq!(
            fs::read_link(&link).expect("still a link").to_str(),
            Some("../a/MoveThing.sky")
        );
        let mode = file.metadata().expect("a file").permissions().mode();
        assert_eq!(mode & 0o777, 0o751);
    }
}

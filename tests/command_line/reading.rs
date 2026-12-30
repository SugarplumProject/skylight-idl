//! Which files and folders the program reads, and what it says about those that it can't read.

use std::fs;

use crate::folder::{ALONE, BAD, Folder, GOOD, done, short};

#[test]
fn check_reads_folders_and_files() {
    let folder = Folder::new(
        "check",
        &[
            ("definitions/syntax.sky", "syntax 2;\n"),
            ("definitions/routines/b/MoveThing.sky", GOOD),
            ("definitions/routines/a/MoveOther.sky", BAD),
            ("definitions/routines/a/Wrong.sky", GOOD),
            ("definitions/routines/a/notes.txt", "Not one of them."),
            ("definitions/.hidden/Bad.sky", BAD),
        ],
    );
    let good = "definitions/routines/b";
    assert_eq!(
        folder.run(&["check", good, &format!("{good}/MoveThing.sky")], ""),
        done(ALONE)
    );
    // After an error it goes on with the next file (E4).
    let (is_fine, output, errors) = folder.run(&["check", "definitions"], "");
    assert!(!is_fine && output.is_empty());
    assert_eq!(
        short(&errors),
        [
            "error: no `recordings.toml` in this folder, so it has not all definitions",
            "--> definitions",
            "error: expected `{` or `;`, found the end of the file",
            "--> definitions/routines/a/MoveOther.sky:2:33",
            "error: the file is named `Wrong.sky`, and its item `MoveThing`",
            "--> definitions/routines/a/Wrong.sky:2:9",
        ]
    );
    // No colors, as this is no terminal.
    assert!(!errors.contains('\u{1b}'));
}

#[test]
fn what_can_not_be_read() {
    let folder = Folder::new(
        "unreadable",
        &[("syntax.sky", "syntax 2;"), ("empty/notes.txt", "")],
    );
    fs::write(folder.0.join("Thing.sky"), b"/// \xc3\xa9 \xff.\n").expect("a new file");
    let (is_fine, _, errors) = folder.run(&["check", "gone", "empty", "Thing.sky"], "");
    assert!(!is_fine);
    let errors = short(&errors);
    assert!(
        errors[0].starts_with("error: can't read this: "),
        "{errors:?}"
    );
    assert_eq!(
        errors[1..],
        [
            "--> gone",
            "error: no `.sky` file is in this folder",
            "--> empty",
            "error: this is not UTF-8",
            "--> Thing.sky:1:7",
        ]
    );
}

#[test]
fn v2_the_nearest_version_counts() {
    let folder = Folder::new(
        "version",
        &[
            ("syntax.sky", "syntax 2;\n"),
            ("one/MoveThing.sky", GOOD),
            ("two/syntax.sky", "syntax 3;\n"),
            ("two/routines/MoveThing.sky", GOOD),
            ("two/routines/MoveOther.sky", BAD),
        ],
    );
    assert_eq!(folder.run(&["check", "one"], ""), done(ALONE));
    // With a version that it does not know, it reads nothing else (V4).
    for arguments in [["check", "two/routines"], ["fmt", "."]] {
        let (is_fine, _, errors) = folder.run(&arguments, "");
        assert!(!is_fine);
        let errors = short(&errors);
        assert_eq!(errors.len(), 2, "{errors:?}");
        assert!(
            errors[0].starts_with("error: these definitions use version 3"),
            "{errors:?}"
        );
        assert!(errors[1].ends_with("two/syntax.sky:1:8"), "{errors:?}");
    }
}

#[test]
fn v2_a_folder_without_a_version() {
    // A folder of the system, because all folders of the repository could be below a version.
    let folder = std::env::temp_dir().join(format!("skylight-idl-{}", std::process::id()));
    fs::create_dir_all(&folder).expect("a new folder");
    let folder = Folder(folder);
    fs::write(folder.0.join("MoveThing.sky"), GOOD).expect("a new file");
    let (is_fine, _, errors) = folder.run(&["check", "MoveThing.sky"], "");
    assert!(!is_fine);
    assert_eq!(
        errors.trim_end(),
        "error: no `syntax.sky` in this folder or above it\n--> .\n |\nhelp: the top folder of the definitions has this \
         file, with `syntax 2;` in it"
    );
}

/// A folder gives its files in any order, so the program sorts them.
#[test]
fn the_files_of_a_folder_are_read_in_the_order_of_their_names() {
    let mut paths: Vec<_> = (0..24)
        .map(|index| {
            format!(
                "{}/File{:02}.sky",
                ["b", "a", "a/c"][index % 3],
                index * 7 % 24
            )
        })
        .collect();
    let files: Vec<_> = paths.iter().map(|path| (path.as_str(), BAD)).collect();
    let folder = Folder::new(
        "order",
        &[&files[..], &[("syntax.sky", "syntax 2;")]].concat(),
    );
    let (_, _, errors) = folder.run(&["check", "a", "b"], "");
    let found: Vec<_> = short(&errors)
        .into_iter()
        .filter_map(|line| line.strip_prefix("--> ")?.strip_suffix(":2:33"))
        .collect();
    paths.sort();
    assert_eq!(found, paths);
}

#[cfg(unix)]
mod on_unix {
    use std::fs::Permissions;
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::process::Command;

    use super::*;

    #[test]
    fn a_link_has_the_right_name_too() {
        let folder = Folder::new(
            "links",
            &[
                ("syntax.sky", "syntax 2;"),
                ("a/MoveThing.sky", GOOD),
                ("b/notes.txt", ""),
            ],
        );
        // The same file under the same name is read once.
        symlink("../a/MoveThing.sky", folder.0.join("b/MoveThing.sky")).expect("a link");
        assert_eq!(folder.run(&["check", "a", "b"], ""), done(ALONE));
        fs::write(folder.0.join("a/MoveThing.sky"), BAD).expect("the file");
        let (_, _, errors) = folder.run(&["check", "a", "b"], "");
        assert_eq!(errors.matches("--> ").count(), 1, "{errors}");
        fs::write(folder.0.join("a/MoveThing.sky"), GOOD).expect("the file");

        symlink("MoveThing.sky", folder.0.join("a/Other.sky")).expect("a link");
        symlink("gone.sky", folder.0.join("b/Gone.sky")).expect("a link");
        let (is_fine, _, errors) = folder.run(&["check", "a", "b"], "");
        assert!(!is_fine);
        let errors = short(&errors);
        assert!(
            errors[0].starts_with("error: can't read this: "),
            "{errors:?}"
        );
        assert_eq!(
            errors[1..],
            [
                "--> b/Gone.sky",
                "error: the file is named `Other.sky`, and its item `MoveThing`",
                "--> a/Other.sky:2:9",
            ]
        );
    }

    #[test]
    fn a_pipe_in_a_folder_is_left_out() {
        let folder = Folder::new(
            "pipe",
            &[("syntax.sky", "syntax 2;"), ("a/MoveThing.sky", GOOD)],
        );
        let pipe = folder.0.join("a/P.sky");
        let made = Command::new("mkfifo").arg(&pipe).status();
        assert!(made.expect("mkfifo").success());
        // If the program does read it, this ends the wait. Else it waits until the tests are over.
        std::thread::spawn(|| fs::write(pipe, ""));
        assert_eq!(folder.run(&["check", "a"], ""), done(ALONE));
    }

    /// Not tested for root, who can read all folders.
    #[test]
    fn a_folder_that_can_not_be_read_is_named() {
        let folder = Folder::new(
            "closed",
            &[
                ("syntax.sky", "syntax 2;"),
                ("a/closed/MoveThing.sky", GOOD),
                ("a/open/MoveOther.sky", BAD),
            ],
        );
        let closed = folder.0.join("a/closed");
        let set = |mode| fs::set_permissions(&closed, Permissions::from_mode(mode));
        set(0o000).expect("new permissions");
        let is_root = closed.read_dir().is_ok();
        let (is_fine, _, errors) = folder.run(&["check", "a"], "");
        set(0o755).expect("new permissions");
        if is_root {
            return;
        }
        assert!(!is_fine);
        let errors = short(&errors);
        assert!(
            errors[0].starts_with("error: can't read this: "),
            "{errors:?}"
        );
        // The files next to it are still read.
        assert_eq!(errors[1], "--> a/closed");
        assert_eq!(errors[3], "--> a/open/MoveOther.sky:2:33");
    }

    /// Only on Linux, because the file system of macOS has no such names.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_name_of_a_file_is_utf_8() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        let files = [("syntax.sky", "syntax 2;"), ("a/notes.txt", "")];
        let folder = Folder::new("name", &files);
        let path = folder.0.join("a").join(OsStr::from_bytes(b"Move\xff.sky"));
        fs::write(path, GOOD).expect("a new file");
        let (is_fine, _, errors) = folder.run(&["check", "a"], "");
        assert!(!is_fine);
        assert_eq!(
            short(&errors),
            [
                "error: the name of this file is not UTF-8",
                "--> a/Move\u{fffd}.sky"
            ]
        );
    }
}

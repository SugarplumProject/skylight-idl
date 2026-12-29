//! How the program shows errors.

use std::process::{Command, Stdio};

use crate::folder::{BAD, Folder, PROGRAM, short};

/// The errors for a request with `count` fields of the same name on one line.
fn errors_of(count: usize) -> String {
    let text = format!(
        "/// Moves.\nroutine MoveThing = 1 on session -> none {{ request {{ {} }} }}\n",
        "#[binary] a: Pid, ".repeat(count)
    );
    let folder = Folder::new(&format!("many_{count}"), &[]);
    let (is_fine, _, errors) = folder.run(&["check", "-"], &text);
    assert!(!is_fine);
    errors
}

/// Each error shows its whole line. So with all of them, a file of 150 KB would give more than one GB.
#[test]
fn e4_only_the_first_20_errors_of_a_file_are_shown() {
    for (count, more) in [
        (21, None),
        (22, Some("error: 1 more error is in this file")),
        (8_000, Some("error: 7979 more errors are in this file")),
    ] {
        let errors = errors_of(count);
        let errors = short(&errors);
        let (shown, rest) = errors.split_at(40);
        for (index, lines) in shown.chunks(2).enumerate() {
            // The first name is at 64, and each field has 18 characters.
            let place = format!("--> <stdin>:2:{}", 64 + (index + 1) * 18);
            assert_eq!(lines, ["error: `a` is there twice", &place]);
        }
        let wanted: Vec<_> = more
            .into_iter()
            .chain(more.map(|_| "--> <stdin>"))
            .collect();
        assert_eq!(rest, wanted);
    }
}

/// As in `skylight-idl check . 2>&1 | head -1`.
#[test]
fn nobody_reads_the_errors() {
    let folder = Folder::new("nobody", &[("syntax.sky", "syntax 2;\n"), ("Bad.sky", BAD)]);
    for path in ["Bad.sky", "gone.sky"] {
        let (reader, writer) = std::io::pipe().expect("a pipe");
        drop(reader);
        let status = Command::new(PROGRAM)
            .args(["check", path])
            .current_dir(&folder.0)
            .stdin(Stdio::null())
            .stderr(writer)
            .status()
            .expect("the program");
        // A panic gives 101.
        assert_eq!(status.code(), Some(1), "{path}");
    }
}

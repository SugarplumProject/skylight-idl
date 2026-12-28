//! What the tests share.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The path of the program.
pub(crate) const PROGRAM: &str = env!("CARGO_BIN_EXE_skylight-idl");
pub(crate) const GOOD: &str = "/// Moves.\nroutine MoveThing = 1 on session -> none;\n";
/// What `check` says after it checked files alone.
pub(crate) const ALONE: &str = "note: only each file alone was checked. For the rest, name the folder with `recordings.toml`\n";
pub(crate) const BAD: &str = "/// Moves.\nroutine MoveOther = 1 on session\n";

/// A folder that goes away at the end of the test.
pub(crate) struct Folder(pub(crate) PathBuf);

impl Folder {
    /// A new folder with these files. `name` is that of the test.
    pub(crate) fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        // From a run that was stopped.
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("a new folder");
        for (path, text) in files {
            let path = folder.join(path);
            fs::create_dir_all(path.parent().expect("a folder")).expect("a new folder");
            fs::write(path, text).expect("a new file");
        }
        Self(folder)
    }

    pub(crate) fn read(&self, path: &str) -> String {
        fs::read_to_string(self.0.join(path)).expect("a file")
    }

    /// Runs the program in this folder. Gives whether it was successful, its output and its errors.
    pub(crate) fn run(&self, arguments: &[&str], input: &str) -> (bool, String, String) {
        let mut child = Command::new(PROGRAM)
            .args(arguments)
            .current_dir(&self.0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the program");
        // The program doesn't read this if it is not asked to.
        let _ = child
            .stdin
            .take()
            .expect("its input")
            .write_all(input.as_bytes());
        let output = child.wait_with_output().expect("its output");
        let text = |bytes| String::from_utf8(bytes).expect("text");
        (
            output.status.success(),
            text(output.stdout),
            text(output.stderr),
        )
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(crate) fn done(output: &str) -> (bool, String, String) {
    (true, output.to_owned(), String::new())
}

/// The lines of the errors that say what is wrong and where.
pub(crate) fn short(errors: &str) -> Vec<&str> {
    let is_short = |line: &&str| line.starts_with("error") || line.contains("--> ");
    errors
        .lines()
        .filter(is_short)
        .map(str::trim_start)
        .collect()
}

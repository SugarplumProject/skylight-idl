//! Writes a file so that it never holds only a part of the new text.

use std::fs::{File, OpenOptions};
use std::io::{Error, ErrorKind, Write};
use std::path::{Path, PathBuf};

/// Puts a text in place of what a file holds. If that fails, the file is as it was.
///
/// The text goes into a new file next to the old one, which then takes its name. The new file has the permissions of the old
/// one, but other hard links to the old file keep the old text.
pub(crate) fn replace(path: &Path, text: &str) -> std::io::Result<()> {
    // Of a link, the file that it points at is replaced, so the link stays one.
    let path = path.canonicalize()?;
    if !path.is_file() {
        let message = "it is not an ordinary file";
        return Err(Error::new(ErrorKind::InvalidInput, message));
    }
    // A file can take the name of one that nobody may write to. So this asks first.
    let permissions = OpenOptions::new()
        .write(true)
        .open(&path)?
        .metadata()?
        .permissions();
    let (temporary, mut file) = new_file(path.parent().unwrap_or(&path))?;
    let result = file
        .set_permissions(permissions)
        .and_then(|()| file.write_all(text.as_bytes()))
        // Some disks only say here that they are full.
        .and_then(|()| file.sync_all())
        .and_then(|()| std::fs::rename(&temporary, &path));
    if result.is_err() {
        // The first error is the one to tell.
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

/// A file that was not there before. Its name starts with a point and does not end with `.sky`, so nothing reads it as a
/// definition if it stays because the program was stopped.
fn new_file(folder: &Path) -> std::io::Result<(PathBuf, File)> {
    let mut number = 0_u32;
    loop {
        let name = format!(".skylight-idl-{}-{number}.tmp", std::process::id());
        let path = folder.join(name);
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Err(error) if error.kind() == ErrorKind::AlreadyExists => number += 1,
            result => return result.map(|file| (path, file)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_is_there_is_never_the_new_one() {
        let folder = std::env::temp_dir().join(format!("skylight-idl-new-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (first, mut file) = new_file(&folder).unwrap();
        file.write_all(b"first").unwrap();
        let (second, _) = new_file(&folder).unwrap();
        assert_ne!(first, second);
        assert_eq!(std::fs::read(&first).unwrap(), b"first");
        std::fs::remove_dir_all(&folder).unwrap();
    }
}

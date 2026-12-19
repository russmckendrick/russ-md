//! Writing files safely.

use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

use crate::{Error, Result};

/// Writes `contents` to `path` by writing a temporary file beside it and renaming that
/// over the original, so a crash or a sync client can never see a half-written file.
///
/// The parent folder must already exist.
pub fn write_atomic(path: &Path, contents: &[u8]) -> Result<()> {
    let parent = path.parent().ok_or_else(|| {
        Error::io(
            "find the folder of",
            path,
            std::io::Error::other("the path has no parent folder"),
        )
    })?;
    let name = path.file_name().ok_or_else(|| {
        Error::io(
            "find the name of",
            path,
            std::io::Error::other("the path has no file name"),
        )
    })?;
    let mut temporary_name = std::ffi::OsString::from(".");
    temporary_name.push(name);
    temporary_name.push(format!(".{}.tmp", std::process::id()));
    let temporary = parent.join(temporary_name);

    let written = (|| {
        let mut file = File::create(&temporary)?;
        file.write_all(contents)?;
        file.sync_all()
    })();
    if let Err(source) = written {
        let _ = fs::remove_file(&temporary);
        // The temporary file is our own business: the failure is said of the file that
        // was to be written, which is the one the person asked for.
        return Err(Error::io("write", path, source));
    }
    fs::rename(&temporary, path).map_err(|source| {
        let _ = fs::remove_file(&temporary);
        Error::io("replace", path, source)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_names_the_file_that_was_to_be_written() -> Result<()> {
        let dir = tempfile::tempdir().map_err(|e| Error::io("create", Path::new("tmp"), e))?;
        // The folder is not there, so the temporary file cannot be made.
        let path = dir.path().join("missing").join("note.md");
        match write_atomic(&path, b"text") {
            Err(Error::Io { path: named, .. }) => assert_eq!(named, path),
            other => panic!("expected a failure to write, got {other:?}"),
        }
        Ok(())
    }

    #[test]
    fn replaces_the_file_and_leaves_nothing_behind() -> Result<()> {
        let dir = tempfile::tempdir().map_err(|e| Error::io("create", Path::new("tmp"), e))?;
        let path = dir.path().join("settings.json");
        write_atomic(&path, b"one")?;
        write_atomic(&path, b"two")?;
        assert_eq!(fs::read(&path).ok().as_deref(), Some(&b"two"[..]));
        let names: Vec<_> = fs::read_dir(dir.path())
            .map_err(|e| Error::io("list", dir.path(), e))?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from("settings.json")]);
        Ok(())
    }

    #[test]
    fn says_which_path_failed() {
        let missing = Path::new("/nonexistent-russmd-test/settings.json");
        let error = write_atomic(missing, b"x").err().map(|e| e.to_string());
        assert!(error.is_some_and(|message| message.contains("nonexistent-russmd-test")));
    }
}

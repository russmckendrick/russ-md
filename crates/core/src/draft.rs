//! What was typed into the capture panel and not sent (the plan, section 3.3).
//!
//! Closing the panel keeps the text for next time. It is kept in the app's own folder in
//! Application Support, never in the notes folder, so that it is still there after the app
//! has quit, and nothing of the app's is synced with the notes.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use crate::{Error, Result};

const FILE_NAME: &str = "capture-draft.md";

/// Reads the unsent text from `dir`. No file means there is none.
pub fn load(dir: &Path) -> Result<String> {
    let path = dir.join(FILE_NAME);
    match fs::read_to_string(&path) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(Error::io("read", &path, error)),
    }
}

/// Keeps `text` in `dir` as the unsent text, creating the folder if it is not there.
/// Nothing but white space is nothing to keep: the file is removed.
pub fn save(dir: &Path, text: &str) -> Result<()> {
    let path = dir.join(FILE_NAME);
    if text.trim().is_empty() {
        return match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            Err(error) => Err(Error::io("remove", &path, error)),
        };
    }
    fs::create_dir_all(dir).map_err(|error| Error::io("create", dir, error))?;
    crate::fs::write_atomic(&path, text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary() -> Result<tempfile::TempDir> {
        tempfile::tempdir().map_err(|e| Error::io("create", Path::new("a temporary folder"), e))
    }

    #[test]
    fn with_no_file_there_is_no_draft() -> Result<()> {
        let dir = temporary()?;
        assert_eq!(load(dir.path())?, "");
        assert_eq!(load(&dir.path().join("not made yet"))?, "");
        Ok(())
    }

    #[test]
    fn a_draft_is_kept_as_it_was_typed() -> Result<()> {
        let dir = temporary()?;
        let state = dir.path().join("Russ.MD");
        save(&state, "Half a thought\n\n  with an indent ")?;
        assert_eq!(load(&state)?, "Half a thought\n\n  with an indent ");
        save(&state, "Replaced")?;
        assert_eq!(load(&state)?, "Replaced");
        Ok(())
    }

    #[test]
    fn sending_or_clearing_the_text_removes_the_file() -> Result<()> {
        let dir = temporary()?;
        save(dir.path(), "Something")?;
        save(dir.path(), " \n")?;
        assert_eq!(load(dir.path())?, "");
        assert!(!dir.path().join(FILE_NAME).exists());
        // Clearing what is not there is not an error.
        save(dir.path(), "")?;
        Ok(())
    }
}

//! What was typed into the capture panel and not sent (the plan, section 3.3).
//!
//! Closing the panel keeps the text for next time. It is kept in the app's own folder in
//! Application Support, never in the notes folder, so that it is still there after the app
//! has quit, and nothing of the app's is synced with the notes.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use crate::{Error, Result, lang};

const FILE_NAME: &str = "capture-draft.md";
/// The title typed into the quick entry box and not sent, kept beside the text.
const TITLE_FILE_NAME: &str = "capture-draft-title.txt";

/// Reads the unsent text from `dir`. No file means there is none.
pub fn load(dir: &Path) -> Result<String> {
    read(&dir.join(FILE_NAME))
}

/// Keeps `text` in `dir` as the unsent text, creating the folder if it is not there.
/// Nothing but white space is nothing to keep: the file is removed.
pub fn save(dir: &Path, text: &str) -> Result<()> {
    keep(dir, FILE_NAME, text)
}

/// Reads the unsent title from `dir`. No file means there is none.
pub fn load_title(dir: &Path) -> Result<String> {
    read(&dir.join(TITLE_FILE_NAME))
}

/// Keeps `title` in `dir` as the unsent title, as [`save`] keeps the text.
pub fn save_title(dir: &Path, title: &str) -> Result<()> {
    keep(dir, TITLE_FILE_NAME, title)
}

fn read(path: &Path) -> Result<String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(Error::io(lang::doing::to_read(), path, error)),
    }
}

fn keep(dir: &Path, name: &str, text: &str) -> Result<()> {
    let path = dir.join(name);
    if text.trim().is_empty() {
        return match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            Err(error) => Err(Error::io(lang::doing::to_remove(), &path, error)),
        };
    }
    fs::create_dir_all(dir).map_err(|error| Error::io(lang::doing::to_create(), dir, error))?;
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

    #[test]
    fn the_title_is_kept_apart_from_the_text() -> Result<()> {
        let dir = temporary()?;
        save(dir.path(), "The text")?;
        save_title(dir.path(), "The title")?;
        assert_eq!(load(dir.path())?, "The text");
        assert_eq!(load_title(dir.path())?, "The title");
        // Sending one does not lose the other.
        save_title(dir.path(), "")?;
        assert_eq!(load_title(dir.path())?, "");
        assert!(!dir.path().join(TITLE_FILE_NAME).exists());
        assert_eq!(load(dir.path())?, "The text");
        Ok(())
    }
}

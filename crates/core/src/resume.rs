//! The note that was on the sheet when the app was last used, so that the app can open
//! on it again (the plan, section 3.2: "reopen the last note" in place of today's).
//!
//! It is kept in `last-note.json` in the folder the app keeps its state in, never in the
//! notes folder. It is one note of one notes folder: pointing the app at another folder
//! means there is no last note until one has been opened there.

use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{Error, Result, lang};

const FILE_NAME: &str = "last-note.json";

/// The note last on the sheet, and the notes folder it is in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastNote {
    /// The notes folder.
    pub folder: PathBuf,
    /// The note, as a path inside the notes folder.
    pub note: PathBuf,
}

impl LastNote {
    /// Where the last note is kept, given the folder the app keeps its state in.
    pub fn file(dir: &Path) -> PathBuf {
        dir.join(FILE_NAME)
    }

    /// Reads the last note from `dir`. A missing file gives none and is not an error. A
    /// file that cannot be read or understood is an error, which the caller may report
    /// and then carry on with none.
    pub fn load(dir: &Path) -> Result<Option<LastNote>> {
        let path = LastNote::file(dir);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(Error::io(lang::doing::to_read(), &path, error)),
        };
        serde_json::from_str(&text)
            .map(Some)
            .map_err(|error| Error::Format {
                what: lang::problems::the_last_note_file(),
                path,
                detail: error.to_string(),
            })
    }

    /// Writes the last note into `dir`, creating the folder if it is not there. The write
    /// is atomic, as every write of the app's is.
    pub fn save(&self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir).map_err(|error| Error::io(lang::doing::to_create(), dir, error))?;
        let path = LastNote::file(dir);
        let mut text = serde_json::to_string_pretty(self).map_err(|error| Error::Format {
            what: lang::problems::the_last_note(),
            path: path.clone(),
            detail: error.to_string(),
        })?;
        text.push('\n');
        crate::fs::write_atomic(&path, text.as_bytes())
    }

    /// The note to open again in the notes folder `folder`: the one remembered, if it was
    /// remembered for this folder and is a plain path inside it. Whether a note is still
    /// there is for the caller to find out.
    pub fn in_folder(&self, folder: &Path) -> Option<&Path> {
        let inside = self
            .note
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
        (self.folder == folder && inside && !self.note.as_os_str().is_empty())
            .then_some(self.note.as_path())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary() -> Result<tempfile::TempDir> {
        tempfile::tempdir().map_err(|error| Error::io("create", Path::new("a temp dir"), error))
    }

    #[test]
    fn there_is_no_last_note_until_one_is_saved() -> Result<()> {
        let dir = temporary()?;
        assert_eq!(LastNote::load(dir.path())?, None);
        Ok(())
    }

    #[test]
    fn the_last_note_survives_a_save_and_is_for_its_own_folder() -> Result<()> {
        let dir = temporary()?;
        let state = dir.path().join("state");
        let last = LastNote {
            folder: PathBuf::from("/notes/one"),
            note: PathBuf::from("Work/Project kickoff.md"),
        };
        last.save(&state)?;
        let loaded = LastNote::load(&state)?;
        assert_eq!(loaded.as_ref(), Some(&last));
        assert_eq!(
            last.in_folder(Path::new("/notes/one")),
            Some(Path::new("Work/Project kickoff.md"))
        );
        // Another notes folder has no last note.
        assert_eq!(last.in_folder(Path::new("/notes/two")), None);
        // Only the one file is written, and nothing is left beside it.
        let names: Vec<_> = fs::read_dir(&state)
            .map_err(|error| Error::io("list", &state, error))?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name())
            .collect();
        assert_eq!(names, ["last-note.json"]);
        Ok(())
    }

    #[test]
    fn a_path_that_leaves_the_notes_folder_is_not_opened() {
        for note in ["../outside.md", "/etc/hosts", "Work/../../up.md", ""] {
            let last = LastNote {
                folder: PathBuf::from("/notes"),
                note: PathBuf::from(note),
            };
            assert_eq!(last.in_folder(Path::new("/notes")), None, "{note:?}");
        }
    }

    #[test]
    fn a_damaged_file_is_reported_with_its_path() -> Result<()> {
        let dir = temporary()?;
        let path = LastNote::file(dir.path());
        fs::write(&path, "{ not json").map_err(|error| Error::io("write", &path, error))?;
        let error = LastNote::load(dir.path())
            .err()
            .map(|error| error.to_string());
        assert!(error.is_some_and(|message| message.contains("last-note.json")));
        Ok(())
    }
}

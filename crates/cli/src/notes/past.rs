//! Earlier versions of a note: listing them, comparing one with the note, and putting one
//! back (the plan, section 3.25).

use std::path::{Path, PathBuf};

use russmd_core::history::{self, By};
use russmd_core::past::{self, Against, Shown, Whose};
use russmd_core::timeline::Row;
use russmd_core::vault::{self, Saved};
use russmd_core::{lang, text};

use super::Notes;

/// A version and the one after it, which is `None` when that is the note as it is.
pub type Pair = (String, Option<String>);

/// What is to be saved as a step of its own in a note's history, after what was there before
/// it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Apart {
    pub by: By,
    /// The note as it was then, unsaved typing and all, as the file would have it.
    pub before: String,
}

impl Notes {
    /// What has happened to a note, the latest first, and what of it could not be read.
    pub fn happened(&self, whose: &Whose) -> (Vec<Row>, Option<String>) {
        let (rows, problems) = past::list(&self.history, &self.data_dir, whose);
        (rows, problems.first().map(ToString::to_string))
    }

    /// How many lines some changes added and took away. `now` is the note as it is.
    pub fn count_lines(
        &self,
        note: &Path,
        pairs: Vec<Pair>,
        now: &str,
    ) -> Vec<(Pair, (usize, usize))> {
        pairs
            .into_iter()
            .filter_map(|(id, next)| {
                let counts = past::count(&self.history, note, &id, next.as_deref(), now)?;
                Some(((id, next), counts))
            })
            .collect()
    }

    /// Compares a note with one of its versions or with its conflict copy.
    pub fn compare(
        &self,
        note: &Path,
        against: Against,
        next: Option<&str>,
        now: &str,
    ) -> Result<Shown, String> {
        Shown::read(&self.root, &self.history, note, against, next, now)
            .map_err(|problem| problem.to_string())
    }

    /// Puts the text of a version in a note that holds `expected`, and gives back what the
    /// file has then. The line endings stay as the file has them.
    pub fn put_text(
        &self,
        rel: &Path,
        version: &str,
        expected: &str,
        by: By,
    ) -> Result<String, String> {
        let (_, format) = text::decode(expected);
        let whole = text::encode(&text::decode(version).0, format);
        let path = vault::resolve(&self.root, rel).map_err(|problem| problem.to_string())?;
        let saved = history::writing(&self.history, by, || {
            vault::save_note(&path, &whole, Some(expected))
        });
        match saved.map_err(|problem| problem.to_string())? {
            Saved::Written => Ok(whole),
            Saved::Changed { .. } => {
                Err(lang::terminal::that_note_has_been_changed_since().to_owned())
            }
        }
    }

    #[cfg(test)]
    pub fn history(&self) -> &history::History {
        &self.history
    }

    /// Deletes every version of a note.
    pub fn clear_history(&self, note: &Path) -> Result<(), String> {
        self.history
            .clear_note(note)
            .map_err(|problem| problem.to_string())
    }

    /// Deletes every version of every note.
    pub fn clear_every_history(&self) -> Result<(), String> {
        past::clear_all(&self.history, &self.data_dir, &self.root)
            .map_err(|problem| problem.to_string())
    }

    /// Saves a note as [`Notes::save`] does. What an earlier version was put in place of is
    /// saved first, so that both are in the history.
    pub fn save_apart(
        &self,
        rel: &Path,
        contents: &str,
        expected: &str,
        apart: Option<&Apart>,
    ) -> Result<PathBuf, String> {
        let Some(apart) = apart else {
            return self.save(rel, contents, expected);
        };
        if apart.before != expected {
            let at = self.save(rel, &apart.before, expected)?;
            if at != rel {
                // Something else had changed the note, and this is a copy beside it.
                return self.save(&at, contents, &apart.before);
            }
        }
        self.put_text(rel, contents, &apart.before, apart.by.clone())
            .map(|_| rel.to_path_buf())
    }
}

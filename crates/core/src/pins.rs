//! Which notes are pinned to the top of the note list (the plan, section 3.1).
//!
//! The pins are kept in `pins.json` in the folder the app keeps its state in, never in
//! the notes folder and never in a note's front matter: the notes folder holds only the
//! user's notes, and a note's own text is not ours to mark. So a pin is the app's, on
//! this Mac: another program that reads the notes sees no trace of it, and it does not
//! sync with them.
//!
//! A pin is a note's path inside its notes folder. The file keeps one set for each notes
//! folder, so pointing the app at another folder and back again loses nothing. A move or
//! a rename made in the app carries the pin with it, and a note put in the Trash loses
//! it. One made outside the app cannot be followed: the pin is left behind, shows
//! nothing while no note has that path, and would pin a note later given the same path.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{Error, Result, lang};

const FILE_NAME: &str = "pins.json";

/// The pinned notes of every notes folder the app has been pointed at.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pins {
    /// For each notes folder, the pinned notes as paths inside it.
    folders: BTreeMap<PathBuf, BTreeSet<PathBuf>>,
}

impl Pins {
    /// Where the pins are kept, given the folder the app keeps its state in.
    pub fn file(dir: &Path) -> PathBuf {
        dir.join(FILE_NAME)
    }

    /// Reads the pins from `dir`. A missing file gives none and is not an error. A file
    /// that cannot be read or understood is an error, which the caller may report and
    /// then carry on with none.
    pub fn load(dir: &Path) -> Result<Pins> {
        let path = Pins::file(dir);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Pins::default()),
            Err(error) => return Err(Error::io(lang::doing::to_read(), &path, error)),
        };
        serde_json::from_str(&text).map_err(|error| Error::Format {
            what: lang::problems::the_pinned_notes_file(),
            path,
            detail: error.to_string(),
        })
    }

    /// Writes the pins into `dir`, creating the folder if it is not there. The write is
    /// atomic, as every write of the app's is.
    pub fn save(&self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir).map_err(|error| Error::io(lang::doing::to_create(), dir, error))?;
        let path = Pins::file(dir);
        let mut text = serde_json::to_string_pretty(self).map_err(|error| Error::Format {
            what: lang::problems::the_pinned_notes(),
            path: path.clone(),
            detail: error.to_string(),
        })?;
        text.push('\n');
        crate::fs::write_atomic(&path, text.as_bytes())
    }

    /// Whether the note at `note`, a path inside the notes folder `root`, is pinned.
    pub fn is_pinned(&self, root: &Path, note: &Path) -> bool {
        self.folders
            .get(root)
            .is_some_and(|pins| pins.contains(note))
    }

    /// The pinned notes at `path` in `root`: the note itself, or those inside a folder.
    pub fn at(&self, root: &Path, path: &Path) -> Vec<PathBuf> {
        self.folders
            .get(root)
            .into_iter()
            .flatten()
            .filter(|note| note.starts_with(path))
            .cloned()
            .collect()
    }

    /// Whether any note of `root` is pinned.
    pub fn any(&self, root: &Path) -> bool {
        self.folders.get(root).is_some_and(|pins| !pins.is_empty())
    }

    /// Pins or unpins a note. Returns whether anything changed.
    pub fn set(&mut self, root: &Path, note: &Path, pinned: bool) -> bool {
        let changed = if pinned {
            self.folders
                .entry(root.to_owned())
                .or_default()
                .insert(note.to_owned())
        } else {
            self.folders
                .get_mut(root)
                .is_some_and(|pins| pins.remove(note))
        };
        self.forget_empty(root);
        changed
    }

    /// Carries a pin with a note that was moved or renamed. Returns whether anything
    /// changed, which is whether the note was pinned.
    pub fn note_moved(&mut self, root: &Path, from: &Path, to: &Path) -> bool {
        let Some(pins) = self.folders.get_mut(root) else {
            return false;
        };
        if from == to || !pins.remove(from) {
            return false;
        }
        pins.insert(to.to_owned());
        true
    }

    /// Carries the pins of every note inside a folder that was moved or renamed.
    /// Returns whether anything changed.
    pub fn folder_moved(&mut self, root: &Path, from: &Path, to: &Path) -> bool {
        let Some(pins) = self.folders.get_mut(root) else {
            return false;
        };
        if from == to {
            return false;
        }
        let inside: Vec<PathBuf> = pins
            .iter()
            .filter(|note| note.starts_with(from))
            .cloned()
            .collect();
        for note in &inside {
            pins.remove(note);
            if let Ok(rest) = note.strip_prefix(from) {
                pins.insert(to.join(rest));
            }
        }
        !inside.is_empty()
    }

    /// Drops the pin of a note that has gone to the Trash. Returns whether it had one.
    pub fn note_removed(&mut self, root: &Path, note: &Path) -> bool {
        self.set(root, note, false)
    }

    /// Drops the pins of every note inside a folder that has gone to the Trash. Returns
    /// whether there were any.
    pub fn folder_removed(&mut self, root: &Path, folder: &Path) -> bool {
        let Some(pins) = self.folders.get_mut(root) else {
            return false;
        };
        let before = pins.len();
        pins.retain(|note| !note.starts_with(folder));
        let changed = pins.len() != before;
        self.forget_empty(root);
        changed
    }

    /// Puts the pinned ones of `notes` first. The order within each group is the order
    /// they came in. Returns the notes and how many of them, at the front, are pinned.
    pub fn pinned_first<T>(
        &self,
        root: &Path,
        notes: impl IntoIterator<Item = T>,
        path: impl Fn(&T) -> &Path,
    ) -> (Vec<T>, usize) {
        let pins = self.folders.get(root);
        let (mut pinned, rest): (Vec<T>, Vec<T>) = notes
            .into_iter()
            .partition(|note| pins.is_some_and(|pins| pins.contains(path(note))));
        let count = pinned.len();
        pinned.extend(rest);
        (pinned, count)
    }

    /// A notes folder with nothing pinned has no entry in the file.
    fn forget_empty(&mut self, root: &Path) {
        if self.folders.get(root).is_some_and(BTreeSet::is_empty) {
            self.folders.remove(root);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp() -> tempfile::TempDir {
        tempfile::tempdir().unwrap_or_else(|error| panic!("no temporary folder: {error}"))
    }

    fn pinned(pins: &Pins, root: &Path, notes: &[&str]) -> Vec<bool> {
        notes
            .iter()
            .map(|note| pins.is_pinned(root, Path::new(note)))
            .collect()
    }

    #[test]
    fn a_missing_file_is_no_pins_and_a_saved_one_reads_back() {
        let dir = temp();
        let data = dir.path().join("state");
        assert_eq!(Pins::load(&data).ok(), Some(Pins::default()));

        let root = Path::new("/notes");
        let mut pins = Pins::default();
        assert!(pins.set(root, Path::new("Reading list.md"), true));
        assert!(pins.set(root, Path::new("Work/Projects/Kickoff.md"), true));
        assert!(pins.set(Path::new("/other"), Path::new("A.md"), true));
        // Pinning twice changes nothing.
        assert!(!pins.set(root, Path::new("Reading list.md"), true));
        assert!(pins.save(&data).is_ok());

        assert_eq!(Pins::load(&data).ok(), Some(pins.clone()));
        // The file is the app's, and nothing else is written beside it.
        let names: Vec<_> = fs::read_dir(&data)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.file_name())
            .collect();
        assert_eq!(names, ["pins.json"]);
        // Each notes folder has its own pins.
        assert!(pins.is_pinned(root, Path::new("Reading list.md")));
        assert!(!pins.is_pinned(Path::new("/other"), Path::new("Reading list.md")));
        assert!(!pins.is_pinned(Path::new("/third"), Path::new("A.md")));
    }

    #[test]
    fn a_file_that_is_not_pins_is_an_error_that_names_it() {
        let dir = temp();
        assert!(fs::write(Pins::file(dir.path()), "[1, 2").is_ok());
        let error = Pins::load(dir.path()).err().map(|error| error.to_string());
        assert!(
            error
                .as_deref()
                .is_some_and(|error| error.contains("pins.json")),
            "{error:?}"
        );
        // A file from a version that kept something else is read for what it has.
        assert!(fs::write(Pins::file(dir.path()), "{\"later\": 1}").is_ok());
        assert_eq!(Pins::load(dir.path()).ok(), Some(Pins::default()));
    }

    #[test]
    fn unpinning_the_last_note_leaves_nothing_behind() {
        let root = Path::new("/notes");
        let mut pins = Pins::default();
        assert!(!pins.any(root));
        assert!(pins.set(root, Path::new("A.md"), true));
        assert!(pins.any(root));
        assert!(pins.set(root, Path::new("A.md"), false));
        assert!(!pins.set(root, Path::new("A.md"), false));
        assert!(!pins.any(root));
        assert_eq!(pins, Pins::default());
    }

    #[test]
    fn a_pin_follows_its_note_and_its_folder() {
        let root = Path::new("/notes");
        let mut pins = Pins::default();
        pins.set(root, Path::new("Inbox/Idea.md"), true);
        pins.set(root, Path::new("Work/Plan.md"), true);
        pins.set(root, Path::new("Work/Projects/Kickoff.md"), true);
        pins.set(root, Path::new("Workshop.md"), true);

        // A note moved or renamed.
        assert!(pins.note_moved(
            root,
            Path::new("Inbox/Idea.md"),
            Path::new("Work/Better idea.md")
        ));
        assert!(!pins.note_moved(root, Path::new("Not pinned.md"), Path::new("X.md")));
        assert_eq!(
            pinned(&pins, root, &["Inbox/Idea.md", "Work/Better idea.md"]),
            [false, true]
        );

        // A folder moved or renamed takes every note inside it, at any depth, and
        // leaves alone a note whose name only starts the same way.
        assert!(pins.folder_moved(root, Path::new("Work"), Path::new("Archive/Work")));
        assert_eq!(
            pinned(
                &pins,
                root,
                &[
                    "Archive/Work/Plan.md",
                    "Archive/Work/Projects/Kickoff.md",
                    "Archive/Work/Better idea.md",
                    "Workshop.md",
                    "Work/Plan.md",
                ]
            ),
            [true, true, true, true, false]
        );
        assert!(!pins.folder_moved(root, Path::new("Empty"), Path::new("Other")));

        // The Trash takes the pin.
        assert!(pins.note_removed(root, Path::new("Workshop.md")));
        assert!(!pins.note_removed(root, Path::new("Workshop.md")));
        assert!(pins.folder_removed(root, Path::new("Archive")));
        assert!(!pins.folder_removed(root, Path::new("Archive")));
        assert_eq!(pins, Pins::default());
    }

    #[test]
    fn pinned_notes_come_first_in_the_order_they_had() {
        let root = Path::new("/notes");
        let mut pins = Pins::default();
        pins.set(root, Path::new("c.md"), true);
        pins.set(root, Path::new("e.md"), true);
        pins.set(root, Path::new("gone.md"), true);
        let notes = ["a.md", "b.md", "c.md", "d.md", "e.md"].map(PathBuf::from);

        let (order, count) = pins.pinned_first(root, notes.iter(), |note| note.as_path());
        let order: Vec<_> = order.iter().map(|note| note.to_string_lossy()).collect();
        assert_eq!(order, ["c.md", "e.md", "a.md", "b.md", "d.md"]);
        assert_eq!(count, 2);

        // Another notes folder has no pins of its own.
        let (order, count) =
            pins.pinned_first(Path::new("/other"), notes.iter(), |note| note.as_path());
        assert_eq!(order.len(), 5);
        assert_eq!(count, 0);
    }
}

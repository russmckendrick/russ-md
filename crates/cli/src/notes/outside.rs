//! A markdown file from outside the notes folder (the plan, section 3.35).
//!
//! It is read and written by a [`Notes`] of its own, whose folder is the one that the file's
//! images and links are looked for in, and which knows of that file and nothing else there.
//! It keeps no earlier versions and makes nothing. The file is saved with `core::outside`,
//! which leaves one that something else has changed as it is.

use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use russmd_core::history::History;
use russmd_core::outside::{self, Found, Opened, Saved};
use russmd_core::recent::Recent;
use russmd_core::vault::{self, Brought};
use russmd_core::{lang, library, shared};

use super::Notes;

/// The one file that a [`Notes`] is of.
pub(super) struct OneFile {
    /// Its path in the folder that its links are looked for in.
    pub rel: PathBuf,
    /// The notes folder. What is in it is a note, wherever it is opened from.
    notes: PathBuf,
}

/// What a path leads to that is to be opened.
pub enum Led {
    /// A note, by its path in the notes folder.
    Note(PathBuf),
    /// A file from elsewhere, with what it held and the files that have been opened now.
    File {
        file: Arc<Notes>,
        opened: Opened,
        recent: Option<Vec<PathBuf>>,
    },
    Nowhere {
        problem: String,
        recent: Option<Vec<PathBuf>>,
    },
}

impl Notes {
    /// The notes folder, which `root` is unless this is of a file.
    pub fn notes_folder(&self) -> &Path {
        self.file.as_ref().map_or(&self.root, |file| &file.notes)
    }

    /// What the path leads to. A file is read, and is the first that is offered again.
    pub fn look_for(&self, path: &Path) -> Led {
        let found = outside::find(self.notes_folder(), path);
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if let Some((title, why)) = found.problem(&name) {
            // A file on a drive that is not there is offered still.
            let recent = (found == Found::Missing { away: false })
                .then(|| self.change_recent(|recent| recent.forget(path)).ok())
                .flatten();
            return Led::Nowhere {
                problem: format!("{title}. {why}"),
                recent,
            };
        }
        match found {
            Found::Note(rel) => Led::Note(rel),
            Found::File(path) => {
                let file = self.of_file(&path);
                match file.open_file() {
                    Ok(opened) => Led::File {
                        // The file is open whether it is remembered or not.
                        recent: self.change_recent(|recent| recent.opened(&path)).ok(),
                        file: Arc::new(file),
                        opened,
                    },
                    Err(problem) => Led::Nowhere {
                        problem,
                        recent: None,
                    },
                }
            }
            // Said above.
            Found::NotANote | Found::Missing { .. } => Led::Nowhere {
                problem: String::new(),
                recent: None,
            },
        }
    }

    /// The file at `path`, whose links have been followed, in place of the notes.
    fn of_file(&self, path: &Path) -> Notes {
        let root = outside::base(path);
        let rel = path.strip_prefix(&root).unwrap_or(path).to_path_buf();
        Notes {
            history: History::new(&self.data_dir, &root).with_clock(self.clock),
            settings: RwLock::new(self.settings()),
            data_dir: self.data_dir.clone(),
            caches: self.caches.clone(),
            clock: self.clock,
            clients: self.clients.clone(),
            given: self.given.clone(),
            app: self.app.clone(),
            file: Some(OneFile {
                rel,
                notes: self.notes_folder().to_path_buf(),
            }),
            root,
        }
    }

    /// The path of the file that this is of in the folder, if it is of one.
    pub fn one_file(&self) -> Option<&Path> {
        self.file.as_ref().map(|file| file.rel.as_path())
    }

    fn the_file(&self) -> Result<PathBuf, String> {
        let path = self.one_file().map(|rel| self.root.join(rel));
        path.ok_or_else(|| lang::opening::there_is_no_file_there().to_owned())
    }

    fn open_file(&self) -> Result<Opened, String> {
        let path = self.the_file()?;
        outside::open(&self.data_dir, &path).map_err(|problem| problem.to_string())
    }

    /// Writes the file. `expected` is what it held when it was last read or written, and with
    /// `None` it is made again.
    pub fn save_file(&self, contents: &str, expected: Option<&str>) -> Result<Saved, String> {
        let path = self.the_file()?;
        let saved = outside::save(&path, contents, expected);
        let saved = saved.map_err(|problem| problem.to_string())?;
        if saved == Saved::Written {
            // Nothing is lost if it stays: it is what the file holds.
            let _ = outside::forget_unsaved(&self.data_dir, &path);
        }
        Ok(saved)
    }

    /// Lets go of what was kept because it could not be saved.
    pub fn forget_unsaved(&self) -> Result<(), String> {
        let path = self.the_file()?;
        outside::forget_unsaved(&self.data_dir, &path).map_err(|problem| problem.to_string())
    }

    /// Saves the file as its page is left. If it cannot be, or `asked` says that the user has
    /// not chosen what to keep, the text is kept in the app's own folder. Says whether it was.
    pub fn put_away_file(
        &self,
        contents: &str,
        expected: &str,
        asked: bool,
    ) -> Result<bool, String> {
        if !asked && self.save_file(contents, Some(expected)) == Ok(Saved::Written) {
            return Ok(false);
        }
        let path = self.the_file()?;
        outside::keep_unsaved(&self.data_dir, &path, contents)
            .map(|_| true)
            .map_err(|problem| problem.to_string())
    }

    /// Copies a file into a folder of the notes, with the pictures and documents it names.
    pub fn bring_in(&self, path: &Path) -> Result<Brought, String> {
        let inbox = Path::new(library::INBOX_FOLDER);
        self.as_the_user(|| vault::bring_in(&self.root, path, inbox, self.clock.today()))
    }

    /// The files that have been opened, here and in the app, the latest first.
    pub fn recent_files(&self) -> Vec<PathBuf> {
        let recent = Recent::load(&self.data_dir).unwrap_or_default();
        recent.files().to_vec()
    }

    /// Changes which those are, and gives back what they are then.
    pub fn change_recent(
        &self,
        change: impl FnOnce(&mut Recent) -> bool,
    ) -> Result<Vec<PathBuf>, String> {
        shared::change::<Recent>(&self.data_dir, change)
            .map(|recent| recent.files().to_vec())
            .map_err(|problem| problem.to_string())
    }
}

/// What a page is of, for the notes that [`Notes::scan`] reads.
pub(super) fn scan(notes: &Notes, rel: &Path) -> Result<library::Library, String> {
    let read = library::of_file(&notes.root, rel);
    read.or_else(|problem| match &problem {
        // It is said to have gone by there being nothing.
        russmd_core::Error::Io { source, .. } if source.kind() == std::io::ErrorKind::NotFound => {
            Ok(library::Library {
                root: notes.root.clone(),
                ..library::Library::default()
            })
        }
        _ => Err(problem.to_string()),
    })
}

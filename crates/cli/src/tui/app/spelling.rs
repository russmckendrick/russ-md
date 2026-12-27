//! Spelling in the note that is written in (the plan, section 3.11). The checker is macOS's,
//! as in the app, and is asked in the background about the lines that it has not been asked
//! about. What it said is kept in `core`'s cache.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};

use russmd_core::spelling::{self, Cache, Checked};

use super::{App, Ask};

#[derive(Default)]
pub struct Spelling {
    cache: Cache,
    /// Words that are left alone in a note, until the program ends.
    ignored: HashMap<PathBuf, HashSet<String>>,
    /// Lines that the checker has been asked about and has not answered yet.
    asked: HashSet<String>,
    /// The note that was last looked at, and how often it had been changed. None if it is to
    /// be looked at again, because more is known.
    looked: Option<(PathBuf, u64)>,
}

/// What is asked for a word that is misspelt: what it may have been meant to be.
pub type Guesses = fn(&str) -> Vec<String>;

impl Spelling {
    pub(super) fn follow(&mut self, from: &Path, to: &Path) {
        if let Some(words) = self.ignored.remove(from) {
            self.ignored.insert(to.to_path_buf(), words);
        }
    }

    /// Has a word be left alone in a note from now on.
    fn ignore(&mut self, note: &Path, word: String) {
        let words = self.ignored.entry(note.to_path_buf()).or_default();
        words.insert(word);
        self.looked = None;
    }
}

impl App {
    /// Looks up the words of the note that is written in, once it has changed. What is not
    /// known is asked about.
    pub(super) fn check_spelling(&mut self) -> Option<Ask> {
        let editor = self.editor.as_mut()?;
        let known = &mut self.spelling;
        if !self.settings.spell_check {
            editor.misspelt.clear();
            known.looked = None;
            return None;
        }
        let now = (editor.rel.clone(), editor.changes);
        if known.looked.as_ref() == Some(&now) {
            return None;
        }
        let none = HashSet::new();
        let ignored = known.ignored.get(&editor.rel).unwrap_or(&none);
        let (text, scan) = editor.read();
        let found = known.cache.lookup(text, scan, ignored);
        editor.misspelt = found.misspelt;
        known.looked = Some(now);
        let mut lines = found.unchecked;
        lines.retain(|line| known.asked.insert(line.clone()));
        (!lines.is_empty()).then_some(Ask::Spell(lines))
    }

    /// The checker has answered.
    pub(super) fn spelt(&mut self, checked: Checked) {
        for (line, found) in checked {
            self.spelling.asked.remove(&line);
            self.spelling.cache.store(line, found);
        }
        self.spelling.looked = None;
    }

    /// The checker has learned a word, so every line that held it is to be looked at again.
    pub(super) fn learned(&mut self) {
        self.spelling.cache.clear();
        self.spelling.asked.clear();
        self.spelling.looked = None;
    }

    /// Leaves a word alone in the note that is written in.
    pub(super) fn ignore_word(&mut self, word: String) {
        if let Some(editor) = &self.editor {
            self.spelling.ignore(&editor.rel.clone(), word);
        }
    }

    /// The misspelt word that the caret is in, and where it is.
    pub(super) fn misspelt_here(&mut self) -> Option<(Range<usize>, String)> {
        let editor = self.editor.as_mut()?;
        let caret = editor.selection().end;
        let word = spelling::word_at(&editor.misspelt, caret)?;
        let written = editor.text().get(word.clone())?.to_owned();
        Some((word, written))
    }
}

//! The text replacements set in macOS, as a note is written (the plan, section 3.41), as the
//! app makes them. Undo goes back over one by itself, to what was typed.

use std::time::Instant;

use ratatui::crossterm::event::KeyCode;
use russmd_core::replacement::{Found, Word};

use super::Editor;

/// Asks what the user has set for the words of a piece of text.
pub type Replacements = fn(&str) -> Found;

/// Whether a key may finish the word before it, so that the text as it was is worth keeping.
pub(super) fn may_finish(key: KeyCode) -> bool {
    match key {
        KeyCode::Enter => true,
        KeyCode::Char(character) => !character.is_alphanumeric(),
        _ => false,
    }
}

impl Editor {
    /// The text was `was` before a key was pressed. If that finished a word that has a
    /// replacement, it is put in its place.
    pub(super) fn replace_finished(&mut self, was: &str, now: Instant) {
        let caret = self.caret_at();
        let word = Word::finished(was, self.text(), caret);
        self.replace_word(word, now);
    }

    /// `tab` or `↩` goes on from the word before the caret, in a table.
    pub(super) fn replace_before_caret(&mut self, now: Instant) {
        let caret = self.caret_at();
        let word = Word::before(self.text(), caret);
        self.replace_word(word, now);
    }

    fn replace_word(&mut self, word: Option<Word>, now: Instant) {
        let (Some(ask), Some(word)) = (self.replaces, word) else {
            return;
        };
        let (text, scan) = self.read();
        if let Some(change) = word.replaced(text, scan, ask) {
            self.make(&change, now);
        }
    }
}

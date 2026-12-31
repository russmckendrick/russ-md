//! The text replacements set in macOS, as a note is written (the plan, section 3.41). When a
//! word has been finished, and what may be replaced, is `russmd_core::replacement`'s; here it
//! is put into the editor, as a step of its own for undo, so that `⌘Z` gives back what was
//! typed.

use gpui_kit::{Context, SharedString, Window};
use russmd_core::replacement::{self, Word};

use super::Workspace;
use crate::session::Session;
use crate::spelling;

/// What the last change to the note was, for the word it may have finished.
#[derive(Default)]
pub(super) struct Typing {
    /// The revision that Redo was pressed at. What it puts back is not typed.
    redone: Option<u64>,
    /// The revision that typing made, and where it left the caret.
    typed: Option<(u64, usize)>,
}

impl Workspace {
    fn revision(&self) -> Option<u64> {
        self.doc.as_ref().map(|doc| doc.revision)
    }

    /// Redo is about to put something back.
    pub(super) fn redoes(&mut self) {
        self.typing.redone = self.revision();
    }

    /// The note has changed from `was`. If that finished a word that has a replacement, it is
    /// put in its place.
    pub(super) fn replace_finished(
        &mut self,
        was: &SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.typing.typed = None;
        let Some(revision) = self.revision() else {
            return;
        };
        let redone = self.typing.redone.take();
        if redone.is_some_and(|at| at + 1 == revision) {
            return;
        }
        let editor = self.editor.read(cx);
        let selection = editor.selected_range();
        if !selection.is_empty() || editor.is_composing() {
            return;
        }
        let caret = selection.end;
        if replacement::typed(was, &self.text, caret).is_some() {
            self.typing.typed = Some((revision, caret));
        }
        if let Some(word) = Word::finished(was, &self.text, caret) {
            self.replace_word(&word, window, cx);
        }
    }

    /// A key that types nothing goes on from the word before the caret, such as `⇥` in a
    /// table. Only a word that has just been typed is replaced.
    pub(super) fn replace_before_caret(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let editor = self.editor.read(cx);
        let selection = editor.selected_range();
        let typed = self.revision().map(|revision| (revision, selection.end));
        if !selection.is_empty() || editor.is_composing() || self.typing.typed != typed {
            return;
        }
        if let Some(word) = Word::before(&self.text, selection.end) {
            self.replace_word(&word, window, cx);
        }
    }

    fn replace_word(&mut self, word: &Word, window: &mut Window, cx: &mut Context<Self>) {
        if !Session::global(cx).settings.text_replacements {
            return;
        }
        let Some(change) = word.replaced(&self.text, &self.scan, spelling::replacements) else {
            return;
        };
        let caret = change.select.end;
        self.change_apart(change.range, &change.with, |_| caret, window, cx);
    }
}

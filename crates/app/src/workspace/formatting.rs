//! The editor's formatting: `⌘L` for a task, `⌘B` for bold and `⌘I` for italic (the
//! plan, sections 3.7 and 3.9), and strikethrough, code and a link, which are in the
//! Format menu and the inline style's bar. What each does to the source is worked out in
//! `russmd_core::formatting`; here it is put into the editor as one step for undo.

use std::ops::Range;

use gpui_kit::{Context, Focusable, Window};
use russmd_core::formatting::{self, Change, Emphasis};

use super::{Mode, SheetState, Workspace};
use crate::actions::{
    MakeLink, ToggleBold, ToggleCode, ToggleItalic, ToggleStrikethrough, ToggleTaskAtCaret,
};

impl Workspace {
    pub(super) fn toggle_task_at_caret(
        &mut self,
        _: &ToggleTaskAtCaret,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.format(window, cx, formatting::toggle_task);
    }

    pub(super) fn toggle_bold(
        &mut self,
        _: &ToggleBold,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.format(window, cx, |text, selection, literal| {
            formatting::toggle_emphasis(text, selection, Emphasis::Bold, literal)
        });
    }

    pub(super) fn toggle_italic(
        &mut self,
        _: &ToggleItalic,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.format(window, cx, |text, selection, literal| {
            formatting::toggle_emphasis(text, selection, Emphasis::Italic, literal)
        });
    }

    pub(super) fn toggle_strikethrough(
        &mut self,
        _: &ToggleStrikethrough,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.format(window, cx, |text, selection, literal| {
            formatting::toggle_emphasis(text, selection, Emphasis::Strike, literal)
        });
    }

    pub(super) fn toggle_code(
        &mut self,
        _: &ToggleCode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.format(window, cx, |text, selection, literal| {
            formatting::toggle_emphasis(text, selection, Emphasis::Code, literal)
        });
    }

    pub(super) fn make_link(&mut self, _: &MakeLink, window: &mut Window, cx: &mut Context<Self>) {
        self.format(window, cx, formatting::link);
    }

    /// Makes one formatting change where the caret or the selection is. Nothing happens
    /// unless the note's source has the keyboard: not in the read view, and not while a
    /// search field or a folder's name is being typed in.
    fn format(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&str, Range<usize>, &[Range<usize>]) -> Option<Change>,
    ) {
        if self.mode != Mode::Edit || !matches!(self.sheet, SheetState::Note) {
            return;
        }
        let editor = self.editor.read(cx);
        if !editor.focus_handle(cx).is_focused(window) {
            return;
        }
        let text = editor.value();
        let selection = editor.selected_range();
        // The scan kept with the workspace is of the text as of the last edit, which is
        // this text; it is scanned again all the same, so that a line is never taken for
        // code, or for prose, on the word of a scan that is a keystroke behind.
        let literal = russmd_core::markdown::scan(&text).literal_lines();
        let Some(change) = change(&text, selection, &literal) else {
            return;
        };
        let edits = !change.range.is_empty() || !change.with.is_empty();
        self.editor.update(cx, |editor, cx| {
            if edits {
                editor.set_selected_range(change.range.clone(), cx);
                // One replacement, so one step for undo.
                editor.replace(change.with, window, cx);
            }
            editor.set_selected_range(change.select, cx);
        });
        if edits {
            self.text_changed(window, cx);
        }
    }
}

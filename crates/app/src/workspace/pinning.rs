//! The pinned group at the top of the note list (the plan, section 3.1; the design
//! document, section 7.2). Which notes are pinned is `core::pins`, held for the app by
//! `crate::pins`; this is the list's rows, the two commands, and the hooks that carry a
//! pin with its note.

use std::path::Path;

use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement, Styled, Window, div, px,
};

use super::Workspace;
use super::linking::Moved;
use crate::actions::{SetNotePinned, TogglePinOpenNote};
use crate::pins;
use crate::theme::Palette;

/// One row of the note list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Row {
    /// A group's label. `second` is the one that follows the pinned notes.
    Label { text: &'static str, second: bool },
    /// A note, by its place among the notes the list shows.
    Note(usize),
}

/// The rows for `notes` notes of which the first `pinned` are pinned: with none pinned
/// the notes alone, and otherwise a label over each group that has anything in it.
pub(super) fn rows(notes: usize, pinned: usize) -> Vec<Row> {
    let pinned = pinned.min(notes);
    if pinned == 0 {
        return (0..notes).map(Row::Note).collect();
    }
    let mut rows = Vec::with_capacity(notes + 2);
    rows.push(Row::Label {
        text: "PINNED",
        second: false,
    });
    rows.extend((0..pinned).map(Row::Note));
    if pinned < notes {
        rows.push(Row::Label {
            text: "NOTES",
            second: true,
        });
        rows.extend((pinned..notes).map(Row::Note));
    }
    rows
}

/// A group's label: the sidebar's section label, in line with the titles under it.
pub(super) fn render_label(text: &'static str, second: bool, palette: &Palette) -> AnyElement {
    div()
        .w_full()
        .px(px(12.))
        .pt(px(if second { 14. } else { 4. }))
        .pb(px(2.))
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(palette.muted)
        .child(text)
        .into_any_element()
}

impl Workspace {
    pub(super) fn toggle_pin_open_note(
        &mut self,
        _: &TogglePinOpenNote,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(note) = self.open.clone() else {
            return;
        };
        let pinned = pins::is_pinned(&self.root, &note, cx);
        self.pin(&note, !pinned, cx);
    }

    pub(super) fn set_note_pinned(
        &mut self,
        action: &SetNotePinned,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pin(&action.note, action.pinned, cx);
    }

    fn pin(&mut self, note: &Path, pinned: bool, cx: &mut Context<Self>) {
        let root = self.root.clone();
        if pins::change(cx, |pins| pins.set(&root, note, pinned)) {
            self.pins_changed(cx);
        }
    }

    /// The list is put in order again, keeping its place.
    fn pins_changed(&mut self, cx: &mut Context<Self>) {
        let library = self.library.clone();
        self.refresh_list(Some(&library), cx);
        cx.notify();
    }

    /// A note or a folder has a new path, by a move or a rename made here: the pins of
    /// the notes concerned go with them.
    pub(super) fn pins_follow(&mut self, moved: &Moved, cx: &mut Context<Self>) {
        let root = self.root.clone();
        let changed = pins::change(cx, |pins| match moved {
            Moved::Note { from, to } => pins.note_moved(&root, from, to),
            Moved::Folder { from, to } => pins.folder_moved(&root, from, to),
        });
        if changed {
            self.pins_changed(cx);
        }
    }

    /// A note has gone to the Trash, and its pin with it.
    pub(super) fn note_trashed(&mut self, note: &Path, cx: &mut Context<Self>) {
        let root = self.root.clone();
        if pins::change(cx, |pins| pins.note_removed(&root, note)) {
            self.pins_changed(cx);
        }
    }

    /// A folder has gone to the Trash, and the pins of the notes in it.
    pub(super) fn folder_trashed(&mut self, folder: &Path, cx: &mut Context<Self>) {
        let root = self.root.clone();
        if pins::change(cx, |pins| pins.folder_removed(&root, folder)) {
            self.pins_changed(cx);
        }
    }

    /// Lets the menu bar know whether the note on the sheet is pinned, so that File's
    /// item reads "Pin Note" or "Unpin Note". Called as the window is drawn, which is
    /// after anything that could have changed the answer; the menu bar is set after the
    /// frame, and only when the answer is a new one.
    pub(super) fn tell_menu_bar_of_pin(&mut self, cx: &mut Context<Self>) {
        let pinned = self
            .open
            .as_ref()
            .is_some_and(|open| pins::is_pinned(&self.root, open, cx));
        if pinned != self.menu_pinned {
            self.menu_pinned = pinned;
            cx.defer(move |cx| pins::show_open(pinned, cx));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_appear_only_when_something_is_pinned() {
        let note = Row::Note;
        let label = |text, second| Row::Label { text, second };
        assert_eq!(rows(0, 0), []);
        assert_eq!(rows(2, 0), [note(0), note(1)]);
        assert_eq!(
            rows(3, 1),
            [
                label("PINNED", false),
                note(0),
                label("NOTES", true),
                note(1),
                note(2)
            ]
        );
        // Every note shown is pinned: there is nothing for a second label to head.
        assert_eq!(rows(2, 2), [label("PINNED", false), note(0), note(1)]);
        // A count that is too high is brought in.
        assert_eq!(rows(1, 5), [label("PINNED", false), note(0)]);
    }
}

//! Several notes selected at once in the note list (the plan, section 3.1; the design
//! document, section 7.2).
//!
//! One note selected is the one on the sheet, as it has always been. Two or more are
//! [`Picked`], and while they are no note is open: the sheet says how many there are, and
//! what is done to a note is done to all of them.

use russmd_core::lang;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use gpui_kit::{
    ClickEvent, Context, InteractiveElement, IntoElement, ListState, ParentElement,
    StatefulInteractiveElement, Styled, Window, component::input::SelectAll, div, px,
};

use super::{Selection, SheetState, Workspace};
use crate::actions::{
    DeselectNote, ExtendSelection, ExtendSelectionDown, ExtendSelectionUp, SelectOneNote,
    ToggleNoteSelected,
};
use crate::theme::Palette;

#[derive(Default)]
pub(super) struct Picked {
    /// The selected notes: none, or two or more.
    pub(super) notes: HashSet<PathBuf>,
    /// Where a run of notes begins, and the note it was last taken to.
    anchor: Option<PathBuf>,
    pub(super) lead: Option<PathBuf>,
}

/// The run of `listed` between two of them, whichever comes first.
fn run<'a>(listed: &'a [PathBuf], from: &Path, to: &Path) -> &'a [PathBuf] {
    let at = |rel: &Path| listed.iter().position(|listed| listed == rel);
    match (at(from), at(to)) {
        (Some(from), Some(to)) => &listed[from.min(to)..=from.max(to)],
        (None, Some(at)) | (Some(at), None) => &listed[at..=at],
        (None, None) => &[],
    }
}

impl Workspace {
    fn listed(&self) -> Vec<PathBuf> {
        self.visible
            .iter()
            .filter_map(|at| self.library.notes.get(*at))
            .map(|note| note.rel.clone())
            .collect()
    }

    /// The selected notes, in the order of the list: several, the open one, or none.
    pub(super) fn selected_notes(&self) -> Vec<PathBuf> {
        if self.picked.notes.is_empty() {
            // One with no file yet is nothing to move, pin or delete.
            let open = self.open.iter().filter(|_| !self.is_unwritten());
            return open.cloned().collect();
        }
        let mut listed = self.listed();
        listed.retain(|note| self.picked.notes.contains(note));
        listed
    }

    /// What a drag or a menu that began on `note` is about: every selected note if it is
    /// one of them, and otherwise that note alone.
    pub(super) fn selected_with(&self, note: &Path) -> Vec<PathBuf> {
        if self.picked.notes.contains(note) {
            self.selected_notes()
        } else {
            vec![note.to_path_buf()]
        }
    }

    pub(super) fn forget_picked(&mut self) {
        self.picked = Picked::default();
    }

    /// Selects `notes`. One is opened, and with several the sheet says how many.
    fn pick(
        &mut self,
        notes: HashSet<PathBuf>,
        anchor: Option<PathBuf>,
        lead: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if notes.len() < 2 {
            self.forget_picked();
            match notes.into_iter().next() {
                Some(note) => self.show_note(note, window, cx),
                None => self.close_note(window, cx),
            }
            return;
        }
        self.picked = Picked {
            notes,
            anchor,
            lead,
        };
        self.day = None;
        self.going_to = None;
        if self.open.is_some() {
            self.close_note(window, cx);
        }
        self.sheet = SheetState::Several;
        if let Some(at) = self.picked.lead.clone().and_then(|lead| self.row_of(&lead)) {
            self.reveal_row(at);
        }
        cx.notify();
    }

    /// The note a run begins at, and the one it was last taken to.
    fn ends(&self) -> (Option<PathBuf>, Option<PathBuf>) {
        if self.picked.notes.is_empty() {
            (self.open.clone(), self.open.clone())
        } else {
            (self.picked.anchor.clone(), self.picked.lead.clone())
        }
    }

    /// A `⌘`-click: selects a note as well as the others, or leaves it out.
    pub(super) fn toggle_note_selected(
        &mut self,
        action: &ToggleNoteSelected,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // An open note that is not in the list is not one of the selected.
        let mut notes: HashSet<PathBuf> = self
            .selected_notes()
            .into_iter()
            .filter(|note| self.row_of(note).is_some())
            .collect();
        if !notes.remove(&action.note) {
            notes.insert(action.note.clone());
        }
        let end = Some(action.note.clone());
        self.pick(notes, end.clone(), end, window, cx);
    }

    /// A `⇧`-click: selects every note from where the selection began to this one.
    pub(super) fn extend_selection(
        &mut self,
        action: &ExtendSelection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.extend_to(action.note.clone(), window, cx);
    }

    fn extend_to(&mut self, note: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let listed = self.listed();
        let anchor = self
            .ends()
            .0
            .filter(|anchor| listed.contains(anchor))
            .unwrap_or_else(|| note.clone());
        let notes = run(&listed, &anchor, &note).iter().cloned().collect();
        self.pick(notes, Some(anchor), Some(note), window, cx);
    }

    /// `⇧↓` and `⇧↑`: one more note, or one fewer.
    pub(super) fn extend_selection_down(
        &mut self,
        _: &ExtendSelectionDown,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.extend_by(1, window, cx);
    }

    pub(super) fn extend_selection_up(
        &mut self,
        _: &ExtendSelectionUp,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.extend_by(-1, window, cx);
    }

    fn extend_by(&mut self, step: isize, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_pick(window) {
            return;
        }
        let at = self.ends().1.and_then(|lead| self.row_of(&lead));
        let to = match at {
            Some(at) => at.saturating_add_signed(step),
            // From today's row, whose note has no file yet to be selected.
            None => match self.today_unwritten().filter(|_| self.is_unwritten()) {
                Some((above, _)) if step < 0 => above.saturating_sub(1),
                Some((above, _)) => above,
                None => 0,
            },
        };
        if let Some(note) = self
            .visible
            .get(to)
            .and_then(|at| self.library.notes.get(*at))
            .map(|note| note.rel.clone())
            && at != Some(to)
        {
            self.extend_to(note, window, cx);
        }
    }

    /// Whether the keyboard is in a list that several notes can be selected in: what is
    /// in the Trash and what a search found are gone through one at a time.
    pub(super) fn can_pick(&self, window: &Window) -> bool {
        self.columns.list.is_focused(window)
            && self.search.is_none()
            && self.selection != Selection::Trash
            && !self.visible.is_empty()
    }

    /// `⌘A` with the keyboard in the list.
    pub(super) fn select_all_notes(
        &mut self,
        _: &SelectAll,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let listed = self.listed();
        // The keyboard stays on the note it was on, and the list where it was.
        let at = self
            .ends()
            .1
            .filter(|lead| listed.contains(lead))
            .or_else(|| listed.first().cloned());
        self.pick(listed.into_iter().collect(), at.clone(), at, window, cx);
    }

    /// `esc` in the list: back to one note, and then to none.
    pub(super) fn select_one_note(
        &mut self,
        _: &SelectOneNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.picked.lead.clone() {
            Some(lead) => self.pick(HashSet::from([lead]), None, None, window, cx),
            None if self.search.is_none() && self.has_note_selected() => {
                self.deselect_note(&DeselectNote, window, cx);
            }
            None => cx.propagate(),
        }
    }

    /// Whether the list has something selected, a note, a day or something in the Trash.
    pub(super) fn has_note_selected(&self) -> bool {
        !self.alone
            && self.outside.is_none()
            && (self.open.is_some()
                || self.day.is_some()
                || !self.picked.notes.is_empty()
                || matches!(self.sheet, SheetState::Trashed))
    }

    /// Selects nothing. The sheet goes back to what the place has without a note: the
    /// calendar of the daily notes under Today, the page of the Todo, Explore and Links
    /// views, and otherwise an empty sheet.
    pub(super) fn deselect_note(
        &mut self,
        _: &DeselectNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.selection == Selection::Today {
            self.show_days_page(window, cx);
            return;
        }
        self.leave_trash();
        self.forget_picked();
        self.day = None;
        self.going_to = None;
        self.close_note(window, cx);
    }

    /// Selected notes have new paths.
    pub(super) fn picked_follow(&mut self, now: impl Fn(&Path) -> Option<PathBuf>) {
        let follow = |note: PathBuf| now(&note).unwrap_or(note);
        self.picked = Picked {
            notes: self.picked.notes.drain().map(follow).collect(),
            anchor: self.picked.anchor.take().map(follow),
            lead: self.picked.lead.take().map(follow),
        };
    }

    /// The list has been read again: a selected note that is no longer in it is not
    /// selected, and one that is left alone is opened.
    pub(super) fn tidy_picked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.picked.notes.is_empty() {
            return;
        }
        let kept: HashSet<PathBuf> = self.selected_notes().into_iter().collect();
        if kept.len() != self.picked.notes.len() {
            let (anchor, lead) = self.ends();
            let still = |note: &PathBuf| kept.contains(note);
            let (anchor, lead) = (anchor.filter(still), lead.filter(still));
            let lead = lead.or_else(|| self.listed().into_iter().find(|note| kept.contains(note)));
            let anchor = anchor.or_else(|| lead.clone());
            self.pick(kept, anchor, lead, window, cx);
        }
    }

    /// The sheet while several notes are selected.
    pub(super) fn render_several(&self, palette: &Palette) -> impl IntoElement + use<> {
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .px(px(48.))
            .text_size(px(13.))
            .text_color(palette.muted)
            .child(
                div()
                    .font_family(crate::theme::SANS)
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .text_size(px(20.))
                    .text_color(palette.secondary)
                    .child(lang::notes::notes_selected(self.picked.notes.len())),
            )
            .child(lang::notes::move_pin_duplicate_or_delete_them())
    }
}

/// The rows of the note list, where a click below the last of them selects nothing.
pub(super) fn with_room_below(
    rows: impl IntoElement,
    state: ListState,
    count: usize,
) -> impl IntoElement {
    div()
        .id("note-rows")
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(rows)
        .on_click(move |event, window, cx| {
            let last = count
                .checked_sub(1)
                .and_then(|at| state.bounds_for_item(at));
            if last.is_some_and(|last| event.position().y > last.bottom()) {
                deselect(event, window, cx);
            }
        })
}

/// The room under a list that is not a long one.
pub(super) fn room_below() -> impl IntoElement {
    div().id("room-below").flex_1().on_click(deselect)
}

fn deselect(event: &ClickEvent, window: &mut Window, cx: &mut gpui_kit::App) {
    let held = event.modifiers();
    if !held.platform && !held.shift {
        window.dispatch_action(Box::new(DeselectNote), cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_goes_either_way_and_needs_both_ends() {
        let listed: Vec<PathBuf> = ["A", "B", "C", "D"].map(PathBuf::from).to_vec();
        let between = |from: &str, to: &str| run(&listed, Path::new(from), Path::new(to)).to_vec();
        assert_eq!(between("B", "D"), listed[1..]);
        assert_eq!(between("D", "B"), listed[1..]);
        assert_eq!(between("C", "C"), listed[2..3]);
        // The note it began at has left the list.
        assert_eq!(between("Z", "B"), listed[1..2]);
        assert!(between("Y", "Z").is_empty());
    }
}

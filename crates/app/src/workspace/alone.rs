//! A note in a window of its own (the plan, section 3.17). The window's workspace is the
//! sheet alone, and holds the one note for as long as the window is open. Finding, filing
//! and everything else that is about more than the note is done by the main window.

use russmd_core::lang;
use std::path::{Path, PathBuf};

use gpui_kit::{
    Action, App, AppContext, Context, Div, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Role, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div,
    px,
};
use russmd_core::history::{self, By};
use russmd_core::note;

use super::linking::{Moved, relink_at_exit};
use super::{Selection, SheetState, Workspace};
use crate::actions::{
    AddTagTo, AddTagToOpenNote, DuplicateNotes, DuplicateOpenNote, EmptyTrash, ExploreNote,
    ExploreOpenNote, LinkMentions, LinkMentionsOf, MergeInto, MergeNote, MoveNotes, MoveText,
    NewFolder, OpenNoteInWindow, OpenNoteWindow, OpenPalette, RenameNote, RenameOpenNote,
    SearchNotes, SetNotesTag, ShowAllNotes, ShowFolder, ShowInbox, ShowNoteWindow, ShowTag,
    TrashNotes, TrashOpenNote,
};
use crate::document;
use crate::note_window::{self, Seed};
use crate::pins;
use crate::theme::Palette;
use crate::versions;

/// Has the main window answer an action.
fn forward<A: Action + Clone>(
    root: Stateful<Div>,
    bring: bool,
    then: fn(&mut Workspace, &A, &mut Window, &mut Context<Workspace>),
) -> Stateful<Div> {
    root.on_action(move |action: &A, _, cx| {
        let action = action.clone();
        note_window::in_main(bring, cx, move |main, window, cx| {
            then(main, &action, window, cx);
        });
    })
}

impl Workspace {
    /// The workspace of a window with one note in it.
    pub fn alone(seed: Seed, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let Seed {
            root,
            note,
            library,
            index,
        } = seed;
        let mut this = Self::build(root, true, window, cx);
        this.library = library;
        this.scanned = true;
        if let Some(index) = index {
            this.linked.set_index(index.clone());
            this.index = index;
            this.indexed = true;
        }
        this.linked.set_note(Some(note.clone()));
        this.open = Some(note.clone());
        note_window::opened(&note, window.window_handle(), cx.weak_entity(), cx);
        this.load_open_note(window, cx);
        this.keep_current(window, cx);
        Self::keep_the_date(window, cx);
        this
    }

    // ----- In the main window -----------------------------------------------------------

    pub(super) fn open_note_window(
        &mut self,
        _: &OpenNoteWindow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(note) = self.open.clone().filter(|_| !self.is_unwritten()) {
            self.open_in_window(note, window, cx);
        }
    }

    pub(super) fn open_note_in_window(
        &mut self,
        action: &OpenNoteInWindow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_in_window(action.note.clone(), window, cx);
    }

    pub(super) fn show_note_window(
        &mut self,
        _: &ShowNoteWindow,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(note) = &self.open {
            note_window::show(note, cx);
        }
    }

    /// Opens a note in a window of its own, or brings the one it has forward. If the note
    /// is on the sheet here it is let go of first, and saved: it is edited in one place.
    fn open_in_window(&mut self, note: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if note_window::has(&note, cx) {
            note_window::show(&note, cx);
            return;
        }
        note_window::reserve(note.clone(), cx);
        let here = self.open.as_ref() == Some(&note);
        let leaving = here.then(|| self.hand_over(window, cx));
        let beside = window.bounds();
        cx.spawn_in(window, async move |this, cx| {
            // Its file may have been renamed to follow its title as it was let go of.
            let renamed = match leaving {
                Some(leaving) => leaving.await,
                None => None,
            };
            let _ = this.update_in(cx, |this, _, cx| {
                let now = renamed.unwrap_or_else(|| note.clone());
                if now != note {
                    note_window::renamed(&note, &now, cx);
                    this.placeholder_follows(&note, &now, cx);
                }
                let seed = Seed {
                    root: this.root.clone(),
                    note: now,
                    library: this.library.clone(),
                    index: this.indexed.then(|| this.index.clone()),
                };
                note_window::open(seed, beside, cx);
            });
        })
        .detach();
    }

    /// Lets go of the open note and leaves word of its window on the sheet. What comes back
    /// is the note's new path, if it was renamed.
    fn hand_over(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Task<Option<PathBuf>> {
        let had_keyboard = !self.columns.list.is_focused(window);
        let leaving = self.leave_note(window, cx);
        self.sheet = SheetState::Elsewhere;
        self.editor
            .update(cx, |editor, cx| editor.set_value("", window, cx));
        self.restyle(cx);
        if had_keyboard {
            self.focus.focus(window, cx);
        }
        self.remember_open(cx);
        cx.notify();
        leaving
    }

    /// The note the sheet says is in another window has a new path.
    pub(super) fn placeholder_follows(&mut self, from: &Path, to: &Path, cx: &mut Context<Self>) {
        if self.is_elsewhere() && self.open.as_deref() == Some(from) {
            self.open = Some(to.to_path_buf());
            self.linked.set_note(self.open.clone());
            self.remember_open(cx);
            cx.notify();
        }
    }

    pub(super) fn is_elsewhere(&self) -> bool {
        matches!(self.sheet, SheetState::Elsewhere)
    }

    /// The window of a note has closed. If the sheet here was about that note, the note
    /// is shown on it again.
    pub fn note_came_back(
        &mut self,
        note: &Path,
        renamed: Option<PathBuf>,
        exists: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(to) = renamed.clone() {
            self.placeholder_follows(note, &to, cx);
            let from = note.to_path_buf();
            self.relink(Moved::Note { from, to }, window, cx);
        }
        let now = renamed.as_deref().unwrap_or(note);
        if !self.is_elsewhere() || self.open.as_deref() != Some(now) {
            return;
        }
        if exists {
            self.sheet = SheetState::Loading;
            self.load_open_note(window, cx);
        } else {
            self.close_note(window, cx);
        }
        cx.notify();
    }

    /// What the sheet shows in place of a note that has a window of its own.
    pub(super) fn render_elsewhere(&self, palette: &Palette) -> impl IntoElement + use<> {
        let hover = palette.hover;
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(12.))
            .px(px(48.))
            .text_size(px(13.))
            .text_color(palette.muted)
            .child(
                div()
                    .text_center()
                    .child(lang::notes::this_note_is_open_in_its()),
            )
            .child(
                div()
                    .id("show-note-window")
                    .role(Role::Button)
                    .aria_label(lang::notes::show_the_notes_window())
                    .px(px(12.))
                    .py(px(5.))
                    .rounded(px(7.))
                    .bg(palette.field)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(palette.fg)
                    .hover(move |style| style.bg(hover))
                    .child(lang::notes::show_window())
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(ShowNoteWindow), cx);
                    }),
            )
    }

    // ----- In a note's window -----------------------------------------------------------

    /// Finding among the notes, which the main window does for any window with a sheet
    /// alone.
    pub(super) fn finding_actions(root: Stateful<Div>) -> Stateful<Div> {
        let root = forward::<ShowAllNotes>(root, true, Self::show_all);
        let root = forward::<ShowInbox>(root, true, Self::show_inbox);
        let root = forward::<ShowFolder>(root, true, Self::show_folder);
        let root = forward::<ShowTag>(root, true, Self::show_tag);
        let root = forward::<NewFolder>(root, true, Self::new_folder);
        let root = forward::<OpenPalette>(root, true, Self::open_palette);
        let root = forward::<SearchNotes>(root, true, Self::search_notes);
        forward::<EmptyTrash>(root, true, Self::empty_trash)
    }

    /// What a note's window has the main window do.
    pub(super) fn forwarded_actions(
        &self,
        root: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let root = Self::finding_actions(root);
        let root = forward::<ExploreNote>(root, true, Self::explore_note);
        let root = forward::<LinkMentionsOf>(root, true, Self::link_mentions_of);
        let root = forward::<MergeNote>(root, true, Self::merge_note);
        let root = forward::<MoveText>(root, true, Self::move_text);
        let root = forward::<RenameNote>(root, true, Self::rename_note);
        let root = forward::<MoveNotes>(root, false, Self::move_notes);
        let root = forward::<DuplicateNotes>(root, true, Self::duplicate_notes);
        let root = forward::<AddTagTo>(root, true, Self::add_tag_to);
        let root = forward::<SetNotesTag>(root, false, Self::set_notes_tag);
        let root = forward::<TrashNotes>(root, false, Self::trash_notes);
        root.on_action(cx.listener(|this, _: &ExploreOpenNote, window, cx| {
            if let Some(note) = this.open.clone() {
                window.dispatch_action(Box::new(ExploreNote { note }), cx);
            }
        }))
        .on_action(cx.listener(|this, _: &LinkMentions, window, cx| {
            if let Some(note) = this.open.clone() {
                window.dispatch_action(Box::new(LinkMentionsOf { note }), cx);
            }
        }))
        .on_action(cx.listener(|this, _: &MergeInto, window, cx| {
            if let Some(note) = this.open.clone() {
                window.dispatch_action(Box::new(MergeNote { note }), cx);
            }
        }))
        .on_action(cx.listener(|this, _: &TrashOpenNote, window, cx| {
            if let Some(note) = this.open.clone() {
                window.dispatch_action(Box::new(TrashNotes { notes: vec![note] }), cx);
            }
        }))
        .on_action(cx.listener(|this, _: &DuplicateOpenNote, window, cx| {
            if let Some(note) = this.open.clone() {
                window.dispatch_action(Box::new(DuplicateNotes { notes: vec![note] }), cx);
            }
        }))
        .on_action(cx.listener(|this, _: &AddTagToOpenNote, window, cx| {
            if let Some(note) = this.open.clone() {
                window.dispatch_action(Box::new(AddTagTo { notes: vec![note] }), cx);
            }
        }))
        .on_action(cx.listener(|this, _: &RenameOpenNote, window, cx| {
            if let Some(note) = this.open.clone() {
                window.dispatch_action(Box::new(RenameNote { note }), cx);
            }
        }))
    }

    /// Shows another note than the one this window is for: in the main window, with the
    /// caret in it if it is new.
    pub(super) fn show_in_main(&mut self, note: PathBuf, cx: &mut Context<Self>) {
        let write = std::mem::take(&mut self.focus_on_load);
        note_window::in_main(true, cx, move |main, window, cx| {
            main.list_with(&note, Selection::AllNotes, window, cx);
            main.focus_on_load = write;
            main.show_note(note, window, cx);
        });
    }

    /// The window is named for its note, as Mission Control and the Window menu show it.
    pub(super) fn name_window(&mut self, window: &mut Window) {
        // A file from elsewhere is known by its name, not by what its heading says.
        let title: SharedString = match &self.outside {
            Some(outside) => outside.name(),
            None => note::title(&self.text)
                .or_else(|| self.open.as_deref().map(super::filing::stem_of))
                .unwrap_or_default()
                .into(),
        };
        if title != self.named {
            window.set_window_title(&title);
            self.named = title;
        }
    }

    /// The window has closed: the note is saved, and the main window is told that it can
    /// have it. It changes the links if the note was renamed on its way out.
    pub(super) fn let_go(&mut self, cx: &mut App) {
        if self.outside.is_some() {
            self.let_file_go(cx);
            return;
        }
        let Some(note) = self.open.clone() else {
            return;
        };
        let job = self.put_away_job(cx);
        note_window::forget(&note, cx);
        let root = self.root.clone();
        let library = self.library.clone();
        let index = self.indexed.then(|| self.index.clone());
        cx.spawn(async move |cx| {
            let done = match job {
                Some(job) => job.await.map(|(_, done)| done),
                None => None,
            }
            .unwrap_or_default();
            let path = root.join(done.renamed.as_ref().unwrap_or(&note));
            let exists = cx.background_spawn(async move { path.is_file() }).await;
            cx.update(|cx| {
                if super::Current::get(cx).is_some() {
                    note_window::tell_main(cx, move |main, window, cx| {
                        if main.root != root {
                            return;
                        }
                        if let Some(copy) = &done.conflict_copy {
                            main.say_kept(&note, copy, cx);
                        }
                        main.note_came_back(&note, done.renamed, exists, window, cx);
                    });
                } else if let Some(renamed) = done.renamed {
                    pins::change(cx, |pins| pins.note_moved(&root, &note, &renamed));
                    crate::folds::change(cx, |folds| folds.moved(&root, &note, &renamed));
                    let history = versions::of(&root, cx);
                    cx.background_spawn(async move {
                        history::writing(&history, By::Links, || {
                            relink_at_exit(&library, index.as_deref(), &note, &renamed);
                        });
                    })
                    .detach();
                }
            });
        })
        .detach();
    }

    // ----- What the main window's filing does to it --------------------------------------

    /// The note is about to be moved or written by the main window: nothing is saved until
    /// that is over.
    pub(super) fn held(&mut self) {
        if let Some(doc) = self.doc.as_mut() {
            doc.busy = true;
        }
    }

    /// It is over. `moved` gives the note's path now, if it has another.
    pub(super) fn let_be(
        &mut self,
        moved: impl Fn(&Path) -> Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(from) = self.open.clone() else {
            return;
        };
        if let Some(to) = moved(&from) {
            if let Some(doc) = &self.doc {
                document::holding(&doc.disk, |disk| disk.rel = to.clone());
            }
            self.moved_to(to, cx);
        }
        if let Some(doc) = self.doc.as_mut() {
            doc.busy = false;
            // Its heading may have been written.
            doc.check_disk = true;
        }
        self.after_job(window, cx);
    }

    /// The note has gone to the Trash, and its window goes with it. What was typed was
    /// saved before it went.
    pub(super) fn went(&mut self, window: &mut Window) {
        self.doc = None;
        window.remove_window();
    }
}

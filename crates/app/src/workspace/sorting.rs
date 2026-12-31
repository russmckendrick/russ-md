//! The order of the note list (the plan, section 3.1): what the notes are in order of,
//! which way round, and the menu that chooses. All notes, each folder and each tag keep an
//! order of their own. The daily notes are always in order of their days, and only the
//! direction can be chosen.

use std::path::Path;

use gpui_kit::{App, Context, Window, point, px};
use russmd_core::lang;
use russmd_core::library::{INBOX_FOLDER, Note, Order, Scope, SortBy};
use russmd_core::settings::ListKey;

use super::{Selection, Workspace};
use crate::actions::{SetListReversed, SetNoteSort, SetShowEmptyDays, ShowSortMenu};
use crate::menu_bar::{self, Told};
use crate::menus::{self, Entry};
use crate::pins;
use crate::session::Session;

/// What a list was made from. When this has changed, the list is made again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Listed {
    pub(super) order: Order,
    pub(super) scope: Scope,
    /// The days with nothing written in them are left out, but for the ones that are open
    /// or selected.
    pub(super) no_empty_days: bool,
}

impl Workspace {
    /// Whether the list is of the days' folder, from Today or from its row in the tree.
    pub(super) fn lists_days(&self) -> bool {
        match &self.selection {
            Selection::Today => true,
            Selection::Folder(folder) => folder == Path::new(&self.daily_folder),
            _ => false,
        }
    }

    /// What the list on show is to be made from, as the settings are now.
    pub(super) fn listing(&self, cx: &App) -> Listed {
        Listed {
            order: self.order(cx),
            scope: self.scope(cx),
            no_empty_days: self.lists_days() && !Session::global(cx).settings.show_empty_days,
        }
    }

    // ----- The days with nothing written in them -----------------------------------------

    /// Whether the list of the days leaves this note out until it is asked for. One that is
    /// pinned was put there by the user, and stays.
    fn is_empty_day(&self, note: &Note, cx: &App) -> bool {
        note.is_empty_day(self.today) && !pins::is_pinned(&self.root, &note.rel, cx)
    }

    /// Whether such a note is left out now. While it is open or selected it is in the list
    /// beside it, as any other is, and what is cleared does not go from under the caret.
    pub(super) fn leaves_out(&self, note: &Note, cx: &App) -> bool {
        self.open.as_ref() != Some(&note.rel)
            && !self.picked.notes.contains(&note.rel)
            && self.is_empty_day(note, cx)
    }

    /// Whether the list has the empty days in it, where it is of the days and there are any.
    pub(super) fn empty_days(&self, cx: &App) -> Option<bool> {
        let mut notes = self.library.notes.iter();
        (self.lists_days() && notes.any(|note| self.is_empty_day(note, cx)))
            .then(|| Session::global(cx).settings.show_empty_days)
    }

    /// Another note is open, or others are selected: the one that was, if it is an empty
    /// day, leaves the list, and the one that is now comes into it.
    pub(super) fn relist_empty_days(&mut self, cx: &App) {
        if self.listing(cx).no_empty_days {
            let library = self.library.clone();
            self.refresh_list(Some(&library), cx);
        }
    }

    pub(super) fn order(&self, cx: &App) -> Order {
        let settings = &Session::global(cx).settings;
        match self.list_key() {
            Some(list) => settings.note_order(&list, self.lists_days()),
            None => Order::default(),
        }
    }

    /// The name the list on show has in the settings. The Todo view and the Trash keep
    /// orders that cannot be chosen.
    fn list_key(&self) -> Option<ListKey> {
        Some(match &self.selection {
            Selection::Today => ListKey::folder(Path::new(&self.daily_folder)),
            Selection::AllNotes | Selection::Search(_) => ListKey::all(),
            Selection::Inbox => ListKey::folder(Path::new(INBOX_FOLDER)),
            Selection::Folder(folder) => ListKey::folder(folder),
            Selection::Tag(key) => ListKey::tag(key),
            Selection::Trash | Selection::Todo | Selection::Explore | Selection::Links(_) => {
                return None;
            }
        })
    }

    /// Whether the list has an order that can be chosen, if only its direction.
    pub(super) fn can_order(&self) -> bool {
        self.list_key().is_some()
    }

    /// Whether what the list is in order of can be chosen, and not only the direction.
    pub(super) fn can_sort(&self) -> bool {
        self.list_key().is_some() && !self.lists_days()
    }

    pub(super) fn set_note_sort(
        &mut self,
        action: &SetNoteSort,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(list) = self.list_key().filter(|_| self.can_sort()) else {
            return;
        };
        let by = action.by;
        Session::change(cx, |session| session.settings.set_note_sort(&list, by));
    }

    pub(super) fn set_list_reversed(
        &mut self,
        action: &SetListReversed,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(list) = self.list_key() else {
            return;
        };
        let on = action.on;
        Session::change(cx, |session| {
            session.settings.set_note_order_reversed(&list, on);
        });
    }

    /// The settings changed. If the order did, or which notes All notes or the list of the
    /// days has, the list is made again, with the open note in sight.
    pub(super) fn order_may_have_changed(&mut self, cx: &mut Context<Self>) {
        let now = self.listing(cx);
        let Some(was) = self.listed_in.as_ref().filter(|was| **was != now) else {
            return;
        };
        if self.selection == Selection::Trash {
            return;
        }
        // With the empty days shown or hidden it is the same list, and stays where it was
        // scrolled to.
        let same = was.order == now.order && was.scope == now.scope;
        let library = same.then(|| self.library.clone());
        self.refresh_list(library.as_deref(), cx);
        if let Some(at) = self.open_row() {
            self.reveal_row(at);
        }
        cx.notify();
    }

    /// The Sort menu of the list.
    pub(super) fn sort_menu(&self, cx: &App) -> Vec<Entry> {
        let order = self.order(cx);
        let mut entries = Vec::new();
        if let Order::By { sort, .. } = order {
            entries.extend(
                SortBy::ALL.map(|by| Entry::ticked(by.label(), by == sort, SetNoteSort { by })),
            );
            entries.push(Entry::Separator);
        }
        entries.extend(
            order
                .directions()
                .into_iter()
                .zip([false, true])
                .map(|(label, on)| {
                    let action = SetListReversed { on };
                    Entry::ticked(label, order.is_reversed() == on, action)
                }),
        );
        if let Some(days) = self.days_in_all_notes_item(cx) {
            entries.extend([Entry::Separator, days]);
        }
        if let Some(on) = self.empty_days(cx) {
            let name = lang::commands::show_empty_daily_notes();
            let days = Entry::ticked(name, on, SetShowEmptyDays { on: !on });
            entries.extend([Entry::Separator, days]);
        }
        entries
    }

    /// Opens the Sort menu under the list's name, which asks for it.
    pub(super) fn show_sort_menu(
        &mut self,
        _: &ShowSortMenu,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (left, top) = self.frame(window, cx).list_header();
        let below = point(px(left + 12.), px(top + 42.));
        menus::show(self.sort_menu(cx), below, window, cx);
    }

    /// Lets the menu bar know what Undo would take back and which list is on show, which
    /// its items are named for. Called as the window is drawn; the bar is made again
    /// after the frame, and only when the answer is a new one.
    pub(super) fn tell_menu_bar(&mut self, window: &Window, cx: &mut Context<Self>) {
        let (undo, redo) = self.undo_names(window);
        let told = Told {
            undo,
            redo,
            order: self.list_key().map(|_| self.order(cx)),
            board: self.is_board(),
        };
        if menu_bar::told(cx) != told {
            cx.defer(move |cx| menu_bar::tell(told, cx));
        }
    }
}

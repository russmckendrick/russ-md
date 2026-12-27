//! The order of the note list (the plan, section 3.1): what the notes are in order of,
//! which way round, and the menu that chooses. All notes, each folder and each tag keep an
//! order of their own. The daily notes are always in order of their days, and only the
//! direction can be chosen.

use russmd_core::lang;
use std::path::Path;

use gpui_kit::{App, Context, Window, point, px};
use russmd_core::library::{INBOX_FOLDER, Order, SortBy};
use russmd_core::settings::ListKey;

use super::{Selection, Workspace};
use crate::actions::{SetListReversed, SetNoteSort, ShowSortMenu};
use crate::menu_bar::{self, Told};
use crate::menus::{self, Entry};
use crate::session::Session;

/// The two directions of an order, as the menus name them, the usual one first.
pub fn directions(order: Order) -> [&'static str; 2] {
    match order {
        Order::By {
            sort: SortBy::Title,
            ..
        } => [lang::common::a_to_z(), lang::common::z_to_a()],
        _ => [lang::common::newest_first(), lang::common::oldest_first()],
    }
}

/// Whether an order is turned round.
pub fn reversed(order: Order) -> bool {
    match order {
        Order::By { reversed, .. } => reversed,
        Order::Days { oldest_first } => oldest_first,
    }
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

    /// The settings changed. If the order did, or which notes All notes lists, the list is
    /// made again, with the open note in sight.
    pub(super) fn order_may_have_changed(&mut self, cx: &mut Context<Self>) {
        let now = (self.order(cx), self.scope(cx));
        if self.selection == Selection::Trash
            || self.listed_in.as_ref().is_none_or(|was| *was == now)
        {
            return;
        }
        self.refresh_list(None, cx);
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
            directions(order)
                .into_iter()
                .zip([false, true])
                .map(|(label, on)| {
                    let action = SetListReversed { on };
                    Entry::ticked(label, reversed(order) == on, action)
                }),
        );
        if let Some(days) = self.days_in_all_notes_item(cx) {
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
        };
        if menu_bar::told(cx) != told {
            cx.defer(move |cx| menu_bar::tell(told, cx));
        }
    }
}

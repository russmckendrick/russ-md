//! The keyboard in the three columns (the plan, section 3.8; the design document, section
//! 8): which column has it, moving through the rows of the sidebar and the note list, and
//! typing the start of a title to go to a note.
//!
//! The sidebar and the list each have one focus handle for the whole column. The row the
//! keys act on is the selected one, so moving through the rows selects them, as in the
//! Finder's and Notes' own columns. A click in a column gives it the keyboard too.

use std::path::Path;
use std::time::{Duration, Instant};

use gpui_kit::{Context, FocusHandle, KeyDownEvent, ListOffset, Styled, Window, px};

use super::{Mode, Selection, SheetState, TREE_ROW, Workspace, pinning};
use crate::actions::{
    CloseRow, FocusNextColumn, FocusNote, FocusNoteList, FocusPreviousColumn, FocusSidebar,
    OpenNote, OpenRow, SelectFirstRow, SelectLastRow, SelectNextRow, SelectPreviousRow,
    ShowAllNotes, ShowCollection, ShowDay, ShowExplore, ShowFolder, ShowInbox, ShowSearch, ShowTag,
    ShowToday, ShowTodo, ShowTrash, ShowTrashed, ToggleFolder, ToggleTag,
};
use crate::layout;
use crate::session::Session;
use crate::theme::Palette;
use russmd_core::dates::Date;
use russmd_core::library::Folder;
use russmd_core::link::Place;

/// The key context of the sidebar and of the note list while the column itself has the
/// keyboard, and not a field in it.
pub const COLUMN_CONTEXT: &str = "Column";
/// Added to the window's key context while the sheet has the keyboard and nothing on it
/// takes typing, so that `⇥` goes on to the columns.
pub const SHEET_CONTEXT: &str = "SheetWithoutField";

/// How long after a letter the next one still belongs to the same title.
const TYPING_PAUSE: Duration = Duration::from_millis(1000);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Column {
    Sidebar,
    List,
    Sheet,
}

/// Where a key moves to among the rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Next,
    Previous,
    First,
    Last,
}

/// The focus handles of the two columns, and what has been typed to find a title.
pub(super) struct Columns {
    pub(super) sidebar: FocusHandle,
    pub(super) list: FocusHandle,
    typed: String,
    typed_at: Option<Instant>,
}

impl Columns {
    pub(super) fn new(cx: &Context<Workspace>) -> Self {
        Columns {
            sidebar: cx.focus_handle(),
            list: cx.focus_handle(),
            typed: String::new(),
            typed_at: None,
        }
    }
}

/// The row a step goes to from `current` among `count`. With no row selected, down is the
/// first and up is the last.
fn stepped(current: Option<usize>, count: usize, step: Step) -> Option<usize> {
    let last = count.checked_sub(1)?;
    Some(match (step, current) {
        (Step::First, _) | (Step::Next, None) => 0,
        (Step::Last, _) | (Step::Previous, None) => last,
        (Step::Next, Some(at)) => (at + 1).min(last),
        (Step::Previous, Some(at)) => at.saturating_sub(1).min(last),
    })
}

/// The first title that begins with what was typed, whatever the case of either.
fn titled<'a>(titles: impl Iterator<Item = &'a str>, typed: &str) -> Option<usize> {
    let typed = typed.to_lowercase();
    titles
        .enumerate()
        .find(|(_, title)| title.to_lowercase().starts_with(&typed))
        .map(|(at, _)| at)
}

/// No row of the note list is higher than this.
const TALLEST_ROW: f32 = 110.;

impl Workspace {
    // ----- Which column has the keyboard -----------------------------------------------

    fn column_with_keyboard(&self, window: &Window) -> Column {
        if self.columns.sidebar.is_focused(window) {
            Column::Sidebar
        } else if self.columns.list.is_focused(window) {
            Column::List
        } else {
            Column::Sheet
        }
    }

    /// Whether the sheet has the keyboard with nothing on it to type in.
    pub(super) fn sheet_takes_no_typing(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.focus.is_focused(window)
            || self.explorer.focus.is_focused(window)
            || self.saved.focus.is_focused(window)
            || self.reader.read(cx).focus_handle().is_focused(window)
    }

    /// Whether the window is drawn as the one in front.
    ///
    /// A `driver` build is, whatever else is on the screen, so that a picture of it does
    /// not depend on that. `RUSSMD_DRIVER_INACTIVE` draws the other look.
    pub(super) fn in_front(window: &Window) -> bool {
        if cfg!(feature = "driver") {
            return std::env::var_os("RUSSMD_DRIVER_INACTIVE").is_none();
        }
        window.is_window_active()
    }

    /// Whether the selected row of a column shows the focus ring: the column has the
    /// keyboard, and the keyboard is what is being used.
    pub(super) fn rings(handle: &FocusHandle, window: &Window) -> bool {
        handle.is_focused(window) && window.last_input_was_keyboard()
    }

    pub(super) fn focus_sidebar(
        &mut self,
        _: &FocusSidebar,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.reveal_sidebar(window, cx);
        self.columns.sidebar.focus(window, cx);
        cx.notify();
    }

    pub(super) fn focus_note_list(
        &mut self,
        _: &FocusNoteList,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.reveal_list(window, cx);
        self.columns.list.focus(window, cx);
        cx.notify();
    }

    /// The keyboard to the note: the caret where it was in the editor, or the read view.
    pub(super) fn focus_note(
        &mut self,
        _: &FocusNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.sheet {
            SheetState::Note if self.mode == Mode::Edit => self
                .editor
                .update(cx, |editor, cx| editor.focus(window, cx)),
            SheetState::Note => {
                let reader = self.reader.read(cx).focus_handle().clone();
                reader.focus(window, cx);
            }
            SheetState::Todo => self
                .todos
                .field
                .update(cx, |field, cx| field.focus(window, cx)),
            SheetState::Explore => self.explorer.focus.focus(window, cx),
            SheetState::Links => self.saved.focus.focus(window, cx),
            _ => self.focus.focus(window, cx),
        }
        cx.notify();
    }

    pub(super) fn focus_next_column(
        &mut self,
        _: &FocusNextColumn,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.turn_column(true, window, cx);
    }

    pub(super) fn focus_previous_column(
        &mut self,
        _: &FocusPreviousColumn,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.turn_column(false, window, cx);
    }

    /// On to the next column that is on show, round and round.
    fn turn_column(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let shown = layout::get(cx);
        let mut order = Vec::with_capacity(3);
        if shown.sidebar {
            order.push(Column::Sidebar);
        }
        if shown.list {
            order.push(Column::List);
        }
        order.push(Column::Sheet);
        let from = self.column_with_keyboard(window);
        let at = order.iter().position(|column| *column == from).unwrap_or(0);
        let step = if forward { 1 } else { order.len() - 1 };
        match order[(at + step) % order.len()] {
            Column::Sidebar => self.focus_sidebar(&FocusSidebar, window, cx),
            Column::List => self.focus_note_list(&FocusNoteList, window, cx),
            Column::Sheet => self.focus_note(&FocusNote, window, cx),
        }
    }

    /// A column that has just been hidden cannot keep the keyboard.
    pub(super) fn keyboard_leaves_hidden_columns(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shown = layout::get(cx);
        let lost = match self.column_with_keyboard(window) {
            Column::Sidebar => !shown.sidebar,
            Column::List => !shown.list,
            Column::Sheet => false,
        };
        if lost {
            self.focus_note(&FocusNote, window, cx);
        }
    }

    // ----- Moving through the rows -----------------------------------------------------

    pub(super) fn select_next_row(
        &mut self,
        _: &SelectNextRow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_row(Step::Next, window, cx);
    }

    pub(super) fn select_previous_row(
        &mut self,
        _: &SelectPreviousRow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_row(Step::Previous, window, cx);
    }

    pub(super) fn select_first_row(
        &mut self,
        _: &SelectFirstRow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_row(Step::First, window, cx);
    }

    pub(super) fn select_last_row(
        &mut self,
        _: &SelectLastRow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_row(Step::Last, window, cx);
    }

    fn step_row(&mut self, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        match self.column_with_keyboard(window) {
            Column::Sidebar => self.step_sidebar(step, window, cx),
            Column::List => self.step_list(step, window, cx),
            Column::Sheet => {}
        }
    }

    fn step_list(&mut self, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        if self.selection == Selection::Trash {
            let entries = &self.trashed.entries;
            let current = entries
                .iter()
                .position(|entry| self.trashed.shown.as_deref() == Some(entry.id.as_str()));
            if let Some(at) = stepped(current, entries.len(), step)
                && current != Some(at)
            {
                let id = entries[at].id.clone();
                window.dispatch_action(Box::new(ShowTrashed { id }), cx);
            }
            return;
        }
        if self.search.is_some() {
            match step {
                Step::Next => self.step_search_result(true, window, cx),
                Step::Previous => self.step_search_result(false, window, cx),
                Step::First | Step::Last => {}
            }
            return;
        }
        // Today's row is there before its note has a file, and is not one of the notes. It is
        // stepped to and from as if it were.
        if let Some((above, today)) = self.today_unwritten()
            && self.picked.lead.is_none()
        {
            let on_today = self.is_unwritten();
            let current = if on_today {
                Some(above)
            } else {
                self.open_row().map(|at| at + usize::from(at >= above))
            };
            match stepped(current, self.visible.len() + 1, step) {
                Some(to) if current == Some(to) => {}
                Some(to) if to == above => {
                    window.dispatch_action(Box::new(ShowDay { date: today }), cx);
                }
                Some(to) => self.go_to_row(to - usize::from(to > above), window, cx),
                None => {}
            }
            return;
        }
        // With several selected, on from the last one a run was taken to.
        let current = match &self.picked.lead {
            Some(lead) => self.row_of(lead),
            None => self.open_row(),
        };
        if let Some(at) = stepped(current, self.visible.len(), step)
            && current != Some(at)
        {
            self.go_to_row(at, window, cx);
        }
    }

    /// Today, when its row is in the list and its note has no file yet, with how many notes
    /// are above it.
    pub(super) fn today_unwritten(&self) -> Option<(usize, Date)> {
        let mut above = 0;
        for row in &self.rows {
            match row {
                pinning::Row::Note(_) => above += 1,
                pinning::Row::Unwritten(day) => return Some((above, *day)),
                _ => {}
            }
        }
        None
    }

    /// Where the open note is among the notes the list shows.
    pub(super) fn open_row(&self) -> Option<usize> {
        self.row_of(self.open.as_ref()?)
    }

    /// Where a note is among the notes the list shows.
    pub(super) fn row_of(&self, rel: &Path) -> Option<usize> {
        self.visible.iter().position(|at| {
            self.library
                .notes
                .get(*at)
                .is_some_and(|note| note.rel == rel)
        })
    }

    /// Brings the list's note `at` into sight.
    pub(super) fn reveal_row(&self, at: usize) {
        if let Some(row) = self
            .rows
            .iter()
            .position(|row| *row == pinning::Row::Note(at))
        {
            // A label over it is brought into sight with it.
            let first = match row.checked_sub(1) {
                Some(above) if matches!(self.rows.get(above), Some(pinning::Row::Label { .. })) => {
                    above
                }
                _ => row,
            };
            // The list knows the heights only of rows it has drawn since it was last
            // filled, and would stop short of any other. A row it has not drawn, and that
            // cannot be among those in sight, goes to the top of the list instead.
            let top = self.list.logical_scroll_top().item_ix;
            let fit = (self.list.viewport_bounds().size.height / px(TALLEST_ROW)) as usize;
            if self.list.bounds_for_item(row).is_none() && row >= top + fit {
                self.list.scroll_to(ListOffset {
                    item_ix: first,
                    offset_in_item: px(0.),
                });
                return;
            }
            if first != row {
                self.list.scroll_to_reveal_item(first);
            }
            self.list.scroll_to_reveal_item(row);
        }
    }

    /// Opens the note in the list's row `at`, and brings the row into sight. The keyboard
    /// stays in the list.
    fn go_to_row(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(note) = self
            .visible
            .get(at)
            .and_then(|at| self.library.notes.get(*at))
        else {
            return;
        };
        let note = note.rel.clone();
        self.reveal_row(at);
        window.dispatch_action(Box::new(OpenNote { note }), cx);
    }

    /// The sidebar's rows that can be selected, from the top, with the number of points
    /// from the top of the scrolling part to each.
    fn sidebar_rows(&self, cx: &gpui_kit::App) -> Vec<(Selection, f32)> {
        /// A row and the gap below it.
        const STRIDE: f32 = TREE_ROW + 2.;
        /// A section's heading, with the room above it and the gap below.
        const HEADING: f32 = 39.;
        let shown = layout::get(cx);
        let mut rows = Vec::new();
        let mut top = 0.;
        let mut add = |selection: Selection, top: &mut f32| {
            rows.push((selection, *top));
            *top += STRIDE;
        };
        for selection in [
            Selection::Today,
            Selection::AllNotes,
            Selection::Inbox,
            Selection::Todo,
            Selection::Links(Place::All),
            Selection::Explore,
        ] {
            add(selection, &mut top);
        }
        top += HEADING;
        if self.collections_in_sidebar(cx) {
            if !shown.folders_closed {
                for place in self.collection_places() {
                    add(Selection::Links(place), &mut top);
                }
            }
        } else if !shown.folders_closed {
            let mut folders: Vec<(&Folder, usize)> = Vec::new();
            self.open_folders(&self.library.folders, 0, &mut folders);
            for (folder, _) in folders {
                add(Selection::Folder(folder.rel.clone()), &mut top);
            }
        }
        let searches = &Session::global(cx).settings.searches;
        if !searches.is_empty() && !shown.searches_closed {
            top += HEADING;
            for search in searches {
                add(Selection::Search(search.words.clone()), &mut top);
            }
        }
        if !self.tags.is_empty() && !shown.tags_closed {
            top += HEADING;
            for (_, tag) in self.visible_tags() {
                add(Selection::Tag(tag.key.clone()), &mut top);
            }
        }
        add(Selection::Trash, &mut top);
        rows
    }

    /// The row that is selected. A tag has the same one whether its notes or its links were
    /// asked for.
    fn sidebar_row(&self) -> Selection {
        match self.tag_on_show() {
            Some(key) => Selection::Tag(key.to_owned()),
            None => self.selection.clone(),
        }
    }

    fn step_sidebar(&mut self, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        let rows = self.sidebar_rows(cx);
        let shown = self.sidebar_row();
        let current = rows.iter().position(|(row, _)| *row == shown);
        // A collection along the top of the page has no row of its own.
        let current = current.or_else(|| {
            let links = matches!(self.selection, Selection::Links(_));
            rows.iter()
                .position(|(row, _)| links && *row == Selection::Links(Place::All))
        });
        if let Some(at) = stepped(current, rows.len(), step)
            && current != Some(at)
        {
            let (selection, top) = rows[at].clone();
            self.go_to_sidebar_row(selection, top, window, cx);
        }
    }

    fn go_to_sidebar_row(
        &mut self,
        selection: Selection,
        top: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The Trash is in the foot, which does not scroll.
        if selection != Selection::Trash {
            let height = f32::from(self.tree_scroll.bounds().size.height);
            let mut offset = self.tree_scroll.offset();
            let from = -f32::from(offset.y);
            let to = if top < from {
                top
            } else if top + TREE_ROW > from + height {
                top + TREE_ROW - height
            } else {
                from
            };
            offset.y = px(-to.max(0.));
            self.tree_scroll.set_offset(offset);
        }
        let action: Box<dyn gpui_kit::Action> = match selection {
            Selection::Today => Box::new(ShowToday),
            Selection::AllNotes => Box::new(ShowAllNotes),
            Selection::Inbox => Box::new(ShowInbox),
            Selection::Todo => Box::new(ShowTodo),
            Selection::Explore => Box::new(ShowExplore),
            Selection::Links(place) => Box::new(ShowCollection { place }),
            Selection::Trash => Box::new(ShowTrash),
            Selection::Folder(folder) => Box::new(ShowFolder { folder }),
            Selection::Tag(tag) => Box::new(ShowTag { tag: tag.into() }),
            Selection::Search(words) => Box::new(ShowSearch {
                words: words.into(),
            }),
        };
        window.dispatch_action(action, cx);
    }

    /// `→`: opens a folder or a tag that has others inside it, and otherwise goes on to
    /// the column to the right. `↩` always goes on.
    pub(super) fn open_row_action(
        &mut self,
        action: &OpenRow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.column_with_keyboard(window) {
            Column::Sidebar => {
                if action.unfold
                    && let Some((toggle, false)) = self.selected_branch()
                {
                    window.dispatch_action(toggle, cx);
                } else {
                    self.turn_column(true, window, cx);
                    // The keys need a row to be on.
                    let empty = self.open_row().is_none() && self.selection != Selection::Trash;
                    if empty && self.columns.list.is_focused(window) {
                        self.step_list(Step::First, window, cx);
                    }
                }
            }
            Column::List if self.search.is_some() => self.open_selected_result(true, window, cx),
            Column::List => self.focus_note(&FocusNote, window, cx),
            Column::Sheet => {}
        }
    }

    /// `←`: closes an open folder or tag, then goes to the one it is in; from the list, to
    /// the sidebar.
    pub(super) fn close_row(&mut self, _: &CloseRow, window: &mut Window, cx: &mut Context<Self>) {
        match self.column_with_keyboard(window) {
            Column::Sidebar => {
                if let Some((toggle, true)) = self.selected_branch() {
                    window.dispatch_action(toggle, cx);
                    return;
                }
                let above = match &self.sidebar_row() {
                    Selection::Folder(folder) => folder
                        .parent()
                        .filter(|above| !above.as_os_str().is_empty())
                        .map(|above| Selection::Folder(above.to_owned())),
                    Selection::Links(Place::Collection(folder)) => folder
                        .parent()
                        .filter(|above| self.is_collection(above))
                        .map(|above| Selection::Links(Place::Collection(above.to_owned()))),
                    Selection::Tag(tag) => tag
                        .rsplit_once('/')
                        .map(|(above, _)| Selection::Tag(above.to_owned())),
                    _ => None,
                };
                if let Some(above) = above
                    && let Some((selection, top)) = self
                        .sidebar_rows(cx)
                        .into_iter()
                        .find(|(row, _)| *row == above)
                {
                    self.go_to_sidebar_row(selection, top, window, cx);
                }
            }
            Column::List if layout::get(cx).sidebar => {
                self.focus_sidebar(&FocusSidebar, window, cx);
            }
            Column::List | Column::Sheet => {}
        }
    }

    /// The selected folder or tag if it has others inside it: what opens and closes it,
    /// and whether it is open.
    fn selected_branch(&self) -> Option<(Box<dyn gpui_kit::Action>, bool)> {
        match &self.sidebar_row() {
            Selection::Folder(folder) => {
                let mut folders: Vec<(&Folder, usize)> = Vec::new();
                self.open_folders(&self.library.folders, 0, &mut folders);
                let parent = folders
                    .iter()
                    .any(|(row, _)| row.rel == *folder && !row.children.is_empty());
                parent.then(|| {
                    let toggle = ToggleFolder {
                        folder: folder.clone(),
                    };
                    (
                        Box::new(toggle) as Box<dyn gpui_kit::Action>,
                        self.expanded.contains(folder),
                    )
                })
            }
            Selection::Links(Place::Collection(folder)) => {
                let parent = !self.collection(folder)?.children.is_empty();
                parent.then(|| {
                    let toggle = ToggleFolder {
                        folder: folder.clone(),
                    };
                    (
                        Box::new(toggle) as Box<dyn gpui_kit::Action>,
                        self.expanded.contains(folder),
                    )
                })
            }
            Selection::Tag(key) => {
                let parent = self
                    .tags
                    .iter()
                    .any(|tag| tag.key != *key && russmd_core::tags::is_under(&tag.key, key));
                parent.then(|| {
                    let toggle = ToggleTag {
                        tag: key.clone().into(),
                    };
                    (
                        Box::new(toggle) as Box<dyn gpui_kit::Action>,
                        self.expanded_tags.contains(key),
                    )
                })
            }
            _ => None,
        }
    }

    /// A letter typed with the keyboard in the list goes to the first note whose title
    /// begins with what has been typed.
    pub(super) fn type_to_select(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let held = event.keystroke.modifiers;
        if !self.columns.list.is_focused(window)
            || held.platform
            || held.control
            || held.alt
            || held.function
            || self.search.is_some()
            || self.selection == Selection::Trash
        {
            return;
        }
        let Some(typed) = event
            .keystroke
            .key_char
            .as_deref()
            .filter(|typed| !typed.chars().any(char::is_control))
        else {
            return;
        };
        let now = Instant::now();
        if self
            .columns
            .typed_at
            .is_none_or(|at| now.duration_since(at) > TYPING_PAUSE)
        {
            self.columns.typed.clear();
        }
        // A title does not begin with a space.
        if self.columns.typed.is_empty() && typed.trim().is_empty() {
            return;
        }
        self.columns.typed.push_str(typed);
        self.columns.typed_at = Some(now);
        cx.stop_propagation();
        let titles = self
            .visible
            .iter()
            .filter_map(|at| self.library.notes.get(*at))
            .map(|note| note.title.as_str());
        if let Some(at) = titled(titles, &self.columns.typed)
            && self.open_row() != Some(at)
        {
            self.go_to_row(at, window, cx);
        }
    }
}

/// The ring round what has the keyboard (the design document, section 8).
pub(super) trait Focused: Styled + Sized {
    fn when_focused(self, focused: bool, palette: &Palette) -> Self {
        if focused {
            self.shadow(palette.drop_ring_shadow())
        } else {
            self
        }
    }
}

impl<E: Styled + Sized> Focused for E {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_stays_inside_the_rows() {
        assert_eq!(stepped(None, 0, Step::Next), None);
        assert_eq!(stepped(None, 3, Step::Next), Some(0));
        assert_eq!(stepped(None, 3, Step::Previous), Some(2));
        assert_eq!(stepped(Some(1), 3, Step::Next), Some(2));
        assert_eq!(stepped(Some(2), 3, Step::Next), Some(2));
        assert_eq!(stepped(Some(0), 3, Step::Previous), Some(0));
        assert_eq!(stepped(Some(1), 3, Step::First), Some(0));
        assert_eq!(stepped(Some(1), 3, Step::Last), Some(2));
    }

    #[test]
    fn typing_finds_the_first_title_that_begins_with_it() {
        let titles = ["Kitchen sink", "Ideas", "École", "ideal home"];
        let find = |typed| titled(titles.into_iter(), typed);
        assert_eq!(find("i"), Some(1));
        assert_eq!(find("IDEAL"), Some(3));
        assert_eq!(find("é"), Some(2));
        assert_eq!(find("sink"), None);
    }
}

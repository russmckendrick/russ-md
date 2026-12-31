//! The notes of a folder or with a tag as a board (the plan, section 3.42; the design
//! document, section 7.2.1): on the sheet beside their list, a column for each status that
//! their front matter gives, with the notes as cards. A card is put in another column by
//! dragging it there or from its menu, which changes that one field of the note.
//!
//! The board is the page of its place while no note is open, as the Todo page is of the Todo
//! view. Which notes there are, and their order, are the list's.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, AppContext, Context, Div, Entity, FocusHandle, Focusable, FontWeight,
    InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement, Pixels, Point,
    Render, Role, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Subscription,
    Window,
    component::input::{Escape, Input, InputEvent, InputState},
    div,
    prelude::FluentBuilder,
    px, relative,
};
use russmd_core::filing::Step;
use russmd_core::folders::Folders;
use russmd_core::library::{INBOX_FOLDER, Note};
use russmd_core::lines::Lines;
use russmd_core::note_board::{self as board, Lane, Place, names};
use russmd_core::theme::Status;
use russmd_core::{dates, emoji, front_matter, lang};

use super::todos::board::{CARDS, LEAST, body, columns, frame, heading, page, rest};
use super::todos::card::{AWAY, HeldCard, Hold, presses};
use super::todos::month::span_title;
use super::{DraggedNotes, Selection, SheetState, Workspace, icon, list_header};
use crate::actions::{
    BackToBoard, CancelColumn, CloseFind, CloseNoteInfo, NewColumn, OpenNote, OpenNoteInWindow,
    PutColumn, RemoveColumn, SetNotesStatus, ToggleBoard, ToggleNoteSelected, ToggleWholeLane,
};
use crate::assets::Icon;
use crate::menus::{self, Entry};
use crate::theme::{Palette, SANS};
use crate::{document, shared, tip};

/// The board's part of the window.
#[derive(Default)]
pub(super) struct NoteBoard {
    /// The place that is selected is shown as one.
    on: bool,
    /// Its columns, with their notes as places in the list.
    lanes: Rc<Vec<Lane>>,
    /// Notes that were given a status here, until the notes have been read again.
    given: HashMap<PathBuf, Option<String>>,
    /// The columns that are listed to the end.
    whole: HashSet<Option<String>>,
    /// How wide a card is, where the button went down on one, and the notes that were dragged
    /// last.
    card_width: Rc<Cell<Pixels>>,
    pressed: Rc<Cell<Point<Pixels>>>,
    held: Rc<RefCell<Vec<PathBuf>>>,
    /// How far along it is.
    across: ScrollHandle,
    /// The name of a new column, while it is typed.
    naming: Option<Naming>,
}

struct Naming {
    input: Entity<InputState>,
    /// Where the keyboard was.
    back_to: Option<FocusHandle>,
    _subscription: Subscription,
}

/// A column being dragged by its name to another place.
#[derive(Clone)]
struct DraggedColumn {
    name: String,
}

/// What follows the pointer while it is.
struct HeldColumn {
    name: String,
    width: Pixels,
}

impl Render for HeldColumn {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::global(cx);
        div()
            .w(self.width)
            .px(px(14.))
            .py(px(9.))
            .rounded(px(10.))
            .bg(palette.bg)
            .border_1()
            .border_color(palette.hairline)
            .shadow(palette.overlay_shadow())
            .font_family(SANS)
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(14.))
            .text_color(palette.fg)
            .truncate()
            .child(self.name.clone())
    }
}

impl Workspace {
    // ----- Which place, and whether it is shown as one ---------------------------------------

    /// The place that is selected, if its notes can be a board.
    pub(super) fn board_place(&self) -> Option<Place> {
        match &self.selection {
            Selection::Inbox => Some(Place::Folder(INBOX_FOLDER.into())),
            Selection::Folder(folder) => Some(Place::Folder(folder.clone())),
            Selection::Tag(key) => Some(Place::Tag(key.clone())),
            _ => None,
        }
        .filter(|_| !self.alone)
    }

    /// Whether it is shown as one, if it can be.
    pub(super) fn is_board(&self) -> Option<bool> {
        self.board_place().map(|_| self.board.on)
    }

    /// Whether `esc` goes back to the board as it was: from a note of it, or from notes that
    /// are selected on it.
    pub(super) fn is_over_board(&self) -> bool {
        match self.sheet {
            SheetState::Note => self.board.on,
            SheetState::Board => !self.picked.notes.is_empty(),
            _ => false,
        }
    }

    /// The list has changed, or what is kept of the place: its columns are made again.
    pub(super) fn refresh_board(&mut self, cx: &App) {
        let kept = self.board_place().and_then(|place| {
            let folders = shared::get::<Folders>(cx)?;
            folders.board(&self.root, &place).cloned()
        });
        let kept = kept.unwrap_or_default();
        self.board.on = kept.shown;
        if !kept.shown {
            self.board.lanes = Rc::default();
            self.board.naming = None;
            return;
        }
        let statuses = self.index.statuses();
        let of = |at: &usize| {
            let rel = self.library.notes.get(*at)?.rel.as_path();
            match self.board.given.get(rel) {
                Some(given) => given.as_deref(),
                None => statuses.get(rel).copied(),
            }
        };
        let lanes = board::lanes(&kept.columns, self.visible.iter().map(of));
        self.board.lanes = Rc::new(lanes);
    }

    /// The notes have been read again: what they say is what counts.
    pub(super) fn board_from_index(&mut self, cx: &App) {
        if self.filing.is_settled_with_files() {
            self.board.given.clear();
        }
        self.refresh_board(cx);
    }

    fn keep_board(&mut self, change: impl FnOnce(&mut board::Board), cx: &mut Context<Self>) {
        if let Some(place) = self.board_place() {
            let root = self.root.clone();
            shared::change::<Folders>(cx, |folders| folders.change_board(&root, &place, change));
        }
        self.refresh_board(cx);
        cx.notify();
    }

    // ----- Going there and back --------------------------------------------------------------

    /// Shows the place as a board, or as its list alone. The note that was open is put away
    /// for the board, and comes back when that goes.
    pub(super) fn toggle_board(
        &mut self,
        _: &ToggleBoard,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let on = !self.board.on;
        if self.board_place().is_none() {
            return;
        }
        self.keep_board(|board| board.shown = on, cx);
        if on {
            self.show_board(window, cx);
            return;
        }
        if matches!(self.sheet, SheetState::Board) {
            self.forget_picked();
            self.sheet = self.empty_state();
            let back = self.return_note.take();
            if let Some(note) = back.filter(|note| self.row_of(note).is_some()) {
                self.show_note(note, window, cx);
            }
        }
    }

    /// The board of the place that is selected, on the sheet. What was open is saved and put
    /// away first.
    pub(super) fn show_board(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open.is_some() {
            self.return_note.clone_from(&self.open);
        }
        self.day = None;
        self.going_to = None;
        self.forget_picked();
        if self.open.is_some() {
            self.close_note(window, cx);
        }
        self.sheet = SheetState::Board;
        // The keyboard was in the note that has gone.
        if !self.columns.sidebar.is_focused(window) && !self.columns.list.is_focused(window) {
            self.focus.focus(window, cx);
        }
        cx.notify();
    }

    /// `esc` on a note of the place. What is open over the note goes first, one thing at a
    /// time.
    pub(super) fn back_to_board(
        &mut self,
        _: &BackToBoard,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.info_is_open() {
            self.close_note_info(&CloseNoteInfo, window, cx);
        } else if self.find.is_some() {
            self.close_find(&CloseFind, window, cx);
        } else if matches!(self.sheet, SheetState::Board) {
            self.forget_picked();
            cx.notify();
        } else {
            self.show_board(window, cx);
        }
    }

    // ----- What notes say ----------------------------------------------------------------------

    /// What a note says its status is, or was just given.
    fn status_of(&self, note: &Path) -> Option<String> {
        match self.board.given.get(note) {
            Some(given) => given.clone(),
            None => self.index.status(note).map(str::to_owned),
        }
    }

    /// Gives notes a status, or takes it away. It is one step to undo.
    pub(super) fn set_notes_status(
        &mut self,
        action: &SetNotesStatus,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let to = action.to.clone();
        let key = |status: Option<&str>| status.map(board::key);
        let mut notes = action.notes.clone();
        notes.retain(|note| key(self.status_of(note).as_deref()) != key(to.as_deref()));
        if notes.is_empty() {
            return;
        }
        // A column that its last note leaves is still there.
        let columns = names(&self.board.lanes);
        if self.board.on {
            self.keep_board(|board| board.columns = columns, cx);
        }
        let open = self.doc.as_ref().map(|doc| doc.place.key().to_path_buf());
        if let Some(at) = notes
            .iter()
            .position(|note| Some(note) == open.as_ref() && self.open.as_ref() == Some(note))
        {
            notes.remove(at);
            let before = self.editor.read(cx).value().to_string();
            match front_matter::with_status(&before, to.as_deref()) {
                Ok(Some(after)) => {
                    let name = lang::todos::change_status();
                    self.change_in_editor(name, &before, &after, window, cx);
                }
                Ok(None) => {}
                Err(front_matter::NotExactly) => {
                    self.status_was_not_changed(
                        lang::board::its_front_matter_cannot_be_changed().into(),
                        cx,
                    );
                }
            }
        }
        if !notes.is_empty() {
            for note in &notes {
                self.board.given.insert(note.clone(), to.clone());
            }
            self.refresh_board(cx);
            self.write_statuses(notes, to, window, cx);
        }
        cx.notify();
    }

    fn write_statuses(
        &mut self,
        notes: Vec<PathBuf>,
        to: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let written = document::set_statuses(self.root.clone(), notes, to, cx);
        self.filing.changing();
        cx.spawn_in(window, async move |this, cx| {
            let done = written.recv().await.unwrap_or_default();
            let _ = this.update_in(cx, |this, _, cx| {
                this.filing.changed();
                let mut changed: Vec<(PathBuf, Lines)> = Vec::new();
                let mut problem = None;
                for (note, done) in done {
                    match done {
                        Ok(lines) => changed.extend(lines.map(|lines| (note, lines))),
                        Err(why) => {
                            this.board.given.remove(&note);
                            problem = Some(why);
                        }
                    }
                }
                if !changed.is_empty() {
                    let name = lang::todos::change_status();
                    this.changed_lines(Step::of_notes(name, changed));
                }
                if let Some(problem) = problem {
                    this.status_was_not_changed(problem, cx);
                }
                this.refresh_board(cx);
                this.disk_changed();
                cx.notify();
            });
        })
        .detach();
    }

    fn status_was_not_changed(&mut self, why: SharedString, cx: &mut Context<Self>) {
        let title = lang::board::the_status_could_not_be_changed();
        self.call_out(Status::Error, title, why, None, cx);
    }

    /// The columns that notes can be put in, for their menu while the board is on.
    pub(super) fn status_menu(&self, notes: &[PathBuf]) -> Option<Entry> {
        if !self.board.on || !notes.iter().all(|note| self.row_of(note).is_some()) {
            return None;
        }
        let now: Vec<Option<String>> = notes.iter().map(|note| self.status_of(note)).collect();
        let entries = self.board.lanes.iter().map(|lane| {
            let on = now.iter().all(|status| lane.is_of(status.as_deref()));
            let action = SetNotesStatus {
                notes: notes.to_vec(),
                to: lane.status.clone(),
            };
            Entry::ticked(lane.name().to_owned(), on, action)
        });
        Some(Entry::submenu(lang::todos::status(), entries.collect()))
    }

    // ----- The columns -------------------------------------------------------------------------

    /// A field for the name of a new column, after the others. Return or leaving the field
    /// makes it, and Escape does not.
    pub(super) fn new_column(
        &mut self,
        _: &NewColumn,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.board.on {
            return;
        }
        if !matches!(self.sheet, SheetState::Board) {
            self.show_board(window, cx);
        }
        let back_to = window.focused(cx);
        let input =
            cx.new(|cx| InputState::new(window, cx).placeholder(lang::board::name_of_the_column()));
        input.update(cx, |input, cx| input.focus(window, cx));
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } | InputEvent::Blur => this.take_column(window, cx),
                InputEvent::Change | InputEvent::Focus => {}
            },
        );
        self.board.naming = Some(Naming {
            input,
            back_to,
            _subscription: subscription,
        });
        // It is after the last of the columns, which may be out of sight.
        self.board.across.scroll_to_item(self.board.lanes.len());
        cx.notify();
    }

    pub(super) fn cancel_column(
        &mut self,
        _: &CancelColumn,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(naming) = self.board.naming.take() {
            self.focus_after_column(&naming, window, cx);
            cx.notify();
        }
    }

    fn focus_after_column(&self, naming: &Naming, window: &mut Window, cx: &mut Context<Self>) {
        if naming.input.focus_handle(cx).is_focused(window) {
            naming
                .back_to
                .as_ref()
                .unwrap_or(&self.focus)
                .focus(window, cx);
        }
    }

    fn take_column(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(naming) = self.board.naming.take() else {
            return;
        };
        self.focus_after_column(&naming, window, cx);
        let typed = naming.input.read(cx).value().to_string();
        let mut columns = names(&self.board.lanes);
        if let Some(name) = board::named(&typed)
            && !columns
                .iter()
                .any(|known| board::key(known) == board::key(&name))
        {
            columns.push(name);
            self.keep_board(|board| board.columns = columns, cx);
            self.board.across.scroll_to_item(self.board.lanes.len());
        }
        cx.notify();
    }

    pub(super) fn put_column(
        &mut self,
        action: &PutColumn,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let columns = names(&self.board.lanes);
        if let Some(columns) = board::moved(&columns, &action.name, action.to) {
            self.keep_board(|board| board.columns = columns, cx);
        }
    }

    /// Takes away a column with no notes in it.
    pub(super) fn remove_column(
        &mut self,
        action: &RemoveColumn,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let lanes = self.board.lanes.clone();
        let gone = |lane: &&Lane| lane.is_of(Some(&action.name)) && lane.notes.is_empty();
        if lanes.iter().any(|lane| gone(&lane)) {
            let mut columns = names(&lanes);
            columns.retain(|name| board::key(name) != board::key(&action.name));
            self.keep_board(|board| board.columns = columns, cx);
        }
    }

    pub(super) fn toggle_whole_lane(
        &mut self,
        action: &ToggleWholeLane,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.board.whole.remove(&action.status) {
            self.board.whole.insert(action.status.clone());
        }
        cx.notify();
    }

    // ----- Drawing -----------------------------------------------------------------------------

    /// How many notes are on the board, for the header.
    pub(super) fn board_summary(&self) -> String {
        lang::common::notes(self.visible.len())
    }

    /// The button over the list that shows its notes as a board, and stops.
    pub(super) fn render_board_button(&self, palette: &Palette) -> Option<AnyElement> {
        let on = self.is_board()?;
        // It is another button once it is pressed, as the eye beside it is.
        let (id, label) = if on {
            ("show-as-list", lang::board::show_notes_as_a_list())
        } else {
            ("show-as-board", lang::board::show_notes_as_a_board())
        };
        let tint = palette.selection;
        let button = list_header::button(id, label, Icon::Board, palette)
            .when(on, |button| button.bg(tint))
            .tooltip(tip::plain(label))
            .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleBoard), cx));
        Some(button.into_any_element())
    }

    pub(super) fn render_note_board(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let lanes = self.board.lanes.clone();
        let count = lanes.len();
        let mut all: Vec<AnyElement> = lanes
            .iter()
            .enumerate()
            .map(|(at, lane)| self.render_note_lane((at, count), lane, palette, cx))
            .collect();
        all.push(self.render_new_column(palette));
        page("note-board")
            .child(span_title(self.list_name().to_string(), palette))
            .child(columns(all, &self.board.across))
            .into_any_element()
    }

    /// A column: its name, how many are in it, and their cards. All but the first can be
    /// dragged by their names to another place.
    fn render_note_lane(
        &self,
        (at, count): (usize, usize),
        lane: &Lane,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let whole = self.board.whole.contains(&lane.status);
        let shown = if whole { usize::MAX } else { CARDS };
        let cards: Vec<AnyElement> = lane
            .notes
            .iter()
            .take(shown)
            .enumerate()
            .filter_map(|(number, place)| {
                self.render_note_card(at * 10_000 + number, *place, palette, cx)
            })
            .collect();
        let toggle = ToggleWholeLane {
            status: lane.status.clone(),
        };
        let more = rest(at, lane.notes.len(), whole, palette, toggle);
        let said = lang::board::said_column(lane.name(), lang::common::notes(lane.notes.len()));
        let (tint, ring) = (palette.selection, palette.drop_ring_shadow());
        let to = lane.status.clone();
        let mut head = heading(lane.name().to_owned(), lane.notes.len(), palette).id(("head", at));
        if let Some(name) = &lane.status {
            let empty = lane.notes.is_empty();
            let menu = column_menu(name, at, count, empty);
            let width = self.board.card_width.clone();
            head = head
                .role(Role::Button)
                .aria_label(SharedString::from(name.clone()))
                .cursor_grab()
                .on_drag(
                    DraggedColumn { name: name.clone() },
                    move |dragged, _, _, cx| {
                        let (name, width) = (dragged.name.clone(), width.get());
                        cx.new(|_| HeldColumn { name, width })
                    },
                )
                .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                    menus::show(menu(), event.position, window, cx);
                })
                .when(empty, |head| head.child(remove_button(at, name, palette)));
        }
        let edge = palette.drop_ring_shadow();
        frame(at, &self.board.card_width, palette)
            .aria_label(SharedString::from(said))
            .aria_description(lang::board::moves_a_note_here())
            .drag_over::<DraggedNotes>(move |style, _, _, _| style.bg(tint).shadow(ring.clone()))
            .on_drop(move |dragged: &DraggedNotes, window, cx| {
                let action = SetNotesStatus {
                    notes: dragged.notes.clone(),
                    to: to.clone(),
                };
                window.dispatch_action(Box::new(action), cx);
            })
            .drag_over::<DraggedColumn>(move |style, _, _, _| style.shadow(edge.clone()))
            .on_drop(move |dragged: &DraggedColumn, window, cx| {
                let action = PutColumn {
                    name: dragged.name.clone(),
                    // The first is always that of the notes with no status.
                    to: at.saturating_sub(1),
                };
                window.dispatch_action(Box::new(action), cx);
            })
            .child(head)
            .child(body(at, cards, lang::board::no_notes(), more, palette))
            .into_any_element()
    }

    /// What adds a column, after the last: a button, and then a field for its name.
    fn render_new_column(&self, palette: &Palette) -> AnyElement {
        let place = div().flex_none().w(px(LEAST)).pt(px(4.));
        if let Some(naming) = &self.board.naming {
            let field = Input::new(&naming.input)
                .aria_label(lang::board::name_of_the_column())
                .appearance(false)
                .bordered(false)
                .px_0()
                .py_0()
                .h(px(20.))
                .font_family(SANS)
                .text_size(px(14.));
            return place
                .child(
                    div()
                        .px(px(12.))
                        .py(px(8.))
                        .rounded(px(10.))
                        .bg(palette.bg)
                        .shadow(palette.drop_ring_shadow())
                        .on_action(|_: &Escape, window, cx| {
                            window.dispatch_action(Box::new(CancelColumn), cx);
                        })
                        .child(field),
                )
                .into_any_element();
        }
        let (hover, pressed) = (palette.hover, palette.pressed);
        place
            .child(
                div()
                    .id("new-column")
                    .role(Role::Button)
                    .aria_label(lang::board::new_column())
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .px(px(12.))
                    .py(px(7.))
                    .rounded(px(10.))
                    .text_size(px(13.))
                    .text_color(palette.secondary)
                    .hover(move |style| style.bg(hover))
                    .active(move |style| style.bg(pressed))
                    .child(icon(Icon::Plus, 13., palette.secondary))
                    .child(lang::board::new_column())
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(NewColumn), cx)),
            )
            .into_any_element()
    }

    /// One note, as a card. What a click, a drag and its menu do are what they do in the list.
    fn render_note_card(
        &self,
        id: usize,
        at: usize,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let note = self
            .visible
            .get(at)
            .and_then(|at| self.library.notes.get(*at))?;
        let rel = note.rel.clone();
        let date = self.listed_date(note, cx);
        let picked = self.picked.notes.contains(&rel);
        let dragged = self.selected_with(&rel);
        let away = cx.has_active_drag() && self.board.held.borrow().contains(&rel);
        let title: SharedString = match dragged.len() {
            0 | 1 => emoji::shown(&note.title).into_owned().into(),
            several => lang::notes::notes(several).into(),
        };
        let folder = self.folder_on_card(&rel);
        let card = card_of(note, folder.clone(), &date, palette)
            .id(("note-card", id))
            .role(Role::Button)
            .aria_label(emoji::shown(&note.title).into_owned())
            .aria_description(date.clone())
            .aria_selected(picked)
            .when(picked, |card| card.bg(palette.selected_note))
            .when(away, |card| card.opacity(AWAY))
            .on_mouse_down(MouseButton::Left, presses(self.board.pressed.clone()))
            .on_drag(
                DraggedNotes {
                    notes: dragged,
                    title,
                },
                {
                    let (note, held) = (note.clone(), self.board.held.clone());
                    let (width, pressed) =
                        (self.board.card_width.clone(), self.board.pressed.clone());
                    move |dragged, picked_up, window, cx| {
                        held.replace(dragged.notes.clone());
                        let mut note = note.clone();
                        let (mut folder, mut date) = (folder.clone(), date.clone());
                        // Several are only so many notes.
                        if dragged.notes.len() > 1 {
                            note.title = dragged.title.to_string();
                            note.snippet.clear();
                            date.clear();
                            folder = None;
                        }
                        let draw =
                            move |palette: &Palette| card_of(&note, folder.clone(), &date, palette);
                        let at = (pressed.get(), picked_up);
                        let card = HeldCard::new(
                            Some(Box::new(draw)),
                            width.get(),
                            Hold::There,
                            at,
                            window,
                        );
                        cx.new(|_| card)
                    }
                },
            )
            .on_mouse_down(MouseButton::Right, {
                let note = rel.clone();
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    let notes = this.selected_with(&note);
                    menus::show(this.note_menu(&notes, cx), event.position, window, cx);
                })
            })
            .on_click(move |event, window, cx| {
                let note = rel.clone();
                let action: Box<dyn gpui_kit::Action> = if event.click_count() == 2 {
                    Box::new(OpenNoteInWindow { note })
                } else if event.modifiers().platform {
                    Box::new(ToggleNoteSelected { note })
                } else {
                    Box::new(OpenNote { note })
                };
                window.dispatch_action(action, cx);
            });
        Some(div().flex_none().pb(px(8.)).child(card).into_any_element())
    }

    /// The folder that a note on the board is in, where that is not the board's own.
    fn folder_on_card(&self, note: &Path) -> Option<SharedString> {
        let folder = note
            .parent()
            .filter(|folder| !folder.as_os_str().is_empty())?;
        let own = matches!(self.board_place(), Some(Place::Folder(own)) if own == folder);
        (!own).then(|| list_header::folder_name(folder))
    }
}

/// The menu of a column, which is the way to its place without a drag.
fn column_menu(
    name: &str,
    at: usize,
    count: usize,
    empty: bool,
) -> impl Fn() -> Vec<Entry> + use<> {
    let name = name.to_owned();
    move || {
        let put = |to: usize| PutColumn {
            name: name.clone(),
            to,
        };
        let item = |label, can: bool, action: PutColumn| match can {
            true => Entry::item(label, action),
            false => Entry::disabled(label, action),
        };
        let remove = RemoveColumn { name: name.clone() };
        vec![
            // The first of these is after the column of the notes with no status.
            item(
                lang::board::move_column_left(),
                at > 1,
                put(at.saturating_sub(2)),
            ),
            item(lang::board::move_column_right(), at + 1 < count, put(at)),
            Entry::Separator,
            match empty {
                true => Entry::item(lang::board::remove_column(), remove),
                false => Entry::disabled(lang::board::remove_column(), remove),
            },
        ]
    }
}

/// The button that takes an empty column away.
fn remove_button(at: usize, name: &str, palette: &Palette) -> impl IntoElement + use<> {
    let hover = palette.hover;
    let action = RemoveColumn {
        name: name.to_owned(),
    };
    div()
        .id(("remove-column", at))
        .role(Role::Button)
        .aria_label(lang::board::remove_column())
        .ml_auto()
        .mr(px(-6.))
        .my(px(-2.))
        .size(px(20.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .hover(move |style| style.bg(hover))
        .child(icon(Icon::Close, 10., palette.muted))
        .tooltip(tip::plain(lang::board::remove_column()))
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            window.dispatch_action(Box::new(action.clone()), cx);
        })
}

/// The card of a note: its title, how it begins, and under them its folder and its date.
fn card_of(note: &Note, folder: Option<SharedString>, date: &str, palette: &Palette) -> Div {
    let begins = (!note.blank && !note.snippet.is_empty()).then(|| {
        div()
            .mt(px(2.))
            .line_clamp(2)
            .text_ellipsis()
            .text_size(px(12.))
            .line_height(relative(1.45))
            .text_color(palette.secondary)
            .child(note.snippet.clone())
    });
    div()
        .flex_none()
        .flex()
        .flex_col()
        .px(px(12.))
        .pt(px(9.))
        .pb(px(8.))
        .rounded(px(8.))
        .border_1()
        .border_color(palette.hairline)
        .bg(palette.bg)
        .child(
            div()
                .line_clamp(2)
                .text_ellipsis()
                .text_size(px(13.5))
                .line_height(relative(1.35))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.fg)
                .child(emoji::shown(&note.title).into_owned()),
        )
        .children(begins)
        .when(folder.is_some() || !date.is_empty(), |card| {
            card.child(
                div()
                    .mt(px(6.))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .text_size(px(11.))
                    .text_color(palette.muted)
                    .children(folder.map(|folder| {
                        div()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .child(icon(Icon::Folder, 12., palette.muted))
                            .child(div().min_w_0().truncate().child(folder))
                    }))
                    .child(div().ml_auto().flex_none().child(date.to_owned())),
            )
        })
}

impl Workspace {
    /// The date that a note has in the list, which is the one the list is in order of, where
    /// that is a date.
    pub(super) fn listed_date(&self, note: &Note, cx: &App) -> String {
        dates::local(self.order(cx).date_of(note))
            .map(|when| dates::relative_label(when, self.today))
            .unwrap_or_default()
    }
}

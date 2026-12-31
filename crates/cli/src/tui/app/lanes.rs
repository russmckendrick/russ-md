//! The todos as a board (the plan, section 3.14; the design document, section 7.24): a column
//! for each status, from To do to Done, with the todos in it as cards. It has the page to
//! itself, as the calendar of them does.
//!
//! A diagram that is drawn has the name of a board here too, so the parts of this one are
//! lanes.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::{Position, Rect};
use russmd_core::board::{self, Column as Status};
use russmd_core::repeat::Followed;
use russmd_core::settings::TodoView;
use russmd_core::todo::{self, Group, Item};
use russmd_core::todo_scope::{self, TodoScope};
use russmd_core::{emoji, lang, tags};

use super::commands::{Command, Thing};
use super::picking::{Choice, For, Offer, Picker};
use super::{App, Ask, Column, Place, Spot};
use crate::notes::Setting;

/// How far a page of cards is.
const PAGE: isize = 8;

/// A todo on the board.
#[derive(Clone, Debug)]
pub struct Card {
    pub rel: PathBuf,
    pub item: Item,
    /// The title of its note.
    pub from: String,
}

/// A column of it.
#[derive(Clone, Debug)]
pub struct Lane {
    pub column: Status,
    pub name: String,
    /// How many are in it, shown or not.
    pub count: usize,
    pub cards: Vec<Card>,
}

/// What the board is made from. It is made again when any of it has changed.
#[derive(Clone, Debug, PartialEq)]
struct Key {
    scan: u64,
    scope: TodoScope,
    columns: Vec<String>,
    with_done: bool,
    just_ticked: usize,
}

struct Made {
    key: Key,
    /// The todos as the notes have them, with any change made here since.
    groups: Vec<Group>,
    lanes: Rc<Vec<Lane>>,
}

/// How the board was left.
#[derive(Default)]
pub struct Lanes {
    /// The column that the keys are at, and the card in it.
    lane: usize,
    card: usize,
    /// The first column that is drawn, and the first card of each.
    pub first: usize,
    pub tops: Vec<usize>,
    /// It has been scrolled away from the keys.
    pub loose: bool,
    /// The todo that is being added is not one of those that the page shows.
    pub(super) unlisted: bool,
    /// Those that were put in Done and were not ticked where they were.
    put: Vec<(PathBuf, String)>,
    /// The todo that the keys are to be at once the board has been made again.
    follow: Option<(PathBuf, String)>,
    made: Option<Made>,
    /// The card that is being dragged, and the column it is over.
    held: Option<Held>,
    pub over: Option<usize>,
}

/// A card that has been pressed on, which may be dragged from there.
#[derive(Clone, Copy)]
struct Held {
    lane: usize,
    card: usize,
    /// How far into it that was, and where the pointer has got to once it has moved.
    grip: (u16, u16),
    at: Option<Position>,
    /// The keys were at it, so that its note opens if it is let go where it is.
    opens: bool,
}

impl App {
    // ----- Which is on show ------------------------------------------------------------------

    /// How the Todo page is shown, if that is where this is.
    pub fn todo_view(&self) -> Option<TodoView> {
        (self.place == Place::Todo).then(|| self.settings.todo_view())
    }

    /// Whether the board is on the page.
    pub fn is_on_board(&self) -> bool {
        self.todo_view() == Some(TodoView::Board)
            && self.found.is_some()
            && self.shown.is_none()
            && !self.has_selected()
    }

    /// Whether it has the keyboard.
    pub fn lanes_have_keys(&self) -> bool {
        self.is_on_board() && self.column == Column::Note
    }

    /// Which todos the page shows: those in a folder or with a tag, or all of them.
    pub fn todo_scope(&self) -> TodoScope {
        let scope = self.settings.todo_scope();
        match &self.found {
            Some(found) => scope.in_use(&found.library, &found.index),
            None => scope,
        }
    }

    /// What that is called.
    pub fn todo_scope_name(&self) -> String {
        match &self.found {
            Some(found) => self.todo_scope().name(&found.index),
            None => TodoScope::All.name(&russmd_core::index::Index::default()),
        }
    }

    /// The todos that the page shows.
    pub(super) fn todos_in_scope(&self) -> Vec<Group> {
        let groups = self.groups();
        match (&self.found, self.todo_scope()) {
            (None, _) | (_, TodoScope::All) => groups,
            (Some(found), scope) => scope.of(&groups, &found.index),
        }
    }

    /// What is on the board.
    pub fn board_page(&mut self) -> Rc<Vec<Lane>> {
        let key = Key {
            scan: self.scan,
            scope: self.todo_scope(),
            columns: self.settings.board_columns.clone(),
            with_done: self.show_done,
            just_ticked: self.just_ticked.len(),
        };
        if let Some(made) = self.lanes.made.as_ref().filter(|made| made.key == key) {
            return made.lanes.clone();
        }
        // The keys stay with the todo that they are at, wherever it is now.
        let at = self.card_at_keys().map(|card| (card.rel, card.item.text));
        let follow = self.lanes.follow.take().or(at);
        let made = self.lanes.made.take();
        let groups = match made {
            Some(made) if made.key.scan == key.scan && made.key.scope == key.scope => made.groups,
            _ => self.todos_in_scope(),
        };
        let lanes = Rc::new(self.lanes_of(&groups));
        if let Some((rel, text)) = follow {
            let found = lanes.iter().enumerate().find_map(|(lane, of)| {
                let mut cards = of.cards.iter();
                let card = cards.position(|card| card.rel == rel && card.item.text == text)?;
                Some((lane, card))
            });
            if let Some(at) = found {
                (self.lanes.lane, self.lanes.card) = at;
            }
        }
        self.lanes.made = Some(Made {
            key,
            groups,
            lanes: lanes.clone(),
        });
        lanes
    }

    fn lanes_of(&self, groups: &[Group]) -> Vec<Lane> {
        let columns = self.settings.board_columns();
        let among = |list: &[(PathBuf, String)], group: &Group, item: &Item| {
            let mut list = list.iter();
            list.any(|(rel, text)| *rel == group.rel && *text == item.text)
        };
        // One that has just been ticked stays where it is until the page is left.
        let lanes = board::board(groups, &columns, |group, item| {
            if !item.done || !among(&self.just_ticked, group, item) {
                (self.show_done || !item.done).then(|| Status::of(item))
            } else if among(&self.lanes.put, group, item) {
                Some(Status::Done)
            } else {
                Some(Status::while_open(item))
            }
        });
        let done = groups.iter().flat_map(|group| &group.items);
        let done = done.filter(|item| item.done).count();
        lanes
            .into_iter()
            .map(|lane| Lane {
                count: if lane.column == Status::Done && !self.show_done {
                    done
                } else {
                    lane.items.len()
                },
                cards: lane
                    .items
                    .iter()
                    .filter_map(|(group, item)| {
                        let group = groups.get(*group)?;
                        Some(Card {
                            rel: group.rel.clone(),
                            item: group.items.get(*item)?.clone(),
                            from: emoji::shown(&group.title).into_owned(),
                        })
                    })
                    .collect(),
                column: lane.column,
                name: lane.name,
            })
            .collect()
    }

    /// Where the keys are: a column of the board, and a card in it unless it is empty.
    pub fn at_on_board(&self, lanes: &[Lane]) -> (usize, Option<usize>) {
        let lane = self.lanes.lane.min(lanes.len().saturating_sub(1));
        let last = lanes
            .get(lane)
            .and_then(|lane| lane.cards.len().checked_sub(1));
        (lane, last.map(|last| self.lanes.card.min(last)))
    }

    /// The card that the keys are at.
    pub(super) fn card_at_keys(&self) -> Option<Card> {
        let lanes = &self.lanes.made.as_ref()?.lanes;
        let (lane, card) = self.at_on_board(lanes);
        lanes.get(lane)?.cards.get(card?).cloned()
    }

    fn put_on_card(&mut self, lane: usize, card: usize) {
        (self.lanes.lane, self.lanes.card, self.lanes.loose) = (lane, card, false);
    }

    // ----- Changing one ----------------------------------------------------------------------

    /// Ticks the one that the keys are at, or clears it. It stays in its column until the page
    /// is left.
    pub(super) fn tick_on_board(&mut self) -> Option<Ask> {
        let Card { rel, item, .. } = self.card_at_keys()?;
        let (done, today) = (!item.done, self.today);
        let key = (rel.clone(), item.text.clone());
        self.lanes.put.retain(|put| *put != key);
        self.just_ticked.push(key);
        self.change_on_board(&rel, &item, |group, place| group.tick(place, done, today));
        Some(Ask::Tick { rel, item, done })
    }

    /// Puts the todo that is chosen in another column, from any way that the page is shown.
    pub(super) fn put_in_column(&mut self, to: Status) -> Option<Ask> {
        let (rel, item) = match self.column {
            Column::Note if !self.is_on_board() && self.calendar_kind().is_none() => {
                self.chosen_box()?
            }
            _ => self.chosen_todo()?,
        };
        self.move_todo(rel, item, to)
    }

    fn move_todo(&mut self, rel: PathBuf, item: Item, to: Status) -> Option<Ask> {
        if Status::of(&item) == to {
            return None;
        }
        let today = self.today;
        let now = todo::in_column(&item.text, &to).unwrap_or_else(|| item.text.clone());
        let key = (rel.clone(), now.clone());
        self.lanes.put.retain(|put| *put != key);
        if to == Status::Done {
            self.lanes.put.push(key.clone());
            self.just_ticked.push(key.clone());
        }
        self.lanes.follow = Some(key);
        self.change_on_board(&rel, &item, |group, place| group.move_to(place, &to, today));
        // The list shows it at once too.
        for row in &mut self.rows {
            if let super::Row::Item {
                rel: note,
                item: listed,
            } = row
                && *note == rel
                && listed.line == item.line
            {
                *listed = Item::saying(item.line, to == Status::Done, now.clone());
            }
        }
        Some(Ask::Move { rel, item, to })
    }

    /// Changes one in what the board was made from, so that it is shown at once. The scan
    /// after the write says how it really is.
    fn change_on_board(
        &mut self,
        rel: &Path,
        item: &Item,
        change: impl FnOnce(&mut Group, usize) -> Option<Followed>,
    ) {
        let Some(made) = &mut self.lanes.made else {
            return;
        };
        let mut groups = made.groups.iter_mut().filter(|group| group.rel == rel);
        let found = groups.find_map(|group| {
            let mut items = group.items.iter();
            let place = items.position(|on| on.line == item.line && on.text == item.text)?;
            Some((group, place))
        });
        if let Some((group, place)) = found {
            change(group, place);
        }
        // It is made again from these.
        made.key.just_ticked = usize::MAX;
    }

    /// Offers the columns that the chosen todo can be put in.
    pub(super) fn offer_columns(&mut self) {
        let Some((_, item)) = self.chosen_todo() else {
            return;
        };
        let columns = self.settings.board_columns();
        let now = Status::of(&item);
        let offers = columns.for_item(&item).into_iter().map(|to| {
            let on = to == now;
            Offer::new(columns.name(&to), "", Choice::Do(Command::PutIn(to))).ticked(on)
        });
        let what = For::Menu {
            all: offers.collect(),
            on: None,
        };
        let title = lang::todos::status().to_owned();
        self.picker = Some(Picker::new(title, what, self.today));
    }

    // ----- Which todos are shown -------------------------------------------------------------

    /// Offers the folders and the tags that have todos, with the one in force ticked.
    pub(super) fn offer_todo_scopes(&mut self) {
        if self.place != Place::Todo {
            self.go(Place::Todo, Column::List);
        }
        let now = self.todo_scope();
        let Some(found) = &self.found else {
            return;
        };
        let choices = todo_scope::choices(&self.groups(), &found.library, &found.index, &now);
        let one = |name: String, scope: TodoScope| {
            let on = scope == now;
            Offer::new(name, "", Choice::Do(Command::ShowTodosIn(scope))).ticked(on)
        };
        let mut all = vec![one(
            lang::todos::all_todos_item().to_owned(),
            TodoScope::All,
        )];
        for folder in choices.folders {
            let scope = TodoScope::Folder(folder);
            all.push(one(scope.name(&found.index), scope));
        }
        for tag in choices.tags {
            all.push(one(format!("#{tag}"), TodoScope::Tag(tags::key(&tag))));
        }
        let title = lang::todos::filter_todos().to_owned();
        self.picker = Some(Picker::new(title, For::Menu { all, on: None }, self.today));
    }

    pub(super) fn show_todos_in(&mut self, scope: TodoScope) -> Option<Ask> {
        let ask = self.set(Setting::TodosShown(scope));
        self.go(Place::Todo, Column::List);
        self.list_todos();
        self.row = 0;
        self.settle_row(true);
        ask
    }

    /// Whether a todo that is added now would not be listed, since only some of them are.
    pub fn hides_a_new_todo(&self, text: &str) -> bool {
        let day = self.rel_of_day(self.today);
        let scope = self.todo_scope();
        let Some(found) = self.found.as_ref().filter(|_| self.place == Place::Todo) else {
            return false;
        };
        let mut items = todo::items(text).into_iter();
        items.any(|item| !scope.has(&day, &item, &found.index))
    }

    // ----- What the keys do ------------------------------------------------------------------

    pub(super) fn lanes_key(&mut self, key: KeyEvent) -> Option<Option<Ask>> {
        // It is a key of the list and the calendar as well.
        if key.code == KeyCode::Char('f') && self.place == Place::Todo && self.shown_alone_is_todo()
        {
            self.offer_todo_scopes();
            return Some(None);
        }
        if !self.lanes_have_keys() {
            return None;
        }
        let lanes = self.board_page();
        let (lane, card) = self.at_on_board(&lanes);
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        self.lanes.loose = false;
        match key.code {
            KeyCode::Left if shift => return Some(self.move_along(&lanes, lane, -1)),
            KeyCode::Right if shift => return Some(self.move_along(&lanes, lane, 1)),
            KeyCode::Char('<') => return Some(self.move_along(&lanes, lane, -1)),
            KeyCode::Char('>') => return Some(self.move_along(&lanes, lane, 1)),
            // The sidebar is past the first of them, as on a calendar.
            KeyCode::Left | KeyCode::Char('h') if lane == 0 => self.turn(2),
            KeyCode::Left | KeyCode::Char('h') => self.put_on_card(lane - 1, card.unwrap_or(0)),
            KeyCode::Right | KeyCode::Char('l') if lane + 1 < lanes.len() => {
                self.put_on_card(lane + 1, card.unwrap_or(0));
            }
            KeyCode::Right | KeyCode::Char('l') => {}
            KeyCode::Up | KeyCode::Char('k') => self.step_on_board(&lanes, -1),
            KeyCode::Down | KeyCode::Char('j') => self.step_on_board(&lanes, 1),
            KeyCode::PageUp => self.step_on_board(&lanes, -PAGE),
            KeyCode::PageDown => self.step_on_board(&lanes, PAGE),
            KeyCode::Home | KeyCode::Char('g') => self.put_on_card(lane, 0),
            KeyCode::End | KeyCode::Char('G') => self.put_on_card(lane, usize::MAX),
            KeyCode::Tab => self.next_card(&lanes, true),
            KeyCode::BackTab => self.next_card(&lanes, false),
            KeyCode::Char('c') => self.toggle_done(),
            KeyCode::Char(' ' | 'x') => return Some(self.tick_on_board()),
            KeyCode::Enter => self.open_card(),
            KeyCode::Esc | KeyCode::Backspace => {}
            _ => return None,
        }
        Some(None)
    }

    /// Whether what is on the Todo page is the todos, and not a note that was opened there.
    fn shown_alone_is_todo(&self) -> bool {
        self.column == Column::List || self.lanes_have_keys() || self.calendar_has_keys().is_some()
    }

    fn step_on_board(&mut self, lanes: &[Lane], by: isize) {
        let (lane, card) = self.at_on_board(lanes);
        if let Some(card) = card {
            let last = lanes[lane].cards.len() - 1;
            self.put_on_card(lane, card.saturating_add_signed(by).min(last));
        }
    }

    /// Goes to the next card, in the next column after the last, and past them all to the next
    /// column of the window.
    fn next_card(&mut self, lanes: &[Lane], on: bool) {
        let cards = |(nth, lane): (usize, &Lane)| {
            (0..lane.cards.len())
                .map(move |card| (nth, card))
                .collect::<Vec<_>>()
        };
        let all: Vec<(usize, usize)> = lanes.iter().enumerate().flat_map(cards).collect();
        let (lane, card) = self.at_on_board(lanes);
        let now = (lane, card.unwrap_or(0));
        let next = if on {
            all.iter().find(|at| **at > now)
        } else {
            all.iter().rfind(|at| **at < now)
        };
        match next {
            Some((lane, card)) => self.put_on_card(*lane, *card),
            None => self.turn(if on { 1 } else { 2 }),
        }
    }

    /// Puts the todo that the keys are at in the column before or after.
    fn move_along(&mut self, lanes: &[Lane], lane: usize, by: isize) -> Option<Ask> {
        let to = lanes.get(lane.checked_add_signed(by)?)?.column.clone();
        let Card { rel, item, .. } = self.card_at_keys()?;
        self.move_todo(rel, item, to)
    }

    fn open_card(&mut self) {
        if let Some(card) = self.card_at_keys() {
            self.show_line(card.rel, card.item.line);
        }
    }

    /// What the menu of the board is of, where the keys are.
    pub(super) fn card_menu(&self) -> Option<(Thing, Spot)> {
        let lanes = &self.lanes.made.as_ref()?.lanes;
        let (lane, card) = self.at_on_board(lanes);
        Some((Thing::Todo, Spot::Card(lane, card?)))
    }

    // ----- The mouse -------------------------------------------------------------------------

    /// A click goes to the card it is on, and a second opens its note, once the button is up,
    /// since until then it may be a drag. A card can be dragged to another column. `None` when
    /// it is about something else.
    pub(super) fn lanes_mouse(&mut self, event: &MouseEvent) -> Option<Option<Ask>> {
        if !self.is_on_board() {
            return None;
        }
        let at = Position::new(event.column, event.row);
        let (lane, card, is_box) = match self.spot(at) {
            Some(Spot::Card(lane, card)) => (Some(*lane), Some(*card), false),
            Some(Spot::CardBox(lane, card)) => (Some(*lane), Some(*card), true),
            Some(Spot::Lane(lane)) => (Some(*lane), None, false),
            _ => (None, None, false),
        };
        match event.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                let lanes = self.board_page();
                let was = self.at_on_board(&lanes);
                let again = self.column == Column::Note && (lane, card) == (Some(was.0), was.1);
                let lane = lane?;
                self.column = Column::Note;
                self.lanes.held = card.map(|card| Held {
                    lane,
                    card,
                    grip: self.grip(lane, card, at),
                    at: None,
                    opens: again,
                });
                self.lanes.over = None;
                self.put_on_card(lane, card.unwrap_or(0));
                if is_box {
                    self.lanes.held = None;
                    return Some(self.tick_on_board());
                }
                Some(None)
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                let held = self.lanes.held.as_mut()?;
                held.at = Some(at);
                self.lanes.over = lane.filter(|lane| *lane != held.lane);
                Some(None)
            }
            MouseEventKind::Up(MouseButton::Left) => {
                let (held, over) = (self.lanes.held.take(), self.lanes.over.take());
                let held = held?;
                if held.opens && held.at.is_none() {
                    self.open_card();
                    return Some(None);
                }
                let over = over?;
                let lanes = self.board_page();
                let card = lanes.get(held.lane)?.cards.get(held.card)?.clone();
                let to = lanes.get(over)?.column.clone();
                Some(self.move_todo(card.rel, card.item, to))
            }
            MouseEventKind::Down(MouseButton::Right) => {
                let (lane, card) = (lane?, card?);
                self.column = Column::Note;
                self.put_on_card(lane, card);
                let near = Rect::new(at.x, at.y, 1, 1);
                self.show_menu(Thing::Todo, Some(near));
                Some(None)
            }
            _ => None,
        }
    }

    /// How far into a card a place is.
    fn grip(&self, lane: usize, card: usize, at: Position) -> (u16, u16) {
        let mut spots = self.spots.iter();
        let place = spots.find(|(_, spot)| *spot == Spot::Card(lane, card));
        place.map_or((0, 0), |(place, _)| {
            (at.x.saturating_sub(place.x), at.y.saturating_sub(place.y))
        })
    }

    /// The card that is being dragged, with the place where its first line begins, which is
    /// where it was picked up from under the pointer. It can be before the edge of the page.
    pub fn held_card(&self) -> Option<((usize, usize), (i32, i32))> {
        let held = self.lanes.held?;
        let at = held.at?;
        let from = |at: u16, grip: u16| i32::from(at) - i32::from(grip);
        let place = (from(at.x, held.grip.0), from(at.y, held.grip.1));
        Some(((held.lane, held.card), place))
    }

    /// Scrolls the column that the pointer is over.
    pub(super) fn scroll_lane(&mut self, at: Position, by: isize) {
        let mut spots = self.spots.iter();
        let over = spots.find_map(|(area, spot)| match spot {
            Spot::Lane(lane) if area.contains(at) => Some(*lane),
            _ => None,
        });
        if let Some(top) = over.and_then(|lane| self.lanes.tops.get_mut(lane)) {
            *top = top.saturating_add_signed(by.signum());
            self.lanes.loose = true;
        }
    }
}

#[cfg(test)]
impl App {
    pub fn show_as_board(&mut self) -> Option<Ask> {
        self.show_todos_as(TodoView::Board)
    }

    pub fn todo_at_keys(&self) -> Option<String> {
        self.card_at_keys().map(|card| card.item.shown)
    }

    pub fn put_in(&mut self, to: Status) -> Option<Ask> {
        self.put_in_column(to)
    }

    pub fn show_place(&mut self, place: Place) {
        self.go(place, Column::List);
        self.aim();
    }
}

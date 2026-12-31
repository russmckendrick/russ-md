//! The notes of a folder or with a tag as a board (the plan, section 3.42; the design
//! document, section 7.2.1): a column for each status that their front matter gives, with
//! the notes as cards. It is the page of its place while no note is chosen, and has the
//! list's room as well, as the board of the todos has.
//!
//! What a card is of is what is chosen for the commands, so that a note is renamed, tagged or
//! put in the Trash from here as it is from the list.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::{Position, Rect};
use russmd_core::note_board::{self as board, Board, Place as Of};
use russmd_core::{dates, emoji, lang};

use super::commands::{Command, Thing};
use super::lanes::Along;
use super::mouse::{Grip, Held};
use super::picking::{Choice, For, Offer, Picker};
use super::{App, Ask, Column, Input, Place, Spot, To, briefly};

/// How far a page of cards is.
const PAGE: isize = 8;

/// A note on the board.
#[derive(Clone, Debug)]
pub struct Card {
    pub rel: PathBuf,
    pub title: String,
    /// How it begins, or that nothing is written in it.
    pub begins: String,
    /// The folder it is in, where that is not the board's own.
    pub folder: String,
    pub when: String,
}

/// A column of it.
#[derive(Clone, Debug)]
pub struct Lane {
    /// The status that it is for. `None` is no status.
    pub status: Option<String>,
    pub name: String,
    pub cards: Vec<Card>,
}

/// Something on it that can be dragged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum On {
    Card(usize, usize),
    Name(usize),
}

/// How the board was left.
#[derive(Default)]
pub struct NoteLanes {
    /// The column that the keys are at, and the card in it, or its name.
    lane: usize,
    card: usize,
    on_name: bool,
    pub along: Along,
    /// The note that the keys are to be at once the board has been made again.
    follow: Option<PathBuf>,
    lanes: Rc<Vec<Lane>>,
    held: Option<Held<On>>,
}

impl App {
    // ----- Which is on show ------------------------------------------------------------------

    /// The place that is on show, if its notes can be a board.
    pub(super) fn board_place(&self) -> Option<Of> {
        match &self.place {
            Place::Folder(folder) => Some(Of::Folder(folder.clone())),
            Place::Tag(key) => Some(Of::Tag(key.clone())),
            _ => None,
        }
        .filter(|_| self.file.is_none())
    }

    /// Whether it is shown as one. What a search finds is always a list.
    pub fn shows_notes_as_board(&self) -> bool {
        let kept = self
            .board_place()
            .filter(|_| self.query.is_empty())
            .and_then(|place| self.folders.board(&self.root, &place));
        kept.is_some_and(|board| board.shown)
    }

    /// Whether the board is on the page.
    pub fn is_on_note_board(&self) -> bool {
        self.unchosen
            && self.found.is_some()
            && self.shown.is_none()
            && self.editor.is_none()
            && self.shows_notes_as_board()
    }

    /// Whether it has the keyboard.
    pub fn note_board_has_keys(&self) -> bool {
        self.is_on_note_board() && self.column == Column::Note
    }

    /// Makes its columns from the notes that are listed, as they were last read and with what
    /// has been changed here since. The keys stay with the note that they are at.
    pub(super) fn lay_out_note_board(&mut self) {
        if !self.shows_notes_as_board() {
            self.note_lanes = NoteLanes::default();
            return;
        }
        let at = self.note_card().map(|card| card.rel.clone());
        let follow = self.note_lanes.follow.take().or(at);
        let lanes = self.lanes_of_notes();
        let found = follow.as_ref().and_then(|rel| {
            let mut lanes = lanes.iter().enumerate();
            lanes.find_map(|(nth, lane)| {
                let at = lane.cards.iter().position(|card| card.rel == *rel)?;
                Some((nth, at))
            })
        });
        if let Some(at) = found {
            (self.note_lanes.lane, self.note_lanes.card) = at;
        }
        self.note_lanes.lanes = Rc::new(lanes);
    }

    fn lanes_of_notes(&self) -> Vec<Lane> {
        let Some(found) = &self.found else {
            return Vec::new();
        };
        let own = self.place.folder().unwrap_or(Path::new(""));
        let order = self.order();
        let cards: Vec<Card> = self
            .hits
            .iter()
            .filter_map(|hit| {
                let note = self.listed(&hit.rel)?;
                let folder = note.rel.parent().filter(|folder| *folder != own);
                let when = dates::local(order.date_of(note));
                Some(Card {
                    rel: note.rel.clone(),
                    title: emoji::shown(&note.title).into_owned(),
                    begins: emoji::shown(super::under_title(note)).into_owned(),
                    folder: folder.map(crate::notes::shown).unwrap_or_default(),
                    when: when
                        .map(|when| briefly(when, self.today, false))
                        .unwrap_or_default(),
                })
            })
            .collect();
        let statuses = cards.iter().map(|card| match self.given.get(&card.rel) {
            Some(given) => given.as_deref(),
            None => found.index.status(&card.rel),
        });
        let kept = self.kept_board().unwrap_or_default();
        board::lanes(&kept.columns, statuses)
            .into_iter()
            .map(|lane| Lane {
                name: lane.name().to_owned(),
                cards: lane.notes.iter().map(|at| cards[*at].clone()).collect(),
                status: lane.status,
            })
            .collect()
    }

    pub fn note_lanes(&self) -> Rc<Vec<Lane>> {
        self.note_lanes.lanes.clone()
    }

    /// Where the keys are: a column, and a card in it unless they are at its name, as they
    /// are when it is empty.
    pub fn at_on_note_board(&self) -> (usize, Option<usize>) {
        let lanes = &self.note_lanes.lanes;
        let lane = self.note_lanes.lane.min(lanes.len().saturating_sub(1));
        let last = lanes
            .get(lane)
            .and_then(|lane| lane.cards.len().checked_sub(1));
        let card = last.map(|last| self.note_lanes.card.min(last));
        (lane, card.filter(|_| !self.note_lanes.on_name))
    }

    fn note_card(&self) -> Option<&Card> {
        let (lane, card) = self.at_on_note_board();
        self.note_lanes.lanes.get(lane)?.cards.get(card?)
    }

    /// The note of the card that the keys are at, while the board is on the page.
    pub(super) fn note_at_keys(&self) -> Option<PathBuf> {
        let card = self.note_card().filter(|_| self.is_on_note_board())?;
        Some(card.rel.clone())
    }

    fn put_on_note(&mut self, lane: usize, card: usize) {
        let to = &mut self.note_lanes;
        (to.lane, to.card, to.on_name, to.along.loose) = (lane, card, false, false);
    }

    fn put_on_name(&mut self, lane: usize) {
        let to = &mut self.note_lanes;
        (to.lane, to.card, to.on_name, to.along.loose) = (lane, 0, true, false);
    }

    // ----- Showing it, and a note of it ------------------------------------------------------

    /// Shows the place as a board, or as its list alone.
    pub(super) fn toggle_note_board(&mut self) -> Option<Ask> {
        if self.board_place().is_none() || !self.query.is_empty() {
            self.say(lang::terminal::only_a_folder_or_a_tag().to_owned(), false);
            return None;
        }
        let on = !self.shows_notes_as_board();
        let at = self.note_at_keys();
        self.home();
        self.let_go_of_info();
        self.let_go_of_selected();
        let ask = self.keep_note_board(|board| board.shown = on);
        if on {
            // At the note that was read.
            self.note_lanes.follow = self.hits.get(self.hit).map(|hit| hit.rel.clone());
            self.lay_out_note_board();
            (self.unchosen, self.column) = (true, Column::Note);
        } else {
            let at = at.and_then(|rel| self.hits.iter().position(|hit| hit.rel == rel));
            self.hit = at.unwrap_or(self.hit);
            (self.unchosen, self.column) = (false, Column::List);
        }
        ask
    }

    /// Keeps something of the board of this place, here at once and then in the app's file.
    fn keep_note_board(&mut self, change: impl FnOnce(&mut Board)) -> Option<Ask> {
        let place = self.board_place()?;
        let root = self.root.clone();
        let changed = self.folders.change_board(&root, &place, change);
        let board = self.kept_board().unwrap_or_default();
        self.lay_out_note_board();
        changed.then_some(Ask::KeepBoard { place, board })
    }

    fn kept_board(&self) -> Option<Board> {
        let place = self.board_place()?;
        self.folders.board(&self.root, &place).cloned()
    }

    /// Opens the note that the keys are at, which is then the one that is chosen in the list.
    pub(super) fn open_note_card(&mut self) {
        let Some(rel) = self.note_at_keys() else {
            return;
        };
        self.let_go_of_selected();
        if let Some(at) = self.hits.iter().position(|hit| hit.rel == rel) {
            (self.hit, self.unchosen, self.column) = (at, false, Column::Note);
            self.aim();
        }
    }

    /// `esc` on a note of the place goes to the board. Note info goes first, one thing at a
    /// time. `false` if the place has none.
    pub(super) fn back_to_note_board(&mut self) -> bool {
        if !self.shows_notes_as_board() {
            return false;
        }
        if self.info.is_some() {
            self.close_info();
            return true;
        }
        self.note_lanes.follow = self.hits.get(self.hit).map(|hit| hit.rel.clone());
        self.let_go_of_selected();
        self.lay_out_note_board();
        (self.unchosen, self.column) = (true, Column::Note);
        true
    }

    // ----- Its notes -------------------------------------------------------------------------

    /// Offers the statuses that the columns have, with the one of the notes ticked.
    pub(super) fn offer_statuses(&mut self, on: Option<PathBuf>) {
        let Some(notes) = self.notes_at(on.clone()) else {
            return;
        };
        let lanes = self.note_lanes();
        let has = |lane: &Lane, note: &PathBuf| lane.cards.iter().any(|card| card.rel == *note);
        let offers = lanes.iter().map(|lane| {
            let ticked = notes.iter().all(|note| has(lane, note));
            let to = Command::SetStatus(lane.status.clone());
            Offer::new(lane.name.clone(), "", Choice::Do(to)).ticked(ticked)
        });
        let what = For::Menu {
            all: offers.collect(),
            on,
        };
        let title = lang::todos::status().to_owned();
        self.picker = Some(Picker::new(title, what, self.today));
    }

    /// Puts notes in a column. They are shown there at once.
    pub(super) fn set_statuses(&mut self, on: Option<PathBuf>, to: Option<String>) -> Option<Ask> {
        let mut notes = self.notes_at(on)?;
        let lanes = self.note_lanes();
        let is_of = |lane: &&Lane| lane.status == to;
        let there = lanes.iter().find(is_of).map(|lane| &lane.cards);
        notes.retain(|note| {
            let mut there = there.into_iter().flatten();
            !there.any(|card| card.rel == *note)
        });
        let first = notes.first()?.clone();
        // A column that its last note leaves is still there.
        let names = self.column_names();
        let kept = self.keep_note_board(|board| board.columns = names);
        self.asks.extend(kept);
        for note in &notes {
            self.given.insert(note.clone(), to.clone());
        }
        self.note_lanes.on_name = false;
        self.note_lanes.follow = Some(self.note_at_keys().unwrap_or(first));
        self.lay_out_note_board();
        self.changing(Ask::SetStatus { notes, to })
    }

    /// What the notes say is what counts, once they have been read since the last change.
    pub(super) fn statuses_are_read(&mut self) {
        if self.changing == 0 {
            self.given.clear();
        }
    }

    /// Selects the note that the keys are at as well as the others, or leaves it out.
    fn select_card(&mut self) {
        if let Some(rel) = self.note_at_keys() {
            self.turn_selected(rel);
        }
    }

    // ----- Its columns -----------------------------------------------------------------------

    fn column_names(&self) -> Vec<String> {
        let lanes = self.note_lanes.lanes.iter();
        lanes.filter_map(|lane| lane.status.clone()).collect()
    }

    /// The line at the foot, for the name of a new column.
    pub(super) fn begin_column(&mut self) {
        if self.shows_notes_as_board() {
            self.typing = Some((To::Column, Input::default()));
        }
    }

    /// Makes a column of that name after the others, unless there is one.
    pub(super) fn add_column(&mut self, typed: &str) -> Option<Ask> {
        let name = board::named(typed)?;
        let mut names = self.column_names();
        let known = names
            .iter()
            .position(|known| board::key(known) == board::key(&name));
        let ask = if known.is_none() {
            names.push(name);
            self.keep_note_board(|board| board.columns = names)
        } else {
            None
        };
        // The first is that of the notes with no status.
        let at = known.map_or(self.note_lanes.lanes.len().saturating_sub(1), |at| at + 1);
        self.put_on_name(at);
        ask
    }

    /// Puts the column at `from` in the place of the one at `to`. The first stays the first.
    pub(super) fn move_note_lane(&mut self, from: usize, to: usize) -> Option<Ask> {
        let name = self.note_lanes.lanes.get(from)?.status.clone()?;
        let to = to.clamp(1, self.note_lanes.lanes.len() - 1);
        let names = board::moved(&self.column_names(), &name, to - 1)?;
        let ask = self.keep_note_board(|board| board.columns = names);
        self.put_on_name(to);
        ask
    }

    /// Takes away a column with no notes in it.
    pub(super) fn remove_note_lane(&mut self, at: usize) -> Option<Ask> {
        let lane = self.note_lanes.lanes.get(at)?;
        let name = lane.status.clone()?;
        if !lane.cards.is_empty() {
            self.say(lang::terminal::only_an_empty_column().to_owned(), false);
            return None;
        }
        let mut names = self.column_names();
        names.retain(|known| board::key(known) != board::key(&name));
        let ask = self.keep_note_board(|board| board.columns = names);
        self.put_on_name(at.saturating_sub(1));
        ask
    }

    /// The menu of a column, which is the way to its place without a drag.
    pub(super) fn note_lane_menu(&self, at: usize) -> Vec<Offer> {
        let item = |name: &str, key, command| Offer::new(name.to_owned(), key, Choice::Do(command));
        let lanes = &self.note_lanes.lanes;
        let new = item(lang::board::new_column(), "+", Command::NewColumn);
        let Some(lane) = lanes.get(at).filter(|lane| lane.status.is_some()) else {
            return vec![new];
        };
        let (left, right) = (Command::MoveLane(at, at - 1), Command::MoveLane(at, at + 1));
        vec![
            item(lang::board::move_column_left(), "<", left).usable(at > 1),
            item(lang::board::move_column_right(), ">", right).usable(at + 1 < lanes.len()),
            Offer::rule(),
            item(lang::board::remove_column(), "⌫", Command::RemoveLane(at))
                .usable(lane.cards.is_empty()),
            Offer::rule(),
            new,
        ]
    }

    // ----- What the keys do ------------------------------------------------------------------

    pub(super) fn note_board_key(&mut self, key: KeyEvent) -> Option<Option<Ask>> {
        if !self.note_board_has_keys() {
            return None;
        }
        let lanes = self.note_lanes();
        let (lane, card) = self.at_on_note_board();
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        self.note_lanes.along.loose = false;
        match key.code {
            KeyCode::Left if shift => return Some(self.move_from_keys(lane, card, -1)),
            KeyCode::Right if shift => return Some(self.move_from_keys(lane, card, 1)),
            KeyCode::Char('<') => return Some(self.move_from_keys(lane, card, -1)),
            KeyCode::Char('>') => return Some(self.move_from_keys(lane, card, 1)),
            // The sidebar is past the first of them, as on the board of the todos.
            KeyCode::Left | KeyCode::Char('h') if lane == 0 => self.turn(2),
            KeyCode::Left | KeyCode::Char('h') => self.step_across(lane - 1),
            KeyCode::Right | KeyCode::Char('l') if lane + 1 < lanes.len() => {
                self.step_across(lane + 1);
            }
            KeyCode::Right | KeyCode::Char('l') => {}
            KeyCode::Up | KeyCode::Char('k') => self.step_down(&lanes, -1),
            KeyCode::Down | KeyCode::Char('j') => self.step_down(&lanes, 1),
            KeyCode::PageUp => self.step_down(&lanes, -PAGE),
            KeyCode::PageDown => self.step_down(&lanes, PAGE),
            KeyCode::Home | KeyCode::Char('g') => self.put_on_note(lane, 0),
            KeyCode::End | KeyCode::Char('G') => self.put_on_note(lane, usize::MAX),
            KeyCode::Tab => self.next_note(&lanes, true),
            KeyCode::BackTab => self.next_note(&lanes, false),
            KeyCode::Char(' ' | 'x') => self.select_card(),
            KeyCode::Char('+') => self.begin_column(),
            KeyCode::Enter => self.open_note_card(),
            KeyCode::Backspace if card.is_some() => return Some(self.run(Command::MoveToTrash)),
            KeyCode::Backspace => return Some(self.remove_note_lane(lane)),
            KeyCode::Esc => self.let_go_of_selected(),
            _ => return None,
        }
        Some(None)
    }

    fn step_across(&mut self, lane: usize) {
        let card = self.note_lanes.card;
        let on_name = self.note_lanes.on_name;
        self.put_on_note(lane, card);
        self.note_lanes.on_name = on_name;
    }

    /// To another card of the column. Its name is over the first.
    fn step_down(&mut self, lanes: &[Lane], by: isize) {
        let (lane, card) = self.at_on_note_board();
        let last = lanes
            .get(lane)
            .and_then(|lane| lane.cards.len().checked_sub(1));
        match (card, last) {
            (Some(0), _) if by < 0 => self.put_on_name(lane),
            (Some(card), Some(last)) => {
                self.put_on_note(lane, card.saturating_add_signed(by).min(last));
            }
            (None, Some(_)) if by > 0 => self.put_on_note(lane, 0),
            _ => {}
        }
    }

    /// Goes to the next card, in the next column after the last, and past them all to the next
    /// column of the window.
    fn next_note(&mut self, lanes: &[Lane], on: bool) {
        let cards = |(nth, lane): (usize, &Lane)| {
            (0..lane.cards.len())
                .map(move |card| (nth, Some(card)))
                .collect::<Vec<_>>()
        };
        let all: Vec<(usize, Option<usize>)> = lanes.iter().enumerate().flat_map(cards).collect();
        // The name of a column is before its first card.
        let now = self.at_on_note_board();
        let next = if on {
            all.iter().find(|at| **at > now)
        } else {
            all.iter().rfind(|at| **at < now)
        };
        match next {
            Some((lane, card)) => self.put_on_note(*lane, card.unwrap_or(0)),
            None => self.turn(if on { 1 } else { 2 }),
        }
    }

    /// Puts the note that the keys are at in the column before or after, with the others that
    /// are selected if it is one of them. At the name of a column it is the column that goes.
    fn move_from_keys(&mut self, lane: usize, card: Option<usize>, by: isize) -> Option<Ask> {
        let to = lane.checked_add_signed(by)?;
        if card.is_none() {
            return self.move_note_lane(lane, to);
        }
        let to = self.note_lanes.lanes.get(to)?.status.clone();
        self.set_statuses(self.note_at_keys(), to)
    }

    /// What the menu of the board is of, where the keys are.
    pub(super) fn note_board_menu(&self) -> (Thing, Spot) {
        match (self.at_on_note_board(), self.note_card()) {
            ((lane, Some(at)), Some(card)) => (Thing::File(card.rel.clone()), Spot::Card(lane, at)),
            ((lane, _), _) => (Thing::Lane(lane), Spot::LaneName(lane)),
        }
    }

    // ----- The mouse -------------------------------------------------------------------------

    /// A click goes to the card it is on, and a second opens it once the button is up, since
    /// until then it may be a drag. A card goes to another column, and a column that is held by
    /// its name to another place. `None` when it is about something else.
    pub(super) fn note_board_mouse(&mut self, event: &MouseEvent) -> Option<Option<Ask>> {
        if !self.is_on_note_board() {
            return None;
        }
        let at = Position::new(event.column, event.row);
        let (lane, on) = match self.spot(at) {
            Some(Spot::Card(lane, card)) => (Some(*lane), Some(On::Card(*lane, *card))),
            Some(Spot::LaneName(lane)) => (Some(*lane), Some(On::Name(*lane))),
            Some(Spot::Lane(lane)) => (Some(*lane), None),
            _ => (None, None),
        };
        match event.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                let (was, had) = (self.at_on_note_board(), self.column);
                let lane = lane?;
                self.column = Column::Note;
                self.note_lanes.along.over = None;
                self.note_lanes.held = None;
                let held = event.modifiers;
                match on {
                    Some(On::Card(_, card)) => {
                        self.put_on_note(lane, card);
                        // Many terminals keep a click with `⇧` for selecting text, and none
                        // has `⌘`.
                        if held.intersects(KeyModifiers::ALT | KeyModifiers::CONTROL) {
                            self.select_card();
                            return Some(None);
                        }
                        let again = had == Column::Note && was == (lane, Some(card));
                        let spot = Spot::Card(lane, card);
                        let held = self.hold(On::Card(lane, card), &spot, at, again);
                        self.note_lanes.held = Some(held);
                    }
                    Some(On::Name(_)) => {
                        self.put_on_name(lane);
                        // That of the notes with no status is always the first.
                        if lane > 0 {
                            let held = self.hold(On::Name(lane), &Spot::LaneName(lane), at, false);
                            self.note_lanes.held = Some(held);
                        }
                    }
                    None => self.put_on_name(lane),
                }
                Some(None)
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                let held = self.note_lanes.held.as_mut()?;
                held.moves(at);
                let from = match held.what {
                    On::Card(from, _) | On::Name(from) => from,
                };
                self.note_lanes.along.over = lane.filter(|lane| *lane != from);
                Some(None)
            }
            MouseEventKind::Up(MouseButton::Left) => {
                let over = self.note_lanes.along.over.take();
                let held = self.note_lanes.held.take()?;
                if held.opens() {
                    self.open_note_card();
                    return Some(None);
                }
                let over = over?;
                Some(match held.what {
                    On::Name(from) => self.move_note_lane(from, over),
                    On::Card(from, card) => {
                        let lanes = self.note_lanes();
                        let card = lanes.get(from)?.cards.get(card)?;
                        let to = lanes.get(over)?.status.clone();
                        self.set_statuses(Some(card.rel.clone()), to)
                    }
                })
            }
            MouseEventKind::Down(MouseButton::Right) => {
                let lane = lane?;
                self.column = Column::Note;
                match on {
                    Some(On::Card(_, card)) => self.put_on_note(lane, card),
                    _ => self.put_on_name(lane),
                }
                let (what, _) = self.note_board_menu();
                self.show_menu(what, Some(Rect::new(at.x, at.y, 1, 1)));
                Some(None)
            }
            _ => None,
        }
    }

    /// What is being dragged on the board, and where it is held.
    pub fn held_on_note_board(&self) -> Option<(On, Grip)> {
        let held = self.note_lanes.held?;
        Some((held.what, held.drag()?))
    }
}

#[cfg(test)]
impl App {
    pub fn note_shown_at_keys(&self) -> Option<String> {
        self.note_card().map(|card| card.title.clone())
    }
}

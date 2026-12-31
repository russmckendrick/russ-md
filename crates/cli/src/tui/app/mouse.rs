//! What a click and a turn of the wheel do. The page says where it drew each thing as it
//! draws it, as [`Spot`]s.

use ratatui::crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::{Position, Rect};

use super::commands::{Command, Thing};
use super::{App, Ask, At, Column, Pane, Place};
use crate::render::Goes;

/// The lines a turn of the wheel goes.
pub(super) const TURN: isize = 3;

/// Something on the page that can be clicked.
#[derive(Clone, Debug, PartialEq)]
pub enum Spot {
    /// A column, under what is in it.
    Column(Column),
    Place(Place),
    /// What `↩` does in the sheet that changes a tag.
    ChangeTag,
    /// One of the lines that name a note, by its number; what ticks them all; and what `↩`
    /// does in the sheet they are in.
    Mention(usize),
    TickMentions,
    LinkMentions,
    /// A field of a box, and what keeps the box.
    Field(usize),
    KeepForm,
    /// A switch in the box that imports, and its button.
    ImportSwitch(usize),
    GoOnWithImport,
    /// The mark before a folder or a tag that opens it.
    Opens(Place),
    /// The name of the list, which its order is under.
    ListName,
    /// The field over the list.
    Search,
    Hit(usize),
    Row(usize),
    RowBox(usize),
    /// The two fields of the bar that finds, and the rest of it.
    Find {
        in_with: bool,
    },
    /// A day of a calendar, something on it or a row under the days.
    On(At),
    /// A column of a board, its name where that can be held, a card in one, and the box of a
    /// todo.
    Lane(usize),
    LaneName(usize),
    Card(usize, usize),
    CardBox(usize, usize),
    FindBar,
    /// A link, a box or a heading in the note, by its number.
    Mark(usize, Goes),
    /// Note info, a row in it, its map, and anything there or over a comparison that does a
    /// command.
    Info,
    InfoRow(usize),
    Map,
    Do(Command),
    /// The map of the Explore page, a note on it, what is beside it and a line of that.
    Chart,
    Star(usize),
    Connections,
    Connection(usize),
    /// A pane of Settings, a row of the one that is open, what is at the right of that, and
    /// the marks beside it that choose the one before and after.
    Pane(Pane),
    Setting(usize),
    SettingOf(usize),
    StepSetting(usize, isize),
    /// A row of the parts of a diagram, and its drawing.
    Part(usize),
    Drawn,
    /// The box over the page, and a row in it.
    Over,
    Offer(usize),
}

/// A todo that has been pressed on, which may be dragged from there.
#[derive(Clone, Copy, Debug)]
pub(super) struct Held<T> {
    /// Where on the board or the calendar it is.
    pub(super) what: T,
    /// How far into it that was, and where the pointer has got to once it has moved.
    into: (u16, u16),
    at: Option<Position>,
    /// The keys were on it already.
    again: bool,
}

/// Where the pointer is, and how far into what it holds.
#[derive(Clone, Copy, Debug)]
pub struct Grip {
    pub at: Position,
    pub into: (u16, u16),
}

impl<T> Held<T> {
    pub(super) fn moves(&mut self, at: Position) {
        self.at = Some(at);
    }

    /// Whether letting it go opens its note: a second click on it does, and a drag does not.
    pub(super) fn opens(&self) -> bool {
        self.again && self.at.is_none()
    }

    /// Where it is held, once it has been dragged.
    pub(super) fn drag(&self) -> Option<Grip> {
        let into = self.into;
        self.at.map(|at| Grip { at, into })
    }
}

/// Whether the page has anything to do with this. The mouse also tells of every move.
pub fn matters(event: &MouseEvent) -> bool {
    matches!(
        event.kind,
        MouseEventKind::Down(MouseButton::Left | MouseButton::Right)
            | MouseEventKind::Drag(MouseButton::Left)
            | MouseEventKind::Up(MouseButton::Left)
            | MouseEventKind::ScrollUp
            | MouseEventKind::ScrollDown
    )
}

impl App {
    pub fn drew(&mut self, area: Rect, spot: Spot) {
        self.spots.push((area, spot));
    }

    /// What has been pressed on at `at`, which is drawn at `spot`.
    pub(super) fn hold<T>(&self, what: T, spot: &Spot, at: Position, again: bool) -> Held<T> {
        let place = self.spots.iter().find(|(_, on)| on == spot);
        let into = place.map_or((0, 0), |(place, _)| {
            (at.x.saturating_sub(place.x), at.y.saturating_sub(place.y))
        });
        Held {
            what,
            into,
            at: None,
            again,
        }
    }

    pub(super) fn spot(&self, at: Position) -> Option<&Spot> {
        let on = self.spots.iter().rev().find(|(area, _)| area.contains(at));
        on.map(|(_, spot)| spot)
    }

    pub fn mouse(&mut self, event: MouseEvent) -> Option<Ask> {
        let at = Position::new(event.column, event.row);
        if self.panes.is_some() && !self.is_boxed() && !self.help {
            return self.panes_mouse(&event);
        }
        if self.board_has_keys() && !self.is_boxed() && self.typing.is_none() {
            let ask = self.board_mouse(&event);
            self.aim();
            return ask;
        }
        let presses = matches!(event.kind, MouseEventKind::Down(_));
        if !self.is_boxed() && self.finding.is_some() && presses {
            match self.spot(at) {
                Some(Spot::Find { in_with }) => {
                    let in_with = *in_with;
                    if let Some(finding) = &mut self.finding {
                        finding.in_with = in_with;
                    }
                    return None;
                }
                Some(Spot::FindBar) => return None,
                // Anywhere else the keyboard goes there, and what was found is let go of.
                _ => self.put_away_find(),
            }
        }
        let free = !self.is_boxed() && !self.help && self.typing.is_none();
        if free && let Some(ask) = self.info_mouse(&event) {
            self.aim();
            return ask;
        }
        if free && self.editor.is_none() && self.marking_mouse(event.kind, at) {
            return None;
        }
        if free && let Some(ask) = self.lanes_mouse(&event) {
            self.aim();
            return ask;
        }
        if free && let Some(ask) = self.note_board_mouse(&event) {
            self.aim();
            return ask;
        }
        if free && let Some(ask) = self.calendar_mouse(&event) {
            self.aim();
            return ask;
        }
        if free && let Some(ask) = self.explore_mouse(&event) {
            self.aim();
            return ask;
        }
        if !self.is_boxed() && self.writing_mouse(&event) {
            return self.wished.take();
        }
        let ask = match event.kind {
            MouseEventKind::Down(MouseButton::Left) => self.click(at, event.modifiers),
            MouseEventKind::Down(MouseButton::Right) => {
                self.menu_at(at);
                None
            }
            MouseEventKind::ScrollUp => {
                self.wheel(at, -1);
                None
            }
            MouseEventKind::ScrollDown => {
                self.wheel(at, 1);
                None
            }
            _ => None,
        };
        self.aim();
        ask
    }

    /// Whether something is up over the page that has the mouse to itself.
    fn is_boxed(&self) -> bool {
        let boxed = self.picker.is_some() || self.tag_sheet.is_some() || self.form.is_some();
        boxed || self.mentions.is_some() || self.import_box().is_some()
    }

    /// Opens the menu of what is under the pointer. It chooses nothing, but for a todo, whose
    /// menu is of the one that is chosen.
    fn menu_at(&mut self, at: Position) {
        if self.help || self.typing.is_some() {
            return;
        }
        if self.picker.take().is_some() || self.is_boxed() {
            return;
        }
        let thing = match self.spot(at).cloned() {
            Some(Spot::Hit(hit)) => self.hits.get(hit).map(|hit| Thing::File(hit.rel.clone())),
            Some(Spot::Row(row) | Spot::RowBox(row)) => {
                (self.row, self.unchosen, self.column) = (row, false, Column::List);
                Some(Thing::Todo)
            }
            Some(Spot::Place(place) | Spot::Opens(place)) => Some(Thing::Place(place)),
            Some(Spot::ListName) => Some(Thing::List),
            Some(Spot::Mark(..) | Spot::Column(Column::Note)) => {
                let shown = self.shown.as_ref();
                shown.map(|shown| Thing::File(shown.rel.clone()))
            }
            _ => None,
        };
        if let Some(thing) = thing {
            self.show_menu(thing, Some(Rect::new(at.x, at.y, 1, 1)));
        }
    }

    fn click(&mut self, at: Position, held: KeyModifiers) -> Option<Ask> {
        if self.help {
            self.help = false;
            return None;
        }
        let spot = self.spot(at).cloned();
        if self.import_box().is_some() {
            match spot {
                Some(Spot::GoOnWithImport) => return self.go_on_with_import(),
                Some(Spot::ImportSwitch(at)) => self.turn_import_switch(at),
                Some(Spot::Over) => {}
                _ => self.click_beside_import(),
            }
            return None;
        }
        if let Some(picker) = &mut self.picker {
            match spot {
                Some(Spot::Offer(offer)) => {
                    picker.at = offer;
                    return self.pick();
                }
                Some(Spot::Over) => {}
                _ => self.picker = None,
            }
            return None;
        }
        if let Some(form) = &mut self.form {
            match spot {
                Some(Spot::KeepForm) => return self.keep_form(),
                Some(Spot::Field(nth)) => {
                    form.at = nth;
                    self.offer_for_field(None);
                }
                Some(Spot::Over) => {}
                _ if form.is_untouched() => self.form = None,
                _ => {}
            }
            return None;
        }
        if let Some(open) = &self.tag_sheet {
            match spot {
                Some(Spot::ChangeTag) => return self.change_tag(),
                Some(Spot::Over) => {}
                _ if open.is_untouched() => self.tag_sheet = None,
                _ => {}
            }
            return None;
        }
        if let Some(open) = &mut self.mentions {
            match spot {
                Some(Spot::Mention(nth)) => {
                    open.sheet.turn(nth);
                    open.follows = false;
                }
                Some(Spot::TickMentions) => open.sheet.turn_all(),
                Some(Spot::LinkMentions) => return self.link_mentions(),
                Some(Spot::Over) => {}
                _ if open.sheet.is_untouched() => self.mentions = None,
                _ => {}
            }
            return None;
        }
        // What is being typed is not lost to a click beside it.
        if self.typing.is_some() {
            return None;
        }
        self.searching = false;
        (self.side_loose, self.list_loose) = (false, false);
        match spot? {
            // Under the last row there is nothing to choose, as in the app.
            Spot::Column(Column::List) if self.is_under_the_list(at) => {
                self.column = Column::List;
                self.choose_nothing();
            }
            Spot::Column(column) => self.column = column,
            // With the note that is open picked out on the map, as from its key.
            Spot::Place(Place::Explore) => self.show_explore(),
            Spot::Place(place) if place == self.place => self.column = Column::List,
            Spot::Place(place) => self.go(place, Column::Sidebar),
            Spot::Opens(place) => {
                if !self.open.remove(&place) {
                    self.open.insert(place);
                }
            }
            Spot::ListName => {
                self.column = Column::List;
                return self.run(Command::Sort);
            }
            // The board has had its clicks before this.
            Spot::Lane(_) | Spot::LaneName(_) | Spot::Card(..) | Spot::CardBox(..) => {}
            Spot::Search => self.begin_search(),
            // Many terminals keep a click with `⇧` for selecting text, and none has `⌘`.
            Spot::Hit(hit) if held.contains(KeyModifiers::SHIFT) => self.select_to(hit),
            Spot::Hit(hit) if held.intersects(KeyModifiers::ALT | KeyModifiers::CONTROL) => {
                self.toggle_selected(hit);
            }
            // A click on the one that is chosen goes to the note, which is how it is read in
            // a window too narrow for both.
            Spot::Hit(hit) => {
                self.home();
                self.let_go_of_selected();
                let again = self.hit == hit && self.column == Column::List && !self.unchosen;
                self.unchosen = false;
                self.hit = hit;
                self.column = if again { Column::Note } else { Column::List };
            }
            Spot::Row(row) => {
                self.home();
                let again = self.row == row && self.column == Column::List && !self.unchosen;
                self.unchosen = false;
                self.row = row;
                self.column = if again { Column::Note } else { Column::List };
            }
            Spot::RowBox(row) => {
                self.unchosen = false;
                self.row = row;
                self.column = Column::List;
                return self.tick_chosen();
            }
            // The page of a diagram has the mouse to itself.
            Spot::Part(_) | Spot::Drawn => {}
            Spot::Mark(nth, goes) => {
                self.column = Column::Note;
                let was = self.chosen_mark().map(|mark| mark.nth);
                if let Some(shown) = &mut self.shown {
                    shown.chosen = Some(nth);
                }
                // Words that are clicked are not expected to fold what is under them. A
                // heading that is folded has nothing else that a click could be for.
                if let Goes::Heading(at) = goes
                    && was != Some(nth)
                    && !self.is_folded(at)
                {
                    return None;
                }
                return self.act(&goes);
            }
            Spot::Find { .. } | Spot::FindBar | Spot::On(_) => {}
            Spot::Pane(_) | Spot::Setting(_) | Spot::SettingOf(_) | Spot::StepSetting(..) => {}
            Spot::Info | Spot::InfoRow(_) | Spot::Map | Spot::Do(_) => {}
            Spot::Chart | Spot::Star(_) | Spot::Connections | Spot::Connection(_) => {}
            Spot::Over | Spot::Offer(_) | Spot::ChangeTag | Spot::Field(_) | Spot::KeepForm => {}
            Spot::Mention(_) | Spot::TickMentions | Spot::LinkMentions => {}
            Spot::ImportSwitch(_) | Spot::GoOnWithImport => {}
        }
        None
    }

    fn is_under_the_list(&self, at: Position) -> bool {
        self.spots.iter().all(|(area, spot)| {
            !matches!(spot, Spot::Hit(_) | Spot::Row(_) | Spot::Search) || area.bottom() <= at.y
        })
    }

    /// Scrolls what the pointer is over. In the sidebar and the list the choice stays where
    /// it is, out of view if it has to be, until a key or a click.
    fn wheel(&mut self, at: Position, by: isize) {
        if self.help {
            self.help_top = self.help_top.saturating_add_signed(by);
            return;
        }
        if let Some(picker) = &mut self.picker {
            picker.move_by(by);
            return;
        }
        if self.import_box().is_some() {
            return self.import_wheel(by * TURN);
        }
        if self.tag_sheet.is_some() {
            return self.tag_sheet_wheel(by * TURN);
        }
        if self.mentions.is_some() {
            return self.mentions_wheel(by * TURN);
        }
        if self.form.is_some() {
            return;
        }
        let over = self.spots.iter().find_map(|(area, spot)| match spot {
            Spot::Column(column) if area.contains(at) => Some(*column),
            _ => None,
        });
        match over {
            Some(Column::Sidebar) => {
                self.side_top = self.side_top.saturating_add_signed(by * TURN);
                self.side_loose = true;
            }
            Some(Column::List) => {
                if self.place == Place::Todo {
                    self.rows_top = self.rows_top.saturating_add_signed(by * TURN);
                } else {
                    // A note is two or three lines of the list.
                    self.hits_top = self.hits_top.saturating_add_signed(by);
                }
                self.list_loose = true;
            }
            Some(Column::Note) if self.calendar_kind().is_some() => {
                self.scroll_calendar(by * TURN);
            }
            Some(Column::Note) if self.is_on_board() || self.is_on_note_board() => {
                self.scroll_lane(at, by);
            }
            Some(Column::Note) if self.comparing() => self.scroll_comparison(by * TURN),
            Some(Column::Note) => self.scroll_note(by * TURN),
            None => {}
        }
    }
}

//! What a click and a turn of the wheel do. The page says where it drew each thing as it
//! draws it, as [`Spot`]s.

use ratatui::crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::{Position, Rect};

use super::commands::{Command, Thing};
use super::{App, Ask, Column, Place};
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
    /// A field of a box, and what keeps the box.
    Field(usize),
    KeepForm,
    /// The mark before a folder or a tag that opens it.
    Opens(Place),
    /// The name of the list, which its order is under.
    ListName,
    /// The field over the list.
    Search,
    Hit(usize),
    Row(usize),
    RowBox(usize),
    /// A link or a box in the note, by its number.
    Mark(usize, Goes),
    /// The box over the page, and a row in it.
    Over,
    Offer(usize),
}

/// Whether the page has anything to do with this. The mouse also tells of every move.
pub fn matters(event: &MouseEvent) -> bool {
    matches!(
        event.kind,
        MouseEventKind::Down(MouseButton::Left | MouseButton::Right)
            | MouseEventKind::Drag(MouseButton::Left)
            | MouseEventKind::ScrollUp
            | MouseEventKind::ScrollDown
    )
}

impl App {
    pub fn drew(&mut self, area: Rect, spot: Spot) {
        self.spots.push((area, spot));
    }

    fn spot(&self, at: Position) -> Option<&Spot> {
        let on = self.spots.iter().rev().find(|(area, _)| area.contains(at));
        on.map(|(_, spot)| spot)
    }

    pub fn mouse(&mut self, event: MouseEvent) -> Option<Ask> {
        if !self.is_boxed() && self.writing_mouse(&event) {
            return None;
        }
        let at = Position::new(event.column, event.row);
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
        self.picker.is_some() || self.tag_sheet.is_some() || self.form.is_some()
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
            Spot::Mark(nth, goes) => {
                self.column = Column::Note;
                if let Some(shown) = &mut self.shown {
                    shown.chosen = Some(nth);
                }
                return self.act(&goes);
            }
            Spot::Over | Spot::Offer(_) | Spot::ChangeTag | Spot::Field(_) | Spot::KeepForm => {}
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
        if self.tag_sheet.is_some() {
            return self.tag_sheet_wheel(by * TURN);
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
            Some(Column::Note) => self.scroll_note(by * TURN),
            None => {}
        }
    }
}

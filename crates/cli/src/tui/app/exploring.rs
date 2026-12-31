//! The Explore page (the plan, section 3.24): the map of the notes, and beside it what the
//! note that is chosen is linked to. How the map is looked at is `core`'s
//! ([`Exploring`]), as it is the app's. A cell counts as so many points of its page.
//!
//! The keys are on the map or beside it. On the map the arrows go from note to note.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::{Position, Rect};
use russmd_core::explore::Map;
use russmd_core::exploring::{Exploring, Out, Page, View, ZOOM_STEP};
use russmd_core::lang;
use russmd_core::settings::TodoView;
use russmd_core::terrain::{Inks, Terrain};

use super::commands::{Command, Thing};
use super::picking::{Choice, For, Offer, Picker};
use super::{App, Ask, Column, Place, Spot};

/// How many points of the app's page a cell is, across and down.
pub const CELL: (f32, f32) = (8., 16.);

/// How much closer a turn of the wheel brings the map, as in the app.
const TURN: f32 = 0.18;

/// A line of what is beside the map.
#[derive(Clone, Debug, PartialEq)]
pub enum Beside {
    /// The folder of the chosen note, its title and how it begins.
    Folder(String),
    Title(String),
    Begins(String),
    /// Opens it.
    Open,
    Head(String),
    /// A note that is linked to it, or one of the most linked, with what is said of it.
    Note {
        at: usize,
        said: String,
    },
    /// Lists the notes without links, or puts them away.
    Without {
        count: usize,
        open: bool,
    },
    Said(&'static str),
    Gap,
}

impl Beside {
    /// Whether the keys can be on it.
    pub fn is_stop(&self) -> bool {
        matches!(
            self,
            Beside::Open | Beside::Note { .. } | Beside::Without { .. }
        )
    }
}

/// What the ground was made for.
#[derive(Clone, Debug, PartialEq)]
struct Asked {
    made: usize,
    page: Page,
    view: View,
    only: Option<PathBuf>,
    circle: Option<PathBuf>,
    inks: Inks,
}

/// The Explore page as it was left.
#[derive(Default)]
pub struct Explore {
    pub on: Exploring,
    /// The reading of the notes that the map is of, or is being made of.
    of: Option<u64>,
    /// How many maps there have been.
    made: usize,
    /// The map is there. Until then the page says that the notes are being read.
    pub is_there: bool,
    /// The keys are beside the map, and on this line of those they can be on.
    pub beside: bool,
    pub at: usize,
    /// The first of those lines in view, and whether they were scrolled away from the keys.
    pub top: usize,
    pub loose: bool,
    ground: Option<(Asked, Arc<Terrain>)>,
    /// Where the map was taken hold of, and whether it has been dragged since.
    held: Option<Position>,
    dragged: bool,
}

impl Explore {
    /// The ground under the notes, made again when the map is looked at another way.
    pub fn ground(&mut self, inks: &Inks) -> Arc<Terrain> {
        let on = &self.on;
        let asked = Asked {
            made: self.made,
            page: on.page,
            view: on.wanted,
            only: on.only.clone(),
            circle: on.chosen.clone().filter(|_| on.focused),
            inks: *inks,
        };
        if let Some((_, terrain)) = self.ground.as_ref().filter(|(of, _)| *of == asked) {
            return terrain.clone();
        }
        let hills = on.hills(on.frame(on.wanted), (0., 0.));
        let width = on.hill_width(on.wanted.zoom);
        let terrain = Arc::new(Terrain::new(&hills, on.page.size, width, inks));
        self.ground = Some((asked, terrain.clone()));
        terrain
    }
}

impl App {
    /// Whether the page is Explore's map, with no note over it.
    pub fn is_exploring(&self) -> bool {
        self.place == Place::Explore && self.shown.is_none() && self.found.is_some()
    }

    /// Whether the place has the page to itself, with no list beside it.
    pub fn is_whole_page(&self) -> bool {
        self.place == Place::Explore
            || self.todo_view().is_some_and(|view| view != TodoView::List)
            || self.is_on_note_board()
    }

    fn explore_has_keys(&self) -> bool {
        self.is_exploring() && self.column == Column::Note
    }

    /// Whether the keys are on the map, or beside it, while they are on the page.
    pub fn explore_keys(&self) -> Option<bool> {
        self.explore_has_keys().then_some(self.explore.beside)
    }

    // ----- The map -------------------------------------------------------------------------

    /// Asks for the map to be made, if the page is on show and it is of older notes.
    pub(super) fn map_to_make(&mut self) -> Option<Ask> {
        if self.place != Place::Explore || self.explore.of == Some(self.scan) {
            return None;
        }
        self.found.as_ref()?;
        self.explore.of = Some(self.scan);
        Some(Ask::MakeMap(self.scan))
    }

    /// The map as it is so far. One that is better laid out may follow, of the same notes.
    pub(super) fn mapped(&mut self, of: u64, map: Map, first: bool) {
        let explore = &mut self.explore;
        if explore.of != Some(of) {
            return;
        }
        if first {
            explore.on.take(map);
        } else {
            explore.on.map = Arc::new(map);
        }
        explore.is_there = true;
        explore.made += 1;
    }

    // ----- Showing it ----------------------------------------------------------------------

    /// Shows the page as it was left, with the note that was open picked out on the map. The
    /// days are not drawn there.
    pub(super) fn show_explore(&mut self) {
        let open = self.info_note().map(Path::to_path_buf);
        let open = open.filter(|note| self.day_of(note).is_none());
        self.go(Place::Explore, Column::Note);
        if let Some(note) = open {
            self.explore.on.choose(&note, false);
        }
        self.turn_to_map();
    }

    /// Shows the page about a note: it and those it is linked to come nearer.
    pub(super) fn explore_note(&mut self, note: &Path) {
        if self.place != Place::Explore || self.shown.is_some() {
            self.go(Place::Explore, Column::Note);
        }
        self.explore.on.choose(note, true);
        self.explore.at = 0;
        self.explore.top = 0;
    }

    fn turn_to_map(&mut self) {
        let explore = &mut self.explore;
        (explore.beside, explore.at, explore.top) = (false, 0, 0);
        self.column = Column::Note;
    }

    /// The note that a command is about while the map is on the page.
    pub(super) fn explored(&self) -> Option<PathBuf> {
        if !self.is_exploring() {
            return None;
        }
        let on = &self.explore.on;
        let beside = self.explore.beside.then(|| self.beside_note()).flatten();
        let at = beside.or(on.hot);
        match at.and_then(|at| on.map.stars.get(at)) {
            Some(star) => Some(star.rel.clone()),
            None => on.chosen.clone(),
        }
    }

    /// Where that note is on the page, for its menu to be beside.
    pub(super) fn explored_spot(&self) -> Spot {
        if self.explore.beside && self.beside_note().is_some() {
            return Spot::Connection(self.explore.at);
        }
        let on = &self.explore.on;
        let at = on.hot.or_else(|| on.middle());
        at.map_or(Spot::Column(Column::Note), Spot::Star)
    }

    // ----- Beside the map --------------------------------------------------------------------

    /// What is beside the map, from the top.
    pub fn connections(&self) -> Vec<Beside> {
        let on = &self.explore.on;
        let stars = &on.map.stars;
        let mut lines = Vec::new();
        let note = |at: usize, said: String| Beside::Note { at, said };
        if let Some(star) = on.middle().and_then(|at| stars.get(at)) {
            let folder = star.rel.parent().filter(|f| !f.as_os_str().is_empty());
            lines.push(Beside::Folder(folder.map_or_else(
                || lang::common::notes_label().to_owned(),
                |folder| crate::notes::shown(folder).replace('/', " / "),
            )));
            lines.push(Beside::Title(star.title.clone()));
            let begins = self.listed(&star.rel).map(|note| note.snippet.clone());
            if let Some(begins) = begins.filter(|begins| !begins.is_empty()) {
                lines.push(Beside::Begins(begins));
            }
            lines.extend([Beside::Gap, Beside::Open]);
            for (name, links, incoming) in [
                (lang::common::links_here(), &star.into, true),
                (lang::common::links_to(), &star.out, false),
            ] {
                if links.is_empty() {
                    continue;
                }
                let head = format!("{name} {}", lang::grouped(links.len()));
                lines.extend([Beside::Gap, Beside::Head(head)]);
                lines.extend(links.iter().filter_map(|link| {
                    let link = on.map.links.get(*link)?;
                    let other = if incoming { link.from } else { link.to };
                    Some(note(other, link.line.clone()))
                }));
            }
            if star.into.is_empty() && star.out.is_empty() {
                lines.extend([Beside::Gap, Beside::Said(lang::explore::no_links_yet())]);
            }
        } else if on.worth > 0 {
            lines.push(Beside::Head(lang::explore::most_connected().to_owned()));
            lines.extend(on.most_connected().iter().map(|&at| {
                let star = &stars[at];
                let said = lang::explore::incoming_and_outgoing(star.into.len(), star.out.len());
                note(at, said)
            }));
        }
        let without = on.without_links();
        if !without.is_empty() {
            if !lines.is_empty() {
                lines.push(Beside::Gap);
            }
            lines.push(Beside::Without {
                count: without.len(),
                open: on.expanded,
            });
            if on.expanded {
                lines.extend(without.iter().map(|&at| {
                    let group = crate::notes::shown(&stars[at].group);
                    note(at, group.replace('/', " / "))
                }));
            }
        }
        lines
    }

    /// The line that the keys are on, or would be.
    pub fn connection_at(&self) -> Option<Beside> {
        let stops = self.connections().into_iter().filter(Beside::is_stop);
        let stops: Vec<Beside> = stops.collect();
        let at = self.explore.at.min(stops.len().checked_sub(1)?);
        stops.into_iter().nth(at)
    }

    fn beside_note(&self) -> Option<usize> {
        match self.connection_at()? {
            Beside::Note { at, .. } => Some(at),
            _ => None,
        }
    }

    fn step_beside(&mut self, by: isize) {
        let stops = self
            .connections()
            .iter()
            .filter(|line| line.is_stop())
            .count();
        let explore = &mut self.explore;
        let last = stops.saturating_sub(1);
        explore.at = explore.at.min(last).saturating_add_signed(by).min(last);
        explore.loose = false;
    }

    fn do_beside(&mut self) -> Option<Ask> {
        match self.connection_at()? {
            Beside::Open => return self.open_explored(),
            Beside::Note { at, .. } => {
                let note = self.explore.on.map.stars.get(at)?.rel.clone();
                self.explore_note(&note);
            }
            Beside::Without { .. } => self.explore.on.expanded = !self.explore.on.expanded,
            _ => {}
        }
        None
    }

    /// Opens the chosen note over the map. `esc` goes back to it.
    fn open_explored(&mut self) -> Option<Ask> {
        let note = self.explored()?;
        self.visit(note, None);
        None
    }

    // ----- Folders ---------------------------------------------------------------------------

    /// Offers the folders, with the one that is picked out on the map ticked.
    fn offer_map_folders(&mut self) {
        let only = self.explore.on.only.clone();
        let pick = |folder: Option<PathBuf>, name: String| {
            let is_on = folder == only;
            let choice = Choice::Do(Command::MapFolder(folder));
            Offer::new(name, "", choice).ticked(is_on)
        };
        let mut all = vec![pick(None, lang::terminal::every_folder().to_owned())];
        for folder in self.explore.on.folders() {
            let name = crate::notes::shown(folder);
            all.push(pick(Some(folder.to_path_buf()), name));
        }
        let title = lang::notes::folders().to_owned();
        self.picker = Some(Picker::new(title, For::Menu { all, on: None }, self.today));
    }

    pub(super) fn pick_map_folder(&mut self, folder: Option<&Path>) {
        let on = &mut self.explore.on;
        match folder {
            Some(folder) if on.only.as_deref() != Some(folder) => on.pick_folder(folder),
            Some(_) => {}
            None => on.only = None,
        }
    }

    // ----- Keys ------------------------------------------------------------------------------

    /// What a key does on the page. `None` for one that it has no use for.
    pub(super) fn explore_key(&mut self, key: KeyEvent) -> Option<Option<Ask>> {
        use KeyCode::{BackTab, Backspace, Char, Down, Enter, Esc, Left, Right, Tab, Up};
        if !self.explore_has_keys() || key.modifiers.contains(KeyModifiers::CONTROL) {
            return None;
        }
        // What is done to a note is done to the one that is chosen here.
        match key.code {
            Char('e') => {
                let note = self.explored()?;
                self.visit(note, None);
                return Some(self.write());
            }
            Char('f') => {
                self.offer_map_folders();
                return Some(None);
            }
            Char('=' | '+') => self.zoom_map(true),
            Char('-') => self.zoom_map(false),
            Char('0') => self.explore.on.wanted = View::WHOLE,
            Backspace => {
                if let Some(note) = self.explore.on.before() {
                    self.explore_note(&note);
                }
            }
            _ if self.explore.beside => return self.key_beside(key.code),
            Up | Char('k') => {
                self.explore.on.step(0., -1.);
            }
            Down | Char('j') => {
                self.explore.on.step(0., 1.);
            }
            Left | Char('h') => {
                // As on a calendar, the sidebar is past the first of them.
                if !self.explore.on.step(-1., 0.) {
                    self.column = Column::Sidebar;
                }
            }
            Right | Char('l') => {
                if !self.explore.on.step(1., 0.) {
                    self.explore.beside = true;
                }
            }
            Tab => self.explore.beside = true,
            BackTab => self.column = Column::Sidebar,
            Enter => return Some(self.go_to_star()),
            Esc => self.step_out_of_map(),
            _ => return None,
        }
        Some(None)
    }

    fn key_beside(&mut self, code: KeyCode) -> Option<Option<Ask>> {
        use KeyCode::{
            BackTab, Char, Down, End, Enter, Esc, Home, Left, PageDown, PageUp, Tab, Up,
        };
        let page = isize::try_from(self.note_height / 3).unwrap_or(1).max(1);
        match code {
            Up | Char('k') => self.step_beside(-1),
            Down | Char('j') => self.step_beside(1),
            PageUp => self.step_beside(-page),
            PageDown => self.step_beside(page),
            Home | Char('g') => self.step_beside(isize::MIN / 2),
            End | Char('G') => self.step_beside(isize::MAX / 2),
            Enter | Char(' ') => return Some(self.do_beside()),
            Left | Char('h') | Esc | BackTab => self.explore.beside = false,
            Tab => {
                self.explore.beside = false;
                self.column = Column::Sidebar;
            }
            _ => return None,
        }
        Some(None)
    }

    /// Chooses the note that was gone to, or opens the one that is chosen.
    fn go_to_star(&mut self) -> Option<Ask> {
        let on = &self.explore.on;
        let hot = on.hot.and_then(|at| on.map.stars.get(at));
        let hot = hot.map(|star| star.rel.clone());
        match hot.filter(|note| Some(note) != on.chosen.as_ref()) {
            Some(note) => {
                self.explore_note(&note);
                None
            }
            None => {
                on.chosen.as_ref()?;
                self.open_explored()
            }
        }
    }

    pub(super) fn step_out_of_map(&mut self) {
        if self.explore.on.step_out() != Out::Nothing {
            (self.explore.at, self.explore.top) = (0, 0);
        }
    }

    pub(super) fn zoom_map(&mut self, closer: bool) {
        let by = if closer { ZOOM_STEP } else { 1. / ZOOM_STEP };
        self.explore.on.zoom(by, None);
    }

    // ----- The mouse -------------------------------------------------------------------------

    /// Where the pointer is on the map's page, in points.
    fn on_map(&self, at: Position) -> Option<(f32, f32)> {
        let map = self.spot_of(&Spot::Chart).filter(|map| map.contains(at))?;
        let cell = |at: u16, from: u16, size: f32| (f32::from(at - from) + 0.5) * size;
        Some((cell(at.x, map.x, CELL.0), cell(at.y, map.y, CELL.1)))
    }

    /// The note under the pointer: its dot, or its title.
    fn star_at(&self, at: Position) -> Option<usize> {
        match self.spot(at) {
            Some(Spot::Star(star)) => Some(*star),
            _ => {
                let (x, y) = self.on_map(at)?;
                self.explore.on.nearest(x, y)
            }
        }
    }

    /// What the mouse does on the page. `None` for what is for the rest of the app.
    pub(super) fn explore_mouse(&mut self, event: &MouseEvent) -> Option<Option<Ask>> {
        if !self.is_exploring() {
            return None;
        }
        let at = Position::new(event.column, event.row);
        match event.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                let spot = self.spot(at)?.clone();
                match spot {
                    Spot::Star(_) | Spot::Chart => {
                        self.column = Column::Note;
                        self.explore.beside = false;
                        (self.explore.held, self.explore.dragged) = (Some(at), false);
                    }
                    Spot::Connection(nth) => {
                        self.column = Column::Note;
                        (self.explore.beside, self.explore.at) = (true, nth);
                        self.explore.loose = false;
                        return Some(self.do_beside());
                    }
                    _ => return None,
                }
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                let held = self.explore.held?;
                let moved =
                    |to: u16, from: u16, size: f32| (f32::from(to) - f32::from(from)) * size;
                let (x, y) = (moved(at.x, held.x, CELL.0), moved(at.y, held.y, CELL.1));
                self.explore.on.drag(x, y);
                (self.explore.held, self.explore.dragged) = (Some(at), true);
            }
            MouseEventKind::Up(MouseButton::Left) => {
                self.explore.held.take()?;
                if std::mem::take(&mut self.explore.dragged) {
                    return Some(None);
                }
                let star = self.star_at(at);
                let on = &self.explore.on;
                match star.and_then(|star| on.map.stars.get(star)) {
                    // A click on the one that is chosen opens it, as in the list.
                    Some(star) if on.chosen.as_ref() == Some(&star.rel) && on.focused => {
                        return Some(self.open_explored());
                    }
                    Some(star) => {
                        let note = star.rel.clone();
                        self.explore_note(&note);
                    }
                    None if on.chosen.is_some() => self.step_out_of_map(),
                    None => {}
                }
            }
            MouseEventKind::Down(MouseButton::Right) => {
                let spot = self.spot(at)?.clone();
                let stars = &self.explore.on.map.stars;
                let star = match spot {
                    Spot::Star(_) | Spot::Chart => self.star_at(at)?,
                    Spot::Connection(nth) => {
                        let lines = self.connections();
                        match lines.into_iter().filter(Beside::is_stop).nth(nth)? {
                            Beside::Note { at, .. } => at,
                            _ => return Some(None),
                        }
                    }
                    _ => return None,
                };
                let note = stars.get(star)?.rel.clone();
                self.show_menu(Thing::File(note), Some(Rect::new(at.x, at.y, 1, 1)));
            }
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
                let up = event.kind == MouseEventKind::ScrollUp;
                if let Some(about) = self.on_map(at) {
                    let by = if up { TURN } else { -TURN };
                    self.explore.on.zoom(by.exp(), Some(about));
                    self.explore.on.hot = None;
                } else {
                    self.spot_of(&Spot::Connections)
                        .filter(|beside| beside.contains(at))?;
                    let explore = &mut self.explore;
                    explore.top = explore.top.saturating_add_signed(if up { -3 } else { 3 });
                    explore.loose = true;
                }
            }
            _ => return None,
        }
        Some(None)
    }
}

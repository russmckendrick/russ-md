//! Note info: what a note is made of, how long it is, what it is linked to and what has
//! happened to it, in a panel at the corner of its column (the plan, section 3.23). It is
//! there for whatever note is shown. With the keyboard somewhere else it is its map alone,
//! so that the note can be read.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};
use ratatui::layout::{Position, Rect};
use russmd_core::explore::{Around, Linked};
use russmd_core::lang;
use russmd_core::layout::InfoTab;
use russmd_core::mentions;
use russmd_core::overview::Overview;

use super::{App, Ask, Column, Spot, line_start};
use crate::tui::editor;

/// How long the typing has to rest before the note is looked at again.
const REST: Duration = Duration::from_millis(400);

/// What is said of a note.
pub struct Facts {
    pub overview: Overview,
    pub around: Around,
    /// How many places name it in notes that have no link to it.
    pub mentions: usize,
}

/// What something was worked out from: the note, the notes as they were last read, and how
/// often this one has been changed here since.
pub(super) type Stamp = (PathBuf, u64, u64);

/// The section that was gone to. It stays marked although it may not be the one at the top
/// of the page, as at the end of a note, until the page is scrolled.
struct Aim {
    section: usize,
    /// Where in the note the page begins, once it has been drawn there.
    top: Option<usize>,
}

pub struct Info {
    pub tab: InfoTab,
    /// It has the keyboard, and is there whole.
    pub active: bool,
    /// Where the keyboard was, which it goes back to.
    from: Column,
    facts: Option<(Stamp, Facts)>,
    made: Instant,
    aim: Option<Aim>,
    /// The row that is chosen in Links and in History, and the first of a list in view.
    pub at: usize,
    pub top: usize,
    /// Where the map was last drawn, and whether it is being dragged.
    pub map: Rect,
    held: bool,
}

impl App {
    /// The note that note info is about: the one that is shown, if it is a note.
    pub fn info_note(&self) -> Option<&Path> {
        if let Some(editor) = &self.editor {
            return Some(&editor.rel);
        }
        let shown = self.shown.as_ref().filter(|_| !self.has_selected())?;
        self.has(&shown.rel).then_some(shown.rel.as_path())
    }

    /// Whether the panel is there, whole or as its map.
    pub fn info_is_there(&self) -> bool {
        self.info.is_some() && self.info_note().is_some()
    }

    /// Whether it is there whole: it has the keyboard, or a version is being looked at, which
    /// the note can then be scrolled beside.
    pub fn info_is_whole(&self) -> bool {
        let info = self.info.as_ref().filter(|_| self.info_is_there());
        info.is_some_and(|info| info.active || self.version_in_panel())
    }

    pub fn info_has_keys(&self) -> bool {
        let info = self.info.as_ref().filter(|_| self.info_is_there());
        info.is_some_and(|info| info.active)
    }

    pub(super) fn info_stamp(&self, note: &Path) -> Stamp {
        let changes = self.editor.as_ref().map_or(0, |editor| editor.changes + 1);
        (note.to_path_buf(), self.scan, changes)
    }

    /// The text of the note as it is now, typed and not yet saved or not.
    pub(super) fn info_text(&self) -> Option<String> {
        match &self.editor {
            Some(editor) => Some(editor.contents()),
            None => self.text_of(self.info_note()?).map(str::to_owned),
        }
    }

    fn info_is_stale(&self) -> bool {
        let (Some(info), Some(note)) = (&self.info, self.info_note()) else {
            return false;
        };
        let stamp = self.info_stamp(note);
        !info.facts.as_ref().is_some_and(|(of, _)| *of == stamp)
    }

    /// Whether the typing has rested for long enough to say again what the note is.
    pub(super) fn info_is_due(&self) -> bool {
        let info = self.info.as_ref();
        self.info_is_stale() && info.is_some_and(|info| info.made.elapsed() >= REST)
    }

    /// Looks at the note again if it has changed. While it is written in that waits for a
    /// moment, since a long note takes a while.
    pub fn look_at_info(&mut self) {
        if !self.info_is_stale() {
            return;
        }
        let (Some(info), Some(note)) = (&self.info, self.info_note()) else {
            return;
        };
        let same = info.facts.as_ref().is_some_and(|(of, _)| of.0 == note);
        if same && self.editor.is_some() && info.made.elapsed() < REST {
            return;
        }
        let stamp = self.info_stamp(note);
        let (Some(text), Some(found)) = (self.info_text(), &self.found) else {
            return;
        };
        // Who names it is the same until the notes have been read again.
        let known = info.facts.as_ref();
        let known = known.filter(|(of, _)| (&of.0, of.1) == (&stamp.0, stamp.1));
        let mentions = match known {
            Some((_, facts)) => facts.mentions,
            None => mentions::count(&found.index, &stamp.0),
        };
        let facts = Facts {
            mentions,
            overview: Overview::of(&text),
            around: Around::of(&stamp.0, &text, &found.index),
        };
        if let Some(info) = &mut self.info {
            info.facts = Some((stamp, facts));
            info.made = Instant::now();
            if !same {
                (info.at, info.top, info.aim) = (0, 0, None);
            }
        }
    }

    pub fn facts(&self) -> Option<&Facts> {
        let (of, facts) = self.info.as_ref()?.facts.as_ref()?;
        (of.0 == self.info_note()?).then_some(facts)
    }

    // ----- Showing it ------------------------------------------------------------------------

    /// Shows the panel, with the keyboard in it. `false` if there is no note for it, which is
    /// said.
    pub(super) fn show_info(&mut self, tab: Option<InfoTab>) -> bool {
        if self.info_note().is_none() {
            let on = self.shown.as_ref().map(|shown| shown.rel.clone());
            self.a_note(on);
            return false;
        }
        let (from, last) = (self.column, self.info_tab);
        let info = self.info.get_or_insert_with(|| Info {
            tab: last,
            active: false,
            from,
            facts: None,
            made: Instant::now(),
            aim: None,
            at: 0,
            top: 0,
            map: Rect::default(),
            held: false,
        });
        if !info.active {
            info.from = from;
        }
        info.active = true;
        self.column = Column::Note;
        if let Some(tab) = tab {
            self.turn_info_to(tab);
        }
        true
    }

    /// Puts it away if the keyboard is in it. With its map alone on show this brings the rest
    /// of it.
    pub(super) fn toggle_info(&mut self) {
        if self.info_has_keys() {
            self.close_info();
        } else {
            self.show_info(None);
        }
    }

    pub(super) fn close_info(&mut self) {
        self.leave_info();
        if let Some(info) = self.info.take() {
            self.info_tab = info.tab;
        }
        if !self.past.on_sheet {
            self.put_down_version();
        }
    }

    /// The keyboard goes back to where it was.
    pub(super) fn leave_info(&mut self) {
        if let Some(info) = self.info.as_mut().filter(|info| info.active) {
            info.active = false;
            self.column = info.from;
        }
    }

    /// The keyboard goes from it, and it stays as its map.
    pub(super) fn let_go_of_info(&mut self) {
        if let Some(info) = &mut self.info {
            info.active = false;
        }
    }

    fn info_to_note(&mut self) {
        self.let_go_of_info();
        self.column = Column::Note;
    }

    pub(super) fn turn_info_to(&mut self, tab: InfoTab) {
        self.put_down_version();
        if let Some(info) = self.info.as_mut().filter(|info| info.tab != tab) {
            (info.tab, info.at, info.top) = (tab, 0, 0);
        }
    }

    fn step_tab(&mut self, by: usize) {
        let Some(info) = &self.info else {
            return;
        };
        let all = InfoTab::ALL;
        let at = all.iter().position(|tab| *tab == info.tab).unwrap_or(0);
        self.turn_info_to(all[(at + by) % all.len()]);
    }

    // ----- Where the note is -----------------------------------------------------------------

    /// Where in the note the first line in view begins, and the last.
    pub fn view(&self) -> Option<(usize, usize)> {
        match &self.editor {
            Some(editor) => editor.view(),
            None => self.reading_view(),
        }
    }

    /// The section that is on show: the last to begin above the top of the page or just under
    /// it.
    pub fn section(&self) -> Option<usize> {
        let (top, _) = self.view()?;
        let info = self.info.as_ref()?;
        if let Some(aim) = &info.aim
            && aim.top.is_none_or(|at| at == top)
        {
            return Some(aim.section);
        }
        let overview = &self.facts()?.overview;
        overview.heading_at(overview.place_of(overview.row_of(top) + 1.5))
    }

    /// The note has been drawn where it is now.
    pub fn info_drawn(&mut self) {
        let top = self.view().map(|(top, _)| top);
        if let Some(info) = &mut self.info
            && let Some(aim) = &mut info.aim
        {
            match aim.top {
                None => aim.top = top,
                Some(_) if aim.top != top => info.aim = None,
                Some(_) => {}
            }
        }
    }

    /// Goes to a place in the note, which is then at the top of the page.
    fn go_to_place(&mut self, at: usize) {
        self.leave_comparison();
        if let Some(editor) = &mut self.editor {
            let line = editor::line_of(&editor.contents(), at);
            editor.go_to_line(line);
        } else if let Some(shown) = &mut self.shown {
            (shown.from, shown.at_top, shown.chosen) = (Some(at), true, None);
        }
    }

    fn go_to_section(&mut self, section: usize) {
        let heading = self
            .facts()
            .and_then(|facts| facts.overview.headings.get(section));
        let Some(at) = heading.map(|heading| heading.range.start) else {
            return;
        };
        self.go_to_place(at);
        if let Some(info) = &mut self.info {
            info.aim = Some(Aim { section, top: None });
        }
    }

    fn step_section(&mut self, on: bool) {
        let count = self
            .facts()
            .map_or(0, |facts| facts.overview.headings.len());
        let to = match (self.section(), on) {
            (None, true) => 0,
            (None, false) => return,
            (Some(at), true) => at + 1,
            (Some(at), false) => at.saturating_sub(1),
        };
        if to < count {
            self.go_to_section(to);
        }
    }

    // ----- Keys ------------------------------------------------------------------------------

    /// What a key does while the panel has the keyboard. `None` for a key that it has no
    /// use for.
    pub(super) fn info_key(&mut self, key: KeyEvent) -> Option<Option<Ask>> {
        use KeyCode::{BackTab, Char, Down, End, Enter, Esc, Home, Left, PageDown, PageUp};
        use KeyCode::{Right, Tab, Up};
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        if self.version_in_panel()
            && !control
            && let Some(done) = self.version_key(key.code)
        {
            return Some(done);
        }
        let tab = self.info.as_ref()?.tab;
        match key.code {
            // Undo and redo are of a version that was put back, and in a note that is written
            // in that is the editor's to do. Nothing else is changed there from here.
            Char('v' | 'x' | 'r') if control && self.editor.is_some() => {}
            _ if control => return None,
            Esc | Char('i') => self.close_info(),
            Tab | BackTab => self.info_to_note(),
            Left | Char('h') => self.step_tab(InfoTab::ALL.len() - 1),
            Right | Char('l') => self.step_tab(1),
            Up | Char('k') if tab == InfoTab::Contents => self.step_section(false),
            Down | Char('j') if tab == InfoTab::Contents => self.step_section(true),
            Up | Char('k') => self.move_info(-1),
            Down | Char('j') => self.move_info(1),
            Home | Char('g') if tab == InfoTab::Contents => self.go_to_section(0),
            End | Char('G') if tab == InfoTab::Contents => {
                let headings = self.facts().map(|facts| facts.overview.headings.len());
                self.go_to_section(headings.unwrap_or(0).saturating_sub(1));
            }
            Home | PageUp | Char('g') => self.move_info(isize::MIN / 2),
            End | PageDown | Char('G') => self.move_info(isize::MAX / 2),
            Enter => return Some(self.choose_info_row()),
            // Nothing is typed in the note while the keyboard is here.
            _ if self.editor.is_some() => {}
            _ => return None,
        }
        Some(None)
    }

    /// How many rows the tab has that can be chosen.
    fn info_rows(&self) -> usize {
        match self.info.as_ref().map(|info| info.tab) {
            Some(InfoTab::Links) => self
                .facts()
                .map_or(0, |facts| facts.around.sides.iter().map(Vec::len).sum()),
            Some(InfoTab::History) => self.past_rows(),
            _ => 0,
        }
    }

    fn move_info(&mut self, by: isize) {
        let last = self.info_rows().saturating_sub(1);
        if let Some(info) = &mut self.info {
            info.at = info.at.saturating_add_signed(by).min(last);
        }
    }

    /// The note at the other end of the link that is chosen.
    pub fn chosen_link(&self) -> Option<&Linked> {
        let sides = &self.facts()?.around.sides;
        sides.iter().flatten().nth(self.info.as_ref()?.at)
    }

    fn choose_info_row(&mut self) -> Option<Ask> {
        match self.info.as_ref()?.tab {
            InfoTab::Links => {
                let link = self.chosen_link()?.clone();
                let text = self.text_of(&link.note);
                let from = link
                    .line
                    .zip(text)
                    .map(|(line, text)| line_start(text, line));
                self.info_to_note();
                // A note that is written in is closed first, and goes there then.
                match &mut self.editor {
                    Some(editor) => {
                        editor.close();
                        self.going = Some((link.note, from));
                    }
                    None => self.visit(link.note, from),
                }
                None
            }
            InfoTab::History => self.choose_past_row(),
            InfoTab::Contents | InfoTab::Stats => None,
        }
    }

    // ----- The mouse -------------------------------------------------------------------------

    /// The mouse over the panel, or over the comparison in place of the note. `None` if it is
    /// somewhere else.
    pub(super) fn info_mouse(&mut self, event: &MouseEvent) -> Option<Option<Ask>> {
        let at = Position::new(event.column, event.row);
        let held = self.info.as_ref().is_some_and(|info| info.held);
        if held && let MouseEventKind::Drag(_) = event.kind {
            self.go_on_map(at);
            return Some(None);
        }
        let presses = matches!(event.kind, MouseEventKind::Down(_));
        if presses && let Some(info) = &mut self.info {
            info.held = false;
        }
        let spot = self.spot(at).cloned()?;
        match spot {
            Spot::Info | Spot::InfoRow(_) | Spot::Map | Spot::Do(_) => {}
            // The keyboard goes with a press beside it.
            _ => {
                if presses && let Some(info) = &mut self.info {
                    info.active = false;
                }
                return None;
            }
        }
        match event.kind {
            MouseEventKind::ScrollUp => self.info_wheel(-super::mouse::TURN),
            MouseEventKind::ScrollDown => self.info_wheel(super::mouse::TURN),
            _ if !presses => {}
            _ => match spot {
                Spot::Do(command) => return Some(self.run(command)),
                Spot::Map => {
                    let whole = self.info_is_whole();
                    self.show_info(None);
                    // The map by itself is where the panel is kept, and brings it back.
                    if whole {
                        if let Some(info) = &mut self.info {
                            info.held = true;
                        }
                        self.go_on_map(at);
                    }
                }
                Spot::InfoRow(row) => {
                    self.show_info(None);
                    if self.info.as_ref()?.tab == InfoTab::Contents {
                        self.go_to_section(row);
                    } else {
                        self.info.as_mut()?.at = row;
                        return Some(self.choose_info_row());
                    }
                }
                _ => {
                    self.show_info(None);
                }
            },
        }
        Some(None)
    }

    fn info_wheel(&mut self, by: isize) {
        if self.version_in_panel() {
            self.past.top = self.past.top.saturating_add_signed(by);
        } else if self
            .info
            .as_ref()
            .is_some_and(|info| info.tab == InfoTab::Contents)
        {
            self.step_section(by > 0);
        } else {
            self.move_info(by.signum());
        }
    }

    /// Goes to the place in the note that this is over on the map, which comes to the middle
    /// of the page as near as can be.
    fn go_on_map(&mut self, at: Position) {
        let Some(place) = self.map_place() else {
            return;
        };
        let Some((info, facts)) = self.info.as_ref().zip(self.facts()) else {
            return;
        };
        let down = f32::from(at.y.clamp(info.map.y, info.map.bottom()) - info.map.y) + 0.5;
        let row = place.first + down * place.per_cell - (place.last - place.from) / 2.;
        let to = facts.overview.place_of(row.max(0.));
        if let Some(info) = &mut self.info {
            info.aim = None;
        }
        self.go_to_place(to);
    }

    /// Where the map is scrolled to, and the part of it that is on show.
    pub fn map_place(&self) -> Option<MapPlace> {
        let info = self.info.as_ref()?;
        let overview = &self.facts()?.overview;
        let (top, last) = self.view()?;
        Some(MapPlace::of(
            overview.rows.len() as f32,
            f32::from(info.map.height),
            (overview.row_of(top), overview.row_of(last) + 1.),
        ))
    }
}

/// The rows of the map that are drawn, and those of them that are in view in the note.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapPlace {
    /// The row at the top of the map, and how many there are to a cell.
    pub first: f32,
    pub per_cell: f32,
    /// The rows that are in view.
    pub from: f32,
    pub last: f32,
}

/// How many rows of a map there are in a cell, which has four rows of dots.
pub const ROWS_TO_A_CELL: f32 = 4.;

impl MapPlace {
    /// A map that is longer than its room goes along as the note does, so that both are at
    /// their ends together.
    fn of(rows: f32, height: f32, (from, last): (f32, f32)) -> MapPlace {
        let room = height * ROWS_TO_A_CELL;
        let travel = (rows - (last - from)).max(1.);
        let first = (rows - room).max(0.) * (from / travel).clamp(0., 1.);
        MapPlace {
            first: (first / ROWS_TO_A_CELL).round() * ROWS_TO_A_CELL,
            per_cell: ROWS_TO_A_CELL,
            from,
            last: last.min(rows),
        }
    }
}

/// How many notes link here, or what is said when none do and it links to none.
pub fn no_links(read: bool) -> &'static str {
    if read {
        lang::notes::no_links_to_or_from_this()
    } else {
        lang::common::reading_the_notes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_map_goes_along_with_the_note() {
        // It all fits, and does not move.
        let short = MapPlace::of(30., 10., (12., 20.));
        assert_eq!(short.first, 0.);
        // At either end of the note the map is at that end too.
        let top = MapPlace::of(400., 10., (0., 40.));
        assert_eq!(top.first, 0.);
        let end = MapPlace::of(400., 10., (360., 400.));
        assert_eq!(end.first, 360.);
        assert_eq!(end.last, 400.);
    }
}

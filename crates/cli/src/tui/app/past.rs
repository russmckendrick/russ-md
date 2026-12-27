//! Earlier versions of the note that is shown: the History tab of note info, the lines that
//! one changed, and the comparison that takes the place of the note (the plan, section 3.25).
//! The two sides of a conflict are compared in the same way.
//!
//! Which version is looked at does not depend on the panel, so that the comparison is there
//! without it. Nothing here changes the note but Restore and Use My Version.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::text::Line;
use russmd_core::compare::Kind;
use russmd_core::history::By;
use russmd_core::layout::InfoTab;
use russmd_core::past::{self, Against, Change, Shown, Whose};
use russmd_core::timeline::{Row, What};
use russmd_core::{lang, note, text};

use super::commands::Command;
use super::filing::Wanted;
use super::info::Stamp;
use super::{App, Ask, Column};
use crate::notes::{Job, Pair};
use crate::tui::editor::State;

/// How many changes have their lines counted before the list is drawn again.
const AT_ONCE: usize = 8;

/// A version that was put in a note, for as long as the note says just what it did then.
struct Restored {
    rel: PathBuf,
    before: String,
    after: String,
}

/// The comparison as it was last laid out: each line with what it is, and where each line of
/// the comparison begins.
pub struct Sheet {
    pub width: usize,
    pub lines: Vec<(Kind, Line<'static>)>,
    pub starts: Vec<usize>,
}

#[derive(Default)]
pub struct Past {
    note: Option<PathBuf>,
    pub rows: Option<Vec<Row>>,
    /// Lines added and taken away.
    pub counts: HashMap<Pair, (usize, usize)>,
    chosen: Option<Against>,
    shown: Option<Shown>,
    /// What the rows were read for, and what was compared last.
    listed: Option<Stamp>,
    compared: Option<(Against, Option<String>, Stamp)>,
    /// What has been asked for and has not come.
    listing: bool,
    counting: bool,
    comparing: bool,
    /// The comparison is in place of the note.
    pub on_sheet: bool,
    /// How far down the lines in the panel are, and those in place of the note.
    pub top: usize,
    pub sheet_top: usize,
    /// It is still to be scrolled to the first line that differs.
    pub at_first: bool,
    pub sheet: Option<Sheet>,
    /// A note that is to be compared with its conflict copy once it is shown, and the copy.
    to_compare: Option<(PathBuf, PathBuf)>,
    restored: Option<Restored>,
}

impl Past {
    fn turn_to(&mut self, note: Option<PathBuf>) {
        *self = Past {
            note,
            to_compare: self.to_compare.take(),
            restored: self.restored.take(),
            ..Past::default()
        };
    }

    fn put_down(&mut self) {
        (self.chosen, self.shown, self.compared) = (None, None, None);
        (self.on_sheet, self.comparing) = (false, false);
        (self.top, self.sheet_top, self.sheet) = (0, 0, None);
    }

    /// The changes that have a version from before them, the latest first.
    fn changes(&self) -> Vec<Change<'_>> {
        let rows = self.rows.iter().flatten();
        rows.filter_map(Change::of).collect()
    }

    fn look_at(&mut self, against: Against) {
        self.chosen = Some(against);
        (self.top, self.at_first, self.sheet) = (0, true, None);
    }

    /// What is ready to be drawn, if it is what was asked for.
    pub fn ready(&self) -> Option<&Shown> {
        let shown = self.shown.as_ref();
        shown.filter(|shown| self.chosen.as_ref() == Some(&shown.against))
    }

    /// The change whose version is looked at.
    pub fn change(&self) -> Option<Change<'_>> {
        let Some(Against::Version { id, .. }) = &self.chosen else {
            return None;
        };
        self.changes().into_iter().find(|change| change.id == id)
    }

    /// Whether it is compared with the note as it is, and not with the version after it.
    pub fn is_since(&self) -> bool {
        matches!(self.chosen, Some(Against::Version { since: true, .. }))
    }

    /// The conflict copy that the note is compared with.
    pub fn copy(&self) -> Option<&Path> {
        match &self.chosen {
            Some(Against::Copy(copy)) => Some(copy),
            _ => None,
        }
    }

    /// Forgets how the lines were drawn, as when the colours change.
    pub fn redraw(&mut self) {
        self.sheet = None;
    }

    pub(super) fn follow(&mut self, follow: impl Fn(&mut PathBuf)) {
        self.note.iter_mut().for_each(&follow);
        if let Some(restored) = &mut self.restored {
            follow(&mut restored.rel);
        }
        if let Some((note, copy)) = &mut self.to_compare {
            follow(note);
            follow(copy);
        }
    }
}

impl App {
    // ----- What is asked for -----------------------------------------------------------------

    /// Whether the lines that a version changed are in the panel.
    pub fn version_in_panel(&self) -> bool {
        let info = self.info.as_ref();
        self.past.chosen.is_some()
            && self.past.copy().is_none()
            && info.is_some_and(|info| info.tab == InfoTab::History)
    }

    /// Whether a comparison is in the place of the note.
    pub fn comparing(&self) -> bool {
        self.past.on_sheet && self.info_note().is_some()
    }

    /// Everything about the note that was shown goes with it.
    pub fn look_at_past(&mut self) {
        let note = self.info_note().map(Path::to_path_buf);
        if self.past.note != note {
            self.past.turn_to(note.clone());
        }
        let wanted = self.past.to_compare.take_if(|(wanted, _)| {
            // The user has gone to another meanwhile, or it is there.
            note.as_ref() == Some(wanted)
        });
        if let Some((_, copy)) = wanted {
            self.past.put_down();
            self.past.look_at(Against::Copy(copy));
            self.past.on_sheet = true;
        }
    }

    /// What is still to be read of the versions, while the list or one of them is on show.
    pub(super) fn next_look_at_past(&mut self) -> Option<Ask> {
        self.look_at_past();
        let note = self.past.note.clone()?;
        let listed = self.info.as_ref();
        let listed = listed.is_some_and(|info| info.tab == InfoTab::History);
        if !listed && self.past.chosen.is_none() {
            return None;
        }
        let stamp = self.info_stamp(&note);
        // What is typed is looked at when it is saved, which is a moment after it rests.
        let rested = self
            .editor
            .as_ref()
            .is_none_or(|editor| editor.state() == State::Saved && !editor.is_saving());
        let first = self.past.rows.is_none();
        if (first || rested) && !self.past.listing && self.past.listed.as_ref() != Some(&stamp) {
            let text = self.info_text()?;
            let known = self.listed(&note);
            let whose = Whose {
                text,
                unsaved: !rested,
                created: known.and_then(|note| note.created),
                modified: known.map(|note| note.modified),
                note,
            };
            (self.past.listing, self.past.listed) = (true, Some(stamp));
            return Some(Ask::ReadHistory(whose));
        }
        if let Some(against) = self.past.chosen.clone()
            && !self.past.comparing
            && (rested || self.past.compared.is_none())
        {
            let next = self.past.change().and_then(|change| change.next);
            let next = next
                .filter(|_| !self.past.is_since())
                .map(str::to_owned)
                .filter(|_| self.past.copy().is_none());
            // A change that has been read has nothing to do with how the note is now.
            let of = next.as_ref().map_or(stamp, |_| (note.clone(), 0, 0));
            let wanted = (against.clone(), next.clone(), of);
            if self.past.compared.as_ref() != Some(&wanted) {
                let now = self.info_text()?;
                (self.past.comparing, self.past.compared) = (true, Some(wanted));
                return Some(Ask::Compare {
                    note,
                    against,
                    next,
                    now,
                });
            }
        }
        if listed && !self.past.counting {
            let changes = self.past.changes().into_iter();
            let pairs = changes.map(|change| (change.id.to_owned(), change.next.map(Into::into)));
            let pairs: Vec<Pair> = pairs
                .filter(|pair| !self.past.counts.contains_key(pair))
                .take(AT_ONCE)
                .collect();
            if !pairs.is_empty() {
                self.past.counting = true;
                return Some(Ask::CountLines {
                    now: self.info_text()?,
                    note,
                    pairs,
                });
            }
        }
        None
    }

    pub(super) fn history_read(&mut self, note: &Path, rows: Vec<Row>, problem: Option<String>) {
        if self.past.note.as_deref() != Some(note) {
            return;
        }
        self.past.listing = false;
        self.past.rows = Some(rows);
        // The latest change is counted against the note, which may be another now.
        self.past.counts.retain(|(_, next), _| next.is_some());
        let is_version = matches!(self.past.chosen, Some(Against::Version { .. }));
        if is_version && self.past.change().is_none() {
            // It has been cleared, or was old enough to go.
            self.past.put_down();
        }
        if let Some(problem) = problem {
            self.say(problem, true);
        }
    }

    pub(super) fn lines_counted(&mut self, note: &Path, counts: Vec<(Pair, (usize, usize))>) {
        if self.past.note.as_deref() == Some(note) {
            // With none to be had it is not asked for again until the list is read again.
            self.past.counting = counts.is_empty();
            self.past.counts.extend(counts);
        }
    }

    pub(super) fn was_compared(&mut self, against: &Against, shown: Result<Shown, String>) {
        if self.past.compared.as_ref().map(|(of, ..)| of) != Some(against) {
            return;
        }
        self.past.comparing = false;
        match shown {
            Ok(shown) => {
                self.past.sheet = None;
                self.past.shown = Some(shown);
            }
            Err(problem) => {
                self.past.put_down();
                self.say(problem, true);
            }
        }
    }

    // ----- Which version ---------------------------------------------------------------------

    pub fn show_history(&mut self) {
        self.past.on_sheet = false;
        self.show_info(Some(InfoTab::History));
    }

    /// Stops looking at a version. In the list it is the one that is chosen.
    pub(super) fn put_down_version(&mut self) {
        let id = self.past.change().map(|change| change.id.to_owned());
        let changes = self.past.changes();
        let at = id.and_then(|id| changes.iter().position(|change| change.id == id));
        if let (Some(at), Some(info)) = (at, &mut self.info) {
            info.at = at;
        }
        self.past.put_down();
    }

    /// The changes that can be looked at, and what is under them that clears them.
    pub(super) fn past_rows(&self) -> usize {
        match self.past.changes().len() {
            0 => 0,
            changes => changes + 1,
        }
    }

    pub(super) fn choose_past_row(&mut self) -> Option<Ask> {
        let at = self.info.as_ref()?.at;
        let id = self.past.changes().get(at).map(|change| change.id.into());
        match id {
            Some(id) => self.past.look_at(Against::Version { id, since: false }),
            None if self.past_rows() > 0 => self.ask_to_clear_note(),
            None => {}
        }
        None
    }

    /// Goes from one version to the one beside it.
    pub(super) fn step_version(&mut self, older: bool) {
        let since = self.past.is_since();
        let changes = self.past.changes();
        let now = self.past.change().map(|change| change.id);
        let at = now.and_then(|id| changes.iter().position(|change| change.id == id));
        let to = match at {
            None => Some(0),
            Some(at) if older => Some(at + 1),
            Some(at) => at.checked_sub(1),
        };
        let id = to
            .and_then(|to| changes.get(to))
            .map(|change| change.id.to_owned());
        if let Some(id) = id {
            self.past.look_at(Against::Version { id, since });
        }
    }

    pub(super) fn compare_since(&mut self, to: bool) {
        if let Some(Against::Version { since, .. }) = &mut self.past.chosen
            && *since != to
        {
            *since = to;
            (self.past.top, self.past.at_first) = (0, true);
        }
    }

    /// Puts the comparison in the place of the note. With no version chosen there is nothing
    /// to compare yet, and it shows the list to choose from.
    pub(super) fn open_comparison(&mut self) {
        if self.past.chosen.is_none() {
            return self.show_history();
        }
        self.let_go_of_info();
        self.column = Column::Note;
        (self.past.on_sheet, self.past.at_first) = (true, true);
    }

    /// The note is there again. The keyboard goes back to the panel if the version is in it.
    pub(super) fn leave_comparison(&mut self) {
        if !std::mem::take(&mut self.past.on_sheet) {
            return;
        }
        if !self.version_in_panel() {
            self.past.put_down();
        } else if let Some(info) = &mut self.info {
            info.active = true;
        }
    }

    // ----- Keys ------------------------------------------------------------------------------

    /// What a key does while a version is in the panel. `None` for one that is not its own.
    pub(super) fn version_key(&mut self, code: KeyCode) -> Option<Option<Ask>> {
        use KeyCode::{Backspace, Char, Down, Enter, Esc, Left, PageDown, PageUp, Right, Up};
        match code {
            Esc | Backspace => self.put_down_version(),
            Enter => self.open_comparison(),
            Up | Char('k') => self.step_version(false),
            Down | Char('j') => self.step_version(true),
            Left | Char('h') => self.compare_since(false),
            Right | Char('l') => self.compare_since(true),
            PageUp => self.past.top = self.past.top.saturating_sub(8),
            PageDown | Char(' ') => self.past.top += 8,
            Char('r') => return Some(self.run(Command::RestoreVersion)),
            Char('c') => return Some(self.run(Command::CopyVersion)),
            _ => return None,
        }
        Some(None)
    }

    /// The same while the comparison is in the place of the note and has the keyboard. `None`
    /// for a key that is not its own.
    pub(super) fn comparison_key(&mut self, key: KeyEvent) -> Option<Option<Ask>> {
        use KeyCode::{BackTab, Backspace, Char, Down, End, Enter, Esc, Home, Left, PageDown};
        use KeyCode::{PageUp, Right, Tab, Up};
        let page = isize::try_from(self.note_height.saturating_sub(4).max(1)).unwrap_or(1);
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        let conflict = self.past.copy().is_some();
        match key.code {
            Char('d') if control => self.scroll_comparison(page / 2),
            Char('u') if control => self.scroll_comparison(-page / 2),
            _ if control => return None,
            Esc | Backspace => self.leave_comparison(),
            Enter => {}
            PageDown | Char(' ') => self.scroll_comparison(page),
            PageUp => self.scroll_comparison(-page),
            Home | Char('g') => self.past.sheet_top = 0,
            End | Char('G') => self.past.sheet_top = usize::MAX / 2,
            // Two sides of a conflict have no others beside them.
            Up | Char('k') if conflict => self.scroll_comparison(-1),
            Down | Char('j') if conflict => self.scroll_comparison(1),
            Char('n') if conflict => return Some(self.run(Command::KeepThisNote)),
            Char('m') if conflict => return Some(self.run(Command::UseMyVersion)),
            Up | Char('k') => self.step_version(false),
            Down | Char('j') => self.step_version(true),
            Left | Char('h') => self.compare_since(false),
            Right | Char('l') => self.compare_since(true),
            Char('r') if !conflict => return Some(self.run(Command::RestoreVersion)),
            Char('c') => return Some(self.run(Command::CopyVersion)),
            // A note that is written in keeps the keyboard until it is closed.
            Tab | BackTab if self.editor.is_some() => {}
            Tab => self.column = Column::Sidebar,
            BackTab => self.column = Column::List,
            // The links and the todos of the note are not on the page.
            Char('d' | 'x') => {}
            _ => return None,
        }
        Some(None)
    }

    pub(super) fn scroll_comparison(&mut self, by: isize) {
        self.past.sheet_top = self.past.sheet_top.saturating_add_signed(by);
    }

    // ----- What is done with one -------------------------------------------------------------

    /// Puts the note back to what the version holds.
    pub(super) fn restore_version(&mut self) -> Option<Ask> {
        if self.past.copy().is_some() {
            return self.use_my_version();
        }
        if self.past.chosen.is_none() {
            self.show_history();
            return None;
        }
        let text = self.past.ready()?.text.clone();
        self.put_text(text, By::Restore)
    }

    /// Replaces the text of the note, as a step of its own in its history.
    fn put_text(&mut self, version: String, by: By) -> Option<Ask> {
        let rel = self.info_note()?.to_path_buf();
        self.leave_comparison();
        self.put_down_version();
        if let Some(editor) = &mut self.editor {
            editor.put_text(&text::decode(&version).0, by, Instant::now());
            return None;
        }
        let expected = self.text_of(&rel)?.to_owned();
        Some(Ask::PutText {
            rel,
            version,
            expected,
            by,
        })
    }

    /// A version is in the note that is read, which can be taken back.
    pub(super) fn text_put(&mut self, rel: PathBuf, before: String, after: String) {
        self.text_turned(&rel, &before, &after);
        self.past.restored = Some(Restored { rel, before, after });
    }

    /// The text of a note has been changed as a whole, and its title perhaps with it.
    pub(super) fn text_turned(&mut self, rel: &Path, before: &str, after: &str) {
        let title = |text| note::title(&text::decode(text).0);
        let job = self.title_to_follow(rel, title(before).as_deref(), title(after));
        let ask = job.and_then(|job| self.file(Wanted::Job(job)));
        self.asks.extend(ask);
    }

    /// What taking back a version that was put in the note gives, or putting it in again:
    /// only while the note says just what that left.
    fn restore_turned(&self, back: bool) -> Option<&str> {
        let put = self.past.restored.as_ref()?;
        if self.editor.is_some() || self.info_note() != Some(put.rel.as_path()) {
            return None;
        }
        let (now, then) = if back {
            (&put.after, &put.before)
        } else {
            (&put.before, &put.after)
        };
        (self.text_of(&put.rel)? == now).then_some(then)
    }

    /// What `⌃Z` and `⌃Y` would take back and do again.
    pub(super) fn step_names(&self) -> (Option<&'static str>, Option<&'static str>) {
        let (undo, redo) = self.steps.names();
        let restore = |back| self.restore_turned(back).map(|_| lang::common::restore());
        (restore(true).or(undo), restore(false).or(redo))
    }

    /// Takes that back, or does it again. `None` if there was none.
    pub(super) fn turn_restore(&mut self, back: bool) -> Option<Ask> {
        let version = self.restore_turned(back)?.to_owned();
        let rel = self.info_note()?.to_path_buf();
        let expected = self.text_of(&rel)?.to_owned();
        let name = lang::common::restore();
        let said = if back {
            lang::terminal::step_undone(name)
        } else {
            lang::terminal::step_done_again(name)
        };
        self.say(said, false);
        Some(Ask::TurnText {
            rel,
            version,
            expected,
        })
    }

    pub(super) fn copy_version(&mut self) {
        if self.past.chosen.is_none() {
            return self.show_history();
        }
        let Some(version) = self.past.ready().map(|shown| text::decode(&shown.text).0) else {
            return;
        };
        self.copied = Some(version);
        self.say(lang::common::copied().to_owned(), false);
    }

    fn ask_to_clear_note(&mut self) {
        let Some(note) = self.info_note().map(Path::to_path_buf) else {
            return;
        };
        self.make_sure(
            lang::history::clear_the_history_of(self.title_of(&note)),
            lang::history::every_earlier_version_of_this_note().to_owned(),
            lang::history::clear_history(),
            Ask::ClearHistory(Some(note)),
        );
    }

    pub(super) fn ask_to_clear(&mut self, every: bool) {
        if !every {
            return self.ask_to_clear_note();
        }
        self.make_sure(
            lang::history::clear_the_history_of_every_note().to_owned(),
            lang::history::every_earlier_version_of_every_note().to_owned(),
            lang::history::clear_history(),
            Ask::ClearHistory(None),
        );
    }

    /// The versions have gone.
    pub(super) fn history_cleared(&mut self) {
        let note = self.past.note.take();
        self.past.turn_to(note);
        if let Some(info) = &mut self.info {
            (info.at, info.top) = (0, 0);
        }
    }

    // ----- The two sides of a conflict -------------------------------------------------------

    /// The note that is shown and its conflict copy, from whichever of the two it is.
    pub(super) fn conflict(&self) -> Option<(PathBuf, PathBuf)> {
        let library = &self.found.as_ref()?.library;
        past::conflict(library, self.info_note()?)
    }

    /// Shows the note that a conflict copy came from, compared with the copy. `on` is either
    /// of the two.
    pub fn compare_conflict(&mut self, on: &Path) {
        let library = self.found.as_ref().map(|found| &found.library);
        let Some((note, copy)) = library.and_then(|library| past::conflict(library, on)) else {
            return;
        };
        self.past.to_compare = Some((note.clone(), copy));
        if self.info_note() != Some(note.as_path()) {
            self.visit(note, None);
        }
        self.let_go_of_info();
        self.column = Column::Note;
    }

    /// The copy is of no more use, and goes to the Trash.
    pub(super) fn keep_this_note(&mut self) -> Option<Ask> {
        let copy = self.past.copy()?.to_path_buf();
        self.leave_comparison();
        self.file(Wanted::Job(Job::Trash { notes: vec![copy] }))
    }

    /// Puts what the copy holds in the note, and the copy goes to the Trash.
    pub(super) fn use_my_version(&mut self) -> Option<Ask> {
        let copy = self.past.copy()?.to_path_buf();
        let text = self.past.ready()?.text.clone();
        let put = self.put_text(text, By::Mine);
        let trash = self.file(Wanted::Job(Job::Trash { notes: vec![copy] }));
        // The text first, and then the copy, so that it is never the only one of the two.
        self.asks.extend(trash);
        put.or_else(|| self.asks.pop_front())
    }
}

/// Whether a row is only told, and cannot be looked at.
pub fn is_told(row: &Row) -> bool {
    !matches!(row.what, What::Changed { .. })
}

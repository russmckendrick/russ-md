//! Earlier versions of the note on the sheet: the History tab of note info, the lines that
//! differ in it, and the comparison that takes the sheet (the plan, section 3.25; the
//! design document, section 7.21).
//!
//! Which version is being looked at belongs to the window and not to the panel, so the
//! comparison works with the panel closed. The note stays open under the comparison, and
//! nothing here changes it but Restore. Versions are read and compared off the main
//! thread.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Action, AnyElement, App, AppContext, ClipboardItem, Context, Div, FocusHandle, FontStyle,
    FontWeight, HighlightStyle, InteractiveElement, IntoElement, ListAlignment, ListOffset,
    ListState, ParentElement, Role, SharedString, StatefulInteractiveElement, StrikethroughStyle,
    Styled, StyledText, Task, UnderlineStyle, Window, canvas, div, list, px, relative,
};
use russmd_core::compare::{self, Kind, Piece};
use russmd_core::compared::{self, Drawn, Look, Shape};
use russmd_core::history::{self, By};
use russmd_core::index::Index;
use russmd_core::layout::InfoTab;
use russmd_core::timeline::{self, Row, What};
use russmd_core::{activity, dates, lang, text, vault};

use super::super::filing::Job;
use super::super::reading::paint_tick;
use super::super::{Workspace, icon, segment_shape};
use super::{EVENT_ROW, HEIGHT, Info, PADDING, REST, arrive, nothing, page, placed, scroller};
use crate::actions::{
    BackToVersions, ClearNoteHistory, CloseComparison, CloseFind, CloseNoteInfo, CompareConflict,
    CompareCopy, ComparisonPageDown, ComparisonPageUp, CopyVersion, KeepThisNote, NewerVersion,
    OlderVersion, OpenComparison, RestoreVersion, ShowHistory, ShowSinceThen, ShowThisChange,
    ShowVersion, ToggleNoteInfo, UseMyVersion,
};
use crate::assets::Icon;
use crate::callout::Callout;
use crate::document::{Apart, Restored};
use crate::session::Session;
use crate::theme::{MONO, NoteType, Palette, SANS, Tint};
use crate::tip;
use crate::versions;

/// Added to the panel's key context while the lines that differ are in it.
pub const VERSION_CONTEXT: &str = "NoteVersion";
/// The key context of the comparison on the sheet.
pub const COMPARISON_CONTEXT: &str = "Comparison";

/// A day's name above its rows.
const DAY_ROW: f32 = 27.;
/// How long the Copy button says that it has.
const COPIED_FOR: Duration = Duration::from_millis(1400);
/// How many changes have their lines counted before the list is drawn again.
const COUNTED_AT_ONCE: usize = 8;

/// What the note is being compared with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum Against {
    /// One of its versions, by the version's id. `since` compares it with the note as it
    /// is, and not with the version after it.
    Version { id: String, since: bool },
    /// The conflict copy of the note, which holds what the user was typing.
    Copy(PathBuf),
}

/// The version being looked at, ready to be drawn.
struct Shown {
    against: Against,
    /// The text of the version, or of the copy, which Restore or Use My Version puts in
    /// the note.
    text: String,
    lines: Vec<Drawn>,
    pieces: Vec<Piece>,
    counts: (usize, usize),
    /// Only blank lines differ, so they are shown as lines.
    only_blank: bool,
}

/// What the rows were made from.
struct Source {
    text: SharedString,
    index: Arc<Index>,
    modified: Option<SystemTime>,
    dirty: bool,
}

/// What the version being looked at was compared with.
struct Compared {
    against: Against,
    next: Option<String>,
    /// The note's own text, if that is the other side.
    now: Option<SharedString>,
}

impl Compared {
    fn is(&self, other: &Compared) -> bool {
        let same = match (&self.now, &other.now) {
            (Some(one), Some(other)) => one.as_ptr() == other.as_ptr() && one.len() == other.len(),
            (one, other) => one.is_none() == other.is_none(),
        };
        same && self.against == other.against && self.next == other.next
    }
}

pub(in crate::workspace) struct Past {
    note: Option<PathBuf>,
    rows: Option<Rc<Vec<Row>>>,
    source: Option<Source>,
    listing: Option<Task<()>>,
    /// Lines added and taken away, by the version before a change and the one after.
    counts: HashMap<(String, Option<String>), (usize, usize)>,
    counting: Option<Task<()>>,
    chosen: Option<Against>,
    shown: Option<Rc<Shown>>,
    compared: Option<Compared>,
    comparing: Option<Task<()>>,
    /// The lines in the panel, and those on the sheet.
    small: ListState,
    large: ListState,
    /// The comparison has the sheet.
    pub(in crate::workspace) on_sheet: bool,
    focus: FocusHandle,
    copied: Option<Task<()>>,
    /// How many times the whole history had been cleared when this last looked.
    cleared: usize,
    /// A note that is being opened to be compared with its conflict copy, and the copy.
    to_compare: Option<(PathBuf, PathBuf)>,
}

impl Past {
    pub(in crate::workspace) fn new(cx: &mut App) -> Past {
        let list = |overdraw| ListState::new(0, ListAlignment::Top, px(overdraw));
        Past {
            note: None,
            rows: None,
            source: None,
            listing: None,
            counts: HashMap::new(),
            counting: None,
            chosen: None,
            shown: None,
            compared: None,
            comparing: None,
            small: list(120.),
            large: list(400.),
            on_sheet: false,
            focus: cx.focus_handle(),
            copied: None,
            cleared: 0,
            to_compare: None,
        }
    }

    /// Everything about the note that was there goes with it.
    fn turn_to(&mut self, note: Option<PathBuf>) {
        self.note = note;
        self.rows = None;
        self.source = None;
        self.listing = None;
        self.counts.clear();
        self.counting = None;
        self.put_down();
    }

    /// Stops looking at a version.
    fn put_down(&mut self) {
        self.chosen = None;
        self.shown = None;
        self.compared = None;
        self.comparing = None;
        self.on_sheet = false;
    }

    /// The changes that have a version from before them, the latest first.
    fn changes(&self) -> Vec<Change<'_>> {
        self.rows
            .iter()
            .flat_map(|rows| rows.iter())
            .filter_map(Change::of)
            .collect()
    }

    fn change(&self, id: &str) -> Option<Change<'_>> {
        self.changes().into_iter().find(|change| change.id == id)
    }

    fn chosen_id(&self) -> Option<&str> {
        match &self.chosen {
            Some(Against::Version { id, .. }) => Some(id),
            Some(Against::Copy(_)) | None => None,
        }
    }

    /// The conflict copy the note is being compared with.
    fn copy(&self) -> Option<&PathBuf> {
        match &self.chosen {
            Some(Against::Copy(copy)) => Some(copy),
            _ => None,
        }
    }

    /// What is ready to be drawn, if it is what was asked for.
    fn ready(&self) -> Option<&Rc<Shown>> {
        self.shown
            .as_ref()
            .filter(|shown| self.chosen.as_ref() == Some(&shown.against))
    }
}

/// A row that has the version from before its change.
#[derive(Clone, Copy)]
struct Change<'a> {
    at: Option<SystemTime>,
    id: &'a str,
    next: Option<&'a str>,
    by: &'a By,
    later: usize,
}

impl<'a> Change<'a> {
    fn of(row: &'a Row) -> Option<Change<'a>> {
        match &row.what {
            What::Changed {
                id,
                next,
                by,
                later,
            } => Some(Change {
                at: row.at,
                id,
                next: next.as_deref(),
                by,
                later: *later,
            }),
            _ => None,
        }
    }
}

impl Workspace {
    // ----- Reading and comparing -------------------------------------------------------

    /// Whether the lines that differ are in the panel, which then stays as it is when the
    /// pointer leaves it.
    pub(super) fn version_in_panel(&self) -> bool {
        self.past.chosen_id().is_some()
            && self
                .info
                .as_ref()
                .is_some_and(|info| info.leaving.is_none() && info.tab == InfoTab::History)
    }

    /// Whether a comparison has the sheet, in place of the note.
    pub(in crate::workspace) fn comparing(&self) -> bool {
        self.past.on_sheet && self.has_note_menu()
    }

    /// Keeps the list and the comparison true to the note, while either is on show.
    pub(in crate::workspace) fn refresh_past(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let note = self
            .doc
            .as_ref()
            .filter(|_| self.has_note_menu())
            .and_then(|doc| doc.place.note().map(Path::to_path_buf));
        if self.past.note != note {
            self.past.turn_to(note.clone());
        }
        let Some(note) = note else {
            return;
        };
        // The note that was wanted is open, or the user has gone to another meanwhile.
        if let Some((_, copy)) = self
            .past
            .to_compare
            .take()
            .filter(|(wanted, _)| *wanted == note)
        {
            self.past.put_down();
            self.past.chosen = Some(Against::Copy(copy));
            self.past.on_sheet = true;
            // The comparison is about to be drawn, and cannot have the keyboard before.
            let focus = self.past.focus.clone();
            window.defer(cx, move |window, cx| focus.focus(window, cx));
        }
        let listed = self
            .info
            .as_ref()
            .is_some_and(|info| info.leaving.is_none() && info.tab == InfoTab::History);
        if listed || self.past.chosen.is_some() {
            self.list_versions(note, cx);
            self.compare_chosen(cx);
        }
    }

    /// The versions are to be read again, whether or not the note has changed.
    pub(in crate::workspace) fn versions_changed(&mut self, cx: &mut Context<Self>) {
        self.past.source = None;
        self.past.counts.clear();
        cx.notify();
    }

    /// Something changed in what is known of the whole history: if it was cleared, the
    /// version being looked at is gone with the rest.
    pub(in crate::workspace) fn history_may_be_cleared(&mut self, cx: &mut Context<Self>) {
        // Asking for it with `default_global` would count as a change, and call this again.
        let cleared = cx
            .try_global::<versions::Kept>()
            .map_or(0, |kept| kept.cleared);
        if std::mem::replace(&mut self.past.cleared, cleared) != cleared {
            self.past.put_down();
            self.versions_changed(cx);
        }
    }

    fn list_versions(&mut self, note: PathBuf, cx: &mut Context<Self>) {
        let dirty = self.doc.as_ref().is_some_and(|doc| doc.dirty);
        let listed = self.library.note_at(&note);
        let modified = listed.map(|note| note.modified);
        let created = listed.and_then(|note| note.created);
        let same = self.past.source.as_ref().is_some_and(|source| {
            source.text.as_ptr() == self.text.as_ptr()
                && source.text.len() == self.text.len()
                && Arc::ptr_eq(&source.index, &self.index)
                && source.modified == modified
                && source.dirty == dirty
        });
        if same {
            return;
        }
        let now = self.text.clone();
        self.past.source = Some(Source {
            text: now.clone(),
            index: self.index.clone(),
            modified,
            dirty,
        });
        let wait = self.past.rows.is_some();
        let history = versions::of(&self.root, cx);
        let data_dir = Session::global(cx).data_dir.clone();
        self.past.listing = Some(cx.spawn(async move |this, cx| {
            if wait {
                cx.background_executor().timer(REST).await;
            }
            let rows = cx
                .background_spawn(async move {
                    let versions = history.versions(&note).unwrap_or_else(|error| {
                        eprintln!("russmd: {error}");
                        Vec::new()
                    });
                    // What is being typed has not been saved, and is not another app's.
                    let settled = versions.first().is_some_and(|version| {
                        version.by.is_none()
                            && (dirty
                                || history
                                    .read(&note, &version.id)
                                    .is_ok_and(|was| history::same_text(&was, &now)))
                    });
                    let changes = activity::recent(&data_dir, usize::MAX).unwrap_or_else(|error| {
                        eprintln!("russmd: {error}");
                        Vec::new()
                    });
                    let changes = activity::of_note(changes, &note);
                    timeline::rows(&versions, settled, &changes, created, modified)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.past.rows = Some(Rc::new(rows));
                this.count_lines(cx);
                cx.notify();
            });
        }));
    }

    /// Works out how many lines each change added and took away, a few at a time.
    fn count_lines(&mut self, cx: &mut Context<Self>) {
        let Some(note) = self.past.note.clone() else {
            return;
        };
        let wanted: Vec<(String, Option<String>)> = self
            .past
            .changes()
            .into_iter()
            .map(|change| (change.id.to_owned(), change.next.map(str::to_owned)))
            .filter(|pair| pair.1.is_none() || !self.past.counts.contains_key(pair))
            .collect();
        let history = versions::of(&self.root, cx);
        let now = self.text.clone();
        self.past.counting = Some(cx.spawn(async move |this, cx| {
            for some in wanted.chunks(COUNTED_AT_ONCE) {
                let some = some.to_vec();
                let (history, note, now) = (history.clone(), note.clone(), now.clone());
                let counted = cx
                    .background_spawn(async move {
                        some.into_iter()
                            .filter_map(|(id, next)| {
                                let was = history.read(&note, &id).ok()?;
                                let after = match &next {
                                    Some(next) => history.read(&note, next).ok()?,
                                    None => now.to_string(),
                                };
                                let counts = compare::compare(&was, &after).counts();
                                Some(((id, next), counts))
                            })
                            .collect::<Vec<_>>()
                    })
                    .await;
                let going = this.update(cx, |this, cx| {
                    this.past.counts.extend(counted);
                    cx.notify();
                });
                if going.is_err() {
                    return;
                }
            }
        }));
    }

    /// Reads the version that was chosen and compares it, if that has not been done.
    fn compare_chosen(&mut self, cx: &mut Context<Self>) {
        let (Some(against), Some(note)) = (self.past.chosen.clone(), self.past.note.clone()) else {
            return;
        };
        let (id, since) = match &against {
            Against::Version { id, since } => (id, since),
            Against::Copy(copy) => {
                self.compare_with(copy.clone(), cx);
                return;
            }
        };
        if self.past.rows.is_none() {
            return;
        }
        let Some(change) = self.past.change(id) else {
            // It has been cleared, or was old enough to go.
            self.past.put_down();
            return;
        };
        let next = change.next.filter(|_| !since).map(str::to_owned);
        let wanted = Compared {
            now: next.is_none().then(|| self.text.clone()),
            next: next.clone(),
            against: against.clone(),
        };
        if self
            .past
            .compared
            .as_ref()
            .is_some_and(|compared| compared.is(&wanted))
        {
            return;
        }
        self.past.compared = Some(wanted);
        // The same version again: the note is being typed in.
        let again = self.past.ready().is_some();
        let history = versions::of(&self.root, cx);
        let now = self.text.clone();
        let id = id.clone();
        self.past.comparing = Some(cx.spawn(async move |this, cx| {
            if again {
                cx.background_executor().timer(REST).await;
            }
            let shown = cx
                .background_spawn(async move {
                    let was = history.read(&note, &id)?;
                    let after = match &next {
                        Some(next) => history.read(&note, next)?,
                        None => now.to_string(),
                    };
                    Ok::<_, russmd_core::Error>(Shown::of(against, was.clone(), &was, &after))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                match shown {
                    Ok(shown) => this.show_lines(shown, again),
                    Err(error) => {
                        this.past.put_down();
                        this.report(&error, cx);
                    }
                }
                cx.notify();
            });
        }));
    }

    /// Compares the note with its conflict copy, if that has not been done. What is only
    /// in the copy, which the user typed, is what is added.
    fn compare_with(&mut self, copy: PathBuf, cx: &mut Context<Self>) {
        let wanted = Compared {
            against: Against::Copy(copy.clone()),
            next: None,
            now: Some(self.text.clone()),
        };
        if self
            .past
            .compared
            .as_ref()
            .is_some_and(|compared| compared.is(&wanted))
        {
            return;
        }
        self.past.compared = Some(wanted);
        let again = self.past.ready().is_some();
        let (root, now) = (self.root.clone(), self.text.clone());
        self.past.comparing = Some(cx.spawn(async move |this, cx| {
            let shown = cx
                .background_spawn(async move {
                    let mine = vault::read_whole(&root, &copy)?;
                    let against = Against::Copy(copy);
                    Ok::<_, russmd_core::Error>(Shown::of(against, mine.clone(), &now, &mine))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                match shown {
                    Ok(shown) => this.show_lines(shown, again),
                    Err(error) => {
                        this.past.put_down();
                        this.report(&error, cx);
                    }
                }
                cx.notify();
            });
        }));
    }

    /// The lines are ready. `again` keeps the place they are scrolled to.
    fn show_lines(&mut self, shown: Shown, again: bool) {
        let lines = [
            (&self.past.small, shown.pieces.len()),
            (&self.past.large, shown.lines.len()),
        ];
        for (list, count) in lines {
            let top = list.logical_scroll_top();
            list.reset(count);
            if again && top.item_ix < count {
                list.scroll_to(top);
            }
        }
        if !again {
            // The comparison opens where the first change is, a little way down.
            let first = shown.lines.iter().position(|line| line.kind != Kind::Same);
            self.past.large.scroll_to(ListOffset {
                item_ix: first.unwrap_or(0).saturating_sub(3),
                offset_in_item: px(0.),
            });
        }
        self.past.shown = Some(Rc::new(shown));
    }

    // ----- Actions ---------------------------------------------------------------------

    /// Opens note info on its History tab.
    pub(in crate::workspace) fn show_history(
        &mut self,
        _: &ShowHistory,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.has_note_menu() {
            return;
        }
        self.past.on_sheet = false;
        if !self.info_is_open() {
            self.toggle_note_info(&ToggleNoteInfo, window, cx);
        }
        self.turn_info_to(InfoTab::History, cx);
        self.wake_info(cx);
        if let Some(info) = self.info.as_mut() {
            info.wants_keyboard = true;
        }
    }

    pub(in crate::workspace) fn show_version(
        &mut self,
        action: &ShowVersion,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.look_at(action.id.clone(), cx);
    }

    fn look_at(&mut self, id: String, cx: &mut Context<Self>) {
        let since = matches!(self.past.chosen, Some(Against::Version { since: true, .. }));
        self.past.chosen = Some(Against::Version { id, since });
        if let Some(info) = self.info.as_mut() {
            info.set_grown(true);
        }
        cx.notify();
    }

    /// Back to the list, in the panel.
    pub(in crate::workspace) fn back_to_versions(
        &mut self,
        _: &BackToVersions,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.past.put_down();
        self.wake_info(cx);
    }

    /// Goes from one version to the one beside it. With none chosen it is the latest.
    fn step_version(&mut self, older: bool, cx: &mut Context<Self>) {
        if self.past.copy().is_some() {
            return;
        }
        let changes = self.past.changes();
        let at = self
            .past
            .chosen_id()
            .and_then(|id| changes.iter().position(|change| change.id == id));
        let to = match at {
            None => Some(0),
            Some(at) if older => Some(at + 1),
            Some(at) => at.checked_sub(1),
        };
        if let Some(id) = to
            .and_then(|to| changes.get(to))
            .map(|change| change.id.to_owned())
        {
            self.look_at(id, cx);
        }
    }

    /// An arrow key in the list goes to the latest change. Whether this is that list.
    pub(super) fn step_into_versions(&mut self, cx: &mut Context<Self>) -> bool {
        let here = self
            .info
            .as_ref()
            .is_some_and(|info| info.tab == InfoTab::History);
        if here {
            self.step_version(true, cx);
        }
        here
    }

    pub(in crate::workspace) fn older_version(
        &mut self,
        _: &OlderVersion,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_version(true, cx);
    }

    pub(in crate::workspace) fn newer_version(
        &mut self,
        _: &NewerVersion,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_version(false, cx);
    }

    fn set_since(&mut self, to: bool, cx: &mut Context<Self>) {
        if let Some(Against::Version { since, .. }) = &mut self.past.chosen {
            *since = to;
            cx.notify();
        }
    }

    pub(in crate::workspace) fn show_this_change(
        &mut self,
        _: &ShowThisChange,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_since(false, cx);
    }

    pub(in crate::workspace) fn show_since_then(
        &mut self,
        _: &ShowSinceThen,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_since(true, cx);
    }

    /// Puts the comparison on the sheet. With no version chosen there is nothing to
    /// compare yet, and it shows the list to choose from.
    pub(in crate::workspace) fn open_comparison(
        &mut self,
        _: &OpenComparison,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.past.chosen.is_none() {
            self.show_history(&ShowHistory, window, cx);
            return;
        }
        if !self.has_note_menu() {
            return;
        }
        self.close_find(&CloseFind, window, cx);
        self.past.on_sheet = true;
        self.past.focus.focus(window, cx);
        cx.notify();
    }

    pub(in crate::workspace) fn close_comparison(
        &mut self,
        _: &CloseComparison,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.leave_comparison(window, cx);
    }

    /// The note has the sheet again, and the keyboard.
    pub(in crate::workspace) fn leave_comparison(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.past.on_sheet {
            return;
        }
        self.past.on_sheet = false;
        if !self.version_in_panel() {
            self.past.put_down();
        }
        if self.past.focus.contains_focused(window, cx) {
            self.keyboard_to_note(window, cx);
        }
        cx.notify();
    }

    fn page_comparison(&mut self, down: bool, cx: &mut Context<Self>) {
        let view = f32::from(self.past.large.viewport_bounds().size.height);
        let by = (view - 48.).max(48.);
        self.past.large.scroll_by(px(if down { by } else { -by }));
        cx.notify();
    }

    pub(in crate::workspace) fn comparison_page_down(
        &mut self,
        _: &ComparisonPageDown,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.page_comparison(true, cx);
    }

    pub(in crate::workspace) fn comparison_page_up(
        &mut self,
        _: &ComparisonPageUp,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.page_comparison(false, cx);
    }

    /// Puts the note back to what the version holds.
    pub(in crate::workspace) fn restore_version(
        &mut self,
        _: &RestoreVersion,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.past.chosen.is_none() {
            self.show_history(&ShowHistory, window, cx);
            return;
        }
        if self.past.copy().is_some() {
            self.use_my_version(&UseMyVersion, window, cx);
            return;
        }
        let Some(text) = self.past.ready().map(|shown| shown.text.clone()) else {
            return;
        };
        self.put_text_in_note(&text, By::Restore, window, cx);
    }

    // ----- The two sides of a conflict -------------------------------------------------

    /// The note a conflict copy came from, while it is still there.
    pub(in crate::workspace) fn original_of(&self, copy: &Path) -> Option<PathBuf> {
        vault::conflict_original(copy).filter(|note| self.library.note_at(note).is_some())
    }

    /// Whether the comparison on the sheet is of the conflict that `callout` tells of.
    pub(in crate::workspace) fn is_comparing_for(&self, callout: &Callout) -> bool {
        self.comparing()
            && self.past.copy().is_some_and(|copy| {
                callout
                    .offers
                    .iter()
                    .any(|offer| offer.note() == Some(copy))
            })
    }

    /// Opens the note that a conflict copy came from, compared with the copy.
    pub(in crate::workspace) fn compare_copy(
        &mut self,
        action: &CompareCopy,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(note) = self.original_of(&action.copy) else {
            return;
        };
        self.close_find(&CloseFind, window, cx);
        self.past.to_compare = Some((note.clone(), action.copy.clone()));
        if self.open.as_ref() != Some(&note) || !self.has_note_menu() {
            self.show_note(note, window, cx);
        }
        cx.notify();
    }

    /// The same from either of the two, whichever is open. A note with several copies is
    /// compared with the latest.
    pub(in crate::workspace) fn compare_conflict(
        &mut self,
        _: &CompareConflict,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(open) = self.open.clone().filter(|_| self.has_note_menu()) else {
            return;
        };
        let copy = if self.original_of(&open).is_some() {
            Some(open)
        } else {
            self.library
                .notes
                .iter()
                .map(|note| &note.rel)
                .filter(|rel| vault::conflict_original(rel).as_ref() == Some(&open))
                .max()
                .cloned()
        };
        if let Some(copy) = copy {
            self.compare_copy(&CompareCopy { copy }, window, cx);
        }
    }

    pub(in crate::workspace) fn keep_this_note(
        &mut self,
        _: &KeepThisNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(copy) = self.past.copy().cloned() {
            self.leave_comparison(window, cx);
            self.conflict_settled(copy, window, cx);
        }
    }

    pub(in crate::workspace) fn use_my_version(
        &mut self,
        _: &UseMyVersion,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(copy) = self.past.copy().cloned() else {
            return;
        };
        let Some(text) = self.past.ready().map(|shown| shown.text.clone()) else {
            return;
        };
        // The copy goes first, so that undo is about the text and then about the copy.
        self.conflict_settled(copy, window, cx);
        self.put_text_in_note(&text, By::Mine, window, cx);
    }

    /// The copy is of no more use: it goes to the Trash, and what was said of it goes.
    fn conflict_settled(&mut self, copy: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.callouts.retain(|callout| {
            !callout
                .offers
                .iter()
                .any(|offer| offer.note() == Some(&copy))
        });
        self.file(Job::TrashNotes { notes: vec![copy] }, window, cx);
    }

    /// Replaces the text of the open note as one edit, which is a step of its own in the
    /// note's history. The note's save writes it, and undo takes it back.
    fn put_text_in_note(
        &mut self,
        text: &str,
        by: By,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let after = text::decode(text).0;
        let before = self.editor.read(cx).value().to_string();
        if let Some(doc) = self.doc.as_mut()
            && before != after
        {
            doc.apart = Some(Apart {
                by,
                before: text::encode(&before, doc.format),
            });
            self.edit_to(&before, &after, window, cx);
            if let Some(doc) = self.doc.as_mut() {
                doc.restored = Some(Restored {
                    before: before.into(),
                    after: after.into(),
                });
            }
        }
        let from_sheet = self.past.on_sheet;
        self.past.put_down();
        if from_sheet {
            self.keyboard_to_note(window, cx);
        }
        self.wake_info(cx);
    }

    /// Whether the keyboard is in the info panel or in the comparison.
    pub(in crate::workspace) fn past_has_keyboard(&self, window: &Window) -> bool {
        self.past.focus.is_focused(window)
            || self
                .info
                .as_ref()
                .is_some_and(|info| info.focus.is_focused(window))
    }

    /// Copies the version's text.
    pub(in crate::workspace) fn copy_version(
        &mut self,
        _: &CopyVersion,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.past.chosen.is_none() {
            self.show_history(&ShowHistory, window, cx);
            return;
        }
        let Some(shown) = self.past.ready() else {
            return;
        };
        let text = text::decode(&shown.text).0;
        if cfg!(feature = "driver") && std::env::var_os("RUSSMD_DRIVER_KEEP_CLIPBOARD").is_some() {
            eprintln!("russmd: copied: {}", text.replace('\n', "\\n"));
        } else {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
        self.past.copied = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COPIED_FOR).await;
            let _ = this.update(cx, |this, cx| {
                this.past.copied = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Deletes every version of the open note, once the user has said so.
    pub(in crate::workspace) fn clear_note_history(
        &mut self,
        _: &ClearNoteHistory,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((note, title)) = self
            .doc
            .as_ref()
            .filter(|_| self.has_note_menu())
            .and_then(|doc| doc.place.note())
            .map(|rel| {
                let listed = self.library.note_at(rel);
                let title = listed.map(|note| note.title.clone()).unwrap_or_default();
                (rel.to_path_buf(), title)
            })
        else {
            return;
        };
        self.confirm(
            &lang::history::clear_the_history_of(&title),
            lang::history::every_earlier_version_of_this_note(),
            lang::history::clear_history(),
            window,
            cx,
            move |this, window, cx| {
                let history = versions::of(&this.root, cx);
                let cleared = cx.background_spawn(async move { history.clear_note(&note) });
                cx.spawn_in(window, async move |this, cx| {
                    let cleared = cleared.await;
                    let _ = this.update(cx, |this, cx| {
                        if let Err(error) = cleared {
                            this.report(&error, cx);
                        }
                        this.past.put_down();
                        this.versions_changed(cx);
                    });
                })
                .detach();
            },
        );
    }

    // ----- The panel -------------------------------------------------------------------

    /// The list of what has happened to the note, the latest first and grouped by day.
    pub(super) fn render_history(
        &self,
        info: &Info,
        coming: bool,
        palette: &Palette,
        cx: &App,
    ) -> AnyElement {
        let Some(rows) = self.past.rows.clone() else {
            return div().into_any_element();
        };
        let mut top = 0.;
        let mut day = None;
        let mut placing = Vec::with_capacity(rows.len());
        for row in rows.iter() {
            let date = row
                .at
                .filter(|_| row.what != What::Now)
                .and_then(dates::local)
                .map(|when| when.date);
            let heading = (date.is_some() && date != day)
                .then(|| date.map(|date| dates::relative_day(date, self.today)))
                .flatten();
            if date.is_some() {
                day = date;
            }
            placing.push((top, heading.clone()));
            top += EVENT_ROW + if heading.is_some() { DAY_ROW } else { 0. };
        }
        let whole = top;
        let above = -f32::from(info.rows.offset().y);
        let space = f32::from(info.rows.bounds().size.height).max(HEIGHT);
        let on_show = placing.iter().enumerate().filter(|(_, (top, _))| {
            *top + EVENT_ROW + DAY_ROW >= above - EVENT_ROW && *top <= above + space + EVENT_ROW
        });
        let last = rows.len().saturating_sub(1);
        let drawn: Vec<Div> = on_show
            .map(|(index, (top, heading))| {
                let row = div()
                    .children(heading.clone().map(|day| {
                        div()
                            .h(px(DAY_ROW))
                            .pt(px(9.))
                            .pl(px(31.))
                            .text_size(px(11.))
                            .line_height(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(palette.muted)
                            .child(day)
                    }))
                    .child(self.render_event(&rows[index], index, index == last, palette));
                placed(0, 0., arrive(row, index, info, coming)).top(px(*top))
            })
            .collect();
        let versions = rows
            .iter()
            .any(|row| matches!(row.what, What::Changed { .. }));
        let keeping = Session::global(cx).settings.keep_history;
        let hover = palette.hover;
        page()
            .child(
                scroller("info-history", &info.rows)
                    .child(div().relative().h(px(whole)).children(drawn))
                    .children(versions.then(|| {
                        div().pt(px(6.)).pl(px(24.)).flex().child(
                            div()
                                .id("clear-note-history")
                                .role(Role::Button)
                                .aria_label(lang::common::clear_this_notes_history())
                                .px(px(7.))
                                .py(px(3.))
                                .rounded(px(6.))
                                .hover(move |style| style.bg(hover))
                                .text_size(px(12.))
                                .text_color(palette.secondary)
                                .child(lang::common::clear_this_notes_history())
                                .on_click(|_, window, cx| {
                                    window.dispatch_action(Box::new(ClearNoteHistory), cx)
                                }),
                        )
                    })),
            )
            .when(!versions || !keeping, |page| {
                page.child(
                    div()
                        .flex_none()
                        .pt(px(8.))
                        .text_size(px(12.))
                        .text_color(palette.muted)
                        .child(if keeping {
                            lang::history::earlier_versions_are_kept_from_the()
                        } else {
                            lang::history::keeping_earlier_versions_is_off_in()
                        }),
                )
            })
            .into_any_element()
    }

    fn render_event(
        &self,
        row: &Row,
        index: usize,
        last: bool,
        palette: &Palette,
    ) -> impl IntoElement + use<> {
        let time = time_of(row.at);
        let (said, under, spark) = match &row.what {
            What::Now => (
                SharedString::from(lang::history::now()),
                match row.at.and_then(dates::local) {
                    Some(when) => {
                        let day = in_a_sentence(dates::relative_day(when.date, self.today));
                        lang::history::last_edited(&day, &time)
                    }
                    None => String::new(),
                },
                false,
            ),
            What::Changed { by, .. } => (
                timeline::said(by).into(),
                time.clone(),
                matches!(by, By::Assistant { .. }),
            ),
            What::Assisted { name, change } => (
                format!("{name} {}", change.to_this_note()).into(),
                time.clone(),
                true,
            ),
            What::Created => (lang::common::created().into(), time.clone(), false),
        };
        let mark = if spark {
            div()
                .size(px(20.))
                .rounded_full()
                .bg(palette.code_background)
                .flex()
                .items_center()
                .justify_center()
                .child(icon(Icon::Spark, 12., palette.fg))
        } else {
            div()
                .size(px(9.))
                .rounded_full()
                .bg(if row.what == What::Now {
                    palette.muted
                } else {
                    palette.raised
                })
                .border_2()
                .border_color(palette.muted)
        };
        let change = Change::of(row);
        let counts = change.and_then(|change| {
            self.past
                .counts
                .get(&(change.id.to_owned(), change.next.map(str::to_owned)))
                .copied()
        });
        let show = change.map(|change| ShowVersion {
            id: change.id.to_owned(),
        });
        let hover = palette.hover;
        div()
            .id(("history-row", index))
            .h(px(EVENT_ROW))
            .flex()
            .gap(px(9.))
            .rounded(px(7.))
            .when_some(show, |row, show| {
                let told = counts.map_or_else(String::new, |(added, removed)| {
                    format!(", {}", lines_told(added, removed))
                });
                row.role(Role::Button)
                    .aria_label(SharedString::from(format!("{said}, {time}{told}")))
                    .hover(move |style| style.bg(hover))
                    .on_click(move |_, window, cx| {
                        window.dispatch_action(show.boxed_clone(), cx);
                    })
            })
            .child(
                // The line from one to the next is behind the marks.
                div()
                    .relative()
                    .flex_none()
                    .w(px(22.))
                    .h_full()
                    .child(
                        div()
                            .absolute()
                            .left(px(10.5))
                            .w(px(1.))
                            .top(px(if index == 0 { 18. } else { 0. }))
                            .when(!last, |line| line.bottom_0())
                            .when(last, |line| line.h(px(18.)))
                            .bg(palette.hairline),
                    )
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .h(px(34.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(mark),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .pt(px(2.))
                    .line_height(px(17.))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .child(said),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(11.5))
                            .text_color(palette.muted)
                            .child(under),
                    ),
            )
            .children(counts.map(|counts| figures(counts, palette).pt(px(4.)).pr(px(6.))))
    }

    /// The panel while a version is chosen: whose change it was, the lines that differ
    /// and what can be done with it.
    pub(super) fn render_version(&self, palette: &Palette, cx: &App) -> AnyElement {
        let Some(change) = self.past.chosen_id().and_then(|id| self.past.change(id)) else {
            return div().into_any_element();
        };
        let when = when_of(change.at, self.today);
        let hover = palette.hover;
        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap(px(6.))
            .min_h(px(26.))
            .child(
                div()
                    .id("back-to-versions")
                    .role(Role::Button)
                    .aria_label(lang::history::back_to_the_list())
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .rounded(px(6.))
                    .py(px(3.))
                    .pl(px(2.))
                    .pr(px(6.))
                    .hover(move |style| style.bg(hover))
                    .child(icon(Icon::ChevronLeft, 12., palette.secondary))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(timeline::said_shortly(change.by)),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(11.5))
                            .text_color(palette.muted)
                            .child(when),
                    )
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(BackToVersions), cx)),
            )
            .child(
                div()
                    .id("version-close")
                    .role(Role::Button)
                    .aria_label(lang::common::close())
                    .size(px(24.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(6.))
                    .hover(move |style| style.bg(hover))
                    .child(icon(Icon::Close, 13., palette.secondary))
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(CloseNoteInfo), cx)),
            );
        let ready = self.past.ready().cloned();
        let counts = ready.as_ref().map(|shown| shown.counts);
        let later = SharedString::from(timeline::undoes(change.later));
        let note_type = NoteType::global(cx);
        let lines = match ready {
            Some(shown) if shown.pieces.is_empty() => {
                nothing(lang::history::no_lines_differ(), palette).into_any_element()
            }
            Some(shown) => {
                let palette = palette.clone();
                list(self.past.small.clone(), move |at, _, _| {
                    match shown.pieces[at] {
                        Piece::Gap(count) => div()
                            .py(px(3.))
                            .pl(px(24.))
                            .text_size(px(11.))
                            .text_color(palette.muted)
                            .child(unchanged(count))
                            .into_any_element(),
                        Piece::Line(line) => div()
                            .w_full()
                            .child(render_line(
                                &shown.lines[line],
                                line,
                                Size::Panel,
                                true,
                                &note_type,
                                &palette,
                            ))
                            .into_any_element(),
                    }
                })
                .size_full()
                .into_any_element()
            }
            None => div().into_any_element(),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .p(px(PADDING))
            .child(header)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_between()
                    .my(px(7.))
                    .child(self.render_since_switch(palette))
                    .children(counts.map(|counts| figures(counts, palette))),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .mx(px(-PADDING))
                    .py(px(2.))
                    .border_y_1()
                    .border_color(palette.hairline)
                    .child(lines),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .pt(px(9.))
                    .child(
                        button(
                            "version-restore",
                            lang::common::restore(),
                            RestoreVersion,
                            24.,
                            palette,
                        )
                        .tooltip(tip::words(later)),
                    )
                    .child(self.render_copy_button("version-copy", 24., palette))
                    .child(div().flex_1())
                    .child(button(
                        "version-compare",
                        lang::history::open_comparison(),
                        OpenComparison,
                        24.,
                        palette,
                    )),
            )
            .into_any_element()
    }

    fn render_copy_button(
        &self,
        id: &'static str,
        height: f32,
        palette: &Palette,
    ) -> gpui_kit::Stateful<Div> {
        let label = if self.past.copied.is_some() {
            lang::common::copied()
        } else {
            lang::common::copy()
        };
        button(id, label, CopyVersion, height, palette)
    }

    /// This change, or everything since.
    fn render_since_switch(&self, palette: &Palette) -> impl IntoElement + use<> {
        let since = matches!(self.past.chosen, Some(Against::Version { since: true, .. }));
        div()
            .flex()
            .flex_none()
            .p(px(super::super::SWITCH_INSET))
            .rounded(px(8.))
            .bg(palette.field)
            .child(
                segment_shape(lang::history::this_change(), !since, palette)
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(ShowThisChange), cx)),
            )
            .child(
                segment_shape(lang::history::since_then(), since, palette)
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(ShowSinceThen), cx)),
            )
    }

    // ----- The comparison on the sheet -------------------------------------------------

    /// What the bar has in place of the switch of modes: all that can be done with the
    /// comparison. What it is, is said under the bar.
    pub(in crate::workspace) fn render_comparison_controls(
        &self,
        compact: bool,
        palette: &Palette,
    ) -> impl IntoElement + use<> {
        let hover = palette.hover;
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(if compact { 4. } else { 8. }))
            .children(
                self.past
                    .copy()
                    .is_none()
                    .then(|| self.render_since_switch(palette)),
            )
            .children(if self.past.copy().is_some() {
                [
                    button(
                        "keep-this-note",
                        lang::common::keep_this_note(),
                        KeepThisNote,
                        26.,
                        palette,
                    ),
                    button(
                        "use-my-version",
                        lang::common::use_my_version(),
                        UseMyVersion,
                        26.,
                        palette,
                    ),
                ]
            } else {
                [
                    self.render_copy_button("comparison-copy", 26., palette),
                    button(
                        "comparison-restore",
                        lang::common::restore(),
                        RestoreVersion,
                        26.,
                        palette,
                    ),
                ]
            })
            .child(
                div()
                    .id("close-comparison")
                    .role(Role::Button)
                    .aria_label(lang::history::close_the_comparison())
                    .size(px(28.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(7.))
                    .hover(move |style| style.bg(hover))
                    .child(icon(Icon::Close, 13., palette.secondary))
                    .tooltip(tip::plain(lang::history::back_to_the_note()))
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(CloseComparison), cx)
                    }),
            )
    }

    /// The whole note with what differs marked, under a bar that says what it is.
    pub(in crate::workspace) fn render_comparison(
        &self,
        palette: &Palette,
        cx: &App,
    ) -> AnyElement {
        let ready = self.past.ready().cloned();
        let change = self.past.chosen_id().and_then(|id| self.past.change(id));
        let conflict = self.past.copy().is_some();
        let (title, detail) = match change {
            _ if conflict => (
                lang::history::two_versions_of_this_note().to_owned(),
                String::new(),
            ),
            Some(change) => {
                let when = change
                    .at
                    .and_then(dates::local)
                    .map_or_else(String::new, |at| {
                        let day = in_a_sentence(dates::relative_day(at.date, self.today));
                        lang::history::at(&day, time_of(change.at))
                    });
                let counts = ready.as_ref().map_or_else(String::new, |shown| {
                    format!("{}. ", lines_told(shown.counts.0, shown.counts.1))
                });
                (
                    format!("{}{when}", timeline::before(change.by)),
                    format!("{counts}{}.", timeline::undoes(change.later)),
                )
            }
            None => (String::new(), String::new()),
        };
        let bar = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(20.))
            .py(px(10.))
            .border_b(px(1.))
            .border_color(palette.hairline)
            .child(icon(
                if conflict {
                    Icon::Compare
                } else {
                    Icon::History
                },
                16.,
                palette.secondary,
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(palette.fg)
                            .child(title.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.))
                            .text_color(palette.secondary)
                            .map(|line| {
                                if conflict {
                                    line.child(sides(palette))
                                } else {
                                    line.child(detail)
                                }
                            }),
                    ),
            );
        let note_type = NoteType::global(cx);
        let body = match ready {
            Some(shown) => {
                let palette = palette.clone();
                let last = shown.lines.len().saturating_sub(1);
                list(self.past.large.clone(), move |at, _, _| {
                    let row = render_line(
                        &shown.lines[at],
                        at,
                        Size::Sheet,
                        shown.only_blank,
                        &note_type,
                        &palette,
                    );
                    div()
                        .w_full()
                        .flex()
                        .justify_center()
                        .px(px(48.))
                        .when(at == 0, |line| line.pt(px(26.)))
                        .when(at == last, |line| line.pb(px(60.)))
                        .child(note_type.column().child(row))
                        .into_any_element()
                })
                .size_full()
                .into_any_element()
            }
            None => div().into_any_element(),
        };
        div()
            .id("comparison")
            .role(Role::Group)
            .aria_label(SharedString::from(title))
            .key_context(COMPARISON_CONTEXT)
            .track_focus(&self.past.focus)
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(bar)
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }
}

impl Shown {
    /// What differs between `was` and `now`. `text` is the one that can be put in the note.
    fn of(against: Against, text: String, was: &str, now: &str) -> Shown {
        let comparison = compare::compare(was, now);
        let lines = compared::draw(was, now, &comparison);
        Shown {
            pieces: comparison.excerpt(),
            counts: comparison.counts(),
            only_blank: !lines
                .iter()
                .any(|line| line.kind != Kind::Same && line.shape != Shape::Blank),
            lines,
            text,
            against,
        }
    }
}

// ----- Small pieces ----------------------------------------------------------------------

/// Which side of a conflict each mark is for.
fn sides(palette: &Palette) -> impl IntoElement + use<> {
    let side = |mark: &'static str, tint: Tint, words: &'static str| {
        div()
            .flex()
            .gap(px(5.))
            .child(div().text_color(tint.mark).child(mark))
            .child(words)
    };
    div()
        .flex()
        .gap(px(14.))
        .child(side(
            "−",
            palette.removed(),
            lang::history::only_in_this_note(),
        ))
        .child(side(
            "+",
            palette.added(),
            lang::history::only_in_your_version(),
        ))
}

/// Where a line is drawn: in the panel, at one small size, or on the sheet, as the read
/// view has it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::workspace) enum Size {
    Panel,
    Sheet,
}

/// One line of a comparison. What was added or taken away has a mark before it as well as
/// a colour behind it. `blanks` draws a blank line that differs with its mark.
pub(in crate::workspace) fn render_line(
    line: &Drawn,
    index: usize,
    size: Size,
    blanks: bool,
    note_type: &NoteType,
    palette: &Palette,
) -> AnyElement {
    let sheet = size == Size::Sheet;
    let change = match line.kind {
        Kind::Same => None,
        Kind::Added => Some((palette.added(), "+", lang::history::added())),
        Kind::Removed => Some((palette.removed(), "−", lang::history::taken_away())),
    };
    if line.shape == Shape::Blank && !(blanks && change.is_some()) {
        return div()
            .h(px(if sheet { 9. } else { 5. }))
            .when(sheet, |gap| gap.ml(px(-26.)).mr(px(-10.)))
            .when_some(change, |gap, (tint, ..)| gap.bg(tint.wash))
            .into_any_element();
    }
    let done = matches!(line.shape, Shape::Task { done: true, .. });
    let quiet = done && line.kind != Kind::Removed;
    let colour = match line.shape {
        _ if quiet => palette.muted,
        Shape::Quote => palette.secondary,
        _ if !sheet && line.kind == Kind::Same => palette.secondary,
        _ => palette.fg,
    };
    let looks: Vec<_> = line
        .looks
        .iter()
        .map(|(range, look)| {
            let marked = change.as_ref().map(|(tint, ..)| tint.edge);
            (range.clone(), highlight(*look, marked, palette))
        })
        .collect();
    let words = StyledText::new(SharedString::from(line.text.clone())).with_highlights(looks);

    let text_size = if sheet { px(note_type.size) } else { px(12.) };
    let depth = match line.shape {
        Shape::Item(depth) | Shape::Task { depth, .. } => f32::from(depth),
        _ => 0.,
    };
    let before = match line.shape {
        Shape::Task { done, .. } => Some(
            task_box(done, if sheet { 15. } else { 12. }, palette)
                .mt(px(if sheet { 5. } else { 2.5 }))
                .into_any_element(),
        ),
        Shape::Item(_) => Some(
            div()
                .flex_none()
                .min_w(px(if sheet { 15. } else { 12. }))
                .text_color(palette.muted)
                .child(line.bullet.clone().unwrap_or_default())
                .into_any_element(),
        ),
        _ => None,
    };
    let body = div()
        .min_w_0()
        .flex_1()
        .when(quiet, |body| body.line_through())
        .child(words);
    let row = div()
        .relative()
        .id(("line", index))
        .flex()
        .gap(px(if sheet { 9. } else { 7. }))
        .text_color(colour)
        .text_size(text_size)
        .map(|row| {
            if sheet {
                row.ml(px(-26.))
                    .mr(px(-10.))
                    .py(px(3.))
                    .pl(px(26. + depth * 22.))
                    .pr(px(10.))
                    .rounded(px(5.))
                    .font_family(note_type.family)
                    .line_height(relative(1.6))
            } else {
                row.py(px(2.))
                    .pl(px(24. + depth * 10.))
                    .pr(px(10.))
                    .line_height(px(17.))
            }
        })
        .map(|row| match line.shape {
            Shape::Heading(level) if sheet => heading(row, level, note_type),
            Shape::Heading(_) => row.font_weight(FontWeight::SEMIBOLD),
            Shape::Source => row
                .font_family(MONO)
                .text_size(text_size * if sheet { 0.85 } else { 0.92 }),
            _ => row,
        });
    let sign = change.as_ref().map(|(tint, sign, _)| {
        let first = match line.shape {
            Shape::Heading(1) if sheet => 38.,
            Shape::Heading(_) if sheet => 26.,
            _ if sheet => note_type.size * 1.6,
            _ => 17.,
        };
        div()
            .absolute()
            .left(px(if sheet { 9. } else { 10. }))
            .top(px(if sheet { 3. } else { 2. }))
            .font_family(MONO)
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(if sheet { 13. } else { 12. }))
            .line_height(px(first))
            .text_color(tint.mark)
            .child(*sign)
    });
    row.when_some(change, |row, (tint, _, said)| {
        row.bg(tint.wash)
            .role(Role::Group)
            .aria_label(SharedString::from(format!("{said}: {}", line.text)))
    })
    .children(sign)
    .children(before)
    .child(body)
    .into_any_element()
}

/// A heading as the read view draws it.
fn heading(
    row: gpui_kit::Stateful<Div>,
    level: u8,
    note_type: &NoteType,
) -> gpui_kit::Stateful<Div> {
    let (size, system, weight, above) = match level {
        1 => (30., true, FontWeight::BOLD, 0.),
        2 => (20., true, FontWeight::SEMIBOLD, 14.),
        3 => (17., true, FontWeight::SEMIBOLD, 10.),
        4 => (16., false, FontWeight::SEMIBOLD, 8.),
        5 => (14., false, FontWeight::SEMIBOLD, 8.),
        _ => (13., false, FontWeight::SEMIBOLD, 8.),
    };
    row.mt(px(above))
        .text_size(note_type.scaled(size))
        .line_height(relative(1.25))
        .font_weight(weight)
        .when(system, |row| row.font_family(SANS))
}

fn highlight(look: Look, marked: Option<gpui_kit::Hsla>, palette: &Palette) -> HighlightStyle {
    HighlightStyle {
        color: look.link.then_some(palette.accent),
        font_weight: look.bold.then_some(FontWeight::BOLD),
        font_style: look.italic.then_some(FontStyle::Italic),
        background_color: marked
            .filter(|_| look.marked)
            .or(look.code.then_some(palette.code_background))
            .or_else(|| look.highlight.then(|| palette.marker())),
        underline: look.link.then(|| UnderlineStyle {
            thickness: px(1.),
            color: Some(palette.accent.opacity(0.35)),
            wavy: false,
        }),
        strikethrough: look.strike.then(|| StrikethroughStyle {
            thickness: px(1.),
            color: None,
        }),
        ..HighlightStyle::default()
    }
}

fn task_box(done: bool, side: f32, palette: &Palette) -> Div {
    let (fill, stroke) = (palette.accent, palette.bg);
    div()
        .flex_none()
        .size(px(side))
        .rounded(px(4.))
        .map(|frame| {
            if done {
                frame.child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, (), window, _| {
                            paint_tick(bounds, 1., false, fill, stroke, window);
                        },
                    )
                    .size_full(),
                )
            } else {
                frame.border(px(1.5)).border_color(palette.muted)
            }
        })
}

/// A quiet button that sends an action, as the bar along the top has them.
pub(in crate::workspace) fn button(
    id: &'static str,
    label: &'static str,
    action: impl Action,
    height: f32,
    palette: &Palette,
) -> gpui_kit::Stateful<Div> {
    let (selection, pressed) = (palette.selection, palette.pressed);
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .h(px(height))
        .px(px(if height < 26. { 10. } else { 11. }))
        .flex_none()
        .flex()
        .items_center()
        .rounded(px(6.))
        .bg(palette.field)
        .text_size(px(if height < 26. { 12. } else { 12.5 }))
        .font_weight(FontWeight::MEDIUM)
        .text_color(palette.fg)
        .hover(move |style| style.bg(selection))
        .active(move |style| style.bg(pressed))
        .child(label)
        .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
}

/// How many lines were added and taken away: `+3 −1`.
fn figures((added, removed): (usize, usize), palette: &Palette) -> Div {
    div()
        .flex()
        .flex_none()
        .gap(px(5.))
        .text_size(px(11.))
        .line_height(px(17.))
        .child(
            div()
                .text_color(palette.added().mark)
                .child(format!("+{added}")),
        )
        .child(
            div()
                .text_color(palette.removed().mark)
                .child(format!("−{removed}")),
        )
}

fn lines_told(added: usize, removed: usize) -> String {
    lang::history::added_taken_away(added, removed)
}

fn unchanged(count: usize) -> String {
    lang::history::unchanged_lines(count)
}

fn time_of(at: Option<SystemTime>) -> String {
    at.and_then(dates::local)
        .map(|when| format!("{:02}:{:02}", when.hour, when.minute))
        .unwrap_or_default()
}

fn when_of(at: Option<SystemTime>, today: dates::Date) -> String {
    at.and_then(dates::local)
        .map(|when| {
            let day = dates::relative_day(when.date, today);
            format!("{day}, {}", time_of(at))
        })
        .unwrap_or_default()
}

/// "Today" and "Yesterday" as they are written after other words.
fn in_a_sentence(day: String) -> String {
    if day == lang::common::today() || day == lang::common::yesterday() {
        day.to_lowercase()
    } else {
        day
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_differs_is_told_in_words() {
        assert_eq!(lines_told(1, 0), "1 line added, 0 taken away");
        assert_eq!(lines_told(3, 2), "3 lines added, 2 taken away");
        assert_eq!(unchanged(1), "1 unchanged line");
        assert_eq!(unchanged(12), "12 unchanged lines");
        assert_eq!(in_a_sentence("Today".into()), "today");
        assert_eq!(in_a_sentence("Tuesday".into()), "Tuesday");
    }

    #[test]
    fn a_version_is_ready_with_its_lines_and_what_is_left_out() {
        let against = Against::Version {
            id: "one".into(),
            since: false,
        };
        let was = "# Plan\n\none\ntwo\nthree\nfour\n";
        let shown = Shown::of(
            against.clone(),
            was.into(),
            was,
            &was.replace("four", "five"),
        );
        assert_eq!(shown.counts, (1, 1));
        assert!(!shown.only_blank);
        assert_eq!(shown.text, was);
        assert!(matches!(shown.pieces[0], Piece::Gap(3)));
        let blank = Shown::of(against, was.into(), was, &was.replace("one\n", "one\n\n"));
        assert!(blank.only_blank);
        assert_eq!(blank.counts, (1, 0));
    }
}

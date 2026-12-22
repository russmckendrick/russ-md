//! Note info: the overlay at the bottom right of the window, with the note's contents and
//! a small map of it, its figures, the notes that link to it and its history (the plan,
//! section 3.23; the design document, section 7.21).
//!
//! What it says is worked out off the main thread, a moment after the note was last
//! changed, so typing does not wait for it. The map and the mark beside the section on
//! show are drawn from where the note's own view is when the window is painted, so they
//! keep up with it as it scrolls. The three views are asked one question, which bytes of
//! the note are on show, and told one thing, which byte to put at the top.
//!
//! It is in the way of the note it tells of, so it is only as big as it has to be. At rest
//! it is the map alone, slim, in the corner. It grows into the whole when the pointer comes
//! to it or it is opened, and goes back when it has been left alone.

use std::cell::Cell;
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Animation, AnimationExt, AnyElement, App, AppContext, Bounds, ContentMask, Context, Div,
    FocusHandle, FontWeight, Hsla, InteractiveElement, IntoElement, ListOffset, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Role, ScrollHandle,
    SharedString, StatefulInteractiveElement, Styled, Task, Window, canvas, div, ease_out_quint,
    fill, point, px, relative, size,
};
use russmd_core::activity;
use russmd_core::dates;
use russmd_core::index::{Backlink, Index};
use russmd_core::layout::InfoTab;
use russmd_core::note::plain_line;
use russmd_core::overview::{COLUMNS, Ink, Overview};
use russmd_core::settings::EditorStyle;

use super::finding::Jump;
use super::{Mode, SEGMENT_PADDING, SWITCH_INSET, SheetState, Workspace, icon, inline};
use super::{segment_label, segment_width};
use crate::actions::{
    CloseNoteInfo, GoToPlace, NextInfoTab, NextSection, OpenBacklink, PreviousInfoTab,
    PreviousSection, SetInfoTab, ToggleNoteInfo,
};
use crate::assets::Icon;
use crate::layout;
use crate::motion;
use crate::session::Session;
use crate::theme::{Palette, SERIF};
use crate::tip;

/// The key context of the overlay while it has the keyboard.
pub const INFO_CONTEXT: &str = "NoteInfo";

const WIDTH: f32 = 304.;
const HEIGHT: f32 = 316.;
/// At rest: the map and its margins, and the most it is high.
const SLIM_WIDTH: f32 = SLIM_MAP + 2. * SLIM_PADDING;
const SLIM_HEIGHT: f32 = 188.;
const SLIM_MAP: f32 = 46.;
const SLIM_PADDING: f32 = 7.;
/// From the window's edges: 12 inside the sheet.
const MARGIN: f32 = 20.;
/// What is left above it for the strip over the note.
const HEADROOM: f32 = 74.;
const PADDING: f32 = 10.;
const TAB_PADDING: f32 = 9.;
const SECTION_ROW: f32 = 23.;
const LINK_ROW: f32 = 43.;
const EVENT_ROW: f32 = 40.;
const MAP_WIDTH: f32 = 74.;
/// How much of a row of the map is ink.
const INK: f32 = 0.66;

const OPENING: u64 = 260;
const CLOSING: u64 = 160;
/// How long one row takes to come in, and how long after the row above it starts.
const ROW_IN: u64 = 300;
const ROW_LAG: u64 = 26;
/// The rows after this one all come in with it.
const LAST_LAG: usize = 11;
const COUNTING: u64 = 620;
const GLIDE: u64 = 340;
const GROWING: u64 = 240;
/// How long the pointer rests on it at rest before it grows, so that one that is only
/// passing does not set it off, and how long after the pointer has gone it shrinks.
const POINTED: u64 = 110;
const LEFT: u64 = 450;
/// How long it stays grown when it was opened or used with the keyboard.
const LOOKED_AT: u64 = 3500;
/// How long after the last change to the note it is looked at again.
const REST: Duration = Duration::from_millis(140);

/// How far apart a file's date and an assistant's change can be and still be one change:
/// the list keeps whole seconds.
const SAME_CHANGE: Duration = Duration::from_secs(3);

/// What the overlay says of a note.
struct Facts {
    note: PathBuf,
    overview: Overview,
    links: Vec<Backlink>,
    /// Newest first.
    events: Vec<Event>,
    /// Whether an assistant made any of them.
    assisted: bool,
}

struct Event {
    at: SystemTime,
    said: SharedString,
    assistant: bool,
}

/// What the facts were worked out from.
struct Source {
    note: PathBuf,
    text: SharedString,
    index: Arc<Index>,
    modified: Option<SystemTime>,
}

impl Source {
    /// The text and the index are held here, so a different one is at a different place
    /// in memory: neither has to be compared.
    fn is(&self, other: &Source) -> bool {
        self.note == other.note
            && self.text.as_ptr() == other.text.as_ptr()
            && self.text.len() == other.text.len()
            && Arc::ptr_eq(&self.index, &other.index)
            && self.modified == other.modified
    }
}

/// The note on its way to a place that was asked for, in rows of the map.
struct Glide {
    from: f32,
    to: f32,
    began: Instant,
    /// Frames still to be drawn once it is there: a block that was not laid out until
    /// now has only now a height to be part of the way down.
    settling: u8,
}

/// The section that was asked for. It stays marked although a later one may be nearer
/// the top, as at the end of a note, until the note is scrolled.
struct Aim {
    section: usize,
    top: Option<usize>,
}

pub(super) struct Info {
    focus: FocusHandle,
    tab: InfoTab,
    previous: InfoTab,
    /// Counts the changes of tab, and says when the last was, for what moves with one.
    turn: u64,
    turned: Instant,
    showing: u64,
    /// It is fading out, and goes when this is done.
    leaving: Option<Task<()>>,
    /// It is grown, or on its way; how far it had got when that last changed, and when.
    grown: bool,
    grown_from: f32,
    grown_at: Option<Instant>,
    pointed: bool,
    /// Grows it or shrinks it in a moment. A later one takes its place.
    resting: Option<Task<()>>,
    source: Option<Source>,
    facts: Option<Rc<Facts>>,
    job: Option<Task<()>>,
    /// The section on show, the one that was before it and how often that has changed.
    section: Option<usize>,
    section_before: Option<usize>,
    section_turn: u64,
    aim: Option<Aim>,
    glide: Option<Glide>,
    rows: ScrollHandle,
    /// Where the map was last painted.
    map: Rc<Cell<Bounds<Pixels>>>,
    /// The map is being dragged: how far down the lens it is held.
    held: Rc<Cell<Option<f32>>>,
}

impl Info {
    fn new(tab: InfoTab, cx: &mut App) -> Info {
        Info {
            focus: cx.focus_handle(),
            tab,
            previous: tab,
            turn: 0,
            turned: Instant::now(),
            showing: 0,
            leaving: None,
            grown: false,
            grown_from: 0.,
            grown_at: None,
            pointed: false,
            resting: None,
            source: None,
            facts: None,
            job: None,
            section: None,
            section_before: None,
            section_turn: 0,
            aim: None,
            glide: None,
            rows: ScrollHandle::new(),
            map: Rc::default(),
            held: Rc::default(),
        }
    }

    /// How far it is from its size at rest, 0, to its whole size, 1, and whether it is
    /// still on its way.
    fn growth(&self) -> (f32, bool) {
        let to = if self.grown { 1. } else { 0. };
        let Some(began) = self.grown_at else {
            return (to, false);
        };
        let part = began.elapsed().as_secs_f32() / motion::moving(GROWING).as_secs_f32();
        if part >= 1. {
            return (to, false);
        }
        let part = ease_out_quint()(part);
        (self.grown_from + (to - self.grown_from) * part, true)
    }

    fn set_grown(&mut self, grown: bool) {
        if self.grown != grown {
            self.grown_from = self.growth().0;
            self.grown = grown;
            self.grown_at = Some(Instant::now());
        }
    }

    /// The rows of the tab on show have only just been put there.
    fn arriving(&self) -> bool {
        let last = ROW_IN + ROW_LAG * LAST_LAG as u64;
        self.turned.elapsed() < motion::moving(last.max(COUNTING))
    }
}

/// Where the map is scrolled to and where the lens is on it, in points from its top.
#[derive(Clone, Copy, Debug, PartialEq)]
struct MapPlace {
    /// From one row to the next.
    pitch: f32,
    /// How far up the map's rows are moved.
    shift: f32,
    lens: f32,
    lens_height: f32,
    /// How many rows the note's view can go down, and how far that takes the lens.
    travel: f32,
    room: f32,
}

/// How far apart the rows of a map are: the narrower it is the closer, so that it keeps
/// its proportions.
fn pitch(width: f32) -> f32 {
    (width / 28.).clamp(1.7, 3.)
}

/// Places a map of `rows` rows in `height` points when those from `top` to `bottom` are
/// on show. A map taller than its space moves up as the note is scrolled, so that the
/// lens is at the foot of the space when the note is at its end.
fn map_place(rows: f32, pitch: f32, height: f32, top: f32, bottom: f32) -> MapPlace {
    let shown = (bottom - top).max(0.);
    let drawn = (rows * pitch).min(height);
    let lens_height = (shown * pitch).max(12.).min(drawn.max(12.));
    let travel = (rows - shown).max(0.);
    let room = (drawn - lens_height).max(0.);
    let part = if travel > 0. {
        (top / travel).clamp(0., 1.)
    } else {
        0.
    };
    let lens = part * room;
    MapPlace {
        pitch,
        shift: (top * pitch - lens).clamp(0., (rows * pitch - drawn).max(0.)),
        lens,
        lens_height,
        travel,
        room,
    }
}

impl MapPlace {
    /// The row at the top of the note's view when the lens is `down` the map.
    fn row(&self, down: f32) -> f32 {
        if self.room > 0. {
            (down / self.room).clamp(0., 1.) * self.travel
        } else {
            0.
        }
    }
}

fn apart(one: SystemTime, other: SystemTime) -> Duration {
    one.duration_since(other)
        .unwrap_or_else(|error| error.duration())
}

/// `1284` as `1,284`.
fn grouped(number: usize) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

fn counted(number: usize, one: &str, many: &str) -> String {
    format!(
        "{} {}",
        grouped(number),
        if number == 1 { one } else { many }
    )
}

/// The rows of a list of `count` that can be seen, and one more at either end.
fn seen(count: usize, height: f32, scroll: &ScrollHandle) -> Range<usize> {
    let top = -f32::from(scroll.offset().y);
    // Before it is first laid out it has no height: the overlay's own is enough.
    let space = f32::from(scroll.bounds().size.height).max(HEIGHT);
    let first = (top / height).floor().max(0.) as usize;
    let last = ((top + space) / height).ceil().max(0.) as usize + 1;
    first.saturating_sub(1).min(count)..last.min(count)
}

impl Workspace {
    // ----- Showing it ------------------------------------------------------------------

    /// The overlay as the window opens: it is there if it was when the app was last used.
    pub(super) fn remembered_info(cx: &mut App) -> Option<Info> {
        let layout = layout::get(cx);
        layout.note_info.then(|| Info::new(layout.info_tab, cx))
    }

    pub(super) fn info_is_open(&self) -> bool {
        self.info
            .as_ref()
            .is_some_and(|info| info.leaving.is_none())
    }

    pub(super) fn toggle_note_info(
        &mut self,
        _: &ToggleNoteInfo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.info_is_open() {
            self.close_note_info(&CloseNoteInfo, window, cx);
            return;
        }
        let tab = self
            .info
            .as_ref()
            .map_or_else(|| layout::get(cx).info_tab, |info| info.tab);
        let mut info = Info::new(tab, cx);
        self.info_showings += 1;
        info.showing = self.info_showings;
        info.grown = true;
        self.info = Some(info);
        self.rest_info(LOOKED_AT, cx);
        self.remember_info(true, cx);
        cx.notify();
    }

    pub(super) fn close_note_info(
        &mut self,
        _: &CloseNoteInfo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(info) = self.info.as_mut().filter(|info| info.leaving.is_none()) else {
            return;
        };
        let had_keyboard = info.focus.contains_focused(window, cx);
        info.glide = None;
        info.resting = None;
        info.held.set(None);
        info.leaving = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(motion::moving(CLOSING))
                .await;
            let _ = this.update(cx, |this, cx| {
                this.info = None;
                cx.notify();
            });
        }));
        if had_keyboard {
            self.keyboard_to_note(window, cx);
        }
        self.remember_info(false, cx);
        cx.notify();
    }

    fn keyboard_to_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.mode == Mode::Edit && matches!(self.sheet, SheetState::Note) {
            self.editor
                .update(cx, |editor, cx| editor.focus(window, cx));
        } else {
            self.focus.focus(window, cx);
        }
    }

    /// A note's own window opens without it and is not remembered.
    fn remember_info(&self, open: bool, cx: &mut Context<Self>) {
        if !self.alone {
            layout::change(cx, |layout| layout.note_info = open);
        }
    }

    /// Has it shrink to the map in `after` milliseconds, unless it is in use by then.
    fn rest_info(&mut self, after: u64, cx: &mut Context<Self>) {
        let Some(info) = self.info.as_mut() else {
            return;
        };
        info.resting = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(motion::lasting(after)).await;
            let _ = this.update(cx, |this, cx| {
                let Some(info) = this.info.as_mut() else {
                    return;
                };
                if info.held.get().is_some() {
                    this.rest_info(LEFT, cx);
                } else if !info.pointed && info.leaving.is_none() {
                    info.set_grown(false);
                    cx.notify();
                }
            });
        }));
    }

    /// It was used with the keyboard: it is grown for as long as it takes to look at.
    fn wake_info(&mut self, cx: &mut Context<Self>) {
        if let Some(info) = self.info.as_mut() {
            info.set_grown(true);
        }
        self.rest_info(LOOKED_AT, cx);
        cx.notify();
    }

    /// The pointer came to it or left it. A key hides the pointer, which counts as its
    /// leaving: one that was for the overlay does not have it shrink at once.
    fn info_pointed_at(&mut self, pointed: bool, by_key: bool, cx: &mut Context<Self>) {
        let Some(info) = self.info.as_mut() else {
            return;
        };
        info.pointed = pointed;
        if !pointed {
            self.rest_info(if by_key { LOOKED_AT } else { LEFT }, cx);
            return;
        }
        info.resting = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(motion::lasting(POINTED))
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Some(info) = this.info.as_mut().filter(|info| info.pointed) {
                    info.set_grown(true);
                    cx.notify();
                }
            });
        }));
    }

    pub(super) fn set_info_tab(
        &mut self,
        action: &SetInfoTab,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.turn_info_to(action.tab, cx);
    }

    fn turn_info_to(&mut self, tab: InfoTab, cx: &mut Context<Self>) {
        let Some(info) = self.info.as_mut().filter(|info| info.tab != tab) else {
            return;
        };
        info.previous = std::mem::replace(&mut info.tab, tab);
        info.turn += 1;
        info.turned = Instant::now();
        info.rows = ScrollHandle::new();
        info.held.set(None);
        if !self.alone {
            layout::change(cx, |layout| layout.info_tab = tab);
        }
        cx.notify();
    }

    fn step_info_tab(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(info) = &self.info else {
            return;
        };
        let all = InfoTab::ALL;
        let at = all.iter().position(|tab| *tab == info.tab).unwrap_or(0);
        let to = if forward { at + 1 } else { at + all.len() - 1 };
        self.turn_info_to(all[to % all.len()], cx);
        self.wake_info(cx);
    }

    pub(super) fn next_info_tab(
        &mut self,
        _: &NextInfoTab,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_info_tab(true, cx);
    }

    pub(super) fn previous_info_tab(
        &mut self,
        _: &PreviousInfoTab,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_info_tab(false, cx);
    }

    // ----- What it says ----------------------------------------------------------------

    /// Looks at the note again if it, or what links to it, has changed since.
    fn refresh_info(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = &self.doc else {
            return;
        };
        let listed = self.library.note_at(&doc.rel);
        let modified = listed.map(|note| note.modified);
        let created = listed.and_then(|note| note.created);
        let now = Source {
            note: doc.rel.clone(),
            text: self.text.clone(),
            index: self.index.clone(),
            modified,
        };
        let data_dir = Session::global(cx).data_dir.clone();
        let Some(info) = self.info.as_mut() else {
            return;
        };
        if info.source.as_ref().is_some_and(|source| source.is(&now)) {
            return;
        }
        let same_note = info
            .facts
            .as_ref()
            .is_some_and(|facts| facts.note == now.note);
        if !same_note {
            info.facts = None;
            info.section = None;
            info.section_before = None;
            info.aim = None;
            info.glide = None;
        }
        let (note, text, index) = (now.note.clone(), now.text.clone(), now.index.clone());
        info.source = Some(now);
        // Dropping the last job stops it, so this waits for a pause in the typing.
        info.job = Some(cx.spawn(async move |this, cx| {
            if same_note {
                cx.background_executor().timer(REST).await;
            }
            let facts = cx
                .background_spawn(async move {
                    let changes = activity::recent(&data_dir, usize::MAX).unwrap_or_else(|error| {
                        eprintln!("russmd: {error}");
                        Vec::new()
                    });
                    let changes = activity::of_note(changes, &note);
                    let assisted = !changes.is_empty();
                    let made_by_assistant = changes
                        .iter()
                        .any(|entry| entry.change == activity::Change::Created);
                    let mut events: Vec<Event> = changes
                        .into_iter()
                        .map(|entry| Event {
                            at: UNIX_EPOCH + Duration::from_secs(entry.at.max(0) as u64),
                            said: format!("{} {}", entry.assistant, entry.change.to_this_note())
                                .into(),
                            assistant: true,
                        })
                        .collect();
                    let dated = |at: Option<SystemTime>, said: &'static str| {
                        at.map(|at| Event {
                            at,
                            said: said.into(),
                            assistant: false,
                        })
                    };
                    // An assistant's change is an edit, and a note it made was created then:
                    // neither is said twice.
                    let by_assistant = modified.is_some_and(|modified| {
                        events
                            .iter()
                            .any(|event| apart(event.at, modified) < SAME_CHANGE)
                    });
                    if !by_assistant {
                        events.extend(dated(modified, "Last edited"));
                    }
                    if !made_by_assistant {
                        events.extend(dated(created, "Created"));
                    }
                    events.sort_by_key(|event| std::cmp::Reverse(event.at));
                    Facts {
                        overview: Overview::of(&text),
                        links: index.backlinks(&note),
                        events,
                        assisted,
                        note,
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Some(info) = this.info.as_mut() {
                    if !same_note {
                        info.turned = Instant::now();
                        info.turn += 1;
                        info.previous = info.tab;
                    }
                    info.facts = Some(Rc::new(facts));
                    cx.notify();
                }
            });
        }));
    }

    // ----- Where the note is, and going to a place in it -------------------------------

    /// The bytes of the note at the top and at the foot of the view it is in.
    fn on_show(&self, cx: &App) -> Option<Range<usize>> {
        if self.mode == Mode::Read && self.read_show == super::reading::Show::Reader {
            return self.read_span(cx);
        }
        if Session::global(cx).settings.editor_style() == EditorStyle::Inline {
            return self.inline.read(cx).span();
        }
        let editor = self.editor.read(cx);
        let line = f64::from(f32::from(editor.line_height()?)).max(1.);
        let height = f64::from(f32::from(editor.input_bounds().size.height));
        let top = -editor.scroll_y_f64();
        let map = editor.display_map();
        let place = |y: f64| {
            let row = (y / line).max(0.) as usize;
            if row >= map.display_row_count() {
                self.text.len()
            } else {
                map.display_row_column_to_offset(row, 0)
            }
        };
        Some(place(top)..place(top + height))
    }

    /// Scrolls the note so that `at` is at the top of its view. The caret stays where it
    /// is, as it does when the note is scrolled by hand.
    fn show_place(&mut self, at: usize, cx: &mut Context<Self>) {
        let mut at = at.min(self.text.len());
        while !self.text.is_char_boundary(at) {
            at -= 1;
        }
        if self.mode == Mode::Read && self.read_show == super::reading::Show::Reader {
            self.show_read_place(at, cx);
        } else if Session::global(cx).settings.editor_style() == EditorStyle::Inline {
            self.inline.update(cx, |inline, cx| {
                let within = inline.within(at);
                inline.scroll_to(inline::Anchor { at, within }, cx);
            });
        } else {
            self.editor.update(cx, |editor, cx| {
                let Some(line) = editor.line_height() else {
                    return;
                };
                let line = f64::from(f32::from(line));
                let row = editor.display_map().offset_to_display_row(at, false);
                let height = f64::from(f32::from(editor.input_bounds().size.height));
                let lowest = (editor.content_height_f64() - height).max(0.);
                editor.set_scroll_y_f64(-(row as f64 * line).min(lowest), cx);
            });
        }
    }

    fn show_read_place(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some((offset, _)) = self.read_place(at, cx) else {
            return;
        };
        self.read_scroll = None;
        self.reader.read(cx).list_state().scroll_to(offset);
        cx.notify();
    }

    /// Starts the note on its way to `row` of the map.
    fn glide_to(&mut self, row: f32, section: Option<usize>, cx: &mut Context<Self>) {
        let shown = self.on_show(cx);
        let Some(info) = self.info.as_mut() else {
            return;
        };
        let Some(facts) = info.facts.clone() else {
            return;
        };
        let from = shown.map_or(row, |shown| facts.overview.row_of(shown.start));
        info.glide = Some(Glide {
            from,
            to: row,
            began: Instant::now(),
            settling: 3,
        });
        info.aim = section.map(|section| Aim { section, top: None });
        if let Some(section) = section {
            self.mark_section(Some(section), cx);
        }
        cx.notify();
    }

    /// Takes the note a step on its way. Called as the window is drawn.
    fn advance_glide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(info) = self.info.as_mut() else {
            return;
        };
        let (Some(glide), Some(facts)) = (info.glide.as_mut(), info.facts.clone()) else {
            return;
        };
        let part = if motion::still() {
            1.
        } else {
            (glide.began.elapsed().as_secs_f32() / motion::moving(GLIDE).as_secs_f32()).min(1.)
        };
        let row = if part < 1. {
            glide.from + (glide.to - glide.from) * ease_out_quint()(part)
        } else {
            glide.settling = glide.settling.saturating_sub(1);
            glide.to
        };
        let done = part >= 1. && glide.settling == 0;
        self.show_place(facts.overview.place_of(row), cx);
        if done {
            let top = self.on_show(cx).map(|shown| shown.start);
            if let Some(info) = self.info.as_mut() {
                info.glide = None;
                if let Some(aim) = info.aim.as_mut() {
                    aim.top = top;
                }
            }
        }
        window.request_animation_frame();
    }

    pub(super) fn go_to_place(
        &mut self,
        action: &GoToPlace,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(facts) = self.info.as_ref().and_then(|info| info.facts.clone()) else {
            return;
        };
        let overview = &facts.overview;
        if let Some(heading) = overview.headings.get(action.section) {
            let row = overview.row_of(heading.range.start);
            self.glide_to(row, Some(action.section), cx);
        }
    }

    fn step_section(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(info) = self
            .info
            .as_ref()
            .filter(|info| info.tab == InfoTab::Contents)
        else {
            return;
        };
        let count = info
            .facts
            .as_ref()
            .map_or(0, |facts| facts.overview.headings.len());
        let to = match (info.section, forward) {
            (None, true) => 0,
            (None, false) => return,
            (Some(at), true) => at + 1,
            (Some(at), false) => at.saturating_sub(1),
        };
        if to < count
            && let Some(facts) = info.facts.clone()
        {
            let row = facts
                .overview
                .row_of(facts.overview.headings[to].range.start);
            self.glide_to(row, Some(to), cx);
            self.wake_info(cx);
        }
    }

    pub(super) fn next_section(&mut self, _: &NextSection, _: &mut Window, cx: &mut Context<Self>) {
        self.step_section(true, cx);
    }

    pub(super) fn previous_section(
        &mut self,
        _: &PreviousSection,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_section(false, cx);
    }

    pub(super) fn open_backlink(
        &mut self,
        action: &OpenBacklink,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let jump = Jump::Line {
            line: action.line,
            column: 0..0,
        };
        self.go_to_note(action.note.clone(), Some(jump), window, cx);
    }

    /// The section on show, from where the note is: the last to begin above the top of
    /// the view, or just under it.
    fn section_on_show(&self, shown: &Range<usize>) -> Option<usize> {
        let info = self.info.as_ref()?;
        if let Some(aim) = &info.aim
            && (info.glide.is_some() || aim.top.is_none_or(|top| top == shown.start))
        {
            return Some(aim.section);
        }
        let overview = &info.facts.as_ref()?.overview;
        let row = overview.row_of(shown.start) + 1.5;
        overview.heading_at(overview.place_of(row))
    }

    /// Moves the mark to a section, and keeps its row in view in the list.
    fn mark_section(&mut self, section: Option<usize>, cx: &mut Context<Self>) {
        let Some(info) = self.info.as_mut().filter(|info| info.section != section) else {
            return;
        };
        info.section_before = std::mem::replace(&mut info.section, section);
        info.section_turn += 1;
        if let Some(section) = section {
            let space = f32::from(info.rows.bounds().size.height);
            let top = section as f32 * SECTION_ROW;
            let offset = -f32::from(info.rows.offset().y);
            let to = if top < offset + SECTION_ROW {
                top - SECTION_ROW
            } else if top + 2. * SECTION_ROW > offset + space {
                top + 2. * SECTION_ROW - space
            } else {
                offset
            };
            let lowest = f32::from(info.rows.max_offset().y).max(0.);
            info.rows
                .set_offset(point(px(0.), px(-to.clamp(0., lowest))));
        }
        cx.notify();
    }

    // ----- The map ---------------------------------------------------------------------

    fn map_now(&self, bounds: Bounds<Pixels>, cx: &App) -> Option<(Rc<Facts>, MapPlace)> {
        let info = self.info.as_ref()?;
        let facts = info.facts.clone()?;
        let shown = self.on_show(cx)?;
        let overview = &facts.overview;
        let place = map_place(
            overview.rows.len() as f32,
            pitch(f32::from(bounds.size.width)),
            f32::from(bounds.size.height),
            overview.row_of(shown.start),
            overview.row_of(shown.end),
        );
        Some((facts, place))
    }

    /// The mouse went down on the map. On the lens it takes hold of it; anywhere else the
    /// note goes there, and the lens is then held by its middle.
    fn map_pressed(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        let Some((_, place)) = self
            .info
            .as_ref()
            .map(|info| info.map.get())
            .and_then(|map| self.map_now(map, cx))
        else {
            return;
        };
        let Some(info) = self.info.as_mut() else {
            return;
        };
        let down = f32::from(event.position.y - info.map.get().top());
        let on_lens = (place.lens..=place.lens + place.lens_height).contains(&down);
        let hold = if on_lens {
            down - place.lens
        } else {
            place.lens_height / 2.
        };
        info.held.set(Some(hold));
        info.aim = None;
        if !on_lens {
            self.glide_to(place.row(down - hold), None, cx);
        }
    }

    fn map_dragged(&mut self, to: Pixels, cx: &mut Context<Self>) {
        let Some((facts, place)) = self
            .info
            .as_ref()
            .map(|info| info.map.get())
            .and_then(|map| self.map_now(map, cx))
        else {
            return;
        };
        let Some(info) = self.info.as_mut() else {
            return;
        };
        let Some(hold) = info.held.get() else {
            return;
        };
        info.glide = None;
        info.aim = None;
        let down = f32::from(to - info.map.get().top()) - hold;
        self.show_place(facts.overview.place_of(place.row(down)), cx);
        cx.notify();
    }

    /// Paints the map, `drawn` of the way in, with the lens over what is on show.
    fn paint_map(
        &self,
        bounds: Bounds<Pixels>,
        drawn: f32,
        palette: &Palette,
        window: &mut Window,
        cx: &App,
    ) {
        let Some((facts, place)) = self.map_now(bounds, cx) else {
            return;
        };
        let overview = &facts.overview;
        let section = self
            .info
            .as_ref()
            .and_then(|info| info.section)
            .and_then(|section| overview.headings.get(section))
            .map(|heading| heading.range.start);
        let step = f32::from(bounds.size.width) / COLUMNS as f32;
        let height = f32::from(bounds.size.height);
        let first = (place.shift / place.pitch).floor().max(0.) as usize;
        let last = ((place.shift + height) / place.pitch).ceil() as usize;
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            let lens = Bounds::new(
                point(bounds.left(), bounds.top() + px(place.lens)),
                size(bounds.size.width, px(place.lens_height)),
            );
            let edge = fill(lens, palette.current_match.opacity(drawn)).corner_radii(px(5.));
            window.paint_quad(edge);
            let inside = Bounds::new(
                lens.origin + point(px(1.), px(1.)),
                size(lens.size.width - px(2.), lens.size.height - px(2.)),
            );
            window.paint_quad(fill(inside, palette.raised).corner_radii(px(4.)));
            window
                .paint_quad(fill(inside, palette.accent_wash.opacity(drawn)).corner_radii(px(4.)));
            let rows = overview.rows.iter().enumerate();
            for (index, row) in rows.take(last).skip(first) {
                let y = index as f32 * place.pitch - place.shift;
                // It is written in from the top, each row from its left.
                let part = ((drawn * 1.8 - y / height.max(1.) * 0.8).clamp(0., 1.)).powi(2);
                if part <= 0. {
                    break;
                }
                let marked = section == Some(row.at);
                for run in &row.runs {
                    let colour = if marked {
                        palette.accent
                    } else {
                        ink(run.ink, palette)
                    };
                    let thick = place.pitch
                        * match run.ink {
                            Ink::Heading => 0.87,
                            Ink::Picture => 1.,
                            _ => INK,
                        };
                    let left = f32::from(run.start) * step;
                    let run = Bounds::new(
                        bounds.origin + point(px(2. + left * 0.95), px(y + 0.5)),
                        size(px(f32::from(run.len) * step * 0.95 * part), px(thick)),
                    );
                    window.paint_quad(fill(run, colour).corner_radii(px(0.75)));
                }
            }
        });
    }

    fn render_map(
        &self,
        info: &Info,
        id: &'static str,
        width: f32,
        coming: bool,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let place = info.map.clone();
        let held = info.held.clone();
        let this = cx.weak_entity();
        let palette = palette.clone();
        let picture = move |drawn: f32| {
            let (place, held, this, palette) =
                (place.clone(), held.clone(), this.clone(), palette.clone());
            canvas(
                move |bounds, _, _| place.set(bounds),
                move |bounds, _, window, cx| {
                    let Some(workspace) = this.upgrade() else {
                        return;
                    };
                    let on_show = {
                        let workspace = workspace.read(cx);
                        workspace.paint_map(bounds, drawn, &palette, window, cx);
                        workspace.on_show(cx).map(|shown| {
                            let section = workspace.section_on_show(&shown);
                            let marked = workspace.info.as_ref().and_then(|info| info.section);
                            (section, section != marked)
                        })
                    };
                    // The note has been scrolled into another section: the mark follows
                    // in the next frame.
                    if let Some((section, true)) = on_show {
                        let this = this.clone();
                        cx.defer(move |cx| {
                            let _ = this.update(cx, |this, cx| this.mark_section(section, cx));
                        });
                    }
                    // A drag goes on wherever the pointer is taken.
                    window.on_mouse_event({
                        let (held, this) = (held.clone(), this.clone());
                        move |event: &MouseMoveEvent, phase, _, cx| {
                            if !phase.bubble() || held.get().is_none() {
                                return;
                            }
                            if event.pressed_button != Some(MouseButton::Left) {
                                held.set(None);
                                return;
                            }
                            let _ = this.update(cx, |this, cx| {
                                this.map_dragged(event.position.y, cx);
                            });
                        }
                    });
                    window.on_mouse_event({
                        let held = held.clone();
                        move |_: &MouseUpEvent, _, _, _| held.set(None)
                    });
                },
            )
            .size_full()
        };
        let map = div()
            .id(id)
            .role(Role::Image)
            .aria_label("Map of the note")
            .flex_none()
            .w(px(width))
            .h_full()
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event, _, cx| this.map_pressed(event, cx)),
            );
        if coming && !motion::still() {
            map.with_animation(
                SharedString::from(format!("{id}-in-{}", info.turn)),
                Animation::new(motion::moving(COUNTING)),
                move |map, delta| map.child(picture(delta)),
            )
            .into_any_element()
        } else {
            map.child(picture(1.)).into_any_element()
        }
    }

    // ----- Drawing it ------------------------------------------------------------------

    /// The button on the strip above the note.
    pub(super) fn render_info_button(&self, palette: &Palette) -> impl IntoElement + use<> {
        let hover = palette.hover;
        let open = self.info_is_open();
        div()
            .id("note-info")
            .role(Role::Button)
            .aria_label("Note info")
            .aria_selected(open)
            .ml(px(4.))
            .size(px(28.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(7.))
            .when(open, |button| button.bg(palette.selection))
            .hover(move |style| style.bg(hover))
            .child(icon(Icon::Info, 16., palette.secondary))
            .tooltip(tip::keyed("Note info", ToggleNoteInfo))
            .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleNoteInfo), cx))
    }

    pub(super) fn render_info(
        &mut self,
        palette: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        // It waits while something that is not a note is on the sheet.
        if self.info.is_none() || !self.has_note_menu() {
            return None;
        }
        self.refresh_info(cx);
        self.advance_glide(window, cx);
        let info = self.info.as_ref()?;
        let height = (f32::from(window.viewport_size().height) - MARGIN - HEADROOM).min(HEIGHT);
        let (growth, growing) = info.growth();
        if growing {
            window.request_animation_frame();
        }
        let rows = info.facts.as_ref()?.overview.rows.len() as f32;
        let slim_height = (rows * pitch(SLIM_MAP) + 2. * SLIM_PADDING)
            .clamp(44., SLIM_HEIGHT)
            .min(height);
        // With Reduce Motion it is at its new size at once, and only what is in it fades.
        let size = if motion::still() {
            f32::from(u8::from(info.grown))
        } else {
            growth
        };
        let between = |slim: f32, whole: f32| px(slim + (whole - slim) * size);

        // Both are laid out at their own size from the corner that does not move, and the
        // panel's edge uncovers the one and closes over the other.
        let whole = (growth > 0.).then(|| {
            let mut body = div().relative().flex_1().min_h_0();
            // The tab that was there goes as the rows of the other come in.
            let turning = info.previous != info.tab && info.turned.elapsed() < motion::moving(130);
            if turning {
                let went = self.render_info_tab(info, info.previous, false, palette, cx);
                body = body.child(div().absolute().inset_0().child(went).with_animation(
                    ("info-tab-out", info.turn),
                    Animation::new(motion::moving(120)),
                    |went, delta| went.opacity(1. - delta),
                ));
            }
            div()
                .absolute()
                .right_0()
                .bottom_0()
                .w(px(WIDTH))
                .h(px(height))
                .flex()
                .flex_col()
                .opacity(((growth - 0.3) / 0.7).clamp(0., 1.))
                .child(self.render_info_header(info, palette, window))
                .child(body.child(self.render_info_tab(info, info.tab, true, palette, cx)))
        });
        let slim = (growth < 1.).then(|| {
            div()
                .absolute()
                .right(px(SLIM_PADDING))
                .bottom(px(SLIM_PADDING))
                .h(px(slim_height - 2. * SLIM_PADDING))
                .opacity((1. - growth * 2.).clamp(0., 1.))
                .child(self.render_map(
                    info,
                    "note-map-slim",
                    SLIM_MAP,
                    info.arriving(),
                    palette,
                    cx,
                ))
        });

        let panel = div()
            .id("note-info-panel")
            .role(Role::Group)
            .aria_label("Note info")
            .key_context(INFO_CONTEXT)
            .track_focus(&info.focus)
            .occlude()
            .on_hover(cx.listener(|this, pointed, window, cx| {
                this.info_pointed_at(*pointed, window.last_input_was_keyboard(), cx);
            }))
            .absolute()
            .right(px(MARGIN))
            .bottom(px(MARGIN))
            .w(between(SLIM_WIDTH, WIDTH))
            .h(between(slim_height, height))
            .overflow_hidden()
            .rounded(between(11., 14.))
            .bg(palette.raised)
            .shadow(palette.overlay_shadow())
            .text_color(palette.fg)
            .children(whole)
            .children(slim);
        let leaving = info.leaving.is_some();
        let still = motion::still();
        let (id, length) = if leaving {
            ("note-info-out", CLOSING)
        } else {
            ("note-info-in", OPENING)
        };
        Some(
            panel
                .with_animation(
                    (id, info.showing),
                    Animation::new(motion::moving(length)).with_easing(ease_out_quint()),
                    move |panel, delta| {
                        let shown = if leaving { 1. - delta } else { delta };
                        let drop = if still { 0. } else { 22. * (1. - shown) };
                        panel.opacity(shown).bottom(px(MARGIN - drop))
                    },
                )
                .into_any_element(),
        )
    }

    /// The four tabs, as the switch above the note is drawn, and the button that closes it.
    fn render_info_header(
        &self,
        info: &Info,
        palette: &Palette,
        window: &mut Window,
    ) -> impl IntoElement + use<> {
        let mut left = SWITCH_INSET;
        let tabs = InfoTab::ALL.map(|tab| {
            let width =
                segment_width(tab.label(), palette, window) - 2. * (SEGMENT_PADDING - TAB_PADDING);
            let place = (left, width);
            left += width;
            (tab, place)
        });
        let place = |wanted: InfoTab| {
            tabs.iter()
                .find(|(tab, _)| *tab == wanted)
                .map_or((SWITCH_INSET, 0.), |(_, place)| *place)
        };
        let (to_left, to_width) = place(info.tab);
        let (from_left, from_width) = place(info.previous);
        let still = motion::still();
        let raised = div()
            .absolute()
            .top(px(SWITCH_INSET))
            .bottom(px(SWITCH_INSET))
            .rounded(px(6.))
            .bg(palette.bg)
            .shadow(palette.control_shadow())
            .with_animation(
                ("info-tabs", info.turn),
                Animation::new(motion::moving(220)).with_easing(ease_out_quint()),
                move |raised, delta| {
                    let part = if still { 1. } else { delta };
                    raised
                        .left(px(from_left + (to_left - from_left) * part))
                        .w(px(from_width + (to_width - from_width) * part))
                },
            );
        let hover = palette.hover;
        div()
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .px(px(PADDING))
            .pt(px(PADDING))
            .pb(px(8.))
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_none()
                    .p(px(SWITCH_INSET))
                    .rounded(px(8.))
                    .bg(palette.field)
                    .child(raised)
                    .children(tabs.map(|(tab, _)| {
                        segment_label(tab.label(), tab == info.tab, palette)
                            .px(px(TAB_PADDING))
                            .on_click(move |_, window, cx| {
                                window.dispatch_action(Box::new(SetInfoTab { tab }), cx)
                            })
                    })),
            )
            .child(
                div()
                    .id("note-info-close")
                    .role(Role::Button)
                    .aria_label("Close")
                    .size(px(24.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(6.))
                    .hover(move |style| style.bg(hover))
                    .child(icon(Icon::Close, 13., palette.secondary))
                    .tooltip(tip::keyed("Close", ToggleNoteInfo))
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(CloseNoteInfo), cx)),
            )
    }

    fn render_info_tab(
        &self,
        info: &Info,
        tab: InfoTab,
        coming: bool,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(facts) = info.facts.clone() else {
            return div().into_any_element();
        };
        let coming = coming && info.arriving();
        match tab {
            InfoTab::Contents => self.render_contents(info, &facts, coming, palette, cx),
            InfoTab::Stats => render_stats(info, &facts, coming, palette),
            InfoTab::Links => self.render_links(info, &facts, coming, palette),
            InfoTab::History => self.render_history(info, &facts, coming, palette),
        }
    }

    fn render_contents(
        &self,
        info: &Info,
        facts: &Facts,
        coming: bool,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let headings = &facts.overview.headings;
        let shallowest = headings.iter().map(|heading| heading.level).min();
        let shallowest = shallowest.unwrap_or(1);
        let count = headings.len();
        let mark = info
            .section
            .filter(|section| *section < count)
            .map(|section| {
                let to = section as f32 * SECTION_ROW;
                let from = info
                    .section_before
                    .map_or(to, |section| section as f32 * SECTION_ROW);
                let still = motion::still();
                div()
                    .absolute()
                    .left_0()
                    .w(px(2.))
                    .h(px(SECTION_ROW - 8.))
                    .rounded(px(1.))
                    .bg(palette.accent)
                    .with_animation(
                        ("info-section", info.section_turn),
                        Animation::new(motion::moving(240)).with_easing(ease_out_quint()),
                        move |mark, delta| {
                            let part = if still { 1. } else { delta };
                            mark.top(px(3.5 + from + (to - from) * part))
                        },
                    )
            });
        let rows = seen(count, SECTION_ROW, &info.rows).map(|index| {
            let heading = &headings[index];
            let current = info.section == Some(index);
            let hover = palette.hover;
            let depth = f32::from(heading.level - shallowest).min(4.);
            let row = div()
                .id(("info-heading", index))
                .role(Role::Button)
                .aria_label(SharedString::from(heading.text.clone()))
                .aria_selected(current)
                .h(px(SECTION_ROW - 1.))
                .ml(px(8.))
                .pl(px(8. + depth * 11.))
                .pr(px(6.))
                .flex()
                .items_center()
                .rounded(px(6.))
                .hover(move |style| style.bg(hover))
                .text_size(px(if depth == 0. { 12.5 } else { 12. }))
                .when(depth == 0. || current, |row| {
                    row.font_weight(FontWeight::MEDIUM)
                })
                .text_color(if current {
                    palette.fg
                } else {
                    palette.secondary
                })
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .child(if heading.text.is_empty() {
                            "Untitled".to_owned()
                        } else {
                            heading.text.clone()
                        }),
                )
                .on_click(move |_, window, cx| {
                    window.dispatch_action(Box::new(GoToPlace { section: index }), cx)
                });
            placed(index, SECTION_ROW, arrive(row, index, info, coming))
        });
        let list = scroller("info-contents", &info.rows).child(
            div()
                .relative()
                .h(px(count as f32 * SECTION_ROW))
                .child(
                    div()
                        .absolute()
                        .left(px(0.5))
                        .top(px(4.))
                        .bottom(px(4.))
                        .w(px(1.))
                        .bg(palette.hairline),
                )
                .children(mark)
                .children(rows),
        );
        div()
            .size_full()
            .flex()
            .gap(px(10.))
            .pl(px(PADDING))
            .pr(px(PADDING))
            .pb(px(PADDING))
            .child(if count == 0 {
                nothing("No headings in this note", palette).into_any_element()
            } else {
                list.into_any_element()
            })
            .child(self.render_map(info, "note-map", MAP_WIDTH, coming, palette, cx))
            .into_any_element()
    }

    fn render_links(
        &self,
        info: &Info,
        facts: &Facts,
        coming: bool,
        palette: &Palette,
    ) -> AnyElement {
        let page = page();
        if facts.links.is_empty() {
            let said = if self.indexed {
                "No other note links to this one"
            } else {
                "Reading the notes…"
            };
            return page.child(nothing(said, palette)).into_any_element();
        }
        let count = facts.links.len();
        let rows = seen(count, LINK_ROW, &info.rows).map(|index| {
            let link = &facts.links[index];
            let (note, line) = (link.from.clone(), link.line);
            let hover = palette.hover;
            let row = div()
                .id(("info-link", index))
                .role(Role::Button)
                .aria_label(SharedString::from(link.title.clone()))
                .h(px(LINK_ROW - 3.))
                .px(px(8.))
                .flex()
                .flex_col()
                .justify_center()
                .gap(px(1.))
                .rounded(px(8.))
                .hover(move |style| style.bg(hover))
                .child(
                    div()
                        .truncate()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::MEDIUM)
                        .child(link.title.clone()),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(11.5))
                        .text_color(palette.muted)
                        .child(plain_line(&link.text)),
                )
                .on_click(move |_, window, cx| {
                    let note = note.clone();
                    window.dispatch_action(Box::new(OpenBacklink { note, line }), cx)
                });
            placed(index, LINK_ROW, arrive(row, index + 1, info, coming))
        });
        page.child(arrive(
            heading(
                &counted(count, "link to this note", "links to this note"),
                palette,
            ),
            0,
            info,
            coming,
        ))
        .child(
            scroller("info-links", &info.rows).mx(px(-8.)).child(
                div()
                    .relative()
                    .h(px(count as f32 * LINK_ROW))
                    .children(rows),
            ),
        )
        .into_any_element()
    }

    fn render_history(
        &self,
        info: &Info,
        facts: &Facts,
        coming: bool,
        palette: &Palette,
    ) -> AnyElement {
        let count = facts.events.len();
        let rows = seen(count, EVENT_ROW, &info.rows).map(|index| {
            let event = &facts.events[index];
            let when = dates::local(event.at)
                .map(|when| {
                    let day = dates::relative_day(when.date, self.today);
                    format!("{day}, {:02}:{:02}", when.hour, when.minute)
                })
                .unwrap_or_default();
            let mark = if event.assistant {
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
                    .bg(palette.raised)
                    .border_2()
                    .border_color(palette.muted)
            };
            let row = div()
                .h(px(EVENT_ROW))
                .flex()
                .gap(px(9.))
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
                                .when(index + 1 < count, |line| line.bottom_0())
                                .when(index + 1 == count, |line| line.h(px(18.)))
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
                        .child(
                            div()
                                .truncate()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::MEDIUM)
                                .child(event.said.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(palette.muted)
                                .child(when),
                        ),
                );
            placed(index, EVENT_ROW, arrive(row, index, info, coming))
        });
        page()
            .child(
                scroller("info-history", &info.rows).child(
                    div()
                        .relative()
                        .h(px(count as f32 * EVENT_ROW))
                        .children(rows),
                ),
            )
            .when(!facts.assisted, |page| {
                page.child(
                    div()
                        .flex_none()
                        .pt(px(8.))
                        .text_size(px(12.))
                        .text_color(palette.muted)
                        .child("No AI assistant has changed this note"),
                )
            })
            .into_any_element()
    }
}

// ----- Small pieces ----------------------------------------------------------------------

fn ink(ink: Ink, palette: &Palette) -> Hsla {
    match ink {
        Ink::Heading => palette.fg.opacity(0.85),
        Ink::Text | Ink::Open => palette.muted.opacity(0.55),
        Ink::Quiet => palette.muted.opacity(0.3),
        Ink::Link => palette.accent.opacity(0.75),
        Ink::Done => palette.accent,
        Ink::Code => palette.code_colours[0].opacity(0.45),
        Ink::Keyword => palette.code_colours[1].opacity(0.75),
        Ink::Function => palette.code_colours[2].opacity(0.75),
        Ink::Type => palette.code_colours[3].opacity(0.75),
        Ink::String => palette.code_colours[4].opacity(0.75),
        Ink::Picture => palette.muted.opacity(0.22),
    }
}

fn page() -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .px(px(PADDING + 2.))
        .pb(px(PADDING))
}

fn scroller(id: &'static str, scroll: &ScrollHandle) -> gpui_kit::Stateful<Div> {
    div()
        .id(id)
        .flex_1()
        .min_w_0()
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(scroll)
}

fn placed(index: usize, height: f32, row: AnyElement) -> Div {
    div()
        .absolute()
        .left_0()
        .right_0()
        .top(px(index as f32 * height))
        .child(row)
}

fn heading(said: &str, palette: &Palette) -> Div {
    div()
        .flex_none()
        .pb(px(6.))
        .text_size(px(12.))
        .text_color(palette.secondary)
        .child(said.to_owned())
}

fn nothing(said: &'static str, palette: &Palette) -> Div {
    div()
        .flex_1()
        .flex()
        .items_center()
        .justify_center()
        .text_center()
        .text_size(px(13.))
        .text_color(palette.muted)
        .child(said)
}

/// Brings a row in after those above it: up a little, and out of nothing. With Reduce
/// Motion they all fade in together.
fn arrive(
    row: impl IntoElement + Styled + 'static,
    index: usize,
    info: &Info,
    coming: bool,
) -> AnyElement {
    if !coming {
        return row.into_any_element();
    }
    let still = motion::still();
    let lag = if still {
        0
    } else {
        ROW_LAG * index.min(LAST_LAG) as u64
    };
    let whole = (ROW_IN + lag) as f32;
    let id = SharedString::from(format!("info-row-{}-{index}", info.turn));
    row.with_animation(
        id,
        Animation::new(motion::moving(ROW_IN + lag)),
        move |row, delta| {
            let part = ((delta * whole - lag as f32) / ROW_IN as f32).clamp(0., 1.);
            let part = ease_out_quint()(part);
            let row = row.opacity(part);
            if still {
                row
            } else {
                row.relative().top(px(10. * (1. - part)))
            }
        },
    )
    .into_any_element()
}

/// A figure that counts up to itself as it comes in.
fn figure(
    id: &'static str,
    number: usize,
    info: &Info,
    coming: bool,
    build: impl Fn(String) -> Div + 'static,
) -> AnyElement {
    if !coming || motion::still() {
        return build(grouped(number)).into_any_element();
    }
    div()
        .with_animation(
            SharedString::from(format!("{id}-{}", info.turn)),
            Animation::new(motion::moving(COUNTING)).with_easing(ease_out_quint()),
            move |place, delta| {
                let now = (number as f32 * delta).round() as usize;
                place.child(build(grouped(now.min(number))))
            },
        )
        .into_any_element()
}

fn render_stats(info: &Info, facts: &Facts, coming: bool, palette: &Palette) -> AnyElement {
    let figures = facts.overview.figures;
    let (muted, secondary) = (palette.muted, palette.secondary);
    let words = div()
        .flex()
        .items_baseline()
        .gap(px(8.))
        .child(figure("info-words", figures.words, info, coming, |said| {
            div()
                .font_family(SERIF)
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(42.))
                .line_height(relative(1.1))
                .child(said)
        }))
        .child(
            div()
                .text_size(px(13.))
                .text_color(secondary)
                .child(if figures.words == 1 { "word" } else { "words" }),
        );
    let small = |id: &'static str, number: usize, one: &'static str, many: &'static str| {
        div()
            .flex_1()
            .px(px(11.))
            .py(px(8.))
            .rounded(px(10.))
            .bg(palette.code_background)
            .child(figure(id, number, info, coming, |said| {
                div()
                    .font_family(SERIF)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(18.))
                    .line_height(relative(1.2))
                    .child(said)
            }))
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(muted)
                    .child(if number == 1 { one } else { many }),
            )
    };
    let sections = facts.overview.headings.len();
    let pair = || div().flex().gap(px(6.));
    let tasks = (figures.tasks > 0).then(|| {
        let part = figures.done as f32 / figures.tasks as f32;
        let bar = div().h_full().rounded_full().bg(palette.accent);
        let bar = if coming && !motion::still() {
            bar.with_animation(
                ("info-tasks", info.turn),
                Animation::new(motion::moving(COUNTING)).with_easing(ease_out_quint()),
                move |bar, delta| bar.w(relative(part * delta)),
            )
            .into_any_element()
        } else {
            bar.w(relative(part)).into_any_element()
        };
        div()
            .pt(px(4.))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .pb(px(7.))
                    .text_size(px(12.))
                    .text_color(secondary)
                    .child("Tasks done")
                    .child(format!(
                        "{} of {}",
                        grouped(figures.done),
                        grouped(figures.tasks)
                    )),
            )
            .child(
                div()
                    .h(px(6.))
                    .rounded_full()
                    .overflow_hidden()
                    .bg(palette.field)
                    .child(bar),
            )
    });
    page()
        .gap(px(6.))
        .child(arrive(words.pb(px(2.)), 0, info, coming))
        .child(arrive(
            pair()
                .child(small(
                    "info-minutes",
                    figures.minutes,
                    "minute to read",
                    "minutes to read",
                ))
                .child(small(
                    "info-characters",
                    figures.characters,
                    "character",
                    "characters",
                )),
            2,
            info,
            coming,
        ))
        .child(arrive(
            pair()
                .child(small("info-sections", sections, "section", "sections"))
                .child(small(
                    "info-links-out",
                    figures.links,
                    "link in it",
                    "links in it",
                )),
            4,
            info,
            coming,
        ))
        .children(tasks.map(|tasks| arrive(tasks, 6, info, coming)))
        .into_any_element()
}

/// Where a place in the note is in the read view: the block it is in and how far down it.
impl Workspace {
    fn read_place(&self, at: usize, cx: &App) -> Option<(ListOffset, usize)> {
        let read = self.read.as_ref()?;
        let list = self.reader.read(cx).list_state();
        let at = read.source().from_note(at);
        let blocks = read.blocks();
        let block = blocks
            .partition_point(|start| *start <= at)
            .checked_sub(1)?;
        let end = blocks
            .get(block + 1)
            .copied()
            .unwrap_or(read.source().text().len());
        let part = (at - blocks[block]) as f32 / end.saturating_sub(blocks[block]).max(1) as f32;
        let height = list
            .bounds_for_item(block)
            .map_or(px(0.), |bounds| bounds.size.height);
        Some((
            ListOffset {
                item_ix: block,
                offset_in_item: height * part.min(1.),
            },
            block,
        ))
    }

    /// The bytes of the note at the top and the foot of the read view.
    fn read_span(&self, cx: &App) -> Option<Range<usize>> {
        let read = self.read.as_ref()?;
        let list = self.reader.read(cx).list_state();
        let blocks = read.blocks();
        let length = read.source().text().len();
        let view = list.viewport_bounds();
        let place = |block: usize, down: Pixels, height: Pixels| {
            let Some(start) = blocks.get(block).copied() else {
                return read.source().to_note(length);
            };
            let end = blocks.get(block + 1).copied().unwrap_or(length);
            let part = (down / height.max(px(1.))).clamp(0., 1.);
            read.source()
                .to_note(start + (end.saturating_sub(start) as f32 * part) as usize)
        };
        let top = list.logical_scroll_top();
        let height = |block| list.bounds_for_item(block).map(|bounds| bounds.size.height);
        let start = place(
            top.item_ix,
            top.offset_in_item,
            height(top.item_ix).unwrap_or(px(0.)),
        );
        let mut end = start;
        for block in top.item_ix..=blocks.len() {
            let Some(bounds) = list.bounds_for_item(block) else {
                if block >= blocks.len() {
                    end = read.source().to_note(length);
                }
                break;
            };
            end = place(block, view.bottom() - bounds.top(), bounds.size.height);
            if bounds.bottom() >= view.bottom() {
                break;
            }
        }
        Some(start..end.max(start))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_map_does_not_move_and_the_lens_is_over_what_is_on_show() {
        let place = map_place(60., 3., 300., 10., 40.);
        assert_eq!(place.shift, 0.);
        assert_eq!((place.lens, place.lens_height), (30., 90.));
        assert_eq!(place.row(place.lens), 10.);
    }

    #[test]
    fn a_long_map_moves_so_that_both_ends_meet() {
        let top = map_place(1000., 3., 300., 0., 40.);
        assert_eq!((top.shift, top.lens), (0., 0.));
        let end = map_place(1000., 3., 300., 960., 1000.);
        assert_eq!(end.shift, 2700.);
        assert_eq!(end.lens + end.lens_height, 300.);
        let middle = map_place(1000., 3., 300., 480., 520.);
        assert!((middle.row(middle.lens) - 480.).abs() < 0.01);
    }

    #[test]
    fn a_note_that_fits_has_nowhere_to_go() {
        let place = map_place(10., 3., 300., 0., 10.);
        assert_eq!((place.lens, place.row(200.)), (0., 0.));
        // Nor does an empty one, or one with no space.
        for place in [
            map_place(0., 3., 300., 0., 0.),
            map_place(9., 3., 0., 0., 9.),
        ] {
            assert!(place.lens.is_finite() && place.shift.is_finite());
        }
    }

    #[test]
    fn numbers_are_grouped_in_threes() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1284), "1,284");
        assert_eq!(grouped(1_234_567), "1,234,567");
        assert_eq!(counted(1, "link", "links"), "1 link");
    }
}

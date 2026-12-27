//! Explore keeps the connected notes in place. Choosing one brings it and the notes it is
//! linked to nearer and fades the others, and leaves the layout alone. The ground under the
//! notes is in [`ground`].
use russmd_core::lang;
use std::collections::HashSet;
use std::ops::{Deref, DerefMut};
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    Action, AnyElement, App, AppContext, Bounds, ContentMask, Context, FocusHandle, FontWeight,
    Hsla, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement, PathBuilder, PinchEvent, Pixels, Point, Role, ScrollDelta,
    ScrollEvent, ShapedLine, SharedString, StatefulInteractiveElement, Styled, Task, TextAlign,
    TextRun, Window, canvas, div, fill, font, point, px, size,
};
use russmd_core::explore::Map;
use russmd_core::exploring::{BACK, Exploring, Out, Page, Spot, Stands, View, ZOOM_STEP, degree};
use russmd_core::settings::SidebarRow;

use super::info::past::button;
use super::{Selection, SheetState, Workspace, columns, fixed_row, icon};
use crate::actions::{
    ExploreBack, ExploreDown, ExploreEveryNote, ExploreFolder, ExploreGo, ExploreLeft, ExploreNote,
    ExploreOpenNote, ExploreRight, ExploreUnlinked, ExploreUp, ExploreWholeMap, ExploreZoomIn,
    ExploreZoomOut, OpenNote, ShowExplore,
};
use crate::assets::Icon;
use crate::menus;
use crate::motion;
use crate::session::Session;
use crate::theme::{Palette, SANS};
use crate::tip;

mod ground;

use ground::{Ground, Painted};

/// The key context of the page while it has the keyboard.
pub const EXPLORE_CONTEXT: &str = "Explore";

const STRIP: f32 = super::TOP_BAR;
const FOOT: f32 = 52.;
/// How many lines there are at most from the note that is chosen.
const MOST_LINES: usize = 64;
/// How fast the map goes to where it is to be looked at: to a note, and with a zoom.
const GENTLY: f32 = 7.5;
const AT_ONCE: f32 = 14.;
/// Two clicks no further apart than this open the note that the first of them chose, which
/// may have moved from under the pointer.
const TWICE: Duration = Duration::from_millis(700);
/// The size of a title on the map: a note's, the most linked note's of each folder that has
/// a few notes there, and that of the most linked of all.
const TITLE: f32 = 12.;
const LEADS: f32 = 15.;
const FIRST: f32 = 17.;
/// How much wider the halo of the note that was chosen is, so long after it was. It swells
/// once and is still.
fn halo(seconds: f32) -> f32 {
    if seconds < PULSE {
        4. * (std::f32::consts::PI * seconds / PULSE).sin()
    } else {
        0.
    }
}

/// How long the halo swells for, in seconds.
const PULSE: f32 = 0.58;

pub(super) struct Explorer {
    pub(super) focus: FocusHandle,
    /// The map and how it is looked at, which the terminal version has too.
    on: Exploring,
    ground: Ground,
    /// The notes have been read again since the map was made.
    stale: bool,
    made: usize,
    making: Option<Task<()>>,
    /// How much of each note there is, on its way to what it is to be.
    shade: Vec<f32>,
    /// How fast the map goes to where it is wanted, and how it is looked at on the way.
    pace: f32,
    view: View,
    pulse: Option<Task<()>>,
    refining: Option<(Instant, Vec<Spot>)>,
    /// Where the pointer was as it drags the map, and whether it has.
    held: Option<Point<Pixels>>,
    dragged: bool,
    /// When the notes last set off, and when the last frame was.
    since: Instant,
    last: Option<Instant>,
}

impl Deref for Explorer {
    type Target = Exploring;

    fn deref(&self) -> &Exploring {
        &self.on
    }
}

impl DerefMut for Explorer {
    fn deref_mut(&mut self) -> &mut Exploring {
        &mut self.on
    }
}

#[derive(Clone, Copy)]
enum Rows {
    Isolated,
    Links(usize, bool),
}

impl Explorer {
    pub(super) fn new(cx: &mut Context<Workspace>) -> Self {
        Explorer {
            focus: cx.focus_handle(),
            on: Exploring::default(),
            ground: Ground::default(),
            stale: true,
            made: 0,
            making: None,
            shade: Vec::new(),
            pace: AT_ONCE,
            view: View::WHOLE,
            pulse: None,
            refining: None,
            held: None,
            dragged: false,
            since: Instant::now(),
            last: None,
        }
    }

    fn set_off(&mut self) {
        self.hot = None;
        self.since = Instant::now();
        self.last = None;
    }

    fn take(&mut self, map: Map) {
        self.refining = None;
        let first = self.map.stars.is_empty();
        self.on.take(map);
        self.shade = (0..self.map.stars.len())
            .map(|at| self.strength(at, BACK))
            .collect();
        self.made += 1;
        self.last = None;
        if first {
            self.since = Instant::now();
        }
    }

    /// Zooms about a place on the page, or the chosen note, or the middle of the page.
    fn zoom(&mut self, by: f32, about: Option<(f32, f32)>) {
        self.pace = AT_ONCE;
        self.on.zoom(by, about);
    }

    /// Moves the map with the hand, at once.
    fn drag(&mut self, x: f32, y: f32) {
        self.on.drag(x, y);
        self.view = self.wanted;
    }

    /// How large the dots are for the room there is: whole, or smaller in a crowd.
    fn scale(&self) -> f32 {
        (self.apart() * self.view.zoom / 62.).clamp(0.45, 1.)
    }

    fn radius(&self, at: usize) -> f32 {
        (3.5 + degree(&self.map.stars[at]).min(8) as f32 * 0.45) * self.scale()
    }

    /// Puts the notes where they are on the page. Selection never changes that.
    fn advance(&mut self) -> bool {
        let still = motion::still();
        let slowed = motion::lasting(1000).as_secs_f32();
        let now = Instant::now();
        let passed = self
            .last
            .replace(now)
            .map_or(0.008, |last| {
                now.duration_since(last).as_secs_f32() / slowed
            })
            .min(0.064);

        self.aim();
        let to = self.wanted;
        let mut moving = false;
        let apart = (self.view.zoom / to.zoom - 1.).abs() * 400.
            + (self.view.x - to.x).abs()
            + (self.view.y - to.y).abs();
        if still || apart < 0.5 {
            self.view = to;
        } else {
            self.view = self.view.towards(to, 1. - (-self.pace * passed).exp());
            moving = true;
        }

        self.on.lay_out(self.view);
        let part = if still {
            1.
        } else {
            1. - (-11. * passed).exp()
        };
        for &i in self.on.on_map() {
            let to = if self.hot == Some(i) {
                1.
            } else {
                self.strength(i, BACK)
            };
            let left = to - self.shade[i];
            if left.abs() < 0.01 {
                self.shade[i] = to;
            } else {
                self.shade[i] += left * part;
                moving = true;
            }
        }
        if let Some((started, from)) = &self.refining {
            let t = started.elapsed().as_secs_f32() / motion::lasting(180).as_secs_f32();
            if still || t >= 1. || self.held.is_some() || self.view != self.wanted {
                self.refining = None;
            } else {
                let part = t * t * (3. - 2. * t);
                for &i in &self.on.most[..self.on.worth] {
                    let to = &mut self.on.seen[i];
                    to.x = from[i].x + (to.x - from[i].x) * part;
                    to.y = from[i].y + (to.y - from[i].y) * part;
                }
                moving = true;
            }
        }
        moving
    }
}

/// A line along a curve, as far as it is drawn.
pub(super) struct Strand {
    pub(super) curve: [(f32, f32); 4],
    pub(super) drawn: f32,
    pub(super) width: f32,
    pub(super) colour: Hsla,
    /// A dot at an end that is linked to: the note's, and the card's.
    pub(super) ends: (bool, bool),
}

fn along(curve: &[(f32, f32); 4], t: f32) -> [(f32, f32); 4] {
    let mix = |a: (f32, f32), b: (f32, f32)| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
    let [a, b, c, d] = *curve;
    let (ab, bc, cd) = (mix(a, b), mix(b, c), mix(c, d));
    let (abc, bcd) = (mix(ab, bc), mix(bc, cd));
    [a, ab, abc, mix(abc, bcd)]
}

/// The line between two dots, bowed a little so that lines between the same places part.
fn bowed(path: &mut PathBuilder, from: (f32, f32), to: (f32, f32), origin: Point<Pixels>) {
    let place = |(x, y): (f32, f32)| origin + point(px(x), px(y));
    let bend = control(from, to);
    path.move_to(place(from));
    path.curve_to(place(to), place(bend));
}

/// A note's title on the map: the note, and its left, top, right and bottom on the page.
struct Label {
    at: usize,
    place: [f32; 4],
    line: ShapedLine,
}

/// Everything that is painted and not laid out.
pub(super) struct Picture {
    trace: Option<f32>,
    /// The lines from the note that is chosen or under the pointer.
    lit: Vec<((f32, f32), (f32, f32))>,
    accent: Hsla,
    /// The dots that are faded, which the lines go over, and then the others.
    back: Vec<(f32, f32, f32, Hsla)>,
    dots: Vec<(f32, f32, f32, Hsla)>,
    strands: Vec<Strand>,
    /// With how high each is.
    labels: Vec<(f32, f32, f32, ShapedLine)>,
}

impl Picture {
    /// Dots and lines alone, for a picture with a few of them.
    pub(super) fn small(
        dots: Vec<(f32, f32, f32, Hsla)>,
        strands: Vec<Strand>,
        accent: Hsla,
    ) -> Picture {
        Picture {
            trace: None,
            lit: Vec::new(),
            accent,
            back: Vec::new(),
            dots,
            strands,
            labels: Vec::new(),
        }
    }

    /// What goes behind the titles: the dots that are faded, and over them the lines from
    /// the note that is chosen.
    fn paint_back(&self, bounds: Bounds<Pixels>, window: &mut Window) {
        let origin = bounds.origin;
        paint_dots(&self.back, origin, window);
        if !self.lit.is_empty() {
            let mut path = PathBuilder::stroke(px(1.4));
            for (from, to) in &self.lit {
                bowed(&mut path, *from, *to, origin);
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, self.accent.opacity(0.6));
            }
        }
        if let Some(t) = self.trace {
            let mut flash = PathBuilder::stroke(px(2.2));
            for &(a, b) in &self.lit {
                let bend = control(a, b);
                let pos = |v: f32| {
                    let u = 1. - v;
                    origin
                        + point(
                            px(u * u * a.0 + 2. * u * v * bend.0 + v * v * b.0),
                            px(u * u * a.1 + 2. * u * v * bend.1 + v * v * b.1),
                        )
                };
                flash.move_to(pos((t - 0.09).max(0.)));
                flash.line_to(pos((t + 0.09).min(1.)));
            }
            if let Ok(path) = flash.build() {
                window.paint_path(path, self.accent.opacity((t * std::f32::consts::PI).sin()));
            }
        }
    }

    pub(super) fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let origin = bounds.origin;
        paint_dots(&self.dots, origin, window);
        for strand in &self.strands {
            if strand.drawn <= 0. {
                continue;
            }
            let [a, b, c, d] = along(&strand.curve, strand.drawn);
            let place = |(x, y): (f32, f32)| origin + point(px(x), px(y));
            let mut path = PathBuilder::stroke(px(strand.width));
            path.move_to(place(a));
            path.cubic_bezier_to(place(d), place(b), place(c));
            if let Ok(path) = path.build() {
                window.paint_path(path, strand.colour);
            }
            if strand.drawn < 1. || strand.ends.1 {
                paint_dots(&[(d.0, d.1, 3., strand.colour)], origin, window);
            }
            if strand.ends.0 {
                paint_dots(&[(a.0, a.1, 3., strand.colour)], origin, window);
            }
        }
        for (x, y, high, line) in &self.labels {
            let at = origin + point(px(*x), px(*y));
            let _ = line.paint(at, px(*high), TextAlign::Left, None, window, cx);
        }
    }
}

fn paint_dots(dots: &[(f32, f32, f32, Hsla)], origin: Point<Pixels>, window: &mut Window) {
    // In a layer of their own the dots are drawn together. Out of one, each is looked up
    // against all that is under it, which takes longer than drawing it.
    window.paint_layer(|window| {
        for (x, y, radius, colour) in dots {
            let corner = origin + point(px(x - radius), px(y - radius));
            let square = Bounds::new(corner, size(px(radius * 2.), px(radius * 2.)));
            window.paint_quad(fill(square, *colour).corner_radii(px(*radius)));
        }
    });
}

/// Something painted on the part of the page the map is on.
fn on_map(
    opacity: f32,
    paint: impl Fn(Bounds<Pixels>, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div().absolute().size_full().opacity(opacity).child(
        canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                let map = Bounds::from_corners(
                    bounds.origin + point(px(0.), px(STRIP)),
                    bounds.bottom_right() - point(px(0.), px(FOOT * 0.9)),
                );
                window.with_content_mask(Some(ContentMask { bounds: map }), |window| {
                    paint(bounds, window, cx)
                });
            },
        )
        .size_full(),
    )
}

fn control(from: (f32, f32), to: (f32, f32)) -> (f32, f32) {
    (
        (from.0 + to.0) * 0.5 + (to.1 - from.1) * 0.11,
        (from.1 + to.1) * 0.5 - (to.0 - from.0) * 0.11,
    )
}
impl Workspace {
    pub(super) fn exploring(&self) -> bool {
        matches!(self.sheet, SheetState::Explore)
    }

    // ----- The map ---------------------------------------------------------------------

    /// The notes have been read again. The map is made again if it is on show, and
    /// otherwise when it next is.
    pub(super) fn explorer_is_stale(&mut self, cx: &mut Context<Self>) {
        self.explorer.stale = true;
        if self.exploring() {
            self.make_map(cx);
        }
    }

    pub(super) fn make_map(&mut self, cx: &mut Context<Self>) {
        if !self.explorer.stale || !self.indexed {
            return;
        }
        self.explorer.stale = false;
        let (library, index) = (self.library.clone(), self.index.clone());
        let before = self.explorer.map.clone();
        let cache = Session::global(cx).cache_dir.clone();
        self.explorer.making = Some(cx.spawn(async move |this, cx| {
            // Replacing the task drops its receiver. A superseded build can
            // never publish a late result into the new library.
            let (send, receive) = async_channel::unbounded();
            let work = cx.background_spawn(async move {
                let map = Map::progressive(&library, &index, &before, &cache, |snapshot| {
                    send.try_send(snapshot).is_ok()
                });
                let _ = send.try_send(map);
            });
            let mut first = true;
            while let Ok(map) = receive.recv().await {
                if this
                    .update(cx, |this, cx| {
                        let explorer = &mut this.explorer;
                        if first {
                            explorer.take(map);
                            first = false;
                        } else {
                            // Refinements share the first frame's topology and order.
                            explorer.refining = Some((Instant::now(), explorer.seen.clone()));
                            explorer.map = Arc::new(map);
                            explorer.made += 1;
                        }
                        cx.notify();
                    })
                    .is_err()
                {
                    return;
                }
            }
            work.await;
        }));
    }

    // ----- Actions ---------------------------------------------------------------------

    pub fn show_explore(&mut self, _: &ShowExplore, window: &mut Window, cx: &mut Context<Self>) {
        // The note that was open is picked out on the map. The days are not drawn there.
        let note = self
            .open
            .clone()
            .filter(|note| self.daily_date(note).is_none());
        self.show_explore_page(window, cx);
        if let Some(note) = note {
            self.pick_out(&note, false, cx);
        }
    }

    /// The Explore page, as it was left. What was open is saved and put away first.
    pub fn show_explore_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.exploring() {
            self.select(Selection::Explore, window, cx);
            self.day = None;
            self.going_to = None;
            if self.open.is_some() {
                self.close_note(window, cx);
            }
            self.sheet = SheetState::Explore;
            self.explorer.set_off();
        }
        // Going down the sidebar's rows with the arrow keys goes on past this one.
        if !self.columns.sidebar.is_focused(window) {
            self.explorer.focus.focus(window, cx);
        }
        self.make_map(cx);
        cx.notify();
    }

    /// Makes the page about a note: it and those it is linked to come nearer, and the others
    /// are faded.
    pub(super) fn explore_note(
        &mut self,
        action: &ExploreNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.explore_with(action, true, window, cx);
    }

    /// Selects a note on the map, which stays where it is, and brings it nearer if the page
    /// is to be about it.
    fn explore_with(
        &mut self,
        action: &ExploreNote,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_explore_page(window, cx);
        self.explorer.focus.focus(window, cx);
        self.pick_out(&action.note, focus, cx);
    }

    fn pick_out(&mut self, note: &Path, focus: bool, cx: &mut Context<Self>) {
        let explorer = &mut self.explorer;
        explorer.choose(note, focus);
        explorer.pace = GENTLY;
        explorer.set_off();
        cx.notify();
    }

    pub(super) fn explore_open_note(
        &mut self,
        _: &ExploreOpenNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.open.clone() {
            // The whole map, with the note that was open picked out on it.
            Some(note) => self.explore_with(&ExploreNote { note }, false, window, cx),
            None => self.show_explore_page(window, cx),
        }
    }

    /// Steps out: from a note to the map of every note, and from a part of that to the whole.
    /// There it does nothing. `⌫` is what goes back to a note.
    pub(super) fn explore_every_note(
        &mut self,
        _: &ExploreEveryNote,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let explorer = &mut self.explorer;
        match explorer.step_out() {
            Out::Nothing => return,
            // The ground is another one with every folder on show.
            Out::Whole => explorer.made += 1,
            Out::Cleared => explorer.set_off(),
        }
        explorer.pace = GENTLY;
        cx.notify();
    }

    pub(super) fn explore_back(
        &mut self,
        _: &ExploreBack,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(note) = self.explorer.before() {
            self.explore_note(&ExploreNote { note }, window, cx);
        }
    }

    pub(super) fn explore_zoom_in(
        &mut self,
        _: &ExploreZoomIn,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.explorer.zoom(ZOOM_STEP, None);
        cx.notify();
    }

    pub(super) fn explore_zoom_out(
        &mut self,
        _: &ExploreZoomOut,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.explorer.zoom(1. / ZOOM_STEP, None);
        cx.notify();
    }

    pub(super) fn explore_whole_map(
        &mut self,
        _: &ExploreWholeMap,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.explorer.wanted = View::WHOLE;
        self.explorer.pace = AT_ONCE;
        cx.notify();
    }

    /// Shows one folder's notes and fades the others, or shows them all again.
    pub(super) fn explore_folder(
        &mut self,
        action: &ExploreFolder,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let explorer = &mut self.explorer;
        explorer.pick_folder(&action.folder);
        // The faint lines are others now.
        explorer.made += 1;
        cx.notify();
    }

    pub(super) fn explore_unlinked(
        &mut self,
        _: &ExploreUnlinked,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.explorer.expanded = !self.explorer.expanded;
        cx.notify();
    }
    /// Return selects the highlighted note or opens the selection.
    pub(super) fn explore_go(
        &mut self,
        _: &ExploreGo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let chosen = self
            .explorer
            .hot
            .and_then(|at| self.explorer.map.stars.get(at));
        let action: Box<dyn Action> = match (chosen, &self.explorer.chosen) {
            (Some(star), _) if Some(&star.rel) != self.explorer.chosen.as_ref() => {
                Box::new(ExploreNote {
                    note: star.rel.clone(),
                })
            }
            (_, Some(note)) => Box::new(OpenNote { note: note.clone() }),
            (_, None) => return,
        };
        window.dispatch_action(action, cx);
    }

    pub(super) fn explore_left(&mut self, _: &ExploreLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.explore_step(-1., 0., cx);
    }

    pub(super) fn explore_right(
        &mut self,
        _: &ExploreRight,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.explore_step(1., 0., cx);
    }

    pub(super) fn explore_up(&mut self, _: &ExploreUp, _: &mut Window, cx: &mut Context<Self>) {
        self.explore_step(0., -1., cx);
    }

    pub(super) fn explore_down(&mut self, _: &ExploreDown, _: &mut Window, cx: &mut Context<Self>) {
        self.explore_step(0., 1., cx);
    }

    fn hold_map(&mut self, event: &MouseDownEvent, _: &mut Window, _: &mut Context<Self>) {
        let explorer = &mut self.explorer;
        explorer.dragged = false;
        let can = !explorer.wanted.is_whole();
        explorer.held = can.then_some(event.position);
    }

    fn explore_step(&mut self, across: f32, down: f32, cx: &mut Context<Self>) {
        if self.explorer.step(across, down) {
            cx.notify();
        }
    }

    // ----- Drawing ---------------------------------------------------------------------

    pub(super) fn render_explore_row(&self, palette: &Palette) -> impl IntoElement + use<> {
        fixed_row(
            SidebarRow::Explore,
            None,
            self.selection == Selection::Explore,
            palette,
        )
    }

    /// The colour a folder at the top of the notes folder has on the map.
    pub(super) fn map_colour(&self, group: &Path, palette: &Palette) -> Hsla {
        palette.map_dots[self.explorer.map.colour_of(group)]
    }

    pub(super) fn render_explore(
        &mut self,
        frame: &columns::Frame,
        palette: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let view = window.viewport_size();
        let list = if frame.list_shown {
            frame.list_width()
        } else {
            0.
        };
        let width = (f32::from(view.width) - frame.sidebar_width() - list).max(1.);
        let height = f32::from(view.height);

        let panel = (width * 0.27).clamp(255., 320.).min(width * 0.43);
        let total = width;
        let width = width - panel;
        self.explorer.page = Page {
            size: (width, height),
            top: STRIP,
            foot: FOOT,
        };
        let middle = self.explorer.middle();
        let moving = self.explorer.advance();
        self.lay_ground(palette, window, cx);
        let sways = self.explorer.ground.sway(window);
        let seconds =
            (middle.is_some() && !motion::still() && motion::plays_in(window)).then(|| {
                self.explorer.since.elapsed().as_secs_f32() / motion::lasting(1000).as_secs_f32()
            });
        if moving || self.explorer.ground.is_coming() || seconds.is_some_and(|t| t < PULSE) {
            window.request_animation_frame();
        } else if sways && self.explorer.pulse.is_none() {
            let next = self.explorer.ground.frame();
            self.explorer.pulse = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(next).await;
                let _ = this.update(cx, |this, cx| {
                    this.explorer.pulse = None;
                    if this.exploring() {
                        cx.notify();
                    }
                });
            }));
        }

        let (
            Painted {
                before,
                now,
                part,
                clear,
            },
            picture,
        ) = self.explore_picture(seconds, palette, window);
        let picture = Rc::new(picture);
        let links = picture.clone();
        let page = div()
            .id("explore")
            .role(Role::Group)
            .aria_label(lang::common::explore())
            .track_focus(&self.explorer.focus)
            .key_context(EXPLORE_CONTEXT)
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .on_mouse_move(
                cx.listener(move |this, event: &MouseMoveEvent, window, cx| {
                    let left = f32::from(window.viewport_size().width) - total;
                    let (x, y) = (f32::from(event.position.x), f32::from(event.position.y));
                    let explorer = &mut this.explorer;
                    if !matches!(
                        event.pressed_button,
                        Some(MouseButton::Left | MouseButton::Right)
                    ) {
                        explorer.held = None;
                    }
                    if let Some(held) = explorer.held {
                        let by = event.position - held;
                        let (across, down) = (f32::from(by.x), f32::from(by.y));
                        // A click that shakes a little is still a click.
                        if explorer.dragged || across.hypot(down) > 3. {
                            explorer.dragged = true;
                            explorer.hot = None;
                            explorer.held = Some(event.position);
                            explorer.drag(across, down);
                            cx.notify();
                        }
                        return;
                    }
                    // The strip along the top and the foot have words and controls.
                    let hot = (y > STRIP && y < height - FOOT * 0.75)
                        .then(|| this.explorer.nearest(x - left, y))
                        .flatten();
                    if this.explorer.hot != hot {
                        this.explorer.hot = hot;
                        cx.notify();
                    }
                }),
            )
            // Either button drags the map.
            .on_mouse_down(MouseButton::Left, cx.listener(Self::hold_map))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::hold_map))
            .on_mouse_up(
                MouseButton::Right,
                cx.listener(|this, event: &MouseUpEvent, window, cx| {
                    this.explorer.held = None;
                    if std::mem::take(&mut this.explorer.dragged) {
                        return;
                    }
                    let explorer = &this.explorer;
                    if let Some(star) = explorer.hot.and_then(|at| explorer.map.stars.get(at)) {
                        let menu = this.note_menu(std::slice::from_ref(&star.rel), cx);
                        menus::show(menu, event.position, window, cx);
                    }
                }),
            )
            .on_pinch(cx.listener(move |this, event: &PinchEvent, window, cx| {
                let left = f32::from(window.viewport_size().width) - total;
                let about = (
                    f32::from(event.position.x) - left,
                    f32::from(event.position.y),
                );
                this.explorer.zoom(1. + event.delta, Some(about));
                // The map is under the fingers, and does not follow after them.
                this.explorer.view = this.explorer.wanted;
                cx.notify();
            }))
            .on_scroll(cx.listener(move |this, event: &ScrollEvent, window, cx| {
                let left = f32::from(window.viewport_size().width) - total;
                let about = (
                    f32::from(event.position.x) - left,
                    f32::from(event.position.y),
                );
                match event.delta {
                    // Two fingers move the map, and zoom it with `⌘`. The wheel of a mouse
                    // zooms.
                    ScrollDelta::Pixels(by) if !event.modifiers.platform => {
                        this.explorer.drag(by.x.into(), by.y.into());
                    }
                    ScrollDelta::Pixels(by) => this
                        .explorer
                        .zoom((f32::from(by.y) * 0.008).exp(), Some(about)),
                    ScrollDelta::Lines(by) => this
                        .explorer
                        .zoom((by.y.clamp(-4., 4.) * 0.18).exp(), Some(about)),
                }
                this.explorer.hot = None;
                cx.notify();
            }))
            .on_hover(cx.listener(move |this, over: &bool, window, cx| {
                // A key press is taken for the pointer leaving, and is not: it stays where
                // it was, and the note chosen with the keys stays chosen.
                let inside = window.mouse_position().x > window.viewport_size().width - px(total)
                    && window.mouse_position().x < window.viewport_size().width - px(panel);
                if !over && !inside && this.explorer.hot.take().is_some() {
                    cx.notify();
                }
            }))
            .on_click(
                cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                    if std::mem::take(&mut this.explorer.dragged) {
                        return;
                    }

                    let pos = event.position();
                    let x = f32::from(pos.x) - f32::from(window.viewport_size().width) + total;
                    let y = f32::from(pos.y);
                    if !(STRIP..height - FOOT).contains(&y) {
                        return;
                    }
                    let twice = event.click_count() == 2;
                    let chosen = this
                        .explorer
                        .chosen
                        .clone()
                        .filter(|_| twice && this.explorer.since.elapsed() < TWICE);
                    if let Some(note) = chosen {
                        window.dispatch_action(Box::new(OpenNote { note }), cx);
                    } else if let Some(at) = this.explorer.nearest(x, y) {
                        let note = this.explorer.map.stars[at].rel.clone();
                        if twice {
                            window.dispatch_action(Box::new(OpenNote { note }), cx);
                        } else {
                            window.dispatch_action(Box::new(ExploreNote { note }), cx);
                        }
                    } else if this.explorer.chosen.is_some() {
                        window.dispatch_action(Box::new(ExploreEveryNote), cx);
                    }
                }),
            );
        let page = if self.explorer.worth == 0
            && !self.explorer.stale
            && !self.explorer.map.stars.is_empty()
        {
            page.child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .text_color(palette.muted)
                    .gap(px(7.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(palette.fg)
                            .child(lang::explore::no_connections_yet()),
                    )
                    .child(lang::explore::link_two_notes_with_a_note()),
            )
        } else {
            page
        };
        let page = if self.explorer.hot.is_some() {
            page.cursor_pointer()
        } else {
            page
        };

        let page = page
            .children(
                before.map(|ground| {
                    on_map(1., move |bounds, window, _| ground.paint(bounds, window))
                }),
            )
            .children(
                now.map(|ground| {
                    on_map(part, move |bounds, window, _| ground.paint(bounds, window))
                }),
            )
            .child(on_map(1., move |bounds, window, _| {
                links.paint_back(bounds, window)
            }))
            .children(clear.into_iter().map(|(clear, opacity)| {
                on_map(opacity, move |bounds, window, _| {
                    clear.paint(bounds, window)
                })
            }))
            .child(on_map(1., move |bounds, window, cx| {
                picture.paint(bounds, window, cx)
            }))
            .child(self.render_explore_head(frame, middle, width, palette))
            .child(self.render_explore_foot(palette))
            // The edge that the sheet has on every other page.
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .w(px(1.))
                    .bg(palette.hairline),
            );
        div()
            .flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .bg(palette.bg)
            .child(page)
            .child(self.connections(panel, palette, cx))
            .into_any_element()
    }
    fn explore_picture(
        &mut self,
        seconds: Option<f32>,
        palette: &Palette,
        window: &mut Window,
    ) -> (Painted, Picture) {
        let explorer = &self.explorer;
        let (map, spots) = (&explorer.map, &explorer.seen);
        let middle = explorer.middle();
        let place = |at: usize| (spots[at].x, spots[at].y);
        // The inspector lists every link.
        let (focus, near, links) = explorer.lit(MOST_LINES);
        let lit = links
            .into_iter()
            .map(|link| (place(link.from), place(link.to)))
            .collect();
        let labels = self.explore_labels(&near, palette, window);
        let explorer = &self.explorer;
        let scale = explorer.scale();
        let (mut back, mut front) = (Vec::new(), Vec::new());
        for i in explorer
            .on_map()
            .iter()
            .rev()
            .copied()
            .filter(|&i| Some(i) != focus)
            .chain(focus.filter(|&i| map.is_on(i)))
        {
            if !explorer.in_view(i) {
                continue;
            }
            let star = &map.stars[i];
            let colour = self.map_colour(&star.group, palette);
            let (x, y) = place(i);
            let radius = explorer
                .radius(i)
                .max(if focus == Some(i) { 5. } else { 0. })
                * if explorer.hot == Some(i) { 1.15 } else { 1. };
            // A dot is not to be cut in two by another note's title.
            let covered = focus != Some(i)
                && labels.iter().any(|label| {
                    let [left, top, right, bottom] = label.place;
                    label.at != i
                        && (left - radius - 1. ..right + radius + 1.).contains(&x)
                        && (top - radius..bottom + radius).contains(&y)
                });
            if covered {
                continue;
            }
            let shade = explorer.shade[i];
            let dots = if shade < 0.95 { &mut back } else { &mut front };
            if middle == Some(i) {
                let ring = radius + 4.5;
                dots.push((
                    x,
                    y,
                    ring + 4. + seconds.map_or(0., halo),
                    palette.accent.opacity(0.14),
                ));
                dots.push((x, y, ring, palette.accent));
                dots.push((x, y, ring - 2., palette.bg));
            } else {
                dots.push((x, y, radius + 1.5 * scale, palette.bg));
            }
            dots.push((x, y, radius, colour.opacity(shade)));
        }
        let trace = seconds.filter(|t| *t < 0.54).map(|t| t / 0.54);
        let frame = explorer.frame(explorer.view);
        let page = explorer.page.size;
        let names = labels.iter().map(|label| label.place).collect();
        let ground = self.explorer.ground.painted(frame, page, names);
        let picture = Picture {
            trace,
            lit,
            accent: palette.accent,
            back,
            dots: front,
            strands: Vec::new(),
            labels: labels
                .into_iter()
                .map(|label| {
                    let [left, top, _, bottom] = label.place;
                    (left, top, bottom - top, label.line)
                })
                .collect(),
        };
        (ground, picture)
    }

    fn explore_labels(
        &self,
        near: &HashSet<usize>,
        palette: &Palette,
        window: &mut Window,
    ) -> Vec<Label> {
        let explorer = &self.explorer;
        let hot = explorer.hot;
        let middle = explorer.middle();

        let wanted = explorer.titled(explorer.view.zoom);
        let mut labels: Vec<Label> = Vec::new();
        for at in &wanted {
            let spot = explorer.seen[*at];
            let stands = explorer.stands(*at);
            let mut points = match stands {
                Stands::First => FIRST,
                Stands::Leads => LEADS,
                Stands::Alone => TITLE,
            };
            let chosen = middle == Some(*at);
            if chosen {
                points = points.max(LEADS);
            }
            let mut face = font(SANS);
            face.weight = if chosen || stands != Stands::Alone {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            };
            let mut title = explorer.label(*at).replace('\n', " ");
            if title.chars().count() > 34 {
                title = title
                    .chars()
                    .take(33)
                    .collect::<String>()
                    .trim_end()
                    .to_owned()
                    + "…";
            }
            let run = TextRun {
                len: title.len(),
                font: face,
                color: if near.is_empty() || near.contains(at) || hot == Some(*at) {
                    palette.fg
                } else {
                    palette.secondary
                }
                .opacity(explorer.shade[*at].powf(0.7)),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let line = window
                .text_system()
                .shape_line(title.into(), px(points), &[run], None);
            let half = f32::from(line.width) / 2.;
            let high = (points * 1.32).round();
            let radius = if chosen {
                explorer.radius(*at).max(5.) + 5.
            } else {
                explorer.radius(*at)
            };
            for top in [spot.y + radius + 3.5, spot.y - radius - 3.5 - high] {
                // Whole, beside a dot that is near the edge of the page.
                let x = spot
                    .x
                    .min(explorer.page.size.0 - half - 10.)
                    .max(half + 10.);
                let place = [x - half, top, x + half, top + high];
                let clear = labels.iter().all(|other| {
                    let other = other.place;
                    place[0] > other[2] + 6.
                        || place[2] < other[0] - 6.
                        || place[1] > other[3]
                        || place[3] < other[1]
                }) && wanted.iter().all(|other| {
                    let (dot, radius) = (explorer.seen[*other], explorer.radius(*other));
                    other == at
                        || dot.x + radius < place[0]
                        || dot.x - radius > place[2]
                        || dot.y + radius < place[1]
                        || dot.y - radius > place[3]
                });
                if top >= STRIP
                    && top + high <= explorer.page.size.1 - FOOT
                    && (clear || hot == Some(*at) || chosen)
                {
                    labels.push(Label {
                        at: *at,
                        place,
                        line,
                    });
                    break;
                }
            }
        }
        labels
    }

    fn connection_row(&self, at: usize, line: String, p: &Palette) -> AnyElement {
        let hover = p.hover;
        let e = &self.explorer;
        let map = &e.map;
        let star = &map.stars[at];
        let note = star.rel.clone();
        div()
            .id(("connection", at))
            .role(Role::Button)
            .aria_label(SharedString::from(star.title.clone()))
            .flex_none()
            .rounded(px(7.))
            .px(px(9.))
            .py(px(8.))
            .hover(move |style| style.bg(hover))
            .child(
                div()
                    .truncate()
                    .text_color(p.fg)
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(e.label(at)),
            )
            .child(div().mt(px(3.)).truncate().child(line))
            .on_click(move |_, window, cx| {
                window.dispatch_action(Box::new(ExploreNote { note: note.clone() }), cx)
            })
            .h(px(52.))
            .into_any_element()
    }

    // Keep large fan-in and unlinked lists virtualised.
    fn connections(&self, width: f32, p: &Palette, cx: &Context<Self>) -> AnyElement {
        let e = &self.explorer;
        let map = &e.map;
        let hover = p.hover;
        let rows = |id: &'static str, count: usize, source: Rows| {
            let palette = p.clone();
            gpui_kit::uniform_list(
                id,
                count,
                cx.processor(move |this, range: std::ops::Range<usize>, _, _| {
                    let e = &this.explorer;
                    let map = &e.map;
                    range
                        .filter_map(|n| {
                            let (at, line) = match source {
                                Rows::Isolated => {
                                    let &at = e.without_links().get(n)?;
                                    (at, map.stars[at].group.display().to_string())
                                }
                                Rows::Links(i, incoming) => {
                                    let star = map.stars.get(i)?;
                                    let idx = if incoming {
                                        star.into.get(n)
                                    } else {
                                        star.out.get(n)
                                    }?;
                                    let link = &map.links[*idx];
                                    (
                                        if incoming { link.from } else { link.to },
                                        link.line.clone(),
                                    )
                                }
                            };
                            Some(this.connection_row(at, line, &palette))
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .h(px(52. * count.min(9) as f32))
            .w_full()
            .flex_none()
        };
        let heading = |text: String| {
            div()
                .flex_none()
                .px(px(9.))
                .mt(px(18.))
                .mb(px(6.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(text)
        };
        let mut pane = div()
            .id(("connections", e.middle().map_or(0, |i| i + 1)))
            .w(px(width))
            .flex_none()
            .h_full()
            .overflow_y_scroll()
            .border_l_1()
            .border_color(p.hairline)
            .px(px(12.))
            .py(px(18.))
            .text_size(px(12.))
            .text_color(p.muted);
        if let Some(i) = e.middle() {
            let star = &map.stars[i];
            let note = star.rel.clone();
            let folder = note
                .parent()
                .filter(|f| !f.as_os_str().is_empty())
                .map_or_else(
                    || lang::common::notes_label().to_string(),
                    |f| f.display().to_string(),
                );
            pane = pane.child(
                div()
                    .px(px(9.))
                    .child(div().truncate().child(folder))
                    .child(
                        div()
                            .mt(px(6.))
                            .text_size(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.fg)
                            .child(star.title.clone()),
                    )
                    .child(
                        div()
                            .mt(px(8.))
                            .text_size(px(13.))
                            .text_color(p.secondary)
                            .child(
                                self.library
                                    .note_at(&note)
                                    .map(|n| n.snippet.clone())
                                    .unwrap_or_default(),
                            ),
                    )
                    .child(
                        div()
                            .id("open-selected")
                            .role(Role::Button)
                            .aria_label(lang::common::open_note())
                            .mt(px(14.))
                            .py(px(5.))
                            .text_center()
                            .rounded(px(7.))
                            .bg(p.field)
                            .text_color(p.fg)
                            .hover(move |style| style.bg(hover))
                            .child(lang::common::open_note())
                            .on_click(move |_, window, cx| {
                                window
                                    .dispatch_action(Box::new(OpenNote { note: note.clone() }), cx)
                            }),
                    ),
            );
            for (label, indices, incoming) in [
                (lang::common::links_here(), &star.into, true),
                (lang::common::links_to(), &star.out, false),
            ] {
                if indices.is_empty() {
                    continue;
                }
                pane = pane
                    .child(heading(format!("{label}   {}", indices.len())))
                    .child(rows(label, indices.len(), Rows::Links(i, incoming)));
            }
            if degree(star) == 0 {
                pane = pane.child(heading(lang::explore::no_links_yet().into()));
            }
        } else {
            pane = pane.child(
                div()
                    .px(px(9.))
                    .text_color(p.fg)
                    .text_size(px(17.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(lang::explore::connections()),
            );
            if e.worth > 0 {
                pane = pane
                    .child(heading(lang::explore::most_connected().into()))
                    .children(e.most_connected().iter().map(|&i| {
                        let star = &map.stars[i];
                        self.connection_row(
                            i,
                            lang::explore::incoming_and_outgoing(star.into.len(), star.out.len()),
                            p,
                        )
                    }));
            }
        }
        let count = e.without_links().len();
        if count > 0 {
            let (expanded, pressed) = (e.expanded, p.pressed);
            let without = lang::explore::without_links(count);
            pane = pane.child(
                div()
                    .id("unlinked")
                    .role(Role::Button)
                    .mt(px(16.))
                    .p(px(9.))
                    .rounded(px(7.))
                    .hover(move |style| style.bg(hover))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .active(move |style| style.bg(pressed))
                    .aria_label(SharedString::from(without.clone()))
                    .aria_expanded(expanded)
                    .child(icon(
                        if expanded {
                            Icon::ChevronDown
                        } else {
                            Icon::ChevronRight
                        },
                        10.,
                        p.secondary,
                    ))
                    .child(without)
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(ExploreUnlinked {}), cx)
                    }),
            );
            if expanded {
                pane = pane.child(rows("isolated", count, Rows::Isolated));
            }
        }
        pane.into_any_element()
    }
    fn render_explore_head(
        &self,
        frame: &columns::Frame,
        middle: Option<usize>,
        width: f32,
        palette: &Palette,
    ) -> impl IntoElement + use<> {
        let explorer = &self.explorer;
        let hover = palette.hover;
        let trail = &explorer.trail;
        let mut crumbs = div().min_w_0().flex().items_center().overflow_hidden();
        for (nth, note) in trail.iter().enumerate().skip(trail.len().saturating_sub(5)) {
            let now = explorer.chosen.as_ref() == Some(note);
            let title = explorer
                .map
                .find(note)
                .map_or_else(String::new, |at| explorer.map.stars[at].title.clone());
            if nth > trail.len().saturating_sub(5) {
                crumbs = crumbs.child(icon(Icon::ChevronRight, 9., palette.muted));
            }
            let note = note.clone();
            crumbs = crumbs.child(
                div()
                    .id(("explore-crumb", nth))
                    .role(Role::Button)
                    .aria_label(SharedString::from(title.clone()))
                    .max_w(px(170.))
                    .px(px(7.))
                    .py(px(3.))
                    .rounded(px(6.))
                    .truncate()
                    .text_color(if now { palette.fg } else { palette.muted })
                    .font_weight(if now {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .hover(move |style| style.bg(hover))
                    .child(title)
                    .on_click(move |_, window, cx| {
                        window.dispatch_action(Box::new(ExploreNote { note: note.clone() }), cx)
                    }),
            );
        }
        if trail.is_empty() {
            crumbs = crumbs.child(
                div()
                    .px(px(7.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(lang::common::explore()),
            );
        }
        let compact = width < 620.;
        // The way here comes first where there is not room for both.
        let count = (!compact || trail.is_empty()).then(|| explorer.count());
        const CLEAR: &str = "explore-every-note";
        let clear = match (middle, trail.last().cloned()) {
            (Some(_), _) => Some(button(
                CLEAR,
                lang::explore::clear_selection(),
                ExploreEveryNote,
                26.,
                palette,
            )),
            (None, Some(note)) => Some(button(
                CLEAR,
                lang::explore::back_to_the_note(),
                ExploreNote { note },
                26.,
                palette,
            )),
            (None, None) => None,
        };
        div().absolute().top_0().left_0().right_0().child(
            Self::top_bar(frame, compact, palette)
                .child(Self::column_controls(frame, false, palette))
                .child(crumbs)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(12.))
                        .text_color(palette.secondary)
                        .children(count),
                )
                .children(clear)
                .child(self.render_explore_zoom(palette)),
        )
    }

    /// How close the map is, at the right of the bar.
    fn render_explore_zoom(&self, palette: &Palette) -> impl IntoElement + use<> {
        let hover = palette.hover;
        let control = |id: &'static str,
                       label: &'static str,
                       shown: SharedString,
                       action: Box<dyn Action>| {
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(label)
                .min_w(px(26.))
                .px(px(6.))
                .py(px(3.))
                .rounded(px(7.))
                .text_center()
                .hover(move |style| style.bg(hover))
                .child(shown)
                .tooltip(tip::plain(label))
                .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
        };
        div()
            .flex_none()
            .flex()
            .items_center()
            .ml(px(4.))
            .rounded(px(7.))
            .bg(palette.field)
            .text_size(px(12.))
            .text_color(palette.fg)
            .child(control(
                "explore-out",
                lang::explore::zoom_out(),
                "−".into(),
                Box::new(ExploreZoomOut),
            ))
            .child(
                control(
                    "explore-whole",
                    lang::explore::show_the_whole_map(),
                    format!("{:.0}%", self.explorer.wanted.zoom * 100.).into(),
                    Box::new(ExploreWholeMap),
                )
                // The buttons stay where they are as the figure grows.
                .w(px(54.))
                .whitespace_nowrap(),
            )
            .child(control(
                "explore-in",
                lang::explore::zoom_in(),
                "+".into(),
                Box::new(ExploreZoomIn),
            ))
    }

    fn render_explore_foot(&self, palette: &Palette) -> impl IntoElement + use<> {
        let map = &self.explorer.map;
        let foot = div()
            .absolute()
            .left(px(14.))
            .right(px(20.))
            .bottom(px(13.))
            .flex()
            .items_center()
            .gap(px(14.))
            .text_size(px(12.))
            .text_color(palette.muted);
        if map.stars.is_empty() {
            return foot.child(
                if self.indexed && !self.explorer.stale && self.library.notes.is_empty() {
                    lang::explore::there_are_no_notes_to_explore()
                } else {
                    lang::common::reading_the_notes()
                },
            );
        }
        let named = self.explorer.folders();
        let only = self.explorer.only.as_deref();
        let hover = palette.hover;
        foot.child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .gap(px(2.))
                .overflow_hidden()
                .children(named.into_iter().map(|group| {
                    let folder = group.to_path_buf();
                    let name = SharedString::from(group.to_string_lossy().into_owned());
                    let chosen = only == Some(group);
                    let pill = div()
                        .id(name.clone())
                        .role(Role::Button)
                        .aria_label(name.clone())
                        .aria_selected(chosen)
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .px(px(9.))
                        .py(px(3.))
                        .rounded_full()
                        .hover(move |style| style.bg(hover))
                        .child(
                            div()
                                .size(px(8.))
                                .rounded_full()
                                .bg(self.map_colour(group, palette)),
                        )
                        .child(name)
                        .on_click(move |_, window, cx| {
                            window.dispatch_action(
                                Box::new(ExploreFolder {
                                    folder: folder.clone(),
                                }),
                                cx,
                            )
                        });
                    if chosen {
                        pill.bg(palette.pressed).text_color(palette.fg)
                    } else if only.is_some() {
                        pill.opacity(0.6)
                    } else {
                        pill
                    }
                })),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::halo;

    #[test]
    fn the_halo_swells_once_and_is_still() {
        assert!(halo(0.29) > 3.9);
        assert_eq!(halo(0.), 0.);
        assert_eq!(halo(0.58), 0.);
        assert_eq!(halo(2.58), 0.);
    }
}

//! Explore keeps the connected notes in place. Selection changes the highlighted
//! paths and the inspector, leaving the camera alone.
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui_kit::{
    Action, AnyElement, App, AppContext, Bounds, ContentMask, Context, FocusHandle, FontWeight,
    Hsla, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement, Path as Drawn, PathBuilder, PinchEvent, Pixels, Point, Role,
    ScrollDelta, ScrollEvent, ShapedLine, SharedString, StatefulInteractiveElement, Styled, Task,
    TextAlign, TextRun, Window, canvas, div, fill, font, point, px, size,
};
use russmd_core::dates;
use russmd_core::explore::{Map, Star};
use russmd_core::theme::Accent;

use super::{Selection, SheetState, Workspace, columns, nav_row};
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

/// The key context of the page while it has the keyboard.
pub const EXPLORE_CONTEXT: &str = "Explore";

const STRIP: f32 = 50.;
const FOOT: f32 = 52.;
/// Small maps can show every title that fits without collisions.
const SMALL_MAP: usize = 40;
/// How many notes can have their titles on the map, and from how many notes on the map is
/// crowded: the arrow keys then go between those, and the titles are on paper.
const MOST_LINKED: usize = 60;
const CROWDED: usize = 250;
/// The most faint lines drawn. More are a fog that says nothing and takes long to draw,
/// so in a large folder they are the ones between the notes most linked to; the rest show
/// on hover or selection.
const MANY_LINKS: usize = 1000;
/// How far the map can be zoomed into, and how much closer each step is.
const CLOSEST_ZOOM: f32 = 16.;
const ZOOM_STEP: f32 = 1.6;
/// How much of a dot is left when another folder is the one on show.
const FADED: f32 = 0.1;
/// The accents a folder without a colour of its own is given on the map.
const SPARE: [Accent; 6] = [
    Accent::InkBlue,
    Accent::Ochre,
    Accent::Forest,
    Accent::Plum,
    Accent::Red,
    Accent::Petrol,
];

#[derive(Clone, Copy, Default)]
struct Spot {
    x: f32,
    y: f32,
}

/// How the map is looked at: how close, and how far its middle is from the page's.
#[derive(Clone, Copy, PartialEq)]
struct View {
    zoom: f32,
    x: f32,
    y: f32,
}

impl View {
    const WHOLE: View = View {
        zoom: 1.,
        x: 0.,
        y: 0.,
    };

    fn is_whole(&self) -> bool {
        self.zoom < 1.005
    }

    /// This much closer, with what is at `about` (from the middle of the page) kept
    /// where it is.
    fn closer(self, by: f32, about: (f32, f32), page: (f32, f32)) -> View {
        let zoom = (self.zoom * by).clamp(1., CLOSEST_ZOOM);
        let part = zoom / self.zoom;
        View {
            zoom,
            x: about.0 - (about.0 - self.x) * part,
            y: about.1 - (about.1 - self.y) * part,
        }
        .kept_in(page)
    }

    fn moved(self, x: f32, y: f32, page: (f32, f32)) -> View {
        View {
            x: self.x + x,
            y: self.y + y,
            ..self
        }
        .kept_in(page)
    }

    /// The map cannot be moved off the page.
    fn kept_in(self, page: (f32, f32)) -> View {
        let most = |side: f32| (self.zoom - 1.) * side / 2.;
        View {
            x: self.x.clamp(-most(page.0), most(page.0)),
            y: self.y.clamp(-most(page.1), most(page.1)),
            ..self
        }
    }

    /// Part of the way from this to another. What a zoom keeps in its place stays there
    /// all the way.
    fn towards(self, to: View, part: f32) -> View {
        let mix = |a: f32, b: f32| a + (b - a) * part;
        View {
            zoom: mix(self.zoom, to.zoom),
            x: mix(self.x, to.x),
            y: mix(self.y, to.y),
        }
    }
}

// Reserve room for a marker, title and the paths around them.
fn label_budget(page: (f32, f32), connected: usize, zoom: f32) -> usize {
    let area = page.0 * (page.1 - STRIP - FOOT).max(0.);
    let visible = connected as f32 / zoom.powi(2);
    let space = if visible > CROWDED as f32 {
        42000.
    } else {
        24000.
    };
    (area / space).clamp(4., MOST_LINKED as f32) as usize
}

fn degree(star: &Star) -> usize {
    star.into.len() + star.out.len()
}

/// The opening pulse settles into a slow, small change in the outer halo.
fn halo(seconds: f32) -> f32 {
    if seconds < 0.58 {
        return 4. * (std::f32::consts::PI * seconds / 0.58).sin();
    }
    1.25 * (1. - ((seconds - 0.58) * std::f32::consts::FRAC_PI_2).cos())
}
/// The lines between the dots, once the dots are at rest.
type Kept = Rc<RefCell<Option<([u32; 7], Drawn)>>>;

pub(super) struct Explorer {
    pub(super) focus: FocusHandle,
    map: Arc<Map>,
    /// The notes, those most linked to first, and how many are worth a title from afar.
    most: Vec<usize>,
    worth: usize,
    /// Its links, those between the notes most linked to first.
    faint: Vec<usize>,
    /// The notes have been read again since the map was made.
    stale: bool,
    made: usize,
    making: Option<Task<()>>,
    /// Selected note, or none for the overview.
    middle: Option<PathBuf>,
    /// The notes gone through to get here, the last of them the latest.
    trail: Vec<PathBuf>,
    expanded: bool,

    pulse: Option<Task<()>>,
    /// The same as they are on the page, with the view taken into account.
    seen: Vec<Spot>,
    refining: Option<(Instant, Vec<Spot>)>,
    page: (f32, f32),
    /// How the map is looked at now, and how it is to be.
    view: View,
    wanted: View,
    /// Where the pointer was as it drags the map, and whether it has.
    held: Option<Point<Pixels>>,
    dragged: bool,
    /// The folder on show, when it is not all of them.
    only: Option<PathBuf>,
    /// The note under the pointer, or chosen with the arrow keys.
    hot: Option<usize>,
    /// When the notes last set off, and when the last frame was.
    since: Instant,
    last: Option<Instant>,
    kept: Kept,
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
            map: Arc::default(),
            most: Vec::new(),
            worth: 0,
            faint: Vec::new(),
            stale: true,
            made: 0,
            making: None,
            middle: None,
            trail: Vec::new(),
            expanded: false,
            pulse: None,
            seen: Vec::new(),
            refining: None,
            page: (0., 0.),
            view: View::WHOLE,
            wanted: View::WHOLE,
            held: None,
            dragged: false,
            only: None,
            hot: None,
            since: Instant::now(),
            last: None,
            kept: Rc::default(),
        }
    }

    fn middle(&self) -> Option<usize> {
        self.map.find(self.middle.as_deref()?)
    }

    fn set_off(&mut self) {
        self.hot = None;
        self.since = Instant::now();
        self.last = None;
    }

    fn take(&mut self, map: Map) {
        self.refining = None;
        let first = self.map.stars.is_empty();
        self.trail.retain(|note| map.find(note).is_some());
        if self
            .middle
            .as_deref()
            .is_some_and(|note| map.find(note).is_none())
        {
            self.middle = self.trail.last().cloned();
        }
        let count = |note: usize| degree(&map.stars[note]);
        let worth = |note: usize| count(note) > 0;
        self.most = (0..map.stars.len()).collect();
        self.most
            .sort_by_key(|note| (!worth(*note), std::cmp::Reverse(count(*note)), *note));
        self.worth = self.most.iter().filter(|note| worth(**note)).count();
        if self.worth == 0 {
            self.expanded = true;
        }
        self.faint = (0..map.links.len()).collect();
        self.faint.sort_by_key(|link| {
            let ends = &map.links[*link];
            let linked = count(ends.from).min(count(ends.to));
            (std::cmp::Reverse(linked), *link)
        });
        if let Some(only) = &self.only
            && !map.stars.iter().any(|star| star.group == *only)
        {
            self.only = None;
        }
        self.map = Arc::new(map);
        self.seen = vec![Spot::default(); self.map.stars.len()];
        self.made += 1;
        self.hot = None;
        self.last = None;
        if first {
            self.since = Instant::now();
        }
    }

    /// Fit only connected notes. Selection never changes the bounds.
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

        let to = self.wanted;
        let mut moving = false;
        let apart = (self.view.zoom / to.zoom - 1.).abs() * 400.
            + (self.view.x - to.x).abs()
            + (self.view.y - to.y).abs();
        if still || apart < 0.5 {
            self.view = to;
        } else {
            self.view = self.view.towards(to, 1. - (-14. * passed).exp());
            moving = true;
        }

        let (cx, cy) = self.centre();
        let (mut lo, mut hi) = ((1f32, 1f32), (-1f32, -1f32));
        for &i in &self.most[..self.worth] {
            let (x, y) = self.map.stars[i].place;
            lo = (lo.0.min(x), lo.1.min(y));
            hi = (hi.0.max(x), hi.1.max(y));
        }
        let project = |v: f32, a: f32, b: f32, half: f32, pad: f32| {
            (v - (a + b) * 0.5) * 2. * (half - pad).max(0.) / (b - a).max(0.15) * self.view.zoom
        };
        let span = (self.worth as f32).sqrt();
        for &i in &self.most[..self.worth] {
            let (x, y) = self.map.stars[i].place;
            self.seen[i] = Spot {
                x: cx + self.view.x + project(x, lo.0, hi.0, cx.min(165. * span), 80.),
                y: cy + self.view.y + project(y, lo.1, hi.1, (cy - STRIP).min(112. * span), 58.),
            };
        }
        if let Some((started, from)) = &self.refining {
            let t = started.elapsed().as_secs_f32() / motion::lasting(180).as_secs_f32();
            if still || t >= 1. || self.held.is_some() || self.view != self.wanted {
                self.refining = None;
            } else {
                let part = t * t * (3. - 2. * t);
                for &i in &self.most[..self.worth] {
                    let to = &mut self.seen[i];
                    to.x = from[i].x + (to.x - from[i].x) * part;
                    to.y = from[i].y + (to.y - from[i].y) * part;
                }
                moving = true;
            }
        }
        moving
    }
    /// The middle of the part of the page the map is on.
    fn centre(&self) -> (f32, f32) {
        (self.page.0 / 2., (STRIP + self.page.1 - FOOT) / 2.)
    }

    fn is_on_show(&self, star: &Star) -> bool {
        self.only.as_ref().is_none_or(|only| star.group == *only)
    }

    /// Whether a note is on the part of the page that is for the map.
    fn in_view(&self, at: usize) -> bool {
        let spot = self.seen[at];
        (0. ..self.page.0).contains(&spot.x) && (STRIP..self.page.1 - FOOT).contains(&spot.y)
    }

    fn label(&self, at: usize) -> String {
        let star = &self.map.stars[at];

        if star.daily
            && let Some(date) = star
                .rel
                .file_stem()
                .and_then(|f| f.to_str())
                .and_then(dates::parse_daily_stem)
            && star.title == dates::long_date(date)
        {
            return format!(
                "{} {} {}",
                dates::day_name(date).chars().take(3).collect::<String>(),
                date.day(),
                dates::month_name(date).chars().take(3).collect::<String>()
            );
        }
        if self.map.stars.len() <= SMALL_MAP
            && self
                .map
                .stars
                .iter()
                .enumerate()
                .any(|(i, s)| i != at && s.title == star.title)
            && let Some(parent) = star.rel.parent().filter(|p| !p.as_os_str().is_empty())
        {
            return format!("{} / {}", parent.display(), star.title);
        }
        star.title.clone()
    }

    /// The notes in view that can have their titles beside them, the most linked to
    /// first.
    fn named(&self) -> Vec<usize> {
        self.most[..self.worth]
            .iter()
            .copied()
            .filter(|at| self.is_on_show(&self.map.stars[*at]) && self.in_view(*at))
            .take(MOST_LINKED)
            .collect()
    }

    /// Zooms about a place on the page, or the chosen note, or the middle of the page.
    fn zoom(&mut self, by: f32, about: Option<(f32, f32)>) {
        let centre = self.centre();
        let chosen = self
            .hot
            .or_else(|| self.middle().filter(|&i| self.in_view(i)))
            .map(|at| (self.seen[at].x, self.seen[at].y));
        let (x, y) = about.or(chosen).unwrap_or(centre);
        self.wanted = self
            .wanted
            .closer(by, (x - centre.0, y - centre.1), self.page);
    }

    /// Moves the map with the hand, at once.
    fn drag(&mut self, x: f32, y: f32) {
        self.wanted = self.wanted.moved(x, y, self.page);
        self.view = self.wanted;
    }

    fn radius(&self, at: usize) -> f32 {
        let density = (self.page.0 * self.page.1 / (self.worth.max(1) as f32)).sqrt();
        let scale = (density / 125. * self.view.zoom).clamp(0.25, 1.);
        (4. + (degree(&self.map.stars[at]) as f32).sqrt().min(4.) * 2.6) * scale
    }
    fn nearest(&self, x: f32, y: f32) -> Option<usize> {
        self.most[..self.worth]
            .iter()
            .copied()
            .filter(|&i| self.is_on_show(&self.map.stars[i]) && self.in_view(i))
            .map(|i| {
                let spot = self.seen[i];
                (i, (spot.x - x).hypot(spot.y - y))
            })
            .filter(|(_, d)| *d < 24.)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|p| p.0)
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

/// Everything that is painted and not laid out.
pub(super) struct Picture {
    /// The faint lines, and those of the note under the pointer.
    faint: Vec<((f32, f32), (f32, f32))>,
    faint_colour: Hsla,
    /// The key the faint lines are kept under while nothing moves.
    keep: Option<[u32; 7]>,
    kept: Kept,
    trace: Option<f32>,
    lit: Vec<((f32, f32), (f32, f32))>,
    accent: Hsla,
    dots: Vec<(f32, f32, f32, Hsla)>,
    strands: Vec<Strand>,
    labels: Vec<(f32, f32, ShapedLine)>,
    /// What is behind a label where the dots are crowded.
    behind: Option<Hsla>,
}

impl Picture {
    /// Dots and lines alone, for a picture with a few of them.
    pub(super) fn small(
        dots: Vec<(f32, f32, f32, Hsla)>,
        strands: Vec<Strand>,
        accent: Hsla,
    ) -> Picture {
        Picture {
            faint: Vec::new(),
            faint_colour: accent,
            keep: None,
            kept: Rc::default(),
            trace: None,
            lit: Vec::new(),
            accent,
            dots,
            strands,
            labels: Vec::new(),
            behind: None,
        }
    }

    pub(super) fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let origin = bounds.origin;
        let faint = {
            let mut kept = self.kept.borrow_mut();
            match (&*kept, self.keep) {
                (Some((key, path)), Some(keep)) if *key == keep => Some(path.clone()),
                _ if self.faint.is_empty() => None,
                _ => {
                    let mut path = PathBuilder::stroke(px(0.8));
                    for (from, to) in &self.faint {
                        bowed(&mut path, *from, *to, origin);
                    }
                    let path = path.build().ok();
                    *kept = self.keep.zip(path.clone());
                    path
                }
            }
        };
        if let Some(path) = faint {
            window.paint_path(path, self.faint_colour);
        }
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
        let dot = |x: f32, y: f32, radius: f32, colour: Hsla, window: &mut Window| {
            let corner = origin + point(px(x - radius), px(y - radius));
            let square = Bounds::new(corner, size(px(radius * 2.), px(radius * 2.)));
            window.paint_quad(fill(square, colour).corner_radii(px(radius)));
        };
        // In a layer of their own the dots are drawn together. Out of one, each is looked
        // up against all that is under it, which takes longer than drawing it.
        window.paint_layer(|window| {
            for (x, y, radius, colour) in &self.dots {
                dot(*x, *y, *radius, *colour, window);
            }
        });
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
                dot(d.0, d.1, 3., strand.colour, window);
            }
            if strand.ends.0 {
                dot(a.0, a.1, 3., strand.colour, window);
            }
        }
        for (x, y, line) in &self.labels {
            let at = origin + point(px(*x), px(*y));
            if let Some(colour) = self.behind {
                let corner = at - point(px(5.), px(1.));
                let room = size(line.width + px(10.), px(18.));
                window.paint_quad(fill(Bounds::new(corner, room), colour).corner_radii(px(9.)));
            }
            let _ = line.paint(at, px(16.), TextAlign::Left, None, window, cx);
        }
    }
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

    fn make_map(&mut self, cx: &mut Context<Self>) {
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

    pub(super) fn show_explore(
        &mut self,
        _: &ShowExplore,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_explore_page(window, cx);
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

    /// Select a note without changing the map layout.
    pub(super) fn explore_note(
        &mut self,
        action: &ExploreNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_explore_page(window, cx);
        self.explorer.focus.focus(window, cx);
        let explorer = &mut self.explorer;
        match explorer.trail.iter().position(|note| *note == action.note) {
            // Gone back to: what came after it is no longer the way here.
            Some(at) => explorer.trail.truncate(at + 1),
            None => explorer.trail.push(action.note.clone()),
        }
        explorer.middle = Some(action.note.clone());
        explorer.expanded = explorer.worth == 0;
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
            Some(note) => self.explore_note(&ExploreNote { note }, window, cx),
            None => self.show_explore_page(window, cx),
        }
    }

    /// Out to the map of every note, and from there back to the last note.
    pub(super) fn explore_every_note(
        &mut self,
        _: &ExploreEveryNote,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let explorer = &mut self.explorer;
        if explorer.middle.is_none() && (explorer.only.is_some() || !explorer.wanted.is_whole()) {
            // On the map, the whole of it first.
            explorer.only = None;
            explorer.wanted = View::WHOLE;
            explorer.made += 1;
            cx.notify();
            return;
        }
        self.explorer.middle = match self.explorer.middle {
            Some(_) => None,
            None => self.explorer.trail.last().cloned(),
        };
        self.explorer.set_off();
        cx.notify();
    }

    pub(super) fn explore_back(
        &mut self,
        _: &ExploreBack,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let trail = &self.explorer.trail;
        let to = match self.explorer.middle {
            Some(_) => trail.len().checked_sub(2),
            None => trail.len().checked_sub(1),
        };
        if let Some(note) = to.and_then(|at| trail.get(at)).cloned() {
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
        explorer.only =
            (explorer.only.as_ref() != Some(&action.folder)).then(|| action.folder.clone());
        explorer.hot = None;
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
        let action: Box<dyn Action> = match (chosen, &self.explorer.middle) {
            (Some(star), _) if Some(&star.rel) != self.explorer.middle.as_ref() => {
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
        let explorer = &self.explorer;
        let middle = explorer.middle();
        let from = explorer.hot.or(middle).filter(|&at| explorer.in_view(at));
        let (x, y) = match from {
            Some(at) => (explorer.seen[at].x, explorer.seen[at].y),
            None => explorer.named().first().map_or(explorer.centre(), |at| {
                (explorer.seen[*at].x, explorer.seen[*at].y)
            }),
        };
        // Among thousands of dots the next is rarely the one wanted, so it is the next
        // of those with a title that is gone to.
        let named = (middle.is_none() && explorer.worth > CROWDED).then(|| explorer.named());
        let next = explorer
            .seen
            .iter()
            .enumerate()
            .filter(|(at, _)| {
                Some(*at) != from
                    && explorer.in_view(*at)
                    && explorer.is_on_show(&explorer.map.stars[*at])
                    && named.as_ref().is_none_or(|names| names.contains(at))
            })
            .filter_map(|(at, spot)| {
                let (dx, dy) = (spot.x - x, spot.y - y);
                let on = dx * across + dy * down;
                let off = (dx * down).abs() + (dy * across).abs();
                (on > 1. || from.is_none()).then_some((at, on + off * 2.))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((at, _)) = next {
            self.explorer.hot = Some(at);
            cx.notify();
        }
    }

    // ----- Drawing ---------------------------------------------------------------------

    pub(super) fn render_explore_row(&self, palette: &Palette) -> impl IntoElement + use<> {
        nav_row(
            "explore-row",
            Icon::Explore,
            "Explore",
            None,
            self.selection == Selection::Explore,
            Box::new(ExploreOpenNote),
            palette,
        )
    }

    /// A colour for each folder: the one it was given, or one of those that are left.
    pub(super) fn folder_colours<'a>(
        &self,
        groups: impl Iterator<Item = &'a Path>,
        palette: &Palette,
        cx: &App,
    ) -> HashMap<PathBuf, Hsla> {
        let given: Vec<(PathBuf, Option<Accent>)> = groups
            .map(|group| (group.to_path_buf(), self.folder_colour(group, cx)))
            .collect();
        let mut spare = SPARE
            .into_iter()
            .filter(|accent| !given.iter().any(|(_, colour)| *colour == Some(*accent)))
            .collect::<Vec<_>>();
        if spare.is_empty() {
            spare.extend(SPARE);
        }
        let mut spare = spare.into_iter().cycle();
        given
            .iter()
            .map(|(group, colour)| {
                let plain = group.as_os_str().is_empty()
                    || group == Path::new(&self.daily_folder)
                    || group == Path::new(russmd_core::library::INBOX_FOLDER);
                let colour = match colour {
                    Some(colour) => palette.folder_colour(*colour),
                    None if plain => palette.muted,
                    None => spare
                        .next()
                        .map_or(palette.muted, |accent| palette.folder_colour(accent)),
                };
                (group.clone(), colour)
            })
            .collect()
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
        self.explorer.page = (width, height);
        let middle = self.explorer.middle();
        let moving = self.explorer.advance();
        let animate = middle.is_some_and(|at| self.explorer.in_view(at))
            && !motion::still()
            && motion::plays_in(window);
        let seconds = animate.then(|| {
            self.explorer.since.elapsed().as_secs_f32() / motion::lasting(1000).as_secs_f32()
        });
        if moving || seconds.is_some_and(|t| t < 0.58) {
            window.request_animation_frame();
        } else if animate && self.explorer.pulse.is_none() {
            self.explorer.pulse = Some(cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(66))
                    .await;
                let _ = this.update(cx, |this, cx| {
                    this.explorer.pulse = None;
                    if this.exploring() {
                        cx.notify();
                    }
                });
            }));
        }
        let colours = self.folder_colours(self.explorer.map.groups().into_keys(), palette, cx);

        let picture = self.explore_picture(seconds, &colours, moving, palette, window);
        let page = div()
            .id("explore")
            .role(Role::Group)
            .aria_label("Explore")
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
                    if let Some(at) = this.explorer.nearest(x, y) {
                        let note = this.explorer.map.stars[at].rel.clone();
                        if event.click_count() == 2 {
                            window.dispatch_action(Box::new(OpenNote { note }), cx);
                        } else {
                            window.dispatch_action(Box::new(ExploreNote { note }), cx);
                        }
                    } else if this.explorer.middle.is_some() {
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
                            .child("No connections yet"),
                    )
                    .child("Link two notes with [[a note title]]"),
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
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, cx| {
                        let map = Bounds::from_corners(
                            bounds.origin + point(px(0.), px(STRIP)),
                            bounds.bottom_right() - point(px(0.), px(FOOT * 0.9)),
                        );
                        window.with_content_mask(Some(ContentMask { bounds: map }), |window| {
                            picture.paint(bounds, window, cx)
                        });
                    },
                )
                .absolute()
                .size_full(),
            )
            .child(self.render_explore_head(frame, middle, palette))
            .child(self.render_explore_foot(&colours, palette));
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
        &self,
        seconds: Option<f32>,
        colours: &HashMap<PathBuf, Hsla>,
        moving: bool,
        palette: &Palette,
        window: &mut Window,
    ) -> Picture {
        let explorer = &self.explorer;
        let (map, spots) = (&explorer.map, &explorer.seen);
        let middle = explorer.middle();

        let (width, height) = explorer.page;
        let focus = middle
            .filter(|&i| degree(&map.stars[i]) > 0)
            .or(explorer.hot);
        let place = |at: usize| (spots[at].x, spots[at].y);
        let faint = explorer
            .faint
            .iter()
            .map(|link| &map.links[*link])
            .filter(|link| {
                [link.from, link.to].iter().all(|at| {
                    explorer.is_on_show(&map.stars[*at])
                        && (explorer.view.is_whole() || explorer.in_view(*at))
                })
            })
            .take(MANY_LINKS)
            .map(|link| (place(link.from), place(link.to)))
            .collect();
        let dense = explorer.worth as f32 / explorer.view.zoom.powi(2) > CROWDED as f32;
        let strength = match (dense, focus.is_some()) {
            (true, true) => 0.018,
            (true, false) => 0.05,
            (false, true) => 0.11,
            _ => 0.23,
        };
        let mut near = std::collections::HashSet::new();
        // Limit overdraw at hubs. The inspector lists every edge.
        let mut lit = Vec::new();
        if let Some(i) = focus {
            near.insert(i);
            for &idx in map.stars[i].out.iter().chain(&map.stars[i].into) {
                let edge = &map.links[idx];
                near.extend([edge.from, edge.to]);
                if lit.len() < 64 && (explorer.in_view(edge.from) || explorer.in_view(edge.to)) {
                    lit.push((place(edge.from), place(edge.to)));
                }
            }
        }
        let mut dots = Vec::new();
        for i in explorer.most[..explorer.worth]
            .iter()
            .rev()
            .copied()
            .filter(|&i| Some(i) != focus)
            .chain(focus.filter(|&i| degree(&map.stars[i]) > 0))
        {
            if !explorer.in_view(i) {
                continue;
            }
            let star = &map.stars[i];
            let colour = colours.get(&star.group).copied().unwrap_or(palette.muted);
            let (x, y) = place(i);
            let radius = explorer
                .radius(i)
                .max(if focus == Some(i) { 7. } else { 0. })
                * if explorer.hot == Some(i) { 1.12 } else { 1. };
            if middle == Some(i) {
                let ring = radius + 5.;
                dots.push((
                    x,
                    y,
                    ring + 5. + seconds.map_or(0., halo),
                    palette.accent.opacity(0.12),
                ));
                dots.push((x, y, ring, palette.accent));
                dots.push((x, y, ring - 2., palette.bg));
            } else if radius > 4. {
                dots.push((x, y, radius + 2., palette.bg));
            }
            let opacity = if !explorer.is_on_show(star) {
                FADED
            } else if focus.is_some() && !near.contains(&i) {
                if dense { 0.2 } else { 0.44 }
            } else if dense && !near.contains(&i) {
                0.66
            } else {
                1.
            };
            dots.push((x, y, radius, colour.opacity(opacity)));
        }
        let trace = seconds.filter(|t| *t < 0.54).map(|t| t / 0.54);
        Picture {
            faint,
            faint_colour: palette.fg.opacity(strength),
            keep: (!moving).then_some([
                explorer.made as u32,
                middle.map_or(0, |at| at as u32 + 1),
                width.to_bits(),
                // The page is not always in the same place in the window.
                height.to_bits() ^ f32::from(window.viewport_size().width).to_bits(),
                explorer.view.zoom.to_bits(),
                explorer.view.x.to_bits(),
                explorer.view.y.to_bits(),
            ]),
            kept: explorer.kept.clone(),
            lit,
            accent: palette.accent,
            dots,
            strands: Vec::new(),
            trace,
            labels: self.explore_labels(&near, palette, window),
            behind: Some(palette.bg),
        }
    }
    fn explore_labels(
        &self,
        near: &std::collections::HashSet<usize>,
        palette: &Palette,
        window: &mut Window,
    ) -> Vec<(f32, f32, ShapedLine)> {
        let explorer = &self.explorer;
        let hot = explorer.hot;
        let middle = explorer.middle();

        let budget = label_budget(explorer.page, explorer.worth, explorer.view.zoom);
        let mut wanted = explorer.named();
        if wanted.len() > budget {
            if let Some(i) = middle
                .or(hot)
                .filter(|&i| degree(&explorer.map.stars[i]) > 0)
            {
                wanted = explorer
                    .map
                    .beside(i)
                    .filter(|&n| explorer.in_view(n))
                    .take(budget)
                    .collect();
            } else {
                wanted.sort_by_key(|&i| explorer.map.stars[i].daily);
                wanted.truncate(budget);
            }
        }
        for i in [middle, hot].into_iter().flatten() {
            if explorer.in_view(i) {
                wanted.retain(|n| *n != i);
                wanted.insert(0, i);
            }
        }
        let mut taken: Vec<[f32; 4]> = Vec::new();
        let mut labels = Vec::new();
        for at in &wanted {
            let spot = explorer.seen[*at];
            let mut face = font(SANS);
            face.weight = if middle == Some(*at) {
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
                    palette.muted
                },
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let line = window
                .text_system()
                .shape_line(title.into(), px(12.5), &[run], None);
            let half = f32::from(line.width) / 2. + 4.;
            let radius = explorer
                .radius(*at)
                .max(if middle == Some(*at) { 7. } else { 0. });
            for top in [spot.y + radius + 9., spot.y - radius - 25.] {
                // Whole, beside a dot that is near the edge of the page.
                let x = spot.x.min(explorer.page.0 - half - 6.).max(half + 6.);
                let place = [x - half, top, x + half, top + 16.];
                let clear = taken.iter().all(|other| {
                    place[0] > other[2]
                        || place[2] < other[0]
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
                    && top + 16. <= explorer.page.1 - FOOT
                    && (clear || hot == Some(*at) || middle == Some(*at))
                {
                    taken.push(place);
                    labels.push((place[0] + 4., top, line));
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
                                    let &at = e.most.get(e.worth + n)?;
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
                .map_or_else(|| "Notes".to_string(), |f| f.display().to_string());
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
                            .mt(px(14.))
                            .py(px(5.))
                            .text_center()
                            .rounded(px(7.))
                            .bg(p.field)
                            .text_color(p.fg)
                            .hover(move |style| style.bg(hover))
                            .child("Open note")
                            .on_click(move |_, window, cx| {
                                window
                                    .dispatch_action(Box::new(OpenNote { note: note.clone() }), cx)
                            }),
                    ),
            );
            for (label, indices, incoming) in [
                ("Links here", &star.into, true),
                ("Links to", &star.out, false),
            ] {
                if indices.is_empty() {
                    continue;
                }
                pane = pane
                    .child(heading(format!("{label}   {}", indices.len())))
                    .child(rows(label, indices.len(), Rows::Links(i, incoming)));
            }
            if degree(star) == 0 {
                pane = pane.child(heading("No links yet".into()));
            }
        } else {
            pane = pane.child(
                div()
                    .px(px(9.))
                    .text_color(p.fg)
                    .text_size(px(17.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Connections"),
            );
            if e.worth > 0 {
                pane = pane.child(heading("Most connected".into())).children(
                    e.most[..e.worth].iter().take(6).map(|&i| {
                        let star = &map.stars[i];
                        self.connection_row(
                            i,
                            format!("{} incoming · {} outgoing", star.into.len(), star.out.len()),
                            p,
                        )
                    }),
                );
            }
        }
        let count = map.stars.len() - e.worth;
        if count > 0 {
            let expanded = e.expanded;
            pane = pane.child(
                div()
                    .id("unlinked")
                    .role(Role::Button)
                    .mt(px(16.))
                    .p(px(9.))
                    .rounded(px(7.))
                    .hover(move |style| style.bg(hover))
                    .child(format!(
                        "{}  {count} {} without links",
                        if expanded { "⌄" } else { "›" },
                        if count == 1 { "note" } else { "notes" }
                    ))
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
        palette: &Palette,
    ) -> impl IntoElement + use<> {
        let explorer = &self.explorer;
        let hover = palette.hover;
        let trail = &explorer.trail;
        let mut crumbs = div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .overflow_hidden();
        for (nth, note) in trail.iter().enumerate().skip(trail.len().saturating_sub(5)) {
            let now = explorer.middle.as_ref() == Some(note);
            let title = explorer
                .map
                .find(note)
                .map_or_else(String::new, |at| explorer.map.stars[at].title.clone());
            if nth > trail.len().saturating_sub(5) {
                crumbs = crumbs.child(div().flex_none().text_color(palette.muted).child("›"));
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
                    .child("Explore"),
            );
        }
        let pressed = palette.pressed;
        div().absolute().top_0().left_0().right_0().child(
            div()
                .h(px(STRIP))
                .flex()
                .items_center()
                .gap(px(8.))
                .pl(px(16.))
                .pr(px(20.))
                .child(frame.beside_strip())
                .child(Self::column_controls(frame, false, palette))
                .child(crumbs)
                .children((middle.is_some() || !trail.is_empty()).then(|| {
                    let back = trail.last().cloned().filter(|_| middle.is_none());
                    div()
                        .id("explore-every-note")
                        .role(Role::Button)
                        .flex_none()
                        .px(px(11.))
                        .py(px(4.))
                        .rounded(px(7.))
                        .bg(palette.field)
                        .hover(move |style| style.bg(pressed))
                        .child(if middle.is_some() {
                            "Clear selection"
                        } else {
                            "Back to the note"
                        })
                        .on_click(move |_, window, cx| {
                            window.dispatch_action(
                                match &back {
                                    Some(note) => Box::new(ExploreNote { note: note.clone() }),
                                    None => Box::new(ExploreEveryNote),
                                },
                                cx,
                            )
                        })
                })),
        )
    }

    fn render_explore_foot(
        &self,
        colours: &HashMap<PathBuf, Hsla>,
        palette: &Palette,
    ) -> impl IntoElement + use<> {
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
                    "There are no notes to explore yet"
                } else {
                    "Reading the notes…"
                },
            );
        }
        let mut named: Vec<(&Path, usize)> = map
            .groups()
            .into_iter()
            .filter(|(group, _)| !group.as_os_str().is_empty())
            .collect();
        named.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        named.truncate(7);
        named.sort_unstable();
        let only = self.explorer.only.as_deref();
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
                .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
        };
        let counted = |count: usize, one: &str, many: &str| {
            format!("{count} {}", if count == 1 { one } else { many })
        };
        foot.child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .gap(px(2.))
                .overflow_hidden()
                .children(named.into_iter().map(|(group, _)| {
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
                                .bg(colours.get(group).copied().unwrap_or(palette.muted)),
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
        .child(div().flex_none().child(match only {
            Some(only) => {
                let count = map.stars.iter().filter(|star| star.group == only).count();
                format!("{} in {}", counted(count, "note", "notes"), only.display())
            }
            None => format!(
                "{}, {}",
                counted(map.stars.len(), "note", "notes"),
                counted(map.links.len(), "link", "links")
            ),
        }))
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .rounded(px(7.))
                .bg(palette.field)
                .text_color(palette.fg)
                .child(control(
                    "explore-out",
                    "Zoom out",
                    "−".into(),
                    Box::new(ExploreZoomOut),
                ))
                .child(control(
                    "explore-whole",
                    "Show the whole map",
                    format!("{:.0}%", self.explorer.wanted.zoom * 100.).into(),
                    Box::new(ExploreWholeMap),
                ))
                .child(control(
                    "explore-in",
                    "Zoom in",
                    "+".into(),
                    Box::new(ExploreZoomIn),
                )),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: (f32, f32) = (1000., 800.);

    #[test]
    fn labels_follow_the_available_space_and_zoom() {
        assert!(label_budget(PAGE, 5000, 1.) < label_budget(PAGE, 5000, 8.));
        assert!(label_budget(PAGE, 60, 1.) < 60);
        assert!(label_budget(PAGE, 60, 1.) > label_budget((540., 480.), 60, 1.));
        assert!(label_budget(PAGE, 13, 1.) >= 13);
    }

    #[test]
    fn halo_settles_into_a_smaller_four_second_cycle() {
        assert!(halo(0.29) > 3.9);
        assert_eq!(halo(0.58), 0.);
        assert!((halo(2.58) - 2.5).abs() < 0.001);
        assert!(halo(4.58).abs() < 0.001);
    }
    #[test]
    fn what_is_under_the_pointer_stays_there_as_the_map_is_zoomed() {
        // Where a place on the map is on the page, from its middle.
        let on_page = |view: View, x: f32| x * view.zoom + view.x;
        let before = View::WHOLE.closer(2., (100., 50.), PAGE);
        let place = (300. - before.x) / before.zoom;
        let after = before.closer(1.5, (300., -40.), PAGE);
        assert!((on_page(after, place) - 300.).abs() < 0.01, "{}", after.x);
        let half = before.towards(after, 0.5);
        assert!((on_page(half, place) - 300.).abs() < 0.01, "{}", half.x);
    }

    #[test]
    fn the_map_is_not_zoomed_or_moved_off_the_page() {
        let out = View::WHOLE.closer(0.2, (200., 100.), PAGE);
        assert!(out == View::WHOLE);
        assert!(View::WHOLE.moved(50., 50., PAGE) == View::WHOLE);
        let near = View::WHOLE.closer(100., (0., 0.), PAGE);
        assert_eq!(near.zoom, CLOSEST_ZOOM);
        let moved = near.moved(1e6, -1e6, PAGE);
        assert_eq!(moved.x, (CLOSEST_ZOOM - 1.) * 500.);
        assert_eq!(moved.y, -(CLOSEST_ZOOM - 1.) * 400.);
    }
}

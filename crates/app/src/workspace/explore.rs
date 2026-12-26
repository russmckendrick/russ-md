//! The Explore page (the plan, section 3.24; the design document, section 7.22): one note
//! in the middle, the notes that link to it on its left and the ones it links to on its
//! right, with every other note a dot behind them. Without a note in the middle it is the
//! map of them all.
//!
//! `core::explore` works out the links and the places, off the main thread and only while
//! the page is on show. Here each note has a [`Spot`], which springs to where the page
//! wants it, so going from one note to the next, or out to the map, is the same notes
//! moving and never a new picture. Frames are asked for only while something moves.

use gpui::prelude::FluentBuilder;
use std::cell::{Cell, RefCell};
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
    TextAlign, TextRun, Window, canvas, div, fill, font, point, px, relative, size,
};
use russmd_core::explore::{Map, Star};
use russmd_core::theme::Accent;

use super::{Selection, SheetState, Workspace, columns, nav_row};
use crate::actions::{
    ExploreBack, ExploreDown, ExploreEveryNote, ExploreFolder, ExploreGo, ExploreLeft, ExploreMore,
    ExploreNote, ExploreOpenNote, ExploreRight, ExploreUp, ExploreWholeMap, ExploreZoomIn,
    ExploreZoomOut, OpenNote, ShowExplore,
};
use crate::assets::Icon;
use crate::menus;
use crate::motion;
use crate::theme::{Palette, SANS};

/// The key context of the page while it has the keyboard.
pub const EXPLORE_CONTEXT: &str = "Explore";

/// The cards beside the note, and the note's own, which is as high as it needs to be.
const CARD: f32 = 196.;
const CARD_HEIGHT: f32 = 90.;
const NOTE: f32 = 276.;
/// How far apart the cards on one side are, from middle to middle.
const GAP: f32 = 106.;
const CLOSEST: f32 = 98.;
/// The most cards on a side.
const MOST: usize = 7;
/// The strip along the top, all that is above the cards, and the line along the foot.
const STRIP: f32 = 50.;
const HEAD: f32 = 96.;
const FOOT: f32 = 52.;
/// How stiff the springs are, and how soon they come to rest.
const STIFF: f32 = 120.;
const DAMP: f32 = 18.;
/// When a line starts to be drawn after the notes set off, how much later each next one
/// does, and how long each takes, in milliseconds.
const LINES_AFTER: f32 = 160.;
const LINE_EACH: f32 = 45.;
const LINE_TAKES: f32 = 480.;
/// Small maps can show every title that fits without collisions.
const SMALL_MAP: usize = 40;
/// How many notes can have their titles on the map, and from how many notes on the map is
/// crowded: the arrow keys then go between those, and the titles are on paper.
const MOST_LINKED: usize = 60;
const CROWDED: usize = 250;
/// The most faint lines drawn. More are a fog that says nothing and takes long to draw,
/// so in a large folder they are the ones between the notes most linked to; the rest show
/// under the pointer, and beside a note in the middle.
const MANY_LINKS: usize = 1000;
/// How far the map can be zoomed into, and how much closer each step is.
const CLOSEST_ZOOM: f32 = 16.;
const ZOOM_STEP: f32 = 1.6;
/// From how far in every note in view can have its title, and not only those linked to.
const EVERY_TITLE: f32 = 2.5;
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

/// Where a note is drawn now, and how much of a card it is: 0 is a dot.
#[derive(Clone, Copy, Default)]
struct Spot {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    w: f32,
    h: f32,
    card: f32,
    shown: f32,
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

/// Where the page wants a note.
#[derive(Clone, Copy)]
struct Aim {
    x: f32,
    y: f32,
    card: Option<Card>,
    shown: f32,
    /// How long it waits before it sets off, in milliseconds.
    wait: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Card {
    Middle,
    /// Beside the note: -1 for the left and 1 for the right.
    Side(f32),
}

/// A note beside the one in the middle.
#[derive(Clone)]
struct Neighbour {
    at: usize,
    side: f32,
    order: usize,
    line: SharedString,
    /// Each of the two links to the other.
    both: bool,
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
    /// The note in the middle, or none for the map of every note.
    middle: Option<PathBuf>,
    /// The notes gone through to get here, the last of them the latest.
    trail: Vec<PathBuf>,
    /// Which cards are on show when a side has more than fit: left and right.
    pages: [usize; 2],
    spots: Vec<Spot>,
    /// The same as they are on the page, with the view taken into account.
    seen: Vec<Spot>,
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
    /// How wide the note's card is, and the ones beside it: less on a narrow page.
    widths: (f32, f32),
    note_height: Rc<Cell<f32>>,
    kept: Kept,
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
            pages: [0, 0],
            spots: Vec::new(),
            seen: Vec::new(),
            page: (0., 0.),
            view: View::WHOLE,
            wanted: View::WHOLE,
            held: None,
            dragged: false,
            only: None,
            hot: None,
            since: Instant::now(),
            last: None,
            widths: (NOTE, CARD),
            note_height: Rc::new(Cell::new(200.)),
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

    /// Takes a new map: each note stays where it is drawn, and sets off from there.
    fn take(&mut self, map: Map) {
        let first = self.map.stars.is_empty();
        self.spots = map
            .stars
            .iter()
            .map(|star| {
                self.map
                    .find(&star.rel)
                    .and_then(|old| self.spots.get(old).copied())
                    .unwrap_or_default()
            })
            .collect();
        self.trail.retain(|note| map.find(note).is_some());
        if self
            .middle
            .as_deref()
            .is_some_and(|note| map.find(note).is_none())
        {
            self.middle = self.trail.last().cloned();
        }
        let count = |note: usize| map.stars[note].into.len();
        let worth = |note: usize| !map.stars[note].daily && count(note) > 0;
        self.most = (0..map.stars.len()).collect();
        self.most
            .sort_by_key(|note| (!worth(*note), std::cmp::Reverse(count(*note)), *note));
        self.worth = self.most.iter().filter(|note| worth(**note)).count();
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
        self.seen = self.spots.clone();
        self.made += 1;
        self.hot = None;
        self.last = None;
        if first {
            self.since = Instant::now();
        }
    }

    /// How many cards fit on a side.
    fn room(height: f32) -> usize {
        (((height - HEAD - FOOT) / CLOSEST) as usize).clamp(1, MOST)
    }

    /// The notes beside `middle` that are on show, and how many there are on each side.
    fn neighbours(&self, middle: usize, height: f32) -> (Vec<Neighbour>, [usize; 2]) {
        let map = &self.map;
        let out: Vec<_> = map.links_to(middle).collect();
        let here: Vec<_> = map
            .links_here(middle)
            .into_iter()
            .filter(|(from, _)| !out.iter().any(|(to, _)| to == from))
            .collect();
        let room = Self::room(height);
        let mut beside = Vec::new();
        for (side, list) in [&here, &out].into_iter().enumerate() {
            let pages = list.len().div_ceil(room).max(1);
            let first = self.pages[side] % pages * room;
            for (order, (at, link)) in list.iter().skip(first).take(room).enumerate() {
                beside.push(Neighbour {
                    at: *at,
                    side: if side == 0 { -1. } else { 1. },
                    order,
                    line: link.line.clone().into(),
                    both: side == 1 && map.links_to(*at).any(|(to, _)| to == middle),
                });
            }
        }
        (beside, [here.len(), out.len()])
    }

    fn side_distance(&self, width: f32) -> f32 {
        (width / 2. - self.widths.1 / 2. - 14.).min((width * 0.32).clamp(350., 440.))
    }

    // Centre the pair of columns when all links run in one direction.
    fn focus_x(&self, counts: [usize; 2]) -> f32 {
        let shift = (self.side_distance(self.page.0) + (self.widths.1 - self.widths.0) / 2.) / 2.;
        self.page.0 / 2.
            + match counts {
                [0, 0] => 0.,
                [0, _] => -shift,
                [_, 0] => shift,
                _ => 0.,
            }
    }

    /// Where every note belongs on a page this size.
    fn aims(&self, beside: &[Neighbour], counts: [usize; 2], width: f32, height: f32) -> Vec<Aim> {
        let (cx, cy) = (width / 2., (HEAD + height - FOOT) / 2.);
        let middle = self.middle();
        let spread = if middle.is_some() { 1.22 } else { 1. };
        let mut extent = (
            (cx - 70.).max(40.),
            ((height - HEAD - FOOT) / 2. - 16.).max(40.),
        );
        if self.map.stars.len() <= SMALL_MAP {
            extent = (extent.0.min(540.), extent.1.min(340.));
        }
        let mut aims: Vec<Aim> = self
            .map
            .stars
            .iter()
            .map(|star| Aim {
                x: cx + star.place.0 * extent.0 * spread,
                y: cy + star.place.1 * extent.1 * spread,
                card: None,
                shown: match middle {
                    Some(_) => 0.,
                    None if self.is_on_show(star) => 1.,
                    None => FADED,
                },
                wait: 0.,
            })
            .collect();
        let Some(middle) = middle else {
            return aims;
        };
        let cx = self.focus_x(counts);
        aims[middle] = Aim {
            x: cx,
            y: cy,
            card: Some(Card::Middle),
            shown: 1.,
            wait: 0.,
        };
        let out = self.side_distance(width);
        for card in beside {
            let count = beside
                .iter()
                .filter(|other| other.side == card.side)
                .count();
            let gap = ((height - HEAD - FOOT) / count as f32).min(GAP);
            let down = (card.order as f32 - (count as f32 - 1.) / 2.) * gap;
            aims[card.at] = Aim {
                x: cx + card.side * out,
                y: cy + down,
                card: Some(Card::Side(card.side)),
                shown: 1.,
                wait: card.order as f32 * 28.,
            };
        }
        aims
    }

    /// Moves every note towards its place. Whether any has still to arrive.
    fn advance(&mut self, aims: &[Aim], width: f32, height: f32) -> bool {
        let still = motion::still();
        let slowed = motion::lasting(1000).as_secs_f32();
        let now = Instant::now();
        let age = now.duration_since(self.since).as_secs_f32() * 1000. / slowed;
        let passed = self
            .last
            .replace(now)
            .map_or(0.008, |last| {
                now.duration_since(last).as_secs_f32() / slowed
            })
            .min(0.064);
        let steps = (passed / 0.008).ceil().max(1.);
        let step = passed / steps;
        let near = 1. - (-9. * passed).exp();
        let mut moving = false;
        // With a note in the middle the page is not zoomed. The map is as it was left on
        // the way back out.
        let to = if self.middle().is_some() {
            View::WHOLE
        } else {
            self.wanted
        };
        let apart = (self.view.zoom / to.zoom - 1.).abs() * 400.
            + (self.view.x - to.x).abs()
            + (self.view.y - to.y).abs();
        if still || apart < 0.5 {
            self.view = to;
        } else {
            self.view = self.view.towards(to, 1. - (-14. * passed).exp());
            moving = true;
        }
        for (spot, aim) in self.spots.iter_mut().zip(aims) {
            let (w, h) = match aim.card {
                Some(Card::Middle) => (self.widths.0, self.note_height.get()),
                Some(Card::Side(_)) => (self.widths.1, CARD_HEIGHT),
                None => (spot.w, spot.h),
            };
            let card = if aim.card.is_some() { 1. } else { 0. };
            if spot.w == 0. {
                // Not drawn before: it comes out from the middle of the page.
                spot.x = width / 2. + (aim.x - width / 2.) * 0.12;
                spot.y = height / 2. + (aim.y - height / 2.) * 0.12;
                (spot.w, spot.h) = if card > 0. {
                    (w, h)
                } else {
                    (CARD, CARD_HEIGHT)
                };
            }
            if still {
                (spot.x, spot.y, spot.w, spot.h) = (aim.x, aim.y, w, h);
                (spot.vx, spot.vy, spot.card, spot.shown) = (0., 0., card, aim.shown);
                continue;
            }
            if age >= aim.wait {
                for _ in 0..steps as usize {
                    spot.vx += ((aim.x - spot.x) * STIFF - spot.vx * DAMP) * step;
                    spot.vy += ((aim.y - spot.y) * STIFF - spot.vy * DAMP) * step;
                    spot.x += spot.vx * step;
                    spot.y += spot.vy * step;
                }
            }
            spot.w += (w - spot.w) * near;
            spot.h += (h - spot.h) * near;
            spot.card += (card - spot.card) * near;
            spot.shown += (aim.shown - spot.shown) * near;
            let far = (aim.x - spot.x).abs().max((aim.y - spot.y).abs());
            let turning = (spot.card - card).abs().max((spot.shown - aim.shown).abs());
            let growing = (spot.w - w).abs().max((spot.h - h).abs());
            if far > 0.2
                || spot.vx.abs().max(spot.vy.abs()) > 2.
                || turning > 0.004
                || growing > 0.3
            {
                moving = true;
            } else {
                (spot.x, spot.y, spot.w, spot.h) = (aim.x, aim.y, w, h);
                (spot.vx, spot.vy, spot.card, spot.shown) = (0., 0., card, aim.shown);
            }
        }
        let (cx, cy) = self.centre();
        self.seen.clone_from(&self.spots);
        for spot in &mut self.seen {
            spot.x = cx + (spot.x - cx) * self.view.zoom + self.view.x;
            spot.y = cy + (spot.y - cy) * self.view.zoom + self.view.y;
        }
        let moving = moving || (!still && age < LINES_AFTER + LINE_EACH * MOST as f32 + LINE_TAKES);
        if !moving {
            self.last = None;
        }
        moving
    }

    /// The middle of the part of the page the map is on.
    fn centre(&self) -> (f32, f32) {
        (self.page.0 / 2., (HEAD + self.page.1 - FOOT) / 2.)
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
        let from = if self.view.zoom < EVERY_TITLE && self.map.stars.len() > SMALL_MAP {
            self.worth
        } else {
            self.most.len()
        };
        self.most[..from]
            .iter()
            .copied()
            .filter(|at| self.is_on_show(&self.map.stars[*at]) && self.in_view(*at))
            .take(MOST_LINKED)
            .collect()
    }

    /// Zooms about a place on the page, or the chosen note, or the middle of the page.
    fn zoom(&mut self, by: f32, about: Option<(f32, f32)>) {
        if self.middle().is_some() {
            return;
        }
        let centre = self.centre();
        let chosen = self.hot.map(|at| (self.seen[at].x, self.seen[at].y));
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

    /// How much of the line to the `order`th card is drawn.
    fn line_drawn(&self, order: usize) -> f32 {
        if motion::still() {
            return 1.;
        }
        let slowed = motion::lasting(1000).as_secs_f32();
        let age = self.since.elapsed().as_secs_f32() * 1000. / slowed;
        let part = ((age - LINES_AFTER - LINE_EACH * order as f32) / LINE_TAKES).clamp(0., 1.);
        1. - (1. - part).powi(3)
    }

    fn radius(&self, at: usize) -> f32 {
        // Smaller where there are many, so that they do not run together.
        let part = (300. / self.map.stars.len() as f32).sqrt().clamp(0.45, 1.);
        let base = if self.map.stars.len() <= SMALL_MAP {
            4.5
        } else {
            3.
        };
        (base + (self.map.stars[at].into.len() as f32).sqrt().min(5.) * 2.7)
            * part
            * self.view.zoom.powf(0.4)
    }

    /// The dot nearest a point, if one is near enough to be meant.
    fn nearest(&self, x: f32, y: f32) -> Option<usize> {
        if self.middle().is_some() {
            return None;
        }
        self.seen
            .iter()
            .enumerate()
            .filter(|(at, spot)| spot.card < 0.5 && self.is_on_show(&self.map.stars[*at]))
            .map(|(at, spot)| (at, (spot.x - x).hypot(spot.y - y)))
            .filter(|(_, far)| *far < 26.)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(at, _)| at)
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
    let bend = (
        (from.0 + to.0) / 2. + (to.1 - from.1) * 0.16,
        (from.1 + to.1) / 2. - (to.0 - from.0) * 0.16,
    );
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
        self.explorer.making = Some(cx.spawn(async move |this, cx| {
            let map = cx
                .background_spawn(async move { Map::new(&library, &index, &before) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.explorer.take(map);
                cx.notify();
            });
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

    /// Puts a note in the middle.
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
        explorer.pages = [0, 0];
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

    /// The next cards on a side that has more than fit.
    pub(super) fn explore_more(
        &mut self,
        action: &ExploreMore,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.explorer.pages[usize::from(!action.here)] += 1;
        self.explorer.set_off();
        cx.notify();
    }

    /// `↩`: goes to the note that is chosen, and opens the one in the middle when none is.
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
            (Some(star), _) => Box::new(ExploreNote {
                note: star.rel.clone(),
            }),
            (None, Some(note)) => Box::new(OpenNote { note: note.clone() }),
            (None, None) => return,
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
        let can = explorer.middle().is_none() && !explorer.wanted.is_whole();
        explorer.held = can.then_some(event.position);
    }

    /// Chooses the nearest note that way: among the cards with a note in the middle, and
    /// among them all on the map.
    fn explore_step(&mut self, across: f32, down: f32, cx: &mut Context<Self>) {
        let explorer = &self.explorer;
        let middle = explorer.middle();
        let from = explorer.hot.or(middle);
        let (x, y) = match from {
            Some(at) => (explorer.seen[at].x, explorer.seen[at].y),
            None => explorer.named().first().map_or(explorer.centre(), |at| {
                (explorer.seen[*at].x, explorer.seen[*at].y)
            }),
        };
        // Among thousands of dots the next is rarely the one wanted, so it is the next
        // of those with a title that is gone to.
        let named =
            (middle.is_none() && explorer.map.stars.len() > CROWDED).then(|| explorer.named());
        let next = explorer
            .seen
            .iter()
            .enumerate()
            .filter(|(at, spot)| {
                let can = match (middle, &named) {
                    (Some(_), _) => spot.card > 0.5,
                    (None, Some(named)) => named.contains(at),
                    (None, None) => {
                        explorer.is_on_show(&explorer.map.stars[*at]) && explorer.in_view(*at)
                    }
                };
                can && Some(*at) != from && Some(*at) != middle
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

    /// The page, in the place of the note list and the sheet. It is on the glass, and the
    /// notes on it are paper.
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
        let width = f32::from(view.width) - frame.sidebar_width() - list;
        let height = f32::from(view.height);
        self.explorer.page = (width, height);
        self.explorer.widths = (
            (width * 0.31).clamp(NOTE, 360.).min(width * 0.34),
            (width * 0.22).clamp(CARD, 260.).min(width * 0.24),
        );
        let middle = self.explorer.middle();
        let (beside, counts) = middle.map_or_else(Default::default, |middle| {
            self.explorer.neighbours(middle, height)
        });
        let aims = self.explorer.aims(&beside, counts, width, height);
        let moving = self.explorer.advance(&aims, width, height);
        if moving {
            window.request_animation_frame();
        }
        let clear = middle.is_none();
        let colours = self.folder_colours(self.explorer.map.groups().into_keys(), palette, cx);
        let picture =
            self.explore_picture(&beside, &colours, moving, (width, height), palette, window);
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
                    let left = f32::from(window.viewport_size().width) - width;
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
                let left = f32::from(window.viewport_size().width) - width;
                let about = (
                    f32::from(event.position.x) - left,
                    f32::from(event.position.y),
                );
                this.explorer.zoom(1. + event.delta, Some(about));
                if this.explorer.middle().is_none() {
                    // The map is under the fingers, and does not follow after them.
                    this.explorer.view = this.explorer.wanted;
                }
                cx.notify();
            }))
            .on_scroll(cx.listener(move |this, event: &ScrollEvent, window, cx| {
                if this.explorer.middle().is_some() {
                    return;
                }
                let left = f32::from(window.viewport_size().width) - width;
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
                let inside = window.mouse_position().x > window.viewport_size().width - px(width);
                if !over && !inside && this.explorer.hot.take().is_some() {
                    cx.notify();
                }
            }))
            .on_click(cx.listener(|this, _, window, cx| {
                if std::mem::take(&mut this.explorer.dragged) {
                    return;
                }
                if let Some(star) = this
                    .explorer
                    .hot
                    .and_then(|at| this.explorer.map.stars.get(at))
                {
                    let note = star.rel.clone();
                    window.dispatch_action(Box::new(ExploreNote { note }), cx);
                }
            }));
        let page = if self.explorer.hot.is_some() {
            page.cursor_pointer()
        } else {
            page
        };
        let mut cards: Vec<usize> = (0..self.explorer.spots.len())
            .filter(|at| self.explorer.spots[*at].card > 0.03)
            .collect();
        cards.sort_by_key(|at| Some(*at) == middle);
        let cards: Vec<AnyElement> = cards
            .into_iter()
            .map(|at| self.render_explore_card(at, middle, &beside, palette, cx))
            .collect();
        page.child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    // The strip along the top and the foot are for words, so a map that is
                    // zoomed into stops short of them.
                    let map = if clear {
                        Bounds::from_corners(
                            bounds.origin + point(px(0.), px(STRIP)),
                            bounds.bottom_right() - point(px(0.), px(FOOT * 0.9)),
                        )
                    } else {
                        bounds
                    };
                    window.with_content_mask(Some(ContentMask { bounds: map }), |window| {
                        picture.paint(bounds, window, cx)
                    });
                },
            )
            .absolute()
            .size_full(),
        )
        .children(cards)
        .child(self.render_explore_head(frame, middle, counts, height, palette))
        .child(self.render_explore_foot(&colours, palette))
        .into_any_element()
    }

    fn explore_picture(
        &self,
        beside: &[Neighbour],
        colours: &HashMap<PathBuf, Hsla>,
        moving: bool,
        (width, height): (f32, f32),
        palette: &Palette,
        window: &mut Window,
    ) -> Picture {
        let explorer = &self.explorer;
        let (map, spots) = (&explorer.map, &explorer.seen);
        let middle = explorer.middle();
        let hot = explorer.hot;
        let place = |at: usize| (spots[at].x, spots[at].y);
        let shown = spots.iter().map(|spot| spot.shown).fold(0., f32::max);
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
            .take(if middle.is_none() { MANY_LINKS } else { 0 })
            .map(|link| (place(link.from), place(link.to)))
            .collect();
        let strength = match (middle, hot) {
            (Some(_), _) => 0.05,
            (None, Some(_)) => 0.06,
            (None, None) => 0.19,
        };
        let lit: Vec<_> = hot
            .map(|at| {
                map.beside(at)
                    .filter(|other| Some(*other) != middle)
                    .map(|other| (place(at), place(other)))
                    .collect()
            })
            .filter(|_| middle.is_none())
            .unwrap_or_default();
        let near: Vec<usize> = hot.map(|at| map.beside(at).collect()).unwrap_or_default();
        let dots = spots
            .iter()
            .enumerate()
            .filter_map(|(at, spot)| {
                let radius = explorer
                    .radius(at)
                    .max(if hot == Some(at) { 5. } else { 0. })
                    * (1. - spot.card);
                let out = spot.x < -radius || spot.x > width + radius;
                if radius < 0.3 || out || spot.y < -radius || spot.y > height + radius {
                    return None;
                }
                let star = &map.stars[at];
                let colour = if star.daily {
                    palette.muted
                } else {
                    colours.get(&star.group).copied().unwrap_or(palette.muted)
                };
                let aside =
                    middle.is_none() && hot.is_some() && hot != Some(at) && !near.contains(&at);
                let lifted = if hot == Some(at) { 1. } else { spot.shown };
                Some((
                    spot.x,
                    spot.y,
                    radius,
                    colour.opacity(lifted * if aside { 0.25 } else { 1. }),
                ))
            })
            .collect();
        let strands = middle
            .map(|middle| {
                let note = spots[middle];
                beside
                    .iter()
                    .map(|card| {
                        let spot = spots[card.at];
                        let from = (
                            note.x + card.side * note.w / 2. * note.card,
                            note.y + (spot.y - note.y) * 0.13,
                        );
                        let to = (spot.x - card.side * spot.w / 2. * spot.card, spot.y);
                        let bend = (to.0 - from.0) * 0.55;
                        let strong = hot == Some(card.at);
                        let there = hot.is_some_and(|hot| beside.iter().any(|card| card.at == hot));
                        Strand {
                            curve: [from, (from.0 + bend, from.1), (to.0 - bend, to.1), to],
                            drawn: explorer.line_drawn(card.order),
                            width: if strong { 2.4 } else { 1.5 },
                            colour: palette.accent.opacity(if there && !strong {
                                0.3
                            } else {
                                0.8
                            }),
                            ends: (card.side < 0. || card.both, card.side > 0.),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        Picture {
            faint,
            faint_colour: palette.fg.opacity(strength * shown.min(1.)),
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
            strands,
            labels: self.explore_labels(&near, palette, window),
            behind: (map.stars.len() > CROWDED).then(|| palette.bg.opacity(0.85)),
        }
    }

    /// The titles beside the dots: of the notes most linked to, as many as there is room
    /// for, or of the note under the pointer and the ones it is linked with.
    fn explore_labels(
        &self,
        near: &[usize],
        palette: &Palette,
        window: &mut Window,
    ) -> Vec<(f32, f32, ShapedLine)> {
        let explorer = &self.explorer;
        let hot = explorer.hot;
        let middle = explorer.middle();
        let wanted: Vec<usize> = match (hot, middle) {
            (Some(at), Some(_)) if explorer.seen[at].card < 0.5 => vec![at],
            (_, Some(_)) => return Vec::new(),
            (Some(at), None) => std::iter::once(at)
                .chain(near.iter().copied().take(40))
                .collect(),
            (None, None) => explorer.named(),
        };
        let slowed = motion::lasting(1000).as_secs_f32();
        let strength = if motion::still() || hot.is_some() {
            1.
        } else {
            ((explorer.since.elapsed().as_secs_f32() / slowed - 0.25) / 0.4).clamp(0., 1.)
        };
        if strength <= 0. {
            return Vec::new();
        }
        let mut taken: Vec<[f32; 4]> = Vec::new();
        let mut labels = Vec::new();
        for at in &wanted {
            let spot = explorer.seen[*at];
            let mut face = font(SANS);
            face.weight = FontWeight::SEMIBOLD;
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
                color: palette.fg.opacity(strength),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let line = window
                .text_system()
                .shape_line(title.into(), px(12.5), &[run], None);
            let half = f32::from(line.width) / 2. + 4.;
            let radius = explorer.radius(*at);
            for top in [spot.y - radius - 19., spot.y + radius + 3.] {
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
                if clear || hot == Some(*at) {
                    taken.push(place);
                    labels.push((place[0] + 4., top, line));
                    break;
                }
            }
        }
        labels
    }

    fn render_explore_card(
        &self,
        at: usize,
        middle: Option<usize>,
        beside: &[Neighbour],
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let explorer = &self.explorer;
        let spot = explorer.seen[at];
        let star = &explorer.map.stars[at];
        let note = star.rel.clone();
        let is_middle = Some(at) == middle;
        let neighbour = beside.iter().find(|card| card.at == at);
        let there = is_middle || neighbour.is_some();
        let hot = explorer.hot == Some(at) && !is_middle;
        // It opens out of its dot, and closes back into it.
        let dot = explorer.radius(at) * 2.;
        let (w, h) = (
            dot + (spot.w - dot) * spot.card,
            dot + (spot.h - dot) * spot.card,
        );
        let full = if is_middle {
            explorer.widths.0
        } else {
            explorer.widths.1
        };
        let title = div()
            .font_family(SANS)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(palette.fg)
            .child(star.title.clone());
        let folder = star
            .rel
            .parent()
            .filter(|folder| !folder.as_os_str().is_empty())
            .map_or("Notes".to_owned(), |folder| {
                folder.to_string_lossy().replace('/', " / ")
            });
        let content = if is_middle {
            let snippet = self
                .library
                .note_at(&star.rel)
                .map(|note| note.snippet.clone())
                .unwrap_or_default();
            let measured = explorer.note_height.clone();
            div()
                .w(px(full))
                .on_children_prepainted(move |children, window, _| {
                    let height = children
                        .first()
                        .map_or(200., |all| f32::from(all.size.height));
                    if (measured.replace(height) - height).abs() > 0.5 {
                        window.request_animation_frame();
                    }
                })
                .child(
                    div()
                        .px(px(22.))
                        .py(px(20.))
                        .child(
                            div()
                                .truncate()
                                .text_size(px(11.5))
                                .text_color(palette.muted)
                                .child(folder),
                        )
                        .child(
                            title
                                .mt(px(4.))
                                .text_size(px(23.))
                                .line_height(relative(1.18))
                                .line_clamp(3)
                                .text_ellipsis(),
                        )
                        .when(
                            star.into.is_empty() && explorer.map.links_to(at).next().is_none(),
                            |note| {
                                note.child(
                                    div()
                                        .mt(px(8.))
                                        .text_size(px(12.))
                                        .text_color(palette.muted)
                                        .child("No linked notes"),
                                )
                            },
                        )
                        .children((!snippet.is_empty()).then(|| {
                            div()
                                .mt(px(9.))
                                .text_size(px(13.5))
                                .line_height(relative(1.55))
                                .text_color(palette.secondary)
                                .line_clamp(6)
                                .text_ellipsis()
                                .child(snippet)
                        })),
                )
        } else {
            div()
                .w(px(full))
                .px(px(12.))
                .py(px(9.))
                .child(
                    div()
                        .truncate()
                        .text_size(px(11.))
                        .line_height(px(17.))
                        .text_color(palette.muted)
                        .child(folder),
                )
                .child(
                    title
                        .text_size(px(14.))
                        .line_height(relative(1.25))
                        .truncate(),
                )
                .children(neighbour.map(|card| {
                    div()
                        .mt(px(2.))
                        .text_size(px(12.))
                        .line_height(relative(1.35))
                        .text_color(palette.muted)
                        .line_clamp(2)
                        .text_ellipsis()
                        .child(card.line.clone())
                }))
        };
        let card = div()
            .id(("explore-card", at))
            .role(Role::Button)
            .aria_label(SharedString::from(star.title.clone()))
            .absolute()
            .left(px(spot.x - w / 2.))
            .top(px(spot.y - h / 2.))
            .w(px(w))
            .h(px(h))
            .rounded(px((if is_middle { 12f32 } else { 10. }).min(h / 2.)))
            .bg(palette.raised)
            .shadow(if is_middle {
                palette.paper_shadow()
            } else {
                palette.control_shadow()
            })
            .overflow_hidden()
            .opacity((spot.card * 1.3).min(1.))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left(px((w - full) / 2.))
                    .opacity(((spot.card - 0.35) / 0.65).clamp(0., 1.))
                    .child(content),
            );
        if !there {
            return card.into_any_element();
        }
        let action: Box<dyn Action> = if is_middle {
            Box::new(OpenNote { note: note.clone() })
        } else {
            Box::new(ExploreNote { note: note.clone() })
        };
        let card = if hot {
            card.border_1().border_color(palette.accent)
        } else {
            card
        };
        card.cursor_pointer()
            .occlude()
            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                let hot = (!is_middle).then_some(at);
                if this.explorer.hot != hot {
                    this.explorer.hot = hot;
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    let menu = this.note_menu(std::slice::from_ref(&note), cx);
                    menus::show(menu, event.position, window, cx);
                }),
            )
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                window.dispatch_action(action.boxed_clone(), cx);
            })
            .into_any_element()
    }

    fn render_explore_head(
        &self,
        frame: &columns::Frame,
        middle: Option<usize>,
        counts: [usize; 2],
        height: f32,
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
        let room = Explorer::room(height);
        let heading = |here: bool| {
            let side = usize::from(!here);
            let count = counts[side];
            let label = if here { "Links here" } else { "Links to" };
            let first = explorer.pages[side] % count.div_ceil(room).max(1) * room;
            let words = if count > room {
                format!(
                    "{label}, {} to {} of {count}",
                    first + 1,
                    (first + room).min(count)
                )
            } else {
                format!("{label} · {count}")
            };
            let visible = (count - first).clamp(1, room) as f32;
            let down = (visible - 1.) / 2. * ((height - HEAD - FOOT) / visible).min(GAP);
            let x = explorer.focus_x(counts);
            let y = explorer.centre().1;
            let distance = explorer.side_distance(explorer.page.0);
            let heading = div()
                .absolute()
                .left(px(
                    x + if here { -distance } else { distance } - explorer.widths.1 / 2.
                ))
                .top(px((y - down - CARD_HEIGHT / 2. - 31.).max(STRIP)))
                .id(label)
                .px(px(7.))
                .py(px(3.))
                .rounded(px(6.))
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.muted)
                .child(words);
            if count > room {
                heading
                    .role(Role::Button)
                    .aria_label("Show more links")
                    .hover(move |style| style.bg(hover))
                    .on_click(move |_, window, cx| {
                        window.dispatch_action(Box::new(ExploreMore { here }), cx)
                    })
            } else if count == 0 {
                heading.invisible()
            } else {
                heading
            }
        };
        let pressed = palette.pressed;
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .child(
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
                                "Show every note"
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
            .when(middle.is_some(), |head| {
                head.child(heading(true)).child(heading(false))
            })
    }

    /// What the colours are, on the map, or what the keys do, with a note in the middle.
    fn render_explore_foot(
        &self,
        colours: &HashMap<PathBuf, Hsla>,
        palette: &Palette,
    ) -> impl IntoElement + use<> {
        let map = &self.explorer.map;
        let foot = div()
            .absolute()
            .left(px(if self.explorer.middle.is_some() {
                23.
            } else {
                14.
            }))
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
        if self.explorer.middle.is_some() {
            return foot.child(div().truncate().child(
                "← ↑ ↓ →  Select     ↩  Follow link or open centre note     ⌫  Back     esc  Show every note",
            ));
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

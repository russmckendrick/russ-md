//! The ground under the map: the wash of the folders' colours and the contour lines, which
//! sway a little while the page is looked at (the design document, sections 7.22 and 9).
//!
//! Making the ground is `core`'s work ([`russmd_core::terrain`]) and is done off the main
//! thread for one way of looking at the map. Until there is one for a new way, the one from
//! before is stretched to it, so that the map can be dragged and zoomed without waiting.
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    AppContext, Bounds, Context, Corners, PathBuilder, Pixels, Point, RenderImage, Task, Window,
    point, px, size,
};
use russmd_core::terrain::{Hill, Inks, Strip, Terrain, drift};

use super::{Explorer, FOOT, STRIP, View};
use crate::motion;
use crate::theme::{Palette, shade};
use crate::workspace::Workspace;

/// How wide a contour line is.
const LINE: f32 = 0.95;
/// A note's hill is this much of the room the note has, and between these two. Zoomed in,
/// it grows as the map does.
const HILL: f32 = 0.45;
const WIDEST: f32 = 60.;
const NARROWEST: f32 = 20.;
/// How much of the map beyond the page is made with it, so that a short drag needs no more:
/// this much of each side, or a little when the whole map is on the page.
const BEYOND: f32 = 0.4;
const SWAY: f32 = 32.;
/// How long a new ground takes to come, in milliseconds.
const COMES: u64 = 220;
/// The time between two frames of the lines' movement. A line goes up to twelve points in a
/// second, so that this is less than half a point at a time. A large map has several times
/// the lines, and fewer frames.
const FRAME: Duration = Duration::from_millis(33);
const SLOW_FRAME: Duration = Duration::from_millis(50);
const BUSY: usize = 7000;

/// Where the map is on the page: its middle, and how far its edges are from that.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Frame {
    pub(super) middle: (f32, f32),
    pub(super) reach: (f32, f32),
}

impl Frame {
    /// Where a place on the map, from -1 to 1 each way, is on the page.
    pub(super) fn at(&self, place: (f32, f32)) -> (f32, f32) {
        (
            self.middle.0 + place.0 * self.reach.0,
            self.middle.1 + place.1 * self.reach.1,
        )
    }
}

/// What a ground was made for.
#[derive(Clone, PartialEq)]
struct Asked {
    made: usize,
    page: (f32, f32),
    zoom: f32,
    only: Option<PathBuf>,
    /// The notes in full colour, when the page is about one of them.
    circle: Option<PathBuf>,
    inks: Inks,
}

struct Laid {
    asked: Asked,
    terrain: Arc<Terrain>,
    image: Arc<RenderImage>,
    /// The way of looking at the map it was made for, and where its corner is on the page
    /// then.
    frame: Frame,
    corner: (f32, f32),
    since: Instant,
    clear: Option<Clear>,
}

/// The names the ground is clear behind, and the picture of that.
struct Clear {
    names: Vec<[f32; 4]>,
    shift: Shift,
    image: Arc<RenderImage>,
    /// How large it is on the page.
    size: (f32, f32),
}

#[derive(Default)]
pub(super) struct Ground {
    now: Option<Laid>,
    /// The one before, while the new one comes.
    before: Option<Laid>,
    /// Pictures that are no longer shown, to be taken out of the graphics memory.
    done_with: Vec<Arc<RenderImage>>,
    making: Option<Task<()>>,
    /// How long the lines have been moving, in seconds, and when that was last added to.
    seconds: f32,
    last: Option<Instant>,
}

/// From a place on a ground to one on the page.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Shift {
    by: (f32, f32),
    to: (f32, f32),
}

impl Shift {
    fn new(laid: &Laid, now: Frame) -> Shift {
        let side = |now: f32, was: f32| if was.abs() > 0.01 { now / was } else { 1. };
        let by = (
            side(now.reach.0, laid.frame.reach.0),
            side(now.reach.1, laid.frame.reach.1),
        );
        Shift {
            by,
            to: (
                now.middle.0 + (laid.corner.0 - laid.frame.middle.0) * by.0,
                now.middle.1 + (laid.corner.1 - laid.frame.middle.1) * by.1,
            ),
        }
    }

    fn at(&self, (x, y): (f32, f32)) -> (f32, f32) {
        (self.to.0 + x * self.by.0, self.to.1 + y * self.by.1)
    }

    fn back(&self, (x, y): (f32, f32)) -> (f32, f32) {
        ((x - self.to.0) / self.by.0, (y - self.to.1) / self.by.1)
    }
}

/// One ground as it is painted in this frame.
#[derive(Clone)]
pub(super) struct Layer {
    terrain: Arc<Terrain>,
    image: Arc<RenderImage>,
    shift: Shift,
    seconds: f32,
}

/// The ground in this frame: the one on its way out, the one that comes over it and how
/// much of it there is, and what goes behind the names.
pub(super) struct Painted {
    pub(super) before: Option<Layer>,
    pub(super) now: Option<Layer>,
    pub(super) part: f32,
    /// One for each ground, and how much of it there is.
    pub(super) clear: Vec<(Clearing, f32)>,
}

pub(super) struct Clearing {
    image: Arc<RenderImage>,
    size: (f32, f32),
}

fn picture(columns: usize, rows: usize, pixels: Vec<u8>) -> Option<Arc<RenderImage>> {
    let side = |count: usize| u32::try_from(count).ok();
    let buffer = image::RgbaImage::from_raw(side(columns)?, side(rows)?, pixels)?;
    Some(Arc::new(RenderImage::new([image::Frame::new(buffer)])))
}

impl Ground {
    /// Moves the lines on, and says whether they are to go on moving: the window is in
    /// front and macOS has not been asked for less movement.
    pub(super) fn sway(&mut self, window: &Window) -> bool {
        let moves = self.now.is_some() && !motion::still() && motion::plays_in(window);
        if !moves {
            // They stop where they are, and go on from there.
            self.last = None;
            return false;
        }
        let now = Instant::now();
        if let Some(last) = self.last.replace(now) {
            let passed = now.duration_since(last).as_secs_f32();
            self.seconds += passed.min(0.2) / motion::lasting(1000).as_secs_f32();
        }
        true
    }

    fn part(&self) -> f32 {
        if motion::still() {
            return 1.;
        }
        let comes = motion::lasting(COMES).as_secs_f32();
        let part = self.now.as_ref().map_or(1., |now| {
            (now.since.elapsed().as_secs_f32() / comes).clamp(0., 1.)
        });
        part * part * (3. - 2. * part)
    }

    /// Whether one ground is still giving way to another.
    pub(super) fn is_coming(&self) -> bool {
        self.now.is_some() && self.part() < 1.
    }

    /// The time to the next frame of the movement.
    pub(super) fn frame(&self) -> Duration {
        let points = |laid: &Laid| -> usize {
            let strips = laid.terrain.bands.iter().flat_map(|band| &band.strips);
            strips.map(|strip| strip.points.len()).sum()
        };
        if self.now.as_ref().map_or(0, points) > BUSY {
            SLOW_FRAME
        } else {
            FRAME
        }
    }

    fn lay(&mut self, mut laid: Laid) {
        let part = self.part();
        let Some(now) = self.now.take() else {
            self.now = Some(laid);
            return;
        };
        // One that has hardly come yet gives its place to the newer one. What is on the page
        // is mostly the ground before it, and that goes on fading.
        let gone = if self.before.is_some() && part < 0.6 {
            laid.since = now.since;
            Some(now)
        } else {
            self.before.replace(now)
        };
        if let Some(gone) = gone {
            self.is_done_with(gone);
        }
        self.now = Some(laid);
    }

    fn is_done_with(&mut self, laid: Laid) {
        self.done_with.push(laid.image);
        self.done_with.extend(laid.clear.map(|clear| clear.image));
    }

    /// What to paint, clear behind `names`: the left, top, right and bottom of each on a
    /// page this large.
    pub(super) fn painted(
        &mut self,
        frame: Frame,
        page: (f32, f32),
        names: Vec<[f32; 4]>,
    ) -> Painted {
        // A ground made for a nearer look does not reach the edges of the page until the map
        // has come most of the way, and is not shown before that.
        if self.before.is_some()
            && let Some(now) = &mut self.now
        {
            let shift = Shift::new(now, frame);
            let (from, to) = (shift.at((0., 0.)), shift.at(now.terrain.size()));
            if from.0 > 0. || from.1 > STRIP || to.0 < page.0 || to.1 < page.1 - FOOT {
                now.since = Instant::now();
            }
        }
        let part = self.part();
        if part >= 1.
            && let Some(before) = self.before.take()
        {
            self.is_done_with(before);
        }
        let seconds = self.seconds;
        let layer = |laid: &Laid| Layer {
            terrain: laid.terrain.clone(),
            image: laid.image.clone(),
            shift: Shift::new(laid, frame),
            seconds,
        };
        // Behind the names one ground gives way to the other as it does round them.
        let mut clear = Vec::new();
        for (laid, opacity) in [(&mut self.before, 1.), (&mut self.now, part)] {
            let Some(laid) = laid else { continue };
            let shift = Shift::new(laid, frame);
            let same = laid
                .clear
                .as_ref()
                .is_some_and(|clear| clear.names == names && clear.shift == shift);
            if !same {
                let new = clear_behind(&laid.terrain, shift, page, names.clone());
                let old = std::mem::replace(&mut laid.clear, new);
                self.done_with.extend(old.map(|clear| clear.image));
            }
            clear.extend(laid.clear.as_ref().map(|clear| {
                let (image, size) = (clear.image.clone(), clear.size);
                (Clearing { image, size }, opacity)
            }));
        }
        Painted {
            before: self.before.as_ref().map(layer),
            now: self.now.as_ref().map(layer),
            part,
            clear,
        }
    }
}

/// The ground without its lines, for behind the names.
fn clear_behind(
    terrain: &Terrain,
    shift: Shift,
    page: (f32, f32),
    names: Vec<[f32; 4]>,
) -> Option<Clear> {
    let on_ground = |[left, top, right, bottom]: [f32; 4]| {
        let (left, top) = shift.back((left, top));
        let (right, bottom) = shift.back((right, bottom));
        [left, top, right, bottom]
    };
    let step = 2. / shift.by.0.max(0.01);
    let places: Vec<[f32; 4]> = names.iter().copied().map(on_ground).collect();
    let view = on_ground([0., STRIP, page.0, page.1 - FOOT]);
    let (columns, rows, pixels) = terrain.clearing(&places, view, step);
    Some(Clear {
        names,
        shift,
        image: picture(columns, rows, pixels)?,
        size: (
            columns as f32 * step * shift.by.0,
            rows as f32 * step * shift.by.1,
        ),
    })
}

impl Layer {
    /// The wash and the lines.
    pub(super) fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window) {
        let (from, to) = (self.shift.at((0., 0.)), self.shift.at(self.terrain.size()));
        let place = |(x, y): (f32, f32)| bounds.origin + point(px(x), px(y));
        let whole = Bounds::from_corners(place(from), place(to));
        let mask = window.content_mask().bounds;
        window
            .paint_image(
                mask,
                whole,
                Corners::default(),
                self.image.clone(),
                0,
                false,
            )
            .ok();
        // In a layer of their own the lines are drawn together.
        window.paint_layer(|window| {
            for band in &self.terrain.bands {
                let mut path = PathBuilder::fill();
                for strip in &band.strips {
                    let points: Vec<(f32, f32)> = strip
                        .points
                        .iter()
                        .map(|at| {
                            let (x, y) = self.shift.at(*at);
                            let (across, down) = drift((x, y), band.height, self.seconds);
                            (x + across, y + down)
                        })
                        .collect();
                    outline(&mut path, strip, &points, bounds.origin);
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, shade(band.colour, band.opacity));
                }
            }
        });
    }
}

impl Clearing {
    /// The ground again behind the names, over the lines that go under them.
    pub(super) fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window) {
        let whole = Bounds::new(
            bounds.origin + point(px(0.), px(STRIP)),
            size(px(self.size.0), px(self.size.1)),
        );
        window
            .paint_image(
                whole,
                whole,
                Corners::default(),
                self.image.clone(),
                0,
                false,
            )
            .ok();
    }
}

/// The two sides of a line, as one shape to fill. A line is only a point across, and
/// filling the shape is far less work for each frame than having a stroke worked out.
fn outline(path: &mut PathBuilder, strip: &Strip, points: &[(f32, f32)], origin: Point<Pixels>) {
    let count = points.len();
    if count < 3 {
        return;
    }
    let side = |out: f32| -> Vec<(f32, f32)> {
        (0..count)
            .map(|at| {
                let (before, after) = if strip.closed {
                    (points[(at + count - 1) % count], points[(at + 1) % count])
                } else {
                    (
                        points[at.saturating_sub(1)],
                        points[(at + 1).min(count - 1)],
                    )
                };
                let (dx, dy) = (after.0 - before.0, after.1 - before.1);
                let long = dx.hypot(dy).max(0.001);
                let (x, y) = points[at];
                (x - dy / long * out, y + dx / long * out)
            })
            .collect()
    };
    let place = |(x, y): (f32, f32)| origin + point(px(x), px(y));
    let middle = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) / 2., (a.1 + b.1) / 2.);
    let (left, mut right) = (side(LINE / 2.), side(-LINE / 2.));
    right.reverse();
    if strip.closed {
        for side in [left, right] {
            path.move_to(place(middle(side[count - 1], side[0])));
            for at in 0..count {
                let next = middle(side[at], side[(at + 1) % count]);
                path.curve_to(place(next), place(side[at]));
            }
            path.close();
        }
    } else {
        for (nth, side) in [left, right].into_iter().enumerate() {
            let start = place(middle(side[0], side[1]));
            if nth == 0 {
                path.move_to(start);
            } else {
                path.line_to(start);
            }
            for at in 1..count - 1 {
                path.curve_to(place(middle(side[at], side[at + 1])), place(side[at]));
            }
        }
        path.close();
    }
}

impl Explorer {
    /// Where the map is for this way of looking at it.
    pub(super) fn frame(&self, view: View) -> Frame {
        let (cx, cy) = self.centre();
        // A few notes stay near one another in the middle.
        let span = (self.worth as f32).sqrt();
        let reach = |half: f32, most: f32, pad: f32| (half.min(most * span) - pad).max(0.);
        Frame {
            middle: (cx + view.x, cy + view.y),
            reach: (
                reach(cx, 165., 82.) * view.zoom,
                reach(cy - STRIP, 125., 62.) * view.zoom,
            ),
        }
    }

    /// How far a note is from the next, about, with the whole map on the page.
    pub(super) fn apart(&self) -> f32 {
        let (x, y) = self.frame(View::WHOLE).reach;
        (4. * x * y / self.worth.max(1) as f32).sqrt()
    }
}

impl Workspace {
    /// Has the ground made for the way the map is looked at, or is about to be, if the one
    /// there is does not do.
    pub(super) fn lay_ground(
        &mut self,
        palette: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let explorer = &mut self.explorer;
        for image in explorer.ground.done_with.drain(..) {
            cx.drop_image(image, Some(window));
        }
        if explorer.ground.making.is_some() {
            // It says when it is done, and this is asked again then.
            return;
        }
        if explorer.worth == 0 {
            explorer.ground.lay_nothing();
            return;
        }
        let view = explorer.wanted;
        let frame = explorer.frame(view);
        let page = explorer.page;
        let asked = Asked {
            made: explorer.made,
            page,
            zoom: view.zoom,
            only: explorer.only.clone(),
            circle: explorer.middle.clone().filter(|_| explorer.focused),
            inks: palette.map_inks,
        };
        let height = (page.1 - STRIP - FOOT).max(1.);
        let beyond = if view.is_whole() {
            (SWAY, SWAY)
        } else {
            (page.0 * BEYOND, height * BEYOND)
        };
        if let Some(now) = &explorer.ground.now
            && now.asked == asked
        {
            let room = |now: f32, was: f32, beyond: f32| (now - was).abs() <= beyond - SWAY;
            if room(frame.middle.0, now.frame.middle.0, beyond.0)
                && room(frame.middle.1, now.frame.middle.1, beyond.1)
            {
                return;
            }
        }
        let corner = (-beyond.0, STRIP - beyond.1);
        let whole = (page.0 + 2. * beyond.0, height + 2. * beyond.1);
        let width = (explorer.apart() * HILL).min(WIDEST) * view.zoom;
        let width = width.max(NARROWEST);
        let map = &explorer.map;
        let hills: Vec<Hill> = explorer.most[..explorer.worth]
            .iter()
            .map(|&note| {
                let star = &map.stars[note];
                let (x, y) = frame.at(star.place);
                Hill {
                    at: (x - corner.0, y - corner.1),
                    links: super::degree(star),
                    colour: map.colour_of(&star.group),
                    strength: explorer.strength(note, super::BACK_GROUND),
                }
            })
            .collect();
        let inks = asked.inks;
        let work = cx.background_spawn(async move {
            let mut terrain = Terrain::new(&hills, whole, width, &inks);
            let pixels = std::mem::take(&mut terrain.pixels);
            // The picture has its own copy: the ground behind the names is taken from this.
            let image = picture(terrain.columns, terrain.rows, pixels.clone());
            terrain.pixels = pixels;
            image.map(|image| (Arc::new(terrain), image))
        });
        explorer.ground.making = Some(cx.spawn(async move |this, cx| {
            let made = work.await;
            this.update(cx, |this, cx| {
                let ground = &mut this.explorer.ground;
                ground.making = None;
                if let Some((terrain, image)) = made {
                    ground.lay(Laid {
                        asked,
                        terrain,
                        image,
                        frame,
                        corner,
                        since: Instant::now(),
                        clear: None,
                    });
                }
                if this.exploring() {
                    cx.notify();
                }
            })
            .ok();
        }));
    }
}

impl Ground {
    fn lay_nothing(&mut self) {
        for laid in [self.now.take(), self.before.take()].into_iter().flatten() {
            self.is_done_with(laid);
        }
    }
}

//! The lines behind the sheet when there is nothing on it (the plan, section 3.1; the
//! design document, sections 7.4.1 and 9): those along the top of russ.md, faint, and
//! moving a little while the window is in front.
//!
//! Where they go is `core`'s work ([`russmd_core::contours`]). A place in the sidebar always
//! has the same one of the website's three sets of colours.

use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::{
    Bounds, Context, IntoElement, ParentElement, PathBuilder, Pixels, Styled, Task, Window, canvas,
    div, linear_color_stop, linear_gradient, point, px,
};
use russmd_core::contours::{Contours, Variant};

use super::{Selection, SheetState, Workspace};
use crate::motion;
use crate::theme::{Backdrop as Inks, Palette};

/// How many lines there are, and how wide each is. The website has twice as many, on a page
/// twice as wide.
const LINES: usize = 40;
const LINE: f32 = 1.;
/// They are painted this many at a time, from the faintest to the strongest.
const BANDS: usize = 4;
/// How far across the page the colours change, and how much of a line there is at each.
/// There is least in the middle, where the words are.
const STOPS: [(f32, f32); 5] = [(0., 1.), (0.25, 0.7), (0.5, 0.42), (0.75, 0.7), (1., 1.)];
/// How many places a line is worked out at between two of those.
const PLACES: usize = 10;
/// How long they take to come, in milliseconds.
const COMES: f32 = 600.;
/// The time between two frames. A line goes about ten points in a second, so that this is
/// half a point at a time.
const FRAME: Duration = Duration::from_millis(50);

#[derive(Default)]
pub(super) struct Backdrop {
    /// How long the lines have been moving, in seconds, and when that was last added to.
    seconds: f32,
    last: Option<Instant>,
    since: Option<Instant>,
    made: Option<Rc<Contours>>,
    pulse: Option<Task<()>>,
}

impl Workspace {
    /// What the sheet has behind it, if there is nothing on it.
    fn has_backdrop(&self) -> bool {
        matches!(
            self.sheet,
            SheetState::Empty(_) | SheetState::EmptyDay(_) | SheetState::Several
        )
    }

    fn backdrop_variant(&self) -> Variant {
        match &self.selection {
            Selection::Folder(folder) => Variant::of(&folder.to_string_lossy()),
            Selection::Tag(name) | Selection::Search(name) => Variant::of(name),
            Selection::Inbox => Variant::Tide,
            Selection::Trash => Variant::Prism,
            _ => Variant::Current,
        }
    }

    /// Moves the lines on, and has the next frame drawn when it is time for it. They stay
    /// where they are while another window is in front, and with Reduce Motion on.
    pub(super) fn advance_backdrop(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.has_backdrop() {
            self.backdrop = Backdrop::default();
            return;
        }
        let variant = self.backdrop_variant();
        let backdrop = &mut self.backdrop;
        backdrop.since.get_or_insert_with(Instant::now);
        if backdrop
            .made
            .as_ref()
            .is_none_or(|made| made.variant() != variant)
        {
            let places = (STOPS.len() - 1) * PLACES + 1;
            backdrop.made = Some(Rc::new(Contours::new(variant, places)));
        }
        if motion::still() || !motion::plays_in(window) {
            backdrop.last = None;
            return;
        }
        let now = Instant::now();
        if let Some(last) = backdrop.last.replace(now) {
            let passed = now.duration_since(last).as_secs_f32();
            backdrop.seconds += passed.min(0.2) / motion::lasting(1000).as_secs_f32();
        }
        if backdrop.part() < 1. {
            window.request_animation_frame();
        } else if backdrop.pulse.is_none() {
            backdrop.pulse = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(FRAME).await;
                let _ = this.update(cx, |this, cx| {
                    this.backdrop.pulse = None;
                    if this.has_backdrop() {
                        cx.notify();
                    }
                });
            }));
        }
    }

    pub(super) fn render_backdrop(&self, palette: &Palette) -> Option<impl IntoElement + use<>> {
        // Only words are on the sheet with Increase Contrast on.
        if !self.has_backdrop() || palette.increase_contrast {
            return None;
        }
        let contours = self.backdrop.made.clone()?;
        let inks = palette.backdrop(contours.variant());
        let seconds = self.backdrop.seconds;
        Some(
            div()
                .absolute()
                .inset_0()
                .opacity(self.backdrop.part())
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            paint(&contours, &inks, seconds, bounds, window);
                        },
                    )
                    .size_full(),
                ),
        )
    }
}

impl Backdrop {
    /// How much of the lines there is while they come.
    fn part(&self) -> f32 {
        if motion::still() {
            return 1.;
        }
        let comes = COMES * motion::lasting(1).as_secs_f32();
        let part = self
            .since
            .map_or(1., |since| since.elapsed().as_secs_f32() / comes)
            .clamp(0., 1.);
        part * part * (3. - 2. * part)
    }
}

fn paint(
    contours: &Contours,
    inks: &Inks,
    seconds: f32,
    bounds: Bounds<Pixels>,
    window: &mut Window,
) {
    let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let place = |x: f32, y: f32| bounds.origin + point(px(x * width), px(y));
    let run = width / (contours.places() - 1) as f32;
    // In a layer of their own the lines are drawn together.
    window.paint_layer(|window| {
        for (glow, angle) in inks.glows.into_iter().zip([115., 245.]) {
            let mut page = PathBuilder::fill();
            page.move_to(place(0., 0.));
            page.line_to(place(1., 0.));
            page.line_to(place(1., height));
            page.line_to(place(0., height));
            page.close();
            if let Ok(page) = page.build() {
                window.paint_path(
                    page,
                    linear_gradient(
                        angle,
                        linear_color_stop(glow, 0.),
                        linear_color_stop(glow.opacity(0.), 0.55),
                    ),
                );
            }
        }
        for band in 0..BANDS {
            let strength = 0.45 + 0.55 * band as f32 / (BANDS - 1) as f32;
            let lines: Vec<Vec<f32>> = (LINES * band / BANDS..LINES * (band + 1) / BANDS)
                .map(|line| {
                    let line = line as f32 / (LINES - 1) as f32;
                    (0..contours.places())
                        .map(|at| contours.down(line, at, seconds) * height)
                        .collect()
                })
                .collect();
            // Two colours are all that a path can go between, so that each part of the page
            // has its own.
            for part in 0..STOPS.len() - 1 {
                let (from, to) = (part * PLACES, (part + 1) * PLACES);
                let mut path = PathBuilder::fill();
                for down in &lines {
                    // A line is only a point across, and filling its outline is far less
                    // work for each frame than having a stroke worked out.
                    let slope = |at: usize| {
                        let (before, after) = (at.saturating_sub(1), (at + 1).min(down.len() - 1));
                        (down[after] - down[before]) / (after - before) as f32
                    };
                    let side = |at: usize, side: f32| {
                        down[at] + side * LINE / 2. * (1. + (slope(at) / run).powi(2)).sqrt()
                    };
                    let on = |at: usize, way: f32| place(contours.across(at), side(at, way));
                    // What bends the line from one place to the next, as both slope there.
                    let bend = |at: usize, way: f32| {
                        let ends = side(at, way) + side(at + 1, way);
                        let across = (contours.across(at) + contours.across(at + 1)) / 2.;
                        place(across, (ends + (slope(at) - slope(at + 1)) / 2.) / 2.)
                    };
                    path.move_to(on(from, -1.));
                    for next in from..to {
                        path.curve_to(on(next + 1, -1.), bend(next, -1.));
                    }
                    path.line_to(on(to, 1.));
                    for next in (from..to).rev() {
                        path.curve_to(on(next, 1.), bend(next, 1.));
                    }
                    path.close();
                }
                let ((x, much), (next_x, next_much)) = (STOPS[part], STOPS[part + 1]);
                if let Ok(path) = path.build() {
                    window.paint_path(
                        path,
                        linear_gradient(
                            90.,
                            linear_color_stop(inks.line(x).opacity(much * strength), 0.),
                            linear_color_stop(inks.line(next_x).opacity(next_much * strength), 1.),
                        ),
                    );
                }
            }
        }
    });
}

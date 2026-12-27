//! The lines behind the sheet when there is nothing on it (the plan, section 3.1): those
//! along the top of russ.md, drawn from the same two curves.
//!
//! Each line is a mix of two curves, so that together they fold like a ribbon. Everything
//! here is in parts of the page, from 0 to 1 each way, and is only arithmetic: nothing
//! reads a clock or knows what the lines are painted with. `site/src/Contours.astro` has
//! the curves for the website.

use std::f32::consts::TAU;

use crate::colour::Rgb;
use crate::theme::Appearance;

/// A curve's height at its start, at the two points that bend it to the middle, at the
/// middle, at the second point after that and at its end. The website's are on a page 1440
/// across and 800 down.
type Heights = [f32; 6];
/// Where those are across the page.
const ACROSS: [f32; 6] = [-80., 250., 175., 624., 1120., 1510.];
const FIRST: Heights = [40., 110., 840., 608., 70., 330.];
const LAST: Heights = [460., 200., 610., 536., 595., 70.];
const PAGE: (f32, f32) = (1440., 800.);

/// The three sets of colours the website has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    Current,
    Tide,
    Prism,
}

impl Variant {
    pub const ALL: [Variant; 3] = [Variant::Current, Variant::Tide, Variant::Prism];

    /// One for a place in the sidebar: always the same for the same name.
    pub fn of(name: &str) -> Variant {
        let sum: usize = name.bytes().map(usize::from).sum();
        Variant::ALL[sum % Variant::ALL.len()]
    }

    /// The colours of a line at its left, its middle and its right.
    pub fn inks(self) -> [Rgb; 3] {
        match self {
            Variant::Current => [0x0079e7, 0x36c5d4, 0x5462f3],
            Variant::Tide => [0x009581, 0x338eff, 0x0079bb],
            Variant::Prism => [0x7834ea, 0x2678f2, 0xee526f],
        }
        .map(Rgb::hex)
    }

    /// The glow at the left edge of the page and at its right.
    pub fn glows(self, appearance: Appearance) -> [Rgb; 2] {
        let (light, dark) = match self {
            Variant::Current => ([0x9ce0ff, 0xb9bdff], [0x0d4773, 0x283782]),
            Variant::Tide => ([0x86ecd6, 0x8cd4ff], [0x006558, 0x114d8d]),
            Variant::Prism => ([0xd5b9ff, 0xffd4cc], [0x4c318f, 0x763553]),
        };
        match appearance {
            Appearance::Light => light,
            Appearance::Dark => dark,
        }
        .map(Rgb::hex)
    }

    /// The colour of a line this far across the page.
    pub fn ink(self, across: f32) -> Rgb {
        let [left, middle, right] = self.inks();
        let across = across.clamp(0., 1.) * 2.;
        if across < 1. {
            middle.mix(left, across)
        } else {
            right.mix(middle, across - 1.)
        }
    }

    /// The page turned over, as the website has it, so that the three are not one shape.
    fn turned(self, (x, y): (f32, f32)) -> (f32, f32) {
        match self {
            Variant::Current => (x, y),
            Variant::Tide => (1. - x, y),
            Variant::Prism => (x, 1. - y),
        }
    }
}

/// The heights of the two curves at places evenly across the page, from edge to edge.
#[derive(Clone, Debug, PartialEq)]
pub struct Contours {
    variant: Variant,
    first: Vec<f32>,
    last: Vec<f32>,
}

impl Contours {
    /// The curves at `places` places, at least two.
    pub fn new(variant: Variant, places: usize) -> Contours {
        let places = places.max(2);
        let at = |heights: &Heights| {
            (0..places)
                .map(|place| {
                    let x = place as f32 / (places - 1) as f32;
                    let (x, _) = variant.turned((x, 0.));
                    let (_, y) = variant.turned((0., height(heights, x * PAGE.0) / PAGE.1));
                    y
                })
                .collect()
        };
        Contours {
            variant,
            first: at(&FIRST),
            last: at(&LAST),
        }
    }

    pub fn variant(&self) -> Variant {
        self.variant
    }

    pub fn places(&self) -> usize {
        self.first.len()
    }

    /// How far across the page a place is.
    pub fn across(&self, place: usize) -> f32 {
        place as f32 / (self.places() - 1) as f32
    }

    /// How far down the page a line is at a place, `seconds` into the movement. `line` is
    /// from 0 for the first to 1 for the last.
    pub fn down(&self, line: f32, place: usize, seconds: f32) -> f32 {
        let place = place.min(self.places() - 1);
        let (first, last) = (self.first[place], self.last[place]);
        first + (last - first) * line + sway(self.across(place), line, seconds)
    }
}

/// How far a line is from its place, in parts of the page. The page tilts one way and the
/// other in sixteen seconds, as the website's does, and a slower wave runs through it, a
/// little behind from one line to the next. It starts from rest.
fn sway(across: f32, line: f32, seconds: f32) -> f32 {
    let start = (seconds / 3.).clamp(0., 1.);
    let much = start * start * (3. - 2. * start);
    let wave = |turn: f32| (turn * TAU).sin();
    let tilt = 0.022 * (across - 0.5) * 2. * wave(seconds / 16.);
    let lift = 0.014 * wave(seconds / 16. + 0.25);
    let swell = 0.018 * wave(across * 1.1 - seconds / 13. + line * 0.35);
    much * (tilt + lift + swell - 0.014)
}

/// How far down a curve is at `x`, on the website's page. The curve is two cubic ones that
/// meet in the middle, and goes only to the right, so there is one answer.
fn height(heights: &Heights, x: f32) -> f32 {
    let [from, a, b, middle, c, to] = [0, 1, 2, 3, 4, 5].map(|at| (ACROSS[at], heights[at]));
    // The second begins as the first ended, as `S` in a path says.
    let on = (2. * middle.0 - b.0, 2. * middle.1 - b.1);
    let curve = if x < middle.0 {
        [from, a, b, middle]
    } else {
        [middle, on, c, to]
    };
    let at = |part: f32, side: fn((f32, f32)) -> f32| {
        let rest = 1. - part;
        let [p, q, r, s] = curve.map(side);
        rest * rest * rest * p
            + 3. * rest * rest * part * q
            + 3. * rest * part * part * r
            + part * part * part * s
    };
    let (mut low, mut high) = (0., 1.);
    for _ in 0..18 {
        let part = (low + high) / 2.;
        if at(part, |point| point.0) < x {
            low = part;
        } else {
            high = part;
        }
    }
    at((low + high) / 2., |point| point.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_goes_where_the_website_s_does() {
        let near = |one: f32, other: f32| (one - other).abs() < 0.5;
        // The middle and the ends of the path in `Contours.astro`, for its first line and its
        // last.
        assert!(near(height(&FIRST, 624.), 608.));
        assert!(near(height(&LAST, 624.), 536.));
        assert!(near(height(&FIRST, -80.), 40.));
        assert!(near(height(&LAST, 1510.), 70.));
        // It is smooth where the two halves meet.
        let (before, after) = (height(&FIRST, 614.), height(&FIRST, 634.));
        assert!((before + after - 2. * 608.).abs() < 4., "{before} {after}");
    }

    #[test]
    fn the_lines_are_between_the_two_curves_and_start_from_rest() {
        let contours = Contours::new(Variant::Current, 33);
        assert_eq!((contours.across(0), contours.across(32)), (0., 1.));
        for place in 0..33 {
            let (first, last) = (contours.down(0., place, 0.), contours.down(1., place, 0.));
            let middle = contours.down(0.5, place, 0.);
            assert!((middle - (first + last) / 2.).abs() < 0.0001);
        }
    }

    #[test]
    fn they_never_go_far_or_fast() {
        let contours = Contours::new(Variant::Prism, 9);
        let mut furthest: f32 = 0.;
        for frame in 0..4000 {
            let now = frame as f32 * 0.05;
            for place in 0..9 {
                let at = |seconds| contours.down(0.7, place, seconds);
                furthest = furthest.max((at(now) - at(0.)).abs());
                // On a page 800 points high, under half a point from one frame to the next.
                assert!((at(now + 0.05) - at(now)).abs() * 800. < 1.5);
            }
        }
        assert!((0.02..0.08).contains(&furthest), "{furthest}");
    }

    #[test]
    fn a_place_keeps_its_colours() {
        assert_eq!(Variant::of("Projects"), Variant::of("Projects"));
        let [left, middle, right] = Variant::Tide.inks();
        assert_eq!(Variant::Tide.ink(0.), left);
        assert_eq!(Variant::Tide.ink(0.5), middle);
        assert_eq!(Variant::Tide.ink(1.), right);
    }
}

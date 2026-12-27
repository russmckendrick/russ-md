//! The lines where a note would be while none is chosen (the plan, section 3.1): those along
//! the top of russ.md, as the app has them behind an empty sheet, drawn here in the dots of
//! braille. Where they go is `core`'s work ([`russmd_core::contours`]).
//!
//! They move only while somebody is likely to be looking: the terminal is in front, as far
//! as it says, and a key was pressed not long ago. Every frame is sent to the terminal, and
//! that may be at the other end of a network.

use std::path::Path;
use std::time::{Duration, Instant};

use ratatui::Frame;
use ratatui::layout::Rect;
use russmd_core::contours::{Contours, Variant};
use russmd_core::library::INBOX_FOLDER;
use russmd_core::theme::Appearance;

use super::app::Place;
use crate::look::Look;

/// How many lines there are.
const LINES: usize = 9;
/// How much of its colour a line has, at the edges of the page and in the middle.
const LIGHT: (f32, f32) = (0.42, 0.2);
const DARK: (f32, f32) = (0.52, 0.3);
/// The time between two frames, and how long after the last key they go on moving.
const FRAME: Duration = Duration::from_millis(160);
/// The same for the lines of the Explore page, which are far more: in this time one goes a dot
/// or so, and what is sent to the terminal is a third as much.
const MAP_FRAME: Duration = Duration::from_millis(400);
const AWAKE: Duration = Duration::from_secs(120);
/// The most that one frame moves them on, after a rest.
const STEP: f32 = 0.4;

/// The dots of a cell, by row and then column, as braille numbers them.
pub const DOTS: [[u8; 2]; 4] = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];

pub struct Backdrop {
    made: Option<Contours>,
    /// How long they have been moving, in seconds.
    seconds: f32,
    last: Option<Instant>,
    frame: Duration,
    /// Whether they were drawn in the last frame, and are to be moved.
    drawn: bool,
    /// The last key, and whether the terminal has said that another window is in front.
    pub touched: Instant,
    pub away: bool,
    /// Reduce Motion is on.
    pub still: bool,
}

impl Backdrop {
    pub fn new() -> Backdrop {
        Backdrop {
            made: None,
            seconds: 0.,
            last: None,
            frame: FRAME,
            drawn: false,
            touched: Instant::now(),
            away: false,
            still: false,
        }
    }

    /// Nothing of them is on the page until they are drawn again.
    pub fn begin(&mut self) {
        self.drawn = false;
    }

    /// Whether it is time to draw them again, which moves them on.
    pub fn moves(&mut self, now: Instant) -> bool {
        let awake = now.saturating_duration_since(self.touched) < AWAKE;
        if !self.drawn || self.away || self.still || !awake {
            self.last = None;
            return false;
        }
        let last = *self.last.get_or_insert(now);
        let passed = now.saturating_duration_since(last);
        if passed < self.frame {
            return false;
        }
        self.last = Some(now);
        self.seconds += passed.as_secs_f32().min(STEP);
        true
    }

    /// How long the lines of the Explore page have been moving, in seconds. They are drawn
    /// there in this frame, and move as these do.
    pub fn sway(&mut self) -> f32 {
        (self.drawn, self.frame) = (true, MAP_FRAME);
        self.seconds
    }

    /// Draws them in `area`, in the colours that `place` has in the app. Without colours of
    /// our own they would be as strong as the text, and are left out.
    pub fn draw(&mut self, frame: &mut Frame<'_>, area: Rect, place: &Place, look: &Look) {
        let (wide, tall) = (usize::from(area.width), usize::from(area.height));
        let Some(tokens) = look.tokens.as_ref().filter(|_| wide >= 8 && tall >= 4) else {
            return;
        };
        let (at_edge, at_middle) = match tokens.appearance {
            Appearance::Light => LIGHT,
            Appearance::Dark => DARK,
        };
        let variant = variant(place);
        let dots = wide * 2;
        let fits = |made: &&Contours| made.variant() == variant && made.places() == dots;
        let contours = match self.made.take().filter(|made| fits(&made)) {
            Some(made) => made,
            None => Contours::new(variant, dots),
        };
        let mut cells = vec![0u8; wide * tall];
        for line in 0..LINES {
            let line = line as f32 / (LINES - 1) as f32;
            let down = |place| contours.down(line, place, self.seconds) * (tall * 4) as f32;
            let mut before = down(0);
            for place in 0..dots {
                let now = down(place);
                // As far as the one beside it, so that a steep line has no gaps.
                let (from, to) = (before.min(now), before.max(now));
                before = now;
                let mut at = from.round();
                loop {
                    if at >= 0. && (at as usize) < tall * 4 {
                        let row = at as usize;
                        cells[row / 4 * wide + place / 2] |= DOTS[row % 4][place % 2];
                    }
                    at += 1.;
                    if at >= to.round() {
                        break;
                    }
                }
            }
        }
        let buffer = frame.buffer_mut();
        for (nth, dots) in cells.into_iter().enumerate().filter(|(_, dots)| *dots > 0) {
            let (row, column) = (nth / wide, nth % wide);
            let across = column as f32 / (wide - 1) as f32;
            let edge = (across * 2. - 1.).abs();
            let ink = variant
                .ink(across)
                .alpha(at_middle + (at_edge - at_middle) * edge);
            let at = (
                area.x + u16::try_from(column).unwrap_or(0),
                area.y + u16::try_from(row).unwrap_or(0),
            );
            if let Some(cell) = buffer.cell_mut(at) {
                let symbol = char::from_u32(0x2800 + u32::from(dots)).unwrap_or(' ');
                cell.set_char(symbol).set_style(look.faint(ink));
            }
        }
        self.made = Some(contours);
        (self.drawn, self.frame) = (true, FRAME);
    }
}

/// The set of colours a place has, which is the one it has in the app.
fn variant(place: &Place) -> Variant {
    match place {
        Place::Folder(folder) if folder == Path::new(INBOX_FOLDER) => Variant::Tide,
        Place::Folder(folder) => Variant::of(&folder.to_string_lossy()),
        Place::Tag(name) | Place::Search(name) => Variant::of(name),
        _ => Variant::Current,
    }
}

/// Whether the user has asked macOS for less movement.
pub fn reduce_motion() -> bool {
    std::process::Command::new("/usr/bin/defaults")
        .args(["read", "com.apple.universalaccess", "reduceMotion"])
        .output()
        .is_ok_and(|said| said.stdout.starts_with(b"1"))
}

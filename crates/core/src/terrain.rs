//! The ground the Explore page's map is drawn on (the plan, section 3.24).
//!
//! Every note on the map is a hill, higher the more it is linked to. [`Terrain`] is the
//! soft wash of colour over the hills, a mix at each place of the colours of the folders
//! that are near it, and the contour lines round them in the same mix. [`drift`] is how
//! the lines move while the map is looked at.
//!
//! Making one takes some milliseconds and more for a large map, so it is done off the main
//! thread. Moving the lines is only arithmetic on their points and is done for each frame.

use std::collections::BTreeMap;
use std::f32::consts::TAU;

use crate::colour::Rgb;

/// The colours a map can have: six for folders, and the last for notes that are not in a
/// folder with a colour.
pub const COLOURS: usize = 7;
/// The one for notes in no folder, the Inbox and the like.
pub const PLAIN: usize = COLOURS - 1;

/// How hills that touch become one. At 1 the slopes between two would add up to a hill
/// with no note on it; the higher this is, the nearer the ground is to the higher slope.
const MEET: f32 = 2.4;
/// How far out a hill is worked out, in its widths.
const FAR: f32 = 3.3;
/// The heights of the contour lines: the lowest, how much higher each next one is, and how
/// many.
const LOWEST: f32 = 0.26;
const RISE: f32 = 1.27;
const LINES: usize = 11;
/// The height of a note with this many links and no neighbour, which is about the highest
/// the lines show. A crowd that comes to more is brought down to it.
const HIGHEST: f32 = 4.4;
/// How far apart the points of a line are, at most and at least. A small ring has them
/// nearer one another.
const PACE: f32 = 13.;
const SHORT: f32 = 3.5;
/// A ring no further than this from its middle is left out: it is hidden by the dot of its
/// note, or nearly.
const TIGHT: f32 = 13.;
/// A hollow no further across than this, in widths of a hill, has no lines round it. They
/// would look like a hill with no note on it.
const HOLLOW: f32 = 1.5;
/// How soft the edge of the clear ground behind a name is.
const SOFT: f32 = 7.;

/// One note on the map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hill {
    /// From the top left corner of the ground.
    pub at: (f32, f32),
    /// How many links it has.
    pub links: usize,
    /// Which of the [`COLOURS`] its folder has.
    pub colour: usize,
    /// How much of its colour and lines there is: 1, or less for one that is faded so that
    /// others stand out.
    pub strength: f32,
}

/// The colours the ground is drawn in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inks {
    /// What is under everything: the page.
    pub page: Rgb,
    pub wash: [Rgb; COLOURS],
    pub line: [Rgb; COLOURS],
    /// How much of the wash and of the lines there is over the page, from 0 to 1.
    pub wash_strength: f32,
    pub line_strength: f32,
}

/// Contour lines of one height and colour.
#[derive(Clone, Debug, PartialEq)]
pub struct Band {
    pub colour: Rgb,
    pub opacity: f32,
    /// From 0 for the lowest line to 1 for the highest.
    pub height: f32,
    pub strips: Vec<Strip>,
}

/// Part of a contour line, as the points that a smooth curve is drawn between. The curve
/// goes through the middle of each two and bends towards the points. One that is not closed
/// starts halfway between the first two points and ends halfway between the last two, so
/// that a line which changes colour goes on where the part before it stopped.
#[derive(Clone, Debug, PartialEq)]
pub struct Strip {
    pub points: Vec<(f32, f32)>,
    pub closed: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Terrain {
    /// The wash over the page: so many squares each way, each `step` points across.
    pub columns: usize,
    pub rows: usize,
    pub step: f32,
    /// Four bytes for each square: blue, green, red and an opacity that is always whole.
    pub pixels: Vec<u8>,
    pub bands: Vec<Band>,
}

impl Terrain {
    /// The ground for `hills` over a place this size, each hill `width` across from its top
    /// to where it is steepest.
    pub fn new(hills: &[Hill], size: (f32, f32), width: f32, inks: &Inks) -> Terrain {
        let width = width.max(4.);
        let step = (width / 9.).clamp(2.2, 7.);
        let columns = (size.0 / step).ceil().max(2.) as usize;
        let rows = (size.1 / step).ceil().max(2.) as usize;
        let ground = Ground::of(hills, columns, rows, step, width);
        let mut pixels = Vec::with_capacity(columns * rows * 4);
        for square in 0..columns * rows {
            let height = ground.height[square];
            let part =
                inks.wash_strength * (1. - (-0.62 * height.powf(1.3)).exp()) * ground.shown(square);
            let wash = ground.mix(square, &inks.wash);
            let page = parts(inks.page);
            let over = |n: usize| (page[n] + (wash[n] - page[n]) * part).round() as u8;
            pixels.extend_from_slice(&[over(2), over(1), over(0), 255]);
        }
        let bands = ground.bands(inks);
        Terrain {
            columns,
            rows,
            step,
            pixels,
            bands,
        }
    }

    pub fn size(&self) -> (f32, f32) {
        (
            self.columns as f32 * self.step,
            self.rows as f32 * self.step,
        )
    }

    /// The ground again without its lines, to go over them behind each of `names`, with
    /// soft edges. The names are left, top, right and bottom from the corner of the ground,
    /// and so is `view`, the part that is wanted, in squares `step` points across. The
    /// bytes are as in [`Terrain::pixels`], with an opacity.
    pub fn clearing(
        &self,
        names: &[[f32; 4]],
        view: [f32; 4],
        step: f32,
    ) -> (usize, usize, Vec<u8>) {
        let columns = ((view[2] - view[0]) / step).ceil().max(1.) as usize;
        let rows = ((view[3] - view[1]) / step).ceil().max(1.) as usize;
        let mut pixels = vec![0; columns * rows * 4];
        if self.pixels.is_empty() {
            return (columns, rows, pixels);
        }
        for name in names {
            let out = SOFT + 2. * step;
            let first =
                |edge: f32, from: f32| ((edge - out - from) / step).floor().max(0.) as usize;
            let last = |edge: f32, from: f32, most: usize| {
                (((edge + out - from) / step).ceil().max(0.) as usize).min(most)
            };
            for row in first(name[1], view[1])..last(name[3], view[1], rows) {
                let y = view[1] + (row as f32 + 0.5) * step;
                for column in first(name[0], view[0])..last(name[2], view[0], columns) {
                    let x = view[0] + (column as f32 + 0.5) * step;
                    let out = (name[0] - x).max(x - name[2]).max(0.);
                    let over = (name[1] - y).max(y - name[3]).max(0.);
                    let near = (1. - out.hypot(over) / SOFT).clamp(0., 1.);
                    let part = (near * near * (3. - 2. * near) * 0.88 * 255.) as u8;
                    let at = (row * columns + column) * 4;
                    // The squares just past the edge have the colour and none of it shows:
                    // a square with no colour next to one that has would darken it.
                    pixels[at..at + 3].copy_from_slice(&self.at(x, y));
                    pixels[at + 3] = pixels[at + 3].max(part);
                }
            }
        }
        (columns, rows, pixels)
    }

    /// The colour of the ground at a place, in the order of the bytes.
    fn at(&self, x: f32, y: f32) -> [u8; 3] {
        let along = |place: f32, count: usize| {
            let place = (place / self.step - 0.5).clamp(0., count as f32 - 1.);
            let first = (place as usize).min(count.saturating_sub(2));
            (first, place - first as f32)
        };
        let ((column, across), (row, down)) = (along(x, self.columns), along(y, self.rows));
        let value = |column: usize, row: usize, n: usize| {
            f32::from(self.pixels[(row * self.columns + column) * 4 + n])
        };
        [0, 1, 2].map(|n| {
            let top = value(column, row, n) * (1. - across) + value(column + 1, row, n) * across;
            let under =
                value(column, row + 1, n) * (1. - across) + value(column + 1, row + 1, n) * across;
            (top * (1. - down) + under * down).round() as u8
        })
    }
}

fn parts(colour: Rgb) -> [f32; 3] {
    [colour.r, colour.g, colour.b].map(f32::from)
}

/// How far a point of a contour line is from its place, `seconds` into the movement.
///
/// Two movements are one on the other. The lines sway as the ones along the top of russ.md
/// do, over the whole page, once in sixteen seconds and again in eleven, as far and as fast
/// as those. A ripple a third of a page long runs through them in about six seconds,
/// which is what is seen most: it bends each line, where the sway alone would move all that
/// is in view together. What is near moves alike, so lines do not cross, and the lines
/// round the top of a hill move least and stay round their note. It starts from rest.
pub fn drift(at: (f32, f32), height: f32, seconds: f32) -> (f32, f32) {
    let start = (seconds / 2.).clamp(0., 1.);
    let much = start * start * (3. - 2. * start) * (1. - 0.55 * height.clamp(0., 1.));
    if much <= 0. {
        return (0., 0.);
    }
    let (x, y) = at;
    let wave = |turn: f32| (turn * TAU).sin();
    let (sway, other) = (seconds / 16., seconds / 11.);
    let across = 8. * wave(y / 820. + sway) + 5. * wave((x + 0.6 * y) / 1040. - other);
    let down = 11. * wave(x / 900. + sway + 0.25) + 6. * wave((y - 0.5 * x) / 960. + other);
    let ripple = (
        5.5 * wave((y - 0.3 * x) / 310. + seconds / 6.5),
        7. * wave((x + 0.35 * y) / 340. - seconds / 5.5),
    );
    (much * (across + ripple.0), much * (down + ripple.1))
}

/// The heights, and how much of each colour there is.
struct Ground {
    columns: usize,
    rows: usize,
    step: f32,
    /// How wide a hill is.
    width: f32,
    height: Vec<f32>,
    colours: Vec<[f32; COLOURS]>,
    /// How much of its colour and lines a square has, when some of the hills are faded.
    shown: Option<Vec<f32>>,
}

impl Ground {
    fn of(hills: &[Hill], columns: usize, rows: usize, step: f32, width: f32) -> Ground {
        let mut height = vec![0f32; columns * rows];
        let mut colours = vec![[0f32; COLOURS]; columns * rows];
        let some = hills.iter().any(|hill| hill.strength < 1.);
        let mut shown = some.then(|| vec![(0f32, 0f32); columns * rows]);
        let reach = FAR * width;
        // A slope is the same along each side, so the two are worked out once for a hill
        // and multiplied for each square.
        let slope = |far: f32, sharp: f32| (-far * far * sharp / (2. * width * width)).exp();
        let mut across: Vec<(f32, f32)> = Vec::new();
        for hill in hills {
            let tall = 1. + hill.links.min(12) as f32 * 0.42;
            let raised = tall.powf(MEET);
            let from = |place: f32| (((place - reach) / step - 0.5).ceil().max(0.)) as usize;
            let to = |place: f32, most: usize| {
                (((place + reach) / step - 0.5).floor() + 1.).clamp(0., most as f32) as usize
            };
            let (left, right) = (from(hill.at.0), to(hill.at.0, columns));
            if left >= right {
                continue;
            }
            across.clear();
            across.extend((left..right).map(|column| {
                let far = (column as f32 + 0.5) * step - hill.at.0;
                (slope(far, 1.), slope(far, MEET))
            }));
            let colour = hill.colour.min(PLAIN);
            for row in from(hill.at.1)..to(hill.at.1, rows) {
                let far = (row as f32 + 0.5) * step - hill.at.1;
                let (down, down_raised) = (slope(far, 1.) * tall, slope(far, MEET) * raised);
                let start = row * columns + left;
                let squares = start..start + across.len();
                for ((square, colours), (along, along_raised)) in height[squares.clone()]
                    .iter_mut()
                    .zip(&mut colours[squares.clone()])
                    .zip(&across)
                {
                    *square += along_raised * down_raised;
                    colours[colour] += along * down;
                }
                if let Some(shown) = &mut shown {
                    for (square, (along, _)) in shown[squares].iter_mut().zip(&across) {
                        // Squared, so that what is nearest counts for most.
                        let much = (along * down).powi(2);
                        square.0 += much * hill.strength;
                        square.1 += much;
                    }
                }
            }
        }
        for height in &mut height {
            *height = height.powf(1. / MEET);
        }
        let mut ground = Ground {
            columns,
            rows,
            step,
            width,
            height,
            colours,
            shown: shown.map(|shown| {
                shown
                    .into_iter()
                    .map(|(strong, all)| if all > 0. { strong / all } else { 1. })
                    .collect()
            }),
        };
        ground.level(hills);
        ground
    }

    /// Brings a crowd of notes down to where the lines are. Where many hills stand on one
    /// another the ground is all above the highest line, and what tells one part from
    /// another is how much higher it is than the rest: that is what is kept.
    fn level(&mut self, hills: &[Hill]) {
        let mut tops: Vec<f32> = hills
            .iter()
            .filter_map(|hill| {
                let column = (hill.at.0 / self.step).floor();
                let row = (hill.at.1 / self.step).floor();
                ((0. ..self.columns as f32).contains(&column)
                    && (0. ..self.rows as f32).contains(&row))
                .then(|| self.height[row as usize * self.columns + column as usize])
            })
            .collect();
        if tops.is_empty() {
            return;
        }
        tops.sort_by(f32::total_cmp);
        let high = tops[(tops.len() - 1) * 97 / 100];
        if high <= HIGHEST {
            return;
        }
        let steep = 1. + ((high / HIGHEST).ln() * 0.8).min(1.6);
        for height in &mut self.height {
            *height = HIGHEST * (*height / high).powf(steep);
        }
    }

    fn shown(&self, square: usize) -> f32 {
        self.shown.as_ref().map_or(1., |shown| shown[square])
    }

    /// The mean of `inks` at a square, by how much of each folder is near it. What is most
    /// there counts for more than its share, so that a folder's ground is its own colour
    /// and only the edge between two is a mix.
    fn mix(&self, square: usize, inks: &[Rgb; COLOURS]) -> [f32; 3] {
        let mut mixed = [0f32; 3];
        let mut all = 0f32;
        for (much, ink) in self.colours[square].iter().zip(inks) {
            if *much <= 0. {
                continue;
            }
            let much = much * much.sqrt();
            all += much;
            for (mixed, part) in mixed.iter_mut().zip(parts(*ink)) {
                *mixed += part * much;
            }
        }
        if all > 0. {
            mixed.map(|part| part / all)
        } else {
            parts(inks[PLAIN])
        }
    }

    fn square_at(&self, (x, y): (f32, f32)) -> usize {
        let column = ((x / self.step) as usize).min(self.columns - 1);
        let row = ((y / self.step) as usize).min(self.rows - 1);
        row * self.columns + column
    }

    fn is_worth_a_ring(&self, points: &[(f32, f32)], level: f32) -> bool {
        let count = points.len() as f32;
        let (x, y) = points.iter().fold((0., 0.), |sum, at| {
            (sum.0 + at.0 / count, sum.1 + at.1 / count)
        });
        let far = points
            .iter()
            .map(|at| (at.0 - x).hypot(at.1 - y))
            .fold(0., f32::max);
        let hollow = self.height[self.square_at((x, y))] < level;
        far > if hollow { HOLLOW * self.width } else { TIGHT }
    }

    fn bands(&self, inks: &Inks) -> Vec<Band> {
        // By height, then colour, with colours that are nearly alike taken as one: each is
        // painted by itself.
        let mut bands: BTreeMap<(usize, [u8; 3], u8), Vec<Strip>> = BTreeMap::new();
        let mut links = vec![[NONE; 2]; self.columns * self.rows * 2];
        for line in 0..LINES {
            let level = LOWEST * RISE.powi(line as i32);
            for (points, closed) in self.trace(level, &mut links) {
                if closed && !self.is_worth_a_ring(&points, level) {
                    continue;
                }
                let points = paced(&points, closed);
                let ink = |point: &(f32, f32)| {
                    let square = self.square_at(*point);
                    let shown = (self.shown(square) * 6.).round() as u8;
                    (
                        self.mix(square, &inks.line)
                            .map(|part| (part / 12.).round() as u8),
                        shown,
                    )
                };
                for (ink, strip) in in_runs(&points, closed, ink) {
                    if ink.1 > 0 {
                        bands.entry((line, ink.0, ink.1)).or_default().push(strip);
                    }
                }
            }
        }
        bands
            .into_iter()
            .map(|((line, colour, shown), strips)| {
                let [r, g, b] = colour.map(|part| (u16::from(part) * 12).min(255) as u8);
                Band {
                    colour: Rgb { r, g, b },
                    opacity: ((0.12 + 0.055 * line as f32) * inks.line_strength * f32::from(shown)
                        / 6.)
                        .min(1.),
                    height: line as f32 / (LINES - 1) as f32,
                    strips,
                }
            })
            .collect()
    }

    /// The lines at one height, each as the points where it crosses the lines between the
    /// middles of the squares, and whether it closes. `links` is room to work in.
    fn trace(&self, level: f32, links: &mut [[u32; 2]]) -> Vec<(Vec<(f32, f32)>, bool)> {
        links.fill([NONE; 2]);
        let columns = self.columns;
        // A crossing on the side going right from a square's middle, and on the one down.
        let right = |column: usize, row: usize| (row * columns + column) * 2;
        let down = |column: usize, row: usize| (row * columns + column) * 2 + 1;
        let mut starts: Vec<usize> = Vec::new();
        let mut join = |a: usize, b: usize| {
            for (from, to) in [(a, b), (b, a)] {
                if links[from] == [NONE; 2] {
                    starts.push(from);
                }
                let free = usize::from(links[from][0] != NONE);
                links[from][free] = to as u32;
            }
        };
        for row in 0..self.rows - 1 {
            for column in 0..columns - 1 {
                let at = row * columns + column;
                let corners = [
                    self.height[at],
                    self.height[at + 1],
                    self.height[at + columns + 1],
                    self.height[at + columns],
                ];
                let above = corners.map(|height| height > level);
                let (top, left) = (right(column, row), down(column, row));
                let (bottom, far) = (right(column, row + 1), down(column + 1, row));
                match above {
                    [true, true, true, true] | [false, false, false, false] => {}
                    [true, false, false, false] | [false, true, true, true] => join(top, left),
                    [false, true, false, false] | [true, false, true, true] => join(top, far),
                    [false, false, true, false] | [true, true, false, true] => join(bottom, far),
                    [false, false, false, true] | [true, true, true, false] => join(bottom, left),
                    [true, true, false, false] | [false, false, true, true] => join(left, far),
                    [true, false, false, true] | [false, true, true, false] => join(top, bottom),
                    // Two hills or two hollows at opposite corners: the middle says which
                    // of them meet.
                    [first, ..] => {
                        let middle = corners.iter().sum::<f32>() / 4. > level;
                        if first == middle {
                            join(top, far);
                            join(bottom, left);
                        } else {
                            join(top, left);
                            join(bottom, far);
                        }
                    }
                }
            }
        }
        let place = |crossing: usize| {
            let (square, goes_down) = (crossing / 2, crossing % 2 == 1);
            let next = square + if goes_down { columns } else { 1 };
            let (a, b) = (self.height[square], self.height[next]);
            let part = if (b - a).abs() > f32::EPSILON {
                ((level - a) / (b - a)).clamp(0., 1.)
            } else {
                0.5
            };
            let (column, row) = ((square % columns) as f32, (square / columns) as f32);
            let (x, y) = if goes_down {
                (column, row + part)
            } else {
                (column + part, row)
            };
            ((x + 0.5) * self.step, (y + 0.5) * self.step)
        };
        let mut lines = Vec::new();
        // The lines that run off the ground first, from one of their ends, and then the
        // ones that are left, which close.
        for open in [true, false] {
            for &start in &starts {
                if links[start] == [NONE; 2] || (open && links[start][1] != NONE) {
                    continue;
                }
                let mut points = Vec::new();
                let (mut before, mut now) = (NONE, start);
                loop {
                    points.push(place(now));
                    let ways = std::mem::replace(&mut links[now], [NONE; 2]);
                    let next = if ways[0] == before { ways[1] } else { ways[0] };
                    if next == NONE || links[next as usize] == [NONE; 2] {
                        break;
                    }
                    before = now as u32;
                    now = next as usize;
                }
                lines.push((points, !open));
            }
        }
        lines
    }
}

const NONE: u32 = u32::MAX;

/// Fewer points for the same curve, all as far from the next as one another, so that a ring
/// is round all the way.
fn paced(points: &[(f32, f32)], closed: bool) -> Vec<(f32, f32)> {
    let Some(&first) = points.first() else {
        return Vec::new();
    };
    let end = if closed { Some(first) } else { None };
    let along: Vec<(f32, f32)> = points.iter().copied().chain(end).collect();
    let length: f32 = along
        .windows(2)
        .map(|two| (two[1].0 - two[0].0).hypot(two[1].1 - two[0].1))
        .sum();
    let pace = (length * 0.065).clamp(SHORT, PACE);
    let parts = ((length / pace).round() as usize).max(if closed { 8 } else { 2 });
    let pace = length / parts as f32;
    let mut kept = vec![first];
    let mut gone = 0f32;
    for two in along.windows(2) {
        let (dx, dy) = (two[1].0 - two[0].0, two[1].1 - two[0].1);
        let long = dx.hypot(dy);
        while kept.len() < parts && gone + long >= pace * kept.len() as f32 {
            let part = (pace * kept.len() as f32 - gone) / long.max(f32::EPSILON);
            kept.push((two[0].0 + dx * part, two[0].1 + dy * part));
        }
        gone += long;
    }
    if !closed {
        kept.extend(points.last());
    }
    kept
}

/// The parts of a line that have the same ink, each with the point before it and the one
/// after, as [`Strip`] has them.
fn in_runs<Ink: PartialEq + Copy>(
    points: &[(f32, f32)],
    closed: bool,
    ink: impl Fn(&(f32, f32)) -> Ink,
) -> Vec<(Ink, Strip)> {
    let count = points.len();
    if count < 3 {
        return Vec::new();
    }
    let inks: Vec<Ink> = points.iter().map(ink).collect();
    let start = if closed {
        match (0..count).find(|at| inks[*at] != inks[(at + count - 1) % count]) {
            Some(start) => start,
            None => {
                let strip = Strip {
                    points: points.to_vec(),
                    closed: true,
                };
                return vec![(inks[0], strip)];
            }
        }
    } else {
        // The first and last points only say which way the line comes and goes.
        1
    };
    let end = if closed { start + count } else { count - 1 };
    let mut runs = Vec::new();
    let mut from = start;
    while from < end {
        let ink = inks[from % count];
        let mut to = from + 1;
        while to < end && inks[to % count] == ink {
            to += 1;
        }
        let points = (from + count - 1..=to + count)
            .map(|at| points[at % count])
            .collect();
        runs.push((
            ink,
            Strip {
                points,
                closed: false,
            },
        ));
        from = to;
    }
    runs
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used)]
mod tests {
    use super::*;

    const RED: Rgb = Rgb::hex(0xff0000);
    const BLUE: Rgb = Rgb::hex(0x0000ff);
    const WHITE: Rgb = Rgb::hex(0xffffff);

    fn inks() -> Inks {
        let mut colours = [Rgb::hex(0x808080); COLOURS];
        colours[0] = RED;
        colours[1] = BLUE;
        Inks {
            page: WHITE,
            wash: colours,
            line: colours,
            wash_strength: 0.8,
            line_strength: 1.,
        }
    }

    fn hill(x: f32, y: f32, links: usize, colour: usize) -> Hill {
        Hill {
            at: (x, y),
            links,
            colour,
            strength: 1.,
        }
    }

    fn colour_at(ground: &Terrain, x: f32, y: f32) -> [u8; 3] {
        let [b, g, r] = ground.at(x, y);
        [r, g, b]
    }

    #[test]
    fn a_note_is_a_hill_in_its_colour_and_the_page_shows_far_from_it() {
        let ground = Terrain::new(&[hill(200., 150., 4, 0)], (600., 400.), 50., &inks());
        let [r, g, b] = colour_at(&ground, 200., 150.);
        assert!(r > 250 && g < 90 && b == g, "{r} {g} {b}");
        assert_eq!(colour_at(&ground, 590., 390.), [255; 3]);
        assert_eq!(ground.pixels.len(), ground.columns * ground.rows * 4);
        assert!(ground.pixels.chunks(4).all(|square| square[3] == 255));
        // Between two folders is a mix, and each keeps its own.
        let two = [hill(150., 150., 4, 0), hill(290., 150., 4, 1)];
        let ground = Terrain::new(&two, (440., 300.), 50., &inks());
        let [r, _, b] = colour_at(&ground, 150., 150.);
        assert!(r > b + 100);
        let [r, _, b] = colour_at(&ground, 290., 150.);
        assert!(b > r + 100);
        let [r, _, b] = colour_at(&ground, 220., 150.);
        assert!(r.abs_diff(b) < 8, "{r} {b}");
    }

    #[test]
    fn a_line_round_one_hill_is_a_closed_ring_about_it() {
        let ground = Terrain::new(&[hill(300., 200., 4, 0)], (600., 400.), 50., &inks());
        assert_eq!(ground.bands.len(), 10, "the hill is 2.68 high");
        let mut out = f32::MAX;
        for band in &ground.bands {
            assert_eq!(band.strips.len(), 1);
            let strip = &band.strips[0];
            assert!(strip.closed && strip.points.len() > 5);
            let far: Vec<f32> = strip
                .points
                .iter()
                .map(|(x, y)| (x - 300.).hypot(y - 200.))
                .collect();
            let mean = far.iter().sum::<f32>() / far.len() as f32;
            assert!(far.iter().all(|far| (far - mean).abs() < 0.8), "{far:?}");
            assert!(mean < out, "a higher line is inside the one below it");
            out = mean;
        }
        assert!(ground.bands[0].opacity < ground.bands[9].opacity);
        // The eighth line of a lower hill would be a ring hidden by its dot.
        let low = Terrain::new(&[hill(300., 200., 1, 0)], (600., 400.), 50., &inks());
        assert_eq!(low.bands.len(), 7);
    }

    #[test]
    fn a_line_that_leaves_the_ground_is_open_and_one_colour_goes_on_from_another() {
        let ground = Terrain::new(&[hill(0., 200., 4, 0)], (600., 400.), 50., &inks());
        assert!(
            ground
                .bands
                .iter()
                .flat_map(|band| &band.strips)
                .all(|strip| !strip.closed)
        );
        // Along a line from one folder to the other, the parts meet end to end.
        let two = [hill(200., 200., 4, 0), hill(300., 200., 4, 1)];
        let ground = Terrain::new(&two, (500., 400.), 50., &inks());
        let lowest: Vec<&Strip> = ground
            .bands
            .iter()
            .filter(|band| band.height == 0.)
            .flat_map(|band| &band.strips)
            .collect();
        assert!(lowest.len() > 2, "{}", lowest.len());
        let middle = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) / 2., (a.1 + b.1) / 2.);
        for strip in &lowest {
            let count = strip.points.len();
            let end = middle(strip.points[count - 2], strip.points[count - 1]);
            let goes_on = lowest
                .iter()
                .any(|next| middle(next.points[0], next.points[1]) == end);
            assert!(goes_on, "a line stops at {end:?}");
        }
    }

    #[test]
    fn hills_side_by_side_do_not_make_another_between_them() {
        let two = [hill(200., 200., 3, 0), hill(310., 200., 3, 0)];
        let ground = Ground::of(&two, 100, 80, 5., 50.);
        let height = |x: f32| ground.height[ground.square_at((x, 200.))];
        assert!(height(255.) < height(200.) * 0.95);
    }

    #[test]
    fn a_small_hollow_between_hills_has_no_ring_and_a_wide_one_has() {
        let ring = |out: f32| {
            let hills: Vec<Hill> = (0..14)
                .map(|n| {
                    let turn = n as f32 / 14. * TAU;
                    hill(400. + turn.cos() * out, 400. + turn.sin() * out, 4, 0)
                })
                .collect();
            Terrain::new(&hills, (800., 800.), 50., &inks())
                .bands
                .iter()
                .flat_map(|band| &band.strips)
                .filter(|strip| {
                    strip
                        .points
                        .iter()
                        .all(|(x, y)| (x - 400.).hypot(y - 400.) < out)
                })
                .count()
        };
        assert_eq!(ring(100.), 0);
        assert!(ring(280.) > 0);
    }

    #[test]
    fn a_folder_on_show_leaves_little_of_the_others() {
        let mut two = [hill(120., 150., 4, 0), hill(420., 150., 4, 1)];
        two[1].strength = 0.1;
        let ground = Terrain::new(&two, (560., 300.), 45., &inks());
        let [_, g, _] = colour_at(&ground, 120., 150.);
        assert!(g < 90);
        let [r, _, _] = colour_at(&ground, 420., 150.);
        assert!(r > 230, "{r}");
        let strongest = |blue: bool| {
            ground
                .bands
                .iter()
                .filter(|band| (band.colour.b > band.colour.r) == blue)
                .map(|band| band.opacity)
                .fold(0., f32::max)
        };
        assert!(strongest(true) < strongest(false) * 0.3);
    }

    #[test]
    fn a_crowd_still_has_high_and_low_ground() {
        let crowd: Vec<Hill> = (0..2500)
            .map(|n| {
                let (x, y) = ((n % 50) as f32 * 12., (n / 50) as f32 * 12.);
                hill(x, y, 2 + (n * 7919) % 9, n % 6)
            })
            .collect();
        let ground = Ground::of(&crowd, 240, 240, 2.5, 20.);
        let high = ground.height.iter().copied().fold(0., f32::max);
        assert!(high < HIGHEST * 1.6, "{high}");
        assert!(high > LOWEST * RISE.powi(LINES as i32 - 1));
    }

    #[test]
    fn nothing_and_a_place_with_no_size_can_be_drawn() {
        let ground = Terrain::new(&[], (300., 200.), 50., &inks());
        assert!(ground.bands.is_empty());
        assert!(ground.pixels.iter().all(|part| *part == 255));
        let small = Terrain::new(&[hill(0., 0., 1, 9)], (0., 0.), 0., &inks());
        assert_eq!((small.columns, small.rows), (2, 2));
        let (columns, rows, none) =
            Terrain::default().clearing(&[[0., 0., 9., 9.]], [0., 0., 20., 20.], 2.);
        assert_eq!((columns, rows), (10, 10));
        assert!(none.iter().all(|part| *part == 0));
    }

    #[test]
    fn the_ground_is_clear_behind_a_name_and_nowhere_else() {
        let ground = Terrain::new(&[hill(200., 150., 4, 0)], (400., 300.), 50., &inks());
        let name = [160., 160., 240., 176.];
        let (columns, rows, pixels) = ground.clearing(&[name], [100., 50., 400., 300.], 2.);
        assert_eq!((columns, rows), (150, 125));
        let part = |x: f32, y: f32| {
            let square = ((y - 50.) / 2.) as usize * columns + ((x - 100.) / 2.) as usize;
            &pixels[square * 4..square * 4 + 4]
        };
        assert!(part(200., 168.)[3] > 220);
        assert_eq!(part(200., 168.)[..3], ground.at(201., 169.));
        assert_eq!(part(200., 190.)[3], 0);
        let edge = part(200., 180.)[3];
        assert!(edge > 20 && edge < 200, "{edge}");
    }

    #[test]
    fn the_lines_start_from_rest_and_flow_without_crossing() {
        assert_eq!(drift((300., 200.), 0., 0.), (0., 0.));
        let mut most = 0f32;
        for tenth in 0..1200 {
            let seconds = tenth as f32 / 10.;
            for place in [(0., 0.), (300., 200.), (760., 90.), (1400., 900.)] {
                let (x, y) = drift(place, 0., seconds);
                most = most.max(x.hypot(y));
                // From one frame to the next is less than anybody sees as a jump.
                let (next_x, next_y) = drift(place, 0., seconds + 1. / 30.);
                assert!((next_x - x).hypot(next_y - y) < 0.8);
                // Two lines a few points apart stay apart, whichever way they run.
                for (across, down) in [(6., 0.), (0., 6.)] {
                    let near = drift((place.0 + across, place.1 + down), 0.1, seconds);
                    assert!((near.0 - x).hypot(near.1 - y) < 4.);
                }
                let (high_x, high_y) = drift(place, 1., seconds);
                assert!(high_x.hypot(high_y) <= x.hypot(y) * 0.46);
            }
        }
        assert!((22. ..32.).contains(&most), "{most}");
    }

    /// The first ones went two or three points in a second, all that was in view together,
    /// and the user could not see that they moved.
    #[test]
    fn the_lines_move_enough_to_be_seen() {
        let speed = |place: (f32, f32), height: f32| -> f32 {
            let frames = 28 * 30;
            let gone: f32 = (90..90 + frames)
                .map(|frame| {
                    let at = |frame: usize| drift(place, height, frame as f32 / 30.);
                    let ((ax, ay), (bx, by)) = (at(frame), at(frame + 1));
                    (bx - ax).hypot(by - ay)
                })
                .sum();
            gone / (frames as f32 / 30.)
        };
        for place in [(120., 160.), (420., 300.), (700., 620.)] {
            assert!(speed(place, 0.4) > 5.5, "{}", speed(place, 0.4));
            assert!(speed(place, 1.) > 3., "{}", speed(place, 1.));
        }
        // Lines a third of a page apart are not moved together: they bend.
        let apart = (0..280)
            .map(|tenth| {
                let at = |x: f32| drift((x, 300.), 0.4, 4. + tenth as f32 / 10.).1;
                (at(300.) - at(470.)).abs()
            })
            .fold(0., f32::max);
        assert!(apart > 8., "{apart}");
    }
}

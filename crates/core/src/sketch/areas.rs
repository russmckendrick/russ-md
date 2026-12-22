//! Where the parts of a diagram are in its drawing.
//!
//! `merman` says where it put each box and each line. Here that is matched with what the
//! source says, by name and, for lines, by which boxes each goes between. A line the two
//! do not agree on is left out, and cannot be selected.

use std::collections::HashMap;

use serde::Serialize;
use serde_json::Value;

use super::{Family, Part, Sketch};
use crate::diagram::{self, DiagramTheme};

/// A rectangle in a drawing, from its top left corner, in the drawing's own size.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Spot {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Spot {
    pub fn holds(&self, x: f32, y: f32) -> bool {
        (self.x..=self.x + self.width).contains(&x) && (self.y..=self.y + self.height).contains(&y)
    }

    pub fn centre(&self) -> (f32, f32) {
        (self.x + self.width / 2., self.y + self.height / 2.)
    }
}

/// A part and where it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    pub part: Part,
    /// The box or boxes it is drawn as: someone in a sequence diagram has two.
    pub boxes: Vec<Spot>,
    /// The points a line goes through, close enough together to be joined by straight ones.
    pub path: Vec<(f32, f32)>,
    /// Where a line's words are, or would be.
    pub label: Option<Spot>,
}

impl Area {
    /// How far a place is from this part, or nothing if it is out of its reach.
    fn distance(&self, x: f32, y: f32, reach: f32) -> Option<f32> {
        if self
            .boxes
            .iter()
            .chain(&self.label)
            .any(|spot| spot.holds(x, y))
        {
            return Some(0.);
        }
        self.path
            .windows(2)
            .map(|ends| to_segment((x, y), ends[0], ends[1]))
            .min_by(f32::total_cmp)
            .filter(|distance| *distance <= reach)
    }

    /// What the part takes up: its first box, or the words of a line, or its middle.
    pub fn anchor(&self) -> Option<Spot> {
        self.boxes.first().copied().or(self.label).or_else(|| {
            let (x, y) = halfway(&self.path)?;
            Some(Spot {
                x,
                y,
                width: 0.,
                height: 0.,
            })
        })
    }
}

fn to_segment(at: (f32, f32), from: (f32, f32), to: (f32, f32)) -> f32 {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let length = dx * dx + dy * dy;
    let along = if length == 0. {
        0.
    } else {
        (((at.0 - from.0) * dx + (at.1 - from.1) * dy) / length).clamp(0., 1.)
    };
    (at.0 - from.0 - along * dx).hypot(at.1 - from.1 - along * dy)
}

/// The middle of a line, by its length.
fn halfway(path: &[(f32, f32)]) -> Option<(f32, f32)> {
    let long = |ends: &[(f32, f32)]| (ends[1].0 - ends[0].0).hypot(ends[1].1 - ends[0].1);
    let mut left = path.windows(2).map(long).sum::<f32>() / 2.;
    for ends in path.windows(2) {
        let length = long(ends);
        if length >= left && length > 0. {
            let along = left / length;
            return Some((
                ends[0].0 + (ends[1].0 - ends[0].0) * along,
                ends[0].1 + (ends[1].1 - ends[0].1) * along,
            ));
        }
        left -= length;
    }
    path.first().copied()
}

/// The line in the drawing that goes from one end of `path` to the other. The layout has
/// only the points a line is led through, and it is drawn round them in more than one way.
fn as_drawn(path: Vec<(f32, f32)>, shapes: &[Vec<(f32, f32)>]) -> Vec<(f32, f32)> {
    let far = |a: Option<&(f32, f32)>, b: Option<&(f32, f32)>| match (a, b) {
        (Some(a), Some(b)) => (a.0 - b.0).hypot(a.1 - b.1),
        _ => f32::INFINITY,
    };
    // The middles tell two lines between the same boxes apart.
    let away = |shape: &Vec<(f32, f32)>| {
        far(path.first(), shape.first())
            + far(path.last(), shape.last())
            + far(halfway(&path).as_ref(), halfway(shape).as_ref()) / 4.
    };
    shapes
        .iter()
        .map(|shape| (away(shape), shape))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .filter(|(away, _)| *away < 50.)
        .map(|(_, shape)| shape.clone())
        .unwrap_or(path)
}

/// Every line in a drawing that is not filled in, as points close together, measured from
/// `corner`.
fn shapes(svg: &str, corner: (f32, f32)) -> Vec<Vec<(f32, f32)>> {
    let mut found = Vec::new();
    // How far what is in each group is moved, and whether it is without a fill.
    let mut groups = vec![((-corner.0, -corner.1), false)];
    let mut unseen = 0;
    for tag in svg.split('<').filter_map(|tag| tag.split('>').next()) {
        let ((dx, dy), bare) = groups.last().copied().unwrap_or_default();
        let bare = attribute(tag, "fill").map_or(bare, |fill| fill == "none");
        if tag.starts_with("defs") {
            unseen += 1;
        } else if tag.starts_with("/defs") {
            unseen -= 1;
        } else if tag.starts_with("g ") || tag == "g" {
            let by = attribute(tag, "transform").and_then(shift);
            let (x, y) = by.unwrap_or_default();
            groups.push(((dx + x, dy + y), bare));
        } else if tag == "/g" {
            groups.pop();
        } else if unseen == 0
            && bare
            && tag.starts_with("path ")
            && let Some(mut points) = attribute(tag, "d").and_then(traced)
        {
            for at in &mut points {
                *at = (at.0 + dx, at.1 + dy);
            }
            found.push(points);
        }
    }
    found
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let from = tag.find(&format!(" {name}=\""))? + name.len() + 3;
    tag[from..].split('"').next()
}

/// How far a transform moves what it is on, if it does no more than that.
fn shift(transform: &str) -> Option<(f32, f32)> {
    let (name, rest) = transform.split_once('(')?;
    let numbers: Vec<f32> = rest
        .trim_end_matches(')')
        .split([' ', ','])
        .filter_map(|number| number.parse().ok())
        .collect();
    match (name, numbers.as_slice()) {
        ("translate", [x, y]) | ("matrix", [1., 0., 0., 1., x, y]) => Some((*x, *y)),
        ("translate", [x]) => Some((*x, 0.)),
        _ => None,
    }
}

/// The points along a path's outline, for the commands `merman` writes a line with.
fn traced(path: &str) -> Option<Vec<(f32, f32)>> {
    /// Into how many straight pieces a curve is cut.
    const PIECES: usize = 10;
    let mut points: Vec<(f32, f32)> = Vec::new();
    let mut rest = path;
    while let Some(command) = rest.chars().next() {
        let end = rest[1..]
            .find(|c: char| c.is_ascii_alphabetic() && c != 'e')
            .map_or(rest.len(), |end| end + 1);
        // Numbers may be run together, with a minus sign between them.
        let written = rest[1..end].replace('-', " -").replace("e -", "e-");
        let numbers: Vec<f32> = written
            .split([' ', ','])
            .filter(|number| !number.is_empty())
            .map(|number| number.parse().ok())
            .collect::<Option<_>>()?;
        rest = &rest[end..];
        let last = points.last().copied();
        match (command, numbers.as_slice()) {
            ('M', [x, y]) if points.is_empty() => points.push((*x, *y)),
            ('H', [x]) => points.push((*x, last?.1)),
            ('V', [y]) => points.push((last?.0, *y)),
            ('L', numbers) if numbers.len().is_multiple_of(2) => {
                points.extend(numbers.as_chunks::<2>().0.iter().map(|at| (at[0], at[1])));
            }
            ('C', numbers) if numbers.len().is_multiple_of(6) => {
                for at in numbers.as_chunks::<6>().0 {
                    let from = points.last().copied()?;
                    points.extend((1..=PIECES).map(|piece| {
                        let on = piece as f32 / PIECES as f32;
                        let off = 1. - on;
                        let mix = |a: f32, b: f32, c: f32, d: f32| {
                            a * off * off * off
                                + 3. * b * off * off * on
                                + 3. * c * off * on * on
                                + d * on * on * on
                        };
                        (
                            mix(from.0, at[0], at[2], at[4]),
                            mix(from.1, at[1], at[3], at[5]),
                        )
                    }));
                }
            }
            _ => return None,
        }
    }
    (points.len() > 1).then_some(points)
}

/// Where everything in a diagram is.
#[derive(Clone, Debug, PartialEq)]
pub struct Arrangement {
    /// The size of the drawing the places are in.
    pub width: f32,
    pub height: f32,
    /// From the back of the drawing to the front.
    pub areas: Vec<Area>,
    /// The boxes drawn, by the name each has in the source.
    drawn: Vec<String>,
}

impl Arrangement {
    /// Lays `source`, which `sketch` was read from, out as its drawing is.
    pub fn of(sketch: &Sketch, source: &str, theme: &DiagramTheme) -> Result<Self, String> {
        let picture = diagram::render(source, theme)?;
        let laid = diagram::layout(source, theme)?;
        let (left, top) = diagram::origin(&picture.svg).unwrap_or_default();
        let number = |value: &Value, key: &str| {
            value.get(key).and_then(Value::as_f64).unwrap_or_default() as f32
        };
        let spot = |value: &Value| {
            let (width, height) = (number(value, "width"), number(value, "height"));
            Spot {
                x: number(value, "x") - width / 2. - left,
                y: number(value, "y") - height / 2. - top,
                width,
                height,
            }
        };
        let list = |key: &str| {
            laid.get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
        };
        let name = |value: &Value, key: &str| {
            value
                .get(key)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };

        let mut boxes: HashMap<String, Vec<Spot>> = HashMap::new();
        let mut notes = Vec::new();
        let mut drawn = Vec::new();
        for node in list("nodes") {
            let id = name(node, "id");
            if id.contains("note") && is_note(sketch.family, &id) {
                notes.push(spot(node));
                continue;
            }
            let id = sketch.reading.named(&id);
            drawn.push(id.clone());
            boxes.entry(id).or_default().push(spot(node));
        }
        let mut groups: Vec<(String, String, Spot)> = list("clusters")
            .map(|group| (name(group, "id"), name(group, "title"), spot(group)))
            .collect();
        // Those inside others are drawn over them.
        groups.sort_by(|a, b| (b.2.width * b.2.height).total_cmp(&(a.2.width * a.2.height)));

        let shapes = shapes(&picture.svg, (left, top));
        let mut lines: HashMap<(String, String), Vec<Area>> = HashMap::new();
        for line in list("edges") {
            let id = name(line, "id");
            if id.starts_with("lifeline") || id.contains("note") {
                continue;
            }
            let ends = (
                sketch.reading.named(&name(line, "from")),
                sketch.reading.named(&name(line, "to")),
            );
            let mut path: Vec<(f32, f32)> = line
                .get("points")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|point| (number(point, "x") - left, number(point, "y") - top))
                .collect();
            let mut label = line.get("label").filter(|at| at.is_object()).map(&spot);
            if sketch.family == Family::Sequence {
                // A message's words are given by their middle and the top of their line, and
                // are drawn a little lower and wider than they were measured.
                if let Some(label) = &mut label {
                    label.y += label.height / 2. + 6.;
                    label.x -= 4.;
                    label.width += 8.;
                }
                // One to oneself is drawn as a loop, which is given as a point.
                if let [(x, y), last] = path[..]
                    && (x, y) == last
                {
                    path = vec![(x, y), (x + 60., y), (x + 60., y + 20.), (x, y + 20.)];
                }
            }
            lines.entry(ends).or_default().push(Area {
                part: Part::Link(0),
                boxes: Vec::new(),
                path: as_drawn(path, &shapes),
                label,
            });
        }

        let items = sketch.items();
        let mut areas = Vec::new();
        for (id, title, at) in &groups {
            let group = items.iter().find(
                |item| matches!(&item.part, Part::Group(name) if name == id || name == title),
            );
            if let Some(item) = group {
                areas.push(Area {
                    part: item.part.clone(),
                    boxes: vec![*at],
                    path: Vec::new(),
                    label: None,
                });
            }
        }
        // Lines between the same two boxes are told apart by their order, which can be
        // relied on only if there are as many drawn as written.
        let mut written: HashMap<&(String, String), Vec<&Part>> = HashMap::new();
        for item in &items {
            if let Some(ends) = &item.ends {
                written.entry(ends).or_default().push(&item.part);
            }
        }
        let mut linked = Vec::new();
        for (ends, parts) in written {
            let Some(found) = lines
                .remove(ends)
                .filter(|found| found.len() == parts.len())
            else {
                continue;
            };
            linked.extend(parts.into_iter().zip(found).map(|(part, area)| Area {
                part: part.clone(),
                ..area
            }));
        }
        linked.sort_by_key(|area| match area.part {
            Part::Link(ix) => ix,
            _ => 0,
        });
        areas.extend(linked);
        for item in &items {
            let found = match &item.part {
                Part::Node(id) => boxes.get(id).cloned(),
                Part::Note(ix) => notes.get(*ix).map(|at| vec![*at]),
                _ => None,
            };
            if let Some(boxes) = found {
                areas.push(Area {
                    part: item.part.clone(),
                    boxes,
                    path: Vec::new(),
                    label: None,
                });
            }
        }
        Ok(Arrangement {
            width: picture.width,
            height: picture.height,
            areas,
            drawn,
        })
    }

    /// Whether everything the source has is drawn, and each box as often as it should be.
    pub(super) fn is_whole(&self, sketch: &Sketch) -> bool {
        let times = if sketch.family == Family::Sequence {
            2
        } else {
            1
        };
        sketch.items().iter().all(|item| {
            let Part::Node(id) = &item.part else {
                return self.area(&item.part).is_some();
            };
            self.drawn.iter().filter(|name| *name == id).count() == times
        })
    }

    pub fn area(&self, part: &Part) -> Option<&Area> {
        self.areas.iter().find(|area| area.part == *part)
    }

    /// The part at a place in the drawing, or near enough to it to have been meant.
    pub fn at(&self, x: f32, y: f32) -> Option<&Part> {
        const REACH: f32 = 7.;
        let near = |area: &&Area, wanted: bool| {
            let line = matches!(area.part, Part::Link(_));
            (line == wanted)
                .then(|| area.distance(x, y, REACH))
                .flatten()
        };
        let inside = |group: bool| {
            self.areas.iter().rev().find(|area| {
                matches!(area.part, Part::Group(_)) == group && near(area, false).is_some()
            })
        };
        let line = || {
            self.areas
                .iter()
                .filter_map(|area| Some((area, near(&area, true)?)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(area, _)| area)
        };
        inside(false)
            .or_else(line)
            .or_else(|| inside(true))
            .map(|area| &area.part)
    }

    /// The box a line let go of at a place would go to.
    pub fn box_at(&self, x: f32, y: f32, family: Family) -> Option<&Part> {
        let boxes = self
            .areas
            .iter()
            .rev()
            .filter(|area| matches!(area.part, Part::Node(_) | Part::Group(_)));
        if family == Family::Sequence {
            // Anywhere down someone's line is them.
            return boxes
                .map(|area| {
                    let away = area.boxes.first().map_or(f32::MAX, |at| at.centre().0 - x);
                    (&area.part, away.abs())
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .filter(|(_, away)| *away < 90.)
                .map(|(part, _)| part);
        }
        boxes
            .filter(|area| area.distance(x, y, 0.).is_some())
            .min_by_key(|area| matches!(area.part, Part::Group(_)))
            .map(|area| &area.part)
    }

    /// The next part from `from` in a direction, for the arrow keys.
    pub fn towards(&self, from: &Part, dx: f32, dy: f32) -> Option<&Part> {
        let (x, y) = self.area(from)?.anchor()?.centre();
        self.areas
            .iter()
            .filter(|area| area.part != *from)
            .filter_map(|area| {
                let (to_x, to_y) = area.anchor()?.centre();
                let (across, down) = (to_x - x, to_y - y);
                let along = across * dx + down * dy;
                let aside = (across * dy).abs() + (down * dx).abs();
                (along > 1.).then_some((&area.part, along + aside * 2.))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(part, _)| part)
    }
}

/// Whether a box `merman` drew is a note, by the names it gives them in each kind.
fn is_note(family: Family, id: &str) -> bool {
    match family {
        Family::Sequence => id.starts_with("note-"),
        Family::State => id.contains("----note-"),
        Family::Class => id
            .strip_prefix("note")
            .is_some_and(|rest| rest.chars().all(|c| c.is_ascii_digit())),
        _ => false,
    }
}

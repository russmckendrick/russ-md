//! Looking at the map of the Explore page (the plan, section 3.24): which note is chosen and
//! which are round it, how near the map is and where that puts each note, the way to where
//! it is, and what is written beside it. The app draws it in points and the terminal version
//! in cells, which it takes for so many points each.
//!
//! The layout is [`Map`]'s and stays as it is. Choosing a note brings it and the notes it is
//! linked to nearer, and has the others stand back.

use std::cmp::Reverse;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::explore::{Link, Map, Star};
use crate::terrain::Hill;
use crate::{dates, lang};

/// Small maps can show every title that fits without collisions.
const SMALL_MAP: usize = 40;
/// How many notes can have their titles on the map, and from how many notes on the map is
/// crowded: the arrow keys then go between those, and the titles are on paper.
const MOST_LINKED: usize = 60;
const CROWDED: usize = 250;
/// How far the map can be zoomed into, and how much closer each step is. A map with few
/// notes stops sooner: when they are this far apart there is little else on the page.
const CLOSEST_ZOOM: f32 = 16.;
const FARTHEST_APART: f32 = 420.;
pub const ZOOM_STEP: f32 = 1.6;
/// How much is left of a note when another folder is the one on show, and when another note
/// is and the two are not linked: of its dot, and of the ground round it.
const FADED: f32 = 0.1;
pub const BACK: f32 = 0.3;
pub const BACK_GROUND: f32 = 0.16;
/// Choosing a note brings the map no nearer than has the notes this far apart, and leaves
/// this much room at the sides, and at the top and the foot, for the titles.
const NEAR_ENOUGH: f32 = 210.;
const ROUND: (f32, f32) = (96., 60.);
/// How many notes a folder has on the map before one of them stands for it.
const FEW: usize = 3;
/// A note's hill is this much of the room the note has, and between these two. Zoomed in,
/// it grows as the map does.
const HILL: f32 = 0.45;
const WIDEST: f32 = 60.;
const NARROWEST: f32 = 20.;
/// How many of the most linked notes are listed while none is chosen, and how many folders
/// there are to pick from under the map.
const LISTED: usize = 6;
const FOLDERS: usize = 7;

/// Where a note is on the page.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
    pub x: f32,
    pub y: f32,
}

/// The page, in points, and how much of it at the top and the foot is not for the map.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Page {
    pub size: (f32, f32),
    pub top: f32,
    pub foot: f32,
}

impl Page {
    /// The middle of the part of the page the map is on.
    pub fn centre(&self) -> (f32, f32) {
        (self.size.0 / 2., (self.top + self.size.1 - self.foot) / 2.)
    }

    fn has(&self, spot: Spot) -> bool {
        (0. ..self.size.0).contains(&spot.x)
            && (self.top..self.size.1 - self.foot).contains(&spot.y)
    }
}

/// Where the map is on the page: its middle, and how far its edges are from that.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub middle: (f32, f32),
    pub reach: (f32, f32),
}

impl Frame {
    /// Where a place on the map, from -1 to 1 each way, is on the page.
    pub fn at(&self, place: (f32, f32)) -> (f32, f32) {
        (
            self.middle.0 + place.0 * self.reach.0,
            self.middle.1 + place.1 * self.reach.1,
        )
    }
}

/// How the map is looked at: how close, and how far its middle is from the page's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub zoom: f32,
    pub x: f32,
    pub y: f32,
}

impl Default for View {
    fn default() -> View {
        View::WHOLE
    }
}

impl View {
    pub const WHOLE: View = View {
        zoom: 1.,
        x: 0.,
        y: 0.,
    };

    pub fn is_whole(&self) -> bool {
        self.zoom < 1.005
    }

    /// This much closer, with what is at `about` (from the middle of the page) kept
    /// where it is.
    fn closer(self, by: f32, about: (f32, f32), page: (f32, f32), closest: f32) -> View {
        let zoom = (self.zoom * by).clamp(1., closest);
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

    /// The nearest way of looking that has all of these in view, with room for their titles.
    /// They are places on the page with the whole map on it, and there is at least one.
    fn round(spots: &[(f32, f32)], page: Page, nearest: f32) -> View {
        let (mut least, mut most) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
        for (x, y) in spots {
            least = (least.0.min(*x), least.1.min(*y));
            most = (most.0.max(*x), most.1.max(*y));
        }
        let room = (
            page.size.0 - 2. * ROUND.0,
            page.size.1 - page.top - page.foot - 2. * ROUND.1,
        );
        let fits = (room.0 / (most.0 - least.0).max(1.)).min(room.1 / (most.1 - least.1).max(1.));
        let zoom = fits.min(nearest).max(1.);
        let centre = page.centre();
        View {
            zoom,
            x: (centre.0 - (least.0 + most.0) / 2.) * zoom,
            y: (centre.1 - (least.1 + most.1) / 2.) * zoom,
        }
        .kept_in(page.size)
    }

    /// Part of the way from this to another. What a zoom keeps in its place stays there
    /// all the way.
    pub fn towards(self, to: View, part: f32) -> View {
        let mix = |a: f32, b: f32| a + (b - a) * part;
        View {
            zoom: mix(self.zoom, to.zoom),
            x: mix(self.x, to.x),
            y: mix(self.y, to.y),
        }
    }
}

/// How many titles there is room for beside their dots, with `connected` notes on the map.
fn label_budget(page: Page, connected: usize, zoom: f32) -> usize {
    let area = page.size.0 * (page.size.1 - page.top - page.foot).max(0.);
    let visible = connected as f32 / zoom.powi(2);
    let space = if visible > CROWDED as f32 {
        42000.
    } else {
        // Those that would be on one another are left out, so a few notes all have a go.
        if visible > SMALL_MAP as f32 {
            15000.
        } else {
            8000.
        }
    };
    (area / space).clamp(4., MOST_LINKED as f32) as usize
}

/// How many links a note has, to it and from it.
pub fn degree(star: &Star) -> usize {
    star.into.len() + star.out.len()
}

/// How a note's title is written on the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stands {
    /// It has the most links of all.
    First,
    /// It has the most of its folder, which it stands for.
    Leads,
    Alone,
}

/// What a step out did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Out {
    /// Every folder is on show again, and the whole of the map.
    Whole,
    /// No note is chosen any more.
    Cleared,
    /// It was all the way out.
    Nothing,
}

/// The map and how it is looked at.
#[derive(Clone, Debug, Default)]
pub struct Exploring {
    pub map: Arc<Map>,
    /// The notes: those on the map with the most linked first, then the days that have a
    /// link, then the notes without one. How many there are of the first two.
    pub most: Vec<usize>,
    pub worth: usize,
    pub days: usize,
    /// The most linked note of each folder that has a few on the map.
    leads: Vec<usize>,
    /// The note that is chosen, or none for the whole map.
    pub chosen: Option<PathBuf>,
    /// The chosen note is the one the page is about: it and the notes it is linked to,
    /// which are these, are in full colour and the others are faded.
    pub focused: bool,
    pub circle: HashSet<usize>,
    /// The map is still to be brought to it, and how it was looked at before.
    aim: bool,
    came_from: Option<View>,
    /// The notes gone through to get here, the last of them the latest.
    pub trail: Vec<PathBuf>,
    /// The notes without links are listed.
    pub expanded: bool,
    /// Where the notes are on the page, for those that are on the map.
    pub seen: Vec<Spot>,
    pub page: Page,
    /// How the map is to be looked at.
    pub wanted: View,
    /// The folder on show, when it is not all of them.
    pub only: Option<PathBuf>,
    /// The note under the pointer, or gone to with the arrow keys.
    pub hot: Option<usize>,
}

impl Exploring {
    pub fn middle(&self) -> Option<usize> {
        self.map.find(self.chosen.as_deref()?)
    }

    /// The notes on the map, with the most linked first.
    pub fn on_map(&self) -> &[usize] {
        &self.most[..self.worth]
    }

    /// The most linked of them, which are listed while no note is chosen.
    pub fn most_connected(&self) -> &[usize] {
        &self.on_map()[..self.worth.min(LISTED)]
    }

    /// The notes with no link to them or from them.
    pub fn without_links(&self) -> &[usize] {
        &self.most[self.worth + self.days..]
    }

    // ----- Where the map is --------------------------------------------------------------

    /// Where the map is for this way of looking at it.
    pub fn frame(&self, view: View) -> Frame {
        let (cx, cy) = self.page.centre();
        // A few notes stay near one another in the middle.
        let span = (self.worth as f32).sqrt();
        let reach = |half: f32, most: f32, pad: f32| (half.min(most * span) - pad).max(0.);
        Frame {
            middle: (cx + view.x, cy + view.y),
            reach: (
                reach(cx, 165., 82.) * view.zoom,
                reach(cy - self.page.top, 125., 62.) * view.zoom,
            ),
        }
    }

    /// How far a note is from the next, about, with the whole map on the page.
    pub fn apart(&self) -> f32 {
        let (x, y) = self.frame(View::WHOLE).reach;
        (4. * x * y / self.worth.max(1) as f32).sqrt()
    }

    /// How close the map can be looked at.
    fn closest(&self) -> f32 {
        (FARTHEST_APART / self.apart().max(1.)).clamp(2., CLOSEST_ZOOM)
    }

    /// Puts the notes where they are on the page for this way of looking at the map.
    pub fn lay_out(&mut self, view: View) {
        let frame = self.frame(view);
        for &at in &self.most[..self.worth] {
            let (x, y) = frame.at(self.map.stars[at].place);
            self.seen[at] = Spot { x, y };
        }
    }

    /// The hills that the notes make of the ground, which has its corner here on the page.
    pub fn hills(&self, frame: Frame, corner: (f32, f32)) -> Vec<Hill> {
        let hill = |&note: &usize| {
            let star = &self.map.stars[note];
            let (x, y) = frame.at(star.place);
            Hill {
                at: (x - corner.0, y - corner.1),
                links: degree(star),
                colour: self.map.colour_of(&star.group),
                strength: self.strength(note, BACK_GROUND),
            }
        };
        self.on_map().iter().map(hill).collect()
    }

    /// How wide each of them is.
    pub fn hill_width(&self, zoom: f32) -> f32 {
        ((self.apart() * HILL).min(WIDEST) * zoom).max(NARROWEST)
    }

    /// Zooms about a place on the page, or the note gone to or chosen, or the middle.
    pub fn zoom(&mut self, by: f32, about: Option<(f32, f32)>) {
        let centre = self.page.centre();
        let chosen = self
            .hot
            .or_else(|| self.middle().filter(|&at| self.in_view(at)))
            .map(|at| (self.seen[at].x, self.seen[at].y));
        let (x, y) = about.or(chosen).unwrap_or(centre);
        self.wanted = self.wanted.closer(
            by,
            (x - centre.0, y - centre.1),
            self.page.size,
            self.closest(),
        );
    }

    /// Moves the map, if there is more of it than is on the page.
    pub fn drag(&mut self, x: f32, y: f32) {
        self.wanted = self.wanted.moved(x, y, self.page.size);
    }

    // ----- What is on show ---------------------------------------------------------------

    /// A note is on show if its folder is, or if it is linked to the note the page is
    /// about, whatever folder it is in.
    pub fn is_on_show(&self, at: usize) -> bool {
        self.only
            .as_ref()
            .is_none_or(|only| self.map.stars[at].group == *only)
            || self.focused && self.circle.contains(&at)
    }

    /// Whether a note is on the part of the page that is for the map.
    pub fn in_view(&self, at: usize) -> bool {
        self.map.is_on(at) && self.page.has(self.seen[at])
    }

    /// How much of a note there is to be. `back` is for one that is not linked to the note
    /// the page is about.
    pub fn strength(&self, at: usize, back: f32) -> f32 {
        if !self.is_on_show(at) {
            FADED
        } else if self.focused && !self.circle.contains(&at) {
            back
        } else {
            1.
        }
    }

    /// The note nearest to a place on the page, within a dot or two of it.
    pub fn nearest(&self, x: f32, y: f32) -> Option<usize> {
        self.on_map()
            .iter()
            .copied()
            .filter(|&at| self.is_on_show(at) && self.in_view(at))
            .map(|at| {
                let spot = self.seen[at];
                (at, (spot.x - x).hypot(spot.y - y))
            })
            .filter(|(_, far)| *far < 24.)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(at, _)| at)
    }

    // ----- Titles ------------------------------------------------------------------------

    /// What a note is called beside its dot.
    pub fn label(&self, at: usize) -> String {
        let star = &self.map.stars[at];
        if star.daily
            && let Some(date) = star
                .rel
                .file_stem()
                .and_then(|stem| stem.to_str())
                .and_then(dates::parse_daily_stem)
            && star.title == dates::long_date(date)
        {
            let short = |name: &str| name.chars().take(3).collect::<String>();
            return format!(
                "{} {} {}",
                short(dates::day_name(date)),
                date.day(),
                short(dates::month_name(date))
            );
        }
        let stars = &self.map.stars;
        if stars.len() <= SMALL_MAP
            && stars
                .iter()
                .enumerate()
                .any(|(other, star)| other != at && star.title == stars[at].title)
            && let Some(parent) = star.rel.parent().filter(|p| !p.as_os_str().is_empty())
        {
            return format!("{} / {}", parent.display(), star.title);
        }
        star.title.clone()
    }

    pub fn stands(&self, at: usize) -> Stands {
        if self.most.first() == Some(&at) && !self.leads.is_empty() {
            Stands::First
        } else if self.leads.contains(&at) {
            Stands::Leads
        } else {
            Stands::Alone
        }
    }

    /// The notes in view that can have their titles beside them, the most linked to
    /// first.
    fn named(&self) -> Vec<usize> {
        self.on_map()
            .iter()
            .copied()
            .filter(|at| self.is_on_show(*at) && self.in_view(*at))
            .take(MOST_LINKED)
            .collect()
    }

    /// Those whose titles are to be put on the map while it is this close, in the order in
    /// which they have a place there, for as many as there is room for.
    pub fn titled(&self, zoom: f32) -> Vec<usize> {
        let (middle, hot) = (self.middle(), self.hot);
        let budget = label_budget(self.page, self.worth, zoom);
        let mut wanted = self.named();
        // Those that stand for a folder come first, and are the last to be left out.
        wanted.sort_by_key(|at| self.stands(*at) == Stands::Alone);
        if wanted.len() > budget {
            let about = middle.or(hot);
            if let Some(about) = about.filter(|&at| degree(&self.map.stars[at]) > 0) {
                let beside = self.map.beside(about);
                wanted = beside.filter(|&at| self.in_view(at)).take(budget).collect();
            } else {
                wanted.truncate(budget);
            }
        }
        for at in [middle, hot].into_iter().flatten() {
            if self.in_view(at) {
                wanted.retain(|other| *other != at);
                wanted.insert(0, at);
            }
        }
        wanted
    }

    /// The note that lines are drawn from, and the links that have one: the chosen note's,
    /// or those of the one under the pointer. Two notes that link to each other have one,
    /// and a day has none. `most` keeps the page of a hub from being all lines.
    pub fn lit(&self, most: usize) -> (Option<usize>, HashSet<usize>, Vec<&Link>) {
        let stars = &self.map.stars;
        let about = self.middle().filter(|&at| degree(&stars[at]) > 0);
        let about = about.or(self.hot);
        let (mut near, mut lit) = (HashSet::new(), Vec::new());
        if let Some(at) = about {
            near.insert(at);
            for &link in stars[at].out.iter().chain(&stars[at].into) {
                let link = &self.map.links[link];
                let other = if link.from == at { link.to } else { link.from };
                if near.insert(other)
                    && lit.len() < most
                    && [link.from, link.to].iter().all(|at| self.map.is_on(*at))
                    && (self.in_view(link.from) || self.in_view(link.to))
                {
                    lit.push(link);
                }
            }
        }
        (about, near, lit)
    }

    // ----- Taking a map ------------------------------------------------------------------

    /// Shows another map in the place of the one before, with the same note chosen if it is
    /// still there.
    pub fn take(&mut self, map: Map) {
        self.trail.retain(|note| map.find(note).is_some());
        if self
            .chosen
            .as_deref()
            .is_some_and(|note| map.find(note).is_none())
        {
            self.chosen = self.trail.last().cloned();
        }
        let count = |note: usize| degree(&map.stars[note]);
        let place = |note: usize| match note {
            _ if map.is_on(note) => 0,
            _ if count(note) > 0 => 1,
            _ => 2,
        };
        self.most = (0..map.stars.len()).collect();
        self.most
            .sort_by_key(|note| (place(*note), Reverse(count(*note)), *note));
        self.worth = self.most.partition_point(|note| place(*note) == 0);
        self.days = self.most.partition_point(|note| place(*note) < 2) - self.worth;
        if self.worth == 0 {
            self.expanded = true;
        }
        let mut folders: Vec<(&Path, usize, usize)> = Vec::new();
        for &note in self.on_map() {
            let group = map.stars[note].group.as_path();
            match folders.iter_mut().find(|(folder, ..)| *folder == group) {
                Some((_, _, count)) => *count += 1,
                None => folders.push((group, note, 1)),
            }
        }
        self.leads = folders
            .iter()
            .filter(|(_, _, count)| *count >= FEW)
            .map(|(_, lead, _)| *lead)
            .collect();
        if let Some(only) = &self.only
            && !map.stars.iter().any(|star| star.group == *only)
        {
            self.only = None;
        }
        self.map = Arc::new(map);
        self.seen = vec![Spot::default(); self.map.stars.len()];
        // The places in the map are others now.
        self.circle.clear();
        self.aim = self.focused;
        self.hot = None;
    }

    /// The notes gone through and the folder picked out are followed to where they are now,
    /// until there is a map that has them there.
    pub fn follow(&mut self, follow: impl Fn(&mut PathBuf)) {
        let trail = self.trail.iter_mut();
        trail
            .chain(&mut self.chosen)
            .chain(&mut self.only)
            .for_each(follow);
    }

    // ----- Choosing ----------------------------------------------------------------------

    /// Chooses a note on the map, which stays where it is, or comes nearer if the page is to
    /// be about it.
    pub fn choose(&mut self, note: &Path, focus: bool) {
        match self.trail.iter().position(|before| before == note) {
            // Gone back to: what came after it is no longer the way here.
            Some(at) => self.trail.truncate(at + 1),
            None => self.trail.push(note.to_path_buf()),
        }
        self.chosen = Some(note.to_path_buf());
        self.focus_on(focus);
        self.expanded = self.worth == 0;
        self.hot = None;
    }

    /// Makes the page about the chosen note, or about none.
    fn focus_on(&mut self, on: bool) {
        self.aim = on;
        if on {
            if !self.focused {
                self.came_from = Some(self.wanted);
            }
        } else if self.focused {
            self.wanted = self.came_from.take().unwrap_or(View::WHOLE);
        }
        self.focused = on;
    }

    /// Finds the notes round the chosen one, if that is still to be done, and brings the map
    /// to where they are all in view and as near as they can be. A note with nothing on the
    /// map changes nothing, and the map goes back to how it was.
    pub fn aim(&mut self) {
        if !self.aim || self.page.size.0 <= 0. || self.map.stars.is_empty() {
            return;
        }
        self.aim = false;
        self.circle = self
            .middle()
            .map(|at| {
                std::iter::once(at)
                    .chain(self.map.beside(at))
                    .filter(|note| self.map.is_on(*note))
                    .collect()
            })
            .unwrap_or_default();
        if self.circle.is_empty() {
            self.focus_on(false);
            return;
        }
        let whole = self.frame(View::WHOLE);
        let spots: Vec<(f32, f32)> = self
            .circle
            .iter()
            .map(|note| whole.at(self.map.stars[*note].place))
            .collect();
        let nearest = (NEAR_ENOUGH / self.apart().max(1.)).clamp(1., self.closest());
        self.wanted = View::round(&spots, self.page, nearest);
    }

    /// Steps out: from a note to the map of every note, and from a part of that to the whole.
    /// There it does nothing.
    pub fn step_out(&mut self) -> Out {
        if self.chosen.take().is_some() {
            self.focus_on(false);
            self.hot = None;
            Out::Cleared
        } else if self.only.is_some() || !self.wanted.is_whole() {
            self.only = None;
            self.wanted = View::WHOLE;
            Out::Whole
        } else {
            Out::Nothing
        }
    }

    /// The note that was chosen before this one, or the last while none is.
    pub fn before(&self) -> Option<PathBuf> {
        let back = if self.chosen.is_some() { 2 } else { 1 };
        let at = self.trail.len().checked_sub(back)?;
        self.trail.get(at).cloned()
    }

    /// Shows one folder's notes and fades the others, or shows them all again.
    pub fn pick_folder(&mut self, folder: &Path) {
        self.only = (self.only.as_deref() != Some(folder)).then(|| folder.to_path_buf());
        self.hot = None;
    }

    /// Goes to the next note that way on the page. `false` if there is none.
    pub fn step(&mut self, across: f32, down: f32) -> bool {
        let middle = self.middle();
        let from = self.hot.or(middle).filter(|&at| self.in_view(at));
        let start = from.or_else(|| self.named().first().copied());
        let (x, y) = start.map_or(self.page.centre(), |at| (self.seen[at].x, self.seen[at].y));
        // Among thousands of dots the next is rarely the one wanted, so it is the next
        // of those with a title that is gone to.
        let named = (middle.is_none() && self.worth > CROWDED).then(|| self.named());
        let next = self
            .seen
            .iter()
            .enumerate()
            .filter(|(at, _)| {
                Some(*at) != from
                    && self.in_view(*at)
                    && self.is_on_show(*at)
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
            self.hot = Some(at);
        }
        next.is_some()
    }

    // ----- What is said of it ------------------------------------------------------------

    /// How much is on the map, or in the folder that is picked out on it.
    pub fn count(&self) -> String {
        let stars = &self.map.stars;
        match self.only.as_deref() {
            _ if stars.is_empty() => String::new(),
            Some(only) => {
                let count = stars.iter().filter(|star| star.group == only).count();
                lang::common::notes_in_folders(only.display(), lang::common::notes(count))
            }
            None => format!(
                "{}, {}",
                lang::common::notes(stars.len()),
                lang::common::links(self.map.links.len())
            ),
        }
    }

    /// The folders to pick from under the map: those with the most notes, by name.
    pub fn folders(&self) -> Vec<&Path> {
        let mut named: Vec<(&Path, usize)> = self
            .map
            .groups()
            .into_iter()
            .filter(|(group, _)| !group.as_os_str().is_empty())
            .collect();
        named.sort_by_key(|(_, count)| Reverse(*count));
        named.truncate(FOLDERS);
        named.sort_unstable();
        named.into_iter().map(|(group, _)| group).collect()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::explore::Map;
    use crate::index::Index;
    use crate::library::{Places, scan};

    const PAGE: Page = Page {
        size: (1000., 800.),
        top: 52.,
        foot: 52.,
    };

    #[test]
    fn labels_follow_the_available_space_and_zoom() {
        assert!(label_budget(PAGE, 5000, 1.) < label_budget(PAGE, 5000, 8.));
        assert!(label_budget(PAGE, 60, 1.) < 60);
        let small = Page {
            size: (540., 480.),
            ..PAGE
        };
        assert!(label_budget(PAGE, 60, 1.) > label_budget(small, 60, 1.));
        assert!(label_budget(PAGE, 13, 1.) >= 13);
    }

    #[test]
    fn what_is_under_the_pointer_stays_there_as_the_map_is_zoomed() {
        // Where a place on the map is on the page, from its middle.
        let on_page = |view: View, x: f32| x * view.zoom + view.x;
        let before = View::WHOLE.closer(2., (100., 50.), PAGE.size, 16.);
        let place = (300. - before.x) / before.zoom;
        let after = before.closer(1.5, (300., -40.), PAGE.size, 16.);
        assert!((on_page(after, place) - 300.).abs() < 0.01, "{}", after.x);
        let half = before.towards(after, 0.5);
        assert!((on_page(half, place) - 300.).abs() < 0.01, "{}", half.x);
    }

    #[test]
    fn a_note_and_those_it_is_linked_to_are_all_in_view_and_near() {
        let centre = PAGE.centre();
        let on_page = |view: View, (x, y): (f32, f32)| {
            (
                centre.0 + (x - centre.0) * view.zoom + view.x,
                centre.1 + (y - centre.1) * view.zoom + view.y,
            )
        };
        let spots = [(520., 300.), (700., 380.), (610., 520.)];
        let view = View::round(&spots, PAGE, 3.);
        assert!(view.zoom > 1.5 && view.zoom <= 3., "{}", view.zoom);
        for spot in spots {
            let (x, y) = on_page(view, spot);
            assert!(
                (ROUND.0 - 1. ..=PAGE.size.0 - ROUND.0 + 1.).contains(&x),
                "{x}"
            );
            assert!((PAGE.top..=PAGE.size.1 - PAGE.foot).contains(&y), "{y}");
        }
        // One note alone is brought no nearer than asked, and a wide group no further off
        // than the whole map.
        assert_eq!(View::round(&spots[..1], PAGE, 2.).zoom, 2.);
        let wide = [(5., 60.), (995., 780.)];
        assert!(View::round(&wide, PAGE, 3.) == View::WHOLE);
    }

    #[test]
    fn the_map_is_not_zoomed_or_moved_off_the_page() {
        let out = View::WHOLE.closer(0.2, (200., 100.), PAGE.size, 16.);
        assert!(out == View::WHOLE);
        assert!(View::WHOLE.moved(50., 50., PAGE.size) == View::WHOLE);
        let near = View::WHOLE.closer(100., (0., 0.), PAGE.size, CLOSEST_ZOOM);
        assert_eq!(near.zoom, CLOSEST_ZOOM);
        let moved = near.moved(1e6, -1e6, PAGE.size);
        assert_eq!(moved.x, (CLOSEST_ZOOM - 1.) * 500.);
        assert_eq!(moved.y, -(CLOSEST_ZOOM - 1.) * 400.);
    }

    /// A hub in Work with three notes linked to it, a pair in Home, a note alone and a day
    /// that links to the hub.
    fn looking() -> Exploring {
        let dir = tempfile::tempdir().unwrap();
        for (rel, text) in [
            ("Work/Hub.md", "# Hub\n"),
            ("Work/One.md", "# One\n\nSee [[Hub]].\n"),
            ("Work/Two.md", "# Two\n\nSee [[Hub]].\n"),
            ("Work/Three.md", "# Three\n\nSee [[Hub]].\n"),
            ("Home/Garden.md", "# Garden\n\nSee [[Shed]].\n"),
            ("Home/Shed.md", "# Shed\n"),
            ("Home/Alone.md", "# Alone\n"),
            ("Daily/2026-12-24.md", "Read [[Hub]].\n"),
        ] {
            let path = dir.path().join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let library = scan(dir.path(), Places::default()).unwrap();
        let index = Index::build(&library);
        let mut exploring = Exploring {
            page: PAGE,
            ..Exploring::default()
        };
        exploring.take(Map::new(&library, &index, &Map::default()));
        exploring.lay_out(View::WHOLE);
        exploring
    }

    fn titles(exploring: &Exploring, notes: &[usize]) -> Vec<String> {
        notes.iter().map(|at| exploring.label(*at)).collect()
    }

    #[test]
    fn the_most_linked_come_first_and_those_without_links_are_apart() {
        let exploring = looking();
        assert_eq!((exploring.worth, exploring.days), (6, 1));
        assert_eq!(titles(&exploring, exploring.most_connected())[0], "Hub");
        assert_eq!(titles(&exploring, exploring.without_links()), ["Alone"]);
        assert_eq!(exploring.stands(exploring.most[0]), Stands::First);
        assert_eq!(exploring.count(), "8 notes, 5 links");
        assert_eq!(
            exploring.folders(),
            [Path::new("Daily"), Path::new("Home"), Path::new("Work")]
        );
    }

    #[test]
    fn a_chosen_note_has_those_it_is_linked_to_round_it_and_steps_out_again() {
        let mut exploring = looking();
        exploring.choose(Path::new("Work/One.md"), true);
        exploring.aim();
        assert_eq!(exploring.circle.len(), 2);
        assert!(exploring.focused);
        exploring.lay_out(exploring.wanted);
        let hub = exploring.map.find(Path::new("Work/Hub.md")).unwrap();
        let shed = exploring.map.find(Path::new("Home/Shed.md")).unwrap();
        assert_eq!(exploring.strength(hub, BACK), 1.);
        assert_eq!(exploring.strength(shed, BACK), BACK);
        let (about, near, lit) = exploring.lit(64);
        assert_eq!((about, near.len(), lit.len()), (exploring.middle(), 2, 1));
        assert!(exploring.titled(exploring.wanted.zoom).contains(&hub));

        exploring.choose(Path::new("Work/Hub.md"), true);
        assert_eq!(exploring.before(), Some(PathBuf::from("Work/One.md")));
        // A folder that is picked out does not hide what the note is linked to.
        exploring.pick_folder(Path::new("Home"));
        exploring.aim();
        assert!(exploring.is_on_show(hub));
        assert_eq!(exploring.step_out(), Out::Cleared);
        assert_eq!(exploring.wanted, View::WHOLE);
        assert_eq!(exploring.before(), Some(PathBuf::from("Work/Hub.md")));
        assert_eq!(exploring.step_out(), Out::Whole);
        assert_eq!(exploring.only, None);
        assert_eq!(exploring.step_out(), Out::Nothing);
    }

    #[test]
    fn the_arrows_go_to_the_next_note_that_way() {
        let mut exploring = looking();
        assert!(exploring.step(1., 0.));
        let first = exploring.hot.unwrap();
        let x = |exploring: &Exploring| exploring.seen[exploring.hot.unwrap()].x;
        let was = x(&exploring);
        while exploring.step(1., 0.) {
            assert!(x(&exploring) > was || exploring.hot == Some(first));
        }
        // There is nothing further to the right, and it stays where it is.
        let last = exploring.hot;
        assert!(!exploring.step(1., 0.));
        assert_eq!(exploring.hot, last);
        let spot = exploring.seen[last.unwrap()];
        assert_eq!(exploring.nearest(spot.x + 5., spot.y - 5.), last);
        // A note with no place on the map is never gone to.
        assert!(exploring.map.is_on(last.unwrap()));
    }
}

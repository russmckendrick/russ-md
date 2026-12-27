//! The notes and the links between them, for the Explore page (the plan, section 3.24).
//!
//! [`Map`] is every note, which notes each links to with the line the link is on, and for
//! those on the map a place and a colour for their folder. On the map are the notes with a
//! link, apart from the days: a daily note mentions a little of everything, and a year of
//! them would be most of what there is to see. Notes in one folder are placed near one
//! another, linked notes are drawn together, and they spread out until they fill the map,
//! so that there is room for a title beside each. The places depend on nothing but the
//! notes, and a map made from an earlier one starts from its places, so that the map does
//! not rearrange itself each time a note is saved.
//!
//! Making one reads every note's text in memory, so it runs off the main thread.

use std::collections::{BTreeMap, HashMap};
use std::f32::consts::PI;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

use crate::index::Index;
use crate::library::{INBOX_FOLDER, Library};
use crate::links;
use crate::note::plain_line;
use crate::terrain::PLAIN;

/// How many times the notes are moved to settle a new map, one that has places for most of
/// them from the map before, and one where only a few have changed.
const SETTLE: usize = 160;
const RESETTLE: usize = 60;
const ADJUST: usize = 30;
/// How near two notes can be before they push one another away, in one folder and in two.
/// Most push on others, and that is what spreads them over the whole of the map.
const APART: f32 = 1.45;
const FOLDERS_APART: f32 = 2.;
/// How much of the map there is for each note. More than they need leaves gaps between the
/// folders.
const ROOM: f32 = 1.2;
/// How far apart two linked notes would like to be.
const LINKED: f32 = 1.1;
/// The most a link pulls, however long it is: as far as this from where it would be. A pull
/// that grew with the distance would bring a large map down to a knot in its middle.
const PULLED: f32 = 1.8;
/// From how many notes the map is evened out: the notes are spread over it by how many there
/// are on each side of them, this much of the way, and then find room once more.
const MANY: usize = 80;
const EVEN: f32 = 0.75;
/// How strongly a note is held to the middle of its folder's notes, and how much more so
/// one with many links, so that the notes round it are on every side.
const HOME: f32 = 0.045;
const HUB: f32 = 0.35;
/// How near the edge of the map a note can be before it is pushed back.
const EDGE: f32 = 0.5;
/// How much more room the most linked notes have than one with a single link. Their titles
/// are larger.
const LARGER: f32 = 0.045;
const UNEVEN: f32 = 0.12;
/// How much of a push a note takes that had a place on the map before.
const KEEP: f32 = 0.25;
/// How long a line shown for a link is, in characters, and how much of it comes before
/// the link.
const LINE: usize = 140;
const LEAD: usize = 50;

/// One note on the map.
#[derive(Clone, Debug, PartialEq)]
pub struct Star {
    pub rel: PathBuf,
    pub title: String,
    /// The folder at the top of the notes folder it is in, or an empty path.
    pub group: PathBuf,
    /// It is the note for a day.
    pub daily: bool,
    /// Its place, from -1 to 1 each way, if it is on the map ([`Map::is_on`]).
    pub place: (f32, f32),
    /// The links in it, and the links to it, as places in [`Map::links`].
    pub out: Vec<usize>,
    pub into: Vec<usize>,
}

/// One note linking to another. Several links between the same two are one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub from: usize,
    pub to: usize,
    /// The words the first of them is in, without the markdown's marks.
    pub line: String,
}

// Only opaque identifiers, neighbourhood fingerprints and coordinates go to disk.
// A different hash implementation or layout version simply gives a cold start.
fn key(value: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    value.hash(&mut h);
    h.finish()
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
struct Position {
    neighbours: u64,
    xy: (f32, f32),
}
type Positions = HashMap<u64, Position>;

/// What one map leaves for the next to start from.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq)]
struct Kept {
    /// By note.
    places: Positions,
    /// By folder.
    colours: HashMap<u64, usize>,
}

fn read_kept(path: &Path) -> Option<Kept> {
    let bytes = std::fs::read(path).ok()?;
    let kept: Kept = serde_json::from_slice(&bytes).ok()?;
    kept.places
        .values()
        .all(|p| p.xy.0.abs() <= 1.001 && p.xy.1.abs() <= 1.001)
        .then_some(kept)
}

fn write_kept(path: &Path, kept: &Kept) {
    // Concurrent windows in this process share write_atomic's temporary filename.
    static WRITER: std::sync::Mutex<()> = std::sync::Mutex::new(());
    if let Some(parent) = path.parent()
        && let Ok(bytes) = serde_json::to_vec(kept)
        && let Ok(_guard) = WRITER.lock()
        && std::fs::create_dir_all(parent).is_ok()
    {
        let _ = crate::fs::write_atomic(path, &bytes);
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Map {
    /// In the order of the notes folder's scan: newest edit first.
    pub stars: Vec<Star>,
    pub links: Vec<Link>,
    by_rel: HashMap<PathBuf, usize>,
    /// Which of the map's colours each folder at the top of the notes folder has.
    colours: HashMap<PathBuf, usize>,
    kept: Kept,
    // In memory only. A missing entry denotes an unread note.
    sources: Vec<Option<u64>>,
    root: PathBuf,
}

impl Map {
    /// The map of the notes a scan found and the index read, starting from the places of
    /// the map `before`.
    pub fn new(library: &Library, index: &Index, before: &Map) -> Map {
        Self::build(library, index, before, None, |_| true)
    }

    /// Publish a usable large map while the layout settles. Returning false
    /// cancels refinement. Call on a worker, including cache access.
    pub fn progressive(
        library: &Library,
        index: &Index,
        before: &Map,
        cache: &Path,
        preview: impl FnMut(Map) -> bool,
    ) -> Map {
        let path = cache.join(format!("explore-v2-{:016x}.json", key(&library.root)));
        Self::build(library, index, before, Some(&path), preview)
    }

    fn build(
        library: &Library,
        index: &Index,
        before: &Map,
        cache: Option<&Path>,
        preview: impl FnMut(Map) -> bool,
    ) -> Map {
        let mut stars: Vec<Star> = library
            .notes
            .iter()
            .map(|note| Star {
                rel: note.rel.clone(),
                title: note.title.clone(),
                group: group_of(&note.rel),
                daily: note.daily.is_some(),
                place: (0., 0.),
                out: Vec::new(),
                into: Vec::new(),
            })
            .collect();
        let by_rel: HashMap<PathBuf, usize> = stars
            .iter()
            .enumerate()
            .map(|(at, star)| (star.rel.clone(), at))
            .collect();
        let texts: HashMap<&Path, &str> = index.texts().collect();
        let mut links = Vec::new();
        let mut sources = vec![None; stars.len()];
        // A change to the set of names can resolve a formerly missing or
        // ambiguous target anywhere. Re-resolve all links in that case.
        let same_names = before.root == library.root
            && before.by_rel.len() == by_rel.len()
            && by_rel.keys().all(|rel| before.by_rel.contains_key(rel));
        for from in 0..stars.len() {
            let rel = &stars[from].rel;
            let Some(&text) = texts.get(rel.as_path()) else {
                continue;
            };
            sources[from] = Some(key(text));
            let previous = if same_names {
                before
                    .find(rel)
                    .filter(|&old| before.sources[old] == sources[from])
            } else {
                None
            };
            let outgoing: Vec<_> = if let Some(old) = previous {
                before
                    .links_to(old)
                    .map(|(to, link)| (by_rel[&before.stars[to].rel], link.line.clone()))
                    .collect()
            } else {
                linked_from(index, rel, text)
                    .into_iter()
                    .filter_map(|(rel, at)| Some((*by_rel.get(rel)?, line_round(text, at))))
                    .collect()
            };
            for (to, line) in outgoing {
                stars[from].out.push(links.len());
                stars[to].into.push(links.len());
                links.push(Link { from, to, line });
            }
        }
        let mut map = Map {
            stars,
            links,
            by_rel,
            colours: HashMap::new(),
            kept: Kept::default(),
            sources,
            root: library.root.clone(),
        };
        let disk;
        let previous = if (cache.is_none() || before.root == library.root)
            && !(before.kept.places.is_empty() && before.kept.colours.is_empty())
        {
            &before.kept
        } else {
            disk = cache.and_then(read_kept).unwrap_or_default();
            &disk
        };
        map.colour(&previous.colours);
        map.settle(&previous.places, cache.is_some(), preview);
        if let Some(path) = cache
            && !map.kept.places.is_empty()
            && &map.kept != previous
        {
            write_kept(path, &map.kept);
        }
        map
    }

    pub fn find(&self, rel: &Path) -> Option<usize> {
        self.by_rel.get(rel).copied()
    }

    /// Whether a note is on the map: it is linked to another, and is not the note for a day.
    pub fn is_on(&self, at: usize) -> bool {
        let star = &self.stars[at];
        !star.daily && !(star.out.is_empty() && star.into.is_empty())
    }

    /// Which of the map's colours a folder at the top of the notes folder has, as a place in
    /// [`crate::theme::ThemeTokens::map_dots`].
    pub fn colour_of(&self, group: &Path) -> usize {
        self.colours.get(group).copied().unwrap_or(PLAIN)
    }

    /// The notes that `at` links to, each with the link, in the order they are in it.
    pub fn links_to(&self, at: usize) -> impl Iterator<Item = (usize, &Link)> {
        self.stars[at]
            .out
            .iter()
            .map(|link| (self.links[*link].to, &self.links[*link]))
    }

    /// The notes that link to `at`, each with the link. The days come after the other
    /// notes, since a note that was given a title says more about this one, and within
    /// each the newest edit is first.
    pub fn links_here(&self, at: usize) -> Vec<(usize, &Link)> {
        let mut here: Vec<_> = self.stars[at]
            .into
            .iter()
            .map(|link| (self.links[*link].from, &self.links[*link]))
            .collect();
        here.sort_by_key(|(from, _)| (self.stars[*from].daily, *from));
        here
    }

    /// The notes at the other end of any link of `at`, each once.
    pub fn beside(&self, at: usize) -> impl Iterator<Item = usize> {
        let star = &self.stars[at];
        star.out.iter().map(|link| self.links[*link].to).chain(
            star.into
                .iter()
                .map(|link| self.links[*link].from)
                .filter(|from| !star.out.iter().any(|link| self.links[*link].to == *from)),
        )
    }

    /// The folders at the top of the notes folder, by name, with how many notes each has.
    pub fn groups(&self) -> BTreeMap<&Path, usize> {
        let mut groups = BTreeMap::new();
        for star in &self.stars {
            *groups.entry(star.group.as_path()).or_default() += 1;
        }
        groups
    }

    /// Gives each folder a colour. One that had a colour keeps it, whatever happens to the
    /// others, so that a folder is known by it. The rest have the colours fewest have, those
    /// with most notes on the map first. The Inbox, the days and notes in no folder are not
    /// a subject, and have the plain one.
    fn colour(&mut self, before: &HashMap<u64, usize>) {
        let mut folders: HashMap<&Path, (usize, usize)> = HashMap::new();
        let mut plain = vec![Path::new(""), Path::new(INBOX_FOLDER)];
        for (at, star) in self.stars.iter().enumerate() {
            let count = folders.entry(&star.group).or_default();
            count.0 += usize::from(self.is_on(at));
            count.1 += 1;
            if star.daily && !plain.contains(&star.group.as_path()) {
                plain.push(&star.group);
            }
        }
        let mut folders: Vec<(&Path, (usize, usize))> = folders
            .into_iter()
            .filter(|(folder, _)| !plain.contains(folder))
            .collect();
        folders.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        let mut used = [0usize; PLAIN];
        let mut colours = HashMap::new();
        for (folder, _) in &folders {
            if let Some(&colour) = before.get(&key(folder)).filter(|colour| **colour < PLAIN) {
                used[colour] += 1;
                colours.insert(folder.to_path_buf(), colour);
            }
        }
        for (folder, _) in &folders {
            if !colours.contains_key(*folder) {
                let least = (0..PLAIN).min_by_key(|colour| used[*colour]).unwrap_or(0);
                used[least] += 1;
                colours.insert(folder.to_path_buf(), least);
            }
        }
        self.kept.colours = colours
            .iter()
            .map(|(folder, colour)| (key(folder.as_path()), *colour))
            .collect();
        self.colours = colours;
    }

    /// Finds a place for every note on the map.
    fn settle(
        &mut self,
        before: &Positions,
        progressive: bool,
        mut preview: impl FnMut(Map) -> bool,
    ) {
        let on: Vec<usize> = (0..self.stars.len()).filter(|at| self.is_on(*at)).collect();
        if on.is_empty() {
            return;
        }
        let mut nth = vec![usize::MAX; self.stars.len()];
        for (place, &at) in on.iter().enumerate() {
            nth[at] = place;
        }
        let ids: Vec<u64> = on.iter().map(|at| key(&self.stars[*at].rel)).collect();
        let links: Vec<(usize, usize)> = self
            .links
            .iter()
            .map(|link| (nth[link.from], nth[link.to]))
            .filter(|(from, to)| *from != usize::MAX && *to != usize::MAX)
            .collect();
        // The places depend on what a note is linked to, and not on the order of the scan,
        // titles or excerpts.
        let mut beside = vec![Vec::new(); on.len()];
        for &(from, to) in &links {
            beside[from].push((true, ids[to]));
            beside[to].push((false, ids[from]));
        }
        let signatures: Vec<u64> = beside
            .into_iter()
            .map(|mut beside| {
                beside.sort_unstable();
                key(beside)
            })
            .collect();
        let old: Vec<Option<&Position>> = ids.iter().map(|id| before.get(id)).collect();
        let changed: Vec<bool> = old
            .iter()
            .zip(&signatures)
            .map(|(old, now)| old.is_none_or(|old| old.neighbours != *now))
            .collect();
        let moved = changed.iter().filter(|changed| **changed).count();
        let known = old.iter().flatten().count();

        let mut folders: Vec<&Path> = on
            .iter()
            .map(|at| self.stars[*at].group.as_path())
            .collect();
        folders.sort_unstable();
        folders.dedup();
        let folder = on
            .iter()
            .map(|at| folders.partition_point(|other| *other < self.stars[*at].group.as_path()))
            .collect();
        let mut layout = Layout::new(folder, links, &ids);
        let mut show = |map: &Map, at: &[(f32, f32)]| {
            let mut early = map.clone();
            for (&note, place) in on.iter().zip(at) {
                early.stars[note].place = *place;
            }
            preview(early)
        };
        // The first look at a large map is after a few turns, and it settles from there.
        let early = progressive && moved >= 256;
        let mut turned = |turn: usize, layout: &Layout| {
            !early || !matches!(turn, 6 | 48) || show(self, &layout.places())
        };
        if moved > 0 {
            let all = moved * 3 > on.len();
            let done = if known * 2 <= on.len() {
                // Where each folder goes makes most of the difference, and for a few notes
                // it costs nothing to try some ways and take the best.
                let tries = match on.len() {
                    0..=80 => 32,
                    81..=255 => 8,
                    _ => 1,
                };
                let mut best: Option<(f32, Layout)> = None;
                let mut done = true;
                for attempt in 0..tries {
                    let mut layout = layout.clone();
                    layout.start(attempt);
                    done = layout.run(SETTLE, 1., &mut turned);
                    if !done {
                        break;
                    }
                    let cost = layout.cost();
                    if best.as_ref().is_none_or(|(least, _)| cost < *least) {
                        best = Some((cost, layout));
                    }
                }
                if let Some((_, best)) = best {
                    layout = best;
                }
                layout.fill();
                if done && on.len() > MANY {
                    layout.even();
                    layout.run(ADJUST, 0.5, &mut |_, _| true);
                    layout.fill();
                }
                done
            } else {
                layout.go_on(&old, &changed, all);
                let done = layout.run(if all { RESETTLE } else { ADJUST }, 1., &mut turned);
                if all {
                    layout.fill();
                }
                done
            };
            if !done {
                return;
            }
        }
        let places = if moved > 0 {
            layout.places()
        } else {
            old.iter().flatten().map(|old| old.xy).collect()
        };
        for (&note, place) in on.iter().zip(&places) {
            self.stars[note].place = *place;
        }
        self.kept.places = ids
            .into_iter()
            .zip(
                signatures
                    .into_iter()
                    .zip(places)
                    .map(|(neighbours, xy)| Position { neighbours, xy }),
            )
            .collect();
    }
}

/// The notes on the map while they find their places.
///
/// The map is a square with an area of [`ROOM`] for each note, and `at` is from its middle. The
/// page is wider than it is high, so on it notes come out further apart across than down,
/// which is the way their titles run.
#[derive(Clone)]
struct Layout {
    at: Vec<(f32, f32)>,
    half: f32,
    /// Which folder each note is in, and how many notes each folder has.
    folder: Vec<usize>,
    sizes: Vec<usize>,
    links: Vec<(usize, usize)>,
    /// How strongly each of a note's links pulls it, and how much room it has.
    hold: Vec<f32>,
    room: Vec<f32>,
    /// How strongly it is held to the middle of its folder.
    home: Vec<f32>,
    /// How much of a push each note takes, or 0 for one that stays where it is.
    give: Vec<f32>,
}

/// An angle that spreads what is put round a place evenly, however many there are.
const GOLDEN: f32 = 2.399_963;

impl Layout {
    fn new(folder: Vec<usize>, links: Vec<(usize, usize)>, ids: &[u64]) -> Layout {
        let count = folder.len();
        let mut sizes = vec![0; folder.iter().max().map_or(0, |last| last + 1)];
        for folder in &folder {
            sizes[*folder] += 1;
        }
        let mut degree = vec![0usize; count];
        for &(from, to) in &links {
            degree[from] += 1;
            degree[to] += 1;
        }
        Layout {
            at: vec![(0., 0.); count],
            half: (count as f32 * ROOM).sqrt() / 2.,
            folder,
            sizes,
            links,
            hold: degree
                .iter()
                .map(|degree| 0.26 / ((*degree).max(1) as f32).powf(0.8))
                .collect(),
            // No two have quite the same room, or they would stand in rows.
            room: degree
                .iter()
                .zip(ids)
                .map(|(degree, id)| {
                    1. + LARGER * (*degree).min(8) as f32 + UNEVEN * ((id % 101) as f32 / 50. - 1.)
                })
                .collect(),
            home: degree
                .iter()
                .map(|degree| HOME * (1. + HUB * (*degree).min(8) as f32))
                .collect(),
            give: vec![1.; count],
        }
    }

    /// From -1 to 1 each way.
    fn places(&self) -> Vec<(f32, f32)> {
        self.at
            .iter()
            .map(|(x, y)| (x / self.half, y / self.half))
            .collect()
    }

    /// Puts each folder's notes together in a round patch: the largest in the middle and
    /// each other where it is clear of those before it and near the ones it is linked to.
    /// Each `attempt` has them the other way round, or with another in the middle.
    fn start(&mut self, attempt: usize) {
        let mut order: Vec<usize> = (0..self.sizes.len()).collect();
        order.sort_by_key(|folder| (std::cmp::Reverse(self.sizes[*folder]), *folder));
        let first = (attempt / 4) % order.len().max(1);
        order[..=first].rotate_right(1);
        let mut between: HashMap<(usize, usize), f32> = HashMap::new();
        for &(from, to) in &self.links {
            let (a, b) = (self.folder[from], self.folder[to]);
            if a != b {
                *between.entry((a, b)).or_default() += 1.;
                *between.entry((b, a)).or_default() += 1.;
            }
        }
        let lean = attempt as f32 * GOLDEN;
        let mut patches: Vec<(usize, (f32, f32), f32)> = Vec::new();
        for folder in order {
            let size = (self.sizes[folder] as f32 / PI).sqrt();
            let mut best: Option<(f32, (f32, f32))> = None;
            let mut since = 0;
            for step in 0..6000 {
                let turn = step as f32 * 0.35 + lean;
                let out = step as f32 * 0.04;
                let place = (turn.cos() * out, turn.sin() * out);
                let clear = patches.iter().all(|(_, other, across)| {
                    (place.0 - other.0).hypot(place.1 - other.1) >= size + across
                });
                if clear {
                    let pull: f32 = patches
                        .iter()
                        .map(|(other, at, _)| {
                            let links = between.get(&(folder, *other)).copied().unwrap_or(0.);
                            links * (place.0 - at.0).hypot(place.1 - at.1)
                        })
                        .sum();
                    let cost = pull + out * (1. + self.sizes[folder] as f32 * 0.5);
                    if best.is_none_or(|(least, _)| cost < least) {
                        best = Some((cost, place));
                    }
                }
                since += usize::from(best.is_some());
                if since > 120 {
                    break;
                }
            }
            let place = best.map_or((0., 0.), |(_, place)| place);
            patches.push((folder, place, size));
        }
        let mut middles = vec![(0., 0.); self.sizes.len()];
        for (folder, place, _) in patches {
            middles[folder] = place;
        }
        let mut nth = vec![0usize; self.sizes.len()];
        for (at, &folder) in self.at.iter_mut().zip(&self.folder) {
            let turn = nth[folder] as f32 * GOLDEN + lean;
            let out = ((nth[folder] as f32 + 0.5) / PI).sqrt();
            nth[folder] += 1;
            let (x, y) = middles[folder];
            *at = (
                (x + turn.cos() * out).clamp(-self.half, self.half),
                (y + turn.sin() * out).clamp(-self.half, self.half),
            );
        }
    }

    /// From the places most of the notes had. A new one starts between the notes it is
    /// linked to, or in its folder. Unless `all` can move, only what changed does.
    fn go_on(&mut self, old: &[Option<&Position>], changed: &[bool], all: bool) {
        let half = self.half;
        for (at, old) in self.at.iter_mut().zip(old) {
            if let Some(old) = old {
                *at = (old.xy.0 * half, old.xy.1 * half);
            }
        }
        let mean = |places: &mut dyn Iterator<Item = (f32, f32)>| {
            let (mut sum, mut count) = ((0., 0.), 0.);
            for (x, y) in places {
                sum = (sum.0 + x, sum.1 + y);
                count += 1.;
            }
            (count > 0.).then(|| (sum.0 / count, sum.1 / count))
        };
        for note in 0..self.at.len() {
            self.give[note] = match (old[note], changed[note] || all) {
                (_, false) => 0.,
                (Some(_), true) => KEEP,
                (None, true) => 1.,
            };
            if old[note].is_some() {
                continue;
            }
            let start = mean(
                &mut self
                    .links
                    .iter()
                    .filter_map(|&(from, to)| match note {
                        _ if note == from => Some(to),
                        _ if note == to => Some(from),
                        _ => None,
                    })
                    .filter(|other| old[*other].is_some())
                    .map(|other| self.at[other]),
            )
            .or_else(|| {
                mean(
                    &mut (0..self.at.len())
                        .filter(|other| {
                            old[*other].is_some() && self.folder[*other] == self.folder[note]
                        })
                        .map(|other| self.at[other]),
                )
            })
            .unwrap_or_default();
            let turn = note as f32 * GOLDEN;
            self.at[note] = (start.0 + turn.cos() * 0.4, start.1 + turn.sin() * 0.4);
        }
    }

    /// Moves the notes this many times, by up to `heat` and each time by less. `turned` is
    /// told before each and can stop it, and then this is false.
    fn run(
        &mut self,
        turns: usize,
        heat: f32,
        turned: &mut impl FnMut(usize, &Layout) -> bool,
    ) -> bool {
        let count = self.at.len();
        // Notes are looked up by the square they are in, so that each is only held up
        // against the ones near it.
        let square = FOLDERS_APART * (1. + LARGER * 8. + UNEVEN);
        let across = (2. * self.half / square).ceil().max(1.) as usize;
        let in_square =
            |place: f32| (((place + self.half) / square).max(0.) as usize).min(across - 1);
        let mut starts = vec![0usize; across * across + 1];
        let mut order = vec![0usize; count];
        let mut push = vec![(0f32, 0f32); count];
        for turn in 0..turns {
            if !turned(turn, self) {
                return false;
            }
            let cool = heat * (1. - turn as f32 / turns as f32);
            starts.fill(0);
            let cell = |(x, y): (f32, f32)| in_square(y) * across + in_square(x);
            for at in &self.at {
                starts[cell(*at) + 1] += 1;
            }
            for square in 1..starts.len() {
                starts[square] += starts[square - 1];
            }
            let mut next = starts.clone();
            for (note, at) in self.at.iter().enumerate() {
                let place = &mut next[cell(*at)];
                order[*place] = note;
                *place += 1;
            }
            let mut middles = vec![(0f32, 0f32); self.sizes.len()];
            for (at, folder) in self.at.iter().zip(&self.folder) {
                middles[*folder].0 += at.0 / self.sizes[*folder] as f32;
                middles[*folder].1 += at.1 / self.sizes[*folder] as f32;
            }
            for note in 0..count {
                if self.give[note] == 0. {
                    continue;
                }
                let (x, y) = self.at[note];
                let mut pushed = (0f32, 0f32);
                let (column, row) = (in_square(x), in_square(y));
                for row in row.saturating_sub(1)..(row + 2).min(across) {
                    for column in column.saturating_sub(1)..(column + 2).min(across) {
                        let cell = row * across + column;
                        for &near in &order[starts[cell]..starts[cell + 1]] {
                            if near == note {
                                continue;
                            }
                            let apart = if self.folder[near] == self.folder[note] {
                                APART
                            } else {
                                FOLDERS_APART
                            } * (self.room[near] + self.room[note])
                                / 2.;
                            let (dx, dy) = (x - self.at[near].0, y - self.at[near].1);
                            let far = dx.hypot(dy);
                            if far >= apart {
                                continue;
                            }
                            // Two on one spot are parted by which comes first.
                            let (dx, dy, far) = if far < 1e-4 {
                                let turn = note as f32 * GOLDEN;
                                (turn.cos() * 0.01, turn.sin() * 0.01, 0.01)
                            } else {
                                (dx, dy, far)
                            };
                            let force = (1. - far / apart) * 0.42 / far;
                            pushed.0 += dx * force;
                            pushed.1 += dy * force;
                        }
                    }
                }
                // In the middle half of its folder a note is at home already.
                let (mx, my) = middles[self.folder[note]];
                let (dx, dy) = (mx - x, my - y);
                let far = dx.hypot(dy);
                let across = (self.sizes[self.folder[note]] as f32 * ROOM / PI).sqrt();
                let out = (far - 0.5 * across).clamp(0., 4.);
                let home = self.home[note] * (0.3 + 0.7 * cool) * out / far.max(0.001);
                pushed.0 += dx * home;
                pushed.1 += dy * home;
                for (place, pushed) in [(x, &mut pushed.0), (y, &mut pushed.1)] {
                    let near = EDGE - (self.half - place.abs());
                    if near > 0. {
                        *pushed -= place.signum() * near * 0.5;
                    }
                }
                push[note] = pushed;
            }
            let pull = 0.35 + 0.65 * cool;
            for &(from, to) in &self.links {
                let (a, b) = (self.at[from], self.at[to]);
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let far = dx.hypot(dy);
                if far <= LINKED {
                    continue;
                }
                // A note with many links is not dragged about by each of them.
                let part = (far - LINKED).min(PULLED) / far * pull;
                push[from].0 += dx * part * self.hold[from];
                push[from].1 += dy * part * self.hold[from];
                push[to].0 -= dx * part * self.hold[to];
                push[to].1 -= dy * part * self.hold[to];
            }
            let most = 0.04 + 0.8 * cool;
            for ((at, push), give) in self.at.iter_mut().zip(&push).zip(&self.give) {
                if *give == 0. {
                    continue;
                }
                let far = push.0.hypot(push.1);
                let part = if far > most { most / far } else { 1. } * give;
                at.0 += push.0 * part;
                at.1 += push.1 * part;
                // The corners of the map are round, as its hills are.
                let out = (at.0 / self.half).powi(4) + (at.1 / self.half).powi(4);
                if out > 1. {
                    let back = out.powf(-0.25);
                    at.0 *= back;
                    at.1 *= back;
                }
            }
        }
        true
    }

    /// Stretches the places to the edges of the map. A few notes in a row stay in a row.
    fn fill(&mut self) {
        for side in [0, 1] {
            let of = |at: &(f32, f32)| if side == 0 { at.0 } else { at.1 };
            let least = self.at.iter().map(of).fold(f32::MAX, f32::min);
            let most = self.at.iter().map(of).fold(f32::MIN, f32::max);
            let middle = (least + most) / 2.;
            let part = 2. * self.half / (most - least).max(self.half * 0.7);
            for at in &mut self.at {
                let place = (of(at) - middle) * part;
                if side == 0 {
                    at.0 = place;
                } else {
                    at.1 = place;
                }
            }
        }
    }

    /// Spreads the notes over the map, each part of the way to where it would be if as many
    /// were between any two lines as between any others. Their order does not change.
    fn even(&mut self) {
        let count = self.at.len();
        for side in [0, 1] {
            let of = |at: &(f32, f32)| if side == 0 { at.0 } else { at.1 };
            let mut order: Vec<usize> = (0..count).collect();
            order.sort_by(|a, b| of(&self.at[*a]).total_cmp(&of(&self.at[*b])));
            for (rank, note) in order.into_iter().enumerate() {
                let even = ((rank as f32 + 0.5) / count as f32 * 2. - 1.) * self.half;
                let place = of(&self.at[note]) * (1. - EVEN) + even * EVEN;
                if side == 0 {
                    self.at[note].0 = place;
                } else {
                    self.at[note].1 = place;
                }
            }
        }
    }

    /// How far this is from a good map: links that are long, and notes that are not next
    /// to the others in their folder.
    fn cost(&self) -> f32 {
        let count = self.at.len();
        let apart =
            |a: usize, b: usize| (self.at[a].0 - self.at[b].0).hypot(self.at[a].1 - self.at[b].1);
        let long: f32 = self.links.iter().map(|&(from, to)| apart(from, to)).sum();
        let mut strays = 0.;
        for note in 0..count {
            let others = self.sizes[self.folder[note]] - 1;
            if others == 0 {
                continue;
            }
            let (mut own, mut other) = (f32::MAX, f32::MAX);
            for near in (0..count).filter(|near| *near != note) {
                let far = apart(note, near);
                if self.folder[near] == self.folder[note] {
                    own = own.min(far);
                } else {
                    other = other.min(far);
                }
            }
            strays += (own / other.max(0.1) - 0.8).max(0.);
        }
        long / self.links.len().max(1) as f32 + 1.5 * strays / count as f32
    }
}

/// The notes that the note at `rel` links to, each once with where in its text the first
/// link to it is, in the order they are in it.
pub fn linked_from<'a>(index: &'a Index, rel: &Path, text: &str) -> Vec<(&'a Path, usize)> {
    let mut found: Vec<(&Path, usize)> = Vec::new();
    for link in links::find(text) {
        let target = &text[link.target.clone()];
        if target.trim().is_empty() {
            continue;
        }
        if let Some(to) = index.names().resolve(rel, target)
            && to != rel
            && !found.iter().any(|(known, _)| *known == to)
        {
            found.push((to, link.range.start));
        }
    }
    found
}

/// A note at the other end of a link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Linked {
    pub note: PathBuf,
    pub title: String,
    /// The folder at the top of the notes folder that it is in, for its colour.
    pub group: PathBuf,
    /// The line of it that the link to this note is on, if it is one that links here.
    pub line: Option<usize>,
    /// Each links to the other.
    pub both: bool,
}

/// The notes that link to one, and those it links to. A note that does both is with the
/// second, as on the Explore page.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Around {
    pub sides: [Vec<Linked>; 2],
}

impl Around {
    /// `text` is what the note at `note` says now, which may be more than is saved.
    pub fn of(note: &Path, text: &str, index: &Index) -> Around {
        let mut here: Vec<Linked> = Vec::new();
        for link in index.backlinks(note) {
            // Several links in one note are one line on the picture.
            if here.last().is_some_and(|last| last.note == link.from) {
                continue;
            }
            here.push(Linked {
                group: group_of(&link.from),
                note: link.from,
                title: link.title,
                line: Some(link.line),
                both: false,
            });
        }
        let out: Vec<Linked> = linked_from(index, note, text)
            .into_iter()
            .map(|(to, _)| Linked {
                group: group_of(to),
                note: to.to_path_buf(),
                title: index.title(to).unwrap_or_default().to_owned(),
                line: None,
                both: here.iter().any(|link| link.note == to),
            })
            .collect();
        here.retain(|link| !out.iter().any(|other| other.note == link.note));
        Around { sides: [here, out] }
    }

    pub fn is_empty(&self) -> bool {
        self.sides.iter().all(Vec::is_empty)
    }
}

/// The folder at the top of the notes folder that a note is in.
pub fn group_of(rel: &Path) -> PathBuf {
    let mut parts = rel.components();
    match (parts.next(), parts.next()) {
        (Some(first), Some(_)) => PathBuf::from(first.as_os_str()),
        _ => PathBuf::new(),
    }
}

/// The words round a link, without the marks of the markdown, cut down if there are many.
fn line_round(text: &str, at: usize) -> String {
    let start = text[..at].rfind('\n').map_or(0, |end| end + 1);
    let end = text[at..].find('\n').map_or(text.len(), |end| at + end);
    let mut from = start;
    if text[start..at].chars().count() > LEAD {
        // From the start of the sentence if that is near, and otherwise from a word.
        let near = text[start..at]
            .char_indices()
            .rev()
            .nth(LEAD)
            .map_or(start, |(back, _)| start + back);
        from = text[near..at]
            .rfind(". ")
            .map(|back| near + back + 2)
            .or_else(|| text[near..at].find(' ').map(|on| near + on + 1))
            .unwrap_or(at);
        // Not from the middle of another link.
        if let Some(open) = text[start..from].rfind("[[").map(|open| start + open)
            && !text[open..from].contains("]]")
        {
            from = open;
        }
    }
    let plain = plain_line(&text[from..end]);
    let mut line: String = plain.chars().take(LINE).collect();
    if line.len() < plain.len() {
        line.truncate(line.trim_end().len());
        line.push('…');
    }
    if from > start && !text[start..from].trim_end().ends_with('.') {
        line.insert(0, '…');
    }
    line
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used)]
mod tests {
    use std::fs;
    use std::time::Instant;

    use super::*;

    fn folder(notes: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("a temporary folder");
        for (rel, text) in notes {
            let path = dir.path().join(rel);
            fs::create_dir_all(path.parent().expect("a folder")).expect("made");
            fs::write(path, text).expect("written");
        }
        dir
    }

    fn map_of(root: &Path, before: &Map) -> Map {
        let library = crate::library::scan(root, crate::library::Places::default()).expect("read");
        let index = Index::build(&library);
        Map::new(&library, &index, before)
    }

    fn titles(map: &Map, notes: impl IntoIterator<Item = usize>) -> Vec<&str> {
        let mut titles: Vec<&str> = notes
            .into_iter()
            .map(|at| map.stars[at].title.as_str())
            .collect();
        titles.sort_unstable();
        titles
    }

    const NOTES: &[(&str, &str)] = &[
        (
            "Work/Kickoff.md",
            "# Kickoff\n\nThe money is in [[Budget]] and again in [[Budget]].\n- See **[[Risks|the risks]]**\n\n`[[Alone]]` and [[Nowhere]] and [[Kickoff]]\n",
        ),
        ("Work/Budget.md", "# Budget\n\nFor [[Kickoff]].\n"),
        ("Ideas/Risks.md", "# Risks\n\nNothing yet.\n"),
        ("Alone.md", "# Alone\n\nNo links.\n"),
    ];

    #[test]
    fn links_are_between_two_notes_that_exist_and_are_counted_once() {
        let dir = folder(NOTES);
        let map = map_of(dir.path(), &Map::default());
        let kickoff = map.find(Path::new("Work/Kickoff.md")).expect("there");
        let alone = map.find(Path::new("Alone.md")).expect("there");
        assert_eq!(map.links.len(), 3);
        assert_eq!(
            titles(&map, map.links_to(kickoff).map(|(to, _)| to)),
            ["Budget", "Risks"]
        );
        assert_eq!(
            titles(
                &map,
                map.links_here(kickoff).into_iter().map(|(from, _)| from)
            ),
            ["Budget"]
        );
        assert_eq!(map.beside(kickoff).count(), 2);
        assert_eq!(map.beside(alone).count(), 0);
    }

    #[test]
    fn a_link_comes_with_the_words_round_it() {
        let dir = folder(NOTES);
        let map = map_of(dir.path(), &Map::default());
        let kickoff = map.find(Path::new("Work/Kickoff.md")).expect("there");
        let lines: Vec<&str> = map
            .links_to(kickoff)
            .map(|(_, link)| link.line.as_str())
            .collect();
        assert_eq!(
            lines,
            [
                "The money is in Budget and again in Budget.",
                "See the risks"
            ]
        );
    }

    #[test]
    fn a_long_line_is_cut_down_round_the_link() {
        let long = format!(
            "{} Then é it was [[Budget]] {}",
            "word ".repeat(40),
            "after ".repeat(60)
        );
        let line = line_round(&long, long.find("[[").expect("a link"));
        assert!(line.starts_with('…'), "{line}");
        assert!(line.contains("it was Budget after"), "{line}");
        assert!(line.ends_with('…'), "{line}");
        assert!(line.chars().count() <= LINE + 2, "{line}");

        let sentences = format!(
            "{}. The one that counts has [[Budget]].",
            "word ".repeat(30)
        );
        let line = line_round(&sentences, sentences.find("[[").expect("a link"));
        assert_eq!(line, "The one that counts has Budget.");

        let two = format!(
            "{}the money is in [[Budget 2027]] and what we agreed to leave out is in [[Scope]].",
            "word ".repeat(20)
        );
        let line = line_round(&two, two.rfind("[[").expect("a link"));
        assert!(line.starts_with("…Budget 2027 and what"), "{line}");
    }

    #[test]
    fn every_linked_note_has_a_place_of_its_own_inside_the_map() {
        let dir = folder(NOTES);
        let map = map_of(dir.path(), &Map::default());
        let on: Vec<&Star> = (0..map.stars.len())
            .filter(|at| map.is_on(*at))
            .map(|at| &map.stars[at])
            .collect();
        assert_eq!(on.len(), 3, "the note without a link is not on it");
        for (at, star) in on.iter().enumerate() {
            let (x, y) = star.place;
            assert!((-1.001..=1.001).contains(&x) && (-1.001..=1.001).contains(&y));
            assert!(
                on[..at].iter().all(|other| other.place != star.place),
                "{} is on another",
                star.title
            );
        }
        assert_eq!(map, map_of(dir.path(), &Map::default()));
    }

    #[test]
    fn a_day_is_linked_and_not_on_the_map() {
        let dir = folder(&[
            ("Daily/2026-12-19.md", "Read [[Budget]] again.\n"),
            ("Work/Budget.md", "# Budget\n"),
            ("Work/Plan.md", "# Plan\n\n[[Budget]]\n"),
        ]);
        let map = map_of(dir.path(), &Map::default());
        let day = map.find(Path::new("Daily/2026-12-19.md")).expect("there");
        let budget = map.find(Path::new("Work/Budget.md")).expect("there");
        assert!(!map.is_on(day) && map.is_on(budget));
        assert_eq!(map.links_here(budget).len(), 2);
        assert_eq!(map.kept.places.len(), 2);
    }

    /// Notes in folders, most of them linked to others in their own.
    fn grouped(folders: usize, each: usize) -> Vec<(String, String)> {
        (0..folders * each)
            .map(|n| {
                let (folder, nth) = (n / each, n % each);
                let near = folder * each + (nth + 1) % each;
                let hub = folder * each;
                let mut text = format!("[[Note {near}]] and [[Note {hub}]]\n");
                if nth == 1 {
                    text += &format!("[[Note {}]]\n", (n + each) % (folders * each));
                }
                (format!("F{folder}/Note {n}.md"), text)
            })
            .collect()
    }

    fn written(notes: &[(String, String)]) -> tempfile::TempDir {
        let notes: Vec<(&str, &str)> = notes
            .iter()
            .map(|(rel, text)| (rel.as_str(), text.as_str()))
            .collect();
        folder(&notes)
    }

    #[test]
    fn the_notes_fill_the_map_with_each_folder_together_and_room_between_them() {
        for each in [6, 40] {
            let map = map_of(written(&grouped(4, each)).path(), &Map::default());
            let count = map.stars.len();
            let far = |a: usize, b: usize| {
                let (a, b) = (map.stars[a].place, map.stars[b].place);
                (a.0 - b.0).hypot(a.1 - b.1)
            };
            // Something is at each edge, and something in each quarter.
            for side in [0, 1] {
                let of = |star: &Star| {
                    if side == 0 {
                        star.place.0
                    } else {
                        star.place.1
                    }
                };
                assert!(map.stars.iter().any(|star| of(star) > 0.95));
                assert!(map.stars.iter().any(|star| of(star) < -0.95));
            }
            for quarter in [(1., 1.), (1., -1.), (-1., 1.), (-1., -1.)] {
                let here = map
                    .stars
                    .iter()
                    .filter(|star| star.place.0 * quarter.0 > 0. && star.place.1 * quarter.1 > 0.)
                    .count();
                assert!(here * 10 > count, "{here} of {count} in {quarter:?}");
            }
            // A square for each note would be this wide.
            let room = 2. / (count as f32).sqrt();
            let mut own = 0;
            for note in 0..count {
                let next = (0..count)
                    .filter(|other| *other != note)
                    .min_by(|a, b| far(note, *a).total_cmp(&far(note, *b)))
                    .expect("another");
                assert!(
                    far(note, next) > room * 0.4,
                    "{} is too near",
                    far(note, next)
                );
                own += usize::from(map.stars[next].group == map.stars[note].group);
            }
            assert!(
                own * 10 >= count * 9,
                "{own} of {count} are beside their own"
            );
        }
    }

    #[test]
    fn a_folder_keeps_its_colour_whatever_happens_to_the_others() {
        let mut notes = grouped(3, 5);
        notes.push(("Inbox/Later.md".into(), "[[Note 1]]\n".into()));
        notes.push(("Loose.md".into(), "[[Note 1]]\n".into()));
        notes.push(("F1/Extra.md".into(), "[[Note 1]]\n".into()));
        let first = map_of(written(&notes).path(), &Map::default());
        let of = |map: &Map, folder: &str| map.colour_of(Path::new(folder));
        assert_eq!(of(&first, "F1"), 0, "the largest has the first");
        assert_eq!((of(&first, "F0"), of(&first, "F2")), (1, 2));
        assert_eq!((of(&first, "Inbox"), of(&first, "")), (PLAIN, PLAIN));
        assert_eq!(of(&first, "Not there"), PLAIN);
        // Another becomes the largest and one goes: the rest are as they were, and a new
        // folder has the colour that was given back.
        notes.retain(|(rel, _)| !rel.starts_with("F0"));
        for n in 0..9 {
            notes.push((format!("New/More {n}.md"), "[[Note 6]]\n".into()));
        }
        let second = map_of(written(&notes).path(), &first);
        assert_eq!((of(&second, "F1"), of(&second, "F2")), (0, 2));
        assert_eq!(of(&second, "New"), 1);
        // With more folders than colours they are shared out.
        let many = map_of(written(&grouped(14, 3)).path(), &Map::default());
        let mut used = [0; PLAIN];
        for folder in 0..14 {
            used[of(&many, &format!("F{folder}"))] += 1;
        }
        assert!(used.iter().all(|used| (2..=3).contains(used)), "{used:?}");
    }

    #[test]
    fn one_note_and_none_can_be_mapped() {
        let dir = folder(&[("Only.md", "# Only\n")]);
        let map = map_of(dir.path(), &Map::default());
        assert!(!map.is_on(0));
        assert_eq!(map.stars[0].group, Path::new(""));
        let empty = folder(&[]);
        assert!(map_of(empty.path(), &map).stars.is_empty());
        // One linked to from a day is alone on the map, in the middle.
        let dir = folder(&[("Only.md", "# Only\n"), ("Daily/2026-12-19.md", "[[Only]]")]);
        let map = map_of(dir.path(), &Map::default());
        let only = map.find(Path::new("Only.md")).expect("there");
        assert_eq!(map.stars[only].place, (0., 0.));
    }

    #[test]
    fn a_new_note_leaves_the_others_about_where_they_were() {
        let mut notes: Vec<(String, String)> = (0..60)
            .map(|n| {
                (
                    format!("F{}/Note {n}.md", n % 3),
                    format!("# Note {n}\n\n[[Note {}]]\n", (n * 7 + 1) % 60),
                )
            })
            .collect();
        let write = |notes: &[(String, String)]| {
            let notes: Vec<(&str, &str)> = notes
                .iter()
                .map(|(rel, text)| (rel.as_str(), text.as_str()))
                .collect();
            folder(&notes)
        };
        let before = map_of(write(&notes).path(), &Map::default());
        notes.push(("F1/New.md".into(), "# New\n\n[[Note 3]]\n".into()));
        let after = map_of(write(&notes).path(), &before);
        for star in &before.stars {
            let now = &after.stars[after.find(&star.rel).expect("still there")];
            let moved = (now.place.0 - star.place.0).hypot(now.place.1 - star.place.1);
            assert!(moved < 0.35, "{} moved {moved}", star.title);
        }
    }

    #[test]
    fn previews_are_complete_graphs_and_a_warm_open_needs_no_refinement() {
        let dir = folder(&[]);
        for i in 0..260 {
            fs::write(
                dir.path().join(format!("Topic {i}.md")),
                format!("See [[Topic {}]]", (i + 1) % 260),
            )
            .expect("sample note");
        }
        let cache = folder(&[]);
        let library =
            crate::library::scan(dir.path(), crate::library::Places::default()).expect("scan");
        let index = Index::build(&library);
        let mut frames = Vec::new();
        let build = |preview: &mut dyn FnMut(Map) -> bool| {
            Map::progressive(&library, &index, &Map::default(), cache.path(), preview)
        };
        let _cancelled = build(&mut |_| false);
        assert_eq!(fs::read_dir(cache.path()).expect("cache folder").count(), 0);
        let cold = build(&mut |frame| {
            frames.push(frame);
            true
        });
        assert_eq!(frames.len(), 2);
        for frame in frames {
            assert_eq!(frame.links, cold.links);
            assert_eq!(frame.by_rel, cold.by_rel);
            assert!(frame.stars.iter().any(|s| s.place != (0., 0.)));
        }
        assert_eq!(cold, build(&mut |_| panic!("cache missed")));
        let file = cache
            .path()
            .join(format!("explore-v2-{:016x}.json", key(&library.root)));
        let contents = fs::read_to_string(&file).expect("cache");
        assert!(!contents.contains("Topic"));
        fs::write(&file, "broken").expect("damage cache");
        assert_eq!(cold, build(&mut |_| true));
    }

    #[test]
    fn edits_refresh_excerpts_and_only_changed_endpoints_move() {
        let mut notes = grouped(2, 8);
        notes.push(("A.md".into(), "old [[B]]".into()));
        notes.push(("B.md".into(), "[[Note 3]]".into()));
        notes.push(("C.md".into(), "[[Note 9]]".into()));
        let dir = written(&notes);
        let first = map_of(dir.path(), &Map::default());
        fs::write(dir.path().join("A.md"), "new [[B]]").expect("edit");
        let second = map_of(dir.path(), &first);
        assert_eq!(first.kept, second.kept);
        assert!(second.links.iter().any(|l| l.line.contains("new")));
        fs::write(dir.path().join("A.md"), "new [[C]]").expect("redirect");
        let third = map_of(dir.path(), &second);
        for name in ["A.md", "B.md", "C.md"] {
            let id = key(Path::new(name));
            assert_ne!(
                second.kept.places[&id].neighbours,
                third.kept.places[&id].neighbours
            );
        }
        for n in 0..16 {
            let id = key(PathBuf::from(format!("F{}/Note {n}.md", n / 8)));
            assert_eq!(second.kept.places[&id], third.kept.places[&id]);
        }
        fs::remove_file(dir.path().join("C.md")).expect("delete");
        let last = map_of(dir.path(), &third);
        assert_eq!(last.links.len(), third.links.len() - 2);
        assert_eq!(last.kept.places.len(), 17, "A and C are not on the map");
        fs::write(dir.path().join("C.md"), "back").expect("restore target");
        let restored = map_of(dir.path(), &last);
        assert_eq!(restored.links.len(), last.links.len() + 1);
        let back = restored.find(Path::new("C.md")).expect("there");
        assert_eq!(restored.links_here(back).len(), 1);
    }

    /// The time a large folder takes: `cargo test --release -p russmd-core explore -- --ignored --nocapture`,
    /// after `scripts/many-notes.sh 5000`.
    #[test]
    #[ignore = "needs a large folder under target/"]
    fn how_long_a_large_folder_takes() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/many-notes");
        let library = crate::library::scan(&root, crate::library::Places::default()).expect("read");
        let index = Index::build(&library);
        let start = Instant::now();
        let map = Map::new(&library, &index, &Map::default());
        let first = start.elapsed();
        let start = Instant::now();
        let again = Map::new(&library, &index, &map);
        eprintln!(
            "{} notes, {} links: {first:?}, and {:?} from the last",
            map.stars.len(),
            again.links.len(),
            start.elapsed()
        );
    }

    #[test]
    fn a_note_that_links_both_ways_is_shown_once() {
        let index = Index::of_texts([
            ("Work/One.md", "# One\n\n[[Two]] and [[Three]], [[Two]]\n"),
            ("Two.md", "# Two\n\n[[One]]\n\n[[One]]\n"),
            ("Home/Three.md", "# Three\n"),
            ("Home/Four.md", "# Four\n\n[[One]] and [[One]]\n"),
        ]);
        let text = "# One\n\n[[Two]] and [[Three]], [[Two]]\n";
        let around = Around::of(Path::new("Work/One.md"), text, &index);
        let titles = |side: usize| -> Vec<(&str, bool)> {
            around.sides[side]
                .iter()
                .map(|link| (link.title.as_ref(), link.both))
                .collect()
        };
        assert_eq!(titles(0), [("Four", false)]);
        assert_eq!(titles(1), [("Two", true), ("Three", false)]);
    }
}

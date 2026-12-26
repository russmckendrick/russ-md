//! The notes and the links between them, for the Explore page (the plan, section 3.24).
//!
//! [`Map`] is every note, which notes each links to with the line the link is on, and a
//! place for each on a flat map. Notes in one folder are placed near one another, linked
//! notes are drawn together and no two sit on the same spot, so that a folder of
//! thousands is still made of parts that can be told apart. The places depend on nothing
//! but the notes, and a map made from an earlier one starts from its places, so that the
//! map does not rearrange itself each time a note is saved.
//!
//! Making one reads every note's text in memory, so it runs off the main thread.

use std::collections::{BTreeMap, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

use crate::index::Index;
use crate::library::Library;
use crate::links;
use crate::note::plain_line;

/// How far apart two notes on the map would like to be. The other lengths follow from it.
const APART: f32 = 1.;
/// How many times the notes are moved to settle a new map, and one that has places
/// from the map before.
const SETTLE: usize = 160;
const RESETTLE: usize = 30;
/// How strongly a note is held to its folder's patch.
const HOME: f32 = 0.05;
/// The notes most linked to are drawn largest and have their titles beside them, so they
/// are kept this much further apart. At most this many are.
const HUBS_APART: f32 = 5.;
const HUBS: usize = 120;
/// How far the notes are evened out over the map: 0 leaves them as the links pull them,
/// and 1 spreads them alike.
const EVEN: f32 = 0.4;
/// How much of a push a note takes that had a place on the map before.
const KEEP: f32 = 0.08;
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
    /// Its place, from -1 to 1 each way.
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

fn read_positions(path: &Path) -> Option<Positions> {
    let bytes = std::fs::read(path).ok()?;
    let positions: Positions = serde_json::from_slice(&bytes).ok()?;
    positions
        .values()
        .all(|p| p.xy.0.abs() < 1e6 && p.xy.1.abs() < 1e6)
        .then_some(positions)
}

fn write_positions(path: &Path, positions: &Positions) {
    // Concurrent windows in this process share write_atomic's temporary filename.
    static WRITER: std::sync::Mutex<()> = std::sync::Mutex::new(());
    if let Some(parent) = path.parent()
        && let Ok(bytes) = serde_json::to_vec(positions)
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
    /// The places before they were fitted to -1 to 1, for the next map to start from.
    positions: Positions,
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
        let path = cache.join(format!("explore-v1-{:016x}.json", key(&library.root)));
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
            positions: Positions::new(),
            sources,
            root: library.root.clone(),
        };
        let disk;
        let previous =
            if (cache.is_none() || before.root == library.root) && !before.positions.is_empty() {
                &before.positions
            } else {
                disk = cache.and_then(read_positions).unwrap_or_default();
                &disk
            };
        map.settle(previous, cache.is_some(), preview);
        if let Some(path) = cache
            && !map.positions.is_empty()
            && &map.positions != previous
        {
            write_positions(path, &map.positions);
        }
        map
    }

    pub fn find(&self, rel: &Path) -> Option<usize> {
        self.by_rel.get(rel).copied()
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

    /// Finds a place for every note.
    fn settle(
        &mut self,
        before: &Positions,
        progressive: bool,
        mut preview: impl FnMut(Map) -> bool,
    ) {
        let count = self.stars.len();
        if count == 0 {
            return;
        }
        let ids: Vec<_> = self.stars.iter().map(|star| key(&star.rel)).collect();
        // Layout forces depend on neighbours, not scan order, titles or excerpts.
        let signatures: Vec<_> = self
            .stars
            .iter()
            .map(|star| {
                let mut neighbours: Vec<_> = star
                    .out
                    .iter()
                    .map(|&i| (true, ids[self.links[i].to]))
                    .chain(star.into.iter().map(|&i| (false, ids[self.links[i].from])))
                    .collect();
                neighbours.sort_unstable();
                key(neighbours)
            })
            .collect();
        let old: Vec<_> = ids.iter().map(|id| before.get(id)).collect();
        let changed: Vec<_> = (0..count)
            .filter(|&i| old[i].is_none_or(|p| p.neighbours != signatures[i]))
            .collect();
        if changed.is_empty() {
            let at: Vec<_> = old.iter().flatten().map(|p| p.xy).collect();
            self.fit(&at);
            self.positions = ids
                .into_iter()
                .zip(old.into_iter().flatten().cloned())
                .collect();
            return;
        }
        let homes = self.homes();
        let mut placed: HashMap<&Path, usize> = HashMap::new();
        let mut at: Vec<_> = self
            .stars
            .iter()
            .enumerate()
            .map(|(i, star)| {
                let nth = placed.entry(star.group.as_path()).or_default();
                let turn = *nth as f32 * 2.399_963;
                let out = (*nth as f32 + 0.5).sqrt() * APART * 0.6;
                *nth += 1;
                if let Some(p) = old[i] {
                    return p.xy;
                }
                let (x, y) = homes[star.group.as_path()];
                (x + turn.cos() * out, y + turn.sin() * out)
            })
            .collect();
        let known = old.iter().flatten().count();
        let turns = if known * 2 > count { RESETTLE } else { SETTLE };
        let mut active = vec![false; count];
        for &i in &changed {
            active[i] = true;
        }
        let links: Vec<_> = self
            .links
            .iter()
            .filter(|l| active[l.from] || active[l.to])
            .collect();
        let hold: Vec<_> = self
            .stars
            .iter()
            .map(|star| 0.1 / (star.out.len() + star.into.len()).max(1) as f32)
            .collect();
        let mut push = vec![(0f32, 0f32); count];
        let mut hubs: Vec<usize> = (0..count)
            .filter(|note| self.stars[*note].into.len() > 4)
            .collect();
        hubs.sort_by_key(|note| std::cmp::Reverse(self.stars[*note].into.len()));
        hubs.truncate(HUBS);
        // A small folder has not the room for it.
        let hubs_apart = HUBS_APART.min((count as f32).sqrt() * 0.2).max(1.) * APART;
        let reach = APART * 2.;
        // The fixed part of the spatial index is built once. Only changed
        // endpoints move, but they can still feel their stationary neighbours.
        let square = |(x, y): (f32, f32)| ((x / reach).floor() as i32, (y / reach).floor() as i32);
        let mut fixed: HashMap<_, Vec<usize>> = HashMap::new();
        for (i, &xy) in at.iter().enumerate() {
            if !active[i] {
                fixed.entry(square(xy)).or_default().push(i);
            }
        }
        for turn in 0..turns {
            if progressive && changed.len() >= 256 && matches!(turn, 6 | 48) {
                let mut snapshot = self.clone();
                snapshot.fit(&at);
                if !preview(snapshot) {
                    return;
                }
            }
            let cool = 1. - turn as f32 / turns as f32;
            let mut squares: HashMap<_, Vec<usize>> = HashMap::new();
            for &note in &changed {
                push[note] = (0., 0.);
                squares.entry(square(at[note])).or_default().push(note);
            }
            for &note in &changed {
                let (column, row) = square(at[note]);
                for near in (-1..=1)
                    .flat_map(|x| (-1..=1).map(move |y| (column + x, row + y)))
                    .flat_map(|near| squares.get(&near).into_iter().chain(fixed.get(&near)))
                    .flatten()
                {
                    if *near == note {
                        continue;
                    }
                    let (dx, dy) = (at[note].0 - at[*near].0, at[note].1 - at[*near].1);
                    let squared = dx * dx + dy * dy;
                    if squared >= reach * reach {
                        continue;
                    }
                    let far = squared.sqrt();
                    // Two on one spot are parted by which comes first.
                    let (dx, dy, far) = if far < 1e-4 {
                        let turn = note as f32 * 2.399_963;
                        (turn.cos() * 0.01, turn.sin() * 0.01, 0.01)
                    } else {
                        (dx, dy, far)
                    };
                    let force = (1. - far / reach) * 0.32 * APART / far;
                    push[note].0 += dx * force;
                    push[note].1 += dy * force;
                }
                let (x, y) = homes[self.stars[note].group.as_path()];
                push[note].0 += (x - at[note].0) * HOME;
                push[note].1 += (y - at[note].1) * HOME;
            }
            for (nth, one) in hubs.iter().enumerate() {
                for other in &hubs[nth + 1..] {
                    if !active[*one] && !active[*other] {
                        continue;
                    }
                    let (dx, dy) = (at[*one].0 - at[*other].0, at[*one].1 - at[*other].1);
                    let far = dx.hypot(dy);
                    if far >= hubs_apart || far < 1e-4 {
                        continue;
                    }
                    let force = (hubs_apart - far) / far * 0.12;
                    push[*one].0 += dx * force;
                    push[*one].1 += dy * force;
                    push[*other].0 -= dx * force;
                    push[*other].1 -= dy * force;
                }
            }
            for link in &links {
                let (from, to) = (at[link.from], at[link.to]);
                let (dx, dy) = (to.0 - from.0, to.1 - from.1);
                let far = dx.hypot(dy);
                if far <= APART {
                    continue;
                }
                // A note with many links is not dragged about by each of them.
                let pull = (far - APART) / far;
                push[link.from].0 += dx * pull * hold[link.from];
                push[link.from].1 += dy * pull * hold[link.from];
                push[link.to].0 -= dx * pull * hold[link.to];
                push[link.to].1 -= dy * pull * hold[link.to];
            }
            for &i in &changed {
                let place = &mut at[i];
                let push = push[i];
                let give = if old[i].is_some() { KEEP } else { 1. };
                let far = push.0.hypot(push.1);
                let most = APART * (0.15 + 0.85 * cool);
                let part = if far > most { most / far } else { 1. } * give;
                place.0 += push.0 * part;
                place.1 += push.1 * part;
            }
        }
        self.fit(&at);
        self.positions = ids
            .into_iter()
            .zip(
                signatures
                    .into_iter()
                    .zip(at)
                    .map(|(neighbours, xy)| Position { neighbours, xy }),
            )
            .collect();
    }

    fn fit(&mut self, at: &[(f32, f32)]) {
        let across = spread(at.iter().map(|place| place.0));
        let down = spread(at.iter().map(|place| place.1));
        for (star, place) in self.stars.iter_mut().zip(across.into_iter().zip(down)) {
            star.place = place;
        }
    }

    /// The middle of each folder's patch of the map: the largest in the centre and the
    /// others round it, each with room for its notes. The map is wider than it is high,
    /// as the window is.
    fn homes(&self) -> HashMap<PathBuf, (f32, f32)> {
        let mut groups: Vec<(&Path, usize)> = self.groups().into_iter().collect();
        groups.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        let across = |notes: usize| (notes as f32).sqrt() * APART * 0.62 + APART;
        let mut set: Vec<(f32, f32, f32)> = Vec::new();
        groups
            .into_iter()
            .map(|(group, notes)| {
                let size = across(notes);
                let mut place = (0., 0.);
                // Out along a spiral, to the first place where it is clear of the others.
                for step in 0..4000 {
                    let turn = step as f32 * 0.35;
                    let out = step as f32 * 0.05 * APART;
                    place = (turn.cos() * out * 1.35, turn.sin() * out);
                    if set
                        .iter()
                        .all(|(x, y, other)| (place.0 - x).hypot(place.1 - y) >= size + other)
                    {
                        break;
                    }
                }
                set.push((place.0, place.1, size));
                (group.to_path_buf(), place)
            })
            .collect()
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

/// Places along one side of the map, brought to -1 to 1 and part of the way to being
/// evenly spread, so that a crowd opens out and an outlying patch does not leave the
/// rest in a corner. Their order does not change.
fn spread(places: impl Iterator<Item = f32>) -> Vec<f32> {
    let places: Vec<f32> = places.collect();
    let mut order: Vec<usize> = (0..places.len()).collect();
    order.sort_by(|a, b| places[*a].total_cmp(&places[*b]));
    let (Some(first), Some(last)) = (order.first(), order.last()) else {
        return places;
    };
    let middle = (places[*first] + places[*last]) / 2.;
    let half = ((places[*last] - places[*first]) / 2.).max(APART);
    let mut spread = vec![0.; places.len()];
    for (rank, note) in order.iter().enumerate() {
        let even = (rank as f32 + 0.5) / places.len() as f32 * 2. - 1.;
        spread[*note] = (places[*note] - middle) / half * (1. - EVEN) + even * EVEN;
    }
    spread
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
    fn every_note_has_a_place_of_its_own_inside_the_map() {
        let dir = folder(NOTES);
        let map = map_of(dir.path(), &Map::default());
        for (at, star) in map.stars.iter().enumerate() {
            let (x, y) = star.place;
            assert!((-1.001..=1.001).contains(&x) && (-1.001..=1.001).contains(&y));
            assert!(
                map.stars[..at]
                    .iter()
                    .all(|other| other.place != star.place),
                "{} is on another",
                star.title
            );
        }
        assert_eq!(map, map_of(dir.path(), &Map::default()));
    }

    #[test]
    fn one_note_and_none_can_be_mapped() {
        let dir = folder(&[("Only.md", "# Only\n")]);
        let map = map_of(dir.path(), &Map::default());
        assert_eq!(map.stars[0].place, (0., 0.));
        assert_eq!(map.stars[0].group, Path::new(""));
        let empty = folder(&[]);
        assert!(map_of(empty.path(), &map).stars.is_empty());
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
            .join(format!("explore-v1-{:016x}.json", key(&library.root)));
        let contents = fs::read_to_string(&file).expect("cache");
        assert!(!contents.contains("Topic"));
        fs::write(&file, "broken").expect("damage cache");
        assert_eq!(cold, build(&mut |_| true));
    }

    #[test]
    fn edits_refresh_excerpts_and_only_changed_endpoints_move() {
        let dir = folder(&[
            ("A.md", "old [[B]]"),
            ("B.md", "B"),
            ("C.md", "[[D]]"),
            ("D.md", "D"),
        ]);
        let first = map_of(dir.path(), &Map::default());
        fs::write(dir.path().join("A.md"), "new [[B]]").expect("edit");
        let second = map_of(dir.path(), &first);
        assert_eq!(first.positions, second.positions);
        assert!(second.links.iter().any(|l| l.line.contains("new")));
        fs::write(dir.path().join("A.md"), "new [[C]]").expect("redirect");
        let third = map_of(dir.path(), &second);
        for name in ["A.md", "B.md", "C.md"] {
            let id = key(Path::new(name));
            assert_ne!(
                second.positions[&id].neighbours,
                third.positions[&id].neighbours
            );
        }
        let d = key(Path::new("D.md"));
        assert_eq!(second.positions[&d], third.positions[&d]);
        fs::remove_file(dir.path().join("C.md")).expect("delete");
        let last = map_of(dir.path(), &third);
        assert!(last.links.is_empty());
        assert_eq!(last.positions.len(), 3);
        fs::write(dir.path().join("C.md"), "back").expect("restore target");
        let restored = map_of(dir.path(), &last);
        assert_eq!(restored.links.len(), 1);
        assert_eq!(restored.stars[restored.links[0].to].rel, Path::new("C.md"));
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
}

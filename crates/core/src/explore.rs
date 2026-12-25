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

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Map {
    /// In the order of the notes folder's scan: newest edit first.
    pub stars: Vec<Star>,
    pub links: Vec<Link>,
    by_rel: HashMap<PathBuf, usize>,
    /// The places before they were fitted to -1 to 1, for the next map to start from.
    loose: Vec<(f32, f32)>,
}

impl Map {
    /// The map of the notes a scan found and the index read, starting from the places of
    /// the map `before`.
    pub fn new(library: &Library, index: &Index, before: &Map) -> Map {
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
        for from in 0..stars.len() {
            let Some(text) = texts.get(stars[from].rel.as_path()) else {
                continue;
            };
            for (rel, at) in linked_from(index, &stars[from].rel, text) {
                let Some(&to) = by_rel.get(rel) else {
                    continue;
                };
                stars[from].out.push(links.len());
                stars[to].into.push(links.len());
                links.push(Link {
                    from,
                    to,
                    line: line_round(text, at),
                });
            }
        }
        let mut map = Map {
            stars,
            links,
            by_rel,
            loose: Vec::new(),
        };
        map.settle(before);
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
    fn settle(&mut self, before: &Map) {
        let count = self.stars.len();
        if count == 0 {
            return;
        }
        let homes = self.homes();
        let mut placed: HashMap<&Path, usize> = HashMap::new();
        let mut at: Vec<(f32, f32)> = self
            .stars
            .iter()
            .map(|star| {
                if let Some(old) = before.find(&star.rel) {
                    return before.loose[old];
                }
                // Out from the middle of its folder's patch, as the seeds of a sunflower
                // are, which fills the patch evenly.
                let nth = placed.entry(star.group.as_path()).or_default();
                let turn = *nth as f32 * 2.399_963;
                let out = (*nth as f32 + 0.5).sqrt() * APART * 0.6;
                *nth += 1;
                let (x, y) = homes[star.group.as_path()];
                (x + turn.cos() * out, y + turn.sin() * out)
            })
            .collect();
        // A note that had a place gives way to a new one, and otherwise keeps it.
        let give: Vec<f32> = self
            .stars
            .iter()
            .map(|star| {
                if before.find(&star.rel).is_some() {
                    KEEP
                } else {
                    1.
                }
            })
            .collect();
        let known = give.iter().filter(|give| **give < 1.).count();
        let turns = if known * 2 > count { RESETTLE } else { SETTLE };
        let mut push = vec![(0f32, 0f32); count];
        let mut hubs: Vec<usize> = (0..count)
            .filter(|note| self.stars[*note].into.len() > 4)
            .collect();
        hubs.sort_by_key(|note| std::cmp::Reverse(self.stars[*note].into.len()));
        hubs.truncate(HUBS);
        // A small folder has not the room for it.
        let hubs_apart = HUBS_APART.min((count as f32).sqrt() * 0.2).max(1.) * APART;
        let reach = APART * 2.;
        for turn in 0..turns {
            let cool = 1. - turn as f32 / turns as f32;
            push.fill((0., 0.));
            // Only the notes in the squares round about can be near enough to push.
            let square =
                |(x, y): (f32, f32)| ((x / reach).floor() as i32, (y / reach).floor() as i32);
            let mut squares: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
            for (note, place) in at.iter().enumerate() {
                squares.entry(square(*place)).or_default().push(note);
            }
            for note in 0..count {
                let (column, row) = square(at[note]);
                for near in (-1..=1)
                    .flat_map(|x| (-1..=1).map(move |y| (column + x, row + y)))
                    .filter_map(|near| squares.get(&near))
                    .flatten()
                {
                    if *near == note {
                        continue;
                    }
                    let (dx, dy) = (at[note].0 - at[*near].0, at[note].1 - at[*near].1);
                    let far = dx.hypot(dy);
                    if far >= reach {
                        continue;
                    }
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
            for link in &self.links {
                let (from, to) = (at[link.from], at[link.to]);
                let (dx, dy) = (to.0 - from.0, to.1 - from.1);
                let far = dx.hypot(dy);
                if far <= APART {
                    continue;
                }
                // A note with many links is not dragged about by each of them.
                let hold = |note: usize| {
                    let star = &self.stars[note];
                    0.1 / (star.out.len() + star.into.len()) as f32
                };
                let pull = (far - APART) / far;
                push[link.from].0 += dx * pull * hold(link.from);
                push[link.from].1 += dy * pull * hold(link.from);
                push[link.to].0 -= dx * pull * hold(link.to);
                push[link.to].1 -= dy * pull * hold(link.to);
            }
            for ((place, push), give) in at.iter_mut().zip(&push).zip(&give) {
                let far = push.0.hypot(push.1);
                let most = APART * (0.15 + 0.85 * cool);
                let part = if far > most { most / far } else { 1. } * give;
                place.0 += push.0 * part;
                place.1 += push.1 * part;
            }
        }
        let across = spread(at.iter().map(|place| place.0));
        let down = spread(at.iter().map(|place| place.1));
        for (star, place) in self.stars.iter_mut().zip(across.into_iter().zip(down)) {
            star.place = place;
        }
        self.loose = at;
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

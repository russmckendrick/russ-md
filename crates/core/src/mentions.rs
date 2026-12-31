//! The places where notes name a note and do not link to it, and making links of them (the
//! plan, section 3.7). Nothing is changed until it has been shown: [`Sheet`] is what the app's
//! sheet and the terminal version's say and do, and the change is written as
//! [`filing`](crate::filing) does everything, so that it can be taken back.

use std::borrow::Cow;
use std::ops::Range;
use std::path::{Path, PathBuf};

use pulldown_cmark::{Event, Parser, Tag};

use crate::index::{self, Called, Index, Line};
use crate::library::Library;
use crate::reading::{self, LinkTarget};
use crate::{lang, links, markdown, table, vault};

/// How many places are offered at once. What is past them is counted and left alone, since a
/// link is never made in a place that was not shown.
const MOST: usize = 300;
/// How far into a line a name can be before the line is shown from nearer to it.
const LEAD: usize = 40;

// ----- The names that are looked for ---------------------------------------------------------

/// A name of a note, as it is looked for in the text of others.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Name {
    folded: String,
    /// The name as written, when it counts only when it is written so.
    exact: Option<String>,
}

/// What a note is called: its title, its file's name and the other names it has.
///
/// A name of one word is often an everyday word as well, so it counts only with the capitals
/// that the note gives it: "Plan" and not "plan". One without a letter in it, such as a date
/// or a year, is not looked for at all.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Names(Vec<Name>);

impl Names {
    /// The names of the note at `rel`, or none if the index has no such note.
    pub fn of(index: &Index, rel: &Path) -> Self {
        let Some(note) = index.called().find(|note| note.rel == rel) else {
            return Self::default();
        };
        Self::from(note)
    }

    fn from(note: Called<'_>) -> Self {
        let stem = note.rel.file_stem().unwrap_or_default().to_string_lossy();
        let mut names: Vec<Name> = Vec::new();
        let all = [note.title, &stem].into_iter();
        for name in all.chain(note.aliases.iter().map(String::as_str)) {
            let name = name.trim();
            // What a link cannot show would have to be written differently in the note.
            if name.chars().nth(1).is_none()
                || !name.chars().any(char::is_alphabetic)
                || name.contains(['[', ']', '|'])
            {
                continue;
            }
            let name = Name {
                folded: index::fold(name),
                exact: (!name.contains(char::is_whitespace)).then(|| name.to_owned()),
            };
            if !names.contains(&name) {
                names.push(name);
            }
        }
        Self(names)
    }

    /// Whether any of them could be in a text that is in lower case.
    fn may_be_in(&self, folded: &str) -> bool {
        self.0.iter().any(|name| folded.contains(&name.folded))
    }

    /// Where any of them is written in `text`, `folded` being that in lower case, whatever is
    /// round it and whatever kind of text it is in.
    fn written_in(&self, text: &str, folded: &str) -> Vec<Range<usize>> {
        let is_letter = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
        let mut found = Vec::new();
        for name in &self.0 {
            for (at, _) in folded.match_indices(&name.folded) {
                let place = at..at + name.folded.len();
                let Some(words) = text.get(place.clone()) else {
                    continue;
                };
                let is_name = name.exact.as_ref().is_none_or(|exact| exact == words);
                let inside = is_letter(text[..place.start].chars().next_back())
                    || is_letter(text[place.end..].chars().next());
                if is_name && !inside {
                    found.push(place);
                }
            }
        }
        found
    }
}

/// Where the names are in a note's text, in order: as whole words, and only in what the note
/// says. Code, links, addresses, tags, front matter and headings are left out. A link in a
/// heading would change what the links to that heading have to say.
pub fn places(whole: &str, names: &Names) -> Vec<Range<usize>> {
    said_in(whole, names.written_in(whole, &index::fold(whole)))
}

/// Those of the places in `whole` that a name is written in that are words of its own.
fn said_in(whole: &str, written: Vec<Range<usize>>) -> Vec<Range<usize>> {
    // Reading the markdown is the slow part, and most notes need not be.
    if written.is_empty() {
        return written;
    }
    let body = whole.strip_prefix('\u{feff}').unwrap_or(whole);
    let shift = whole.len() - body.len();
    // Byte for byte as long, so that a place in one is the same place in the other.
    let body: Cow<'_, str> = if body.contains('\r') {
        body.replace('\r', " ").into()
    } else {
        body.into()
    };
    let within = |place: Range<usize>| place.start - shift..place.end - shift;
    let mut found: Vec<Range<usize>> = written.into_iter().map(within).collect();
    let said = said(&body);
    let scan = markdown::scan(&body);
    found.retain(|place| {
        let after = said.partition_point(|part| part.end < place.end);
        said.get(after).is_some_and(|part| {
            part.start <= place.start
                && begins_word(&body[part.start..place.start])
                && ends_word(&body[place.end..part.end])
        }) && place.clone().all(|at| scan.is_prose(at))
    });
    // The longer of two that are in the same place.
    found.sort_by_key(|place| (place.start, std::cmp::Reverse(place.end)));
    let mut apart: Vec<Range<usize>> = Vec::new();
    for place in found {
        if apart.last().is_none_or(|last| last.end <= place.start) {
            apart.push(place);
        }
    }
    for place in &mut apart {
        *place = place.start + shift..place.end + shift;
    }
    apart
}

/// The parts of a text that are words of its own: not a heading's, a link's, a picture's, or
/// code.
fn said(body: &str) -> Vec<Range<usize>> {
    let mut parts: Vec<Range<usize>> = Vec::new();
    let mut inside = 0_usize;
    for (event, range) in Parser::new_ext(body, links::options()).into_offset_iter() {
        let is_apart = |tag: &Tag<'_>| {
            matches!(
                tag,
                Tag::Heading { .. }
                    | Tag::Link { .. }
                    | Tag::Image { .. }
                    | Tag::CodeBlock(_)
                    | Tag::HtmlBlock
                    | Tag::MetadataBlock(_)
            )
        };
        match event {
            Event::Start(tag) if inside > 0 || is_apart(&tag) => inside += 1,
            Event::End(_) => inside = inside.saturating_sub(1),
            // One sentence is several pieces, as at a bracket that is no link.
            Event::Text(_) if inside == 0 => match parts.last_mut() {
                Some(last) if last.end == range.start => last.end = range.end,
                _ => parts.push(range),
            },
            _ => {}
        }
    }
    parts
}

/// Whether a word can begin after `before`, which is what is said before it.
fn begins_word(before: &str) -> bool {
    before.chars().next_back().is_none_or(|last| {
        !last.is_alphanumeric()
            && !matches!(last, '_' | '-' | '/' | '\\' | '#' | '@' | ':' | '.' | '[')
    })
}

fn ends_word(after: &str) -> bool {
    let mut after = after.chars();
    match after.next() {
        None => true,
        // The end of a sentence, and not of the first half of a file's name.
        Some('.' | ':') => after.next().is_none_or(|next| !next.is_alphanumeric()),
        Some(next) => {
            !next.is_alphanumeric() && !matches!(next, '_' | '-' | '/' | '\\' | '@' | ']')
        }
    }
}

// ----- The notes that have them --------------------------------------------------------------

/// Whether the text of the note at `from` has a link to `rel` of any kind.
fn is_linked(index: &Index, from: &Path, text: &str, rel: &Path) -> bool {
    let by_name = || {
        links::find(text).iter().any(|link| {
            let target = &text[link.target.clone()];
            !target.is_empty() && index.names().resolve(from, target) == Some(rel)
        })
    };
    let by_path = || {
        links::addresses(text).into_iter().any(|address| {
            !address.image
                && matches!(
                    reading::link_target(from, &text[address.range]),
                    LinkTarget::Note(to) if to == rel
                )
        })
    };
    (text.contains("[[") && by_name()) || (text.contains("](") && by_path())
}

/// How many places name the note at `rel` in notes that have no link to it, as the index has
/// them.
pub fn count(index: &Index, rel: &Path) -> usize {
    let names = Names::of(index, rel);
    let mut count = 0;
    for (from, text, folded) in index.texts_that(|folded| names.may_be_in(folded)) {
        let written = names.written_in(text, folded);
        if from != rel && !written.is_empty() && !is_linked(index, from, text, rel) {
            count += said_in(text, written).len();
        }
    }
    count
}

/// A place that names the note, with whether it is to be a link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub on: bool,
    /// Its line, with where the name is in it.
    pub line: Line,
    at: Range<usize>,
}

/// A note that names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Naming {
    pub rel: PathBuf,
    pub title: String,
    pub folder: String,
    pub places: Vec<Place>,
    /// What the file holds.
    text: String,
}

/// What was found, for a [`Sheet`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    pub notes: Vec<Naming>,
    /// How many places are not among them, since there are too many to show.
    more: usize,
    unread: usize,
}

/// Reads the notes that name the one at `rel` from their files, which may be newer than the
/// index.
pub fn read(root: &Path, index: &Index, rel: &Path) -> Found {
    let names = Names::of(index, rel);
    let mut found = Found::default();
    let mut shown = 0;
    let holding = index.texts_that(|folded| names.may_be_in(folded));
    for (from, text, folded) in holding.filter(|(from, ..)| *from != rel) {
        if names.written_in(text, folded).is_empty() {
            continue;
        }
        let Ok(text) = vault::read_whole(root, from) else {
            found.unread += 1;
            continue;
        };
        if is_linked(index, from, &text, rel) {
            continue;
        }
        let mut all = places(&text, &names);
        let room = MOST - shown;
        found.more += all.len().saturating_sub(room);
        all.truncate(room);
        shown += all.len();
        if all.is_empty() {
            continue;
        }
        let places = all.into_iter().map(|at| Place {
            on: true,
            line: line_with(&text, at.clone()),
            at,
        });
        let folder = from.parent().unwrap_or(Path::new(""));
        found.notes.push(Naming {
            rel: from.to_owned(),
            title: index.title(from).unwrap_or_default().to_owned(),
            folder: folder.display().to_string().replace('/', " / "),
            places: places.collect(),
            text,
        });
    }
    found
}

fn line_with(text: &str, at: Range<usize>) -> Line {
    let start = text[..at.start].rfind('\n').map_or(0, |end| end + 1);
    let end = text[at.end..]
        .find('\n')
        .map_or(text.len(), |end| at.end + end);
    let number = text[..start].matches('\n').count() + 1;
    index::shown(text, number, start..end, &[at], LEAD)
}

// ----- The sheet -----------------------------------------------------------------------------

/// A row of the sheet: the name of a note, or one of the places in it by its number.
pub enum Row<'a> {
    Note(&'a Naming),
    Place(usize, &'a Place),
}

/// The sheet that makes links of the places that name a note, but for its window.
#[derive(Clone, Debug)]
pub struct Sheet {
    pub note: PathBuf,
    /// What the note is called.
    pub name: String,
    /// `None` while the notes are being read.
    found: Option<Found>,
    away: usize,
    /// The place that the keyboard is at.
    pub at: usize,
}

impl Sheet {
    /// `None` when there is no such note.
    pub fn new(library: &Library, note: &Path) -> Option<Self> {
        let name = library.note_at(note)?.title.clone();
        Some(Self {
            note: note.to_owned(),
            name,
            found: None,
            away: library.notes.iter().filter(|note| note.cloud).count(),
            at: 0,
        })
    }

    pub fn has(&mut self, found: Found) {
        self.found = Some(found);
        self.at = 0;
    }

    pub fn is_reading(&self) -> bool {
        self.found.is_none()
    }

    fn notes(&self) -> &[Naming] {
        self.found.as_ref().map_or(&[], |found| &found.notes)
    }

    fn places(&self) -> impl Iterator<Item = &Place> {
        self.notes().iter().flat_map(|note| &note.places)
    }

    pub fn rows(&self) -> Vec<Row<'_>> {
        let mut rows = Vec::new();
        let mut nth = 0;
        for note in self.notes() {
            rows.push(Row::Note(note));
            for place in &note.places {
                rows.push(Row::Place(nth, place));
                nth += 1;
            }
        }
        rows
    }

    /// How many places there are, and how many of them are ticked.
    pub fn counts(&self) -> (usize, usize) {
        let on = self.places().filter(|place| place.on).count();
        (self.places().count(), on)
    }

    /// Moves the keyboard to another place, not past the first or the last.
    pub fn step(&mut self, by: isize) {
        let last = self.counts().0.saturating_sub(1);
        self.at = self.at.saturating_add_signed(by).min(last);
    }

    /// Ticks a place, or takes its tick away.
    pub fn turn(&mut self, nth: usize) {
        let notes = self.found.iter_mut().flat_map(|found| &mut found.notes);
        if let Some(place) = notes.flat_map(|note| &mut note.places).nth(nth) {
            place.on = !place.on;
            self.at = nth;
        }
    }

    /// Ticks all of them, or none when any is ticked.
    pub fn turn_all(&mut self) {
        let on = self.counts().1 == 0;
        let notes = self.found.iter_mut().flat_map(|found| &mut found.notes);
        for place in notes.flat_map(|note| &mut note.places) {
            place.on = on;
        }
    }

    /// Whether a tick has been taken away, which closing the sheet would lose.
    pub fn is_untouched(&self) -> bool {
        self.places().all(|place| place.on)
    }

    // ----- What it says ----------------------------------------------------------------------

    pub fn title(&self) -> String {
        lang::mentions::link_mentions_of(&self.name)
    }

    /// What is said above the lines, in pieces, with whether each is one that matters most.
    pub fn words(&self) -> Vec<(String, bool)> {
        let Some(found) = &self.found else {
            return Vec::new();
        };
        let count = self.counts().0;
        let mut words = if count == 0 {
            vec![(lang::mentions::nothing_names_it().to_owned(), false)]
        } else {
            let places = lang::mentions::places(count);
            let notes = lang::common::notes(found.notes.len());
            vec![
                (lang::mentions::it_is_named_in().to_owned(), false),
                (lang::mentions::places_in_notes(&notes, &places), true),
                (lang::mentions::with_no_link_to_it(found.notes.len()), false),
            ]
        };
        let rest: [(usize, lang::Counted); 3] = [
            (found.more, lang::mentions::more_are_not_shown),
            (self.away, lang::tags::files_not_downloaded),
            (found.unread, lang::tags::files_not_read),
        ];
        for (count, said) in rest {
            if count > 0 {
                words.push((said(count), false));
            }
        }
        words
    }

    /// The words on its button, and on the one that ticks them all or none.
    pub fn button(&self) -> String {
        match self.counts().1 {
            0 => lang::mentions::link().to_owned(),
            on => lang::mentions::link_count(on),
        }
    }

    pub fn all_button(&self) -> &'static str {
        if self.counts().1 == 0 {
            lang::mentions::tick_all()
        } else {
            lang::mentions::untick_all()
        }
    }

    // ----- What it does ----------------------------------------------------------------------

    /// The notes that change, with what each holds and is to hold.
    pub fn edits(&self, index: &Index) -> (Vec<PathBuf>, Vec<(String, String)>) {
        self.notes()
            .iter()
            .filter(|note| note.places.iter().any(|place| place.on))
            .map(|note| {
                (
                    note.rel.clone(),
                    (note.text.clone(), linked(index, note, &self.note)),
                )
            })
            .unzip()
    }
}

/// The text of a note with links to `rel` where they are ticked. Each shows the words that
/// were there, so that what the note says is the same.
fn linked(index: &Index, note: &Naming, rel: &Path) -> String {
    let target = index.names().target_for(&note.rel, rel, false, false);
    let mut out = String::with_capacity(note.text.len());
    let mut from = 0;
    for place in note.places.iter().filter(|place| place.on) {
        let words = &note.text[place.at.clone()];
        out.push_str(&note.text[from..place.at.start]);
        out.push_str("[[");
        if links::fold(words) == links::fold(&target) {
            out.push_str(words);
        } else {
            let in_table = table::is_in_table(&note.text, place.at.start);
            out.push_str(&links::showing(&target, words, in_table));
        }
        out.push_str("]]");
        from = place.at.end;
    }
    out.push_str(&note.text[from..]);
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::library;
    use crate::settings::Settings;

    fn index() -> Index {
        Index::of_texts([
            (
                "Work/Project kickoff.md",
                "---\naliases: [Kick, AC/DC]\n---\n\n# Project kickoff\n",
            ),
            ("Plan.md", "# The plan\n"),
            ("Daily/2026-12-19.md", "# Saturday 19 December 2026\n"),
        ])
    }

    fn found(note: &str, text: &str) -> Vec<String> {
        let names = Names::of(&index(), Path::new(note));
        let at = places(text, &names).into_iter();
        at.map(|at| text[at].to_owned()).collect()
    }

    #[test]
    fn a_name_is_found_as_whole_words_in_what_a_note_says() {
        let kickoff = |text: &str| found("Work/Project kickoff.md", text);
        assert_eq!(
            kickoff("After the project kickoff, *Project Kickoff*. (Project kickoff)"),
            ["project kickoff", "Project Kickoff", "Project kickoff"]
        );
        assert_eq!(
            kickoff("- [ ] Ask about the Project kickoff's room"),
            ["Project kickoff"]
        );
        assert_eq!(
            kickoff("| A |\r\n| --- |\r\n| Project kickoff |\r\n"),
            ["Project kickoff"]
        );
        assert_eq!(kickoff("\u{feff}Project kickoff"), ["Project kickoff"]);
        assert_eq!(kickoff("Heard AC/DC there."), ["AC/DC"]);
        for not in [
            "Project kickoffs",
            "pre-Project kickoff",
            "# Project kickoff",
            "Heading Project kickoff\n===",
            "`Project kickoff`",
            "```\nProject kickoff\n```",
            "[Project kickoff](x.md)",
            "![Project kickoff](x.png)",
            "[[Other|Project kickoff]]",
            "[[Project kickoff",
            "---\nabout: Project kickoff\n---\n",
            "https://example.com/AC/DC",
        ] {
            assert_eq!(kickoff(not), Vec::<String>::new(), "{not}");
        }
    }

    #[test]
    fn a_name_of_one_word_counts_only_as_the_note_writes_it() {
        let kickoff = |text: &str| found("Work/Project kickoff.md", text);
        assert_eq!(kickoff("Kick the ball, or kick it. Kick-off."), ["Kick"]);
        // The file's name, and the title, which has two words.
        assert_eq!(
            found("Plan.md", "Plan to plan. The Plan."),
            ["Plan", "The Plan"]
        );
        assert_eq!(
            found("Plan.md", "Plan.md, #Plan, a/Plan and Plan: this"),
            ["Plan"]
        );
        // A date is in the todos of every note.
        assert_eq!(
            found(
                "Daily/2026-12-19.md",
                "- [ ] A due:2026-12-19\n\n2026-12-19 was saturday 19 december 2026"
            ),
            ["saturday 19 december 2026"]
        );
    }

    #[test]
    fn a_note_that_has_a_link_already_is_left_out() {
        let index = Index::of_texts([
            (
                "Project kickoff.md",
                "---\naliases: [The start]\n---\n# Project kickoff\n\nProject kickoff",
            ),
            ("A.md", "Project kickoff, twice: the start"),
            ("B.md", "[[Project kickoff]] and Project kickoff"),
            ("C.md", "[it](Project%20kickoff.md) and Project kickoff"),
            ("D.md", "[[The start|x]] and Project kickoff"),
            ("E.md", "Nothing"),
        ]);
        assert_eq!(count(&index, Path::new("Project kickoff.md")), 2);
        assert_eq!(count(&index, Path::new("Gone.md")), 0);
    }

    #[test]
    fn what_is_ticked_becomes_a_link_that_reads_the_same() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let write = |rel: &str, text: &str| {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write(
            "Work/Project kickoff.md",
            "---\naliases: [Kick]\n---\n# Project kickoff\n",
        );
        write(
            "Diary.md",
            "---\ntitle: Kick\n---\r\nThe project kickoff went well.\r\nKick, and Kick.\r\n\r\n| A |\r\n| --- |\r\n| Kick |",
        );
        let library = library::scan(root, Settings::default().places()).unwrap();
        let index = Index::build(&library);
        let rel = Path::new("Work/Project kickoff.md");
        let mut sheet = Sheet::new(&library, rel).unwrap();
        assert!(sheet.is_reading() && sheet.words().is_empty());
        sheet.has(read(root, &index, rel));
        assert_eq!(sheet.counts(), (4, 4));
        assert_eq!(sheet.rows().len(), 5);
        assert_eq!(sheet.button(), "Link 4 Mentions");
        assert!(sheet.is_untouched());
        // The second is something else.
        sheet.turn(1);
        assert_eq!((sheet.counts(), sheet.at), ((4, 3), 1));
        assert!(!sheet.is_untouched());
        let (notes, edits) = sheet.edits(&index);
        assert_eq!(notes, [Path::new("Diary.md")]);
        assert_eq!(
            edits[0].1,
            "---\ntitle: Kick\n---\r\nThe [[project kickoff]] went well.\r\nKick, and [[Project kickoff|Kick]].\r\n\r\n| A |\r\n| --- |\r\n| [[Project kickoff\\|Kick]] |"
        );
        sheet.turn_all();
        assert_eq!((sheet.counts().1, sheet.all_button()), (0, "Tick All"));
        assert!(sheet.edits(&index).0.is_empty());
        sheet.turn_all();
        assert_eq!(sheet.counts().1, 4);
    }

    #[test]
    fn no_more_places_are_changed_than_are_shown() {
        let many = "Project kickoff\n\n".repeat(MOST + 7);
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Project kickoff.md"), "# Project kickoff\n").unwrap();
        std::fs::write(dir.path().join("Many.md"), many).unwrap();
        let library = library::scan(dir.path(), Settings::default().places()).unwrap();
        let index = Index::build(&library);
        let rel = Path::new("Project kickoff.md");
        let mut sheet = Sheet::new(&library, rel).unwrap();
        sheet.has(read(dir.path(), &index, rel));
        assert_eq!(sheet.counts().0, MOST);
        let said: String = sheet.words().into_iter().map(|(words, _)| words).collect();
        assert!(said.contains("7 more"), "{said}");
    }
}

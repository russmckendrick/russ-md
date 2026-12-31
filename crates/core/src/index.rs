//! The index: the text of every note, held in memory (the plan, sections 3.8 and 5.1).
//!
//! It is what full-text search reads, what tells which notes link to a note, which tags
//! each note has (decision 31), and where the names that wiki links resolve against come
//! from. It is built from a scan of the
//! notes folder and kept current by building it again from the next scan, which reads
//! only the notes that changed. Nothing is written anywhere: the index is never on disk,
//! so there is nothing to go stale and nothing in the notes folder but the notes.
//!
//! Building reads files, so it runs off the main thread. Searching is a scan of the text
//! in memory, and is quick enough to run on every keystroke for a few thousand notes;
//! the app still runs it off the main thread.

use crate::lang;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::SystemTime;

use jiff::civil::Date;
use unicode_normalization::UnicodeNormalization;

use crate::dates;
use crate::file_text::{self, Said, Texts};
use crate::front_matter;
use crate::library::{self, Library, Places};
use crate::links::{self, Names, Renames};
use crate::note;
use crate::passage::{self, Task};
use crate::tags;
use crate::todo;
use crate::words::{self, Stem};

/// How much of a matching line is shown, in characters.
const LINE_LENGTH: usize = 160;
/// How far into a line a match can be before the line is shown from nearer the match.
const LEAD: usize = 48;
/// The same for a line of a file, which is set in and shares its row with the page's number.
const LEAD_IN_FILE: usize = 22;

/// One note in the index.
#[derive(Debug)]
struct Entry {
    rel: PathBuf,
    title: String,
    modified: SystemTime,
    text: String,
    /// The text in lower case, byte for byte as long as the text, so that a position in
    /// one is the same position in the other.
    folded: String,
    folded_title: String,
    /// The other names its front matter gives it, as written.
    aliases: Vec<String>,
    /// What its front matter says its status is, for the board of notes.
    status: Option<String>,
    /// Its title and those, in lower case: a search for what it is called finds it first.
    folded_names: String,
    has_links: bool,
    /// The note's tags as [`tags::of_note`] reads them, each as first written.
    tags: Vec<String>,
    /// The same tags as keys, with every tag above a nested one: `work/clients` is
    /// here as `work` and `work/clients`.
    tag_keys: Vec<String>,
    /// Those of a note with todos that are not only in the line of one, with every tag above
    /// a nested one. They are for the note, and so for each of its todos.
    whole_note_keys: Vec<String>,
    /// The note's checkbox items, for the Todo view (the plan, section 3.14).
    tasks: Vec<Task>,
    /// The files it shows whose text can be read (the plan, section 3.34), worked out when
    /// they are first asked for.
    files: OnceLock<Vec<PathBuf>>,
    /// It is a saved web page and not a note (the plan, section 3.31). Its text is here
    /// for what must know every file, such as whether a picture is still used, and it is
    /// in nothing that lists notes.
    link: bool,
    /// The note has not been downloaded by a sync client, and was not read: there is
    /// no text, only the name the folder listing gave.
    unread: bool,
}

/// What a note is called: its title, and the other names it has.
#[derive(Clone, Copy, Debug)]
pub struct Called<'a> {
    pub rel: &'a Path,
    pub title: &'a str,
    pub aliases: &'a [String],
}

/// The text of every note, as of one scan.
#[derive(Clone, Debug, Default)]
pub struct Index {
    /// In the order of the scan: newest edit first.
    entries: Vec<Arc<Entry>>,
    names: Names,
    /// Every tag, worked out when the index is built, which is off the main thread.
    tags: Vec<TagCount>,
    /// Notes that could not be read. They are left out.
    pub problems: Vec<String>,
}

/// A file to be read for the index.
struct File<'a> {
    path: &'a Path,
    rel: &'a Path,
    title: &'a str,
    modified: SystemTime,
    cloud: bool,
    link: bool,
}

/// How much a search returns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// The most notes.
    pub notes: usize,
    /// The most matching lines shown for each note.
    pub lines: usize,
    /// The day it is, for `changed:week`. `None` is the day the computer has.
    pub today: Option<Date>,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            notes: 200,
            lines: 3,
            today: None,
        }
    }
}

/// A tag and how many notes have it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagCount {
    /// The tag's key: its name in lower case, `work/clients`.
    pub key: String,
    /// Its name as first written, `Work/Clients`.
    pub name: String,
    /// How many notes have it, or a tag nested under it.
    pub notes: usize,
    /// How many saved web pages have it, counted the same way.
    pub links: usize,
}

impl TagCount {
    /// How deep it is nested: 0 for `work`, 1 for `work/clients`.
    pub fn depth(&self) -> usize {
        self.key.matches('/').count()
    }

    /// The last part of its name, as the sidebar's tree shows it: `Clients`.
    pub fn leaf(&self) -> &str {
        self.name.rsplit('/').next().unwrap_or(&self.name)
    }
}

/// What a search found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Results {
    /// The notes that matched, up to the limit: those whose title matched first, those that
    /// needed a file they show last, and within that the newest edit first.
    pub found: Vec<Found>,
    /// How many notes matched in all.
    pub notes: usize,
    /// The words that are in no note, each with the nearest that is, which was looked for in
    /// its place. Empty when what was typed was found.
    pub instead: Vec<(String, String)>,
    /// The folder that `in:` named, as it was typed, when nothing is in one of that name.
    pub no_folder: Option<String>,
}

impl Results {
    /// Why nothing was found, when it is that no folder is called what `in:` said.
    pub fn no_folder_label(&self) -> Option<String> {
        let folder = self.no_folder.as_ref()?;
        Some(lang::search::nothing_is_in_a_folder_called(folder))
    }

    /// What was looked for in place of what was typed, in words, or `None` for just what was
    /// typed: `Nothing for “budgte”. Showing “budget”`.
    pub fn instead_label(&self) -> Option<String> {
        let list = |words: Vec<&String>| {
            words
                .iter()
                .map(|word| format!("“{word}”"))
                .collect::<Vec<_>>()
                .join(lang::search::and())
        };
        (!self.instead.is_empty()).then(|| {
            lang::search::nothing_for_showing(
                list(self.instead.iter().map(|(typed, _)| typed).collect()),
                list(self.instead.iter().map(|(_, used)| used).collect()),
            )
        })
    }
}

/// A word that is looked for.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Word {
    /// In lower case.
    text: String,
    /// What its other forms have in common, unless it was typed in quotes.
    stem: Option<Stem>,
    /// It was typed in quotes: nothing else will do.
    quoted: bool,
}

impl Word {
    fn new(text: String, quoted: bool) -> Self {
        let stem = words::stem(&text).filter(|_| !quoted);
        Word { text, stem, quoted }
    }

    /// Whether `folded` has it as it was typed, on its own or in a longer word.
    fn is_in(&self, folded: &str) -> bool {
        folded.contains(self.text.as_str())
    }

    /// Whether `folded` has it, or another form of it.
    fn or_a_form_is_in(&self, folded: &str) -> bool {
        self.is_in(folded)
            || self
                .stem
                .as_ref()
                .is_some_and(|stem| !words::with_stem(folded, stem).is_empty())
    }

    /// Every place that has it or another form of it, in no order.
    fn places(&self, folded: &str) -> Vec<Range<usize>> {
        let mut places: Vec<Range<usize>> = folded
            .match_indices(self.text.as_str())
            .map(|(at, found)| at..at + found.len())
            .collect();
        if let Some(stem) = &self.stem {
            places.extend(words::with_stem(folded, stem));
        }
        places
    }
}

/// What a part of a search asks of a note.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Ask {
    /// It has the word, or the tag when the word is one.
    Has(Word),
    /// It was last changed from the first of these days to the second.
    Changed(Date, Date),
    /// It is in a folder of this name, or in one inside it: the names of the folders, in
    /// lower case.
    In(Vec<String>),
    /// It has a todo that is still to be done, or with `true` one that is done.
    Todo { done: bool },
}

/// One part of a search as it was typed: `budget`, `#work`, `in:Work` or `-draft`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Part {
    ask: Ask,
    /// It had a `-` before it: the notes it would find are left out.
    without: bool,
    /// How it was typed, without the `-` and the quotes, for saying it back.
    typed: String,
}

impl Part {
    /// Whether what it asks is so of a note. A `-` before it is not looked at here.
    fn is_so(&self, entry: &Entry, files: &Texts) -> bool {
        match &self.ask {
            Ask::Has(word) => match tags::searched(&word.text) {
                Some(tag) => entry.tag_keys.contains(&tag),
                None => entry.has(word, files),
            },
            Ask::Changed(first, last) => dates::local(entry.modified)
                .is_some_and(|when| (*first..=*last).contains(&when.date)),
            Ask::In(folder) => entry.is_in(folder),
            Ask::Todo { done } => entry.todos(*done).next().is_some(),
        }
    }
}

/// One note a search found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub rel: PathBuf,
    pub title: String,
    /// Where the title matched, in bytes of the title.
    pub title_ranges: Vec<Range<usize>>,
    /// The matching lines, in order, up to the limit.
    pub lines: Vec<Line>,
    /// The files it shows that matched, in the order it shows them, each with its matching
    /// lines. They count towards the same limit, after the note's own.
    pub files: Vec<InFile>,
    /// The note and its title do not have every word: it was found with the help of `files`.
    pub by_files: bool,
    /// How many further lines matched and are not listed, in the note and in its files.
    pub more: usize,
}

/// What matched in a file a note shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InFile {
    /// Its path inside the notes folder.
    pub rel: PathBuf,
    pub kind: file_text::Kind,
    pub lines: Vec<FileLine>,
}

impl InFile {
    /// The file's name.
    pub fn name(&self) -> String {
        self.rel
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    }
}

/// One matching line of a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileLine {
    /// The page it is on, from 1. A picture has one.
    pub page: usize,
    /// Where the first match on it starts and ends, in bytes of the page's text.
    pub at: Range<usize>,
    /// The line as shown, cut down around the match if it is long.
    pub text: String,
    /// Where the matches are, in bytes of `text`.
    pub ranges: Vec<Range<usize>>,
}

/// One matching line of a note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// The line's number in the note, from 1.
    pub number: usize,
    /// Where the first match on the line starts and ends, in bytes of the note's text.
    pub at: Range<usize>,
    /// The same match as bytes from the start of its line, which is where it is in an
    /// editor whatever the file's line endings; a byte order mark at the start of the
    /// file is not counted.
    pub column: Range<usize>,
    /// The line as shown: trimmed, and cut down around the match if it is long.
    pub text: String,
    /// Where the matches are, in bytes of `text`.
    pub ranges: Vec<Range<usize>>,
}

/// A link to a note from another note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Backlink {
    /// The note the link is in.
    pub from: PathBuf,
    pub title: String,
    /// The line the link is on, from 1.
    pub line: usize,
    /// That line, trimmed.
    pub text: String,
}

impl Index {
    /// Reads every note a scan found.
    pub fn build(library: &Library) -> Self {
        Self::default().updated(library)
    }

    /// The index for a newer scan. A note whose file has not changed since this index
    /// read it is carried over; only new and changed notes are read.
    pub fn updated(&self, library: &Library) -> Self {
        let known: HashMap<&Path, &Arc<Entry>> = self
            .entries
            .iter()
            .map(|entry| (entry.rel.as_path(), entry))
            .collect();
        let mut problems = Vec::new();
        let notes = library.notes.iter().map(|note| File {
            path: &note.path,
            rel: &note.rel,
            title: &note.title,
            modified: note.modified,
            cloud: note.cloud,
            link: false,
        });
        let links = library.links.iter().map(|link| File {
            path: &link.path,
            rel: &link.rel,
            title: &link.page.title,
            modified: link.modified,
            cloud: link.cloud,
            link: true,
        });
        let entries: Vec<Arc<Entry>> = notes
            .chain(links)
            .filter_map(|note| {
                // A note that has not been downloaded is not read, since reading it
                // would fetch it. It is found by its name and not by what it says,
                // until it has been opened and the folder read again.
                if note.cloud {
                    return Some(match known.get(note.rel) {
                        Some(entry)
                            if entry.unread
                                && entry.title == note.title
                                && entry.link == note.link =>
                        {
                            Arc::clone(entry)
                        }
                        _ => Arc::new(Entry {
                            link: note.link,
                            ..Entry::unread(note.rel, note.title, note.modified)
                        }),
                    });
                }
                if let Some(entry) = known.get(note.rel)
                    && !entry.unread
                    && entry.link == note.link
                    && entry.modified == note.modified
                    && entry.title == note.title
                {
                    return Some(Arc::clone(entry));
                }
                match library::read_note(note.path) {
                    Ok(text) => Some(Arc::new(Entry {
                        link: note.link,
                        ..Entry::new(note.rel, note.title, note.modified, text)
                    })),
                    Err(error) => {
                        problems.push(error.to_string());
                        None
                    }
                }
            })
            .collect();
        Self {
            tags: count_tags(&entries),
            entries,
            names: Names::of(library),
            problems,
        }
    }

    /// The notes whose text is not what it was in `before`, which held them too: each with
    /// the text it had, the text it has, and when its file was changed.
    pub fn changed_since<'a>(
        &'a self,
        before: &'a Index,
    ) -> impl Iterator<Item = (&'a Path, &'a str, &'a str, SystemTime)> {
        let known: HashMap<&Path, &Arc<Entry>> = before
            .entries
            .iter()
            .filter(|entry| !entry.unread)
            .map(|entry| (entry.rel.as_path(), entry))
            .collect();
        self.entries.iter().filter_map(move |entry| {
            let was = known.get(entry.rel.as_path())?;
            let differs = !entry.unread && !Arc::ptr_eq(was, entry) && was.text != entry.text;
            differs.then_some((
                entry.rel.as_path(),
                was.text.as_str(),
                entry.text.as_str(),
                entry.modified,
            ))
        })
    }

    /// An index of notes given as text, for tests and for callers that hold the text
    /// already. Each is a path inside the notes folder and what the note holds.
    pub fn of_texts<'a>(notes: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let entries: Vec<Arc<Entry>> = notes
            .into_iter()
            .map(|(rel, text)| {
                let rel = Path::new(rel);
                let fallback = rel
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let title = note::summarise(text, &fallback).title;
                Arc::new(Entry::new(
                    rel,
                    &title,
                    SystemTime::UNIX_EPOCH,
                    text.to_owned(),
                ))
            })
            .collect();
        let names = Names::with_aliases(
            entries
                .iter()
                .map(|entry| (entry.rel.as_path(), entry.aliases.as_slice())),
        );
        Self {
            tags: count_tags(&entries),
            entries,
            names,
            problems: Vec::new(),
        }
    }

    /// The notes, without the saved web pages.
    fn notes(&self) -> impl Iterator<Item = &Arc<Entry>> + Clone {
        self.entries.iter().filter(|entry| !entry.link)
    }

    /// How many notes are in the index.
    pub fn len(&self) -> usize {
        self.notes().count()
    }

    pub fn is_empty(&self) -> bool {
        self.notes().next().is_none()
    }

    /// The names wiki links resolve against.
    pub fn names(&self) -> &Names {
        &self.names
    }

    /// The text of every note and saved web page but those `except` picks out, or `None`
    /// when the index does not hold the text of every one: one has not been downloaded, or
    /// could not be read.
    pub fn texts_but(&self, except: impl Fn(&Path) -> bool) -> Option<Vec<&str>> {
        if !self.problems.is_empty() || self.entries.iter().any(|entry| entry.unread) {
            return None;
        }
        Some(
            self.entries
                .iter()
                .filter(|entry| !except(&entry.rel))
                .map(|entry| entry.text.as_str())
                .collect(),
        )
    }

    /// The text of the note at `rel` as the index read it. There is none for a note
    /// that has not been downloaded, which the index does not read.
    pub fn text(&self, rel: &Path) -> Option<&str> {
        self.entry(rel)
            .filter(|entry| !entry.unread)
            .map(|entry| entry.text.as_str())
    }

    /// The path and the text of every note that has been read.
    pub fn texts(&self) -> impl Iterator<Item = (&Path, &str)> {
        self.notes()
            .filter(|entry| !entry.unread)
            .map(|entry| (entry.rel.as_path(), entry.text.as_str()))
    }

    /// The notes whose text, in lower case, `is_wanted`: the path, the text, and that in lower
    /// case.
    pub(crate) fn texts_that(
        &self,
        is_wanted: impl Fn(&str) -> bool,
    ) -> impl Iterator<Item = (&Path, &str, &str)> {
        self.notes()
            .filter(move |entry| !entry.unread && is_wanted(&entry.folded))
            .map(|entry| {
                (
                    entry.rel.as_path(),
                    entry.text.as_str(),
                    entry.folded.as_str(),
                )
            })
    }

    /// The files the notes show whose text can be read, those of the newest note first. One
    /// that two notes show is here twice.
    pub(crate) fn files_with_text(&self) -> impl Iterator<Item = &Path> {
        self.notes()
            .flat_map(|entry| entry.files())
            .map(PathBuf::as_path)
    }

    /// The title of the note at `rel`.
    pub fn title(&self, rel: &Path) -> Option<&str> {
        self.entry(rel).map(|entry| entry.title.as_str())
    }

    fn entry(&self, rel: &Path) -> Option<&Entry> {
        self.entries
            .iter()
            .find(|entry| entry.rel == rel)
            .map(Arc::as_ref)
    }

    /// What every note is called, newest edit first: what is offered after `[[`.
    pub fn called(&self) -> impl Iterator<Item = Called<'_>> {
        self.notes().map(|entry| Called {
            rel: &entry.rel,
            title: &entry.title,
            aliases: &entry.aliases,
        })
    }

    // ----- Tags ----------------------------------------------------------------------------

    /// Every tag the notes have, in the order of their keys, so that a nested tag comes
    /// straight after the tag it is under. A tag above a nested one is listed even when
    /// no note has it on its own.
    pub fn tags(&self) -> &[TagCount] {
        &self.tags
    }

    /// The notes listed under the tag `key`: those with the tag or one nested under it.
    pub fn tagged(&self, key: &str) -> HashSet<PathBuf> {
        let key = tags::key(key);
        self.notes()
            .filter(|entry| entry.tag_keys.contains(&key))
            .map(|entry| entry.rel.clone())
            .collect()
    }

    /// The saved web pages with the tag `key`, or one nested under it.
    pub fn links_tagged(&self, key: &str) -> HashSet<PathBuf> {
        let key = tags::key(key);
        self.entries
            .iter()
            .filter(|entry| entry.link && entry.tag_keys.contains(&key))
            .map(|entry| entry.rel.clone())
            .collect()
    }

    /// The tags of the note at `rel`, each as first written.
    pub fn tags_of(&self, rel: &Path) -> &[String] {
        self.entry(rel).map_or(&[], |entry| entry.tags.as_slice())
    }

    /// The keys of the tags that a note with todos has for all of them: every one but those
    /// that are only in the line of a todo, which are that todo's.
    pub fn tags_for_todos(&self, rel: &Path) -> &[String] {
        self.entry(rel)
            .map_or(&[], |entry| entry.whole_note_keys.as_slice())
    }

    /// What one note says its status is.
    pub fn status(&self, rel: &Path) -> Option<&str> {
        self.entry(rel)?.status.as_deref()
    }

    /// What each note says its status is ([`crate::note_board`]), for those that say it.
    pub fn statuses(&self) -> HashMap<&Path, &str> {
        let notes = self.entries.iter().filter(|entry| !entry.link);
        notes
            .filter_map(|entry| Some((entry.rel.as_path(), entry.status.as_deref()?)))
            .collect()
    }

    // ----- Todos ---------------------------------------------------------------------------

    /// Every note's checkbox items, a group to a note, in the order the Todo view shows
    /// them ([`todo::gather`]). `places` has the folder named for the days, and the one
    /// whose notes are templates.
    pub fn todos(&self, library: &Library, places: Places) -> Vec<todo::Group> {
        let tasks: HashMap<&Path, &[Task]> = self
            .entries
            .iter()
            .filter(|entry| !entry.unread && !entry.tasks.is_empty())
            .map(|entry| (entry.rel.as_path(), entry.tasks.as_slice()))
            .collect();
        todo::gather(library, places, |rel| tasks.get(rel).copied())
    }

    // ----- Search --------------------------------------------------------------------------

    /// Searches the text and the title of every note.
    ///
    /// What is typed is split into words at white space; a part in double quotes stays
    /// together. A note matches when it holds every word, anywhere, whatever the case.
    /// The lines listed for it are the ones holding any of the words.
    ///
    /// Another form of a word, `invoice` for `invoices`, will do, unless it was typed in
    /// quotes. Notes with the words as they were typed come before those. A word that is in
    /// no note in any form is taken for a slip, and the nearest that is in one is looked for
    /// instead ([`Results::instead`]).
    ///
    /// A word that is a tag, `#work`, matches the notes with that tag or one nested under
    /// it, written in the text or in the front matter, and not a note that only has the
    /// letters. With no other words, the lines listed are those where the tag is written.
    ///
    /// Three more narrow it to some of the notes. `changed:week` is those changed lately,
    /// `in:Work` those in a folder of that name or one inside it, and `todo:open` or
    /// `todo:done` those with such a todo, whose lines are listed when there are no other
    /// words. A `-` before any of these, or before a word, leaves out the notes it would
    /// have found.
    pub fn search(&self, typed: &str, limits: Limits) -> Results {
        self.search_with(typed, limits, &Texts::default())
    }

    /// The same search, which also looks in what the files the notes show say (the plan,
    /// section 3.34). A note matches when it, its title and its files hold every word
    /// between them; words in quotes must be together in one of them, or on one page. A tag
    /// is never looked for in a file.
    pub fn search_with(&self, typed: &str, limits: Limits, files: &Texts) -> Results {
        self.search_in(self.notes(), typed, limits, files)
    }

    /// The same search of the saved web pages. They are apart, so that one never stands
    /// among notes unless whoever shows them says which it is.
    pub fn search_links(&self, typed: &str, limits: Limits) -> Results {
        let links = self.entries.iter().filter(|entry| entry.link);
        self.search_in(links, typed, limits, &Texts::default())
    }

    fn search_in<'a>(
        &self,
        entries: impl Iterator<Item = &'a Arc<Entry>> + Clone,
        typed: &str,
        limits: Limits,
        files: &Texts,
    ) -> Results {
        let today = limits.today.unwrap_or_else(dates::today);
        let parts = typed_parts(typed, today);
        if parts.is_empty() {
            return Results::default();
        }
        // A word that is wanted is what is looked for and shown. Everything else says which
        // notes to look in.
        let mut tag_words: Vec<Word> = Vec::new();
        let mut text_words: Vec<Word> = Vec::new();
        let mut within: Vec<Part> = Vec::new();
        for part in parts {
            match part.ask {
                Ask::Has(word) if !part.without => {
                    if tags::searched(&word.text).is_some() {
                        tag_words.push(word);
                    } else {
                        text_words.push(word);
                    }
                }
                _ => within.push(part),
            }
        }
        let no_folder = within
            .iter()
            .filter(|part| !part.without && matches!(part.ask, Ask::In(_)))
            .find(|part| !entries.clone().any(|entry| part.is_so(entry, files)))
            .map(|part| part.typed.clone());
        if no_folder.is_some() {
            return Results {
                no_folder,
                ..Results::default()
            };
        }
        // The todos asked for are what to show when no word is.
        let todos = within.iter().find_map(|part| match part.ask {
            Ask::Todo { done } if !part.without && text_words.is_empty() => Some(done),
            _ => None,
        });
        let within = &within;
        let every = entries.clone();
        let entries = entries.filter(move |entry| {
            within
                .iter()
                .all(|part| part.is_so(entry, files) != part.without)
        });
        let results = matching(
            entries.clone(),
            &tag_words,
            &text_words,
            todos,
            limits,
            files,
        );
        if results.notes > 0 || text_words.is_empty() {
            return results;
        }
        let instead = nearest(every, entries.clone(), &mut text_words, files);
        if instead.is_empty() {
            return results;
        }
        let mut results = matching(entries, &tag_words, &text_words, todos, limits, files);
        if results.notes > 0 {
            results.instead = instead;
        }
        results
    }

    // ----- Links ---------------------------------------------------------------------------

    /// The links to the note at `rel` from other notes, in the order of the index.
    pub fn backlinks(&self, rel: &Path) -> Vec<Backlink> {
        let mut found = Vec::new();
        for entry in self.notes().filter(|entry| entry.has_links) {
            if entry.rel == rel {
                continue;
            }
            for link in links::find(&entry.text) {
                let target = &entry.text[link.target.clone()];
                if target.is_empty() || self.names.resolve(&entry.rel, target) != Some(rel) {
                    continue;
                }
                let (number, line) = line_at(&entry.text, link.range.start);
                found.push(Backlink {
                    from: entry.rel.clone(),
                    title: entry.title.clone(),
                    line: number,
                    text: entry.text[line].trim().to_owned(),
                });
            }
        }
        found
    }

    /// The notes that may hold a link, by where they are after `renames`: the ones to
    /// read when links are rewritten. A note with neither `[[` nor `](` in it holds no
    /// wiki link and no ordinary link or image, and is not worth reading.
    pub fn linking(&self, renames: &Renames) -> Vec<PathBuf> {
        self.entries
            .iter()
            .filter(|entry| entry.has_links)
            .map(|entry| renames.now(&entry.rel).to_path_buf())
            .collect()
    }
}

impl Entry {
    fn new(rel: &Path, title: &str, modified: SystemTime, text: String) -> Self {
        let aliases = front_matter::aliases(&text);
        let status = front_matter::status(&text);
        let names = std::iter::once(title).chain(aliases.iter().map(String::as_str));
        let folded_names = names.map(fold).collect::<Vec<_>>().join("\n");
        let tags = tags::of_note(&text);
        let tag_keys = tags::keys(&tags);
        let tasks = passage::tasks(&text);
        let whole_note_keys = if tasks.is_empty() || tags.is_empty() {
            Vec::new()
        } else {
            tags::keys(&tags::beside_todos(&text, &tasks))
        };
        Self {
            rel: rel.to_path_buf(),
            title: title.to_owned(),
            modified,
            folded: fold(&text),
            folded_title: fold(title),
            aliases,
            status,
            folded_names,
            has_links: text.contains("[[") || text.contains("]("),
            tags,
            tag_keys,
            whole_note_keys,
            tasks,
            files: OnceLock::new(),
            text,
            link: false,
            unread: false,
        }
    }

    /// The files it shows whose text can be read. A saved web page has none: what it shows
    /// is not the user's own.
    fn files(&self) -> &[PathBuf] {
        if self.link || self.unread {
            return &[];
        }
        self.files
            .get_or_init(|| file_text::shown_in(&self.rel, &self.text))
    }

    /// Those of its files that say something, with what they say.
    fn said<'a>(&'a self, files: &'a Texts) -> Vec<(&'a Path, &'a Said)> {
        if files.is_empty() {
            return Vec::new();
        }
        self.files()
            .iter()
            .filter_map(|rel| Some((rel.as_path(), files.get(rel)?)))
            .collect()
    }

    /// Whether a word is in the note, its title or the files it shows, in some form.
    fn has(&self, word: &Word, files: &Texts) -> bool {
        word.or_a_form_is_in(&self.folded)
            || word.or_a_form_is_in(&self.folded_title)
            || self
                .said(files)
                .iter()
                .any(|(_, said)| said.folded().iter().any(|page| word.or_a_form_is_in(page)))
    }

    /// Whether it is in a folder of this name, wherever that is, or in one inside it.
    fn is_in(&self, folder: &[String]) -> bool {
        let Some(place) = self.rel.parent() else {
            return false;
        };
        let place: Vec<String> = place
            .components()
            .map(|name| folder_name(&name.as_os_str().to_string_lossy()))
            .collect();
        place.windows(folder.len()).any(|names| names == folder)
    }

    /// Its todos that are done, or those that are not. A box with nothing after it, as a
    /// new daily note has, is not one yet.
    fn todos(&self, done: bool) -> impl Iterator<Item = &Task> {
        self.tasks
            .iter()
            .filter(move |task| task.done == done && !task.text.is_empty())
    }

    /// The lines of its todos that are done, or of those that are not, up to `limit`, and
    /// how many more there are. Nothing in them is marked: the whole line is what was found.
    fn todo_lines(&self, done: bool, limit: usize) -> (Vec<Line>, usize) {
        let mut lines = Vec::new();
        let mut more = 0;
        for task in self.todos(done) {
            if lines.len() == limit {
                more += 1;
                continue;
            }
            let (_, line) = line_at(&self.text, task.marker.start);
            let words = self.text[task.marker.end..line.end].trim();
            let from = words.as_ptr() as usize - self.text.as_ptr() as usize;
            let words = from..from + words.len();
            lines.push(Line {
                ranges: Vec::new(),
                ..shown(&self.text, task.line, line, &[words], LEAD)
            });
        }
        (lines, more)
    }

    /// Whether `#name` at `range` of the text is written as a tag there, or as the start
    /// of one nested under it.
    fn is_tag_at(&self, written: &[tags::Found], range: Range<usize>) -> bool {
        written.iter().any(|found| {
            found.range.start == range.start
                && (found.range.end == range.end
                    || self.text[range.end..found.range.end].starts_with('/'))
        })
    }

    /// The name each of [`Entry::tag_keys`] was first written with in this note: a tag
    /// above a nested one takes the start of the nested one's name.
    fn key_names(&self) -> impl Iterator<Item = String> + '_ {
        self.tag_keys.iter().map(|key| {
            let depth = key.matches('/').count();
            self.tags
                .iter()
                .find_map(|name| {
                    let parts: Vec<&str> = name.split('/').collect();
                    (parts.len() > depth && tags::key(&parts[..=depth].join("/")) == *key)
                        .then(|| parts[..=depth].join("/"))
                })
                .unwrap_or_else(|| key.clone())
        })
    }

    /// A note that is listed and has not been read.
    fn unread(rel: &Path, title: &str, modified: SystemTime) -> Self {
        Self {
            unread: true,
            ..Self::new(rel, title, modified, String::new())
        }
    }

    fn found(&self, words: &[Word], line_limit: usize) -> Found {
        let title_ranges = merged(
            words
                .iter()
                .flat_map(|word| word.places(&self.folded_title))
                .collect(),
        );
        // The heading that gives the note its title is shown as the title already.
        let title_line = note::title_line(&self.text);
        // The tags written in the note, read once, when a tag is searched for.
        let written = if words
            .iter()
            .any(|word| tags::searched(&word.text).is_some())
        {
            tags::find(&self.text)
        } else {
            Vec::new()
        };
        let hits = merged(
            words
                .iter()
                .flat_map(|word| {
                    let tag = tags::searched(&word.text).is_some();
                    let written = &written;
                    word.places(&self.folded)
                        .into_iter()
                        // A tag is shown where it is written as a tag, or a tag nested
                        // in it: not `#work` inside `#workshop` or `[[Note#Work]]`.
                        .filter(move |found| !tag || self.is_tag_at(written, found.clone()))
                })
                .collect(),
        );
        let mut lines: Vec<Line> = Vec::new();
        let mut more = 0;
        let mut counted_to = 0;
        let mut number = 1;
        let mut line: Option<(Range<usize>, Vec<Range<usize>>)> = None;
        let mut finish = |line: Option<(Range<usize>, Vec<Range<usize>>)>, number: usize| {
            let Some((range, hits)) = line else {
                return;
            };
            if title_line
                .as_ref()
                .is_some_and(|title| title.start < range.end && range.start < title.end)
            {
                return;
            }
            if lines.len() < line_limit {
                lines.push(shown(&self.text, number, range, &hits, LEAD));
            } else {
                more += 1;
            }
        };
        for hit in hits {
            if let Some((range, on_line)) = line.as_mut()
                && hit.start < range.end
            {
                on_line.push(hit);
                continue;
            }
            finish(line.take(), number);
            let (_, range) = line_at(&self.text, hit.start);
            number += self.text.as_bytes()[counted_to..range.start]
                .iter()
                .filter(|byte| **byte == b'\n')
                .count();
            counted_to = range.start;
            line = Some((range, vec![hit]));
        }
        finish(line, number);
        Found {
            rel: self.rel.clone(),
            title: self.title.clone(),
            title_ranges,
            lines,
            files: Vec::new(),
            by_files: false,
            more,
        }
    }

    /// The note with the lines of its files that match. When it was found only with their
    /// help, the lines listed are those with a word the note itself does not have, and there
    /// is room for one, so that the results say why it is there.
    fn found_with(
        &self,
        words: &[Word],
        limit: usize,
        said: &[(&Path, &Said)],
        needs_them: bool,
    ) -> Found {
        let mut found = self.found(words, if needs_them { limit.max(1) - 1 } else { limit });
        found.by_files = needs_them;
        let missing: Vec<&Word> = words
            .iter()
            .filter(|word| {
                needs_them
                    && !word.or_a_form_is_in(&self.folded)
                    && !word.or_a_form_is_in(&self.folded_title)
            })
            .collect();
        let mut room = limit.max(1).saturating_sub(found.lines.len());
        for (rel, said) in said {
            let Some(kind) = file_text::kind(rel) else {
                continue;
            };
            let mut lines = Vec::new();
            for (number, (page, folded)) in said.pages().enumerate() {
                for (line, hits) in lines_with(page, folded, words) {
                    if !missing.is_empty()
                        && !missing
                            .iter()
                            .any(|word| word.or_a_form_is_in(&folded[line.clone()]))
                    {
                        continue;
                    }
                    if room == 0 {
                        found.more += 1;
                        continue;
                    }
                    room -= 1;
                    lines.push(shown_in_file(page, number + 1, line, &hits));
                }
            }
            if !lines.is_empty() {
                found.files.push(InFile {
                    rel: rel.to_path_buf(),
                    kind,
                    lines,
                });
            }
        }
        found
    }
}

/// The lines of a page that have any of the words, each with where they are in the page. A
/// phrase that runs over the end of a line makes one of the lines it is on.
fn lines_with(page: &str, folded: &str, words: &[Word]) -> Vec<(Range<usize>, Vec<Range<usize>>)> {
    let hits = merged(words.iter().flat_map(|word| word.places(folded)).collect());
    let mut lines: Vec<(Range<usize>, Vec<Range<usize>>)> = Vec::new();
    for hit in hits {
        let end = page[hit.end..]
            .find('\n')
            .map_or(page.len(), |at| hit.end + at);
        match lines.last_mut() {
            Some((line, on_line)) if hit.start < line.end => {
                line.end = line.end.max(end);
                on_line.push(hit);
            }
            _ => {
                let start = page[..hit.start].rfind('\n').map_or(0, |at| at + 1);
                lines.push((start..end, vec![hit]));
            }
        }
    }
    lines
}

/// A matching line of a file as it is shown.
fn shown_in_file(page: &str, number: usize, line: Range<usize>, hits: &[Range<usize>]) -> FileLine {
    let text = page[line.clone()].replace('\n', " ");
    let hits: Vec<Range<usize>> = hits
        .iter()
        .map(|hit| hit.start - line.start..hit.end - line.start)
        .collect();
    let shown = shown(&text, number, 0..text.len(), &hits, LEAD_IN_FILE);
    FileLine {
        page: number,
        at: line.start + shown.at.start..line.start + shown.at.end,
        text: shown.text,
        ranges: shown.ranges,
    }
}

/// The entries with every one of the words, those whose title or other names have them first and those that
/// needed one of their `files` last. With `todos`, the lines shown are of the todos that are
/// done, or are not.
fn matching<'a>(
    entries: impl Iterator<Item = &'a Arc<Entry>>,
    tag_words: &[Word],
    text_words: &[Word],
    todos: Option<bool>,
    limits: Limits,
    files: &Texts,
) -> Results {
    let wanted_tags: Vec<String> = tag_words
        .iter()
        .filter_map(|word| tags::searched(&word.text))
        .collect();
    // The words whose places are shown: the tags themselves when nothing else is
    // looked for.
    let shown_words = if text_words.is_empty() {
        tag_words
    } else {
        text_words
    };
    // In the title as typed, in the title in some form, in the note as typed, in the note in
    // some form, and the last two again with the help of its files.
    let mut lists: [Vec<Found>; 6] = Default::default();
    let mut notes = 0;
    for entry in entries {
        if !wanted_tags.iter().all(|tag| entry.tag_keys.contains(tag)) {
            continue;
        }
        let (title, text) = (entry.folded_title.as_str(), entry.folded.as_str());
        let names = entry.folded_names.as_str();
        let as_typed = text_words
            .iter()
            .all(|word| word.is_in(text) || word.is_in(title));
        let in_note = as_typed
            || text_words
                .iter()
                .all(|word| word.or_a_form_is_in(text) || word.or_a_form_is_in(title));
        let said = if text_words.is_empty() {
            Vec::new()
        } else {
            entry.said(files)
        };
        let in_files = |has: fn(&Word, &str) -> bool| {
            !said.is_empty()
                && text_words.iter().all(|word| {
                    has(word, text)
                        || has(word, title)
                        || said
                            .iter()
                            .any(|(_, said)| said.folded().iter().any(|page| has(word, page)))
                })
        };
        if !in_note && !in_files(Word::or_a_form_is_in) {
            continue;
        }
        notes += 1;
        let list = if text_words.is_empty() {
            2
        } else if !in_note {
            if in_files(Word::is_in) { 4 } else { 5 }
        } else if text_words.iter().all(|word| word.is_in(names)) {
            0
        } else if text_words.iter().all(|word| word.or_a_form_is_in(names)) {
            1
        } else if as_typed {
            2
        } else {
            3
        };
        // Past the limit the note is only counted. Each list is kept to the limit on its
        // own, since those of one come before all of the next.
        if lists[list].len() < limits.notes {
            let mut found = entry.found_with(shown_words, limits.lines, &said, !in_note);
            if let Some(done) = todos {
                (found.lines, found.more) = entry.todo_lines(done, limits.lines);
            }
            lists[list].push(found);
        }
    }
    let mut found: Vec<Found> = lists.into_iter().flatten().collect();
    found.truncate(limits.notes);
    Results {
        found,
        notes,
        ..Results::default()
    }
}

/// Puts the nearest word there is in `entries` in place of each that is in none of `every`
/// one, and says which. Nothing is changed when one of them has none near it, since the search
/// would find nothing still. A word is looked for in the notes first, and only when there is
/// none near it in what their files say, where a word may be one that was read wrongly.
fn nearest<'a>(
    every: impl Iterator<Item = &'a Arc<Entry>> + Clone,
    entries: impl Iterator<Item = &'a Arc<Entry>> + Clone,
    wanted: &mut [Word],
    files: &Texts,
) -> Vec<(String, String)> {
    let mut instead = Vec::new();
    let mut changed = wanted.to_vec();
    for word in &mut changed {
        // One that is in a note the search does not look in is no slip.
        if every.clone().any(|entry| entry.has(word, files)) {
            continue;
        }
        let Some(mut to) = words::Nearest::new(&word.text).filter(|_| !word.quoted) else {
            return Vec::new();
        };
        // How many slips each is away, and in how many notes it is.
        let mut near: HashMap<&str, (usize, usize)> = HashMap::new();
        for entry in entries.clone() {
            let mut here = HashSet::new();
            for candidate in words::words(&entry.folded).chain(words::words(&entry.folded_title)) {
                if let Some(slips) = to.slips(candidate)
                    && here.insert(candidate)
                {
                    near.entry(candidate).or_insert((slips, 0)).1 += 1;
                }
            }
        }
        if near.is_empty() {
            for entry in entries.clone() {
                let said = entry.said(files);
                let mut here = HashSet::new();
                for candidate in said
                    .iter()
                    .flat_map(|(_, said)| said.folded())
                    .flat_map(|page| words::words(page))
                {
                    if let Some(slips) = to.slips(candidate)
                        && here.insert(candidate)
                    {
                        near.entry(candidate).or_insert((slips, 0)).1 += 1;
                    }
                }
            }
        }
        let best = near.into_iter().min_by_key(|(candidate, (slips, notes))| {
            (*slips, std::cmp::Reverse(*notes), *candidate)
        });
        let Some((best, _)) = best else {
            return Vec::new();
        };
        let typed = std::mem::replace(word, Word::new(best.to_owned(), false));
        instead.push((typed.text, best.to_owned()));
    }
    wanted.clone_from_slice(&changed);
    instead
}

/// Every tag the entries have, as [`Index::tags`] gives them.
fn count_tags(entries: &[Arc<Entry>]) -> Vec<TagCount> {
    let mut counts: BTreeMap<&str, (String, usize, usize)> = BTreeMap::new();
    for entry in entries {
        for (key, name) in entry.tag_keys.iter().zip(entry.key_names()) {
            let count = counts.entry(key).or_insert_with(|| (name, 0, 0));
            if entry.link {
                count.2 += 1;
            } else {
                count.1 += 1;
            }
        }
    }
    counts
        .into_iter()
        .map(|(key, (name, notes, links))| TagCount {
            key: key.to_owned(),
            name,
            notes,
            links,
        })
        .collect()
}

/// Every place `typed` is in `text`, whatever its case, in order and without overlaps.
/// Nothing typed finds nothing.
pub(crate) fn occurrences(text: &str, typed: &str) -> Vec<Range<usize>> {
    let wanted = fold(typed);
    if wanted.is_empty() {
        return Vec::new();
    }
    // Folding keeps every position, so a place in the folded text is the same place in
    // the text.
    fold(text)
        .match_indices(wanted.as_str())
        .map(|(at, found)| at..at + found.len())
        .collect()
}

/// What asks when a note was last changed.
const CHANGED: &str = "changed:";
/// What asks which folder it is in.
const IN: &str = "in:";
/// What asks whether it has a todo of a kind, and the two kinds.
const TODO: &str = "todo:";
const OPEN: &str = "open";
const DONE: &str = "done";

/// The first and the last day that what follows `changed:` asks for: `today`, `yesterday`, a
/// `week`, a `month` or a `year` up to today, a day as `2026-12-25`, or a month as `2026-12`.
fn changed_within(asked: &str, today: Date) -> Option<(Date, Date)> {
    let back = |days: i64| Some((dates::add_days(today, -days), today));
    match asked {
        "today" => back(0),
        "yesterday" => {
            let day = dates::add_days(today, -1);
            Some((day, day))
        }
        "week" => back(6),
        "month" => back(29),
        "year" => back(364),
        day => match dates::parse_daily_stem(day) {
            Some(day) => Some((day, day)),
            None => {
                let first = dates::parse_daily_stem(&format!("{day}-01"))?;
                let next = dates::add_months(first, 1);
                Some((first, dates::add_days(next, -1)))
            }
        },
    }
}

/// A folder's name as two of them are compared. A disk may keep an accent apart from its
/// letter, which a keyboard does not.
fn folder_name(name: &str) -> String {
    links::fold(&name.nfc().collect::<String>())
}

/// The names of the folders in `Work/Clients`, or `None` when there are none.
fn folder_names(typed: &str) -> Option<Vec<String>> {
    let names: Vec<String> = typed
        .split('/')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(folder_name)
        .collect();
    (!names.is_empty()).then_some(names)
}

/// What begins with a quotation mark, up to the next one, and what is after that.
fn in_quotes(text: &str) -> Option<(&str, &str)> {
    let inside = text.strip_prefix('"')?;
    Some(inside.split_once('"').unwrap_or((inside, "")))
}

/// The parts of a search, split at white space.
///
/// Double quotes keep words together, at the start of a part, after its `-` or after
/// `in:`. What is in them is only words, whatever it says. A `-` leaves out what is after it
/// when that is a letter, a number, a tag or in quotes, so `--json` and `->` are looked for as
/// they are. `changed:` and `todo:` with something they do not know is a word like any other.
fn typed_parts(typed: &str, today: Date) -> Vec<Part> {
    let mut parts: Vec<Part> = Vec::new();
    let mut rest = typed.trim_start();
    while !rest.is_empty() {
        let after = rest.strip_prefix('-').filter(|after| {
            after.starts_with(|next: char| next.is_alphanumeric() || matches!(next, '"' | '#'))
        });
        let without = after.is_some();
        rest = after.unwrap_or(rest);
        let folder = rest
            .get(..IN.len())
            .filter(|start| start.eq_ignore_ascii_case(IN))
            .and_then(|_| in_quotes(&rest[IN.len()..]));
        let (ask, said, after) = if let Some((said, after)) = in_quotes(rest) {
            let word = fold(said.trim());
            let ask = (!word.is_empty()).then(|| Ask::Has(Word::new(word, true)));
            (ask, said.trim(), after)
        } else if let Some((said, after)) = folder {
            (folder_names(said).map(Ask::In), said.trim(), after)
        } else {
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            let (said, after) = rest.split_at(end);
            let word = fold(said);
            if word.starts_with(IN) {
                // A folder that is still to be typed asks for nothing yet.
                let named = &said[IN.len()..];
                (folder_names(named).map(Ask::In), named, after)
            } else {
                let days = word
                    .strip_prefix(CHANGED)
                    .and_then(|asked| changed_within(asked, today))
                    .map(|(first, last)| Ask::Changed(first, last));
                let todo = match word.strip_prefix(TODO) {
                    Some(OPEN) => Some(Ask::Todo { done: false }),
                    Some(DONE) => Some(Ask::Todo { done: true }),
                    _ => None,
                };
                let ask = days.or(todo).unwrap_or(Ask::Has(Word::new(word, false)));
                (Some(ask), said, after)
            }
        };
        rest = after.trim_start();
        let Some(ask) = ask else {
            continue;
        };
        let same = |other: &Part| {
            other.without == without
                && match (&other.ask, &ask) {
                    (Ask::Has(one), Ask::Has(other)) => one.text == other.text,
                    (one, other) => one == other,
                }
        };
        if !parts.iter().any(same) {
            parts.push(Part {
                ask,
                without,
                typed: said.trim_matches('/').to_owned(),
            });
        }
    }
    parts
}

/// Text in lower case, byte for byte as long as it was. A character whose lower case
/// takes a different number of bytes is left as it is; there are a handful, and leaving
/// them means a position in the folded text is the same position in the text.
pub(crate) fn fold(text: &str) -> String {
    let mut folded = String::with_capacity(text.len());
    for character in text.chars() {
        if character.is_ascii() {
            folded.push(character.to_ascii_lowercase());
            continue;
        }
        let mut lowered = character.to_lowercase();
        match (lowered.next(), lowered.next()) {
            (Some(one), None) if one.len_utf8() == character.len_utf8() => folded.push(one),
            _ => folded.push(character),
        }
    }
    folded
}

/// Ranges in order, with any that overlap or touch made one.
fn merged(mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    ranges.sort_by_key(|range| (range.start, range.end));
    let mut out: Vec<Range<usize>> = Vec::with_capacity(ranges.len());
    for range in ranges {
        match out.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => out.push(range),
        }
    }
    out
}

/// The number, from 1, and the range of the line holding the position `at`. The range
/// leaves out the line break.
fn line_at(text: &str, at: usize) -> (usize, Range<usize>) {
    let at = at.min(text.len());
    let start = text[..at].rfind('\n').map_or(0, |before| before + 1);
    let end = text[at..].find('\n').map_or(text.len(), |after| at + after);
    let end = if text[start..end].ends_with('\r') {
        end - 1
    } else {
        end
    };
    let number = 1 + text.as_bytes()[..start]
        .iter()
        .filter(|byte| **byte == b'\n')
        .count();
    (number, start..end.max(start))
}

/// A matching line as it is shown: without the white space around it, and starting near
/// the first match when that is a long way in.
pub(crate) fn shown(
    text: &str,
    number: usize,
    line: Range<usize>,
    hits: &[Range<usize>],
    most_before: usize,
) -> Line {
    let first = hits.first().cloned().unwrap_or(line.start..line.start);
    let whole = &text[line.clone()];
    let mut start = line.start + (whole.len() - whole.trim_start().len());
    let end_of_line = line.start + whole.trim_end().len();
    let mut lead = String::new();
    if text[start..first.start.max(start)].chars().count() > most_before {
        // Start a little before the match, at the start of a word where there is one.
        let back = text[start..first.start]
            .char_indices()
            .rev()
            .nth(most_before / 2)
            .map_or(start, |(at, _)| start + at);
        start = text[back..first.start]
            .find(char::is_whitespace)
            .map_or(back, |space| back + space + 1);
        lead.push('…');
    }
    let mut end = text[start..end_of_line]
        .char_indices()
        .nth(LINE_LENGTH)
        .map_or(end_of_line, |(at, _)| start + at);
    // Never cut a match in two.
    if let Some(cut) = hits.iter().find(|hit| hit.start < end && end < hit.end) {
        end = cut.end.min(end_of_line);
    }
    let mut shown = lead.clone();
    shown.push_str(&text[start..end]);
    if end < end_of_line {
        shown.push('…');
    }
    let ranges = hits
        .iter()
        .filter(|hit| hit.start >= start && hit.end <= end)
        .map(|hit| hit.start - start + lead.len()..hit.end - start + lead.len())
        .collect();
    let mark = if line.start == 0 && text.starts_with('\u{feff}') {
        '\u{feff}'.len_utf8()
    } else {
        0
    };
    let from = line.start + mark;
    Line {
        number,
        column: first.start.saturating_sub(from)..first.end.saturating_sub(from),
        at: first,
        text: shown,
        ranges,
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::single_range_in_vec_init
)]
mod tests {
    use super::*;
    use std::fs;

    /// The titles a search of `notes`, each a path and its text, finds, in order of name.
    fn titles_for(notes: &[(&str, &str)], typed: &str) -> String {
        let index = Index::of_texts(notes.iter().copied());
        let found = index.search(typed, Limits::default()).found;
        let mut names: Vec<String> = found
            .iter()
            .filter_map(|note| Some(note.rel.file_stem()?.to_string_lossy().into_owned()))
            .collect();
        names.sort_unstable();
        names.join(" ")
    }

    #[test]
    fn a_part_with_a_dash_before_it_leaves_out_what_it_would_find() {
        let notes = [
            ("Work/A.md", "# A\n\nThe budget is a draft. #work/clients"),
            (
                "Work/B.md",
                "# B\n\nThe budget, agreed. #work\n\n- [ ] Send it",
            ),
            ("Home/C.md", "# C\n\nTwo invoices and a budget\n\n- [x] Pay"),
            ("D.md", "# D\n\nUse --json, or a -> b. A first draft"),
        ];
        for (typed, wanted) in [
            ("budget", "A B C"),
            ("budget -draft", "B C"),
            ("-draft budget", "B C"),
            ("budget -DRAFT", "B C"),
            // Another form of a word is found, so it is left out too.
            ("budget -invoice", "A B"),
            ("budget -\"a draft\"", "B C"),
            ("budget -\"draft a\"", "A B C"),
            ("budget -#work", "C"),
            ("budget -#work/clients", "B C"),
            ("budget -in:work", "C"),
            ("budget -todo:open", "A C"),
            ("budget -draft -invoice", "B"),
            // Nothing need be wanted.
            ("-budget", "D"),
            ("-in:Work -in:Home", "D"),
            // The same word both ways finds nothing, and is no slip.
            ("budget -budget", ""),
            // A dash that is only a dash.
            ("--json", "D"),
            ("->", "D"),
            ("\"-> b\"", "D"),
            ("\"-draft\"", ""),
        ] {
            assert_eq!(titles_for(&notes, typed), wanted, "{typed}");
        }
    }

    #[test]
    fn a_search_can_keep_to_a_folder() {
        let notes = [
            ("Work/A.md", "Budget"),
            ("Work/Clients/B.md", "Budget"),
            ("Old/Work/C.md", "Budget"),
            ("Workshop/D.md", "Budget"),
            ("Big Project/E.md", "Budget"),
            ("F.md", "Budget, in:Work"),
            // As a disk may have it, with the accent apart.
            ("Cafe\u{301}/G.md", "Menu"),
        ];
        for (typed, wanted) in [
            ("in:Work", "A B C"),
            ("in:work budget", "A B C"),
            ("IN:work/", "A B C"),
            ("in:Work/Clients", "B"),
            ("in:Clients", "B"),
            ("in:caf\u{e9}", "G"),
            ("in:Old in:Work", "C"),
            ("in:\"Big Project\"", "E"),
            ("in:\"big  project\" budget", "E"),
            ("budget -in:\"Big Project\" -in:Work", "D F"),
            // It is a word in quotes.
            ("\"in:Work\"", "F"),
            // A folder still to be typed asks for nothing.
            ("budget in:", "A B C D E F"),
            ("in:", ""),
            ("in:Wor", ""),
        ] {
            assert_eq!(titles_for(&notes, typed), wanted, "{typed}");
        }
    }

    #[test]
    fn a_folder_nothing_is_in_is_said() {
        let index = Index::of_texts([("Work/A.md", "Budget"), ("B.md", "Into")]);
        let named = |typed: &str| index.search(typed, Limits::default()).no_folder;
        assert_eq!(named("budget in:Wrok"), Some("Wrok".to_owned()));
        assert_eq!(named("in:\"Big Project\""), Some("Big Project".to_owned()));
        assert_eq!(named("in:to"), Some("to".to_owned()));
        // There is such a folder, with nothing in it that has the word.
        assert_eq!(named("nothing in:Work"), None);
        assert_eq!(named("budget -in:Wrok"), None);
        assert_eq!(
            titles_for(&[("Work/A.md", "Budget")], "budget -in:Wrok"),
            "A"
        );
    }

    #[test]
    fn a_search_can_keep_to_notes_with_todos_and_lists_them() {
        let text = "# Plan #work\n\n- [ ] One\n- [x] Two\n- [ ] \n- [ ] Three due:2026-12-28\n\
                    - [ ] Four\n- [ ] Five\n\nBudget";
        let notes = [
            ("Plan.md", text),
            ("Done.md", "# Done\n\n- [x] All of it"),
            ("Blank.md", "# Blank #work\n\n- [ ] \n"),
            ("None.md", "# None\n\nNo boxes, and `- [ ] this`"),
        ];
        assert_eq!(titles_for(&notes, "todo:open"), "Plan");
        assert_eq!(titles_for(&notes, "todo:done"), "Done Plan");
        assert_eq!(titles_for(&notes, "todo:done -todo:open"), "Done");
        assert_eq!(titles_for(&notes, "-todo:open"), "Blank Done None");
        assert_eq!(titles_for(&notes, "todo:later"), "");

        let index = Index::of_texts(notes);
        let lines = |typed: &str| {
            let mut found = index.search(typed, Limits::default()).found;
            let found = found.remove(0);
            let lines: Vec<(usize, String, String)> = found
                .lines
                .iter()
                .map(|line| {
                    assert!(line.ranges.is_empty() || !typed.starts_with("todo"));
                    let at = text[line.at.clone()].to_owned();
                    (line.number, line.text.clone(), at)
                })
                .collect();
            (lines, found.more)
        };
        let line = |number, shown: &str, at: &str| (number, shown.to_owned(), at.to_owned());
        assert_eq!(
            lines("todo:open"),
            (
                vec![
                    line(3, "- [ ] One", "One"),
                    line(6, "- [ ] Three due:2026-12-28", "Three due:2026-12-28"),
                    line(7, "- [ ] Four", "Four"),
                ],
                1
            )
        );
        // With a tag it is the todos that are listed still, and with a word it is the word.
        assert_eq!(lines("#work todo:open").0.len(), 3);
        assert_eq!(
            lines("budget todo:open"),
            (vec![line(10, "Budget", "Budget")], 0)
        );
    }

    #[test]
    fn a_word_that_is_only_where_the_search_does_not_look_is_no_slip() {
        let index = Index::of_texts([("Work/A.md", "Budget"), ("Home/B.md", "Budgets, budged")]);
        let search = |typed: &str| index.search(typed, Limits::default());
        let missed = Index::of_texts([("Work/A.md", "Budget"), ("Home/B.md", "Budged")])
            .search("budget in:Home", Limits::default());
        assert_eq!((missed.notes, missed.instead), (0, Vec::new()));
        // One that is in no note is put right from those it does look in.
        let slip = search("budgte in:Work");
        assert_eq!(slip.notes, 1);
        assert_eq!(slip.instead, [("budgte".to_owned(), "budget".to_owned())]);
        // What is left out is never put right.
        assert_eq!(search("-budgte").notes, 2);
    }

    #[test]
    fn notes_are_found_by_when_they_were_changed() {
        let today = jiff::civil::date(2026, 12, 25);
        let at = |days: i64| {
            let day = dates::add_days(today, -days).at(12, 0, 0, 0);
            jiff::tz::TimeZone::system()
                .to_zoned_datetime(day)
                .ok()
                .and_then(|when| u64::try_from(when.timestamp().as_second()).ok())
                .map(|seconds| SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(seconds))
                .unwrap_or(SystemTime::UNIX_EPOCH)
        };
        let entries = [
            ("Now", 0, "Budget #work"),
            ("Day", 1, "Budget"),
            ("Six", 6, "Plans #work"),
            ("Seven", 7, "Budget #work"),
            ("Old", 40, "changed:never #work"),
        ];
        let index = Index {
            entries: entries
                .iter()
                .map(|(title, days, text)| {
                    let rel = PathBuf::from(format!("{title}.md"));
                    Arc::new(Entry::new(&rel, title, at(*days), (*text).to_owned()))
                })
                .collect(),
            ..Index::default()
        };
        let limits = Limits {
            today: Some(today),
            ..Limits::default()
        };
        for (typed, wanted) in [
            ("changed:today", "Now"),
            ("changed:yesterday", "Day"),
            ("changed:week", "Now Day Six"),
            ("#work changed:week", "Now Six"),
            ("budget CHANGED:week", "Now Day"),
            ("budgte changed:week", "Now Day"),
            ("changed:month", "Now Day Six Seven"),
            ("changed:year", "Now Day Six Seven Old"),
            ("changed:2026-12-19", "Six"),
            ("changed:2026-11", "Old"),
            // Not a time, so it is a word; and in quotes it is one whatever it says.
            ("changed:never", "Old"),
            ("\"changed:week\"", ""),
        ] {
            let found = index.search(typed, limits).found;
            let titles: Vec<&str> = found.iter().map(|note| note.title.as_str()).collect();
            assert_eq!(titles.join(" "), wanted, "{typed}");
        }
    }

    #[test]
    fn the_texts_of_every_other_note() {
        let index = Index::of_texts([("A.md", "# A\n"), ("Work/B.md", "# B\n")]);
        assert_eq!(
            index.texts_but(|rel| rel == Path::new("A.md")),
            Some(vec!["# B\n"])
        );
        assert_eq!(
            index
                .texts_but(|rel| rel == Path::new("C.md"))
                .map(|all| all.len()),
            Some(2)
        );
    }

    /// Not a check: prints how long the index, the search and the ranking take over a
    /// real folder, for the numbers the plan records. Make the folder with
    /// `scripts/many-notes.sh`, then:
    ///
    /// `RUSSMD_TIMING_NOTES=target/many-notes cargo test --release -p russmd-core -- --ignored timings --nocapture`
    #[test]
    #[ignore = "prints timings for the folder named by RUSSMD_TIMING_NOTES"]
    fn timings() {
        use std::time::Instant;

        let Some(root) = std::env::var_os("RUSSMD_TIMING_NOTES") else {
            eprintln!("set RUSSMD_TIMING_NOTES to a notes folder");
            return;
        };
        // Relative to where the command was run, which is the workspace's folder.
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(root);
        let ms = |since: Instant| since.elapsed().as_secs_f64() * 1000.0;
        // The best of several runs, after the first has warmed the caches.
        fn best<T>(runs: usize, mut job: impl FnMut() -> T) -> (f64, T) {
            let mut least = f64::MAX;
            let mut last = job();
            for _ in 0..runs {
                let since = Instant::now();
                last = job();
                least = least.min(since.elapsed().as_secs_f64() * 1000.0);
            }
            (least, last)
        }

        let since = Instant::now();
        let library = match crate::library::scan(&root, crate::library::Places::default()) {
            Ok(library) => library,
            Err(error) => {
                eprintln!("{error}");
                return;
            }
        };
        eprintln!(
            "{:9.2} ms  read the folder: {} notes",
            ms(since),
            library.notes.len()
        );

        let since = Instant::now();
        let index = Index::build(&library);
        let bytes: usize = index.entries.iter().map(|entry| entry.text.len()).sum();
        eprintln!(
            "{:9.2} ms  build the index: {} notes, {:.1} MB of text",
            ms(since),
            index.len(),
            bytes as f64 / 1_048_576.0
        );
        let (took, _) = best(5, || index.updated(&library));
        eprintln!("{took:9.2} ms  bring the index up to date when nothing has changed");

        for typed in [
            "budget",
            "kickoff workstream",
            "paragraph 300 fluke",
            "zzzz",
            "e",
            "paragraphs",
            "paragarph",
            "-paragraph",
            "budget in:Work -#work todo:open",
            "in:Nowhere",
        ] {
            let (took, results) = best(5, || index.search(typed, Limits::default()));
            eprintln!(
                "{took:9.2} ms  search for {typed:?}: {} notes, {} shown",
                results.notes,
                results.found.len()
            );
        }

        for typed in ["bud", "kickoff 12", "lgnt", "zzzz"] {
            let (took, ranked) = best(20, || {
                crate::rank::rank(
                    typed,
                    library.notes.iter().map(|note| (note, note.title.as_str())),
                    8,
                )
            });
            eprintln!(
                "{took:9.2} ms  rank the titles against {typed:?}: best {:?}",
                ranked.first().map(|(note, _)| note.title.as_str())
            );
        }

        // A rename of a note that others link to, as the app does it but for the writing:
        // every note that may hold a link is read from the disk and its links worked out.
        let names = Names::of(&library);
        let linked = index.entries.iter().find_map(|entry| {
            let link = crate::links::find(&entry.text).into_iter().next()?;
            names
                .resolve(&entry.rel, &entry.text[link.target])
                .map(Path::to_path_buf)
        });
        if let Some(from) = linked {
            let to = from.with_file_name("Renamed for timing.md");
            let (took, (read, changed)) = best(3, || {
                let renames = Renames::one(names.clone(), &from, &to);
                let linking = index.linking(&renames);
                let changed = linking
                    .iter()
                    .filter(|rel| {
                        crate::library::read_note(&root.join(rel))
                            .ok()
                            .is_some_and(|text| {
                                crate::links::rewrite(&text, rel, &renames).is_some()
                            })
                    })
                    .count();
                (linking.len(), changed)
            });
            eprintln!(
                "{took:9.2} ms  work out a rename's links: {read} notes read from the disk, {changed} to change"
            );
        }
    }

    /// Searches as people type them, and the note each is for. With the words of a note
    /// typed as they stand in it, search has always found it; these are the ones that miss.
    const ASKED: [(&str, &str); 24] = [
        ("invoices", "Money/Invoice for Acme.md"),
        ("invoicing acme", "Money/Invoice for Acme.md"),
        ("meetings", "Work/Meeting with Sam.md"),
        ("planned holiday", "Home/Holiday plan.md"),
        ("holidays", "Home/Holiday plan.md"),
        ("batteries", "Home/Smoke alarm.md"),
        ("recipes", "Home/Bread recipe.md"),
        ("baking bread", "Home/Bread recipe.md"),
        ("companies", "Money/Invoice for Acme.md"),
        ("agreed", "Work/Meeting with Sam.md"),
        ("booked flights", "Home/Holiday plan.md"),
        ("running shoes", "Home/Fitness.md"),
        ("boxes", "Home/Smoke alarm.md"),
        ("exercises", "Home/Fitness.md"),
        ("budgte", "Work/Meeting with Sam.md"),
        ("invioce", "Money/Invoice for Acme.md"),
        ("recipie", "Home/Bread recipe.md"),
        ("holdiay", "Home/Holiday plan.md"),
        ("accomodation", "Home/Holiday plan.md"),
        ("excercise", "Home/Fitness.md"),
        ("bred", "Home/Bread recipe.md"),
        ("batery", "Home/Smoke alarm.md"),
        ("landord", "Home/Smoke alarm.md"),
        ("cafe", "Work/Meeting with Sam.md"),
    ];

    #[test]
    fn a_slip_is_put_right_only_when_nothing_is_found_and_is_said() {
        let index = asked();
        let search = |typed: &str| index.search(typed, Limits::default());
        let results = search("sams budgte");
        assert_eq!(
            results.instead,
            [("budgte".to_owned(), "budget".to_owned())]
        );
        assert_eq!(
            results.instead_label().as_deref(),
            Some("Nothing for “budgte”. Showing “budget”")
        );
        assert_eq!(rels(&results), ["Work/Meeting with Sam.md"]);
        assert_eq!(results.found[0].lines[0].ranges.len(), 2);
        // Found as it is, or not near anything: nothing is changed.
        assert!(search("invoices").instead.is_empty());
        for nothing in [
            "zzzzzz",
            "budgte zzzzzz",
            "bread invoice",
            "\"budgte plan\"",
        ] {
            assert_eq!(search(nothing), Results::default(), "{nothing}");
        }
        // Quotes are for just what is in them.
        assert_eq!(search("\"invoices\"").notes, 0);
        assert_eq!(search("\"invoice\"").notes, 1);
    }

    #[test]
    fn notes_with_the_word_as_typed_come_first() {
        let index = Index::of_texts([
            ("A.md", "# A\n\nOne plan.\n"),
            ("B.md", "# B\n\nTwo plans.\n"),
            ("C.md", "# Planning\n\nNone.\n"),
            ("D.md", "# The plans\n\nNone.\n"),
        ]);
        let results = index.search("plans", Limits::default());
        assert_eq!(rels(&results), ["D.md", "C.md", "B.md", "A.md"]);
    }

    fn asked() -> Index {
        Index::of_texts([
            (
                "Money/Invoice for Acme.md",
                "# Invoice for Acme\n\nThe company pays in thirty days. Send it on Monday.\n",
            ),
            (
                "Work/Meeting with Sam.md",
                "# Meeting with Sam\n\nWe agree the budget at the café. Sam writes it up.\n",
            ),
            (
                "Home/Holiday plan.md",
                "# Holiday plan\n\nBook a flight and accommodation in Lisbon.\n",
            ),
            (
                "Home/Smoke alarm.md",
                "# Smoke alarm\n\nNew battery in the box under the stairs. Ask the landlord.\n",
            ),
            (
                "Home/Bread recipe.md",
                "# Bread recipe\n\nMix, prove and bake at 230.\n",
            ),
            (
                "Home/Fitness.md",
                "# Fitness\n\nRun on Tuesday, exercise on Friday. A new shoe rubs.\n",
            ),
        ])
    }

    #[test]
    fn what_people_type_finds_the_note_it_is_for() {
        let index = asked();
        let missed: Vec<&str> = ASKED
            .iter()
            .filter(|(typed, wanted)| {
                let results = index.search(typed, Limits::default());
                results.found.first().map(|found| found.rel.as_path()) != Some(Path::new(wanted))
            })
            .map(|(typed, _)| *typed)
            .collect();
        assert!(missed.is_empty(), "{} missed: {missed:?}", missed.len());
    }

    fn sample() -> Index {
        Index::of_texts([
            (
                "Work/Project kickoff.md",
                "# Project kickoff\n\nAgenda for the kickoff:\n\n- Budget review\n- Timeline\n\nSee [[Budget 2027]].\n",
            ),
            (
                "Work/Budget 2027.md",
                "---\ntags: [money]\n---\n# Budget 2027\n\nThe BUDGET is tight.\r\nSecond line about budget and timeline.\r\n",
            ),
            (
                "Inbox/Shopping.md",
                "# Shopping\n\n- Milk\n- Café beans\n\n```\n[[Budget 2027]]\n```\n",
            ),
            (
                "Daily/2026-12-19.md",
                "# Saturday 19 December 2026\n\nSee [[Project kickoff|the kickoff]] and [[budget 2027#Totals]].\n",
            ),
        ])
    }

    fn rels(results: &Results) -> Vec<&str> {
        results
            .found
            .iter()
            .map(|found| found.rel.to_str().unwrap())
            .collect()
    }

    #[test]
    fn a_word_is_found_whatever_its_case_with_the_line_it_is_on() {
        let results = sample().search("budget", Limits::default());
        // Search reads the text as written, so a word in a code block is found too.
        assert_eq!(results.notes, 4);
        // The note whose title matched comes first.
        assert_eq!(rels(&results)[0], "Work/Budget 2027.md");
        let budget = &results.found[0];
        assert_eq!(budget.title_ranges, [0..6]);
        // The heading that is the title is not listed again as a line.
        assert_eq!(
            budget
                .lines
                .iter()
                .map(|line| (line.number, line.text.as_str()))
                .collect::<Vec<_>>(),
            [
                (6, "The BUDGET is tight."),
                (7, "Second line about budget and timeline.")
            ]
        );
        assert_eq!(budget.lines[0].ranges, [4..10]);
        assert_eq!(&budget.lines[0].text[4..10], "BUDGET");

        let kickoff = results
            .found
            .iter()
            .find(|found| found.rel == Path::new("Work/Project kickoff.md"))
            .unwrap();
        assert!(kickoff.title_ranges.is_empty());
        assert_eq!(kickoff.lines[0].number, 5);
        assert_eq!(kickoff.lines[0].text, "- Budget review");
        assert_eq!(kickoff.lines[0].ranges, [2..8]);
    }

    #[test]
    fn the_position_of_a_match_is_in_the_note_as_written() {
        let index = sample();
        let results = index.search("tight", Limits::default());
        let line = &results.found[0].lines[0];
        let text = index.text(Path::new("Work/Budget 2027.md")).unwrap();
        assert_eq!(&text[line.at.clone()], "tight");
        assert_eq!(line.number, 6);
    }

    #[test]
    fn find_in_note_marks_every_place_whatever_its_case() {
        let text = "Café notes. The CAFÉ was shut; the café opens at aaa.";
        let found = occurrences(text, "café");
        assert_eq!(found.len(), 3);
        assert!(
            found
                .iter()
                .all(|range| fold(&text[range.clone()]) == "café")
        );
        // Matches do not overlap, and spaces typed are part of what is looked for.
        assert_eq!(occurrences(text, "aa").len(), 1);
        assert_eq!(occurrences(text, "the café").len(), 2);
        assert!(occurrences(text, "").is_empty());
        assert!(occurrences(text, "tea").is_empty());
    }

    #[test]
    fn a_match_is_also_placed_within_its_line() {
        // With a byte order mark and Windows line endings, which an editor does not hold.
        let index = Index::of_texts([("A.md", "\u{feff}# A\r\n\r\nOne\r\n  a needle here\r\n")]);
        let results = index.search("needle", Limits::default());
        let line = |rel: &str| {
            results
                .found
                .iter()
                .find(|found| found.rel == Path::new(rel))
                .and_then(|found| found.lines.first())
                .map(|line| (line.number, line.column.clone()))
        };
        assert_eq!(line("A.md"), Some((4, 4..10)));
        // On the first line the mark is not counted.
        let first = "\u{feff}needle first";
        assert_eq!(shown(first, 1, 0..first.len(), &[3..9], LEAD).column, 0..6);
    }

    #[test]
    fn every_word_must_be_in_the_note_but_not_on_one_line() {
        let index = sample();
        assert_eq!(
            rels(&index.search("budget timeline", Limits::default())),
            ["Work/Project kickoff.md", "Work/Budget 2027.md"]
        );
        assert_eq!(
            rels(&index.search("milk budget", Limits::default())),
            ["Inbox/Shopping.md"]
        );
        assert!(
            index
                .search("milk timeline", Limits::default())
                .found
                .is_empty()
        );
    }

    #[test]
    fn quotes_keep_words_together() {
        let index = sample();
        assert_eq!(
            rels(&index.search("\"budget review\"", Limits::default())),
            ["Work/Project kickoff.md"]
        );
        assert_eq!(
            rels(&index.search("\"review budget\"", Limits::default())),
            Vec::<&str>::new()
        );
        // An unclosed quote runs to the end.
        assert_eq!(
            rels(&index.search("\"budget rev", Limits::default())),
            ["Work/Project kickoff.md"]
        );
    }

    #[test]
    fn nothing_typed_finds_nothing() {
        assert_eq!(
            sample().search("   ", Limits::default()),
            Results::default()
        );
        assert_eq!(
            sample().search("\"\"", Limits::default()),
            Results::default()
        );
    }

    #[test]
    fn text_that_is_not_ascii_is_found() {
        let results = sample().search("CAFÉ", Limits::default());
        assert_eq!(rels(&results), ["Inbox/Shopping.md"]);
        let line = &results.found[0].lines[0];
        assert_eq!(&line.text[line.ranges[0].clone()], "Café");
    }

    #[test]
    fn a_title_match_alone_lists_no_lines() {
        let results = sample().search("shopping", Limits::default());
        assert_eq!(rels(&results), ["Inbox/Shopping.md"]);
        assert_eq!(results.found[0].title_ranges, [0..8]);
        assert!(results.found[0].lines.is_empty());
    }

    #[test]
    fn the_limits_cut_the_notes_and_the_lines_and_say_how_many_more() {
        let text = "# Many\n\none match\ntwo match\nthree match\nfour match\n";
        let index = Index::of_texts([("A.md", text), ("B.md", text), ("C.md", text)]);
        let results = index.search(
            "match",
            Limits {
                notes: 2,
                lines: 3,
                today: None,
            },
        );
        assert_eq!(results.notes, 3);
        assert_eq!(results.found.len(), 2);
        assert_eq!(results.found[0].lines.len(), 3);
        assert_eq!(results.found[0].more, 1);
        assert_eq!(results.found[0].lines[2].number, 5);
    }

    #[test]
    fn a_long_line_is_shown_from_near_the_match() {
        let before = "word ".repeat(40);
        let after = " tail".repeat(60);
        let text = format!("# T\n\n{before}needle{after}\n");
        let index = Index::of_texts([("A.md", text.as_str())]);
        let results = index.search("needle", Limits::default());
        let line = &results.found[0].lines[0];
        assert!(line.text.starts_with('…'), "{}", line.text);
        assert!(line.text.ends_with('…'), "{}", line.text);
        assert!(line.text.chars().count() <= LINE_LENGTH + 2);
        assert_eq!(&line.text[line.ranges[0].clone()], "needle");
        assert_eq!(&text[line.at.clone()], "needle");
    }

    #[test]
    fn two_matches_on_one_line_are_one_line() {
        let index = Index::of_texts([("A.md", "# T\n\nred and RED and red\n")]);
        let results = index.search("red", Limits::default());
        let line = &results.found[0].lines[0];
        assert_eq!(results.found[0].lines.len(), 1);
        assert_eq!(line.ranges, [0..3, 8..11, 16..19]);
    }

    #[test]
    fn backlinks_are_the_links_that_resolve_to_a_note() {
        let index = sample();
        let to_budget = index.backlinks(Path::new("Work/Budget 2027.md"));
        // The link in the shopping note is in a code block, so it is not one.
        assert_eq!(
            to_budget
                .iter()
                .map(|link| (link.from.to_str().unwrap(), link.line))
                .collect::<Vec<_>>(),
            [("Work/Project kickoff.md", 8), ("Daily/2026-12-19.md", 3)]
        );
        assert_eq!(to_budget[0].text, "See [[Budget 2027]].");
        assert_eq!(to_budget[0].title, "Project kickoff");
        assert_eq!(
            index
                .backlinks(Path::new("Work/Project kickoff.md"))
                .iter()
                .map(|link| link.from.to_str().unwrap())
                .collect::<Vec<_>>(),
            ["Daily/2026-12-19.md"]
        );
        assert!(index.backlinks(Path::new("Inbox/Shopping.md")).is_empty());
    }

    #[test]
    fn a_note_is_known_by_its_other_names() {
        let index = Index::of_texts([
            ("Plan.md", "# Plan\n\nThe launch, see [[launch]].\n"),
            ("Kickoff.md", "---\naliases: [Launch]\n---\n\n# Kickoff\n"),
        ]);
        let linked = index.backlinks(Path::new("Kickoff.md"));
        assert_eq!(linked.len(), 1);
        // Searched for by that name it comes first, as it would by its title.
        let results = index.search("launch", Limits::default());
        let found: Vec<_> = results.found.iter().map(|found| &found.rel).collect();
        assert_eq!(found, [Path::new("Kickoff.md"), Path::new("Plan.md")]);
    }

    #[test]
    fn the_notes_worth_reading_for_a_rename_are_the_ones_with_links() {
        let index = sample();
        let renames = Renames::one(
            index.names().clone(),
            Path::new("Work/Project kickoff.md"),
            Path::new("Work/Kickoff.md"),
        );
        assert_eq!(
            index.linking(&renames),
            [
                PathBuf::from("Work/Kickoff.md"),
                PathBuf::from("Inbox/Shopping.md"),
                PathBuf::from("Daily/2026-12-19.md")
            ]
        );
    }

    #[test]
    fn a_note_with_an_ordinary_link_or_image_is_worth_reading_too() {
        let index = Index::of_texts([
            ("A.md", "# A\n\n![chart](assets/chart.png)\n"),
            ("B.md", "# B\n\nNo links here.\n"),
            ("C.md", "# C\n\nSee [the plan](A.md).\n"),
        ]);
        let renames = Renames::one(
            index.names().clone(),
            Path::new("A.md"),
            Path::new("Work/A.md"),
        );
        assert_eq!(
            index.linking(&renames),
            [PathBuf::from("Work/A.md"), PathBuf::from("C.md")]
        );
    }

    #[test]
    fn a_note_still_in_the_cloud_is_not_read_for_the_index() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::write(root.join("Here.md"), "# Here\n\nSee [[Away]]. Agenda.\n").unwrap();
        fs::write(root.join("Away.md"), "# Away\n\nAgenda, never seen.\n").unwrap();
        let away = |path: &Path, _: &fs::Metadata| path.ends_with("Away.md");

        let library = library::scan_with(root, crate::library::Places::default(), &away).unwrap();
        let index = Index::build(&library);
        // Only the note that is here was read, and nothing is reported about the other.
        assert!(index.problems.is_empty());
        // The other is known by its name, so it can be found and jumped to.
        assert_eq!(index.len(), 2);
        assert_eq!(index.title(Path::new("Away.md")), Some("Away"));
        assert_eq!(rels(&index.search("away", Limits::default())).len(), 2);
        assert!(index.backlinks(Path::new("Here.md")).is_empty());
        // Still away at the next scan: nothing is read then either.
        let again = index
            .updated(&library::scan_with(root, crate::library::Places::default(), &away).unwrap());
        assert_eq!(again.text(Path::new("Away.md")), None);
        assert_eq!(again.len(), 2);
        assert_eq!(
            rels(&index.search("agenda", Limits::default())),
            ["Here.md"]
        );
        assert_eq!(index.text(Path::new("Away.md")), None);
        // It is still a note that a link can name.
        assert_eq!(
            index.names().resolve(Path::new("Here.md"), "Away"),
            Some(Path::new("Away.md"))
        );

        // Once it has been downloaded the next scan says so, and it is read.
        let library = library::scan(root, crate::library::Places::default()).unwrap();
        let index = index.updated(&library);
        assert_eq!(index.len(), 2);
        assert_eq!(rels(&index.search("agenda", Limits::default())).len(), 2);
        assert!(index.text(Path::new("Away.md")).is_some());

        // And what was read of a note the sync client has put away again is let go.
        let index = index
            .updated(&library::scan_with(root, crate::library::Places::default(), &away).unwrap());
        assert_eq!(index.text(Path::new("Away.md")), None);
        assert_eq!(
            rels(&index.search("agenda", Limits::default())),
            ["Here.md"]
        );
    }

    #[test]
    fn the_index_is_built_from_a_scan_and_reads_only_what_changed() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("Work")).unwrap();
        fs::write(root.join("Work/Kickoff.md"), "# Kickoff\n\nAgenda\n").unwrap();
        fs::write(root.join("Plan.md"), "# Plan\n\nSee [[Kickoff]].\n").unwrap();
        fs::write(root.join("Binary.md"), [0xff, 0xfe, 0x00]).unwrap();

        let library = library::scan(root, crate::library::Places::default()).unwrap();
        let index = Index::build(&library);
        // The note that is not text is left out and said so.
        assert_eq!(index.len(), library.notes.len() - 1);
        assert_eq!(index.problems.len(), 1);
        assert_eq!(index.title(Path::new("Work/Kickoff.md")), Some("Kickoff"));
        assert_eq!(
            rels(&index.search("agenda", Limits::default())),
            ["Work/Kickoff.md"]
        );
        assert_eq!(index.backlinks(Path::new("Work/Kickoff.md")).len(), 1);

        // A second scan with one note changed, one added and one gone.
        let kept = Arc::as_ptr(
            index
                .entries
                .iter()
                .find(|entry| entry.rel == Path::new("Plan.md"))
                .unwrap(),
        );
        fs::write(root.join("Work/Kickoff.md"), "# Kickoff\n\nMinutes\n").unwrap();
        let later = SystemTime::now() + std::time::Duration::from_secs(5);
        fs::File::options()
            .write(true)
            .open(root.join("Work/Kickoff.md"))
            .unwrap()
            .set_modified(later)
            .unwrap();
        fs::write(root.join("New.md"), "# New\n\nAgenda again\n").unwrap();
        fs::remove_file(root.join("Binary.md")).unwrap();
        let library = library::scan(root, crate::library::Places::default()).unwrap();
        let next = index.updated(&library);
        assert_eq!(next.len(), 3);
        assert!(next.problems.is_empty());
        assert_eq!(rels(&next.search("agenda", Limits::default())), ["New.md"]);
        assert_eq!(
            rels(&next.search("minutes", Limits::default())),
            ["Work/Kickoff.md"]
        );
        // The note that did not change was not read again.
        let still = Arc::as_ptr(
            next.entries
                .iter()
                .find(|entry| entry.rel == Path::new("Plan.md"))
                .unwrap(),
        );
        assert_eq!(kept, still);
        // Nothing was written into the notes folder.
        let mut names: Vec<_> = fs::read_dir(root)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, ["New.md", "Plan.md", "Work"]);
    }

    #[test]
    fn a_saved_link_is_read_and_is_in_no_list_of_notes() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("Links")).unwrap();
        let card = "[![GPUI](../assets/2026/12/gpui.jpg)](https://gpui.rs \"gpui.rs\")";
        // The note is at the top of the folder and the link is one folder down.
        let on_note = card.replace("../assets", "assets");
        let note = format!("# Plan\n\nSee [[GPUI]].\n\n{}\n\n#rust\n", on_note);
        fs::write(root.join("Plan.md"), &note).unwrap();
        fs::write(
            root.join("Links/GPUI.md"),
            format!("# GPUI\n\n{card}\n\n#rust #web\n\n- [ ] try [[Plan]]\n"),
        )
        .unwrap();
        let places = crate::library::Places::default();
        let library = library::scan(root, places).unwrap();
        let index = Index::build(&library);
        assert_eq!(index.len(), 1);
        assert_eq!(index.called().count(), 1);
        assert_eq!(index.texts().count(), 1);
        let rust = index.tags().iter().find(|tag| tag.key == "rust").unwrap();
        assert_eq!(rust.notes, 1);
        assert_eq!(rust.links, 1);
        let web = index.tags().iter().find(|tag| tag.key == "web").unwrap();
        assert_eq!((web.notes, web.links), (0, 1));
        assert_eq!(index.links_tagged("Rust").len(), 1);
        assert_eq!(index.search("#web", Limits::default()).notes, 0);
        assert_eq!(index.search_links("#web", Limits::default()).notes, 1);
        assert_eq!(index.tagged("rust").len(), 1);
        assert_eq!(index.search("gpui", Limits::default()).notes, 1);
        assert!(index.backlinks(Path::new("Plan.md")).is_empty());
        assert_eq!(index.names().resolve(Path::new("Plan.md"), "GPUI"), None);
        assert!(index.todos(&library, Places::default()).is_empty());

        // Its picture is the note's too, so deleting either leaves it for the other.
        for (gone, text) in [("Plan.md", note.as_str()), ("Links/GPUI.md", card)] {
            let gone = Path::new(gone);
            let others = index.texts_but(|rel| rel == gone);
            assert!(crate::images::going_with(text, gone, others.as_deref()).is_empty());
            assert_eq!(crate::images::going_with(text, gone, Some(&[])).len(), 1);
        }

        // A link that is made into a note is one at the next reading, and back.
        fs::write(root.join("Links/GPUI.md"), "# GPUI\n\nNotes.\n").unwrap();
        let index = index.updated(&library::scan(root, places).unwrap());
        assert_eq!(index.len(), 2);
    }

    #[test]
    fn tags_are_read_from_the_text_and_the_front_matter_of_a_scanned_folder() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("Work")).unwrap();
        fs::write(
            root.join("Work/Kickoff.md"),
            "---\ntags: [Work/Clients]\n---\n# Kickoff\n\nAgreed. #design\n",
        )
        .unwrap();
        fs::write(
            root.join("Capture.md"),
            "# Capture\n\nOne box. #Design #work\n",
        )
        .unwrap();
        fs::write(
            root.join("Plain.md"),
            "# Plain\n\nNo tags, `#code` and #123.\n",
        )
        .unwrap();

        let index = Index::build(&library::scan(root, crate::library::Places::default()).unwrap());
        let tags: Vec<(String, String, usize)> = index
            .tags()
            .iter()
            .map(|tag| (tag.key.clone(), tag.name.clone(), tag.notes))
            .collect();
        let names = |found: &[(String, String, usize)]| {
            found
                .iter()
                .map(|(key, _, notes)| format!("{key} {notes}"))
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&tags), ["design 2", "work 2", "work/clients 1"]);
        // A tag keeps the name it was first written with in the folder's order.
        assert!(
            tags.iter()
                .any(|(key, name, _)| key == "work/clients" && name == "Work/Clients")
        );
        let tag = index
            .tags()
            .iter()
            .find(|tag| tag.key == "work/clients")
            .unwrap();
        assert_eq!((tag.depth(), tag.leaf()), (1, "Clients"));

        let mut under_work: Vec<_> = index.tagged("Work").into_iter().collect();
        under_work.sort();
        assert_eq!(
            under_work,
            [Path::new("Capture.md"), Path::new("Work/Kickoff.md")]
        );
        assert_eq!(
            index.tagged("work/clients").into_iter().collect::<Vec<_>>(),
            [Path::new("Work/Kickoff.md")]
        );
        assert!(index.tagged("code").is_empty());
        assert_eq!(index.tags_of(Path::new("Capture.md")), ["Design", "work"]);
        assert!(index.tags_of(Path::new("Plain.md")).is_empty());

        // Nothing was written into the notes folder.
        let mut names: Vec<_> = fs::read_dir(root)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, ["Capture.md", "Plain.md", "Work"]);
    }

    #[test]
    fn a_tag_in_a_search_narrows_it_to_the_notes_with_that_tag() {
        let index = Index::of_texts([
            ("Kickoff.md", "# Kickoff\n\nBudget agreed. #work/clients\n"),
            (
                "Retro.md",
                "# Retro\n\nThe budget, again. #work\n\nSee [[Plan#Workstreams]] and #workshop.\n",
            ),
            (
                "Words.md",
                "# Words\n\nThe word work, and budget, with no tag.\n",
            ),
            (
                "Front.md",
                "---\ntags: [work]\n---\n# Front\n\nNothing else.\n",
            ),
        ]);
        let found = index.search("#work", Limits::default());
        assert_eq!(rels(&found), ["Kickoff.md", "Retro.md", "Front.md"]);
        assert_eq!(found.found[1].lines.len(), 1);
        // The lines shown are where the tag is written; a tag in the front matter has
        // none to show.
        assert_eq!(found.found[0].lines[0].text, "Budget agreed. #work/clients");
        assert!(found.found[2].lines.is_empty());
        assert_eq!(
            rels(&index.search("#Work/Clients", Limits::default())),
            ["Kickoff.md"]
        );
        // With other words, both have to match.
        let found = index.search("budget #work", Limits::default());
        assert_eq!(rels(&found), ["Kickoff.md", "Retro.md"]);
        assert_eq!(found.found[1].lines[0].text, "The budget, again. #work");
        // Plain words still find a tag's letters, and `#123` is not a tag.
        assert_eq!(
            rels(&index.search("clients", Limits::default())),
            ["Kickoff.md"]
        );
        assert!(index.search("#123", Limits::default()).found.is_empty());
    }

    /// Notes that show files, and what the files say.
    fn with_files() -> (Index, Texts) {
        let index = Index::of_texts([
            ("Boiler service.md", "# Boiler service\n\n![](label.heic)\n"),
            (
                "Flat 4.md",
                "# Flat 4\n\nWho pays for the boiler?\n\n![lease](lease.pdf)\n",
            ),
            ("Monday.md", "# Monday\n\nRang about the boiler.\n"),
            (
                "Kitchen.md",
                "# Kitchen\n\nFrom Saturday. #work\n\n![](board.jpg)\n\n![](lease.pdf)\n",
            ),
            (
                "Card.md",
                "# Card\n\n[![A page](thumb.png)](https://example.com)\n",
            ),
        ]);
        let files = Texts::of([
            ("label.heic", &["Boiler model HB-24"] as &[&str]),
            (
                "lease.pdf",
                &[
                    "Tenancy agreement\nThe landlord will have the boiler serviced once a\nyear, in October",
                    "",
                    "Rent is due on the first day\nNot to move the boiler\nor alter the boiler",
                ],
            ),
            ("board.jpg", &["Move boiler?\n#plans"]),
            ("thumb.png", &["Somebody else's boiler"]),
        ]);
        (index, files)
    }

    /// The files' lines a note was found with: the file, the page and the line.
    fn in_files(found: &Found) -> Vec<(&str, usize, &str)> {
        found
            .files
            .iter()
            .flat_map(|file| {
                file.lines
                    .iter()
                    .map(|line| (file.rel.to_str().unwrap(), line.page, line.text.as_str()))
            })
            .collect()
    }

    #[test]
    fn a_note_is_found_by_what_its_files_say_and_after_those_that_say_it() {
        let (index, files) = with_files();
        // Without them, it is the notes alone that are searched.
        let without = index.search("boiler", Limits::default());
        assert_eq!(
            rels(&without),
            ["Boiler service.md", "Flat 4.md", "Monday.md"]
        );
        assert!(without.found.iter().all(|found| found.files.is_empty()));

        let results = index.search_with("boiler", Limits::default(), &files);
        // The picture on the card of a web page is not looked in.
        assert_eq!(
            rels(&results),
            ["Boiler service.md", "Flat 4.md", "Monday.md", "Kitchen.md"]
        );
        assert_eq!(
            in_files(&results.found[0]),
            [("label.heic", 1, "Boiler model HB-24")]
        );
        // The note's own lines first, then its file's, up to the limit.
        let flat = &results.found[1];
        assert_eq!(flat.lines.len(), 1);
        assert_eq!(
            in_files(flat),
            [
                ("lease.pdf", 1, "…have the boiler serviced once a"),
                ("lease.pdf", 3, "Not to move the boiler"),
            ]
        );
        assert_eq!(flat.more, 1);
        // Only the last could not have been found without its files.
        let by_files: Vec<bool> = results.found.iter().map(|found| found.by_files).collect();
        assert_eq!(by_files, [false, false, false, true]);
        let line = &flat.files[0].lines[1];
        assert_eq!(&line.text[line.ranges[0].clone()], "boiler");
        assert_eq!(line.at, 45..51);
        // Two files of one note, in the order it shows them.
        assert_eq!(
            results.found[3]
                .files
                .iter()
                .map(|file| (file.name(), file.kind, file.lines.len()))
                .collect::<Vec<_>>(),
            [
                ("board.jpg".to_owned(), file_text::Kind::Picture, 1),
                ("lease.pdf".to_owned(), file_text::Kind::Pdf, 2),
            ]
        );
    }

    #[test]
    fn the_words_may_be_some_in_the_note_and_some_in_a_file() {
        let (index, files) = with_files();
        let results = index.search_with("boiler landlord", Limits::default(), &files);
        assert_eq!(rels(&results), ["Flat 4.md", "Kitchen.md"]);
        // Only the line that has what the note does not is listed, so it says why it is here.
        // Both words are on it, so it is shown from the first of them.
        let line = "The landlord will have the boiler serviced once a";
        assert_eq!(in_files(&results.found[0]), [("lease.pdf", 1, line)]);
        assert_eq!(results.found[0].files[0].lines[0].ranges.len(), 2);
        // There is room for it however few lines are asked for.
        let one = Limits {
            lines: 1,
            ..Limits::default()
        };
        let results = index.search_with("boiler landlord", one, &files);
        assert!(results.found[0].lines.is_empty());
        assert_eq!(in_files(&results.found[0]).len(), 1);
        // The note's own line is counted, and gave up its place.
        assert_eq!(results.found[0].more, 1);
    }

    #[test]
    fn a_phrase_in_a_file_may_run_over_the_end_of_a_line_but_not_of_a_page() {
        let (index, files) = with_files();
        let results = index.search_with("\"once a year\"", Limits::default(), &files);
        assert_eq!(rels(&results), ["Flat 4.md", "Kitchen.md"]);
        assert_eq!(
            in_files(&results.found[0]),
            [("lease.pdf", 1, "…serviced once a year, in October")]
        );
        let across = index.search_with("\"october rent\"", Limits::default(), &files);
        assert_eq!(across.notes, 0);
    }

    #[test]
    fn a_tag_or_a_link_in_a_file_is_only_letters() {
        let (index, files) = with_files();
        assert!(
            index
                .search_with("#plans", Limits::default(), &files)
                .found
                .is_empty()
        );
        // A tag narrows it to the notes with that tag, and the words may be in a file.
        let results = index.search_with("#work landlord", Limits::default(), &files);
        assert_eq!(rels(&results), ["Kitchen.md"]);
        let tag = index.search_with("#work", Limits::default(), &files);
        assert!(tag.found[0].files.is_empty());
        assert_eq!(index.tags().len(), 1);
    }

    #[test]
    fn a_slip_is_put_right_only_when_neither_notes_nor_files_have_it() {
        let (index, files) = with_files();
        // In no note, but in a file: it is not a slip.
        assert!(
            !index
                .search("landlord", Limits::default())
                .found
                .iter()
                .any(|_| true)
        );
        let results = index.search_with("landlord", Limits::default(), &files);
        assert_eq!(results.instead, []);
        // Nearest to a word that is only in a file.
        let results = index.search_with("landlrod", Limits::default(), &files);
        assert_eq!(
            results.instead,
            [("landlrod".to_owned(), "landlord".to_owned())]
        );
        assert_eq!(rels(&results), ["Flat 4.md", "Kitchen.md"]);
        // A word in a note is taken before one in a file.
        let results = index.search_with("mondya", Limits::default(), &files);
        assert_eq!(results.instead[0].1, "monday");
    }

    /// Prints how long a search takes with the text of many files, for the plan. Run it with
    /// `cargo test --release -p russmd-core search_in_files_timings -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement, not a check"]
    fn search_in_files_timings() {
        let words = "the landlord will have a boiler serviced and rent is due each month ";
        let line = |at: usize| format!("{words}{at} {:x}", at * 2_654_435_761 % 1_000_003);
        let page = |from: usize| (from..from + 40).map(line).collect::<Vec<_>>().join("\n");
        let notes: Vec<(String, String)> = (0..2000)
            .map(|at| {
                let file = if at < 1000 {
                    format!("![](p{at}.png)\n")
                } else if at < 1050 {
                    format!("![](d{at}.pdf)\n")
                } else {
                    String::new()
                };
                (
                    format!("Note {at}.md"),
                    format!("# Note {at}\n\n{}\n\n{file}", line(at)),
                )
            })
            .collect();
        let index = Index::of_texts(
            notes
                .iter()
                .map(|(rel, text)| (rel.as_str(), text.as_str())),
        );
        let mut said: Vec<(String, Vec<String>)> = Vec::new();
        for at in 0..1000 {
            said.push((
                format!("p{at}.png"),
                vec![(at..at + 12).map(line).collect::<Vec<_>>().join("\n")],
            ));
        }
        for at in 1000..1050 {
            said.push((
                format!("d{at}.pdf"),
                (0..100).map(|number| page(at * 100 + number)).collect(),
            ));
        }
        let pages: Vec<(&str, Vec<&str>)> = said
            .iter()
            .map(|(rel, pages)| (rel.as_str(), pages.iter().map(String::as_str).collect()))
            .collect();
        let files = Texts::of(pages.iter().map(|(rel, pages)| (*rel, pages.as_slice())));
        let bytes: usize = said
            .iter()
            .flat_map(|(_, pages)| pages)
            .map(String::len)
            .sum();
        println!(
            "{} files, {:.1} MB of text",
            files.len(),
            bytes as f64 / 1e6
        );
        for typed in [
            "e",
            "bo",
            "boiler",
            "\"rent is due\"",
            "zebra",
            "serviced landlord 77",
        ] {
            let mut took = [0.; 2];
            for (which, files) in [Texts::default(), files.clone()].iter().enumerate() {
                took[which] = (0..3)
                    .map(|_| {
                        let start = std::time::Instant::now();
                        let results = index.search_with(typed, Limits::default(), files);
                        assert!(results.found.len() <= 200);
                        start.elapsed().as_secs_f64() * 1000.
                    })
                    .fold(f64::MAX, f64::min);
            }
            println!(
                "{typed:24} notes {:8.2} ms   with files {:8.2} ms",
                took[0], took[1]
            );
        }
    }

    #[test]
    fn folding_keeps_every_position() {
        for text in [
            "Plain ASCII",
            "Café ÉCOLE",
            "İstanbul ẞ straße",
            "日本語 Ünïcödé",
        ] {
            let folded = fold(text);
            assert_eq!(folded.len(), text.len(), "{text}");
            assert!(
                text.char_indices()
                    .all(|(at, _)| folded.is_char_boundary(at)),
                "{text}"
            );
        }
        assert_eq!(fold("Café ÉCOLE"), "café école");
    }
}

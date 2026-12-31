//! The notes folder as the app sees it: the folder tree and a summary of every note.
//!
//! A scan reads the folder and nothing else. It never writes, never follows symbolic
//! links, and never looks inside hidden files or folders (the plan, sections 3.4 and 3.5).
//! The `assets` folder at the top, where the app keeps the images notes show, is left out
//! of the tree: it holds pictures, not notes. A note someone put in it is still listed, unless it is in a
//! folder for a month, where it is a file attached to another note.

use std::cmp::{Ordering, Reverse};
use std::fs::{self, File, Metadata};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::cloud;
use crate::dates::{self, Date, LocalTime};
use crate::day;
use crate::front_matter;
use crate::link;
use crate::note;
use crate::{Error, Result, lang};

/// The folder standalone captures go to (decision 12 in the plan).
pub const INBOX_FOLDER: &str = "Inbox";

/// How much of each note is read to find its title and snippet.
const SUMMARY_BYTES: u64 = 16 * 1024;

/// One note in the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    /// The file's full path.
    pub path: PathBuf,
    /// The path inside the notes folder: `Work/Projects/Project kickoff.md`.
    pub rel: PathBuf,
    pub title: String,
    /// The other names its front matter gives it ([`front_matter::aliases`]).
    pub aliases: Vec<String>,
    pub snippet: String,
    pub modified: SystemTime,
    /// When the file was made, if the disk keeps that.
    pub created: Option<SystemTime>,
    /// A sync client has not downloaded the file yet. It was not read: the title is its
    /// file name and it has no snippet.
    pub cloud: bool,
    /// The day this note is the daily note for, if it is in the folder that was named
    /// for the days when the notes folder was read.
    pub daily: Option<Date>,
    /// It is a template: it was in the folder that was named for them then.
    pub template: bool,
    /// Nothing has been written in it: it is as a new note, or a new daily note, is made.
    pub blank: bool,
}

impl Note {
    /// The path shown above the note: `Work / Projects / Project kickoff`.
    pub fn crumb(&self) -> String {
        let mut parts: Vec<String> = self
            .rel
            .parent()
            .into_iter()
            .flat_map(|parent| parent.components())
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect();
        parts.push(
            self.rel
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default(),
        );
        parts.join(" / ")
    }

    /// The day this note is the daily note for, if it is one: `Daily/2026-12-19.md`.
    pub fn daily_date(&self) -> Option<Date> {
        self.daily
    }

    pub fn kind(&self) -> Kind {
        match (self.daily, self.template) {
            (Some(_), _) => Kind::Day,
            (None, true) => Kind::Template,
            (None, false) => Kind::Note,
        }
    }

    /// Whether it is the note of a day that nothing was written on, which the list of the
    /// daily notes leaves out unless [`crate::settings::Settings::show_empty_days`] is on
    /// (the plan, section 3.1). Today is always one of the days, whatever is in its note.
    pub fn is_empty_day(&self, today: Date) -> bool {
        self.blank && self.daily.is_some_and(|day| day != today)
    }
}

/// What a note is for, which says whether All notes has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Note,
    /// The note of a day. The days have a list of their own.
    Day,
    /// Templates are in Settings (decision 94).
    Template,
}

/// One folder in the sidebar tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    pub name: String,
    /// The path inside the notes folder: `Work/Projects`.
    pub rel: PathBuf,
    pub children: Vec<Folder>,
}

impl Folder {
    /// Every one of `folders` and what is in them, in the order they are listed, each with
    /// how deep it is.
    pub fn all<'a>(folders: impl IntoIterator<Item = &'a Folder>) -> Vec<(&'a Folder, usize)> {
        fn list<'a>(
            folders: impl IntoIterator<Item = &'a Folder>,
            depth: usize,
            into: &mut Vec<(&'a Folder, usize)>,
        ) {
            for folder in folders {
                into.push((folder, depth));
                list(&folder.children, depth + 1, into);
            }
        }
        let mut all = Vec::new();
        list(folders, 0, &mut all);
        all
    }
}

/// What the note list is put in order by (the plan, section 3.1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SortBy {
    /// When the note was last edited, newest first.
    #[default]
    Edited,
    /// When the file was made, newest first.
    Created,
    /// The title, from A to Z.
    Title,
}

impl SortBy {
    pub const ALL: [SortBy; 3] = [SortBy::Edited, SortBy::Created, SortBy::Title];

    /// How it is written in the settings file.
    pub fn id(self) -> &'static str {
        match self {
            SortBy::Edited => "edited",
            SortBy::Created => "created",
            SortBy::Title => "title",
        }
    }

    /// What the menus call it.
    pub fn label(self) -> &'static str {
        match self {
            SortBy::Edited => lang::notes::date_edited(),
            SortBy::Created => lang::notes::date_created(),
            SortBy::Title => lang::notes::name(),
        }
    }

    pub fn from_id(id: &str) -> Option<SortBy> {
        SortBy::ALL.into_iter().find(|by| by.id() == id.trim())
    }
}

/// The order of the note list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// By something every note has. `reversed` turns the usual direction round.
    By { sort: SortBy, reversed: bool },
    /// The daily notes, by the day each is for and never by when it was edited. Anything
    /// else in their folder comes after them.
    Days { oldest_first: bool },
}

impl Default for Order {
    fn default() -> Order {
        Order::By {
            sort: SortBy::default(),
            reversed: false,
        }
    }
}

/// The run of `listed` between two of them, whichever comes first.
pub fn between<'a>(listed: &'a [PathBuf], from: &Path, to: &Path) -> &'a [PathBuf] {
    let at = |rel: &Path| listed.iter().position(|listed| listed == rel);
    match (at(from), at(to)) {
        (Some(from), Some(to)) => &listed[from.min(to)..=from.max(to)],
        (None, Some(at)) | (Some(at), None) => &listed[at..=at],
        (None, None) => &[],
    }
}

impl Order {
    /// The two directions, as the menus name them, the usual one first.
    pub fn directions(self) -> [&'static str; 2] {
        match self {
            Order::By {
                sort: SortBy::Title,
                ..
            } => [lang::common::a_to_z(), lang::common::z_to_a()],
            _ => [lang::common::newest_first(), lang::common::oldest_first()],
        }
    }

    /// Whether it is turned round.
    pub fn is_reversed(self) -> bool {
        match self {
            Order::By { reversed, .. } => reversed,
            Order::Days { oldest_first } => oldest_first,
        }
    }

    /// The date a list in this order says of a note: the one that it is in order of, where
    /// that is a date, and otherwise that of its last edit.
    pub fn date_of(self, note: &Note) -> SystemTime {
        match self {
            Order::By {
                sort: SortBy::Created,
                ..
            } => note.created.unwrap_or(note.modified),
            _ => note.modified,
        }
    }

    /// Whether the list is parted by those dates.
    pub fn is_by_date(self) -> bool {
        matches!(
            self,
            Order::By {
                sort: SortBy::Edited | SortBy::Created,
                ..
            }
        )
    }

    /// Puts `notes`, which come newest edit first, in this order. Notes that are equal in
    /// it stay as they came.
    pub fn arrange<T>(self, notes: &mut [T], note: impl Fn(&T) -> &Note) {
        match self {
            Order::By { sort, reversed } => {
                match sort {
                    SortBy::Edited => {}
                    // A disk that keeps no such date: the date of the last edit.
                    SortBy::Created => notes.sort_by_key(|item| {
                        let note = note(item);
                        Reverse(note.created.unwrap_or(note.modified))
                    }),
                    SortBy::Title => notes.sort_by_cached_key(|item| title_key(&note(item).title)),
                }
                if reversed {
                    notes.reverse();
                }
            }
            Order::Days { oldest_first } => {
                notes.sort_by(|a, b| match (note(a).daily, note(b).daily) {
                    (Some(a), Some(b)) if oldest_first => a.cmp(&b),
                    (Some(a), Some(b)) => b.cmp(&a),
                    (Some(_), None) => Ordering::Less,
                    (None, Some(_)) => Ordering::Greater,
                    (None, None) => Ordering::Equal,
                })
            }
        }
    }
}

/// A piece of a title: a run of digits is compared as the number it is, so that "Week 9"
/// comes before "Week 10", as in the Finder.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Piece {
    /// How many digits, without the zeros in front, and then the digits.
    Number(usize, String),
    Text(String),
}

pub(crate) fn title_key(title: &str) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let title = title.to_lowercase();
    let mut rest = title.as_str();
    while let Some(first) = rest.chars().next() {
        let digits = first.is_ascii_digit();
        let end = rest
            .find(|character: char| character.is_ascii_digit() != digits)
            .unwrap_or(rest.len());
        let (piece, after) = rest.split_at(end);
        pieces.push(if digits {
            let number = piece.trim_start_matches('0');
            Piece::Number(number.len(), number.to_owned())
        } else {
            Piece::Text(piece.to_owned())
        });
        rest = after;
    }
    pieces
}

/// Which notes the list is showing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scope {
    /// Every note in the notes folder.
    All,
    /// What All notes has: not the templates, and the daily notes only with `days`.
    AllNotes { days: bool },
    /// The notes in one folder and in the folders inside it.
    Folder(PathBuf),
}

impl Scope {
    /// The Inbox folder.
    pub fn inbox() -> Self {
        Scope::Folder(PathBuf::from(INBOX_FOLDER))
    }

    /// Whether the note at `rel` is in it.
    pub fn holds(&self, rel: &Path, kind: Kind) -> bool {
        match self {
            Scope::All => true,
            Scope::AllNotes { days } => match kind {
                Kind::Note => true,
                Kind::Day => *days,
                Kind::Template => false,
            },
            Scope::Folder(folder) => rel.starts_with(folder),
        }
    }
}

/// The folders at the top of the notes folder that Settings can name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Places<'a> {
    /// The folder the daily notes are in.
    pub daily: &'a str,
    /// The folder saved web pages are in (the plan, section 3.31).
    pub links: &'a str,
    /// The folder templates are in (the plan, section 3.32).
    pub templates: &'a str,
}

impl Places<'_> {
    /// What the note at `rel` is for, or would be if there is none yet.
    pub fn kind_of(&self, rel: &Path) -> Kind {
        if daily_date(self.daily, rel).is_some() {
            Kind::Day
        } else if crate::template::is_template(self.templates, rel) {
            Kind::Template
        } else {
            Kind::Note
        }
    }
}

impl Default for Places<'_> {
    fn default() -> Self {
        Self {
            daily: dates::DAILY_FOLDER,
            links: link::LINKS_FOLDER,
            templates: crate::template::TEMPLATES_FOLDER,
        }
    }
}

/// A saved web page: a file in the links folder that is a link and not a note.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedLink {
    pub path: PathBuf,
    /// The path inside the notes folder: `Links/Design/Practical Typography.md`.
    pub rel: PathBuf,
    /// What it says. For one that is still in the cloud this is its file name for a title
    /// and nothing else.
    pub page: link::Page,
    pub modified: SystemTime,
    pub created: Option<SystemTime>,
    /// A sync client has not downloaded the file yet, and it was not read. It may turn out
    /// to be an ordinary note.
    pub cloud: bool,
}

impl SavedLink {
    /// When it was saved: what the file says, or else the file's own date.
    pub fn when(&self) -> Option<LocalTime> {
        self.page
            .saved
            .or_else(|| dates::local(self.created.unwrap_or(self.modified)))
    }

    /// The folder it is in: its collection, or the links folder itself.
    pub fn folder(&self) -> &Path {
        self.rel.parent().unwrap_or(Path::new(""))
    }
}

/// The result of scanning a notes folder.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Library {
    pub root: PathBuf,
    /// The top-level folders, by name.
    pub folders: Vec<Folder>,
    /// Every note, newest edit first.
    pub notes: Vec<Note>,
    /// Every saved web page, the last one saved first. They are not among the notes, so
    /// nothing that lists notes has to leave them out.
    pub links: Vec<SavedLink>,
    /// The collections links are in: the folders inside the links folder. The links folder
    /// is among [`Library::folders`] only while it holds an ordinary note, and then with
    /// only the folders that do.
    pub collections: Vec<Folder>,
    /// Files and folders that could not be read. They are left out, not fatal.
    pub problems: Vec<String>,
}

impl Library {
    /// The notes in `scope`, newest edit first.
    pub fn notes_in<'a>(&'a self, scope: &'a Scope) -> impl Iterator<Item = &'a Note> + 'a {
        self.notes
            .iter()
            .filter(move |note| scope.holds(&note.rel, note.kind()))
    }

    /// How many notes are in `scope`.
    pub fn count(&self, scope: &Scope) -> usize {
        self.notes_in(scope).count()
    }

    /// The note at a path inside the notes folder.
    pub fn note_at(&self, rel: &Path) -> Option<&Note> {
        self.notes.iter().find(|note| note.rel == rel)
    }

    /// The saved web page at a path inside the notes folder.
    pub fn link_at(&self, rel: &Path) -> Option<&SavedLink> {
        self.links.iter().find(|link| link.rel == rel)
    }

    /// The collection of links at `rel`, at any depth.
    pub fn collection_at(&self, rel: &Path) -> Option<&Folder> {
        fn find<'a>(folders: &'a [Folder], rel: &Path) -> Option<&'a Folder> {
            folders.iter().find_map(|folder| {
                if folder.rel == rel {
                    Some(folder)
                } else {
                    find(&folder.children, rel)
                }
            })
        }
        find(&self.collections, rel)
    }

    /// The folders at the top that the sidebar lists and something can be moved to: all but
    /// `templates`, the templates' own, which Settings has (decision 94).
    pub fn sidebar_folders<'a>(&'a self, templates: &'a str) -> impl Iterator<Item = &'a Folder> {
        self.folders
            .iter()
            .filter(move |folder| folder.rel != Path::new(templates))
    }

    /// The daily note for `date`, if there is one.
    pub fn daily_note(&self, date: Date) -> Option<&Note> {
        self.notes
            .iter()
            .find(|note| note.daily_date() == Some(date))
    }

    /// How many folders the notes folder holds, at every depth.
    pub fn folder_count(&self) -> usize {
        fn count(folders: &[Folder]) -> usize {
            folders
                .iter()
                .map(|folder| 1 + count(&folder.children))
                .sum()
        }
        count(&self.folders)
    }

    /// Whether a folder with this path is still in the tree.
    pub fn has_folder(&self, rel: &Path) -> bool {
        fn find(folders: &[Folder], rel: &Path) -> bool {
            folders
                .iter()
                .any(|folder| folder.rel == rel || find(&folder.children, rel))
        }
        find(&self.folders, rel)
    }
}

/// Reads the notes folder at `root`.
///
/// Fails only if `root` itself cannot be listed. Anything unreadable inside it is
/// recorded in [`Library::problems`] and left out.
///
/// A note a sync client has not downloaded yet is listed by its file name and is not
/// read, because reading it would fetch it (see [`crate::cloud`]).
pub fn scan(root: &Path, places: Places) -> Result<Library> {
    scan_with(root, places, &|_, metadata| cloud::is_dataless(metadata))
}

/// [`scan`], with the question of whether a note is still in the cloud put to `in_cloud`.
/// It is given the note's path and the details the folder listing has for it. For tests,
/// which cannot make a file that is really not downloaded.
pub fn scan_with(
    root: &Path,
    places: Places,
    in_cloud: &dyn Fn(&Path, &Metadata) -> bool,
) -> Result<Library> {
    let mut library = Library {
        root: root.to_path_buf(),
        ..Library::default()
    };
    let mut folders = scan_folder(root, Path::new(""), places, &mut library, in_cloud)?;
    if let Some(at) = folders
        .iter()
        .position(|folder| folder.rel == Path::new(places.links))
    {
        library.collections = folders[at].children.clone();
        if !keep_with_notes(&mut folders[at], &library.notes) {
            folders.remove(at);
        }
    }
    library.folders = folders;
    library.links.sort_by_cached_key(|link| {
        let when = link.when().map(|when| (when.date, when.hour, when.minute));
        (
            Reverse(when),
            link.page.title.to_lowercase(),
            link.rel.clone(),
        )
    });
    library.notes.sort_by(|a, b| {
        b.modified
            .cmp(&a.modified)
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
            .then_with(|| a.rel.cmp(&b.rel))
    });
    Ok(library)
}

/// A library with one file in it, `rel` in the folder at `root`, whatever else is there. It is
/// for a file from outside the notes folder, which is shown as a note is and is not one: no
/// day, no template and no saved link, whatever its folder is called.
pub fn of_file(root: &Path, rel: &Path) -> Result<Library> {
    let path = root.join(rel);
    let name = rel.file_name().unwrap_or_default().to_string_lossy();
    let read = read_summary(&path, &name, false)?;
    Ok(Library {
        root: root.to_path_buf(),
        notes: vec![Note {
            rel: rel.to_path_buf(),
            title: read.summary.title,
            aliases: read.aliases,
            snippet: read.summary.snippet,
            modified: read.modified,
            created: read.created,
            cloud: false,
            daily: None,
            template: false,
            blank: read.blank,
            path,
        }],
        ..Library::default()
    })
}

/// The whole text of a note, for showing it.
pub fn read_note(path: &Path) -> Result<String> {
    let bytes = fs::read(path).map_err(|error| Error::io(lang::doing::to_read(), path, error))?;
    String::from_utf8(bytes).map_err(|_| Error::Format {
        what: lang::common::the_note(),
        path: path.to_path_buf(),
        detail: lang::notes::it_is_not_utf_8_text().into(),
    })
}

/// Takes out of `folder` the folders with no note in them, and says whether it has any.
fn keep_with_notes(folder: &mut Folder, notes: &[Note]) -> bool {
    folder
        .children
        .retain_mut(|child| keep_with_notes(child, notes));
    notes.iter().any(|note| note.rel.starts_with(&folder.rel))
}

/// The longest file in the links folder that is looked at for a link. A link is a card
/// and a few words; anything longer is a note.
const LONGEST_LINK: u64 = 1024 * 1024;

/// What the file at `path` says, if it is a link.
fn read_link(path: &Path, rel: &Path, metadata: &Metadata) -> Option<link::Page> {
    if metadata.len() > LONGEST_LINK {
        return None;
    }
    link::read(&read_note(path).ok()?, rel)
}

fn scan_folder(
    dir: &Path,
    rel: &Path,
    places: Places,
    library: &mut Library,
    in_cloud: &dyn Fn(&Path, &Metadata) -> bool,
) -> Result<Vec<Folder>> {
    let entries =
        fs::read_dir(dir).map_err(|error| Error::io(lang::doing::to_list(), dir, error))?;
    let mut folders = Vec::new();
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                library
                    .problems
                    .push(Error::io(lang::doing::to_list(), dir, error).to_string());
                continue;
            }
        };
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            // A name that is not Unicode cannot be shown or linked to; leave it out.
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        // `file_type` does not follow symbolic links, so a link is neither a file nor a
        // folder here and is skipped.
        let kind = match entry.file_type() {
            Ok(kind) => kind,
            Err(error) => {
                library
                    .problems
                    .push(Error::io(lang::doing::to_look_at(), &path, error).to_string());
                continue;
            }
        };
        let child_rel = rel.join(name);
        if kind.is_dir() {
            let images = rel.as_os_str().is_empty() && name == crate::images::ASSETS_FOLDER;
            match scan_folder(&path, &child_rel, places, library, in_cloud) {
                // The images folder's notes, if any, are listed; the folder is not.
                Ok(_) if images => {}
                Ok(children) => folders.push(Folder {
                    name: name.to_string(),
                    rel: child_rel,
                    children,
                }),
                Err(error) => library.problems.push(error.to_string()),
            }
        } else if kind.is_file() && is_note_name(name) && !crate::images::is_filed(rel) {
            // The details come from the folder listing, without opening the file.
            let details = entry.metadata().ok();
            let waiting = details
                .as_ref()
                .filter(|metadata| in_cloud(&path, metadata));
            if child_rel.starts_with(places.links)
                && let Some(metadata) = &details
                && let Ok(modified) = metadata.modified()
            {
                // One that is not downloaded cannot be told from a note. In this folder it
                // is most likely a link, and a new Mac may have hundreds waiting.
                let page = match waiting {
                    Some(_) => Some(link::Page {
                        title: stem_of(name).to_owned(),
                        ..link::Page::default()
                    }),
                    None => read_link(&path, &child_rel, metadata),
                };
                if let Some(page) = page {
                    library.links.push(SavedLink {
                        path,
                        rel: child_rel,
                        page,
                        modified,
                        created: metadata.created().ok(),
                        cloud: waiting.is_some(),
                    });
                    continue;
                }
            }
            if let Some(metadata) = waiting {
                // Not downloaded: opening it to read its title would fetch it, and
                // doing that for every such note would fetch the whole folder.
                match metadata.modified() {
                    Ok(modified) => library.notes.push(Note {
                        title: stem_of(name).to_owned(),
                        aliases: Vec::new(),
                        snippet: String::new(),
                        path,
                        daily: daily_date(places.daily, &child_rel),
                        template: crate::template::is_template(places.templates, &child_rel),
                        rel: child_rel,
                        modified,
                        created: metadata.created().ok(),
                        cloud: true,
                        blank: false,
                    }),
                    Err(error) => {
                        library.problems.push(
                            Error::io(lang::doing::to_read_the_date_of(), &path, error).to_string(),
                        );
                    }
                }
                continue;
            }
            let day = daily_date(places.daily, &child_rel);
            // A template's heading is mostly words to be filled in.
            let named = crate::template::is_template(places.templates, &child_rel);
            match read_summary(&path, name, day.is_some()) {
                Ok(FirstLook {
                    summary,
                    aliases,
                    blank,
                    modified,
                    created,
                }) => library.notes.push(Note {
                    path,
                    daily: day,
                    rel: child_rel,
                    title: if named {
                        stem_of(name).to_owned()
                    } else {
                        summary.title
                    },
                    aliases,
                    snippet: summary.snippet,
                    modified,
                    created,
                    cloud: false,
                    template: named,
                    blank: blank && !named,
                }),
                Err(error) => library.problems.push(error.to_string()),
            }
        }
    }
    folders.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.name.cmp(&b.name))
    });
    Ok(folders)
}

/// A note's file name without its extension, which is its title until it has been read.
fn stem_of(name: &str) -> &str {
    Path::new(name)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or(name)
}

/// `.md` and `.markdown` files are notes, whatever the capitalisation.
pub(crate) fn is_note_name(name: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("md") || extension.eq_ignore_ascii_case("markdown")
        })
}

/// The day the note at `rel` is the daily note for, if it is one: `Daily/2026-12-19.md`,
/// when `folder`, the folder named for the days, is `Daily`. The folder is at the top of
/// the notes folder, and a folder of the same name further down is not it.
pub fn daily_date(folder: &str, rel: &Path) -> Option<Date> {
    if folder.is_empty() || rel.parent()? != Path::new(folder) {
        return None;
    }
    dates::parse_daily_stem(rel.file_stem()?.to_str()?)
}

/// Reads the title and snippet of the note at `path`, as the note list would show them
/// for a note that is not a daily note.
pub fn summary_of(path: &Path) -> Result<note::Summary> {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    read_summary(path, &name, false).map(|read| read.summary)
}

/// What the note list needs of a file.
struct FirstLook {
    summary: note::Summary,
    aliases: Vec<String>,
    blank: bool,
    modified: SystemTime,
    created: Option<SystemTime>,
}

/// Reads a note's title and snippet. A daily note's snippet is its latest entry, as the
/// note list shows it, when it has one; a long one's is looked for at the end of the file.
fn read_summary(path: &Path, name: &str, daily: bool) -> Result<FirstLook> {
    let mut file =
        File::open(path).map_err(|error| Error::io(lang::doing::to_open(), path, error))?;
    let metadata = file
        .metadata()
        .map_err(|error| Error::io(lang::doing::to_read_the_date_of(), path, error))?;
    let modified = metadata
        .modified()
        .map_err(|error| Error::io(lang::doing::to_read_the_date_of(), path, error))?;
    let mut bytes = Vec::new();
    (&mut file)
        .take(SUMMARY_BYTES)
        .read_to_end(&mut bytes)
        .map_err(|error| Error::io(lang::doing::to_read(), path, error))?;
    // The read may stop in the middle of a character; the damaged end is dropped.
    let text = String::from_utf8_lossy(&bytes);
    let text = text.trim_end_matches('\u{fffd}');
    let mut summary = note::summarise(text, stem_of(name));
    let whole = metadata.len() <= SUMMARY_BYTES;
    if daily {
        let latest = if whole {
            day::latest(text)
        } else {
            let mut end = Vec::new();
            file.seek(SeekFrom::Start(metadata.len() - SUMMARY_BYTES))
                .and_then(|_| file.read_to_end(&mut end))
                .map_err(|error| Error::io(lang::doing::to_read(), path, error))?;
            // The read may start in the middle of a character, too.
            day::latest(String::from_utf8_lossy(&end).trim_start_matches('\u{fffd}'))
        };
        summary.snippet = latest.unwrap_or_else(|| day::snippet(text));
    }
    let blank = whole
        && if daily {
            day::is_blank(text)
        } else {
            note::is_blank(text)
        };
    Ok(FirstLook {
        summary,
        aliases: front_matter::aliases(text),
        blank,
        modified,
        created: metadata.created().ok(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    struct Sample {
        dir: tempfile::TempDir,
    }

    impl Sample {
        fn new() -> Result<Self> {
            let dir = tempfile::tempdir()
                .map_err(|e| Error::io("create", Path::new("a temporary folder"), e))?;
            Ok(Sample { dir })
        }

        fn root(&self) -> &Path {
            self.dir.path()
        }

        /// Writes a note and sets its modification time to `age` seconds ago.
        fn note(&self, rel: &str, text: &str, age: u64) -> Result<()> {
            let path = self.root().join(rel);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(|e| Error::io("create", parent, e))?;
            }
            fs::write(&path, text).map_err(|e| Error::io("write", &path, e))?;
            let file = File::options()
                .write(true)
                .open(&path)
                .map_err(|e| Error::io("open", &path, e))?;
            file.set_modified(SystemTime::now() - Duration::from_secs(age))
                .map_err(|e| Error::io("date", &path, e))
        }

        fn folder(&self, rel: &str) -> Result<()> {
            let path = self.root().join(rel);
            fs::create_dir_all(&path).map_err(|e| Error::io("create", &path, e))
        }
    }

    fn titles<'a>(notes: impl Iterator<Item = &'a Note>) -> Vec<&'a str> {
        notes.map(|note| note.title.as_str()).collect()
    }

    #[test]
    fn a_run_goes_either_way_and_needs_both_ends() {
        let listed: Vec<PathBuf> = ["A", "B", "C", "D"].map(PathBuf::from).to_vec();
        let run = |from: &str, to: &str| between(&listed, Path::new(from), Path::new(to)).to_vec();
        assert_eq!(run("B", "D"), listed[1..]);
        assert_eq!(run("D", "B"), listed[1..]);
        assert_eq!(run("C", "C"), listed[2..3]);
        // The note it began at has left the list.
        assert_eq!(run("Z", "B"), listed[1..2]);
        assert!(run("Y", "Z").is_empty());
    }

    #[test]
    fn an_empty_folder_is_an_empty_library() -> Result<()> {
        let sample = Sample::new()?;
        let library = scan(sample.root(), Places::default())?;
        assert!(library.notes.is_empty());
        assert!(library.folders.is_empty());
        assert!(library.problems.is_empty());
        Ok(())
    }

    #[test]
    fn a_missing_folder_is_an_error_that_names_it() {
        let message = scan(Path::new("/nonexistent-russmd-test"), Places::default())
            .err()
            .map(|error| error.to_string());
        assert!(message.is_some_and(|m| m.contains("nonexistent-russmd-test")));
    }

    fn a_link(title: &str, saved: &str) -> String {
        format!(
            "---\nsaved: {saved}\n---\n# {title}\n\n[{title}](https://example.com/{title} \"example.com\")\n\n#web\n"
        )
    }

    #[test]
    fn saved_links_are_not_among_the_notes() -> Result<()> {
        let sample = Sample::new()?;
        sample.note("Plan.md", "# Plan\n", 10)?;
        sample.note("Links/Old.md", &a_link("Old", "2026-12-01T09:00:00"), 1)?;
        sample.note(
            "Links/Design/New.md",
            &a_link("New", "2026-12-02T09:00:00"),
            5000,
        )?;
        sample.folder("Links/Empty")?;
        // The same file anywhere else is a note with a card in it.
        sample.note(
            "Work/Links/Card.md",
            &a_link("Card", "2026-12-03T09:00:00"),
            20,
        )?;
        sample.note(
            "Linkspace/Card.md",
            &a_link("Beside", "2026-12-03T09:00:00"),
            30,
        )?;
        let library = scan(sample.root(), Places::default())?;
        assert_eq!(titles(library.notes.iter()), ["Plan", "Card", "Beside"]);
        let links: Vec<_> = library
            .links
            .iter()
            .map(|link| link.page.title.as_str())
            .collect();
        assert_eq!(links, ["New", "Old"], "the last one saved is first");
        let collections: Vec<_> = library
            .collections
            .iter()
            .map(|f| f.name.as_str())
            .collect();
        assert_eq!(collections, ["Design", "Empty"]);
        assert!(!library.has_folder(Path::new("Links")));
        assert_eq!(library.links[0].folder(), Path::new("Links/Design"));
        assert!(library.link_at(Path::new("Links/Old.md")).is_some());
        Ok(())
    }

    #[test]
    fn a_folder_of_that_name_keeps_the_notes_it_had() -> Result<()> {
        let sample = Sample::new()?;
        sample.note(
            "Links/About.md",
            "# About these\n\n[Rust](https://rust-lang.org)\n",
            10,
        )?;
        sample.note(
            "Links/Design/One.md",
            &a_link("One", "2026-12-02T09:00:00"),
            5,
        )?;
        sample.note("Links/Old/Deep/Note.md", "# Deep\n", 20)?;
        let library = scan(sample.root(), Places::default())?;
        assert_eq!(titles(library.notes.iter()), ["About these", "Deep"]);
        assert!(library.has_folder(Path::new("Links/Old/Deep")));
        assert!(!library.has_folder(Path::new("Links/Design")));
        assert_eq!(library.collections.len(), 2);
        assert_eq!(library.links.len(), 1);

        let elsewhere = Places {
            links: "Bookmarks",
            ..Places::default()
        };
        let library = scan(sample.root(), elsewhere)?;
        assert_eq!(library.notes.len(), 3, "no longer the links folder");
        assert!(library.links.is_empty() && library.collections.is_empty());
        Ok(())
    }

    #[test]
    fn a_link_in_the_cloud_is_listed_and_not_read() -> Result<()> {
        let sample = Sample::new()?;
        sample.note(
            "Links/Away.md",
            &a_link("Its title", "2026-12-02T09:00:00"),
            10,
        )?;
        let library = scan_with(sample.root(), Places::default(), &|_, _| true)?;
        assert!(library.notes.is_empty());
        assert_eq!(library.links[0].page.title, "Away");
        assert!(library.links[0].cloud && library.links[0].when().is_some());
        Ok(())
    }

    #[test]
    fn notes_are_listed_newest_edit_first() -> Result<()> {
        let sample = Sample::new()?;
        sample.note("Old.md", "# Old\n", 3000)?;
        sample.note("New.md", "# New\n", 10)?;
        sample.note("Work/Middle.md", "# Middle\n", 500)?;
        let library = scan(sample.root(), Places::default())?;
        assert_eq!(titles(library.notes.iter()), ["New", "Middle", "Old"]);
        Ok(())
    }

    #[test]
    fn the_tree_mirrors_the_folders_on_disk() -> Result<()> {
        let sample = Sample::new()?;
        sample.folder("Work/Projects")?;
        sample.folder("Work/Clients")?;
        sample.folder("personal")?;
        sample.folder("Daily")?;
        let library = scan(sample.root(), Places::default())?;
        let names: Vec<_> = library.folders.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["Daily", "personal", "Work"]);
        assert_eq!(library.folder_count(), 5);
        let work = &library.folders[2];
        let children: Vec<_> = work.children.iter().map(|f| f.rel.clone()).collect();
        assert_eq!(
            children,
            [
                PathBuf::from("Work/Clients"),
                PathBuf::from("Work/Projects")
            ]
        );
        assert!(library.has_folder(Path::new("Work/Projects")));
        assert!(!library.has_folder(Path::new("Work/Gone")));
        Ok(())
    }

    #[test]
    fn the_images_folder_is_left_out_of_the_tree() -> Result<()> {
        let sample = Sample::new()?;
        sample.note("assets/2026/12/picture.png", "not text", 4)?;
        sample.note("assets/Stray.md", "# Stray\n", 3)?;
        sample.note("Work/assets/Kept.md", "# Kept\n", 2)?;
        // Markdown filed by the month was attached to a note.
        sample.note("assets/2026/12/list.md", "# List\n", 1)?;
        let library = scan(sample.root(), Places::default())?;
        let names: Vec<_> = library.folders.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["Work"]);
        assert!(!library.has_folder(Path::new("assets")));
        // Only the one at the top is the images folder; one inside another is a folder.
        assert!(library.has_folder(Path::new("Work/assets")));
        // A note in it is still a note.
        assert_eq!(titles(library.notes.iter()), ["Kept", "Stray"]);
        Ok(())
    }

    #[test]
    fn only_markdown_files_are_notes() -> Result<()> {
        let sample = Sample::new()?;
        sample.note("One.md", "# One\n", 1)?;
        sample.note("Two.MARKDOWN", "# Two\n", 2)?;
        sample.note("notes.txt", "# Not a note\n", 3)?;
        sample.note("assets/picture.png", "not text", 4)?;
        sample.note("README", "# No extension\n", 5)?;
        let library = scan(sample.root(), Places::default())?;
        assert_eq!(titles(library.notes.iter()), ["One", "Two"]);
        Ok(())
    }

    #[test]
    fn hidden_files_and_folders_are_never_listed() -> Result<()> {
        let sample = Sample::new()?;
        sample.note("Seen.md", "# Seen\n", 1)?;
        sample.note(".hidden.md", "# Hidden\n", 1)?;
        sample.note(".obsidian/workspace.md", "# Config\n", 1)?;
        sample.note(".git/description.md", "# Git\n", 1)?;
        sample.note("Work/.Draft.md.icloud", "", 1)?;
        let library = scan(sample.root(), Places::default())?;
        assert_eq!(titles(library.notes.iter()), ["Seen"]);
        let names: Vec<_> = library.folders.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["Work"]);
        Ok(())
    }

    #[test]
    fn symbolic_links_are_not_followed() -> Result<()> {
        let sample = Sample::new()?;
        let outside = Sample::new()?;
        outside.note("Secret.md", "# Secret\n", 1)?;
        sample.note("Inside.md", "# Inside\n", 1)?;
        std::os::unix::fs::symlink(outside.root(), sample.root().join("Linked"))
            .map_err(|e| Error::io("link", sample.root(), e))?;
        std::os::unix::fs::symlink(
            outside.root().join("Secret.md"),
            sample.root().join("Linked.md"),
        )
        .map_err(|e| Error::io("link", sample.root(), e))?;
        let library = scan(sample.root(), Places::default())?;
        assert_eq!(titles(library.notes.iter()), ["Inside"]);
        assert!(library.folders.is_empty());
        Ok(())
    }

    #[test]
    fn a_scope_takes_a_folder_and_the_folders_inside_it() -> Result<()> {
        let sample = Sample::new()?;
        sample.note("Top.md", "# Top\n", 1)?;
        sample.note("Work/Plan.md", "# Plan\n", 2)?;
        sample.note("Work/Projects/Kickoff.md", "# Kickoff\n", 3)?;
        sample.note("Workshop/Other.md", "# Other\n", 4)?;
        sample.note("Inbox/Call.md", "# Call\n", 5)?;
        let library = scan(sample.root(), Places::default())?;
        assert_eq!(library.count(&Scope::All), 5);
        let work = Scope::Folder(PathBuf::from("Work"));
        assert_eq!(titles(library.notes_in(&work)), ["Plan", "Kickoff"]);
        assert_eq!(titles(library.notes_in(&Scope::inbox())), ["Call"]);
        assert_eq!(library.count(&Scope::Folder(PathBuf::from("Nowhere"))), 0);

        Ok(())
    }

    #[test]
    fn a_note_still_in_the_cloud_is_listed_by_its_name_and_not_read() -> Result<()> {
        use std::os::unix::fs::PermissionsExt;

        let sample = Sample::new()?;
        sample.note("Work/Here.md", "# Downloaded\n\nIts text.\n", 1)?;
        sample.note("Work/Still away.md", "# A title inside\n\nNever seen.\n", 2)?;
        sample.note(
            "Daily/2026-12-19.md",
            "# Saturday\n\n## 09:15\n\nAway.\n",
            3,
        )?;
        // A file cannot be made dataless by hand, so two are named as such, and are
        // made unreadable: a scan that opened either would have a problem to report.
        let away = ["Still away.md", "2026-12-19.md"];
        for rel in ["Work/Still away.md", "Daily/2026-12-19.md"] {
            let path = sample.root().join(rel);
            fs::set_permissions(&path, fs::Permissions::from_mode(0o000))
                .map_err(|e| Error::io("lock", &path, e))?;
        }
        let in_cloud = |path: &Path, _: &Metadata| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| away.contains(&name))
        };

        let library = scan_with(sample.root(), Places::default(), &in_cloud)?;
        assert_eq!(library.problems, Vec::<String>::new());
        assert_eq!(
            titles(library.notes.iter()),
            ["Downloaded", "Still away", "2026-12-19"]
        );
        let here = &library.notes[0];
        assert!(!here.cloud);
        assert_eq!(here.snippet, "Its text.");
        let waiting = &library.notes[1];
        assert!(waiting.cloud);
        assert_eq!(waiting.snippet, "");
        assert_eq!(waiting.rel, PathBuf::from("Work/Still away.md"));
        // Its date is the file's, which the folder listing has.
        assert!(waiting.modified < here.modified);
        // A daily note is known for its day by its name alone.
        let day = dates::parse_daily_stem("2026-12-19");
        assert!(day.is_some_and(|day| library.daily_note(day).is_some_and(|note| note.cloud)));
        // Counted with the rest.
        assert_eq!(library.count(&Scope::Folder(PathBuf::from("Work"))), 2);

        // The ordinary scan asks the system, which says these files are all here, and
        // so tries to read the two it cannot open.
        let plain = scan(sample.root(), Places::default())?;
        assert_eq!(plain.notes.len(), 1);
        assert_eq!(plain.problems.len(), 2);
        assert!(plain.notes.iter().all(|note| !note.cloud));
        Ok(())
    }

    #[test]
    fn titles_snippets_and_paths_come_from_the_file() -> Result<()> {
        let sample = Sample::new()?;
        sample.note(
            "Work/Projects/Project kickoff.md",
            "# Project kickoff\n\nAgreed the scope with **Sam**.\n",
            1,
        )?;
        sample.note("Untitled.md", "", 2)?;
        let library = scan(sample.root(), Places::default())?;
        let kickoff = &library.notes[0];
        assert_eq!(kickoff.title, "Project kickoff");
        assert_eq!(kickoff.snippet, "Agreed the scope with Sam.");
        assert_eq!(
            kickoff.rel,
            PathBuf::from("Work/Projects/Project kickoff.md")
        );
        assert_eq!(kickoff.crumb(), "Work / Projects / Project kickoff");
        assert_eq!(kickoff.path, sample.root().join(&kickoff.rel));
        assert_eq!(library.notes[1].title, "Untitled");
        assert_eq!(library.notes[1].crumb(), "Untitled");
        assert!(library.note_at(Path::new("Untitled.md")).is_some());
        assert!(library.note_at(Path::new("Missing.md")).is_none());
        Ok(())
    }

    #[test]
    fn daily_notes_are_found_by_name() -> Result<()> {
        let sample = Sample::new()?;
        sample.note("Daily/2026-12-19.md", "# Saturday 19 December 2026\n", 1)?;
        sample.note("Daily/2026-12-18.md", "# Friday 18 December 2026\n", 2)?;
        sample.note("Daily/Notes on dailies.md", "# Notes on dailies\n", 3)?;
        sample.note("Work/2026-12-19.md", "# Not a daily note\n", 4)?;
        let library = scan(sample.root(), Places::default())?;
        let saturday = Date::new(2026, 12, 19).map_err(|e| Error::Format {
            what: "a date",
            path: PathBuf::new(),
            detail: e.to_string(),
        })?;
        assert_eq!(
            library.daily_note(saturday).map(|n| n.title.as_str()),
            Some("Saturday 19 December 2026")
        );
        let dated = library
            .notes
            .iter()
            .filter(|n| n.daily_date().is_some())
            .count();
        assert_eq!(dated, 2);
        assert_eq!(
            library.daily_note(saturday).map(|n| n.crumb()),
            Some("Daily / 2026-12-19".to_string())
        );
        Ok(())
    }

    #[test]
    fn a_note_nobody_has_written_in_is_known_for_one() -> Result<()> {
        let sample = Sample::new()?;
        let day = "# Saturday 26 December 2026\n\n## Todo\n\n";
        sample.note("Daily/2026-12-26.md", day, 0)?;
        sample.note("Daily/2026-12-25.md", &format!("{day}- [ ] Rest\n"), 0)?;
        // The same words are something written in a note that is for no day.
        sample.note("Inbox/Copy.md", day, 0)?;
        sample.note("Inbox/Untitled.md", crate::vault::NEW_NOTE_TEXT, 0)?;
        sample.note("Templates/Page.md", crate::vault::NEW_NOTE_TEXT, 0)?;
        let library = scan(sample.root(), Places::default())?;
        let mut blank: Vec<_> = library.notes.iter().filter(|note| note.blank).collect();
        blank.sort_by(|a, b| a.rel.cmp(&b.rel));
        assert_eq!(
            titles(blank.iter().copied()),
            ["Saturday 26 December 2026", "Untitled"]
        );
        assert!(blank.iter().all(|note| note.snippet.is_empty()));
        // Only a day's is one that its list leaves out, and not while it is today.
        let empty = |today| {
            let notes = library.notes.iter();
            titles(notes.filter(|note| note.is_empty_day(today)))
        };
        let day = |day| Date::constant(2026, 12, day);
        assert_eq!(empty(day(28)), ["Saturday 26 December 2026"]);
        assert!(empty(day(26)).is_empty());
        // The daily notes have a list of their own, and the templates are in Settings.
        assert_eq!(library.count(&Scope::All), 5);
        let all = |days| library.count(&Scope::AllNotes { days });
        assert_eq!((all(true), all(false)), (4, 2));
        let listed = Scope::AllNotes { days: false };
        let kinds = library.notes_in(&listed).map(Note::kind);
        assert!(kinds.into_iter().all(|kind| kind == Kind::Note));
        // A path says the same as the note that is there.
        let of = |note: &Note| Places::default().kind_of(&note.rel);
        assert!(library.notes.iter().all(|note| of(note) == note.kind()));
        Ok(())
    }

    #[test]
    fn a_daily_note_shows_its_latest_entry() -> Result<()> {
        let sample = Sample::new()?;
        sample.note(
            "Daily/2026-12-19.md",
            "# Saturday 19 December 2026\n\n## 09:15\n\nStand-up.\n\n## 14:32\n\nCall with Sam.\n",
            0,
        )?;
        // With no entry yet it shows its start, as any note does.
        sample.note(
            "Daily/2026-12-18.md",
            "# Friday 18 December 2026\n\nA plain day.\n",
            10,
        )?;
        // A time heading means nothing special in any other note.
        sample.note(
            "Minutes.md",
            "# Minutes\n\n## 09:15\n\nStand-up.\n\n## 14:32\n\nCall.\n",
            20,
        )?;
        // The latest entry of a long daily note is past what is read for its title.
        let mut long = String::from("# Thursday 17 December 2026\n\n## 08:00\n\n");
        long.push_str(&"A long morning. ".repeat(3000));
        long.push_str("\n\n## 17:45\n\nThe last thing.\n");
        sample.note("Daily/2026-12-17.md", &long, 30)?;

        let library = scan(sample.root(), Places::default())?;
        let snippet = |rel: &str| {
            library
                .note_at(Path::new(rel))
                .map(|note| (note.title.clone(), note.snippet.clone()))
                .unwrap_or_default()
        };
        assert_eq!(
            snippet("Daily/2026-12-19.md"),
            (
                "Saturday 19 December 2026".into(),
                "14:32 Call with Sam.".into()
            )
        );
        assert_eq!(snippet("Daily/2026-12-18.md").1, "A plain day.");
        assert_eq!(snippet("Minutes.md").1, "09:15 Stand-up. 14:32 Call.");
        assert_eq!(
            snippet("Daily/2026-12-17.md"),
            (
                "Thursday 17 December 2026".into(),
                "17:45 The last thing.".into()
            )
        );
        Ok(())
    }

    #[test]
    fn a_long_note_is_summarised_from_its_start() -> Result<()> {
        let sample = Sample::new()?;
        let text = format!("# Long\n\n{}", "é🦀 ".repeat(20_000));
        sample.note("Long.md", &text, 1)?;
        let library = scan(sample.root(), Places::default())?;
        assert_eq!(library.notes[0].title, "Long");
        assert!(library.notes[0].snippet.starts_with("é🦀 é🦀"));
        assert!(!library.notes[0].snippet.contains('\u{fffd}'));
        assert_eq!(read_note(&library.notes[0].path)?, text);
        Ok(())
    }

    #[test]
    fn a_note_that_is_not_utf8_is_listed_but_cannot_be_shown() -> Result<()> {
        let sample = Sample::new()?;
        let path = sample.root().join("Latin.md");
        fs::write(&path, b"# Caf\xe9\n").map_err(|e| Error::io("write", &path, e))?;
        let library = scan(sample.root(), Places::default())?;
        assert_eq!(library.notes.len(), 1);
        let message = read_note(&path).err().map(|error| error.to_string());
        assert!(message.is_some_and(|m| m.contains("not UTF-8") && m.contains("Latin.md")));
        Ok(())
    }

    #[test]
    fn scanning_writes_nothing_into_the_notes_folder() -> Result<()> {
        let sample = Sample::new()?;
        sample.note("One.md", "# One\n", 1)?;
        scan(sample.root(), Places::default())?;
        let names: Vec<_> = fs::read_dir(sample.root())
            .map_err(|e| Error::io("list", sample.root(), e))?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from("One.md")]);
        Ok(())
    }

    #[test]
    fn the_daily_notes_are_the_dated_ones_in_the_folder_named_for_them() -> Result<()> {
        let sample = Sample::new()?;
        sample.note(
            "Daily/2026-12-19.md",
            "# Saturday\n\n## 09:00\n\nIn Daily.\n",
            1,
        )?;
        sample.note(
            "Journal/2026-12-18.md",
            "# Friday\n\n## 10:00\n\nFirst.\n\n## 11:00\n\nSecond.\n",
            2,
        )?;
        sample.note("Journal/Plans.md", "# Plans\n", 3)?;
        sample.note("Work/Journal/2026-12-17.md", "# Not a day\n", 4)?;

        let by_default = scan(sample.root(), Places::default())?;
        let days = |library: &Library| -> Vec<PathBuf> {
            let mut days: Vec<PathBuf> = library
                .notes
                .iter()
                .filter(|note| note.daily_date().is_some())
                .map(|note| note.rel.clone())
                .collect();
            days.sort();
            days
        };
        assert_eq!(days(&by_default), [PathBuf::from("Daily/2026-12-19.md")]);

        // Named otherwise, the days are read from there, and only from the folder at the
        // top of the notes folder. A note in it that is not named by a date is not a day.
        let renamed = scan(
            sample.root(),
            Places {
                daily: "Journal",
                ..Places::default()
            },
        )?;
        assert_eq!(days(&renamed), [PathBuf::from("Journal/2026-12-18.md")]);
        let friday = dates::parse_daily_stem("2026-12-18");
        assert!(friday.is_some_and(|day| renamed.daily_note(day).is_some()));
        // A daily note's line in the list is its latest entry; any other note's is its
        // first lines.
        let snippet = |library: &Library, rel: &str| {
            library
                .note_at(Path::new(rel))
                .map(|note| note.snippet.clone())
        };
        assert_eq!(
            snippet(&renamed, "Journal/2026-12-18.md").as_deref(),
            Some("11:00 Second.")
        );
        assert_ne!(
            snippet(&by_default, "Journal/2026-12-18.md").as_deref(),
            Some("11:00 Second.")
        );

        assert_eq!(
            daily_date("Journal", Path::new("Journal/2026-12-18.md")),
            friday
        );
        assert_eq!(
            daily_date("Journal", Path::new("Daily/2026-12-18.md")),
            None
        );
        assert_eq!(
            daily_date("Journal", Path::new("journal/2026-12-18.md")),
            None
        );
        assert_eq!(daily_date("Journal", Path::new("Journal/Plans.md")), None);
        assert_eq!(daily_date("Journal", Path::new("2026-12-18.md")), None);
        // No name means no daily folder, not the top of the notes folder.
        assert_eq!(daily_date("", Path::new("2026-12-18.md")), None);
        Ok(())
    }

    #[test]
    fn the_list_can_be_put_in_order() -> Result<()> {
        let sample = Sample::new()?;
        sample.note("Week 10.md", "# Week 10", 1)?;
        sample.note("apple.md", "# apple", 2)?;
        sample.note("Week 9.md", "# Week 9", 3)?;
        sample.note("Banana.md", "# Banana", 4)?;
        let mut library = scan(sample.root(), Places::default())?;
        // Made in the opposite order to their edits.
        let count = library.notes.len() as u64;
        for (at, note) in library.notes.iter_mut().enumerate() {
            let age = Duration::from_secs(count - at as u64);
            note.created = Some(SystemTime::UNIX_EPOCH + Duration::from_secs(100) - age);
        }
        let order = |sort, reversed| {
            let mut notes: Vec<&Note> = library.notes.iter().collect();
            Order::By { sort, reversed }.arrange(&mut notes, |note| note);
            titles(notes.into_iter()).join(", ")
        };
        assert_eq!(
            order(SortBy::Edited, false),
            "Week 10, apple, Week 9, Banana"
        );
        assert_eq!(
            order(SortBy::Edited, true),
            "Banana, Week 9, apple, Week 10"
        );
        assert_eq!(
            order(SortBy::Created, false),
            "Banana, Week 9, apple, Week 10"
        );
        assert_eq!(
            order(SortBy::Title, false),
            "apple, Banana, Week 9, Week 10"
        );
        assert_eq!(order(SortBy::Title, true), "Week 10, Week 9, Banana, apple");
        Ok(())
    }

    #[test]
    fn daily_notes_go_by_their_day_and_not_by_their_edits() -> Result<()> {
        let sample = Sample::new()?;
        // The oldest day was edited last.
        sample.note("Daily/2025-12-31.md", "", 1)?;
        sample.note("Daily/About.md", "# About", 2)?;
        sample.note("Daily/2026-12-20.md", "", 3)?;
        sample.note("Daily/2026-12-21.md", "", 4)?;
        let library = scan(sample.root(), Places::default())?;
        let order = |oldest_first| {
            let mut notes: Vec<&Note> = library.notes.iter().collect();
            Order::Days { oldest_first }.arrange(&mut notes, |note| note);
            notes
                .iter()
                .filter_map(|note| note.rel.file_stem()?.to_str())
                .collect::<Vec<_>>()
                .join(", ")
        };
        assert_eq!(order(false), "2026-12-21, 2026-12-20, 2025-12-31, About");
        assert_eq!(order(true), "2025-12-31, 2026-12-20, 2026-12-21, About");
        Ok(())
    }
}

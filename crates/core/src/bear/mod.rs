//! Importing notes from Bear (the plan, section 3.20 and decision 38).
//!
//! The user makes a backup in Bear, or exports notes from it, and chooses what it saved.
//! Bear's own database is never opened: its layout is private to Bear and can change.
//!
//! - A backup (`.bear2bk`) is a zip with a folder called `….textbundle` for each note.
//!   That folder holds `text.md`, an `info.json` with Bear's own details, and `assets/`.
//! - An export is the same folders loose, or zipped one to a file (`.textpack`), or plain
//!   markdown files beside their images.
//!
//! [`Export::open`] reads the text of every note and works out what an import would do;
//! nothing has been written when it returns. [`Export::import`] then writes the notes to
//! a folder of their own that was not there before, so no note the user has can be
//! changed. Images and other files go in `assets/`, as every image does.

mod convert;
mod files;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use jiff::Timestamp;
use serde_json::Value;

use self::convert::{Attached, Surroundings};
use self::files::{Files, extension};
use crate::links::Names;
use crate::{Error, Result, dates, images, lang, note, tags, vault};

/// The folder an import is put in, or this with a number when there is one already.
pub const FOLDER: &str = "Bear";
/// The folder inside it for the notes that were archived in Bear.
const ARCHIVE: &str = "Archive";
/// What a note with nothing to name it is called.
const UNTITLED: &str = "Untitled";

/// What the user can choose about an import.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choices {
    /// Put each note in a folder named for its first tag: `#work/plans` in `work/plans`.
    pub tag_folders: bool,
    /// Bring the archived notes too, in a folder of their own.
    pub archived: bool,
}

impl Default for Choices {
    fn default() -> Self {
        Self {
            tag_folders: true,
            archived: true,
        }
    }
}

/// How much an import with some [`Choices`] would bring.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Amount {
    pub notes: usize,
    pub images: usize,
    /// Files that are not images.
    pub files: usize,
    pub tags: usize,
}

/// What is in the export and will not be brought, whatever is chosen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LeftOut {
    pub trashed: usize,
    /// Notes locked with a password, which Bear keeps encrypted in a backup.
    pub locked: usize,
    pub empty: usize,
    /// Files that came with a note whose text does not mention them.
    pub unused: usize,
    /// Files a note mentions that are not in the export.
    pub missing: usize,
    /// Anything that could not be read, each as a sentence.
    pub problems: Vec<String>,
}

/// What an import did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Done {
    /// The folder the notes are in, inside the notes folder.
    pub folder: PathBuf,
    pub notes: usize,
    /// Images and other files that notes show or link to.
    pub files: usize,
    /// Anything that could not be written, each as a sentence.
    pub problems: Vec<String>,
}

/// One note, read and not yet written.
struct Draft {
    title: String,
    id: Option<String>,
    text: String,
    /// The folder of the export its files are named from.
    base: String,
    /// Where the files that came with it are, ending in `/`.
    kept: String,
    archived: bool,
    created: Option<SystemTime>,
    modified: Option<SystemTime>,
    /// What converting it found: its tags, and the files it mentions.
    tags: Vec<String>,
    uses: BTreeSet<String>,
}

/// An export from Bear that has been read, and what importing it would do.
pub struct Export {
    files: Files,
    drafts: Vec<Draft>,
    left_out: LeftOut,
}

/// The kinds of file a note's text is kept in.
const TEXTS: [&str; 3] = ["md", "markdown", "txt"];

impl Export {
    /// Reads what the user chose: backups, exported notes, or folders of them.
    pub fn open(chosen: &[PathBuf]) -> Result<Self> {
        let mut files = Files::open(chosen)?;
        let mut left_out = LeftOut {
            problems: std::mem::take(&mut files.problems),
            ..LeftOut::default()
        };
        let found = notes_in(&mut files);
        let mut drafts = Vec::new();
        for text in found {
            if let Some(draft) = read_note(&mut files, &text, &mut left_out) {
                drafts.push(draft);
            }
        }
        let nothing = drafts.is_empty()
            && left_out.trashed + left_out.locked + left_out.empty == 0
            && left_out.problems.is_empty();
        if nothing {
            let database = files
                .paths()
                .any(|path| matches!(extension(path).as_str(), "sqlite" | "db"));
            let detail = if database {
                lang::importing::it_is_a_copy_of_bears()
            } else {
                lang::importing::there_are_no_notes_in_it()
            };
            return Err(Error::Format {
                what: lang::importing::the_bear_export(),
                path: chosen.first().cloned().unwrap_or_default(),
                detail: detail.into(),
            });
        }

        // Converting each note once, without writing anything, says which files it uses
        // and which tags it will have.
        for draft in &mut drafts {
            let mut look = Look {
                files: &files,
                base: &draft.base,
                uses: BTreeSet::new(),
                missing: 0,
            };
            let text = convert::convert(&draft.text, &mut look);
            left_out.missing += look.missing;
            draft.uses = look.uses;
            draft.tags = tags::of_note(&text);
        }
        let used: HashSet<&String> = drafts.iter().flat_map(|draft| &draft.uses).collect();
        let bundles: HashSet<String> = drafts.iter().map(|draft| draft.kept.clone()).collect();
        left_out.unused = files
            .paths()
            .filter(|path| {
                path.match_indices('/')
                    .any(|(at, _)| bundles.contains(&path[..=at]))
                    && !used.contains(&(*path).to_owned())
            })
            .count();
        Ok(Self {
            files,
            drafts,
            left_out,
        })
    }

    fn chosen(&self, choices: Choices) -> impl Iterator<Item = &Draft> {
        self.drafts
            .iter()
            .filter(move |draft| choices.archived || !draft.archived)
    }

    /// How much an import would bring.
    pub fn amount(&self, choices: Choices) -> Amount {
        let mut amount = Amount::default();
        let mut tagged = HashSet::new();
        let mut used = HashSet::new();
        for draft in self.chosen(choices) {
            amount.notes += 1;
            tagged.extend(draft.tags.iter().map(|name| tags::key(name)));
            used.extend(&draft.uses);
        }
        amount.tags = tagged.len();
        amount.images = used.iter().filter(|path| is_image_name(path)).count();
        amount.files = used.len() - amount.images;
        amount
    }

    /// How many of the notes were archived in Bear.
    pub fn archived(&self) -> usize {
        self.drafts.iter().filter(|draft| draft.archived).count()
    }

    pub fn left_out(&self) -> &LeftOut {
        &self.left_out
    }

    /// Writes the notes to a new folder in the notes folder at `root`. `existing` are the
    /// notes already there, which decide how a link has to be written to reach the note it
    /// means. `progress` is told after each note how many are done.
    ///
    /// A note that cannot be written is said in [`Done::problems`], and the rest go on.
    pub fn import(
        &mut self,
        root: &Path,
        existing: &[PathBuf],
        choices: Choices,
        progress: &dyn Fn(usize),
    ) -> Result<Done> {
        let folder = make_folder(root)?;
        let mut done = Done {
            folder: folder.clone(),
            ..Done::default()
        };
        let drafts: Vec<Draft> = std::mem::take(&mut self.drafts)
            .into_iter()
            .filter(|draft| choices.archived || !draft.archived)
            .collect();

        // Every note is given its place first, so that a link can be written to one that
        // has not been written yet.
        let places = places(&drafts, &folder, choices);
        let names = Names::new(
            existing
                .iter()
                .map(PathBuf::as_path)
                .chain(places.iter().map(PathBuf::as_path)),
        );
        let mut titles: HashMap<String, usize> = HashMap::new();
        let mut ids: HashMap<&str, usize> = HashMap::new();
        for (index, draft) in drafts.iter().enumerate() {
            // Of two with one title, a link means the one that is not archived, and then
            // the one changed last.
            let rank = |index: usize| (!drafts[index].archived, drafts[index].modified);
            let entry = titles.entry(fold_title(&draft.title)).or_insert(index);
            if rank(index) > rank(*entry) {
                *entry = index;
            }
            if let Some(id) = &draft.id {
                ids.insert(id, index);
            }
        }

        let mut saved: HashMap<String, Attached> = HashMap::new();
        let mut saved_at: HashMap<String, PathBuf> = HashMap::new();
        for (index, draft) in drafts.iter().enumerate() {
            let place = &places[index];
            let day = draft
                .created
                .and_then(dates::local)
                .map_or_else(today, |local| local.date);
            // The files come first, so that a note never shows one that is not there.
            saved.clear();
            for path in &draft.uses {
                if !saved_at.contains_key(path) {
                    let name = path.rsplit('/').next().unwrap_or(path);
                    let added = self
                        .files
                        .read(path)
                        .and_then(|bytes| {
                            images::save_file(root, day, name, &bytes)
                                .map_err(|error| error.to_string())
                        })
                        .map(|added| added.rel);
                    match added {
                        Ok(rel) => {
                            done.files += 1;
                            saved_at.insert(path.clone(), rel);
                        }
                        Err(detail) => {
                            done.problems.push(lang::importing::in_was_not_brought(
                                &detail,
                                name,
                                &draft.title,
                            ));
                            continue;
                        }
                    }
                }
                if let Some(rel) = saved_at.get(path) {
                    let name = rel
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    saved.insert(
                        path.clone(),
                        Attached {
                            address: images::address(place, rel),
                            image: images::Kind::of_name(&name).is_some(),
                            name,
                        },
                    );
                }
            }
            let mut write = Write {
                files: &self.files,
                base: &draft.base,
                saved: &saved,
                titles: &titles,
                ids: &ids,
                places: &places,
                names: &names,
                place,
            };
            let text = convert::convert(&draft.text, &mut write);
            match write_note(root, place, &text, draft) {
                Ok(()) => done.notes += 1,
                Err(error) => done.problems.push(error.to_string()),
            }
            progress(index + 1);
        }
        Ok(done)
    }
}

/// The text file of each note in an export, in order of path.
fn notes_in(files: &mut Files) -> Vec<String> {
    let all: HashSet<&str> = files.paths().collect();
    let mut bundles: HashMap<&str, &str> = HashMap::new();
    for path in files.paths() {
        let Some((folder, name)) = path.rsplit_once('/') else {
            continue;
        };
        let kind = extension(name);
        let text = name.to_ascii_lowercase().starts_with("text.") && TEXTS.contains(&&*kind);
        let bundle = matches!(
            extension(folder).as_str(),
            "textbundle" | "textpack" | "bearnote"
        ) || all.contains(format!("{folder}/info.json").as_str());
        if text && bundle {
            let rank = |path: &str| TEXTS.iter().position(|known| *known == extension(path));
            let there = bundles.entry(folder).or_insert(path);
            if rank(path) < rank(there) {
                *there = path;
            }
        }
    }
    let in_bundle = |path: &str| {
        path.match_indices('/')
            .any(|(at, _)| bundles.contains_key(&path[..at]))
    };
    let mut notes: Vec<String> = bundles.values().map(|path| (*path).to_owned()).collect();
    notes.extend(
        files
            .paths()
            .filter(|path| crate::reading::is_markdown(&extension(path)) && !in_bundle(path))
            .map(str::to_owned),
    );
    // Markdown can be a file attached to a note, as anything can: `Trip/list.md`, when
    // `Trip.md` is beside that folder and links to it.
    let mut attached = HashSet::new();
    let mut texts: HashMap<String, String> = HashMap::new();
    for path in &notes {
        let Some((folder, name)) = path.rsplit_once('/') else {
            continue;
        };
        let owner = format!("{folder}.md");
        if !files.has(&owner) {
            continue;
        }
        let text = texts.entry(owner).or_insert_with_key(|owner| {
            let bytes = files.read(owner).unwrap_or_default();
            crate::reading::percent_decode(&String::from_utf8_lossy(&bytes))
        });
        let folder = folder.rsplit('/').next().unwrap_or(folder);
        if text.contains(&format!("]({folder}/{name})")) {
            attached.insert(path.clone());
        }
    }
    notes.retain(|path| !attached.contains(path));
    files.attached = attached;
    notes.sort();
    notes
}

/// The date in the name Bear gives the export of a note with no title, which is the
/// moment it was made: `2023-07-02T160934Z`.
fn unnamed(name: &str) -> Option<dates::Date> {
    let (date, time) = name.split_once('T')?;
    let time = time.strip_suffix('Z')?;
    (time.len() == 6 && time.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| dates::parse_daily_stem(date))
        .flatten()
}

/// Whether a tag is a colour, such as `#FF4E6B`, written in a note about something else.
/// It is still a tag, as it is in Bear, but not one to name a folder by.
fn is_colour(tag: &str) -> bool {
    let first = tag.chars().next();
    matches!(tag.len(), 6 | 8)
        && tag.bytes().all(|byte| byte.is_ascii_hexdigit())
        && (tag.bytes().any(|byte| byte.is_ascii_digit()) || tag.chars().all(|c| Some(c) == first))
}

/// Reads one note, or counts why it is left out.
fn read_note(files: &mut Files, path: &str, left_out: &mut LeftOut) -> Option<Draft> {
    let (folder, file) = path.rsplit_once('/')?;
    let info = files
        .find(folder, "info.json")
        .and_then(|info| files.read(&info).ok())
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
    let bear = info
        .as_ref()
        .and_then(|info| info.get("net.shinyfrog.bear"))
        .unwrap_or(&Value::Null);
    if is_set(bear.get("trashed")) {
        left_out.trashed += 1;
        return None;
    }
    if is_set(bear.get("encrypted")) || is_set(bear.get("locked")) {
        left_out.locked += 1;
        return None;
    }
    let bundled = file.to_ascii_lowercase().starts_with("text.") && info.is_some()
        || extension(folder) == "textbundle";
    let named = if bundled { folder } else { path };
    let named = named.rsplit('/').next().unwrap_or(named);
    let named = named.rsplit_once('.').map_or(named, |(stem, _)| stem);

    let text = match files.read(path).map(String::from_utf8) {
        Ok(Ok(text)) => text,
        Ok(Err(_)) => {
            left_out
                .problems
                .push(lang::importing::is_not_text_so_it_was(named));
            return None;
        }
        Err(detail) => {
            left_out
                .problems
                .push(lang::importing::was_not_read_label(&detail, named));
            return None;
        }
    };
    if text
        .trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
        .is_empty()
    {
        left_out.empty += 1;
        return None;
    }
    // A plain markdown file has no details but the disk's own.
    let on_disk = (!bundled)
        .then(|| files.on_disk(path))
        .flatten()
        .and_then(|path| std::fs::metadata(path).ok());
    Some(Draft {
        title: note::title(&text)
            .or_else(|| {
                unnamed(named).map(|date| lang::importing::note_from(dates::long_date(date)))
            })
            .or_else(|| (!named.trim().is_empty()).then(|| named.trim().to_owned()))
            .unwrap_or_else(|| UNTITLED.to_owned()),
        id: bear
            .get("uniqueIdentifier")
            .and_then(Value::as_str)
            .map(str::to_owned),
        base: folder.to_owned(),
        kept: if bundled {
            format!("{folder}/assets/")
        } else {
            format!("{folder}/{named}/")
        },
        archived: is_set(bear.get("archived")),
        created: when(bear.get("creationDate"))
            .or_else(|| on_disk.as_ref().and_then(|disk| disk.created().ok())),
        modified: when(bear.get("modificationDate"))
            .or_else(|| on_disk.as_ref().and_then(|disk| disk.modified().ok())),
        text,
        tags: Vec::new(),
        uses: BTreeSet::new(),
    })
}

/// Whether one of Bear's details is on. It writes 1 for that; `true` is taken too.
fn is_set(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(on)) => *on,
        Some(Value::Number(number)) => number.as_f64().is_some_and(|number| number != 0.),
        _ => false,
    }
}

/// A date as Bear writes it: `2026-12-19T14:32:12Z`, or with an offset.
fn when(value: Option<&Value>) -> Option<SystemTime> {
    let written = value?.as_str()?.trim();
    let time: Timestamp = written.parse().ok().or_else(|| {
        jiff::fmt::strtime::parse("%Y-%m-%dT%H:%M:%S%z", written)
            .and_then(|parsed| parsed.to_timestamp())
            .or_else(|_| {
                jiff::fmt::strtime::parse("%Y-%m-%d %H:%M:%S %z", written)
                    .and_then(|parsed| parsed.to_timestamp())
            })
            .ok()
    })?;
    SystemTime::try_from(time).ok()
}

fn today() -> dates::Date {
    dates::local(SystemTime::now()).map_or(dates::Date::ZERO, |local| local.date)
}

fn is_image_name(path: &str) -> bool {
    images::Kind::of_name(path).is_some()
}

/// A title as links compare it.
fn fold_title(title: &str) -> String {
    title
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Makes the folder the import goes in: `Bear`, or `Bear 2` when there is one.
fn make_folder(root: &Path) -> Result<PathBuf> {
    let mut number = 1u32;
    loop {
        let rel = PathBuf::from(folder_name(number));
        let path = vault::resolve(root, &rel)?;
        match std::fs::create_dir(&path) {
            Ok(()) => return Ok(rel),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists && number < 10_000 => {
                number += 1;
            }
            Err(error) => return Err(Error::io(lang::doing::to_create(), &path, error)),
        }
    }
}

fn folder_name(number: u32) -> String {
    if number == 1 {
        FOLDER.to_owned()
    } else {
        format!("{FOLDER} {number}")
    }
}

/// The name the folder of an import made now would have.
pub fn next_folder(root: &Path) -> String {
    (1..10_000)
        .map(folder_name)
        .find(|name| std::fs::symlink_metadata(root.join(name)).is_err())
        .unwrap_or_else(|| FOLDER.to_owned())
}

/// Where each note goes, as a path inside the notes folder. No two are the same, however
/// the file system compares names.
fn places(drafts: &[Draft], folder: &Path, choices: Choices) -> Vec<PathBuf> {
    let mut taken: HashSet<String> = HashSet::new();
    // `#Work` and `#work` are one tag, so they are one folder, spelled as first met.
    let mut spelled: HashMap<String, String> = HashMap::new();
    drafts
        .iter()
        .map(|draft| {
            let mut dir = folder.to_path_buf();
            if draft.archived {
                dir.push(ARCHIVE);
            }
            if choices.tag_folders
                && let Some(tag) = draft.tags.iter().find(|tag| !is_colour(tag))
            {
                for piece in tag.split('/').filter_map(note::file_stem) {
                    let key = dir.join(&piece).to_string_lossy().to_lowercase();
                    dir.push(spelled.entry(key).or_insert(piece));
                }
            }
            let stem = note::file_stem(&draft.title).unwrap_or_else(|| UNTITLED.to_owned());
            let mut number = 1u32;
            loop {
                let name = if number == 1 {
                    format!("{stem}.md")
                } else {
                    format!("{stem} {number}.md")
                };
                let place = dir.join(name);
                if taken.insert(place.to_string_lossy().to_lowercase()) {
                    return place;
                }
                number += 1;
            }
        })
        .collect()
}

/// Writes one note with the dates it had in Bear.
fn write_note(root: &Path, place: &Path, text: &str, draft: &Draft) -> Result<()> {
    let path = vault::resolve(root, place)?;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)
            .map_err(|error| Error::io(lang::doing::to_create(), folder, error))?;
    }
    if !crate::fs::create_atomic(&path, text.as_bytes())? {
        return Err(Error::io(
            lang::doing::to_create(),
            &path,
            std::io::Error::other(lang::importing::another_program_made_a_file_of()),
        ));
    }
    // A file system that will not keep the dates is no reason to lose the note.
    if let Ok(file) = File::options().write(true).open(&path) {
        let mut times = std::fs::FileTimes::new();
        if let Some(modified) = draft.modified.or(draft.created) {
            times = times.set_modified(modified);
        }
        #[cfg(target_os = "macos")]
        if let Some(created) = draft.created {
            use std::os::macos::fs::FileTimesExt as _;
            times = times.set_created(created);
        }
        let _ = file.set_times(times);
    }
    Ok(())
}

/// The file `written` names, as a path in the export. An address with a scheme or from
/// the top of a site is not one.
fn named_file(files: &Files, base: &str, written: &str) -> Option<String> {
    if written.is_empty() || written.starts_with(['/', '#']) || written.contains("://") {
        return None;
    }
    files
        .find(base, &crate::reading::percent_decode(written))
        .or_else(|| files.find(base, written))
        // A link from one loose note to another is not an attachment.
        .filter(|path| {
            !crate::reading::is_markdown(&extension(path))
                || path.contains("/assets/")
                || files.attached.contains(path)
        })
}

/// Whether an address with nothing at the end of it was meant for a file that came with
/// the note, and not for a site written without its `https://`, or for another note.
fn means_a_file(written: &str) -> bool {
    let kind = extension(written);
    let first = written.split('/').next().unwrap_or(written);
    !written.contains(':')
        && !written.starts_with(['/', '#'])
        && !kind.is_empty()
        && !crate::reading::is_markdown(&kind)
        && (is_image_name(written)
            || written.contains('/') && (matches!(first, "." | "..") || !first.contains('.')))
}

/// The conversion made before anything is written: it only takes note of what it meets.
struct Look<'a> {
    files: &'a Files,
    base: &'a str,
    uses: BTreeSet<String>,
    missing: usize,
}

impl Surroundings for Look<'_> {
    fn file(&mut self, written: &str) -> Option<Attached> {
        let Some(path) = named_file(self.files, self.base, written) else {
            if means_a_file(written) {
                self.missing += 1;
            }
            return None;
        };
        let found = Attached {
            address: String::new(),
            name: String::new(),
            image: is_image_name(&path),
        };
        self.uses.insert(path);
        Some(found)
    }

    fn titled(&self, _: &str) -> Option<String> {
        None
    }

    fn identified(&self, _: &str) -> Option<String> {
        None
    }
}

/// The conversion whose text is written.
struct Write<'a> {
    files: &'a Files,
    base: &'a str,
    saved: &'a HashMap<String, Attached>,
    titles: &'a HashMap<String, usize>,
    ids: &'a HashMap<&'a str, usize>,
    places: &'a [PathBuf],
    names: &'a Names,
    /// Where this note goes.
    place: &'a Path,
}

impl Write<'_> {
    fn target(&self, index: usize) -> String {
        self.names
            .target_for(self.place, &self.places[index], false, false)
    }
}

impl Surroundings for Write<'_> {
    fn file(&mut self, written: &str) -> Option<Attached> {
        let path = named_file(self.files, self.base, written)?;
        self.saved.get(&path).cloned()
    }

    fn titled(&self, title: &str) -> Option<String> {
        self.titles
            .get(&fold_title(title))
            .map(|index| self.target(*index))
    }

    fn identified(&self, id: &str) -> Option<String> {
        self.ids.get(id).map(|index| self.target(*index))
    }
}

#[cfg(test)]
mod tests;

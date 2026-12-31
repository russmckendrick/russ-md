//! Earlier versions of notes, kept on this Mac (the plan, section 3.25).
//!
//! A version is what a note held before it changed: a whole copy, gzipped, in a file of
//! its own under `History` beside the settings. Nothing is ever written into the notes
//! folder. The app and the MCP server can both keep versions at once: each version is a
//! new file with a name of its own, and what is known about it is one line added to
//! `versions.jsonl` with a single write.
//!
//! What writes a note says who is writing with [`writing`], and everything in `core` that
//! saves, moves or deletes a note tells the history from there. So a new way of changing
//! a note needs no code of its own to have its versions kept, and a caller that keeps
//! none, such as a test, is as it was.
//!
//! A version that cannot be kept never stops a save. What went wrong is held until
//! [`History::trouble`] is asked for it.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;

use crate::activity::Change;
use crate::dates::{self, Clock};
use crate::{Error, Result, lang, library, text};

/// The folder in the app's own folder that holds it all.
const FOLDER: &str = "History";
/// The folder in a Trash entry that holds the history of what was deleted.
const IN_TRASH: &str = "history";
const NOTE: &str = "note.json";
const VERSIONS: &str = "versions.jsonl";
const ENDING: &str = ".md.gz";

/// While the user goes on changing a note, a version is kept this often at the most.
const APART: i64 = 5 * 60 * 1000;
/// A change found by reading the folder again may have been made, and its version kept, by
/// the MCP server. How far back to look for it.
const JUST_KEPT: i64 = 60 * 1000;
const DAY: i64 = 24 * 60 * 60 * 1000;
/// Every version is kept for this long, and after it the last one of each day.
const ALL_FOR: i64 = 7 * DAY;

/// Who changed the note after a version was kept, or how.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "by", rename_all = "snake_case")]
pub enum By {
    /// The user: typing, a todo, a capture, a new title.
    You,
    /// The user put an earlier version back.
    Restore,
    /// The user took their own side of a conflict.
    Mine,
    /// The user renamed or removed a tag.
    Tag,
    /// Links were brought up to date after a note was moved or renamed, or were made of the
    /// places that name a note.
    Links,
    /// Something other than the app and its MCP server.
    Outside,
    Assistant {
        name: String,
        change: Change,
    },
}

/// A version of a note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    /// The name of its file, which picks it out.
    pub id: String,
    /// When the change after it was made, in milliseconds since the start of 1970.
    pub at: i64,
    /// Who made that change. `None` when the user left the note and nothing the app knows
    /// of has changed it since.
    pub by: Option<By>,
    kept: i64,
    hash: String,
}

/// A line of `versions.jsonl`. A second line for a file takes the place of the first.
#[derive(Debug, Serialize, Deserialize)]
struct Line {
    file: String,
    at: i64,
    #[serde(flatten, default, skip_serializing_if = "Option::is_none")]
    by: Option<By>,
}

/// Which note a folder of versions is for, in words.
#[derive(Debug, Serialize, Deserialize)]
struct Whose {
    folder: PathBuf,
    note: PathBuf,
}

/// The history of the notes in one notes folder.
#[derive(Clone, Debug)]
pub struct History {
    dir: PathBuf,
    root: PathBuf,
    /// The notes folder as the paths that are written name it, when a link has been
    /// followed to reach it.
    reached: PathBuf,
    on: bool,
    clock: Clock,
    shared: Arc<Shared>,
}

#[derive(Debug, Default)]
struct Shared {
    /// The hash of what each note held when it was last seen or written here, so that the
    /// app's own writes are not taken for someone else's.
    known: Mutex<HashMap<PathBuf, String>>,
    trouble: Mutex<Option<Error>>,
}

fn hold<T>(it: &Mutex<T>) -> MutexGuard<'_, T> {
    it.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn hex(bytes: &[u8], length: usize) -> String {
    let digest = Sha256::digest(bytes);
    let mut out: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    out.truncate(length);
    out
}

fn hash(contents: &str) -> String {
    hex(contents.as_bytes(), 16)
}

/// The time a version was kept and its hash, from the name of its file.
fn parts(id: &str) -> Option<(i64, &str)> {
    let (kept, hash) = id.strip_suffix(ENDING)?.split_once('-')?;
    let plain = !hash.is_empty() && hash.bytes().all(|byte| byte.is_ascii_hexdigit());
    Some((kept.parse().ok().filter(|_| plain)?, hash))
}

fn no_version(path: &Path) -> Error {
    Error::io(
        lang::doing::to_read(),
        path,
        std::io::Error::new(
            ErrorKind::NotFound,
            lang::history::there_is_no_such_version(),
        ),
    )
}

impl History {
    /// The history of the notes in `root`, for the app that keeps its state in `data_dir`.
    pub fn new(data_dir: &Path, root: &Path) -> History {
        let place = hex(root.to_string_lossy().as_bytes(), 32);
        History {
            dir: data_dir.join(FOLDER).join(place),
            root: root.to_path_buf(),
            reached: root.to_path_buf(),
            on: true,
            clock: Clock::default(),
            shared: Arc::default(),
        }
    }

    /// Whether versions are kept. What has been kept goes on following its notes.
    pub fn keeping(mut self, on: bool) -> History {
        self.on = on;
        self
    }

    /// The same notes folder, by the path that what is written there is written under.
    pub fn reached_at(mut self, root: &Path) -> History {
        self.reached = root.to_path_buf();
        self
    }

    pub fn with_clock(mut self, clock: Clock) -> History {
        self.clock = clock;
        self
    }

    fn now(&self) -> i64 {
        // The clock gives whole seconds; versions kept in one second still need an order.
        let since = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        self.clock.seconds() * 1000 + i64::from(since.subsec_millis())
    }

    fn note_dir(&self, rel: &Path) -> PathBuf {
        let name: String = rel.to_string_lossy().nfc().collect();
        self.dir.join(hex(name.as_bytes(), 32))
    }

    fn rel(&self, path: &Path) -> Option<PathBuf> {
        path.strip_prefix(&self.root)
            .or_else(|_| path.strip_prefix(&self.reached))
            .ok()
            .map(Path::to_path_buf)
    }

    fn went_wrong(&self, error: Error) {
        eprintln!("russmd: a note's history: {error}");
        hold(&self.shared.trouble).get_or_insert(error);
    }

    /// What has gone wrong since this was last asked, if anything has.
    pub fn trouble(&self) -> Option<Error> {
        hold(&self.shared.trouble).take()
    }

    // ----- Reading -----------------------------------------------------------------------

    /// The versions of the note at `rel`, the latest first.
    pub fn versions(&self, rel: &Path) -> Result<Vec<Version>> {
        versions_in(&self.note_dir(rel))
    }

    /// What the note at `rel` held in the version `id`, as its file held it.
    pub fn read(&self, rel: &Path, id: &str) -> Result<String> {
        let path = self.note_dir(rel).join(id);
        if parts(id).is_none() || id.contains('/') {
            return Err(no_version(&path));
        }
        let file = fs::File::open(&path)
            .map_err(|error| Error::io(lang::doing::to_read(), &path, error))?;
        let mut contents = String::new();
        GzDecoder::new(file)
            .read_to_string(&mut contents)
            .map_err(|error| Error::io(lang::doing::to_read(), &path, error))?;
        Ok(contents)
    }

    /// How many bytes the versions take on the disk.
    pub fn size(&self) -> u64 {
        folders_in(&self.dir)
            .iter()
            .flat_map(|dir| fs::read_dir(dir).into_iter().flatten().flatten())
            .filter_map(|item| item.metadata().ok())
            .filter(|found| found.is_file())
            .map(|found| found.len())
            .sum()
    }

    // ----- Keeping -----------------------------------------------------------------------

    /// Keeps `contents`, which the note at `rel` holds and `by` is about to change.
    /// `None` is the user leaving the note.
    pub fn keep(&self, rel: &Path, contents: &str, by: Option<By>) -> Result<()> {
        self.keep_at(rel, contents, by, self.now(), true)
    }

    fn keep_at(
        &self,
        rel: &Path,
        contents: &str,
        by: Option<By>,
        now: i64,
        sync: bool,
    ) -> Result<()> {
        if !self.on || contents.trim().is_empty() {
            return Ok(());
        }
        let versions = self.versions(rel)?;
        let hash = hash(contents);
        if let Some(newest) = versions.first() {
            // The user is still at it. A change by anyone else is never run together with
            // the user's, or it would be shown as theirs.
            if by == Some(By::You)
                && newest.by == Some(By::You)
                && (0..APART).contains(&(now - newest.at))
            {
                return Ok(());
            }
            if newest.hash == hash {
                if newest.by.is_none() && by.is_some() {
                    self.add_line(&self.note_dir(rel), &newest.id, now, by)?;
                }
                return Ok(());
            }
        }
        if by == Some(By::Outside)
            && versions
                .iter()
                .any(|version| version.hash == hash && now - version.kept < JUST_KEPT)
        {
            return Ok(());
        }
        let dir = self.note_dir(rel);
        fs::create_dir_all(&dir)
            .map_err(|error| Error::io(lang::doing::to_create(), &dir, error))?;
        // Written again too if it cannot be read, as after the Mac has lost power.
        if whose(&dir).is_none() {
            self.name_dir(&dir, rel, sync)?;
        }
        // Never before the newest, so that a clock put back does not change the order.
        let kept = versions
            .first()
            .map_or(now, |newest| now.max(newest.kept + 1));
        let id = format!("{kept}-{hash}{ENDING}");
        write_version(&dir.join(&id), contents, sync)?;
        self.add_line(&dir, &id, now, by)
    }

    fn name_dir(&self, dir: &Path, rel: &Path, sync: bool) -> Result<()> {
        let path = dir.join(NOTE);
        let whose = Whose {
            folder: self.root.clone(),
            note: rel.to_path_buf(),
        };
        let text = serde_json::to_string_pretty(&whose).map_err(|error| Error::Format {
            what: lang::history::the_name_of_a_notes_history(),
            path: path.clone(),
            detail: error.to_string(),
        })?;
        write_whole(&path, text.as_bytes(), sync)
    }

    fn add_line(&self, dir: &Path, id: &str, at: i64, by: Option<By>) -> Result<()> {
        add_lines(
            dir,
            &[Line {
                file: id.to_owned(),
                at,
                by,
            }],
        )
    }

    /// The note at `rel` was found to hold `now` where it held `was`, and may have been
    /// changed by something else: keeps `was` if so. `modified` is when. `latest` says
    /// that `was` is the last the app knew of the note, as the open note's text is and
    /// the index's may not be.
    pub fn found_changed(
        &self,
        rel: &Path,
        was: &str,
        now: &str,
        modified: SystemTime,
        latest: bool,
    ) {
        let (was_hash, now_hash) = (hash(was), hash(now));
        if was_hash == now_hash {
            return;
        }
        let known = hold(&self.shared.known).insert(rel.to_path_buf(), now_hash.clone());
        // The app wrote what is there now, or wrote something after `was` was read.
        if known.is_some_and(|known| known == now_hash || (known != was_hash && !latest)) {
            return;
        }
        let at = modified
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|since| i64::try_from(since.as_millis()).ok())
            .map_or_else(|| self.now(), |at| at.min(self.now()));
        if let Err(error) = self.keep_at(rel, was, Some(By::Outside), at, false) {
            self.went_wrong(error);
        }
    }

    // ----- Following ---------------------------------------------------------------------

    /// The versions in `from` are of the note at `to` now. If that has a history already,
    /// the two are put together.
    fn shift(&self, from: &Path, to: &Path) -> Result<()> {
        let dir = self.note_dir(to);
        if from == dir || !from.is_dir() {
            return Ok(());
        }
        if !dir.exists() {
            fs::create_dir_all(&self.dir)
                .map_err(|error| Error::io(lang::doing::to_create(), &self.dir, error))?;
            fs::rename(from, &dir)
                .map_err(|error| Error::io(lang::doing::to_move(), from, error))?;
            return self.name_dir(&dir, to, true);
        }
        let lines = lines_in(from)?;
        for version in versions_in(from)? {
            let (old, new) = (from.join(&version.id), dir.join(&version.id));
            fs::rename(&old, &new)
                .map_err(|error| Error::io(lang::doing::to_move(), &old, error))?;
        }
        add_lines(&dir, &lines)?;
        fs::remove_dir_all(from).map_err(|error| Error::io(lang::doing::to_delete(), from, error))
    }

    /// The note or folder that was at `from` is at `to`, both paths on the disk.
    fn follow(&self, from: &Path, to: &Path) {
        let (Some(from), Some(to_rel)) = (self.rel(from), self.rel(to)) else {
            return;
        };
        if !self.dir.exists() {
            return;
        }
        for inside in notes_at(to) {
            let (old, new) = (joined(&from, &inside), joined(&to_rel, &inside));
            hold(&self.shared.known).remove(&old);
            if let Err(error) = self.shift(&self.note_dir(&old), &new) {
                self.went_wrong(error);
            }
        }
    }

    /// The note or folder that was at `from` is in the Trash entry `entry`, at `now`.
    fn trash(&self, from: &Path, now: &Path, entry: &Path) {
        let Some(from) = self.rel(from) else {
            return;
        };
        for inside in notes_at(now) {
            let dir = self.note_dir(&joined(&from, &inside));
            let Some(name) = dir.file_name().filter(|_| dir.is_dir()) else {
                continue;
            };
            let into = entry.join(IN_TRASH);
            let moved = fs::create_dir_all(&into).and_then(|()| fs::rename(&dir, into.join(name)));
            if let Err(error) = moved {
                self.went_wrong(Error::io(lang::doing::to_move_to_the_trash(), &dir, error));
            }
        }
    }

    /// What was at `was` in the notes folder is back from the Trash entry `entry`, at `to`.
    fn put_back(&self, entry: &Path, was: &Path, to: &Path) {
        let Some(to) = self.rel(to) else {
            return;
        };
        for dir in folders_in(&entry.join(IN_TRASH)) {
            let Some(whose) = whose(&dir) else {
                continue;
            };
            let Ok(inside) = whose.note.strip_prefix(was) else {
                continue;
            };
            if let Err(error) = self.shift(&dir, &joined(&to, inside)) {
                self.went_wrong(error);
            }
        }
    }

    // ----- Clearing ----------------------------------------------------------------------

    /// Deletes every version of the note at `rel`.
    pub fn clear_note(&self, rel: &Path) -> Result<()> {
        remove(&self.note_dir(rel))
    }

    /// Deletes every version of every note in this notes folder, and those that went with
    /// the entries of the app's Trash in the folders `trashed`.
    pub fn clear(&self, trashed: &[PathBuf]) -> Result<()> {
        remove(&self.dir)?;
        for entry in trashed {
            remove(&entry.join(IN_TRASH))?;
        }
        Ok(())
    }

    /// Deletes what is old enough to go: past a week, all but the last version of each
    /// day, and past `days`, if it is given, every version.
    pub fn thin(&self, days: Option<u32>) -> Result<()> {
        self.thin_at(days, self.now())
    }

    fn thin_at(&self, days: Option<u32>, now: i64) -> Result<()> {
        for dir in folders_in(&self.dir) {
            let versions = versions_in(&dir)?;
            let mut last_day = None;
            let mut going = Vec::new();
            for version in &versions {
                let age = now - version.kept;
                let day = day_of(version.kept);
                let too_old = days.is_some_and(|days| age > i64::from(days) * DAY);
                // The latest come first, so the first met of a day is its last.
                if too_old || (age > ALL_FOR && day.is_some() && day == last_day) {
                    going.push(version);
                }
                last_day = day;
            }
            if going.is_empty() {
                continue;
            }
            if going.len() == versions.len() {
                remove(&dir)?;
                continue;
            }
            for version in &going {
                let path = dir.join(&version.id);
                fs::remove_file(&path)
                    .map_err(|error| Error::io(lang::doing::to_delete(), &path, error))?;
            }
            let mut lines = lines_in(&dir)?;
            lines.retain(|line| !going.iter().any(|version| version.id == line.file));
            crate::fs::write_atomic(&dir.join(VERSIONS), written(&dir, &lines)?.as_bytes())?;
        }
        Ok(())
    }
}

fn day_of(at: i64) -> Option<dates::Date> {
    let since = Duration::from_millis(u64::try_from(at).ok()?);
    dates::local(UNIX_EPOCH.checked_add(since)?).map(|when| when.date)
}

fn joined(base: &Path, inside: &Path) -> PathBuf {
    if inside.as_os_str().is_empty() {
        base.to_path_buf()
    } else {
        base.join(inside)
    }
}

fn remove(dir: &Path) -> Result<()> {
    match fs::remove_dir_all(dir) {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            Err(Error::io(lang::doing::to_delete(), dir, error))
        }
        _ => Ok(()),
    }
}

fn folders_in(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|item| item.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|item| item.path())
        .collect()
}

/// The notes in the folder at `path`, as paths inside it; for a note, an empty path.
fn notes_at(path: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, inside: &Path, notes: &mut Vec<PathBuf>) {
        for item in fs::read_dir(dir).into_iter().flatten().flatten() {
            let rel = inside.join(item.file_name());
            match item.file_type() {
                Ok(kind) if kind.is_dir() => walk(&item.path(), &rel, notes),
                Ok(kind)
                    if kind.is_file()
                        && library::is_note_name(&item.file_name().to_string_lossy()) =>
                {
                    notes.push(rel);
                }
                _ => {}
            }
        }
    }
    if !path.is_dir() {
        return vec![PathBuf::new()];
    }
    let mut notes = Vec::new();
    walk(path, Path::new(""), &mut notes);
    notes
}

fn whose(dir: &Path) -> Option<Whose> {
    serde_json::from_str(&fs::read_to_string(dir.join(NOTE)).ok()?).ok()
}

/// The lines of a note's `versions.jsonl`. One that cannot be read is left out.
fn lines_in(dir: &Path) -> Result<Vec<Line>> {
    let path = dir.join(VERSIONS);
    match fs::read_to_string(&path) {
        Ok(text) => Ok(text
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(Error::io(lang::doing::to_read(), &path, error)),
    }
}

fn written(dir: &Path, lines: &[Line]) -> Result<String> {
    let mut text = String::new();
    for line in lines {
        text += &serde_json::to_string(line).map_err(|error| Error::Format {
            what: lang::history::a_line_of_a_notes_history(),
            path: dir.join(VERSIONS),
            detail: error.to_string(),
        })?;
        text.push('\n');
    }
    Ok(text)
}

fn add_lines(dir: &Path, lines: &[Line]) -> Result<()> {
    let path = dir.join(VERSIONS);
    let text = written(dir, lines)?;
    // One write, so that lines from two programs never run into each other.
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .and_then(|mut list| list.write_all(text.as_bytes()))
        .map_err(|error| Error::io(lang::doing::to_add_to(), &path, error))
}

/// The versions in a note's folder, the latest first. The files say which there are: a
/// line with no file is one that was cleared, and a file with no line is still listed.
fn versions_in(dir: &Path) -> Result<Vec<Version>> {
    let listing = match fs::read_dir(dir) {
        Ok(listing) => listing,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(Error::io(lang::doing::to_list(), dir, error)),
    };
    let mut lines: HashMap<String, Line> = HashMap::new();
    for line in lines_in(dir)? {
        lines.insert(line.file.clone(), line);
    }
    let mut versions: Vec<Version> = listing
        .flatten()
        .filter_map(|item| {
            let id = item.file_name().to_str()?.to_owned();
            let (kept, hash) = parts(&id)?;
            let hash = hash.to_owned();
            let line = lines.remove(&id);
            Some(Version {
                at: line.as_ref().map_or(kept, |line| line.at),
                by: line.and_then(|line| line.by),
                id,
                kept,
                hash,
            })
        })
        .collect();
    versions.sort_by(|one, other| {
        other
            .kept
            .cmp(&one.kept)
            .then_with(|| other.id.cmp(&one.id))
    });
    Ok(versions)
}

fn write_version(path: &Path, contents: &str, sync: bool) -> Result<()> {
    let failed = |error| Error::io(lang::doing::to_keep_an_earlier_version_in(), path, error);
    let mut packed = GzEncoder::new(Vec::new(), Compression::default());
    packed.write_all(contents.as_bytes()).map_err(failed)?;
    let packed = packed.finish().map_err(failed)?;
    write_whole(path, &packed, sync)
}

/// Writes a file of the history. Without `sync` the disk is not waited for.
fn write_whole(path: &Path, contents: &[u8], sync: bool) -> Result<()> {
    if sync {
        return crate::fs::write_atomic(path, contents);
    }
    // Many at once, after a sync. The rename still means a file is whole or not there.
    let part = path.with_extension("part");
    fs::write(&part, contents)
        .and_then(|()| fs::rename(&part, path))
        .map_err(|error| {
            let _ = fs::remove_file(&part);
            Error::io(lang::doing::to_keep_an_earlier_version_in(), path, error)
        })
}

/// Whether two versions of a note say the same, whatever their line endings.
pub fn same_text(one: &str, other: &str) -> bool {
    one == other || text::decode(one).0 == text::decode(other).0
}

// ----- Who is writing --------------------------------------------------------------------

thread_local! {
    static WRITING: RefCell<Option<(History, By)>> = const { RefCell::new(None) };
}

/// Does `job`, whose changes to notes are made by `by` and go into `history`.
pub fn writing<T>(history: &History, by: By, job: impl FnOnce() -> T) -> T {
    /// Puts back what was there before, even if the job panics.
    struct Before(Option<(History, By)>);
    impl Drop for Before {
        fn drop(&mut self) {
            WRITING.with(|writing| *writing.borrow_mut() = self.0.take());
        }
    }
    let _before = Before(WRITING.with(|writing| writing.replace(Some((history.clone(), by)))));
    job()
}

/// The same, for a part of a job whose changes are made `by` another than the rest.
pub(crate) fn writing_by<T>(by: By, job: impl FnOnce() -> T) -> T {
    let history = WRITING.with(|writing| Some(writing.borrow().as_ref()?.0.clone()));
    match history {
        Some(history) => writing(&history, by, job),
        None => job(),
    }
}

fn with_writer(told: impl FnOnce(&History, &By)) {
    // Copied out, so that nothing is borrowed while the disk is used.
    if let Some((history, by)) = WRITING.with(|writing| writing.borrow().clone()) {
        told(&history, &by);
    }
}

/// The note at `path`, which holds `was`, is about to be written over with `now`.
pub(crate) fn before_write(path: &Path, was: &str, now: &str) {
    if was == now {
        return;
    }
    with_writer(|history, by| {
        let Some(rel) = history.rel(path) else {
            return;
        };
        hold(&history.shared.known).insert(rel.clone(), hash(now));
        if let Err(error) = history.keep(&rel, was, Some(by.clone())) {
            history.went_wrong(error);
        }
    });
}

/// The note or folder at `from` has been moved to `to`.
pub(crate) fn moved(from: &Path, to: &Path) {
    with_writer(|history, _| history.follow(from, to));
}

/// The note or folder at `from` has been moved to `now`, in the Trash entry `entry`.
pub(crate) fn trashed(from: &Path, now: &Path, entry: &Path) {
    with_writer(|history, _| history.trash(from, now, entry));
}

/// What was at `was` in the notes folder has been put back at `to` from `entry`.
pub(crate) fn untrashed(entry: &Path, was: &Path, to: &Path) {
    with_writer(|history, _| history.put_back(entry, was, to));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deleted::Trash;
    use crate::vault::{self, Saved};

    type Test = std::result::Result<(), Box<dyn std::error::Error>>;

    const MINUTE: i64 = 60 * 1000;

    struct Sample {
        _dir: tempfile::TempDir,
        data: PathBuf,
        root: PathBuf,
        history: History,
    }

    fn sample() -> std::result::Result<Sample, Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let (data, root) = (dir.path().join("data"), dir.path().join("notes"));
        fs::create_dir_all(root.join("Work"))?;
        Ok(Sample {
            history: History::new(&data, &root),
            _dir: dir,
            data,
            root,
        })
    }

    fn note() -> &'static Path {
        Path::new("Work/Plan.md")
    }

    impl Sample {
        fn texts(&self, rel: &Path) -> Result<Vec<String>> {
            self.history
                .versions(rel)?
                .iter()
                .map(|version| self.history.read(rel, &version.id))
                .collect()
        }

        fn save(&self, by: By, was: &str, now: &str) -> Result<Saved> {
            writing(&self.history, by, || {
                vault::save_note(&self.root.join(note()), now, Some(was))
            })
        }
    }

    fn claude() -> By {
        By::Assistant {
            name: "Claude".to_owned(),
            change: Change::Replaced,
        }
    }

    #[test]
    fn typing_keeps_a_version_every_five_minutes() -> Test {
        let it = sample()?;
        let you = || Some(By::You);
        let start = 1_766_000_000_000;
        it.history.keep_at(note(), "one", you(), start, true)?;
        it.history
            .keep_at(note(), "two", you(), start + MINUTE, true)?;
        it.history
            .keep_at(note(), "three", you(), start + 4 * MINUTE, true)?;
        assert_eq!(it.texts(note())?, ["one"]);
        it.history
            .keep_at(note(), "four", you(), start + 5 * MINUTE, true)?;
        assert_eq!(it.texts(note())?, ["four", "one"]);
        Ok(())
    }

    #[test]
    fn an_assistants_change_is_never_run_together_with_the_users() -> Test {
        let it = sample()?;
        fs::write(it.root.join(note()), "one\n")?;
        it.save(By::You, "one\n", "two\n")?;
        it.save(claude(), "two\n", "three\n")?;
        it.save(By::You, "three\n", "four\n")?;
        it.save(By::You, "four\n", "five\n")?;
        assert_eq!(it.texts(note())?, ["three\n", "two\n", "one\n"]);
        let by: Vec<_> = it
            .history
            .versions(note())?
            .into_iter()
            .map(|version| version.by)
            .collect();
        assert_eq!(by, [Some(By::You), Some(claude()), Some(By::You)]);
        Ok(())
    }

    #[test]
    fn the_same_text_twice_is_one_version_and_nothing_written_is_none() -> Test {
        let it = sample()?;
        it.history.keep(note(), "one", Some(claude()))?;
        it.history.keep(note(), "one", Some(By::Restore))?;
        it.history.keep(note(), " \n", Some(By::Restore))?;
        assert_eq!(it.texts(note())?, ["one"]);
        fs::write(it.root.join(note()), "two")?;
        it.save(claude(), "two", "two")?;
        // Not written over, because the file held something else.
        assert!(matches!(
            it.save(claude(), "not this", "three")?,
            Saved::Changed { .. }
        ));
        assert_eq!(it.texts(note())?, ["one"]);
        Ok(())
    }

    #[test]
    fn leaving_a_note_keeps_it_and_the_next_change_takes_that_version() -> Test {
        let it = sample()?;
        let start = 1_766_000_000_000;
        it.history.keep_at(note(), "left", None, start, true)?;
        assert_eq!(it.history.versions(note())?[0].by, None);
        let later = start + 60 * MINUTE;
        it.history
            .keep_at(note(), "left", Some(By::You), later, true)?;
        let versions = it.history.versions(note())?;
        assert_eq!(versions.len(), 1);
        assert_eq!(versions[0].by, Some(By::You));
        assert_eq!(versions[0].at, later);
        Ok(())
    }

    #[test]
    fn a_version_is_the_file_byte_for_byte() -> Test {
        let it = sample()?;
        let whole = "\u{feff}---\r\ntags: [a]\r\n---\r\n# Café\r\n\r\nNo last line break";
        it.history.keep(note(), whole, Some(By::You))?;
        assert_eq!(it.texts(note())?, [whole]);
        assert!(it.history.read(note(), "../note.json").is_err());
        assert!(it.history.size() > 0);
        Ok(())
    }

    #[test]
    fn a_history_that_has_lost_its_name_is_named_again() -> Test {
        let it = sample()?;
        it.history.keep(note(), "one", Some(By::You))?;
        let dir = it.history.note_dir(note());
        fs::write(dir.join(NOTE), "")?;
        it.history
            .found_changed(note(), "two", "three", SystemTime::now(), true);
        assert_eq!(it.texts(note())?, ["two", "one"]);
        assert!(whose(&dir).is_some_and(|whose| whose.note == note()));
        Ok(())
    }

    #[test]
    fn a_change_from_outside_is_kept_and_the_apps_own_is_not() -> Test {
        let it = sample()?;
        fs::write(it.root.join(note()), "one\n")?;
        let now = SystemTime::now();
        it.save(By::You, "one\n", "two\n")?;
        it.save(By::You, "two\n", "three\n")?;
        // The folder is read again: it had "one" and has "three", both saves being ours.
        it.history
            .found_changed(note(), "one\n", "three\n", now, false);
        assert_eq!(it.texts(note())?, ["one\n"]);
        // Then two changes that are not.
        it.history
            .found_changed(note(), "three\n", "four\n", now, false);
        it.history
            .found_changed(note(), "four\n", "five\n", now, true);
        assert_eq!(it.texts(note())?, ["four\n", "three\n", "one\n"]);
        assert_eq!(it.history.versions(note())?[0].by, Some(By::Outside));
        Ok(())
    }

    #[test]
    fn two_programs_can_keep_versions_at_once() -> Test {
        let it = sample()?;
        // The server kept both before the app read the folder again.
        let server = History::new(&it.data, &it.root);
        server.keep(note(), "one", Some(claude()))?;
        server.keep(note(), "two", Some(claude()))?;
        it.history
            .found_changed(note(), "one", "three", SystemTime::now(), false);
        assert_eq!(it.texts(note())?, ["two", "one"]);

        let threads: Vec<_> = (0..4)
            .map(|thread| {
                let history = History::new(&it.data, &it.root);
                std::thread::spawn(move || {
                    (0..25).try_for_each(|turn| {
                        history.keep(note(), &format!("{thread} {turn}"), Some(claude()))
                    })
                })
            })
            .collect();
        for thread in threads {
            thread.join().map_err(|_| "a thread panicked")??;
        }
        let versions = it.history.versions(note())?;
        assert_eq!(versions.len(), 102);
        assert!(versions.iter().all(|version| version.by == Some(claude())));
        Ok(())
    }

    #[test]
    fn a_history_follows_a_rename_and_joins_one_that_is_there() -> Test {
        let it = sample()?;
        let new = Path::new("Work/Kickoff.md");
        fs::write(it.root.join(note()), "# Plan\n")?;
        it.history.keep_at(new, "old", Some(By::You), 1, true)?;
        it.history.keep_at(note(), "mid", Some(claude()), 2, true)?;
        let now = writing(&it.history, By::You, || {
            vault::rename_for_title(&it.root, note(), "Kickoff")
        })?;
        assert_eq!(now.as_deref(), Some(new));
        assert!(it.texts(note())?.is_empty());
        assert_eq!(it.texts(new)?, ["mid", "old"]);
        assert_eq!(it.history.versions(new)?[0].by, Some(claude()));
        Ok(())
    }

    #[test]
    fn a_history_follows_a_folder() -> Test {
        let it = sample()?;
        fs::create_dir_all(it.root.join("Work/Deep"))?;
        fs::write(it.root.join("Work/Deep/Note.md"), "x")?;
        it.history
            .keep(Path::new("Work/Deep/Note.md"), "was", Some(By::You))?;
        writing(&it.history, By::You, || {
            vault::rename_folder(&it.root, Path::new("Work"), "Jobs")
        })?;
        assert_eq!(it.texts(Path::new("Jobs/Deep/Note.md"))?, ["was"]);
        Ok(())
    }

    #[test]
    fn a_history_goes_to_the_trash_and_comes_back() -> Test {
        let it = sample()?;
        let bin = Trash::new(&it.data);
        for folder in [false, true] {
            fs::create_dir_all(it.root.join("Work"))?;
            fs::write(it.root.join(note()), "now")?;
            it.history.keep(note(), "was", Some(By::You))?;
            let rel = if folder { Path::new("Work") } else { note() };
            let gone = writing(&it.history, By::You, || {
                bin.discard(&it.root, rel, &[], SystemTime::now())
            })?;
            assert!(it.texts(note())?.is_empty());
            let id = gone.id.ok_or("it is not in the Trash")?;
            // Something else has taken its place.
            let taken = it.root.join(rel);
            if folder {
                fs::create_dir_all(&taken)?;
            } else {
                fs::write(&taken, "new")?;
            }
            let back = writing(&it.history, By::You, || bin.put_back(&it.root, &id))?;
            assert!(back.problems.is_empty());
            assert_ne!(back.rel, rel);
            let at = if folder {
                back.rel.join("Plan.md")
            } else {
                back.rel.clone()
            };
            assert_eq!(it.texts(&at)?, ["was"]);
            assert!(!bin.dir().join(&id).exists());
        }
        Ok(())
    }

    #[test]
    fn old_versions_go_by_the_day_and_then_altogether() -> Test {
        let it = sample()?;
        // A few days after the clocks went back in Britain. The three versions of a day
        // are an hour apart from ten in the morning here, or as near as the time zone
        // this runs in allows without their crossing midnight.
        let noon = jiff::civil::date(2026, 10, 30)
            .at(10, 0, 0, 0)
            .to_zoned_datetime(jiff::tz::TimeZone::system())?;
        let now = noon.timestamp().as_millisecond();
        let dir = it.history.note_dir(note());
        fs::create_dir_all(&dir)?;
        for days in [0, 3, 6, 10, 40, 400] {
            for hour in 0..3 {
                let at = now - days * DAY + hour * 60 * MINUTE;
                let text = format!("{days} {hour}");
                let id = format!("{at}-{}{ENDING}", hash(&text));
                write_version(&dir.join(id), &text, false)?;
            }
        }
        it.history.thin_at(Some(365), now)?;
        let left = it.texts(note())?;
        assert_eq!(left.len(), 11);
        assert_eq!(left[9..], ["10 2", "40 2"]);
        it.history.thin_at(None, now + 500 * DAY)?;
        assert_eq!(it.texts(note())?, ["0 2", "3 2", "6 2", "10 2", "40 2"]);
        it.history.thin_at(Some(30), now + 500 * DAY)?;
        assert!(!dir.exists());
        Ok(())
    }

    #[test]
    fn clearing_and_turning_it_off() -> Test {
        let it = sample()?;
        let other = Path::new("Other.md");
        it.history.keep(note(), "a", Some(By::You))?;
        it.history.keep(other, "b", Some(By::You))?;
        it.history.clear_note(note())?;
        it.history.clear_note(note())?;
        assert!(it.texts(note())?.is_empty());
        assert_eq!(it.texts(other)?, ["b"]);
        it.history.clear(&[])?;
        assert!(it.texts(other)?.is_empty());
        let off = it.history.clone().keeping(false);
        off.keep(note(), "c", Some(By::You))?;
        assert!(it.texts(note())?.is_empty());
        Ok(())
    }

    #[test]
    fn a_version_that_cannot_be_kept_does_not_stop_the_save() -> Test {
        let it = sample()?;
        fs::write(it.root.join(note()), "one")?;
        // A file where the folder should be.
        fs::write(&it.data, "in the way")?;
        assert_eq!(it.save(By::You, "one", "two")?, Saved::Written);
        assert_eq!(fs::read_to_string(it.root.join(note()))?, "two");
        assert!(it.history.trouble().is_some());
        assert!(it.history.trouble().is_none());
        Ok(())
    }

    #[test]
    fn a_file_with_no_line_is_still_a_version() -> Test {
        let it = sample()?;
        it.history.keep(note(), "one", Some(By::You))?;
        fs::write(
            it.history.note_dir(note()).join(VERSIONS),
            "not json\n{\"file\":\"x\",\"at\":1,\"by\":\"something_newer\"}\n",
        )?;
        let versions = it.history.versions(note())?;
        assert_eq!(versions.len(), 1);
        assert_eq!(versions[0].by, None);
        Ok(())
    }
}

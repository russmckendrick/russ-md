//! What the PDFs and pictures in the notes say, so that a note can be found by it (the
//! plan, section 3.34).
//!
//! Three things are here. [`wanted`] is which files: those the notes show. A [`Reader`]
//! gets the text out of one; the one that does is [`system::System`], which has macOS do it,
//! on this Mac. A [`Store`] keeps what was read in the app's caches, never in the notes
//! folder, so that a file is read once and again only when it changes.
//!
//! Reading takes from a millisecond to a minute, so the three are apart: whoever calls
//! asks the store what there is [`Store::to_read`], has one file read off the main thread,
//! and gives the answer back to [`Store::keep`]. Between two files it can stop, or ask
//! again because a note has changed.
//!
//! The app is the only one that reads files and writes here. The command and the MCP server
//! may open a store and look.

use std::collections::{HashMap, HashSet};
use std::fs::{self, Metadata};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::attachment::{self, Shown};
use crate::index::Index;
use crate::{Error, Result, cloud, images, links};

#[cfg(target_os = "macos")]
pub mod system;

/// The folder in the app's caches that holds it all.
const FOLDER: &str = "File text";
const ENDING: &str = "json.gz";
/// Goes up when files should be read again, because they are read better than they were.
const FORMAT: u32 = 1;
/// The most text kept of one file, in bytes. A long book is about a megabyte.
const MOST_TEXT: usize = 4 * 1024 * 1024;
/// The most a kept file may unpack to. One that is larger was not written here.
const MOST_KEPT: u64 = 8 * MOST_TEXT as u64;

/// A sort of file that has text to be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Pdf,
    Picture,
}

/// The sort of file this is by its name, if its text is read at all. A drawing (SVG), an
/// icon, a video and any other file are not.
pub fn kind(rel: &Path) -> Option<Kind> {
    let name = rel.file_name()?.to_string_lossy();
    match attachment::shown(&name) {
        Shown::Pdf => Some(Kind::Pdf),
        Shown::Photo => Some(Kind::Picture),
        Shown::Image => match images::Kind::of_name(&name)? {
            images::Kind::Svg | images::Kind::Ico => None,
            _ => Some(Kind::Picture),
        },
        Shown::Video | Shown::Card => None,
    }
}

/// The files whose text is wanted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wanted {
    /// Paths inside the notes folder, each once, those of the newest note first.
    pub files: Vec<PathBuf>,
    /// Every note was read, so a file that is not among them is in no note.
    pub all: bool,
}

/// The files the notes show whose text can be read. The picture on the card of a web page
/// or a video is not the user's own and is left out, and so is what saved links show.
pub fn wanted(index: &Index) -> Wanted {
    let mut seen = HashSet::new();
    let mut files = Vec::new();
    for (rel, text) in index.texts() {
        for file in links::files_shown(text, rel) {
            if kind(&file).is_some() && seen.insert(file.clone()) {
                files.push(file);
            }
        }
    }
    Wanted {
        files,
        all: index.texts_but(|_| false).is_some(),
    }
}

/// What was found in a file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Found {
    /// What it says.
    Text(Text),
    /// It is a PDF that asks for a password.
    Locked,
    /// It is not what its name says, or is damaged.
    Damaged,
}

/// What a file says.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Text {
    /// The text of each page, in order; a picture has one. A page with nothing on it is
    /// here and empty, so that a page's place is its number.
    pub pages: Vec<String>,
    /// There was more than is kept.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cut: bool,
}

impl Text {
    /// Adds the next page, tidied. Answers whether there is room for another.
    pub fn push(&mut self, page: &str) -> bool {
        let page = tidy(page);
        let held: usize = self.pages.iter().map(String::len).sum();
        let room = MOST_TEXT.saturating_sub(held);
        if page.len() > room {
            self.pages
                .push(page[..page.floor_char_boundary(room)].to_owned());
            self.cut = true;
            return false;
        }
        self.pages.push(page);
        true
    }

    /// Whether it says nothing at all.
    pub fn is_empty(&self) -> bool {
        self.pages.iter().all(String::is_empty)
    }
}

/// The lines of a page that say something, without what cannot be seen, and with the
/// joined letters some typefaces have (`ﬁ`) as the letters they are, since nobody types
/// one in a search.
fn tidy(page: &str) -> String {
    let mut out = String::with_capacity(page.len());
    for line in page.split(['\n', '\r', '\u{c}', '\u{b}', '\u{2028}', '\u{2029}']) {
        let start = out.len();
        for word in line.split(|c: char| c.is_whitespace() || c.is_control()) {
            let from = out.len();
            if from > start {
                out.push(' ');
            }
            let before = out.len();
            for c in word.chars() {
                match c {
                    'ﬀ' => out.push_str("ff"),
                    'ﬁ' => out.push_str("fi"),
                    'ﬂ' => out.push_str("fl"),
                    'ﬃ' => out.push_str("ffi"),
                    'ﬄ' => out.push_str("ffl"),
                    'ﬅ' | 'ﬆ' => out.push_str("st"),
                    // A place a word may be broken, and marks that take no room.
                    '\u{ad}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{feff}' => {}
                    c => out.push(c),
                }
            }
            if out.len() == before {
                out.truncate(from);
            }
        }
        if out.len() > start {
            out.push('\n');
        }
    }
    out.truncate(out.trim_end().len());
    out
}

/// How reading a file ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Found(Found),
    /// It was told to stop before it was done.
    Stopped,
    /// It could not be read this time, and why. It may be another time.
    Failed(String),
}

/// What gets the text out of a file. It blocks, so it is called off the main thread.
pub trait Reader {
    /// Reads the file at `path`. `go_on` is asked between pages, and `false` stops it.
    fn read(&self, path: &Path, kind: Kind, go_on: &dyn Fn() -> bool) -> Answer;
}

/// What tells whether a file has changed: its size and when it was last written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Stamp {
    size: u64,
    /// Seconds and nanoseconds since the start of 1970.
    seconds: u64,
    nanos: u32,
}

impl Stamp {
    fn of(metadata: &Metadata) -> Self {
        let since = metadata
            .modified()
            .ok()
            .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
            .unwrap_or_default();
        Stamp {
            size: metadata.len(),
            seconds: since.as_secs(),
            nanos: since.subsec_nanos(),
        }
    }
}

/// A file to be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    /// Its path inside the notes folder.
    pub rel: PathBuf,
    pub path: PathBuf,
    pub kind: Kind,
    stamp: Stamp,
}

/// One kept file, as it is on the disk.
#[derive(Debug, Serialize, Deserialize)]
struct Kept {
    format: u32,
    file: PathBuf,
    stamp: Stamp,
    found: Found,
}

#[derive(Clone, Debug)]
struct Entry {
    stamp: Stamp,
    found: Arc<Found>,
}

/// The text of the files in one notes folder, in memory and in the app's caches.
#[derive(Clone, Debug)]
pub struct Store {
    dir: PathBuf,
    root: PathBuf,
    entries: HashMap<PathBuf, Entry>,
    /// Files that could not be read, as they were then. They are left alone until they
    /// change or the app is opened again, and nothing is written about them.
    failed: HashMap<PathBuf, Stamp>,
}

impl Store {
    /// Reads what is kept for the notes folder at `root`. `caches` is the app's folder for
    /// what it can make again. Nothing is written, and what cannot be understood is passed
    /// over: the file it was of is read again.
    pub fn open(caches: &Path, root: &Path) -> Self {
        let dir = caches
            .join(FOLDER)
            .join(hex(root.as_os_str().as_encoded_bytes()));
        let entries = fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|file| {
                let kept = load(&file.path())?;
                // It is where a file of that name is kept, and not moved here by hand.
                (place(&dir, &kept.file) == file.path()).then_some((
                    kept.file,
                    Entry {
                        stamp: kept.stamp,
                        found: Arc::new(kept.found),
                    },
                ))
            })
            .collect();
        Store {
            dir,
            root: root.to_path_buf(),
            entries,
            failed: HashMap::new(),
        }
    }

    /// What is known of the file at `rel` inside the notes folder. For one that has changed
    /// since, it is what it said before, until it is read again.
    pub fn found(&self, rel: &Path) -> Option<&Found> {
        self.entries.get(rel).map(|entry| entry.found.as_ref())
    }

    /// What the file at `rel` says, when it says anything.
    pub fn text(&self, rel: &Path) -> Option<&Text> {
        match self.found(rel)? {
            Found::Text(text) if !text.is_empty() => Some(text),
            _ => None,
        }
    }

    /// The files among those wanted that have not been read, or have changed since, in the
    /// same order. It looks at each on the disk, so it is called off the main thread.
    ///
    /// A file that is not there, that a sync service has not downloaded, or that a link
    /// leads to from outside the notes folder is not among them.
    pub fn to_read(&self, wanted: &Wanted) -> Vec<File> {
        let Ok(root) = fs::canonicalize(&self.root) else {
            return Vec::new();
        };
        wanted
            .files
            .iter()
            .filter_map(|rel| {
                let kind = kind(rel)?;
                let path = self.root.join(rel);
                let stamp = stamp(&path, &root, cloud::is_dataless)?;
                let known = self.entries.get(rel).map(|entry| entry.stamp);
                let failed = self.failed.get(rel).copied();
                (known != Some(stamp) && failed != Some(stamp)).then(|| File {
                    rel: rel.clone(),
                    path,
                    kind,
                    stamp,
                })
            })
            .collect()
    }

    /// Takes in what reading `file` came to, and keeps it on the disk. Nothing is taken in
    /// when it was stopped, nor when the file has changed since it was asked for: it is
    /// then still to be read.
    ///
    /// When it cannot be written the text is still known until the app quits.
    pub fn keep(&mut self, file: &File, answer: Answer) -> Result<()> {
        let now = fs::metadata(&file.path).ok().map(|now| Stamp::of(&now));
        if now != Some(file.stamp) {
            return Ok(());
        }
        let found = match answer {
            Answer::Stopped => return Ok(()),
            Answer::Failed(_) => {
                self.failed.insert(file.rel.clone(), file.stamp);
                return Ok(());
            }
            Answer::Found(found) => found,
        };
        self.failed.remove(&file.rel);
        let kept = Kept {
            format: FORMAT,
            file: file.rel.clone(),
            stamp: file.stamp,
            found,
        };
        let written = self.write(&kept);
        self.entries.insert(
            kept.file,
            Entry {
                stamp: kept.stamp,
                found: Arc::new(kept.found),
            },
        );
        written
    }

    fn write(&self, kept: &Kept) -> Result<()> {
        make_private(&self.dir)?;
        let path = place(&self.dir, &kept.file);
        let mut packed = GzEncoder::new(Vec::new(), Compression::default());
        serde_json::to_writer(&mut packed, kept)
            .map_err(std::io::Error::from)
            .and_then(|()| packed.flush())
            .and_then(|()| packed.finish())
            .map_err(|source| Error::io("write", &path, source))
            .and_then(|packed| crate::fs::write_atomic(&path, &packed))
    }

    /// Deletes what is kept of files that no note shows any more, or that are gone from the
    /// notes folder. What is there and cannot be understood goes too. When a note could not
    /// be read, or the notes folder is not there, nothing is deleted.
    pub fn forget_the_rest(&mut self, wanted: &Wanted) -> Result<()> {
        if !wanted.all || !self.root.is_dir() {
            return Ok(());
        }
        let files: HashSet<&Path> = wanted
            .files
            .iter()
            .filter(|rel| !is_gone(&self.root.join(rel)))
            .map(PathBuf::as_path)
            .collect();
        self.entries.retain(|rel, _| files.contains(rel.as_path()));
        self.failed.retain(|rel, _| files.contains(rel.as_path()));
        let places: HashSet<PathBuf> = files.iter().map(|rel| place(&self.dir, rel)).collect();
        let kept = match fs::read_dir(&self.dir) {
            Ok(kept) => kept,
            Err(source) if source.kind() == ErrorKind::NotFound => return Ok(()),
            Err(source) => return Err(Error::io("list", &self.dir, source)),
        };
        for file in kept {
            let path = file
                .map_err(|source| Error::io("list", &self.dir, source))?
                .path();
            if places.contains(&path) {
                continue;
            }
            match fs::remove_file(&path) {
                Err(source) if source.kind() != ErrorKind::NotFound => {
                    return Err(Error::io("delete", &path, source));
                }
                _ => {}
            }
        }
        Ok(())
    }
}

/// Whether there is certainly nothing at `path`, and not only something that cannot be
/// looked at.
fn is_gone(path: &Path) -> bool {
    matches!(fs::symlink_metadata(path), Err(source) if source.kind() == ErrorKind::NotFound)
}

/// Deletes everything that is kept, of every notes folder.
pub fn clear(caches: &Path) -> Result<()> {
    let dir = caches.join(FOLDER);
    match fs::remove_dir_all(&dir) {
        Err(source) if source.kind() != ErrorKind::NotFound => {
            Err(Error::io("delete", &dir, source))
        }
        _ => Ok(()),
    }
}

/// The size and time of the file at `path`, when it is one to be read: an ordinary file,
/// on this Mac, and inside the notes folder, `root`, once every link has been followed.
fn stamp(path: &Path, root: &Path, is_dataless: impl Fn(&Metadata) -> bool) -> Option<Stamp> {
    let metadata = fs::metadata(path).ok()?;
    if !metadata.is_file() || is_dataless(&metadata) {
        return None;
    }
    fs::canonicalize(path)
        .ok()?
        .starts_with(root)
        .then(|| Stamp::of(&metadata))
}

/// Where what `rel` says is kept.
fn place(dir: &Path, rel: &Path) -> PathBuf {
    let name = hex(rel.as_os_str().as_encoded_bytes());
    dir.join(format!("{name}.{ENDING}"))
}

fn load(path: &Path) -> Option<Kept> {
    if !path.to_str()?.ends_with(ENDING) {
        return None;
    }
    let packed = GzDecoder::new(fs::File::open(path).ok()?).take(MOST_KEPT);
    let kept: Kept = serde_json::from_reader(std::io::BufReader::new(packed)).ok()?;
    (kept.format == FORMAT).then_some(kept)
}

/// Makes the folder, so that no other account on the Mac can look in it.
fn make_private(dir: &Path) -> Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder
        .create(dir)
        .map_err(|source| Error::io("create the folder", dir, source))
}

fn hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest[..16]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
mod tests;

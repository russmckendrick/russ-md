//! What the user chose to import, as one list of files, whether it is a backup, a folder
//! or a single note, and however deep the zips go. Nothing is unpacked beside it: a file is read
//! from where it is when it is needed.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use unicode_normalization::UnicodeNormalization;
use zip::ZipArchive;

use crate::{Error, Result, lang};

/// The most files that are looked at, and the largest one that is read. Both are far past
/// any real backup; they stop a damaged or hostile one from taking all of the memory.
const MOST_FILES: usize = 1_000_000;
const LARGEST_FILE: u64 = 1 << 30;
/// The largest zip inside a zip, which goes to a temporary file and not into memory.
const LARGEST_ZIP: u64 = 32 << 30;
/// How far zips inside zips, and folders inside folders, are followed.
const DEEPEST_ZIP: usize = 3;
const DEEPEST_FOLDER: usize = 32;

/// Files that are zips of notes.
const ZIPS: [&str; 5] = ["bear2bk", "bearbk", "bearnote", "textpack", "zip"];

enum At {
    Disk(PathBuf),
    Zip { archive: usize, index: usize },
}

/// The files, by a path of names with `/` between them. The first name is the number of
/// the item chosen, so that two with the same name are kept apart.
#[derive(Default)]
pub(super) struct Files {
    entries: BTreeMap<String, At>,
    archives: Vec<ZipArchive<File>>,
    /// The paths as [`fold`] gives them, for an address that spells a name another way.
    folded: HashMap<String, String>,
    pub problems: Vec<String>,
    /// Markdown files that are attached to a note and are not notes.
    pub attached: HashSet<String>,
}

impl Files {
    pub(super) fn open(chosen: &[PathBuf]) -> Result<Self> {
        let mut files = Files::default();
        for (number, path) in chosen.iter().enumerate() {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let at = format!("{number}/{name}");
            let metadata = std::fs::metadata(path)
                .map_err(|error| Error::io(lang::doing::to_read(), path, error))?;
            if metadata.is_dir() {
                files.add_folder(path, &at, 0)?;
            } else if is_zip(&name) {
                let file = File::open(path)
                    .map_err(|error| Error::io(lang::doing::to_read(), path, error))?;
                files
                    .add_zip(file, &at, 0)
                    .map_err(|detail| Error::Format {
                        what: lang::importing::the_bear_backup(),
                        path: path.clone(),
                        detail,
                    })?;
            } else {
                files.insert(at, At::Disk(path.clone()));
            }
        }
        files.folded = files
            .entries
            .keys()
            .map(|path| (fold(path), path.clone()))
            .collect();
        Ok(files)
    }

    fn insert(&mut self, path: String, at: At) {
        if self.entries.len() < MOST_FILES {
            self.entries.insert(path, at);
        }
    }

    fn add_folder(&mut self, folder: &Path, at: &str, depth: usize) -> Result<()> {
        let entries = std::fs::read_dir(folder)
            .map_err(|error| Error::io(lang::doing::to_list(), folder, error))?;
        let attached = in_a_note(at) || folder.with_added_extension("md").is_file();
        for entry in entries {
            let entry = entry.map_err(|error| Error::io(lang::doing::to_list(), folder, error))?;
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            // A symbolic link is neither a file nor a folder here, and is not followed.
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if name.starts_with('.') {
                continue;
            }
            let inside = format!("{at}/{name}");
            if kind.is_dir() {
                if depth < DEEPEST_FOLDER
                    && let Err(error) = self.add_folder(&path, &inside, depth + 1)
                {
                    self.problems.push(error.to_string());
                }
            } else if kind.is_file() {
                if is_zip(&name) && !attached {
                    let opened = File::open(&path)
                        .map_err(|error| error.to_string())
                        .and_then(|file| self.add_zip(file, &inside, 0));
                    if let Err(detail) = opened {
                        self.problems
                            .push(lang::importing::was_not_read(&detail, &name));
                    }
                } else {
                    self.insert(inside, At::Disk(path));
                }
            }
        }
        Ok(())
    }

    fn add_zip(&mut self, file: File, at: &str, depth: usize) -> std::result::Result<(), String> {
        let archive = ZipArchive::new(file).map_err(|error| error.to_string())?;
        let number = self.archives.len();
        let names: Vec<Option<String>> = (0..archive.len())
            .map(|index| match archive.name_for_index(index) {
                Some(Ok(name)) => Some(name.replace('\\', "/")),
                _ => None,
            })
            .collect();
        let all: HashSet<String> = names.iter().flatten().cloned().collect();
        self.archives.push(archive);
        for (index, name) in names.into_iter().enumerate() {
            let Some(name) = name else {
                self.problems
                    .push(lang::importing::a_file_in_the_backup_has().into());
                continue;
            };
            // Nothing is ever written under a name from the zip as it stands, but one that
            // tries to climb out of it, or is hidden, is no part of a note either.
            if name.ends_with('/')
                || name
                    .split('/')
                    .any(|piece| piece.is_empty() || piece.starts_with('.') || piece == "__MACOSX")
            {
                continue;
            }
            let inside = format!("{at}/{name}");
            let folder = inside.rsplit_once('/').map_or("", |(folder, _)| folder);
            let attached = in_a_note(folder)
                || name
                    .rsplit_once('/')
                    .is_some_and(|(folder, _)| all.contains(&format!("{folder}.md")));
            if is_zip(&name) && !attached && depth < DEEPEST_ZIP {
                let opened = self
                    .unpack(number, index)
                    .and_then(|file| self.add_zip(file, &inside, depth + 1));
                if let Err(detail) = opened {
                    self.problems
                        .push(lang::importing::was_not_read(&detail, &name));
                }
            } else {
                self.insert(
                    inside,
                    At::Zip {
                        archive: number,
                        index,
                    },
                );
            }
        }
        Ok(())
    }

    /// A zip that is inside a zip, in a temporary file with no name, which the system
    /// removes when it is closed.
    fn unpack(&mut self, archive: usize, index: usize) -> std::result::Result<File, String> {
        let mut entry = self.archives[archive]
            .by_index(index)
            .map_err(|error| error.to_string())?;
        let mut file = tempfile::tempfile().map_err(|error| error.to_string())?;
        std::io::copy(&mut (&mut entry).take(LARGEST_ZIP), &mut file)
            .and_then(|_| file.seek(SeekFrom::Start(0)))
            .map_err(|error| error.to_string())?;
        Ok(file)
    }

    pub(super) fn has(&self, path: &str) -> bool {
        self.entries.contains_key(path)
    }

    pub(super) fn paths(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    /// The path of the file that `written` names from the folder `from`, if there is one.
    pub(super) fn find(&self, from: &str, written: &str) -> Option<String> {
        let mut pieces: Vec<&str> = from.split('/').collect();
        for piece in written.split('/') {
            match piece {
                "" | "." => {}
                ".." => {
                    pieces.pop()?;
                }
                piece => pieces.push(piece),
            }
        }
        let path = pieces.join("/");
        if self.entries.contains_key(&path) {
            return Some(path);
        }
        self.folded.get(&fold(&path)).cloned()
    }

    /// Where a file is on the disk, for one that is not in a zip.
    pub(super) fn on_disk(&self, path: &str) -> Option<&Path> {
        match self.entries.get(path)? {
            At::Disk(path) => Some(path),
            At::Zip { .. } => None,
        }
    }

    pub(super) fn read(&mut self, path: &str) -> std::result::Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        let read = |reader: &mut dyn Read, bytes: &mut Vec<u8>| {
            reader
                .take(LARGEST_FILE + 1)
                .read_to_end(bytes)
                .map_err(|error| error.to_string())
        };
        match self.entries.get(path) {
            Some(At::Disk(path)) => {
                let mut file = File::open(path).map_err(|error| error.to_string())?;
                read(&mut file, &mut bytes)?;
            }
            Some(&At::Zip { archive, index }) => {
                let mut entry = self.archives[archive]
                    .by_index(index)
                    .map_err(|error| error.to_string())?;
                read(&mut entry, &mut bytes)?;
            }
            None => return Err(lang::importing::it_is_not_there().into()),
        }
        if bytes.len() as u64 > LARGEST_FILE {
            return Err(lang::importing::it_is_larger_than_1_gb().into());
        }
        Ok(bytes)
    }
}

/// A name as it is compared: one spelling of each accented letter, and no capitals.
fn fold(path: &str) -> String {
    path.nfc().collect::<String>().to_lowercase()
}

/// The end of a file's name, in lower case, without its dot.
pub(super) fn extension(name: &str) -> String {
    match name.rsplit('/').next().and_then(|n| n.rsplit_once('.')) {
        Some((_, extension)) => extension.to_ascii_lowercase(),
        None => String::new(),
    }
}

fn is_zip(name: &str) -> bool {
    ZIPS.contains(&extension(name).as_str())
}

/// Whether a folder belongs to a note, so that a zip in it is a file the user attached
/// and not more notes. An export as plain markdown keeps the files of `Trip.md` in a
/// folder called `Trip` beside it, which is looked for where the folder is listed.
fn in_a_note(folder: &str) -> bool {
    folder
        .split('/')
        .any(|piece| piece == "assets" || extension(piece) == "textbundle")
}

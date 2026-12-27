//! The app's own Trash (the plan, section 3.5).
//!
//! A note or a folder deleted in the app is moved here, out of the notes folder and into
//! the folder the app keeps its state in, with the images that went with it. It stays
//! until the user deletes it from the Trash or empties the Trash: nothing is removed after
//! a number of days. The user chose this on 20 December 2026, over the macOS Trash the
//! app had used until then: "App's own Trash", and "Let the user manually delete the
//! trash".
//!
//! Each thing deleted is an entry, a folder of its own under `Trash/`. It holds a record
//! of what it is and where it came from, and a `files` folder laid out like the notes
//! folder: a note deleted from `Work/Plan.md` is kept at `files/Work/Plan.md`, and its
//! image at `files/assets/2026/12/Chart.png`. So the links in a deleted note still find
//! its images, inside the entry, and putting it back is a move to the same places.
//!
//! The record is written before anything is moved. If the note cannot be moved, the entry
//! is taken away again and the note has not left the notes folder. An image that cannot
//! be moved is left where it is and named in the problems returned.
//!
//! The Trash is kept for each notes folder, as the pins are: the record says which folder
//! the entry came from, the list shows only the entries of the folder in use, and
//! emptying the Trash takes only those. Pointing the app at another notes folder and back
//! loses nothing.
//!
//! A note that a sync client has not downloaded yet is fetched first, by reading it:
//! moving a file that has no contents on this Mac out of the sync client's folder would
//! leave a name with nothing behind it. A note that cannot be fetched is not deleted.
//!
//! The Trash is on the startup disk. A notes folder on another disk cannot be moved to it
//! by renaming, so what is deleted from such a folder goes to the macOS Trash instead,
//! where the Finder can put it back, and the caller is told.

use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::{Error, Result, cloud, lang, library, trash, vault};

/// The folder the entries are kept in, inside the folder the app keeps its state in.
pub const FOLDER: &str = "Trash";
/// Each entry's record of itself.
const RECORD: &str = "entry.json";
/// The folder in each entry laid out like the notes folder.
const FILES: &str = "files";

/// What an entry's record says of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Record {
    /// The notes folder it was deleted from.
    from: PathBuf,
    /// Where it was inside that folder.
    item: PathBuf,
    /// It is a folder, not a note.
    #[serde(default)]
    folder: bool,
    /// When it was deleted, in seconds since the start of 1970.
    deleted: u64,
    /// The images that went with a note, as paths inside the notes folder.
    #[serde(default)]
    images: Vec<PathBuf>,
}

/// Something in the Trash.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// The name of the entry's folder, which picks it out.
    pub id: String,
    /// Where it was in the notes folder, and where it goes back to.
    pub rel: PathBuf,
    /// It is a folder, not a note.
    pub folder: bool,
    pub deleted: SystemTime,
    /// The images that went with a note, as paths inside the notes folder.
    pub images: Vec<PathBuf>,
    /// A note's title, or a folder's name.
    pub title: String,
    /// The start of a note, as the note list shows it. A folder has none.
    pub snippet: String,
    /// How many notes a folder has in it, at any depth. A note has none.
    pub notes: usize,
    /// The entry's copy of the notes folder: the note or folder is at `files/rel`, and
    /// an image at `files/` and its own path.
    pub files: PathBuf,
}

impl Entry {
    /// Where the note or folder is now.
    pub fn path(&self) -> PathBuf {
        self.files.join(&self.rel)
    }

    /// The folder it was in, as the sheet shows a path: `Work / Projects`. Empty for the
    /// top of the notes folder.
    pub fn was_in(&self) -> String {
        self.rel
            .parent()
            .into_iter()
            .flat_map(Path::components)
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join(" / ")
    }
}

/// What became of a deletion.
#[derive(Debug, Default)]
pub struct Discarded {
    /// The entry it is in now, by its id, for putting it back. `None` when it went to the
    /// macOS Trash, which the app cannot put it back from.
    pub id: Option<String>,
    /// The notes folder is on another disk, so what was deleted went to the macOS Trash.
    pub to_finder: bool,
    /// What could not be moved of the images. The note or folder itself went.
    pub problems: Vec<Error>,
}

/// What became of putting something back.
#[derive(Debug)]
pub struct PutBack {
    /// Where it is now in the notes folder. A number is added to its name when the name
    /// has been taken since.
    pub rel: PathBuf,
    /// The images that could not be put back. They are still in the entry's folder.
    pub problems: Vec<Error>,
}

/// The Trash, in the folder the app keeps its state in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trash {
    dir: PathBuf,
}

impl Trash {
    /// The Trash for the folder the app keeps its state in.
    pub fn new(data_dir: &Path) -> Trash {
        Trash {
            dir: data_dir.join(FOLDER),
        }
    }

    /// The folder the entries are in.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Moves the note or folder at `rel` in `root` into the Trash, and with a note the
    /// images at `images`, which are paths inside `root`. `now` is the time of the
    /// deletion.
    pub fn discard(
        &self,
        root: &Path,
        rel: &Path,
        images: &[PathBuf],
        now: SystemTime,
    ) -> Result<Discarded> {
        let path = vault::resolve(root, rel)?;
        if rel.as_os_str().is_empty() {
            return Err(refuse(&path, lang::trash::it_is_the_notes_folder_itself()));
        }
        let metadata = fs::symlink_metadata(&path)
            .map_err(|error| Error::io(lang::doing::to_delete(), &path, error))?;
        let folder = metadata.is_dir();
        let note = metadata.is_file() && library::is_note_name(&rel.to_string_lossy());
        if !folder && !note {
            return Err(refuse(&path, lang::trash::it_is_not_a_note_or()));
        }
        fetch(&path)?;
        // A folder takes its own contents only; the images a note shows are named apart.
        let mut images: Vec<PathBuf> = if folder {
            Vec::new()
        } else {
            images
                .iter()
                .filter(|image| image.as_path() != rel)
                .filter(|image| {
                    vault::resolve(root, image).is_ok_and(|image| {
                        fs::symlink_metadata(image).is_ok_and(|metadata| metadata.is_file())
                    })
                })
                .cloned()
                .collect()
        };
        images.sort();
        images.dedup();

        let entry = self.new_entry(now)?;
        let mut record = Record {
            from: root.to_path_buf(),
            item: rel.to_path_buf(),
            folder,
            deleted: seconds(now),
            images: images.clone(),
        };
        let written = write_record(&entry, &record);
        if let Err(error) = written {
            let _ = fs::remove_dir_all(&entry);
            return Err(error);
        }
        let files = entry.join(FILES);
        match shift(&path, &files.join(rel)) {
            Ok(()) => crate::history::trashed(&path, &files.join(rel), &entry),
            Err(error) if error.kind() == ErrorKind::CrossesDevices => {
                // The notes folder is on another disk.
                let _ = fs::remove_dir_all(&entry);
                trash::move_to_trash(&path)?;
                let mut problems = Vec::new();
                for image in &images {
                    if let Err(error) = trash::move_to_trash(&root.join(image)) {
                        problems.push(error);
                    }
                }
                return Ok(Discarded {
                    id: None,
                    to_finder: true,
                    problems,
                });
            }
            Err(error) => {
                let _ = fs::remove_dir_all(&entry);
                return Err(Error::io(lang::doing::to_move_to_the_trash(), &path, error));
            }
        }

        let mut problems = Vec::new();
        for image in &images {
            let from = root.join(image);
            let moved = fetch(&from).and_then(|()| {
                shift(&from, &files.join(image))
                    .map_err(|error| Error::io(lang::doing::to_move_to_the_trash(), &from, error))
            });
            if let Err(error) = moved {
                record.images.retain(|kept| kept != image);
                problems.push(error);
            }
        }
        if record.images.len() != images.len()
            && let Err(error) = write_record(&entry, &record)
        {
            problems.push(error);
        }
        Ok(Discarded {
            id: entry
                .file_name()
                .map(|name| name.to_string_lossy().into_owned()),
            to_finder: false,
            problems,
        })
    }

    /// What is in the Trash from the notes folder `root`, the latest first, and what could
    /// not be read of it. An entry that cannot be read is left alone.
    pub fn list(&self, root: &Path) -> (Vec<Entry>, Vec<Error>) {
        let mut entries = Vec::new();
        let mut problems = Vec::new();
        let listing = match fs::read_dir(&self.dir) {
            Ok(listing) => listing,
            Err(error) if error.kind() == ErrorKind::NotFound => return (entries, problems),
            Err(error) => {
                problems.push(Error::io(lang::doing::to_list(), &self.dir, error));
                return (entries, problems);
            }
        };
        for item in listing.flatten() {
            let Some(id) = item.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if !is_id(&id) || !item.file_type().is_ok_and(|kind| kind.is_dir()) {
                continue;
            }
            let dir = item.path();
            let record = match read_record(&dir) {
                Ok(Some(record)) => record,
                // A folder with no record is what is left of an entry put back in part.
                Ok(None) => continue,
                Err(error) => {
                    problems.push(error);
                    continue;
                }
            };
            if record.from != root || vault::resolve(root, &record.item).is_err() {
                continue;
            }
            let files = dir.join(FILES);
            let path = files.join(&record.item);
            if fs::symlink_metadata(&path).is_err() {
                continue;
            }
            let name = record
                .item
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let (title, snippet, notes) = if record.folder {
                (name, String::new(), count_notes(&path))
            } else {
                match library::summary_of(&path) {
                    Ok(summary) => (summary.title, summary.snippet, 0),
                    Err(_) => (stem(&name), String::new(), 0),
                }
            };
            entries.push(Entry {
                id,
                rel: record.item,
                folder: record.folder,
                deleted: UNIX_EPOCH + Duration::from_secs(record.deleted),
                images: record.images,
                title,
                snippet,
                notes,
                files,
            });
        }
        entries.sort_by(|a, b| b.deleted.cmp(&a.deleted).then_with(|| b.id.cmp(&a.id)));
        (entries, problems)
    }

    /// Puts the entry `id` back into the notes folder `root`, where it was. If its name
    /// has been taken since, it is given a number, as a new note is.
    pub fn put_back(&self, root: &Path, id: &str) -> Result<PutBack> {
        let dir = self.entry_dir(id)?;
        let record = read_record(&dir)?.ok_or_else(|| {
            Error::io(
                lang::doing::to_put_back(),
                &dir,
                io::Error::new(ErrorKind::NotFound, lang::trash::it_is_no_longer_in_the()),
            )
        })?;
        vault::resolve(root, &record.item)?;
        let files = dir.join(FILES);
        let from = files.join(&record.item);
        let to = free_place(root, &record.item, record.folder)?;
        shift(&from, &to).map_err(|error| Error::io(lang::doing::to_put_back(), &from, error))?;
        crate::history::untrashed(&dir, &record.item, &to);
        let rel = to.strip_prefix(root).unwrap_or(&to).to_path_buf();

        let mut problems = Vec::new();
        for image in &record.images {
            if vault::resolve(root, image).is_err() {
                continue;
            }
            let from = files.join(image);
            if fs::symlink_metadata(&from).is_err() {
                continue;
            }
            let moved = free_place(root, image, false).and_then(|to| {
                shift(&from, &to)
                    .map_err(|error| Error::io(lang::doing::to_put_back(), &from, error))
            });
            if let Err(error) = moved {
                problems.push(error);
            }
        }
        // The record goes, then the folders left empty. Anything that could not be put
        // back stays, and is taken when the Trash is emptied.
        let record_file = dir.join(RECORD);
        if let Err(error) = fs::remove_file(&record_file) {
            problems.push(Error::io(
                lang::doing::to_tidy_the_trash(),
                &record_file,
                error,
            ));
        }
        prune(&dir);
        Ok(PutBack { rel, problems })
    }

    /// Deletes the entry `id` for good.
    pub fn delete(&self, id: &str) -> Result<()> {
        let dir = self.entry_dir(id)?;
        fs::remove_dir_all(&dir).map_err(|error| Error::io(lang::doing::to_delete(), &dir, error))
    }

    /// Deletes for good everything in the Trash from the notes folder `root`, and what
    /// was left of entries put back in part. Returns what could not be deleted.
    pub fn empty(&self, root: &Path) -> Vec<Error> {
        let mut problems = Vec::new();
        let listing = match fs::read_dir(&self.dir) {
            Ok(listing) => listing,
            Err(error) if error.kind() == ErrorKind::NotFound => return problems,
            Err(error) => {
                problems.push(Error::io(lang::doing::to_list(), &self.dir, error));
                return problems;
            }
        };
        for item in listing.flatten() {
            let is_entry = item.file_name().to_str().is_some_and(is_id)
                && item.file_type().is_ok_and(|kind| kind.is_dir());
            if !is_entry {
                continue;
            }
            let dir = item.path();
            let ours = match read_record(&dir) {
                Ok(Some(record)) => record.from == root,
                Ok(None) => true,
                // One that cannot be read may be another version's: it is left alone.
                Err(_) => false,
            };
            if ours && let Err(error) = fs::remove_dir_all(&dir) {
                problems.push(Error::io(lang::doing::to_delete(), &dir, error));
            }
        }
        problems
    }

    /// Makes the folder for a new entry, named for `now`.
    fn new_entry(&self, now: SystemTime) -> Result<PathBuf> {
        fs::create_dir_all(&self.dir)
            .map_err(|error| Error::io(lang::doing::to_create(), &self.dir, error))?;
        let since = now.duration_since(UNIX_EPOCH).unwrap_or_default();
        let stamp = format!("{}-{:03}", since.as_secs(), since.subsec_millis());
        let mut number = 1u32;
        loop {
            let id = if number == 1 {
                stamp.clone()
            } else {
                format!("{stamp}-{number}")
            };
            let dir = self.dir.join(&id);
            match fs::create_dir(&dir) {
                Ok(()) => {
                    let files = dir.join(FILES);
                    fs::create_dir(&files)
                        .map_err(|error| Error::io(lang::doing::to_create(), &files, error))?;
                    return Ok(dir);
                }
                Err(error) if error.kind() == ErrorKind::AlreadyExists => number += 1,
                Err(error) => return Err(Error::io(lang::doing::to_create(), &dir, error)),
            }
        }
    }

    /// The folder of the entry `id`, which must be the name of one.
    fn entry_dir(&self, id: &str) -> Result<PathBuf> {
        let dir = self.dir.join(id);
        if !is_id(id) {
            return Err(refuse(&dir, lang::trash::it_is_not_something_in_the()));
        }
        Ok(dir)
    }
}

/// Whether `id` could be the name of an entry's folder: one plain name, not hidden.
fn is_id(id: &str) -> bool {
    let mut parts = Path::new(id).components();
    matches!(parts.next(), Some(Component::Normal(_)))
        && parts.next().is_none()
        && !id.starts_with('.')
        && !id.contains('/')
}

fn refuse(path: &Path, reason: &str) -> Error {
    Error::io(
        lang::doing::to_delete(),
        path,
        io::Error::new(ErrorKind::InvalidInput, reason),
    )
}

fn seconds(when: SystemTime) -> u64 {
    when.duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn stem(name: &str) -> String {
    Path::new(name)
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| name.to_owned())
}

fn write_record(entry: &Path, record: &Record) -> Result<()> {
    let path = entry.join(RECORD);
    let text = serde_json::to_string_pretty(record).map_err(|error| Error::Format {
        what: lang::trash::the_trashs_record(),
        path: path.clone(),
        detail: error.to_string(),
    })?;
    crate::fs::write_atomic(&path, text.as_bytes())
}

/// The entry's record, or `None` if it has none.
fn read_record(entry: &Path) -> Result<Option<Record>> {
    let path = entry.join(RECORD);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(Error::io(lang::doing::to_read(), &path, error)),
    };
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|error| Error::Format {
            what: lang::trash::the_trashs_record(),
            path,
            detail: error.to_string(),
        })
}

/// Moves `from` to `to`, making the folders `to` is in. Fails with
/// [`ErrorKind::CrossesDevices`] when they are on different disks, and moves nothing.
fn shift(from: &Path, to: &Path) -> io::Result<()> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::rename(from, to)
}

/// Fetches the file at `path`, or every file in the folder at `path`, that a sync client
/// has not downloaded yet, by reading it through (the plan, section 3.6).
fn fetch(path: &Path) -> Result<()> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| Error::io(lang::doing::to_read(), path, error))?;
    if metadata.is_dir() {
        let listing =
            fs::read_dir(path).map_err(|error| Error::io(lang::doing::to_list(), path, error))?;
        for item in listing {
            let item = item.map_err(|error| Error::io(lang::doing::to_list(), path, error))?;
            fetch(&item.path())?;
        }
    } else if metadata.is_file() && cloud::is_dataless(&metadata) {
        File::open(path)
            .and_then(|mut file| io::copy(&mut file, &mut io::sink()))
            .map_err(|error| Error::io(lang::doing::to_download(), path, error))?;
    }
    Ok(())
}

/// How many notes there are in the folder at `path`, at any depth.
fn count_notes(path: &Path) -> usize {
    let Ok(listing) = fs::read_dir(path) else {
        return 0;
    };
    listing
        .flatten()
        .map(|item| match item.file_type() {
            Ok(kind) if kind.is_dir() => count_notes(&item.path()),
            Ok(kind) if kind.is_file() => {
                usize::from(library::is_note_name(&item.file_name().to_string_lossy()))
            }
            _ => 0,
        })
        .sum()
}

/// Where in `root` the file or folder from `rel` can go back to: its own place, or one
/// beside it with a number added when that has been taken.
fn free_place(root: &Path, rel: &Path, folder: bool) -> Result<PathBuf> {
    let path = vault::resolve(root, rel)?;
    let parent = path.parent().unwrap_or(root).to_path_buf();
    fs::create_dir_all(&parent)
        .map_err(|error| Error::io(lang::doing::to_create(), &parent, error))?;
    let name = rel
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let (stem, extension) = if folder {
        (name, None)
    } else {
        let path = Path::new(&name);
        (
            path.file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default(),
            path.extension()
                .map(|extension| extension.to_string_lossy().into_owned()),
        )
    };
    Ok(vault::free_name(&parent, &stem, extension.as_deref(), None))
}

/// Removes the folders under `dir`, and `dir` itself, that are left empty. Anything still
/// holding a file stays.
fn prune(dir: &Path) {
    if let Ok(listing) = fs::read_dir(dir) {
        for item in listing.flatten() {
            if item.file_type().is_ok_and(|kind| kind.is_dir()) {
                prune(&item.path());
            }
        }
    }
    let _ = fs::remove_dir(dir);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary() -> Result<tempfile::TempDir> {
        tempfile::tempdir().map_err(|e| Error::io("create", Path::new("a temporary folder"), e))
    }

    fn write(root: &Path, rel: &str, text: &str) -> Result<()> {
        let path = root.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| Error::io("create", parent, e))?;
        }
        fs::write(&path, text).map_err(|e| Error::io("write", &path, e))
    }

    fn read(root: &Path, rel: &str) -> Option<String> {
        fs::read_to_string(root.join(rel)).ok()
    }

    fn at(seconds: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(seconds)
    }

    /// A notes folder and a folder for the app's state, side by side.
    struct Places {
        _dir: tempfile::TempDir,
        notes: PathBuf,
        trash: Trash,
    }

    fn places() -> Result<Places> {
        let dir = temporary()?;
        let notes = dir.path().join("Notes");
        fs::create_dir_all(&notes).map_err(|e| Error::io("create", &notes, e))?;
        let trash = Trash::new(&dir.path().join("State"));
        Ok(Places {
            notes,
            trash,
            _dir: dir,
        })
    }

    #[test]
    fn a_deleted_note_leaves_the_notes_folder_with_its_images() -> Result<()> {
        let p = places()?;
        write(
            &p.notes,
            "Work/Plan.md",
            "# The plan\n\nFirst steps.\n\n![](../assets/2026/12/Chart.png)\n",
        )?;
        write(&p.notes, "assets/2026/12/Chart.png", "png")?;
        let images = [PathBuf::from("assets/2026/12/Chart.png")];
        let done = p
            .trash
            .discard(&p.notes, Path::new("Work/Plan.md"), &images, at(100))?;
        assert!(!done.to_finder);
        assert!(done.problems.is_empty());
        assert!(!p.notes.join("Work/Plan.md").exists());
        assert!(!p.notes.join("assets/2026/12/Chart.png").exists());

        let (entries, problems) = p.trash.list(&p.notes);
        assert!(problems.is_empty());
        assert_eq!(entries.len(), 1);
        let entry = &entries[0];
        assert_eq!(entry.rel, Path::new("Work/Plan.md"));
        assert_eq!(entry.title, "The plan");
        assert_eq!(entry.snippet, "First steps.");
        assert_eq!(entry.was_in(), "Work");
        assert_eq!(entry.deleted, at(100));
        assert!(!entry.folder);
        // The note's link still finds its image, inside the entry.
        assert!(entry.files.join("assets/2026/12/Chart.png").is_file());
        assert_eq!(
            read(&entry.files, "Work/Plan.md").as_deref(),
            Some("# The plan\n\nFirst steps.\n\n![](../assets/2026/12/Chart.png)\n")
        );
        Ok(())
    }

    #[test]
    fn putting_back_returns_the_note_and_its_images_to_their_places() -> Result<()> {
        let p = places()?;
        write(&p.notes, "Work/Plan.md", "# The plan\n")?;
        write(&p.notes, "assets/2026/12/Chart.png", "png")?;
        let images = [PathBuf::from("assets/2026/12/Chart.png")];
        p.trash
            .discard(&p.notes, Path::new("Work/Plan.md"), &images, at(100))?;
        // The folder it was in has gone since.
        fs::remove_dir(p.notes.join("Work")).map_err(|e| Error::io("remove", &p.notes, e))?;
        let (entries, _) = p.trash.list(&p.notes);
        let back = p.trash.put_back(&p.notes, &entries[0].id)?;
        assert_eq!(back.rel, Path::new("Work/Plan.md"));
        assert!(back.problems.is_empty());
        assert_eq!(
            read(&p.notes, "Work/Plan.md").as_deref(),
            Some("# The plan\n")
        );
        assert_eq!(
            read(&p.notes, "assets/2026/12/Chart.png").as_deref(),
            Some("png")
        );
        assert!(p.trash.list(&p.notes).0.is_empty());
        // Nothing is left of the entry.
        let left = fs::read_dir(p.trash.dir())
            .map_err(|e| Error::io("list", p.trash.dir(), e))?
            .count();
        assert_eq!(left, 0);
        Ok(())
    }

    #[test]
    fn a_name_taken_since_is_given_a_number_when_put_back() -> Result<()> {
        let p = places()?;
        write(&p.notes, "Plan.md", "# Old plan\n")?;
        p.trash
            .discard(&p.notes, Path::new("Plan.md"), &[], at(100))?;
        write(&p.notes, "Plan.md", "# New plan\n")?;
        let (entries, _) = p.trash.list(&p.notes);
        let back = p.trash.put_back(&p.notes, &entries[0].id)?;
        assert_eq!(back.rel, Path::new("Plan 2.md"));
        assert_eq!(read(&p.notes, "Plan.md").as_deref(), Some("# New plan\n"));
        assert_eq!(read(&p.notes, "Plan 2.md").as_deref(), Some("# Old plan\n"));
        Ok(())
    }

    #[test]
    fn a_folder_goes_whole_and_comes_back_whole() -> Result<()> {
        let p = places()?;
        write(&p.notes, "Work/One.md", "# One\n")?;
        write(&p.notes, "Work/Projects/Two.md", "# Two\n")?;
        fs::create_dir_all(p.notes.join("Work/Empty"))
            .map_err(|e| Error::io("create", &p.notes, e))?;
        // Images named with a folder are not taken: a folder takes its own contents.
        write(&p.notes, "assets/Shared.png", "png")?;
        let images = [PathBuf::from("assets/Shared.png")];
        p.trash
            .discard(&p.notes, Path::new("Work"), &images, at(100))?;
        assert!(!p.notes.join("Work").exists());
        assert!(p.notes.join("assets/Shared.png").exists());

        let (entries, _) = p.trash.list(&p.notes);
        assert_eq!(entries.len(), 1);
        assert!(entries[0].folder);
        assert_eq!(entries[0].title, "Work");
        assert_eq!(entries[0].notes, 2);
        assert!(entries[0].images.is_empty());

        p.trash.put_back(&p.notes, &entries[0].id)?;
        assert_eq!(read(&p.notes, "Work/One.md").as_deref(), Some("# One\n"));
        assert_eq!(
            read(&p.notes, "Work/Projects/Two.md").as_deref(),
            Some("# Two\n")
        );
        assert!(p.notes.join("Work/Empty").is_dir());
        Ok(())
    }

    #[test]
    fn the_latest_is_listed_first_and_each_notes_folder_has_its_own() -> Result<()> {
        let p = places()?;
        write(&p.notes, "First.md", "# First\n")?;
        write(&p.notes, "Second.md", "# Second\n")?;
        p.trash
            .discard(&p.notes, Path::new("First.md"), &[], at(100))?;
        p.trash
            .discard(&p.notes, Path::new("Second.md"), &[], at(200))?;
        let titles: Vec<String> = p
            .trash
            .list(&p.notes)
            .0
            .into_iter()
            .map(|entry| entry.title)
            .collect();
        assert_eq!(titles, ["Second", "First"]);

        let other = p.notes.with_file_name("Other notes");
        write(&other, "Elsewhere.md", "# Elsewhere\n")?;
        p.trash
            .discard(&other, Path::new("Elsewhere.md"), &[], at(300))?;
        assert_eq!(p.trash.list(&p.notes).0.len(), 2);
        assert_eq!(p.trash.list(&other).0.len(), 1);

        // Emptying the Trash takes only the notes folder's own.
        assert!(p.trash.empty(&p.notes).is_empty());
        assert!(p.trash.list(&p.notes).0.is_empty());
        assert_eq!(p.trash.list(&other).0.len(), 1);
        Ok(())
    }

    #[test]
    fn two_deleted_in_the_same_moment_are_both_kept() -> Result<()> {
        let p = places()?;
        write(&p.notes, "Plan.md", "# One\n")?;
        p.trash
            .discard(&p.notes, Path::new("Plan.md"), &[], at(100))?;
        write(&p.notes, "Plan.md", "# Two\n")?;
        p.trash
            .discard(&p.notes, Path::new("Plan.md"), &[], at(100))?;
        let (entries, _) = p.trash.list(&p.notes);
        assert_eq!(entries.len(), 2);
        assert_ne!(entries[0].id, entries[1].id);
        Ok(())
    }

    #[test]
    fn deleting_from_the_trash_is_for_good() -> Result<()> {
        let p = places()?;
        write(&p.notes, "Plan.md", "# Plan\n")?;
        write(&p.notes, "Keep.md", "# Keep\n")?;
        p.trash
            .discard(&p.notes, Path::new("Plan.md"), &[], at(100))?;
        p.trash
            .discard(&p.notes, Path::new("Keep.md"), &[], at(200))?;
        let (entries, _) = p.trash.list(&p.notes);
        let plan = entries
            .iter()
            .find(|entry| entry.title == "Plan")
            .map(|entry| entry.id.clone())
            .unwrap_or_default();
        p.trash.delete(&plan)?;
        let (entries, _) = p.trash.list(&p.notes);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].title, "Keep");
        assert!(!p.notes.join("Plan.md").exists());
        Ok(())
    }

    #[test]
    fn only_notes_and_folders_inside_the_notes_folder_can_be_deleted() -> Result<()> {
        let p = places()?;
        write(&p.notes, "Work/Note.md", "# Note\n")?;
        write(&p.notes, "Work/Picture.png", "png")?;
        write(&p.notes, ".hidden/Note.md", "# Hidden\n")?;
        let refused = |rel: &str| {
            p.trash
                .discard(&p.notes, Path::new(rel), &[], at(1))
                .is_err()
        };
        assert!(refused(""));
        assert!(refused("Work/Missing.md"));
        assert!(refused("Work/Picture.png"));
        assert!(refused("../Note.md"));
        assert!(refused("/etc/hosts"));
        assert!(refused(".hidden/Note.md"));
        assert!(p.notes.join("Work/Note.md").exists());
        // Nothing was left in the Trash by the refusals.
        assert!(
            !p.trash.dir().exists()
                || fs::read_dir(p.trash.dir())
                    .map_err(|e| Error::io("list", p.trash.dir(), e))?
                    .next()
                    .is_none()
        );
        Ok(())
    }

    #[test]
    fn an_entry_is_named_by_one_plain_name_only() {
        assert!(is_id("1766240000-123"));
        assert!(is_id("1766240000-123-2"));
        assert!(!is_id(""));
        assert!(!is_id(".."));
        assert!(!is_id("."));
        assert!(!is_id("../State"));
        assert!(!is_id("a/b"));
        assert!(!is_id(".hidden"));
        assert!(!is_id("/tmp"));
    }

    #[test]
    fn a_bad_name_is_refused_and_nothing_outside_the_trash_is_touched() -> Result<()> {
        let p = places()?;
        write(&p.notes, "Plan.md", "# Plan\n")?;
        assert!(p.trash.delete("..").is_err());
        assert!(p.trash.delete("../Notes").is_err());
        assert!(p.trash.put_back(&p.notes, "../Notes").is_err());
        assert!(p.notes.join("Plan.md").exists());
        Ok(())
    }

    #[test]
    fn images_that_are_not_files_in_the_notes_folder_are_passed_over() -> Result<()> {
        let p = places()?;
        write(&p.notes, "Plan.md", "# Plan\n")?;
        let images = [
            PathBuf::from("assets/Gone.png"),
            PathBuf::from("../Outside.png"),
            PathBuf::from("Plan.md"),
        ];
        let done = p
            .trash
            .discard(&p.notes, Path::new("Plan.md"), &images, at(1))?;
        assert!(done.problems.is_empty());
        let (entries, _) = p.trash.list(&p.notes);
        assert!(entries[0].images.is_empty());
        Ok(())
    }

    #[test]
    fn what_is_left_of_an_entry_put_back_in_part_goes_when_the_trash_is_emptied() -> Result<()> {
        let p = places()?;
        let left = p.trash.dir().join("1766240000-000");
        write(&left, "files/assets/Stuck.png", "png")?;
        assert!(p.trash.list(&p.notes).0.is_empty());
        assert!(p.trash.empty(&p.notes).is_empty());
        assert!(!left.exists());
        Ok(())
    }

    #[test]
    fn a_record_another_version_wrote_is_left_alone() -> Result<()> {
        let p = places()?;
        let other = p.trash.dir().join("1766240000-000");
        write(&other, RECORD, "not a record")?;
        let (entries, problems) = p.trash.list(&p.notes);
        assert!(entries.is_empty());
        assert_eq!(problems.len(), 1);
        assert!(p.trash.empty(&p.notes).is_empty());
        assert!(other.exists());
        Ok(())
    }
}

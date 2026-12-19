//! The open note as the disk knows it, and the jobs that write it.
//!
//! Every write to the open note, and every rename or move of it, is a job on a background
//! thread. A job holds the note's [`Disk`] for as long as it runs, so jobs for one note
//! happen one at a time and each sees what the last one left: a save that starts while
//! another is finishing compares against what that one wrote, not against what the file
//! held before it. The workspace keeps its own copy of the same facts for the main
//! thread, and never waits on the lock.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use russmd_core::dates::LocalTime;
use russmd_core::text::Format;
use russmd_core::vault::{self, Saved};
use russmd_core::{Result, note};

/// Where the open note is and what its file holds, as of the last job.
#[derive(Debug)]
pub struct Disk {
    /// The note's path inside the notes folder.
    pub rel: PathBuf,
    /// The file's contents when it was last read or written.
    pub contents: String,
}

/// A note's [`Disk`], shared between the jobs for it.
#[derive(Clone, Debug)]
pub struct SharedDisk(Arc<Mutex<Disk>>);

impl SharedDisk {
    pub fn new(rel: PathBuf, contents: String) -> Self {
        SharedDisk(Arc::new(Mutex::new(Disk { rel, contents })))
    }

    /// Waits for the job that holds the note, if there is one. Called from jobs only.
    fn hold(&self) -> MutexGuard<'_, Disk> {
        // A job that panicked left the facts as they were before it; they are still true.
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Records that the file was read again and holds `contents`. The caller knows no job
    /// is running, so this does not wait.
    pub fn read_again(&self, contents: String) {
        self.hold().contents = contents;
    }
}

/// The open note, as the workspace tracks it on the main thread.
pub struct Document {
    /// The note's path inside the notes folder.
    pub rel: PathBuf,
    pub disk: SharedDisk,
    /// The file's contents when last read or written: the workspace's copy.
    pub on_disk: String,
    /// The byte order mark and line endings to save with.
    pub format: Format,
    /// The text has been edited since it was last saved.
    pub dirty: bool,
    /// Counts the edits, so that a job can tell whether the text moved on while it ran.
    pub revision: u64,
    /// A job for this note is running. The next waits for it.
    pub busy: bool,
    /// The file changed on disk while a job was running; look at it when the job ends.
    pub check_disk: bool,
    /// The title when the note was loaded or last renamed.
    pub title: Option<String>,
    /// The title has been edited in the app since, so the file name is to follow it.
    pub retitled: bool,
}

impl Document {
    pub fn new(rel: PathBuf, on_disk: String, format: Format, text: &str) -> Self {
        Document {
            disk: SharedDisk::new(rel.clone(), on_disk.clone()),
            rel,
            on_disk,
            format,
            dirty: false,
            revision: 0,
            busy: false,
            check_disk: false,
            title: note::title(text),
            retitled: false,
        }
    }

    /// The title the file name should follow, if it should: the title was edited here,
    /// gives a name, and the note is not a daily note.
    pub fn title_to_follow(&self, text: &str) -> Option<String> {
        if !self.retitled || !vault::follows_title(&self.rel) {
            return None;
        }
        note::title(text).filter(|title| note::file_stem(title).is_some())
    }
}

/// Saves the note, unless the file changed underneath the app.
pub fn save(root: &Path, disk: &SharedDisk, contents: &str) -> Result<Saved> {
    let mut disk = disk.hold();
    let saved = vault::save_note(&root.join(&disk.rel), contents, Some(&disk.contents))?;
    if saved == Saved::Written {
        disk.contents = contents.to_owned();
    }
    Ok(saved)
}

/// Renames the note to follow its title. Returns its new path inside the notes folder,
/// or `None` if the name did not change.
pub fn rename(root: &Path, disk: &SharedDisk, title: &str) -> Result<Option<PathBuf>> {
    let mut disk = disk.hold();
    let renamed = vault::rename_for_title(root, &disk.rel, title)?;
    if let Some(rel) = &renamed {
        disk.rel = rel.clone();
    }
    Ok(renamed)
}

/// Moves the note into `folder`. Returns its new path, or `None` if it was there already.
pub fn move_to(root: &Path, disk: &SharedDisk, folder: &Path) -> Result<Option<PathBuf>> {
    let mut disk = disk.hold();
    let moved = vault::move_note(root, &disk.rel, folder)?;
    if let Some(rel) = &moved {
        disk.rel = rel.clone();
    }
    Ok(moved)
}

/// Moves the note to the Trash, after any job that is still writing it.
pub fn trash(root: &Path, disk: &SharedDisk) -> Result<()> {
    let disk = disk.hold();
    vault::delete_note(root, &disk.rel)
}

/// Runs `job` on a folder that holds the note, after any job that is still writing it,
/// and records the note's new path if the folder was renamed. `job` returns the folder's
/// new path inside the notes folder, or `None` if it has gone or did not move.
pub fn with_folder(
    disk: &SharedDisk,
    folder: &Path,
    job: impl FnOnce() -> Result<Option<PathBuf>>,
) -> Result<Option<PathBuf>> {
    let mut disk = disk.hold();
    let renamed = job()?;
    if let Some(renamed) = &renamed
        && let Ok(inside) = disk.rel.strip_prefix(folder)
    {
        disk.rel = renamed.join(inside);
    }
    Ok(renamed)
}

/// What became of a note that was put away.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct PutAway {
    /// The file had changed on disk, so the app's version was saved beside it as this.
    pub conflict_copy: Option<PathBuf>,
    /// The note's path now, if it was renamed to follow its title.
    pub renamed: Option<PathBuf>,
}

/// Puts a note away when the workspace moves on from it: saves it if it has unsaved
/// edits, then renames it if its title was edited. Nothing is shown while this runs, so
/// if the file changed on disk the app's version goes straight into a conflict copy.
pub fn put_away(
    root: &Path,
    disk: &SharedDisk,
    contents: Option<&str>,
    title: Option<&str>,
    when: LocalTime,
) -> Result<PutAway> {
    let mut disk = disk.hold();
    let mut done = PutAway::default();
    if let Some(contents) = contents {
        match vault::save_note(&root.join(&disk.rel), contents, Some(&disk.contents))? {
            Saved::Written => disk.contents = contents.to_owned(),
            Saved::Changed { on_disk } => {
                disk.contents = on_disk;
                let copy = vault::save_conflict_copy(root, &disk.rel, contents, when)?;
                done.conflict_copy = Some(copy);
                // The file is someone else's version now: its name is not ours to change.
                return Ok(done);
            }
        }
    }
    if let Some(title) = title {
        done.renamed = vault::rename_for_title(root, &disk.rel, title)?;
        if let Some(rel) = &done.renamed {
            disk.rel = rel.clone();
        }
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use russmd_core::dates;

    use super::*;

    type Test = std::result::Result<(), Box<dyn std::error::Error>>;

    fn when() -> std::result::Result<LocalTime, Box<dyn std::error::Error>> {
        Ok(LocalTime {
            date: dates::Date::new(2026, 12, 19)?,
            hour: 9,
            minute: 5,
        })
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .into_iter()
            .flatten()
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn one_save_after_another_compares_with_what_the_last_one_wrote() -> Test {
        let dir = tempfile::tempdir()?;
        fs::write(dir.path().join("Plan.md"), "# Plan\n")?;
        let disk = SharedDisk::new("Plan.md".into(), "# Plan\n".into());
        assert_eq!(save(dir.path(), &disk, "# Plan\n\nOne.\n")?, Saved::Written);
        // The second save was queued knowing only the first contents; it still succeeds.
        assert_eq!(
            save(dir.path(), &disk, "# Plan\n\nOne. Two.\n")?,
            Saved::Written
        );
        assert_eq!(
            fs::read_to_string(dir.path().join("Plan.md"))?,
            "# Plan\n\nOne. Two.\n"
        );
        Ok(())
    }

    #[test]
    fn a_save_after_an_outside_change_is_refused() -> Test {
        let dir = tempfile::tempdir()?;
        fs::write(dir.path().join("Plan.md"), "# Plan\n\nTheirs.\n")?;
        let disk = SharedDisk::new("Plan.md".into(), "# Plan\n".into());
        assert_eq!(
            save(dir.path(), &disk, "# Plan\n\nMine.\n")?,
            Saved::Changed {
                on_disk: "# Plan\n\nTheirs.\n".into()
            }
        );
        // Told that the file was read again, the next save goes through.
        disk.read_again("# Plan\n\nTheirs.\n".into());
        assert_eq!(
            save(dir.path(), &disk, "# Plan\n\nTheirs. Mine.\n")?,
            Saved::Written
        );
        Ok(())
    }

    #[test]
    fn a_save_after_a_rename_writes_the_renamed_file() -> Test {
        let dir = tempfile::tempdir()?;
        fs::write(dir.path().join("Untitled.md"), "# Plan\n")?;
        let disk = SharedDisk::new("Untitled.md".into(), "# Plan\n".into());
        assert_eq!(
            rename(dir.path(), &disk, "Plan")?,
            Some(PathBuf::from("Plan.md"))
        );
        assert_eq!(
            save(dir.path(), &disk, "# Plan\n\nMore.\n")?,
            Saved::Written
        );
        assert_eq!(names(dir.path()), ["Plan.md"]);
        assert_eq!(
            fs::read_to_string(dir.path().join("Plan.md"))?,
            "# Plan\n\nMore.\n"
        );
        Ok(())
    }

    #[test]
    fn putting_a_note_away_saves_it_and_renames_it() -> Test {
        let dir = tempfile::tempdir()?;
        fs::write(dir.path().join("Untitled.md"), "# ")?;
        let disk = SharedDisk::new("Untitled.md".into(), "# ".into());
        let done = put_away(
            dir.path(),
            &disk,
            Some("# Shopping\n\nMilk.\n"),
            Some("Shopping"),
            when()?,
        )?;
        assert_eq!(
            done,
            PutAway {
                conflict_copy: None,
                renamed: Some("Shopping.md".into())
            }
        );
        assert_eq!(names(dir.path()), ["Shopping.md"]);
        assert_eq!(
            fs::read_to_string(dir.path().join("Shopping.md"))?,
            "# Shopping\n\nMilk.\n"
        );
        Ok(())
    }

    #[test]
    fn putting_away_a_note_that_changed_on_disk_keeps_both_versions() -> Test {
        let dir = tempfile::tempdir()?;
        fs::write(dir.path().join("Plan.md"), "# Plan\n\nTheirs.\n")?;
        let disk = SharedDisk::new("Plan.md".into(), "# Plan\n".into());
        let done = put_away(
            dir.path(),
            &disk,
            Some("# Other plan\n\nMine.\n"),
            Some("Other plan"),
            when()?,
        )?;
        let copy = PathBuf::from("Plan (conflict 2026-12-19 09.05).md");
        assert_eq!(
            done,
            PutAway {
                conflict_copy: Some(copy.clone()),
                renamed: None
            }
        );
        assert_eq!(
            fs::read_to_string(dir.path().join("Plan.md"))?,
            "# Plan\n\nTheirs.\n"
        );
        assert_eq!(
            fs::read_to_string(dir.path().join(copy))?,
            "# Other plan\n\nMine.\n"
        );
        Ok(())
    }

    #[test]
    fn a_folder_rename_carries_the_open_note_s_path() -> Test {
        let dir = tempfile::tempdir()?;
        fs::create_dir_all(dir.path().join("Work/Clients"))?;
        fs::write(dir.path().join("Work/Clients/Sam.md"), "# Sam\n")?;
        let disk = SharedDisk::new("Work/Clients/Sam.md".into(), "# Sam\n".into());
        let renamed = with_folder(&disk, Path::new("Work"), || {
            vault::rename_folder(dir.path(), Path::new("Work"), "Jobs")
        })?;
        assert_eq!(renamed, Some(PathBuf::from("Jobs")));
        assert_eq!(
            save(dir.path(), &disk, "# Sam\n\nCalled.\n")?,
            Saved::Written
        );
        assert_eq!(
            fs::read_to_string(dir.path().join("Jobs/Clients/Sam.md"))?,
            "# Sam\n\nCalled.\n"
        );
        Ok(())
    }

    #[test]
    fn the_file_name_follows_a_title_edited_here_and_not_a_daily_note_s() {
        let mut document = Document::new(
            "Inbox/Untitled.md".into(),
            "# ".into(),
            Format::default(),
            "# ",
        );
        assert_eq!(document.title, None);
        assert_eq!(document.title_to_follow("# Shopping"), None);
        document.retitled = true;
        assert_eq!(
            document.title_to_follow("# Shopping").as_deref(),
            Some("Shopping")
        );
        // A title that gives no file name is not followed.
        assert_eq!(document.title_to_follow("# /"), None);
        assert_eq!(document.title_to_follow(""), None);

        let mut daily = Document::new(
            "Daily/2026-12-19.md".into(),
            "# Saturday\n".into(),
            Format::default(),
            "# Saturday\n",
        );
        daily.retitled = true;
        assert_eq!(daily.title_to_follow("# A better Saturday\n"), None);
    }
}

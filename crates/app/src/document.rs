//! The open note as the disk knows it, and the jobs that write it.
//!
//! Every write to the open note, and every rename or move of it, is a job on a background
//! thread. A job holds the note's [`Disk`] for as long as it runs, so jobs for one note
//! happen one at a time and each sees what the last one left: a save that starts while
//! another is finishing compares against what that one wrote, not against what the file
//! held before it. The workspace keeps its own copy of the same facts for the main
//! thread, and never waits on the lock.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use gpui_kit::{App, AppContext, Global, SharedString};
use russmd_core::dates::LocalTime;
pub use russmd_core::filing::Disk;
use russmd_core::history::{self, By, History};
use russmd_core::library::Places;
use russmd_core::lines::Lines;
use russmd_core::text::Format;
use russmd_core::vault::{self, Saved};
use russmd_core::{Result, lang, note, note_board, outside};
use russmd_core::{clip, daily, todo};

use crate::session::Session;
use crate::versions;

/// Writes to notes that no window has open: a note being put away as the window moves on
/// from it, and a capture added to today's note while another note is on show.
///
/// Such a write has no [`Document`] to mark as busy, so it is listed here for as long as
/// it runs. Whatever is about to read or write the same file waits for it first. That
/// keeps the app's own writes to one file in the order they were asked for: a capture
/// made a moment after leaving today's note is added to the note as it was put away, and
/// the putting away never meets the capture as a change it did not make.
#[derive(Default)]
pub struct InFlight {
    writes: Vec<(PathBuf, async_channel::Receiver<()>)>,
}

impl Global for InFlight {}

/// A write listed in [`InFlight`]. It is over when this is dropped.
pub struct Write {
    _over: async_channel::Sender<()>,
}

impl InFlight {
    fn list(&mut self, path: PathBuf) -> Write {
        self.writes.retain(|(_, over)| !over.is_closed());
        let (sender, over) = async_channel::bounded(1);
        self.writes.push((path, over));
        Write { _over: sender }
    }

    fn waiting_for(&mut self, path: &Path) -> Vec<async_channel::Receiver<()>> {
        self.writes.retain(|(_, over)| !over.is_closed());
        self.writes
            .iter()
            .filter(|(written, _)| written == path)
            .map(|(_, over)| over.clone())
            .collect()
    }

    /// The same for the writes to every file directly in `folder`: a new note there is not to
    /// be given a name that one of them is about to take.
    pub fn settled_in(folder: &Path, cx: &mut App) -> impl Future<Output = ()> + Send + use<> {
        let flight = cx.default_global::<InFlight>();
        flight.writes.retain(|(_, over)| !over.is_closed());
        let writes: Vec<_> = flight
            .writes
            .iter()
            .filter(|(written, _)| written.parent() == Some(folder))
            .map(|(_, over)| over.clone())
            .collect();
        async move {
            for over in writes {
                let _ = over.recv().await;
            }
        }
    }

    /// Lists a write to the file at `path` that is about to begin. Keep what is returned
    /// until the write is over.
    pub fn begin(path: PathBuf, cx: &mut App) -> Write {
        cx.default_global::<InFlight>().list(path)
    }

    /// Lists writes to several files that are about to begin, as one job. Keep what is
    /// returned until all of them are over.
    pub fn begin_many(paths: impl IntoIterator<Item = PathBuf>, cx: &mut App) -> Write {
        let flight = cx.default_global::<InFlight>();
        flight.writes.retain(|(_, over)| !over.is_closed());
        let (sender, over) = async_channel::bounded(1);
        flight
            .writes
            .extend(paths.into_iter().map(|path| (path, over.clone())));
        Write { _over: sender }
    }

    /// Ends when every write to the file at `path` that was listed before this call is
    /// over. Call it before [`InFlight::begin`] for the same file, or it waits for itself.
    pub fn settled(path: &Path, cx: &mut App) -> impl Future<Output = ()> + Send + use<> {
        let writes = cx.default_global::<InFlight>().waiting_for(path);
        async move {
            for over in writes {
                // Nothing is ever sent: the channel closes when the write is dropped.
                let _ = over.recv().await;
            }
        }
    }
}

/// What became of a capture: nothing to say, or why it could not be saved, as a sentence.
pub type Outcome = std::result::Result<(), SharedString>;

/// A message from `core` as a sentence, for the sheet, a callout or the capture panel.
pub fn sentence(error: &russmd_core::Error) -> SharedString {
    let message = error.to_string();
    let mut characters = message.chars();
    match characters.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), characters.as_str()).into(),
        None => message.into(),
    }
}

/// The same in a line short enough for the capture panel's footer: what could not be done
/// to which file and the system's reason, without the folder the file is in. The whole
/// of it goes to standard error.
pub fn brief(error: &russmd_core::Error) -> SharedString {
    match error {
        russmd_core::Error::Io {
            action,
            path,
            source,
        } => {
            // `core` says "write"; to the person at the keyboard it is saving.
            let action = match *action {
                "write" | "replace" => "save",
                other => other,
            };
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string());
            let reason = source.to_string();
            let reason = reason.split(" (os error").next().unwrap_or_default();
            lang::notices::could_not_with_reason(action, &name, reason).into()
        }
        other => sentence(other),
    }
}

/// Adds a capture to the daily note for the day of `when`, in the notes folder `root`,
/// when no window has that note open. It runs off the main thread, after any write to
/// the same file that is already under way, and is itself listed until it is over. What
/// comes back says when it is done.
pub fn capture_to_file(
    root: PathBuf,
    when: LocalTime,
    typed: String,
    cx: &mut App,
) -> async_channel::Receiver<Outcome> {
    let (told, outcome) = async_channel::bounded(1);
    let days = Session::global(cx).settings.days(&root);
    let path = root.join(daily::rel(&days.folder, when.date));
    let history = versions::of(&root, cx);
    let before = InFlight::settled(&path, cx);
    let write = InFlight::begin(path, cx);
    cx.background_spawn(async move {
        before.await;
        let done = history::writing(&history, By::You, || {
            daily::capture(&root, &days, when, &typed)
        })
        .map(|_| ())
        .map_err(|error| {
            eprintln!("russmd: {error}");
            brief(&error)
        });
        drop(write);
        let _ = told.try_send(done);
    })
    .detach();
    outcome
}

/// Adds items, one a line, to the Todo section of the daily note for `date`, off the
/// main thread (the plan, section 3.14).
pub fn todo_to_file(
    root: PathBuf,
    date: russmd_core::dates::Date,
    typed: String,
    cx: &mut App,
) -> async_channel::Receiver<Outcome> {
    let (told, outcome) = async_channel::bounded(1);
    let days = Session::global(cx).settings.days(&root);
    let path = root.join(daily::rel(&days.folder, date));
    let history = versions::of(&root, cx);
    let before = InFlight::settled(&path, cx);
    let write = InFlight::begin(path, cx);
    cx.background_spawn(async move {
        before.await;
        let done = history::writing(&history, By::You, || todo::add(&root, &days, date, &typed))
            .map(|_| ())
            .map_err(|error| {
                eprintln!("russmd: {error}");
                brief(&error)
            });
        drop(write);
        let _ = told.try_send(done);
    })
    .detach();
    outcome
}

/// What to change about an item of a note.
pub enum TodoChange {
    /// Tick it, or clear it.
    Done(bool),
    /// Change the day it is due, or how often it comes round.
    Plan(russmd_core::todo::Plan),
    /// Put it in another column of the board.
    Move(russmd_core::board::Column),
}

impl TodoChange {
    /// What Undo calls it.
    pub fn name(&self) -> &'static str {
        match self {
            TodoChange::Done(true) => lang::common::mark_as_done(),
            TodoChange::Done(false) => lang::todos::mark_as_not_done(),
            TodoChange::Plan(plan) => plan.name(),
            TodoChange::Move(_) => lang::todos::change_status(),
        }
    }
}

/// How a change to an item ended: the lines of its note that were changed, if any were, or
/// what went wrong.
pub type TodoChanged = std::result::Result<Option<Lines>, SharedString>;

/// Changes an item in a note that is not open, off the main thread. The item is found by
/// the line its box is on and its text, as the Todo view listed it.
pub fn change_todo_in_file(
    root: PathBuf,
    rel: PathBuf,
    line: usize,
    text: String,
    change: TodoChange,
    cx: &mut App,
) -> async_channel::Receiver<TodoChanged> {
    let (told, outcome) = async_channel::bounded(1);
    let path = match vault::resolve(&root, &rel) {
        Ok(path) => path,
        Err(error) => {
            let _ = told.try_send(Err(brief(&error)));
            return outcome;
        }
    };
    let today = Session::global(cx).clock.today();
    let history = versions::of(&root, cx);
    let before = InFlight::settled(&path, cx);
    let write = InFlight::begin(path.clone(), cx);
    cx.background_spawn(async move {
        before.await;
        let done = history::writing(&history, By::You, || match change {
            TodoChange::Done(done) => todo::set(&path, &text, line, done, today),
            TodoChange::Plan(plan) => todo::set_plan(&path, &text, line, plan, today),
            TodoChange::Move(to) => todo::set_column(&path, &text, line, &to, today),
        })
        .map_err(|error| {
            eprintln!("russmd: {error}");
            brief(&error)
        });
        drop(write);
        let _ = told.try_send(done);
    })
    .detach();
    outcome
}

/// How giving each of some notes a status ended.
pub type Statuses = Vec<(PathBuf, TodoChanged)>;

/// Gives notes that are not open a status, or takes it away, off the main thread and one after
/// another.
pub fn set_statuses(
    root: PathBuf,
    notes: Vec<PathBuf>,
    to: Option<String>,
    cx: &mut App,
) -> async_channel::Receiver<Statuses> {
    let (told, outcome) = async_channel::bounded(1);
    let history = versions::of(&root, cx);
    let jobs: Vec<_> = notes
        .into_iter()
        .map(|rel| {
            let path = vault::resolve(&root, &rel).map_err(|error| brief(&error));
            let begun = path.map(|path| {
                let before = InFlight::settled(&path, cx);
                let write = InFlight::begin(path.clone(), cx);
                (path, before, write)
            });
            (rel, begun)
        })
        .collect();
    cx.background_spawn(async move {
        let mut done = Statuses::new();
        for (rel, begun) in jobs {
            let set = match begun {
                Ok((path, before, write)) => {
                    before.await;
                    let set = history::writing(&history, By::You, || {
                        note_board::set_status(&path, to.as_deref())
                    });
                    drop(write);
                    set.map_err(|error| {
                        eprintln!("russmd: {error}");
                        brief(&error)
                    })
                }
                Err(problem) => Err(problem),
            };
            done.push((rel, set));
        }
        let _ = told.try_send(done);
    })
    .detach();
    outcome
}

/// How saving a new note ended: the note's path inside the notes folder, or what went
/// wrong. No path means there was nothing to save.
pub type NewNote = std::result::Result<Option<PathBuf>, SharedString>;

/// Saves a capture as a new note in `Inbox/`, off the main thread. With a title the note
/// begins with it and is named after it.
pub fn capture_to_inbox(
    root: PathBuf,
    title: String,
    typed: String,
    cx: &mut App,
) -> async_channel::Receiver<NewNote> {
    let (told, outcome) = async_channel::bounded(1);
    cx.background_spawn(async move {
        let done = daily::capture_to_inbox_titled(&root, &title, &typed).map_err(|error| {
            eprintln!("russmd: {error}");
            brief(&error)
        });
        let _ = told.try_send(done);
    })
    .detach();
    outcome
}

/// Puts the card for an address that was captured into the note at `rel`, off the main
/// thread, when no window has that note open. What goes wrong is only said on standard
/// error: the address is in the note, which is what was pasted.
pub fn card_to_file(root: PathBuf, rel: PathBuf, link: clip::Link, card: clip::Clip, cx: &mut App) {
    let path = root.join(&rel);
    let today = Session::global(cx).clock.today();
    let history = versions::of(&root, cx);
    let before = InFlight::settled(&path, cx);
    let write = InFlight::begin(path, cx);
    cx.background_spawn(async move {
        before.await;
        let done = history::writing(&history, By::You, || {
            card.put_in_file(&link, &root, &rel, today)
        });
        if let Err(error) = done {
            eprintln!("russmd: {error}");
        }
        drop(write);
    })
    .detach();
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

/// What a document is: a note, or a markdown file from elsewhere (the plan, section
/// 3.35).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// A note, by its path inside the notes folder.
    Note(PathBuf),
    /// A file outside it, by its full path.
    File(PathBuf),
}

impl Place {
    /// The note's path, if it is one. Everything that only a note has (its name following
    /// its title, earlier versions, links, images in `assets/`) asks this.
    pub fn note(&self) -> Option<&Path> {
        match self {
            Place::Note(rel) => Some(rel),
            Place::File(_) => None,
        }
    }

    /// What tells this document from any other. Joined to the notes folder it is the
    /// file on the disk, a note or not, since a full path replaces what it is joined to.
    pub fn key(&self) -> &Path {
        match self {
            Place::Note(path) | Place::File(path) => path,
        }
    }
}

/// The open note, as the workspace tracks it on the main thread.
pub struct Document {
    pub place: Place,
    pub disk: SharedDisk,
    /// The file's contents when last read or written: the workspace's copy.
    pub on_disk: String,
    /// The byte order mark and line endings to save with.
    pub format: Format,
    /// There is no file yet: nothing has been written in the note, and its first save makes
    /// it. `on_disk` is what the note begins with.
    pub unwritten: bool,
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
    /// The note has been written since it was opened, so what it holds when it is left
    /// is kept as a version.
    pub written: bool,
    /// The edit waiting to be saved is one to be told apart in the note's history.
    pub apart: Option<Apart>,
    /// The last time the whole text was put back, so that Undo takes it back wherever the
    /// keyboard is, and Redo puts it back again.
    pub restored: Option<Restored>,
}

/// What the note said before an earlier version was put back, and after.
pub struct Restored {
    pub before: SharedString,
    pub after: SharedString,
}

/// An edit that is a step of its own in a note's history, such as putting an earlier
/// version back.
#[derive(Clone, Debug)]
pub struct Apart {
    pub by: By,
    /// What the file would have held before it.
    pub before: String,
}

impl Document {
    pub fn new(place: Place, on_disk: String, format: Format, text: &str) -> Self {
        Document {
            disk: SharedDisk::new(place.key().to_path_buf(), on_disk.clone()),
            place,
            on_disk,
            format,
            unwritten: false,
            dirty: false,
            revision: 0,
            busy: false,
            check_disk: false,
            title: note::title(text),
            retitled: false,
            written: false,
            apart: None,
            restored: None,
        }
    }

    /// The title the file name should follow, if it should: the title was edited here,
    /// gives a name, and the note is neither a daily note nor a template.
    pub fn title_to_follow(&self, places: Places, text: &str) -> Option<String> {
        let note = self.place.note()?;
        if !self.retitled || !vault::follows_title(places, note) {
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

/// Saves a file from outside the notes folder (the plan, section 3.35), unless it has
/// changed or gone. With `remake` it is written whatever is there, and made if it is not.
pub fn save_outside(disk: &SharedDisk, contents: &str, remake: bool) -> Result<outside::Saved> {
    let mut disk = disk.hold();
    let expected = (!remake).then_some(disk.contents.as_str());
    let saved = outside::save(&disk.rel, contents, expected)?;
    if saved == outside::Saved::Written {
        disk.contents = contents.to_owned();
    }
    Ok(saved)
}

/// As [`save`], with what the note held kept in its history. An edit that is a step of its
/// own is saved after what was typed before it, so that both are there.
pub fn save_keeping(
    root: &Path,
    disk: &SharedDisk,
    contents: &str,
    apart: Option<Apart>,
    history: &History,
) -> Result<Saved> {
    let Some(apart) = apart else {
        return history::writing(history, By::You, || save(root, disk, contents));
    };
    let saved = history::writing(history, By::You, || save(root, disk, &apart.before))?;
    if saved != Saved::Written {
        return Ok(saved);
    }
    history::writing(history, apart.by, || save(root, disk, contents))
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

/// Runs `job` with where the note is and what its file holds, after any job that is still
/// writing it, and keeps any other job off the note until it is done. A job that moves
/// the note, or writes it, says so in what it is given.
pub fn holding<T>(disk: &SharedDisk, job: impl FnOnce(&mut Disk) -> T) -> T {
    job(&mut disk.hold())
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

    use russmd_core::{dates, text};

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

    /// What the workspace does with a capture for the note it has open: the entry is
    /// added to the editor's text, unsaved edits and all, and that text is saved through
    /// the note's own save.
    fn capture_into_open_note(
        root: &Path,
        disk: &SharedDisk,
        format: Format,
        editor: &mut String,
        typed: &str,
    ) -> std::result::Result<Saved, Box<dyn std::error::Error>> {
        let entry = daily::entry(editor, when()?, typed).ok_or("nothing was typed")?;
        editor.push_str(&entry);
        Ok(save(root, disk, &text::encode(editor, format))?)
    }

    #[test]
    fn a_version_put_back_is_a_step_of_its_own_after_what_was_typed() -> Test {
        let dir = tempfile::tempdir()?;
        let (root, data) = (dir.path().join("notes"), dir.path().join("data"));
        fs::create_dir_all(&root)?;
        fs::write(root.join("Plan.md"), "one")?;
        let rel = PathBuf::from("Plan.md");
        let history = History::new(&data, &root);
        let disk = SharedDisk::new(rel.clone(), "one".to_owned());
        assert_eq!(
            save_keeping(&root, &disk, "two", None, &history)?,
            Saved::Written
        );
        // "three" was typed and not saved when "one" was put back.
        let apart = Apart {
            by: By::Restore,
            before: "three".to_owned(),
        };
        save_keeping(&root, &disk, "one", Some(apart), &history)?;
        assert_eq!(fs::read_to_string(root.join("Plan.md"))?, "one");
        let versions = history.versions(&rel)?;
        let kept: Vec<String> = versions
            .iter()
            .map(|version| history.read(&rel, &version.id))
            .collect::<Result<_>>()?;
        assert_eq!(kept, ["three", "one"]);
        assert_eq!(versions[0].by, Some(By::Restore));
        assert_eq!(versions[1].by, Some(By::You));
        Ok(())
    }

    #[test]
    fn a_capture_into_the_open_note_keeps_unsaved_edits_and_makes_no_conflict() -> Test {
        let dir = tempfile::tempdir()?;
        let day = when()?.date;
        let rel = daily::rel("Daily", day);
        daily::ensure(dir.path(), "Daily", day)?;
        let path = dir.path().join(&rel);
        let on_disk = fs::read_to_string(&path)?;
        let (mut editor, format) = text::decode(&on_disk);
        let disk = SharedDisk::new(rel, on_disk);

        // Typed, and not saved yet, when the capture arrives.
        editor.push_str("Half a thought");
        let saved = capture_into_open_note(dir.path(), &disk, format, &mut editor, "Call Sam.")?;
        assert_eq!(saved, Saved::Written);
        assert_eq!(
            fs::read_to_string(&path)?,
            "# Saturday 19 December 2026\n\n## Todo\n\nHalf a thought\n\n## 09:05\n\nCall Sam."
        );

        // The typing goes on and is saved as usual: the save compares with what the
        // capture's save wrote, so it is not taken for a change from outside.
        editor.push_str(" Then lunch.");
        assert_eq!(
            save(dir.path(), &disk, &text::encode(&editor, format))?,
            Saved::Written
        );
        // A second capture, and still one file in the folder.
        capture_into_open_note(dir.path(), &disk, format, &mut editor, "Buy milk.")?;
        assert_eq!(
            fs::read_to_string(&path)?,
            "# Saturday 19 December 2026\n\n## Todo\n\nHalf a thought\n\n## 09:05\n\nCall Sam. Then \
             lunch.\n\n## 09:05\n\nBuy milk."
        );
        assert_eq!(names(&dir.path().join("Daily")), ["2026-12-19.md"]);
        Ok(())
    }

    #[test]
    fn a_capture_into_the_open_note_keeps_its_line_endings() -> Test {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("Daily/2026-12-19.md");
        fs::create_dir_all(dir.path().join("Daily"))?;
        let on_disk = "\u{feff}---\r\na: 1\r\n---\r\n# Saturday\r\n";
        fs::write(&path, on_disk)?;
        let (mut editor, format) = text::decode(on_disk);
        let disk = SharedDisk::new("Daily/2026-12-19.md".into(), on_disk.into());
        capture_into_open_note(dir.path(), &disk, format, &mut editor, "One\nTwo")?;
        assert_eq!(
            fs::read_to_string(&path)?,
            "\u{feff}---\r\na: 1\r\n---\r\n# Saturday\r\n\r\n## 09:05\r\n\r\nOne\r\nTwo\r\n"
        );
        Ok(())
    }

    #[test]
    fn a_capture_after_a_note_is_put_away_is_added_to_what_was_put_away() -> Test {
        // The workspace has left today's note with unsaved edits; the putting away and
        // the capture are run one after the other (see `InFlight`).
        let dir = tempfile::tempdir()?;
        let day = when()?.date;
        daily::ensure(dir.path(), "Daily", day)?;
        let path = dir.path().join(daily::rel("Daily", day));
        let on_disk = fs::read_to_string(&path)?;
        let disk = SharedDisk::new(daily::rel("Daily", day), on_disk.clone());
        let edited = format!("{on_disk}Unsaved when the window moved on.\n");
        let done = put_away(dir.path(), &disk, Some(&edited), None, when()?)?;
        assert_eq!(done, PutAway::default());
        daily::capture(dir.path(), "Daily", when()?, "From the panel.")?;
        assert_eq!(
            fs::read_to_string(&path)?,
            format!("{edited}\n## 09:05\n\nFrom the panel.\n")
        );
        assert_eq!(names(&dir.path().join("Daily")), ["2026-12-19.md"]);
        Ok(())
    }

    #[test]
    fn a_write_is_listed_until_it_is_over() {
        let mut in_flight = InFlight::default();
        let today = PathBuf::from("/notes/Daily/2026-12-19.md");
        let other = PathBuf::from("/notes/Plan.md");
        let first = in_flight.list(today.clone());
        let second = in_flight.list(today.clone());
        let _third = in_flight.list(other.clone());
        assert_eq!(in_flight.waiting_for(&today).len(), 2);
        assert_eq!(in_flight.waiting_for(&other).len(), 1);
        drop(first);
        assert_eq!(in_flight.waiting_for(&today).len(), 1);
        drop(second);
        assert!(in_flight.waiting_for(&today).is_empty());
        assert_eq!(in_flight.waiting_for(&other).len(), 1);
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
        holding(&disk, |disk| {
            disk.rel = PathBuf::from("Jobs/Clients/Sam.md");
            vault::rename_folder(dir.path(), Path::new("Work"), "Jobs")
        })?;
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
            Place::Note("Inbox/Untitled.md".into()),
            "# ".into(),
            Format::default(),
            "# ",
        );
        assert_eq!(document.title, None);
        assert_eq!(
            document.title_to_follow(Places::default(), "# Shopping"),
            None
        );
        document.retitled = true;
        assert_eq!(
            document
                .title_to_follow(Places::default(), "# Shopping")
                .as_deref(),
            Some("Shopping")
        );
        // A title that gives no file name is not followed.
        assert_eq!(document.title_to_follow(Places::default(), "# /"), None);
        assert_eq!(document.title_to_follow(Places::default(), ""), None);

        let mut daily = Document::new(
            Place::Note("Daily/2026-12-19.md".into()),
            "# Saturday\n".into(),
            Format::default(),
            "# Saturday\n",
        );
        daily.retitled = true;
        assert_eq!(
            daily.title_to_follow(Places::default(), "# A better Saturday\n"),
            None
        );

        // A file from elsewhere keeps its name, whatever its heading says.
        let mut outside = Document::new(
            Place::File("/work/README.md".into()),
            "# Old\n".into(),
            Format::default(),
            "# Old\n",
        );
        outside.retitled = true;
        assert_eq!(outside.title_to_follow(Places::default(), "# New\n"), None);
    }
}

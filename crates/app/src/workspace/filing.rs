//! What moves, renames, copies and deletes notes and folders, and what takes it back (the
//! plan, section 3.5).
//!
//! Every such change is a [`Job`]. Jobs run one at a time and in the order they were asked
//! for, each off the main thread, and one that depends on where the notes are waits until
//! the last one's links have been rewritten and the folder has been read again. So several
//! notes can be moved at once, and `⌘Z` can follow a move at once, without a link being
//! looked for under a name the note no longer has.
//!
//! What a job did is kept as a [`Step`], from which the way back can be worked out: a note
//! goes back where it was, something deleted is put back from the app's Trash, a copy goes
//! to the Trash. Taking a step back is a step too, which is what Redo takes back. The
//! steps are kept in memory only and are forgotten when the app quits.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use gpui_kit::{
    AppContext, Context, SharedString, Task, Window,
    component::input::{Redo, Undo},
};
use russmd_core::deleted::Trash;
use russmd_core::history::{self, By};
use russmd_core::index::Index;
use russmd_core::retag::Retag;
use russmd_core::vault::Saved;
use russmd_core::{Error, Result, images, library, link, note, template, text, vault};

use super::linking::Moved;
use super::{Selection, SheetState, Workspace, is_within, trashed};
use crate::document::{self, Disk, InFlight};
use crate::note_window;
use crate::notices::{self, Level};
use crate::pins;
use crate::versions;

/// How many steps can be taken back.
const STEPS: usize = 50;
/// How often a job that is waiting looks again, and how long it waits at most: a folder
/// that cannot be read again must not stop everything.
pub(super) const LOOK_AGAIN: Duration = Duration::from_millis(15);
const WAIT_AT_MOST: Duration = Duration::from_secs(5);

/// Something asked for.
#[derive(Clone, Debug)]
pub(super) enum Job {
    MoveNotes {
        notes: Vec<PathBuf>,
        folder: PathBuf,
    },
    MoveFolder {
        folder: PathBuf,
        into: PathBuf,
    },
    RenameNote {
        note: PathBuf,
        title: String,
    },
    RenameFolder {
        folder: PathBuf,
        name: String,
    },
    Duplicate {
        notes: Vec<PathBuf>,
    },
    TrashNotes {
        notes: Vec<PathBuf>,
    },
    TrashFolder {
        folder: PathBuf,
    },
    /// A tag renamed, or taken out. `edits` has what each of `notes` held when it was gone
    /// through, and what it is to hold.
    Retag {
        retag: Retag,
        notes: Vec<PathBuf>,
        edits: Vec<(String, String)>,
    },
    Undo,
    Redo,
}

impl Job {
    /// What the Edit menu calls it after "Undo" and "Redo".
    fn name(&self) -> &'static str {
        match self {
            Job::MoveNotes { .. } | Job::MoveFolder { .. } => "Move",
            Job::RenameNote { .. } | Job::RenameFolder { .. } => "Rename",
            Job::Duplicate { .. } => "Duplicate",
            Job::TrashNotes { .. } | Job::TrashFolder { .. } => "Move to Trash",
            Job::Retag { retag, .. } if retag.adds() => "Add Tag",
            Job::Retag { retag, .. } if retag.to().is_some() => "Rename Tag",
            Job::Retag { .. } => "Remove Tag",
            Job::Undo | Job::Redo => "",
        }
    }

    /// The paths it names.
    fn paths(&mut self) -> &mut [PathBuf] {
        match self {
            Job::MoveNotes { notes, .. }
            | Job::Duplicate { notes }
            | Job::TrashNotes { notes }
            | Job::Retag { notes, .. } => notes,
            Job::RenameNote { note, .. } => std::slice::from_mut(note),
            Job::MoveFolder { folder, .. }
            | Job::RenameFolder { folder, .. }
            | Job::TrashFolder { folder } => std::slice::from_mut(folder),
            Job::Undo | Job::Redo => &mut [],
        }
    }
}

/// One thing that was done to one note or folder. `to` and `rel` are where it is now, and
/// follow it as it goes on being moved.
#[derive(Clone, Debug, PartialEq)]
enum Change {
    Moved {
        from: PathBuf,
        to: PathBuf,
        folder: bool,
    },
    /// The line that holds the title went from `was` to `line`, and the file with it.
    Retitled {
        from: PathBuf,
        to: PathBuf,
        was: Option<String>,
        line: Option<String>,
    },
    /// In the app's Trash, as the entry `id`.
    Trashed {
        id: String,
        rel: PathBuf,
        folder: bool,
        /// The notes that were pinned, which are pinned again when it comes back.
        pins: Vec<PathBuf>,
    },
    /// In the notes folder, where it was not: a copy, or something put back.
    Arrived { rel: PathBuf, folder: bool },
    /// The whole file went from `was` to `now`.
    Rewritten {
        rel: PathBuf,
        was: String,
        now: String,
    },
}

/// What one job did.
#[derive(Clone, Debug, PartialEq)]
struct Step {
    name: &'static str,
    /// The tag that was renamed, for the list of its notes to follow.
    retag: Option<Retag>,
    changes: Vec<Change>,
}

/// What is waiting to be done, and what has been.
#[derive(Default)]
pub(super) struct Filing {
    waiting: VecDeque<Job>,
    running: bool,
    /// A job has begun: what else writes files in the notes folder waits for it.
    doing: bool,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// Counts what the app has changed on the disk, and how far the index has got with
    /// reading it: it is up to date when it has read the latest.
    changed: u64,
    read: u64,
    /// The notes whose links are being rewritten now, as jobs.
    relinking: usize,
    /// A note to bring into sight once the list has been read again: it is new there, or
    /// may have another place.
    pub(super) reveal: Option<PathBuf>,
    /// The tag that was renamed last, until the index has read the notes again: the list
    /// that was of the old one is then of the new.
    retagged: Option<Retag>,
}

/// Where a path that was at `from`, or in it, is now.
pub(super) fn followed(path: &Path, from: &Path, to: &Path) -> Option<PathBuf> {
    let inside = path.strip_prefix(from).ok()?;
    Some(if inside.as_os_str().is_empty() {
        to.to_path_buf()
    } else {
        to.join(inside)
    })
}

impl Filing {
    /// What Undo and Redo would take back.
    pub(super) fn names(&self) -> (Option<&'static str>, Option<&'static str>) {
        let name = |steps: &[Step]| steps.last().map(|step| step.name);
        (name(&self.undo), name(&self.redo))
    }

    /// Whether a job is being done now. One that is waiting is not.
    pub(super) fn is_doing(&self) -> bool {
        self.doing
    }

    /// Whether the notes folder has been read since the app last changed it.
    pub(super) fn is_up_to_date(&self) -> bool {
        self.read >= self.changed
    }

    /// How far a reading of the folder that begins now will have got.
    pub(super) fn reading(&self) -> u64 {
        self.changed
    }

    pub(super) fn has_read(&mut self, reading: u64) {
        self.read = self.read.max(reading);
    }

    pub(super) fn relinking(&mut self) {
        self.relinking += 1;
    }

    pub(super) fn relinked(&mut self) {
        self.relinking = self.relinking.saturating_sub(1);
    }

    /// Something has a new path: what is waiting and what could be taken back name it by
    /// that. A note is a path like any other here; nothing is inside it.
    pub(super) fn follow(&mut self, from: &Path, to: &Path) {
        let follow = |path: &mut PathBuf| {
            if let Some(now) = followed(path, from, to) {
                *path = now;
            }
        };
        for job in &mut self.waiting {
            job.paths().iter_mut().for_each(follow);
        }
        for step in self.undo.iter_mut().chain(&mut self.redo) {
            for change in &mut step.changes {
                match change {
                    Change::Moved {
                        from: back, to: at, ..
                    } => {
                        let name = at.file_name().map(ToOwned::to_owned);
                        let itself = at.as_path() == from;
                        follow(at);
                        // Renamed since it was moved: it goes back with the name it has.
                        if itself
                            && at.file_name() != name.as_deref()
                            && let Some(name) = at.file_name()
                        {
                            back.set_file_name(name);
                        }
                        follow(back);
                    }
                    Change::Retitled {
                        from: back, to: at, ..
                    } => {
                        follow(at);
                        follow(back);
                    }
                    Change::Arrived { rel, .. } | Change::Rewritten { rel, .. } => follow(rel),
                    // It is not in the notes folder.
                    Change::Trashed { .. } => {}
                }
            }
        }
    }

    /// What can no longer be put back, because it is not in the Trash any more, is not
    /// offered.
    pub(super) fn only_in_trash(&mut self, there: impl Fn(&str) -> bool) {
        for steps in [&mut self.undo, &mut self.redo] {
            for step in steps.iter_mut() {
                step.changes
                    .retain(|change| !matches!(change, Change::Trashed { id, .. } if !there(id)));
            }
            steps.retain(|step| !step.changes.is_empty());
        }
    }

    /// The tag that was renamed last. It is let go of once the index is up to date.
    pub(super) fn retagged(&mut self) -> Option<Retag> {
        if self.read >= self.changed {
            self.retagged.take()
        } else {
            self.retagged.clone()
        }
    }

    fn keep(steps: &mut Vec<Step>, step: Step) {
        if step.changes.is_empty() {
            return;
        }
        if steps.len() == STEPS {
            steps.remove(0);
        }
        steps.push(step);
    }
}

/// Which way a job goes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    Forward,
    Back,
    Again,
}

/// One piece of a job, for the thread that does it.
enum Act {
    MoveNote {
        note: PathBuf,
        folder: PathBuf,
    },
    MoveFolder {
        folder: PathBuf,
        into: PathBuf,
    },
    NameFolder {
        folder: PathBuf,
        name: String,
    },
    Retitle {
        note: PathBuf,
        title: String,
    },
    /// The open note, whose text the editor has: what to write, and where the file goes
    /// if that is not for the title to say.
    RetitleOpen {
        note: PathBuf,
        whole: String,
        was: Option<String>,
        line: Option<String>,
        to: Option<PathBuf>,
    },
    Duplicate {
        note: PathBuf,
    },
    Discard {
        rel: PathBuf,
        folder: bool,
        /// Whether the note may be read for its images: one that has not been downloaded
        /// is not, since that would fetch it.
        read: bool,
        pins: Vec<PathBuf>,
    },
    PutBack {
        id: String,
        rel: PathBuf,
        folder: bool,
        pins: Vec<PathBuf>,
    },
    PlaceBack {
        from: PathBuf,
        to: PathBuf,
        folder: bool,
    },
    TitleBack {
        note: PathBuf,
        expected: Option<String>,
        line: Option<String>,
        to: PathBuf,
    },
    /// Puts `now` in a file that holds `was`. `retag` is how one came from the other, for
    /// a note whose text has moved on in the editor.
    Rewrite {
        note: PathBuf,
        was: String,
        now: String,
        retag: Option<Retag>,
    },
    /// The same for the open note, whose text the editor already has.
    RewriteOpen {
        note: PathBuf,
        was: String,
        now: String,
    },
}

impl Act {
    /// What it is about to take out of the notes folder.
    fn takes(&self) -> Option<&Path> {
        match self {
            Act::Discard { rel, .. } => Some(rel),
            _ => None,
        }
    }

    /// What it writes, moves or reads, other than by taking it away.
    fn touches(&self) -> Option<&Path> {
        match self {
            Act::MoveNote { note, .. }
            | Act::Retitle { note, .. }
            | Act::RetitleOpen { note, .. }
            | Act::Duplicate { note }
            | Act::Rewrite { note, .. }
            | Act::RewriteOpen { note, .. }
            | Act::TitleBack { note, .. } => Some(note),
            Act::MoveFolder { folder, .. } | Act::NameFolder { folder, .. } => Some(folder),
            Act::PlaceBack { from, .. } => Some(from),
            Act::Discard { .. } | Act::PutBack { .. } => None,
        }
    }
}

/// What the acts are done with.
struct Tools {
    root: PathBuf,
    bin: Trash,
    index: Arc<Index>,
    /// The text of the open note as it is being typed, which the index may not have yet.
    open_text: Option<String>,
    now: SystemTime,
    /// The folder saved links are in.
    links: PathBuf,
    /// The folder templates are in.
    templates: String,
}

/// What came of a job.
#[derive(Default)]
struct Outcome {
    changes: Vec<Change>,
    /// Pins to put back, of what was put back.
    pins: Vec<PathBuf>,
    problems: Vec<Error>,
    /// The folders that went there, which leave their icons and descriptions behind.
    lost: Vec<PathBuf>,
    /// The saved links among what was put back, which are not notes to show.
    links: Vec<PathBuf>,
    /// What was put back: the entry it was in the Trash, and where it is.
    back: Vec<(String, PathBuf)>,
    /// What went to the Finder's Trash, by name.
    to_finder: Vec<String>,
    /// What was put back under another name: where it was, and where it is.
    renamed: Vec<(PathBuf, PathBuf, bool)>,
    /// What the open note's file holds, if it was written.
    wrote: Option<String>,
    /// The notes that were not rewritten: something else had changed them, or they could
    /// not be written.
    moved_on: Vec<PathBuf>,
    failed: Vec<PathBuf>,
}

impl Outcome {
    /// What has another path, from where it was to where it is.
    fn moves(&self) -> Vec<(PathBuf, PathBuf)> {
        self.changes
            .iter()
            .filter_map(|change| match change {
                Change::Moved { from, to, .. } | Change::Retitled { from, to, .. }
                    if from != to =>
                {
                    Some((from.clone(), to.clone()))
                }
                _ => None,
            })
            .collect()
    }
}

impl Tools {
    fn run(&self, acts: Vec<Act>, mut disk: Option<&mut Disk>, unsaved: Option<String>) -> Outcome {
        let mut done = Outcome::default();
        // What is being typed goes with the note, so that nothing is lost of what is
        // copied, or put back later.
        if let (Some(disk), Some(unsaved)) = (disk.as_deref_mut(), unsaved)
            && let Err(error) = self.write(disk, &unsaved, &mut done)
        {
            done.problems.push(error);
        }
        let mut gone = Vec::new();
        for act in acts {
            match self.act(act, disk.as_deref_mut(), &mut gone, &mut done) {
                Ok(Some(change)) => {
                    if let (
                        Some(disk),
                        Change::Moved { from, to, .. } | Change::Retitled { from, to, .. },
                    ) = (disk.as_deref_mut(), &change)
                        && let Some(now) = followed(&disk.rel, from, to)
                    {
                        disk.rel = now;
                    }
                    done.changes.push(change);
                }
                Ok(None) => {}
                Err(error) => done.problems.push(error),
            }
        }
        done
    }

    /// Writes the open note, unless something else has changed it.
    fn write(&self, disk: &mut Disk, whole: &str, done: &mut Outcome) -> Result<()> {
        let path = vault::resolve(&self.root, &disk.rel)?;
        match vault::save_note(&path, whole, Some(&disk.contents))? {
            Saved::Written => {
                disk.contents = whole.to_owned();
                done.wrote = Some(whole.to_owned());
                Ok(())
            }
            Saved::Changed { .. } => Err(vault::changed_meanwhile(&path)),
        }
    }

    fn act(
        &self,
        act: Act,
        disk: Option<&mut Disk>,
        gone: &mut Vec<PathBuf>,
        done: &mut Outcome,
    ) -> Result<Option<Change>> {
        let root = &self.root;
        let moved = |from: PathBuf, to: Option<PathBuf>, folder| {
            to.map(|to| Change::Moved { from, to, folder })
        };
        Ok(match act {
            Act::MoveNote { note, folder } => {
                let to = vault::move_note(root, &note, &folder)?;
                moved(note, to, false)
            }
            Act::MoveFolder { folder, into } => {
                let to = vault::move_folder(root, &folder, &into)?;
                moved(folder, to, true)
            }
            Act::NameFolder { folder, name } => {
                let to = vault::rename_folder(root, &folder, &name)?;
                moved(folder, to, true)
            }
            Act::PlaceBack { from, to, folder } => {
                let at = if folder {
                    vault::place_folder(root, &from, &to)?
                } else {
                    vault::place_note(root, &from, &to)?
                };
                moved(from, Some(at), folder)
            }
            // A template's name is its file's, and its heading is left as it is.
            Act::Retitle { note, title } if template::is_template(&self.templates, &note) => {
                let to = vault::rename_file(root, &note, &title)?;
                moved(note, to, false)
            }
            Act::Retitle { note, title } => {
                let retitled = vault::retitle_note(root, &note, &title)?;
                Some(Change::Retitled {
                    from: note,
                    to: retitled.rel,
                    was: retitled.was,
                    line: Some(retitled.line),
                })
            }
            Act::RetitleOpen {
                note,
                whole,
                was,
                line,
                to,
            } => {
                let Some(disk) = disk else {
                    return Ok(None);
                };
                self.write(disk, &whole, done)?;
                let at = match to {
                    Some(to) => vault::place_note(root, &note, &to)?,
                    None => match note::title(&whole) {
                        Some(title) => vault::rename_for_title(root, &note, &title)?
                            .unwrap_or_else(|| note.clone()),
                        None => note.clone(),
                    },
                };
                Some(Change::Retitled {
                    from: note,
                    to: at,
                    was,
                    line,
                })
            }
            Act::TitleBack {
                note,
                expected,
                line,
                to,
            } => {
                let at =
                    vault::put_title_back(root, &note, expected.as_deref(), line.as_deref(), &to)?;
                Some(Change::Retitled {
                    from: note,
                    to: at,
                    was: expected,
                    line,
                })
            }
            Act::Rewrite { note, was, now, .. } => match self.rewrite(&note, &was, &now) {
                Ok(true) => Some(Change::Rewritten {
                    rel: note,
                    was,
                    now,
                }),
                Ok(false) => {
                    done.moved_on.push(note);
                    None
                }
                Err(error) => {
                    eprintln!("russmd: {error}");
                    done.failed.push(note);
                    None
                }
            },
            Act::RewriteOpen { note, was, now } => {
                let Some(disk) = disk else {
                    return Ok(None);
                };
                self.write(disk, &now, done)?;
                Some(Change::Rewritten {
                    rel: note,
                    was,
                    now,
                })
            }
            Act::Duplicate { note } => Some(Change::Arrived {
                rel: vault::duplicate_note(root, &note)?,
                folder: false,
            }),
            Act::Discard {
                rel,
                folder,
                read,
                pins,
            } => {
                let images = if folder {
                    Vec::new()
                } else {
                    self.images_going(&rel, read, gone)
                };
                let discarded = self.bin.discard(root, &rel, &images, self.now)?;
                gone.push(rel.clone());
                done.problems.extend(discarded.problems);
                if discarded.to_finder {
                    done.to_finder.push(stem_of(&rel));
                    if folder {
                        done.lost.push(rel.clone());
                    }
                }
                discarded.id.map(|id| Change::Trashed {
                    id,
                    rel,
                    folder,
                    pins,
                })
            }
            Act::PutBack {
                id,
                rel,
                folder,
                pins,
            } => {
                let back = self.bin.put_back(root, &id)?;
                done.problems.extend(back.problems);
                done.pins.extend(
                    pins.iter()
                        .filter_map(|note| followed(note, &rel, &back.rel)),
                );
                done.back.push((id, back.rel.clone()));
                if !folder && self.is_link(&back.rel) {
                    done.links.push(back.rel.clone());
                }
                if back.rel.file_name() != rel.file_name() {
                    done.renamed.push((rel, back.rel.clone(), folder));
                }
                Some(Change::Arrived {
                    rel: back.rel,
                    folder,
                })
            }
        })
    }

    /// Whether the file at `rel` is a saved link.
    fn is_link(&self, rel: &Path) -> bool {
        rel.starts_with(&self.links)
            && vault::resolve(&self.root, rel)
                .and_then(|path| library::read_note(&path))
                .is_ok_and(|text| link::read(&text, rel).is_some())
    }

    /// Puts `now` in the note, if it still holds `was`. Returns whether it did.
    fn rewrite(&self, note: &Path, was: &str, now: &str) -> Result<bool> {
        let path = vault::resolve(&self.root, note)?;
        // Read first: a note that has gone is not to be made again.
        if vault::read_whole(&self.root, note)? != was {
            return Ok(false);
        }
        Ok(matches!(
            vault::save_note(&path, now, Some(was))?,
            Saved::Written
        ))
    }

    /// The images in `assets/` that go to the Trash with a note: those it shows that no
    /// note left behind mentions (see [`images::going_with`]). `gone` is what has gone
    /// already in the same job.
    fn images_going(&self, rel: &Path, read: bool, gone: &[PathBuf]) -> Vec<PathBuf> {
        let text = read
            .then(|| vault::resolve(&self.root, rel).ok())
            .flatten()
            .and_then(|path| library::read_note(&path).ok());
        let Some(text) = text else {
            return Vec::new();
        };
        let others = self
            .index
            .texts_but(|other| other == rel || gone.iter().any(|gone| gone == other))
            .map(|mut others| {
                others.extend(self.open_text.as_deref());
                others
            });
        images::going_with(&text, rel, others.as_deref())
    }
}

/// A note's or a folder's name, from its path, for when the library has no title for it.
pub(super) fn stem_of(rel: &Path) -> String {
    rel.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}

impl Workspace {
    // ----- The queue -------------------------------------------------------------------

    /// Does `job` when what was asked for before it is done.
    pub(super) fn file(&mut self, job: Job, window: &mut Window, cx: &mut Context<Self>) {
        // Undo is about the last thing done, which is now this.
        if !matches!(job, Job::Undo | Job::Redo)
            && let Some(doc) = self.doc.as_mut()
        {
            doc.restored = None;
        }
        self.filing.waiting.push_back(job);
        if std::mem::replace(&mut self.filing.running, true) {
            return;
        }
        cx.spawn_in(window, async move |this, cx| {
            loop {
                let since = Instant::now();
                loop {
                    let ready = this.read_with(cx, |this, _| this.ready_to_file());
                    match ready {
                        Ok(false) if since.elapsed() < WAIT_AT_MOST => {
                            cx.background_executor().timer(LOOK_AGAIN).await;
                        }
                        Ok(_) => break,
                        Err(_) => return,
                    }
                }
                // A note that was open a moment ago may still be being saved.
                let Ok(saves) = this.update_in(cx, |this, _, cx| {
                    this.filing.doing = true;
                    let root = this.root.clone();
                    let paths = this
                        .filing
                        .waiting
                        .front_mut()
                        .map(|job| job.paths().to_vec());
                    paths
                        .unwrap_or_default()
                        .iter()
                        .map(|path| InFlight::settled(&root.join(path), cx))
                        .collect::<Vec<_>>()
                }) else {
                    return;
                };
                // So may what was typed in a note's own window.
                let Ok(typed) = this.update(cx, |_, cx| note_window::save_all(cx)) else {
                    return;
                };
                for save in typed {
                    save.await;
                }
                for save in saves {
                    save.await;
                }
                let next = this.update_in(cx, |this, window, cx| {
                    let next = this.filing.waiting.pop_front();
                    this.filing.running = next.is_some();
                    this.filing.doing = next.is_some();
                    next.map(|job| this.begin(job, window, cx))
                });
                match next {
                    Ok(Some(job)) => {
                        job.await;
                        let _ = this.update(cx, |this, _| this.filing.doing = false);
                    }
                    _ => return,
                }
            }
        })
        .detach();
    }

    /// Whether the next job can begin. A deletion names no links, so it need not wait for
    /// the folder to have been read again; the open note's lock is enough for it.
    fn ready_to_file(&self) -> bool {
        // A link that is being written may be the one to move, and may get another name.
        if self.saved.is_writing() {
            return false;
        }
        if matches!(
            self.filing.waiting.front(),
            None | Some(Job::TrashNotes { .. } | Job::TrashFolder { .. })
        ) {
            return true;
        }
        let opening = self.open.is_some() && matches!(self.sheet, SheetState::Loading);
        !opening
            && !self.doc.as_ref().is_some_and(|doc| doc.busy)
            && self.filing.relinking == 0
            // Until the first index is made, links are looked for in every note.
            && (!self.indexed || self.filing.read >= self.filing.changed)
    }

    /// The app has changed what is in the notes folder: it is to be read again.
    pub(super) fn disk_changed(&mut self) {
        self.filing.changed += 1;
        self.read_folder_again();
    }

    /// What `⌘Z` and `⇧⌘Z` would take back while no text has the keyboard: an earlier
    /// version put back in the open note, or else what was done to notes and folders.
    pub(super) fn undo_names(
        &self,
        window: &Window,
    ) -> (Option<&'static str>, Option<&'static str>) {
        let filing = self.undo_is_filing(window);
        if !filing && !self.past_has_keyboard(window) {
            return (None, None);
        }
        let (undo, redo) = if filing {
            self.filing.names()
        } else {
            (None, None)
        };
        let restore = |back| self.restore_turned(back).map(|_| "Restore");
        (restore(true).or(undo), restore(false).or(redo))
    }

    /// The text that taking back a restore gives, or doing it again: only while the note
    /// says just what it did after it, or before it.
    fn restore_turned(&self, back: bool) -> Option<SharedString> {
        let put = self.doc.as_ref()?.restored.as_ref()?;
        let (now, then) = if back {
            (&put.after, &put.before)
        } else {
            (&put.before, &put.after)
        };
        (self.text == *now).then(|| then.clone())
    }

    /// Takes a restore back, or does it again. Says whether there was one.
    fn turn_restore(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(then) = self.restore_turned(back) else {
            return false;
        };
        let now = self.text.clone();
        self.edit_to(&now, &then, window, cx);
        true
    }

    /// Whether `⌘Z` is about notes and folders and not about text: the sidebar or the
    /// list has the keyboard, or nothing has it.
    pub(super) fn undo_is_filing(&self, window: &Window) -> bool {
        self.columns.sidebar.is_focused(window)
            || self.columns.list.is_focused(window)
            || self.saved.focus.is_focused(window)
            || (self.focus.is_focused(window) && !matches!(self.sheet, SheetState::Todo))
    }

    pub(super) fn undo_filing(&mut self, _: &Undo, window: &mut Window, cx: &mut Context<Self>) {
        if self.turn_restore(true, window, cx) {
            return;
        }
        self.file(Job::Undo, window, cx);
    }

    pub(super) fn redo_filing(&mut self, _: &Redo, window: &mut Window, cx: &mut Context<Self>) {
        if self.turn_restore(false, window, cx) {
            return;
        }
        self.file(Job::Redo, window, cx);
    }

    // ----- One job ---------------------------------------------------------------------

    fn begin(&mut self, job: Job, window: &mut Window, cx: &mut Context<Self>) -> Task<()> {
        let (name, retag, way, acts) = match job {
            Job::Undo | Job::Redo => {
                let back = matches!(job, Job::Undo);
                let steps = if back {
                    &mut self.filing.undo
                } else {
                    &mut self.filing.redo
                };
                let Some(step) = steps.pop() else {
                    return Task::ready(());
                };
                // The last thing done is the first taken back.
                let acts = step
                    .changes
                    .into_iter()
                    .rev()
                    .map(|change| self.take_back(change, cx))
                    .collect();
                let retag = step.retag.as_ref().and_then(Retag::back);
                let way = if back { Way::Back } else { Way::Again };
                (step.name, retag, way, acts)
            }
            job => {
                let retag = match &job {
                    Job::Retag { retag, .. } => Some(retag.clone()),
                    _ => None,
                };
                (job.name(), retag, Way::Forward, self.acts_for(job, cx))
            }
        };
        let mut moved_on = Vec::new();
        let acts: Vec<Act> = acts
            .into_iter()
            .filter_map(|act| self.with_open_text(act, &mut moved_on, window, cx))
            .collect();
        if acts.is_empty() {
            self.say_tag_left(&moved_on, &[], cx);
            return Task::ready(());
        }
        let by = if acts
            .iter()
            .any(|act| matches!(act, Act::Rewrite { .. } | Act::RewriteOpen { .. }))
        {
            By::Tag
        } else {
            By::You
        };

        let going = |rel: &Path| {
            acts.iter()
                .filter_map(Act::takes)
                .any(|gone| is_within(rel, gone))
        };
        let open_goes = self.open.as_deref().is_some_and(going);
        let picked_go = self.picked.notes.iter().any(|note| going(note));
        // Notes in windows of their own: the window of one that goes is closed, and one that
        // is moved or written saves nothing until it has been.
        note_window::each(going, cx, |alone, window, _| alone.went(window));
        let touched: Vec<PathBuf> = acts
            .iter()
            .filter_map(Act::touches)
            .map(Path::to_path_buf)
            .collect();
        note_window::each(
            |note| touched.iter().any(|touched| is_within(note, touched)),
            cx,
            |alone, _, _| alone.held(),
        );
        let next = (open_goes || picked_go)
            .then(|| self.after_going(going))
            .flatten();
        if let Selection::Folder(selected) = &self.selection
            && going(selected)
        {
            self.selection = Selection::AllNotes;
            self.refresh_list(None, cx);
        }
        if let Selection::Links(link::Place::Collection(shown)) = &self.selection
            && going(shown)
        {
            self.selection = Selection::Links(link::Place::All);
        }

        let encode = |doc: &document::Document, text: &str| text::encode(text, doc.format);
        let text = self.editor.read(cx).value();
        let mut unsaved = None;
        let mut disk = None;
        let mut revision = None;
        if open_goes {
            // Its lock is taken by the job, which so waits for a save that is running: the
            // save cannot put the file back after it has gone.
            if let Some(doc) = self.doc.take() {
                unsaved = doc.dirty.then(|| encode(&doc, &text));
                disk = Some(doc.disk);
            }
            self.close_note(window, cx);
            // The keyboard may have been in the note. The list has it now, so that `⌘Z`
            // brings the note back.
            if !self.columns.sidebar.is_focused(window) {
                if crate::layout::get(cx).list {
                    self.columns.list.focus(window, cx);
                } else {
                    self.focus.focus(window, cx);
                }
            }
        } else if let Some(doc) = self.doc.as_mut()
            && acts
                .iter()
                .filter_map(Act::touches)
                .any(|touched| is_within(doc.place.key(), touched))
        {
            // The open note is moved and written under its own lock, so that a save goes
            // to the new place.
            doc.busy = true;
            revision = Some(doc.revision);
            let copied = acts.iter().any(|act| matches!(act, Act::Duplicate { .. }));
            unsaved = (copied && doc.dirty).then(|| encode(doc, &text));
            disk = Some(doc.disk.clone());
        }
        if picked_go {
            self.forget_picked();
            self.sheet = self.empty_state();
        }
        let tools = Tools {
            root: self.root.clone(),
            bin: self.trashed.bin(),
            index: Arc::clone(&self.index),
            open_text: self.doc.is_some().then(|| text.to_string()),
            now: trashed::moment(cx),
            links: PathBuf::from(&self.links_folder),
            templates: self.templates_folder.clone(),
        };
        let history = versions::of(&self.root, cx);
        let work = cx.background_spawn(async move {
            history::writing(&history, by, || match &disk {
                Some(disk) => document::holding(disk, |disk| tools.run(acts, Some(disk), unsaved)),
                None => tools.run(acts, None, None),
            })
        });
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let mut done = work.await;
            done.moved_on.extend(moved_on);
            let _ = this.update_in(cx, |this, window, cx| {
                // The windows first, so that a note shown next is known to have one.
                let moves = done.moves();
                note_window::each(
                    |note| touched.iter().any(|touched| is_within(note, touched)),
                    cx,
                    |alone, window, cx| {
                        let now = |note: &Path| {
                            moves.iter().find_map(|(from, to)| {
                                let inside = note.strip_prefix(from).ok()?;
                                Some(if inside.as_os_str().is_empty() {
                                    to.clone()
                                } else {
                                    to.join(inside)
                                })
                            })
                        };
                        alone.let_be(now, window, cx);
                    },
                );
                this.filed(name, retag, way, done, revision, next, window, cx);
            });
        })
    }

    fn acts_for(&self, job: Job, cx: &gpui_kit::App) -> Vec<Act> {
        match job {
            Job::MoveNotes { notes, folder } => notes
                .into_iter()
                .map(|note| Act::MoveNote {
                    note,
                    folder: folder.clone(),
                })
                .collect(),
            Job::MoveFolder { folder, into } => vec![Act::MoveFolder { folder, into }],
            Job::RenameNote { note, title } => vec![Act::Retitle { note, title }],
            Job::RenameFolder { folder, name } => vec![Act::NameFolder { folder, name }],
            Job::Duplicate { notes } => notes
                .into_iter()
                .map(|note| Act::Duplicate { note })
                .collect(),
            Job::TrashNotes { notes } => notes
                .into_iter()
                .map(|note| self.discard(note, false, cx))
                .collect(),
            Job::TrashFolder { folder } => vec![self.discard(folder, true, cx)],
            Job::Retag {
                retag,
                notes,
                edits,
            } => notes
                .into_iter()
                .zip(edits)
                .map(|(note, (was, now))| Act::Rewrite {
                    note,
                    was,
                    now,
                    retag: Some(retag.clone()),
                })
                .collect(),
            Job::Undo | Job::Redo => Vec::new(),
        }
    }

    fn discard(&self, rel: PathBuf, folder: bool, cx: &gpui_kit::App) -> Act {
        Act::Discard {
            read: !self.library.note_at(&rel).is_some_and(|note| note.cloud)
                && !self.library.link_at(&rel).is_some_and(|link| link.cloud),
            pins: pins::with(cx, |pins| pins.at(&self.root, &rel)),
            rel,
            folder,
        }
    }

    /// What takes a change back.
    fn take_back(&self, change: Change, cx: &gpui_kit::App) -> Act {
        match change {
            Change::Moved { from, to, folder } => Act::PlaceBack {
                from: to,
                to: from,
                folder,
            },
            Change::Retitled {
                from,
                to,
                was,
                line,
            } => Act::TitleBack {
                note: to,
                expected: line,
                line: was,
                to: from,
            },
            Change::Trashed {
                id,
                rel,
                folder,
                pins,
            } => Act::PutBack {
                id,
                rel,
                folder,
                pins,
            },
            Change::Arrived { rel, folder } => self.discard(rel, folder, cx),
            Change::Rewritten { rel, was, now } => Act::Rewrite {
                note: rel,
                was: now,
                now: was,
                retag: None,
            },
        }
    }

    /// A new title for the open note is typed into the editor, as an edit that the
    /// editor's own `⌘Z` knows of, and the job writes what the editor then holds.
    fn with_open_text(
        &mut self,
        act: Act,
        moved_on: &mut Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Act> {
        if let Act::Rewrite {
            note,
            was,
            now,
            retag,
        } = act
        {
            let Some(doc) = self.doc.as_ref().filter(|doc| doc.place.key() == note) else {
                return Some(Act::Rewrite {
                    note,
                    was,
                    now,
                    retag,
                });
            };
            let before = self.editor.read(cx).value().to_string();
            let whole = if doc.dirty {
                text::encode(&before, doc.format)
            } else {
                doc.on_disk.clone()
            };
            let now = if whole == was {
                Some(now)
            } else {
                retag.and_then(|retag| retag.apply(&whole).ok().flatten())
            };
            let Some(now) = now else {
                moved_on.push(note);
                return None;
            };
            self.edit_to(&before, &text::decode(&now).0, window, cx);
            return Some(Act::RewriteOpen {
                note,
                was: whole,
                now,
            });
        }
        let (Act::Retitle { note, .. } | Act::TitleBack { note, .. }) = &act else {
            return Some(act);
        };
        if self
            .doc
            .as_ref()
            .is_none_or(|doc| doc.place.key() != note.as_path())
            || template::is_template(&self.templates_folder, note)
        {
            return Some(act);
        }
        let before = self.editor.read(cx).value().to_string();
        let line_of = |text: &str| note::title_line(text).map(|line| text[line].to_owned());
        let (note, after, to) = match act {
            Act::Retitle { note, title } => {
                let after = note::retitled(&before, &title);
                (note, after, None)
            }
            Act::TitleBack {
                note,
                expected,
                line,
                to,
            } => match note::with_title_line(&before, expected.as_deref(), line.as_deref()) {
                Some(after) => (note, after, Some(to)),
                None => {
                    self.report(&vault::title_changed(&note), cx);
                    return None;
                }
            },
            other => return Some(other),
        };
        self.edit_to(&before, &after, window, cx);
        let format = self.doc.as_ref()?.format;
        Some(Act::RetitleOpen {
            note,
            whole: text::encode(&after, format),
            was: line_of(&before),
            line: line_of(&after),
            to,
        })
    }

    /// Changes the editor's text from `before` to `after` where the two differ, and
    /// leaves the caret in the words it was in.
    pub(super) fn edit_to(
        &mut self,
        before: &str,
        after: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if before == after {
            return;
        }
        let start: usize = before
            .chars()
            .zip(after.chars())
            .take_while(|(before, after)| before == after)
            .map(|(character, _)| character.len_utf8())
            .sum();
        let end: usize = before[start..]
            .chars()
            .rev()
            .zip(after[start..].chars().rev())
            .take_while(|(before, after)| before == after)
            .map(|(character, _)| character.len_utf8())
            .sum();
        let old_end = before.len() - end;
        let new_end = after.len() - end;
        self.editor.update(cx, |editor, cx| {
            let selection = editor.selected_range();
            let moved = |offset: usize| {
                if offset <= start {
                    offset
                } else if offset >= old_end {
                    offset - old_end + new_end
                } else {
                    new_end
                }
            };
            let selection = moved(selection.start)..moved(selection.end);
            editor.set_selected_range(start..old_end, cx);
            editor.replace(&after[start..new_end], window, cx);
            editor.set_selected_range(selection, cx);
        });
        self.text_changed(window, cx);
    }

    /// The note to show once those `going` picks out have gone from the list: the one
    /// after the last of them, or the one before the first.
    fn after_going(&self, going: impl Fn(&Path) -> bool) -> Option<PathBuf> {
        let listed: Vec<&Path> = self
            .visible
            .iter()
            .filter_map(|at| self.library.notes.get(*at))
            .map(|note| note.rel.as_path())
            .collect();
        let last = listed.iter().rposition(|rel| going(rel))?;
        listed[last + 1..]
            .first()
            .or_else(|| listed[..last].iter().rfind(|rel| !going(rel)))
            .map(|rel| rel.to_path_buf())
    }

    /// A job is done: everything that named what it moved follows, and the way back is
    /// kept.
    #[allow(clippy::too_many_arguments)]
    fn filed(
        &mut self,
        name: &'static str,
        retag: Option<Retag>,
        way: Way,
        done: Outcome,
        revision: Option<u64>,
        next: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let (Some(revision), Some(doc)) = (revision, self.doc.as_mut()) {
            doc.busy = false;
            if let Some(wrote) = done.wrote {
                let (written, _) = text::decode(&wrote);
                doc.title = note::title(&written);
                doc.on_disk = wrote;
                doc.dirty = doc.revision != revision;
                doc.retitled = note::title(&self.text) != doc.title;
            }
        }

        let mut notes = Vec::new();
        let mut binned = false;
        let mut arrived = Vec::new();
        for change in &done.changes {
            match change {
                Change::Rewritten { .. } => {}
                Change::Moved { from, to, folder } if *folder => {
                    self.folder_moved(from, to, cx);
                    // Links written with the folder's path follow it.
                    let moved = Moved::Folder {
                        from: from.clone(),
                        to: to.clone(),
                    };
                    self.relink(moved, window, cx);
                }
                Change::Moved { from, to, .. } | Change::Retitled { from, to, .. } => {
                    if from == to {
                        continue;
                    }
                    if self
                        .doc
                        .as_ref()
                        .is_some_and(|doc| doc.place.key() == from.as_path())
                    {
                        self.moved_to(to.clone(), cx);
                    }
                    self.placeholder_follows(from, to, cx);
                    self.links_follow(from, to, cx);
                    self.daily_template_follows(from, to, cx);
                    self.folder_templates_follow(from, to, cx);
                    notes.push((from.clone(), to.clone()));
                }
                Change::Trashed {
                    id, rel, folder, ..
                } => {
                    binned = true;
                    self.links_go(rel, window, cx);
                    if *folder {
                        self.details_go(rel, Some(id), window, cx);
                        self.folder_trashed(rel, cx);
                    } else {
                        self.note_trashed(rel, cx);
                    }
                }
                Change::Arrived { rel, folder } => {
                    binned = true;
                    if !folder && !done.links.contains(rel) {
                        arrived.push(rel.clone());
                    }
                }
            }
        }
        self.filing.reveal = arrived.first().cloned().or_else(|| {
            self.open
                .clone()
                .filter(|open| notes.iter().any(|(_, to)| to == open))
        });
        if !notes.is_empty() {
            self.relink(Moved::Notes(notes), window, cx);
        }
        if !done.pins.is_empty() {
            self.pin_again(&done.pins, cx);
        }
        for folder in &done.lost {
            self.details_go(folder, None, window, cx);
        }
        for (id, folder) in &done.back {
            self.details_come_back(id, folder, cx);
        }
        self.say_in_finder(&done.to_finder, cx);
        for (was, now, folder) in &done.renamed {
            self.say_put_back_as(&stem_of(was), now, *folder, cx);
        }
        for problem in &done.problems {
            self.report(problem, cx);
        }
        self.say_tag_left(&done.moved_on, &done.failed, cx);
        if retag.is_some() {
            self.filing.retagged = retag.clone();
        }

        let step = Step {
            name,
            retag,
            changes: done.changes,
        };
        match way {
            Way::Forward => {
                if !step.changes.is_empty() {
                    self.filing.redo.clear();
                }
                Filing::keep(&mut self.filing.undo, step);
            }
            Way::Back => Filing::keep(&mut self.filing.redo, step),
            Way::Again => Filing::keep(&mut self.filing.undo, step),
        }
        if binned || !done.to_finder.is_empty() {
            self.load_trash(cx);
        }
        self.disk_changed();
        if revision.is_some() {
            self.after_job(window, cx);
        }
        // What came back is shown, unless the Trash is what is being looked at.
        let show = arrived
            .into_iter()
            .next()
            .filter(|_| self.selection != Selection::Trash)
            .or_else(|| next.filter(|_| self.open.is_none() && self.picked.notes.is_empty()));
        if let Some(note) = show {
            self.show_note(note, window, cx);
        }
        cx.notify();
    }

    fn say_in_finder(&self, names: &[String], cx: &mut Context<Self>) {
        let what = match names {
            [] => return,
            [name] => format!("“{name}” is in the Finder’s Trash"),
            names => format!("{} notes are in the Finder’s Trash", names.len()),
        };
        notices::alert(
            Level::Info,
            what,
            "The notes folder is on another disk, so it could not be kept in the app’s \
             Trash. You can put it back from the Finder.",
            &[],
            cx,
            |_, _| {},
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(from: &str, to: &str, folder: bool) -> Change {
        Change::Moved {
            from: from.into(),
            to: to.into(),
            folder,
        }
    }

    fn filing(changes: Vec<Change>) -> Filing {
        Filing {
            undo: vec![Step {
                name: "Move",
                retag: None,
                changes,
            }],
            ..Filing::default()
        }
    }

    #[test]
    fn what_can_be_taken_back_follows_a_later_move() {
        let mut filing = filing(vec![moved("Inbox/Plan.md", "Work/Plan 2.md", false)]);
        // Moved on: it still goes back to where it was first.
        filing.follow(Path::new("Work/Plan 2.md"), Path::new("Old/Plan 2.md"));
        assert_eq!(
            filing.undo[0].changes,
            [moved("Inbox/Plan.md", "Old/Plan 2.md", false)]
        );
        // Its folder renamed, and the one it goes back to.
        filing.follow(Path::new("Old"), Path::new("Archive"));
        filing.follow(Path::new("Inbox"), Path::new("Unsorted"));
        assert_eq!(
            filing.undo[0].changes,
            [moved("Unsorted/Plan.md", "Archive/Plan 2.md", false)]
        );
        // Given another title: it goes back with that name.
        filing.follow(
            Path::new("Archive/Plan 2.md"),
            Path::new("Archive/Kickoff.md"),
        );
        assert_eq!(
            filing.undo[0].changes,
            [moved("Unsorted/Kickoff.md", "Archive/Kickoff.md", false)]
        );
    }

    #[test]
    fn what_has_left_the_trash_is_not_offered() {
        let trashed = |id: &str| Change::Trashed {
            id: id.into(),
            rel: "Plan.md".into(),
            folder: false,
            pins: Vec::new(),
        };
        let mut filing = filing(vec![trashed("1"), trashed("2")]);
        filing.only_in_trash(|id| id == "2");
        assert_eq!(filing.undo[0].changes, [trashed("2")]);
        assert_eq!(filing.names(), (Some("Move"), None));
        filing.only_in_trash(|_| false);
        assert_eq!(filing.names(), (None, None));
    }

    #[test]
    fn a_note_is_rewritten_only_while_it_holds_what_was_read()
    -> std::result::Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().to_path_buf();
        std::fs::write(root.join("A.md"), "#work\r\n")?;
        std::fs::write(root.join("B.md"), "#work and more\n")?;
        std::fs::write(root.join("Open.md"), "#work\n")?;
        let tools = Tools {
            root: root.clone(),
            bin: Trash::new(&dir.path().join("data")),
            index: Arc::default(),
            open_text: None,
            now: SystemTime::now(),
            links: PathBuf::from("Links"),
            templates: "Templates".to_owned(),
        };
        let mut disk = Disk {
            rel: "Open.md".into(),
            contents: "#work\n".into(),
        };
        let rewrite = |note: &str, was: &str, now: &str| Act::Rewrite {
            note: note.into(),
            was: was.into(),
            now: now.into(),
            retag: None,
        };
        let acts = vec![
            rewrite("A.md", "#work\r\n", "#job\r\n"),
            rewrite("B.md", "#work\n", "#job\n"),
            rewrite("Gone.md", "#work\n", "#job\n"),
            Act::RewriteOpen {
                note: "Open.md".into(),
                was: "#work\n".into(),
                now: "#job and typed\n".into(),
            },
        ];
        let done = tools.run(acts, Some(&mut disk), None);
        assert_eq!(done.moved_on, [Path::new("B.md")]);
        assert_eq!(done.failed, [Path::new("Gone.md")]);
        assert_eq!((done.changes.len(), done.problems.len()), (2, 0));
        assert_eq!(done.wrote.as_deref(), Some("#job and typed\n"));
        let read = |name: &str| std::fs::read_to_string(root.join(name));
        assert_eq!(read("A.md")?, "#job\r\n");
        assert_eq!(read("B.md")?, "#work and more\n");
        assert_eq!(read("Open.md")?, disk.contents);
        // A note that has gone is not made again.
        assert!(!root.join("Gone.md").exists());
        Ok(())
    }

    #[test]
    fn a_job_can_be_taken_back_on_the_disk() -> std::result::Result<(), Box<dyn std::error::Error>>
    {
        let dir = tempfile::tempdir()?;
        let root = dir.path().join("notes");
        std::fs::create_dir_all(root.join("Work"))?;
        std::fs::write(root.join("Plan.md"), "# Plan\n")?;
        std::fs::write(root.join("Ideas.md"), "# Ideas\n")?;
        let tools = Tools {
            root: root.clone(),
            bin: Trash::new(&dir.path().join("data")),
            index: Arc::default(),
            open_text: None,
            now: SystemTime::now(),
            links: PathBuf::from("Links"),
            templates: "Templates".to_owned(),
        };
        // The open note goes with the others, with what was being typed in it.
        let mut disk = Disk {
            rel: "Plan.md".into(),
            contents: "# Plan\n".into(),
        };
        let discard = |rel: &str| Act::Discard {
            rel: rel.into(),
            folder: false,
            read: true,
            pins: vec![rel.into()],
        };
        let done = tools.run(
            vec![discard("Plan.md"), discard("Ideas.md"), discard("None.md")],
            Some(&mut disk),
            Some("# Plan\n\nTyped.\n".into()),
        );
        // What could not be done is said, and the rest is done.
        assert_eq!((done.changes.len(), done.problems.len()), (2, 1));
        assert!(!root.join("Plan.md").exists() && !root.join("Ideas.md").exists());

        let back = done
            .changes
            .into_iter()
            .filter_map(|change| match change {
                Change::Trashed {
                    id,
                    rel,
                    folder,
                    pins,
                } => Some(Act::PutBack {
                    id,
                    rel,
                    folder,
                    pins,
                }),
                _ => None,
            })
            .collect();
        let done = tools.run(back, None, None);
        assert!(done.problems.is_empty() && done.renamed.is_empty());
        assert_eq!(done.pins, [Path::new("Plan.md"), Path::new("Ideas.md")]);
        assert_eq!(
            std::fs::read_to_string(root.join("Plan.md"))?,
            "# Plan\n\nTyped.\n"
        );

        // A move carries the open note's own record of where it is.
        disk.contents = "# Plan\n\nTyped.\n".into();
        let act = Act::MoveNote {
            note: "Plan.md".into(),
            folder: "Work".into(),
        };
        let done = tools.run(vec![act], Some(&mut disk), None);
        assert_eq!(done.changes, [moved("Plan.md", "Work/Plan.md", false)]);
        assert_eq!(disk.rel, Path::new("Work/Plan.md"));
        Ok(())
    }
}

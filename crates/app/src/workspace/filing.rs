//! What moves, renames, copies and deletes notes and folders, and what takes it back (the
//! plan, section 3.5).
//!
//! Every such change is a [`Job`]. Jobs run one at a time and in the order they were asked
//! for, each off the main thread, and one that depends on where the notes are waits until
//! the last one's links have been rewritten and the folder has been read again. So several
//! notes can be moved at once, and `⌘Z` can follow a move at once, without a link being
//! looked for under a name the note no longer has.
//!
//! The pieces of a job, what does them on the disk and what takes them back are
//! `core::filing`, which the terminal version has too. Here is the queue, what the window
//! does before and after, and the open note, whose text is the editor's. Taking a step back
//! is a step too, which is what Redo takes back. The steps are kept in memory only and are
//! forgotten when the app quits.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    AppContext, Context, SharedString, Task, Window,
    component::input::{Redo, Undo},
};
use russmd_core::filing::{self, Act, Change, Outcome, Step, Steps, Tools, Way};
use russmd_core::history::{self, By};
use russmd_core::lines::Lines;
use russmd_core::retag::Retag;
use russmd_core::text_moves::TextMove;
use russmd_core::{lang, link, note, template, text, vault};

pub(super) use russmd_core::filing::{followed, stem_of};

use super::finding::Jump;
use super::linking::Moved;
use super::{Selection, SheetState, Workspace, is_within, trashed};
use crate::document::{self, InFlight};
use crate::note_window;
use crate::notices::{self, Level};
use crate::pins;
use crate::versions;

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
    /// Links made of the places that name a note, with the edits as for a tag.
    LinkMentions {
        notes: Vec<PathBuf>,
        edits: Vec<(String, String)>,
    },
    /// A note merged into another, or a passage moved to a note of its own.
    MoveText(TextMove),
    Undo,
    Redo,
}

impl Job {
    /// What the Edit menu calls it after "Undo" and "Redo".
    fn name(&self) -> &'static str {
        match self {
            Job::MoveNotes { .. } | Job::MoveFolder { .. } => lang::folders::move_it(),
            Job::RenameNote { .. } | Job::RenameFolder { .. } => lang::common::rename(),
            Job::Duplicate { .. } => lang::common::duplicate(),
            Job::TrashNotes { .. } | Job::TrashFolder { .. } => lang::common::move_to_trash(),
            Job::Retag { retag, .. } if retag.adds() => lang::folders::add_tag(),
            Job::Retag { retag, .. } if retag.to().is_some() => lang::folders::rename_tag(),
            Job::Retag { .. } => lang::folders::remove_tag(),
            Job::LinkMentions { .. } => lang::mentions::link_mentions_step(),
            Job::MoveText(moved) if moved.merges => lang::moving_text::merge_into_step(),
            Job::MoveText(_) => lang::moving_text::move_to_new_note_step(),
            Job::Undo | Job::Redo => "",
        }
    }

    /// The paths it names.
    fn paths(&mut self) -> &mut [PathBuf] {
        match self {
            Job::MoveNotes { notes, .. }
            | Job::Duplicate { notes }
            | Job::TrashNotes { notes }
            | Job::Retag { notes, .. }
            | Job::LinkMentions { notes, .. }
            | Job::MoveText(TextMove { notes, .. }) => notes,
            Job::RenameNote { note, .. } => std::slice::from_mut(note),
            Job::MoveFolder { folder, .. }
            | Job::RenameFolder { folder, .. }
            | Job::TrashFolder { folder } => std::slice::from_mut(folder),
            Job::Undo | Job::Redo => &mut [],
        }
    }
}

/// A job as what it comes to.
struct Doing {
    name: &'static str,
    retag: Option<Retag>,
    way: Way,
    /// Whether it changes a tag, or takes such a change back.
    tagged: bool,
    /// Whether text goes from one note to another with it, as [`filing::in_order`] says.
    moves_text: bool,
    under: Option<String>,
    acts: Vec<Act>,
}

/// What is waiting to be done, and what has been.
#[derive(Default)]
pub(super) struct Filing {
    waiting: VecDeque<Job>,
    running: bool,
    /// A job has begun: what else writes files in the notes folder waits for it.
    doing: bool,
    steps: Steps,
    /// Counts what the app has changed on the disk, and how far the index has got with
    /// reading it: it is up to date when it has read the latest.
    changed: u64,
    read: u64,
    /// The notes whose links are being rewritten now, as jobs.
    relinking: usize,
    /// The todos that are being changed in their files, whose steps are not kept yet.
    changing: usize,
    /// A note to bring into sight once the list has been read again: it is new there, or
    /// may have another place.
    pub(super) reveal: Option<PathBuf>,
    /// The tag that was renamed last, until the index has read the notes again: the list
    /// that was of the old one is then of the new.
    retagged: Option<Retag>,
    /// The heading that the text of the open note is under in the one that it is being
    /// merged into, which is then shown there.
    under: Option<String>,
}

impl Filing {
    /// What Undo and Redo would take back.
    pub(super) fn names(&self) -> (Option<&'static str>, Option<&'static str>) {
        self.steps.names()
    }

    /// Whether a job is being done now. One that is waiting is not.
    pub(super) fn is_doing(&self) -> bool {
        self.doing
    }

    /// Whether the notes folder has been read since the app last changed it.
    pub(super) fn is_up_to_date(&self) -> bool {
        self.read >= self.changed
    }

    /// The same, with nothing being changed in its file: what the notes say is what was done.
    pub(super) fn is_settled_with_files(&self) -> bool {
        self.changing == 0 && self.is_up_to_date()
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

    /// A todo is being changed in its file. Undo waits for it: it is about the last thing done.
    pub(super) fn changing(&mut self) {
        self.changing += 1;
    }

    pub(super) fn changed(&mut self) {
        self.changing = self.changing.saturating_sub(1);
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
        self.steps.follow(from, to);
    }

    /// What can no longer be put back, because it is not in the Trash any more, is not
    /// offered.
    pub(super) fn only_in_trash(&mut self, there: impl Fn(&str) -> bool) {
        self.steps.only_in_trash(there);
    }

    /// The tag that was renamed last. It is let go of once the index is up to date.
    pub(super) fn retagged(&mut self) -> Option<Retag> {
        if self.read >= self.changed {
            self.retagged.take()
        } else {
            self.retagged.clone()
        }
    }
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
            && self.filing.changing == 0
            // Until the first index is made, links are looked for in every note.
            && (!self.indexed || self.filing.read >= self.filing.changed)
    }

    /// Keeps a change to some lines of a note for Undo, which is about the last thing done.
    pub(super) fn changed_lines(&mut self, step: Step) {
        if let Some(doc) = self.doc.as_mut() {
            doc.restored = None;
        }
        self.filing.steps.done(Way::Forward, step);
    }

    /// Whether everything that was asked for is done and has been read, so that the index
    /// has each note where it is.
    pub(super) fn is_settled(&self) -> bool {
        let filing = &self.filing;
        self.indexed
            && !filing.running
            && !filing.doing
            && filing.relinking == 0
            && filing.is_up_to_date()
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
        let restore = |back| self.restore_turned(back).map(|_| lang::common::restore());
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
            || self.focus.is_focused(window)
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
        let under = match &job {
            Job::MoveText(moved) if moved.merges => Some(moved.heading.clone()),
            _ => None,
        };
        let (name, retag, way, tagged, mut acts) = match job {
            Job::Undo | Job::Redo => {
                let way = if matches!(job, Job::Undo) {
                    Way::Back
                } else {
                    Way::Again
                };
                let Some(step) = self.filing.steps.take(way) else {
                    return Task::ready(());
                };
                // The last thing done is the first taken back.
                let acts = step
                    .changes
                    .into_iter()
                    .rev()
                    .map(|change| change.back(|rel, folder| self.discard(rel, folder, cx)))
                    .collect();
                let tagged = step.retag.is_some();
                let retag = step.retag.as_ref().and_then(Retag::back);
                (step.name, retag, way, tagged, acts)
            }
            job => {
                let retag = match &job {
                    Job::Retag { retag, .. } => Some(retag.clone()),
                    _ => None,
                };
                let (name, tagged) = (job.name(), retag.is_some());
                (name, retag, Way::Forward, tagged, self.acts_for(job, cx))
            }
        };
        let doing = Doing {
            name,
            retag,
            way,
            tagged,
            moves_text: filing::in_order(&mut acts),
            under,
            acts,
        };
        let held = filing::held(&doing.acts);
        if held.is_empty() {
            return self.go_on(doing, window, cx);
        }
        // Whether a note that is to go says what was moved out of it still is known before
        // anything is changed, in the editor too.
        let going: Vec<PathBuf> = held.iter().map(|(note, _)| note.clone()).collect();
        let root = self.root.clone();
        let changed = cx.background_spawn(async move { filing::changed_since(&root, held) });
        cx.spawn_in(window, async move |this, cx| {
            let mut changed = changed.await;
            let work = this.update_in(cx, |this, window, cx| {
                let typed_in = this.doc.as_ref().filter(|doc| doc.dirty);
                let typed_in = typed_in.map(|doc| doc.place.key().to_path_buf());
                changed.extend(typed_in.filter(|note| going.contains(note)));
                if changed.is_empty() {
                    return this.go_on(doing, window, cx);
                }
                changed.dedup();
                this.say_tag_left(&changed, &[], cx);
                Task::ready(())
            });
            if let Ok(work) = work {
                work.await;
            }
        })
    }

    /// Does what a job came to: what the window does before, the work, and what is after.
    fn go_on(&mut self, doing: Doing, window: &mut Window, cx: &mut Context<Self>) -> Task<()> {
        let Doing {
            name,
            retag,
            way,
            tagged,
            moves_text,
            under,
            acts: asked,
        } = doing;
        let mut moved_on = Vec::new();
        let mut acts = Vec::with_capacity(asked.len());
        for (nth, act) in asked.into_iter().enumerate() {
            match self.with_open_text(act, &mut moved_on, window, cx) {
                Some(act) => acts.push(act),
                // Without the first, text would leave one note and be in no other.
                None if moves_text && nth == 0 => {
                    acts.clear();
                    break;
                }
                None => {}
            }
        }
        if acts.is_empty() {
            self.say_tag_left(&moved_on, &[], cx);
            return Task::ready(());
        }
        let by = if acts
            .iter()
            .any(|act| matches!(act, Act::Rewrite { .. } | Act::RewriteOpen { .. }))
        {
            if tagged { By::Tag } else { By::Links }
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
        // The note that the text of the one that goes is in now, or the next in the list.
        let has_text = acts.first().filter(|_| moves_text).and_then(Act::touches);
        let next = (open_goes || picked_go)
            .then(|| {
                let has_text = has_text.map(Path::to_path_buf);
                has_text.or_else(|| self.after_going(going))
            })
            .flatten();
        self.filing.under = under.filter(|_| open_goes);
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
                    moves_text: false,
                })
                .collect(),
            Job::LinkMentions { notes, edits } => notes
                .into_iter()
                .zip(edits)
                .map(|(note, (was, now))| Act::Rewrite {
                    note,
                    was,
                    now,
                    retag: None,
                    moves_text: false,
                })
                .collect(),
            Job::MoveText(moved) => moved.acts(|note| self.discard(note, false, cx)),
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
            holds: None,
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
            moves_text,
        } = act
        {
            let Some(doc) = self.doc.as_ref().filter(|doc| doc.place.key() == note) else {
                return Some(Act::Rewrite {
                    note,
                    was,
                    now,
                    retag,
                    moves_text,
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
                moves_text,
            });
        }
        if let Act::Lines { note, lines } = act {
            let Some(doc) = self.doc.as_ref().filter(|doc| doc.place.key() == note) else {
                return Some(Act::Lines { note, lines });
            };
            let format = doc.format;
            let before = self.editor.read(cx).value().to_string();
            let Some(after) = lines.put(&before) else {
                moved_on.push(note);
                return None;
            };
            self.edit_to(&before, &after, window, cx);
            return Some(Act::LinesOpen {
                note,
                whole: text::encode(&after, format),
                lines: Lines::between(&before, &after).unwrap_or(lines),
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
                Change::Rewritten { .. } | Change::Lines { .. } => {}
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
                    self.template_follows(from, to, cx);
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
                Change::Arrived { rel, folder, .. } => {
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
        for (_, error) in &done.failed {
            eprintln!("russmd: {error}");
        }
        let failed: Vec<PathBuf> = done.failed.into_iter().map(|(note, _)| note).collect();
        self.say_tag_left(&done.moved_on, &failed, cx);
        if retag.is_some() {
            self.filing.retagged = retag.clone();
        }

        // The open note stays when text went from it or came to it.
        let moved_text = |change: &Change| {
            matches!(change, Change::Rewritten { rel, moves_text: true, .. }
                if self.open.as_ref() == Some(rel))
        };
        let stays = done.changes.iter().any(moved_text);
        let step = Step {
            name,
            retag,
            changes: done.changes,
        };
        self.filing.steps.done(way, step);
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
            .filter(|_| self.selection != Selection::Trash && !stays)
            // A copy of a template that was made in Settings stays there.
            .filter(|note| !self.is_template(note) || window.is_window_active())
            .or_else(|| next.filter(|_| self.open.is_none() && self.picked.notes.is_empty()));
        let under = self.filing.under.take().map(Jump::Heading);
        if let Some(note) = show {
            // One with a window of its own is chosen in the list too.
            if under.is_none() || crate::note_window::has(&note, cx) {
                self.show_note(note.clone(), window, cx);
            }
            if under.is_some() {
                self.go_to_note(note, under, window, cx);
            }
        }
        cx.notify();
    }

    fn say_in_finder(&self, names: &[String], cx: &mut Context<Self>) {
        let what = match names {
            [] => return,
            [name] => lang::folders::is_in_the_finders_trash(name),
            names => lang::folders::notes_are_in_the_finders_trash(names.len()),
        };
        notices::alert(
            Level::Info,
            what,
            lang::folders::the_notes_folder_is_on_another(),
            &[],
            cx,
            |_, _| {},
        );
    }
}

//! What moves, renames, copies, pins and deletes notes from a terminal, and what takes it
//! back (the plan, section 3.30).
//!
//! The pieces are the app's, in `core::filing`. Here is what the app does with a window
//! around them: what named a note follows it, on the disk. The app may be open on the same
//! notes, so its files are changed as they are now (`core::shared`), and it takes that in.

use std::collections::BTreeSet;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use russmd_core::deleted::{Entry, PutBack, Trash};
use russmd_core::filing::{Act, Change, Outcome, Step, Tools, Way, followed};
use russmd_core::folders::{Details, Folders};
use russmd_core::folds::{Folded, Folds};
use russmd_core::history::{self, By};
use russmd_core::index::Index;
use russmd_core::links::{self, Renames};
use russmd_core::note_board::{self, Board};
use russmd_core::pins::Pins;
use russmd_core::retag::Retag;
use russmd_core::settings::Settings;
use russmd_core::text_moves::{self, TextMove};
use russmd_core::{Error, cloud, lang, library, link, note, retagging, shared, text, vault};

use super::Notes;

/// Something to be done to notes.
#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    Move {
        notes: Vec<PathBuf>,
        folder: PathBuf,
    },
    Rename {
        note: PathBuf,
        title: String,
    },
    /// Names a note's file for the title that has been written in it. It is part of writing
    /// that, and nothing that is undone by itself.
    FollowTitle {
        note: PathBuf,
        title: String,
    },
    Duplicate {
        notes: Vec<PathBuf>,
    },
    Trash {
        notes: Vec<PathBuf>,
    },
    MoveFolder {
        folder: PathBuf,
        into: PathBuf,
    },
    RenameFolder {
        folder: PathBuf,
        name: String,
    },
    TrashFolder {
        folder: PathBuf,
    },
    /// Puts a tag in notes, or takes it off them.
    Tag {
        notes: Vec<PathBuf>,
        tag: String,
        on: bool,
    },
    /// Renames a tag or takes it out, in the notes that were gone through for it. The edits
    /// are what each holds and is to hold.
    Retag {
        retag: Retag,
        notes: Vec<PathBuf>,
        edits: Vec<(String, String)>,
    },
    /// Makes links of the places that name a note, with the edits as for a tag.
    LinkMentions {
        notes: Vec<PathBuf>,
        edits: Vec<(String, String)>,
    },
    /// Adds a note to another, and puts it in the Trash.
    Merge {
        note: PathBuf,
        into: PathBuf,
    },
    /// Moves a part of a note, which says `text`, to a note of its own.
    MoveToNewNote {
        note: PathBuf,
        text: String,
        range: Range<usize>,
        title: String,
    },
    /// Takes a step back, or does it again.
    Turn {
        way: Way,
        step: Step,
    },
}

impl Job {
    /// What was at `from` is at `to` now.
    pub fn follow(&mut self, from: &Path, to: &Path) {
        let paths = match self {
            Job::Move { notes, .. }
            | Job::Duplicate { notes }
            | Job::Trash { notes }
            | Job::Tag { notes, .. }
            | Job::Retag { notes, .. }
            | Job::LinkMentions { notes, .. } => notes,
            Job::Rename { note, .. }
            | Job::FollowTitle { note, .. }
            | Job::MoveToNewNote { note, .. } => std::slice::from_mut(note),
            Job::Merge { note, into } => {
                if let Some(now) = followed(into, from, to) {
                    *into = now;
                }
                std::slice::from_mut(note)
            }
            Job::MoveFolder { folder, into } => {
                if let Some(now) = followed(into, from, to) {
                    *into = now;
                }
                std::slice::from_mut(folder)
            }
            Job::RenameFolder { folder, .. } | Job::TrashFolder { folder } => {
                std::slice::from_mut(folder)
            }
            Job::Turn { .. } => &mut [],
        };
        for path in paths {
            if let Some(now) = followed(path, from, to) {
                *path = now;
            }
        }
    }
}

/// What came of a job.
pub struct Filed {
    pub way: Way,
    /// What was done, from which the way back is worked out.
    pub step: Step,
    /// What has another path now, from where it was.
    pub moves: Vec<(PathBuf, PathBuf)>,
    /// What was put back under another name.
    pub renamed: Vec<(PathBuf, PathBuf)>,
    /// What went to the Finder's Trash, by name.
    pub to_finder: Vec<String>,
    pub problems: Vec<String>,
    /// The notes that still have the old name of what was moved in a link, and why.
    pub unlinked: Vec<(PathBuf, String)>,
    /// The tag that was changed, for what is on show to follow.
    pub retag: Option<Retag>,
    /// The notes whose tag was left as it was: they had changed meanwhile, could not be
    /// written, would have changed in more than the tag, or have not been downloaded.
    pub moved_on: Vec<PathBuf>,
    pub failed: Vec<PathBuf>,
    pub left: Vec<PathBuf>,
    pub away: Vec<PathBuf>,
    /// The app's pins and what its folders have been given, as they are after it.
    pub pins: Pins,
    pub folders: Folders,
}

/// Something in the Trash, with its text if it is a note.
pub struct Binned {
    pub entry: Entry,
    pub text: Option<String>,
}

/// Writes each note as it is to be, if it still holds what it did.
fn rewrites(notes: Vec<PathBuf>, edits: Vec<(String, String)>, retag: Option<&Retag>) -> Vec<Act> {
    let edits = notes.into_iter().zip(edits);
    edits
        .map(|(note, (was, now))| Act::Rewrite {
            note,
            was,
            now,
            retag: retag.cloned(),
            moves_text: false,
        })
        .collect()
}

impl Notes {
    /// Which notes are pinned. With none, or a file that cannot be read, none are.
    pub fn pins(&self) -> Pins {
        Pins::load(&self.data_dir).unwrap_or_default()
    }

    /// Which headings are folded. With none, or a file that cannot be read, none are.
    pub fn folds(&self) -> Folds {
        Folds::load(&self.data_dir).unwrap_or_default()
    }

    /// Keeps which headings of a note are folded.
    pub fn fold(&self, note: &Path, folded: &BTreeSet<Folded>) -> Result<(), String> {
        // A file from outside the notes is known by its whole path, as it is in the app.
        let note = match self.one_file() {
            Some(_) => self.root.join(note),
            None => note.to_path_buf(),
        };
        shared::change::<Folds>(&self.data_dir, |folds| {
            folds.set(self.notes_folder(), &note, folded.clone())
        })
        .map(|_| ())
        .map_err(|problem| problem.to_string())
    }

    /// Pins notes or lets them go, and gives back what is pinned then.
    pub fn pin(&self, notes: &[PathBuf], pinned: bool) -> Result<Pins, String> {
        shared::change::<Pins>(&self.data_dir, |pins| {
            let mut changed = false;
            for note in notes {
                changed |= pins.set(&self.root, note, pinned);
            }
            changed
        })
        .map_err(|problem| problem.to_string())
    }

    /// Does a job. `index` is of the notes as they were before it.
    pub fn file(&self, index: &Arc<Index>, job: Job) -> Filed {
        let move_note = |folder: PathBuf| {
            move |note| Act::MoveNote {
                note,
                folder: folder.clone(),
            }
        };
        let (mut left, mut away) = (Vec::new(), Vec::new());
        let mut retagged = None;
        let mut tagged = matches!(job, Job::Tag { .. } | Job::Retag { .. });
        let mut follows = false;
        let mut trouble = None;
        let mut moved = |moved: Result<TextMove, Error>| match moved {
            Ok(moved) => moved.acts(|note| self.discard(note, false)),
            Err(problem) => {
                trouble = Some(problem);
                Vec::new()
            }
        };
        let (name, way, acts): (_, _, Vec<Act>) = match job {
            Job::Move { notes, folder } => (
                lang::folders::move_it(),
                Way::Forward,
                notes.into_iter().map(move_note(folder)).collect(),
            ),
            Job::Rename { note, title } => (
                lang::common::rename(),
                Way::Forward,
                vec![Act::Retitle { note, title }],
            ),
            Job::FollowTitle { note, title } => {
                follows = true;
                // Something else may have written the note since, and then its name is not
                // for us to change.
                let text = self.read(&note).unwrap_or_default();
                let has_it = note::title(&text::decode(&text).0).as_ref() == Some(&title);
                let act = has_it.then_some(Act::FollowTitle { note, title });
                (lang::common::rename(), Way::Forward, Vec::from_iter(act))
            }
            Job::Duplicate { notes } => (
                lang::common::duplicate(),
                Way::Forward,
                notes
                    .into_iter()
                    .map(|note| Act::Duplicate { note })
                    .collect(),
            ),
            Job::Trash { notes } => (
                lang::common::move_to_trash(),
                Way::Forward,
                notes
                    .into_iter()
                    .map(|note| self.discard(note, false))
                    .collect(),
            ),
            Job::MoveFolder { folder, into } => (
                lang::folders::move_it(),
                Way::Forward,
                vec![Act::MoveFolder { folder, into }],
            ),
            Job::RenameFolder { folder, name } => (
                lang::common::rename(),
                Way::Forward,
                vec![Act::NameFolder { folder, name }],
            ),
            Job::TrashFolder { folder } => (
                lang::common::move_to_trash(),
                Way::Forward,
                vec![self.discard(folder, true)],
            ),
            Job::Tag { notes, tag, on } => {
                let retag = if on {
                    Retag::add(&tag)
                } else {
                    Retag::take_off(&tag)
                };
                let name = if on {
                    lang::folders::add_tag()
                } else {
                    lang::folders::remove_tag()
                };
                let here: Vec<PathBuf>;
                (here, away) = notes.into_iter().partition(|note| self.is_here(note));
                let mut acts = Vec::new();
                if let Some(retag) = retag {
                    let edits = retagging::edits(&self.root, here, &retag);
                    left = edits.left;
                    acts = rewrites(edits.notes, edits.edits, Some(&retag));
                    retagged = Some(retag);
                }
                (name, Way::Forward, acts)
            }
            Job::Retag {
                retag,
                notes,
                edits,
            } => {
                let name = if retag.to().is_some() {
                    lang::folders::rename_tag()
                } else {
                    lang::folders::remove_tag()
                };
                let acts = rewrites(notes, edits, Some(&retag));
                retagged = Some(retag);
                (name, Way::Forward, acts)
            }
            Job::LinkMentions { notes, edits } => {
                let acts = rewrites(notes, edits, None);
                (lang::mentions::link_mentions_step(), Way::Forward, acts)
            }
            Job::Merge { note, into } => (
                lang::moving_text::merge_into_step(),
                Way::Forward,
                moved(text_moves::merge(&self.root, index, &note, &into)),
            ),
            Job::MoveToNewNote {
                note,
                text,
                range,
                title,
            } => {
                let settings = self.settings();
                let (daily, from) = (settings.daily_folder(), (note.as_path(), text.as_str()));
                let new = text_moves::to_new_note(&self.root, index, daily, from, range, &title);
                let name = lang::moving_text::move_to_new_note_step();
                (name, Way::Forward, moved(new))
            }
            // The last thing done is the first taken back.
            Job::Turn { way, step } => {
                tagged = step.retag.is_some();
                retagged = step.retag.as_ref().and_then(Retag::back);
                let changes = step.changes.into_iter().rev();
                let back = |change: Change| change.back(|rel, folder| self.discard(rel, folder));
                (step.name, way, changes.map(back).collect())
            }
        };
        let settings = self.settings();
        let tools = Tools {
            root: self.root.clone(),
            bin: self.bin(),
            index: index.clone(),
            open_text: None,
            now: self.moment(),
            links: PathBuf::from(settings.links_folder()),
            templates: settings.templates_folder().to_owned(),
        };
        // Only a tag and links are changed in notes that may never have been looked at.
        let rewritten = acts.iter().any(|act| matches!(act, Act::Rewrite { .. }));
        let by = match (rewritten, tagged) {
            (true, true) => By::Tag,
            (true, false) => By::Links,
            (false, _) => By::You,
        };
        let done = history::writing(&self.history(), by, || tools.run(acts, None, None));
        let (pins, folders, lost) = self.carry(&done);
        let unlinked = self.relink(index, &done);
        let moves = done.moves();
        // Which notes were left as they were is said by name.
        let (named, others) = if rewritten {
            (done.failed, Vec::new())
        } else {
            (Vec::new(), done.failed)
        };
        let others = others.into_iter().map(|(_, problem)| problem);
        let problems = trouble.into_iter().chain(done.problems);
        let problems = problems.chain(others).chain(lost);
        Filed {
            way,
            step: Step {
                name,
                retag: retagged.clone(),
                changes: if follows { Vec::new() } else { done.changes },
            },
            moves,
            renamed: done
                .renamed
                .into_iter()
                .map(|(was, now, _)| (was, now))
                .collect(),
            to_finder: done.to_finder,
            problems: problems.map(|problem| problem.to_string()).collect(),
            unlinked,
            retag: retagged,
            moved_on: done.moved_on,
            failed: named.into_iter().map(|(note, _)| note).collect(),
            left,
            away,
            pins,
            folders,
        }
    }

    /// Whether a note's file is on this Mac. One that a sync client has not downloaded is not
    /// read, since that would fetch it.
    fn is_here(&self, rel: &Path) -> bool {
        vault::resolve(&self.root, rel)
            .ok()
            .and_then(|path| std::fs::symlink_metadata(path).ok())
            .is_some_and(|file| !cloud::is_dataless(&file))
    }

    /// The order chosen in the app for a tag's notes goes to the name it has been given, once
    /// no note has the old one.
    pub fn order_follows(&self, retag: &Retag, index: &Index) -> Result<(), String> {
        shared::change::<Settings>(&self.data_dir, |settings| {
            settings.tags_renamed(|key| retagging::follows(retag, index.tags(), key))
        })
        .map(|_| ())
        .map_err(|problem| problem.to_string())
    }

    /// So does its board. This gives back what is kept of every place then.
    pub fn board_follows(&self, retag: &Retag, index: &Index) -> Result<Folders, String> {
        self.change_folders(|folders| {
            folders.tags_renamed(&self.root, |key| {
                retagging::follows(retag, index.tags(), key)
            })
        })
    }

    /// Keeps how a folder or the notes with a tag are shown as a board.
    pub fn keep_board(&self, place: &note_board::Place, board: Board) -> Result<Folders, String> {
        self.change_folders(|folders| folders.change_board(&self.root, place, |kept| *kept = board))
    }

    fn discard(&self, rel: PathBuf, folder: bool) -> Act {
        Act::Discard {
            // For its pictures.
            read: self.is_here(&rel),
            pins: self.pins().at(&self.root, &rel),
            rel,
            folder,
            holds: None,
        }
    }

    /// The time it is now, for the record of a deletion.
    fn moment(&self) -> SystemTime {
        let seconds = u64::try_from(self.clock.seconds()).unwrap_or_default();
        UNIX_EPOCH + Duration::from_secs(seconds)
    }

    /// What the app keeps beside the notes goes with them: their pins, what is folded in
    /// them, what a folder has been given, and the settings that name a note or a folder.
    fn carry(&self, done: &Outcome) -> (Pins, Folders, Vec<Error>) {
        let root = &self.root;
        let mut problems = Vec::new();
        let pins = shared::change::<Pins>(&self.data_dir, |pins| {
            let mut changed = false;
            for change in &done.changes {
                changed |= match change {
                    Change::Moved {
                        from,
                        to,
                        folder: true,
                    } => pins.folder_moved(root, from, to),
                    Change::Moved { from, to, .. } | Change::Retitled { from, to, .. } => {
                        pins.note_moved(root, from, to)
                    }
                    Change::Trashed {
                        rel, folder: true, ..
                    } => pins.folder_removed(root, rel),
                    Change::Trashed { rel, .. } => pins.note_removed(root, rel),
                    Change::Arrived { .. } | Change::Rewritten { .. } | Change::Lines { .. } => {
                        false
                    }
                };
            }
            for note in &done.pins {
                changed |= pins.set(root, note, true);
            }
            changed
        });
        let folds = shared::change::<Folds>(&self.data_dir, |folds| {
            let mut changed = false;
            for change in &done.changes {
                changed |= match change {
                    Change::Moved { from, to, .. } | Change::Retitled { from, to, .. } => {
                        folds.moved(root, from, to)
                    }
                    Change::Trashed { rel, .. } => folds.removed(root, rel),
                    Change::Arrived { .. } | Change::Rewritten { .. } | Change::Lines { .. } => {
                        false
                    }
                };
            }
            changed
        });
        let folders = shared::change::<Folders>(&self.data_dir, |folders| {
            let mut changed = false;
            for change in &done.changes {
                match change {
                    Change::Moved { from, to, folder } => {
                        changed |= *folder && folders.moved(root, from, to);
                        changed |= folders.template_moved(root, from, to);
                    }
                    Change::Retitled { from, to, .. } => {
                        changed |= folders.template_moved(root, from, to);
                    }
                    Change::Trashed {
                        id,
                        rel,
                        folder: true,
                        ..
                    } => changed |= folders.trashed(root, rel, id),
                    _ => {}
                }
            }
            for folder in &done.lost {
                changed |= folders.gone(root, folder);
            }
            for (id, folder) in &done.back {
                changed |= folders.put_back(root, id, folder);
            }
            changed
        });
        let settings = shared::change::<Settings>(&self.data_dir, |settings| {
            let mut changed = false;
            for change in &done.changes {
                let (Change::Moved { from, to, .. } | Change::Retitled { from, to, .. }) = change
                else {
                    continue;
                };
                if matches!(change, Change::Moved { folder: true, .. }) {
                    changed |= settings.folder_moved(from, to);
                }
                if from != to {
                    changed |= settings.template_moved(root, from, to);
                }
            }
            changed
        });
        problems.extend(folds.err());
        problems.extend(settings.err());
        let pins = pins.unwrap_or_else(|problem| {
            problems.push(problem);
            self.pins()
        });
        let folders = folders.unwrap_or_else(|problem| {
            problems.push(problem);
            self.folders()
        });
        (pins, folders, problems)
    }

    /// Links in the other notes follow what was moved. Gives back the notes whose links did
    /// not, and why.
    fn relink(&self, index: &Index, done: &Outcome) -> Vec<(PathBuf, String)> {
        let mut renames = Vec::new();
        let mut notes = Vec::new();
        for change in &done.changes {
            match change {
                Change::Moved {
                    from,
                    to,
                    folder: true,
                } => renames.push(Renames::folder(index.names().clone(), from, to)),
                Change::Moved { from, to, .. } | Change::Retitled { from, to, .. } => {
                    notes.push((from.clone(), to.clone()));
                }
                _ => {}
            }
        }
        renames.push(Renames::new(index.names().clone(), notes));
        let mut failed = Vec::new();
        for renames in renames.iter().filter(|renames| !renames.is_empty()) {
            let done = history::writing(&self.history(), By::Links, || {
                links::rewrite_on_disk(&self.root, index.linking(renames), renames, None)
            });
            failed.extend(done.failed);
        }
        let said = |(note, problem): (PathBuf, Error)| (note, problem.to_string());
        failed.into_iter().map(said).collect()
    }

    // ----- The Trash -------------------------------------------------------------------------

    fn bin(&self) -> Trash {
        Trash::new(&self.data_dir)
    }

    /// The folder that changes when something goes to the Trash or leaves it.
    pub fn trash_folder(&self) -> PathBuf {
        self.data_dir.join(russmd_core::deleted::FOLDER)
    }

    /// What is in the Trash from this notes folder, the latest first. What cannot be read of
    /// it is left out, as it is in the app.
    pub fn trash(&self) -> Vec<Binned> {
        let (entries, _) = self.bin().list(&self.root);
        let read = |entry: Entry| Binned {
            text: (!entry.folder)
                .then(|| library::read_note(&entry.path()).ok())
                .flatten(),
            entry,
        };
        entries.into_iter().map(read).collect()
    }

    /// Puts something back where it was, and says where that is.
    pub fn put_back(&self, id: &str) -> Result<PutBack, String> {
        let back = self.as_the_user(|| self.bin().put_back(&self.root, id))?;
        self.change_folders(|folders| folders.put_back(&self.root, id, &back.rel))?;
        Ok(back)
    }

    /// Deletes something in the Trash for good.
    pub fn delete_now(&self, id: &str) -> Result<(), String> {
        let gone = self.bin().delete(id);
        gone.map_err(|problem| problem.to_string())?;
        self.change_folders(|folders| folders.deleted(&self.root, id))
            .map(|_| ())
    }

    /// Deletes for good everything that is in the Trash from this notes folder.
    pub fn empty_trash(&self) -> Result<(), String> {
        if let Some(problem) = self.bin().empty(&self.root).first() {
            return Err(problem.to_string());
        }
        self.change_folders(|folders| folders.trash_emptied(&self.root))
            .map(|_| ())
    }

    // ----- Folders ---------------------------------------------------------------------------

    /// Makes a folder in `parent`, or a collection if that is in the links folder.
    pub fn new_folder(&self, parent: &Path, name: &str) -> Result<PathBuf, String> {
        let made = if parent.starts_with(self.settings().links_folder()) {
            link::new_collection_named(&self.root, parent, name)
        } else {
            vault::create_folder_named(&self.root, parent, name)
        };
        made.map_err(|problem| problem.to_string())
    }

    /// Keeps what a folder has been given, and gives back what all of them have then.
    pub fn customise(&self, folder: &Path, details: Details) -> Result<Folders, String> {
        self.change_folders(|folders| folders.set(&self.root, folder, details))
    }

    fn change_folders(&self, change: impl FnOnce(&mut Folders) -> bool) -> Result<Folders, String> {
        shared::change::<Folders>(&self.data_dir, change).map_err(|problem| problem.to_string())
    }
}

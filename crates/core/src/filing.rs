//! What moves, renames, copies and deletes notes and folders on the disk, and what takes it
//! back (the plan, section 3.5). The app and the terminal version both do it with this.
//!
//! What is asked for is a list of [`Act`]s, which [`Tools::run`] does one after another. Its
//! [`Outcome`] says what became of each, as [`Change`]s, from which the way back can be
//! worked out: a note goes back where it was, something deleted is put back from the app's
//! Trash, a copy goes to the Trash. [`Steps`] keeps them for Undo and Redo, in memory only.
//!
//! Nothing here knows of a window. The app gives an open note's text and its record of the
//! file along, so that what is being typed goes with the note.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use crate::deleted::Trash;
use crate::history::{self, By};
use crate::index::Index;
use crate::lines::Lines;
use crate::retag::Retag;
use crate::vault::Saved;
use crate::{Error, Result, images, library, link, note, template, text, vault};

/// How many steps can be taken back.
const STEPS: usize = 50;

/// How often a line is put in a note that keeps being changed by something else.
const TRIES: usize = 3;

/// Whether a folder can go into another: not into itself, one that is in it, or the one it is
/// in. `into` is empty for the notes folder, which cannot be moved itself.
pub fn can_move_folder(folder: &Path, into: &Path) -> bool {
    !folder.as_os_str().is_empty() && !into.starts_with(folder) && folder.parent() != Some(into)
}

/// Where the open note is, and what its file is known to hold. Whatever writes or moves the
/// note changes this with it.
#[derive(Debug)]
pub struct Disk {
    /// The note's path inside the notes folder.
    pub rel: PathBuf,
    /// The file's contents when it was last read or written.
    pub contents: String,
}

/// One thing that was done to one note or folder. `to` and `rel` are where it is now, and
/// follow it as it goes on being moved.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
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
    /// In the notes folder, where it was not: a copy, or something put back. `text` is what
    /// it held then, for a note that text was moved to or from.
    Arrived {
        rel: PathBuf,
        folder: bool,
        text: Option<String>,
    },
    /// The whole file went from `was` to `now`. `moves_text` is as in [`Act::Rewrite`].
    Rewritten {
        rel: PathBuf,
        was: String,
        now: String,
        moves_text: bool,
    },
    /// A line or two of a note, such as a todo that was ticked. It can be taken back when the
    /// rest of the note has been written in since.
    Lines { rel: PathBuf, lines: Lines },
}

/// What one job did.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub name: &'static str,
    /// The tag that was renamed, for the list of its notes to follow.
    pub retag: Option<Retag>,
    pub changes: Vec<Change>,
}

/// What can be taken back, and what was.
#[derive(Clone, Debug, Default)]
pub struct Steps {
    undo: Vec<Step>,
    redo: Vec<Step>,
}

impl Step {
    /// The step that changed some lines of the note at `rel`.
    pub fn of_lines(name: &'static str, rel: &Path, lines: Lines) -> Step {
        let rel = rel.to_path_buf();
        Step {
            name,
            retag: None,
            changes: vec![Change::Lines { rel, lines }],
        }
    }

    /// The step that changed some lines of several notes.
    pub fn of_notes(name: &'static str, notes: Vec<(PathBuf, Lines)>) -> Step {
        let changes = notes.into_iter();
        Step {
            name,
            retag: None,
            changes: changes
                .map(|(rel, lines)| Change::Lines { rel, lines })
                .collect(),
        }
    }
}

impl Steps {
    /// What Undo and Redo would take back.
    pub fn names(&self) -> (Option<&'static str>, Option<&'static str>) {
        let name = |steps: &[Step]| steps.last().map(|step| step.name);
        (name(&self.undo), name(&self.redo))
    }

    /// The step that going `way` takes back. There is none for going forward.
    pub fn take(&mut self, way: Way) -> Option<Step> {
        match way {
            Way::Forward => None,
            Way::Back => self.undo.pop(),
            Way::Again => self.redo.pop(),
        }
    }

    /// Keeps what was done by going `way`. Something new is the end of what was taken back.
    pub fn done(&mut self, way: Way, step: Step) {
        if step.changes.is_empty() {
            return;
        }
        let steps = match way {
            Way::Forward => {
                self.redo.clear();
                &mut self.undo
            }
            Way::Back => &mut self.redo,
            Way::Again => &mut self.undo,
        };
        if steps.len() == STEPS {
            steps.remove(0);
        }
        steps.push(step);
    }

    /// Something has a new path: what could be taken back names it by that. A note is a path
    /// like any other here; nothing is inside it.
    pub fn follow(&mut self, from: &Path, to: &Path) {
        let follow = |path: &mut PathBuf| {
            if let Some(now) = followed(path, from, to) {
                *path = now;
            }
        };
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
                    Change::Arrived { rel, .. }
                    | Change::Rewritten { rel, .. }
                    | Change::Lines { rel, .. } => follow(rel),
                    // It is not in the notes folder.
                    Change::Trashed { .. } => {}
                }
            }
        }
    }

    /// What can no longer be put back, because it is not in the Trash any more, is not
    /// offered. Where its text was moved to another note, none of that is: the text would
    /// be taken out of the one and be in neither.
    pub fn only_in_trash(&mut self, there: impl Fn(&str) -> bool) {
        for steps in [&mut self.undo, &mut self.redo] {
            for step in steps.iter_mut() {
                let moved = |change: &Change| {
                    matches!(
                        change,
                        Change::Rewritten {
                            moves_text: true,
                            ..
                        }
                    )
                };
                let gone =
                    |change: &Change| matches!(change, Change::Trashed { id, .. } if !there(id));
                if step.changes.iter().any(moved) && step.changes.iter().any(gone) {
                    step.changes.clear();
                }
                step.changes
                    .retain(|change| !matches!(change, Change::Trashed { id, .. } if !there(id)));
            }
            steps.retain(|step| !step.changes.is_empty());
        }
    }
}

/// Where a path that was at `from`, or in it, is now.
pub fn followed(path: &Path, from: &Path, to: &Path) -> Option<PathBuf> {
    let inside = path.strip_prefix(from).ok()?;
    Some(if inside.as_os_str().is_empty() {
        to.to_path_buf()
    } else {
        to.join(inside)
    })
}

/// Which way a job goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Forward,
    Back,
    Again,
}

/// One piece of a job, for the thread that does it.
pub enum Act {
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
    /// Names the file for a title that has been written in the note, which is not changed.
    FollowTitle {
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
    /// Makes a note that holds `text`, where there is none.
    Create {
        note: PathBuf,
        text: String,
    },
    Discard {
        rel: PathBuf,
        folder: bool,
        /// Whether the note may be read for its images: one that has not been downloaded
        /// is not, since that would fetch it.
        read: bool,
        pins: Vec<PathBuf>,
        /// What the note has to hold still, since that is in another note now.
        holds: Option<String>,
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
    ///
    /// With `moves_text` the difference is text that another note gives or takes, one that
    /// comes or goes in the same job. See [`in_order`].
    Rewrite {
        note: PathBuf,
        was: String,
        now: String,
        retag: Option<Retag>,
        moves_text: bool,
    },
    /// The same for the open note, whose text the editor already has.
    RewriteOpen {
        note: PathBuf,
        was: String,
        now: String,
        moves_text: bool,
    },
    /// Changes some lines of a note, if it still has them as they were.
    Lines {
        note: PathBuf,
        lines: Lines,
    },
    /// The same in the open note, whose text the editor already has: `whole` is to be written.
    LinesOpen {
        note: PathBuf,
        whole: String,
        lines: Lines,
    },
}

impl Act {
    /// What it is about to take out of the notes folder.
    pub fn takes(&self) -> Option<&Path> {
        match self {
            Act::Discard { rel, .. } => Some(rel),
            _ => None,
        }
    }

    /// What it writes, moves or reads, other than by taking it away.
    pub fn touches(&self) -> Option<&Path> {
        match self {
            Act::MoveNote { note, .. }
            | Act::Retitle { note, .. }
            | Act::FollowTitle { note, .. }
            | Act::RetitleOpen { note, .. }
            | Act::Duplicate { note }
            | Act::Rewrite { note, .. }
            | Act::RewriteOpen { note, .. }
            | Act::Lines { note, .. }
            | Act::LinesOpen { note, .. }
            | Act::Create { note, .. }
            | Act::TitleBack { note, .. } => Some(note),
            Act::MoveFolder { folder, .. } | Act::NameFolder { folder, .. } => Some(folder),
            Act::PlaceBack { from, .. } => Some(from),
            Act::Discard { .. } | Act::PutBack { .. } => None,
        }
    }
}

/// Whether a job moves text from one note to another, one of which comes or goes with it: a
/// note merged into another, a passage moved to a note of its own, and either taken back.
///
/// If it does, its acts are put in order. The first two are about those notes and come as
/// they were asked for: the text is put in the one, and only then taken out of the other. So
/// when the first of them is not done nothing is, and the text is never in neither note.
/// After them come the notes whose links follow.
pub fn in_order(acts: &mut [Act]) -> bool {
    let moves = |act: &Act| {
        matches!(
            act,
            Act::Rewrite {
                moves_text: true,
                ..
            } | Act::RewriteOpen {
                moves_text: true,
                ..
            }
        )
    };
    let moves_text = acts.iter().any(moves);
    if moves_text {
        let follows =
            |act: &Act| matches!(act, Act::Rewrite { .. } | Act::RewriteOpen { .. }) && !moves(act);
        acts.sort_by_key(follows);
    }
    moves_text
}

/// The notes that are to go once their text is in another, with what they have to hold still.
pub fn held(acts: &[Act]) -> Vec<(PathBuf, String)> {
    let held = |act: &Act| match act {
        Act::Discard {
            rel,
            holds: Some(text),
            ..
        } => Some((rel.clone(), text.clone())),
        _ => None,
    };
    acts.iter().filter_map(held).collect()
}

/// Which of those hold something else by now, so that the job is not to be done.
pub fn changed_since(root: &Path, held: Vec<(PathBuf, String)>) -> Vec<PathBuf> {
    let changed = |(note, text): (PathBuf, String)| {
        let same = vault::read_whole(root, &note).is_ok_and(|now| now == text);
        (!same).then_some(note)
    };
    held.into_iter().filter_map(changed).collect()
}

/// What the acts are done with.
pub struct Tools {
    pub root: PathBuf,
    pub bin: Trash,
    pub index: Arc<Index>,
    /// The text of the open note as it is being typed, which the index may not have yet.
    pub open_text: Option<String>,
    pub now: SystemTime,
    /// The folder saved links are in.
    pub links: PathBuf,
    /// The folder templates are in.
    pub templates: String,
}

/// What came of a job.
#[derive(Default)]
pub struct Outcome {
    pub changes: Vec<Change>,
    /// Pins to put back, of what was put back.
    pub pins: Vec<PathBuf>,
    pub problems: Vec<Error>,
    /// The folders that went there, which leave their icons and descriptions behind.
    pub lost: Vec<PathBuf>,
    /// The saved links among what was put back, which are not notes to show.
    pub links: Vec<PathBuf>,
    /// What was put back: the entry it was in the Trash, and where it is.
    pub back: Vec<(String, PathBuf)>,
    /// What went to the Finder's Trash, by name.
    pub to_finder: Vec<String>,
    /// What was put back under another name: where it was, and where it is.
    pub renamed: Vec<(PathBuf, PathBuf, bool)>,
    /// What the open note's file holds, if it was written.
    pub wrote: Option<String>,
    /// The notes that were not rewritten: something else had changed them, or they could
    /// not be written.
    pub moved_on: Vec<PathBuf>,
    pub failed: Vec<(PathBuf, Error)>,
}

impl Outcome {
    /// What has another path, from where it was to where it is.
    pub fn moves(&self) -> Vec<(PathBuf, PathBuf)> {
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
    pub fn run(
        &self,
        mut acts: Vec<Act>,
        mut disk: Option<&mut Disk>,
        unsaved: Option<String>,
    ) -> Outcome {
        let mut done = Outcome::default();
        // What is being typed goes with the note, so that nothing is lost of what is
        // copied, or put back later.
        if let (Some(disk), Some(unsaved)) = (disk.as_deref_mut(), unsaved)
            && let Err(error) = self.write(disk, &unsaved, &mut done)
        {
            done.problems.push(error);
        }
        let moves_text = in_order(&mut acts);
        if moves_text {
            done.moved_on = changed_since(&self.root, held(&acts));
            if !done.moved_on.is_empty() {
                return done;
            }
        }
        let mut gone = Vec::new();
        for act in acts {
            match self.act(act, disk.as_deref_mut(), &mut gone, &mut done) {
                Ok(Some(mut change)) => {
                    // What it holds is what it has to hold still when this is taken back.
                    if moves_text && let Change::Arrived { rel, text, .. } = &mut change {
                        *text = vault::read_whole(&self.root, rel).ok();
                    }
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
            if moves_text && done.changes.is_empty() {
                break;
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
                let to = template::rename(root, &note, &title)?;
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
            Act::FollowTitle { note, title } => {
                let to = vault::rename_for_title(root, &note, &title)?;
                moved(note, to, false)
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
            Act::Rewrite {
                note,
                was,
                now,
                moves_text,
                ..
            } => match by_user(moves_text, || self.rewrite(&note, &was, &now)) {
                Ok(true) => Some(Change::Rewritten {
                    rel: note,
                    was,
                    now,
                    moves_text,
                }),
                Ok(false) => {
                    done.moved_on.push(note);
                    None
                }
                Err(error) => {
                    done.failed.push((note, error));
                    None
                }
            },
            Act::RewriteOpen {
                note,
                was,
                now,
                moves_text,
            } => {
                let Some(disk) = disk else {
                    return Ok(None);
                };
                by_user(moves_text, || self.write(disk, &now, done))?;
                Some(Change::Rewritten {
                    rel: note,
                    was,
                    now,
                    moves_text,
                })
            }
            Act::Lines { note, lines } => match self.put_lines(&note, &lines) {
                Ok(Some(lines)) => Some(Change::Lines { rel: note, lines }),
                Ok(None) => {
                    done.moved_on.push(note);
                    None
                }
                Err(error) => {
                    done.failed.push((note, error));
                    None
                }
            },
            Act::LinesOpen { note, whole, lines } => {
                let Some(disk) = disk else {
                    return Ok(None);
                };
                self.write(disk, &whole, done)?;
                Some(Change::Lines { rel: note, lines })
            }
            Act::Create { note, text } => {
                vault::make_note(root, &note, &text)?;
                Some(Change::Arrived {
                    rel: note,
                    folder: false,
                    text: Some(text),
                })
            }
            Act::Duplicate { note } => Some(Change::Arrived {
                rel: if template::is_template(&self.templates, &note) {
                    template::duplicate(root, &note)?
                } else {
                    vault::duplicate_note(root, &note)?
                },
                folder: false,
                text: None,
            }),
            Act::Discard {
                rel,
                folder,
                read,
                pins,
                ..
            } => {
                let images = if folder {
                    Vec::new()
                } else {
                    self.images_going(&rel, read, gone, &done.changes)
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
                    text: None,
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

    /// Changes lines of the note where it still has them as they were. Gives back what was
    /// changed, or nothing if it has not.
    fn put_lines(&self, note: &Path, lines: &Lines) -> Result<Option<Lines>> {
        let path = vault::resolve(&self.root, note)?;
        for _ in 0..TRIES {
            let contents = library::read_note(&path)?;
            let (whole, format) = text::decode(&contents);
            let Some(changed) = lines.put(&whole) else {
                return Ok(None);
            };
            match vault::save_note(&path, &text::encode(&changed, format), Some(&contents))? {
                Saved::Written => return Ok(Lines::between(&whole, &changed)),
                Saved::Changed { .. } => {}
            }
        }
        Ok(None)
    }

    /// The images in `assets/` that go to the Trash with a note: those it shows that no
    /// note left behind mentions (see [`images::going_with`]). `gone` is what has gone
    /// already in the same job, and `changes` what it has written, which the index has not
    /// read: a note that was merged into another leaves its images to that.
    fn images_going(
        &self,
        rel: &Path,
        read: bool,
        gone: &[PathBuf],
        changes: &[Change],
    ) -> Vec<PathBuf> {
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
                others.extend(changes.iter().filter_map(|change| match change {
                    Change::Rewritten { now, .. } => Some(now.as_str()),
                    _ => None,
                }));
                others
            });
        images::going_with(&text, rel, others.as_deref())
    }
}

/// Does `job`, whose change to a note is the user's own if `is_theirs`, and otherwise by
/// whatever the whole of the work is by: links that follow.
fn by_user<T>(is_theirs: bool, job: impl FnOnce() -> T) -> T {
    if is_theirs {
        history::writing_by(By::You, job)
    } else {
        job()
    }
}

/// A note's or a folder's name, from its path, for when the library has no title for it.
pub fn stem_of(rel: &Path) -> String {
    rel.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}

impl Change {
    /// What takes it back. `discard` makes the act that deletes what is at a path, which is
    /// a folder if that is said.
    pub fn back(self, discard: impl FnOnce(PathBuf, bool) -> Act) -> Act {
        match self {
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
            Change::Arrived { rel, folder, text } => {
                let mut act = discard(rel, folder);
                if let Act::Discard { holds, .. } = &mut act {
                    *holds = text;
                }
                act
            }
            Change::Rewritten {
                rel,
                was,
                now,
                moves_text,
            } => Act::Rewrite {
                note: rel,
                was: now,
                now: was,
                retag: None,
                moves_text,
            },
            Change::Lines { rel, lines } => Act::Lines {
                note: rel,
                lines: lines.back(),
            },
        }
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

    fn steps(changes: Vec<Change>) -> Steps {
        let mut steps = Steps::default();
        steps.done(
            Way::Forward,
            Step {
                name: "Move",
                retag: None,
                changes,
            },
        );
        steps
    }

    #[test]
    fn a_folder_can_go_anywhere_but_into_itself_or_where_it_is() {
        let can = |folder: &str, into: &str| can_move_folder(Path::new(folder), Path::new(into));
        assert!(can("Work", "Archive"));
        assert!(can("Work/Projects", ""));
        assert!(can("Work/Projects", "Work/Clients"));
        // A name that only starts the same way is another folder.
        assert!(can("Work", "Workshop"));
        // Itself, a folder inside it, and the folder it is in already.
        assert!(!can("Work", "Work"));
        assert!(!can("Work", "Work/Projects"));
        assert!(!can("Work", ""));
        assert!(!can("Work/Projects", "Work"));
        // The notes folder itself is not a folder to move.
        assert!(!can("", "Work"));
    }

    #[test]
    fn what_can_be_taken_back_follows_a_later_move() {
        let mut steps = steps(vec![moved("Inbox/Plan.md", "Work/Plan 2.md", false)]);
        // Moved on: it still goes back to where it was first.
        steps.follow(Path::new("Work/Plan 2.md"), Path::new("Old/Plan 2.md"));
        assert_eq!(
            steps.undo[0].changes,
            [moved("Inbox/Plan.md", "Old/Plan 2.md", false)]
        );
        // Its folder renamed, and the one it goes back to.
        steps.follow(Path::new("Old"), Path::new("Archive"));
        steps.follow(Path::new("Inbox"), Path::new("Unsorted"));
        assert_eq!(
            steps.undo[0].changes,
            [moved("Unsorted/Plan.md", "Archive/Plan 2.md", false)]
        );
        // Given another title: it goes back with that name.
        steps.follow(
            Path::new("Archive/Plan 2.md"),
            Path::new("Archive/Kickoff.md"),
        );
        assert_eq!(
            steps.undo[0].changes,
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
        let mut steps = steps(vec![trashed("1"), trashed("2")]);
        steps.only_in_trash(|id| id == "2");
        assert_eq!(steps.undo[0].changes, [trashed("2")]);
        assert_eq!(steps.names(), (Some("Move"), None));
        steps.only_in_trash(|_| false);
        assert_eq!(steps.names(), (None, None));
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
            moves_text: false,
        };
        let acts = vec![
            rewrite("A.md", "#work\r\n", "#job\r\n"),
            rewrite("B.md", "#work\n", "#job\n"),
            rewrite("Gone.md", "#work\n", "#job\n"),
            Act::RewriteOpen {
                note: "Open.md".into(),
                was: "#work\n".into(),
                now: "#job and typed\n".into(),
                moves_text: false,
            },
        ];
        let done = tools.run(acts, Some(&mut disk), None);
        assert_eq!(done.moved_on, [Path::new("B.md")]);
        assert_eq!(done.failed.len(), 1);
        assert_eq!(done.failed[0].0, Path::new("Gone.md"));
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
    fn a_todo_is_taken_back_though_the_rest_of_its_note_has_changed()
    -> std::result::Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("Plan.md");
        let tools = Tools {
            root: dir.path().to_path_buf(),
            bin: Trash::new(&dir.path().join("data")),
            index: Arc::default(),
            open_text: None,
            now: SystemTime::now(),
            links: PathBuf::from("Links"),
            templates: "Templates".to_owned(),
        };
        let read = || std::fs::read_to_string(&path);
        std::fs::write(&path, "\u{feff}# Plan\r\n\r\n- [x] One\r\n- [ ] Two\r\n")?;
        let ticked = Lines::between("# Plan\n\n- [ ] One\n", "# Plan\n\n- [x] One\n");
        let step = Step::of_lines("Tick", Path::new("Plan.md"), ticked.ok_or("the same")?);
        let mut steps = Steps::default();
        steps.done(Way::Forward, step);
        let turn = |steps: &mut Steps, way: Way| {
            let step = steps.take(way).unwrap_or_else(|| step_named("none"));
            let back = |change: Change| change.back(|_, _| unreachable!("nothing came"));
            let done = tools.run(step.changes.into_iter().map(back).collect(), None, None);
            let changes = done.changes;
            let kept = !changes.is_empty();
            steps.done(
                way,
                Step {
                    changes,
                    ..step_named(step.name)
                },
            );
            (kept, done.moved_on)
        };
        // Something is written over it before it is taken back, and before it is done again.
        std::fs::write(
            &path,
            read()?.replace("# Plan\r\n", "# Plan\r\n\r\nNew.\r\n"),
        )?;
        assert_eq!(turn(&mut steps, Way::Back), (true, Vec::new()));
        let open = "\u{feff}# Plan\r\n\r\nNew.\r\n\r\n- [ ] One\r\n- [ ] Two\r\n";
        assert_eq!(read()?, open);
        std::fs::write(&path, open.replace("New.\r\n\r\n", ""))?;
        assert_eq!(turn(&mut steps, Way::Again), (true, Vec::new()));
        assert_eq!(read()?, "\u{feff}# Plan\r\n\r\n- [x] One\r\n- [ ] Two\r\n");
        // Its own line says something else by now: it is left alone, and that is said.
        let other = read()?.replace("One", "Another");
        std::fs::write(&path, &other)?;
        assert_eq!(turn(&mut steps, Way::Back), (false, vec!["Plan.md".into()]));
        assert_eq!(read()?, other);
        assert_eq!(steps.names(), (None, None));
        Ok(())
    }

    fn step_named(name: &'static str) -> Step {
        Step {
            name,
            retag: None,
            changes: Vec::new(),
        }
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
            holds: None,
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

    #[test]
    fn a_template_is_renamed_and_copied_by_its_files_name()
    -> std::result::Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().join("notes");
        std::fs::create_dir_all(root.join("Templates"))?;
        std::fs::write(root.join("Templates/Trip.md"), "# {{title}}\n")?;
        let tools = Tools {
            root: root.clone(),
            bin: Trash::new(&dir.path().join("data")),
            index: Arc::default(),
            open_text: None,
            now: SystemTime::now(),
            links: PathBuf::from("Links"),
            templates: "Templates".to_owned(),
        };
        let retitle = |note: &str, title: &str| Act::Retitle {
            note: note.into(),
            title: title.into(),
        };
        let duplicate = |note: &str| Act::Duplicate { note: note.into() };
        let done = tools.run(
            vec![
                duplicate("Templates/Trip.md"),
                retitle("Templates/Trip.md", "Holiday"),
                // Ready-made ones, which have no files.
                duplicate("Templates/Project.md"),
                retitle("Templates/Meeting.md", "Team meeting"),
            ],
            None,
            None,
        );
        assert!(done.problems.is_empty());
        let arrived = |rel: &str| Change::Arrived {
            rel: rel.into(),
            folder: false,
            text: None,
        };
        assert_eq!(
            done.changes,
            [
                arrived("Templates/Trip copy.md"),
                moved("Templates/Trip.md", "Templates/Holiday.md", false),
                arrived("Templates/Project copy.md"),
                moved("Templates/Meeting.md", "Templates/Team meeting.md", false),
            ]
        );
        for own in ["Trip copy", "Holiday"] {
            let written = std::fs::read_to_string(root.join(format!("Templates/{own}.md")))?;
            assert_eq!(written, "# {{title}}\n");
        }
        assert!(!root.join("Templates/Project.md").exists());
        Ok(())
    }
}

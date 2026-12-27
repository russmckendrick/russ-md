//! An earlier version of a note as it is looked at: which there are, what one changed, and
//! how that is said (the plan, section 3.25). [`crate::history`] keeps them,
//! [`crate::timeline`] puts them among the other things that happened to the note, and
//! [`crate::compare`] finds the lines that differ.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::activity;
use crate::compare::{self, Kind, Piece};
use crate::compared::{self, Drawn, Shape};
use crate::dates::{self, Date};
use crate::deleted::Trash;
use crate::error::{Error, Result};
use crate::history::{self, By, History};
use crate::lang;
use crate::library::Library;
use crate::timeline::{self, Row, What};
use crate::vault;

/// What the note is being compared with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Against {
    /// One of its versions, by the version's id. `since` compares it with the note as it
    /// is, and not with the version after it.
    Version { id: String, since: bool },
    /// The conflict copy of the note, which holds what the user was typing.
    Copy(PathBuf),
}

/// A row that has the version from before its change.
#[derive(Clone, Copy, Debug)]
pub struct Change<'a> {
    pub at: Option<SystemTime>,
    pub id: &'a str,
    /// The version after it. `None` when that is the note as it is.
    pub next: Option<&'a str>,
    pub by: &'a By,
    /// How many of the changes listed came after it.
    pub later: usize,
}

impl<'a> Change<'a> {
    pub fn of(row: &'a Row) -> Option<Change<'a>> {
        match &row.what {
            What::Changed {
                id,
                next,
                by,
                later,
            } => Some(Change {
                at: row.at,
                id,
                next: next.as_deref(),
                by,
                later: *later,
            }),
            _ => None,
        }
    }
}

/// The note whose versions are listed, as it is now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Whose {
    pub note: PathBuf,
    pub text: String,
    /// Some of the text has been typed and not saved, and is not another app's.
    pub unsaved: bool,
    pub created: Option<SystemTime>,
    pub modified: Option<SystemTime>,
}

/// What has happened to a note, the latest first, and what of it could not be read.
pub fn list(history: &History, data_dir: &Path, whose: &Whose) -> (Vec<Row>, Vec<Error>) {
    let mut problems = Vec::new();
    let versions = history.versions(&whose.note).unwrap_or_else(|problem| {
        problems.push(problem);
        Vec::new()
    });
    let settled = versions.first().is_some_and(|version| {
        version.by.is_none()
            && (whose.unsaved
                || history
                    .read(&whose.note, &version.id)
                    .is_ok_and(|was| history::same_text(&was, &whose.text)))
    });
    let changes = activity::recent(data_dir, usize::MAX).unwrap_or_else(|problem| {
        problems.push(problem);
        Vec::new()
    });
    let changes = activity::of_note(changes, &whose.note);
    let rows = timeline::rows(&versions, settled, &changes, whose.created, whose.modified);
    (rows, problems)
}

/// How many lines the change after the version `id` added and took away. `now` is the note
/// as it is, which is the other side when there is no version after it.
pub fn count(
    history: &History,
    note: &Path,
    id: &str,
    next: Option<&str>,
    now: &str,
) -> Option<(usize, usize)> {
    let was = history.read(note, id).ok()?;
    let after = next.map(|next| history.read(note, next));
    Some(match after {
        Some(after) => compare::compare(&was, &after.ok()?).counts(),
        None => compare::compare(&was, now).counts(),
    })
}

/// A version, or the other side of a conflict, ready to be drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub against: Against,
    /// The text of the version, or of the copy, which Restore or Use My Version puts in
    /// the note.
    pub text: String,
    pub lines: Vec<Drawn>,
    /// The lines that differ, with one either side.
    pub pieces: Vec<Piece>,
    /// How many were added and taken away.
    pub counts: (usize, usize),
    /// Only blank lines differ, so they are shown as lines.
    pub only_blank: bool,
}

impl Shown {
    /// What differs between `was` and `now`. `text` is the one that can be put in the note.
    pub fn of(against: Against, text: String, was: &str, now: &str) -> Shown {
        let comparison = compare::compare(was, now);
        let lines = compared::draw(was, now, &comparison);
        Shown {
            pieces: comparison.excerpt(),
            counts: comparison.counts(),
            only_blank: !lines
                .iter()
                .any(|line| line.kind != Kind::Same && line.shape != Shape::Blank),
            lines,
            text,
            against,
        }
    }

    /// Reads what the note is to be compared with, and compares it. `next` is the version
    /// after a change that is looked at by itself, and `now` the note as it is.
    pub fn read(
        root: &Path,
        history: &History,
        note: &Path,
        against: Against,
        next: Option<&str>,
        now: &str,
    ) -> Result<Shown> {
        match &against {
            Against::Version { id, .. } => {
                let was = history.read(note, id)?;
                match next {
                    Some(next) => {
                        let after = history.read(note, next)?;
                        Ok(Shown::of(against, was.clone(), &was, &after))
                    }
                    None => Ok(Shown::of(against, was.clone(), &was, now)),
                }
            }
            // What is only in the copy, which the user typed, is what is added.
            Against::Copy(copy) => {
                let mine = vault::read_whole(root, copy)?;
                Ok(Shown::of(against, mine.clone(), now, &mine))
            }
        }
    }

    /// The first line that differs, which a comparison opens at.
    pub fn first(&self) -> Option<usize> {
        self.lines.iter().position(|line| line.kind != Kind::Same)
    }
}

/// Deletes every version of every note in `root`, with those of the notes in the Trash.
pub fn clear_all(history: &History, data_dir: &Path, root: &Path) -> Result<()> {
    let bin = Trash::new(data_dir);
    let (entries, _) = bin.list(root);
    let trashed: Vec<PathBuf> = entries
        .iter()
        .map(|entry| bin.dir().join(&entry.id))
        .collect();
    history.clear(&trashed)
}

/// The note that is open and its conflict copy, whichever of the two `open` is, while both
/// are there. A note with several copies is compared with the latest.
pub fn conflict(library: &Library, open: &Path) -> Option<(PathBuf, PathBuf)> {
    if let Some(note) = original(library, open) {
        return Some((note, open.to_path_buf()));
    }
    library
        .notes
        .iter()
        .map(|note| &note.rel)
        .filter(|rel| vault::conflict_original(rel).as_deref() == Some(open))
        .max()
        .map(|copy| (open.to_path_buf(), copy.clone()))
}

/// The note a conflict copy came from, while it is still there.
pub fn original(library: &Library, copy: &Path) -> Option<PathBuf> {
    vault::conflict_original(copy).filter(|note| library.note_at(note).is_some())
}

// ----- In words --------------------------------------------------------------------------

/// The time something was, `14:32`.
pub fn time_of(at: Option<SystemTime>) -> String {
    at.and_then(dates::local)
        .map(|when| format!("{:02}:{:02}", when.hour, when.minute))
        .unwrap_or_default()
}

/// The day and the time, `Yesterday, 14:32`.
pub fn when_of(at: Option<SystemTime>, today: Date) -> String {
    at.and_then(dates::local)
        .map(|when| {
            let day = dates::relative_day(when.date, today);
            format!("{day}, {}", time_of(at))
        })
        .unwrap_or_default()
}

/// "Today" and "Yesterday" as they are written after other words.
pub fn in_a_sentence(day: String) -> String {
    if day == lang::common::today() || day == lang::common::yesterday() {
        day.to_lowercase()
    } else {
        day
    }
}

/// When the note was last changed, as the row for how it is now says it.
pub fn last_edited(at: Option<SystemTime>, today: Date) -> String {
    match at.and_then(dates::local) {
        Some(when) => {
            let day = in_a_sentence(dates::relative_day(when.date, today));
            lang::history::last_edited(&day, time_of(at))
        }
        None => String::new(),
    }
}

/// What stands over the comparison of a whole note: which version it is, "Before your edit,
/// today at 14:32", and what putting it back does.
pub fn headline(
    change: &Change<'_>,
    counts: Option<(usize, usize)>,
    today: Date,
) -> (String, String) {
    let when = change
        .at
        .and_then(dates::local)
        .map_or_else(String::new, |at| {
            let day = in_a_sentence(dates::relative_day(at.date, today));
            lang::history::at(&day, time_of(change.at))
        });
    let counts = counts.map_or_else(String::new, |(added, removed)| {
        format!("{}. ", lang::history::added_taken_away(added, removed))
    });
    (
        format!("{}{when}", timeline::before(change.by)),
        format!("{counts}{}.", timeline::undoes(change.later)),
    )
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::library;

    type Test = std::result::Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn only_today_and_yesterday_lose_their_capital_in_a_sentence() {
        assert_eq!(in_a_sentence("Today".into()), "today");
        assert_eq!(in_a_sentence("Tuesday".into()), "Tuesday");
    }

    #[test]
    fn a_version_is_ready_with_its_lines_and_what_is_left_out() {
        let was = "# Plan\n\none\ntwo\nthree\nfour\n";
        let now = "# Plan\n\none\ntwo\nthree\nfive\n";
        let against = Against::Version {
            id: "a".into(),
            since: true,
        };
        let shown = Shown::of(against, was.into(), was, now);
        assert_eq!(shown.counts, (1, 1));
        assert_eq!(shown.text, was);
        assert!(!shown.only_blank);
        assert!(matches!(shown.pieces[0], Piece::Gap(3)));
        assert_eq!(shown.first(), Some(5));
        let blank = Shown::of(Against::Copy("b".into()), String::new(), "a\n", "a\n\n");
        assert!(blank.only_blank);
    }

    #[test]
    fn the_changes_of_a_note_are_listed_and_each_can_be_read() -> Test {
        let dir = tempfile::tempdir()?;
        let (root, data) = (dir.path().join("notes"), dir.path().join("data"));
        fs::create_dir_all(&root)?;
        fs::write(root.join("Plan.md"), "one\n")?;
        let history = History::new(&data, &root);
        let note = Path::new("Plan.md");
        for (was, now) in [("one\n", "two\n"), ("two\n", "two\nthree\n")] {
            history::writing(&history, By::Outside, || {
                vault::save_note(&root.join(note), now, Some(was))
            })?;
        }
        let whose = Whose {
            note: note.to_path_buf(),
            text: "two\nthree\n".into(),
            unsaved: false,
            created: None,
            modified: None,
        };
        let (rows, problems) = list(&history, &data, &whose);
        assert!(problems.is_empty());
        let changes: Vec<Change<'_>> = rows.iter().filter_map(Change::of).collect();
        assert_eq!(changes.len(), 2);
        assert_eq!((changes[0].next, changes[0].later), (None, 0));
        let count =
            |change: &Change<'_>| count(&history, note, change.id, change.next, &whose.text);
        assert_eq!(count(&changes[0]), Some((1, 0)));
        assert_eq!(count(&changes[1]), Some((1, 1)));
        let look = |since: bool, next| {
            let against = Against::Version {
                id: changes[1].id.to_owned(),
                since,
            };
            Shown::read(&root, &history, note, against, next, &whose.text)
        };
        assert_eq!(look(false, changes[1].next)?.counts, (1, 1));
        assert_eq!(look(true, None)?.counts, (2, 1));
        Ok(())
    }

    #[test]
    fn a_conflict_is_known_from_either_side() -> Test {
        let dir = tempfile::tempdir()?;
        for name in [
            "Plan.md",
            "Plan (conflict 2026-12-19 14.32).md",
            "Plan (conflict 2026-12-20 09.00).md",
            "Gone (conflict 2026-12-20 09.00).md",
        ] {
            fs::write(dir.path().join(name), "Text\n")?;
        }
        let library = library::scan(dir.path(), library::Places::default())?;
        let latest = PathBuf::from("Plan (conflict 2026-12-20 09.00).md");
        let first = PathBuf::from("Plan (conflict 2026-12-19 14.32).md");
        let note = PathBuf::from("Plan.md");
        assert_eq!(conflict(&library, &note), Some((note.clone(), latest)));
        assert_eq!(conflict(&library, &first), Some((note, first.clone())));
        let alone = Path::new("Gone (conflict 2026-12-20 09.00).md");
        assert_eq!(conflict(&library, alone), None);
        Ok(())
    }
}

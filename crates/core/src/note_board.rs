//! The notes of a folder, or with a tag, as a board (the plan, section 3.42).
//!
//! The column a note is in is what its front matter says its `status` is, whatever word that
//! is, so a folder whose notes say `status: draft` and `status: published` is a board of those
//! two already. Those that say nothing are in the first column. A note that goes to another
//! column has that one field changed and no other byte ([`crate::front_matter::with_status`]).
//!
//! What no note can say is kept with the app's own state, beside the icon of the folder
//! ([`crate::folders`]): that the place is shown as a board, and what its columns are and in
//! which order. So a column that its last note has left is still there. Without that, the
//! columns are those of the notes, by name.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::lines::Lines;
use crate::vault::Saved;
use crate::{Error, Result, front_matter, lang, library, text, vault};

/// The most characters that the name of a new column has.
const LONGEST: usize = 60;
/// How many times a note that something else is writing is tried.
const TRIES: usize = 3;

/// Whose notes a board has.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    /// Those in a folder and in the folders in it.
    Folder(PathBuf),
    /// Those with a tag, by its key, or with one under it.
    Tag(String),
}

/// What is kept about the board of a place.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Board {
    /// The place is shown as a board.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub shown: bool,
    /// Its columns in order, but for the one of the notes with no status.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub columns: Vec<String>,
}

impl Board {
    pub fn is_plain(&self) -> bool {
        *self == Board::default()
    }
}

/// A status as it is compared: `In progress` and `in progress` are one.
pub fn key(status: &str) -> String {
    let words = status.split_whitespace().collect::<Vec<_>>();
    words.join(" ").to_lowercase()
}

/// What was typed as the name of a column, or `None` when there is nothing in it.
pub fn named(typed: &str) -> Option<String> {
    let typed = typed.replace(char::is_control, " ");
    let tidy = typed.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut: String = tidy.chars().take(LONGEST).collect();
    let cut = cut.trim_end();
    (!cut.is_empty()).then(|| cut.to_owned())
}

/// A column with the notes in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lane {
    /// The status that it is for, as the notes write it. `None` is no status.
    pub status: Option<String>,
    /// Which of the notes that were given are in it, in their order.
    pub notes: Vec<usize>,
}

impl Lane {
    /// What it is called.
    pub fn name(&self) -> &str {
        match &self.status {
            Some(status) => status,
            None => lang::board::no_status(),
        }
    }

    /// Whether a note that says `status` is one of its own.
    pub fn is_of(&self, status: Option<&str>) -> bool {
        self.status.as_deref().map(key) == status.map(key)
    }
}

/// The columns, with the notes that say each status, one for each of `statuses`. Those that
/// are kept come first and in their order, and then any others, by name.
pub fn lanes<'a>(
    kept: &[String],
    statuses: impl IntoIterator<Item = Option<&'a str>>,
) -> Vec<Lane> {
    let mut none = Vec::new();
    let mut found: BTreeMap<String, (&str, Vec<usize>)> = BTreeMap::new();
    for (at, status) in statuses.into_iter().enumerate() {
        match status {
            Some(status) => {
                let entry = found.entry(key(status));
                entry.or_insert((status, Vec::new())).1.push(at);
            }
            None => none.push(at),
        }
    }
    let mut lanes = vec![Lane {
        status: None,
        notes: none,
    }];
    for name in kept {
        if lanes[1..].iter().any(|lane| lane.is_of(Some(name))) {
            continue;
        }
        lanes.push(Lane {
            status: Some(name.clone()),
            notes: found
                .remove(&key(name))
                .map_or_else(Vec::new, |(_, notes)| notes),
        });
    }
    lanes.extend(found.into_values().map(|(name, notes)| Lane {
        status: Some(name.to_owned()),
        notes,
    }));
    lanes
}

/// The names of the columns, as they are kept.
pub fn names(lanes: &[Lane]) -> Vec<String> {
    lanes
        .iter()
        .filter_map(|lane| lane.status.clone())
        .collect()
}

/// The names with one put in another's place, and the rest moved along. `None` when nothing
/// would change.
pub fn moved(names: &[String], name: &str, to: usize) -> Option<Vec<String>> {
    let from = names.iter().position(|known| key(known) == key(name))?;
    let to = to.min(names.len() - 1);
    let mut names = names.to_vec();
    let name = names.remove(from);
    names.insert(to, name);
    (from != to).then_some(names)
}

/// Gives the note at `path` a status, or takes it away. What comes back is the lines that were
/// changed, or `None` when it says so already.
pub fn set_status(path: &Path, to: Option<&str>) -> Result<Option<Lines>> {
    let failed = |why: &str| {
        let why = std::io::Error::other(why.to_owned());
        Err(Error::io(lang::doing::to_change_the_status_of(), path, why))
    };
    for _ in 0..TRIES {
        let contents = library::read_note(path)?;
        let (whole, format) = text::decode(&contents);
        let changed = match front_matter::with_status(&whole, to) {
            Ok(Some(changed)) => changed,
            Ok(None) => return Ok(None),
            Err(front_matter::NotExactly) => {
                return failed(lang::board::its_front_matter_cannot_be_changed());
            }
        };
        match vault::save_note(path, &text::encode(&changed, format), Some(&contents))? {
            Saved::Written => return Ok(Lines::between(&whole, &changed)),
            Saved::Changed { .. } => {}
        }
    }
    failed(lang::common::the_note_kept_changing_while_it())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn told(lanes: &[Lane]) -> Vec<(&str, Vec<usize>)> {
        let told = lanes.iter().map(|lane| (lane.name(), lane.notes.clone()));
        told.collect()
    }

    #[test]
    fn the_columns_are_what_the_notes_say() {
        let statuses = [Some("published"), None, Some("draft"), Some("Draft"), None];
        assert_eq!(
            told(&lanes(&[], statuses)),
            [
                ("No status", vec![1, 4]),
                ("draft", vec![2, 3]),
                ("published", vec![0])
            ]
        );
        assert_eq!(told(&lanes(&[], [])), [("No status", vec![])]);
    }

    #[test]
    fn the_ones_that_are_kept_come_first_and_stay_when_they_are_empty() {
        let kept = ["Idea", "draft", "Review", "idea"].map(str::to_owned);
        let statuses = [Some("Draft"), Some("archived"), None];
        assert_eq!(
            told(&lanes(&kept, statuses)),
            [
                ("No status", vec![2]),
                ("Idea", vec![]),
                ("draft", vec![0]),
                ("Review", vec![]),
                ("archived", vec![1])
            ]
        );
    }

    #[test]
    fn a_column_goes_to_another_place() {
        let names = ["a", "b", "c"].map(str::to_owned);
        assert_eq!(moved(&names, "C", 0).unwrap(), ["c", "a", "b"]);
        assert_eq!(moved(&names, "a", 9).unwrap(), ["b", "c", "a"]);
        assert_eq!(moved(&names, "b", 1), None);
        assert_eq!(moved(&names, "d", 1), None);
    }

    #[test]
    fn a_name_is_tidied() {
        assert_eq!(named("  In\tprogress \n").as_deref(), Some("In progress"));
        assert_eq!(named(" \n"), None);
        assert_eq!(named(&"x".repeat(90)).map(|name| name.len()), Some(LONGEST));
    }

    #[test]
    fn a_note_is_written_with_its_own_line_endings_and_can_be_put_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Note.md");
        let was = "\u{feff}---\r\ntags: [a]\r\nstatus: draft\r\n---\r\n# Note\r\n\r\nText\r\n";
        std::fs::write(&path, was).unwrap();
        let lines = set_status(&path, Some("published")).unwrap().unwrap();
        let now = std::fs::read_to_string(&path).unwrap();
        assert_eq!(now, was.replace("draft", "published"));
        assert_eq!(set_status(&path, Some("published")).unwrap(), None);
        let (whole, format) = text::decode(&now);
        let back = lines.back().put(&whole).unwrap();
        assert_eq!(text::encode(&back, format), was);
    }

    #[test]
    fn a_note_with_no_front_matter_is_given_some_and_loses_it_again() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Note.md");
        std::fs::write(&path, "# Note\n\nText\n").unwrap();
        let lines = set_status(&path, Some("draft")).unwrap().unwrap();
        let read = || std::fs::read_to_string(&path).unwrap();
        assert_eq!(read(), "---\nstatus: draft\n---\n# Note\n\nText\n");
        assert_eq!(lines.back().put(&read()).unwrap(), "# Note\n\nText\n");
        set_status(&path, None).unwrap();
        assert_eq!(read(), "# Note\n\nText\n");
    }

    #[test]
    fn what_cannot_be_changed_exactly_is_left_and_said() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Note.md");
        let was = "---\nstatus: [draft, late]\n---\n# Note\n";
        std::fs::write(&path, was).unwrap();
        let said = set_status(&path, Some("published"))
            .unwrap_err()
            .to_string();
        assert!(said.contains("front matter"), "{said}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), was);
    }
}

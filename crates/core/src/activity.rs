//! The list of every change an assistant has made (the plan, sections 3.10 and 5.7).
//!
//! The MCP server adds a line here each time it changes a note, and Settings → AI access
//! shows the latest. The file is the app's own and lives with the settings, never in the
//! notes folder. It is one JSON object a line, added to with a single write, so that two
//! servers started by two assistants can both add to it.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

const FILE_NAME: &str = "activity.jsonl";
/// Past this size the oldest lines are dropped.
const TRIM_AT: u64 = 512 * 1024;
/// How many lines are kept when they are.
const KEEP: usize = 1000;

/// What an assistant did to a note.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    /// Added an entry to a daily note.
    DailyEntry,
    /// Made a new note.
    Created,
    /// Added text to the end of a note, or of one of its sections.
    Appended,
    /// Replaced a passage.
    Replaced,
    /// Ticked or unticked a task.
    TaskSet,
    /// Moved or renamed a note.
    Moved,
}

impl Change {
    /// What was done, as the start of a line that ends with the note's name.
    pub fn label(self) -> &'static str {
        match self {
            Change::DailyEntry => "Added an entry to",
            Change::Created => "Created",
            Change::Appended => "Added to",
            Change::Replaced => "Changed text in",
            Change::TaskSet => "Ticked or unticked a task in",
            Change::Moved => "Moved",
        }
    }

    /// The same, after the assistant's name, where the note is the one being looked at.
    pub fn to_this_note(self) -> &'static str {
        match self {
            Change::DailyEntry => "added an entry",
            Change::Created => "created this note",
            Change::Appended => "added to this note",
            Change::Replaced => "changed some text",
            Change::TaskSet => "ticked or unticked a task",
            Change::Moved => "moved this note",
        }
    }
}

/// One change, as the list keeps it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// When, in seconds since the start of 1970.
    pub at: i64,
    /// The assistant's name, as it gave it.
    pub assistant: String,
    pub change: Change,
    /// The note, as a path inside the notes folder. For a move, where it is now.
    pub note: PathBuf,
    /// For a move, where the note was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<PathBuf>,
}

/// Where the list is kept, in the folder the app keeps its state in.
pub fn file(data_dir: &Path) -> PathBuf {
    data_dir.join(FILE_NAME)
}

/// Adds a change to the list.
pub fn record(data_dir: &Path, entry: &Entry) -> Result<()> {
    fs::create_dir_all(data_dir).map_err(|error| Error::io("create", data_dir, error))?;
    let path = file(data_dir);
    let mut line = serde_json::to_string(entry).map_err(|error| Error::Format {
        what: "a line of the activity list",
        path: path.clone(),
        detail: error.to_string(),
    })?;
    line.push('\n');
    let mut list = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|error| Error::io("open", &path, error))?;
    // One write, so that lines from two servers never run into each other.
    list.write_all(line.as_bytes())
        .map_err(|error| Error::io("add to", &path, error))?;
    let size = list.metadata().map(|found| found.len()).unwrap_or(0);
    drop(list);
    if size > TRIM_AT {
        trim(&path)?;
    }
    Ok(())
}

/// Drops all but the latest lines.
fn trim(path: &Path) -> Result<()> {
    let text = fs::read_to_string(path).map_err(|error| Error::io("read", path, error))?;
    let lines: Vec<&str> = text.lines().collect();
    let kept = &lines[lines.len().saturating_sub(KEEP)..];
    let mut shorter = kept.join("\n");
    shorter.push('\n');
    crate::fs::write_atomic(path, shorter.as_bytes())
}

/// The latest changes, newest first, `most` at the most. No list yet is an empty one. A
/// line that cannot be read, such as one a newer version wrote, is left out.
pub fn recent(data_dir: &Path, most: usize) -> Result<Vec<Entry>> {
    let path = file(data_dir);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(Error::io("read", &path, error)),
    };
    Ok(text
        .lines()
        .rev()
        .filter_map(|line| serde_json::from_str(line).ok())
        .take(most)
        .collect())
}

/// The changes made to the note that is now at `note`, from a list that is newest first. A
/// note that an assistant moved is followed back to where it was.
pub fn of_note(list: Vec<Entry>, note: &Path) -> Vec<Entry> {
    let mut name = note.to_path_buf();
    list.into_iter()
        .filter(|entry| {
            if entry.note != name {
                return false;
            }
            if let Some(from) = &entry.from {
                name.clone_from(from);
            }
            true
        })
        .collect()
}

/// When a change was made, as the list shows it: "Today, 14:32", "Yesterday, 09:05",
/// "Tuesday, 16:40", "12 December, 08:00". `at` is in seconds since the start of 1970.
pub fn when_label(at: i64, today: crate::dates::Date) -> String {
    let moment = u64::try_from(at)
        .ok()
        .and_then(|seconds| {
            std::time::UNIX_EPOCH.checked_add(std::time::Duration::from_secs(seconds))
        })
        .and_then(crate::dates::local);
    let Some(when) = moment else {
        return String::new();
    };
    let day = crate::dates::relative_label(when, today);
    if when.date == today {
        // Already carries the time.
        day
    } else {
        format!("{day}, {:02}:{:02}", when.hour, when.minute)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary() -> Result<tempfile::TempDir> {
        tempfile::tempdir().map_err(|e| Error::io("create", Path::new("a temporary folder"), e))
    }

    fn entry(at: i64, note: &str) -> Entry {
        Entry {
            at,
            assistant: "Claude".to_owned(),
            change: Change::Appended,
            note: PathBuf::from(note),
            from: None,
        }
    }

    #[test]
    fn a_time_is_shown_with_its_day() {
        let Some(clock) = crate::dates::Clock::starting_at("2026-12-19T14:32:00") else {
            panic!("the clock could not be set");
        };
        let today = clock.today();
        let now = clock.seconds();
        assert_eq!(when_label(now, today), "Today, 14:32");
        assert_eq!(when_label(now - 86_400, today), "Yesterday, 14:32");
        assert_eq!(when_label(now - 3 * 86_400, today), "Wednesday, 14:32");
        assert_eq!(when_label(now - 14 * 86_400, today), "5 December, 14:32");
        // A time that cannot be one is shown as nothing, not as a wrong day.
        assert_eq!(when_label(-1, today), "");
    }

    #[test]
    fn no_list_is_an_empty_list() -> Result<()> {
        let dir = temporary()?;
        assert!(recent(dir.path(), 10)?.is_empty());
        // Reading makes nothing.
        assert!(!file(dir.path()).exists());
        Ok(())
    }

    #[test]
    fn the_latest_changes_come_first() -> Result<()> {
        let dir = temporary()?;
        let data = dir.path().join("made on the first change");
        for at in 1..=5 {
            record(&data, &entry(at, &format!("Work/Note {at}.md")))?;
        }
        let latest = recent(&data, 3)?;
        assert_eq!(
            latest.iter().map(|entry| entry.at).collect::<Vec<_>>(),
            [5, 4, 3]
        );
        assert_eq!(latest[0].note, Path::new("Work/Note 5.md"));
        assert_eq!(recent(&data, 99)?.len(), 5);
        Ok(())
    }

    #[test]
    fn a_move_remembers_where_the_note_was() -> Result<()> {
        let dir = temporary()?;
        let moved = Entry {
            change: Change::Moved,
            from: Some(PathBuf::from("Inbox/Idea.md")),
            ..entry(7, "Work/Idea.md")
        };
        record(dir.path(), &moved)?;
        record(dir.path(), &entry(8, "Work/Idea.md"))?;
        let text = fs::read_to_string(file(dir.path()))
            .map_err(|error| Error::io("read", dir.path(), error))?;
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines[0],
            r#"{"at":7,"assistant":"Claude","change":"moved","note":"Work/Idea.md","from":"Inbox/Idea.md"}"#
        );
        // A change that is not a move has no such key.
        assert!(!lines[1].contains("from"));
        assert_eq!(recent(dir.path(), 5)?[1], moved);
        Ok(())
    }

    #[test]
    fn a_line_that_cannot_be_read_is_left_out() -> Result<()> {
        let dir = temporary()?;
        record(dir.path(), &entry(1, "A.md"))?;
        let path = file(dir.path());
        let mut text =
            fs::read_to_string(&path).map_err(|error| Error::io("read", &path, error))?;
        text.push_str("not json\n{\"at\":2,\"assistant\":\"X\",\"change\":\"from the future\",\"note\":\"B.md\"}\n");
        fs::write(&path, text).map_err(|error| Error::io("write", &path, error))?;
        record(dir.path(), &entry(3, "C.md"))?;
        let read = recent(dir.path(), 10)?;
        assert_eq!(
            read.iter().map(|entry| entry.at).collect::<Vec<_>>(),
            [3, 1]
        );
        Ok(())
    }

    #[test]
    fn a_long_list_loses_its_oldest_lines() -> Result<()> {
        let dir = temporary()?;
        let path = file(dir.path());
        // Just under the size at which the list is trimmed, in lines like real ones.
        let line = serde_json::to_string(&entry(0, &"long name ".repeat(20))).map_err(|error| {
            Error::Format {
                what: "a line",
                path: path.clone(),
                detail: error.to_string(),
            }
        })?;
        let lines = (TRIM_AT as usize / (line.len() + 1)) + 1;
        let mut text = String::new();
        for _ in 0..lines {
            text.push_str(&line);
            text.push('\n');
        }
        fs::write(&path, text).map_err(|error| Error::io("write", &path, error))?;
        assert!(lines > KEEP);

        record(dir.path(), &entry(42, "Newest.md"))?;
        let kept = recent(dir.path(), usize::MAX)?;
        assert_eq!(kept.len(), KEEP);
        assert_eq!(kept[0].at, 42);
        Ok(())
    }

    #[test]
    fn a_note_s_changes_follow_it_back_through_a_move() {
        let moved = Entry {
            change: Change::Moved,
            from: Some("Inbox/Plan.md".into()),
            ..entry(3, "Work/Plan.md")
        };
        let list = vec![
            entry(5, "Work/Plan.md"),
            entry(4, "Inbox/Plan.md"),
            moved,
            entry(2, "Inbox/Plan.md"),
            entry(1, "Other.md"),
        ];
        let at: Vec<_> = of_note(list, Path::new("Work/Plan.md"))
            .iter()
            .map(|entry| entry.at)
            .collect();
        // The one at 4 is a new note that took the old name.
        assert_eq!(at, [5, 3, 2]);
    }
}

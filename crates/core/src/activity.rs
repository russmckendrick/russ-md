//! The list of every change an assistant has made (the plan, sections 3.10 and 5.7).
//!
//! The MCP server adds a line here each time it changes a note, and Settings → AI access
//! shows them by day. The file is the app's own and lives with the settings, never in the
//! notes folder. It is one JSON object a line, added to with a single write, so that two
//! servers started by two assistants can both add to it.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::dates::{self, Date, LocalTime};
use crate::{Error, Result, lang};

const FILE_NAME: &str = "activity.jsonl";
/// Past this size the oldest lines are dropped.
const TRIM_AT: u64 = 4 * 1024 * 1024;
/// How many lines are kept when they are: some months of a busy assistant. Fewer are if
/// these come to more than half of [`TRIM_AT`], or a list of long names would be written
/// again at every change.
const KEEP: usize = 10_000;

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
    /// Put a task in another column of the board.
    TaskMoved,
    /// Moved or renamed a note.
    Moved,
}

impl Change {
    /// What was done, as the start of a line that ends with the note's name.
    pub fn label(self) -> &'static str {
        match self {
            Change::DailyEntry => lang::assistants::added_an_entry_to(),
            Change::Created => lang::common::created(),
            Change::Appended => lang::assistants::added_to(),
            Change::Replaced => lang::assistants::changed_text_in(),
            Change::TaskSet => lang::assistants::ticked_or_unticked_a_todo_in(),
            Change::TaskMoved => lang::assistants::moved_a_todo_on_the_board_in(),
            Change::Moved => lang::assistants::moved(),
        }
    }

    /// The same, after the assistant's name, where the note is the one being looked at.
    pub fn to_this_note(self) -> &'static str {
        match self {
            Change::DailyEntry => lang::assistants::added_an_entry(),
            Change::Created => lang::assistants::created_this_note(),
            Change::Appended => lang::assistants::added_to_this_note(),
            Change::Replaced => lang::assistants::changed_some_text(),
            Change::TaskSet => lang::assistants::ticked_or_unticked_a_todo(),
            Change::TaskMoved => lang::assistants::moved_a_todo_on_the_board(),
            Change::Moved => lang::assistants::moved_this_note(),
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
    fs::create_dir_all(data_dir)
        .map_err(|error| Error::io(lang::doing::to_create(), data_dir, error))?;
    let path = file(data_dir);
    let mut line = serde_json::to_string(entry).map_err(|error| Error::Format {
        what: lang::assistants::a_line_of_the_activity_list(),
        path: path.clone(),
        detail: error.to_string(),
    })?;
    line.push('\n');
    let mut list = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|error| Error::io(lang::doing::to_open(), &path, error))?;
    // One write, so that lines from two servers never run into each other.
    list.write_all(line.as_bytes())
        .map_err(|error| Error::io(lang::doing::to_add_to(), &path, error))?;
    let size = list.metadata().map(|found| found.len()).unwrap_or(0);
    drop(list);
    if size > TRIM_AT {
        trim(&path)?;
    }
    Ok(())
}

/// Drops all but the latest lines.
fn trim(path: &Path) -> Result<()> {
    let text =
        fs::read_to_string(path).map_err(|error| Error::io(lang::doing::to_read(), path, error))?;
    let mut from = text.len();
    for line in text.split_inclusive('\n').rev().take(KEEP) {
        if (text.len() - from + line.len()) as u64 > TRIM_AT / 2 {
            break;
        }
        from -= line.len();
    }
    crate::fs::write_atomic(path, &text.as_bytes()[from..])
}

/// The latest changes, newest first, `most` at the most. No list yet is an empty one. A
/// line that cannot be read, such as one a newer version wrote, is left out.
pub fn recent(data_dir: &Path, most: usize) -> Result<Vec<Entry>> {
    let path = file(data_dir);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(Error::io(lang::doing::to_read(), &path, error)),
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

/// The changes by the day each was made, from a list that is newest first. Each day's are
/// newest first too. One with a time that cannot be one is on no day and is left out.
pub fn by_day(list: Vec<Entry>) -> BTreeMap<Date, Vec<Entry>> {
    let mut days: BTreeMap<Date, Vec<Entry>> = BTreeMap::new();
    for entry in list {
        if let Some(when) = moment(entry.at) {
            days.entry(when.date).or_default().push(entry);
        }
    }
    days
}

/// The day whose changes are listed under the month of `month`: the one that was `chosen`
/// if it is in that month, or else the latest that has any.
pub fn day_to_list(
    days: &BTreeMap<Date, Vec<Entry>>,
    month: Date,
    chosen: Option<Date>,
) -> Option<Date> {
    chosen
        .filter(|day| days.contains_key(day) && dates::same_month(*day, month))
        .or_else(|| {
            days.keys()
                .rev()
                .find(|day| dates::same_month(**day, month))
                .copied()
        })
}

/// The time of day a change was made: `14:32`. `at` is in seconds since the start of 1970.
pub fn time_label(at: i64) -> String {
    moment(at)
        .map(|when| format!("{:02}:{:02}", when.hour, when.minute))
        .unwrap_or_default()
}

fn moment(at: i64) -> Option<LocalTime> {
    let seconds = std::time::Duration::from_secs(u64::try_from(at).ok()?);
    dates::local(std::time::UNIX_EPOCH.checked_add(seconds)?)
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
    fn changes_are_gathered_by_the_day_they_were_made() {
        let Some(clock) = crate::dates::Clock::starting_at("2026-12-19T14:32:00") else {
            panic!("the clock could not be set");
        };
        let (today, now) = (clock.today(), clock.seconds());
        let day = 86_400;
        let days = by_day(vec![
            entry(now, "Three.md"),
            entry(now - 60, "Two.md"),
            entry(now - 3 * day, "One.md"),
            entry(now - 40 * day, "Old.md"),
            // A time that cannot be one is on no day, not on a wrong one.
            entry(-1, "Never.md"),
        ]);
        let counts: Vec<_> = days.values().map(Vec::len).collect();
        assert_eq!(counts, [1, 1, 2]);
        assert_eq!(days[&today][0].note, Path::new("Three.md"));
        assert_eq!(time_label(now), "14:32");
        assert_eq!(time_label(now - 60), "14:31");
        assert_eq!(time_label(-1), "");

        // The latest day of the month that has any, unless one of that month was chosen.
        let earlier = dates::add_days(today, -3);
        let november = dates::add_months(today, -1);
        assert_eq!(day_to_list(&days, today, None), Some(today));
        assert_eq!(day_to_list(&days, today, Some(earlier)), Some(earlier));
        let quiet = dates::add_days(today, -1);
        assert_eq!(day_to_list(&days, today, Some(quiet)), Some(today));
        let old = dates::add_days(today, -40);
        assert_eq!(day_to_list(&days, november, Some(earlier)), Some(old));
        assert_eq!(day_to_list(&days, dates::add_months(today, -2), None), None);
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

    /// Fills the list to just past the size at which it is trimmed, with lines about a note
    /// called `name`, and adds one more. Gives how many there were.
    fn overfilled(data_dir: &Path, name: &str) -> Result<usize> {
        let path = file(data_dir);
        let mut line = serde_json::to_string(&entry(0, name)).map_err(|error| Error::Format {
            what: "a line",
            path: path.clone(),
            detail: error.to_string(),
        })?;
        line.push('\n');
        let lines = TRIM_AT as usize / line.len() + 1;
        fs::write(&path, line.repeat(lines)).map_err(|error| Error::io("write", &path, error))?;
        record(data_dir, &entry(42, "Newest.md"))?;
        Ok(lines)
    }

    #[test]
    fn a_long_list_loses_its_oldest_lines() -> Result<()> {
        let dir = temporary()?;
        assert!(overfilled(dir.path(), "Work/A plan.md")? > KEEP);
        let kept = recent(dir.path(), usize::MAX)?;
        assert_eq!(kept.len(), KEEP);
        assert_eq!(kept[0].at, 42);
        Ok(())
    }

    #[test]
    fn a_list_of_long_names_is_not_written_again_at_every_change() -> Result<()> {
        let dir = temporary()?;
        assert!(overfilled(dir.path(), &"long name ".repeat(60))? < KEEP);
        let size = |dir: &Path| fs::metadata(file(dir)).map(|found| found.len());
        let after = size(dir.path()).map_err(|error| Error::io("read", dir.path(), error))?;
        assert!(after <= TRIM_AT / 2, "{after}");
        let kept = recent(dir.path(), usize::MAX)?;
        assert_eq!(kept[0].at, 42);
        // Whole lines are kept: none is cut in two.
        assert_eq!(kept.last().map(|entry| entry.at), Some(0));
        assert!(kept.len() > 1000);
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

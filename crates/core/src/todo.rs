//! Todos: the Todo section at the top of a daily note, the items added to it, and every
//! checkbox item in the notes gathered into one list (the plan, section 3.14).
//!
//! A new daily note is made with a Todo section under its date:
//!
//! ```markdown
//! # Sunday 20 December 2026
//!
//! ## Todo
//!
//! - [ ] Book the room
//! - [ ] Send the agenda
//! ```
//!
//! An item is added at the top of the list in that section, so the latest comes first. A
//! daily note made before the section existed, or one where it was taken out, is given the
//! section only when an item is added to it: under the note's title, or at the top of its
//! body when it has none.
//! Nothing else in the note changes. Front matter, a byte order mark and Windows line
//! endings are kept.
//!
//! Nothing here reads a clock: the date is an argument.

use std::path::{Path, PathBuf};

use jiff::civil::Date;

use crate::library::{self, Library};
use crate::passage::{self, Task};
use crate::vault::{self, Saved};
use crate::{Error, Result, daily, note, text};

/// What the section is headed. A heading that says `Todo`, `To do`, `To-do` or `Todos`,
/// in any case and at any level, is taken as the section.
pub const HEADING: &str = "Todo";

/// How many times an item is tried again when something else writes the note between
/// reading it and writing it, as an entry is.
const TRIES: usize = 5;

/// The section's heading line, as a new daily note has it.
pub fn heading_line() -> String {
    format!("## {HEADING}")
}

/// Whether a heading's text names the Todo section.
pub fn is_heading(text: &str) -> bool {
    let folded: String = text
        .trim()
        .chars()
        .filter(|character| !matches!(character, ' ' | '-'))
        .flat_map(char::to_lowercase)
        .collect();
    matches!(folded.as_str(), "todo" | "todos")
}

/// The items in what was typed: one for each line with something on it, with white space
/// taken off and any list mark or box typed out of habit dropped, so that `- [ ] Call Sam`
/// is the item `Call Sam` and not `- [ ] - [ ] Call Sam`.
pub fn items(typed: &str) -> Vec<String> {
    typed
        .lines()
        .filter_map(|line| {
            let mut rest = line.trim();
            for mark in ["- ", "* ", "+ "] {
                if let Some(inner) = rest.strip_prefix(mark) {
                    rest = inner.trim_start();
                    break;
                }
            }
            for task in ["[ ]", "[x]", "[X]"] {
                if let Some(inner) = rest.strip_prefix(task) {
                    rest = inner.trim_start();
                    break;
                }
            }
            (!rest.is_empty()).then(|| rest.to_owned())
        })
        .collect()
}

/// Text to put into a note, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Insertion {
    /// In bytes of the note.
    pub at: usize,
    pub text: String,
}

impl Insertion {
    /// The note with this put in.
    pub fn apply(&self, note: &str) -> String {
        let mut changed = String::with_capacity(note.len() + self.text.len());
        changed.push_str(&note[..self.at]);
        changed.push_str(&self.text);
        changed.push_str(&note[self.at..]);
        changed
    }
}

/// What to put into `note` to add what was typed to its Todo section, making the section
/// if the note has none. `note` is the note's text as the editor holds it, with `\n` line
/// ends. `None` when nothing but white space was typed.
pub fn insertion(note: &str, typed: &str) -> Option<Insertion> {
    let items = items(typed);
    if items.is_empty() {
        return None;
    }
    let headings = passage::headings(note);
    let found = headings
        .iter()
        .enumerate()
        .find(|(_, heading)| is_heading(&heading.text));
    let Some((number, heading)) = found else {
        return Some(new_section(note, &headings, &items));
    };
    // The section runs to the next heading at its level or above, or to the end.
    let end = headings[number + 1..]
        .iter()
        .find(|next| next.level <= heading.level)
        .map_or(note.len(), |next| next.range.start);
    let after_heading = line_end(note, heading.range.end);
    let block = |marker: char| {
        items
            .iter()
            .map(|item| format!("{marker} [ ] {item}"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    // The new items go first in the section's list, as items of it, so the latest is at
    // the top.
    let mut start = after_heading;
    for line in note[after_heading..end].split_inclusive('\n') {
        if !line.starts_with([' ', '\t'])
            && let Some(marker) = list_marker(line)
        {
            return Some(Insertion {
                at: start,
                text: format!("{}\n", block(marker)),
            });
        }
        start += line.len();
    }
    // With no list yet, the items go after anything else in the section: the last line in
    // it with anything on it, or where an empty section's blank lines end.
    let mut last: Option<usize> = None;
    let mut start = after_heading;
    for line in note[after_heading..end].split_inclusive('\n') {
        if !line.trim().is_empty() {
            last = Some(start + line.len());
        }
        start += line.len();
    }
    let at = last.unwrap_or(end);
    Some(Insertion {
        at,
        text: join(&note[..at], &block('-'), &note[at..]),
    })
}

/// A Todo section with the items in it, for a note that has none: under the note's title
/// when its body begins with one, and at the top of its body otherwise.
fn new_section(note: &str, headings: &[passage::Heading], items: &[String]) -> Insertion {
    let body = passage::body_start(note);
    let first_line = note[body..]
        .split_inclusive('\n')
        .scan(body, |start, line| {
            let at = *start;
            *start += line.len();
            Some((at, line))
        })
        .find(|(_, line)| !line.trim().is_empty())
        .map(|(at, _)| at);
    let title = first_line.and_then(|first| {
        headings
            .iter()
            .find(|heading| heading.range.start == first && heading.level == 1)
    });
    let at = match title {
        Some(title) => line_end(note, title.range.end),
        None => body,
    };
    let list = items
        .iter()
        .map(|item| format!("- [ ] {item}"))
        .collect::<Vec<_>>()
        .join("\n");
    let block = format!("{}\n\n{list}", heading_line());
    Insertion {
        at,
        text: join(&note[..at], &block, &note[at..]),
    }
}

/// Where the line that `offset` is on ends, after its line break.
fn line_end(text: &str, offset: usize) -> usize {
    text[offset..]
        .find('\n')
        .map_or(text.len(), |found| offset + found + 1)
}

/// The bullet a list item's line starts with, when it is a bullet item, and `-` for a
/// numbered one or the indented lines of an item. `None` for a line that is not in a list.
fn list_marker(line: &str) -> Option<char> {
    if line.starts_with([' ', '\t']) {
        return Some('-');
    }
    let trimmed = line.trim_end();
    for marker in ['-', '*', '+'] {
        if let Some(rest) = trimmed.strip_prefix(marker)
            && (rest.is_empty() || rest.starts_with(' '))
        {
            return Some(marker);
        }
    }
    let digits = trimmed.bytes().take_while(u8::is_ascii_digit).count();
    (digits > 0 && trimmed[digits..].starts_with(['.', ')'])).then_some('-')
}

/// `block` between `before` and `after`, with the line breaks it needs: a blank line on
/// each side. A note that did not end in a
/// line break still does not.
fn join(before: &str, block: &str, after: &str) -> String {
    let lead = if before.is_empty() {
        ""
    } else if before.ends_with("\n\n") {
        if before.ends_with('\n') { "" } else { "\n" }
    } else if before.ends_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    let trail = if after.is_empty() {
        if before.is_empty() || before.ends_with('\n') {
            "\n"
        } else {
            ""
        }
    } else if after.starts_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    format!("{lead}{block}{trail}")
}

/// The contents of a note's file with what was typed added to its Todo section.
/// `contents` is what the file holds, byte order mark and line endings included, and so
/// is what comes back. `None` when there is nothing to add.
pub fn with_items(contents: &str, typed: &str) -> Option<String> {
    let (note, format) = text::decode(contents);
    let insertion = insertion(&note, typed)?;
    Some(text::encode(&insertion.apply(&note), format))
}

/// Adds what was typed, one item a line, to the Todo section of the daily note for
/// `date`, making the note first if there is none, and returns the note's path inside the
/// notes folder. `None` when nothing but white space was typed; nothing is made or
/// written then.
///
/// As with an entry, the note is written only if it still holds what was read, so an
/// edit made by something else in between is never overwritten.
pub fn add(root: &Path, folder: &str, date: Date, typed: &str) -> Result<Option<PathBuf>> {
    if items(typed).is_empty() {
        return Ok(None);
    }
    let rel = daily::rel(folder, date);
    let path = vault::resolve(root, &rel)?;
    for _ in 0..TRIES {
        daily::ensure(root, folder, date)?;
        let contents = library::read_note(&path)?;
        let Some(added) = with_items(&contents, typed) else {
            return Ok(None);
        };
        match vault::save_note(&path, &added, Some(&contents))? {
            Saved::Written => return Ok(Some(rel)),
            Saved::Changed { .. } => {}
        }
    }
    Err(Error::io(
        "add to",
        &path,
        std::io::Error::other("the note kept changing while it was being written"),
    ))
}

/// Ticks or clears the item on `line` of the note at `path` whose text is `wanted`, as
/// [`passage::set_task`] does, and writes the note if it still holds what was read. An
/// item that is already as asked is left alone. Says whether the note was changed.
pub fn set(path: &Path, wanted: &str, line: usize, done: bool) -> Result<bool> {
    for _ in 0..TRIES {
        let contents = library::read_note(path)?;
        let (whole, format) = text::decode(&contents);
        let changed = match passage::set_task(&whole, wanted, Some(line), done) {
            Ok(changed) => changed,
            Err(passage::NoTask::Already) => return Ok(false),
            Err(passage::NoTask::NotFound | passage::NoTask::Several(_)) => {
                return Err(Error::io(
                    "tick an item in",
                    path,
                    std::io::Error::other("the item is no longer in the note as it was"),
                ));
            }
        };
        match vault::save_note(path, &text::encode(&changed, format), Some(&contents))? {
            Saved::Written => return Ok(true),
            Saved::Changed { .. } => {}
        }
    }
    Err(Error::io(
        "tick an item in",
        path,
        std::io::Error::other("the note kept changing while it was being written"),
    ))
}

/// One item in the list of todos.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// The line its box is on, counted from 1.
    pub line: usize,
    pub done: bool,
    /// The rest of the box's line, as written: what [`set`] is given to find it again.
    pub text: String,
    /// The same as plain words, without the marks of links and emphasis, for showing.
    pub shown: String,
}

impl Item {
    pub fn of(task: &Task) -> Self {
        Item {
            line: task.line,
            done: task.done,
            text: task.text.clone(),
            shown: note::plain_line(&task.text),
        }
    }
}

/// The items of one note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub rel: PathBuf,
    pub title: String,
    /// The day this note is the daily note for, if it is one.
    pub daily: Option<Date>,
    pub items: Vec<Item>,
}

impl Group {
    /// How many of its items are not done.
    pub fn open(&self) -> usize {
        self.items.iter().filter(|item| !item.done).count()
    }
}

/// Every note's items, a group to a note, for the Todo view: the daily notes first, the
/// newest day at the top, then the other notes in the library's order, newest edit
/// first. A note with no items is left out. `items_of` gives a note's items; a note it
/// has nothing for, such as one not yet read, is left out too.
pub fn gather<'a>(
    library: &Library,
    daily_folder: &str,
    mut items_of: impl FnMut(&Path) -> Option<&'a [Task]>,
) -> Vec<Group> {
    let mut days = Vec::new();
    let mut others = Vec::new();
    for listed in &library.notes {
        let Some(tasks) = items_of(&listed.rel).filter(|tasks| !tasks.is_empty()) else {
            continue;
        };
        let daily = library::daily_date(daily_folder, &listed.rel);
        let group = Group {
            rel: listed.rel.clone(),
            title: listed.title.clone(),
            daily,
            items: tasks.iter().map(Item::of).collect(),
        };
        if daily.is_some() {
            days.push(group);
        } else {
            others.push(group);
        }
    }
    days.sort_by_key(|group| std::cmp::Reverse(group.daily));
    days.extend(others);
    days
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use std::fs;
    use std::time::SystemTime;

    use jiff::civil::date;

    use super::*;
    use crate::library::Note;

    fn added(note: &str, typed: &str) -> String {
        insertion(note, typed)
            .expect("something to add")
            .apply(note)
    }

    #[test]
    fn a_new_daily_note_has_an_empty_todo_section_under_its_date() {
        assert_eq!(
            daily::new_text(date(2026, 12, 20)),
            "# Sunday 20 December 2026\n\n## Todo\n\n"
        );
    }

    #[test]
    fn the_first_item_goes_into_the_empty_section() {
        let note = daily::new_text(date(2026, 12, 20));
        assert_eq!(
            added(&note, "Book the room"),
            "# Sunday 20 December 2026\n\n## Todo\n\n- [ ] Book the room\n"
        );
    }

    #[test]
    fn later_items_go_at_the_top_of_the_list() {
        let note = "# Day\n\n## Todo\n\n- [ ] One\n- [x] Two\n\n## 09:15\n\nStand-up.\n";
        assert_eq!(
            added(note, "Three"),
            "# Day\n\n## Todo\n\n- [ ] Three\n- [ ] One\n- [x] Two\n\n## 09:15\n\nStand-up.\n"
        );
        // Several at once keep the order they were typed in, above the rest.
        assert_eq!(
            added("# Day\n\n## Todo\n\n- [ ] One", "Two\nThree"),
            "# Day\n\n## Todo\n\n- [ ] Two\n- [ ] Three\n- [ ] One"
        );
    }

    #[test]
    fn an_empty_section_followed_by_entries_keeps_them_below() {
        let note = "# Day\n\n## Todo\n\n## 09:15\n\nStand-up.\n";
        assert_eq!(
            added(note, "One"),
            "# Day\n\n## Todo\n\n- [ ] One\n\n## 09:15\n\nStand-up.\n"
        );
        // With no blank line between the two headings.
        assert_eq!(
            added("# Day\n## Todo\n## 09:15\n", "One"),
            "# Day\n## Todo\n\n- [ ] One\n\n## 09:15\n"
        );
    }

    #[test]
    fn several_lines_are_several_items_and_marks_typed_out_of_habit_go() {
        let note = "# Day\n\n## Todo\n\n";
        assert_eq!(
            added(note, "- [ ] One\n\n  * Two  \n[x] Three\n"),
            "# Day\n\n## Todo\n\n- [ ] One\n- [ ] Two\n- [ ] Three\n"
        );
        assert_eq!(insertion(note, "  \n\n"), None);
        assert_eq!(insertion(note, "- [ ] "), None);
    }

    #[test]
    fn the_list_keeps_its_own_bullet() {
        let note = "# Day\n\n## Todo\n\n* [ ] One\n";
        assert_eq!(
            added(note, "Two"),
            "# Day\n\n## Todo\n\n* [ ] Two\n* [ ] One\n"
        );
    }

    #[test]
    fn text_in_the_section_that_is_not_a_list_stays_above_it() {
        let note = "# Day\n\n## Todo\n\nThings for today.\n\n## 09:15\n";
        assert_eq!(
            added(note, "One"),
            "# Day\n\n## Todo\n\nThings for today.\n\n- [ ] One\n\n## 09:15\n"
        );
        // Once there is a list, the text stays above it and the item goes first in it.
        let note = "# Day\n\n## Todo\n\nThings for today:\n- [ ] One\n  more on one\n";
        assert_eq!(
            added(note, "Two"),
            "# Day\n\n## Todo\n\nThings for today:\n- [ ] Two\n- [ ] One\n  more on one\n"
        );
    }

    #[test]
    fn a_section_with_sub_headings_runs_to_the_next_heading_at_its_level() {
        let note = "# Day\n\n## Todo\n\n- [ ] One\n\n### Later\n\n- [ ] Two\n\n## 09:15\n";
        assert_eq!(
            added(note, "Three"),
            "# Day\n\n## Todo\n\n- [ ] Three\n- [ ] One\n\n### Later\n\n- [ ] Two\n\n## 09:15\n"
        );
    }

    #[test]
    fn the_section_is_found_by_any_of_its_spellings() {
        for heading in ["## Todo", "## TODO", "### To do", "## To-do", "# Todos"] {
            let note = format!("# Day\n\n{heading}\n\n- [ ] One\n");
            assert_eq!(
                added(&note, "Two"),
                format!("# Day\n\n{heading}\n\n- [ ] Two\n- [ ] One\n"),
                "{heading}"
            );
        }
        assert!(!is_heading("Todo list"));
        assert!(!is_heading("Today"));
    }

    #[test]
    fn a_heading_in_code_is_not_the_section() {
        let note = "# Day\n\n```\n## Todo\n```\n";
        assert_eq!(
            added(note, "One"),
            "# Day\n\n## Todo\n\n- [ ] One\n\n```\n## Todo\n```\n"
        );
    }

    #[test]
    fn a_note_without_the_section_is_given_one_under_its_title() {
        let note = "# Saturday 19 December 2026\n\n## 14:32\n\nCall with Sam.\n";
        assert_eq!(
            added(note, "Follow up"),
            "# Saturday 19 December 2026\n\n## Todo\n\n- [ ] Follow up\n\n## 14:32\n\nCall with Sam.\n"
        );
        // Only a title, with no line break after it.
        assert_eq!(added("# Day", "One"), "# Day\n\n## Todo\n\n- [ ] One");
        assert_eq!(added("# Day\n", "One"), "# Day\n\n## Todo\n\n- [ ] One\n");
    }

    #[test]
    fn without_a_title_the_section_starts_the_body_and_front_matter_is_kept() {
        assert_eq!(
            added("Some text.\n", "One"),
            "## Todo\n\n- [ ] One\n\nSome text.\n"
        );
        assert_eq!(added("", "One"), "## Todo\n\n- [ ] One\n");
        let note = "---\ntags: [day]\n---\n\n# Day\n\nText.\n";
        assert_eq!(
            added(note, "One"),
            "---\ntags: [day]\n---\n\n# Day\n\n## Todo\n\n- [ ] One\n\nText.\n"
        );
        let note = "---\ntags: [day]\n---\nText.\n";
        assert_eq!(
            added(note, "One"),
            "---\ntags: [day]\n---\n\n## Todo\n\n- [ ] One\n\nText.\n"
        );
    }

    #[test]
    fn a_title_lower_down_is_not_taken_for_the_notes_own() {
        assert_eq!(
            added("Intro.\n\n# Heading\n", "One"),
            "## Todo\n\n- [ ] One\n\nIntro.\n\n# Heading\n"
        );
    }

    #[test]
    fn windows_line_endings_and_a_byte_order_mark_are_kept() {
        let contents = "\u{feff}# Day\r\n\r\n## Todo\r\n\r\n- [ ] One\r\n";
        assert_eq!(
            with_items(contents, "Two").as_deref(),
            Some("\u{feff}# Day\r\n\r\n## Todo\r\n\r\n- [ ] Two\r\n- [ ] One\r\n")
        );
    }

    fn folder() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    #[test]
    fn adding_makes_todays_note_when_there_is_none() -> Result<()> {
        let root = folder();
        let day = date(2026, 12, 20);
        let rel = add(root.path(), "Daily", day, "Book the room")?;
        assert_eq!(rel.as_deref(), Some(Path::new("Daily/2026-12-20.md")));
        assert_eq!(
            fs::read_to_string(root.path().join("Daily/2026-12-20.md")).unwrap(),
            "# Sunday 20 December 2026\n\n## Todo\n\n- [ ] Book the room\n"
        );
        add(root.path(), "Daily", day, "Send the agenda")?;
        assert_eq!(
            fs::read_to_string(root.path().join("Daily/2026-12-20.md")).unwrap(),
            "# Sunday 20 December 2026\n\n## Todo\n\n- [ ] Send the agenda\n- [ ] Book the room\n"
        );
        Ok(())
    }

    #[test]
    fn adding_nothing_makes_nothing() -> Result<()> {
        let root = folder();
        assert_eq!(add(root.path(), "Daily", date(2026, 12, 20), " \n")?, None);
        assert!(!root.path().join("Daily").exists());
        Ok(())
    }

    #[test]
    fn an_older_daily_note_is_given_the_section_when_an_item_is_added() -> Result<()> {
        let root = folder();
        let path = root.path().join("Daily/2026-12-19.md");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "# Saturday 19 December 2026\n\n## 14:32\n\nCall.\n").unwrap();
        add(root.path(), "Daily", date(2026, 12, 19), "Follow up")?;
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "# Saturday 19 December 2026\n\n## Todo\n\n- [ ] Follow up\n\n## 14:32\n\nCall.\n"
        );
        Ok(())
    }

    #[test]
    fn an_item_is_ticked_and_cleared_in_its_file() -> Result<()> {
        let root = folder();
        let path = root.path().join("Plan.md");
        fs::write(&path, "# Plan\r\n\r\n- [ ] One\r\n- [ ] Two\r\n").unwrap();
        assert!(set(&path, "Two", 4, true)?);
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "# Plan\r\n\r\n- [ ] One\r\n- [x] Two\r\n"
        );
        // Already ticked: nothing is written.
        assert!(!set(&path, "Two", 4, true)?);
        assert!(set(&path, "Two", 4, false)?);
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "# Plan\r\n\r\n- [ ] One\r\n- [ ] Two\r\n"
        );
        // An item that has changed since it was listed is not ticked.
        assert!(set(&path, "Three", 4, true).is_err());
        assert!(set(&path, "Two", 3, true).is_err());
        Ok(())
    }

    fn listed(rel: &str, title: &str, daily: Option<Date>) -> Note {
        Note {
            path: PathBuf::from("/notes").join(rel),
            rel: PathBuf::from(rel),
            title: title.to_owned(),
            snippet: String::new(),
            modified: SystemTime::UNIX_EPOCH,
            created: None,
            cloud: false,
            daily,
        }
    }

    #[test]
    fn the_days_come_first_newest_at_the_top_then_the_other_notes() {
        let library = Library {
            root: PathBuf::from("/notes"),
            folders: Vec::new(),
            notes: vec![
                listed("Work/Plan.md", "Plan", None),
                listed("Daily/2026-12-18.md", "Friday", None),
                listed("Empty.md", "Empty", None),
                listed("Daily/2026-12-20.md", "Sunday", None),
                listed("Home.md", "Home", None),
            ],
            problems: Vec::new(),
            ..Library::default()
        };
        let texts = [
            ("Work/Plan.md", "- [ ] Draft the **plan** with [[Sam]]\n"),
            ("Daily/2026-12-18.md", "- [x] Old\n"),
            ("Empty.md", "No boxes.\n"),
            ("Daily/2026-12-20.md", "- [ ] New\n- [x] Done\n"),
            ("Home.md", "- [ ] Paint\n"),
        ];
        let tasks: Vec<(PathBuf, Vec<Task>)> = texts
            .iter()
            .map(|(rel, text)| (PathBuf::from(rel), passage::tasks(text)))
            .collect();
        let groups = gather(&library, "Daily", |rel| {
            tasks
                .iter()
                .find(|(known, _)| known == rel)
                .map(|(_, tasks)| tasks.as_slice())
        });
        let order: Vec<&str> = groups.iter().map(|group| group.title.as_str()).collect();
        assert_eq!(order, ["Sunday", "Friday", "Plan", "Home"]);
        assert_eq!(groups[0].daily, Some(date(2026, 12, 20)));
        assert_eq!(groups[0].open(), 1);
        assert_eq!(groups[1].open(), 0);
        let plan = &groups[2].items[0];
        assert_eq!(plan.text, "Draft the **plan** with [[Sam]]");
        assert_eq!(plan.shown, "Draft the plan with Sam");
        assert_eq!(plan.line, 1);
    }
}

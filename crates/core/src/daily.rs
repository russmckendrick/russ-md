//! The daily note, and the two things the capture panel does with what was typed into it
//! (the plan, sections 3.2 and 3.3).
//!
//! Nothing here reads a clock. The date and the time are arguments, so that a note made
//! just before midnight and an entry added just after it can be tested without waiting.
//!
//! A daily note is `Daily/2026-12-19.md`, where `Daily` is the folder the user has named
//! for the days in Settings; every function here that needs the folder is given its name.
//! The note is made the first time it is needed, with its date as its heading, and never
//! made twice. An entry is added to the end of it under a
//! heading that gives the time:
//!
//! ```markdown
//! ## 14:32
//!
//! Call with Sam: budget approved, start on the 6th.
//! ```
//!
//! Adding an entry changes nothing that is already in the note. Front matter, a byte order
//! mark and Windows line endings are kept, and a note that did not end in a line break
//! still does not.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use jiff::civil::Date;

use crate::dates::{self, LocalTime};
use crate::library::{self, INBOX_FOLDER};
use crate::vault::{self, Saved};
use crate::{Error, Result, lang, note, template, text};

/// The extension of a note the app creates.
const EXTENSION: &str = "md";

/// How many times an entry is tried again when something else writes the note between
/// reading it and writing it. Each try reads the note afresh, so nothing is overwritten.
const TRIES: usize = 5;
/// The most characters of an assistant's name an entry is signed with.
const SIGNATURE_LENGTH: usize = 40;

/// Where the daily note for `date` is, inside the notes folder: `Daily/2026-12-19.md`,
/// when `folder`, the folder named for the days, is `Daily`.
pub fn rel(folder: &str, date: Date) -> PathBuf {
    Path::new(folder).join(format!("{}.{EXTENSION}", dates::daily_stem(date)))
}

/// Where the daily notes are and what a new one begins from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Days {
    /// The folder named for the days.
    pub folder: String,
    /// The template a new daily note is made from, as a path inside the notes folder
    /// ([`crate::template`]). `None` for the app's own, [`new_text`].
    pub template: Option<PathBuf>,
    /// What that template holds while it is a ready-made one that has no file.
    pub ready: Option<&'static str>,
}

impl From<&str> for Days {
    fn from(folder: &str) -> Self {
        Days {
            folder: folder.to_owned(),
            template: None,
            ready: None,
        }
    }
}

impl From<&Days> for Days {
    fn from(days: &Days) -> Self {
        days.clone()
    }
}

/// The heading a daily note is made with: `# Saturday 19 December 2026`.
pub fn heading(date: Date) -> String {
    format!("# {}", dates::long_date(date))
}

/// What a new daily note holds: its heading, and an empty Todo section under it to add
/// to (the plan, section 3.14).
pub fn new_text(date: Date) -> String {
    format!("{}\n\n{}\n\n", heading(date), crate::todo::heading_line())
}

/// The text of the template the days begin from, with its words filled in. When it cannot
/// be read, or has nothing in it, a daily note is made as it is without one: what is being
/// written down matters more than the page it goes on.
fn from_template(root: &Path, days: &Days, date: Date) -> Option<String> {
    let path = vault::resolve(root, days.template.as_deref()?).ok()?;
    let template = match library::read_note(&path) {
        Err(Error::Io { source, .. }) if source.kind() == ErrorKind::NotFound => {
            days.ready?.to_owned()
        }
        read => read.ok()?,
    };
    let text = template::daily_text(&template, date);
    (!text.trim().is_empty()).then_some(text)
}

/// What the daily note for `date` begins with: the template the days begin from, or the
/// app's own. The note need not be made for it to be shown, and is not until something is
/// written in it.
pub fn first_text(root: &Path, days: &Days, date: Date) -> String {
    from_template(root, days, date).unwrap_or_else(|| new_text(date))
}

/// Makes the daily note for `date` if there is none, and says whether it made one. A note
/// that is already there is left exactly as it is, whatever it holds.
pub fn ensure(root: &Path, days: impl Into<Days>, date: Date) -> Result<bool> {
    let days = days.into();
    let path = vault::resolve(root, &rel(&days.folder, date))?;
    if path.is_file() {
        return Ok(false);
    }
    let text = first_text(root, &days, date);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| Error::io(lang::doing::to_create(), parent, error))?;
    }
    crate::fs::create_atomic(&path, text.as_bytes())
}

/// The heading of an entry: `## 14:32`.
pub fn entry_heading(when: LocalTime) -> String {
    format!("## {:02}:{:02}", when.hour, when.minute)
}

/// The heading of an entry an assistant made: `## 14:32 · Claude`. Entries are signed, so
/// that it is always clear who wrote what (the plan, section 3.10).
pub fn signed_entry_heading(when: LocalTime, by: &str) -> String {
    format!("{} · {by}", entry_heading(when))
}

/// A name fit to sign an entry with: one line, without the marks that would make it
/// anything but text in a heading, and not too long. `None` when nothing is left.
pub fn signature(name: &str) -> Option<String> {
    // A line break or a tab becomes a space, so that it cannot join two words.
    let kept: String = name
        .chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .filter(|character| {
            !matches!(
                character,
                '#' | '[' | ']' | '`' | '*' | '_' | '<' | '>' | '\\' | '|'
            )
        })
        .collect();
    let kept = kept.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut: String = kept.chars().take(SIGNATURE_LENGTH).collect();
    let cut = cut.trim_end();
    (!cut.is_empty()).then(|| cut.to_owned())
}

/// What was typed into the capture panel, ready to be saved: line endings made plain, and
/// the empty lines before it and the white space after it taken off. `None` when nothing
/// but white space was typed, which is not saved anywhere.
pub fn captured(typed: &str) -> Option<String> {
    let typed = typed.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines: Vec<&str> = typed.split('\n').collect();
    while lines.first().is_some_and(|line| line.trim().is_empty()) {
        lines.remove(0);
    }
    let body = lines.join("\n");
    let body = body.trim_end();
    (!body.is_empty()).then(|| body.to_owned())
}

/// What to add to the end of a note to give it an entry made at `when`. `note` is the
/// note's text as the editor holds it, with `\n` line ends. `None` when there is nothing
/// to add.
///
/// The entry's heading stands one empty line below what is there. The note ends in a line
/// break afterwards only if it did before; an empty note is given one.
pub fn entry(note: &str, when: LocalTime, typed: &str) -> Option<String> {
    entry_by(note, when, typed, None)
}

/// As [`entry`], with the entry signed by whoever made it when that was not the user.
pub fn entry_by(note: &str, when: LocalTime, typed: &str, by: Option<&str>) -> Option<String> {
    let body = captured(typed)?;
    let gap = if note.is_empty() || note.ends_with("\n\n") {
        ""
    } else if note.ends_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    let end = if note.is_empty() || note.ends_with('\n') {
        "\n"
    } else {
        ""
    };
    let heading = match by {
        Some(by) => signed_entry_heading(when, by),
        None => entry_heading(when),
    };
    Some(format!("{gap}{heading}\n\n{body}{end}"))
}

/// The contents of a note's file with an entry added. `contents` is what the file holds,
/// byte order mark and line endings included, and so is what comes back. `None` when
/// there is nothing to add.
pub fn with_entry(contents: &str, when: LocalTime, typed: &str) -> Option<String> {
    with_entry_by(contents, when, typed, None)
}

/// As [`with_entry`], with the entry signed.
pub fn with_entry_by(
    contents: &str,
    when: LocalTime,
    typed: &str,
    by: Option<&str>,
) -> Option<String> {
    let (mut note, format) = text::decode(contents);
    note.push_str(&entry_by(&note, when, typed, by)?);
    Some(text::encode(&note, format))
}

/// Adds an entry to the daily note for the day of `when`, making the note first if there
/// is none, and returns the note's path inside the notes folder. `None` when nothing but
/// white space was typed; nothing is made or written then.
///
/// The note is read, the entry is added to what was read, and the result is written only
/// if the file still holds what was read. So an edit made by something else in between is
/// never overwritten: the entry is added again to the newer text.
pub fn capture(
    root: &Path,
    days: impl Into<Days>,
    when: LocalTime,
    typed: &str,
) -> Result<Option<PathBuf>> {
    capture_by(root, days, when, typed, None)
}

/// As [`capture`], with the entry signed by whoever made it: the MCP server's
/// `append_to_daily` passes the assistant's name.
pub fn capture_by(
    root: &Path,
    days: impl Into<Days>,
    when: LocalTime,
    typed: &str,
    by: Option<&str>,
) -> Result<Option<PathBuf>> {
    if captured(typed).is_none() {
        return Ok(None);
    }
    let days = days.into();
    let rel = rel(&days.folder, when.date);
    let path = vault::resolve(root, &rel)?;
    for _ in 0..TRIES {
        ensure(root, &days, when.date)?;
        let contents = library::read_note(&path)?;
        let Some(added) = with_entry_by(&contents, when, typed, by) else {
            return Ok(None);
        };
        match vault::save_note(&path, &added, Some(&contents))? {
            Saved::Written => return Ok(Some(rel)),
            Saved::Changed { .. } => {}
        }
    }
    Err(Error::io(
        lang::doing::to_add_to(),
        &path,
        std::io::Error::other(lang::common::the_note_kept_changing_while_it()),
    ))
}

/// Saves what was typed as a new note in `Inbox/` and returns its path inside the notes
/// folder. `None` when nothing but white space was typed.
///
/// The note holds what was typed and a final line break, nothing else. It is named after
/// its first line, as any note is after its title (section 3.5); a name that is taken
/// gets ` 2`, ` 3` and so on, so no note is ever replaced.
pub fn capture_to_inbox(root: &Path, typed: &str) -> Result<Option<PathBuf>> {
    capture_to_inbox_titled(root, "", typed)
}

/// A title typed into the quick entry box's title field, as one line of plain words: line
/// breaks become spaces, and the marks of a heading typed out of habit are taken off, so
/// that the note does not begin `# # Title`. `None` when nothing was typed.
pub fn typed_title(title: &str) -> Option<String> {
    let line = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let line = line.trim_start_matches('#').trim();
    (!line.is_empty()).then(|| line.to_owned())
}

/// The text of a note made from a title and what was typed under it. With a title the
/// note begins with it as its heading, then a blank line, then the text; with none it is
/// the text alone. `None` when there is neither.
pub fn inbox_text(title: &str, typed: &str) -> Option<String> {
    match (typed_title(title), captured(typed)) {
        (Some(title), Some(body)) => Some(format!("# {title}\n\n{body}\n")),
        (Some(title), None) => Some(format!("# {title}\n")),
        (None, Some(body)) => Some(format!("{body}\n")),
        (None, None) => None,
    }
}

/// Saves a title and what was typed under it as a new note in `Inbox/`, as
/// [`capture_to_inbox`] does. The note is named after the title when there is one, which
/// is the name its heading asks for (section 3.5), and after its first line when not.
/// `None` when there is neither a title nor any text.
pub fn capture_to_inbox_titled(root: &Path, title: &str, typed: &str) -> Result<Option<PathBuf>> {
    capture_in(root, Path::new(INBOX_FOLDER), title, typed)
}

/// The same in another folder.
pub fn capture_in(root: &Path, folder: &Path, title: &str, typed: &str) -> Result<Option<PathBuf>> {
    let Some(contents) = inbox_text(title, typed) else {
        return Ok(None);
    };
    let stem = note::title(&contents)
        .and_then(|title| note::file_stem(&title))
        .unwrap_or_else(|| vault::UNTITLED.to_owned());
    let dir = vault::resolve(root, folder)?;
    fs::create_dir_all(&dir).map_err(|error| Error::io(lang::doing::to_create(), &dir, error))?;
    let mut number = 1u32;
    loop {
        let name = if number == 1 {
            format!("{stem}.{EXTENSION}")
        } else {
            format!("{stem} {number}.{EXTENSION}")
        };
        if crate::fs::create_atomic(&dir.join(&name), contents.as_bytes())? {
            return Ok(Some(folder.join(name)));
        }
        number += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i16, month: i8, day: i8) -> Date {
        jiff::civil::date(year, month, day)
    }

    fn at(date: Date, hour: i8, minute: i8) -> LocalTime {
        LocalTime { date, hour, minute }
    }

    fn afternoon() -> LocalTime {
        at(date(2026, 12, 19), 14, 32)
    }

    fn temporary() -> Result<tempfile::TempDir> {
        tempfile::tempdir().map_err(|e| Error::io("create", Path::new("a temporary folder"), e))
    }

    fn read(path: &Path) -> Result<String> {
        fs::read_to_string(path).map_err(|e| Error::io("read", path, e))
    }

    fn write(path: &Path, contents: &str) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| Error::io("create", parent, e))?;
        }
        fs::write(path, contents).map_err(|e| Error::io("write", path, e))
    }

    #[test]
    fn a_daily_note_is_named_for_its_date_and_headed_with_it() {
        let day = date(2026, 12, 19);
        assert_eq!(rel("Daily", day), Path::new("Daily/2026-12-19.md"));
        assert_eq!(heading(day), "# Saturday 19 December 2026");
        assert_eq!(new_text(day), "# Saturday 19 December 2026\n\n## Todo\n\n");
        assert_eq!(
            rel("Daily", date(2027, 1, 3)),
            Path::new("Daily/2027-01-03.md")
        );
        assert_eq!(heading(date(2027, 1, 3)), "# Sunday 3 January 2027");
    }

    #[test]
    fn a_daily_note_is_not_renamed_after_its_heading() {
        assert!(!vault::follows_title(
            library::Places::default(),
            &rel("Daily", date(2026, 12, 19))
        ));
    }

    #[test]
    fn a_new_daily_note_begins_from_the_template_when_there_is_one() -> Result<()> {
        let dir = temporary()?;
        let days = Days {
            folder: "Daily".to_owned(),
            template: Some(PathBuf::from("Templates/Day.md")),
            ready: None,
        };
        let path = |day| dir.path().join(rel("Daily", date(2026, 12, day)));
        // Not there yet: the note is made all the same.
        assert!(ensure(dir.path(), &days, date(2026, 12, 19))?);
        assert_eq!(read(&path(19))?, new_text(date(2026, 12, 19)));
        write(
            &dir.path().join("Templates/Day.md"),
            "# {{day}}\n\nAfter [[{{yesterday}}]]\n",
        )?;
        let text = "# Sunday 20 December 2026\n\nAfter [[2026-12-19]]\n";
        assert!(ensure(dir.path(), &days, date(2026, 12, 20))?);
        assert_eq!(read(&path(20))?, text);
        // One that is there is never made again, and a capture makes one from it too.
        assert!(!ensure(dir.path(), &days, date(2026, 12, 19))?);
        let when = at(date(2026, 12, 21), 9, 0);
        capture(dir.path(), &days, when, "Up early.")?;
        assert_eq!(
            read(&path(21))?,
            "# Monday 21 December 2026\n\nAfter [[2026-12-20]]\n\n## 09:00\n\nUp early.\n"
        );
        // An empty template is as good as none, and one outside the folder is not read.
        write(&dir.path().join("Templates/Day.md"), " \n")?;
        ensure(dir.path(), &days, date(2026, 12, 22))?;
        assert_eq!(read(&path(22))?, new_text(date(2026, 12, 22)));
        // A ready-made one is used while it has no file, and its file once it has.
        let days = Days {
            template: Some(PathBuf::from("Templates/Meeting.md")),
            ready: Some("# {{title}}\n\nReady\n"),
            ..days
        };
        let ready = "# Wednesday 23 December 2026\n\nReady\n";
        assert_eq!(first_text(dir.path(), &days, date(2026, 12, 23)), ready);
        write(&dir.path().join("Templates/Meeting.md"), "# Mine\n")?;
        assert_eq!(
            first_text(dir.path(), &days, date(2026, 12, 23)),
            "# Mine\n"
        );
        Ok(())
    }

    #[test]
    fn the_daily_note_is_made_once() -> Result<()> {
        let dir = temporary()?;
        let day = date(2026, 12, 19);
        let path = dir.path().join("Daily/2026-12-19.md");

        assert!(ensure(dir.path(), "Daily", day)?);
        assert_eq!(read(&path)?, "# Saturday 19 December 2026\n\n## Todo\n\n");

        // Written in since: asking again changes nothing.
        write(&path, "# Saturday 19 December 2026\n\nMine.\n")?;
        assert!(!ensure(dir.path(), "Daily", day)?);
        assert_eq!(read(&path)?, "# Saturday 19 December 2026\n\nMine.\n");

        // Emptied by the user: still theirs, still not made again.
        write(&path, "")?;
        assert!(!ensure(dir.path(), "Daily", day)?);
        assert_eq!(read(&path)?, "");
        Ok(())
    }

    #[test]
    fn only_the_daily_folder_and_the_note_are_made() -> Result<()> {
        let dir = temporary()?;
        ensure(dir.path(), "Daily", date(2026, 12, 19))?;
        let mut found = Vec::new();
        for entry in fs::read_dir(dir.path()).map_err(|e| Error::io("list", dir.path(), e))? {
            let entry = entry.map_err(|e| Error::io("list", dir.path(), e))?;
            found.push(entry.file_name().to_string_lossy().into_owned());
        }
        assert_eq!(found, ["Daily"]);
        let daily = dir.path().join("Daily");
        let mut found = Vec::new();
        for entry in fs::read_dir(&daily).map_err(|e| Error::io("list", &daily, e))? {
            let entry = entry.map_err(|e| Error::io("list", &daily, e))?;
            found.push(entry.file_name().to_string_lossy().into_owned());
        }
        assert_eq!(found, ["2026-12-19.md"]);
        Ok(())
    }

    #[test]
    fn an_entry_is_a_time_heading_an_empty_line_and_the_text() {
        assert_eq!(entry_heading(at(date(2026, 12, 19), 9, 5)), "## 09:05");
        assert_eq!(entry_heading(at(date(2026, 12, 19), 0, 0)), "## 00:00");
        assert_eq!(
            entry(
                "# Saturday 19 December 2026\n\n",
                afternoon(),
                "Call with Sam: budget approved, start on the 6th."
            )
            .as_deref(),
            Some("## 14:32\n\nCall with Sam: budget approved, start on the 6th.\n")
        );
    }

    #[test]
    fn an_entry_stands_one_empty_line_below_what_is_there() {
        let cases = [
            // Ends in an empty line already: nothing more is needed.
            ("# Day\n\n", "## 14:32\n\nText\n"),
            // Ends in a line break: one empty line is added.
            ("# Day\n\nEarlier.\n", "\n## 14:32\n\nText\n"),
            // Does not end in a line break: the line is ended first, and the note still
            // does not end in a line break afterwards.
            ("# Day\n\nEarlier.", "\n\n## 14:32\n\nText"),
            ("# Day", "\n\n## 14:32\n\nText"),
            // More empty lines than one are the user's own and are left.
            ("# Day\n\n\n\n", "## 14:32\n\nText\n"),
            // An empty note gets the entry and a final line break.
            ("", "## 14:32\n\nText\n"),
        ];
        for (note, added) in cases {
            assert_eq!(
                entry(note, afternoon(), "Text").as_deref(),
                Some(added),
                "{note:?}"
            );
        }
    }

    #[test]
    fn what_was_typed_is_tidied_at_its_ends_only() {
        assert_eq!(
            captured("\n  \nFirst line\n\n  indented\nlast  \n\n").as_deref(),
            Some("First line\n\n  indented\nlast")
        );
        // An indented first line keeps its indent: it may be code or a nested list.
        assert_eq!(captured("    code\n").as_deref(), Some("    code"));
        assert_eq!(captured("one\r\ntwo\r\n").as_deref(), Some("one\ntwo"));
        assert_eq!(captured(""), None);
        assert_eq!(captured(" \n\t\n"), None);
        assert_eq!(entry("# Day\n", afternoon(), "  \n"), None);
    }

    #[test]
    fn front_matter_line_endings_and_a_byte_order_mark_are_kept() {
        let front = "---\ntags: [daily]\ntitle: \"Saturday\"\n---\n# Saturday 19 December 2026\n";
        let added = with_entry(front, afternoon(), "Text").unwrap_or_default();
        assert_eq!(added, format!("{front}\n## 14:32\n\nText\n"));

        let windows = "# Day\r\n\r\nEarlier.\r\n";
        let added = with_entry(windows, afternoon(), "One\nTwo").unwrap_or_default();
        assert_eq!(
            added,
            "# Day\r\n\r\nEarlier.\r\n\r\n## 14:32\r\n\r\nOne\r\nTwo\r\n"
        );

        let marked = "\u{feff}# Day\n";
        let added = with_entry(marked, afternoon(), "Text").unwrap_or_default();
        assert_eq!(added, "\u{feff}# Day\n\n## 14:32\n\nText\n");

        let both = "\u{feff}---\r\na: 1\r\n---\r\n# Day\r\n\r\nEarlier.";
        let added = with_entry(both, afternoon(), "Text").unwrap_or_default();
        assert_eq!(added, format!("{both}\r\n\r\n## 14:32\r\n\r\nText"));
    }

    #[test]
    fn a_capture_makes_the_note_and_adds_to_it() -> Result<()> {
        let dir = temporary()?;
        let path = dir.path().join("Daily/2026-12-19.md");

        let first = capture(dir.path(), "Daily", afternoon(), "Call with Sam.")?;
        assert_eq!(first.as_deref(), Some(Path::new("Daily/2026-12-19.md")));
        assert_eq!(
            read(&path)?,
            "# Saturday 19 December 2026\n\n## Todo\n\n## 14:32\n\nCall with Sam.\n"
        );

        capture(
            dir.path(),
            "Daily",
            at(date(2026, 12, 19), 16, 10),
            "Retro notes.",
        )?;
        assert_eq!(
            read(&path)?,
            "# Saturday 19 December 2026\n\n## Todo\n\n## 14:32\n\nCall with Sam.\n\n## 16:10\n\nRetro notes.\n"
        );
        Ok(())
    }

    #[test]
    fn a_capture_after_midnight_goes_to_the_new_day() -> Result<()> {
        let dir = temporary()?;
        capture(
            dir.path(),
            "Daily",
            at(date(2026, 12, 31), 23, 59),
            "Last thing.",
        )?;
        capture(
            dir.path(),
            "Daily",
            at(date(2027, 1, 1), 0, 0),
            "First thing.",
        )?;
        assert_eq!(
            read(&dir.path().join("Daily/2026-12-31.md"))?,
            "# Thursday 31 December 2026\n\n## Todo\n\n## 23:59\n\nLast thing.\n"
        );
        assert_eq!(
            read(&dir.path().join("Daily/2027-01-01.md"))?,
            "# Friday 1 January 2027\n\n## Todo\n\n## 00:00\n\nFirst thing.\n"
        );
        Ok(())
    }

    #[test]
    fn a_capture_keeps_what_the_note_already_holds() -> Result<()> {
        let dir = temporary()?;
        let path = dir.path().join("Daily/2026-12-19.md");
        let before = "\u{feff}---\r\nmood: good\r\n---\r\n# Saturday\r\n\r\nNo final line break";
        write(&path, before)?;
        capture(dir.path(), "Daily", afternoon(), "Added.")?;
        assert_eq!(
            read(&path)?,
            format!("{before}\r\n\r\n## 14:32\r\n\r\nAdded.")
        );
        Ok(())
    }

    #[test]
    fn an_empty_capture_writes_nothing() -> Result<()> {
        let dir = temporary()?;
        assert_eq!(capture(dir.path(), "Daily", afternoon(), " \n ")?, None);
        assert_eq!(capture_to_inbox(dir.path(), "")?, None);
        assert!(!dir.path().join("Daily").exists());
        assert!(!dir.path().join("Inbox").exists());
        Ok(())
    }

    #[test]
    fn a_capture_leaves_no_temporary_file_behind() -> Result<()> {
        let dir = temporary()?;
        capture(dir.path(), "Daily", afternoon(), "One.")?;
        capture(dir.path(), "Daily", afternoon(), "Two.")?;
        let daily = dir.path().join("Daily");
        let count = fs::read_dir(&daily)
            .map_err(|e| Error::io("list", &daily, e))?
            .count();
        assert_eq!(count, 1);
        Ok(())
    }

    #[test]
    fn an_inbox_note_is_named_after_its_first_line() -> Result<()> {
        let dir = temporary()?;
        let rel = capture_to_inbox(
            dir.path(),
            "\nBook: The Dispossessed\n\nRecommended by Sam.\n",
        )?;
        assert_eq!(
            rel.as_deref(),
            Some(Path::new("Inbox/Book The Dispossessed.md"))
        );
        assert_eq!(
            read(&dir.path().join("Inbox/Book The Dispossessed.md"))?,
            "Book: The Dispossessed\n\nRecommended by Sam.\n"
        );

        // A heading the user typed is the title, without its mark.
        let rel = capture_to_inbox(dir.path(), "# Ideas for the talk\n\n- one")?;
        assert_eq!(
            rel.as_deref(),
            Some(Path::new("Inbox/Ideas for the talk.md"))
        );
        // The name it was saved under is the one its title asks for, so opening the note
        // does not rename it.
        assert_eq!(
            vault::rename_for_title(
                dir.path(),
                Path::new("Inbox/Ideas for the talk.md"),
                "Ideas for the talk"
            )?,
            None
        );
        Ok(())
    }

    #[test]
    fn a_titled_inbox_note_begins_with_its_title_and_is_named_after_it() -> Result<()> {
        let dir = temporary()?;
        let rel = capture_to_inbox_titled(
            dir.path(),
            "  Ideas for\nthe talk ",
            "\n- start with the demo\n- then the plan\n\n",
        )?;
        assert_eq!(
            rel.as_deref(),
            Some(Path::new("Inbox/Ideas for the talk.md"))
        );
        let saved = read(&dir.path().join("Inbox/Ideas for the talk.md"))?;
        assert_eq!(
            saved,
            "# Ideas for the talk\n\n- start with the demo\n- then the plan\n"
        );
        // The name is the one the heading asks for, so opening the note does not rename it.
        assert_eq!(
            note::title(&saved)
                .and_then(|title| note::file_stem(&title))
                .as_deref(),
            Some("Ideas for the talk")
        );
        Ok(())
    }

    #[test]
    fn a_title_alone_is_a_note_and_nothing_at_all_is_not() -> Result<()> {
        let dir = temporary()?;
        let rel = capture_to_inbox_titled(dir.path(), "Call the surveyor", "  \n ")?;
        assert_eq!(
            rel.as_deref(),
            Some(Path::new("Inbox/Call the surveyor.md"))
        );
        assert_eq!(
            read(&dir.path().join("Inbox/Call the surveyor.md"))?,
            "# Call the surveyor\n"
        );

        assert_eq!(capture_to_inbox_titled(dir.path(), " \n", "\n  ")?, None);
        assert_eq!(inbox_text("", ""), None);
        Ok(())
    }

    #[test]
    fn a_heading_mark_typed_into_the_title_is_not_doubled() {
        assert_eq!(
            typed_title("## Reading list").as_deref(),
            Some("Reading list")
        );
        assert_eq!(typed_title("#"), None);
        assert_eq!(typed_title("C# notes").as_deref(), Some("C# notes"));
        assert_eq!(
            inbox_text("# Reading list", "One book").as_deref(),
            Some("# Reading list\n\nOne book\n")
        );
    }

    #[test]
    fn with_no_title_the_note_is_what_was_typed() {
        assert_eq!(
            inbox_text("  ", "First line\n\nSecond").as_deref(),
            Some("First line\n\nSecond\n")
        );
    }

    #[test]
    fn an_inbox_note_never_replaces_another() -> Result<()> {
        let dir = temporary()?;
        write(&dir.path().join("Inbox/Milk.md"), "The first.\n")?;
        let second = capture_to_inbox(dir.path(), "Milk")?;
        let third = capture_to_inbox(dir.path(), "Milk")?;
        assert_eq!(second.as_deref(), Some(Path::new("Inbox/Milk 2.md")));
        assert_eq!(third.as_deref(), Some(Path::new("Inbox/Milk 3.md")));
        assert_eq!(read(&dir.path().join("Inbox/Milk.md"))?, "The first.\n");
        assert_eq!(read(&dir.path().join("Inbox/Milk 2.md"))?, "Milk\n");
        Ok(())
    }

    #[test]
    fn an_inbox_note_with_no_usable_name_is_untitled() -> Result<()> {
        let dir = temporary()?;
        let rel = capture_to_inbox(dir.path(), "://")?;
        assert_eq!(rel.as_deref(), Some(Path::new("Inbox/Untitled.md")));
        Ok(())
    }

    #[test]
    fn an_assistants_entry_is_signed_after_the_time() {
        let when = afternoon();
        assert_eq!(signed_entry_heading(when, "Claude"), "## 14:32 · Claude");
        assert_eq!(
            entry_by(
                "# Saturday\n",
                when,
                "The start moved to the 8th",
                Some("Claude")
            )
            .as_deref(),
            Some("\n## 14:32 · Claude\n\nThe start moved to the 8th\n")
        );
        // Unsigned, it is the entry a capture makes.
        assert_eq!(
            entry_by("# Saturday\n", when, "Mine", None),
            entry("# Saturday\n", when, "Mine")
        );
    }

    #[test]
    fn a_signature_is_one_plain_line() {
        assert_eq!(signature("Claude").as_deref(), Some("Claude"));
        assert_eq!(
            signature("  Claude\n Code ").as_deref(),
            Some("Claude Code")
        );
        assert_eq!(
            signature("# [[Evil]] `name`\n## 09:00").as_deref(),
            Some("Evil name 09:00")
        );
        assert_eq!(signature("\n\t "), None);
        assert_eq!(signature("##"), None);
        let long = signature(&"a".repeat(200));
        assert_eq!(long.map(|name| name.chars().count()), Some(40));
    }

    #[test]
    fn a_signed_capture_lands_in_the_daily_note() -> Result<()> {
        let dir = temporary()?;
        let when = at(date(2026, 12, 19), 9, 5);
        let rel = capture_by(dir.path(), "Daily", when, "Remembered", Some("Claude"))?;
        let rel =
            rel.ok_or_else(|| Error::io("add to", dir.path(), std::io::Error::other("nothing")))?;
        let text = library::read_note(&dir.path().join(&rel))?;
        assert!(
            text.ends_with("\n## 09:05 · Claude\n\nRemembered\n"),
            "{text}"
        );
        Ok(())
    }

    #[test]
    fn the_days_go_in_the_folder_named_for_them() -> Result<()> {
        let dir = temporary()?;
        assert_eq!(
            rel("Journal", date(2026, 12, 19)),
            PathBuf::from("Journal/2026-12-19.md")
        );
        let made = capture(dir.path(), "Journal", afternoon(), "Call with Sam.")?;
        assert_eq!(made.as_deref(), Some(Path::new("Journal/2026-12-19.md")));
        assert_eq!(
            read(&dir.path().join("Journal/2026-12-19.md"))?,
            "# Saturday 19 December 2026\n\n## Todo\n\n## 14:32\n\nCall with Sam.\n"
        );
        // Nothing is made under the name the folder has by default.
        assert!(!dir.path().join("Daily").exists());
        // A name that would leave the notes folder is refused by the path check, and
        // nothing is written anywhere.
        assert!(capture(dir.path(), "../outside", afternoon(), "No.").is_err());
        Ok(())
    }
}

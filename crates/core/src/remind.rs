//! What to remind the user of, and when (the plan, section 3.14).
//!
//! Two kinds:
//!
//! - **In the morning**, at the time chosen in Settings, one reminder of everything due that
//!   day and everything overdue. If the app was not running then, it comes when it is.
//! - **At its time**, one for each todo that has a time.
//!
//! What has been said is kept in `reminders.json` in the folder the app keeps its state in,
//! so that opening the app again does not say it again. Nothing is written in a note.
//!
//! Nothing here reads a clock or shows anything.

use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::dates::{self, LocalTime};
use crate::due::{self, Time, When};
use crate::todo::{Group, Item};
use crate::{Error, Result};

const FILE_NAME: &str = "reminders.json";

/// How many todos the morning's reminder names.
const NAMED: usize = 3;

/// What has been said today.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Said {
    /// The day this is for. What was said on another day does not matter any more.
    day: String,
    /// The morning's reminder has been given, or there was nothing for it.
    morning: bool,
    /// The todos with a time that have been said.
    timed: BTreeSet<String>,
}

impl Said {
    pub fn file(dir: &Path) -> PathBuf {
        dir.join(FILE_NAME)
    }

    /// Reads what has been said. A missing file is nothing said.
    pub fn load(dir: &Path) -> Result<Said> {
        let path = Said::file(dir);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Said::default()),
            Err(error) => return Err(Error::io("read", &path, error)),
        };
        serde_json::from_str(&text).map_err(|error| Error::Format {
            what: "the reminders file",
            path,
            detail: error.to_string(),
        })
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir).map_err(|error| Error::io("create", dir, error))?;
        let path = Said::file(dir);
        let mut text = serde_json::to_string_pretty(self).map_err(|error| Error::Format {
            what: "the reminders",
            path: path.clone(),
            detail: error.to_string(),
        })?;
        text.push('\n');
        crate::fs::write_atomic(&path, text.as_bytes())
    }
}

/// The todo a reminder is of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Of {
    pub note: PathBuf,
    pub line: usize,
    pub text: String,
}

/// One reminder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reminder {
    pub title: String,
    pub body: String,
    /// The todo it is of, or nothing for the morning's, which is of several.
    pub of: Option<Of>,
}

/// What is to be said now, and `said` brought up to date with it. `morning` is when the
/// day's reminder is given.
pub fn now(groups: &[Group], said: &mut Said, now: LocalTime, morning: Time) -> Vec<Reminder> {
    let day = dates::daily_stem(now.date);
    if said.day != day {
        *said = Said {
            day,
            ..Said::default()
        };
    }
    let time = (now.hour, now.minute);
    let open = |group: &'_ Group| -> Vec<Item> {
        group
            .items
            .iter()
            .filter(|item| !item.done)
            .cloned()
            .collect()
    };
    let mut reminders = Vec::new();
    if !said.morning && time >= morning {
        said.morning = true;
        let all: Vec<Item> = groups.iter().flat_map(open).collect();
        let due = |when: When| -> Vec<&Item> {
            all.iter()
                .filter(|item| item.due.map(|due| When::of(due, now.date)) == Some(when))
                .collect()
        };
        reminders.extend(of_the_day(&due(When::Today), &due(When::Overdue)));
    }
    for group in groups {
        for item in open(group) {
            let Some(at) = item
                .time
                .filter(|at| item.due == Some(now.date) && *at <= time)
            else {
                continue;
            };
            // Its line is left out: something added above it would move it.
            let key = format!("{}\n{}", group.rel.display(), item.text);
            if said.timed.insert(key) {
                reminders.push(Reminder {
                    title: named(&item),
                    body: format!("Due at {} · {}", due::clock(at), group.title),
                    of: Some(Of {
                        note: group.rel.clone(),
                        line: item.line,
                        text: item.text.clone(),
                    }),
                });
            }
        }
    }
    reminders
}

fn named(item: &Item) -> String {
    if item.shown.is_empty() {
        item.text.clone()
    } else {
        item.shown.clone()
    }
}

fn of_the_day(today: &[&Item], overdue: &[&Item]) -> Option<Reminder> {
    let todos = |count: usize| match count {
        1 => "1 todo".to_owned(),
        count => format!("{count} todos"),
    };
    let (title, listed) = match (today.len(), overdue.len()) {
        (0, 0) => return None,
        (0, 1) => ("1 todo is overdue".to_owned(), overdue),
        (0, late) => (format!("{late} todos are overdue"), overdue),
        (due, 0) => (format!("{} due today", todos(due)), today),
        (due, late) => (format!("{} due today, {late} overdue", todos(due)), today),
    };
    let mut body: Vec<String> = listed.iter().take(NAMED).map(|item| named(item)).collect();
    if listed.len() > NAMED {
        body.push(format!("and {} more", listed.len() - NAMED));
    }
    Some(Reminder {
        title,
        body: body.join("\n"),
        of: None,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use jiff::civil::date;

    use super::*;

    const MORNING: Time = (9, 0);

    fn at(day: i8, hour: i8, minute: i8) -> LocalTime {
        LocalTime {
            date: date(2026, 12, day),
            hour,
            minute,
        }
    }

    fn group(texts: &[&str]) -> Vec<Group> {
        vec![Group {
            rel: "Work/Plan.md".into(),
            title: "Plan".into(),
            daily: None,
            items: texts
                .iter()
                .enumerate()
                .map(|(line, text)| {
                    let done = text.starts_with('x');
                    Item::saying(line + 1, done, text.trim_start_matches('x').to_owned())
                })
                .collect(),
        }]
    }

    #[test]
    fn the_morning_is_said_once_a_day() {
        let groups = group(&[
            "One due:2026-12-25",
            "Two due:2026-12-25",
            "xDone due:2026-12-25",
            "Late due:2026-12-20",
            "Later due:2026-12-28",
            "Any day",
        ]);
        let mut said = Said::default();
        assert!(now(&groups, &mut said, at(25, 8, 59), MORNING).is_empty());
        let given = now(&groups, &mut said, at(25, 9, 0), MORNING);
        assert_eq!(given.len(), 1);
        assert_eq!(given[0].title, "2 todos due today, 1 overdue");
        assert_eq!(given[0].body, "One\nTwo");
        assert!(now(&groups, &mut said, at(25, 9, 1), MORNING).is_empty());
        // The next day, and however late the app is opened.
        let given = now(&groups, &mut said, at(26, 17, 0), MORNING);
        assert_eq!(given[0].title, "3 todos are overdue");
        assert!(now(&group(&["Any day"]), &mut said, at(27, 9, 0), MORNING).is_empty());
    }

    #[test]
    fn a_long_day_is_cut_short() {
        let groups = group(&["A due:2026-12-25"; 5]);
        let given = now(&groups, &mut Said::default(), at(25, 9, 0), MORNING);
        assert_eq!(given[0].title, "5 todos due today");
        assert_eq!(given[0].body, "A\nA\nA\nand 2 more");
    }

    #[test]
    fn one_with_a_time_is_said_at_that_time_once() {
        let groups = group(&["Call **Sam** due:2026-12-25 at:15:30", "x"]);
        let mut said = Said::default();
        now(&groups, &mut said, at(25, 9, 0), MORNING);
        assert!(now(&groups, &mut said, at(25, 15, 29), MORNING).is_empty());
        let given = now(&groups, &mut said, at(25, 15, 31), MORNING);
        assert_eq!(given.len(), 1);
        assert_eq!(given[0].title, "Call Sam");
        assert_eq!(given[0].body, "Due at 15:30 · Plan");
        assert_eq!(given[0].of.as_ref().map(|of| of.line), Some(1));
        assert!(now(&groups, &mut said, at(25, 15, 32), MORNING).is_empty());
        // Put off to later the same day, it is said again then.
        let groups = group(&["Call **Sam** due:2026-12-25 at:16:00"]);
        assert_eq!(now(&groups, &mut said, at(25, 16, 0), MORNING).len(), 1);
    }

    #[test]
    fn what_was_said_is_remembered() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Said::load(dir.path()).unwrap(), Said::default());
        let groups = group(&["Call due:2026-12-25 at:08:00"]);
        let mut said = Said::default();
        now(&groups, &mut said, at(25, 9, 0), MORNING);
        said.save(dir.path()).unwrap();
        let mut read = Said::load(dir.path()).unwrap();
        assert_eq!(read, said);
        assert!(now(&groups, &mut read, at(25, 10, 0), MORNING).is_empty());
        fs::write(Said::file(dir.path()), "{").unwrap();
        assert!(Said::load(dir.path()).is_err());
    }
}

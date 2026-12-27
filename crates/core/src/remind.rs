//! What to remind the user of, and when (the plan, section 3.14).
//!
//! Two kinds:
//!
//! - **In the morning**, at the time chosen in Settings, one reminder of everything due that
//!   day and everything overdue. If the app was not running then, it comes when it is.
//! - **At its time**, or as long before it as Settings says, one for each todo that has a
//!   time.
//!
//! Either can be put off for a while from its notification, and is then given again.
//!
//! What has been said is kept in `reminders.json` in the folder the app keeps its state in,
//! so that opening the app again does not say it again. Nothing is written in a note.
//!
//! Nothing here reads a clock or shows anything.

use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use jiff::ToSpan;
use jiff::civil::DateTime;
use serde::{Deserialize, Serialize};

use crate::dates::{self, Date, LocalTime};
use crate::due::{self, Time, When};
use crate::todo::{Group, Item};
use crate::{Error, Result, lang};

const FILE_NAME: &str = "reminders.json";

/// How many todos the morning's reminder names.
const NAMED: usize = 3;

/// How long before its time a todo's reminder can be, in minutes.
pub const AHEAD: [u16; 6] = [0, 5, 10, 15, 30, 60];

/// When reminders are given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    /// The time of the day's.
    pub morning: Time,
    /// How many minutes before its time a todo's is.
    pub ahead: u16,
}

/// A todo's reminder that was put off.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct PutOff {
    note: PathBuf,
    text: String,
    /// When it is given again, as `2026-12-25T16:30:00`.
    until: String,
}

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
    /// The morning's reminder was put off until then.
    morning_after: Option<String>,
    /// The todos' reminders that were put off. These are kept from one day to the next.
    put_off: Vec<PutOff>,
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
            Err(error) => return Err(Error::io(lang::doing::to_read(), &path, error)),
        };
        serde_json::from_str(&text).map_err(|error| Error::Format {
            what: lang::reminders::the_reminders_file(),
            path,
            detail: error.to_string(),
        })
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir).map_err(|error| Error::io(lang::doing::to_create(), dir, error))?;
        let path = Said::file(dir);
        let mut text = serde_json::to_string_pretty(self).map_err(|error| Error::Format {
            what: lang::reminders::the_reminders(),
            path: path.clone(),
            detail: error.to_string(),
        })?;
        text.push('\n');
        crate::fs::write_atomic(&path, text.as_bytes())
    }

    /// Puts a reminder off for `minutes`: the todo's, or with none the morning's.
    pub fn put_off(&mut self, of: Option<&Of>, now: LocalTime, minutes: u16) {
        let until = later(moment(now.date, (now.hour, now.minute)), i64::from(minutes)).to_string();
        let Some(of) = of else {
            self.morning = false;
            self.morning_after = Some(until);
            return;
        };
        self.put_off
            .retain(|other| other.note != of.note || other.text != of.text);
        self.put_off.push(PutOff {
            note: of.note.clone(),
            text: of.text.clone(),
            until,
        });
    }
}

fn moment(date: Date, (hour, minute): Time) -> DateTime {
    date.at(hour, minute, 0, 0)
}

/// Whether the time written as `until` has come. One that cannot be read has.
fn come(until: &str, clock: DateTime) -> bool {
    until
        .parse::<DateTime>()
        .map_or(true, |until| clock >= until)
}

/// `minutes` after `at`, or before it. The end of the calendar gives the same time back.
fn later(at: DateTime, minutes: i64) -> DateTime {
    at.checked_add(minutes.minutes()).unwrap_or(at)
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

/// What is to be said now, and `said` brought up to date with it.
pub fn now(groups: &[Group], said: &mut Said, now: LocalTime, rules: Rules) -> Vec<Reminder> {
    let day = dates::daily_stem(now.date);
    let clock = moment(now.date, (now.hour, now.minute));
    let ahead = i64::from(rules.ahead);
    if said.day != day {
        // One due just after midnight may have been said before it.
        let soon: BTreeSet<String> = open(groups)
            .filter(|(_, item)| item.time.is_some() && item.due == Some(now.date))
            .map(|(group, item)| key(group, item))
            .collect();
        *said = Said {
            day,
            timed: said.timed.intersection(&soon).cloned().collect(),
            put_off: std::mem::take(&mut said.put_off),
            ..Said::default()
        };
    }
    let mut reminders = Vec::new();
    if !said.morning
        && clock >= moment(now.date, rules.morning)
        && said
            .morning_after
            .as_deref()
            .is_none_or(|until| come(until, clock))
    {
        said.morning = true;
        said.morning_after = None;
        let due = |when: When| -> Vec<&Item> {
            open(groups)
                .map(|(_, item)| item)
                .filter(|item| item.due.map(|due| When::of(due, now.date)) == Some(when))
                .collect()
        };
        reminders.extend(of_the_day(&due(When::Today), &due(When::Overdue)));
    }
    for (group, item) in open(groups) {
        let (Some(date), Some(time)) = (item.due, item.time) else {
            continue;
        };
        let at = moment(date, time);
        // What was missed on another day is overdue, and is in the morning's.
        if date < now.date || later(at, -ahead) > clock {
            continue;
        }
        if said.timed.insert(key(group, item)) {
            reminders.push(of_a_todo(group, item, at, clock));
        }
    }
    let mut waiting = Vec::new();
    for put_off in std::mem::take(&mut said.put_off) {
        // One that has been done, or changed, is not said again.
        let Some((group, item)) = open(groups)
            .find(|(group, item)| group.rel == put_off.note && item.text == put_off.text)
        else {
            continue;
        };
        if !come(&put_off.until, clock) {
            waiting.push(put_off);
        } else if let (Some(date), Some(time)) = (item.due, item.time) {
            reminders.push(of_a_todo(group, item, moment(date, time), clock));
        }
    }
    said.put_off = waiting;
    reminders
}

fn open(groups: &[Group]) -> impl Iterator<Item = (&Group, &Item)> {
    groups.iter().flat_map(|group| {
        let items = group.items.iter().filter(|item| !item.done);
        items.map(move |item| (group, item))
    })
}

/// What a todo that has been said is known by. Its line is left out: something added above
/// it would move it.
fn key(group: &Group, item: &Item) -> String {
    format!("{}\n{}", group.rel.display(), item.text)
}

/// A day's name as it is in the middle of a sentence: `tomorrow`, but `Friday`.
fn said_in_line(day: String) -> String {
    if day == lang::common::yesterday() || day == lang::dates::tomorrow() {
        day.to_lowercase()
    } else {
        day
    }
}

fn of_a_todo(group: &Group, item: &Item, at: DateTime, clock: DateTime) -> Reminder {
    let time = due::clock((at.hour(), at.minute()));
    let day = if at.date() == clock.date() {
        String::new()
    } else {
        format!("{} ", said_in_line(due::label(at.date(), clock.date())))
    };
    let left = at.since(clock).map_or(0, |span| {
        i64::from(span.get_hours()) * 60 + span.get_minutes()
    });
    let left = match left {
        left if left <= 0 => String::new(),
        1 => lang::reminders::in_1_minute().to_owned(),
        60 => lang::reminders::in_an_hour().to_owned(),
        left => lang::reminders::in_minutes(left),
    };
    Reminder {
        title: named(item),
        body: lang::reminders::due_at(&day, &left, &time, &group.title),
        of: Some(Of {
            note: group.rel.clone(),
            line: item.line,
            text: item.text.clone(),
        }),
    }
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
        1 => lang::reminders::one_todo().to_owned(),
        count => lang::reminders::todos(count),
    };
    let (title, listed) = match (today.len(), overdue.len()) {
        (0, 0) => return None,
        (0, 1) => (lang::reminders::one_todo_is_overdue().to_owned(), overdue),
        (0, late) => (lang::reminders::todos_are_overdue(late), overdue),
        (due, 0) => (lang::reminders::due_today(todos(due)), today),
        (due, late) => (lang::reminders::due_today_overdue(late, todos(due)), today),
    };
    let mut body: Vec<String> = listed.iter().take(NAMED).map(|item| named(item)).collect();
    if listed.len() > NAMED {
        body.push(lang::reminders::and_more(listed.len() - NAMED));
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

    const MORNING: Rules = Rules {
        morning: (9, 0),
        ahead: 0,
    };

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
    fn one_can_be_said_ahead_of_its_time() {
        let rules = Rules {
            ahead: 10,
            ..MORNING
        };
        let groups = group(&[
            "Call due:2026-12-25 at:15:30",
            "Bin due:2026-12-26 at:00:05",
        ]);
        let mut said = Said::default();
        now(&groups, &mut said, at(25, 9, 0), rules);
        assert!(now(&groups, &mut said, at(25, 15, 19), rules).is_empty());
        let given = now(&groups, &mut said, at(25, 15, 20), rules);
        assert_eq!(given[0].body, "Due at 15:30, in 10 minutes · Plan");
        assert!(now(&groups, &mut said, at(25, 15, 30), rules).is_empty());
        // One just after midnight is said before it, and not again after.
        let given = now(&groups, &mut said, at(25, 23, 56), rules);
        assert_eq!(given.len(), 1);
        assert_eq!(given[0].body, "Due tomorrow at 00:05, in 9 minutes · Plan");
        assert!(now(&groups, &mut said, at(26, 0, 5), rules).is_empty());
    }

    #[test]
    fn one_that_is_put_off_is_said_again() {
        let groups = group(&["Call due:2026-12-25 at:23:30", "Late due:2026-12-20"]);
        let mut said = Said::default();
        now(&groups, &mut said, at(25, 9, 0), MORNING);
        let given = now(&groups, &mut said, at(25, 23, 30), MORNING);
        said.put_off(given[0].of.as_ref(), at(25, 23, 31), 60);
        assert!(now(&groups, &mut said, at(25, 23, 59), MORNING).is_empty());
        // The next day, and in the file meanwhile.
        let dir = tempfile::tempdir().unwrap();
        said.save(dir.path()).unwrap();
        let mut said = Said::load(dir.path()).unwrap();
        assert!(now(&groups, &mut said, at(26, 0, 30), MORNING).is_empty());
        let given = now(&groups, &mut said, at(26, 0, 31), MORNING);
        assert_eq!(given.len(), 1);
        assert_eq!(given[0].body, "Due yesterday at 23:30 · Plan");
        assert!(now(&groups, &mut said, at(26, 0, 32), MORNING).is_empty());
        // One that is done meanwhile is not.
        said.put_off(given[0].of.as_ref(), at(26, 0, 32), 10);
        let done = group(&["xCall due:2026-12-25 at:23:30"]);
        assert!(now(&done, &mut said, at(26, 0, 50), MORNING).is_empty());
        assert!(now(&groups, &mut said, at(26, 0, 51), MORNING).is_empty());
    }

    #[test]
    fn the_mornings_can_be_put_off() {
        let groups = group(&["One due:2026-12-25"]);
        let mut said = Said::default();
        assert_eq!(now(&groups, &mut said, at(25, 9, 0), MORNING).len(), 1);
        said.put_off(None, at(25, 9, 5), 60);
        assert!(now(&groups, &mut said, at(25, 10, 4), MORNING).is_empty());
        assert_eq!(now(&groups, &mut said, at(25, 10, 5), MORNING).len(), 1);
        assert!(now(&groups, &mut said, at(25, 10, 6), MORNING).is_empty());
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

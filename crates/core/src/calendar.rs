//! What the two calendars have on their days, in the app and in the terminal version: the
//! daily notes and what is written in each (the plan, section 3.2), and the todos on the
//! days they are due (section 3.14), which [`crate::todo::by_day`] puts there.

use std::path::PathBuf;

use crate::dates::{self, Date};
use crate::index::Index;
use crate::library::Library;
use crate::todo::{Group, Item};
use crate::{day, emoji, lang};

/// The todos with no day that are listed before the rest are asked for.
pub const UNDATED: usize = 7;
/// The most lines that an entry of a month takes, where the day has room to spare.
const TALLEST: usize = 3;

/// The month or the week that a calendar has on show: the one with this day in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub day: Date,
    pub by_week: bool,
}

impl Span {
    /// Its weeks, whole. A month has days of the ones either side.
    pub fn weeks(self) -> Vec<[Date; 7]> {
        if self.by_week {
            vec![dates::week_of(self.day)]
        } else {
            dates::month_weeks(self.day)
        }
    }

    /// The first day on show and the last.
    pub fn ends(self) -> (Date, Date) {
        let weeks = self.weeks();
        let first = weeks.first().and_then(|week| week.first());
        let last = weeks.last().and_then(|week| week.last());
        (
            first.copied().unwrap_or(self.day),
            last.copied().unwrap_or(self.day),
        )
    }

    /// Whether the day is on show, if only as one of the month before or after.
    pub fn has(self, day: Date) -> bool {
        let (first, last) = self.ends();
        (first..=last).contains(&day)
    }

    /// Whether the day is one of the week, or of the month itself.
    pub fn is_of(self, day: Date) -> bool {
        if self.by_week {
            self.has(day)
        } else {
            dates::same_month(day, self.day)
        }
    }

    pub fn name(self) -> String {
        if self.by_week {
            dates::week_label(self.day)
        } else {
            dates::month_label(self.day)
        }
    }

    /// The same day `by` weeks on, or the first day of the month that is `by` months on.
    pub fn step(self, by: i32) -> Date {
        if self.by_week {
            dates::add_days(self.day, i64::from(by) * 7)
        } else {
            dates::add_months(self.day, by)
        }
    }
}

/// The day that a calendar opens at from `day`, or `None` for the month or the week with
/// today in it, which goes on to the next one when today does.
pub fn opens_at(day: Option<Date>, today: Date, by_week: bool) -> Option<Date> {
    let now = Span {
        day: today,
        by_week,
    };
    day.filter(|day| !now.is_of(*day))
}

// ----- What is written on a day ---------------------------------------------------------

/// What a day's note says.
#[derive(Clone, Debug, PartialEq)]
pub struct Written {
    pub note: PathBuf,
    pub lines: Vec<Line>,
}

/// One line on a day.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// Where it is in the note, counted from 1.
    pub line: usize,
    pub time: Option<String>,
    pub text: String,
    /// Whether it is done, if it is a todo.
    pub todo: Option<bool>,
}

impl Line {
    /// The whole of it, for a reader that cannot see how it is drawn.
    pub fn said(&self) -> String {
        match (&self.time, self.todo) {
            (Some(time), _) if self.text.is_empty() => time.clone(),
            (Some(time), _) => format!("{time} {}", self.text),
            (None, Some(true)) => lang::calendar::done(&self.text),
            (None, Some(false)) => lang::calendar::to_do(&self.text),
            (None, None) => self.text.clone(),
        }
    }

    /// What it is called in a menu, which would be as wide as the longest of them.
    pub fn menu_name(&self) -> String {
        const LONGEST: usize = 60;
        let said = match &self.time {
            Some(time) => format!("{time} {}", self.text),
            None => self.text.clone(),
        };
        if said.chars().count() <= LONGEST {
            return said;
        }
        let cut: String = said.chars().take(LONGEST).collect();
        format!("{}…", cut.trim_end())
    }
}

/// What was written on `date`: the entries of its note and then its todos, which are among
/// `todos`. `None` when there is no note, or nothing in it.
pub fn written_on(
    date: Date,
    library: &Library,
    index: &Index,
    todos: &[Group],
) -> Option<Written> {
    let note = library.daily_note(date).filter(|note| !note.blank)?;
    let plain = |text: &str| emoji::shown(text).into_owned();
    // With no text it has not been read, or is still in the cloud: it is what the list has.
    let entries = index.text(&note.rel).map(day::entries).unwrap_or_default();
    let entries = entries.into_iter().map(|entry| Line {
        line: entry.line,
        time: entry.time,
        text: plain(&entry.text),
        todo: None,
    });
    let group = todos.iter().find(|group| group.rel == note.rel);
    let items = group.into_iter().flat_map(|group| &group.items);
    let items = items.map(|item| Line {
        line: item.line,
        time: None,
        text: plain(name_of(item)),
        todo: Some(item.done),
    });
    let mut lines: Vec<Line> = entries.chain(items).collect();
    if lines.is_empty() {
        let said = if note.snippet.is_empty() {
            &note.title
        } else {
            &note.snippet
        };
        lines.push(Line {
            line: 1,
            time: None,
            text: plain(said),
            todo: None,
        });
    }
    Some(Written {
        note: note.rel.clone(),
        lines,
    })
}

/// How many of the days on show have something written on them.
pub fn written_in(days: usize) -> String {
    match days {
        0 => lang::calendar::nothing_written().to_owned(),
        1 => lang::calendar::written_in_on_1_day().to_owned(),
        days => lang::calendar::written_in_on_days(days),
    }
}

// ----- The todos ------------------------------------------------------------------------

/// What a todo is called on a calendar.
pub fn name_of(item: &Item) -> &str {
    if item.shown.is_empty() {
        &item.text
    } else {
        &item.shown
    }
}

/// The todos that are to be done and have no day, which are under the days.
pub fn undated(groups: &[Group]) -> impl Iterator<Item = (&Group, &Item)> {
    let items = groups
        .iter()
        .flat_map(|group| group.items.iter().map(move |item| (group, item)));
    items.filter(|(_, item)| !item.done && item.due.is_none())
}

// ----- The room there is on a day -------------------------------------------------------

/// How many of `count` things are shown on a day with room for `room`, and how many are not.
/// The line that says how many more there are takes the place of one.
pub fn fitting(count: usize, room: usize) -> (usize, usize) {
    if count <= room {
        (count, 0)
    } else {
        let shown = room.saturating_sub(1);
        (shown, count - shown)
    }
}

/// How many lines of text each of `count` entries may have on a day with room for `room`.
pub fn lines_each(count: usize, room: usize) -> usize {
    (room / count.max(1)).clamp(1, TALLEST)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn line(time: Option<&str>, text: &str, todo: Option<bool>) -> Line {
        Line {
            line: 1,
            time: time.map(str::to_owned),
            text: text.to_owned(),
            todo,
        }
    }

    #[test]
    fn a_line_is_said_with_its_time_or_whether_it_is_done() {
        assert_eq!(line(Some("14:32"), "Call", None).said(), "14:32 Call");
        assert_eq!(line(Some("14:32"), "", None).said(), "14:32");
        assert_eq!(line(None, "A walk", None).said(), "A walk");
        assert_eq!(line(None, "Post it", Some(true)).said(), "Post it, done");
        assert_eq!(line(None, "Post it", Some(false)).said(), "Post it, to do");
    }

    #[test]
    fn a_calendar_opens_at_the_week_or_the_month_of_the_day() {
        let day = |month, day| Date::new(2026, month, day).ok();
        let today = Date::constant(2026, 12, 26);
        assert_eq!(opens_at(None, today, false), None);
        assert_eq!(opens_at(day(12, 10), today, false), None);
        assert_eq!(opens_at(day(11, 30), today, false), day(11, 30));
        // A day of this month is in another week of it.
        assert_eq!(opens_at(day(12, 10), today, true), day(12, 10));
        assert_eq!(opens_at(day(12, 21), today, true), None);
        assert_eq!(opens_at(None, today, true), None);
    }

    #[test]
    fn a_month_has_the_days_either_side_and_a_week_only_its_own() {
        let day = |month, day| Date::constant(2026, month, day);
        let month = Span {
            day: day(12, 26),
            by_week: false,
        };
        assert_eq!(month.ends(), (day(11, 30), Date::constant(2027, 1, 3)));
        assert!(month.has(day(11, 30)) && !month.is_of(day(11, 30)));
        assert_eq!(month.step(-1), day(11, 1));
        let week = Span {
            by_week: true,
            ..month
        };
        assert_eq!(week.ends(), (day(12, 21), day(12, 27)));
        assert!(week.is_of(day(12, 21)) && !week.has(day(12, 20)));
        assert_eq!(week.step(1), Date::constant(2027, 1, 2));
        assert_eq!(week.weeks().len(), 1);
    }

    #[test]
    fn a_quiet_day_has_room_for_more_of_each_entry() {
        assert_eq!(lines_each(1, 5), 3);
        assert_eq!(lines_each(2, 5), 2);
        assert_eq!(lines_each(3, 5), 1);
        assert_eq!(lines_each(9, 5), 1);
        assert_eq!(lines_each(1, 1), 1);
    }

    #[test]
    fn a_day_says_how_many_more_there_are() {
        assert_eq!(fitting(3, 4), (3, 0));
        assert_eq!(fitting(4, 4), (4, 0));
        assert_eq!(fitting(5, 4), (3, 2));
        assert_eq!(fitting(2, 1), (0, 2));
    }

    #[test]
    fn a_long_line_is_cut_short_in_a_menu() {
        assert_eq!(line(Some("09:00"), "Up", None).menu_name(), "09:00 Up");
        let long = line(None, &"word ".repeat(40), None).menu_name();
        assert!(long.chars().count() <= 61, "{long}");
        assert!(long.ends_with("word…"), "{long}");
    }
}

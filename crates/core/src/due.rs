//! The day a todo is due (the plan, section 3.14).
//!
//! It is written in the todo's own line, so that it goes wherever the line goes and any
//! other app shows it:
//!
//! ```markdown
//! - [ ] Call the plumber due:2026-12-28
//! ```
//!
//! `due:` and the date is how [todo.txt](https://github.com/todotxt/todo.txt) writes it. A
//! date written the way Obsidian's Tasks plugin does, `📅 2026-12-28`, is read as well, and
//! stays in that form when it is changed.
//!
//! A day can be typed as a word where a todo is added, `due:tomorrow` or `due:friday`. The
//! word is turned into the date as it is saved, because it would mean another day tomorrow.
//! A word in a note that was written by hand is left alone, and is not a date.
//!
//! A time can stand beside it, `at:15:30`, which is when the reminder of it comes
//! ([`crate::remind`]). [`crate::repeat`] has the third mark, for one that comes round, and
//! [`crate::board`] the fourth, for the column it is in.
//!
//! Nothing here reads a clock: today is an argument.

use std::ops::Range;

use jiff::civil::Date;

use crate::{dates, lang, repeat};

/// What stands before the date.
pub const MARK: &str = "due:";
/// The same as Obsidian's Tasks plugin writes it.
const TASKS_MARK: &str = "📅";
/// What stands before the time.
const TIME_MARK: &str = "at:";

/// A date in a todo's text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// The whole mark, `due:2026-12-28`, in bytes of the text.
    pub range: Range<usize>,
    /// The date alone.
    pub day: Range<usize>,
    pub date: Date,
}

/// The words of `text` with where each is.
fn words(text: &str) -> impl Iterator<Item = (Range<usize>, &str)> {
    text.split_whitespace().map(move |word| {
        let start = word.as_ptr() as usize - text.as_ptr() as usize;
        (start..start + word.len(), word)
    })
}

/// The day the todo that says `text` is due, the first if it says two.
pub fn find(text: &str) -> Option<Found> {
    let mut calendar: Option<usize> = None;
    for (range, word) in words(text) {
        // Inside inline code it is only text.
        if text[..range.start].matches('`').count() % 2 == 1 {
            calendar = None;
            continue;
        }
        let (start, day) = if let Some(day) = after_mark(word) {
            (range.start, day)
        } else if let Some(day) = word.strip_prefix(TASKS_MARK) {
            // The emoji may be written with the selector that asks for colour.
            let day = day.trim_start_matches('\u{fe0f}');
            if day.is_empty() {
                calendar = Some(range.start);
                continue;
            }
            (range.start, day)
        } else if let Some(start) = calendar {
            (start, word)
        } else {
            continue;
        };
        calendar = None;
        // A comma or a full stop may follow it, in a sentence.
        let day = day.trim_end_matches([',', '.', ';', ')']);
        if let Some(date) = dates::parse_daily_stem(day) {
            let from = day.as_ptr() as usize - text.as_ptr() as usize;
            return Some(Found {
                range: start..from + day.len(),
                day: from..from + day.len(),
                date,
            });
        }
    }
    None
}

/// What follows `due:` in a word, whatever the case it is in.
fn after_mark(word: &str) -> Option<&str> {
    after(word, MARK)
}

fn after<'a>(word: &'a str, mark: &str) -> Option<&'a str> {
    word.get(..mark.len())
        .filter(|start| start.eq_ignore_ascii_case(mark))
        .map(|_| &word[mark.len()..])
}

/// The words of `text` that begin with `mark` and are not in inline code: where each is, and
/// what follows the mark without the punctuation of a sentence.
pub(crate) fn marked<'a>(
    text: &'a str,
    mark: &'static str,
) -> impl Iterator<Item = (Range<usize>, &'a str)> {
    words(text).filter_map(move |(range, word)| {
        let said = after(word, mark)?.trim_end_matches([',', '.', ';', ')']);
        text[..range.start]
            .matches('`')
            .count()
            .is_multiple_of(2)
            .then_some((range, said))
    })
}

/// A time of day, as hours and minutes.
pub type Time = (i8, i8);

/// Reads a time: `15:30`, `9:05`, and as it may be typed, `3pm`, `3:30pm` or `15`.
pub fn read_time(word: &str) -> Option<Time> {
    let word = word.to_lowercase();
    let (clock, half) = match (word.strip_suffix("am"), word.strip_suffix("pm")) {
        (Some(clock), _) => (clock, Some(0)),
        (_, Some(clock)) => (clock, Some(12)),
        _ => (word.as_str(), None),
    };
    let (hour, minute) = clock.split_once(':').unwrap_or((clock, "00"));
    let digits = |part: &str, most: usize| {
        (1..=most).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_digit())
    };
    if !digits(hour, 2) || minute.len() != 2 || !digits(minute, 2) {
        return None;
    }
    let (hour, minute): (i8, i8) = (hour.parse().ok()?, minute.parse().ok()?);
    let hour = match half {
        Some(half) if (1..=12).contains(&hour) => hour % 12 + half,
        Some(_) => return None,
        None => hour,
    };
    (hour < 24 && minute < 60).then_some((hour, minute))
}

/// How a time is shown and written: `09:05`.
pub fn clock((hour, minute): Time) -> String {
    format!("{hour:02}:{minute:02}")
}

fn find_time(text: &str) -> Option<(Range<usize>, Time)> {
    marked(text, TIME_MARK).find_map(|(range, word)| {
        // Written whole in a note. `at:3` in a sentence is not to be taken for one.
        let time = read_time(word).filter(|_| word.contains(':'))?;
        Some((
            range.start..range.start + TIME_MARK.len() + word.len(),
            time,
        ))
    })
}

/// The time of day the todo that says `text` is due, if it says one and a day with it.
pub fn time(text: &str) -> Option<Time> {
    date(text)?;
    find_time(text).map(|(_, time)| time)
}

/// `text` without what is at `range`, and without the gap that would leave.
pub(crate) fn cut(text: &str, range: Range<usize>) -> String {
    // It goes with the space before it, or after it when it comes first.
    let before = text[..range.start].trim_end_matches(' ');
    let after = &text[range.end..];
    if before.is_empty() {
        after.trim_start_matches(' ').to_owned()
    } else {
        format!("{before}{after}")
    }
}

/// `text` with `date` written at `at`, or at its end.
pub(crate) fn insert_day(text: &str, date: Date, at: Option<usize>) -> String {
    match at {
        Some(at) => format!("{}{} {}", &text[..at], written(date), &text[at..]),
        None => with_day(text, date).unwrap_or_else(|| text.to_owned()),
    }
}

/// `text` due on `date`. `None` when it is already.
pub(crate) fn with_day(text: &str, date: Date) -> Option<String> {
    change(text, Some(date))
        .map(|(range, new)| format!("{}{new}{}", &text[..range.start], &text[range.end..]))
}

/// `text` without its day, and with everything else it says.
pub(crate) fn without_day(text: &str) -> String {
    match change(text, None) {
        Some((range, _)) => cut(text, range),
        None => text.to_owned(),
    }
}

/// A todo's text made due on another day, or on none. Without a day the time and how often
/// it comes round go too, since both hang from it. `None` when it says so already.
pub fn with(text: &str, due: Option<Date>) -> Option<String> {
    match due {
        Some(date) => with_day(text, date),
        None => Some(without(text)).filter(|bare| bare != text),
    }
}

/// The day the todo that says `text` is due.
pub fn date(text: &str) -> Option<Date> {
    find(text).map(|found| found.date)
}

/// How a date is written in a todo.
pub fn written(date: Date) -> String {
    format!("{MARK}{}", dates::daily_stem(date))
}

/// What to change in a todo's text so that it is due on another day, or on none: a place in
/// the text and what goes there. `None` when it says so already. Nothing else is touched.
fn change(text: &str, due: Option<Date>) -> Option<(Range<usize>, String)> {
    match (find(text), due) {
        (Some(found), Some(date)) => {
            (found.date != date).then(|| (found.day, dates::daily_stem(date)))
        }
        (Some(found), None) => Some((found.range, String::new())),
        (None, Some(date)) => {
            let end = text.trim_end().len();
            let space = if end == 0 { "" } else { " " };
            Some((end..end, format!("{space}{}", written(date))))
        }
        (None, None) => None,
    }
}

/// A todo's text without the day, the time and how often it comes round, for showing where
/// those are shown beside it.
pub fn without(text: &str) -> String {
    let mut bare = text.to_owned();
    // The time first: it is one only beside a day.
    if time(&bare).is_some()
        && let Some((range, _)) = find_time(&bare)
    {
        bare = cut(&bare, range);
    }
    bare = without_day(&bare);
    if let Some((range, _)) = repeat::find(&bare) {
        bare = cut(&bare, range);
    }
    bare
}

/// The day a word typed after `due:` means: a date, `today`, `tomorrow`, `next-week`, which
/// is its Monday, or the name of a day or its first three letters, which is the next one
/// after today.
pub fn day(word: &str, today: Date) -> Option<Date> {
    let word = word.to_lowercase();
    match word.as_str() {
        "today" => return Some(today),
        "tomorrow" => return Some(dates::add_days(today, 1)),
        "next-week" => return day("monday", today),
        _ => {}
    }
    if let Some(date) = dates::parse_daily_stem(&word) {
        return Some(date);
    }
    (1..=7)
        .map(|days| dates::add_days(today, days))
        .find(|date| {
            let name = dates::day_name(*date).to_lowercase();
            name == word || word.len() == 3 && name.starts_with(&word)
        })
}

/// What was typed for a todo, a line for each, with a day given as a word after `due:` turned
/// into its date and a time after `at:` into hours and minutes. One that has a time or comes
/// round, and no day, is given its first.
pub fn settle(typed: &str, today: Date) -> String {
    let lines: Vec<String> = typed
        .split('\n')
        .map(|line| settle_line(line, today))
        .collect();
    lines.join("\n")
}

fn settle_line(typed: &str, today: Date) -> String {
    let mut line = typed.to_owned();
    // From the end, so that the places before stay right.
    let said: Vec<_> = marked(typed, MARK).collect();
    for (range, word) in said.into_iter().rev() {
        if dates::parse_daily_stem(word).is_none()
            && let Some(date) = day(word, today)
        {
            line.replace_range(
                range.start..range.start + MARK.len() + word.len(),
                &written(date),
            );
        }
    }
    let timed: Vec<_> = marked(&line, TIME_MARK)
        .filter_map(|(range, word)| {
            let time = read_time(word)?;
            Some((
                range.start..range.start + TIME_MARK.len() + word.len(),
                time,
            ))
        })
        .collect();
    for (range, time) in timed.iter().rev() {
        line.replace_range(range.clone(), &format!("{TIME_MARK}{}", clock(*time)));
    }
    if date(&line).is_none() {
        let repeat = repeat::find(&line);
        let first = repeat
            .as_ref()
            .map_or(today, |(_, every)| every.first(today));
        let time = find_time(&line).map(|(range, _)| range.start);
        let at = repeat
            .map(|(range, _)| range.start)
            .into_iter()
            .chain(time)
            .min();
        if at.is_some() {
            line = insert_day(&line, first, at);
        }
    }
    line
}

/// Where the day being typed after `due:` starts in `before`, the caret's line up to the
/// caret, when the line is a todo's. Nothing is offered once the date is whole.
pub fn typing(before: &str) -> Option<usize> {
    typing_after(before, MARK).filter(|at| dates::parse_daily_stem(&before[*at..]).is_none())
}

/// Where what is being typed after `mark` starts in `before`, when the line is a todo's.
pub(crate) fn typing_after(before: &str, mark: &str) -> Option<usize> {
    let word = before
        .rfind(char::is_whitespace)
        .map(|space| space + before[space..].chars().next().map_or(0, char::len_utf8))?;
    after(&before[word..], mark)?;
    let line = before.trim_start_matches([' ', '\t', '>']);
    let rest = ["- ", "* ", "+ "]
        .iter()
        .find_map(|bullet| line.strip_prefix(bullet))
        .or_else(|| {
            let digits = line.bytes().take_while(u8::is_ascii_digit).count();
            let rest = &line[digits..];
            (digits > 0)
                .then(|| rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")))
                .flatten()
        })?
        .trim_start();
    let is_todo = ["[ ] ", "[x] ", "[X] "]
        .iter()
        .any(|marker| rest.starts_with(marker));
    let in_code = before[..word].matches('`').count() % 2 == 1;
    (is_todo && !in_code).then_some(word + mark.len())
}

/// The days offered where one is chosen, each with what it is called: today, tomorrow and
/// the five days after them by name, then a week from today.
pub fn choices(today: Date) -> Vec<(String, Date)> {
    (0..=7)
        .map(|days| {
            let date = dates::add_days(today, days);
            let name = match days {
                0 => lang::common::today().to_owned(),
                1 => lang::dates::tomorrow().to_owned(),
                7 => lang::dates::in_a_week().to_owned(),
                _ => dates::day_name(date).to_owned(),
            };
            (name, date)
        })
        .collect()
}

/// Which of the [`choices`] what has been typed after `due:` may be going to be.
pub fn offer(typed: &str, today: Date) -> Vec<(String, Date)> {
    let typed = typed.to_lowercase();
    choices(today)
        .into_iter()
        .filter(|(name, date)| {
            name.to_lowercase().starts_with(&typed) || dates::daily_stem(*date).starts_with(&typed)
        })
        .collect()
}

/// A day as it is shown beside a todo: `Today`, `Tomorrow`, `Yesterday`, the name of a day
/// in the week to come, or `28 December`, with the year when it is another one.
pub fn label(date: Date, today: Date) -> String {
    let days = today
        .until(date)
        .map(|span| span.get_days())
        .unwrap_or(i32::MAX);
    match days {
        0 | -1 => dates::relative_day(date, today),
        1 => lang::dates::tomorrow().to_owned(),
        2..=6 => dates::day_name(date).to_owned(),
        // A day gone by is given by its date: its name alone would be read as the next one.
        _ => {
            let year = if date.year() == today.year() {
                String::new()
            } else {
                format!(" {}", date.year())
            };
            format!("{} {}{year}", date.day(), dates::month_name(date))
        }
    }
}

/// How soon a todo is due, in the order the Todo view shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum When {
    Overdue,
    Today,
    Upcoming,
}

impl When {
    pub const ALL: [When; 3] = [When::Overdue, When::Today, When::Upcoming];

    pub fn of(date: Date, today: Date) -> When {
        match date.cmp(&today) {
            std::cmp::Ordering::Less => When::Overdue,
            std::cmp::Ordering::Equal => When::Today,
            std::cmp::Ordering::Greater => When::Upcoming,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            When::Overdue => lang::dates::overdue(),
            When::Today => lang::dates::due_today(),
            When::Upcoming => lang::dates::upcoming(),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use jiff::civil::date as on;

    use super::*;

    /// A Friday.
    fn today() -> Date {
        on(2026, 12, 25)
    }

    fn changed(text: &str, due: Option<Date>) -> Option<String> {
        change(text, due)
            .map(|(range, new)| format!("{}{new}{}", &text[..range.start], &text[range.end..]))
    }

    #[test]
    fn a_date_is_found_in_either_form() {
        for text in [
            "Call due:2026-12-28",
            "due:2026-12-28 Call",
            "Call (Due:2026-12-28), then due:2027-01-01".trim_start_matches("Call ("),
            "Call due:2026-12-28.",
            "Call 📅 2026-12-28",
            "Call 📅2026-12-28 🔁 every week",
        ] {
            assert_eq!(date(text), Some(on(2026, 12, 28)), "{text}");
        }
        for text in [
            "Call",
            "Call on 2026-12-28",
            "Call due: 2026-12-28",
            "Call due:tomorrow",
            "Call due:2026-02-30",
            "Write `due:2026-12-28` in it",
            "overdue:2026-12-28",
            "📅 soon 2026-12-28",
        ] {
            assert_eq!(date(text), None, "{text}");
        }
    }

    #[test]
    fn changing_the_date_changes_nothing_else() {
        let next = Some(on(2027, 1, 4));
        assert_eq!(
            changed("Call **Sam** #work", next).as_deref(),
            Some("Call **Sam** #work due:2027-01-04")
        );
        assert_eq!(
            changed("Call due:2026-12-28 #work", next).as_deref(),
            Some("Call due:2027-01-04 #work")
        );
        assert_eq!(
            changed("Call 📅 2026-12-28", next).as_deref(),
            Some("Call 📅 2027-01-04")
        );
        assert_eq!(changed("Call due:2027-01-04", next), None);
        assert_eq!(changed("", next).as_deref(), Some("due:2027-01-04"));
    }

    #[test]
    fn taking_the_date_out_leaves_no_gap() {
        assert_eq!(without("Call due:2026-12-28 #work"), "Call #work");
        assert_eq!(without("Call due:2026-12-28"), "Call");
        assert_eq!(without("due:2026-12-28 Call"), "Call");
        assert_eq!(without("Call 📅 2026-12-28"), "Call");
        assert_eq!(without("Call  Sam"), "Call  Sam");
        assert_eq!(change("Call", None), None);
    }

    #[test]
    fn a_word_for_a_day_becomes_its_date() {
        assert_eq!(settle("Call due:today", today()), "Call due:2026-12-25");
        assert_eq!(
            settle("Call due:Tomorrow, then rest\nPost due:mon", today()),
            "Call due:2026-12-26, then rest\nPost due:2026-12-28"
        );
        // Friday on a Friday is the next one.
        assert_eq!(settle("due:friday", today()), "due:2027-01-01");
        assert_eq!(settle("due:next-week", today()), "due:2026-12-28");
        for same in [
            "Call due:someday",
            "Call due:2026-12-28",
            "The rent is due: friday",
            "Type `due:friday` here",
            "Call",
        ] {
            assert_eq!(settle(same, today()), same);
        }
    }

    #[test]
    fn a_time_is_read_with_its_day() {
        for (typed, time) in [
            ("15:30", (15, 30)),
            ("9:05", (9, 5)),
            ("3pm", (15, 0)),
            ("12am", (0, 0)),
            ("12:15PM", (12, 15)),
            ("15", (15, 0)),
        ] {
            assert_eq!(read_time(typed), Some(time), "{typed}");
        }
        for not in ["", "24:00", "9:5", "13pm", "0am", "noon", "1:60", "+1:00"] {
            assert_eq!(read_time(not), None, "{not}");
        }
        assert_eq!(time("Call due:2026-12-28 at:15:30."), Some((15, 30)));
        assert_eq!(time("Call at:15:30"), None);
        assert_eq!(time("Call due:2026-12-28 at:15"), None);
        assert_eq!(
            without("Call Sam due:2026-12-28 at:15:30 every:week #work"),
            "Call Sam #work"
        );
        assert_eq!(without("Look at:15:30"), "Look at:15:30");
        assert_eq!(
            with("Call due:2026-12-28 at:15:30 every:week", None).as_deref(),
            Some("Call")
        );
        assert_eq!(
            with("Call due:2026-12-28 at:15:30", Some(today())).as_deref(),
            Some("Call due:2026-12-25 at:15:30")
        );
    }

    #[test]
    fn a_time_or_a_repeat_with_no_day_is_given_its_first() {
        for (typed, settled) in [
            ("Call at:3pm", "Call due:2026-12-25 at:15:00"),
            ("Call due:mon at:9:30am", "Call due:2026-12-28 at:09:30"),
            ("Bins every:week", "Bins due:2026-12-25 every:week"),
            (
                "Bins every:monday at:8",
                "Bins due:2026-12-28 every:monday at:08:00",
            ),
            (
                "One\nBins every:friday\n",
                "One\nBins due:2026-12-25 every:friday\n",
            ),
            ("Look at:home", "Look at:home"),
        ] {
            assert_eq!(settle(typed, today()), settled);
        }
    }

    #[test]
    fn days_are_offered_after_due_in_a_todo_only() {
        assert_eq!(typing("- [ ] Call due:"), Some(15));
        assert_eq!(typing("  1. [x] Call due:to"), Some(18));
        assert_eq!(typing("> - [ ] due:2026"), Some(12));
        for not in [
            "Call due:",
            "- Call due:",
            "- [ ] Call",
            "- [ ] Call due: ",
            "- [ ] Call due:2026-12-28",
            "- [ ] `a due:",
            "due:",
        ] {
            assert_eq!(typing(not), None, "{not}");
        }
        let names = |typed: &str| -> Vec<String> {
            offer(typed, today())
                .into_iter()
                .map(|(name, _)| name)
                .collect()
        };
        assert_eq!(
            names(""),
            [
                "Today",
                "Tomorrow",
                "Sunday",
                "Monday",
                "Tuesday",
                "Wednesday",
                "Thursday",
                "In a Week"
            ]
        );
        assert_eq!(names("t"), ["Today", "Tomorrow", "Tuesday", "Thursday"]);
        assert_eq!(names("2026-12-2").len(), 5);
        assert!(names("x").is_empty());
    }

    #[test]
    fn a_day_is_overdue_only_once_it_is_over() {
        assert_eq!(When::of(on(2026, 12, 24), today()), When::Overdue);
        assert_eq!(When::of(today(), today()), When::Today);
        assert_eq!(When::of(on(2026, 12, 26), today()), When::Upcoming);
    }

    #[test]
    fn a_day_is_shown_by_its_name_only_when_that_can_mean_no_other() {
        let today = on(2026, 12, 25);
        let shown = [
            (on(2026, 12, 25), "Today"),
            (on(2026, 12, 26), "Tomorrow"),
            (on(2026, 12, 24), "Yesterday"),
            (on(2026, 12, 28), "Monday"),
            (on(2026, 12, 31), "Thursday"),
            (on(2027, 1, 1), "1 January 2027"),
            (on(2026, 12, 21), "21 December"),
        ];
        for (day, expected) in shown {
            assert_eq!(label(day, today), expected);
        }
    }
}

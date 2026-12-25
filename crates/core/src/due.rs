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
//! Nothing here reads a clock: today is an argument.

use std::ops::Range;

use jiff::civil::Date;

use crate::dates;

/// What stands before the date.
const MARK: &str = "due:";
/// The same as Obsidian's Tasks plugin writes it.
const TASKS_MARK: &str = "📅";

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
    word.get(..MARK.len())
        .filter(|mark| mark.eq_ignore_ascii_case(MARK))
        .map(|_| &word[MARK.len()..])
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
pub fn change(text: &str, due: Option<Date>) -> Option<(Range<usize>, String)> {
    match (find(text), due) {
        (Some(found), Some(date)) => {
            (found.date != date).then(|| (found.day, dates::daily_stem(date)))
        }
        (Some(found), None) => {
            // It goes with the space before it, or after it when it comes first.
            let mut range = found.range;
            let before = text[..range.start].trim_end_matches(' ').len();
            if before > 0 {
                range.start = before;
            } else {
                let after = &text[range.end..];
                range.end += after.len() - after.trim_start_matches(' ').len();
            }
            Some((range, String::new()))
        }
        (None, Some(date)) => {
            let end = text.trim_end().len();
            let space = if end == 0 { "" } else { " " };
            Some((end..end, format!("{space}{}", written(date))))
        }
        (None, None) => None,
    }
}

/// A todo's text without the date, for showing where the date is shown beside it.
pub fn without(text: &str) -> String {
    match change(text, None) {
        Some((range, _)) => format!("{}{}", &text[..range.start], &text[range.end..]),
        None => text.to_owned(),
    }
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

/// What was typed for a todo, with a day given as a word after `due:` turned into its date.
pub fn settle(typed: &str, today: Date) -> String {
    let mut settled = String::with_capacity(typed.len());
    let mut copied = 0;
    for (range, word) in words(typed) {
        let Some(name) = after_mark(word) else {
            continue;
        };
        if typed[..range.start].matches('`').count() % 2 == 1 {
            continue;
        }
        let name = name.trim_end_matches([',', '.', ';', ')']);
        if dates::parse_daily_stem(name).is_some() {
            continue;
        }
        if let Some(date) = day(name, today) {
            settled.push_str(&typed[copied..range.start]);
            settled.push_str(&written(date));
            copied = range.start + MARK.len() + name.len();
        }
    }
    settled.push_str(&typed[copied..]);
    settled
}

/// Where the day being typed after `due:` starts in `before`, the caret's line up to the
/// caret, when the line is a todo's. Nothing is offered once the date is whole.
pub fn typing(before: &str) -> Option<usize> {
    let word = before
        .rfind(char::is_whitespace)
        .map(|space| space + before[space..].chars().next().map_or(0, char::len_utf8))?;
    let typed = after_mark(&before[word..])?;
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
    (is_todo && !in_code && dates::parse_daily_stem(typed).is_none()).then_some(word + MARK.len())
}

/// The days offered where one is chosen, each with what it is called: today, tomorrow and
/// the five days after them by name, then a week from today.
pub fn choices(today: Date) -> Vec<(String, Date)> {
    (0..=7)
        .map(|days| {
            let date = dates::add_days(today, days);
            let name = match days {
                0 => "Today".to_owned(),
                1 => "Tomorrow".to_owned(),
                7 => "In a Week".to_owned(),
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
        1 => "Tomorrow".to_owned(),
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
            When::Overdue => "Overdue",
            When::Today => "Due today",
            When::Upcoming => "Upcoming",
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

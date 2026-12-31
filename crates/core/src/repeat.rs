//! Todos that come round again (the plan, section 3.14).
//!
//! How often is written in the todo's own line, beside the day it is due:
//!
//! ```markdown
//! - [ ] Water the plants due:2026-12-28 every:week
//! ```
//!
//! Ticking one leaves it ticked where it is and writes the next above it, with its box empty
//! and the day it is next due. Clearing the tick takes the next one away again, if nothing
//! has been done with it since. [`follow`] does both, for every way there is to tick a box.
//!
//! Nothing here reads a clock: today is an argument.

use std::ops::Range;

use jiff::Span;
use jiff::civil::{Date, Weekday};

use crate::formatting::{self, Change};
use crate::passage::{self, Task};
use crate::{board, dates, due, lang};

/// What stands before how often.
const MARK: &str = "every:";

/// The furthest apart two can be, in whichever of days, weeks, months or years.
const MOST: u16 = 999;

/// How often a todo comes round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Every {
    Days(u16),
    /// Monday to Friday.
    Weekday,
    On(Weekday),
    Weeks(u16),
    Months(u16),
    Years(u16),
}

impl Every {
    /// What is offered in a menu.
    pub const CHOICES: [Every; 5] = [
        Every::Days(1),
        Every::Weekday,
        Every::Weeks(1),
        Every::Months(1),
        Every::Years(1),
    ];

    /// Reads what follows `every:`: `day`, `weekday`, `week`, `month`, `year`, the name of a
    /// day or its first three letters, or a number of them, as `2-weeks`.
    pub fn read(word: &str) -> Option<Every> {
        let word = word.to_lowercase();
        if word == "weekday" {
            return Some(Every::Weekday);
        }
        if let Some(day) = weekday(&word) {
            return Some(Every::On(day));
        }
        let (count, unit) = match word.split_once('-') {
            Some((count, unit)) => (count.parse::<u16>().ok()?, unit),
            None => (1, word.as_str()),
        };
        if !(1..=MOST).contains(&count) {
            return None;
        }
        match unit.strip_suffix('s').unwrap_or(unit) {
            "day" => Some(Every::Days(count)),
            "week" => Some(Every::Weeks(count)),
            "month" => Some(Every::Months(count)),
            "year" => Some(Every::Years(count)),
            _ => None,
        }
    }

    /// How it is written in a todo.
    pub fn written(self) -> String {
        let counted = |count: u16, unit: &str| match count {
            1 => format!("{MARK}{unit}"),
            count => format!("{MARK}{count}-{unit}s"),
        };
        match self {
            Every::Days(count) => counted(count, "day"),
            Every::Weekday => format!("{MARK}weekday"),
            Every::On(day) => format!("{MARK}{}", name(day).to_lowercase()),
            Every::Weeks(count) => counted(count, "week"),
            Every::Months(count) => counted(count, "month"),
            Every::Years(count) => counted(count, "year"),
        }
    }

    /// How it is said: `Every week`, `Every 2 weeks`, `Every Friday`.
    pub fn label(self) -> String {
        match self {
            Every::Days(count) => lang::dates::every_day(count.into()),
            Every::Weekday => lang::dates::every_weekday().to_owned(),
            Every::On(day) => lang::dates::every(dates::weekday_name(day)),
            Every::Weeks(count) => lang::dates::every_week(count.into()),
            Every::Months(count) => lang::dates::every_month(count.into()),
            Every::Years(count) => lang::dates::every_year(count.into()),
        }
    }

    /// The first day it falls on from `today`, for one that is given no day.
    pub fn first(self, today: Date) -> Date {
        match self {
            Every::Weekday | Every::On(_) => self.after(dates::add_days(today, -1), 1),
            _ => today,
        }
    }

    /// The day after `due` that it falls on next, passing over those before `today`, so that
    /// one done late does not come back late.
    pub fn next(self, due: Date, today: Date) -> Date {
        // Counted from the day it was due each time, so that a month with no 31st does not
        // make the one after it end on the 30th.
        let mut turns = match self {
            // Far enough back, a daily one would be stepped through day by day.
            Every::Days(count) => {
                let gone = i64::from(due.until(today).map_or(0, |span| span.get_days()));
                (gone / i64::from(count)).max(1)
            }
            _ => 1,
        };
        loop {
            let next = self.after(due, turns);
            // The end of the calendar gives the same day back.
            if next >= today || next <= due {
                return next;
            }
            turns += 1;
        }
    }

    fn after(self, date: Date, turns: i64) -> Date {
        let on = |wanted: &dyn Fn(Weekday) -> bool| {
            let mut date = date;
            let mut left = turns;
            while left > 0 {
                let next = dates::add_days(date, 1);
                if next == date {
                    break;
                }
                date = next;
                if wanted(date.weekday()) {
                    left -= 1;
                }
            }
            date
        };
        let span = match self {
            Every::Weekday => {
                return on(&|day| !matches!(day, Weekday::Saturday | Weekday::Sunday));
            }
            Every::On(wanted) => return on(&|day| day == wanted),
            Every::Days(count) => Span::new().try_days(turns * i64::from(count)),
            Every::Weeks(count) => Span::new().try_weeks(turns * i64::from(count)),
            Every::Months(count) => Span::new().try_months(turns * i64::from(count)),
            Every::Years(count) => Span::new().try_years(turns * i64::from(count)),
        };
        span.and_then(|span| date.checked_add(span)).unwrap_or(date)
    }
}

const WEEK: [Weekday; 7] = [
    Weekday::Monday,
    Weekday::Tuesday,
    Weekday::Wednesday,
    Weekday::Thursday,
    Weekday::Friday,
    Weekday::Saturday,
    Weekday::Sunday,
];

/// The word for a day in a note, which stays as it is in any language.
fn name(day: Weekday) -> &'static str {
    match day {
        Weekday::Monday => "Monday",
        Weekday::Tuesday => "Tuesday",
        Weekday::Wednesday => "Wednesday",
        Weekday::Thursday => "Thursday",
        Weekday::Friday => "Friday",
        Weekday::Saturday => "Saturday",
        Weekday::Sunday => "Sunday",
    }
}

fn weekday(word: &str) -> Option<Weekday> {
    WEEK.into_iter().find(|day| {
        let name = name(*day).to_lowercase();
        name == word || word.len() == 3 && name.starts_with(word)
    })
}

/// Where a todo's text says how often it comes round, and how often.
pub fn find(text: &str) -> Option<(Range<usize>, Every)> {
    due::marked(text, MARK).find_map(|(range, word)| {
        let start = range.start;
        Every::read(word).map(|every| (start..start + MARK.len() + word.len(), every))
    })
}

/// How often the todo that says `text` comes round.
pub fn every(text: &str) -> Option<Every> {
    find(text).map(|(_, every)| every)
}

/// A todo's text made to come round as often as `every`, or only once. One that has no day
/// is given its first. `None` when it says so already.
pub fn with(text: &str, every: Option<Every>, today: Date) -> Option<String> {
    let changed = match (find(text), every) {
        (Some((_, had)), Some(every)) if had == every => return None,
        (Some((range, _)), Some(every)) => {
            format!(
                "{}{}{}",
                &text[..range.start],
                every.written(),
                &text[range.end..]
            )
        }
        (Some((range, _)), None) => due::cut(text, range),
        (None, Some(every)) => {
            let text = text.trim_end();
            let space = if text.is_empty() { "" } else { " " };
            format!("{text}{space}{}", every.written())
        }
        (None, None) => return None,
    };
    match every {
        Some(every) if due::date(&changed).is_none() => Some(due::insert_day(
            &changed,
            every.first(today),
            find(&changed).map(|(range, _)| range.start),
        )),
        _ => Some(changed),
    }
}

/// Where how often is being typed after `every:`, as [`due::typing`] says for a day.
pub fn typing(before: &str) -> Option<usize> {
    due::typing_after(before, MARK)
}

/// What may be going to be typed after `every:`, each as it is written and as it is said.
pub fn offer(typed: &str) -> Vec<(String, String)> {
    let typed = typed.to_lowercase();
    Every::CHOICES
        .into_iter()
        .chain(WEEK.map(Every::On))
        .map(|every| (every.written()[MARK.len()..].to_owned(), every.label()))
        .filter(|(written, _)| written.starts_with(&typed) && *written != typed)
        .collect()
}

/// What [`follow`] did, for a list that shows the todos before they are read again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Followed {
    /// The next one was written on this line, and what was there and below moved down.
    Added { line: usize, text: String },
    /// The next one was taken from this line, and what was below moved up.
    Removed { line: usize },
}

/// Finishes the ticking of boxes in a note: `after` is `before` with boxes ticked or cleared
/// and nothing else changed. For each one ticked that comes round again the next is written
/// above it, and for each one cleared it is taken away. `None` when there is nothing more to
/// do, which is nearly always.
pub fn follow(before: &str, after: &str, today: Date) -> Option<(String, Vec<Followed>)> {
    if before.len() != after.len() || !after.to_ascii_lowercase().contains(MARK) {
        return None;
    }
    let (was, is) = (passage::tasks(before), passage::tasks(after));
    if was.len() != is.len() {
        return None;
    }
    let mut whole = after.to_owned();
    let mut done = Vec::new();
    // From the foot up, so that the places above stay right.
    for (at, (was, task)) in was.iter().zip(&is).enumerate().rev() {
        if was.done == task.done || was.text != task.text {
            continue;
        }
        let Some(every) = every(&task.text) else {
            continue;
        };
        let start = line_start(&whole, task.marker.start);
        if task.done {
            let end = line_end(&whole, task.marker.end);
            let day = due::date(&task.text);
            // One with no day was due on the day it was done.
            let next = match day {
                Some(day) => every.next(day, today),
                None => every.next(today, dates::add_days(today, 1)),
            };
            let said = whole[task.marker.end..end].trim();
            let said = due::with_day(said, next).unwrap_or_else(|| said.to_owned());
            // Nothing has been done about the next one yet.
            let said = board::without(&said);
            let line = format!("{}[ ] {said}\n", &whole[start..task.marker.start]);
            whole.insert_str(start, &line);
            done.push(Followed::Added {
                line: task.line,
                text: said,
            });
        } else if let Some(above) = at.checked_sub(1).map(|above| &is[above])
            && is_next(&whole, above, task)
        {
            let from = line_start(&whole, above.marker.start);
            whole.replace_range(from..start, "");
            done.push(Followed::Removed { line: above.line });
        }
    }
    (!done.is_empty()).then_some((whole, done))
}

/// [`formatting::toggle_task`], with what [`follow`] does after it, as one change.
pub fn toggle_task(
    text: &str,
    selection: Range<usize>,
    code_blocks: &[Range<usize>],
    today: Date,
) -> Option<Change> {
    let change = formatting::toggle_task(text, selection, code_blocks)?;
    let after = format!(
        "{}{}{}",
        &text[..change.range.start],
        change.with,
        &text[change.range.end..]
    );
    let Some((whole, done)) = follow(text, &after, today) else {
        return Some(change);
    };
    // The selection stays in the words it was in, on the line they are on now.
    let moved = |offset: usize| {
        let line = after[..offset].matches('\n').count() + 1;
        let column = offset - line_start(&after, offset);
        let line = done.iter().fold(line, |now, followed| match followed {
            Followed::Added { line: at, .. } if *at <= line => now + 1,
            Followed::Removed { line: at } if *at < line => now - 1,
            _ => now,
        });
        let start = whole
            .match_indices('\n')
            .nth(line.saturating_sub(2))
            .filter(|_| line > 1)
            .map_or(0, |(at, _)| at + 1);
        start + column
    };
    let select = moved(change.select.start)..moved(change.select.end);
    let start = text
        .char_indices()
        .zip(whole.chars())
        .find(|((_, before), after)| before != after)
        .map_or(text.len().min(whole.len()), |((at, _), _)| at);
    let same: usize = text[start..]
        .chars()
        .rev()
        .zip(whole[start..].chars().rev())
        .take_while(|(before, after)| before == after)
        .map(|(character, _)| character.len_utf8())
        .sum();
    Some(Change {
        range: start..text.len() - same,
        with: whole[start..whole.len() - same].to_owned(),
        select,
    })
}

/// Whether `above` is what ticking `task` wrote: on the line before it, set in as far, still
/// to do, and saying the same but for a later day.
fn is_next(whole: &str, above: &Task, task: &Task) -> bool {
    let lead = |task: &Task| &whole[line_start(whole, task.marker.start)..task.marker.start];
    above.line + 1 == task.line
        && !above.done
        && lead(above) == lead(task)
        && due::date(&above.text) > due::date(&task.text)
        && due::without_day(&above.text) == board::without(&due::without_day(&task.text))
}

fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |found| found + 1)
}

fn line_end(text: &str, at: usize) -> usize {
    text[at..].find('\n').map_or(text.len(), |found| at + found)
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

    fn ticked(note: &str, line: usize) -> String {
        let lines: Vec<&str> = note.split('\n').collect();
        let turned = if lines[line].contains("[ ]") {
            lines[line].replace("[ ]", "[x]")
        } else {
            lines[line].replace("[x]", "[ ]")
        };
        let mut after = lines.clone();
        after[line] = &turned;
        let after = after.join("\n");
        follow(note, &after, today()).map_or(after, |(whole, _)| whole)
    }

    #[test]
    fn how_often_is_read_and_written() {
        for (word, written, label) in [
            ("day", "every:day", "Every day"),
            ("Weekday", "every:weekday", "Every weekday"),
            ("fri", "every:friday", "Every Friday"),
            ("1-week", "every:week", "Every week"),
            ("2-weeks", "every:2-weeks", "Every 2 weeks"),
            ("3-month", "every:3-months", "Every 3 months"),
            ("year", "every:year", "Every year"),
        ] {
            let every = Every::read(word).unwrap();
            assert_eq!(every.written(), written);
            assert_eq!(every.label(), label);
            assert_eq!(super::every(&format!("Do it {written}.")), Some(every));
        }
        for not in [
            "",
            "0-days",
            "1000-days",
            "other-week",
            "fortnight",
            "-week",
        ] {
            assert_eq!(Every::read(not), None, "{not}");
        }
        assert_eq!(every("Write `every:week` in it"), None);
        assert_eq!(every("In every: week"), None);
    }

    #[test]
    fn the_next_day_is_after_this_one_and_not_gone_by() {
        let next = |word: &str, due: Date| Every::read(word).unwrap().next(due, today());
        assert_eq!(next("day", today()), on(2026, 12, 26));
        assert_eq!(next("weekday", today()), on(2026, 12, 28));
        assert_eq!(next("friday", today()), on(2027, 1, 1));
        // Done early, it is still the one after.
        assert_eq!(next("week", on(2026, 12, 28)), on(2027, 1, 4));
        // Done late, those between are passed over, and today's is not.
        assert_eq!(next("week", on(2026, 12, 4)), today());
        assert_eq!(next("week", on(2026, 12, 7)), on(2026, 12, 28));
        assert_eq!(next("day", on(2020, 1, 1)), today());
        assert_eq!(next("3-days", on(2026, 12, 20)), on(2026, 12, 26));
        // A short month does not move the ones after it.
        assert_eq!(next("month", on(2026, 10, 31)), on(2026, 12, 31));
        assert_eq!(next("month", on(2027, 1, 31)), on(2027, 2, 28));
        assert_eq!(next("year", on(2024, 2, 29)), on(2027, 2, 28));
    }

    #[test]
    fn ticking_writes_the_next_above_and_clearing_takes_it_away() {
        let note =
            "# Home\n\n- [ ] Bins due:2026-12-25 every:week #home\n  - [ ] Glass\n- [ ] Post\n";
        let done = ticked(note, 2);
        assert_eq!(
            done,
            "# Home\n\n- [ ] Bins due:2027-01-01 every:week #home\n- [x] Bins due:2026-12-25 every:week #home\n  - [ ] Glass\n- [ ] Post\n"
        );
        assert_eq!(ticked(&done, 3), note);
        // Once the next has been changed or done it is not taken away.
        let changed = done.replacen("Bins", "The bins", 1);
        assert!(ticked(&changed, 3).contains("The bins"));
        // One that does not come round is only ticked.
        assert_eq!(ticked(note, 4), note.replace("[ ] Post", "[x] Post"));
    }

    #[test]
    fn the_next_is_set_in_as_the_last_was() {
        assert_eq!(
            ticked("> 1. [ ] Pay due:2026-12-01 every:month", 0),
            "> 1. [ ] Pay due:2027-01-01 every:month\n> 1. [x] Pay due:2026-12-01 every:month"
        );
        // With no day, it was due when it was done.
        assert_eq!(
            ticked("  - [ ] Stretch every:day", 0),
            "  - [ ] Stretch every:day due:2026-12-26\n  - [x] Stretch every:day"
        );
    }

    #[test]
    fn several_ticked_at_once_each_have_their_next() {
        let note = "- [ ] A due:2026-12-25 every:day\n- [ ] B\n- [ ] C due:2026-12-25 every:day\n";
        let after = note.replace("[ ]", "[x]");
        let (whole, done) = follow(note, &after, today()).unwrap();
        assert_eq!(whole.matches("- [ ]").count(), 2);
        assert_eq!(whole.matches("- [x]").count(), 3);
        assert_eq!(done.len(), 2);
        assert_eq!(follow(&whole, &whole, today()), None);
    }

    #[test]
    fn the_key_ticks_as_a_click_does_and_keeps_the_caret_in_its_words() {
        let note = "One\n- [ ] Bins due:2026-12-25 every:week\n- [ ] Post\n";
        let caret = note.find("Bins").unwrap() + 4;
        let apply = |text: &str, caret: usize| {
            let change = toggle_task(text, caret..caret, &[], today()).unwrap();
            let after = format!(
                "{}{}{}",
                &text[..change.range.start],
                change.with,
                &text[change.range.end..]
            );
            (after, change.select.start)
        };
        let (done, at) = apply(note, caret);
        assert_eq!(done, ticked(note, 1));
        assert!(done[..at].ends_with("- [x] Bins"));
        let (back, at) = apply(&done, at);
        assert_eq!(back, note);
        assert_eq!(at, caret);
    }

    #[test]
    fn how_often_is_given_changed_and_taken_away() {
        let friday = Every::read("friday");
        assert_eq!(
            with("Bins", friday, today()).as_deref(),
            Some("Bins due:2026-12-25 every:friday")
        );
        assert_eq!(
            with("Bins due:2026-12-28 every:week #home", friday, today()).as_deref(),
            Some("Bins due:2026-12-28 every:friday #home")
        );
        assert_eq!(
            with("Bins due:2026-12-28 every:week #home", None, today()).as_deref(),
            Some("Bins due:2026-12-28 #home")
        );
        assert_eq!(with("Bins every:friday", friday, today()), None);
        assert_eq!(with("Bins", None, today()), None);
    }

    #[test]
    fn how_often_is_offered_in_a_todo() {
        assert_eq!(typing("- [ ] Bins every:w"), Some(17));
        assert_eq!(typing("Bins every:w"), None);
        let words = |typed: &str| -> Vec<String> {
            offer(typed).into_iter().map(|(word, _)| word).collect()
        };
        assert_eq!(words("w"), ["weekday", "week", "wednesday"]);
        assert_eq!(offer("").len(), 12);
    }
}

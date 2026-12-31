//! Dates: the week strip, the month calendar, daily note names, and the relative dates in
//! the note list.

use crate::lang;
use std::time::SystemTime;

pub use jiff::Timestamp;
pub use jiff::civil::Date;
use jiff::civil::Weekday;
use jiff::{ToSpan, tz::TimeZone};

/// The folder daily notes live in until the user names another (the plan, sections 3.2
/// and 3.4). The name in force is the setting: see `Settings::daily_folder`.
pub const DAILY_FOLDER: &str = "Daily";

/// A moment in the user's time zone, to the minute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalTime {
    pub date: Date,
    pub hour: i8,
    pub minute: i8,
}

/// Today in the user's time zone.
pub fn today() -> Date {
    jiff::ZonedDateTime::now().date()
}

/// The clock the app reads the date and the time from.
///
/// It is the system's clock, moved by a fixed amount. In ordinary use the amount is
/// nothing. A development run can start the clock at a time of its choosing (`--now`), so
/// that what happens at midnight can be seen without waiting for midnight.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Clock {
    /// Seconds ahead of the system's clock; negative for behind.
    offset: i64,
}

impl Clock {
    /// A clock that reads `start` now and runs on from there. `start` is a local date and
    /// time such as `2026-12-19T23:59:40`. `None` if it cannot be read as one.
    pub fn starting_at(start: &str) -> Option<Clock> {
        let start: jiff::civil::DateTime = start.parse().ok()?;
        let start = start
            .to_zoned_datetime(TimeZone::system())
            .ok()?
            .timestamp();
        let offset = start.as_second() - jiff::Timestamp::now().as_second();
        Some(Clock { offset })
    }

    fn zoned(self) -> jiff::ZonedDateTime {
        let now = jiff::ZonedDateTime::now();
        now.checked_add(self.offset.seconds())
            .unwrap_or_else(|_| jiff::ZonedDateTime::now())
    }

    /// The moment it is now, to the minute.
    pub fn now(self) -> LocalTime {
        let now = self.zoned();
        LocalTime {
            date: now.date(),
            hour: now.hour(),
            minute: now.minute(),
        }
    }

    /// The date it is now.
    pub fn today(self) -> Date {
        self.zoned().date()
    }

    /// The moment it is now as seconds since the start of 1970, as the activity list
    /// keeps a time.
    pub fn seconds(self) -> i64 {
        self.zoned().timestamp().as_second()
    }

    /// The moment it is now to the second, as a pasted image is named for it:
    /// `2026-12-19-143212`.
    pub fn stamp(self) -> String {
        let now = self.zoned();
        format!(
            "{:04}-{:02}-{:02}-{:02}{:02}{:02}",
            now.year(),
            now.month(),
            now.day(),
            now.hour(),
            now.minute(),
            now.second()
        )
    }
}

/// The day `days` after `date`, or before it when `days` is negative. A day that the
/// calendar cannot hold gives `date` back.
pub fn add_days(date: Date, days: i64) -> Date {
    date.checked_add(days.days()).unwrap_or(date)
}

/// A date written out in full, as a daily note is headed: `Saturday 19 December 2026`.
pub fn long_date(date: Date) -> String {
    format!(
        "{} {} {} {}",
        day_name(date),
        date.day(),
        month_name(date),
        date.year()
    )
}

/// A file time in the user's time zone. `None` if the time cannot be represented.
pub fn local(time: SystemTime) -> Option<LocalTime> {
    let zoned = jiff::Timestamp::try_from(time)
        .ok()?
        .to_zoned_datetime(TimeZone::system());
    Some(LocalTime {
        date: zoned.date(),
        hour: zoned.hour(),
        minute: zoned.minute(),
    })
}

/// Monday to Sunday of the week containing `date`.
pub fn week_of(date: Date) -> [Date; 7] {
    let back = i64::from(date.weekday().to_monday_zero_offset());
    let monday = date.checked_sub(back.days()).unwrap_or(date);
    let mut week = [monday; 7];
    for (offset, day) in week.iter_mut().enumerate() {
        *day = monday.checked_add((offset as i64).days()).unwrap_or(monday);
    }
    week
}

/// The first day of the month `date` is in.
pub fn month_of(date: Date) -> Date {
    date.first_of_month()
}

/// The first day of the month `months` after the one `date` is in, or before it when
/// `months` is negative. A month that the calendar cannot hold gives `date`'s own.
pub fn add_months(date: Date, months: i32) -> Date {
    let first = month_of(date);
    first.checked_add(months.months()).unwrap_or(first)
}

/// The weeks, Monday to Sunday, that hold the month `date` is in: four to six of them.
/// The first and the last may begin or end in the months either side.
pub fn month_weeks(date: Date) -> Vec<[Date; 7]> {
    let first = month_of(date);
    let last = date.last_of_month();
    let mut weeks = Vec::with_capacity(6);
    let mut week = week_of(first);
    loop {
        weeks.push(week);
        let next = add_days(week[0], 7);
        // The end of the calendar: a week that cannot be stepped past is the last.
        if week[6] >= last || next == week[0] {
            break;
        }
        week = week_of(next);
    }
    weeks
}

/// Whether two dates are in the same month of the same year.
pub fn same_month(one: Date, other: Date) -> bool {
    one.year() == other.year() && one.month() == other.month()
}

/// A month as the sidebar calendar heads it: `December 2026`.
pub fn month_label(date: Date) -> String {
    format!("{} {}", month_name(date), date.year())
}

/// The group a note edited or made on `day` is in when a list is in order of dates: today,
/// yesterday, the rest of the last seven days, and before that its month.
pub fn group_label(day: Date, today: Date) -> String {
    // Days of the calendar keep the boundaries correct across daylight saving changes.
    match day.until(today).map(|span| span.get_days()) {
        Ok(0) => lang::common::today().to_owned(),
        Ok(1) => lang::common::yesterday().to_owned(),
        Ok(2..=7) => lang::dates::previous_7_days().to_owned(),
        _ => month_label(day),
    }
}

/// The week `date` is in, Monday to Sunday: `21 to 27 December 2026`, with the month and the
/// year of its first day only where they are not those of its last.
pub fn week_label(date: Date) -> String {
    let [first, .., last] = week_of(date);
    let end = format!("{} {}", last.day(), month_label(last));
    if same_month(first, last) {
        lang::dates::days_of_a_month(first.day(), &end)
    } else if first.year() == last.year() {
        lang::dates::days_of_two_months(first.day(), &end, month_name(first))
    } else {
        lang::dates::days_of_two_years(first.day(), &end, month_label(first))
    }
}

/// The week strip's name for a day: MON to SUN.
pub fn short_day_name(date: Date) -> &'static str {
    const NAMES: [&str; 7] = [
        lang::dates::mon(),
        lang::dates::tue(),
        lang::dates::wed(),
        lang::dates::thu(),
        lang::dates::fri(),
        lang::dates::sat(),
        lang::dates::sun(),
    ];
    NAMES[date.weekday().to_monday_zero_offset() as usize]
}

/// The name of the day a date is on: `Friday`.
pub fn day_name(date: Date) -> &'static str {
    weekday_name(date.weekday())
}

/// The name of a day of the week.
pub fn weekday_name(day: Weekday) -> &'static str {
    const NAMES: [&str; 7] = [
        lang::dates::monday(),
        lang::dates::tuesday(),
        lang::dates::wednesday(),
        lang::dates::thursday(),
        lang::dates::friday(),
        lang::dates::saturday(),
        lang::dates::sunday(),
    ];
    NAMES[day.to_monday_zero_offset() as usize]
}

/// The name of the month a date is in: `December`.
pub fn month_name(date: Date) -> &'static str {
    const NAMES: [&str; 12] = [
        lang::dates::january(),
        lang::dates::february(),
        lang::dates::march(),
        lang::dates::april(),
        lang::dates::may(),
        lang::dates::june(),
        lang::dates::july(),
        lang::dates::august(),
        lang::dates::september(),
        lang::dates::october(),
        lang::dates::november(),
        lang::dates::december(),
    ];
    NAMES[(date.month() - 1) as usize]
}

/// The date shown under a note in the list: "Today, 14:32", "Yesterday", "Tuesday",
/// "12 December", or "12 December 2025" for another year.
pub fn relative_label(when: LocalTime, today: Date) -> String {
    let day = relative_day(when.date, today);
    if when.date == today {
        format!("{day}, {:02}:{:02}", when.hour, when.minute)
    } else {
        day
    }
}

/// The same for a day with no time, which is what a daily note is for.
pub fn relative_day(date: Date, today: Date) -> String {
    let days_ago = date
        .until(today)
        .map(|span| span.get_days())
        .unwrap_or(i32::MAX);
    match days_ago {
        0 => lang::common::today().to_string(),
        1 => lang::common::yesterday().to_string(),
        2..=6 => day_name(date).to_string(),
        _ if date.year() == today.year() => format!("{} {}", date.day(), month_name(date)),
        _ => format!("{} {} {}", date.day(), month_name(date), date.year()),
    }
}

/// The date a daily note's file name stands for: `2026-12-19` gives 19 December 2026.
/// The name must be exactly `YYYY-MM-DD`.
pub fn parse_daily_stem(stem: &str) -> Option<Date> {
    let bytes = stem.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let digits = |range: std::ops::Range<usize>| -> Option<i16> {
        let part = &stem[range];
        part.bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| part.parse().ok())
            .flatten()
    };
    let year = digits(0..4)?;
    let month = i8::try_from(digits(5..7)?).ok()?;
    let day = i8::try_from(digits(8..10)?).ok()?;
    Date::new(year, month, day).ok()
}

/// The file name, without its extension, of the daily note for `date`.
pub fn daily_stem(date: Date) -> String {
    format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i16, month: i8, day: i8) -> Date {
        Date::new(year, month, day).unwrap_or(Date::MIN)
    }

    fn at(year: i16, month: i8, day: i8, hour: i8, minute: i8) -> LocalTime {
        LocalTime {
            date: date(year, month, day),
            hour,
            minute,
        }
    }

    #[test]
    fn date_groups_span_the_year_boundary() {
        let today = date(2027, 1, 2);
        for (ago, name) in [
            (0, "Today"),
            (1, "Yesterday"),
            (2, "Previous 7 days"),
            (7, "Previous 7 days"),
            (8, "December 2026"),
        ] {
            assert_eq!(group_label(add_days(today, -ago), today), name);
        }
    }

    #[test]
    fn the_week_runs_monday_to_sunday() {
        // 19 December 2026 is a Saturday, as in the mockup.
        let week = week_of(date(2026, 12, 19));
        assert_eq!(week[0], date(2026, 12, 14));
        assert_eq!(week[5], date(2026, 12, 19));
        assert_eq!(week[6], date(2026, 12, 20));
        let names: Vec<_> = week.iter().map(|day| short_day_name(*day)).collect();
        assert_eq!(names, ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"]);
    }

    #[test]
    fn a_monday_and_a_sunday_are_in_their_own_week() {
        assert_eq!(week_of(date(2026, 12, 14))[0], date(2026, 12, 14));
        assert_eq!(week_of(date(2026, 12, 20))[0], date(2026, 12, 14));
    }

    #[test]
    fn a_week_is_named_by_its_ends() {
        assert_eq!(week_label(date(2026, 12, 25)), "21 to 27 December 2026");
        assert_eq!(
            week_label(date(2026, 12, 1)),
            "30 November to 6 December 2026"
        );
        assert_eq!(
            week_label(date(2027, 1, 1)),
            "28 December 2026 to 3 January 2027"
        );
    }

    #[test]
    fn a_week_can_cross_a_year() {
        let week = week_of(date(2027, 1, 1));
        assert_eq!(week[0], date(2026, 12, 28));
        assert_eq!(week[6], date(2027, 1, 3));
    }

    #[test]
    fn a_month_is_laid_out_in_whole_weeks_from_monday() {
        // December 2026, as the mockup draws it: 30 November to 3 January, five weeks.
        let weeks = month_weeks(date(2026, 12, 19));
        assert_eq!(weeks.len(), 5);
        assert_eq!(weeks[0][0], date(2026, 11, 30));
        assert_eq!(weeks[0][1], date(2026, 12, 1));
        assert_eq!(weeks[4][3], date(2026, 12, 31));
        assert_eq!(weeks[4][6], date(2027, 1, 3));
        for week in &weeks {
            assert_eq!(short_day_name(week[0]), "MON");
            assert_eq!(short_day_name(week[6]), "SUN");
        }
    }

    #[test]
    fn a_month_needs_four_five_or_six_weeks() {
        // February 2027 starts on a Monday and has 28 days.
        let four = month_weeks(date(2027, 2, 10));
        assert_eq!(four.len(), 4);
        assert_eq!(four[0][0], date(2027, 2, 1));
        assert_eq!(four[3][6], date(2027, 2, 28));
        // August 2026 starts on a Saturday and has 31 days.
        let six = month_weeks(date(2026, 8, 1));
        assert_eq!(six.len(), 6);
        assert_eq!(six[0][0], date(2026, 7, 27));
        assert_eq!(six[5][6], date(2026, 9, 6));
        // A month that ends on a Sunday has no week after it.
        let ends_on_sunday = month_weeks(date(2027, 1, 15));
        assert_eq!(ends_on_sunday.len(), 5);
        assert_eq!(ends_on_sunday[4][6], date(2027, 1, 31));
        // The last month the calendar holds still has its weeks.
        assert!(!month_weeks(Date::MAX).is_empty());
    }

    #[test]
    fn months_are_stepped_across_years() {
        assert_eq!(month_of(date(2026, 12, 19)), date(2026, 12, 1));
        assert_eq!(add_months(date(2026, 12, 19), 1), date(2027, 1, 1));
        assert_eq!(add_months(date(2027, 1, 31), -1), date(2026, 12, 1));
        assert_eq!(add_months(date(2026, 12, 19), 0), date(2026, 12, 1));
        assert_eq!(add_months(date(2026, 3, 31), -1), date(2026, 2, 1));
        assert_eq!(add_months(Date::MAX, 1), month_of(Date::MAX));
        assert!(same_month(date(2026, 12, 1), date(2026, 12, 31)));
        assert!(!same_month(date(2026, 12, 1), date(2027, 12, 1)));
        assert!(!same_month(date(2026, 11, 30), date(2026, 12, 1)));
        assert_eq!(month_label(date(2026, 12, 19)), "December 2026");
        assert_eq!(month_label(date(2027, 1, 1)), "January 2027");
    }

    #[test]
    fn relative_dates_read_as_in_the_mockup() {
        let today = date(2026, 12, 19);
        assert_eq!(
            relative_label(at(2026, 12, 19, 14, 32), today),
            "Today, 14:32"
        );
        assert_eq!(
            relative_label(at(2026, 12, 19, 9, 5), today),
            "Today, 09:05"
        );
        assert_eq!(relative_label(at(2026, 12, 18, 23, 59), today), "Yesterday");
        assert_eq!(relative_label(at(2026, 12, 15, 10, 0), today), "Tuesday");
        assert_eq!(relative_label(at(2026, 12, 13, 10, 0), today), "Sunday");
        assert_eq!(
            relative_label(at(2026, 12, 12, 10, 0), today),
            "12 December"
        );
        assert_eq!(
            relative_label(at(2025, 12, 25, 10, 0), today),
            "25 December 2025"
        );
    }

    #[test]
    fn a_time_in_the_future_is_shown_as_a_date() {
        let today = date(2026, 12, 19);
        assert_eq!(relative_label(at(2026, 12, 21, 8, 0), today), "21 December");
    }

    #[test]
    fn daily_note_names_are_strict() {
        assert_eq!(parse_daily_stem("2026-12-19"), Some(date(2026, 12, 19)));
        assert_eq!(parse_daily_stem("2026-02-30"), None);
        assert_eq!(parse_daily_stem("2026-12-19 copy"), None);
        assert_eq!(parse_daily_stem("26-12-19"), None);
        assert_eq!(parse_daily_stem("2026/12/19"), None);
        assert_eq!(parse_daily_stem("+026-12-19"), None);
        assert_eq!(daily_stem(date(2026, 3, 7)), "2026-03-07");
        assert_eq!(
            parse_daily_stem(&daily_stem(date(2026, 3, 7))),
            Some(date(2026, 3, 7))
        );
    }

    #[test]
    fn a_date_is_written_out_in_full() {
        assert_eq!(long_date(date(2026, 12, 19)), "Saturday 19 December 2026");
        assert_eq!(long_date(date(2027, 1, 1)), "Friday 1 January 2027");
    }

    #[test]
    fn days_are_stepped_across_months_and_years() {
        assert_eq!(add_days(date(2026, 12, 31), 1), date(2027, 1, 1));
        assert_eq!(add_days(date(2027, 1, 1), -1), date(2026, 12, 31));
        assert_eq!(add_days(date(2028, 2, 28), 1), date(2028, 2, 29));
        assert_eq!(add_days(date(2026, 12, 19), 0), date(2026, 12, 19));
        assert_eq!(add_days(Date::MAX, 1), Date::MAX);
    }

    #[test]
    fn the_clock_is_the_system_s_unless_it_was_started_elsewhere() {
        assert_eq!(Clock::default().today(), today());
        // Started ten seconds before a midnight, it reads the day before.
        let clock = Clock::starting_at("2026-12-19T23:59:50");
        assert_eq!(clock.map(Clock::today), Some(date(2026, 12, 19)));
        let now = clock.map(Clock::now);
        assert_eq!(now.map(|now| (now.hour, now.minute)), Some((23, 59)));
        // A pasted image is named for the moment, to the second.
        let stamp = clock.map(Clock::stamp).unwrap_or_default();
        assert!(stamp.starts_with("2026-12-19-2359"), "{stamp}");
        assert_eq!(stamp.len(), "2026-12-19-235950".len());
        assert_eq!(Clock::starting_at("tomorrow"), None);
        assert_eq!(Clock::starting_at("2026-02-30T10:00:00"), None);
    }

    #[test]
    fn a_file_time_converts_to_local_time() {
        assert!(local(SystemTime::now()).is_some());
        assert_eq!(local(SystemTime::now()).map(|now| now.date), Some(today()));
    }
}

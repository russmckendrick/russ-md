//! Dates: the week strip, daily note names, and the relative dates in the note list.

use std::time::SystemTime;

pub use jiff::civil::Date;
use jiff::{ToSpan, tz::TimeZone};

/// The folder daily notes live in (the plan, section 3.4).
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

/// The week strip's name for a day: MON to SUN.
pub fn short_day_name(date: Date) -> &'static str {
    const NAMES: [&str; 7] = ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"];
    NAMES[date.weekday().to_monday_zero_offset() as usize]
}

fn day_name(date: Date) -> &'static str {
    const NAMES: [&str; 7] = [
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
        "Sunday",
    ];
    NAMES[date.weekday().to_monday_zero_offset() as usize]
}

fn month_name(date: Date) -> &'static str {
    const NAMES: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    NAMES[(date.month() - 1) as usize]
}

/// The date shown under a note in the list: "Today, 14:32", "Yesterday", "Tuesday",
/// "12 December", or "12 December 2025" for another year.
pub fn relative_label(when: LocalTime, today: Date) -> String {
    let days_ago = when
        .date
        .until(today)
        .map(|span| span.get_days())
        .unwrap_or(i32::MAX);
    match days_ago {
        0 => format!("Today, {:02}:{:02}", when.hour, when.minute),
        1 => "Yesterday".to_string(),
        2..=6 => day_name(when.date).to_string(),
        _ if when.date.year() == today.year() => {
            format!("{} {}", when.date.day(), month_name(when.date))
        }
        _ => format!(
            "{} {} {}",
            when.date.day(),
            month_name(when.date),
            when.date.year()
        ),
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
    fn a_week_can_cross_a_year() {
        let week = week_of(date(2027, 1, 1));
        assert_eq!(week[0], date(2026, 12, 28));
        assert_eq!(week[6], date(2027, 1, 3));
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
    fn a_file_time_converts_to_local_time() {
        assert!(local(SystemTime::now()).is_some());
        assert_eq!(local(SystemTime::now()).map(|now| now.date), Some(today()));
    }
}

//! Draws the calendar of the daily notes and that of Todo (the design document, section
//! 7.24): a week with a row to a day and everything on it written out, or a month of days
//! with as much on each as there is room for.

use std::ops::Range;

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span as Text};
use russmd_core::calendar::lines_each;
use russmd_core::dates::{self, Date};
use russmd_core::lang;
use russmd_core::settings::TodoView;
use russmd_core::todo_scope::TodoScope;
use unicode_width::UnicodeWidthStr;

use super::{AIRY, cut_spans, cut_to, inside, lanes, put, row, thumb, wrapped};
use crate::look::Look;
use crate::notes::clean;
use crate::tui::app::{App, At, Do, OnDay, Page, Spot, Under, Which};

/// How wide the name of a day is, at the left of what is on it, and the room after that.
const DAY: usize = 14;
/// How wide what is on a day is before the title of a todo's note is at its right.
const WITH_NOTE: usize = 48;
/// How wide the card is that a todo is dragged as.
const HELD: usize = 32;
/// The rows of a day of a month, with its number: the fewest, and the most that help. The
/// days of Todo have what is on them again underneath.
const LEAST: usize = 3;
const MOST: usize = 12;
const MOST_TODOS: usize = 6;
/// How wide a day of a month is before what is on it is set in, before "Today" is beside its
/// number, before a todo has its box, and before an entry has its time.
const SET_IN: usize = 8;
const WITH_TODAY: usize = 9;
const WITH_BOX: usize = 12;
const WITH_TIME: usize = 18;

/// The page as it is put together, longer than the window if it has to be.
#[derive(Default)]
struct Sheet {
    lines: Vec<Line<'static>>,
    /// What is behind some cells of it, in the order that it is laid on.
    tints: Vec<(Range<usize>, Range<usize>, Style)>,
    /// What can be clicked, by its rows and its cells, the top one last.
    spots: Vec<(Range<usize>, Range<usize>, Spot)>,
}

impl Sheet {
    fn blank(&mut self) {
        self.lines.push(Line::default());
    }

    fn rows_of(&self, at: At) -> Option<Range<usize>> {
        let mut spots = self.spots.iter();
        let found = spots.find(|(.., on)| *on == Spot::On(at));
        found.map(|(rows, ..)| rows.clone())
    }

    /// The rows and the cells that are tinted while the keys are at `at`, and the cell for
    /// the bar if there is one to spare. A day of a week is marked by its name, since what is
    /// on it is a place of its own.
    fn marked(&self, at: At, by_week: bool) -> Option<(Range<usize>, Range<usize>, Option<usize>)> {
        let mut spots = self.spots.iter();
        let (rows, cells, _) = spots.find(|(.., on)| *on == Spot::On(at))?;
        Some(match at {
            At::Day(_) if by_week => (rows.start..rows.start + 1, 0..DAY - 1, Some(0)),
            At::Day(_) => (rows.clone(), cells.clone(), Some(cells.start)),
            At::Entry(..) | At::More(_) if !by_week => {
                let bar = (cells.len() >= SET_IN).then_some(cells.start);
                (rows.clone(), cells.clone(), bar)
            }
            _ => {
                let bar = cells.start - 1;
                (rows.clone(), bar..cells.end, Some(bar))
            }
        })
    }
}

pub(super) fn calendar(app: &mut App, frame: &mut Frame<'_>, column: Rect, look: &Look) {
    let Some(page) = app.calendar_page() else {
        return;
    };
    head(app, frame, column, &page, look);
    let airy = column.height >= AIRY;
    let line = inside(row(column, 2));
    let from = if airy { 4 } else { 2 };
    let area = Rect {
        x: column.x + 2,
        y: column.y + from,
        width: column.width.saturating_sub(4),
        height: column.height.saturating_sub(from),
    };
    let height = usize::from(area.height);
    app.note_height = height;
    let width = usize::from(area.width);
    let mut sheet = Sheet::default();
    if page.span.by_week {
        for day in page.span.weeks().into_iter().flatten() {
            week_day(&mut sheet, app, &page, day, width, look);
        }
    } else {
        month(&mut sheet, app, &page, width, height, look);
    }
    under(&mut sheet, app, &page, width, look);
    // Said once it is known how much there is room for.
    if airy {
        let said = clean(&app.said_of_calendar(&page));
        if page.kind == Which::Todos {
            lanes::said_and_scope(app, frame, row(column, 2), &said, look);
        } else {
            let said = cut_to(&said, usize::from(line.width));
            put(frame, line, Line::styled(said, look.muted));
        }
    }

    let at = app.at_on(&page);
    let keyboard = app.calendar_has_keys().is_some();
    let rows = sheet.lines.len();
    let calendar = app.calendars.of(page.kind);
    let most = rows.saturating_sub(height);
    if let Some(chosen) = sheet.rows_of(at).filter(|_| !calendar.loose) {
        // All of it, and its beginning if there is not the room for that.
        let least = (chosen.end + 1).saturating_sub(height).min(chosen.start);
        calendar.top = calendar.top.clamp(least, chosen.start);
        // What is over the first of them is worth more than a row that is cut off.
        if chosen.end < height {
            calendar.top = 0;
        }
    }
    calendar.top = calendar.top.min(most);
    let top = calendar.top;

    let shown = |rows: &Range<usize>| rows.start.max(top)..rows.end.min(top + height);
    let place = |at: usize, cells: &Range<usize>| Rect {
        x: area.x + u16::try_from(cells.start).unwrap_or(area.width),
        width: u16::try_from(cells.len()).unwrap_or(0),
        ..row(area, at - top)
    };
    for (rows, cells, tint) in &sheet.tints {
        for at in shown(rows) {
            frame.buffer_mut().set_style(place(at, cells), *tint);
        }
    }
    for (at, line) in sheet.lines.iter().enumerate().skip(top).take(height) {
        put(frame, row(area, at - top), line.clone());
    }
    // Where the keys are, over everything else. A todo that is dragged has the day under it
    // marked instead, and the place that it is from is only what is left of it.
    let held = app.held_on_calendar(&page);
    if let Some((from, ..)) = &held {
        let mut spots = sheet.spots.iter();
        if let Some((rows, cells, _)) = spots.find(|(.., on)| *on == Spot::On(*from)) {
            for at in shown(rows) {
                frame.buffer_mut().set_style(place(at, cells), look.muted);
            }
        }
    }
    let over = app.calendars.over;
    let at = held.is_none().then_some(at);
    for (at, keyboard) in [(at, keyboard), (over, false)] {
        let Some((rows, cells, bar)) = at.and_then(|at| sheet.marked(at, page.span.by_week)) else {
            continue;
        };
        for at in shown(&rows) {
            frame.buffer_mut().set_style(place(at, &cells), look.chosen);
            if keyboard && let Some(bar) = bar.filter(|_| at == rows.start) {
                put(
                    frame,
                    place(at, &(bar..bar + 1)),
                    Line::styled("▌", look.strong),
                );
            }
        }
    }
    for (rows, cells, spot) in sheet.spots {
        for at in shown(&rows) {
            app.drew(place(at, &cells), spot.clone());
        }
    }
    thumb(
        frame,
        Rect {
            width: area.width + 2,
            ..area
        },
        top,
        rows,
        look,
    );
    if let Some((_, card, mut grip)) = held {
        // It hangs under the pointer, so that the day it is over has its number.
        (grip.at.y, grip.into.1) = (grip.at.y + 1, 0);
        let lines = lanes::written(&card, HELD.saturating_sub(1), app.today, look);
        lanes::held(frame, (area, HELD), lines, grip, look);
    }
}

/// The month or the week by its name, and at the right the way to others and which of the
/// two it is, if there is room.
fn head(app: &mut App, frame: &mut Frame<'_>, column: Rect, page: &Page, look: &Look) {
    let line = inside(row(column, 0));
    let mut name = page.span.name();
    // With no line for it, what is shown is said here if it is not everything.
    if page.kind == Which::Todos && column.height < AIRY && app.todo_scope() != TodoScope::All {
        name = format!("{name} · {}", clean(&app.todo_scope_name()));
    }
    let (used, width) = (name.width(), usize::from(line.width));
    put(frame, line, Line::styled(cut_to(&name, width), look.strong));
    let by = |week| match page.kind {
        Which::Days => Do::DaysByWeek(week),
        Which::Todos => Do::TodosByWeek(week),
    };
    let one = |week| {
        if page.span.by_week == week {
            look.chosen
        } else {
            look.muted
        }
    };
    let mut buttons = vec![
        (" ‹ ", look.secondary, Some(Do::StepCalendar(-1))),
        (lang::common::today(), look.secondary, Some(Do::CalendarNow)),
        (" › ", look.secondary, Some(Do::StepCalendar(1))),
        ("  ", look.muted, None),
        (lang::calendar::month(), one(false), Some(by(false))),
        ("  ", look.muted, None),
        (lang::calendar::week(), one(true), Some(by(true))),
    ];
    let wide = |buttons: &[(&str, Style, Option<Do>)]| -> usize {
        buttons.iter().map(|(text, ..)| text.width()).sum()
    };
    if page.kind == Which::Todos {
        let mut views = vec![("    ", look.muted, None)];
        views.extend(lanes::views(TodoView::Calendar, look));
        // Without the room for these, `D` still goes from one to the next.
        if used + wide(&buttons) + wide(&views) + 2 <= width {
            buttons.extend(views);
        }
    }
    if used + wide(&buttons) + 2 <= width {
        lanes::buttons_at_end(app, frame, line, buttons);
    }
}

/// The number of a day and its name, at the left of what is on it.
fn name_of_day(app: &App, day: Date, look: &Look) -> Line<'static> {
    let (number, name) = if day == app.today {
        (look.strong.patch(look.accent), lang::common::today())
    } else {
        (look.strong, dates::day_name(day))
    };
    Line::from(vec![
        Text::styled(format!(" {:>2} ", day.day()), number),
        Text::styled(name, look.strong),
    ])
}

/// How the words of something on a day are drawn.
fn style_of(entry: &OnDay, look: &Look) -> Style {
    match entry {
        entry if entry.done == Some(true) => look.done,
        entry if entry.again => look.muted,
        entry if entry.late => look.overdue,
        _ => Style::new(),
    }
}

/// Something on a day with all of its words, in lines of `width` cells, and the title of its
/// note at the right if it has one and there is room.
fn written_out(entry: &OnDay, width: usize, look: &Look) -> Vec<Line<'static>> {
    let mut before = Vec::new();
    match entry.done {
        _ if entry.again => before.push(Text::styled("↻ ", look.muted)),
        Some(true) => before.push(Text::styled("☑ ", look.ticked)),
        Some(false) => before.push(Text::styled("☐ ", look.muted)),
        None => {}
    }
    if let Some(time) = &entry.time {
        before.push(Text::styled(format!("{time}  "), look.muted));
    }
    let set_in = before.iter().map(Text::width).sum::<usize>();
    let from = clean(&entry.from);
    let beside = if from.is_empty() || width < WITH_NOTE {
        0
    } else {
        from.width().min(width * 28 / 100)
    };
    let room = width.saturating_sub(set_in + if beside > 0 { beside + 2 } else { 0 });
    let words = wrapped(&[(clean(&entry.text), style_of(entry, look))], room);
    let mut lines: Vec<Line<'static>> = Vec::new();
    for (nth, words) in words.into_iter().enumerate() {
        let mut spans = if nth == 0 {
            std::mem::take(&mut before)
        } else {
            vec![Text::raw(" ".repeat(set_in))]
        };
        let used = words.width();
        spans.extend(words.spans);
        if nth == 0 && beside > 0 {
            spans.push(Text::raw(
                " ".repeat(width.saturating_sub(set_in + used + beside)),
            ));
            spans.push(Text::styled(cut_to(&from, beside), look.muted));
        }
        lines.push(Line::from(spans));
    }
    // An entry can be its time and nothing else.
    if lines.is_empty() {
        lines.push(Line::from(before));
    }
    lines
}

/// Puts what is on a day at the right of its name, each with what a click on it is.
fn put_on_day(
    sheet: &mut Sheet,
    name: Line<'static>,
    on: Vec<(At, Vec<Line<'static>>)>,
    width: usize,
) {
    let mut name = Some(name);
    let mut lead = || {
        let name = name.take().unwrap_or_default();
        let room = DAY.saturating_sub(name.width());
        let mut spans = cut_spans(name.spans, DAY).spans;
        spans.push(Text::raw(" ".repeat(room)));
        spans
    };
    if on.is_empty() {
        sheet.lines.push(Line::from(lead()));
        return;
    }
    for (at, lines) in on {
        let from = sheet.lines.len();
        for line in lines {
            let mut spans = lead();
            spans.extend(line.spans);
            sheet.lines.push(Line::from(spans));
        }
        let rows = from..sheet.lines.len();
        sheet.spots.push((rows, DAY..width, Spot::On(at)));
    }
}

/// A day of a week: as many lines as what is on it needs, and a line under them.
fn week_day(sheet: &mut Sheet, app: &App, page: &Page, day: Date, width: usize, look: &Look) {
    let from = sheet.lines.len();
    let first = sheet.spots.len();
    let room = width.saturating_sub(DAY);
    let on = page.on(day).iter().enumerate();
    let on = on.map(|(nth, entry)| (At::Entry(day, nth), written_out(entry, room, look)));
    put_on_day(sheet, name_of_day(app, day, look), on.collect(), width);
    let rows = from..sheet.lines.len();
    // Under what is on it, so that a click beside that is on the day. The keys are at its
    // name, which is its first line.
    let day_spot = (rows.clone(), 0..width, Spot::On(At::Day(day)));
    sheet.spots.insert(first, day_spot);
    if day == app.today {
        sheet.tints.push((rows, 0..width, look.today));
    }
    sheet.lines.push(Line::styled("─".repeat(width), look.rule));
}

/// The weeks of a month under the names of their days, in cells of one width.
fn month(sheet: &mut Sheet, app: &mut App, page: &Page, width: usize, height: usize, look: &Look) {
    let weeks = page.span.weeks();
    // What is over goes to the first of them, a cell each.
    let room = width.saturating_sub(6);
    let wide_of = |column: usize| room / 7 + usize::from(column < room % 7);
    let most = match page.kind {
        Which::Days => MOST,
        Which::Todos => MOST_TODOS,
    };
    let rows = (height.saturating_sub(weeks.len()) / weeks.len().max(1)).clamp(LEAST, most);
    app.calendars.room = rows - 1;
    let gap = || Text::styled("│", look.rule);

    let mut names = Vec::new();
    for (column, day) in weeks.first().into_iter().flatten().enumerate() {
        // A cell more than the day has, which is where the line beside it is.
        let wide = wide_of(column);
        let name = cut_to(dates::short_day_name(*day), wide.saturating_sub(1));
        names.push(Text::styled(format!(" {name:<wide$}"), look.label));
    }
    sheet.lines.push(Line::from(names));
    for (nth, week) in weeks.iter().enumerate() {
        if nth > 0 {
            let line: Vec<String> = (0..7).map(|at| "─".repeat(wide_of(at))).collect();
            let line = line.join("┼");
            sheet.lines.push(Line::styled(line, look.rule));
        }
        let from = sheet.lines.len();
        let mut lines = vec![Vec::new(); rows];
        let mut begin = 0;
        for (column, day) in week.iter().enumerate() {
            let wide = wide_of(column);
            let cells = begin..begin + wide;
            begin = cells.end + 1;
            let all = from..from + rows;
            if *day == app.today {
                sheet.tints.push((all.clone(), cells.clone(), look.today));
            } else if look.toned && (column >= 5 || !page.span.is_of(*day)) {
                let tint = Style {
                    fg: None,
                    ..look.list
                };
                sheet.tints.push((all.clone(), cells.clone(), tint));
            }
            sheet
                .spots
                .push((all, cells.clone(), Spot::On(At::Day(*day))));
            let day = month_day(sheet, app, page, *day, (from, &cells), look);
            for (at, line) in lines.iter_mut().enumerate() {
                let drawn = day.get(at).cloned().unwrap_or_default();
                let room = wide.saturating_sub(drawn.width());
                line.extend(drawn.spans);
                line.push(Text::raw(" ".repeat(room)));
                line.extend((column < 6).then(gap));
            }
        }
        sheet.lines.extend(lines.into_iter().map(Line::from));
    }
}

/// The lines of a day of a month: its number, and as much of what is on it as there is room
/// for. `place` is the line that it begins on and the cells it has.
fn month_day(
    sheet: &mut Sheet,
    app: &App,
    page: &Page,
    day: Date,
    (from, cells): (usize, &Range<usize>),
    look: &Look,
) -> Vec<Line<'static>> {
    let (wide, room) = (cells.len(), app.calendars.room);
    let outside = !page.span.is_of(day);
    let number = match day {
        day if day == app.today => look.strong.patch(look.accent),
        _ if outside => look.muted,
        _ => look.strong,
    };
    let mut head = vec![Text::styled(format!(" {}", day.day()), number)];
    if day == app.today && wide >= WITH_TODAY {
        head.push(Text::styled(
            format!(" {}", lang::common::today()),
            look.secondary,
        ));
    }
    let mut lines = vec![cut_spans(head, wide)];
    let on = page.on(day);
    let (shown, more) = page.fitting(day, room);
    let tall = lines_each(on.len(), room);
    let set_in = if wide >= SET_IN { " " } else { "" };
    for (nth, entry) in on.iter().take(shown).enumerate() {
        let mut before = String::from(set_in);
        match entry.done {
            _ if entry.again => before.push_str("↻ "),
            Some(true) if wide >= WITH_BOX => before.push_str("☑ "),
            Some(false) if wide >= WITH_BOX => before.push_str("☐ "),
            _ => {}
        }
        let time = entry.time.as_deref();
        let (time, text) = match time {
            Some(time) if entry.text.is_empty() => (None, time),
            Some(time) if wide >= WITH_TIME => (Some(time), entry.text.as_str()),
            _ => (None, entry.text.as_str()),
        };
        let style = match style_of(entry, look) {
            style if style == Style::new() && outside => look.secondary,
            style => style,
        };
        let mut pieces = Vec::new();
        pieces.extend(time.map(|time| Text::styled(format!("{time} "), look.muted)));
        let lead = before.width() + pieces.iter().map(Text::width).sum::<usize>();
        let room = wide.saturating_sub(lead);
        let mut words = wrapped(&[(clean(text), style)], room);
        if words.len() > tall {
            // The last has as much of the rest as fits, and not only its whole words.
            let rest = words.split_off(tall - 1);
            let rest: Vec<String> = rest.iter().map(Line::to_string).collect();
            words.push(Line::from(Text::styled(
                cut_to(&rest.join(" "), room),
                style,
            )));
        }
        let begin = from + lines.len();
        for (nth, words) in words.into_iter().enumerate() {
            let mut spans = Vec::new();
            if nth == 0 {
                spans.push(Text::styled(before.clone(), look.muted));
                spans.append(&mut pieces);
            } else {
                spans.push(Text::raw(" ".repeat(lead)));
            }
            spans.extend(words.spans);
            lines.push(Line::from(spans));
        }
        let rows = begin..from + lines.len();
        let spot = Spot::On(At::Entry(day, nth));
        sheet.spots.push((rows, cells.clone(), spot));
    }
    if more > 0 {
        let at = from + lines.len();
        let words = cut_to(
            &lang::calendar::more(more),
            wide.saturating_sub(set_in.len()),
        );
        lines.push(Line::from(Text::styled(
            format!("{set_in}{words}"),
            look.muted,
        )));
        let spot = Spot::On(At::More(day));
        sheet.spots.push((at..at + 1, cells.clone(), spot));
    }
    lines
}

/// What is under the days of Todo: in a month those that are due again, with room for all of
/// each, and then the ones with no day.
fn under(sheet: &mut Sheet, app: &App, page: &Page, width: usize, look: &Look) {
    let heading = |sheet: &mut Sheet, name: String| {
        sheet.blank();
        sheet
            .lines
            .push(Line::styled(format!(" {name}"), look.strong));
        sheet.blank();
    };
    let mut on: Vec<(At, Vec<Line<'static>>)> = Vec::new();
    let mut before = None;
    let room = width.saturating_sub(DAY);
    let mut has_due = false;
    let mut undated = Vec::new();
    for (nth, listed) in page.under.iter().enumerate() {
        let at = At::Under(nth);
        match listed {
            Under::Due(day, number) => {
                if !std::mem::replace(&mut has_due, true) {
                    heading(sheet, lang::calendar::scheduled().to_owned());
                }
                if let Some(was) = before.replace(*day).filter(|was| was != day) {
                    put_on_day(
                        sheet,
                        name_of_day(app, was, look),
                        std::mem::take(&mut on),
                        width,
                    );
                }
                if let Some(entry) = page.on(*day).get(*number) {
                    on.push((at, written_out(entry, room, look)));
                }
            }
            Under::Undated(entry) => undated.push((at, written_out(entry, width - 1, look))),
            Under::More => {
                let said = if page.whole {
                    lang::calendar::show_less().to_owned()
                } else {
                    let shown = undated.len();
                    lang::calendar::show_more(page.undated.saturating_sub(shown))
                };
                undated.push((at, vec![Line::from(Text::styled(said, look.muted))]));
            }
        }
    }
    if let Some(day) = before {
        put_on_day(sheet, name_of_day(app, day, look), on, width);
    }
    if undated.is_empty() {
        return;
    }
    heading(sheet, lang::calendar::unscheduled(page.undated));
    for (at, lines) in undated {
        let from = sheet.lines.len();
        for line in lines {
            let mut spans = vec![Text::raw(" ")];
            spans.extend(line.spans);
            sheet.lines.push(Line::from(spans));
        }
        let rows = from..sheet.lines.len();
        sheet.spots.push((rows, 1..width, Spot::On(at)));
    }
}

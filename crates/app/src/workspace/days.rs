//! The daily notes as a calendar (the plan, section 3.2; the design document, section
//! 7.12.1): a month or a week of days on the sheet, each with what was written in its note.
//!
//! It is the Todo calendar's sister, and has its title row, its weekday names and its day
//! numbers from there. What a day says comes from the index of the notes' text that the
//! window keeps, so the page reads nothing from the disk, and it writes nothing. A click on
//! a day goes to its note, or to the offer to start one, and one on an entry to that entry.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, Role, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Window,
    div, point, prelude::FluentBuilder, px,
};
use russmd_core::dates::{self, Date};
use russmd_core::{day, emoji, lang};

use super::finding::Jump;
use super::todos::month::{SpanSteps, day_letters, day_number, fitting, span_title};
use super::{Selection, SheetState, Workspace, icon};
use crate::actions::{
    BackToDays, CloseFind, CloseNoteInfo, NextDays, NextTodoMonth, PreviousDays, PreviousTodoMonth,
    SetDaysByWeek, SetDaysInAllNotes, SetTodosByWeek, ShowDay, ShowDayEntry, ShowDays,
    ShowTheseDays, ShowThisTodoMonth,
};
use crate::assets::Icon;
use crate::menus::{self, Entry};
use crate::session::Session;
use crate::theme::Palette;
use crate::tip;

/// The least height of a day, and the most: past it a month is no easier to read.
const LEAST: f32 = 76.;
const MOST: f32 = 190.;
/// The height of a line on a day, with the space under it.
const ROW: f32 = 19.;
/// The day's number and the space above and below what is on it.
const AROUND: f32 = 34.;
/// What is above and below the weeks: the header, the month's name and the weekday names.
const REST: f32 = 172.;
/// The least width of the page at which "Today" is beside the day's number, and at which the
/// time of an entry is beside what it says. With less, the time would leave a word or two of
/// the entry, which is what the month is read for.
const WITH_TODAY: f32 = 700.;
const WITH_TIMES: f32 = 1000.;
/// The most lines that an entry of a month takes, where the day has room to spare.
const TALLEST: usize = 3;

/// The page's part of the window.
#[derive(Default)]
pub(super) struct Days {
    /// A day in the month or the week on show, or `None` for the one with today in it.
    shown: Option<Date>,
    /// The day that was opened from the page, which goes back to the month or the week it was
    /// opened from. That is not always the day's own: a month has days of the ones either side.
    opened: Option<Date>,
    /// How far down the page is, for when it is gone back to.
    scroll: ScrollHandle,
    /// What each day that has been drawn says, until the notes are read again.
    read: RefCell<HashMap<Date, Option<Rc<Written>>>>,
}

impl Days {
    /// The notes have been read again.
    pub(super) fn are_stale(&self) {
        self.read.borrow_mut().clear();
    }
}

/// What a day's note says.
struct Written {
    note: PathBuf,
    lines: Vec<Line>,
}

/// One line on a day.
struct Line {
    /// Where it is in the note, counted from 1.
    line: usize,
    time: Option<SharedString>,
    text: SharedString,
    /// Whether it is done, if it is a todo.
    todo: Option<bool>,
}

impl Line {
    fn said(&self) -> String {
        match (&self.time, self.todo) {
            (Some(time), _) if self.text.is_empty() => time.to_string(),
            (Some(time), _) => format!("{time} {}", self.text),
            (None, Some(true)) => lang::calendar::done(&self.text),
            (None, Some(false)) => lang::calendar::to_do(&self.text),
            (None, None) => self.text.to_string(),
        }
    }
}

/// How the lines are drawn.
#[derive(Clone, Copy)]
struct Look {
    /// How many there is room for.
    room: usize,
    /// How many lines of text each may have, or `None` in a week, where each is whole.
    tall: Option<usize>,
    timed: bool,
    named: bool,
    outside: bool,
}

impl Workspace {
    // ----- Going there -----------------------------------------------------------------

    pub(super) fn show_days(&mut self, _: &ShowDays, window: &mut Window, cx: &mut Context<Self>) {
        self.show_days_page(window, cx);
    }

    /// Whether the sheet shows a day, with a note or without, that `esc` leaves.
    pub(super) fn shows_a_day(&self) -> bool {
        !self.alone
            && matches!(self.sheet, SheetState::Note | SheetState::EmptyDay(_))
            && self.day_on_show().is_some()
    }

    /// `esc` on a day. What is open over the note goes first, one thing at a time.
    pub(super) fn back_to_days(
        &mut self,
        _: &BackToDays,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.info_is_open() {
            self.close_note_info(&CloseNoteInfo, window, cx);
        } else if self.find.is_some() {
            self.close_find(&CloseFind, window, cx);
        } else {
            self.show_days_page(window, cx);
        }
    }

    /// The calendar of the daily notes on the sheet, with the days in the list. It begins at
    /// the day that was on the sheet. From a day that was opened on the page, it is as it was
    /// left.
    pub fn show_days_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let today = self.date_now(cx);
        let day = self.day_on_show();
        if matches!(self.sheet, SheetState::Days) && day.is_none() {
            return;
        }
        if self.open.is_some() {
            self.return_note.clone_from(&self.open);
        }
        self.choose(Selection::Today, window, cx);
        self.day = None;
        self.going_to = None;
        if self.open.is_some() {
            self.close_note(window, cx);
        }
        let by_week = Session::global(cx).settings.days_by_week;
        let opened = self.days.opened.take();
        let as_left = day.filter(|day| opened == Some(*day)).is_some_and(|day| {
            let (_, weeks, _) = self.weeks_of_days(cx);
            weeks.iter().flatten().any(|shown| *shown == day)
        });
        if !as_left {
            self.days.shown = opens_at(day, today, by_week);
            self.days.scroll.set_offset(point(px(0.), px(0.)));
        }
        self.sheet = SheetState::Days;
        // The keyboard was in the note that has gone.
        if !self.columns.sidebar.is_focused(window) && !self.columns.list.is_focused(window) {
            self.focus.focus(window, cx);
        }
        cx.notify();
    }

    /// A day is being gone to, perhaps from the page, which `esc` then goes back to.
    pub(super) fn leave_days_for(&mut self, day: Date) {
        if matches!(self.sheet, SheetState::Days) {
            self.days.opened = Some(day);
        }
    }

    /// A click on an entry, or on a todo: its note, at the line it is on.
    pub(super) fn show_day_entry(
        &mut self,
        action: &ShowDayEntry,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let jump = Jump::Line {
            line: action.line,
            column: 0..0,
        };
        if let Some(day) = self.daily_date(&action.note) {
            self.leave_days_for(day);
        }
        self.go_to_note(action.note.clone(), Some(jump), window, cx);
    }

    /// Goes `by` months on, or weeks when it is a week that is on show.
    fn step_days(&mut self, by: i32, cx: &mut Context<Self>) {
        let day = self.days.shown.unwrap_or(self.today);
        self.days.shown = Some(if Session::global(cx).settings.days_by_week {
            dates::add_days(day, i64::from(by) * 7)
        } else {
            dates::add_months(day, by)
        });
        cx.notify();
    }

    pub(super) fn previous_days(
        &mut self,
        _: &PreviousDays,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_days(-1, cx);
    }

    pub(super) fn next_days(&mut self, _: &NextDays, _: &mut Window, cx: &mut Context<Self>) {
        self.step_days(1, cx);
    }

    pub(super) fn show_these_days(
        &mut self,
        _: &ShowTheseDays,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.days.shown = None;
        cx.notify();
    }

    // ----- What the days say -----------------------------------------------------------

    /// What was written on `date`: the entries of its note and then its todos. `None` when
    /// there is no note, or nothing in it.
    fn written_on(&self, date: Date) -> Option<Rc<Written>> {
        if let Some(read) = self.days.read.borrow().get(&date) {
            return read.clone();
        }
        let written = self.read_day(date).map(Rc::new);
        self.days.read.borrow_mut().insert(date, written.clone());
        written
    }

    fn read_day(&self, date: Date) -> Option<Written> {
        let note = self.library.daily_note(date).filter(|note| !note.blank)?;
        let plain = |text: &str| SharedString::from(emoji::shown(text).into_owned());
        let mut lines: Vec<Line> = match self.index.text(&note.rel) {
            Some(text) => day::entries(text)
                .into_iter()
                .map(|entry| Line {
                    line: entry.line,
                    time: entry.time.map(SharedString::from),
                    text: plain(&entry.text),
                    todo: None,
                })
                .collect(),
            // Its text has not been read, or is still in the cloud: what the list has of it.
            None => Vec::new(),
        };
        let group = self.todos.groups.iter().find(|group| group.rel == note.rel);
        lines.extend(
            group
                .into_iter()
                .flat_map(|group| &group.items)
                .map(|item| {
                    let said = if item.shown.is_empty() {
                        &item.text
                    } else {
                        &item.shown
                    };
                    Line {
                        line: item.line,
                        time: None,
                        text: plain(said),
                        todo: Some(item.done),
                    }
                }),
        );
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

    /// The weeks on show, and whether it is one of them and not a month.
    fn weeks_of_days(&self, cx: &gpui_kit::App) -> (Date, Vec<[Date; 7]>, bool) {
        let by_week = Session::global(cx).settings.days_by_week;
        let shown = self.days.shown.unwrap_or(self.today);
        let weeks = if by_week {
            vec![dates::week_of(shown)]
        } else {
            dates::month_weeks(shown)
        };
        (shown, weeks, by_week)
    }

    /// How many of the days on show have something written on them, for the header.
    pub(super) fn days_summary(&self, cx: &gpui_kit::App) -> String {
        let (shown, weeks, by_week) = self.weeks_of_days(cx);
        let written = weeks
            .iter()
            .flatten()
            .filter(|day| by_week || dates::same_month(**day, shown))
            .filter(|day| self.daily.contains(day))
            .count();
        match written {
            0 => lang::calendar::nothing_written().to_owned(),
            1 => lang::calendar::written_in_on_1_day().to_owned(),
            days => lang::calendar::written_in_on_days(days),
        }
    }

    // ----- Drawing ---------------------------------------------------------------------

    /// The way to other weeks or months, for the header, while a calendar is on the sheet: this
    /// one or the Todo page's.
    pub(super) fn calendar_steps(&self, cx: &gpui_kit::App) -> Option<SpanSteps> {
        let settings = &Session::global(cx).settings;
        match self.sheet {
            SheetState::Days => Some(SpanSteps {
                by_week: settings.days_by_week,
                by: |on| Box::new(SetDaysByWeek { on }),
                now: Box::new(ShowTheseDays),
                back: Box::new(PreviousDays),
                on: Box::new(NextDays),
            }),
            SheetState::Todo if settings.todos_as_calendar => Some(SpanSteps {
                by_week: settings.todos_by_week,
                by: |on| Box::new(SetTodosByWeek { on }),
                now: Box::new(ShowThisTodoMonth),
                back: Box::new(PreviousTodoMonth),
                on: Box::new(NextTodoMonth),
            }),
            _ => None,
        }
    }

    /// The chevron at the end of the Today row, a button of its own: on to the calendar.
    pub(super) fn days_chevron(&self, palette: &Palette) -> impl IntoElement + use<> {
        let hover = palette.hover;
        div()
            .id("days-chevron")
            .role(Role::Button)
            .aria_label(lang::calendar::show_daily_calendar())
            .ml_auto()
            // Its 20 points take no more of the row than the 10 of the chevron.
            .mr(px(-5.))
            .my(px(-2.))
            .size(px(20.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(5.))
            .hover(move |style| style.bg(hover))
            .child(icon(Icon::ChevronRight, 10., palette.muted))
            .tooltip(tip::plain(lang::calendar::show_daily_calendar()))
            .on_click(|_, window, cx| {
                cx.stop_propagation();
                window.dispatch_action(Box::new(ShowDays), cx);
            })
    }

    pub(super) fn render_days_page(
        &self,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (shown, weeks, by_week) = self.weeks_of_days(cx);
        let label = if by_week {
            dates::week_label(shown)
        } else {
            dates::month_label(shown)
        };
        let title = span_title(label, palette);
        let frame = self.frame(window, cx);
        let view = window.viewport_size();
        let wide = f32::from(view.width) - frame.sidebar_width() - frame.list_width();
        let page = div()
            .id("days")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.days.scroll)
            .px(px(28.))
            .py(px(20.))
            .flex()
            .flex_col()
            .child(title);
        if by_week {
            let days: Vec<AnyElement> = weeks
                .into_iter()
                .flatten()
                .enumerate()
                .map(|(at, day)| self.render_week_day(at, day, palette, cx))
                .collect();
            return page
                .child(
                    div()
                        .flex_none()
                        .mt(px(16.))
                        .flex()
                        .flex_col()
                        .children(days),
                )
                .into_any_element();
        }

        let row = ((f32::from(view.height) - REST) / weeks.len().max(1) as f32).clamp(LEAST, MOST);
        let look = Look {
            room: (((row - AROUND) / ROW).floor() as usize).max(1),
            tall: Some(1),
            timed: wide >= WITH_TIMES,
            named: wide >= WITH_TODAY,
            outside: false,
        };
        let letters = day_letters(weeks.first(), wide, palette);
        let last = weeks.len().saturating_sub(1);
        let weeks: Vec<AnyElement> = weeks
            .into_iter()
            .enumerate()
            .map(|(at, week)| {
                div()
                    .flex()
                    .h(px(row))
                    .when(at < last, |week| {
                        week.border_b_1().border_color(palette.hairline)
                    })
                    .children(week.into_iter().enumerate().map(|(column, day)| {
                        let look = Look {
                            outside: !dates::same_month(day, shown),
                            ..look
                        };
                        self.render_month_day(at * 7 + column, day, look, palette, cx)
                    }))
                    .into_any_element()
            })
            .collect();
        page.child(div().h(px(16.)).flex_none())
            .child(letters)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(palette.hairline)
                    .overflow_hidden()
                    .children(weeks),
            )
            .into_any_element()
    }

    /// What is common to a day of the month and one of the week: what it is called, a click,
    /// and the menu of its note.
    fn day_cell(
        &self,
        id: (&'static str, usize),
        day: Date,
        written: Option<&Written>,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        let name = dates::long_date(day);
        let (said, does) = match written {
            Some(written) => (
                format!(
                    "{name}. {}",
                    written
                        .lines
                        .iter()
                        .map(Line::said)
                        .collect::<Vec<_>>()
                        .join(". ")
                ),
                lang::calendar::shows_the_note(),
            ),
            None => (
                lang::calendar::nothing_written_label(&name),
                lang::calendar::shows_the_day(),
            ),
        };
        let hover = palette.hover;
        let note = written.map(|written| written.note.clone());
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(SharedString::from(said))
            .aria_description(does)
            .hover(move |style| style.bg(hover))
            .on_click(move |_, window, cx| {
                window.dispatch_action(Box::new(ShowDay { date: day }), cx);
            })
            .when_some(note, |cell, note| {
                cell.on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        let entries = this.note_menu(std::slice::from_ref(&note), cx);
                        menus::show(entries, event.position, window, cx);
                    }),
                )
            })
    }

    fn render_month_day(
        &self,
        at: usize,
        day: Date,
        look: Look,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let today = day == self.today;
        let written = self.written_on(day);
        let lines = written.as_ref().map_or(&[][..], |written| &written.lines);
        let (shown, more) = fitting(lines.len(), look.room);
        let look = Look {
            tall: Some(lines_each(lines.len(), look.room)),
            ..look
        };
        self.day_cell(("day", at), day, written.as_deref(), palette, cx)
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .pt(px(4.))
            .px(px(3.))
            .when(today, |cell| cell.bg(palette.accent_wash))
            .when(!today && (look.outside || at % 7 >= 5), |cell| {
                cell.bg(palette.field.opacity(0.45))
            })
            .flex()
            .flex_col()
            .when(!at.is_multiple_of(7), |cell| {
                cell.border_l_1().border_color(palette.hairline)
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pb(px(3.))
                    .pr(px(4.))
                    .child(
                        day_number(day, today, look.outside, palette)
                            .size(px(24.))
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .when(today && look.named, |head| {
                        head.child(
                            div()
                                .text_size(px(11.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(palette.secondary)
                                .child(lang::common::today()),
                        )
                    }),
            )
            .when_some(written.as_ref(), |cell, written| {
                cell.children(lines[..shown].iter().enumerate().map(|(number, line)| {
                    render_line(at * 100 + number, &written.note, line, look, palette)
                }))
                .children((more > 0).then(|| render_more(at, more, written, palette)))
            })
            .into_any_element()
    }

    /// A day of the week: a row, as tall as what was written needs.
    fn render_week_day(
        &self,
        at: usize,
        day: Date,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let today = day == self.today;
        let written = self.written_on(day);
        let look = Look {
            room: usize::MAX,
            tall: None,
            timed: true,
            named: true,
            outside: false,
        };
        let name = if today {
            lang::common::today()
        } else {
            dates::day_name(day)
        };
        self.day_cell(("week-day", at), day, written.as_deref(), palette, cx)
            .flex()
            .flex_none()
            .gap(px(12.))
            .min_h(px(54.))
            .py(px(10.))
            .px(px(10.))
            .border_b_1()
            .border_color(palette.hairline)
            .when(today, |row| row.bg(palette.accent_wash).rounded(px(9.)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(9.))
                    .w(px(132.))
                    .h(px(28.))
                    .flex_none()
                    .child(
                        day_number(day, today, false, palette)
                            .size(px(28.))
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(name)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .gap(px(2.))
                    .children(written.iter().flat_map(|written| {
                        written.lines.iter().enumerate().map(|(number, line)| {
                            render_line(at * 1000 + number, &written.note, line, look, palette)
                        })
                    })),
            )
            .into_any_element()
    }

    /// The item of All notes' menu that has it list the daily notes too.
    pub(super) fn days_in_all_notes_item(&self, cx: &gpui_kit::App) -> Option<Entry> {
        let on = Session::global(cx).settings.days_in_all_notes;
        (self.selection == Selection::AllNotes).then(|| {
            Entry::ticked(
                lang::calendar::show_daily_notes(),
                on,
                SetDaysInAllNotes { on: !on },
            )
        })
    }
}

/// How many lines of text each of `count` entries may have on a day with room for `room`.
fn lines_each(count: usize, room: usize) -> usize {
    (room / count.max(1)).clamp(1, TALLEST)
}

/// One line on a day. A click goes to it in the note.
fn render_line(
    id: usize,
    note: &std::path::Path,
    line: &Line,
    look: Look,
    palette: &Palette,
) -> AnyElement {
    let month = look.tall.is_some();
    let done = line.todo == Some(true);
    let colour = if done {
        palette.muted
    } else if look.outside {
        palette.secondary
    } else {
        palette.fg
    };
    let entry = ShowDayEntry {
        note: note.to_path_buf(),
        line: line.line,
    };
    let hover = palette.selection;
    let time = line.time.clone().filter(|_| look.timed);
    // An entry with its time and nothing else is its time, however little room there is.
    let text = if line.text.is_empty() && time.is_none() {
        line.time.clone().unwrap_or_default()
    } else {
        line.text.clone()
    };
    div()
        .id(("day-line", id))
        .role(Role::Link)
        .aria_label(SharedString::from(line.said()))
        .flex_none()
        .items_start()
        .map(|row| {
            if month {
                row.py(px(1.)).mb(px(1.)).bg(palette.field)
            } else {
                row.py(px(3.))
            }
        })
        .px(px(5.))
        .flex()
        .gap(px(5.))
        .rounded(px(5.))
        .text_size(px(12.))
        .line_height(px(16.))
        .text_color(colour)
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .children(line.todo.map(|_| {
            div()
                .flex_none()
                .h(px(16.))
                .flex()
                .items_center()
                .child(icon(Icon::Todo, 11., palette.muted))
        }))
        .children(time.map(|time| {
            div()
                .flex_none()
                .when(!month, |time| time.w(px(36.)))
                .text_size(px(11.))
                .text_color(palette.muted)
                .child(time)
        }))
        .child(
            div()
                .min_w_0()
                .when_some(look.tall, |text, tall| {
                    if tall == 1 {
                        text.truncate()
                    } else {
                        text.line_clamp(tall).text_ellipsis()
                    }
                })
                .when(done, |text| text.line_through())
                .child(text),
        )
        // What is cut short in a month is whole here.
        .when(month, |row| row.tooltip(tip::words(line.said().into())))
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            window.dispatch_action(Box::new(entry.clone()), cx);
        })
        .into_any_element()
}

/// The line that says how much more there is than fits. It opens a menu of all of it.
fn render_more(at: usize, more: usize, written: &Rc<Written>, palette: &Palette) -> AnyElement {
    let fg = palette.fg;
    let written = written.clone();
    div()
        .id(("day-more", at))
        .role(Role::Button)
        .aria_label(SharedString::from(lang::calendar::more(more)))
        .h(px(ROW - 1.))
        .px(px(5.))
        .flex()
        .items_center()
        .text_size(px(11.))
        .text_color(palette.muted)
        .hover(move |style| style.text_color(fg))
        .child(lang::calendar::more(more))
        .on_click(move |event, window, cx| {
            cx.stop_propagation();
            let entries = written
                .lines
                .iter()
                .map(|line| {
                    let entry = ShowDayEntry {
                        note: written.note.clone(),
                        line: line.line,
                    };
                    Entry::item(menu_name(line), entry)
                })
                .collect();
            menus::show(entries, event.position(), window, cx);
        })
        .into_any_element()
}

/// The day that the page opens at from `day`, or `None` for the month or the week with today
/// in it, which goes on to the next one when today does.
fn opens_at(day: Option<Date>, today: Date, by_week: bool) -> Option<Date> {
    day.filter(|day| {
        if by_week {
            !dates::week_of(today).contains(day)
        } else {
            !dates::same_month(*day, today)
        }
    })
}

/// What a line is called in a menu, which would be as wide as the longest of them.
fn menu_name(line: &Line) -> String {
    const LONGEST: usize = 60;
    let said = match &line.time {
        Some(time) => format!("{time} {}", line.text),
        None => line.text.to_string(),
    };
    if said.chars().count() <= LONGEST {
        return said;
    }
    let cut: String = said.chars().take(LONGEST).collect();
    format!("{}…", cut.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(time: Option<&'static str>, text: &str, todo: Option<bool>) -> Line {
        Line {
            line: 1,
            time: time.map(SharedString::from),
            text: text.to_owned().into(),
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
    fn the_page_opens_at_the_week_or_the_month_of_the_day() {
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
    fn a_quiet_day_has_room_for_more_of_each_entry() {
        assert_eq!(lines_each(1, 5), 3);
        assert_eq!(lines_each(2, 5), 2);
        assert_eq!(lines_each(3, 5), 1);
        assert_eq!(lines_each(9, 5), 1);
        assert_eq!(lines_each(1, 1), 1);
    }

    #[test]
    fn a_long_line_is_cut_short_in_a_menu() {
        assert_eq!(menu_name(&line(Some("09:00"), "Up", None)), "09:00 Up");
        let long = menu_name(&line(None, &"word ".repeat(40), None));
        assert!(long.chars().count() <= 61);
        assert!(long.ends_with("word…"), "{long}");
    }
}

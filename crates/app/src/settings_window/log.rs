//! What assistants have changed, at the foot of Settings → AI access (the plan, section
//! 3.12; the design document, section 7.10): a month with how many changes were made on
//! each day, and under it the changes of the day that is chosen.
//!
//! It is the calendars' small sister, and has its arrows, its weekday names and its day
//! numbers from them.

use gpui_kit::prelude::FluentBuilder;
use russmd_core::activity::{self, Entry};
use russmd_core::dates::{self, Date};
use russmd_core::lang;

use super::*;
use crate::actions::{
    NextLogMonth, PreviousLogMonth, SetTodosByWeek, ShowAllOfLogDay, ShowLogDay, ShowThisLogMonth,
};
use crate::ai_access::Changes;
use crate::workspace::{SpanSteps, day_letters, day_number, span_steps};

/// How high a day is.
const DAY: f32 = 46.;
/// The column that says when a change was made.
const WHEN: f32 = 44.;
/// How many changes of a day are listed until the rest are asked for.
const LISTED: usize = 12;

/// Which month and which of its days are on show.
#[derive(Default)]
pub(super) struct OnShow {
    /// A day in the month, or `None` for the month with today in it.
    month: Option<Date>,
    day: Option<Date>,
    /// The whole of the day is listed, however long.
    all: bool,
}

/// What the pane shows of it.
pub(super) struct Log {
    changes: Changes,
    today: Date,
    month: Date,
    /// The day whose changes are listed. `None` in a month with none.
    day: Option<Date>,
    all: bool,
}

impl OnShow {
    pub(super) fn of(&self, changes: Changes, today: Date) -> Log {
        let month = self.month.unwrap_or(today);
        let day = activity::day_to_list(&changes, month, self.day);
        Log {
            changes,
            today,
            month,
            day,
            all: self.all,
        }
    }
}

/// Lists the changes of a day.
pub fn show_day(day: Date, cx: &mut App) {
    update_view(cx, |view| {
        // The day may be one of the next month, at the end of this one's last week.
        view.log.month = Some(day);
        view.log.day = Some(day);
        view.log.all = false;
    });
}

/// Goes `by` months on, or with none to this month.
pub fn step(by: Option<i32>, cx: &mut App) {
    let today = Session::global(cx).clock.today();
    update_view(cx, |view| {
        let month = view.log.month.unwrap_or(today);
        view.log.month = by.map(|by| dates::add_months(month, by));
        view.log.day = None;
        view.log.all = false;
    });
}

/// Lists every change of the day on show.
pub fn show_all(cx: &mut App) {
    update_view(cx, |view| view.log.all = true);
}

fn counted_changes(count: usize) -> String {
    lang::assistants::changes(count)
}

pub(super) fn pane(model: &Model) -> AnyElement {
    let (log, palette) = (&model.ai.log, &model.palette);
    if log.changes.is_empty() {
        return caption(
            lang::assistants::no_assistant_has_changed_anything_yet(),
            palette,
        )
        .into_any_element();
    }
    let weeks = dates::month_weeks(log.month);
    let in_month: usize = log
        .changes
        .iter()
        .filter(|(day, _)| dates::same_month(**day, log.month))
        .map(|(_, changes)| changes.len())
        .sum();
    let head = div()
        .flex()
        .items_center()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(dates::month_label(log.month)),
                )
                .child(caption(counted_changes(in_month), palette)),
        )
        .child(span_steps(
            SpanSteps {
                by_week: false,
                // There is only the month here, so nothing offers the week.
                by: |on| Box::new(SetTodosByWeek { on }),
                now: Box::new(ShowThisLogMonth),
                back: Box::new(PreviousLogMonth),
                on: Box::new(NextLogMonth),
            },
            palette,
        ));
    let last = weeks.len().saturating_sub(1);
    let letters = day_letters(weeks.first(), 0., palette);
    let grid = div()
        .flex()
        .flex_col()
        .rounded(px(8.))
        .border_1()
        .border_color(palette.hairline)
        .bg(palette.bg)
        .overflow_hidden()
        .children(weeks.into_iter().enumerate().map(|(at, week)| {
            div()
                .flex()
                .h(px(DAY))
                .when(at < last, |week| {
                    week.border_b_1().border_color(palette.hairline)
                })
                .children(
                    week.into_iter()
                        .enumerate()
                        .map(|(column, day)| render_day(at * 7 + column, day, log, palette)),
                )
        }));
    div()
        .flex()
        .flex_col()
        .child(head)
        .child(div().mt(px(12.)).child(letters))
        .child(grid)
        .child(
            match log.day.and_then(|day| Some((day, log.changes.get(&day)?))) {
                Some((day, changes)) => render_changes(day, changes, log, palette),
                None => caption(lang::assistants::nothing_was_changed_this_month(), palette)
                    .mt(px(14.))
                    .into_any_element(),
            },
        )
        .into_any_element()
}

/// A day of the month, with how many changes were made on it. Only one with some is a
/// button.
fn render_day(at: usize, day: Date, log: &Log, palette: &Palette) -> AnyElement {
    let count = log.changes.get(&day).map_or(0, Vec::len);
    let chosen = log.day == Some(day);
    let outside = !dates::same_month(day, log.month);
    let hover = palette.hover;
    div()
        .id(("log-day", at))
        .flex_1()
        .min_w_0()
        .h_full()
        .pt(px(3.))
        .px(px(4.))
        .flex()
        .flex_col()
        .justify_between()
        .pb(px(4.))
        .when(!at.is_multiple_of(7), |cell| {
            cell.border_l_1().border_color(palette.hairline)
        })
        .when(outside || at % 7 >= 5, |cell| {
            cell.bg(palette.field.opacity(0.45))
        })
        .child(
            div()
                .flex()
                .child(day_number(day, day == log.today, outside, palette)),
        )
        .when(count > 0, |cell| {
            cell.role(Role::Button)
                .aria_label(SharedString::from(format!(
                    "{}, {}",
                    dates::long_date(day),
                    counted_changes(count)
                )))
                .aria_selected(chosen)
                .cursor_pointer()
                .when(chosen, |cell| cell.bg(palette.selection))
                .when(!chosen, |cell| cell.hover(move |style| style.bg(hover)))
                .child(
                    div().flex().justify_end().child(
                        div()
                            .px(px(6.))
                            .rounded(px(5.))
                            .bg(palette.field)
                            .text_size(px(11.))
                            .line_height(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if chosen {
                                palette.fg
                            } else {
                                palette.secondary
                            })
                            .child(count.to_string()),
                    ),
                )
                .on_click(move |_, window, cx| {
                    window.dispatch_action(Box::new(ShowLogDay { day }), cx);
                })
        })
        .into_any_element()
}

/// The changes of a day, newest first, each with a way to its note.
fn render_changes(day: Date, changes: &[Entry], log: &Log, palette: &Palette) -> AnyElement {
    let listed = if log.all { changes.len() } else { LISTED };
    let more = changes.len().saturating_sub(listed);
    div()
        .mt(px(16.))
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(8.))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(dates::long_date(day)),
                )
                .child(caption(counted_changes(changes.len()), palette)),
        )
        .children(
            changes
                .iter()
                .take(listed)
                .enumerate()
                .map(|(at, entry)| render_change(at, entry, palette)),
        )
        .children((more > 0).then(|| {
            div().flex().mt(px(2.)).child(button_labelled(
                "log-all",
                lang::assistants::show_more(more).into(),
                Some(Box::new(ShowAllOfLogDay)),
                palette,
            ))
        }))
        .into_any_element()
}

fn render_change(at: usize, entry: &Entry, palette: &Palette) -> impl IntoElement + use<> {
    let note = entry.note.clone();
    let name = note_name(&note);
    let link = div()
        .id(("activity", at))
        .role(Role::Link)
        .aria_label(lang::assistants::show(&name))
        .font_weight(FontWeight::MEDIUM)
        .rounded(px(4.))
        .px(px(4.))
        .mx(px(-4.))
        .cursor_pointer()
        .hover(|style| style.bg(palette.selection))
        .active(|style| style.bg(palette.pressed))
        .child(name)
        .on_click(move |_, window, cx| {
            window.dispatch_action(Box::new(ShowNote { note: note.clone() }), cx);
        });
    let quiet = |text: String| div().text_color(palette.secondary).child(text);
    div()
        .flex()
        .items_start()
        .gap(px(10.))
        .text_size(px(12.5))
        .line_height(relative(1.45))
        .child(
            quiet(activity::time_label(entry.at))
                .w(px(WHEN))
                .flex_none(),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_wrap()
                .gap_x(px(5.))
                .child(quiet(format!(
                    "{} · {}",
                    entry.assistant,
                    entry.change.label()
                )))
                .child(link)
                .children(
                    entry
                        .from
                        .as_deref()
                        .map(|from| quiet(lang::assistants::from(note_name(from)))),
                ),
        )
}

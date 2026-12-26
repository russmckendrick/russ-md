//! The Todo view as a calendar (the plan, section 3.14; the design document, section 7.15):
//! a month or a week of days on the sheet, each with the todos due on it, and under them the
//! todos that have no day. A todo can be dragged from any of these to another, and a click on
//! a day begins a new one that is due then.

use std::path::PathBuf;

use gpui_kit::{
    Action, AnyElement, AppContext, Context, FontWeight, InteractiveElement, IntoElement,
    MouseButton, MouseDownEvent, ParentElement, Role, SharedString, StatefulInteractiveElement,
    Styled, Window, div, prelude::FluentBuilder, px, relative,
};
use russmd_core::dates::{self, Date};
use russmd_core::due;
use russmd_core::emoji;
use russmd_core::theme::Status;
use russmd_core::todo::{self, Group, Item, OnDay};

use super::due_menu;
use crate::actions::{
    AddTodoOn, NextTodoMonth, OpenNote, PreviousTodoMonth, SetTodo, SetTodoDue, SetTodosAsCalendar,
    SetTodosByWeek, ShowThisTodoMonth,
};
use crate::assets::Icon;
use crate::menus::{self, Entry};
use crate::session::Session;
use crate::theme::{Palette, SANS};
use crate::tip;
use crate::workspace::{DragPreview, Workspace, icon};

/// The least height of a day.
const LEAST: f32 = 76.;
/// The height of one todo on a day, with the space under it, and of one in a week, whose name
/// has two lines.
const ROW: f32 = 19.;
const WEEK_ROW: f32 = 38.;
/// The todos with no day: how many are shown, how wide one is at most, and the height that a
/// line of them and what is over it take from the days.
const UNDATED: usize = 7;
const UNDATED_WIDTH: f32 = 200.;
const UNDATED_HEIGHT: f32 = 34.;
/// What another line of them takes, and how many are taken to fit on one.
const UNDATED_LINE: f32 = 23.;
const UNDATED_ACROSS: usize = 3;
/// The day's number and the space above and below what is in it.
const AROUND: f32 = 34.;
/// What is above and below the weeks: the header, the month, the field and the letters.
const REST: f32 = 238.;

/// The least width of the sheet and what is around it at which a todo's time is beside its
/// name. With less, there would be no room for the name.
const WITH_TIMES: f32 = 700.;

/// How the days are drawn.
#[derive(Clone, Copy)]
struct Look {
    /// How many todos there is room for on one.
    room: usize,
    /// There is room for a todo's time beside its name.
    timed: bool,
    /// The days are of one week.
    week: bool,
}

/// A todo on its way to another day.
#[derive(Clone)]
struct DraggedTodo {
    note: PathBuf,
    line: usize,
    text: SharedString,
    title: SharedString,
}

impl DraggedTodo {
    fn due(&self, due: Option<Date>) -> SetTodoDue {
        SetTodoDue {
            note: self.note.clone(),
            line: self.line,
            text: self.text.clone(),
            due,
        }
    }
}

/// How many of `count` todos are shown on a day with room for `room`, and how many are not.
/// The line that says how many more there are takes the place of one.
pub(in crate::workspace) fn fitting(count: usize, room: usize) -> (usize, usize) {
    if count <= room {
        (count, 0)
    } else {
        let shown = room.saturating_sub(1);
        (shown, count - shown)
    }
}

impl Workspace {
    pub(in crate::workspace) fn toggle_undated_todos(
        &mut self,
        _: &crate::actions::ToggleUndatedTodos,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.todos.show_undated = !self.todos.show_undated;
        cx.notify();
    }

    fn shown_todo_day(&self) -> Date {
        self.todos.shown.unwrap_or(self.today)
    }

    /// Goes `by` months on, or weeks when the calendar has a week.
    fn step_todo_calendar(&mut self, by: i32, cx: &mut Context<Self>) {
        let day = self.shown_todo_day();
        self.todos.shown = Some(if Session::global(cx).settings.todos_by_week {
            dates::add_days(day, i64::from(by) * 7)
        } else {
            dates::add_months(day, by)
        });
        cx.notify();
    }

    pub(in crate::workspace) fn previous_todo_month(
        &mut self,
        _: &PreviousTodoMonth,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_todo_calendar(-1, cx);
    }

    pub(in crate::workspace) fn next_todo_month(
        &mut self,
        _: &NextTodoMonth,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_todo_calendar(1, cx);
    }

    pub(in crate::workspace) fn show_this_todo_month(
        &mut self,
        _: &ShowThisTodoMonth,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.todos.shown = None;
        cx.notify();
    }

    /// A click on a day: the field is ready for a todo that is due then.
    pub(in crate::workspace) fn add_todo_on(
        &mut self,
        action: &AddTodoOn,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let date = action.date;
        self.todos.field.update(cx, |field, cx| {
            let typed = field.value().to_string();
            // What has been typed already is kept, and given the day.
            let text = due::with(&typed, Some(date)).unwrap_or(typed);
            let text = if text.starts_with(due::MARK) {
                format!(" {text}")
            } else {
                text
            };
            let end = due::find(&text).map_or(text.len(), |found| found.range.start);
            let caret = text[..end].trim_end().len();
            field.set_value(text, window, cx);
            field.set_selected_range(caret..caret, cx);
            field.focus(window, cx);
        });
        cx.notify();
    }

    /// The month or the week: its name with the arrows, and under the field its days.
    pub(super) fn render_todo_calendar(
        &self,
        field: AnyElement,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let by_week = Session::global(cx).settings.todos_by_week;
        let month = self.shown_todo_day();
        let weeks = if by_week {
            vec![dates::week_of(month)]
        } else {
            dates::month_weeks(month)
        };
        let label = if by_week {
            dates::week_label(month)
        } else {
            dates::month_label(month)
        };
        let range = match (
            weeks.first().and_then(|week| week.first()),
            weeks.last().and_then(|week| week.last()),
        ) {
            (Some(first), Some(last)) => (*first, *last),
            _ => (month, month),
        };
        let with_done = Self::with_done(cx);
        let days = todo::by_day(&self.todos.groups, range, |group, item| {
            with_done || !item.done || self.todos.completion(group, item).is_some()
        });
        let undated: Vec<(&Group, &Item)> = self
            .todos
            .groups
            .iter()
            .flat_map(|group| group.items.iter().map(move |item| (group, item)))
            .filter(|(_, item)| !item.done && item.due.is_none())
            .collect();

        let under = match undated.len() {
            0 => 0.,
            1..=UNDATED_ACROSS => UNDATED_HEIGHT,
            _ => UNDATED_HEIGHT + UNDATED_LINE,
        };
        let high = f32::from(window.viewport_size().height) - REST - under;
        let row = (high / weeks.len().max(1) as f32).clamp(LEAST, 108.);
        let room = (((row - AROUND) / ROW).floor() as usize).max(1);

        let frame = self.frame(window, cx);
        let wide =
            f32::from(window.viewport_size().width) - frame.sidebar_width() - frame.list_width();
        let look = Look {
            room,
            timed: wide >= WITH_TIMES,
            week: by_week,
        };

        let title = span_title(
            label,
            SpanSteps {
                by_week,
                by: |on| Box::new(SetTodosByWeek { on }),
                now: Box::new(ShowThisTodoMonth),
                back: Box::new(PreviousTodoMonth),
                on: Box::new(NextTodoMonth),
            },
            palette,
        );

        // Keep every date in Week. In Month the grid already covers empty
        // days, so only repeat scheduled dates from the month underneath.
        let agenda = weeks
            .iter()
            .flatten()
            .copied()
            .enumerate()
            .filter_map(|(at, day)| {
                let items = days.get(&day).map(Vec::as_slice).unwrap_or_default();
                if !by_week && (items.is_empty() || !dates::same_month(day, month)) {
                    return None;
                }
                Some(self.render_todo_day(
                    at,
                    day,
                    month,
                    items,
                    Look {
                        week: true,
                        timed: true,
                        ..look
                    },
                    palette,
                    cx,
                ))
            })
            .collect::<Vec<_>>();
        if by_week {
            return div()
                .id("todo-week")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(px(28.))
                .py(px(20.))
                .flex()
                .flex_col()
                .child(title)
                .child(field)
                .child(
                    div()
                        .flex_none()
                        .mt(px(16.))
                        .flex()
                        .flex_col()
                        .children(agenda),
                )
                .children(self.render_undated(&undated, palette, cx))
                .into_any_element();
        }

        let letters = day_letters(weeks.first(), wide, palette);

        let last_week = weeks.len().saturating_sub(1);
        let weeks: Vec<AnyElement> = weeks
            .into_iter()
            .enumerate()
            .map(|(at, week)| {
                div()
                    .flex()
                    .h(px(row))
                    .when(at < last_week, |week| {
                        week.border_b_1().border_color(palette.hairline)
                    })
                    .children(week.into_iter().enumerate().map(|(column, day)| {
                        let items = days.get(&day).map(Vec::as_slice).unwrap_or_default();
                        self.render_todo_day(at * 7 + column, day, month, items, look, palette, cx)
                    }))
                    .into_any_element()
            })
            .collect();

        let foot = self.render_undated(&undated, palette, cx);

        div()
            .id("todo-calendar")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(28.))
            .pt(px(20.))
            .pb(px(20.))
            .flex()
            .flex_col()
            .child(title)
            .child(field)
            .child(div().h(px(16.)).flex_none())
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
            .when(!agenda.is_empty(), |page| {
                page.child(
                    div()
                        .flex_none()
                        .mt(px(18.))
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .mb(px(5.))
                                .text_size(px(14.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("Scheduled"),
                        )
                        .children(agenda),
                )
            })
            .children(foot)
            .into_any_element()
    }

    /// The todos that have no day, to be dragged to one. One dropped here loses its day.
    fn render_undated(
        &self,
        undated: &[(&Group, &Item)],
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        if undated.is_empty() {
            return None;
        }
        let expanded = self.todos.show_undated;
        let shown = if expanded {
            undated.len()
        } else {
            undated.len().min(UNDATED)
        };
        let more = undated.len().saturating_sub(UNDATED);
        let label = format!("Unscheduled ({})", undated.len());
        let (fg, tint, ring) = (palette.fg, palette.selection, palette.drop_ring_shadow());
        let link = |id: &'static str, text: String| {
            div()
                .id(id)
                .role(Role::Link)
                .aria_label(SharedString::from(format!("{text}. Show the list")))
                .flex_none()
                .text_size(px(12.))
                .text_color(palette.muted)
                .cursor_pointer()
                .hover(move |style| style.text_color(fg).underline())
                .child(text)
                .on_click(|_, window, cx| {
                    window.dispatch_action(Box::new(SetTodosAsCalendar { on: false }), cx);
                })
        };
        let look = Look {
            room: UNDATED,
            timed: true,
            week: expanded,
        };
        let todos: Vec<AnyElement> = undated[..shown]
            .iter()
            .enumerate()
            .map(|(at, (group, item))| {
                let todo = (*group, *item, false);
                div()
                    .map(|cell| {
                        if expanded {
                            cell.w(gpui_kit::relative(0.48)).min_w_0().mb(px(5.))
                        } else {
                            cell.max_w(px(UNDATED_WIDTH))
                        }
                    })
                    .child(self.render_todo_on_day(
                        1_000_000 + at,
                        todo,
                        (false, look),
                        palette,
                        cx,
                    ))
                    .children(expanded.then(|| {
                        div()
                            .px(px(5.))
                            .mt(px(2.))
                            .text_size(px(12.))
                            .text_color(palette.secondary)
                            .truncate()
                            .child(emoji::shown(&group.title).into_owned())
                    }))
                    .into_any_element()
            })
            .collect();
        Some(
            div()
                .id("todos-undated")
                .role(Role::Group)
                .aria_label("Todos with no day")
                .flex_none()
                .mt(px(8.))
                .px(px(7.))
                .py(px(5.))
                .rounded(px(8.))
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x(px(6.))
                .gap_y(px(5.))
                .drag_over::<DraggedTodo>(move |style, _, _, _| style.bg(tint).shadow(ring.clone()))
                .on_drop(move |dragged: &DraggedTodo, window, cx| {
                    window.dispatch_action(Box::new(dragged.due(None)), cx);
                })
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .py(px(4.))
                        .child(
                            link("todos-undated-count", label)
                                .text_color(fg)
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .children((more > 0).then(|| {
                            let title = if expanded {
                                "Show less".to_owned()
                            } else {
                                format!("Show {more} more")
                            };
                            div()
                                .id("todos-undated-more")
                                .role(Role::Button)
                                .aria_label(SharedString::from(title.clone()))
                                .text_size(px(13.))
                                .text_color(palette.secondary)
                                .cursor_pointer()
                                .hover(move |style| style.text_color(fg).underline())
                                .child(title)
                                .on_click(|_, window, cx| {
                                    window.dispatch_action(
                                        Box::new(crate::actions::ToggleUndatedTodos),
                                        cx,
                                    )
                                })
                        })),
                )
                .children(todos),
        )
    }

    /// One day: its number, and what is due.
    #[allow(clippy::too_many_arguments)]
    fn render_todo_day(
        &self,
        at: usize,
        day: Date,
        month: Date,
        items: &[OnDay],
        look: Look,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let today = day == self.today;
        let outside = !look.week && !dates::same_month(day, month);
        let groups = &self.todos.groups;
        let items: Vec<(&Group, &Item, bool)> = items
            .iter()
            .filter_map(|on| {
                let group = groups.get(on.at.0)?;
                Some((group, group.items.get(on.at.1)?, on.again))
            })
            .collect();
        let (shown, more) = fitting(items.len(), look.room);
        let said = match items.len() {
            0 => dates::long_date(day),
            1 => format!("{}, 1 todo", dates::long_date(day)),
            count => format!("{}, {count} todos", dates::long_date(day)),
        };
        let number = day_number(day, today, outside, palette);
        let (hover, tint, ring) = (palette.hover, palette.selection, palette.drop_ring_shadow());
        if look.week {
            let label = if today { "Today" } else { dates::day_name(day) };
            return div()
                .id(("agenda-day", at))
                .role(Role::Button)
                .aria_label(SharedString::from(said))
                .aria_description("Adds a todo due that day")
                .flex()
                .flex_none()
                .items_center()
                .gap(px(12.))
                .min_h(px(54.))
                .py(px(7.))
                .px(px(10.))
                .border_b_1()
                .border_color(palette.hairline)
                .when(today, |row| row.bg(palette.accent_wash).rounded(px(9.)))
                .hover(move |style| style.bg(hover))
                .drag_over::<DraggedTodo>(move |style, _, _, _| style.bg(tint).shadow(ring.clone()))
                .on_drop(move |dragged: &DraggedTodo, window, cx| {
                    window.dispatch_action(Box::new(dragged.due(Some(day))), cx)
                })
                .on_click(move |_, window, cx| {
                    window.dispatch_action(Box::new(AddTodoOn { date: day }), cx)
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(9.))
                        .w(px(132.))
                        .flex_none()
                        .child(
                            number
                                .size(px(28.))
                                .text_size(px(15.))
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(label)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(5.))
                        .children(items.iter().enumerate().map(|(i, todo)| {
                            let title = emoji::shown(&todo.0.title).into_owned();
                            let note = todo.0.rel.clone();
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .child(div().flex_1().min_w_0().child(self.render_todo_on_day(
                                    10_000 + i * 42 + at,
                                    *todo,
                                    (false, look),
                                    palette,
                                    cx,
                                )))
                                .child(
                                    div()
                                        .id(("week-source", i * 42 + at))
                                        .role(Role::Link)
                                        .cursor_pointer()
                                        .on_click(move |_, window, cx| {
                                            cx.stop_propagation();
                                            window.dispatch_action(
                                                Box::new(OpenNote { note: note.clone() }),
                                                cx,
                                            );
                                        })
                                        .w(relative(0.28))
                                        .truncate()
                                        .text_size(px(12.))
                                        .text_color(palette.secondary)
                                        .child(title),
                                )
                        })),
                )
                .child(
                    div()
                        .text_size(px(19.))
                        .text_color(palette.muted)
                        .child("+"),
                )
                .into_any_element();
        }
        let more = (more > 0).then(|| {
            let rest: Vec<(PathBuf, String)> = items
                .iter()
                .map(|(group, item, _)| (group.rel.clone(), named(item)))
                .collect();
            let fg = palette.fg;
            div()
                .id(("todo-day-more", at))
                .role(Role::Button)
                .aria_label(SharedString::from(format!("{more} more")))
                .h(px(ROW - 1.))
                .px(px(5.))
                .flex()
                .items_center()
                .text_size(px(11.))
                .text_color(palette.muted)
                .cursor_pointer()
                .hover(move |style| style.text_color(fg))
                .child(format!("{more} more"))
                .on_click(move |event, window, cx| {
                    cx.stop_propagation();
                    let entries = rest
                        .iter()
                        .map(|(note, name)| {
                            Entry::item(name.clone(), OpenNote { note: note.clone() })
                        })
                        .collect();
                    menus::show(entries, event.position(), window, cx);
                })
        });
        div()
            .id(("todo-day", at))
            .role(Role::Button)
            .aria_label(SharedString::from(said))
            .aria_description("Adds a todo due that day")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .pt(px(4.))
            .px(px(3.))
            .when(today, |day| day.bg(palette.accent_wash))
            .when(!today && (outside || at % 7 >= 5), |day| {
                day.bg(palette.field.opacity(0.45))
            })
            .flex()
            .flex_col()
            .when(!at.is_multiple_of(7), |day| {
                day.border_l_1().border_color(palette.hairline)
            })
            .hover(move |style| style.bg(hover))
            .drag_over::<DraggedTodo>(move |style, _, _, _| style.bg(tint).shadow(ring.clone()))
            .on_drop(move |dragged: &DraggedTodo, window, cx| {
                window.dispatch_action(Box::new(dragged.due(Some(day))), cx);
            })
            .on_click(move |_, window, cx| {
                window.dispatch_action(Box::new(AddTodoOn { date: day }), cx);
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pb(px(3.))
                    .pr(px(4.))
                    .child(
                        number
                            .size(px(24.))
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .when(today && look.timed, |head| {
                        head.child(
                            div()
                                .text_size(px(11.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(palette.secondary)
                                .child("Today"),
                        )
                    }),
            )
            .children(items[..shown].iter().enumerate().map(|(number, todo)| {
                self.render_todo_on_day(at * 100 + number, *todo, (outside, look), palette, cx)
            }))
            .children(more)
            .into_any_element()
    }

    /// One todo on a day. A click opens its note, a right click changes it, and it can be
    /// dragged to another day, unless it is only there because it repeats.
    fn render_todo_on_day(
        &self,
        id: usize,
        (group, item, again): (&Group, &Item, bool),
        (outside, look): (bool, Look),
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let name = named(item);
        let late = !item.done && !again && item.due.is_some_and(|due| due < self.today);
        let colour = if item.done || again {
            palette.muted
        } else if late {
            palette.status(Status::Warning).mark
        } else if outside {
            palette.secondary
        } else {
            palette.fg
        };
        let time = item.time.map(due::clock);
        let mut said = name.clone();
        if let Some(time) = &time {
            said = format!("{said}, at {time}");
        }
        if again {
            said = format!("{said}, repeats");
        } else if late {
            said = format!("{said}, overdue");
        }
        let open = OpenNote {
            note: group.rel.clone(),
        };
        let done = SetTodo {
            note: group.rel.clone(),
            line: item.line,
            text: item.text.clone().into(),
            done: !item.done,
        };
        let (is_done, when, opens) = (
            item.done,
            due_menu(&group.rel, item, self.today),
            open.clone(),
        );
        let hint = match time.as_ref().filter(|_| !look.timed) {
            Some(time) => format!("{time} {name} · {}", emoji::shown(&group.title)),
            None => format!("{name} · {}", emoji::shown(&group.title)),
        };
        div()
            .id(("todo-on-day", id))
            .role(Role::Link)
            .aria_label(SharedString::from(said))
            .flex_none()
            .map(|row| {
                if look.week {
                    row.min_h(px(WEEK_ROW - 1.))
                } else {
                    row.h(px(ROW - 1.))
                }
            })
            .mb(px(1.))
            .px(px(5.))
            .flex()
            .items_center()
            .gap(px(4.))
            .rounded(px(5.))
            .text_size(px(12.))
            .text_color(colour)
            .cursor_pointer()
            .when(!again, |todo| todo.bg(palette.field))
            .children(again.then(|| icon(Icon::Repeat, 9., palette.muted)))
            .children(time.filter(|_| look.timed).map(|time| {
                div()
                    .flex_none()
                    .text_size(px(11.))
                    .text_color(palette.muted)
                    .child(time)
            }))
            .child(
                div()
                    .min_w_0()
                    .map(|text| {
                        if look.week {
                            text.line_height(px(16.)).py(px(3.))
                        } else {
                            text.truncate()
                        }
                    })
                    .when(item.done, |text| text.line_through())
                    .child(name.clone()),
            )
            .tooltip(tip::words(hint.into()))
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                window.dispatch_action(Box::new(open.clone()), cx);
            })
            .when(!again, |todo| {
                todo.on_drag(
                    DraggedTodo {
                        note: group.rel.clone(),
                        line: item.line,
                        text: item.text.clone().into(),
                        title: name.into(),
                    },
                    |dragged, picked_up, _, cx| {
                        cx.new(|_| DragPreview {
                            title: dragged.title.clone(),
                            picked_up,
                        })
                    },
                )
            })
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |_, event: &MouseDownEvent, window, cx| {
                    let label = if is_done {
                        "Mark as Not Done"
                    } else {
                        "Mark as Done"
                    };
                    let mut entries = vec![
                        Entry::item(label, done.clone()),
                        Entry::item("Open Note", opens.clone()),
                        Entry::Separator,
                    ];
                    if !is_done {
                        entries.extend(when());
                    }
                    menus::show(entries, event.position, window, cx);
                }),
            )
            .into_any_element()
    }
}

fn named(item: &Item) -> String {
    if item.shown.is_empty() {
        item.text.clone()
    } else {
        item.shown.clone()
    }
}

/// What the buttons beside the name of a month or a week do.
pub(in crate::workspace) struct SpanSteps {
    /// It is a week that is on show.
    pub by_week: bool,
    /// Shows a week, or a month.
    pub by: fn(bool) -> Box<dyn Action>,
    /// Goes to the one with today in it, the one before and the one after.
    pub now: Box<dyn Action>,
    pub back: Box<dyn Action>,
    pub on: Box<dyn Action>,
}

/// The name of the month or the week, with the choice of the two and the way to others at its
/// right: the head of the Todo calendar and of the one of the daily notes.
pub(in crate::workspace) fn span_title(
    label: String,
    steps: SpanSteps,
    palette: &Palette,
) -> gpui_kit::Div {
    let (previous, next) = if steps.by_week {
        ("Previous week", "Next week")
    } else {
        ("Previous month", "Next month")
    };
    let arrow = |id: &'static str, label: &'static str, glyph: Icon, action: Box<dyn Action>| {
        step(id, palette)
            .aria_label(label)
            .w(px(26.))
            .child(icon(glyph, 13., palette.secondary))
            .tooltip(tip::plain(label))
            .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
    };
    let now = steps.now;
    div()
        .flex()
        .items_center()
        .gap(px(2.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_family(SANS)
                .font_weight(FontWeight::BOLD)
                .text_size(px(28.))
                .line_height(relative(1.18))
                .text_color(palette.fg)
                .child(label),
        )
        .child(span_choice(steps.by_week, steps.by, palette))
        .child(
            step("span-today", palette)
                .aria_label("Today")
                .px(px(8.))
                .text_size(px(12.))
                .text_color(palette.secondary)
                .child("Today")
                .on_click(move |_, window, cx| window.dispatch_action(now.boxed_clone(), cx)),
        )
        .child(arrow(
            "span-previous",
            previous,
            Icon::ChevronLeft,
            steps.back,
        ))
        .child(arrow("span-next", next, Icon::ChevronRight, steps.on))
}

/// Month or week, beside the arrows.
fn span_choice(
    by_week: bool,
    by: fn(bool) -> Box<dyn Action>,
    palette: &Palette,
) -> impl IntoElement + use<> {
    let choice = |id: &'static str, label: &'static str, on: bool| {
        let chosen = on == by_week;
        div()
            .id(id)
            .role(Role::RadioButton)
            .aria_label(label)
            .aria_selected(chosen)
            .h(px(22.))
            .px(px(9.))
            .flex()
            .items_center()
            .rounded(px(6.))
            .text_size(px(12.))
            .text_color(if chosen {
                palette.fg
            } else {
                palette.secondary
            })
            .cursor_pointer()
            .when(chosen, |choice| {
                choice.bg(palette.bg).shadow(palette.control_shadow())
            })
            .child(label)
            .on_click(move |_, window, cx| window.dispatch_action(by(on), cx))
    };
    div()
        .id("span")
        .role(Role::RadioGroup)
        .aria_label("How much the calendar shows")
        .flex_none()
        .flex()
        .p(px(2.))
        .mr(px(6.))
        .rounded(px(8.))
        .bg(palette.field)
        .child(choice("span-month", "Month", false))
        .child(choice("span-week", "Week", true))
}

/// The names of the days over a month, short ones where the page is narrow.
pub(in crate::workspace) fn day_letters(
    week: Option<&[Date; 7]>,
    wide: f32,
    palette: &Palette,
) -> gpui_kit::Div {
    div()
        .flex_none()
        .flex()
        .pb(px(8.))
        .children(week.into_iter().flatten().map(|day| {
            div()
                .flex_1()
                .px(px(7.))
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.secondary)
                .child(if wide >= 760. {
                    dates::day_name(*day)
                } else {
                    dates::short_day_name(*day)
                })
        }))
}

/// The number of a day, which is on a round of the accent when it is today's.
pub(in crate::workspace) fn day_number(
    day: Date,
    today: bool,
    outside: bool,
    palette: &Palette,
) -> gpui_kit::Div {
    div()
        .min_w(px(20.))
        .h(px(20.))
        .px(px(3.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .text_size(px(12.))
        .line_height(relative(1.))
        .text_color(if today {
            palette.bg
        } else if outside {
            palette.muted.opacity(0.6)
        } else {
            palette.secondary
        })
        .when(today, |number| {
            number.bg(palette.accent).font_weight(FontWeight::SEMIBOLD)
        })
        .child(day.day().to_string())
}

/// A button beside the month's name.
fn step(id: &'static str, palette: &Palette) -> gpui_kit::Stateful<gpui_kit::Div> {
    let hover = palette.hover;
    div()
        .id(id)
        .role(Role::Button)
        .flex_none()
        .h(px(26.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(7.))
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
}

#[cfg(test)]
mod tests {
    use super::fitting;

    #[test]
    fn a_day_says_how_many_more_there_are() {
        assert_eq!(fitting(0, 3), (0, 0));
        assert_eq!(fitting(3, 3), (3, 0));
        assert_eq!(fitting(4, 3), (2, 2));
        assert_eq!(fitting(2, 1), (0, 2));
    }
}

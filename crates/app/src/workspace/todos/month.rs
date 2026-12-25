//! The Todo view as a calendar (the plan, section 3.14; the design document, section 7.15):
//! a month of days on the sheet, each with the todos due on it. A todo can be dragged to
//! another day, and a click on a day begins a new one that is due then.

use std::path::PathBuf;

use gpui_kit::{
    AnyElement, AppContext, Context, FontWeight, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, Role, SharedString, StatefulInteractiveElement, Styled, Window,
    div, prelude::FluentBuilder, px, relative,
};
use russmd_core::dates::{self, Date};
use russmd_core::due;
use russmd_core::emoji;
use russmd_core::theme::Status;
use russmd_core::todo::{self, Group, Item, OnDay};

use super::due_menu;
use crate::actions::{
    AddTodoOn, NextTodoMonth, OpenNote, PreviousTodoMonth, SetTodo, SetTodoDue, SetTodosAsCalendar,
    ShowThisTodoMonth,
};
use crate::assets::Icon;
use crate::menus::{self, Entry};
use crate::theme::{Palette, SERIF};
use crate::tip;
use crate::workspace::{DragPreview, Workspace, icon};

/// The least height of a day.
const LEAST: f32 = 74.;
/// The height of one todo on a day, with the space under it.
const ROW: f32 = 19.;
/// The day's number and the space above and below what is in it.
const AROUND: f32 = 32.;
/// What is above and below the weeks: the header, the month, the field and the letters.
const REST: f32 = 238.;

/// The least width of the sheet and what is around it at which a todo's time is beside its
/// name. With less, there would be no room for the name.
const WITH_TIMES: f32 = 700.;

/// A todo on its way to another day.
#[derive(Clone)]
struct DraggedTodo {
    note: PathBuf,
    line: usize,
    text: SharedString,
    title: SharedString,
}

/// How many of `count` todos are shown on a day with room for `room`, and how many are not.
/// The line that says how many more there are takes the place of one.
fn fitting(count: usize, room: usize) -> (usize, usize) {
    if count <= room {
        (count, 0)
    } else {
        let shown = room.saturating_sub(1);
        (shown, count - shown)
    }
}

impl Workspace {
    fn todo_month(&self) -> Date {
        self.todos
            .month
            .unwrap_or_else(|| dates::month_of(self.today))
    }

    pub(in crate::workspace) fn previous_todo_month(
        &mut self,
        _: &PreviousTodoMonth,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.todos.month = Some(dates::add_months(self.todo_month(), -1));
        cx.notify();
    }

    pub(in crate::workspace) fn next_todo_month(
        &mut self,
        _: &NextTodoMonth,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.todos.month = Some(dates::add_months(self.todo_month(), 1));
        cx.notify();
    }

    pub(in crate::workspace) fn show_this_todo_month(
        &mut self,
        _: &ShowThisTodoMonth,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.todos.month = None;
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

    /// The month: its name with the arrows, and under the field its days.
    pub(super) fn render_todo_calendar(
        &self,
        field: AnyElement,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let month = self.todo_month();
        let weeks = dates::month_weeks(month);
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
        let undated = self
            .todos
            .groups
            .iter()
            .flat_map(|group| &group.items)
            .filter(|item| !item.done && item.due.is_none())
            .count();

        let high = f32::from(window.viewport_size().height) - REST;
        let row = (high / weeks.len().max(1) as f32).max(LEAST);
        let room = (((row - AROUND) / ROW).floor() as usize).max(1);

        let frame = self.frame(window, cx);
        let wide =
            f32::from(window.viewport_size().width) - frame.sidebar_width() - frame.list_width();
        let timed = wide >= WITH_TIMES;

        let title = div()
            .flex()
            .items_center()
            .gap(px(2.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_family(SERIF)
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(28.))
                    .line_height(relative(1.18))
                    .text_color(palette.fg)
                    .child(dates::month_label(month)),
            )
            .child(
                step("todo-today", palette)
                    .aria_label("Today")
                    .px(px(8.))
                    .text_size(px(12.))
                    .text_color(palette.secondary)
                    .child("Today")
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(ShowThisTodoMonth), cx);
                    }),
            )
            .child(
                step("todo-previous-month", palette)
                    .aria_label("Previous month")
                    .w(px(26.))
                    .child(icon(Icon::ChevronLeft, 13., palette.secondary))
                    .tooltip(tip::plain("Previous month"))
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(PreviousTodoMonth), cx);
                    }),
            )
            .child(
                step("todo-next-month", palette)
                    .aria_label("Next month")
                    .w(px(26.))
                    .child(icon(Icon::ChevronRight, 13., palette.secondary))
                    .tooltip(tip::plain("Next month"))
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(NextTodoMonth), cx);
                    }),
            );

        let letters = div()
            .flex()
            .pb(px(4.))
            .children(weeks.first().into_iter().flatten().map(|day| {
                div()
                    .flex_1()
                    .px(px(7.))
                    .text_size(px(11.))
                    .text_color(palette.muted)
                    .child(dates::short_day_name(*day))
            }));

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
                        self.render_todo_day(
                            at * 7 + column,
                            day,
                            month,
                            items,
                            (room, timed),
                            palette,
                            cx,
                        )
                    }))
                    .into_any_element()
            })
            .collect();

        let foot = (undated > 0).then(|| {
            let label = match undated {
                1 => "1 todo has no day".to_owned(),
                count => format!("{count} todos have no day"),
            };
            let fg = palette.fg;
            div()
                .id("todos-undated")
                .role(Role::Link)
                .aria_label(SharedString::from(format!("{label}. Show the list")))
                .mt(px(8.))
                .px(px(7.))
                .text_size(px(12.))
                .text_color(palette.muted)
                .cursor_pointer()
                .hover(move |style| style.text_color(fg).underline())
                .child(label)
                .on_click(|_, window, cx| {
                    window.dispatch_action(Box::new(SetTodosAsCalendar { on: false }), cx);
                })
        });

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
            .children(foot)
            .into_any_element()
    }

    /// One day: its number, and what is due.
    #[allow(clippy::too_many_arguments)]
    fn render_todo_day(
        &self,
        at: usize,
        day: Date,
        month: Date,
        items: &[OnDay],
        (room, timed): (usize, bool),
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let today = day == self.today;
        let outside = !dates::same_month(day, month);
        let groups = &self.todos.groups;
        let items: Vec<(&Group, &Item, bool)> = items
            .iter()
            .filter_map(|on| {
                let group = groups.get(on.at.0)?;
                Some((group, group.items.get(on.at.1)?, on.again))
            })
            .collect();
        let (shown, more) = fitting(items.len(), room);
        let said = match items.len() {
            0 => dates::long_date(day),
            1 => format!("{}, 1 todo", dates::long_date(day)),
            count => format!("{}, {count} todos", dates::long_date(day)),
        };
        let number = div()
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
            .child(day.day().to_string());
        let (hover, tint, ring) = (palette.hover, palette.selection, palette.drop_ring_shadow());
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
            .flex()
            .flex_col()
            .when(!at.is_multiple_of(7), |day| {
                day.border_l_1().border_color(palette.hairline)
            })
            .hover(move |style| style.bg(hover))
            .drag_over::<DraggedTodo>(move |style, _, _, _| style.bg(tint).shadow(ring.clone()))
            .on_drop(move |dragged: &DraggedTodo, window, cx| {
                let action = SetTodoDue {
                    note: dragged.note.clone(),
                    line: dragged.line,
                    text: dragged.text.clone(),
                    due: Some(day),
                };
                window.dispatch_action(Box::new(action), cx);
            })
            .on_click(move |_, window, cx| {
                window.dispatch_action(Box::new(AddTodoOn { date: day }), cx);
            })
            .child(div().flex().pb(px(3.)).child(number))
            .children(items[..shown].iter().enumerate().map(|(number, todo)| {
                self.render_todo_on_day(at * 100 + number, *todo, (outside, timed), palette, cx)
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
        (outside, timed): (bool, bool),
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
        let hint = match time.as_ref().filter(|_| !timed) {
            Some(time) => format!("{time} {name} · {}", emoji::shown(&group.title)),
            None => format!("{name} · {}", emoji::shown(&group.title)),
        };
        div()
            .id(("todo-on-day", id))
            .role(Role::Link)
            .aria_label(SharedString::from(said))
            .flex_none()
            .h(px(ROW - 1.))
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
            .children(time.filter(|_| timed).map(|time| {
                div()
                    .flex_none()
                    .text_size(px(11.))
                    .text_color(palette.muted)
                    .child(time)
            }))
            .child(
                div()
                    .min_w_0()
                    .truncate()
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

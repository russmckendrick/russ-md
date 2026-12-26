//! The month calendar, in a popover under the sidebar's Today row, and the foot of the
//! sidebar (the plan, section 3.2 and decisions 28, 30 and 37; the design document,
//! sections 7.1 and 7.12).
//!
//! The calendar shows which days have a daily note from the list of files the window
//! already keeps. It reads nothing from the disk and writes nothing. A click opens the day
//! without creating a past or future note.

use gpui_kit::{
    Animation, AnimationExt, Context, FocusHandle, FontWeight, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Role, StatefulInteractiveElement, Styled, Window, div,
    ease_out_quint, point, px, relative,
};
use russmd_core::dates::{self, Date};

use super::{Workspace, icon};
use crate::actions::{
    CloseCalendar, NextMonth, OpenSettings, PreviousMonth, ShowDay, ShowDays, ShowThisMonth,
    ToggleCalendar,
};
use crate::assets::Icon;
use crate::motion;
use crate::theme::{Palette, SANS};
use crate::tip;

/// The key context of the popover, where `esc` closes it.
pub const CALENDAR_CONTEXT: &str = "Calendar";

/// The popover's place: in line with the sidebar's rows, 2 under the Today row, which is
/// the first of them.
const LEFT: f32 = 12.;
const TOP: f32 = 84.;
const WIDTH: f32 = 228.;

/// The popover while it is open.
pub(super) struct Calendar {
    focus: FocusHandle,
    /// Where the keyboard was, and goes back to.
    back_to: Option<FocusHandle>,
}

impl Workspace {
    /// The chevron on the Today row: opens the calendar, or closes it.
    pub(super) fn toggle_calendar(
        &mut self,
        _: &ToggleCalendar,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.calendar.is_some() {
            self.put_away_calendar(window, cx);
        } else {
            self.open_calendar(window, cx);
        }
    }

    /// Opens the calendar on the month of the day on the sheet, or on this month.
    pub(super) fn open_calendar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let today = self.date_now(cx);
        self.calendar_follows(self.day_on_show().unwrap_or(today));
        self.reveal_sidebar(window, cx);
        // The Today row, which it hangs from, may have been scrolled away.
        self.tree_scroll.set_offset(point(px(0.), px(0.)));
        if self.calendar.is_none() {
            let calendar = Calendar {
                focus: cx.focus_handle(),
                back_to: window.focused(cx),
            };
            calendar.focus.focus(window, cx);
            self.calendar = Some(calendar);
        }
        cx.notify();
    }

    pub(super) fn close_calendar(
        &mut self,
        _: &CloseCalendar,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.put_away_calendar(window, cx);
    }

    /// Closes the calendar. The keyboard goes back to where it was, unless it has gone
    /// somewhere else since.
    pub(super) fn put_away_calendar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(calendar) = self.calendar.take() else {
            return;
        };
        if calendar.focus.is_focused(window) {
            calendar
                .back_to
                .unwrap_or_else(|| self.focus.clone())
                .focus(window, cx);
        }
        cx.notify();
    }

    pub(super) fn previous_month(
        &mut self,
        _: &PreviousMonth,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.month = dates::add_months(self.month, -1);
        cx.notify();
    }

    pub(super) fn next_month(&mut self, _: &NextMonth, _: &mut Window, cx: &mut Context<Self>) {
        self.month = dates::add_months(self.month, 1);
        cx.notify();
    }

    /// A click on the month's name: back to the month that has today in it.
    pub(super) fn show_this_month(
        &mut self,
        _: &ShowThisMonth,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let today = self.date_now(cx);
        self.month = dates::month_of(today);
        cx.notify();
    }

    /// The calendar follows the sheet: a day shown there, with a note or without one,
    /// brings its month into the calendar.
    pub(super) fn calendar_follows(&mut self, day: Date) {
        self.month = dates::month_of(day);
    }

    /// The calendar follows midnight: if it was showing the month
    /// of the day that has just ended, it shows the month of the day that has begun.
    pub(super) fn calendar_at_midnight(&mut self, yesterday: Date, today: Date) {
        if dates::same_month(self.month, yesterday) {
            self.month = dates::month_of(today);
        }
    }

    /// The Settings button at the top of the sidebar, level with the traffic lights and
    /// in line with the right-hand edge of the rows (decision 55 of the plan).
    pub(super) fn render_settings_button(&self, palette: &Palette) -> impl IntoElement + use<> {
        let hover = palette.hover;
        div()
            .id("settings-button")
            .role(Role::Button)
            .aria_label("Settings")
            .absolute()
            .top(px(11.))
            .right(px(8.))
            .size(px(28.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(7.))
            .hover(move |style| style.bg(hover))
            .child(icon(Icon::Settings, 16., palette.secondary))
            .tooltip(tip::keyed("Settings", OpenSettings))
            .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenSettings), cx))
    }

    /// The foot of the sidebar, fixed below the folder tree.
    pub(super) fn render_foot(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(2.))
            // At least 8 clear of the folder tree above.
            .pt(px(8.))
            .children(super::updating::render_update_row(palette, cx))
            .child(self.render_trash_row(palette, cx))
    }

    /// The chevron at the end of the Today row, a button of its own.
    pub(super) fn calendar_chevron(&self, palette: &Palette) -> impl IntoElement + use<> {
        let open = self.calendar.is_some();
        let hover = palette.hover;
        let chevron = div()
            .id("calendar-chevron")
            .role(Role::Button)
            .aria_label("Calendar")
            .aria_expanded(open)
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
            .child(icon(Icon::ChevronDown, 10., palette.muted))
            .on_click(|_, window, cx| {
                cx.stop_propagation();
                window.dispatch_action(Box::new(ToggleCalendar), cx);
            });
        // Over the open calendar it would cover the arrows.
        if open {
            chevron
        } else {
            chevron.tooltip(tip::plain("Show calendar"))
        }
    }

    /// The popover. A click anywhere outside it closes it and does nothing else, as with
    /// a menu.
    pub(super) fn render_calendar(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let calendar = self.calendar.as_ref()?;
        let close = cx.listener(|this, _, window, cx| {
            this.put_away_calendar(window, cx);
            cx.stop_propagation();
        });
        let panel = div()
            .id("calendar")
            .role(Role::Group)
            .aria_label("Calendar")
            .key_context(CALENDAR_CONTEXT)
            .track_focus(&calendar.focus)
            .absolute()
            .left(px(LEFT))
            .top(px(TOP))
            .w(px(WIDTH))
            .p(px(10.))
            .rounded(px(12.))
            .bg(palette.bg)
            .shadow(palette.sheet_shadow())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(self.render_month(palette))
            .child(render_whole_calendar(palette));
        Some(
            div()
                .id("calendar-outside")
                .absolute()
                .inset_0()
                .occlude()
                .on_mouse_down(MouseButton::Left, close)
                .child(panel)
                .with_animation(
                    "calendar-fade",
                    Animation::new(motion::moving(140)).with_easing(ease_out_quint()),
                    |overlay, delta| overlay.opacity(delta),
                ),
        )
    }

    /// The month: its name and arrows, the weekday letters, and four to six weeks of days.
    fn render_month(&self, palette: &Palette) -> impl IntoElement + use<> {
        let on_sheet = self
            .day
            .or_else(|| self.open.as_deref().and_then(|open| self.daily_date(open)));
        let hover = palette.hover;

        let header = div()
            .h(px(28.))
            .flex_none()
            .flex()
            .items_center()
            .pl(px(6.))
            .pr(px(1.))
            .pb(px(6.))
            .child(
                div()
                    .id("calendar-month")
                    .role(Role::Button)
                    .aria_label(dates::month_label(self.month))
                    .aria_description("Shows the month that has today in it")
                    .flex_1()
                    .min_w_0()
                    .font_family(SANS)
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.fg)
                    .child(dates::month_label(self.month))
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(ShowThisMonth), cx)),
            )
            .child(month_arrow(false, palette))
            .child(month_arrow(true, palette));

        let mut letters = div().flex().flex_none().h(px(18.));
        for letter in dates::WEEKDAY_LETTERS {
            letters = letters.child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(10.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.muted)
                    .child(letter),
            );
        }

        let mut weeks = div().flex().flex_col().flex_none().gap(px(1.));
        for (row, week) in dates::month_weeks(self.month).into_iter().enumerate() {
            let mut days = div().flex().flex_none();
            for (column, day) in week.into_iter().enumerate() {
                let today = day == self.today;
                let outside = !dates::same_month(day, self.month);
                let future = day > self.today;
                let has_note = self.daily.contains(&day);
                let shown = on_sheet == Some(day);
                // Today is filled with the accent whatever is on the sheet; another day
                // has the neutral tint while it is the one on the sheet.
                let fill = if today {
                    Some(palette.accent)
                } else if shown {
                    Some(palette.selection)
                } else {
                    None
                };
                let (number, weight) = if today {
                    (palette.bg, FontWeight::SEMIBOLD)
                } else if outside {
                    (palette.muted.opacity(0.5), FontWeight::NORMAL)
                } else if future {
                    (palette.muted, FontWeight::NORMAL)
                } else if has_note {
                    (palette.fg, FontWeight::SEMIBOLD)
                } else {
                    (palette.secondary, FontWeight::NORMAL)
                };
                // The dot marks a day of this month that has a note. Today has none: the
                // fill is its mark.
                let dot = has_note && !today && !outside;
                let label = if has_note {
                    format!("{}, has a note", dates::long_date(day))
                } else {
                    format!("{}, no note", dates::long_date(day))
                };
                let mut circle = div()
                    .id(("calendar-day", row * 7 + column))
                    .role(Role::Button)
                    .aria_label(label)
                    .size(px(26.))
                    .flex_none()
                    .relative()
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.))
                    .line_height(relative(1.))
                    .font_weight(weight)
                    .text_color(number)
                    .child(day.day().to_string())
                    .children(dot.then(|| {
                        div()
                            .absolute()
                            .bottom(px(2.))
                            .size(px(3.))
                            .rounded_full()
                            .bg(palette.muted)
                    }))
                    .on_click(move |_, window, cx| {
                        window.dispatch_action(Box::new(ShowDay { date: day }), cx);
                    });
                circle = match fill {
                    Some(fill) => circle.bg(fill),
                    None => circle.hover(move |style| style.bg(hover)),
                };
                days = days.child(div().flex_1().flex().justify_center().child(circle));
            }
            weeks = weeks.child(days);
        }

        div()
            .flex_none()
            .flex()
            .flex_col()
            .child(header)
            .child(letters)
            .child(weeks)
    }
}

/// The way from here to the calendar on the sheet, which says what is on each day.
fn render_whole_calendar(palette: &Palette) -> impl IntoElement + use<> {
    let hover = palette.hover;
    div()
        .mt(px(8.))
        .pt(px(6.))
        .border_t_1()
        .border_color(palette.hairline)
        .child(
            div()
                .id("whole-calendar")
                .role(Role::Button)
                .aria_label("Open daily calendar")
                .h(px(26.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(7.))
                .text_size(px(12.))
                .text_color(palette.secondary)
                .hover(move |style| style.bg(hover))
                .child("Open daily calendar")
                .on_click(|_, window, cx| window.dispatch_action(Box::new(ShowDays), cx)),
        )
}

/// One of the two arrows beside the month's name.
fn month_arrow(forward: bool, palette: &Palette) -> impl IntoElement + use<> {
    let hover = palette.hover;
    div()
        .id(if forward {
            "next-month"
        } else {
            "previous-month"
        })
        .role(Role::Button)
        .aria_label(if forward {
            "Next month"
        } else {
            "Previous month"
        })
        .size(px(20.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .hover(move |style| style.bg(hover))
        .child(icon(
            if forward {
                Icon::ChevronRight
            } else {
                Icon::ChevronLeft
            },
            11.,
            palette.muted,
        ))
        .tooltip(tip::plain(if forward {
            "Next month"
        } else {
            "Previous month"
        }))
        .on_click(move |_, window, cx| {
            if forward {
                window.dispatch_action(Box::new(NextMonth), cx);
            } else {
                window.dispatch_action(Box::new(PreviousMonth), cx);
            }
        })
}

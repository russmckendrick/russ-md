//! The foot of the sidebar: the Calendar row, the month calendar it expands and minimises,
//! and the Settings row (the plan, section 3.2 and decisions 28 and 30; the design
//! document, sections 7.1 and 7.12).
//!
//! The calendar shows which days have a daily note from the list of files the window
//! already keeps. It reads nothing from the disk and writes nothing. A click opens the day
//! without creating a past or future note.

use gpui_kit::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Role,
    StatefulInteractiveElement, Styled, Window, div, px, relative,
};
use russmd_core::dates::{self, Date};

use super::{RowStyle, Workspace, icon};
use crate::actions::{
    NextMonth, OpenSettings, PreviousMonth, ShowDay, ShowThisMonth, ToggleCalendar,
};
use crate::assets::Icon;
use crate::menu_bar;
use crate::session::Session;
use crate::theme::{Palette, SERIF};
use crate::tip;

impl Workspace {
    /// A click on the Calendar row, and View → Show Calendar: expands the calendar, or
    /// minimises it. The state is kept in the settings.
    pub(super) fn toggle_calendar(
        &mut self,
        _: &ToggleCalendar,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        Session::change(cx, |session| {
            session.settings.show_calendar = !session.settings.show_calendar;
        });
        // The menu item names what it would do next.
        menu_bar::refresh(cx);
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

    /// The foot of the sidebar, fixed below the folder tree.
    pub(super) fn render_foot(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let expanded = Session::global(cx).settings.show_calendar;
        let calendar_row = div()
            .id("calendar-row")
            .role(Role::Button)
            .aria_label("Calendar")
            .aria_expanded(expanded)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .px(px(8.))
            .py(px(6.))
            .rounded(px(7.))
            .text_size(px(13.))
            .text_color(palette.fg)
            // A toggle, not a place to go: it is never the selected row.
            .map_selected(false, palette)
            .child(icon(Icon::Month, 16., palette.secondary))
            .child("Calendar")
            .child(div().ml_auto().child(icon(
                if expanded {
                    Icon::ChevronDown
                } else {
                    Icon::ChevronRight
                },
                10.,
                palette.muted,
            )))
            .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleCalendar), cx));
        let settings_row = div()
            .id("settings-row")
            .role(Role::Button)
            .aria_label("Settings")
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .px(px(8.))
            .py(px(6.))
            .rounded(px(7.))
            .text_size(px(13.))
            .text_color(palette.fg)
            .map_selected(false, palette)
            .child(icon(Icon::Settings, 16., palette.secondary))
            .child("Settings")
            .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenSettings), cx));

        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(2.))
            // At least 8 clear of the folder tree above.
            .pt(px(8.))
            .children(super::updating::render_update_row(palette, cx))
            .child(calendar_row)
            .children(expanded.then(|| self.render_calendar(palette)))
            .child(self.render_trash_row(palette, cx))
            .child(settings_row)
    }

    /// The month: its name and arrows, the weekday letters, and four to six weeks of days.
    fn render_calendar(&self, palette: &Palette) -> impl IntoElement + use<> {
        let on_sheet = self
            .day
            .or_else(|| self.open.as_deref().and_then(|open| self.daily_date(open)));
        let hover = palette.hover;

        let header = div()
            .h(px(24.))
            .flex_none()
            .flex()
            .items_center()
            .pl(px(6.))
            .pr(px(1.))
            .pb(px(5.))
            .child(
                div()
                    .id("calendar-month")
                    .role(Role::Button)
                    .aria_label(dates::month_label(self.month))
                    .aria_description("Shows the month that has today in it")
                    .flex_1()
                    .min_w_0()
                    .font_family(SERIF)
                    .text_size(px(13.5))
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
                    .text_size(px(9.5))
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
                    .size(px(23.))
                    .flex_none()
                    .relative()
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(11.5))
                    .line_height(relative(1.))
                    .font_weight(weight)
                    .text_color(number)
                    .child(day.day().to_string())
                    .children(dot.then(|| {
                        div()
                            .absolute()
                            .bottom(px(1.5))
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
            .pt(px(4.))
            .px(px(3.))
            .pb(px(10.))
            .child(header)
            .child(letters)
            .child(weeks)
    }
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

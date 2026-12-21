//! Today's note, the days either side of it and the week strip (the plan, section 3.2),
//! and a capture that arrives for today's note (section 3.3).
//!
//! Today's note is made the first time it is asked for. Any other day's note is made only
//! when the user asks for it: stepping through the days shows a day that has no note as an
//! empty sheet that offers to start one, so that looking never leaves a file behind.
//!
//! A capture for a note that is open here is typed into the editor, as if the user had
//! typed it at the end of the note, and saved by the note's own save. Unsaved edits are
//! kept, the caret stays where it was, `⌘Z` takes the entry back, and the write is one the
//! app knows it made, so it is never taken for a change from outside. A capture for a note
//! that is not open is written to the file off the main thread.

use std::time::Duration;

use gpui_kit::{
    Animation, AnimationExt, AppContext, Context, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Role, SharedString, StatefulInteractiveElement, Styled, Window, div,
    ease_out_quint, px,
};
use russmd_core::dates::{self, Date, LocalTime};
use russmd_core::settings::Hotkey;
use russmd_core::theme::Status;
use russmd_core::{Result, daily, todo, vault};

use super::{Selection, SheetState, Workspace, icon};
use crate::actions::{
    NextDay, NextWeek, PreviousDay, PreviousWeek, ShowDay, ShowToday, StartDayNote,
};
use crate::assets::Icon;
use crate::document::{self, Outcome};
use crate::hotkeys::Hotkeys;
use crate::motion;
use crate::session::Session;
use crate::theme::{Palette, SERIF};

/// How often the date is looked at, so that the week strip and the dates in the note list
/// are right soon after midnight.
const DATE_CHECK: Duration = Duration::from_secs(10);

/// A capture for a note that is still being read.
pub(super) struct Waiting {
    when: LocalTime,
    typed: String,
    /// Whether it is items for the note's Todo section, or an entry at its end.
    todo: bool,
    told: async_channel::Sender<Outcome>,
}

impl Waiting {
    /// Items for the Todo section of the daily note for the day of `when` (the plan,
    /// section 3.14).
    pub(super) fn todo(
        when: LocalTime,
        typed: String,
        told: async_channel::Sender<Outcome>,
    ) -> Self {
        Waiting {
            when,
            typed,
            todo: true,
            told,
        }
    }

    /// What to put into the note, whose text is `text`, and where. `None` when there is
    /// nothing to add.
    fn insertion(&self, text: &str) -> Option<todo::Insertion> {
        if self.todo {
            todo::insertion(text, &self.typed)
        } else {
            daily::entry(text, self.when, &self.typed).map(|entry| todo::Insertion {
                at: text.len(),
                text: entry,
            })
        }
    }
}

/// The week strip was moved a week with one of its arrows.
#[derive(Clone, Copy)]
pub(super) struct WeekMove {
    /// Counts the moves, so that each one is drawn as a new slide.
    number: u64,
    forward: bool,
}

impl Workspace {
    // ----- The date --------------------------------------------------------------------

    /// The date now. If it is not the one the window was last drawn with, midnight has
    /// passed (or the Mac has been asleep through it) and the window is drawn again:
    /// "Today" is always the current date (the plan, section 3.2).
    pub(super) fn date_now(&mut self, cx: &mut Context<Self>) -> Date {
        let today = Session::global(cx).clock.today();
        if today != self.today {
            self.calendar_at_midnight(self.today, today);
            self.today = today;
            cx.notify();
        }
        today
    }

    /// Looks at the date every few seconds for as long as the window is open.
    pub(super) fn keep_the_date(window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(DATE_CHECK).await;
                if this.update(cx, |this, cx| this.date_now(cx)).is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    /// The day the sheet is about: the one being gone to, the one shown with no note, or
    /// the open daily note's.
    fn day_on_show(&self) -> Option<Date> {
        self.going_to
            .map(|(day, _)| day)
            .or(self.day)
            .or_else(|| self.open.as_deref().and_then(|open| self.daily_date(open)))
    }

    // ----- Going to a day --------------------------------------------------------------

    /// Shows today's note when the app starts, making it if this is the first time it is
    /// needed today.
    pub(super) fn open_today_at_launch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let today = self.date_now(cx);
        self.show_day(today, false, false, window, cx);
    }

    /// "Today" in the sidebar, and `⌘T`: the daily notes in the list, today's on the sheet.
    pub(super) fn show_today(
        &mut self,
        _: &ShowToday,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select(Selection::Today, window, cx);
    }

    /// The same from outside the window: the menu bar while another window is in front.
    pub fn show_today_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.select(Selection::Today, window, cx);
    }

    /// The notes folder this window shows.
    pub fn root(&self) -> &std::path::Path {
        &self.root
    }

    /// Says above the note that a system-wide shortcut could not be taken, once for each
    /// such shortcut, and takes the callout away when that is no longer so.
    pub(super) fn tell_of_hotkeys(&mut self, cx: &mut Context<Self>) {
        for hotkey in Hotkey::ALL {
            let title =
                Hotkeys::problem(hotkey, cx).map(|problem| SharedString::from(problem.title()));
            let told = self
                .hotkeys_told
                .iter()
                .position(|(told, _)| *told == hotkey);
            if told.map(|told| &self.hotkeys_told[told].1) == title.as_ref() {
                continue;
            }
            if let Some(told) = told {
                self.hotkeys_told.remove(told);
            }
            self.callouts
                .retain(|callout| callout.hotkey != Some(hotkey));
            if let Some(title) = title {
                self.call_out(
                    Status::Warning,
                    title.clone(),
                    "Choose another in Settings, under Shortcuts.",
                    None,
                    cx,
                );
                if let Some(callout) = self.callouts.last_mut() {
                    callout.hotkey = Some(hotkey);
                }
                self.hotkeys_told.push((hotkey, title));
            }
            cx.notify();
        }
    }

    /// Today's note with the caret at its end, ready to be typed into: what the
    /// system-wide shortcut asks for.
    pub fn bring_up_today(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let today = self.date_now(cx);
        self.show_day(today, false, true, window, cx);
    }

    pub(super) fn previous_day(
        &mut self,
        _: &PreviousDay,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_day(-1, window, cx);
    }

    pub(super) fn next_day(&mut self, _: &NextDay, window: &mut Window, cx: &mut Context<Self>) {
        self.step_day(1, window, cx);
    }

    /// The day before or after the one on show. From a standalone note, the days are
    /// counted from today.
    fn step_day(&mut self, by: i64, window: &mut Window, cx: &mut Context<Self>) {
        let today = self.date_now(cx);
        let from = self.day_on_show().unwrap_or(today);
        self.show_day(dates::add_days(from, by), false, false, window, cx);
    }

    /// A click on a day in the week strip.
    pub(super) fn show_day_clicked(
        &mut self,
        action: &ShowDay,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.date_now(cx);
        self.show_day(action.date, false, false, window, cx);
    }

    /// `↩` on a day that has no note: make it and start writing.
    pub(super) fn start_day_note(
        &mut self,
        _: &StartDayNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(day) = self.day {
            self.show_day(day, true, true, window, cx);
        }
    }

    /// Shows the daily note for `date`. Today's is made if it is not there, and so is any
    /// day's when `make` says the user asked for it; otherwise a day with no note is shown
    /// as one. `caret` puts the caret at the end of the note, in the edit view.
    ///
    /// The disk is looked at off the main thread. If another day is asked for before the
    /// answer comes, the earlier answer is dropped.
    pub(super) fn show_day(
        &mut self,
        date: Date,
        make: bool,
        caret: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A second request for the same day, made before the first is answered, keeps
        // what the first asked for.
        let caret = caret || self.going_to == Some((date, true));
        self.going_to = Some((date, caret));
        let make = make || date == self.today;
        let folder = self.daily_folder.clone();
        let rel = daily::rel(&folder, date);
        let root = self.root.clone();
        let looked = cx.background_spawn({
            let rel = rel.clone();
            async move {
                if make {
                    daily::ensure(&root, &folder, date).map(|_| true)
                } else {
                    Ok(vault::resolve(&root, &rel)?.is_file())
                }
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let found: Result<bool> = looked.await;
            let _ = this.update_in(cx, |this, window, cx| {
                // Another day was asked for since, or this one has been answered already.
                let Some((_, caret)) = this.going_to.take_if(|(going, _)| *going == date) else {
                    return;
                };
                match found {
                    Ok(true) => {
                        let showing = this.doc.as_ref().is_some_and(|doc| doc.rel == rel);
                        if caret && showing {
                            this.caret_to_end(window, cx);
                        } else if caret {
                            this.focus_on_load = true;
                        }
                        this.show_note(rel, window, cx);
                    }
                    Ok(false) => this.show_day_without_note(date, window, cx),
                    Err(error) => {
                        this.report(&error, cx);
                        // At launch there is nothing on the sheet yet: show what there is.
                        if this.open.is_none() && matches!(this.sheet, SheetState::Loading) {
                            this.open_first_note(window, cx);
                        }
                    }
                }
            });
        })
        .detach();
    }

    /// Shows the sheet for a day that has no note, with the offer to start one.
    fn show_day_without_note(&mut self, date: Date, window: &mut Window, cx: &mut Context<Self>) {
        self.week = None;
        self.calendar_follows(date);
        self.day = Some(date);
        self.close_note(window, cx);
        // `↩` belongs to the sheet now; the keyboard must be in the window for it.
        self.focus.focus(window, cx);
    }

    /// Puts the caret at the end of the open note, in the edit view, with the keyboard.
    fn caret_to_end(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_mode(super::Mode::Edit, window, cx);
        self.editor.update(cx, |editor, cx| {
            let end = editor.value().len();
            editor.set_selected_range(end..end, cx);
            editor.focus(window, cx);
        });
    }

    // ----- The week strip --------------------------------------------------------------

    pub(super) fn previous_week(
        &mut self,
        _: &PreviousWeek,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.move_week(false, cx);
    }

    pub(super) fn next_week(&mut self, _: &NextWeek, _: &mut Window, cx: &mut Context<Self>) {
        self.move_week(true, cx);
    }

    /// Moves the strip a week without changing the note on the sheet. Opening a note or
    /// a day puts the strip back on that note's week.
    fn move_week(&mut self, forward: bool, cx: &mut Context<Self>) {
        self.date_now(cx);
        let shown = self.week_anchor();
        self.week = Some(dates::add_days(shown, if forward { 7 } else { -7 }));
        self.week_move = Some(WeekMove {
            number: self.week_move.map_or(1, |moved| moved.number + 1),
            forward,
        });
        cx.notify();
    }

    /// A day in the week the strip shows: the week it was moved to, the week of the day
    /// on the sheet, or this week.
    fn week_anchor(&self) -> Date {
        self.week
            .or(self.day)
            .or_else(|| self.open.as_deref().and_then(|open| self.daily_date(open)))
            .unwrap_or(self.today)
    }

    /// The seven days of the strip (the design document, section 7.3).
    pub(super) fn render_week(&self, palette: &Palette, compact: bool) -> impl IntoElement + use<> {
        // The day the sheet shows is the one filled in: with the accent if it is today,
        // with the selection tint if it is another day. A standalone note fills none.
        let on_sheet = self
            .day
            .or_else(|| self.open.as_deref().and_then(|open| self.daily_date(open)));
        let mut days = div()
            .flex()
            .flex_none()
            .gap(px(if compact { 0. } else { 4. }));
        for day in dates::week_of(self.week_anchor()) {
            let today = day == self.today;
            let future = day > self.today;
            let shown = on_sheet == Some(day);
            let has_note = self.daily.contains(&day);
            let fill = match (shown, today) {
                (true, true) => Some(palette.accent),
                (true, false) => Some(palette.selection),
                (false, _) => None,
            };
            let number = if shown && today {
                palette.bg
            } else if future {
                palette.muted
            } else {
                palette.fg
            };
            let mut circle = div()
                .size(px(if compact { 24. } else { 30. }))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .font_family(SERIF)
                .text_size(px(15.))
                .font_weight(if future {
                    FontWeight::NORMAL
                } else {
                    FontWeight::SEMIBOLD
                })
                .text_color(number)
                .child(day.day().to_string());
            if let Some(fill) = fill {
                circle = circle.bg(fill);
            }
            let hover = palette.hover;
            days = days.child(
                div()
                    .id(("day", day.day() as usize))
                    .role(Role::Button)
                    .aria_label(dates::long_date(day))
                    .w(px(if compact { 26. } else { 40. }))
                    // A long name beside the strip is cut short; the days keep their width.
                    .flex_none()
                    .relative()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(3.))
                    .pb(px(8.))
                    .rounded(px(8.))
                    .hover(move |style| style.bg(hover))
                    .child(
                        div()
                            .text_size(px(10.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if today { palette.fg } else { palette.muted })
                            .child(dates::short_day_name(day)),
                    )
                    .child(circle)
                    .children(has_note.then(|| {
                        div()
                            .absolute()
                            .bottom(px(1.))
                            .size(px(3.5))
                            .rounded_full()
                            .bg(if today { palette.accent } else { palette.muted })
                    }))
                    .on_click(move |_, window, cx| {
                        window.dispatch_action(Box::new(ShowDay { date: day }), cx);
                    }),
            );
        }

        // The design document, section 9: a 160 ms slide in the direction of travel, and
        // with Reduce Motion a plain fade of 80 ms.
        let moved = self.week_move;
        let still = motion::still();
        let duration = motion::moving(160);
        let travel = match moved {
            Some(moved) if !still => {
                if moved.forward {
                    WEEK_SLIDE
                } else {
                    -WEEK_SLIDE
                }
            }
            _ => 0.,
        };
        div()
            .flex_none()
            .overflow_hidden()
            .child(days.relative().with_animation(
                ("week", moved.map_or(0, |moved| moved.number)),
                Animation::new(duration).with_easing(ease_out_quint()),
                move |days, delta| {
                    if moved.is_none() {
                        // Nothing has moved yet: the strip is simply there.
                        return days;
                    }
                    days.left(px(travel * (1. - delta))).opacity(delta)
                },
            ))
    }

    /// The sheet for a day that has no note: one line, and the key that starts one (the
    /// design document, section 7.9).
    pub(super) fn render_day_without_note(
        &self,
        date: Date,
        palette: &Palette,
    ) -> impl IntoElement + use<> {
        let hover = palette.secondary;
        div()
            .flex_1()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(14.))
            .px(px(48.))
            .text_size(px(13.))
            .text_color(palette.muted)
            .child(format!("No note for {}", dates::long_date(date)))
            .child(
                div()
                    .id("start-day-note")
                    .role(Role::Button)
                    .aria_label("Start this day’s note")
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .hover(move |style| style.text_color(hover))
                    .child("↩")
                    .child("Start it")
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(StartDayNote), cx);
                    }),
            )
    }

    // ----- Captures --------------------------------------------------------------------

    /// Adds what was typed in the capture panel to the daily note for the day of `when`.
    /// What comes back says when it is done, and why not if it could not be.
    pub fn capture(
        &mut self,
        when: LocalTime,
        typed: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> async_channel::Receiver<Outcome> {
        let (told, outcome) = async_channel::bounded(1);
        let capture = Waiting {
            when,
            typed,
            todo: false,
            told,
        };
        self.place(capture, true, window, cx);
        outcome
    }

    /// Captures that were waiting for the open note to be read: place them now. `reading`
    /// says a reading may still be under way, so one for the open note may go on waiting.
    pub(super) fn place_waiting(
        &mut self,
        reading: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for waiting in std::mem::take(&mut self.waiting) {
            self.place(waiting, reading, window, cx);
        }
    }

    pub(super) fn place(
        &mut self,
        capture: Waiting,
        may_wait: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rel = daily::rel(&self.daily_folder, capture.when.date);
        if self.doc.as_ref().is_some_and(|doc| doc.rel == rel) {
            self.type_capture(&capture, window, cx);
            let _ = capture.told.try_send(Ok(()));
        } else if may_wait
            && self.open.as_deref() == Some(rel.as_path())
            && !matches!(self.sheet, SheetState::Problem(_))
        {
            // The note is being read. Writing to its file now could pass the reading;
            // the capture is typed in when the note is here.
            self.waiting.push(capture);
        } else {
            self.write_capture(capture, cx);
        }
    }

    /// Types an entry at the end of the open note, or items into its Todo section, and
    /// saves it.
    fn type_capture(&mut self, capture: &Waiting, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.editor.read(cx).value();
        let Some(insertion) = capture.insertion(&text) else {
            return;
        };
        let at = insertion.at;
        let length = insertion.text.len();
        let end = text.len();
        self.editor.update(cx, |editor, cx| {
            let selection = editor.selected_range();
            let scroll = editor.scroll_y_f64();
            editor.set_selected_range(at..at, cx);
            // Recorded in the editor's history, so `⌘Z` takes the entry back.
            editor.replace(insertion.text, window, cx);
            // The caret and the page stay where the user had them, after what was put
            // in when that was above them.
            let moved = |offset: usize| {
                if offset >= at && at < end {
                    offset + length
                } else {
                    offset
                }
            };
            editor.set_selected_range(moved(selection.start)..moved(selection.end), cx);
            editor.set_scroll_y_f64(scroll, cx);
        });
        self.text_changed(window, cx);
        // An entry is a finished edit: there is no pause in typing to wait for.
        self.save(window, cx);
    }

    /// Adds an entry or items to a note that is not open: written to the file off the
    /// main thread.
    fn write_capture(&mut self, capture: Waiting, cx: &mut Context<Self>) {
        let written = if capture.todo {
            document::todo_to_file(self.root.clone(), capture.when.date, capture.typed, cx)
        } else {
            document::capture_to_file(self.root.clone(), capture.when, capture.typed, cx)
        };
        cx.background_spawn(async move {
            if let Ok(outcome) = written.recv().await {
                let _ = capture.told.try_send(outcome);
            }
        })
        .detach();
    }
}

/// How far the days travel when the strip moves a week.
const WEEK_SLIDE: f32 = 28.;

/// An arrow at either end of the week strip.
pub(super) fn week_arrow(forward: bool, palette: &Palette) -> impl IntoElement + use<> {
    let hover = palette.hover;
    div()
        .id(if forward {
            "next-week"
        } else {
            "previous-week"
        })
        .role(Role::Button)
        .aria_label(if forward {
            "Next week"
        } else {
            "Previous week"
        })
        .size(px(24.))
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
            13.,
            palette.muted,
        ))
        .on_click(move |_, window, cx| {
            if forward {
                window.dispatch_action(Box::new(NextWeek), cx);
            } else {
                window.dispatch_action(Box::new(PreviousWeek), cx);
            }
        })
}

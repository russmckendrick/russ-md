//! The Todo view in the window (the plan, section 3.14): its row in the sidebar under
//! Inbox, the notes it lists in the note list's column, and the page on the sheet with
//! every checkbox item in the notes, a group to a note, and a field that adds to today's.
//!
//! The items come from the index, which reads each note's boxes off the main thread
//! when it reads the note. Ticking one here writes the one character to its note's file,
//! off the main thread, and the next reading of the folder brings the list up to date;
//! until then the tick is shown as asked.

use russmd_core::lang;
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui_kit::{
    Action, AnyElement, App, AppContext, Context, Entity, FontWeight, InteractiveElement,
    IntoElement, MouseButton, MouseDownEvent, ParentElement, Pixels, Role, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Window, canvas,
    component::checkbox::Checkbox,
    component::input::{Input, InputEvent, InputState},
    div,
    prelude::FluentBuilder,
    px, relative,
};
use russmd_core::dates::Date;
use russmd_core::due::{self, When};
use russmd_core::emoji;
use russmd_core::repeat::{self, Every, Followed};
use russmd_core::settings::SidebarRow;
use russmd_core::theme::Status;
use russmd_core::todo::{self, Group, Item, Plan};

use super::{
    SWITCH_INSET, Selection, SheetState, Workspace, daily::Waiting, fixed_row, icon, view_choice,
};
use crate::actions::{
    AddTodo, OpenNote, SetShowDoneTodos, SetTodo, SetTodoDue, SetTodoRepeat, SetTodosAsCalendar,
    ShowDayEntry, ShowTodo,
};
use crate::assets::Icon;
use crate::document::{self, TodoChange};
use crate::menus::{self, Entry};
use crate::motion;
use crate::session::Session;
use crate::theme::{NoteType, Palette, SANS};
use crate::tip;

pub(super) mod month;

const COMPLETE_MS: u64 = 360;
const TICK_END: f32 = super::reading::TICK as f32 / COMPLETE_MS as f32;

/// Keep the presentation independent of saving and re-indexing. A row
/// number alone is unstable when several items are ticked in succession.
struct Completion {
    task: SetTodo,
    start: Option<Instant>,
    progress: f32,
    still: bool,
    row_height: Rc<Cell<Option<Pixels>>>,
    heading_height: Rc<Cell<Option<Pixels>>>,
}

impl Completion {
    fn matches(&self, note: &Path, line: usize, text: &str) -> bool {
        self.task.note == note && self.task.line == line && self.task.text.as_ref() == text
    }

    fn drawn(&self) -> f32 {
        let progress = if self.still || !self.task.done {
            self.progress
        } else {
            (self.progress / TICK_END).min(1.)
        };
        motion::tick_fraction(self.task.done, progress)
    }

    fn advance(&mut self, now: Instant) -> bool {
        if self.progress >= 1. {
            return false;
        }
        let elapsed = now.duration_since(*self.start.get_or_insert(now));
        let duration = motion::lasting(if self.still {
            motion::FADE
        } else if !self.task.done {
            super::reading::TICK
        } else {
            COMPLETE_MS
        });
        // Even if laying out a long list took longer than the hold,
        // present the completed tick once before starting to fade.
        let limit = if self.task.done && !self.still && self.progress < TICK_END {
            0.5
        } else {
            1.
        };
        self.progress = (elapsed.as_secs_f32() / duration.as_secs_f32()).min(limit);
        // A reopened row needs no hold or collapse. Reveal its empty box.
        self.task.done || self.progress < 1.
    }

    /// Hold the tick briefly, then close the space occupied by the row
    /// (including any wrapped lines) or its heading.
    fn dismiss(&self, content: AnyElement, height: &Rc<Cell<Option<Pixels>>>) -> AnyElement {
        let t = if self.still {
            self.progress
        } else {
            ((self.progress - 0.5) * 2.).max(0.)
        };
        let ease = t * t * (3. - 2. * t);
        let height = height.clone();
        let mut clip = div().overflow_hidden().opacity(1. - ease);
        if !self.still
            && let Some(h) = height.get()
        {
            clip = clip.h(h * (1. - ease));
        }
        clip.on_children_prepainted(move |children, _, _| {
            if height.get().is_none()
                && let Some(bounds) = children.first()
            {
                height.set(Some(bounds.size.height));
            }
        })
        .child(content)
        .into_any_element()
    }
}

/// The window's part of the Todo view.
pub(super) struct Todos {
    /// Every note's items, as the last index read them, with any tick made here since.
    pub(super) groups: Arc<Vec<Group>>,
    /// The field at the top of the page that adds to today's todos.
    pub(super) field: Entity<InputState>,
    completing: Vec<Completion>,
    /// A day in the month or the week on the calendar, or `None` for today.
    shown: Option<Date>,
    show_undated: bool,
    _subscriptions: Vec<Subscription>,
}

impl Todos {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let field = cx.new(|cx| {
            InputState::new(window, cx).placeholder(lang::common::add_a_todo_for_today())
        });
        let subscriptions =
            vec![
                cx.subscribe_in(&field, window, |_, _, event: &InputEvent, window, cx| {
                    if let InputEvent::PressEnter { .. } = event {
                        window.dispatch_action(AddTodo.boxed_clone(), cx);
                    }
                }),
            ];
        Todos {
            groups: Arc::default(),
            field,
            completing: Vec::new(),
            shown: None,
            show_undated: false,
            _subscriptions: subscriptions,
        }
    }

    /// Only retire a completion after drawing its final frame. A timer
    /// racing the disk watcher could otherwise hide the task mid-tick.
    pub(super) fn advance(&mut self, visible: bool, window: &Window) {
        if !visible {
            self.completing.clear();
            return;
        }
        if self.completing.is_empty() {
            return;
        }
        let now = Instant::now();
        self.completing.retain_mut(|c| c.advance(now));
        if !self.completing.is_empty() {
            window.request_animation_frame();
        }
    }

    fn completion(&self, group: &Group, item: &Item) -> Option<&Completion> {
        self.completing
            .iter()
            .find(|c| c.task.done == item.done && c.matches(&group.rel, item.line, &item.text))
    }

    /// How many items are not done, in every note.
    pub(super) fn open(&self) -> usize {
        self.groups.iter().map(Group::open).sum()
    }

    /// The groups the page shows: those with an open item, or every one when the items
    /// that are done are shown too.
    fn shown(&self, with_done: bool) -> impl Iterator<Item = &Group> {
        self.groups
            .iter()
            .filter(move |group| with_done || group.open() > 0)
    }

    /// The notes the list shows while the Todo view is on, in the page's order.
    pub(super) fn notes(&self, with_done: bool) -> Vec<PathBuf> {
        self.shown(with_done)
            .map(|group| group.rel.clone())
            .collect()
    }
}

impl Workspace {
    /// The index has been read again: the items are taken from it, and the list is
    /// brought up to date if it is showing them.
    pub(super) fn todos_from_index(&mut self, cx: &mut Context<Self>) {
        self.todos.groups = Arc::new(self.index.todos(&self.library, self.places()));
        crate::reminders::read(self.root.clone(), self.todos.groups.clone(), cx);
        if self.selection == Selection::Todo {
            let library = self.library.clone();
            self.refresh_list(Some(&library), cx);
        }
    }

    /// Whether the Todo view shows the items that are done.
    fn with_done(cx: &App) -> bool {
        Session::global(cx).settings.show_done_todos
    }

    /// The notes the list shows while the Todo view is on, as indices into the library.
    pub(super) fn todo_notes(&self, cx: &App) -> Vec<usize> {
        self.todos
            .notes(Self::with_done(cx))
            .iter()
            .filter_map(|rel| self.library.notes.iter().position(|note| &note.rel == rel))
            .collect()
    }

    // ----- Actions ---------------------------------------------------------------------

    pub(super) fn show_todo(&mut self, _: &ShowTodo, window: &mut Window, cx: &mut Context<Self>) {
        self.show_todo_page(window, cx);
    }

    /// The Todo view: its notes in the list, and the page on the sheet. What was open is
    /// saved and put away first.
    pub fn show_todo_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.select(Selection::Todo, window, cx);
        self.day = None;
        self.going_to = None;
        if self.open.is_some() {
            self.close_note(window, cx);
        }
        self.sheet = SheetState::Todo;
        cx.notify();
    }

    /// The field's `↩`: what was typed goes to the Todo section of today's note, as an
    /// item a line, and the field is emptied. If it cannot be saved, it is put back and
    /// a callout says why.
    pub(super) fn add_todo(&mut self, _: &AddTodo, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.todos.field.read(cx).value().to_string();
        if todo::items(&typed).is_empty() {
            return;
        }
        self.todos
            .field
            .update(cx, |field, cx| field.set_value("", window, cx));
        let when = Session::global(cx).clock.now();
        let saved = self.add_todos(when, typed.clone(), window, cx);
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Err(problem)) = saved.recv().await else {
                return;
            };
            let _ = this.update_in(cx, |this, window, cx| {
                if this.todos.field.read(cx).value().is_empty() {
                    this.todos
                        .field
                        .update(cx, |field, cx| field.set_value(typed, window, cx));
                }
                this.call_out(
                    Status::Error,
                    lang::todos::the_todo_could_not_be_added(),
                    problem,
                    None,
                    cx,
                );
            });
        })
        .detach();
    }

    /// Adds what was typed, an item a line, to the Todo section of the daily note for the
    /// day of `when`. What comes back says when it is done, and why not if it could not
    /// be. The quick add box sends its items here too when this window has the notes
    /// folder, so that a note open here is changed by its own editor.
    pub fn add_todos(
        &mut self,
        when: russmd_core::dates::LocalTime,
        typed: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> async_channel::Receiver<document::Outcome> {
        let (told, outcome) = async_channel::bounded(1);
        self.place(Waiting::todo(when, typed, told), true, window, cx);
        outcome
    }

    /// Ticks an item, or clears it: in the editor when its note is the one open here,
    /// and in its file otherwise.
    pub fn set_todo(&mut self, action: &SetTodo, window: &mut Window, cx: &mut Context<Self>) {
        // Shown as asked at once. The next reading of the folder says what the note holds.
        self.todos
            .completing
            .retain(|c| !c.matches(&action.note, action.line, &action.text));
        let today = self.today;
        let groups = Arc::make_mut(&mut self.todos.groups);
        let found = groups
            .iter_mut()
            .filter(|group| group.rel == action.note)
            .find_map(|group| {
                let place = group.items.iter().position(|item| {
                    item.line == action.line && item.text == action.text.as_ref()
                })?;
                Some((group, place))
            });
        if let Some((group, place)) = found
            && group.items[place].done != action.done
        {
            self.todos.completing.push(Completion {
                task: action.clone(),
                start: None,
                progress: 0.,
                still: motion::still(),
                row_height: Rc::default(),
                heading_height: Rc::default(),
            });
            // The next of one that comes round is written above it, and moves the rest.
            let followed = group.tick(place, action.done, today);
            for c in &mut self.todos.completing {
                if c.task.note != action.note {
                    continue;
                }
                match followed {
                    Some(Followed::Added { line, .. }) if c.task.line >= line => c.task.line += 1,
                    Some(Followed::Removed { line }) if c.task.line > line => c.task.line -= 1,
                    _ => {}
                }
            }
        }
        cx.notify();
        if self
            .doc
            .as_ref()
            .is_some_and(|doc| doc.place.key() == action.note)
            && self.open.as_ref() == Some(&action.note)
        {
            self.set_todo_in_editor(action, window, cx);
            return;
        }
        let written = document::change_todo_in_file(
            self.root.clone(),
            action.note.clone(),
            action.line,
            action.text.to_string(),
            TodoChange::Done(action.done),
            cx,
        );
        self.say_if_not_changed(written, window, cx);
    }

    pub(super) fn set_todo_due(
        &mut self,
        action: &SetTodoDue,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let plan = Plan::Due(action.due);
        self.plan_todo(&action.note, action.line, &action.text, plan, window, cx);
    }

    pub(super) fn set_todo_repeat(
        &mut self,
        action: &SetTodoRepeat,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let plan = Plan::Repeat(action.every);
        self.plan_todo(&action.note, action.line, &action.text, plan, window, cx);
    }

    /// Changes when an item is due: in the editor when its note is the one open here, and in
    /// its file otherwise.
    fn plan_todo(
        &mut self,
        note: &Path,
        line: usize,
        text: &str,
        plan: Plan,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let today = self.today;
        // Shown as asked at once, as a tick is.
        let groups = Arc::make_mut(&mut self.todos.groups);
        if let Some(item) = groups
            .iter_mut()
            .filter(|group| group.rel == note)
            .flat_map(|group| group.items.iter_mut())
            .find(|item| item.line == line && item.text == text)
            && let Some(new) = plan.applied(&item.text, today)
        {
            *item = Item::saying(line, item.done, new);
        }
        cx.notify();
        if self.doc.as_ref().is_some_and(|doc| doc.place.key() == note)
            && self.open.as_deref() == Some(note)
        {
            let before = self.editor.read(cx).value().to_string();
            if let Ok(Some(after)) = todo::planned(&before, text, line, plan, today) {
                self.edit_to(&before, &after, window, cx);
                self.save(window, cx);
            }
            return;
        }
        let written = document::change_todo_in_file(
            self.root.clone(),
            note.to_path_buf(),
            line,
            text.to_owned(),
            TodoChange::Plan(plan),
            cx,
        );
        self.say_if_not_changed(written, window, cx);
    }

    /// Waits for a change to an item's note, and says why if it could not be made.
    fn say_if_not_changed(
        &mut self,
        written: async_channel::Receiver<document::Outcome>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Err(problem)) = written.recv().await else {
                return;
            };
            let _ = this.update_in(cx, |this, _, cx| {
                this.call_out(
                    Status::Error,
                    lang::common::the_todo_could_not_be_changed(),
                    problem,
                    None,
                    cx,
                );
                // What the note holds now, so the page does not show what was not saved.
                this.read_folder_again();
            });
        })
        .detach();
    }

    /// Ticks an item in the open note through its editor, so that `⌘Z` takes it back and
    /// the save is the note's own.
    fn set_todo_in_editor(
        &mut self,
        action: &SetTodo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = self.editor.read(cx).value().to_string();
        let Some(task) = russmd_core::passage::tasks(&text).into_iter().find(|task| {
            task.line == action.line
                && task.text == action.text.as_ref()
                && task.done != action.done
        }) else {
            return;
        };
        let mark = task.marker.start + 1..task.marker.start + 2;
        let ticked = if action.done { "x" } else { " " };
        let after = format!("{}{ticked}{}", &text[..mark.start], &text[mark.end..]);
        if let Some((whole, _)) = repeat::follow(&text, &after, self.today) {
            self.edit_to(&text, &whole, window, cx);
            self.save(window, cx);
            return;
        }
        self.editor.update(cx, |editor, cx| {
            let selection = editor.selected_range();
            editor.set_selected_range(mark, cx);
            editor.replace(ticked, window, cx);
            editor.set_selected_range(selection, cx);
        });
        self.text_changed(window, cx);
        self.save(window, cx);
    }

    // ----- Drawing ---------------------------------------------------------------------

    /// The Todo row in the sidebar, under Inbox, with how many items are not done.
    pub(super) fn render_todo_row(&self, palette: &Palette) -> impl IntoElement + use<> {
        let open = self.todos.open();
        fixed_row(
            SidebarRow::Todo,
            (self.indexed && open > 0).then_some(open),
            self.selection == Selection::Todo,
            palette,
        )
    }

    /// How much there is to do, for the header.
    pub(super) fn todo_summary(&self) -> String {
        let notes = self
            .todos
            .groups
            .iter()
            .filter(|group| group.open() > 0)
            .count();
        match (self.todos.open(), notes) {
            (0, _) => lang::todos::nothing_to_do().to_owned(),
            (1, _) => lang::todos::one_to_do().to_owned(),
            (open, 1) => lang::todos::to_do_in_1_note(open),
            (open, notes) => lang::todos::to_do_in_notes(notes, open),
        }
    }

    /// The choice of showing what is done, in the header where a note has its switch.
    pub(super) fn render_show_done(
        palette: &Palette,
        available: f32,
        cx: &App,
    ) -> impl IntoElement + use<> {
        // The header of the calendar has the most in it: the words go before a control does.
        let label = if available >= 620. {
            Some(lang::todos::show_completed())
        } else if available >= 500. {
            Some(lang::todos::completed())
        } else {
            None
        };
        let with_done = Self::with_done(cx);
        let checkbox = Checkbox::new("show-done-todos")
            .accessibility_label(lang::todos::show_completed())
            .checked(with_done)
            .children(label.map(|label| {
                div()
                    .text_size(px(12.))
                    .text_color(palette.secondary)
                    .child(label)
            }))
            .on_click(|on, window, cx| {
                window.dispatch_action(Box::new(SetShowDoneTodos { on: *on }), cx);
            });
        div()
            .id("show-done")
            .flex_none()
            .ml(px(10.))
            .when(label != Some(lang::todos::show_completed()), |shown| {
                shown.tooltip(tip::plain(lang::todos::show_completed()))
            })
            .child(checkbox)
    }

    /// The choice between the list and the calendar.
    pub(super) fn render_todo_views(palette: &Palette, cx: &App) -> impl IntoElement + use<> {
        let calendar = Session::global(cx).settings.todos_as_calendar;
        let views = [
            ("todos-as-list", lang::common::list(), Icon::Rows, false),
            (
                "todos-as-calendar",
                lang::todos::calendar(),
                Icon::Calendar,
                true,
            ),
        ]
        .map(|(id, label, glyph, on)| {
            let action = SetTodosAsCalendar { on };
            view_choice(id, label, glyph, on == calendar, action, palette)
        });
        div()
            .flex()
            .flex_none()
            .ml(px(10.))
            .p(px(SWITCH_INSET))
            .rounded(px(8.))
            .bg(palette.field)
            .children(views)
    }

    /// The sheet while the Todo view is on: the title, the field that adds to today's, and
    /// the items, a group to a note.
    pub(super) fn render_todo_page(
        &self,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if Session::global(cx).settings.todos_as_calendar {
            let field = self.render_todo_field(12., palette);
            return self.render_todo_calendar(field, palette, window, cx);
        }
        let with_done = Self::with_done(cx);
        let width = NoteType::global(cx).width;
        // What has a day to be done by comes first, by how soon that is, and is not repeated
        // under its note. A row that is being ticked stays where it is until it goes.
        let to_do =
            |group: &Group, item: &Item| !item.done || self.todos.completion(group, item).is_some();
        let dated = todo::dated(&self.todos.groups, self.today, to_do);
        let groups: Vec<(&Group, Vec<&Item>)> = self
            .todos
            .groups
            .iter()
            .map(|group| {
                let items = group.items.iter().filter(|item| {
                    let to_do = to_do(group, item);
                    (with_done || to_do) && !(to_do && item.due.is_some())
                });
                (group, items.collect::<Vec<_>>())
            })
            .filter(|(_, items)| !items.is_empty())
            .collect();
        let title = div()
            .font_family(SANS)
            .font_weight(FontWeight::BOLD)
            .text_size(px(30.))
            .line_height(relative(1.18))
            .text_color(palette.fg)
            .child(lang::common::todo());
        let field = self.render_todo_field(18., palette);

        let first = dated.len();
        let body = if groups.is_empty() && dated.is_empty() {
            div()
                .mt(px(28.))
                .flex()
                .justify_center()
                .text_size(px(13.))
                .text_color(palette.muted)
                .text_center()
                .child(if self.todos.groups.is_empty() {
                    lang::todos::no_todos_yet_add_one_above()
                } else {
                    lang::todos::everything_is_done()
                })
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .children(
                    dated
                        .into_iter()
                        .enumerate()
                        .map(|(at, (when, items))| {
                            self.render_due_section(at, when, &items, palette, cx)
                        })
                        .collect::<Vec<_>>(),
                )
                .children(
                    groups
                        .into_iter()
                        .enumerate()
                        .map(|(at, (group, items))| {
                            self.render_todo_group(
                                first + at,
                                group,
                                &items,
                                with_done,
                                palette,
                                cx,
                            )
                        })
                        .collect::<Vec<_>>(),
                )
                .into_any_element()
        };

        let column = || div().w_full().max_w(px(width)).flex().flex_col();
        div()
            .id("todo-page")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .flex()
                    .justify_center()
                    .pt(px(30.))
                    .px(px(48.))
                    .pb(px(12.))
                    .child(column().child(title).child(field)),
            )
            .child(
                div()
                    .id("todo-tasks")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .items_start()
                    .justify_center()
                    .px(px(48.))
                    .child(column().pb(px(48.)).child(body)),
            )
            .into_any_element()
    }

    /// The field that adds to today's todos, `above` under what is over it.
    fn render_todo_field(&self, above: f32, palette: &Palette) -> AnyElement {
        div()
            .flex_none()
            .mt(px(above))
            .h(px(38.))
            .flex()
            .items_center()
            .px(px(8.))
            .rounded(px(10.))
            .border_1()
            .border_color(palette.hairline)
            .bg(palette.field)
            .child(
                Input::new(&self.todos.field)
                    .aria_label(lang::common::add_a_todo_for_today())
                    .appearance(false)
                    .bordered(false)
                    .text_size(px(14.))
                    .text_color(palette.fg),
            )
            .into_any_element()
    }

    /// The items due by some day: what kind of day, then a row an item, each with its note.
    fn render_due_section(
        &self,
        at: usize,
        when: When,
        items: &[(usize, usize)],
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let groups = &self.todos.groups;
        let items: Vec<(&Group, &Item)> = items
            .iter()
            .filter_map(|(group, item)| {
                let group = groups.get(*group)?;
                Some((group, group.items.get(*item)?))
            })
            .collect();
        let title = div()
            .font_family(SANS)
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(17.))
            .text_color(palette.fg)
            .child(when.label())
            .into_any_element();
        let heading = self.todo_heading(at, title, &items, palette);
        div()
            .flex()
            .flex_col()
            .child(heading)
            .children(
                items
                    .into_iter()
                    .enumerate()
                    .map(|(number, (group, item))| {
                        self.render_todo_row_of(
                            at * 10_000 + number,
                            group,
                            item,
                            true,
                            true,
                            palette,
                            cx,
                        )
                    }),
            )
            .into_any_element()
    }

    /// One note's items: its title, which opens it, then a row an item.
    fn render_todo_group(
        &self,
        at: usize,
        group: &Group,
        items: &[&Item],
        with_done: bool,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = if group.daily == Some(self.today) {
            Some(lang::common::today().to_owned())
        } else {
            place_of(&group.rel)
        };
        let open = OpenNote {
            note: group.rel.clone(),
        };
        let fg = palette.fg;
        let title = div()
            .id(("todo-note", at))
            .role(Role::Link)
            .aria_label(SharedString::from(lang::todos::open_the_note(&group.title)))
            .flex()
            .items_baseline()
            .gap(px(8.))
            .min_w_0()
            .cursor_pointer()
            .child(
                div()
                    .min_w_0()
                    .font_family(SANS)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(17.))
                    .text_color(palette.fg)
                    .truncate()
                    .hover(move |style| style.text_color(fg).underline())
                    .child(emoji::shown(&group.title).into_owned()),
            )
            .children(label.map(|label| {
                div()
                    .flex_none()
                    .text_size(px(12.))
                    .text_color(palette.muted)
                    .child(label)
            }))
            .on_click(move |_, window, cx| window.dispatch_action(open.boxed_clone(), cx))
            .into_any_element();
        let listed: Vec<(&Group, &Item)> = items.iter().map(|item| (group, *item)).collect();
        let heading = if with_done {
            self.todo_heading(at, title, &[], palette)
        } else {
            self.todo_heading(at, title, &listed, palette)
        };
        div()
            .flex()
            .flex_col()
            .child(heading)
            .children(
                listed
                    .into_iter()
                    .enumerate()
                    .map(|(number, (group, item))| {
                        let id = at * 10_000 + number;
                        self.render_todo_row_of(id, group, item, false, !with_done, palette, cx)
                    }),
            )
            .into_any_element()
    }

    /// A heading with its line under it. When the last of the `items` it is over has been
    /// ticked, and they are to go, it goes with the newest tick. Each row can then finish
    /// independently.
    fn todo_heading(
        &self,
        at: usize,
        title: AnyElement,
        items: &[(&Group, &Item)],
        palette: &Palette,
    ) -> AnyElement {
        let heading = div()
            .pt(px(if at == 0 { 14. } else { 32. }))
            .pb(px(6.))
            .child(
                div()
                    .pb(px(6.))
                    .border_b_1()
                    .border_color(palette.hairline)
                    .child(title),
            )
            .into_any_element();
        let going = !items.is_empty() && items.iter().all(|(_, item)| item.done);
        let last = self.todos.completing.iter().rev().find(|c| {
            c.task.done
                && items
                    .iter()
                    .any(|(group, item)| c.matches(&group.rel, item.line, &item.text))
        });
        match last.filter(|_| going) {
            Some(c) => c.dismiss(heading, &c.heading_height),
            None => heading,
        }
    }

    /// One item: its box, what it says and the day it is due. `with_note` adds the note it
    /// is in, where the heading does not say. A row that is ticked `goes` once it has been
    /// seen to be.
    #[allow(clippy::too_many_arguments)]
    fn render_todo_row_of(
        &self,
        id: usize,
        group: &Group,
        item: &Item,
        with_note: bool,
        goes: bool,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let completion = self.todos.completion(group, item);
        let set = SetTodo {
            note: group.rel.clone(),
            line: item.line,
            text: item.text.clone().into(),
            done: !item.done,
        };
        let shown = if item.shown.is_empty() {
            item.text.clone()
        } else {
            item.shown.clone()
        };
        let at = ShowDayEntry {
            note: group.rel.clone(),
            line: item.line,
        };
        // As on the calendar: its words go to it in its note.
        let text = div()
            .id(("todo-words", id))
            .role(Role::Link)
            .aria_label(SharedString::from(lang::todos::go_to(&shown)))
            .cursor_pointer()
            .on_click(move |_, window, cx| window.dispatch_action(at.boxed_clone(), cx))
            .min_w_0()
            .text_size(px(15.))
            .line_height(relative(1.5))
            .text_color(if item.done { palette.muted } else { palette.fg });
        let text = if item.done { text.line_through() } else { text };
        let mut check = div().relative().flex_none().child(
            Checkbox::new(("todo", id))
                .accessibility_label(SharedString::from(shown.clone()))
                .checked(item.done)
                .on_click(move |_, window, cx| window.dispatch_action(set.boxed_clone(), cx)),
        );
        if let Some(c) = completion {
            let (fill, stroke) = (palette.accent, palette.bg);
            let still = c.still;
            let tick = c.drawn();
            check = check.child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, _| {
                        super::reading::paint_tick(bounds, tick, still, fill, stroke, window);
                    },
                )
                .absolute()
                .inset_0()
                .size_full(),
            );
        }
        let named: SharedString = format!("todo-row-{id}").into();
        let note = with_note.then(|| {
            let open = OpenNote {
                note: group.rel.clone(),
            };
            let fg = palette.fg;
            div()
                .id(("todo-from", id))
                .role(Role::Link)
                .aria_label(SharedString::from(lang::todos::open_the_note(&group.title)))
                .cursor_pointer()
                .text_size(px(12.))
                .text_color(palette.muted)
                .hover(move |style| style.text_color(fg).underline())
                .child(emoji::shown(&group.title).into_owned())
                .on_click(move |_, window, cx| window.dispatch_action(open.boxed_clone(), cx))
        });
        let entries = todo_menu(&group.rel, item, self.today);
        let row = div()
            .id(("todo-item", id))
            .group(named.clone())
            .flex()
            .items_start()
            .gap(px(10.))
            .py(px(3.))
            .child(div().flex_none().pt(px(3.)).child(check))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(text.child(shown))
                    .children(note),
            )
            .children((!item.done).then(|| self.render_due(id, group, item, named, palette)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |_, event: &MouseDownEvent, window, cx| {
                    menus::show(entries(), event.position, window, cx);
                }),
            )
            .into_any_element();
        match completion {
            Some(c) if goes && item.done => c.dismiss(row, &c.row_height),
            _ => row,
        }
    }

    /// The day an item is due, at the end of its row, which opens the menu that changes it.
    /// An item with no day has a calendar there while the pointer is on its row.
    fn render_due(
        &self,
        id: usize,
        group: &Group,
        item: &Item,
        row: SharedString,
        palette: &Palette,
    ) -> impl IntoElement + use<> {
        let entries = due_menu(&group.rel, item, self.today);
        let (hover, today) = (palette.hover, self.today);
        let late = palette.status(Status::Warning).mark;
        let button = div()
            .id(("todo-due", id))
            .role(Role::Button)
            .flex_none()
            .h(px(22.))
            .px(px(6.))
            .flex()
            .items_center()
            .rounded(px(6.))
            .text_size(px(12.))
            .hover(move |style| style.bg(hover))
            .on_click(move |event, window, cx| {
                menus::show(entries(), event.position(), window, cx);
            });
        match item.due {
            Some(date) => {
                let label = item.due_label(today).unwrap_or_default();
                let every = item.every.map(Every::label);
                let said = every
                    .iter()
                    .fold(lang::todos::due_on(&label), |said, every| {
                        format!("{said}, {every}")
                    });
                button
                    .aria_label(SharedString::from(lang::todos::change_the_day(&said)))
                    .gap(px(5.))
                    .children(
                        every
                            .is_some()
                            .then(|| icon(Icon::Repeat, 11., palette.secondary)),
                    )
                    .when_some(every, |button, every| {
                        button.tooltip(tip::words(every.into()))
                    })
                    .text_color(if When::of(date, today) == When::Overdue {
                        late
                    } else {
                        palette.secondary
                    })
                    .child(label)
            }
            None => button
                .aria_label(lang::todos::give_it_a_day_it_is())
                .opacity(0.)
                .group_hover(row, |style| style.opacity(1.))
                .tooltip(tip::plain(lang::todos::due_date()))
                .child(icon(Icon::Calendar, 14., palette.secondary)),
        }
    }
}

/// The menu that says when an item is due, and how often it comes round.
/// The menu of a todo, in the list and on the calendar: ticking it, going to it, and when it
/// is due unless it is done.
fn todo_menu(note: &Path, item: &Item, today: Date) -> impl Fn() -> Vec<Entry> + use<> {
    let tick = SetTodo {
        note: note.to_path_buf(),
        line: item.line,
        text: item.text.clone().into(),
        done: !item.done,
    };
    let at = ShowDayEntry {
        note: note.to_path_buf(),
        line: item.line,
    };
    let when = (!item.done).then(|| due_menu(note, item, today));
    move || {
        let label = if tick.done {
            lang::common::mark_as_done()
        } else {
            lang::todos::mark_as_not_done()
        };
        let mut entries = vec![
            Entry::item(label, tick.clone()),
            Entry::item(lang::common::open_note(), at.clone()),
        ];
        if let Some(when) = &when {
            entries.push(Entry::Separator);
            entries.extend(when());
        }
        entries
    }
}

fn due_menu(note: &Path, item: &Item, today: Date) -> impl Fn() -> Vec<Entry> + use<> {
    let set = SetTodoDue {
        note: note.to_path_buf(),
        line: item.line,
        text: item.text.clone().into(),
        due: None,
    };
    let (now, every) = (item.due, item.every);
    let again = SetTodoRepeat {
        note: set.note.clone(),
        line: set.line,
        text: set.text.clone(),
        every: None,
    };
    move || {
        let mut entries: Vec<Entry> = due::choices(today)
            .into_iter()
            .map(|(name, date)| {
                let action = SetTodoDue {
                    due: Some(date),
                    ..set.clone()
                };
                Entry::ticked(lang::todos::due_named(&name), now == Some(date), action)
            })
            .collect();
        entries.push(Entry::Separator);
        let mut often: Vec<Entry> = vec![
            Entry::ticked(lang::todos::never(), every.is_none(), again.clone()),
            Entry::Separator,
        ];
        // One that was written and is not in the list is shown as it is.
        let written = every.filter(|every| !Every::CHOICES.contains(every));
        often.extend(Every::CHOICES.into_iter().chain(written).map(|choice| {
            let action = SetTodoRepeat {
                every: Some(choice),
                ..again.clone()
            };
            Entry::ticked(menu_case(&choice.label()), every == Some(choice), action)
        }));
        entries.push(Entry::submenu(lang::todos::repeat(), often));
        if now.is_some() {
            entries.push(Entry::Separator);
            entries.push(Entry::item(lang::todos::no_due_date(), set.clone()));
        }
        entries
    }
}

/// `Every 2 weeks` as a menu has it: `Every 2 Weeks`.
fn menu_case(label: &str) -> String {
    label
        .split(' ')
        .map(|word| {
            let mut letters = word.chars();
            letters
                .next()
                .map(|first| first.to_uppercase().chain(letters).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The folder a note is in, as the meta line of a note's row puts it: `Work / Clients`.
/// `None` for a note at the top of the notes folder.
fn place_of(rel: &Path) -> Option<String> {
    let parts: Vec<String> = rel
        .parent()?
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();
    (!parts.is_empty()).then(|| parts.join(" / "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn animation(done: bool, still: bool) -> Completion {
        Completion {
            task: SetTodo {
                note: "Today.md".into(),
                line: 7,
                text: "Water plants".into(),
                done,
            },
            start: None,
            progress: 0.,
            still,
            row_height: Rc::default(),
            heading_height: Rc::default(),
        }
    }

    #[test]
    fn reopening_reverses_the_stroke_or_fade_without_dismissing_the_row() {
        for still in [false, true] {
            let mut c = animation(false, still);
            let now = Instant::now();
            assert!(c.advance(now));
            assert_eq!(c.drawn(), 1.);
            assert!(c.advance(now + motion::lasting(super::super::reading::TICK / 2)));
            assert_eq!(c.drawn(), 0.5);
            assert!(!c.advance(now + motion::lasting(super::super::reading::TICK)));
            assert_eq!(c.drawn(), 0.);
        }
    }

    #[test]
    fn a_late_frame_still_shows_the_tick_before_retiring_the_row() {
        let mut c = animation(true, false);
        let now = Instant::now();
        let late = now + motion::lasting(COMPLETE_MS * 2);
        assert!(c.advance(now));
        assert!(c.advance(late));
        assert_eq!(c.progress, 0.5);
        assert!(c.advance(late));
        assert_eq!(c.progress, 1.);
        assert!(!c.advance(late));
        assert!(c.matches(Path::new("Today.md"), 7, "Water plants"));
        assert!(!c.matches(Path::new("Today.md"), 8, "Water plants"));
        assert!(!c.matches(Path::new("Today.md"), 7, "Buy milk"));
    }
}

//! The Todo view in the window (the plan, section 3.14): its row in the sidebar under
//! Inbox, the notes it lists in the note list's column, and the page on the sheet with
//! every checkbox item in the notes, a group to a note, and a field that adds to today's.
//!
//! The items come from the index, which reads each note's boxes off the main thread
//! when it reads the note. Ticking one here writes the one character to its note's file,
//! off the main thread, and the next reading of the folder brings the list up to date;
//! until then the tick is shown as asked.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::{
    Action, AnyElement, App, AppContext, Context, Entity, FontWeight, InteractiveElement,
    IntoElement, ParentElement, Role, SharedString, StatefulInteractiveElement, Styled,
    Subscription, Window,
    component::checkbox::Checkbox,
    component::input::{Input, InputEvent, InputState},
    div, px, relative,
};
use russmd_core::theme::Status;
use russmd_core::todo::{self, Group};

use super::{Selection, SheetState, Workspace, daily::Waiting, nav_row};
use crate::actions::{AddTodo, OpenNote, SetShowDoneTodos, SetTodo, ShowTodo};
use crate::assets::Icon;
use crate::document;
use crate::session::Session;
use crate::theme::{NoteType, Palette, SERIF};

/// The window's part of the Todo view.
pub(super) struct Todos {
    /// Every note's items, as the last index read them, with any tick made here since.
    pub(super) groups: Arc<Vec<Group>>,
    /// The field at the top of the page that adds to today's todos.
    field: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl Todos {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let field = cx.new(|cx| InputState::new(window, cx).placeholder("Add a todo for today"));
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
            _subscriptions: subscriptions,
        }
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
        self.todos.groups = Arc::new(self.index.todos(&self.library, &self.daily_folder));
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
                    "The todo could not be added",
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
    pub(super) fn set_todo(
        &mut self,
        action: &SetTodo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Shown as asked at once. The next reading of the folder says what the note holds.
        let groups = Arc::make_mut(&mut self.todos.groups);
        if let Some(item) = groups
            .iter_mut()
            .filter(|group| group.rel == action.note)
            .flat_map(|group| group.items.iter_mut())
            .find(|item| item.line == action.line && item.text == action.text.as_ref())
        {
            item.done = action.done;
        }
        cx.notify();
        if self.doc.as_ref().is_some_and(|doc| doc.rel == action.note)
            && self.open.as_ref() == Some(&action.note)
        {
            self.set_todo_in_editor(action, window, cx);
            return;
        }
        let written = document::set_todo_in_file(
            self.root.clone(),
            action.note.clone(),
            action.line,
            action.text.to_string(),
            action.done,
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Err(problem)) = written.recv().await else {
                return;
            };
            let _ = this.update_in(cx, |this, _, cx| {
                this.call_out(
                    Status::Error,
                    "The todo could not be changed",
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
        self.editor.update(cx, |editor, cx| {
            let selection = editor.selected_range();
            editor.set_selected_range(mark, cx);
            editor.replace(if action.done { "x" } else { " " }, window, cx);
            editor.set_selected_range(selection, cx);
        });
        self.text_changed(window, cx);
        self.save(window, cx);
    }

    // ----- Drawing ---------------------------------------------------------------------

    /// The Todo row in the sidebar, under Inbox, with how many items are not done.
    pub(super) fn render_todo_row(&self, palette: &Palette) -> impl IntoElement + use<> {
        let open = self.todos.open();
        nav_row(
            "todo-row",
            Icon::Todo,
            "Todo",
            (self.indexed && open > 0).then_some(open),
            self.selection == Selection::Todo,
            Box::new(ShowTodo),
            palette,
        )
    }

    /// The sheet while the Todo view is on: the title, the choice of showing what is
    /// done, the field that adds to today's, and the items, a group to a note.
    pub(super) fn render_todo_page(&self, palette: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let with_done = Self::with_done(cx);
        let width = NoteType::global(cx).width;
        let groups: Vec<&Group> = self.todos.shown(with_done).collect();
        let open = self.todos.open();
        let notes_with_open = self
            .todos
            .groups
            .iter()
            .filter(|group| group.open() > 0)
            .count();

        let show_done = Checkbox::new("show-done-todos")
            .accessibility_label("Show completed")
            .checked(with_done)
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(palette.secondary)
                    .child("Show completed"),
            )
            .on_click(|on, window, cx| {
                window.dispatch_action(Box::new(SetShowDoneTodos { on: *on }), cx);
            });
        let header = div()
            .flex()
            .items_end()
            .gap(px(12.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .font_family(SERIF)
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(32.))
                    .line_height(relative(1.18))
                    .text_color(palette.fg)
                    .child("Todo"),
            )
            .child(div().flex_none().pb(px(6.)).child(show_done));
        let summary = div()
            .mt(px(4.))
            .text_size(px(12.5))
            .text_color(palette.muted)
            .child(match (open, notes_with_open) {
                (0, _) => "Nothing to do".to_owned(),
                (1, _) => "1 to do".to_owned(),
                (open, 1) => format!("{open} to do, in 1 note"),
                (open, notes) => format!("{open} to do, in {notes} notes"),
            });
        let field = div()
            .mt(px(18.))
            .h(px(34.))
            .flex()
            .items_center()
            .px(px(4.))
            .rounded(px(8.))
            .bg(palette.field)
            .child(
                Input::new(&self.todos.field)
                    .aria_label("Add a todo for today")
                    .appearance(false)
                    .bordered(false)
                    .text_size(px(14.))
                    .text_color(palette.fg),
            );

        let body = if groups.is_empty() {
            div()
                .mt(px(40.))
                .flex()
                .justify_center()
                .text_size(px(13.))
                .text_color(palette.muted)
                .text_center()
                .child(if self.todos.groups.is_empty() {
                    "No todos yet. Add one above, or write - [ ] in any note"
                } else {
                    "Everything is done"
                })
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .children(
                    groups
                        .into_iter()
                        .enumerate()
                        .map(|(at, group)| self.render_todo_group(at, group, with_done, palette)),
                )
                .into_any_element()
        };

        div()
            .id("todo-page")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            // Keep the column at its content height so the scroll area
            // measures all the tasks, including those below the window.
            .items_start()
            .justify_center()
            .pt(px(30.))
            .px(px(48.))
            .child(
                div()
                    .w_full()
                    .max_w(px(width))
                    .flex()
                    .flex_col()
                    .pb(px(48.))
                    .child(header)
                    .child(summary)
                    .child(field)
                    .child(body),
            )
            .into_any_element()
    }

    /// One note's items: its title, which opens it, then a row an item.
    fn render_todo_group(
        &self,
        at: usize,
        group: &Group,
        with_done: bool,
        palette: &Palette,
    ) -> AnyElement {
        let label = if group.daily == Some(self.today) {
            Some("Today".to_owned())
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
            .aria_label(SharedString::from(format!("Open {}", group.title)))
            .flex()
            .items_baseline()
            .gap(px(8.))
            .min_w_0()
            .cursor_pointer()
            .child(
                div()
                    .min_w_0()
                    .font_family(SERIF)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(17.))
                    .text_color(palette.fg)
                    .truncate()
                    .hover(move |style| style.text_color(fg).underline())
                    .child(group.title.clone()),
            )
            .children(label.map(|label| {
                div()
                    .flex_none()
                    .text_size(px(12.))
                    .text_color(palette.muted)
                    .child(label)
            }))
            .on_click(move |_, window, cx| window.dispatch_action(open.boxed_clone(), cx));
        let items = group
            .items
            .iter()
            .filter(|item| with_done || !item.done)
            .enumerate()
            .map(|(number, item)| {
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
                let text = div()
                    .min_w_0()
                    .text_size(px(15.))
                    .line_height(relative(1.5))
                    .text_color(if item.done { palette.muted } else { palette.fg });
                let text = if item.done { text.line_through() } else { text };
                div()
                    .flex()
                    .items_start()
                    .gap(px(10.))
                    .py(px(3.))
                    .child(
                        div().flex_none().pt(px(3.)).child(
                            Checkbox::new(("todo", at * 10_000 + number))
                                .accessibility_label(SharedString::from(shown.clone()))
                                .checked(item.done)
                                .on_click(move |_, window, cx| {
                                    window.dispatch_action(set.boxed_clone(), cx);
                                }),
                        ),
                    )
                    .child(text.child(shown))
            });
        div()
            .mt(px(26.))
            .pb(px(6.))
            .flex()
            .flex_col()
            .child(
                div()
                    .pb(px(6.))
                    .mb(px(6.))
                    .border_b_1()
                    .border_color(palette.hairline)
                    .child(title),
            )
            .children(items)
            .into_any_element()
    }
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

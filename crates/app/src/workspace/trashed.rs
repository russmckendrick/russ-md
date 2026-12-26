//! The Trash in the window (the plan, section 3.5): its row at the foot of the sidebar,
//! the list of what is in it, and the sheet that shows one thing from it with Put Back
//! and Delete Now. The Trash itself, in the folder the app keeps its state in, is
//! `russmd_core::deleted`.
//!
//! Nothing leaves the Trash unless the user deletes it there or empties it, and each of
//! those asks first, in the system's own alert.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gpui_kit::{
    Action, AnyElement, AppContext, Context, Entity, FontWeight, InteractiveElement, IntoElement,
    ListOffset, MouseButton, MouseDownEvent, ParentElement, PromptButton, PromptLevel, Role,
    SharedString, StatefulInteractiveElement, Styled, Window,
    base::text::{MarkdownExtensions, TextView, TextViewState},
    div, px, relative,
};
use russmd_core::deleted::{Entry, Trash};
use russmd_core::history::{self, By};
use russmd_core::{dates, library, reading};

use super::saved::{DraggedCollection, DraggedLink};
use super::{
    DraggedFolder, DraggedNotes, RowStyle, Selection, SheetState, Workspace, columns, icon, nav_row,
};
use crate::actions::{
    DeleteNow, EmptyTrash, OpenNote, PutBack, ShowTrash, ShowTrashed, TrashFolder, TrashNotes,
};
use crate::assets::Icon;
use crate::folders;
use crate::menus::{self, Entry as MenuEntry};
use crate::notices::{self, Answer, Level};
use crate::reader::{self, Diagrams, NoteFolder};
use crate::session::Session;
use crate::settings_window::counted;
use crate::theme::{NoteType, Palette, SANS, SERIF};
use crate::versions;

/// What the sheet says when nothing in the Trash is on it.
const NOTHING_SHOWN: &str = "No note selected";
/// What a deletion from the Trash cannot be.
const FOR_GOOD: &str = "This can’t be undone.";

/// The window's part of the Trash.
pub(super) struct Trashed {
    bin: Trash,
    /// What is in the Trash from this notes folder, the latest first, as last read.
    pub(super) entries: Arc<Vec<Entry>>,
    /// The entry on the sheet, by its id.
    pub(super) shown: Option<String>,
    /// The note on the sheet, rendered.
    view: Entity<TextViewState>,
    /// Where its images are, for the plugin that draws them.
    folder: NoteFolder,
    extensions: MarkdownExtensions,
    /// The entry whose text the view has, and the diagram theme it was drawn in.
    drawn: Option<(String, u64)>,
    /// Which reading of the Trash, and of a note in it, is the latest.
    listing: u64,
    preview: u64,
}

impl Trashed {
    pub(super) fn new(cx: &mut Context<Workspace>) -> Self {
        let data_dir = Session::global(cx).data_dir.clone();
        let view = cx.new(|cx| TextViewState::markdown("", cx));
        let folder = NoteFolder::default();
        let extensions = reader::extensions(
            &Diagrams::painter(cx),
            &folder,
            Palette::global(cx).marker(),
        );
        Trashed {
            bin: Trash::new(&data_dir),
            entries: Arc::default(),
            shown: None,
            view,
            folder,
            extensions,
            drawn: None,
            listing: 0,
            preview: 0,
        }
    }

    /// The Trash itself, for a job off the main thread.
    pub(super) fn bin(&self) -> Trash {
        self.bin.clone()
    }

    fn entry(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    fn shown_entry(&self) -> Option<&Entry> {
        self.shown.as_deref().and_then(|id| self.entry(id))
    }

    /// The entry to show once `id` has gone: the one after it in the list, or the one
    /// before.
    fn after(&self, id: &str) -> Option<String> {
        let at = self.entries.iter().position(|entry| entry.id == id)?;
        self.entries
            .get(at + 1)
            .or_else(|| at.checked_sub(1).and_then(|at| self.entries.get(at)))
            .map(|entry| entry.id.clone())
    }
}

/// The time it is now, as the app's clock has it, for the record of a deletion.
pub(super) fn moment(cx: &gpui_kit::App) -> SystemTime {
    let seconds = Session::global(cx).clock.seconds();
    UNIX_EPOCH + Duration::from_secs(u64::try_from(seconds).unwrap_or_default())
}

/// When an entry was deleted, as the note list writes a date: "Today, 14:32".
fn deleted_label(entry: &Entry, today: dates::Date) -> String {
    dates::local(entry.deleted)
        .map(|when| dates::relative_label(when, today))
        .unwrap_or_default()
}

/// A date label from [`deleted_label`] as it reads inside a sentence: "today, 14:32" and
/// "yesterday" take a small letter; a day's or a month's name keeps its capital.
fn in_a_sentence(label: &str) -> String {
    for word in ["Today", "Yesterday"] {
        if let Some(rest) = label.strip_prefix(word) {
            return format!("{}{rest}", word.to_lowercase());
        }
    }
    label.to_owned()
}

/// The folder something was in, as words: "Work / Projects", or "Notes folder" for the
/// top of the notes folder, as the Move To menu names it.
fn place_of(rel: &Path) -> String {
    let parts: Vec<String> = rel
        .parent()
        .into_iter()
        .flat_map(Path::components)
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();
    if parts.is_empty() {
        "Notes folder".to_owned()
    } else {
        parts.join(" / ")
    }
}

/// [`place_of`] as it reads inside a sentence: "the notes folder" for the top of it.
fn place_in_a_sentence(rel: &Path) -> String {
    match rel.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => place_of(rel),
        _ => "the notes folder".to_owned(),
    }
}

/// How many notes a folder in the Trash holds, or links if it was a collection, as words.
fn notes_in(count: usize, links: bool) -> String {
    match (count, links) {
        (0, false) => "No notes".to_owned(),
        (0, true) => "No links".to_owned(),
        (count, false) => counted(count, "note", "notes"),
        (count, true) => counted(count, "link", "links"),
    }
}

impl Workspace {
    // ----- Reading the Trash -----------------------------------------------------------

    /// Reads what is in the Trash again, off the main thread.
    pub(super) fn load_trash(&mut self, cx: &mut Context<Self>) {
        let bin = self.trashed.bin();
        let root = self.root.clone();
        self.trashed.listing += 1;
        let listing = self.trashed.listing;
        let read = cx.background_spawn(async move { bin.list(&root) });
        cx.spawn(async move |this, cx| {
            let (entries, problems) = read.await;
            let _ = this.update(cx, |this, cx| {
                if this.trashed.listing != listing {
                    return;
                }
                for problem in &problems {
                    eprintln!("russmd: {problem}");
                }
                this.trashed.entries = Arc::new(entries);
                let entries = this.trashed.entries.clone();
                this.filing
                    .only_in_trash(|id| entries.iter().any(|entry| entry.id == id));
                // What was on the sheet may have gone.
                if this.trashed.shown.is_some() && this.trashed.shown_entry().is_none() {
                    this.leave_trash();
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Takes what was shown from the Trash off the sheet.
    pub(super) fn leave_trash(&mut self) {
        if self.trashed.shown.take().is_some() && matches!(self.sheet, SheetState::Trashed) {
            self.sheet = SheetState::Empty(NOTHING_SHOWN.into());
        }
    }

    // ----- Actions ---------------------------------------------------------------------

    pub(super) fn show_trash(
        &mut self,
        _: &ShowTrash,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select(Selection::Trash, window, cx);
        self.load_trash(cx);
    }

    /// Shows something in the Trash on the sheet. The note that was open is saved and put
    /// away first.
    pub(super) fn show_trashed(
        &mut self,
        action: &ShowTrashed,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.trashed.entry(&action.id).is_none() {
            return;
        }
        if self.selection != Selection::Trash {
            self.selection = Selection::Trash;
            self.refresh_list(None, cx);
        }
        if self.open.is_some() || self.day.is_some() {
            self.day = None;
            self.close_note(window, cx);
        }
        self.trashed.shown = Some(action.id.clone());
        self.sheet = SheetState::Trashed;
        self.draw_trashed(cx);
        cx.notify();
    }

    pub(super) fn put_back(
        &mut self,
        action: &PutBack,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(entry) = self.trashed.entry(&action.id).cloned() else {
            return;
        };
        let bin = self.trashed.bin();
        let root = self.root.clone();
        let history = versions::of(&root, cx);
        let next = self.trashed.after(&entry.id);
        let id = entry.id.clone();
        self.run(
            window,
            cx,
            false,
            move || history::writing(&history, By::You, || bin.put_back(&root, &id)),
            move |this, back, window, cx| {
                // Put back where it was, it goes without saying, as it does in the Finder.
                // Put back under another name, it is said, since it would not be found
                // where it is looked for.
                if back.rel.file_name() != entry.rel.file_name() {
                    this.say_put_back_as(&entry.title, &back.rel, entry.folder, cx);
                }
                for problem in &back.problems {
                    this.report(problem, cx);
                }
                this.details_come_back(&entry.id, &back.rel, cx);
                this.disk_changed();
                this.gone_from_trash(&entry.id, next, window, cx);
            },
        );
    }

    /// Says that what was called `title` is now at `rel`, its own name having been taken.
    pub(super) fn say_put_back_as(
        &self,
        title: &str,
        rel: &Path,
        folder: bool,
        cx: &mut Context<Self>,
    ) {
        let place = place_in_a_sentence(rel);
        let name = rel
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        let note = (!folder).then(|| rel.to_path_buf());
        let answers: &[Answer] = if note.is_some() {
            &[Answer::Default("OK"), Answer::Other("Open")]
        } else {
            &[]
        };
        notices::alert(
            Level::Info,
            format!("“{title}” was put back as “{name}”"),
            format!("Its name had been taken, so it is in {place} as “{name}”."),
            answers,
            cx,
            move |chosen, cx| {
                if let (1, Some(note)) = (chosen, note) {
                    cx.dispatch_action(&OpenNote { note });
                }
            },
        );
    }

    pub(super) fn delete_now(
        &mut self,
        action: &DeleteNow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(entry) = self.trashed.entry(&action.id).cloned() else {
            return;
        };
        let (message, detail) = if entry.folder {
            (
                format!("Delete the folder “{}” now?", entry.title),
                match entry.notes {
                    0 => format!("It will be deleted immediately. {FOR_GOOD}"),
                    1 => format!("It and the note in it will be deleted immediately. {FOR_GOOD}"),
                    count => format!(
                        "It and the {count} notes in it will be deleted immediately. {FOR_GOOD}"
                    ),
                },
            )
        } else {
            (
                format!("Delete “{}” now?", entry.title),
                format!("It will be deleted immediately. {FOR_GOOD}"),
            )
        };
        let id = entry.id;
        self.confirm(
            &message,
            &detail,
            "Delete",
            window,
            cx,
            move |this, window, cx| {
                let bin = this.trashed.bin();
                let next = this.trashed.after(&id);
                this.run(
                    window,
                    cx,
                    false,
                    {
                        let id = id.clone();
                        move || bin.delete(&id)
                    },
                    move |this, (), window, cx| {
                        folders::change(cx, |folders| folders.deleted(&this.root, &id));
                        this.gone_from_trash(&id, next, window, cx);
                    },
                );
            },
        );
    }

    pub(super) fn empty_trash(
        &mut self,
        _: &EmptyTrash,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let count = self.trashed.entries.len();
        if count == 0 {
            return;
        }
        let detail = if count == 1 {
            format!("The item in the Trash will be deleted immediately. {FOR_GOOD}")
        } else {
            format!("The {count} items in the Trash will be deleted immediately. {FOR_GOOD}")
        };
        self.confirm(
            "Empty the Trash?",
            &detail,
            "Empty Trash",
            window,
            cx,
            |this, window, cx| {
                let bin = this.trashed.bin();
                let root = this.root.clone();
                this.run(
                    window,
                    cx,
                    false,
                    move || Ok(bin.empty(&root)),
                    |this, problems, _, cx| {
                        if problems.is_empty() {
                            folders::change(cx, |folders| folders.trash_emptied(&this.root));
                        }
                        for problem in &problems {
                            this.report(problem, cx);
                        }
                        this.leave_trash();
                        this.load_trash(cx);
                    },
                );
            },
        );
    }

    /// Asks the user, in the system's alert, before something is deleted for good. `then`
    /// runs only if they say yes.
    pub(super) fn confirm(
        &mut self,
        message: &str,
        detail: &str,
        yes: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        // A driver run cannot press a button in the system's alert, so it says yes for
        // the user when it is told to.
        #[cfg(feature = "driver")]
        if std::env::var_os("RUSSMD_DRIVER_CONFIRM").is_some() {
            then(self, window, cx);
            return;
        }
        let answer = window.prompt(
            PromptLevel::Warning,
            message,
            Some(detail),
            &[PromptButton::ok(yes), PromptButton::cancel("Cancel")],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            if matches!(answer.await, Ok(0)) {
                let _ = this.update_in(cx, |this, window, cx| then(this, window, cx));
            }
        })
        .detach();
    }

    /// `id` has left the Trash: the next one is shown if it was on the sheet.
    fn gone_from_trash(
        &mut self,
        id: &str,
        next: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.trashed.shown.as_deref() == Some(id) {
            self.leave_trash();
            if let Some(next) = next
                && self.selection == Selection::Trash
            {
                self.show_trashed(&ShowTrashed { id: next }, window, cx);
            }
        }
        self.load_trash(cx);
        cx.notify();
    }

    /// Gives the view the text of the note on the sheet, if it has not got it already.
    pub(super) fn draw_trashed(&mut self, cx: &mut Context<Self>) {
        let Some(entry) = self.trashed.shown_entry().cloned() else {
            return;
        };
        let painter = Diagrams::painter(cx);
        let theme = painter.key();
        let drawn = self
            .trashed
            .drawn
            .as_ref()
            .is_some_and(|(id, drawn)| *id == entry.id && *drawn == theme);
        if entry.folder || drawn {
            return;
        }
        self.trashed.preview += 1;
        let preview = self.trashed.preview;
        let path = entry.path();
        let prepared = cx.background_spawn({
            let painter = painter.clone();
            async move {
                let text = library::read_note(&path).unwrap_or_default();
                let source = reading::prepare(&text);
                for diagram in source.diagrams() {
                    painter.draw(diagram);
                }
                source
            }
        });
        cx.spawn(async move |this, cx| {
            let source = prepared.await;
            let _ = this.update(cx, |this, cx| {
                if this.trashed.preview != preview {
                    return;
                }
                let root = this.root.clone();
                this.trashed
                    .folder
                    .set_with(&entry.files, &entry.rel, Some(&root));
                this.trashed.extensions = reader::extensions(
                    &painter,
                    &this.trashed.folder,
                    Palette::global(cx).marker(),
                );
                this.trashed.view.update(cx, |view, cx| {
                    view.set_text(source.text(), cx);
                    view.list_state().scroll_to(ListOffset {
                        item_ix: 0,
                        offset_in_item: px(0.),
                    });
                });
                this.trashed.drawn = Some((entry.id.clone(), theme));
                cx.notify();
            });
        })
        .detach();
    }

    // ----- Drawing ---------------------------------------------------------------------

    /// The Trash row at the foot of the sidebar, above Settings. A note
    /// or a folder dragged onto it goes to the Trash.
    pub(super) fn render_trash_row(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let count = self.trashed.entries.len();
        let tint = palette.selection;
        let ring = palette.drop_ring_shadow();
        let over = || {
            let ring = ring.clone();
            move |style: gpui_kit::StyleRefinement| style.bg(tint).shadow(ring.clone())
        };
        nav_row(
            "trash-row",
            Icon::Trash,
            "Trash",
            (count > 0).then_some(count),
            self.selection == Selection::Trash,
            Box::new(ShowTrash),
            palette,
        )
        .drag_over::<DraggedNotes>({
            let over = over();
            move |style, _, _, _| over(style)
        })
        .drag_over::<DraggedLink>({
            let over = over();
            move |style, _, _, _| over(style)
        })
        .drag_over::<DraggedCollection>({
            let over = over();
            move |style, _, _, _| over(style)
        })
        .drag_over::<DraggedFolder>({
            let over = over();
            move |style, _, _, _| over(style)
        })
        .on_drop(|dragged: &DraggedNotes, window, cx| {
            let action = TrashNotes {
                notes: dragged.notes.clone(),
            };
            window.dispatch_action(action.boxed_clone(), cx);
        })
        .on_drop(|dragged: &DraggedLink, window, cx| {
            let action = TrashNotes {
                notes: vec![dragged.link.clone()],
            };
            window.dispatch_action(action.boxed_clone(), cx);
        })
        .on_drop(|dragged: &DraggedCollection, window, cx| {
            let action = TrashFolder {
                folder: dragged.rel.clone(),
            };
            window.dispatch_action(action.boxed_clone(), cx);
        })
        .on_drop(|dragged: &DraggedFolder, window, cx| {
            let action = TrashFolder {
                folder: dragged.rel.clone(),
            };
            window.dispatch_action(action.boxed_clone(), cx);
        })
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(|_, event: &MouseDownEvent, window, cx| {
                menus::show(
                    vec![MenuEntry::item("Empty Trash", EmptyTrash)],
                    event.position,
                    window,
                    cx,
                );
            }),
        )
    }

    /// The note list's column while the Trash is on show: what is in it, the latest
    /// first, with Empty above.
    pub(super) fn render_trash_list(
        &self,
        frame: &columns::Frame,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let entries = Arc::clone(&self.trashed.entries);
        let pressed = palette.pressed;
        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(28.))
            .gap(px(8.))
            .px(px(4.))
            .mb(px(10.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .pl(px(8.))
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.fg)
                    .child("Trash"),
            )
            .children((!entries.is_empty()).then(|| {
                div()
                    .id("empty-trash")
                    .role(Role::Button)
                    .aria_label("Empty Trash")
                    .h(px(28.))
                    .px(px(11.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .rounded(px(8.))
                    .bg(palette.field)
                    .hover(move |style| style.bg(pressed))
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(palette.fg)
                    .child("Empty")
                    .on_click(|_, window, cx| window.dispatch_action(EmptyTrash.boxed_clone(), cx))
            }));

        let body = if entries.is_empty() {
            div()
                .flex_1()
                .flex()
                .justify_center()
                .pt(px(24.))
                .text_size(px(12.5))
                .text_color(palette.muted)
                .child("The Trash is empty")
                .into_any_element()
        } else {
            let shown = self.trashed.shown.clone();
            let rows = entries.iter().enumerate().map(|(at, entry)| {
                let selected = shown.as_deref() == Some(entry.id.as_str());
                let next_selected = entries
                    .get(at + 1)
                    .is_some_and(|next| shown.as_deref() == Some(next.id.as_str()));
                self.render_trash_entry(
                    at,
                    entry,
                    selected,
                    !selected && !next_selected,
                    palette,
                    cx,
                )
            });
            div()
                .id("trash-rows")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .children(rows)
                .into_any_element()
        };

        super::column(&self.columns.list, "Trash", window)
            .w(px(frame.list_width()))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .border_color(palette.hairline)
            .border_l(px(frame.rule_beside_list(palette)))
            .px(px(8.))
            .py(px(12.))
            .child(frame.above_list())
            .child(header)
            .child(body)
    }

    /// One row of the Trash's list, drawn as a note's row is.
    fn render_trash_entry(
        &self,
        at: usize,
        entry: &Entry,
        selected: bool,
        rule: bool,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let when = deleted_label(entry, self.today);
        let place = place_of(&entry.rel);
        let snippet = if entry.folder {
            notes_in(entry.notes, self.is_collection(&entry.rel))
        } else {
            entry.snippet.clone()
        };
        let show = ShowTrashed {
            id: entry.id.clone(),
        };
        let id = entry.id.clone();
        div()
            .id(("trashed", at))
            .role(Role::Button)
            .aria_label(SharedString::from(entry.title.clone()))
            .aria_description(format!("Deleted {when}, from {place}"))
            .aria_selected(selected)
            .relative()
            .w_full()
            .flex()
            .flex_col()
            .pt(px(10.))
            .px(px(12.))
            .pb(px(11.))
            .rounded(px(10.))
            .when_selected_note(selected, palette)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .children(
                        entry
                            .folder
                            .then(|| icon(Icon::Folder, 14., palette.secondary)),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .font_family(SANS)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(14.5))
                            .line_height(relative(1.3))
                            .text_color(palette.fg)
                            .truncate()
                            .child(entry.title.clone()),
                    ),
            )
            .children((!snippet.is_empty()).then(|| {
                div()
                    .mt(px(3.))
                    .text_size(px(12.5))
                    .line_height(relative(1.45))
                    .text_color(palette.secondary)
                    .line_clamp(2)
                    .text_ellipsis()
                    .child(snippet)
            }))
            .child(
                div()
                    .mt(px(6.))
                    .text_size(px(11.))
                    .text_color(palette.muted)
                    .truncate()
                    .child(format!("{when} · {place}")),
            )
            .children(rule.then(|| {
                div()
                    .absolute()
                    .left(px(12.))
                    .right(px(12.))
                    .bottom_0()
                    .h(px(1.))
                    .bg(palette.hairline)
            }))
            .on_click(move |_, window, cx| window.dispatch_action(show.boxed_clone(), cx))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |_, event: &MouseDownEvent, window, cx| {
                    let menu = vec![
                        MenuEntry::item("Put Back", PutBack { id: id.clone() }),
                        MenuEntry::Separator,
                        MenuEntry::item("Delete Now", DeleteNow { id: id.clone() }),
                    ];
                    menus::show(menu, event.position, window, cx);
                }),
            )
            .into_any_element()
    }

    /// The sheet while something in the Trash is on it: a bar that says so, with Put
    /// Back and Delete Now, over the note as the read view draws it, or what a folder
    /// held.
    pub(super) fn render_trashed_page(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(entry) = self.trashed.shown_entry() else {
            return div().flex_1().into_any_element();
        };
        let when = deleted_label(entry, self.today);
        let place = place_in_a_sentence(&entry.rel);
        let (selection, pressed) = (palette.selection, palette.pressed);
        let button = |id: &'static str, label: &'static str, action: Box<dyn Action>| {
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(label)
                .h(px(26.))
                .px(px(11.))
                .flex_none()
                .flex()
                .items_center()
                .rounded(px(6.))
                .bg(palette.field)
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(palette.fg)
                .hover(move |style| style.bg(selection))
                .active(move |style| style.bg(pressed))
                .child(label)
                .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
        };
        let bar = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(20.))
            .py(px(10.))
            .border_b(px(1.))
            .border_color(palette.hairline)
            .child(icon(Icon::Trash, 16., palette.secondary))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(palette.fg)
                            .child(if entry.folder {
                                "This folder is in the Trash"
                            } else {
                                "This note is in the Trash"
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(palette.secondary)
                            .truncate()
                            .child(format!("Deleted {} from {place}", in_a_sentence(&when))),
                    ),
            )
            .child(button(
                "put-back",
                "Put Back",
                Box::new(PutBack {
                    id: entry.id.clone(),
                }),
            ))
            .child(button(
                "delete-now",
                "Delete Now",
                Box::new(DeleteNow {
                    id: entry.id.clone(),
                }),
            ));

        let body = if entry.folder {
            div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(6.))
                .px(px(48.))
                .child(icon(Icon::Folder, 28., palette.secondary))
                .child(
                    div()
                        .mt(px(4.))
                        .font_family(SERIF)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(20.))
                        .text_color(palette.fg)
                        .child(entry.title.clone()),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(palette.muted)
                        .child(format!(
                            "{}. Put it back to see them.",
                            notes_in(entry.notes, self.is_collection(&entry.rel))
                        )),
                )
                .into_any_element()
        } else if self
            .trashed
            .drawn
            .as_ref()
            .is_some_and(|(id, _)| *id == entry.id)
        {
            let files = entry.files.clone();
            let rel = entry.rel.clone();
            let root = self.root.clone();
            let note_type = NoteType::global(cx);
            div()
                .id("trashed-page")
                .relative()
                .flex_1()
                .min_h_0()
                .flex()
                .justify_center()
                .pt(px(30.))
                .px(px(48.))
                .child(
                    note_type.column().h_full().child(
                        TextView::new(&self.trashed.view)
                            .style(reader::style(palette, cx))
                            .markdown_extensions(self.trashed.extensions.clone())
                            .selectable(true)
                            .scrollable(true)
                            .image_source(move |address| {
                                reader::image_with(&files, Some(&root), &rel, address)
                            })
                            .font_family(note_type.family)
                            .text_size(px(note_type.size))
                            .line_height(relative(1.72)),
                    ),
                )
                .into_any_element()
        } else {
            div().flex_1().into_any_element()
        };

        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(bar)
            .child(body)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{in_a_sentence, notes_in, place_in_a_sentence, place_of};

    #[test]
    fn a_date_reads_as_part_of_a_sentence() {
        assert_eq!(in_a_sentence("Today, 14:32"), "today, 14:32");
        assert_eq!(in_a_sentence("Yesterday"), "yesterday");
        assert_eq!(in_a_sentence("Tuesday"), "Tuesday");
        assert_eq!(in_a_sentence("12 December"), "12 December");
    }

    #[test]
    fn where_something_was_is_named_as_the_move_to_menu_names_it() {
        assert_eq!(place_of(Path::new("Plan.md")), "Notes folder");
        assert_eq!(place_of(Path::new("Work/Plan.md")), "Work");
        assert_eq!(
            place_of(Path::new("Work/Projects/Plan.md")),
            "Work / Projects"
        );
        assert_eq!(
            place_in_a_sentence(Path::new("Plan.md")),
            "the notes folder"
        );
        assert_eq!(place_in_a_sentence(Path::new("Work/Plan.md")), "Work");
        assert_eq!(notes_in(0, false), "No notes");
        assert_eq!(notes_in(1, false), "1 note");
        assert_eq!(notes_in(4, true), "4 links");
    }
}

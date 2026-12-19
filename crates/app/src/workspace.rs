//! The main window: sidebar and note list on the glass, the note on a solid sheet
//! (the design document, sections 3, 4 and 7; the mockup is the reference).
//!
//! Milestone 1 shows the notes folder and a note's text, read-only. The search field, the
//! new-note button, the week strip's arrows and days and the edit/read switch are drawn
//! but do nothing yet.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{
    Action, AnyElement, AppContext, Context, Entity, FocusHandle, FontWeight, Global, Hsla,
    InteractiveElement, IntoElement, ListAlignment, ListState, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Window,
    component::input::{Editor, EditorState},
    div, list, px, relative, svg,
};
use russmd_core::dates::{self, Date};
use russmd_core::library::{self, Folder, Library, Scope};
use russmd_core::watch::{self, FolderWatcher};

use crate::actions::{OpenNote, ShowAllNotes, ShowFolder, ShowInbox, ShowToday, ToggleFolder};
use crate::assets::Icon;
use crate::theme::{Palette, SANS, SERIF};

/// How much the notes folder holds, as of the last scan.
pub struct LibraryCounts {
    pub root: PathBuf,
    pub notes: usize,
    pub folders: usize,
}

impl Global for LibraryCounts {}

/// Column widths from the design document, section 3. They become resizable later.
const SIDEBAR_WIDTH: f32 = 198.;
const LIST_WIDTH: f32 = 280.;
/// The note column never grows past this, however wide the window is.
const NOTE_MEASURE: f32 = 640.;
/// How long the folder must be quiet before it is read again. A save is several events.
const SETTLE: Duration = Duration::from_millis(150);

/// What the sidebar has selected.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Selection {
    Today,
    AllNotes,
    Inbox,
    Folder(PathBuf),
}

impl Selection {
    fn scope(&self) -> Scope {
        match self {
            Selection::Today => Scope::Folder(PathBuf::from(dates::DAILY_FOLDER)),
            Selection::AllNotes => Scope::All,
            Selection::Inbox => Scope::inbox(),
            Selection::Folder(folder) => Scope::Folder(folder.clone()),
        }
    }
}

/// What the sheet is showing in place of a note.
enum SheetState {
    /// The first scan has not finished.
    Loading,
    Empty(SharedString),
    Note,
    Problem(SharedString),
}

pub struct Workspace {
    root: PathBuf,
    library: Arc<Library>,
    scanned: bool,
    selection: Selection,
    /// Folders open in the sidebar tree.
    expanded: HashSet<PathBuf>,
    /// The notes in the list, as indices into `library.notes`.
    visible: Vec<usize>,
    list: ListState,
    /// The open note, as a path inside the notes folder.
    open: Option<PathBuf>,
    sheet: SheetState,
    /// Days that have a daily note.
    daily: HashSet<Date>,
    today: Date,
    editor: Entity<EditorState>,
    focus: FocusHandle,
    _watcher: Option<FolderWatcher>,
}

impl Workspace {
    pub fn new(root: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .line_number(false)
                .folding(false)
                .auto_close(false)
                .indent_guides(false)
                .soft_wrap(true)
        });
        let focus = cx.focus_handle();
        focus.focus(window, cx);

        let workspace = Workspace {
            root: root.clone(),
            library: Arc::new(Library::default()),
            scanned: false,
            selection: Selection::AllNotes,
            expanded: HashSet::new(),
            visible: Vec::new(),
            list: ListState::new(0, ListAlignment::Top, px(400.)),
            open: None,
            sheet: SheetState::Loading,
            daily: HashSet::new(),
            today: dates::today(),
            editor,
            focus,
            _watcher: None,
        };
        workspace.keep_current(window, cx);
        workspace
    }

    /// Reads the notes folder, then reads it again whenever something in it changes.
    /// Every read runs off the main thread.
    fn keep_current(&self, window: &mut Window, cx: &mut Context<Self>) {
        let (changed, changes) = async_channel::unbounded::<()>();
        let root = self.root.clone();
        cx.spawn_in(window, async move |this, cx| {
            // Start watching before the first read, so nothing is missed between the two.
            let watch_root = root.clone();
            let watcher = cx
                .background_spawn(async move {
                    watch::watch(&watch_root, move || {
                        let _ = changed.try_send(());
                    })
                })
                .await;
            let watcher = match watcher {
                Ok(watcher) => Some(watcher),
                Err(error) => {
                    eprintln!("russmd: {error}");
                    None
                }
            };
            if this.update(cx, |this, _| this._watcher = watcher).is_err() {
                return;
            }

            loop {
                let scan_root = root.clone();
                let scanned = cx
                    .background_spawn(async move { library::scan(&scan_root) })
                    .await;
                let shown = this.update_in(cx, |this, window, cx| match scanned {
                    Ok(library) => this.set_library(library, window, cx),
                    Err(error) => {
                        eprintln!("russmd: {error}");
                        this.scanned = true;
                        this.sheet = SheetState::Problem(error.to_string().into());
                        cx.notify();
                    }
                });
                if shown.is_err() || changes.recv().await.is_err() {
                    return;
                }
                // Let the burst of events finish before reading again.
                loop {
                    cx.background_executor().timer(SETTLE).await;
                    if changes.try_recv().is_err() {
                        break;
                    }
                    while changes.try_recv().is_ok() {}
                }
            }
        })
        .detach();
    }

    fn set_library(&mut self, library: Library, window: &mut Window, cx: &mut Context<Self>) {
        for problem in &library.problems {
            eprintln!("russmd: {problem}");
        }
        let first = !self.scanned;
        self.scanned = true;
        self.today = dates::today();
        self.daily = library
            .notes
            .iter()
            .filter_map(|note| note.daily_date())
            .collect();
        let previous = std::mem::replace(&mut self.library, Arc::new(library));
        // The Settings window shows these.
        cx.set_global(LibraryCounts {
            root: self.root.clone(),
            notes: self.library.notes.len(),
            folders: self.library.folder_count(),
        });

        // A selected or open folder may have gone.
        if let Selection::Folder(folder) = &self.selection
            && !self.library.has_folder(folder)
        {
            self.selection = Selection::AllNotes;
        }
        let library = self.library.clone();
        self.expanded.retain(|folder| library.has_folder(folder));
        self.refresh_list(Some(&previous));

        match self.open.clone() {
            Some(open) => match (previous.note_at(&open), self.library.note_at(&open)) {
                // Still there: read it again only if it has been written since.
                (Some(before), Some(now)) if before.modified == now.modified => {}
                (_, Some(_)) => self.load_open_note(window, cx),
                // Renamed, moved or deleted from outside the app.
                (_, None) => self.close_note(window, cx),
            },
            None if first => self.open_first_note(window, cx),
            None => {
                if matches!(self.sheet, SheetState::Loading) {
                    self.sheet = self.empty_state();
                }
            }
        }
        cx.notify();
    }

    /// Recomputes which notes the list shows. The scroll position is kept unless the
    /// notes themselves changed.
    fn refresh_list(&mut self, previous: Option<&Library>) {
        let scope = self.selection.scope();
        let library = self.library.clone();
        let visible: Vec<usize> = library
            .notes
            .iter()
            .enumerate()
            .filter(|(_, note)| match &scope {
                Scope::All => true,
                Scope::Folder(folder) => note.rel.starts_with(folder),
            })
            .map(|(index, _)| index)
            .collect();
        let unchanged = previous.is_some_and(|previous| {
            visible.len() == self.visible.len()
                && visible
                    .iter()
                    .zip(&self.visible)
                    .all(|(now, before)| previous.notes.get(*before) == library.notes.get(*now))
        });
        self.visible = visible;
        if !unchanged {
            let top = self.list.logical_scroll_top();
            self.list.reset(self.visible.len());
            if previous.is_some() {
                self.list.scroll_to(top);
            }
        }
    }

    fn empty_state(&self) -> SheetState {
        SheetState::Empty(
            match (&self.selection, self.visible.is_empty()) {
                (Selection::Today, _) => "No daily note for today yet",
                (Selection::AllNotes, true) => "This folder has no notes yet",
                (_, true) => "No notes here",
                (_, false) => "No note selected",
            }
            .into(),
        )
    }

    fn open_first_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self
            .visible
            .first()
            .and_then(|index| self.library.notes.get(*index))
        {
            Some(note) => {
                self.open = Some(note.rel.clone());
                self.load_open_note(window, cx);
            }
            None => self.close_note(window, cx),
        }
    }

    fn close_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open = None;
        self.sheet = self.empty_state();
        self.editor
            .update(cx, |editor, cx| editor.set_value("", window, cx));
        cx.notify();
    }

    /// Reads the open note off the main thread and shows it.
    fn load_open_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.open.clone() else {
            return;
        };
        let path = self.root.join(&open);
        let read = cx.background_spawn(async move { library::read_note(&path) });
        cx.spawn_in(window, async move |this, cx| {
            let text = read.await;
            let _ = this.update_in(cx, |this, window, cx| {
                // The selection may have moved on while the file was being read.
                if this.open.as_ref() != Some(&open) {
                    return;
                }
                match text {
                    Ok(text) => {
                        // Setting the text scrolls to the top, so leave an unchanged note be.
                        if !matches!(this.sheet, SheetState::Note)
                            || this.editor.read(cx).value().as_ref() != text
                        {
                            this.editor
                                .update(cx, |editor, cx| editor.set_value(text, window, cx));
                        }
                        this.sheet = SheetState::Note;
                    }
                    Err(error) => this.sheet = SheetState::Problem(error.to_string().into()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn select(&mut self, selection: Selection, window: &mut Window, cx: &mut Context<Self>) {
        self.selection = selection;
        self.refresh_list(None);
        if self.selection == Selection::Today {
            match self
                .library
                .daily_note(self.today)
                .map(|note| note.rel.clone())
            {
                Some(today) => self.show_note(today, window, cx),
                None => self.close_note(window, cx),
            }
        }
        cx.notify();
    }

    fn show_note(&mut self, note: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if self.open.as_ref() == Some(&note) && matches!(self.sheet, SheetState::Note) {
            return;
        }
        self.open = Some(note);
        // A different note starts at its top, whatever the last one was scrolled to.
        self.sheet = SheetState::Loading;
        self.load_open_note(window, cx);
        cx.notify();
    }

    fn show_today(&mut self, _: &ShowToday, window: &mut Window, cx: &mut Context<Self>) {
        self.select(Selection::Today, window, cx);
    }

    fn show_all(&mut self, _: &ShowAllNotes, window: &mut Window, cx: &mut Context<Self>) {
        self.select(Selection::AllNotes, window, cx);
    }

    fn show_inbox(&mut self, _: &ShowInbox, window: &mut Window, cx: &mut Context<Self>) {
        self.select(Selection::Inbox, window, cx);
    }

    fn show_folder(&mut self, action: &ShowFolder, window: &mut Window, cx: &mut Context<Self>) {
        self.select(Selection::Folder(action.folder.clone()), window, cx);
    }

    fn toggle_folder(&mut self, action: &ToggleFolder, _: &mut Window, cx: &mut Context<Self>) {
        if !self.expanded.remove(&action.folder) {
            self.expanded.insert(action.folder.clone());
        }
        cx.notify();
    }

    fn open_note(&mut self, action: &OpenNote, window: &mut Window, cx: &mut Context<Self>) {
        self.show_note(action.note.clone(), window, cx);
    }

    // ----- Sidebar ---------------------------------------------------------------------

    fn render_sidebar(&self, palette: &Palette) -> impl IntoElement + use<> {
        let all = self.library.count(&Scope::All);
        let inbox = self.library.count(&Scope::inbox());

        let mut rows = div()
            .id("sidebar-rows")
            .flex()
            .flex_col()
            .gap(px(2.))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(nav_row(
                "today",
                Icon::Calendar,
                "Today",
                None,
                self.selection == Selection::Today,
                Box::new(ShowToday),
                palette,
            ))
            .child(nav_row(
                "all",
                Icon::Notes,
                "All notes",
                self.scanned.then_some(all),
                self.selection == Selection::AllNotes,
                Box::new(ShowAllNotes),
                palette,
            ))
            .child(nav_row(
                "inbox",
                Icon::Inbox,
                "Inbox",
                (inbox > 0).then_some(inbox),
                self.selection == Selection::Inbox,
                Box::new(ShowInbox),
                palette,
            ))
            .child(
                div()
                    .pt(px(20.))
                    .px(px(8.))
                    .pb(px(6.))
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.muted)
                    .child("FOLDERS"),
            );
        let mut index = 0;
        for folder in &self.library.folders {
            rows = self.folder_rows(rows, folder, 0, &mut index, palette);
        }

        div()
            .w(px(SIDEBAR_WIDTH))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .pt(px(16.))
            .pr(px(8.))
            .pb(px(12.))
            .pl(px(12.))
            // The traffic lights sit here; macOS draws them.
            .child(div().h(px(36.)).flex_none())
            .child(rows)
    }

    fn folder_rows<E: ParentElement>(
        &self,
        mut parent: E,
        folder: &Folder,
        depth: usize,
        index: &mut usize,
        palette: &Palette,
    ) -> E {
        let open = self.expanded.contains(&folder.rel);
        let selected = self.selection == Selection::Folder(folder.rel.clone());
        // The folder icon of a top-level row sits at 23, and of a child at 30 (the mockup),
        // then 15 further in for each level below that. The chevron, when a folder has
        // folders inside it, takes the 15 before the icon.
        let icon_left = if depth == 0 {
            23.
        } else {
            30. + 15. * (depth as f32 - 1.)
        };
        let id = *index;
        *index += 1;

        let chevron = (!folder.children.is_empty()).then(|| {
            let toggle = ToggleFolder {
                folder: folder.rel.clone(),
            };
            div()
                .id(("folder-chevron", id))
                .absolute()
                .left(px(icon_left - 18.))
                .top_0()
                .bottom_0()
                .w(px(16.))
                .flex()
                .items_center()
                .justify_center()
                .child(icon(
                    if open {
                        Icon::ChevronDown
                    } else {
                        Icon::ChevronRight
                    },
                    10.,
                    palette.muted,
                ))
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    window.dispatch_action(toggle.boxed_clone(), cx);
                })
        });
        let show = ShowFolder {
            folder: folder.rel.clone(),
        };
        parent = parent.child(
            div()
                .id(("folder", id))
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.))
                .pl(px(icon_left))
                .pr(px(8.))
                .py(px(6.))
                .rounded(px(7.))
                .text_size(px(13.))
                .text_color(palette.fg)
                .map_selected(selected, palette)
                .children(chevron)
                .child(icon(
                    Icon::Folder,
                    16.,
                    if selected {
                        palette.accent
                    } else {
                        palette.secondary
                    },
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(folder.name.clone()),
                )
                .on_click(move |_, window, cx| window.dispatch_action(show.boxed_clone(), cx)),
        );
        if open {
            for child in &folder.children {
                parent = self.folder_rows(parent, child, depth + 1, index, palette);
            }
        }
        parent
    }

    // ----- Note list -------------------------------------------------------------------

    fn render_list(&self, palette: &Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let header = div()
            .flex()
            .flex_none()
            .gap(px(8.))
            .px(px(4.))
            .pb(px(10.))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .h(px(28.))
                    .px(px(9.))
                    .rounded(px(8.))
                    .bg(palette.field)
                    .text_color(palette.muted)
                    .text_size(px(12.5))
                    .child(icon(Icon::Search, 16., palette.muted))
                    .child("Search")
                    .child(div().ml_auto().text_size(px(11.)).child("⌘K")),
            )
            .child(
                div()
                    .size(px(28.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(8.))
                    .bg(palette.field)
                    .child(icon(Icon::Plus, 16., palette.secondary)),
            );

        let body = if self.visible.is_empty() {
            div()
                .flex_1()
                .flex()
                .justify_center()
                .pt(px(24.))
                .text_size(px(12.5))
                .text_color(palette.muted)
                .children(self.scanned.then_some("No notes"))
                .into_any_element()
        } else {
            list(
                self.list.clone(),
                cx.processor(|this, index: usize, _, cx| this.render_note_row(index, cx)),
            )
            .flex_1()
            .min_h_0()
            .into_any_element()
        };

        div()
            .w(px(LIST_WIDTH))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .border_l_1()
            .border_color(palette.hairline)
            .px(px(8.))
            .py(px(12.))
            .child(header)
            .child(body)
    }

    fn render_note_row(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::global(cx).clone();
        let Some(note) = self
            .visible
            .get(index)
            .and_then(|at| self.library.notes.get(*at))
        else {
            return div().into_any_element();
        };
        let is_open = |at: usize| {
            self.visible
                .get(at)
                .and_then(|at| self.library.notes.get(*at))
                .is_some_and(|note| self.open.as_ref() == Some(&note.rel))
        };
        let selected = is_open(index);
        // The hairline is dropped directly above and below the selected row.
        let rule = !selected && !is_open(index + 1);
        let date = dates::local(note.modified)
            .map(|when| dates::relative_label(when, self.today))
            .unwrap_or_default();
        let open = OpenNote {
            note: note.rel.clone(),
        };

        div()
            .id(("note", index))
            .relative()
            .w_full()
            .flex()
            .flex_col()
            .pt(px(10.))
            .px(px(12.))
            .pb(px(11.))
            .rounded(px(10.))
            .when_selected_note(selected, &palette)
            .child(
                div()
                    .font_family(SERIF)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(14.5))
                    .line_height(relative(1.3))
                    .text_color(palette.fg)
                    .truncate()
                    .child(note.title.clone()),
            )
            .children((!note.snippet.is_empty()).then(|| {
                div()
                    .mt(px(3.))
                    .text_size(px(12.5))
                    .line_height(relative(1.45))
                    .text_color(palette.secondary)
                    .line_clamp(2)
                    .text_ellipsis()
                    .child(note.snippet.clone())
            }))
            .child(
                div()
                    .mt(px(6.))
                    .text_size(px(11.))
                    .text_color(palette.muted)
                    .child(date),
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
            .on_click(move |_, window, cx| window.dispatch_action(open.boxed_clone(), cx))
            .into_any_element()
    }

    // ----- Sheet -----------------------------------------------------------------------

    fn render_week_strip(&self, palette: &Palette) -> impl IntoElement + use<> {
        let open_note = self
            .open
            .as_ref()
            .and_then(|open| self.library.note_at(open));
        // The week of the open daily note; otherwise this week.
        let anchor = open_note
            .and_then(|note| note.daily_date())
            .unwrap_or(self.today);

        let mut strip = div()
            .h(px(74.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(4.))
            .pl(px(18.))
            .pr(px(16.))
            .border_b_1()
            .border_color(palette.hairline)
            .child(week_arrow(Icon::ChevronLeft, palette));
        for day in dates::week_of(anchor) {
            let today = day == self.today;
            let future = day > self.today;
            let has_note = self.daily.contains(&day);
            strip = strip.child(
                div()
                    .w(px(40.))
                    .relative()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(3.))
                    .pb(px(8.))
                    .child(
                        div()
                            .text_size(px(10.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if today { palette.fg } else { palette.muted })
                            .child(dates::short_day_name(day)),
                    )
                    .child(
                        div()
                            .size(px(30.))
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
                            .text_color(if today {
                                palette.bg
                            } else if future {
                                palette.muted
                            } else {
                                palette.fg
                            })
                            .when_today(today, palette)
                            .child(day.day().to_string()),
                    )
                    .children((has_note && !future).then(|| {
                        div()
                            .absolute()
                            .bottom(px(1.))
                            .size(px(3.5))
                            .rounded_full()
                            .bg(if today { palette.accent } else { palette.muted })
                    })),
            );
        }
        strip
            .child(week_arrow(Icon::ChevronRight, palette))
            .child(
                div()
                    .ml_auto()
                    .min_w_0()
                    .pr(px(12.))
                    .text_size(px(12.))
                    .text_color(palette.muted)
                    .truncate()
                    .children(open_note.map(|note| note.crumb())),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .p(px(2.))
                    .rounded(px(8.))
                    .bg(palette.field)
                    .child(segment("Edit", false, palette))
                    .child(segment("Read", true, palette)),
            )
    }

    fn render_sheet(&self, palette: &Palette) -> impl IntoElement + use<> {
        let page = match &self.sheet {
            SheetState::Note => div()
                .flex_1()
                .min_h_0()
                .flex()
                .justify_center()
                .pt(px(30.))
                .px(px(48.))
                .child(
                    div().w_full().max_w(px(NOTE_MEASURE)).h_full().child(
                        Editor::new(&self.editor)
                            .readonly(true)
                            .appearance(false)
                            .bordered(false)
                            .font_family(SANS)
                            .text_size(px(15.5))
                            .line_height(relative(1.75))
                            .h_full(),
                    ),
                ),
            state => div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .px(px(48.))
                .text_size(px(13.))
                .text_color(palette.muted)
                .children(match state {
                    SheetState::Empty(message) | SheetState::Problem(message) => {
                        Some(message.clone())
                    }
                    SheetState::Loading | SheetState::Note => None,
                }),
        };

        div()
            .flex_1()
            .min_w_0()
            .mt(px(10.))
            .mr(px(10.))
            .mb(px(10.))
            .ml(px(2.))
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(px(12.))
            .bg(palette.bg)
            .shadow(palette.sheet_shadow())
            .text_color(palette.fg)
            .child(self.render_week_strip(palette))
            .child(page)
    }
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::global(cx).clone();
        div()
            .id("workspace")
            .key_context("Workspace")
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::show_today))
            .on_action(cx.listener(Self::show_all))
            .on_action(cx.listener(Self::show_inbox))
            .on_action(cx.listener(Self::show_folder))
            .on_action(cx.listener(Self::toggle_folder))
            .on_action(cx.listener(Self::open_note))
            .size_full()
            .flex()
            .font_family(SANS)
            .text_size(px(13.))
            // The mockup's body line height; rows and labels inherit it.
            .line_height(relative(1.4))
            .text_color(palette.fg)
            .child(self.render_sidebar(&palette))
            .child(self.render_list(&palette, cx))
            .child(self.render_sheet(&palette))
    }
}

// ----- Small pieces ----------------------------------------------------------------------

/// A line icon in a theme colour.
fn icon(icon: Icon, size: f32, colour: Hsla) -> impl IntoElement {
    svg()
        .path(icon.path())
        .size(px(size))
        .flex_none()
        .text_color(colour)
}

/// One of the three fixed sidebar rows.
fn nav_row(
    id: &'static str,
    glyph: Icon,
    label: &'static str,
    count: Option<usize>,
    selected: bool,
    action: Box<dyn Action>,
    palette: &Palette,
) -> impl IntoElement + use<> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .px(px(8.))
        .py(px(6.))
        .rounded(px(7.))
        .text_size(px(13.))
        .text_color(palette.fg)
        .map_selected(selected, palette)
        .child(icon(
            glyph,
            16.,
            if selected {
                palette.accent
            } else {
                palette.secondary
            },
        ))
        .child(label)
        .children(count.map(|count| {
            div()
                .ml_auto()
                .text_size(px(11.))
                .font_weight(FontWeight::NORMAL)
                .text_color(palette.muted)
                .child(count.to_string())
        }))
        .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
}

/// An arrow at either end of the week strip.
fn week_arrow(glyph: Icon, palette: &Palette) -> impl IntoElement + use<> {
    div()
        .size(px(24.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .child(icon(glyph, 13., palette.muted))
}

/// One half of the edit/read switch.
fn segment(label: &'static str, active: bool, palette: &Palette) -> impl IntoElement + use<> {
    let segment = div()
        .px(px(13.))
        .py(px(3.))
        .rounded(px(6.))
        .text_size(px(12.))
        .child(label);
    if active {
        segment
            .bg(palette.bg)
            .text_color(palette.fg)
            .shadow(palette.control_shadow())
    } else {
        segment.text_color(palette.secondary)
    }
}

/// The states of a row, which differ only in which theme colours they take.
trait RowStyle: Styled + StatefulInteractiveElement + Sized {
    /// A sidebar row: the selection tint and weight 600 when selected, half the tint on
    /// hover otherwise (the design document, sections 7.1 and 8).
    fn map_selected(self, selected: bool, palette: &Palette) -> Self {
        if selected {
            self.bg(palette.selection).font_weight(FontWeight::SEMIBOLD)
        } else {
            let hover = palette.hover;
            self.hover(move |style| style.bg(hover))
        }
    }

    /// A note in the list: the selected-note tint, with its hairline edge in light themes.
    fn when_selected_note(self, selected: bool, palette: &Palette) -> Self {
        if selected {
            self.bg(palette.selected_note)
                .shadow(palette.selected_note_shadow())
        } else {
            let hover = palette.hover;
            self.hover(move |style| style.bg(hover))
        }
    }
}

impl<E: Styled + StatefulInteractiveElement + Sized> RowStyle for E {}

/// Today in the week strip is filled with the accent.
trait DayStyle: Styled + Sized {
    fn when_today(self, today: bool, palette: &Palette) -> Self {
        if today { self.bg(palette.accent) } else { self }
    }
}

impl<E: Styled + Sized> DayStyle for E {}

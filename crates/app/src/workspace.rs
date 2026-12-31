//! The main window: sidebar and note list on the glass, the note on a solid sheet
//! (the design document, sections 3, 4 and 7; the mockup is the reference).
//!
//! Milestone 1 showed the notes folder and a note's text. Milestone 2 made the note
//! editable: this file holds the window's state, the reading of the notes folder and the
//! drawing; `editing` holds the open note (styling, saving, conflicts, spelling) and
//! `organise` holds what is done to notes and folders (new, move, rename, Trash).
//! Milestone 4 added `daily`: today's note, the days either side of it, the date controls, and a capture arriving for today's note. Milestone 5 added finding:
//! `palette` (`⌘K`), `search` (the text of every note, in the list), `finding` (the find
//! bar and going to a place in a note) and `linking` (wiki links, and the index of the
//! notes' text that all of these read). Milestone 6 added `images` (pasting, dropping
//! and fetching an image into `assets/`) and `exporting` (a web page or a PDF of the
//! open note).

mod alone;
mod asked;
mod backdrop;
mod cloud;
mod columns;
mod customise;
mod daily;
mod days;
mod editing;
mod explore;
mod exporting;
mod filing;
mod finding;
mod folding;
mod foot;
mod format_bar;
mod formatting;
mod header;
pub(crate) mod images;
mod info;
mod inline;
mod keyboard;
mod linking;
mod list_header;
mod mentioning;
mod moving_text;
mod note_board;
mod organise;
mod outside;
mod palette;
mod picking;
mod pinning;
mod reading;
mod replacing;
pub(crate) mod rich;
mod saved;
mod search;
mod slash;
mod sorting;
mod steady;
mod table_size;
mod tagging;
mod templates;
mod todos;
mod trashed;
mod updating;

pub(crate) use todos::month::{SpanSteps, day_letters, day_number, span_steps};

use russmd_core::lang;
use std::collections::HashSet;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Action, Animation, AnimationExt, AnyElement, AnyWindowHandle, App, AppContext, Context,
    DragMoveEvent, Entity, ExternalDragPayload, ExternalPaths, FileDragPaths, FocusHandle,
    Focusable, FontWeight, Global, Hsla, InteractiveElement, IntoElement, KeyContext,
    ListAlignment, ListState, MouseButton, MouseDownEvent, ParentElement, Pixels, Point, Render,
    Role, SharedString, StatefulInteractiveElement, Styled, Subscription, TextRun, WeakEntity,
    Window,
    base::text::{MarkdownExtensions, RenderedText, TextViewState},
    component::input::{
        Editor, EditorState, Enter, Escape, IndentInline, Input, InputState, OutdentInline,
        RangeDecorationCollection, Redo, Replace, Search, TextDecorationCollection,
    },
    div, ease_out_quint, font, list, px, relative, svg,
};
use russmd_core::dates::{self, Date};
use russmd_core::emoji;
use russmd_core::filing::can_move_folder;
use russmd_core::index::Index;
use russmd_core::index::TagCount;
use russmd_core::library::{self, Folder, INBOX_FOLDER, Library, Order, Places, Scope};
use russmd_core::link::{self, Place};
use russmd_core::links::Renames;
use russmd_core::markdown::Scan;
use russmd_core::preferences;
use russmd_core::resume::LastNote;
use russmd_core::settings::{EditorStyle, SidebarRow};
use russmd_core::template::Template;
use russmd_core::theme::Accent;
use russmd_core::watch::{self, FolderWatcher};

use self::keyboard::Focused;
use crate::actions::{
    CancelName, DeselectNote, ExtendSelection, FindInNote, MoveFolder, MoveNotes, NewFolder,
    NewTableRow, NextListItem, NextTableCell, OpenNote, OpenNoteInWindow, PreviousTableCell,
    SearchNotes, SetNoteMode, SetSidebarColour, ShowAllNotes, ShowExplore, ShowFolder, ShowInbox,
    ShowLinks, ShowTag, ShowToday, ShowTodo, ToggleFolder, ToggleFoldersSection,
    ToggleNoteSelected, ToggleSearchesSection, ToggleTag, ToggleTagsSection,
};
use crate::assets::Icon;
use crate::callout::Callout;
use crate::document::Document;
use crate::menus::{self, Entry};
use crate::motion;
use crate::pins;
use crate::reader::{self, Diagrams};
use crate::session::Session;
use crate::spelling::Spelling;
use crate::theme::{Palette, SANS};
use crate::tip;
use crate::versions;

/// The key context of the main window, for the keys that belong to it.
pub const KEY_CONTEXT: &str = "Workspace";
/// Added to the window's key context while the sheet shows a day that has no note, where
/// `↩` starts one.
pub const EMPTY_DAY_CONTEXT: &str = "DayWithoutNote";
/// Added to it while the sheet shows a day, with a note or without, where `esc` goes to the
/// calendar of the days.
pub const DAY_CONTEXT: &str = "Day";
/// While the sheet shows a note of a place that is a board.
pub const OVER_BOARD_CONTEXT: &str = "OverBoard";
pub use customise::{FOLDER_COLOURS_CONTEXT, FOLDER_ICONS_CONTEXT, FOLDER_PANEL_CONTEXT};
pub use explore::EXPLORE_CONTEXT;
pub use finding::FIND_FIELD_KEYS;
pub use info::INFO_CONTEXT;
pub use info::past::{COMPARISON_CONTEXT, VERSION_CONTEXT};
pub use keyboard::{COLUMN_CONTEXT, SHEET_CONTEXT};
pub use mentioning::MENTIONS_CONTEXT;
pub use moving_text::{MERGE_CONTEXT, MERGE_KEYS, NEW_NOTE_NAME_CONTEXT};
pub use reading::DIAGRAM_CONTEXT;
pub use saved::{
    ADD_LINK_CONTEXT, Asks, BOX_WIDTH, LINKS_CONTEXT, LINKS_KEYS, LinkBox, PAGE_CONTEXT, PAGE_KEYS,
    Shelf, Start, copied_address,
};
pub use search::{KEEP_SEARCH_CONTEXT, SEARCH_FIELD_KEYS};
pub use tagging::{ADD_TAG_CONTEXT, ADD_TAG_KEYS, TAG_PANEL_CONTEXT};
pub use templates::{TEMPLATES_CONTEXT, uses_of};

/// The workspace of the main window, for what reaches it from outside the window: the
/// system-wide shortcuts and the capture panel.
#[derive(Default)]
pub struct Current(Option<(AnyWindowHandle, WeakEntity<Workspace>)>);

impl Global for Current {}

impl Current {
    /// The main window and its workspace, if the window is open and showing notes.
    pub fn get(cx: &App) -> Option<(AnyWindowHandle, Entity<Workspace>)> {
        let (window, workspace) = cx.try_global::<Current>()?.0.as_ref()?;
        Some((*window, workspace.upgrade()?))
    }
}

/// How much the notes folder holds, as of the last scan.
pub struct LibraryCounts {
    pub root: PathBuf,
    pub notes: usize,
    pub links: usize,
    pub folders: usize,
    /// Every folder, as a path inside the notes folder, in the order of the sidebar's
    /// tree. Settings lists them to choose the ones kept from assistants.
    pub tree: Vec<PathBuf>,
    /// What was read. The templates are of it and of the settings, which change by themselves.
    library: Arc<Library>,
    /// The templates there are, by name, with the ready-made ones. The File menu lists them
    /// too.
    pub templates: Vec<Template>,
    /// The ready-made templates that are not offered any more, by name.
    pub templates_missing: Vec<&'static str>,
}

impl Global for LibraryCounts {}

/// The templates in the notes folder at `root`, as it was last read.
pub fn templates_of(root: &Path, cx: &App) -> Vec<Template> {
    cx.try_global::<LibraryCounts>()
        .filter(|counts| counts.root == root)
        .map(|counts| counts.templates.clone())
        .unwrap_or_default()
}

/// The settings have changed, and with them perhaps which templates there are.
fn templates_changed(cx: &mut App) {
    let Some(counts) = cx.try_global::<LibraryCounts>() else {
        return;
    };
    let settings = &Session::global(cx).settings;
    let templates = settings.templates(&counts.library);
    let missing = settings.ready_made_missing(&counts.library);
    if counts.templates == templates && counts.templates_missing == missing {
        return;
    }
    let counts = cx.global_mut::<LibraryCounts>();
    (counts.templates, counts.templates_missing) = (templates, missing);
    // The menu bar lists them.
    cx.defer(crate::menu_bar::refresh);
}

/// How long the folder must be quiet before it is read again. A save is several events.
const SETTLE: Duration = Duration::from_millis(150);

/// What the sidebar has selected.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Selection {
    Today,
    AllNotes,
    Inbox,
    Folder(PathBuf),
    /// A tag, by its key (decision 31).
    Tag(String),
    /// A search that is kept, by its words (decision 67).
    Search(String),
    /// What is in the app's Trash (the plan, section 3.5).
    Trash,
    /// Every checkbox item in the notes (the plan, section 3.14).
    Todo,
    /// The notes and the links between them (the plan, section 3.24).
    Explore,
    /// The web pages that are saved, or those of one collection (the plan, section 3.31).
    Links(link::Place),
}

impl Selection {
    /// The folder whose notes the list shows. `daily` is the folder named for the days, and
    /// `all` what All notes is of, which Settings says. For a tag it is every folder, and
    /// the list keeps only the notes with the tag.
    fn scope(&self, daily: &str, all: Scope) -> Scope {
        match self {
            Selection::Today => Scope::Folder(PathBuf::from(daily)),
            Selection::AllNotes => all,
            Selection::Tag(_)
            | Selection::Search(_)
            | Selection::Trash
            | Selection::Todo
            | Selection::Explore
            | Selection::Links(_) => Scope::All,
            Selection::Inbox => Scope::inbox(),
            Selection::Folder(folder) => Scope::Folder(folder.clone()),
        }
    }
}

/// How the open note is shown. Reading shows the same source, plain and locked, until
/// the rendered read view arrives in milestone 3.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Edit,
    Read,
}

/// A folder being named in the sidebar, or a note in the list.
struct Renaming {
    path: PathBuf,
    folder: bool,
    /// The name it has.
    was: String,
    input: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

/// Notes being dragged from the list to a folder: one, or every one that is selected.
#[derive(Clone)]
struct DraggedNotes {
    notes: Vec<PathBuf>,
    title: SharedString,
}

/// A folder being dragged in the sidebar on to another.
#[derive(Clone)]
struct DraggedFolder {
    rel: PathBuf,
    name: SharedString,
}

/// What another app is handed when notes, or a folder, are dragged out of the window.
fn files_to_drag(root: &Path, rels: &[PathBuf], folders: bool) -> ExternalDragPayload {
    ExternalDragPayload::Files(FileDragPaths::new(
        rels.iter().map(|rel| (root.join(rel), folders)),
    ))
}

/// One of a choice of views in a header, such as cards or a list: `chosen` is raised.
fn view_choice<A: Action>(
    id: &'static str,
    label: &'static str,
    glyph: Icon,
    chosen: bool,
    action: A,
    palette: &Palette,
) -> impl IntoElement + use<A> {
    let colour = if chosen {
        palette.fg
    } else {
        palette.secondary
    };
    div()
        .id(id)
        .role(Role::RadioButton)
        .aria_label(label)
        .aria_selected(chosen)
        .w(px(30.))
        .h(px(24.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .when(chosen, |view| {
            view.bg(palette.bg).shadow(palette.control_shadow())
        })
        .when(!chosen, |view| other_segment(view, palette))
        .child(icon(glyph, 14., colour))
        .tooltip(tip::plain(label))
        .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
}

/// What follows the pointer while a note is dragged.
struct DragPreview {
    title: SharedString,
    /// Where in its row the note was picked up. GPUI draws this view that far up and
    /// left of the pointer, as if it were the row; the chip is pushed back to the pointer.
    picked_up: Point<Pixels>,
}

impl Render for DragPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::global(cx);
        div()
            .pl(self.picked_up.x + px(10.))
            .pt(self.picked_up.y + px(6.))
            .child(
                div()
                    .px(px(10.))
                    .py(px(5.))
                    .rounded(px(8.))
                    .bg(palette.bg)
                    .shadow(palette.sheet_shadow())
                    .font_family(SANS)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(13.))
                    .text_color(palette.fg)
                    .child(self.title.clone()),
            )
    }
}

/// What the sheet is showing in place of a note.
enum SheetState {
    /// The first scan has not finished.
    Loading,
    /// The note has not been downloaded by the sync client, and is being fetched.
    Fetching,
    Empty(SharedString),
    /// A day that has no daily note, with the offer to start one.
    EmptyDay(Date),
    Note,
    /// The open note is in a window of its own, which is where it is edited.
    Elsewhere,
    /// Several notes are selected, and none is open.
    Several,
    Problem(SharedString),
    /// Something in the Trash: the one `trashed` says is shown.
    Trashed,
    /// The Todo view's page: every note's items.
    Todo,
    /// The calendar of the daily notes.
    Days,
    /// The notes of the place that is selected, as a board.
    Board,
    /// The Explore page, which takes the note list's place as well.
    Explore,
    /// The Links page, which does too.
    Links,
}

pub struct Workspace {
    root: PathBuf,
    /// This is the sheet of a window with one note in it (`alone`).
    alone: bool,
    /// That window's document is a file from outside the notes folder (`outside`).
    outside: Option<outside::Outside>,
    /// It has been said that earlier versions could not be kept.
    history_failed: bool,
    /// What that window is called.
    named: SharedString,
    /// The folder the daily notes are in, as Settings names it. The notes folder was
    /// last read with this name.
    daily_folder: String,
    templates_folder: String,
    /// The folder saved web pages are in, the same way.
    links_folder: String,
    library: Arc<Library>,
    scanned: bool,
    /// What was asked for from outside before the notes folder had been read.
    asked: Option<russmd_core::address::Asked>,
    selection: Selection,
    /// Folders open in the sidebar tree.
    expanded: HashSet<PathBuf>,
    /// Every tag the notes have, from the last index, for the sidebar.
    tags: Vec<TagCount>,
    /// Tags open in the sidebar's tree of tags, by key.
    expanded_tags: HashSet<String>,
    tree_scroll: gpui_kit::ScrollHandle,
    /// The keyboard in the sidebar and the note list.
    columns: keyboard::Columns,
    /// The notes in the list, as indices into `library.notes`.
    visible: Vec<usize>,
    /// The order they are in and which notes the list is of, once they have been listed.
    listed_in: Option<sorting::Listed>,
    /// Several notes selected at once.
    picked: picking::Picked,
    /// What is being done to notes and folders, and what can be taken back.
    filing: filing::Filing,
    /// How many of them, at the front, are pinned.
    pinned_shown: usize,
    /// The list's rows: the notes, and the two labels when some are pinned.
    rows: Vec<pinning::Row>,
    /// The links under the notes when the list is of a tag, as places in the library.
    links_in_list: Vec<usize>,
    list: ListState,
    /// The open note, as a path inside the notes folder.
    open: Option<PathBuf>,
    /// The last document hidden by Todo, Links or Explore in this workspace.
    return_note: Option<PathBuf>,
    sheet: SheetState,
    /// Days that have a daily note with something written in it.
    daily: HashSet<Date>,
    /// The note about to be shown that has no file yet, and what it begins with. Its first
    /// save makes the file (the plan, section 3.5).
    unwritten: Option<(PathBuf, String)>,
    /// The date the window was last drawn with. `daily::date_now` keeps it current.
    today: Date,
    /// The day on the sheet when it has no note. No note is open while this is set.
    day: Option<Date>,
    /// The day being gone to, while the disk is asked whether it has a note, and whether
    /// the caret is to go to the end of the note.
    going_to: Option<(Date, bool)>,
    /// The panel a folder is given an icon and a description in, while it is open.
    folder_panel: Option<customise::FolderPanel>,
    /// The panel where a template is chosen for a new note, while it is open.
    chooser: Option<templates::Chooser>,
    tag_panel: Option<tagging::TagPanel>,
    add_tag: Option<tagging::AddTagPanel>,
    mentions: Option<mentioning::MentionsPanel>,
    merge: Option<moving_text::MergePanel>,
    new_note_name: Option<moving_text::NewNoteName>,
    keep_search: Option<search::KeepSearchPanel>,
    /// A column that was hidden or shown and has not finished sliding.
    slide: Option<columns::Slide>,
    /// Captures for the open note, which is still being read.
    waiting: Vec<daily::Waiting>,
    editor: Entity<EditorState>,
    /// The bar of formatting over what is selected in it.
    format_bar: format_bar::FormatBar,
    /// The list that comes up when a line begins with `/`.
    slash: slash::Slash,
    /// The same note in the inline style, which is a second view of `editor`.
    inline: Entity<inline::InlineEditor>,
    focus: FocusHandle,
    /// The open note as the disk knows it. `None` while it is being read.
    doc: Option<Document>,
    mode: Mode,
    /// The headings of the open note that can be folded.
    sections: folding::Sections,
    /// The editor's text and its scan, as of the last edit.
    text: SharedString,
    scan: Rc<Scan>,
    /// Which line is held at the middle of the page, and which paragraphs step back.
    steady: steady::Steady,
    /// What the last change to the note was, for the text replacements of macOS.
    typing: replacing::Typing,
    /// The colours and weights of the styled source.
    styles: TextDecorationCollection,
    /// The colours of headings, links, HTML and code in the source view.
    syntax: TextDecorationCollection,
    /// Reads the fenced blocks for those colours.
    code_colouring: editing::CodeColouring,
    /// The wavy lines under misspelt words.
    underlines: TextDecorationCollection,
    /// The lines of the fenced code blocks, which the editor paints a band behind.
    code_rows: Rc<editing::CodeRows>,
    /// The misspelt words known now, as byte ranges of the text.
    misspelt: Vec<Range<usize>>,
    /// Where the caret was when the underlines were last drawn.
    seen_caret: Option<usize>,
    /// Put the caret in the note that is being read, at its end: it is new.
    focus_on_load: bool,
    /// Where to put it instead of at the end: a template said where to start typing.
    caret_on_load: Option<usize>,
    /// The rendered note. It holds a copy made from the editor's text; see `reading`.
    reader: Entity<TextViewState>,
    /// The markdown the read view understands, with the theme its diagrams are drawn in.
    read_extensions: MarkdownExtensions,
    /// The colours that are in them: the theme of the diagrams, and the pen.
    read_colours: (u64, Hsla),
    /// Where the note on show is, for the plugin that draws its images.
    note_folder: reader::NoteFolder,
    /// The app's Trash: what is in it, and the one on the sheet.
    trashed: trashed::Trashed,
    /// The Todo view: every note's items, and the field that adds to today's.
    todos: todos::Todos,
    /// The calendar of the daily notes.
    days: days::Days,
    /// The notes of a folder or with a tag, as a board.
    board: note_board::NoteBoard,
    /// The Explore page: the map of the notes, and where each is drawn.
    explorer: explore::Explorer,
    backdrop: backdrop::Backdrop,
    saved: saved::Saved,
    /// Takes Copied off a code block's button when its moment is over.
    copied: Option<gpui_kit::Task<()>>,
    /// What the read view was last given, and the note it was made from.
    read: Option<reading::ReadCopy>,
    /// What stands on the sheet while the read view is being made ready.
    read_show: reading::Show,
    /// How many times the edit/read switch has been thrown. It names the motion that
    /// follows, and nothing moves until it has been thrown once.
    mode_turn: usize,
    previous_segment: Option<EditorStyle>,
    /// The switch has been thrown to Read and the rendered note is not on show yet.
    mode_turning: bool,
    /// The view the sheet is cross-fading from, for the moment after the switch is
    /// thrown.
    mode_fade: Option<reading::Fade>,
    /// The tick being drawn in a task that was ticked a moment ago.
    tick: Option<reading::Tick>,
    /// The number of the last request to make the read view's text.
    read_job: u64,
    /// The place the inline view had at its top as the switch was thrown to Read, for
    /// the read view to show at its top.
    mode_anchor: Option<inline::Anchor>,
    /// The row the read view is to scroll to once it has laid out its text, and how many
    /// frames it has waited for that.
    read_scroll: Option<(gpui_kit::ListOffset, u8)>,
    /// The diagram shown larger, over the window.
    zoom: Option<reading::Zoom>,
    zoom_showing: u64,
    /// What the app has to say about the note in front, newest last.
    callouts: Vec<Callout>,
    /// The system-wide shortcuts that a callout has said could not be taken, and what it
    /// said, so that putting the callout away is not answered with another.
    hotkeys_told: Vec<(russmd_core::settings::Hotkey, SharedString)>,
    /// The number the last callout was given.
    last_callout: u64,
    renaming: Option<Renaming>,
    /// The text of every note, for the search, the links and the notes offered after
    /// `[[`. Read off the main thread after each reading of the folder; empty until the
    /// first has finished, which `indexed` says.
    index: Arc<Index>,
    indexed: bool,
    /// What the editor's helpers for wiki links answer from.
    linked: Rc<linking::Linked>,
    /// Renames whose links are still to be changed in the note in front, which is
    /// being read from the disk.
    relinks: Vec<Renames>,
    /// The palette, while it is open.
    palette: Option<palette::JumpPalette>,
    palette_showing: u64,
    /// The search of every note's text, while it is on.
    search: Option<search::NoteSearch>,
    /// The find bar, while it is on the sheet.
    find: Option<finding::Find>,
    /// The bar that asks for an image's address, while it is on the sheet.
    image_bar: Option<images::ImageBar>,
    /// The note info overlay, while it is open.
    info: Option<info::Info>,
    /// The earlier versions of the note on the sheet, and the one being looked at.
    past: info::past::Past,
    info_showings: u64,
    /// Where the last export of this run was saved, which is where the next is offered.
    export_folder: Option<PathBuf>,
    /// A PDF is being printed. One is made at a time.
    printing: bool,
    /// The places marked in the edit view: what the find bar found, or where a search
    /// result led.
    marks: RangeDecorationCollection,
    /// Where to go in a note once it is on the sheet.
    jump: Option<(PathBuf, finding::Jump)>,
    /// The match a search result led to, marked until the text changes.
    landed: Option<Range<usize>>,
    /// The file the last search result led to, when the match was in one.
    landed_file: Option<PathBuf>,
    /// A place the read view is still to scroll to.
    reveal: Option<Range<usize>>,
    /// Counts the changes to what is marked, and what the read view last drew.
    marks_version: u64,
    read_marks: Option<(RenderedText, u64)>,
    /// The note the app's own record of the last note names, and the write of it that
    /// is under way. The next write waits for it, so the file ends up with the latest.
    remembered: Option<PathBuf>,
    remembering: Option<gpui_kit::Task<()>>,
    /// The record of the last note is being read, to open on it (the plan, section 3.2).
    resuming: bool,
    /// Asks for the notes folder to be read again, as a change in it does.
    rescan: Option<async_channel::Sender<()>>,
    _watcher: Option<FolderWatcher>,
    _subscriptions: Vec<Subscription>,
}

impl Workspace {
    /// The workspace of the main window.
    pub fn new(root: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut workspace = Self::build(root, false, window, cx);
        workspace.keep_current(window, cx);
        workspace.load_trash(cx);
        workspace.tell_of_hotkeys(cx);
        Self::keep_the_date(window, cx);
        let this = cx.weak_entity();
        cx.set_global(Current(Some((window.window_handle(), this))));
        workspace
    }

    fn build(root: PathBuf, alone: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .line_number(Session::global(cx).settings.source.line_numbers)
                .folding(true)
                .auto_close(false)
                .indent_guides(false)
                .soft_wrap(true)
                // GPUI Kit's own search panel is for the edit view alone and is not in
                // the theme's colours. The find bar (`finding`) takes its place, and
                // with this off the editor passes ⌘F up to it.
                .searchable(false)
        });
        let linked = Rc::new(linking::Linked::default());
        let this = cx.weak_entity();
        let inline =
            cx.new(|cx| inline::InlineEditor::new(editor.clone(), this, linked.clone(), cx));
        let made = editor.update(cx, |editor, cx| {
            // Where two collections set the same property the first wins: what fades a
            // paragraph fades the pen behind its words too.
            let steady = steady::Steady::new(editor, cx);
            let underlines = editor.create_decorations_collection(Vec::new(), cx);
            let styles = editor.create_decorations_collection(Vec::new(), cx);
            // Under the styles: a mark, a wiki link or a tag keeps its own colour.
            let syntax = editor.create_decorations_collection(Vec::new(), cx);
            let code_rows = Rc::new(editing::CodeRows::default());
            editor.create_line_decorations_collection(code_rows.clone(), cx);
            let marks = editor.create_range_decorations_collection(Vec::new(), cx);
            // Wiki links: notes are offered after `[[`, and a link is followed with a
            // ⌘-click. The list's own colour for what was typed is not one of the
            // theme's, so nothing in a row is coloured.
            let lsp = editor.lsp_mut();
            lsp.completion_provider = Some(Rc::new(linking::Completions(linked.clone())));
            lsp.definition_provider = Some(Rc::new(linking::Definitions(linked.clone())));
            lsp.show_document = Some(Rc::new(linking::show_document));
            lsp.set_completion_highlighter(Rc::new(|_, _| Vec::new()));
            (steady, underlines, styles, syntax, code_rows, marks)
        });
        let (steady, underlines, styles, syntax, code_rows, marks) = made;
        // It keeps where it painted its text, which is how a tick is drawn in the box of
        // the task that was ticked (`reading::Tick`).
        let reader = cx.new(|cx| TextViewState::markdown("", cx).hit_testable(true));
        let note_folder = reader::NoteFolder::default();
        let painter = Diagrams::painter(cx);
        let read_colours = (painter.key(), Palette::global(cx).marker());
        let read_extensions = reader::extensions(&painter, &note_folder, read_colours.1);
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let pages = crate::keeping::Pages::global(cx);
        let subscriptions = vec![
            cx.subscribe_in(&editor, window, Self::on_editor_event),
            cx.observe_in(&editor, window, Self::on_editor_moved),
            // The inline view draws what the workspace knows of the note: its misspelt
            // words and what Find has found.
            cx.observe_self(|this, cx| this.inline.update(cx, |_, cx| cx.notify())),
            // The read view parses its text a moment after it is given it; what is
            // marked in it is drawn when it has.
            cx.observe(&reader, |this, _, cx| this.draw_read_marks(cx)),
            // The Mac may have slept through midnight with the window in the background.
            cx.observe_window_activation(window, |this, window, cx| {
                this.date_now(cx);
                if window.is_window_active() {
                    if let Some(doc) = &this.doc {
                        Spelling::set_current(Some(doc.place.key()), cx);
                    }
                    // The watch may have missed something while nobody was looking.
                    if this.outside.is_some() {
                        this.check_file(window, cx);
                    }
                } else {
                    // Another window may be about to change this note or its file.
                    this.save(window, cx);
                    this.keep_link_details(window, cx);
                }
                // The columns step back while another window is in front.
                cx.notify();
            }),
            // The decorations hold colours, so they are made again when the theme changes.
            cx.observe_global_in::<Palette>(window, |this, _, cx| {
                this.restyle(cx);
                this.restyle_page(cx);
                this.recolour(cx);
            }),
            // The checker has answered, a word was learned or ignored, or spell checking
            // was switched in Settings.
            cx.observe_global_in::<Spelling>(window, Self::respell),
            cx.observe_global_in::<Session>(window, Self::respell),
            // Showing or hiding what is done changes which notes the Todo view lists.
            cx.observe_global_in::<Session>(window, |this, _, cx| {
                if this.selection == Selection::Todo {
                    let library = this.library.clone();
                    this.refresh_list(Some(&library), cx);
                }
            }),
            // Source and Links preferences may change here or in Settings.
            cx.observe_global_in::<Session>(window, |this, window, cx| {
                let numbers = Session::global(cx).settings.source.line_numbers;
                this.editor
                    .update(cx, |editor, cx| editor.set_line_number(numbers, window, cx));
                this.refresh_links(window, cx);
            }),
            // A page that was asked has said what it is.
            cx.subscribe_in(
                &pages,
                window,
                |this, _, answered: &crate::keeping::Answered, window, cx| {
                    this.page_answered(answered, window, cx);
                },
            ),
            // Another order was chosen for the list.
            cx.observe_global::<Session>(Self::order_may_have_changed),
            // The daily folder was named otherwise in Settings.
            cx.observe_global::<Session>(Self::named_folders_changed),
            // Other todos were chosen, or other columns named.
            cx.observe_global::<Session>(Self::todo_settings_changed),
            // A system-wide shortcut was taken, or could not be.
            cx.observe_global::<crate::hotkeys::Hotkeys>(Self::tell_of_hotkeys),
            // Every version was cleared in Settings.
            cx.observe_global::<versions::Kept>(Self::history_may_be_cleared),
            // What the PDFs and pictures say comes in as they are read.
            cx.observe_global_in::<crate::file_text::FileText>(window, Self::files_were_read),
            // The sidebar's update row follows the update.
            cx.observe_global::<crate::updates::Updates>(|_, cx| cx.notify()),
            // Nothing typed is lost when the app quits or the window goes. GPUI gives its
            // quit handlers 200 ms between them, and a save that syncs to the disk can
            // take longer than that, so the last save is waited for here, however long
            // it takes. It still runs on a background thread, under the note's lock.
            cx.on_app_quit(|this, cx| {
                // The record of the last note first, so that a note renamed on its way
                // out is what the record ends up naming.
                if let Some(remembering) = this.remembering.take() {
                    cx.foreground_executor().block_on(remembering);
                }
                if let Some(saving) = this.put_away(cx) {
                    cx.foreground_executor().block_on(saving);
                }
                if let Some(saving) = this.last_link_edits(cx) {
                    cx.foreground_executor().block_on(saving);
                }
                async {}
            }),
            cx.on_release(|this, cx| {
                if this.alone {
                    this.let_go(cx);
                    return;
                }
                if let Some(saving) = this.put_away(cx) {
                    saving.detach();
                }
                if let Some(saving) = this.last_link_edits(cx) {
                    saving.detach();
                }
            }),
        ];

        Workspace {
            root,
            alone,
            outside: None,
            named: SharedString::default(),
            daily_folder: Session::global(cx).settings.daily_folder().to_owned(),
            links_folder: Session::global(cx).settings.links_folder().to_owned(),
            templates_folder: Session::global(cx).settings.templates_folder().to_owned(),
            library: Arc::new(Library::default()),
            scanned: false,
            asked: None,
            selection: Selection::AllNotes,
            expanded: HashSet::new(),
            tags: Vec::new(),
            expanded_tags: HashSet::new(),
            tree_scroll: gpui_kit::ScrollHandle::new(),
            columns: keyboard::Columns::new(cx),
            visible: Vec::new(),
            listed_in: None,
            picked: picking::Picked::default(),
            filing: filing::Filing::default(),
            pinned_shown: 0,
            rows: Vec::new(),
            links_in_list: Vec::new(),
            list: ListState::new(0, ListAlignment::Top, px(400.)),
            open: None,
            return_note: None,
            sheet: SheetState::Loading,
            daily: HashSet::new(),
            unwritten: None,
            today: Session::global(cx).clock.today(),
            day: None,
            going_to: None,
            slide: None,
            waiting: Vec::new(),
            editor,
            format_bar: Default::default(),
            slash: Default::default(),
            inline,
            focus,
            doc: None,
            mode: Mode::Edit,
            sections: folding::Sections::default(),
            text: SharedString::default(),
            scan: Rc::new(Scan::default()),
            steady,
            typing: replacing::Typing::default(),
            styles,
            underlines,
            code_rows,
            syntax,
            code_colouring: Default::default(),
            misspelt: Vec::new(),
            seen_caret: None,
            focus_on_load: false,
            caret_on_load: None,
            reader,
            read_extensions,
            read_colours,
            note_folder,
            trashed: trashed::Trashed::new(cx),
            todos: todos::Todos::new(window, cx),
            days: days::Days::default(),
            board: note_board::NoteBoard::default(),
            explorer: explore::Explorer::new(cx),
            backdrop: backdrop::Backdrop::default(),
            saved: saved::Saved::new(cx),
            copied: None,
            read: None,
            read_show: reading::Show::Editor,
            mode_turn: 0,
            previous_segment: None,
            mode_turning: false,
            mode_fade: None,
            tick: None,
            read_job: 0,
            mode_anchor: None,
            read_scroll: None,
            zoom: None,
            zoom_showing: 0,
            history_failed: false,
            callouts: Vec::new(),
            last_callout: 0,
            hotkeys_told: Vec::new(),
            renaming: None,
            index: Arc::new(Index::default()),
            indexed: false,
            linked,
            relinks: Vec::new(),
            palette: None,
            palette_showing: 0,
            search: None,
            find: None,
            past: info::past::Past::new(cx),
            image_bar: None,
            folder_panel: None,
            chooser: None,
            tag_panel: None,
            add_tag: None,
            mentions: None,
            merge: None,
            new_note_name: None,
            keep_search: None,
            info: if alone {
                None
            } else {
                Self::remembered_info(cx)
            },
            info_showings: 0,
            export_folder: None,
            printing: false,
            marks,
            jump: None,
            landed: None,
            landed_file: None,
            reveal: None,
            marks_version: 0,
            read_marks: None,
            remembered: None,
            remembering: None,
            resuming: false,
            rescan: None,
            _watcher: None,
            _subscriptions: subscriptions,
        }
    }

    /// Reads the notes folder, then reads it again whenever something in it changes.
    /// Every read runs off the main thread.
    fn keep_current(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (changed, changes) = async_channel::unbounded::<()>();
        self.rescan = Some(changed.clone());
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
                // The names the days' and the links' folders have now: they can be changed
                // between reads.
                let Ok((daily, links, templates, reading)) = this.read_with(cx, |this, _| {
                    (
                        this.daily_folder.clone(),
                        this.links_folder.clone(),
                        this.templates_folder.clone(),
                        this.filing.reading(),
                    )
                }) else {
                    return;
                };
                let scanned = cx
                    .background_spawn(async move {
                        let places = Places {
                            daily: &daily,
                            links: &links,
                            templates: &templates,
                        };
                        cloud::scan(&scan_root, places)
                    })
                    .await;
                let shown = this.update_in(cx, |this, window, cx| match scanned {
                    Ok(library) => {
                        this.set_library(library, window, cx);
                        Some((this.library.clone(), this.index.clone()))
                    }
                    Err(error) => {
                        eprintln!("russmd: {error}");
                        this.scanned = true;
                        this.sheet = SheetState::Problem(error.to_string().into());
                        cx.notify();
                        None
                    }
                });
                let Ok(read) = shown else {
                    return;
                };
                // The text of the notes is read after the list is on show, and only
                // for the notes that have changed, so a launch is not kept waiting.
                if let Some((library, index)) = read {
                    let history = cx.update(|_, cx| versions::of(&library.root, cx));
                    let Ok(history) = history else {
                        return;
                    };
                    let index = cx
                        .background_spawn(async move {
                            let read = index.updated(&library);
                            for (rel, was, now, when) in read.changed_since(&index) {
                                history.found_changed(rel, was, now, when, false);
                            }
                            read
                        })
                        .await;
                    let kept = this.update_in(cx, |this, window, cx| {
                        this.set_index(index, window, cx);
                        this.filing.has_read(reading);
                        this.refresh_links(window, cx);
                    });
                    if kept.is_err() {
                        return;
                    }
                }
                if changes.recv().await.is_err() {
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
        self.date_now(cx);
        self.daily = library
            .notes
            .iter()
            .filter(|note| !note.blank)
            .filter_map(|note| note.daily_date())
            .collect();
        self.days.are_stale();
        let previous = std::mem::replace(&mut self.library, Arc::new(library));
        // The user's own are remembered, so that a ready-made one of the same name does not
        // come back when they go.
        let mut settings = Session::global(cx).settings.clone();
        if settings.keep_own_templates(&self.library) {
            let library = self.library.clone();
            Session::change(cx, move |session| {
                session.settings.keep_own_templates(&library);
            });
        }
        let templates = settings.templates(&self.library);
        if templates_of(&self.root, cx) != templates {
            // The menu bar lists them.
            cx.defer(crate::menu_bar::refresh);
        }
        // The Settings window shows these.
        cx.set_global(LibraryCounts {
            library: self.library.clone(),
            templates,
            templates_missing: settings.ready_made_missing(&self.library),
            root: self.root.clone(),
            notes: self.library.notes.len(),
            links: self.library.links.len(),
            folders: self.library.folder_count(),
            tree: preferences::folders_of(&self.library, &self.links_folder),
        });

        // A selected or open folder may have gone, or be the templates' own by now, which the
        // sidebar does not have.
        if let Selection::Folder(folder) = &self.selection
            && (!self.library.has_folder(folder) || self.is_template(folder))
        {
            self.selection = Selection::AllNotes;
        }
        self.refresh_links(window, cx);
        let library = self.library.clone();
        self.expanded
            .retain(|folder| library.has_folder(folder) || library.collection_at(folder).is_some());
        self.refresh_list(Some(&previous), cx);
        self.tidy_picked(window, cx);
        if let Some(at) = self
            .filing
            .reveal
            .as_ref()
            .and_then(|note| self.row_of(note))
        {
            self.reveal_row(at);
            self.filing.reveal = None;
        }

        match self.open.clone() {
            Some(open) => match (previous.note_at(&open), self.library.note_at(&open)) {
                // Still there, and not written since.
                (Some(before), Some(now)) if before.modified == now.modified => {}
                // Written since (by the app's own save, as a rule), or not in this
                // reading of the folder: renamed, moved or deleted from outside, or made
                // or renamed by the app after the reading began. The file itself says
                // which.
                _ => self.check_disk(window, cx),
            },
            // The app opens on today's note, or on the note it was last on if Settings
            // asks for that (the plan, section 3.2).
            None if first => match self.asked.take() {
                Some(asked) => self.answer(asked, window, cx),
                None if matches!(self.sheet, SheetState::Loading) => {
                    self.open_at_launch(window, cx);
                }
                // Todo, Links or Explore was gone to before the folder had been read.
                None => {}
            },
            None => {
                if matches!(self.sheet, SheetState::Loading)
                    && self.going_to.is_none()
                    && !self.resuming
                {
                    self.sheet = self.empty_state();
                }
            }
        }
        cx.notify();
    }

    /// Recomputes which notes the list shows. The scroll position is kept unless the
    /// notes themselves changed.
    fn refresh_list(&mut self, previous: Option<&Library>, cx: &App) {
        self.refresh_rows(previous, cx);
        self.refresh_board(cx);
    }

    fn refresh_rows(&mut self, previous: Option<&Library>, cx: &App) {
        if matches!(
            self.selection,
            Selection::Trash | Selection::Explore | Selection::Links(_)
        ) {
            // The list shows what is in the Trash instead (`trashed`).
            self.visible.clear();
            self.pinned_shown = 0;
            self.rows.clear();
            self.list.reset(0);
            return;
        }
        if self.selection == Selection::Todo {
            // The notes with items, in the order of the Todo page, and nothing pinned.
            let visible = self.todo_notes(cx);
            let unchanged = self.pinned_shown == 0
                && previous.is_some_and(|previous| {
                    visible.len() == self.visible.len()
                        && visible.iter().zip(&self.visible).all(|(now, before)| {
                            previous.notes.get(*before) == self.library.notes.get(*now)
                        })
                });
            self.visible = visible;
            self.pinned_shown = 0;
            self.rows = pinning::rows(self.visible.len(), 0, |_| None);
            if !unchanged {
                let top = self.list.logical_scroll_top();
                self.list.reset(self.rows.len());
                if previous.is_some() {
                    self.list.scroll_to(top);
                }
            }
            return;
        }
        let listing = self.listing(cx);
        let (order, scope) = (listing.order, &listing.scope);
        let tagged = match &self.selection {
            Selection::Tag(key) => Some(self.index.tagged(key)),
            _ => None,
        };
        let library = self.library.clone();
        let mut listed: Vec<_> = library
            .notes
            .iter()
            .enumerate()
            .filter(|(_, note)| scope.holds(&note.rel, note.kind()))
            .filter(|(_, note)| {
                tagged
                    .as_ref()
                    .is_none_or(|tagged| tagged.contains(&note.rel))
            })
            .filter(|(_, note)| !(listing.no_empty_days && self.leaves_out(note, cx)))
            .collect();
        order.arrange(&mut listed, |(_, note)| note);
        self.listed_in = Some(listing);
        // The pinned ones first, each group in the list's own order.
        let (listed, pinned) = pins::with(cx, |pins| {
            pins.pinned_first(&self.root, listed, |(_, note)| note.rel.as_path())
        });
        let visible: Vec<usize> = listed.into_iter().map(|(index, _)| index).collect();
        let unchanged = pinned == self.pinned_shown
            && previous.is_some_and(|previous| {
                visible.len() == self.visible.len()
                    && visible
                        .iter()
                        .zip(&self.visible)
                        .all(|(now, before)| previous.notes.get(*before) == library.notes.get(*now))
            });
        self.visible = visible;
        self.pinned_shown = pinned;
        // A tag's links come after its notes.
        let links = self.links_listed();
        let unchanged = unchanged
            && links == self.links_in_list
            && previous.is_some_and(|previous| previous.links == library.links);
        // The daily notes are parted by month, whichever way round they are.
        let today = self.today;
        self.rows = pinning::rows(self.visible.len(), pinned, |at| {
            let note = self.visible.get(at).and_then(|at| library.notes.get(*at));
            note.and_then(|note| {
                if let Order::Days { .. } = order {
                    return Some(pinning::month_group(note.daily));
                }
                let when = order.is_by_date().then(|| order.date_of(note))?;
                dates::local(when).map(|when| dates::group_label(when.date, today).into())
            })
            .or_else(|| (!links.is_empty()).then(|| lang::common::notes_caps().into()))
        });
        // Today is one of the days even when nothing is written in it yet.
        if let Order::Days { oldest_first } = order
            && library.daily_note(today).is_none()
        {
            let day = |at: usize| {
                let note = self.visible.get(at).and_then(|at| library.notes.get(*at));
                note.and_then(|note| note.daily)
            };
            pinning::put_today(&mut self.rows, today, oldest_first, pinned, day);
        }
        if !links.is_empty() {
            self.rows.push(pinning::Row::Label {
                text: lang::common::links_caps().into(),
                second: !self.rows.is_empty(),
            });
            self.rows
                .extend(links.iter().copied().map(pinning::Row::Link));
        }
        self.links_in_list = links;
        if !unchanged {
            let top = self.list.logical_scroll_top();
            self.list.reset(self.rows.len());
            if previous.is_some() {
                self.list.scroll_to(top);
            }
        }
    }

    /// What the app opens on: the note it was last on, when Settings asks for that and
    /// the note is still in the notes folder, and otherwise today's note. The record of
    /// the last note is read off the main thread.
    fn open_at_launch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let session = Session::global(cx);
        if !session.settings.reopen_last_note {
            self.open_today_at_launch(window, cx);
            return;
        }
        let dir = session.data_dir.clone();
        self.resuming = true;
        let read = cx.background_spawn(async move { LastNote::load(&dir) });
        cx.spawn_in(window, async move |this, cx| {
            let last = read.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.resuming = false;
                // Something was asked for while the record was being read: a shortcut
                // for today's note, or a click in the list.
                if this.open.is_some()
                    || this.going_to.is_some()
                    || this.day.is_some()
                    || !matches!(this.sheet, SheetState::Loading)
                {
                    return;
                }
                let last = last.unwrap_or_else(|error| {
                    eprintln!("russmd: {error}");
                    None
                });
                let note = last
                    .as_ref()
                    .and_then(|last| last.in_folder(&this.root))
                    .filter(|note| this.library.note_at(note).is_some())
                    .map(Path::to_path_buf);
                match note {
                    Some(note) => {
                        if this.daily_date(&note).is_some() {
                            this.list_the_days(cx);
                        }
                        this.show_note(note, window, cx);
                    }
                    None => this.open_today_at_launch(window, cx),
                }
            });
        })
        .detach();
    }

    /// Notes which note is on the sheet in the app's own folder, so that the next launch
    /// can open on it. Written off the main thread, after any earlier write.
    fn remember_open(&mut self, cx: &mut Context<Self>) {
        // The next launch opens the main window, on what was in it.
        if self.alone {
            return;
        }
        // One that has no file yet cannot be gone back to.
        let Some(open) = self.open.clone().filter(|_| !self.is_unwritten()) else {
            return;
        };
        if self.remembered.as_ref() == Some(&open) {
            return;
        }
        self.remembered = Some(open.clone());
        let last = LastNote {
            folder: self.root.clone(),
            note: open,
        };
        let dir = Session::global(cx).data_dir.clone();
        let before = self.remembering.take();
        self.remembering = Some(cx.background_spawn(async move {
            if let Some(before) = before {
                before.await;
            }
            if let Err(error) = last.save(&dir) {
                eprintln!("russmd: {error}");
            }
        }));
    }

    /// The folders that hold something other than ordinary notes, by name.
    fn places(&self) -> Places<'_> {
        Places {
            daily: &self.daily_folder,
            links: &self.links_folder,
            templates: &self.templates_folder,
        }
    }

    /// Which notes the list is of.
    fn scope(&self, cx: &App) -> Scope {
        let all = Session::global(cx).settings.all_notes();
        self.selection.scope(&self.daily_folder, all)
    }

    /// A day is to be on the sheet, and All notes does not list the days unless Settings
    /// says so: the list is of the days instead. Any other list stays, as it does when a
    /// note that is not in it is shown.
    fn list_the_days(&mut self, cx: &mut Context<Self>) {
        if self.selection == Selection::AllNotes && !Session::global(cx).settings.days_in_all_notes
        {
            self.selection = Selection::Today;
            self.refresh_list(None, cx);
            cx.notify();
        }
    }

    /// The other way about: a note that is not a day's is to be on the sheet, and the list
    /// is of the days, as it is when the app opens. It is of all the notes instead, so that
    /// the open note is in it. A template would be in neither, and the list stays.
    fn list_the_notes(&mut self, note: &Path, cx: &mut Context<Self>) {
        if self.selection == Selection::Today
            && self.library.note_at(note).is_some()
            && self.row_of(note).is_none()
            && !self.is_template(note)
        {
            self.selection = Selection::AllNotes;
            self.refresh_list(None, cx);
            cx.notify();
        }
    }

    /// Whether the note on the sheet has no file yet, because nothing has been written in
    /// it. There is nothing to move, name or put in the Trash.
    fn is_unwritten(&self) -> bool {
        self.doc.as_ref().is_some_and(|doc| doc.unwritten)
    }

    /// The day the note at `rel` is the daily note for, if it is one.
    fn daily_date(&self, rel: &Path) -> Option<Date> {
        library::daily_date(&self.daily_folder, rel)
    }

    /// Settings changed. If the daily folder or the links folder has another name the notes
    /// folder is read again, since which notes are the days, and which files are links, has
    /// changed with it. Nothing on the disk is renamed: the notes in the folder named
    /// before stay there, as ordinary notes.
    fn named_folders_changed(&mut self, cx: &mut Context<Self>) {
        cx.defer(templates_changed);
        let named = Session::global(cx).settings.places();
        if named == self.places() {
            return;
        }
        let (daily, links) = (named.daily.to_owned(), named.links.to_owned());
        let templates = named.templates.to_owned();
        self.daily_folder = daily;
        self.links_folder = links;
        self.templates_folder = templates;
        self.read_folder_again();
        cx.notify();
    }

    fn empty_state(&self) -> SheetState {
        if let Some(day) = self.day {
            return SheetState::EmptyDay(day);
        }
        // A board shows which they are.
        if !self.picked.notes.is_empty() && self.is_board() != Some(true) {
            return SheetState::Several;
        }
        // With no note on it, the Todo view's sheet is its page.
        if self.selection == Selection::Todo {
            return SheetState::Todo;
        }
        if self.selection == Selection::Explore {
            return SheetState::Explore;
        }
        if matches!(self.selection, Selection::Links(_)) {
            return SheetState::Links;
        }
        if self.is_board() == Some(true) {
            return SheetState::Board;
        }
        SheetState::Empty(
            match (&self.selection, self.visible.is_empty()) {
                (Selection::AllNotes, true) => {
                    if self.library.notes.iter().any(|note| note.daily.is_some()) {
                        lang::notes::no_notes_but_the_daily_ones()
                    } else {
                        lang::notes::this_folder_has_no_notes_yet()
                    }
                }
                (Selection::Tag(_), true) if self.links_in_list.is_empty() => {
                    lang::notes::no_notes_have_this_tag()
                }
                (Selection::Tag(_), true) => lang::common::no_note_selected(),
                (Selection::Trash, _) => lang::common::no_note_selected(),
                (_, true) => lang::notes::no_notes_here(),
                (_, false) => lang::common::no_note_selected(),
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
                self.day = None;
                self.linked.set_note(Some(note.rel.clone()));
                self.open = Some(note.rel.clone());
                self.load_open_note(window, cx);
            }
            None => self.close_note(window, cx),
        }
    }

    /// Shows no note. What was open is saved first.
    fn close_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.alone {
            window.remove_window();
            return;
        }
        self.leave_note(window, cx).detach();
        self.open = None;
        self.relist_empty_days(cx);
        self.linked.set_note(None);
        self.sheet = self.empty_state();
        self.editor
            .update(cx, |editor, cx| editor.set_value("", window, cx));
        self.restyle(cx);
        if self.editor.focus_handle(cx).is_focused(window) {
            self.focus.focus(window, cx);
        }
        cx.notify();
    }

    fn select(&mut self, selection: Selection, window: &mut Window, cx: &mut Context<Self>) {
        self.choose(selection, window, cx);
        if self.selection == Selection::Today {
            // Today's note, begun now if this is the first time it is needed today.
            let today = self.date_now(cx);
            self.show_day(today, false, false, window, cx);
        } else if self.is_board() == Some(true) {
            self.show_board(window, cx);
        }
    }

    /// Selects a row of the sidebar, and lists what is in it. What was on the sheet stays,
    /// unless it was a page of the row before.
    fn choose(&mut self, selection: Selection, window: &mut Window, cx: &mut Context<Self>) {
        if selection != Selection::Trash {
            self.leave_trash();
        }
        match &selection {
            Selection::Tag(_) => crate::layout::change(cx, |layout| layout.tags_closed = false),
            Selection::Folder(_) => {
                crate::layout::change(cx, |layout| layout.folders_closed = false)
            }
            _ => {}
        }
        // A kept search goes with what it found, and leaves the field to nothing else.
        let kept = |selection: &Selection| matches!(selection, Selection::Search(_));
        if kept(&self.selection) && !kept(&selection) {
            self.search = None;
            self.landed = None;
        }
        if matches!(
            selection,
            Selection::Todo | Selection::Explore | Selection::Links(_)
        ) && self.open.is_some()
        {
            self.return_note.clone_from(&self.open);
        }
        self.selection = selection;
        self.refresh_list(None, cx);
        if !matches!(self.selection, Selection::Links(_)) {
            self.leave_links(window, cx);
        }
        // What was selected in the list before is not selected in this one.
        if !self.picked.notes.is_empty() {
            self.forget_picked();
            self.sheet = self.empty_state();
        }
        // The Todo page belongs to the Todo view, and goes with it.
        if matches!(self.sheet, SheetState::Days | SheetState::Board)
            || (self.selection != Selection::Todo && matches!(self.sheet, SheetState::Todo))
            || (self.selection != Selection::Explore && self.exploring())
            || (!matches!(self.selection, Selection::Links(_)) && self.shows_links())
        {
            // The keyboard does not go with the page, or no key would do anything.
            if self.explorer.focus.is_focused(window) || self.saved.has_keyboard(window, cx) {
                self.focus.focus(window, cx);
            }
            self.sheet = self.empty_state();
        }
        cx.notify();
    }

    /// Shows a note asked for from another window: the list in Settings of what
    /// assistants have changed, and the note of instructions for them.
    pub fn show_note_from_outside(
        &mut self,
        note: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_note(note, window, cx);
    }

    fn show_note(&mut self, note: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if self.alone {
            if self.open.as_ref() != Some(&note) {
                self.show_in_main(note, cx);
            }
            return;
        }
        // A note is on a sheet, and the Explore and Links pages have none.
        let day = self.daily_date(&note);
        if matches!(self.selection, Selection::Explore | Selection::Links(_)) {
            self.select(Selection::AllNotes, window, cx);
            if day.is_some() {
                self.list_the_days(cx);
            }
        }
        if day.is_none() {
            self.list_the_notes(&note, cx);
        }
        // It may have been chosen in the palette, a calendar or another note.
        let listed = self.row_of(&note);
        if let Some(at) = listed {
            self.reveal_row(at);
        }
        self.going_to = None;
        self.trashed.shown = None;
        self.forget_picked();
        if self.open.as_ref() == Some(&note) && matches!(self.sheet, SheetState::Note) {
            return;
        }
        self.day = None;
        self.leave_note(window, cx).detach();
        self.linked.set_note(Some(note.clone()));
        // A different note starts at its top, whatever the last one was scrolled to. One
        // that has not been downloaded says so while the read that fetches it runs.
        let in_cloud = self
            .library
            .note_at(&note)
            .is_some_and(|listed| listed.cloud);
        self.open = Some(note);
        self.relist_empty_days(cx);
        if let Some(at) = self.open_row().filter(|_| listed.is_none()) {
            self.reveal_row(at);
        }
        self.sheet = if in_cloud {
            SheetState::Fetching
        } else {
            SheetState::Loading
        };
        self.load_open_note(window, cx);
        cx.notify();
    }

    /// The sheet is about to show something else: what was on it is saved, and what
    /// belonged to it goes. What comes back is the note's new path, if putting it away
    /// renamed it.
    fn leave_note(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Task<Option<PathBuf>> {
        self.settle_address(window, cx);
        self.relink_unread(cx);
        self.put_away_find(false, window, cx);
        self.put_away_image_bar(window, cx);
        self.landed = None;
        self.landed_file = None;
        // A place asked for in the note before is not a place in this one.
        self.reveal = None;
        self.put_away_quietly(window, cx)
    }

    fn show_all(&mut self, _: &ShowAllNotes, window: &mut Window, cx: &mut Context<Self>) {
        let returning = matches!(
            self.sheet,
            SheetState::Todo
                | SheetState::Days
                | SheetState::Board
                | SheetState::Explore
                | SheetState::Links
        );
        self.select(Selection::AllNotes, window, cx);
        if returning && let Some(note) = self.return_note.take() {
            if self.library.note_at(&note).is_some() {
                self.show_note(note, window, cx);
            } else if let Some(day) = self.daily_date(&note).filter(|day| *day == self.today) {
                // Today's, with nothing written in it yet.
                self.show_day(day, false, false, window, cx);
            }
        }
    }

    fn show_inbox(&mut self, _: &ShowInbox, window: &mut Window, cx: &mut Context<Self>) {
        self.select(Selection::Inbox, window, cx);
    }

    fn show_folder(&mut self, action: &ShowFolder, window: &mut Window, cx: &mut Context<Self>) {
        // Its row in the tree is there to be seen.
        for above in action.folder.ancestors().skip(1) {
            if !above.as_os_str().is_empty() {
                self.expanded.insert(above.to_path_buf());
            }
        }
        self.select(Selection::Folder(action.folder.clone()), window, cx);
    }

    fn toggle_folder(&mut self, action: &ToggleFolder, _: &mut Window, cx: &mut Context<Self>) {
        if !self.expanded.remove(&action.folder) {
            self.expanded.insert(action.folder.clone());
        }
        cx.notify();
    }

    /// Lists the notes with a tag: from its row in the sidebar, a chip in a note or the
    /// palette. The tags above it in the sidebar's tree are opened to show its row.
    fn show_tag(&mut self, action: &ShowTag, window: &mut Window, cx: &mut Context<Self>) {
        let key = russmd_core::tags::key(action.tag.trim_start_matches('#'));
        if !russmd_core::tags::is_name(&key) {
            return;
        }
        for above in russmd_core::tags::with_parents(&key) {
            if above != key {
                self.expanded_tags.insert(above.to_owned());
            }
        }
        // From Links it is the links that are wanted, with the notes after them.
        if self.shows_links() {
            crate::layout::change(cx, |layout| layout.tags_closed = false);
            self.show_links_page(Place::Tag(key), window, cx);
        } else {
            self.select(Selection::Tag(key), window, cx);
        }
    }

    fn toggle_tag(&mut self, action: &ToggleTag, _: &mut Window, cx: &mut Context<Self>) {
        let key = russmd_core::tags::key(&action.tag);
        if !self.expanded_tags.remove(&key) {
            self.expanded_tags.insert(key);
        }
        cx.notify();
    }

    fn open_note(&mut self, action: &OpenNote, window: &mut Window, cx: &mut Context<Self>) {
        // Opening the kept version is the answer to the callout that offered it.
        self.callouts.retain(|callout| {
            !callout
                .offers
                .iter()
                .any(|offer| offer.note() == Some(&action.note))
        });
        self.show_note(action.note.clone(), window, cx);
    }

    // ----- Sidebar ---------------------------------------------------------------------

    fn render_sidebar(
        &self,
        width: f32,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let weak = cx.weak_entity();
        let all = self
            .library
            .count(&Session::global(cx).settings.all_notes());
        let inbox = self.library.count(&Scope::inbox());

        let layout = crate::layout::get(cx);
        let mut rows = div()
            .id("sidebar-rows")
            .track_scroll(&self.tree_scroll)
            .flex()
            .flex_col()
            .gap(px(2.))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(
                fixed_row(
                    SidebarRow::Today,
                    None,
                    self.selection == Selection::Today,
                    palette,
                )
                .child(self.days_chevron(palette)),
            )
            .child(fixed_row(
                SidebarRow::AllNotes,
                self.scanned.then_some(all),
                self.selection == Selection::AllNotes,
                palette,
            ))
            .child(
                fixed_row(
                    SidebarRow::Inbox,
                    (inbox > 0).then_some(inbox),
                    self.selection == Selection::Inbox,
                    palette,
                )
                .accepts_notes(PathBuf::from(INBOX_FOLDER), palette),
            )
            .child(self.render_todo_row(palette))
            .child(self.render_links_row(palette, cx))
            .child(self.render_explore_row(palette));
        // Collections take the place of Folders on the Links page, if Settings says so.
        let collections = self.collections_in_sidebar(cx);
        if !collections {
            rows = rows.child(
                section_heading(
                    lang::notes::folders(),
                    layout.folders_closed,
                    Box::new(ToggleFoldersSection),
                    palette,
                )
                .accepts_folders(PathBuf::new(), palette),
            );
        }
        let mut folders = Vec::new();
        let mut above = 0;
        if collections {
            let (section, count) = self.render_collection_rows(palette, cx);
            above = count;
            rows = rows.child(section);
        } else if !layout.folders_closed {
            folders = self.folder_rows();
            let (mut section, range) = section_rows(&self.tree_scroll, 0, folders.len());
            for id in range {
                let (folder, depth) = folders[id];
                section = self.folder_row(section, folder, depth, id, palette, &weak, cx);
            }
            rows = rows.child(reveal_rows("folder-rows", section));
        }
        let searches = &Session::global(cx).settings.searches;
        if !searches.is_empty() {
            rows = rows.child(section_heading(
                lang::notes::searches(),
                layout.searches_closed,
                Box::new(ToggleSearchesSection),
                palette,
            ));
            if !layout.searches_closed {
                above += searches.len();
                let section = self.render_kept_searches(searches, palette);
                rows = rows.child(reveal_rows("search-rows", section));
            }
        }
        if !self.tags.is_empty() {
            rows = rows.child(section_heading(
                lang::common::tags(),
                layout.tags_closed,
                Box::new(ToggleTagsSection),
                palette,
            ));
            if !layout.tags_closed {
                rows = rows.child(reveal_rows(
                    "tag-rows",
                    self.tag_rows(folders.len() + above, palette),
                ));
            }
        }
        // A right-click below the rows, or on the heading, is about the folders as a whole.
        let rows = rows.on_mouse_down(
            MouseButton::Right,
            cx.listener(|this, event: &MouseDownEvent, window, cx| {
                menus::show(this.sidebar_menu(), event.position, window, cx);
            }),
        );

        column(&self.columns.sidebar, lang::common::sidebar(), window)
            .w(px(width))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .pt(px(16.))
            .pr(px(8.))
            .pb(px(12.))
            .pl(px(12.))
            .relative()
            // The traffic lights sit here, which macOS draws, and Settings beside them.
            .child(div().h(px(36.)).flex_none())
            .child(self.render_settings_button(palette))
            .child(rows)
            // The foot stays where it is; the rows above scroll in what is left.
            .child(self.render_foot(palette, cx))
    }

    /// The rows of the sidebar's folders, each with how deep it is. The templates' own is
    /// not among them (decision 94).
    fn folder_rows(&self) -> Vec<(&Folder, usize)> {
        let mut rows = Vec::new();
        let folders = self.library.sidebar_folders(&self.templates_folder);
        self.open_folders(folders, 0, &mut rows);
        rows
    }

    fn open_folders<'a>(
        &self,
        folders: impl IntoIterator<Item = &'a Folder>,
        depth: usize,
        rows: &mut Vec<(&'a Folder, usize)>,
    ) {
        for folder in folders {
            rows.push((folder, depth));
            if self.expanded.contains(&folder.rel) {
                self.open_folders(&folder.children, depth + 1, rows);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn folder_row<E: ParentElement>(
        &self,
        mut parent: E,
        folder: &Folder,
        depth: usize,
        id: usize,
        palette: &Palette,
        weak: &WeakEntity<Self>,
        cx: &App,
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

        let chevron = (!folder.children.is_empty()).then(|| {
            let toggle = ToggleFolder {
                folder: folder.rel.clone(),
            };
            div()
                .id(("folder-chevron", id))
                .role(Role::Button)
                .aria_label(lang::notes::folders_in(&folder.name))
                .aria_expanded(open)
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
        let description = self.folder_description(&folder.rel, cx);
        parent = parent.child(
            div()
                .id(("folder", id))
                .role(Role::Button)
                .aria_label(lang::notes::said_folder(&folder.name))
                .when_some(description, |row, description| {
                    row.aria_description(description.clone())
                        .tooltip(tip::words(description))
                })
                .aria_selected(selected)
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.))
                .pl(px(icon_left))
                .pr(px(8.))
                .h(px(TREE_ROW))
                .rounded(px(7.))
                .text_size(px(13.))
                .text_color(palette.fg)
                .map_selected(selected, palette)
                .children(chevron)
                .child(icon_at(
                    self.folder_icon(&folder.rel, cx),
                    16.,
                    match self.folder_colour(&folder.rel, cx) {
                        // Its own colour, selected or not.
                        Some(colour) => palette.folder_colour(colour),
                        None => palette.accent,
                    },
                ))
                .child(match self.renaming.as_ref() {
                    // The name is being typed: a field in place of the label.
                    Some(renaming) if renaming.folder && renaming.path == folder.rel => div()
                        .flex_1()
                        .min_w_0()
                        // A field's fill, drawn out past the text so the text stays put.
                        .mx(px(-5.))
                        .px(px(5.))
                        .rounded(px(5.))
                        .bg(palette.field)
                        .on_action(|_: &Escape, window, cx| {
                            window.dispatch_action(CancelName.boxed_clone(), cx);
                        })
                        .child(
                            // No padding and one line high, so the row does not move
                            // when the field takes the label's place.
                            Input::new(&renaming.input)
                                .aria_label(lang::common::folder_name())
                                .appearance(false)
                                .bordered(false)
                                .px_0()
                                .py_0()
                                .h_5()
                                .text_size(px(13.)),
                        ),
                    _ => div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(folder.name.clone()),
                })
                .accepts_notes(folder.rel.clone(), palette)
                .accepts_folders(folder.rel.clone(), palette)
                .on_drag(
                    DraggedFolder {
                        rel: folder.rel.clone(),
                        name: folder.name.clone().into(),
                    },
                    |dragged, picked_up, _, cx| {
                        cx.new(|_| DragPreview {
                            title: dragged.name.clone(),
                            picked_up,
                        })
                    },
                )
                .map(|mut row| {
                    let weak = weak.clone();
                    row.interactivity().external_drag_payload(
                        move |dragged: &DraggedFolder, window, cx| {
                            weak.update(cx, |this, cx| {
                                this.save(window, cx);
                                files_to_drag(&this.root, std::slice::from_ref(&dragged.rel), true)
                            })
                            .ok()
                        },
                    );
                    row
                })
                .on_mouse_down(MouseButton::Right, {
                    let weak = weak.clone();
                    let folder = folder.rel.clone();
                    move |event, window, cx| {
                        // This row's menu, not the sidebar's.
                        cx.stop_propagation();
                        let entries = weak
                            .update(cx, |this, _| this.folder_menu(&folder))
                            .unwrap_or_default();
                        menus::show(entries, event.position, window, cx);
                    }
                })
                .on_click(move |_, window, cx| window.dispatch_action(show.boxed_clone(), cx)),
        );
        parent
    }

    /// The tags the tree shows, each with its place among all the tags: those with every tag
    /// they are nested in open.
    fn visible_tags(&self) -> Vec<(usize, &TagCount)> {
        self.tags
            .iter()
            .enumerate()
            .filter(|(_, tag)| {
                russmd_core::tags::with_parents(&tag.key)
                    .filter(|above| *above != tag.key)
                    .all(|above| self.expanded_tags.contains(above))
            })
            .collect()
    }

    /// The sidebar's tree of tags: each tag at the top, and under an open one the tags
    /// nested in it, laid out as the folders are.
    fn tag_rows(&self, folders: usize, palette: &Palette) -> gpui_kit::Div {
        let visible = self.visible_tags();
        let (mut parent, range) = section_rows(&self.tree_scroll, folders, visible.len());
        for &(id, tag) in &visible[range] {
            let depth = tag.depth();
            let has_children = self
                .tags
                .get(id + 1)
                .is_some_and(|next| russmd_core::tags::is_under(&next.key, &tag.key));
            let open = self.expanded_tags.contains(&tag.key);
            let selected = self.tag_on_show() == Some(tag.key.as_str());
            let icon_left = if depth == 0 {
                23.
            } else {
                30. + 15. * (depth as f32 - 1.)
            };
            let key: SharedString = tag.key.clone().into();
            let chevron = has_children.then(|| {
                let toggle = ToggleTag { tag: key.clone() };
                div()
                    .id(("tag-chevron", id))
                    .role(Role::Button)
                    .aria_label(lang::notes::tags_in(&tag.name))
                    .aria_expanded(open)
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
            let menu_of = key.clone();
            let show = ShowTag { tag: key };
            parent = parent.child(
                div()
                    .id(("tag", id))
                    .role(Role::Button)
                    .aria_label(lang::notes::said_tag(tag.notes + tag.links, &tag.name))
                    .aria_selected(selected)
                    .relative()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.))
                    .pl(px(icon_left))
                    .pr(px(8.))
                    .h(px(TREE_ROW))
                    .rounded(px(7.))
                    .text_size(px(13.))
                    .text_color(palette.fg)
                    .map_selected(selected, palette)
                    .children(chevron)
                    .child(icon(
                        Icon::Tag,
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
                            .child(tag.leaf().to_owned()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(11.))
                            .font_weight(FontWeight::NORMAL)
                            .text_color(palette.muted)
                            .child((tag.notes + tag.links).to_string()),
                    )
                    .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                        // This row's menu, not the sidebar's.
                        cx.stop_propagation();
                        menus::show(Self::tag_menu(&menu_of), event.position, window, cx);
                    })
                    .on_click(move |_, window, cx| window.dispatch_action(show.boxed_clone(), cx)),
            );
        }
        parent
    }

    // ----- Note list -------------------------------------------------------------------

    fn render_list(
        &self,
        frame: &columns::Frame,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.selection == Selection::Trash {
            return self
                .render_trash_list(frame, palette, window, cx)
                .into_any_element();
        }
        let body = if let Some(found) = self.render_search_results(palette, cx) {
            found
        } else if self.rows.is_empty() {
            div()
                .flex_1()
                .flex()
                .justify_center()
                .pt(px(24.))
                .text_size(px(12.5))
                .text_color(palette.muted)
                .children(self.scanned.then_some(lang::common::no_notes()))
                .into_any_element()
        } else {
            let rows = list(
                self.list.clone(),
                cx.processor({
                    let palette = palette.clone();
                    move |this, index: usize, window, cx| match this.rows.get(index) {
                        Some(pinning::Row::Link(at)) => {
                            this.render_listed_link(*at, &palette, window, cx)
                        }
                        _ => this.render_list_row(index, &palette, cx),
                    }
                }),
            )
            .flex_1()
            .min_h_0();
            picking::with_room_below(rows, self.list.clone(), self.rows.len()).into_any_element()
        };

        let header = self.render_list_header(palette, window, cx);
        let list = column(&self.columns.list, lang::common::notes_label(), window);
        // In a field in the list these are the field's.
        let list = if self.can_pick(window) {
            list.on_action(cx.listener(Self::select_all_notes))
        } else {
            list
        };
        list.on_key_down(cx.listener(Self::type_to_select))
            .w(px(frame.list_width()))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .border_color(palette.hairline)
            .border_l(px(frame.rule_beside_list(palette)))
            .px(px(8.))
            .py(px(12.))
            // With no sidebar the traffic lights are over the list, and it starts below.
            .child(frame.above_list())
            .child(header)
            .children(self.render_folder_description(palette, cx))
            .child(body)
            .into_any_element()
    }

    fn render_list_row(&self, row: usize, palette: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let index = match self.rows.get(row) {
            Some(pinning::Row::Note(index)) => *index,
            Some(pinning::Row::Label { text, second }) => {
                return pinning::render_label(text.clone(), *second, palette);
            }
            Some(pinning::Row::Unwritten(day)) => {
                return self.render_unwritten_row(row, *day, palette);
            }
            Some(pinning::Row::Link(_)) | None => return div().into_any_element(),
        };
        let Some(note) = self
            .visible
            .get(index)
            .and_then(|at| self.library.notes.get(*at))
        else {
            return div().into_any_element();
        };
        let selected = self.row_is_selected(row);
        let joins =
            |row: Option<usize>| selected && row.is_some_and(|row| self.row_is_selected(row));
        // With several selected, the keyboard's ring is on the one it is at.
        let mut row_palette = palette.clone();
        row_palette.ringed &= self
            .picked
            .lead
            .as_ref()
            .is_none_or(|lead| *lead == note.rel);
        let rule = joins(row.checked_add(1)) || (!selected && self.row_has_rule(row));
        // The date is the one the list is in order of, where that is a date.
        let order = self.order(cx);
        let date = match (order, note.daily) {
            (Order::Days { .. }, Some(day)) => dates::relative_day(day, self.today),
            _ => self.listed_date(note, cx),
        };
        let rel = note.rel.clone();
        let naming = self
            .renaming
            .as_ref()
            .filter(|renaming| !renaming.folder && renaming.path == note.rel);
        let dragged = self.selected_with(&note.rel);
        let title: SharedString = match dragged.len() {
            0 | 1 => emoji::shown(&note.title).into_owned().into(),
            several => lang::notes::notes(several).into(),
        };
        // Not downloaded yet: the title steps back, and a cloud sits beside the date.
        let in_cloud = note.cloud;

        div()
            .id(("note", index))
            .role(Role::Button)
            .aria_label(emoji::shown(&note.title).into_owned())
            .aria_description(if in_cloud {
                lang::notes::not_downloaded(&date)
            } else {
                date.clone()
            })
            .aria_selected(selected)
            .relative()
            .w_full()
            .flex()
            .flex_col()
            .pt(px(10.))
            .px(px(12.))
            .pb(px(11.))
            // Selected rows that touch are one shape.
            .rounded_t(px(if joins(row.checked_sub(1)) { 0. } else { 10. }))
            .rounded_b(px(if joins(row.checked_add(1)) { 0. } else { 10. }))
            .when_selected_note(selected, &row_palette)
            .child(match naming {
                // The title is being typed: a field in place of it, drawn out past the
                // text so that the text stays put.
                Some(renaming) => div()
                    .mx(px(-5.))
                    // The field is taller than the line of text it stands in for.
                    .my(px(-6.5))
                    .px(px(5.))
                    .rounded(px(5.))
                    .bg(palette.bg)
                    .shadow(palette.drop_ring_shadow())
                    .on_action(|_: &Escape, window, cx| {
                        window.dispatch_action(CancelName.boxed_clone(), cx);
                    })
                    .child(
                        Input::new(&renaming.input)
                            .aria_label(lang::notes::note_title())
                            .appearance(false)
                            .bordered(false)
                            .px_0()
                            .py_0()
                            .h(px(19.))
                            .font_family(SANS)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(14.5)),
                    ),
                None => div()
                    .font_family(SANS)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(14.5))
                    .line_height(relative(1.3))
                    .text_color(if in_cloud {
                        palette.secondary
                    } else {
                        palette.fg
                    })
                    .truncate()
                    .child(emoji::shown(&note.title).into_owned()),
            })
            .children(if note.blank {
                Some(under_title(NOTHING_WRITTEN.into(), palette.muted))
            } else {
                (!note.snippet.is_empty())
                    .then(|| under_title(note.snippet.clone().into(), palette.secondary))
            })
            .child(
                div()
                    .mt(px(6.))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .text_size(px(11.))
                    .text_color(palette.muted)
                    .children(
                        note.rel
                            .parent()
                            .filter(|p| !p.as_os_str().is_empty())
                            .map(|p| {
                                div()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.))
                                    .child(icon(Icon::Folder, 12., palette.muted))
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .child(list_header::folder_name(p)),
                                    )
                            }),
                    )
                    .child(div().ml_auto().flex_none().child(date))
                    .children(in_cloud.then(|| icon(Icon::Cloud, 12., palette.muted))),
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
            .on_drag(
                DraggedNotes {
                    notes: dragged,
                    title,
                },
                |dragged, picked_up, _, cx| {
                    cx.new(|_| DragPreview {
                        title: dragged.title.clone(),
                        picked_up,
                    })
                },
            )
            .map(|mut row| {
                // Dragged out of the window, the notes are files, which another app or
                // Finder takes a copy of.
                let this = cx.weak_entity();
                row.interactivity().external_drag_payload(
                    move |dragged: &DraggedNotes, window, cx| {
                        this.update(cx, |this, cx| {
                            // What has been typed goes with them.
                            this.save(window, cx);
                            files_to_drag(&this.root, &dragged.notes, false)
                        })
                        .ok()
                    },
                );
                row
            })
            .on_mouse_down(MouseButton::Right, {
                let note = note.rel.clone();
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    let notes = this.selected_with(&note);
                    let mut entries = this.note_menu(&notes, cx);
                    if this.selected_notes() == notes {
                        // Before Move to Trash, which stays the last.
                        let at = entries.len().saturating_sub(2);
                        let deselect = Entry::item(lang::notes::deselect(), DeselectNote);
                        entries.splice(at..at, [Entry::Separator, deselect]);
                    }
                    menus::show(entries, event.position, window, cx);
                })
            })
            .on_click(move |event, window, cx| {
                let held = event.modifiers();
                let note = rel.clone();
                let action: Box<dyn Action> = if event.click_count() == 2 {
                    Box::new(OpenNoteInWindow { note })
                } else if held.platform {
                    Box::new(ToggleNoteSelected { note })
                } else if held.shift {
                    Box::new(ExtendSelection { note })
                } else {
                    Box::new(OpenNote { note })
                };
                window.dispatch_action(action, cx);
            })
            .into_any_element()
    }

    /// Whether the note of a row is open, or is one of those selected.
    fn row_is_selected(&self, row: usize) -> bool {
        match self.rows.get(row) {
            Some(pinning::Row::Note(index)) => self
                .visible
                .get(*index)
                .and_then(|at| self.library.notes.get(*at))
                .is_some_and(|note| {
                    self.open.as_ref() == Some(&note.rel) || self.picked.notes.contains(&note.rel)
                }),
            Some(pinning::Row::Unwritten(day)) => {
                self.open.as_ref() == Some(&russmd_core::daily::rel(&self.daily_folder, *day))
            }
            _ => false,
        }
    }

    /// Whether there is a hairline under a row that is not selected. It is dropped directly
    /// above the selected row, and under the last row of a group, where the next label
    /// separates.
    fn row_has_rule(&self, row: usize) -> bool {
        !self.row_is_selected(row + 1)
            && !matches!(self.rows.get(row + 1), Some(pinning::Row::Label { .. }))
    }

    /// The row of today in the list of the days while nothing is written in it, and there is
    /// no file. It is drawn as a note's is, and a click goes to the day.
    fn render_unwritten_row(&self, row: usize, day: Date, palette: &Palette) -> AnyElement {
        let selected = self.row_is_selected(row);
        let rule = !selected && self.row_has_rule(row);
        let when = dates::relative_day(day, self.today);
        div()
            .id("unwritten-day")
            .role(Role::Button)
            .aria_label(dates::long_date(day))
            .aria_description(lang::notes::nothing_written_yet(&when))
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
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(14.5))
                    .line_height(relative(1.3))
                    .truncate()
                    .child(dates::long_date(day)),
            )
            .child(under_title(NOTHING_WRITTEN.into(), palette.muted))
            .child(
                div()
                    .mt(px(6.))
                    .flex()
                    .justify_end()
                    .text_size(px(11.))
                    .text_color(palette.muted)
                    .child(when),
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
            .on_click(move |_, window, cx| {
                window.dispatch_action(Box::new(crate::actions::ShowDay { date: day }), cx);
            })
            .into_any_element()
    }

    // ----- Sheet -----------------------------------------------------------------------

    fn column_controls(
        frame: &columns::Frame,
        list: bool,
        palette: &Palette,
    ) -> impl IntoElement + use<> {
        use crate::actions::{ToggleNoteList, ToggleSidebar};
        let control = |id: &'static str,
                       label: &'static str,
                       symbol,
                       shown,
                       action: Box<dyn gpui_kit::Action>| {
            let tip_action = action.boxed_clone();
            let (hover, pressed) = (palette.hover, palette.pressed);
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(label)
                .size(px(27.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(7.))
                .hover(move |s| s.bg(hover))
                .active(move |s| s.bg(pressed))
                .child(icon(
                    symbol,
                    17.,
                    if shown {
                        palette.secondary
                    } else {
                        palette.muted
                    },
                ))
                .tooltip(move |window, cx| tip::boxed(label, tip_action.as_ref(), window, cx))
                .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
        };
        div()
            .flex()
            .flex_none()
            .child(control(
                "toggle-sidebar",
                if frame.sidebar_shown {
                    lang::notes::hide_sidebar()
                } else {
                    lang::notes::show_sidebar()
                },
                Icon::Sidebar,
                frame.sidebar_shown,
                Box::new(ToggleSidebar),
            ))
            .children(list.then(|| {
                control(
                    "toggle-note-list",
                    if frame.list_shown {
                        lang::notes::hide_note_list()
                    } else {
                        lang::notes::show_note_list()
                    },
                    Icon::NoteList,
                    frame.list_shown,
                    Box::new(ToggleNoteList),
                )
            }))
    }

    /// The bar along the top of every page, 50 high with a hairline under it. What goes in it
    /// is in one order (the design document, section 7.3): the buttons of the columns, what
    /// moves about, words, and at the right what the page can be told to do.
    fn top_bar(frame: &columns::Frame, compact: bool, palette: &Palette) -> gpui_kit::Div {
        div()
            .h(px(TOP_BAR))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(4.))
            .pl(px(if compact { 6. } else { 18. }))
            .pr(px(if compact { 6. } else { 16. }))
            .border_b_1()
            .border_color(palette.hairline)
            // In focus mode the traffic lights are over the bar, and it starts past them.
            .child(frame.beside_strip())
    }

    fn render_note_header(
        &self,
        frame: &columns::Frame,
        palette: &Palette,
        window: &mut Window,
        cx: &App,
    ) -> impl IntoElement + use<> {
        let available =
            f32::from(window.viewport_size().width) - frame.sidebar_width() - frame.list_width();
        let compact = available < 620.;
        let calendar = self.calendar_steps(cx);
        let span = calendar
            .as_ref()
            .map(|steps| todos::month::span_choice(steps.by_week, steps.by, compact, palette));
        let todo_calendar = calendar.is_some();
        let day = self.day_on_show();
        let comparing = self.comparing();
        let note = self.has_note_menu() && !comparing && !self.is_unwritten();
        let open_note = self
            .open
            .as_ref()
            .and_then(|open| self.library.note_at(open));

        Self::top_bar(frame, compact, palette)
            .children((!self.alone).then(|| Self::column_controls(frame, true, palette)))
            .children(day.map(|date| {
                if self.alone {
                    self.date_alone(date, compact, palette).into_any_element()
                } else {
                    self.date_controls(
                        date,
                        compact,
                        palette,
                        matches!(self.sheet, SheetState::Note),
                    )
                    .into_any_element()
                }
            }))
            // In the same place, so that they do not move between a day and the calendar.
            .children(calendar.map(|steps| todos::month::span_steps(steps, palette)))
            .children(span)
            .children(
                (matches!(self.sheet, SheetState::Todo) && Self::scope_in_header(available, cx))
                    .then(|| self.render_todo_scope(compact, palette)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .px(px(3.))
                    .truncate()
                    .text_size(px(12.))
                    .text_color(palette.secondary)
                    .children(match self.sheet {
                        _ if self.outside.is_some() => self
                            .outside
                            .as_ref()
                            .map(|outside| self.render_file_crumbs(outside, compact, palette, cx)),
                        // Cut to a digit or two, it would say nothing. The sidebar has the number.
                        SheetState::Todo if compact || (todo_calendar && available < 860.) => None,
                        SheetState::Todo => Some(
                            div()
                                .px(px(5.))
                                .child(self.todo_summary())
                                .into_any_element(),
                        ),
                        SheetState::Days => Some(
                            div()
                                .px(px(5.))
                                .child(self.days_summary(cx))
                                .into_any_element(),
                        ),
                        SheetState::Board => Some(
                            div()
                                .px(px(5.))
                                .child(self.board_summary())
                                .into_any_element(),
                        ),
                        SheetState::Trashed => self.trashed_words().map(|words| {
                            div().px(px(5.)).truncate().child(words).into_any_element()
                        }),
                        _ => open_note.filter(|_| day.is_none()).map(|note| {
                            self.render_crumbs(note, palette, !frame.list_shown || self.alone)
                                .into_any_element()
                        }),
                    }),
            )
            .children(
                matches!(self.sheet, SheetState::Todo)
                    .then(|| Self::render_show_done(palette, available, cx)),
            )
            .children(
                matches!(self.sheet, SheetState::Todo)
                    .then(|| Self::render_todo_views(palette, cx)),
            )
            // Something in the Trash can only be read, the Todo page is not a note, and
            // with no note selected there is nothing to switch.
            .children(comparing.then(|| self.render_comparison_controls(compact, palette)))
            .children(
                matches!(self.sheet, SheetState::Trashed)
                    .then(|| self.render_trashed_controls(palette)),
            )
            .children(
                (!comparing
                    && !matches!(
                        self.sheet,
                        SheetState::Trashed
                            | SheetState::Todo
                            | SheetState::Days
                            | SheetState::Board
                            | SheetState::Explore
                            | SheetState::Links
                            | SheetState::Several
                            | SheetState::Elsewhere
                            | SheetState::Empty(_)
                    ))
                .then(|| self.render_mode_switch(palette, window, cx, compact)),
            )
            .children(note.then(|| self.render_more_button(palette)))
            // The switch does not move when the first word is typed and the button comes.
            .children(
                self.is_unwritten()
                    .then(|| div().ml(px(4.)).w(px(28.)).flex_none()),
            )
    }

    fn active_segment(&self, cx: &App) -> Option<EditorStyle> {
        (self.mode == Mode::Edit).then(|| Session::global(cx).settings.editor_style())
    }

    fn render_mode_switch(
        &self,
        palette: &Palette,
        window: &mut Window,
        cx: &App,
        compact: bool,
    ) -> impl IntoElement + use<> {
        let active = self.active_segment(cx);
        let padding = if compact { 7. } else { SEGMENT_PADDING };
        let mut left = SWITCH_INSET;
        let segments = [Some(EditorStyle::Source), Some(EditorStyle::Inline), None].map(|editor| {
            let label = editor.map_or(lang::common::read(), EditorStyle::label);
            let width = segment_width(label, palette, window) + 2. * (padding - SEGMENT_PADDING);
            let place = (left, width);
            left += width;
            (editor, label, place)
        });
        let place = |target| {
            segments
                .iter()
                .find(|(editor, _, _)| *editor == target)
                .map_or(segments[0].2, |item| item.2)
        };
        let (left, width) = place(active);
        let (from_left, from_width) = place(self.previous_segment);
        let raised = div()
            .absolute()
            .top(px(SWITCH_INSET))
            .bottom(px(SWITCH_INSET))
            .rounded(px(6.))
            .bg(palette.bg)
            .shadow(palette.control_shadow());
        let raised = if self.mode_turn == 0 {
            // Not thrown yet: it is simply there.
            raised.left(px(left)).w(px(width)).into_any_element()
        } else {
            let still = motion::still();
            raised
                .with_animation(
                    ("mode-switch", self.mode_turn),
                    Animation::new(motion::moving(120)).with_easing(ease_out_quint()),
                    move |raised, delta| {
                        if still {
                            raised.left(px(left)).w(px(width)).opacity(delta)
                        } else {
                            raised
                                .left(px(from_left + (left - from_left) * delta))
                                .w(px(from_width + (width - from_width) * delta))
                        }
                    },
                )
                .into_any_element()
        };
        div()
            .relative()
            .flex()
            .flex_none()
            .p(px(SWITCH_INSET))
            .rounded(px(8.))
            .bg(palette.field)
            .child(raised)
            .children(segments.map(|(editor, label, _)| {
                segment_label(label, editor == active, palette)
                    .px(px(padding))
                    .tooltip(tip::plain(match editor {
                        Some(EditorStyle::Source) => lang::notes::edit_the_notes_markdown(),
                        Some(EditorStyle::Inline) => lang::notes::edit_the_note_as_it_reads(),
                        None => lang::notes::read_the_note(),
                    }))
                    .on_click(move |_, window, cx| {
                        window.dispatch_action(Box::new(SetNoteMode { editor }), cx)
                    })
            }))
    }

    /// The callouts above the note, if there are any.
    fn render_callouts(&self, palette: &Palette) -> Option<impl IntoElement + use<>> {
        // One that offers what is already on the sheet waits until it is closed.
        let callouts: Vec<&Callout> = self
            .callouts
            .iter()
            .filter(|callout| !self.is_comparing_for(callout))
            .collect();
        if callouts.is_empty() {
            return None;
        }
        Some(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(8.))
                .px(px(16.))
                .pt(px(12.))
                .children(callouts.into_iter().map(|callout| callout.render(palette))),
        )
    }

    /// The note's source in the editor. `with_reader` keeps the rendered note in the tree
    /// beside it, out of sight; it is left out while the rendered note is itself on the
    /// sheet, during the cross-fade between the two.
    fn render_edit_page(
        &self,
        with_reader: bool,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let inline = Session::global(cx).settings.editor_style() == EditorStyle::Inline;
        self.linked.set_inline(inline);
        if inline {
            return Self::with_slash_keys(div(), cx)
                .relative()
                .children(with_reader.then(|| self.render_reader_unseen(palette, cx)))
                .flex_1()
                .min_h_0()
                .child(self.inline.clone())
                .children((self.mode == Mode::Read).then(|| div().absolute().inset_0().occlude()))
                .into_any_element();
        }
        let weak = cx.weak_entity();
        let source = Session::global(cx).settings.source;
        let colours = Palette::source(cx).clone();
        let family = if source.menlo {
            "Menlo"
        } else {
            crate::theme::MONO
        };
        let size = f32::from(source.size.clamp(12, 18));
        Self::with_slash_keys(div(), cx)
            .relative()
            .children(with_reader.then(|| self.render_reader_unseen(palette, cx)))
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(colours.bg)
            .text_color(colours.fg)
            .pt(px(10.))
            // In a table `⇥`, `⇧⇥` and `↩` move through it (the plan, section 3.16).
            // They are taken before the editor state, which would indent or break the
            // line, and sent on as the table's named actions.
            .capture_action(cx.listener(|this, _: &IndentInline, window, cx| {
                if this.takes_table_keys(cx) {
                    cx.stop_propagation();
                    window.dispatch_action(Box::new(NextTableCell), cx);
                }
            }))
            .capture_action(cx.listener(|this, _: &OutdentInline, window, cx| {
                if this.takes_table_keys(cx) {
                    cx.stop_propagation();
                    window.dispatch_action(Box::new(PreviousTableCell), cx);
                }
            }))
            .capture_action(cx.listener(|this, action: &Enter, window, cx| {
                if action.secondary || action.shift {
                    return;
                }
                if this.takes_table_keys(cx) {
                    cx.stop_propagation();
                    window.dispatch_action(Box::new(NewTableRow), cx);
                } else if this.takes_list_keys(cx) {
                    cx.stop_propagation();
                    window.dispatch_action(Box::new(NextListItem), cx);
                }
            }))
            .capture_action(cx.listener(|this, _: &Redo, _, _| this.redoes()))
            // `esc` puts the formatting bar away first, and leaves the text selected.
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                if this.dismiss_format_bar(window, cx) {
                    cx.stop_propagation();
                }
            }))
            // The bar waits for the button to come up.
            .capture_any_mouse_down(cx.listener(|this, event: &MouseDownEvent, window, cx| {
                this.press_text(event.button, window, cx);
                this.format_bar_waits(event.button == MouseButton::Left, cx);
            }))
            .capture_any_mouse_up(cx.listener(|this, _, _, cx| {
                this.release_text();
                this.format_bar_waits(false, cx);
            }))
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.release_text();
                    this.format_bar_waits(false, cx);
                }),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        // Never made read-only: GPUI Kit clears an editor's undo history
                        // when it is, and a tick made in the read view is an edit that
                        // `⌘Z` should take back. See the cover below.
                        Editor::new(&self.editor)
                            .aria_label(lang::common::note_label())
                            .context_menu({
                                let weak = weak.clone();
                                move |menu, _, cx| {
                                    let entries = weak
                                        .read_with(cx, |this, cx| this.editor_menu(cx))
                                        .unwrap_or_default();
                                    menus::for_editor(menu, entries, cx)
                                }
                            })
                            // An image on the clipboard, or image files copied in
                            // Finder, go into `assets/`. Anything else is pasted as text.
                            .on_paste({
                                let weak = weak.clone();
                                move |item, window, cx| {
                                    weak.update(cx, |this, cx| this.pasted(item, window, cx))
                                        .unwrap_or(false)
                                }
                            })
                            .appearance(false)
                            .bordered(false)
                            .font_family(family)
                            .text_color(colours.fg)
                            .gutter_style(
                                gpui_kit::component::input::GutterStyle::default()
                                    .with_line_number_color(colours.muted)
                                    .with_active_line_number_color(colours.fg)
                                    .with_gap(px(10.))
                                    .with_line_number_font_size(px(size - 2.)),
                            )
                            .text_size(px(size))
                            .line_height(relative(1.6))
                            .h_full(),
                    )
                    .children(self.render_format_bar(palette, window, cx))
                    .children(self.render_slash_in_source(palette, cx)),
            )
            .children(source.status.then(|| {
                let pos = self.editor.read(cx).cursor_position();
                div()
                    .flex()
                    .flex_none()
                    .justify_end()
                    .border_t_1()
                    .border_color(colours.hairline)
                    .px(px(16.))
                    .py(px(5.))
                    .text_size(px(11.))
                    .font_family(family)
                    .text_color(colours.secondary)
                    .child(lang::notes::line_and_column(
                        pos.character + 1,
                        pos.line + 1,
                    ))
            }))
            // In read mode the editor is on show only for the moment the rendered
            // note takes to make. The keyboard has already left it; this keeps the
            // pointer off it too.
            .children((self.mode == Mode::Read).then(|| div().absolute().inset_0().occlude()))
            .into_any_element()
    }

    fn render_sheet(
        &self,
        frame: &columns::Frame,
        palette: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let page = match &self.sheet {
            SheetState::Note if self.comparing() => self.render_comparison(palette, cx),
            // Just after the switch is thrown the two views of the note are both on the
            // sheet, one fading out under the other fading in.
            SheetState::Note => match (self.read_show, self.mode_fade) {
                (reading::Show::Reader, Some(fade)) if fade.from == reading::Show::Editor => {
                    reading::cross_fade(
                        fade.number,
                        self.render_edit_page(false, palette, window, cx),
                        self.render_read_page(palette, cx).into_any_element(),
                    )
                }
                (reading::Show::Editor, Some(fade)) if fade.from == reading::Show::Reader => {
                    reading::cross_fade(
                        fade.number,
                        self.render_read_page(palette, cx).into_any_element(),
                        self.render_edit_page(false, palette, window, cx),
                    )
                }
                (reading::Show::Reader, _) => self.render_read_page(palette, cx).into_any_element(),
                (reading::Show::Nothing, _) => div()
                    .relative()
                    .flex_1()
                    .child(self.render_reader_unseen(palette, cx))
                    .into_any_element(),
                (reading::Show::Editor, _) => self.render_edit_page(true, palette, window, cx),
            },
            SheetState::EmptyDay(day) => self
                .render_day_without_note(*day, palette)
                .into_any_element(),
            SheetState::Trashed => self.render_trashed_page(palette, cx),
            SheetState::Todo => self.render_todo_page(palette, window, cx),
            SheetState::Days => self.render_days_page(palette, window, cx),
            SheetState::Board => self.render_note_board(palette, cx),
            SheetState::Several => self.render_several(palette).into_any_element(),
            SheetState::Elsewhere => self.render_elsewhere(palette).into_any_element(),
            state => div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .px(px(48.))
                .text_size(px(13.))
                .text_color(palette.muted)
                .children(
                    match state {
                        SheetState::Empty(message) | SheetState::Problem(message) => {
                            Some(message.clone())
                        }
                        SheetState::Fetching => Some(cloud::FETCHING.into()),
                        SheetState::Loading
                        | SheetState::Note
                        | SheetState::EmptyDay(_)
                        | SheetState::Trashed
                        | SheetState::Several
                        | SheetState::Elsewhere
                        | SheetState::Todo
                        | SheetState::Days
                        | SheetState::Board
                        | SheetState::Explore
                        | SheetState::Links => None,
                    }
                    // In a box of its own, so that a long message takes a second line
                    // and is not cut off at both ends.
                    .map(|message| div().min_w_0().text_center().child(message)),
                )
                .into_any_element(),
        };

        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .border_l(px(if frame.draws_sidebar() || frame.draws_list() {
                1.
            } else {
                0.
            }))
            .border_color(palette.hairline)
            .bg(palette.bg)
            .relative()
            .text_color(palette.fg)
            .children(self.render_backdrop(palette))
            .child(self.render_note_header(frame, palette, window, cx))
            .children(self.render_template_bar(palette, cx))
            .children(self.render_callouts(palette))
            .child(
                // The find bar sits over the note, at its top right.
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(page)
                    .children(self.render_offer(palette, cx))
                    .children(self.render_find(palette, cx))
                    .children(self.render_image_bar(palette)),
            )
            // Files dragged in from Finder (the plan, section 3.21). This is in front of the
            // rest, because the note's views keep the mouse from what is behind them, and
            // it lets everything but a dropped file through. While files are over the
            // sheet it has the ring a folder has under a dragged note.
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(12.))
                    .on_drag_move(|event: &DragMoveEvent<ExternalPaths>, window, cx| {
                        Self::dragged_over(event, window, cx);
                    })
                    .drag_over::<ExternalPaths>({
                        let ring = palette.drop_ring_shadow();
                        move |style, _, _, _| style.shadow(ring.clone())
                    })
                    .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                        this.dropped(paths, window, cx);
                    })),
            )
    }
}

impl Workspace {
    /// Whether what the menu bar shows of the note and the list is this window's to say:
    /// it is in front, or it is the main window and no note's window is.
    fn tells_menu_bar(&self, window: &Window, cx: &App) -> bool {
        window.is_window_active() || (!self.alone && !crate::note_window::is_in_front(cx))
    }

    /// What only a note has: pins, earlier versions, note info, its link, and images
    /// kept in the notes folder. A file from elsewhere has none of these.
    fn kept_note_actions(
        &self,
        root: gpui_kit::Stateful<gpui_kit::Div>,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        root.on_action(cx.listener(Self::toggle_pin_open_note))
            .on_action(cx.listener(Self::set_notes_pinned))
            .on_action(cx.listener(Self::add_image_or_file))
            .on_action(cx.listener(Self::add_image_from_url))
            .on_action(cx.listener(Self::paste_with_formatting))
            .on_action(cx.listener(Self::close_image_bar))
            .on_action(cx.listener(Self::share_open_note))
            .on_action(cx.listener(Self::share_notes))
            .on_action(cx.listener(Self::copy_note_link))
            .on_action(cx.listener(Self::toggle_note_info))
            .on_action(cx.listener(Self::close_note_info))
            .on_action(cx.listener(Self::set_info_tab))
            .on_action(cx.listener(Self::previous_info_tab))
            .on_action(cx.listener(Self::next_info_tab))
            .on_action(cx.listener(Self::previous_section))
            .on_action(cx.listener(Self::next_section))
            .on_action(cx.listener(Self::go_to_place))
            .on_action(cx.listener(Self::open_backlink))
            .on_action(cx.listener(Self::show_history))
            .on_action(cx.listener(Self::compare_copy))
            .on_action(cx.listener(Self::compare_conflict))
            .on_action(cx.listener(Self::keep_this_note))
            .on_action(cx.listener(Self::use_my_version))
            .on_action(cx.listener(Self::show_version))
            .on_action(cx.listener(Self::back_to_versions))
            .on_action(cx.listener(Self::older_version))
            .on_action(cx.listener(Self::newer_version))
            .on_action(cx.listener(Self::show_this_change))
            .on_action(cx.listener(Self::show_since_then))
            .on_action(cx.listener(Self::restore_version))
            .on_action(cx.listener(Self::copy_version))
            .on_action(cx.listener(Self::open_comparison))
            .on_action(cx.listener(Self::close_comparison))
            .on_action(cx.listener(Self::comparison_page_up))
            .on_action(cx.listener(Self::comparison_page_down))
            .on_action(cx.listener(Self::clear_note_history))
    }

    /// What is done to the note on the sheet, in any window that has one.
    fn note_actions(
        &self,
        root: gpui_kit::Stateful<gpui_kit::Div>,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        root.on_action(cx.listener(Self::open_note))
            // The menu bar has it greyed while nothing is selected.
            .when(self.can_move_selected(cx), |root| {
                root.on_action(cx.listener(Self::move_to_new_note))
            })
            .on_action(cx.listener(Self::show_note_menu))
            .on_action(cx.listener(Self::toggle_edit_read))
            .on_action(cx.listener(Self::set_note_mode))
            .on_action(cx.listener(Self::ignore_spelling))
            .on_action(cx.listener(Self::dismiss_callout))
            .on_action(cx.listener(Self::toggle_task))
            .on_action(cx.listener(Self::toggle_fold))
            .on_action(cx.listener(Self::fold_heading))
            .on_action(cx.listener(Self::unfold_heading))
            .on_action(cx.listener(Self::fold_all_headings))
            .on_action(cx.listener(Self::unfold_all_headings))
            .on_action(cx.listener(Self::open_link))
            .on_action(cx.listener(Self::enlarge_diagram))
            .on_action(cx.listener(Self::copy_code))
            .on_action(cx.listener(Self::edit_code))
            .on_action(cx.listener(Self::save_diagram))
            .on_action(cx.listener(Self::save_image))
            .on_action(cx.listener(Self::toggle_task_at_caret))
            .on_action(cx.listener(Self::toggle_bold))
            .on_action(cx.listener(Self::toggle_italic))
            .on_action(cx.listener(Self::toggle_strikethrough))
            .on_action(cx.listener(Self::toggle_code))
            .on_action(cx.listener(Self::toggle_highlight))
            .on_action(cx.listener(Self::make_link))
            .on_action(cx.listener(Self::remove_link))
            .on_action(cx.listener(Self::toggle_block))
            .on_action(cx.listener(Self::insert_table))
            .on_action(cx.listener(Self::convert_to_table))
            .on_action(cx.listener(Self::insert_callout))
            .on_action(cx.listener(Self::insert_diagram))
            .on_action(cx.listener(Self::next_table_cell))
            .on_action(cx.listener(Self::previous_table_cell))
            .on_action(cx.listener(Self::new_table_row))
            .on_action(cx.listener(Self::next_list_item))
            .on_action(cx.listener(Self::insert_table_row_above))
            .on_action(cx.listener(Self::insert_table_row_below))
            .on_action(cx.listener(Self::insert_table_column_left))
            .on_action(cx.listener(Self::insert_table_column_right))
            .on_action(cx.listener(Self::delete_table_row))
            .on_action(cx.listener(Self::delete_table_column))
            .on_action(cx.listener(Self::move_table_row_up))
            .on_action(cx.listener(Self::move_table_row_down))
            .on_action(cx.listener(Self::move_table_column_left))
            .on_action(cx.listener(Self::move_table_column_right))
            .on_action(cx.listener(Self::align_table_column_left))
            .on_action(cx.listener(Self::align_table_column_centre))
            .on_action(cx.listener(Self::align_table_column_right))
            .on_action(cx.listener(Self::tidy_table))
            .on_action(cx.listener(Self::find_in_note))
            .on_action(cx.listener(Self::find_next))
            .on_action(cx.listener(Self::replace_in_note))
            .on_action(cx.listener(Self::replace_match))
            .on_action(cx.listener(Self::replace_all_matches))
            .on_action(cx.listener(Self::find_previous))
            .on_action(cx.listener(Self::close_find))
            .on_action(cx.listener(Self::follow_link))
            .on_action(cx.listener(Self::open_wiki_link))
            .on_action(cx.listener(Self::export_html))
            .on_action(cx.listener(Self::export_pdf))
            .on_action(cx.listener(Self::export_word))
            .on_action(cx.listener(Self::print_note))
            // In a text field ⌘F and ⇧⌘F are GPUI Kit's keys for a search panel of its
            // own. No field here has one, so the field passes them up, and they mean
            // what they mean anywhere else in the window.
            .on_action(|_: &Search, window, cx| {
                window.dispatch_action(Box::new(FindInNote), cx);
            })
            .on_action(|_: &Replace, window, cx| {
                window.dispatch_action(Box::new(SearchNotes), cx);
            })
    }

    /// Finding and filing notes, and the columns: the main window's alone.
    fn main_actions(
        &self,
        root: gpui_kit::Stateful<gpui_kit::Div>,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        root.on_action(cx.listener(Self::show_today))
            .on_action(cx.listener(Self::open_note_window))
            .on_action(cx.listener(Self::open_note_in_window))
            .on_action(cx.listener(Self::show_note_window))
            .on_action(cx.listener(Self::show_all))
            .on_action(cx.listener(Self::show_inbox))
            .on_action(cx.listener(Self::show_folder))
            .on_action(cx.listener(Self::toggle_folder))
            .on_action(cx.listener(Self::show_tag))
            .on_action(cx.listener(Self::show_todo))
            .on_action(cx.listener(Self::show_days))
            .on_action(cx.listener(Self::back_to_days))
            .on_action(cx.listener(Self::back_to_board))
            .on_action(cx.listener(Self::set_notes_status))
            .on_action(cx.listener(Self::cancel_column))
            .on_action(cx.listener(Self::put_column))
            .on_action(cx.listener(Self::remove_column))
            .on_action(cx.listener(Self::toggle_whole_lane))
            .on_action(cx.listener(Self::previous_days))
            .on_action(cx.listener(Self::next_days))
            .on_action(cx.listener(Self::show_these_days))
            .on_action(cx.listener(Self::show_day_entry))
            .on_action(cx.listener(Self::show_explore))
            .on_action(cx.listener(Self::show_links))
            .on_action(cx.listener(Self::show_collection))
            .on_action(cx.listener(Self::new_collection))
            .on_action(cx.listener(Self::add_link))
            .on_action(cx.listener(Self::add_link_to))
            .on_action(cx.listener(Self::paste_link))
            .on_action(cx.listener(Self::show_bookmark))
            .on_action(cx.listener(Self::search_links))
            .on_action(cx.listener(Self::close_link_search))
            .on_action(cx.listener(Self::show_link_sort_menu))
            .on_action(cx.listener(Self::link_left))
            .on_action(cx.listener(Self::link_right))
            .on_action(cx.listener(Self::link_above))
            .on_action(cx.listener(Self::link_below))
            .on_action(cx.listener(Self::open_chosen_link))
            .on_action(cx.listener(Self::open_saved_link))
            .on_action(cx.listener(Self::read_saved_link))
            .on_action(cx.listener(Self::check_links))
            .on_action(cx.listener(Self::check_link))
            .on_action(cx.listener(Self::stop_checking_links))
            .on_action(cx.listener(Self::read_chosen_link))
            .on_action(cx.listener(Self::fetch_page_text))
            .on_action(cx.listener(Self::highlight_passage))
            .on_action(cx.listener(Self::remove_highlight))
            .on_action(cx.listener(Self::scroll_page))
            .on_action(cx.listener(Self::toggle_link_details))
            .on_action(cx.listener(Self::show_link_details))
            .on_action(cx.listener(Self::close_link_details))
            .on_action(cx.listener(Self::trash_chosen_link))
            .on_action(cx.listener(Self::fetch_link_again))
            .on_action(cx.listener(Self::show_link_collections))
            .on_action(cx.listener(Self::remove_link_tag))
            .on_action(cx.listener(Self::explore_note))
            .on_action(cx.listener(Self::explore_open_note))
            .on_action(cx.listener(Self::explore_every_note))
            .on_action(cx.listener(Self::explore_back))
            .on_action(cx.listener(Self::explore_zoom_in))
            .on_action(cx.listener(Self::explore_zoom_out))
            .on_action(cx.listener(Self::explore_whole_map))
            .on_action(cx.listener(Self::explore_folder))
            .on_action(cx.listener(Self::explore_unlinked))
            .on_action(cx.listener(Self::explore_go))
            .on_action(cx.listener(Self::explore_left))
            .on_action(cx.listener(Self::explore_right))
            .on_action(cx.listener(Self::explore_up))
            .on_action(cx.listener(Self::explore_down))
            .on_action(cx.listener(Self::add_todo))
            .on_action(cx.listener(Self::set_todo))
            .on_action(cx.listener(Self::set_todo_due))
            .on_action(cx.listener(Self::set_todo_repeat))
            .on_action(cx.listener(Self::set_todo_column))
            .on_action(cx.listener(Self::show_todo_scope_menu))
            .on_action(cx.listener(Self::toggle_whole_column))
            .on_action(cx.listener(Self::previous_todo_month))
            .on_action(cx.listener(Self::next_todo_month))
            .on_action(cx.listener(Self::show_this_todo_month))
            .on_action(cx.listener(Self::toggle_undated_todos))
            .on_action(cx.listener(Self::add_todo_on))
            .on_action(cx.listener(Self::toggle_tag))
            .on_action(cx.listener(|_, _: &ToggleFoldersSection, _, cx| {
                crate::layout::change(cx, |layout| layout.folders_closed = !layout.folders_closed);
                cx.notify();
            }))
            .on_action(cx.listener(|_, _: &ToggleSearchesSection, _, cx| {
                crate::layout::change(cx, |layout| {
                    layout.searches_closed = !layout.searches_closed;
                });
                cx.notify();
            }))
            .on_action(cx.listener(|_, _: &ToggleTagsSection, _, cx| {
                crate::layout::change(cx, |layout| layout.tags_closed = !layout.tags_closed);
                cx.notify();
            }))
            .on_action(cx.listener(Self::new_note))
            .on_action(cx.listener(Self::new_note_in))
            .on_action(cx.listener(Self::choose_template))
            .on_action(cx.listener(Self::close_templates))
            .on_action(cx.listener(Self::new_from_template))
            .on_action(cx.listener(Self::new_empty_note))
            .on_action(cx.listener(Self::save_as_template))
            .on_action(cx.listener(Self::save_open_note_as_template))
            .on_action(cx.listener(Self::insert_template_word))
            .on_action(cx.listener(Self::set_folder_template))
            .on_action(cx.listener(Self::new_template))
            .on_action(cx.listener(Self::make_daily_template))
            .on_action(cx.listener(Self::new_folder))
            .on_action(cx.listener(Self::new_folder_in))
            .on_action(cx.listener(Self::trash_open_note))
            .on_action(cx.listener(Self::trash_notes))
            .on_action(cx.listener(Self::move_notes))
            .on_action(cx.listener(Self::duplicate_open_note))
            .on_action(cx.listener(Self::duplicate_notes))
            .on_action(cx.listener(Self::rename_open_note))
            .on_action(cx.listener(Self::rename_note))
            .on_action(cx.listener(Self::show_sort_menu))
            .on_action(cx.listener(Self::set_note_sort))
            .on_action(cx.listener(Self::set_list_reversed))
            .on_action(cx.listener(Self::toggle_note_selected))
            .on_action(cx.listener(Self::extend_selection))
            .on_action(cx.listener(Self::extend_selection_down))
            .on_action(cx.listener(Self::extend_selection_up))
            .on_action(cx.listener(Self::select_one_note))
            .on_action(cx.listener(Self::rename_folder))
            .on_action(cx.listener(Self::move_folder))
            .on_action(cx.listener(Self::customise_folder))
            .on_action(cx.listener(Self::customise_shown_folder))
            .on_action(cx.listener(Self::close_folder_panel))
            .on_action(cx.listener(Self::rename_tag))
            .on_action(cx.listener(Self::remove_tag))
            .on_action(cx.listener(Self::rename_shown_tag))
            .on_action(cx.listener(Self::remove_shown_tag))
            .on_action(cx.listener(Self::close_tag_panel))
            .on_action(cx.listener(Self::add_tag_to_open_note))
            .on_action(cx.listener(Self::add_tag_to))
            .on_action(cx.listener(Self::set_notes_tag))
            .on_action(cx.listener(Self::save_new_tag))
            .on_action(cx.listener(Self::close_add_tag))
            .on_action(cx.listener(Self::next_tag_choice))
            .on_action(cx.listener(Self::previous_tag_choice))
            .on_action(cx.listener(Self::change_tag))
            .on_action(cx.listener(Self::link_mentions))
            .on_action(cx.listener(Self::link_mentions_of))
            .on_action(cx.listener(Self::close_mentions))
            .on_action(cx.listener(Self::link_ticked))
            .on_action(cx.listener(Self::next_mention))
            .on_action(cx.listener(Self::previous_mention))
            .on_action(cx.listener(Self::first_mention))
            .on_action(cx.listener(Self::last_mention))
            .on_action(cx.listener(Self::tick_mention))
            .on_action(cx.listener(Self::tick_mention_at))
            .on_action(cx.listener(Self::tick_all_mentions))
            .on_action(cx.listener(Self::merge_into))
            .on_action(cx.listener(Self::merge_note))
            .on_action(cx.listener(Self::merge_into_chosen))
            .on_action(cx.listener(Self::next_merge_choice))
            .on_action(cx.listener(Self::previous_merge_choice))
            .on_action(cx.listener(Self::choose_merge_into))
            .on_action(cx.listener(Self::close_merge))
            .on_action(cx.listener(Self::move_text))
            .on_action(cx.listener(Self::move_selected))
            .on_action(cx.listener(Self::close_new_note_name))
            .on_action(cx.listener(Self::save_folder))
            .on_action(cx.listener(Self::choose_folder_icon))
            .on_action(cx.listener(Self::previous_folder_icon))
            .on_action(cx.listener(Self::next_folder_icon))
            .on_action(cx.listener(Self::folder_icon_above))
            .on_action(cx.listener(Self::folder_icon_below))
            .on_action(cx.listener(Self::choose_folder_colour))
            .on_action(cx.listener(Self::choose_folder_template))
            .on_action(cx.listener(Self::previous_folder_colour))
            .on_action(cx.listener(Self::next_folder_colour))
            .on_action(cx.listener(Self::cancel_name))
            .on_action(cx.listener(Self::trash_folder))
            .on_action(cx.listener(Self::show_trash))
            .on_action(cx.listener(Self::show_trashed))
            .on_action(cx.listener(Self::put_back))
            .on_action(cx.listener(Self::delete_now))
            .on_action(cx.listener(Self::empty_trash))
            .on_action(cx.listener(Self::previous_day))
            .on_action(cx.listener(Self::next_day))
            .on_action(cx.listener(Self::show_day_clicked))
            .on_action(cx.listener(Self::start_day_note))
            .on_action(cx.listener(Self::toggle_sidebar))
            .on_action(cx.listener(Self::focus_sidebar))
            .on_action(cx.listener(Self::focus_note_list))
            .on_action(cx.listener(Self::focus_note))
            .on_action(cx.listener(Self::focus_next_column))
            .on_action(cx.listener(Self::focus_previous_column))
            .on_action(cx.listener(Self::select_next_row))
            .on_action(cx.listener(Self::select_previous_row))
            .on_action(cx.listener(Self::select_first_row))
            .on_action(cx.listener(Self::select_last_row))
            .on_action(cx.listener(Self::open_row_action))
            .on_action(cx.listener(Self::close_row))
            .on_action(cx.listener(Self::toggle_note_list))
            .on_action(cx.listener(Self::toggle_focus_mode))
            .on_drag_move(cx.listener(Self::drag_sidebar_edge))
            .on_drag_move(cx.listener(Self::drag_list_edge))
            .on_action(cx.listener(Self::open_palette))
            .on_action(cx.listener(Self::close_palette))
            .on_action(cx.listener(Self::search_notes))
            .on_action(cx.listener(Self::close_search))
            .on_action(cx.listener(Self::show_search))
            .on_action(cx.listener(Self::keep_search))
            .on_action(cx.listener(Self::rename_search))
            .on_action(cx.listener(Self::save_search))
            .on_action(cx.listener(Self::remove_search))
            .on_action(cx.listener(Self::close_keep_search))
            .on_action(cx.listener(Self::next_search_result))
            .on_action(cx.listener(Self::previous_search_result))
            .on_action(cx.listener(Self::open_search_result))
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::global(cx).clone();
        let frame = self.frame(window, cx);
        let in_front = Self::in_front(window);
        if self.tells_menu_bar(window, cx) {
            self.tell_menu_bar_of_pin(cx);
            self.saved.begin_pictures();
            self.tell_menu_bar(window, cx);
        }
        if self.alone {
            self.name_window(window);
        }

        self.settle_read_scroll(window, cx);
        self.advance_tick(window, cx);
        self.refresh_past(window, cx);
        self.advance_backdrop(window, cx);
        self.todos
            .advance(matches!(self.sheet, SheetState::Todo), window);
        let mut context = KeyContext::default();
        context.add(KEY_CONTEXT);
        if matches!(self.sheet, SheetState::EmptyDay(_)) {
            context.add(EMPTY_DAY_CONTEXT);
        }
        if self.shows_a_day() {
            context.add(DAY_CONTEXT);
        } else if self.is_over_board() {
            context.add(OVER_BOARD_CONTEXT);
        }
        if self.sheet_takes_no_typing(window, cx) {
            context.add(SHEET_CONTEXT);
        }
        let root = div()
            .id("workspace")
            .key_context(context)
            .track_focus(&self.focus);
        // Only while there is something to take back, so that the items are dimmed
        // otherwise. In a text field and in the editor the keys are its own.
        let (undo, redo) = self.undo_names(window);
        let root = match undo {
            Some(_) => root.on_action(cx.listener(Self::undo_filing)),
            None => root,
        };
        let root = match redo {
            Some(_) => root.on_action(cx.listener(Self::redo_filing)),
            None => root,
        };
        let root = if self.has_note_selected() {
            root.on_action(cx.listener(Self::deselect_note))
        } else {
            root
        };
        #[cfg(feature = "driver")]
        let root = root
            .on_action(menus::pick)
            .on_action(cx.listener(Self::show_sample_callouts))
            .on_action(cx.listener(Self::paste_driver_image))
            .on_action(cx.listener(Self::drop_driver_files));
        let root = self.note_actions(root, cx);
        let root = if self.outside.is_some() {
            self.file_actions(root, cx)
        } else if self.alone {
            let root = self.kept_note_actions(root, cx);
            self.forwarded_actions(root, cx)
        } else {
            let root = self.kept_note_actions(root, cx);
            let root = match self.is_board() {
                Some(_) => root
                    .on_action(cx.listener(Self::toggle_board))
                    .on_action(cx.listener(Self::new_column)),
                None => root,
            };
            self.main_actions(root, cx)
        };
        root.relative()
            .size_full()
            .flex()
            .font_family(SANS)
            .text_size(px(13.))
            // The mockup's body line height; rows and labels inherit it.
            .line_height(relative(1.4))
            .text_color(palette.fg)
            .children(frame.draws_sidebar().then(|| {
                let palette =
                    palette.for_column(in_front, Self::rings(&self.columns.sidebar, window));
                let sidebar = self.render_sidebar(frame.sidebar_width(), &palette, window, cx);
                frame.sidebar(sidebar.into_any_element(), &palette)
            }))
            .child(
                // The rest of the window is one pane of the lighter glass.
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .bg(if self.exploring() || self.shows_links() {
                        palette.glass.blend(palette.bg.opacity(0.72))
                    } else {
                        palette.glass
                    })
                    .children(frame.draws_list().then(|| {
                        let palette =
                            palette.for_column(in_front, Self::rings(&self.columns.list, window));
                        let list = self.render_list(&frame, &palette, window, cx);
                        frame.list(list.into_any_element())
                    }))
                    .map(|rest| {
                        if self.exploring() {
                            rest.child(self.render_explore(&frame, &palette, window, cx))
                        } else if self.shows_links() {
                            rest.child(self.render_links(&frame, &palette, window, cx))
                        } else {
                            rest.child(self.render_sheet(&frame, &palette, window, cx))
                        }
                    }),
            )
            .children(self.render_dividers(&frame))
            .children(self.render_info(&palette, window, cx))
            .children(self.render_folder_panel(&palette, window, cx))
            .children(self.render_chooser(&palette, window, cx))
            .children(self.render_tag_panel(&palette, cx))
            .children(self.render_add_tag(&palette, cx))
            .children(self.render_mentions(&palette, cx))
            .children(self.render_merge(&palette, cx))
            .children(self.render_new_note_name(&palette, cx))
            .children(self.render_keep_search(&palette, cx))
            .children(self.render_add_link(&palette, cx))
            .children(self.render_zoom(&palette, cx))
            .children(self.render_palette(&palette, cx))
    }
}

// ----- Small pieces ----------------------------------------------------------------------

/// The box of a column that can have the keyboard. A click in it, on anything that does not
/// take the keyboard itself, gives it to the column.
fn column(
    focus: &FocusHandle,
    label: &'static str,
    window: &Window,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let column = div()
        .id(label)
        .role(Role::Group)
        .aria_label(label)
        .track_focus(focus);
    // Not while a field in the column has it: the field's keys are its own.
    if focus.is_focused(window) {
        column.key_context(COLUMN_CONTEXT)
    } else {
        column
    }
}

/// A line icon in a theme colour.
pub(crate) fn icon(icon: Icon, size: f32, colour: Hsla) -> impl IntoElement {
    icon_at(icon.path().into(), size, colour)
}

/// The same, by its asset path.
fn icon_at(path: SharedString, size: f32, colour: Hsla) -> impl IntoElement {
    svg()
        .path(path)
        .size(px(size))
        .flex_none()
        .text_color(colour)
}

/// The whole heading toggles its section, including the disclosure arrow.
fn section_heading(
    label: &'static str,
    closed: bool,
    action: Box<dyn Action>,
    palette: &Palette,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let hover = palette.hover;
    div()
        .id(label)
        .role(Role::Button)
        .aria_label(label)
        .aria_expanded(!closed)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.))
        .mt(px(12.))
        .px(px(8.))
        .py(px(4.))
        .rounded(px(7.))
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(palette.secondary)
        .hover(move |style| style.bg(hover))
        .child(icon(
            if closed {
                Icon::ChevronRight
            } else {
                Icon::ChevronDown
            },
            10.,
            palette.secondary,
        ))
        .child(label)
        .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
}

const TREE_ROW: f32 = 30.;

/// Keep the full height of both trees but only build controls near the
/// viewport. The margin includes the four navigation rows and both headings.
fn section_rows(
    scroll: &gpui_kit::ScrollHandle,
    preceding: usize,
    count: usize,
) -> (gpui_kit::Div, std::ops::Range<usize>) {
    let stride = TREE_ROW + 2.;
    let height = f32::from(scroll.bounds().size.height).max(800.);
    let top = -f32::from(scroll.offset().y) - preceding as f32 * stride;
    let start = (((top - height) / stride) as usize).min(count);
    let end = (((top + height * 2.) / stride).ceil() as usize).min(count);
    let mut rows = div().flex().flex_col().flex_none().gap(px(2.));
    if start == end {
        rows = rows.h(px((count as f32 * stride - 2.).max(0.)));
    } else {
        rows = rows
            .pt(px(start as f32 * stride))
            .pb(px((count - end) as f32 * stride));
    }
    (rows, start..end)
}

fn reveal_rows(id: &'static str, rows: gpui_kit::Div) -> impl IntoElement {
    let distance = if motion::still() { 0. } else { 4. };
    rows.relative().with_animation(
        id,
        Animation::new(motion::moving(140)).with_easing(ease_out_quint()),
        move |rows, t| rows.top(px(-distance * (1. - t))).opacity(t),
    )
}

fn nav_row(
    id: &'static str,
    (glyph, colour): (Icon, Hsla),
    label: &'static str,
    count: Option<usize>,
    selected: bool,
    action: Box<dyn Action>,
    palette: &Palette,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .aria_selected(selected)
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
        .child(icon(glyph, 16., colour))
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

/// The icon of a row at the top of the sidebar, wherever that place is shown.
pub fn sidebar_glyph(row: SidebarRow) -> Icon {
    match row {
        SidebarRow::Today => Icon::Calendar,
        SidebarRow::AllNotes => Icon::Notes,
        SidebarRow::Inbox => Icon::Inbox,
        SidebarRow::Todo => Icon::Todo,
        SidebarRow::Links => Icon::Links,
        SidebarRow::Explore => Icon::Explore,
    }
}

/// A row at the top of the sidebar, with its icon in the colour chosen for it. A right-click
/// offers the colours, as a folder's menu offers its own.
fn fixed_row(
    row: SidebarRow,
    count: Option<usize>,
    selected: bool,
    palette: &Palette,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let (id, action): (_, Box<dyn Action>) = match row {
        SidebarRow::Today => ("today", Box::new(ShowToday)),
        SidebarRow::AllNotes => ("all", Box::new(ShowAllNotes)),
        SidebarRow::Inbox => ("inbox", Box::new(ShowInbox)),
        SidebarRow::Todo => ("todo-row", Box::new(ShowTodo)),
        SidebarRow::Links => ("links-row", Box::new(ShowLinks)),
        SidebarRow::Explore => ("explore-row", Box::new(ShowExplore)),
    };
    let icon = (sidebar_glyph(row), palette.sidebar_icon(row));
    nav_row(id, icon, row.label(), count, selected, action, palette).on_mouse_down(
        MouseButton::Right,
        move |event, window, cx| {
            cx.stop_propagation();
            let chosen = Session::global(cx).settings.sidebar_choice(row);
            let choice = |label, colour| {
                Entry::ticked(label, colour == chosen, SetSidebarColour { row, colour })
            };
            let mut colours = vec![choice(lang::common::default(), None), Entry::Separator];
            colours.extend(Accent::ALL.map(|accent| choice(accent.label(), Some(accent))));
            let entries = vec![
                Entry::submenu(lang::notes::icon_colour(), colours),
                Entry::Separator,
                Entry::item(lang::common::new_folder(), NewFolder),
            ];
            menus::show(entries, event.position, window, cx);
        },
    )
}

/// What the list says of a note that has nothing in it.
const NOTHING_WRITTEN: &str = lang::notes::nothing_written_yet_label();

/// The line under a title in the note list.
fn under_title(text: SharedString, colour: Hsla) -> impl IntoElement {
    div()
        .mt(px(3.))
        .text_size(px(12.5))
        .line_height(relative(1.45))
        .text_color(colour)
        .truncate()
        .child(text)
}

/// The room between a switch's edge and its segments, and the room either side of a
/// segment's label (the design document, section 7.4).
/// How high the bar along the top of a page is.
const TOP_BAR: f32 = 50.;
const SWITCH_INSET: f32 = 2.;
const SEGMENT_PADDING: f32 = 13.;
const SEGMENT_TEXT: f32 = 12.;

/// How wide a segment with this label is: its text and the room either side of it.
fn segment_width(label: &'static str, palette: &Palette, window: &mut Window) -> f32 {
    let run = TextRun {
        len: label.len(),
        font: font(SANS),
        color: palette.fg,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window
        .text_system()
        .shape_line(label.into(), px(SEGMENT_TEXT), &[run], None);
    f32::from(line.width) + SEGMENT_PADDING * 2.
}

/// One segment of a switch (the design document, section 7.4), without what a click on
/// it does: raised when it is the one in force. The quick entry box's choice of
/// destination and the font choice in Settings are built from it.
pub fn segment_shape(
    label: impl Into<SharedString>,
    active: bool,
    palette: &Palette,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let segment = segment_label(label, active, palette);
    if active {
        segment.bg(palette.bg).shadow(palette.control_shadow())
    } else {
        segment
    }
}

/// A segment's label, in the colour of the one in force or of the others.
fn segment_label(
    label: impl Into<SharedString>,
    active: bool,
    palette: &Palette,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let label = label.into();
    div()
        .id(label.clone())
        // One of a group: which is in force is its selected state.
        .role(Role::RadioButton)
        .aria_label(label.clone())
        .aria_selected(active)
        .px(px(SEGMENT_PADDING))
        .py(px(3.))
        .rounded(px(6.))
        .text_size(px(SEGMENT_TEXT))
        .text_color(if active {
            palette.fg
        } else {
            palette.secondary
        })
        .when(!active, |segment| other_segment(segment, palette))
        .child(label)
}

/// A segment that is not the one in force, which a press would make it.
fn other_segment(
    segment: gpui_kit::Stateful<gpui_kit::Div>,
    palette: &Palette,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let (hover, pressed) = (palette.hover, palette.pressed);
    segment
        .hover(move |segment| segment.bg(hover))
        .active(move |segment| segment.bg(pressed))
}

/// The states of a row, which differ only in which theme colours they take.
trait RowStyle: Styled + StatefulInteractiveElement + Sized {
    /// A sidebar row: the selection tint and weight 600 when selected, half the tint on
    /// hover otherwise (the design document, sections 7.1 and 8).
    fn map_selected(self, selected: bool, palette: &Palette) -> Self {
        if selected {
            self.bg(palette.selection)
                .font_weight(FontWeight::SEMIBOLD)
                .when_focused(palette.ringed, palette)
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
                .when_focused(palette.ringed, palette)
        } else {
            let hover = palette.hover;
            self.hover(move |style| style.bg(hover))
        }
    }
}

impl<E: Styled + StatefulInteractiveElement + Sized> RowStyle for E {}

/// A sidebar row that a note can be dropped on.
trait DropTarget: InteractiveElement + Sized {
    /// Takes a dragged note into `folder`. While one is over the row it has the selection
    /// tint and a ring (the design document, section 8).
    fn accepts_notes(self, folder: PathBuf, palette: &Palette) -> Self {
        let tint = palette.selection;
        let ring = palette.drop_ring_shadow();
        self.drag_over::<DraggedNotes>(move |style, _, _, _| style.bg(tint).shadow(ring.clone()))
            .on_drop(move |dragged: &DraggedNotes, window, cx| {
                let action = MoveNotes {
                    notes: dragged.notes.clone(),
                    folder: folder.clone(),
                };
                window.dispatch_action(action.boxed_clone(), cx);
            })
    }
}

impl<E: InteractiveElement + Sized> DropTarget for E {}

/// A sidebar row that a folder can be dropped on.
trait FolderDropTarget: InteractiveElement + Sized {
    /// Takes a dragged folder into `into`, which is empty for the top of the notes
    /// folder. The row shows the same tint and ring as for a note, and only for a folder
    /// that could go there: not for itself, a folder inside it, or where it is already.
    fn accepts_folders(self, into: PathBuf, palette: &Palette) -> Self {
        let tint = palette.selection;
        let ring = palette.drop_ring_shadow();
        let target = into.clone();
        self.can_drop(move |dragged, _, _| {
            // Anything else that is dragged here is for the row's other listeners.
            dragged
                .downcast_ref::<DraggedFolder>()
                .is_none_or(|dragged| can_move_folder(&dragged.rel, &target))
        })
        .drag_over::<DraggedFolder>(move |style, _, _, _| style.bg(tint).shadow(ring.clone()))
        .on_drop(move |dragged: &DraggedFolder, window, cx| {
            let action = MoveFolder {
                folder: dragged.rel.clone(),
                into: into.clone(),
            };
            window.dispatch_action(action.boxed_clone(), cx);
        })
    }
}

impl<E: InteractiveElement + Sized> FolderDropTarget for E {}

/// Whether `path` is `folder` or inside it.
fn is_within(path: &Path, folder: &Path) -> bool {
    path.starts_with(folder)
}

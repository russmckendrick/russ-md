//! The app's settings file.
//!
//! It lives in `~/Library/Application Support/Russ.MD/settings.json`, never in the notes
//! folder, so nothing of ours is synced or can conflict (the plan, section 3.4).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::access::AccessLevel;
use crate::board::Columns;
use crate::due;
use crate::library::{Library, Order, Scope, SortBy};
use crate::shortcut::Shortcut;
use crate::template::{self, Template};
use crate::theme::{self, Accent, Appearance, Highlight, ThemeInfo, Themes};
use crate::todo_scope::TodoScope;
use crate::{Error, Result, lang};

const FILE_NAME: &str = "settings.json";

/// The glass opacity a new settings file starts with, in percent.
pub const GLASS_DEFAULT: u8 = 70;
/// The least opaque the glass may be. Below this the sidebar's text is lost over a
/// backdrop of the opposite brightness.
pub const GLASS_MIN: u8 = 50;
/// A solid window.
pub const GLASS_MAX: u8 = 100;
/// The step of the slider in Settings. The file may hold any whole number in the range.
pub const GLASS_STEP: u8 = 5;

/// The size of a note's body text in the read view, in points, until the user chooses
/// another (the design document, section 6.2). The edit view is half a point smaller and
/// everything else in the note keeps its proportion to this.
pub const TEXT_SIZE_DEFAULT: u8 = 16;
/// The smallest and the largest the text may be set.
pub const TEXT_SIZE_MIN: u8 = 13;
pub const TEXT_SIZE_MAX: u8 = 22;

/// How wide the column a note is read and written in may grow, in points, until the user
/// chooses another (the design document, section 3).
pub const LINE_WIDTH_DEFAULT: u16 = 640;
/// How narrow a card on the Links page may be, in points. They widen to fill the row.
pub const LINK_CARD_DEFAULT: u16 = 196;
pub const LINK_CARD_MIN: u16 = 150;
pub const LINK_CARD_MAX: u16 = 420;
/// The narrowest and the widest the column may be set.
pub const LINE_WIDTH_MIN: u16 = 480;
pub const LINE_WIDTH_MAX: u16 = 960;
/// The step of the slider in Settings. The file may hold any whole number in the range.
pub const LINE_WIDTH_STEP: u16 = 40;

/// The family the body of a note is set in (the plan, section 4.1). All three ship with
/// macOS, so the app bundles no font. Titles and headings stay in the serif and code in
/// the monospace whatever this is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NoteFont {
    /// The system sans-serif, SF Pro.
    #[default]
    System,
    /// The system serif, New York.
    Serif,
    /// The system monospace, SF Mono.
    Mono,
}

impl NoteFont {
    pub const ALL: [NoteFont; 3] = [NoteFont::System, NoteFont::Serif, NoteFont::Mono];

    /// How the font is written in the settings file.
    pub fn id(self) -> &'static str {
        match self {
            NoteFont::System => "system",
            NoteFont::Serif => "serif",
            NoteFont::Mono => "mono",
        }
    }

    /// What Settings calls it.
    pub fn label(self) -> &'static str {
        match self {
            NoteFont::System => lang::settings::system(),
            NoteFont::Serif => lang::settings::serif(),
            NoteFont::Mono => lang::settings::monospaced(),
        }
    }

    /// The font with this id, if there is one.
    pub fn from_id(id: &str) -> Option<NoteFont> {
        NoteFont::ALL
            .into_iter()
            .find(|font| font.id() == id.trim())
    }
}

/// How the Todo page shows the todos (the plan, section 3.14).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TodoView {
    /// By how soon they are due, and then by the note they are in.
    #[default]
    List,
    /// On the days they are due.
    Calendar,
    /// In columns, from To do to Done.
    Board,
}

impl TodoView {
    /// In the order the switch has them.
    pub const ALL: [TodoView; 3] = [TodoView::List, TodoView::Calendar, TodoView::Board];

    pub fn label(self) -> &'static str {
        match self {
            TodoView::List => lang::common::list(),
            TodoView::Calendar => lang::todos::calendar(),
            TodoView::Board => lang::todos::board(),
        }
    }
}

/// How a note is edited (the plan, section 5.2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EditorStyle {
    /// The note's markdown as it is written, styled: the editor the app was built with.
    #[default]
    Source,
    /// Each block drawn as the read view draws it, but for the one being edited, which
    /// shows its markdown.
    Inline,
}

impl EditorStyle {
    pub const ALL: [EditorStyle; 2] = [EditorStyle::Source, EditorStyle::Inline];

    /// How the style is written in the settings file.
    pub fn id(self) -> &'static str {
        match self {
            EditorStyle::Source => "source",
            EditorStyle::Inline => "inline",
        }
    }

    /// Its label in the note switcher.
    pub fn label(self) -> &'static str {
        match self {
            EditorStyle::Source => lang::common::source(),
            EditorStyle::Inline => lang::settings::inline(),
        }
    }

    /// The style with this id, if there is one.
    pub fn from_id(id: &str) -> Option<EditorStyle> {
        EditorStyle::ALL
            .into_iter()
            .find(|style| style.id() == id.trim())
    }
}

/// How long earlier versions of notes are kept (the plan, section 3.25).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeptFor {
    Month,
    HalfYear,
    #[default]
    Year,
    Forever,
}

impl KeptFor {
    pub const ALL: [KeptFor; 4] = [
        KeptFor::Month,
        KeptFor::HalfYear,
        KeptFor::Year,
        KeptFor::Forever,
    ];

    /// How it is written in the settings file.
    pub fn id(self) -> &'static str {
        match self {
            KeptFor::Month => "month",
            KeptFor::HalfYear => "half_year",
            KeptFor::Year => "year",
            KeptFor::Forever => "forever",
        }
    }

    /// What Settings calls it.
    pub fn label(self) -> &'static str {
        match self {
            KeptFor::Month => lang::settings::one_month(),
            KeptFor::HalfYear => lang::settings::six_months(),
            KeptFor::Year => lang::settings::one_year(),
            KeptFor::Forever => lang::settings::forever(),
        }
    }

    /// In days. `None` for ever.
    pub fn days(self) -> Option<u32> {
        match self {
            KeptFor::Month => Some(31),
            KeptFor::HalfYear => Some(183),
            KeptFor::Year => Some(366),
            KeptFor::Forever => None,
        }
    }

    /// The choice with this id, if there is one.
    pub fn from_id(id: &str) -> Option<KeptFor> {
        KeptFor::ALL.into_iter().find(|kept| kept.id() == id.trim())
    }
}

/// Where the collections of saved links are shown (the plan, section 3.31). The order is
/// the order Settings shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Collections {
    /// In a row above the links. The sidebar never changes.
    #[default]
    Top,
    /// In the sidebar, in place of the folders, while Links is on show.
    Sidebar,
}

impl Collections {
    pub const ALL: [Collections; 2] = [Collections::Top, Collections::Sidebar];

    /// How it is written in the settings file.
    pub fn id(self) -> &'static str {
        match self {
            Collections::Top => "top",
            Collections::Sidebar => "sidebar",
        }
    }

    /// What Settings calls it.
    pub fn label(self) -> &'static str {
        match self {
            Collections::Top => lang::settings::along_the_top(),
            Collections::Sidebar => lang::settings::in_the_sidebar(),
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|place| place.id() == id)
    }
}

/// Where the menu bar's quick entry box saves to when it opens, until another place is
/// chosen in it (the plan, decision 27). The order is the order the box and Settings show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum QuickEntryDestination {
    /// Today's note, under a time heading.
    #[default]
    Today,
    /// The Todo section of today's note, an item a line.
    Todo,
    /// A new note in Inbox.
    Inbox,
    /// A web page in Links.
    Link,
}

impl QuickEntryDestination {
    pub const ALL: [QuickEntryDestination; 4] = [
        QuickEntryDestination::Today,
        QuickEntryDestination::Todo,
        QuickEntryDestination::Inbox,
        QuickEntryDestination::Link,
    ];

    /// How the destination is written in the settings file.
    pub fn id(self) -> &'static str {
        match self {
            QuickEntryDestination::Today => "today",
            QuickEntryDestination::Todo => "todo",
            QuickEntryDestination::Inbox => "inbox",
            QuickEntryDestination::Link => "link",
        }
    }

    /// What the box and Settings call it.
    pub fn label(self) -> &'static str {
        match self {
            QuickEntryDestination::Today => lang::settings::todays_note(),
            QuickEntryDestination::Todo => lang::common::todo(),
            QuickEntryDestination::Inbox => lang::common::inbox(),
            QuickEntryDestination::Link => lang::common::link(),
        }
    }

    /// The destination with this id, if there is one.
    pub fn from_id(id: &str) -> Option<QuickEntryDestination> {
        QuickEntryDestination::ALL
            .into_iter()
            .find(|to| to.id() == id.trim())
    }
}

/// The system-wide shortcut that opens the capture panel, until the user chooses another
/// (the plan, section 3.3).
pub const CAPTURE_HOTKEY_DEFAULT: &str = "ctrl+alt+space";
/// The system-wide shortcut that brings the app forward on today's note.
pub const TODAY_HOTKEY_DEFAULT: &str = "ctrl+alt+t";
/// The system-wide shortcut that opens the quick add box for a todo (the plan, section
/// 3.14).
pub const TODO_HOTKEY_DEFAULT: &str = "ctrl+alt+a";
/// The system-wide shortcut that opens the box that saves a link (the plan, section 3.31).
pub const LINK_HOTKEY_DEFAULT: &str = "ctrl+alt+l";
/// The assistant's folder, until the setting names another (the plan, section 3.10).
pub const AI_FOLDER_DEFAULT: &str = "AI";

/// One of the app's system-wide shortcuts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hotkey {
    /// Opens the capture panel over whatever app is in front.
    Capture,
    /// Brings the main window forward on today's note.
    Today,
    /// Opens the quick add box for a todo over whatever app is in front.
    Todo,
    /// Opens the box that saves a link over whatever app is in front.
    Link,
}

impl Hotkey {
    pub const ALL: [Hotkey; 4] = [Hotkey::Capture, Hotkey::Today, Hotkey::Todo, Hotkey::Link];

    /// The shortcut a new settings file starts with.
    pub fn default_shortcut(self) -> &'static str {
        match self {
            Hotkey::Capture => CAPTURE_HOTKEY_DEFAULT,
            Hotkey::Today => TODAY_HOTKEY_DEFAULT,
            Hotkey::Todo => TODO_HOTKEY_DEFAULT,
            Hotkey::Link => LINK_HOTKEY_DEFAULT,
        }
    }

    /// What the shortcut does, as the Shortcuts pane names it.
    pub fn label(self) -> &'static str {
        match self {
            Hotkey::Capture => lang::common::quick_capture_label(),
            Hotkey::Today => lang::settings::show_todays_note(),
            Hotkey::Todo => lang::common::add_a_todo_label(),
            Hotkey::Link => lang::settings::save_a_link(),
        }
    }
}

/// How the list of a tag begins in [`ListKey`].
const TAG_LIST: &str = "tag/";
/// How the list of a folder begins in [`ListKey`].
const FOLDER_LIST: &str = "folder/";

/// The name a list of notes is known by in the settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListKey(String);

impl ListKey {
    /// All notes.
    pub fn all() -> ListKey {
        ListKey("all".to_owned())
    }

    /// The notes of one folder. The Inbox and Today are the lists of their folders.
    pub fn folder(rel: &Path) -> ListKey {
        // Joined again from its parts, so that a slash at the end makes no other name.
        let rel: PathBuf = rel.components().collect();
        ListKey(format!("{FOLDER_LIST}{}", rel.display()))
    }

    /// The notes with a tag, by the tag's key.
    pub fn tag(key: &str) -> ListKey {
        ListKey(format!("{TAG_LIST}{key}"))
    }
}

/// The order chosen for one list. Read it with [`Settings::note_order`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ListOrder {
    /// `edited`, `created` or `title`.
    sort: String,
    /// Whether that order is turned round.
    reversed: bool,
}

/// The column between To do and Done unless Settings says otherwise. Its name is what is
/// written in the notes, and so is not one of the interface's words.
const COLUMN_DEFAULT: &str = "Doing";

/// When the day's reminder of todos is given unless Settings says otherwise.
const MORNING: due::Time = (9, 0);

/// A search that is kept.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeptSearch {
    pub name: String,
    /// What is typed in the search field for it. No two have the same.
    pub words: String,
}
/// The Source editor is independent of the rendered document.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SourceSettings {
    pub menlo: bool,
    pub size: u8,
    pub line_numbers: bool,
    pub status: bool,
    /// None follows the window. Otherwise true selects Pro Dark.
    pub dark: Option<bool>,
}
impl SourceSettings {
    /// The sizes that Settings offers.
    pub const SIZES: [u8; 4] = [12, 14, 16, 18];

    /// The name of the font, one or the other.
    pub fn font(menlo: bool) -> &'static str {
        if menlo { "Menlo" } else { "SF Mono" }
    }
}
impl Default for SourceSettings {
    fn default() -> Self {
        Self {
            menlo: false,
            size: 14,
            line_numbers: true,
            status: true,
            dark: None,
        }
    }
}

/// Everything the app remembers between launches.
///
/// The file is plain JSON with one object, so that the MCP server can read the notes
/// folder from it without any of the app's code (the plan, section 5.7). Keys this version
/// does not know are ignored, and missing keys take their defaults.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub source: SourceSettings,
    /// The folder the notes live in. `None` until the first-run choice has been made.
    pub notes_folder: Option<PathBuf>,
    /// Whether the theme follows macOS between light and dark.
    pub follow_system: bool,
    /// The theme when not following macOS: a theme id such as `pro-light`.
    pub theme: String,
    /// The theme while macOS is light, when following it.
    pub light_theme: String,
    /// The theme while macOS is dark, when following it.
    pub dark_theme: String,
    /// The accent used in every theme, or `None` for the one each theme brings.
    #[serde(rename = "accent_choice")]
    pub accent: Option<Accent>,
    /// The accent as versions up to 0.0.6 wrote it, when it was for the Paper themes
    /// alone. It is read once, by [`Settings::load`], and never written.
    #[serde(rename = "accent", skip_serializing)]
    pub old_accent: Option<Accent>,
    /// The colours chosen for the icons of the fixed rows of the sidebar, by
    /// [`SidebarRow::key`]. A row that is not here has the usual one. Read them with
    /// [`Settings::sidebar_colour`].
    pub sidebar_colours: BTreeMap<String, Accent>,
    /// The pen that highlighted words are marked with, in every theme.
    pub highlight: Highlight,
    /// How opaque the window's glass is, in percent: 50 to 100, where 100 is a solid
    /// window. Read it with [`Settings::glass`], which keeps it in range.
    pub glass_opacity: u8,
    /// Whether spelling is checked in the editor (the plan, section 3.11).
    pub spell_check: bool,
    /// Whether the text replacements set in macOS are made while a note is written (the plan,
    /// section 3.41).
    pub text_replacements: bool,
    /// The system-wide shortcut for the capture panel, written as `ctrl+alt+space`. Empty
    /// for none. Read it with [`Settings::hotkey`].
    pub capture_hotkey: String,
    /// The system-wide shortcut that shows today's note, in the same form.
    pub today_hotkey: String,
    /// The system-wide shortcut that opens the quick add box for a todo, in the same
    /// form.
    pub todo_hotkey: String,
    /// The same for the box that saves a link.
    pub link_hotkey: String,
    /// Whether the app's icon is in the menu bar (the plan, decision 27).
    pub menu_bar_icon: bool,
    /// Where the menu bar's quick entry box saves to when it opens. Read it with
    /// [`Settings::quick_entry_destination`].
    pub quick_entry_destination: String,
    /// Whether "Open in Russ.MD after saving" is ticked when the menu bar's quick entry
    /// box opens. Ticking it in the box changes it for that entry only.
    pub open_after_quick_entry: bool,
    /// Whether a note is exported in the theme the app is showing. Off, an export is in
    /// Pro Light whatever the theme (the design document, section 11).
    pub export_in_current_theme: bool,
    /// Whether AI assistants may use the notes folder at all (the plan, section 3.10).
    /// Off until it is turned on in Settings. The MCP server reads this, the level and
    /// the private folders, and enforces them itself on every call.
    pub ai_access: bool,
    /// How much an assistant may do while access is on.
    pub ai_access_level: AccessLevel,
    /// Folders an assistant never lists, searches or reads, as paths relative to the
    /// notes folder.
    pub ai_private_folders: Vec<PathBuf>,
    /// The folder an assistant makes its notes in when it is not told where, and where
    /// its instructions note lives. Read it with [`Settings::ai_folder`].
    pub ai_folder: String,
    /// The family a note's body is set in: `system`, `serif` or `mono`. Read it with
    /// [`Settings::note_font`].
    pub editor_font: String,
    /// The size of a note's body text in the read view, in points. Read it with
    /// [`Settings::text_size`], which keeps it in range.
    pub editor_text_size: u8,
    /// How wide the note's column may grow, in points. Read it with
    /// [`Settings::line_width`], which keeps it in range.
    pub editor_line_width: u16,
    /// Let notes fill the sheet while keeping the preferred line width.
    pub editor_full_width: bool,
    /// Whether the line being written is kept at the middle of the page (the plan,
    /// section 3.41).
    pub typewriter: bool,
    /// Whether the paragraphs that are not being written step back.
    pub dim_paragraphs: bool,
    /// The folder the daily notes are in (the plan, section 3.2). Read it with
    /// [`Settings::daily_folder`].
    pub daily_folder: String,
    /// The folder saved web pages are in. Read it with [`Settings::links_folder`].
    pub links_folder: String,
    /// The folder templates are in. Read it with [`Settings::templates_folder`].
    pub templates_folder: String,
    /// The template new daily notes begin from, as a path inside the templates folder, or
    /// nothing for the app's own.
    pub daily_template: Option<PathBuf>,
    /// The ready-made templates that are not offered any more, by notes folder and then by
    /// name: the user has removed them, or has had one of their own by that name. So one
    /// that is deleted does not come back (decision 94). Read it with
    /// [`Settings::templates`].
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub ready_made_gone: BTreeMap<PathBuf, BTreeSet<String>>,
    /// Where the collections of links are shown. Read it with [`Settings::collections`].
    pub links_collections: String,
    /// What the links are in order of, and whether that is turned round. Read them with
    /// [`Settings::links_order`].
    pub links_sort: String,
    pub links_reversed: bool,
    /// The links are shown as a list and not as cards.
    pub links_as_list: bool,
    /// The size of a card. Read it with [`Settings::link_card`].
    pub links_card_width: u16,
    /// The text of a page is saved with its link, as markdown.
    pub links_keep_text: bool,
    /// Whether the app opens on the note that was open when it was last quit, in place
    /// of today's (the plan, section 3.2).
    pub reopen_last_note: bool,
    /// How a note is edited: `source` or `inline`. Read it with
    /// [`Settings::editor_style`].
    pub editor_style: String,
    /// Whether the Todo view shows the items that are done as well as the open ones
    /// (the plan, section 3.14).
    pub show_done_todos: bool,
    /// Whether todos that are due are said in notifications ([`crate::remind`]).
    pub todo_reminders: bool,
    /// When the day's reminder is given, as `09:00`. Read it with
    /// [`Settings::reminder_time`].
    pub todo_reminder_time: String,
    /// How many minutes before its time a todo's own reminder is given. Read it with
    /// [`Settings::reminder_rules`].
    pub todo_reminder_ahead: u16,
    /// The Todo view is a calendar and not a list, or a board whatever the first says. Read
    /// them with [`Settings::todo_view`].
    pub todos_as_calendar: bool,
    pub todos_as_board: bool,
    /// The columns of the board between To do and Done, by name. Read them with
    /// [`Settings::board_columns`].
    pub board_columns: Vec<String>,
    /// Which todos the Todo view shows. Read it with [`Settings::todo_scope`].
    pub todos_shown: String,
    /// That calendar has a week and not a month.
    pub todos_by_week: bool,
    /// The calendar of the daily notes has a week and not a month (the plan, section 3.2).
    pub days_by_week: bool,
    /// All notes lists the daily notes too, which have a list of their own under Today (the
    /// plan, section 3.1).
    pub days_in_all_notes: bool,
    /// The list of the daily notes has the days with nothing written in them too (the plan,
    /// section 3.1).
    pub show_empty_days: bool,
    /// The order chosen for each list of notes, by [`ListKey`]. A list that is not here is
    /// in the usual order (the plan, section 3.1).
    pub list_orders: BTreeMap<String, ListOrder>,
    /// The searches that are kept, in the order they were (the plan, section 3.8).
    pub searches: Vec<KeptSearch>,
    /// Whether the app looks for a new release by itself: when it opens and once a day
    /// after that (the plan, section 10). Choosing Check for Updates does it whatever this
    /// is.
    pub check_for_updates: bool,
    /// Whether a search looks in the text of the PDFs and pictures the notes show, which is
    /// read and kept on this Mac for it (the plan, section 3.34).
    pub search_files: bool,
    /// Whether earlier versions of notes are kept (the plan, section 3.25).
    pub keep_history: bool,
    /// How long they are kept: `month`, `half_year`, `year` or `forever`. Read it with
    /// [`Settings::history_kept_for`].
    pub history_for: String,
    /// Whether the terminal version is in the theme the app is in (the plan, section 3.30).
    pub terminal_follows_app: bool,
    /// Its theme when it is not. Read it with [`Settings::terminal_theme_in_use`].
    pub terminal_theme: String,
    /// Which of its columns are on show beside the note when it opens.
    pub terminal_sidebar: bool,
    pub terminal_list: bool,
}

/// A row at the top of the sidebar, which is there whatever the notes folder holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarRow {
    Today,
    AllNotes,
    Inbox,
    Todo,
    Links,
    Explore,
}

impl SidebarRow {
    /// Every one, from the top.
    pub const ALL: [SidebarRow; 6] = [
        SidebarRow::Today,
        SidebarRow::AllNotes,
        SidebarRow::Inbox,
        SidebarRow::Todo,
        SidebarRow::Links,
        SidebarRow::Explore,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SidebarRow::Today => lang::common::today(),
            SidebarRow::AllNotes => lang::common::all_notes(),
            SidebarRow::Inbox => lang::common::inbox(),
            SidebarRow::Todo => lang::common::todo(),
            SidebarRow::Links => lang::common::links_label(),
            SidebarRow::Explore => lang::common::explore(),
        }
    }

    /// What it is called in the settings file.
    fn key(self) -> &'static str {
        match self {
            SidebarRow::Today => "today",
            SidebarRow::AllNotes => "all-notes",
            SidebarRow::Inbox => "inbox",
            SidebarRow::Todo => "todo",
            SidebarRow::Links => "links",
            SidebarRow::Explore => "explore",
        }
    }

    /// The colour its icon has until another is chosen (the design document, section 7.1).
    /// `None` is the accent in use, whichever that is.
    pub fn usual_colour(self) -> Option<Accent> {
        match self {
            SidebarRow::Today => Some(Accent::Red),
            SidebarRow::AllNotes | SidebarRow::Inbox => None,
            SidebarRow::Todo => Some(Accent::Forest),
            SidebarRow::Links => Some(Accent::Petrol),
            SidebarRow::Explore => Some(Accent::Plum),
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            notes_folder: None,
            source: SourceSettings::default(),
            follow_system: true,
            theme: theme::PRO_LIGHT.to_owned(),
            light_theme: theme::PRO_LIGHT.to_owned(),
            dark_theme: theme::PRO_DARK.to_owned(),
            accent: None,
            old_accent: None,
            sidebar_colours: BTreeMap::new(),
            highlight: Highlight::default(),
            glass_opacity: GLASS_DEFAULT,
            spell_check: true,
            text_replacements: true,
            capture_hotkey: CAPTURE_HOTKEY_DEFAULT.to_owned(),
            today_hotkey: TODAY_HOTKEY_DEFAULT.to_owned(),
            todo_hotkey: TODO_HOTKEY_DEFAULT.to_owned(),
            link_hotkey: LINK_HOTKEY_DEFAULT.to_owned(),
            menu_bar_icon: true,
            quick_entry_destination: QuickEntryDestination::default().id().to_owned(),
            open_after_quick_entry: false,
            export_in_current_theme: false,
            ai_access: false,
            ai_access_level: AccessLevel::default(),
            ai_private_folders: Vec::new(),
            ai_folder: AI_FOLDER_DEFAULT.to_owned(),
            editor_font: NoteFont::default().id().to_owned(),
            editor_text_size: TEXT_SIZE_DEFAULT,
            editor_line_width: LINE_WIDTH_DEFAULT,
            editor_full_width: false,
            typewriter: false,
            dim_paragraphs: false,
            daily_folder: crate::dates::DAILY_FOLDER.to_owned(),
            links_folder: crate::link::LINKS_FOLDER.to_owned(),
            templates_folder: crate::template::TEMPLATES_FOLDER.to_owned(),
            daily_template: None,
            ready_made_gone: BTreeMap::new(),
            links_collections: Collections::default().id().to_owned(),
            links_sort: crate::link::SortBy::default().id().to_owned(),
            links_reversed: false,
            links_as_list: false,
            links_card_width: LINK_CARD_DEFAULT,
            links_keep_text: true,
            reopen_last_note: false,
            editor_style: EditorStyle::default().id().to_owned(),
            show_done_todos: false,
            todo_reminders: true,
            todo_reminder_time: due::clock(MORNING),
            todo_reminder_ahead: 0,
            todos_as_calendar: false,
            todos_as_board: false,
            board_columns: vec![COLUMN_DEFAULT.to_owned()],
            todos_shown: String::new(),
            todos_by_week: true,
            days_by_week: true,
            days_in_all_notes: false,
            show_empty_days: false,
            list_orders: BTreeMap::new(),
            searches: Vec::new(),
            check_for_updates: true,
            search_files: true,
            keep_history: true,
            history_for: KeptFor::default().id().to_owned(),
            terminal_follows_app: false,
            terminal_theme: theme::PRO_DARK.to_owned(),
            terminal_sidebar: true,
            terminal_list: true,
        }
    }
}

/// Which of the theme settings a choice is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeSlot {
    /// The one theme used when not following macOS.
    Fixed,
    /// The theme while macOS is light.
    Light,
    /// The theme while macOS is dark.
    Dark,
    /// The theme of the terminal version.
    Terminal,
}

/// The folder the app keeps its own state in, under the given home folder.
pub fn data_dir(home: &Path) -> PathBuf {
    home.join("Library")
        .join("Application Support")
        .join(crate::APP_NAME)
}

/// Where the settings file is, in the folder the app keeps its state in. The MCP server
/// watches it, to take up a change made in Settings without being started again.
pub fn file(dir: &Path) -> PathBuf {
    dir.join(FILE_NAME)
}

/// The folder a development build keeps its state in, so that it never reads or writes
/// the settings of an installed copy, and so never opens that copy's notes folder.
pub fn dev_data_dir(home: &Path) -> PathBuf {
    home.join("Library")
        .join("Application Support")
        .join(format!("{} Dev", crate::APP_NAME))
}

/// The folder for anything the app can rebuild, under the given home folder.
pub fn cache_dir(home: &Path) -> PathBuf {
    home.join("Library").join("Caches").join(crate::APP_NAME)
}

/// The cache folder of a development build.
pub fn dev_cache_dir(home: &Path) -> PathBuf {
    home.join("Library")
        .join("Caches")
        .join(format!("{} Dev", crate::APP_NAME))
}

/// The cache folder of a run that was given a settings folder of its own (`--data-dir`).
pub fn cache_dir_in(data_dir: &Path) -> PathBuf {
    data_dir.join("Caches")
}

impl Settings {
    /// How long earlier versions are kept. A value this version does not know keeps them
    /// for ever, since what is deleted cannot be had back.
    pub fn history_kept_for(&self) -> KeptFor {
        KeptFor::from_id(&self.history_for).unwrap_or(KeptFor::Forever)
    }

    /// The theme to show, of the themes the app has, given how macOS is set. A setting
    /// that names a theme the app does not have (a newer version's, a mistyped one, or
    /// one whose file has been taken out of the themes folder) gives the first theme of
    /// the right appearance, and the setting is left as it is, so the theme comes back
    /// into use if its file does.
    pub fn theme_in_use<'a>(&self, themes: &'a Themes, system: Appearance) -> &'a ThemeInfo {
        let (id, appearance) = match (self.follow_system, system) {
            (false, _) => (&self.theme, system),
            (true, Appearance::Light) => (&self.light_theme, Appearance::Light),
            (true, Appearance::Dark) => (&self.dark_theme, Appearance::Dark),
        };
        themes
            .find(id)
            .unwrap_or_else(|| themes.fallback(appearance))
    }

    /// The theme of the terminal version. One the app does not have gives a dark one.
    pub fn terminal_theme_in_use<'a>(
        &self,
        themes: &'a Themes,
        system: Appearance,
    ) -> &'a ThemeInfo {
        if self.terminal_follows_app {
            return self.theme_in_use(themes, system);
        }
        themes
            .find(&self.terminal_theme)
            .unwrap_or_else(|| themes.fallback(Appearance::Dark))
    }

    /// The theme a note is exported in: Pro Light, unless the user has asked for
    /// exports to follow the theme in use, which is then `in_use`.
    pub fn export_theme<'a>(&self, themes: &'a Themes, in_use: &'a ThemeInfo) -> &'a ThemeInfo {
        if self.export_in_current_theme {
            in_use
        } else {
            themes.find(theme::PRO_LIGHT).unwrap_or(in_use)
        }
    }

    /// The colour chosen for the icon of a row of the sidebar, or `None` for the usual one.
    pub fn sidebar_choice(&self, row: SidebarRow) -> Option<Accent> {
        self.sidebar_colours.get(row.key()).copied()
    }

    /// The colour that icon is drawn in. `None` is the accent in use.
    pub fn sidebar_colour(&self, row: SidebarRow) -> Option<Accent> {
        self.sidebar_choice(row).or(row.usual_colour())
    }

    /// Chooses it, or with `None` goes back to the usual one.
    pub fn set_sidebar_colour(&mut self, row: SidebarRow, colour: Option<Accent>) {
        match colour {
            Some(colour) => self.sidebar_colours.insert(row.key().to_owned(), colour),
            None => self.sidebar_colours.remove(row.key()),
        };
    }

    /// How opaque the window's glass is, from 0.5 to 1. A value outside the range, which
    /// only a hand-edited file can hold, is brought into it.
    pub fn glass(&self) -> f32 {
        f32::from(self.glass_opacity.clamp(GLASS_MIN, GLASS_MAX)) / 100.
    }

    /// Sets the glass opacity in percent, kept within the range.
    pub fn set_glass(&mut self, percent: u8) {
        self.glass_opacity = percent.clamp(GLASS_MIN, GLASS_MAX);
    }

    /// Records a choice made in the theme picker.
    pub fn set_theme(&mut self, slot: ThemeSlot, id: &str) {
        let id = theme::current_id(id).to_owned();
        match slot {
            ThemeSlot::Fixed => self.theme = id,
            ThemeSlot::Light => self.light_theme = id,
            ThemeSlot::Dark => self.dark_theme = id,
            ThemeSlot::Terminal => self.terminal_theme = id,
        }
    }

    fn hotkey_text(&self, hotkey: Hotkey) -> &str {
        match hotkey {
            Hotkey::Capture => &self.capture_hotkey,
            Hotkey::Today => &self.today_hotkey,
            Hotkey::Todo => &self.todo_hotkey,
            Hotkey::Link => &self.link_hotkey,
        }
    }

    /// The shortcut set for `hotkey`, or `None` if the user has turned it off. A setting
    /// that cannot be read as a shortcut, which only a hand-edited file can hold, gives
    /// the default, and the file is left as it is.
    pub fn hotkey(&self, hotkey: Hotkey) -> Option<Shortcut> {
        let written = self.hotkey_text(hotkey).trim();
        if written.is_empty() {
            return None;
        }
        Shortcut::parse(written).or_else(|| Shortcut::parse(hotkey.default_shortcut()))
    }

    /// Sets the shortcut for `hotkey`; `None` turns it off.
    pub fn set_hotkey(&mut self, hotkey: Hotkey, shortcut: Option<&Shortcut>) {
        let written = shortcut.map(Shortcut::to_string).unwrap_or_default();
        match hotkey {
            Hotkey::Capture => self.capture_hotkey = written,
            Hotkey::Today => self.today_hotkey = written,
            Hotkey::Todo => self.todo_hotkey = written,
            Hotkey::Link => self.link_hotkey = written,
        }
    }

    /// Whether `hotkey` is set to the shortcut it started with.
    pub fn hotkey_is_default(&self, hotkey: Hotkey) -> bool {
        self.hotkey(hotkey) == Shortcut::parse(hotkey.default_shortcut())
    }

    /// The other hotkey, if it is set to `shortcut` already: one shortcut cannot do both.
    pub fn hotkey_taken_by(&self, hotkey: Hotkey, shortcut: &Shortcut) -> Option<Hotkey> {
        Hotkey::ALL
            .into_iter()
            .find(|other| *other != hotkey && self.hotkey(*other).as_ref() == Some(shortcut))
    }

    /// The name of the assistant's folder. A setting that is not a plain folder name (an
    /// empty one, a path, a hidden name) gives the default, and the file is left as it is.
    pub fn ai_folder(&self) -> &str {
        match crate::vault::plain_folder_name(&self.ai_folder) {
            Ok(name) if !name.starts_with('.') => name,
            _ => AI_FOLDER_DEFAULT,
        }
    }

    /// The family a note's body is set in. A setting that names none of the three, which
    /// only a hand-edited file can hold, gives the system font, and the file is left as
    /// it is.
    pub fn note_font(&self) -> NoteFont {
        NoteFont::from_id(&self.editor_font).unwrap_or_default()
    }

    pub fn set_note_font(&mut self, font: NoteFont) {
        self.editor_font = font.id().to_owned();
    }

    /// How a note is edited. A setting that names neither style, which only a
    /// hand-edited file can hold, gives the source editor, and the file is left as it
    /// is.
    /// When the day's reminder of todos is given.
    pub fn reminder_time(&self) -> due::Time {
        due::read_time(&self.todo_reminder_time).unwrap_or(MORNING)
    }

    /// When reminders of todos are given. More than a day ahead, which only a file written
    /// by hand can say, is a day.
    pub fn reminder_rules(&self) -> crate::remind::Rules {
        crate::remind::Rules {
            morning: self.reminder_time(),
            ahead: self.todo_reminder_ahead.min(24 * 60),
        }
    }

    /// How the Todo view shows the todos.
    pub fn todo_view(&self) -> TodoView {
        match (self.todos_as_board, self.todos_as_calendar) {
            (true, _) => TodoView::Board,
            (false, true) => TodoView::Calendar,
            (false, false) => TodoView::List,
        }
    }

    pub fn set_todo_view(&mut self, view: TodoView) {
        self.todos_as_calendar = view == TodoView::Calendar;
        self.todos_as_board = view == TodoView::Board;
    }

    /// The user's own columns of the board.
    pub fn board_columns(&self) -> Columns {
        Columns::named(&self.board_columns)
    }

    /// Names the columns of the board from what was typed, with commas between them, and says
    /// whether that changed anything. Names that cannot be used are refused with the reason.
    /// No todo is changed: one with the status of a column that has gone has a column of its
    /// own.
    pub fn set_board_columns(&mut self, typed: &str) -> std::result::Result<bool, String> {
        let names = Columns::typed(typed)
            .map_err(|refused| refused.said())?
            .names();
        let changed = self.board_columns != names;
        self.board_columns = names;
        Ok(changed)
    }

    /// Which todos the Todo view shows. It is all of them when what is named here has gone from
    /// the notes ([`TodoScope::in_use`]).
    pub fn todo_scope(&self) -> TodoScope {
        TodoScope::read(&self.todos_shown)
    }

    pub fn set_todo_scope(&mut self, scope: &TodoScope) {
        self.todos_shown = scope.written();
    }

    /// The kept search that looks for these words.
    pub fn kept_search(&self, words: &str) -> Option<&KeptSearch> {
        self.searches.iter().find(|search| search.words == words)
    }

    /// Keeps a search, or gives one that is kept another name. With no name it has its words
    /// for one.
    pub fn keep_search(&mut self, name: &str, words: &str) {
        let words = words.trim();
        if words.is_empty() {
            return;
        }
        let name = match name.trim() {
            "" => words,
            name => name,
        };
        let search = KeptSearch {
            name: name.to_owned(),
            words: words.to_owned(),
        };
        match self.searches.iter_mut().find(|kept| kept.words == words) {
            Some(kept) => *kept = search,
            None => self.searches.push(search),
        }
    }

    pub fn drop_search(&mut self, words: &str) {
        self.searches.retain(|search| search.words != words);
    }

    pub fn quick_entry_destination(&self) -> QuickEntryDestination {
        QuickEntryDestination::from_id(&self.quick_entry_destination).unwrap_or_default()
    }

    pub fn set_quick_entry_destination(&mut self, to: QuickEntryDestination) {
        self.quick_entry_destination = to.id().to_owned();
    }

    /// The notes All notes lists: all but the templates, and but the daily ones too unless
    /// they are asked for.
    pub fn all_notes(&self) -> Scope {
        Scope::AllNotes {
            days: self.days_in_all_notes,
        }
    }

    /// The order of a list of notes. With `days` it is the list of daily notes, which is
    /// in order of the days whatever is chosen, and has only a direction to choose.
    pub fn note_order(&self, list: &ListKey, days: bool) -> Order {
        let chosen = self.list_orders.get(&list.0);
        let reversed = chosen.is_some_and(|chosen| chosen.reversed);
        if days {
            return Order::Days {
                oldest_first: reversed,
            };
        }
        Order::By {
            sort: chosen
                .and_then(|chosen| SortBy::from_id(&chosen.sort))
                .unwrap_or_default(),
            reversed,
        }
    }

    /// Chooses what a list is in order of, in that order's usual direction.
    pub fn set_note_sort(&mut self, list: &ListKey, by: SortBy) {
        let order = self.list_orders.entry(list.0.clone()).or_default();
        if SortBy::from_id(&order.sort).unwrap_or_default() != by {
            order.reversed = false;
        }
        order.sort = by.id().to_owned();
        self.forget_usual_orders();
    }

    /// Turns the order of a list round, or puts it back.
    pub fn set_note_order_reversed(&mut self, list: &ListKey, reversed: bool) {
        let order = self.list_orders.entry(list.0.clone()).or_default();
        order.reversed = reversed;
        self.forget_usual_orders();
    }

    /// A list in the usual order needs no entry.
    fn forget_usual_orders(&mut self) {
        self.list_orders.retain(|_, order| {
            order.reversed || SortBy::from_id(&order.sort).unwrap_or_default() != SortBy::default()
        });
    }

    pub fn editor_style(&self) -> EditorStyle {
        EditorStyle::from_id(&self.editor_style).unwrap_or_default()
    }

    pub fn set_editor_style(&mut self, style: EditorStyle) {
        self.editor_style = style.id().to_owned();
    }

    /// The size of a note's body text in the read view, in points. A value outside the
    /// range, which only a hand-edited file can hold, is brought into it.
    pub fn text_size(&self) -> u8 {
        self.editor_text_size.clamp(TEXT_SIZE_MIN, TEXT_SIZE_MAX)
    }

    /// Sets the text size in points, kept within the range.
    pub fn set_text_size(&mut self, points: u8) {
        self.editor_text_size = points.clamp(TEXT_SIZE_MIN, TEXT_SIZE_MAX);
    }

    /// How much larger or smaller than the design's sizes a note's type is drawn: 1 at
    /// the default size.
    pub fn text_scale(&self) -> f32 {
        f32::from(self.text_size()) / f32::from(TEXT_SIZE_DEFAULT)
    }

    /// The least width of a card on the Links page, brought within what is offered.
    pub fn link_card(&self) -> u16 {
        self.links_card_width.clamp(LINK_CARD_MIN, LINK_CARD_MAX)
    }

    /// How wide the note's column may grow, in points, brought into its range.
    pub fn line_width(&self) -> u16 {
        self.editor_line_width.clamp(LINE_WIDTH_MIN, LINE_WIDTH_MAX)
    }

    /// Sets the width of the note's column in points, kept within the range.
    pub fn set_line_width(&mut self, points: u16) {
        self.editor_line_width = points.clamp(LINE_WIDTH_MIN, LINE_WIDTH_MAX);
    }

    /// The name of the folder the daily notes are in. A setting that is not a plain
    /// folder name (an empty one, a path, a hidden name) gives the default, and the file
    /// is left as it is.
    pub fn daily_folder(&self) -> &str {
        match crate::vault::plain_folder_name(&self.daily_folder) {
            Ok(name) if !name.starts_with('.') => name,
            _ => crate::dates::DAILY_FOLDER,
        }
    }

    /// Names the folder the daily notes are in, and says whether that changed anything.
    /// A name that is not one plain folder name is refused with the reason, and so is the
    /// name of a folder that is kept for something else: the Inbox, the images and the
    /// assistant's folder. Nothing on the disk is renamed or moved: the notes in the
    /// folder that was named before stay where they are.
    pub fn set_daily_folder(&mut self, name: &str) -> std::result::Result<bool, &'static str> {
        let name = crate::vault::folder_name(name)?;
        let taken = |other: &str| name.to_lowercase() == other.to_lowercase();
        if taken(crate::library::INBOX_FOLDER) {
            return Err(lang::settings::the_inbox_holds_what_was_captured());
        }
        if taken(crate::images::ASSETS_FOLDER) {
            return Err(lang::settings::that_folder_holds_the_notes_images());
        }
        if taken(self.ai_folder()) {
            return Err(lang::settings::that_is_the_assistants_folder());
        }
        if taken(self.links_folder()) {
            return Err(lang::settings::that_folder_holds_your_links());
        }
        if taken(self.templates_folder()) {
            return Err(lang::settings::that_folder_holds_your_templates());
        }
        let changed = self.daily_folder() != name;
        self.daily_folder = name.to_owned();
        Ok(changed)
    }

    /// The name of the folder saved web pages are in, read as [`Settings::daily_folder`]
    /// is. If the file names the same folder for both, the days have it.
    pub fn links_folder(&self) -> &str {
        match crate::vault::plain_folder_name(&self.links_folder) {
            Ok(name)
                if !name.starts_with('.')
                    && name.to_lowercase() != self.daily_folder().to_lowercase() =>
            {
                name
            }
            _ => crate::link::LINKS_FOLDER,
        }
    }

    /// Names the folder saved web pages are in, and says whether that changed anything. As
    /// with the days, a name that is kept for something else is refused, and nothing on
    /// the disk is renamed or moved.
    pub fn set_links_folder(&mut self, name: &str) -> std::result::Result<bool, &'static str> {
        let name = crate::vault::folder_name(name)?;
        let taken = |other: &str| name.to_lowercase() == other.to_lowercase();
        if taken(crate::library::INBOX_FOLDER) {
            return Err(lang::settings::the_inbox_holds_what_was_captured_so_links_need_a());
        }
        if taken(crate::images::ASSETS_FOLDER) {
            return Err(lang::settings::that_folder_holds_the_notes_images());
        }
        if taken(self.ai_folder()) {
            return Err(lang::settings::that_is_the_assistants_folder());
        }
        if taken(self.daily_folder()) {
            return Err(lang::settings::that_folder_holds_the_daily_notes());
        }
        if taken(self.templates_folder()) {
            return Err(lang::settings::that_folder_holds_your_templates());
        }
        let changed = self.links_folder() != name;
        self.links_folder = name.to_owned();
        Ok(changed)
    }

    /// The name of the folder templates are in, read as [`Settings::links_folder`] is. If
    /// the file names it for the days or the links as well, they have it.
    pub fn templates_folder(&self) -> &str {
        match crate::vault::plain_folder_name(&self.templates_folder) {
            Ok(name)
                if !name.starts_with('.')
                    && ![self.daily_folder(), self.links_folder()]
                        .iter()
                        .any(|other| name.to_lowercase() == other.to_lowercase()) =>
            {
                name
            }
            _ => crate::template::TEMPLATES_FOLDER,
        }
    }

    /// Names the folder templates are in, and says whether that changed anything. As with
    /// the days, a name that is kept for something else is refused, and nothing on the disk
    /// is renamed or moved.
    pub fn set_templates_folder(&mut self, name: &str) -> std::result::Result<bool, &'static str> {
        let name = crate::vault::folder_name(name)?;
        let taken = |other: &str| name.to_lowercase() == other.to_lowercase();
        if taken(crate::library::INBOX_FOLDER) {
            return Err(lang::settings::the_inbox_holds_what_was_captured_so_templates_need_a());
        }
        if taken(crate::images::ASSETS_FOLDER) {
            return Err(lang::settings::that_folder_holds_the_notes_images());
        }
        if taken(self.ai_folder()) {
            return Err(lang::settings::that_is_the_assistants_folder());
        }
        if taken(self.daily_folder()) {
            return Err(lang::settings::that_folder_holds_the_daily_notes());
        }
        if taken(self.links_folder()) {
            return Err(lang::settings::that_folder_holds_your_links());
        }
        let changed = self.templates_folder() != name;
        self.templates_folder = name.to_owned();
        Ok(changed)
    }

    /// The template new daily notes begin from, as a path inside the notes folder.
    pub fn daily_template(&self) -> Option<PathBuf> {
        let template = self.daily_template.as_deref()?;
        Some(Path::new(self.templates_folder()).join(template))
    }

    /// Where the daily notes are and what a new one begins from, in the notes folder `root`.
    pub fn days(&self, root: &Path) -> crate::daily::Days {
        let template = self.daily_template();
        crate::daily::Days {
            folder: self.daily_folder().to_owned(),
            ready: template
                .as_deref()
                .and_then(|template| self.ready_made_at(root, template)),
            template,
        }
    }

    /// The names of the ready-made templates that `root` has no more.
    fn gone(&self, root: &Path) -> &BTreeSet<String> {
        static NONE: BTreeSet<String> = BTreeSet::new();
        self.ready_made_gone.get(root).unwrap_or(&NONE)
    }

    /// The templates there are, by name: the user's own and the ready-made ones.
    pub fn templates(&self, library: &Library) -> Vec<Template> {
        template::list(library, self.templates_folder(), self.gone(&library.root))
    }

    /// The text of the ready-made template that is offered at `rel`, where a file would be
    /// if it had one.
    pub fn ready_made_at(&self, root: &Path, rel: &Path) -> Option<&'static str> {
        let (name, text) = template::starter_at(rel)?;
        (template::is_template(self.templates_folder(), rel) && !self.gone(root).contains(name))
            .then_some(text)
    }

    /// Remembers which of the ready-made templates the user has their own of, so that none
    /// comes back when that is renamed or deleted, by whatever program. Says whether there
    /// was one to remember.
    pub fn keep_own_templates(&mut self, library: &Library) -> bool {
        let templates = self.templates(library);
        let mut changed = false;
        for name in template::owned(&templates) {
            changed |= self.ready_made_goes(&library.root, name);
        }
        changed
    }

    fn ready_made_goes(&mut self, root: &Path, name: &str) -> bool {
        let gone = self.ready_made_gone.entry(root.to_path_buf()).or_default();
        gone.insert(name.to_owned())
    }

    /// Takes the ready-made template at `rel` out of those that are offered.
    pub fn remove_ready_made(&mut self, root: &Path, rel: &Path) {
        if let Some((name, _)) = template::starter_at(rel) {
            self.ready_made_goes(root, name);
        }
    }

    /// The ready-made templates that have gone and that the user has none of their own by
    /// the name of: what [`Settings::put_back_ready_made`] would bring back.
    pub fn ready_made_missing(&self, library: &Library) -> Vec<&'static str> {
        let own = template::owned(&self.templates(library));
        let gone = self.gone(&library.root);
        template::STARTERS
            .iter()
            .map(|(name, _)| *name)
            .filter(|name| gone.contains(*name) && !own.contains(name))
            .collect()
    }

    /// Offers every ready-made template again. The user's own stay as they are.
    pub fn put_back_ready_made(&mut self, library: &Library) {
        self.ready_made_gone.remove(&library.root);
        self.keep_own_templates(library);
    }

    /// A note that may be a template, or the folder it is in, has another path. The daily
    /// notes go on beginning from
    /// it, unless it is not a template any more, and a ready-made one that was renamed does
    /// not come back under its old name. Says whether anything changed.
    pub fn template_moved(&mut self, root: &Path, from: &Path, to: &Path) -> bool {
        let folder = self.templates_folder().to_owned();
        let mut changed = false;
        if let Some(template) = self.daily_template()
            && let Some(now) = crate::filing::followed(&template, from, to)
        {
            self.daily_template = now.strip_prefix(&folder).ok().map(Path::to_path_buf);
            changed = true;
        }
        if template::is_template(&folder, from)
            && let Some((name, _)) = template::starter_at(from)
        {
            changed |= self.ready_made_goes(root, name);
        }
        changed
    }

    /// Where the collections of links are shown. A place this version does not know gives
    /// the default, and the file is left as it is.
    pub fn collections(&self) -> Collections {
        Collections::from_id(&self.links_collections).unwrap_or_default()
    }

    /// The order the links are shown in.
    pub fn links_order(&self) -> crate::link::Order {
        crate::link::Order {
            by: crate::link::SortBy::from_id(&self.links_sort).unwrap_or_default(),
            reversed: self.links_reversed,
        }
    }

    /// Chooses what the links are in order of, the usual way round.
    pub fn set_links_sort(&mut self, by: crate::link::SortBy) {
        self.links_sort = by.id().to_owned();
        self.links_reversed = false;
    }

    /// The folders a scan of the notes folder has to know by name.
    pub fn places(&self) -> crate::library::Places<'_> {
        crate::library::Places {
            daily: self.daily_folder(),
            links: self.links_folder(),
            templates: self.templates_folder(),
        }
    }

    /// Whether a folder, as a path relative to the notes folder, is private or inside a
    /// private folder.
    pub fn is_private(&self, folder: &Path) -> bool {
        self.ai_private_folders
            .iter()
            .any(|private| folder.starts_with(private))
    }

    /// Makes a folder private, or stops it being private. The list is kept in order and
    /// without repeats. A folder inside one that is already private adds nothing.
    pub fn set_private(&mut self, folder: &Path, private: bool) {
        if folder.as_os_str().is_empty() {
            return;
        }
        if private {
            if !self.is_private(folder) {
                // It now covers any folder inside it that was listed on its own.
                self.ai_private_folders
                    .retain(|listed| !listed.starts_with(folder));
                self.ai_private_folders.push(folder.to_path_buf());
                self.ai_private_folders.sort();
            }
        } else {
            self.ai_private_folders.retain(|listed| listed != folder);
        }
    }

    /// A folder was renamed or moved, from one path relative to the notes folder to
    /// another: a private folder that is it, or inside it, stays private at its new
    /// path, and what was chosen for its notes and its todos goes with it. Returns whether
    /// anything changed.
    ///
    /// A folder moved into a private folder needs nothing here: it is private by being
    /// inside one.
    pub fn folder_moved(&mut self, from: &Path, to: &Path) -> bool {
        if from == to || from.as_os_str().is_empty() {
            return false;
        }
        // The order chosen for the folder, and for those in it, goes with it.
        let mut orders = BTreeMap::new();
        let mut reordered = false;
        for (list, order) in std::mem::take(&mut self.list_orders) {
            let moved = list
                .strip_prefix(FOLDER_LIST)
                .and_then(|folder| Path::new(folder).strip_prefix(from).ok())
                .map(|inside| ListKey::folder(&to.join(inside)).0);
            reordered |= moved.is_some();
            orders.insert(moved.unwrap_or(list), order);
        }
        self.list_orders = orders;
        // And so does the choice of its todos.
        let mut changed = false;
        if let TodoScope::Folder(shown) = self.todo_scope()
            && let Ok(inside) = shown.strip_prefix(from)
        {
            // Joined from its parts, so that nothing inside adds no slash.
            let now = to.join(inside).components().collect();
            self.set_todo_scope(&TodoScope::Folder(now));
            reordered = true;
        }
        for listed in &mut self.ai_private_folders {
            if let Ok(inside) = listed.strip_prefix(from) {
                *listed = to.join(inside);
                changed = true;
            }
        }
        if changed {
            // One that is now inside another private folder adds nothing.
            let all = self.ai_private_folders.clone();
            self.ai_private_folders.retain(|listed| {
                !all.iter()
                    .any(|other| other != listed && listed.starts_with(other))
            });
            self.ai_private_folders.sort();
            self.ai_private_folders.dedup();
        }
        changed || reordered
    }

    /// Keeps the order chosen for a tag's list, and the choice of its todos, when the tag is
    /// given another name.
    /// `now` gives the tag that one has become, by key, and nothing for one that is still
    /// what it was. A list that has an order of its own keeps that. Returns whether
    /// anything changed.
    pub fn tags_renamed(&mut self, now: impl Fn(&str) -> Option<String>) -> bool {
        let moved: Vec<(String, String)> = self
            .list_orders
            .keys()
            .filter_map(|list| {
                let to = now(list.strip_prefix(TAG_LIST)?)?;
                Some((list.clone(), ListKey::tag(&to).0))
            })
            .collect();
        for (from, to) in &moved {
            if let Some(order) = self.list_orders.remove(from) {
                self.list_orders.entry(to.clone()).or_insert(order);
            }
        }
        let mut changed = !moved.is_empty();
        if let TodoScope::Tag(shown) = self.todo_scope()
            && let Some(to) = now(&shown)
        {
            self.set_todo_scope(&TodoScope::Tag(to));
            changed = true;
        }
        changed
    }

    /// Reads the settings from `dir`. A missing file is not an error: it means a first
    /// launch, and gives the defaults.
    pub fn load(dir: &Path) -> Result<Self> {
        let path = dir.join(FILE_NAME);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Settings::default()),
            Err(error) => return Err(Error::io(lang::doing::to_read(), &path, error)),
        };
        let mut settings: Settings =
            serde_json::from_str(&text).map_err(|error| Error::Format {
                what: lang::settings::the_settings_file(),
                path,
                detail: error.to_string(),
            })?;
        for id in [
            &mut settings.theme,
            &mut settings.light_theme,
            &mut settings.dark_theme,
            &mut settings.terminal_theme,
        ] {
            let current = theme::current_id(id);
            if current != id {
                *id = current.to_owned();
            }
        }
        // An accent chosen before it could be used in every theme is kept. Ink blue was
        // the previous default.
        if let Some(old) = settings.old_accent.take()
            && settings.accent.is_none()
            && old != Accent::default()
        {
            settings.accent = Some(old);
        }
        Ok(settings)
    }

    /// Writes the settings into `dir`, creating the folder if it is not there.
    pub fn save(&self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir).map_err(|error| Error::io(lang::doing::to_create(), dir, error))?;
        let path = dir.join(FILE_NAME);
        let mut text = serde_json::to_string_pretty(self).map_err(|error| Error::Format {
            what: lang::settings::the_settings(),
            path: path.clone(),
            detail: error.to_string(),
        })?;
        text.push('\n');
        crate::fs::write_atomic(&path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary() -> Result<tempfile::TempDir> {
        tempfile::tempdir().map_err(|e| Error::io("create", Path::new("a temporary folder"), e))
    }

    #[test]
    fn a_sidebar_icon_has_its_usual_colour_until_another_is_chosen() {
        let mut settings = Settings::default();
        assert_eq!(
            settings.sidebar_colour(SidebarRow::Today),
            Some(Accent::Red)
        );
        assert_eq!(settings.sidebar_colour(SidebarRow::Inbox), None);
        settings.set_sidebar_colour(SidebarRow::Inbox, Some(Accent::Plum));
        settings.set_sidebar_colour(SidebarRow::Today, Some(Accent::Red));
        let text = serde_json::to_string(&settings).unwrap_or_default();
        assert!(
            text.contains(r#""sidebar_colours":{"inbox":"plum","today":"red"}"#),
            "{text}"
        );
        let mut read: Settings = serde_json::from_str(&text).unwrap_or_default();
        assert_eq!(read.sidebar_choice(SidebarRow::Inbox), Some(Accent::Plum));
        read.set_sidebar_colour(SidebarRow::Inbox, None);
        assert_eq!(read.sidebar_colour(SidebarRow::Inbox), None);
        // The usual one, chosen, is a choice like any other.
        assert_eq!(read.sidebar_choice(SidebarRow::Today), Some(Accent::Red));
        // Settings from before there was a choice.
        let old: Settings = serde_json::from_str("{}").unwrap_or_default();
        assert_eq!(old.sidebar_choice(SidebarRow::Today), None);
    }

    #[test]
    fn how_long_versions_are_kept_is_never_guessed_short() {
        let mut settings = Settings::default();
        assert_eq!(settings.history_kept_for(), KeptFor::Year);
        for kept in KeptFor::ALL {
            settings.history_for = kept.id().to_owned();
            assert_eq!(settings.history_kept_for(), kept);
        }
        settings.history_for = "a decade".to_owned();
        assert_eq!(settings.history_kept_for().days(), None);
    }

    #[test]
    fn a_missing_file_gives_the_defaults() -> Result<()> {
        let dir = temporary()?;
        let settings = Settings::load(dir.path())?;
        assert_eq!(settings, Settings::default());
        assert_eq!(settings.notes_folder, None);
        assert!(settings.follow_system);
        assert_eq!(settings.light_theme, "pro-light");
        assert_eq!(settings.dark_theme, "pro-dark");
        assert_eq!(settings.accent, None);
        assert_eq!(settings.glass_opacity, 70);
        Ok(())
    }

    #[test]
    fn settings_survive_a_save_and_a_load() -> Result<()> {
        let dir = temporary()?;
        let state = dir.path().join("Application Support").join("Russ.MD");
        let settings = Settings {
            notes_folder: Some(PathBuf::from("/Users/someone/Notes")),
            follow_system: false,
            theme: "pro-dark".into(),
            accent: Some(Accent::Forest),
            glass_opacity: 85,
            spell_check: false,
            menu_bar_icon: false,
            quick_entry_destination: "inbox".into(),
            open_after_quick_entry: true,
            ..Settings::default()
        };
        settings.save(&state)?;
        assert_eq!(Settings::load(&state)?, settings);
        Ok(())
    }

    #[test]
    fn an_accent_from_before_every_theme_took_one_is_kept() -> Result<()> {
        let dir = temporary()?;
        let read = |text: &str| {
            fs::write(dir.path().join(FILE_NAME), text)
                .map_err(|e| Error::io("write", dir.path(), e))?;
            Settings::load(dir.path())
        };
        assert_eq!(read(r#"{"accent": "plum"}"#)?.accent, Some(Accent::Plum));
        // Ink blue was the default, so a theme's own accent stays as it was.
        assert_eq!(read(r#"{"accent": "ink-blue"}"#)?.accent, None);
        // Once chosen for every theme, ink blue is a choice, and is kept as one.
        let chosen = Settings {
            accent: Some(Accent::InkBlue),
            ..Settings::default()
        };
        chosen.save(dir.path())?;
        assert_eq!(Settings::load(dir.path())?, chosen);
        Settings::default().save(dir.path())?;
        assert_eq!(Settings::load(dir.path())?.accent, None);
        Ok(())
    }

    #[test]
    fn unknown_and_missing_keys_are_tolerated() -> Result<()> {
        let dir = temporary()?;
        fs::write(
            dir.path().join(FILE_NAME),
            r#"{"theme": "pro-dark", "something_newer": true, "show_calendar": true}"#,
        )
        .map_err(|e| Error::io("write", dir.path(), e))?;
        let settings = Settings::load(dir.path())?;
        assert_eq!(settings.theme, "pro-dark");
        assert!(settings.follow_system);
        assert_eq!(settings.accent, None);
        assert!(settings.spell_check);
        // The menu bar icon is there, and a saved note is not opened, until asked.
        assert!(settings.menu_bar_icon);
        assert!(!settings.open_after_quick_entry);
        Ok(())
    }

    #[test]
    fn the_quick_entry_box_starts_on_todays_note_until_another_is_chosen() -> Result<()> {
        let mut settings = Settings::default();
        assert_eq!(
            settings.quick_entry_destination(),
            QuickEntryDestination::Today
        );
        assert_eq!(
            QuickEntryDestination::ALL.map(QuickEntryDestination::label),
            ["Today’s note", "Todo", "Inbox", "Link"]
        );
        settings.set_quick_entry_destination(QuickEntryDestination::Todo);
        assert_eq!(settings.quick_entry_destination, "todo");

        // A choice is kept, and a hand-edited name it does not know gives the default.
        let dir = temporary()?;
        settings.save(dir.path())?;
        assert_eq!(
            Settings::load(dir.path())?.quick_entry_destination(),
            QuickEntryDestination::Todo
        );
        fs::write(
            dir.path().join(FILE_NAME),
            r#"{"quick_entry_destination": "elsewhere"}"#,
        )
        .map_err(|e| Error::io("write", dir.path(), e))?;
        assert_eq!(
            Settings::load(dir.path())?.quick_entry_destination(),
            QuickEntryDestination::Today
        );
        Ok(())
    }

    #[test]
    fn the_order_of_a_tags_list_goes_with_its_new_name() {
        let mut settings = Settings::default();
        let by = |settings: &Settings, tag| settings.note_order(&ListKey::tag(tag), false);
        settings.set_note_sort(&ListKey::tag("work"), SortBy::Title);
        settings.set_note_sort(&ListKey::tag("work/new"), SortBy::Title);
        settings.set_note_sort(&ListKey::tag("job/new"), SortBy::Created);
        settings.set_note_sort(&ListKey::folder(Path::new("work")), SortBy::Title);
        let (work, new) = (by(&settings, "work"), by(&settings, "job/new"));
        let plain = by(&settings, "none");
        let now = |key: &str| Some(format!("job{}", key.strip_prefix("work")?));
        assert!(settings.tags_renamed(now));
        assert_eq!(by(&settings, "job"), work);
        // One that had an order of its own keeps it.
        assert_eq!(by(&settings, "job/new"), new);
        assert_eq!(by(&settings, "work"), plain);
        let folder = ListKey::folder(Path::new("work"));
        assert_eq!(settings.note_order(&folder, false), work);
        assert!(!settings.tags_renamed(now));
    }

    #[test]
    fn the_todo_page_is_shown_one_way_and_keeps_its_columns() -> Result<()> {
        let mut settings = Settings::default();
        assert_eq!(settings.todo_view(), TodoView::List);
        assert_eq!(settings.board_columns().written(), "Doing");
        for view in TodoView::ALL {
            settings.set_todo_view(view);
            assert_eq!(settings.todo_view(), view);
        }
        assert_eq!(settings.set_board_columns("Doing, On  hold"), Ok(true));
        assert_eq!(settings.set_board_columns(" Doing,On hold,"), Ok(false));
        // What cannot be used changes nothing.
        assert!(settings.set_board_columns("Doing, Done").is_err());
        let dir = temporary()?;
        settings.save(dir.path())?;
        let mut loaded = Settings::load(dir.path())?;
        assert_eq!(loaded.todo_view(), TodoView::Board);
        assert_eq!(loaded.board_columns().names(), ["Doing", "On hold"]);
        // None between To do and Done is a choice too.
        assert_eq!(loaded.set_board_columns(""), Ok(true));
        loaded.save(dir.path())?;
        assert!(
            Settings::load(dir.path())?
                .board_columns()
                .names()
                .is_empty()
        );
        Ok(())
    }

    #[test]
    fn the_todos_that_are_shown_follow_the_name_of_their_folder_or_tag() {
        let mut settings = Settings::default();
        assert!(!settings.folder_moved(Path::new("Work"), Path::new("Job")));
        settings.set_todo_scope(&TodoScope::Folder("Work/Clients".into()));
        assert!(settings.folder_moved(Path::new("Work"), Path::new("Old/Work")));
        assert_eq!(
            settings.todo_scope(),
            TodoScope::Folder("Old/Work/Clients".into())
        );
        assert!(settings.folder_moved(Path::new("Old/Work/Clients"), Path::new("Clients")));
        assert_eq!(settings.todos_shown, "folder:Clients");
        settings.set_todo_scope(&TodoScope::Tag("home/family".to_owned()));
        let now = |key: &str| Some(format!("house{}", key.strip_prefix("home")?));
        assert!(settings.tags_renamed(now));
        assert_eq!(settings.todos_shown, "tag:house/family");
        assert!(!settings.tags_renamed(now));
    }

    #[test]
    fn each_list_has_an_order_of_its_own_that_is_kept() -> Result<()> {
        let mut settings = Settings::default();
        let by = |sort, reversed| Order::By { sort, reversed };
        let work = ListKey::folder(Path::new("Work"));
        let clients = ListKey::folder(Path::new("Work/Clients"));
        let daily = ListKey::folder(Path::new("Daily"));
        settings.set_note_sort(&work, SortBy::Title);
        settings.set_note_order_reversed(&work, true);
        settings.set_note_sort(&clients, SortBy::Created);
        settings.set_note_order_reversed(&daily, true);

        let dir = temporary()?;
        settings.save(dir.path())?;
        let mut settings = Settings::load(dir.path())?;
        assert_eq!(settings.note_order(&work, false), by(SortBy::Title, true));
        assert_eq!(
            settings.note_order(&clients, false),
            by(SortBy::Created, false)
        );
        for other in [ListKey::all(), ListKey::tag("work")] {
            assert_eq!(
                settings.note_order(&other, false),
                by(SortBy::Edited, false)
            );
        }
        // The daily notes have a direction and nothing else.
        assert_eq!(
            settings.note_order(&daily, true),
            Order::Days { oldest_first: true }
        );
        assert_eq!(
            settings.note_order(&work, true),
            Order::Days { oldest_first: true }
        );

        // The same order again leaves the direction, and another starts the usual way.
        settings.set_note_sort(&work, SortBy::Title);
        assert_eq!(settings.note_order(&work, false), by(SortBy::Title, true));

        // A folder that moves takes its order, and those of the folders in it.
        assert!(settings.folder_moved(Path::new("Work"), Path::new("Old/Work")));
        let moved = ListKey::folder(Path::new("Old/Work"));
        let inside = ListKey::folder(Path::new("Old/Work/Clients"));
        assert_eq!(settings.note_order(&moved, false), by(SortBy::Title, true));
        assert_eq!(
            settings.note_order(&inside, false),
            by(SortBy::Created, false)
        );
        assert_eq!(settings.note_order(&work, false), by(SortBy::Edited, false));

        settings.set_note_sort(&moved, SortBy::Edited);
        settings.set_note_sort(&inside, SortBy::Edited);
        settings.set_note_order_reversed(&daily, false);
        assert_eq!(settings.list_orders, BTreeMap::new());
        Ok(())
    }

    #[test]
    fn a_damaged_file_is_reported_with_its_path() -> Result<()> {
        let dir = temporary()?;
        fs::write(dir.path().join(FILE_NAME), "{not json")
            .map_err(|e| Error::io("write", dir.path(), e))?;
        let message = Settings::load(dir.path()).err().map(|e| e.to_string());
        assert!(
            message.is_some_and(|m| m.contains("settings.json") && m.contains("settings file"))
        );
        Ok(())
    }

    #[test]
    fn the_data_folder_is_in_application_support() {
        assert_eq!(
            data_dir(Path::new("/Users/someone")),
            PathBuf::from("/Users/someone/Library/Application Support/Russ.MD")
        );
    }

    #[test]
    fn the_default_glass_is_the_one_the_themes_are_derived_with() {
        let settings = Settings::default();
        assert_eq!(settings.glass(), theme::DEFAULT_GLASS_OPACITY);
        assert_eq!(GLASS_DEFAULT % GLASS_STEP, 0);
    }

    #[test]
    fn the_glass_stays_within_its_range() -> Result<()> {
        let mut settings = Settings::default();
        settings.set_glass(20);
        assert_eq!(settings.glass_opacity, 50);
        settings.set_glass(255);
        assert_eq!(settings.glass_opacity, 100);
        assert_eq!(settings.glass(), 1.);
        settings.set_glass(85);
        assert_eq!(settings.glass(), 0.85);

        // A hand-edited file is read as it is and brought into range when used.
        let dir = temporary()?;
        fs::write(dir.path().join(FILE_NAME), r#"{"glass_opacity": 10}"#)
            .map_err(|e| Error::io("write", dir.path(), e))?;
        let edited = Settings::load(dir.path())?;
        assert_eq!(edited.glass_opacity, 10);
        assert_eq!(edited.glass(), 0.5);

        // A file from before the setting existed takes the default.
        fs::write(dir.path().join(FILE_NAME), r#"{"accent": "plum"}"#)
            .map_err(|e| Error::io("write", dir.path(), e))?;
        assert_eq!(Settings::load(dir.path())?.glass_opacity, GLASS_DEFAULT);
        Ok(())
    }

    #[test]
    fn a_search_is_kept_once_and_can_be_renamed() -> Result<()> {
        let mut settings = Settings::default();
        settings.keep_search("", " #work changed:week ");
        settings.keep_search("Bills", "invoice");
        settings.keep_search("  Work lately ", "#work changed:week");
        settings.keep_search("Nothing", "  ");
        let seen: Vec<_> = settings
            .searches
            .iter()
            .map(|search| (search.name.as_str(), search.words.as_str()))
            .collect();
        assert_eq!(
            seen,
            [("Work lately", "#work changed:week"), ("Bills", "invoice")]
        );
        settings.drop_search("invoice");
        assert!(settings.kept_search("invoice").is_none());
        let dir = tempfile::tempdir().map_err(|e| Error::io("create", Path::new(""), e))?;
        settings.save(dir.path())?;
        assert_eq!(Settings::load(dir.path())?.searches, settings.searches);
        Ok(())
    }

    #[test]
    fn the_hotkeys_start_as_the_plan_has_them() {
        let settings = Settings::default();
        let shown = |hotkey| settings.hotkey(hotkey).map(|shortcut| shortcut.glyphs());
        assert_eq!(shown(Hotkey::Capture).as_deref(), Some("⌃⌥Space"));
        assert_eq!(shown(Hotkey::Today).as_deref(), Some("⌃⌥T"));
        assert_eq!(shown(Hotkey::Todo).as_deref(), Some("⌃⌥A"));
        assert_eq!(shown(Hotkey::Link).as_deref(), Some("⌃⌥L"));
        assert!(settings.hotkey_is_default(Hotkey::Capture));
        assert!(settings.hotkey_is_default(Hotkey::Today));
        assert!(settings.hotkey_is_default(Hotkey::Todo));
        // The Todo view hides what is done until it is asked to show it.
        assert!(!settings.show_done_todos);
        // So does the list of the days, of those with nothing in them.
        assert!(!settings.show_empty_days);
        assert!(settings.todo_reminders);
        assert_eq!(settings.reminder_time(), (9, 0));
        let odd = Settings {
            todo_reminder_time: "dawn".into(),
            ..Settings::default()
        };
        assert_eq!(odd.reminder_time(), (9, 0));
    }

    #[test]
    fn a_hotkey_can_be_changed_turned_off_and_is_kept() -> Result<()> {
        let dir = temporary()?;
        let mut settings = Settings::default();
        let chosen = Shortcut::parse("ctrl+shift+n");
        settings.set_hotkey(Hotkey::Capture, chosen.as_ref());
        settings.set_hotkey(Hotkey::Today, None);
        assert_eq!(settings.capture_hotkey, "ctrl+shift+n");
        assert_eq!(settings.today_hotkey, "");
        assert!(!settings.hotkey_is_default(Hotkey::Capture));
        settings.save(dir.path())?;

        let loaded = Settings::load(dir.path())?;
        assert_eq!(loaded.hotkey(Hotkey::Capture), chosen);
        assert_eq!(loaded.hotkey(Hotkey::Today), None);
        Ok(())
    }

    #[test]
    fn a_hotkey_that_cannot_be_read_gives_the_default() -> Result<()> {
        let dir = temporary()?;
        fs::write(
            dir.path().join(FILE_NAME),
            r#"{"capture_hotkey": "cmd+q", "theme": "pro-dark"}"#,
        )
        .map_err(|e| Error::io("write", dir.path(), e))?;
        let settings = Settings::load(dir.path())?;
        assert_eq!(settings.capture_hotkey, "cmd+q");
        assert_eq!(
            settings.hotkey(Hotkey::Capture),
            Shortcut::parse(CAPTURE_HOTKEY_DEFAULT)
        );
        // A file from before the setting existed takes the default.
        assert_eq!(settings.today_hotkey, TODAY_HOTKEY_DEFAULT);
        Ok(())
    }

    #[test]
    fn one_shortcut_cannot_do_both_things() {
        let settings = Settings::default();
        let capture = settings.hotkey(Hotkey::Capture);
        let today = settings.hotkey(Hotkey::Today);
        let taken = |hotkey, shortcut: &Option<Shortcut>| {
            shortcut
                .as_ref()
                .and_then(|shortcut| settings.hotkey_taken_by(hotkey, shortcut))
        };
        assert_eq!(taken(Hotkey::Today, &capture), Some(Hotkey::Capture));
        assert_eq!(taken(Hotkey::Capture, &today), Some(Hotkey::Today));
        // Choosing the shortcut a hotkey already has is not a clash.
        assert_eq!(taken(Hotkey::Capture, &capture), None);
    }

    #[test]
    fn a_development_build_has_a_data_folder_of_its_own() {
        let home = Path::new("/Users/someone");
        assert_ne!(dev_data_dir(home), data_dir(home));
        assert_ne!(dev_cache_dir(home), cache_dir(home));
        assert!(dev_data_dir(home).starts_with("/Users/someone/Library/Application Support"));
        assert_eq!(
            cache_dir(home),
            PathBuf::from("/Users/someone/Library/Caches/Russ.MD")
        );
    }

    #[test]
    fn the_theme_follows_macos_or_stays_fixed() {
        let themes = Themes::bundled();
        let mut settings = Settings::default();
        let in_use =
            |settings: &Settings, system| settings.theme_in_use(&themes, system).id.clone();
        assert_eq!(in_use(&settings, Appearance::Light), "pro-light");
        assert_eq!(in_use(&settings, Appearance::Dark), "pro-dark");

        settings.follow_system = false;
        settings.set_theme(ThemeSlot::Fixed, "pro-dark");
        assert_eq!(in_use(&settings, Appearance::Light), "pro-dark");
        assert_eq!(in_use(&settings, Appearance::Dark), "pro-dark");

        settings.follow_system = true;
        settings.set_theme(ThemeSlot::Light, "pro-dark");
        assert_eq!(in_use(&settings, Appearance::Light), "pro-dark");

        // A bundled theme is chosen the same way, for either slot.
        settings.set_theme(ThemeSlot::Light, "solarized-light");
        settings.set_theme(ThemeSlot::Dark, "tokyo-night");
        assert_eq!(in_use(&settings, Appearance::Light), "solarized-light");
        assert_eq!(in_use(&settings, Appearance::Dark), "tokyo-night");
    }

    #[test]
    fn retired_paper_settings_migrate_on_load() -> Result<()> {
        let dir = temporary()?;
        fs::write(
            file(dir.path()),
            r#"{
            "theme": "paper-dark",
            "light_theme": "paper-light",
            "dark_theme": "nord",
            "terminal_theme": "paper-light",
            "accent_choice": "forest"
        }"#,
        )
        .map_err(|e| Error::io("write", dir.path(), e))?;
        let settings = Settings::load(dir.path())?;
        assert_eq!(settings.theme, "pro-dark");
        assert_eq!(settings.light_theme, "pro-light");
        assert_eq!(settings.dark_theme, "nord");
        assert_eq!(settings.terminal_theme, "pro-light");
        assert_eq!(settings.accent, Some(Accent::Forest));
        Ok(())
    }

    #[test]
    fn the_terminal_is_dark_unless_told_otherwise() {
        let themes = Themes::bundled();
        let mut settings = Settings::default();
        let in_use = |settings: &Settings| {
            let theme = settings.terminal_theme_in_use(&themes, Appearance::Light);
            theme.id.clone()
        };
        assert_eq!(in_use(&settings), "pro-dark");
        settings.set_theme(ThemeSlot::Terminal, "solarized-light");
        assert_eq!(in_use(&settings), "solarized-light");
        settings.set_theme(ThemeSlot::Terminal, "one-that-has-gone");
        assert_eq!(in_use(&settings), "pro-dark");
        settings.terminal_follows_app = true;
        assert_eq!(in_use(&settings), "pro-light");
    }

    #[test]
    fn an_export_is_in_pro_light_unless_asked_to_follow_the_theme() {
        let themes = Themes::bundled();
        let dark = themes.fallback(Appearance::Dark);
        let mut settings = Settings::default();
        assert!(!settings.export_in_current_theme);
        assert_eq!(settings.export_theme(&themes, dark).id, "pro-light");
        settings.export_in_current_theme = true;
        assert_eq!(settings.export_theme(&themes, dark).id, "pro-dark");
    }

    #[test]
    fn a_theme_the_app_does_not_have_falls_back_without_changing_the_setting() {
        let themes = Themes::bundled();
        let mut settings = Settings {
            follow_system: true,
            dark_theme: "a-theme-whose-file-has-gone".into(),
            ..Settings::default()
        };
        assert_eq!(
            settings.theme_in_use(&themes, Appearance::Dark).id,
            "pro-dark"
        );
        assert_eq!(settings.dark_theme, "a-theme-whose-file-has-gone");

        // An older file said "system" where a theme id now goes.
        settings.follow_system = false;
        settings.theme = "system".into();
        assert_eq!(
            settings.theme_in_use(&themes, Appearance::Dark).id,
            "pro-dark"
        );
        assert_eq!(
            settings.theme_in_use(&themes, Appearance::Light).id,
            "pro-light"
        );
    }

    #[test]
    fn ai_access_is_off_until_it_is_turned_on() -> Result<()> {
        let settings = Settings::default();
        assert!(!settings.ai_access);
        assert_eq!(settings.ai_access_level, AccessLevel::Add);
        assert!(settings.ai_private_folders.is_empty());
        assert_eq!(settings.ai_folder(), "AI");

        // A file from before milestone 7 has none of these keys.
        let dir =
            tempfile::tempdir().map_err(|error| Error::io("create", Path::new("tmp"), error))?;
        std::fs::write(file(dir.path()), "{\"notes_folder\": \"/tmp/notes\"}\n")
            .map_err(|error| Error::io("write", dir.path(), error))?;
        let loaded = Settings::load(dir.path())?;
        assert!(!loaded.ai_access);
        assert_eq!(loaded.ai_access_level, AccessLevel::Add);
        Ok(())
    }

    #[test]
    fn the_ai_settings_survive_a_save() -> Result<()> {
        let dir =
            tempfile::tempdir().map_err(|error| Error::io("create", Path::new("tmp"), error))?;
        let mut settings = Settings {
            ai_access: true,
            ai_access_level: AccessLevel::Full,
            ai_folder: "Assistant".to_owned(),
            ..Settings::default()
        };
        settings.set_private(Path::new("Journal"), true);
        settings.save(dir.path())?;
        let text = std::fs::read_to_string(file(dir.path()))
            .map_err(|error| Error::io("read", dir.path(), error))?;
        assert!(text.contains("\"ai_access_level\": \"full\""), "{text}");
        assert_eq!(Settings::load(dir.path())?, settings);
        Ok(())
    }

    #[test]
    fn a_level_the_app_does_not_know_fails_the_whole_file() -> Result<()> {
        // The server takes a file it cannot read as access being off.
        let dir =
            tempfile::tempdir().map_err(|error| Error::io("create", Path::new("tmp"), error))?;
        std::fs::write(
            file(dir.path()),
            "{\"ai_access\": true, \"ai_access_level\": \"everything\"}\n",
        )
        .map_err(|error| Error::io("write", dir.path(), error))?;
        assert!(Settings::load(dir.path()).is_err());
        Ok(())
    }

    #[test]
    fn the_assistants_folder_is_one_plain_name() {
        let mut settings = Settings::default();
        for (set, read) in [
            ("Assistant", "Assistant"),
            ("  Memory  ", "Memory"),
            ("", "AI"),
            ("   ", "AI"),
            (".hidden", "AI"),
            ("Work/AI", "AI"),
            ("../Elsewhere", "AI"),
            ("[AI] notes", "[AI] notes"),
        ] {
            settings.ai_folder = set.to_owned();
            assert_eq!(settings.ai_folder(), read, "{set:?}");
        }
    }

    #[test]
    fn a_private_folder_stays_private_when_it_is_renamed_or_moved() {
        let mut settings = Settings::default();
        settings.set_private(Path::new("Journal"), true);
        settings.set_private(Path::new("Work/Clients"), true);
        settings.set_private(Path::new("Workshop"), true);

        // Renamed where it is.
        assert!(settings.folder_moved(Path::new("Journal"), Path::new("Diary")));
        // A folder above a private one is moved: the private one goes with it, and a
        // folder whose name only starts the same way is left alone.
        assert!(settings.folder_moved(Path::new("Work"), Path::new("Archive/Work")));
        assert_eq!(
            settings.ai_private_folders,
            ["Archive/Work/Clients", "Diary", "Workshop"].map(PathBuf::from)
        );
        assert!(settings.is_private(Path::new("Archive/Work/Clients/Acme")));
        assert!(!settings.is_private(Path::new("Work/Clients")));

        // Moved into a folder that is private already: one entry covers both.
        assert!(settings.folder_moved(Path::new("Workshop"), Path::new("Diary/Workshop")));
        assert_eq!(
            settings.ai_private_folders,
            ["Archive/Work/Clients", "Diary"].map(PathBuf::from)
        );
        assert!(settings.is_private(Path::new("Diary/Workshop")));

        // A folder with nothing private in it changes nothing.
        assert!(!settings.folder_moved(Path::new("Reading"), Path::new("Books")));
        assert!(!settings.folder_moved(Path::new("Diary"), Path::new("Diary")));
    }

    #[test]
    fn private_folders_are_kept_in_order_and_without_repeats() {
        let mut settings = Settings::default();
        settings.set_private(Path::new("Work/Clients"), true);
        settings.set_private(Path::new("Journal"), true);
        settings.set_private(Path::new("Journal"), true);
        assert_eq!(
            settings.ai_private_folders,
            [PathBuf::from("Journal"), PathBuf::from("Work/Clients")]
        );
        assert!(settings.is_private(Path::new("Journal/2026")));
        assert!(!settings.is_private(Path::new("Journal club")));
        assert!(!settings.is_private(Path::new("Work")));

        // A folder inside a private one adds nothing, and one that holds a private
        // folder takes its place.
        settings.set_private(Path::new("Journal/2026"), true);
        settings.set_private(Path::new("Work"), true);
        assert_eq!(
            settings.ai_private_folders,
            [PathBuf::from("Journal"), PathBuf::from("Work")]
        );

        settings.set_private(Path::new("Journal"), false);
        settings.set_private(Path::new(""), true);
        assert_eq!(settings.ai_private_folders, [PathBuf::from("Work")]);
    }

    #[test]
    fn a_note_starts_in_the_design_s_type() {
        let settings = Settings::default();
        assert_eq!(settings.note_font(), NoteFont::System);
        assert_eq!(settings.text_size(), 16);
        assert_eq!(settings.text_scale(), 1.);
        assert_eq!(settings.line_width(), 640);
        assert!(!settings.editor_full_width);
    }

    #[test]
    fn the_type_settings_stay_within_their_ranges() -> Result<()> {
        let mut settings = Settings::default();
        settings.set_text_size(40);
        assert_eq!(settings.text_size(), TEXT_SIZE_MAX);
        settings.set_text_size(2);
        assert_eq!(settings.text_size(), TEXT_SIZE_MIN);
        settings.set_line_width(2000);
        assert_eq!(settings.line_width(), LINE_WIDTH_MAX);
        settings.set_line_width(10);
        assert_eq!(settings.line_width(), LINE_WIDTH_MIN);
        settings.set_text_size(20);
        assert_eq!(settings.text_scale(), 1.25);

        // A hand-edited file may hold anything: it is read into the range and the font
        // falls back, and the file itself is left as it is.
        let dir = temporary()?;
        fs::write(
            dir.path().join(FILE_NAME),
            r#"{"editor_font": "comic", "editor_text_size": 200, "editor_line_width": 1, "links_card_width": 9000}"#,
        )
        .map_err(|error| Error::io("write", dir.path(), error))?;
        let loaded = Settings::load(dir.path())?;
        assert_eq!(loaded.note_font(), NoteFont::System);
        assert_eq!(loaded.editor_font, "comic");
        assert_eq!(loaded.text_size(), TEXT_SIZE_MAX);
        assert_eq!(loaded.line_width(), LINE_WIDTH_MIN);
        assert_eq!(loaded.link_card(), LINK_CARD_MAX);
        Ok(())
    }

    #[test]
    fn source_defaults_and_choices_are_independent()
    -> std::result::Result<(), Box<dyn std::error::Error>> {
        let mut old: Settings = serde_json::from_str(r#"{"editor_full_width":true}"#)?;
        assert_eq!(old.source, SourceSettings::default());
        old.source = SourceSettings {
            menlo: true,
            size: 16,
            line_numbers: false,
            status: false,
            dark: Some(true),
        };
        let dir = temporary()?;
        old.save(dir.path())?;
        let loaded = Settings::load(dir.path())?;
        assert_eq!(loaded.source, old.source);
        assert!(loaded.editor_full_width);
        Ok(())
    }
    #[test]
    fn the_type_settings_survive_a_save() -> Result<()> {
        let dir = temporary()?;
        let mut settings = Settings::default();
        settings.set_note_font(NoteFont::Serif);
        settings.set_text_size(18);
        settings.set_line_width(720);
        settings.editor_full_width = true;
        settings.reopen_last_note = true;
        settings.save(dir.path())?;
        let loaded = Settings::load(dir.path())?;
        assert_eq!(loaded.note_font(), NoteFont::Serif);
        assert_eq!(loaded.text_size(), 18);
        assert_eq!(loaded.line_width(), 720);
        assert!(loaded.editor_full_width);
        assert!(loaded.reopen_last_note);
        for font in NoteFont::ALL {
            assert_eq!(NoteFont::from_id(font.id()), Some(font));
        }
        Ok(())
    }

    #[test]
    fn the_editor_style_is_source_until_inline_is_chosen() -> Result<()> {
        let dir = temporary()?;
        assert_eq!(Settings::default().editor_style(), EditorStyle::Source);
        // A settings file from before the style could be chosen.
        let write = |contents: &str| {
            fs::write(dir.path().join(FILE_NAME), contents)
                .map_err(|error| Error::io("write", dir.path(), error))
        };
        write(r#"{"spell_check": false}"#)?;
        assert_eq!(
            Settings::load(dir.path())?.editor_style(),
            EditorStyle::Source
        );
        let mut settings = Settings::default();
        settings.set_editor_style(EditorStyle::Inline);
        settings.save(dir.path())?;
        assert_eq!(
            Settings::load(dir.path())?.editor_style(),
            EditorStyle::Inline
        );
        // A style nobody has heard of is the source editor, and is not written over.
        write(r#"{"editor_style": "wysiwyg"}"#)?;
        let loaded = Settings::load(dir.path())?;
        assert_eq!(loaded.editor_style(), EditorStyle::Source);
        assert_eq!(loaded.editor_style, "wysiwyg");
        for style in EditorStyle::ALL {
            assert_eq!(EditorStyle::from_id(style.id()), Some(style));
        }
        Ok(())
    }

    #[test]
    fn updates_are_looked_for_until_that_is_turned_off() -> Result<()> {
        let dir = temporary()?;
        assert!(Settings::default().check_for_updates);
        // A file from before the setting existed looks for updates too.
        fs::write(file(dir.path()), r#"{"theme": "pro-dark"}"#)
            .map_err(|source| Error::io("write", dir.path(), source))?;
        assert!(Settings::load(dir.path())?.check_for_updates);
        let settings = Settings {
            check_for_updates: false,
            ..Settings::default()
        };
        settings.save(dir.path())?;
        assert!(!Settings::load(dir.path())?.check_for_updates);
        Ok(())
    }

    #[test]
    fn files_are_searched_until_that_is_turned_off() -> Result<()> {
        let dir = temporary()?;
        assert!(Settings::load(dir.path())?.search_files);
        Settings {
            search_files: false,
            ..Settings::default()
        }
        .save(dir.path())?;
        assert!(!Settings::load(dir.path())?.search_files);
        Ok(())
    }

    #[test]
    fn the_app_opens_on_today_s_note_until_asked_otherwise() {
        assert!(!Settings::default().reopen_last_note);
    }

    #[test]
    fn the_daily_folder_is_one_plain_name() {
        let mut settings = Settings::default();
        assert_eq!(settings.daily_folder(), "Daily");
        for (set, read) in [
            ("Journal", "Journal"),
            ("  Journal  ", "Journal"),
            ("", "Daily"),
            ("   ", "Daily"),
            (".hidden", "Daily"),
            ("../outside", "Daily"),
            ("Journal/Days", "Daily"),
            ("/tmp", "Daily"),
            // Named before a wiki link's marks were refused: still the folder it names.
            ("Days #1", "Days #1"),
        ] {
            settings.daily_folder = set.to_owned();
            assert_eq!(settings.daily_folder(), read, "{set:?}");
        }
    }

    #[test]
    fn the_links_folder_and_the_days_are_never_the_same() {
        let mut settings = Settings::default();
        assert_eq!(settings.links_folder(), "Links");
        assert_eq!(settings.set_links_folder("Bookmarks"), Ok(true));
        assert_eq!(settings.set_links_folder(" Bookmarks "), Ok(false));
        for refused in ["", "a/b", ".hidden", "inbox", "assets", "AI", "daily"] {
            assert!(settings.set_links_folder(refused).is_err(), "{refused:?}");
        }
        assert!(settings.set_daily_folder("bookmarks").is_err());
        assert_eq!(settings.places().links, "Bookmarks");
        settings.links_folder = "Daily".into();
        assert_eq!(settings.links_folder(), "Links");
        settings.links_folder = "a/b".into();
        assert_eq!(settings.links_folder(), "Links");
    }

    #[test]
    fn collections_are_along_the_top_until_settings_says_otherwise() {
        let mut settings = Settings::default();
        assert_eq!(settings.collections(), Collections::Top);
        settings.links_collections = Collections::Sidebar.id().into();
        assert_eq!(settings.collections(), Collections::Sidebar);
        settings.links_collections = "somewhere new".into();
        assert_eq!(settings.collections(), Collections::Top);
    }

    /// The names of the templates of the notes in `root`, with a star after a ready-made one.
    fn template_names(settings: &Settings, library: &Library) -> Vec<String> {
        settings
            .templates(library)
            .into_iter()
            .map(|had| had.name + if had.ready { "*" } else { "" })
            .collect()
    }

    #[test]
    fn a_ready_made_template_that_was_changed_or_removed_does_not_come_back() -> Result<()> {
        let dir = temporary()?;
        let root = dir.path();
        let read = |settings: &Settings| crate::library::scan(root, settings.places());
        let wrote = |done: std::io::Result<()>| done.map_err(|e| Error::io("write", root, e));
        let mut settings = Settings::default();
        let library = read(&settings)?;
        assert_eq!(
            template_names(&settings, &library),
            ["Book notes*", "Meeting*", "Project*", "Weekly review*"]
        );
        assert!(settings.ready_made_missing(&library).is_empty());
        assert!(!settings.keep_own_templates(&library));

        // One is removed, and one is the user's own by now.
        settings.remove_ready_made(root, Path::new("Templates/Project.md"));
        wrote(std::fs::create_dir(root.join("Templates")))?;
        wrote(std::fs::write(
            root.join("Templates/meeting.md"),
            "# Mine\n",
        ))?;
        let library = read(&settings)?;
        assert!(settings.keep_own_templates(&library));
        assert!(!settings.keep_own_templates(&library));
        assert_eq!(
            template_names(&settings, &library),
            ["Book notes*", "meeting", "Weekly review*"]
        );
        assert_eq!(settings.ready_made_missing(&library), ["Project"]);

        // Deleted by whatever program, it is gone, and the other notes folder has them all.
        wrote(std::fs::remove_file(root.join("Templates/meeting.md")))?;
        let library = read(&settings)?;
        assert_eq!(
            template_names(&settings, &library),
            ["Book notes*", "Weekly review*"]
        );
        let other = Library {
            root: "/other".into(),
            ..Library::default()
        };
        assert_eq!(settings.templates(&other).len(), template::STARTERS.len());

        // It is kept in the file, and they are put back only when that is asked for.
        settings.save(&root.join("data"))?;
        let mut settings = Settings::load(&root.join("data"))?;
        assert_eq!(
            settings.ready_made_missing(&library),
            ["Meeting", "Project"]
        );
        wrote(std::fs::write(
            root.join("Templates/Project.md"),
            "# Mine\n",
        ))?;
        let library = read(&settings)?;
        settings.put_back_ready_made(&library);
        assert_eq!(
            template_names(&settings, &library),
            ["Book notes*", "Meeting*", "Project", "Weekly review*"]
        );
        wrote(std::fs::remove_file(root.join("Templates/Project.md")))?;
        let library = read(&settings)?;
        assert_eq!(settings.ready_made_missing(&library), ["Project"]);
        Ok(())
    }

    #[test]
    fn the_days_can_begin_from_a_ready_made_template_until_it_goes() {
        let root = Path::new("/notes");
        let meeting = Path::new("Templates/Meeting.md");
        let mut settings = Settings {
            daily_template: Some("Meeting.md".into()),
            ..Settings::default()
        };
        assert_eq!(
            settings.days(root).ready,
            settings.ready_made_at(root, meeting)
        );
        assert!(settings.days(root).ready.is_some());
        assert_eq!(
            settings.ready_made_at(root, Path::new("Work/Meeting.md")),
            None
        );

        // Renamed, it is the user's, and the days follow it.
        let to = Path::new("Templates/Team meeting.md");
        assert!(settings.template_moved(root, meeting, to));
        assert_eq!(settings.daily_template, Some("Team meeting.md".into()));
        assert_eq!(settings.ready_made_at(root, meeting), None);
        assert_eq!(settings.days(root).ready, None);
        // Out of the folder it is no template, and another note is not one at all.
        assert!(settings.template_moved(root, to, Path::new("Work/Team meeting.md")));
        assert_eq!(settings.daily_template, None);
        assert!(!settings.template_moved(root, Path::new("A.md"), Path::new("B.md")));
        // It goes with a folder that it is in.
        settings.daily_template = Some("Days/Plain.md".into());
        assert!(settings.template_moved(
            root,
            Path::new("Templates/Days"),
            Path::new("Templates/Mine")
        ));
        assert_eq!(settings.daily_template, Some("Mine/Plain.md".into()));
    }

    #[test]
    fn templates_have_a_folder_of_their_own_and_the_days_may_begin_from_one() {
        let mut settings = Settings::default();
        assert_eq!(settings.templates_folder(), "Templates");
        assert_eq!(settings.days(Path::new("")), "Daily".into());
        settings.daily_template = Some("Day.md".into());
        assert_eq!(settings.set_templates_folder("Stationery"), Ok(true));
        assert_eq!(
            settings.daily_template().as_deref(),
            Some(Path::new("Stationery/Day.md"))
        );
        for refused in ["", "a/b", "Inbox", "assets", "daily", "LINKS"] {
            assert!(
                settings.set_templates_folder(refused).is_err(),
                "{refused:?}"
            );
        }
        assert!(settings.set_daily_folder("stationery").is_err());
        assert!(settings.set_links_folder("stationery").is_err());
        // Two in the file with one name: the days and the links have it.
        settings.templates_folder = "Links".into();
        assert_eq!(settings.templates_folder(), "Templates");
    }

    #[test]
    fn naming_the_daily_folder_refuses_what_cannot_be_one() {
        let mut settings = Settings::default();
        assert_eq!(settings.set_daily_folder("Journal"), Ok(true));
        assert_eq!(settings.daily_folder(), "Journal");
        // The same name again changes nothing.
        assert_eq!(settings.set_daily_folder(" Journal "), Ok(false));
        for refused in [
            "", "  ", ".days", "a/b", "../up", "a:b", "Days #1", "a|b", "[days]",
        ] {
            assert!(settings.set_daily_folder(refused).is_err(), "{refused:?}");
        }
        // The folders kept for something else, however they are capitalised.
        for taken in ["Inbox", "inbox", "assets", "Assets", "AI", "ai"] {
            assert!(settings.set_daily_folder(taken).is_err(), "{taken:?}");
        }
        settings.ai_folder = "Assistant".to_owned();
        assert!(settings.set_daily_folder("assistant").is_err());
        assert_eq!(settings.set_daily_folder("AI"), Ok(true));
        // A refusal leaves the name as it was.
        assert!(settings.set_daily_folder("Inbox").is_err());
        assert_eq!(settings.daily_folder(), "AI");
    }
}

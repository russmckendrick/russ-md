//! Settings (the plan, sections 3.12 and 3.30; the design document, section 7.24): the
//! panes of the app's own window, and in each of them the same settings under the same
//! names. They are the app's, so what is changed here is changed there too.
//!
//! A pane is made afresh from the settings whenever it is drawn or a key is pressed: a
//! [`Row`] says what it is, what it has now, and what choosing something else does.

use std::path::{Path, PathBuf};

use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Position;
use russmd_core::access::AccessLevel;
use russmd_core::activity;
use russmd_core::clients::{SERVER_PROGRAM, State};
use russmd_core::connecting::{Client, Pending};
use russmd_core::dates::{self, Date};
use russmd_core::filing::stem_of;
use russmd_core::importing::Kind;
use russmd_core::library::Folder;
use russmd_core::preferences::{self, note_name, note_path, sentence};
use russmd_core::settings::{
    Collections, GLASS_DEFAULT, GLASS_MAX, GLASS_MIN, GLASS_STEP, Hotkey, KeptFor,
    LINE_WIDTH_DEFAULT, LINE_WIDTH_MAX, LINE_WIDTH_MIN, LINE_WIDTH_STEP, NoteFont,
    QuickEntryDestination, Settings, SidebarRow, SourceSettings, TEXT_SIZE_DEFAULT, TEXT_SIZE_MAX,
    TEXT_SIZE_MIN, ThemeSlot,
};
use russmd_core::shortcut::Shortcut;
use russmd_core::theme::{Accent, Appearance, Highlight};
use russmd_core::update::{Install, UPGRADE_COMMAND};
use russmd_core::{APP_NAME, address, assistant, daily, due, lang, locations, template, vault};

use super::commands::Command;
use super::filing::Wanted;
use super::form::{Named, Tint};
use super::mouse::{Spot, TURN};
use super::picking::{Choice, For, Offer, Picker};
use super::{App, Ask, Column, Input};
use crate::notes::{Facts, Job, Setting, file_typed};

/// How many changes of a day are listed until the rest are asked for.
const LISTED: usize = 12;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pane {
    #[default]
    General,
    Appearance,
    Editor,
    Shortcuts,
    QuickAdd,
    Todos,
    Links,
    Templates,
    NotesFolder,
    Terminal,
    AiAccess,
}

impl Pane {
    /// Every one, in the order of the app's window.
    pub const ALL: [Pane; 11] = [
        Pane::General,
        Pane::Appearance,
        Pane::Editor,
        Pane::Shortcuts,
        Pane::QuickAdd,
        Pane::Todos,
        Pane::Links,
        Pane::Templates,
        Pane::NotesFolder,
        Pane::Terminal,
        Pane::AiAccess,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Pane::General => lang::settings::general(),
            Pane::Appearance => lang::settings::appearance(),
            Pane::Editor => lang::settings::editor(),
            Pane::Shortcuts => lang::settings::shortcuts(),
            Pane::QuickAdd => lang::settings::quick_add(),
            Pane::Todos => lang::settings::todos(),
            Pane::Links => lang::common::links_label(),
            Pane::Templates => lang::settings::templates(),
            Pane::NotesFolder => lang::common::notes_folder(),
            Pane::Terminal => lang::settings::terminal(),
            Pane::AiAccess => lang::settings::ai_access(),
        }
    }
}

/// Something that is typed in its row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Words {
    /// The names of the folders that the app has a use for.
    Daily,
    Links,
    Templates,
    Assistant,
    /// The name of the template whose row is chosen.
    Template,
    Shortcut(Hotkey),
    /// The columns of the board, with commas between them.
    Columns,
    /// The path of a notes folder.
    Folder,
}

/// What is done from Settings, but for changing a setting.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// Have the chosen row be this one of the few that it can be.
    Nth(usize),
    Type(Words),
    /// Offer what can be done about a shortcut.
    Shortcut(Hotkey),
    ClearHistory,
    ShowThemes,
    Copy(String),
    /// Copy the bookmark that sends a page from a browser.
    Bookmark,
    /// Import the bookmarks that one exports.
    ImportLinks,
    NewTemplate,
    /// Offer what the new notes of can begin from this template, and have one of the folders
    /// do so, or not any more.
    UseFor(PathBuf),
    BeginFrom {
        folder: PathBuf,
        template: Option<PathBuf>,
    },
    /// Type another name for the template at this path, in its row.
    Rename(PathBuf),
    Duplicate(PathBuf),
    Trash(PathBuf),
    /// Offer a ready-made template no more, and offer all of them again.
    RemoveReady(PathBuf),
    PutBackReady,
    /// Make a template of the app's own daily note, for the daily notes.
    DailyTemplate,
    /// Read a note, which leaves Settings.
    Open(PathBuf),
    /// The same for the note for assistants, which may have to be made first.
    Instructions,
    /// Show a file or a folder in the Finder, by its whole path.
    Show(PathBuf),
    /// Offer where the notes folder can be, and have it be one of them.
    ChooseFolder,
    UseFolder(PathBuf),
    /// Work out what connecting an assistant's app would change, or disconnecting it.
    Propose(Client, bool),
    /// The same for one that starts another copy of the server.
    Mend(Client),
    /// Make that change, or put it away.
    Confirm,
    Cancel,
    /// List every change of the day.
    AllChanges,
}

/// What a row has at its right.
pub enum Has {
    Nothing,
    Switch(bool),
    /// Whether it is the one of its group that is chosen, which is marked before its name.
    Chosen(bool),
    /// One of a few.
    One {
        all: Vec<Named>,
        at: Option<usize>,
    },
    /// Something that is typed.
    Words(String),
    /// What `↩` does.
    Button(&'static str),
    /// Something that is only said.
    Said(String),
}

/// What choosing one of what a row can have, by its place among them, does to the settings.
type Changes = Box<dyn Fn(&mut Settings, usize)>;

enum Does {
    Nothing,
    /// Changes the settings: to the one of a few by its place, or 1 for on and 0 for off.
    Change(Changes),
    Act(Act),
}

pub struct Row {
    pub name: String,
    pub about: String,
    /// What is said of it is something wrong.
    pub warns: bool,
    /// How far in it is, for a folder inside another.
    pub depth: usize,
    pub has: Has,
    does: Does,
}

pub enum Line {
    /// The name of a group.
    Group(String),
    Said {
        text: String,
        warns: bool,
    },
    /// Text to be read exactly, such as a configuration.
    Exact(String),
    Row(Row),
}

/// What came of the last thing that was asked of an assistant's app.
pub struct Said {
    pub client: Client,
    pub text: String,
    pub trouble: bool,
}

/// Settings, while it is open.
#[derive(Default)]
pub struct Panes {
    pub pane: Pane,
    /// Whether the keyboard is in the pane, and not in the list of them.
    pub in_rows: bool,
    /// Which of its rows is chosen.
    pub at: usize,
    pub top: usize,
    /// It has been scrolled away from the row that is chosen.
    pub loose: bool,
    pub typing: Option<(Words, Input)>,
    /// Why what was typed cannot be.
    refused: Option<String>,
    /// The template whose row is to be chosen once the notes have been read again.
    template: Option<PathBuf>,
    pub facts: Option<Facts>,
    /// A change to an assistant's app that is on show and has not been made.
    pending: Option<Pending>,
    said: Option<Said>,
    /// The day whose changes are listed, and whether all of them are.
    day: Option<Date>,
    all: bool,
}

impl Panes {
    fn turn_to(&mut self, pane: Pane) {
        if self.pane == pane {
            return;
        }
        self.pane = pane;
        (self.at, self.top, self.loose) = (0, 0, false);
        (self.typing, self.refused) = (None, None);
        // What was worked out may not be so any more when the pane is come back to.
        (self.pending, self.said) = (None, None);
    }
}

// ----- Rows ----------------------------------------------------------------------------------

fn row(name: impl Into<String>, about: impl Into<String>, has: Has, does: Does) -> Row {
    Row {
        name: name.into(),
        about: about.into(),
        warns: false,
        depth: 0,
        has,
        does,
    }
}

impl Row {
    /// It says something, and there is nothing to choose or do.
    pub fn is_fixed(&self) -> bool {
        matches!(self.does, Does::Nothing)
    }
}

fn group(name: impl Into<String>) -> Line {
    Line::Group(name.into())
}

fn plain(name: impl Into<String>, about: impl Into<String>) -> Line {
    Line::Row(row(name, about, Has::Nothing, Does::Nothing))
}

/// Something that only the app can do, or only macOS for it.
fn in_the_app(name: impl Into<String>, about: impl Into<String>) -> Line {
    let has = Has::Said(lang::terminal::in_the_app().to_owned());
    Line::Row(row(name, about, has, Does::Nothing))
}

fn switch(
    name: impl Into<String>,
    about: impl Into<String>,
    on: bool,
    change: impl Fn(&mut Settings, bool) + 'static,
) -> Line {
    let change = Box::new(move |settings: &mut Settings, now| change(settings, now == 1));
    Line::Row(row(name, about, Has::Switch(on), Does::Change(change)))
}

fn one(
    name: impl Into<String>,
    about: impl Into<String>,
    all: Vec<Named>,
    at: Option<usize>,
    change: impl Fn(&mut Settings, usize) + 'static,
) -> Line {
    let has = Has::One { all, at };
    Line::Row(row(name, about, has, Does::Change(Box::new(change))))
}

/// The same for some things that have a name each, one of which it is now.
fn one_of<T: Copy + PartialEq + 'static>(
    name: impl Into<String>,
    about: impl Into<String>,
    all: &[T],
    now: T,
    label: impl Fn(T) -> String,
    change: impl Fn(&mut Settings, T) + 'static,
) -> Line {
    let named = all.iter().map(|thing| called(label(*thing))).collect();
    let at = all.iter().position(|thing| *thing == now);
    let all = all.to_vec();
    one(name, about, named, at, move |settings, nth| {
        if let Some(thing) = all.get(nth) {
            change(settings, *thing);
        }
    })
}

fn button(
    name: impl Into<String>,
    about: impl Into<String>,
    label: &'static str,
    act: Act,
) -> Line {
    Line::Row(row(name, about, Has::Button(label), Does::Act(act)))
}

fn called(name: impl Into<String>) -> Named {
    Named {
        name: name.into(),
        tint: None,
    }
}

fn said(text: impl Into<String>) -> Line {
    Line::Said {
        text: text.into(),
        warns: false,
    }
}

/// The usual colour, by what it is called here, and every other.
fn colours(usual: &'static str, tint: Option<Accent>) -> Vec<Named> {
    let usual = Named {
        name: usual.to_owned(),
        tint: Some(Tint::Icon(tint)),
    };
    let others = Accent::ALL.map(|accent| Named {
        name: accent.label().to_owned(),
        tint: Some(Tint::Icon(Some(accent))),
    });
    std::iter::once(usual).chain(others).collect()
}

/// Which of those a colour is, and which colour one of them is.
fn place_of(colour: Option<Accent>) -> Option<usize> {
    let of = |colour| Accent::ALL.iter().position(|accent| *accent == colour);
    colour.map_or(Some(0), |colour| of(colour).map(|at| at + 1))
}

fn colour_at(nth: usize) -> Option<Accent> {
    Accent::ALL.get(nth.checked_sub(1)?).copied()
}

/// The steps of a number, with the one that it is now if a file was written by hand. The
/// one that it has to begin with says so.
fn steps(
    name: &'static str,
    about: &'static str,
    (least, most, step): (u16, u16, u16),
    (now, usual): (u16, u16),
    label: fn(u16) -> String,
    change: fn(&mut Settings, u16),
) -> Line {
    let mut all: Vec<u16> = (least..=most).step_by(usize::from(step)).collect();
    if !all.contains(&now) {
        all.push(now);
        all.sort_unstable();
    }
    let label = move |value| {
        if value == usual {
            lang::terminal::the_default(label(value))
        } else {
            label(value)
        }
    };
    one_of(name, about, &all, now, label, change)
}

impl App {
    /// The rows and the words of the pane that is open.
    pub fn lines_of_pane(&self) -> Vec<Line> {
        let Some(panes) = &self.panes else {
            return Vec::new();
        };
        match panes.pane {
            Pane::General => self.general(panes),
            Pane::Appearance => self.appearance(panes),
            Pane::Editor => self.editor_pane(),
            Pane::Shortcuts => self.shortcuts(panes),
            Pane::QuickAdd => self.quick_add(),
            Pane::Todos => self.todos_pane(panes),
            Pane::Links => self.links_pane(panes),
            Pane::Templates => self.templates_pane(panes),
            Pane::NotesFolder => self.folder_pane(panes),
            Pane::Terminal => self.terminal_pane(panes),
            Pane::AiAccess => self.ai_pane(panes),
        }
    }

    pub fn rows_of_pane(&self) -> Vec<Row> {
        let lines = self.lines_of_pane().into_iter();
        lines
            .filter_map(|line| match line {
                Line::Row(row) => Some(row),
                _ => None,
            })
            .collect()
    }

    /// The name of a folder, which is typed. Why it cannot be is said in place of what it is.
    fn folder_name(&self, panes: &Panes, words: Words, now: &str, about: String) -> Line {
        self.typed_row(panes, words, lang::common::folder_name(), now, about)
    }

    /// A row whose words are typed, and what is said of it: why what was typed cannot be.
    fn typed_row(
        &self,
        panes: &Panes,
        words: Words,
        name: &'static str,
        now: &str,
        about: String,
    ) -> Line {
        let refused = panes.refused.as_ref();
        let refused = refused.filter(|_| panes.typing.as_ref().is_some_and(|on| on.0 == words));
        let has = Has::Words(now.to_owned());
        let about = refused.cloned().unwrap_or(about);
        let mut row = row(name, about, has, Does::Act(Act::Type(words)));
        row.warns = refused.is_some();
        Line::Row(row)
    }

    fn general(&self, panes: &Panes) -> Vec<Line> {
        let settings = &self.settings;
        let facts = panes.facts.as_ref();
        let today = daily::rel(settings.daily_folder(), self.today);
        let version = lang::settings::russ_md(env!("CARGO_PKG_VERSION"));
        let version = match facts.map(|facts| &facts.install) {
            Some(Install::Homebrew(_)) => button(
                version,
                lang::terminal::homebrew_installed_it(UPGRADE_COMMAND),
                lang::common::copy_command(),
                Act::Copy(UPGRADE_COMMAND.to_owned()),
            ),
            _ => in_the_app(version, lang::terminal::the_app_installs_a_new_release()),
        };
        let history = facts.map(|facts| facts.history);
        let space = preferences::history_takes(history);
        vec![
            group(lang::settings::when_russ_md_opens()),
            in_the_app(
                lang::settings::open_at_login(),
                lang::settings::starts_russ_md_when_you_log(),
            ),
            switch(
                lang::settings::reopen_the_last_note(),
                lang::settings::when_this_is_off_russ_md(),
                settings.reopen_last_note,
                |settings, on| settings.reopen_last_note = on,
            ),
            group(lang::common::daily_notes()),
            self.folder_name(
                panes,
                Words::Daily,
                settings.daily_folder(),
                lang::settings::daily_notes_are_read_from_this(note_path(&today)),
            ),
            group(lang::common::search()),
            switch(
                lang::settings::search_the_text_in_pdfs_and(),
                lang::settings::read_on_this_mac_nothing_is(),
                settings.search_files,
                |settings, on| settings.search_files = on,
            ),
            plain(
                lang::settings::files_read(),
                preferences::files_read(settings.search_files, facts.map(|facts| facts.files)),
            ),
            group(lang::common::history()),
            switch(
                lang::settings::keep_earlier_versions_of_notes(),
                lang::settings::copies_of_a_note_from_before(),
                settings.keep_history,
                |settings, on| settings.keep_history = on,
            ),
            one_of(
                lang::settings::keep_them_for(),
                lang::settings::after_a_week_the_last_of(),
                &KeptFor::ALL,
                settings.history_kept_for(),
                |kept| kept.label().to_owned(),
                |settings, kept| settings.history_for = kept.id().to_owned(),
            ),
            if history.is_some_and(|size| size > 0) {
                let clear = lang::settings::clear_history();
                button(
                    lang::settings::space_used(),
                    space,
                    clear,
                    Act::ClearHistory,
                )
            } else {
                plain(lang::settings::space_used(), space)
            },
            group(lang::settings::updates()),
            switch(
                lang::settings::check_for_updates_automatically(),
                lang::settings::looks_for_a_new_release_when(),
                settings.check_for_updates,
                |settings, on| settings.check_for_updates = on,
            ),
            version,
        ]
    }

    /// The themes there are, or the light or the dark ones alone, one of which is chosen.
    fn themes(
        panes: &Panes,
        name: &'static str,
        slot: ThemeSlot,
        now: &str,
        only: Option<Appearance>,
    ) -> Line {
        let themes = panes.facts.as_ref().map(|facts| &facts.themes);
        let listed = themes.into_iter().flat_map(|themes| themes.list());
        let listed = listed.filter(|theme| only.is_none_or(|only| theme.appearance == only));
        let (ids, names): (Vec<String>, Vec<Named>) = listed
            .map(|theme| (theme.id.clone(), called(theme.name.clone())))
            .unzip();
        let at = ids.iter().position(|id| id == now);
        one(name, String::new(), names, at, move |settings, nth| {
            if let Some(id) = ids.get(nth) {
                settings.set_theme(slot, id);
            }
        })
    }

    fn appearance(&self, panes: &Panes) -> Vec<Line> {
        let settings = &self.settings;
        let mut lines = vec![
            group(lang::settings::theme()),
            switch(
                lang::settings::follow_the_system(),
                lang::settings::use_one_theme_while_macos_is(),
                settings.follow_system,
                |settings, on| settings.follow_system = on,
            ),
        ];
        if settings.follow_system {
            lines.extend([
                App::themes(
                    panes,
                    lang::settings::when_macos_is_light(),
                    ThemeSlot::Light,
                    &settings.light_theme,
                    Some(Appearance::Light),
                ),
                App::themes(
                    panes,
                    lang::settings::when_macos_is_dark(),
                    ThemeSlot::Dark,
                    &settings.dark_theme,
                    Some(Appearance::Dark),
                ),
            ]);
        } else {
            let (name, now) = (lang::settings::theme(), &settings.theme);
            lines.push(App::themes(panes, name, ThemeSlot::Fixed, now, None));
        }
        lines.extend([
            group(lang::settings::your_own_themes()),
            button(
                lang::settings::themes_folder(),
                lang::terminal::a_theme_is_a_small_file(),
                lang::settings::open_folder(),
                Act::ShowThemes,
            ),
        ]);
        let problems = panes.facts.iter().flat_map(|facts| facts.themes.problems());
        lines.extend(problems.map(|problem| Line::Said {
            text: format!("{}: {}", problem.file, problem.reason),
            warns: true,
        }));
        lines.extend([
            group(lang::settings::accent()),
            one(
                lang::folders::colour(),
                lang::settings::the_first_is_the_themes_own(),
                colours(lang::settings::theme_default(), None),
                place_of(settings.accent),
                |settings, nth| settings.accent = colour_at(nth),
            ),
            group(lang::common::highlight()),
            one(
                lang::folders::colour(),
                lang::settings::words_marked_with_highlight(),
                Vec::from(Highlight::ALL.map(|highlight| Named {
                    name: highlight.label().to_owned(),
                    tint: Some(Tint::Pen(highlight)),
                })),
                Highlight::ALL
                    .iter()
                    .position(|highlight| *highlight == settings.highlight),
                |settings, nth| {
                    if let Some(highlight) = Highlight::ALL.get(nth) {
                        settings.highlight = *highlight;
                    }
                },
            ),
            group(lang::settings::sidebar_icons()),
        ]);
        lines.extend(SidebarRow::ALL.map(|row| {
            one(
                row.label(),
                String::new(),
                colours(lang::common::default(), row.usual_colour()),
                place_of(settings.sidebar_choice(row)),
                move |settings, nth| settings.set_sidebar_colour(row, colour_at(nth)),
            )
        }));
        lines.extend([
            said(lang::settings::the_first_is_the_usual_colour()),
            group(lang::common::window()),
            steps(
                lang::settings::glass(),
                lang::settings::hundred_is_a_solid_window(),
                (GLASS_MIN.into(), GLASS_MAX.into(), GLASS_STEP.into()),
                (settings.glass_opacity.into(), GLASS_DEFAULT.into()),
                |percent| format!("{percent}%"),
                |settings, percent| settings.set_glass(u8::try_from(percent).unwrap_or(GLASS_MAX)),
            ),
            group(lang::settings::exports()),
            switch(
                lang::settings::export_in_the_current_theme(),
                lang::settings::when_this_is_off_a_web(),
                settings.export_in_current_theme,
                |settings, on| settings.export_in_current_theme = on,
            ),
        ]);
        lines
    }

    fn editor_pane(&self) -> Vec<Line> {
        let settings = &self.settings;
        let source = settings.source;
        let points = |size: u16| lang::settings::points(size);
        let of_source = |change: fn(&mut SourceSettings, bool)| {
            move |settings: &mut Settings, on| change(&mut settings.source, on)
        };
        let mut lines = vec![
            group(lang::settings::text()),
            one_of(
                lang::settings::font(),
                lang::settings::for_inline_and_read_headings_use(),
                &NoteFont::ALL,
                settings.note_font(),
                |font| font.label().to_owned(),
                Settings::set_note_font,
            ),
            steps(
                lang::settings::size(),
                lang::settings::of_the_body_in_the_read(),
                (TEXT_SIZE_MIN.into(), TEXT_SIZE_MAX.into(), 1),
                (settings.text_size().into(), TEXT_SIZE_DEFAULT.into()),
                points,
                |settings, size| {
                    settings.set_text_size(u8::try_from(size).unwrap_or(TEXT_SIZE_MAX));
                },
            ),
            switch(
                lang::settings::use_full_width(),
                lang::settings::fill_the_available_space_in_inline(),
                settings.editor_full_width,
                |settings, on| settings.editor_full_width = on,
            ),
        ];
        if !settings.editor_full_width {
            lines.push(steps(
                lang::settings::line_width(),
                lang::settings::the_widest_the_notes_column_grows(),
                (LINE_WIDTH_MIN, LINE_WIDTH_MAX, LINE_WIDTH_STEP),
                (settings.line_width(), LINE_WIDTH_DEFAULT),
                points,
                Settings::set_line_width,
            ));
        }
        lines.extend([
            group(lang::common::source()),
            one_of(
                lang::settings::font(),
                lang::settings::for_markdown_source_only(),
                &[false, true],
                source.menlo,
                |menlo| SourceSettings::font(menlo).to_owned(),
                |settings, menlo| settings.source.menlo = menlo,
            ),
            one_of(
                lang::settings::size(),
                lang::settings::in_points(),
                &SourceSettings::SIZES,
                source.size,
                |size| size.to_string(),
                |settings, size| settings.source.size = size,
            ),
            one_of(
                lang::settings::appearance(),
                lang::settings::use_the_window_theme_or_a(),
                &[None, Some(false), Some(true)],
                source.dark,
                |dark| {
                    match dark {
                        None => lang::common::window(),
                        Some(false) => lang::settings::light(),
                        Some(true) => lang::settings::dark(),
                    }
                    .to_owned()
                },
                |settings, dark| settings.source.dark = dark,
            ),
            switch(
                lang::settings::line_numbers(),
                lang::settings::count_each_wrapped_line_once(),
                source.line_numbers,
                of_source(|source, on| source.line_numbers = on),
            ),
            switch(
                lang::settings::cursor_position(),
                lang::settings::show_the_line_and_column_below(),
                source.status,
                of_source(|source, on| source.status = on),
            ),
            group(lang::settings::writing()),
            switch(
                lang::settings::typewriter_scrolling(),
                lang::settings::keep_the_line_you_are_writing(),
                settings.typewriter,
                |settings, on| settings.typewriter = on,
            ),
            switch(
                lang::settings::dim_other_paragraphs(),
                lang::settings::fade_all_but_the_paragraph_you(),
                settings.dim_paragraphs,
                |settings, on| settings.dim_paragraphs = on,
            ),
            group(lang::settings::spelling_and_replacements()),
            switch(
                lang::settings::check_spelling_while_typing(),
                lang::settings::uses_the_macos_spelling_checker_and(),
                settings.spell_check,
                |settings, on| settings.spell_check = on,
            ),
            switch(
                lang::settings::use_your_text_replacements(),
                lang::settings::the_ones_in_system_settings_keyboard(),
                settings.text_replacements,
                |settings, on| settings.text_replacements = on,
            ),
        ]);
        lines
    }

    /// The keys of a shortcut as the menus of macOS have them, or that it is off.
    fn keys_of(&self, hotkey: Hotkey) -> String {
        let keys = self.settings.hotkey(hotkey);
        keys.map_or(lang::settings::off().to_owned(), |keys| keys.glyphs())
    }

    fn shortcuts(&self, panes: &Panes) -> Vec<Line> {
        let mut lines = vec![group(lang::settings::anywhere_on_this_mac())];
        lines.extend(Hotkey::ALL.map(|hotkey| {
            let is_typed = panes.typing.as_ref().map(|(words, _)| *words);
            let is_typed = is_typed == Some(Words::Shortcut(hotkey));
            let (about, warns) = match panes.refused.as_ref().filter(|_| is_typed) {
                Some(refused) => (refused.clone(), true),
                None if is_typed => (lang::terminal::type_it_as().to_owned(), false),
                None => (preferences::purpose(hotkey).to_owned(), false),
            };
            let mut row = row(
                hotkey.label(),
                about,
                Has::Words(self.keys_of(hotkey)),
                Does::Act(Act::Shortcut(hotkey)),
            );
            row.warns = warns;
            Line::Row(row)
        }));
        lines.extend([
            group(lang::settings::menu_bar()),
            switch(
                lang::settings::show_russ_md_in_the_menu(),
                lang::settings::a_click_opens_a_quick_entry(),
                self.settings.menu_bar_icon,
                |settings, on| settings.menu_bar_icon = on,
            ),
        ]);
        lines
    }

    fn quick_add(&self) -> Vec<Line> {
        vec![
            group(lang::settings::when_the_quick_entry_box_opens()),
            one_of(
                lang::settings::save_to(),
                lang::settings::where_the_box_saves_to_when(),
                &QuickEntryDestination::ALL,
                self.settings.quick_entry_destination(),
                |to| to.label().to_owned(),
                Settings::set_quick_entry_destination,
            ),
            switch(
                lang::common::open_in_russ_md_after_saving(),
                lang::settings::whether_the_box_starts_with_this(),
                self.settings.open_after_quick_entry,
                |settings, on| settings.open_after_quick_entry = on,
            ),
        ]
    }

    fn todos_pane(&self, panes: &Panes) -> Vec<Line> {
        let settings = &self.settings;
        let mut lines = vec![
            group(lang::settings::reminders()),
            switch(
                lang::settings::remind_me_of_todos_that_are(),
                lang::settings::in_a_notification_while_the_app(),
                settings.todo_reminders,
                |settings, on| settings.todo_reminders = on,
            ),
        ];
        if settings.todo_reminders {
            let (time, ahead) = (settings.reminder_time(), settings.todo_reminder_ahead);
            lines.extend([
                one_of(
                    lang::settings::the_days_todos_at_label(),
                    lang::settings::one_reminder_for_everything_due_that(),
                    &preferences::reminder_times(time),
                    time,
                    due::clock,
                    |settings, time| settings.todo_reminder_time = due::clock(time),
                ),
                one_of(
                    lang::settings::a_todo_with_a_time_label(),
                    lang::settings::has_a_reminder_of_its_own(),
                    &preferences::aheads(ahead),
                    ahead,
                    preferences::ahead_label,
                    |settings, minutes| settings.todo_reminder_ahead = minutes,
                ),
                in_the_app(
                    lang::settings::see_a_reminder(),
                    lang::settings::if_nothing_appears_look_in_system(),
                ),
            ]);
        }
        lines.extend([
            group(lang::settings::the_board()),
            self.typed_row(
                panes,
                Words::Columns,
                lang::settings::columns(),
                &settings.board_columns().written(),
                lang::settings::the_columns_between_to_do_and().to_owned(),
            ),
            group(lang::settings::what_to_write()),
            said(lang::settings::write_these_at_the_end_of()),
        ]);
        let words = preferences::todo_words();
        lines.extend(words.map(|(word, about)| {
            button(
                word,
                about,
                lang::common::copy(),
                Act::Copy(word.to_owned()),
            )
        }));
        lines
    }

    fn links_pane(&self, panes: &Panes) -> Vec<Line> {
        let settings = &self.settings;
        let library = self.found.as_ref().map(|found| &found.library);
        let count = library.map_or(0, |library| library.links.len());
        vec![
            group(lang::settings::on_the_links_page()),
            one_of(
                lang::common::collections(),
                match settings.collections() {
                    Collections::Top => lang::settings::above_the_links_the_sidebar_keeps(),
                    Collections::Sidebar => lang::settings::in_place_of_folders_while_links(),
                },
                &Collections::ALL,
                settings.collections(),
                |at| at.label().to_owned(),
                |settings, at| settings.links_collections = at.id().to_owned(),
            ),
            one_of(
                lang::settings::show_links_as(),
                lang::settings::the_two_buttons_at_the_top(),
                &[false, true],
                settings.links_as_list,
                |list| {
                    if list {
                        lang::common::list()
                    } else {
                        lang::common::cards()
                    }
                    .to_owned()
                },
                |settings, list| settings.links_as_list = list,
            ),
            group(lang::settings::saving_links()),
            switch(
                lang::settings::save_the_pages_text(),
                lang::settings::as_markdown_in_the_links_file(),
                settings.links_keep_text,
                |settings, on| settings.links_keep_text = on,
            ),
            button(
                lang::settings::from_a_browser(),
                format!(
                    "{}. {}",
                    lang::settings::a_bookmark_that_sends_the_page(),
                    lang::links::add_a_bookmark_in_your_browser()
                ),
                lang::links::copy_the_bookmark_label(),
                Act::Bookmark,
            ),
            button(
                lang::settings::from_another_app(),
                lang::settings::the_bookmarks_a_browser_or_raindrop().to_owned(),
                lang::common::import_links(),
                Act::ImportLinks,
            ),
            Line::Row(row(
                lang::settings::from_any_app(),
                lang::settings::opens_a_box_with_the_address(),
                Has::Said(self.keys_of(Hotkey::Link)),
                Does::Nothing,
            )),
            group(lang::settings::where_links_are_kept()),
            self.folder_name(
                panes,
                Words::Links,
                settings.links_folder(),
                preferences::links_kept(count),
            ),
        ]
    }

    fn templates_pane(&self, panes: &Panes) -> Vec<Line> {
        let settings = &self.settings;
        let folder = settings.templates_folder().to_owned();
        let library = self.found.as_ref().map(|found| &found.library);
        let templates = library.map_or(Vec::new(), |library| settings.templates(library));
        let missing = library.map_or(Vec::new(), |library| settings.ready_made_missing(library));
        let daily = settings.daily_template();
        let mut lines = vec![
            group(lang::settings::templates()),
            said(lang::terminal::one_is_opened_to_be_changed()),
        ];
        lines.extend(templates.iter().map(|had| {
            let ready = had.ready.then(|| lang::templates::ready_made().to_owned());
            let about = self.used_for(&had.rel).or(ready).unwrap_or_default();
            let open = Act::Open(had.rel.clone());
            button(&had.name, about, lang::common::edit_template(), open)
        }));
        lines.push(button(
            lang::common::new_template(),
            "",
            lang::settings::create(),
            Act::NewTemplate,
        ));
        lines.extend((!missing.is_empty()).then(|| {
            button(
                lang::templates::ready_made_templates(),
                preferences::templates_not_listed(&missing),
                lang::common::put_back(),
                Act::PutBackReady,
            )
        }));

        let own = lang::settings::the_apps_own(APP_NAME);
        let mut names = vec![called(own.clone())];
        names.extend(templates.iter().map(|had| called(had.name.clone())));
        let chosen = daily.as_ref().map(|daily| {
            let at = templates.iter().position(|had| had.rel == *daily);
            (daily, at.map(|at| at + 1))
        });
        let (at, about) = match chosen {
            None => (
                Some(0),
                lang::settings::the_date_then_a_todo_section().to_owned(),
            ),
            Some((_, Some(at))) => (
                Some(at),
                lang::settings::the_notes_you_have_stay_as().to_owned(),
            ),
            // One that has gone is still named, though it cannot be chosen again.
            Some((daily, None)) => {
                let within = daily.strip_prefix(&folder).unwrap_or(daily);
                names.push(called(note_name(within)));
                (
                    Some(names.len() - 1),
                    lang::settings::this_template_is_not_there_now(&own),
                )
            }
        };
        let within: Vec<Option<PathBuf>> = templates
            .iter()
            .map(|had| had.rel.strip_prefix(&folder).ok().map(Path::to_path_buf))
            .collect();
        lines.extend([
            group(lang::common::daily_notes()),
            one(
                lang::settings::new_daily_notes_start_as_label(),
                about,
                names,
                at,
                move |settings, nth| match nth.checked_sub(1) {
                    None => settings.daily_template = None,
                    Some(nth) => {
                        if let Some(within) = within.get(nth) {
                            settings.daily_template.clone_from(within);
                        }
                    }
                },
            ),
            button(
                lang::settings::new_template_from(&own),
                "",
                lang::settings::create(),
                Act::DailyTemplate,
            ),
            group(lang::settings::where_templates_are_kept()),
            self.folder_name(
                panes,
                Words::Templates,
                &folder,
                lang::settings::every_note_in_this_folder_is().to_owned(),
            ),
        ]);
        lines
    }

    fn folder_pane(&self, panes: &Panes) -> Vec<Line> {
        let facts = panes.facts.as_ref();
        let home = facts.map_or(Path::new(""), |facts| &facts.home);
        let shown = |path: &Path| {
            if home.as_os_str().is_empty() {
                path.display().to_string()
            } else {
                locations::display_path(path, home)
            }
        };
        let holds = self.found.as_ref().map_or_else(
            || lang::settings::counting().to_owned(),
            |found| {
                let folders = Folder::all(&found.library.folders).len();
                lang::common::notes_in_folders(
                    lang::settings::folders(folders),
                    lang::common::notes(found.library.notes.len()),
                )
            },
        );
        let choosing = panes.typing.as_ref().map(|(words, _)| *words) == Some(Words::Folder);
        let mut change = row(
            lang::common::notes_folder(),
            match panes.refused.as_ref().filter(|_| choosing) {
                Some(refused) => refused.clone(),
                None => lang::settings::changing_the_folder_never_moves_or().to_owned(),
            },
            if choosing {
                Has::Words(String::new())
            } else {
                Has::Button(lang::settings::change())
            },
            Does::Act(Act::ChooseFolder),
        );
        change.warns = choosing && panes.refused.is_some();
        let own = |name: &'static str, path: Option<&Path>| match path {
            Some(path) if path.exists() => {
                let show = Act::Show(path.to_path_buf());
                button(name, shown(path), lang::common::show_in_finder(), show)
            }
            Some(path) => plain(
                name,
                format!("{} · {}", shown(path), lang::settings::not_created_yet()),
            ),
            None => plain(name, ""),
        };
        vec![
            group(lang::settings::current_folder()),
            button(
                shown(&self.root),
                holds,
                lang::common::show_in_finder(),
                Act::Show(self.root.clone()),
            ),
            Line::Row(change),
            group(lang::settings::own_files(APP_NAME)),
            own(
                lang::common::settings_label(),
                facts.map(|facts| facts.data_dir.as_path()),
            ),
            own(
                lang::settings::cache(),
                facts.map(|facts| facts.caches.as_path()),
            ),
            said(lang::settings::nothing_of_s_is_stored_in(APP_NAME)),
        ]
    }

    fn terminal_pane(&self, panes: &Panes) -> Vec<Line> {
        let settings = &self.settings;
        let mut lines = vec![
            group(lang::settings::the_russmd_command()),
            in_the_app(
                lang::settings::use_your_notes_from_a_terminal(),
                lang::terminal::the_app_puts_the_command_in_place(),
            ),
            Line::Exact(lang::settings::russmd_your_notes_todos_and_links().to_owned()),
            group(lang::settings::columns()),
            switch(
                lang::settings::show_the_sidebar(),
                lang::settings::press_b_in_the_terminal_to(),
                settings.terminal_sidebar,
                |settings, on| settings.terminal_sidebar = on,
            ),
            switch(
                lang::settings::show_the_list(),
                lang::settings::press_v_to_show_or_hide(),
                settings.terminal_list,
                |settings, on| settings.terminal_list = on,
            ),
            group(lang::settings::theme()),
            switch(
                lang::settings::use_the_apps_theme(),
                lang::settings::when_this_is_off_the_terminal(),
                settings.terminal_follows_app,
                |settings, on| settings.terminal_follows_app = on,
            ),
        ];
        if !settings.terminal_follows_app {
            let (name, now) = (lang::settings::theme(), &settings.terminal_theme);
            lines.push(App::themes(panes, name, ThemeSlot::Terminal, now, None));
        }
        lines.push(said(lang::settings::this_is_for_what_russmd_opens()));
        lines
    }

    fn ai_pane(&self, panes: &Panes) -> Vec<Line> {
        let settings = &self.settings;
        let mut lines = vec![
            group(lang::settings::assistants()),
            switch(
                lang::settings::let_ai_assistants_use_your_notes(),
                lang::settings::off_until_you_turn_it_on(),
                settings.ai_access,
                |settings, on| settings.ai_access = on,
            ),
            said(lang::settings::anything_an_assistant_reads_from_your(
                APP_NAME,
            )),
            said(lang::settings::the_limits_below_are_for_what()),
            group(lang::settings::changes_made_by_assistants()),
        ];
        App::changes(panes, &mut lines);
        lines.push(group(lang::settings::what_an_assistant_can_do()));
        lines.extend(AccessLevel::ALL.map(|level| {
            Line::Row(row(
                level.label(),
                level.explanation(),
                Has::Chosen(settings.ai_access_level == level),
                Does::Change(Box::new(move |settings, _| {
                    settings.ai_access_level = level;
                })),
            ))
        }));
        lines.push(said(if settings.keep_history {
            lang::settings::no_level_lets_an_assistant_delete()
        } else {
            lang::settings::no_level_lets_an_assistant_delete_a_note_earlier_versions()
        }));

        lines.extend([
            group(lang::settings::private_folders()),
            said(lang::settings::an_assistant_never_lists_searches_or()),
        ]);
        let folders = self.found.as_ref().map_or(Vec::new(), |found| {
            preferences::folders_of(&found.library, settings.links_folder())
        });
        let folders = preferences::private_folders(&folders, settings);
        if folders.is_empty() {
            lines.push(said(lang::settings::there_are_no_folders_to_keep()));
        }
        lines.extend(folders.into_iter().map(|folder| {
            let (name, about) = (folder.name(), folder.about().unwrap_or_default());
            let on = folder.private || folder.covered;
            // One inside a private folder is private with it, and is changed there.
            let does = if folder.covered {
                Does::Nothing
            } else {
                let rel = folder.rel;
                Does::Change(Box::new(move |settings: &mut Settings, on| {
                    settings.set_private(&rel, on == 1);
                }))
            };
            let mut row = row(name, about, Has::Switch(on), does);
            row.depth = folder.depth;
            Line::Row(row)
        }));

        let note = note_path(&assistant::instructions_rel(settings.ai_folder()));
        let is_there = panes.facts.as_ref().is_some_and(|facts| facts.instructions);
        lines.extend([
            group(lang::settings::the_assistants_folder()),
            self.folder_name(
                panes,
                Words::Assistant,
                settings.ai_folder(),
                lang::settings::where_an_assistant_puts_a_note().to_owned(),
            ),
            button(
                lang::settings::instructions(),
                if is_there {
                    lang::settings::is_handed_to_every_assistant_when(note)
                } else {
                    lang::settings::is_not_there_yet_once_made(note)
                },
                if is_there {
                    lang::common::open()
                } else {
                    lang::settings::create()
                },
                Act::Instructions,
            ),
            group(lang::settings::connect()),
        ]);
        App::connecting(panes, &mut lines);
        lines
    }

    /// What assistants have changed: a day of it at a time, newest first.
    fn changes(panes: &Panes, lines: &mut Vec<Line>) {
        let changes = panes.facts.as_ref().map(|facts| &facts.changes);
        let Some(changes) = changes.filter(|changes| !changes.is_empty()) else {
            let none = lang::assistants::no_assistant_has_changed_anything_yet();
            lines.push(said(none));
            return;
        };
        let days: Vec<Date> = changes.keys().copied().collect();
        let day = panes.day.filter(|day| changes.contains_key(day));
        let Some(day) = day.or(days.last().copied()) else {
            return;
        };
        let of_day = &changes[&day];
        let names = days.iter().map(|day| called(dates::long_date(*day)));
        lines.push(Line::Row(row(
            lang::terminal::the_day(),
            lang::assistants::changes(of_day.len()),
            Has::One {
                all: names.collect(),
                at: days.iter().position(|one| *one == day),
            },
            // It changes no setting: see `take_nth`.
            Does::Nothing,
        )));
        let listed = if panes.all { of_day.len() } else { LISTED };
        lines.extend(of_day.iter().take(listed).map(|entry| {
            let mut what = format!(
                "{}  {} · {} {}",
                activity::time_label(entry.at),
                entry.assistant,
                entry.change.label(),
                note_name(&entry.note),
            );
            if let Some(from) = &entry.from {
                what = format!("{what} {}", lang::assistants::from(note_name(from)));
            }
            button(
                what,
                "",
                lang::common::open(),
                Act::Open(entry.note.clone()),
            )
        }));
        let more = of_day.len().saturating_sub(listed);
        if more > 0 {
            lines.push(button(
                lang::assistants::show_more(more),
                "",
                lang::terminal::show_label(),
                Act::AllChanges,
            ));
        }
    }

    /// The apps of assistants, whether each is connected, and the change to one that is on
    /// show before it is made.
    fn connecting(panes: &Panes, lines: &mut Vec<Line>) {
        let Some(facts) = &panes.facts else {
            return lines.push(said(lang::settings::looking()));
        };
        let Some(server) = &facts.server else {
            let none = lang::settings::the_server_was_not_found_beside(SERVER_PROGRAM);
            return lines.push(said(none));
        };
        for (client, state, can_change) in &facts.clients {
            let client = *client;
            let (about, warns, button) = match state {
                State::Absent => (
                    lang::settings::not_found_on_this_mac().to_owned(),
                    false,
                    None,
                ),
                State::NotConnected => (
                    lang::settings::not_connected().to_owned(),
                    false,
                    Some((lang::settings::connect(), Act::Propose(client, true))),
                ),
                State::Connected => (
                    lang::settings::connected().to_owned(),
                    false,
                    Some((lang::settings::disconnect(), Act::Propose(client, false))),
                ),
                State::Elsewhere { command } => (
                    lang::settings::set_up_to_start_another_copy(command),
                    true,
                    Some((lang::settings::repair(), Act::Mend(client))),
                ),
                State::Unreadable(why) => (why.clone(), true, None),
            };
            // While a change is on show nothing else is begun.
            let button = button.filter(|_| *can_change && panes.pending.is_none());
            let (has, does) = match button {
                Some((label, act)) => (Has::Button(label), Does::Act(act)),
                None => (Has::Nothing, Does::Nothing),
            };
            let mut row = row(client.name(), about, has, does);
            row.warns = warns;
            lines.push(Line::Row(row));
            let is_loose = matches!(state, State::NotConnected | State::Elsewhere { .. });
            if client == Client::ClaudeCode && !can_change && is_loose {
                lines.push(said(lang::settings::the_claude_command_was_not_found()));
                lines.push(Line::Exact(server.claude_code_line()));
            }
            let pending = panes.pending.as_ref();
            if let Some(pending) = pending.filter(|pending| pending.client == client) {
                lines.push(said(pending.about()));
                lines.extend(pending.shows(server).map(Line::Exact));
                let named = lang::terminal::make_this_change();
                lines.push(self::button(named, "", pending.verb(), Act::Confirm));
                let named = lang::terminal::leave_it_as_it_is();
                lines.push(self::button(named, "", lang::common::cancel(), Act::Cancel));
            }
            if let Some(came) = panes.said.as_ref().filter(|came| came.client == client) {
                lines.push(Line::Said {
                    text: came.text.clone(),
                    warns: came.trouble,
                });
            }
        }
        let snippet = server.snippet().trim_end().to_owned();
        lines.push(button(
            lang::settings::another_assistant(),
            lang::settings::cursor_vs_code_and_most_others(),
            lang::common::copy(),
            Act::Copy(snippet.clone()),
        ));
        lines.push(Line::Exact(snippet));
    }
}

// ----- What the keys and the mouse do --------------------------------------------------------

impl App {
    /// Opens Settings, at one of its panes. What it has to look up comes a moment later.
    pub fn open_settings(&mut self, pane: Pane) -> Option<Ask> {
        self.help = false;
        self.panes = Some(Panes {
            pane,
            in_rows: pane != Pane::default(),
            ..Panes::default()
        });
        Some(Ask::ReadFacts)
    }

    /// What Settings looks up was looked at.
    pub(super) fn facts_came(&mut self, facts: Facts) {
        if let Some(panes) = &mut self.panes {
            panes.facts = Some(facts);
        }
        self.stay_in_rows();
    }

    /// Settings is open, and something has changed that it looks up.
    pub(super) fn look_again(&mut self) {
        if self.panes.is_some() && !self.asks.contains(&Ask::ReadFacts) {
            self.asks.push_back(Ask::ReadFacts);
        }
    }

    /// There can be fewer rows than there were.
    fn stay_in_rows(&mut self) {
        let last = self.rows_of_pane().len().saturating_sub(1);
        if let Some(panes) = &mut self.panes {
            panes.at = panes.at.min(last);
        }
    }

    /// What connecting an assistant's app would change has been worked out.
    pub(super) fn proposed(&mut self, client: Client, change: Result<Option<Pending>, String>) {
        let Some(panes) = &mut self.panes else {
            return;
        };
        let said = |text: String, trouble| {
            Some(Said {
                client,
                text,
                trouble,
            })
        };
        match change {
            Ok(Some(pending)) => {
                panes.pending = Some(pending);
                // The keyboard goes to what makes it.
                let rows = self.rows_of_pane();
                let makes = |row: &Row| matches!(row.does, Does::Act(Act::Confirm));
                if let (Some(at), Some(panes)) = (rows.iter().position(makes), &mut self.panes) {
                    panes.at = at;
                }
            }
            Ok(None) => {
                let nothing = lang::assistants::it_is_not_connected_so_there();
                panes.said = said(nothing.to_owned(), false);
            }
            Err(why) => panes.said = said(sentence(&why), true),
        }
    }

    /// The change was made, or was not.
    pub(super) fn connected(&mut self, client: Client, done: Result<String, String>) {
        if let Some(panes) = &mut self.panes {
            let (text, trouble) = match done {
                Ok(done) => (done, false),
                Err(why) => (sentence(&why), true),
            };
            panes.said = Some(Said {
                client,
                text,
                trouble,
            });
        }
        self.look_again();
    }

    pub(super) fn panes_key(&mut self, key: KeyEvent) -> Option<Ask> {
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        let panes = self.panes.as_mut()?;
        panes.loose = false;
        if control && key.code == KeyCode::Char('c') {
            if panes.typing.take().is_some() {
                return None;
            }
            return Some(Ask::Quit);
        }
        if let Some((words, input)) = &mut panes.typing {
            match key.code {
                KeyCode::Esc => (panes.typing, panes.refused) = (None, None),
                KeyCode::Enter => {
                    let (words, typed) = (*words, input.text());
                    return self.take_words(words, &typed);
                }
                _ => {
                    input.key(key);
                }
            }
            return None;
        }
        if control {
            return None;
        }
        match key.code {
            KeyCode::Char('?') => return self.run(Command::Help),
            KeyCode::Char('m') => return self.run(Command::Mouse),
            KeyCode::Char('q') => return Some(Ask::Quit),
            KeyCode::Char(',') => {
                self.panes = None;
                return None;
            }
            _ => {}
        }
        if !panes.in_rows {
            match key.code {
                KeyCode::Esc => self.panes = None,
                KeyCode::Up | KeyCode::Char('k') => self.move_pane(-1),
                KeyCode::Down | KeyCode::Char('j') => self.move_pane(1),
                KeyCode::Home | KeyCode::Char('g') => self.move_pane(-(Pane::ALL.len() as isize)),
                KeyCode::End | KeyCode::Char('G') => self.move_pane(Pane::ALL.len() as isize),
                KeyCode::Right
                | KeyCode::Char('l' | ' ')
                | KeyCode::Enter
                | KeyCode::Tab
                | KeyCode::BackTab => panes.in_rows = true,
                _ => {}
            }
            return None;
        }
        let page = isize::try_from(self.list_height / 3).unwrap_or(1).max(1);
        match key.code {
            KeyCode::Esc | KeyCode::Tab | KeyCode::BackTab => panes.in_rows = false,
            KeyCode::Up | KeyCode::Char('k') => self.move_row(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_row(1),
            KeyCode::PageUp => self.move_row(-page),
            KeyCode::PageDown => self.move_row(page),
            KeyCode::Home | KeyCode::Char('g') => self.move_row(isize::MIN / 2),
            KeyCode::End | KeyCode::Char('G') => self.move_row(isize::MAX / 2),
            KeyCode::Left | KeyCode::Char('h') => return self.step_row(-1),
            KeyCode::Right | KeyCode::Char('l') => return self.step_row(1),
            KeyCode::Enter | KeyCode::Char(' ') => return self.act_on_row(),
            KeyCode::Char('.') => self.menu_of_row(),
            _ => {}
        }
        None
    }

    pub(super) fn panes_paste(&mut self, text: &str) {
        let panes = self.panes.as_mut();
        if let Some((_, input)) = panes.and_then(|panes| panes.typing.as_mut()) {
            input.insert(text.trim_end().replace(['\n', '\r'], " ").as_str());
        }
    }

    pub(super) fn panes_mouse(&mut self, event: &MouseEvent) -> Option<Ask> {
        let at = Position::new(event.column, event.row);
        let spot = self.spot(at).cloned();
        match event.kind {
            MouseEventKind::Down(button) => {
                let panes = self.panes.as_mut()?;
                panes.loose = false;
                match spot? {
                    Spot::Pane(pane) => {
                        panes.turn_to(pane);
                        panes.in_rows = false;
                    }
                    Spot::Setting(row) => {
                        if panes.at != row {
                            (panes.typing, panes.refused) = (None, None);
                        }
                        (panes.at, panes.in_rows) = (row, true);
                        if button == MouseButton::Right {
                            self.menu_of_row();
                        }
                    }
                    // What is at the right of a row does what `↩` does there.
                    Spot::SettingOf(row) if button == MouseButton::Left => {
                        (panes.at, panes.in_rows) = (row, true);
                        if panes.typing.is_none() {
                            return self.act_on_row();
                        }
                    }
                    Spot::StepSetting(row, by) => {
                        (panes.at, panes.in_rows) = (row, true);
                        return self.step_row(by);
                    }
                    _ => {}
                }
            }
            MouseEventKind::ScrollUp => self.scroll_pane(-TURN),
            MouseEventKind::ScrollDown => self.scroll_pane(TURN),
            _ => {}
        }
        None
    }

    fn scroll_pane(&mut self, by: isize) {
        if let Some(panes) = &mut self.panes {
            panes.top = panes.top.saturating_add_signed(by);
            panes.loose = true;
        }
    }

    fn move_pane(&mut self, by: isize) {
        let Some(panes) = &mut self.panes else {
            return;
        };
        let at = Pane::ALL.iter().position(|pane| *pane == panes.pane);
        let to = at.unwrap_or(0).saturating_add_signed(by);
        panes.turn_to(Pane::ALL[to.min(Pane::ALL.len() - 1)]);
    }

    fn move_row(&mut self, by: isize) {
        let last = self.rows_of_pane().len().saturating_sub(1);
        if let Some(panes) = &mut self.panes {
            panes.at = panes.at.saturating_add_signed(by).min(last);
        }
    }

    pub fn chosen_row(&self) -> Option<Row> {
        let at = self.panes.as_ref()?.at;
        self.rows_of_pane().into_iter().nth(at)
    }

    /// Has a row that is one of a few be the one before or after. Where there is nothing to
    /// change in that way `←` goes back to the panes.
    fn step_row(&mut self, by: isize) -> Option<Ask> {
        match self.chosen_row()?.has {
            Has::One { all, at } => {
                let to = at.map_or(0, |at| at.saturating_add_signed(by));
                (to < all.len() && Some(to) != at).then(|| self.take_nth(to))?
            }
            _ => {
                if by < 0
                    && let Some(panes) = &mut self.panes
                {
                    panes.in_rows = false;
                }
                None
            }
        }
    }

    /// What `↩` does at the row that is chosen.
    fn act_on_row(&mut self) -> Option<Ask> {
        let row = self.chosen_row()?;
        match (row.has, row.does) {
            (Has::One { all, at }, _) => {
                let offers = all.into_iter().enumerate().map(|(nth, one)| {
                    let choice = Choice::Do(Command::Settle(Act::Nth(nth)));
                    let offer = Offer::new(one.name, "", choice).ticked(at == Some(nth));
                    match one.tint {
                        Some(tint) => offer.tinted(tint),
                        None => offer,
                    }
                });
                self.offer_beside(row.name, offers.collect(), at);
                None
            }
            (Has::Switch(on), Does::Change(_)) => self.take_nth(usize::from(!on)),
            (Has::Chosen(_), Does::Change(_)) => self.take_nth(1),
            (_, Does::Act(act)) => self.settle(act),
            _ => None,
        }
    }

    /// Offers a few things beside the row that is chosen, with one of them chosen.
    fn offer_beside(&mut self, title: String, all: Vec<Offer>, at: Option<usize>) {
        let row = self.panes.as_ref().map_or(0, |panes| panes.at);
        let near = self.spot_of(&Spot::SettingOf(row));
        let mut picker = Picker::new(title, For::Menu { all, on: None }, self.today);
        picker.near = near.or_else(|| self.spot_of(&Spot::Setting(row)));
        picker.at = at.unwrap_or(0);
        self.picker = Some(picker);
    }

    /// Has the row that is chosen be another of what it can be.
    fn take_nth(&mut self, nth: usize) -> Option<Ask> {
        let row = self.chosen_row()?;
        match row.does {
            Does::Change(change) => self.change(|settings| change(settings, nth)),
            // The day whose changes are listed is no setting.
            _ => {
                let panes = self.panes.as_mut()?;
                let days = &panes.facts.as_ref()?.changes;
                (panes.day, panes.all) = (days.keys().nth(nth).copied(), false);
                None
            }
        }
    }

    fn change(&mut self, change: impl FnOnce(&mut Settings)) -> Option<Ask> {
        let setting = Setting::changed(&self.settings, change);
        let ask = self.set(setting);
        self.stay_in_rows();
        ask
    }

    pub(super) fn settle(&mut self, act: Act) -> Option<Ask> {
        match act {
            Act::Nth(nth) => return self.take_nth(nth),
            Act::Type(words) => {
                let mut input = Input::default();
                input.insert(&match words {
                    Words::Daily => self.settings.daily_folder().to_owned(),
                    Words::Links => self.settings.links_folder().to_owned(),
                    Words::Templates => self.settings.templates_folder().to_owned(),
                    Words::Assistant => self.settings.ai_folder().to_owned(),
                    Words::Template => stem_of(&self.template_chosen()?),
                    Words::Shortcut(hotkey) => {
                        let keys = self.settings.hotkey(hotkey);
                        keys.map(|keys| keys.to_string()).unwrap_or_default()
                    }
                    Words::Columns => self.settings.board_columns().written(),
                    Words::Folder => String::new(),
                });
                let panes = self.panes.as_mut()?;
                (panes.typing, panes.refused) = (Some((words, input)), None);
            }
            Act::Shortcut(hotkey) => {
                let set = |shortcut: Option<Shortcut>| {
                    Command::Set(Setting::changed(&self.settings, |settings| {
                        settings.set_hotkey(hotkey, shortcut.as_ref());
                    }))
                };
                let usual = Shortcut::parse(hotkey.default_shortcut());
                let glyphs = usual.as_ref().map(Shortcut::glyphs).unwrap_or_default();
                let item = |name: &str, about: &str, command| {
                    Offer::new(name.to_owned(), about, Choice::Do(command))
                };
                let another = Command::Settle(Act::Type(Words::Shortcut(hotkey)));
                let offers = vec![
                    item(lang::terminal::type_another(), "", another),
                    item(lang::settings::reset(), &glyphs, set(usual))
                        .usable(!self.settings.hotkey_is_default(hotkey)),
                    item(lang::terminal::turn_it_off(), "", set(None))
                        .usable(self.settings.hotkey(hotkey).is_some()),
                ];
                self.offer_beside(hotkey.label().to_owned(), offers, None);
            }
            Act::ClearHistory => self.ask_to_clear(true),
            Act::ShowThemes => return Some(Ask::ShowThemes),
            Act::Copy(text) => {
                self.copied = Some(text);
                self.say(lang::common::copied().to_owned(), false);
            }
            Act::Bookmark => {
                self.copied = Some(address::BOOKMARK.to_owned());
                let copied = lang::common::copied();
                let then = lang::links::add_a_bookmark_in_your_browser();
                self.say(format!("{copied}. {then}"), false);
            }
            Act::ImportLinks => self.begin_import(Kind::Links),
            Act::NewTemplate => {
                self.panes = None;
                return self.run(Command::NewTemplate);
            }
            Act::UseFor(note) => self.offer_uses(&note),
            Act::BeginFrom { folder, template } => {
                let had = self.folders.get(&self.root, &folder);
                let details = had.cloned().unwrap_or_default().begun_from(template);
                return Some(Ask::Customise { folder, details });
            }
            Act::Rename(note) => {
                // The row that is chosen is the one that it is typed in.
                if self.template_chosen().as_ref() == Some(&note) {
                    return self.settle(Act::Type(Words::Template));
                }
            }
            Act::Duplicate(note) => {
                let notes = vec![note];
                return self.file(Wanted::Job(Job::Duplicate { notes }));
            }
            Act::Trash(note) => {
                let notes = vec![note];
                return self.file(Wanted::Job(Job::Trash { notes }));
            }
            Act::RemoveReady(note) => {
                let root = self.root.clone();
                return self.change(|settings| settings.remove_ready_made(&root, &note));
            }
            Act::PutBackReady => {
                let library = &self.found.as_ref()?.library;
                let back = |settings: &mut Settings| settings.put_back_ready_made(library);
                let setting = Setting::changed(&self.settings, back);
                return self.set(setting);
            }
            Act::DailyTemplate => {
                self.panes = None;
                return Some(Ask::DailyTemplate);
            }
            Act::Open(note) => {
                if !self.is_there(&note) {
                    let gone = lang::terminal::that_note_is_no_longer_there();
                    self.say(gone.to_owned(), true);
                    return None;
                }
                self.panes = None;
                self.column = Column::Note;
                if self.ready_made(&note).is_some() {
                    let said = lang::templates::ready_made_until_changed();
                    self.say(said.to_owned(), false);
                }
                self.visit(note, None);
            }
            Act::Instructions => {
                self.panes = None;
                return Some(Ask::Instructions);
            }
            Act::Show(path) => return Some(Ask::Reveal(path)),
            Act::ChooseFolder => self.offer_locations(),
            Act::UseFolder(folder) => {
                return (folder != self.root).then_some(Ask::UseFolder(folder));
            }
            Act::Propose(client, connect) => {
                self.panes.as_mut()?.said = None;
                return Some(Ask::Propose { client, connect });
            }
            Act::Mend(client) => {
                let item = |name: &str, connect| {
                    let command = Command::Settle(Act::Propose(client, connect));
                    Offer::new(name.to_owned(), "", Choice::Do(command))
                };
                let offers = vec![
                    item(lang::settings::repair(), true),
                    item(lang::settings::disconnect(), false),
                ];
                self.offer_beside(client.name().to_owned(), offers, None);
            }
            Act::Confirm | Act::Cancel => {
                let pending = self.panes.as_mut()?.pending.take()?;
                // Back to the app that it was about.
                let rows = self.rows_of_pane();
                let is_it = |row: &Row| row.name == pending.client.name();
                self.panes.as_mut()?.at = rows.iter().position(is_it).unwrap_or(0);
                return matches!(act, Act::Confirm).then_some(Ask::Connect(pending));
            }
            Act::AllChanges => self.panes.as_mut()?.all = true,
        }
        None
    }

    /// Offers the places that the app offers, and to type another.
    fn offer_locations(&mut self) {
        let facts = self.panes.as_ref().and_then(|panes| panes.facts.as_ref());
        let mut offers: Vec<Offer> = Vec::new();
        if let Some(facts) = facts {
            offers.extend(facts.locations.iter().map(|place| {
                let command = Command::Settle(Act::UseFolder(place.folder.clone()));
                let path = locations::display_path(&place.folder, &facts.home);
                let offer = Offer::new(place.label.clone(), &path, Choice::Do(command));
                offer.ticked(place.folder == self.root)
            }));
            if !offers.is_empty() {
                offers.push(Offer::rule());
            }
        }
        let another = Command::Settle(Act::Type(Words::Folder));
        let name = lang::settings::choose().to_owned();
        offers.push(Offer::new(name, "", Choice::Do(another)));
        self.offer_beside(lang::common::notes_folder().to_owned(), offers, None);
    }

    /// Takes what was typed in a row, or says why it cannot be.
    fn take_words(&mut self, words: Words, typed: &str) -> Option<Ask> {
        if words == Words::Template {
            return self.name_template(typed);
        }
        let mut now = self.settings.clone();
        let typed = typed.trim();
        let taken = match words {
            Words::Daily => now.set_daily_folder(typed).map(|_| ()).map_err(sentence),
            Words::Links => now.set_links_folder(typed).map(|_| ()).map_err(sentence),
            Words::Templates => now
                .set_templates_folder(typed)
                .map(|_| ())
                .map_err(sentence),
            Words::Assistant => vault::folder_name(typed)
                .map(|name| now.ai_folder = name.to_owned())
                .map_err(sentence),
            Words::Columns => now.set_board_columns(typed).map(|_| ()),
            // It is the name of a file, and no setting.
            Words::Template => return None,
            Words::Shortcut(hotkey) if typed.is_empty() => {
                now.set_hotkey(hotkey, None);
                Ok(())
            }
            Words::Shortcut(hotkey) => match Shortcut::read(typed) {
                Err(why) => Err(why.message().to_owned()),
                Ok(shortcut) => match now.hotkey_taken_by(hotkey, &shortcut) {
                    Some(other) => Err(lang::settings::is_the_shortcut_for(
                        shortcut.glyphs(),
                        other.label(),
                    )),
                    None => {
                        now.set_hotkey(hotkey, Some(&shortcut));
                        Ok(())
                    }
                },
            },
            Words::Folder => {
                let facts = self.panes.as_ref()?.facts.as_ref();
                let folder = file_typed(typed, facts.map(|facts| facts.home.as_path()));
                if folder.is_absolute() {
                    self.panes.as_mut()?.typing = None;
                    return self.settle(Act::UseFolder(folder));
                }
                Err(lang::terminal::type_the_whole_path().to_owned())
            }
        };
        let panes = self.panes.as_mut()?;
        match taken {
            Err(why) => {
                panes.refused = Some(why);
                None
            }
            Ok(()) => {
                (panes.typing, panes.refused) = (None, None);
                self.change(|settings| *settings = now)
            }
        }
    }

    // ----- Templates --------------------------------------------------------------------------

    /// The template whose row is chosen.
    pub fn template_chosen(&self) -> Option<PathBuf> {
        self.panes
            .as_ref()
            .filter(|panes| panes.pane == Pane::Templates)?;
        self.chosen_row().and_then(|row| self.template_of(&row))
    }

    fn template_of(&self, row: &Row) -> Option<PathBuf> {
        match &row.does {
            Does::Act(Act::Open(note)) if template::is_template(&self.templates, note) => {
                Some(note.clone())
            }
            _ => None,
        }
    }

    /// Chooses the row of this template once the notes have been read again.
    pub(super) fn choose_template(&mut self, template: &Path) {
        if let Some(panes) = &mut self.panes {
            panes.template = Some(template.to_path_buf());
        }
    }

    /// The notes have been read again. The row that is chosen is still that of `on`, or of
    /// what it has become, wherever that is among the others now.
    pub(super) fn stay_on_template(&mut self, on: Option<PathBuf>) {
        let Some(panes) = &mut self.panes else {
            return;
        };
        let Some(on) = panes.template.take().or(on) else {
            return self.stay_in_rows();
        };
        let rows = self.rows_of_pane();
        let at = rows
            .iter()
            .position(|row| self.template_of(row).as_ref() == Some(&on));
        let Some(panes) = &mut self.panes else {
            return;
        };
        match at {
            Some(at) => panes.at = at,
            // It has gone, and so has the name that was being typed for it.
            None => {
                (panes.typing, panes.refused) = (None, None);
                self.stay_in_rows();
            }
        }
    }

    /// The menu of a template, in the order of the app's. A template is the one of the rows
    /// that has more than one use.
    fn menu_of_row(&mut self) {
        let Some(row) = self.chosen_row() else {
            return;
        };
        let Some(note) = self.template_of(&row) else {
            return;
        };
        let act = |name: &str, act| {
            let command = Command::Settle(act);
            Offer::new(name.to_owned(), "", Choice::Do(command))
        };
        let begin = Command::FromTemplate(note.clone());
        let mut offers = vec![
            Offer::new(lang::common::new_note().to_owned(), "", Choice::Do(begin)),
            act(lang::common::edit_template(), Act::Open(note.clone())),
            Offer::rule(),
            Offer::new(
                lang::templates::use_for().to_owned(),
                "▸",
                Choice::Do(Command::Settle(Act::UseFor(note.clone()))),
            ),
            Offer::rule(),
            act(lang::common::rename(), Act::Rename(note.clone())),
            act(lang::common::duplicate(), Act::Duplicate(note.clone())),
        ];
        if self.has(&note) {
            let file = self.root.join(&note);
            offers.extend([
                act(lang::common::show_in_finder(), Act::Show(file)),
                Offer::rule(),
                act(lang::common::move_to_trash(), Act::Trash(note)),
            ]);
        } else {
            // It has no file to show, or to put in the Trash.
            offers.extend([
                Offer::rule(),
                act(lang::common::remove(), Act::RemoveReady(note)),
            ]);
        }
        self.offer_beside(row.name, offers, None);
    }

    /// The daily notes and every folder, ticked where new notes begin from this template.
    fn offer_uses(&mut self, note: &Path) {
        let is_daily = self.settings.daily_template().as_deref() == Some(note);
        let within = note.strip_prefix(&self.templates).ok();
        let within = within.filter(|_| !is_daily).map(Path::to_path_buf);
        let daily = Command::Set(Setting::changed(&self.settings, |settings| {
            settings.daily_template = within;
        }));
        let name = lang::templates::daily_notes().to_owned();
        let mut offers = vec![Offer::new(name, "", Choice::Do(daily)).ticked(is_daily)];
        let folders = self.folders_that_begin();
        if !folders.is_empty() {
            offers.push(Offer::rule());
        }
        offers.extend(folders.into_iter().map(|(folder, depth)| {
            let on = self.template_of_folder(&folder.rel).as_deref() == Some(note);
            let begins = Act::BeginFrom {
                folder: folder.rel.clone(),
                template: (!on).then(|| note.to_path_buf()),
            };
            let name = format!("{}{}", "  ".repeat(depth), folder.name);
            Offer::new(name, "", Choice::Do(Command::Settle(begins))).ticked(on)
        }));
        self.offer_beside(lang::templates::use_for().to_owned(), offers, None);
    }

    /// The folders whose new notes can begin from a template, with how far in each is. Those
    /// of the daily notes, the links and the templates have notes of a kind of their own.
    fn folders_that_begin(&self) -> Vec<(&Folder, usize)> {
        let library = self.found.as_ref().map(|found| &found.library);
        let folders = library.map_or(&[][..], |library| &library.folders);
        let mut all = Folder::all(folders);
        all.retain(|(folder, _)| {
            folder.rel != Path::new(&self.daily)
                && !folder.rel.starts_with(&self.links)
                && !template::is_template(&self.templates, &folder.rel)
        });
        all
    }

    /// The template that the new notes of a folder begin from, if it is there.
    fn template_of_folder(&self, folder: &Path) -> Option<PathBuf> {
        let template = self.folders.get(&self.root, folder)?.template.clone()?;
        let there = self.has(&template) || self.ready_made(&template).is_some();
        (there && template::is_template(&self.templates, &template)).then_some(template)
    }

    /// What a template is used for, if it is.
    fn used_for(&self, note: &Path) -> Option<String> {
        let is_daily = self.settings.daily_template().as_deref() == Some(note);
        let folders = self.folders_that_begin().into_iter();
        let folders: Vec<PathBuf> = folders
            .filter(|(folder, _)| self.template_of_folder(&folder.rel).as_deref() == Some(note))
            .map(|(folder, _)| folder.rel.clone())
            .collect();
        preferences::template_used_for(is_daily, &folders)
    }

    /// Gives the template whose row is chosen the name that was typed there.
    fn name_template(&mut self, typed: &str) -> Option<Ask> {
        let note = self.template_chosen();
        let panes = self.panes.as_mut()?;
        (panes.typing, panes.refused) = (None, None);
        let title = typed.split_whitespace().collect::<Vec<_>>().join(" ");
        let note = note.filter(|note| !title.is_empty() && title != stem_of(note))?;
        self.file(Wanted::Job(Job::Rename { note, title }))
    }
}

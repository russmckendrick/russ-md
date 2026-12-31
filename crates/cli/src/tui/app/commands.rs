//! What can be done, by name. A key, the list behind `:` and the menu of a thing all ask for
//! the same [`Command`], so that it is one thing however it is asked for.

use std::path::{Path, PathBuf};

use ratatui::layout::Rect;
use russmd_core::board::Column as Status;
use russmd_core::callout::Callout;
use russmd_core::exploring::View;
use russmd_core::exporting::Kind;
use russmd_core::formatting::{Block, Emphasis};
use russmd_core::importing::Kind as ImportKind;
use russmd_core::layout::InfoTab;
use russmd_core::library::{self, INBOX_FOLDER, SortBy};
use russmd_core::settings::{SidebarRow, TodoView};
use russmd_core::sketch::Family;
use russmd_core::table::{self, Align};
use russmd_core::todo_scope::TodoScope;
use russmd_core::{address, article, copied, lang, link, template, vault};

use super::diagrams::Drawing;
use super::filing::Wanted;
use super::picking::{Choice, For, Offer, Picker};
use super::preferences::Act;
use super::{App, Ask, Column, Input, Pane, Place, Spot, To, Which, saved};
use crate::notes::{Job, Setting};
use crate::render::Goes;
use crate::tui::editor::Make;

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    NewNote,
    ChooseTemplate,
    NewTemplate,
    /// Begin a note from the template at this path.
    FromTemplate(PathBuf),
    SaveAsTemplate,
    Go(Place),
    PreviousDay,
    NextDay,
    /// See the daily notes as a calendar, or on the Todo page show the todos in the next way.
    Calendar,
    ShowDays,
    DaysByWeek(bool),
    TodosAs(TodoView),
    TodosByWeek(bool),
    /// The week or the month before on a calendar, the one after, and the one with today.
    StepCalendar(i32),
    CalendarNow,
    /// Something about a diagram, most of it on the page of the one that is open.
    Diagram(Drawing),
    /// Go to a line of a note, counted from 1.
    ShowLine(PathBuf, usize),
    ToggleSidebar,
    ToggleList,
    ToggleFocus,
    Deselect,
    Turn(Column),
    Search,
    NextSearch,
    Edit,
    EditElsewhere,
    Open,
    QuickCapture,
    AddTodo,
    AddLink,
    Tick,
    Due,
    /// Choose the column of the board that a todo is in, or put it in this one.
    Status,
    PutIn(Status),
    /// Give a note the status of a column of its board, or take it away.
    SetStatus(Option<String>),
    /// Show the notes of the place as a board, or as its list alone.
    NotesAsBoard,
    /// Make a column of it, put one in another's place, or take an empty one away.
    NewColumn,
    MoveLane(usize, usize),
    RemoveLane(usize),
    /// Choose which todos the Todo page shows, or show those in here.
    FilterTodos,
    ShowTodosIn(TodoScope),
    /// Pin the note, or let it go.
    Pin(bool),
    Rename,
    Duplicate,
    MoveTo,
    /// Make a folder or a collection in this one, for the saved page if there is one.
    NewFolder(PathBuf, Option<PathBuf>),
    /// Give a folder an icon, a colour and what it is for.
    Customise(PathBuf),
    /// Choose the colour of the icon of a row that is always there.
    IconColours(SidebarRow),
    /// Choose the pen that words are highlighted with.
    HighlightColours,
    /// Choose something that is kept for the app too.
    Set(Setting),
    /// Choose the order of the list, or put its notes in this one.
    Sort,
    SortBy(SortBy),
    /// Select the note as well as others, or every note there is in the list.
    Select,
    SelectAll,
    /// Keep what is searched for, give a kept search another name, or keep it no more.
    KeepSearch,
    RenameSearch(String),
    RemoveSearch(String),
    /// Choose the tags of a note.
    Tags,
    /// Give the tag with this key another name, or take it out of every note.
    RenameTag(String),
    RemoveTag(String),
    CopyLink,
    CopyAddress,
    /// Copy the whole of the note that is read, with its formatting.
    CopyFormatted,
    /// The details of a saved link, the text of its page, and asking for either again.
    Details,
    Read,
    FetchAgain,
    FetchText,
    /// Mark words in a saved page, or take the mark off them.
    Highlight,
    /// Ask whether this link is dead, or whether any is, and stop asking.
    CheckLink,
    CheckLinks,
    StopChecking,
    ShowInFinder,
    /// Show the map of the notes, or make it about a note.
    Explore,
    ExploreNote,
    ExploreThis(PathBuf),
    /// Make links of the places that name the note.
    LinkMentions,
    /// Add the note to another.
    MergeInto,
    /// Move what is selected in the note that is written in to a note of its own.
    MoveToNewNote,
    /// On the map, show one folder's notes, or every folder's, and zoom.
    MapFolder(Option<PathBuf>),
    /// Open a markdown file from outside the notes: ask for its path, or list those that have
    /// been opened.
    OpenPath,
    OpenFile(PathBuf),
    OpenRecent,
    ClearRecent,
    /// Copy that file into the Inbox, say what it is to hold when something else has changed
    /// it, and leave it.
    AddFileToInbox,
    KeepMyText,
    UseFileText,
    CloseFile,
    /// Import notes from Bear, or links from a browser or Raindrop.
    Import(ImportKind),
    ZoomMap(bool),
    WholeMap,
    /// Go from the chosen note to every note, or back to it.
    LeaveNote,
    /// Save the note as a web page or a PDF, and show what was last saved so.
    Export(Kind),
    ShowSaved,
    MoveToTrash,
    PutBack,
    DeleteNow,
    EmptyTrash,
    Undo,
    Redo,
    LinksHere,
    /// Show note info, or put it away.
    NoteInfo,
    InfoTab(InfoTab),
    /// The versions of the note, one of them beside it and in place of it, and what can be
    /// done with that.
    ShowHistory,
    OpenComparison,
    CloseComparison,
    BackToVersions,
    NewerVersion,
    OlderVersion,
    SinceThen(bool),
    RestoreVersion,
    CopyVersion,
    /// Compare a note with its conflict copy, from either of them, and choose one.
    CompareConflict,
    KeepThisNote,
    UseMyVersion,
    /// Delete every version of the note, or of every note.
    ClearHistory {
        every: bool,
    },
    /// Find in the note that is on show, and replace what is found.
    Find,
    Replace,
    /// Fold the heading, or open it, or do so with every one of the note.
    Fold(bool),
    FoldAll(bool),
    /// What an entry that only says something does.
    Nothing,
    /// Do something in the text of the note that is written in.
    Text(Make),
    /// The menu of the table that the caret is in, and every command for the text.
    TableMenu,
    TextCommands,
    /// Teach the checker a word, or leave it alone in this note.
    Learn(String),
    Ignore(String),
    Pictures,
    Mouse,
    Menu,
    Commands,
    /// Open Settings at one of its panes, and do something there.
    Settings(Pane),
    Settle(Act),
    Help,
    Quit,
}

impl Command {
    /// Whether it can only be done to one note at a time.
    fn is_of_one(&self) -> bool {
        use Command as Do;
        matches!(
            self,
            Do::SaveAsTemplate
                | Do::Edit
                | Do::EditElsewhere
                | Do::Open
                | Do::Rename
                | Do::CopyLink
                | Do::CopyFormatted
                | Do::ShowInFinder
                | Do::Export(_)
                | Do::ExploreNote
                | Do::LinkMentions
                | Do::MergeInto
                | Do::LinksHere
                | Do::NoteInfo
                | Do::ShowHistory
                | Do::CompareConflict
                | Do::ClearHistory { every: false }
        )
    }

    /// Whether it is done where the note is read.
    fn is_done_on_the_page(&self) -> bool {
        use Command as Do;
        matches!(
            self,
            Do::Edit
                | Do::EditElsewhere
                | Do::Export(_)
                | Do::LinksHere
                | Do::NoteInfo
                | Do::ShowHistory
                | Do::Find
        )
    }

    /// What a letter or a mark asks for, wherever the keyboard is.
    pub(super) fn of_key(key: char) -> Option<Command> {
        Some(match key {
            'n' => Command::NewNote,
            'N' => Command::ChooseTemplate,
            '1' => Command::Go(Place::Today),
            '2' => Command::Go(Place::Todo),
            '3' => Command::Go(Place::All),
            '4' => Command::Go(Place::Links),
            '5' => Command::Explore,
            '[' => Command::PreviousDay,
            ']' => Command::NextDay,
            'D' => Command::Calendar,
            'b' => Command::ToggleSidebar,
            'v' => Command::ToggleList,
            'z' => Command::ToggleFocus,
            '/' => Command::Search,
            's' => Command::NextSearch,
            'S' => Command::Sort,
            'e' => Command::Edit,
            'E' => Command::EditElsewhere,
            'o' => Command::Open,
            'a' => Command::QuickCapture,
            't' => Command::AddTodo,
            'u' => Command::AddLink,
            'd' => Command::Due,
            'r' => Command::Rename,
            '#' => Command::Tags,
            'L' => Command::LinksHere,
            '=' => Command::Highlight,
            'B' => Command::NotesAsBoard,
            'i' => Command::NoteInfo,
            'p' => Command::Pictures,
            'm' => Command::Mouse,
            '.' => Command::Menu,
            ':' => Command::Commands,
            ',' => Command::Settings(Pane::default()),
            '?' => Command::Help,
            'q' => Command::Quit,
            _ => return None,
        })
    }
}

/// What can be done in a table: its name in the menu, its name among all the commands, and
/// what it is. The groups are the menu's.
const IN_TABLE: [&[(&str, &str, table::Command)]; 5] = [
    &[
        (
            lang::common::insert_row_above(),
            lang::commands::insert_table_row_above(),
            table::Command::InsertRowAbove,
        ),
        (
            lang::common::insert_row_below(),
            lang::commands::insert_table_row_below(),
            table::Command::InsertRowBelow,
        ),
        (
            lang::common::insert_column_left(),
            lang::commands::insert_table_column_left(),
            table::Command::InsertColumnLeft,
        ),
        (
            lang::common::insert_column_right(),
            lang::commands::insert_table_column_right(),
            table::Command::InsertColumnRight,
        ),
    ],
    &[
        (
            lang::common::delete_row(),
            lang::commands::delete_table_row(),
            table::Command::DeleteRow,
        ),
        (
            lang::common::delete_column(),
            lang::commands::delete_table_column(),
            table::Command::DeleteColumn,
        ),
    ],
    &[
        (
            lang::common::move_row_up(),
            lang::commands::move_table_row_up(),
            table::Command::MoveRowUp,
        ),
        (
            lang::common::move_row_down(),
            lang::commands::move_table_row_down(),
            table::Command::MoveRowDown,
        ),
        (
            lang::common::move_column_left(),
            lang::commands::move_table_column_left(),
            table::Command::MoveColumnLeft,
        ),
        (
            lang::common::move_column_right(),
            lang::commands::move_table_column_right(),
            table::Command::MoveColumnRight,
        ),
    ],
    &[
        (
            lang::common::align_left(),
            lang::commands::align_table_column_left(),
            table::Command::Align(Align::Left),
        ),
        (
            lang::common::align_centre(),
            lang::commands::centre_table_column(),
            table::Command::Align(Align::Centre),
        ),
        (
            lang::common::align_right(),
            lang::commands::align_table_column_right(),
            table::Command::Align(Align::Right),
        ),
    ],
    &[(
        lang::common::tidy_table(),
        lang::common::tidy_table(),
        table::Command::Tidy,
    )],
];

/// A command in a list, with the key that asks for it too.
type Named = (String, &'static str, Command);

impl App {
    /// What a command is about when nothing else is named: the note that is shown or what is
    /// of the Trash. With several selected it is the first, which stands for them all.
    fn on_show(&self) -> Option<PathBuf> {
        if self.has_selected() {
            return self.all_selected().into_iter().next();
        }
        let shown = self.shown.as_ref().map(|shown| shown.rel.clone());
        shown
            .or_else(|| self.explored())
            .or_else(|| self.note_at_keys())
    }

    /// Does what a key asks for.
    pub(super) fn run(&mut self, command: Command) -> Option<Ask> {
        let mut on = self.on_show();
        // In the sidebar it is what is chosen there that is given another name.
        if command == Command::Rename && self.column == Column::Sidebar {
            if let Some(tag) = self.shown_tag() {
                return self.run_on(Command::RenameTag(tag), None);
            }
            if let Place::Search(words) = &self.place {
                return self.run_on(Command::RenameSearch(words.clone()), None);
            }
            let folder = self.place.folder();
            let folder = folder.filter(|folder| *folder != Path::new(INBOX_FOLDER));
            on = folder.map(Path::to_path_buf).or(on);
        }
        if command.is_of_one() && self.has_selected() && self.column != Column::Sidebar {
            self.say(lang::terminal::that_is_for_one_note_at().to_owned(), false);
            return None;
        }
        self.run_on(command, on)
    }

    /// Does a command. `on` is the note, the saved page or the thing in the Trash that it is
    /// about, if it is about one.
    pub(super) fn run_on(&mut self, command: Command, on: Option<PathBuf>) -> Option<Ask> {
        // Anything that is done to the notes is done where they are.
        let stays = matches!(
            command,
            Command::Settle(_) | Command::Set(_) | Command::Mouse | Command::Help
        );
        if !stays {
            self.panes = None;
        }
        if self.file.is_some() && !command.is_for_a_file() {
            self.say(lang::terminal::that_is_for_your_notes().to_owned(), false);
            return None;
        }
        // The note of a card is on the page for what is done there.
        if command.is_done_on_the_page() && self.is_on_note_board() {
            self.open_note_card();
        }
        match command {
            Command::OpenPath => self.ask_for_file(),
            Command::OpenFile(path) => return Some(Ask::OpenFile(path)),
            Command::OpenRecent => self.offer_recent(),
            Command::ClearRecent => return Some(Ask::ClearRecent),
            Command::AddFileToInbox => return self.add_file_to_inbox(),
            Command::KeepMyText => return self.keep_my_text(),
            Command::UseFileText => return self.use_file_text(),
            Command::CloseFile => return Some(Ask::LeaveFile(None)),
            Command::Settings(pane) => return self.open_settings(pane),
            Command::Settle(act) => return self.settle(act),
            Command::NewNote => {
                let folder = self.a_folder(on.as_deref());
                self.begin_line_in(To::Note, folder);
            }
            Command::ChooseTemplate => {
                let folder = self.a_folder(on.as_deref());
                self.offer_templates(folder.unwrap_or_else(|| self.folder_for_new()));
            }
            Command::NewTemplate => self.begin_line(To::Template),
            Command::FromTemplate(template) => {
                let folder = self.folder_for_new();
                return Some(Ask::FromTemplate { template, folder });
            }
            Command::SaveAsTemplate => return self.a_note(on).map(Ask::SaveAsTemplate),
            Command::Go(place) => {
                let column = if place == Place::Today {
                    Column::Note
                } else {
                    Column::List
                };
                self.go(place, column);
            }
            Command::PreviousDay => self.step_day(-1),
            Command::NextDay => self.step_day(1),
            Command::Calendar if self.place == Place::Todo => {
                return self.show_todos_as(match self.settings.todo_view() {
                    TodoView::List => TodoView::Calendar,
                    TodoView::Calendar => TodoView::Board,
                    TodoView::Board => TodoView::List,
                });
            }
            Command::Calendar | Command::ShowDays => self.show_days(),
            Command::DaysByWeek(on) => return self.show_by_week(Which::Days, on),
            Command::TodosAs(view) => return self.show_todos_as(view),
            Command::TodosByWeek(on) => return self.show_by_week(Which::Todos, on),
            Command::StepCalendar(by) => self.step_span(by),
            Command::CalendarNow => self.show_now(),
            Command::ShowLine(note, line) => self.show_line(note, line),
            Command::ToggleSidebar => {
                self.sidebar = !self.sidebar;
                self.leave_hidden();
            }
            Command::ToggleList => {
                self.list = !self.list;
                self.leave_hidden();
            }
            Command::ToggleFocus => {
                let alone = !self.sidebar && !self.list;
                (self.sidebar, self.list) = (alone, alone);
                self.leave_hidden();
            }
            Command::Deselect => {
                self.column = Column::List;
                self.choose_nothing();
            }
            Command::Turn(column) => self.column = column,
            Command::Search => self.begin_search(),
            Command::NextSearch => self.next_kept_search(),
            Command::Edit | Command::Read
                if on.as_ref().is_some_and(|on| self.saved(on).is_some()) =>
            {
                return self.read_page(&on?);
            }
            Command::Edit => return self.write(),
            Command::Read => return None,
            Command::EditElsewhere => {
                let rel = self.editable()?;
                // Another program needs a file, which a ready-made template has not got.
                if self.ready_made(&rel).is_some() {
                    self.a_note(Some(rel));
                    return None;
                }
                return Some(Ask::Edit(rel));
            }
            Command::Open => return self.open_elsewhere(on.as_deref()?),
            Command::QuickCapture => self.begin_line(To::Entry),
            Command::AddTodo => self.begin_line(To::Todo),
            Command::AddLink => {
                let folder = self.a_folder(on.as_deref());
                let page = self.chosen_page().map(str::to_owned);
                self.begin_line_in(To::Link, folder);
                // The page of a link or a card in the note is the one that is meant.
                if let (Some(page), Some((_, input))) = (page, &mut self.typing) {
                    input.insert(&page);
                }
            }
            Command::NewFolder(parent, link) => self.begin_folder(parent, link),
            Command::Customise(folder) => self.customise(folder),
            Command::IconColours(row) => self.offer_colours(row),
            Command::HighlightColours => self.offer_highlights(),
            Command::Set(setting) => return self.set(setting),
            Command::Sort => {
                let name = self.spot_of(&Spot::ListName);
                if !self.show_menu(Thing::List, name) {
                    let said = if self.query.is_empty() {
                        lang::terminal::this_list_has_an_order_of()
                    } else {
                        lang::terminal::what_is_found_has_the_best()
                    };
                    self.say(said.to_owned(), false);
                }
            }
            Command::SortBy(by) => return self.sort_by(by),
            Command::Select => self.toggle_selected(self.hit),
            Command::SelectAll => self.select_all(),
            Command::KeepSearch => match self.words_to_keep() {
                Some(words) => self.begin_keeping(words),
                None => {
                    let said = lang::terminal::there_is_no_search_to_keep();
                    self.say(said.to_owned(), false);
                }
            },
            Command::RenameSearch(words) => self.begin_keeping(words),
            Command::RemoveSearch(words) => return self.set(Setting::DropSearch(words)),
            Command::Tick => return self.tick_chosen(),
            Command::Status if self.shows_notes_as_board() => self.offer_statuses(on),
            Command::Status => self.offer_columns(),
            Command::SetStatus(to) => return self.set_statuses(on, to),
            Command::NotesAsBoard => return self.toggle_note_board(),
            Command::NewColumn => self.begin_column(),
            Command::MoveLane(from, to) => return self.move_note_lane(from, to),
            Command::RemoveLane(at) => return self.remove_note_lane(at),
            Command::PutIn(to) => return self.put_in_column(to),
            Command::FilterTodos => self.offer_todo_scopes(),
            Command::ShowTodosIn(scope) => return self.show_todos_in(scope),
            Command::Due => self.offer_days(),
            Command::Pin(pinned) => {
                let notes = self.notes_at(on)?;
                return self.file(Wanted::Pin { notes, pinned });
            }
            Command::Rename => self.begin_name(on),
            Command::Duplicate => {
                let notes = self.notes_at(on)?;
                return self.file(Wanted::Job(Job::Duplicate { notes }));
            }
            Command::MoveTo => self.offer_folders(on),
            Command::Tags => self.offer_tags(on),
            Command::RenameTag(tag) => self.open_tag_sheet(&tag, true),
            Command::RemoveTag(tag) => self.open_tag_sheet(&tag, false),
            Command::CopyLink => {
                let note = self.a_note(on)?;
                self.copied = Some(address::of_note(&note));
                self.say(lang::common::copied().to_owned(), false);
            }
            Command::CopyFormatted => {
                let text = self.text_of(&on?)?.to_owned();
                let html = copied::html(&text, &(0..text.len()));
                self.copy_formatted(text, html);
            }
            Command::CopyAddress => {
                let address = self.saved(&on?)?.page.address.clone();
                self.copied = Some(address);
                self.say(lang::common::copied().to_owned(), false);
            }
            Command::Details => self.show_details(&on?, saved::TITLE),
            Command::FetchAgain => return self.fetch_again(&on?),
            Command::FetchText => return self.fetch_text(&on?),
            Command::Highlight => return self.highlight(),
            Command::CheckLink => return self.check_link(&on?),
            Command::CheckLinks => return self.check_links(),
            Command::StopChecking => return self.is_checking().then_some(Ask::StopChecking),
            Command::ShowInFinder => return on.map(Ask::Reveal),
            Command::Export(kind) => self.export(kind),
            Command::Explore => self.show_explore(),
            Command::Import(kind) => self.begin_import(kind),
            Command::ExploreNote => {
                let note = self.a_note(on)?;
                self.explore_note(&note);
            }
            Command::ExploreThis(note) => self.explore_note(&note),
            Command::LinkMentions => {
                let note = self.a_note(on)?;
                self.open_mentions(note);
            }
            Command::MergeInto => self.offer_merges(on),
            Command::MoveToNewNote => self.offer_new_note(),
            Command::MapFolder(folder) => self.pick_map_folder(folder.as_deref()),
            Command::ZoomMap(closer) => self.zoom_map(closer),
            Command::WholeMap => self.explore.on.wanted = View::WHOLE,
            Command::LeaveNote => match self.explore.on.before() {
                Some(note) if self.explore.on.chosen.is_none() => self.explore_note(&note),
                _ => self.step_out_of_map(),
            },
            Command::ShowSaved => return self.saved_last.clone().map(Ask::ShowFile),
            Command::MoveToTrash => {
                if let Some(folder) = self.a_folder(on.as_deref()) {
                    return self.file(Wanted::Job(Job::TrashFolder { folder }));
                }
                // A saved page goes there as a note does.
                let page = on.clone().filter(|rel| self.saved(rel).is_some());
                let notes = page.map(|page| vec![page]);
                let notes = notes.or_else(|| self.notes_at(on))?;
                return self.file(Wanted::Job(Job::Trash { notes }));
            }
            Command::PutBack => return self.binned(&on?).map(|at| Ask::PutBack(at.entry.clone())),
            Command::DeleteNow => self.ask_to_delete(&on?),
            Command::EmptyTrash => self.ask_to_empty(),
            Command::Undo => return self.file(Wanted::Undo),
            Command::Redo => return self.file(Wanted::Redo),
            Command::LinksHere => self.list_links_here(),
            Command::NoteInfo => match on.filter(|on| self.saved(on).is_some()) {
                Some(link) => self.show_details(&link, saved::TITLE),
                None => self.toggle_info(),
            },
            Command::InfoTab(tab) => {
                self.show_info(Some(tab));
            }
            Command::ShowHistory => self.show_history(),
            Command::OpenComparison => self.open_comparison(),
            Command::CloseComparison => self.leave_comparison(),
            Command::BackToVersions => self.put_down_version(),
            Command::NewerVersion => self.step_version(false),
            Command::OlderVersion => self.step_version(true),
            Command::SinceThen(to) => self.compare_since(to),
            Command::RestoreVersion => return self.restore_version(),
            Command::CopyVersion => self.copy_version(),
            Command::CompareConflict => self.compare_conflict(&on?),
            Command::KeepThisNote => return self.keep_this_note(),
            Command::UseMyVersion => return self.use_my_version(),
            Command::ClearHistory { every } => self.ask_to_clear(every),
            Command::Find => return self.find_in_note(false),
            Command::Replace => return self.find_in_note(true),
            Command::Fold(on) => return self.fold_heading(on),
            Command::FoldAll(on) => return self.fold_all_headings(on),
            Command::Text(make) => return self.make(&make),
            Command::Nothing => {}
            Command::TableMenu => {
                self.show_menu(Thing::Table, self.menu_near);
            }
            Command::TextCommands => self.offer_text_commands(),
            Command::Diagram(act) => return self.in_diagram(act),
            Command::Learn(word) => return Some(Ask::Learn(word)),
            Command::Ignore(word) => self.ignore_word(word),
            Command::Pictures => {
                if self.pictures.is_none() {
                    self.say(
                        lang::terminal::pictures_are_drawn_in_ghostty_and().to_owned(),
                        false,
                    );
                }
                self.show_pictures = !self.show_pictures;
                self.forget_drawn();
            }
            Command::Mouse => {
                self.mouse_on = !self.mouse_on;
                let now = if self.mouse_on {
                    lang::terminal::the_mouse_works_the_page_again()
                } else {
                    lang::terminal::the_mouse_selects_text_now_press()
                };
                self.say(now.to_owned(), false);
            }
            Command::Menu => self.open_menu(),
            Command::Commands => self.offer_commands(),
            Command::Help => {
                self.help = true;
                self.help_top = 0;
            }
            Command::Quit => return Some(Ask::Quit),
        }
        None
    }

    fn begin_line(&mut self, to: To) {
        self.begin_line_in(to, None);
    }

    /// A line at the foot, for something that is to be in `folder` whatever place is on show.
    pub(super) fn begin_line_in(&mut self, to: To, folder: Option<PathBuf>) {
        self.typing = Some((to, Input::default()));
        self.line_in = folder;
    }

    /// `on`, if it is a note that is there. What it is instead is said.
    pub(super) fn a_note(&mut self, on: Option<PathBuf>) -> Option<PathBuf> {
        let rel = on?;
        if self.has(&rel) {
            return Some(rel);
        }
        let said = if self.ready_made(&rel).is_some() {
            lang::templates::ready_made_until_changed()
        } else if self.binned(&rel).is_some() {
            lang::terminal::that_is_in_the_trash()
        } else if self.saved(&rel).is_some() {
            lang::terminal::that_is_for_a_note_and()
        } else {
            lang::terminal::nothing_is_written_here_yet_press()
        };
        self.say(said.to_owned(), false);
        None
    }

    /// Whether the note's title can be changed. A daily note's is its date.
    pub(super) fn can_rename(&self, note: &Path) -> bool {
        vault::follows_title(self.kinds(), note) || template::is_template(&self.templates, note)
    }

    /// The folders that notes of a kind of their own are in.
    pub(super) fn kinds(&self) -> library::Places<'_> {
        library::Places {
            daily: &self.daily,
            templates: &self.templates,
            ..library::Places::default()
        }
    }

    // ----- Every command ---------------------------------------------------------------------

    /// The commands that can be used now, in the order the app's palette has them. The names
    /// are its own. Those that only a terminal has are at the end.
    fn commands(&self) -> Vec<Named> {
        use Command as Do;
        // What is done to several is done to those that are selected.
        let notes = self.notes_on_show();
        let note = notes
            .first()
            .filter(|_| notes.len() == 1 && !self.has_selected());
        let (is_note, are_notes) = (note.is_some(), !notes.is_empty());
        let pinned = notes.iter().all(|rel| self.is_pinned(rel));
        let is_template = note
            .as_ref()
            .is_some_and(|rel| template::is_template(&self.templates, rel));
        let link = self.shown.as_ref().and_then(|shown| self.saved(&shown.rel));
        let is_day = self.shown.is_some() && self.place != Place::Trash && link.is_none();
        let (can_fold, can_open) = self.can_fold();
        let (undo, redo) = self.step_names();
        let empty_days = self.empty_days();
        let days_in_all = self.settings.days_in_all_notes;
        let about = self.info_note().is_some();
        let version = self.past.change().is_some();
        let (comparing, conflict) = (self.comparing(), self.past.copy().is_some());
        let tag = self.shown_tag();
        let folder = self.place.folder().map(Path::to_path_buf);
        let is_todo = self.place == Place::Todo;
        let on_todo = |key, other| if is_todo { key } else { other };
        // `D` goes from each way of showing the todos to the next.
        let view = self.todo_view();
        let key_to = |from| if view == Some(from) { "D" } else { "" };
        let is_board = self.shows_notes_as_board();
        let customise = if matches!(self.place, Place::Collection(_)) {
            lang::links::customise_collection()
        } else {
            lang::common::customise_folder()
        };
        let all = [
            (true, lang::common::new_note(), "n", Do::NewNote),
            (
                true,
                lang::common::new_folder(),
                "",
                Do::NewFolder(PathBuf::new(), None),
            ),
            (
                true,
                lang::common::new_note_from_template(),
                "N",
                Do::ChooseTemplate,
            ),
            (true, lang::common::new_template(), "", Do::NewTemplate),
            (
                true,
                lang::common::manage_templates(),
                "",
                Do::Settings(Pane::Templates),
            ),
            (
                is_note && !is_template,
                lang::common::save_note_as_template(),
                "",
                Do::SaveAsTemplate,
            ),
            (
                true,
                lang::commands::new_template_for_daily_notes(),
                "",
                Do::Settle(Act::DailyTemplate),
            ),
            (
                folder.is_some(),
                customise,
                "",
                Do::Customise(folder.unwrap_or_default()),
            ),
            (
                tag.is_some(),
                lang::common::rename_tag(),
                "",
                Do::RenameTag(tag.clone().unwrap_or_default()),
            ),
            (
                tag.is_some(),
                lang::common::remove_tag(),
                "",
                Do::RemoveTag(tag.unwrap_or_default()),
            ),
            (
                true,
                lang::commands::go_to_today(),
                "1",
                Do::Go(Place::Today),
            ),
            (
                true,
                lang::commands::show_daily_notes_as_a_calendar(),
                on_todo("", "D"),
                Do::ShowDays,
            ),
            (
                true,
                lang::commands::show_daily_notes_by_week(),
                "",
                Do::DaysByWeek(true),
            ),
            (
                true,
                lang::commands::show_daily_notes_by_month(),
                "",
                Do::DaysByWeek(false),
            ),
            (
                true,
                if days_in_all {
                    lang::commands::leave_daily_notes_out_of_all()
                } else {
                    lang::commands::show_daily_notes_in_all_notes()
                },
                if self.place == Place::All { "c" } else { "" },
                Do::Set(Setting::DaysInAllNotes(!days_in_all)),
            ),
            (
                empty_days.is_some(),
                if empty_days == Some(true) {
                    lang::commands::hide_empty_daily_notes()
                } else {
                    lang::commands::show_empty_daily_notes()
                },
                "c",
                Do::Set(Setting::ShowEmptyDays(empty_days == Some(false))),
            ),
            (true, lang::common::previous_day(), "[", Do::PreviousDay),
            (true, lang::common::next_day(), "]", Do::NextDay),
            (
                true,
                lang::commands::show_or_hide_sidebar(),
                "b",
                Do::ToggleSidebar,
            ),
            (
                true,
                lang::commands::show_or_hide_note_list(),
                "v",
                Do::ToggleList,
            ),
            (
                true,
                lang::commands::enter_or_exit_focus_mode(),
                "z",
                Do::ToggleFocus,
            ),
            (
                true,
                lang::commands::toggle_typewriter_scrolling(),
                "",
                self.toggle_typewriter(),
            ),
            (
                true,
                lang::commands::toggle_dimming_of_other_paragraphs(),
                "",
                self.toggle_dimming(),
            ),
            (
                about,
                lang::commands::show_or_hide_note_info(),
                "i",
                Do::NoteInfo,
            ),
            (
                about,
                lang::common::show_earlier_versions(),
                "",
                Do::ShowHistory,
            ),
            (
                version && !comparing,
                lang::commands::open_comparison_with_version(),
                "↩",
                Do::OpenComparison,
            ),
            (
                comparing,
                lang::commands::close_comparison(),
                "esc",
                Do::CloseComparison,
            ),
            (
                version,
                lang::commands::show_newer_version(),
                "↑",
                Do::NewerVersion,
            ),
            (
                version,
                lang::commands::show_older_version(),
                "↓",
                Do::OlderVersion,
            ),
            (
                version && self.past.is_since(),
                lang::commands::compare_this_change(),
                "←",
                Do::SinceThen(false),
            ),
            (
                version && !self.past.is_since(),
                lang::commands::compare_since_then(),
                "→",
                Do::SinceThen(true),
            ),
            (
                version,
                lang::commands::restore_version(),
                "r",
                Do::RestoreVersion,
            ),
            (
                version || conflict,
                lang::commands::copy_version(),
                "c",
                Do::CopyVersion,
            ),
            (
                !conflict && self.conflict().is_some(),
                lang::commands::compare_conflict_copy(),
                "",
                Do::CompareConflict,
            ),
            (
                conflict,
                lang::common::keep_this_note(),
                "n",
                Do::KeepThisNote,
            ),
            (
                conflict,
                lang::common::use_my_version(),
                "m",
                Do::UseMyVersion,
            ),
            (
                about,
                lang::common::clear_this_notes_history(),
                "",
                Do::ClearHistory { every: false },
            ),
            (
                true,
                lang::commands::clear_the_history_of_every_note(),
                "",
                Do::ClearHistory { every: true },
            ),
            (
                true,
                lang::common::highlight_colour(),
                "",
                Do::HighlightColours,
            ),
            (
                self.shown.is_some(),
                lang::common::deselect_note(),
                "esc",
                Do::Deselect,
            ),
            (
                true,
                lang::commands::go_to_sidebar(),
                "",
                Do::Turn(Column::Sidebar),
            ),
            (
                true,
                lang::commands::go_to_note_list(),
                "",
                Do::Turn(Column::List),
            ),
            (
                self.shown.is_some(),
                lang::commands::go_to_note(),
                "",
                Do::Turn(Column::Note),
            ),
            (
                true,
                lang::commands::show_all_notes(),
                "3",
                Do::Go(Place::All),
            ),
            (
                true,
                lang::commands::show_inbox(),
                "",
                Do::Go(Place::inbox()),
            ),
            (true, lang::common::search_all_notes(), "/", Do::Search),
            (
                self.shown.is_some(),
                lang::common::find_in_note(),
                "⌃F",
                Do::Find,
            ),
            (
                is_day,
                lang::commands::find_and_replace_in_note(),
                "",
                Do::Replace,
            ),
            (
                is_day,
                lang::common::switch_between_edit_and_read(),
                "e",
                Do::Edit,
            ),
            (
                self.words_to_keep().is_some(),
                lang::commands::keep_this_search(),
                "⌃S",
                Do::KeepSearch,
            ),
            (can_fold, lang::common::fold_heading(), "", Do::Fold(true)),
            (
                can_open,
                lang::common::unfold_heading(),
                "",
                Do::Fold(false),
            ),
            (
                can_fold,
                lang::commands::fold_all_headings(),
                "",
                Do::FoldAll(true),
            ),
            (
                can_open,
                lang::commands::unfold_all_headings(),
                "",
                Do::FoldAll(false),
            ),
            (
                is_note && self.has_clipboard,
                lang::common::copy_with_formatting(),
                "",
                Do::CopyFormatted,
            ),
            (about, Kind::Html.label(), "", Do::Export(Kind::Html)),
            (about, Kind::Pdf.label(), "", Do::Export(Kind::Pdf)),
            (about, Kind::Word.label(), "", Do::Export(Kind::Word)),
            (true, lang::common::quick_capture(), "a", Do::QuickCapture),
            (true, lang::commands::show_todo(), "2", Do::Go(Place::Todo)),
            (
                view != Some(TodoView::Calendar),
                lang::commands::show_todos_as_a_calendar(),
                key_to(TodoView::List),
                Do::TodosAs(TodoView::Calendar),
            ),
            (
                true,
                lang::commands::show_todos_by_week(),
                "",
                Do::TodosByWeek(true),
            ),
            (
                true,
                lang::commands::show_todos_by_month(),
                "",
                Do::TodosByWeek(false),
            ),
            (
                view != Some(TodoView::Board),
                lang::commands::show_todos_as_a_board(),
                key_to(TodoView::Calendar),
                Do::TodosAs(TodoView::Board),
            ),
            (
                view != Some(TodoView::List),
                lang::commands::show_todos_as_a_list(),
                key_to(TodoView::Board),
                Do::TodosAs(TodoView::List),
            ),
            (
                true,
                lang::commands::filter_todos(),
                on_todo("f", ""),
                Do::FilterTodos,
            ),
            (
                self.settings.todo_scope() != TodoScope::All,
                lang::commands::show_all_todos(),
                "",
                Do::ShowTodosIn(TodoScope::All),
            ),
            (
                self.board_place().is_some() && self.query.is_empty(),
                if is_board {
                    lang::board::show_notes_as_a_list()
                } else {
                    lang::board::show_notes_as_a_board()
                },
                "B",
                Do::NotesAsBoard,
            ),
            (is_board, lang::board::new_column(), "+", Do::NewColumn),
            (true, lang::common::show_links(), "4", Do::Go(Place::Links)),
            (true, lang::common::add_a_link(), "u", Do::AddLink),
            (
                true,
                lang::common::save_from_your_browser(),
                "",
                Do::Settle(Act::Bookmark),
            ),
            (
                !self.is_checking(),
                lang::common::check_for_dead_links(),
                "",
                Do::CheckLinks,
            ),
            (
                self.is_checking(),
                lang::links::stop_checking_links(),
                "",
                Do::StopChecking,
            ),
            (true, lang::commands::explore_notes(), "5", Do::Explore),
            (
                is_note,
                lang::commands::explore_links_of_note(),
                "",
                Do::ExploreNote,
            ),
            (
                is_note,
                lang::mentions::link_mentions(),
                "",
                Do::LinkMentions,
            ),
            (
                is_note && !is_template,
                lang::moving_text::merge_into(),
                "",
                Do::MergeInto,
            ),
            (true, lang::common::add_a_todo(), "t", Do::AddTodo),
            (
                are_notes,
                lang::commands::pin_or_unpin_note(),
                "",
                Do::Pin(!pinned),
            ),
            (
                note.as_ref().is_some_and(|rel| self.can_rename(rel)),
                lang::common::rename_note(),
                "r",
                Do::Rename,
            ),
            (are_notes, lang::common::duplicate_note(), "", Do::Duplicate),
            (are_notes, lang::common::add_tag(), "#", Do::Tags),
            (
                self.can_sort_notes(),
                lang::commands::sort_notes_by_date_edited(),
                "",
                Do::SortBy(SortBy::Edited),
            ),
            (
                self.can_sort_notes(),
                lang::commands::sort_notes_by_date_created(),
                "",
                Do::SortBy(SortBy::Created),
            ),
            (
                self.can_sort_notes(),
                lang::commands::sort_notes_by_name(),
                "",
                Do::SortBy(SortBy::Title),
            ),
            (
                are_notes,
                lang::commands::move_note_to_trash(),
                "⌫",
                Do::MoveToTrash,
            ),
            (true, lang::commands::show_trash(), "", Do::Go(Place::Trash)),
            (
                !self.trash.is_empty(),
                lang::common::empty_trash(),
                "",
                Do::EmptyTrash,
            ),
            (true, lang::commands::open_markdown_file(), "", Do::OpenPath),
            (
                self.file.is_some(),
                lang::opening::add_to_inbox(),
                "",
                Do::AddFileToInbox,
            ),
            (
                true,
                lang::common::import_from_bear(),
                "",
                Do::Import(ImportKind::Bear),
            ),
            (
                true,
                lang::common::import_links(),
                "",
                Do::Import(ImportKind::Links),
            ),
            (
                true,
                lang::common::settings(),
                ",",
                Do::Settings(Pane::default()),
            ),
        ];
        let own = [
            (
                !self.recent.is_empty(),
                lang::menus::open_recent(),
                "",
                Do::OpenRecent,
            ),
            (
                self.file.is_some(),
                lang::terminal::close_the_file(),
                "esc",
                Do::CloseFile,
            ),
            (
                self.saved_last.is_some(),
                lang::terminal::show_last_export_in_finder(),
                "",
                Do::ShowSaved,
            ),
            (
                matches!(
                    self.chosen_mark().map(|mark| &mark.goes),
                    Some(Goes::Diagram(_))
                ),
                lang::terminal::edit_diagram(),
                "↩",
                Do::Diagram(Drawing::Open),
            ),
            (
                link.is_some_and(|link| !link.cloud),
                lang::terminal::details_of_this_link(),
                "i",
                Do::Details,
            ),
            (
                link.is_some_and(link::can_be_read),
                lang::terminal::read_this_page(),
                "e",
                Do::Read,
            ),
            (
                link.is_some_and(|link| link.page.minutes.is_some()),
                lang::terminal::highlight_in_this_page(),
                "=",
                Do::Highlight,
            ),
            (
                self.shown.is_some() && self.place != Place::Trash,
                lang::terminal::open_in_russ_md_command(),
                "o",
                Do::Open,
            ),
            (
                is_day,
                lang::terminal::edit_in_your_own_editor(),
                "E",
                Do::EditElsewhere,
            ),
            (
                is_note,
                lang::terminal::show_what_links_here(),
                "L",
                Do::LinksHere,
            ),
            (
                self.pictures.is_some(),
                lang::terminal::show_or_hide_pictures(),
                "p",
                Do::Pictures,
            ),
            (
                true,
                lang::terminal::give_the_mouse_up_or_take(),
                "m",
                Do::Mouse,
            ),
            (
                self.can_order(),
                lang::terminal::sort_this_list(),
                "S",
                Do::Sort,
            ),
            (
                are_notes && self.can_order(),
                lang::terminal::select_or_deselect_this_note(),
                "x",
                Do::Select,
            ),
            (
                are_notes && self.can_order(),
                lang::common::select_all(),
                "⌃A",
                Do::SelectAll,
            ),
            (
                !self.settings.searches.is_empty(),
                lang::terminal::next_kept_search(),
                "s",
                Do::NextSearch,
            ),
            (true, lang::common::keyboard_shortcuts(), "?", Do::Help),
            (true, lang::common::quit_russ_md(), "q", Do::Quit),
        ];
        let usable = |all: Vec<(bool, &'static str, &'static str, Command)>| {
            all.into_iter()
                .filter(|(usable, _, _, command)| {
                    *usable && (self.file.is_none() || command.is_for_a_file())
                })
                .map(|(_, name, key, command)| (name.to_owned(), key, command))
        };
        let steps = [
            undo.map(|step| (lang::terminal::undo_step(step), "⌃Z", Do::Undo)),
            redo.map(|step| (lang::terminal::redo_step(step), "⌃Y", Do::Redo)),
        ];
        let library = self.found.as_ref().map(|found| &found.library);
        let templates = library
            .into_iter()
            .flat_map(|library| self.settings.templates(library))
            .map(|template| {
                let name = lang::commands::new_note_from_template(&template.name);
                (name, "", Do::FromTemplate(template.rel))
            });
        let searches = self.settings.searches.iter().map(|search| {
            let name = lang::commands::search(&search.name);
            (name, "", Do::Go(Place::Search(search.words.clone())))
        });
        usable(all.into())
            .chain(steps.into_iter().flatten())
            .chain(usable(own.into()))
            .chain(templates)
            .chain(searches)
            .collect()
    }

    fn offer_commands(&mut self) {
        let offer = |(name, key, command)| Offer::new(name, key, Choice::Do(command));
        let all = self.commands().into_iter().map(offer).collect();
        let what = For::Commands {
            all,
            on: self.on_show(),
        };
        let title = lang::commands::commands().to_owned();
        self.picker = Some(Picker::new(title, what, self.today));
    }

    /// Offers every command for the text of the note that is written in, by its name in the
    /// app and in the app's order.
    fn offer_text_commands(&mut self) {
        let can_move = self.can_move_selected();
        let Some(editor) = &mut self.editor else {
            return;
        };
        let in_table = editor.is_in_table();
        let in_diagram = editor.diagram_here().is_some();
        let text = |name: &str, make| {
            let command = Command::Text(make);
            Offer::new(name.to_owned(), "", Choice::Do(command))
        };
        let mut all = vec![
            Offer::new(
                lang::common::find_in_note().to_owned(),
                "⌃F",
                Choice::Do(Command::Find),
            ),
            Offer::new(
                lang::commands::find_and_replace_in_note().to_owned(),
                "",
                Choice::Do(Command::Replace),
            ),
            text(lang::common::bold(), Make::Emphasis(Emphasis::Bold)),
            text(lang::common::italic(), Make::Emphasis(Emphasis::Italic)),
            text(
                lang::common::highlight(),
                Make::Emphasis(Emphasis::Highlight),
            ),
            Offer::new(
                lang::common::highlight_colour().to_owned(),
                "▸",
                Choice::Do(Command::HighlightColours),
            ),
            text(
                lang::common::strikethrough(),
                Make::Emphasis(Emphasis::Strike),
            ),
            text(lang::common::code(), Make::Emphasis(Emphasis::Code)),
            text(lang::common::link(), Make::Link),
            text(lang::common::remove_link(), Make::Unlink),
            text(lang::common::heading_1(), Make::Block(Block::Heading(1))),
            text(lang::common::heading_2(), Make::Block(Block::Heading(2))),
            text(lang::common::heading_3(), Make::Block(Block::Heading(3))),
            text(lang::common::bulleted_list(), Make::Block(Block::Bulleted)),
            text(lang::common::numbered_list(), Make::Block(Block::Numbered)),
            text(lang::common::toggle_todo(), Make::Task),
            text(lang::common::quotation(), Make::Block(Block::Quotation)),
        ];
        if !in_table {
            all.push(text(lang::common::insert_table(), Make::Table));
            all.push(text(lang::common::convert_to_table(), Make::ToTable));
        }
        all.extend([
            text(
                lang::commands::insert_flowchart(),
                Make::Diagram(Family::Flowchart),
            ),
            text(
                lang::commands::insert_sequence_diagram(),
                Make::Diagram(Family::Sequence),
            ),
            text(
                lang::commands::insert_state_diagram(),
                Make::Diagram(Family::State),
            ),
            text(
                lang::commands::insert_class_diagram(),
                Make::Diagram(Family::Class),
            ),
            text(
                lang::commands::insert_entity_relationship_diagram(),
                Make::Diagram(Family::Entity),
            ),
            text(
                lang::commands::insert_mind_map(),
                Make::Diagram(Family::MindMap),
            ),
            text(
                lang::commands::insert_note_callout(),
                Make::Callout(Callout::Note),
            ),
            text(
                lang::commands::insert_tip_callout(),
                Make::Callout(Callout::Tip),
            ),
            text(
                lang::commands::insert_important_callout(),
                Make::Callout(Callout::Important),
            ),
            text(
                lang::commands::insert_warning_callout(),
                Make::Callout(Callout::Warning),
            ),
            text(
                lang::commands::insert_caution_callout(),
                Make::Callout(Callout::Caution),
            ),
        ]);
        if in_table {
            let named = IN_TABLE.into_iter().flatten();
            all.extend(named.map(|(_, name, command)| text(name, Make::InTable(*command))));
        }
        let named = |name: &str, command| Offer::new(name.to_owned(), "", Choice::Do(command));
        if in_diagram {
            let name = lang::terminal::edit_diagram();
            all.push(named(name, Command::Diagram(Drawing::Open)));
        }
        let info = lang::commands::show_or_hide_note_info();
        let versions = lang::common::show_earlier_versions();
        all.extend([
            named(info, Command::NoteInfo),
            named(versions, Command::ShowHistory),
        ]);
        if self.has_clipboard {
            all.push(text(
                lang::common::paste_with_formatting(),
                Make::PasteFormatted,
            ));
        }
        all.extend([
            text(lang::common::add_image_or_file(), Make::File),
            text(lang::common::add_image_from_address(), Make::Image),
        ]);
        if can_move {
            let name = lang::moving_text::move_to_new_note();
            all.push(named(name, Command::MoveToNewNote));
        }
        for (name, does) in [
            (
                lang::commands::toggle_typewriter_scrolling(),
                self.toggle_typewriter(),
            ),
            (
                lang::commands::toggle_dimming_of_other_paragraphs(),
                self.toggle_dimming(),
            ),
        ] {
            all.push(Offer::new(name.to_owned(), "", Choice::Do(does)));
        }
        let what = For::Commands { all, on: None };
        let title = lang::commands::commands().to_owned();
        self.picker = Some(Picker::new(title, what, self.today));
    }

    /// What keeps the line that is written at the middle of the page, or no longer does.
    fn toggle_typewriter(&self) -> Command {
        Command::Set(Setting::changed(&self.settings, |settings| {
            settings.typewriter = !settings.typewriter;
        }))
    }

    /// What fades the paragraphs that are not being written, or no longer does.
    fn toggle_dimming(&self) -> Command {
        Command::Set(Setting::changed(&self.settings, |settings| {
            settings.dim_paragraphs = !settings.dim_paragraphs;
        }))
    }

    /// Opens the menu of what is at the caret, by `near` or by the caret.
    pub(super) fn open_text_menu(&mut self, near: Option<Rect>) {
        let near = near.or_else(|| self.editor.as_ref()?.caret_spot());
        self.show_menu(Thing::Text, near);
    }

    /// The menu of the text: what a misspelt word may be, and the rest as in the app.
    fn text_menu(&mut self) -> Vec<Offer> {
        let word = self.misspelt_here();
        let guess = self.guesses;
        let can_move = self.can_move_selected();
        let Some(editor) = &mut self.editor else {
            return Vec::new();
        };
        let item = |name: &str, key, command| Offer::new(name.to_owned(), key, Choice::Do(command));
        let text = |name: &str, key, make| item(name, key, Command::Text(make));
        let mut menu = Vec::new();
        if let Some((at, word)) = word {
            let guesses = guess(&word);
            if guesses.is_empty() {
                let none = item(lang::common::no_guesses_found(), "", Command::Nothing);
                menu.push(none.usable(false));
            }
            for guess in guesses {
                let make = Make::Correct(at.clone(), guess.clone());
                menu.push(text(&guess, "", make));
            }
            menu.extend([
                Offer::rule(),
                item(
                    lang::common::learn_spelling(),
                    "",
                    Command::Learn(word.clone()),
                ),
                item(lang::common::ignore_spelling(), "", Command::Ignore(word)),
                Offer::rule(),
            ]);
        }
        if editor.is_in_table() {
            menu.push(item(lang::common::table(), "▸", Command::TableMenu));
            menu.push(Offer::rule());
        }
        if editor.diagram_here().is_some() {
            let name = lang::terminal::edit_diagram();
            menu.push(item(name, "", Command::Diagram(Drawing::Open)));
            menu.push(Offer::rule());
        }
        let selected = editor.is_selecting();
        menu.extend([
            text(lang::common::cut(), "⌃X", Make::Cut).usable(selected),
            text(lang::common::copy(), "⌃C", Make::Copy).usable(selected),
            text(
                lang::common::copy_with_formatting(),
                "",
                Make::CopyFormatted,
            )
            .usable(selected && self.has_clipboard),
            text(lang::common::paste(), "⌃V", Make::Paste),
            text(
                lang::common::paste_with_formatting(),
                "",
                Make::PasteFormatted,
            )
            .usable(self.has_clipboard),
            Offer::rule(),
            text(lang::common::select_all(), "", Make::SelectAll),
            Offer::rule(),
        ]);
        if can_move {
            let name = lang::moving_text::move_to_new_note();
            menu.push(item(name, "", Command::MoveToNewNote));
            menu.push(Offer::rule());
        }
        menu.extend([item(
            lang::commands::commands_dots(),
            ":",
            Command::TextCommands,
        )]);
        menu
    }

    /// The Table menu, item for item the app's.
    fn table_menu() -> Vec<Offer> {
        let mut menu = Vec::new();
        for group in IN_TABLE {
            if !menu.is_empty() {
                menu.push(Offer::rule());
            }
            menu.extend(group.iter().map(|(name, _, command)| {
                let make = Make::InTable(*command);
                Offer::new((*name).to_owned(), "", Choice::Do(Command::Text(make)))
            }));
        }
        menu
    }

    // ----- The menu of a thing ---------------------------------------------------------------

    /// Opens the menu of what is chosen where the keyboard is, beside it.
    fn open_menu(&mut self) {
        let (what, spot) = match self.column {
            Column::Sidebar => {
                let place = self.place.clone();
                (Some(Thing::Place(place.clone())), Spot::Place(place))
            }
            Column::Note if self.calendar_kind().is_some() => match self.calendar_menu() {
                Some((thing, spot)) => (Some(thing), spot),
                None => (None, Spot::Search),
            },
            Column::Note if self.is_on_board() => match self.card_menu() {
                Some((thing, spot)) => (Some(thing), spot),
                None => (None, Spot::Search),
            },
            Column::Note if self.is_on_note_board() => {
                let (thing, spot) = self.note_board_menu();
                (Some(thing), spot)
            }
            Column::Note if self.is_exploring() => {
                (self.explored().map(Thing::File), self.explored_spot())
            }
            Column::List if self.unchosen => (None, Spot::Search),
            Column::List if self.place == Place::Todo => {
                let todo = self.chosen_todo().map(|_| Thing::Todo);
                (todo, Spot::Row(self.row))
            }
            Column::List => (self.on_show().map(Thing::File), Spot::Hit(self.hit)),
            Column::Note => (self.on_show().map(Thing::File), Spot::Column(Column::Note)),
        };
        let near = self.spot_of(&spot);
        // A menu of the note is under the line that names it, and not under the whole of it.
        let near = near.map(|area| Rect {
            height: if spot == Spot::Column(Column::Note) {
                1
            } else {
                area.height
            },
            ..area
        });
        if !what.is_some_and(|what| self.show_menu(what, near)) {
            self.say(
                lang::terminal::there_is_no_menu_for_this().to_owned(),
                false,
            );
        }
    }

    /// Where something was last drawn.
    pub(super) fn spot_of(&self, spot: &Spot) -> Option<Rect> {
        let mut spots = self.spots.iter();
        spots
            .find(|(_, drawn)| drawn == spot)
            .map(|(area, _)| *area)
    }

    /// Opens the menu of a thing by `near`. `false` if it has none.
    pub(super) fn show_menu(&mut self, what: Thing, near: Option<Rect>) -> bool {
        let (title, offers, on) = match what {
            Thing::Todo => (String::new(), self.todo_menu(), None),
            Thing::Text => (String::new(), self.text_menu(), None),
            Thing::Table => (String::new(), App::table_menu(), None),
            Thing::Diagram => (String::new(), self.board_menu(), None),
            Thing::List => (String::new(), self.sort_menu(), None),
            Thing::Lane(at) => (String::new(), self.note_lane_menu(at), None),
            Thing::File(rel) if self.is_selected(&rel) && self.has_selected() => {
                let notes = self.all_selected();
                let title = lang::common::notes(notes.len());
                (title, self.notes_menu(&notes), Some(rel))
            }
            Thing::Place(place) => {
                let on = place.folder().map(Path::to_path_buf);
                (String::new(), self.place_menu(&place), on)
            }
            Thing::File(rel) => (self.title_of(&rel), self.file_menu(&rel), Some(rel)),
        };
        if offers.is_empty() {
            return false;
        }
        let mut picker = Picker::new(title, For::Menu { all: offers, on }, self.today);
        picker.near = near;
        self.picker = Some(picker);
        true
    }

    /// The menu of a note, a saved page or something in the Trash, in the app's order. What
    /// the app has besides is in section 11 of the guide (`docs/development/ux.md`).
    fn file_menu(&self, rel: &Path) -> Vec<Offer> {
        use Command as Do;
        let item = |name: &str, key, command| Offer::new(name.to_owned(), key, Choice::Do(command));
        if self.file.is_some() {
            return App::outside_menu();
        }
        if self.binned(rel).is_some() {
            return vec![
                item(lang::common::put_back(), "", Do::PutBack),
                Offer::rule(),
                item(lang::trash::delete_now_dots(), "⌫", Do::DeleteNow),
            ];
        }
        let last = [
            item(lang::common::show_in_finder(), "", Do::ShowInFinder),
            Offer::rule(),
            item(lang::common::move_to_trash(), "⌫", Do::MoveToTrash),
        ];
        if self.saved(rel).is_some() {
            let mut menu = self.link_menu(rel);
            menu.extend(last);
            return menu;
        }
        if !self.has(rel) {
            return Vec::new();
        }
        let pinned = self.is_pinned(rel);
        let pin = if pinned {
            lang::common::unpin_note()
        } else {
            lang::common::pin_note()
        };
        let is_template = template::is_template(&self.templates, rel);
        let template = if is_template {
            let begin = Do::FromTemplate(rel.to_path_buf());
            item(lang::folders::new_note_from_this(), "", begin)
        } else {
            item(lang::folders::save_as_template(), "", Do::SaveAsTemplate)
        };
        let mut menu = vec![
            item(lang::terminal::open_in_russ_md_command(), "o", Do::Open),
            Offer::rule(),
            item(pin, "", Do::Pin(!pinned)),
            Offer::rule(),
            item(lang::common::rename(), "r", Do::Rename).usable(self.can_rename(rel)),
            item(lang::common::duplicate(), "", Do::Duplicate),
            template,
            item(lang::common::move_to(), "▸", Do::MoveTo),
        ];
        if !is_template {
            menu.push(item(lang::moving_text::merge_into(), "", Do::MergeInto));
        }
        menu.extend([item(lang::common::tags(), "#", Do::Tags)]);
        menu.extend(self.status_in_menu());
        menu.extend([
            Offer::rule(),
            item(lang::folders::explore_links(), "", Do::ExploreNote),
            item(lang::mentions::link_mentions(), "", Do::LinkMentions),
            item(lang::folders::copy_link(), "", Do::CopyLink),
        ]);
        if self.has_clipboard {
            menu.push(item(
                lang::common::copy_with_formatting(),
                "",
                Do::CopyFormatted,
            ));
        }
        let conflict = vault::conflict_original(rel).filter(|note| self.has(note));
        if conflict.is_some() {
            let compare = lang::folders::compare_with_original();
            menu.insert(menu.len() - 1, item(compare, "", Do::CompareConflict));
        }
        let [finder, rule, trash] = last;
        menu.push(finder);
        // Both are of the note that is shown, and the menu can be of another.
        if self.info_note() == Some(rel) {
            let info = if self.info_has_keys() {
                lang::notes::hide_note_info()
            } else {
                lang::notes::show_note_info()
            };
            menu.push(Offer::rule());
            menu.push(item(info, "i", Do::NoteInfo));
            let versions = lang::common::show_earlier_versions();
            menu.push(item(versions, "", Do::ShowHistory));
            menu.push(Offer::rule());
            let export = |kind: Kind| item(kind.label(), "", Do::Export(kind));
            menu.extend([Kind::Html, Kind::Pdf, Kind::Word].map(export));
        }
        menu.extend([rule, trash]);
        menu
    }

    /// The menu of a saved link, and of its page while that is read, which the app has two
    /// of.
    fn link_menu(&self, rel: &Path) -> Vec<Offer> {
        use Command as Do;
        let item = |name: &str, key, command| Offer::new(name.to_owned(), key, Choice::Do(command));
        let Some(saved) = self.saved(rel) else {
            return Vec::new();
        };
        let mut menu = Vec::new();
        let shown = self.shown.as_ref().map(|shown| shown.rel.as_path());
        let has_text = saved.page.minutes.is_some();
        if self.column == Column::Note && shown == Some(rel) && has_text {
            let mark = if self.is_in_passage() {
                lang::links::remove_highlight()
            } else {
                lang::common::highlight()
            };
            menu.push(item(mark, "=", Do::Highlight));
            menu.push(Offer::rule());
        }
        menu.push(item(lang::links::open_in_browser(), "o", Do::Open));
        if link::can_be_read(saved) {
            menu.push(item(lang::common::read(), "e", Do::Read));
        }
        if !saved.cloud {
            menu.push(item(lang::links::details(), "i", Do::Details));
            menu.push(item(lang::links::copy_address(), "", Do::CopyAddress));
        }
        if self.can_check(saved) {
            let check = if self.dead(saved).is_some() {
                lang::links::check_again()
            } else {
                lang::links::check_whether_it_is_dead()
            };
            menu.push(item(check, "", Do::CheckLink));
        }
        if !saved.cloud {
            menu.push(item(lang::links::fetch_again(), "", Do::FetchAgain));
        }
        if has_text && article::may_be_read(&saved.page.address).is_ok() {
            menu.push(item(lang::links::fetch_text_again(), "", Do::FetchText));
        }
        menu.push(Offer::rule());
        menu.push(item(lang::common::move_to(), "▸", Do::MoveTo));
        menu
    }

    /// The menu of several notes that are selected, in the app's order.
    fn notes_menu(&self, notes: &[PathBuf]) -> Vec<Offer> {
        use Command as Do;
        let item = |name: &str, key, command| Offer::new(name.to_owned(), key, Choice::Do(command));
        // They are unpinned only if all of them are pinned.
        let pinned = notes.iter().all(|rel| self.is_pinned(rel));
        let pin = if pinned {
            lang::folders::unpin_notes()
        } else {
            lang::folders::pin_notes()
        };
        let mut menu = vec![
            item(pin, "", Do::Pin(!pinned)),
            Offer::rule(),
            item(lang::common::duplicate(), "", Do::Duplicate),
            item(lang::common::move_to(), "▸", Do::MoveTo),
            item(lang::common::tags(), "#", Do::Tags),
        ];
        menu.extend(self.status_in_menu());
        menu.push(Offer::rule());
        menu.push(item(lang::common::move_to_trash(), "⌫", Do::MoveToTrash));
        menu
    }

    /// The way to another column of the board, while the notes are one.
    fn status_in_menu(&self) -> Option<Offer> {
        let name = lang::todos::status().to_owned();
        self.shows_notes_as_board()
            .then(|| Offer::new(name, "▸", Choice::Do(Command::Status)))
    }

    /// The notes that the commands are about.
    fn notes_on_show(&self) -> Vec<PathBuf> {
        if self.has_selected() {
            return self.all_selected();
        }
        let shown = self.shown.as_ref().map(|shown| shown.rel.clone());
        let shown = shown.or_else(|| self.note_at_keys());
        shown.filter(|rel| self.has(rel)).into_iter().collect()
    }

    /// The menu of a row of the sidebar.
    fn place_menu(&self, place: &Place) -> Vec<Offer> {
        let item = |name: &str, key, command| Offer::new(name.to_owned(), key, Choice::Do(command));
        match place {
            Place::Trash => {
                let empty = item(lang::common::empty_trash(), "", Command::EmptyTrash);
                vec![empty.usable(!self.trash.is_empty())]
            }
            Place::Tag(key) => vec![
                item(
                    lang::common::rename_tag(),
                    "r",
                    Command::RenameTag(key.clone()),
                ),
                item(
                    lang::common::remove_tag(),
                    "",
                    Command::RemoveTag(key.clone()),
                ),
            ],
            Place::Search(words) => vec![
                item(
                    lang::search::rename(),
                    "r",
                    Command::RenameSearch(words.clone()),
                ),
                item(
                    lang::common::remove(),
                    "",
                    Command::RemoveSearch(words.clone()),
                ),
            ],
            place => match (place.folder(), place.row()) {
                (Some(folder), _) => self.folder_menu(folder),
                (None, Some(row)) => self.row_menu(row),
                (None, None) => Vec::new(),
            },
        }
    }

    /// The menu of the todo that is chosen on the Todo page.
    fn todo_menu(&self) -> Vec<Offer> {
        let Some((rel, todo)) = self.chosen_todo() else {
            return Vec::new();
        };
        let open = if self.todo_view() != Some(TodoView::List) {
            Command::ShowLine(rel, todo.line)
        } else {
            Command::Turn(Column::Note)
        };
        let item = |name: &str, key, command| Offer::new(name.to_owned(), key, Choice::Do(command));
        let tick = if todo.done {
            lang::todos::mark_as_not_done()
        } else {
            lang::common::mark_as_done()
        };
        let mut menu = vec![
            item(tick, "space", Command::Tick),
            item(lang::common::open_note(), "↩", open),
            Offer::rule(),
            item(lang::todos::status(), "▸", Command::Status),
        ];
        if !todo.done {
            menu.push(Offer::rule());
            menu.push(item(lang::terminal::due(), "▸", Command::Due));
        }
        menu
    }
}

/// What a menu is of.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Thing {
    /// A note, a saved page or something in the Trash.
    File(PathBuf),
    /// A row of the sidebar.
    Place(Place),
    /// The todo that is chosen.
    Todo,
    /// The list itself, whose menu is its order.
    List,
    /// A column of the board of notes, by its number.
    Lane(usize),
    /// What is at the caret of the note that is written in, and the table that it is in.
    Text,
    Table,
    /// The part of a diagram that is chosen on its page, or the whole of it.
    Diagram,
}

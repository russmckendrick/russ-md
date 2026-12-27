//! What can be done, by name. A key, the list behind `:` and the menu of a thing all ask for
//! the same [`Command`], so that it is one thing however it is asked for.

use std::path::{Path, PathBuf};

use ratatui::layout::Rect;
use russmd_core::library::INBOX_FOLDER;
use russmd_core::settings::SidebarRow;
use russmd_core::theme::Accent;
use russmd_core::{address, lang, template, vault};

use super::filing::Wanted;
use super::picking::{Choice, For, Offer, Picker};
use super::{App, Ask, Column, Input, Place, Row, Spot, To};
use crate::notes::Job;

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
    /// Pin the note, or let it go.
    Pin(bool),
    Rename,
    Duplicate,
    MoveTo,
    /// Make a folder or a collection in this one, for the saved page if there is one.
    NewFolder(PathBuf, Option<PathBuf>),
    /// Give a folder an icon, a colour and what it is for.
    Customise(PathBuf),
    /// Choose the colour of the icon of a row that is always there, and give it one.
    IconColours(SidebarRow),
    IconColour(SidebarRow, Option<Accent>),
    /// Choose the tags of a note.
    Tags,
    /// Give the tag with this key another name, or take it out of every note.
    RenameTag(String),
    RemoveTag(String),
    CopyLink,
    CopyAddress,
    ShowInFinder,
    MoveToTrash,
    PutBack,
    DeleteNow,
    EmptyTrash,
    Undo,
    Redo,
    LinksHere,
    Pictures,
    Mouse,
    Menu,
    Commands,
    Help,
    Quit,
}

impl Command {
    /// What a letter or a mark asks for, wherever the keyboard is.
    pub(super) fn of_key(key: char) -> Option<Command> {
        Some(match key {
            'n' => Command::NewNote,
            'N' => Command::ChooseTemplate,
            '1' => Command::Go(Place::Today),
            '2' => Command::Go(Place::Todo),
            '3' => Command::Go(Place::All),
            '4' => Command::Go(Place::Links),
            '[' => Command::PreviousDay,
            ']' => Command::NextDay,
            'b' => Command::ToggleSidebar,
            'v' => Command::ToggleList,
            'z' => Command::ToggleFocus,
            '/' => Command::Search,
            's' => Command::NextSearch,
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
            'p' => Command::Pictures,
            'm' => Command::Mouse,
            '.' => Command::Menu,
            ':' => Command::Commands,
            '?' => Command::Help,
            'q' => Command::Quit,
            _ => return None,
        })
    }
}

/// A command in a list, with the key that asks for it too.
type Named = (String, &'static str, Command);

impl App {
    /// What a command is about when nothing else is named: the note that is shown, or what is
    /// of the Trash.
    fn on_show(&self) -> Option<PathBuf> {
        self.shown.as_ref().map(|shown| shown.rel.clone())
    }

    /// Does what a key asks for.
    pub(super) fn run(&mut self, command: Command) -> Option<Ask> {
        let mut on = self.on_show();
        // In the sidebar it is what is chosen there that is given another name.
        if command == Command::Rename && self.column == Column::Sidebar {
            if let Some(tag) = self.shown_tag() {
                return self.run_on(Command::RenameTag(tag), None);
            }
            let folder = self.place.folder();
            let folder = folder.filter(|folder| *folder != Path::new(INBOX_FOLDER));
            on = folder.map(Path::to_path_buf).or(on);
        }
        self.run_on(command, on)
    }

    /// Does a command. `on` is the note, the saved page or the thing in the Trash that it is
    /// about, if it is about one.
    pub(super) fn run_on(&mut self, command: Command, on: Option<PathBuf>) -> Option<Ask> {
        match command {
            Command::NewNote => {
                let folder = self.a_folder(on.as_deref());
                let is_template = folder.as_ref().map_or(self.is_in_templates(), |folder| {
                    template::is_template(&self.templates, folder)
                });
                let to = if is_template { To::Template } else { To::Note };
                self.begin_line_in(to, folder);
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
            Command::PreviousDay => self.other_day(1),
            Command::NextDay => self.other_day(-1),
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
            Command::Edit => return self.write(),
            Command::EditElsewhere => return self.editable().map(Ask::Edit),
            Command::Open => return self.open_elsewhere(on.as_deref()?),
            Command::QuickCapture => self.begin_line(To::Entry),
            Command::AddTodo => self.begin_line(To::Todo),
            Command::AddLink => {
                let folder = self.a_folder(on.as_deref());
                self.begin_line_in(To::Link, folder);
            }
            Command::NewFolder(parent, link) => self.begin_folder(parent, link),
            Command::Customise(folder) => self.customise(folder),
            Command::IconColours(row) => self.offer_colours(row),
            Command::IconColour(row, colour) => {
                return Some(Ask::IconColour(row, colour));
            }
            Command::Tick => return self.tick_chosen(),
            Command::Due => self.offer_days(),
            Command::Pin(pinned) => {
                let notes = vec![self.a_note(on)?];
                return self.file(Wanted::Pin { notes, pinned });
            }
            Command::Rename => self.begin_name(on),
            Command::Duplicate => {
                let notes = vec![self.a_note(on)?];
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
            Command::CopyAddress => {
                let address = self.saved(&on?)?.page.address.clone();
                self.copied = Some(address);
                self.say(lang::common::copied().to_owned(), false);
            }
            Command::ShowInFinder => return on.map(Ask::Reveal),
            Command::MoveToTrash => {
                if let Some(folder) = self.a_folder(on.as_deref()) {
                    return self.file(Wanted::Job(Job::TrashFolder { folder }));
                }
                // A saved page goes there as a note does.
                let page = on.clone().filter(|rel| self.saved(rel).is_some());
                let notes = vec![page.or_else(|| self.a_note(on))?];
                return self.file(Wanted::Job(Job::Trash { notes }));
            }
            Command::PutBack => return self.binned(&on?).map(|at| Ask::PutBack(at.entry.clone())),
            Command::DeleteNow => self.ask_to_delete(&on?),
            Command::EmptyTrash => self.ask_to_empty(),
            Command::Undo => return self.file(Wanted::Undo),
            Command::Redo => return self.file(Wanted::Redo),
            Command::LinksHere => self.list_links_here(),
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
        let said = if self.binned(&rel).is_some() {
            lang::terminal::that_is_in_the_trash()
        } else if self.saved(&rel).is_some() {
            lang::terminal::a_saved_page_is_changed_in()
        } else {
            lang::terminal::nothing_is_written_here_yet_press()
        };
        self.say(said.to_owned(), false);
        None
    }

    /// Whether the note's title can be changed. A daily note's is its date.
    pub(super) fn can_rename(&self, note: &Path) -> bool {
        let places = russmd_core::library::Places {
            daily: &self.daily,
            templates: &self.templates,
            ..russmd_core::library::Places::default()
        };
        vault::follows_title(places, note) || template::is_template(&self.templates, note)
    }

    // ----- Every command ---------------------------------------------------------------------

    /// The commands that can be used now, in the order the app's palette has them. The names
    /// are its own. Those that only a terminal has are at the end.
    fn commands(&self) -> Vec<Named> {
        use Command as Do;
        let note = self.on_show().filter(|rel| self.has(rel));
        let is_note = note.is_some();
        let is_template = note
            .as_ref()
            .is_some_and(|rel| template::is_template(&self.templates, rel));
        let is_day = self.shown.is_some() && self.place != Place::Trash;
        let (undo, redo) = self.steps.names();
        let tag = self.shown_tag();
        let folder = self.place.folder().map(Path::to_path_buf);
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
                is_note && !is_template,
                lang::common::save_note_as_template(),
                "",
                Do::SaveAsTemplate,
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
                is_day,
                lang::common::switch_between_edit_and_read(),
                "e",
                Do::Edit,
            ),
            (true, lang::common::quick_capture(), "a", Do::QuickCapture),
            (true, lang::commands::show_todo(), "2", Do::Go(Place::Todo)),
            (true, lang::common::show_links(), "4", Do::Go(Place::Links)),
            (true, lang::common::add_a_link(), "u", Do::AddLink),
            (true, lang::common::add_a_todo(), "t", Do::AddTodo),
            (
                is_note,
                lang::commands::pin_or_unpin_note(),
                "",
                Do::Pin(!note.as_ref().is_some_and(|rel| self.is_pinned(rel))),
            ),
            (
                note.as_ref().is_some_and(|rel| self.can_rename(rel)),
                lang::common::rename_note(),
                "r",
                Do::Rename,
            ),
            (is_note, lang::common::duplicate_note(), "", Do::Duplicate),
            (is_note, lang::common::add_tag(), "#", Do::Tags),
            (
                is_note,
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
        ];
        let own = [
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
                !self.searches.is_empty(),
                lang::terminal::next_kept_search(),
                "s",
                Do::NextSearch,
            ),
            (true, lang::common::keyboard_shortcuts(), "?", Do::Help),
            (true, lang::common::quit_russ_md(), "q", Do::Quit),
        ];
        let usable = |all: Vec<(bool, &'static str, &'static str, Command)>| {
            all.into_iter()
                .filter(|(usable, ..)| *usable)
                .map(|(_, name, key, command)| (name.to_owned(), key, command))
        };
        let steps = [
            undo.map(|step| (lang::terminal::undo_step(step), "⌃Z", Do::Undo)),
            redo.map(|step| (lang::terminal::redo_step(step), "⌃Y", Do::Redo)),
        ];
        let library = self.found.as_ref().map(|found| &found.library);
        let templates = library
            .into_iter()
            .flat_map(|library| template::list(library, &self.templates))
            .map(|template| {
                let name = lang::commands::new_note_from_template(&template.name);
                (name, "", Do::FromTemplate(template.rel))
            });
        let searches = self.searches.iter().map(|search| {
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

    // ----- The menu of a thing ---------------------------------------------------------------

    /// Opens the menu of what is chosen where the keyboard is, beside it.
    fn open_menu(&mut self) {
        let (what, spot) = match self.column {
            Column::Sidebar => {
                let place = self.place.clone();
                (Some(Thing::Place(place.clone())), Spot::Place(place))
            }
            Column::List if self.unchosen => (None, Spot::Search),
            Column::List if self.place == Place::Todo => {
                let row = self.rows.get(self.row);
                let is_item = matches!(row, Some(Row::Item { .. }));
                (is_item.then_some(Thing::Todo), Spot::Row(self.row))
            }
            Column::List => (self.on_show().map(Thing::File), Spot::Hit(self.hit)),
            Column::Note => (self.on_show().map(Thing::File), Spot::Column(Column::Note)),
        };
        let near = self
            .spots
            .iter()
            .find(|(_, drawn)| *drawn == spot)
            .map(|(area, _)| *area);
        // A menu of the note is under the line that names it, and not under the whole of it.
        let near = near.map(|area| Rect {
            height: if self.column == Column::Note {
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

    /// Opens the menu of a thing by `near`. `false` if it has none.
    pub(super) fn show_menu(&mut self, what: Thing, near: Option<Rect>) -> bool {
        let (title, offers, on) = match what {
            Thing::Todo => (String::new(), self.todo_menu(), None),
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
        if self.binned(rel).is_some() {
            return vec![
                item(lang::trash::put_back(), "", Do::PutBack),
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
            let mut menu = vec![
                item(lang::links::open_in_browser(), "o", Do::Open),
                item(lang::links::copy_address(), "", Do::CopyAddress),
                Offer::rule(),
                item(lang::common::move_to(), "▸", Do::MoveTo),
            ];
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
        let template = if template::is_template(&self.templates, rel) {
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
            item(lang::common::tags(), "#", Do::Tags),
            Offer::rule(),
            item(lang::folders::copy_link(), "", Do::CopyLink),
        ];
        menu.extend(last);
        menu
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
            place => match (place.folder(), place.row()) {
                (Some(folder), _) => self.folder_menu(folder),
                (None, Some(row)) => self.row_menu(row),
                (None, None) => Vec::new(),
            },
        }
    }

    /// The menu of the todo that is chosen on the Todo page.
    fn todo_menu(&self) -> Vec<Offer> {
        let Some(Row::Item { item: todo, .. }) = self.rows.get(self.row) else {
            return Vec::new();
        };
        let item = |name: &str, key, command| Offer::new(name.to_owned(), key, Choice::Do(command));
        let tick = if todo.done {
            lang::todos::mark_as_not_done()
        } else {
            lang::common::mark_as_done()
        };
        let mut menu = vec![
            item(tick, "space", Command::Tick),
            item(lang::common::open_note(), "↩", Command::Turn(Column::Note)),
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
}

//! Folders and collections: making, naming, moving and deleting one, what it is given, and
//! the collections that links are in (the plan, sections 3.5, 3.22 and 3.31). The jobs are
//! those of `filing`, as for a note.

use std::path::{Path, PathBuf};

use russmd_core::filing::can_move_folder;
use russmd_core::lang;
use russmd_core::library::{Folder, INBOX_FOLDER, Library, SavedLink};
use russmd_core::link;
use russmd_core::settings::SidebarRow;
use russmd_core::template;
use russmd_core::theme::{Accent, Highlight};

use super::commands::Command;
use super::filing::{Going, Into, Wanted};
use super::form::{Tint, colours};
use super::picking::{Choice, For, Offer, Picker};
use super::{App, Ask, Column, Input, Place, Side, To};
use crate::notes::{Job, Setting};

impl Place {
    /// The folder or the collection that it is.
    pub(super) fn folder(&self) -> Option<&Path> {
        match self {
            Place::Folder(folder) | Place::Collection(folder) => Some(folder),
            _ => None,
        }
    }

    /// Which of the saved pages it is, if it is a place of theirs.
    pub fn links(&self) -> Option<link::Place> {
        match self {
            Place::Links => Some(link::Place::All),
            Place::Unsorted => Some(link::Place::Unsorted),
            Place::DeadLinks => Some(link::Place::Dead),
            Place::Collection(folder) => Some(link::Place::Collection(folder.clone())),
            _ => None,
        }
    }

    /// The row of the sidebar that is always there, whose icon's colour can be chosen.
    pub fn row(&self) -> Option<SidebarRow> {
        match self {
            Place::Today => Some(SidebarRow::Today),
            Place::All => Some(SidebarRow::AllNotes),
            Place::Todo => Some(SidebarRow::Todo),
            Place::Links => Some(SidebarRow::Links),
            Place::Explore => Some(SidebarRow::Explore),
            Place::Folder(folder) if folder == Path::new(INBOX_FOLDER) => Some(SidebarRow::Inbox),
            _ => None,
        }
    }
}

impl App {
    pub(super) fn library(&self) -> Option<&Library> {
        self.found.as_ref().map(|found| &found.library)
    }

    /// Whether it is a collection that links are in.
    pub(super) fn is_collection(&self, rel: &Path) -> bool {
        let library = self.library();
        library.is_some_and(|library| library.collection_at(rel).is_some())
    }

    /// `on`, if it is a folder or a collection.
    pub(super) fn a_folder(&self, on: Option<&Path>) -> Option<PathBuf> {
        let rel = on?;
        let is_there = rel == Path::new(INBOX_FOLDER)
            || self.library()?.has_folder(rel)
            || self.is_collection(rel);
        is_there.then(|| rel.to_path_buf())
    }

    /// Where a folder or a collection is in the sidebar.
    pub(super) fn place_of_folder(&self, folder: &Path) -> Place {
        let links = Path::new(&self.links);
        if folder == links {
            Place::Links
        } else if folder.starts_with(links) && self.is_collection(folder) {
            Place::Collection(folder.to_path_buf())
        } else {
            Place::Folder(folder.to_path_buf())
        }
    }

    /// What the folder on show is for, over what is in it.
    pub fn description(&self) -> Option<&str> {
        let folder = self.place.folder().filter(|_| self.query.is_empty())?;
        self.folders.get(&self.root, folder)?.description.as_deref()
    }

    // ----- The rows of the collections -------------------------------------------------------

    /// Whether a saved page is one of those.
    pub(super) fn is_among(&self, of: &link::Place, saved: &SavedLink) -> bool {
        of.holds(saved, Path::new(&self.links))
            && (*of != link::Place::Dead || self.dead(saved).is_some())
    }

    /// The collections, under Links while that is open, those links that are in none, and
    /// those that are dead.
    pub(super) fn collection_rows(&self, rows: &mut Vec<Side>) {
        let Some(library) = self.library() else {
            return;
        };
        let dead = self.dead_links();
        let has_collections = !library.collections.is_empty();
        if !self.open.contains(&Place::Links) {
            return;
        }
        let counted = |place: &Place| {
            let of = place.links().unwrap_or_default();
            let links = library.links.iter();
            links
                .filter(|link| of.holds(link, Path::new(&self.links)))
                .count()
        };
        for (folder, depth) in Folder::all(&library.collections) {
            // Those in a closed one are not listed, nor what is in them.
            let is_open = |above: &Path| {
                above == Path::new(&self.links)
                    || self.open.contains(&Place::Collection(above.to_path_buf()))
            };
            let mut above = folder.rel.ancestors().skip(1).take(depth);
            if !above.all(is_open) {
                continue;
            }
            let place = Place::Collection(folder.rel.clone());
            rows.push(Side::Place {
                name: folder.name.clone(),
                depth: depth + 1,
                count: Some(counted(&place)).filter(|count| *count > 0),
                open: (!folder.children.is_empty()).then(|| self.open.contains(&place)),
                place,
            });
        }
        let row = |place: Place, name: &str, count: usize| Side::Place {
            place,
            name: name.to_owned(),
            depth: 1,
            count: (count > 0).then_some(count),
            open: None,
        };
        if has_collections {
            let count = counted(&Place::Unsorted);
            rows.push(row(Place::Unsorted, lang::links::unsorted(), count));
        }
        if dead > 0 {
            rows.push(row(Place::DeadLinks, lang::links::dead_links(), dead));
        }
    }

    /// Goes to a folder that is new, with those it is in open, so that it can be seen.
    pub(super) fn show_what_was_made(&mut self) {
        let Some(folder) = self.made_folder.take() else {
            return;
        };
        if self.a_folder(Some(&folder)).is_none() {
            return;
        }
        self.open_to(&folder);
        self.go(self.place_of_folder(&folder), Column::Sidebar);
    }

    /// Opens what a folder is in, in the sidebar.
    fn open_to(&mut self, folder: &Path) {
        for above in folder.ancestors().skip(1) {
            if !above.as_os_str().is_empty() {
                self.open.insert(self.place_of_folder(above));
            }
        }
    }

    // ----- What is done to them --------------------------------------------------------------

    /// The line at the foot for the name of a folder that is to be made in `parent`. `link` is
    /// a saved page that goes in it.
    pub(super) fn begin_folder(&mut self, parent: PathBuf, link: Option<PathBuf>) {
        self.begin_line_in(To::Folder { link }, Some(parent));
    }

    /// What the line for a new folder says.
    pub(super) fn new_folder_label(&self) -> String {
        let parent = self.line_in.clone().unwrap_or_default();
        let name = parent.file_name().unwrap_or_default().to_string_lossy();
        let is_links = parent == Path::new(&self.links);
        if parent.as_os_str().is_empty() {
            lang::common::new_folder().to_owned()
        } else if is_links {
            lang::links::new_collection().to_owned()
        } else if self.is_collection(&parent) {
            lang::terminal::new_collection_in(name)
        } else {
            lang::terminal::new_folder_in(name)
        }
    }

    /// The line at the foot with the name a folder has now.
    pub(super) fn begin_folder_name(&mut self, folder: PathBuf) {
        let mut input = Input::default();
        input.insert(&folder.file_name().unwrap_or_default().to_string_lossy());
        self.typing = Some((To::Name, input));
        self.naming = Some(folder);
    }

    /// Offers everywhere a folder or a collection could go.
    pub(super) fn offer_places(&mut self, folder: PathBuf) {
        let Some(library) = self.library() else {
            return;
        };
        let (top, all) = if self.is_collection(&folder) {
            let top = (PathBuf::from(&self.links), lang::common::links_label());
            (top, &library.collections)
        } else {
            let top = (PathBuf::new(), lang::folders::notes_folder());
            (top, &library.folders)
        };
        let mut all = Into::all(top, all);
        all.retain(|into| can_move_folder(&folder, &into.rel));
        if all.is_empty() {
            self.say(lang::terminal::there_is_nowhere_to_move().to_owned(), false);
            return;
        }
        self.offer_into(Going::Folder(folder), all);
    }

    /// Offers the collections for a saved page: all but the one it is in, and a new one.
    pub(super) fn offer_collections(&mut self, link: PathBuf) {
        let Some(library) = self.library() else {
            return;
        };
        let top = (PathBuf::from(&self.links), lang::links::unsorted());
        let mut all = Into::all(top, &library.collections);
        all.retain(|into| Some(into.rel.as_path()) != link.parent());
        self.offer_into(Going::Link(link), all);
    }

    pub(super) fn offer_into(&mut self, going: Going, all: Vec<Into>) {
        let title = lang::common::move_to().to_owned();
        self.picker = Some(Picker::new(title, For::Into { going, all }, self.today));
    }

    /// Moves something to where was chosen.
    pub(super) fn take_into(&mut self, going: Going, into: PathBuf) -> Option<Ask> {
        let job = match going {
            Going::Notes(notes) => Job::Move {
                notes,
                folder: into,
            },
            Going::Link(link) => Job::Move {
                notes: vec![link],
                folder: into,
            },
            Going::Folder(folder) => {
                // The folder it goes into is opened, so that it can be seen arriving.
                if !into.as_os_str().is_empty() {
                    self.open_to(&into);
                    self.open.insert(self.place_of_folder(&into));
                }
                Job::MoveFolder { folder, into }
            }
        };
        self.file(Wanted::Job(job))
    }

    // ----- The menus -------------------------------------------------------------------------

    /// The menu of a folder or a collection, in the app's order.
    pub(super) fn folder_menu(&self, folder: &Path) -> Vec<Offer> {
        use Command as Do;
        let item = |name: &str, key, command| Offer::new(name.to_owned(), key, Choice::Do(command));
        let is_collection = self.is_collection(folder);
        let mut menu = Vec::new();
        if is_collection {
            menu.push(item(lang::common::add_a_link(), "u", Do::AddLink));
            menu.push(item(
                lang::links::new_collection(),
                "",
                Do::NewFolder(folder.to_path_buf(), None),
            ));
        } else {
            menu.push(item(lang::common::new_note(), "n", Do::NewNote));
            // What is made in the templates' own folder is a template.
            if !template::is_template(&self.templates, folder) {
                let choose = lang::common::new_note_from_template();
                menu.push(item(choose, "N", Do::ChooseTemplate));
            }
            menu.push(item(
                lang::common::new_folder(),
                "",
                Do::NewFolder(folder.to_path_buf(), None),
            ));
        }
        menu.push(Offer::rule());
        let customise = if is_collection {
            lang::links::customise_collection()
        } else {
            lang::common::customise_folder()
        };
        let customise = item(customise, "", Do::Customise(folder.to_path_buf()));
        // The Inbox is always there, by that name.
        if folder == Path::new(INBOX_FOLDER) {
            let colours = Do::IconColours(SidebarRow::Inbox);
            menu.push(customise);
            menu.push(item(lang::notes::icon_colour(), "▸", colours));
            menu.push(item(lang::common::show_in_finder(), "", Do::ShowInFinder));
            return menu;
        }
        menu.extend([
            item(lang::common::rename(), "r", Do::Rename),
            customise,
            item(lang::common::move_to(), "▸", Do::MoveTo),
            item(lang::common::show_in_finder(), "", Do::ShowInFinder),
            Offer::rule(),
            item(lang::common::move_to_trash(), "", Do::MoveToTrash),
        ]);
        menu
    }

    /// The menu of a row that is always there.
    pub(super) fn row_menu(&self, row: SidebarRow) -> Vec<Offer> {
        use Command as Do;
        let item = |name: &str, key, command| Offer::new(name.to_owned(), key, Choice::Do(command));
        let mut menu = Vec::new();
        if row == SidebarRow::Links {
            let top = PathBuf::from(&self.links);
            menu.push(item(lang::common::add_a_link(), "u", Do::AddLink));
            let new = lang::links::new_collection();
            menu.push(item(new, "", Do::NewFolder(top, None)));
            menu.push(Offer::rule());
        }
        menu.extend([
            item(lang::notes::icon_colour(), "▸", Do::IconColours(row)),
            Offer::rule(),
            item(
                lang::common::new_folder(),
                "",
                Do::NewFolder(PathBuf::new(), None),
            ),
        ]);
        menu
    }

    /// The pens that words can be highlighted with, with a tick by the one in use.
    pub(super) fn offer_highlights(&mut self) {
        let chosen = self.settings.highlight;
        let all = Highlight::ALL.map(|highlight| {
            let choice = Choice::Do(Command::Set(Setting::Highlight(highlight)));
            Offer::new(highlight.label().to_owned(), "", choice)
                .ticked(highlight == chosen)
                .tinted(Tint::Pen(highlight))
        });
        let what = For::Menu {
            all: all.into(),
            on: None,
        };
        let title = lang::common::highlight_colour().to_owned();
        self.picker = Some(Picker::new(title, what, self.today));
    }

    /// The colours that the icon of a row can have, with a tick by the one it has.
    pub(super) fn offer_colours(&mut self, row: SidebarRow) {
        let chosen = self.settings.sidebar_choice(row);
        let choice = |name: &str, colour: Option<Accent>| {
            let choice = Choice::Do(Command::Set(Setting::IconColour(row, colour)));
            Offer::new(name.to_owned(), "", choice).ticked(colour == chosen)
        };
        let mut all = vec![choice(lang::common::default(), None), Offer::rule()];
        all.extend(colours().flatten().map(|colour| {
            let offer = choice(colour.label(), Some(colour));
            offer.tinted(Tint::Icon(Some(colour)))
        }));
        let what = For::Menu { all, on: None };
        let title = lang::notes::icon_colour().to_owned();
        let mut picker = Picker::new(title, what, self.today);
        picker.near = self.menu_near;
        self.picker = Some(picker);
    }
}

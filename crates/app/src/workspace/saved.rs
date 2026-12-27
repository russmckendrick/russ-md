//! The Links page (the plan, section 3.31; the design document, section 7.25): the web
//! pages that are saved, as cards or as a list, with the collections they are in. The
//! editor is nowhere on it.
//!
//! `core::link` reads and writes the files. Here is what is on show, and the one queue that
//! changes to them go through, so that two changes to a link are made in the order they
//! were asked for and neither is made while the link is being moved. `details` has the
//! fields of one link, `adding` the box that saves a new one, `pictures` the pictures and
//! `reading` the page that is read here.

mod adding;
mod checking;
mod details;
mod pictures;
mod reading;
mod tagged;

use std::collections::{HashMap, VecDeque};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Action, AnyElement, App, AppContext, ClickEvent, Context, Entity, FocusHandle, Focusable,
    FontWeight, Hsla, InteractiveElement, IntoElement, ListAlignment, ListState, MouseButton,
    MouseDownEvent, ObjectFit, ParentElement, RenderImage, Role, ScrollStrategy, SharedString,
    StatefulInteractiveElement, Styled, StyledImage, Subscription, Task, TextRun,
    UniformListScrollHandle, Window,
    component::input::{Escape, Input, InputEvent, InputState},
    component::slider::{Slider, SliderEvent, SliderState},
    div, font, img, point, px, relative, uniform_list,
};
use russmd_core::clip::Clip;
use russmd_core::dates::{self, Date};
use russmd_core::history::{self, By};
use russmd_core::index::Index;
use russmd_core::library::{Folder, SavedLink};
use russmd_core::link::{self, Change, Place, SortBy};
use russmd_core::settings::{
    Collections, LINK_CARD_DEFAULT, LINK_CARD_MAX, LINK_CARD_MIN, SidebarRow,
};
use russmd_core::theme::Status;
use russmd_core::{Result, article, lang, library, reach};

use self::adding::Adding;
pub use self::adding::{Asks, LinkBox, Shelf, Start, WIDTH as BOX_WIDTH, copied_address};
use self::checking::Checking;
use self::details::Details;
use self::pictures::Pictures;
use self::reading::Reading;
pub use self::reading::{PAGE_CONTEXT, PAGE_KEYS};
use super::filing::{Job, followed};
use super::keyboard::Focused;
use super::list_header::{button as header_button, folder_name};
use super::organise::move_to;
use super::{
    DragPreview, Renaming, RowStyle, SWITCH_INSET, Selection, SheetState, TREE_ROW, Workspace,
    can_move_folder, columns, files_to_drag, fixed_row, icon, icon_at, nav_row, section_heading,
    view_choice,
};
use crate::actions::{
    AddLink, AddLinkTo, CancelName, CheckLink, CheckLinks, CloseLinkSearch, CopyLinkAddress,
    CustomiseFolder, ImportLinks, LinkAbove, LinkBelow, LinkLeft, LinkRight, MoveFolder, MoveNotes,
    NewCollection, OpenChosenLink, OpenClip, OpenSavedLink, ReadSavedLink, RenameFolder,
    RevealInFinder, SearchLinks, SetLinkCardSize, SetLinkSort, SetLinksAsList, SetLinksReversed,
    ShowCollection, ShowLinkDetails, ShowLinkSortMenu, ShowLinks, StopCheckingLinks, ToggleFolder,
    ToggleFoldersSection, TrashChosenLink, TrashFolder, TrashNotes,
};
use crate::assets::Icon;
use crate::document::InFlight;
use crate::keeping::Kept;
use crate::menus::{self, Entry};
use crate::session::Session;
use crate::settings_window::button;
use crate::theme::{Palette, SANS};
use crate::tip;
use crate::versions;

/// The key contexts of the page while it has the keyboard, and of the box that adds a link.
pub const LINKS_CONTEXT: &str = "Links";
/// Where the page's bare keys work: not in its search or a field of the details, where a
/// space is a space and `↩` ends what is typed.
pub const LINKS_KEYS: &str = "Links && !Input";
pub const ADD_LINK_CONTEXT: &str = "AddLink";

/// What a card has under its picture, and what the row it is in has besides: 4 above it for
/// its ring, and 12 below.
const UNDER_PICTURE: f32 = 104.;
const ROUND_CARD: f32 = 16.;
const GAP: f32 = 16.;
const PICTURE: f32 = 118.;
/// From this size the pictures are read larger.
const LARGE_CARD: f32 = 270.;
/// A row of the list, and the picture in it.
const ROW: f32 = 64.;
const THUMB: (f32, f32) = (66., 42.);
const SIDE: f32 = 20.;

type OnMouseDown = Box<dyn Fn(&MouseDownEvent, &mut Window, &mut App)>;

/// What is on the page, and what is being done to the links.
pub(super) struct Saved {
    pub(super) focus: FocusHandle,
    scroll: UniformListScrollHandle,
    /// The links on show, as places in `Library::links`.
    shown: Vec<usize>,
    /// How many links are in each collection, with those in the ones inside it.
    counts: HashMap<PathBuf, usize>,
    /// How many cards were in a row when the page was last drawn. One, for the list.
    across: usize,
    /// The size of the cards when the page was last drawn, and the slider that sets it.
    size: CardSize,
    slider: Entity<SliderState>,
    _sized: Subscription,
    /// The link the keyboard is on, and which of those on show it was.
    at: Option<PathBuf>,
    at_row: usize,
    /// A link to go to once the folder has been read again: it is new.
    reveal: Option<PathBuf>,
    search: Option<LinkSearch>,
    /// The links that what is typed finds by their page's text, each with the line it is
    /// on, and what was typed and which index was read when that was looked for.
    in_text: HashMap<PathBuf, SharedString>,
    looked: Option<(String, Arc<Index>)>,
    /// The notes under the links on a tag's page, and that page's rows.
    tag_notes: Vec<usize>,
    tag_rows: Vec<tagged::Row>,
    tag_drawn: (bool, CardSize),
    tag_list: ListState,
    details: Option<Details>,
    /// The page that is being read, in the place of the cards.
    reading: Option<Reading>,
    checking: Checking,
    adding: Option<Adding>,
    /// The links that wait for what their pages say, by the address that was asked.
    awaiting: Vec<(String, PathBuf)>,
    pictures: Pictures,
    /// The changes to come, in order.
    edits: VecDeque<Edit>,
    editing: bool,
    writing: Option<Writing>,
}

struct LinkSearch {
    input: Entity<InputState>,
    _subscription: Subscription,
}

/// A change to one link that is waiting to be made.
struct Edit {
    link: PathBuf,
    what: What,
}

enum What {
    Change(Change),
    /// What its page answered.
    Fill(Arc<Clip>, Date),
}

impl Edit {
    /// Makes the change. Returns where the file is, or `None` if it is no longer a link.
    fn make(&self, root: &Path) -> Result<Option<PathBuf>> {
        match &self.what {
            What::Change(change) => link::change(root, &self.link, change),
            What::Fill(clip, date) => link::fill(root, &self.link, clip, *date),
        }
    }
}

/// The change being made now. If the file gets another name, `now` has it before the main
/// thread does, which is what the last changes at exit need.
struct Writing {
    link: PathBuf,
    now: Arc<Mutex<Option<PathBuf>>>,
}

impl Saved {
    pub(super) fn new(cx: &mut Context<Workspace>) -> Self {
        Self::begin_checks(cx);
        let size = CardSize::of(cx);
        let slider = cx.new(|_| {
            SliderState::new()
                .min(f32::from(LINK_CARD_MIN))
                .max(f32::from(LINK_CARD_MAX))
                .step(2.)
                .default_value(size.least)
        });
        // Applied while the thumb is dragged, so that the cards are their own preview.
        let sized = cx.subscribe(&slider, |_, _, event: &SliderEvent, cx| {
            if let SliderEvent::Change(value) = event {
                let points = value.start().round().clamp(0., 65535.) as u16;
                if points != Session::global(cx).settings.link_card() {
                    cx.dispatch_action(&SetLinkCardSize { points });
                }
            }
        });
        Saved {
            in_text: HashMap::new(),
            looked: None,
            size,
            slider,
            _sized: sized,
            focus: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
            shown: Vec::new(),
            counts: HashMap::new(),
            across: 1,
            at: None,
            at_row: 0,
            reveal: None,
            search: None,
            tag_notes: Vec::new(),
            tag_rows: Vec::new(),
            tag_drawn: (false, CardSize::default()),
            tag_list: ListState::new(0, ListAlignment::Top, px(400.)),
            details: None,
            reading: None,
            checking: Checking::default(),
            adding: None,
            awaiting: Vec::new(),
            pictures: Pictures::new(size.least >= LARGE_CARD),
            edits: VecDeque::new(),
            editing: false,
            writing: None,
        }
    }

    /// The cards have another size: the first one in sight stays the first.
    fn keep_place(&mut self, size: CardSize, across: usize, window: &mut Window, cx: &mut App) {
        let down = -f32::from(self.scroll.0.borrow().base_handle.offset().y);
        let first = (down / self.size.row()).round().max(0.) as usize * self.across;
        self.scroll
            .scroll_to_item_strict(first / across, ScrollStrategy::Top);
        self.size = size;
        self.pictures
            .set_large(size.least >= LARGE_CARD, window, cx);
    }

    /// The window is being drawn again.
    pub(super) fn begin_pictures(&mut self) {
        self.pictures.begin();
    }

    /// Whether the keyboard is on the page, in its search or in the details.
    pub(super) fn has_keyboard(&self, window: &Window, cx: &App) -> bool {
        self.focus.contains_focused(window, cx)
    }

    /// Whether a change to a link is being made, or waits to be.
    pub(super) fn is_writing(&self) -> bool {
        self.writing.is_some() || !self.edits.is_empty()
    }

    /// What is said about a link under its title: the line its page was found by, while that
    /// is what found it, and otherwise what the page says of itself.
    fn about(&self, link: &SavedLink) -> SharedString {
        self.in_text
            .get(&link.rel)
            .cloned()
            .unwrap_or_else(|| link.page.about.clone().into())
    }

    fn typed(&self, cx: &App) -> String {
        self.search
            .as_ref()
            .map(|search| search.input.read(cx).value().to_string())
            .unwrap_or_default()
    }
}

/// What the header, the list's name and a menu call a place.
pub(super) fn place_name(place: &Place) -> SharedString {
    match place {
        Place::All => lang::common::links_label().into(),
        Place::Unsorted => lang::links::unsorted().into(),
        Place::Collection(folder) => folder_name(folder),
        Place::Tag(key) => format!("#{key}").into(),
        Place::Dead => lang::links::dead_links().into(),
    }
}

/// How the cards are laid out at the size that is chosen for them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct CardSize {
    /// The least a card is wide. Each widens until the row is full.
    least: f32,
}

impl CardSize {
    fn of(cx: &App) -> Self {
        CardSize {
            least: f32::from(Session::global(cx).settings.link_card()),
        }
    }

    /// The picture keeps its shape as the card grows. The words stay the size they are.
    fn picture(self) -> f32 {
        (PICTURE * self.least / f32::from(LINK_CARD_DEFAULT)).round()
    }

    fn height(self) -> f32 {
        self.picture() + UNDER_PICTURE
    }

    fn row(self) -> f32 {
        self.height() + ROUND_CARD
    }

    /// How many fit in a row on a page this wide.
    fn across(self, width: f32) -> usize {
        (((width - 2. * SIDE + GAP) / (self.least + GAP)).floor() as usize).max(1)
    }
}

/// The two directions of an order, as the menu names them, the usual one first.
fn directions(by: SortBy) -> [&'static str; 2] {
    match by {
        SortBy::Saved => [lang::common::newest_first(), lang::common::oldest_first()],
        SortBy::Title | SortBy::Site => [lang::common::a_to_z(), lang::common::z_to_a()],
    }
}

fn first_letter(title: &str) -> SharedString {
    title
        .chars()
        .find(|letter| letter.is_alphanumeric())
        .map(|letter| letter.to_uppercase().to_string())
        .unwrap_or_default()
        .into()
}

/// A menu's items for the places a link can be in: none of the collections, and each of
/// them. The one it is in has a tick, or is left out.
fn collection_entries(
    collections: &[Folder],
    top: &Path,
    here: &Path,
    ticked: bool,
    go: &dyn Fn(PathBuf) -> Box<dyn Action>,
) -> Vec<Entry> {
    fn list<'a>(folders: &'a [Folder], depth: usize, into: &mut Vec<(&'a Folder, usize)>) {
        for folder in folders {
            into.push((folder, depth));
            list(&folder.children, depth + 1, into);
        }
    }
    let mut folders = Vec::new();
    list(collections, 0, &mut folders);
    [(lang::links::unsorted().to_owned(), top.to_path_buf())]
        .into_iter()
        .chain(folders.into_iter().map(|(folder, depth)| {
            (
                format!("{}{}", "    ".repeat(depth), folder.name),
                folder.rel.clone(),
            )
        }))
        .filter(|(_, rel)| ticked || rel != here)
        .map(|(label, rel)| Entry::Item {
            label: label.into(),
            ticked: ticked && rel == here,
            action: go(rel),
            disabled: false,
        })
        .collect()
}

/// The title of a card or a part of the page, in the note title's type.
fn link_title(size: f32) -> gpui_kit::Div {
    div()
        .font_family(SANS)
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(size))
        .line_height(relative(1.3))
}

/// A word over a field.
fn label(text: &'static str, palette: &Palette) -> gpui_kit::Div {
    div()
        .mt(px(14.))
        .mb(px(5.))
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(palette.secondary)
        .child(text)
}

/// Whether its page can be read here: one that is saved, or that may be asked for its text.
fn can_be_read(link: &SavedLink) -> bool {
    !link.cloud && (link.page.minutes.is_some() || article::may_be_read(&link.page.address).is_ok())
}

/// The letter that stands where a link has no picture.
fn letter(title: &str, size: f32, palette: &Palette) -> gpui_kit::Div {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .font_family(SANS)
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(size))
        .text_color(palette.muted)
        .child(first_letter(title))
}

/// A picture that fills the box it is in, which is `relative`, whatever its own shape.
fn shot(picture: Arc<RenderImage>) -> gpui_kit::Img {
    img(picture)
        .absolute()
        .inset_0()
        .size_full()
        .object_fit(ObjectFit::Cover)
}

impl Workspace {
    // ----- Places ----------------------------------------------------------------------

    pub(super) fn shows_links(&self) -> bool {
        matches!(self.sheet, SheetState::Links)
    }

    fn links_place(&self) -> Place {
        match &self.selection {
            Selection::Links(place) => place.clone(),
            _ => Place::All,
        }
    }

    /// What the page calls what it shows, with a tag as it is written.
    pub(super) fn links_place_name(&self) -> SharedString {
        match self.links_place() {
            Place::Tag(key) => format!("#{}", self.tag_written(&key)).into(),
            place => place_name(&place),
        }
    }

    pub(super) fn collection(&self, rel: &Path) -> Option<&Folder> {
        self.library.collection_at(rel)
    }

    /// Whether `rel` is a folder inside the links folder, whether or not it has been read.
    pub(super) fn is_collection(&self, rel: &Path) -> bool {
        rel != Path::new(&self.links_folder) && rel.starts_with(&self.links_folder)
    }

    /// Whether the sidebar has the collections in the place of the folders.
    pub(super) fn collections_in_sidebar(&self, cx: &App) -> bool {
        matches!(self.selection, Selection::Links(_))
            && Session::global(cx).settings.collections() == Collections::Sidebar
    }

    /// The rows under Collections in the sidebar.
    pub(super) fn collection_places(&self) -> Vec<Place> {
        let mut open = Vec::new();
        self.open_folders(&self.library.collections, 0, &mut open);
        open.into_iter()
            .map(|(folder, _)| Place::Collection(folder.rel.clone()))
            .chain([Place::Unsorted])
            .chain((self.dead_links() > 0).then_some(Place::Dead))
            .collect()
    }

    pub(super) fn show_links(
        &mut self,
        _: &ShowLinks,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_links_page(Place::All, window, cx);
    }

    pub(super) fn show_collection(
        &mut self,
        action: &ShowCollection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_links_page(action.place.clone(), window, cx);
    }

    pub fn show_links_page(&mut self, place: Place, window: &mut Window, cx: &mut Context<Self>) {
        self.close_page(window, cx);
        let there = self.shows_links();
        if !there || self.links_place() != place {
            self.put_link_details_away(window, cx);
            self.select(Selection::Links(place), window, cx);
            self.saved.at = None;
            self.saved.at_row = 0;
            self.saved.scroll.scroll_to_item(0, ScrollStrategy::Top);
            self.saved.checking.said = None;
        }
        if !there {
            self.day = None;
            self.going_to = None;
            if self.open.is_some() {
                self.close_note(window, cx);
            }
            self.sheet = SheetState::Links;
        }
        // Going down the sidebar's rows with the arrow keys goes on past this one.
        if !self.columns.sidebar.is_focused(window) {
            self.saved.focus.focus(window, cx);
        }
        self.refresh_links(window, cx);
        cx.notify();
    }

    /// Another part of the window has taken the page's place.
    pub(super) fn leave_links(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.put_link_details_away(window, cx);
        self.saved.reading = None;
        self.saved.search = None;
        self.saved.shown.clear();
        self.saved.pictures.clear(window, cx);
    }

    /// Works out what is on show: the folder was read again, or the place, the order or
    /// what is searched for is another.
    pub(super) fn refresh_links(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.saved.counts.clear();
        for link in &self.library.links {
            let above = link.rel.ancestors().skip(1);
            for folder in above.take_while(|above| above.starts_with(&self.links_folder)) {
                *self.saved.counts.entry(folder.to_path_buf()).or_default() += 1;
            }
        }
        self.refresh_add_link(window, cx);
        if !self.alone {
            Kept::set(&self.library.links, cx);
        }
        if !matches!(self.selection, Selection::Links(_)) {
            return;
        }
        // A reading that began before the app's last change does not know of it.
        let settled = self.filing.is_up_to_date() && !self.saved.is_writing();
        if let Place::Collection(folder) = self.links_place()
            && settled
            && self.collection(&folder).is_none()
        {
            self.selection = Selection::Links(Place::All);
        }
        if self.links_place() == Place::Dead && settled && self.dead_links() == 0 {
            self.selection = Selection::Links(Place::All);
        }
        self.look_in_pages(window, cx);
        self.list_links(cx);
        if let Some(new) = self.saved.reveal.clone()
            && self.library.link_at(&new).is_some()
        {
            self.saved.reveal = None;
            if !self.shown_links().any(|link| link.rel == new) {
                // It is not in the place on show, or not what was searched for.
                self.saved.search = None;
                self.selection = Selection::Links(Place::All);
                self.list_links(cx);
            }
            self.go_to_link(&new);
        }
        let row = self.saved.at.as_ref().and_then(|at| self.row_of_link(at));
        match row {
            Some(row) => self.saved.at_row = row,
            // It has gone, so the next one has its place.
            None if settled => {
                let row = self
                    .saved
                    .at_row
                    .min(self.saved.shown.len().saturating_sub(1));
                self.saved.at_row = row;
                self.saved.at = self.link_on_row(row);
            }
            None => {}
        }
        if settled {
            self.refresh_link_details(window, cx);
            self.refresh_page(window, cx);
        }
        cx.notify();
    }

    /// Looks for what is typed in the text of the saved pages, off the main thread, and
    /// lists the links again when it is known.
    fn look_in_pages(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.saved.typed(cx).trim().to_owned();
        if typed.is_empty() {
            self.saved.in_text.clear();
            self.saved.looked = None;
            return;
        }
        match &self.saved.looked {
            Some((was, index)) if *was == typed && Arc::ptr_eq(index, &self.index) => return,
            // What was found for other words is not found for these.
            Some((was, _)) if *was != typed => self.saved.in_text.clear(),
            _ => {}
        }
        self.saved.looked = Some((typed.clone(), self.index.clone()));
        let (library, index) = (self.library.clone(), self.index.clone());
        let looking = cx.background_spawn(async move {
            library
                .links
                .iter()
                .filter_map(|link| {
                    let line = link::in_text(&link.page, index.text(&link.rel)?, &typed)?;
                    Some((link.rel.clone(), line.into()))
                })
                .collect::<HashMap<PathBuf, SharedString>>()
        });
        let asked = self.saved.looked.clone();
        cx.spawn_in(window, async move |this, cx| {
            let found = looking.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let same = match (&this.saved.looked, &asked) {
                    (Some((typed, index)), Some((was, had))) => {
                        typed == was && Arc::ptr_eq(index, had)
                    }
                    _ => false,
                };
                if same && this.saved.in_text != found {
                    this.saved.in_text = found;
                    this.refresh_links(window, cx);
                }
            });
        })
        .detach();
    }

    fn list_links(&mut self, cx: &App) {
        // The index knows of a tag anywhere in the file, and not only on its line.
        let place = self.links_place();
        let (place, tagged) = match &place {
            Place::Tag(key) => (Place::All, Some(self.links_with_tag(key))),
            _ => (place, None),
        };
        self.saved.shown = link::listed(
            &self.library.links,
            Path::new(&self.links_folder),
            &place,
            Session::global(cx).settings.links_order(),
            &self.saved.typed(cx),
            |link| self.saved.in_text.contains_key(&link.rel),
        );
        if let Some(tagged) = tagged {
            let links = &self.library.links;
            self.saved.shown.retain(|at| {
                links
                    .get(*at)
                    .is_some_and(|link| tagged.contains(&link.rel))
            });
        }
        if self.links_place() == Place::Dead {
            let links = &self.library.links;
            let mut shown = std::mem::take(&mut self.saved.shown);
            shown.retain(|at| {
                let link = links.get(*at);
                link.is_some_and(|link| self.saved.dead(link).is_some())
            });
            self.saved.shown = shown;
        }
        self.saved.tag_notes = self.notes_with_tag(!self.saved.typed(cx).trim().is_empty());
    }

    fn shown_links(&self) -> impl Iterator<Item = &SavedLink> {
        self.saved
            .shown
            .iter()
            .filter_map(|at| self.library.links.get(*at))
    }

    fn link_on_row(&self, row: usize) -> Option<PathBuf> {
        self.shown_links().nth(row).map(|link| link.rel.clone())
    }

    fn row_of_link(&self, rel: &Path) -> Option<usize> {
        self.shown_links().position(|link| link.rel == rel)
    }

    /// Puts the keyboard on a link, and the link in sight.
    fn go_to_link(&mut self, link: &Path) {
        let Some(row) = self.shown_links().position(|shown| shown.rel == link) else {
            return;
        };
        self.saved.at = Some(link.to_path_buf());
        self.saved.at_row = row;
        let row = row / self.saved.across.max(1);
        self.saved
            .scroll
            .scroll_to_item(row, ScrollStrategy::Nearest);
        let on_tag_page = self
            .saved
            .tag_rows
            .iter()
            .position(|shown| *shown == tagged::Row::Links(row));
        if let Some(row) = on_tag_page {
            self.saved.tag_list.scroll_to_reveal_item(row);
        }
    }

    // ----- What follows a link or a collection -----------------------------------------

    /// A link, a collection or a folder with some in it has a new path.
    pub(super) fn links_follow(&mut self, from: &Path, to: &Path, cx: &mut Context<Self>) {
        let follow = |path: &mut PathBuf| {
            if let Some(now) = followed(path, from, to) {
                *path = now;
            }
        };
        if let Selection::Links(Place::Collection(folder)) = &mut self.selection {
            follow(folder);
        }
        let saved = &mut self.saved;
        saved.at.iter_mut().for_each(follow);
        saved.reveal.iter_mut().for_each(follow);
        saved
            .edits
            .iter_mut()
            .for_each(|edit| follow(&mut edit.link));
        saved.awaiting.iter_mut().for_each(|(_, link)| follow(link));
        if let Some(details) = &mut saved.details {
            follow(&mut details.link);
        }
        if let Some(reading) = &mut saved.reading {
            follow(&mut reading.link);
        }
        if let Some(adding) = &mut saved.adding {
            adding.view.update(cx, |view, _| view.follow(follow));
        }
    }

    /// What is at `rel` has gone to the Trash.
    pub(super) fn links_go(&mut self, rel: &Path, window: &mut Window, cx: &mut Context<Self>) {
        self.saved
            .awaiting
            .retain(|(_, link)| !link.starts_with(rel));
        if self
            .saved
            .reading
            .as_ref()
            .is_some_and(|reading| reading.link.starts_with(rel))
        {
            self.close_page(window, cx);
        }
        if self
            .saved
            .details
            .as_ref()
            .is_some_and(|details| details.link.starts_with(rel))
        {
            // Nothing in it is saved: that would put the file back.
            self.saved.details = None;
            self.saved.focus.focus(window, cx);
            cx.notify();
        }
    }

    // ----- Changing a link -------------------------------------------------------------

    /// Makes a change to a link when those before it are made.
    fn edit_link(&mut self, link: PathBuf, what: What, window: &Window, cx: &mut Context<Self>) {
        self.saved.edits.push_back(Edit { link, what });
        if std::mem::replace(&mut self.saved.editing, true) {
            return;
        }
        cx.spawn_in(window, async move |this, cx| {
            loop {
                let Ok(next) = this.update(cx, |this, cx| this.next_link_edit(cx)) else {
                    return;
                };
                match next {
                    Next::Wait => {
                        cx.background_executor()
                            .timer(super::filing::LOOK_AGAIN)
                            .await
                    }
                    Next::Done => return,
                    Next::Make(link, job) => {
                        let made = job.await;
                        let told = this.update_in(cx, |this, window, cx| {
                            this.link_edited(&link, made, window, cx);
                        });
                        if told.is_err() {
                            return;
                        }
                    }
                }
            }
        })
        .detach();
    }

    fn next_link_edit(&mut self, cx: &mut Context<Self>) -> Next {
        if self.saved.edits.is_empty() {
            self.saved.editing = false;
            return Next::Done;
        }
        // A link that is being moved has no path to be written at.
        if self.filing.is_doing() {
            return Next::Wait;
        }
        let Some(edit) = self.saved.edits.pop_front() else {
            return Next::Done;
        };
        let link = edit.link.clone();
        let now = Arc::new(Mutex::new(None));
        self.saved.writing = Some(Writing {
            link: link.clone(),
            now: now.clone(),
        });
        let root = self.root.clone();
        let history = versions::of(&root, cx);
        let path = root.join(&link);
        let before = InFlight::settled(&path, cx);
        let write = InFlight::begin(path, cx);
        let job = cx.background_spawn(async move {
            before.await;
            let made = history::writing(&history, By::You, || edit.make(&root));
            if let Ok(Some(at)) = &made {
                *now.lock().unwrap_or_else(PoisonError::into_inner) = Some(at.clone());
            }
            drop(write);
            made
        });
        Next::Make(link, job)
    }

    fn link_edited(
        &mut self,
        link: &Path,
        made: Result<Option<PathBuf>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.saved.writing = None;
        match made {
            Ok(Some(now)) if now != link => {
                self.links_follow(link, &now, cx);
                self.filing.follow(link, &now);
            }
            Ok(_) => {}
            Err(error) => {
                self.report(&error, cx);
                // The fields say what the file does, and not what could not be saved.
                self.refresh_links(window, cx);
            }
        }
        self.disk_changed();
    }

    /// What is typed and not yet saved, and what is still waiting, as one job: the window
    /// is going, and there will be nothing to come back to.
    pub(super) fn last_link_edits(&mut self, cx: &mut App) -> Option<Task<()>> {
        let typed = self.take_link_typing(true, cx);
        self.saved.edits.extend(typed);
        let edits = std::mem::take(&mut self.saved.edits);
        if edits.is_empty() && self.saved.writing.is_none() {
            return None;
        }
        let writing = self.saved.writing.take();
        let root = self.root.clone();
        let history = versions::of(&root, cx);
        let before = writing
            .as_ref()
            .map(|writing| InFlight::settled(&root.join(&writing.link), cx));
        Some(cx.background_spawn(async move {
            if let Some(before) = before {
                before.await;
            }
            // The name each file has got on the way.
            let mut names: HashMap<PathBuf, PathBuf> = HashMap::new();
            if let Some(writing) = writing
                && let Some(now) = writing
                    .now
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .take()
            {
                names.insert(writing.link, now);
            }
            for mut edit in edits {
                let asked = edit.link.clone();
                if let Some(now) = names.get(&asked) {
                    edit.link = now.clone();
                }
                match history::writing(&history, By::You, || edit.make(&root)) {
                    Ok(Some(now)) => {
                        names.insert(asked, now);
                    }
                    Ok(None) => {}
                    Err(error) => eprintln!("russmd: {error}"),
                }
            }
        }))
    }

    // ----- Actions ---------------------------------------------------------------------

    /// A folder is made in the links folder or in another collection, and is named where
    /// the collections are.
    pub(super) fn new_collection(
        &mut self,
        action: &NewCollection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let top = PathBuf::from(&self.links_folder);
        let parent = action.parent.clone().unwrap_or_else(|| top.clone());
        let link = action.link.clone();
        if parent != top {
            self.expanded.insert(parent.clone());
            // Along the top, what is inside a collection shows while it is chosen.
            if !self.collections_in_sidebar(cx) {
                self.show_links_page(Place::Collection(parent.clone()), window, cx);
            }
        }
        let root = self.root.clone();
        self.run(
            window,
            cx,
            false,
            move || link::new_collection(&root, &parent),
            move |this, folder, window, cx| {
                if let Some(link) = link {
                    let job = Job::MoveNotes {
                        notes: vec![link],
                        folder: folder.clone(),
                    };
                    this.file(job, window, cx);
                }
                this.disk_changed();
                this.name_folder(folder, window, cx);
            },
        );
    }

    pub(super) fn search_links(
        &mut self,
        _: &SearchLinks,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(search) = &self.saved.search {
            search.input.update(cx, |input, cx| {
                input.select_all(window, cx);
                input.focus(window, cx);
            });
            return;
        }
        let input =
            cx.new(|cx| InputState::new(window, cx).placeholder(lang::links::search_links()));
        input.update(cx, |input, cx| input.focus(window, cx));
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    this.saved.at = None;
                    this.saved.at_row = 0;
                    this.saved.scroll.scroll_to_item(0, ScrollStrategy::Top);
                    this.refresh_links(window, cx);
                }
                InputEvent::PressEnter { .. } => this.saved.focus.focus(window, cx),
                InputEvent::Focus | InputEvent::Blur => {}
            },
        );
        self.saved.search = Some(LinkSearch {
            input,
            _subscription: subscription,
        });
        cx.notify();
    }

    pub(super) fn close_link_search(
        &mut self,
        _: &CloseLinkSearch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.saved.search.take().is_some() {
            self.saved.focus.focus(window, cx);
            self.refresh_links(window, cx);
            if let Some(at) = self.saved.at.clone() {
                self.go_to_link(&at);
            }
        }
    }

    pub(super) fn show_link_sort_menu(
        &mut self,
        _: &ShowLinkSortMenu,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let order = Session::global(cx).settings.links_order();
        let mut entries: Vec<Entry> = SortBy::ALL
            .map(|by| Entry::ticked(by.label(), by == order.by, SetLinkSort { by }))
            .into();
        entries.push(Entry::Separator);
        entries.extend(
            directions(order.by)
                .into_iter()
                .zip([false, true])
                .map(|(label, on)| {
                    Entry::ticked(label, on == order.reversed, SetLinksReversed { on })
                }),
        );
        entries.push(Entry::Separator);
        entries.push(Entry::item(
            lang::links::new_collection(),
            NewCollection {
                parent: None,
                link: None,
            },
        ));
        entries.push(if self.saved.is_checking() {
            Entry::item(lang::links::stop_checking_links(), StopCheckingLinks)
        } else {
            Entry::item(lang::common::check_for_dead_links(), CheckLinks)
        });
        let (left, top) = self.frame(window, cx).list_header();
        menus::show(entries, point(px(left + 12.), px(top + 42.)), window, cx);
    }

    pub(super) fn link_left(&mut self, _: &LinkLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.step_link(-1, cx);
    }

    pub(super) fn link_right(&mut self, _: &LinkRight, _: &mut Window, cx: &mut Context<Self>) {
        self.step_link(1, cx);
    }

    pub(super) fn link_above(&mut self, _: &LinkAbove, _: &mut Window, cx: &mut Context<Self>) {
        self.step_link(-(self.saved.across as isize), cx);
    }

    pub(super) fn link_below(&mut self, _: &LinkBelow, _: &mut Window, cx: &mut Context<Self>) {
        self.step_link(self.saved.across as isize, cx);
    }

    fn step_link(&mut self, by: isize, cx: &mut Context<Self>) {
        let last = self.saved.shown.len().saturating_sub(1);
        let to = match self.saved.at_row.checked_add_signed(by) {
            Some(to) if to <= last => to,
            // Down from above the last row's end goes to the last card.
            Some(_)
                if by > 1 && self.saved.at_row / self.saved.across < last / self.saved.across =>
            {
                last
            }
            _ => self.saved.at_row.min(last),
        };
        if let Some(link) = self.link_on_row(to) {
            self.go_to_link(&link);
        }
        cx.notify();
    }

    pub(super) fn open_chosen_link(
        &mut self,
        _: &OpenChosenLink,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(link) = self.saved.at.clone() {
            self.open_saved_link(&OpenSavedLink { link }, window, cx);
        }
    }

    pub(super) fn open_saved_link(
        &mut self,
        action: &OpenSavedLink,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(link) = self.library.link_at(&action.link) else {
            return;
        };
        self.saved.at = Some(link.rel.clone());
        if let Some(row) = self.row_of_link(&action.link) {
            self.saved.at_row = row;
        }
        let open = |address: String, window: &mut Window, cx: &mut Context<Self>| {
            let open = OpenClip {
                address: address.into(),
                whole_card: false,
            };
            window.dispatch_action(Box::new(open), cx);
        };
        if !link.cloud {
            let address = link.page.address.clone();
            open(address, window, cx);
            cx.notify();
            return;
        }
        // Not downloaded: reading the file brings it, and it says where to go.
        let (path, rel) = (link.path.clone(), link.rel.clone());
        self.run(
            window,
            cx,
            false,
            move || Ok(link::read(&library::read_note(&path)?, &rel).map(|page| page.address)),
            move |_, address, window, cx| {
                if let Some(address) = address {
                    open(address, window, cx);
                }
            },
        );
    }

    pub(super) fn trash_chosen_link(
        &mut self,
        _: &TrashChosenLink,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(link) = self.saved.at.clone() {
            self.file(Job::TrashNotes { notes: vec![link] }, window, cx);
        }
    }

    // ----- Menus -----------------------------------------------------------------------

    /// Everywhere a link could go. `here` is where it is.
    fn collection_entries(
        &self,
        here: &Path,
        ticked: bool,
        go: &dyn Fn(PathBuf) -> Box<dyn Action>,
    ) -> Vec<Entry> {
        let top = Path::new(&self.links_folder);
        collection_entries(&self.library.collections, top, here, ticked, go)
    }

    fn link_menu(&self, link: &SavedLink) -> Vec<Entry> {
        let rel = link.rel.clone();
        let mut places = self.collection_entries(link.folder(), false, &|folder| {
            Box::new(MoveNotes {
                notes: vec![rel.clone()],
                folder,
            })
        });
        places.push(Entry::Separator);
        places.push(Entry::item(
            lang::links::new_collection(),
            NewCollection {
                parent: None,
                link: Some(link.rel.clone()),
            },
        ));
        let link_at = || link.rel.clone();
        let mut entries = vec![Entry::item(
            lang::links::open_in_browser(),
            OpenSavedLink { link: link_at() },
        )];
        if can_be_read(link) {
            entries.push(Entry::item(
                lang::common::read(),
                ReadSavedLink {
                    link: link_at(),
                    passage: None,
                },
            ));
        }
        if !link.cloud {
            entries.push(Entry::item(
                lang::links::details(),
                ShowLinkDetails { link: link_at() },
            ));
            entries.push(Entry::item(
                lang::links::copy_address(),
                CopyLinkAddress {
                    address: link.page.address.clone().into(),
                },
            ));
        }
        let may_check = !link.cloud && reach::may_be_checked(&link.page.address);
        if may_check && !self.saved.is_checking() {
            entries.push(Entry::item(
                lang::links::check_whether_it_is_dead(),
                CheckLink { link: link_at() },
            ));
        }
        entries.extend([
            Entry::Separator,
            Entry::submenu(lang::common::move_to(), places),
            Entry::item(
                lang::common::show_in_finder(),
                RevealInFinder {
                    path: link.path.clone(),
                },
            ),
            Entry::Separator,
            Entry::item(
                lang::common::move_to_trash(),
                TrashNotes {
                    notes: vec![link_at()],
                },
            ),
        ]);
        entries
    }

    fn collection_menu(&self, folder: &Path) -> Vec<Entry> {
        let folder = folder.to_path_buf();
        let links = Path::new(&self.links_folder);
        let move_to = move_to(
            &folder,
            (lang::common::links_label(), links),
            &self.library.collections,
        );
        let mut entries = vec![
            Entry::item(
                lang::common::add_a_link(),
                AddLinkTo {
                    folder: folder.clone(),
                },
            ),
            Entry::item(
                lang::links::new_collection(),
                NewCollection {
                    parent: Some(folder.clone()),
                    link: None,
                },
            ),
            Entry::Separator,
            Entry::item(
                lang::common::rename(),
                RenameFolder {
                    folder: folder.clone(),
                },
            ),
            Entry::item(
                lang::links::customise_collection(),
                CustomiseFolder {
                    folder: folder.clone(),
                },
            ),
        ];
        entries.extend(move_to);
        entries.extend([
            Entry::item(
                lang::common::show_in_finder(),
                RevealInFinder {
                    path: self.root.join(&folder),
                },
            ),
            Entry::Separator,
            Entry::item(lang::common::move_to_trash(), TrashFolder { folder }),
        ]);
        entries
    }

    // ----- The sidebar -----------------------------------------------------------------

    pub(super) fn render_links_row(&self, palette: &Palette, cx: &App) -> impl IntoElement + use<> {
        let count = self.library.links.len();
        let selected = match &self.selection {
            // The tag's own row is the one.
            Selection::Links(Place::Tag(_)) => false,
            Selection::Links(place) => *place == Place::All || !self.collections_in_sidebar(cx),
            _ => false,
        };
        fixed_row(
            SidebarRow::Links,
            (count > 0).then_some(count),
            selected,
            palette,
        )
        .accepts_links(PathBuf::from(&self.links_folder), palette)
        .accepts_collections(PathBuf::from(&self.links_folder), palette)
    }

    /// Collections, in the place of the folders, and how many rows it has.
    pub(super) fn render_collection_rows(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> (AnyElement, usize) {
        let closed = crate::layout::get(cx).folders_closed;
        let hover = palette.selection;
        let heading = section_heading(
            lang::common::collections(),
            closed,
            Box::new(ToggleFoldersSection),
            palette,
        )
        .group("collections")
        .child(
            div()
                .id("new-collection")
                .role(Role::Button)
                .aria_label(lang::links::new_collection_label())
                .ml_auto()
                .size(px(18.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(5.))
                .opacity(0.)
                .group_hover("collections", |button| button.opacity(1.))
                .hover(move |style| style.bg(hover))
                .child(icon(Icon::Plus, 12., palette.secondary))
                .tooltip(tip::plain(lang::links::new_collection_label()))
                .on_click(|_, window, cx| {
                    cx.stop_propagation();
                    let new = NewCollection {
                        parent: None,
                        link: None,
                    };
                    window.dispatch_action(Box::new(new), cx);
                }),
        );
        let mut section = div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(2.))
            .child(heading);
        if closed {
            return (section.into_any_element(), 0);
        }
        let mut open = Vec::new();
        self.open_folders(&self.library.collections, 0, &mut open);
        let count = open.len() + 1;
        for (id, (folder, depth)) in open.into_iter().enumerate() {
            section = section.child(self.collection_row(id, folder, depth, palette, cx));
        }
        let selected = self.selection == Selection::Links(Place::Unsorted);
        let top = PathBuf::from(&self.links_folder);
        section = section.child(
            nav_row(
                "unsorted-row",
                (Icon::Inbox, palette.row_icon(selected)),
                lang::links::unsorted(),
                Some(self.unsorted()).filter(|count| *count > 0),
                selected,
                Box::new(ShowCollection {
                    place: Place::Unsorted,
                }),
                palette,
            )
            .h(px(TREE_ROW))
            .pl(px(23.))
            .accepts_links(top.clone(), palette)
            .accepts_collections(top, palette),
        );
        let dead = self.dead_links();
        if dead > 0 {
            let on = self.selection == Selection::Links(Place::Dead);
            section = section.child(
                nav_row(
                    "dead-links-row",
                    (Icon::Warning, palette.row_icon(on)),
                    lang::links::dead_links(),
                    Some(dead),
                    on,
                    Box::new(ShowCollection { place: Place::Dead }),
                    palette,
                )
                .h(px(TREE_ROW))
                .pl(px(23.)),
            );
        }
        (section.into_any_element(), count + usize::from(dead > 0))
    }

    /// How many links are in no collection.
    fn unsorted(&self) -> usize {
        let count = |folder: &Path| self.saved.counts.get(folder).copied().unwrap_or_default();
        let filed: usize = self
            .library
            .collections
            .iter()
            .map(|collection| count(&collection.rel))
            .sum();
        count(Path::new(&self.links_folder)).saturating_sub(filed)
    }

    fn collection_row(
        &self,
        id: usize,
        folder: &Folder,
        depth: usize,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let place = Place::Collection(folder.rel.clone());
        let selected = self.selection == Selection::Links(place.clone());
        let open = self.expanded.contains(&folder.rel);
        // As a folder's row has them.
        let left = match depth {
            0 => 23.,
            depth => 30. + 15. * (depth as f32 - 1.),
        };
        let chevron = (!folder.children.is_empty()).then(|| {
            let toggle = ToggleFolder {
                folder: folder.rel.clone(),
            };
            div()
                .id(("collection-chevron", id))
                .role(Role::Button)
                .aria_label(lang::links::collections_in(&folder.name))
                .aria_expanded(open)
                .absolute()
                .left(px(left - 18.))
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
        let colour = match self.folder_colour(&folder.rel, cx) {
            Some(colour) => palette.folder_colour(colour),
            None if selected => palette.accent,
            None => palette.secondary,
        };
        let count = self
            .saved
            .counts
            .get(&folder.rel)
            .copied()
            .unwrap_or_default();
        let description = self.folder_description(&folder.rel, cx);
        div()
            .id(("collection", id))
            .role(Role::Button)
            .aria_label(lang::links::said_collection(&folder.name))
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
            .pl(px(left))
            .pr(px(8.))
            .h(px(TREE_ROW))
            .rounded(px(7.))
            .text_size(px(13.))
            .text_color(palette.fg)
            .map_selected(selected, palette)
            .children(chevron)
            .child(icon_at(self.folder_icon(&folder.rel, cx), 16., colour))
            .child(match self.naming(&folder.rel) {
                Some(renaming) => name_field(renaming, palette).flex_1().min_w_0().mx(px(-5.)),
                None => div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(folder.name.clone()),
            })
            .children((count > 0).then(|| {
                div()
                    .flex_none()
                    .text_size(px(11.))
                    .font_weight(FontWeight::NORMAL)
                    .text_color(palette.muted)
                    .child(count.to_string())
            }))
            .map(|row| dragged_and_dropped_on(row, folder, palette, cx))
            .on_mouse_down(MouseButton::Right, self.on_collection_menu(folder, cx))
            .on_click(move |_, window, cx| {
                window.dispatch_action(
                    Box::new(ShowCollection {
                        place: place.clone(),
                    }),
                    cx,
                )
            })
    }

    /// The field a collection is being named in, if it is.
    fn naming(&self, folder: &Path) -> Option<&Renaming> {
        self.renaming
            .as_ref()
            .filter(|renaming| renaming.folder && renaming.path == folder)
    }

    fn on_collection_menu(&self, folder: &Folder, cx: &mut Context<Self>) -> OnMouseDown {
        let folder = folder.rel.clone();
        Box::new(
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                // This row's menu, not the one behind it.
                cx.stop_propagation();
                menus::show(this.collection_menu(&folder), event.position, window, cx);
            }),
        )
    }

    // ----- The page --------------------------------------------------------------------

    pub(super) fn render_links(
        &mut self,
        frame: &columns::Frame,
        palette: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let list = if frame.list_shown {
            frame.list_width()
        } else {
            0.
        };
        let mut width = f32::from(window.viewport_size().width) - frame.sidebar_width() - list;
        if self.saved.details.is_some() {
            width -= details::ROOM;
        }
        let as_list = Session::global(cx).settings.links_as_list;
        let size = CardSize::of(cx);
        let across = if as_list { 1 } else { size.across(width) };
        if !as_list && self.saved.size != size {
            self.saved.keep_place(size, across, window, cx);
        }
        self.saved.across = across;
        let details = self.render_link_details(palette, window, cx);
        let place = self.links_place();
        let description = match &place {
            Place::Collection(folder) => self.folder_description(folder, cx),
            _ => None,
        };
        let nothing = self.library.links.is_empty() && self.library.collections.is_empty();
        let along_top = !nothing && !self.collections_in_sidebar(cx);
        if self.saved.reading.is_some() {
            let page = self.render_page(frame, width, palette, cx);
            return self.links_box(PAGE_CONTEXT, page, details, palette);
        }
        let page = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(self.render_links_header(frame, as_list, width, palette, window, cx))
            .child(div().flex_none().h(px(10.)))
            .children(along_top.then(|| self.render_pills(palette, cx)))
            .children(description.map(|description| {
                div()
                    .flex_none()
                    .px(px(22.))
                    .pb(px(10.))
                    .text_size(px(12.5))
                    .text_color(palette.secondary)
                    .child(description)
            }))
            .children(self.render_callouts(palette))
            .child(
                if matches!(place, Place::Tag(_))
                    && !(self.saved.shown.is_empty() && self.saved.tag_notes.is_empty())
                {
                    self.render_tag_page(as_list, palette, cx)
                } else if self.saved.shown.is_empty() {
                    self.render_no_links(nothing, palette, cx)
                } else {
                    self.render_shown_links(as_list, palette, cx)
                },
            );
        self.read_link_pictures(window, cx);
        self.links_box(LINKS_CONTEXT, page.into_any_element(), details, palette)
    }

    fn links_box(
        &self,
        context: &'static str,
        page: AnyElement,
        details: Option<AnyElement>,
        palette: &Palette,
    ) -> AnyElement {
        div()
            .id("links")
            .role(Role::Group)
            .aria_label(lang::common::links_label())
            .track_focus(&self.saved.focus)
            .key_context(context)
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .overflow_hidden()
            // The sheet that every other page is on.
            .border_l_1()
            .border_color(palette.hairline)
            .bg(palette.bg)
            .child(page)
            .children(details)
            .into_any_element()
    }

    fn render_links_header(
        &self,
        frame: &columns::Frame,
        as_list: bool,
        width: f32,
        palette: &Palette,
        window: &Window,
        cx: &App,
    ) -> impl IntoElement + use<> {
        let hover = palette.hover;
        let name = self.links_place_name();
        let count = match self.saved.shown.len() {
            _ if !self.scanned => String::new(),
            0 if self.library.links.is_empty() => String::new(),
            many => match self.saved.tag_notes.len() {
                0 => lang::common::links(many),
                notes => format!(
                    "{}, {}",
                    lang::common::links(many),
                    lang::common::notes(notes)
                ),
            },
        };
        let place = div()
            .id("links-place")
            .role(Role::Button)
            .aria_label(lang::links::said_sort_links(&name))
            .min_w_0()
            .h(px(28.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(5.))
            .rounded(px(7.))
            .text_size(px(14.))
            .font_weight(FontWeight::SEMIBOLD)
            .hover(move |style| style.bg(hover))
            .child(div().min_w_0().truncate().child(name))
            .child(icon(Icon::ChevronDown, 10., palette.muted))
            .tooltip(tip::plain(lang::links::sort_links()))
            .on_click(|_, window, cx| window.dispatch_action(Box::new(ShowLinkSortMenu), cx));
        let search = match &self.saved.search {
            Some(search) => render_search(search, palette, window, cx),
            None => header_button(
                "search-links",
                lang::links::search_links(),
                Icon::Search,
                palette,
            )
            .tooltip(tip::keyed_in(
                lang::links::search_links(),
                SearchLinks,
                LINKS_CONTEXT,
            ))
            .on_click(|_, window, cx| window.dispatch_action(Box::new(SearchLinks), cx))
            .into_any_element(),
        };
        let views = [
            ("links-as-cards", lang::common::cards(), Icon::Grid, false),
            ("links-as-list", lang::common::list(), Icon::Rows, true),
        ]
        .map(|(id, label, glyph, on)| {
            view_choice(
                id,
                label,
                glyph,
                on == as_list,
                SetLinksAsList { on },
                palette,
            )
        });
        Self::top_bar(frame, width < 620., palette)
            .child(Self::column_controls(frame, false, palette))
            .child(place)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.))
                    .text_color(palette.muted)
                    .map(|row| match self.render_checking(palette) {
                        Some(checking) => row.flex().child(checking),
                        None => row.child(count),
                    }),
            )
            .child(search)
            // Beside the details in a small window, the name needs the room more.
            .children(
                (!as_list && width >= 440. && !self.saved.shown.is_empty()).then(|| {
                    div().flex_none().w(px(96.)).ml(px(8.)).mr(px(4.)).child(
                        Slider::new(&self.saved.slider)
                            .accessibility_label(lang::links::size_of_the_cards()),
                    )
                }),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .mx(px(4.))
                    .p(px(SWITCH_INSET))
                    .rounded(px(8.))
                    .bg(palette.field)
                    .children(views),
            )
            .child(
                header_button(
                    "add-link",
                    lang::common::add_a_link_label(),
                    Icon::Plus,
                    palette,
                )
                .tooltip(tip::keyed_in(
                    lang::common::add_a_link_label(),
                    AddLink,
                    LINKS_CONTEXT,
                ))
                .on_click(|_, window, cx| window.dispatch_action(Box::new(AddLink), cx)),
            )
    }

    /// The collections along the top: every link, each collection, those in none, and a
    /// button for another. What is inside the one that is chosen has a row of its own.
    fn render_pills(&self, palette: &Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let place = self.links_place();
        let row = || {
            div()
                .flex()
                .flex_none()
                .flex_wrap()
                .items_center()
                .gap(px(4.))
                .pt(px(2.))
        };
        let mut top = row().child(self.pill(
            "links-all".into(),
            lang::common::all().into(),
            Place::All,
            place == Place::All,
            None,
            palette,
        ));
        for folder in &self.library.collections {
            top = top.child(self.collection_pill(folder, &place, palette, cx));
        }
        let unsorted = PathBuf::from(&self.links_folder);
        top = top
            .child(
                self.pill(
                    "links-unsorted".into(),
                    lang::links::unsorted().into(),
                    Place::Unsorted,
                    place == Place::Unsorted,
                    Some(palette.muted),
                    palette,
                )
                .accepts_links(unsorted.clone(), palette)
                .accepts_collections(unsorted, palette),
            )
            .child(
                header_button(
                    "add-collection",
                    lang::links::new_collection_label(),
                    Icon::Plus,
                    palette,
                )
                .h(px(26.))
                .tooltip(tip::plain(lang::links::new_collection_label()))
                .on_click(|_, window, cx| {
                    let new = NewCollection {
                        parent: None,
                        link: None,
                    };
                    window.dispatch_action(Box::new(new), cx);
                }),
            );
        let dead = self.dead_links();
        if dead > 0 {
            top = top.child(self.pill(
                "links-dead".into(),
                lang::links::dead_links_label(dead).into(),
                Place::Dead,
                place == Place::Dead,
                Some(palette.status(Status::Warning).mark),
                palette,
            ));
        }
        let mut rows = div()
            .flex()
            .flex_none()
            .flex_col()
            .px(px(SIDE))
            .pb(px(10.))
            .child(top);
        let mut inside = self.library.collections.as_slice();
        if let Place::Collection(chosen) = &place {
            while let Some(folder) = inside.iter().find(|folder| chosen.starts_with(&folder.rel)) {
                inside = &folder.children;
                if !inside.is_empty() {
                    rows = rows.child(
                        row().children(
                            inside
                                .iter()
                                .map(|folder| self.collection_pill(folder, &place, palette, cx)),
                        ),
                    );
                }
            }
        }
        rows
    }

    fn collection_pill(
        &self,
        folder: &Folder,
        place: &Place,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        let on = matches!(place, Place::Collection(chosen) if chosen.starts_with(&folder.rel));
        let colour = self
            .folder_colour(&folder.rel, cx)
            .map_or(palette.muted, |colour| palette.folder_colour(colour));
        let id = SharedString::from(format!("collection {}", folder.rel.display()));
        let shows = Place::Collection(folder.rel.clone());
        if let Some(renaming) = self.naming(&folder.rel) {
            return div()
                .id(id)
                .flex()
                .items_center()
                .gap(px(6.))
                .h(px(26.))
                .px(px(10.))
                .text_size(px(12.5))
                .child(dot(8., colour))
                .child(name_field(renaming, palette).w(px(120.)).flex_none());
        }
        let pill = self.pill(
            id,
            folder.name.clone().into(),
            shows,
            on,
            Some(colour),
            palette,
        );
        dragged_and_dropped_on(pill, folder, palette, cx)
            .on_mouse_down(MouseButton::Right, self.on_collection_menu(folder, cx))
    }

    fn pill(
        &self,
        id: SharedString,
        name: SharedString,
        place: Place,
        on: bool,
        colour: Option<Hsla>,
        palette: &Palette,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        let hover = palette.hover;
        div()
            .id(id)
            .role(Role::RadioButton)
            .aria_label(name.clone())
            .aria_selected(on)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .h(px(26.))
            .px(px(10.))
            .rounded(px(7.))
            .text_size(px(12.5))
            .map(|pill| {
                if on {
                    pill.bg(palette.selection)
                        .text_color(palette.fg)
                        .font_weight(FontWeight::SEMIBOLD)
                } else {
                    pill.text_color(palette.secondary)
                        .hover(move |style| style.bg(hover))
                }
            })
            .children(colour.map(|colour| dot(8., colour)))
            .child(div().max_w(px(220.)).truncate().child(name))
            .on_click(move |_, window, cx| {
                window.dispatch_action(
                    Box::new(ShowCollection {
                        place: place.clone(),
                    }),
                    cx,
                );
            })
    }

    /// The page with no link on it, and what to do about that.
    fn render_no_links(&self, nothing: bool, palette: &Palette, cx: &App) -> AnyElement {
        let page = div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .pb(px(60.))
            .px(px(SIDE))
            .text_color(palette.muted);
        if !self.scanned {
            return page.into_any_element();
        }
        let says = |text: String| {
            div()
                .max_w(px(380.))
                .text_center()
                .line_height(relative(1.55))
                .child(text)
        };
        let add = div().mt(px(8.)).child(button(
            "add-first-link",
            lang::common::add_a_link(),
            Some(Box::new(AddLink)),
            palette,
        ));
        let typed = self.saved.typed(cx);
        let place = self.links_place();
        let page = if !typed.trim().is_empty() {
            let everywhere = (place != Place::All).then(|| {
                div().mt(px(8.)).child(button(
                    "search-every-link",
                    lang::links::search_every_link(),
                    Some(Box::new(ShowLinks)),
                    palette,
                ))
            });
            page.child(says(if place == Place::All {
                lang::links::no_links_match(typed.trim())
            } else {
                lang::links::no_links_match_here(typed.trim())
            }))
            .children(everywhere)
        } else if nothing {
            page.child(
                link_title(20.)
                    .text_color(palette.secondary)
                    .child(lang::links::nothing_saved_yet()),
            )
            .child(says(lang::links::paste_an_address_here_or_add().to_owned()))
            .child(add)
            .child(button(
                "import-links",
                lang::common::import_links(),
                Some(Box::new(ImportLinks)),
                palette,
            ))
        } else {
            page.child(says(match place {
                Place::All => lang::links::no_links_yet().to_owned(),
                // For a moment, until the page gives way to every link.
                Place::Tag(_) => String::new(),
                place => lang::links::nothing_in_yet_drag_a_link(place_name(&place)),
            }))
            .child(add)
        };
        page.into_any_element()
    }

    fn render_shown_links(
        &self,
        as_list: bool,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let across = self.saved.across;
        let palette = palette.clone();
        let rows = self.saved.shown.len().div_ceil(across);
        uniform_list(
            "links-shown",
            rows,
            cx.processor(move |this, rows: Range<usize>, window, cx| {
                let today = Session::global(cx).clock.today();
                let rows = rows
                    .map(|row| {
                        if as_list {
                            this.render_link_row(row, today, &palette, window, cx)
                        } else {
                            this.render_card_row(row, across, today, &palette, window, cx)
                        }
                    })
                    .collect::<Vec<_>>();
                this.read_link_pictures(window, cx);
                rows
            }),
        )
        .track_scroll(&self.saved.scroll)
        .flex_1()
        .min_h_0()
        .into_any_element()
    }

    /// The link on show at `row`, with its picture if it has been read.
    fn shown_link(&mut self, row: usize) -> Option<(SavedLink, Shown)> {
        let at = *self.saved.shown.get(row)?;
        let link = self.library.links.get(at)?.clone();
        let shown = self.picture_of(&link);
        Some((link, shown))
    }

    /// A link's picture, which is read if it has not been.
    fn picture_of(&mut self, link: &SavedLink) -> Shown {
        match &link.page.picture {
            None => Shown::None,
            Some(rel) => {
                let path = self.root.join(rel);
                match self.saved.pictures.get(&path) {
                    Some(picture) => Shown::Picture(picture),
                    None if self.saved.pictures.is_missing(&path) => Shown::Letter,
                    None => Shown::Reading,
                }
            }
        }
    }

    /// Whether the details on show are of this link, and whether the keyboard is on it.
    fn marks(&self, link: &SavedLink, window: &Window) -> (bool, bool) {
        let open = self
            .saved
            .details
            .as_ref()
            .is_some_and(|details| details.link == link.rel);
        let at = self.saved.at.as_ref() == Some(&link.rel)
            && self.saved.focus.is_focused(window)
            && window.last_input_was_keyboard();
        (open, at)
    }

    fn day_of(link: &SavedLink, today: Date) -> String {
        link.when()
            .map(|when| dates::relative_day(when.date, today))
            .unwrap_or_default()
    }

    fn render_card_row(
        &mut self,
        row: usize,
        across: usize,
        today: Date,
        palette: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let start = row * across;
        let cards: Vec<AnyElement> = (start..start + across)
            .map(|at| match self.shown_link(at) {
                Some((link, shown)) => self
                    .render_card(at, &link, shown, today, palette, window, cx)
                    .into_any_element(),
                // An empty place keeps the last row's cards in their columns.
                None => div().flex_1().min_w_0().into_any_element(),
            })
            .collect();
        div()
            .w_full()
            .h(px(CardSize::of(cx).row()))
            .flex()
            .gap(px(GAP))
            .px(px(SIDE))
            .pt(px(4.))
            .pb(px(12.))
            .children(cards)
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_card(
        &self,
        at: usize,
        link: &SavedLink,
        shown: Shown,
        today: Date,
        palette: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let page = &link.page;
        let (open, on) = self.marks(link, window);
        let has_picture = !matches!(shown, Shown::None);
        let art = has_picture.then(|| {
            div()
                .relative()
                .flex_none()
                .h(px(CardSize::of(cx).picture()))
                .w_full()
                // The card's corners: what is in a box is not cut to them.
                .rounded_t(px(12.))
                .bg(palette.code_background)
                .border_b_1()
                .border_color(palette.hairline)
                .map(|art| match shown {
                    Shown::Picture(picture) => art.child(shot(picture).rounded_t(px(12.))),
                    Shown::Letter => art.child(letter(&page.title, 30., palette)),
                    Shown::Reading | Shown::None => art,
                })
        });
        // The words under a picture have room for three lines between them.
        let (size, title_lines, about_lines) = if !has_picture {
            (17., 3, 5)
        } else {
            let width = self.saved.card_width(window);
            let wraps = title_width(&page.title, palette, window) > width - 24.;
            (14.5, 2, if wraps { 1 } else { 2 })
        };
        let title = link_title(size)
            .flex_none()
            .line_clamp(title_lines)
            .text_ellipsis()
            .child(page.title.clone());
        // While searching, a page that was found by its text says where.
        let about = self.saved.about(link);
        let about = (!about.is_empty()).then(|| {
            div()
                .flex_none()
                .mt(px(4.))
                .text_size(px(12.5))
                .line_height(px(18.))
                .text_color(palette.secondary)
                .line_clamp(about_lines)
                .text_ellipsis()
                .child(about)
        });
        let hover = palette.paper_shadow();
        self.linked_to(
            div()
                .id(("saved-link", at))
                .relative()
                .flex_1()
                .min_w_0()
                .h(px(CardSize::of(cx).height()))
                .flex()
                .flex_col()
                .rounded(px(12.))
                // The tint alone would let the card's own shadow through.
                .bg(if open {
                    palette.raised.blend(palette.selection)
                } else {
                    palette.raised
                })
                .shadow(if open || on {
                    palette.chosen_shadow()
                } else {
                    palette.control_shadow()
                })
                .when(!open && !on, |card| {
                    card.hover(move |style| style.shadow(hover))
                }),
            at,
            link,
            cx,
        )
        .children(art)
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .overflow_hidden()
                .px(px(12.))
                .pt(px(if has_picture { 9. } else { 14. }))
                .pb(px(10.))
                .child(title)
                .children(about)
                .child(div().flex_1())
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(11.))
                        .text_color(palette.muted)
                        .children(self.spot(link, palette, cx))
                        .child(div().flex_1().min_w_0().truncate().child(said_from(link)))
                        .child(self.day_or_dead(link, today, palette).flex_none()),
                ),
        )
        .child(
            // Over the picture, or with none, clear of the title.
            self.link_buttons(at, link, on, palette)
                .right(px(8.))
                .map(|bar| match has_picture {
                    true => bar.top(px(8.)),
                    false => bar.bottom(px(32.)),
                }),
        )
    }

    fn render_link_row(
        &mut self,
        row: usize,
        today: Date,
        palette: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some((link, shown)) = self.shown_link(row) else {
            return div().h(px(ROW)).into_any_element();
        };
        let page = &link.page;
        let about = self.saved.about(&link);
        let (open, on) = self.marks(&link, window);
        let hover = palette.hover;
        let thumb = div()
            .relative()
            .flex_none()
            .w(px(THUMB.0))
            .h(px(THUMB.1))
            .rounded(px(6.))
            .bg(palette.code_background)
            .map(|thumb| match shown {
                Shown::Picture(picture) => thumb.child(shot(picture).rounded(px(6.))),
                Shown::None | Shown::Letter => thumb.child(letter(&page.title, 18., palette)),
                Shown::Reading => thumb,
            });
        let tags = (self.saved.details.is_none() && !page.tags.is_empty()).then(|| {
            div().flex().flex_none().gap(px(4.)).children(
                page.tags
                    .iter()
                    .take(2)
                    .map(|tag| chip(tag, palette).into_any_element()),
            )
        });
        let words = div()
            .flex_1()
            .min_w_0()
            .child(link_title(15.).truncate().child(page.title.clone()))
            .child(
                div()
                    .flex()
                    .mt(px(1.))
                    .text_size(px(12.))
                    .child(
                        div()
                            .flex_none()
                            .max_w(relative(0.5))
                            .truncate()
                            .text_color(palette.muted)
                            .child(said_from(&link)),
                    )
                    .children((!about.is_empty()).then(|| {
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(palette.secondary)
                            .child(format!("\u{a0}· {about}"))
                    })),
            );
        let item = self
            .linked_to(
                div()
                    .id(("saved-link", row))
                    .relative()
                    .size_full()
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .pl(px(9.))
                    .pr(px(12.))
                    .rounded(px(10.))
                    .map(|item| match (open, on) {
                        (true, _) => item.bg(palette.selection),
                        (false, true) => item.bg(palette.selection).shadow(palette.chosen_shadow()),
                        _ => item.hover(move |style| style.bg(hover)),
                    }),
                row,
                &link,
                cx,
            )
            .child(thumb)
            .child(words)
            .children(tags)
            .child(
                div()
                    .flex_none()
                    .w(px(94.))
                    .text_right()
                    .text_size(px(11.))
                    .text_color(palette.muted)
                    .child(self.day_or_dead(&link, today, palette)),
            )
            .child(
                self.link_buttons(row, &link, on, palette)
                    .right(px(10.))
                    .top(px(16.)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(12.))
                    .right(px(12.))
                    .bottom_0()
                    .h(px(1.))
                    .bg(palette.hairline),
            );
        div()
            .w_full()
            .h(px(ROW))
            .px(px(SIDE))
            .child(item)
            .into_any_element()
    }

    /// What a card and a row do alike: a click opens the page, a right-click the menu, and
    /// it can be dragged on to a collection or out of the window.
    fn linked_to(
        &self,
        row: gpui_kit::Stateful<gpui_kit::Div>,
        at: usize,
        link: &SavedLink,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        let title = SharedString::from(link.page.title.clone());
        let (rel, pressed) = (link.rel.clone(), link.clone());
        let this = cx.weak_entity();
        row.role(Role::Link)
            .aria_label(title.clone())
            .aria_description(link.page.host())
            .group(SharedString::from(format!("saved-link-{at}")))
            .cursor_pointer()
            .on_drag(
                DraggedLink {
                    link: link.rel.clone(),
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
                row.interactivity()
                    .external_drag_payload(move |dragged: &DraggedLink, _, cx| {
                        this.update(cx, |this, _| {
                            files_to_drag(&this.root, std::slice::from_ref(&dragged.link), false)
                        })
                        .ok()
                    });
                row
            })
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    menus::show(this.link_menu(&pressed), event.position, window, cx);
                }),
            )
            .on_click(move |_, window, cx| {
                window.dispatch_action(Box::new(OpenSavedLink { link: rel.clone() }), cx);
            })
    }

    /// Copy Address and Details, which show while the card is pointed at.
    fn link_buttons(
        &self,
        at: usize,
        link: &SavedLink,
        on: bool,
        palette: &Palette,
    ) -> gpui_kit::Div {
        let bar = div().absolute();
        if link.cloud {
            return bar;
        }
        let hover = palette.field;
        let one = |id: &'static str, label: &'static str, glyph: Icon, action: Box<dyn Action>| {
            div()
                .id((id, at))
                .role(Role::Button)
                .aria_label(label)
                .w(px(26.))
                .h(px(24.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.))
                .hover(move |style| style.bg(hover))
                .child(icon(glyph, 14., palette.secondary))
                .tooltip(tip::plain(label))
                .on_click(move |_: &ClickEvent, window, cx| {
                    // The rest of the card opens the page.
                    cx.stop_propagation();
                    window.dispatch_action(action.boxed_clone(), cx);
                })
        };
        bar.flex()
            .gap(px(2.))
            .p(px(2.))
            .rounded(px(8.))
            .bg(palette.bg)
            .shadow(palette.paper_shadow())
            .opacity(if on { 1. } else { 0. })
            .group_hover(SharedString::from(format!("saved-link-{at}")), |bar| {
                bar.opacity(1.)
            })
            .children(can_be_read(link).then(|| {
                one(
                    "read-link",
                    lang::common::read(),
                    Icon::Read,
                    Box::new(ReadSavedLink {
                        link: link.rel.clone(),
                        passage: None,
                    }),
                )
            }))
            .child(one(
                "copy-address",
                lang::links::copy_address(),
                Icon::Copy,
                Box::new(CopyLinkAddress {
                    address: link.page.address.clone().into(),
                }),
            ))
            .child(one(
                "link-details",
                lang::links::details(),
                Icon::Info,
                Box::new(ShowLinkDetails {
                    link: link.rel.clone(),
                }),
            ))
    }

    /// A dot in the colour of the collection a link is in, unless that is the one on show.
    fn spot(&self, link: &SavedLink, palette: &Palette, cx: &App) -> Option<impl IntoElement> {
        let folder = link.folder();
        if !self.is_collection(folder)
            || self.selection == Selection::Links(Place::Collection(folder.to_path_buf()))
        {
            return None;
        }
        let colour = self
            .folder_colour(folder, cx)
            .map_or(palette.muted, |colour| palette.folder_colour(colour));
        Some(dot(7., colour))
    }
}

/// What there is to do about the changes to links.
enum Next {
    Wait,
    Done,
    Make(PathBuf, Task<Result<Option<PathBuf>>>),
}

/// What a card has where its picture goes.
enum Shown {
    /// The page gave none, so the words have the whole card.
    None,
    Reading,
    /// The file has gone, or cannot be read.
    Letter,
    Picture(Arc<RenderImage>),
}

impl Saved {
    /// How wide a card is, as the page was last laid out.
    fn card_width(&self, window: &Window) -> f32 {
        let list = f32::from(self.scroll.0.borrow().base_handle.bounds().size.width);
        let list = if list > 0. {
            list
        } else {
            f32::from(window.viewport_size().width)
        };
        let across = self.across as f32;
        (list - 2. * SIDE - GAP * (across - 1.)) / across
    }
}

fn title_width(title: &str, palette: &Palette, window: &mut Window) -> f32 {
    let mut face = font(SANS);
    face.weight = FontWeight::SEMIBOLD;
    let run = TextRun {
        len: title.len(),
        font: face,
        color: palette.fg,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window
        .text_system()
        .shape_line(title.to_owned().into(), px(14.5), &[run], None);
    f32::from(line.width)
}

/// Where a link is from: a server, or for a video the site and who made it.
fn said_from(link: &SavedLink) -> String {
    if link.cloud {
        lang::links::not_downloaded().to_owned()
    } else if link.page.detail.is_empty() {
        link.page.host()
    } else {
        link.page.detail.clone()
    }
}

fn dot(size: f32, colour: Hsla) -> gpui_kit::Div {
    div().flex_none().size(px(size)).rounded_full().bg(colour)
}

/// A tag as it is on a row and in a field.
fn chip(tag: &str, palette: &Palette) -> gpui_kit::Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(px(20.))
        .px(px(6.))
        .rounded(px(6.))
        .bg(palette.field)
        .font_family(SANS)
        .text_size(px(11.5))
        .text_color(palette.secondary)
        .child(div().text_color(palette.muted).child("#"))
        .child(tag.to_owned())
}

/// The field a collection's name is typed in, no higher than the name.
fn name_field(renaming: &Renaming, palette: &Palette) -> gpui_kit::Div {
    div()
        .px(px(5.))
        .rounded(px(5.))
        .bg(palette.field)
        .on_action(|_: &Escape, window, cx| {
            window.dispatch_action(CancelName.boxed_clone(), cx);
        })
        .child(
            Input::new(&renaming.input)
                .aria_label(lang::links::collection_name())
                .appearance(false)
                .bordered(false)
                .px_0()
                .py_0()
                .h_5()
                .text_size(px(13.)),
        )
}

fn render_search(search: &LinkSearch, palette: &Palette, window: &Window, cx: &App) -> AnyElement {
    let focused = search.input.read(cx).focus_handle(cx).is_focused(window);
    let hover = palette.hover;
    div()
        .id("link-search")
        .on_action(|_: &Escape, window, cx| {
            window.dispatch_action(Box::new(CloseLinkSearch), cx);
        })
        .w(px(240.))
        .h(px(28.))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.))
        .pl(px(9.))
        .pr(px(5.))
        .rounded(px(8.))
        .bg(palette.field)
        .when_focused(focused, palette)
        .child(icon(Icon::Search, 14., palette.muted))
        .child(
            div().flex_1().min_w_0().child(
                Input::new(&search.input)
                    .aria_label(lang::links::search_links())
                    .appearance(false)
                    .bordered(false)
                    .px_0()
                    .py_0()
                    .h_5()
                    .text_size(px(12.5)),
            ),
        )
        .child(
            div()
                .id("close-link-search")
                .role(Role::Button)
                .aria_label(lang::common::close_search())
                .size(px(18.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(5.))
                .hover(move |style| style.bg(hover))
                .child(icon(Icon::Close, 11., palette.muted))
                .tooltip(tip::with_key(lang::common::close_search(), "escape"))
                .on_click(|_, window, cx| window.dispatch_action(Box::new(CloseLinkSearch), cx)),
        )
        .into_any_element()
}

/// A link being dragged. It goes on a collection and not on a folder, where it would become
/// an ordinary note, and a note does not go on a collection.
#[derive(Clone)]
pub(super) struct DraggedLink {
    pub(super) link: PathBuf,
    title: SharedString,
}

/// A collection being dragged on to another, or out of the one it is in.
#[derive(Clone)]
pub(super) struct DraggedCollection {
    pub(super) rel: PathBuf,
    name: SharedString,
}

/// What a link or a collection can be dropped on. While one is over it, it has the
/// selection tint and a ring (the design document, section 8).
trait CollectionTarget: InteractiveElement + Sized {
    fn accepts_links(self, folder: PathBuf, palette: &Palette) -> Self {
        let tint = palette.selection;
        let ring = palette.drop_ring_shadow();
        self.drag_over::<DraggedLink>(move |style, _, _, _| style.bg(tint).shadow(ring.clone()))
            .on_drop(move |dragged: &DraggedLink, window, cx| {
                let action = MoveNotes {
                    notes: vec![dragged.link.clone()],
                    folder: folder.clone(),
                };
                window.dispatch_action(Box::new(action), cx);
            })
    }

    /// Takes a collection into `into`, unless it is that one, is in it already, or has it
    /// inside itself.
    fn accepts_collections(self, into: PathBuf, palette: &Palette) -> Self {
        let tint = palette.selection;
        let ring = palette.drop_ring_shadow();
        let target = into.clone();
        self.can_drop(move |dragged, _, _| {
            dragged
                .downcast_ref::<DraggedCollection>()
                .is_none_or(|dragged| can_move_folder(&dragged.rel, &target))
        })
        .drag_over::<DraggedCollection>(move |style, _, _, _| style.bg(tint).shadow(ring.clone()))
        .on_drop(move |dragged: &DraggedCollection, window, cx| {
            let action = MoveFolder {
                folder: dragged.rel.clone(),
                into: into.clone(),
            };
            window.dispatch_action(Box::new(action), cx);
        })
    }
}

impl<E: InteractiveElement + Sized> CollectionTarget for E {}

/// A collection's row or its button along the top can be dragged, and dropped on.
fn dragged_and_dropped_on(
    row: gpui_kit::Stateful<gpui_kit::Div>,
    folder: &Folder,
    palette: &Palette,
    cx: &Context<Workspace>,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let this = cx.weak_entity();
    let mut row = row
        .accepts_links(folder.rel.clone(), palette)
        .accepts_collections(folder.rel.clone(), palette)
        .on_drag(
            DraggedCollection {
                rel: folder.rel.clone(),
                name: folder.name.clone().into(),
            },
            |dragged, picked_up, _, cx| {
                cx.new(|_| DragPreview {
                    title: dragged.name.clone(),
                    picked_up,
                })
            },
        );
    row.interactivity()
        .external_drag_payload(move |dragged: &DraggedCollection, _, cx| {
            this.update(cx, |this, _| {
                files_to_drag(&this.root, std::slice::from_ref(&dragged.rel), true)
            })
            .ok()
        });
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_many_cards_as_fit_are_in_a_row() {
        let size = CardSize { least: 196. };
        assert_eq!(size.across(100.), 1);
        // Two cards of 196 and the gap between them, with 20 at each side.
        assert_eq!(size.across(447.), 1);
        assert_eq!(size.across(448.), 2);
        assert_eq!(size.across(1000.), 4);
        assert_eq!(
            (size.picture(), size.height(), size.row()),
            (118., 222., 238.)
        );
        let large = CardSize { least: 392. };
        assert_eq!((large.across(1000.), large.picture()), (2, 236.));
    }

    #[test]
    fn a_place_has_the_name_of_its_folder() {
        assert_eq!(place_name(&Place::All), "Links");
        assert_eq!(
            place_name(&Place::Collection("Links/Design/Type".into())),
            "Type"
        );
    }

    #[test]
    fn a_link_with_no_picture_has_a_letter() {
        assert_eq!(first_letter("“éclair”"), "É");
        assert_eq!(first_letter("…"), "");
    }
}

//! What a list is in order of, several notes selected in it at once, and the searches that
//! are kept (the plan, sections 3.1 and 3.8). The orders are `core`'s, and are chosen for
//! each list by itself, here and in the app.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use russmd_core::library::{self, Note, Order, SortBy};
use russmd_core::settings::{ListKey, Settings};
use russmd_core::{lang, link};

use super::commands::Command;
use super::picking::{Choice, Offer};
use super::{App, Ask, Column, Input, Place, To};
use crate::notes::Setting;

/// The notes that are selected together. There is none while it is only the one that is
/// chosen in the list.
#[derive(Default)]
pub struct Selected {
    notes: HashSet<PathBuf>,
    /// Where a run of them begins.
    anchor: Option<PathBuf>,
}

impl App {
    // ----- What is chosen in Settings, or here -----------------------------------------------

    /// The settings as they are now.
    pub fn settings_are(&mut self, settings: Settings) {
        if self.settings == settings {
            return;
        }
        // What b and v did here stays, until it is this that is changed in Settings.
        let columns = |settings: &Settings| (settings.terminal_sidebar, settings.terminal_list);
        if columns(&settings) != columns(&self.settings) {
            (self.sidebar, self.list) = columns(&settings);
            self.leave_hidden();
        }
        self.settings = settings;
        self.follow_folders();
        if let Place::Search(words) = &self.place
            && self.settings.kept_search(words).is_none()
        {
            self.go(Place::All, self.column);
        }
        self.search();
        // The note that is being written in stays.
        if self.editor.is_none() {
            self.aim();
        }
    }

    /// The folders that the app has a use for can have other names now, and what is in them is
    /// something else for it.
    fn follow_folders(&mut self) {
        let places = self.settings.places();
        let (daily, links, templates) = (places.daily, places.links, places.templates);
        if (daily, links, templates) == (&self.daily, &self.links, &self.templates) {
            return;
        }
        (self.daily, self.links, self.templates) =
            (daily.to_owned(), links.to_owned(), templates.to_owned());
        self.leave_what_has_gone();
        self.asks.push_back(Ask::ReadAgain);
    }

    /// Changes one thing, at once here and then in the file.
    pub(super) fn set(&mut self, setting: Setting) -> Option<Ask> {
        let mut settings = self.settings.clone();
        if !setting.put(&mut settings) {
            return None;
        }
        let dress = |settings: &Settings| (settings.highlight, settings.sidebar_colours.clone());
        if dress(&settings) != dress(&self.settings) {
            self.restyle(self.look.dressed(&settings));
        }
        self.settings_are(settings);
        self.keeping += 1;
        Some(Ask::Set(setting))
    }

    // ----- The order -------------------------------------------------------------------------

    /// Whether the list is of the daily notes' folder, from Today or from the folder's row.
    pub(super) fn lists_days(&self) -> bool {
        match &self.place {
            Place::Today => true,
            Place::Folder(folder) => folder == Path::new(&self.daily),
            _ => false,
        }
    }

    /// Whether the list of the days leaves this note out until it is asked for. One that is
    /// pinned was put there by the user, and stays.
    fn is_empty_day(&self, note: &Note) -> bool {
        note.is_empty_day(self.today) && !self.is_pinned(&note.rel)
    }

    /// Whether the list has the empty days in it, where it is of the days and there are any.
    pub fn empty_days(&self) -> Option<bool> {
        let mut notes = self.found.iter().flat_map(|found| &found.library.notes);
        (self.query.is_empty() && self.lists_days() && notes.any(|note| self.is_empty_day(note)))
            .then_some(self.settings.show_empty_days)
    }

    /// Whether All notes has the daily notes in it, where it is the list on show and there are
    /// any.
    pub fn days_in_all_notes(&self) -> Option<bool> {
        let mut notes = self.found.iter().flat_map(|found| &found.library.notes);
        (self.query.is_empty()
            && self.place == Place::All
            && notes.any(|note| note.daily.is_some()))
        .then_some(self.settings.days_in_all_notes)
    }

    /// Whether such a note is left out now.
    pub(super) fn leaves_out(&self, note: &Note) -> bool {
        !self.settings.show_empty_days
            && self.is_empty_day(note)
            && !self.kept_days.contains(&note.rel)
    }

    /// The empty days that are in the list though they are not asked for: the one that is
    /// chosen, which is the note on the page, and those that are selected.
    pub(super) fn days_to_keep(&self, chosen: Option<&Path>) -> Vec<PathBuf> {
        if self.empty_days() != Some(false) {
            return Vec::new();
        }
        let chosen = chosen.filter(|_| !self.unchosen);
        let notes = self.found.iter().flat_map(|found| &found.library.notes);
        notes
            .filter(|note| self.is_empty_day(note))
            .filter(|note| chosen == Some(&note.rel) || self.is_selected(&note.rel))
            .map(|note| note.rel.clone())
            .collect()
    }

    /// Something else is chosen: an empty day that was leaves the list.
    pub(super) fn tidy_days(&mut self) {
        let chosen = self.hits.get(self.hit).filter(|_| !self.unchosen);
        let stays = |day: &PathBuf| {
            self.is_selected(day) || chosen.is_some_and(|chosen| chosen.rel == *day)
        };
        if !self.kept_days.iter().all(stays) {
            self.search();
        }
    }

    /// The name of the list on show in the settings, if it is one of notes whose order can be
    /// chosen.
    fn list_key(&self) -> Option<ListKey> {
        match &self.place {
            Place::Today => Some(ListKey::folder(Path::new(&self.daily))),
            Place::All => Some(ListKey::all()),
            Place::Folder(folder) => Some(ListKey::folder(folder)),
            Place::Tag(key) => Some(ListKey::tag(key)),
            _ => None,
        }
    }

    pub(super) fn order(&self) -> Order {
        self.list_key().map_or_else(Order::default, |list| {
            self.settings.note_order(&list, self.lists_days())
        })
    }

    /// Whether the list has an order that can be chosen, if only its direction. What a search
    /// found has the best match first.
    pub fn can_order(&self) -> bool {
        self.query.is_empty() && (self.list_key().is_some() || self.place.links().is_some())
    }

    /// Whether what the notes are in order of can be chosen, and not only the direction.
    pub(super) fn can_sort_notes(&self) -> bool {
        self.query.is_empty() && self.list_key().is_some() && !self.lists_days()
    }

    /// Puts the notes that are listed in order of something, for the list of commands.
    pub(super) fn sort_by(&mut self, by: SortBy) -> Option<Ask> {
        let list = self.list_key().filter(|_| self.can_sort_notes())?;
        self.set(Setting::Sort(list, by))
    }

    /// The menu under the name of the list: its order, the one it is in ticked.
    pub(super) fn sort_menu(&self) -> Vec<Offer> {
        let item = |name: &str, on: bool, setting: Setting| {
            Offer::new(name.to_owned(), "", Choice::Do(Command::Set(setting))).ticked(on)
        };
        if !self.can_order() {
            return Vec::new();
        }
        let ways = [false, true];
        let Some(list) = self.list_key() else {
            let order = self.settings.links_order();
            let mut menu: Vec<Offer> = link::SortBy::ALL
                .map(|by| item(by.label(), by == order.by, Setting::SortLinks(by)))
                .into();
            menu.push(Offer::rule());
            let directions = order.by.directions().into_iter().zip(ways);
            menu.extend(
                directions
                    .map(|(name, on)| item(name, on == order.reversed, Setting::LinksReversed(on))),
            );
            let new = Command::NewFolder(PathBuf::from(&self.links), None);
            let name = lang::links::new_collection().to_owned();
            menu.push(Offer::rule());
            menu.push(Offer::new(name, "", Choice::Do(new)).ticked(false));
            let (name, check) = if self.is_checking() {
                (lang::links::stop_checking_links(), Command::StopChecking)
            } else {
                (lang::common::check_for_dead_links(), Command::CheckLinks)
            };
            menu.push(Offer::new(name.to_owned(), "", Choice::Do(check)).ticked(false));
            return menu;
        };
        let order = self.order();
        let mut menu = Vec::new();
        if let Order::By { sort, .. } = order {
            menu.extend(SortBy::ALL.map(|by| {
                let setting = Setting::Sort(list.clone(), by);
                item(by.label(), by == sort, setting)
            }));
            menu.push(Offer::rule());
        }
        let directions = order.directions().into_iter().zip(ways);
        menu.extend(directions.map(|(name, on)| {
            let setting = Setting::Reversed(list.clone(), on);
            item(name, on == order.is_reversed(), setting)
        }));
        if self.board_place().is_some() {
            let name = lang::board::show_notes_as_a_board().to_owned();
            let on = self.shows_notes_as_board();
            menu.push(Offer::rule());
            menu.push(Offer::new(name, "B", Choice::Do(Command::NotesAsBoard)).ticked(on));
        }
        if self.place == Place::All {
            let on = self.settings.days_in_all_notes;
            let name = lang::calendar::show_daily_notes();
            menu.push(Offer::rule());
            menu.push(item(name, on, Setting::DaysInAllNotes(!on)));
        }
        if let Some(on) = self.empty_days() {
            let name = lang::commands::show_empty_daily_notes();
            menu.push(Offer::rule());
            menu.push(item(name, on, Setting::ShowEmptyDays(!on)));
        }
        menu
    }

    // ----- Several notes ---------------------------------------------------------------------

    /// Whether the list is one that several notes can be selected in. What is in the Trash,
    /// the links, the todos and what a search found are gone through one at a time, as in the
    /// app.
    fn can_select(&self) -> bool {
        self.query.is_empty() && self.list_key().is_some() && self.editor.is_none()
    }

    pub fn is_selected(&self, rel: &Path) -> bool {
        self.selected.notes.contains(rel)
    }

    /// Whether notes are selected, and are not just the one that is chosen in the list.
    pub fn has_selected(&self) -> bool {
        match self.selected.notes.len() {
            0 => false,
            1 => {
                let chosen = self.hits.get(self.hit).filter(|_| !self.unchosen);
                chosen.is_none_or(|hit| !self.is_selected(&hit.rel))
            }
            _ => true,
        }
    }

    /// The selected notes, in the order of the list.
    pub fn all_selected(&self) -> Vec<PathBuf> {
        let mut listed = self.listed_notes();
        listed.retain(|rel| self.is_selected(rel));
        listed
    }

    /// The notes of the list: not a day that has none yet, and not the links of a tag.
    fn listed_notes(&self) -> Vec<PathBuf> {
        let listed = self.hits.iter().filter(|hit| self.has(&hit.rel));
        listed.map(|hit| hit.rel.clone()).collect()
    }

    pub(super) fn let_go_of_selected(&mut self) {
        self.selected = Selected::default();
    }

    /// Selects a row's note as well as the others, or leaves it out. Until then it is the one
    /// that is chosen that is selected.
    pub(super) fn toggle_selected(&mut self, at: usize) {
        if !self.can_select() {
            return;
        }
        let Some(rel) = self.hits.get(at).map(|hit| hit.rel.clone()) else {
            return;
        };
        let Some(note) = self.a_note(Some(rel)) else {
            return;
        };
        let first = self.hits.get(self.hit).filter(|_| !self.unchosen);
        let first = first.filter(|hit| self.selected.notes.is_empty() && self.has(&hit.rel));
        if let Some(first) = first.filter(|_| at != self.hit) {
            self.selected.notes.insert(first.rel.clone());
        }
        if !self.selected.notes.remove(&note) {
            self.selected.notes.insert(note.clone());
        }
        self.selected.anchor = Some(note);
        self.choose_row(at);
    }

    /// Selects every note from where the selection began to this row.
    pub(super) fn select_to(&mut self, at: usize) {
        if !self.can_select() {
            return;
        }
        let Some(to) = self.hits.get(at).map(|hit| hit.rel.clone()) else {
            return;
        };
        if !self.has(&to) {
            return;
        }
        let listed = self.listed_notes();
        let chosen = self.hits.get(self.hit).filter(|_| !self.unchosen);
        let chosen = chosen.map(|hit| hit.rel.clone());
        let began = self.selected.anchor.clone();
        let began = began.filter(|_| !self.selected.notes.is_empty());
        let anchor = began.or(chosen).filter(|rel| listed.contains(rel));
        let anchor = anchor.unwrap_or_else(|| to.clone());
        let run = library::between(&listed, &anchor, &to).iter().cloned();
        self.selected.notes = run.collect();
        self.selected.anchor = Some(anchor);
        self.choose_row(at);
        // One alone is the one that is chosen, as it is without any of this.
        if self.selected.notes.len() < 2 {
            self.let_go_of_selected();
        }
    }

    /// `⇧↓` and `⇧↑`: one more note, or one fewer.
    pub(super) fn select_by(&mut self, by: isize) {
        let to = self.hit.saturating_add_signed(by);
        if to != self.hit {
            self.select_to(to);
        }
    }

    pub(super) fn select_all(&mut self) {
        if self.can_select() {
            // The board has them all as well, and stays.
            if !self.is_on_note_board() {
                self.column = Column::List;
            }
            self.selected = Selected {
                notes: self.listed_notes().into_iter().collect(),
                anchor: None,
            };
        }
    }

    /// Selects a note on the board as well as the others, or leaves it out. None is chosen in
    /// the list then.
    pub(super) fn turn_selected(&mut self, rel: PathBuf) {
        if !self.selected.notes.remove(&rel) {
            self.selected.notes.insert(rel.clone());
        }
        self.selected.anchor = Some(rel);
    }

    fn choose_row(&mut self, at: usize) {
        self.home();
        (self.hit, self.unchosen, self.column) = (at, false, Column::List);
    }

    /// The list has been made again. A note that is not in it is not selected.
    pub(super) fn tidy_selected(&mut self) {
        if self.selected.notes.is_empty() {
            return;
        }
        let listed: HashSet<&Path> = self.hits.iter().map(|hit| hit.rel.as_path()).collect();
        self.selected
            .notes
            .retain(|rel| listed.contains(rel.as_path()));
    }

    pub(super) fn selected_follow(&mut self, follow: impl Fn(&mut PathBuf)) {
        let mut notes: Vec<PathBuf> = self.selected.notes.drain().collect();
        notes
            .iter_mut()
            .chain(&mut self.selected.anchor)
            .for_each(follow);
        self.selected.notes = notes.into_iter().collect();
    }

    /// What is done to a note is done to all that are selected, if it is one of them. What it
    /// is instead of a note is said.
    pub(super) fn notes_at(&mut self, on: Option<PathBuf>) -> Option<Vec<PathBuf>> {
        if on.as_ref().is_some_and(|rel| self.is_selected(rel)) {
            return Some(self.all_selected());
        }
        self.a_note(on).map(|note| vec![note])
    }

    // ----- Searches --------------------------------------------------------------------------

    /// The words that are searched for, if they can be kept. The links have no such list.
    pub(super) fn words_to_keep(&self) -> Option<String> {
        let words = self.query.text().trim().to_owned();
        (!words.is_empty() && self.place.links().is_none()).then_some(words)
    }

    /// The line at the foot, for the name of the search for these words.
    pub(super) fn begin_keeping(&mut self, words: String) {
        let kept = self.settings.kept_search(&words);
        let name = kept.map_or(&words, |kept| &kept.name);
        let mut input = Input::default();
        input.insert(name);
        self.typing = Some((To::Search { words }, input));
    }

    /// Keeps it under the name that was typed. With none it has its words for one.
    pub(super) fn keep_search(&mut self, name: String, words: String) -> Option<Ask> {
        let ask = self.set(Setting::KeepSearch {
            name,
            words: words.clone(),
        });
        // Its row is the one that is chosen, while it is what is searched for.
        if self.query.text().trim() == words {
            self.searching = false;
            self.place = Place::Search(words);
        }
        ask
    }
}

//! Going from the note that is read to others: along its links, to what links to it, and
//! back again. A note that was gone to is on top of the one the list has chosen, which is
//! under it for as long as the same row is.

use std::path::{Path, PathBuf};

use russmd_core::passage;
use russmd_core::reading::{self, LinkTarget};
use russmd_core::todo::Item;
use russmd_core::{lang, link, links};

use super::{App, Ask, Column, Errand, Input, Place, Shown};
use crate::notes::clean;
use crate::render::{Goes, Mark};

/// The lines kept between a link that is gone to and the edge of the page.
const NEAR: usize = 2;

/// Where the page was when what links to a note was asked for.
pub(super) struct Before {
    place: Place,
    column: Column,
    query: Input,
    hit: Option<PathBuf>,
    row: usize,
    trail: Vec<Option<Shown>>,
    shown: Option<Shown>,
}

impl Before {
    /// Has every path in it changed by `follow`.
    pub(super) fn follow(&mut self, follow: &impl Fn(&mut PathBuf)) {
        let shown = self.trail.iter_mut().chain([&mut self.shown]).flatten();
        shown.for_each(|shown| follow(&mut shown.rel));
        self.hit.iter_mut().for_each(follow);
        if let Place::Folder(path) | Place::Collection(path) | Place::LinksTo(path) =
            &mut self.place
        {
            follow(path);
        }
    }
}

impl App {
    // ----- The trail -------------------------------------------------------------------------

    /// Whether there is still something to show for `rel`. Today's note need not be written.
    pub(super) fn is_there(&self, rel: &Path) -> bool {
        self.has(rel)
            || self.ready_made(rel).is_some()
            || self.saved(rel).is_some()
            || self.binned(rel).is_some()
            || rel == self.today_rel()
            || self
                .empty_day
                .is_some_and(|day| rel == self.rel_of_day(day))
    }

    /// Shows the note at `rel` on top of the one that is read, from the place `from` in it.
    pub(super) fn visit(&mut self, rel: PathBuf, from: Option<usize>) {
        self.let_go_of_info();
        let was = self.shown.replace(Shown {
            from,
            ..Shown::new(rel)
        });
        self.trail.push(was);
        self.column = Column::Note;
    }

    /// Goes back to the note a link was followed from. `false` if none was.
    pub(super) fn back(&mut self) -> bool {
        while let Some(before) = self.trail.pop() {
            let there = before.as_ref().is_none_or(|was| self.is_there(&was.rel));
            if there {
                self.shown = before;
                if self.shown.is_none() && !self.is_on_note_board() {
                    self.column = Column::List;
                }
                return true;
            }
        }
        false
    }

    /// Goes back to the note the list has chosen.
    pub(super) fn home(&mut self) {
        if !self.trail.is_empty() {
            self.shown = self.trail.swap_remove(0);
            self.trail.clear();
        }
    }

    /// Whether a link was followed to the note that is shown.
    pub fn is_visiting(&self) -> bool {
        !self.trail.is_empty()
    }

    // ----- Links and boxes -------------------------------------------------------------------

    /// What can be followed or ticked in the note, each with the line it is on. Nothing
    /// until the note has been drawn as it is now.
    fn marks(&self) -> impl Iterator<Item = (usize, &Mark)> {
        let rel = self.shown.as_ref().map(|shown| &shown.rel);
        self.kept
            .as_ref()
            .filter(|kept| Some(&kept.rel) == rel && kept.scan == self.scan)
            .into_iter()
            .flat_map(|kept| kept.lines.iter().enumerate())
            .flat_map(|(line, drawn)| drawn.marks.iter().map(move |mark| (line, mark)))
    }

    /// The link or the box that is chosen, while it is in view.
    pub fn chosen_mark(&self) -> Option<&Mark> {
        let shown = self.shown.as_ref()?;
        let nth = shown.chosen?;
        let view = shown.scroll..shown.scroll + self.note_height;
        self.marks()
            .find(|(line, mark)| mark.nth == nth && view.contains(line))
            .map(|(_, mark)| mark)
    }

    /// Where in the note the line begins that has what `goes` there: the one by the number
    /// `nth`, if it is, or the first.
    pub(super) fn place_of_mark(&self, nth: Option<usize>, goes: &Goes) -> Option<usize> {
        let there = || self.marks().filter(|(_, mark)| mark.goes == *goes);
        let chosen = there().find(|(_, mark)| Some(mark.nth) == nth);
        let (line, _) = chosen.or_else(|| there().next())?;
        Some(self.kept.as_ref()?.lines.get(line)?.at)
    }

    /// The address of the web page that the chosen link or card goes to.
    pub fn chosen_page(&self) -> Option<&str> {
        match &self
            .chosen_mark()
            .filter(|_| self.column == Column::Note)?
            .goes
        {
            Goes::Address(address) => link::address(address).is_ok().then_some(address),
            _ => None,
        }
    }

    /// Chooses the next link or box, or the one before, beginning with those in view.
    /// `false` when there are no more that way.
    pub(super) fn next_mark(&mut self, on: bool) -> bool {
        let mut marks: Vec<(usize, usize)> =
            self.marks().map(|(line, mark)| (line, mark.nth)).collect();
        // One that is folded is gone to where it begins.
        marks.dedup_by_key(|(_, nth)| *nth);
        let now = self.chosen_mark().map(|mark| mark.nth);
        let height = self.note_height;
        let Some(shown) = &mut self.shown else {
            return false;
        };
        let at = now.and_then(|now| marks.iter().position(|(_, nth)| *nth == now));
        let next = match (at, on) {
            (Some(at), true) => marks.get(at + 1),
            (Some(at), false) => at.checked_sub(1).and_then(|at| marks.get(at)),
            (None, true) => marks.iter().find(|(line, _)| *line >= shown.scroll),
            (None, false) => marks
                .iter()
                .rfind(|(line, _)| *line < shown.scroll + height),
        };
        let Some(&(line, nth)) = next else {
            shown.chosen = None;
            return false;
        };
        shown.chosen = Some(nth);
        let near = NEAR.min(height.saturating_sub(1) / 2);
        let least = (line + near + 1).saturating_sub(height);
        shown.scroll = shown
            .scroll
            .clamp(least, line.saturating_sub(near).max(least));
        true
    }

    /// Follows a link, or ticks a box.
    pub(super) fn act(&mut self, goes: &Goes) -> Option<Ask> {
        match goes {
            Goes::Box(at) => self.tick_box(*at),
            Goes::Wiki(inner) => self.follow_wiki(inner),
            Goes::Address(address) => self.follow_address(address),
            Goes::Heading(at) => self.toggle_fold(*at),
            Goes::Code(code) => {
                self.copied = Some(code.clone());
                self.say(lang::common::copied().to_owned(), false);
                None
            }
            Goes::Diagram(source) => self.open_diagram(source),
            Goes::Image(address) => {
                self.save_image(address);
                None
            }
            Goes::Passage(words) => {
                self.go_to_passage(words);
                None
            }
        }
    }

    /// Whether what is chosen in the note is a box or a heading, which `space` is for.
    pub(super) fn is_on_box_or_heading(&self) -> bool {
        let goes = self.chosen_mark().map(|mark| &mark.goes);
        matches!(goes, Some(Goes::Heading(_))) || self.chosen_box().is_some()
    }

    pub(super) fn text_of(&self, rel: &Path) -> Option<&str> {
        let index = &self.found.as_ref()?.index;
        index.text(rel).or_else(|| self.ready_made(rel))
    }

    /// The text of the ready-made template at `rel`, which has no file until it is changed.
    pub fn ready_made(&self, rel: &Path) -> Option<&'static str> {
        let text = self.settings.ready_made_at(&self.root, rel)?;
        (self.file.is_none() && !self.has(rel)).then_some(text)
    }

    /// Whether it is a ready-made template that is shown.
    pub fn is_on_ready_made(&self) -> bool {
        let shown = self.shown.as_ref();
        shown.is_some_and(|shown| self.ready_made(&shown.rel).is_some())
    }

    fn follow_wiki(&mut self, inner: &str) -> Option<Ask> {
        let from = self.shown.as_ref()?.rel.clone();
        let parts = links::parts(inner);
        let heading = parts.heading.filter(|heading| !heading.is_empty());
        if parts.target.is_empty() {
            self.go_to_heading(heading?);
            return None;
        }
        // It leads to the notes, which this file is not one of.
        if self.file.is_some() {
            return Some(Ask::LeaveFile(Some(Errand::Wiki(inner.to_owned()))));
        }
        let names = self.found.as_ref()?.index.names();
        if let Some(rel) = names.resolve(&from, parts.target).map(Path::to_path_buf) {
            self.visit_at(rel, heading);
            return None;
        }
        let Some(new) = links::new_note(&self.daily, &from, parts.target) else {
            self.say(
                lang::problems::this_link_cannot_name_a_note().to_owned(),
                true,
            );
            return None;
        };
        // Following it makes the note, as in the app, once it has been said that it will.
        let offered = self.offered.take().filter(|_| self.said.is_some());
        if offered.as_ref() == Some(&new) {
            return Some(Ask::Make(new));
        }
        let title = clean(&new.title);
        self.say(lang::terminal::there_is_no_note_called_yet(&title), false);
        self.offered = Some(new);
        None
    }

    /// Goes to the note that a wiki link in a file from elsewhere names.
    pub(super) fn find_note_called(&mut self, inner: &str) {
        let parts = links::parts(inner);
        let found = self.found.as_ref().and_then(|found| {
            let names = found.index.names();
            let rel = names.resolve(Path::new(""), parts.target)?;
            Some(rel.to_path_buf())
        });
        match found {
            Some(rel) => self.visit_at(rel, parts.heading),
            None => self.say(lang::terminal::that_note_is_not_there().to_owned(), true),
        }
    }

    fn follow_address(&mut self, address: &str) -> Option<Ask> {
        let from = self.shown.as_ref()?.rel.clone();
        match reading::link_target(&from, address) {
            LinkTarget::Web(address) if address.starts_with("mailto:") => {
                return Some(Ask::Open(address));
            }
            // It is looked at again: only an address of the web is opened as one.
            LinkTarget::Web(address) => match link::address(&address) {
                Ok(address) => return Some(Ask::Open(address)),
                Err(problem) => self.say(problem.to_string(), true),
            },
            LinkTarget::App(address) => return Some(Ask::Open(address)),
            LinkTarget::Note(rel) if self.is_there(&rel) => {
                let heading = address.split_once('#').map(|(_, heading)| heading);
                self.visit_at(rel, heading);
            }
            LinkTarget::Note(rel) if self.file.is_some() => return self.follow_to_file(&rel),
            LinkTarget::File(rel) if self.file.is_some() => {
                return Some(Ask::ShowFile(self.root.join(rel)));
            }
            LinkTarget::Tag(tag) if self.file.is_some() => {
                return Some(Ask::LeaveFile(Some(Errand::Tag(tag))));
            }
            LinkTarget::Note(_) => {
                self.say(lang::terminal::that_note_is_not_there().to_owned(), true)
            }
            LinkTarget::Anchor => self.go_to_heading(address.trim().trim_start_matches('#')),
            LinkTarget::Wiki { .. } | LinkTarget::Tag(_) => {}
            LinkTarget::File(_) => {
                self.say(lang::terminal::that_is_a_file_press_o().to_owned(), false)
            }
            LinkTarget::Other => {
                self.say(
                    lang::terminal::that_link_cannot_be_opened_from().to_owned(),
                    true,
                );
            }
        }
        None
    }

    fn visit_at(&mut self, rel: PathBuf, heading: Option<&str>) {
        let from = heading.and_then(|heading| heading_at(self.text_of(&rel)?, heading));
        self.visit(rel, from);
    }

    /// Goes to a heading of the note that is shown.
    fn go_to_heading(&mut self, heading: &str) {
        let rel = self.shown.as_ref().map(|shown| shown.rel.clone());
        let at = rel.and_then(|rel| heading_at(self.text_of(&rel)?, heading));
        match (at, &mut self.shown) {
            (Some(at), Some(shown)) => {
                shown.from = Some(at);
                shown.chosen = None;
            }
            _ => self.say(
                lang::terminal::there_is_no_heading_of_that().to_owned(),
                true,
            ),
        }
    }

    /// The todo whose box is chosen in the note.
    pub(super) fn chosen_box(&self) -> Option<(PathBuf, Item)> {
        let Goes::Box(at) = self.chosen_mark()?.goes else {
            return None;
        };
        self.box_at(at)
    }

    /// The todo whose box begins at `at` in the note that is shown.
    fn box_at(&self, at: usize) -> Option<(PathBuf, Item)> {
        let rel = &self.shown.as_ref()?.rel;
        let task = passage::tasks(self.text_of(rel)?)
            .into_iter()
            .find(|task| task.marker.start == at)?;
        Some((rel.clone(), Item::of(&task)))
    }

    fn tick_box(&mut self, at: usize) -> Option<Ask> {
        let (rel, item) = self.box_at(at)?;
        if !self.has(&rel) {
            self.say(
                lang::terminal::a_saved_page_is_changed_in().to_owned(),
                false,
            );
            return None;
        }
        let done = !item.done;
        self.just_ticked.push((rel.clone(), item.text.clone()));
        // The next of one that comes round is written above it, and would be the one that is
        // chosen after that.
        if done
            && item.every.is_some()
            && let Some(shown) = &mut self.shown
        {
            shown.chosen = None;
        }
        self.changing(Ask::Tick { rel, item, done })
    }

    // ----- What links here -------------------------------------------------------------------

    /// Lists the notes that link to the one that is shown.
    pub(super) fn list_links_here(&mut self) {
        let (Some(shown), Some(found)) = (&self.shown, &self.found) else {
            return;
        };
        let place = Place::LinksTo(shown.rel.clone());
        if self.place == place {
            return;
        }
        if found.index.backlinks(&shown.rel).is_empty() {
            self.say(
                lang::terminal::no_other_note_links_to_this().to_owned(),
                false,
            );
            return;
        }
        let before = Before {
            place: self.place.clone(),
            column: self.column,
            query: self.query.clone(),
            hit: self.hits.get(self.hit).map(|hit| hit.rel.clone()),
            row: self.row,
            trail: std::mem::take(&mut self.trail),
            shown: self.shown.take(),
        };
        let mut befores = std::mem::take(&mut self.befores);
        befores.push(before);
        self.go(place, Column::List);
        self.befores = befores;
    }

    /// Goes back to where that was asked for.
    pub(super) fn leave_links_here(&mut self) {
        let mut befores = std::mem::take(&mut self.befores);
        let Some(before) = befores.pop() else {
            self.go(Place::All, Column::List);
            return;
        };
        self.go(before.place, before.column);
        self.query = before.query;
        self.search();
        if let Some(rel) = before.hit
            && let Some(at) = self.hits.iter().position(|hit| hit.rel == rel)
        {
            self.hit = at;
        }
        self.row = before.row;
        self.settle_row(true);
        self.trail = before.trail;
        self.shown = before.shown;
        self.befores = befores;
    }
}

/// Where a heading a link names is, as it is written or as an address has it.
fn heading_at(text: &str, heading: &str) -> Option<usize> {
    let plain = reading::percent_decode(heading);
    links::heading(text, &plain)
        .or_else(|| links::heading(text, &plain.replace('-', " ")))
        .map(|range| range.start)
}

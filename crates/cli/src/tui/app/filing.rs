//! Moving, renaming, copying and deleting notes, taking that back, and the Trash. What is
//! asked for is done one job after another, each once the notes have been read again after
//! the last, so that a link is never looked for under a name its note no longer has.

use std::path::{Path, PathBuf};

use russmd_core::filing::{Change, Step, Way, followed, stem_of};
use russmd_core::library::Folder;
use russmd_core::retagging;
use russmd_core::{dates, lang, links, template};

use super::picking::{Choice, For, Offer, Picker};
use super::{App, Ask, Column, Hit, Input, Place, To, Told, binned_in, briefly, found_at, saved};
use crate::notes::{Binned, Filed, Job, shown};

/// Something asked for.
pub(super) enum Wanted {
    Job(Job),
    Pin { notes: Vec<PathBuf>, pinned: bool },
    Undo,
    Redo,
}

/// How far the job that is being done has got.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Doing {
    #[default]
    Nothing,
    /// It has been asked for.
    Job,
    /// It is done, and the notes are being read again.
    Reading,
}

/// What is to be moved.
pub(super) enum Going {
    Notes(Vec<PathBuf>),
    /// A saved page, which goes to a collection.
    Link(PathBuf),
    Folder(PathBuf),
}

/// A folder that something can be moved to.
pub(super) struct Into {
    pub rel: PathBuf,
    pub name: String,
    /// The folders it is in, as words.
    pub above: String,
    pub depth: usize,
}

impl Into {
    /// `top`, by the name a menu has for it, and every folder in it.
    pub(super) fn all<'a>(
        top: (PathBuf, &str),
        folders: impl IntoIterator<Item = &'a Folder>,
    ) -> Vec<Into> {
        let mut all = vec![Into {
            rel: top.0.clone(),
            name: top.1.to_owned(),
            above: String::new(),
            depth: 0,
        }];
        all.extend(Folder::all(folders).into_iter().map(|(folder, depth)| {
            let above = folder.rel.parent().unwrap_or(Path::new(""));
            let above = above.strip_prefix(&top.0).unwrap_or(above);
            Into {
                rel: folder.rel.clone(),
                name: folder.name.clone(),
                above: shown(above).replace('/', " / "),
                depth,
            }
        }));
        all
    }
}

impl App {
    // ----- The jobs --------------------------------------------------------------------------

    pub(super) fn file(&mut self, wanted: Wanted) -> Option<Ask> {
        self.waiting.push_back(wanted);
        self.next_job()
    }

    /// Asks for a change to a todo, which Undo waits for: it is about the last thing done.
    pub(super) fn changing(&mut self, ask: Ask) -> Option<Ask> {
        self.changing += 1;
        Some(ask)
    }

    /// A todo was changed, or could not be.
    pub(super) fn changed(&mut self, changed: Result<Option<Step>, String>) {
        self.changing = self.changing.saturating_sub(1);
        match changed {
            Ok(Some(step)) => self.steps.done(Way::Forward, step),
            Ok(None) => {}
            Err(problem) => self.told(Told::Failed(problem)),
        }
        let next = self.next_job();
        self.asks.extend(next);
    }

    /// Notes were given a status, and some may not have been.
    pub(super) fn statuses_set(&mut self, step: Option<Step>, problems: Vec<String>) {
        self.changed(Ok(step));
        if let Some(problem) = problems.into_iter().next() {
            self.told(Told::Failed(problem));
        }
    }

    /// The next job, if none is being done.
    pub(super) fn next_job(&mut self) -> Option<Ask> {
        if self.doing != Doing::Nothing || self.changing > 0 {
            return None;
        }
        // Text is moved out of a note once that has been closed. If it cannot be saved, or is
        // written in again, nothing is.
        if let Some(Wanted::Job(Job::MoveToNewNote { .. })) = self.waiting.front()
            && let Some(editor) = &self.editor
        {
            if !editor.is_closing() {
                self.waiting.pop_front();
            }
            return None;
        }
        let wanted = self.waiting.pop_front()?;
        // A version that was put in the note that is read comes before what was done to notes.
        if matches!(wanted, Wanted::Undo | Wanted::Redo)
            && let Some(ask) = self.turn_restore(matches!(wanted, Wanted::Undo))
        {
            return Some(ask);
        }
        let (way, nothing) = match wanted {
            Wanted::Job(job) => {
                self.doing = Doing::Job;
                return Some(Ask::File(job));
            }
            Wanted::Pin { notes, pinned } => return Some(Ask::Pin { notes, pinned }),
            Wanted::Undo => (Way::Back, lang::terminal::there_is_nothing_to_undo()),
            Wanted::Redo => (Way::Again, lang::terminal::there_is_nothing_to_redo()),
        };
        let Some(step) = self.steps.take(way) else {
            self.say(nothing.to_owned(), false);
            return None;
        };
        self.doing = Doing::Job;
        Some(Ask::File(Job::Turn { way, step }))
    }

    /// A job is done: everything here that named what it moved follows, and the way back is
    /// kept.
    pub(super) fn filed(&mut self, filed: Filed) {
        self.doing = Doing::Reading;
        let template = self.template_chosen();
        for (from, to) in &filed.moves {
            self.follow(from, to);
            // As it is in the file by now: see `Notes::carry`.
            if from != to {
                self.settings.template_moved(&self.root, from, to);
            }
            if template.as_ref() == Some(from) {
                self.choose_template(to);
            }
        }
        self.say_filed(&filed);
        let read = self.shown.as_ref().map(|shown| shown.rel.clone());
        let (mut binned, mut arrived) = (filed.way != Way::Forward, None);
        let (mut took, mut went, mut stays) = (None, None, false);
        for change in &filed.step.changes {
            match change {
                Change::Trashed { rel, .. } => {
                    binned = true;
                    went.get_or_insert_with(|| self.title_of(rel));
                    self.let_go(rel);
                }
                Change::Arrived {
                    rel, folder: false, ..
                } => {
                    arrived.get_or_insert_with(|| rel.clone());
                }
                // Text went from it or came to it.
                Change::Rewritten {
                    rel,
                    moves_text: true,
                    ..
                } => {
                    stays |= read.as_ref() == Some(rel);
                    took.get_or_insert_with(|| rel.clone());
                }
                _ => {}
            }
        }
        if binned {
            self.asks.push_back(Ask::ReadTrash);
        }
        // What came is chosen, unless it is the Trash that is being looked at. A copy of a
        // template is chosen in Settings, where it was asked for.
        if let (true, Some(arrived)) = (self.panes.is_some(), &arrived) {
            self.choose_template(arrived);
        } else if self.place != Place::Trash {
            // The note that is read stays when text went from it. One that another was added
            // to is shown at what was added.
            let added = took.zip(went).filter(|_| filed.way != Way::Back);
            (self.reveal, self.under) = match added {
                Some((into, name)) => (Some(into), Some(name)),
                None => (arrived.filter(|_| !stays), None),
            };
        }
        (self.pins, self.folders, self.retagged) = (filed.pins, filed.folders, filed.retag);
        self.steps.done(filed.way, filed.step);
        self.aim();
    }

    /// Says what cannot be seen on the page: where something has gone, and that it can come
    /// back.
    fn say_filed(&mut self, filed: &Filed) {
        if let Some(problem) = filed.problems.first() {
            self.say(problem.clone(), true);
            return;
        }
        let library = self.found.as_ref().map(|found| &found.library);
        let left = library.and_then(|library| {
            retagging::left_after(library, &filed.moved_on, &filed.failed)
                .or_else(|| retagging::left_before(library, &filed.left, &filed.away))
        });
        if let Some((title, said)) = left {
            self.say(format!("{title}. {said}"), true);
            return;
        }
        if let [(note, _), more @ ..] = filed.unlinked.as_slice() {
            let name = stem_of(note);
            let said = match more.len() {
                0 => lang::problems::still_has_its_old_links(name),
                more => lang::problems::and_more_still_have_their_old(more, name),
            };
            self.say(said, true);
            return;
        }
        let changes = filed.step.changes.iter();
        let count = changes
            .filter(|change| matches!(change, Change::Trashed { .. } | Change::Moved { .. }));
        let count = count.count();
        let said = match (filed.to_finder.as_slice(), filed.renamed.first()) {
            ([name], _) => Some(lang::folders::is_in_the_finders_trash(name)),
            ([_, ..], _) => Some(lang::folders::notes_are_in_the_finders_trash(
                filed.to_finder.len(),
            )),
            (_, Some((was, now))) => Some(lang::trash::was_put_back_as(stem_of(now), stem_of(was))),
            _ => match (filed.way, filed.step.changes.first()) {
                (_, None) => None,
                (Way::Back, _) => Some(lang::terminal::step_undone(filed.step.name)),
                (Way::Again, _) => Some(lang::terminal::step_done_again(filed.step.name)),
                (_, Some(Change::Trashed { .. })) if count > 1 => {
                    Some(lang::terminal::notes_are_in_the_trash(count))
                }
                (_, Some(Change::Trashed { rel, .. })) => {
                    Some(lang::terminal::is_in_the_trash(self.title_of(rel)))
                }
                (_, Some(Change::Moved { from, to, .. })) if from.parent() != to.parent() => {
                    if count > 1 {
                        let said = lang::terminal::notes_are_in_now(count, place_of(to));
                        self.say(said, false);
                        return;
                    }
                    let title = self.title_of(from);
                    Some(lang::terminal::is_in_now(place_of(to), title))
                }
                _ => None,
            },
        };
        if let Some(said) = said {
            self.say(said, false);
        }
    }

    /// The title of a note, or the name of its file.
    pub(super) fn title_of(&self, rel: &Path) -> String {
        if let Some(binned) = self.binned(rel) {
            return binned.entry.title.clone();
        }
        if let Some(folder) = self.a_folder(Some(rel)) {
            let name = folder.file_name().unwrap_or_default();
            return name.to_string_lossy().into_owned();
        }
        let page = self.saved(rel).map(|saved| saved.page.title.clone());
        let note = || self.listed(rel).map(|note| note.title.clone());
        page.or_else(note).unwrap_or_else(|| stem_of(rel))
    }

    /// What was at `from`, or in it, is at `to` now.
    pub(super) fn follow(&mut self, from: &Path, to: &Path) {
        if from == to {
            return;
        }
        let follow = |path: &mut PathBuf| {
            if let Some(now) = followed(path, from, to) {
                *path = now;
            }
        };
        let trail = self.trail.iter_mut().chain([&mut self.shown]);
        trail.flatten().for_each(|shown| follow(&mut shown.rel));
        self.hits.iter_mut().for_each(|hit| follow(&mut hit.rel));
        self.left.values_mut().for_each(follow);
        self.befores
            .iter_mut()
            .for_each(|before| before.follow(&follow));
        let cards = self.cards.iter_mut().map(|card| &mut card.rel);
        cards.chain(&mut self.naming).for_each(follow);
        self.selected_follow(follow);
        self.folds.moved(&self.root, from, to);
        self.spelling.follow(from, to);
        self.past.follow(follow);
        self.explore.on.follow(follow);
        self.text_asked.iter_mut().for_each(follow);
        self.text_wanted.iter_mut().for_each(follow);
        self.follow_marking(from, to);
        let follow_place = |place: &mut Place| {
            if let Place::Folder(path) | Place::Collection(path) | Place::LinksTo(path) = place {
                follow(path);
            }
        };
        follow_place(&mut self.place);
        // What was open is so still, and has the note that was read there.
        let open = std::mem::take(&mut self.open).into_iter();
        self.open = open
            .map(|mut place| {
                follow_place(&mut place);
                place
            })
            .collect();
        let left = std::mem::take(&mut self.left).into_iter();
        self.left = left
            .map(|(mut place, rel)| {
                follow_place(&mut place);
                (place, rel)
            })
            .collect();
        for wanted in &mut self.waiting {
            match wanted {
                Wanted::Job(job) => job.follow(from, to),
                Wanted::Pin { notes, .. } => notes.iter_mut().for_each(follow),
                Wanted::Undo | Wanted::Redo => {}
            }
        }
        self.steps.follow(from, to);
    }

    /// What was at `rel` has gone. The one after it in the list is chosen, and what was read
    /// of it is put away.
    fn let_go(&mut self, rel: &Path) {
        let gone = |path: &Path| path.starts_with(rel);
        let before = self.hits.iter().take(self.hit);
        let before = before.filter(|hit| gone(&hit.rel)).count();
        let all = self.hits.len();
        self.hits.retain(|hit| !gone(&hit.rel));
        self.matched = self.matched.saturating_sub(all - self.hits.len());
        self.lay_out_note_board();
        let last = self.hits.len().saturating_sub(1);
        self.hit = self.hit.saturating_sub(before).min(last);
        self.trail
            .retain(|shown| !shown.as_ref().is_some_and(|shown| gone(&shown.rel)));
        let read = self.shown.as_ref().is_some_and(|shown| gone(&shown.rel));
        if read && !self.back() {
            self.shown = None;
            if self.column == Column::Note {
                self.column = Column::List;
            }
        }
    }

    /// Chooses what a job brought, once it has been read.
    pub(super) fn show_what_came(&mut self) {
        let Some(rel) = self.reveal.take_if(|rel| found_at(&self.found, rel)) else {
            return;
        };
        let under = self.under.take();
        let place = under.zip(self.text_of(&rel));
        let from = place.and_then(|(name, text)| Some(links::heading(text, &name)?.start));
        let at = self.hits.iter().position(|hit| hit.rel == rel);
        match at.filter(|_| self.place != Place::Todo) {
            Some(at) => {
                self.home();
                self.let_go_of_selected();
                (self.hit, self.unchosen) = (at, false);
                self.aim();
                if let Some(shown) = self.shown.as_mut().filter(|shown| shown.rel == rel) {
                    (shown.from, shown.at_top) = (from.or(shown.from), from.is_some());
                }
            }
            None => self.visit(rel, from),
        }
    }

    // ----- What a job is asked for with ------------------------------------------------------

    /// The line at the foot, with the name the note has now.
    pub(super) fn begin_name(&mut self, on: Option<PathBuf>) {
        if let Some(folder) = self.a_folder(on.as_deref()) {
            return self.begin_folder_name(folder);
        }
        if let Some(link) = on.as_deref().filter(|rel| self.saved(rel).is_some()) {
            return self.show_details(link, saved::TITLE);
        }
        let Some(note) = self.a_note(on) else {
            return;
        };
        if !self.can_rename(&note) {
            let said = lang::terminal::a_daily_note_is_called_by();
            self.say(said.to_owned(), false);
            return;
        }
        // A template is called by its file, and its heading is mostly to be filled in.
        let name = if template::is_template(&self.templates, &note) {
            stem_of(&note)
        } else {
            self.title_of(&note)
        };
        let mut input = Input::default();
        input.insert(&name);
        self.typing = Some((To::Name, input));
        self.naming = Some(note);
    }

    pub(super) fn named(&mut self, title: &str) -> Option<Ask> {
        let note = self.naming.take()?;
        if self.a_folder(Some(&note)).is_some() {
            let name = title.trim().to_owned();
            let was = note.file_name().unwrap_or_default().to_string_lossy();
            if name == was {
                return None;
            }
            return self.file(Wanted::Job(Job::RenameFolder { folder: note, name }));
        }
        let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
        if title == self.title_of(&note) {
            return None;
        }
        self.file(Wanted::Job(Job::Rename { note, title }))
    }

    /// Offers every folder the notes could go to: all but the one they are in.
    pub(super) fn offer_folders(&mut self, on: Option<PathBuf>) {
        let on = match on {
            Some(rel) if self.saved(&rel).is_some() => return self.offer_collections(rel),
            on => match self.a_folder(on.as_deref()) {
                Some(folder) => return self.offer_places(folder),
                None => on,
            },
        };
        let Some(notes) = self.notes_at(on) else {
            return;
        };
        let Some(found) = &self.found else {
            return;
        };
        let top = (PathBuf::new(), lang::folders::notes_folder());
        let folders = found.library.sidebar_folders(&self.templates);
        let mut all = Into::all(top, folders);
        // The folder that they are all in is not somewhere to move them to.
        all.retain(|into| {
            notes
                .iter()
                .any(|note| Some(into.rel.as_path()) != note.parent())
        });
        self.offer_into(Going::Notes(notes), all);
    }

    pub fn is_pinned(&self, note: &Path) -> bool {
        self.pins.is_pinned(&self.root, note)
    }

    // ----- The Trash -------------------------------------------------------------------------

    /// What is in the Trash, by its id, which is what stands for its path here: a note of the
    /// same name may have been made since.
    pub fn binned(&self, id: &Path) -> Option<&Binned> {
        binned_in(&self.trash, id)
    }

    pub(super) fn trash_read(&mut self, trash: Vec<Binned>) {
        self.steps
            .only_in_trash(|id| trash.iter().any(|binned| binned.entry.id == id));
        self.trash = trash;
        if self.place != Place::Trash {
            return;
        }
        self.search();
        self.aim();
        if self.shown.is_none() && self.column == Column::Note {
            self.column = Column::List;
        }
    }

    pub(super) fn trash_hits(&self) -> Vec<Hit> {
        let hit = |binned: &Binned| {
            let entry = &binned.entry;
            let about = if entry.folder {
                self.notes_in(binned)
            } else {
                entry.snippet.clone()
            };
            let place = entry.was_in();
            let under = match (place.is_empty(), about.is_empty()) {
                (false, false) => format!("{place} · {about}"),
                (false, true) => place,
                (true, _) => about,
            };
            Hit {
                folder: entry.folder,
                when: dates::local(entry.deleted)
                    .map(|when| briefly(when, self.today, false))
                    .unwrap_or_default(),
                ..Hit::plain(Path::new(&entry.id), &entry.title, under)
            }
        };
        self.trash.iter().map(hit).collect()
    }

    /// How many notes a folder in the Trash has in it, or links if it was a collection.
    pub fn notes_in(&self, binned: &Binned) -> String {
        let links = binned.entry.rel.starts_with(&self.links);
        match (binned.entry.notes, links) {
            (0, false) => lang::common::no_notes().to_owned(),
            (0, true) => lang::trash::no_links().to_owned(),
            (count, false) => lang::common::notes(count),
            (count, true) => lang::common::links(count),
        }
    }

    /// When something was deleted and from where, as the app has it over the note.
    pub fn deleted_from(&self, binned: &Binned) -> String {
        let label = dates::local(binned.entry.deleted)
            .map(|when| dates::relative_label(when, self.today))
            .unwrap_or_default();
        // It is in the middle of a sentence there.
        let words = [lang::common::today(), lang::common::yesterday()];
        let word = words.into_iter().find(|word| label.starts_with(word));
        let when = match word {
            Some(word) => label.replacen(word, &word.to_lowercase(), 1),
            None => label,
        };
        lang::trash::in_the_trash_deleted_from(place_of(&binned.entry.rel), when)
    }

    pub(super) fn ask_to_delete(&mut self, id: &Path) {
        let Some(binned) = self.binned(id) else {
            return;
        };
        let (entry, for_good) = (&binned.entry, lang::trash::this_cant_be_undone());
        let (title, detail) = if entry.folder {
            let detail = match entry.notes {
                0 => lang::trash::it_will_be_deleted_immediately(for_good),
                1 => lang::trash::it_and_the_note_in_it(for_good),
                count => lang::trash::it_and_the_notes_in_it(count, for_good),
            };
            (lang::trash::delete_the_folder_now(&entry.title), detail)
        } else {
            (
                lang::trash::delete_now(&entry.title),
                lang::trash::it_will_be_deleted_immediately(for_good),
            )
        };
        let ask = Ask::DeleteNow(entry.id.clone());
        self.make_sure(title, detail, lang::trash::delete(), ask);
    }

    pub(super) fn ask_to_empty(&mut self) {
        let for_good = lang::trash::this_cant_be_undone();
        let detail = match self.trash.len() {
            0 => {
                self.say(lang::trash::the_trash_is_empty().to_owned(), false);
                return;
            }
            1 => lang::trash::the_item_in_the_trash_will(for_good),
            count => lang::trash::the_items_in_the_trash_will(count, for_good),
        };
        let title = lang::trash::empty_the_trash().to_owned();
        self.make_sure(title, detail, lang::trash::empty_trash(), Ask::EmptyTrash);
    }

    /// Asks before something that cannot be taken back. What does nothing is chosen first.
    pub(super) fn make_sure(&mut self, title: String, detail: String, yes: &'static str, ask: Ask) {
        let all = vec![
            Offer::new(lang::common::cancel().to_owned(), "", Choice::No),
            Offer::new(yes.to_owned(), "", Choice::Yes),
        ];
        let mut picker = Picker::new(title, For::Sure { all, ask }, self.today);
        picker.detail = detail;
        self.picker = Some(picker);
    }
}

/// The folder something is in, as it reads in a sentence.
fn place_of(rel: &Path) -> String {
    match rel.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder
            .iter()
            .map(|part| shown(Path::new(part)))
            .collect::<Vec<_>>()
            .join(" / "),
        _ => lang::trash::the_notes_folder().to_owned(),
    }
}

//! Adding a note to another, and moving what is selected to a note of its own (the plan,
//! section 3.7): the two boxes that ask where the text goes. What becomes of it and of the
//! links is `core::text_moves`', for the app too.

use std::path::{Path, PathBuf};

use russmd_core::text_moves;
use russmd_core::{lang, note, template};

use super::filing::Wanted;
use super::picking::{Choice, For, NONE, Offer, Picker};
use super::{App, Ask};
use crate::notes::Job;

/// The most notes that are offered.
const NOTES: usize = 50;
/// How many things the box names that are left behind.
const LEFT: usize = 4;

impl App {
    /// Asks for the note to add another to.
    pub(in crate::tui) fn offer_merges(&mut self, on: Option<PathBuf>) {
        let Some(note) = self.a_note(on) else {
            return;
        };
        if template::is_template(&self.templates, &note) {
            return;
        }
        let left = self.text_of(&note).map(text_moves::left_behind);
        let left = left.unwrap_or_default();
        let mut detail = text_moves::merge_words(None);
        let (first, more) = text_moves::first_of(&left, LEFT);
        if !first.is_empty() {
            detail.push('\n');
            detail.push_str(lang::moving_text::its_front_matter_goes_to_the());
        }
        for (name, value) in first {
            detail.push_str(&format!("\n{name}: {value}"));
        }
        if more > 0 {
            detail.push_str(&format!("\n{}", lang::moving_text::more_fields(more)));
        }
        let title = lang::moving_text::merge_of(self.title_of(&note));
        let mut picker = Picker::new(title, For::Merge { note }, self.today);
        picker.detail = detail;
        self.picker = Some(picker);
        self.offer_again();
        if let Some(picker) = &mut self.picker {
            picker.all = picker.offers.len();
        }
    }

    /// Whether something is selected in the note that is written in that could be moved to
    /// one of its own.
    pub(super) fn can_move_selected(&self) -> bool {
        self.file.is_none()
            && self.editor.as_ref().is_some_and(|editor| {
                editor.is_selecting() && !template::is_template(&self.templates, &editor.rel)
            })
    }

    /// Asks for the title of the note that what is selected goes to.
    pub(super) fn offer_new_note(&mut self) {
        if !self.can_move_selected() {
            return;
        }
        let Some(editor) = &mut self.editor else {
            return;
        };
        let (from, range) = (editor.rel.clone(), editor.selection());
        let text = editor.text().to_owned();
        let Some(passage) = text_moves::passage(&text, range.clone()) else {
            let nothing = lang::moving_text::nothing_was_moved();
            let why = lang::moving_text::a_notes_title_and_front_matter();
            self.say(format!("{nothing}. {why}"), false);
            return;
        };
        let title = lang::moving_text::move_to_new_note_step().to_owned();
        let detail = text_moves::new_note_words(&self.daily, &from);
        let what = For::NewNote { from, text, range };
        let mut picker = Picker::new(title, what, self.today);
        picker.detail = detail;
        picker.input.insert(&passage.title.unwrap_or_default());
        picker.all = 1;
        self.picker = Some(picker);
        self.offer_again();
    }

    /// Lists what fits what is typed, where that is in the notes. Nothing is chosen to add a
    /// note to until something has been typed, so that `↩` alone does nothing.
    pub(super) fn offer_again(&mut self) {
        let (Some(picker), Some(found)) = (&mut self.picker, &self.found) else {
            return;
        };
        let typed = picker.input.text();
        let typed = typed.trim();
        match &picker.what {
            For::Merge { note } => {
                let library = &found.library;
                let offered = text_moves::offered(library, &self.templates, note, typed, NOTES);
                let offer = |note: text_moves::Offered| {
                    Offer::new(note.name, &note.about, Choice::Merge(note.rel))
                };
                picker.offers = offered.into_iter().map(offer).collect();
                (picker.at, picker.top) = (if typed.is_empty() { NONE } else { 0 }, 0);
            }
            For::NewNote { from, .. } => {
                let stem = note::file_stem(typed);
                let other = text_moves::other_name(&found.library, &self.daily, from, typed);
                let about = other.map(|name| format!("{name}.md")).unwrap_or_default();
                let offer = Offer::new(typed.to_owned(), &about, Choice::MoveTo(typed.to_owned()));
                picker.offers = stem.map(|_| offer).into_iter().collect();
                (picker.at, picker.top) = (0, 0);
            }
            _ => {}
        }
    }

    pub(super) fn merge(&mut self, note: &Path, into: PathBuf) -> Option<Ask> {
        let note = note.to_path_buf();
        self.file(Wanted::Job(Job::Merge { note, into }))
    }

    /// Moves it once the note has been closed, which is when all of it is in the file. The
    /// page has the keyboard then, so that `⌃Z` takes the whole change back.
    pub(super) fn move_to_new_note(&mut self, job: Job) -> Option<Ask> {
        self.close_what_is_written();
        self.file(Wanted::Job(job))
    }
}

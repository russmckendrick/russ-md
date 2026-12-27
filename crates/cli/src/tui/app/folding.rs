//! Folding the headings of the note that is read, so that what is under one is not drawn (the
//! plan, decision 67). What is folded is what is folded in the app, and is kept in its file.
//! A note that is written in is shown as the file has it.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::path::Path;

use russmd_core::folds::{self, Folded, Folds, Section};

use super::{App, Ask};
use crate::render::{self, Drawn, Goes};

impl App {
    pub fn folds_are(&mut self, folds: Folds) {
        if self.folds != folds {
            self.folds = folds;
            self.forget_drawn();
        }
    }

    /// The notes folder, and what what is kept of a note is under. A file from outside is
    /// known by its whole path, as it is in the app.
    fn known_as<'a>(&'a self, rel: &'a Path) -> (&'a Path, Cow<'a, Path>) {
        match &self.file {
            Some(file) => (&file.notes, Cow::Owned(self.root.join(rel))),
            None => (&self.root, Cow::Borrowed(rel)),
        }
    }

    /// What is folded in the note at `rel` as it is drawn: what is kept, but for a heading
    /// that something under it was gone to.
    fn folded_in(&self, rel: &Path) -> BTreeSet<Folded> {
        let (root, note) = self.known_as(rel);
        let mut folded = self.folds.of(root, &note);
        if let Some(shown) = self.shown.as_ref().filter(|shown| shown.rel == rel) {
            folded.retain(|key| !shown.lifted.contains(key));
        }
        folded
    }

    /// The lines of a note with its headings as they are to be folded or opened.
    pub(super) fn with_folds(&self, rel: &Path, text: &str, lines: Vec<Drawn>) -> Vec<Drawn> {
        render::fold_headings(
            lines,
            &folds::sections(text),
            &self.folded_in(rel),
            &self.look,
        )
    }

    /// Opens what is folded over `at` in the note that is shown, which is being gone to. It is
    /// for as long as the note is shown: looking for something changes nothing that is kept.
    pub fn lift_folds(&mut self, at: usize) {
        let Some(rel) = self.shown.as_ref().map(|shown| shown.rel.clone()) else {
            return;
        };
        let folded = self.folded_in(&rel);
        if folded.is_empty() {
            return;
        }
        let Some(text) = self.text_of(&rel) else {
            return;
        };
        let over = folds::over(&folds::sections(text), &folded, at);
        if let Some(shown) = self.shown.as_mut().filter(|_| !over.is_empty()) {
            shown.lifted.extend(over);
            self.forget_drawn();
        }
    }

    /// Has a place in the note that is read come into view, if it is not.
    pub(super) fn bring_into_view(&mut self, at: usize) {
        self.lift_folds(at);
        let height = self.note_height;
        let Some(shown) = &mut self.shown else {
            return;
        };
        let kept = self.kept.as_ref().filter(|kept| kept.rel == shown.rel);
        let line = kept.map(|kept| render::line_at(&kept.lines, at));
        let view = shown.scroll..shown.scroll + height;
        if line.is_none_or(|line| !view.contains(&line)) {
            shown.from = Some(at);
        }
    }

    /// Changes what is folded in the note that is shown. `change` is given its headings and
    /// what is folded now.
    fn fold(&mut self, change: impl FnOnce(&[Section], &mut BTreeSet<Folded>)) -> Option<Ask> {
        let note = self.shown.as_ref()?.rel.clone();
        if !self.has(&note) {
            return None;
        }
        let sections = folds::sections(self.text_of(&note)?);
        let mut folded = self.folded_in(&note);
        let before = folded.clone();
        change(&sections, &mut folded);
        // One that is not there any more is not kept.
        folded.retain(|key| sections.iter().any(|section| section.key == *key));
        if folded == before {
            return None;
        }
        self.shown.as_mut()?.lifted.clear();
        let (root, known) = self.known_as(&note);
        let (root, known) = (root.to_path_buf(), known.into_owned());
        self.folds.set(&root, &known, folded.clone());
        self.forget_drawn();
        Some(Ask::Fold { note, folded })
    }

    /// Folds the heading that begins at `at`, or opens it.
    pub(super) fn toggle_fold(&mut self, at: usize) -> Option<Ask> {
        self.fold(|sections, folded| {
            let section = sections.iter().find(|section| section.heading.start == at);
            if let Some(key) = section.map(|section| &section.key)
                && !folded.remove(key)
            {
                folded.insert(key.clone());
            }
        })
    }

    /// Folds a heading, or opens one: the one that is chosen, or else the nearest over the
    /// top of what is read, or else the first in view.
    pub(super) fn fold_heading(&mut self, on: bool) -> Option<Ask> {
        let chosen = match self.chosen_mark().map(|mark| &mark.goes) {
            Some(Goes::Heading(at)) => Some(*at),
            _ => None,
        };
        let (top, end) = self.reading_view()?;
        self.fold(|sections, folded| {
            let can = |section: &&Section| folded.contains(&section.key) != on;
            let over = |at: usize| {
                move |section: &&Section| section.heading.start <= at && at <= section.hides.end
            };
            let of = |at: usize| sections.iter().filter(over(at)).rfind(can);
            let in_view = || {
                let mut sections = sections.iter().filter(can);
                sections.find(|section| (top..=end).contains(&section.heading.start))
            };
            let section = match chosen {
                Some(at) => of(at),
                None => of(top).or_else(in_view),
            };
            if let Some(key) = section.map(|section| section.key.clone()) {
                if on {
                    folded.insert(key);
                } else {
                    folded.remove(&key);
                }
            }
        })
    }

    /// Whether the heading that begins at `at` in the note that is shown is folded.
    pub fn is_folded(&self, at: usize) -> bool {
        let Some(rel) = self.shown.as_ref().map(|shown| &shown.rel) else {
            return false;
        };
        let folded = self.folded_in(rel);
        let sections = self.text_of(rel).map(folds::sections).unwrap_or_default();
        let mut sections = sections.iter();
        !folded.is_empty()
            && sections.any(|one| one.heading.start == at && folded.contains(&one.key))
    }

    pub(super) fn fold_all_headings(&mut self, on: bool) -> Option<Ask> {
        self.fold(|sections, folded| {
            folded.clear();
            if on {
                folded.extend(sections.iter().map(|section| section.key.clone()));
            }
        })
    }

    /// Whether the note that is read has a heading that can be folded, or opened.
    pub(super) fn can_fold(&self) -> (bool, bool) {
        let shown = self.shown.as_ref().filter(|_| self.editor.is_none());
        let Some(rel) = shown.map(|shown| &shown.rel).filter(|rel| self.has(rel)) else {
            return (false, false);
        };
        let sections = self.text_of(rel).map(folds::sections).unwrap_or_default();
        let folded = self.folded_in(rel);
        let count = sections
            .iter()
            .filter(|section| folded.contains(&section.key))
            .count();
        (count < sections.len(), count > 0)
    }
}

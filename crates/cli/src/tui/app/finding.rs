//! Finding text in the note that is read or written in, and replacing it, as the app's find
//! bar does (the plan, section 3.7). What is found is places in the note as the file has it,
//! so there are as many as in the app, and one that is not drawn is gone to by its line.

use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::Instant;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use russmd_core::{lang, links};

use super::{App, Ask, Input};

/// The most that what is selected can be, for it to be what is looked for.
const LONGEST: usize = 80;

/// The bar that finds, while it is there. It has the keyboard.
pub struct Finding {
    rel: PathBuf,
    pub input: Input,
    /// What goes in the place of a match, once that has been asked for, and whether the
    /// keyboard is there.
    pub with: Option<Input>,
    pub in_with: bool,
    pub matches: Vec<Range<usize>>,
    pub current: Option<usize>,
    /// How many were replaced at once, until something else is done.
    replaced: Option<usize>,
}

impl Finding {
    /// Which match it is on and how many there are, as the app says it.
    pub fn count(&self) -> String {
        match (self.current, self.matches.len()) {
            _ if self.replaced.is_some() => lang::find::replaced(self.replaced.unwrap_or_default()),
            (_, 0) if self.input.is_empty() => String::new(),
            (_, 0) => lang::common::no_matches().to_owned(),
            (current, count) => lang::common::number_of_count(count, current.unwrap_or(0) + 1),
        }
    }

    fn typed(&mut self) -> &mut Input {
        match &mut self.with {
            Some(with) if self.in_with => with,
            _ => &mut self.input,
        }
    }
}

impl App {
    /// The note that is on show, to be read or written in.
    fn on_page(&self) -> Option<&Path> {
        let written = self.editor.as_ref().map(|editor| editor.rel.as_path());
        written.or_else(|| self.shown.as_ref().map(|shown| shown.rel.as_path()))
    }

    /// Opens the bar, or goes back to it. With `replace`, what is found is to be replaced: a
    /// note that is read is opened to be written in, since only there can it be changed.
    pub(super) fn find_in_note(&mut self, replace: bool) -> Option<Ask> {
        let Some(rel) = self.on_page().map(Path::to_path_buf) else {
            self.say(lang::terminal::there_is_no_note_on_show().to_owned(), false);
            return None;
        };
        if self.finding.is_none() {
            let mut input = Input::default();
            if let Some(editor) = &mut self.editor {
                // The two have one place, and what is selected is what is looked for.
                editor.over = Default::default();
                let selected = editor.selection();
                let selected = editor.text().get(selected).unwrap_or_default();
                if !selected.contains('\n') && selected.len() <= LONGEST {
                    input.insert(selected);
                }
            }
            self.finding = Some(Finding {
                rel,
                input,
                with: None,
                in_with: false,
                matches: Vec::new(),
                current: None,
                replaced: None,
            });
            self.find_anew();
        }
        let is_written = self.editor.is_some();
        let can = is_written || (replace && self.editable().is_some());
        if let Some(finding) = &mut self.finding {
            finding.in_with = replace && can;
            if replace && can {
                finding.with.get_or_insert_default();
            }
        }
        if replace && can && !is_written {
            return self.write();
        }
        None
    }

    /// A key while the bar is there.
    pub(super) fn finding_key(&mut self, key: KeyEvent) -> Option<Ask> {
        let finding = self.finding.as_mut()?;
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        let forward = match key.code {
            KeyCode::Esc => {
                self.put_away_find();
                return None;
            }
            KeyCode::Char('c') if control => {
                self.put_away_find();
                return None;
            }
            KeyCode::Tab | KeyCode::BackTab if finding.in_with => {
                finding.in_with = false;
                return None;
            }
            KeyCode::Tab | KeyCode::BackTab => return self.find_in_note(true),
            KeyCode::Char('f') if control => {
                finding.in_with = false;
                return None;
            }
            KeyCode::Char('r') if control => {
                self.replace_all();
                return None;
            }
            KeyCode::Enter if finding.in_with => {
                self.replace_match();
                return None;
            }
            // What was replaced can be taken back from here.
            KeyCode::Char('z' | 'y' | 's') if control => {
                self.writing_key(key);
                if let Some(finding) = &mut self.finding {
                    finding.replaced = None;
                }
                self.find_again();
                return None;
            }
            KeyCode::PageUp | KeyCode::PageDown => {
                let by = if key.code == KeyCode::PageUp { -1 } else { 1 };
                let by = by * self.whole_note();
                match &mut self.editor {
                    Some(editor) => editor.scroll(by),
                    None => self.scroll_note(by),
                }
                return None;
            }
            KeyCode::Enter | KeyCode::Down => true,
            KeyCode::Char('g') if control => true,
            KeyCode::Up => false,
            _ => {
                let before = finding.input.text();
                finding.typed().key(key);
                if finding.input.text() != before {
                    self.find_anew();
                }
                return None;
            }
        };
        finding.replaced = None;
        let count = finding.matches.len();
        if count > 0 {
            finding.current = Some(match (finding.current, forward) {
                (Some(current), true) => (current + 1) % count,
                (Some(current), false) => (current + count - 1) % count,
                (None, true) => 0,
                (None, false) => count - 1,
            });
            self.show_match();
        }
        None
    }

    pub(super) fn finding_paste(&mut self, text: &str) {
        if let Some(finding) = &mut self.finding {
            let in_with = finding.in_with;
            finding.typed().insert(&text.replace(['\n', '\r'], " "));
            if !in_with {
                self.find_anew();
            }
        }
    }

    /// Where what is typed is in the note that is on show.
    fn places(&mut self, typed: &str) -> Vec<Range<usize>> {
        if let Some(editor) = &mut self.editor {
            return links::occurrences(editor.text(), typed);
        }
        let rel = self.shown.as_ref().map(|shown| shown.rel.clone());
        let text = rel.and_then(|rel| match self.binned(&rel) {
            Some(binned) => binned.text.as_deref(),
            None => self.text_of(&rel),
        });
        text.map(|text| links::occurrences(text, typed))
            .unwrap_or_default()
    }

    /// What is looked for has changed: it is found again, and the first place at or after the
    /// caret, or the top of what is read, is gone to.
    fn find_anew(&mut self) {
        let Some(typed) = self.finding.as_ref().map(|finding| finding.input.text()) else {
            return;
        };
        let matches = self.places(&typed);
        let from = match &self.editor {
            Some(editor) => editor.selection().start,
            None => self.reading_at().unwrap_or(0),
        };
        if let Some(finding) = &mut self.finding {
            let next = matches.iter().position(|place| place.start >= from);
            finding.current = (!matches.is_empty()).then(|| next.unwrap_or(0));
            finding.matches = matches;
            finding.replaced = None;
        }
        self.show_match();
    }

    /// The note may have changed: what was found may not be where it was. The match the bar
    /// is on stays, or the one that has its place.
    pub(super) fn find_again(&mut self) {
        let Some(typed) = self.finding.as_ref().map(|finding| finding.input.text()) else {
            return;
        };
        let matches = self.places(&typed);
        if let Some(finding) = &mut self.finding {
            let was = finding
                .current
                .and_then(|current| finding.matches.get(current));
            let was = was.map_or(0, |place| place.start);
            let at = matches.iter().position(|place| place.start >= was);
            finding.current = (!matches.is_empty()).then(|| at.unwrap_or(0));
            finding.matches = matches;
        }
        self.mark_found();
    }

    /// Puts the bar away once the note it is for is not on show any more.
    pub(super) fn tidy_find(&mut self) {
        let is_here = |finding: &Finding| Some(finding.rel.as_path()) == self.on_page();
        if self.finding.as_ref().is_none_or(is_here) {
            return;
        }
        self.finding = None;
        if let Some(editor) = &mut self.editor {
            editor.found = None;
        }
    }

    /// Has the editor mark what has been found.
    fn mark_found(&mut self) {
        let found = self.finding.as_ref();
        let found = found.map(|finding| (finding.matches.clone(), finding.current));
        if let Some(editor) = &mut self.editor {
            editor.found = found;
        }
    }

    /// Brings the match that the bar is on into view.
    fn show_match(&mut self) {
        self.mark_found();
        let place = self.finding.as_ref().and_then(|finding| {
            let place = finding.matches.get(finding.current?)?;
            Some(place.start)
        });
        let Some(at) = place else {
            return;
        };
        match &mut self.editor {
            Some(editor) => editor.select(at..at),
            None => self.bring_into_view(at),
        }
    }

    /// Replaces the match that the bar is on, and goes to the next.
    fn replace_match(&mut self) {
        let (Some(finding), Some(editor)) = (&mut self.finding, &mut self.editor) else {
            return;
        };
        let current = finding.current.and_then(|at| finding.matches.get(at));
        let (Some(place), Some(with)) = (current.cloned(), &finding.with) else {
            return;
        };
        let with = with.text();
        editor.replace(std::slice::from_ref(&place), &with, Instant::now());
        finding.replaced = None;
        let end = place.start + with.len();
        self.find_again();
        if let Some(finding) = &mut self.finding {
            // Not one in what was just put there.
            finding.current = (!finding.matches.is_empty()).then(|| {
                let next = finding.matches.iter().position(|place| place.start >= end);
                next.unwrap_or(0)
            });
        }
        self.show_match();
    }

    /// Replaces every match, as one thing to undo.
    fn replace_all(&mut self) {
        let (Some(finding), Some(editor)) = (&mut self.finding, &mut self.editor) else {
            return;
        };
        let Some(with) = finding
            .with
            .as_ref()
            .filter(|_| !finding.matches.is_empty())
        else {
            return;
        };
        let count = finding.matches.len();
        editor.replace(&finding.matches, &with.text(), Instant::now());
        self.find_again();
        if let Some(finding) = &mut self.finding {
            finding.replaced = Some(count);
        }
    }

    /// Takes the bar away. In a note that is written in, the match it was on is left
    /// selected, to be typed over.
    pub(super) fn put_away_find(&mut self) {
        let Some(finding) = self.finding.take() else {
            return;
        };
        if let Some(editor) = &mut self.editor {
            editor.found = None;
            let current = finding.current.and_then(|at| finding.matches.get(at));
            if let Some(place) = current {
                editor.select(place.clone());
            }
        }
    }
}

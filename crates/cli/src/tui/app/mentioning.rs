//! The sheet that makes links of the places that name a note (the plan, section 3.7). What
//! is found, said and written is `core::mentions`', for the app too.

use std::path::{Path, PathBuf};

use ratatui::crossterm::event::{KeyCode, KeyEvent};
use russmd_core::mentions::{Found, Sheet};

use super::filing::Wanted;
use super::{App, Ask};
use crate::notes::Job;

/// The sheet while it is open.
pub struct Mentions {
    pub sheet: Sheet,
    /// The first of its rows that is in view, and how many there are and fit.
    pub top: usize,
    pub lines: (usize, usize),
    /// The line that is chosen is kept in view. The wheel lets go of it.
    pub follows: bool,
}

impl App {
    pub(in crate::tui) fn open_mentions(&mut self, note: PathBuf) {
        let library = self.found.as_ref().map(|found| &found.library);
        let Some(sheet) = library.and_then(|library| Sheet::new(library, &note)) else {
            return;
        };
        self.asks.push_back(Ask::ReadMentions(note));
        self.mentions = Some(Mentions {
            sheet,
            top: 0,
            lines: (0, 0),
            follows: true,
        });
    }

    pub(super) fn mentions_read(&mut self, note: &Path, found: Found) {
        let open = self.mentions.as_mut();
        if let Some(open) = open.filter(|open| open.sheet.note == note) {
            open.sheet.has(found);
        }
    }

    pub(super) fn mentions_key(&mut self, key: KeyEvent) -> Option<Ask> {
        use KeyCode::{Char, Down, End, Enter, Esc, Home, PageDown, PageUp, Up};
        let open = self.mentions.as_mut()?;
        let page = isize::try_from(open.lines.1).unwrap_or(1).max(1);
        open.follows = true;
        match key.code {
            Esc => self.mentions = None,
            Enter => return self.link_mentions(),
            Down | Char('j') => open.sheet.step(1),
            Up | Char('k') => open.sheet.step(-1),
            PageDown => open.sheet.step(page),
            PageUp => open.sheet.step(-page),
            Home | Char('g') => open.sheet.step(isize::MIN),
            End | Char('G') => open.sheet.step(isize::MAX),
            Char(' ') => open.sheet.turn(open.sheet.at),
            Char('a') => open.sheet.turn_all(),
            _ => {}
        }
        None
    }

    pub(super) fn mentions_wheel(&mut self, by: isize) {
        if let Some(open) = &mut self.mentions {
            let last = open.lines.0.saturating_sub(open.lines.1);
            open.top = open.top.saturating_add_signed(by).min(last);
            open.follows = false;
        }
    }

    /// Makes links of what is ticked, as a job that can be taken back. The sheet stays while
    /// nothing is.
    pub(super) fn link_mentions(&mut self) -> Option<Ask> {
        let index = &self.found.as_ref()?.index;
        let (notes, edits) = self.mentions.as_ref()?.sheet.edits(index);
        if notes.is_empty() {
            return None;
        }
        self.mentions = None;
        self.file(Wanted::Job(Job::LinkMentions { notes, edits }))
    }
}

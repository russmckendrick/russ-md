//! Choosing how big a new table is (the plan, section 3.36): a grid by the caret, in the
//! place of the list at a slash. The arrows change it, `↩` puts the table in and `esc` leaves
//! the slash as it was written.

use std::ops::ControlFlow;
use std::time::Instant;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use russmd_core::slash::{self, Typing};
use russmd_core::table::{self, Size};

use super::{Editor, Wish};

/// A table whose size is being chosen.
pub struct Sizing {
    /// The slash that asked for it, which the table takes the place of.
    typing: Option<Typing>,
    /// Where the caret is.
    at: usize,
    pub size: Size,
}

impl Sizing {
    pub(super) fn after(typing: Typing) -> Self {
        Sizing {
            at: typing.range.end,
            typing: Some(typing),
            size: Size::USUAL,
        }
    }
}

impl Editor {
    /// Asks how big a table is to be that goes in at the caret.
    pub(super) fn ask_for_size(&mut self, at: usize) {
        self.over.offered = None;
        self.over.sizing = Some(Sizing {
            typing: None,
            at,
            size: Size::USUAL,
        });
    }

    /// Where the grid goes, while it is up.
    pub fn sizing_at(&self) -> Option<usize> {
        let sizing = self.over.sizing.as_ref()?;
        let slash = sizing.typing.as_ref().map(|typing| typing.range.start);
        Some(slash.unwrap_or(sizing.at))
    }

    /// A key while the grid is up. One that is not for it puts it away and goes on to the
    /// text.
    pub(super) fn size_key(&mut self, key: KeyEvent, now: Instant) -> ControlFlow<Option<Wish>> {
        let other = KeyModifiers::CONTROL | KeyModifiers::ALT;
        let Some(sizing) = self.over.sizing.as_mut() else {
            return ControlFlow::Continue(());
        };
        let (columns, rows) = match key.code {
            KeyCode::Esc => {
                let slash = sizing.typing.as_ref().map(|typing| typing.range.start);
                self.over.left = slash;
                self.over.sizing = None;
                return ControlFlow::Break(None);
            }
            _ if key.modifiers.intersects(other) => (0, 0),
            KeyCode::Enter | KeyCode::Tab => {
                let size = sizing.size;
                self.take_size(size, now);
                return ControlFlow::Break(None);
            }
            KeyCode::Left => (-1, 0),
            KeyCode::Right => (1, 0),
            KeyCode::Up => (0, -1),
            KeyCode::Down => (0, 1),
            _ => (0, 0),
        };
        if (columns, rows) == (0, 0) {
            self.over.sizing = None;
            return ControlFlow::Continue(());
        }
        sizing.size = sizing.size.with(columns, rows);
        ControlFlow::Break(None)
    }

    /// Puts a table of this size in, where the slash was.
    pub(super) fn take_size(&mut self, size: Size, now: Instant) {
        let Some(sizing) = self.over.sizing.take() else {
            return;
        };
        self.read_marks();
        let literal = self.scan.literal_lines();
        let change = match &sizing.typing {
            Some(typing) => slash::insert_table(&self.text, typing, size, &literal),
            None => table::insert(&self.text, sizing.at..sizing.at, &literal, size),
        };
        if let Some(change) = change {
            self.make(&change, now);
        }
    }
}

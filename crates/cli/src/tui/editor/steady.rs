//! The two comforts of writing (the plan, section 3.41), as the app has them: the line that is
//! written stays at the middle of the page, and the paragraphs round it step back.
//!
//! The widget brings the caret into view and no further, and never shows less than a page of
//! text. So the text is drawn out of sight to see where the caret comes, scrolled, and near
//! its end drawn in fewer rows than the page has, with nothing under them.

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::Widget as _;
use russmd_core::paragraph::{self, DIMMED};

use super::{Editor, line_of};
use crate::look::Look;

#[derive(Default)]
pub struct Steady {
    /// Whether the line that is written stays at the middle, and whether the paragraphs
    /// round it are faded.
    pub typewriter: bool,
    pub dims: bool,
    /// Where the mouse or its wheel left the caret, until something else moves it.
    pointed: Option<(usize, usize)>,
    /// How many rows at the foot of the page have no text, so that its end can be at the
    /// middle.
    spare: u16,
}

impl Editor {
    /// The mouse has put the caret where it is, which is not brought to the middle: the words
    /// would move from under it.
    pub(super) fn pointed(&mut self) {
        self.steady.pointed = Some(self.area.cursor());
    }

    /// The wheel is turned by so many lines. What there is of the text goes into the rows
    /// that had none.
    pub(super) fn wheeled(&mut self, by: isize) {
        let up = u16::try_from(-by).unwrap_or(0);
        self.steady.spare = self.steady.spare.saturating_sub(up);
        self.pointed();
    }

    /// The rows of `page` that have text, which are all of them but near its end.
    pub(super) fn rows_of(&self, page: Rect) -> Rect {
        Rect {
            height: page.height.saturating_sub(self.steady.spare).max(1),
            ..page
        }
    }

    /// Scrolls the text so that the line with the caret is at the middle of the page, if it
    /// is to be, and gives back the rows to draw it in.
    pub(super) fn steady_rows(&mut self, page: Rect) -> Rect {
        let caret = self.area.cursor();
        if self.steady.pointed.is_some_and(|pointed| pointed != caret) {
            self.steady.pointed = None;
        }
        if !self.steady.typewriter || page.is_empty() {
            self.steady.spare = 0;
            return page;
        }
        if self.steady.pointed.is_some() {
            return self.rows_of(page);
        }
        let middle = page.height / 2;
        let mut last = None;
        // Once to scroll, once more where the text ends too soon, and once to look.
        for _ in 0..4 {
            let rows = self.rows_of(page);
            (&self.area).render(rows, &mut Buffer::empty(rows));
            let Some(at) = self.area.rendered_cursor_position() else {
                break;
            };
            let row = at.y - page.y;
            if row == middle || last == Some(row) {
                break;
            }
            last = Some(row);
            if row < middle {
                let at_top = self.area.cursor_at_position(Position::new(page.x, page.y));
                if at_top == Some((0, 0)) && self.steady.spare == 0 {
                    break;
                }
                self.steady.spare = self.steady.spare.saturating_sub(middle - row);
                self.scroll_by(-i32::from(middle - row));
            } else {
                self.scroll_by(i32::from(row - middle));
                (&self.area).render(rows, &mut Buffer::empty(rows));
                let still = self.area.rendered_cursor_position();
                let short = still.map_or(0, |at| (at.y - page.y).saturating_sub(middle));
                self.steady.spare = (self.steady.spare + short).min(page.height - 1);
                self.scroll_by(i32::from(short));
            }
        }
        self.rows_of(page)
    }

    fn scroll_by(&mut self, rows: i32) {
        if rows != 0 {
            self.area.scroll((i16::try_from(rows).unwrap_or(0), 0));
        }
    }

    /// Fades the paragraphs that are not being written, as they have been drawn.
    pub(super) fn step_back(&self, buffer: &mut Buffer, page: Rect, look: &Look) {
        // The keyboard is in the find bar, and what it finds is to be read.
        if !self.steady.dims || self.found.is_some() {
            return;
        }
        let selected = self.area.selection_range().map_or_else(
            || self.caret_at()..self.caret_at(),
            |(from, to)| self.byte_of(from)..self.byte_of(to),
        );
        let written = paragraph::at(&self.text, &self.scan, &selected);
        let written = line_of(&self.text, written.start)..=line_of(&self.text, written.end);
        let rows = self.rows_of(page).intersection(buffer.area);
        for y in rows.y..rows.bottom() {
            let row = self.area.cursor_at_position(Position::new(page.x, y));
            if row.is_none_or(|(row, _)| written.contains(&row)) {
                continue;
            }
            for x in rows.x..rows.right() {
                let cell = &mut buffer[(x, y)];
                let faded = faded(cell.style(), look);
                cell.set_style(faded);
            }
        }
    }
}

/// What is drawn in `style`, for a paragraph that is not being written. Without colours of
/// our own it is dim.
fn faded(style: Style, look: &Look) -> Style {
    let sheet = look.text.bg.unwrap_or_default();
    let mixed = |colour: Color| match (colour, sheet) {
        (Color::Rgb(..), Color::Rgb(..)) => look.through(Style::new().fg(colour), DIMMED, sheet).fg,
        _ => None,
    };
    match style.fg.and_then(mixed) {
        Some(ink) => Style {
            bg: style.bg.map(|ground| mixed(ground).unwrap_or(ground)),
            ..style.fg(ink)
        },
        // Fewer colours have no steps between two of them.
        None if look.tokens.is_some() => style.patch(look.muted),
        None => style.add_modifier(Modifier::DIM),
    }
}

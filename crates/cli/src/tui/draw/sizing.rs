//! The grid that a new table's size is chosen on (the design document, section 7.24).

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use russmd_core::lang;
use russmd_core::table::Size;

use super::{boxed, inside, put, row};
use crate::look::Look;
use crate::tui::editor::{Editor, Part};

/// How many cells of the screen a square has: itself and the space after it.
const SQUARE: usize = 2;
const WIDTH: u16 = 24;

/// Draws the grid under the line that `at` is on, or over it where there is more room. The
/// squares of the table are full and the others are not, and the first row, which is the
/// header, is in the text's own colour.
pub(super) fn grid(editor: &mut Editor, at: usize, frame: &mut Frame<'_>, page: Rect, look: &Look) {
    let (Some(at), Some(sizing)) = (editor.over_at(page, at), &editor.over.sizing) else {
        return;
    };
    let size = sizing.size;
    // The squares, a line for what they come to and the border.
    let wanted = u16::try_from(Size::MOST.rows + 3).unwrap_or(u16::MAX);
    let under = page.bottom().saturating_sub(at.y + 1);
    let above = at.y - page.y;
    let is_under = under >= wanted || under >= above;
    let height = wanted.min(if is_under { under } else { above });
    let width = WIDTH.min(page.width);
    if height < 4 {
        return;
    }
    let over = Rect {
        x: at.x.min(page.right().saturating_sub(width)),
        y: if is_under { at.y + 1 } else { at.y - height },
        width,
        height,
    };
    let inner = boxed(frame, over, look, Box::new(|block| block));
    let squares = usize::from(inner.height) - 1;
    // Where there is no room for all of them, the last row of the table stays in view.
    let top = size.rows.saturating_sub(squares);
    let mut parts = vec![(over, Part::Rest)];
    for nth in 0..squares.min(Size::MOST.rows) {
        let line = inside(row(inner, nth));
        let of_table = top + nth + 1;
        let spans = (1..=Size::MOST.columns).map(|column| {
            if of_table > size.rows || column > size.columns {
                Span::styled("□ ", look.muted)
            } else if of_table == 1 {
                Span::styled("■ ", look.strong)
            } else {
                Span::styled("■ ", look.secondary)
            }
        });
        put(frame, line, Line::from_iter(spans));
        for (x, column) in line.columns().step_by(SQUARE).zip(1..=Size::MOST.columns) {
            let place = Rect {
                width: u16::try_from(SQUARE).unwrap_or(1),
                ..x
            };
            parts.push((place, Part::Size(Size::of(column, of_table))));
        }
    }
    let said = lang::common::columns_and_rows(
        lang::common::columns(size.columns),
        lang::common::rows(size.rows),
    );
    put(frame, inside(row(inner, squares)), Line::raw(said));
    for (area, part) in parts {
        editor.drew(area, part);
    }
}

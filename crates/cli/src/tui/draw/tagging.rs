//! The sheet that renames a tag or takes it out of every note: the new name, what is said of
//! the change, and the lines that change (the design document, sections 7.23 and 7.24).

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use russmd_core::lang;
use russmd_core::retagging::Row;
use unicode_width::UnicodeWidthStr;

use super::compared::compared;
use super::{cut_to, inside, line_end, put, raise, row, rule, thumb, wrapped};
use crate::notes::clean;
use crate::tui::app::{App, Spot};

const WIDTH: u16 = 76;
/// The fewest lines that are kept for what changes, where the window has them.
const LINES: u16 = 14;

pub(super) fn tag_sheet(app: &mut App, frame: &mut Frame<'_>, area: Rect) {
    let look = app.look.clone();
    let Some(open) = &mut app.tag_sheet else {
        return;
    };
    let width = WIDTH.min(area.width);
    let room = usize::from(width).saturating_sub(5);
    let typed = open.typed();
    let typed = typed.as_deref();
    let words = open.sheet.words(typed);
    let pieces: Vec<_> = words
        .iter()
        .map(|(text, matters)| {
            let style = if *matters {
                look.strong
            } else {
                look.secondary
            };
            (clean(text), style)
        })
        .collect();
    let mut told = wrapped(&pieces, room);
    // Two lines are kept for it, so that nothing moves while it is worked out.
    told.resize(told.len().max(2), Line::default());
    let mut lines = Vec::new();
    for listed in open.sheet.ready.iter().flat_map(|ready| &ready.rows) {
        match listed {
            Row::Note { title, folder } => {
                if !lines.is_empty() {
                    lines.push(Line::default());
                }
                let title = cut_to(&clean(title), room);
                let left = room.saturating_sub(title.width() + 2);
                lines.push(Line::from(vec![
                    Span::styled(title, look.strong),
                    Span::raw("  "),
                    Span::styled(cut_to(&clean(folder), left), look.muted),
                ]));
            }
            Row::Line(line) => lines.extend(compared(line, room, &look)),
        }
    }
    let more = open.sheet.ready.as_ref().map_or(0, |ready| ready.more);
    if more > 0 {
        let said = lang::tags::and(lang::tags::more_notes(more));
        lines.push(Line::default());
        lines.push(Line::styled(said, look.muted));
    }

    // The name, what is said, a rule, the lines, a rule and what `↩` does.
    let field = usize::from(open.input.is_some()) * 2;
    let told_height = told.len();
    let fixed = u16::try_from(field + told_height + 5).unwrap_or(u16::MAX);
    let height = (fixed + LINES).min(area.height);
    let over = Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    };
    let title = open.sheet.title(typed.is_some());
    let title = Line::styled(format!(" {} ", cut_to(&clean(&title), room)), look.strong);
    let page = raise(
        frame,
        over,
        &look,
        Box::new(move |block| block.title(title)),
    );
    let mut spots = vec![(over, Spot::Over)];
    let mut at = 0;
    if let Some(input) = &open.input {
        let line = inside(row(page, at));
        let mut spans = vec![Span::styled("#", look.muted)];
        spans.extend(input.draw(room.saturating_sub(1), &look));
        put(frame, line, Line::from(spans));
        at += 2;
    }
    for line in told {
        put(frame, inside(row(page, at)), line);
        at += 1;
    }
    let foot = usize::from(page.height).saturating_sub(1);
    // In a low window what `↩` does is kept, and the lines go first.
    if at + 3 < foot {
        rule(frame, row(page, at), &look);
        rule(frame, row(page, foot - 1), &look);
        let shown = Rect {
            y: page.y + u16::try_from(at + 1).unwrap_or(0),
            height: u16::try_from(foot - at - 2).unwrap_or(0),
            ..page
        };
        let fit = usize::from(shown.height);
        open.lines = (lines.len(), fit);
        open.top = open.top.min(lines.len().saturating_sub(fit));
        let all = lines.len();
        for (nth, line) in lines.into_iter().skip(open.top).take(fit).enumerate() {
            put(frame, inside(row(shown, nth)), line);
        }
        thumb(frame, shown, open.top, all, &look);
    } else {
        open.lines = (0, 0);
    }
    let can = open.sheet.to_do(typed).is_some();
    let button = format!("↩ {}", open.sheet.button(typed));
    let line = inside(row(page, foot));
    let end = line_end(line, &button);
    let style = if can { look.strong } else { look.muted };
    put(frame, end, Line::styled(button, style));
    if can {
        spots.push((end, Spot::ChangeTag));
    }
    app.spots.extend(spots);
}

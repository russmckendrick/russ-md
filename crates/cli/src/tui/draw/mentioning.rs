//! The sheet that makes links of the places that name a note: what is said of them, and each
//! line with its tick (the design document, sections 7.23.1 and 7.24).

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use russmd_core::mentions::{Place, Row};
use unicode_width::UnicodeWidthStr;

use super::{cut_to, inside, line_end, put, raise, row, rule, thumb, wrapped};
use crate::look::Look;
use crate::notes::clean;
use crate::tui::app::{App, Spot};

const WIDTH: u16 = 76;
/// The fewest lines that are kept for the places, where the window has them.
const LINES: u16 = 14;
/// How far the words of a place are from its tick.
const TICK: usize = 2;

/// A place in `room` cells: its tick, and its line with the name in it as the link it is to
/// be.
fn drawn(place: &Place, room: usize, look: &Look) -> Vec<Line<'static>> {
    let (tick, name) = if place.on {
        (Span::styled("☑ ", look.ticked), look.link)
    } else {
        (Span::styled("☐ ", look.muted), look.strong)
    };
    let text = &place.line.text;
    let mut pieces = Vec::new();
    let mut from = 0;
    for range in &place.line.ranges {
        pieces.push((clean(&text[from..range.start]), look.secondary));
        pieces.push((clean(&text[range.clone()]), name));
        from = range.end;
    }
    pieces.push((clean(&text[from..]), look.secondary));
    let mut lines = wrapped(&pieces, room.saturating_sub(TICK));
    for (nth, line) in lines.iter_mut().enumerate() {
        let before = if nth == 0 {
            tick.clone()
        } else {
            Span::raw(" ".repeat(TICK))
        };
        line.spans.insert(0, before);
    }
    lines
}

pub(super) fn mentions(app: &mut App, frame: &mut Frame<'_>, area: Rect) {
    let look = app.look.clone();
    let Some(open) = &mut app.mentions else {
        return;
    };
    let width = WIDTH.min(area.width);
    let room = usize::from(width).saturating_sub(5);
    let words = open.sheet.words();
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
    // Two lines are kept for it, so that nothing moves once the notes have been read.
    told.resize(told.len().max(2), Line::default());
    // Each row, with the place that it is of.
    let mut lines: Vec<(Line<'static>, Option<usize>)> = Vec::new();
    for listed in open.sheet.rows() {
        match listed {
            Row::Note(note) => {
                if !lines.is_empty() {
                    lines.push((Line::default(), None));
                }
                let title = cut_to(&clean(&note.title), room);
                let left = room.saturating_sub(title.width() + 2);
                let folder = cut_to(&clean(&note.folder), left);
                let line = Line::from(vec![
                    Span::styled(title, look.strong),
                    Span::raw("  "),
                    Span::styled(folder, look.muted),
                ]);
                lines.push((line, None));
            }
            Row::Place(nth, place) => {
                let of = drawn(place, room, &look).into_iter();
                lines.extend(of.map(|line| (line, Some(nth))));
            }
        }
    }

    // What is said, a rule, the lines, a rule and what can be done.
    let fixed = u16::try_from(told.len() + 5).unwrap_or(u16::MAX);
    let height = (fixed + LINES).min(area.height);
    let over = Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    };
    let title = cut_to(&clean(&open.sheet.title()), room);
    let title = Line::styled(format!(" {title} "), look.strong);
    let page = raise(
        frame,
        over,
        &look,
        Box::new(move |block| block.title(title)),
    );
    let mut spots = vec![(over, Spot::Over)];
    let mut at = 0;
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
        let all = lines.len();
        open.lines = (all, fit);
        if open.follows {
            let is_chosen = |(_, of): &(_, Option<usize>)| *of == Some(open.sheet.at);
            // The name of the first note is in view with its first line.
            let first = match open.sheet.at {
                0 => Some(0),
                _ => lines.iter().position(is_chosen),
            };
            let last = lines.iter().rposition(is_chosen);
            if let (Some(first), Some(last)) = (first, last) {
                open.top = open.top.max((last + 1).saturating_sub(fit)).min(first);
            }
        }
        open.top = open.top.min(all.saturating_sub(fit));
        for (nth, (line, of)) in lines.into_iter().skip(open.top).take(fit).enumerate() {
            let line_at = row(shown, nth);
            put(frame, inside(line_at), line);
            if let Some(of) = of {
                if of == open.sheet.at {
                    frame.buffer_mut().set_style(line_at, look.chosen);
                }
                spots.push((line_at, Spot::Mention(of)));
            }
        }
        thumb(frame, shown, open.top, all, &look);
    } else {
        open.lines = (0, 0);
    }
    let (count, on) = open.sheet.counts();
    let line = inside(row(page, foot));
    let button = format!("↩ {}", open.sheet.button());
    let end = line_end(line, &button);
    let all = format!("a {}", open.sheet.all_button());
    // In a narrow window there is room for one of them.
    if count > 0 && all.width() + 2 < usize::from(line.width - end.width) {
        let area = Rect {
            width: u16::try_from(all.width()).unwrap_or(0),
            ..line
        };
        put(frame, area, Line::styled(all, look.secondary));
        spots.push((area, Spot::TickMentions));
    }
    let style = if on > 0 { look.strong } else { look.muted };
    put(frame, end, Line::styled(button, style));
    if on > 0 {
        spots.push((end, Spot::LinkMentions));
    }
    app.spots.extend(spots);
}

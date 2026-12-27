//! Draws the page of a diagram (the design document, section 7.24): its parts, and beside
//! them its drawing, or its text in a terminal that draws no pictures.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use russmd_core::lang;
use unicode_width::UnicodeWidthStr;

use super::{
    Columns, Keys, about, body, choose, cut_spans, cut_to, heading, inside, put, row, state_of,
    surfaces, text_in, thumb, wrapped,
};
use crate::look::Look;
use crate::notes::clean;
use crate::tui::app::{App, Board, Part, Spot, View};
use crate::tui::pictures::row_of;

/// How wide the parts are beside the drawing, and the page that has room for both.
const PARTS: std::ops::RangeInclusive<u16> = 36..=54;
const BOTH: u16 = 84;
/// The lines kept between the chosen part and the edge of the page.
const NEAR: usize = 1;

pub(super) fn diagram(app: &mut App, frame: &mut Frame<'_>, area: Rect, page: Rect, look: &Look) {
    app.follow_board();
    if app.board.is_none() {
        // It went as the page was to be drawn.
        return super::columns(app, frame, area, page, look);
    }
    let alone = Columns {
        sidebar: None,
        list: None,
        note: Some(page),
    };
    surfaces(frame, area, page, &alone, look);
    let room = body(page);
    app.note_height = usize::from(room.height);
    head(app, frame, page, look);
    let Some(board) = &app.board else {
        return;
    };
    let both = page.width >= BOTH;
    let left = |width: u16| Rect { width, ..room };
    let right = |width: u16| Rect {
        x: room.x + width + 1,
        width: room.width.saturating_sub(width + 1),
        ..room
    };
    match board.view {
        View::Source => {
            let width = if both { room.width / 2 } else { room.width };
            let text = Rect {
                x: room.x + 2,
                width: width.saturating_sub(3),
                height: if both {
                    room.height
                } else {
                    // Why it cannot be drawn is under the text then.
                    room.height.saturating_sub(3)
                },
                ..room
            };
            let problem = board.problem.clone();
            text_in(app, frame, text, look);
            if both {
                edge(frame, page, width, look);
                drawing(app, frame, right(width), look);
            } else if let Some(problem) = problem {
                let under = Rect {
                    y: text.bottom() + 1,
                    height: room.height.saturating_sub(text.height + 1),
                    ..room
                };
                trouble(frame, under, &problem, look);
            }
        }
        View::Parts if board.has_parts() && both => {
            let width = (page.width * 2 / 5).clamp(*PARTS.start(), *PARTS.end());
            parts(app, frame, left(width), look);
            edge(frame, page, width, look);
            drawing(app, frame, right(width), look);
        }
        View::Parts if board.has_parts() => parts(app, frame, room, look),
        View::Parts | View::Larger => drawing(app, frame, room, look),
    }
}

/// The note it is in and what kind it is, and at the right what has become of what was done.
fn head(app: &mut App, frame: &mut Frame<'_>, page: Rect, look: &Look) {
    let Some(board) = &app.board else {
        return;
    };
    let rel = board.rel();
    let (place, name) = {
        let about = about(app, rel);
        (about.place, about.name)
    };
    let kind = board.kind();
    let end = match app.editor.as_ref().filter(|_| board.is_written_in()) {
        Some(editor) => state_of(editor, app.asking),
        None => "",
    };
    let line = inside(row(page, 0));
    let room = usize::from(line.width).saturating_sub(kind.width() + end.width() + 6);
    let name = if name.is_empty() { place } else { name };
    let spans = vec![
        Span::styled(format!("{} / ", cut_to(&name, room)), look.muted),
        Span::styled(kind, look.strong),
    ];
    let spans = cut_spans(spans, usize::from(line.width));
    heading(frame, page, spans, end, look);
}

/// The line between the parts and the drawing, from the rule under the top line down.
fn edge(frame: &mut Frame<'_>, page: Rect, at: u16, look: &Look) {
    for line in 1..usize::from(page.height) {
        let cell = Rect {
            x: page.x + at,
            width: 1,
            ..row(page, line)
        };
        let mark = if line == 1 { "┬" } else { "│" };
        put(frame, cell, Line::styled(mark, look.rule));
    }
}

/// The diagram and its parts, one of which is chosen.
fn parts(app: &mut App, frame: &mut Frame<'_>, area: Rect, look: &Look) {
    let Some(board) = &mut app.board else {
        return;
    };
    let rows = board.rows();
    let height = usize::from(area.height);
    let on = board.row();
    if !board.loose {
        let near = NEAR.min(height.saturating_sub(1) / 2);
        board.top = board
            .top
            .min(on.saturating_sub(near))
            .max((on + near + 1).saturating_sub(height));
    }
    board.top = board.top.min(rows.len().saturating_sub(height));
    let top = board.top;
    for (at, part) in rows.iter().enumerate().skip(top).take(height) {
        let line = row(area, at - top);
        if at == on {
            choose(frame, line, true, look.chosen, look);
        }
        // They are in from the diagram that they are parts of.
        let text = inside(line);
        let set_in = if at == 0 { 0 } else { 2 };
        let text = Rect {
            x: text.x + set_in,
            width: text.width.saturating_sub(set_in),
            ..text
        };
        let first = if at == 0 { look.strong } else { Style::new() };
        put(
            frame,
            text,
            named(part, usize::from(text.width), first, look),
        );
        app.spots.push((line, Spot::Part(at)));
    }
    thumb(frame, area, top, rows.len(), look);
}

/// The drawing, or the text of the diagram where there is none, with what is wrong over it.
fn drawing(app: &mut App, frame: &mut Frame<'_>, area: Rect, look: &Look) {
    let Some(board) = &app.board else {
        return;
    };
    let mut room = Rect {
        x: area.x + 1,
        width: area.width.saturating_sub(2),
        ..area
    };
    if let Some(problem) = &board.problem {
        let taken = trouble(frame, area, problem, look) + 1;
        room.y += taken.min(room.height);
        room.height = room.height.saturating_sub(taken);
    }
    let shown = app.pictures.as_mut().filter(|_| app.show_pictures);
    let Some(pictures) = shown else {
        // While it is written the text is beside this.
        if board.view != View::Source {
            source(board, frame, room, look);
        } else if board.problem.is_none() {
            list_of_parts(board, frame, room, look);
        }
        return;
    };
    let size = (usize::from(room.width), usize::from(room.height));
    let part = board.part.as_ref();
    let Some(placed) = pictures.board(&board.source, part, size) else {
        return;
    };
    let cells = |count: usize| u16::try_from(count).unwrap_or(u16::MAX);
    let (wide, high) = (
        cells(placed.columns).min(room.width),
        cells(placed.rows).min(room.height),
    );
    let picture = Rect {
        x: room.x + (room.width - wide) / 2,
        y: room.y + (room.height - high) / 2,
        width: wide,
        height: high,
    };
    // Anywhere beside it is the whole diagram.
    app.spots.push((area, Spot::Part(0)));
    app.spots.push((picture, Spot::Drawn));
    for at in 0..usize::from(high) {
        put(frame, row(picture, at), Line::from(row_of(placed, at)));
    }
}

/// Why it cannot be drawn, and how many lines that took.
fn trouble(frame: &mut Frame<'_>, area: Rect, problem: &str, look: &Look) -> u16 {
    let text = inside(area);
    let lines = wrapped(
        &[(clean(problem), look.overdue)],
        usize::from(text.width).max(1),
    );
    let mut taken = 0;
    for (at, line) in lines.into_iter().take(usize::from(area.height)).enumerate() {
        put(frame, row(text, at), line);
        taken += 1;
    }
    taken
}

fn source(board: &Board, frame: &mut Frame<'_>, area: Rect, look: &Look) {
    let text = inside(area);
    for (at, line) in board
        .source
        .lines()
        .take(usize::from(area.height))
        .enumerate()
    {
        let line = cut_to(&clean(line), usize::from(text.width));
        put(frame, row(text, at), Line::styled(line, look.secondary));
    }
}

/// What there is in it so far, beside its source.
fn list_of_parts(board: &Board, frame: &mut Frame<'_>, area: Rect, look: &Look) {
    let text = inside(area);
    let rows = board.rows();
    for (at, part) in rows.iter().take(usize::from(area.height)).enumerate() {
        let line = named(part, usize::from(text.width), look.secondary, look);
        put(frame, row(text, at), line);
    }
}

/// A part in one line: what is written on it, and the boxes that a line is between. Both of
/// those are there however little room there is.
fn named(part: &Part, room: usize, style: Style, look: &Look) -> Line<'static> {
    const TO: &str = " → ";
    let words = clean(&part.words);
    let Some((from, to)) = &part.ends else {
        return cut_spans(vec![Span::styled(words, style)], room);
    };
    let (from, to) = (clean(from), clean(to));
    let style = if words.is_empty() { style } else { look.muted };
    let between = |room: usize| {
        let room = room.saturating_sub(TO.width());
        let half = room / 2;
        let least = from.width().min(half.max(room.saturating_sub(to.width())));
        let from = cut_to(&from, least);
        let to = cut_to(&to, room.saturating_sub(from.width()));
        format!("{from}{TO}{to}")
    };
    if words.is_empty() {
        return Line::styled(between(room), style);
    }
    // The words have more than half, and all that the boxes leave.
    let ends = from.width() + TO.width() + to.width() + 2;
    let words = cut_to(&words, room.saturating_sub(ends.min(room * 2 / 5)));
    let ends = between(room.saturating_sub(words.width() + 2));
    Line::from(vec![
        Span::raw(words),
        Span::styled(format!("  {ends}"), style),
    ])
}

/// The keys of the page, as the foot says them.
pub(super) fn keys_of(board: &Board) -> Keys {
    let is_part = board.part.is_some();
    match (board.is_written_in(), board.has_parts(), is_part) {
        (true, true, true) => {
            const {
                &[
                    ("↩", lang::terminal::write_on_it()),
                    ("a", lang::terminal::add()),
                    (".", lang::terminal::menu()),
                    ("⌫", lang::terminal::remove()),
                    ("⌃Z", lang::terminal::undo()),
                    ("e", lang::terminal::its_source()),
                    ("esc", lang::terminal::the_whole_diagram()),
                ]
            }
        }
        (true, true, false) => {
            const {
                &[
                    ("↑ ↓", lang::terminal::a_part()),
                    ("a", lang::terminal::add()),
                    (".", lang::terminal::menu()),
                    ("e", lang::terminal::its_source()),
                    ("z", lang::terminal::larger()),
                    ("s", lang::terminal::save()),
                    ("esc", lang::terminal::back()),
                ]
            }
        }
        (true, false, _) => {
            const {
                &[
                    ("e", lang::terminal::its_source()),
                    (".", lang::terminal::menu()),
                    ("s", lang::terminal::save()),
                    ("esc", lang::terminal::back()),
                ]
            }
        }
        (false, true, _) => {
            const {
                &[
                    ("↑ ↓", lang::terminal::a_part()),
                    ("z", lang::terminal::larger()),
                    ("s", lang::terminal::save()),
                    ("esc", lang::terminal::back()),
                ]
            }
        }
        (false, false, _) => {
            const {
                &[
                    ("s", lang::terminal::save()),
                    ("esc", lang::terminal::back()),
                ]
            }
        }
    }
}

/// While its source is written.
pub(super) const IN_SOURCE: Keys = &[
    ("esc", lang::terminal::back()),
    ("⌃S", lang::terminal::save()),
    ("⌃Z", lang::terminal::undo()),
    ("⌃Y", lang::terminal::redo()),
    ("⌃F", lang::terminal::find()),
];

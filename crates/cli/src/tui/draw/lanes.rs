//! Draws the todos as a board (the design document, section 7.24): as many of its columns as
//! there is room for, each with its cards, and a mark at the side where there are more.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use russmd_core::board::Column as Status;
use russmd_core::dates::Date;
use russmd_core::due::When;
use russmd_core::lang;
use russmd_core::settings::TodoView;
use unicode_width::UnicodeWidthStr;

use super::{AIRY, cut_to, inside, line_end, over, put, row, wrapped};
use crate::look::Look;
use crate::notes::clean;
use crate::tui::app::{App, Do, Grip, Lane, Spot, TodoCard as Card};

/// The least that a column is wide and the most, and the cells between two.
const LEAST: usize = 24;
const MOST: usize = 48;
const BETWEEN: usize = 2;

pub(super) fn board(app: &mut App, frame: &mut Frame<'_>, column: Rect, look: &Look) {
    let lanes = app.board_page();
    let airy = column.height >= AIRY;
    head(app, frame, row(column, 0), airy, look);
    if airy {
        let said = match app.open_in_scope() {
            (0, _) => lang::todos::everything_is_done().to_owned(),
            (open, notes) => lang::terminal::to_do_in(lang::common::notes(notes), open),
        };
        said_and_scope(app, frame, row(column, 2), &said, look);
    }
    let from = if airy { 4 } else { 2 };
    let area = Rect {
        x: column.x + 1,
        y: column.y + from,
        width: column.width.saturating_sub(2),
        height: column.height.saturating_sub(from),
    };
    let (width, height) = (usize::from(area.width), usize::from(area.height));
    app.note_height = height;
    if lanes.is_empty() || height < 4 {
        return;
    }

    let fit = ((width + BETWEEN) / (LEAST + BETWEEN)).clamp(1, lanes.len());
    let wide = ((width + BETWEEN) / fit).saturating_sub(BETWEEN).min(MOST);
    let (at, card) = app.at_on_board(&lanes);
    let keyboard = app.lanes_have_keys();
    app.lanes.tops.resize(lanes.len(), 0);
    let first = app.lanes.first.clamp((at + 1).saturating_sub(fit), at);
    let first = first.min(lanes.len() - fit);
    app.lanes.first = first;
    for (nth, lane) in lanes.iter().enumerate().skip(first).take(fit) {
        let place = Rect {
            x: area.x + u16::try_from((nth - first) * (wide + BETWEEN)).unwrap_or(0),
            width: u16::try_from(wide).unwrap_or(area.width).min(area.width),
            ..area
        };
        app.drew(place, Spot::Lane(nth));
        // What is out of sight at either side is at the side of the names.
        let more = (
            (nth == first && first > 0).then_some(nth.wrapping_sub(1)),
            (nth + 1 == first + fit && nth + 1 < lanes.len()).then_some(nth + 1),
        );
        name(app, frame, place, lane, at == nth && keyboard, more, look);
        let cards = Rect {
            y: place.y + 2,
            height: place.height - 2,
            ..place
        };
        let chosen = card.filter(|_| at == nth);
        draw_cards(app, frame, cards, (nth, lane), chosen, look);
        if app.lanes.over == Some(nth) {
            frame.buffer_mut().set_style(place, look.chosen);
        }
    }
    if let Some(((lane, card), grip)) = app.held_card()
        && let Some(card) = lanes.get(lane).and_then(|lane| lane.cards.get(card))
    {
        held(frame, (area, wide), (card, grip), app.today, look);
    }
}

/// The card of a todo that is being dragged, over everything else and held where it was picked
/// up. It is no place to press on, so that what is under the pointer is what is under the card.
pub(super) fn held(
    frame: &mut Frame<'_>,
    (area, wide): (Rect, usize),
    (card, grip): (&Card, Grip),
    today: Date,
    look: &Look,
) {
    let lines = written(card, wide.saturating_sub(1), today, look);
    let width = u16::try_from(wide + 1).unwrap_or(area.width);
    let height = u16::try_from(lines.len()).unwrap_or(area.height);
    // What was picked up can be larger than the card, which is under the pointer all the same.
    let into = (
        grip.into.0.min(width.saturating_sub(2)),
        grip.into.1.min(height.saturating_sub(1)),
    );
    // It stays on the page.
    let within = |at: u16, from: u16, to: u16| at.clamp(from, to.max(from));
    let place = Rect {
        x: within(
            grip.at.x.saturating_sub(into.0),
            area.x,
            area.right().saturating_sub(width),
        ),
        y: within(
            grip.at.y.saturating_sub(into.1),
            area.y,
            area.bottom().saturating_sub(height),
        ),
        width,
        height,
    }
    .intersection(area);
    over::tone(frame, place, look);
    for (nth, line) in lines
        .into_iter()
        .take(usize::from(place.height))
        .enumerate()
    {
        let line = std::iter::once(Span::raw(" ")).chain(line.spans);
        put(frame, row(place, nth), Line::from_iter(line));
    }
}

/// "Todo", and at the right how it is shown.
fn head(app: &mut App, frame: &mut Frame<'_>, top: Rect, airy: bool, look: &Look) {
    let line = inside(top);
    let mut name = lang::common::todo().to_owned();
    // With no line for it, what is shown is said here if it is not everything.
    if !airy && app.todo_scope() != russmd_core::todo_scope::TodoScope::All {
        name = format!("{name} · {}", clean(&app.todo_scope_name()));
    }
    let room = usize::from(line.width);
    put(frame, line, Line::styled(cut_to(&name, room), look.strong));
    let used = name.width();
    let buttons = views(TodoView::Board, look);
    let wide: usize = buttons.iter().map(|(text, ..)| text.width()).sum();
    if used + wide + 2 <= room {
        buttons_at_end(app, frame, line, buttons);
    }
}

/// The ways that the todos can be shown, with the one that they are in marked.
pub(super) fn views(now: TodoView, look: &Look) -> Vec<(&'static str, Style, Option<Do>)> {
    let mut buttons = Vec::new();
    for view in TodoView::ALL {
        if !buttons.is_empty() {
            buttons.push(("  ", look.muted, None));
        }
        let style = if view == now { look.chosen } else { look.muted };
        buttons.push((view.label(), style, Some(Do::TodosAs(view))));
    }
    buttons
}

/// Puts words that can be clicked at the end of a line.
pub(super) fn buttons_at_end(
    app: &mut App,
    frame: &mut Frame<'_>,
    line: Rect,
    buttons: Vec<(&'static str, Style, Option<Do>)>,
) {
    let wide: usize = buttons.iter().map(|(text, ..)| text.width()).sum();
    let mut from = line.right() - u16::try_from(wide).unwrap_or(0).min(line.width);
    for (text, style, does) in buttons {
        let place = Rect {
            x: from,
            width: u16::try_from(text.width()).unwrap_or(0),
            ..line
        };
        put(frame, place, Line::styled(text, style));
        if let Some(does) = does {
            app.drew(place, Spot::Do(does));
        }
        from += place.width;
    }
}

/// How much there is to do, and at the right which todos are shown, with the menu that
/// chooses.
pub(super) fn said_and_scope(
    app: &mut App,
    frame: &mut Frame<'_>,
    line: Rect,
    said: &str,
    look: &Look,
) {
    let line = inside(line);
    let room = usize::from(line.width);
    let scope = cut_to(&clean(&app.todo_scope_name()), (room / 2).max(8));
    let scope = format!("{scope} ▾");
    let left = room.saturating_sub(scope.width() + 2);
    put(frame, line, Line::styled(cut_to(said, left), look.muted));
    let place = line_end(line, &scope);
    put(frame, place, Line::styled(scope, look.secondary));
    app.drew(place, Spot::Do(Do::FilterTodos));
}

/// The name of a column and how many are in it, over a hairline.
fn name(
    app: &mut App,
    frame: &mut Frame<'_>,
    place: Rect,
    lane: &Lane,
    keyboard: bool,
    (before, after): (Option<usize>, Option<usize>),
    look: &Look,
) {
    let line = Rect {
        x: place.x + 1,
        width: place.width.saturating_sub(1),
        ..row(place, 0)
    };
    let count = lang::grouped(lane.count);
    let marks = 2 * (usize::from(before.is_some()) + usize::from(after.is_some()));
    let room = usize::from(line.width).saturating_sub(count.width() + 2 + marks);
    let mut spans = Vec::new();
    if before.is_some() {
        spans.push(Span::styled("‹ ", look.secondary));
    }
    let style = if keyboard && lane.cards.is_empty() {
        look.strong.patch(look.chosen)
    } else {
        look.strong
    };
    spans.push(Span::styled(cut_to(&clean(&lane.name), room), style));
    spans.push(Span::styled(format!("  {count}"), look.muted));
    put(frame, line, Line::from(spans));
    if let Some(before) = before {
        app.drew(Rect { width: 1, ..line }, Spot::Lane(before));
    }
    if let Some(after) = after {
        let place = line_end(line, "›");
        put(frame, place, Line::styled("›", look.secondary));
        app.drew(place, Spot::Lane(after));
    }
    let rule = "─".repeat(usize::from(line.width));
    let under = Rect {
        y: line.y + 1,
        ..line
    };
    put(frame, under, Line::styled(rule, look.rule));
}

fn draw_cards(
    app: &mut App,
    frame: &mut Frame<'_>,
    area: Rect,
    (nth, lane): (usize, &Lane),
    chosen: Option<usize>,
    look: &Look,
) {
    let (width, height) = (usize::from(area.width), usize::from(area.height));
    if lane.cards.is_empty() {
        let why = if lane.column == Status::Done && lane.count > 0 {
            lang::todos::completed_todos_are_not_shown()
        } else {
            lang::todos::nothing_in_this_column()
        };
        let lines = wrapped(&[(why.to_owned(), look.muted)], width.saturating_sub(1));
        for (at, line) in lines.into_iter().take(height).enumerate() {
            let line = std::iter::once(Span::raw(" ")).chain(line.spans);
            put(frame, row(area, at), Line::from_iter(line));
        }
        return;
    }
    let today = app.today;
    let drawn = |card: &Card| written(card, width.saturating_sub(1), today, look);
    let mut top = app.lanes.tops[nth].min(lane.cards.len() - 1);
    if let Some(chosen) = chosen.filter(|_| !app.lanes.loose) {
        // The first from which there is room for the whole of the chosen one.
        let (mut least, mut used) = (chosen, 0);
        for (at, card) in lane.cards[..=chosen].iter().enumerate().rev() {
            used += drawn(card).len();
            if used > height && at != chosen {
                break;
            }
            (least, used) = (at, used + 1);
        }
        top = top.clamp(least, chosen);
    }
    app.lanes.tops[nth] = top;
    let keyboard = app.lanes_have_keys();
    let away = app.held_card().map(|(from, _)| from);
    let mut at = 0;
    let mut last = top;
    for (number, card) in lane.cards.iter().enumerate().skip(top) {
        if at >= height {
            break;
        }
        last = number;
        let lines = drawn(card);
        let tall = lines.len().min(height - at);
        let place = Rect {
            height: u16::try_from(tall).unwrap_or(1),
            ..row(area, at)
        };
        for (nth, line) in lines.into_iter().take(tall).enumerate() {
            let line = std::iter::once(Span::raw(" ")).chain(line.spans);
            put(frame, row(place, nth), Line::from_iter(line));
        }
        if away == Some((nth, number)) {
            // It is under the pointer, and this is only where it was.
            frame.buffer_mut().set_style(place, look.muted);
        } else if chosen == Some(number) {
            frame.buffer_mut().set_style(place, look.chosen);
            if keyboard {
                let bar = Rect {
                    width: 1,
                    ..row(place, 0)
                };
                put(frame, bar, Line::styled("▌", look.strong));
            }
        }
        app.drew(place, Spot::Card(nth, number));
        let check = Rect {
            x: place.x + 1,
            width: 2,
            ..row(place, 0)
        };
        app.drew(check, Spot::CardBox(nth, number));
        at += tall + 1;
    }
    // That there are more is said over the hairline, which is where the eye is.
    let more = (top > 0, last + 1 < lane.cards.len() || at > height + 1);
    let marks = match more {
        (true, true) => "↑↓",
        (true, false) => "↑",
        (false, true) => "↓",
        (false, false) => return,
    };
    let rule = Rect {
        y: area.y - 1,
        height: 1,
        ..area
    };
    put(
        frame,
        line_end(rule, marks),
        Line::styled(marks, look.muted),
    );
}

/// A card: its box and its words, and under them its note with the day it is due.
fn written(card: &Card, width: usize, today: Date, look: &Look) -> Vec<Line<'static>> {
    let item = &card.item;
    let (mark, mark_style, style) = if item.done {
        ("☑ ", look.ticked, look.done)
    } else {
        ("☐ ", look.muted, Style::new())
    };
    let words = if item.shown.is_empty() {
        &item.text
    } else {
        &item.shown
    };
    let words = wrapped(&[(clean(words), style)], width.saturating_sub(2));
    let mut lines: Vec<Line<'static>> = words
        .into_iter()
        .enumerate()
        .map(|(nth, words)| {
            let before = if nth == 0 {
                Span::styled(mark, mark_style)
            } else {
                Span::raw("  ")
            };
            Line::from_iter(std::iter::once(before).chain(words.spans))
        })
        .collect();
    if lines.is_empty() {
        lines.push(Line::styled(mark, mark_style));
    }
    let mut due = item.due_label(today).unwrap_or_default();
    if item.every.is_some() && !due.is_empty() {
        due.insert_str(0, "↻ ");
    }
    let late = !item.done
        && item
            .due
            .is_some_and(|due| When::of(due, today) == When::Overdue);
    let room = width.saturating_sub(2);
    let left = room.saturating_sub(if due.is_empty() { 0 } else { due.width() + 1 });
    let from = cut_to(&clean(&card.from), left);
    let gap = room.saturating_sub(from.width() + due.width());
    lines.push(Line::from(vec![
        Span::raw("  "),
        Span::styled(from, look.muted),
        Span::raw(" ".repeat(gap)),
        Span::styled(due, if late { look.overdue } else { look.muted }),
    ]));
    lines
}

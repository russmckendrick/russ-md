//! Draws the todos as a board (the design document, section 7.24): as many of its columns as
//! there is room for, each with its cards, and a mark at the side where there are more. The
//! board of notes is drawn with the same ([`super::note_board`]).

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
use crate::tui::app::{Along, App, Do, Grip, Spot, TodoCard as Card};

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
    app.note_height = usize::from(area.height);

    let (lane, card) = app.at_on_board(&lanes);
    let heads = lanes.iter().map(|lane| Head {
        name: clean(&lane.name),
        count: lane.count,
        cards: lane.cards.len(),
        why: if lane.column == Status::Done && lane.count > 0 {
            lang::todos::completed_todos_are_not_shown()
        } else {
            lang::todos::nothing_in_this_column()
        },
    });
    let (today, held_at) = (app.today, app.held_card());
    let of = |lane: usize, card: usize, width: usize| {
        let card = lanes.get(lane).and_then(|lane| lane.cards.get(card));
        card.map_or_else(Vec::new, |card| written(card, width, today, look))
    };
    let sheet = Sheet {
        heads: heads.collect(),
        at: (lane, card),
        keyboard: app.lanes_have_keys(),
        written: &of,
        picked: &|_, _| false,
        away: &|lane, card| held_at.is_some_and(|(from, _)| from == (lane, card)),
        has_boxes: true,
        has_names: false,
    };
    let along = std::mem::take(&mut app.lanes.along);
    let (along, wide) = lay_out(app, frame, area, &sheet, along, look);
    app.lanes.along = along;
    if let Some(((lane, card), grip)) = held_at {
        let lines = of(lane, card, wide.saturating_sub(1));
        held(frame, (area, wide), lines, grip, look);
    }
}

/// What is over the cards of a column.
pub(super) struct Head {
    pub name: String,
    pub count: usize,
    /// How many of those have a card, and what is said when none has.
    pub cards: usize,
    pub why: &'static str,
}

/// A board as it is drawn, of todos or of notes.
pub(super) struct Sheet<'a> {
    pub heads: Vec<Head>,
    /// Where the keys are: a column, and a card in it unless they are at its name.
    pub at: (usize, Option<usize>),
    pub keyboard: bool,
    /// The lines of a card, by its column and its number, in so many cells.
    pub written: &'a dyn Fn(usize, usize, usize) -> Vec<Line<'static>>,
    /// Whether one is selected with others, and whether it is being dragged.
    pub picked: &'a dyn Fn(usize, usize) -> bool,
    pub away: &'a dyn Fn(usize, usize) -> bool,
    /// Whether the cards have boxes to tick, and the columns names to hold.
    pub has_boxes: bool,
    pub has_names: bool,
}

/// Draws as many of the columns as there is room for. This gives back how far along it is now
/// and how wide a column was.
pub(super) fn lay_out(
    app: &mut App,
    frame: &mut Frame<'_>,
    area: Rect,
    sheet: &Sheet<'_>,
    mut along: Along,
    look: &Look,
) -> (Along, usize) {
    let (width, count) = (usize::from(area.width), sheet.heads.len());
    if count == 0 || area.height < 4 {
        return (along, 0);
    }
    let fit = ((width + BETWEEN) / (LEAST + BETWEEN)).clamp(1, count);
    let wide = ((width + BETWEEN) / fit).saturating_sub(BETWEEN).min(MOST);
    let (at, card) = sheet.at;
    along.tops.resize(count, 0);
    let first = along.first.clamp((at + 1).saturating_sub(fit), at);
    along.first = first.min(count - fit);
    let first = along.first;
    for nth in first..first + fit {
        let place = Rect {
            x: area.x + u16::try_from((nth - first) * (wide + BETWEEN)).unwrap_or(0),
            width: u16::try_from(wide).unwrap_or(area.width).min(area.width),
            ..area
        };
        app.drew(place, Spot::Lane(nth));
        // What is out of sight at either side is at the side of the names.
        let more = (
            (nth == first && first > 0).then(|| first - 1),
            (nth + 1 == first + fit && nth + 1 < count).then_some(nth + 1),
        );
        name(app, frame, place, sheet, nth, more, look);
        let cards = Rect {
            y: place.y + 2,
            height: place.height - 2,
            ..place
        };
        let chosen = card.filter(|_| at == nth);
        draw_cards(app, frame, cards, (nth, chosen), sheet, &mut along, look);
        if along.over == Some(nth) {
            frame.buffer_mut().set_style(place, look.chosen);
        }
    }
    (along, wide)
}

/// The card that is being dragged, over everything else and held where it was picked up. It is
/// no place to press on, so that what is under the pointer is what is under the card.
pub(super) fn held(
    frame: &mut Frame<'_>,
    (area, wide): (Rect, usize),
    lines: Vec<Line<'static>>,
    grip: Grip,
    look: &Look,
) {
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
    sheet: &Sheet<'_>,
    nth: usize,
    (before, after): (Option<usize>, Option<usize>),
    look: &Look,
) {
    let head = &sheet.heads[nth];
    let line = Rect {
        x: place.x + 1,
        width: place.width.saturating_sub(1),
        ..row(place, 0)
    };
    let count = lang::grouped(head.count);
    let marks = 2 * (usize::from(before.is_some()) + usize::from(after.is_some()));
    let room = usize::from(line.width).saturating_sub(count.width() + 2 + marks);
    let mut spans = Vec::new();
    if before.is_some() {
        spans.push(Span::styled("‹ ", look.secondary));
    }
    // The keys are at the name of a column that has no cards.
    let style = if sheet.keyboard && sheet.at == (nth, None) {
        look.strong.patch(look.chosen)
    } else {
        look.strong
    };
    spans.push(Span::styled(cut_to(&head.name, room), style));
    spans.push(Span::styled(format!("  {count}"), look.muted));
    put(frame, line, Line::from(spans));
    if sheet.has_names {
        app.drew(line, Spot::LaneName(nth));
    }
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

/// The cards of a column, from the first of them that is in sight.
fn draw_cards(
    app: &mut App,
    frame: &mut Frame<'_>,
    area: Rect,
    (nth, chosen): (usize, Option<usize>),
    sheet: &Sheet<'_>,
    along: &mut Along,
    look: &Look,
) {
    let head = &sheet.heads[nth];
    let (width, height) = (usize::from(area.width), usize::from(area.height));
    if head.cards == 0 {
        let lines = wrapped(
            &[(head.why.to_owned(), look.muted)],
            width.saturating_sub(1),
        );
        for (at, line) in lines.into_iter().take(height).enumerate() {
            let line = std::iter::once(Span::raw(" ")).chain(line.spans);
            put(frame, row(area, at), Line::from_iter(line));
        }
        return;
    }
    let drawn = |card: usize| (sheet.written)(nth, card, width.saturating_sub(1));
    let mut top = along.tops[nth].min(head.cards - 1);
    if let Some(chosen) = chosen.filter(|_| !along.loose) {
        // The first from which there is room for the whole of the chosen one.
        let (mut least, mut used) = (chosen, 0);
        for at in (0..=chosen).rev() {
            used += drawn(at).len();
            if used > height && at != chosen {
                break;
            }
            (least, used) = (at, used + 1);
        }
        top = top.clamp(least, chosen);
    }
    along.tops[nth] = top;
    let mut at = 0;
    let mut last = top;
    for number in top..head.cards {
        if at >= height {
            break;
        }
        last = number;
        let lines = drawn(number);
        let tall = lines.len().min(height - at);
        let place = Rect {
            height: u16::try_from(tall).unwrap_or(1),
            ..row(area, at)
        };
        for (nth, line) in lines.into_iter().take(tall).enumerate() {
            let line = std::iter::once(Span::raw(" ")).chain(line.spans);
            put(frame, row(place, nth), Line::from_iter(line));
        }
        let is_chosen = chosen == Some(number);
        if (sheet.away)(nth, number) {
            // It is under the pointer, and this is only where it was.
            frame.buffer_mut().set_style(place, look.muted);
        } else {
            if is_chosen || (sheet.picked)(nth, number) {
                frame.buffer_mut().set_style(place, look.chosen);
            }
            if is_chosen && sheet.keyboard {
                let bar = Rect {
                    width: 1,
                    ..row(place, 0)
                };
                put(frame, bar, Line::styled("▌", look.strong));
            }
        }
        app.drew(place, Spot::Card(nth, number));
        if sheet.has_boxes {
            let check = Rect {
                x: place.x + 1,
                width: 2,
                ..row(place, 0)
            };
            app.drew(check, Spot::CardBox(nth, number));
        }
        at += tall + 1;
    }
    // That there are more is said over the hairline, which is where the eye is.
    let more = (top > 0, last + 1 < head.cards || at > height + 1);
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
pub(super) fn written(card: &Card, width: usize, today: Date, look: &Look) -> Vec<Line<'static>> {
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

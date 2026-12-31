//! Draws the notes of a folder or with a tag as a board (the design document, section 7.2.1),
//! as the board of the todos is drawn.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use russmd_core::lang;
use russmd_core::settings::TodoView;
use unicode_width::UnicodeWidthStr;

use super::lanes::{Head, Sheet, buttons_at_end, held, lay_out};
use super::{AIRY, cut_to, inside, line_end, put, row, wrapped};
use crate::look::Look;
use crate::notes::clean;
use crate::tui::app::{App, Do, NoteCard as Card, OnNotes, Spot};

/// The most lines that the title of a card has, and how its note begins.
const LINES: usize = 2;

pub(super) fn board(app: &mut App, frame: &mut Frame<'_>, column: Rect, look: &Look) {
    let lanes = app.note_lanes();
    let airy = column.height >= AIRY;
    head(app, frame, row(column, 0), look);
    if airy {
        about(app, frame, row(column, 2), look);
    }
    let from = if airy { 4 } else { 2 };
    let area = Rect {
        x: column.x + 1,
        y: column.y + from,
        width: column.width.saturating_sub(2),
        height: column.height.saturating_sub(from),
    };
    app.note_height = usize::from(area.height);

    let heads = lanes.iter().map(|lane| Head {
        name: clean(&lane.name),
        count: lane.cards.len(),
        cards: lane.cards.len(),
        why: lang::board::no_notes(),
    });
    let of = |lane: usize, card: usize, width: usize| {
        let card = lanes.get(lane).and_then(|lane| lane.cards.get(card));
        card.map_or_else(Vec::new, |card| written(card, width, look))
    };
    let selected = app.all_selected();
    let picked = |lane: usize, card: usize| {
        let card = lanes.get(lane).and_then(|lane| lane.cards.get(card));
        card.is_some_and(|card| selected.contains(&card.rel))
    };
    let held_at = app.held_on_note_board();
    // The others that are selected go with one that is dragged.
    let several = match held_at {
        Some((OnNotes::Card(lane, card), _)) => selected.len() > 1 && picked(lane, card),
        _ => false,
    };
    let away = |lane: usize, card: usize| {
        let is_it = matches!(held_at, Some((OnNotes::Card(..), _)))
            && held_at.is_some_and(|(on, _)| on == OnNotes::Card(lane, card));
        is_it || several && picked(lane, card)
    };
    let sheet = Sheet {
        heads: heads.collect(),
        at: app.at_on_note_board(),
        keyboard: app.note_board_has_keys(),
        written: &of,
        picked: &picked,
        away: &away,
        has_boxes: false,
        has_names: true,
    };
    let along = std::mem::take(&mut app.note_lanes.along);
    let (along, wide) = lay_out(app, frame, area, &sheet, along, look);
    app.note_lanes.along = along;
    let Some((on, grip)) = held_at else {
        return;
    };
    let one = |text: String| {
        let text = cut_to(&text, wide.saturating_sub(1));
        vec![Line::from(Span::styled(text, look.strong))]
    };
    let lines = match on {
        OnNotes::Card(..) if several => one(lang::notes::notes(selected.len())),
        OnNotes::Card(lane, card) => of(lane, card, wide.saturating_sub(1)),
        OnNotes::Name(lane) => one(lanes
            .get(lane)
            .map_or_else(String::new, |on| clean(&on.name))),
    };
    held(frame, (area, wide), lines, grip, look);
}

/// The name of the place, and at the right the two ways that its notes can be shown.
fn head(app: &mut App, frame: &mut Frame<'_>, top: Rect, look: &Look) {
    let line = inside(top);
    let name = clean(&app.place_name());
    let buttons = vec![
        (TodoView::List.label(), look.muted, Some(Do::NotesAsBoard)),
        ("  ", look.muted, None),
        (TodoView::Board.label(), look.chosen, None),
    ];
    let wide: usize = buttons.iter().map(|(text, ..)| text.width()).sum();
    let room = usize::from(line.width);
    put(frame, line, Line::styled(cut_to(&name, room), look.strong));
    if name.width() + wide + 2 <= room {
        buttons_at_end(app, frame, line, buttons);
    }
}

/// How many notes there are, or are selected, with what is said of the folder, and at the right
/// what makes a column.
fn about(app: &mut App, frame: &mut Frame<'_>, line: Rect, look: &Look) {
    let line = inside(line);
    let new = format!("+ {}", lang::board::new_column());
    let left = usize::from(line.width).saturating_sub(new.width() + 2);
    let mut said = if app.has_selected() {
        lang::notes::notes_selected(app.all_selected().len())
    } else {
        lang::common::notes(app.note_lanes().iter().map(|lane| lane.cards.len()).sum())
    };
    if let Some(description) = app.description() {
        said = format!("{said} · {}", clean(description));
    }
    put(frame, line, Line::styled(cut_to(&said, left), look.muted));
    let place = line_end(line, &new);
    put(frame, place, Line::styled(new, look.secondary));
    app.drew(place, Spot::Do(Do::NewColumn));
}

/// A card: its title and how the note begins, and under them where it is and when it was
/// changed.
fn written(card: &Card, width: usize, look: &Look) -> Vec<Line<'static>> {
    let some = |text: &str, style: Style| {
        let mut lines = wrapped(&[(clean(text), style)], width);
        let more = lines.len() > LINES;
        lines.truncate(LINES);
        if more && let Some(last) = lines.last_mut() {
            let cut = cut_to(&last.to_string(), width.saturating_sub(1));
            let cut = cut.trim_end_matches(['…', ' ']);
            *last = Line::from(Span::styled(format!("{cut}…"), style));
        }
        lines
    };
    let mut lines = some(&card.title, look.strong);
    lines.extend(some(&card.begins, look.secondary));
    let left = width.saturating_sub(card.when.width() + 1);
    let folder = cut_to(&clean(&card.folder), left);
    let gap = width.saturating_sub(folder.width() + card.when.width());
    lines.push(Line::from(vec![
        Span::styled(folder, look.muted),
        Span::raw(" ".repeat(gap)),
        Span::styled(card.when.clone(), look.muted),
    ]));
    lines
}

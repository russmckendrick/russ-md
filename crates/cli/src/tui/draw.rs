//! Draws the state (the design document, section 7.24). It changes only how far things
//! are scrolled, which can be settled only when the size of the page is known.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};
use russmd_core::dates;
use russmd_core::library::INBOX_FOLDER;
use unicode_width::UnicodeWidthStr;

use super::app::{App, Column, Hit, Place, Row, Side, Spot};
use crate::look::Look;
use crate::notes::clean;
use crate::print::{COLUMN, counted, marked};
use crate::render::{Drawn, Goes};

/// How wide the sidebar is.
const SIDEBAR: u16 = 26;
/// How wide the window is before the sidebar is beside something else.
const ROOM_FOR_SIDEBAR: u16 = 72;
/// How wide what is left is before the list and the note are side by side.
const WIDE: u16 = 88;
/// The lines kept between the chosen row and the edge of the page.
const NEAR: usize = 2;

const KEYS: [(&str, &[(&str, &str)]); 5] = [
    (
        "Anywhere",
        &[
            ("← →, h l", "Another column"),
            ("tab, ⇧ tab", "The same, by way of a note’s links"),
            ("↑ ↓, j k", "Move"),
            ("g G, pg up, pg dn", "First, last, a page"),
            ("1 2 3 4", "Today, Todo, All notes, Links"),
            ("/", "Search"),
            ("s", "The next search kept in Russ.MD"),
            ("b, v", "Show or hide the sidebar, the list"),
            ("z", "The note alone, and back"),
            ("p", "Show the pictures, or their names"),
            ("m", "Give the mouse up, to select text"),
            ("q", "Quit"),
        ],
    ),
    (
        "Add",
        &[
            ("a", "An entry in today’s note"),
            ("t", "A todo for today"),
            ("n", "A note in the Inbox"),
            ("N", "A note from a template"),
            ("u", "A web page, saved in Links"),
            ("tab", "While typing, change which"),
        ],
    ),
    ("Sidebar", &[("space", "Open or close a folder or a tag")]),
    (
        "Todo",
        &[
            ("space", "Tick or clear"),
            ("d", "Change the day it is due"),
            ("c", "Show the completed ones"),
        ],
    ),
    (
        "A note",
        &[
            ("↩, esc", "Go to it and back"),
            ("tab, ⇧ tab", "The next link or box, and the last"),
            ("↩", "Follow the link"),
            ("space", "Tick the box, or read on"),
            ("d", "Change the day the todo is due"),
            ("L", "What links to it"),
            ("[ ]", "The daily note before and after"),
            ("e", "Edit in $EDITOR"),
            ("o", "Open in Russ.MD, or a link in the browser"),
        ],
    ),
];

/// Where each column is. One that is not there has no room, or is hidden.
struct Columns {
    sidebar: Option<Rect>,
    list: Option<Rect>,
    note: Option<Rect>,
}

impl Columns {
    fn of(app: &App, area: Rect) -> Columns {
        let whole = Rect {
            height: area.height - 2,
            ..area
        };
        // From `from` on, `width` wide.
        let part = |from: u16, width: u16| Rect {
            x: whole.x + from,
            width,
            ..whole
        };
        if area.width < ROOM_FOR_SIDEBAR {
            let only = |column| (app.column == column).then_some(whole);
            return Columns {
                sidebar: only(Column::Sidebar),
                list: only(Column::List),
                note: only(Column::Note),
            };
        }
        let has_sidebar = app.sidebar || app.column == Column::Sidebar;
        let sidebar = has_sidebar.then(|| part(0, SIDEBAR));
        let from = if has_sidebar { SIDEBAR + 1 } else { 0 };
        let rest = area.width - from;
        if rest < WIDE || !app.list {
            // With the keyboard in the sidebar it is what the place is for: a page to read
            // for today, and otherwise a list.
            let reads = match app.column {
                Column::Note => true,
                Column::List => false,
                Column::Sidebar => app.place == Place::Today,
            };
            let part = part(from, rest);
            return Columns {
                sidebar,
                list: (!reads).then_some(part),
                note: reads.then_some(part),
            };
        }
        // A todo is a sentence, and a note in the list has its title.
        let list = if app.place == Place::Todo {
            (rest * 9 / 20).clamp(40, 72)
        } else {
            (rest * 7 / 20).clamp(34, 52)
        };
        Columns {
            sidebar,
            list: Some(part(from, list)),
            note: Some(part(from + list + 1, rest - list - 1)),
        }
    }
}

pub fn draw(app: &mut App, frame: &mut Frame<'_>) {
    let area = frame.area();
    frame.buffer_mut().set_style(area, app.look.text);
    app.spots.clear();
    if area.height < 6 || area.width < 24 {
        frame.render_widget(Paragraph::new("Make this wider"), area);
        return;
    }
    let columns = Columns::of(app, area);
    let look = app.look.clone();
    rule(frame, row(area, 1), &look);
    rule(frame, row(area, usize::from(area.height) - 2), &look);
    let first = [columns.sidebar, columns.list, columns.note]
        .into_iter()
        .flatten()
        .min_by_key(|column| column.x);
    for column in [columns.sidebar, columns.list, columns.note]
        .into_iter()
        .flatten()
    {
        if Some(column) != first {
            edge(frame, area, column.x - 1, &look);
        }
    }
    for (area, column) in [
        (columns.sidebar, Column::Sidebar),
        (columns.list, Column::List),
        (columns.note, Column::Note),
    ] {
        if let Some(area) = area {
            app.drew(area, Spot::Column(column));
        }
    }
    if let Some(column) = columns.sidebar {
        sidebar(app, frame, column, &look);
    }
    if let Some(column) = columns.list {
        list(app, frame, column, &look);
    }
    if let Some(column) = columns.note {
        note(app, frame, column, &look);
    }
    foot(app, frame, area);
    if app.picker.is_some() {
        picker(app, frame, area);
    }
    if app.help {
        help(app, frame, area);
    }
}

/// The line between two columns, joined to the rules it meets.
fn edge(frame: &mut Frame<'_>, area: Rect, x: u16, look: &Look) {
    let last = usize::from(area.height) - 2;
    for at in 0..=last {
        let mark = match at {
            1 => "┼",
            at if at == last => "┴",
            _ => "│",
        };
        let cell = Rect {
            x,
            width: 1,
            ..row(area, at)
        };
        put(frame, cell, Line::styled(mark, look.rule));
    }
}

/// The line at the top of a column, inside its margins: what is in it, and something about
/// that at the right if there is room.
fn heading(frame: &mut Frame<'_>, column: Rect, name: Line<'_>, end: &str, look: &Look) {
    let line = inside(row(column, 0));
    let used = name.width();
    put(frame, line, name);
    if used + end.width() + 2 <= usize::from(line.width) {
        put(
            frame,
            line_end(line, end),
            Line::styled(end.to_owned(), look.muted),
        );
    }
}

/// `area` without a cell or two at either side.
fn inside(area: Rect) -> Rect {
    Rect {
        x: area.x + 2,
        width: area.width.saturating_sub(3),
        ..area
    }
}

/// The part of a column under its heading.
fn body(column: Rect) -> Rect {
    Rect {
        y: column.y + 2,
        height: column.height.saturating_sub(2),
        ..column
    }
}

/// Marks the row that is chosen. The column that has the keyboard has a bar at its edge.
fn choose(frame: &mut Frame<'_>, area: Rect, keyboard: bool, look: &Look) {
    frame.buffer_mut().set_style(area, look.chosen);
    if keyboard {
        let cell = Rect { width: 1, ..area };
        put(frame, cell, Line::styled("▌", look.strong));
        frame.buffer_mut().set_style(cell, look.chosen);
    }
}

fn put(frame: &mut Frame<'_>, area: Rect, line: Line<'_>) {
    frame.render_widget(Paragraph::new(line), area);
}

/// One line of an area, by its number from the top.
fn row(area: Rect, at: usize) -> Rect {
    let at = u16::try_from(at).unwrap_or(u16::MAX).min(area.height);
    Rect {
        y: area.y + at,
        height: u16::from(at < area.height),
        ..area
    }
}

fn say(frame: &mut Frame<'_>, area: Rect, text: &str, look: &Look) {
    put(
        frame,
        row(area, 0),
        Line::styled(text.to_owned(), look.muted),
    );
}

fn rule(frame: &mut Frame<'_>, area: Rect, look: &Look) {
    let line = "─".repeat(usize::from(area.width));
    put(frame, area, Line::styled(line, look.rule));
}

fn foot(app: &App, frame: &mut Frame<'_>, area: Rect) {
    let last = usize::from(area.height) - 1;
    let line = Rect {
        x: area.x + 2,
        width: area.width - 4,
        ..row(area, last)
    };
    rule(frame, row(area, last - 1), &app.look);
    let look = &app.look;
    if let Some((to, input)) = &app.typing {
        let label = format!("{}  ", to.label());
        let hint = "   ↩ save  tab change  esc close";
        let width = usize::from(line.width);
        // The keys are said while there is room to type beside them.
        let hint = if width > label.width() + hint.width() + 30 {
            hint
        } else {
            ""
        };
        let room = width.saturating_sub(label.width() + hint.width());
        let mut spans = vec![Span::styled(label, look.strong)];
        spans.extend(input.draw(room, look));
        put(frame, line, Line::from(spans));
        put(frame, line_end(line, hint), Line::styled(hint, look.muted));
        return;
    }
    if let Some(said) = &app.said {
        let style = if said.trouble {
            look.trouble
        } else {
            look.text
        };
        put(frame, line, Line::styled(clean(&said.text), style));
        return;
    }
    let keys: &[(&str, &str)] = if app.searching {
        &[("↩", "to the list"), ("↑ ↓", "choose"), ("esc", "clear")]
    } else if app.picker.is_some() {
        &[("↩", "choose"), ("↑ ↓", "move"), ("esc", "close")]
    } else {
        let on = match app.column {
            Column::Note => app.chosen_mark().map(|mark| &mark.goes),
            Column::Sidebar | Column::List => None,
        };
        match (app.column, &app.place) {
            (Column::Note, _) if matches!(on, Some(Goes::Box(_))) => &[
                ("space", "tick"),
                ("d", "day"),
                ("tab", "next"),
                ("esc", "back"),
                ("?", "keys"),
                ("q", "quit"),
            ],
            (Column::Note, _) if on.is_some() => &[
                ("↩", "follow"),
                ("tab", "next"),
                ("L", "links here"),
                ("esc", "back"),
                ("?", "keys"),
                ("q", "quit"),
            ],
            (Column::Sidebar, _) => &[
                ("→", "list"),
                ("space", "open"),
                ("/", "search"),
                ("a", "add"),
                ("t", "todo"),
                ("?", "keys"),
                ("q", "quit"),
            ],
            (Column::List, Place::Todo) => &[
                ("space", "tick"),
                ("d", "day"),
                ("t", "add"),
                ("↩", "read"),
                ("c", "completed"),
                ("?", "keys"),
                ("q", "quit"),
            ],
            (Column::List, Place::Links) => &[
                ("↩", "read"),
                ("o", "open in the browser"),
                ("u", "save one"),
                ("/", "search"),
                ("?", "keys"),
                ("q", "quit"),
            ],
            (Column::List, Place::LinksTo(_)) => {
                &[("↩", "read"), ("esc", "back"), ("?", "keys"), ("q", "quit")]
            }
            (Column::List, _) => &[
                ("↩", "read"),
                ("/", "search"),
                ("n", "new"),
                ("e", "edit"),
                ("o", "open in Russ.MD"),
                ("?", "keys"),
                ("q", "quit"),
            ],
            (Column::Note, Place::Today) if !app.is_visiting() => &[
                ("a", "add"),
                ("t", "todo"),
                ("[ ]", "days"),
                ("tab", "links"),
                ("e", "edit"),
                ("←", "back"),
                ("?", "keys"),
                ("q", "quit"),
            ],
            (Column::Note, _) => &[
                ("esc", "back"),
                ("space", "read on"),
                ("tab", "links"),
                ("e", "edit"),
                ("o", "open"),
                ("?", "keys"),
                ("q", "quit"),
            ],
        }
    };
    let mut spans = Vec::new();
    for (key, what) in keys {
        spans.push(Span::styled(*key, look.strong));
        spans.push(Span::styled(format!(" {what}   "), look.muted));
    }
    put(frame, line, Line::from(spans));
}

fn line_end(line: Rect, text: &str) -> Rect {
    let width = u16::try_from(text.width()).unwrap_or(0).min(line.width);
    Rect {
        x: line.x + line.width - width,
        width,
        ..line
    }
}

/// How wide a note's column is in `area`, clear of the mark at its edge that says how much
/// of the note is in view.
fn width_of(area: Rect) -> usize {
    usize::from(area.width).saturating_sub(2).min(COLUMN)
}

/// Draws the lines of a note from `scroll` on, and gives back how far down that can be.
fn page_of(
    frame: &mut Frame<'_>,
    area: Rect,
    lines: &[Drawn],
    scroll: usize,
    words: &[String],
    look: &Look,
) -> usize {
    let height = usize::from(area.height);
    let scroll = scroll.min(lines.len().saturating_sub(height));
    for (at, drawn) in lines.iter().skip(scroll).take(height).enumerate() {
        put(frame, row(area, at), with_found(&drawn.line, words, look));
    }
    // How much of a long note is above and below, at its edge.
    if height > 0 && lines.len() > height && area.width > 1 {
        let thumb = (height * height / lines.len()).max(1);
        let from = scroll * (height - thumb) / (lines.len() - height);
        for at in from..from + thumb {
            let cell = Rect {
                x: area.x + area.width - 1,
                width: 1,
                ..row(area, at)
            };
            put(frame, cell, Line::styled("▐", look.rule));
        }
    }
    scroll
}

/// The words a search looks for, as the page marks them.
fn sought(typed: &str) -> Vec<String> {
    typed
        .split(['"', ' '])
        .filter(|word| !word.is_empty() && !word.starts_with('#'))
        .map(str::to_ascii_lowercase)
        .collect()
}

/// A line with each of the words in it marked.
fn with_found(line: &Line<'static>, words: &[String], look: &Look) -> Line<'static> {
    if words.is_empty() {
        return line.clone();
    }
    // Lower case for the letters of ASCII alone, which leaves every position as it was.
    let text = line.to_string().to_ascii_lowercase();
    let ranges: Vec<_> = words
        .iter()
        .flat_map(|word| {
            text.match_indices(word.as_str())
                .map(|(at, found)| at..at + found.len())
        })
        .collect();
    if ranges.is_empty() {
        return line.clone();
    }
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut offset = 0;
    for span in &line.spans {
        for (at, character) in span.content.char_indices() {
            let place = offset + at;
            let style = if ranges.iter().any(|range| range.contains(&place)) {
                span.style.patch(look.found)
            } else {
                span.style
            };
            match spans.last_mut() {
                Some(last) if last.style == style => last.content.to_mut().push(character),
                _ => spans.push(Span::styled(character.to_string(), style)),
            }
        }
        offset += span.content.len();
    }
    Line::from(spans)
}

/// The last line that begins at or before `at` in the note.
fn line_at(lines: &[Drawn], at: usize) -> usize {
    lines
        .partition_point(|drawn| drawn.at <= at)
        .saturating_sub(1)
}

fn not_here(app: &App, rel: &std::path::Path) -> &'static str {
    match app.listed(rel) {
        Some(note) if note.cloud => {
            "This note has not been downloaded yet. Press o to open it in Russ.MD"
        }
        Some(_) => "This note could not be read",
        None => "Nothing is written here yet. Press a to add an entry, or t for a todo",
    }
}

fn sidebar(app: &mut App, frame: &mut Frame<'_>, column: Rect, look: &Look) {
    heading(
        frame,
        column,
        Line::styled("Russ.MD", look.strong),
        "",
        look,
    );
    let rows = app.side();
    let area = body(column);
    let height = usize::from(area.height);
    let on = |row: &Side| matches!(row, Side::Place { place, .. } if *place == app.place);
    let chosen = rows.iter().position(on);
    app.side_top = match chosen {
        Some(chosen) if !app.side_loose => kept_in_view(app.side_top, chosen, height, rows.len()),
        _ => app.side_top.min(rows.len().saturating_sub(height)),
    };
    for (at, listed) in rows.iter().enumerate().skip(app.side_top).take(height) {
        let place = row(area, at - app.side_top);
        match listed {
            Side::Gap => {}
            Side::Heading(name) => put(frame, inside(place), Line::styled(*name, look.muted)),
            Side::Place {
                place: to,
                name,
                depth,
                count,
                open,
                ..
            } => {
                // A folder that has none in it is level with one that has.
                let in_section = match to {
                    Place::Folder(folder) => folder != std::path::Path::new(INBOX_FOLDER),
                    Place::Search(_) | Place::Tag(_) => true,
                    Place::Today | Place::All | Place::Todo | Place::Links | Place::LinksTo(_) => {
                        false
                    }
                };
                let mark = match open {
                    Some(true) => "▾ ",
                    Some(false) => "▸ ",
                    None if in_section => "  ",
                    None => "",
                };
                let is_chosen = chosen == Some(at);
                let style = if is_chosen { look.strong } else { look.text };
                let name = clean(name);
                let line = inside(place);
                let end = count.map(|count| count.to_string()).unwrap_or_default();
                let room = usize::from(line.width).saturating_sub(end.width() + 1);
                let written = cut_to(&format!("{}{mark}{name}", "  ".repeat(*depth)), room);
                put(frame, line, Line::styled(written, style));
                put(frame, line_end(line, &end), Line::styled(end, look.muted));
                if is_chosen {
                    choose(frame, place, app.column == Column::Sidebar, look);
                }
                app.drew(place, Spot::Place(to.clone()));
                if open.is_some() {
                    let before = u16::try_from(depth * 2).unwrap_or(0).min(line.width);
                    let mark = Rect {
                        x: line.x + before,
                        width: 2.min(line.width - before),
                        ..line
                    };
                    app.drew(mark, Spot::Opens(to.clone()));
                }
            }
        }
    }
}

/// `text` in no more than `width` cells, with `…` for what is left out.
fn cut_to(text: &str, width: usize) -> String {
    if text.width() <= width {
        return text.to_owned();
    }
    let mut short = String::new();
    for character in text.chars() {
        if short.width() + character.to_string().width() + 1 > width {
            break;
        }
        short.push(character);
    }
    short + "…"
}

fn list(app: &mut App, frame: &mut Frame<'_>, column: Rect, look: &Look) {
    let area = body(column);
    app.list_height = usize::from(area.height);
    if app.place == Place::Todo {
        let (open, in_notes) = app.open_todos();
        let summary = match open {
            0 => String::new(),
            _ => format!("{open} to do, in {}", counted(in_notes, "note")),
        };
        let name = Line::styled("Todo", look.strong);
        heading(frame, column, name, &summary, look);
        if app.found.is_some() && app.rows.is_empty() {
            say(frame, inside(area), "Everything is done", look);
        } else {
            todo(app, frame, area, look);
        }
    } else {
        let what = match app.place {
            Place::Links => "link",
            _ => "note",
        };
        let mut count = counted(app.matched, what);
        if !app.instead.is_empty() {
            count = format!("{count} for {}", app.instead.join(", "));
        }
        let kept = matches!(app.place, Place::Search(_));
        let name = if app.searching {
            // The field, in the place of the name.
            let line = inside(row(column, 0));
            let room = usize::from(line.width).saturating_sub(count.width() + 4);
            let mut spans = vec![Span::styled("/ ", look.strong)];
            spans.extend(app.query.draw(room, look));
            Line::from(spans)
        } else if app.query.is_empty() || kept {
            Line::styled(clean(&app.place_name()), look.strong)
        } else {
            Line::styled(format!("/ {}", clean(&app.query.text())), look.strong)
        };
        heading(frame, column, name, &count, look);
        hits(app, frame, area, look);
    }
    if app.found.is_none() {
        say(frame, inside(area), "Reading your notes…", look);
    }
}

/// The note that is chosen, or the day.
fn note(app: &mut App, frame: &mut Frame<'_>, column: Rect, look: &Look) {
    let area = body(column);
    let page = Rect {
        x: area.x + 2,
        width: area.width.saturating_sub(2),
        ..area
    };
    app.note_height = usize::from(page.height);
    if app.found.is_none() {
        say(frame, page, "Reading your notes…", look);
        return;
    }
    let Some(shown) = &app.shown else {
        return;
    };
    let (rel, from, mut scroll) = (shown.rel.clone(), shown.from, shown.scroll);
    let (name, end) = about(app, &rel);
    let name = Line::styled(cut_to(&name, usize::from(page.width)), look.strong);
    heading(frame, column, name, &end, look);
    let mut words = sought(&app.query.text());
    // A file that led here is marked by its name, which is what is drawn of it.
    words.extend(
        shown
            .file
            .as_ref()
            .map(|name| clean(name).to_ascii_lowercase()),
    );
    let chosen = shown_mark(app);
    let mut spots = Vec::new();
    match app.drawn(&rel, width_of(page)) {
        Some(lines) => {
            if let Some(from) = from {
                scroll = line_at(lines, from).saturating_sub(usize::from(page.height) / 3);
            }
            scroll = page_of(frame, page, lines, scroll, &words, look);
            let mut barred = false;
            for (at, drawn) in lines
                .iter()
                .skip(scroll)
                .take(usize::from(page.height))
                .enumerate()
            {
                for mark in &drawn.marks {
                    let place = cells(row(page, at), &mark.cells);
                    if chosen == Some(mark.nth) {
                        // A box is chosen with what it is the box of.
                        let whole = match mark.goes {
                            Goes::Box(_) => {
                                cells(row(page, at), &(mark.cells.start..drawn.line.width()))
                            }
                            Goes::Wiki(_) | Goes::Address(_) => place,
                        };
                        frame.buffer_mut().set_style(whole, look.chosen);
                        if !barred {
                            let edge = Rect {
                                width: 1,
                                ..row(area, at)
                            };
                            put(frame, edge, Line::styled("▌", look.strong));
                            barred = true;
                        }
                    }
                    spots.push((place, Spot::Mark(mark.nth, mark.goes.clone())));
                }
            }
        }
        None => say(frame, page, not_here(app, &rel), look),
    }
    app.spots.extend(spots);
    if let Some(shown) = &mut app.shown {
        shown.scroll = scroll;
        shown.from = None;
    }
}

/// The link or the box that is chosen, while the keyboard is in the note.
fn shown_mark(app: &App) -> Option<usize> {
    let shown = app.shown.as_ref()?;
    shown.chosen.filter(|_| app.column == Column::Note)
}

/// Some cells of a line, as far as the line goes.
fn cells(line: Rect, cells: &std::ops::Range<usize>) -> Rect {
    let at = |cell: usize| u16::try_from(cell).unwrap_or(u16::MAX).min(line.width);
    Rect {
        x: line.x + at(cells.start),
        width: at(cells.end) - at(cells.start),
        ..line
    }
}

/// What a note goes by over its column, and when it was last changed or saved.
fn about(app: &App, rel: &std::path::Path) -> (String, String) {
    if app.place == Place::Today
        && let Some(day) = app.day_of(rel)
    {
        let near = dates::relative_day(day, app.today);
        return (dates::long_date(day), near);
    }
    let when = |when| dates::relative_label(when, app.today);
    if let Some(note) = app.listed(rel) {
        let changed = dates::local(note.modified).map(when);
        return (clean(&note.crumb()), changed.unwrap_or_default());
    }
    if let Some(saved) = app.saved(rel) {
        let host = saved.page.host();
        return (clean(&host), saved.when().map(when).unwrap_or_default());
    }
    (String::new(), String::new())
}

/// How far down a list has to begin for the chosen row to be in view.
fn kept_in_view(top: usize, chosen: usize, height: usize, rows: usize) -> usize {
    let near = NEAR.min(height.saturating_sub(1) / 2);
    let least = (chosen + near + 1).saturating_sub(height);
    let most = chosen.saturating_sub(near);
    top.clamp(least.min(most), most)
        .min(rows.saturating_sub(height))
}

fn todo(app: &mut App, frame: &mut Frame<'_>, list: Rect, look: &Look) {
    let height = usize::from(list.height);
    app.rows_top = if app.list_loose {
        app.rows_top.min(app.rows.len().saturating_sub(height))
    } else {
        kept_in_view(app.rows_top, app.row, height, app.rows.len())
    };
    let mut spots = Vec::new();
    for (at, listed) in app.rows.iter().skip(app.rows_top).take(height).enumerate() {
        let place = row(list, at);
        let line = match listed {
            Row::Gap => continue,
            Row::Note { title, place, .. } => Line::from(vec![
                Span::styled(clean(title), look.strong),
                Span::styled(format!("  {place}"), look.muted),
            ]),
            Row::Item { item, .. } => crate::print::item(item, app.today, look),
        };
        put(frame, inside(place), line);
        if matches!(listed, Row::Item { .. }) {
            let nth = app.rows_top + at;
            if nth == app.row {
                choose(frame, place, app.column == Column::List, look);
            }
            spots.push((place, Spot::Row(nth)));
            spots.push((cells(inside(place), &(0..2)), Spot::RowBox(nth)));
        }
    }
    app.spots.extend(spots);
}

fn hits(app: &mut App, frame: &mut Frame<'_>, area: Rect, look: &Look) {
    let height = usize::from(area.height);
    let last = first_that_fits(&app.hits, height);
    app.hits_top = if app.list_loose {
        app.hits_top.min(last)
    } else {
        hit_in_view(app.hits_top, app.hit, height, &app.hits).min(last)
    };
    let mut spots = Vec::new();
    if app.hits.is_empty() && app.found.is_some() {
        let none = match (app.query.is_empty(), &app.place) {
            (false, Place::Links) => "No link holds that",
            (false, _) => "No note holds that",
            (true, Place::Links) => "No links are saved yet",
            (true, Place::All) => "There are no notes yet. Press n to make one",
            (true, _) => "There is nothing here yet",
        };
        say(frame, inside(area), none, look);
        return;
    }
    let mut from = 0;
    for (nth, hit) in app.hits.iter().enumerate().skip(app.hits_top) {
        // One that is cut off at the foot is left out, unless it is all there is.
        if from >= height || (from > 0 && from + hit.height() > height) {
            break;
        }
        let title = row(area, from);
        let heading = marked(&hit.title, &hit.title_ranges, look.strong, look);
        put(frame, inside(title), Line::from(heading));
        let under = inside(row(area, from + 1));
        match (&hit.file, &hit.line) {
            (Some(file), _) => {
                let page = file.page.map(|page| format!("page {page}"));
                let page = page.unwrap_or_default();
                let room = usize::from(under.width).saturating_sub(page.width() + 1);
                let name = cut_to(&clean(&file.name), room);
                put(frame, under, Line::styled(name, look.muted));
                put(
                    frame,
                    line_end(under, &page),
                    Line::styled(page.as_str(), look.muted),
                );
                let mut spans = vec![Span::raw("  ")];
                spans.extend(marked(&file.text, &file.ranges, look.muted, look));
                put(frame, inside(row(area, from + 2)), Line::from(spans));
            }
            (None, Some(line)) => {
                let spans = marked(&line.text, &line.ranges, look.muted, look);
                put(frame, under, Line::from(spans));
            }
            (None, None) => put(frame, under, Line::styled(clean(&hit.under), look.muted)),
        }
        let rows = (from..from + hit.height()).map(|at| row(area, at));
        let mut whole = Rect { height: 0, ..title };
        for line in rows {
            if nth == app.hit {
                choose(frame, line, app.column == Column::List, look);
            }
            whole.height += line.height;
        }
        spots.push((whole, Spot::Hit(nth)));
        from += hit.height();
    }
    app.spots.extend(spots);
}

/// The first of the results at the end of the list that all fit in `height` rows, which is
/// as far down as the list goes.
fn first_that_fits(hits: &[Hit], height: usize) -> usize {
    let mut room = height;
    let fit = hits.iter().rev().take_while(|hit| {
        let fits = hit.height() <= room;
        room = room.saturating_sub(hit.height());
        fits
    });
    (hits.len() - fit.count()).min(hits.len().saturating_sub(1))
}

/// How far down the results have to begin for the chosen one to be in view, with a few on
/// either side of it. They are not all of one height, which is what [`kept_in_view`] is for.
fn hit_in_view(top: usize, chosen: usize, height: usize, hits: &[Hit]) -> usize {
    const TALLEST: usize = 3;
    let near = NEAR.min((height / TALLEST).saturating_sub(1) / 2);
    let to = (chosen + near + 1).min(hits.len());
    let least = first_that_fits(&hits[..to], height);
    let most = chosen.saturating_sub(near);
    top.clamp(least.min(most), most)
}

/// The box that offers a few things: what is typed, over what fits it.
fn picker(app: &mut App, frame: &mut Frame<'_>, area: Rect) {
    const WIDTH: u16 = 46;
    const MOST: usize = 12;
    let look = app.look.clone();
    let Some(picker) = &mut app.picker else {
        return;
    };
    let width = WIDTH.min(area.width);
    let room = usize::from(area.height).saturating_sub(4).max(1);
    // As tall as it is with nothing typed, or the box would jump about under the typing.
    let fits = picker.all.clamp(1, MOST).min(room);
    let height = u16::try_from(fits + 3)
        .unwrap_or(area.height)
        .min(area.height);
    let over = Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    };
    frame.render_widget(Clear, over);
    let block = ratatui::widgets::Block::bordered()
        .border_style(look.rule)
        .style(look.text)
        .title(Line::styled(
            format!(" {} ", cut_to(&picker.title, usize::from(width) - 6)),
            look.strong,
        ));
    let page = block.inner(over);
    frame.render_widget(block, over);
    let mut spots = vec![(over, Spot::Over)];
    let field = inside(row(page, 0));
    let mut spans = picker.input.draw(usize::from(field.width), &look);
    if picker.input.is_empty() {
        spans.push(Span::styled(format!(" {}", picker.hint()), look.muted));
    }
    put(frame, field, Line::from(spans));
    let offers = Rect {
        y: page.y + 1,
        height: page.height.saturating_sub(1),
        ..page
    };
    let fits = usize::from(offers.height);
    picker.top = kept_in_view(picker.top, picker.at, fits, picker.offers.len());
    if picker.offers.is_empty() {
        say(frame, inside(offers), picker.none(), &look);
    }
    let listed = picker.offers.iter().enumerate();
    for (nth, offer) in listed.skip(picker.top).take(fits) {
        let place = row(offers, nth - picker.top);
        let line = inside(place);
        let room = usize::from(line.width).saturating_sub(offer.about.width() + 1);
        put(frame, line, Line::raw(cut_to(&clean(&offer.name), room)));
        put(
            frame,
            line_end(line, &offer.about),
            Line::styled(offer.about.clone(), look.muted),
        );
        if nth == picker.at {
            choose(frame, place, true, &look);
        }
        spots.push((place, Spot::Offer(nth)));
    }
    app.spots.extend(spots);
}

fn help(app: &mut App, frame: &mut Frame<'_>, area: Rect) {
    let look = &app.look.clone();
    let mut lines = Vec::new();
    for (group, keys) in KEYS {
        if !lines.is_empty() {
            lines.push(Line::default());
        }
        lines.push(Line::styled(group, look.strong));
        for (key, what) in keys {
            lines.push(Line::from(vec![
                Span::styled(format!("  {key:<22}"), Style::new()),
                Span::styled(*what, look.muted),
            ]));
        }
    }
    let wide = lines.iter().map(Line::width).max().unwrap_or(0) + 4;
    let width = u16::try_from(wide).unwrap_or(area.width).min(area.width);
    let height = u16::try_from(lines.len() + 2)
        .unwrap_or(area.height)
        .min(area.height);
    let over = Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    };
    frame.render_widget(Clear, over);
    let block = ratatui::widgets::Block::bordered()
        .border_style(look.rule)
        .style(look.text)
        .padding(ratatui::widgets::Padding::horizontal(1));
    let hidden = (lines.len() + 2).saturating_sub(usize::from(height));
    app.help_top = app.help_top.min(hidden);
    let block = if hidden > 0 {
        block.title_bottom(Line::styled(" ↑ ↓ for the rest ", look.muted).right_aligned())
    } else {
        block
    };
    let lines = lines.split_off(app.help_top);
    frame.render_widget(Paragraph::new(lines).block(block), over);
}

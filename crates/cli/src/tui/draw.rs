//! Draws the state (the design document, section 7.24). It changes only how far things
//! are scrolled, which can be settled only when the size of the page is known.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};
use russmd_core::dates;
use unicode_width::UnicodeWidthStr;

use super::app::{App, Page, Row};
use crate::look::Look;
use crate::notes::clean;
use crate::print::{COLUMN, counted, marked};
use crate::render::Drawn;

/// The space at either side of the page.
const MARGIN: u16 = 2;
/// How wide the window is before the note is shown beside the list of notes.
const WIDE: u16 = 90;
/// The lines kept between the chosen row and the edge of the page.
const NEAR: usize = 2;

const KEYS: [(&str, &[(&str, &str)]); 5] = [
    (
        "Anywhere",
        &[
            ("1 2 3, tab", "Today, Todo and Notes"),
            ("↑ ↓, j k", "Move"),
            ("space, pg up, pg dn", "Turn a page of a note"),
            ("g G", "First and last"),
            ("q", "Quit"),
        ],
    ),
    (
        "Add",
        &[
            ("a", "An entry in today’s note"),
            ("t", "A todo for today"),
            ("n", "A note in the Inbox"),
            ("tab", "While typing, change which"),
        ],
    ),
    ("Today", &[("← →", "The daily note before and after")]),
    (
        "Todo",
        &[
            ("space", "Tick or clear"),
            ("↩", "Read the note it is in"),
            ("c", "Show the completed ones"),
        ],
    ),
    (
        "A note",
        &[
            ("/", "Search every note"),
            ("s", "The next search kept in Russ.MD"),
            ("↩, esc", "Open and close"),
            ("e", "Edit in $EDITOR"),
            ("o", "Open in Russ.MD"),
        ],
    ),
];

pub fn draw(app: &mut App, frame: &mut Frame<'_>) {
    let area = frame.area();
    frame.buffer_mut().set_style(area, app.look.text);
    if area.height < 5 || area.width < 24 {
        frame.render_widget(Paragraph::new("Make this wider"), area);
        return;
    }
    let body = Rect {
        x: area.x + MARGIN,
        y: area.y + 3,
        width: area.width - 2 * MARGIN,
        height: area.height - 5,
    };
    top(app, frame, area);
    app.height = usize::from(body.height);
    if app.found.is_none() {
        say(frame, body, "Reading your notes…", &app.look);
    } else if app.reader.is_some() {
        reader(app, frame, body);
    } else {
        match app.page {
            Page::Today => today(app, frame, body),
            Page::Todo => todo(app, frame, body),
            Page::Notes => notes(app, frame, body),
        }
    }
    foot(app, frame, area);
    if app.help {
        help(app, frame, area);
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

fn top(app: &App, frame: &mut Frame<'_>, area: Rect) {
    let line = Rect {
        x: area.x + MARGIN,
        width: area.width - 2 * MARGIN,
        ..row(area, 0)
    };
    let mut names = Vec::new();
    for page in Page::ALL {
        let on = page == app.page;
        names.push(Span::styled(
            page.name(),
            if on { app.look.strong } else { app.look.muted },
        ));
        let count = match page {
            Page::Todo => app.open_todos().0,
            _ => 0,
        };
        if count > 0 {
            names.push(Span::styled(format!(" {count}"), app.look.muted));
        }
        names.push(Span::raw("   "));
    }
    let names = Line::from(names);
    let used = names.width();
    put(frame, line, names);
    let date = dates::long_date(app.today);
    if used + date.width() <= usize::from(line.width) {
        put(
            frame,
            line,
            Line::styled(date, app.look.muted).right_aligned(),
        );
    }
    rule(frame, row(area, 1), &app.look);
}

fn rule(frame: &mut Frame<'_>, area: Rect, look: &Look) {
    let line = "─".repeat(usize::from(area.width));
    put(frame, area, Line::styled(line, look.rule));
}

fn foot(app: &App, frame: &mut Frame<'_>, area: Rect) {
    let last = usize::from(area.height) - 1;
    let line = Rect {
        x: area.x + MARGIN,
        width: area.width - 2 * MARGIN,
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
    } else if app.reader.is_some() {
        &[
            ("esc", "back"),
            ("e", "edit"),
            ("o", "open in Russ.MD"),
            ("?", "keys"),
        ]
    } else {
        match app.page {
            Page::Today => &[
                ("a", "add"),
                ("t", "todo"),
                ("← →", "days"),
                ("e", "edit"),
                ("/", "search"),
                ("?", "keys"),
                ("q", "quit"),
            ],
            Page::Todo => &[
                ("space", "tick"),
                ("t", "add"),
                ("↩", "read"),
                ("c", "completed"),
                ("?", "keys"),
                ("q", "quit"),
            ],
            Page::Notes => &[
                ("/", "search"),
                ("s", "kept"),
                ("↩", "read"),
                ("n", "new"),
                ("e", "edit"),
                ("o", "open in Russ.MD"),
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
fn column(area: Rect) -> usize {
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

fn today(app: &mut App, frame: &mut Frame<'_>, area: Rect) {
    let rel = app.day_rel();
    let look = app.look.clone();
    let scroll = app.day_scroll;
    let width = column(area);
    match app.drawn(&rel, width) {
        Some(lines) => app.day_scroll = page_of(frame, area, lines, scroll, &[], &look),
        None => say(frame, area, not_here(app, &rel), &look),
    }
}

fn reader(app: &mut App, frame: &mut Frame<'_>, area: Rect) {
    let Some(reader) = &app.reader else {
        return;
    };
    let (rel, from, mut scroll) = (reader.rel.clone(), reader.from, reader.scroll);
    let look = app.look.clone();
    let place = app.listed(&rel).map(|note| clean(&note.crumb()));
    put(
        frame,
        row(area, 0),
        Line::styled(place.unwrap_or_default(), look.muted),
    );
    let page = Rect {
        y: area.y + 2,
        height: area.height.saturating_sub(2),
        ..area
    };
    let words = if app.page == Page::Notes {
        sought(&app.query.text())
    } else {
        Vec::new()
    };
    match app.drawn(&rel, column(page)) {
        Some(lines) => {
            if let Some(from) = from {
                scroll = line_at(lines, from).saturating_sub(usize::from(page.height) / 3);
            }
            scroll = page_of(frame, page, lines, scroll, &words, &look);
        }
        None => say(frame, page, not_here(app, &rel), &look),
    }
    app.height = usize::from(page.height);
    if let Some(reader) = &mut app.reader {
        reader.scroll = scroll;
        reader.from = None;
    }
}

/// How far down a list has to begin for the chosen row to be in view.
fn kept_in_view(top: usize, chosen: usize, height: usize, rows: usize) -> usize {
    let near = NEAR.min(height.saturating_sub(1) / 2);
    let least = (chosen + near + 1).saturating_sub(height);
    let most = chosen.saturating_sub(near);
    top.clamp(least.min(most), most)
        .min(rows.saturating_sub(height))
}

fn todo(app: &mut App, frame: &mut Frame<'_>, area: Rect) {
    let look = app.look.clone();
    let (open, in_notes) = app.open_todos();
    let summary = if open == 0 {
        "Everything is done".to_owned()
    } else {
        format!("{open} to do, in {}", counted(in_notes, "note"))
    };
    say(frame, area, &summary, &look);
    let list = Rect {
        y: area.y + 2,
        height: area.height.saturating_sub(2),
        ..area
    };
    let height = usize::from(list.height);
    app.height = height;
    app.rows_top = kept_in_view(app.rows_top, app.row, height, app.rows.len());
    for (at, listed) in app.rows.iter().skip(app.rows_top).take(height).enumerate() {
        let place = row(list, at);
        let line = match listed {
            Row::Gap => continue,
            Row::Note { title, place, .. } => Line::from(vec![
                Span::styled(clean(title), look.strong),
                Span::styled(format!("  {place}"), look.muted),
            ]),
            Row::Item { item, .. } => {
                let mut line = crate::print::item(item, app.today, &look);
                line.spans.insert(0, Span::raw("  "));
                line
            }
        };
        put(frame, place, line);
        if app.rows_top + at == app.row && matches!(listed, Row::Item { .. }) {
            frame.buffer_mut().set_style(place, look.chosen);
        }
    }
}

fn notes(app: &mut App, frame: &mut Frame<'_>, area: Rect) {
    let look = app.look.clone();
    let beside = area.width >= WIDE;
    let list = Rect {
        width: if beside {
            (area.width * 2 / 5).min(52)
        } else {
            area.width
        },
        ..area
    };

    // The search field, with how many were found at its end.
    let mut count = counted(app.matched, "note");
    if !app.instead.is_empty() {
        count = format!("{count} for {}", app.instead.join(", "));
    }
    let field = row(list, 0);
    let mut spans = vec![Span::styled(
        "/ ",
        if app.searching {
            look.strong
        } else {
            look.muted
        },
    )];
    let room = usize::from(field.width).saturating_sub(count.width() + 4);
    if app.searching {
        spans.extend(app.query.draw(room, &look));
    } else if app.query.is_empty() {
        spans.push(Span::styled("Search", look.muted));
    } else {
        // A kept search goes by its name.
        let name = app.kept_search().and_then(|at| app.searches.get(at));
        let shown = name.map_or_else(|| app.query.text(), |search| search.name.clone());
        spans.push(Span::raw(clean(&shown)));
    }
    put(frame, field, Line::from(spans));
    put(
        frame,
        line_end(field, &count),
        Line::styled(count, look.muted),
    );

    let rows = Rect {
        y: list.y + 2,
        height: list.height.saturating_sub(2),
        ..list
    };
    let fits = usize::from(rows.height / 2).max(1);
    app.height = usize::from(rows.height);
    app.hits_top = kept_in_view(app.hits_top, app.hit, fits, app.hits.len());
    if app.hits.is_empty() {
        let none = if app.query.is_empty() {
            "There are no notes yet. Press n to make one"
        } else {
            "No note holds that"
        };
        say(frame, rows, none, &look);
        return;
    }
    for (at, hit) in app.hits.iter().skip(app.hits_top).take(fits).enumerate() {
        let title = row(rows, at * 2);
        let under = row(rows, at * 2 + 1);
        put(
            frame,
            title,
            Line::from(marked(&hit.title, &hit.title_ranges, look.strong, &look)),
        );
        let spans = match &hit.line {
            Some(line) => marked(&line.text, &line.ranges, look.muted, &look),
            None => {
                let place = hit.rel.parent().map(crate::notes::shown);
                let place = place.filter(|place| !place.is_empty());
                let snippet = clean(&hit.snippet);
                let text = match (place, snippet.is_empty()) {
                    (Some(place), false) => format!("{place} · {snippet}"),
                    (Some(place), true) => place,
                    (None, _) => snippet,
                };
                vec![Span::styled(text, look.muted)]
            }
        };
        put(frame, under, Line::from(spans));
        if app.hits_top + at == app.hit {
            frame.buffer_mut().set_style(title, look.chosen);
            frame.buffer_mut().set_style(under, look.chosen);
        }
    }
    if beside {
        note_beside(app, frame, area, list.width, &look);
    }
}

/// The chosen note, in what is left of the page beside the list.
fn note_beside(app: &mut App, frame: &mut Frame<'_>, area: Rect, taken: u16, look: &Look) {
    for at in 0..usize::from(area.height) {
        let cell = Rect {
            x: area.x + taken + 1,
            width: 1,
            ..row(area, at)
        };
        put(frame, cell, Line::styled("│", look.rule));
    }
    let page = Rect {
        x: area.x + taken + 4,
        width: area.width - taken - 4,
        ..area
    };
    let Some(hit) = app.hits.get(app.hit) else {
        return;
    };
    let rel = hit.rel.clone();
    let from = hit.line.as_ref().map(|line| line.at.start);
    let words = sought(&app.query.text());
    match app.drawn(&rel, column(page)) {
        Some(lines) => {
            let scroll = from.map_or(0, |from| {
                line_at(lines, from).saturating_sub(usize::from(page.height) / 3)
            });
            page_of(frame, page, lines, scroll, &words, look);
        }
        None => say(frame, page, not_here(app, &rel), look),
    }
}

fn help(app: &App, frame: &mut Frame<'_>, area: Rect) {
    let look = &app.look;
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
    frame.render_widget(Paragraph::new(lines).block(block), over);
}

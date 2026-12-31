//! Note info, over the bottom right corner of the note (the design document, sections 7.21
//! and 7.24): its map alone, or the whole of it with its four tabs.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use russmd_core::dates;
use russmd_core::explore::Linked;
use russmd_core::history::By;
use russmd_core::lang;
use russmd_core::layout::InfoTab;
use russmd_core::overview::{COLUMNS, Ink, Overview};
use russmd_core::past::{self, Change};
use russmd_core::timeline::{self, What};
use unicode_width::UnicodeWidthStr;

use super::past::{buttons, figures, version};
use super::{Keys, choose, cut_to, flat, inside, kept_in_view, line_end, put, row, wrapped};
use crate::look::Look;
use crate::notes::clean;
use crate::tui::app::{App, Column, Do, Info, MapPlace, Spot, is_told, no_links};

/// How wide the panel is, and how tall at the most.
const WIDTH: u16 = 48;
const HEIGHT: u16 = 20;
/// The map: its cells across, and how tall it is alone.
const MAP: u16 = 12;
const MAP_ALONE: u16 = 12;
/// How many cells there are between a note and the ends of its links, on either side.
const REACH: usize = 4;

/// Draws the panel over the note in `column`, if it is on show.
pub(super) fn info(app: &mut App, frame: &mut Frame<'_>, column: Rect, look: &Look) {
    // What it says of the note is not of the comparison, and would be over some of that.
    if !app.info_is_there() || app.comparing() {
        return;
    }
    if app.info_is_whole() {
        whole(app, frame, column, look);
    } else {
        resting(app, frame, column, look);
    }
}

/// The keys of the panel or of the comparison, while one of them has the keyboard.
pub(super) fn keys_of(app: &App) -> Option<Keys> {
    let tab = app.info.as_ref().map(|info| info.tab);
    if app.info_has_keys() {
        return Some(match tab? {
            _ if app.version_in_panel() => {
                const {
                    &[
                        ("↩", lang::terminal::the_whole_note()),
                        ("← →", lang::terminal::this_change_since_then()),
                        ("↑ ↓", lang::terminal::another_change()),
                        ("r", lang::terminal::restore()),
                        ("c", lang::terminal::copy()),
                        ("esc", lang::terminal::back()),
                    ]
                }
            }
            InfoTab::Contents => {
                const {
                    &[
                        ("↑ ↓", lang::terminal::another_section()),
                        ("← →", lang::terminal::another_tab()),
                        ("tab", lang::terminal::to_the_note()),
                        ("esc", lang::terminal::close()),
                    ]
                }
            }
            InfoTab::Stats => {
                const {
                    &[
                        ("← →", lang::terminal::another_tab()),
                        ("tab", lang::terminal::to_the_note()),
                        ("esc", lang::terminal::close()),
                    ]
                }
            }
            InfoTab::Links | InfoTab::History => {
                const {
                    &[
                        ("↑ ↓", lang::terminal::choose()),
                        ("↩", lang::terminal::open()),
                        ("← →", lang::terminal::another_tab()),
                        ("tab", lang::terminal::to_the_note()),
                        ("esc", lang::terminal::close()),
                    ]
                }
            }
        });
    }
    if !app.comparing() || app.column != Column::Note {
        return None;
    }
    Some(if app.past.copy().is_some() {
        const {
            &[
                ("↑ ↓", lang::terminal::move_it()),
                ("n", lang::terminal::keep_this_note()),
                ("m", lang::terminal::use_my_version()),
                ("c", lang::terminal::copy()),
                ("esc", lang::terminal::back_to_the_note()),
            ]
        }
    } else {
        const {
            &[
                ("space", lang::terminal::read_on()),
                ("← →", lang::terminal::this_change_since_then()),
                ("↑ ↓", lang::terminal::another_change()),
                ("r", lang::terminal::restore()),
                ("c", lang::terminal::copy()),
                ("esc", lang::terminal::back_to_the_note()),
            ]
        }
    })
}

/// `width` by `height` at the bottom right of the note's column, clear of its edge.
fn corner(column: Rect, width: u16, height: u16) -> Rect {
    // The line at the top of the column, and the rule under it, are never covered.
    let height = height.min(column.height.saturating_sub(3));
    let width = width.min(column.width.saturating_sub(1));
    Rect {
        x: column.right().saturating_sub(width + 2).max(column.x),
        y: column.bottom().saturating_sub(height + 1),
        width,
        height,
    }
}

/// The map alone, as tall as the note needs.
fn resting(app: &mut App, frame: &mut Frame<'_>, column: Rect, look: &Look) {
    let rows = app.facts().map_or(0, |facts| facts.overview.rows.len());
    let tall = u16::try_from(rows.div_ceil(4)).unwrap_or(MAP_ALONE);
    let over = corner(column, MAP + 2, tall.clamp(2, MAP_ALONE) + 2);
    let page = flat(frame, over, look, |block| block);
    app.drew(over, Spot::Map);
    map(app, frame, page, look);
}

fn whole(app: &mut App, frame: &mut Frame<'_>, column: Rect, look: &Look) {
    let over = corner(column, WIDTH, HEIGHT);
    let page = flat(frame, over, look, |block| block);
    app.drew(over, Spot::Info);
    if app.version_in_panel() {
        return version(app, frame, page, look);
    }
    let Some(tab) = app.info.as_ref().map(|info| info.tab) else {
        return;
    };
    tabs(app, frame, row(page, 0), tab, look);
    super::rule(frame, row(page, 1), look);
    let page = Rect {
        y: page.y + 2.min(page.height),
        height: page.height.saturating_sub(2),
        ..page
    };
    match tab {
        InfoTab::Contents => contents(app, frame, page, look),
        InfoTab::Stats => stats(app, frame, page, look),
        InfoTab::Links => links(app, frame, page, look),
        InfoTab::History => history(app, frame, page, look),
    }
}

/// The four tabs, and what puts the panel away.
fn tabs(app: &mut App, frame: &mut Frame<'_>, line: Rect, on: InfoTab, look: &Look) {
    let all = InfoTab::ALL.map(|tab| (tab.label(), Do::InfoTab(tab), tab == on));
    let line = Rect {
        x: line.x + 1,
        width: line.width.saturating_sub(2),
        ..line
    };
    buttons(app, frame, line, &all, look);
    let cross = line_end(line, "✕");
    put(frame, cross, Line::styled("✕", look.muted));
    app.drew(cross, Spot::Do(Do::NoteInfo));
}

/// Says why there is nothing to see.
fn nothing(frame: &mut Frame<'_>, page: Rect, said: &str, look: &Look) {
    let lines = wrapped(
        &[(said.to_owned(), look.muted)],
        usize::from(page.width).saturating_sub(4),
    );
    let from = usize::from(page.height).saturating_sub(lines.len()) / 2;
    for (at, line) in lines.into_iter().enumerate() {
        put(frame, row(page, from + at), line.centered());
    }
}

// ----- Contents ---------------------------------------------------------------------------

fn contents(app: &mut App, frame: &mut Frame<'_>, page: Rect, look: &Look) {
    let beside = Rect {
        x: page.right().saturating_sub(MAP + 1),
        width: MAP,
        ..page
    };
    map(app, frame, beside, look);
    let list = Rect {
        width: page.width.saturating_sub(MAP + 2),
        ..page
    };
    let section = app.section();
    let headings = app
        .facts()
        .map(|facts| facts.overview.headings.clone())
        .unwrap_or_default();
    if headings.is_empty() {
        return nothing(frame, list, lang::notes::no_headings_in_this_note(), look);
    }
    let (count, height) = (headings.len(), usize::from(list.height));
    let mut top = app.info.as_ref().map_or(0, |info| info.top);
    if let Some(section) = section {
        top = kept_in_view(top, section, height, count);
    }
    let shallowest = headings.iter().map(|heading| heading.level).min();
    let shallowest = shallowest.unwrap_or(1);
    for (at, heading) in headings.iter().enumerate().skip(top).take(height) {
        let line = row(list, at - top);
        let on = section == Some(at);
        let edge = if on {
            Span::styled("▌", look.accent)
        } else {
            Span::styled("│", look.rule)
        };
        let depth = usize::from(heading.level - shallowest).min(4);
        let name = if heading.text.is_empty() {
            lang::notes::untitled().to_owned()
        } else {
            clean(&heading.text)
        };
        let set_in = 1 + depth * 2;
        let room = usize::from(line.width).saturating_sub(set_in + 2);
        let style = match (on, depth) {
            (true, _) => look.strong,
            (false, 0) => look.text,
            _ => look.secondary,
        };
        let spans = vec![
            edge,
            Span::raw(" ".repeat(set_in)),
            Span::styled(cut_to(&name, room), style),
        ];
        let line = Rect {
            x: line.x + 1,
            width: line.width.saturating_sub(1),
            ..line
        };
        put(frame, line, Line::from(spans));
        app.drew(line, Spot::InfoRow(at));
    }
    if let Some(info) = &mut app.info {
        info.top = top;
    }
}

// ----- The map ----------------------------------------------------------------------------

/// The note as rows of dots, four to a cell and a mark for each word, with a wash over the
/// part of it that is on show.
fn map(app: &mut App, frame: &mut Frame<'_>, page: Rect, look: &Look) {
    if let Some(info) = &mut app.info {
        info.map = page;
    }
    let Some((place, facts)) = app.map_place().zip(app.facts()) else {
        return;
    };
    for (at, cells) in dots(&facts.overview, place, page).into_iter().enumerate() {
        let line = row(page, at);
        let spans = cells.into_iter().map(|cell| match cell {
            Some((mark, ink)) => Span::styled(mark.to_string(), of_ink(ink, look)),
            None => Span::raw(" "),
        });
        put(frame, line, Line::from_iter(spans));
        let row = place.first + at as f32 * place.per_cell;
        if row + place.per_cell > place.from && row < place.last {
            frame.buffer_mut().set_style(line, look.also_found);
        }
    }
    app.drew(page, Spot::Map);
}

/// How the dots of a kind of text are drawn.
fn of_ink(ink: Ink, look: &Look) -> Style {
    use russmd_core::markdown::colour::Colour;
    match ink {
        Ink::Heading => look.text,
        Ink::Text | Ink::Open => look.secondary,
        Ink::Quiet | Ink::Code | Ink::Picture => look.muted,
        Ink::Link | Ink::Done => look.accent,
        Ink::Keyword => look.code_colour(Colour::Keyword),
        Ink::Function => look.code_colour(Colour::Function),
        Ink::Type => look.code_colour(Colour::Type),
        Ink::String => look.code_colour(Colour::String),
    }
}

/// Which of the kinds in a cell gives it its colour: the one that is most worth seeing.
fn weight(ink: Ink) -> u8 {
    match ink {
        Ink::Heading => 5,
        Ink::Link | Ink::Done => 4,
        Ink::Keyword | Ink::Function | Ink::Type | Ink::String => 3,
        Ink::Text | Ink::Open => 2,
        Ink::Code => 1,
        Ink::Quiet | Ink::Picture => 0,
    }
}

type Dots = Vec<Vec<Option<(char, Ink)>>>;

/// The cells of the map: a braille letter for each that has something in it.
fn dots(overview: &Overview, place: MapPlace, page: Rect) -> Dots {
    /// The dots of a braille letter, by the row and the column.
    const BITS: [[u32; 2]; 4] = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];
    let (width, height) = (usize::from(page.width), usize::from(page.height));
    let across = width * 2;
    let mut cells = vec![vec![(0u32, None::<Ink>); width]; height];
    let first = place.first as usize;
    for (down, line) in overview
        .rows
        .iter()
        .skip(first)
        .take(height * 4)
        .enumerate()
    {
        for run in &line.runs {
            // A word is a dot or more, with a gap after it where there is room for one.
            let from = usize::from(run.start) * across / COLUMNS;
            let to = (usize::from(run.start) + usize::from(run.len)) * across / COLUMNS;
            for dot in from..to.max(from + 1).min(across) {
                let (bits, ink) = &mut cells[down / 4][dot / 2];
                *bits |= BITS[down % 4][dot % 2];
                if ink.is_none_or(|ink| weight(run.ink) > weight(ink)) {
                    *ink = Some(run.ink);
                }
            }
        }
    }
    let letter = |(bits, ink): (u32, Option<Ink>)| Some((char::from_u32(0x2800 + bits)?, ink?));
    cells
        .into_iter()
        .map(|line| line.into_iter().map(letter).collect())
        .collect()
}

// ----- Stats ------------------------------------------------------------------------------

fn stats(app: &App, frame: &mut Frame<'_>, page: Rect, look: &Look) {
    let Some(facts) = app.facts() else {
        return;
    };
    let figures = facts.overview.figures;
    let sections = facts.overview.headings.len();
    let page = inside(page);
    let said = |number: usize, of: &str| {
        Line::from(vec![
            Span::styled(lang::grouped(number), look.strong),
            Span::styled(format!(" {of}"), look.secondary),
        ])
    };
    let half = page.width / 2;
    let halves = |at: usize| {
        let line = row(page, at);
        let right = Rect {
            x: line.x + half,
            width: line.width - half,
            ..line
        };
        [
            Rect {
                width: half,
                ..line
            },
            right,
        ]
    };
    put(
        frame,
        row(page, 1),
        said(figures.words, &lang::notes::words(figures.words)),
    );
    let pairs = [
        [
            (
                figures.minutes,
                lang::notes::minutes_to_read(figures.minutes),
            ),
            (
                figures.characters,
                lang::notes::characters(figures.characters),
            ),
        ],
        [
            (sections, lang::notes::sections(sections)),
            (figures.links, lang::notes::links_in_it(figures.links)),
        ],
    ];
    for (at, pair) in pairs.into_iter().enumerate() {
        for (area, (number, of)) in halves(3 + at * 2).into_iter().zip(pair) {
            put(frame, area, said(number, &of));
        }
    }
    if figures.tasks == 0 {
        return;
    }
    let line = row(page, 8);
    put(
        frame,
        line,
        Line::styled(lang::notes::todos_done(), look.secondary),
    );
    let of = lang::notes::done_of_total(lang::grouped(figures.done), lang::grouped(figures.tasks));
    let of = of.as_str();
    put(
        frame,
        line_end(line, of),
        Line::styled(of.to_owned(), look.secondary),
    );
    let width = usize::from(page.width);
    let done = width * figures.done / figures.tasks;
    // One of many is still seen, and all but one is not all.
    let done = done
        .max(usize::from(figures.done > 0))
        .min(width - usize::from(figures.done < figures.tasks));
    put(
        frame,
        row(page, 9),
        Line::from(vec![
            Span::styled("━".repeat(done), look.accent),
            Span::styled("━".repeat(width - done), look.rule),
        ]),
    );
}

// ----- Links ------------------------------------------------------------------------------

/// Where a line goes from the middle of a cell.
const LEFT: u8 = 1;
const RIGHT: u8 = 2;
const UP: u8 = 4;
const DOWN: u8 = 8;

fn joined(ways: u8) -> &'static str {
    const BOTH: u8 = LEFT | RIGHT;
    const TALL: u8 = UP | DOWN;
    match ways {
        0 => " ",
        LEFT | RIGHT | BOTH => "─",
        UP | DOWN | TALL => "│",
        n if n == RIGHT | DOWN => "╭",
        n if n == LEFT | DOWN => "╮",
        n if n == RIGHT | UP => "╰",
        n if n == LEFT | UP => "╯",
        n if n == TALL | RIGHT => "├",
        n if n == TALL | LEFT => "┤",
        n if n == BOTH | DOWN => "┬",
        n if n == BOTH | UP => "┴",
        _ => "┼",
    }
}

/// The note as a dot, with the notes that link to it on the left and those it links to on the
/// right.
fn links(app: &mut App, frame: &mut Frame<'_>, page: Rect, look: &Look) {
    let Some(sides) = app.facts().map(|facts| facts.around.sides.clone()) else {
        return;
    };
    let [here, out] = &sides;
    let foot = usize::from(page.height).saturating_sub(1);
    if here.is_empty() && out.is_empty() {
        nothing(frame, page, no_links(app.found.is_some()), look);
        return mentions(app, frame, inside(row(page, foot)), look);
    }
    // Over the title of the one that is chosen, where there is room for both.
    if page.height > 6 {
        mentions(app, frame, inside(row(page, foot - 1)), look);
    }
    let chosen = app.info.as_ref().map_or(0, |info| info.at);
    let line = inside(row(page, 0));
    let said = |said: &str, count: usize| format!("{said} {}", lang::grouped(count));
    if !here.is_empty() {
        let said = said(lang::common::links_here(), here.len());
        put(frame, line, Line::styled(said, look.secondary));
    }
    if !out.is_empty() {
        let said = said(lang::common::links_to(), out.len());
        put(
            frame,
            line_end(line, &said),
            Line::styled(said, look.secondary),
        );
    }
    // The title of the one that is chosen is said whole under them, since most are cut short.
    let foot = inside(row(page, foot));
    let name = lang::common::explore();
    if let Some(link) = app.chosen_link() {
        let room = usize::from(foot.width).saturating_sub(name.width() + 2);
        let title = cut_to(&clean(&link.title), room);
        put(frame, foot, Line::styled(title, look.muted));
    }
    let explore = line_end(foot, name);
    put(frame, explore, Line::styled(name, look.accent));
    app.drew(explore, Spot::Do(Do::ExploreNote));
    let picture = Rect {
        y: page.y + 2.min(page.height),
        height: page.height.saturating_sub(4),
        ..inside(page)
    };
    let (width, height) = (usize::from(picture.width), usize::from(picture.height));
    if height == 0 || width < 4 * REACH {
        return;
    }
    // With notes on one side only, the note goes to the other edge and their titles have the
    // room.
    let middle = match (here.is_empty(), out.is_empty()) {
        (true, _) => 1,
        (_, true) => width - 2,
        _ => width / 2,
    };
    let centre = height / 2;
    let mut ways = vec![vec![0u8; width]; height];
    let mut titles = Vec::new();
    for (side, list) in [(LEFT, here), (RIGHT, out)] {
        if list.is_empty() {
            continue;
        }
        let nth = if side == LEFT { 0 } else { here.len() };
        let fits = list.len().min(height);
        // The one that is chosen is among those that are drawn.
        let first = chosen
            .checked_sub(nth)
            .filter(|at| *at < list.len())
            .map_or(0, |at| (at + 1).saturating_sub(fits));
        // A few have a row between them.
        let gap = if fits * 2 <= height { 2 } else { 1 };
        let top = centre.saturating_sub((fits - 1) * gap / 2);
        let (trunk, dot) = if side == LEFT {
            (middle - REACH / 2, middle - REACH)
        } else {
            (middle + REACH / 2, middle + REACH)
        };
        let bottom = top + (fits - 1) * gap;
        for cell in &mut ways[centre][(trunk + 1).min(middle)..trunk.max(middle)] {
            *cell |= LEFT | RIGHT;
        }
        ways[centre][trunk] |= LEFT + RIGHT - side;
        for line in &mut ways[top.min(centre)..bottom.max(centre)] {
            line[trunk] |= DOWN;
        }
        for line in &mut ways[top.min(centre) + 1..=bottom.max(centre)] {
            line[trunk] |= UP;
        }
        for (order, link) in list.iter().skip(first).take(fits).enumerate() {
            let line = top + order * gap;
            ways[line][trunk] |= side;
            for cell in &mut ways[line][(dot + 1).min(trunk + 1)..dot.max(trunk)] {
                *cell |= LEFT | RIGHT;
            }
            titles.push((nth + first + order, line, dot, side, link.clone()));
        }
    }
    for (at, line) in ways.iter().enumerate() {
        let drawn: String = line.iter().map(|ways| joined(*ways)).collect();
        put(frame, row(picture, at), Line::styled(drawn, look.accent));
    }
    let cell = |column: usize, at: usize| Rect {
        x: picture.x + u16::try_from(column).unwrap_or(0),
        width: 1,
        ..row(picture, at)
    };
    put(frame, cell(middle, centre), Line::styled("●", look.accent));
    for (nth, line, dot, side, link) in titles {
        let area = if side == LEFT {
            Rect {
                width: u16::try_from(dot + 1).unwrap_or(0),
                ..row(picture, line)
            }
        } else {
            let from = u16::try_from(dot).unwrap_or(0);
            Rect {
                x: picture.x + from,
                width: picture.width - from,
                ..row(picture, line)
            }
        };
        let name = name_of(app, &link);
        let name = cut_to(&name, usize::from(area.width).saturating_sub(2));
        let colour = app.folder_colour(&link.group);
        let colour = colour.map_or(look.secondary, |colour| look.ink(colour));
        let (dot, name) = (Span::styled("•", colour), Span::styled(name, look.text));
        let line = if side == LEFT {
            Line::from(vec![name, Span::raw(" "), dot]).right_aligned()
        } else {
            Line::from(vec![dot, Span::raw(" "), name])
        };
        put(frame, area, line);
        if nth == chosen {
            frame.buffer_mut().set_style(area, look.chosen);
        }
        app.drew(area, Spot::InfoRow(nth));
    }
}

/// How many places name the note and do not link to it, which opens the sheet that makes
/// links of them. Nothing is said when none does.
fn mentions(app: &mut App, frame: &mut Frame<'_>, line: Rect, look: &Look) {
    let count = app.facts().map_or(0, |facts| facts.mentions);
    if count == 0 {
        return;
    }
    let said = lang::mentions::mentions(count);
    let area = Rect {
        width: u16::try_from(said.width()).unwrap_or(0).min(line.width),
        ..line
    };
    put(frame, area, Line::styled(said, look.text));
    app.drew(area, Spot::Do(Do::LinkMentions));
}

/// A day is said as the note list says it, which is shorter.
fn name_of(app: &App, link: &Linked) -> String {
    let day = app.day_of(&link.note);
    day.map_or_else(
        || clean(&link.title),
        |day| dates::relative_day(day, app.today),
    )
}

// ----- History ----------------------------------------------------------------------------

/// What has happened to the note, the latest first and grouped by day.
fn history(app: &mut App, frame: &mut Frame<'_>, page: Rect, look: &Look) {
    let Some(rows) = app.past.rows.clone() else {
        return;
    };
    let keeping = app.settings.keep_history;
    let has_versions = rows.iter().any(|row| !is_told(row));
    let mut page = page;
    if !has_versions || !keeping {
        let said = if keeping {
            lang::history::earlier_versions_are_kept_from_the()
        } else {
            lang::history::keeping_earlier_versions_is_off_in()
        };
        let foot = inside(row(page, usize::from(page.height).saturating_sub(1)));
        put(
            frame,
            foot,
            Line::styled(cut_to(said, usize::from(foot.width)), look.muted),
        );
        page.height = page.height.saturating_sub(2);
    }
    // Every line of the list, with the number of the row that can be chosen on it.
    let mut lines: Vec<(Line<'static>, String, Option<usize>)> = Vec::new();
    let mut day = None;
    let mut nth = 0;
    let quiet = |said: String| Span::styled(said, look.muted);
    for entry in &rows {
        let date = entry
            .at
            .filter(|_| entry.what != What::Now)
            .and_then(dates::local)
            .map(|when| when.date);
        if let Some(date) = date.filter(|date| Some(*date) != day) {
            day = Some(date);
            let name = dates::relative_day(date, app.today);
            lines.push((
                Line::styled(format!("   {name}"), look.label),
                String::new(),
                None,
            ));
        }
        let (mark, said, by_assistant) = match &entry.what {
            What::Now => ("●", lang::history::now().to_owned(), false),
            What::Changed { by, .. } => {
                ("○", timeline::said(by), matches!(by, By::Assistant { .. }))
            }
            What::Assisted { name, change } => {
                ("○", format!("{name} {}", change.to_this_note()), true)
            }
            What::Created => ("○", lang::common::created().to_owned(), false),
        };
        // An assistant has a spark in the app.
        let mark = if by_assistant { "✦" } else { mark };
        let end = if entry.what == What::Now {
            past::last_edited(entry.at, app.today)
        } else {
            past::time_of(entry.at)
        };
        let line = Line::from(vec![
            Span::styled(format!(" {mark} "), look.muted),
            Span::styled(clean(&said), look.text),
            Span::raw("  "),
            quiet(end),
        ]);
        let change = Change::of(entry);
        let counts = change.and_then(|change| {
            let pair = (change.id.to_owned(), change.next.map(str::to_owned));
            app.past.counts.get(&pair).copied()
        });
        let counts = counts.map(figures).unwrap_or_default();
        lines.push((line, counts, change.map(|_| nth)));
        nth += usize::from(change.is_some());
    }
    if has_versions {
        let clear = lang::common::clear_this_notes_history();
        lines.push((Line::default(), String::new(), None));
        let line = Line::styled(format!("   {clear}"), look.secondary);
        lines.push((line, String::new(), Some(nth)));
    }
    let height = usize::from(page.height);
    let Some(Info { at, top, .. }) = &mut app.info else {
        return;
    };
    let chosen = lines.iter().position(|(.., nth)| *nth == Some(*at));
    // What is above the first that can be chosen is come back to with it.
    *top = match chosen {
        Some(_) if *at == 0 => 0,
        Some(chosen) => kept_in_view(*top, chosen, height, lines.len()),
        None => 0,
    };
    let (at, top) = (*at, *top);
    let all = lines.len();
    for (place, (line, counts, nth)) in lines.into_iter().skip(top).take(height).enumerate() {
        let area = row(page, place);
        let end = Rect {
            width: area.width.saturating_sub(1),
            ..area
        };
        let room = usize::from(end.width).saturating_sub(counts.width() + 1);
        put(frame, area, super::cut_spans(line.spans, room));
        if let Some((added, removed)) = counts.split_once(' ') {
            put(frame, line_end(end, &counts), {
                Line::from(vec![
                    Span::styled(added.to_owned(), super::past::added(look)),
                    Span::raw(" "),
                    Span::styled(removed.to_owned(), super::past::removed(look)),
                ])
            });
        }
        if let Some(nth) = nth {
            if nth == at {
                choose(frame, area, true, look.chosen, look);
            }
            app.drew(area, Spot::InfoRow(nth));
        }
    }
    super::thumb(frame, page, top, all, look);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_map_has_a_dot_for_a_word_and_a_heading_shows() {
        let overview = Overview::of("# Plan\n\nSome words here\n");
        let place = MapPlace {
            first: 0.,
            per_cell: 4.,
            from: 0.,
            last: 3.,
        };
        let cells = dots(&overview, place, Rect::new(0, 0, 12, 1));
        assert_eq!(cells.len(), 1);
        let (mark, ink) = cells[0][0].unwrap_or(('x', Ink::Quiet));
        assert!(('\u{2801}'..='\u{28ff}').contains(&mark));
        // The heading is above the words, and its colour is the one that is seen.
        assert_eq!(ink, Ink::Heading);
        assert_eq!(cells[0][11], None);
    }

    #[test]
    fn lines_that_meet_are_joined() {
        assert_eq!(joined(LEFT | RIGHT), "─");
        assert_eq!(joined(RIGHT | DOWN), "╭");
        assert_eq!(joined(LEFT | RIGHT | UP | DOWN), "┼");
        assert_eq!(joined(0), " ");
    }
}

//! Draws the Explore page (the design document, section 7.24): the map of the notes in the
//! dots of braille over the wash of their folders' colours, and beside it what the chosen
//! note is linked to. Where everything goes is `core`'s work.

use std::path::PathBuf;

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use russmd_core::colour::Rgb;
use russmd_core::exploring::{BACK, Page, Stands, degree};
use russmd_core::lang;
use russmd_core::terrain::{COLOURS, Terrain, drift};
use russmd_core::theme::Contrast;
use unicode_width::UnicodeWidthStr;

use super::{AIRY, choose, cut_spans, cut_to, inside, put, row, say, thumb, wrapped};
use crate::look::Look;
use crate::notes::clean;
use crate::tui::app::{App, Beside, CELL, Do, Spot};
use crate::tui::backdrop::DOTS;

/// How wide what is beside the map is, and the page that has room for both.
const BESIDE: u16 = 34;
const BOTH: u16 = 84;
/// How many points a dot of braille is, each way.
const DOT: f32 = 4.;
/// The most lines from one note, as in the app.
const MOST_LINES: usize = 64;
/// The most lines that the beginning of a note is in.
const BEGINS: usize = 5;
/// How many cells there have to be for each note before all of them can have a large dot.
const EACH: usize = 20;
/// The most cells of a title beside its dot, and of one in the way here.
const TITLE: usize = 28;
const CRUMB: usize = 20;

/// The dots in the cells of the map, and the colour of those in each cell.
struct Sheet {
    wide: usize,
    tall: usize,
    dots: Vec<(u8, Option<Rgb>)>,
}

impl Sheet {
    fn new(map: Rect) -> Sheet {
        let (wide, tall) = (usize::from(map.width), usize::from(map.height));
        Sheet {
            wide,
            tall,
            dots: vec![(0, None); wide * tall],
        }
    }

    fn cell(&self, (x, y): (f32, f32)) -> Option<(usize, usize, usize)> {
        if x < 0. || y < 0. {
            return None;
        }
        let (across, down) = ((x / DOT) as usize, (y / DOT) as usize);
        let is_on = across < self.wide * 2 && down < self.tall * 4;
        is_on.then_some((down / 4 * self.wide + across / 2, across % 2, down % 4))
    }

    /// Draws a line from one point to another. A cell has one colour, which is that of what
    /// was drawn in it last.
    fn line(&mut self, from: (f32, f32), to: (f32, f32), colour: Rgb) {
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let steps = (dx.abs().max(dy.abs()) / DOT).ceil().max(1.);
        // One that is far longer than the page is not of it.
        if !steps.is_finite() || steps > 4000. {
            return;
        }
        for step in 0..=steps as usize {
            let part = step as f32 / steps;
            let at = (from.0 + dx * part, from.1 + dy * part);
            if let Some((cell, across, down)) = self.cell(at) {
                let (dots, ink) = &mut self.dots[cell];
                if *ink != Some(colour) {
                    *dots = 0;
                }
                *dots |= DOTS[down][across];
                *ink = Some(colour);
            }
        }
    }
}

pub(super) fn explore(app: &mut App, frame: &mut Frame<'_>, column: Rect, look: &Look) {
    let both = column.width >= BOTH;
    let alone = !both && app.explore_keys() == Some(true);
    let map = Rect {
        width: column.width - if both { BESIDE + 1 } else { 0 },
        ..column
    };
    // The names of the folders take what lines they need, up to a quarter of the page.
    let names = names(app, inside(map).width);
    let foot = names.last().map_or(1, |last| last.line + 1);
    let foot = foot.min((map.height / 4).max(1));
    // With the page as it is now, before anything is said of it.
    let sheet = Rect {
        y: map.y + 2,
        height: map.height.saturating_sub(2 + foot),
        ..map
    };
    app.note_height = usize::from(column.height.saturating_sub(2));
    let on = &mut app.explore.on;
    on.page = Page {
        size: (
            f32::from(sheet.width) * CELL.0,
            f32::from(sheet.height) * CELL.1,
        ),
        ..Page::default()
    };
    on.aim();
    let view = on.wanted;
    on.lay_out(view);
    head(app, frame, map, look);
    if alone {
        let page = Rect {
            y: column.y + 2,
            height: column.height.saturating_sub(2),
            ..column
        };
        return beside(app, frame, page, look);
    }
    let no_links = app.explore.on.worth == 0;
    if !app.explore.is_there {
        say(
            frame,
            inside(row(sheet, 1)),
            lang::terminal::reading_your_notes(),
            look,
        );
    } else if app.explore.on.map.stars.is_empty() {
        let none = lang::explore::there_are_no_notes_to_explore();
        say(frame, inside(row(sheet, 1)), none, look);
    } else if no_links {
        let said = lang::explore::no_connections_yet();
        put(
            frame,
            inside(row(sheet, 1)),
            Line::styled(said, look.strong),
        );
        let how = lang::explore::link_two_notes_with_a_note();
        say(frame, inside(row(sheet, 2)), how, look);
    } else {
        app.drew(sheet, Spot::Chart);
        the_map(app, frame, sheet, look);
    }
    let foot = Rect {
        y: map.bottom() - foot.min(map.height),
        height: foot,
        ..map
    };
    folders(app, frame, inside(foot), names, look);
    if both {
        for at in 0..usize::from(column.height) {
            let cell = Rect {
                x: map.right(),
                width: 1,
                ..row(column, at)
            };
            let mark = if at == 1 { "┼" } else { "│" };
            put(frame, cell, Line::styled(mark, look.rule));
        }
        let side = Rect {
            x: map.right() + 1,
            width: BESIDE,
            ..column
        };
        let said = Line::styled(lang::explore::connections(), look.strong);
        put(frame, inside(row(side, 0)), said);
        let page = Rect {
            y: side.y + 2,
            height: side.height.saturating_sub(2),
            ..side
        };
        beside(app, frame, page, look);
    }
}

// ----- Over the map -----------------------------------------------------------------------

/// The way here, how much is on the map, and what changes how it is looked at.
fn head(app: &mut App, frame: &mut Frame<'_>, map: Rect, look: &Look) {
    let line = inside(row(map, 0));
    let on = &app.explore.on;
    let zoomed = format!(" {}% ", (on.wanted.zoom * 100.).round());
    let mut buttons = vec![];
    let leaves = if on.chosen.is_some() {
        Some(lang::explore::clear_selection())
    } else {
        let back = lang::explore::back_to_the_note();
        (!on.trail.is_empty()).then_some(back)
    };
    if let Some(leaves) = leaves {
        buttons.push((leaves.to_owned(), look.accent, Some(Do::LeaveNote)));
        buttons.push(("  ".to_owned(), look.muted, None));
    }
    buttons.extend([
        (" − ".to_owned(), look.secondary, Some(Do::ZoomMap(false))),
        (zoomed, look.secondary, Some(Do::WholeMap)),
        (" + ".to_owned(), look.secondary, Some(Do::ZoomMap(true))),
    ]);
    let wide: usize = buttons.iter().map(|(text, ..)| text.width()).sum();
    let width = usize::from(line.width);
    let room = width.saturating_sub(wide + 2);

    // The last of the way here is worth the most, so it is cut from the front.
    let mut way: Vec<(String, Style, Option<Do>)> = Vec::new();
    let mut used = 0;
    for note in on.trail.iter().rev() {
        let title = on.map.find(note).map(|at| on.map.stars[at].title.clone());
        let title = cut_to(&clean(&title.unwrap_or_default()), CRUMB);
        let is_now = on.chosen.as_ref() == Some(note);
        let mark = if way.is_empty() { 0 } else { 3 };
        if used + mark + title.width() > room {
            break;
        }
        if !way.is_empty() {
            way.push((" › ".to_owned(), look.muted, None));
        }
        used += mark + title.width();
        let style = if is_now { look.strong } else { look.muted };
        way.push((title, style, Some(Do::ExploreThis(note.clone()))));
    }
    if way.is_empty() {
        let name = lang::common::explore().to_owned();
        used = name.width();
        way.push((name, look.strong, None));
    }
    let count = on.count();
    way.reverse();
    if used + 2 + count.width() <= room {
        way.push(("  ".to_owned(), look.muted, None));
        way.push((count, look.muted, None));
    }
    let mut draw = |from: u16, all: Vec<(String, Style, Option<Do>)>| {
        let mut from = from;
        for (text, style, does) in all {
            let place = Rect {
                x: from,
                width: u16::try_from(text.width()).unwrap_or(0),
                ..line
            };
            from += place.width;
            put(frame, place, Line::styled(text, style));
            app.spots.extend(does.map(|does| (place, Spot::Do(does))));
        }
    };
    draw(line.x, way);
    if wide <= width {
        draw(line.right() - u16::try_from(wide).unwrap_or(0), buttons);
    }
}

/// A folder's name at the foot of the map, and where it is there.
struct Named {
    folder: PathBuf,
    name: String,
    colour: usize,
    line: u16,
    from: u16,
    wide: u16,
}

/// The folders at the foot of a map that is this wide, on as many lines as they need.
fn names(app: &App, width: u16) -> Vec<Named> {
    let on = &app.explore.on;
    let (mut line, mut from) = (0, 0);
    on.folders()
        .into_iter()
        .map(|folder| {
            let name = clean(&crate::notes::shown(folder));
            let wide = u16::try_from(name.width() + 2).unwrap_or(u16::MAX);
            if from > 0 && wide.saturating_add(from) > width {
                (line, from) = (line + 1, 0);
            }
            let named = Named {
                folder: folder.to_path_buf(),
                name,
                colour: on.map.colour_of(folder),
                line,
                from,
                wide: wide.min(width),
            };
            from = from.saturating_add(wide).saturating_add(3);
            named
        })
        .collect()
}

/// Draws them, each with the colour of its notes. A click picks one out.
fn folders(app: &mut App, frame: &mut Frame<'_>, foot: Rect, names: Vec<Named>, look: &Look) {
    let only = app.explore.on.only.clone();
    for named in names.into_iter().filter(|named| named.line < foot.height) {
        let place = Rect {
            x: foot.x + named.from,
            y: foot.y + named.line,
            width: named.wide,
            height: 1,
        };
        let style = match &only {
            Some(only) if *only == named.folder => look.strong,
            Some(_) => look.muted,
            None => look.secondary,
        };
        let spans = vec![
            Span::styled("● ", dot_of(named.colour, look)),
            Span::styled(named.name, style),
        ];
        put(frame, place, Line::from(spans));
        let to = (only.as_ref() != Some(&named.folder)).then_some(named.folder);
        app.drew(place, Spot::Do(Do::MapFolder(to)));
    }
}

/// The colour of a folder's notes.
fn dot_of(colour: usize, look: &Look) -> Style {
    let colour = colour.min(COLOURS - 1);
    match &look.tokens {
        Some(tokens) => look.solid(tokens.map_dots()[colour]),
        None => look.nth_ink(colour),
    }
}

// ----- The map ----------------------------------------------------------------------------

fn the_map(app: &mut App, frame: &mut Frame<'_>, area: Rect, look: &Look) {
    let mut sheet = Sheet::new(area);
    let mut washes: Option<(std::sync::Arc<Terrain>, Rgb)> = None;
    if let Some(tokens) = &look.tokens {
        let inks = tokens.map_inks(Contrast::Standard);
        let terrain = app.explore.ground(&inks);
        let seconds = app.backdrop.sway();
        contours(&mut sheet, &terrain, tokens.bg, seconds);
        washes = Some((terrain, tokens.bg));
    }
    let on = &app.explore.on;
    let accent = look.tokens.as_ref().map(|tokens| tokens.accent);
    let (_, near, links) = on.lit(MOST_LINES);
    for link in links {
        let spot = |at: usize| (on.seen[at].x, on.seen[at].y);
        let (from, to) = (spot(link.from), spot(link.to));
        // Without colours of our own, a line of any will do: it is drawn in the accent.
        bowed(&mut sheet, from, to, accent.unwrap_or(Rgb::BLACK));
    }

    let buffer = frame.buffer_mut();
    for nth in 0..sheet.wide * sheet.tall {
        let (down, across) = (nth / sheet.wide, nth % sheet.wide);
        let at = (
            area.x + u16::try_from(across).unwrap_or(0),
            area.y + u16::try_from(down).unwrap_or(0),
        );
        let Some(cell) = buffer.cell_mut(at) else {
            continue;
        };
        let wash = washes.as_ref().map(|(terrain, page)| {
            let middle = ((across as f32 + 0.5) * CELL.0, (down as f32 + 0.5) * CELL.1);
            wash_at(terrain, middle).unwrap_or(*page)
        });
        if let Some(wash) = wash {
            cell.set_style(look.ground(wash));
        }
        let (dots, ink) = sheet.dots[nth];
        let Some(ink) = ink.filter(|_| dots > 0) else {
            continue;
        };
        let symbol = char::from_u32(0x2800 + u32::from(dots)).unwrap_or(' ');
        let style = if look.tokens.is_some() {
            look.solid(ink)
        } else {
            look.accent
        };
        cell.set_char(symbol).set_style(style);
    }
    let taken = stars(app, buffer, area, &near, look);
    app.spots.extend(taken);
}

/// The wash at a point of the page.
fn wash_at(terrain: &Terrain, (x, y): (f32, f32)) -> Option<Rgb> {
    let across = ((x / terrain.step) as usize).min(terrain.columns.checked_sub(1)?);
    let down = ((y / terrain.step) as usize).min(terrain.rows.checked_sub(1)?);
    let from = (down * terrain.columns + across) * 4;
    let [b, g, r, _] = *terrain.pixels.get(from..from + 4)? else {
        return None;
    };
    Some(Rgb { r, g, b })
}

fn contours(sheet: &mut Sheet, terrain: &Terrain, page: Rgb, seconds: f32) {
    let between = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) / 2., (a.1 + b.1) / 2.);
    for band in &terrain.bands {
        for strip in &band.strips {
            let points: Vec<(f32, f32)> = strip
                .points
                .iter()
                .map(|&(x, y)| {
                    let (across, down) = drift((x, y), band.height, seconds);
                    (x + across, y + down)
                })
                .collect();
            let (Some(&first), Some(&last)) = (points.first(), points.last()) else {
                continue;
            };
            let under = wash_at(terrain, first).unwrap_or(page);
            let colour = band.colour.mix(under, band.opacity);
            // Halfway between each two, which is where the app's curve goes through.
            let mut places: Vec<(f32, f32)> = points
                .windows(2)
                .map(|two| between(two[0], two[1]))
                .collect();
            if strip.closed {
                places.push(between(last, first));
                places.extend(places.first().copied());
            }
            for two in places.windows(2) {
                sheet.line(two[0], two[1], colour);
            }
        }
    }
}

/// The line between two notes, bowed a little as in the app.
fn bowed(sheet: &mut Sheet, from: (f32, f32), to: (f32, f32), colour: Rgb) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let bend = (
        (from.0 + to.0) / 2. + dy * 0.11,
        (from.1 + to.1) / 2. - dx * 0.11,
    );
    let steps = (dx.hypot(dy) / 24.).ceil().clamp(2., 80.) as usize;
    let mut before = from;
    for step in 1..=steps {
        let t = step as f32 / steps as f32;
        let u = 1. - t;
        let on = |a: f32, b: f32, c: f32| u * u * a + 2. * u * t * b + t * t * c;
        let next = (on(from.0, bend.0, to.0), on(from.1, bend.1, to.1));
        sheet.line(before, next, colour);
        before = next;
    }
}

/// The dots, and the titles beside as many as there is room for. The cells that each took
/// can be clicked.
fn stars(
    app: &App,
    buffer: &mut Buffer,
    area: Rect,
    near: &std::collections::HashSet<usize>,
    look: &Look,
) -> Vec<(Rect, Spot)> {
    let on = &app.explore.on;
    let cell_of = |at: usize| {
        let spot = on.seen[at];
        let cell = |place: f32, size: f32| (place / size).floor().max(0.) as u16;
        (area.x + cell(spot.x, CELL.0), area.y + cell(spot.y, CELL.1))
    };
    let has_keys = app.explore_keys() == Some(false);
    let beside = app.explore.beside.then(|| app.connection_at()).flatten();
    let hot = match beside {
        Some(Beside::Note { at, .. }) => Some(at),
        _ => on.hot.filter(|_| has_keys),
    };
    let middle = on.middle();
    let mut wanted = on.titled(on.wanted.zoom);
    if let Some(at) = hot {
        wanted.retain(|other| *other != at);
        wanted.insert(0, at);
    }
    // Among thousands only those that have a title, or a line to the chosen one, are large,
    // and the others can be under a title.
    let crowded = on.worth * EACH > usize::from(area.width) * usize::from(area.height);
    let is_large = |at: usize| match crowded {
        true => wanted.contains(&at) || near.contains(&at),
        false => on.stands(at) != Stands::Alone || degree(&on.map.stars[at]) > 1,
    };
    let mut taken: Vec<(Rect, Spot)> = Vec::new();
    // Those that are most linked are drawn last, over the others.
    for &at in on.on_map().iter().rev().filter(|&&at| on.in_view(at)) {
        let (x, y) = cell_of(at);
        let star = &on.map.stars[at];
        let strength = on.strength(at, BACK);
        let mark = match at {
            _ if middle == Some(at) => "◉",
            _ if hot == Some(at) => "◎",
            _ if is_large(at) => "●",
            _ => "•",
        };
        let dot = dot_of(on.map.colour_of(&star.group), look);
        if let Some(cell) = buffer.cell_mut((x, y)) {
            let style = faded(dot, strength, cell.bg, look);
            cell.set_symbol(mark).set_style(style);
            taken.push((Rect::new(x, y, 1, 1), Spot::Star(at)));
        }
    }
    let dots: Vec<Rect> = taken
        .iter()
        .filter(|(_, spot)| !crowded || matches!(spot, Spot::Star(at) if is_large(*at)))
        .map(|(place, _)| *place)
        .collect();
    let mut titles: Vec<Rect> = Vec::new();
    for at in wanted.iter().copied().filter(|&at| on.in_view(at)) {
        let is_chosen = middle == Some(at) || hot == Some(at);
        let label = cut_to(&clean(&on.label(at)), TITLE);
        let wide = u16::try_from(label.width()).unwrap_or(0);
        if wide == 0 || wide > area.width {
            continue;
        }
        let (x, y) = cell_of(at);
        let under = x
            .saturating_sub(wide / 2)
            .clamp(area.x, area.right() - wide);
        // Under its dot as in the app, or else over it, or beside it.
        let places = [
            (under, y.checked_add(1)),
            (under, y.checked_sub(1)),
            (x.saturating_add(2), Some(y)),
            (x.saturating_sub(wide + 1), Some(y)),
        ];
        let free = places.into_iter().find_map(|(x, y)| {
            let place = Rect::new(x, y?, wide, 1);
            let fits = place.intersection(area) == place;
            let round = Rect {
                x: place.x.saturating_sub(1),
                width: place.width + 2,
                ..place
            };
            let clear = |other: &Rect| !other.intersects(round);
            (fits && titles.iter().all(clear) && (is_chosen || dots.iter().all(clear)))
                .then_some(place)
        });
        let Some(place) = free else { continue };
        titles.push(place);
        let strength = on.strength(at, BACK);
        let style = match on.stands(at) {
            _ if is_chosen => look.strong,
            Stands::First | Stands::Leads => look.strong,
            Stands::Alone if near.contains(&at) => look.text,
            Stands::Alone => look.secondary,
        };
        let ground = buffer.cell((place.x, place.y)).map(|cell| cell.bg);
        let mut style = faded(style, strength, ground.unwrap_or_default(), look);
        if hot == Some(at) {
            style = style.add_modifier(Modifier::UNDERLINED);
        }
        style.bg = None;
        buffer.set_stringn(place.x, place.y, &label, usize::from(wide), style);
        taken.push((place, Spot::Star(at)));
    }
    taken
}

/// A style with only so much of its colour over what is under it. Without colours of our
/// own, what is faded is dim.
fn faded(style: Style, strength: f32, ground: ratatui::style::Color, look: &Look) -> Style {
    if strength >= 0.99 {
        return style;
    }
    if look.tokens.is_none() {
        return style.add_modifier(Modifier::DIM);
    }
    look.through(style, strength, ground)
}

// ----- Beside the map ---------------------------------------------------------------------

/// What the chosen note is linked to, or the notes that are linked the most.
fn beside(app: &mut App, frame: &mut Frame<'_>, page: Rect, look: &Look) {
    app.drew(page, Spot::Connections);
    if !app.explore.is_there {
        return;
    }
    let airy = page.height >= AIRY;
    let page = Rect {
        y: page.y + u16::from(airy),
        height: page.height - u16::from(airy),
        ..page
    };
    let width = usize::from(inside(page).width).saturating_sub(1);
    let lines = app.connections();
    let mut drawn: Vec<(Line<'static>, Option<usize>)> = Vec::new();
    let mut stop = 0;
    for line in lines {
        let nth = line.is_stop().then(|| {
            stop += 1;
            stop - 1
        });
        let one = |text: &str, style| Line::styled(cut_to(&clean(text), width), style);
        match line {
            Beside::Folder(folder) => drawn.push((one(&folder, look.muted), None)),
            Beside::Title(title) => {
                let all = wrapped(&[(clean(&title), look.strong)], width);
                drawn.extend(all.into_iter().map(|line| (line, None)));
            }
            Beside::Begins(begins) => {
                let all = wrapped(&[(clean(&begins), look.secondary)], width);
                let more = all.len() > BEGINS;
                drawn.extend(all.into_iter().take(BEGINS).map(|line| (line, None)));
                if more && let Some((last, _)) = drawn.last_mut() {
                    let mut spans = std::mem::take(&mut last.spans);
                    spans.push(Span::styled("…", look.muted));
                    *last = cut_spans(spans, width);
                }
            }
            Beside::Open => {
                let name = lang::common::open_note();
                drawn.push((Line::styled(name, look.accent), nth));
            }
            Beside::Head(name) => drawn.push((one(&name, look.label), None)),
            Beside::Note { at, said } => {
                let title = app.explore.on.map.stars.get(at);
                let title = title.map(|star| star.title.as_str()).unwrap_or_default();
                drawn.push((one(title, look.text), nth));
                if !said.is_empty() {
                    drawn.push((one(&said, look.muted), nth));
                }
            }
            Beside::Without { count, open } => {
                let mark = if open { "▾" } else { "▸" };
                let said = format!("{mark} {}", lang::explore::without_links(count));
                drawn.push((one(&said, look.secondary), nth));
            }
            Beside::Said(said) => drawn.push((one(said, look.muted), None)),
            Beside::Gap => drawn.push((Line::default(), None)),
        }
    }
    let height = usize::from(page.height);
    let has_keys = app.explore_keys() == Some(true);
    let at = app.explore.at.min(stop.saturating_sub(1));
    let explore = &mut app.explore;
    explore.at = at;
    let most = drawn.len().saturating_sub(height);
    if !explore.loose {
        let first = drawn.iter().position(|(_, on)| *on == Some(at));
        let last = drawn.iter().rposition(|(_, on)| *on == Some(at));
        if let (Some(first), Some(last)) = (first, last) {
            let least = (last + 1).saturating_sub(height).min(first);
            explore.top = explore.top.clamp(least, first);
            if last < height {
                explore.top = 0;
            }
        }
    }
    explore.top = explore.top.min(most);
    let (top, all) = (explore.top, drawn.len());
    for (nth, (line, on)) in drawn.into_iter().skip(top).take(height).enumerate() {
        let place = row(page, nth);
        if let Some(on) = on {
            app.drew(place, Spot::Connection(on));
            if has_keys && on == at {
                let place = Rect {
                    width: place.width - 1,
                    ..place
                };
                choose(frame, place, true, look.chosen, look);
            }
        }
        put(frame, inside(place), line);
    }
    thumb(frame, page, top, all, look);
}

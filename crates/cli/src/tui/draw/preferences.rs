//! Settings, in place of the page: its panes at the left as in the app, and what is in the
//! one that is open (the design document, section 7.24).

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use russmd_core::lang;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use super::form::ink;
use super::{
    Columns, Keys, ROOM_FOR_SIDEBAR, SIDEBAR, body, choose, cut_to, heading, page_in, put, row,
    surfaces, thumb, wrapped,
};
use crate::look::Look;
use crate::notes::clean;
use crate::tui::app::{App, Pane, PaneHas as Has, PaneLine, PaneRow, Panes, Spot, Words};

/// How wide the rows are at the most, so that what is at the right of one is still near it.
const WIDTH: u16 = 90;
/// How wide what is typed in a row has, and the path of a folder.
const TYPED: usize = 30;
const PATH: usize = 48;
/// How far in a folder is that is inside another.
const DEEPER: usize = 2;

/// A line of a pane as it is drawn.
#[derive(Default)]
struct Written {
    line: Line<'static>,
    /// The row that it is of, and whether it is the first of that.
    of: Option<(usize, bool)>,
    /// It is filled to its end, as code is.
    filled: bool,
}

pub(super) fn settings(app: &mut App, frame: &mut Frame<'_>, area: Rect, page: Rect, look: &Look) {
    let Some(panes) = &app.panes else {
        return;
    };
    let is_wide = page.width >= ROOM_FOR_SIDEBAR;
    let (pane, in_rows) = (panes.pane, panes.in_rows);
    let columns = Columns {
        sidebar: match (is_wide, in_rows) {
            (true, _) => Some(Rect {
                width: SIDEBAR,
                ..page
            }),
            (false, false) => Some(page),
            (false, true) => None,
        },
        list: None,
        note: match (is_wide, in_rows) {
            (true, _) => Some(Rect {
                x: page.x + SIDEBAR + 1,
                width: page.width - SIDEBAR - 1,
                ..page
            }),
            (false, true) => Some(page),
            (false, false) => None,
        },
    };
    surfaces(frame, area, page, &columns, look);
    if let Some(column) = columns.sidebar {
        let name = Line::styled(lang::common::settings_label(), look.strong);
        heading(frame, column, name, "", look);
        let rows = Rect {
            y: column.y + 2,
            height: column.height.saturating_sub(2),
            ..column
        };
        for (at, listed) in Pane::ALL.into_iter().enumerate() {
            let place = row(rows, at);
            let line = Rect {
                x: place.x + 2,
                width: place.width.saturating_sub(3),
                ..place
            };
            let name = cut_to(listed.label(), usize::from(line.width));
            put(frame, line, Line::raw(name));
            if listed == pane {
                choose(frame, place, !in_rows, look.chosen_place, look);
            }
            app.drew(place, Spot::Pane(listed));
        }
    }
    if let Some(column) = columns.note {
        let name = Line::styled(pane.label(), look.strong);
        heading(frame, column, name, "", look);
        rows(app, frame, column, look);
    }
}

fn rows(app: &mut App, frame: &mut Frame<'_>, column: Rect, look: &Look) {
    let lines = app.lines_of_pane();
    let (Some(panes), sheet) = (&app.panes, page_in(column)) else {
        return;
    };
    let sheet = Rect {
        width: sheet.width.min(WIDTH),
        ..sheet
    };
    let width = usize::from(sheet.width.saturating_sub(2));
    let written = written(&lines, width, look);
    let height = usize::from(sheet.height);
    let top = if panes.loose {
        panes.top.min(written.len().saturating_sub(height))
    } else {
        in_view(&written, panes.at, panes.top, height)
    };
    let (chosen, in_rows) = (panes.at, panes.in_rows);
    let total = written.len();
    for (at, written) in written.into_iter().enumerate().skip(top).take(height) {
        let place = row(sheet, at - top);
        // The tint goes a little further than the text, as it does in a list.
        let whole = Rect {
            x: place.x - 2,
            width: place.width.saturating_add(2),
            ..place
        };
        let place = Rect {
            width: place.width.saturating_sub(2),
            ..place
        };
        if written.filled {
            frame.buffer_mut().set_style(place, look.block);
        }
        put(frame, place, written.line);
        let Some((nth, is_first)) = written.of else {
            continue;
        };
        if nth == chosen && in_rows {
            choose(frame, whole, true, look.chosen, look);
        }
        app.drew(whole, Spot::Setting(nth));
        let row = is_first.then(|| {
            let rows = lines.iter().filter_map(|line| match line {
                PaneLine::Row(row) => Some(row),
                _ => None,
            });
            rows.into_iter().nth(nth)
        });
        if let Some(row) = row.flatten() {
            at_right(app, frame, place, (nth, row), look);
        }
    }
    let area = body(column);
    thumb(frame, area, top, total, look);
    app.list_height = height;
    if let Some(panes) = &mut app.panes {
        panes.top = top;
    }
}

/// The first line to draw, so that the chosen row can be seen with what goes with it: the
/// name of its group over it, and what is said under it.
fn in_view(lines: &[Written], chosen: usize, top: usize, height: usize) -> usize {
    let starts = |row: usize| lines.iter().position(|line| line.of == Some((row, true)));
    let Some(own) = starts(chosen) else {
        return 0;
    };
    let before = lines[..own]
        .iter()
        .rposition(|line| line.of.is_some())
        .map_or(0, |last| last + 1);
    let after = starts(chosen + 1).unwrap_or(lines.len());
    let top = if after > top + height {
        after.saturating_sub(height)
    } else {
        top
    };
    let top = top.min(before);
    // What is over it can be long. The row itself is what has to be seen.
    if own >= top + height { own } else { top }
}

fn written(lines: &[PaneLine], width: usize, look: &Look) -> Vec<Written> {
    let mut out: Vec<Written> = Vec::new();
    let mut nth = 0;
    let mut had_about = false;
    let blank = |out: &mut Vec<Written>| {
        if !out.is_empty() {
            out.push(Written::default());
        }
    };
    let mut after_group = true;
    for line in lines {
        match line {
            PaneLine::Group(name) => {
                blank(&mut out);
                out.push(Written {
                    line: Line::styled(name.clone(), look.label),
                    ..Written::default()
                });
                (had_about, after_group) = (false, true);
            }
            PaneLine::Said { text, warns } => {
                if !after_group {
                    blank(&mut out);
                }
                let style = if *warns { look.trouble } else { look.muted };
                let text = wrapped(&[(clean(text), style)], width.saturating_sub(1));
                out.extend(text.into_iter().map(|line| Written {
                    line,
                    ..Written::default()
                }));
                (had_about, after_group) = (true, false);
            }
            PaneLine::Exact(text) => {
                blank(&mut out);
                let lines = text.lines().flat_map(|line| parts(&clean(line), width - 2));
                out.extend(lines.map(|line| Written {
                    line: Line::styled(format!(" {line}"), look.block),
                    of: None,
                    filled: true,
                }));
                (had_about, after_group) = (true, false);
            }
            PaneLine::Row(row) => {
                // Rows with something under them stand apart, and a list of names does not.
                if !after_group && (had_about || !row.about.is_empty()) {
                    blank(&mut out);
                }
                let mark = match row.has {
                    Has::Chosen(true) => "● ",
                    Has::Chosen(false) => "○ ",
                    _ => "",
                };
                let indent = " ".repeat(DEEPER * row.depth);
                let used = right(row, Style::new(), look)
                    .iter()
                    .map(Span::width)
                    .sum::<usize>()
                    + 2;
                let room = width.saturating_sub(used + indent.width() + mark.width());
                let name = cut_to(&clean(&row.name), room);
                let style = if matches!(row.has, Has::Chosen(true)) {
                    look.strong
                } else {
                    Style::new()
                };
                out.push(Written {
                    line: Line::from(vec![
                        Span::styled(format!("{indent}{mark}"), look.muted),
                        Span::styled(name, style),
                    ]),
                    of: Some((nth, true)),
                    filled: false,
                });
                let style = if row.warns { look.trouble } else { look.muted };
                let under = indent.width() + mark.width();
                if !row.about.is_empty() {
                    let about = [(clean(&row.about), style)];
                    let about = wrapped(&about, width.saturating_sub(under + 4));
                    out.extend(about.into_iter().map(|mut line| {
                        line.spans.insert(0, Span::raw(" ".repeat(under)));
                        Written {
                            line,
                            of: Some((nth, false)),
                            filled: false,
                        }
                    }));
                }
                (had_about, after_group) = (!row.about.is_empty(), false);
                nth += 1;
            }
        }
    }
    out
}

/// A line in as many parts as it needs, broken wherever it is full.
fn parts(text: &str, width: usize) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut used = 0;
    for letter in text.chars() {
        let wide = letter.width().unwrap_or(0);
        if used + wide > width.max(1) {
            parts.push(String::new());
            used = 0;
        }
        used += wide;
        if let Some(part) = parts.last_mut() {
            part.push(letter);
        }
    }
    parts
}

/// What is at the right of a row.
fn right(row: &PaneRow, ground: Style, look: &Look) -> Vec<Span<'static>> {
    let raised =
        |name: &str, style: Style| vec![Span::styled(format!(" {name} "), style.patch(ground))];
    match &row.has {
        Has::Nothing | Has::Chosen(_) => Vec::new(),
        Has::Switch(on) => {
            let (word, mark) = if *on {
                (lang::terminal::on(), "━●")
            } else {
                (lang::settings::off(), "●━")
            };
            let style = if *on && !row.is_fixed() {
                look.strong
            } else {
                look.muted
            };
            vec![
                Span::styled(format!("{word} "), look.muted),
                Span::styled(mark, style),
            ]
        }
        Has::One { all, at } => {
            let one = at.and_then(|at| all.get(at));
            let mut spans = vec![Span::styled("‹ ", look.muted)];
            if let Some(tint) = one.and_then(|one| one.tint) {
                spans.push(Span::styled("■ ", ink(tint, look)));
            }
            let name = one.map_or(String::new(), |one| cut_to(&clean(&one.name), 40));
            spans.push(Span::raw(name));
            spans.push(Span::styled(" ›", look.muted));
            spans
        }
        Has::Words(text) => raised(&cut_to(&clean(text), 40), Style::new()),
        Has::Button(label) => raised(label, look.strong),
        Has::Said(text) => vec![Span::styled(cut_to(&clean(text), 40), look.muted)],
    }
}

fn at_right(
    app: &mut App,
    frame: &mut Frame<'_>,
    line: Rect,
    (nth, row): (usize, &PaneRow),
    look: &Look,
) {
    // Raised from what it is on: the tint of the row that is chosen is as dark as the usual
    // ground.
    let is_on = |panes: &&Panes| panes.at == nth && panes.in_rows;
    let ground = if app.panes.as_ref().is_some_and(|panes| is_on(&panes)) {
        look.text.bg
    } else {
        look.code.bg
    };
    let ground = ground.map_or(Style::new(), |ground| Style::new().bg(ground));
    let end = |width: usize| {
        let width = u16::try_from(width).unwrap_or(line.width).min(line.width);
        Rect {
            x: line.right() - width,
            width,
            ..line
        }
    };
    let typing = app.panes.as_ref().filter(|panes| panes.at == nth);
    if let Some((words, input)) = typing.and_then(|panes| panes.typing.as_ref()) {
        let room = if *words == Words::Folder { PATH } else { TYPED };
        let place = end(room);
        let blank = " ".repeat(usize::from(place.width));
        put(frame, place, Line::styled(blank, ground));
        let inner = Rect {
            x: place.x + 1,
            width: place.width.saturating_sub(2),
            ..place
        };
        put(
            frame,
            inner,
            Line::from(input.draw(usize::from(inner.width), look)),
        );
        app.drew(place, Spot::SettingOf(nth));
        return;
    }
    let spans = right(row, ground, look);
    let width = spans.iter().map(Span::width).sum();
    if width == 0 {
        return;
    }
    let place = end(width);
    put(frame, place, Line::from(spans));
    if row.is_fixed() && !matches!(row.has, Has::One { .. }) {
        return;
    }
    app.drew(place, Spot::SettingOf(nth));
    if matches!(row.has, Has::One { .. }) {
        let mark = Rect { width: 2, ..place };
        app.drew(mark, Spot::StepSetting(nth, -1));
        let mark = Rect {
            x: place.right().saturating_sub(2),
            ..mark
        };
        app.drew(mark, Spot::StepSetting(nth, 1));
    }
}

/// The keys at the foot, for what the keyboard is at.
pub(super) fn keys_of(app: &App, panes: &Panes) -> Keys {
    if panes.typing.is_some() {
        return const {
            &[
                ("↩", lang::terminal::keep()),
                ("esc", lang::terminal::leave_it()),
            ]
        };
    }
    if !panes.in_rows {
        return const {
            &[
                ("↩", lang::terminal::open()),
                ("↑ ↓", lang::terminal::move_it()),
                ("esc", lang::terminal::close()),
            ]
        };
    }
    match app.chosen_row().map(|row| row.has) {
        Some(Has::One { .. }) => {
            const {
                &[
                    ("← →", lang::terminal::change_it()),
                    ("↩", lang::terminal::choose()),
                    ("↑ ↓", lang::terminal::move_it()),
                    ("esc", lang::terminal::back()),
                ]
            }
        }
        Some(Has::Switch(_) | Has::Chosen(_)) => {
            const {
                &[
                    ("space", lang::terminal::change_it()),
                    ("↑ ↓", lang::terminal::move_it()),
                    ("esc", lang::terminal::back()),
                ]
            }
        }
        Some(Has::Words(_)) => {
            const {
                &[
                    ("↩", lang::terminal::change_it()),
                    ("↑ ↓", lang::terminal::move_it()),
                    ("esc", lang::terminal::back()),
                ]
            }
        }
        Some(Has::Button(_)) if app.template_chosen().is_some() => {
            const {
                &[
                    ("↩", lang::terminal::open()),
                    (".", lang::terminal::menu()),
                    ("↑ ↓", lang::terminal::move_it()),
                    ("esc", lang::terminal::back()),
                ]
            }
        }
        Some(Has::Button(_)) => {
            const {
                &[
                    ("↩", lang::terminal::do_it()),
                    ("↑ ↓", lang::terminal::move_it()),
                    ("esc", lang::terminal::back()),
                ]
            }
        }
        _ => {
            const {
                &[
                    ("↑ ↓", lang::terminal::move_it()),
                    ("esc", lang::terminal::back()),
                ]
            }
        }
    }
}

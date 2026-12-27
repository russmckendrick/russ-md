//! A box with a few things in it to fill in (the design document, section 7.24).

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use russmd_core::lang;

use super::{choose, cut_to, inside, line_end, put, raise, row, rule, wrapped};
use crate::look::Look;
use crate::notes::clean;
use crate::tui::app::{App, Field, Holds, Spot, Tint};

const WIDTH: u16 = 66;
/// The names of the fields are in a column of their own.
const NAMES: u16 = 24;

pub(super) fn form(app: &mut App, frame: &mut Frame<'_>, area: Rect) {
    let look = app.look.clone();
    let Some(form) = &mut app.form else {
        return;
    };
    let width = WIDTH.min(area.width);
    // What is said over the fields has a blank line under it.
    let mut above: Vec<Line<'static>> = Vec::new();
    for said in &form.above {
        let style = if said.warns { look.overdue } else { look.muted };
        let room = usize::from(width).saturating_sub(5);
        above.extend(wrapped(&[(clean(&said.text), style)], room));
    }
    if !above.is_empty() {
        above.push(Line::default());
    }
    let tall: Vec<usize> = form
        .fields
        .iter()
        .map(|field| usize::from(field.rows()))
        .collect();
    let all: usize = tall.iter().sum();
    let height = u16::try_from(above.len() + all + 4)
        .unwrap_or(u16::MAX)
        .min(area.height);
    let over = Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    };
    let title = cut_to(&clean(&form.title), usize::from(width).saturating_sub(6));
    let title = Line::styled(format!(" {title} "), look.strong);
    let page = raise(
        frame,
        over,
        &look,
        Box::new(move |block| block.title(title)),
    );
    let mut spots = vec![(over, Spot::Over)];
    // In a low window what `↩` does goes before a field does, and what is said over the fields
    // before that.
    let fits = usize::from(page.height.saturating_sub(2)).max(1);
    above.truncate(fits.saturating_sub(all));
    let from = above.len();
    for (at, line) in above.into_iter().enumerate() {
        put(frame, inside(row(page, at)), line);
    }
    let fits = fits - from;
    form.top = form.top.min(form.at);
    while form.top < form.at && tall[form.top..=form.at].iter().sum::<usize>() > fits {
        form.top += 1;
    }
    let names = NAMES.min(page.width / 2);
    let mut at = from;
    for (nth, field) in form.fields.iter().enumerate().skip(form.top) {
        let left = (from + fits).saturating_sub(at);
        if left == 0 {
            break;
        }
        let place = Rect {
            height: u16::try_from(tall[nth].min(left)).unwrap_or(1),
            ..row(page, at)
        };
        at += tall[nth];
        let is_on = nth == form.at;
        // First the tint, so that the caret can be seen on it.
        if is_on {
            for line in 0..usize::from(place.height) {
                choose(frame, row(place, line), true, look.chosen, &look);
            }
        }
        draw_field(field, frame, place, names, is_on, &look);
        spots.push((place, Spot::Field(nth)));
    }
    let foot = usize::from(page.height).saturating_sub(1);
    if foot > from + fits {
        rule(frame, row(page, foot - 1), &look);
    }
    if foot >= from + fits.min(all) {
        let button = format!("↩ {}", lang::common::save());
        let end = line_end(inside(row(page, foot)), &button);
        put(frame, end, Line::styled(button, look.strong));
        spots.push((end, Spot::KeepForm));
    }
    app.spots.extend(spots);
}

fn draw_field(
    field: &Field,
    frame: &mut Frame<'_>,
    place: Rect,
    names: u16,
    is_on: bool,
    look: &Look,
) {
    let line = inside(row(place, 0));
    let name = Rect {
        width: names.min(line.width),
        ..line
    };
    let value = Rect {
        x: line.x + name.width,
        width: line.width - name.width,
        ..line
    };
    let room = usize::from(value.width);
    let named = cut_to(field.name, usize::from(name.width).saturating_sub(1));
    put(frame, name, Line::styled(named, look.secondary));
    match &field.holds {
        Holds::Text { input, hint, .. } if input.is_empty() && !is_on => {
            put(frame, value, Line::styled(cut_to(hint, room), look.muted));
        }
        Holds::Text { input, .. } if field.rows() > 1 => {
            let size = (room, usize::from(place.height));
            for (at, text) in input.draw_lines(size, is_on, look).into_iter().enumerate() {
                let under = Rect {
                    y: value.y + u16::try_from(at).unwrap_or(0),
                    ..value
                };
                put(frame, under, text);
            }
        }
        Holds::Text { input, .. } if is_on => {
            put(frame, value, Line::from(input.draw(room, look)));
        }
        Holds::Text { .. } => {
            put(frame, value, Line::raw(cut_to(&clean(&field.said()), room)));
        }
        Holds::One { .. } | Holds::Icon(_) => {
            let mut spans: Vec<Span<'_>> = field
                .tint()
                .map(|tint| Span::styled("■ ", ink(tint, look)))
                .into_iter()
                .collect();
            let used: usize = spans.iter().map(Span::width).sum();
            let said = cut_to(&clean(&field.said()), room.saturating_sub(used + 2));
            spans.push(Span::raw(said));
            put(frame, value, Line::from(spans));
            put(frame, line_end(value, "▸"), Line::styled("▸", look.muted));
        }
    }
}

/// A folder with no colour of its own has the accent, as in the sidebar.
pub(super) fn ink(tint: Tint, look: &Look) -> Style {
    match tint {
        Tint::Icon(colour) => colour.map_or(look.accent, |colour| look.ink(colour)),
        Tint::Pen(highlight) => look.pen(highlight),
    }
}

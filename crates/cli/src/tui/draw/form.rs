//! A box with a few things in it to fill in (the design document, section 7.24).

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use russmd_core::lang;

use super::{choose, cut_to, inside, kept_in_view, line_end, put, raise, row, rule};
use crate::look::Look;
use crate::notes::clean;
use crate::tui::app::{App, Holds, Spot, Tint};

const WIDTH: u16 = 66;
/// The names of the fields are in a column of their own.
const NAMES: u16 = 24;

pub(super) fn form(app: &mut App, frame: &mut Frame<'_>, area: Rect) {
    let look = app.look.clone();
    let Some(form) = &mut app.form else {
        return;
    };
    let count = form.fields.len();
    let width = WIDTH.min(area.width);
    let height = u16::try_from(count + 4)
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
    // In a low window what `↩` does goes before a field does.
    let fits = usize::from(page.height.saturating_sub(2)).max(1);
    form.top = kept_in_view(form.top, form.at, fits, count);
    let names = NAMES.min(page.width / 2);
    for (nth, field) in form.fields.iter().enumerate().skip(form.top).take(fits) {
        let place = row(page, nth - form.top);
        let line = inside(place);
        let is_on = nth == form.at;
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
            Holds::Text { input, .. } if is_on => {
                put(frame, value, Line::from(input.draw(room, &look)));
            }
            Holds::Text { input, hint } if input.is_empty() => {
                put(frame, value, Line::styled(cut_to(hint, room), look.muted));
            }
            Holds::Text { .. } => {
                put(frame, value, Line::raw(cut_to(&clean(&field.said()), room)));
            }
            Holds::One { .. } | Holds::Icon(_) => {
                let mut spans: Vec<Span<'_>> = field
                    .tint()
                    .map(|tint| Span::styled("■ ", ink(tint, &look)))
                    .into_iter()
                    .collect();
                let used: usize = spans.iter().map(Span::width).sum();
                let said = cut_to(&clean(&field.said()), room.saturating_sub(used + 2));
                spans.push(Span::raw(said));
                put(frame, value, Line::from(spans));
                put(frame, line_end(value, "▸"), Line::styled("▸", look.muted));
            }
        }
        if is_on {
            choose(frame, place, true, look.chosen, &look);
        }
        spots.push((place, Spot::Field(nth)));
    }
    let foot = usize::from(page.height).saturating_sub(1);
    if foot > fits {
        rule(frame, row(page, foot - 1), &look);
    }
    if foot >= fits.min(count) {
        let button = format!("↩ {}", lang::common::save());
        let end = line_end(inside(row(page, foot)), &button);
        put(frame, end, Line::styled(button, look.strong));
        spots.push((end, Spot::KeepForm));
    }
    app.spots.extend(spots);
}

/// A folder with no colour of its own has the accent, as in the sidebar.
pub(super) fn ink(tint: Tint, look: &Look) -> Style {
    match tint {
        Tint::Icon(colour) => colour.map_or(look.accent, |colour| look.ink(colour)),
        Tint::Pen(highlight) => look.pen(highlight),
    }
}

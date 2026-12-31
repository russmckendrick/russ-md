//! The box that offers a few things: a chooser in the middle of the page, with a line to type
//! in, the menu of a thing beside it, and a question (the design document, section 7.24).

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use unicode_width::UnicodeWidthStr;

use super::form::ink;
use super::{boxed, choose, cut_to, inside, kept_in_view, line_end, put, raise, row, say, wrapped};
use crate::notes::clean;
use crate::tui::app::{App, Picker, Spot};

/// How wide a chooser and a question are.
const WIDTH: u16 = 46;
/// The most that is offered at once under a line to type in.
const MOST: usize = 12;
/// What a row has at its sides: the border, and a cell or two inside it.
const SIDES: usize = 5;

pub(super) fn picker(app: &mut App, frame: &mut Frame<'_>, area: Rect) {
    let look = app.look.clone();
    let Some(picker) = &mut app.picker else {
        return;
    };
    let has_field = picker.has_field();
    let width = if has_field || !picker.detail.is_empty() {
        WIDTH
    } else {
        width_of_menu(picker)
    }
    .min(area.width);
    // A question is said whole, however long the name in it is. Over a line to type in there
    // is as much of it as leaves room for that and for one that is offered.
    let mut words = Vec::new();
    if !picker.detail.is_empty() {
        let room = usize::from(width).saturating_sub(SIDES);
        words = wrapped(&[(clean(&picker.title), look.strong)], room);
        for line in picker.detail.split('\n') {
            words.extend(wrapped(&[(clean(line), look.secondary)], room));
        }
        words.push(Line::default());
        if has_field {
            words.truncate(usize::from(area.height).saturating_sub(4));
        }
    }
    let over_offers = words.len() + usize::from(has_field);
    let room = usize::from(area.height)
        .saturating_sub(over_offers + 3)
        .max(1);
    // As tall as it is with nothing typed, or the box would jump about under the typing.
    let fits = if has_field {
        picker.all.clamp(1, MOST).min(room)
    } else {
        picker.all.min(room)
    };
    let height = u16::try_from(fits + over_offers + 2)
        .unwrap_or(area.height)
        .min(area.height);
    let middle = Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    };
    let name = clean(&picker.title);
    let titled = picker.detail.is_empty() && !name.is_empty();
    let title = format!(" {} ", cut_to(&name, usize::from(width).saturating_sub(6)));
    let title = Line::styled(title, look.strong);
    let dress: super::Dress<'_> =
        Box::new(move |block| if titled { block.title(title) } else { block });
    let (over, page) = match picker.near {
        // A menu leaves the page as it is, so that what it is of can be seen.
        Some(near) => {
            let over = beside(near, middle, area);
            (over, boxed(frame, over, &look, dress))
        }
        None => (middle, raise(frame, middle, &look, dress)),
    };
    let mut spots = vec![(over, Spot::Over)];
    let mut at = 0;
    for line in words {
        put(frame, inside(row(page, at)), line);
        at += 1;
    }
    if has_field {
        let field = inside(row(page, at));
        let mut spans = picker.input.draw(usize::from(field.width), &look);
        if picker.input.is_empty() {
            spans.push(Span::styled(format!(" {}", picker.hint()), look.muted));
        }
        put(frame, field, Line::from(spans));
        at += 1;
    }
    let used = u16::try_from(at).unwrap_or(page.height).min(page.height);
    let offers = Rect {
        y: page.y + used,
        height: page.height - used,
        ..page
    };
    let fits = usize::from(offers.height);
    let at = picker.at.min(picker.offers.len());
    let at = if at < picker.offers.len() { at } else { 0 };
    picker.top = kept_in_view(picker.top, at, fits, picker.offers.len());
    if picker.offers.is_empty() {
        say(frame, inside(offers), picker.none(), &look);
    }
    let listed = picker.offers.iter().enumerate();
    for (nth, offer) in listed.skip(picker.top).take(fits) {
        let place = row(offers, nth - picker.top);
        if offer.is_rule() {
            super::rule(frame, place, &look);
            continue;
        }
        let line = inside(place);
        // The name has the room it needs, and what is said of it has what is left.
        let (tick, mark) = offer.marks();
        let name = cut_to(&clean(&offer.name), usize::from(line.width));
        let used = tick.width() + mark.width() + name.width() + 2;
        let room = usize::from(line.width).saturating_sub(used);
        let about = cut_to(&clean(&offer.about), room);
        let style = if offer.is_off { look.muted } else { look.text };
        let tint = offer.tint.map_or(style, |tint| ink(tint, &look));
        let spans = vec![
            Span::styled(tick, style),
            Span::styled(mark, tint),
            Span::styled(name, style),
        ];
        put(frame, line, Line::from(spans));
        put(
            frame,
            line_end(line, &about),
            Line::styled(about, look.muted),
        );
        if offer.is_off {
            continue;
        }
        if nth == picker.at {
            choose(frame, place, true, look.chosen, &look);
        }
        spots.push((place, Spot::Offer(nth)));
    }
    app.spots.extend(spots);
}

/// As wide as the longest name in a menu, with the key at its right.
fn width_of_menu(picker: &Picker) -> u16 {
    let wide = |name: &str, about: &str, marks: usize| {
        let about = if about.is_empty() {
            0
        } else {
            about.width() + 3
        };
        marks + name.width() + about + SIDES
    };
    let offers = picker.offers.iter();
    let widest = offers.map(|offer| {
        let (tick, mark) = offer.marks();
        wide(&offer.name, &offer.about, tick.width() + mark.width())
    });
    // A menu that asks something has its name on its border, with a corner at either end.
    let title = clean(&picker.title).width() + 6;
    let widest = widest.max().max(Some(title));
    u16::try_from(widest.unwrap_or(0))
        .unwrap_or(WIDTH)
        .clamp(20, WIDTH)
}

/// Under what a menu is of, and over it where there is no room.
fn beside(near: Rect, menu: Rect, area: Rect) -> Rect {
    let (width, height) = (menu.width, menu.height);
    let under = near.bottom();
    let y = if under + height <= area.bottom() {
        under
    } else {
        near.y.saturating_sub(height).max(area.y)
    };
    // A row is set in, so that the bar at its edge is not under the menu.
    let set_in = if near.width > 1 { 2 } else { 0 };
    Rect {
        x: (near.x + set_in).min(area.right().saturating_sub(width)),
        y: y.min(area.bottom().saturating_sub(height)),
        width,
        height,
    }
}

//! The bar and the list that come up over the text of a note while it is written in (the
//! design document, section 7.24).

use std::borrow::Cow;
use std::ops::Range;

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Clear;
use russmd_core::lang;
use unicode_width::UnicodeWidthStr;

use super::{boxed, choose, cut_to, inside, kept_in_view, line_end, put, row};
use crate::look::Look;
use crate::tui::editor::{Editor, Face, Part};

/// The most of the list that is in view, and how wide it is.
const MOST: usize = 8;
const WIDTH: u16 = 42;
/// How wide a line for an address is, and the key of a format with the spaces round it.
const ADDRESS: u16 = 44;
const KEY: u16 = 4;

/// Draws what is up, over the text that was drawn in `page`.
pub(super) fn over_text(editor: &mut Editor, frame: &mut Frame<'_>, page: Rect, look: &Look) {
    editor.draw_anew();
    if let Some(slash) = editor.slash_at() {
        list(editor, slash, frame, page, look);
    } else if let Some(at) = editor.over.asking.as_ref().map(|asking| asking.at.clone()) {
        address(editor, &at, frame, page, look);
    } else if let Some(selection) = editor.formattable() {
        bar(editor, &selection, frame, page, look);
    }
}

/// Where something `width` across and `height` lines high goes for what is selected: over the
/// line that it begins on. At the top of the page there is no room over it, and it goes under
/// the selection then, if the end of that is in view.
fn beside(
    editor: &Editor,
    selection: &Range<usize>,
    (width, height): (u16, u16),
    page: Rect,
) -> Option<Rect> {
    let from = editor.over_at(page, selection.start)?;
    let y = if from.y >= page.y + height {
        from.y - height
    } else {
        match editor.over_at(page, selection.end) {
            Some(last) if last.y + height < page.bottom() => last.y + 1,
            _ => page.y,
        }
    };
    Some(Rect {
        x: from.x.min(page.right().saturating_sub(width)),
        y,
        width,
        height: height.min(page.bottom().saturating_sub(y)),
    })
}

/// Clears a place for the bar, on a tone of its own.
fn lay(editor: &mut Editor, frame: &mut Frame<'_>, at: Rect, look: &Look) {
    frame.render_widget(Clear, at);
    let style = if look.tokens.is_some() {
        look.text.patch(look.raised)
    } else {
        look.chosen
    };
    frame.buffer_mut().set_style(at, style);
    editor.drew(at, Part::Rest);
}

/// Where a link goes, while it is typed: a line in the bar's place.
fn address(editor: &mut Editor, at: &Range<usize>, frame: &mut Frame<'_>, page: Rect, look: &Look) {
    let Some(bar) = beside(editor, at, (ADDRESS.min(page.width), 1), page) else {
        return;
    };
    lay(editor, frame, bar, look);
    let Some(asking) = &editor.over.asking else {
        return;
    };
    let line = inside(bar);
    let label = format!("{}  ", lang::common::link());
    let room = usize::from(line.width).saturating_sub(label.width());
    let mut spans = vec![Span::styled(label, look.strong)];
    spans.extend(asking.input.draw(room, look));
    if asking.input.is_empty() {
        // What `↩` does with nothing typed.
        let empty = if asking.is_link {
            lang::common::remove_link()
        } else {
            lang::editing::web_address_or_note()
        };
        spans.push(Span::styled(
            cut_to(&format!(" {empty}"), room.saturating_sub(1)),
            look.muted,
        ));
    }
    put(frame, line, Line::from(spans));
}

/// The bar. It is one line where the page is wide enough for it, and otherwise what is done to
/// words is on one and what is done to lines is on the next.
fn bar(
    editor: &mut Editor,
    selection: &Range<usize>,
    frame: &mut Frame<'_>,
    page: Rect,
    look: &Look,
) {
    let state = editor.formats(selection);
    let faces = Face::ALL
        .into_iter()
        .filter(|format| state.lines || !format.is_of_lines())
        .map(|format| (format, format.face(&state)));
    let wide = |faces: &[(Face, Cow<'_, str>)]| -> u16 {
        faces.iter().map(|(_, face)| width(face) + KEY).sum()
    };
    let all: Vec<_> = faces.collect();
    let rows = if wide(&all) <= page.width {
        vec![all]
    } else {
        let (lines, words) = all.into_iter().partition(|(face, _)| face.is_of_lines());
        let rows: [Vec<_>; 2] = [words, lines];
        rows.into_iter().filter(|row| !row.is_empty()).collect()
    };
    let across = rows.iter().map(|row| wide(row)).max().unwrap_or(0);
    let size = (
        across.min(page.width),
        u16::try_from(rows.len()).unwrap_or(1),
    );
    let Some(bar) = beside(editor, selection, size, page) else {
        return;
    };
    lay(editor, frame, bar, look);
    let on = if look.tokens.is_some() {
        look.chosen_place
    } else {
        Style::new().remove_modifier(Modifier::REVERSED)
    };
    for (faces, y) in rows.into_iter().zip(bar.y..bar.bottom()) {
        let mut x = bar.x;
        for (format, face) in faces {
            let part = Rect {
                x,
                y,
                width: width(&face) + KEY,
                height: 1,
            };
            // As many as fit whole.
            if part.right() > bar.right() {
                break;
            }
            x = part.right();
            if format.is_on(&state) {
                frame.buffer_mut().set_style(part, on);
            }
            let line = Line::from(vec![
                Span::styled(format!(" {} ", format.key()), look.muted),
                Span::styled(face, dressed(format)),
            ]);
            put(frame, part, line);
            editor.drew(part, Part::Format(format));
        }
    }
}

/// What a format does is seen on its own face.
fn dressed(format: Face) -> Style {
    let plain = Style::new();
    match format {
        Face::Bold => plain.add_modifier(Modifier::BOLD),
        Face::Italic => plain.add_modifier(Modifier::ITALIC),
        Face::Strike => plain.add_modifier(Modifier::CROSSED_OUT),
        Face::Link => plain.add_modifier(Modifier::UNDERLINED),
        Face::Heading => plain.add_modifier(Modifier::BOLD),
        _ => plain,
    }
}

/// The list is under the slash, or over it where there is more room.
fn list(editor: &mut Editor, slash: usize, frame: &mut Frame<'_>, page: Rect, look: &Look) {
    let when = editor.when();
    let Some(at) = editor.over_at(page, slash) else {
        return;
    };
    let Some(offered) = &mut editor.over.offered else {
        return;
    };
    let under = page.bottom().saturating_sub(at.y + 1);
    let above = at.y - page.y;
    let wanted = u16::try_from(offered.all.len().min(MOST) + 2).unwrap_or(u16::MAX);
    let is_under = under >= wanted || under >= above;
    let height = wanted.min(if is_under { under } else { above });
    let width = WIDTH.min(page.width);
    if height < 3 {
        return;
    }
    let over = Rect {
        x: at.x.min(page.right().saturating_sub(width)),
        y: if is_under { at.y + 1 } else { at.y - height },
        width,
        height,
    };
    let inner = boxed(frame, over, look, Box::new(|block| block));
    let fits = usize::from(inner.height);
    offered.top = kept_in_view(offered.top, offered.at, fits, offered.all.len());
    let mut parts = vec![(over, Part::Rest)];
    for (nth, insertion) in offered.all.iter().enumerate().skip(offered.top).take(fits) {
        let place = row(inner, nth - offered.top);
        let line = inside(place);
        let name = cut_to(&insertion.name(), usize::from(line.width));
        let room = usize::from(line.width).saturating_sub(name.width() + 2);
        let hint = cut_to(&insertion.hint(when), room);
        put(frame, line, Line::raw(name));
        put(frame, line_end(line, &hint), Line::styled(hint, look.muted));
        if nth == offered.at {
            choose(frame, place, true, look.chosen, look);
        }
        parts.push((place, Part::Offer(nth)));
    }
    for (area, part) in parts {
        editor.drew(area, part);
    }
}

fn width(text: &str) -> u16 {
    u16::try_from(text.width()).unwrap_or(u16::MAX)
}

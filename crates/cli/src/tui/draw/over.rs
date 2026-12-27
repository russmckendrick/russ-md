//! The bar and the list that come up over the text of a note while it is written in (the
//! design document, section 7.24).

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Clear;
use unicode_width::UnicodeWidthStr;

use super::{boxed, choose, cut_to, inside, kept_in_view, line_end, put, row};
use crate::look::Look;
use crate::tui::editor::{Editor, Face, Part};

/// The most of the list that is in view, and how wide it is.
const MOST: usize = 8;
const WIDTH: u16 = 42;

/// Draws what is up, over the text that was drawn in `page`.
pub(super) fn over_text(editor: &mut Editor, frame: &mut Frame<'_>, page: Rect, look: &Look) {
    editor.draw_anew();
    if let Some(slash) = editor.slash_at() {
        list(editor, slash, frame, page, look);
    } else if let Some(selection) = editor.formattable() {
        bar(editor, selection.start, selection.end, frame, page, look);
    }
}

/// The bar is one line, over the one that the selection begins on.
fn bar(
    editor: &mut Editor,
    start: usize,
    end: usize,
    frame: &mut Frame<'_>,
    page: Rect,
    look: &Look,
) {
    let (Some(from), last) = (editor.over_at(page, start), editor.over_at(page, end)) else {
        return;
    };
    // At the top of the page there is no line over it. It goes under the selection then, if
    // the end of that is in view.
    let y = if from.y > page.y {
        from.y - 1
    } else {
        match last {
            Some(last) if last.y + 1 < page.bottom() => last.y + 1,
            _ => page.y,
        }
    };
    let faces: Vec<(Face, u16)> = Face::ALL
        .into_iter()
        .map(|format| {
            (
                format,
                width(&format!(" {} {} ", format.key(), format.face())),
            )
        })
        .collect();
    // As many as fit whole.
    let mut wide = 0;
    let fit: Vec<(Face, u16)> = faces
        .into_iter()
        .take_while(|(_, face)| {
            wide += face;
            wide <= page.width
        })
        .collect();
    let wide: u16 = fit.iter().map(|(_, face)| face).sum();
    let bar = Rect {
        x: from.x.min(page.right().saturating_sub(wide)),
        y,
        width: wide,
        height: 1,
    };
    frame.render_widget(Clear, bar);
    let style = if look.tokens.is_some() {
        look.text.patch(look.raised)
    } else {
        look.chosen
    };
    frame.buffer_mut().set_style(bar, style);
    editor.drew(bar, Part::Rest);
    let mut x = bar.x;
    for (format, face) in fit {
        let part = Rect {
            x,
            width: face,
            ..bar
        };
        x += face;
        let line = Line::from(vec![
            Span::styled(format!(" {} ", format.key()), look.muted),
            Span::styled(format.face(), dressed(format)),
        ]);
        put(frame, part, line);
        editor.drew(part, Part::Format(format));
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
        Face::Highlight | Face::Code | Face::Task => plain,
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

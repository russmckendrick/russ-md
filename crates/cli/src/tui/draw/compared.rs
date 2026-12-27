//! The lines of a comparison (`core::compared`): what was added and what was taken away, each
//! drawn for what it is, with the words that differ in the colour of the change.

use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use russmd_core::callout::Callout;
use russmd_core::compare::Kind;
use russmd_core::compared::{Drawn, Look as Marks, Shape};

use super::wrapped;
use crate::look::Look;
use crate::notes::clean;

/// One line of a comparison, in as many as it takes at this width.
pub(super) fn compared(line: &Drawn, width: usize, look: &Look) -> Vec<Line<'static>> {
    let (mark, ink) = match line.kind {
        Kind::Same => ("  ", look.secondary),
        Kind::Added => ("+ ", look.callout(Callout::Tip)),
        Kind::Removed => ("− ", look.callout(Callout::Caution)),
    };
    let base = match line.shape {
        Shape::Task { done: true, .. } if line.kind != Kind::Removed => look.muted,
        Shape::Quote => look.secondary,
        Shape::Heading(_) => look.strong,
        _ if line.kind == Kind::Same => look.secondary,
        _ => look.text,
    };
    let before = match line.shape {
        Shape::Task { depth, done } => {
            let depth = usize::from(depth);
            let drawn = if done { "☑ " } else { "☐ " };
            format!("{}{drawn}", "  ".repeat(depth))
        }
        Shape::Item(depth) => {
            let bullet = line.bullet.as_deref().unwrap_or_default();
            format!("{}{} ", "  ".repeat(usize::from(depth)), clean(bullet))
        }
        _ => String::new(),
    };
    let mut pieces = vec![(before, look.muted)];
    let mut from = 0;
    for (range, marks) in &line.looks {
        let (Some(plain), Some(marked)) = (
            line.text.get(from..range.start),
            line.text.get(range.clone()),
        ) else {
            continue;
        };
        pieces.push((clean(plain), base));
        pieces.push((clean(marked), dressed(base, *marks, ink, look)));
        from = range.end;
    }
    pieces.push((clean(line.text.get(from..).unwrap_or_default()), base));
    let mut lines = wrapped(&pieces, width.saturating_sub(2));
    for (nth, line) in lines.iter_mut().enumerate() {
        let mark = if nth == 0 { mark } else { "  " };
        line.spans.insert(0, Span::styled(mark, ink));
    }
    lines
}

fn dressed(base: Style, marks: Marks, change: Style, look: &Look) -> Style {
    let mut style = base;
    let mut patch = |wanted: bool, with: Style| {
        if wanted {
            style = style.patch(with);
        }
    };
    let only = Style::new();
    patch(marks.link, look.link);
    patch(marks.code, look.code);
    patch(marks.highlight, look.highlight);
    patch(marks.bold, only.add_modifier(Modifier::BOLD));
    patch(marks.italic, only.add_modifier(Modifier::ITALIC));
    patch(marks.strike, only.add_modifier(Modifier::CROSSED_OUT));
    patch(
        marks.marked,
        change.add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
    );
    style
}

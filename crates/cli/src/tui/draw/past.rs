//! An earlier version of a note: the lines it changed, in note info, and the whole note with
//! what differs marked, in the place of the note (the design document, sections 7.21 and
//! 7.24).

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use russmd_core::callout::Callout;
use russmd_core::compare::{Kind, Piece};
use russmd_core::compared::{Drawn, Shape};
use russmd_core::lang;
use russmd_core::past;
use russmd_core::timeline;
use unicode_width::UnicodeWidthStr;

use super::compared::compared;
use super::{cut_spans, heading, inside, line_end, put, row, thumb, width_of, wrapped};
use crate::look::Look;
use crate::notes::clean;
use crate::tui::app::{App, Do, Sheet, Spot};

/// The lines kept over the first that differs when a comparison is opened.
const OVER_FIRST: usize = 3;

pub(super) fn added(look: &Look) -> Style {
    look.callout(Callout::Tip)
}

pub(super) fn removed(look: &Look) -> Style {
    look.callout(Callout::Caution)
}

/// How many lines were added and taken away: `+3 −1`.
pub(super) fn figures((added, removed): (usize, usize)) -> String {
    format!("+{added} −{removed}")
}

/// Draws names that can be clicked from the left of a line, with the one that is on marked,
/// and gives back how wide they are.
pub(super) fn buttons(
    app: &mut App,
    frame: &mut Frame<'_>,
    line: Rect,
    all: &[(&str, Do, bool)],
    look: &Look,
) -> u16 {
    let mut from = 0;
    for (name, command, on) in all {
        let name = format!(" {name} ");
        let width = u16::try_from(name.width()).unwrap_or(0);
        if from + width > line.width {
            break;
        }
        let area = Rect {
            x: line.x + from,
            width,
            ..line
        };
        let style = if *on { look.strong } else { look.secondary };
        put(frame, area, Line::styled(name, style));
        if *on {
            frame.buffer_mut().set_style(area, look.chosen);
        }
        app.drew(area, Spot::Do(command.clone()));
        from += width + 1;
    }
    from.saturating_sub(1)
}

/// The same at the right of a line, each with a ground of its own.
fn buttons_at_end(
    app: &mut App,
    frame: &mut Frame<'_>,
    line: Rect,
    all: &[(&str, Do, bool)],
    look: &Look,
) -> u16 {
    let wide: usize = all.iter().map(|(name, ..)| name.width() + 3).sum();
    let wide = u16::try_from(wide.saturating_sub(1)).unwrap_or(0);
    if wide > line.width {
        return 0;
    }
    let area = Rect {
        x: line.right() - wide,
        width: wide,
        ..line
    };
    buttons(app, frame, area, all, look)
}

/// What a comparison can be of.
fn since(app: &App) -> [(&'static str, Do, bool); 2] {
    let since = app.past.is_since();
    [
        (lang::history::this_change(), Do::SinceThen(false), !since),
        (lang::history::since_then(), Do::SinceThen(true), since),
    ]
}

/// A line of a comparison, in as many as it takes. `blanks` draws a blank one that differs
/// with its mark.
fn lines_of(line: &Drawn, width: usize, blanks: bool, look: &Look) -> Vec<Line<'static>> {
    if line.shape == Shape::Blank && !(blanks && line.kind != Kind::Same) {
        return vec![Line::default()];
    }
    compared(line, width, look)
}

/// Puts one of them on the page, with a wash behind what was added or taken away.
fn put_line(frame: &mut Frame<'_>, area: Rect, kind: Kind, line: Line<'static>, look: &Look) {
    put(frame, area, line);
    let wash = match kind {
        Kind::Same => None,
        Kind::Added => look.wash(Callout::Tip),
        Kind::Removed => look.wash(Callout::Caution),
    };
    if let Some(wash) = wash {
        frame.buffer_mut().set_style(area, wash);
    }
}

/// The panel while a version is chosen: whose change it was, the lines that differ and what
/// can be done with it.
pub(super) fn version(app: &mut App, frame: &mut Frame<'_>, page: Rect, look: &Look) {
    let Some(change) = app.past.change() else {
        return;
    };
    let (said, when) = (
        timeline::said_shortly(change.by),
        past::when_of(change.at, app.today),
    );
    let line = Rect {
        x: page.x + 1,
        width: page.width.saturating_sub(2),
        ..row(page, 0)
    };
    let name = vec![
        Span::styled("‹ ", look.secondary),
        Span::styled(clean(&said), look.strong),
        Span::styled(format!("  {when}"), look.muted),
    ];
    let room = usize::from(line.width).saturating_sub(2);
    put(frame, line, cut_spans(name, room));
    app.drew(line, Spot::Do(Do::BackToVersions));
    let cross = line_end(line, "✕");
    put(frame, cross, Line::styled("✕", look.muted));
    app.drew(cross, Spot::Do(Do::NoteInfo));

    let line = Rect {
        y: line.y + 1,
        ..line
    };
    let switch = since(app);
    buttons(app, frame, line, &switch, look);
    let foot = Rect {
        y: page.bottom().saturating_sub(1),
        ..line
    };
    let (rule_over, rule_under) = (row(page, 2), row(page, usize::from(page.height) - 2));
    super::rule(frame, rule_over, look);
    super::rule(frame, rule_under, look);
    let used = buttons(
        app,
        frame,
        foot,
        &[
            (lang::common::restore(), Do::RestoreVersion, false),
            (lang::common::copy(), Do::CopyVersion, false),
        ],
        look,
    );
    let rest = Rect {
        x: foot.x + used + 1,
        width: foot.width.saturating_sub(used + 1),
        ..foot
    };
    let open = [(lang::history::open_comparison(), Do::OpenComparison, false)];
    buttons_at_end(app, frame, rest, &open, look);

    let area = Rect {
        y: page.y + 3,
        height: page.height.saturating_sub(5),
        ..page
    };
    let Some(shown) = app.past.ready() else {
        return;
    };
    let counts = figures(shown.counts);
    let at = line_end(line, &counts);
    if let Some((more, fewer)) = counts.split_once(' ') {
        let spans = vec![
            Span::styled(more.to_owned(), added(look)),
            Span::raw(" "),
            Span::styled(fewer.to_owned(), removed(look)),
        ];
        put(frame, at, Line::from(spans));
    }
    if shown.pieces.is_empty() {
        let none = lang::history::no_lines_differ();
        let none = Line::styled(none, look.muted).centered();
        return put(frame, row(area, usize::from(area.height) / 2), none);
    }
    let width = usize::from(area.width).saturating_sub(2);
    let mut lines = Vec::new();
    for piece in &shown.pieces {
        match piece {
            Piece::Gap(count) => {
                let said = format!("  {}", lang::history::unchanged_lines(*count));
                lines.push((Kind::Same, Line::styled(said, look.muted)));
            }
            Piece::Line(at) => {
                let line = &shown.lines[*at];
                let drawn = lines_of(line, width, true, look);
                lines.extend(drawn.into_iter().map(|drawn| (line.kind, drawn)));
            }
        }
    }
    let (all, height) = (lines.len(), usize::from(area.height));
    let top = app.past.top.min(all.saturating_sub(height));
    for (at, (kind, line)) in lines.into_iter().skip(top).take(height).enumerate() {
        let area = Rect {
            x: area.x + 1,
            width: area.width.saturating_sub(2),
            ..row(area, at)
        };
        put_line(frame, area, kind, line, look);
    }
    thumb(frame, area, top, all, look);
    app.past.top = top;
}

/// The whole note with what differs marked, in the place of the note: `page` is where the
/// note is, in `column`.
pub(super) fn comparison(
    app: &mut App,
    frame: &mut Frame<'_>,
    column: Rect,
    page: Rect,
    look: &Look,
) {
    let conflict = app.past.copy().is_some();
    let counts = app.past.ready().map(|shown| shown.counts);
    let change = app.past.change();
    let (title, detail) = match &change {
        _ if conflict => (
            lang::history::two_versions_of_this_note().to_owned(),
            String::new(),
        ),
        Some(change) => past::headline(change, counts, app.today),
        None => (String::new(), String::new()),
    };
    let line = inside(row(column, 0));
    let used = if conflict {
        0
    } else {
        let switch = since(app);
        buttons_at_end(app, frame, line, &switch, look)
    };
    let room = usize::from(line.width.saturating_sub(used + 1));
    let name = cut_spans(vec![Span::styled(clean(&title), look.strong)], room);
    heading(frame, column, name, "", look);

    // What it says of itself is over the lines, with what can be done beside it.
    let about = Rect {
        width: u16::try_from(width_of(page)).unwrap_or(page.width),
        ..page
    };
    let actions: [(&str, Do, bool); 2] = if conflict {
        [
            (lang::common::keep_this_note(), Do::KeepThisNote, false),
            (lang::common::use_my_version(), Do::UseMyVersion, false),
        ]
    } else {
        [
            (lang::common::copy(), Do::CopyVersion, false),
            (lang::common::restore(), Do::RestoreVersion, false),
        ]
    };
    let used = buttons_at_end(app, frame, row(about, 0), &actions, look);
    let room = usize::from(about.width.saturating_sub(used + 2));
    let said = if conflict {
        let (mine, theirs) = (
            lang::history::only_in_your_version(),
            lang::history::only_in_this_note(),
        );
        let mut first = vec![
            Span::styled("− ", removed(look)),
            Span::styled(theirs, look.secondary),
        ];
        let second = [
            Span::styled("+ ", added(look)),
            Span::styled(mine, look.secondary),
        ];
        if theirs.width() + mine.width() + 7 > room {
            vec![Line::from(first), Line::from_iter(second)]
        } else {
            first.push(Span::raw("   "));
            first.extend(second);
            vec![Line::from(first)]
        }
    } else {
        wrapped(&[(detail, look.secondary)], room)
    };
    let over = said.len() + 1;
    for (at, line) in said.into_iter().enumerate() {
        let area = Rect {
            width: u16::try_from(room).unwrap_or(about.width),
            ..row(about, at)
        };
        put(frame, area, line);
    }
    let over = u16::try_from(over).unwrap_or(0).min(page.height);
    let area = Rect {
        y: page.y + over,
        height: page.height - over,
        ..page
    };
    let width = width_of(page);
    let Some(shown) = app.past.ready() else {
        return;
    };
    let laid = app.past.sheet.as_ref();
    if laid.is_none_or(|sheet| sheet.width != width) {
        let mut sheet = Sheet {
            width,
            lines: Vec::new(),
            starts: Vec::new(),
        };
        for line in &shown.lines {
            sheet.starts.push(sheet.lines.len());
            let drawn = lines_of(line, width, shown.only_blank, look);
            let drawn = drawn.into_iter().map(|drawn| (line.kind, drawn));
            sheet.lines.extend(drawn);
        }
        app.past.sheet = Some(sheet);
    }
    let first = app.past.ready().and_then(|shown| shown.first());
    let height = usize::from(area.height);
    let past = &mut app.past;
    let Some(sheet) = &past.sheet else {
        return;
    };
    if std::mem::take(&mut past.at_first) {
        let first = first.and_then(|first| sheet.starts.get(first));
        past.sheet_top = first.map_or(0, |line| line.saturating_sub(OVER_FIRST));
    }
    let all = sheet.lines.len();
    past.sheet_top = past.sheet_top.min(all.saturating_sub(height));
    let shown = sheet.lines.iter().skip(past.sheet_top).take(height);
    for (at, (kind, line)) in shown.enumerate() {
        let area = Rect {
            width: about.width,
            ..row(area, at)
        };
        put_line(frame, area, *kind, line.clone(), look);
    }
    thumb(frame, area, past.sheet_top, all, look);
}

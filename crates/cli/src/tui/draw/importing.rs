//! The box that imports: the path of the file, what is in it and what can be chosen, how far
//! it is, and what came of it (the design document, sections 7.18 and 7.24).

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use russmd_core::lang;

use super::{Keys, choose, cut_to, inside, line_end, put, raise, row, rule, thumb, wrapped};
use crate::look::Look;
use crate::notes::clean;
use crate::tui::app::{App, Import, Spot, Stage};

const WIDTH: u16 = 72;
/// The fewest lines it has, so that it stays where it is from one stage to the next.
const LINES: usize = 8;

/// The lines of it, with the switch that a line is of.
#[derive(Default)]
struct Page {
    lines: Vec<(Line<'static>, Option<usize>)>,
}

impl Page {
    fn put(&mut self, line: Line<'static>) {
        self.lines.push((line, None));
    }

    fn gap(&mut self) {
        self.put(Line::default());
    }

    fn say(&mut self, text: &str, style: ratatui::style::Style, room: usize) {
        for line in wrapped(&[(clean(text), style)], room) {
            self.put(line);
        }
    }

    /// Something with a name and a line to each of what it lists.
    fn list(&mut self, name: &'static str, all: &[String], look: &Look, room: usize) {
        if all.is_empty() {
            return;
        }
        self.gap();
        self.put(Line::styled(name, look.secondary));
        for said in all {
            self.say(said, look.muted, room);
        }
    }
}

pub(super) fn import(app: &mut App, frame: &mut Frame<'_>, area: Rect) {
    let look = app.look.clone();
    let Some(import) = app.import_box() else {
        return;
    };
    let width = WIDTH.min(area.width);
    let room = usize::from(width).saturating_sub(5);
    let page = page(import, room, &look);
    let (title, can, at, top) = (
        import.kind.title(),
        import.can_go_on(),
        import.at,
        import.top,
    );
    let button = match &import.stage {
        Stage::Asking(_) => lang::importing::choose(),
        Stage::Reading | Stage::Writing { .. } => "",
        Stage::Failed(_) => lang::importing::choose_another(),
        Stage::Ready(_) => lang::importing::import(),
        Stage::Done(done) => done.show(),
    };
    let has_switches = !import.switches().is_empty();

    let all = page.lines.len();
    let height = u16::try_from(all.max(LINES) + 4)
        .unwrap_or(u16::MAX)
        .min(area.height);
    let over = Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    };
    let title = Line::styled(format!(" {title} "), look.strong);
    let inner = raise(
        frame,
        over,
        &look,
        Box::new(move |block| block.title(title)),
    );
    let mut spots = vec![(over, Spot::Over)];
    let shown = Rect {
        height: inner.height.saturating_sub(2),
        ..inner
    };
    let fit = usize::from(shown.height);
    let top = top.min(all.saturating_sub(fit));
    for (nth, (line, switch)) in page.lines.into_iter().skip(top).take(fit).enumerate() {
        let place = row(shown, nth);
        if let Some(switch) = switch {
            if has_switches && switch == at {
                choose(frame, place, true, look.chosen, &look);
            }
            spots.push((place, Spot::ImportSwitch(switch)));
        }
        put(frame, inside(place), line);
    }
    thumb(frame, shown, top, all, &look);
    let foot = usize::from(inner.height).saturating_sub(1);
    if !button.is_empty() && foot > 0 {
        rule(frame, row(inner, foot - 1), &look);
        let button = format!("↩ {button}");
        let end = line_end(inside(row(inner, foot)), &button);
        let style = if can { look.strong } else { look.muted };
        put(frame, end, Line::styled(button, style));
        if can {
            spots.push((end, Spot::GoOnWithImport));
        }
    }
    app.spots.extend(spots);
    if let Some(import) = &mut app.importing {
        (import.lines, import.top) = ((all, fit), top);
    }
}

/// What can be pressed in it. What `↩` does is on its button.
pub(super) fn keys_of(import: &Import) -> Keys {
    const CLOSE: (&str, &str) = ("esc", lang::terminal::close());
    match &import.stage {
        Stage::Ready(_) if !import.switches().is_empty() => {
            const {
                &[
                    ("space", lang::terminal::change_it()),
                    ("↑ ↓", lang::terminal::move_it()),
                    CLOSE,
                ]
            }
        }
        _ => const { &[CLOSE] },
    }
}

fn page(import: &Import, room: usize, look: &Look) -> Page {
    let mut page = Page::default();
    match &import.stage {
        Stage::Asking(input) => {
            page.say(lang::terminal::type_its_path_or_drop_it(), look.muted, room);
            page.gap();
            page.put(Line::from(input.draw(room, look)));
        }
        Stage::Reading => {
            page.put(Line::styled(lang::importing::reading(), look.strong));
            page.say(&import.name, look.muted, room);
        }
        Stage::Failed(problem) => {
            let title = lang::importing::nothing_was_imported();
            page.put(Line::styled(title, look.strong));
            page.say(problem, look.secondary, room);
        }
        Stage::Ready(found) => {
            let choices = import.choices;
            let title = import.kind.counted(found.count(choices));
            page.put(Line::styled(title, look.strong));
            page.say(&found.about(&import.name, choices), look.muted, room);
            page.gap();
            for (at, switch) in found.switches().into_iter().enumerate() {
                let is_on = choices.is_on(switch);
                let (word, mark) = if is_on {
                    (lang::terminal::on(), "━●")
                } else {
                    (lang::settings::off(), "●━")
                };
                let end = format!("{word} {mark}");
                let left = room.saturating_sub(end.chars().count());
                let name = cut_to(switch.title(), left.saturating_sub(1));
                let gap = left.saturating_sub(name.chars().count());
                let style = if is_on { look.strong } else { look.muted };
                let line = Line::from(vec![
                    Span::raw(name),
                    Span::raw(" ".repeat(gap)),
                    Span::styled(format!("{word} "), look.muted),
                    Span::styled(mark, style),
                ]);
                page.lines.push((line, Some(at)));
                page.say(switch.about(), look.muted, room);
                page.gap();
            }
            page.say(&import.kind.place(&import.folder), look.secondary, room);
            let left_out = found.left_out(choices);
            page.list(lang::importing::left_out(), &left_out, look, room);
        }
        Stage::Writing { written, of } => {
            page.put(Line::styled(lang::importing::importing(), look.strong));
            let counted = import.kind.counted(*of);
            let far = lang::importing::written_of(counted, written);
            page.say(&far, look.muted, room);
            page.gap();
            let done = room * written.min(of) / (*of).max(1);
            page.put(Line::from(vec![
                Span::styled("━".repeat(done), look.secondary),
                Span::styled("━".repeat(room - done), look.rule),
            ]));
        }
        Stage::Done(done) => {
            page.put(Line::styled(done.title(), look.strong));
            page.say(&done.place(&import.folder), look.muted, room);
            let problems = done.problems();
            page.list(lang::importing::not_imported(), &problems, look, room);
        }
    }
    page
}

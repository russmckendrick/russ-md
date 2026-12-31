//! What the commands print, as text.

use russmd_core::board::{Column, Columns};
use russmd_core::lang;
use std::fmt::Write;

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use russmd_core::due::{self, When};
use russmd_core::embed::Embeds;
use russmd_core::file_text::Kind;
use russmd_core::index::Results;
use russmd_core::repeat::Every;
use russmd_core::todo::{Group, Item};
use serde_json::{Value, json};

use crate::look::Look;
use crate::notes::{clean, shown};
use crate::render;

/// The widest a note is set (the design document, section 7.24).
pub const COLUMN: usize = 88;

/// The codes that turn a style on, for the styles [`Look::terminal`] and [`Look::plain`]
/// hold.
fn codes(style: Style) -> Vec<&'static str> {
    let mut codes = Vec::new();
    for (modifier, code) in [
        (Modifier::BOLD, "1"),
        (Modifier::ITALIC, "3"),
        (Modifier::UNDERLINED, "4"),
        (Modifier::REVERSED, "7"),
        (Modifier::CROSSED_OUT, "9"),
    ] {
        if style.add_modifier.contains(modifier) {
            codes.push(code);
        }
    }
    codes.extend(match style.fg {
        Some(Color::Red) => Some("31"),
        Some(Color::Green) => Some("32"),
        Some(Color::Yellow) => Some("33"),
        Some(Color::Blue) => Some("34"),
        Some(Color::Magenta) => Some("35"),
        Some(Color::Cyan) => Some("36"),
        Some(Color::DarkGray) => Some("90"),
        _ => None,
    });
    codes
}

/// Where the output is going.
#[derive(Clone, Copy, Debug)]
pub struct Output {
    /// A person is reading it in a terminal.
    pub terminal: bool,
    pub width: usize,
}

impl Output {
    fn look(self) -> Look {
        if self.terminal {
            Look::printed()
        } else {
            Look::plain()
        }
    }

    /// A line and its end, with its styles if a terminal is there to show them.
    fn line(self, out: &mut String, line: &Line<'_>) {
        let mut text = String::new();
        for span in &line.spans {
            let codes = if self.terminal {
                codes(line.style.patch(span.style))
            } else {
                Vec::new()
            };
            if codes.is_empty() {
                text.push_str(&span.content);
            } else {
                let _ = write!(text, "\u{1b}[{}m{}\u{1b}[0m", codes.join(";"), span.content);
            }
        }
        out.push_str(text.trim_end());
        out.push('\n');
    }
}

/// A note: drawn for a person, and as its file holds it for anything else.
pub fn note(text: &str, embeds: &Embeds, output: Output) -> String {
    if !output.terminal {
        return text.to_owned();
    }
    let mut out = String::new();
    for drawn in render::render_with(text, embeds, output.width.min(COLUMN), &output.look(), None) {
        output.line(&mut out, &drawn.line);
    }
    out
}

/// A group's place, beside its title: `Work / Projects`, or that it is today's.
pub fn place(group: &Group, today: russmd_core::dates::Date) -> String {
    if group.daily == Some(today) {
        lang::common::today().to_owned()
    } else {
        group.rel.parent().map(shown).unwrap_or_default()
    }
}

/// An item, with the day it is due after it if it is still to be done.
pub fn item(item: &Item, today: russmd_core::dates::Date, look: &Look) -> Line<'static> {
    let text = clean(&item.shown);
    if item.done {
        Line::from(vec![
            Span::styled("☑ ", look.ticked),
            Span::styled(text, look.done),
        ])
    } else {
        let mut spans = vec![Span::styled("☐ ", look.muted), Span::raw(text)];
        if let Some(date) = item.due {
            let (words, style) = match When::of(date, today) {
                When::Overdue => (lang::command_line::overdue(), look.strong),
                When::Today | When::Upcoming => (lang::command_line::due(), look.muted),
            };
            let label = item.due_label(today).unwrap_or_default();
            let every = item.every.map_or_else(String::new, |every| {
                format!(", {}", every.label().to_lowercase())
            });
            spans.push(Span::styled(format!("  {words}{label}{every}"), style));
        }
        Line::from(spans)
    }
}

pub fn todos(
    groups: &[Group],
    columns: &Columns,
    today: russmd_core::dates::Date,
    output: Output,
) -> String {
    let look = output.look();
    let mut out = String::new();
    let open: usize = groups.iter().map(Group::open).sum();
    for group in groups {
        let mut heading = vec![Span::styled(clean(&group.title), look.strong)];
        let place = place(group, today);
        if !place.is_empty() {
            heading.push(Span::styled(format!("  {place}"), look.muted));
        }
        output.line(&mut out, &Line::from(heading));
        for listed in &group.items {
            let mut line = item(listed, today, &look);
            line.spans.insert(0, Span::raw("  "));
            // The column it is in on the board, which its words do not say.
            if let Some(status) = columns.status(listed) {
                line.push_span(Span::styled(format!("  {}", clean(&status)), look.muted));
            }
            output.line(&mut out, &line);
        }
        out.push('\n');
    }
    let summary = if groups.is_empty() {
        lang::todos::nothing_to_do().to_owned()
    } else {
        lang::terminal::to_do_in(lang::common::notes(groups.len()), open)
    };
    output.line(&mut out, &Line::styled(summary, look.muted));
    out
}

pub fn todos_json(groups: &[Group], columns: &Columns) -> String {
    let items: Vec<Value> = groups
        .iter()
        .flat_map(|group| {
            group.items.iter().map(|item| {
                json!({
                    "note": group.rel,
                    "title": group.title,
                    "date": group.daily.map(|date| date.to_string()),
                    "line": item.line,
                    "done": item.done,
                    "text": item.text,
                    "due": item.due.map(|date| date.to_string()),
                    "at": item.time.map(due::clock),
                    "every": item.every.map(Every::label),
                    "column": columns.name(&Column::of(item)),
                })
            })
        })
        .collect();
    as_json(&Value::from(items))
}

pub fn found(results: &Results, output: Output) -> String {
    let look = output.look();
    let mut out = String::new();
    if let Some(instead) = results.instead_label() {
        output.line(&mut out, &Line::styled(instead, look.muted));
        out.push('\n');
    }
    if let Some(why) = results.no_folder_label() {
        output.line(&mut out, &Line::styled(clean(&why), look.muted));
        out.push('\n');
    }
    for found in &results.found {
        let mut heading = marked(&found.title, &found.title_ranges, look.strong, &look);
        heading.push(Span::styled(format!("  {}", shown(&found.rel)), look.muted));
        output.line(&mut out, &Line::from(heading));
        for line in &found.lines {
            let mut spans = vec![Span::styled(format!("{:>5}  ", line.number), look.muted)];
            spans.extend(marked(&line.text, &line.ranges, Style::new(), &look));
            output.line(&mut out, &Line::from(spans));
        }
        // A file is named once, with its lines under it.
        for file in &found.files {
            let name = format!("{:7}{}", "", shown(&file.rel));
            output.line(&mut out, &Line::styled(name, look.muted));
            for line in &file.lines {
                let mut spans = vec![Span::raw(" ".repeat(9))];
                if file.kind == Kind::Pdf {
                    let page = lang::command_line::page(line.page);
                    spans.push(Span::styled(page, look.muted));
                }
                spans.extend(marked(&line.text, &line.ranges, Style::new(), &look));
                output.line(&mut out, &Line::from(spans));
            }
        }
        out.push('\n');
    }
    let listed = results.found.len();
    let mut summary = lang::common::notes(results.notes);
    if listed < results.notes {
        let _ = write!(summary, "{}", lang::command_line::the_first_listed(listed));
    }
    output.line(&mut out, &Line::styled(summary, look.muted));
    out
}

pub fn found_json(results: &Results) -> String {
    let found: Vec<Value> = results
        .found
        .iter()
        .map(|found| {
            let lines: Vec<Value> = found
                .lines
                .iter()
                .map(|line| json!({ "line": line.number, "text": line.text }))
                .collect();
            let files: Vec<Value> = found
                .files
                .iter()
                .map(|file| {
                    let lines: Vec<Value> = file
                        .lines
                        .iter()
                        .map(|line| {
                            let page = (file.kind == Kind::Pdf).then_some(line.page);
                            json!({ "page": page, "text": line.text })
                        })
                        .collect();
                    json!({ "file": file.rel, "lines": lines })
                })
                .collect();
            json!({
                "note": found.rel,
                "title": found.title,
                "lines": lines,
                "files": files,
                "more_lines": found.more,
            })
        })
        .collect();
    let mut said = json!({ "notes": results.notes, "found": found });
    if !results.instead.is_empty() {
        said["instead"] = results
            .instead
            .iter()
            .map(|(typed, searched)| json!({ "typed": typed, "searched": searched }))
            .collect();
    }
    as_json(&said)
}

fn as_json(value: &Value) -> String {
    format!("{value:#}\n")
}

/// `text` with the parts a search found in it marked.
pub fn marked(
    text: &str,
    ranges: &[std::ops::Range<usize>],
    style: Style,
    look: &Look,
) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    let mut from = 0;
    for range in ranges {
        let (Some(before), Some(inside)) = (text.get(from..range.start), text.get(range.clone()))
        else {
            continue;
        };
        spans.push(Span::styled(clean(before), style));
        spans.push(Span::styled(clean(inside), style.patch(look.found)));
        from = range.end;
    }
    spans.push(Span::styled(
        clean(text.get(from..).unwrap_or_default()),
        style,
    ));
    spans.retain(|span| !span.content.is_empty());
    spans
}

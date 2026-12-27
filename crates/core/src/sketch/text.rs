//! What reading every kind of diagram shares: its lines, the words on its parts, and
//! changes to its text.

use crate::lang;
use std::ops::Range;

/// One statement: a line, or part of one between two semicolons.
#[derive(Clone, Debug)]
pub(super) struct Statement {
    /// The statement without the spaces round it.
    pub at: Range<usize>,
    /// The line or lines it is on, line break included.
    pub line: Range<usize>,
    /// Nothing else is on those lines.
    pub alone: bool,
}

impl Statement {
    pub fn indent<'a>(&self, text: &'a str) -> &'a str {
        let line = &text[self.line.clone()];
        &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
    }
}

/// The statements of a diagram, without its front matter, comments and blank lines. With
/// `quoted`, a line break or a semicolon between double quotes does not end one.
pub(super) fn statements(text: &str, quoted: bool) -> Vec<Statement> {
    let mut found: Vec<Statement> = Vec::new();
    let mut from = front_matter(text);
    while from < text.len() {
        let mut end = line_end(text, from);
        let trimmed = text[from..end].trim_start();
        if trimmed.trim_end().is_empty() || trimmed.starts_with("%%") {
            from = end;
            continue;
        }
        let mut cuts = Vec::new();
        let mut inside = false;
        let mut at = from;
        while at < end {
            match text.as_bytes()[at] {
                b'"' if quoted => inside = !inside,
                b';' if !inside && !ends_entity(&text[from..=at]) => cuts.push(at),
                _ => {}
            }
            at += 1;
            if at == end && inside && end < text.len() {
                end = line_end(text, end);
            }
        }
        let first = found.len();
        let mut start = from;
        for cut in cuts.into_iter().chain([end]) {
            let piece = &text[start..cut];
            let lead = piece.len() - piece.trim_start().len();
            let body = piece.trim();
            if !body.is_empty() {
                found.push(Statement {
                    at: start + lead..start + lead + body.len(),
                    line: from..end,
                    alone: true,
                });
            }
            start = cut + 1;
        }
        if found.len() - first > 1 {
            for statement in &mut found[first..] {
                statement.alone = false;
            }
        }
        from = end;
    }
    found
}

fn line_end(text: &str, from: usize) -> usize {
    text[from..]
        .find('\n')
        .map_or(text.len(), |found| from + found + 1)
}

/// Where a diagram's own YAML ends, or nought.
fn front_matter(text: &str) -> usize {
    let start = text.len() - text.trim_start().len();
    if !text[start..].starts_with("---") {
        return 0;
    }
    let mut from = line_end(text, start);
    while from < text.len() {
        let end = line_end(text, from);
        if text[from..end].trim() == "---" {
            return end;
        }
        from = end;
    }
    0
}

/// Whether the semicolon at the end of `text` ends something like `#quot;`.
fn ends_entity(text: &str) -> bool {
    let body = &text[..text.len() - 1];
    let name = body.trim_end_matches(|c: char| c.is_ascii_alphanumeric());
    name.len() < body.len() && name.ends_with(['#', '&'])
}

/// Changes to a text, made together.
#[derive(Default)]
pub(super) struct Edits(Vec<(Range<usize>, String)>);

impl Edits {
    pub fn replace(&mut self, range: Range<usize>, with: impl Into<String>) {
        self.0.push((range, with.into()));
    }

    /// Takes a statement away, with its line if it has one to itself.
    pub fn remove(&mut self, text: &str, statement: &Statement) {
        if statement.alone {
            self.replace(statement.line.clone(), "");
        } else {
            let rest = &text[statement.at.end..statement.line.end];
            let gap = rest.len() - rest.trim_start_matches([' ', '\t']).len();
            let with_mark = usize::from(rest[gap..].starts_with(';'));
            let end = statement.at.end + if with_mark == 1 { gap + 1 } else { 0 };
            self.replace(statement.at.start..end, "");
        }
    }

    /// Puts `lines` in a statement's place, or takes it away for none.
    pub fn rewrite(&mut self, text: &str, statement: &Statement, lines: &[String]) {
        if lines.is_empty() {
            return self.remove(text, statement);
        }
        let between = if statement.alone {
            format!("\n{}", statement.indent(text))
        } else {
            "; ".to_owned()
        };
        self.replace(statement.at.clone(), lines.join(&between));
    }

    /// Puts a line after the lines a statement is on, set in as far as it is.
    pub fn after(&mut self, text: &str, statement: &Statement, line: &str) {
        let at = statement.line.end;
        self.replace(at..at, format!("{}{line}\n", statement.indent(text)));
    }

    /// Puts a line before the lines a statement is on, set in as far as it is.
    pub fn before(&mut self, text: &str, statement: &Statement, line: &str) {
        let at = statement.line.start;
        self.replace(at..at, format!("{}{line}\n", statement.indent(text)));
    }

    /// Puts a line at the end of the diagram, set in as far as the outermost lines are.
    pub fn append(&mut self, text: &str, line: &str) {
        let at = text.trim_end().len();
        let at = line_end(text, at);
        self.replace(at..at, format!("{}{line}\n", margin(text)));
    }

    /// The text with the changes made, or nothing if two of them are to the same place.
    pub fn apply(mut self, text: &str) -> Option<String> {
        // A stable sort: two lines put in at one place stay in the order they were given.
        self.0.sort_by_key(|(range, _)| (range.start, range.end));
        let mut made = String::with_capacity(text.len() + 64);
        let mut from = 0;
        for (range, with) in &self.0 {
            made.push_str(text.get(from..range.start)?);
            made.push_str(with);
            from = range.end;
        }
        made.push_str(text.get(from..)?);
        Some(made)
    }
}

/// How far in the outermost lines of a diagram's body are.
pub(super) fn margin(text: &str) -> &str {
    statements(text, false)
        .iter()
        .skip(1)
        .map(|statement| statement.indent(text))
        .min_by_key(|indent| indent.len())
        .unwrap_or("    ")
}

/// The words written on a part, as they are read.
pub(super) fn decoded(written: &str) -> String {
    let written = written.trim();
    let bare = written
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap_or(written);
    let mut words = bare.to_owned();
    for tag in ["<br/>", "<br />", "<br>", "\\n"] {
        words = words.replace(tag, "\n");
    }
    for (code, letter) in ENTITIES {
        words = words.replace(code, letter);
    }
    words
}

/// `#35;` is last, so that what it uncovers is not read as another.
const ENTITIES: [(&str, &str); 8] = [
    ("#quot;", "\""),
    ("&quot;", "\""),
    ("#59;", ";"),
    ("#lt;", "<"),
    ("#gt;", ">"),
    ("&lt;", "<"),
    ("&gt;", ">"),
    ("#35;", "#"),
];

/// Words made safe to write between double quotes.
pub(super) fn quoted(words: &str) -> String {
    format!("\"{}\"", escaped(words).replace('"', "#quot;"))
}

/// Words made safe to write to the end of a line, as after the colon of a message.
pub(super) fn escaped(words: &str) -> String {
    words
        .trim()
        .replace('#', "#35;")
        .replace(';', "#59;")
        // The semicolons just written for the hash are its own.
        .replace("#35#59;", "#35;")
        .replace('<', "#lt;")
        .replace('>', "#gt;")
        .replace("\r\n", "\n")
        .replace('\n', "<br/>")
}

/// Whether words can stand between brackets with no quotes round them.
pub(super) fn is_plain(words: &str) -> bool {
    !words.is_empty()
        && words == words.trim()
        && words.to_lowercase() != "end"
        && words
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '_' | ',' | '.' | '!' | '?' | '\''))
}

/// Whether `word` can be the name of something in every kind of diagram.
pub(super) fn is_name(word: &str) -> bool {
    !matches!(
        word.to_lowercase().as_str(),
        "end" | "class" | "state" | "style" | "note" | "direction" | "namespace" | "click"
    ) && word
        .chars()
        .next()
        .is_some_and(|c| c.is_alphabetic() || c == '_')
        && word.chars().all(|c| c.is_alphanumeric() || c == '_')
}

/// `stem` with the first number after it that makes a name not taken.
pub(super) fn unused(stem: &str, taken: impl Fn(&str) -> bool) -> String {
    (1..)
        .map(|number| format!("{stem}{number}"))
        .find(|name| !taken(name))
        .unwrap_or_else(|| stem.to_owned())
}

/// The first word of a statement, and where what follows it begins.
pub(super) fn first_word(statement: &str) -> (&str, usize) {
    let end = statement
        .find(char::is_whitespace)
        .unwrap_or(statement.len());
    let rest = statement[end..].len() - statement[end..].trim_start().len();
    (&statement[..end], end + rest)
}

/// The statement that says which way a diagram runs, for the kinds that say it in the
/// body, and the choices there are.
pub(super) const DIRECTIONS: &[super::Choice] = &[
    super::choice("TB", lang::diagrams::down()),
    super::choice("LR", lang::diagrams::right()),
    super::choice("BT", lang::diagrams::up()),
    super::choice("RL", lang::diagrams::left()),
];

pub(super) fn direction_key(written: &str) -> Option<&'static str> {
    let written = if written == "TD" { "TB" } else { written };
    DIRECTIONS
        .iter()
        .map(|choice| choice.key)
        .find(|key| *key == written)
}

/// A place in a statement, going forward.
pub(super) struct Cursor<'a> {
    pub text: &'a str,
    pub at: usize,
    pub end: usize,
}

impl<'a> Cursor<'a> {
    pub fn new(text: &'a str, range: Range<usize>) -> Self {
        Cursor {
            text,
            at: range.start,
            end: range.end,
        }
    }

    pub fn rest(&self) -> &'a str {
        &self.text[self.at..self.end]
    }

    pub fn done(&self) -> bool {
        self.at >= self.end
    }

    pub fn space(&mut self) {
        self.at = self.end - self.rest().trim_start().len();
    }

    pub fn take(&mut self, mark: &str) -> bool {
        let found = self.rest().starts_with(mark);
        if found {
            self.at += mark.len();
        }
        found
    }

    /// Goes past `mark`, wherever it next is, and says where what came before it was.
    pub fn until(&mut self, mark: &str) -> Option<Range<usize>> {
        let start = self.at;
        let end = start + self.rest().find(mark)?;
        self.at = end + mark.len();
        Some(start..end)
    }

    pub fn while_in(&mut self, ok: impl Fn(char) -> bool) -> Range<usize> {
        let start = self.at;
        let rest = self.rest();
        self.at += rest.find(|c| !ok(c)).unwrap_or(rest.len());
        start..self.at
    }
}

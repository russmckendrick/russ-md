//! State diagrams: states, the moves between them, and states with states in them.

use crate::lang;
use std::ops::Range;

use super::text::{self, Edits, Statement, statements};
use super::{Choice, Choices, Edit, Item, Part, Reading, choice};

const ADDITIONS: &[Choice] = &[
    choice("state", lang::diagrams::state()),
    choice("choice", lang::diagrams::choice()),
    choice("fork", lang::diagrams::fork()),
    choice("start", lang::diagrams::start()),
    choice("end", lang::diagrams::end()),
];

/// `[*]`, which is where a diagram or a state begins as well as where it ends.
const EDGE: &str = "[*]";

struct Move {
    statement: usize,
    scope: Option<String>,
    from: Range<usize>,
    to: Range<usize>,
    words: Option<Range<usize>>,
}

enum Said {
    /// `state "Words" as id`, with the words' place, quotes included.
    Named(String, Range<usize>),
    /// `id : words`.
    Described(String, Range<usize>),
    /// `state id`, `state id <<choice>>` or `id`.
    Bare(String),
    /// `class a,b name`, `style a …`.
    Styled(Range<usize>),
}

struct Block {
    id: String,
    first: usize,
    last: usize,
}

struct Note {
    first: usize,
    last: usize,
    about: String,
    words: Range<usize>,
}

pub(super) struct States {
    text: String,
    statements: Vec<Statement>,
    said: Vec<(usize, Option<String>, Said)>,
    moves: Vec<Move>,
    blocks: Vec<Block>,
    notes: Vec<Note>,
    /// The states in the order they are first named, and which state each is in.
    states: Vec<(String, Option<String>)>,
    direction: Option<Range<usize>>,
}

impl States {
    pub fn read(text: &str) -> Option<States> {
        let mut read = States {
            text: text.to_owned(),
            statements: statements(text, false),
            said: Vec::new(),
            moves: Vec::new(),
            blocks: Vec::new(),
            notes: Vec::new(),
            states: Vec::new(),
            direction: None,
        };
        let mut open: Vec<(String, usize)> = Vec::new();
        let mut ix = 1;
        while ix < read.statements.len() {
            let at = read.statements[ix].at.clone();
            let body = &text[at.clone()];
            let (word, rest) = text::first_word(body);
            let rest = at.start + rest..at.end;
            let scope = open.last().map(|(id, _)| id.clone());
            match word {
                "}" if body == "}" => {
                    let (id, first) = open.pop()?;
                    read.blocks.push(Block {
                        id,
                        first,
                        last: ix,
                    });
                }
                // States that go on side by side.
                "--" => return None,
                "hide" | "scale" | "classDef" => {}
                "direction" => {
                    if scope.is_none() {
                        read.direction = Some(rest);
                    }
                }
                "class" | "style" => {
                    let names = text[rest.clone()].find(char::is_whitespace)?;
                    let names = rest.start..rest.start + names;
                    read.said.push((ix, scope, Said::Styled(names)));
                }
                "note" => ix = read.note(ix, rest)?,
                "state" => {
                    let written = text[rest.clone()].trim_end();
                    let opens = written.ends_with('{');
                    let written = written.trim_end_matches('{').trim_end();
                    let (id, said) = if let Some(quoted) = written.strip_prefix('"') {
                        let close = quoted.find('"')? + 2;
                        let id = written[close..].trim().strip_prefix("as ")?.trim();
                        let words = rest.start..rest.start + close;
                        (id, Said::Named(id.to_owned(), words))
                    } else {
                        let id = written.split("<<").next()?.trim();
                        (id, Said::Bare(id.to_owned()))
                    };
                    if !known(id) {
                        return None;
                    }
                    let id = id.to_owned();
                    read.meet(&id, &scope);
                    read.said.push((ix, scope, said));
                    if opens {
                        open.push((id, ix));
                    }
                }
                _ if word.starts_with("accTitle") => {}
                _ if body.contains("-->") => read.moved(ix, at, scope)?,
                _ => {
                    let colon = body.find(':').filter(|at| !body[*at..].starts_with(":::"));
                    let id = body[..colon.unwrap_or(body.len())].trim();
                    let id = id.split(":::").next()?;
                    if !known(id) {
                        return None;
                    }
                    let id = id.to_owned();
                    read.meet(&id, &scope);
                    let said = match colon {
                        Some(colon) => {
                            let words = &body[colon + 1..];
                            let start = at.end - words.trim_start().len();
                            Said::Described(id, start..at.end)
                        }
                        None => Said::Bare(id),
                    };
                    read.said.push((ix, scope, said));
                }
            }
            ix += 1;
        }
        open.is_empty().then_some(read)
    }

    fn meet(&mut self, id: &str, scope: &Option<String>) {
        if id != EDGE && !self.states.iter().any(|(state, _)| state == id) {
            self.states.push((id.to_owned(), scope.clone()));
        }
    }

    fn moved(&mut self, statement: usize, at: Range<usize>, scope: Option<String>) -> Option<()> {
        let body = &self.text[at.clone()];
        let arrow = body.find("-->")?;
        let rest = &body[arrow + 3..];
        let colon = rest
            .char_indices()
            .find(|(ix, c)| {
                *c == ':' && !rest[*ix..].starts_with(":::") && !rest[..*ix].ends_with(':')
            })
            .map(|(ix, _)| ix);
        let end = |piece: &str| {
            let name = piece.trim();
            let name = name.split(":::").next().unwrap_or(name);
            (name == EDGE || known(name)).then_some(name.len())
        };
        let from = at.start..at.start + end(&body[..arrow])?;
        let target = &rest[..colon.unwrap_or(rest.len())];
        let start = at.start + arrow + 3 + (target.len() - target.trim_start().len());
        let to = start..start + end(target)?;
        let words = colon.map(|colon| {
            let words = &rest[colon + 1..];
            at.end - words.trim_start().len()..at.end
        });
        for name in [from.clone(), to.clone()] {
            let name = self.text[name].to_owned();
            self.meet(&name, &scope);
        }
        self.moves.push(Move {
            statement,
            scope,
            from,
            to,
            words,
        });
        Some(())
    }

    /// Reads a note, on one line or several, and says which statement it ends with.
    fn note(&mut self, first: usize, rest: Range<usize>) -> Option<usize> {
        let written = &self.text[rest.clone()];
        let after = ["right of ", "left of "]
            .into_iter()
            .find_map(|place| written.strip_prefix(place))?;
        let (about, words, last) = match after.find(':') {
            Some(colon) => {
                let words = &after[colon + 1..];
                let start = rest.end - words.trim_start().len();
                (after[..colon].trim(), start..rest.end, first)
            }
            None => {
                let last = (first + 1..self.statements.len())
                    .find(|ix| &self.text[self.statements[*ix].at.clone()] == "end note")?;
                let words = self.statements[first + 1].at.start..self.statements[last - 1].at.end;
                (after.trim(), words, last)
            }
        };
        self.notes.push(Note {
            first,
            last,
            about: about.to_owned(),
            words,
        });
        Some(last)
    }

    fn scope_of(&self, id: &str) -> Option<Option<String>> {
        // Where the drawing puts the beginning and the end of a diagram or a state.
        if let Some(scope) = id
            .strip_suffix("_start")
            .or_else(|| id.strip_suffix("_end"))
            && !self.states.iter().any(|(state, _)| state == id)
        {
            return Some((scope != "root").then(|| scope.to_owned()));
        }
        self.states
            .iter()
            .find(|(state, _)| state == id)
            .map(|(_, scope)| scope.clone())
    }

    fn is_block(&self, id: &str) -> bool {
        self.blocks.iter().any(|block| block.id == id)
    }

    /// The name the drawing has for an end of a move.
    fn drawn(&self, end: &Range<usize>, scope: &Option<String>, start: bool) -> String {
        let name = &self.text[end.clone()];
        if name != EDGE {
            return name.to_owned();
        }
        format!(
            "{}_{}",
            scope.as_deref().unwrap_or("root"),
            if start { "start" } else { "end" }
        )
    }

    fn ends(&self, moved: &Move) -> (String, String) {
        (
            self.drawn(&moved.from, &moved.scope, true),
            self.drawn(&moved.to, &moved.scope, false),
        )
    }

    /// Where a line about something in `scope` goes: at the end of the state it is in,
    /// or of the diagram.
    fn put(&self, scope: &Option<String>, line: &str, edits: &mut Edits) -> Option<()> {
        match scope {
            None => edits.append(&self.text, line),
            Some(id) => {
                let block = self.blocks.iter().find(|block| block.id == *id)?;
                let last = &self.statements[block.last - 1];
                edits.after(&self.text, last, line);
            }
        }
        Some(())
    }

    /// Which place a move put at the end of `scope` has among them all.
    fn place(&self, scope: &Option<String>) -> usize {
        let end = scope
            .as_ref()
            .and_then(|id| self.blocks.iter().find(|block| block.id == *id))
            .map_or(usize::MAX, |block| block.last);
        self.moves
            .iter()
            .filter(|moved| moved.statement < end)
            .count()
    }

    fn remove_state(&self, id: &str, edits: &mut Edits) -> Option<()> {
        let block = self.blocks.iter().find(|block| block.id == id);
        let inside = |statement: usize| {
            block.is_some_and(|block| (block.first..=block.last).contains(&statement))
        };
        if let Some(block) = block {
            let start = self.statements[block.first].line.start;
            edits.replace(start..self.statements[block.last].line.end, "");
        }
        let mut lost: Vec<&str> = Vec::new();
        for moved in &self.moves {
            let (from, to) = self.ends(moved);
            if inside(moved.statement) || (from != id && to != id) {
                continue;
            }
            edits.remove(&self.text, &self.statements[moved.statement]);
            for end in [&moved.from, &moved.to] {
                let name = &self.text[end.clone()];
                if name != EDGE && name != id && !lost.contains(&name) {
                    lost.push(name);
                }
            }
        }
        // A state that was only named by a move to or from this one stays.
        for name in lost {
            let named = self.moves.iter().any(|moved| {
                let (from, to) = self.ends(moved);
                from != id && to != id && (from == name || to == name)
            }) || self.is_said(name);
            if !named {
                self.put(&self.scope_of(name)?, name, edits)?;
            }
        }
        for (statement, _, said) in &self.said {
            if inside(*statement) {
                continue;
            }
            match said {
                Said::Named(name, _) | Said::Described(name, _) | Said::Bare(name)
                    if name == id =>
                {
                    edits.remove(&self.text, &self.statements[*statement]);
                }
                Said::Styled(at) => {
                    let names = &self.text[at.clone()];
                    let left: Vec<&str> = names.split(',').filter(|name| *name != id).collect();
                    if left.is_empty() {
                        edits.remove(&self.text, &self.statements[*statement]);
                    } else if left.len() < names.split(',').count() {
                        edits.replace(at.clone(), left.join(","));
                    }
                }
                _ => {}
            }
        }
        for note in &self.notes {
            if note.about == id && !inside(note.first) {
                let start = self.statements[note.first].line.start;
                edits.replace(start..self.statements[note.last].line.end, "");
            }
        }
        Some(())
    }

    fn is_said(&self, id: &str) -> bool {
        self.said.iter().any(|(_, _, said)| match said {
            Said::Named(name, _) | Said::Described(name, _) | Said::Bare(name) => name == id,
            Said::Styled(_) => false,
        })
    }

    fn label(&self, id: &str) -> Option<&Range<usize>> {
        let named = self.said.iter().find_map(|(_, _, said)| match said {
            Said::Named(name, at) if name == id => Some(at),
            _ => None,
        });
        named.or_else(|| {
            self.said.iter().find_map(|(_, _, said)| match said {
                Said::Described(name, at) if name == id => Some(at),
                _ => None,
            })
        })
    }

    /// Whether a state is a mark, with no words on it.
    fn is_mark(&self, id: &str) -> bool {
        !self.states.iter().any(|(state, _)| state == id)
            || self.said.iter().any(|(statement, _, said)| {
                matches!(said, Said::Bare(name) if name == id)
                    && self.text[self.statements[*statement].at.clone()].contains("<<")
            })
    }
}

fn known(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

impl Reading for States {
    fn items(&self) -> Vec<Item> {
        let mut items: Vec<Item> = Vec::new();
        for (id, _) in &self.states {
            items.push(Item {
                part: if self.is_block(id) {
                    Part::Group(id.clone())
                } else {
                    Part::Node(id.clone())
                },
                label: match self.label(id) {
                    _ if self.is_mark(id) => String::new(),
                    Some(at) => text::decoded(&self.text[at.clone()]),
                    None => id.clone(),
                },
                ends: None,
            });
        }
        for (ix, moved) in self.moves.iter().enumerate() {
            let ends = self.ends(moved);
            for end in [&ends.0, &ends.1] {
                let part = Part::Node(end.clone());
                if !self.states.iter().any(|(state, _)| state == end)
                    && !items.iter().any(|item| item.part == part)
                {
                    items.push(Item {
                        part,
                        label: String::new(),
                        ends: None,
                    });
                }
            }
            items.push(Item {
                part: Part::Link(ix),
                label: moved
                    .words
                    .as_ref()
                    .map(|at| text::decoded(&self.text[at.clone()]))
                    .unwrap_or_default(),
                ends: Some(ends),
            });
        }
        for (ix, note) in self.notes.iter().enumerate() {
            let words: Vec<&str> = self.text[note.words.clone()]
                .lines()
                .map(str::trim)
                .collect();
            items.push(Item {
                part: Part::Note(ix),
                label: text::decoded(&words.join("\n")),
                ends: None,
            });
        }
        items
    }

    fn choices(&self, part: Option<&Part>) -> Vec<Choices> {
        if part.is_some() {
            return Vec::new();
        }
        vec![Choices {
            title: lang::diagrams::direction(),
            chosen: self
                .direction
                .as_ref()
                .map_or(Some("TB"), |at| text::direction_key(&self.text[at.clone()])),
            options: text::DIRECTIONS,
        }]
    }

    fn additions(&self, part: Option<&Part>) -> Vec<Choice> {
        match part {
            None => ADDITIONS[..3].to_vec(),
            Some(Part::Node(id)) if self.is_mark(id) => ADDITIONS[..3].to_vec(),
            Some(Part::Node(_) | Part::Group(_)) => {
                let mut all = ADDITIONS.to_vec();
                all.push(choice("note", lang::common::note_label()));
                all
            }
            Some(_) => Vec::new(),
        }
    }

    fn edit(&self, edit: &Edit, edits: &mut Edits) -> Option<Option<Part>> {
        let select = match edit {
            Edit::Label { part, text: words } => {
                match part {
                    Part::Node(id) | Part::Group(id) => {
                        if self.is_mark(id) {
                            return None;
                        }
                        let words = if words.trim().is_empty() { id } else { words };
                        match self.label(id) {
                            Some(at) if self.text[at.clone()].starts_with('"') => {
                                edits.replace(at.clone(), text::quoted(words));
                            }
                            Some(at) => edits.replace(at.clone(), text::escaped(words)),
                            None => {
                                // Before anything else names it, and in the same state.
                                let scope = self.scope_of(id)?;
                                let line = format!("state {} as {id}", text::quoted(words));
                                let block = self.blocks.iter().find(|block| block.id == *id);
                                let bare = self.said.iter().find(
                                    |(_, _, said)| matches!(said, Said::Bare(name) if name == id),
                                );
                                if let Some(block) = block {
                                    let statement = &self.statements[block.first];
                                    edits.replace(statement.at.clone(), format!("{line} {{"));
                                } else if let Some((statement, ..)) = bare {
                                    edits.replace(self.statements[*statement].at.clone(), line);
                                } else {
                                    let first = self.moves.iter().find(|moved| {
                                        let (from, to) = self.ends(moved);
                                        moved.scope == scope && (from == *id || to == *id)
                                    })?;
                                    let statement = &self.statements[first.statement];
                                    edits.before(&self.text, statement, &line);
                                }
                            }
                        }
                    }
                    Part::Link(ix) => {
                        let moved = self.moves.get(*ix)?;
                        let words = text::escaped(words);
                        let end = self.statements[moved.statement].at.end;
                        match (&moved.words, words.is_empty()) {
                            (Some(at), false) => edits.replace(at.clone(), words),
                            (_, true) => edits.replace(moved.to.end..end, ""),
                            (None, false) => edits.replace(end..end, format!(" : {words}")),
                        }
                    }
                    Part::Note(ix) => {
                        let note = self.notes.get(*ix)?;
                        let words = if words.trim().is_empty() {
                            "…"
                        } else {
                            words
                        };
                        if note.first == note.last {
                            edits.replace(note.words.clone(), text::escaped(words));
                        } else {
                            let indent = self.statements[note.first + 1].indent(&self.text);
                            let lines: Vec<String> = words
                                .lines()
                                .map(str::trim)
                                .filter(|line| !line.is_empty())
                                .map(text::escaped)
                                .collect();
                            edits.replace(note.words.clone(), lines.join(&format!("\n{indent}")));
                        }
                    }
                }
                Some(part.clone())
            }
            Edit::Remove { part } => {
                match part {
                    Part::Node(id) | Part::Group(id) => self.remove_state(id, edits)?,
                    Part::Link(ix) => {
                        let moved = self.moves.get(*ix)?;
                        let mut left = Vec::new();
                        for end in [&moved.from, &moved.to] {
                            let name = self.text[end.clone()].to_owned();
                            let elsewhere = self.is_said(&name)
                                || self.moves.iter().enumerate().any(|(other, moved)| {
                                    other != *ix
                                        && (self.text[moved.from.clone()] == name
                                            || self.text[moved.to.clone()] == name)
                                });
                            if name != EDGE && !elsewhere && !left.contains(&name) {
                                left.push(name);
                            }
                        }
                        let statement = &self.statements[moved.statement];
                        edits.rewrite(&self.text, statement, &left);
                    }
                    Part::Note(ix) => {
                        let note = self.notes.get(*ix)?;
                        let start = self.statements[note.first].line.start;
                        edits.replace(start..self.statements[note.last].line.end, "");
                    }
                }
                None
            }
            Edit::Add { key, beside } => {
                let from = match beside {
                    None => None,
                    Some(Part::Node(id) | Part::Group(id)) => Some(id),
                    Some(_) => return None,
                };
                let scope = from.map_or(Some(None), |id| self.scope_of(id))?;
                let written = |id: &str| {
                    if self.states.iter().any(|(state, _)| state == id) {
                        id.to_owned()
                    } else {
                        EDGE.to_owned()
                    }
                };
                match *key {
                    "note" => {
                        let line = format!("note right of {} : New note", from?);
                        self.put(&scope, &line, edits)?;
                        let end = scope
                            .as_ref()
                            .and_then(|id| self.blocks.iter().find(|block| block.id == *id))
                            .map_or(usize::MAX, |block| block.last);
                        let before = self.notes.iter().filter(|note| note.first < end).count();
                        Some(Part::Note(before))
                    }
                    "start" => {
                        self.put(&scope, &format!("{EDGE} --> {}", from?), edits)?;
                        Some(Part::Link(self.place(&scope)))
                    }
                    "end" => {
                        self.put(&scope, &format!("{} --> {EDGE}", from?), edits)?;
                        Some(Part::Link(self.place(&scope)))
                    }
                    "state" | "choice" | "fork" => {
                        if from.is_some_and(|id| id.ends_with("_end") && self.is_mark(id)) {
                            return None;
                        }
                        let stem = match *key {
                            "state" => "State",
                            other => other,
                        };
                        let id = text::unused(stem, |name| {
                            self.states.iter().any(|(state, _)| state == name)
                        });
                        let mut lines = Vec::new();
                        if *key == "state" {
                            lines.push(format!("state \"New state\" as {id}"));
                        } else {
                            lines.push(format!("state {id} <<{key}>>"));
                        }
                        if let Some(from) = from {
                            lines.push(format!("{} --> {id}", written(from)));
                        }
                        for line in lines {
                            self.put(&scope, &line, edits)?;
                        }
                        Some(Part::Node(id))
                    }
                    _ => return None,
                }
            }
            Edit::Connect { from, to } => {
                let (scope, other) = (self.scope_of(from)?, self.scope_of(to)?);
                // A state named in two places would be drawn in both.
                if scope != other {
                    return None;
                }
                let is_state = |id: &str| self.states.iter().any(|(state, _)| state == id);
                // The start of a diagram is only ever left, and its end only reached.
                let from = match is_state(from) {
                    true => from.as_str(),
                    false if from.ends_with("_start") => EDGE,
                    false => return None,
                };
                let to = match is_state(to) {
                    true => to.as_str(),
                    false if to.ends_with("_end") => EDGE,
                    false => return None,
                };
                self.put(&scope, &format!("{from} --> {to}"), edits)?;
                Some(Part::Link(self.place(&scope)))
            }
            Edit::Choose { part: None, key } => {
                let key = text::direction_key(key)?;
                match (&self.direction, self.statements.get(1)) {
                    (Some(at), _) => edits.replace(at.clone(), key),
                    (None, Some(first)) => {
                        edits.before(&self.text, first, &format!("direction {key}"));
                    }
                    (None, None) => edits.append(&self.text, &format!("direction {key}")),
                }
                None
            }
            Edit::Reverse {
                part: Part::Link(ix),
            } => {
                let moved = self.moves.get(*ix)?;
                let (from, to) = (&self.text[moved.from.clone()], &self.text[moved.to.clone()]);
                edits.replace(moved.from.clone(), to);
                edits.replace(moved.to.clone(), from);
                Some(Part::Link(*ix))
            }
            _ => return None,
        };
        Some(select)
    }
}

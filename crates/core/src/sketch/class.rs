//! Class diagrams: classes, what is in them, and how they are related.

use crate::lang;
use std::ops::Range;

use super::text::{self, Cursor, Edits, Statement, statements};
use super::{Choice, Choices, Edit, Item, Part, Reading, choice};

const RELATIONS: &[Choice] = &[
    choice("inherits", lang::diagrams::inheritance()),
    choice("owns", lang::diagrams::composition()),
    choice("has", lang::diagrams::aggregation()),
    choice("arrow", lang::diagrams::association()),
    choice("line", lang::common::link()),
    choice("needs", lang::diagrams::dependency()),
    choice("realises", lang::diagrams::realisation()),
    choice("dashed", lang::diagrams::dashed_link()),
];

/// A line between two classes: what is at each end, and whether it is dashed.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Relation {
    left: &'static str,
    dashed: bool,
    right: &'static str,
}

impl Relation {
    fn written(self) -> String {
        let line = if self.dashed { ".." } else { "--" };
        format!("{}{line}{}", self.left, self.right)
    }

    /// The end that is not bare, if one is, read as if it were on the right.
    fn mark(self) -> &'static str {
        if self.right.is_empty() {
            facing(self.left)
        } else {
            self.right
        }
    }

    fn key(self) -> Option<&'static str> {
        if !self.left.is_empty() && !self.right.is_empty() {
            return None;
        }
        Some(match (self.mark(), self.dashed) {
            ("|>", false) => "inherits",
            ("|>", true) => "realises",
            ("*", false) => "owns",
            ("o", false) => "has",
            (">", false) => "arrow",
            (">", true) => "needs",
            ("", false) => "line",
            ("", true) => "dashed",
            _ => return None,
        })
    }

    fn chosen(self, key: &str) -> Option<Relation> {
        let (mark, dashed) = match key {
            "inherits" => ("|>", false),
            "realises" => ("|>", true),
            "owns" => ("*", false),
            "has" => ("o", false),
            "arrow" => (">", false),
            "needs" => (">", true),
            "line" => ("", false),
            "dashed" => ("", true),
            _ => return None,
        };
        // The mark stays at the end it is at.
        let at_left = !self.left.is_empty() && self.right.is_empty();
        Some(Relation {
            left: if at_left { facing(mark) } else { "" },
            dashed,
            right: if at_left { "" } else { mark },
        })
    }

    fn turned(self) -> Relation {
        Relation {
            left: facing(self.right),
            dashed: self.dashed,
            right: facing(self.left),
        }
    }
}

/// A mark as it is written at the other end of a line.
fn facing(mark: &str) -> &'static str {
    match mark {
        "|>" => "<|",
        "<|" => "|>",
        ">" => "<",
        "<" => ">",
        "*" => "*",
        "o" => "o",
        _ => "",
    }
}

struct Class {
    name: String,
    /// The statement that declares it, and where a label in brackets is or would go.
    declared: Option<usize>,
    label: Option<Range<usize>>,
    after_name: usize,
    /// What is between its braces.
    body: Option<Range<usize>>,
    /// Which statement its body ends with.
    last: usize,
}

struct Related {
    statement: usize,
    from: Range<usize>,
    marks: Range<usize>,
    relation: Relation,
    to: Range<usize>,
    words: Option<Range<usize>>,
}

struct Note {
    statement: usize,
    about: Option<String>,
    words: Range<usize>,
}

pub(super) struct Classes {
    text: String,
    statements: Vec<Statement>,
    classes: Vec<Class>,
    /// Everywhere a class is named.
    names: Vec<Range<usize>>,
    related: Vec<Related>,
    /// `Name : member`, with the member's place.
    members: Vec<(usize, String, Range<usize>)>,
    /// Lines about one class that go when it does.
    about: Vec<(usize, String)>,
    notes: Vec<Note>,
    direction: Option<Range<usize>>,
}

impl Classes {
    pub fn read(text: &str) -> Option<Classes> {
        let mut read = Classes {
            text: text.to_owned(),
            statements: statements(text, false),
            classes: Vec::new(),
            names: Vec::new(),
            related: Vec::new(),
            members: Vec::new(),
            about: Vec::new(),
            notes: Vec::new(),
            direction: None,
        };
        let mut open = 0usize;
        let mut ix = 1;
        while ix < read.statements.len() {
            let at = read.statements[ix].at.clone();
            let body = &text[at.clone()];
            let (word, rest) = text::first_word(body);
            let rest = at.start + rest..at.end;
            match word {
                "class" => ix = read.class(ix, rest)?,
                "namespace" if body.ends_with('{') => open += 1,
                "}" if body == "}" => open = open.checked_sub(1)?,
                "direction" => read.direction = Some(rest),
                "classDef" => {}
                "note" => read.note(ix, rest)?,
                "style" | "click" | "link" | "callback" => {
                    let (name, _) = text::first_word(&text[rest.clone()]);
                    let name = name.trim_matches('"').to_owned();
                    read.names.push(rest.start..rest.start + name.len());
                    read.about.push((ix, name));
                }
                "cssClass" => return None,
                _ if word.starts_with("accTitle") => {}
                _ if body.starts_with("<<") => {
                    let close = body.find(">>")? + 2;
                    let name = body[close..].trim();
                    let start = at.end - name.len();
                    read.meet(name)?;
                    read.names.push(start..at.end);
                    read.about.push((ix, name.to_owned()));
                }
                _ => read.line(ix, at)?,
            }
            ix += 1;
        }
        (open == 0).then_some(read)
    }

    fn meet(&mut self, name: &str) -> Option<usize> {
        if name.is_empty() || !name.chars().all(in_name) {
            return None;
        }
        Some(
            self.classes
                .iter()
                .position(|class| class.name == name)
                .unwrap_or_else(|| {
                    self.classes.push(Class {
                        name: name.to_owned(),
                        declared: None,
                        label: None,
                        after_name: 0,
                        body: None,
                        last: 0,
                    });
                    self.classes.len() - 1
                }),
        )
    }

    fn named(&mut self, cursor: &mut Cursor) -> Option<Range<usize>> {
        let name = cursor.while_in(in_name);
        self.meet(&cursor.text[name.clone()])?;
        self.names.push(name.clone());
        if cursor.take("~") {
            cursor.until("~")?;
        }
        Some(name)
    }

    /// Reads `class …`, and says which statement it ends with.
    fn class(&mut self, statement: usize, rest: Range<usize>) -> Option<usize> {
        let text = self.text.clone();
        let mut cursor = Cursor::new(&text, rest);
        let name = self.named(&mut cursor)?;
        let class = self.meet(&text[name])?;
        let after_name = cursor.at;
        let mut label = None;
        cursor.space();
        if cursor.take("[") {
            label = Some(cursor.until("]")?);
            cursor.space();
        }
        if cursor.take(":::") {
            cursor.while_in(|c| in_name(c) || c == '-');
            cursor.space();
        }
        if cursor.take("<<") {
            cursor.until(">>")?;
            cursor.space();
        }
        let mut last = statement;
        let mut body = None;
        if cursor.take("{") {
            let start = cursor.at;
            let end = if cursor.done() {
                last = (statement + 1..self.statements.len())
                    .find(|ix| text[self.statements[*ix].at.clone()] == *"}")?;
                self.statements[last].at.start
            } else {
                let inner = cursor.until("}")?;
                if !cursor.done() {
                    return None;
                }
                inner.end
            };
            body = Some(start..end);
        } else if !cursor.done() {
            return None;
        }
        let class = &mut self.classes[class];
        if class.declared.is_some() && (body.is_none() || class.body.is_some()) {
            // Said twice, which is a thing to leave to whoever wrote it.
            return None;
        }
        class.declared = Some(statement);
        class.label = label;
        class.after_name = after_name;
        class.body = body;
        class.last = last;
        Some(last)
    }

    fn note(&mut self, statement: usize, rest: Range<usize>) -> Option<()> {
        let written = &self.text[rest.clone()];
        let quote = written.find('"')?;
        if !written.ends_with('"') || written.len() < quote + 2 {
            return None;
        }
        let about = match written[..quote].trim() {
            "" => None,
            about => Some(about.strip_prefix("for ")?.trim().to_owned()),
        };
        if let Some(name) = &about {
            let start = rest.start + written.find(name.as_str())?;
            self.names.push(start..start + name.len());
        }
        self.notes.push(Note {
            statement,
            about,
            words: rest.start + quote..rest.end,
        });
        Some(())
    }

    /// `A <|-- B : words`, `A "1" --> "many" B`, or `A : member`.
    fn line(&mut self, statement: usize, at: Range<usize>) -> Option<()> {
        let text = self.text.clone();
        let mut cursor = Cursor::new(&text, at.clone());
        let from = self.named(&mut cursor)?;
        cursor.space();
        if cursor.take(":::") || cursor.done() {
            return None;
        }
        if cursor.take(":") {
            cursor.space();
            let name = text[from].to_owned();
            self.members.push((statement, name, cursor.at..at.end));
            return Some(());
        }
        if cursor.take("\"") {
            cursor.until("\"")?;
            cursor.space();
        }
        let start = cursor.at;
        let mark = |cursor: &mut Cursor, marks: [&'static str; 4]| {
            marks
                .into_iter()
                .find(|mark| cursor.take(mark))
                .unwrap_or("")
        };
        let left = mark(&mut cursor, ["<|", "<", "*", "o"]);
        let dashed = if cursor.take("..") {
            true
        } else if cursor.take("--") {
            false
        } else {
            return None;
        };
        // An `o` that begins the next name is not a mark.
        let right = mark(&mut cursor, ["|>", ">", "*", "o"]);
        let marks = start..cursor.at;
        if right == "o" && cursor.rest().starts_with(in_name) {
            return None;
        }
        cursor.space();
        if cursor.take("\"") {
            cursor.until("\"")?;
            cursor.space();
        }
        let to = self.named(&mut cursor)?;
        cursor.space();
        let words = if cursor.take(":") {
            cursor.space();
            Some(cursor.at..at.end)
        } else if cursor.done() {
            None
        } else {
            return None;
        };
        self.related.push(Related {
            statement,
            from,
            marks,
            relation: Relation {
                left,
                dashed,
                right,
            },
            to,
            words,
        });
        Some(())
    }

    fn find(&self, name: &str) -> Option<&Class> {
        self.classes.iter().find(|class| class.name == name)
    }

    /// The first statement that names a class, before which it can be declared.
    fn first(&self, name: &str) -> Option<&Statement> {
        let at = self
            .names
            .iter()
            .find(|at| self.text[(*at).clone()] == *name)?;
        self.statements
            .iter()
            .find(|statement| statement.at.contains(&at.start))
    }

    fn remove_class(&self, name: &str, edits: &mut Edits) -> Option<()> {
        let class = self.find(name)?;
        if let Some(first) = class.declared {
            let start = self.statements[first].line.start;
            edits.replace(start..self.statements[class.last].line.end, "");
        }
        let mut lost: Vec<&str> = Vec::new();
        for related in &self.related {
            let (from, to) = (
                &self.text[related.from.clone()],
                &self.text[related.to.clone()],
            );
            if from != name && to != name {
                continue;
            }
            edits.remove(&self.text, &self.statements[related.statement]);
            let other = if from == name { to } else { from };
            if other != name && !lost.contains(&other) {
                lost.push(other);
            }
        }
        for other in lost {
            let related = self.related.iter().any(|related| {
                let ends = [
                    &self.text[related.from.clone()],
                    &self.text[related.to.clone()],
                ];
                ends.contains(&other) && !ends.contains(&name)
            });
            if !related && !self.is_said(other) {
                edits.append(&self.text, &format!("class {other}"));
            }
        }
        let about = self
            .about
            .iter()
            .map(|(statement, whose)| (statement, whose))
            .chain(
                self.members
                    .iter()
                    .map(|(statement, whose, _)| (statement, whose)),
            );
        for (statement, whose) in about {
            if whose == name {
                edits.remove(&self.text, &self.statements[*statement]);
            }
        }
        for note in &self.notes {
            if note.about.as_deref() == Some(name) {
                edits.remove(&self.text, &self.statements[note.statement]);
            }
        }
        Some(())
    }

    /// Whether something other than a line between two classes names this one.
    fn is_said(&self, name: &str) -> bool {
        self.find(name)
            .is_some_and(|class| class.declared.is_some())
            || self.members.iter().any(|(_, whose, _)| whose == name)
    }
}

fn in_name(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The lines between two braces, without how far in they are.
pub(super) fn lines_of(body: &str) -> Vec<&str> {
    body.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect()
}

/// The lines of a box as they are written between braces, for a box whose own line is
/// set in by `indent`.
pub(super) fn braced(lines: &[&str], indent: &str) -> String {
    let lines: String = lines
        .iter()
        .map(|line| format!("{indent}    {line}\n"))
        .collect();
    format!("\n{lines}{indent}")
}

impl Reading for Classes {
    fn items(&self) -> Vec<Item> {
        let classes = self.classes.iter().map(|class| Item {
            part: Part::Node(class.name.clone()),
            label: class.label.as_ref().map_or_else(
                || class.name.clone(),
                |at| text::decoded(&self.text[at.clone()]),
            ),
            ends: None,
        });
        let related = self.related.iter().enumerate().map(|(ix, related)| Item {
            part: Part::Link(ix),
            label: related
                .words
                .as_ref()
                .map(|at| text::decoded(&self.text[at.clone()]))
                .unwrap_or_default(),
            ends: Some((
                self.text[related.from.clone()].to_owned(),
                self.text[related.to.clone()].to_owned(),
            )),
        });
        let notes = self.notes.iter().enumerate().map(|(ix, note)| Item {
            part: Part::Note(ix),
            label: text::decoded(&self.text[note.words.clone()]),
            ends: None,
        });
        classes.chain(related).chain(notes).collect()
    }

    fn choices(&self, part: Option<&Part>) -> Vec<Choices> {
        match part {
            None => vec![Choices {
                title: lang::diagrams::direction(),
                chosen: self
                    .direction
                    .as_ref()
                    .map_or(Some("TB"), |at| text::direction_key(&self.text[at.clone()])),
                options: text::DIRECTIONS,
            }],
            Some(Part::Link(ix)) => self
                .related
                .get(*ix)
                .map(|related| Choices {
                    title: lang::diagrams::line(),
                    chosen: related.relation.key(),
                    options: RELATIONS,
                })
                .into_iter()
                .collect(),
            Some(_) => Vec::new(),
        }
    }

    fn additions(&self, part: Option<&Part>) -> Vec<Choice> {
        match part {
            None => vec![choice("class", lang::diagrams::class())],
            Some(Part::Node(_)) => vec![
                choice("class", lang::diagrams::class()),
                choice("note", lang::common::note_label()),
            ],
            Some(_) => Vec::new(),
        }
    }

    fn details(&self, part: &Part) -> Option<String> {
        let Part::Node(name) = part else {
            return None;
        };
        let class = self.find(name)?;
        let mut lines: Vec<&str> = class
            .body
            .as_ref()
            .map(|at| lines_of(&self.text[at.clone()]))
            .unwrap_or_default();
        let members = self.members.iter().filter(|(_, whose, _)| whose == name);
        lines.extend(members.map(|(_, _, at)| &self.text[at.clone()]));
        Some(lines.join("\n"))
    }

    fn edit(&self, edit: &Edit, edits: &mut Edits) -> Option<Option<Part>> {
        let select = match edit {
            Edit::Label { part, text: words } => match part {
                Part::Node(name) => {
                    let class = self.find(name)?;
                    let words = words.trim();
                    if let Some(label) = &class.label {
                        let words = if words.is_empty() { name } else { words };
                        edits.replace(label.clone(), text::quoted(words));
                    } else if text::is_name(words) && self.find(words).is_none() {
                        // Its name is what is written on it, so the name changes, here
                        // and wherever else it is used.
                        for at in &self.names {
                            if self.text[at.clone()] == **name {
                                edits.replace(at.clone(), words);
                            }
                        }
                        return Some(Some(Part::Node(words.to_owned())));
                    } else if words.is_empty() || words == name {
                        return None;
                    } else {
                        let label = format!("[{}]", text::quoted(words));
                        match class.declared {
                            Some(_) => {
                                edits.replace(class.after_name..class.after_name, label);
                            }
                            None => {
                                let line = format!("class {name}{label}");
                                edits.before(&self.text, self.first(name)?, &line);
                            }
                        }
                    }
                    Some(part.clone())
                }
                Part::Link(ix) => {
                    let related = self.related.get(*ix)?;
                    let end = self.statements[related.statement].at.end;
                    let words = text::escaped(words);
                    match (&related.words, words.is_empty()) {
                        (Some(at), false) => edits.replace(at.clone(), words),
                        (Some(at), true) => {
                            let kept = self.text[..at.start].trim_end().trim_end_matches(':');
                            edits.replace(kept.trim_end().len()..end, "");
                        }
                        (None, false) => edits.replace(end..end, format!(" : {words}")),
                        (None, true) => return None,
                    }
                    Some(part.clone())
                }
                Part::Note(ix) => {
                    let words = if words.trim().is_empty() {
                        "…"
                    } else {
                        words
                    };
                    edits.replace(self.notes.get(*ix)?.words.clone(), text::quoted(words));
                    Some(part.clone())
                }
                Part::Group(_) => return None,
            },
            Edit::Details {
                part: Part::Node(name),
                text: lines,
            } => {
                let class = self.find(name)?;
                let lines = lines_of(lines);
                if lines.iter().any(|line| line.contains(['{', '}'])) {
                    return None;
                }
                for (statement, whose, _) in &self.members {
                    if whose == name {
                        edits.remove(&self.text, &self.statements[*statement]);
                    }
                }
                match (&class.body, class.declared) {
                    (Some(at), Some(statement)) => {
                        let indent = self.statements[statement].indent(&self.text);
                        edits.replace(at.clone(), braced(&lines, indent));
                    }
                    (_, Some(statement)) if !lines.is_empty() => {
                        let statement = &self.statements[statement];
                        let body = braced(&lines, statement.indent(&self.text));
                        edits.replace(statement.at.end..statement.at.end, format!(" {{{body}}}"));
                    }
                    (_, None) => {
                        let first = self.first(name)?;
                        let line = if lines.is_empty() {
                            format!("class {name}")
                        } else {
                            let body = braced(&lines, first.indent(&self.text));
                            format!("class {name} {{{body}}}")
                        };
                        edits.before(&self.text, first, &line);
                    }
                    _ => {}
                }
                Some(Part::Node(name.clone()))
            }
            Edit::Remove { part } => {
                match part {
                    Part::Node(name) => self.remove_class(name, edits)?,
                    Part::Link(ix) => {
                        let related = self.related.get(*ix)?;
                        let mut left: Vec<String> = Vec::new();
                        for end in [&related.from, &related.to] {
                            let name = &self.text[end.clone()];
                            let elsewhere = self.is_said(name)
                                || self.related.iter().enumerate().any(|(other, related)| {
                                    other != *ix
                                        && (self.text[related.from.clone()] == *name
                                            || self.text[related.to.clone()] == *name)
                                });
                            let line = format!("class {name}");
                            if !elsewhere && !left.contains(&line) {
                                left.push(line);
                            }
                        }
                        let statement = &self.statements[related.statement];
                        edits.rewrite(&self.text, statement, &left);
                    }
                    Part::Note(ix) => {
                        let statement = self.notes.get(*ix)?.statement;
                        edits.remove(&self.text, &self.statements[statement]);
                    }
                    Part::Group(_) => return None,
                }
                None
            }
            Edit::Add {
                key: "note",
                beside,
            } => {
                let Some(Part::Node(name)) = beside else {
                    return None;
                };
                edits.append(&self.text, &format!("note for {name} \"New note\""));
                Some(Part::Note(self.notes.len()))
            }
            Edit::Add {
                key: "class",
                beside,
            } => {
                let name = text::unused("Class", |name| self.find(name).is_some());
                edits.append(&self.text, &format!("class {name}"));
                match beside {
                    None => {}
                    Some(Part::Node(from)) => {
                        edits.append(&self.text, &format!("{from} --> {name}"));
                    }
                    Some(_) => return None,
                }
                Some(Part::Node(name))
            }
            Edit::Connect { from, to } => {
                edits.append(&self.text, &format!("{from} --> {to}"));
                Some(Part::Link(self.related.len()))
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
            Edit::Choose {
                part: Some(Part::Link(ix)),
                key,
            } => {
                let related = self.related.get(*ix)?;
                let relation = related.relation.chosen(key)?;
                edits.replace(related.marks.clone(), relation.written());
                Some(Part::Link(*ix))
            }
            Edit::Reverse {
                part: Part::Link(ix),
            } => {
                let related = self.related.get(*ix)?;
                let turned = related.relation.turned();
                if turned == related.relation {
                    return None;
                }
                edits.replace(related.marks.clone(), turned.written());
                Some(Part::Link(*ix))
            }
            _ => return None,
        };
        Some(select)
    }
}

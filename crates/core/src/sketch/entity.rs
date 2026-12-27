//! Entity relationship diagrams: entities, their attributes, and how many of one go
//! with how many of another.

use crate::lang;
use std::ops::Range;

use super::class::{braced, lines_of};
use super::text::{self, Cursor, Edits, Statement, statements};
use super::{Choice, Choices, Edit, Item, Part, Reading, choice};

const FROM: &[Choice] = &[
    choice("from-one", lang::diagrams::one()),
    choice("from-maybe", lang::diagrams::none_or_one()),
    choice("from-many", lang::diagrams::one_or_more()),
    choice("from-any", lang::diagrams::any_number()),
];
const TO: &[Choice] = &[
    choice("to-one", lang::diagrams::one()),
    choice("to-maybe", lang::diagrams::none_or_one()),
    choice("to-many", lang::diagrams::one_or_more()),
    choice("to-any", lang::diagrams::any_number()),
];
const LINES: &[Choice] = &[
    choice("solid", lang::diagrams::solid()),
    choice("dashed", lang::diagrams::dashed()),
];

/// How many, as it is written at the left end of a line and at the right.
const COUNTS: [(&str, &str, &str); 4] = [
    ("one", "||", "||"),
    ("maybe", "|o", "o|"),
    ("many", "}|", "|{"),
    ("any", "}o", "o{"),
];

struct Entity {
    name: String,
    declared: Option<usize>,
    label: Option<Range<usize>>,
    after_name: usize,
    body: Option<Range<usize>>,
    last: usize,
}

struct Related {
    statement: usize,
    from: Range<usize>,
    left: Range<usize>,
    line: Range<usize>,
    right: Range<usize>,
    to: Range<usize>,
    words: Option<Range<usize>>,
}

pub(super) struct Entities {
    text: String,
    statements: Vec<Statement>,
    entities: Vec<Entity>,
    names: Vec<Range<usize>>,
    related: Vec<Related>,
    about: Vec<(usize, String)>,
    direction: Option<Range<usize>>,
}

impl Entities {
    pub fn read(text: &str) -> Option<Entities> {
        let mut read = Entities {
            text: text.to_owned(),
            statements: statements(text, false),
            entities: Vec::new(),
            names: Vec::new(),
            related: Vec::new(),
            about: Vec::new(),
            direction: None,
        };
        let mut ix = 1;
        while ix < read.statements.len() {
            let at = read.statements[ix].at.clone();
            let body = &text[at.clone()];
            let (word, rest) = text::first_word(body);
            let rest = at.start + rest..at.end;
            match word {
                "direction" => read.direction = Some(rest),
                "classDef" => {}
                "subgraph" => return None,
                "style" | "class" => {
                    let (name, _) = text::first_word(&text[rest.clone()]);
                    if name.contains(',') {
                        return None;
                    }
                    read.names.push(rest.start..rest.start + name.len());
                    read.about.push((ix, name.to_owned()));
                }
                _ if word.starts_with("accTitle") => {}
                _ => ix = read.line(ix, at)?,
            }
            ix += 1;
        }
        Some(read)
    }

    fn meet(&mut self, name: &str) -> usize {
        self.entities
            .iter()
            .position(|entity| entity.name == name)
            .unwrap_or_else(|| {
                self.entities.push(Entity {
                    name: name.to_owned(),
                    declared: None,
                    label: None,
                    after_name: 0,
                    body: None,
                    last: 0,
                });
                self.entities.len() - 1
            })
    }

    fn named(&mut self, cursor: &mut Cursor) -> Option<(Range<usize>, usize)> {
        let start = cursor.at;
        loop {
            cursor.while_in(|c| c.is_alphanumeric() || c == '_');
            let mut next = cursor.rest().chars();
            if cursor.at > start
                && next.next() == Some('-')
                && next.next().is_some_and(char::is_alphanumeric)
            {
                cursor.at += 1;
            } else {
                break;
            }
        }
        let name = start..cursor.at;
        if name.is_empty() {
            return None;
        }
        self.names.push(name.clone());
        let ix = self.meet(&cursor.text[name.clone()]);
        Some((name, ix))
    }

    fn line(&mut self, statement: usize, at: Range<usize>) -> Option<usize> {
        let text = self.text.clone();
        let mut cursor = Cursor::new(&text, at.clone());
        let (from, ix) = self.named(&mut cursor)?;
        let after_name = cursor.at;
        let mut label = None;
        if cursor.take("[") {
            label = Some(cursor.until("]")?);
        }
        cursor.space();
        if cursor.take(":::") {
            return None;
        }
        if cursor.done() || cursor.rest().starts_with('{') {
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
            }
            let entity = &mut self.entities[ix];
            if entity.declared.is_some() {
                return None;
            }
            entity.declared = Some(statement);
            entity.label = label;
            entity.after_name = after_name;
            entity.body = body;
            entity.last = last;
            return Some(last);
        }
        if label.is_some() {
            return None;
        }
        let mut one_of = |marks: &[&str]| {
            let start = cursor.at;
            marks
                .iter()
                .any(|mark| cursor.take(mark))
                .then_some(start..cursor.at)
        };
        let left = one_of(&["||", "|o", "}|", "}o"])?;
        let line = one_of(&["--", ".."])?;
        let right = one_of(&["||", "o|", "|{", "o{"])?;
        cursor.space();
        let (to, _) = self.named(&mut cursor)?;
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
            left,
            line,
            right,
            to,
            words,
        });
        Some(statement)
    }

    fn find(&self, name: &str) -> Option<&Entity> {
        self.entities.iter().find(|entity| entity.name == name)
    }

    fn is_declared(&self, name: &str) -> bool {
        self.find(name)
            .is_some_and(|entity| entity.declared.is_some())
    }

    fn first(&self, name: &str) -> Option<&Statement> {
        let at = self
            .names
            .iter()
            .find(|at| self.text[(*at).clone()] == *name)?;
        self.statements
            .iter()
            .find(|statement| statement.at.contains(&at.start))
    }

    fn remove_entity(&self, name: &str, edits: &mut Edits) -> Option<()> {
        let entity = self.find(name)?;
        if let Some(first) = entity.declared {
            let start = self.statements[first].line.start;
            edits.replace(start..self.statements[entity.last].line.end, "");
        }
        let mut lost: Vec<&str> = Vec::new();
        for related in &self.related {
            let ends = [
                &self.text[related.from.clone()],
                &self.text[related.to.clone()],
            ];
            if !ends.contains(&name) {
                continue;
            }
            edits.remove(&self.text, &self.statements[related.statement]);
            for other in ends {
                if other != name && !lost.contains(&other) {
                    lost.push(other);
                }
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
            if !related && !self.is_declared(other) {
                edits.append(&self.text, other);
            }
        }
        for (statement, whose) in &self.about {
            if whose == name {
                edits.remove(&self.text, &self.statements[*statement]);
            }
        }
        Some(())
    }
}

fn counted(prefix: &[Choice], count: Option<&str>) -> Option<&'static str> {
    let count = count?;
    prefix
        .iter()
        .map(|choice| choice.key)
        .find(|key| key.split_once('-').is_some_and(|(_, of)| of == count))
}

/// Words for a line: one word is written as it is, and more between quotes.
fn related_as(words: &str) -> String {
    if text::is_name(words) {
        words.to_owned()
    } else {
        text::quoted(words)
    }
}

impl Reading for Entities {
    fn items(&self) -> Vec<Item> {
        let entities = self.entities.iter().map(|entity| Item {
            part: Part::Node(entity.name.clone()),
            label: entity.label.as_ref().map_or_else(
                || entity.name.clone(),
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
        entities.chain(related).collect()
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
            Some(Part::Link(ix)) => {
                let Some(related) = self.related.get(*ix) else {
                    return Vec::new();
                };
                let left = &self.text[related.left.clone()];
                let right = &self.text[related.right.clone()];
                let dashed = &self.text[related.line.clone()] == "..";
                vec![
                    Choices {
                        title: lang::diagrams::from(),
                        chosen: counted(
                            FROM,
                            COUNTS.iter().find(|(_, at, _)| *at == left).map(|c| c.0),
                        ),
                        options: FROM,
                    },
                    Choices {
                        title: lang::diagrams::line(),
                        chosen: Some(if dashed { "dashed" } else { "solid" }),
                        options: LINES,
                    },
                    Choices {
                        title: lang::diagrams::to(),
                        chosen: counted(
                            TO,
                            COUNTS.iter().find(|(_, _, at)| *at == right).map(|c| c.0),
                        ),
                        options: TO,
                    },
                ]
            }
            Some(_) => Vec::new(),
        }
    }

    fn additions(&self, part: Option<&Part>) -> Vec<Choice> {
        match part {
            None | Some(Part::Node(_)) => vec![choice("entity", lang::diagrams::entity())],
            Some(_) => Vec::new(),
        }
    }

    fn details(&self, part: &Part) -> Option<String> {
        let Part::Node(name) = part else {
            return None;
        };
        let body = self.find(name)?.body.as_ref();
        Some(
            body.map(|at| lines_of(&self.text[at.clone()]).join("\n"))
                .unwrap_or_default(),
        )
    }

    fn edit(&self, edit: &Edit, edits: &mut Edits) -> Option<Option<Part>> {
        let select = match edit {
            Edit::Label { part, text: words } => match part {
                Part::Node(name) => {
                    let entity = self.find(name)?;
                    let words = words.trim();
                    if let Some(label) = &entity.label {
                        let words = if words.is_empty() { name } else { words };
                        edits.replace(label.clone(), text::quoted(words));
                    } else if text::is_name(words) && self.find(words).is_none() {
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
                        if entity.declared.is_some() {
                            edits.replace(entity.after_name..entity.after_name, label);
                        } else {
                            let line = format!("{name}{label}");
                            edits.before(&self.text, self.first(name)?, &line);
                        }
                    }
                    Some(part.clone())
                }
                Part::Link(ix) => {
                    let related = self.related.get(*ix)?;
                    let end = self.statements[related.statement].at.end;
                    match (&related.words, words.trim()) {
                        // The words are not left out: older readers of Mermaid need them.
                        (Some(at), words) => edits.replace(at.clone(), related_as(words)),
                        (None, "") => return None,
                        (None, words) => {
                            edits.replace(end..end, format!(" : {}", related_as(words)));
                        }
                    }
                    Some(part.clone())
                }
                _ => return None,
            },
            Edit::Details {
                part: Part::Node(name),
                text: lines,
            } => {
                let entity = self.find(name)?;
                let lines = lines_of(lines);
                if lines.iter().any(|line| line.contains(['{', '}'])) {
                    return None;
                }
                match (&entity.body, entity.declared) {
                    (Some(at), Some(statement)) if !lines.is_empty() => {
                        let indent = self.statements[statement].indent(&self.text);
                        edits.replace(at.clone(), braced(&lines, indent));
                    }
                    (Some(at), Some(_)) => {
                        // Empty braces are not needed, and not every reader takes them.
                        let before = self.text[..at.start - 1].trim_end().len();
                        edits.replace(before..at.end + 1, "");
                    }
                    (_, Some(statement)) if !lines.is_empty() => {
                        let statement = &self.statements[statement];
                        let body = braced(&lines, statement.indent(&self.text));
                        edits.replace(statement.at.end..statement.at.end, format!(" {{{body}}}"));
                    }
                    (_, None) if !lines.is_empty() => {
                        let first = self.first(name)?;
                        let body = braced(&lines, first.indent(&self.text));
                        edits.before(&self.text, first, &format!("{name} {{{body}}}"));
                    }
                    _ => {}
                }
                Some(Part::Node(name.clone()))
            }
            Edit::Remove { part } => {
                match part {
                    Part::Node(name) => self.remove_entity(name, edits)?,
                    Part::Link(ix) => {
                        let related = self.related.get(*ix)?;
                        let mut left: Vec<String> = Vec::new();
                        for end in [&related.from, &related.to] {
                            let name = self.text[end.clone()].to_owned();
                            let elsewhere = self.is_declared(&name)
                                || self.related.iter().enumerate().any(|(other, related)| {
                                    other != *ix
                                        && (self.text[related.from.clone()] == name
                                            || self.text[related.to.clone()] == name)
                                });
                            if !elsewhere && !left.contains(&name) {
                                left.push(name);
                            }
                        }
                        let statement = &self.statements[related.statement];
                        edits.rewrite(&self.text, statement, &left);
                    }
                    _ => return None,
                }
                None
            }
            Edit::Add {
                key: "entity",
                beside,
            } => {
                let name = text::unused("ENTITY", |name| self.find(name).is_some());
                match beside {
                    None => edits.append(&self.text, &name),
                    Some(Part::Node(from)) => {
                        edits.append(&self.text, &format!("{from} ||--o{{ {name} : has"));
                    }
                    Some(_) => return None,
                }
                Some(Part::Node(name))
            }
            Edit::Connect { from, to } => {
                edits.append(&self.text, &format!("{from} ||--o{{ {to} : has"));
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
                let count = |name: &str| COUNTS.iter().find(|(count, ..)| *count == name);
                if let Some(name) = key.strip_prefix("from-") {
                    edits.replace(related.left.clone(), count(name)?.1);
                } else if let Some(name) = key.strip_prefix("to-") {
                    edits.replace(related.right.clone(), count(name)?.2);
                } else {
                    LINES.iter().find(|choice| choice.key == *key)?;
                    let line = if *key == "dashed" { ".." } else { "--" };
                    edits.replace(related.line.clone(), line);
                }
                Some(Part::Link(*ix))
            }
            Edit::Reverse {
                part: Part::Link(ix),
            } => {
                let related = self.related.get(*ix)?;
                edits.replace(related.from.clone(), &self.text[related.to.clone()]);
                edits.replace(related.to.clone(), &self.text[related.from.clone()]);
                Some(Part::Link(*ix))
            }
            _ => return None,
        };
        Some(select)
    }

    /// `entity-NOTE-1` is the second entity, `NOTE`.
    fn named(&self, drawn: &str) -> String {
        drawn
            .strip_prefix("entity-")
            .and_then(|rest| rest.rsplit_once('-'))
            .map_or(drawn, |(name, _)| name)
            .to_owned()
    }
}

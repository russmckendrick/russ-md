//! Sequence diagrams: who takes part, what they say, and notes.

use crate::lang;
use std::ops::Range;

use super::text::{self, Edits, Statement, statements};
use super::{Choice, Choices, Edit, Item, Part, Reading, choice};

/// Longest first, since the short ones are parts of the long ones.
const ARROWS: [&str; 10] = [
    "<<-->>", "<<->>", "-->>", "->>", "-->", "--x", "--)", "->", "-x", "-)",
];

const LINES: &[Choice] = &[
    choice("->>", lang::diagrams::arrow()),
    choice("-->>", lang::diagrams::dotted_arrow()),
    choice("-)", lang::diagrams::open_arrow()),
    choice("--)", lang::diagrams::dotted_open_arrow()),
    choice("-x", lang::diagrams::cross()),
    choice("--x", lang::diagrams::dotted_cross()),
    choice("->", lang::diagrams::line()),
    choice("-->", lang::diagrams::dotted_line()),
    choice("<<->>", lang::diagrams::both_ways()),
    choice("<<-->>", lang::diagrams::dotted_both_ways()),
];

const KINDS: &[Choice] = &[
    choice("participant", lang::diagrams::square()),
    choice("actor", lang::diagrams::person()),
];

struct Taker {
    name: String,
    /// The statement that declares them, if one does, and what is in it.
    declared: Option<Declared>,
}

struct Declared {
    statement: usize,
    keyword: Range<usize>,
    /// The name, up to the end of the statement.
    rest: Range<usize>,
    alias: Option<Range<usize>>,
}

struct Message {
    statement: usize,
    from: Range<usize>,
    arrow: Range<usize>,
    /// `+` or `-`, which start a bar on the line of whoever is spoken to and end one on
    /// the line of whoever speaks.
    mark: Range<usize>,
    to: Range<usize>,
    words: Range<usize>,
}

struct Note {
    statement: usize,
    who: Range<usize>,
    words: Range<usize>,
}

pub(super) struct Sequence {
    text: String,
    statements: Vec<Statement>,
    takers: Vec<Taker>,
    messages: Vec<Message>,
    notes: Vec<Note>,
    /// `activate` and `deactivate`, and whose line each is on.
    bars: Vec<(usize, String)>,
}

impl Sequence {
    pub fn read(text: &str) -> Option<Sequence> {
        let mut read = Sequence {
            text: text.to_owned(),
            statements: statements(text, false),
            takers: Vec::new(),
            messages: Vec::new(),
            notes: Vec::new(),
            bars: Vec::new(),
        };
        let mut open = 0usize;
        for ix in 1..read.statements.len() {
            let at = read.statements[ix].at.clone();
            let body = &text[at.clone()];
            let (word, rest) = text::first_word(body);
            let rest = at.start + rest..at.end;
            match word.to_lowercase().as_str() {
                "participant" | "actor" => {
                    let keyword = at.start..at.start + word.len();
                    read.declare(ix, keyword, rest)?;
                }
                "create" => {
                    let (kind, after) = text::first_word(&text[rest.clone()]);
                    let keyword = rest.start..rest.start + kind.len();
                    if !matches!(kind, "participant" | "actor") {
                        return None;
                    }
                    read.declare(ix, keyword, rest.start + after..rest.end)?;
                }
                "destroy" | "activate" | "deactivate" => {
                    let name = text[rest].to_owned();
                    read.meet(&name);
                    read.bars.push((ix, name));
                }
                "note" => read.note(ix, rest)?,
                "loop" | "alt" | "opt" | "par" | "critical" | "break" | "rect" | "box" => open += 1,
                "else" | "and" | "option" | "autonumber" => {}
                "end" if rest.is_empty() => open = open.checked_sub(1)?,
                _ if word.starts_with("accTitle") || word.starts_with("title") => {}
                _ => read.message(ix, at)?,
            }
        }
        (open == 0).then_some(read)
    }

    fn meet(&mut self, name: &str) -> &mut Taker {
        let ix = self
            .takers
            .iter()
            .position(|taker| taker.name == name)
            .unwrap_or_else(|| {
                self.takers.push(Taker {
                    name: name.to_owned(),
                    declared: None,
                });
                self.takers.len() - 1
            });
        &mut self.takers[ix]
    }

    fn declare(
        &mut self,
        statement: usize,
        keyword: Range<usize>,
        rest: Range<usize>,
    ) -> Option<()> {
        let written = &self.text[rest.clone()];
        if written.is_empty() || written.contains("@{") {
            return None;
        }
        let split = written.find(" as ");
        let name = written[..split.unwrap_or(written.len())].trim().to_owned();
        let alias = split.map(|split| {
            let words = &written[split + 4..];
            let start = rest.start + split + 4 + (words.len() - words.trim_start().len());
            start..rest.end
        });
        self.meet(&name).declared = Some(Declared {
            statement,
            keyword,
            rest,
            alias,
        });
        Some(())
    }

    fn note(&mut self, statement: usize, rest: Range<usize>) -> Option<()> {
        let written = &self.text[rest.clone()];
        let lower = written.to_lowercase();
        let lead = ["right of ", "left of ", "over "]
            .into_iter()
            .find(|place| lower.starts_with(place))?
            .len();
        let colon = written.find(':')?;
        let who = trimmed(&self.text, rest.start + lead..rest.start + colon);
        let words = trimmed(&self.text, rest.start + colon + 1..rest.end);
        let named: Vec<String> = self.text[who.clone()]
            .split(',')
            .map(|name| name.trim().to_owned())
            .collect();
        for name in named {
            self.meet(&name);
        }
        self.notes.push(Note {
            statement,
            who,
            words,
        });
        Some(())
    }

    fn message(&mut self, statement: usize, at: Range<usize>) -> Option<()> {
        let body = &self.text[at.clone()];
        let colon = body.find(':')?;
        let (start, arrow) = body[..colon].char_indices().find_map(|(ix, _)| {
            ARROWS
                .iter()
                .find(|arrow| body[ix..colon].starts_with(**arrow))
                .map(|arrow| (ix, *arrow))
        })?;
        let from = trimmed(&self.text, at.start..at.start + start);
        let arrow = at.start + start..at.start + start + arrow.len();
        let marked = self.text[arrow.end..].starts_with(['+', '-']);
        let mark = arrow.end..arrow.end + usize::from(marked);
        let to = trimmed(&self.text, mark.end..at.start + colon);
        let words = trimmed(&self.text, at.start + colon + 1..at.end);
        let names = [from.clone(), to.clone()].map(|name| self.text[name].to_owned());
        for name in &names {
            if name.is_empty() || name.contains(['(', ')', '<', '>', '|', '\\', '/']) {
                return None;
            }
            self.meet(name);
        }
        self.messages.push(Message {
            statement,
            from,
            arrow,
            mark,
            to,
            words,
        });
        Some(())
    }

    fn taker(&self, name: &str) -> Option<&Taker> {
        self.takers.iter().find(|taker| taker.name == name)
    }

    /// Declares everyone who is only named by what they say, in the order they are
    /// drawn in, so that one of them can be given a line of their own without moving.
    /// `name` is declared as `with`, or left out if that is empty.
    fn declare_all(&self, name: &str, with: &str, edits: &mut Edits) {
        let mut last: Option<&Declared> = None;
        for taker in &self.takers {
            if let Some(declared) = &taker.declared {
                last = Some(declared);
                continue;
            }
            let line = if taker.name == name {
                if with.is_empty() {
                    continue;
                }
                with.to_owned()
            } else {
                format!("participant {}", taker.name)
            };
            match last {
                Some(declared) => {
                    edits.after(&self.text, &self.statements[declared.statement], &line);
                }
                None => match self.statements.get(1) {
                    Some(first) => edits.before(&self.text, first, &line),
                    None => edits.append(&self.text, &line),
                },
            }
        }
    }

    /// Bars that start or end with the statements in `gone` and not both: the other end is
    /// taken away too, since Mermaid refuses a bar that ends before it starts.
    fn unbar(&self, gone: &[usize], edits: &mut Edits) {
        // Each start or end of a bar: its statement, whose line it is on, and its mark.
        let mut turns: Vec<(usize, &str, bool, Option<&Range<usize>>)> = Vec::new();
        for message in &self.messages {
            let whose = match &self.text[message.mark.clone()] {
                "+" => &message.to,
                "-" => &message.from,
                _ => continue,
            };
            let starts = whose == &message.to;
            let whose = &self.text[whose.clone()];
            turns.push((message.statement, whose, starts, Some(&message.mark)));
        }
        for (statement, whose) in &self.bars {
            let (word, _) = text::first_word(&self.text[self.statements[*statement].at.clone()]);
            match word.to_lowercase().as_str() {
                "activate" => turns.push((*statement, whose, true, None)),
                "deactivate" => turns.push((*statement, whose, false, None)),
                _ => {}
            }
        }
        turns.sort_by_key(|turn| turn.0);
        let mut open: Vec<usize> = Vec::new();
        for (ix, turn) in turns.iter().enumerate() {
            if turn.2 {
                open.push(ix);
                continue;
            }
            let Some(at) = open.iter().rposition(|other| turns[*other].1 == turn.1) else {
                continue;
            };
            let start = &turns[open.remove(at)];
            let other = match (gone.contains(&start.0), gone.contains(&turn.0)) {
                (true, false) => turn,
                (false, true) => start,
                _ => continue,
            };
            match other.3 {
                Some(mark) => edits.replace(mark.clone(), ""),
                None => edits.remove(&self.text, &self.statements[other.0]),
            }
        }
    }

    fn remove_taker(&self, name: &str, edits: &mut Edits) -> Option<()> {
        let taker = self.taker(name)?;
        if let Some(declared) = &taker.declared {
            edits.remove(&self.text, &self.statements[declared.statement]);
        }
        let mut gone = Vec::new();
        for message in &self.messages {
            if self.text[message.from.clone()] == *name || self.text[message.to.clone()] == *name {
                edits.remove(&self.text, &self.statements[message.statement]);
                gone.push(message.statement);
            }
        }
        for note in &self.notes {
            let who: Vec<&str> = self.text[note.who.clone()]
                .split(',')
                .map(str::trim)
                .collect();
            let left: Vec<&str> = who.iter().copied().filter(|other| *other != name).collect();
            if left.is_empty() {
                edits.remove(&self.text, &self.statements[note.statement]);
            } else if left.len() < who.len() {
                edits.replace(note.who.clone(), left.join(","));
            }
        }
        for (statement, whose) in &self.bars {
            if whose == name {
                edits.remove(&self.text, &self.statements[*statement]);
                gone.push(*statement);
            }
        }
        self.unbar(&gone, edits);
        // Someone who only ever spoke with this one stays in the diagram.
        let named = |other: &str| {
            self.messages
                .iter()
                .filter(|message| !gone.contains(&message.statement))
                .any(|message| {
                    self.text[message.from.clone()] == *other
                        || self.text[message.to.clone()] == *other
                })
        };
        if self
            .takers
            .iter()
            .any(|other| other.name != name && other.declared.is_none() && !named(&other.name))
        {
            self.declare_all(name, "", edits);
        }
        Some(())
    }
}

/// `range` without the spaces at its ends.
fn trimmed(text: &str, range: Range<usize>) -> Range<usize> {
    let words = &text[range.clone()];
    let start = range.start + (words.len() - words.trim_start().len());
    start..start + words.trim().len()
}

fn spoken(words: &str) -> String {
    let words = text::escaped(words);
    // A message has to have words, and a space is not enough.
    if words.is_empty() {
        "…".to_owned()
    } else {
        words
    }
}

impl Reading for Sequence {
    fn items(&self) -> Vec<Item> {
        let takers = self.takers.iter().map(|taker| Item {
            part: Part::Node(taker.name.clone()),
            label: taker
                .declared
                .as_ref()
                .and_then(|declared| declared.alias.clone())
                .map_or_else(
                    || taker.name.clone(),
                    |alias| text::decoded(&self.text[alias]),
                ),
            ends: None,
        });
        let messages = self.messages.iter().enumerate().map(|(ix, message)| Item {
            part: Part::Link(ix),
            label: text::decoded(&self.text[message.words.clone()]),
            ends: Some((
                self.text[message.from.clone()].to_owned(),
                self.text[message.to.clone()].to_owned(),
            )),
        });
        let notes = self.notes.iter().enumerate().map(|(ix, note)| Item {
            part: Part::Note(ix),
            label: text::decoded(&self.text[note.words.clone()]),
            ends: None,
        });
        takers.chain(messages).chain(notes).collect()
    }

    fn choices(&self, part: Option<&Part>) -> Vec<Choices> {
        let one = |title, chosen: &str, options: &'static [Choice]| {
            vec![Choices {
                title,
                chosen: options
                    .iter()
                    .map(|choice| choice.key)
                    .find(|key| *key == chosen),
                options,
            }]
        };
        match part {
            Some(Part::Node(name)) => {
                let kind = self
                    .taker(name)
                    .and_then(|taker| taker.declared.as_ref())
                    .map_or("participant", |declared| {
                        &self.text[declared.keyword.clone()]
                    });
                one(lang::diagrams::drawn_as(), kind, KINDS)
            }
            Some(Part::Link(ix)) => match self.messages.get(*ix) {
                Some(message) => one(
                    lang::diagrams::line(),
                    &self.text[message.arrow.clone()],
                    LINES,
                ),
                None => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    fn additions(&self, part: Option<&Part>) -> Vec<Choice> {
        match part {
            None => KINDS.to_vec(),
            Some(Part::Node(_) | Part::Link(_)) => vec![choice("note", lang::common::note_label())],
            Some(_) => Vec::new(),
        }
    }

    fn edit(&self, edit: &Edit, edits: &mut Edits) -> Option<Option<Part>> {
        let select = match edit {
            Edit::Label { part, text: words } => {
                match part {
                    Part::Node(name) => {
                        let words = spoken(words);
                        match &self.taker(name)?.declared {
                            Some(declared) => {
                                edits.replace(declared.rest.clone(), format!("{name} as {words}"));
                            }
                            None => {
                                let line = format!("participant {name} as {words}");
                                self.declare_all(name, &line, edits);
                            }
                        }
                    }
                    Part::Link(ix) => {
                        let at = self.messages.get(*ix)?.words.clone();
                        write_words(&self.text, at, &spoken(words), edits);
                    }
                    Part::Note(ix) => {
                        let at = self.notes.get(*ix)?.words.clone();
                        write_words(&self.text, at, &spoken(words), edits);
                    }
                    Part::Group(_) => return None,
                }
                Some(part.clone())
            }
            Edit::Remove { part } => {
                let statement = match part {
                    Part::Node(name) => {
                        self.remove_taker(name, edits)?;
                        return Some(None);
                    }
                    Part::Link(ix) => {
                        let message = self.messages.get(*ix)?;
                        // Someone with nothing left to say stays in the diagram.
                        for name in [&message.from, &message.to] {
                            let name = &self.text[name.clone()];
                            let said = self.messages.iter().filter(|other| {
                                self.text[other.from.clone()] == *name
                                    || self.text[other.to.clone()] == *name
                            });
                            if self.taker(name)?.declared.is_none() && said.count() == 1 {
                                self.declare_all("", "", edits);
                                break;
                            }
                        }
                        self.unbar(&[message.statement], edits);
                        message.statement
                    }
                    Part::Note(ix) => self.notes.get(*ix)?.statement,
                    Part::Group(_) => return None,
                };
                edits.remove(&self.text, &self.statements[statement]);
                None
            }
            Edit::Add {
                key: "note",
                beside,
            } => {
                let (who, after, ix) = match beside.as_ref()? {
                    Part::Node(name) => {
                        let last = self.messages.iter().rfind(|message| {
                            self.text[message.from.clone()] == **name
                                || self.text[message.to.clone()] == **name
                        });
                        (
                            format!("right of {name}"),
                            last.map(|message| message.statement),
                            self.notes.len(),
                        )
                    }
                    Part::Link(ix) => {
                        let message = self.messages.get(*ix)?;
                        let (from, to) = (
                            &self.text[message.from.clone()],
                            &self.text[message.to.clone()],
                        );
                        let who = if from == to {
                            format!("over {from}")
                        } else {
                            format!("over {from},{to}")
                        };
                        (who, Some(message.statement), 0)
                    }
                    _ => return None,
                };
                let line = format!("Note {who}: New note");
                match after {
                    Some(after) => edits.after(&self.text, &self.statements[after], &line),
                    None => edits.append(&self.text, &line),
                }
                let before = after.map_or(ix, |after| {
                    self.notes
                        .iter()
                        .filter(|note| note.statement < after)
                        .count()
                });
                Some(Part::Note(before))
            }
            Edit::Add { key, beside: None } => {
                KINDS.iter().find(|choice| choice.key == *key)?;
                let name = text::unused("P", |name| self.taker(name).is_some());
                let line = format!("{key} {name} as New");
                match self.takers.last().and_then(|taker| taker.declared.as_ref()) {
                    Some(declared) => {
                        edits.after(&self.text, &self.statements[declared.statement], &line);
                    }
                    // Someone is drawn where they are first named, so the last is last.
                    None => edits.append(&self.text, &line),
                }
                Some(Part::Node(name))
            }
            Edit::Connect { from, to } => {
                edits.append(&self.text, &format!("{from}->>{to}: New message"));
                Some(Part::Link(self.messages.len()))
            }
            Edit::Choose {
                part: Some(part),
                key,
            } => {
                match part {
                    Part::Node(name) => {
                        KINDS.iter().find(|choice| choice.key == *key)?;
                        match &self.taker(name)?.declared {
                            Some(declared) => edits.replace(declared.keyword.clone(), *key),
                            None => self.declare_all(name, &format!("{key} {name}"), edits),
                        }
                    }
                    Part::Link(ix) => {
                        LINES.iter().find(|choice| choice.key == *key)?;
                        edits.replace(self.messages.get(*ix)?.arrow.clone(), *key);
                    }
                    _ => return None,
                }
                Some(part.clone())
            }
            Edit::Reverse {
                part: Part::Link(ix),
            } => {
                let message = self.messages.get(*ix)?;
                edits.replace(message.from.clone(), &self.text[message.to.clone()]);
                edits.replace(message.to.clone(), &self.text[message.from.clone()]);
                // A bar would be left on the wrong line.
                if !message.mark.is_empty() {
                    edits.replace(message.mark.clone(), "");
                    self.unbar(&[message.statement], edits);
                }
                Some(Part::Link(*ix))
            }
            Edit::Move {
                part: Part::Link(ix),
                later,
            } => {
                let other = if *later { ix + 1 } else { ix.checked_sub(1)? };
                let here = self.messages.get(*ix)?;
                let there = self.messages.get(other)?;
                // The two change places, and whatever loop or choice each is in stays.
                let here = self.statements[here.statement].at.clone();
                let there = self.statements[there.statement].at.clone();
                edits.replace(here.clone(), &self.text[there.clone()]);
                edits.replace(there, &self.text[here]);
                Some(Part::Link(other))
            }
            _ => return None,
        };
        Some(select)
    }

    fn named(&self, drawn: &str) -> String {
        drawn
            .strip_prefix("actor-top-")
            .or_else(|| drawn.strip_prefix("actor-bottom-"))
            .unwrap_or(drawn)
            .to_owned()
    }
}

/// Writes words after a colon, which has a space after it only if one was there.
fn write_words(text: &str, at: Range<usize>, words: &str, edits: &mut Edits) {
    let space = if at.is_empty() && text[..at.start].ends_with(':') {
        " "
    } else {
        ""
    };
    edits.replace(at, format!("{space}{words}"));
}

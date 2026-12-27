//! Mind maps: an outline, where how far in a line is says what it is under.

use crate::lang;
use std::ops::Range;

use super::text::{self, Edits, Statement, statements};
use super::{Choice, Choices, Edit, Item, Part, Reading, choice};

const BRACKETS: &[(&str, &str, &str)] = &[
    ("bang", "))", "(("),
    ("cloud", ")", "("),
    ("circle", "((", "))"),
    ("rounded", "(", ")"),
    ("hexagon", "{{", "}}"),
    ("box", "[", "]"),
];

const SHAPES: &[Choice] = &[
    choice("plain", lang::diagrams::plain()),
    choice("rounded", lang::diagrams::rounded()),
    choice("box", lang::diagrams::square()),
    choice("circle", lang::diagrams::circle()),
    choice("hexagon", lang::diagrams::hexagon()),
    choice("cloud", lang::diagrams::cloud()),
    choice("bang", lang::diagrams::bang()),
];

struct Idea {
    statement: usize,
    indent: usize,
    parent: Option<usize>,
    /// The name before the brackets, which may be nothing.
    name: Range<usize>,
    shape: &'static str,
    words: Range<usize>,
}

pub(super) struct MindMap {
    text: String,
    statements: Vec<Statement>,
    ideas: Vec<Idea>,
}

impl MindMap {
    pub fn read(text: &str) -> Option<MindMap> {
        let statements = statements(text, false);
        let mut ideas: Vec<Idea> = Vec::new();
        for (ix, statement) in statements.iter().enumerate().skip(1) {
            let body = &text[statement.at.clone()];
            if !statement.alone || body.starts_with("accTitle") || body.starts_with("accDescr") {
                return None;
            }
            // An icon or a class belongs to the idea above it.
            if body.starts_with("::") {
                ideas.last()?;
                continue;
            }
            // A tab and a space are each one step in, as Mermaid counts them.
            let indent = statement.indent(text).chars().count();
            let parent = ideas.iter().rposition(|idea| idea.indent < indent);
            if parent.is_none() && !ideas.is_empty() {
                return None;
            }
            let (name, shape, words) = idea(text, statement.at.clone())?;
            ideas.push(Idea {
                statement: ix,
                indent,
                parent,
                name,
                shape,
                words,
            });
        }
        (!ideas.is_empty()).then(|| MindMap {
            text: text.to_owned(),
            statements,
            ideas,
        })
    }

    fn at(&self, part: &Part) -> Option<usize> {
        let Part::Node(place) = part else {
            return None;
        };
        place.parse().ok().filter(|ix| *ix < self.ideas.len())
    }

    /// The idea after the last one under `ix`.
    fn past(&self, ix: usize) -> usize {
        let indent = self.ideas[ix].indent;
        self.ideas[ix + 1..]
            .iter()
            .position(|idea| idea.indent <= indent)
            .map_or(self.ideas.len(), |found| ix + 1 + found)
    }

    /// The lines of an idea and all that is under it.
    fn branch(&self, ix: usize) -> Range<usize> {
        let start = self.statements[self.ideas[ix].statement].line.start;
        let end = self.ideas.get(self.past(ix)).map_or_else(
            || self.statements.last().map_or(start, |last| last.line.end),
            |next| self.statements[next.statement].line.start,
        );
        start..end
    }

    /// How far in what is under an idea is.
    fn inside(&self, ix: usize) -> String {
        self.ideas
            .iter()
            .find(|idea| idea.parent == Some(ix))
            .map_or_else(
                || {
                    let own = self.statements[self.ideas[ix].statement].indent(&self.text);
                    // As far again as this one is from the one it is under.
                    let step = self.ideas[ix].parent.map_or(2, |parent| {
                        self.ideas[ix].indent - self.ideas[parent].indent
                    });
                    format!("{own}{}", " ".repeat(step))
                },
                |child| {
                    self.statements[child.statement]
                        .indent(&self.text)
                        .to_owned()
                },
            )
    }

    /// The ideas under the same one, in order.
    fn siblings(&self, ix: usize) -> Vec<usize> {
        let parent = self.ideas[ix].parent;
        (0..self.ideas.len())
            .filter(|other| self.ideas[*other].parent == parent)
            .collect()
    }

    fn written(&self, name: &str, shape: &str, words: &str) -> Option<String> {
        // One word or line has to be written, since a line with none is no idea.
        let words = if words.trim().is_empty() {
            "…"
        } else {
            words
        };
        if shape == "plain" && text::is_plain(words) {
            return Some(words.to_owned());
        }
        // Words that need quotes need brackets to put them in, and plain ones are
        // drawn the same with a name before them.
        let (_, open, close) = BRACKETS
            .iter()
            .find(|(key, ..)| *key == if shape == "plain" { "rounded" } else { shape })?;
        let words = if text::is_plain(words) {
            words.to_owned()
        } else {
            text::quoted(words)
        };
        Some(format!("{name}{open}{words}{close}"))
    }
}

fn idea(text: &str, at: Range<usize>) -> Option<(Range<usize>, &'static str, Range<usize>)> {
    let body = &text[at.clone()];
    let Some(open_at) = body.find(['(', ')', '[', '{']) else {
        return Some((at.start..at.start, "plain", at));
    };
    let written = &body[open_at..];
    BRACKETS.iter().find_map(|(key, open, close)| {
        let inner = written.strip_prefix(open)?.strip_suffix(close)?;
        let quoted = inner.starts_with('"') && inner.ends_with('"') && inner.len() > 1;
        if !quoted && inner.contains(['(', ')', '[', ']', '{', '}', '"']) {
            return None;
        }
        let start = at.start + open_at + open.len();
        Some((
            at.start..at.start + open_at,
            *key,
            start..start + inner.len(),
        ))
    })
}

impl Reading for MindMap {
    fn items(&self) -> Vec<Item> {
        let ideas = self.ideas.iter().enumerate().map(|(ix, idea)| Item {
            part: Part::Node(ix.to_string()),
            label: text::decoded(&self.text[idea.words.clone()]),
            ends: None,
        });
        ideas.collect()
    }

    fn choices(&self, part: Option<&Part>) -> Vec<Choices> {
        part.and_then(|part| self.at(part))
            .map(|ix| Choices {
                title: lang::diagrams::shape(),
                chosen: Some(self.ideas[ix].shape),
                options: SHAPES,
            })
            .into_iter()
            .collect()
    }

    fn additions(&self, part: Option<&Part>) -> Vec<Choice> {
        match part.and_then(|part| self.at(part)) {
            Some(0) => vec![choice("under", lang::diagrams::branch())],
            Some(_) => vec![
                choice("under", lang::diagrams::under_this()),
                choice("after", lang::diagrams::beside_this()),
            ],
            None => vec![choice("under", lang::diagrams::branch())],
        }
    }

    fn edit(&self, edit: &Edit, edits: &mut Edits) -> Option<Option<Part>> {
        let node = |ix: usize| Some(Part::Node(ix.to_string()));
        let select = match edit {
            Edit::Label { part, text: words } => {
                let ix = self.at(part)?;
                let idea = &self.ideas[ix];
                let written = self.written(&self.text[idea.name.clone()], idea.shape, words)?;
                edits.replace(self.statements[idea.statement].at.clone(), written);
                node(ix)
            }
            Edit::Choose {
                part: Some(part),
                key,
            } => {
                let ix = self.at(part)?;
                let idea = &self.ideas[ix];
                let words = text::decoded(&self.text[idea.words.clone()]);
                let written = self.written(&self.text[idea.name.clone()], key, &words)?;
                edits.replace(self.statements[idea.statement].at.clone(), written);
                node(ix)
            }
            Edit::Remove { part } => {
                // Without its root a mind map is nothing.
                let ix = self.at(part).filter(|ix| *ix > 0)?;
                edits.replace(self.branch(ix), "");
                node(self.ideas[ix].parent?)
            }
            Edit::Add { key, beside } => {
                let ix = beside.as_ref().map_or(Some(0), |part| self.at(part))?;
                let (indent, place) = match *key {
                    "under" => (self.inside(ix), self.past(ix)),
                    "after" if ix > 0 => (
                        self.statements[self.ideas[ix].statement]
                            .indent(&self.text)
                            .to_owned(),
                        self.past(ix),
                    ),
                    _ => return None,
                };
                let at = self.branch(ix).end;
                edits.replace(at..at, format!("{indent}New idea\n"));
                node(place)
            }
            Edit::Connect { from, to } => {
                let ix = self.at(&Part::Node(from.clone())).filter(|ix| *ix > 0)?;
                let under = self.at(&Part::Node(to.clone()))?;
                if (ix..self.past(ix)).contains(&under) || self.ideas[ix].parent == Some(under) {
                    return None;
                }
                let branch = self.branch(ix);
                let own = self.statements[self.ideas[ix].statement].indent(&self.text);
                let indent = self.inside(under);
                let moved: String = self.text[branch.clone()]
                    .split_inclusive('\n')
                    .map(|line| match line.strip_prefix(own) {
                        Some(rest) => format!("{indent}{rest}"),
                        None => line.to_owned(),
                    })
                    .collect();
                let to = self.branch(under).end;
                edits.replace(branch, "");
                edits.replace(to..to, moved);
                let place = self.past(under);
                let size = self.past(ix) - ix;
                node(if place > ix { place - size } else { place })
            }
            Edit::Move { part, later } => {
                let ix = self.at(part).filter(|ix| *ix > 0)?;
                let siblings = self.siblings(ix);
                let place = siblings.iter().position(|other| *other == ix)?;
                let other = if *later {
                    *siblings.get(place + 1)?
                } else {
                    *siblings.get(place.checked_sub(1)?)?
                };
                let (here, there) = (self.branch(ix), self.branch(other));
                edits.replace(here.clone(), &self.text[there.clone()]);
                edits.replace(there, &self.text[here]);
                node(if *later {
                    ix + self.past(other) - other
                } else {
                    other
                })
            }
            _ => return None,
        };
        Some(select)
    }
}

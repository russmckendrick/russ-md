//! Flowcharts: boxes, the lines between them, and subgraphs.

use crate::lang;
use std::collections::HashSet;
use std::ops::Range;

use super::text::{self, Cursor, Edits, Statement, statements};
use super::{Choice, Choices, Edit, Item, Part, Reading, choice};

/// A shape by its brackets. Longer brackets come before the shorter ones they begin with.
const BRACKETS: &[(&str, &str, &str)] = &[
    ("double", "(((", ")))"),
    ("circle", "((", "))"),
    ("stadium", "([", "])"),
    ("rounded", "(", ")"),
    ("subroutine", "[[", "]]"),
    ("cylinder", "[(", ")]"),
    ("lean-right", "[/", "/]"),
    ("trapezoid", "[/", "\\]"),
    ("lean-left", "[\\", "\\]"),
    ("inverted", "[\\", "/]"),
    ("box", "[", "]"),
    ("hexagon", "{{", "}}"),
    ("decision", "{", "}"),
    ("flag", ">", "]"),
];

const SHAPES: &[Choice] = &[
    choice("box", lang::diagrams::square()),
    choice("rounded", lang::diagrams::rounded()),
    choice("stadium", lang::diagrams::pill()),
    choice("decision", lang::diagrams::decision()),
    choice("circle", lang::diagrams::circle()),
    choice("double", lang::diagrams::double_circle()),
    choice("hexagon", lang::diagrams::hexagon()),
    choice("cylinder", lang::diagrams::database()),
    choice("subroutine", lang::diagrams::subroutine()),
    choice("lean-right", lang::diagrams::input()),
    choice("lean-left", lang::diagrams::output()),
    choice("trapezoid", lang::diagrams::trapezoid()),
    choice("inverted", lang::diagrams::funnel()),
    choice("flag", lang::diagrams::flag()),
];

const LINES: &[Choice] = &[
    choice("arrow", lang::diagrams::arrow()),
    choice("line", lang::diagrams::line()),
    choice("dotted-arrow", lang::diagrams::dotted_arrow()),
    choice("dotted-line", lang::diagrams::dotted_line()),
    choice("thick-arrow", lang::diagrams::thick_arrow()),
    choice("thick-line", lang::diagrams::thick_line()),
    choice("both", lang::diagrams::both_ways()),
    choice("circle-end", lang::diagrams::circle_end()),
    choice("cross-end", lang::diagrams::cross_end()),
];

const ADDITIONS: &[Choice] = &[
    choice("box", lang::diagrams::square()),
    choice("rounded", lang::diagrams::rounded()),
    choice("stadium", lang::diagrams::pill()),
    choice("decision", lang::diagrams::decision()),
    choice("circle", lang::diagrams::circle()),
    choice("cylinder", lang::diagrams::database()),
];

/// How the stroke of a line is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stroke {
    Solid,
    Dotted,
    Thick,
    Hidden,
}

/// A line's marks: `<-->`, `-.->` and the like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Arrow {
    start: Option<char>,
    stroke: Stroke,
    end: Option<char>,
    /// How much longer than it need be it is written, which is how far apart it puts
    /// the boxes.
    extra: usize,
}

impl Arrow {
    fn written(self) -> String {
        let start = self.start.map(String::from).unwrap_or_default();
        let end = self.end;
        let body = match (self.stroke, end) {
            (Stroke::Solid, Some(_)) => "-".repeat(2 + self.extra),
            (Stroke::Solid, None) => "-".repeat(3 + self.extra),
            (Stroke::Thick, Some(_)) => "=".repeat(2 + self.extra),
            (Stroke::Thick, None) => "=".repeat(3 + self.extra),
            (Stroke::Dotted, _) => format!("-{}-", ".".repeat(1 + self.extra)),
            (Stroke::Hidden, _) => "~".repeat(3 + self.extra),
        };
        format!("{start}{body}{}", end.map(String::from).unwrap_or_default())
    }

    fn key(self) -> Option<&'static str> {
        Some(match (self.start, self.stroke, self.end) {
            (None, Stroke::Solid, Some('>')) => "arrow",
            (None, Stroke::Solid, None) => "line",
            (None, Stroke::Dotted, Some('>')) => "dotted-arrow",
            (None, Stroke::Dotted, None) => "dotted-line",
            (None, Stroke::Thick, Some('>')) => "thick-arrow",
            (None, Stroke::Thick, None) => "thick-line",
            (Some('<'), Stroke::Solid, Some('>')) => "both",
            (None, Stroke::Solid, Some('o')) => "circle-end",
            (None, Stroke::Solid, Some('x')) => "cross-end",
            _ => return None,
        })
    }

    fn chosen(self, key: &str) -> Option<Arrow> {
        let (start, stroke, end) = match key {
            "arrow" => (None, Stroke::Solid, Some('>')),
            "line" => (None, Stroke::Solid, None),
            "dotted-arrow" => (None, Stroke::Dotted, Some('>')),
            "dotted-line" => (None, Stroke::Dotted, None),
            "thick-arrow" => (None, Stroke::Thick, Some('>')),
            "thick-line" => (None, Stroke::Thick, None),
            "both" => (Some('<'), Stroke::Solid, Some('>')),
            "circle-end" => (None, Stroke::Solid, Some('o')),
            "cross-end" => (None, Stroke::Solid, Some('x')),
            _ => return None,
        };
        Some(Arrow {
            start,
            stroke,
            end,
            extra: self.extra,
        })
    }
}

/// A box as it is written in one place: its name, and there or elsewhere its shape and
/// its words.
#[derive(Clone, Debug)]
struct Mention {
    name: Range<usize>,
    /// The brackets and what is in them, the shape they make, and the words between.
    shape: Option<(Range<usize>, &'static str, Range<usize>)>,
    /// The name and everything written after it.
    whole: Range<usize>,
    /// The shape is written as `@{ … }`, which is left alone.
    data: bool,
}

#[derive(Clone, Debug)]
struct Line {
    /// The marks, with any label written among or after them.
    whole: Range<usize>,
    arrow: Arrow,
    label: Option<Range<usize>>,
    /// A name given to the line, `e1@`.
    named: bool,
}

/// Boxes and the lines between them: `a & b --> c --> d`.
struct Chain {
    statement: usize,
    depth: usize,
    groups: Vec<Vec<Mention>>,
    lines: Vec<Line>,
}

struct Subgraph {
    statement: usize,
    end: Option<usize>,
    id: String,
    title: Range<usize>,
}

enum Styled {
    /// `style a …` and `click a …`, by the name they are for.
    One(usize, String),
    /// `class a,b name`: the names, and where they are.
    Several(usize, Range<usize>),
    /// `linkStyle 0,1 …`: the numbers, and where they are.
    Lines(usize, Range<usize>),
}

/// One line drawn, by the chain it is in, which of the chain's lines, and its two ends.
#[derive(Clone, Copy, Debug)]
struct Edge {
    chain: usize,
    line: usize,
    from: usize,
    to: usize,
}

pub(super) struct Flow {
    text: String,
    statements: Vec<Statement>,
    chains: Vec<Chain>,
    subgraphs: Vec<Subgraph>,
    styled: Vec<Styled>,
    edges: Vec<Edge>,
}

impl Flow {
    pub fn read(text: &str) -> Option<Flow> {
        let statements = statements(text, true);
        let mut flow = Flow {
            text: text.to_owned(),
            chains: Vec::new(),
            subgraphs: Vec::new(),
            styled: Vec::new(),
            edges: Vec::new(),
            statements,
        };
        let mut open: Vec<usize> = Vec::new();
        for ix in 1..flow.statements.len() {
            let at = flow.statements[ix].at.clone();
            let body = &text[at.clone()];
            let (word, rest) = text::first_word(body);
            let rest = at.start + rest..at.end;
            match word {
                "subgraph" => {
                    open.push(flow.subgraphs.len());
                    let (id, title) = subgraph(text, rest)?;
                    flow.subgraphs.push(Subgraph {
                        statement: ix,
                        end: None,
                        id,
                        title,
                    });
                }
                "end" if body == "end" => flow.subgraphs[open.pop()?].end = Some(ix),
                "direction" | "classDef" => {}
                "style" | "click" => {
                    let (name, _) = text::first_word(&text[rest]);
                    flow.styled.push(Styled::One(ix, name.to_owned()));
                }
                "class" => {
                    let names = names_end(&text[rest.clone()]);
                    let names = rest.start..rest.start + names;
                    flow.styled.push(Styled::Several(ix, names));
                }
                "linkStyle" => {
                    let numbers = names_end(&text[rest.clone()]);
                    if text[rest.clone()][..numbers].trim() != "default" {
                        let numbers = rest.start..rest.start + numbers;
                        flow.styled.push(Styled::Lines(ix, numbers));
                    }
                }
                _ if word.starts_with("accTitle") => {}
                _ if word.starts_with("accDescr") && !body.contains('{') => {}
                _ => {
                    let mut chain = chain(text, at)?;
                    chain.statement = ix;
                    chain.depth = open.len();
                    flow.chains.push(chain);
                }
            }
        }
        if !open.is_empty() {
            return None;
        }
        for (chain, read) in flow.chains.iter().enumerate() {
            for line in 0..read.lines.len() {
                for from in 0..read.groups[line].len() {
                    for to in 0..read.groups[line + 1].len() {
                        flow.edges.push(Edge {
                            chain,
                            line,
                            from,
                            to,
                        });
                    }
                }
            }
        }
        Some(flow)
    }

    fn mentions(&self) -> impl Iterator<Item = (usize, &Mention)> {
        self.chains
            .iter()
            .enumerate()
            .flat_map(|(ix, chain)| chain.groups.iter().flatten().map(move |m| (ix, m)))
    }

    fn name(&self, mention: &Mention) -> &str {
        &self.text[mention.name.clone()]
    }

    /// Where a box is given its shape and its words, or else where it is first named.
    fn defined(&self, id: &str) -> Option<(usize, &Mention)> {
        let named = || {
            self.mentions()
                .filter(|(_, mention)| self.name(mention) == id)
        };
        named()
            .filter(|(_, mention)| mention.shape.is_some() || mention.data)
            .last()
            .or_else(|| named().next())
    }

    fn is_group(&self, id: &str) -> bool {
        self.subgraphs.iter().any(|group| group.id == id)
    }

    fn line_of(&self, edge: Edge) -> &Line {
        &self.chains[edge.chain].lines[edge.line]
    }

    fn ends(&self, edge: Edge) -> (&Mention, &Mention) {
        let chain = &self.chains[edge.chain];
        (
            &chain.groups[edge.line][edge.from],
            &chain.groups[edge.line + 1][edge.to],
        )
    }

    /// Whether a line is written for one pair of boxes and no other.
    fn is_single(&self, edge: Edge) -> bool {
        let chain = &self.chains[edge.chain];
        chain.groups[edge.line].len() == 1 && chain.groups[edge.line + 1].len() == 1
    }

    /// A chain written out one line at a time, which is what lets one of its lines be
    /// taken away or changed without the rest. `write` gives what each line becomes, or
    /// nothing for one that goes. A box left with no line is written on its own if
    /// nothing else in the diagram would name it, or if its words are here.
    fn spread(
        &self,
        chain_ix: usize,
        gone: Option<&str>,
        kept: &mut HashSet<String>,
        write: impl Fn(usize, String, String) -> Option<String>,
    ) -> Vec<String> {
        let chain = &self.chains[chain_ix];
        let mut lines: Vec<String> = Vec::new();
        let mut written: HashSet<String> = HashSet::new();
        // The words of a box go with the first line that names it.
        let full = |mention: &Mention, written: &mut HashSet<String>| {
            let name = self.name(mention).to_owned();
            if !written.insert(name.clone()) {
                return name;
            }
            chain
                .groups
                .iter()
                .flatten()
                .filter(|other| self.name(other) == name)
                .max_by_key(|other| other.whole.len())
                .map_or(name, |fullest| self.text[fullest.whole.clone()].to_owned())
        };
        let edges: Vec<(usize, Edge)> = self
            .edges
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, edge)| edge.chain == chain_ix)
            .collect();
        let stays = |ix: usize| write(ix, String::new(), String::new()).is_some();
        let joined: HashSet<&str> = edges
            .iter()
            .filter(|(ix, _)| stays(*ix))
            .flat_map(|(_, edge)| {
                let (from, to) = self.ends(*edge);
                [self.name(from), self.name(to)]
            })
            .collect();
        for (place, group) in chain.groups.iter().enumerate() {
            for mention in group {
                let name = self.name(mention);
                if gone == Some(name) || joined.contains(name) || written.contains(name) {
                    continue;
                }
                let elsewhere = kept.contains(name)
                    || (gone.is_none()
                        && self
                            .mentions()
                            .any(|(ix, other)| ix != chain_ix && self.name(other) == name));
                let bare = chain
                    .groups
                    .iter()
                    .flatten()
                    .filter(|other| self.name(other) == name)
                    .all(|other| other.whole == other.name);
                if !(bare && (elsewhere || self.is_group(name))) {
                    lines.push(full(mention, &mut written));
                }
            }
            for (ix, edge) in edges.iter().filter(|(_, edge)| edge.line == place) {
                if stays(*ix) {
                    let (from, to) = self.ends(*edge);
                    let from = full(from, &mut written);
                    let to = full(to, &mut written);
                    lines.extend(write(*ix, from, to));
                }
            }
        }
        kept.extend(written);
        lines
    }

    fn plainly(&self, ix: usize, from: String, to: String) -> String {
        let line = self.line_of(self.edges[ix]);
        format!("{from} {} {to}", &self.text[line.whole.clone()])
    }

    /// Numbers in `linkStyle` count the lines in the order they are written, so they
    /// change when one goes.
    fn renumber(&self, gone: &HashSet<usize>, edits: &mut Edits) {
        for styled in &self.styled {
            let Styled::Lines(statement, at) = styled else {
                continue;
            };
            let numbers: Vec<String> = self.text[at.clone()]
                .split(',')
                .filter_map(|number| number.trim().parse::<usize>().ok())
                .filter(|number| !gone.contains(number))
                .map(|number| {
                    let before = gone.iter().filter(|other| **other < number).count();
                    (number - before).to_string()
                })
                .collect();
            if numbers.is_empty() {
                edits.remove(&self.text, &self.statements[*statement]);
            } else if numbers.join(",") != self.text[at.clone()] {
                edits.replace(at.clone(), numbers.join(","));
            }
        }
    }

    fn remove_node(&self, id: &str, edits: &mut Edits) {
        let gone: HashSet<usize> = (0..self.edges.len())
            .filter(|ix| {
                let (from, to) = self.ends(self.edges[*ix]);
                self.name(from) == id || self.name(to) == id
            })
            .collect();
        let touched: Vec<usize> = (0..self.chains.len())
            .filter(|ix| {
                self.mentions()
                    .any(|(at, mention)| at == *ix && self.name(mention) == id)
            })
            .collect();
        // What another chain that is not being changed names need not be kept here.
        let mut kept: HashSet<String> = self
            .mentions()
            .filter(|(ix, _)| !touched.contains(ix))
            .map(|(_, mention)| self.name(mention).to_owned())
            .collect();
        for ix in touched {
            let lines = self.spread(ix, Some(id), &mut kept, |edge, from, to| {
                (!gone.contains(&edge)).then(|| self.plainly(edge, from, to))
            });
            let statement = &self.statements[self.chains[ix].statement];
            edits.rewrite(&self.text, statement, &lines);
        }
        for styled in &self.styled {
            match styled {
                Styled::One(statement, name) if name == id => {
                    edits.remove(&self.text, &self.statements[*statement]);
                }
                Styled::Several(statement, at) => {
                    let names: Vec<&str> =
                        self.text[at.clone()].split(',').map(str::trim).collect();
                    let left: Vec<&str> =
                        names.iter().copied().filter(|name| *name != id).collect();
                    if left.is_empty() {
                        edits.remove(&self.text, &self.statements[*statement]);
                    } else if left.len() < names.len() {
                        edits.replace(at.clone(), left.join(","));
                    }
                }
                _ => {}
            }
        }
        self.renumber(&gone, edits);
    }

    fn relabel(&self, part: &Part, words: &str, edits: &mut Edits) -> Option<()> {
        match part {
            Part::Node(id) => {
                let words = if words.trim().is_empty() { " " } else { words };
                let (_, mention) = self.defined(id)?;
                match &mention.shape {
                    _ if mention.data => return None,
                    Some((_, _, inner)) => {
                        let was = self.text[inner.clone()].trim();
                        let written = if was.starts_with('"') || !text::is_plain(words) {
                            text::quoted(words)
                        } else {
                            words.to_owned()
                        };
                        edits.replace(inner.clone(), written);
                    }
                    None => {
                        let at = mention.name.end;
                        edits.replace(at..at, format!("[{}]", bracketed(words)));
                    }
                }
            }
            Part::Group(id) => {
                let group = self.subgraphs.iter().find(|group| group.id == *id)?;
                let words = if words.trim().is_empty() { " " } else { words };
                let written =
                    if text::is_plain(words) && !self.text[group.title.clone()].starts_with('"') {
                        words.to_owned()
                    } else {
                        text::quoted(words)
                    };
                edits.replace(group.title.clone(), written);
            }
            Part::Link(ix) => {
                let edge = *self.edges.get(*ix)?;
                let line = self.line_of(edge);
                let label = (!words.trim().is_empty()).then(|| bracketed(words.trim()));
                if self.is_single(edge) {
                    match (&line.label, &label) {
                        (Some(at), Some(label)) => edits.replace(at.clone(), label.clone()),
                        _ => edits.replace(line.whole.clone(), self.marked(line, None, label)?),
                    }
                } else {
                    self.respread(*ix, edits, |from, to| {
                        let marks = self.marked(line, None, label.clone()).unwrap_or_default();
                        format!("{from} {marks} {to}")
                    });
                }
            }
            Part::Note(_) => return None,
        }
        Some(())
    }

    /// A line's marks with another arrow, another label, or both.
    fn marked(&self, line: &Line, arrow: Option<Arrow>, label: Option<String>) -> Option<String> {
        // A named line is named so that something else can refer to it.
        let name = if line.named {
            let whole = &self.text[line.whole.clone()];
            &whole[..whole.find('@')? + 1]
        } else {
            ""
        };
        let marks = arrow.unwrap_or(line.arrow).written();
        Some(match label {
            Some(label) => format!("{name}{marks}|{label}|"),
            None => format!("{name}{marks}"),
        })
    }

    /// Writes out the chain a line is in, with that line as `write` has it.
    fn respread(&self, ix: usize, edits: &mut Edits, write: impl Fn(String, String) -> String) {
        let chain = self.edges[ix].chain;
        let lines = self.spread(chain, None, &mut HashSet::new(), |edge, from, to| {
            Some(if edge == ix {
                write(from, to)
            } else {
                self.plainly(edge, from, to)
            })
        });
        let statement = &self.statements[self.chains[chain].statement];
        edits.rewrite(&self.text, statement, &lines);
    }

    fn label_of(&self, line: &Line) -> Option<String> {
        line.label
            .as_ref()
            .map(|at| self.text[at.clone()].trim().to_owned())
    }
}

fn bracketed(words: &str) -> String {
    if text::is_plain(words) {
        words.to_owned()
    } else {
        text::quoted(words)
    }
}

impl Reading for Flow {
    fn items(&self) -> Vec<Item> {
        let mut seen = HashSet::new();
        let mut items: Vec<Item> = Vec::new();
        for (_, mention) in self.mentions() {
            let id = self.name(mention);
            if self.is_group(id) || !seen.insert(id) {
                continue;
            }
            let label = self
                .defined(id)
                .and_then(|(_, mention)| mention.shape.as_ref())
                .map_or_else(
                    || id.to_owned(),
                    |(_, _, words)| text::decoded(&self.text[words.clone()]),
                );
            items.push(Item {
                part: Part::Node(id.to_owned()),
                label,
                ends: None,
            });
        }
        for (ix, edge) in self.edges.iter().enumerate() {
            let (from, to) = self.ends(*edge);
            items.push(Item {
                part: Part::Link(ix),
                label: self
                    .label_of(self.line_of(*edge))
                    .map(|label| text::decoded(&label))
                    .unwrap_or_default(),
                ends: Some((self.name(from).to_owned(), self.name(to).to_owned())),
            });
        }
        for group in &self.subgraphs {
            items.push(Item {
                part: Part::Group(group.id.clone()),
                label: text::decoded(&self.text[group.title.clone()]),
                ends: None,
            });
        }
        items
    }

    fn choices(&self, part: Option<&Part>) -> Vec<Choices> {
        match part {
            None => {
                let header = &self.text[self.statements[0].at.clone()];
                let written = header.split_whitespace().nth(1).unwrap_or("TB");
                vec![Choices {
                    title: lang::diagrams::direction(),
                    chosen: text::direction_key(written),
                    options: text::DIRECTIONS,
                }]
            }
            Some(Part::Node(id)) => self
                .defined(id)
                .filter(|(_, mention)| !mention.data)
                .map(|(_, mention)| Choices {
                    title: lang::diagrams::shape(),
                    chosen: Some(mention.shape.as_ref().map_or("box", |(_, key, _)| key)),
                    options: SHAPES,
                })
                .into_iter()
                .collect(),
            Some(Part::Link(ix)) => self
                .edges
                .get(*ix)
                .map(|edge| Choices {
                    title: lang::diagrams::line(),
                    chosen: self.line_of(*edge).arrow.key(),
                    options: LINES,
                })
                .into_iter()
                .collect(),
            Some(_) => Vec::new(),
        }
    }

    fn additions(&self, part: Option<&Part>) -> Vec<Choice> {
        match part {
            None | Some(Part::Node(_)) => ADDITIONS.to_vec(),
            _ => Vec::new(),
        }
    }

    fn edit(&self, edit: &Edit, edits: &mut Edits) -> Option<Option<Part>> {
        let select = match edit {
            Edit::Label { part, text } => {
                self.relabel(part, text, edits)?;
                Some(part.clone())
            }
            Edit::Remove { part } => {
                match part {
                    Part::Node(id) => {
                        self.defined(id)?;
                        self.remove_node(id, edits);
                    }
                    Part::Link(ix) => {
                        let chain = self.edges.get(*ix)?.chain;
                        let lines =
                            self.spread(chain, None, &mut HashSet::new(), |edge, from, to| {
                                (edge != *ix).then(|| self.plainly(edge, from, to))
                            });
                        let statement = &self.statements[self.chains[chain].statement];
                        edits.rewrite(&self.text, statement, &lines);
                        self.renumber(&HashSet::from([*ix]), edits);
                    }
                    // What was in it stays, with no box round it.
                    Part::Group(id) => {
                        if self.mentions().any(|(_, mention)| self.name(mention) == id) {
                            return None;
                        }
                        let group = self.subgraphs.iter().find(|group| group.id == *id)?;
                        edits.remove(&self.text, &self.statements[group.statement]);
                        edits.remove(&self.text, &self.statements[group.end?]);
                    }
                    Part::Note(_) => return None,
                }
                None
            }
            Edit::Add { key, beside } => {
                let (_, open, close) = BRACKETS.iter().find(|(name, ..)| name == key)?;
                let id = text::unused("step", |name| {
                    self.is_group(name)
                        || self
                            .mentions()
                            .any(|(_, mention)| self.name(mention) == name)
                });
                let node = format!("{id}{open}New step{close}");
                match beside {
                    None => edits.append(&self.text, &node),
                    Some(Part::Node(from)) => {
                        let (chain, _) = self.defined(from)?;
                        let chain = &self.chains[chain];
                        if chain.depth == 0 {
                            edits.append(&self.text, &format!("{from} --> {node}"));
                        } else {
                            // In the same subgraph as the box it is beside.
                            let statement = &self.statements[chain.statement];
                            edits.after(&self.text, statement, &node);
                            edits.append(&self.text, &format!("{from} --> {id}"));
                        }
                    }
                    Some(_) => return None,
                }
                Some(Part::Node(id))
            }
            Edit::Connect { from, to } => {
                edits.append(&self.text, &format!("{from} --> {to}"));
                Some(Part::Link(self.edges.len()))
            }
            Edit::Choose { part: None, key } => {
                let key = text::direction_key(key)?;
                let header = self.statements[0].at.clone();
                let (_, rest) = text::first_word(&self.text[header.clone()]);
                let written = header.start + rest..header.end;
                if written.is_empty() {
                    edits.replace(written, format!(" {key}"));
                } else {
                    edits.replace(written, key);
                }
                None
            }
            Edit::Choose {
                part: Some(part),
                key,
            } => {
                match part {
                    Part::Node(id) => {
                        let (_, open, close) = BRACKETS.iter().find(|(name, ..)| name == key)?;
                        let (_, mention) = self.defined(id)?;
                        match &mention.shape {
                            _ if mention.data => return None,
                            Some((whole, _, words)) => {
                                let words = &self.text[words.clone()];
                                edits.replace(whole.clone(), format!("{open}{words}{close}"));
                            }
                            None => {
                                let at = mention.name.end;
                                edits.replace(at..at, format!("{open}{}{close}", bracketed(id)));
                            }
                        }
                    }
                    Part::Link(ix) => {
                        let edge = *self.edges.get(*ix)?;
                        let line = self.line_of(edge);
                        let arrow = line.arrow.chosen(key)?;
                        let marks = self.marked(line, Some(arrow), self.label_of(line))?;
                        if self.is_single(edge) {
                            edits.replace(line.whole.clone(), marks);
                        } else {
                            self.respread(*ix, edits, |from, to| format!("{from} {marks} {to}"));
                        }
                    }
                    _ => return None,
                }
                Some(part.clone())
            }
            Edit::Reverse {
                part: Part::Link(ix),
            } => {
                let line = self.line_of(*self.edges.get(*ix)?);
                let marks = self.text[line.whole.clone()].to_owned();
                self.respread(*ix, edits, |from, to| format!("{to} {marks} {from}"));
                Some(Part::Link(*ix))
            }
            Edit::Details { .. } | Edit::Reverse { .. } | Edit::Move { .. } => return None,
        };
        Some(select)
    }
}

/// How far a list of names goes, separated by commas with or without spaces.
fn names_end(rest: &str) -> usize {
    let mut end = 0;
    for (at, c) in rest.char_indices() {
        if c.is_whitespace() {
            let before = rest[..at].trim_end();
            if !before.ends_with(',') && !rest[at..].trim_start().starts_with(',') {
                return before.len();
            }
        }
        end = at + c.len_utf8();
    }
    end
}

/// A subgraph's name, and where its title is written.
fn subgraph(text: &str, rest: Range<usize>) -> Option<(String, Range<usize>)> {
    let written = &text[rest.clone()];
    if written.is_empty() {
        return None;
    }
    if written.ends_with(']')
        && let Some(open) = written.find('[')
        && !written.starts_with('"')
    {
        let id = written[..open].trim();
        if id.is_empty() || id.contains(char::is_whitespace) {
            return None;
        }
        let title = rest.start + open + 1..rest.end - 1;
        return Some((id.to_owned(), title));
    }
    let title = text::decoded(written);
    Some((title, rest))
}

fn chain(text: &str, at: Range<usize>) -> Option<Chain> {
    let mut cursor = Cursor::new(text, at);
    let mut chain = Chain {
        statement: 0,
        depth: 0,
        groups: vec![group(&mut cursor)?],
        lines: Vec::new(),
    };
    cursor.space();
    while !cursor.done() {
        chain.lines.push(line(&mut cursor)?);
        cursor.space();
        chain.groups.push(group(&mut cursor)?);
        cursor.space();
    }
    Some(chain)
}

fn group(cursor: &mut Cursor) -> Option<Vec<Mention>> {
    let mut mentions = vec![mention(cursor)?];
    loop {
        let before = cursor.at;
        cursor.space();
        if !cursor.take("&") {
            cursor.at = before;
            return Some(mentions);
        }
        cursor.space();
        mentions.push(mention(cursor)?);
    }
}

fn mention(cursor: &mut Cursor) -> Option<Mention> {
    let start = cursor.at;
    loop {
        cursor.while_in(|c| c.is_alphanumeric() || matches!(c, '_' | '.'));
        // A dash is part of a name only between two letters of it.
        let mut next = cursor.rest().chars();
        if cursor.at > start
            && next.next() == Some('-')
            && next.next().is_some_and(|c| c.is_alphanumeric())
        {
            cursor.at += 1;
        } else {
            break;
        }
    }
    let name = start..cursor.at;
    if name.is_empty() || &cursor.text[name.clone()] == "end" {
        return None;
    }
    let mut mention = Mention {
        name,
        shape: None,
        whole: start..start,
        data: false,
    };
    if cursor.take("@{") {
        mention.data = true;
        cursor.until("}")?;
    } else {
        let from = cursor.at;
        let rest = cursor.rest();
        for (key, open, close) in BRACKETS {
            if !rest.starts_with(open) {
                continue;
            }
            cursor.at = from + open.len();
            let inner = if cursor.rest().trim_start().starts_with('"') {
                let inner = cursor.at;
                cursor.until("\"")?;
                cursor.until("\"")?;
                cursor.space();
                let words = inner..cursor.at;
                cursor.take(close).then_some(words)
            } else {
                cursor.until(close).filter(|words| {
                    // A bracket among the words means a longer pair was meant.
                    !cursor.text[words.clone()].contains(['[', ']', '(', ')', '{', '}', '"'])
                })
            };
            if let Some(words) = inner {
                mention.shape = Some((from..cursor.at, key, words));
                break;
            }
            cursor.at = from;
        }
        if mention.shape.is_none() && rest.starts_with(['[', '(', '{', '>']) {
            return None;
        }
    }
    if cursor.take(":::") {
        cursor.while_in(|c| c.is_alphanumeric() || matches!(c, '_' | '-'));
    }
    mention.whole.end = cursor.at;
    Some(mention)
}

fn line(cursor: &mut Cursor) -> Option<Line> {
    let from = cursor.at;
    let named = {
        cursor.while_in(|c| c.is_alphanumeric() || matches!(c, '_' | '-'));
        let named = cursor.at > from && cursor.take("@");
        if !named {
            cursor.at = from;
        }
        named
    };
    let rest = cursor.rest();
    let start = rest.chars().next().filter(|c| matches!(c, '<' | 'o' | 'x'));
    if start.is_some() {
        cursor.at += 1;
    }
    let mut label = None;
    let run = |cursor: &mut Cursor, mark: char| cursor.while_in(|c| c == mark).len();
    let head = |cursor: &mut Cursor| {
        let end = cursor
            .rest()
            .chars()
            .next()
            .filter(|c| matches!(c, '>' | 'o' | 'x'));
        cursor.at += usize::from(end.is_some());
        end
    };
    let arrow = if cursor.rest().starts_with("~~~") {
        let extra = run(cursor, '~') - 3;
        Arrow {
            start,
            stroke: Stroke::Hidden,
            end: None,
            extra,
        }
    } else if cursor.take("-.") {
        let mut dots = 1 + run(cursor, '.');
        if !cursor.take("-") {
            let words = cursor.at;
            let close = cursor.rest().find(".-")?;
            label = Some(words..words + close);
            cursor.at += close;
            dots = run(cursor, '.');
            cursor.take("-");
        }
        let end = head(cursor);
        Arrow {
            start,
            stroke: Stroke::Dotted,
            end,
            extra: dots - 1,
        }
    } else {
        let (mark, stroke) = match cursor.rest().chars().next()? {
            '-' => ('-', Stroke::Solid),
            '=' => ('=', Stroke::Thick),
            _ => return None,
        };
        let mut length = run(cursor, mark);
        let mut end = head(cursor);
        if end.is_none() && length == 2 {
            let words = cursor.at;
            let twice: String = [mark, mark].iter().collect();
            let close = cursor.rest().find(&twice)?;
            label = Some(words..words + close);
            cursor.at += close;
            length = run(cursor, mark);
            end = head(cursor);
        }
        let least = if end.is_some() { 2 } else { 3 };
        Arrow {
            start,
            stroke,
            end,
            extra: length.checked_sub(least)?,
        }
    };
    if label.is_none() {
        let before = cursor.at;
        cursor.space();
        if cursor.take("|") {
            label = Some(cursor.until("|")?);
        } else {
            cursor.at = before;
        }
    }
    // The spaces round a label among the marks are not the label's.
    let label = label.map(|at: Range<usize>| {
        let words = &cursor.text[at.clone()];
        let lead = words.len() - words.trim_start().len();
        at.start + lead..at.start + lead + words.trim().len()
    });
    Some(Line {
        whole: from..cursor.at,
        arrow,
        label: label.filter(|at| !at.is_empty()),
        named,
    })
}

//! Changing a Mermaid diagram by its parts (the plan, section 3.26).
//!
//! The Mermaid text stays the diagram. A [`Sketch`] is that text read far enough to know
//! which stretch of it is which box, line or label, and an [`Edit`] is made by changing
//! the fewest characters that do it: comments, spacing, styling and the order of
//! everything else stay as they were written.
//!
//! This is not a Mermaid parser, and does not try to be. `merman` decides what is a
//! diagram and where it is drawn. What is here reads the kinds in [`Family`], and a
//! diagram with a line it does not know is not offered for editing at all
//! ([`Sketch::read`] gives nothing), since a guess could take that line apart. It is
//! still drawn, and can be edited as text. An edit is checked before it is made:
//! [`Sketch::edited`] gives the new text only if it draws, with every part it should have.

mod areas;
mod class;
mod entity;
mod flow;
mod mindmap;
mod sequence;
mod state;
mod text;

use crate::lang;
pub use areas::{Area, Arrangement, Spot};

use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::attachment;
use crate::diagram::DiagramTheme;
use crate::formatting::Change;
use text::Edits;

/// The kinds of diagram that can be changed by their parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Flowchart,
    Sequence,
    State,
    Class,
    Entity,
    MindMap,
}

impl Family {
    pub const ALL: [Family; 6] = [
        Family::Flowchart,
        Family::Sequence,
        Family::State,
        Family::Class,
        Family::Entity,
        Family::MindMap,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Family::Flowchart => lang::diagrams::flowchart(),
            Family::Sequence => lang::diagrams::sequence_diagram(),
            Family::State => lang::diagrams::state_diagram(),
            Family::Class => lang::diagrams::class_diagram(),
            Family::Entity => lang::diagrams::entity_relationship_diagram(),
            Family::MindMap => lang::diagrams::mind_map(),
        }
    }

    /// A small diagram of this kind, to start from.
    pub fn starter(self) -> &'static str {
        match self {
            Family::Flowchart => {
                "flowchart LR\n    start([Start]) --> step[Do something]\n    step --> done([Done])"
            }
            Family::Sequence => {
                "sequenceDiagram\n    participant A as First\n    participant B as Second\n    A->>B: Ask\n    B-->>A: Answer"
            }
            Family::State => {
                "stateDiagram-v2\n    [*] --> Waiting\n    Waiting --> Working : start\n    Working --> [*]"
            }
            Family::Class => {
                "classDiagram\n    class Shape {\n        +name\n        +area()\n    }\n    class Circle\n    Shape <|-- Circle"
            }
            Family::Entity => {
                "erDiagram\n    FOLDER ||--o{ NOTE : holds\n    NOTE {\n        string title\n    }"
            }
            Family::MindMap => {
                "mindmap\n    root((Idea))\n        First\n        Second\n        Third"
            }
        }
    }

    fn of(source: &str) -> Option<Family> {
        let header = text::statements(source, false).into_iter().next()?;
        let word = source[header.at].split_whitespace().next()?;
        Some(match word {
            "flowchart" | "graph" => Family::Flowchart,
            "sequenceDiagram" => Family::Sequence,
            "stateDiagram" | "stateDiagram-v2" => Family::State,
            "classDiagram" | "classDiagram-v2" => Family::Class,
            "erDiagram" => Family::Entity,
            "mindmap" => Family::MindMap,
            _ => return None,
        })
    }
}

/// One thing in a diagram that can be selected.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    /// A box, by its name in the source. A mind map's have none, and go by their place.
    Node(String),
    /// A line between two boxes, or a message, by its place among them in the source.
    Link(usize),
    /// A box round others: a flowchart's subgraph, or a state with states in it.
    Group(String),
    /// A note, by its place among the notes.
    Note(usize),
}

/// A part, and what is written on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub part: Part,
    /// The words on it as they are read, with line breaks as line breaks.
    pub label: String,
    /// For a line, the names of the boxes it goes from and to.
    pub ends: Option<(String, String)>,
}

/// One of a few things a part can be.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Choice {
    pub key: &'static str,
    pub name: &'static str,
}

/// Something about a part that is one of a few things: its shape, or the kind of line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Choices {
    pub title: &'static str,
    pub chosen: Option<&'static str>,
    pub options: &'static [Choice],
}

/// A change to a diagram.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    /// Writes other words on a part.
    Label { part: Part, text: String },
    /// Writes the lines inside a box: a class's members, or an entity's attributes.
    Details { part: Part, text: String },
    /// Takes a part away, and with a box the lines to it.
    Remove { part: Part },
    /// Adds a part of the kind `key` names, beside another if one is given.
    Add {
        key: &'static str,
        beside: Option<Part>,
    },
    /// Draws a line from one box to another. In a mind map, moves the first under the
    /// second.
    Connect { from: String, to: String },
    /// Makes one of the choices offered for a part, or for the whole diagram.
    Choose {
        part: Option<Part>,
        key: &'static str,
    },
    /// Turns a line round.
    Reverse { part: Part },
    /// Moves a message, or a branch of a mind map, before the one above it or after the
    /// one below.
    Move { part: Part, later: bool },
}

/// A diagram's text after an edit, and the part to select in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edited {
    pub source: String,
    pub select: Option<Part>,
}

const fn choice(key: &'static str, name: &'static str) -> Choice {
    Choice { key, name }
}

/// What each kind of diagram knows of itself.
trait Reading {
    fn items(&self) -> Vec<Item>;
    fn choices(&self, part: Option<&Part>) -> Vec<Choices>;
    fn additions(&self, part: Option<&Part>) -> Vec<Choice>;
    fn details(&self, _: &Part) -> Option<String> {
        None
    }
    fn edit(&self, edit: &Edit, edits: &mut Edits) -> Option<Option<Part>>;
    /// The name in the source of the box `merman` calls `drawn`.
    fn named(&self, drawn: &str) -> String {
        drawn.to_owned()
    }
}

/// A diagram read for editing.
pub struct Sketch {
    family: Family,
    source: String,
    reading: Box<dyn Reading + Send + Sync>,
}

impl Sketch {
    /// Reads `source`, or gives nothing if any of it is not understood.
    pub fn read(source: &str) -> Option<Sketch> {
        let family = Family::of(source)?;
        // Every line ends, so that one can be taken out or put in without a special case
        // for the last.
        let mut text = source.to_owned();
        if !text.ends_with('\n') {
            text.push('\n');
        }
        let reading: Box<dyn Reading + Send + Sync> = match family {
            Family::Flowchart => Box::new(flow::Flow::read(&text)?),
            Family::Sequence => Box::new(sequence::Sequence::read(&text)?),
            Family::State => Box::new(state::States::read(&text)?),
            Family::Class => Box::new(class::Classes::read(&text)?),
            Family::Entity => Box::new(entity::Entities::read(&text)?),
            Family::MindMap => Box::new(mindmap::MindMap::read(&text)?),
        };
        Some(Sketch {
            family,
            source: source.to_owned(),
            reading,
        })
    }

    pub fn family(&self) -> Family {
        self.family
    }

    pub fn items(&self) -> Vec<Item> {
        self.reading.items()
    }

    pub fn item(&self, part: &Part) -> Option<Item> {
        self.items().into_iter().find(|item| item.part == *part)
    }

    /// What can be chosen for a part, or for the diagram as a whole.
    pub fn choices(&self, part: Option<&Part>) -> Vec<Choices> {
        self.reading.choices(part)
    }

    /// What can be added, beside a part or on its own.
    pub fn additions(&self, part: Option<&Part>) -> Vec<Choice> {
        self.reading.additions(part)
    }

    /// The lines inside a box, for the kinds of diagram whose boxes have them.
    pub fn details(&self, part: &Part) -> Option<String> {
        self.reading.details(part)
    }

    /// Whether a line of this kind has a direction that can be turned round.
    pub fn can_reverse(&self, part: &Part) -> bool {
        matches!(part, Part::Link(_)) && self.family != Family::MindMap
    }

    /// Whether a part can change places with the one before or after it.
    pub fn can_move(&self, part: &Part) -> bool {
        matches!(
            (self.family, part),
            (Family::Sequence, Part::Link(_)) | (Family::MindMap, Part::Node(_))
        )
    }

    /// The text with `edit` made, unchecked.
    pub fn apply(&self, edit: &Edit) -> Option<Edited> {
        let ended = self.source.ends_with('\n');
        let mut text = self.source.clone();
        if !ended {
            text.push('\n');
        }
        let mut edits = Edits::default();
        let select = self.reading.edit(edit, &mut edits)?;
        let mut source = edits.apply(&text)?;
        if !ended && source.ends_with('\n') {
            source.pop();
        }
        Some(Edited { source, select })
    }

    /// The text with `edit` made, if what comes of it still draws and still says what
    /// it should: it reads as the same kind of diagram, and everything in it is drawn,
    /// once.
    pub fn edited(&self, edit: &Edit, theme: &DiagramTheme) -> Option<Edited> {
        let mut edited = self.apply(edit)?;
        let sketch = Sketch::read(&edited.source)?;
        if sketch.family != self.family {
            return None;
        }
        let whole = Arrangement::of(&sketch, &edited.source, theme)
            .ok()?
            .is_whole(&sketch);
        // A diagram that was not drawn whole to begin with is not held to it.
        if !whole
            && Arrangement::of(self, &self.source, theme).is_ok_and(|before| before.is_whole(self))
        {
            return None;
        }
        edited.select = edited.select.filter(|part| sketch.item(part).is_some());
        Some(edited)
    }
}

/// Where the diagram's own text is in a fenced block, from the line after the opening
/// fence to the line of the closing one.
pub fn body(block: &str) -> Option<Range<usize>> {
    let start = block.find('\n')? + 1;
    let fence = block
        .get(..3)
        .filter(|mark| matches!(*mark, "```" | "~~~"))?;
    let last = block.rfind('\n')? + 1;
    let end = if last >= start && block[last..].trim_start().starts_with(fence) {
        last
    } else {
        block.len()
    };
    Some(start..end.max(start))
}

/// The text of a note's diagram as `merman` is given it: with plain line endings, and
/// without the last.
pub fn plain(body: &str) -> String {
    let mut text = body.replace("\r\n", "\n");
    if text.ends_with('\n') {
        text.pop();
    }
    text
}

/// Puts a small diagram of this kind on lines of its own at the caret, and selects it.
/// Nothing is done in code.
pub fn insert(
    text: &str,
    selection: Range<usize>,
    literal: &[Range<usize>],
    family: Family,
) -> Option<Change> {
    let caret = selection.end.min(text.len());
    let row = text.get(..caret)?.matches('\n').count();
    if literal.iter().any(|block| block.contains(&row)) {
        return None;
    }
    let (at, before, after) = attachment::drop_place(text, caret);
    let ending = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let [before, after] = [before, after].map(|space| space.replace('\n', ending));
    let diagram = format!("```mermaid\n{}\n```", family.starter()).replace('\n', ending);
    let start = at + before.len();
    Some(Change {
        range: at..at,
        select: start..start + diagram.len(),
        with: format!("{before}{diagram}{after}"),
    })
}

#[cfg(test)]
mod tests;

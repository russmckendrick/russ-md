//! The diagram editor of the tools on russ.md, as a WebAssembly module.
//!
//! It is `core`'s [`diagram`](russmd_core::diagram) and [`sketch`], the code the app edits
//! diagrams with, so the two draw alike and make the same changes to the text. The page has
//! the selection, the bar and the field, in `site/src/tools/board.js`.
//!
//! The page asks in JSON and is answered in JSON. It calls [`room`] for somewhere to write
//! what it asks, then [`ask`], and reads the answer from where [`answer`] says it is. The
//! diagram asked about last is kept, so that the pointer can be followed without reading it
//! again. A fault in the module stops it for good, and the page then starts another.

use std::cell::RefCell;

use russmd_core::diagram::{self, DiagramTheme};
use russmd_core::sketch::{Area, Arrangement, Choice, Choices, Edit, Family, Part, Sketch, Spot};
use russmd_core::theme::{Accent, ThemeTokens};
use serde::{Deserialize, Serialize};

/// The font the app draws diagrams in. `merman` measures words by it, and the page draws
/// them in it or in Arial, which is as wide.
const FONT: &str = "Helvetica Neue";

#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "lowercase")]
enum Asked {
    /// Draws a diagram and says what is in it. It is then the open one.
    Open { source: String, dark: bool },
    /// The part of the open diagram at a place in its drawing.
    At { x: f32, y: f32 },
    /// The box at a place, to draw a line to.
    Box { x: f32, y: f32 },
    /// The nearest part that way from another.
    Towards { part: Part, across: f32, down: f32 },
    /// Makes a change to the open diagram's text. The diagram stays as it was opened.
    Edit { edit: Change },
}

/// [`Edit`], as the page writes it.
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Change {
    Label { part: Part, text: String },
    Details { part: Part, text: String },
    Remove { part: Part },
    Add { key: String, beside: Option<Part> },
    Connect { from: String, to: String },
    Choose { part: Option<Part>, key: String },
    Reverse { part: Part },
    Move { part: Part, later: bool },
}

#[derive(Default, Serialize)]
struct Opened {
    svg: String,
    width: f32,
    height: f32,
    /// Why there is no drawing.
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    /// What it was read as, for a diagram whose parts can be edited.
    #[serde(skip_serializing_if = "Option::is_none")]
    sketch: Option<Read>,
}

#[derive(Serialize)]
struct Read {
    name: &'static str,
    /// What the lines inside a box are called.
    details: &'static str,
    choices: Vec<Choices>,
    additions: Vec<Choice>,
    parts: Vec<Piece>,
}

/// A part that is drawn, where it is, and what can be done with it.
#[derive(Serialize)]
struct Piece {
    part: Part,
    label: String,
    ends: Option<(String, String)>,
    boxes: Vec<Spot>,
    path: Vec<(f32, f32)>,
    words: Option<Spot>,
    anchor: Option<Spot>,
    details: Option<String>,
    choices: Vec<Choices>,
    additions: Vec<Choice>,
    /// A line can be drawn from it.
    joins: bool,
    reverses: bool,
    moves: bool,
}

#[derive(Serialize)]
struct Found<'a> {
    part: Option<&'a Part>,
}

#[derive(Default, Serialize)]
struct Made {
    /// The text after the change, or nothing if it was refused.
    source: Option<String>,
    select: Option<Part>,
}

/// What one page holds.
#[derive(Default)]
struct Page {
    themes: [Option<DiagramTheme>; 2],
    dark: bool,
    open: Option<(Sketch, Arrangement)>,
}

fn written<T: Serialize>(answer: &T) -> Result<String, String> {
    serde_json::to_string(answer).map_err(|error| error.to_string())
}

impl Page {
    fn theme(&mut self, dark: bool) -> Result<&DiagramTheme, String> {
        let kept = &mut self.themes[usize::from(dark)];
        if kept.is_none() {
            let tokens = if dark {
                ThemeTokens::paper_dark(Accent::InkBlue)
            } else {
                ThemeTokens::paper_light(Accent::InkBlue)
            };
            *kept = Some(DiagramTheme::new(&tokens, FONT)?);
        }
        kept.as_ref().ok_or_else(|| "There is no theme".to_owned())
    }

    fn answer(&mut self, asked: &[u8]) -> Result<String, String> {
        let asked: Asked = serde_json::from_slice(asked).map_err(|error| error.to_string())?;
        let laid = self.open.as_ref().map(|(_, laid)| laid);
        match asked {
            Asked::Open { source, dark } => {
                self.open(&source, dark).and_then(|opened| written(&opened))
            }
            Asked::At { x, y } => written(&Found {
                part: laid.and_then(|laid| laid.at(x, y)),
            }),
            Asked::Box { x, y } => written(&Found {
                part: self
                    .open
                    .as_ref()
                    .and_then(|(sketch, laid)| laid.box_at(x, y, sketch.family())),
            }),
            Asked::Towards { part, across, down } => written(&Found {
                part: laid.and_then(|laid| laid.towards(&part, across, down)),
            }),
            Asked::Edit { edit } => written(&self.edit(edit)?),
        }
    }

    fn open(&mut self, source: &str, dark: bool) -> Result<Opened, String> {
        self.open = None;
        self.dark = dark;
        let theme = self.theme(dark)?;
        let drawing = match diagram::render(source, theme) {
            Ok(drawing) => drawing,
            Err(error) => {
                return Ok(Opened {
                    error: Some(error),
                    ..Opened::default()
                });
            }
        };
        let open = Sketch::read(source).and_then(|sketch| {
            let laid = Arrangement::of(&sketch, source, theme).ok()?;
            Some((sketch, laid))
        });
        let sketch = open.as_ref().map(|(sketch, laid)| read(sketch, laid));
        self.open = open;
        Ok(Opened {
            svg: drawing.svg,
            width: drawing.width,
            height: drawing.height,
            error: None,
            sketch,
        })
    }

    fn edit(&mut self, change: Change) -> Result<Made, String> {
        let dark = self.dark;
        self.theme(dark)?;
        let Some(((sketch, _), theme)) = self
            .open
            .as_ref()
            .zip(self.themes[usize::from(dark)].as_ref())
        else {
            return Ok(Made::default());
        };
        Ok(change
            .into_edit(sketch)
            .and_then(|edit| sketch.edited(&edit, theme))
            .map_or_else(Made::default, |made| Made {
                source: Some(made.source),
                select: made.select,
            }))
    }
}

impl Change {
    /// The same change, with what it chooses found among what the diagram offers.
    fn into_edit(self, sketch: &Sketch) -> Option<Edit> {
        Some(match self {
            Change::Label { part, text } => Edit::Label { part, text },
            Change::Details { part, text } => Edit::Details { part, text },
            Change::Remove { part } => Edit::Remove { part },
            Change::Add { key, beside } => Edit::Add {
                key: sketch
                    .additions(beside.as_ref())
                    .iter()
                    .find(|choice| choice.key == key)?
                    .key,
                beside,
            },
            Change::Connect { from, to } => Edit::Connect { from, to },
            Change::Choose { part, key } => Edit::Choose {
                key: sketch
                    .choices(part.as_ref())
                    .iter()
                    .flat_map(|choices| choices.options)
                    .find(|choice| choice.key == key)?
                    .key,
                part,
            },
            Change::Reverse { part } => Edit::Reverse { part },
            Change::Move { part, later } => Edit::Move { part, later },
        })
    }
}

fn read(sketch: &Sketch, laid: &Arrangement) -> Read {
    let family = sketch.family();
    let parts = sketch
        .items()
        .into_iter()
        .filter_map(|item| {
            let area: &Area = laid.area(&item.part)?;
            let part = Some(&item.part);
            Some(Piece {
                boxes: area.boxes.clone(),
                path: area.path.clone(),
                words: area.label,
                anchor: area.anchor(),
                details: sketch.details(&item.part),
                choices: sketch.choices(part),
                additions: sketch.additions(part),
                joins: match &item.part {
                    // A mind map's root is under nothing.
                    Part::Node(id) | Part::Group(id) => family != Family::MindMap || id != "0",
                    _ => false,
                },
                reverses: sketch.can_reverse(&item.part),
                moves: sketch.can_move(&item.part),
                label: item.label,
                ends: item.ends,
                part: item.part,
            })
        })
        .collect();
    Read {
        name: family.name(),
        details: if family == Family::Entity {
            "Attributes"
        } else {
            "Members"
        },
        choices: sketch.choices(None),
        additions: sketch.additions(None),
        parts,
    }
}

thread_local! {
    static PAGE: RefCell<Page> = RefCell::default();
    static ASKED: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static ANSWER: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Somewhere to write `length` bytes of what is asked.
#[allow(unsafe_code)] // Only the names: a browser calls these by them.
#[unsafe(no_mangle)]
pub extern "C" fn room(length: usize) -> *mut u8 {
    ASKED.with_borrow_mut(|asked| {
        asked.clear();
        asked.resize(length, 0);
        asked.as_mut_ptr()
    })
}

/// Answers what was written there. Gives the length of the answer.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn ask() -> usize {
    let answer = ASKED
        .with_borrow(|asked| PAGE.with_borrow_mut(|page| page.answer(asked)))
        .unwrap_or_else(|fault| serde_json::json!({ "fault": fault }).to_string());
    ANSWER.set(answer);
    ANSWER.with_borrow(String::len)
}

/// Where the answer is, until the next is asked for.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn answer() -> *const u8 {
    ANSWER.with_borrow(|answer| answer.as_ptr())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use serde_json::{Value, json};

    use super::Page;

    fn asked(page: &mut Page, question: Value) -> Value {
        let answer = page
            .answer(question.to_string().as_bytes())
            .unwrap_or_else(|fault| panic!("{question}: {fault}"));
        serde_json::from_str(&answer).unwrap()
    }

    /// Opens a diagram and gives what was said of it.
    fn open(page: &mut Page, source: &str) -> Value {
        let opened = asked(page, json!({"do": "open", "source": source, "dark": false}));
        assert_eq!(opened["error"], Value::Null, "{source}");
        opened
    }

    #[test]
    fn each_kind_opens_and_takes_new_words() {
        for (source, name) in [
            ("flowchart TD\n  a[One] --> b[Two]", "Flowchart"),
            ("sequenceDiagram\n  A->>B: Hello", "Sequence Diagram"),
            ("stateDiagram-v2\n  [*] --> Idle", "State Diagram"),
            ("classDiagram\n  Folder o-- Note", "Class Diagram"),
            (
                "erDiagram\n  FOLDER ||--o{ NOTE : holds",
                "Entity Relationship Diagram",
            ),
            ("mindmap\n  root((Notes))\n    Daily", "Mind Map"),
        ] {
            let mut page = Page::default();
            let opened = open(&mut page, source);
            assert_eq!(opened["sketch"]["name"], name);
            let parts = opened["sketch"]["parts"].as_array().unwrap();
            let node = parts
                .iter()
                .find(|part| part["part"]["node"].is_string() && part["joins"] == true)
                .or(parts.first())
                .unwrap();
            let edit = json!({"label": {"part": node["part"], "text": "New words"}});
            let made = asked(&mut page, json!({"do": "edit", "edit": edit}));
            let source = made["source"].as_str().unwrap();
            assert!(source.contains("New words"), "{source}");
            open(&mut page, source);
        }
    }

    #[test]
    fn a_part_is_found_where_it_is_drawn() {
        let mut page = Page::default();
        let opened = open(&mut page, "flowchart TD\n  a[One] --> b[Two]");
        let part = opened["sketch"]["parts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|part| part["part"]["node"] == "a")
            .unwrap()
            .clone();
        let spot = &part["boxes"][0];
        let middle = |from: &str, size: &str| {
            spot[from].as_f64().unwrap() + spot[size].as_f64().unwrap() / 2.
        };
        let (x, y) = (middle("x", "width"), middle("y", "height"));
        for what in ["at", "box"] {
            let found = asked(&mut page, json!({"do": what, "x": x, "y": y}));
            assert_eq!(found["part"], json!({"node": "a"}));
        }
        let below = json!({"do": "towards", "part": {"node": "a"}, "across": 0, "down": 1});
        assert_ne!(asked(&mut page, below)["part"], Value::Null);
    }

    #[test]
    fn what_cannot_be_done_changes_nothing() {
        let mut page = Page::default();
        let edit = json!({"do": "edit", "edit": {"remove": {"part": {"node": "a"}}}});
        assert_eq!(asked(&mut page, edit)["source"], Value::Null);
        open(&mut page, "flowchart TD\n  a[One] --> b[Two]");
        for edit in [
            json!({"add": {"key": "nothing of the kind", "beside": null}}),
            json!({"choose": {"part": {"node": "a"}, "key": "nothing of the kind"}}),
            json!({"remove": {"part": {"node": "nowhere"}}}),
        ] {
            let made = asked(&mut page, json!({"do": "edit", "edit": edit}));
            assert_eq!(made["source"], Value::Null, "{edit}");
        }
        assert!(page.answer(b"not a question").is_err());
        let broken = json!({"do": "open", "source": "flowchart TD\n  a[", "dark": true});
        assert!(asked(&mut page, broken)["error"].is_string());
    }
}

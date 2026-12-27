#![allow(clippy::expect_used)]

use super::*;
use crate::theme::{Accent, ThemeTokens};

const FLOW: &str = "flowchart LR\n    %% how it goes\n    a[Start] --> b{Is it ok?}\n    b -->|Yes| c([Go]) --> d\n    b -- No --> e[\"Stop #quot;now#quot;\"]\n    subgraph one [Group one]\n        f & g -.-> h((H))\n    end\n    d ==> f\n    style d fill:#eee\n    linkStyle 0,3 stroke-width:2px\n";
const SEQUENCE: &str = "sequenceDiagram\n    participant A as Alice\n    A->>+Bob: Hello\n    loop Every minute\n        Bob-->>-A: Hi\n    end\n    Note over A,Bob: They talk\n    Bob->>Carol: And you\n    Carol->>Carol: Think\n";
const STATE: &str = "stateDiagram-v2\n    [*] --> Idle\n    Idle --> Busy : go\n    state Busy {\n        [*] --> Working\n        Working --> [*]\n    }\n    state \"Long name\" as done\n    Busy --> done\n    done --> [*]\n    note right of done : Finished\n";
const CLASS: &str = "classDiagram\n    class Animal {\n        +name\n        +eat()\n    }\n    Animal <|-- Duck\n    Animal \"1\" *-- \"many\" Leg : has\n    Duck : +swim()\n    note for Duck \"Quacks\"\n";
const ENTITY: &str = "erDiagram\n    CUSTOMER ||--o{ ORDER : places\n    ORDER ||--|{ LINE-ITEM : \"is made of\"\n    ORDER {\n        int number\n        string address\n    }\n";
const MIND: &str = "mindmap\n  root((Russ.MD))\n    Writing\n      Inline\n      Source\n    [Reading]\n      Diagrams\n    (Capture)\n";

const ALL: [&str; 6] = [FLOW, SEQUENCE, STATE, CLASS, ENTITY, MIND];

fn theme() -> DiagramTheme {
    DiagramTheme::new(&ThemeTokens::pro_light(Accent::InkBlue), "Helvetica Neue")
        .expect("the theme is made")
}

fn node(name: &str) -> Part {
    Part::Node(name.to_owned())
}

/// The text after an edit that is expected to be made.
#[track_caller]
fn after(source: &str, edit: Edit) -> String {
    let sketch = Sketch::read(source).expect("the sample is read");
    match sketch.edited(&edit, &theme()) {
        Some(edited) => edited.source,
        None => panic!(
            "{edit:?} was not made; it would give {:?}",
            sketch.apply(&edit)
        ),
    }
}

fn label(part: Part, text: &str) -> Edit {
    Edit::Label {
        part,
        text: text.to_owned(),
    }
}

fn choose(part: Part, key: &'static str) -> Edit {
    Edit::Choose {
        part: Some(part),
        key,
    }
}

fn connect(from: &str, to: &str) -> Edit {
    Edit::Connect {
        from: from.to_owned(),
        to: to.to_owned(),
    }
}

/// The lines of `after` that are not in `before`, and the ones that are gone.
fn changed(before: &str, after: &str) -> (Vec<String>, Vec<String>) {
    let without = |of: &str, from: &str| {
        let mut left: Vec<&str> = from.lines().collect();
        of.lines()
            .filter(|line| match left.iter().position(|other| other == line) {
                Some(at) => {
                    left.remove(at);
                    false
                }
                None => true,
            })
            .map(|line| line.trim().to_owned())
            .collect()
    };
    (without(after, before), without(before, after))
}

#[test]
fn every_sample_and_starter_is_read_and_drawn_whole() {
    for source in ALL.into_iter().chain(Family::ALL.map(Family::starter)) {
        let sketch = Sketch::read(source).unwrap_or_else(|| panic!("not read: {source}"));
        let laid = Arrangement::of(&sketch, source, &theme()).expect("it is laid out");
        assert!(
            laid.is_whole(&sketch),
            "{source}\nitems {:#?}\nareas {:#?}",
            sketch.items(),
            laid
        );
    }
    for family in Family::ALL {
        assert_eq!(
            Sketch::read(family.starter()).map(|s| s.family()),
            Some(family)
        );
    }
}

#[test]
fn every_edit_offered_for_every_part_gives_a_diagram_that_can_be_edited_again() {
    for source in ALL.into_iter().chain(Family::ALL.map(Family::starter)) {
        let sketch = Sketch::read(source).expect("the sample is read");
        let items = sketch.items();
        let mut edits: Vec<Edit> = Vec::new();
        for part in std::iter::once(None).chain(items.iter().map(|item| Some(item.part.clone()))) {
            for addition in sketch.additions(part.as_ref()) {
                edits.push(Edit::Add {
                    key: addition.key,
                    beside: part.clone(),
                });
            }
            for option in sketch
                .choices(part.as_ref())
                .iter()
                .flat_map(|choices| choices.options)
            {
                edits.push(Edit::Choose {
                    part: part.clone(),
                    key: option.key,
                });
            }
        }
        for item in &items {
            if !item.label.is_empty() || matches!(item.part, Part::Link(_)) {
                edits.push(label(
                    item.part.clone(),
                    "Some (new) \"words\"; #1 & <b>\nover two",
                ));
                edits.push(label(item.part.clone(), "Fresh"));
            }
        }
        for edit in edits {
            let made = sketch.edited(&edit, &theme());
            // A state's end cannot be left, which is found out by asking.
            let refused = matches!(&edit, Edit::Add { beside: Some(Part::Node(id)), .. } if id.ends_with("_end"));
            assert!(
                made.is_some() || refused,
                "{edit:?} on\n{source}\ngave {:?}",
                sketch.apply(&edit).map(|edited| edited.source)
            );
            if let Some(made) = made {
                assert!(made.source.ends_with('\n') == source.ends_with('\n'));
            }
        }
    }
}

#[test]
fn every_part_can_be_taken_away_and_takes_nothing_else_with_it() {
    for source in ALL {
        let sketch = Sketch::read(source).expect("the sample is read");
        let names = |sketch: &Sketch| -> Vec<Part> {
            sketch
                .items()
                .into_iter()
                .map(|item| item.part)
                .filter(|part| matches!(part, Part::Node(_)))
                .collect()
        };
        for item in sketch.items() {
            let Some(edited) = sketch.edited(
                &Edit::Remove {
                    part: item.part.clone(),
                },
                &theme(),
            ) else {
                let root = item.part == node("0");
                let mark = item.label.is_empty();
                assert!(root || mark, "{:?} stayed in\n{source}", item.part);
                continue;
            };
            let left = Sketch::read(&edited.source).expect("what is left is read");
            // A mind map's ideas go by their place, and what is in a state goes with it.
            if matches!(sketch.family(), Family::MindMap | Family::State) {
                continue;
            }
            let mut expected = names(&sketch);
            expected.retain(|part| *part != item.part);
            let mut found = names(&left);
            expected.sort_by_key(|part| format!("{part:?}"));
            found.sort_by_key(|part| format!("{part:?}"));
            assert_eq!(
                found, expected,
                "{:?} from\n{source}\n{}",
                item.part, edited.source
            );
        }
    }
}

#[test]
fn an_edit_changes_only_the_line_it_is_about() {
    let cases: Vec<(&str, Edit, &[&str], &[&str])> = vec![
        (
            FLOW,
            label(node("a"), "Begin"),
            &["a[Begin] --> b{Is it ok?}"],
            &["a[Start] --> b{Is it ok?}"],
        ),
        (
            FLOW,
            label(node("g"), "Two words"),
            &["f & g[Two words] -.-> h((H))"],
            &["f & g -.-> h((H))"],
        ),
        (
            FLOW,
            label(node("c"), "a (b)"),
            &["b -->|Yes| c([\"a (b)\"]) --> d"],
            &["b -->|Yes| c([Go]) --> d"],
        ),
        (
            FLOW,
            label(Part::Link(3), "Never"),
            &["b -- Never --> e[\"Stop #quot;now#quot;\"]"],
            &["b -- No --> e[\"Stop #quot;now#quot;\"]"],
        ),
        (
            FLOW,
            choose(node("a"), "decision"),
            &["a{Start} --> b{Is it ok?}"],
            &["a[Start] --> b{Is it ok?}"],
        ),
        (
            FLOW,
            choose(Part::Link(0), "dotted-arrow"),
            &["a[Start] -.-> b{Is it ok?}"],
            &["a[Start] --> b{Is it ok?}"],
        ),
        (
            FLOW,
            choose(Part::Link(4), "line"),
            &["f --- h((H))", "g -.-> h"],
            &["f & g -.-> h((H))"],
        ),
        (FLOW, connect("a", "d"), &["a --> d"], &[]),
        (
            FLOW,
            Edit::Choose {
                part: None,
                key: "TB",
            },
            &["flowchart TB"],
            &["flowchart LR"],
        ),
        (
            SEQUENCE,
            label(Part::Link(0), "Hey"),
            &["A->>+Bob: Hey"],
            &["A->>+Bob: Hello"],
        ),
        (
            SEQUENCE,
            choose(Part::Link(0), "-->>"),
            &["A-->>+Bob: Hello"],
            &["A->>+Bob: Hello"],
        ),
        (
            SEQUENCE,
            connect("Carol", "A"),
            &["Carol->>A: New message"],
            &[],
        ),
        (
            STATE,
            label(node("Idle"), "At rest"),
            &["state \"At rest\" as Idle"],
            &[],
        ),
        (
            STATE,
            label(Part::Link(1), "start"),
            &["Idle --> Busy : start"],
            &["Idle --> Busy : go"],
        ),
        (
            CLASS,
            choose(Part::Link(1), "has"),
            &["Animal \"1\" o-- \"many\" Leg : has"],
            &["Animal \"1\" *-- \"many\" Leg : has"],
        ),
        (
            CLASS,
            Edit::Reverse {
                part: Part::Link(0),
            },
            &["Animal --|> Duck"],
            &["Animal <|-- Duck"],
        ),
        (
            ENTITY,
            choose(Part::Link(0), "to-many"),
            &["CUSTOMER ||--|{ ORDER : places"],
            &["CUSTOMER ||--o{ ORDER : places"],
        ),
        (
            ENTITY,
            choose(Part::Link(0), "dashed"),
            &["CUSTOMER ||..o{ ORDER : places"],
            &["CUSTOMER ||--o{ ORDER : places"],
        ),
        (MIND, label(node("2"), "In line"), &["In line"], &["Inline"]),
        (
            MIND,
            choose(node("1"), "cloud"),
            &[")Writing("],
            &["Writing"],
        ),
    ];
    for (source, edit, added, gone) in cases {
        let made = after(source, edit.clone());
        let (new, old) = changed(source, &made);
        assert_eq!(
            (new, old),
            (
                added.iter().map(|s| s.to_string()).collect(),
                gone.iter().map(|s| s.to_string()).collect()
            ),
            "{edit:?}\n{made}"
        );
    }
}

#[test]
fn taking_a_box_out_of_a_chain_keeps_the_rest_and_the_numbered_styles() {
    let made = after(FLOW, Edit::Remove { part: node("c") });
    // Line 1 and 2 went, so the style of line 3 is now for line 1.
    assert!(made.contains("linkStyle 0,1 stroke-width"), "{made}");
    assert!(made.contains("%% how it goes"));
    assert!(
        made.contains("d ==> f") && made.contains("style d"),
        "{made}"
    );
    let made = after(FLOW, Edit::Remove { part: node("d") });
    assert!(!made.contains("style d"), "{made}");
    assert!(made.contains("b -->|Yes| c([Go])"), "{made}");
}

#[test]
fn a_class_and_an_entity_are_renamed_everywhere_they_are_named() {
    let made = after(CLASS, label(node("Duck"), "Goose"));
    assert!(!made.contains("Duck"), "{made}");
    let made = after(ENTITY, label(node("ORDER"), "BASKET"));
    assert!(!made.contains("ORDER"), "{made}");
    let made = after(CLASS, label(node("Leg"), "A leg"));
    assert!(made.contains("class Leg[\"A leg\"]"), "{made}");
}

#[test]
fn the_lines_in_a_box_are_written_between_its_braces() {
    let details = |name: &str, text: &str| Edit::Details {
        part: node(name),
        text: text.to_owned(),
    };
    let read = |source: &str, name: &str| {
        Sketch::read(source).and_then(|sketch| sketch.details(&node(name)))
    };
    assert_eq!(read(CLASS, "Animal").as_deref(), Some("+name\n+eat()"));
    assert_eq!(read(CLASS, "Duck").as_deref(), Some("+swim()"));
    for (source, name, lines) in [
        (CLASS, "Animal", "+age\n+sleep()"),
        (CLASS, "Duck", "+quack()"),
        (CLASS, "Leg", "+length"),
        (CLASS, "Animal", ""),
        (ENTITY, "ORDER", "int number PK"),
        (ENTITY, "CUSTOMER", "string name"),
        (ENTITY, "ORDER", ""),
    ] {
        let made = after(source, details(name, lines));
        assert_eq!(read(&made, name).as_deref(), Some(lines), "{made}");
    }
}

#[test]
fn a_bar_goes_whole_when_the_message_at_one_end_of_it_goes() {
    let made = after(
        SEQUENCE,
        Edit::Remove {
            part: Part::Link(0),
        },
    );
    assert!(made.contains("Bob-->>A: Hi"), "{made}");
    let made = after(
        SEQUENCE,
        Edit::Remove {
            part: Part::Link(1),
        },
    );
    assert!(made.contains("A->>Bob: Hello"), "{made}");
    let made = after(
        SEQUENCE,
        Edit::Reverse {
            part: Part::Link(0),
        },
    );
    assert!(
        made.contains("Bob->>A: Hello") && made.contains("Bob-->>A: Hi"),
        "{made}"
    );
    let long = "sequenceDiagram\n  A->>B: one\n  activate B\n  B->>A: two\n  deactivate B\n";
    let made = after(long, Edit::Remove { part: node("B") });
    assert_eq!(made, "sequenceDiagram\n  participant A\n");
}

#[test]
fn messages_and_branches_change_places() {
    let moved = |part, later| Edit::Move { part, later };
    let made = after(SEQUENCE, moved(Part::Link(2), true));
    assert!(
        made.find("Carol->>Carol") < made.find("Bob->>Carol"),
        "{made}"
    );
    let made = after(MIND, moved(node("1"), true));
    assert_eq!(
        made,
        "mindmap\n  root((Russ.MD))\n    [Reading]\n      Diagrams\n    Writing\n      Inline\n      Source\n    (Capture)\n"
    );
    let sketch = Sketch::read(MIND).expect("read");
    let edited = sketch.apply(&moved(node("1"), true)).expect("made");
    assert_eq!(edited.select, Some(node("3")));
    let edited = sketch.apply(&connect("1", "4")).expect("made");
    assert_eq!(
        edited.source,
        "mindmap\n  root((Russ.MD))\n    [Reading]\n      Writing\n        Inline\n        Source\n      Diagrams\n    (Capture)\n"
            .replace("      Writing\n        Inline\n        Source\n      Diagrams\n", "      Diagrams\n      Writing\n        Inline\n        Source\n")
    );
    let again = Sketch::read(&edited.source).expect("read");
    let selected = edited.select.and_then(|part| again.item(&part));
    assert_eq!(selected.map(|item| item.label).as_deref(), Some("Writing"));
    // An idea does not go under itself.
    assert!(sketch.apply(&connect("1", "2")).is_none());
}

#[test]
fn what_is_added_is_what_is_selected() {
    for source in ALL {
        let sketch = Sketch::read(source).expect("read");
        let known = sketch.items().len();
        for part in std::iter::once(None).chain(sketch.items().into_iter().map(|i| Some(i.part))) {
            for addition in sketch.additions(part.as_ref()) {
                let edit = Edit::Add {
                    key: addition.key,
                    beside: part.clone(),
                };
                let Some(edited) = sketch.edited(&edit, &theme()) else {
                    continue;
                };
                let now = Sketch::read(&edited.source).expect("read");
                assert!(now.items().len() > known, "{edit:?}\n{}", edited.source);
                let item = edited.select.as_ref().and_then(|part| now.item(part));
                let item = item.unwrap_or_else(|| panic!("{edit:?} selects nothing"));
                let fresh = item.label.starts_with("New")
                    || item.label.is_empty()
                    || item.label.starts_with("Class")
                    || item.label.starts_with("ENTITY");
                assert!(fresh, "{edit:?} selected {item:?}\n{}", edited.source);
            }
        }
    }
}

#[test]
fn a_diagram_with_something_unknown_in_it_is_not_offered() {
    for source in [
        "",
        "pie\n  \"a\" : 1\n",
        "flowchart LR\n  a --> b\n  what is this?\n",
        "flowchart LR\n  a --> b[unclosed\n",
        "stateDiagram-v2\n  state a {\n    b\n    --\n    c\n  }\n",
        "sequenceDiagram\n  loop x\n  A->>B: hi\n",
        "classDiagram\n  A <|-- B\n  A ~~ B\n",
    ] {
        assert!(Sketch::read(source).is_none(), "{source}");
    }
}

#[test]
fn windows_line_endings_and_front_matter_are_read_over() {
    let source = "---\ntitle: Hello\n---\nflowchart TD\n  a --> b\n";
    let made = after(source, label(node("a"), "One"));
    assert_eq!(
        made,
        "---\ntitle: Hello\n---\nflowchart TD\n  a[One] --> b\n"
    );
}

/// Every area is where the drawing has the box it is for: a shape in the SVG has the
/// same middle.
#[test]
fn the_areas_are_where_the_words_are_drawn() {
    for source in ALL {
        let sketch = Sketch::read(source).expect("read");
        let drawing = crate::diagram::render(source, &theme()).expect("drawn");
        let laid = Arrangement::of(&sketch, source, &theme()).expect("laid out");
        assert_eq!((laid.width, laid.height), (drawing.width, drawing.height));
        let words = words_of(&drawing.svg);
        for item in sketch.items() {
            let Some(first) = item.label.split_whitespace().next() else {
                continue;
            };
            let area = laid.area(&item.part).expect("an area");
            let spots: Vec<Spot> = area.boxes.iter().chain(&area.label).copied().collect();
            let near = words.iter().any(|(word, x, y)| {
                word.contains(first)
                    && spots.iter().any(|spot| {
                        let slack = Spot {
                            x: spot.x - 8.,
                            y: spot.y - 8.,
                            width: spot.width + 16.,
                            height: spot.height + 16.,
                        };
                        slack.holds(*x, *y)
                    })
            });
            assert!(near, "{item:?} at {spots:?} is not among {words:?}");
        }
    }
}

/// The words in a drawing and where each begins or is centred, in the drawing's own size.
fn words_of(svg: &str) -> Vec<(String, f32, f32)> {
    let (left, top) = crate::diagram::origin(svg).expect("a viewBox");
    let tree = texts(svg);
    tree.into_iter()
        .map(|(words, x, y)| (words, x - left, y - top))
        .collect()
}

/// Every `<text>` with a place of its own, by reading the tags. `merman` writes flat
/// SVG, with groups moved and nothing more.
fn texts(svg: &str) -> Vec<(String, f32, f32)> {
    let mut found = Vec::new();
    let mut moved: Vec<(f32, f32)> = vec![(0., 0.)];
    let value = |tag: &str, name: &str| -> Option<f32> {
        let from = tag.find(&format!(" {name}=\""))? + name.len() + 3;
        let written = &tag[from..];
        written[..written.find('"')?]
            .split(' ')
            .next()?
            .parse()
            .ok()
    };
    let mut rest = svg;
    let mut at: Option<(f32, f32)> = None;
    while let Some(open) = rest.find('<') {
        let words = rest[..open].trim();
        if let Some((x, y)) = at
            && !words.is_empty()
        {
            found.push((words.to_owned(), x, y));
        }
        rest = &rest[open..];
        let Some(close) = rest.find('>') else { break };
        let tag = &rest[..close + 1];
        let (dx, dy) = *moved.last().unwrap_or(&(0., 0.));
        if tag.starts_with("<g") {
            let shift = tag.split("transform=\"").nth(1).and_then(|written| {
                let inner = &written[written.find('(')? + 1..written.find(')')?];
                let numbers: Vec<f32> = inner
                    .split([',', ' '])
                    .filter_map(|n| n.parse().ok())
                    .collect();
                match numbers[..] {
                    [x, y] | [_, _, _, _, x, y] => Some((x, y)),
                    _ => None,
                }
            });
            let (x, y) = shift.unwrap_or((0., 0.));
            if !tag.ends_with("/>") {
                moved.push((dx + x, dy + y));
            }
        } else if tag.starts_with("</g") {
            moved.pop();
        } else if tag.starts_with("<text") || tag.starts_with("<tspan") {
            let before = at.unwrap_or((dx, dy));
            at = Some((
                value(tag, "x").map_or(before.0, |x| x + dx),
                value(tag, "y").map_or(before.1, |y| y + dy),
            ));
        } else if tag.starts_with("</text") {
            at = None;
        }
        rest = &rest[close + 1..];
    }
    found
}

#[test]
fn a_click_finds_the_box_the_line_or_the_group_under_it() {
    let sketch = Sketch::read(FLOW).expect("read");
    let laid = Arrangement::of(&sketch, FLOW, &theme()).expect("laid out");
    for item in sketch.items() {
        let area = laid.area(&item.part).expect("an area");
        let place = match &item.part {
            Part::Node(_) => area.boxes[0].centre(),
            Part::Link(_) => area.anchor().expect("somewhere").centre(),
            // Its top left corner has nothing else in it.
            _ => (area.boxes[0].x + 4., area.boxes[0].y + 4.),
        };
        assert_eq!(laid.at(place.0, place.1), Some(&item.part));
    }
    assert_eq!(laid.at(-20., -20.), None);
    // The diagram runs to the right, so what is to the right of the first is the second.
    assert_eq!(laid.towards(&node("a"), 1., 0.), Some(&Part::Link(0)));
}

#[test]
fn a_diagram_is_put_on_lines_of_its_own_and_found_again() {
    for text in ["", "Words", "Words\r\n\r\nMore\r\n"] {
        let change = insert(text, 0..0, &[], Family::MindMap).expect("it is put in");
        let mut made = text.to_owned();
        made.replace_range(change.range.clone(), &change.with);
        let block = &made[change.select.clone()];
        assert!(block.starts_with("```mermaid") && block.ends_with("```"));
        let inner = body(block).expect("it has a body");
        assert_eq!(plain(&block[inner]), Family::MindMap.starter());
        assert_eq!(made.contains('\r'), text.contains('\r'));
    }
    assert!(
        insert(
            "```\ncode\n```\n",
            5..5,
            std::slice::from_ref(&(0..3)),
            Family::Flowchart
        )
        .is_none()
    );
}

/// How many is read back as what was chosen.
#[test]
fn the_ends_of_a_relation_say_how_many() {
    let source = "erDiagram\n    NOTE ||--o{ TASK : has\n    NOTE }|..o| TAG : has\n";
    let sketch = Sketch::read(source).expect("read");
    let chosen = |ix| -> Vec<_> {
        sketch
            .choices(Some(&Part::Link(ix)))
            .into_iter()
            .filter_map(|choices| choices.chosen)
            .collect()
    };
    assert_eq!(chosen(0), ["from-one", "solid", "to-any"]);
    assert_eq!(chosen(1), ["from-many", "dashed", "to-maybe"]);
}

/// A line is followed where it is drawn, round its corners and all.
#[test]
fn a_line_goes_where_it_is_drawn() {
    let source = "flowchart LR\n    a --> b\n    b --> c\n    c --> d\n    a --> d\n";
    let sketch = Sketch::read(source).expect("read");
    let laid = Arrangement::of(&sketch, source, &theme()).expect("laid out");
    let round = laid.area(&Part::Link(3)).expect("an area");
    // Many more points than its corners, and none of them at a corner.
    assert!(round.path.len() > 12, "{:?}", round.path);
    let lowest = round.path.iter().map(|at| at.1).fold(0., f32::max);
    let corner = (round.path[0].0, lowest);
    assert!(
        round
            .path
            .iter()
            .all(|at| (at.0 - corner.0).hypot(at.1 - corner.1) > 3.),
        "{:?}",
        round.path
    );
}

#[test]
fn a_diagram_is_found_in_a_note_by_its_first_line() {
    let note = "# Flow\n\n```mermaid\nflowchart LR\n  a --> b\n```\n\nMore.\n\n  ~~~~ mermaid wide\n  pie\n  ~~~\n  ~~~~\n";
    let at = note.find("```").expect("a fence");
    let block = block_at(note, at).expect("a block");
    assert_eq!(&note[block], "```mermaid\nflowchart LR\n  a --> b\n```");
    // Anywhere on that line, with an indent and a longer fence.
    let at = note.find("wide").expect("a word");
    let block = block_at(note, at).expect("a block");
    assert_eq!(&note[block], "~~~~ mermaid wide\n  pie\n  ~~~\n  ~~~~");
    assert_eq!(block_at(note, 0), None);
    assert_eq!(block_at(note, note.find("a -->").expect("a line")), None);
    // One that is not closed goes on to the end.
    let open = "```mermaid\nflowchart LR\n";
    assert_eq!(block_at(open, 0), Some(0..open.len()));
    assert_eq!(block_at("```rust\n```\n", 0), None);
    // And by anywhere in it.
    let round = |words: &str| {
        let block = block_round(note, note.find(words).expect("words"));
        block.map(|block| note[block].lines().count())
    };
    assert_eq!(round("a -->"), Some(4));
    assert_eq!(round("pie"), Some(4));
    assert_eq!(round("More."), None);
    // What is in another block is the text of that.
    let shown = "````md\n```mermaid\npie\n```\n````\n";
    assert_eq!(block_round(shown, shown.find("pie").expect("words")), None);
}

#[test]
fn only_what_is_different_is_replaced() {
    let written = "flowchart LR\r\n  a[One] --> b\r\n";
    let (range, with) = difference(written, "flowchart LR\n  a[Two] --> b");
    assert_eq!(&written[range.clone()], "One");
    assert_eq!(with, "Two");
    let (range, with) = difference("a\nb\n", "a\nx\nb");
    let mut text = "a\nb\n".to_owned();
    text.replace_range(range, &with);
    assert_eq!(text, "a\nx\nb\n");
}

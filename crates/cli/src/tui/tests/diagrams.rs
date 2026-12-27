//! The page of a diagram: its parts, what can be done to them, and its source.

use ratatui::crossterm::event::{MouseButton, MouseEventKind};

use super::*;
use crate::render::Goes;
use crate::tui::app::{Spot, View};

const CHART: &str = "# Tea\n\nBefore.\n\n```mermaid\nflowchart LR\n  kettle[Boil the kettle] --> pot[Warm the pot]\n  pot -->|then| cup([Pour])\n```\n\nAfter.\n";
const CALLS: &str = "# Calls\n\n```mermaid\nsequenceDiagram\n  participant A as Ann\n  participant B as Bob\n  A->>B: Hello\n  B-->>A: Goodbye\n```\n";
const SHAPES: &str =
    "# Shapes\n\n```mermaid\nclassDiagram\n  class Shape {\n    +name\n  }\n  class Circle\n```\n";
const SHARE: &str = "# Share\n\n```mermaid\npie\n  \"Tea\" : 3\n  \"Cake\" : 1\n```\n";

/// The page of the diagram in a note that has one.
fn open(text: &str) -> Run {
    let mut run = Run::new(130, 34, &[("Tea.md", text)]);
    run.keys("3");
    run.press(KeyCode::Enter);
    run.open_diagram();
    run
}

impl Run {
    fn open_diagram(&mut self) {
        self.app.column = Column::Note;
        for _ in 0..8 {
            self.press(KeyCode::Tab);
            self.screen();
            if matches!(
                self.app.chosen_mark().map(|mark| &mark.goes),
                Some(Goes::Diagram(_))
            ) {
                let ask = self.press(KeyCode::Enter);
                self.settle(ask);
                self.screen();
                assert!(self.app.board.is_some());
                return;
            }
        }
        panic!("there is no diagram");
    }

    fn rows(&self) -> Vec<String> {
        let rows = self.app.board.as_ref().unwrap().rows();
        let ends = |ends: Option<(String, String)>| {
            ends.map(|(from, to)| format!("{from} → {to}"))
                .unwrap_or_default()
        };
        let row = |row: crate::tui::app::Part| format!("{} {}", ends(row.ends), row.words);
        rows.into_iter()
            .map(|of| row(of).trim().to_owned())
            .collect()
    }

    fn on_part(&self) -> usize {
        self.app.board.as_ref().unwrap().row()
    }

    fn choose_part(&mut self, name: &str) {
        let rows = self.rows();
        let at = rows.iter().position(|row| row == name);
        let at = at.unwrap_or_else(|| panic!("{name} is not in {rows:?}"));
        self.press(KeyCode::Home);
        for _ in 0..at {
            self.press(KeyCode::Down);
        }
        assert_eq!(self.on_part(), at);
    }

    /// Writes this in the box that is up, in place of what is there, which is selected.
    fn write_words(&mut self, words: &str) {
        assert!(self.app.form.is_some());
        self.keys(words);
        assert_eq!(self.press(KeyCode::Enter), None);
    }

    fn leave_diagram(&mut self) {
        while self.app.board.is_some() {
            let ask = self.press(KeyCode::Esc);
            self.settle(ask);
        }
        assert!(self.app.editor.is_none());
    }

    fn doings(&self) -> Vec<String> {
        let offers = &self.app.picker.as_ref().unwrap().offers;
        let offers = offers.iter().filter(|offer| !offer.is_rule());
        offers.map(|offer| offer.name.clone()).collect()
    }
}

#[test]
fn a_diagram_has_a_page_with_its_parts_and_its_text() {
    let mut run = open(CHART);
    assert_eq!(
        run.rows(),
        [
            "Flowchart",
            "Boil the kettle",
            "Warm the pot",
            "Pour",
            "Boil the kettle → Warm the pot",
            "Warm the pot → Pour then",
        ]
    );
    let screen = run.screen();
    assert!(screen.contains("Tea / Flowchart"), "{screen}");
    // Where nothing is drawn its text is beside them, and the list and the sidebar are not.
    assert!(screen.contains("pot -->|then| cup([Pour])"), "{screen}");
    assert!(!screen.contains("Inbox"), "{screen}");
    // The keys that are told of are those of the page, and what puts them away stays there.
    run.keys("?");
    assert!(run.screen().contains("Write its Mermaid source"));
    run.press(KeyCode::Esc);
    assert!(!run.app.help && run.app.board.is_some());
    // `esc` goes from a part to the whole of it, and then back to the note.
    run.press(KeyCode::Down);
    assert_eq!(run.on_part(), 1);
    run.press(KeyCode::Esc);
    assert_eq!(run.on_part(), 0);
    run.leave_diagram();
    assert!(run.screen().contains("Before."));
    assert_eq!(run.read("Tea.md"), CHART);
}

#[test]
fn the_words_on_a_part_are_written_in_the_note_and_can_be_undone() {
    let mut run = open(CHART);
    run.choose_part("Warm the pot");
    run.press(KeyCode::Enter);
    let form = run.app.form.as_ref().unwrap();
    assert_eq!(form.title, "Flowchart: Warm the pot");
    run.write_words("Warm it well");
    // It is still what is chosen, and is in the note's text.
    assert_eq!(run.rows()[run.on_part()], "Warm it well");
    let changed = CHART.replace("Warm the pot", "Warm it well");
    assert_eq!(run.app.editor.as_mut().unwrap().text(), changed);
    run.control('z');
    run.screen();
    assert_eq!(run.rows()[run.on_part()], "Warm the pot");
    run.control('y');
    run.leave_diagram();
    assert_eq!(run.read("Tea.md"), changed);
    // A line can be broken, and what is left as it was changes nothing.
    run.open_diagram();
    run.choose_part("Pour");
    run.press(KeyCode::Enter);
    run.press(KeyCode::Enter);
    assert!(run.app.form.is_none());
    run.press(KeyCode::Enter);
    run.press(KeyCode::End);
    run.control('j');
    run.keys("it");
    run.press(KeyCode::Enter);
    assert_eq!(run.rows()[run.on_part()], "Pour it");
    run.leave_diagram();
    assert!(run.read("Tea.md").contains("Pour<br/>it"));
}

#[test]
fn parts_are_added_joined_turned_round_and_removed() {
    let mut run = open(CHART);
    run.choose_part("Pour");
    run.keys("a");
    let offered = run.doings();
    assert!(offered.contains(&"Box".to_owned()), "{offered:?}");
    assert_eq!(run.press(KeyCode::Enter), None);
    // What is new is written on at once.
    run.write_words("Drink");
    assert_eq!(run.rows()[run.on_part()], "Drink");
    run.take_from_menu("Join To");
    run.pick_named("Boil the kettle");
    let line = "Drink → Boil the kettle";
    assert_eq!(run.rows()[run.on_part()], line);
    run.take_from_menu("Reverse");
    assert!(run.rows().contains(&"Boil the kettle → Drink".to_owned()));
    run.choose_part("Drink");
    run.press(KeyCode::Backspace);
    let rows = run.rows();
    assert!(!rows.iter().any(|row| row.contains("Drink")), "{rows:?}");
    // The whole of it has a direction, and a part a shape.
    run.press(KeyCode::Home);
    run.take_from_menu("Direction");
    assert_eq!(run.offered()[1], "✓ Right");
    run.pick_named("  Down");
    run.leave_diagram();
    let text = run.read("Tea.md");
    assert!(
        text.contains("flowchart TB") || text.contains("flowchart TD"),
        "{text}"
    );
}

#[test]
fn messages_change_places_and_boxes_have_lines_in_them() {
    let mut run = open(CALLS);
    run.choose_part("Ann → Bob Hello");
    run.take_from_menu("Move Down");
    assert_eq!(run.rows()[3..], ["Bob → Ann Goodbye", "Ann → Bob Hello"]);
    run.leave_diagram();
    let mut run = open(SHAPES);
    run.choose_part("Shape");
    run.take_from_menu("Members");
    run.press(KeyCode::End);
    run.control('j');
    run.keys("+area()");
    run.press(KeyCode::Enter);
    run.leave_diagram();
    let text = run.read("Tea.md");
    assert!(
        text.contains("+name\n") && text.contains("+area()\n"),
        "{text}"
    );
}

#[test]
fn what_mermaid_cannot_draw_is_not_done() {
    let mut run = open(CHART);
    run.choose_part("Warm the pot → Pour then");
    run.take_from_menu("Remove");
    run.control('z');
    run.screen();
    let mut run = open(SHAPES);
    run.choose_part("Shape");
    run.take_from_menu("Members");
    run.press(KeyCode::End);
    run.control('j');
    run.keys("}");
    run.press(KeyCode::Enter);
    // The box stays, with what was typed and why.
    let form = run.app.form.as_ref().unwrap();
    assert_eq!(form.above[0].text, "Mermaid cannot draw that");
    assert_eq!(run.app.editor.as_mut().unwrap().text(), SHAPES);
    run.press(KeyCode::Esc);
    run.leave_diagram();
    assert_eq!(run.read("Tea.md"), SHAPES);
}

#[test]
fn the_source_is_written_beside_what_is_wrong_with_it() {
    let mut run = open(SHARE);
    // It is of a kind whose parts are not known, and is changed by its source.
    assert!(!run.app.board.as_ref().unwrap().has_parts());
    assert!(run.foot().starts_with("e source"), "{}", run.foot());
    run.keys("e");
    assert_eq!(run.app.board.as_ref().unwrap().view, View::Source);
    run.press(KeyCode::Enter);
    run.keys("\"Milk\" :");
    let screen = run.screen();
    assert!(
        run.app.board.as_ref().unwrap().problem.is_some(),
        "{screen}"
    );
    run.keys(" 2");
    run.screen();
    assert_eq!(run.app.board.as_ref().unwrap().problem, None);
    // Back to the drawing, and then to the note.
    assert!(run.foot().starts_with("esc back"));
    run.press(KeyCode::Esc);
    assert_eq!(run.app.board.as_ref().unwrap().view, View::Parts);
    run.leave_diagram();
    assert!(run.read("Tea.md").contains("\"Milk\" : 2\n```\n"));
}

#[test]
fn a_caret_that_leaves_the_source_is_in_the_note() {
    let mut run = open(CHART);
    run.keys("e");
    run.press(KeyCode::Down);
    assert!(run.app.board.is_some());
    run.press(KeyCode::Down);
    assert!(run.app.board.is_none() && run.app.editor.is_some());
    // From there it is opened again by name, and goes back to writing.
    run.press(KeyCode::Up);
    let control = KeyEvent::new(KeyCode::Char('o'), KeyModifiers::CONTROL);
    run.app.key(control);
    run.pick_named("Edit Diagram");
    assert_eq!(run.rows().len(), 6);
    run.press(KeyCode::Esc);
    assert!(run.app.board.is_none() && run.app.editor.is_some());
}

#[test]
fn a_whole_diagram_is_removed_from_the_note() {
    let mut run = open(CHART);
    run.press(KeyCode::Backspace);
    assert!(run.app.board.is_none());
    let editor = run.app.editor.as_mut().unwrap();
    assert_eq!(editor.text(), "# Tea\n\nBefore.\n\nAfter.\n");
    // The note is there to be written in, where it can be put back.
    run.control('z');
    assert_eq!(run.app.editor.as_mut().unwrap().text(), CHART);
}

#[test]
fn one_that_cannot_be_changed_is_only_looked_at() {
    let quoted = "# Tea\n\n> ```mermaid\n> flowchart LR\n>   a --> b\n> ```\n";
    let in_list = "# Tea\n\n- One\n\n  ```mermaid\n  flowchart LR\n    a --> b\n  ```\n";
    for text in [quoted, in_list] {
        let mut run = open(text);
        assert!(run.app.editor.is_none());
        assert_eq!(run.rows().len(), 4);
        run.press(KeyCode::Down);
        run.keys("ea");
        run.press(KeyCode::Backspace);
        assert!(run.app.picker.is_none() && run.app.form.is_none());
        run.keys(".");
        assert_eq!(run.doings(), ["Show Larger", "Save Diagram…"]);
        run.press(KeyCode::Esc);
        run.leave_diagram();
        assert_eq!(run.read("Tea.md"), text);
    }
}

#[test]
fn a_diagram_is_saved_as_a_file_from_its_page() {
    let mut run = open(CHART);
    run.keys("s");
    assert!(run.foot().contains("Tea diagram.svg"), "{}", run.foot());
    // What is typed is where it goes, and not a key of the page.
    run.keys("z");
    run.press(KeyCode::Esc);
    assert!(run.app.board.is_some());
    run.press(KeyCode::Down);
    assert_eq!(run.on_part(), 1);
}

#[test]
fn the_mouse_chooses_parts_writes_on_them_and_joins_them() {
    let mut run = open(CHART);
    let place = run.place_of(&Spot::Part(2));
    let press = |run: &mut Run, place: (u16, u16), button| {
        run.pointer(MouseEventKind::Down(button), place.0, place.1);
        run.pointer(MouseEventKind::Up(button), place.0, place.1);
        run.screen();
    };
    press(&mut run, place, MouseButton::Left);
    assert_eq!(run.on_part(), 2);
    press(&mut run, place, MouseButton::Left);
    assert!(run.app.form.is_some());
    run.press(KeyCode::Esc);
    press(&mut run, place, MouseButton::Right);
    assert_eq!(run.doings()[0], "Edit Words");
    run.press(KeyCode::Esc);
}

#[test]
fn the_drawing_has_the_page_and_its_parts_are_under_the_pointer() {
    let mut run = Run::new(130, 34, &[("Tea.md", CHART)]);
    let tokens = run.app.look.tokens.clone();
    run.app.pictures = Some(Pictures::with_cell(tokens, (10, 20)));
    run.keys("3");
    run.press(KeyCode::Enter);
    run.hang();
    run.open_diagram();
    assert_eq!(run.hang(), 1);
    let whole = run.parts();
    assert!(whole > 0);
    // Another part is another drawing. The one there was stays until that is here.
    run.press(KeyCode::Down);
    assert_eq!(run.parts(), whole);
    assert_eq!(run.hang(), 1);
    assert_eq!(run.parts(), whole);
    // Of those asked for on the way down only the last is drawn.
    run.press(KeyCode::Down);
    run.press(KeyCode::Down);
    assert_eq!(run.hang(), 1);
    // The arrows go from box to box as they are drawn, and a press chooses what is there.
    assert_eq!(run.rows()[run.on_part()], "Pour");
    run.press(KeyCode::Left);
    assert_ne!(run.rows()[run.on_part()], "Pour");
    let area = |run: &Run| {
        let mut spots = run.app.spots.iter();
        let found = spots.find(|(_, spot)| *spot == Spot::Drawn);
        found.unwrap().0
    };
    run.hang();
    run.screen();
    let drawn = area(&run);
    let row = drawn.y + drawn.height / 2;
    let press = |run: &mut Run, kind, column| run.pointer(kind, column, row);
    let left = MouseButton::Left;
    press(&mut run, MouseEventKind::Down(left), drawn.x + 3);
    press(&mut run, MouseEventKind::Up(left), drawn.x + 3);
    assert_eq!(run.rows()[run.on_part()], "Boil the kettle");
    // From one box to another is a line between them, and in one place it is to write on it.
    press(&mut run, MouseEventKind::Down(left), drawn.x + 3);
    press(&mut run, MouseEventKind::Up(left), drawn.x + 3);
    assert!(run.app.form.is_some());
    run.press(KeyCode::Esc);
    let far = drawn.right() - 4;
    press(&mut run, MouseEventKind::Down(left), far);
    press(&mut run, MouseEventKind::Up(left), drawn.x + 3);
    assert_eq!(run.rows()[run.on_part()], "Pour → Boil the kettle");
    // The drawing alone, and back.
    run.keys("z");
    run.screen();
    assert!(run.app.spots.iter().all(|(_, spot)| *spot != Spot::Part(1)));
    run.press(KeyCode::Esc);
    run.leave_diagram();
}

#[test]
fn a_change_from_elsewhere_is_taken_in_while_the_page_is_open() {
    let mut run = open(CHART);
    run.choose_part("Pour");
    let changed = CHART.replace("Warm the pot", "Warm the cup");
    fs::write(run.notes.root.join("Tea.md"), &changed).unwrap();
    run.scan();
    run.screen();
    assert!(run.rows().contains(&"Warm the cup".to_owned()));
    // What was chosen is still there, and stays so.
    assert_eq!(run.rows()[run.on_part()], "Pour");
    // Without its diagram there is nothing for the page to be of.
    fs::write(run.notes.root.join("Tea.md"), "# Tea\n").unwrap();
    run.scan();
    run.screen();
    assert!(run.app.board.is_none());
}

#[test]
fn a_diagram_in_a_file_from_outside_the_notes_is_changed_there() {
    let mut run = Run::new(130, 34, &sample());
    let path = run.file_at("Code/README.md", CHART);
    let mut page = run.over(&path);
    page.open_diagram();
    page.choose_part("Pour");
    page.press(KeyCode::Enter);
    page.write_words("Drink");
    while page.app.board.is_some() || page.app.editor.is_some() {
        if page.app.board.is_some() {
            page.press(KeyCode::Esc);
        }
        while let Some(ask) = page.app.due(Instant::now()) {
            let told = perform(&page.notes, &page.index(), ask);
            page.app.told(told);
            page.scan();
        }
    }
    let after = fs::read_to_string(&path).unwrap();
    assert_eq!(after, CHART.replace("Pour", "Drink"));
}

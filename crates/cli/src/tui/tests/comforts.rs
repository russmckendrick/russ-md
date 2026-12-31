//! The comforts of writing: the line that is written stays at the middle of the page, the
//! paragraphs round it are faded, and the user's text replacements are made.

use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::style::Color;

use super::over::plan;
use super::*;

/// As many paragraphs, each of one line, with an empty line between them.
fn paragraphs(count: usize) -> String {
    let all: Vec<String> = (1..=count).map(|nth| format!("Paragraph {nth}.")).collect();
    all.join("\n\n")
}

impl Run {
    /// The row that the caret is drawn in.
    fn caret_row(&mut self) -> u16 {
        self.screen();
        let spot = self.app.editor.as_ref().unwrap().caret_spot();
        spot.expect("the caret is in view").y
    }

    fn mouse_at(&mut self, kind: MouseEventKind, (column, row): (u16, u16)) {
        self.app.mouse(MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        });
    }

    fn ink(&mut self, words: &str) -> Color {
        let at = self.find(words);
        self.terminal.backend().buffer()[at].fg
    }

    fn does_command(&mut self, name: &str) {
        self.control('o');
        self.pick_named("Commands…");
        self.keys(name);
        let ask = self.press(KeyCode::Enter);
        self.carry_out(ask);
    }
}

#[test]
fn the_line_that_is_written_stays_at_the_middle() {
    let mut run = plan(&paragraphs(40));
    run.app.settings.typewriter = true;
    let top = run.caret_row();
    let mut rows = Vec::new();
    for _ in 0..90 {
        run.press(KeyCode::Down);
        rows.push(run.caret_row());
    }
    // It goes down the first half of the page, and then the text goes up under it, to the
    // very end of the note.
    let middle = *rows.last().unwrap();
    let reached = rows.iter().position(|&row| row == middle).unwrap();
    assert_eq!(usize::from(middle - top), reached + 1, "{rows:?}");
    assert!((10..=16).contains(&middle), "{rows:?}");
    assert!(rows[reached..].iter().all(|&row| row == middle), "{rows:?}");
    for _ in 0..3 {
        run.press(KeyCode::Enter);
        assert_eq!(run.caret_row(), middle);
    }
    run.keys("and");
    assert_eq!(run.caret_row(), middle);
    // And back up, until the note begins.
    for _ in 0..30 {
        run.press(KeyCode::Up);
        assert_eq!(run.caret_row(), middle);
    }
    for _ in 0..70 {
        run.press(KeyCode::Up);
    }
    assert_eq!(run.caret_row(), top);
    // It is as it was once it is not asked for.
    run.app.settings.typewriter = false;
    run.end();
    assert!(run.caret_row() > middle + 5);
}

#[test]
fn a_click_and_the_wheel_leave_the_page_where_it_is() {
    let mut run = plan(&paragraphs(40));
    run.app.settings.typewriter = true;
    for _ in 0..40 {
        run.press(KeyCode::Down);
    }
    let middle = run.caret_row();
    let left = MouseEventKind::Down(MouseButton::Left);
    let there = run.find("Paragraph 24.");
    assert_ne!(there.1, middle);
    run.mouse_at(left, there);
    assert_eq!(run.caret_row(), there.1, "the words stay under the pointer");
    assert_eq!(run.find("Paragraph 24."), there);
    run.keys("x");
    assert_eq!(
        run.caret_row(),
        middle,
        "and a key brings the line to the middle"
    );

    // Up from the end of the note, where there is nothing under the text.
    run.end();
    assert_eq!(run.caret_row(), middle);
    let was = run.find("Paragraph 40.").1;
    run.mouse_at(MouseEventKind::ScrollUp, there);
    assert!(run.find("Paragraph 40.").1 > was);
    run.keys("x");
    assert_eq!(run.caret_row(), middle);
}

#[test]
fn a_line_that_wraps_and_a_note_that_fits_are_held_too() {
    let long = "words that go on and on ".repeat(20);
    let mut run = plan(&format!("{}\n\n{long}", paragraphs(20)));
    run.app.settings.typewriter = true;
    run.end();
    let middle = run.caret_row();
    run.keys("more words of it to take up a line and the next one as well as that ");
    assert_eq!(run.caret_row(), middle);

    let mut run = plan("One\n\nTwo");
    run.app.settings.typewriter = true;
    let top = run.caret_row();
    run.press(KeyCode::Down);
    assert_eq!(
        run.caret_row(),
        top + 1,
        "it is not pushed down from the top"
    );
}

#[test]
fn all_but_the_paragraph_that_is_written_is_faded() {
    let mut run = plan("# Plan\n\nFirst of them.\n\nSecond of them,\non two lines.\n\nThird.");
    let ink = run.ink("Second");
    let mark = run.ink("# Plan");
    run.app.settings.dim_paragraphs = true;
    for _ in 0..4 {
        run.press(KeyCode::Down);
    }
    // The cell with the caret has colours of its own.
    run.press(KeyCode::Right);
    assert_eq!(run.ink("Second"), ink);
    assert_eq!(run.ink("on two lines"), ink, "all of the paragraph");
    let faded = run.ink("First");
    assert_ne!(faded, ink);
    assert_eq!(run.ink("Third"), faded);
    // Every paragraph that is selected in is written in.
    for _ in 0..3 {
        run.app
            .key(KeyEvent::new(KeyCode::Down, KeyModifiers::SHIFT));
    }
    run.app
        .key(KeyEvent::new(KeyCode::Right, KeyModifiers::SHIFT));
    assert_eq!(run.ink("ird"), ink);
    assert_ne!(run.ink("# Plan"), mark, "the heading is still back");
    // What is only read is at full strength.
    run.press(KeyCode::Esc);
    run.press(KeyCode::Esc);
    run.rest();
    assert!(run.app.editor.is_none());
    assert_eq!(run.ink("First"), ink);

    // A terminal with its own colours has a dim one.
    let mut run = plan("First.\n\nSecond.");
    run.app.look = Look::terminal();
    run.app.settings.dim_paragraphs = true;
    let at = run.find("Second");
    let cell = &run.terminal.backend().buffer()[at];
    assert!(cell.modifier.contains(ratatui::style::Modifier::DIM));
}

#[test]
fn both_are_commands_while_a_note_is_written_in_and_read() {
    let mut run = plan(&paragraphs(3));
    run.does_command("Toggle Typewriter Scrolling");
    assert!(run.notes.settings().typewriter);
    run.does_command("Toggle Dimming of Other");
    assert!(run.notes.settings().dim_paragraphs);
    assert!(run.app.editor.is_some(), "it is still written in");
    run.press(KeyCode::Esc);
    run.rest();
    assert!(run.app.editor.is_none());
    run.keys(":");
    run.keys("Toggle Typewriter");
    let ask = run.press(KeyCode::Enter);
    run.carry_out(ask);
    assert!(!run.notes.settings().typewriter);
}

/// As the system answers, for a list that is made up.
fn made_up(asked: &str) -> russmd_core::replacement::Found {
    let mut found = Vec::new();
    for (shortcut, with) in [("omw", "On my way!"), ("addr", "1 High St\nTown")] {
        found.extend(asked.match_indices(shortcut).filter_map(|(at, _)| {
            let next = asked[at + shortcut.len()..].chars().next();
            let ends = !next.is_some_and(char::is_alphanumeric);
            ends.then(|| (at..at + shortcut.len(), with.to_owned()))
        }));
    }
    found
}

#[test]
fn a_text_replacement_is_made_and_undone_to_what_was_typed() {
    let mut run = plan("");
    run.app.replacements = made_up;
    run.keys("omw and");
    assert_eq!(run.written(), "On my way! and");
    run.keys(" omw,");
    assert_eq!(run.written(), "On my way! and On my way!,");
    run.control('z');
    assert_eq!(run.written(), "On my way! and omw,");
    run.keys(" ok");
    assert_eq!(
        run.written(),
        "On my way! and omw, ok",
        "the caret is after it"
    );
    // Going back and on again is not typing.
    for _ in 0..4 {
        run.control('z');
    }
    assert_eq!(run.written(), "On my way! and ");
    for _ in 0..4 {
        run.control('y');
    }
    assert_eq!(run.written(), "On my way! and omw, ok");

    let mut run = plan("");
    run.app.replacements = made_up;
    run.keys("- omw");
    run.press(KeyCode::Enter);
    run.keys("`omw x` omws addr ");
    assert_eq!(
        run.written(),
        "- On my way!\n- `omw x` omws 1 High St\nTown "
    );
    // Not when it is turned off.
    run.app.settings.text_replacements = false;
    run.keys("omw ");
    assert!(run.written().ends_with("Town omw "));
}

#[test]
fn a_text_replacement_in_a_table_is_made_on_the_way_to_the_next_cell() {
    let table = "| a | b |\n| - | - |\n| c | omw |";
    let mut run = plan(table);
    run.app.replacements = made_up;
    for _ in 0..2 {
        run.press(KeyCode::Down);
    }
    run.press(KeyCode::Tab);
    run.press(KeyCode::Tab);
    assert!(run.written().contains("| omw |"), "{}", run.written());
    run.keys("addr");
    run.press(KeyCode::Tab);
    let written = run.written();
    assert!(written.contains("| 1 High St Town |"), "{written}");
    assert!(written.contains("| c | omw |"), "{written}");
}

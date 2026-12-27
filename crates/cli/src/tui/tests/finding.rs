//! Finding in a note, and replacing what is found.

use super::over::plan;
use super::*;

const TEXT: &str =
    "# Paint\n\nBuy **paint** and [more](https://paint.com).\n\nThe paint is \\*wet\\*.\n";

fn read(text: &str) -> Run {
    let mut run = Run::new(120, 30, &[("Plan.md", text), ("Other.md", "Other")]);
    run.keys("3");
    while run.app.shown.as_ref().unwrap().rel != Path::new("Plan.md") {
        run.press(KeyCode::Down);
    }
    run.press(KeyCode::Enter);
    run
}

impl Run {
    fn count(&self) -> String {
        self.app.finding.as_ref().unwrap().count()
    }

    /// The text on the page that is marked as the one the bar is on.
    fn marked(&mut self) -> String {
        self.screen();
        let found = self.app.look.found.bg;
        let buffer = self.terminal.backend().buffer();
        let cells = buffer
            .content
            .iter()
            .filter(|cell| cell.bg == found.unwrap());
        cells.map(|cell| cell.symbol()).collect()
    }
}

#[test]
fn what_is_typed_is_found_in_the_note_that_is_read() {
    let mut run = read(TEXT);
    run.control('f');
    let screen = run.screen();
    assert!(screen.contains("Find in note"), "{screen}");
    run.keys("paint");
    // The address is not drawn, and is found all the same, as in the app.
    assert_eq!(run.count(), "1 of 4");
    assert_eq!(run.marked(), "Paint");
    run.press(KeyCode::Enter);
    assert_eq!(run.count(), "2 of 4");
    assert_eq!(run.marked(), "paint");
    run.press(KeyCode::Up);
    run.press(KeyCode::Up);
    assert_eq!(run.count(), "4 of 4");
    // What is written with a backslash is on the page without it.
    run.control('u');
    run.keys("wet");
    assert_eq!(run.marked(), "wet");
    run.keys("ter");
    assert_eq!(run.count(), "No matches");
    run.press(KeyCode::Esc);
    assert!(run.app.finding.is_none());
    assert_eq!(run.app.column, Column::Note);
}

#[test]
fn a_match_out_of_view_is_brought_into_it() {
    let text = format!("Top\n\n{}The end is here\n", "A line\n\n".repeat(60));
    let mut run = read(&text);
    assert!(!run.screen().contains("The end is here"));
    run.control('f');
    run.keys("end is");
    let screen = run.screen();
    assert!(screen.contains("The end is here"), "{screen}");
}

#[test]
fn what_is_found_is_replaced_one_or_all() {
    let mut run = plan("one two one two one");
    run.control('f');
    run.keys("one");
    assert_eq!(run.count(), "1 of 3");
    run.press(KeyCode::Tab);
    assert!(run.screen().contains("Replace with"));
    run.keys("once");
    run.press(KeyCode::Enter);
    assert_eq!(run.written(), "once two one two one");
    assert_eq!(run.count(), "1 of 2");
    run.control('r');
    assert_eq!(run.written(), "once two once two once");
    assert_eq!(run.count(), "2 replaced");
    // All at once is one thing to undo, and the bar stays for more.
    run.control('z');
    assert_eq!(run.written(), "once two one two one");
    assert_eq!(run.count(), "1 of 2");
    run.press(KeyCode::Esc);
    let editor = run.app.editor.as_ref().unwrap();
    assert_eq!(editor.selection(), 9..12);
}

#[test]
fn what_is_selected_is_what_is_looked_for() {
    let mut run = plan("Buy the paint, then the other paint");
    run.control('e');
    run.select(5);
    run.control('f');
    assert_eq!(run.count(), "2 of 2");
}

#[test]
fn a_note_that_is_read_is_opened_for_something_in_it_to_be_replaced() {
    let mut run = read(TEXT);
    run.control('f');
    run.keys("wet");
    let ask = run.press(KeyCode::Tab);
    assert!(matches!(ask, Some(Ask::Write(_))), "{ask:?}");
    run.carry_out(ask);
    run.keys("dry");
    run.press(KeyCode::Enter);
    assert!(run.written().contains("The paint is \\*dry\\*."));
}

#[test]
fn the_bar_goes_with_the_note_it_is_for() {
    let mut run = read(TEXT);
    run.control('f');
    run.keys("paint");
    fs::remove_file(run.notes.root.join("Plan.md")).unwrap();
    run.scan();
    assert!(run.app.finding.is_none());
}

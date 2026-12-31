//! Adding a note to another, and moving what is selected to a note of its own.

use super::*;

const KICKOFF: &str = "---\ntags: [work, launch]\nstatus: draft\n---\n\n# Kickoff\n\nMeet on Tuesday. See [[#Agenda]].\n\n## Agenda\n\n- Scope\n";
const PLAN: &str = "# Launch plan\n\nBefore March.\n\n## Budget\n\nTravel is the most.\n\n- Venue\n- Print\n\n## Dates\n\nIn May.\n";
const SAM: &str = "# Sam\n\nRuns [[Kickoff]] and [[Launch plan#Budget]].\n";

fn notes() -> Run {
    let mut run = Run::new(
        120,
        40,
        &[
            ("Daily/2026-12-24.md", TODAY),
            ("Work/Kickoff.md", KICKOFF),
            ("Work/Launch plan.md", PLAN),
            ("Inbox/Sam.md", SAM),
            ("Templates/Meeting.md", "# {{title}}\n"),
        ],
    );
    run.app.root = run.notes.root.clone();
    run.keys("3");
    run
}

impl Run {
    /// Writes in the note called this, with the lines from this one to that one selected.
    fn select_lines(&mut self, title: &str, from: usize, to: usize) {
        self.choose(title);
        self.does(KeyCode::Char('e'));
        for _ in 0..30 {
            self.press(KeyCode::Up);
        }
        self.press(KeyCode::Home);
        let editor = self.app.editor.as_ref().unwrap();
        let line = |at: usize, text: &str| text[..at].matches('\n').count();
        let text = self.read(editor.rel.to_str().unwrap());
        let now = line(editor.selection().start, &text);
        for _ in now..from {
            self.press(KeyCode::Down);
        }
        for _ in from..to {
            self.app
                .key(KeyEvent::new(KeyCode::Down, KeyModifiers::SHIFT));
        }
        self.app
            .key(KeyEvent::new(KeyCode::End, KeyModifiers::SHIFT));
        self.screen();
    }

    fn take_from_text_menu(&mut self, name: &str) {
        self.app
            .key(KeyEvent::new(KeyCode::Char('o'), KeyModifiers::CONTROL));
        self.pick_named(name);
    }
}

#[test]
fn a_note_is_added_to_another_and_one_undo_takes_it_back() {
    let mut run = notes();
    run.choose("Kickoff");
    run.take_from_menu("Merge Into…");
    let screen = run.screen();
    for there in [
        "Merge “Kickoff”",
        "Its text goes at the end of the note you",
        "Its front matter is not added.",
        "tags: work, launch",
        "status: draft",
        "Launch plan",
    ] {
        assert!(screen.contains(there), "no {there} in {screen}");
    }
    // Neither the note itself nor a template is offered.
    let offered = run.offered();
    assert!(!offered.contains(&"Kickoff".to_owned()), "{offered:?}");
    assert!(!offered.iter().any(|name| name.contains("title")));

    // Nothing is chosen yet, so nothing is done.
    run.does(KeyCode::Enter);
    assert!(run.app.picker.is_some());
    assert_eq!(run.read("Work/Kickoff.md"), KICKOFF);

    run.keys("launch");
    run.terminal = Terminal::new(TestBackend::new(120, 12)).unwrap();
    run.does(KeyCode::Enter);
    assert!(run.app.picker.is_none());
    assert!(!run.has_file("Work/Kickoff.md"));
    let merged = "# Launch plan\n\nBefore March.\n\n## Budget\n\nTravel is the most.\n\n- Venue\n- Print\n\n## Dates\n\nIn May.\n\n## Kickoff\n\nMeet on Tuesday. See [[#Agenda]].\n\n### Agenda\n\n- Scope\n";
    assert_eq!(run.read("Work/Launch plan.md"), merged);
    let sam = "# Sam\n\nRuns [[Launch plan#Kickoff]] and [[Launch plan#Budget]].\n";
    assert_eq!(run.read("Inbox/Sam.md"), sam);
    assert_eq!(run.said(), "");
    // What it was added to is shown, at what was added.
    let screen = run.screen();
    let shown = run.app.shown.as_ref().unwrap();
    assert_eq!(shown.rel, Path::new("Work/Launch plan.md"));
    assert!(shown.scroll > 0);
    assert!(screen.contains("Meet on Tuesday. See Agenda."), "{screen}");

    run.does_control('z');
    assert_eq!(run.said(), "Merge: undone");
    assert_eq!(run.read("Work/Kickoff.md"), KICKOFF);
    assert_eq!(run.read("Work/Launch plan.md"), PLAN);
    assert_eq!(run.read("Inbox/Sam.md"), SAM);

    run.does_control('y');
    assert_eq!(run.read("Work/Launch plan.md"), merged);
    assert!(!run.has_file("Work/Kickoff.md"));
}

#[test]
fn the_arrows_choose_the_first_note_and_a_template_is_not_merged() {
    let mut run = notes();
    run.choose("Kickoff");
    run.take_from_menu("Merge Into…");
    run.press(KeyCode::Down);
    assert_eq!(run.app.picker.as_ref().unwrap().at, 0);
    run.press(KeyCode::Down);
    assert_eq!(run.app.picker.as_ref().unwrap().at, 1);
    run.keys("nothing is called this");
    assert!(run.screen().contains("No note is called that"));
    run.does(KeyCode::Enter);
    assert!(run.app.picker.is_some());
    run.press(KeyCode::Esc);
    run.app.offer_merges(Some("Templates/Meeting.md".into()));
    assert!(run.app.picker.is_none());
}

#[test]
fn what_is_selected_goes_to_a_note_of_its_own_with_its_heading_as_the_title() {
    let mut run = notes();
    run.select_lines("Launch plan", 4, 9);
    run.take_from_text_menu("Move to New Note…");
    let screen = run.screen();
    for there in [
        "Move to New Note",
        "What is selected goes to a new note in",
        "Budget",
    ] {
        assert!(screen.contains(there), "no {there} in {screen}");
    }
    assert_eq!(run.app.picker.as_ref().unwrap().input.text(), "Budget");
    run.does(KeyCode::Enter);
    assert!(run.app.editor.is_none());
    assert_eq!(
        run.read("Work/Budget.md"),
        "# Budget\n\nTravel is the most.\n\n- Venue\n- Print\n"
    );
    let left = "# Launch plan\n\nBefore March.\n\n[[Budget]]\n\n## Dates\n\nIn May.\n";
    assert_eq!(run.read("Work/Launch plan.md"), left);
    assert_eq!(
        run.read("Inbox/Sam.md"),
        "# Sam\n\nRuns [[Kickoff]] and [[Budget]].\n"
    );
    // The note it was in is still the one that is read.
    run.screen();
    let shown = run.app.shown.as_ref().unwrap();
    assert_eq!(shown.rel, Path::new("Work/Launch plan.md"));

    run.does_control('z');
    assert_eq!(run.said(), "Move to New Note: undone");
    assert_eq!(run.read("Work/Launch plan.md"), PLAN);
    assert_eq!(run.read("Inbox/Sam.md"), SAM);
    assert!(!run.has_file("Work/Budget.md"));
}

#[test]
fn what_was_just_typed_is_saved_first_and_a_title_that_is_taken_is_told() {
    let mut run = notes();
    run.select_lines("Launch plan", 13, 13);
    run.press(KeyCode::Right);
    run.press(KeyCode::Enter);
    run.keys("Or in June.");
    run.app
        .key(KeyEvent::new(KeyCode::Home, KeyModifiers::SHIFT));
    run.take_from_text_menu("Move to New Note…");
    assert_eq!(run.app.picker.as_ref().unwrap().input.text(), "");
    assert!(run.screen().contains("Type its title"));
    run.does(KeyCode::Enter);
    assert!(run.app.picker.is_some());
    run.keys("kickoff");
    assert!(run.screen().contains("kickoff 2.md"));
    run.does(KeyCode::Enter);
    let plan = run.read("Work/Launch plan.md");
    assert!(plan.ends_with("In May.\n\n[[kickoff 2|kickoff]]"), "{plan}");
    assert_eq!(run.read("Work/kickoff 2.md"), "# kickoff\n\nOr in June.\n");
    assert_eq!(run.read("Work/Kickoff.md"), KICKOFF);
}

#[test]
fn nothing_is_offered_with_nothing_selected_and_a_title_stays_where_it_is() {
    let mut run = notes();
    run.choose("Launch plan");
    run.does(KeyCode::Char('e'));
    run.app
        .key(KeyEvent::new(KeyCode::Char('o'), KeyModifiers::CONTROL));
    assert!(!run.offered().contains(&"Move to New Note…".to_owned()));
    run.press(KeyCode::Esc);
    run.does_control('q');
    run.select_lines("Launch plan", 0, 0);
    run.take_from_text_menu("Move to New Note…");
    assert!(run.app.picker.is_none());
    assert_eq!(
        run.said(),
        "Nothing was moved. A note keeps its title and its front matter. Select something else in it to move."
    );
    assert_eq!(run.read("Work/Launch plan.md"), PLAN);
}

#[test]
fn the_box_has_its_line_to_type_in_in_every_window() {
    for (width, height) in [(24, 6), (40, 12), (72, 20)] {
        let mut run = notes();
        run.terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        run.screen();
        run.app.offer_merges(Some("Work/Kickoff.md".into()));
        run.keys("launch");
        let screen = run.screen();
        assert!(screen.contains("launch"), "{width} by {height}: {screen}");
        assert!(
            screen.contains("Launch plan"),
            "{width} by {height}: {screen}"
        );
    }
}

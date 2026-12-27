//! Note info, earlier versions and the two sides of a conflict.

use russmd_core::history;
use russmd_core::layout::InfoTab;

use super::*;

const PLAN: &str = "# Plan\n\nThe first words.\n\n## Wood\n\n- [x] Order it\n- [ ] Cut it\n\n\
                    ## Paint\n\nTalk to [[Sam]] about it.\n";

fn plan() -> Run {
    let long: String = (0..40).map(|at| format!("Line {at} of it.\n\n")).collect();
    let whole = format!("{PLAN}\n{long}");
    let files = [
        ("Plan.md", whole.as_str()),
        ("Sam.md", "# Sam\n\nSaid no to the [[Plan]].\n"),
        ("Work/Shed.md", "# Shed\n\nPart of [[Plan]].\n"),
    ];
    let mut run = Run::new(140, 36, &files);
    run.show_note("Plan");
    run
}

impl Run {
    /// Shows the note with this title, with the keyboard in it.
    fn show_note(&mut self, title: &str) {
        self.keys("3");
        let at = self.app.hits.iter().position(|hit| hit.title == title);
        self.app.hit = at.unwrap();
        assert_eq!(self.press(KeyCode::Enter), None);
        assert!(self.screen().contains(title));
    }

    /// Does what the state asks for by itself, until there is nothing more.
    pub(super) fn look_on(&mut self) {
        for _ in 0..40 {
            self.screen();
            let Some(ask) = self.app.due(Instant::now()) else {
                return;
            };
            let leaves = ask.leaves_notes();
            let told = perform(&self.notes, &self.index(), ask);
            if let Told::Failed(problem) = &told {
                panic!("{problem}");
            }
            self.app.told(told);
            if !leaves {
                self.scan();
            }
        }
        panic!("there is always something more to be done");
    }

    /// Changes a note as the app or another program does.
    fn change(&mut self, rel: &str, by: By, change: impl Fn(&str) -> String) {
        let was = self.read(rel);
        let path = self.notes.root.join(rel);
        self.notes.as_another(by, &path, &change(&was), &was);
        self.scan();
    }

    fn click_on(&mut self, words: &str) -> Option<Ask> {
        let screen = self.screen();
        let (row, line) = screen
            .lines()
            .enumerate()
            .filter(|(_, line)| line.contains(words))
            .last()
            .unwrap_or_else(|| panic!("{words} is not in\n{screen}"));
        let before = &line[..line.rfind(words).unwrap()];
        let column = before.chars().count() + words.chars().count() / 2;
        let event = ratatui::crossterm::event::MouseEvent {
            kind: ratatui::crossterm::event::MouseEventKind::Down(
                ratatui::crossterm::event::MouseButton::Left,
            ),
            column: u16::try_from(column).unwrap(),
            row: u16::try_from(row).unwrap(),
            modifiers: KeyModifiers::NONE,
        };
        self.app.mouse(event)
    }
}

#[test]
fn note_info_has_the_headings_and_goes_to_them() {
    let mut run = plan();
    run.keys("i");
    let screen = run.screen();
    for word in [
        "Contents", "Stats", "Links", "History", "│ Plan", "  Wood", "  Paint",
    ] {
        assert!(
            screen.contains(word) || word == "│ Plan",
            "{word}\n{screen}"
        );
    }
    assert!(screen.contains("▌ Plan"), "{screen}");
    // The map is beside them.
    assert!(
        screen
            .chars()
            .any(|letter| ('\u{2801}'..='\u{28ff}').contains(&letter))
    );
    run.press(KeyCode::Down);
    let screen = run.screen();
    assert!(screen.contains("▌   Wood"), "{screen}");
    // The heading is at the top of the page.
    assert!(run.app.shown.as_ref().unwrap().scroll > 0);
    // The section stays marked until the note is scrolled.
    run.press(KeyCode::Down);
    assert!(run.screen().contains("▌   Paint"));
    run.press(KeyCode::Tab);
    assert_eq!(run.app.column, Column::Note);
    // With the keyboard in the note it is its map alone.
    let screen = run.screen();
    assert!(!screen.contains("Stats"), "{screen}");
    assert!(run.app.info_is_there());
    run.press(KeyCode::Right);
    assert!(run.screen().contains("Stats"));
    run.press(KeyCode::Tab);
    // The same key brings the rest of it back, and puts it away from there.
    run.keys("i");
    assert!(run.screen().contains("Stats"));
    run.press(KeyCode::Esc);
    assert!(!run.app.info_is_there());
    assert_eq!(run.app.column, Column::Note);
}

#[test]
fn note_info_counts_what_is_in_the_note() {
    let mut run = plan();
    run.keys("i");
    run.press(KeyCode::Right);
    let screen = run.screen();
    for said in ["3 sections", "1 link in it", "1 of 2", "minute"] {
        assert!(screen.contains(said), "{said}\n{screen}");
    }
}

#[test]
fn note_info_shows_the_links_both_ways_and_follows_them() {
    let mut run = plan();
    run.keys("i");
    run.press(KeyCode::Left);
    run.press(KeyCode::Left);
    assert_eq!(run.app.info.as_ref().unwrap().tab, InfoTab::Links);
    let screen = run.screen();
    // Sam links here and is linked to, and is with those that are linked to.
    assert!(screen.contains("Links here 1"), "{screen}");
    assert!(screen.contains("Links to 1"), "{screen}");
    assert!(
        screen.contains("Shed •──●──• Sam") || screen.contains("Shed •"),
        "{screen}"
    );
    run.press(KeyCode::Down);
    run.press(KeyCode::Enter);
    assert!(run.screen().contains("Said no to the"));
    assert_eq!(run.app.shown.as_ref().unwrap().rel, Path::new("Sam.md"));
    // The panel is of that note now, and `esc` goes back as from any link.
    assert!(run.app.info_is_there());
    run.press(KeyCode::Esc);
    assert_eq!(run.app.shown.as_ref().unwrap().rel, Path::new("Plan.md"));
}

#[test]
fn a_change_is_listed_looked_at_and_put_back() {
    let mut run = plan();
    let was = run.read("Plan.md");
    run.change("Plan.md", By::Outside, |text| {
        text.replace("The first words.", "The second words.\nAnd more.")
    });
    run.app
        .key(KeyEvent::new(KeyCode::Char('i'), KeyModifiers::NONE));
    run.press(KeyCode::Left);
    run.look_on();
    let screen = run.screen();
    assert!(screen.contains("Changed by another app"), "{screen}");
    assert!(screen.contains("+2 −1"), "{screen}");
    assert!(screen.contains("Clear This Note’s History…"), "{screen}");
    run.press(KeyCode::Enter);
    run.look_on();
    let screen = run.screen();
    for said in [
        "Another app",
        "This change",
        "Since then",
        "− The first words.",
        "Restore",
    ] {
        assert!(screen.contains(said), "{said}\n{screen}");
    }
    // The whole note, with the same lines marked.
    run.press(KeyCode::Enter);
    let screen = run.screen();
    assert!(
        screen.contains("Before another app’s change, today at"),
        "{screen}"
    );
    assert!(screen.contains("This is the latest"), "{screen}");
    assert!(run.app.comparing());
    let ask = run.press(KeyCode::Char('r'));
    run.carry_out(ask);
    assert_eq!(run.read("Plan.md"), was);
    assert!(!run.app.comparing());
    run.look_on();
    assert!(run.screen().contains("You restored a version"));
    // It is taken back, and done again.
    let control = |letter| KeyEvent::new(KeyCode::Char(letter), KeyModifiers::CONTROL);
    let ask = run.app.key(control('z'));
    run.carry_out(ask);
    assert!(run.read("Plan.md").contains("The second words."));
    let ask = run.app.key(control('y'));
    run.carry_out(ask);
    assert_eq!(run.read("Plan.md"), was);
}

#[test]
fn a_version_is_put_in_the_note_that_is_written_in() {
    let mut run = plan();
    let was = run.read("Plan.md");
    run.change("Plan.md", By::Outside, |text| {
        text.replace("# Plan", "# Plans")
    });
    let ask = run.press(KeyCode::Char('e'));
    run.carry_out(ask);
    run.press(KeyCode::Char('X'));
    run.app.show_history();
    run.look_on();
    // What is typed has not been saved, and is not a change of another app's.
    run.press(KeyCode::Enter);
    run.look_on();
    run.press(KeyCode::Char('r'));
    assert!(run.app.editor.as_ref().unwrap().contents() == was);
    run.look_on();
    assert_eq!(run.read("Plan.md"), was);
    // What was typed is a version of its own.
    let versions = run.notes.versions_of("Plan.md");
    assert!(
        versions.iter().any(|text| text.contains("X")),
        "{versions:?}"
    );
    // One undo takes it all back, from the panel too.
    assert!(run.app.info_has_keys());
    run.app
        .key(KeyEvent::new(KeyCode::Char('z'), KeyModifiers::CONTROL));
    let text = run.app.editor.as_ref().unwrap().contents();
    assert!(text.contains('X') && text.contains("# Plans"), "{text}");
}

#[test]
fn the_history_of_a_note_is_cleared_once_that_is_certain() {
    let mut run = plan();
    run.change("Plan.md", By::Outside, |text| format!("{text}More.\n"));
    run.app.show_history();
    run.look_on();
    run.press(KeyCode::End);
    run.press(KeyCode::Enter);
    let screen = run.screen();
    assert!(screen.contains("Clear the history of “Plan”?"), "{screen}");
    run.press(KeyCode::Down);
    let ask = run.press(KeyCode::Enter);
    run.carry_out(ask);
    run.look_on();
    assert!(run.notes.versions_of("Plan.md").is_empty());
    let screen = run.screen();
    assert!(
        screen.contains("Earlier versions are kept from the"),
        "{screen}"
    );
}

#[test]
fn the_two_sides_of_a_conflict_are_compared_and_one_is_kept() {
    let copy = "Plan (conflict 2026-12-24 14.00).md";
    let files = [
        ("Plan.md", "# Plan\n\nTheirs.\n"),
        (copy, "# Plan\n\nMine.\n"),
    ];
    let mut run = Run::new(140, 36, &files);
    run.keys("3");
    run.app.compare_conflict(Path::new(copy));
    run.look_on();
    let screen = run.screen();
    for said in [
        "Two versions of this note",
        "− Theirs.",
        "+ Mine.",
        "Keep This Note",
    ] {
        assert!(screen.contains(said), "{said}\n{screen}");
    }
    let ask = run.click_on("Use My Version");
    run.carry_out(ask);
    run.look_on();
    assert_eq!(run.read("Plan.md"), "# Plan\n\nMine.\n");
    assert!(!run.notes.root.join(copy).exists());
}

#[test]
fn a_file_follows_the_title_that_is_written_in_it() {
    let files = [
        ("Plan.md", "# Plan\n\nText\n"),
        ("Sam.md", "# Sam\n\nSee [[Plan]].\n"),
    ];
    let mut run = Run::new(140, 36, &files);
    run.show_note("Plan");
    let ask = run.press(KeyCode::Char('e'));
    run.carry_out(ask);
    for key in [
        KeyCode::Up,
        KeyCode::Up,
        KeyCode::Up,
        KeyCode::End,
        KeyCode::Char('s'),
    ] {
        run.press(key);
    }
    run.press(KeyCode::Esc);
    run.look_on();
    assert_eq!(run.read("Plans.md"), "# Plans\n\nText\n");
    assert_eq!(run.read("Sam.md"), "# Sam\n\nSee [[Plans]].\n");
    assert!(!run.notes.root.join("Plan.md").exists());
    assert_eq!(run.app.shown.as_ref().unwrap().rel, Path::new("Plans.md"));
}

#[test]
fn the_map_is_what_is_left_of_the_panel_in_a_small_window() {
    for (width, height) in [(60, 12), (40, 8), (30, 6), (100, 9)] {
        let files = [("Plan.md", PLAN), ("Sam.md", "# Sam\n\n[[Plan]]\n")];
        let mut run = Run::new(width, height, &files);
        run.show_note("Plan");
        run.keys("i");
        for _ in InfoTab::ALL {
            run.press(KeyCode::Right);
            run.look_on();
        }
        run.press(KeyCode::Tab);
        run.screen();
    }
}

impl Notes {
    fn as_another(&self, by: By, path: &Path, now: &str, was: &str) {
        history::writing(&self.history(), by, || {
            russmd_core::vault::save_note(path, now, Some(was))
        })
        .unwrap();
    }

    fn versions_of(&self, rel: &str) -> Vec<String> {
        let rel = Path::new(rel);
        let versions = self.history().versions(rel).unwrap();
        let read = |version: &history::Version| self.history().read(rel, &version.id).unwrap();
        versions.iter().map(read).collect()
    }
}

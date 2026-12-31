//! The notes of a folder or with a tag as a board.

use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

use super::*;
use crate::tui::app::{NoteCard, Place, Spot};

const FILES: [(&str, &str); 5] = [
    (
        "Blog/Seasons.md",
        "---\nstatus: published\n---\n# Seasons\n\nBy the weather.\n",
    ),
    (
        "Blog/Tabs.md",
        "---\ntitle: Tabs # the first\nstatus: \"Draft\"\n---\n# Tabs\n\nThirty days.\n",
    ),
    ("Blog/Names.md", "# Names\n\nA list of names. #writing\n"),
    (
        "Blog/Series/Tools.md",
        "---\nstatus: draft\n---\n# Tools\n\nKnives first.\n",
    ),
    ("Work/Plan.md", "# Plan\n\nIt has no status. #writing\n"),
];

impl Run {
    fn note_board() -> Run {
        let mut run = Run::new(140, 36, &FILES);
        run.app.show_place(Place::Folder("Blog".into()));
        run.asks(KeyCode::Char('B'));
        run
    }

    /// Presses a key and does what it asks for, if that is anything.
    fn asks(&mut self, code: KeyCode) {
        if let ask @ Some(_) = self.press(code) {
            self.carry_out(ask);
        }
        self.screen();
    }

    fn note_lanes(&self) -> Vec<(String, Vec<String>)> {
        let lanes = self.app.note_lanes();
        let titles = |cards: &[NoteCard]| {
            let mut titles: Vec<String> = cards.iter().map(|card| card.title.clone()).collect();
            titles.sort();
            titles
        };
        let lanes = lanes.iter();
        lanes
            .map(|lane| (lane.name.clone(), titles(&lane.cards)))
            .collect()
    }

    fn point_at(&mut self, kind: MouseEventKind, on: &Spot) {
        let screen = self.screen();
        let mut spots = self.app.spots.iter();
        let found = spots.find(|(_, spot)| spot == on);
        let (area, _) = found.unwrap_or_else(|| panic!("{on:?}\n{screen}"));
        let ask = self.app.mouse(MouseEvent {
            kind,
            column: area.x + 5,
            row: area.y,
            modifiers: KeyModifiers::NONE,
        });
        if ask.is_some() {
            self.carry_out(ask);
        }
    }

    fn drags(&mut self, from: &Spot, to: &Spot) {
        self.point_at(MouseEventKind::Down(MouseButton::Left), from);
        self.point_at(MouseEventKind::Drag(MouseButton::Left), to);
        self.point_at(MouseEventKind::Up(MouseButton::Left), to);
    }

    /// Puts the keys on the card with this title.
    fn go_to_card(&mut self, title: &str) {
        for _ in 0..4 {
            self.press(KeyCode::Left);
        }
        // Past the first column is the sidebar.
        self.press(KeyCode::Tab);
        self.press(KeyCode::Char('g'));
        for _ in 0..8 {
            if self.app.note_shown_at_keys().as_deref() == Some(title) {
                return;
            }
            self.press(KeyCode::Tab);
        }
        panic!("no card for {title}\n{}", self.screen());
    }
}

fn lanes(of: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
    let titles = |titles: &[&str]| titles.iter().map(|title| (*title).to_owned()).collect();
    of.iter()
        .map(|(name, notes)| ((*name).to_owned(), titles(notes)))
        .collect()
}

#[test]
fn a_folder_is_a_board_of_what_its_notes_say() {
    let mut run = Run::note_board();
    let screen = run.screen();
    assert!(run.app.is_on_note_board(), "{screen}");
    assert_eq!(
        run.note_lanes(),
        lanes(&[
            ("No status", &["Names"]),
            ("draft", &["Tabs", "Tools"]),
            ("published", &["Seasons"]),
        ])
    );
    // A note says how it begins, and where it is if that is not the board's own folder.
    for said in ["4 notes", "Thirty days.", "Blog/Series", "New Column"] {
        assert!(screen.contains(said), "{said}\n{screen}");
    }
    // It is remembered, and a search is a list.
    run.app.show_place(Place::Folder("Work".into()));
    assert!(!run.app.is_on_note_board());
    run.app.show_place(Place::Folder("Blog".into()));
    assert!(run.app.is_on_note_board());
    run.press(KeyCode::Char('/'));
    assert!(!run.app.is_on_note_board());
    run.press(KeyCode::Esc);
    assert!(run.app.is_on_note_board());
    // The list again, with a note of it chosen.
    run.asks(KeyCode::Char('B'));
    assert!(!run.app.is_on_note_board() && run.app.shown.is_some());
}

#[test]
fn a_note_that_goes_to_another_column_has_that_field_changed_and_no_more() {
    let mut run = Run::note_board();
    run.go_to_card("Tabs");
    run.asks(KeyCode::Char('>'));
    let with = |status: &str| FILES[1].1.replace("Draft", status);
    assert_eq!(run.read("Blog/Tabs.md"), with("published"));
    // The keys go with it, so that it can go further.
    assert_eq!(run.app.note_shown_at_keys().as_deref(), Some("Tabs"));
    run.asks(KeyCode::Char('<'));
    assert_eq!(run.read("Blog/Tabs.md"), with("draft"));
    run.asks(KeyCode::Char('<'));
    let bare = "---\ntitle: Tabs # the first\n---\n# Tabs\n\nThirty days.\n";
    assert_eq!(run.read("Blog/Tabs.md"), bare);

    // One with no front matter is given some, and that goes again with Undo.
    run.go_to_card("Names");
    run.asks(KeyCode::Char('>'));
    let given = format!("---\nstatus: draft\n---\n{}", FILES[2].1);
    assert_eq!(run.read("Blog/Names.md"), given);
    let undo = |run: &mut Run| {
        run.screen();
        let key = KeyEvent::new(KeyCode::Char('z'), KeyModifiers::CONTROL);
        let ask = run.app.key(key);
        run.carry_out(ask);
    };
    undo(&mut run);
    assert_eq!(run.read("Blog/Names.md"), FILES[2].1);
    // Every step before it can be taken back too.
    for _ in 0..3 {
        undo(&mut run);
    }
    assert_eq!(run.read("Blog/Tabs.md"), FILES[1].1);
    assert_eq!(run.note_lanes()[1].1, ["Tabs", "Tools"]);
}

#[test]
fn several_go_together_and_come_back_together() {
    let mut run = Run::note_board();
    run.go_to_card("Names");
    run.press(KeyCode::Char('x'));
    run.go_to_card("Seasons");
    run.press(KeyCode::Char('x'));
    let screen = run.screen();
    assert!(run.app.is_on_note_board(), "{screen}");
    assert!(screen.contains("2 notes selected"), "{screen}");
    // One of them is dragged, and the other goes with it.
    run.drags(&Spot::Card(0, 0), &Spot::Lane(1));
    assert_eq!(
        run.note_lanes(),
        lanes(&[
            ("No status", &[]),
            ("draft", &["Names", "Seasons", "Tabs", "Tools"]),
            // Its last note has left it, and it is still there.
            ("published", &[]),
        ])
    );
    let key = KeyEvent::new(KeyCode::Char('z'), KeyModifiers::CONTROL);
    let ask = run.app.key(key);
    run.carry_out(ask);
    for at in [0, 2] {
        assert_eq!(run.read(FILES[at].0), FILES[at].1);
    }
}

#[test]
fn a_note_is_read_from_its_card_and_esc_goes_back_to_it() {
    let mut run = Run::note_board();
    run.go_to_card("Seasons");
    run.press(KeyCode::Enter);
    let shown = |run: &Run| run.app.shown.as_ref().map(|shown| shown.rel.clone());
    assert_eq!(shown(&run), Some("Blog/Seasons.md".into()));
    // Its row is the one that is chosen in the list beside it.
    assert!(run.screen().contains("By the weather."));
    run.press(KeyCode::Esc);
    assert!(run.app.note_board_has_keys());
    assert_eq!(run.app.note_shown_at_keys().as_deref(), Some("Seasons"));
    // What is done to a note is done to that of the card.
    run.press(KeyCode::Char('e'));
    assert_eq!(shown(&run), Some("Blog/Seasons.md".into()));
}

#[test]
fn a_column_is_made_moved_and_taken_away() {
    let mut run = Run::note_board();
    run.press(KeyCode::Char('+'));
    for letter in "Waiting  for Sam".chars() {
        run.press(KeyCode::Char(letter));
    }
    run.asks(KeyCode::Enter);
    let names = |run: &Run| -> Vec<String> {
        let lanes = run.note_lanes().into_iter();
        lanes.map(|(name, _)| name).collect()
    };
    assert_eq!(
        names(&run),
        ["No status", "draft", "published", "Waiting for Sam"]
    );
    // The keys are at its name, where the arrows move it. The first stays the first.
    run.asks(KeyCode::Char('<'));
    run.asks(KeyCode::Char('<'));
    assert_eq!(run.press(KeyCode::Char('<')), None);
    assert_eq!(
        names(&run),
        ["No status", "Waiting for Sam", "draft", "published"]
    );
    // By its name with the mouse, and one that its last note has left stays.
    run.drags(&Spot::LaneName(3), &Spot::Lane(1));
    let order = ["No status", "published", "Waiting for Sam", "draft"];
    assert_eq!(names(&run), order);
    run.go_to_card("Seasons");
    run.asks(KeyCode::Char('<'));
    assert_eq!(names(&run), order);
    // One with notes in it is not taken away.
    run.press(KeyCode::Right);
    run.press(KeyCode::Right);
    run.press(KeyCode::Right);
    run.press(KeyCode::Up);
    assert_eq!(run.press(KeyCode::Backspace), None);
    run.press(KeyCode::Left);
    run.asks(KeyCode::Backspace);
    assert_eq!(names(&run), ["No status", "published", "draft"]);
    // It is in the app's own file, and there when this is opened again.
    let kept = run.notes.folders();
    let place = russmd_core::note_board::Place::Folder("Blog".into());
    let board = kept.board(&run.notes.root, &place).unwrap();
    assert!(board.shown);
    assert_eq!(board.columns, ["published", "draft"]);
}

#[test]
fn a_note_whose_front_matter_cannot_be_changed_exactly_stays_and_it_is_said() {
    let odd = "---\nstatus: [draft, late]\n---\n# Odd\n";
    let mut run = Run::new(140, 36, &[("Blog/Odd.md", odd), FILES[0]]);
    run.app.show_place(Place::Folder("Blog".into()));
    run.asks(KeyCode::Char('B'));
    run.go_to_card("Odd");
    run.asks(KeyCode::Char('>'));
    let screen = run.screen();
    assert_eq!(run.read("Blog/Odd.md"), odd);
    assert!(screen.contains("front matter"), "{screen}");
    assert_eq!(run.app.note_shown_at_keys().as_deref(), Some("Odd"));
    assert_eq!(run.note_lanes()[1].1, ["Odd"]);
}

#[test]
fn the_notes_with_a_tag_are_a_board_and_the_menu_has_the_columns() {
    let mut run = Run::new(140, 36, &FILES);
    run.app.show_place(Place::Tag("writing".into()));
    run.asks(KeyCode::Char('B'));
    assert_eq!(
        run.note_lanes(),
        lanes(&[("No status", &["Names", "Plan"])])
    );
    run.press(KeyCode::Char('+'));
    for letter in "Idea".chars() {
        run.press(KeyCode::Char(letter));
    }
    run.asks(KeyCode::Enter);
    run.go_to_card("Plan");
    run.press(KeyCode::Char('.'));
    let screen = run.screen();
    assert!(screen.contains("Status"), "{screen}");
    for letter in "status".chars() {
        run.press(KeyCode::Char(letter));
    }
    run.press(KeyCode::Enter);
    let screen = run.screen();
    assert!(screen.contains("Idea"), "{screen}");
    run.press(KeyCode::Down);
    run.asks(KeyCode::Enter);
    assert!(
        run.read("Work/Plan.md")
            .starts_with("---\nstatus: Idea\n---\n# Plan")
    );

    // The board goes with the tag's name.
    let retag = russmd_core::retag::Retag::rename("writing", "words").unwrap();
    for (rel, text) in [
        ("Work/Plan.md", run.read("Work/Plan.md")),
        (FILES[2].0, FILES[2].1.into()),
    ] {
        fs::write(run.notes.root.join(rel), text.replace("#writing", "#words")).unwrap();
    }
    run.scan();
    let kept = run.notes.board_follows(&retag, &run.index()).unwrap();
    let place = russmd_core::note_board::Place::Tag("words".into());
    assert_eq!(
        kept.board(&run.notes.root, &place).unwrap().columns,
        ["Idea"]
    );
}

#[test]
fn nowhere_else_is_a_board() {
    let mut run = Run::new(140, 36, &FILES);
    run.app.show_place(Place::All);
    assert_eq!(run.press(KeyCode::Char('B')), None);
    assert!(!run.app.is_on_note_board());
    assert!(run.screen().contains("folder or a tag"));
}

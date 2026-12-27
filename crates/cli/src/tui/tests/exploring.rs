//! The Explore page: the map of the notes, and what is beside it.

use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use russmd_core::exploring::View;
use russmd_core::layout::InfoTab;

use super::*;
use crate::tui::app::{Beside, Do, Spot};

/// Four notes round a plan, two that only link to each other, and one by itself.
fn notes() -> Run {
    sized(150, 40)
}

fn sized(width: u16, height: u16) -> Run {
    let mut run = Run::new(
        width,
        height,
        &[
            (
                "Daily/2026-12-24.md",
                "# Thursday\n\nAll of it is in [[Plan]].\n",
            ),
            (
                "Work/Plan.md",
                "# Plan\n\nWhat is to be done.\n\nWith [[Dana]].\n",
            ),
            ("Work/Dana.md", "# Dana\n\nRuns the [[Plan]].\n"),
            ("Work/Budget.md", "# Budget\n\nWhat the [[Plan]] costs.\n"),
            ("Home/Shed.md", "# Shed\n\nBefore the [[Plan]], paint it.\n"),
            ("Home/Paint.md", "# Paint\n\nFor the [[Shed]].\n"),
            ("Reading/One.md", "# One\n\nThen [[Two]].\n"),
            ("Reading/Two.md", "# Two\n\nAfter [[One]].\n"),
            ("Alone.md", "# Alone\n\nNothing goes here.\n"),
        ],
    );
    run.keys("5");
    run.chart();
    run
}

impl Run {
    /// Makes the map that is asked for, as its thread does.
    fn chart(&mut self) {
        self.screen();
        while let Some(ask) = self.app.due(Instant::now()) {
            let Ask::MakeMap(of) = ask else { continue };
            let found = self.app.found.as_ref().unwrap();
            let before = self.app.explore.on.map.clone();
            let map = self
                .notes
                .map(&found.library, &found.index, &before, |_| true);
            let map = Box::new(map);
            self.app.told(Told::Mapped {
                of,
                map,
                first: true,
            });
        }
        self.screen();
    }

    fn chosen(&self) -> Option<&str> {
        self.app.explore.on.chosen.as_ref()?.to_str()
    }

    fn hot(&self) -> Option<&str> {
        let on = &self.app.explore.on;
        on.map.stars[on.hot?].rel.to_str()
    }

    fn star(&self, rel: &str) -> usize {
        self.app.explore.on.map.find(Path::new(rel)).unwrap()
    }

    fn click_star(&mut self, rel: &str) -> Option<Ask> {
        let place = self.place_of(&Spot::Star(self.star(rel)));
        self.press_there(place, MouseButton::Left)
    }

    fn press_there(&mut self, (x, y): (u16, u16), button: MouseButton) -> Option<Ask> {
        self.pointer(MouseEventKind::Down(button), x, y);
        self.pointer(MouseEventKind::Up(button), x, y)
    }

    pub(super) fn pointer(&mut self, kind: MouseEventKind, column: u16, row: u16) -> Option<Ask> {
        let modifiers = KeyModifiers::NONE;
        let done = self.app.mouse(MouseEvent {
            kind,
            column,
            row,
            modifiers,
        });
        self.screen();
        done
    }

    pub(super) fn place_of(&mut self, spot: &Spot) -> (u16, u16) {
        self.screen();
        let mut spots = self.app.spots.iter();
        let found = spots.find(|(_, drawn)| drawn == spot);
        let (area, _) = found.unwrap_or_else(|| panic!("{spot:?} is not on the page"));
        (area.x, area.y)
    }

    /// The titles of the notes that are beside the map.
    fn beside_map(&self) -> Vec<String> {
        let stars = &self.app.explore.on.map.stars;
        let lines = self.app.connections().into_iter();
        lines
            .filter_map(|line| match line {
                Beside::Note { at, .. } => Some(stars[at].title.clone()),
                _ => None,
            })
            .collect()
    }
}

#[test]
fn every_folder_is_named_under_the_map_on_as_many_lines_as_it_takes() {
    let names = [
        "Gardening",
        "Household",
        "Interviews",
        "Projects",
        "Reading",
        "Suppliers",
        "Travelling",
    ];
    let files: Vec<(String, String)> = names
        .iter()
        .map(|name| {
            (
                format!("{name}/About {name}.md"),
                format!("# About {name}\n\nSee [[About Reading]].\n"),
            )
        })
        .collect();
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(rel, text)| (rel.as_str(), text.as_str()))
        .collect();
    let mut run = Run::new(120, 32, &files);
    run.keys("5");
    run.chart();
    let screen = run.screen();
    let rows: Vec<usize> = names
        .iter()
        .map(|name| {
            screen
                .lines()
                .position(|line| line.contains(&format!("● {name}")))
                .unwrap_or_else(|| panic!("{name}: {screen}"))
        })
        .collect();
    assert!(rows.last() > rows.first(), "{screen}");
    // One on the second line is pressed as the others are.
    let line = screen.lines().nth(rows[6]).unwrap();
    let column = line[..line.find("● Travelling").unwrap()].chars().count();
    run.press_at((
        u16::try_from(column + 3).unwrap(),
        u16::try_from(rows[6]).unwrap(),
    ));
    assert_eq!(
        run.app.explore.on.only.as_deref(),
        Some(Path::new("Travelling"))
    );
}

#[test]
fn explore_is_in_the_sidebar_and_has_the_page_to_itself() {
    let mut run = notes();
    let screen = run.screen();
    assert!(screen.contains("∴ Explore"), "{screen}");
    assert!(screen.contains("9 notes, 8 links"), "{screen}");
    // The names of the most linked are on the map, and so are the folders under it.
    assert!(
        screen.contains("Plan") && screen.contains("● Work"),
        "{screen}"
    );
    assert!(screen.contains("Connections"), "{screen}");
    assert!(screen.contains("Most connected"), "{screen}");
    assert_eq!(run.beside_map()[0], "Plan");
    assert!(screen.contains("4 incoming · 1 outgoing"), "{screen}");
    assert!(screen.contains("▸ 1 note without links"), "{screen}");
    // It is drawn in dots over the wash of the folders' colours.
    let is_dots = |letter: char| ('\u{2801}'..='\u{28ff}').contains(&letter);
    assert!(screen.chars().filter(|letter| is_dots(*letter)).count() > 100);
    assert_eq!(run.app.column, Column::Note);
}

#[test]
fn the_arrows_go_from_note_to_note_and_enter_chooses_and_then_opens() {
    let mut run = notes();
    assert_eq!(run.press(KeyCode::Right), None);
    let first = run.hot().unwrap().to_owned();
    assert_eq!(run.press(KeyCode::Enter), None);
    assert_eq!(run.chosen(), Some(first.as_str()));
    let screen = run.screen();
    assert!(screen.contains("Clear Selection"), "{screen}");
    assert!(screen.contains("Open Note"), "{screen}");
    // `↩` again reads it, over the map, and `esc` goes back to that.
    assert_eq!(run.press(KeyCode::Enter), None);
    assert_eq!(run.app.shown.as_ref().unwrap().rel, Path::new(&first));
    assert!(!run.app.is_exploring());
    assert_eq!(run.press(KeyCode::Esc), None);
    assert!(run.app.is_exploring());
    assert_eq!(run.chosen(), Some(first.as_str()));
    // From there out to every note.
    assert_eq!(run.press(KeyCode::Esc), None);
    assert_eq!(run.chosen(), None);
    let screen = run.screen();
    assert!(screen.contains("Back to the Note"), "{screen}");
    assert_eq!(run.press(KeyCode::Backspace), None);
    assert_eq!(run.chosen(), Some(first.as_str()));
}

#[test]
fn what_a_note_is_linked_to_is_beside_the_map_and_is_followed_from_there() {
    let mut run = notes();
    run.click_star("Work/Plan.md");
    assert_eq!(run.chosen(), Some("Work/Plan.md"));
    let screen = run.screen();
    assert!(screen.contains("Links here 4"), "{screen}");
    assert!(screen.contains("Links to 1"), "{screen}");
    // Each with the line that the link is in.
    assert!(screen.contains("What the Plan costs."), "{screen}");
    run.press(KeyCode::Tab);
    assert_eq!(run.app.explore_keys(), Some(true));
    assert_eq!(run.app.connection_at(), Some(Beside::Open));
    run.press(KeyCode::Down);
    let to = run.beside_map()[0].clone();
    assert_eq!(run.press(KeyCode::Enter), None);
    let chosen = run.app.explore.on.middle().unwrap();
    assert_eq!(run.app.explore.on.map.stars[chosen].title, to);
    // The way here is over the map, and a click on it goes back.
    let screen = run.screen();
    assert!(screen.contains(&format!("Plan › {to}")), "{screen}");
    assert_eq!(run.press(KeyCode::Backspace), None);
    assert_eq!(run.chosen(), Some("Work/Plan.md"));
    // `esc` goes to the map first, and lets go of the note after that.
    run.press(KeyCode::Esc);
    assert_eq!(run.app.explore_keys(), Some(false));
    assert_eq!(run.chosen(), Some("Work/Plan.md"));
}

#[test]
fn notes_without_links_are_listed_when_they_are_asked_for() {
    let mut run = notes();
    run.press(KeyCode::Tab);
    run.press(KeyCode::End);
    assert!(matches!(
        run.app.connection_at(),
        Some(Beside::Without { count: 1, .. })
    ));
    assert!(!run.beside_map().contains(&"Alone".to_owned()));
    run.press(KeyCode::Enter);
    assert!(run.beside_map().contains(&"Alone".to_owned()));
    // It has no place on the map, and is chosen all the same.
    run.press(KeyCode::End);
    run.press(KeyCode::Enter);
    assert_eq!(run.chosen(), Some("Alone.md"));
    let screen = run.screen();
    assert!(screen.contains("No links yet"), "{screen}");
}

#[test]
fn the_map_comes_closer_and_goes_back_to_the_whole() {
    let mut run = notes();
    run.keys("=");
    assert!(run.app.explore.on.wanted.zoom > 1.);
    run.keys("-");
    assert_eq!(run.app.explore.on.wanted.zoom, 1.);
    run.keys("==");
    run.keys("0");
    assert_eq!(run.app.explore.on.wanted, View::WHOLE);
    // The wheel is about the pointer, and the map is dragged when it is close.
    let (x, y) = run.place_of(&Spot::Chart);
    for _ in 0..4 {
        run.pointer(MouseEventKind::ScrollUp, x + 20, y + 10);
    }
    let close = run.app.explore.on.wanted;
    assert!(close.zoom > 1.5);
    run.pointer(MouseEventKind::Down(MouseButton::Left), x + 20, y + 10);
    run.pointer(MouseEventKind::Drag(MouseButton::Left), x + 24, y + 11);
    run.pointer(MouseEventKind::Up(MouseButton::Left), x + 24, y + 11);
    let moved = run.app.explore.on.wanted;
    assert!(moved.x > close.x || moved.y > close.y, "{moved:?}");
    // Letting go of it there chooses nothing.
    assert_eq!(run.chosen(), None);
    // `esc` goes out to the whole of it.
    run.press(KeyCode::Esc);
    assert_eq!(run.app.explore.on.wanted, View::WHOLE);
}

#[test]
fn one_folder_can_be_picked_out() {
    let mut run = notes();
    run.keys("f");
    let screen = run.screen();
    assert!(screen.contains("✓ Every folder"), "{screen}");
    run.pick_named("  Work");
    let only = run.app.explore.on.only.clone();
    assert_eq!(only.as_deref(), Some(Path::new("Work")));
    let screen = run.screen();
    assert!(screen.contains("3 notes in Work"), "{screen}");
    // The names at the foot do the same.
    let folder = Do::MapFolder(Some("Home".into()));
    let place = run.place_of(&Spot::Do(folder));
    run.press_there(place, MouseButton::Left);
    let only = run.app.explore.on.only.clone();
    assert_eq!(only.as_deref(), Some(Path::new("Home")));
    run.press(KeyCode::Esc);
    assert_eq!(run.app.explore.on.only, None);
}

#[test]
fn a_note_is_opened_by_a_second_click_and_has_its_menu() {
    let mut run = notes();
    run.click_star("Work/Plan.md");
    let place = run.place_of(&Spot::Star(run.star("Work/Dana.md")));
    run.press_there(place, MouseButton::Right);
    let screen = run.screen();
    assert!(screen.contains("Explore Links"), "{screen}");
    run.pick_named("Explore Links");
    assert_eq!(run.chosen(), Some("Work/Dana.md"));
    // What the keys do to a note is done to that one.
    run.keys(".");
    let menu = run.screen();
    assert!(menu.contains("╭ Dana"), "{menu}");
    run.press(KeyCode::Esc);
    run.click_star("Work/Dana.md");
    assert_eq!(
        run.app.shown.as_ref().unwrap().rel,
        Path::new("Work/Dana.md")
    );
}

#[test]
fn it_begins_with_the_note_that_was_read() {
    let mut run = notes();
    run.keys("3");
    run.choose("Shed");
    run.keys("5");
    assert_eq!(run.chosen(), Some("Home/Shed.md"));
    // Picked out on the whole of the map, and not gone nearer to.
    assert!(!run.app.explore.on.focused);
    // From its menu the page is about it.
    run.keys("3");
    run.choose("Budget");
    run.keys(".");
    run.pick_named("Explore Links");
    run.screen();
    assert_eq!(run.chosen(), Some("Work/Budget.md"));
    assert!(run.app.explore.on.focused);
    // The button in Note info does the same.
    run.keys("3");
    run.choose("Dana");
    run.press(KeyCode::Enter);
    run.keys("i");
    for _ in 0..4 {
        if run.app.info.as_ref().unwrap().tab == InfoTab::Links {
            break;
        }
        run.press(KeyCode::Right);
    }
    let place = run.place_of(&Spot::Do(Do::ExploreNote));
    run.press_there(place, MouseButton::Left);
    assert_eq!(run.chosen(), Some("Work/Dana.md"));
    assert!(run.app.is_exploring());
}

#[test]
fn the_map_is_made_again_when_the_notes_are_read_again() {
    let mut run = notes();
    run.click_star("Work/Plan.md");
    let was = run.app.explore.on.seen[run.star("Work/Plan.md")];
    fs::write(
        run.notes.root.join("Alone.md"),
        "# Alone\n\nNot now: [[Plan]].\n",
    )
    .unwrap();
    run.scan();
    run.chart();
    let screen = run.screen();
    assert!(screen.contains("Links here 5"), "{screen}");
    // The note is chosen still, and those that were there are about where they were.
    assert_eq!(run.chosen(), Some("Work/Plan.md"));
    let now = run.app.explore.on.seen[run.star("Work/Plan.md")];
    assert!((was.x - now.x).abs() < 400., "{was:?} {now:?}");
    // An answer that is about notes from before says nothing.
    let old = run.app.explore.on.map.clone();
    let map = Box::default();
    run.app.told(Told::Mapped {
        of: 0,
        map,
        first: true,
    });
    assert_eq!(run.app.explore.on.map, old);
}

#[test]
fn a_renamed_note_stays_chosen() {
    let mut run = notes();
    run.click_star("Work/Plan.md");
    run.keys("r ahead");
    run.does(KeyCode::Enter);
    assert_eq!(run.chosen(), Some("Work/Plan ahead.md"));
    run.scan();
    run.chart();
    assert_eq!(run.chosen(), Some("Work/Plan ahead.md"));
    let screen = run.screen();
    assert!(screen.contains("Links here 4"), "{screen}");
}

#[test]
fn with_no_links_it_says_how_to_make_one() {
    let mut run = Run::new(150, 40, &[("One.md", "# One\n"), ("Two.md", "# Two\n")]);
    run.keys("5");
    let screen = run.screen();
    assert!(screen.contains("Reading your notes"), "{screen}");
    run.chart();
    let screen = run.screen();
    assert!(screen.contains("No connections yet"), "{screen}");
    assert!(
        screen.contains("Link two notes with [[a note title]]"),
        "{screen}"
    );
    // They are listed beside it, where one can be chosen.
    let mut listed = run.beside_map();
    listed.sort();
    assert_eq!(listed, ["One", "Two"]);

    let mut run = Run::new(150, 40, &[]);
    run.keys("5");
    run.chart();
    let screen = run.screen();
    assert!(
        screen.contains("There are no notes to explore yet"),
        "{screen}"
    );
}

#[test]
fn in_a_narrow_window_the_map_and_what_is_beside_it_take_turns() {
    let mut run = sized(70, 30);
    let screen = run.screen();
    assert!(!screen.contains("Most connected"), "{screen}");
    run.press(KeyCode::Tab);
    let screen = run.screen();
    assert!(screen.contains("Most connected"), "{screen}");
    run.press(KeyCode::Esc);
    let screen = run.screen();
    assert!(!screen.contains("Most connected"), "{screen}");
    // Nothing is drawn past the edge of a page that is hardly there.
    for (width, height) in [(24, 6), (30, 8), (84, 7), (110, 12), (200, 60)] {
        sized(width, height).screen();
    }
}

#[test]
fn it_can_be_read_without_colours_of_its_own() {
    let mut run = notes();
    for look in [Look::terminal(), Look::plain()] {
        run.app.restyle(look);
        run.click_star("Work/Plan.md");
        let screen = run.screen();
        assert!(screen.contains("Plan") && screen.contains("◉"), "{screen}");
        run.press(KeyCode::Esc);
    }
}

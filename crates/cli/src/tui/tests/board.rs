//! The todos as a board, and which of them the Todo page shows.

use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use russmd_core::board::Column as Status;
use russmd_core::settings::TodoView;

use super::*;
use crate::tui::app::Spot;

const JOBS: &str = "---\ntags: [money]\n---\n# Jobs\n\n- [ ] Pay the rent due:2026-12-24 status:doing\n- [ ] Water the plants due:2026-12-21 every:week\n- [x] Book the train\n- [ ] Sort the loft\n";
const HOUSE: &str =
    "# House\n\n- [ ] Call the plumber status:waiting\n- [ ] Paint the door #money\n";

impl Run {
    fn board() -> Run {
        let files = [("Work/Jobs.md", JOBS), ("Home/House.md", HOUSE)];
        let mut run = Run::new(140, 36, &files);
        let ask = run.app.show_as_board();
        run.carry_out(ask);
        run.screen();
        run
    }

    /// Each column with the cards in it.
    fn lanes(&mut self) -> Vec<(String, Vec<String>)> {
        let lanes = self.app.board_page();
        let cards = |lane: &crate::tui::app::Lane| {
            let cards = lane.cards.iter();
            cards.map(|card| card.item.shown.clone()).collect()
        };
        lanes
            .iter()
            .map(|lane| (lane.name.clone(), cards(lane)))
            .collect()
    }

    fn at_card(&mut self) -> String {
        self.screen();
        self.app.todo_at_keys().unwrap_or_default()
    }

    fn aim_at(&mut self, kind: MouseEventKind, on: &Spot) -> Option<Ask> {
        let screen = self.screen();
        let mut spots = self.app.spots.iter();
        let found = spots.find(|(_, spot)| spot == on);
        let (area, _) = found.unwrap_or_else(|| panic!("{on:?}\n{screen}"));
        // The box is a spot of its own.
        let past = if matches!(on, Spot::CardBox(..)) {
            0
        } else {
            5
        };
        self.app.mouse(MouseEvent {
            kind,
            column: area.x + past,
            row: area.y,
            modifiers: KeyModifiers::NONE,
        })
    }
}

#[test]
fn the_todos_are_a_board_with_a_column_for_each_status() {
    let mut run = Run::board();
    let named = |name: &str, cards: &[&str]| {
        let cards = cards.iter().map(|card| (*card).to_owned()).collect();
        (name.to_owned(), cards)
    };
    let lanes = run.lanes();
    assert_eq!(
        lanes,
        [
            // Those with a day come first.
            named(
                "To do",
                &["Water the plants", "Paint the door #money", "Sort the loft"]
            ),
            named("Doing", &["Pay the rent"]),
            named("Done", &[]),
            // Its status has no column of the user's.
            named("Waiting", &["Call the plumber"]),
        ]
    );
    let screen = run.screen();
    assert!(screen.contains("5 to do, in 2 notes"), "{screen}");
    assert!(screen.contains("List  Calendar  Board"), "{screen}");
    assert!(screen.contains("All todos ▾"), "{screen}");
    assert!(screen.contains("Completed todos are not"), "{screen}");
    // Shown, the completed ones are in Done.
    run.keys("c");
    assert_eq!(run.lanes()[2].1, ["Book the train"]);
    // `D` goes through the ways there are to show them.
    for view in [TodoView::List, TodoView::Calendar, TodoView::Board] {
        let ask = run.press(KeyCode::Char('D'));
        run.carry_out(ask);
        assert_eq!(run.app.todo_view(), Some(view));
        run.screen();
    }
}

#[test]
fn a_todo_is_put_in_another_column_by_its_keys() {
    let mut run = Run::board();
    run.keys("j");
    assert_eq!(run.at_card(), "Paint the door #money");
    let ask = run.press(KeyCode::Char('>'));
    // It is shown there at once, and the keys go with it.
    assert_eq!(run.lanes()[1].1, ["Pay the rent", "Paint the door #money"]);
    run.carry_out(ask);
    assert_eq!(run.at_card(), "Paint the door #money");
    let house = run.read("Home/House.md");
    assert!(
        house.contains("- [ ] Paint the door #money status:doing\n"),
        "{house}"
    );
    // Done ticks it, and it is seen there until the page is left.
    let ask = run.press(KeyCode::Char('>'));
    run.carry_out(ask);
    assert_eq!(run.lanes()[2].1, ["Paint the door #money"]);
    assert!(run.read("Home/House.md").contains("- [x] Paint the door"));
    // And back to the first of them it is as it was.
    for _ in 0..2 {
        let ask = run.press(KeyCode::Char('<'));
        run.carry_out(ask);
    }
    assert_eq!(run.read("Home/House.md"), HOUSE);
    // There is no column before the first.
    assert_eq!(run.press(KeyCode::Char('<')), None);
    assert_eq!(run.read("Home/House.md"), HOUSE);
}

#[test]
fn a_todo_that_is_ticked_stays_where_it_is_until_the_page_is_left() {
    let mut run = Run::board();
    assert_eq!(run.at_card(), "Water the plants");
    let ask = run.press(KeyCode::Char(' '));
    run.carry_out(ask);
    // The next of it is there too, a week on.
    let to_do = &run.lanes()[0].1;
    let water = to_do.iter().filter(|card| *card == "Water the plants");
    assert_eq!(water.count(), 2);
    assert!(run.screen().contains("☑ Water the plants"));
    let jobs = run.read("Work/Jobs.md");
    assert!(
        jobs.contains(
            "- [ ] Water the plants due:2026-12-28 every:week\n- [x] Water the plants due:2026-12-21 every:week\n"
        ),
        "{jobs}"
    );
    run.app.show_place(Place::All);
    run.app.show_place(Place::Todo);
    let to_do = &run.lanes()[0].1;
    let water = to_do.iter().filter(|card| *card == "Water the plants");
    assert_eq!(water.count(), 1);
}

#[test]
fn a_card_is_dragged_and_its_menu_has_the_columns() {
    let mut run = Run::board();
    let left = MouseButton::Left;
    let loft = Spot::Card(0, 2);
    assert_eq!(run.aim_at(MouseEventKind::Down(left), &loft), None);
    assert_eq!(run.at_card(), "Sort the loft");
    let over = Spot::Lane(1);
    assert_eq!(run.aim_at(MouseEventKind::Drag(left), &over), None);
    assert_eq!(run.app.lanes.along.over, Some(1));
    // The card goes with the pointer, and its old place is still there.
    let screen = run.screen();
    assert_eq!(screen.matches("Sort the loft").count(), 2, "{screen}");
    let ask = run.aim_at(MouseEventKind::Up(left), &over);
    assert_eq!(run.screen().matches("Sort the loft").count(), 1);
    assert!(
        matches!(&ask, Some(Ask::Move { to: Status::Status(name), .. }) if name == "doing"),
        "{ask:?}"
    );
    run.carry_out(ask);
    assert!(
        run.read("Work/Jobs.md")
            .contains("Sort the loft status:doing")
    );

    // A click on its box ticks it, and one more on the card opens its note.
    let ask = run.aim_at(MouseEventKind::Down(left), &Spot::CardBox(1, 0));
    assert!(matches!(ask, Some(Ask::Tick { done: true, .. })), "{ask:?}");
    run.carry_out(ask);
    run.keys(".");
    let menu = run.offered();
    assert!(menu.iter().any(|offer| offer == "Status"), "{menu:?}");
    run.press(KeyCode::Esc);
    let ask = run.app.put_in(Status::ToDo);
    run.carry_out(ask);
    assert!(
        run.read("Work/Jobs.md")
            .contains("- [ ] Pay the rent due:2026-12-24\n")
    );
    let on = Spot::Card(0, 0);
    run.aim_at(MouseEventKind::Down(left), &on);
    run.aim_at(MouseEventKind::Up(left), &on);
    // The one the keys are at can be dragged too, so its note waits until the button is up.
    run.aim_at(MouseEventKind::Down(left), &on);
    assert!(run.app.shown.is_none());
    run.aim_at(MouseEventKind::Drag(left), &over);
    let ask = run.aim_at(MouseEventKind::Up(left), &over);
    assert!(matches!(ask, Some(Ask::Move { .. })), "{ask:?}");
    assert!(run.app.shown.is_none());
    run.carry_out(ask);
    // The keys went with it, so the first click only brings them back.
    for opened in [false, true] {
        run.aim_at(MouseEventKind::Down(left), &on);
        run.aim_at(MouseEventKind::Up(left), &on);
        assert_eq!(run.app.shown.is_some(), opened);
    }
    // `esc` comes back to it.
    run.press(KeyCode::Esc);
    assert!(run.app.lanes_have_keys());
    assert_eq!(run.at_card(), "Pay the rent");
}

#[test]
fn only_the_todos_of_a_folder_or_a_tag_are_shown() {
    let mut run = Run::board();
    run.keys("f");
    assert_eq!(
        run.offered(),
        ["✓ All Todos", "  Home", "  Work", "  #money"],
        "{}",
        run.screen()
    );
    run.press(KeyCode::Down);
    let ask = run.press(KeyCode::Enter);
    run.carry_out(ask);
    let screen = run.screen();
    assert!(screen.contains("Home ▾"), "{screen}");
    assert!(screen.contains("2 to do, in 1 note"), "{screen}");
    assert!(!screen.contains("Sort the loft"), "{screen}");
    // The list and the calendar have the same ones, and the sidebar still counts them all.
    let ask = run.press(KeyCode::Char('D'));
    run.carry_out(ask);
    let screen = run.screen();
    assert!(screen.contains("Todo  Home ▾"), "{screen}");
    assert!(
        screen.contains("Call the plumber") && screen.contains("Waiting"),
        "{screen}"
    );
    assert!(!screen.contains("Sort the loft"), "{screen}");
    assert_eq!(run.app.open_todos().0, 5);
    // One that is added goes to today's note, which is not in there.
    run.keys("tRing home");
    let ask = run.press(KeyCode::Enter);
    run.carry_out(ask);
    let screen = run.screen();
    assert!(
        screen.contains("Only the todos in Home are listed"),
        "{screen}"
    );
    // A tag in the front matter is for all of a note's todos, and one in a todo is its own.
    run.keys("f");
    for _ in 0..4 {
        run.press(KeyCode::Down);
    }
    let ask = run.press(KeyCode::Enter);
    run.carry_out(ask);
    let screen = run.screen();
    assert!(screen.contains("#money ▾"), "{screen}");
    assert!(
        screen.contains("Paint the door") && screen.contains("Sort the loft"),
        "{screen}"
    );
    assert!(!screen.contains("Call the plumber"), "{screen}");
}

#[test]
fn a_narrow_window_has_the_columns_that_fit() {
    let mut run = Run::board();
    run.terminal = Terminal::new(TestBackend::new(60, 20)).unwrap();
    let screen = run.screen();
    assert!(screen.contains("To do  3"), "{screen}");
    assert!(!screen.contains("Waiting"), "{screen}");
    assert!(screen.contains('›'), "{screen}");
    run.keys("lll");
    let screen = run.screen();
    assert!(screen.contains("Waiting  1"), "{screen}");
    assert!(screen.contains('‹'), "{screen}");
    assert_eq!(run.at_card(), "Call the plumber");
}

#[test]
fn what_was_done_to_a_todo_is_undone_and_done_again() {
    let mut run = Run::board();
    let before = run.read("Work/Jobs.md");
    // A tick, a move and another day, one after another and from the last to the first.
    let (left, loft) = (MouseButton::Left, Spot::Card(0, 2));
    run.aim_at(MouseEventKind::Down(left), &loft);
    run.aim_at(MouseEventKind::Up(left), &loft);
    let ask = run.app.put_in(Status::Status("doing".to_owned()));
    run.carry_out(ask);
    let moved = run.read("Work/Jobs.md");
    assert!(moved.contains("Sort the loft status:doing"));
    let ask = run.press(KeyCode::Char(' '));
    // Undo is about that one, though it has not been written yet.
    let undo = KeyEvent::new(KeyCode::Char('z'), KeyModifiers::CONTROL);
    assert_eq!(run.app.key(undo), None);
    run.carry_out(ask);
    let ticked = run.read("Work/Jobs.md");
    assert!(
        ticked.contains("- [x] Sort the loft status:doing"),
        "{ticked}"
    );
    let ask = run.app.due(std::time::Instant::now());
    assert!(matches!(ask, Some(Ask::File(_))), "{ask:?}");
    run.carry_out(ask);
    assert_eq!(run.read("Work/Jobs.md"), moved);
    assert_eq!(run.said(), "Mark as Done: undone");
    // Something else is written in the note meanwhile.
    fs::write(
        run.notes.root.join("Work/Jobs.md"),
        format!("{moved}\nMore.\n"),
    )
    .unwrap();
    run.scan();
    run.does_control('z');
    assert_eq!(run.said(), "Change Status: undone");
    assert_eq!(run.read("Work/Jobs.md"), format!("{before}\nMore.\n"));
    run.does_control('y');
    assert_eq!(run.said(), "Change Status: done again");
    assert_eq!(run.read("Work/Jobs.md"), format!("{moved}\nMore.\n"));
}

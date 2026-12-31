//! The daily notes and the todos as calendars.

use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use russmd_core::dates::Date;
use russmd_core::todo::Plan;

use super::*;
use crate::tui::app::{At, Spot, Which};

const MONDAY: &str = "# Monday 21 December 2026\n\n## Todo\n\n- [ ] Ring the bank\n- [x] Post the cards\n\n## 09:15\n\nA quiet start to the week.\n\n## 11:40\n\nSam came by about the plans.\n\n## 15:05\n\nThe printers have the final files.\n\n## 17:20\n\nHome early.\n";
const JOBS: &str = "# Jobs\n\n- [ ] Pay the rent due:2026-12-24 at:09:00\n- [ ] Water the plants due:2026-12-21 every:week\n- [x] Book the train due:2026-12-23\n- [ ] Sort the loft\n";

fn day(day: i8) -> Date {
    Date::constant(2026, 12, day)
}

impl Run {
    fn days(files: &[(&str, &str)]) -> Run {
        let mut all = vec![
            ("Daily/2026-12-21.md", MONDAY),
            (
                "Daily/2026-12-23.md",
                "# Wednesday 23 December 2026\n\nWrapped.\n",
            ),
            ("Work/Jobs.md", JOBS),
        ];
        all.extend(files);
        Run::new(140, 36, &all)
    }

    fn at(&mut self) -> At {
        self.screen();
        self.app.calendar_at().unwrap()
    }

    /// Does a command by its name, from the list behind `:`.
    fn command(&mut self, name: &str) {
        self.keys(":");
        self.keys(name);
        assert_eq!(self.offered()[0], name);
        self.does(KeyCode::Enter);
    }

    /// Sends the mouse to a spot on the calendar.
    fn point(&mut self, kind: MouseEventKind, at: At) -> Option<Ask> {
        let screen = self.screen();
        let mut spots = self.app.spots.iter();
        let found = spots.find(|(_, spot)| *spot == Spot::On(at));
        let (area, _) = found.unwrap_or_else(|| panic!("{at:?}\n{screen}"));
        self.app.mouse(MouseEvent {
            kind,
            column: area.x + 1,
            row: area.y,
            modifiers: KeyModifiers::NONE,
        })
    }
}

#[test]
fn the_days_are_a_calendar_while_none_is_chosen() {
    let mut run = Run::days(&[]);
    assert_eq!(run.app.calendar_kind(), None);
    // From a day, `esc` goes to it, and from there to the list.
    run.press(KeyCode::Esc);
    let screen = run.screen();
    assert_eq!(run.app.calendar_has_keys(), Some(Which::Days));
    assert!(screen.contains("21 to 27 December 2026"), "{screen}");
    assert!(screen.contains("Written in on 2 days"), "{screen}");
    // Everything on a day of a week is written out, its entries before its todos.
    assert!(
        screen.contains("21 Monday    09:15  A quiet start"),
        "{screen}"
    );
    assert!(screen.contains("☐ Ring the bank"), "{screen}");
    assert!(screen.contains("☑ Post the cards"), "{screen}");
    assert!(screen.contains("24 Today"), "{screen}");
    assert_eq!(run.at(), At::Day(day(24)));
    run.press(KeyCode::Esc);
    assert_eq!(run.app.column, Column::List);
    assert_eq!(run.app.calendar_kind(), Some(Which::Days));
    // A key that moves in the list brings a day back, and `→` goes to the calendar.
    run.press(KeyCode::Right);
    assert_eq!(run.app.column, Column::Note);
    run.press(KeyCode::Left);
    run.press(KeyCode::Down);
    assert!(run.app.shown.is_some());
    // It is the same from the list, and from anywhere with `D`.
    run.press(KeyCode::Esc);
    assert_eq!(run.app.calendar_kind(), Some(Which::Days));
    run.keys("3");
    assert_eq!(run.app.calendar_kind(), None);
    run.keys("D");
    assert_eq!(run.app.place, Place::Today);
    assert_eq!(run.app.calendar_has_keys(), Some(Which::Days));
}

#[test]
fn an_entry_is_gone_to_and_esc_goes_back_to_the_days_as_they_were() {
    let mut run = Run::days(&[]);
    run.keys("D[]");
    // Nothing is on the days before today but Monday's and Wednesday's.
    run.keys("k");
    assert_eq!(run.at(), At::Entry(day(23), 0));
    run.keys("kkk");
    assert_eq!(run.at(), At::Entry(day(21), 5));
    for _ in 0..3 {
        run.press(KeyCode::BackTab);
    }
    assert_eq!(run.at(), At::Entry(day(21), 2));
    run.press(KeyCode::Enter);
    let shown = run.app.shown.as_ref().unwrap();
    assert_eq!(shown.rel, Path::new("Daily/2026-12-21.md"));
    assert_eq!(shown.from, MONDAY.find("## 15:05"));
    // The list has the day too.
    assert_eq!(
        run.app.hits[run.app.hit].rel,
        Path::new("Daily/2026-12-21.md")
    );
    run.press(KeyCode::Esc);
    assert_eq!(run.at(), At::Entry(day(21), 2));
    // And `esc` on an entry goes to its day first.
    run.press(KeyCode::Esc);
    assert_eq!(run.at(), At::Day(day(21)));
}

#[test]
fn a_month_has_what_there_is_room_for_and_a_menu_of_the_rest() {
    let mut run = Run::days(&[]);
    run.keys("D");
    run.does(KeyCode::Char('w'));
    assert!(!Settings::load(&run.notes.data_dir).unwrap().days_by_week);
    let screen = run.screen();
    assert!(screen.contains("December 2026"), "{screen}");
    assert!(screen.contains("Mon"), "{screen}");
    assert!(screen.contains("│"), "{screen}");
    assert!(screen.contains("3 more"), "{screen}");
    // What is cut is cut where the day ends, and not at a word.
    assert!(screen.contains("The pri…"), "{screen}");
    // The arrows go by the day and by the week, and stay in the month.
    assert_eq!(run.at(), At::Day(day(24)));
    run.keys("k");
    assert_eq!(run.at(), At::Day(day(17)));
    run.keys("jhhh");
    assert_eq!(run.at(), At::Day(day(21)));
    // What is cut short on the day is said whole over the days.
    run.press(KeyCode::Tab);
    let screen = run.screen();
    assert!(
        screen.contains("09:15 A quiet start to the week."),
        "{screen}"
    );
    while !matches!(run.at(), At::More(_)) {
        run.press(KeyCode::Tab);
    }
    run.press(KeyCode::Enter);
    let offered = run.offered();
    assert_eq!(offered.len(), 6);
    assert_eq!(offered[0], "09:15 A quiet start to the week.");
    run.pick_named("17:20 Home early.");
    assert!(
        run.app
            .shown
            .as_ref()
            .is_some_and(|shown| shown.rel.ends_with("2026-12-21.md"))
    );
    run.press(KeyCode::Esc);
    // Another month, and the one with today in it again.
    run.keys("[");
    assert!(run.screen().contains("November 2026"));
    assert!(run.screen().contains("Nothing written"));
    run.keys("g");
    assert_eq!(run.at(), At::Day(day(24)));
}

#[test]
fn a_day_with_no_note_is_shown_and_can_be_started() {
    let mut run = Run::days(&[]);
    run.keys("D");
    run.keys("kk");
    assert_eq!(run.at(), At::Day(day(23)));
    run.keys("k");
    assert_eq!(run.at(), At::Day(day(22)));
    run.press(KeyCode::Enter);
    let screen = run.screen();
    assert!(
        screen.contains("No note for Tuesday 22 December 2026"),
        "{screen}"
    );
    // Looking makes nothing.
    assert!(!run.notes.root.join("Daily/2026-12-22.md").exists());
    run.press(KeyCode::Esc);
    assert_eq!(run.at(), At::Day(day(22)));
    run.press(KeyCode::Enter);
    let ask = run.press(KeyCode::Enter);
    assert_eq!(ask, Some(Ask::Write("Daily/2026-12-22.md".into())));
    run.carry_out(ask);
    assert!(run.app.editor.is_some());
    assert_eq!(run.app.empty_day, None);
    assert!(
        run.read("Daily/2026-12-22.md")
            .contains("Tuesday 22 December 2026")
    );
}

#[test]
fn todo_is_a_calendar_with_the_page_to_itself() {
    let mut run = Run::days(&[]);
    run.keys("2");
    assert!(run.screen().contains("Overdue"));
    run.does(KeyCode::Char('D'));
    assert!(
        Settings::load(&run.notes.data_dir)
            .unwrap()
            .todos_as_calendar
    );
    assert_eq!(run.app.calendar_has_keys(), Some(Which::Todos));
    let screen = run.screen();
    assert!(!screen.contains("Search all notes"), "{screen}");
    assert!(screen.contains("☐ 09:00  Pay the rent"), "{screen}");
    assert!(screen.contains("☐ Water the plants"), "{screen}");
    assert!(!screen.contains("Book the train"), "{screen}");
    // Two have no day: one of the jobs and Monday's.
    assert!(screen.contains("Unscheduled (2)"), "{screen}");
    run.keys("c");
    assert!(run.screen().contains("☑ Book the train"));
    run.keys("c");
    // One that comes round is there again the next week, and is not late then.
    run.keys("]");
    let screen = run.screen();
    assert!(screen.contains("↻ Water the plants"), "{screen}");
    run.keys("g");

    // Its note is gone to and come back from, and `←` goes to the sidebar.
    run.press(KeyCode::Tab);
    assert_eq!(run.at(), At::Entry(day(24), 0));
    run.press(KeyCode::Enter);
    let shown = run.app.shown.as_ref().unwrap();
    assert_eq!(shown.rel, Path::new("Work/Jobs.md"));
    run.press(KeyCode::Esc);
    assert_eq!(run.at(), At::Entry(day(24), 0));
    run.press(KeyCode::Left);
    assert_eq!(run.app.column, Column::Sidebar);
    run.press(KeyCode::Tab);
    assert_eq!(run.app.column, Column::Note);
    run.press(KeyCode::BackTab);
    run.press(KeyCode::BackTab);
    // The board is after the calendar, and the list after that.
    run.does(KeyCode::Char('D'));
    assert_eq!(run.app.calendar_kind(), None);
    assert!(run.app.is_on_board());
    run.does(KeyCode::Char('D'));
    assert!(run.screen().contains("Overdue"));
}

#[test]
fn a_todo_is_ticked_planned_and_added_on_the_calendar() {
    let mut run = Run::days(&[]);
    run.command("Show Todos by Week");
    run.press(KeyCode::Tab);
    assert_eq!(run.at(), At::Entry(day(24), 0));
    run.keys("d");
    assert!(run.app.picker.is_some());
    run.press(KeyCode::Esc);
    run.keys(".");
    let offered = run.offered();
    assert_eq!(offered[..2], ["Mark as Done", "Open Note"]);
    run.press(KeyCode::Esc);
    // Ticked at once, and still there once the notes have been read.
    let ask = run.press(KeyCode::Char(' '));
    assert!(run.screen().contains("☑ 09:00  Pay the rent"));
    run.carry_out(ask);
    assert!(run.read("Work/Jobs.md").contains("- [x] Pay the rent"));
    assert!(run.screen().contains("☑ 09:00  Pay the rent"));

    // `↩` on a day begins a todo that is due then.
    run.press(KeyCode::Esc);
    run.keys("jj");
    assert_eq!(run.at(), At::Day(day(25)));
    run.press(KeyCode::Enter);
    run.keys("Cook");
    let screen = run.screen();
    assert!(
        screen.contains("Todo for today  Cook due:2026-12-25"),
        "{screen}"
    );
    let ask = run.press(KeyCode::Enter);
    run.carry_out(ask);
    assert!(
        run.read("Daily/2026-12-24.md")
            .contains("- [ ] Cook due:2026-12-25")
    );
    assert!(run.screen().contains("☐ Cook"));
    // With nothing typed there is nothing to add.
    run.press(KeyCode::Enter);
    assert_eq!(run.press(KeyCode::Enter), None);
}

#[test]
fn a_todo_is_dragged_to_another_day_and_to_none() {
    let mut run = Run::days(&[]);
    run.command("Show Todos by Week");
    let left = MouseButton::Left;
    let rent = At::Entry(day(24), 0);
    assert_eq!(run.point(MouseEventKind::Down(left), rent), None);
    assert_eq!(run.at(), rent);
    let friday = At::Day(day(25));
    assert_eq!(run.point(MouseEventKind::Drag(left), friday), None);
    assert_eq!(run.app.calendars.over, Some(friday));
    let ask = run.point(MouseEventKind::Up(left), friday);
    assert!(
        matches!(&ask, Some(Ask::Plan { plan: Plan::Due(Some(to)), .. }) if *to == day(25)),
        "{ask:?}"
    );
    run.carry_out(ask);
    assert!(
        run.read("Work/Jobs.md")
            .contains("Pay the rent due:2026-12-25 at:09:00")
    );
    // Among those with no day it loses its own.
    let page = run.app.calendar_page().unwrap();
    let last = At::Under(page.under.len() - 1);
    run.point(MouseEventKind::Down(left), At::Entry(day(25), 0));
    run.point(MouseEventKind::Drag(left), last);
    let ask = run.point(MouseEventKind::Up(left), last);
    run.carry_out(ask);
    assert!(run.read("Work/Jobs.md").contains("- [ ] Pay the rent\n"));
    // One that is let go where it was is only clicked, and a second click goes to its note.
    let water = At::Entry(day(21), 0);
    run.point(MouseEventKind::Down(left), water);
    assert_eq!(run.point(MouseEventKind::Up(left), water), None);
    run.point(MouseEventKind::Down(left), water);
    // It may still be a drag, until the button is up.
    assert!(run.app.shown.is_none());
    run.point(MouseEventKind::Up(left), water);
    assert!(run.app.shown.is_some());
}

#[test]
fn a_todo_that_the_keys_are_on_can_be_dragged() {
    let mut run = Run::days(&[]);
    run.command("Show Todos by Week");
    let left = MouseButton::Left;
    let (rent, friday) = (At::Entry(day(24), 0), At::Day(day(25)));
    run.point(MouseEventKind::Down(left), rent);
    run.point(MouseEventKind::Up(left), rent);
    assert_eq!(run.at(), rent);
    run.point(MouseEventKind::Down(left), rent);
    assert_eq!(run.screen().matches("Pay the rent").count(), 1);
    // Its card goes with the pointer, and where it was is still there.
    run.point(MouseEventKind::Drag(left), friday);
    let screen = run.screen();
    assert_eq!(screen.matches("Pay the rent").count(), 2, "{screen}");
    let ask = run.point(MouseEventKind::Up(left), friday);
    assert!(matches!(ask, Some(Ask::Plan { .. })), "{ask:?}");
    assert!(run.app.shown.is_none());
    assert_eq!(run.screen().matches("Pay the rent").count(), 1);
}

#[test]
fn todos_with_no_day_are_seven_until_the_rest_are_asked_for() {
    let many: String = (1..=12).map(|n| format!("- [ ] Job {n}\n")).collect();
    let mut run = Run::new(140, 50, &[("Many.md", many.as_str())]);
    run.command("Show Todos by Week");
    let screen = run.screen();
    assert!(screen.contains("Unscheduled (12)"), "{screen}");
    assert!(
        screen.contains("Job 7") && !screen.contains("Job 8"),
        "{screen}"
    );
    assert!(screen.contains("Show 5 more"), "{screen}");
    run.press(KeyCode::BackTab);
    while run.app.calendar_kind().is_some() && run.at() != At::Under(7) {
        run.press(KeyCode::Tab);
    }
    run.press(KeyCode::Enter);
    let screen = run.screen();
    assert!(
        screen.contains("Job 12") && screen.contains("Show less"),
        "{screen}"
    );
}

#[test]
fn a_calendar_is_drawn_at_every_size() {
    let long = "# Long\n\n".to_owned() + &"- [ ] A todo with a great many words in it, 日本語も少し, and more after that due:2026-12-24\n".repeat(9);
    let mut run = Run::days(&[("Long.md", &long)]);
    for of in ["Daily Notes", "Todos"] {
        for span in ["Week", "Month"] {
            run.terminal = Terminal::new(TestBackend::new(140, 36)).unwrap();
            run.command(&format!("Show {of} by {span}"));
            for (width, height) in [(24, 6), (30, 12), (60, 20), (80, 24), (120, 36), (200, 70)] {
                run.terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
                run.screen();
                for _ in 0..12 {
                    run.press(KeyCode::Tab);
                    run.press(KeyCode::Down);
                }
                run.app.column = Column::Note;
            }
        }
    }
}

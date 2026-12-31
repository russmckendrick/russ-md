//! Renaming, moving, copying, pinning and deleting notes, taking that back, the Trash, the
//! menu of a thing and the list of commands.

use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use std::time::{Duration, Instant};

use russmd_core::pins::Pins;
use russmd_core::settings::Settings;

use super::*;
use crate::notes::Job;

impl Run {
    /// Does everything that is asked for, one thing after another as the loop does, until
    /// there is nothing left. The folder is read again after what changes it.
    pub(super) fn settle(&mut self, ask: Option<Ask>) {
        let mut next = ask;
        for _ in 0..20 {
            let Some(ask) = next.or_else(|| self.app.due(std::time::Instant::now())) else {
                return;
            };
            let reads = !ask.leaves_notes();
            let told = perform(&self.notes, &self.index(), ask);
            if let Told::Failed(problem) | Told::Changed(Err(problem)) = &told {
                panic!("{problem}");
            }
            self.app.told(told);
            if reads {
                self.scan();
            }
            next = None;
        }
        panic!("there is no end to it");
    }

    /// Presses a key and does what it asks for.
    pub(super) fn does(&mut self, code: KeyCode) {
        let ask = self.press(code);
        self.settle(ask);
    }

    pub(super) fn does_control(&mut self, letter: char) {
        self.screen();
        let key = KeyEvent::new(KeyCode::Char(letter), KeyModifiers::CONTROL);
        let ask = self.app.key(key);
        self.settle(ask);
    }

    /// Chooses the note called this in the list.
    pub(super) fn choose(&mut self, title: &str) {
        let at = self.app.hits.iter().position(|hit| hit.title == title);
        let at = at.unwrap_or_else(|| panic!("{title} is not listed"));
        self.app.column = Column::List;
        while self.app.hit != at {
            let key = if self.app.hit < at { 'j' } else { 'k' };
            assert_eq!(self.press(KeyCode::Char(key)), None);
        }
        self.screen();
    }

    /// Opens the menu with `.` and takes what is called this.
    pub(super) fn take_from_menu(&mut self, name: &str) {
        self.keys(".");
        self.pick_named(name);
    }

    pub(super) fn pick_named(&mut self, name: &str) {
        let picker = self.app.picker.as_ref().expect("a box is up");
        let mut offers = picker.offers.iter();
        let at = offers.position(|offer| format!("{}{}", offer.marks().0, offer.name) == name);
        let at = at.unwrap_or_else(|| panic!("{name} is not offered: {:?}", self.offered()));
        for _ in 0..40 {
            if self.app.picker.as_ref().unwrap().at == at {
                break;
            }
            assert_eq!(self.press(KeyCode::Down), None);
        }
        assert_eq!(self.app.picker.as_ref().unwrap().at, at, "{name}");
        self.does(KeyCode::Enter);
    }

    /// What the box offers, with a line between groups as `-`.
    pub(super) fn offered(&self) -> Vec<String> {
        let offers = &self.app.picker.as_ref().unwrap().offers;
        let mut names = Vec::new();
        for offer in offers {
            let rule = offer.is_rule().then(|| "-".to_owned());
            let name = format!("{}{}", offer.marks().0, offer.name);
            names.push(rule.unwrap_or(name));
        }
        names
    }

    fn titles(&self) -> Vec<&str> {
        self.app.hits.iter().map(|hit| hit.title.as_str()).collect()
    }

    pub(super) fn said(&self) -> &str {
        self.app.said.as_ref().map_or("", |said| &said.text)
    }

    pub(super) fn has_file(&self, rel: &str) -> bool {
        self.notes.root.join(rel).exists()
    }

    pub(super) fn right_click(&mut self, column: u16, row: u16) {
        let kind = MouseEventKind::Down(MouseButton::Right);
        let ask = self.app.mouse(MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(ask, None);
        self.screen();
    }
}

fn notes() -> Run {
    let mut run = Run::new(
        140,
        36,
        &[
            ("Daily/2026-12-24.md", TODAY),
            ("Inbox/Plan.md", PLAN),
            ("Inbox/Boiler.md", "# Boiler\n\nServiced in May.\n"),
            (
                "Work/Clients/Sam.md",
                "# Sam\n\nSee [[Plan]] and [it](../../Inbox/Plan.md).\n",
            ),
            ("Work/Alone.md", "# Alone\n"),
            ("Templates/Meeting.md", "# {{title}}\n"),
        ],
    );
    run.app.root = run.notes.root.clone();
    run.keys("3");
    run
}

#[test]
fn a_note_is_renamed_and_the_links_to_it_follow() {
    let mut run = notes();
    run.choose("Plan");
    run.keys("r");
    // The name it has is there to be changed, and `esc` leaves it.
    assert!(
        run.screen()
            .lines()
            .last()
            .unwrap()
            .contains("Rename  Plan")
    );
    run.press(KeyCode::Esc);
    assert!(run.has_file("Inbox/Plan.md"));
    run.keys("r budget");
    run.does(KeyCode::Enter);
    assert!(
        run.read("Inbox/Plan budget.md")
            .starts_with("# Plan budget\n")
    );
    assert!(!run.has_file("Inbox/Plan.md"));
    assert_eq!(
        run.read("Work/Clients/Sam.md"),
        "# Sam\n\nSee [[Plan budget]] and [it](../../Inbox/Plan%20budget.md).\n"
    );
    // It is still the one that is chosen, and nothing is said of what can be seen.
    assert_eq!(
        run.app.shown.as_ref().unwrap().rel.to_str(),
        Some("Inbox/Plan budget.md")
    );
    assert_eq!(run.said(), "");

    run.does_control('z');
    assert_eq!(run.read("Inbox/Plan.md"), PLAN);
    assert!(run.read("Work/Clients/Sam.md").contains("[[Plan]]"));
    assert_eq!(run.said(), "Rename: undone");
    run.does_control('y');
    assert!(run.has_file("Inbox/Plan budget.md"));
    assert_eq!(run.said(), "Rename: done again");
    run.does_control('y');
    assert_eq!(run.said(), "There is nothing to redo");
}

#[test]
fn a_daily_note_keeps_its_name_and_a_template_is_called_by_its_file() {
    let mut run = notes();
    run.keys("1r");
    assert!(run.app.typing.is_none());
    assert_eq!(run.said(), "A daily note is called by its date");
    run.settings(Pane::Templates);
    run.row("Meeting");
    run.does(KeyCode::Enter);
    run.keys("r notes");
    run.does(KeyCode::Enter);
    assert_eq!(run.read("Templates/Meeting notes.md"), "# {{title}}\n");
}

#[test]
fn what_the_app_keeps_beside_a_note_goes_with_it() {
    let mut run = notes();
    let settings = Settings {
        daily_template: Some("Meeting.md".into()),
        ..Settings::default()
    };
    settings.save(&run.notes.data_dir).unwrap();
    run.settings(Pane::Templates);
    run.row("Meeting");
    run.does(KeyCode::Enter);
    run.keys("r of the day");
    run.does(KeyCode::Enter);
    let now = Settings::load(&run.notes.data_dir).unwrap();
    assert_eq!(now.daily_template, Some("Meeting of the day.md".into()));

    run.choose("Plan");
    run.take_from_menu("Pin Note");
    run.choose("Plan");
    run.keys("r B");
    run.does(KeyCode::Enter);
    let pins = Pins::load(&run.notes.data_dir).unwrap();
    assert!(pins.is_pinned(&run.notes.root, "Inbox/Plan B.md".as_ref()));
    assert!(!pins.is_pinned(&run.notes.root, "Inbox/Plan.md".as_ref()));
}

#[test]
fn a_pinned_note_is_first_and_the_days_are_still_gone_through_by_their_dates() {
    let mut run = notes();
    run.choose("Boiler");
    run.take_from_menu("Pin Note");
    assert_eq!(run.titles()[0], "Boiler");
    let screen = run.screen();
    assert!(screen.contains("Pinned"), "{screen}");
    // The app's own file has it, so the app shows it too.
    let pins = Pins::load(&run.notes.data_dir).unwrap();
    assert!(pins.is_pinned(&run.notes.root, "Inbox/Boiler.md".as_ref()));
    run.choose("Boiler");
    run.keys(".");
    assert!(run.offered().contains(&"Unpin Note".to_owned()));
    run.pick_named("Unpin Note");
    assert!(!run.screen().contains("Pinned"));

    let mut run = Run::new(
        140,
        30,
        &[
            ("Daily/2026-12-24.md", TODAY),
            ("Daily/2026-12-23.md", "# Wednesday\n\nSecond.\n"),
            ("Daily/2026-12-20.md", "# Sunday\n\nOldest.\n"),
        ],
    );
    run.app.root = run.notes.root.clone();
    let oldest = [std::path::PathBuf::from("Daily/2026-12-20.md")];
    let pins = run.notes.pin(&oldest, true).unwrap();
    run.app.pins_are(pins);
    assert!(run.screen().contains("Quiet morning."));
    run.keys("[");
    assert!(run.screen().contains("Second."));
    run.keys("[");
    assert!(run.screen().contains("Oldest."));
    run.keys("]]");
    assert!(run.screen().contains("Quiet morning."));
}

#[test]
fn a_note_is_moved_to_a_folder_that_is_chosen_from_all_of_them() {
    let mut run = notes();
    run.choose("Plan");
    run.keys(".");
    run.pick_named("Move To");
    // As the sidebar has them, without the one it is in.
    let offered = run.offered();
    assert_eq!(offered[0], "Notes Folder");
    assert!(offered.contains(&"  Clients".to_owned()), "{offered:?}");
    assert!(!offered.contains(&"Inbox".to_owned()), "{offered:?}");
    run.keys("cli");
    assert_eq!(run.offered(), ["Clients"]);
    assert!(run.screen().contains("Work"));
    run.does(KeyCode::Enter);
    assert!(run.has_file("Work/Clients/Plan.md"));
    assert_eq!(run.said(), "“Plan” is in Work / Clients now");
    assert_eq!(
        run.read("Work/Clients/Sam.md"),
        "# Sam\n\nSee [[Plan]] and [it](Plan.md).\n"
    );
    run.does_control('z');
    assert!(run.has_file("Inbox/Plan.md"));
}

#[test]
fn a_copy_is_made_and_chosen() {
    let mut run = notes();
    run.choose("Plan");
    run.take_from_menu("Duplicate");
    assert!(run.read("Inbox/Plan copy.md").starts_with("# Plan copy\n"));
    assert_eq!(
        run.app.shown.as_ref().unwrap().rel.to_str(),
        Some("Inbox/Plan copy.md")
    );
    assert_eq!(run.app.column, Column::List);
    // Taking that back deletes the copy, to the Trash.
    run.does_control('z');
    assert!(!run.has_file("Inbox/Plan copy.md"));
    assert_eq!(run.app.trash.len(), 1);
}

#[test]
fn a_note_goes_to_the_trash_the_next_is_chosen_and_it_comes_back() {
    let mut run = notes();
    let before: Vec<String> = run.titles().iter().map(|&title| title.to_owned()).collect();
    run.choose(&before[1]);
    run.does(KeyCode::Backspace);
    assert!(!run.titles().contains(&before[1].as_str()));
    assert_eq!(run.app.hits[run.app.hit].title, before[2]);
    let said = format!("“{}” is in the Trash. ⌃Z puts it back", before[1]);
    assert_eq!(run.said(), said);
    assert_eq!(run.app.trash.len(), 1);
    run.does_control('z');
    assert_eq!(run.titles().len(), before.len());
    assert_eq!(run.app.hits[run.app.hit].title, before[1]);
    assert_eq!(run.said(), "Move to Trash: undone");
    assert!(run.app.trash.is_empty());

    // The same key goes back from a note that is read, and is not to delete it by a slip.
    run.press(KeyCode::Enter);
    assert_eq!(run.app.column, Column::Note);
    run.does(KeyCode::Backspace);
    assert_eq!(run.app.column, Column::List);
    assert_eq!(run.titles().len(), before.len());
    // From its menu it goes, and the list is where the page is then.
    run.press(KeyCode::Enter);
    run.take_from_menu("Move to Trash");
    assert_eq!(run.app.column, Column::List);
    assert_eq!(run.titles().len(), before.len() - 1);
    // With nothing chosen there is nothing to delete.
    run.press(KeyCode::Esc);
    run.does(KeyCode::Backspace);
    assert_eq!(run.titles().len(), before.len() - 1);
}

#[test]
fn two_things_asked_for_at_once_are_done_one_after_the_other() {
    let mut run = notes();
    let plan = std::path::PathBuf::from("Inbox/Plan.md");
    run.choose("Plan");
    run.keys("r B");
    let first = run.press(KeyCode::Enter);
    assert!(matches!(first, Some(Ask::File(Job::Rename { ref note, .. })) if *note == plan));
    // Undo waits for the rename to be done, and for the notes to have been read.
    let key = KeyEvent::new(KeyCode::Char('z'), KeyModifiers::CONTROL);
    assert_eq!(run.app.key(key), None);
    let told = perform(&run.notes, &run.index(), first.unwrap());
    run.app.told(told);
    assert!(run.app.due(std::time::Instant::now()).is_none());
    run.scan();
    run.settle(None);
    assert_eq!(run.read("Inbox/Plan.md"), PLAN);
    assert!(!run.has_file("Inbox/Plan B.md"));
}

#[test]
fn what_is_asked_for_right_after_a_rename_is_done_to_the_note_under_its_new_name() {
    let mut run = notes();
    run.choose("Plan");
    let (jobs, asked) = std::sync::mpsc::channel();
    let (tell, tells) = std::sync::mpsc::channel();
    let Run { app, notes, .. } = &mut run;
    std::thread::scope(|scope| {
        let notes = &*notes;
        scope.spawn(move || work(notes, &asked, &tell));
        let settle = |app: &mut App, ask: Option<Ask>| {
            let mut next = ask;
            let mut left = 0;
            loop {
                while let Some(ask) = next.take().or_else(|| app.due(Instant::now())) {
                    jobs.send(super::super::Job::Do(ask)).unwrap();
                    left += 1;
                }
                if left == 0 {
                    return;
                }
                app.told(tells.recv_timeout(Duration::from_secs(10)).unwrap());
                left -= 1;
            }
        };
        let press = |app: &mut App, code| app.key(KeyEvent::from(code));
        press(app, KeyCode::Char('r'));
        press(app, KeyCode::Char('B'));
        let ask = press(app, KeyCode::Enter);
        settle(app, ask);
        // The answer has the notes as they are since, so the note is known by its name.
        let ask = press(app, KeyCode::Backspace);
        assert!(matches!(ask, Some(Ask::File(Job::Trash { .. }))), "{ask:?}");
        settle(app, ask);
        drop(jobs);
    });
    assert!(!run.has_file("Inbox/PlanB.md"));
    assert_eq!(run.app.trash.len(), 1);
}

#[test]
fn the_trash_is_read_put_back_and_deleted_for_good_only_when_that_is_said() {
    let mut run = notes();
    run.choose("Plan");
    run.does(KeyCode::Backspace);
    run.choose("Boiler");
    run.does(KeyCode::Backspace);
    run.press(KeyCode::Left);
    run.keys("G");
    run.settle(None);
    run.press(KeyCode::Right);
    let screen = run.screen();
    assert!(screen.contains("2 items"), "{screen}");
    let foot = screen.lines().rev().nth(1).unwrap();
    let row: Vec<&str> = foot.split_whitespace().take(3).collect();
    assert_eq!(row, ["⌫", "Trash", "2"], "{foot}");
    assert_eq!(run.titles(), ["Boiler", "Plan"]);
    assert!(
        screen.contains("In the Trash, deleted today, 14:32 from Inbox"),
        "{screen}"
    );
    assert!(screen.contains("Serviced in May."), "{screen}");
    // It is only read there.
    run.keys("j");
    assert!(run.screen().contains("Ask Sam"));
    for key in ['e', 'r', 'o'] {
        run.keys(&key.to_string());
        assert_eq!(run.said(), "That is in the Trash. Put it back first");
    }
    run.press(KeyCode::Enter);
    run.press(KeyCode::Tab);
    assert_eq!(run.app.column, Column::Sidebar, "it has no links to go to");

    run.choose("Plan");
    run.keys(".");
    assert_eq!(run.offered(), ["Put Back", "-", "Delete Now…"]);
    run.pick_named("Put Back");
    assert!(run.has_file("Inbox/Plan.md"));
    assert_eq!(run.titles(), ["Boiler"]);

    // Deleting for good asks, and `↩` alone does not do it.
    run.choose("Boiler");
    run.does(KeyCode::Backspace);
    let screen = run.screen();
    assert!(screen.contains("Delete “Boiler” now?"), "{screen}");
    assert!(screen.contains("can’t be undone."), "{screen}");
    run.does(KeyCode::Enter);
    assert_eq!(run.app.trash.len(), 1);
    run.does(KeyCode::Backspace);
    run.pick_named("Delete");
    assert!(run.app.trash.is_empty() && !run.has_file("Inbox/Boiler.md"));
    assert!(run.screen().contains("The Trash is empty"));
    // Neither can be put back by undo any more.
    run.does_control('z');
    assert!(!run.has_file("Inbox/Boiler.md"));
}

#[test]
fn the_trash_is_emptied_from_its_row_and_from_the_commands() {
    for from_row in [true, false] {
        let mut run = notes();
        run.choose("Plan");
        run.does(KeyCode::Backspace);
        if from_row {
            let row = run.place("⌫ Trash");
            run.right_click(row.x + 3, row.y);
            assert_eq!(run.offered(), ["Empty Trash…"]);
        } else {
            run.keys(":empty");
            assert_eq!(run.offered()[0], "Empty Trash…");
        }
        run.does(KeyCode::Enter);
        assert!(run.screen().contains("Empty the Trash?"));
        run.pick_named("Empty Trash");
        assert!(run.app.trash.is_empty());
        // With nothing in it there is nothing to empty.
        run.keys(":empty");
        assert!(!run.offered().iter().any(|name| name == "Empty Trash…"));
    }
}

#[test]
fn a_note_put_back_beside_another_of_its_name_says_what_it_is_called() {
    let mut run = notes();
    run.choose("Plan");
    run.does(KeyCode::Backspace);
    fs::write(run.notes.root.join("Inbox/Plan.md"), "# Plan\n\nAnother.\n").unwrap();
    run.scan();
    run.does_control('z');
    assert!(run.has_file("Inbox/Plan 2.md"));
    assert_eq!(run.said(), "“Plan” was put back as “Plan 2”");
}

#[test]
fn the_menu_is_that_of_what_is_under_the_pointer_and_chooses_nothing() {
    let mut run = notes();
    run.choose("Boiler");
    let row = run.place("Alone");
    run.right_click(row.x + 1, row.y);
    assert_eq!(run.app.hits[run.app.hit].title, "Boiler");
    assert_eq!(
        run.offered(),
        [
            "Open in Russ.MD",
            "-",
            "Pin Note",
            "-",
            "Rename",
            "Duplicate",
            "Save as Template",
            "Move To",
            "Merge Into…",
            "Tags",
            "-",
            "Explore Links",
            "Link Mentions…",
            "Copy Link",
            "Show in Finder",
            "-",
            "Move to Trash"
        ]
    );
    // It is beside the pointer, with the page as it was.
    let menu = run.place("Open in Russ.MD");
    assert_eq!((menu.x, menu.y), (row.x + 4, row.y + 2));
    run.pick_named("Rename");
    assert!(
        run.screen()
            .lines()
            .last()
            .unwrap()
            .contains("Rename  Alone")
    );
    run.press(KeyCode::Esc);

    // A letter goes to what begins with it, past the lines, and `.` closes it again.
    run.keys(".");
    run.keys("m");
    let picker = run.app.picker.as_ref().unwrap();
    assert_eq!(picker.offers[picker.at].name, "Move To");
    run.keys("m");
    let picker = run.app.picker.as_ref().unwrap();
    assert_eq!(picker.offers[picker.at].name, "Merge Into…");
    run.keys("m");
    let picker = run.app.picker.as_ref().unwrap();
    assert_eq!(picker.offers[picker.at].name, "Move to Trash");
    run.keys(".");
    assert!(run.app.picker.is_none());

    // A daily note is there with a name that cannot be changed.
    run.keys("1.");
    let rename = run
        .app
        .picker
        .as_ref()
        .unwrap()
        .offers
        .iter()
        .find(|offer| offer.name == "Rename");
    assert!(rename.unwrap().is_off);
    run.press(KeyCode::Esc);
    // With nothing chosen there is nothing for one to be of.
    run.press(KeyCode::Left);
    run.press(KeyCode::Esc);
    run.keys(".");
    assert_eq!(run.said(), "There is no menu for this");
}

#[test]
fn a_todo_has_a_menu_of_its_own() {
    let mut run = notes();
    run.keys("2.");
    assert_eq!(
        run.offered(),
        ["Mark as Done", "Open Note", "-", "Status", "-", "Due"]
    );
    run.pick_named("Due");
    assert!(run.screen().contains("Tomorrow"));
    run.press(KeyCode::Esc);
    run.take_from_menu("Mark as Done");
    assert!(
        run.read("Daily/2026-12-24.md")
            .contains("- [x] Post the cards")
    );
    // Deleting is of notes, and it is a todo that is chosen.
    run.does(KeyCode::Backspace);
    assert!(run.has_file("Daily/2026-12-24.md"));
}

#[test]
fn every_command_is_found_by_its_name_and_only_those_that_can_be_used() {
    let mut run = notes();
    run.choose("Plan");
    run.keys(":");
    let offered = run.offered();
    assert_eq!(offered[0], "New Note");
    for there in [
        "Rename Note",
        "Move Note to Trash",
        "Show Trash",
        "New Note from Template: Meeting",
    ] {
        assert!(offered.contains(&there.to_owned()), "{there}: {offered:?}");
    }
    assert!(!offered.contains(&"Empty Trash…".to_owned()));
    assert!(!offered.iter().any(|name| name.starts_with("Undo")));
    run.keys("dupl");
    assert_eq!(run.offered()[0], "Duplicate Note");
    run.does(KeyCode::Enter);
    assert!(run.has_file("Inbox/Plan copy.md"));
    run.keys(":undo");
    assert_eq!(run.offered()[0], "Undo Duplicate");
    run.press(KeyCode::Esc);
    run.keys(":no such thing");
    assert!(run.screen().contains("No command is called that"));
    run.press(KeyCode::Esc);
    // Nothing is chosen, so there is no note to do anything to.
    run.press(KeyCode::Esc);
    run.keys(":");
    assert!(!run.offered().contains(&"Rename Note".to_owned()));
}

#[test]
fn boxes_fit_every_window() {
    for (width, height) in [(24, 6), (40, 10), (72, 16), (140, 36)] {
        let mut run = Run::new(width, height, &sample());
        run.app.root = run.notes.root.clone();
        run.keys("3");
        for keys in [".", ":", "2."] {
            run.keys(keys);
            run.screen();
            run.press(KeyCode::Down);
            run.screen();
            run.press(KeyCode::Esc);
        }
        run.keys("3");
        run.does(KeyCode::Backspace);
        run.keys(":show trash");
        run.does(KeyCode::Enter);
        run.does(KeyCode::Backspace);
        assert!(run.app.picker.is_some());
        run.screen();
    }
}

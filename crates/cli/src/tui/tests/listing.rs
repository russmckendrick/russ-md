//! The order of a list, several notes selected in it at once, and the searches that are kept.

use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use russmd_core::settings::{ListKey, Settings};

use super::*;

const PAGE: &str = "---\nsaved: 2026-12-20T10:00:00\n---\n# Zebras\n\n[Zebras](https://alpha.example \"alpha.example\")\n\nStripes. #work\n";
const OTHER: &str = "---\nsaved: 2026-12-21T10:00:00\n---\n# Ants\n\n[Ants](https://zulu.example \"zulu.example\")\n";

fn notes() -> Run {
    let mut run = Run::new(
        140,
        40,
        &[
            (
                "Daily/2026-12-20.md",
                "# Sunday 20 December 2026\n\nQuiet.\n",
            ),
            ("Daily/2026-12-24.md", TODAY),
            ("Daily/About.md", "# About\n"),
            ("Work/Week 10.md", "# Week 10\n\nTen. #work\n"),
            ("Work/Week 9.md", "# Week 9\n\nNine. #work\n"),
            ("Work/Alpha.md", "# Alpha\n\nFirst. #work\n"),
            ("Home/Garden.md", "# Garden\n"),
            ("Links/Zebras.md", PAGE),
            ("Links/Ants.md", OTHER),
        ],
    );
    run.app.root = run.notes.root.clone();
    // One after another, so that the order they were changed in is known.
    let hour = Duration::from_secs(3600);
    for (nth, rel) in ["Work/Week 9.md", "Work/Alpha.md", "Work/Week 10.md"]
        .iter()
        .enumerate()
    {
        let file = fs::File::options()
            .write(true)
            .open(run.notes.root.join(rel))
            .unwrap();
        let when = SystemTime::now() - hour * 24 * (1 + u32::try_from(nth).unwrap());
        file.set_modified(when).unwrap();
    }
    run.scan();
    run
}

impl Run {
    fn listed(&self) -> Vec<&str> {
        self.app.hits.iter().map(|hit| hit.title.as_str()).collect()
    }

    fn groups(&self) -> Vec<&str> {
        let hits = self.app.hits.iter();
        hits.filter_map(|hit| hit.group.as_deref()).collect()
    }

    fn kept(&self) -> Settings {
        Settings::load(&self.notes.data_dir).unwrap()
    }

    fn names(&self) -> Vec<String> {
        let notes = self.app.all_selected();
        let name = |rel: &PathBuf| rel.file_stem().unwrap().to_string_lossy().into_owned();
        notes.iter().map(name).collect()
    }

    fn does_with(&mut self, code: KeyCode, held: KeyModifiers) {
        self.screen();
        let ask = self.app.key(KeyEvent::new(code, held));
        self.settle(ask);
    }

    fn click_with(&mut self, words: &str, held: KeyModifiers) {
        let at = self.place(words);
        let ask = self.app.mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: at.x,
            row: at.y,
            modifiers: held,
        });
        self.settle(ask);
    }

    /// Goes to the list of a place.
    fn list_of(&mut self, place: &Place) {
        self.go_to(place);
        self.app.column = Column::List;
        self.screen();
    }

    fn work(&mut self) {
        self.list_of(&Place::Folder("Work".into()));
    }
}

#[test]
fn a_list_is_put_in_order_from_the_menu_under_its_name() {
    let mut run = notes();
    run.work();
    assert_eq!(run.listed(), ["Week 9", "Alpha", "Week 10"]);
    assert!(run.screen().contains("Work ▾"));
    run.keys("S");
    let all = [
        "✓ Date Edited",
        "  Date Created",
        "  Name",
        "-",
        "✓ Newest First",
        "  Oldest First",
        "-",
        "  Show Notes as a Board",
    ];
    assert_eq!(run.offered(), all);
    run.pick_named("  Name");
    // Numbers are in order as numbers, and names have no days to be parted by.
    assert_eq!(run.listed(), ["Alpha", "Week 9", "Week 10"]);
    assert!(run.groups().is_empty());
    run.click_with("Work ▾", KeyModifiers::NONE);
    assert_eq!(run.offered()[4..6], ["✓ A to Z", "  Z to A"]);
    run.pick_named("  Z to A");
    assert_eq!(run.listed(), ["Week 10", "Week 9", "Alpha"]);
    // It is the app's too, and of this list alone.
    let list = ListKey::folder(Path::new("Work"));
    let order = run.kept().note_order(&list, false);
    assert_eq!(order.directions(), ["A to Z", "Z to A"]);
    assert!(order.is_reversed());
    run.keys("3");
    assert_ne!(run.listed()[..3], ["Week 10", "Week 9", "Alpha"]);
    // One that is chosen already changes nothing.
    run.keys("S");
    run.pick_named("✓ Date Edited");
    // The name of the order is a command as well.
    run.keys(":sort notes by name");
    run.does(KeyCode::Enter);
    assert_eq!(
        run.listed(),
        ["About", "Alpha", "Garden", "Week 9", "Week 10"]
    );
}

#[test]
fn the_note_that_is_chosen_stays_so_and_the_pinned_ones_stay_first() {
    let mut run = notes();
    run.work();
    run.choose("Week 10");
    run.take_from_menu("Pin Note");
    run.choose("Alpha");
    run.keys("S");
    run.pick_named("  Name");
    assert_eq!(run.listed(), ["Week 10", "Alpha", "Week 9"]);
    assert_eq!(run.groups(), ["Pinned", "Notes"]);
    assert_eq!(run.app.hits[run.app.hit].title, "Alpha");
}

#[test]
fn the_days_are_in_order_of_the_days_from_either_row() {
    let mut run = notes();
    let days = [
        "Thursday 24 December 2026",
        "Sunday 20 December 2026",
        "About",
    ];
    for place in [Place::Today, Place::Folder("Daily".into())] {
        run.list_of(&place);
        assert_eq!(run.listed(), days);
        assert_eq!(run.groups(), ["December 2026", "Other notes"]);
        run.screen();
        run.keys("S");
        assert_eq!(run.offered()[..2], ["✓ Newest First", "  Oldest First"]);
        run.press(KeyCode::Esc);
    }
    run.keys("S");
    run.pick_named("  Oldest First");
    assert_eq!(run.listed(), [days[1], days[0], "About"]);
    // Today is where it belongs before anything is written in it.
    fs::remove_file(run.notes.root.join("Daily/2026-12-24.md")).unwrap();
    run.scan();
    assert_eq!(run.listed(), [days[1], days[0], "About"]);
    run.keys("1");
    assert_eq!(run.app.hits[run.app.hit].title, days[0]);
}

/// Four days before today, two of them with nothing written in them.
fn with_empty_days() -> Run {
    let empty = |day| format!("# {day} December 2026\n\n## Todo\n\n");
    let (monday, tuesday) = (empty("Monday 21"), empty("Tuesday 22"));
    let mut run = Run::new(
        140,
        40,
        &[
            (
                "Daily/2026-12-20.md",
                "# Sunday 20 December 2026\n\nQuiet.\n",
            ),
            ("Daily/2026-12-21.md", &monday),
            ("Daily/2026-12-22.md", &tuesday),
            (
                "Daily/2026-12-23.md",
                "# Wednesday 23 December 2026\n\nWet.\n",
            ),
            ("Work/Plan.md", PLAN),
        ],
    );
    run.app.root = run.notes.root.clone();
    run.scan();
    run
}

const TODAYS: &str = "Thursday 24 December 2026";
const WEDNESDAY: &str = "Wednesday 23 December 2026";
const TUESDAY: &str = "Tuesday 22 December 2026";
const MONDAY: &str = "Monday 21 December 2026";
const SUNDAY: &str = "Sunday 20 December 2026";

#[test]
fn the_days_with_nothing_written_are_left_out_until_they_are_asked_for() {
    let mut run = with_empty_days();
    // Today is one of the days whatever is in its note.
    for place in [Place::Today, Place::Folder("Daily".into())] {
        run.list_of(&place);
        assert_eq!(run.listed(), [TODAYS, WEDNESDAY, SUNDAY]);
    }
    assert!(run.screen().contains("c empty days"));
    run.does(KeyCode::Char('c'));
    let all = [TODAYS, WEDNESDAY, TUESDAY, MONDAY, SUNDAY];
    assert_eq!(run.listed(), all);
    assert!(run.kept().show_empty_days);
    run.keys("S");
    run.pick_named("✓ Show Empty Daily Notes");
    assert_eq!(run.listed(), [TODAYS, WEDNESDAY, SUNDAY]);
    run.keys(":show empty daily");
    run.does(KeyCode::Enter);
    assert_eq!(run.listed(), all);
    run.keys(":hide empty daily");
    run.does(KeyCode::Enter);
    assert!(!run.kept().show_empty_days);

    // One that is pinned stays, and no other list leaves any out.
    run.does(KeyCode::Char('c'));
    run.choose(MONDAY);
    run.take_from_menu("Pin Note");
    run.does(KeyCode::Char('c'));
    run.choose(SUNDAY);
    assert_eq!(run.listed(), [MONDAY, TODAYS, WEDNESDAY, SUNDAY]);
    run.app.settings_are(Settings {
        days_in_all_notes: true,
        ..run.app.settings.clone()
    });
    run.list_of(&Place::All);
    assert_eq!(run.app.hits.len(), 5);
    run.keys("S");
    assert!(!run.offered().iter().any(|name| name.contains("Empty")));
}

#[test]
fn an_empty_day_is_in_the_list_for_as_long_as_it_is_the_one_on_the_page() {
    let mut run = with_empty_days();
    // Gone to by its date, it is a day with a note and not one without.
    run.keys("[[");
    assert_eq!(run.app.empty_day, None);
    assert_eq!(run.listed(), [TODAYS, WEDNESDAY, TUESDAY, SUNDAY]);
    assert_eq!(run.app.hits[run.app.hit].title, TUESDAY);
    // The folder is read again with it there.
    run.scan();
    assert_eq!(run.app.hits[run.app.hit].title, TUESDAY);
    run.keys("[");
    assert_eq!(run.listed(), [TODAYS, WEDNESDAY, MONDAY, SUNDAY]);
    run.app.column = Column::List;
    run.keys("j");
    assert_eq!(run.listed(), [TODAYS, WEDNESDAY, SUNDAY]);
    assert_eq!(run.app.hits[run.app.hit].title, SUNDAY);

    // What was on a day is deleted from it, and then something is written.
    let sunday = run.notes.root.join("Daily/2026-12-20.md");
    fs::write(&sunday, "# Sunday 20 December 2026\n").unwrap();
    run.scan();
    assert_eq!(run.app.hits[run.app.hit].title, SUNDAY);
    run.keys("k");
    assert_eq!(run.listed(), [TODAYS, WEDNESDAY]);
    fs::write(&sunday, "# Sunday 20 December 2026\n\nBack.\n").unwrap();
    run.scan();
    assert_eq!(run.listed(), [TODAYS, WEDNESDAY, SUNDAY]);

    // With nothing left out there is nothing to show, and `c` does nothing.
    for day in [21, 22] {
        fs::remove_file(run.notes.root.join(format!("Daily/2026-12-{day}.md"))).unwrap();
    }
    run.scan();
    assert!(!run.screen().contains("empty days"));
    run.keys("c");
    assert!(!run.app.settings.show_empty_days);
}

#[test]
fn all_notes_can_have_the_days_and_links_have_orders_of_their_own() {
    let mut run = notes();
    run.keys("3S");
    assert_eq!(run.offered().last().unwrap(), "  Show Daily Notes");
    run.pick_named("  Show Daily Notes");
    assert_eq!(run.app.hits.len(), 7);
    assert!(run.kept().days_in_all_notes);
    // `c` is the same, and so is the command, from any list.
    assert!(run.screen().contains("c daily notes"));
    run.does(KeyCode::Char('c'));
    assert_eq!(run.app.hits.len(), 5);
    assert!(!run.kept().days_in_all_notes);
    run.work();
    run.keys("c:show daily notes in all");
    run.does(KeyCode::Enter);
    assert!(run.kept().days_in_all_notes);
    run.keys("3");
    assert_eq!(run.app.hits.len(), 7);
    run.keys(":leave daily notes out");
    run.does(KeyCode::Enter);
    assert_eq!(run.app.hits.len(), 5);
    // What is searched for is in every note, and has nothing left out of it.
    run.keys("/week");
    run.press(KeyCode::Enter);
    run.keys("c");
    assert!(!run.app.settings.days_in_all_notes);

    run.keys("4");
    assert_eq!(run.listed(), ["Ants", "Zebras"]);
    run.keys("S");
    assert_eq!(run.offered()[..3], ["✓ Date Saved", "  Title", "  Site"]);
    run.pick_named("  Site");
    assert_eq!(run.listed(), ["Zebras", "Ants"]);
    run.keys("S");
    run.pick_named("  Z to A");
    assert_eq!(run.listed(), ["Ants", "Zebras"]);

    // What is found has the best match first, and the todos are by when they are due.
    run.keys("/a");
    run.press(KeyCode::Enter);
    run.keys("S");
    assert!(run.app.picker.is_none());
    assert_eq!(run.said(), "What is found has the best match first");
    run.keys("2S");
    assert_eq!(run.said(), "This list has an order of its own");
}

#[test]
fn several_notes_are_selected_and_what_is_done_is_done_to_them_all() {
    let mut run = notes();
    run.work();
    run.keys("x");
    // One alone is the one that is chosen, and is still read.
    assert!(!run.app.has_selected() && run.app.shown.is_some());
    run.keys("jjx");
    assert_eq!(run.names(), ["Week 9", "Week 10"]);
    let screen = run.screen();
    for there in [
        "2 notes selected",
        "Move, pin, duplicate or delete them together",
        "esc one note",
    ] {
        assert!(screen.contains(there), "{there}: {screen}");
    }
    // What is for one note says so.
    run.keys("r");
    assert!(run.app.typing.is_none());
    assert_eq!(
        run.said(),
        "That is for one note at a time. Esc goes back to one"
    );

    run.keys(".");
    assert_eq!(
        run.offered(),
        [
            "Pin Notes",
            "-",
            "Duplicate",
            "Move To",
            "Tags",
            "-",
            "Move to Trash"
        ]
    );
    run.pick_named("Pin Notes");
    assert_eq!(run.listed(), ["Week 9", "Week 10", "Alpha"]);
    assert_eq!(run.names(), ["Week 9", "Week 10"]);
    run.take_from_menu("Move To");
    run.pick_named("Home");
    assert_eq!(run.said(), "2 notes are in Home now");
    assert!(run.notes.root.join("Home/Week 9.md").exists());
    assert!(!run.app.has_selected());
    run.does_control('z');
    assert!(run.notes.root.join("Work/Week 10.md").exists());

    run.does_control('a');
    assert_eq!(run.names().len(), 3);
    run.does(KeyCode::Backspace);
    assert_eq!(run.said(), "3 notes are in the Trash. ⌃Z puts them back");
    assert!(run.app.hits.is_empty());
    run.does_control('z');
    assert_eq!(run.app.hits.len(), 3);
}

#[test]
fn a_run_of_notes_grows_and_shrinks_and_esc_goes_back_to_one() {
    let mut run = notes();
    run.work();
    run.does_with(KeyCode::Down, KeyModifiers::SHIFT);
    assert_eq!(run.names(), ["Week 9", "Alpha"]);
    run.keys("J");
    assert_eq!(run.names(), ["Week 9", "Alpha", "Week 10"]);
    // There is nothing under the last.
    run.keys("JK");
    assert_eq!(run.names(), ["Week 9", "Alpha"]);
    run.press(KeyCode::Esc);
    assert!(!run.app.has_selected());
    assert_eq!(
        run.app.shown.as_ref().unwrap().rel,
        Path::new("Work/Alpha.md")
    );
    run.does_with(KeyCode::Up, KeyModifiers::SHIFT);
    run.does_with(KeyCode::Down, KeyModifiers::SHIFT);
    assert!(run.app.all_selected().is_empty());

    // With the mouse, and none of it is left when another place is gone to.
    run.click_with("Week 9", KeyModifiers::NONE);
    run.click_with("Week 10", KeyModifiers::ALT);
    assert_eq!(run.names(), ["Week 9", "Week 10"]);
    run.click_with("Alpha", KeyModifiers::SHIFT);
    assert_eq!(run.names(), ["Alpha", "Week 10"]);
    run.click_with("Week 9", KeyModifiers::NONE);
    assert!(run.app.all_selected().is_empty());
    run.does_control('a');
    run.keys("3");
    assert!(run.app.all_selected().is_empty());
}

#[test]
fn the_tags_of_several_are_ticked_when_all_of_them_have_one() {
    let mut run = notes();
    run.keys("3");
    run.keys("S");
    run.pick_named("  Name");
    run.does_control('a');
    run.keys("#");
    assert!(run.offered().contains(&"  #work".to_owned()));
    run.pick_named("  #work");
    assert!(run.read("Home/Garden.md").contains("#work"));
    // Those that had it are as they were.
    assert_eq!(run.read("Work/Alpha.md"), "# Alpha\n\nFirst. #work\n");
    run.keys("#");
    assert!(run.offered().contains(&"✓ #work".to_owned()));
}

#[test]
fn a_tags_links_and_a_day_with_no_note_are_not_selected() {
    let mut run = notes();
    run.list_of(&Place::Tag("work".into()));
    assert_eq!(run.app.hits.len(), 4);
    assert_eq!(run.groups().last(), Some(&"Links"));
    run.screen();
    run.does_control('a');
    assert_eq!(run.names().len(), 3);
    run.press(KeyCode::Esc);
    run.choose("Zebras");
    run.keys("x");
    assert!(run.app.all_selected().is_empty());

    fs::remove_file(run.notes.root.join("Daily/2026-12-24.md")).unwrap();
    run.scan();
    run.keys("1");
    run.press(KeyCode::Left);
    run.keys("x");
    assert!(run.app.all_selected().is_empty());
    // Nor is anything in a search, the Trash or the links.
    run.keys("/week");
    run.press(KeyCode::Enter);
    run.keys("x");
    run.does_control('a');
    run.keys("4x");
    run.does_control('a');
    assert!(run.app.all_selected().is_empty());
}

#[test]
fn a_search_is_kept_named_and_let_go() {
    let mut run = notes();
    run.does_control('s');
    assert_eq!(run.said(), "There is no search to keep. / begins one");
    run.keys("/week #work");
    run.does_control('s');
    let foot = run.screen().lines().last().unwrap().to_owned();
    assert!(
        foot.contains("Name of the search  week #work") && foot.contains("↩ keep"),
        "{foot}"
    );
    // `esc` leaves the search as it was.
    run.press(KeyCode::Esc);
    assert!(run.app.searching);
    run.does_control('s');
    for _ in 0..10 {
        run.press(KeyCode::Backspace);
    }
    run.keys("Weeks");
    run.does(KeyCode::Enter);
    let kept = run.kept();
    assert_eq!(kept.kept_search("week #work").unwrap().name, "Weeks");
    assert_eq!(run.app.place, Place::Search("week #work".into()));
    assert!(run.screen().contains("/ Weeks"));
    assert_eq!(run.app.hits.len(), 2);

    run.app.column = Column::Sidebar;
    run.keys(".");
    assert_eq!(run.offered(), ["Rename…", "Remove"]);
    run.press(KeyCode::Esc);
    // With no name it goes by its words.
    run.keys("r");
    for _ in 0..5 {
        run.press(KeyCode::Backspace);
    }
    run.does(KeyCode::Enter);
    assert_eq!(run.kept().searches[0].name, "week #work");
    run.take_from_menu("Remove");
    assert!(run.kept().searches.is_empty());
    assert_eq!(run.app.place, Place::All);
}

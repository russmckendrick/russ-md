//! Folders and collections: their menus, making, naming, moving and deleting one, and what
//! one is given.

use russmd_core::folders::Folders;
use russmd_core::settings::Settings;
use russmd_core::theme::Highlight;

use super::app::Side;
use super::*;

const PAGE: &str = "---\nsaved: 2026-12-20T10:00:00\n---\n# Bread\n\n[Bread](https://bread.example \"bread.example\")\n";
const OTHER: &str = "---\nsaved: 2026-12-21T10:00:00\n---\n# Trains\n\n[Trains](https://trains.example \"trains.example\")\n";

fn notes() -> Run {
    let mut run = Run::new(
        140,
        40,
        &[
            ("Daily/2026-12-24.md", TODAY),
            ("Inbox/Boiler.md", "# Boiler\n\nSee [[Plan]].\n"),
            ("Work/Plan.md", "# Plan\n\nSee [it](Clients/Sam.md).\n"),
            ("Work/Clients/Sam.md", "# Sam\n"),
            ("Home/Garden.md", "# Garden\n"),
            ("Templates/Meeting.md", "# {{title}}\n\nWho was there:\n"),
            ("Links/Bread.md", PAGE),
            ("Links/Travel/Trains.md", OTHER),
        ],
    );
    run.app.root = run.notes.root.clone();
    run
}

fn folder(rel: &str) -> Place {
    Place::Folder(rel.into())
}

fn collection(rel: &str) -> Place {
    Place::Collection(rel.into())
}

impl Run {
    /// Goes to a place in the sidebar with the arrows, opening what it is in.
    pub(super) fn go_to(&mut self, place: &Place) {
        self.app.column = Column::Sidebar;
        self.press(KeyCode::Char('g'));
        for _ in 0..60 {
            if self.app.place == *place {
                self.screen();
                return;
            }
            if self.is_open(&self.app.place.clone()) == Some(false) {
                self.press(KeyCode::Char(' '));
            }
            self.press(KeyCode::Char('j'));
        }
        panic!("{place:?} is not in the sidebar");
    }

    /// Whether a place in the sidebar that has others in it is open.
    fn is_open(&self, wanted: &Place) -> Option<bool> {
        self.app.side().into_iter().find_map(|row| match row {
            Side::Place { place, open, .. } if place == *wanted => open,
            _ => None,
        })
    }

    fn details(&self, folder: &str) -> Option<russmd_core::folders::Details> {
        let kept = Folders::load(&self.notes.data_dir).unwrap();
        kept.get(&self.notes.root, folder.as_ref()).cloned()
    }

    fn has(&self, rel: &str) -> bool {
        self.notes.root.join(rel).exists()
    }

    fn erase(&mut self, count: usize) {
        for _ in 0..count {
            self.press(KeyCode::Backspace);
        }
    }
}

#[test]
fn a_folder_has_the_menu_it_has_in_the_app() {
    let mut run = notes();
    let all = [
        "New Note",
        "New Note from Template…",
        "New Folder",
        "-",
        "Rename",
        "Customise Folder…",
        "Move To",
        "Show in Finder",
        "-",
        "Move to Trash",
    ];
    run.go_to(&folder("Work"));
    run.keys(".");
    assert_eq!(run.offered(), all);
    run.press(KeyCode::Esc);
    // What is made among the templates is a template.
    run.go_to(&folder("Templates"));
    run.keys(".");
    let offered = run.offered();
    assert!(!offered.contains(&"New Note from Template…".to_owned()));
    run.press(KeyCode::Esc);
    // The Inbox is always there, by that name.
    run.go_to(&Place::Folder("Inbox".into()));
    run.keys(".");
    assert_eq!(
        run.offered(),
        [
            "New Note",
            "New Note from Template…",
            "New Folder",
            "-",
            "Customise Folder…",
            "Icon Colour",
            "Show in Finder",
        ]
    );
    run.press(KeyCode::Esc);
    run.go_to(&Place::Today);
    run.keys(".");
    assert_eq!(run.offered(), ["Icon Colour", "-", "New Folder"]);
}

#[test]
fn a_folder_is_made_where_it_was_asked_for_and_gone_to() {
    let mut run = notes();
    run.go_to(&folder("Work"));
    run.take_from_menu("New Folder");
    let foot = run.screen().lines().last().unwrap().to_owned();
    assert!(
        foot.contains("New Folder in Work") && foot.contains("↩ make"),
        "{foot}"
    );
    run.keys("Plans");
    run.does(KeyCode::Enter);
    assert!(run.has("Work/Plans"));
    assert_eq!(run.app.place, folder("Work/Plans"));
    assert_eq!(run.app.column, Column::Sidebar);
    assert!(run.screen().contains("   ■ Plans"));

    // The menu of a folder makes a note in that folder, wherever the page is.
    run.go_to(&folder("Home"));
    run.take_from_menu("New Note");
    run.keys("Shed");
    run.does(KeyCode::Enter);
    assert!(run.has("Home/Shed.md"));

    // From the list of commands it is at the top.
    run.keys(":new folder");
    run.does(KeyCode::Enter);
    run.keys("Ideas");
    run.does(KeyCode::Enter);
    assert_eq!(run.app.place, folder("Ideas"));
    // Nothing typed makes nothing.
    run.keys(":new folder");
    run.does(KeyCode::Enter);
    run.does(KeyCode::Enter);
    assert!(run.app.typing.is_none());
}

#[test]
fn a_name_that_is_taken_or_cannot_be_one_is_refused() {
    let mut run = notes();
    run.keys(":new folder");
    run.does(KeyCode::Enter);
    run.keys("Work");
    let ask = run.press(KeyCode::Enter).unwrap();
    let told = perform(&run.notes, &run.index(), ask);
    assert!(matches!(&told, Told::Failed(said) if said.contains("already something called")));

    run.go_to(&folder("Home"));
    run.keys("r");
    run.erase(4);
    run.keys("Work");
    run.does(KeyCode::Enter);
    assert!(run.has("Home/Garden.md"));
    assert!(
        run.said().contains("already something called"),
        "{}",
        run.said()
    );
}

#[test]
fn a_folder_is_renamed_and_everything_that_named_it_follows() {
    let mut run = notes();
    let given = russmd_core::folders::Details::new(None, "Paid work");
    let folders = run.notes.customise("Work".as_ref(), given).unwrap();
    run.app.folders = folders;
    run.go_to(&folder("Work/Clients"));
    run.go_to(&folder("Work"));
    run.keys("r");
    assert!(
        run.screen()
            .lines()
            .last()
            .unwrap()
            .contains("Rename  Work")
    );
    run.erase(4);
    run.keys("Job");
    run.does(KeyCode::Enter);
    assert!(run.has("Job/Clients/Sam.md") && !run.has("Work"));
    assert_eq!(run.app.place, folder("Job"));
    // What was open in it still is, and it has what it was given.
    assert!(run.is_open(&folder("Job")) == Some(true));
    assert_eq!(run.app.description(), Some("Paid work"));
    assert!(run.details("Work").is_none());
    run.does_control('z');
    assert_eq!(run.app.place, folder("Work"));
    assert_eq!(
        run.details("Work").unwrap().description.unwrap(),
        "Paid work"
    );
    assert_eq!(run.said(), "Rename: undone");
}

#[test]
fn a_folder_is_moved_to_where_it_can_go_and_a_link_to_it_follows() {
    let mut run = notes();
    run.go_to(&folder("Work/Clients"));
    run.take_from_menu("Move To");
    // Not itself, nor the one it is in.
    assert_eq!(
        run.offered(),
        ["Notes Folder", "Daily", "Home", "Inbox", "Templates"]
    );
    run.pick_named("Home");
    assert!(run.has("Home/Clients/Sam.md"));
    assert_eq!(run.app.place, folder("Home/Clients"));
    assert!(run.is_open(&folder("Home")) == Some(true));
    assert!(
        run.read("Work/Plan.md")
            .contains("(../Home/Clients/Sam.md)")
    );
    run.does_control('z');
    assert!(run.has("Work/Clients/Sam.md"));
}

#[test]
fn a_folder_goes_to_the_trash_whole_and_comes_back() {
    let mut run = notes();
    run.go_to(&folder("Work"));
    run.take_from_menu("Move to Trash");
    assert!(!run.has("Work"));
    assert_eq!(run.app.place, Place::All);
    assert_eq!(run.said(), "“Work” is in the Trash. ⌃Z puts it back");
    run.does_control('z');
    assert!(run.has("Work/Clients/Sam.md"));
}

#[test]
fn the_menu_of_a_note_is_of_the_note_while_the_sidebar_has_the_keyboard() {
    let mut run = notes();
    run.go_to(&folder("Work"));
    let plan = run.place("Plan");
    run.right_click(plan.x, plan.y);
    run.pick_named("Rename");
    assert!(
        run.screen()
            .lines()
            .last()
            .unwrap()
            .contains("Rename  Plan")
    );
}

#[test]
fn a_folder_is_given_an_icon_a_colour_a_description_and_a_template() {
    let mut run = notes();
    run.go_to(&folder("Work"));
    run.take_from_menu("Customise Folder…");
    let screen = run.screen();
    for there in [
        "Customise Work",
        "plain folder",
        "No colour",
        "What this folder is for",
        "An empty note",
        "↩ Save",
    ] {
        assert!(screen.contains(there), "{there}: {screen}");
    }
    // An icon is found by what it is for, beginning with the letter that is typed.
    run.keys("work");
    assert_eq!(run.offered().first().map(String::as_str), Some("briefcase"));
    run.press(KeyCode::Enter);
    run.press(KeyCode::Down);
    run.press(KeyCode::Right);
    run.press(KeyCode::Down);
    run.keys("Paid work");
    run.press(KeyCode::Down);
    run.keys(" ");
    assert_eq!(run.offered(), ["An empty note", "Meeting"]);
    run.pick_named("Meeting");
    run.does(KeyCode::Enter);
    assert!(run.app.form.is_none());
    let given = run.details("Work").unwrap();
    assert_eq!(given.icon.as_deref(), Some("briefcase"));
    assert_eq!(given.colour, Some(Accent::ALL[0]));
    assert_eq!(
        given.template.unwrap().to_str(),
        Some("Templates/Meeting.md")
    );
    // What it is for is over its notes.
    assert!(run.screen().contains("  Paid work"));

    // What is left as it was is not written, and `esc` keeps nothing.
    run.keys(":customise");
    run.does(KeyCode::Enter);
    assert_eq!(run.press(KeyCode::Enter), None);
    run.keys(":customise");
    run.does(KeyCode::Enter);
    run.press(KeyCode::Right);
    // Nor is what was changed lost to a click beside it.
    run.mouse_down(1, 1);
    assert!(run.app.form.is_some());
    run.press(KeyCode::Esc);
    assert_eq!(
        run.details("Work").unwrap().icon.as_deref(),
        Some("briefcase")
    );
}

#[test]
fn a_field_of_a_box_is_chosen_with_the_mouse() {
    let mut run = notes();
    run.go_to(&folder("Home"));
    run.take_from_menu("Customise Folder…");
    let colour = run.place("Colour");
    assert_eq!(run.mouse_down(colour.x, colour.y), None);
    run.pick_named("Plum");
    let save = run.place("↩ Save");
    let ask = run.mouse_down(save.x, save.y);
    run.settle(ask);
    assert_eq!(run.details("Home").unwrap().colour, Some(Accent::Plum));
}

#[test]
fn the_colour_of_an_icon_that_is_always_there_is_the_apps_too() {
    let mut run = notes();
    run.go_to(&Place::Todo);
    run.take_from_menu("Icon Colour");
    assert_eq!(run.offered()[0], "✓ Default");
    // A letter goes to the next that begins with it, as in any menu.
    run.keys("pp");
    run.does(KeyCode::Enter);
    let kept = Settings::load(&run.notes.data_dir).unwrap();
    let todo = russmd_core::settings::SidebarRow::Todo;
    assert_eq!(kept.sidebar_choice(todo), Some(Accent::Plum));
}

#[test]
fn the_highlight_colour_is_the_apps_too_and_is_seen_at_once() {
    let mut run = notes();
    let before = run.app.look.highlight;
    run.keys(":highlight colour");
    run.does(KeyCode::Enter);
    assert_eq!(run.offered()[0], "✓ Yellow");
    run.keys("g");
    run.does(KeyCode::Enter);
    let kept = Settings::load(&run.notes.data_dir).unwrap();
    assert_eq!(kept.highlight, Highlight::Green);
    assert_ne!(run.app.look.highlight, before);
}

#[test]
fn the_collections_are_under_links_with_those_that_are_in_none() {
    let mut run = notes();
    let shut = run.screen();
    assert!(
        shut.contains("↗ Links ▸") && !shut.contains("Unsorted"),
        "{shut}"
    );
    run.go_to(&Place::Links);
    run.press(KeyCode::Char('l'));
    let screen = run.screen();
    assert!(screen.contains("↗ Links ▾"), "{screen}");
    run.go_to(&collection("Links/Travel"));
    assert_eq!(run.app.hits.len(), 1);
    assert_eq!(run.app.place_name(), "Travel");
    // A search there is of what is there.
    run.keys("/a");
    assert_eq!(run.app.hits.len(), 1);
    run.press(KeyCode::Esc);
    assert_eq!(run.app.place, collection("Links/Travel"));
    run.go_to(&Place::Unsorted);
    assert_eq!(run.app.hits[0].title, "Bread");
    // `←` goes to what it is in.
    run.press(KeyCode::Left);
    assert_eq!(run.app.place, Place::Links);
}

#[test]
fn a_collection_is_made_filled_named_and_deleted() {
    let mut run = notes();
    run.go_to(&Place::Links);
    run.keys(".");
    assert_eq!(
        run.offered(),
        [
            "Add a Link…",
            "New Collection",
            "-",
            "Icon Colour",
            "-",
            "New Folder"
        ]
    );
    run.press(KeyCode::Esc);

    // A saved page is put in one that is made for it.
    run.choose("Bread");
    run.take_from_menu("Move To");
    assert_eq!(run.offered(), ["Travel", "-", "New Collection"]);
    run.pick_named("New Collection");
    run.keys("Food");
    run.does(KeyCode::Enter);
    assert!(run.has("Links/Food/Bread.md"));
    assert_eq!(run.app.place, Place::Links);

    run.go_to(&collection("Links/Food"));
    run.keys(".");
    assert_eq!(
        run.offered(),
        [
            "Add a Link…",
            "New Collection",
            "-",
            "Rename",
            "Customise Collection…",
            "Move To",
            "Show in Finder",
            "-",
            "Move to Trash",
        ]
    );
    run.pick_named("New Collection");
    let foot = run.screen().lines().last().unwrap().to_owned();
    assert!(foot.contains("New Collection in Food"), "{foot}");
    run.keys("Cakes");
    run.does(KeyCode::Enter);
    assert_eq!(run.app.place, collection("Links/Food/Cakes"));

    // A page saved while it is on show goes in it.
    run.keys("u");
    assert!(run.screen().contains("Save a page in Cakes"));
    run.press(KeyCode::Esc);
    run.go_to(&collection("Links/Food"));
    run.keys("r");
    run.erase(4);
    run.keys("Recipes");
    run.does(KeyCode::Enter);
    assert!(run.has("Links/Recipes/Bread.md"));
    assert_eq!(run.app.place, collection("Links/Recipes"));
    run.take_from_menu("Move to Trash");
    assert!(!run.has("Links/Recipes"));
    assert_eq!(run.app.place, Place::Links);
    run.does_control('z');
    assert!(run.has("Links/Recipes/Cakes"));
}

#[test]
fn the_box_of_a_folder_fits_every_window() {
    for (width, height) in [(24, 6), (30, 8), (72, 20), (200, 60)] {
        let mut run = Run::new(width, height, &[("Work/Plan.md", "# Plan\n")]);
        run.app.root = run.notes.root.clone();
        run.go_to(&folder("Work"));
        run.take_from_menu("Customise Folder…");
        for _ in 0..4 {
            run.press(KeyCode::Down);
            run.screen();
        }
        run.press(KeyCode::Up);
        run.keys(" ");
        run.screen();
        run.press(KeyCode::Esc);
        run.press(KeyCode::Esc);
        assert!(run.app.form.is_none(), "{width} by {height}");
    }
}

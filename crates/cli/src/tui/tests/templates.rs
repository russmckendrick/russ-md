//! The templates: the ready-made ones, managing them in Settings, and their folder, which the
//! sidebar does not have (the plan, section 3.32).

use super::*;
use crate::tui::app::Side;

fn notes() -> Run {
    Run::new(
        140,
        44,
        &[
            ("Daily/2026-12-24.md", TODAY),
            ("Work/Plan.md", PLAN),
            ("Work/Pay/Wages.md", "# Wages\n"),
            ("Templates/Trip.md", "# {{title}}\n\nWhere:\n"),
        ],
    )
}

impl Run {
    /// The notes in the list, by their paths.
    fn paths(&self) -> Vec<String> {
        let hits = self.app.hits.iter();
        hits.map(|hit| hit.rel.to_string_lossy().into_owned())
            .collect()
    }

    /// The names in the Templates pane, with what is said of each.
    fn templates(&self) -> Vec<String> {
        let rows = self.app.rows_of_pane();
        let rows = rows
            .iter()
            .take_while(|row| row.name != "New Template")
            .map(|row| format!("{}: {}", row.name, row.about));
        rows.collect()
    }

    /// Takes something from the menu of the template called this.
    fn manage(&mut self, template: &str, what: &str) {
        self.row(template);
        self.take_from_menu(what);
    }
}

#[test]
fn a_ready_made_template_has_no_file_until_it_is_changed() {
    let mut run = notes();
    run.settings(Pane::Templates);
    assert_eq!(
        run.templates(),
        [
            "Book notes: Ready-made",
            "Meeting: Ready-made",
            "Project: Ready-made",
            "Trip: ",
            "Weekly review: Ready-made"
        ]
    );
    // It is read, and opened to be written in, with nothing in the notes folder yet.
    run.row("Meeting");
    run.does(KeyCode::Enter);
    assert!(run.app.panes.is_none());
    assert_eq!(run.reading(), Path::new("Templates/Meeting.md"));
    assert!(run.said().starts_with("Ready-made."));
    let screen = run.screen();
    assert!(screen.contains("Who was there"), "{screen}");
    let head = screen.lines().next().unwrap();
    assert!(head.contains("Templates / Meeting"), "{head}");
    assert!(head.ends_with("Ready-made"), "{head}");
    // Without a file there is nothing for another program to open, and nothing to rename.
    for key in ['o', 'E', 'r'] {
        run.app.said = None;
        assert_eq!(run.press(KeyCode::Char(key)), None, "{key}");
        assert!(run.said().starts_with("Ready-made."), "{key}");
    }
    run.does(KeyCode::Char('e'));
    assert!(run.written().contains("{{title}}"));
    // Reading the notes again does not close it.
    run.scan();
    assert!(run.app.editor.is_some());
    run.does(KeyCode::Esc);
    assert!(run.app.editor.is_none());
    assert!(!run.has("Templates/Meeting.md"));
    assert!(run.screen().contains("Who was there"));

    // The first change makes it the user's.
    run.does(KeyCode::Char('e'));
    run.end();
    run.keys("Mine");
    run.does(KeyCode::Esc);
    assert!(run.read("Templates/Meeting.md").contains("Mine"));
    run.settings(Pane::Templates);
    assert_eq!(run.templates()[1], "Meeting: ");

    // Deleted, it does not come back until that is asked for.
    run.manage("Meeting", "Move to Trash");
    assert!(run.app.panes.is_some());
    assert!(!run.has("Templates/Meeting.md"));
    assert_eq!(run.said(), "“Meeting” is in the Trash. ⌃Z puts it back");
    assert!(!run.templates().iter().any(|row| row.contains("Meeting")));
    run.row("Ready-made templates");
    assert_eq!(run.about(), "Not listed: Meeting");
    run.does(KeyCode::Enter);
    assert_eq!(run.templates()[1], "Meeting: Ready-made");
    assert!(!run.has("Templates/Meeting.md"));
}

#[test]
fn a_template_is_managed_in_settings() {
    let mut run = notes();
    run.settings(Pane::Templates);
    run.row("Trip");
    run.keys(".");
    assert_eq!(
        run.offered(),
        [
            "New Note",
            "Edit Template",
            "-",
            "Use For",
            "-",
            "Rename",
            "Duplicate",
            "Show in Finder",
            "-",
            "Move to Trash"
        ]
    );
    run.press(KeyCode::Esc);
    // One that has no file cannot be shown, and does not go to the Trash.
    run.row("Project");
    run.keys(".");
    let offered = run.offered();
    assert_eq!(offered[5..], ["Rename", "Duplicate", "-", "Remove"]);
    run.pick_named("Remove");
    assert!(!run.templates().iter().any(|row| row.contains("Project")));
    assert!(!run.has("Templates/Project.md"));

    // The name is typed in the row, and the row goes where the name does.
    run.manage("Trip", "Rename");
    let screen = run.screen();
    assert!(screen.contains("↩ keep"), "{screen}");
    let ask = run.retype("A journey");
    run.settle(ask);
    assert_eq!(
        run.read("Templates/A journey.md"),
        "# {{title}}\n\nWhere:\n"
    );
    assert!(!run.has("Templates/Trip.md"));
    assert_eq!(run.app.chosen_row().unwrap().name, "A journey");
    // `esc` leaves the name as it is, and so does an empty one.
    run.take_from_menu("Rename");
    run.keys(" again");
    run.press(KeyCode::Esc);
    run.take_from_menu("Rename");
    let ask = run.retype("");
    assert_eq!(ask, None);
    assert!(run.has("Templates/A journey.md"));

    // A copy is beside it, and is the one that is chosen. Settings stays.
    run.take_from_menu("Duplicate");
    assert!(run.app.panes.is_some());
    assert_eq!(run.app.chosen_row().unwrap().name, "A journey copy");
    assert_eq!(
        run.read("Templates/A journey copy.md"),
        "# {{title}}\n\nWhere:\n"
    );

    // Renaming a ready-made one makes it the user's, and the old name does not come back.
    run.manage("Meeting", "Rename");
    let ask = run.retype("Stand-up");
    run.settle(ask);
    assert!(run.read("Templates/Stand-up.md").contains("Who was there"));
    let names = run.templates().join("\n");
    assert!(!names.contains("Meeting"), "{names}");
}

#[test]
fn a_template_is_used_for_the_daily_notes_and_for_folders() {
    let mut run = notes();
    run.settings(Pane::Templates);
    run.manage("Meeting", "Use For");
    assert_eq!(run.offered(), ["  Daily Notes", "-", "  Work", "    Pay"]);
    run.pick_named("  Daily Notes");
    assert_eq!(run.in_file().daily_template, Some("Meeting.md".into()));
    run.row("Meeting");
    assert_eq!(run.about(), "For daily notes");
    run.manage("Meeting", "Use For");
    assert_eq!(run.offered()[0], "✓ Daily Notes");
    run.pick_named("  Work");
    let given = run.details("Work").unwrap().template;
    assert_eq!(given, Some("Templates/Meeting.md".into()));
    run.row("Meeting");
    assert_eq!(run.about(), "For daily notes and Work");
    // It is used as it is in the app, though it has no file.
    let made = run.notes.add_note_in(Path::new("Work"), "Kick-off", "");
    let made = made.unwrap().unwrap();
    assert!(run.read(&made.to_string_lossy()).contains("Who was there"));
    assert!(!run.has("Templates/Meeting.md"));

    // The app's own again, and the folder's notes begin empty.
    run.row("New daily notes start as");
    while run.in_file().daily_template.is_some() {
        run.does(KeyCode::Left);
    }
    run.manage("Meeting", "Use For");
    run.pick_named("✓ Work");
    run.row("Meeting");
    assert_eq!(run.about(), "Ready-made");
}

#[test]
fn the_folder_of_the_templates_is_not_in_the_sidebar_whatever_it_is_called() {
    let mut run = notes();
    let folders = |run: &Run| -> Vec<String> {
        let rows = run.app.side().into_iter();
        rows.filter_map(|row| match row {
            Side::Place {
                place: Place::Folder(folder),
                ..
            } => Some(folder.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect()
    };
    assert_eq!(folders(&run), ["Inbox", "Daily", "Work"]);
    // Another folder is that of the templates. It goes from the sidebar, and from the page.
    run.go_to(&Place::Folder("Work".into()));
    let settings = Settings {
        templates_folder: "Work".into(),
        ..Settings::default()
    };
    settings.save(&run.notes.data_dir).unwrap();
    run.notes.settings_are(settings.clone());
    run.app.settings_are(settings);
    run.catch_up();
    assert_eq!(run.app.place, Place::All);
    assert_eq!(folders(&run), ["Inbox", "Daily", "Templates"]);
    // What is in it is no longer among the notes, and what was in the other is.
    assert_eq!(run.paths(), ["Templates/Trip.md"]);
}

#[test]
fn a_template_is_found_but_is_not_among_the_notes_nor_a_place_to_move_to() {
    let mut run = Run::new(
        140,
        44,
        &[
            ("Daily/2026-12-24.md", TODAY),
            ("Work/Plan.md", PLAN),
            ("Work/Pay/Wages.md", "# Wages\n"),
            ("Templates/Trip.md", "# {{title}}\n\nA rucksack\n"),
            ("Templates/Work/Visit.md", "# {{title}}\n\nA map\n"),
        ],
    );
    run.go_to(&Place::All);
    let mut listed = run.paths();
    listed.sort();
    assert_eq!(listed, ["Work/Pay/Wages.md", "Work/Plan.md"]);
    let side = run.app.side();
    let count = side.iter().find_map(|row| match row {
        Side::Place {
            place: Place::All,
            count,
            ..
        } => *count,
        _ => None,
    });
    assert_eq!(count, Some(2));
    // With the days among them too it is still not there.
    run.app.settings_are(Settings {
        days_in_all_notes: true,
        ..Settings::default()
    });
    assert_eq!(run.paths().len(), 3);
    // Its name and its words find it, and it opens. The list is without it again after that.
    for (words, found) in [
        ("Trip", "Templates/Trip.md"),
        ("rucksack", "Templates/Trip.md"),
        ("map", "Templates/Work/Visit.md"),
    ] {
        run.keys("/");
        run.keys(words);
        assert_eq!(run.paths(), [found], "{words}");
        run.press(KeyCode::Enter);
        run.press(KeyCode::Enter);
        assert_eq!(run.reading(), Path::new(found), "{words}");
        run.press(KeyCode::Esc);
        run.press(KeyCode::Esc);
        assert_eq!(run.app.place, Place::All, "{words}");
        assert_eq!(run.paths().len(), 3, "{words}");
    }
    run.choose("Plan");
    run.take_from_menu("Move To");
    assert_eq!(run.offered(), ["Notes Folder", "Daily", "  Pay"]);
    run.press(KeyCode::Esc);
    // It opens from Settings, and the list stays as it is.
    run.settings(Pane::Templates);
    run.row("Trip");
    run.does(KeyCode::Enter);
    assert_eq!(run.reading(), Path::new("Templates/Trip.md"));
    assert_eq!(run.app.place, Place::All);
    assert_eq!(run.paths().len(), 3);
}

#[test]
fn a_folder_with_only_templates_in_it_has_no_notes_yet() {
    let mut run = Run::new(120, 24, &[("Templates/Trip.md", "# {{title}}\n")]);
    run.go_to(&Place::All);
    assert!(run.paths().is_empty());
    let screen = run.screen();
    assert!(screen.contains("There are no notes yet"), "{screen}");
}

#[test]
fn settings_is_opened_at_the_templates_from_the_box_and_the_commands() {
    let mut run = notes();
    run.keys("Nmanage");
    let ask = run.press(KeyCode::Enter);
    assert_eq!(ask, Some(Ask::ReadFacts));
    assert_eq!(run.app.panes.as_ref().unwrap().pane, Pane::Templates);
    run.press(KeyCode::Esc);
    run.press(KeyCode::Esc);
    assert!(run.app.panes.is_none());
    run.keys(":manage tem");
    assert_eq!(run.offered()[0], "Manage Templates…");
    assert_eq!(run.press(KeyCode::Enter), Some(Ask::ReadFacts));
    assert_eq!(run.app.panes.as_ref().unwrap().pane, Pane::Templates);
}

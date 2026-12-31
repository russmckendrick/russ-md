//! Tags on a note, and renaming one or taking it out everywhere.

use russmd_core::retag::Retag;
use russmd_core::settings::Settings;

use super::*;

const WORK: &str = "---\ntags: [work, plans]\n---\n# Plan\n\nThe budget. #work\n";

fn notes() -> Run {
    let mut run = Run::new(
        140,
        36,
        &[
            ("Daily/2026-12-24.md", TODAY),
            ("Plan.md", WORK),
            ("Sam.md", "# Sam\n\nCall. #work/clients\n"),
            ("Boiler.md", "# Boiler\n\nServiced in May.\n\n#home\n"),
        ],
    );
    run.app.root = run.notes.root.clone();
    run.keys("3");
    run
}

/// Goes to a tag in the sidebar.
fn on_tag(run: &mut Run, key: &str) {
    run.app.column = Column::Sidebar;
    run.press(KeyCode::Char('g'));
    for _ in 0..40 {
        if run.app.place == Place::Tag(key.to_owned()) {
            break;
        }
        run.press(KeyCode::Char('j'));
    }
    assert_eq!(run.app.place, Place::Tag(key.to_owned()));
    run.screen();
}

#[test]
fn a_tag_is_put_in_a_note_taken_off_and_a_new_one_typed() {
    let mut run = notes();
    run.choose("Boiler");
    run.keys("#");
    // Those most used, in order, with what the note has ticked.
    assert_eq!(
        run.offered(),
        ["✓ #home", "  #plans", "  #work", "  #work/clients"]
    );
    run.keys("pla");
    assert_eq!(run.offered(), ["  #plans", "  #pla"]);
    assert!(run.screen().contains("new tag"));
    run.does(KeyCode::Enter);
    assert!(run.read("Boiler.md").ends_with("\n#home #plans\n"));
    assert_eq!(run.said(), "");
    run.does_control('z');
    assert!(run.read("Boiler.md").ends_with("\n#home\n"));
    assert_eq!(run.said(), "Add Tag: undone");

    // A `#` typed out of habit is not part of the name.
    run.keys("##boiler");
    run.does(KeyCode::Enter);
    assert!(run.read("Boiler.md").ends_with("\n#home #boiler\n"));
    run.choose("Boiler");
    run.take_from_menu("Tags");
    run.pick_named("✓ #home");
    assert!(run.read("Boiler.md").ends_with("\n#boiler\n"));

    // What cannot be a tag says why, and takes nothing.
    run.keys("#two words");
    assert!(run.offered().is_empty());
    assert!(run.screen().contains("A tag can hold letters"));
    run.does(KeyCode::Enter);
    assert!(run.app.picker.is_some());
}

#[test]
fn a_tag_that_would_not_be_one_is_not_put_in() {
    let mut run = notes();
    let open = "# Boiler\n\n```\nnever closed\n";
    fs::write(run.notes.root.join("Boiler.md"), open).unwrap();
    run.scan();
    run.choose("Boiler");
    run.keys("#plans");
    run.does(KeyCode::Enter);
    assert_eq!(run.read("Boiler.md"), open);
    assert_eq!(
        run.said(),
        "The tag was not changed in 1 note. “Boiler” could not be changed without changing more than the tag."
    );
}

#[test]
fn a_tag_is_renamed_everywhere_once_what_changes_has_been_seen() {
    let mut run = notes();
    let mut settings = Settings::default();
    let order = settings.list_orders.entry("tag/work".to_owned());
    order.or_default();
    settings.save(&run.notes.data_dir).unwrap();
    on_tag(&mut run, "work");
    run.keys(".");
    assert_eq!(run.offered(), ["Rename Tag…", "Remove Tag…"]);
    run.press(KeyCode::Esc);
    run.keys("r");
    run.settle(None);
    // The name it has is there, and nothing is done with it.
    let screen = run.screen();
    assert!(screen.contains("Rename “work”"), "{screen}");
    assert!(screen.contains("That is its name now"), "{screen}");
    run.does(KeyCode::Enter);
    assert!(run.app.tag_sheet.is_some());
    for _ in 0..4 {
        run.press(KeyCode::Backspace);
    }
    run.keys("job");
    run.settle(None);
    let screen = run.screen();
    for there in [
        "2 notes change, 1 of them in their front matter. #work/clients",
        "− tags: [work, plans]",
        "+ tags: [job, plans]",
        "+ Call. #job/clients",
        "↩ Rename in 2 Notes",
    ] {
        assert!(screen.contains(there), "{there}: {screen}");
    }
    run.does(KeyCode::Enter);
    assert!(run.app.tag_sheet.is_none());
    assert_eq!(
        run.read("Plan.md"),
        WORK.replace("[work", "[job").replace("#work", "#job")
    );
    assert!(run.read("Sam.md").contains("#job/clients"));
    // It is still the one that is chosen, under its name now, and so is the order that was
    // chosen for it in the app.
    assert_eq!(run.app.place, Place::Tag("job".to_owned()));
    let retag = Retag::rename("work", "job").unwrap();
    run.notes.order_follows(&retag, &run.index()).unwrap();
    run.notes.board_follows(&retag, &run.index()).unwrap();
    let now = Settings::load(&run.notes.data_dir).unwrap();
    let ordered: Vec<&String> = now.list_orders.keys().collect();
    assert_eq!(ordered, ["tag/job"]);

    run.does_control('z');
    assert_eq!(run.read("Plan.md"), WORK);
    assert_eq!(run.app.place, Place::Tag("work".to_owned()));
    assert_eq!(run.said(), "Rename Tag: undone");
}

#[test]
fn a_tag_is_taken_out_with_those_under_it_and_two_become_one() {
    let mut run = notes();
    on_tag(&mut run, "work");
    run.take_from_menu("Remove Tag…");
    let screen = run.screen();
    assert!(screen.contains("Remove “work”"), "{screen}");
    assert!(screen.contains("#work/clients is under it and"), "{screen}");
    // It has nothing to type in, and a letter does nothing.
    run.keys("x");
    run.does(KeyCode::Enter);
    assert_eq!(
        run.read("Plan.md"),
        "---\ntags: [plans]\n---\n# Plan\n\nThe budget.\n"
    );
    assert!(!run.read("Sam.md").contains('#') || !run.read("Sam.md").contains("#work"));
    // The tag has gone, and so has its place.
    assert_eq!(run.app.place, Place::All);
    run.does_control('z');
    assert_eq!(run.read("Plan.md"), WORK);

    on_tag(&mut run, "home");
    run.keys(":rename tag");
    run.does(KeyCode::Enter);
    run.keys("s");
    for _ in 0..5 {
        run.press(KeyCode::Backspace);
    }
    run.keys("plans");
    run.settle(None);
    assert!(
        run.screen()
            .contains("There is already a #plans. The two become one.")
    );
    // With a name typed, a click beside the sheet loses nothing.
    run.mouse_down(1, 1);
    assert!(run.app.tag_sheet.is_some());
    let button = run.place("Rename in 1 Note");
    let ask = run.mouse_down(button.x, button.y);
    run.settle(ask);
    assert!(run.read("Boiler.md").ends_with("\n#plans\n"));
}

#[test]
fn a_note_that_has_changed_since_keeps_its_tag_and_is_named() {
    let mut run = notes();
    on_tag(&mut run, "work");
    run.keys("r");
    run.keys("s");
    run.settle(None);
    let newer = "# Sam\n\nCall him today. #work/clients\n";
    fs::write(run.notes.root.join("Sam.md"), newer).unwrap();
    run.does(KeyCode::Enter);
    assert!(run.read("Plan.md").contains("#works"));
    assert_eq!(run.read("Sam.md"), newer);
    let said = "1 file was left as it was. “Sam” has changed since.";
    assert_eq!(run.said(), said);
}

#[test]
fn the_sheet_fits_every_window_and_goes_through_a_long_list() {
    let long: Vec<(String, String)> = (0..60)
        .map(|at| {
            (
                format!("Note {at:02}.md"),
                format!("# Note {at:02}\n\nOne #work\n"),
            )
        })
        .collect();
    let files: Vec<(&str, &str)> = long.iter().map(|(rel, text)| (&**rel, &**text)).collect();
    for (width, height) in [(24, 6), (40, 12), (72, 20), (140, 36)] {
        let mut run = Run::new(width, height, &files);
        run.app.root = run.notes.root.clone();
        on_tag(&mut run, "work");
        run.keys("r");
        run.keys("ing");
        run.settle(None);
        let first = run.screen();
        let place = |run: &Run| {
            let open = run.app.tag_sheet.as_ref().unwrap();
            (open.top, open.lines)
        };
        for _ in 0..200 {
            run.press(KeyCode::PageDown);
        }
        let (top, (all, fit)) = place(&run);
        if height >= 20 {
            assert_ne!(run.screen(), first);
            assert_eq!((top + fit, all), (all, 60 * 4 - 1));
        }
        run.press(KeyCode::PageUp);
        assert!(place(&run).0 <= top);
        run.press(KeyCode::Esc);
        assert!(run.app.tag_sheet.is_none());
    }
}

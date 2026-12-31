//! Making links of the places that name a note.

use russmd_core::layout::InfoTab;

use super::*;

const ROOMS: &str = "# Rooms\n\n- [ ] Ask whether the project kickoff can have the big room\n\n| What |\n| --- |\n| Kick |\n";
const FOOTBALL: &str = "# Football\n\nKick off is at three. We kick the ball.\n";

fn notes() -> Run {
    let mut run = Run::new(
        140,
        36,
        &[
            ("Daily/2026-12-24.md", TODAY),
            (
                "Project kickoff.md",
                "---\naliases: [Kick]\n---\n# Project kickoff\n\nThe first one.\n",
            ),
            ("Work/Rooms.md", ROOMS),
            ("Football.md", FOOTBALL),
            (
                "Linked.md",
                "# Linked\n\n[[Project kickoff]] is a project kickoff.\n",
            ),
        ],
    );
    run.app.root = run.notes.root.clone();
    run.keys("3");
    run
}

#[test]
fn what_names_a_note_is_counted_shown_and_linked_but_for_what_is_unticked() {
    let mut run = notes();
    run.choose("Project kickoff");
    run.keys("i");
    while run.app.info.as_ref().unwrap().tab != InfoTab::Links {
        run.press(KeyCode::Right);
    }
    let screen = run.screen();
    assert!(screen.contains("3 mentions"), "{screen}");
    run.press(KeyCode::Esc);
    run.take_from_menu("Link Mentions…");
    run.settle(None);
    let screen = run.screen();
    for there in [
        "Link Mentions of “Project kickoff”",
        "It is named in 3 places in 2 notes that have no link to it.",
        "Rooms  Work",
        "☑ - [ ] Ask whether the project kickoff can",
        "☑ | Kick |",
        "☑ Kick off is at three.",
        "a Untick All",
        "↩ Link 3 Mentions",
    ] {
        assert!(screen.contains(there), "no {there} in {screen}");
    }
    assert!(!screen.contains("is a project kickoff"), "{screen}");

    // The football is something else.
    let sheet = &run.app.mentions.as_ref().unwrap().sheet;
    let first = sheet.rows().into_iter().find_map(|row| match row {
        russmd_core::mentions::Row::Note(note) => Some(note.title.clone()),
        russmd_core::mentions::Row::Place(..) => None,
    });
    if first.as_deref() == Some("Rooms") {
        run.keys("G");
    }
    run.keys(" ");
    let screen = run.screen();
    assert!(screen.contains("☐ Kick off is at three."), "{screen}");
    assert!(screen.contains("↩ Link 2 Mentions"), "{screen}");
    run.does(KeyCode::Enter);
    assert!(run.app.mentions.is_none());
    assert_eq!(
        run.read("Work/Rooms.md"),
        "# Rooms\n\n- [ ] Ask whether the [[project kickoff]] can have the big room\n\n| What |\n| --- |\n| [[Project kickoff\\|Kick]] |\n"
    );
    assert_eq!(run.read("Football.md"), FOOTBALL);
    assert_eq!(run.said(), "");

    run.does_control('z');
    assert_eq!(run.read("Work/Rooms.md"), ROOMS);
    assert_eq!(run.said(), "Link Mentions: undone");
}

#[test]
fn nothing_is_linked_with_no_tick_and_nothing_is_found_where_there_is_nothing() {
    let mut run = notes();
    run.choose("Project kickoff");
    run.take_from_menu("Link Mentions…");
    run.settle(None);
    run.keys("a");
    assert!(run.screen().contains("a Tick All"));
    run.does(KeyCode::Enter);
    assert!(run.app.mentions.is_some());
    run.press(KeyCode::Esc);
    assert!(run.app.mentions.is_none());
    assert_eq!(run.read("Work/Rooms.md"), ROOMS);

    run.choose("Linked");
    run.take_from_menu("Link Mentions…");
    run.settle(None);
    assert!(run.screen().contains("No note names it without a link"));
}

#[test]
fn a_note_that_has_changed_since_is_left_as_it_is() {
    let mut run = notes();
    run.choose("Project kickoff");
    run.take_from_menu("Link Mentions…");
    run.settle(None);
    let newer = "# Football\n\nKick off is at four.\n";
    fs::write(run.notes.root.join("Football.md"), newer).unwrap();
    run.does(KeyCode::Enter);
    assert_eq!(run.read("Football.md"), newer);
    assert!(run.read("Work/Rooms.md").contains("[[project kickoff]]"));
    let said = "1 file was left as it was. “Football” has changed since.";
    assert_eq!(run.said(), said);
}

#[test]
fn the_sheet_fits_every_window_and_keeps_the_chosen_line_in_view() {
    let long: Vec<(String, String)> = (0..40)
        .map(|at| {
            let text = format!("# Note {at:02}\n\nThe project kickoff, line {at:02}.\n");
            (format!("Note {at:02}.md"), text)
        })
        .collect();
    let mut files: Vec<(&str, &str)> = long.iter().map(|(rel, text)| (&**rel, &**text)).collect();
    files.push(("Project kickoff.md", "# Project kickoff\n"));
    for (width, height) in [(24, 6), (40, 12), (72, 20), (140, 36)] {
        let mut run = Run::new(width, height, &files);
        run.app.root = run.notes.root.clone();
        run.app.open_mentions("Project kickoff.md".into());
        run.settle(None);
        run.screen();
        run.keys("G");
        assert_eq!(run.app.mentions.as_ref().unwrap().sheet.at, 39);
        let screen = run.screen();
        let open = run.app.mentions.as_ref().unwrap();
        if height >= 20 {
            assert!(screen.contains("↩ Link 40 Mentions"), "{screen}");
            assert_eq!(open.top + open.lines.1, open.lines.0);
        }
        run.press(KeyCode::Home);
        run.screen();
        assert_eq!(run.app.mentions.as_ref().unwrap().top, 0);
        run.press(KeyCode::Esc);
        assert!(run.app.mentions.is_none());
    }
}

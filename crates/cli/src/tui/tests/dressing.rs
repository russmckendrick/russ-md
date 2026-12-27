//! How the page is dressed: its tones, its groups, and what is at its edges.

use std::time::{Duration, SystemTime};

use ratatui::layout::Position;
use ratatui::style::Color;
use russmd_core::folders::Details;

use super::*;

impl Run {
    /// The first cell from which the screen says `words`, in the furthest left column.
    pub(super) fn place(&mut self, words: &str) -> Position {
        let screen = self.screen();
        let found = screen.lines().enumerate().filter_map(|(row, line)| {
            let column = line[..line.find(words)?].chars().count();
            Some((column, row))
        });
        let (column, row) = found.min().unwrap_or_else(|| panic!("{words}: {screen}"));
        Position::new(column.try_into().unwrap(), row.try_into().unwrap())
    }

    fn ground(&self, column: u16, row: u16) -> Color {
        self.terminal.backend().buffer()[(column, row)].bg
    }

    fn changed(&self, rel: &str, days_ago: u64) {
        let file = fs::File::options()
            .write(true)
            .open(self.notes.root.join(rel))
            .unwrap();
        // Noon on the day the clock of these tests says, less that many.
        let noon = Clock::starting_at("2026-12-24T12:00:00").unwrap().seconds();
        let noon = SystemTime::UNIX_EPOCH + Duration::from_secs(noon.try_into().unwrap());
        file.set_modified(noon - Duration::from_secs(days_ago * 86_400))
            .unwrap();
    }
}

#[test]
fn each_column_has_a_tone_and_lines_do_it_where_there_is_none() {
    let mut run = Run::new(140, 30, &filed());
    let screen = run.screen();
    let (sidebar, list, sheet) = (run.ground(1, 25), run.ground(40, 25), run.ground(130, 25));
    assert!(sidebar != list && list != sheet && sidebar != sheet);
    assert_eq!(run.ground(130, 29), sidebar);
    // The one line down the page is at the edge of the sheet.
    let row = screen.lines().nth(25).unwrap();
    assert_eq!(row.matches('│').count(), 1, "{screen}");

    run.app.restyle(Look::plain());
    let screen = run.screen();
    let row = screen.lines().nth(25).unwrap();
    assert_eq!(row.matches('│').count(), 2, "{screen}");
    assert!(screen.lines().nth(28).unwrap().contains('┴'), "{screen}");
}

#[test]
fn the_chosen_note_has_the_accent_and_the_chosen_place_does_not() {
    let mut run = Run::new(140, 30, &filed());
    run.keys("3");
    let place = run.place("All notes");
    let title = run.app.hits[run.app.hit].title.clone();
    let field = run.place("Search");
    let note = run.place(&title);
    let tokens = ThemeTokens::pro_light(Accent::default());
    let tint = tokens.derived();
    let laid = |over: russmd_core::colour::Rgba, under: russmd_core::colour::Rgb| {
        let mixed = over.rgb.mix(under, over.alpha);
        Color::Rgb(mixed.r, mixed.g, mixed.b)
    };
    assert_eq!(
        run.ground(place.x, place.y),
        laid(tint.selection, tokens.panel)
    );
    assert_eq!(
        run.ground(note.x, note.y),
        laid(tint.selected_note, tokens.list_panel())
    );
    assert_eq!(
        run.ground(field.x, field.y),
        laid(tint.field, tokens.list_panel())
    );
}

#[test]
fn notes_are_parted_by_when_they_were_changed_and_days_by_month() {
    let mut files = filed();
    files.push(("Daily/2026-11-30.md", "# Monday 30 November 2026\n"));
    let mut run = Run::new(140, 50, &files);
    for (rel, days) in [
        ("Work/Plan.md", 0),
        ("Home/Boiler.md", 1),
        ("Inbox/Idea.md", 3),
        ("Work/Clients/Acme.md", 40),
        ("Daily/2026-12-24.md", 41),
        ("Daily/2026-12-20.md", 42),
        ("Daily/2026-11-30.md", 43),
    ] {
        run.changed(rel, days);
    }
    run.scan();
    run.keys("3");
    let groups: Vec<_> = run
        .app
        .hits
        .iter()
        .filter_map(|hit| hit.group.clone())
        .collect();
    assert_eq!(
        groups,
        ["Today", "Yesterday", "Previous 7 days", "November 2026"]
    );
    let when: Vec<&str> = run.app.hits.iter().map(|hit| hit.when.as_str()).collect();
    assert_eq!(when[2..4], ["Mon", "14 Nov"]);
    assert!(run.screen().contains("Previous 7 days"));
    // Results are in order of how well they match, and so have none.
    run.keys("/a");
    assert!(run.app.hits.iter().all(|hit| hit.group.is_none()));

    run.press(KeyCode::Esc);
    run.keys("1");
    let groups: Vec<_> = run
        .app
        .hits
        .iter()
        .filter_map(|hit| hit.group.clone())
        .collect();
    assert_eq!(groups, ["December 2026", "November 2026"]);
    assert_eq!(run.app.hits[0].when, "Today");
}

#[test]
fn a_place_is_come_back_to_at_the_note_that_was_read() {
    let mut run = Run::new(140, 30, &filed());
    run.keys("3jj");
    let read = run.app.shown.as_ref().unwrap().rel.clone();
    run.keys("23");
    assert_eq!(run.app.shown.as_ref().unwrap().rel, read);
    // A search begins at its best match, and leaves no mark on the place.
    run.keys("/budget");
    run.press(KeyCode::Enter);
    assert_eq!(run.app.hit, 0);
    run.keys("23");
    assert_eq!(run.app.shown.as_ref().unwrap().rel, read);
    // Today is always today.
    run.keys("1[21");
    assert_eq!(
        run.app.shown.as_ref().unwrap().rel,
        Path::new("Daily/2026-12-24.md")
    );
}

#[test]
fn todos_with_a_day_come_first_by_how_soon_it_is() {
    let plan = "# Plan\n\n- [ ] Later due:2027-01-20\n- [ ] Whenever\n- [ ] A todo with a name too long to be beside its day due:2026-12-20\n- [ ] Now due:2026-12-24 at:15:30\n- [ ] Again due:2026-12-25 every:week\n- [x] Gone due:2026-12-01\n";
    let mut run = Run::new(140, 30, &[("Work/Plan.md", plan)]);
    run.keys("2");
    let screen = run.screen();
    let listed: Vec<&str> = run
        .app
        .rows
        .iter()
        .filter_map(|row| match row {
            app::Row::Head { title, .. } => Some(title.as_str()),
            app::Row::Item { item, .. } => Some(item.shown.as_str()),
            app::Row::From(_) | app::Row::Gap => None,
        })
        .collect();
    assert_eq!(
        listed,
        [
            "Overdue",
            "A todo with a name too long to be beside its day",
            "Due today",
            "Now",
            "Upcoming",
            "Again",
            "Later",
            "Plan",
            "Whenever",
        ]
    );
    assert!(screen.contains("↻ Tomorrow"), "{screen}");
    assert!(screen.contains("too long to be bes"), "{screen}");
    assert_eq!(screen.matches("☐ Later").count(), 2, "{screen}");
    // Moving goes from one todo to the next, over the names of their notes, and one that is
    // ticked stays where it is.
    run.keys("j");
    let ask = run.press(KeyCode::Char(' '));
    run.carry_out(ask);
    assert!(run.read("Work/Plan.md").contains("- [x] Now"));
    let screen = run.screen();
    let ticked = screen.find("☑ Now").unwrap();
    assert!(ticked > screen.find("Due today").unwrap(), "{screen}");
    assert!(ticked < screen.find("Upcoming").unwrap(), "{screen}");
    // The name of its note is part of it.
    let row = run.place("☐ Later");
    run.mouse_down(row.x + 3, row.y + 1);
    assert!(matches!(
        &run.app.rows[run.app.row],
        app::Row::Item { item, .. } if item.shown == "Later"
    ));
}

#[test]
fn a_folder_has_the_colour_it_has_in_the_app() {
    let mut run = Run::new(140, 30, &filed());
    let mark = run.place("■ Home");
    let colour = |run: &Run| run.terminal.backend().buffer()[(mark.x, mark.y)].fg;
    let usual = colour(&run);
    let mut folders = Folders::default();
    let plum = Details::default().coloured(Some(Accent::Plum));
    folders.set(&run.notes.root, Path::new("Home"), plum);
    folders.save(&run.notes.data_dir).unwrap();
    run.app.root.clone_from(&run.notes.root);
    run.app.folders = run.notes.folders();
    run.screen();
    assert_ne!(colour(&run), usual);
}

#[test]
fn a_click_on_the_field_begins_a_search() {
    let mut run = Run::new(140, 30, &filed());
    let field = run.place("Search");
    run.mouse_down(field.x + 4, field.y);
    assert!(run.app.searching);
    run.keys("budget");
    assert!(run.screen().contains("/ budget"));
    assert_eq!(run.app.matched, 1);
}

#[test]
fn the_page_is_in_the_middle_of_a_wide_pane() {
    let mut run = Run::new(240, 30, &sample());
    let edge = run
        .screen()
        .lines()
        .nth(1)
        .and_then(|line| line.chars().position(|mark| mark == '├'))
        .unwrap();
    run.keys("z");
    let alone = run.screen();
    let text = |screen: &str| {
        let mut lines = screen.lines().rev();
        let line = lines.find(|line| line.contains("Quiet morning."));
        let line = line.unwrap();
        line[..line.find("Quiet").unwrap()].chars().count()
    };
    assert_eq!(text(&alone), (240 - 88) / 2);
    run.keys("z");
    let beside = run.screen();
    assert!(text(&beside) > edge + 10, "{beside}");
}

#[test]
fn the_keys_at_the_foot_are_whole_and_the_help_fits_a_wide_window() {
    let mut run = Run::new(50, 20, &sample());
    let screen = run.screen();
    let foot = screen.lines().last().unwrap();
    assert!(foot.ends_with("? keys   q quit"), "{foot}");
    assert!(foot.contains("t todo   "), "{foot}");
    let mut run = Run::new(130, 36, &sample());
    run.keys("?");
    let screen = run.screen();
    assert!(!screen.contains("for the rest"), "{screen}");
    for there in [
        "╭",
        "Another column",
        "your own editor, $EDITOR",
        "While typing",
    ] {
        assert!(screen.contains(there), "{there}: {screen}");
    }
}

#[test]
fn what_was_found_is_marked_on_the_chosen_row_and_a_title_has_its_place_under_it() {
    let mut run = Run::new(140, 30, &filed());
    run.keys("/boiler");
    run.press(KeyCode::Enter);
    let title = run.place("Boiler");
    let screen = run.screen();
    let under = screen.lines().nth(usize::from(title.y) + 1).unwrap();
    assert!(under.contains("Home · Serviced in May."), "{screen}");
    let found = run.app.look.found.bg;
    assert_eq!(Some(run.ground(title.x, title.y)), found);
    assert_ne!(Some(run.ground(title.x + 10, title.y)), found);
}

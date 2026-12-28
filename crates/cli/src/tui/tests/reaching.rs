//! Links, boxes, days, templates, saved pages and the mouse.

use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

use russmd_core::folders::Details;

use super::*;

const HOST: &str = "# Host\n\nSee [[Plan#Costs|the plan]], [the web](https://example.com/a) and [[Nowhere]].\n\n- [ ] Ring Sam due:2026-12-24\n- [ ] Water it\n";

fn linked() -> Vec<(&'static str, &'static str)> {
    vec![
        ("Daily/2026-12-24.md", TODAY),
        ("Host.md", HOST),
        (
            "Work/Plan.md",
            "# Plan\n\nSee [[Host]].\n\n## Costs\n\nNot much.\n",
        ),
        (
            "Work/Other.md",
            "# Other\n\nBack to [the host](../Host.md).\n\nAnd [[Host]] again, [[host]].\n",
        ),
    ]
}

impl Run {
    fn on(width: u16, files: &[(&str, &str)], rel: &str) -> Run {
        let mut run = Run::new(width, 24, files);
        run.keys("3");
        while run.reading() != Path::new(rel) {
            run.keys("j");
        }
        run.press(KeyCode::Enter);
        run
    }

    pub(super) fn reading(&self) -> PathBuf {
        self.app.shown.as_ref().unwrap().rel.clone()
    }

    fn mouse(&mut self, kind: MouseEventKind, column: u16, row: u16) -> Option<Ask> {
        self.app.mouse(MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        })
    }

    pub(super) fn mouse_down(&mut self, column: u16, row: u16) -> Option<Ask> {
        self.mouse(MouseEventKind::Down(MouseButton::Left), column, row)
    }

    /// Clicks on the first place the screen says `words`, in the furthest column.
    fn click(&mut self, words: &str) -> Option<Ask> {
        let screen = self.screen();
        let (row, column) = screen
            .lines()
            .enumerate()
            .filter_map(|(row, line)| Some((row, line[..line.rfind(words)?].chars().count())))
            .max_by_key(|(row, column)| (*column, std::cmp::Reverse(*row)))
            .unwrap_or_else(|| panic!("{words}: {screen}"));
        let at = |cell: usize| u16::try_from(cell).unwrap();
        self.mouse(MouseEventKind::Down(MouseButton::Left), at(column), at(row))
    }
}

#[test]
fn a_link_is_followed_and_gone_back_from() {
    let mut run = Run::on(140, &linked(), "Host.md");
    assert_eq!(run.press(KeyCode::Tab), None);
    let screen = run.screen();
    assert!(screen.contains("↩ follow"), "{screen}");
    run.press(KeyCode::Enter);
    assert_eq!(run.reading(), Path::new("Work/Plan.md"));
    assert!(run.screen().contains("Not much."));
    // The list has not moved, and reading the folder again does not go back.
    assert_eq!(run.app.hits[run.app.hit].rel, Path::new("Host.md"));
    run.scan();
    assert_eq!(run.reading(), Path::new("Work/Plan.md"));
    // On from there, and back by each.
    run.press(KeyCode::Tab);
    run.press(KeyCode::Enter);
    assert_eq!(run.reading(), Path::new("Host.md"));
    run.press(KeyCode::Esc);
    assert_eq!(run.reading(), Path::new("Work/Plan.md"));
    run.press(KeyCode::Esc);
    assert_eq!(run.reading(), Path::new("Host.md"));
    assert_eq!(run.app.column, Column::Note);
    run.press(KeyCode::Esc);
    assert_eq!(run.app.column, Column::List);
}

#[test]
fn another_row_or_place_leaves_the_notes_links_were_followed_to() {
    let mut run = Run::on(140, &linked(), "Host.md");
    run.press(KeyCode::Tab);
    run.press(KeyCode::Enter);
    run.keys("3");
    assert_eq!(run.reading(), Path::new("Host.md"));
    // The link that was followed is still the one that is chosen.
    run.press(KeyCode::Enter);
    run.press(KeyCode::Enter);
    assert!(run.app.is_visiting());
    run.keys("1");
    assert_eq!(run.reading(), Path::new("Daily/2026-12-24.md"));
    assert!(!run.app.is_visiting());
}

#[test]
fn a_note_that_goes_while_it_is_visited_is_gone_back_from() {
    let mut run = Run::on(140, &linked(), "Host.md");
    run.press(KeyCode::Tab);
    run.press(KeyCode::Enter);
    fs::remove_file(run.notes.root.join("Work/Plan.md")).unwrap();
    run.scan();
    assert_eq!(run.reading(), Path::new("Host.md"));
    assert!(run.screen().contains("no longer there"));
}

#[test]
fn a_web_link_opens_and_one_to_no_note_makes_it_when_asked_twice() {
    let mut run = Run::on(140, &linked(), "Host.md");
    run.press(KeyCode::Tab);
    run.press(KeyCode::Tab);
    assert_eq!(
        run.press(KeyCode::Enter),
        Some(Ask::Open("https://example.com/a".to_owned()))
    );
    run.press(KeyCode::Tab);
    assert_eq!(run.press(KeyCode::Enter), None);
    assert!(run.screen().contains("There is no note called “Nowhere”"));
    // Anything else in between and it has to be asked for again.
    run.keys("j");
    assert_eq!(run.press(KeyCode::Enter), None);
    let ask = run.press(KeyCode::Enter);
    run.carry_out(ask);
    assert_eq!(run.read("Nowhere.md"), "# Nowhere\n\n");
    assert_eq!(run.reading(), Path::new("Nowhere.md"));
    run.press(KeyCode::Esc);
    assert_eq!(run.reading(), Path::new("Host.md"));
}

#[test]
fn tab_goes_past_the_last_link_to_the_next_column() {
    let mut run = Run::on(140, &linked(), "Host.md");
    for _ in 0..5 {
        run.press(KeyCode::Tab);
        assert_eq!(run.app.column, Column::Note);
    }
    run.press(KeyCode::Tab);
    assert_eq!(run.app.column, Column::Sidebar);
    run.press(KeyCode::BackTab);
    run.press(KeyCode::BackTab);
    assert!(run.app.chosen_box_text().contains("Water it"));
}

impl App {
    fn chosen_box_text(&self) -> String {
        match self.chosen_mark().map(|mark| &mark.goes) {
            Some(crate::render::Goes::Box(at)) => {
                let rel = &self.shown.as_ref().unwrap().rel;
                let text = self.found.as_ref().unwrap().index.text(rel).unwrap();
                text[*at..].lines().next().unwrap().to_owned()
            }
            other => format!("{other:?}"),
        }
    }
}

#[test]
fn a_link_far_down_is_brought_into_view() {
    let long = format!(
        "# Long\n\n{}[[Plan]]\n\n{}",
        "Words.\n\n".repeat(60),
        "More.\n\n".repeat(60)
    );
    let mut files = linked();
    files.push(("Long.md", &long));
    let mut run = Run::on(140, &files, "Long.md");
    run.press(KeyCode::Tab);
    assert!(run.app.chosen_mark().is_some());
    assert!(run.screen().contains("Plan"));
    // Out of view it is not what a key acts on.
    run.keys("G");
    run.screen();
    assert!(run.app.chosen_mark().is_none());
    assert_eq!(run.press(KeyCode::Enter), None);
    assert_eq!(run.reading(), Path::new("Long.md"));
}

#[test]
fn what_links_here_is_listed_once_a_note_and_left_again() {
    let mut run = Run::on(140, &linked(), "Host.md");
    run.keys("L");
    let screen = run.screen();
    assert!(screen.contains("Links to Host"), "{screen}");
    assert!(screen.contains("2 notes"), "{screen}");
    assert_eq!(run.app.column, Column::List);
    run.press(KeyCode::Esc);
    assert_eq!(run.app.place, Place::All);
    assert_eq!(run.app.column, Column::Note);
    assert_eq!(run.reading(), Path::new("Host.md"));
    // Nothing links to today's.
    run.keys("1L");
    assert!(run.screen().contains("No other note links to this one"));
    assert_eq!(run.app.place, Place::Today);
}

#[test]
fn what_links_here_goes_back_to_a_note_a_link_was_followed_to() {
    let mut run = Run::on(140, &linked(), "Host.md");
    run.press(KeyCode::Tab);
    run.press(KeyCode::Enter);
    run.keys("L");
    assert!(run.screen().contains("Links to Plan"));
    run.press(KeyCode::Esc);
    assert_eq!(run.reading(), Path::new("Work/Plan.md"));
    run.press(KeyCode::Esc);
    assert_eq!(run.reading(), Path::new("Host.md"));
}

#[test]
fn a_box_is_ticked_in_the_note() {
    let mut run = Run::on(140, &linked(), "Host.md");
    for _ in 0..5 {
        run.press(KeyCode::Tab);
    }
    let ask = run.press(KeyCode::Char(' '));
    run.carry_out(ask);
    assert!(run.read("Host.md").ends_with("- [x] Water it\n"));
    let ask = run.press(KeyCode::Char('x'));
    run.carry_out(ask);
    assert_eq!(run.read("Host.md"), HOST);
}

#[test]
fn a_box_in_a_note_that_is_shown_in_another_is_not_ticked_there() {
    let files = [
        ("Host.md", "# Host\n\n![[Plan]]\n\n- [ ] Mine\n"),
        ("Plan.md", "# Plan\n\n- [ ] Theirs\n"),
    ];
    let mut run = Run::on(140, &files, "Host.md");
    let screen = run.screen();
    assert!(screen.contains("☐ Theirs"), "{screen}");
    // The first is the title of the note that is shown, which leads to it.
    run.press(KeyCode::Tab);
    run.press(KeyCode::Tab);
    assert!(run.app.chosen_box_text().contains("Mine"));
    let ask = run.press(KeyCode::Char(' '));
    run.carry_out(ask);
    assert!(run.read("Host.md").contains("- [x] Mine"));
    assert_eq!(run.click("☐ Theirs"), None);
    assert!(run.read("Plan.md").contains("- [ ] Theirs"));
}

#[test]
fn the_day_of_a_todo_is_changed_from_the_list_and_from_the_note() {
    let mut run = Run::new(140, 24, &linked());
    run.keys("2");
    while !matches!(&run.app.rows[run.app.row], app::Row::Item { item, .. } if item.shown == "Ring Sam")
    {
        run.keys("j");
    }
    run.keys("d");
    let screen = run.screen();
    for there in ["Today", "Tomorrow", "In a Week", "No due date", "now"] {
        assert!(screen.contains(there), "{there}: {screen}");
    }
    run.keys("mon");
    let ask = run.press(KeyCode::Enter);
    run.carry_out(ask);
    assert!(run.read("Host.md").contains("Ring Sam due:2026-12-28"));
    // The same todo is still the one that is chosen.
    run.keys("dnone");
    let ask = run.press(KeyCode::Enter);
    run.carry_out(ask);
    assert_eq!(run.read("Host.md"), HOST.replace(" due:2026-12-24", ""));

    let mut run = Run::on(140, &linked(), "Host.md");
    run.keys("d");
    assert!(run.screen().contains("Which todo?"));
    for _ in 0..5 {
        run.press(KeyCode::Tab);
    }
    run.keys("d2027-01-31");
    let ask = run.press(KeyCode::Enter);
    run.carry_out(ask);
    assert!(run.read("Host.md").contains("Water it due:2027-01-31"));
    // What is no day keeps the box open, and esc changes nothing.
    run.keys("dzzz");
    assert!(run.screen().contains("That is not a day"));
    assert_eq!(run.press(KeyCode::Enter), None);
    assert!(run.app.picker.is_some());
    run.press(KeyCode::Esc);
    assert!(run.app.picker.is_none());
}

#[test]
fn a_note_is_made_from_a_template_in_the_folder_that_is_chosen() {
    let mut files = linked();
    files.extend([
        ("Templates/Meeting.md", "# Meeting {{date}}\n\n## Notes\n\n"),
        ("Templates/Trip.md", "# Trip\n"),
    ]);
    let mut run = Run::new(140, 30, &files);
    run.keys("hh");
    while run.app.place != Place::Folder("Work".into()) {
        run.keys("j");
    }
    run.keys("N");
    let screen = run.screen();
    assert!(screen.contains("New note in Work "), "{screen}");
    assert!(screen.contains("Meeting") && screen.contains("Trip"));
    run.keys("mee");
    let ask = run.press(KeyCode::Enter);
    run.carry_out(ask);
    let made = run.reading();
    assert!(made.starts_with("Work"), "{made:?}");
    assert!(run.read(&made.to_string_lossy()).contains("## Notes"));
    assert!(run.screen().contains("Press e to write in it"));
    // From anywhere else it goes in the Inbox.
    run.keys("1N");
    assert!(run.screen().contains("New note in the Inbox"));
}

#[test]
fn a_ready_made_template_is_there_without_being_added() {
    let mut run = Run::new(140, 30, &linked());
    run.keys("3N");
    let screen = run.screen();
    for name in ["Empty note", "Meeting", "Book notes", "New Template"] {
        assert!(screen.contains(name), "{name}: {screen}");
    }
    // The first that is more than an empty note is chosen.
    let ask = run.press(KeyCode::Enter);
    run.carry_out(ask);
    let made = run.reading();
    assert!(made.starts_with("Inbox"), "{made:?}");
    assert!(!run.notes.root.join("Templates").exists());

    // An empty note is given its title at the foot.
    run.keys("Nempty");
    assert_eq!(run.press(KeyCode::Enter), None);
    assert!(run.screen().contains("New note in the Inbox"));
    run.keys("Budget");
    let ask = run.press(KeyCode::Enter);
    run.carry_out(ask);
    assert_eq!(run.read("Inbox/Budget.md"), "# Budget\n");
    assert_eq!(run.reading(), Path::new("Inbox/Budget.md"));
}

#[test]
fn templates_are_made_from_the_box() {
    let mut run = Run::new(140, 30, &linked());
    run.keys("/costs");
    run.press(KeyCode::Enter);
    assert_eq!(run.reading(), Path::new("Work/Plan.md"));
    run.keys("Nsave as");
    assert!(run.screen().contains("Plan"));
    let ask = run.press(KeyCode::Enter);
    assert_eq!(ask, Some(Ask::SaveAsTemplate("Work/Plan.md".into())));
    run.carry_out(ask);
    assert!(run.read("Templates/Plan.md").starts_with("# {{title}}"));

    run.keys("Nnew temp");
    assert_eq!(run.press(KeyCode::Enter), None);
    assert!(run.screen().contains("New template"));
    run.keys("Trip");
    let ask = run.press(KeyCode::Enter);
    run.carry_out(ask);
    assert_eq!(run.read("Templates/Trip.md"), "# {{title}}\n\n");
}

#[test]
fn a_note_begins_as_its_folder_says() {
    let mut files = linked();
    files.push((
        "Templates/Job.md",
        "# {{title}}\n\nBegun {{date}}\n\n## Next\n",
    ));
    let mut run = Run::new(140, 30, &files);
    let folder = Path::new("Work");
    let details = Details::default().begun_from(Some("Templates/Job.md".into()));
    let mut folders = Folders::default();
    folders.set(&run.notes.root, folder, details);
    folders.save(&run.notes.data_dir).unwrap();
    run.app.folders = run.notes.folders();
    run.app.root.clone_from(&run.notes.root);
    run.keys("hh");
    while run.app.place != Place::Folder("Work".into()) {
        run.keys("j");
    }
    run.keys("n");
    assert!(run.screen().contains("New note in Work"));
    run.keys("Paint the shed");
    let ask = run.press(KeyCode::Enter);
    run.carry_out(ask);
    assert_eq!(
        run.read("Work/Paint the shed.md"),
        "# Paint the shed\n\nBegun 2026-12-24\n\n## Next\n"
    );
}

#[test]
fn a_page_is_saved_once_with_what_was_said_of_it() {
    let mut run = Run::new(140, 24, &linked());
    run.keys("u");
    run.app.paste("https://example.com/a read this");
    let ask = run.press(KeyCode::Enter).unwrap();
    let told = perform(&run.notes, &run.index(), ask.clone());
    let Told::Saved { rel, address } = &told else {
        panic!("it was not saved");
    };
    assert_eq!(address, "https://example.com/a");
    let text = run.read(&rel.to_string_lossy());
    assert!(text.contains("read this"), "{text}");
    run.app.told(told);
    run.scan();
    assert!(run.screen().contains("Asking the page"));
    run.keys("4");
    assert_eq!(run.app.hits.len(), 1);
    assert!(matches!(
        perform(&run.notes, &run.index(), ask),
        Told::Did(Some(said)) if said.contains("saved already")
    ));
    assert!(matches!(
        perform(
            &run.notes,
            &run.index(),
            Ask::SavePage {
                folder: None,
                text: "no address".to_owned()
            }
        ),
        Told::Failed(_)
    ));
}

#[test]
fn a_click_chooses_opens_ticks_and_follows() {
    let mut run = Run::new(140, 30, &filed());
    run.click("All notes");
    assert_eq!(run.app.place, Place::All);
    run.click("Boiler");
    assert_eq!(run.reading(), Path::new("Home/Boiler.md"));
    assert_eq!(run.app.column, Column::List);
    run.click("Boiler");
    assert_eq!(run.app.column, Column::Note);
    // The mark opens a folder, and leaves the place as it is.
    run.click("▸ Work");
    assert!(run.screen().contains("Clients"));
    assert_eq!(run.app.place, Place::All);

    let mut run = Run::on(140, &linked(), "Host.md");
    let ask = run.click("☐ Water it");
    run.carry_out(ask);
    assert!(run.read("Host.md").contains("- [x] Water it"));
    // Beside a box is not on it.
    assert_eq!(run.click("Ring Sam"), None);
    run.click("the plan");
    assert_eq!(run.reading(), Path::new("Work/Plan.md"));

    run.keys("2");
    run.click("Post the cards");
    let ask = run.click("☐ Post the cards");
    run.carry_out(ask);
    assert!(run.read("Daily/2026-12-24.md").contains("- [x] Post"));
    // A row in the box over the page is taken, and a click beside it puts it away.
    run.keys("d");
    let ask = run.click("In a Week");
    run.carry_out(ask);
    assert!(run.read("Daily/2026-12-24.md").contains("due:2026-12-31"));
    run.keys("d");
    assert_eq!(run.click("Russ.MD"), None);
    assert!(run.app.picker.is_none());
}

#[test]
fn the_wheel_scrolls_what_it_is_over_and_leaves_the_choice() {
    let long: String = (0..60).fold("# Long\n\n".to_owned(), |text, number| {
        text + &format!("- [ ] Item {number:02}\n")
    });
    let mut run = Run::new(140, 20, &[("Long.md", &long)]);
    run.keys("2");
    run.screen();
    let row = run.app.row;
    for _ in 0..8 {
        run.mouse(MouseEventKind::ScrollDown, 40, 8);
        run.screen();
    }
    assert_eq!(run.app.row, row);
    assert!(run.app.rows_top > 10);
    // A key goes back to what is chosen.
    run.keys("j");
    run.screen();
    assert!(run.app.rows_top <= run.app.row);
    run.mouse(MouseEventKind::ScrollDown, 120, 8);
    assert_eq!(run.app.shown.as_ref().unwrap().scroll, 3);
    for _ in 0..200 {
        run.mouse(MouseEventKind::ScrollDown, 40, 8);
    }
    assert!(run.screen().contains("Item 59"));
}

#[test]
fn a_click_does_not_lose_what_is_being_typed() {
    let mut run = Run::new(140, 24, &linked());
    run.keys("aHello");
    run.click("All notes");
    assert!(run.app.typing.is_some());
    assert_eq!(run.app.place, Place::Today);
    // m gives the mouse to the terminal, and back.
    run.press(KeyCode::Esc);
    run.keys("m");
    assert!(!run.app.mouse_on);
    run.keys("m");
    assert!(run.app.mouse_on);
}

#[test]
fn everything_is_drawn_at_any_size_with_a_box_over_it() {
    let mut files = linked();
    files.push(("Templates/Trip.md", "# Trip\n"));
    let mut run = Run::new(80, 20, &files);
    for (width, height) in [(1, 1), (24, 6), (30, 8), (72, 12), (240, 60)] {
        run.terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        for keys in ["2d", "N"] {
            run.keys(keys);
            run.screen();
            run.press(KeyCode::Down);
            run.screen();
            run.press(KeyCode::Esc);
        }
        run.keys("3");
        run.press(KeyCode::Enter);
        for _ in 0..8 {
            run.press(KeyCode::Tab);
            run.screen();
        }
        for column in 0..width {
            for row in 0..height {
                run.mouse(MouseEventKind::ScrollDown, column, row);
                run.mouse(MouseEventKind::Down(MouseButton::Left), column, row);
            }
        }
        run.screen();
    }
}

#[test]
fn escape_in_the_list_lets_go_of_the_note() {
    let mut run = Run::new(120, 24, &sample());
    run.keys("3");
    let shown = run.app.shown.as_ref().map(|shown| shown.rel.clone());
    assert!(shown.is_some());
    assert_eq!(run.press(KeyCode::Esc), None);
    assert!(run.app.shown.is_none());
    let screen = run.screen();
    let braille = |character: char| ('\u{2801}'..='\u{28ff}').contains(&character);
    assert!(screen.contains(braille), "{screen}");
    // Nothing acts on what is not chosen.
    assert_eq!(run.press(KeyCode::Char('e')), None);
    assert_eq!(run.press(KeyCode::Char('o')), None);
    // The next key chooses what was, and the lines go.
    assert_eq!(run.press(KeyCode::Down), None);
    assert_eq!(run.app.shown.as_ref().map(|shown| shown.rel.clone()), shown);
    assert!(!run.screen().contains(braille));
}

#[test]
fn a_todo_that_is_not_chosen_is_not_ticked() {
    let mut run = Run::new(120, 24, &sample());
    run.keys("2");
    assert_eq!(run.press(KeyCode::Esc), None);
    assert_eq!(run.press(KeyCode::Char('d')), None);
    assert!(run.app.picker.is_none());
    assert_eq!(run.press(KeyCode::Char(' ')), None);
    assert!(matches!(
        run.press(KeyCode::Char(' ')),
        Some(Ask::Tick { .. })
    ));
}

#[test]
fn the_lines_move_only_while_someone_may_be_looking() {
    let mut run = Run::new(120, 24, &sample());
    let start = Instant::now();
    let later = |seconds| start + Duration::from_millis(seconds);
    run.screen();
    assert!(!run.app.backdrop.moves(later(1000)), "a note is shown");
    run.keys("3");
    run.press(KeyCode::Esc);
    let first = run.screen();
    run.app.backdrop.touched = start;
    assert!(!run.app.backdrop.moves(later(1000)));
    assert!(run.app.backdrop.moves(later(1400)));
    for step in 0..40 {
        run.app.backdrop.moves(later(2000 + 400 * step));
    }
    assert_ne!(run.screen(), first);
    run.app.backdrop.away = true;
    assert!(!run.app.backdrop.moves(later(60_000)));
    run.app.backdrop.away = false;
    assert!(!run.app.backdrop.moves(later(600_000)), "no key for long");
}

#[test]
fn a_search_goes_back_to_where_it_was_begun() {
    let mut run = Run::new(120, 24, &sample());
    run.app.key(KeyEvent::from(KeyCode::Char('2')));
    let from = run.app.place.clone();
    assert!(!matches!(from, Place::All | Place::Links), "{from:?}");
    run.keys("/budget");
    assert_eq!(run.app.place, Place::All);
    run.press(KeyCode::Esc);
    assert_eq!(run.app.place, from);
    // From what it found, too, and after another is begun there.
    run.keys("/budget");
    run.press(KeyCode::Enter);
    run.keys("/plan");
    run.press(KeyCode::Enter);
    run.press(KeyCode::Esc);
    assert_eq!(run.app.place, from);
}

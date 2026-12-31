//! What finishes a link, a tag and a day while they are typed, the keys and the menu of a
//! table, the menu of the text, and an image or a file that is added.

use super::over::plan;
use super::*;

const TABLE: &str = "| Name | Age |\n| --- | --- |\n| Anna | 30 |";

impl Run {
    /// Types this, and says what the list by it has at the top of it.
    fn typed(&mut self, keys: &str) -> Option<String> {
        self.keys(keys);
        let offered = self.app.editor.as_ref().unwrap().over.offered.as_ref()?;
        Some(offered.all[0].name())
    }
}

#[test]
fn a_link_is_finished_from_the_notes_there_are() {
    let mut run = plan("");
    assert_eq!(run.typed("See ["), None);
    assert!(run.typed("[").is_some());
    assert_eq!(run.typed("sh").as_deref(), Some("Shed"));
    let screen = run.screen();
    assert!(screen.contains("Ideas"), "{screen}");
    assert!(screen.contains("↩ choose"), "{screen}");
    run.press(KeyCode::Enter);
    assert_eq!(run.written(), "See [[Shed]]");
    // It is one change, and what was typed is there again.
    run.control('z');
    assert_eq!(run.written(), "See [[sh");
    assert!(run.app.editor.as_ref().unwrap().over.offered.is_none());
}

#[test]
fn a_heading_is_offered_after_the_name_of_a_note() {
    // One of this note, that has not been saved yet.
    let mut run = plan("");
    run.keys("## Paint");
    run.press(KeyCode::Enter);
    run.keys("## Post");
    run.press(KeyCode::Enter);
    assert_eq!(run.typed("See [[#").as_deref(), Some("Paint"));
    assert!(run.screen().contains("Heading 2"), "{}", run.screen());
    assert_eq!(run.typed("po").as_deref(), Some("Post"));
    run.press(KeyCode::Enter);
    assert!(
        run.written().ends_with("\nSee [[#Post]]"),
        "{}",
        run.written()
    );
    // And one of another, whose name is written whole with it.
    let mut run = Run::new(
        120,
        30,
        &[("Plan.md", ""), ("Shed.md", "# Shed\n\n## The roof\n")],
    );
    run.keys("3");
    while run.app.shown.as_ref().unwrap().rel != Path::new("Plan.md") {
        run.press(KeyCode::Down);
    }
    let ask = run.press(KeyCode::Char('e'));
    run.carry_out(ask);
    assert_eq!(run.typed("[[she#").as_deref(), Some("The roof"));
    run.press(KeyCode::Enter);
    assert_eq!(run.written(), "[[Shed#The roof]]");
}

#[test]
fn a_note_is_found_by_another_name_it_has() {
    let shed = "---\naliases: [The workshop]\n---\n\n# Shed\n\nTools.\n";
    let mut run = Run::new(
        120,
        30,
        &[("Plan.md", "See [[The workshop]].\n\n"), ("Shed.md", shed)],
    );
    run.keys("3");
    while run.app.shown.as_ref().unwrap().rel != Path::new("Plan.md") {
        run.press(KeyCode::Down);
    }
    let ask = run.press(KeyCode::Char('e'));
    run.carry_out(ask);
    run.end();
    // The link is to the file, and shows the name.
    assert_eq!(run.typed("[[work").as_deref(), Some("The workshop"));
    assert!(run.screen().contains("Shed"), "{}", run.screen());
    run.press(KeyCode::Enter);
    assert!(
        run.written().ends_with("\n[[Shed|The workshop]]"),
        "{}",
        run.written()
    );
    // So is one chosen from the box.
    run.press(KeyCode::Enter);
    run.keys("/link");
    run.press(KeyCode::Enter);
    run.keys("worksh");
    run.press(KeyCode::Enter);
    let twice = "\n[[Shed|The workshop]]\n[[Shed|The workshop]]";
    assert!(run.written().ends_with(twice), "{}", run.written());
}

#[test]
fn tags_days_callouts_and_emoji_are_finished_too() {
    let mut run = plan("Some #paint\n\n");
    run.end();
    assert_eq!(run.typed("#pa").as_deref(), Some("#paint"));
    run.press(KeyCode::Tab);
    assert!(run.written().ends_with("\n#paint"), "{}", run.written());

    let mut run = plan("");
    assert!(run.typed("- [ ] Post it due:tom").is_some());
    run.press(KeyCode::Enter);
    assert_eq!(run.written(), "- [ ] Post it due:2026-12-25");

    let mut run = plan("");
    assert_eq!(run.typed("> [!wa").as_deref(), Some("Warning"));
    run.press(KeyCode::Enter);
    assert!(run.written().starts_with("> [!WARNING]"));

    let mut run = plan("");
    assert!(run.typed("Good :rocke").is_some());
    run.press(KeyCode::Enter);
    assert_eq!(run.written(), "Good :rocket:");
}

#[test]
fn what_is_offered_keeps_out_of_the_way() {
    // `esc` leaves it as it was typed, and more of it does not bring the list back.
    let mut run = plan("");
    assert!(run.typed("[[sh").is_some());
    run.press(KeyCode::Esc);
    assert!(run.app.editor.is_some());
    assert_eq!(run.typed("e"), None);
    assert_eq!(run.written(), "[[she");
    // Going past what is written is not writing it.
    let mut run = plan("[[Shed");
    run.control('e');
    assert!(run.app.editor.as_ref().unwrap().over.offered.is_none());
    // In code it is code.
    let mut run = plan("```\n\n```");
    run.press(KeyCode::Down);
    assert_eq!(run.typed("[[sh"), None);
}

#[test]
fn tab_goes_from_cell_to_cell_and_return_makes_a_row() {
    let mut run = plan(TABLE);
    run.press(KeyCode::Right);
    run.press(KeyCode::Right);
    run.press(KeyCode::Tab);
    // Going to a cell is no change to the note.
    assert!(run.screen().contains("Saved"));
    assert_eq!(run.written(), TABLE);
    // The cell is selected, to be typed over, and no bar takes the letters.
    run.keys("-");
    assert!(run.written().starts_with("| Name | -"), "{}", run.written());
    run.press(KeyCode::Tab);
    run.keys("Bob");
    assert!(run.written().contains("| Bob"), "{}", run.written());
    run.press(KeyCode::BackTab);
    run.keys("Age");
    assert!(run.written().contains("| Age"), "{}", run.written());
    run.end();
    run.press(KeyCode::Enter);
    assert_eq!(run.written().lines().count(), 4, "{}", run.written());
}

#[test]
fn cells_from_a_spreadsheet_are_pasted_as_a_table() {
    let mut run = plan("");
    run.app.paste("Name\tAge\nAnna\t30\n");
    let text = run.written();
    assert!(text.contains("| Anna"), "{text}");
    assert!(text.contains("---"), "{text}");
}

#[test]
fn the_menu_of_the_text_has_the_table_in_it() {
    let mut run = plan(TABLE);
    run.end();
    run.control('o');
    let screen = run.screen();
    for name in ["Table", "Cut", "Paste", "Select All", "Commands…"] {
        assert!(screen.contains(name), "{name}: {screen}");
    }
    run.pick_named("Table");
    assert_eq!(run.offered()[0], "Insert Row Above");
    run.pick_named("Delete Row");
    assert!(!run.written().contains("Anna"), "{}", run.written());

    // With no table there is no menu for one.
    let mut run = plan("Words");
    run.control('o');
    assert!(!run.offered().contains(&"Table".to_owned()));
    run.control('o');
    assert!(run.app.picker.is_none());
}

#[test]
fn every_command_for_the_text_is_listed_by_its_name() {
    let mut run = plan("Buy the paint");
    run.control('o');
    run.keys(":");
    run.keys("heading 2");
    run.press(KeyCode::Enter);
    assert_eq!(run.written(), "## Buy the paint");
    run.control('o');
    run.keys(":");
    run.keys("insert flow");
    run.press(KeyCode::Enter);
    assert!(run.written().contains("```mermaid"), "{}", run.written());
}

#[test]
fn insert_table_asks_how_big_it_is_to_be() {
    let mut run = plan("Costs");
    run.control('o');
    run.keys("c");
    run.press(KeyCode::Enter);
    run.keys("insert table");
    run.press(KeyCode::Enter);
    assert!(run.screen().contains("3 columns, 3 rows"));
    run.press(KeyCode::Left);
    run.press(KeyCode::Up);
    run.press(KeyCode::Enter);
    assert_eq!(run.written(), "Costs\n\n|  |  |\n| --- | --- |\n|  |  |");
    // In a table `↩` is a row, and with `⇧` a line, where the terminal says that it is held.
    let key = KeyEvent::new(KeyCode::Enter, KeyModifiers::SHIFT);
    run.app.key(key);
    assert_eq!(run.written().lines().count(), 6);
}

#[test]
fn a_right_click_goes_to_where_it_is_and_keeps_what_is_selected() {
    let mut run = plan("one two\n\nthree");
    let three = run.find("three");
    run.right_click(three.0, three.1);
    assert!(run.app.picker.is_some());
    run.pick_named("Select All");
    let whole = run.app.editor.as_ref().unwrap().selection();
    assert_eq!(whole, 0..14);
    let one = run.find("one two");
    run.right_click(one.0, one.1);
    run.pick_named("Cut");
    assert_eq!(run.written(), "");
    assert_eq!(run.app.copied.as_deref(), Some("one two\n\nthree"));
}

#[test]
fn an_image_is_added_by_its_address() {
    let mut run = plan("");
    run.keys("/image from");
    run.press(KeyCode::Enter);
    let screen = run.screen();
    assert!(screen.contains("Image address"), "{screen}");
    // What cannot be an address is said, and is there to be put right.
    run.keys("not an address");
    run.press(KeyCode::Enter);
    assert!(run.app.editor.as_ref().unwrap().over.asking.is_some());
    run.control('u');
    run.keys("https://example.com/shed.png");
    let ask = run.press(KeyCode::Enter);
    let Some(Ask::FetchImage { rel, address }) = ask else {
        panic!("{ask:?}");
    };
    assert_eq!(address, "https://example.com/shed.png");
    assert!(run.screen().contains("Fetching…"));
    let markdown = "![shed](../assets/shed.png)".to_owned();
    run.app.told(Told::Image { rel, markdown });
    assert_eq!(run.written(), "![shed](../assets/shed.png)");
    assert!(run.app.editor.as_ref().unwrap().over.asking.is_none());
}

#[test]
fn a_file_is_added_by_its_path() {
    let mut run = plan("");
    let from = run._dir.path().join("The list.pdf");
    fs::write(&from, "%PDF-1.4").unwrap();
    run.keys("/image or");
    run.press(KeyCode::Enter);
    // As a terminal writes a file that is dropped on it.
    let typed = from.to_string_lossy().replace(' ', "\\ ");
    run.app.paste(&typed);
    let ask = run.press(KeyCode::Enter);
    run.carry_out(ask);
    let text = run.written();
    assert!(text.contains("The list.pdf"), "{text}");
    assert!(run.notes.root.join("assets").exists());

    // One that is not there is said, and can be typed again.
    let mut run = plan("");
    run.keys("/image or");
    run.press(KeyCode::Enter);
    run.keys("/no/such/file.png");
    let ask = run.press(KeyCode::Enter);
    let told = perform(&run.notes, &run.index(), ask.unwrap());
    assert!(matches!(told, Told::NoImage(_)));
    run.app.told(told);
    assert_eq!(run.written(), "/image or");
    let asking = run.app.editor.as_ref().unwrap().over.asking.as_ref();
    assert!(!asking.unwrap().waiting);
}

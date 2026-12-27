//! Saved links: the details of one, the text of its page, highlighting in it, and which of
//! them are dead.

use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use russmd_core::article::Why;
use russmd_core::link::Change;
use russmd_core::reach::{Answer, Checks, Dead};

use super::*;

const TYPE: &str = "---\nsaved: 2026-12-20T10:00:00\n---\n# On type\n\n\
    [On type](https://www.example.com/type \"example.com \u{b7} About type\")\n\n#letters\n\n\
    For the *design* page.\n\n## Page text\n\nA line of type is easy to read between 45 and 90 \
    characters. **Longer** lines tire the eye, and shorter ones break the rhythm of it.\n\n\
    - Set the measure first\n- Then the size\n\nThe last of it.\n";
const BREAD: &str = "---\nsaved: 2026-12-21T10:00:00\n---\n# Bread\n\n\
    [Bread](https://bread.example/loaf \"bread.example\")\n";
const LOCAL: &str = "---\nsaved: 2026-12-19T10:00:00\n---\n# Router\n\n\
    [Router](http://192.168.1.1/ \"192.168.1.1\")\n";

fn links() -> Run {
    let mut run = Run::new(
        140,
        40,
        &[
            ("Plan.md", "# Plan\n\nWords.\n"),
            ("Links/On type.md", TYPE),
            ("Links/Bread.md", BREAD),
            ("Links/Router.md", LOCAL),
            ("Links/Books/.keep", ""),
        ],
    );
    run.keys("4");
    run
}

impl Run {
    /// Chooses the saved link with this title.
    fn choose_link(&mut self, title: &str) {
        let at = self.app.hits.iter().position(|hit| hit.title == title);
        self.app.hit = at.unwrap_or_else(|| panic!("{title} is not listed"));
        self.app.column = Column::List;
        // A key that does nothing has what is shown follow the choice.
        self.press(KeyCode::Null);
        self.screen();
    }

    /// Does what a menu has by this name, or what is behind `:`.
    fn by_name(&mut self, name: &str) -> Option<Ask> {
        for key in ['.', ':'] {
            self.press(KeyCode::Char(key));
            if let Some(picker) = &mut self.app.picker
                && let Some(at) = picker.offers.iter().position(|offer| offer.name == name)
            {
                picker.at = at;
                return self.press(KeyCode::Enter);
            }
            self.press(KeyCode::Esc);
        }
        panic!("{name} is nowhere");
    }

    /// A line of the box, by the name of its field.
    fn field(&mut self, name: &str) -> String {
        let screen = self.screen();
        let line = screen.lines().find(|line| line.contains(name));
        line.unwrap_or_else(|| panic!("{name} is not in\n{screen}"))
            .to_owned()
    }

    /// The text of the page that is in the ink of the highlighter.
    fn inked(&mut self) -> String {
        self.screen();
        let ink = self.app.look.highlight.bg;
        let cells = self.terminal.backend().buffer().content.iter();
        cells
            .filter(|cell| Some(cell.bg) == ink)
            .map(|cell| cell.symbol())
            .collect()
    }

    fn drag(&mut self, kind: MouseEventKind, words: &str) {
        let screen = self.screen();
        let (row, before) = screen
            .lines()
            .enumerate()
            .filter_map(|(row, line)| Some((row, line[..line.find(words)?].chars().count())))
            .last()
            .unwrap_or_else(|| panic!("{words} is not in\n{screen}"));
        let ask = self.app.mouse(MouseEvent {
            kind,
            column: u16::try_from(before).unwrap(),
            row: u16::try_from(row).unwrap(),
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(ask, None);
    }

    /// Has every address that a check asks for answered, dead for those in `gone`.
    fn answer(&mut self, ask: Option<Ask>, gone: &[&str]) {
        let Some(Ask::CheckLinks(addresses)) = ask else {
            panic!("{ask:?} is not a check");
        };
        for address in addresses {
            let answer = if gone.iter().any(|gone| address.contains(gone)) {
                Answer::Dead(Dead::NoPage)
            } else {
                Answer::Here
            };
            self.app.answered_check(address, answer);
            self.screen();
        }
        let keep = self.app.check_ended(None);
        self.settle(keep);
    }
}

#[test]
fn the_details_of_a_link_are_changed_in_a_box() {
    let mut run = links();
    run.choose_link("On type");
    assert_eq!(run.press(KeyCode::Char('i')), None);
    let screen = run.screen();
    for words in [
        "Details",
        "example.com/type",
        "Saved Sunday 20 December 2026",
        "For the *design* page.",
        "#letters",
        "Unsorted",
        "About type",
    ] {
        assert!(screen.contains(words), "{words} is not in\n{screen}");
    }
    // Nothing was changed, so nothing is written.
    assert_eq!(run.press(KeyCode::Enter), None);
    assert!(run.app.form.is_none());

    run.keys("i");
    let screen = run.screen();
    assert!(!screen.contains("space choose"), "{screen}");
    let caret = run.app.look.caret.bg;
    let cells = run.terminal.backend().buffer().content.iter();
    assert_eq!(cells.filter(|cell| Some(cell.bg) == caret).count(), 1);
    run.keys(" now");
    run.press(KeyCode::Down);
    run.control('j');
    run.keys("And more.");
    assert!(run.screen().contains("And more."));
    // The collection steps through those there are.
    run.press(KeyCode::Down);
    run.press(KeyCode::Right);
    run.press(KeyCode::Down);
    run.keys(" measure");
    let ask = run.press(KeyCode::Enter);
    run.settle(ask);
    let text = run.read("Links/Books/On type now.md");
    assert!(!run.notes.root.join("Links/On type.md").exists());
    assert!(text.contains("# On type now\n"), "{text}");
    assert!(text.contains("#letters #measure\n"), "{text}");
    assert!(
        text.contains("For the *design* page.\nAnd more.\n"),
        "{text}"
    );
    assert!(text.contains("## Page text\n\nA line of type"), "{text}");
    // It is still the one that is chosen.
    assert_eq!(run.app.hits[run.app.hit].title, "On type now");
}

#[test]
fn rename_and_tags_go_to_their_own_field_and_esc_keeps_nothing() {
    let mut run = links();
    run.choose_link("Bread");
    run.keys("r");
    assert_eq!(run.app.form.as_ref().unwrap().at, 0);
    run.keys("x");
    assert_eq!(run.press(KeyCode::Esc), None);
    run.keys("#");
    assert_eq!(run.app.form.as_ref().unwrap().at, 3);
    run.keys("food");
    let ask = run.press(KeyCode::Enter);
    run.settle(ask);
    assert!(run.read("Links/Bread.md").contains("# Bread\n"));
    assert!(run.read("Links/Bread.md").contains("\n#food\n"));
    // A title that is taken away comes back.
    run.keys("r");
    run.app
        .key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
    assert_eq!(run.press(KeyCode::Enter), None);
    assert!(run.notes.root.join("Links/Bread.md").exists());
}

#[test]
fn the_collection_alone_is_a_move_that_can_be_undone() {
    let mut run = links();
    run.choose_link("Bread");
    run.keys("i");
    run.press(KeyCode::Down);
    run.press(KeyCode::Down);
    run.press(KeyCode::Right);
    let ask = run.press(KeyCode::Enter);
    assert!(matches!(ask, Some(Ask::File(_))), "{ask:?}");
    run.settle(ask);
    assert!(run.notes.root.join("Links/Books/Bread.md").exists());
    let undo = run
        .app
        .key(KeyEvent::new(KeyCode::Char('z'), KeyModifiers::CONTROL));
    run.settle(undo);
    assert!(run.notes.root.join("Links/Bread.md").exists());
}

#[test]
fn the_text_of_a_page_is_gone_to_and_asked_for_if_it_is_not_here() {
    let mut run = links();
    run.choose_link("On type");
    assert_eq!(run.press(KeyCode::Char('e')), None);
    assert_eq!(run.app.column, Column::Note);
    run.choose_link("Bread");
    let ask = run.press(KeyCode::Char('e'));
    let address = "https://bread.example/loaf".to_owned();
    let rel = PathBuf::from("Links/Bread.md");
    assert_eq!(ask, Some(Ask::FetchText { rel, address }));
    assert!(run.screen().contains("Asking for its text"));
    // It is asked for once.
    assert_eq!(run.press(KeyCode::Char('e')), None);
    let long: String = (0..60).map(|at| format!("Line {at}.\n\n")).collect();
    let ask = run.app.text_came(Ok(long));
    run.settle(ask);
    let screen = run.screen();
    assert!(
        screen.contains("Page text") && screen.contains("Line 0."),
        "{screen}"
    );
    assert!(!screen.contains("# Bread") && run.app.shown.as_ref().unwrap().scroll > 0);
    // When it cannot be had again, what is here stays.
    let ask = run.by_name("Fetch Text Again");
    assert!(matches!(ask, Some(Ask::FetchText { .. })), "{ask:?}");
    assert_eq!(run.app.text_came(Err(Why::NoText)), None);
    assert!(run.screen().contains("so this is the text you had"));
}

#[test]
fn why_there_is_nothing_to_read_is_said() {
    let mut run = links();
    run.choose_link("Router");
    assert_eq!(run.press(KeyCode::Char('e')), None);
    let screen = run.screen();
    assert!(
        screen.contains("This page is not asked for its text"),
        "{screen}"
    );
    assert_eq!(run.press(KeyCode::Char('=')), None);
    assert!(run.screen().contains("no text of this page here"));
    run.choose_link("Bread");
    run.press(KeyCode::Char('e'));
    assert_eq!(run.app.text_came(Err(Why::SignIn)), None);
    let screen = run.screen();
    assert!(
        screen.contains("The site asks you to sign in. Open"),
        "{screen}"
    );
}

#[test]
fn words_are_highlighted_with_the_keys_and_let_go_again() {
    let mut run = links();
    run.choose_link("On type");
    run.press(KeyCode::Enter);
    assert_eq!(run.inked(), "");
    run.keys("=");
    assert!(run.screen().contains("↩ highlight"));
    // From "A" to "type", over the end of nothing.
    run.keys(" lll");
    let ask = run.press(KeyCode::Enter);
    let marked = Change::Highlight("A line of type".to_owned());
    let Some(Ask::ChangeLink { changes, .. }) = &ask else {
        panic!("{ask:?}");
    };
    assert_eq!(*changes, [marked]);
    run.settle(ask);
    assert!(
        run.read("Links/On type.md")
            .contains("## Highlights\n\n> A line of type\n")
    );
    // The caret is on the last word of it still.
    assert_eq!(run.inked(), "A line of ");
    assert!(run.app.is_marking());

    // One that meets it is made one with it. The style in the text is not in the way.
    run.keys(" ");
    for _ in 0..10 {
        run.press(KeyCode::Right);
    }
    let ask = run.press(KeyCode::Enter);
    run.settle(ask);
    let text = run.read("Links/On type.md");
    let passage = "> A line of type is easy to read between 45 and 90 characters. Longer\n";
    assert!(text.contains(passage), "{text}");
    assert_eq!(text.matches("\n> ").count(), 1, "{text}");

    // In a passage it is taken off whole.
    run.keys("h");
    assert!(run.screen().contains("↩ remove the highlight"));
    let ask = run.press(KeyCode::Char('='));
    run.settle(ask);
    assert_eq!(run.read("Links/On type.md"), TYPE);
    assert_eq!(run.inked(), "");
    run.press(KeyCode::Esc);
    assert!(!run.app.is_marking());
}

#[test]
fn words_are_highlighted_with_the_mouse_over_the_lines_of_a_list() {
    let mut run = links();
    run.choose_link("On type");
    run.drag(MouseEventKind::Down(MouseButton::Left), "measure first");
    run.drag(MouseEventKind::Drag(MouseButton::Left), "size");
    run.drag(MouseEventKind::Down(MouseButton::Right), "Then");
    let offered = run.offered();
    assert_eq!(offered[0].trim(), "Highlight", "{offered:?}");
    let ask = run.press(KeyCode::Enter);
    run.settle(ask);
    let text = run.read("Links/On type.md");
    assert!(
        text.contains("> measure first\n>\n> Then the size\n"),
        "{text}"
    );
    run.press(KeyCode::Esc);
    assert_eq!(run.inked().replace(' ', ""), "measurefirstThenthesize");
    // The passage over the page leads to where it is in it.
    let mut found = false;
    for _ in 0..6 {
        run.press(KeyCode::Tab);
        let on = run.app.chosen_mark().map(|mark| mark.goes.clone());
        if matches!(on, Some(crate::render::Goes::Passage(_))) {
            assert_eq!(run.press(KeyCode::Enter), None);
            found = true;
            break;
        }
    }
    assert!(found, "nothing leads to the passage");
}

#[test]
fn dead_links_are_found_kept_and_listed() {
    let mut run = links();
    let ask = run.by_name("Check for Dead Links");
    let screen = run.screen();
    // The one on the user's own network is not asked for.
    assert!(screen.contains("Checking 0 of 2…"), "{screen}");
    // There is one check at a time.
    assert_eq!(run.by_name("Stop Checking Links"), Some(Ask::StopChecking));
    run.answer(ask, &["bread"]);
    let screen = run.screen();
    assert!(screen.contains("1 dead link"), "{screen}");
    assert!(screen.contains("Dead links"), "{screen}");
    let kept = Checks::load(&run.notes.data_dir).unwrap();
    assert!(kept.dead("https://bread.example/loaf").is_some());

    run.go_to(&Place::DeadLinks);
    let listed: Vec<&str> = run.app.hits.iter().map(|hit| hit.title.as_str()).collect();
    assert_eq!(listed, ["Bread"]);
    assert_eq!(run.app.hits[0].when, "Dead link");
    run.choose_link("Bread");
    run.keys("i");
    let screen = run.screen();
    assert!(
        screen.contains("The site says there is no such page."),
        "{screen}"
    );
    run.press(KeyCode::Esc);

    // It is there again, and its place in the sidebar goes.
    let ask = run.by_name("Check Again");
    assert!(run.screen().contains("Checking…"));
    run.answer(ask, &[]);
    assert_eq!(run.app.place, Place::Links);
    assert!(run.screen().contains("The page is there"));
    assert_eq!(
        Checks::load(&run.notes.data_dir).unwrap(),
        Checks::default()
    );
}

#[test]
fn a_box_that_holds_more_than_the_window_goes_to_the_field_that_is_chosen() {
    let mut run = Run::new(80, 14, &[("Links/On type.md", TYPE)]);
    run.keys("4");
    run.keys("i");
    assert!(run.field("Title").contains("On type"));
    for _ in 0..4 {
        run.press(KeyCode::Down);
        let screen = run.screen();
        assert!(screen.contains("↩ Save"), "{screen}");
    }
    assert!(run.field("Description").contains("About type"));
}

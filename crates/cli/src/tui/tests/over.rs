//! What comes up over the text of a note while it is written in: the bar over what is
//! selected and the list at a slash.

use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

use super::*;

const PLAN: &str = "Work/Plan.md";

pub(super) fn plan(text: &str) -> Run {
    let mut run = Run::new(
        120,
        30,
        &[
            (PLAN, text),
            ("Ideas/Shed.md", "# Shed\n"),
            ("Other.md", ""),
        ],
    );
    run.keys("3");
    while run.app.shown.as_ref().unwrap().rel != Path::new(PLAN) {
        run.press(KeyCode::Down);
    }
    let ask = run.press(KeyCode::Char('e'));
    run.carry_out(ask);
    run.screen();
    run
}

impl Run {
    pub(super) fn written(&self) -> String {
        self.app.editor.as_ref().unwrap().lines().join("\n")
    }

    pub(super) fn end(&mut self) {
        let key = KeyEvent::new(KeyCode::Down, KeyModifiers::CONTROL);
        self.app.key(key);
        for _ in 0..40 {
            self.press(KeyCode::Down);
        }
        self.control('e');
    }

    /// Selects this many letters before the caret.
    pub(super) fn select(&mut self, letters: usize) {
        self.screen();
        for _ in 0..letters {
            let key = KeyEvent::new(KeyCode::Left, KeyModifiers::SHIFT);
            self.app.key(key);
        }
    }

    /// Where `text` begins on the page, right of the list.
    pub(super) fn find(&mut self, text: &str) -> (u16, u16) {
        self.screen();
        let buffer = self.terminal.backend().buffer().clone();
        for y in 0..buffer.area.height {
            for x in 60..buffer.area.width {
                let here: String = (x..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect();
                if here.starts_with(text) {
                    return (x, y);
                }
            }
        }
        panic!("{text:?} is not on the page: {}", self.screen());
    }

    pub(super) fn press_at(&mut self, (column, row): (u16, u16)) {
        let kind = MouseEventKind::Down(MouseButton::Left);
        let modifiers = KeyModifiers::NONE;
        let ask = self.app.mouse(MouseEvent {
            kind,
            column,
            row,
            modifiers,
        });
        assert_eq!(ask, None);
    }
}

#[test]
fn the_mark_of_a_format_puts_it_round_what_is_selected() {
    let mut run = plan("# Plan\n\nBuy the paint\n");
    run.end();
    run.press(KeyCode::Up);
    run.control('e');
    run.select(5);
    let screen = run.screen();
    assert!(
        screen.contains("* B  _ I  ~ S  = H  ` <>  [ Link"),
        "{screen}"
    );
    assert!(screen.contains("esc close the bar"), "{screen}");

    run.keys("*");
    assert_eq!(run.written(), "# Plan\n\nBuy the **paint**\n");
    // It is still selected, so that another goes with it and the same takes it off.
    run.keys("=");
    assert_eq!(run.written(), "# Plan\n\nBuy the **==paint==**\n");
    run.keys("=*");
    assert_eq!(run.written(), "# Plan\n\nBuy the paint\n");

    // One press is one change to undo.
    run.keys("~");
    run.control('z');
    assert_eq!(run.written(), "# Plan\n\nBuy the paint\n");
    run.control('y');
    assert_eq!(run.written(), "# Plan\n\nBuy the ~~paint~~\n");
}

#[test]
fn a_link_and_a_todo_are_made_of_what_is_selected() {
    let mut run = plan("# Plan\n\nBuy the paint\n");
    run.end();
    run.press(KeyCode::Up);
    run.control('e');
    run.select(5);
    run.keys("[");
    let screen = run.screen();
    assert!(screen.contains("Web address or [[Note]]"), "{screen}");
    assert!(screen.contains("↩ link"), "{screen}");
    run.keys("paint.com");
    run.press(KeyCode::Enter);
    assert_eq!(
        run.written(),
        "# Plan\n\nBuy the [paint](https://paint.com)\n"
    );
    run.keys("-");
    assert!(
        run.written()
            .contains("- [ ] Buy the [paint](https://paint.com)"),
        "{}",
        run.written()
    );
}

#[test]
fn a_link_is_changed_and_taken_off_where_its_address_is_typed() {
    let mut run = plan("Buy [paint](https://a.b) now");
    run.press(KeyCode::Home);
    for _ in 0..5 {
        run.press(KeyCode::Right);
    }
    run.app
        .key(KeyEvent::new(KeyCode::Right, KeyModifiers::SHIFT));
    run.keys("[");
    // It is there to be changed, and `esc` leaves it as it was.
    assert!(run.screen().contains("Link  https://a.b"));
    run.keys("/c");
    run.press(KeyCode::Esc);
    assert_eq!(run.written(), "Buy [paint](https://a.b) now");
    assert!(run.app.editor.is_some());

    run.keys("[");
    run.keys("/c");
    // A click would lose what has been typed, and does nothing.
    run.press_at((1, 1));
    run.press(KeyCode::Enter);
    assert_eq!(run.written(), "Buy [paint](https://a.b/c) now");

    run.keys("[");
    run.control('u');
    assert!(run.screen().contains("↩ remove the link"));
    run.app.paste("[[Shades]]");
    run.press(KeyCode::Enter);
    assert_eq!(run.written(), "Buy [[Shades|paint]] now");

    run.keys("[");
    run.control('u');
    run.press(KeyCode::Enter);
    assert_eq!(run.written(), "Buy paint now");
}

#[test]
fn the_lines_that_are_selected_become_headings_lists_and_quotations() {
    let mut run = plan("one\ntwo");
    run.control('e');
    run.select(2);
    for made in ["# one\ntwo", "## one\ntwo", "### one\ntwo", "one\ntwo"] {
        run.keys("#");
        assert_eq!(run.written().replace("\n\n", "\n"), made);
    }
    let mut run = plan("one\ntwo");
    run.press(KeyCode::Down);
    run.control('e');
    run.select(6);
    let steps = [
        ("+", "- one\n- two"),
        (".", "1. one\n2. two"),
        (".", "one\ntwo"),
        (">", "> one\n> two"),
        (">", "one\ntwo"),
    ];
    for (key, made) in steps {
        run.keys(key);
        assert_eq!(run.written(), made, "{key}");
    }
}

#[test]
fn a_bar_that_is_too_wide_for_the_page_has_two_lines() {
    let mut run = plan("# Plan\n\n\n\nBuy the paint\n");
    run.end();
    run.press(KeyCode::Up);
    run.control('e');
    run.select(5);
    let (words, lines) = (run.find("* B"), run.find("# H1"));
    assert_eq!((words.0, words.1 + 1), lines, "{}", run.screen());
    let screen = run.screen();
    assert!(screen.contains("# H1  + •  . 1.  - Todo  > “”"), "{screen}");
    run.press_at((lines.0 + 6, lines.1));
    assert!(run.written().ends_with("- Buy the paint\n"));
}

#[test]
fn a_table_has_the_formats_of_words_alone() {
    let mut run = plan("| Name |\n| --- |\n| Anna |");
    run.press(KeyCode::Down);
    run.press(KeyCode::Down);
    run.control('e');
    run.press(KeyCode::Left);
    run.press(KeyCode::Left);
    run.select(4);
    let screen = run.screen();
    assert!(
        screen.contains("[ Link") && !screen.contains("- Todo"),
        "{screen}"
    );
    run.keys("*");
    assert_eq!(run.written(), "| Name |\n| --- |\n| **Anna** |");
    run.keys("#");
    assert_eq!(run.written(), "| Name |\n| --- |\n| **Anna** |");
}

#[test]
fn escape_puts_the_bar_away_and_the_marks_are_letters_again() {
    let mut run = plan("Buy the paint");
    run.control('e');
    run.select(5);
    assert!(run.screen().contains("[ Link"));
    run.press(KeyCode::Esc);
    assert!(run.app.editor.is_some());
    assert!(!run.screen().contains("[ Link"));
    run.keys("*");
    assert_eq!(run.written(), "Buy the *");
    // There is no bar for code, or for nothing.
    let mut run = plan("```\nlet one = 1;\n```");
    run.press(KeyCode::Down);
    run.control('e');
    run.select(4);
    assert!(!run.screen().contains("[ Link"));
}

#[test]
fn the_bar_is_pressed_with_the_mouse() {
    let mut run = plan("# Plan\n\nBuy the paint\n");
    run.end();
    run.press(KeyCode::Up);
    run.control('e');
    run.select(5);
    let bold = run.find("* B  _ I");
    run.press_at((bold.0 + 2, bold.1));
    assert_eq!(run.written(), "# Plan\n\nBuy the **paint**\n");
}

#[test]
fn a_slash_on_an_empty_line_offers_what_can_go_there() {
    let mut run = plan("# Plan\n\n");
    run.end();
    assert!(run.screen().contains("/ what can go here"));
    run.keys("/");
    let screen = run.screen();
    assert!(
        screen.contains("Heading 1") && screen.contains("Bulleted List"),
        "{screen}"
    );
    run.keys("tab");
    let screen = run.screen();
    assert!(
        screen.contains("Table") && !screen.contains("Heading 1"),
        "{screen}"
    );
    // How big it is to be is asked first, on a grid in the place of the list.
    run.press(KeyCode::Enter);
    let screen = run.screen();
    assert!(
        screen.contains("3 columns, 3 rows") && screen.contains("add the table"),
        "{screen}"
    );
    run.press(KeyCode::Enter);
    let text = run.written();
    assert!(
        text.starts_with("# Plan\n\n| ") && !text.contains("/tab"),
        "{text}"
    );
    // The table and the slash are one change.
    run.control('z');
    assert_eq!(run.written(), "# Plan\n\n/tab");

    // The day it is, and not the word for it.
    let mut run = plan("");
    run.keys("/date");
    run.press(KeyCode::Tab);
    assert_eq!(run.written(), "2026-12-24");
}

#[test]
fn the_shadow_of_a_list_over_the_line_leaves_what_is_typed_clear() {
    // The line is at the foot of the page, so the list and the grid are over it.
    let mut run = plan(&"A line\n\n".repeat(20));
    run.end();
    run.keys("/tab");
    let is_clear = |run: &mut Run| {
        let (_, row) = run.find("/tab");
        let (buffer, shadow) = (run.terminal.backend().buffer(), run.app.look.shadow.bg);
        assert!(shadow.is_some());
        (0..buffer.area.width).all(|column| Some(buffer[(column, row)].bg) != shadow)
    };
    assert!(is_clear(&mut run));
    run.press(KeyCode::Enter);
    assert!(run.screen().contains("3 columns, 3 rows"));
    assert!(is_clear(&mut run));
}

#[test]
fn a_table_has_the_columns_and_rows_that_were_chosen() {
    let mut run = plan("");
    run.keys("/tab");
    run.press(KeyCode::Enter);
    for key in [KeyCode::Right, KeyCode::Up, KeyCode::Left, KeyCode::Left] {
        run.press(key);
    }
    let screen = run.screen();
    assert!(screen.contains("2 columns, 2 rows"), "{screen}");
    run.press(KeyCode::Enter);
    assert_eq!(run.written(), "|  |  |\n| --- | --- |\n|  |  |");

    // A square of the grid is the size, for the mouse. There is always a row under the header.
    let mut run = plan("");
    run.keys("/tab");
    run.press(KeyCode::Enter);
    let (column, row) = run.find("■ ■ ■ □");
    run.press_at((column + 6, row));
    assert_eq!(
        run.written(),
        "|  |  |  |  |\n| --- | --- | --- | --- |\n|  |  |  |  |"
    );

    // `esc` leaves the slash as it was written, and typing goes on with it.
    let mut run = plan("");
    run.keys("/tab");
    run.press(KeyCode::Enter);
    run.press(KeyCode::Esc);
    assert!(!run.screen().contains("3 columns"));
    run.keys("s");
    assert_eq!(run.written(), "/tabs");
    let mut run = plan("");
    run.keys("/tab");
    run.press(KeyCode::Enter);
    run.keys("s");
    assert!(!run.screen().contains("3 columns"));
    assert_eq!(run.written(), "/tabs");
}

#[test]
fn return_carries_a_list_on_and_ends_it_on_an_empty_item() {
    let mut run = plan("- [x] Milk");
    run.control('e');
    run.press(KeyCode::Enter);
    run.keys("Eggs");
    assert_eq!(run.written(), "- [x] Milk\n- [ ] Eggs");
    run.press(KeyCode::Enter);
    run.press(KeyCode::Enter);
    run.keys("Then");
    assert_eq!(run.written(), "- [x] Milk\n- [ ] Eggs\n\nThen");

    // Not in code, and not on a line that is no list.
    let mut run = plan("```\n- one\n```");
    run.press(KeyCode::Down);
    run.control('e');
    run.press(KeyCode::Enter);
    assert_eq!(run.written(), "```\n- one\n\n```");
}

#[test]
fn the_list_at_a_slash_keeps_out_of_the_way() {
    // In the middle of a line, and in code, a slash is a slash.
    let mut run = plan("either");
    run.control('e');
    run.keys("/");
    assert!(!run.screen().contains("Heading 1"));
    let mut run = plan("```\n\n```");
    run.press(KeyCode::Down);
    run.keys("/");
    assert!(!run.screen().contains("Heading 1"));

    // `esc` leaves it as it was written, and what follows does not bring the list back.
    let mut run = plan("");
    run.keys("/");
    assert!(run.screen().contains("Heading 1"));
    run.press(KeyCode::Esc);
    run.keys("he");
    assert!(!run.screen().contains("Heading 1"));
    assert_eq!(run.written(), "/he");
    run.press(KeyCode::Enter);
    assert_eq!(run.written(), "/he\n");
    // And so does something that nothing answers to.
    run.keys("/usr");
    run.press(KeyCode::Enter);
    assert_eq!(run.written(), "/he\n/usr\n");
}

#[test]
fn a_note_is_chosen_for_a_link() {
    let mut run = plan("");
    run.keys("/link");
    run.press(KeyCode::Enter);
    assert!(run.screen().contains("Link to Note"));
    run.keys("she");
    assert!(run.screen().contains("Ideas"));
    run.press(KeyCode::Enter);
    assert!(run.app.picker.is_none());
    assert_eq!(run.written(), "[[Shed]]");
    run.keys("!");
    assert_eq!(run.written(), "[[Shed]]!");

    // Closed without one, the slash is as it was, and the note is still open.
    let mut run = plan("");
    run.keys("/link");
    run.press(KeyCode::Enter);
    run.press(KeyCode::Esc);
    assert!(run.app.picker.is_none());
    run.keys("ed");
    assert_eq!(run.written(), "/linked");
}

#[test]
fn a_day_in_a_template_is_the_word_for_it() {
    let mut run = Run::new(120, 30, &[("Templates/Day.md", "# {{title}}\n\n")]);
    run.keys("hh");
    while run.app.place != Place::Folder("Templates".into()) {
        run.keys("j");
    }
    run.press(KeyCode::Enter);
    let ask = run.press(KeyCode::Char('e'));
    run.carry_out(ask);
    run.end();
    run.keys("/day");
    run.press(KeyCode::Enter);
    assert_eq!(run.written(), "# {{title}}\n\n{{day}}");
}

#[test]
fn the_list_is_over_the_line_at_the_foot_of_the_page_and_is_pressed_with_the_mouse() {
    let mut run = plan(&"A line\n".repeat(60));
    run.end();
    for _ in 0..30 {
        run.press(KeyCode::Down);
    }
    run.keys("/");
    let foot = run.find("╰──");
    let slash = run
        .screen()
        .lines()
        .nth(usize::from(foot.1) + 1)
        .map(str::to_owned);
    assert!(
        slash.is_some_and(|line| line.contains("│  /")),
        "{}",
        run.screen()
    );
    let heading = run.find("Heading 2");
    run.press_at(heading);
    assert!(run.written().ends_with("\n## "), "{}", run.written());
}

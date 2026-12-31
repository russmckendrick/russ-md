//! Writing in a note: what is typed, what is saved, and what is not lost.

use std::time::{Duration, Instant};

use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

use russmd_core::history::History;

use super::*;
use crate::tui::editor::{Editor, State};

const PLAN: &str = "Work/Plan.md";

fn plan(text: &str) -> Run {
    let mut run = Run::new(120, 30, &[(PLAN, text), ("Other.md", "# Other\n")]);
    run.keys("3");
    while run.app.shown.as_ref().unwrap().rel != Path::new(PLAN) {
        run.press(KeyCode::Down);
    }
    run.open();
    run
}

impl Run {
    fn open(&mut self) {
        let ask = self.press(KeyCode::Char('e'));
        assert!(matches!(ask, Some(Ask::Write(_))), "{ask:?}");
        self.carry_out(ask);
        self.screen();
    }

    /// Lets time pass, and does what comes of it, as the loop does.
    pub(super) fn rest(&mut self) {
        let later = Instant::now() + Duration::from_secs(5);
        while let Some(ask) = self.app.due(later) {
            self.app.told(perform(&self.notes, &self.index(), ask));
            self.scan();
        }
    }

    fn editor(&self) -> &Editor {
        self.app.editor.as_ref().unwrap()
    }

    /// What the note that is shown holds. Its file is called by its title, which may have
    /// been written in it.
    fn shown_file(&self) -> String {
        self.read(&self.app.shown.as_ref().unwrap().rel.to_string_lossy())
    }

    fn write(&self, rel: &str, text: &str) {
        fs::write(self.notes.root.join(rel), text).unwrap();
    }
}

#[test]
fn a_note_is_written_in_and_saved_as_you_go() {
    let mut run = plan("# Plan\n\nOne\n");
    let screen = run.screen();
    assert!(screen.contains("esc save and close"), "{screen}");
    assert!(screen.contains("# Plan"), "the marks are there: {screen}");
    // Keys of the page are letters here.
    run.control('e');
    run.keys("q?3");
    assert_eq!(run.app.due(Instant::now()), None, "not while it is typed");
    assert!(run.screen().contains("Edited"));
    run.rest();
    assert!(run.read(PLAN).contains("q?3"));
    assert!(run.app.editor.is_some(), "it is still written in");
    assert!(run.screen().contains("Saved"));
    run.keys("!");
    run.press(KeyCode::Esc);
    run.rest();
    assert!(run.app.editor.is_none());
    assert_eq!(run.shown_file(), "# Planq?3!\n\nOne\n");
    assert!(run.screen().contains("q?3!"), "and is read again");
    let history = History::new(&run.notes.data_dir, &run.notes.root);
    let note = &run.app.shown.as_ref().unwrap().rel;
    let versions = history.versions(note).unwrap();
    assert_eq!(versions.len(), 1, "what it said before is kept");
}

#[test]
fn a_note_that_is_only_looked_at_is_not_written() {
    for text in [
        "\u{feff}# Plan\r\n\r\nOne\r\n",
        "# Plan\r\nmixed\n\ttab",
        "",
        "\n\n",
    ] {
        let mut run = plan(text);
        run.press(KeyCode::Down);
        run.press(KeyCode::Esc);
        assert_eq!(run.app.due(Instant::now()), None);
        assert!(run.app.editor.is_none());
        assert_eq!(run.read(PLAN), text);
    }
}

#[test]
fn a_change_leaves_every_other_byte_as_it_was() {
    for (text, now) in [
        ("\u{feff}One\r\nTwo\r\n", "\u{feff}xOne\r\nTwo\r\n"),
        ("One\r\nTwo\n\n", "xOne\r\nTwo\n\n"),
        (
            "---\ntitle:  odd   \n---\nOne\t \n",
            "---\ntitle:  odd   \n---\nxOne\t \n",
        ),
    ] {
        let mut run = plan(text);
        run.keys("x");
        run.press(KeyCode::Esc);
        run.rest();
        assert_eq!(run.shown_file(), now);
    }
}

#[test]
fn what_is_typed_before_the_note_comes_is_not_lost_or_taken_for_keys() {
    let mut run = plan("One\n");
    run.press(KeyCode::Esc);
    run.rest();
    let ask = run.press(KeyCode::Char('e'));
    run.keys("q");
    run.app.paste("uit ");
    run.carry_out(ask);
    assert_eq!(run.editor().lines()[0], "quit One");
}

#[test]
fn a_note_changed_elsewhere_is_left_and_what_was_typed_goes_beside_it() {
    let mut run = plan("One\n");
    run.keys("mine ");
    run.write(PLAN, "Theirs\n");
    run.scan();
    run.rest();
    assert_eq!(run.read(PLAN), "Theirs\n");
    let copy = "Work/Plan (conflict 2026-12-24 14.32).md";
    assert_eq!(run.read(copy), "mine One\n");
    // It is the copy that is written in from here on.
    assert_eq!(run.editor().rel, Path::new(copy));
    run.keys("more ");
    run.press(KeyCode::Esc);
    run.rest();
    assert_eq!(run.read(copy), "mine more One\n");
    assert_eq!(run.read(PLAN), "Theirs\n");
    assert_eq!(run.app.shown.as_ref().unwrap().rel, Path::new(copy));
}

#[test]
fn a_change_from_elsewhere_is_taken_in_while_nothing_is_unsaved() {
    let mut run = plan("One\n");
    run.write(PLAN, "One\nTwo\n");
    run.scan();
    assert_eq!(run.editor().lines(), ["One", "Two", ""]);
    run.keys("x");
    run.rest();
    assert_eq!(run.read(PLAN), "xOne\nTwo\n");
}

#[test]
fn an_older_reading_of_the_folder_does_not_undo_what_is_being_saved() {
    let mut run = plan("One\n");
    let old = run.notes.scan(&Index::default()).unwrap();
    run.keys("x");
    let save = run.app.due(Instant::now() + Duration::from_secs(5));
    run.app.told(Told::Scanned(Box::new(old)));
    assert_eq!(run.editor().lines()[0], "xOne");
    run.keys("y");
    run.app
        .told(perform(&run.notes, &run.index(), save.unwrap()));
    run.scan();
    assert_eq!(run.editor().lines()[0], "xyOne");
    run.rest();
    assert_eq!(run.read(PLAN), "xyOne\n");
}

#[test]
fn a_note_that_cannot_be_saved_stays_open_until_it_is_let_go() {
    use std::os::unix::fs::PermissionsExt;
    let mut run = plan("One\n");
    let folder = run.notes.root.join("Work");
    let allow = |mode| fs::set_permissions(&folder, fs::Permissions::from_mode(mode)).unwrap();
    run.keys("x");
    allow(0o500);
    run.press(KeyCode::Esc);
    run.rest();
    assert_eq!(run.editor().state(), State::Failed);
    assert_eq!(run.editor().lines()[0], "xOne");
    assert!(run.screen().contains("Not saved"));
    run.app.said = None;
    assert!(run.screen().contains("close without saving"));
    allow(0o700);
    run.press(KeyCode::Esc);
    run.rest();
    assert!(run.app.editor.is_none());
    assert_eq!(run.shown_file(), "xOne\n");

    run.open();
    run.keys("y");
    allow(0o500);
    // The first tries to save, and only the second lets go.
    run.control('c');
    run.rest();
    assert!(run.app.editor.is_some());
    run.control('c');
    assert!(run.app.editor.is_none());
    allow(0o700);
    assert_eq!(run.shown_file(), "xOne\n");
}

#[test]
fn what_is_unsaved_when_the_program_ends_is_written() {
    let mut run = plan("One\n");
    run.keys("x");
    let first = run.app.due(Instant::now() + Duration::from_secs(5));
    run.keys("y");
    // In the order the loop would send them.
    let last = run.app.last();
    run.app
        .told(perform(&run.notes, &run.index(), first.unwrap()));
    for ask in last {
        run.app.told(perform(&run.notes, &run.index(), ask));
    }
    // The file is called by its first line, as after closing it.
    assert_eq!(run.read("Work/xyOne.md"), "xyOne\n");
}

#[test]
fn a_letter_of_several_characters_is_one_to_the_caret() {
    let family = "👩\u{200d}👩\u{200d}👧";
    let mut run = plan(&format!("a{family}e\u{301}b\n"));
    run.press(KeyCode::Right);
    run.press(KeyCode::Right);
    assert_eq!(run.editor().caret(), (0, 6));
    run.press(KeyCode::Right);
    assert_eq!(run.editor().caret(), (0, 8));
    run.press(KeyCode::Backspace);
    assert_eq!(run.editor().lines()[0], format!("a{family}b"));
    run.press(KeyCode::Backspace);
    assert_eq!(run.editor().lines()[0], "ab");
    run.control('z');
    run.press(KeyCode::Home);
    run.press(KeyCode::Right);
    run.press(KeyCode::Delete);
    assert!(run.editor().lines()[0].starts_with("ae") || run.editor().lines()[0] == "ab");
}

#[test]
fn an_item_of_a_list_goes_in_and_out() {
    let mut run = plan("- One\n- Two\n1. Three\nText\n");
    run.press(KeyCode::Down);
    run.press(KeyCode::Tab);
    assert_eq!(run.editor().lines()[1], "  - Two");
    run.press(KeyCode::BackTab);
    run.press(KeyCode::BackTab);
    assert_eq!(run.editor().lines()[1], "- Two");
    run.press(KeyCode::Down);
    run.press(KeyCode::Tab);
    assert_eq!(run.editor().lines()[2], "   1. Three");
    run.press(KeyCode::Down);
    run.press(KeyCode::Home);
    run.press(KeyCode::BackTab);
    assert_eq!(run.editor().lines()[3], "Text");
}

#[test]
fn text_is_copied_cut_pasted_and_cleaned() {
    let mut run = plan("One two\n");
    let shift = KeyEvent::new(KeyCode::Right, KeyModifiers::SHIFT);
    for _ in 0..3 {
        run.app.key(shift);
    }
    run.control('c');
    assert_eq!(run.app.copied.take().as_deref(), Some("One"));
    assert!(run.app.editor.is_some(), "that did not close it");
    for _ in 0..3 {
        run.app.key(shift);
    }
    run.control('x');
    assert!(run.app.copied.take().is_some());
    // A terminal sends the ends of lines as returns, and a page can hold anything.
    run.app.paste("a\rb\r\nc\x1b[31m\u{202e}\td");
    let text = run.editor().lines().join("\n");
    assert!(text.contains("a\nb\nc[31m\td"), "{text:?}");
}

#[test]
fn what_a_terminal_would_act_on_is_not_drawn_but_is_kept() {
    let mut run = plan("a\x1b]0;x\x07b\u{202e}c\n");
    let screen = run.screen();
    assert!(!screen.contains(['\x1b', '\x07', '\u{202e}']));
    run.keys("x");
    run.press(KeyCode::Esc);
    run.rest();
    assert_eq!(run.shown_file(), "xa\x1b]0;x\x07b\u{202e}c\n");
}

#[test]
fn the_mouse_puts_the_caret_and_selects_and_nothing_else() {
    let mut run = plan("One two three\n\nFour\n");
    let screen = run.screen();
    // Under what is over the note, and beside the list, which has the words too.
    let (row, column) = screen
        .lines()
        .enumerate()
        .skip(2)
        .find_map(|(row, line)| {
            let column = line[..line.rfind("One two three")?].chars().count();
            (column > 60).then_some((row, column))
        })
        .unwrap();
    let event = |kind, column: usize, row: usize| MouseEvent {
        kind,
        column: u16::try_from(column).unwrap(),
        row: u16::try_from(row).unwrap(),
        modifiers: KeyModifiers::NONE,
    };
    let left = MouseButton::Left;
    run.app
        .mouse(event(MouseEventKind::Down(left), column + 4, row));
    assert_eq!(run.editor().caret(), (0, 4));
    run.app
        .mouse(event(MouseEventKind::Drag(left), column + 7, row));
    run.control('c');
    assert_eq!(run.app.copied.take().as_deref(), Some("two"));
    // On the sidebar.
    let place = run.app.place.clone();
    run.app.mouse(event(MouseEventKind::Down(left), 4, 4));
    assert_eq!(run.app.place, place);
    assert!(run.app.editor.is_some());
}

#[test]
fn a_day_is_written_on_from_its_end_and_made_if_it_is_not_there() {
    let mut run = Run::new(120, 30, &[("Other.md", "# Other\n")]);
    run.open();
    run.keys("Hello");
    run.press(KeyCode::Esc);
    run.rest();
    assert!(
        run.read("Daily/2026-12-24.md")
            .trim_end()
            .ends_with("Hello")
    );
    assert!(run.screen().contains("Hello"));
}

#[test]
fn a_long_note_opens_where_it_was_read_and_goes_back_there() {
    let text: String = (0..400).map(|n| format!("Line {n}\n\n")).collect();
    let mut run = plan(&text);
    run.press(KeyCode::Esc);
    run.rest();
    run.app.column = Column::Note;
    for _ in 0..6 {
        run.press(KeyCode::PageDown);
    }
    let top = run.app.shown.as_ref().unwrap().scroll;
    run.open();
    let (row, _) = run.editor().caret();
    assert!(row.abs_diff(top) <= 1, "{row} and {top}");
    run.press(KeyCode::Esc);
    run.rest();
    assert!(run.screen().contains(&format!("Line {}", row.div_ceil(2))));
}

#[test]
fn one_that_is_too_long_is_not_opened() {
    let text = "x\n".repeat(70_000);
    let mut run = plan(&text);
    assert!(run.app.editor.is_none());
    assert!(run.screen().contains("too long to write in here"));
}

#[test]
fn it_is_drawn_at_any_size_with_every_mark() {
    let text = "---\ntags: [a]\n---\n# Head\n\n- [x] done **bold** *it* ~~no~~ `code` ==hi== #tag [[Link]]\n\n```rust\nfn x() {}\n```\n\n$$\nx\n$$\n\n家族 👩\u{200d}👩\u{200d}👧 long enough a line to be wrapped more than the once in it\n";
    let mut run = plan(text);
    for (width, height) in [(120, 30), (60, 12), (30, 8), (24, 6), (10, 3), (200, 60)] {
        run.terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        run.screen();
        run.control('a');
        run.app
            .key(KeyEvent::new(KeyCode::PageDown, KeyModifiers::SHIFT));
        run.screen();
        run.press(KeyCode::Up);
        run.press(KeyCode::Char('x'));
    }
}

/// How long typing takes in a long note: `cargo test -p russmd-cli --release -- --ignored
/// --nocapture how_long`.
#[test]
#[ignore = "a measurement"]
fn how_long_typing_takes_in_a_long_note() {
    for lines in [500, 2_000, 10_012, 20_000] {
        let text: String = (0..lines)
            .map(|n| match n % 6 {
                0 => format!("## Section {n}\n"),
                2 => format!("- [ ] A task with **bold** and a [[Link {n}]] #tag\n"),
                4 => format!(
                    "{}\n",
                    "The quick brown fox jumps over the lazy dog. ".repeat(3)
                ),
                _ => "\n".to_owned(),
            })
            .collect();
        let started = Instant::now();
        let mut run = plan(&text);
        let opened = started.elapsed();
        assert!(run.app.editor.is_some(), "{lines} are too many");
        let mut time = |code: KeyCode| {
            let mut all: Vec<Duration> = (0..30)
                .map(|_| {
                    let started = Instant::now();
                    run.app.key(KeyEvent::from(code));
                    run.terminal
                        .draw(|frame| draw::draw(&mut run.app, frame))
                        .unwrap();
                    started.elapsed()
                })
                .collect();
            all.sort();
            (all[15], all[29])
        };
        let typed = time(KeyCode::Char('x'));
        let enter = time(KeyCode::Enter);
        let down = time(KeyCode::Down);
        let page = time(KeyCode::PageDown);
        println!(
            "{lines} lines, {} KB, read and opened in {opened:?}. Median and longest of a key \
             and the page after it: letter {typed:?}, return {enter:?}, down {down:?}, page {page:?}",
            text.len() / 1024
        );
    }
}

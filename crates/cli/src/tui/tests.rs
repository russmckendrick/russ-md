//! The terminal version driven by keys against a folder made for the purpose, and drawn
//! on a screen that is only memory.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use russmd_core::dates::Clock;
use russmd_core::theme::{Accent, ThemeTokens};
use tempfile::TempDir;

use super::*;
use crate::args::Places;
use crate::look::Depth;

struct Run {
    _dir: TempDir,
    notes: Notes,
    app: App,
    terminal: Terminal<TestBackend>,
}

impl Run {
    fn new(width: u16, height: u16, files: &[(&str, &str)]) -> Run {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("notes");
        fs::create_dir(&root).unwrap();
        for (rel, text) in files {
            let path = root.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let notes = Notes::open(Places {
            notes: Some(root),
            data_dir: Some(dir.path().join("data")),
            now: Clock::starting_at("2026-12-24T14:32:00"),
        })
        .unwrap();
        let look = Look::theme(&ThemeTokens::paper_light(Accent::default()), Depth::Full);
        let app = App::new(look, "Daily".to_owned(), notes.clock.today(), false);
        let mut run = Run {
            _dir: dir,
            notes,
            app,
            terminal: Terminal::new(TestBackend::new(width, height)).unwrap(),
        };
        run.scan();
        run
    }

    fn scan(&mut self) {
        let found = self.notes.scan(&Index::default()).unwrap();
        self.app.told(Told::Scanned(Box::new(found)));
    }

    fn press(&mut self, code: KeyCode) -> Option<Ask> {
        self.screen();
        self.app.key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    fn keys(&mut self, keys: &str) {
        for character in keys.chars() {
            assert_eq!(self.press(KeyCode::Char(character)), None, "{character}");
        }
    }

    /// Does what a key asked for, as the loop does, and reads the folder again.
    fn carry_out(&mut self, ask: Option<Ask>) {
        let told = perform(&self.notes, ask.unwrap());
        assert!(!matches!(told, Told::Failed(_)));
        self.app.told(told);
        self.scan();
    }

    fn screen(&mut self) -> String {
        self.terminal
            .draw(|frame| draw::draw(&mut self.app, frame))
            .unwrap();
        let buffer = self.terminal.backend().buffer();
        let width = usize::from(buffer.area.width);
        buffer
            .content
            .chunks(width)
            .map(|row| {
                let line: String = row.iter().map(|cell| cell.symbol()).collect();
                format!("{}\n", line.trim_end())
            })
            .collect()
    }

    fn read(&self, rel: &str) -> String {
        fs::read_to_string(self.notes.root.join(rel)).unwrap()
    }
}

const TODAY: &str = "# Thursday 24 December 2026\n\n## Todo\n\n- [ ] Post the cards\n\n## 09:15\n\nQuiet morning.\n";
const PLAN: &str = "# Plan\n\nThe budget is agreed.\n\n- [ ] Ask Sam\n- [x] Draft\n";

fn sample() -> Vec<(&'static str, &'static str)> {
    vec![
        ("Daily/2026-12-24.md", TODAY),
        (
            "Daily/2026-12-20.md",
            "# Sunday 20 December 2026\n\nWrapped.\n",
        ),
        ("Work/Plan.md", PLAN),
    ]
}

#[test]
fn it_opens_on_today_and_goes_through_the_days_there_are() {
    let mut run = Run::new(80, 20, &sample());
    let screen = run.screen();
    assert!(screen.starts_with("  Today   Todo 2   Notes"), "{screen}");
    assert!(screen.contains("☐ Post the cards"), "{screen}");
    run.press(KeyCode::Left);
    assert!(run.screen().contains("Wrapped."));
    // There is no day before it, and today is the last.
    run.press(KeyCode::Left);
    assert!(run.screen().contains("Wrapped."));
    run.press(KeyCode::Right);
    run.press(KeyCode::Right);
    assert!(run.screen().contains("Quiet morning."));
}

#[test]
fn a_day_with_nothing_written_says_so_and_can_be_written_in() {
    let mut run = Run::new(80, 20, &[]);
    assert!(run.screen().contains("Nothing is written here yet"));
    run.keys("ahello q");
    assert!(run.screen().contains("Add to today  hello q"));
    let ask = run.press(KeyCode::Enter);
    run.carry_out(ask);
    assert!(
        run.read("Daily/2026-12-24.md")
            .ends_with("## 14:32\n\nhello q\n")
    );
    let screen = run.screen();
    assert!(screen.contains("hello q"), "{screen}");
    assert!(
        screen.contains("Added an entry to Daily/2026-12-24.md"),
        "{screen}"
    );
}

#[test]
fn what_is_typed_can_go_elsewhere_and_a_paste_is_several_todos() {
    let mut run = Run::new(80, 20, &[]);
    run.keys("a");
    run.app.paste("One\nTwo");
    run.press(KeyCode::Tab);
    assert!(run.screen().contains("Todo for today  One⏎Two"));
    let ask = run.press(KeyCode::Enter);
    run.carry_out(ask);
    assert!(
        run.read("Daily/2026-12-24.md")
            .contains("- [ ] One\n- [ ] Two\n")
    );

    run.keys("nBudget");
    let ask = run.press(KeyCode::Enter);
    run.carry_out(ask);
    assert_eq!(run.read("Inbox/Budget.md"), "# Budget\n");

    // Nothing typed is nothing to save, and esc saves nothing.
    run.keys("t");
    assert_eq!(run.press(KeyCode::Enter), None);
    run.keys("tlost");
    assert_eq!(run.press(KeyCode::Esc), None);
    assert!(!run.screen().contains("lost"));
}

#[test]
fn a_todo_is_ticked_stays_and_can_be_cleared() {
    let mut run = Run::new(80, 20, &sample());
    run.keys("2");
    let screen = run.screen();
    assert!(screen.contains("2 to do, in 2 notes"), "{screen}");
    assert!(!screen.contains("Draft"), "{screen}");
    run.keys("j");
    let ask = run.press(KeyCode::Char(' '));
    run.carry_out(ask);
    assert!(run.read("Work/Plan.md").contains("- [x] Ask Sam"));
    let screen = run.screen();
    assert!(screen.contains("1 to do, in 1 note\n"), "{screen}");
    assert!(screen.contains("☑ Ask Sam"), "{screen}");
    // The keys are still at the foot: there is nothing to say of a tick.
    assert!(screen.contains("space tick"), "{screen}");
    let ask = run.press(KeyCode::Char(' '));
    run.carry_out(ask);
    assert_eq!(run.read("Work/Plan.md"), PLAN);

    let ask = run.press(KeyCode::Char(' '));
    run.carry_out(ask);
    run.keys("12");
    assert!(!run.screen().contains("Ask Sam"));
    run.keys("c");
    let screen = run.screen();
    assert!(
        screen.contains("☑ Ask Sam") && screen.contains("☑ Draft"),
        "{screen}"
    );
}

#[test]
fn a_todo_that_has_gone_is_not_ticked() {
    let mut run = Run::new(80, 20, &sample());
    run.keys("2j");
    let ask = run.press(KeyCode::Char(' ')).unwrap();
    fs::write(run.notes.root.join("Work/Plan.md"), "# Plan\n\nAll new.\n").unwrap();
    let told = perform(&run.notes, ask);
    assert!(matches!(told, Told::Failed(_)));
    assert_eq!(run.read("Work/Plan.md"), "# Plan\n\nAll new.\n");
    run.app.told(told);
    run.scan();
    assert!(run.screen().contains("no longer in the note"));
}

#[test]
fn notes_are_searched_as_they_are_typed_and_read() {
    let mut run = Run::new(120, 24, &sample());
    run.keys("/budget");
    let screen = run.screen();
    assert!(screen.contains("/ budget"), "{screen}");
    assert!(screen.contains("1 note"), "{screen}");
    // The note is beside the list.
    assert!(screen.contains("☐ Ask Sam"), "{screen}");
    run.press(KeyCode::Enter);
    run.press(KeyCode::Enter);
    let screen = run.screen();
    assert!(screen.contains("  Work / Plan\n"), "{screen}");
    assert_eq!(
        run.app.key(KeyEvent::from(KeyCode::Char('o'))),
        Some(Ask::Open("russmd://open?note=Work/Plan.md".to_owned()))
    );
    assert_eq!(
        run.app.key(KeyEvent::from(KeyCode::Char('e'))),
        Some(Ask::Edit("Work/Plan.md".into()))
    );
    run.press(KeyCode::Esc);
    run.press(KeyCode::Esc);
    assert!(run.screen().contains("3 notes"));
    run.keys("/zzz");
    assert!(run.screen().contains("No note holds that"));
}

#[test]
fn a_note_that_goes_while_it_is_read_closes() {
    let mut run = Run::new(80, 20, &sample());
    run.keys("3/plan");
    run.press(KeyCode::Enter);
    run.press(KeyCode::Enter);
    fs::remove_file(run.notes.root.join("Work/Plan.md")).unwrap();
    run.scan();
    assert!(run.screen().contains("That note is no longer there"));
}

#[test]
fn a_page_left_on_today_goes_on_at_midnight() {
    let mut run = Run::new(80, 20, &sample());
    let tomorrow = russmd_core::dates::add_days(run.app.today, 1);
    assert!(run.app.tick(tomorrow));
    let screen = run.screen();
    assert!(screen.contains("Friday 25 December 2026"), "{screen}");
    assert!(screen.contains("Nothing is written here yet"), "{screen}");
}

#[test]
fn every_page_is_drawn_at_any_size() {
    let long: String = (0..200).fold("# Long\n\n".to_owned(), |text, number| {
        text + &format!("- [ ] Item {number} with some words after it\n")
    });
    let mut files = sample();
    files.push(("Long.md", &long));
    let mut run = Run::new(80, 20, &files);
    for (width, height) in [(1, 1), (24, 5), (30, 8), (89, 12), (95, 40), (240, 60)] {
        run.terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        for keys in ["1", "2", "G", "g", "3", "G", "/item", "?"] {
            run.keys(keys);
            run.screen();
        }
        for code in [
            KeyCode::Esc,
            KeyCode::Enter,
            KeyCode::Enter,
            KeyCode::PageDown,
            KeyCode::End,
            KeyCode::Esc,
            KeyCode::Esc,
        ] {
            run.press(code);
            run.screen();
        }
    }
}

#[test]
fn the_chosen_row_is_always_in_view() {
    let long: String = (0..60).fold("# Long\n\n".to_owned(), |text, number| {
        text + &format!("- [ ] Item {number:02}\n")
    });
    let mut run = Run::new(60, 14, &[("Long.md", &long)]);
    run.keys("2");
    for number in 0..60 {
        let screen = run.screen();
        assert!(screen.contains(&format!("Item {number:02}")), "{screen}");
        run.keys("j");
    }
    for number in (0..59).rev() {
        run.keys("k");
        assert!(run.screen().contains(&format!("Item {number:02}")));
    }
}

#[test]
fn the_worker_writes_before_it_ends() {
    let run = Run::new(80, 20, &[]);
    let (jobs, todo) = mpsc::channel();
    let (tell, told) = mpsc::channel();
    jobs.send(Job::Scan).unwrap();
    jobs.send(Job::Do(Ask::Add(To::Entry, "one".to_owned())))
        .unwrap();
    jobs.send(Job::Do(Ask::Add(To::Entry, "two".to_owned())))
        .unwrap();
    drop(jobs);
    work(&run.notes, &todo, &tell);
    assert!(last_trouble(&told).is_none());
    let note = run.read("Daily/2026-12-24.md");
    assert!(note.contains("one") && note.contains("two"), "{note}");
}

#[test]
fn an_edit_keeps_what_the_note_said() {
    let run = Run::new(80, 20, &sample());
    let rel = Path::new("Work/Plan.md");
    run.notes
        .while_edited(rel, |path| fs::write(path, "# Plan\n\nNew.\n").unwrap())
        .unwrap();
    let history = russmd_core::history::History::new(&run.notes.data_dir, &run.notes.root);
    let versions = history.versions(rel).unwrap();
    assert_eq!(versions.len(), 1);
    assert_eq!(history.read(rel, &versions[0].id).unwrap(), PLAN);
}

#[test]
fn another_theme_is_drawn_at_once() {
    let mut run = Run::new(80, 20, &[("Daily/2026-12-24.md", "# Today\n\nSome text\n")]);
    run.screen();
    let sheet = |run: &Run| run.terminal.backend().buffer()[(0, 5)].bg;
    let light = sheet(&run);
    let dark = ThemeTokens::paper_dark(Accent::default());
    run.app.restyle(Look::theme(&dark, Depth::Full));
    let screen = run.screen();
    assert!(screen.contains("Some text"), "{screen}");
    assert_ne!(sheet(&run), light);
}

#[test]
fn s_goes_through_the_searches_kept_in_the_app() {
    let mut run = Run::new(100, 24, &sample());
    run.keys("3s");
    assert!(run.screen().contains("No searches are kept"));
    let mut settings = Settings::default();
    settings.keep_search("Money", "budget changed:year");
    settings.keep_search("", "wrapped");
    run.app.searches = settings.searches;
    run.app.said = None;
    run.keys("s");
    // It goes by its name, and finds what its words do.
    let screen = run.screen();
    assert!(screen.contains("/ Money"), "{screen}");
    assert_eq!(run.app.matched, 1);
    run.keys("s");
    assert!(run.screen().contains("/ wrapped"));
    assert_eq!(run.app.hits[0].rel, Path::new("Daily/2026-12-20.md"));
    run.keys("s");
    assert_eq!(run.app.matched, 3);
}

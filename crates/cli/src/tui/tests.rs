//! The terminal version driven by keys against a folder made for the purpose, and drawn
//! on a screen that is only memory.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod board;
mod calendar;
mod cards;
mod comforts;
mod diagrams;
mod drawing;
mod dressing;
mod exploring;
mod exporting;
mod files;
mod filing;
mod finding;
mod folding;
mod importing;
mod listing;
mod mentioning;
mod moving_text;
mod note_board;
mod organising;
mod outside;
mod over;
mod past;
mod pasting;
mod preferences;
mod reaching;
mod saved;
mod spelling;
mod tagging;
mod templates;
mod typing;
mod writing;

use std::fs;
use std::rc::Rc;

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use russmd_core::dates::Clock;
use russmd_core::theme::{Accent, ThemeTokens};
use tempfile::TempDir;

use super::app::{Column, Place};
use super::*;
use crate::args::Places;
use crate::look::Depth;

struct Run {
    /// It goes with the last page that is of anything in it.
    _dir: Rc<TempDir>,
    notes: Arc<Notes>,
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
        // What is asked of the checker is tested by itself.
        let data = dir.path().join("data");
        let settings = Settings {
            spell_check: false,
            ..Settings::default()
        };
        settings.save(&data).unwrap();
        let notes = Notes::open(Places {
            notes: Some(root),
            data_dir: Some(data),
            clients_home: None,
            now: Clock::starting_at("2026-12-24T14:32:00"),
        })
        .unwrap();
        let look = Look::theme(&ThemeTokens::pro_light(Accent::default()), Depth::Full);
        let mut app = App::new(
            look,
            Settings::clone(&notes.settings()),
            notes.clock.today(),
        );
        app.clock = notes.clock;
        app.root.clone_from(&notes.root);
        let mut run = Run {
            _dir: Rc::new(dir),
            notes: Arc::new(notes),
            app,
            terminal: Terminal::new(TestBackend::new(width, height)).unwrap(),
        };
        run.scan();
        run
    }

    fn scan(&mut self) {
        let found = self.notes.scan(&Index::default()).unwrap();
        self.notes.keep_own_templates(&found.library).unwrap();
        self.app.told(Told::Scanned(Box::new(found)));
    }

    fn index(&self) -> Arc<Index> {
        let found = self.app.found.as_ref();
        found.map(|found| found.index.clone()).unwrap_or_default()
    }

    fn press(&mut self, code: KeyCode) -> Option<Ask> {
        self.screen();
        self.app.key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    fn control(&mut self, letter: char) {
        self.screen();
        let key = KeyEvent::new(KeyCode::Char(letter), KeyModifiers::CONTROL);
        assert_eq!(self.app.key(key), None);
    }

    fn keys(&mut self, keys: &str) {
        for character in keys.chars() {
            assert_eq!(self.press(KeyCode::Char(character)), None, "{character}");
        }
    }

    /// Does what a key asked for, as the loop does, and reads the folder again.
    fn carry_out(&mut self, ask: Option<Ask>) {
        let told = perform(&self.notes, &self.index(), ask.unwrap());
        if let Told::Failed(problem) | Told::Changed(Err(problem)) = &told {
            panic!("{problem}");
        }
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
    assert!(screen.contains("Thursday 24 December 2026"), "{screen}");
    assert!(screen.contains("☐ Post the cards"), "{screen}");
    // A day at a time, as in the app, whether or not it has a note.
    run.keys("[");
    let screen = run.screen();
    assert!(
        screen.contains("No note for Wednesday 23 December 2026"),
        "{screen}"
    );
    assert!(screen.contains("↩ start this day’s note"), "{screen}");
    run.keys("[[[");
    assert!(run.screen().contains("Wrapped."));
    run.keys("]]]]");
    assert!(run.screen().contains("Quiet morning."));
}

#[test]
fn all_notes_leaves_out_the_daily_ones_unless_the_app_lists_them() {
    let mut files = sample();
    files.push((
        "Daily/2026-12-22.md",
        "# Tuesday 22 December 2026\n\n## Todo\n\n",
    ));
    let mut run = Run::new(120, 20, &files);
    // One with nothing written in it says so, once it is asked for.
    assert!(!run.screen().contains("Nothing written yet"));
    run.app.settings_are(Settings {
        show_empty_days: true,
        ..Settings::default()
    });
    let screen = run.screen();
    assert!(screen.contains("Nothing written yet"), "{screen}");
    run.keys("3");
    assert_eq!(run.app.matched, 1);
    assert!(!run.screen().contains("Sunday 20"));
    // A search is still of every note.
    run.keys("/wrapped");
    assert_eq!(run.app.hits[0].rel, Path::new("Daily/2026-12-20.md"));
    run.press(KeyCode::Esc);
    run.app.settings_are(Settings {
        days_in_all_notes: true,
        ..Settings::default()
    });
    assert_eq!(run.app.matched, 4);
    run.app.settings_are(Settings::default());
    assert_eq!(run.app.matched, 1);

    let mut run = Run::new(120, 20, &sample()[..2]);
    run.keys("3");
    assert!(run.screen().contains("No notes but the daily ones yet"));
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
    assert!(screen.contains("1 to do, in 1 note"), "{screen}");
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
    let told = perform(&run.notes, &run.index(), ask);
    assert!(matches!(told, Told::Changed(Err(_))));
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
    assert_eq!(run.app.column, Column::Note);
    assert!(!screen.contains("Work / Plan"), "{screen}");
    // Its name is over it once its title has gone out of view.
    let long = format!("{PLAN}{}", "\nMore.\n".repeat(40));
    fs::write(run.notes.root.join("Work/Plan.md"), long).unwrap();
    run.scan();
    run.keys("G");
    assert!(run.screen().contains("Work / Plan"));
    assert_eq!(
        run.app.key(KeyEvent::from(KeyCode::Char('o'))),
        Some(Ask::Open("russmd://open?note=Work/Plan.md".to_owned()))
    );
    assert_eq!(
        run.app.key(KeyEvent::from(KeyCode::Char('E'))),
        Some(Ask::Edit("Work/Plan.md".into()))
    );
    run.press(KeyCode::Esc);
    assert_eq!(run.app.place, Place::All);
    assert!(run.screen().contains("1 note"));
    // Back to where it was begun.
    run.press(KeyCode::Esc);
    assert_eq!(run.app.place, Place::Today);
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
    for (width, height) in [
        (1, 1),
        (24, 6),
        (30, 8),
        (71, 12),
        (72, 12),
        (115, 40),
        (240, 60),
    ] {
        run.terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        for keys in [
            "1", "2", "G", "g", "3", "G", "hG", "4", "3b", "b", "v", "vz", "z", "/item", "?",
        ] {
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
    assert!(last_trouble(&run.app, &told).is_none());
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
    let dark = ThemeTokens::pro_dark(Accent::default());
    run.app.restyle(Look::theme(&dark, Depth::Full));
    let screen = run.screen();
    assert!(screen.contains("Some text"), "{screen}");
    assert_ne!(sheet(&run), light);
}

#[test]
fn a_search_keeps_to_a_folder_and_says_when_there_is_none() {
    let mut run = Run::new(120, 24, &sample());
    run.keys("/in:Work");
    assert_eq!(run.app.matched, 1);
    assert_eq!(run.app.hits[0].rel, Path::new("Work/Plan.md"));
    run.keys(" -budget");
    assert!(run.app.hits.is_empty());
    assert!(run.screen().contains("No note holds that"));
    run.press(KeyCode::Esc);
    run.keys("/in:Wrok");
    let screen = run.screen();
    assert!(screen.contains("Nothing is in a folder called"), "{screen}");
    // The name is on the next line of a narrow column, and not cut off.
    assert!(screen.contains("“Wrok”"), "{screen}");
}

#[test]
fn s_goes_through_the_searches_kept_in_the_app() {
    let mut run = Run::new(100, 24, &sample());
    run.keys("3s");
    assert!(run.screen().contains("No searches are kept"));
    let mut settings = Settings::default();
    settings.keep_search("Money", "budget");
    settings.keep_search("", "wrapped");
    run.app.settings_are(settings);
    run.app.said = None;
    run.keys("s");
    // It goes by its name, and finds what its words do.
    let screen = run.screen();
    assert!(
        screen.contains("▌Money") || screen.contains("Money  "),
        "{screen}"
    );
    assert_eq!(run.app.matched, 1);
    run.keys("s");
    assert_eq!(run.app.place_name(), "wrapped");
    assert_eq!(run.app.hits[0].rel, Path::new("Daily/2026-12-20.md"));
    // After the last of them come all the notes, without the daily ones.
    run.keys("s");
    assert_eq!(run.app.place, Place::All);
    assert_eq!(run.app.matched, 1);
}

const PAGE: &str = "---\nsaved: 2026-12-20T10:00:00\n---\n# On type\n\n[On type](https://example.com/type \"example.com \u{b7} About type\")\n";

fn filed() -> Vec<(&'static str, &'static str)> {
    let mut files = sample();
    files.extend([
        (
            "Work/Clients/Acme.md",
            "# Acme\n\nCall them. #work/clients\n",
        ),
        ("Home/Boiler.md", "# Boiler\n\nServiced in May. #home\n"),
        ("Inbox/Idea.md", "# Idea\n\nA shed.\n"),
    ]);
    files
}

#[test]
fn the_three_columns_are_side_by_side_and_the_keyboard_goes_between_them() {
    let mut run = Run::new(140, 30, &filed());
    let screen = run.screen();
    for there in [
        "Russ.MD",
        "All notes",
        "Folders",
        "Tags",
        "Daily notes",
        "Quiet morning.",
    ] {
        assert!(screen.contains(there), "{there}: {screen}");
    }
    assert_eq!(run.app.column, Column::Note);
    // Left from the note is the list, and from there the sidebar, where moving is choosing.
    run.press(KeyCode::Left);
    run.press(KeyCode::Left);
    assert_eq!(run.app.column, Column::Sidebar);
    run.keys("j");
    assert_eq!(run.app.place, Place::All);
    assert!(run.screen().contains("4 notes"));
    run.keys("j");
    let screen = run.screen();
    assert!(screen.contains("1 note"), "{screen}");
    assert!(screen.contains("A shed."), "{screen}");
    run.press(KeyCode::Enter);
    run.press(KeyCode::Enter);
    assert_eq!(run.app.column, Column::Note);
    run.press(KeyCode::Tab);
    assert_eq!(run.app.column, Column::Sidebar);
    run.press(KeyCode::BackTab);
    assert_eq!(run.app.column, Column::Note);
    // One that is hidden is there while it has the keyboard.
    run.keys("b");
    assert!(!run.screen().contains("Folders"));
    run.keys("hh");
    assert!(run.screen().contains("Folders"));
    run.keys("l");
    assert!(!run.screen().contains("Folders"));
    run.keys("v");
    let screen = run.screen();
    assert_eq!(run.app.column, Column::Note);
    assert!(!screen.contains("1 note"), "{screen}");
    run.keys("h");
    assert!(run.screen().contains("1 note"));
    // And back to all three, then the note alone.
    run.keys("bv");
    let screen = run.screen();
    assert!(screen.contains("Folders") && screen.contains("1 note"));
    run.keys("z");
    let screen = run.screen();
    assert!(!screen.contains("Folders") && !screen.contains("1 note"));
    assert!(screen.contains("A shed."), "{screen}");
    run.keys("z");
    assert!(run.screen().contains("Folders"));
}

#[test]
fn a_folder_and_a_tag_open_in_the_sidebar_and_list_what_is_in_them() {
    let mut run = Run::new(140, 40, &filed());
    run.press(KeyCode::Left);
    run.press(KeyCode::Left);
    run.keys("G");
    // The last is the Trash, and over it the tag that holds another.
    assert_eq!(run.app.place, Place::Trash);
    run.keys("k");
    assert_eq!(run.app.place, Place::Tag("work".to_owned()));
    assert!(!run.screen().contains("#clients"));
    run.press(KeyCode::Right);
    let screen = run.screen();
    assert!(screen.contains("▾ #work"), "{screen}");
    assert!(screen.contains("#clients"), "{screen}");
    run.keys("j");
    assert_eq!(run.app.place, Place::Tag("work/clients".to_owned()));
    assert_eq!(run.app.hits.len(), 1);
    // Back is the one it is in, and then that one closes.
    run.press(KeyCode::Left);
    assert_eq!(run.app.place, Place::Tag("work".to_owned()));
    run.press(KeyCode::Left);
    assert!(run.screen().contains("▸ #work"));

    while run.app.place != Place::Folder("Work".into()) {
        run.keys("k");
    }
    assert_eq!(run.app.matched, 2);
    run.keys(" j");
    assert_eq!(run.app.place, Place::Folder("Work/Clients".into()));
    assert!(run.screen().contains("Work / Clients"));
    // A folder that goes is left.
    fs::remove_dir_all(run.notes.root.join("Work/Clients")).unwrap();
    run.scan();
    assert_eq!(run.app.place, Place::All);
}

#[test]
fn a_note_keeps_its_place_until_another_is_chosen() {
    let long: String = (0..200).fold("# Long\n\n".to_owned(), |text, number| {
        text + &format!("Line {number}\n\n")
    });
    let mut run = Run::new(140, 20, &[("Long.md", &long), ("Short.md", "# Short\n")]);
    run.keys("3");
    while run.app.shown.as_ref().unwrap().rel != Path::new("Long.md") {
        run.keys("j");
    }
    // Space reads on from the list.
    run.keys(" ");
    run.screen();
    let scroll = run.app.shown.as_ref().unwrap().scroll;
    assert!(scroll > 0);
    run.scan();
    run.press(KeyCode::Enter);
    run.screen();
    assert_eq!(run.app.shown.as_ref().unwrap().scroll, scroll);
}

#[test]
fn links_are_listed_and_opened_on_the_web() {
    let mut run = Run::new(140, 24, &filed());
    let page = russmd_core::link::address("https://example.com/type").unwrap();
    fs::create_dir_all(run.notes.root.join("Links")).unwrap();
    fs::write(run.notes.root.join("Links/On type.md"), PAGE).unwrap();
    run.scan();
    run.keys("4");
    let screen = run.screen();
    assert!(screen.contains("1 link"), "{screen}");
    assert_eq!(
        run.app.key(KeyEvent::from(KeyCode::Char('o'))),
        Some(Ask::Open(page))
    );
    // `e` is for a note. A saved page is read, and is asked for if it is not here.
    let ask = run.app.key(KeyEvent::from(KeyCode::Char('e')));
    assert!(matches!(ask, Some(Ask::FetchText { .. })), "{ask:?}");
}

#[test]
fn the_list_of_keys_scrolls_in_a_short_window() {
    let mut run = Run::new(80, 24, &sample());
    run.keys("?");
    let screen = run.screen();
    assert!(screen.contains("Another column") && screen.contains("for the rest"));
    assert!(!screen.contains("or in your $EDITOR"), "{screen}");
    for _ in 0..60 {
        run.keys("j");
    }
    assert!(run.screen().contains("or in your $EDITOR"));
    // Any other key puts it away, and does nothing else.
    run.keys("2");
    assert_eq!(run.app.place, Place::Today);
    assert!(!run.screen().contains("or in your $EDITOR"));
}

//! Importing from Bear, and links from a browser.

use russmd_core::importing::Kind;

use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

use super::*;
use crate::tui::app::{Spot, Stage};

const LINKS: &str = "url,title,folder\nhttps://a.example/,Bread,Recipes\n\
                     https://a.example/,Bread again,Recipes\nhttps://b.example/,Fonts,\n";

fn notes() -> Run {
    Run::new(110, 40, &[("Daily/2026-12-24.md", TODAY)])
}

impl Run {
    fn outside(&self, name: &str, text: &str) -> PathBuf {
        let path = self.notes.data_dir.with_file_name(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    }

    fn ask_for(&mut self, name: &str) {
        self.keys(":");
        self.keys(name);
        assert_eq!(self.press(KeyCode::Enter), None);
    }

    /// Reads what the box asks for, as the loop does.
    fn read_it(&mut self) {
        let Some(Ask::ReadImport { kind, paths }) = self.press(KeyCode::Enter) else {
            panic!("nothing is to be read");
        };
        let (found, folder) = self.notes.read_import(kind, &paths);
        self.app.told(Told::ImportRead { found, folder });
    }

    /// Clicks on a cell of the page.
    fn click_cell(&mut self, column: u16, row: u16) {
        let kind = MouseEventKind::Down(MouseButton::Left);
        let modifiers = KeyModifiers::NONE;
        let event = MouseEvent {
            kind,
            column,
            row,
            modifiers,
        };
        assert_eq!(self.app.mouse(event), None);
    }

    fn write_it(&mut self) {
        assert_eq!(self.press(KeyCode::Enter), Some(Ask::Import));
        let (found, choices) = self.app.import_to_write().unwrap();
        let done = self.notes.import(*found, choices, &|_| {});
        self.app.told(Told::Imported(done));
        self.scan();
    }
}

#[test]
fn notes_from_bear_are_looked_at_and_then_brought() {
    let mut run = notes();
    run.outside("My export/Plan.md", "# Plan\n\n#work\n");
    run.outside("My export/Bread.md", "# Bread\n\nFlour.\n");
    let folder = run.notes.data_dir.with_file_name("My export");
    run.ask_for("import from bear");
    assert!(run.screen().contains("Type its path, or drop it here"));
    // Nothing is typed, so there is nothing to read.
    assert_eq!(run.press(KeyCode::Enter), None);
    // As a terminal writes what is dropped on it.
    let dropped = folder.display().to_string().replace(' ', "\\ ");
    run.app.paste(&dropped);
    run.read_it();
    let screen = run.screen();
    for said in [
        "Import from Bear",
        "2 notes",
        "My export, with 1 tag",
        "Make folders from tags",
        "On ━●",
        "The notes go in a new folder called Bear.",
        "↩ Import",
    ] {
        assert!(screen.contains(said), "{said}: {screen}");
    }
    assert!(!run.notes.root.join("Bear").exists());

    run.keys(" ");
    assert!(run.screen().contains("Off ●━"));
    run.write_it();
    let screen = run.screen();
    assert!(screen.contains("2 notes imported"), "{screen}");
    assert!(screen.contains("In the folder Bear"), "{screen}");
    assert!(run.notes.root.join("Bear/Plan.md").is_file());

    assert_eq!(run.press(KeyCode::Enter), None);
    assert_eq!(run.app.place, Place::Folder("Bear".into()));
    assert!(run.app.importing.is_none());
    assert!(run.screen().contains("Bread"));
}

#[test]
fn links_are_imported_from_settings() {
    let mut run = notes();
    let file = run.outside("links.csv", LINKS);
    run.settings(Pane::Links);
    run.row("From another app");
    assert_eq!(run.press(KeyCode::Enter), None);
    run.app.paste(&file.display().to_string());
    run.read_it();
    let screen = run.screen();
    for said in [
        "2 links",
        "links.csv, with 1 collection",
        "Make collections from folders",
        "Left out",
        "1 link in the file more than once",
    ] {
        assert!(screen.contains(said), "{said}: {screen}");
    }
    run.write_it();
    let screen = run.screen();
    assert!(screen.contains("2 links imported"), "{screen}");
    assert!(screen.contains("↩ Show Links"), "{screen}");
    run.press(KeyCode::Enter);
    assert_eq!(run.app.place, Place::Links);
    assert!(run.app.panes.is_none());
    assert!(run.notes.root.join("Links/Recipes").is_dir());
}

#[test]
fn a_file_that_cannot_be_read_says_why_and_another_can_be_chosen() {
    let mut run = notes();
    let file = run.outside("links.csv", "one,two\n1,2\n");
    run.ask_for("import links");
    run.app.paste(&file.display().to_string());
    run.read_it();
    let screen = run.screen();
    assert!(screen.contains("Nothing was imported"), "{screen}");
    assert!(screen.contains("there are no links in it"), "{screen}");
    assert!(screen.contains("↩ Choose Another…"), "{screen}");
    run.press(KeyCode::Enter);
    assert!(run.screen().contains("Type its path"));
    assert_eq!(run.press(KeyCode::Esc), None);
    assert!(run.app.importing.is_none());
}

#[test]
fn an_import_that_is_put_away_goes_on_and_is_told_of() {
    let mut run = notes();
    let file = run.outside("links.csv", LINKS);
    run.ask_for("import links");
    run.app.paste(&file.display().to_string());
    run.read_it();
    assert_eq!(run.press(KeyCode::Enter), Some(Ask::Import));
    let (found, choices) = run.app.import_to_write().unwrap();
    run.app.told(Told::ImportWritten(1));
    let screen = run.screen();
    assert!(screen.contains("Importing…"), "{screen}");
    assert!(screen.contains("1 of 2 links"), "{screen}");
    run.press(KeyCode::Esc);
    assert!(!run.screen().contains("Importing…"));
    // Asking for another brings back the one that is being written.
    run.ask_for("import from bear");
    assert!(run.screen().contains("1 of 2 links"));
    run.press(KeyCode::Esc);
    let done = run.notes.import(*found, choices, &|_| {});
    run.app.told(Told::Imported(done));
    assert!(run.screen().contains("2 links imported. In 1 collection"));
}

#[test]
fn what_was_read_for_a_box_that_was_closed_is_dropped() {
    let mut run = notes();
    let file = run.outside("links.csv", LINKS);
    let (found, folder) = run.notes.read_import(Kind::Links, &[file]);
    run.ask_for("import from bear");
    run.app.told(Told::ImportRead { found, folder });
    let import = run.app.importing.as_ref().unwrap();
    assert!(matches!(import.stage, Stage::Asking(_)));
}

#[test]
fn a_click_turns_a_switch_and_one_beside_the_box_closes_it() {
    let mut run = notes();
    let file = run.outside("links.csv", LINKS);
    run.ask_for("import links");
    run.app.paste(&file.display().to_string());
    // What has been typed is not lost to a click beside it.
    run.screen();
    run.click_cell(1, 38);
    assert!(run.app.importing.is_some());
    run.read_it();
    let (x, y) = run.place_of(&Spot::ImportSwitch(0));
    run.click_cell(x, y);
    assert!(run.screen().contains("Off ●━"));
    run.click_cell(1, 38);
    assert!(run.app.importing.is_none());
}

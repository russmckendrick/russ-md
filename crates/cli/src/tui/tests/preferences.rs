//! Settings: the same panes and settings as the app has, kept where the app keeps them.

use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Position;
use russmd_core::access::AccessLevel;
use russmd_core::activity::{self, Change, Entry};
use russmd_core::clients::{Places as Homes, Server, State};
use russmd_core::connecting::{self, Client};
use russmd_core::settings::Hotkey;
use russmd_core::theme::Highlight;

use super::*;
use crate::notes::Setting;
use crate::tui::app::PaneHas as Has;

fn notes() -> Run {
    Run::new(
        140,
        44,
        &[
            ("Daily/2026-12-24.md", TODAY),
            ("Work/Plan.md", PLAN),
            ("Work/Pay/Wages.md", "# Wages\n"),
            ("Home/Garden.md", "# Garden\n"),
            ("Templates/Meeting.md", "# {{title}}\n"),
        ],
    )
}

impl Run {
    /// Opens Settings at a pane, with the keyboard in its rows.
    pub(super) fn settings(&mut self, pane: Pane) {
        let ask = self.press(KeyCode::Char(','));
        assert_eq!(ask, Some(Ask::ReadFacts));
        self.tell(ask);
        while self.app.panes.as_ref().unwrap().pane != pane {
            self.press(KeyCode::Down);
        }
        self.press(KeyCode::Enter);
    }

    /// Does what was asked for, and nothing more.
    pub(super) fn tell(&mut self, ask: Option<Ask>) {
        let told = perform(&self.notes, &self.index(), ask.unwrap());
        self.app.told(told);
    }

    /// Goes to the row with this name.
    pub(super) fn row(&mut self, name: &str) {
        self.press(KeyCode::Home);
        for _ in 0..80 {
            if self.app.chosen_row().is_some_and(|row| row.name == name) {
                self.screen();
                return;
            }
            self.press(KeyCode::Down);
        }
        panic!("no row is called {name}");
    }

    fn about(&self) -> String {
        self.app.chosen_row().unwrap().about
    }

    /// Types something in place of what is in the row.
    fn retype(&mut self, text: &str) -> Option<Ask> {
        for _ in 0..40 {
            self.press(KeyCode::Backspace);
        }
        self.keys(text);
        self.press(KeyCode::Enter)
    }

    fn in_file(&self) -> Settings {
        Settings::load(&self.notes.data_dir).unwrap()
    }

    /// Does what has been waiting to be asked for.
    fn catch_up(&mut self) {
        while let Some(ask) = self.app.due(Instant::now()) {
            let reads = !ask.leaves_notes();
            self.tell(Some(ask));
            if reads {
                self.scan();
            }
        }
    }

    fn click_beside(&mut self, text: &str, line: &str) -> Option<Ask> {
        let screen = self.screen();
        let row = screen.lines().position(|row| row.contains(line)).unwrap();
        let on = screen.lines().nth(row).unwrap();
        let column = on[..on.rfind(text).unwrap()].chars().count();
        let at = Position::new(u16::try_from(column).unwrap(), u16::try_from(row).unwrap());
        self.app.mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: at.x,
            row: at.y,
            modifiers: KeyModifiers::NONE,
        })
    }
}

#[test]
fn the_panes_are_the_apps_and_esc_goes_back_a_step() {
    let mut run = notes();
    let ask = run.press(KeyCode::Char(','));
    run.tell(ask);
    let screen = run.screen();
    let mut from = 0;
    for pane in Pane::ALL {
        let at = screen[from..].find(pane.label());
        from += at.unwrap_or_else(|| panic!("{} is not there", pane.label()));
    }
    assert!(screen.contains("Reopen the last note"), "{screen}");
    // None of the notes shows through.
    assert!(!screen.contains("Quiet morning"), "{screen}");

    run.press(KeyCode::Enter);
    assert!(run.app.panes.as_ref().unwrap().in_rows);
    run.press(KeyCode::Esc);
    assert!(!run.app.panes.as_ref().unwrap().in_rows);
    run.press(KeyCode::Esc);
    assert!(run.app.panes.is_none());
    assert!(run.screen().contains("Quiet morning"));
}

#[test]
fn every_pane_can_be_gone_through_without_changing_anything() {
    for width in [140, 70] {
        let mut run = notes();
        run.terminal = Terminal::new(TestBackend::new(width, 24)).unwrap();
        let before = run.in_file();
        for pane in Pane::ALL {
            run.settings(pane);
            let screen = run.screen();
            assert!(screen.contains(pane.label()), "{screen}");
            for _ in 0..60 {
                assert_eq!(run.press(KeyCode::Down), None);
                let name = run.app.chosen_row().unwrap().name;
                // The row that is chosen is always to be seen.
                let screen = run.screen();
                let start: String = name.chars().take(12).collect();
                assert!(screen.contains(&start), "{name} in\n{screen}");
            }
            run.app.panes = None;
        }
        assert_eq!(run.in_file(), before);
    }
}

#[test]
fn a_switch_is_kept_for_the_app_and_leaves_what_the_app_has_changed() {
    let mut run = notes();
    run.settings(Pane::General);
    run.row("Reopen the last note");
    assert!(matches!(
        run.app.chosen_row().unwrap().has,
        Has::Switch(false)
    ));
    // The app changes something else before this has been told of it.
    let mut app = run.in_file();
    app.set_glass(90);
    app.save(&run.notes.data_dir).unwrap();

    let ask = run.press(KeyCode::Char(' '));
    assert!(matches!(ask, Some(Ask::Set(Setting::Changed { .. }))));
    assert!(run.app.settings.reopen_last_note);
    run.tell(ask);
    assert!(run.in_file().reopen_last_note);
    assert_eq!(run.in_file().glass_opacity, 90);
    assert_eq!(run.app.settings.glass_opacity, 90);
}

#[test]
fn while_a_change_is_being_kept_an_older_one_does_not_undo_it() {
    let mut run = notes();
    run.settings(Pane::General);
    run.row("Keep them for");
    let was = run.app.settings.history_kept_for();
    let first = run.press(KeyCode::Left);
    let second = run.press(KeyCode::Left);
    let chosen = run.app.settings.history_kept_for();
    assert_ne!(chosen, was);
    run.tell(first);
    assert_eq!(run.app.settings.history_kept_for(), chosen);
    run.tell(second);
    assert_eq!(run.app.settings.history_kept_for(), chosen);
    assert_eq!(run.in_file().history_kept_for(), chosen);
}

#[test]
fn one_of_a_few_is_stepped_through_or_taken_from_a_list() {
    let mut run = notes();
    run.settings(Pane::Appearance);
    run.row("Glass");
    let ask = run.press(KeyCode::Right);
    run.tell(ask);
    assert_eq!(run.in_file().glass_opacity, 75);
    // The list says which it has to begin with.
    run.press(KeyCode::Enter);
    let screen = run.screen();
    assert!(screen.contains("✓ 75%"), "{screen}");
    assert!(screen.contains("70%, the default"), "{screen}");
    run.press(KeyCode::Up);
    let ask = run.press(KeyCode::Enter);
    run.tell(ask);
    assert_eq!(run.in_file().glass_opacity, 70);

    // The last one has none after it.
    run.row("Themes folder");
    run.press(KeyCode::Down);
    // The accent, then the highlight.
    run.press(KeyCode::Down);
    for _ in 0..Highlight::ALL.len() {
        if let ask @ Some(_) = run.press(KeyCode::Right) {
            run.tell(ask);
        }
    }
    assert_eq!(Some(&run.in_file().highlight), Highlight::ALL.last());
    assert_eq!(run.press(KeyCode::Right), None);
}

#[test]
fn a_theme_is_chosen_for_the_app_and_for_the_terminal() {
    let mut run = notes();
    run.settings(Pane::Appearance);
    if run.app.settings.follow_system {
        run.row("Follow the system");
        let ask = run.press(KeyCode::Enter);
        run.tell(ask);
    }
    run.row("Theme");
    let was = run.in_file().theme;
    let ask = run
        .press(KeyCode::Right)
        .or_else(|| run.press(KeyCode::Left));
    run.tell(ask);
    assert_ne!(run.in_file().theme, was);

    run.app.panes = None;
    run.settings(Pane::Terminal);
    run.row("Use the app’s theme");
    if run.app.settings.terminal_follows_app {
        let ask = run.press(KeyCode::Enter);
        run.tell(ask);
    }
    run.row("Theme");
    let was = run.in_file().terminal_theme;
    let ask = run
        .press(KeyCode::Right)
        .or_else(|| run.press(KeyCode::Left));
    run.tell(ask);
    assert_ne!(run.in_file().terminal_theme, was);
}

#[test]
fn another_folder_for_the_daily_notes_is_read_at_once() {
    let mut run = notes();
    run.settings(Pane::General);
    run.row("Folder name");
    run.press(KeyCode::Enter);
    // What the app refuses is refused, and why is said there.
    assert_eq!(run.retype("Inbox"), None);
    let why = run.about();
    assert!(why.starts_with("The Inbox holds"), "{why}");
    assert!(run.screen().contains("The Inbox holds"));

    let ask = run.retype("Journal");
    run.tell(ask);
    assert_eq!(run.in_file().daily_folder(), "Journal");
    run.catch_up();
    assert!(run.about().contains("Journal/2026-12-24.md"));
    // What is written goes there too.
    run.press(KeyCode::Esc);
    run.press(KeyCode::Esc);
    run.press(KeyCode::Char('a'));
    run.keys("In the new one");
    let ask = run.press(KeyCode::Enter);
    run.carry_out(ask);
    assert!(run.read("Journal/2026-12-24.md").contains("In the new one"));
    assert!(!run.read("Daily/2026-12-24.md").contains("In the new one"));
}

#[test]
fn a_shortcut_is_typed_put_back_or_turned_off() {
    let mut run = notes();
    run.settings(Pane::Shortcuts);
    run.row("Add a todo");
    run.press(KeyCode::Enter);
    let screen = run.screen();
    assert!(screen.contains("Type Another…"), "{screen}");
    run.press(KeyCode::Enter);
    assert!(run.about().contains("ctrl+alt+space"));
    assert_eq!(run.retype("shift+k"), None);
    assert!(run.about().contains("needs ⌃ or ⌥"), "{}", run.about());
    // One that another has already.
    assert_eq!(run.retype("ctrl+alt+t"), None);
    assert!(
        run.about().contains("is the shortcut for"),
        "{}",
        run.about()
    );
    let ask = run.retype("ctrl+shift+k");
    run.tell(ask);
    let set = run.in_file().hotkey(Hotkey::Todo).unwrap();
    assert_eq!(set.to_string(), "ctrl+shift+k");

    run.press(KeyCode::Enter);
    run.press(KeyCode::Down);
    let ask = run.press(KeyCode::Enter);
    run.tell(ask);
    assert!(run.in_file().hotkey_is_default(Hotkey::Todo));
    run.press(KeyCode::Enter);
    // There is nothing to put back now.
    run.press(KeyCode::Down);
    let ask = run.press(KeyCode::Enter);
    run.tell(ask);
    assert_eq!(run.in_file().hotkey(Hotkey::Todo), None);
    assert!(run.screen().contains(" Off"));
}

#[test]
fn the_history_is_cleared_once_it_is_said_so() {
    let mut run = notes();
    run.notes
        .save(Path::new("Work/Plan.md"), "# Plan\n\nAnother.\n", PLAN)
        .unwrap();
    assert!(run.notes.history().size() > 0);
    run.settings(Pane::General);
    run.row("Space used");
    assert!(run.about().starts_with("They take"), "{}", run.about());
    run.press(KeyCode::Enter);
    assert!(run.screen().contains("every note"));
    // The first of the two leaves it.
    assert_eq!(run.press(KeyCode::Enter), None);
    assert!(run.notes.history().size() > 0);
    run.press(KeyCode::Enter);
    run.press(KeyCode::Down);
    let ask = run.press(KeyCode::Enter);
    run.tell(ask);
    run.catch_up();
    assert_eq!(run.notes.history().size(), 0);
    assert_eq!(run.about(), "There are none on this Mac");

    // Nothing is kept once it is turned off, without starting again.
    run.row("Keep earlier versions of notes");
    let ask = run.press(KeyCode::Enter);
    run.tell(ask);
    run.notes
        .save(Path::new("Work/Plan.md"), PLAN, "# Plan\n\nAnother.\n")
        .unwrap();
    assert_eq!(run.notes.history().size(), 0);
}

#[test]
fn letting_assistants_in_makes_their_note_and_shows_the_limits() {
    let mut run = notes();
    run.settings(Pane::AiAccess);
    run.row("Let AI assistants use your notes");
    let ask = run.press(KeyCode::Enter);
    run.carry_out(ask);
    run.catch_up();
    assert!(run.read("AI/Instructions.md").starts_with("# Instructions"));
    assert!(run.in_file().ai_access);

    for level in AccessLevel::ALL {
        run.row(level.label());
        let ask = run.press(KeyCode::Char(' '));
        // The one that is chosen already is not changed.
        if ask.is_some() {
            run.tell(ask);
        }
        assert_eq!(run.in_file().ai_access_level, level);
    }

    run.row("Work");
    let ask = run.press(KeyCode::Char(' '));
    run.tell(ask);
    assert_eq!(run.in_file().ai_private_folders, [PathBuf::from("Work")]);
    // What is in it goes with it, and cannot be let out by itself.
    run.row("Pay");
    assert_eq!(run.about(), "Inside a private folder");
    assert!(matches!(
        run.app.chosen_row().unwrap().has,
        Has::Switch(true)
    ));
    assert_eq!(run.press(KeyCode::Char(' ')), None);
    assert_eq!(run.in_file().ai_private_folders.len(), 1);
}

#[test]
fn what_assistants_changed_is_listed_by_the_day() {
    let mut run = notes();
    let day = 24 * 60 * 60;
    let entry = |at: i64, note: &str| Entry {
        at,
        assistant: "Claude".to_owned(),
        change: Change::Appended,
        note: note.into(),
        from: None,
    };
    let noon = 1_798_200_000;
    for (nth, note) in ["Home/Garden.md", "Work/Plan.md"].into_iter().enumerate() {
        let at = noon - day * i64::try_from(1 - nth).unwrap();
        activity::record(&run.notes.data_dir, &entry(at, note)).unwrap();
    }
    run.settings(Pane::AiAccess);
    run.row("The day");
    let screen = run.screen();
    assert!(screen.contains("Claude · Added to Work/Plan"), "{screen}");
    assert!(!screen.contains("Home/Garden"), "{screen}");
    // The day before.
    assert_eq!(run.press(KeyCode::Left), None);
    let screen = run.screen();
    assert!(screen.contains("Claude · Added to Home/Garden"), "{screen}");
    run.press(KeyCode::Down);
    assert_eq!(run.press(KeyCode::Enter), None);
    assert!(run.app.panes.is_none());
    assert_eq!(
        run.app.shown.as_ref().map(|shown| shown.rel.clone()),
        Some("Home/Garden.md".into())
    );
}

#[test]
fn what_connecting_an_assistant_changes_is_shown_before_it_is_done() {
    let mut run = notes();
    run.settings(Pane::AiAccess);
    assert!(run.app.panes.as_ref().unwrap().facts.is_some());
    // The server is beside the program, and the tests have none.
    let homes = Homes::under(&run.notes.data_dir.join("clients"));
    let server = Server {
        command: "/Applications/Russ.MD.app/Contents/MacOS/russmd-mcp".into(),
        args: Vec::new(),
    };
    let client = Client::ClaudeDesktop;
    fs::create_dir_all(homes.claude_desktop.parent().unwrap()).unwrap();
    let facts = |run: &mut Run| {
        let facts = run.app.panes.as_mut().unwrap().facts.as_mut().unwrap();
        facts.server = Some(server.clone());
        facts.clients[0].1 = client.state(&homes, Some(&server));
    };
    facts(&mut run);
    run.row("Claude Desktop");
    assert_eq!(run.about(), "Not connected");
    let ask = run.press(KeyCode::Enter);
    let connect = true;
    assert_eq!(ask, Some(Ask::Propose { client, connect }));
    let change = connecting::propose(client, connect, &homes, Some(&server));
    run.app.told(Told::Proposed { client, change });
    let screen = run.screen();
    assert!(screen.contains("mcpServers"), "{screen}");
    assert!(!homes.claude_desktop.exists());

    // It can be left as it is.
    run.row("Leave it as it is");
    assert_eq!(run.press(KeyCode::Enter), None);
    assert!(!run.screen().contains("Make this change"));
    let change = connecting::propose(client, connect, &homes, Some(&server));
    run.app.told(Told::Proposed { client, change });
    let ask = run.press(KeyCode::Enter);
    assert!(matches!(ask, Some(Ask::Connect(_))), "{ask:?}");
    run.tell(ask);
    facts(&mut run);
    assert_eq!(client.state(&homes, Some(&server)), State::Connected);
    assert_eq!(run.app.chosen_row().unwrap().name, "Claude Desktop");
    let screen = run.screen();
    assert!(screen.contains("Disconnect"), "{screen}");
}

#[test]
fn the_notes_can_be_in_another_folder() {
    let mut run = notes();
    run.settings(Pane::NotesFolder);
    run.row("Notes folder");
    assert_eq!(run.press(KeyCode::Enter), None);
    // Choose… is the last of the places.
    run.press(KeyCode::End);
    run.press(KeyCode::Enter);
    run.keys("not/a/whole/path");
    assert_eq!(run.press(KeyCode::Enter), None);
    assert!(run.about().contains("the whole path"), "{}", run.about());
    let other = run.notes.data_dir.with_file_name("other");
    let ask = run.retype(&other.display().to_string());
    assert_eq!(ask, Some(Ask::UseFolder(other.clone())));
    let told = perform(&run.notes, &run.index(), ask.unwrap());
    assert!(matches!(told, Told::UsesFolder));
    assert!(other.is_dir());
    assert_eq!(run.in_file().notes_folder, Some(other));
}

#[test]
fn a_template_is_changed_or_used_for_the_daily_notes_from_there() {
    let mut run = notes();
    run.settings(Pane::Templates);
    run.row("Meeting");
    run.press(KeyCode::Char('.'));
    let screen = run.screen();
    assert!(screen.contains("Use for Daily Notes"), "{screen}");
    run.press(KeyCode::Down);
    run.press(KeyCode::Down);
    let ask = run.press(KeyCode::Enter);
    run.tell(ask);
    assert_eq!(run.in_file().daily_template, Some("Meeting.md".into()));
    run.row("Meeting");
    assert_eq!(run.about(), "For daily notes");
    // The app's own again.
    run.row("New daily notes start as");
    let ask = run.press(KeyCode::Left);
    run.tell(ask);
    assert_eq!(run.in_file().daily_template, None);
    // It is opened to be changed, which leaves Settings.
    run.row("Meeting");
    assert_eq!(run.press(KeyCode::Enter), None);
    assert!(run.app.panes.is_none());
    assert_eq!(
        run.app.shown.as_ref().map(|shown| shown.rel.clone()),
        Some("Templates/Meeting.md".into())
    );
}

#[test]
fn the_mouse_chooses_and_changes() {
    let mut run = notes();
    let ask = run.press(KeyCode::Char(','));
    run.tell(ask);
    run.click_beside("Appearance", "Appearance");
    assert_eq!(run.app.panes.as_ref().unwrap().pane, Pane::Appearance);
    run.click_beside("Glass", "Glass");
    let ask = run.click_beside("›", "Glass");
    run.tell(ask);
    assert_eq!(run.in_file().glass_opacity, 75);
    let ask = run.click_beside("‹", "Glass");
    run.tell(ask);
    assert_eq!(run.in_file().glass_opacity, 70);
    let was = run.in_file().follow_system;
    let ask = run.click_beside("━", "Follow the system");
    run.tell(ask);
    assert_ne!(run.in_file().follow_system, was);
}

#[test]
fn the_text_of_files_is_let_go_of_with_the_setting() {
    let mut run = notes();
    let kept = run.notes.file_texts_folder();
    fs::create_dir_all(&kept).unwrap();
    fs::write(kept.join("one.json"), "{}").unwrap();
    run.settings(Pane::General);
    run.row("Search the text in PDFs and images");
    let ask = run.press(KeyCode::Enter);
    run.tell(ask);
    let on = run.in_file().search_files;
    assert_eq!(kept.exists(), on);
    if on {
        let ask = run.press(KeyCode::Enter);
        run.tell(ask);
        assert!(!kept.exists());
    }
}

#[test]
fn columns_and_the_columns_that_b_and_v_hide() {
    let mut run = notes();
    run.press(KeyCode::Char('b'));
    assert!(!run.app.sidebar);
    run.settings(Pane::Terminal);
    // Another setting leaves what `b` did.
    run.row("Use the app’s theme");
    let ask = run.press(KeyCode::Enter);
    run.tell(ask);
    assert!(!run.app.sidebar);
    run.row("Show the list");
    let ask = run.press(KeyCode::Enter);
    run.tell(ask);
    assert!(!run.app.list && run.app.sidebar);
}

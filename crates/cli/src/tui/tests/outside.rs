//! Markdown files from outside the notes folder.

use russmd_core::recent::Recent;

use super::*;
use crate::tui::app::{Do, Spot};

const READ_ME: &str =
    "# Read me\n\nSee [the guide](docs/Guide.md) and [[Plan]].\n\n- [ ] Ship it\n";

impl Run {
    /// Writes a file beside the notes folder, and gives back its path with no links in it.
    pub(super) fn file_at(&self, name: &str, text: &str) -> PathBuf {
        let path = self.notes.data_dir.with_file_name(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        fs::canonicalize(path).unwrap()
    }

    /// The page that is opened over this one for a path, as the loop opens it.
    pub(super) fn over(&mut self, path: &Path) -> Run {
        let Led::File {
            file,
            opened,
            recent,
        } = self.notes.look_for(path)
        else {
            panic!("no file at {}", path.display());
        };
        self.app.recent_are(recent);
        let look = Look::theme(&ThemeTokens::pro_light(Accent::default()), Depth::Full);
        let settings = Settings::clone(&file.settings());
        let mut app = App::new(look, settings, file.clock.today());
        app.clock = file.clock;
        app.root.clone_from(&file.root);
        let rel = file.one_file().unwrap().to_path_buf();
        app.show_file(rel, file.notes_folder().to_path_buf(), opened);
        app.as_in(&self.app);
        let area = self.terminal.backend().buffer().area;
        let mut run = Run {
            _dir: self._dir.clone(),
            notes: file,
            app,
            terminal: Terminal::new(TestBackend::new(area.width, area.height)).unwrap(),
        };
        run.scan();
        run
    }

    /// Begins to write in the file.
    fn write_in_file(&mut self) {
        let ask = self.press(KeyCode::Char('e'));
        self.carry_out(ask);
        assert!(self.app.editor.is_some());
    }

    /// Saves what is typed as the loop does, and says what is asked for after that.
    fn save_file(&mut self) {
        self.control('s');
        while let Some(ask) = self.app.due(Instant::now()) {
            let told = perform(&self.notes, &self.index(), ask);
            self.app.told(told);
        }
    }

    fn do_named(&mut self, name: &str) -> Option<Ask> {
        self.keys(":");
        self.keys(name);
        self.press(KeyCode::Enter)
    }

    fn in_editor(&mut self) -> String {
        self.app.editor.as_mut().unwrap().text().to_owned()
    }

    /// What is done as the page is left.
    fn leave(&mut self) -> Option<String> {
        let mut kept = None;
        for ask in self.app.last() {
            match perform(&self.notes, &self.index(), ask) {
                Told::KeptUnsaved => kept = self.app.kept_unsaved(),
                Told::Did(None) => {}
                _ => panic!("something else"),
            }
        }
        kept
    }
}

fn notes() -> Run {
    Run::new(100, 24, &sample())
}

#[test]
fn a_file_is_read_and_ticked_on_a_page_of_its_own() {
    let mut run = notes();
    let path = run.file_at("Code/README.md", READ_ME);
    run.file_at("Code/other.md", "# Something else\n");
    let mut page = run.over(&path);
    let screen = page.screen();
    let first = screen.lines().next().unwrap();
    assert!(first.contains("Code / README.md"), "{screen}");
    assert!(first.trim_start().starts_with('…'), "{screen}");
    assert!(first.ends_with("Add to Inbox"), "{screen}");
    assert!(screen.contains("☐ Ship it"), "{screen}");
    // It is alone there, and the folder it is in is not looked into.
    assert!(!screen.contains("Something else") && !screen.contains("Today"));
    assert_eq!(page.app.found.as_ref().unwrap().library.notes.len(), 1);

    page.press(KeyCode::Tab);
    page.press(KeyCode::Tab);
    page.press(KeyCode::Tab);
    let ask = page.press(KeyCode::Char(' '));
    page.carry_out(ask);
    let after = fs::read_to_string(&path).unwrap();
    assert_eq!(after, READ_ME.replace("[ ]", "[x]"));
    assert!(page.screen().contains("☑ Ship it"));
    // Nothing is made beside it, and no version of it is kept.
    let beside = fs::read_dir(path.parent().unwrap()).unwrap().count();
    assert_eq!(beside, 2);
    assert!(!page.notes.data_dir.join("history").exists());
}

#[test]
fn what_is_for_the_notes_is_not_done_to_a_file() {
    let mut run = notes();
    let path = run.file_at("Daily/2026-12-24.md", "# A changelog\n\nWords.\n");
    let mut page = run.over(&path);
    for key in ['r', '#', 'n', 'a', '2', ',', 'i', '/'] {
        assert_eq!(page.press(KeyCode::Char(key)), None, "{key}");
        let screen = page.screen();
        assert!(screen.contains("That is for your notes"), "{key} {screen}");
        assert!(screen.contains("A changelog"), "{key} {screen}");
    }
    page.keys(":");
    let screen = page.screen();
    assert!(screen.contains("Find in Note"), "{screen}");
    assert!(
        !screen.contains("Rename") && !screen.contains("New Note"),
        "{screen}"
    );
    page.press(KeyCode::Esc);
    page.keys(".");
    let screen = page.screen();
    for name in ["Add to Inbox", "Show in Finder", "Close File"] {
        assert!(screen.contains(name), "{screen}");
    }
    page.press(KeyCode::Esc);
    assert_eq!(page.press(KeyCode::Esc), Some(Ask::LeaveFile(None)));
}

#[test]
fn a_file_is_written_in_and_saved() {
    let mut run = notes();
    let path = run.file_at("Code/README.md", READ_ME);
    let mut page = run.over(&path);
    page.write_in_file();
    page.keys("X");
    page.save_file();
    assert_eq!(fs::read_to_string(&path).unwrap(), format!("X{READ_ME}"));
    assert!(page.app.editor.is_some());
    // An image has nowhere to go.
    page.app
        .paste(&path.with_file_name("dot.png").to_string_lossy());
    assert!(page.app.due(Instant::now()).is_none());
    assert_eq!(page.leave(), None);
}

#[test]
fn a_file_that_something_else_changed_is_asked_about() {
    let mut run = notes();
    let path = run.file_at("Code/README.md", "one\n");
    let mut page = run.over(&path);
    page.write_in_file();
    // With nothing typed it is only read again.
    fs::write(&path, "two\n").unwrap();
    page.scan();
    assert_eq!(page.in_editor(), "two\n");

    page.keys("X");
    fs::write(&path, "three\n").unwrap();
    page.save_file();
    assert_eq!(fs::read_to_string(&path).unwrap(), "three\n");
    let screen = page.screen();
    assert!(
        screen.contains("This file was changed by something else"),
        "{screen}"
    );
    assert!(screen.contains("Keep Mine"), "{screen}");
    // Put off, nothing is written, and it is asked again.
    page.press(KeyCode::Esc);
    assert!(page.app.due(Instant::now()).is_none());
    page.save_file();
    assert!(page.screen().contains("Keep Mine"));
    assert_eq!(page.press(KeyCode::Enter), None);
    page.save_file();
    assert_eq!(fs::read_to_string(&path).unwrap(), "Xtwo\n");

    // The other answer takes what the file has, which can be undone.
    page.keys("Y");
    fs::write(&path, "four\n").unwrap();
    page.scan();
    page.press(KeyCode::Down);
    assert_eq!(page.press(KeyCode::Enter), Some(Ask::ForgetUnsaved));
    assert_eq!(page.in_editor(), "four\n");
    page.control('z');
    assert_eq!(page.in_editor(), "XYtwo\n");
}

#[test]
fn a_file_that_has_gone_can_be_saved_again() {
    let mut run = notes();
    let path = run.file_at("Code/README.md", "one\n");
    let mut page = run.over(&path);
    page.write_in_file();
    page.keys("X");
    fs::remove_file(&path).unwrap();
    page.save_file();
    assert!(!path.exists());
    let screen = page.screen();
    assert!(screen.contains("moved or deleted"), "{screen}");
    assert!(screen.contains("Close File"), "{screen}");
    let ask = page.press(KeyCode::Enter);
    page.carry_out(ask);
    assert_eq!(fs::read_to_string(&path).unwrap(), "Xone\n");
    // It is back by itself after that, and there is nothing to ask.
    fs::remove_file(&path).unwrap();
    page.scan();
    assert!(page.app.picker.is_some());
    fs::write(&path, "Xone\n").unwrap();
    page.scan();
    assert!(page.app.picker.is_none());
}

#[test]
fn what_could_not_be_saved_is_offered_the_next_time() {
    let mut run = notes();
    let path = run.file_at("Code/README.md", "one\n");
    let mut page = run.over(&path);
    page.write_in_file();
    page.keys("X");
    fs::write(&path, "two\n").unwrap();
    page.save_file();
    page.press(KeyCode::Esc);
    let said = page.leave().unwrap();
    assert!(said.contains("README.md"), "{said}");
    assert_eq!(fs::read_to_string(&path).unwrap(), "two\n");

    let mut page = run.over(&path);
    let screen = page.screen();
    assert!(
        screen.contains("Your last changes to this file"),
        "{screen}"
    );
    assert_eq!(page.in_editor(), "Xone\n");
    assert_eq!(page.press(KeyCode::Enter), None);
    page.save_file();
    assert_eq!(fs::read_to_string(&path).unwrap(), "Xone\n");
    assert!(run.over(&path).app.editor.is_none());
}

#[test]
fn links_in_a_file_lead_to_files_and_back_to_the_notes() {
    let mut run = notes();
    let path = run.file_at("Code/README.md", READ_ME);
    let guide = run.file_at("Code/docs/Guide.md", "# Guide\n");
    fs::create_dir(path.with_file_name(".git")).unwrap();
    let mut page = run.over(&path);
    page.press(KeyCode::Tab);
    let ask = page.press(KeyCode::Enter);
    assert_eq!(ask, Some(Ask::OpenFile(guide.clone())));
    // Its own links are looked for from the folder of the repository.
    let deeper = page.over(&guide);
    assert_eq!(deeper.notes.root, path.parent().unwrap());

    page.press(KeyCode::Tab);
    let Some(Ask::LeaveFile(Some(errand))) = page.press(KeyCode::Enter) else {
        panic!("the note is not gone to");
    };
    assert_eq!(run.app.run_errand(errand), None);
    assert!(run.screen().contains("The budget is agreed."));

    // One that is in the notes folder is a note, from wherever it is opened.
    let plan = run.notes.root.join("Work/Plan.md");
    let told = perform(&page.notes, &page.index(), Ask::OpenFile(plan.clone()));
    page.app.told(told);
    let errand = Errand::Note("Work/Plan.md".into());
    let back = page.app.due(Instant::now());
    assert_eq!(back, Some(Ask::LeaveFile(Some(errand))));
    let ask = perform(&run.notes, &run.index(), Ask::OpenFile(plan));
    assert!(matches!(ask, Told::Led(Led::Note(rel)) if rel == Path::new("Work/Plan.md")));
}

#[test]
fn a_file_is_opened_by_its_path_or_dropped_and_is_offered_again() {
    let mut run = notes();
    let path = run.file_at("My code/README.md", READ_ME);
    assert_eq!(run.do_named("open markdown"), None);
    assert!(run.screen().contains("Type its path, or drop it here"));
    run.app
        .paste(&path.display().to_string().replace(' ', "\\ "));
    let ask = run.press(KeyCode::Enter);
    assert_eq!(ask, Some(Ask::OpenFile(path.clone())));
    // Dropped on the page it needs no asking, and other text is not a path.
    run.app
        .paste(&path.display().to_string().replace(' ', "\\ "));
    let dropped = run.app.due(Instant::now());
    assert_eq!(dropped, Some(Ask::OpenFile(path.clone())));
    run.app.paste("only words");
    assert_eq!(run.app.due(Instant::now()), None);

    run.over(&path);
    assert_eq!(run.do_named("open recent"), None);
    let screen = run.screen();
    assert!(screen.contains("README.md"), "{screen}");
    assert!(screen.contains("Clear Menu"), "{screen}");
    assert_eq!(run.press(KeyCode::Enter), Some(Ask::OpenFile(path.clone())));
    let data = run.notes.data_dir.clone();
    assert_eq!(
        Recent::load(&data).unwrap().files(),
        std::slice::from_ref(&path)
    );

    // One that has gone is said to have, and is not offered again.
    fs::remove_file(&path).unwrap();
    let told = perform(&run.notes, &run.index(), Ask::OpenFile(path));
    run.app.told(told);
    let screen = run.screen();
    assert!(
        screen.contains("“README.md” cannot be opened. There is no file there."),
        "{screen}"
    );
    assert!(run.app.recent.is_empty());
    assert!(Recent::load(&data).unwrap().files().is_empty());
}

#[test]
fn a_file_is_copied_into_the_inbox() {
    let mut run = notes();
    let path = run.file_at(
        "Code/README.md",
        "# Read me\n\n![Dot](dot.png)\n![Gone](gone.png)\n",
    );
    fs::write(path.with_file_name("dot.png"), "dot").unwrap();
    let mut page = run.over(&path);
    page.screen();
    page.place_of(&Spot::Do(Do::AddFileToInbox));
    let Some(Ask::LeaveFile(Some(errand))) = page.do_named("add to inbox") else {
        panic!("it is not brought in");
    };
    let ask = run.app.run_errand(errand);
    run.carry_out(ask);
    assert!(run.read("Inbox/README.md").starts_with("# Read me"));
    assert!(path.exists());
    let screen = run.screen();
    assert!(screen.contains("Read me"), "{screen}");
    assert!(screen.contains("Some files were not copied"), "{screen}");
    assert!(screen.contains("gone.png"), "{screen}");
}

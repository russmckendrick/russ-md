//! Exporting a note, and the buttons of what is drawn in one: Copy on code, Save on a
//! diagram and an image.

use std::os::unix::fs::PermissionsExt;

use russmd_core::exporting::{Kind, Order};

use super::*;
use crate::render::Goes;

const NOTE: &str = "# Plan\n\n```rust\nfn main() {}\n```\n\n```mermaid\nflowchart LR\nA --> B\n```\n\n![A dot](dot.svg)\n\n![Far](https://example.com/far.png)\n\nThe end.\n";
const DOT: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"9\" height=\"9\"/>";

/// Answers as the app's program does, and keeps what it was asked.
const STAND_IN: &str = "#!/bin/sh\n[ \"$1\" = --export ] || exit 1\ncat > \"$0.order\"\nprintf '{\"Ok\":{\"images\":0,\"web_images\":1,\"diagrams\":0,\"formulas\":0}}'\n";

fn notes() -> Run {
    let mut run = Run::new(
        140,
        44,
        &[
            ("Daily/2026-12-24.md", TODAY),
            ("Work/Plan.md", NOTE),
            ("Work/dot.svg", DOT),
        ],
    );
    let program = run.beside("russmd");
    fs::write(&program, STAND_IN).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    Arc::get_mut(&mut run.notes).unwrap().app = Some(program);
    run.keys("3");
    run.choose("Plan");
    run
}

impl Run {
    /// A file outside the notes.
    fn beside(&self, name: &str) -> PathBuf {
        self.notes.data_dir.with_file_name(name)
    }

    /// Does the command of this name, from the list of them.
    fn command_named(&mut self, name: &str) {
        self.keys(":");
        self.keys(name);
        assert_eq!(self.press(KeyCode::Enter), None);
    }

    /// Types where it is to go, in place of what is offered.
    fn save_as(&mut self, to: &Path) -> Option<Ask> {
        let control = KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL);
        self.app.key(control);
        self.keys(&to.display().to_string());
        self.press(KeyCode::Enter)
    }

    fn save(&mut self, ask: Option<Ask>) {
        let Some(Ask::SaveOutside {
            saving,
            to,
            replaces,
        }) = ask
        else {
            panic!("{ask:?}");
        };
        let told = save_there(&self.notes, saving, to, replaces);
        self.app.told(told);
    }

    fn order(&self) -> Order {
        let order = fs::read(self.beside("russmd.order")).unwrap();
        serde_json::from_slice(&order).unwrap()
    }

    pub(super) fn foot(&mut self) -> String {
        self.screen().lines().last().unwrap().trim().to_owned()
    }

    /// Goes to the first thing in the note that is like this.
    fn go_to_thing(&mut self, like: impl Fn(&Goes) -> bool) {
        self.app.column = Column::Note;
        for _ in 0..12 {
            self.press(KeyCode::Tab);
            self.screen();
            if self.app.chosen_mark().is_some_and(|mark| like(&mark.goes)) {
                return;
            }
        }
        panic!("it is not there");
    }
}

#[test]
fn a_note_is_exported_by_the_app_to_where_it_is_told() {
    let mut run = notes();
    run.command_named("web page");
    let foot = run.foot();
    assert!(foot.starts_with("Export as Web Page  "), "{foot}");
    assert!(foot.contains("Downloads/Plan.html"), "{foot}");
    // The name is given its extension.
    let ask = run.save_as(&run.beside("Out"));
    run.save(ask);
    let order = run.order();
    assert_eq!(order.kind, Kind::Html);
    assert_eq!(order.to, run.beside("Out.html"));
    assert_eq!(
        (order.rel, order.text),
        (PathBuf::from("Work/Plan.md"), NOTE.to_owned())
    );
    assert!(!order.replaces);
    // What is not in it is said after where it is, to the end, in as many lines as it takes.
    let screen = run.screen();
    let words: Vec<&str> = screen.split_whitespace().collect();
    let words = words.join(" ");
    assert!(
        words.contains("Exported “Plan” as a web page. It is at"),
        "{words}"
    );
    let left_out = "Out.html. 1 image on the web was not fetched and is a link.";
    assert!(words.ends_with(left_out), "{words}");
    assert!(!run.app.said.as_ref().unwrap().trouble);

    // The next one is offered beside it.
    run.command_named("pdf");
    let offered = run.app.typing.as_ref().unwrap().1.text();
    let beside = run.beside("Plan.pdf");
    assert!(offered.ends_with("/Plan.pdf") && !offered.contains("Downloads"));
    assert_eq!(beside.file_name(), Path::new(&offered).file_name());

    // A Word document is asked for in the same way.
    run.press(KeyCode::Esc);
    run.command_named("word doc");
    let foot = run.foot();
    assert!(foot.starts_with("Export as Word Document  "), "{foot}");
    let ask = run.save_as(&run.beside("Report"));
    run.save(ask);
    let order = run.order();
    assert_eq!(order.kind, Kind::Word);
    assert_eq!(order.to, run.beside("Report.docx"));
    let screen = run.screen();
    assert!(
        screen.contains("Exported “Plan” as a Word document."),
        "{screen}"
    );
}

#[test]
fn a_file_that_is_there_goes_only_when_it_is_said_to() {
    let mut run = notes();
    let to = run.beside("Out.pdf");
    fs::write(&to, "mine").unwrap();
    run.command_named("pdf");
    let ask = run.save_as(&to);
    run.save(ask);
    assert!(run.screen().contains("Replace “Out.pdf”?"));
    // The first of the two leaves it.
    assert_eq!(run.press(KeyCode::Enter), None);
    assert!(!run.beside("russmd.order").exists());

    run.command_named("pdf");
    let ask = run.save_as(&to);
    run.save(ask);
    run.press(KeyCode::Down);
    let ask = run.press(KeyCode::Enter);
    // One is made at a time.
    run.command_named("pdf");
    assert!(run.app.typing.is_none());
    assert!(run.foot().starts_with("A PDF is already being made"));
    run.save(ask);
    assert!(run.order().replaces);
    run.command_named("pdf");
    assert!(run.app.typing.is_some());
}

#[test]
fn what_is_exported_is_what_is_in_the_file_by_then() {
    let mut run = notes();
    run.command_named("web page");
    fs::write(run.notes.root.join("Work/Plan.md"), "# Plan\n\nSince.\n").unwrap();
    let ask = run.save_as(&run.beside("Out.html"));
    run.save(ask);
    assert_eq!(run.order().text, "# Plan\n\nSince.\n");
}

#[test]
fn without_the_app_it_is_said_what_makes_them() {
    let mut run = notes();
    Arc::get_mut(&mut run.notes).unwrap().app = None;
    run.command_named("web page");
    let ask = run.save_as(&run.beside("Out"));
    run.save(ask);
    let said = run.app.said.as_ref().unwrap();
    assert!(said.trouble);
    assert_eq!(
        said.text,
        "Russ.MD makes the exports, and it was not found beside this command. \
         Nothing was saved."
    );
}

#[test]
fn code_is_copied_from_its_bar() {
    let mut run = notes();
    let screen = run.screen();
    let bar = screen.lines().find(|line| line.contains("rust")).unwrap();
    assert!(bar.trim_end().ends_with("Copy"), "{screen}");
    run.go_to_thing(|goes| matches!(goes, Goes::Code(_)));
    assert!(run.foot().starts_with("↩ copy"));
    assert_eq!(run.press(KeyCode::Enter), None);
    assert_eq!(run.app.copied.take().as_deref(), Some("fn main() {}"));
}

#[test]
fn a_diagram_and_an_image_are_saved_as_files() {
    let mut run = notes();
    run.go_to_thing(|goes| matches!(goes, Goes::Diagram(_)));
    assert!(run.foot().starts_with("↩ open"));
    let ask = run.press(KeyCode::Enter);
    run.settle(ask);
    run.keys("s");
    assert!(run.foot().contains("Plan diagram.svg"));
    let to = run.beside("drawn.svg");
    let ask = run.save_as(&to);
    run.save(ask);
    assert!(fs::read_to_string(&to).unwrap().contains("<svg"));
    assert!(
        run.app
            .said
            .as_ref()
            .unwrap()
            .text
            .starts_with("Saved the diagram")
    );
    let ask = run.press(KeyCode::Esc);
    run.settle(ask);

    run.go_to_thing(|goes| matches!(goes, Goes::Image(_)));
    assert_eq!(run.press(KeyCode::Enter), None);
    // A folder is as good as a name in it.
    let folder = run.beside("pictures");
    fs::create_dir(&folder).unwrap();
    let ask = run.save_as(&folder);
    run.save(ask);
    assert_eq!(fs::read_to_string(folder.join("dot.svg")).unwrap(), DOT);
    // One on the web is not a file in the notes, and there is nothing to press.
    run.press(KeyCode::Tab);
    let after = run.app.chosen_mark().map(|mark| mark.goes.clone());
    assert!(!matches!(after, Some(Goes::Image(_))), "{after:?}");
}

#[test]
fn a_page_that_a_note_links_to_is_saved_in_links() {
    let note = "# Pages\n\n[Zed](https://zed.dev/) and [me](mailto:me@example.com)\n";
    let mut run = Run::new(140, 44, &[("Pages.md", note)]);
    run.keys("3");
    run.choose("Pages");
    run.go_to_thing(|goes| matches!(goes, Goes::Address(at) if at.contains("zed")));
    assert!(run.foot().contains("u save in Links"));
    run.keys("u");
    let typed = run.app.typing.as_ref().unwrap().1.text().to_owned();
    assert_eq!(typed, "https://zed.dev/");
    run.press(KeyCode::Esc);
    // An address that is no page has nothing of the kind.
    run.go_to_thing(|goes| matches!(goes, Goes::Address(at) if at.contains("mailto")));
    assert!(!run.foot().contains("save in Links"));
    run.keys("u");
    assert_eq!(run.app.typing.as_ref().unwrap().1.text(), "");
}

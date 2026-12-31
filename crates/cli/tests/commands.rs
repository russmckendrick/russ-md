//! The built program, run as a person or a script runs it, against folders made for the
//! purpose.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use russmd_core::file_text::{Answer, Found, Kind, Store, Text, Wanted};
use tempfile::TempDir;

const NOW: &str = "2026-12-24T14:32:00";
const TODAY: &str = "Daily/2026-12-24.md";

struct Place {
    dir: TempDir,
}

impl Place {
    fn new() -> Place {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("notes")).unwrap();
        fs::create_dir(dir.path().join("data")).unwrap();
        Place { dir }
    }

    fn write(&self, rel: &str, text: &str) {
        let path = self.dir.path().join("notes").join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(&self, rel: &str) -> String {
        fs::read_to_string(self.dir.path().join("notes").join(rel)).unwrap()
    }

    fn command(&self, arguments: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_russmd-cli"));
        command
            .args(arguments)
            .arg("--data-dir")
            .arg(self.dir.path().join("data"))
            .args(["--now", NOW])
            .stdin(Stdio::null())
            .env_remove("NO_COLOR");
        command
    }

    fn run(&self, arguments: &[&str]) -> Output {
        self.command(arguments)
            .arg("--notes")
            .arg(self.dir.path().join("notes"))
            .output()
            .unwrap()
    }

    fn piped(&self, arguments: &[&str], text: &[u8]) -> Output {
        let mut child = self
            .command(arguments)
            .arg("--notes")
            .arg(self.dir.path().join("notes"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // It may stop reading before the end, which is its answer to too much.
        let _ = child.stdin.take().unwrap().write_all(text);
        child.wait_with_output().unwrap()
    }
}

fn out(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn problem(output: &Output) -> String {
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    String::from_utf8(output.stderr.clone()).unwrap()
}

fn count_files(dir: &Path) -> usize {
    fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| {
                    if entry.path().is_dir() {
                        count_files(&entry.path())
                    } else {
                        1
                    }
                })
                .sum()
        })
        .unwrap_or(0)
}

#[test]
fn an_entry_and_todos_go_into_today_s_note() {
    let place = Place::new();
    let done = place.run(&["add", "Spoke", "to", "Dana"]);
    assert!(done.status.success(), "{done:?}");
    assert_eq!(out(&done), format!("Added an entry to {TODAY}\n"));
    assert!(place.run(&["todo", "Call the plumber"]).status.success());
    assert!(place.piped(&["todo"], b"One\n- [ ] Two\n").status.success());
    assert_eq!(
        place.read(TODAY),
        "# Thursday 24 December 2026\n\n## Todo\n\n- [ ] One\n- [ ] Two\n- [ ] Call the plumber\n\n## 14:32\n\nSpoke to Dana\n"
    );
    // The notes folder holds the note and nothing of ours.
    assert_eq!(count_files(&place.dir.path().join("notes")), 1);
}

#[test]
fn what_is_piped_in_is_added_whole() {
    let place = Place::new();
    for arguments in [&["add"][..], &["add", "-"]] {
        assert!(
            place
                .piped(arguments, b"first\n\nsecond\n")
                .status
                .success()
        );
    }
    assert_eq!(place.read(TODAY).matches("first\n\nsecond\n").count(), 2);
    assert!(problem(&place.piped(&["add"], b" \n")).contains("nothing to add"));
    assert!(problem(&place.piped(&["add"], b"\xff\xfe")).contains("UTF-8"));
    let long = vec![b'a'; 1024 * 1024 + 1];
    assert!(problem(&place.piped(&["add"], &long)).contains("too much"));
}

#[test]
fn a_note_is_made_in_the_inbox_without_waiting_for_input() {
    let place = Place::new();
    assert_eq!(
        out(&place.run(&["new", "Budget: 2027"])),
        "Made Inbox/Budget 2027.md\n"
    );
    assert!(
        place
            .piped(&["new", "Log", "-"], b"line\n")
            .status
            .success()
    );
    assert_eq!(place.read("Inbox/Log.md"), "# Log\n\nline\n");
}

#[test]
fn a_todo_is_ticked_by_its_words_and_never_guessed() {
    let place = Place::new();
    place.write(
        "Home.md",
        "# Home\n\n- [ ] Call the plumber\n- [ ] Call Sam\n",
    );
    place.write(
        "Work.md",
        "# Work\r\n\r\n- [ ] Call Sam back\r\n- [x] Post it\r\n",
    );

    let several = problem(&place.run(&["done", "call"]));
    assert!(
        several.starts_with("russmd: 3 todos hold those words"),
        "{several}"
    );
    assert!(several.contains("Call the plumber  (Home.md)"), "{several}");
    assert!(place.read("Home.md").contains("- [ ] Call the plumber"));

    assert_eq!(
        out(&place.run(&["done", "PLUMBER"])),
        "Ticked “Call the plumber” in Home.md\n"
    );
    assert!(place.read("Home.md").contains("- [x] Call the plumber"));
    // The whole of one item's text picks it out from a longer one.
    assert!(place.run(&["done", "call sam"]).status.success());
    assert!(place.read("Home.md").contains("- [x] Call Sam\n"));
    // Line endings stay as they were.
    assert!(place.run(&["done", "--undo", "post"]).status.success());
    assert_eq!(
        place.read("Work.md"),
        "# Work\r\n\r\n- [ ] Call Sam back\r\n- [ ] Post it\r\n"
    );
    assert!(problem(&place.run(&["done", "nothing"])).contains("no open todo"));
}

#[test]
fn todos_are_listed_for_a_person_and_for_a_script() {
    let place = Place::new();
    assert_eq!(out(&place.run(&["todos"])), "Nothing to do\n");
    place.write("Work/Plan.md", "# Plan\n\n- [ ] Ask **Sam**\n- [x] Draft\n");
    place.write(TODAY, "# Today\n\n- [ ] Post\n");
    assert_eq!(
        out(&place.run(&["todos"])),
        "Today  Today\n  ☐ Post\n\nPlan  Work\n  ☐ Ask Sam\n\n2 to do, in 2 notes\n"
    );
    assert!(!out(&place.run(&["todos", "--today"])).contains("Ask"));
    assert!(out(&place.run(&["todos", "--all"])).contains("☑ Draft"));

    let json: serde_json::Value =
        serde_json::from_slice(&place.run(&["todos", "--json"]).stdout).unwrap();
    assert_eq!(json.as_array().map(Vec::len), Some(2));
    assert_eq!(json[0]["date"], "2026-12-24");
    assert_eq!(json[1]["note"], "Work/Plan.md");
    assert_eq!(json[1]["text"], "Ask **Sam**");
    assert_eq!(json[1]["line"], 3);
    assert_eq!(json[1]["column"], "To do");

    // The column that one is in on the board is beside it, and out of its words.
    place.write("Work/Plan.md", "# Plan\n\n- [ ] Ask Sam status:doing\n");
    assert!(out(&place.run(&["todos"])).contains("☐ Ask Sam  Doing\n"));
    let json: serde_json::Value =
        serde_json::from_slice(&place.run(&["todos", "--json"]).stdout).unwrap();
    assert_eq!(json[1]["column"], "Doing");
}

#[test]
fn a_todo_shows_the_day_it_is_due() {
    let place = Place::new();
    assert!(place.run(&["todo", "Pay", "due:tomorrow"]).status.success());
    place.write(
        "Plan.md",
        "# Plan\n\n- [ ] Late due:2026-12-01\n- [ ] Any day\n",
    );
    assert_eq!(
        out(&place.run(&["todos"])),
        "Thursday 24 December 2026  Today\n  ☐ Pay  due Tomorrow\n\nPlan\n  ☐ Late  overdue, 1 December\n  ☐ Any day\n\n3 to do, in 2 notes\n"
    );
    let json: serde_json::Value =
        serde_json::from_slice(&place.run(&["todos", "--json"]).stdout).unwrap();
    assert_eq!(json[0]["due"], "2026-12-25");
    assert!(json[2]["due"].is_null());
    // A template's boxes are for the notes made from it.
    place.write("Templates/Trip.md", "# {{title}}\n\n- [ ] Pack\n");
    assert!(!out(&place.run(&["todos"])).contains("Pack"));
}

#[test]
fn a_todo_that_comes_round_is_written_again_when_it_is_done() {
    let place = Place::new();
    place.write("Home.md", "- [ ] Bins due:2026-12-24 at:08:00 every:week\n");
    assert!(out(&place.run(&["todos"])).contains("☐ Bins  due Today 08:00, every week\n"));
    assert!(place.run(&["done", "bins"]).status.success());
    assert_eq!(
        place.read("Home.md"),
        "- [ ] Bins due:2026-12-31 at:08:00 every:week\n- [x] Bins due:2026-12-24 at:08:00 every:week\n"
    );
    let json: serde_json::Value =
        serde_json::from_slice(&place.run(&["todos", "--json"]).stdout).unwrap();
    assert_eq!(json[0]["at"], "08:00");
    assert_eq!(json[0]["every"], "Every week");
}

#[test]
fn a_note_is_given_to_another_program_as_it_is() {
    let place = Place::new();
    let text =
        "\u{feff}---\ntags: [a]\naliases: [The scheme]\n---\n# Plan\r\n\r\n**bold** \u{1b}[31m";
    place.write("Work/Plan.md", text);
    for named in ["plan", "Work/Plan.md", "Work/Plan", "the scheme"] {
        assert_eq!(out(&place.run(&["show", named])), text, "{named}");
    }
    let missing = problem(&place.run(&["show", "Pla"]));
    assert!(
        missing.contains("These are close:\n  Work/Plan.md"),
        "{missing}"
    );
    // A note is found by name among the notes, so a path cannot leave the folder.
    problem(&place.run(&["show", "../data/settings.json"]));
    assert!(problem(&place.run(&["today"])).contains("no note for today"));
}

#[test]
fn search_finds_as_the_app_does_and_says_when_it_does_not() {
    let place = Place::new();
    place.write("Plan.md", "# Plan\n\nThe big budget #work\n");
    place.write("Other.md", "# Other\n\nbudget, big\n");
    assert_eq!(
        out(&place.run(&["search", "#work", "budget"])),
        "Plan  Plan.md\n    3  The big budget #work\n\n1 note\n"
    );
    // The shell takes the quotes off a phrase; beside another word it is still one.
    let phrase = out(&place.run(&["search", "--json", "the", "big budget"]));
    let json: serde_json::Value = serde_json::from_str(&phrase).unwrap();
    assert_eq!(json["notes"], 1);
    assert_eq!(json["found"][0]["note"], "Plan.md");
    // A template is found too, though no list has it.
    place.write("Templates/Trip.md", "# {{title}}\n\nA rucksack\n");
    let found = out(&place.run(&["search", "rucksack"]));
    assert!(found.starts_with("Trip  Templates/Trip.md\n"), "{found}");
    let none = place.run(&["search", "absent"]);
    assert_eq!(none.status.code(), Some(1));
    assert_eq!(out(&none), "0 notes\n");
}

#[test]
fn a_search_can_leave_notes_out_and_keep_to_some() {
    let place = Place::new();
    place.write("Work/Plan.md", "# Plan\n\nThe budget is a draft\n");
    place.write("Work/Costs.md", "# Costs\n\nThe budget\n\n- [ ] Send it\n");
    place.write("Big Project/Notes.md", "# Notes\n\nA budget, two words\n");
    let found = |typed: &[&str]| {
        let mut asked = vec!["search", "--json"];
        asked.extend(typed);
        let said = out(&place.run(&asked));
        let json: serde_json::Value = serde_json::from_str(&said).unwrap();
        let found = json["found"].as_array().unwrap().iter();
        let mut notes: Vec<String> = found
            .map(|note| note["note"].as_str().unwrap().to_owned())
            .collect();
        notes.sort();
        notes.join(" ")
    };
    // A word with a dash is not taken for an option, before or after another.
    assert_eq!(
        found(&["budget", "-draft"]),
        "Big Project/Notes.md Work/Costs.md"
    );
    assert_eq!(found(&["-draft", "in:Work"]), "Work/Costs.md");
    assert_eq!(found(&["todo:open"]), "Work/Costs.md");
    // The shell takes the quotes off, after a dash and a folder's name as well.
    assert_eq!(found(&["budget", "in:Big Project"]), "Big Project/Notes.md");
    assert_eq!(
        found(&["budget", "-two words"]),
        "Work/Costs.md Work/Plan.md"
    );
    // What was an option still is one, after a word that begins with a dash too.
    let said = out(&place.run(&["search", "budget", "-draft", "--most", "1"]));
    assert!(said.ends_with("2 notes, the first 1 listed\n"), "{said}");

    let none = place.run(&["search", "budget", "in:Wrok"]);
    assert_eq!(none.status.code(), Some(1));
    assert_eq!(
        out(&none),
        "Nothing is in a folder called “Wrok”\n\n0 notes\n"
    );
}

#[test]
fn the_app_s_settings_are_followed_and_never_written() {
    let place = Place::new();
    let settings = place.dir.path().join("data/settings.json");
    let written = serde_json::json!({
        "notes_folder": place.dir.path().join("notes"),
        "daily_folder": "Journal",
        "ai_access": false,
        "ai_private_folders": ["Journal"],
    })
    .to_string();
    fs::write(&settings, &written).unwrap();
    assert!(
        place
            .command(&["add", "one"])
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(
        place
            .command(&["add", "two"])
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(place.read("Journal/2026-12-24.md").contains("two"));
    assert_eq!(fs::read_to_string(&settings).unwrap(), written);

    // What the note said before is kept, as the user's own change.
    let history = place.dir.path().join("data/History");
    assert!(count_files(&history) > 0);
    let kept = Command::new("/usr/bin/grep")
        .args(["-rh", "\"by\""])
        .arg(&history)
        .output()
        .unwrap();
    assert!(out(&kept).contains("\"by\":\"you\""), "{kept:?}");
}

#[test]
fn a_folder_that_is_not_there_is_not_made() {
    let place = Place::new();
    let none = place.command(&["add", "x"]).output().unwrap();
    assert!(problem(&none).contains("no notes folder has been chosen"));
    let gone = place.dir.path().join("gone");
    let missing = place
        .command(&["add", "x"])
        .arg("--notes")
        .arg(&gone)
        .output()
        .unwrap();
    assert!(problem(&missing).contains("cannot be opened"));
    assert!(!gone.exists());
}

#[test]
fn a_command_line_it_cannot_read_is_said_to_be_so() {
    let place = Place::new();
    assert_eq!(place.run(&["nonsense"]).status.code(), Some(2));
    assert_eq!(place.run(&["done"]).status.code(), Some(2));
    let script = place.run(&["completions", "zsh"]);
    assert!(out(&script).starts_with("#compdef russmd"));
}

#[test]
fn a_search_looks_in_what_the_app_has_read() {
    let place = Place::new();
    place.write(
        "Home/Flat.md",
        "# Flat\n\nThe deposit.\n\n![](../lease.pdf)\n",
    );
    place.write("Home/Boiler.md", "# Boiler\n\n![](../label.jpg)\n");
    place.write("lease.pdf", "a file");
    place.write("label.jpg", "another");
    let caches = place.dir.path().join("data/Caches");
    // Nothing has been read yet. The command does not read files, and makes nothing.
    assert_eq!(place.run(&["search", "furnace"]).status.code(), Some(1));
    assert!(!caches.exists());

    let mut store = Store::open(&caches, &place.dir.path().join("notes"));
    let wanted = Wanted {
        files: vec!["lease.pdf".into(), "label.jpg".into()],
        all: true,
    };
    for file in store.to_read(&wanted) {
        let mut text = Text::default();
        if file.kind == Kind::Pdf {
            text.push("Tenancy");
        }
        // A file can hold what a terminal would act on.
        text.push("The \u{1b}[31mfurnace\nand more");
        store.keep(&file, Answer::Found(Found::Text(text))).unwrap();
    }
    let kept = count_files(&caches);

    let found = place.run(&["search", "furnace"]);
    let said = out(&found);
    assert!(found.status.success(), "{said}");
    assert!(
        said.contains("Flat  Home/Flat.md\n       lease.pdf\n         page 2  The [31mfurnace\n"),
        "{said}"
    );
    assert!(
        said.contains("Boiler  Home/Boiler.md\n       label.jpg\n         The [31mfurnace\n"),
        "{said}"
    );
    assert!(said.ends_with("2 notes\n"), "{said}");
    // Some of the words may be in the note.
    assert!(out(&place.run(&["search", "deposit", "furnace"])).ends_with("1 note\n"));

    let json = out(&place.run(&["search", "--json", "furnace"]));
    let json: serde_json::Value = serde_json::from_str(&json).unwrap();
    let files: Vec<_> = json["found"]
        .as_array()
        .unwrap()
        .iter()
        .map(|note| {
            let file = &note["files"][0];
            (file["file"].as_str().unwrap(), &file["lines"][0]["page"])
        })
        .collect();
    assert!(files.contains(&("lease.pdf", &serde_json::json!(2))));
    assert!(files.contains(&("label.jpg", &serde_json::Value::Null)));

    assert_eq!(count_files(&caches), kept);
    fs::write(
        place.dir.path().join("data/settings.json"),
        "{\"search_files\":false}",
    )
    .unwrap();
    assert_eq!(place.run(&["search", "furnace"]).status.code(), Some(1));
}

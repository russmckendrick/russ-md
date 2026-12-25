//! Notes found by what the PDFs and pictures in them say.

use russmd_core::file_text::{Answer, Found as Read, Store, Text, Wanted};
use russmd_core::settings;

use super::*;

const LONG: &str = "Something to remember.\n\n";

impl Run {
    /// Keeps what a file says, as the app does once it has read it.
    fn has_read(&self, rel: &str, pages: &[&str]) {
        let path = self.notes.root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "a file").unwrap();
        let mut store = Store::open(
            &settings::cache_dir_in(&self.notes.data_dir),
            &self.notes.root,
        );
        let wanted = Wanted {
            files: vec![rel.into()],
            all: false,
        };
        let mut text = Text::default();
        for page in pages {
            text.push(page);
        }
        for file in store.to_read(&wanted) {
            let answer = Answer::Found(Read::Text(text.clone()));
            store.keep(&file, answer).unwrap();
        }
    }

    fn look_again(&mut self) {
        self.app.told(Told::FileTexts(self.notes.file_texts()));
    }
}

fn flat() -> Run {
    let flat = format!(
        "# Flat 4\n\nAsk about the deposit.\n\n{}![](../assets/lease.pdf)\n\nThe end.\n",
        LONG.repeat(30)
    );
    let mut files = sample();
    files.push(("Home/Flat 4.md", &flat));
    files.push(("Home/Boiler.md", "# Boiler\n\n![A label](../label.jpg)\n"));
    let run = Run::new(140, 24, &files);
    run.has_read(
        "assets/lease.pdf",
        &["Tenancy", "Have the furnace serviced\nonce a year"],
    );
    run.has_read("label.jpg", &["Serial 0047"]);
    run
}

#[test]
fn a_note_is_found_by_its_file_and_opens_there() {
    let mut run = flat();
    run.keys("/furnace");
    assert!(run.screen().contains("No note holds that"));
    // It is there as soon as the app has read it, with the search as it was.
    run.look_again();
    let screen = run.screen();
    assert!(screen.contains("1 note"), "{screen}");
    let rows: Vec<&str> = screen.lines().collect();
    let name = rows.iter().position(|row| row.contains("page 2")).unwrap();
    assert!(rows[name - 1].contains("Flat 4"), "{screen}");
    assert!(rows[name].contains("lease.pdf"), "{screen}");
    assert!(
        rows[name + 1].contains("  Have the furnace serviced"),
        "{screen}"
    );
    // The note is at the file, far below its first line, and the file's name is marked.
    assert!(screen.contains("[lease.pdf]"), "{screen}");
    assert!(!screen.contains("Ask about the deposit."), "{screen}");
    let found = run.app.look.found;
    let buffer = run.terminal.backend().buffer();
    let marked: String = buffer
        .content
        .iter()
        .filter(|cell| {
            cell.bg == found.bg.unwrap_or(cell.bg) && cell.fg == found.fg.unwrap_or(cell.fg)
        })
        .map(|cell| cell.symbol())
        .collect();
    assert!(marked.contains("lease.pdf"), "{marked}");
}

#[test]
fn a_picture_has_no_page_and_a_line_of_the_note_comes_first() {
    let mut run = flat();
    run.look_again();
    run.keys("/0047");
    let screen = run.screen();
    assert!(screen.contains("label.jpg"), "{screen}");
    assert!(screen.contains("Serial 0047"), "{screen}");
    assert!(!screen.contains("page 1"), "{screen}");
    // Half in the note and half in its file: the file is why it is here.
    run.press(KeyCode::Esc);
    run.keys("/deposit furnace");
    assert!(run.screen().contains("page 2"));
    // All of it in the note: the file is not needed.
    run.press(KeyCode::Esc);
    run.keys("/deposit");
    let screen = run.screen();
    assert!(screen.contains("Ask about the deposit."), "{screen}");
    assert!(!screen.contains("page 2"), "{screen}");
}

#[test]
fn results_of_two_heights_are_gone_through_and_clicked() {
    let texts: Vec<(String, String)> = (0..30)
        .map(|number| {
            let shows = if number % 3 == 0 {
                "furnace".to_owned()
            } else {
                format!("![](../assets/f{number}.pdf)")
            };
            (
                format!("Many/{number:02}.md"),
                format!("# N{number:02}\n\n{shows}\n"),
            )
        })
        .collect();
    let files: Vec<(&str, &str)> = texts
        .iter()
        .map(|(rel, text)| (rel.as_str(), text.as_str()))
        .collect();
    for height in [6, 11, 16, 24] {
        let mut run = Run::new(140, height, &files);
        for number in 0..30 {
            run.has_read(&format!("assets/f{number}.pdf"), &["a furnace"]);
        }
        run.look_again();
        run.keys("/furnace");
        run.press(KeyCode::Enter);
        assert_eq!(run.app.hits.len(), 30);
        for code in [KeyCode::Down, KeyCode::Up] {
            for _ in 0..30 {
                run.press(code);
                let title = run.app.hits[run.app.hit].title.clone();
                let screen = run.screen();
                let listed = screen.lines().skip(1).any(|row| row.contains(&title));
                assert!(listed, "{height} {title}: {screen}");
                assert!(screen.contains('▌'), "{height} {title}: {screen}");
            }
        }
    }
}

#[test]
fn the_setting_is_kept_to() {
    let run = flat();
    assert_eq!(run.notes.file_texts().len(), 2);
    let off = settings::Settings {
        search_files: false,
        ..settings::Settings::default()
    };
    off.save(&run.notes.data_dir).unwrap();
    assert!(run.notes.file_texts().is_empty());
}

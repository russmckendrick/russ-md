//! Pasting and copying with formatting. The clipboard is the user's: what is on it is told
//! here, and nothing is put there.

use std::time::Instant;

use russmd_core::pasted::Saved;

use super::*;

const PLAN: &str = "Work/Plan.md";

fn plan(text: &str) -> Run {
    let mut run = Run::new(120, 34, &[(PLAN, text)]);
    run.app.has_clipboard = true;
    run.keys("3");
    run
}

impl Run {
    fn write_in(&mut self) {
        let ask = self.press(KeyCode::Char('e'));
        self.carry_out(ask);
        self.screen();
    }

    /// Chooses a command in the menu at the caret.
    fn choose_in_text_menu(&mut self, name: &str) -> Option<Ask> {
        self.app
            .key(KeyEvent::new(KeyCode::Char('o'), KeyModifiers::CONTROL));
        for _ in 0..40 {
            let picker = self.app.picker.as_ref().unwrap();
            if picker.offers[picker.at].name == name {
                break;
            }
            self.press(KeyCode::Down);
        }
        self.press(KeyCode::Enter)
    }

    /// Chooses the command in the menu at the caret, and has it find `html` or `words`.
    fn paste_formatted(&mut self, html: Option<&str>, words: Option<&str>) {
        let ask = self.choose_in_text_menu("Paste with Formatting");
        let Some(Ask::PasteFormatted { rel, is_note }) = ask else {
            panic!("{ask:?}");
        };
        let rel_of = is_note.then_some(&*rel);
        let pasted = html.and_then(|html| self.notes.read_pasted(html, rel_of));
        self.app.told(Told::Formatted {
            rel,
            pasted: pasted.map(Box::new),
            words: words.map(str::to_owned),
        });
        self.screen();
    }

    fn undo(&mut self) {
        self.app
            .key(KeyEvent::new(KeyCode::Char('z'), KeyModifiers::CONTROL));
    }
}

#[test]
fn what_was_copied_goes_in_as_markdown() {
    let mut run = plan("# Plan\n\n");
    run.write_in();
    run.press(KeyCode::Down);
    run.press(KeyCode::Down);
    let html = "<h2>Bring</h2><ul><li>A <b>map</b></li><li>\u{202e}Water\u{7}</li></ul>";
    run.paste_formatted(Some(html), Some("Bring A map Water"));
    assert_eq!(run.written(), "# Plan\n\n## Bring\n\n- A **map**\n- Water");
    run.undo();
    assert_eq!(run.written(), "# Plan\n\n");
}

#[test]
fn only_words_go_in_code_and_when_there_is_nothing_else() {
    let mut run = plan("```\n\n```\n");
    run.write_in();
    run.press(KeyCode::Down);
    run.paste_formatted(Some("<b>a</b>"), Some("a"));
    assert_eq!(run.written(), "```\na\n```\n");
    run.paste_formatted(None, Some("*b"));
    assert_eq!(run.written(), "```\na*b\n```\n");
    run.paste_formatted(None, None);
    assert!(run.screen().contains("Nothing has been copied"));
}

#[test]
fn the_pictures_of_a_paste_follow_it() {
    let html = r#"<p>See <img src="https://example.com/a.png" alt="A map"></p>"#;
    let saved: Saved = vec![(
        "https://example.com/a.png".to_owned(),
        "assets/2026/12/a.png".into(),
    )];
    let mut run = plan("# Plan\n\n");
    run.write_in();
    run.press(KeyCode::Down);
    run.press(KeyCode::Down);
    run.paste_formatted(Some(html), None);
    let Some(Ask::FetchPictures { rel, near, .. }) = run.app.due(Instant::now()) else {
        panic!("the picture is not asked for");
    };
    run.keys(" there");
    let came = |lost| Told::Pictures {
        rel: rel.clone(),
        near,
        saved: saved.clone(),
        lost,
    };
    run.app.told(came(0));
    let now = "# Plan\n\nSee ![A map](../assets/2026/12/a.png) there";
    assert_eq!(run.written(), now);

    // A note that is closed by then has it put in its file.
    let mut run = plan("# Plan\n\n![A map](https://example.com/a.png)\n");
    run.app.told(came(1));
    let screen = run.screen();
    assert!(screen.contains("A picture was not saved"), "{screen}");
    let ask = run.app.due(Instant::now());
    assert!(matches!(ask, Some(Ask::PutPictures { .. })), "{ask:?}");
    run.carry_out(ask);
    assert_eq!(
        run.read(PLAN),
        "# Plan\n\n![A map](../assets/2026/12/a.png)\n"
    );
}

#[test]
fn a_note_is_copied_with_its_formatting() {
    let mut run = plan("# Plan\n\nSome **bold** words.\n");
    run.keys(":");
    run.keys("Copy with Formatting");
    run.press(KeyCode::Enter);
    assert_eq!(
        run.app.copied.take().unwrap(),
        "# Plan\n\nSome **bold** words.\n"
    );
    assert_eq!(
        run.app.copied_html.take().unwrap(),
        "<h1>Plan</h1><p>Some <b>bold</b> words.</p>"
    );
    // And what is selected, while it is written in.
    run.write_in();
    run.app
        .key(KeyEvent::new(KeyCode::Down, KeyModifiers::SHIFT));
    assert_eq!(run.choose_in_text_menu("Copy with Formatting"), None);
    assert_eq!(run.app.copied_html.take().unwrap(), "<h1>Plan</h1>");
}

#[test]
fn neither_is_offered_where_the_clipboard_is_another_macs() {
    let mut run = plan("# Plan\n");
    run.app.has_clipboard = false;
    run.keys(":");
    run.keys("Copy with Formatting");
    assert!(
        !run.offered()
            .iter()
            .any(|name| name == "Copy with Formatting")
    );
}

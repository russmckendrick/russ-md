//! Folding the headings of a note that is read.

use super::*;

const TEXT: &str = "# Shed\n\nFirst.\n\n## Paint\n\n- [ ] Buy [it](https://a.b)\n\n### Colours\n\nBlue.\n\n## Roof\n\nFelt.\n";

fn read() -> Run {
    let mut run = Run::new(
        120,
        36,
        &[("Shed.md", TEXT), ("Other.md", "See [[Shed#Colours]]")],
    );
    run.keys("3");
    run.show("Shed.md");
    run.press(KeyCode::Enter);
    run
}

impl Run {
    /// What is on the page of the note, without the list beside it.
    fn page(&mut self) -> String {
        let screen = self.screen();
        let lines = screen.lines().filter_map(|line| line.rsplit_once('│'));
        lines.map(|(_, line)| format!("{line}\n")).collect()
    }

    fn show(&mut self, rel: &str) {
        for key in [KeyCode::Down, KeyCode::Up] {
            if self.app.shown.as_ref().unwrap().rel != Path::new(rel) {
                self.press(key);
            }
        }
        assert_eq!(self.app.shown.as_ref().unwrap().rel, Path::new(rel));
    }

    fn tab_to(&mut self, text: &str) {
        let source = self.read("Shed.md");
        for _ in 0..12 {
            self.press(KeyCode::Tab);
            let mark = self.app.chosen_mark().map(|mark| mark.goes.clone());
            if let Some(crate::render::Goes::Heading(at)) = mark
                && source[at..].starts_with(text)
            {
                return;
            }
        }
        panic!("{text} is not gone to: {}", self.screen());
    }
}

#[test]
fn a_heading_is_folded_and_opened_where_it_is() {
    let mut run = read();
    run.tab_to("## Paint");
    let foot = run.screen();
    assert!(foot.contains("space fold or open"), "{foot}");
    let ask = run.press(KeyCode::Char(' '));
    assert!(matches!(ask, Some(Ask::Fold { .. })), "{ask:?}");
    run.carry_out(ask);
    let screen = run.page();
    assert!(screen.contains("▸ Paint"), "{screen}");
    assert!(!screen.contains("Blue.") && !screen.contains("Colours"));
    assert!(screen.contains("Felt."), "{screen}");
    // It is kept where the app keeps it, and the note is as it was.
    let kept = run.notes.folds().of(&run.notes.root, Path::new("Shed.md"));
    assert_eq!(kept.len(), 1);
    assert_eq!(run.read("Shed.md"), TEXT);
    // The box under it is no stop while it is folded.
    run.press(KeyCode::Tab);
    let goes = run.app.chosen_mark().map(|mark| mark.goes.clone());
    assert!(matches!(goes, Some(crate::render::Goes::Heading(_))));
    run.press(KeyCode::BackTab);
    let ask = run.press(KeyCode::Enter);
    run.carry_out(ask);
    assert!(run.page().contains("Blue."));
    let kept = run.notes.folds().of(&run.notes.root, Path::new("Shed.md"));
    assert!(kept.is_empty());
}

#[test]
fn all_of_them_are_folded_by_a_command() {
    let mut run = read();
    run.keys(":");
    run.keys("fold all");
    let ask = run.press(KeyCode::Enter);
    run.carry_out(ask);
    let screen = run.page();
    // The title is not one of them, as in the app.
    assert!(screen.contains("First."), "{screen}");
    assert!(!screen.contains("Colours") && !screen.contains("Felt."));
    run.keys(":");
    run.keys("unfold all");
    let ask = run.press(KeyCode::Enter);
    run.carry_out(ask);
    assert!(run.page().contains("Felt."));
}

#[test]
fn what_is_gone_to_is_opened_for_as_long_as_the_note_is_shown() {
    let mut run = read();
    run.keys(":");
    run.keys("fold all");
    let ask = run.press(KeyCode::Enter);
    run.carry_out(ask);
    run.control('f');
    run.keys("blue");
    let screen = run.page();
    assert!(screen.contains("Blue."), "{screen}");
    assert!(!screen.contains("Felt."), "{screen}");
    run.press(KeyCode::Esc);
    // What is kept is as it was.
    let kept = run.notes.folds().of(&run.notes.root, Path::new("Shed.md"));
    assert!(kept.len() > 2);
    run.press(KeyCode::Esc);
    run.show("Other.md");
    run.show("Shed.md");
    assert!(!run.page().contains("Blue."));
    // And so for a link to a heading that is under another.
    run.show("Other.md");
    run.press(KeyCode::Enter);
    run.press(KeyCode::Tab);
    run.press(KeyCode::Enter);
    let screen = run.page();
    assert!(screen.contains("Colours"), "{screen}");
}

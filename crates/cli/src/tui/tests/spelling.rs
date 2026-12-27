//! What is asked of the checker, and what is done with its answers.

use std::time::Instant;

use super::over::plan;
use super::*;

/// Finds one word in every line that has it.
fn answer(run: &mut Run, wrong: &str) -> usize {
    let mut asked = 0;
    while let Some(Ask::Spell(lines)) = run.app.due(Instant::now()) {
        asked += lines.len();
        let checked = lines.into_iter().map(|line| {
            let places = line.match_indices(wrong);
            let found = places.map(|(at, word)| at..at + word.len()).collect();
            (line, found)
        });
        run.app.told(Told::Spelt(checked.collect()));
    }
    asked
}

impl Run {
    fn misspelt(&self) -> usize {
        self.app.editor.as_ref().unwrap().misspelt.len()
    }
}

#[test]
fn a_misspelt_word_is_marked_and_put_right_from_the_menu() {
    let mut run = plan("Buy teh paint\n\nand teh brush");
    run.app.settings.spell_check = true;
    run.app.guesses = |_| vec!["the".to_owned(), "tech".to_owned()];
    assert_eq!(answer(&mut run, "teh"), 2);
    assert_eq!(run.misspelt(), 2);
    // Nothing more is asked while nothing changes.
    assert_eq!(answer(&mut run, "teh"), 0);
    let red = run.app.look.misspelt.fg;
    let at = run.find("teh brush");
    let buffer = run.terminal.backend().buffer();
    assert_eq!(Some(buffer[at].fg), red);

    for _ in 0..6 {
        run.press(KeyCode::Right);
    }
    run.control('o');
    let screen = run.screen();
    for name in ["the", "tech", "Learn Spelling", "Ignore Spelling"] {
        assert!(screen.contains(name), "{name}: {screen}");
    }
    run.press(KeyCode::Enter);
    assert!(run.written().starts_with("Buy the paint"));
    // Only the line that changed is asked about.
    assert_eq!(answer(&mut run, "teh"), 1);
    assert_eq!(run.misspelt(), 1);
}

#[test]
fn a_word_is_left_alone_in_a_note_or_learned() {
    let mut run = plan("Teh paint");
    run.app.settings.spell_check = true;
    answer(&mut run, "Teh");
    run.press(KeyCode::Right);
    run.control('o');
    assert!(run.screen().contains("No Guesses Found"));
    // It would be learned by the Mac that the test runs on.
    let picker = run.app.picker.as_mut().unwrap();
    let mut names = picker.offers.iter().map(|offer| offer.name.as_str());
    picker.at = names.position(|name| name == "Learn Spelling").unwrap();
    let ask = run.press(KeyCode::Enter);
    assert_eq!(ask, Some(Ask::Learn("Teh".to_owned())));
    run.app.told(Told::Learned);
    assert_eq!(answer(&mut run, "xyz"), 1);
    assert_eq!(run.misspelt(), 0);

    let mut run = plan("Teh paint");
    run.app.settings.spell_check = true;
    answer(&mut run, "Teh");
    run.press(KeyCode::Right);
    run.control('o');
    run.pick_named("Ignore Spelling");
    answer(&mut run, "Teh");
    assert_eq!(run.misspelt(), 0);
}

#[test]
fn nothing_is_checked_when_the_app_does_not() {
    let mut run = plan("Teh paint");
    assert_eq!(answer(&mut run, "Teh"), 0);
    run.app.settings.spell_check = true;
    answer(&mut run, "Teh");
    assert_eq!(run.misspelt(), 1);
    run.app.settings.spell_check = false;
    assert_eq!(answer(&mut run, "Teh"), 0);
    assert_eq!(run.misspelt(), 0);
}

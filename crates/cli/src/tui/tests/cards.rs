//! The cards of web pages: made of an address that is pasted or added, and drawn. No site is
//! asked for any of these: what one would say is told.

use std::time::{Duration, Instant};

use super::*;
use crate::render::{Goes, plain, preview, render};

const PLAN: &str = "Work/Plan.md";
const ADDRESS: &str = "https://terminal-svg.dev/";
const CARD: &str =
    "[Terminal SVG](https://terminal-svg.dev/ \"terminal-svg.dev · Recordings as pictures\")";

fn told() -> Clip {
    Clip::told(
        "Terminal SVG",
        "terminal-svg.dev · Recordings as pictures",
        None,
    )
}

fn plan(text: &str) -> Run {
    let mut run = Run::new(130, 34, &[(PLAN, text)]);
    run.keys("3");
    let ask = run.press(KeyCode::Char('e'));
    run.carry_out(ask);
    run.screen();
    run
}

impl Run {
    /// What the loop does while nothing is typed: every page answers `clip` at once.
    fn pass(&mut self, clip: Option<&Clip>) {
        let later = Instant::now() + Duration::from_secs(5);
        while let Some(ask) = self.app.due(later) {
            match ask {
                Ask::Preview { rel, links } => {
                    for link in links {
                        self.app.answered(rel.clone(), link, clip.cloned());
                    }
                }
                ask => {
                    let told = perform(&self.notes, &self.index(), ask);
                    if let Told::Failed(problem) | Told::NotStored(problem) = &told {
                        panic!("{problem}");
                    }
                    self.app.told(told);
                    self.scan();
                }
            }
        }
    }

    fn text(&self) -> String {
        self.app.editor.as_ref().unwrap().lines().join("\n")
    }
}

#[test]
fn an_address_pasted_on_a_line_of_its_own_becomes_a_card() {
    let mut run = plan("# Plan\n\nBefore\n\n\n\nAfter\n");
    for _ in 0..4 {
        run.press(KeyCode::Down);
    }
    run.app.paste("https://terminal-svg.dev/\r");
    assert_eq!(
        run.text(),
        format!("# Plan\n\nBefore\n\n{ADDRESS}\n\nAfter\n")
    );
    assert!(matches!(
        run.app.due(Instant::now()),
        Some(Ask::Preview { .. })
    ));
    assert!(run.screen().contains("Asking the page"));
    let link = clip::pasted(ADDRESS).unwrap();
    run.app.answered(PLAN.into(), link, Some(told()));
    run.pass(None);
    let carded = format!("# Plan\n\nBefore\n\n{CARD}\n\nAfter\n");
    assert_eq!(run.text(), carded);
    assert_eq!(run.read(PLAN), carded);
    // The caret is under it, and it is drawn as it is when it is read.
    let screen = run.screen();
    assert!(screen.contains("Terminal SVG") && screen.contains("Recordings as pictures"));
    assert!(!screen.contains("](https"), "{screen}");
    // On it, its markdown is there to be changed.
    run.press(KeyCode::Up);
    assert!(run.screen().contains("[Terminal SVG](https"));
}

#[test]
fn one_undo_brings_the_address_back_and_one_redo_the_card() {
    let mut run = plan("Before\n\n");
    run.press(KeyCode::Down);
    run.app.paste(ADDRESS);
    run.pass(Some(&told()));
    let carded = format!("Before\n\n{CARD}\n\n");
    let carded = run
        .text()
        .starts_with(carded.trim_end())
        .then(|| run.text());
    let carded = carded.unwrap();
    run.control('z');
    assert!(
        run.text().contains(&format!("\n{ADDRESS}")),
        "{}",
        run.text()
    );
    assert!(!run.text().contains("[Terminal"));
    run.control('y');
    assert_eq!(run.text(), carded);
    run.control('z');
    run.control('z');
    assert_eq!(run.text(), "Before\n\n", "and then what was before it");
}

#[test]
fn an_address_anywhere_else_stays_as_it_is() {
    for (text, down) in [
        ("See  here\n", 0),
        ("```\n\n```\n", 1),
        ("---\na: 1\n\n---\n", 2),
    ] {
        let mut run = plan(text);
        run.app
            .key(KeyEvent::new(KeyCode::Home, KeyModifiers::CONTROL));
        while run.app.editor.as_ref().unwrap().caret().0 > down {
            run.press(KeyCode::Up);
        }
        while run.app.editor.as_ref().unwrap().caret().0 < down {
            run.press(KeyCode::Down);
        }
        if down == 0 {
            run.press(KeyCode::Right);
        }
        run.app.paste(ADDRESS);
        assert!(run.text().contains(ADDRESS));
        assert_eq!(run.app.asking, 0, "{text}");
    }
    // Nor is one asked about that is private or seems to hold a key.
    for address in ["http://localhost:3000/", "https://a.com/reset?token=abc"] {
        let mut run = plan("\n");
        run.app.paste(address);
        assert_eq!(run.app.asking, 0, "{address}");
    }
}

#[test]
fn a_site_that_does_not_answer_leaves_the_address() {
    let mut run = plan("\n");
    run.app.paste(ADDRESS);
    run.pass(None);
    assert!(run.text().starts_with(ADDRESS));
    assert_eq!(run.app.asking, 0);
    assert!(run.app.said.is_none());
}

#[test]
fn what_is_typed_while_the_site_answers_is_kept_and_so_is_the_caret() {
    let mut run = plan("\n\nAfter\n");
    run.app.paste(ADDRESS);
    run.press(KeyCode::Down);
    run.press(KeyCode::Down);
    run.keys("xyz");
    run.pass(Some(&told()));
    assert_eq!(run.text(), format!("{CARD}\n\nxyzAfter\n"));
    run.keys("!");
    assert!(run.text().contains("xyz!After"));
}

#[test]
fn an_address_that_was_changed_or_taken_out_is_not_made_a_card() {
    let mut run = plan("\n");
    run.app.paste(ADDRESS);
    run.keys("more");
    run.pass(Some(&told()));
    assert!(run.text().starts_with("https://terminal-svg.dev/more"));
    assert!(!run.notes.root.join("assets").exists());
}

#[test]
fn a_note_that_is_closed_first_gets_its_card_in_the_file() {
    let mut run = plan("One\n\n");
    run.press(KeyCode::Down);
    run.app.paste(ADDRESS);
    run.press(KeyCode::Esc);
    let ask = run.app.due(Instant::now()).unwrap();
    let Ask::Preview { rel, links } = ask else {
        panic!("{ask:?}")
    };
    run.pass(None);
    assert!(run.app.editor.is_none());
    for link in links {
        run.app.answered(rel.clone(), link, Some(told()));
    }
    run.pass(None);
    assert!(run.read(PLAN).contains(CARD), "{}", run.read(PLAN));
    assert!(run.screen().contains("Recordings as pictures"));
}

#[test]
fn an_address_added_to_today_or_the_inbox_becomes_a_card() {
    let mut run = Run::new(130, 34, &sample());
    run.keys("a");
    run.app.paste(ADDRESS);
    let ask = run.press(KeyCode::Enter);
    run.carry_out(ask);
    run.pass(Some(&told()));
    assert!(run.read("Daily/2026-12-24.md").contains(CARD));
    // An item is not only an address.
    run.keys("t");
    run.app.paste(ADDRESS);
    let ask = run.press(KeyCode::Enter);
    run.carry_out(ask);
    assert_eq!(run.app.asking, 0);
    run.keys("n");
    run.app.paste("A page\nhttps://terminal-svg.dev/");
    let ask = run.press(KeyCode::Enter);
    run.carry_out(ask);
    run.pass(Some(&told()));
    assert!(run.read("Inbox/A page.md").contains(CARD));
}

#[test]
fn a_picture_is_saved_and_linked_from_the_note() {
    let mut png = Vec::from(*b"\x89PNG\r\n\x1a\n");
    png.extend([0; 64]);
    let mut run = plan("\n");
    run.app.paste(ADDRESS);
    run.pass(Some(&Clip::told("A / B", "terminal-svg.dev", Some(png))));
    let text = run.read(PLAN);
    assert!(
        text.starts_with("[![A / B](../assets/2026/12/A%20"),
        "{text}"
    );
    assert!(run.notes.root.join("assets/2026/12").is_dir());
    assert!(run.screen().contains("A / B"));
}

#[test]
fn only_a_line_that_is_a_card_is_one() {
    let found = preview(CARD).unwrap();
    assert_eq!(found.title, "Terminal SVG");
    for not in [
        "[words](https://terminal-svg.dev/)",
        "[words](https://terminal-svg.dev/ \"another title\")",
        "[words](https://youtu.be/jNQXAC9IVRw)",
        "[![badge](a.svg)](https://github.com/a/b)",
        "[[Plan]]",
        "- [ ] item",
        &format!("{CARD} and words"),
        &format!("See {CARD}"),
    ] {
        assert_eq!(preview(not), None, "{not}");
    }
    assert!(preview("[![Zoo](a.jpg)](https://youtu.be/jNQXAC9IVRw \"jawed\")").is_some());
}

#[test]
fn a_card_is_read_and_followed_and_what_is_under_it_is_kept() {
    let look = Look::theme(&ThemeTokens::pro_dark(Accent::default()), Depth::Full);
    let note = format!("# Plan\n\n{CARD}\nUnder it\n\n> {CARD}\n");
    for width in [20, 44, 88] {
        let drawn = render(&note, width, &look, None);
        for line in &drawn {
            assert!(line.line.width() <= width, "{width}: {}", line.line);
        }
        let text = plain(&drawn).join("\n");
        assert!(
            text.contains("Terminal SVG") && text.contains("Under it"),
            "{text}"
        );
        assert!(!text.contains("]("), "{text}");
        let goes = drawn
            .iter()
            .flat_map(|line| &line.marks)
            .map(|mark| &mark.goes);
        let to = Goes::Address(ADDRESS.to_owned());
        assert!(goes.clone().count() >= 2 && goes.clone().any(|goes| *goes == to));
    }
}

#[test]
fn an_address_by_itself_can_be_followed() {
    let look = Look::theme(&ThemeTokens::pro_dark(Accent::default()), Depth::Full);
    let note = "See https://a.com/b_(c), (https://d.org). Not http or https://.\n\n`https://no.com` #tag https://e.com/#part\n";
    let drawn = render(note, 80, &look, None);
    let to: Vec<String> = drawn
        .iter()
        .flat_map(|line| &line.marks)
        .map(|mark| match &mark.goes {
            Goes::Address(address) => address.clone(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        to,
        [
            "https://a.com/b_(c)",
            "https://d.org",
            "https://e.com/#part"
        ]
    );
    assert_eq!(
        plain(&drawn)[0],
        "See https://a.com/b_(c), (https://d.org). Not http or https://."
    );
}

//! Pictures: a note with some in it, drawn as a terminal that knows how would have it.

use ratatui::style::Color;
use resvg::tiny_skia::Pixmap;

use super::*;
use crate::tui::pictures::draw_all;

const HOST: &str = "# Host\n\nBefore\n![A shed](assets/shed.png)\nafter it.\n\n```mermaid\nflowchart TD\n  A --> B\n```\n\n![On the web](https://example.com/a.png)\n\n- [![A page](assets/shed.png)](https://example.com \"example.com\")\n\nThe end.\n";

impl Run {
    /// A run on [`HOST`], with a picture 200 by 100 pixels in a terminal of 10 by 20 a cell.
    fn with_pictures() -> Run {
        let mut run = Run::new(140, 60, &[("Host.md", HOST)]);
        fs::create_dir_all(run.notes.root.join("assets")).unwrap();
        run.save_picture(200, 100);
        let tokens = run.app.look.tokens.clone();
        run.app.pictures = Some(Pictures::with_cell(tokens, (10, 20)));
        run.keys("3");
        run
    }

    fn save_picture(&self, width: u32, height: u32) {
        let page = Pixmap::new(width, height).unwrap();
        let png = page.encode_png().unwrap();
        fs::write(self.notes.root.join("assets/shed.png"), png).unwrap();
    }

    /// Draws the page and then what it wants, as the loop and the thread do. Gives back how
    /// many pictures came.
    pub(super) fn hang(&mut self) -> usize {
        self.screen();
        let (wants, wanted) = mpsc::channel();
        let (tell, told) = mpsc::channel();
        for want in self.app.pictures.as_mut().unwrap().take_wants() {
            wants.send(want).unwrap();
        }
        drop(wants);
        draw_all(&self.notes.root, &wanted, &tell);
        drop(tell);
        told.into_iter().map(|came| self.app.told(came)).count()
    }

    fn codes(&mut self) -> String {
        let codes = self.app.pictures.as_mut().unwrap().take_codes();
        String::from_utf8(codes).unwrap()
    }

    /// The cells that are parts of pictures.
    pub(super) fn parts(&mut self) -> usize {
        self.screen();
        let buffer = self.terminal.backend().buffer();
        let is_part = |cell: &&ratatui::buffer::Cell| cell.symbol().starts_with('\u{10eeee}');
        buffer.content.iter().filter(is_part).count()
    }
}

#[test]
fn a_note_has_its_pictures_once_they_are_here() {
    let mut run = Run::with_pictures();
    let screen = run.screen();
    assert!(screen.contains("[A shed, shed.png]"), "{screen}");
    assert!(screen.contains("Diagram"), "{screen}");
    // The picture is asked for once, though it is in the note twice.
    assert_eq!(run.hang(), 2);
    let screen = run.screen();
    assert!(!screen.contains("shed.png"), "{screen}");
    assert!(!screen.contains("Diagram"), "{screen}");
    // The words round it are still there, and a page's card has its title.
    for there in ["Before", "after it.", "A page", "The end."] {
        assert!(screen.contains(there), "{there}: {screen}");
    }
    // One on the web is never fetched.
    assert!(screen.contains("[On the web, a.png]"), "{screen}");
    let codes = run.codes();
    assert_eq!(codes.matches("a=t,f=100").count(), 2);
    assert!(codes.contains("a=p,U=1"));
    assert!(codes.contains("c=20,r=5"), "{codes:.400}");
    assert!(run.parts() > 2 * 20 * 5);
    // Drawn again, nothing more is sent.
    run.scan();
    run.screen();
    assert_eq!(run.codes(), "");
}

#[test]
fn a_picture_that_is_changed_is_read_again_and_one_that_is_not_is_left() {
    let mut run = Run::with_pictures();
    run.hang();
    run.screen();
    run.codes();
    run.scan();
    assert_eq!(run.hang(), 0);
    let path = run.notes.root.join("assets/shed.png");
    run.save_picture(400, 100);
    let later = std::time::SystemTime::now() + Duration::from_secs(5);
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(later)
        .unwrap();
    run.scan();
    assert_eq!(run.hang(), 1);
    run.screen();
    let codes = run.codes();
    assert!(codes.contains("a=d,d=I"));
    assert!(codes.contains("c=40,r=5"));
    // And one that has gone is named.
    fs::remove_file(&path).unwrap();
    run.scan();
    run.hang();
    assert!(run.screen().contains("[A shed, shed.png]"));
}

#[test]
fn p_names_the_pictures_and_another_theme_draws_the_diagrams_again() {
    let mut run = Run::with_pictures();
    run.hang();
    run.keys("p");
    assert_eq!(run.parts(), 0);
    assert!(run.screen().contains("[A shed, shed.png]"));
    run.keys("p");
    assert!(run.parts() > 0);
    let dark = ThemeTokens::pro_dark(Accent::default());
    run.app.restyle(Look::theme(&dark, Depth::Full));
    assert!(run.screen().contains("Diagram"));
    assert_eq!(run.hang(), 1);
    assert!(!run.screen().contains("Diagram"));
    // Nothing of them is left in the terminal at the end.
    run.codes();
    let codes = run.app.pictures.as_mut().unwrap().let_go();
    assert_eq!(String::from_utf8(codes).unwrap().matches("d=I").count(), 2);

    let mut run = Run::new(140, 30, &sample());
    run.keys("p");
    assert!(run.screen().contains("Ghostty"));
}

#[test]
fn a_page_s_picture_is_its_link_and_a_box_goes_over_pictures() {
    let mut run = Run::with_pictures();
    run.hang();
    let first = run.parts();
    let buffer = run.terminal.backend().buffer().clone();
    let at = buffer
        .content
        .iter()
        .rposition(|cell| cell.symbol().starts_with('\u{10eeee}'))
        .unwrap();
    assert!(matches!(buffer.content[at].fg, Color::Rgb(..)));
    let (column, row) = buffer.pos_of(at);
    assert_eq!(
        run.mouse_down(column, row),
        Some(Ask::Open("https://example.com".to_owned()))
    );
    run.keys("?");
    assert!(run.parts() < first);
    run.keys("?");
    assert_eq!(run.parts(), first);
}

#[test]
fn a_page_that_is_cleared_has_its_pictures_sent_again() {
    let mut run = Run::with_pictures();
    run.hang();
    run.screen();
    run.codes();
    run.app.cleared();
    run.hang();
    run.screen();
    let codes = run.codes();
    assert_eq!(codes.matches("a=t,f=100").count(), 2);
    assert!(run.parts() > 0);
}

#[test]
fn a_card_has_its_picture_beside_its_words_when_read_and_when_written_near() {
    let mut run = Run::with_pictures();
    let about = "What the page says it is about, in enough words for its card. ".repeat(4);
    let card = format!("[![A page](assets/shed.png)](https://a.com \"a.com · {about}\")");
    let text = format!("# Host\n\n{card}\n\nThe end.\n");
    fs::write(run.notes.root.join("Host.md"), text).unwrap();
    run.scan();
    run.hang();
    let read = run.parts();
    assert!(read > 0);
    let screen = run.screen();
    assert!(!screen.contains("[A page"), "{screen}");
    let beside = |screen: &str| {
        let mut lines = screen.lines();
        lines.any(|line| line.contains('\u{10eeee}') && line.contains("A page"))
    };
    assert!(beside(&screen), "{screen}");
    let ask = run.press(KeyCode::Char('e'));
    run.carry_out(ask);
    run.hang();
    assert!(run.parts() > 0);
    let screen = run.screen();
    assert!(beside(&screen) && screen.contains("The end."), "{screen}");
    // With the caret on it there is its markdown and no picture.
    run.press(KeyCode::Down);
    run.press(KeyCode::Down);
    assert_eq!(run.parts(), 0);
    assert!(run.screen().contains("[![A page]"));
}

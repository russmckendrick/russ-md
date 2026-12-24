//! A line being typed.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::text::Span;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::look::Look;
use crate::notes::is_direction;

/// How a line break that was pasted is shown. Each line is then a todo of its own.
const BREAK: &str = "⏎";

/// The text, and the caret as a count of its characters as a reader sees them.
#[derive(Clone, Debug, Default)]
pub struct Input {
    parts: Vec<String>,
    caret: usize,
}

impl Input {
    pub fn text(&self) -> String {
        self.parts.concat()
    }

    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    /// Puts text in at the caret. A paste can bring line breaks, which are kept.
    pub fn insert(&mut self, text: &str) {
        let text: String = text
            .replace("\r\n", "\n")
            .replace(['\r'], "\n")
            .replace('\t', " ")
            .chars()
            .filter(|&character| {
                character == '\n' || !(character.is_control() || is_direction(character))
            })
            .collect();
        let before = self.parts[..self.caret].concat();
        let after = self.parts[self.caret..].concat();
        // Worked out again from the whole, since an accent joins the letter before it.
        let head = format!("{before}{text}");
        self.caret = head.graphemes(true).count();
        self.parts = format!("{head}{after}")
            .graphemes(true)
            .map(str::to_owned)
            .collect();
        self.caret = self.caret.min(self.parts.len());
    }

    /// Acts on a key. `false` if it means nothing to a line of text.
    pub fn key(&mut self, key: KeyEvent) -> bool {
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        let option = key.modifiers.contains(KeyModifiers::ALT);
        match key.code {
            KeyCode::Char('a') if control => self.caret = 0,
            KeyCode::Char('e') if control => self.caret = self.parts.len(),
            KeyCode::Char('u') if control => {
                self.parts.drain(..self.caret);
                self.caret = 0;
            }
            KeyCode::Char('k') if control => self.parts.truncate(self.caret),
            KeyCode::Char('w') if control => self.delete_word(),
            KeyCode::Backspace if option => self.delete_word(),
            KeyCode::Char('b') if option => self.caret = self.word_before(),
            KeyCode::Char('f') if option => self.caret = self.word_after(),
            KeyCode::Left if option || control => self.caret = self.word_before(),
            KeyCode::Right if option || control => self.caret = self.word_after(),
            KeyCode::Char(character) if !control && !option => {
                self.insert(character.encode_utf8(&mut [0; 4]));
            }
            KeyCode::Backspace => {
                if self.caret > 0 {
                    self.caret -= 1;
                    self.parts.remove(self.caret);
                }
            }
            KeyCode::Delete => {
                if self.caret < self.parts.len() {
                    self.parts.remove(self.caret);
                }
            }
            KeyCode::Left => self.caret = self.caret.saturating_sub(1),
            KeyCode::Right => self.caret = (self.caret + 1).min(self.parts.len()),
            KeyCode::Home => self.caret = 0,
            KeyCode::End => self.caret = self.parts.len(),
            _ => return false,
        }
        true
    }

    fn is_word(&self, at: usize) -> bool {
        self.parts
            .get(at)
            .is_some_and(|part| part.chars().any(char::is_alphanumeric))
    }

    fn word_before(&self) -> usize {
        let mut at = self.caret;
        while at > 0 && !self.is_word(at - 1) {
            at -= 1;
        }
        while at > 0 && self.is_word(at - 1) {
            at -= 1;
        }
        at
    }

    fn word_after(&self) -> usize {
        let mut at = self.caret;
        while at < self.parts.len() && !self.is_word(at) {
            at += 1;
        }
        while at < self.parts.len() && self.is_word(at) {
            at += 1;
        }
        at
    }

    fn delete_word(&mut self) {
        let from = self.word_before();
        self.parts.drain(from..self.caret);
        self.caret = from;
    }

    /// The part of the line that fits in `width` cells, with the caret always in it.
    pub fn draw(&self, width: usize, look: &Look) -> Vec<Span<'static>> {
        let shown = |part: &String| -> String {
            if part.contains('\n') {
                BREAK.to_owned()
            } else {
                part.clone()
            }
        };
        let under = self.parts.get(self.caret).map_or(" ".to_owned(), shown);
        let mut room = width.saturating_sub(under.width());
        let mut from = self.caret;
        while from > 0 {
            let wide = shown(&self.parts[from - 1]).width();
            if wide > room {
                break;
            }
            room -= wide;
            from -= 1;
        }
        let mut to = (self.caret + 1).min(self.parts.len());
        while let Some(part) = self.parts.get(to) {
            let wide = shown(part).width();
            if wide > room {
                break;
            }
            room -= wide;
            to += 1;
        }
        let run = |parts: &[String]| parts.iter().map(shown).collect::<String>();
        vec![
            Span::raw(run(&self.parts[from..self.caret])),
            Span::styled(under, look.caret),
            Span::raw(run(self.parts.get(self.caret + 1..to).unwrap_or_default())),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(input: &mut Input, code: KeyCode, modifiers: KeyModifiers) {
        assert!(input.key(KeyEvent::new(code, modifiers)));
    }

    #[test]
    fn a_line_is_edited_as_in_a_shell() {
        let mut input = Input::default();
        for character in "call the plumbr".chars() {
            typed(&mut input, KeyCode::Char(character), KeyModifiers::NONE);
        }
        typed(&mut input, KeyCode::Left, KeyModifiers::NONE);
        typed(&mut input, KeyCode::Char('e'), KeyModifiers::NONE);
        assert_eq!(input.text(), "call the plumber");
        typed(&mut input, KeyCode::Char('w'), KeyModifiers::CONTROL);
        assert_eq!(input.text(), "call the r");
        typed(&mut input, KeyCode::Char('u'), KeyModifiers::CONTROL);
        assert_eq!(input.text(), "r");
    }

    #[test]
    fn characters_are_whole_and_a_paste_keeps_its_lines() {
        let mut input = Input::default();
        input.insert("e");
        input.insert("\u{301}");
        input.insert("👩‍👩‍👧");
        typed(&mut input, KeyCode::Backspace, KeyModifiers::NONE);
        assert_eq!(input.text(), "e\u{301}");
        typed(&mut input, KeyCode::Backspace, KeyModifiers::NONE);
        assert!(input.is_empty());
        input.insert("one\r\ntwo\u{1b}[31m");
        assert_eq!(input.text(), "one\ntwo[31m");
    }

    #[test]
    fn the_caret_is_always_in_view() {
        let mut input = Input::default();
        input.insert("a long line that does not fit");
        for _ in 0..40 {
            let line = input.draw(10, &Look::plain());
            let wide: usize = line.iter().map(|span| span.content.width()).sum();
            assert!(wide <= 10, "{line:?}");
            assert_eq!(line[1].content.width(), 1);
            typed(&mut input, KeyCode::Left, KeyModifiers::NONE);
        }
    }
}

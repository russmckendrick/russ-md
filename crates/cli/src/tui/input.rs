//! A line being typed.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::text::{Line, Span};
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
    /// All of it is selected, so that what is typed takes its place.
    chosen: bool,
}

impl Input {
    pub fn text(&self) -> String {
        self.parts.concat()
    }

    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    /// Selects all of it.
    pub fn choose_all(&mut self) {
        self.caret = self.parts.len();
        self.chosen = !self.parts.is_empty();
    }

    /// Puts text in at the caret. A paste can bring line breaks, which are kept.
    pub fn insert(&mut self, text: &str) {
        self.take_out_chosen();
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

    /// Takes the whole of it out if it is selected. Says whether it was.
    fn take_out_chosen(&mut self) -> bool {
        let chosen = std::mem::take(&mut self.chosen);
        if chosen {
            self.parts.clear();
            self.caret = 0;
        }
        chosen
    }

    /// Acts on a key. `false` if it means nothing to a line of text.
    pub fn key(&mut self, key: KeyEvent) -> bool {
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        let option = key.modifiers.contains(KeyModifiers::ALT);
        let is_typed = matches!(key.code, KeyCode::Char(_)) && !control && !option;
        let deletes = matches!(key.code, KeyCode::Backspace | KeyCode::Delete);
        if deletes && self.take_out_chosen() {
            return true;
        }
        // Anything else but a letter goes from the end of it, with nothing selected.
        self.chosen &= is_typed;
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

    /// The text in lines of `width` cells, broken at its spaces and where it has a break, as
    /// many as `height` with the caret in one of them. `is_on` is whether the caret is to be
    /// seen.
    pub fn draw_lines(
        &self,
        (width, height): (usize, usize),
        is_on: bool,
        look: &Look,
    ) -> Vec<Line<'static>> {
        // A cell is kept for the caret after the last letter.
        let room = width.saturating_sub(1).max(1);
        let mut lines = Vec::new();
        let (mut from, mut wide, mut space) = (0, 0, None);
        let mut at = 0;
        while let Some(part) = self.parts.get(at) {
            if part.contains('\n') {
                lines.push(from..at + 1);
                (from, wide, space, at) = (at + 1, 0, None, at + 1);
                continue;
            }
            if wide + part.width() > room && at > from {
                let next = space.map_or(at, |space| space + 1);
                lines.push(from..next);
                (from, wide, space, at) = (next, 0, None, next);
                continue;
            }
            if part == " " {
                space = Some(at);
            }
            wide += part.width();
            at += 1;
        }
        lines.push(from..self.parts.len());
        let on = lines
            .iter()
            .position(|line| line.contains(&self.caret))
            .unwrap_or(lines.len() - 1);
        let top = if is_on {
            (on + 1).saturating_sub(height)
        } else {
            0
        };
        let run = |parts: &[String]| parts.concat().replace('\n', "");
        let drawn = lines.iter().enumerate().skip(top).take(height);
        drawn
            .map(|(nth, line)| {
                if is_on && self.chosen {
                    return Line::styled(run(&self.parts[line.clone()]), look.caret);
                }
                if !is_on || nth != on {
                    return Line::raw(run(&self.parts[line.clone()]));
                }
                let under = self
                    .parts
                    .get(self.caret)
                    .filter(|part| !part.contains('\n'));
                let after = (self.caret + 1).min(line.end)..line.end;
                Line::from(vec![
                    Span::raw(run(&self.parts[line.start..self.caret])),
                    Span::styled(under.cloned().unwrap_or_else(|| " ".to_owned()), look.caret),
                    Span::raw(run(&self.parts[after])),
                ])
            })
            .collect()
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
        if self.chosen {
            let all = self.parts.iter().map(shown).collect::<String>();
            if all.width() <= width {
                return vec![Span::styled(all, look.caret)];
            }
        }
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
    fn what_is_typed_takes_the_place_of_what_is_selected() {
        let chosen = || {
            let mut input = Input::default();
            input.insert("New step");
            input.choose_all();
            input
        };
        let mut input = chosen();
        typed(&mut input, KeyCode::Char('A'), KeyModifiers::NONE);
        typed(&mut input, KeyCode::Char('b'), KeyModifiers::NONE);
        assert_eq!(input.text(), "Ab");
        let mut input = chosen();
        typed(&mut input, KeyCode::Backspace, KeyModifiers::NONE);
        assert!(input.is_empty());
        // Going anywhere in it is to keep it.
        let mut input = chosen();
        typed(&mut input, KeyCode::Left, KeyModifiers::NONE);
        typed(&mut input, KeyCode::Char('!'), KeyModifiers::NONE);
        assert_eq!(input.text(), "New ste!p");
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
    fn a_text_of_several_lines_is_broken_at_its_spaces() {
        let mut input = Input::default();
        input.insert("one two three\nfour");
        let lines = |input: &Input, size, is_on| -> Vec<String> {
            let lines = input.draw_lines(size, is_on, &Look::plain());
            lines.iter().map(Line::to_string).collect()
        };
        let trimmed = |lines: Vec<String>| -> Vec<String> {
            lines
                .iter()
                .map(|line| line.trim_end().to_owned())
                .collect()
        };
        let all = trimmed(lines(&input, (9, 4), true));
        assert_eq!(all, ["one two", "three", "four"]);
        // The caret is at the end, and the lines that fit are those it is in.
        let last = trimmed(lines(&input, (9, 2), true));
        assert_eq!(last, ["three", "four"]);
        assert_eq!(trimmed(lines(&input, (9, 2), false)), ["one two", "three"]);
        input.insert("\n");
        assert_eq!(lines(&input, (9, 1), true), [" "]);
        // A word that is too long for a line is cut, and none is empty.
        let mut long = Input::default();
        long.insert("abcdefghij");
        assert_eq!(lines(&long, (5, 9), false), ["abcd", "efgh", "ij"]);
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

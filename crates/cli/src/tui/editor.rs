//! The editor for a note, in the note's own column (decision 76 of the plan).
//!
//! `tui-textarea-2` has the text, the caret and undo. Here is what makes it an editor for a
//! note: the file's line ends are kept, markdown is coloured by the scan the app's editor
//! uses, a caret never stops inside a letter that is made of several characters, and it is
//! known what the file held, so that a save never goes over what something else wrote.

use std::ops::Range;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use russmd_core::markdown::{self, Scan};
use russmd_core::text::{self, Format, LineEnding};
use tui_textarea::{CursorMove, TextArea, WrapMode};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::look::Look;
use crate::notes::is_direction;

/// How long after the last change a note is saved by itself.
const PAUSE: Duration = Duration::from_secs(1);
/// How many changes can be undone. The words of a run of typing are one each.
const UNDO: usize = 1000;
/// The widget counts the lines of the screen in 16 bits. A note that could have more than
/// this many, in the narrowest column there is, is not opened.
const MOST_LINES: usize = 60_000;
const NARROWEST: usize = 20;
/// The columns between the stops of a tab.
const TAB: u8 = 4;

/// What a key asks for that is not the text's own.
#[derive(Debug, PartialEq, Eq)]
pub enum Wish {
    Save,
    Close,
    /// Put this on the clipboard.
    Copy(String),
}

/// How the text stands to the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Saved,
    Edited,
    /// The last save did not work, and nothing has been changed since.
    Failed,
}

/// Text to be written, and what the file is thought to hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Save {
    pub rel: PathBuf,
    pub contents: String,
    pub expected: String,
}

pub struct Editor {
    pub rel: PathBuf,
    area: TextArea<'static>,
    format: Format,
    /// What the file held when it was last read or written.
    disk: String,
    /// What is being written.
    saving: Option<String>,
    state: State,
    /// When the text was last changed, until that is saved.
    changed: Option<Instant>,
    closing: bool,
    /// Whether it was to be closed and could not be saved. Asked again, it is let go of.
    stuck: bool,
    /// The text as it was last coloured, and how.
    text: String,
    scan: Scan,
    stale: bool,
}

/// Whether a note is too long to be edited here.
pub fn too_long(contents: &str) -> bool {
    let breaks = contents.bytes().filter(|&byte| byte == b'\n').count();
    contents.len() / NARROWEST + breaks > MOST_LINES
}

impl Editor {
    /// `line` is where to begin, from 0. With none it is where the app would.
    pub fn new(rel: PathBuf, contents: String, line: Option<usize>) -> Editor {
        let (text, format) = text::decode(&contents);
        let mut area = TextArea::from(text.split('\n'));
        area.set_wrap_mode(WrapMode::Word);
        area.set_undo_coalescing(true);
        area.set_max_histories(UNDO);
        area.set_tab_length(TAB);
        area.set_cursor_line_style(Style::new());
        let line = line.unwrap_or_else(|| {
            let caret = russmd_core::passage::opening_caret(&text);
            text[..caret].matches('\n').count()
        });
        let scan = markdown::scan(&text);
        let mut editor = Editor {
            rel,
            area,
            format,
            disk: contents,
            saving: None,
            state: State::Saved,
            changed: None,
            closing: false,
            stuck: false,
            text,
            scan,
            stale: false,
        };
        editor.go(line, 0);
        editor
    }

    /// The caret at the end of the text, where more is written.
    pub fn go_to_end(&mut self) {
        self.area.move_cursor(CursorMove::Bottom);
        self.area.move_cursor(CursorMove::End);
    }

    fn go(&mut self, line: usize, column: usize) {
        let cut = |at: usize| u16::try_from(at).unwrap_or(u16::MAX);
        self.area
            .move_cursor(CursorMove::Jump(cut(line), cut(column)));
    }

    // ----- Saving ----------------------------------------------------------------------------

    /// The text as the file is to have it.
    fn contents(&self) -> String {
        text::encode(&self.area.lines().join("\n"), self.format)
    }

    pub fn state(&self) -> State {
        self.state
    }

    fn touched(&mut self, now: Instant) {
        self.stale = true;
        self.state = State::Edited;
        self.changed = Some(now);
        (self.closing, self.stuck) = (false, false);
    }

    /// Asks for the note to be saved now.
    pub fn save_now(&mut self) {
        if self.state != State::Saved {
            self.state = State::Edited;
            self.changed = Some(
                Instant::now()
                    .checked_sub(PAUSE)
                    .unwrap_or_else(Instant::now),
            );
        }
    }

    /// Asks for the note to be closed, once it is saved.
    pub fn close(&mut self) {
        self.closing = true;
        self.save_now();
    }

    /// What is to be written now, if it is time. One is written after another, since each
    /// has to know what the one before it left.
    pub fn due(&mut self, now: Instant) -> Option<Save> {
        let rested = self
            .changed
            .is_some_and(|changed| now.saturating_duration_since(changed) >= PAUSE);
        if self.saving.is_some() || self.state != State::Edited || !(rested || self.closing) {
            return None;
        }
        Some(self.save())
    }

    fn save(&mut self) -> Save {
        let contents = self.contents();
        self.saving = Some(contents.clone());
        self.state = State::Saved;
        self.changed = None;
        Save {
            rel: self.rel.clone(),
            contents,
            expected: self.disk.clone(),
        }
    }

    /// What is to be written before the program ends, whatever the time.
    pub fn last(&mut self) -> Option<Save> {
        if self.state == State::Saved {
            return None;
        }
        // One that is still being written is written before this.
        if let Some(before) = self.saving.take() {
            self.disk = before;
        }
        Some(self.save())
    }

    pub fn is_stuck(&self) -> bool {
        self.stuck
    }

    pub fn is_saving(&self) -> bool {
        self.saving.is_some()
    }

    /// Whether it can be let go of: it was to be closed, and all of it is in the file.
    pub fn is_done(&self) -> bool {
        self.closing && self.state == State::Saved && self.saving.is_none()
    }

    /// What was asked for has been written, at `rel`: elsewhere if the note had been changed.
    pub fn saved(&mut self, rel: PathBuf) {
        if let Some(contents) = self.saving.take() {
            self.disk = contents;
        }
        self.rel = rel;
    }

    pub fn not_saved(&mut self) {
        self.saving = None;
        self.stuck = std::mem::take(&mut self.closing);
        // Changed again since, it is tried again after a pause like any other.
        if self.state == State::Saved {
            self.state = State::Failed;
            self.changed = None;
        }
    }

    /// The note has been read again. What is there is taken in while nothing here is unsaved.
    pub fn read_again(&mut self, contents: &str) {
        if self.state != State::Saved || self.saving.is_some() || contents == self.disk {
            return;
        }
        if too_long(contents) {
            return;
        }
        let at = self.area.cursor();
        let (text, format) = text::decode(contents);
        self.area
            .set_lines(text.split('\n').map(str::to_owned).collect(), at);
        self.format = format;
        contents.clone_into(&mut self.disk);
        self.scan = markdown::scan(&text);
        self.text = text;
        self.stale = false;
    }

    // ----- Typing ----------------------------------------------------------------------------

    /// How many characters the letter before or after the caret is made of, as a reader
    /// sees letters: an accent or a family of people can be several. 1 at the end of a line.
    fn letter(&self, forward: bool) -> usize {
        let (row, column) = self.area.cursor();
        let mut end = 0;
        for letter in self.area.lines()[row].graphemes(true) {
            let start = end;
            end += letter.chars().count();
            let here = if forward {
                (start..end).contains(&column)
            } else {
                (start + 1..=end).contains(&column)
            };
            if here {
                return if forward {
                    end - column
                } else {
                    column - start
                };
            }
        }
        1
    }

    /// Takes the caret back out of the middle of a letter.
    fn settle(&mut self) {
        let (row, column) = self.area.cursor();
        let mut end = 0;
        for letter in self.area.lines()[row].graphemes(true) {
            let start = end;
            end += letter.chars().count();
            if end >= column {
                if column > start && column < end {
                    self.go(row, start);
                }
                return;
            }
        }
    }

    pub fn key(&mut self, key: KeyEvent, now: Instant) -> Option<Wish> {
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        let option = key.modifiers.contains(KeyModifiers::ALT);
        let plain = !control && !option;
        let changed = match key.code {
            KeyCode::Esc => return Some(Wish::Close),
            KeyCode::Char(character) if control && !option => match character {
                's' => return Some(Wish::Save),
                'c' if self.area.is_selecting() => {
                    self.area.copy();
                    return Some(Wish::Copy(self.area.yank_text()));
                }
                'c' => return Some(Wish::Close),
                'x' if self.area.is_selecting() => {
                    self.area.cut();
                    self.touched(now);
                    return Some(Wish::Copy(self.area.yank_text()));
                }
                'z' => self.area.undo(),
                'y' | 'r' => self.area.redo(),
                'v' => self.area.paste(),
                // What a terminal sends for ⌘⌫.
                'u' => self.area.delete_line_by_head(),
                // What some send for ⇧↩.
                'j' => {
                    self.area.insert_newline();
                    true
                }
                'h' => self.delete(false),
                'd' => self.delete(true),
                'a' | 'e' | 'k' | 'w' | 'n' | 'p' | 'f' | 'b' | 'm' => self.area.input(key),
                _ => false,
            },
            KeyCode::Backspace if plain => self.delete(false),
            KeyCode::Delete if plain => self.delete(true),
            KeyCode::Left | KeyCode::Right if plain => {
                for _ in 0..self.letter(key.code == KeyCode::Right) {
                    self.area.input(key);
                }
                false
            }
            KeyCode::Tab => self.tab(true),
            KeyCode::BackTab => self.tab(false),
            _ => self.area.input(key),
        };
        self.settle();
        if changed {
            self.touched(now);
        }
        None
    }

    fn delete(&mut self, forward: bool) -> bool {
        let letter = self.letter(forward);
        if self.area.is_selecting() || letter == 1 {
            return if forward {
                self.area.delete_next_char()
            } else {
                self.area.delete_char()
            };
        }
        if !forward {
            let (row, column) = self.area.cursor();
            self.go(row, column - letter);
        }
        self.area.delete_str(letter)
    }

    /// Moves an item of a list under the one before it, or back out. Anywhere else a tab is
    /// spaces, and ⇧ tab does nothing.
    fn tab(&mut self, inwards: bool) -> bool {
        let (row, column) = self.area.cursor();
        let line = &self.area.lines()[row];
        let indent = line.len() - line.trim_start_matches(' ').len();
        let Some(step) = marker(&line[indent..]) else {
            return inwards && self.area.insert_tab();
        };
        self.area.cancel_selection();
        self.go(row, 0);
        if inwards {
            self.area.insert_str(" ".repeat(step));
            self.go(row, column + step);
            return true;
        }
        let step = step.min(indent);
        let changed = step > 0 && self.area.delete_str(step);
        self.go(row, column.saturating_sub(step));
        changed
    }

    /// Puts in what was pasted, as a line being typed has it, but with its tabs.
    pub fn paste(&mut self, text: &str, now: Instant) {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let kept = |&character: &char| {
            matches!(character, '\n' | '\t') || !(character.is_control() || is_direction(character))
        };
        let text: String = text.chars().filter(kept).collect();
        if self.area.insert_str(text) {
            self.touched(now);
        }
        self.settle();
    }

    /// Puts the caret where the page was clicked, or selects to there.
    pub fn point(&mut self, at: Position, select: bool) {
        let Some((row, column)) = self.area.cursor_at_position(at) else {
            return;
        };
        if !select {
            self.area.cancel_selection();
        } else if !self.area.is_selecting() {
            self.area.start_selection();
        }
        self.go(row, column);
        self.settle();
    }

    pub fn scroll(&mut self, by: isize) {
        let rows = i16::try_from(by).unwrap_or(0);
        self.area.scroll((rows, 0));
        self.settle();
    }

    /// Where the caret is, as a place in the file.
    pub fn place(&self) -> usize {
        let (row, column) = self.area.cursor();
        let lines = self.area.lines();
        let ends = 1 + usize::from(self.format.line_ending == LineEnding::CrLf);
        let before: usize = lines[..row].iter().map(|line| line.len() + ends).sum();
        let mark = if self.format.bom {
            '\u{feff}'.len_utf8()
        } else {
            0
        };
        mark + before + byte_at(&lines[row], column)
    }

    // ----- Drawing ---------------------------------------------------------------------------

    /// Reads the marks of the markdown again after a change.
    fn read_marks(&mut self) {
        if !std::mem::take(&mut self.stale) {
            return;
        }
        let text = self.area.lines().join("\n");
        let (row, column) = self.area.cursor();
        let lines = self.area.lines();
        let before: usize = lines[..row].iter().map(|line| line.len() + 1).sum();
        let caret = before + byte_at(&lines[row], column);
        self.scan = match self.scan.rescan_line(&self.text, &text, caret) {
            Some((scan, _)) => scan,
            None => markdown::scan(&text),
        };
        self.text = text;
    }

    /// Colours the lines that can be in view, which are those no further from the caret than
    /// the page is tall.
    fn colour(&mut self, height: usize, look: &Look) {
        self.read_marks();
        self.area.clear_custom_highlight();
        let (caret, _) = self.area.cursor();
        let first = caret.saturating_sub(height);
        let selected = self.area.selection_range().map(|(from, to)| {
            let lines = self.area.lines();
            [from, to].map(|(row, column)| (row, byte_at(&lines[row], column)))
        });
        let mut start: usize = self.area.lines()[..first]
            .iter()
            .map(|line| line.len() + 1)
            .sum();
        let mut marked: Vec<(usize, Range<usize>, Style)> = Vec::new();
        let lines = self.area.lines().iter().enumerate();
        for (row, line) in lines.skip(first).take(2 * height + 1) {
            let end = start + line.len();
            // A selection has a tint of its own, and what is coloured in it would have none.
            let free = match selected {
                Some([from, to]) if (from.0..=to.0).contains(&row) => {
                    let from = if from.0 == row { from.1 } else { 0 };
                    let to = if to.0 == row { to.1 } else { line.len() };
                    [0..from, to..line.len()]
                }
                _ => [0..line.len(), 0..0],
            };
            let mut mark = |range: Range<usize>, style: Style| {
                for free in &free {
                    let part = range.start.max(free.start)..range.end.min(free.end);
                    if part.start < part.end {
                        marked.push((row, part, style));
                    }
                }
            };
            if row < self.scan.front_matter {
                mark(0..line.len(), look.muted);
            }
            let spans = &self.scan.spans;
            let from = spans.partition_point(|span| span.range.end <= start);
            for span in spans[from..]
                .iter()
                .take_while(|span| span.range.start < end)
            {
                let part = span.range.start.max(start) - start..span.range.end.min(end) - start;
                mark(part, style_of(span.style, look));
            }
            start = end + 1;
        }
        for (row, part, style) in marked {
            self.area
                .custom_highlight(((row, part.start), (row, part.end)), style, 1);
        }
    }

    /// Draws the text in `page`, and gives back about how many lines it takes and which of
    /// them is the first in view.
    pub fn draw(&mut self, frame: &mut Frame<'_>, page: Rect, look: &Look) -> (usize, usize) {
        self.colour(usize::from(page.height), look);
        self.area.set_style(look.text);
        self.area.set_cursor_style(look.caret);
        self.area.set_selection_style(look.chosen);
        frame.render_widget(&self.area, page);
        // Nothing in a note is to be acted on by the terminal, as with everything drawn here.
        let buffer = frame.buffer_mut();
        for at in page.intersection(buffer.area).positions() {
            let cell = &mut buffer[at];
            let acted_on = |character: char| character.is_control() || is_direction(character);
            if cell.symbol().contains(acted_on) {
                let kept: String = cell
                    .symbol()
                    .chars()
                    .filter(|&character| !acted_on(character))
                    .collect();
                cell.set_symbol(if kept.is_empty() { " " } else { &kept });
            }
        }
        let width = usize::from(page.width).saturating_sub(1).max(1);
        let tall = |lines: &[String]| -> usize {
            lines
                .iter()
                .map(|line| line.width().div_ceil(width).max(1))
                .sum()
        };
        let corner = Position::new(page.x, page.y);
        let top = self.area.cursor_at_position(corner).map_or(0, |at| at.0);
        let lines = self.area.lines();
        (tall(lines), tall(&lines[..top]))
    }

    #[cfg(test)]
    pub fn lines(&self) -> &[String] {
        self.area.lines()
    }

    #[cfg(test)]
    pub fn caret(&self) -> (usize, usize) {
        self.area.cursor()
    }
}

/// How far in what belongs to an item of a list is, if `line` begins one.
fn marker(line: &str) -> Option<usize> {
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let mark = match line.as_bytes().get(digits)? {
        b'-' | b'*' | b'+' if digits == 0 => 1,
        b'.' | b')' if (1..=9).contains(&digits) => digits + 1,
        _ => return None,
    };
    matches!(line.as_bytes().get(mark), Some(b' ')).then_some(mark + 1)
}

/// The byte that character `column` of a line begins at.
fn byte_at(line: &str, column: usize) -> usize {
    line.char_indices()
        .nth(column)
        .map_or(line.len(), |(at, _)| at)
}

fn style_of(marked: markdown::Style, look: &Look) -> Style {
    let mut style = Style::new();
    let kinds = [
        (marked.code, look.code),
        (marked.highlight, look.highlight),
        (marked.tag, look.tag),
        (marked.link, look.link),
        (marked.muted, look.muted),
    ];
    for (_, with) in kinds.into_iter().filter(|(on, _)| *on) {
        style = style.patch(with);
    }
    let changes = [
        (marked.bold, Modifier::BOLD),
        (marked.italic, Modifier::ITALIC),
        (marked.strike, Modifier::CROSSED_OUT),
    ];
    for (_, with) in changes.into_iter().filter(|(on, _)| *on) {
        style = style.add_modifier(with);
    }
    style
}

/// What has a terminal put text on the clipboard.
pub fn clipboard(text: &str) -> Vec<u8> {
    let text = russmd_core::export::base64(text.as_bytes());
    format!("\x1b]52;c;{text}\x07").into_bytes()
}

/// The line of a note's text that the byte at `at` is on, from 0.
pub fn line_of(contents: &str, at: usize) -> usize {
    let before = contents.as_bytes().iter().take(at);
    before.filter(|&&byte| byte == b'\n').count()
}

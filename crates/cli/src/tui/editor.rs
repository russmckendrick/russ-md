//! The editor for a note, in the note's own column (decision 76 of the plan).
//!
//! `tui-textarea-2` has the text, the caret and undo. Here is what makes it an editor for a
//! note: the file's line ends are kept, markdown is coloured by the scan the app's editor
//! uses, a caret never stops inside a letter that is made of several characters, and it is
//! known what the file held, so that a save never goes over what something else wrote.

mod making;
mod over;
mod replacing;
mod sizing;
mod steady;

use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::{ControlFlow, Range};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Clear, Paragraph};
use russmd_core::board::Columns;
use russmd_core::clip::{self, Link};
use russmd_core::dates::{Clock, LocalTime};
use russmd_core::formatting::{self, Change};
use russmd_core::history::By;
use russmd_core::index::Index;
use russmd_core::markdown::{self, Scan};
use russmd_core::note;
use russmd_core::spelling;
use russmd_core::table;
use russmd_core::text::{self, Format, LineEnding};
use tui_textarea::{CursorMove, TextArea, WrapMode};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

pub use self::making::Make;
use self::over::Over;
pub use self::over::{Asked, Face, Part};
pub use self::replacing::Replacements;
use self::steady::Steady;
use crate::look::Look;
use crate::notes::{Apart, is_direction};
use crate::render::{self, Gallery, Preview};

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
    /// Put this there with its formatting, which is HTML.
    CopyFormatted(String, String),
    /// Paste what is there, with its formatting.
    PasteFormatted,
    /// Ask what is at this address, which has just been pasted.
    Ask(Link),
    /// Choose the note that a link is to go to.
    ChooseNote,
    /// Put an image or a file in the notes folder, for the note to show.
    Add(Adding),
    /// Open the menu of what is at the caret.
    Menu,
}

/// An image that is to be added by its address, or it or another file by its path, as typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Adding {
    Address(String),
    File(String),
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
    /// A version was put in it, which is a step of its own in the note's history.
    pub apart: Option<Apart>,
}

pub struct Editor {
    pub rel: PathBuf,
    /// For a day or a time that is put in, unless the note is a template.
    pub clock: Clock,
    pub template: bool,
    /// The columns of the board of todos, for the status of one.
    pub columns: Columns,
    /// The file names of the notes in its folder, for the address of a link.
    pub beside: Vec<String>,
    /// The notes and the tags there are, for what is offered while one is typed.
    pub index: Arc<Index>,
    /// What is up over the text.
    pub over: Over,
    /// What the find bar has found and which of it the bar is on, while it is there. The
    /// caret is in the bar then.
    pub found: Option<(Vec<Range<usize>>, Option<usize>)>,
    /// How often the text has been changed.
    pub changes: u64,
    /// What keeps the line that is written in its place, and the others back.
    pub steady: Steady,
    /// What is asked for the text replacements of macOS, if they are made.
    pub replaces: Option<Replacements>,
    /// Where the caret was left by the last key, if that typed something.
    typed_at: Option<(usize, usize)>,
    /// Where it was last drawn.
    page: Rect,
    /// The misspelt words that are known of.
    pub misspelt: Vec<Range<usize>>,
    area: TextArea<'static>,
    format: Format,
    /// What the file held when it was last read or written.
    disk: String,
    /// What is being written, and the version that was put in it since the last time.
    saving: Option<(String, Option<Apart>)>,
    /// A version that was put in and has not been saved yet.
    apart: Option<Apart>,
    /// The title the note had, which its file is called by.
    title: Option<String>,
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
    /// What the text is, as a number, between the two changes that put a card in. Undoing one
    /// undoes the other.
    between: Vec<u64>,
}

/// A card that is drawn where its markdown is.
struct Laid {
    at: Rect,
    preview: Preview,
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
            clock: Clock::default(),
            template: false,
            columns: Columns::default(),
            beside: Vec::new(),
            index: Arc::default(),
            over: Over::default(),
            found: None,
            changes: 0,
            steady: Steady::default(),
            replaces: None,
            typed_at: None,
            page: Rect::default(),
            misspelt: Vec::new(),
            area,
            format,
            disk: contents,
            saving: None,
            apart: None,
            title: note::title(&text),
            state: State::Saved,
            changed: None,
            closing: false,
            stuck: false,
            text,
            scan,
            stale: false,
            between: Vec::new(),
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
    pub fn contents(&self) -> String {
        text::encode(&self.area.lines().join("\n"), self.format)
    }

    pub fn state(&self) -> State {
        self.state
    }

    fn touched(&mut self, now: Instant) {
        self.stale = true;
        self.changes += 1;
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

    pub fn is_closing(&self) -> bool {
        self.closing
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
        let apart = self.apart.take();
        self.saving = Some((contents.clone(), apart.clone()));
        self.state = State::Saved;
        self.changed = None;
        Save {
            rel: self.rel.clone(),
            contents,
            expected: self.disk.clone(),
            apart,
        }
    }

    /// What is to be written before the program ends, whatever the time.
    pub fn last(&mut self) -> Option<Save> {
        if self.state == State::Saved {
            return None;
        }
        // One that is still being written is written before this.
        if let Some((before, _)) = self.saving.take() {
            self.disk = before;
        }
        Some(self.save())
    }

    pub fn is_stuck(&self) -> bool {
        self.stuck
    }

    /// What is being written, until it is told what became of it.
    pub fn being_saved(&self) -> Option<&str> {
        self.saving.as_ref().map(|(contents, _)| contents.as_str())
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
        if let Some((contents, _)) = self.saving.take() {
            self.disk = contents;
        }
        self.rel = rel;
    }

    pub fn not_saved(&mut self) {
        if let Some((_, apart)) = self.saving.take() {
            self.apart = apart.or(self.apart.take());
        }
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
        self.changes += 1;
        self.misspelt.clear();
        contents.clone_into(&mut self.disk);
        self.scan = markdown::scan(&text);
        self.title = note::title(&text);
        self.text = text;
        self.stale = false;
        self.over = Over::default();
    }

    /// The title the note had when it was last read, and the one it has.
    pub fn titles(&self) -> (Option<&str>, Option<String>) {
        let text = self.area.lines().join("\n");
        (self.title.as_deref(), note::title(&text))
    }

    /// Puts another text in place of this one, as one thing to undo.
    pub fn put_text(&mut self, text: &str, by: By, now: Instant) {
        if self.text() == text {
            return;
        }
        self.apart = Some(Apart {
            by,
            before: self.contents(),
        });
        let change = Change {
            range: 0..self.text.len(),
            with: text.to_owned(),
            select: 0..0,
        };
        self.over = Over::default();
        self.make(&change, now);
        self.save_now();
    }

    /// What the file held when it was last read or written.
    pub fn on_disk(&self) -> &str {
        &self.disk
    }

    /// The file has come to hold just what is here.
    pub fn is_in_file(&mut self, contents: &str) {
        contents.clone_into(&mut self.disk);
        (self.state, self.changed) = (State::Saved, None);
    }

    /// The next save is to replace this, which something else has written, and is due now.
    pub fn expects(&mut self, contents: &str) {
        contents.clone_into(&mut self.disk);
        self.state = State::Edited;
        self.save_now();
    }

    /// All of it, to be written whatever the file holds.
    pub fn save_whole(&mut self) -> String {
        self.save().contents
    }

    /// Has text here that the file does not: what was typed before and could not be saved.
    pub fn hold(&mut self, contents: &str) {
        let disk = self.disk.clone();
        self.read_again(contents);
        self.disk = disk;
        self.state = State::Edited;
    }

    /// Takes what the file holds in place of what is here, as one thing to undo.
    pub fn take_from_file(&mut self, contents: &str, now: Instant) {
        let (text, format) = text::decode(contents);
        let mut at = self.place().min(text.len());
        while !text.is_char_boundary(at) {
            at -= 1;
        }
        let change = Change {
            range: 0..self.text().len(),
            with: text,
            select: at..at,
        };
        self.over = Over::default();
        self.make(&change, now);
        self.format = format;
        self.is_in_file(contents);
    }

    /// Puts the caret at the start of a line, from 0.
    pub fn go_to_line(&mut self, line: usize) {
        self.area.cancel_selection();
        self.go(line, 0);
        self.moved();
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
        if let ControlFlow::Break(wish) = self.over_key(key, now) {
            return wish;
        }
        let typed_at = self.typed_at.take();
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        let option = key.modifiers.contains(KeyModifiers::ALT);
        let plain = !control && !option;
        // With `⇧` it is a new line and no more, where the terminal says that it is held.
        let breaks = plain && !key.modifiers.contains(KeyModifiers::SHIFT);
        let of_table = match key.code {
            KeyCode::Tab => Some(table::Command::NextCell),
            KeyCode::BackTab => Some(table::Command::PreviousCell),
            KeyCode::Enter if breaks => Some(table::Command::NewRow),
            _ => None,
        };
        if let Some(command) = of_table
            && self.is_in_table()
        {
            // Going through cells that were written before changes nothing in them.
            if typed_at == Some(self.area.cursor()) {
                self.replace_before_caret(now);
            }
            if self.in_table(command, now) {
                return None;
            }
        }
        let was = (plain && self.replaces.is_some() && replacing::may_finish(key.code))
            .then(|| self.text().to_owned());
        let changed = match key.code {
            KeyCode::Esc => return Some(Wish::Close),
            KeyCode::Char(character) if control && !option => match character {
                's' => return Some(Wish::Save),
                'o' => return Some(Wish::Menu),
                'c' if self.area.is_selecting() => return self.copy(),
                'c' => return Some(Wish::Close),
                'x' if self.area.is_selecting() => return self.cut(now),
                'z' => self.step(TextArea::undo),
                'y' | 'r' => self.step(TextArea::redo),
                'v' => {
                    let text = self.area.yank_text();
                    return self.paste(&text, now).map(Wish::Ask);
                }
                // What a terminal sends for ⌘⌫.
                'u' => self.area.delete_line_by_head(),
                // What some send for ⇧↩.
                'j' => {
                    self.area.insert_newline();
                    true
                }
                'h' => self.delete(false),
                'd' => self.delete(true),
                'a' | 'e' | 'k' | 'w' | 'n' | 'p' | 'b' | 'm' => self.area.input(key),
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
            KeyCode::Enter if breaks => self.next_item(now) || self.area.input(key),
            KeyCode::Tab => self.tab(true),
            KeyCode::BackTab => self.tab(false),
            _ => self.area.input(key),
        };
        self.settle();
        if changed {
            self.touched(now);
            if let Some(was) = was {
                self.replace_finished(&was, now);
            }
            let typed = plain && matches!(key.code, KeyCode::Char(_));
            self.typed_at = typed.then(|| self.area.cursor());
            self.offer(typed);
        } else {
            self.moved();
        }
        None
    }

    /// Carries a list on to the next line, or ends it on an item with nothing in it.
    /// `false` if the caret is not in one.
    fn next_item(&mut self, now: Instant) -> bool {
        self.read_marks();
        let caret = match self.area.selection_range() {
            Some((from, to)) if from != to => return false,
            _ => self.caret_at(),
        };
        let literal = self.scan.literal_lines();
        let change = formatting::next_item(&self.text, caret..caret, &literal);
        if let Some(change) = &change {
            self.make(change, now);
        }
        change.is_some()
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

    /// Goes back or on by one change. A card is put in by two, which are one to the user.
    fn step(&mut self, by: fn(&mut TextArea<'static>) -> bool) -> bool {
        let changed = by(&mut self.area);
        if changed && !self.between.is_empty() && self.between.contains(&self.number()) {
            by(&mut self.area);
        }
        changed
    }

    fn number(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.area.lines().hash(&mut hasher);
        hasher.finish()
    }

    // ----- Cards -----------------------------------------------------------------------------

    /// Where the caret is in the text, in bytes.
    fn caret_at(&self) -> usize {
        self.byte_of(self.area.cursor())
    }

    /// The moment a day or a time is written for: none in a template, which has words that are
    /// filled in when a note is made from it.
    pub fn when(&self) -> Option<LocalTime> {
        (!self.template).then(|| self.clock.now())
    }

    /// The address in `text`, if a card can be made of it where the caret is.
    fn may_be_card(&mut self, text: &str) -> Option<Link> {
        let link = clip::pasted(text)?;
        self.read_marks();
        let selection = self.area.selection_range().map_or_else(
            || {
                let caret = self.caret_at();
                caret..caret
            },
            |(from, to)| self.byte_of(from)..self.byte_of(to),
        );
        clip::has_own_line(&self.text, &selection, &self.scan.literal_lines()).then_some(link)
    }

    /// Whether the address is still on a line of its own.
    pub fn has_place(&mut self, address: &str) -> bool {
        self.read_marks();
        clip::put(&self.text, address, 0, "").is_some()
    }

    pub fn is_selecting(&self) -> bool {
        self.area.is_selecting()
    }

    /// Puts a card where its address is, nearest to the caret. The caret stays where it is,
    /// or goes under the card if it was still at the address.
    pub fn put_card(&mut self, address: &str, card: &str, now: Instant) {
        self.read_marks();
        let caret = self.caret_at();
        let Some((line, mut with)) = clip::put(&self.text, address, caret, card) else {
            return;
        };
        let row = line_of(&self.text, line.start);
        let (caret_row, caret_column) = self.area.cursor();
        let at_address = caret_row == row;
        // At the end of the note there is a blank line and then one to write on.
        let under = &self.area.lines()[row + 1..];
        let at_end = under.iter().all(|line| line.trim().is_empty());
        if at_address && at_end {
            with.push_str(&"\n".repeat(2usize.saturating_sub(under.len())));
        }
        let added = with.matches('\n').count();
        let above = usize::from(with.starts_with('\n'));
        let long = address.chars().count();
        self.area.cancel_selection();
        // First what is new and then what it takes the place of, so that the text between
        // the two is like no other.
        self.go(row, long);
        self.area.insert_str(&with);
        self.between.push(self.number());
        self.go(row, 0);
        self.area.delete_str(long);
        if at_address {
            self.go(row + above + 1 + usize::from(at_end), 0);
        } else if caret_row > row {
            self.go(caret_row + added, caret_column);
        } else {
            self.go(caret_row, caret_column);
        }
        let closing = self.closing;
        self.touched(now);
        self.closing = closing;
        self.moved();
    }

    /// The cards in view, but for one the caret is in or that is selected: its markdown is
    /// shown, to be changed. Each has the lines its markdown takes.
    fn laid(&self, page: Rect) -> Vec<Laid> {
        let (caret, _) = self.area.cursor();
        let selected = self.area.selection_range();
        let lines = self.area.lines();
        let mut laid = Vec::new();
        let mut last = None;
        // Which line of the text each line of the page is of, to where the text ends.
        let rows: Vec<usize> = (page.y..page.bottom())
            .map_while(|y| {
                let at = self.area.cursor_at_position(Position::new(page.x, y))?;
                (last.replace(at) != Some(at)).then_some(at.0)
            })
            .collect();
        let mut from = 0;
        while from < rows.len() {
            let row = rows[from];
            let tall = rows[from..]
                .iter()
                .take_while(|&&other| other == row)
                .count();
            let next = from + tall;
            let free = row != caret
                && !selected.is_some_and(|(from, to)| (from.0..=to.0).contains(&row))
                && !self
                    .scan
                    .code_blocks
                    .iter()
                    .any(|block| block.contains(&row))
                && row >= self.scan.front_matter;
            if free && let Some(preview) = render::preview(&lines[row]) {
                laid.push(Laid {
                    at: Rect {
                        y: page.y + u16::try_from(from).unwrap_or(0),
                        height: u16::try_from(tall).unwrap_or(1),
                        width: page.width.saturating_sub(1),
                        ..page
                    },
                    preview,
                });
            }
            from = next;
        }
        laid
    }

    /// Puts in what was pasted, as a line being typed has it, but with its tabs. The address
    /// of a page, on a line of its own, is given back to be asked about.
    pub fn paste(&mut self, text: &str, now: Instant) -> Option<Link> {
        if self.paste_address(text) || self.paste_cells(text, now) {
            return None;
        }
        let link = self.may_be_card(text);
        let text = link.as_ref().map_or(text, |link| &link.address);
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let kept = |&character: &char| {
            matches!(character, '\n' | '\t') || !(character.is_control() || is_direction(character))
        };
        let text: String = text.chars().filter(kept).collect();
        if self.area.insert_str(text) {
            self.touched(now);
        }
        self.settle();
        self.offer(false);
        link
    }

    /// Puts the caret where the page was clicked, or selects to there.
    pub fn point(&mut self, at: Position, select: bool) {
        // Under the end of the text it is on the last line.
        let rows = self.rows_of(self.page);
        let at = Position::new(at.x, at.y.min(rows.bottom().saturating_sub(1)));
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
        self.moved();
        self.pointed();
    }

    pub fn scroll(&mut self, by: isize) {
        let rows = i16::try_from(by).unwrap_or(0);
        self.area.scroll((rows, 0));
        self.settle();
        self.moved();
        self.wheeled(by);
    }

    /// Where the caret is, as a place in the file.
    pub fn place(&self) -> usize {
        self.place_in_file(self.area.cursor())
    }

    /// Where the first line in view begins and the last, as places in the file. Nothing until
    /// it has been drawn.
    pub fn view(&self) -> Option<(usize, usize)> {
        let at = |y| {
            let at = Position::new(self.page.x, y);
            let row = self.area.cursor_at_position(at)?.0;
            Some(self.place_in_file((row, 0)))
        };
        let last = self.rows_of(self.page).bottom().checked_sub(1)?;
        Some((at(self.page.y)?, at(last)?))
    }

    fn place_in_file(&self, (row, column): (usize, usize)) -> usize {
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
        let caret = self.caret_at();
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
        // The word that is being typed is not misspelt yet.
        let typing = selected.is_none().then(|| self.caret_at());
        let misspelt = spelling::to_underline(&self.misspelt, typing);
        let mut marked: Vec<(usize, Range<usize>, Style)> = Vec::new();
        let mut found = Vec::new();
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
            let on_line = |range: &&Range<usize>| range.start < end;
            let from = misspelt.partition_point(|word| word.end <= start);
            for word in misspelt[from..].iter().take_while(on_line) {
                mark(
                    word.start.max(start) - start..word.end.min(end) - start,
                    look.misspelt,
                );
            }
            if let Some((places, current)) = &self.found {
                let from = places.partition_point(|place| place.end <= start);
                for (nth, place) in (from..).zip(&places[from..]) {
                    if place.start >= end {
                        break;
                    }
                    let style = if *current == Some(nth) {
                        look.found
                    } else {
                        look.also_found
                    };
                    let part = place.start.max(start) - start..place.end.min(end) - start;
                    found.push((row, part, style));
                }
            }
            start = end + 1;
        }
        for (row, part, style) in marked {
            self.area
                .custom_highlight(((row, part.start), (row, part.end)), style, 1);
        }
        for (row, part, style) in found {
            self.area
                .custom_highlight(((row, part.start), (row, part.end)), style, 2);
        }
    }

    /// Draws the text in `page`, and gives back about how many lines it takes and which of
    /// them is the first in view.
    pub fn draw(
        &mut self,
        frame: &mut Frame<'_>,
        page: Rect,
        look: &Look,
        mut pictures: Option<&mut (dyn Gallery + '_)>,
    ) -> (usize, usize) {
        self.page = page;
        self.colour(usize::from(page.height), look);
        self.area.set_style(look.text);
        // The caret is in the address of a link while that is typed, or in the find bar.
        self.area.set_cursor_style(match &self.found {
            // It is where what the bar is on begins, and that is marked from end to end.
            Some((_, Some(_))) => look.found,
            Some(_) => Style::new(),
            None if self.over.asking.is_some() => Style::new(),
            None => look.caret,
        });
        self.area.set_selection_style(look.chosen);
        let rows = self.steady_rows(page);
        frame.render_widget(&self.area, rows);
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
        for laid in self.laid(page) {
            let (width, rows) = (usize::from(laid.at.width), usize::from(laid.at.height));
            let pictures = pictures
                .as_mut()
                .map(|from| &mut **from as &mut dyn Gallery);
            let card = render::card(&laid.preview, width, Some(rows), look, pictures);
            let card: Vec<Line<'static>> = card.into_iter().map(Line::from).collect();
            frame.render_widget(Clear, laid.at);
            frame.render_widget(Paragraph::new(card).style(look.text), laid.at);
        }
        self.step_back(frame.buffer_mut(), page, look);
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

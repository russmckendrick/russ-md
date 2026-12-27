//! Highlighting in a saved page: where the page's text is on the lines it is drawn on, the
//! passages in it that are marked, and choosing the words of another (the plan, section
//! 3.31).

use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEventKind};
use ratatui::layout::{Position, Rect};
use russmd_core::article::{Marked, Places};
use russmd_core::{lang, link};
use unicode_width::UnicodeWidthChar;

use super::{App, Ask, Column};
use crate::render::{Drawn, Goes, Mark};

/// The text of a page as it is drawn. A passage is looked for in this, and not in the
/// markdown, as the app looks for it in what it shows.
pub struct PageText {
    text: String,
    runs: Vec<Run>,
    /// Where each word is in the text.
    words: Vec<Range<usize>>,
    marks: Vec<Marked>,
}

/// A piece of the text, and the line it is on, from this byte of it.
struct Run {
    at: usize,
    len: usize,
    line: usize,
    from: usize,
}

/// What stands between two pieces of the text, given what is written between them.
fn between(gap: &str) -> &'static str {
    let mut lines = gap.split('\n');
    let same = lines.next().unwrap_or_default();
    match (lines.next(), lines.next()) {
        // Nothing but the marks of a style, or a word that was too long for a line.
        (None, _) if !same.contains(char::is_whitespace) => "",
        (None, _) => " ",
        // An item of a list begins with a mark and a space, and a style with a mark alone.
        (Some(begins), None) if !begins.trim().is_empty() && begins.ends_with(' ') => "\n",
        (Some(_), None) => " ",
        _ => "\n",
    }
}

impl PageText {
    /// `source` is the link's file, `page` where in it the page's text is, and `lines` the
    /// file as it is drawn.
    pub fn of(source: &str, page: &Range<usize>, lines: &[Drawn], marked: &[String]) -> PageText {
        let (mut text, mut runs) = (String::new(), Vec::new());
        let mut last: Option<(usize, usize)> = None;
        for (line, drawn) in lines.iter().enumerate() {
            let shown = drawn.line.to_string();
            for (from, at) in drawn.parts() {
                let Some(part) = shown.get(from.clone()) else {
                    continue;
                };
                if at < page.start || part.is_empty() {
                    continue;
                }
                if let Some((ended, on)) = last {
                    // The cells of a table are apart on the line.
                    let apart = on == line
                        && runs
                            .last()
                            .is_some_and(|run: &Run| run.from + run.len < from.start);
                    let gap = source.get(ended..at).map_or("\n", between);
                    text.push_str(if apart && gap.is_empty() { " " } else { gap });
                }
                runs.push(Run {
                    at: text.len(),
                    len: part.len(),
                    line,
                    from: from.start,
                });
                text.push_str(part);
                last = Some((at + part.len(), line));
            }
        }
        let mut words: Vec<Range<usize>> = Vec::new();
        let mut begins = None;
        for (at, letter) in text.char_indices().chain([(text.len(), ' ')]) {
            match (letter.is_whitespace(), begins) {
                (false, None) => begins = Some(at),
                (true, Some(from)) => {
                    words.push(from..at);
                    begins = None;
                }
                _ => {}
            }
        }
        let marks = Places::new(&text).marks(marked);
        PageText {
            text,
            runs,
            words,
            marks,
        }
    }

    /// The runs of a line, which are together.
    fn on_line(&self, line: usize) -> &[Run] {
        let from = self.runs.partition_point(|run| run.line < line);
        let to = self.runs.partition_point(|run| run.line <= line);
        &self.runs[from..to]
    }

    /// The bytes of a line that show what the text has at `range`.
    fn shows(&self, line: usize, range: &Range<usize>) -> Vec<Range<usize>> {
        let runs = self.on_line(line).iter();
        let part = |run: &Run| {
            let start = range.start.max(run.at);
            let end = range.end.min(run.at + run.len);
            (start < end).then(|| run.from + start - run.at..run.from + end - run.at)
        };
        runs.filter_map(part).collect()
    }

    /// The bytes of a line that are in a passage that is marked.
    pub fn marked_on(&self, line: usize) -> Vec<Range<usize>> {
        let marks = self.marks.iter();
        marks.flat_map(|(at, _)| self.shows(line, at)).collect()
    }

    /// The line a word begins on, and the byte of the line.
    fn place_of(&self, word: usize) -> Option<(usize, usize)> {
        let at = self.words.get(word)?.start;
        self.place_at(at)
    }

    fn place_at(&self, at: usize) -> Option<(usize, usize)> {
        let nth = self.runs.partition_point(|run| run.at + run.len <= at);
        let run = self.runs.get(nth)?;
        Some((run.line, run.from + at.saturating_sub(run.at)))
    }

    /// The word at a byte of a line, or the nearest there is before that on it.
    fn word_at(&self, line: usize, byte: usize) -> Option<usize> {
        let runs = self.on_line(line);
        let run = runs.iter().rfind(|run| run.from <= byte).or(runs.first())?;
        let at = run.at + byte.saturating_sub(run.from).min(run.len.saturating_sub(1));
        let nth = self.words.partition_point(|word| word.end <= at);
        // In the space after a word it is that one.
        let after = self.words.get(nth).is_none_or(|word| word.start > at);
        Some(if after { nth.saturating_sub(1) } else { nth })
    }

    /// The first word that is on this line or after it.
    fn first_from(&self, line: usize) -> Option<usize> {
        let nth = self.runs.partition_point(|run| run.line < line);
        let at = self.runs.get(nth)?.at;
        let word = self.words.partition_point(|word| word.start < at);
        (word < self.words.len()).then_some(word)
    }

    /// The word over or under this one, on the next line that has any.
    fn beside(&self, word: usize, down: bool, lines: &[Drawn]) -> Option<usize> {
        let (line, byte) = self.place_of(word)?;
        let next = if down {
            let nth = self.runs.partition_point(|run| run.line <= line);
            self.runs.get(nth)?.line
        } else {
            let nth = self.runs.partition_point(|run| run.line < line);
            self.runs.get(nth.checked_sub(1)?)?.line
        };
        let cell = width_to(&lines.get(line)?.line.to_string(), byte);
        self.word_at(next, byte_at(&lines.get(next)?.line.to_string(), cell))
    }
}

fn width_to(line: &str, byte: usize) -> usize {
    let before = line.get(..byte).unwrap_or(line);
    before.chars().filter_map(char::width).sum()
}

/// The byte that a cell of the line shows, or its end past that.
fn byte_at(line: &str, cell: usize) -> usize {
    let mut used = 0;
    for (at, letter) in line.char_indices() {
        used += letter.width().unwrap_or(0);
        if used > cell {
            return at;
        }
    }
    line.len()
}

/// Has each passage that is written down over the page lead to where it is in it. `written`
/// is where in the file they are.
pub(super) fn lead_to_passages(lines: &mut [Drawn], written: &[(Range<usize>, String)]) {
    for drawn in lines.iter_mut() {
        let Some(from) = drawn.comes_from() else {
            continue;
        };
        let on = |(at, _): &&(Range<usize>, String)| at.start < from.end && from.start < at.end;
        if let Some((nth, (_, words))) = written.iter().enumerate().find(|(_, one)| on(one)) {
            let first = drawn.parts().next().map_or(0, |(from, _)| from.start);
            let line = drawn.line.to_string();
            drawn.marks = vec![Mark {
                cells: width_to(&line, first)..drawn.line.width(),
                nth,
                goes: Goes::Passage(words.clone()),
            }];
        }
    }
    // They are counted from the top with the links, which have been already.
    let mut counted: HashMap<(bool, usize), usize> = HashMap::new();
    for mark in lines.iter_mut().flat_map(|drawn| &mut drawn.marks) {
        let is_passage = matches!(mark.goes, Goes::Passage(_));
        let next = counted.len();
        mark.nth = *counted.entry((is_passage, mark.nth)).or_insert(next);
    }
}

/// The words of a page that are being chosen, by their numbers.
pub struct Marking {
    rel: PathBuf,
    caret: usize,
    /// Where what is selected begins. Without it, it is the word at the caret.
    from: Option<usize>,
    /// How far down the view the caret was, and in which reading of the notes. The file has
    /// more lines over the page once a passage has been marked.
    row: usize,
    scan: u64,
    /// A key or the pointer has moved it, so that it is to be in view.
    moved: bool,
}

impl App {
    /// The text of the saved page that is shown, if it is here.
    pub fn page_text(&self) -> Option<&PageText> {
        let shown = self.shown.as_ref()?;
        let kept = self.kept.as_ref().filter(|kept| kept.rel == shown.rel)?;
        kept.page.as_ref()
    }

    pub fn is_there_text(&self) -> bool {
        self.page_text().is_some()
    }

    /// Whether it is a saved page that is shown.
    pub fn is_on_link(&self) -> bool {
        let shown = self.shown.as_ref();
        shown.is_some_and(|shown| self.saved(&shown.rel).is_some())
    }

    pub fn is_marking(&self) -> bool {
        self.marking.is_some()
    }

    /// Where in the page's text what is chosen is.
    fn chosen_words(&self) -> Option<Range<usize>> {
        let (marking, page) = (self.marking.as_ref()?, self.page_text()?);
        let last = page.words.len().checked_sub(1)?;
        let caret = marking.caret.min(last);
        let from = marking.from.unwrap_or(caret).min(last);
        let (first, last) = (caret.min(from), caret.max(from));
        Some(page.words[first].start..page.words[last].end)
    }

    /// Whether what is chosen is in a passage that is marked, which marking takes off.
    pub fn is_in_passage(&self) -> bool {
        let page = self.page_text();
        let words = self.chosen_words();
        page.zip(words)
            .is_some_and(|(page, words)| link::marked_at(&page.marks, &words).is_some())
    }

    /// The bytes of a line that are chosen, and those of the word that the caret is on.
    pub fn chosen_on(&self, line: usize) -> (Vec<Range<usize>>, Vec<Range<usize>>) {
        let (Some(marking), Some(page)) = (&self.marking, self.page_text()) else {
            return (Vec::new(), Vec::new());
        };
        let caret = page.words.get(marking.caret);
        let caret = caret.map(|word| page.shows(line, word));
        let words = self.chosen_words().filter(|_| marking.from.is_some());
        let words = words.map(|words| page.shows(line, &words));
        (words.unwrap_or_default(), caret.unwrap_or_default())
    }

    /// Marks what is chosen, or takes the mark off it. With nothing chosen yet the caret goes
    /// into the page, to choose with.
    pub(super) fn highlight(&mut self) -> Option<Ask> {
        let shown = self.shown.as_ref()?;
        let (rel, top) = (shown.rel.clone(), shown.scroll);
        self.saved(&rel)?;
        let Some(page) = self.page_text().filter(|page| !page.words.is_empty()) else {
            let said = lang::terminal::there_is_no_text_of_this_page();
            self.say(said.to_owned(), false);
            return None;
        };
        let Some(words) = self.chosen_words() else {
            let caret = page.first_from(top).unwrap_or(page.words.len() - 1);
            self.begin_marking(rel, caret);
            return None;
        };
        let changes = link::marking(&page.text, &page.marks, words);
        if let Some(marking) = &mut self.marking {
            marking.from = None;
        }
        (!changes.is_empty()).then_some(Ask::ChangeLink {
            rel,
            changes,
            into: None,
        })
    }

    fn begin_marking(&mut self, rel: PathBuf, caret: usize) {
        self.column = Column::Note;
        self.marking = Some(Marking {
            rel,
            caret,
            from: None,
            row: 0,
            scan: self.scan,
            moved: true,
        });
    }

    pub(super) fn follow_marking(&mut self, from: &Path, to: &Path) {
        if let Some(marking) = self.marking.as_mut().filter(|marking| marking.rel == from) {
            marking.rel = to.to_path_buf();
        }
    }

    /// The choosing ends once it is something else that is read.
    pub(super) fn tidy_marking(&mut self) {
        let shown = self.shown.as_ref().map(|shown| &shown.rel);
        let is_read = self.column == Column::Note && self.editor.is_none();
        self.marking
            .take_if(|marking| !is_read || Some(&marking.rel) != shown);
    }

    /// What a key does while words are being chosen. `None` for one that is for the page.
    pub(super) fn marking_key(&mut self, key: KeyEvent) -> Option<Option<Ask>> {
        self.marking.as_ref()?;
        let held = key.modifiers;
        if held.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) {
            return None;
        }
        let turn = usize::try_from(self.whole_note()).unwrap_or(1);
        let kept = self.kept.as_ref()?;
        let (page, marking) = (kept.page.as_ref()?, self.marking.as_mut()?);
        let last = page.words.len().saturating_sub(1);
        let caret = marking.caret.min(last);
        let by_lines = |down: bool, lines: usize| {
            let mut at = caret;
            for _ in 0..lines {
                at = page.beside(at, down, &kept.lines).unwrap_or(at);
            }
            at
        };
        let to = match key.code {
            KeyCode::Esc => {
                self.marking = None;
                return Some(None);
            }
            KeyCode::Enter | KeyCode::Char('=') => return Some(self.highlight()),
            KeyCode::Char(' ') => {
                marking.from = marking.from.is_none().then_some(caret);
                return Some(None);
            }
            KeyCode::Left | KeyCode::Char('h') => caret.saturating_sub(1),
            KeyCode::Right | KeyCode::Char('l') => (caret + 1).min(last),
            KeyCode::Up | KeyCode::Char('k') => by_lines(false, 1),
            KeyCode::Down | KeyCode::Char('j') => by_lines(true, 1),
            KeyCode::PageUp => by_lines(false, turn),
            KeyCode::PageDown => by_lines(true, turn),
            KeyCode::Home | KeyCode::Char('g') => 0,
            KeyCode::End | KeyCode::Char('G') => last,
            _ => return None,
        };
        if held.contains(KeyModifiers::SHIFT) && !matches!(key.code, KeyCode::Char(_)) {
            marking.from.get_or_insert(caret);
        }
        (marking.caret, marking.moved) = (to, true);
        Some(None)
    }

    /// The word under the pointer, in the page as it was last drawn.
    fn word_under(&self, at: Position) -> Option<usize> {
        let area = self.page_area.filter(|area: &Rect| area.contains(at))?;
        let shown = self.shown.as_ref()?;
        let line = shown.scroll + usize::from(at.y - area.y);
        let drawn = self.kept.as_ref()?.lines.get(line)?;
        let byte = byte_at(&drawn.line.to_string(), usize::from(at.x - area.x));
        self.page_text()?.word_at(line, byte)
    }

    /// A drag over the page chooses the words it goes over, and a press lets go of them.
    /// `true` if that is all it does.
    pub(super) fn marking_mouse(&mut self, kind: MouseEventKind, at: Position) -> bool {
        match kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.pressed = self.word_under(at);
                self.marking = None;
                false
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                let Some((from, to)) = self.pressed.zip(self.word_under(at)) else {
                    return false;
                };
                if self.marking.is_none() {
                    let Some(rel) = self.shown.as_ref().map(|shown| shown.rel.clone()) else {
                        return false;
                    };
                    self.begin_marking(rel, to);
                }
                if let Some(marking) = &mut self.marking {
                    (marking.from, marking.caret, marking.moved) = (Some(from), to, true);
                }
                true
            }
            _ => false,
        }
    }

    /// How far down the page is to be drawn, for the caret to be in view and where it was.
    pub fn scroll_for_marking(&mut self, scroll: usize) -> usize {
        let height = self.note_height;
        let Some(marking) = &self.marking else {
            return scroll;
        };
        let line = self
            .page_text()
            .and_then(|page| page.place_of(marking.caret));
        let scan = self.scan;
        let (Some((line, _)), Some(marking)) = (line, &mut self.marking) else {
            return scroll;
        };
        let mut top = scroll;
        if marking.scan != scan {
            top = line.saturating_sub(marking.row);
        }
        if std::mem::take(&mut marking.moved) {
            // A line of the text is kept over it and under it.
            let most = line.saturating_sub(1);
            let least = (line + 2).saturating_sub(height).min(most);
            top = top.clamp(least, most);
        }
        (marking.scan, marking.row) = (scan, line.saturating_sub(top));
        top
    }

    /// Goes to a passage in the page's text.
    pub(super) fn go_to_passage(&mut self, words: &str) {
        let at = self.page_text().and_then(|page| {
            let (at, _) = page.marks.iter().find(|(_, had)| had == words)?;
            page.place_at(at.start)
        });
        let kept = self.kept.as_ref();
        let from = at.and_then(|(line, _)| Some(kept?.lines.get(line)?.at));
        match (from, &mut self.shown) {
            (Some(from), Some(shown)) => shown.from = Some(from),
            _ => {
                let said = lang::terminal::those_words_are_not_in_the_text();
                self.say(said.to_owned(), false);
            }
        }
    }
}

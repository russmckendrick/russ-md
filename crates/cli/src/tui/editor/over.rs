//! What comes up over the text of a note while it is written in: the bar of formats over what
//! is selected, the list of what can go on a line that begins with a slash (the plan,
//! section 3.36), and the list of what finishes a link, a tag, a day and the rest while they
//! are typed (`core::complete`). What each of them writes is `core`'s work, as it is in the
//! app.
//!
//! A terminal has few keys to give, so the key of a format is the mark that it writes.

use russmd_core::lang;
use std::borrow::Cow;
use std::ops::{ControlFlow, Range};
use std::time::Instant;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Position, Rect};
use russmd_core::complete::{self, Offer, Typed};
use russmd_core::dates::LocalTime;
use russmd_core::formatting::{self, Block, Change, Emphasis, State};
use russmd_core::links;
use russmd_core::repeat;
use russmd_core::slash::{self, Insertion, Typing};
use russmd_core::table::Size;
use tui_textarea::CursorMove;
use unicode_width::UnicodeWidthStr;

use super::sizing::Sizing;
use super::{Adding, Editor, Wish, byte_at};
use crate::tui::input::Input;

/// What the bar can do to what is selected, in the order it has them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Bold,
    Italic,
    Strike,
    Highlight,
    Code,
    Link,
    /// One face for the three levels, which come after each other.
    Heading,
    Bulleted,
    Numbered,
    Task,
    Quotation,
}

impl Face {
    pub const ALL: [Face; 11] = [
        Face::Bold,
        Face::Italic,
        Face::Strike,
        Face::Highlight,
        Face::Code,
        Face::Link,
        Face::Heading,
        Face::Bulleted,
        Face::Numbered,
        Face::Task,
        Face::Quotation,
    ];

    pub fn key(self) -> char {
        match self {
            Face::Bold => '*',
            Face::Italic => '_',
            Face::Strike => '~',
            Face::Highlight => '=',
            Face::Code => '`',
            Face::Link => '[',
            Face::Heading => '#',
            Face::Bulleted => '+',
            Face::Numbered => '.',
            Face::Task => '-',
            Face::Quotation => '>',
        }
    }

    /// Whether it is of the lines, and not of the words in them.
    pub fn is_of_lines(self) -> bool {
        matches!(
            self,
            Face::Heading | Face::Bulleted | Face::Numbered | Face::Task | Face::Quotation
        )
    }

    /// What is on the bar, as in the app.
    pub fn face(self, state: &State) -> Cow<'static, str> {
        match self {
            Face::Bold => lang::editing::bold_letter().into(),
            Face::Italic => lang::editing::italic_letter().into(),
            Face::Strike => lang::editing::strikethrough_letter().into(),
            Face::Highlight => lang::terminal::h().into(),
            Face::Code => "<>".into(),
            Face::Link => lang::common::link().into(),
            Face::Heading => lang::editing::heading_letter(state.heading().unwrap_or(1)).into(),
            Face::Bulleted => "•".into(),
            Face::Numbered => "1.".into(),
            Face::Task => lang::common::todo().into(),
            Face::Quotation => "“”".into(),
        }
    }

    /// Whether what is selected has it already.
    pub fn is_on(self, state: &State) -> bool {
        match self {
            Face::Link => state.link,
            Face::Heading => state.heading().is_some(),
            Face::Bulleted => state.is(Block::Bulleted),
            Face::Numbered => state.is(Block::Numbered),
            Face::Task => state.todo,
            Face::Quotation => state.is(Block::Quotation),
            _ => self.emphasis().is_some_and(|kind| state.has(kind)),
        }
    }

    fn emphasis(self) -> Option<Emphasis> {
        match self {
            Face::Bold => Some(Emphasis::Bold),
            Face::Italic => Some(Emphasis::Italic),
            Face::Strike => Some(Emphasis::Strike),
            Face::Highlight => Some(Emphasis::Highlight),
            Face::Code => Some(Emphasis::Code),
            _ => None,
        }
    }
}

/// What is typed in the bar's place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    /// The address of a link, which the words may be already.
    Link {
        is_link: bool,
    },
    /// The address of an image, and the path of an image or a file.
    Image,
    File,
}

/// A line that is typed in the bar's place.
pub struct Asking {
    pub input: Input,
    pub what: Asked,
    /// The words that are the link or are to be it, or that an image takes the place of.
    pub at: Range<usize>,
    /// What was asked for is on its way.
    pub waiting: bool,
    /// What was there when it was asked for.
    was: String,
}

/// Something in the list: what a slash puts in, or what finishes what is being typed.
#[derive(Clone, Debug, PartialEq)]
pub enum Choice {
    Put(Insertion),
    Write(Offer),
}

impl Choice {
    pub fn name(&self) -> String {
        match self {
            Choice::Put(insertion) => insertion.name(),
            Choice::Write(offer) => offer.label.clone(),
        }
    }

    /// What is said of it at the right. `when` is for a day or a time.
    pub fn hint(&self, when: Option<LocalTime>) -> String {
        match self {
            Choice::Put(insertion) => insertion.hint(when),
            Choice::Write(offer) => offer.detail.clone().unwrap_or_default(),
        }
    }
}

/// The list by the text, while it is open.
pub struct Offered {
    /// What is typed so far, which what is chosen takes the place of.
    typing: Typing,
    pub all: Vec<Choice>,
    pub at: usize,
    pub top: usize,
}

/// A part of what was drawn over the text, for the mouse.
#[derive(Clone, Copy, Debug)]
pub enum Part {
    Format(Face),
    Offer(usize),
    /// A square of the grid that a table's size is chosen on.
    Size(Size),
    /// The rest of it, where a click does nothing.
    Rest,
}

#[derive(Default)]
pub struct Over {
    pub offered: Option<Offered>,
    pub asking: Option<Asking>,
    /// The size of a table, while that is chosen.
    pub sizing: Option<Sizing>,
    /// What was selected when `esc` put the bar away. It comes back for another selection.
    away: Option<Range<usize>>,
    /// Where what was typed begins that `esc` left as it was written.
    pub(super) left: Option<usize>,
    /// The slash whose place a link to a note is to have, while the note is chosen.
    linking: Option<Typing>,
    drawn: Vec<(Rect, Part)>,
}

impl Editor {
    /// Whether the bar is up, as it was last drawn.
    pub fn is_formatting(&self) -> bool {
        self.over
            .drawn
            .iter()
            .any(|(_, part)| matches!(part, Part::Format(_)))
    }

    // ----- The keyboard and the mouse --------------------------------------------------------

    /// A key while something is up. One that is not for it goes on to the text.
    pub(super) fn over_key(&mut self, key: KeyEvent, now: Instant) -> ControlFlow<Option<Wish>> {
        if self.over.sizing.is_some() {
            return self.size_key(key, now);
        }
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        let plain = !control && !key.modifiers.contains(KeyModifiers::ALT);
        if let Some(asking) = &mut self.over.asking {
            match key.code {
                KeyCode::Esc => self.over.asking = None,
                KeyCode::Char('c') if control => self.over.asking = None,
                _ if asking.waiting => {}
                KeyCode::Enter => return ControlFlow::Break(self.take_address(now)),
                _ => {
                    asking.input.key(key);
                }
            }
            return ControlFlow::Break(None);
        }
        if let Some(offered) = &self.over.offered {
            match key.code {
                KeyCode::Down if plain => self.move_offer(1),
                KeyCode::Up if plain => self.move_offer(-1),
                KeyCode::Char('n') if control => self.move_offer(1),
                KeyCode::Char('p') if control => self.move_offer(-1),
                KeyCode::Enter | KeyCode::Tab if plain => {
                    return ControlFlow::Break(self.take_offer(offered.at, now));
                }
                KeyCode::Esc => {
                    self.over.left = Some(offered.typing.range.start);
                    self.over.offered = None;
                }
                _ => return ControlFlow::Continue(()),
            }
            return ControlFlow::Break(None);
        }
        let format = match key.code {
            KeyCode::Esc => None,
            KeyCode::Char(typed) if plain => {
                let of_key = Face::ALL.into_iter().find(|format| format.key() == typed);
                if of_key.is_none() {
                    return ControlFlow::Continue(());
                }
                of_key
            }
            _ => return ControlFlow::Continue(()),
        };
        let Some(selection) = self.formattable() else {
            return ControlFlow::Continue(());
        };
        match format {
            Some(format) => self.format_as(format, selection, now),
            None => self.over.away = Some(selection),
        }
        ControlFlow::Break(None)
    }

    /// A press of the mouse. `Continue` if it was not on anything that is up.
    pub fn press(&mut self, at: Position, now: Instant) -> ControlFlow<Option<Wish>> {
        let on = self
            .over
            .drawn
            .iter()
            .rev()
            .find(|(area, _)| area.contains(at));
        match on.map(|(_, part)| *part) {
            // What is being typed would be lost.
            _ if self.over.asking.is_some() => {}
            None => {
                self.over.sizing = None;
                return ControlFlow::Continue(());
            }
            Some(Part::Rest) => {}
            Some(Part::Size(size)) => self.take_size(size, now),
            Some(Part::Offer(nth)) => return ControlFlow::Break(self.take_offer(nth, now)),
            Some(Part::Format(format)) => {
                if let Some(selection) = self.formattable() {
                    self.format_as(format, selection, now);
                }
            }
        }
        ControlFlow::Break(None)
    }

    /// A turn of the wheel over the list. `false` if it was not over it.
    pub fn turn_offers(&mut self, at: Position, by: isize) -> bool {
        let over = self.over.offered.is_some()
            && self.over.drawn.iter().any(|(area, _)| area.contains(at));
        if over {
            self.move_offer(by.signum());
        }
        over
    }

    /// Nothing is drawn over the text until it says so again.
    pub fn draw_anew(&mut self) {
        self.over.drawn.clear();
    }

    pub fn drew(&mut self, area: Rect, part: Part) {
        self.over.drawn.push((area, part));
    }

    // ----- The bar ---------------------------------------------------------------------------

    /// What is selected, in bytes of the text, if the bar is up for it: there are words in it,
    /// and `esc` has not put the bar away.
    pub fn formattable(&mut self) -> Option<Range<usize>> {
        let (from, to) = self
            .area
            .selection_range()
            .filter(|(from, to)| from != to)?;
        self.read_marks();
        let selection = self.byte_of(from)..self.byte_of(to);
        let up = self.over.away.as_ref() != Some(&selection)
            && formatting::has_words(&self.text, &selection, &self.scan.literal_lines());
        up.then_some(selection)
    }

    /// What the selection has already.
    pub fn formats(&self, selection: &Range<usize>) -> State {
        formatting::state(&self.text, selection, &self.scan.literal_lines())
    }

    /// Has the bar stay away from what is selected now, as when it is a cell of a table that
    /// a key went to.
    pub(super) fn without_bar(&mut self) {
        let selected = self.area.selection_range();
        self.over.away = selected.map(|(from, to)| self.byte_of(from)..self.byte_of(to));
    }

    fn format_as(&mut self, format: Face, selection: Range<usize>, now: Instant) {
        let state = self.formats(&selection);
        if format.is_of_lines() && !state.lines {
            return;
        }
        let (text, literal) = (&self.text, self.scan.literal_lines());
        let block = |block| formatting::toggle_block(text, selection.clone(), block, &literal);
        let change = match format {
            Face::Link => {
                if self.ask_for_address(&selection) {
                    return;
                }
                formatting::link(&self.text, selection, &literal)
            }
            // The next level, and after the last of them a paragraph.
            Face::Heading => block(Block::Heading(match state.heading() {
                None => 1,
                Some(level @ (1 | 2)) => level + 1,
                Some(level) => level,
            })),
            Face::Bulleted => block(Block::Bulleted),
            Face::Numbered => block(Block::Numbered),
            Face::Quotation => block(Block::Quotation),
            Face::Task => repeat::toggle_task(text, selection, &literal, self.clock.today()),
            _ => format
                .emphasis()
                .and_then(|kind| formatting::toggle_emphasis(text, selection, kind, &literal)),
        };
        if let Some(change) = change {
            self.make(&change, now);
        }
    }

    // ----- What is typed in its place --------------------------------------------------------

    /// Puts a line for the address in the bar's place, for the link that the selection is in
    /// or for the words that are to be one. `false` if there is nothing to ask about.
    pub(super) fn ask_for_address(&mut self, selection: &Range<usize>) -> bool {
        let literal = self.scan.literal_lines();
        let link = formatting::link_at(&self.text, selection, &literal);
        if link.is_none() && !formatting::can_link(&self.text, selection, &literal) {
            return false;
        }
        let is_link = link.is_some();
        self.ask(Asked::Link { is_link }, selection.clone());
        if let (Some(link), Some(asking)) = (link, &mut self.over.asking) {
            asking.input.insert(&link.address);
        }
        true
    }

    /// Asks for something that is to have the place of what is at `at`.
    pub(super) fn ask(&mut self, what: Asked, at: Range<usize>) {
        self.read_marks();
        self.over.offered = None;
        self.over.asking = Some(Asking {
            input: Input::default(),
            what,
            was: self.text.get(at.clone()).unwrap_or_default().to_owned(),
            at,
            waiting: false,
        });
    }

    /// Takes what was typed. The address of a link is written: with none, the words are no
    /// link any more. An image or a file is asked for, and the line stays until it is there.
    fn take_address(&mut self, now: Instant) -> Option<Wish> {
        let asking = self.over.asking.as_mut()?;
        let typed = asking.input.text();
        if asking.what != (Asked::Link { is_link: true }) && typed.trim().is_empty() {
            self.over.asking = None;
            return None;
        }
        match asking.what {
            Asked::Image => return Some(Wish::Add(Adding::Address(typed))),
            Asked::File => return Some(Wish::Add(Adding::File(typed))),
            Asked::Link { .. } => {}
        }
        let asking = self.over.asking.take()?;
        self.read_marks();
        let literal = self.scan.literal_lines();
        let is_beside = |name: &str| self.beside.iter().any(|note| note == name);
        let change = formatting::set_link(&self.text, asking.at, &typed, &literal, is_beside);
        if let Some(change) = change {
            self.make(&change, now);
        }
        None
    }

    /// Says whether what was asked for is on its way, or can be asked for again.
    pub fn wait_for_it(&mut self, waiting: bool) {
        if let Some(asking) = &mut self.over.asking {
            asking.waiting = waiting;
        }
    }

    /// Puts an image that is in the notes folder now where it was asked for, or where the
    /// caret is if that is not as it was.
    pub fn put_image(&mut self, markdown: &str, now: Instant) {
        self.read_marks();
        let asked = self.over.asking.take_if(|asking| asking.waiting);
        let place =
            asked.filter(|asking| self.text.get(asking.at.clone()) == Some(asking.was.as_str()));
        let caret = self.caret_at();
        let range = place.map_or(caret..caret, |asking| asking.at);
        let end = range.start + markdown.len();
        let change = Change {
            range,
            with: markdown.to_owned(),
            select: end..end,
        };
        self.make(&change, now);
    }

    /// Puts what was pasted in the line, if one is being typed.
    pub(super) fn paste_address(&mut self, text: &str) -> bool {
        let Some(asking) = &mut self.over.asking else {
            return false;
        };
        if !asking.waiting {
            asking.input.insert(text.trim());
        }
        true
    }

    // ----- The list by the text --------------------------------------------------------------

    fn is_in_code(&mut self, row: usize) -> bool {
        self.read_marks();
        let literal = self.scan.literal_lines();
        literal.iter().any(|lines| lines.contains(&row))
    }

    /// The slash being typed at the caret, if there is one and it is not in code.
    fn slash_here(&mut self) -> Option<Typing> {
        let (row, column) = self.area.cursor();
        let line = &self.area.lines()[row];
        // Most lines do not begin with one, and are not looked at any further.
        if !line.trim_start().starts_with('/') {
            return None;
        }
        let (before, after) = line.split_at(byte_at(line, column));
        let typing = slash::typing(before, after, self.byte_of((row, 0)))?;
        (!self.is_in_code(row)).then_some(typing)
    }

    /// What finishes what is being typed at the caret, if anything does.
    fn typed_here(&mut self) -> Option<(Typing, Vec<Choice>)> {
        self.read_marks();
        let (row, column) = self.area.cursor();
        let line = &self.area.lines()[row];
        let (before, after) = line.split_at(byte_at(line, column));
        let typed = Typed {
            before,
            after,
            note: &self.text,
            ending: "\n",
        };
        let offered = complete::offer(
            &self.index,
            &self.rel,
            typed,
            self.clock.today(),
            &self.columns,
        )?;
        let start = self.byte_of((row, 0));
        let typing = Typing {
            range: start + offered.at..start + before.len(),
            typed: before[offered.at..].to_owned(),
        };
        let all = offered.all.into_iter().map(Choice::Write).collect();
        (!self.is_in_code(row)).then_some((typing, all))
    }

    /// Something was typed, or taken out: the list opens at a slash and at what can be
    /// finished, follows what is typed after it, and closes when nothing answers to that.
    /// What can be finished is offered while it is typed (`grew`), and not when what was after
    /// it goes.
    pub(super) fn offer(&mut self, grew: bool) {
        let mut selected = self.area.selection_range();
        let is_open = self.over.offered.is_some();
        let here = if selected.take_if(|(from, to)| from != to).is_some() {
            None
        } else if let Some(typing) = self.slash_here() {
            let all = slash::offer(&typing.typed);
            Some((typing, all.into_iter().map(Choice::Put).collect()))
        } else if grew || is_open {
            self.typed_here()
        } else {
            None
        };
        if here.as_ref().map(|(typing, _)| typing.range.start) != self.over.left {
            self.over.left = None;
        }
        self.over.offered = here
            .filter(|_| self.over.left.is_none())
            .map(|(typing, all): (Typing, Vec<Choice>)| Offered {
                typing,
                all,
                at: 0,
                top: 0,
            })
            .filter(|offered| !offered.all.is_empty());
    }

    /// The caret moved: the list closes unless it is still for what is at the caret.
    pub(super) fn moved(&mut self) {
        let Some(offered) = &self.over.offered else {
            return;
        };
        let typing = offered.typing.clone();
        let is_slash = matches!(offered.all.first(), Some(Choice::Put(_)));
        let still = if self.area.is_selecting() {
            false
        } else if is_slash {
            self.slash_here().as_ref() == Some(&typing)
        } else {
            self.caret_at() == typing.range.end
        };
        if !still {
            self.over.offered = None;
        }
    }

    fn move_offer(&mut self, by: isize) {
        if let Some(offered) = &mut self.over.offered {
            let count = offered.all.len();
            offered.at = if by < 0 {
                (offered.at + count - 1) % count
            } else {
                (offered.at + 1) % count
            };
        }
    }

    /// Puts in what was chosen, in the place of what was typed.
    fn take_offer(&mut self, nth: usize, now: Instant) -> Option<Wish> {
        let Offered { typing, all, .. } = self.over.offered.take()?;
        let insertion = match all.into_iter().nth(nth)? {
            Choice::Put(insertion) => insertion,
            Choice::Write(Offer { with, .. }) => {
                let end = typing.range.start + with.len();
                let change = Change {
                    range: typing.range,
                    with,
                    select: end..end,
                };
                self.read_marks();
                self.make(&change, now);
                return None;
            }
        };
        match insertion {
            Insertion::File | Insertion::ImageAddress => {
                self.over.left = Some(typing.range.start);
                let what = if insertion == Insertion::File {
                    Asked::File
                } else {
                    Asked::Image
                };
                self.ask(what, typing.range);
                return None;
            }
            Insertion::Table => {
                self.over.sizing = Some(Sizing::after(typing));
                return None;
            }
            Insertion::NoteLink => {
                self.over.left = Some(typing.range.start);
                self.over.linking = Some(typing);
                return Some(Wish::ChooseNote);
            }
            _ => {}
        }
        self.read_marks();
        let literal = self.scan.literal_lines();
        let change = slash::insert(&self.text, &typing, insertion, &literal, self.when())?;
        self.make(&change, now);
        None
    }

    /// Puts a link to a note where the slash is that asked for it. It shows `name`, another
    /// name of the note, if that was looked for.
    pub fn put_link(&mut self, target: &str, name: Option<&str>, now: Instant) {
        self.read_marks();
        let slash = self.over.linking.take().map(|typing| typing.range);
        let slash = slash.filter(|range| {
            self.text
                .get(range.clone())
                .is_some_and(|typed| typed.starts_with('/'))
        });
        let range = slash.unwrap_or_else(|| {
            let caret = self.caret_at();
            caret..caret
        });
        let line = self.text[..range.start].rfind('\n').map_or(0, |at| at + 1);
        let in_table = links::in_table(&self.text[line..range.start]);
        let inner = name.map_or_else(
            || target.to_owned(),
            |name| links::showing(target, name, in_table),
        );
        let with = format!("[[{inner}]]");
        let end = range.start + with.len();
        let change = Change {
            range,
            with,
            select: end..end,
        };
        self.make(&change, now);
    }

    // ----- Changes and places ----------------------------------------------------------------

    /// Makes a change that `core` has worked out from the text as it is. What is new goes in
    /// first and then what it takes the place of is taken out, so that the text between the
    /// two is like no other, and undoing one undoes the other.
    pub fn make(&mut self, change: &Change, now: Instant) {
        let old = self.text.get(change.range.clone()).unwrap_or_default();
        if old == change.with {
            // Going to another cell of a table writes nothing, and is nothing to undo.
            return self.select(change.select.clone());
        }
        let old = old.chars().count();
        let (start, end) = (
            self.place_of(change.range.start),
            self.place_of(change.range.end),
        );
        self.area.cancel_selection();
        self.go(end.0, end.1);
        if !change.with.is_empty() {
            self.area.insert_str(&change.with);
        }
        if old > 0 {
            if !change.with.is_empty() {
                self.between.push(self.number());
            }
            self.go(start.0, start.1);
            self.area.delete_str(old);
        }
        self.touched(now);
        self.select(change.select.clone());
    }

    /// Selects what is at `range`, or puts the caret there if it is empty.
    pub fn select(&mut self, range: Range<usize>) {
        let (from, to) = (self.place_of(range.start), self.place_of(range.end));
        self.area.cancel_selection();
        self.go(from.0, from.1);
        if from != to {
            self.area.start_selection();
            self.area
                .move_cursor(CursorMove::Jump(cut(to.0), cut(to.1)));
        }
        self.moved();
    }

    /// Where a row and a column are in the text, in bytes.
    pub(super) fn byte_of(&self, (row, column): (usize, usize)) -> usize {
        let lines = self.area.lines();
        let before: usize = lines[..row].iter().map(|line| line.len() + 1).sum();
        before + byte_at(&lines[row], column)
    }

    /// The row and the column of a byte of the text.
    fn place_of(&self, byte: usize) -> (usize, usize) {
        let mut left = byte;
        let lines = self.area.lines();
        for (row, line) in lines.iter().enumerate() {
            if left <= line.len() {
                let before = line.get(..left).unwrap_or(line);
                return (row, before.chars().count());
            }
            left -= line.len() + 1;
        }
        let last = lines.len().saturating_sub(1);
        (last, lines.last().map_or(0, |line| line.chars().count()))
    }

    /// Where the slash or the selection that something is up for begins on the page, once the
    /// text has been drawn in it. A selection that begins above the page has the page's top.
    pub fn over_at(&self, page: Rect, byte: usize) -> Option<Position> {
        let place = self.place_of(byte);
        let mut line: Option<(u16, (usize, usize))> = None;
        for y in page.y..page.bottom() {
            let Some(from) = self.area.cursor_at_position(Position::new(page.x, y)) else {
                break;
            };
            // Past the end of the text it is the end of the text again.
            if from > place || line.is_some_and(|(_, before)| before == from) {
                break;
            }
            line = Some((y, from));
        }
        let Some((y, from)) = line else {
            return Some(Position::new(page.x, page.y));
        };
        if from.0 != place.0 {
            return None;
        }
        let text = &self.area.lines()[place.0];
        let before = &text[byte_at(text, from.1)..byte_at(text, place.1)];
        let x = page.x + cut(before.width());
        Some(Position::new(x.min(page.right().saturating_sub(1)), y))
    }

    /// The cell that the caret is in, as the text was last drawn.
    pub fn caret_spot(&self) -> Option<Rect> {
        let at = self.over_at(self.page, self.selection().end)?;
        Some(Rect::new(at.x, at.y, 1, 1))
    }

    /// Where what the list is open for begins.
    pub fn offered_at(&self) -> Option<usize> {
        let offered = self.over.offered.as_ref()?;
        Some(offered.typing.range.start)
    }

    /// Whether the caret is on a line with nothing on it, where a slash has a list.
    pub fn is_on_empty_line(&self) -> bool {
        let (row, _) = self.area.cursor();
        self.area.lines()[row].trim().is_empty()
    }
}

fn cut(at: usize) -> u16 {
    u16::try_from(at).unwrap_or(u16::MAX)
}

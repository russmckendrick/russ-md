//! A diagram on a page of its own (the plan, sections 3.26 and 3.30; the design document,
//! section 7.24): its parts in a list, and beside that its drawing, or its text where the
//! terminal draws none. What is done to a part is written in the note through the editor
//! that is open under the page, so undo and saving are the editor's. What can be done, and
//! what it does to the text, is `core`'s ([`sketch`]), as it is for the app.

use std::path::{Path, PathBuf};
use std::time::Instant;

use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::{Position, Rect};
use russmd_core::diagram::{self, DiagramTheme};
use russmd_core::formatting::Change;
use russmd_core::sketch::{self, Arrangement, Edit, Item, Part, Sketch};
use russmd_core::theme::{Accent, ThemeTokens};
use russmd_core::{lang, sketch::Choice as Kind};

use super::commands::{Command, Thing};
use super::form::{About, Above, Field, Form, Holds};
use super::picking::{Choice, For, Offer, Picker};
use super::writing::Opening;
use super::{App, Ask, Column, Input, Spot};
use crate::look::DIAGRAM_FONT;
use crate::render::Goes;
use crate::tui::editor::{self, Editor};

/// How many lines there are for the words on a part, and for what is in a box.
const WORDS: u16 = 3;
const DETAILS: u16 = 8;

/// What is on the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// The parts, and beside them the drawing.
    Parts,
    /// The drawing alone.
    Larger,
    /// The text of the note at the diagram's source, and beside it the drawing.
    Source,
}

/// What can be done with a diagram.
#[derive(Clone, Debug, PartialEq)]
pub enum Drawing {
    /// Opens the page of the diagram that the caret is in, or that is chosen in the note.
    Open,
    Words,
    Details,
    /// A menu of what can be added, of one of the things that a part can be, and of what a
    /// line can go to.
    AddMenu,
    ChoiceMenu(usize),
    JoinMenu,
    Add(&'static str),
    Choose(&'static str),
    Join(String),
    Reverse,
    Move {
        later: bool,
    },
    /// The part, or the whole diagram if none is chosen.
    Remove,
    Larger,
    Source,
    Save,
}

/// A part as the list has it: what is written on it, and for a line the boxes that it goes
/// between.
pub struct Row {
    pub words: String,
    pub ends: Option<(String, String)>,
}

pub struct Board {
    /// The note it is in, and where its block begins in the text that is written in: none for
    /// one that can only be looked at.
    rel: PathBuf,
    at: Option<usize>,
    /// The note was being read, and is again afterwards.
    from_reading: bool,
    /// It is being left, once what was done has been saved.
    leaving: bool,
    pub source: String,
    sketch: Option<Sketch>,
    parts: Vec<Item>,
    pub part: Option<Part>,
    /// Why it cannot be drawn.
    pub problem: Option<String>,
    places: Option<Arrangement>,
    pub view: View,
    /// The first of the parts in view, and whether they were scrolled away from the keys.
    pub top: usize,
    pub loose: bool,
    held: Option<Held>,
}

/// Where the pointer went down on a part.
struct Held {
    at: Position,
    /// The part was chosen already, so that this is to write on it.
    again: bool,
    /// The box that a line is drawn from if the pointer is dragged.
    from: Option<String>,
}

impl Board {
    fn new(rel: PathBuf, at: Option<usize>, source: &str, tokens: &ThemeTokens) -> Board {
        let mut board = Board {
            rel,
            at,
            from_reading: true,
            leaving: false,
            source: String::new(),
            sketch: None,
            parts: Vec::new(),
            part: None,
            problem: None,
            places: None,
            view: View::Parts,
            top: 0,
            loose: false,
            held: None,
        };
        board.read(source.to_owned(), tokens);
        board
    }

    /// Takes in the source as it is now. The part that is chosen stays so if it is there.
    fn read(&mut self, source: String, tokens: &ThemeTokens) {
        self.sketch = Sketch::read(&source);
        let sketch = self.sketch.as_ref();
        self.parts = sketch.map(Sketch::items).unwrap_or_default();
        let drawn = DiagramTheme::new(tokens, DIAGRAM_FONT).and_then(|theme| match sketch {
            Some(sketch) => Arrangement::of(sketch, &source, &theme).map(Some),
            None => diagram::render(&source, &theme).map(|_| None),
        });
        (self.places, self.problem) = match drawn {
            Ok(places) => (places, None),
            Err(problem) => (None, Some(problem)),
        };
        self.source = source;
        let parts = &self.parts;
        self.part
            .take_if(|part| !parts.iter().any(|item| item.part == *part));
    }

    /// The note that it is in.
    pub fn rel(&self) -> &Path {
        &self.rel
    }

    /// Whether anything can be done to it here.
    pub fn is_written_in(&self) -> bool {
        self.at.is_some()
    }

    /// Whether there are parts to choose. A diagram of another kind has none, nor has one
    /// with something in it that is not understood.
    pub fn has_parts(&self) -> bool {
        !self.parts.is_empty()
    }

    /// What kind of diagram it is.
    pub fn kind(&self) -> &'static str {
        let family = self.sketch.as_ref().map(|sketch| sketch.family().name());
        family.unwrap_or(lang::common::diagram())
    }

    /// The diagram itself and then its parts, as the list has them.
    pub fn rows(&self) -> Vec<Row> {
        let flat = |words: &str| words.replace('\n', " ");
        let name = |id: &str| {
            let of = |item: &&Item| item.part.end() == Some(id);
            let named = self.parts.iter().find(of).map(|item| flat(&item.label));
            named
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| id.to_owned())
        };
        let of_part = |item: &Item| Row {
            // One with nothing written on it goes by its name in the source.
            words: if item.label.is_empty() {
                item.part.end().unwrap_or_default().to_owned()
            } else {
                flat(&item.label)
            },
            ends: item.ends.as_ref().map(|(from, to)| (name(from), name(to))),
        };
        let whole = Row {
            words: self.kind().to_owned(),
            ends: None,
        };
        std::iter::once(whole)
            .chain(self.parts.iter().map(of_part))
            .collect()
    }

    /// The row that is chosen.
    pub fn row(&self) -> usize {
        let part = self.part.as_ref();
        let at = part.and_then(|part| self.parts.iter().position(|item| item.part == *part));
        at.map_or(0, |at| at + 1)
    }

    fn choose_row(&mut self, row: usize) {
        let item = row.checked_sub(1).and_then(|at| self.parts.get(at));
        self.part = item.map(|item| item.part.clone());
        self.loose = false;
    }

    fn move_by(&mut self, by: isize) {
        let row = self.row().saturating_add_signed(by).min(self.parts.len());
        self.choose_row(row);
    }

    /// The place in the drawing that a cell of it is.
    fn point(&self, drawing: Rect, at: Position) -> Option<(f32, f32)> {
        let places = self.places.as_ref()?;
        let along = |at: u16, from: u16, cells: u16| {
            (f32::from(at.saturating_sub(from)) + 0.5) / f32::from(cells.max(1))
        };
        Some((
            along(at.x, drawing.x, drawing.width) * places.width,
            along(at.y, drawing.y, drawing.height) * places.height,
        ))
    }

    /// The words on a part, or the lines in it.
    fn words(&self, part: &Part, details: bool) -> Option<String> {
        let sketch = self.sketch.as_ref()?;
        if details {
            return sketch.details(part);
        }
        let item = sketch.item(part)?;
        (!item.label.is_empty() || item.ends.is_some()).then_some(item.label)
    }

    /// The other boxes that a line can go to, each with its name in the source.
    fn others(&self) -> Vec<(String, String)> {
        let from = self.part.as_ref().and_then(Part::end);
        let rows = self.rows().into_iter().skip(1);
        let named = self.parts.iter().zip(rows);
        named
            .filter_map(|(item, row)| Some((item.part.end()?.to_owned(), row.words)))
            .filter(|(id, _)| Some(id.as_str()) != from)
            .collect()
    }
}

/// Where the text of the diagram is whose block begins at `at` in a note.
fn body_at(text: &str, at: usize) -> Option<std::ops::Range<usize>> {
    let block = sketch::block_at(text, at)?;
    let body = sketch::body(text.get(block.clone())?)?;
    Some(block.start + body.start..block.start + body.end)
}

/// Whether a block begins at the margin. One that is in a list or a quotation does not, and a
/// line added to it without what is before the others would not be in it.
fn is_at_margin(text: &str, start: usize) -> bool {
    text.get(..start)
        .is_some_and(|before| before.is_empty() || before.ends_with('\n'))
}

/// Where the block begins that is on a line of the text, or on the one before: the drawing of
/// a diagram is at its fence, and the first line of its text is under that.
fn block_on(text: &str, line: usize) -> Option<usize> {
    let begins = |line: usize| {
        let before = text.split_inclusive('\n').take(line);
        before.map(str::len).sum::<usize>()
    };
    [Some(line), line.checked_sub(1)]
        .into_iter()
        .flatten()
        .find_map(|line| Some(sketch::block_at(text, begins(line))?.start))
        .filter(|start| is_at_margin(text, *start))
}

impl App {
    /// The colours that diagrams are drawn in.
    fn diagram_tokens(&self) -> ThemeTokens {
        let tokens = self.look.tokens.clone();
        tokens.unwrap_or_else(|| ThemeTokens::pro_light(Accent::default()))
    }

    // ----- Opening it, and leaving it --------------------------------------------------------

    /// Shows a diagram of the note that is read on its page. The note is opened to be written
    /// in under it, if it can be.
    pub(super) fn open_diagram(&mut self, source: &str) -> Option<Ask> {
        let rel = self.shown.as_ref()?.rel.clone();
        let line = self.line_of_diagram(source);
        if self.has(&rel)
            && let Some(line) = line
        {
            self.opening = Some(Opening::of_diagram(rel.clone(), line, source));
            return Some(Ask::Write(rel));
        }
        self.look_at_diagram(rel, source);
        None
    }

    /// Shows a diagram that cannot be changed: of a saved page, of what is in the Trash, or
    /// of another note that this one shows.
    pub(super) fn look_at_diagram(&mut self, rel: PathBuf, source: &str) {
        let source = source.trim_end_matches(['\n', '\r']);
        let board = Board::new(rel, None, source, &self.diagram_tokens());
        self.show_board(board);
    }

    fn show_board(&mut self, board: Board) {
        if let Some(pictures) = &mut self.pictures {
            pictures.another_board();
        }
        self.column = Column::Note;
        self.board = Some(board);
    }

    /// The line that a diagram in the note that is read begins on.
    fn line_of_diagram(&self, source: &str) -> Option<usize> {
        let shown = self.shown.as_ref()?;
        let goes = Goes::Diagram(source.to_owned());
        let at = self.place_of_mark(shown.chosen, &goes)?;
        Some(editor::line_of(self.text_of(&shown.rel)?, at))
    }

    /// The note has been opened to be written in: puts the diagram on that line over it.
    /// `false` if there is none.
    pub(super) fn put_diagram_over(&mut self, line: usize) -> bool {
        let tokens = self.diagram_tokens();
        let Some(editor) = &mut self.editor else {
            return false;
        };
        let rel = editor.rel.clone();
        let text = editor.text();
        let Some((at, body)) = block_on(text, line).and_then(|at| Some((at, body_at(text, at)?)))
        else {
            return false;
        };
        let source = sketch::plain(&text[body]);
        self.show_board(Board::new(rel, Some(at), &source, &tokens));
        true
    }

    /// The same for the diagram that the caret is in.
    fn open_diagram_here(&mut self) -> Option<Ask> {
        let Some(editor) = &mut self.editor else {
            let goes = self.chosen_mark().map(|mark| mark.goes.clone())?;
            return match goes {
                Goes::Diagram(source) => self.open_diagram(&source),
                _ => None,
            };
        };
        let block = editor.diagram_here()?;
        let line = editor::line_of(editor.text(), block.start);
        if self.put_diagram_over(line)
            && let Some(board) = &mut self.board
        {
            board.from_reading = false;
        }
        None
    }

    /// Goes back to where it was opened from.
    fn leave_board(&mut self) {
        let Some(board) = &mut self.board else {
            return;
        };
        if board.is_written_in() && board.from_reading {
            board.leaving = true;
            board.view = View::Parts;
            self.close_what_is_written();
        } else {
            self.board = None;
        }
    }

    /// Keeps the page about the text as it is now, which undo or something else may have
    /// changed. It is put away when its diagram has gone, or the caret has left its source.
    pub fn follow_board(&mut self) {
        let Some(board) = &self.board else {
            return;
        };
        let Some(at) = board.at else {
            let shown = self.shown.as_ref().map(|shown| &shown.rel);
            if shown != Some(&board.rel) {
                self.board = None;
            }
            return;
        };
        let tokens = self.diagram_tokens();
        let clash = self.has_clash();
        let (Some(board), Some(editor)) = (&mut self.board, &mut self.editor) else {
            self.board = None;
            return;
        };
        // The text is there to be seen when it cannot be saved.
        let is_lost = board.leaving && (editor.is_stuck() || clash);
        let caret = editor.selection();
        let is_in_source = board.view == View::Source;
        let text = editor.text();
        let body = sketch::block_at(text, at).filter(|block| {
            !is_in_source || (block.start <= caret.start && caret.end <= block.end)
        });
        let Some(body) = body.and_then(|_| body_at(text, at)).filter(|_| !is_lost) else {
            self.board = None;
            return;
        };
        let written = &text[body];
        if sketch::plain(written) != board.source {
            let source = sketch::plain(written);
            board.read(source, &tokens);
        }
    }

    // ----- Changing it -----------------------------------------------------------------------

    /// Makes a change to the diagram, if what comes of it still draws. Says whether it was.
    fn change_board(&mut self, edit: &Edit) -> bool {
        let tokens = self.diagram_tokens();
        self.follow_board();
        let (Some(board), Some(editor)) = (&mut self.board, &mut self.editor) else {
            return false;
        };
        let theme = DiagramTheme::new(&tokens, DIAGRAM_FONT).ok();
        let made = board.sketch.as_ref().zip(theme);
        let made = made.and_then(|(sketch, theme)| sketch.edited(edit, &theme));
        let text = editor.text();
        let body = board.at.and_then(|at| body_at(text, at));
        let Some((made, body)) = made.zip(body) else {
            return false;
        };
        let (range, with) = sketch::difference(&text[body.clone()], &made.source);
        let range = body.start + range.start..body.start + range.end;
        let caret = range.start + with.len();
        let change = Change {
            range,
            with,
            select: caret..caret,
        };
        editor.make(&change, Instant::now());
        board.read(made.source, &tokens);
        board.part = made.select;
        board.loose = false;
        true
    }

    /// The same, with the reason at the foot if it was not.
    fn change_or_say(&mut self, edit: &Edit) -> bool {
        let done = self.change_board(edit);
        if !done {
            let why = lang::diagrams::mermaid_cannot_draw_that();
            self.say(why.to_owned(), true);
        }
        done
    }

    /// Opens a box for the words on the part that is chosen, or for the lines in it. `false`
    /// if it has none.
    fn write_on_part(&mut self, details: bool) -> bool {
        let Some(board) = self.board.as_ref().filter(|board| board.is_written_in()) else {
            return false;
        };
        let (Some(part), Some(sketch)) = (&board.part, &board.sketch) else {
            return false;
        };
        let Some(had) = board.words(part, details) else {
            return false;
        };
        let mut input = Input::default();
        input.insert(&had);
        if !details {
            input.choose_all();
        }
        let field = Field {
            name: if details {
                sketch.family().details_name()
            } else {
                lang::diagrams::words()
            },
            holds: Holds::Text {
                input,
                hint: "",
                rows: if details { DETAILS } else { WORDS },
                breaks: true,
            },
        };
        self.form = Some(Form {
            title: match board.rows().into_iter().nth(board.row()) {
                Some(Row {
                    ends: Some((from, to)),
                    ..
                }) => format!("{}: {from} → {to}", board.kind()),
                Some(row) => format!("{}: {}", board.kind(), row.words),
                None => board.kind().to_owned(),
            },
            above: Vec::new(),
            fields: vec![field],
            at: 0,
            top: 0,
            about: About::Part {
                part: part.clone(),
                details,
                had,
            },
        });
        true
    }

    /// Writes what is in that box. If Mermaid cannot draw it the box stays, and says so.
    pub(super) fn keep_words(&mut self, mut form: Form) {
        let About::Part { part, details, .. } = &form.about else {
            return;
        };
        let text = form.fields.first().map(Field::said).unwrap_or_default();
        let part = part.clone();
        let edit = if *details {
            Edit::Details { part, text }
        } else {
            Edit::Label { part, text }
        };
        if !self.change_board(&edit) {
            form.above = vec![Above {
                text: lang::diagrams::mermaid_cannot_draw_that().to_owned(),
                warns: true,
            }];
            self.form = Some(form);
        }
    }

    /// Takes the whole diagram out of the note, which is then written in, so that it can be
    /// undone.
    fn remove_diagram(&mut self) {
        let at = self.board.as_ref().and_then(|board| board.at);
        let (Some(at), Some(editor)) = (at, &mut self.editor) else {
            return;
        };
        let text = editor.text();
        let Some(mut range) = sketch::block_at(text, at) else {
            return;
        };
        // One of the blank lines that it was between goes with it.
        let blank = text[..at].is_empty() || text[..at].ends_with("\n\n");
        let after = text[range.end..].len() - text[range.end..].trim_start_matches('\n').len();
        range.end += after.min(if blank { 2 } else { 1 });
        let select = range.start..range.start;
        let change = Change {
            range,
            with: String::new(),
            select,
        };
        editor.make(&change, Instant::now());
        self.board = None;
    }

    /// Goes to its source in the note, at the end of the last line.
    fn edit_source(&mut self) {
        let (Some(board), Some(editor)) = (&mut self.board, &mut self.editor) else {
            return;
        };
        let text = editor.text();
        let Some(body) = board.at.and_then(|at| body_at(text, at)) else {
            return;
        };
        let end = body.start + text[body].trim_end().len();
        editor.select(end..end);
        board.view = View::Source;
        board.part = None;
    }

    /// Back from the source to the parts.
    pub(super) fn leave_source(&mut self) -> bool {
        let board = self.board.as_mut();
        let Some(board) = board.filter(|board| board.view == View::Source) else {
            return false;
        };
        board.view = View::Parts;
        true
    }

    // ----- What can be done ------------------------------------------------------------------

    pub(super) fn in_diagram(&mut self, act: Drawing) -> Option<Ask> {
        if act == Drawing::Open {
            return self.open_diagram_here();
        }
        let board = self.board.as_mut()?;
        let part = board.part.clone();
        match act {
            Drawing::Open => {}
            Drawing::Words => {
                self.write_on_part(false);
            }
            Drawing::Details => {
                self.write_on_part(true);
            }
            Drawing::AddMenu => {
                let all = board.sketch.as_ref()?.additions(part.as_ref());
                let all = all
                    .into_iter()
                    .map(|kind| offer(kind, Drawing::Add(kind.key)));
                let all = all.collect();
                self.offer_in_board(lang::common::add(), all);
            }
            Drawing::ChoiceMenu(nth) => {
                let choices = board.sketch.as_ref()?.choices(part.as_ref());
                let choices = choices.into_iter().nth(nth)?;
                let all = choices.options.iter();
                let all = all.map(|kind| {
                    offer(*kind, Drawing::Choose(kind.key)).ticked(choices.chosen == Some(kind.key))
                });
                let all = all.collect();
                self.offer_in_board(choices.title, all);
            }
            Drawing::JoinMenu => {
                let name = board.join_name();
                let all = board.others().into_iter();
                let all = all.map(|(id, name)| Offer::new(name, "", doing(Drawing::Join(id))));
                let all = all.collect();
                self.offer_in_board(name, all);
            }
            Drawing::Add(key) => {
                let added = self.change_or_say(&Edit::Add { key, beside: part });
                if added && self.board.as_ref()?.part.is_some() {
                    self.write_on_part(false);
                }
            }
            Drawing::Choose(key) => {
                self.change_or_say(&Edit::Choose { part, key });
            }
            Drawing::Join(to) => {
                let from = part.as_ref().and_then(Part::end)?.to_owned();
                self.change_or_say(&Edit::Connect { from, to });
            }
            Drawing::Reverse => {
                self.change_or_say(&Edit::Reverse { part: part? });
            }
            Drawing::Move { later } => {
                self.change_or_say(&Edit::Move { part: part?, later });
            }
            Drawing::Remove => match part {
                _ if !board.is_written_in() => {}
                Some(part) => {
                    self.change_or_say(&Edit::Remove { part });
                }
                None => self.remove_diagram(),
            },
            Drawing::Larger if self.pictures.is_none() => {
                let why = lang::terminal::pictures_are_drawn_in_ghostty_and();
                self.say(why.to_owned(), false);
            }
            Drawing::Larger => {
                board.view = match board.view {
                    View::Larger => View::Parts,
                    View::Parts | View::Source => View::Larger,
                };
            }
            Drawing::Source => self.edit_source(),
            Drawing::Save => {
                let source = board.source.clone();
                self.save_diagram(&source);
            }
        }
        None
    }

    fn offer_in_board(&mut self, title: &str, all: Vec<Offer>) {
        if all.is_empty() {
            return;
        }
        let near = self.menu_near.take().or_else(|| self.board_spot());
        let what = For::Menu { all, on: None };
        let mut picker = Picker::new(title.to_owned(), what, self.today);
        picker.near = near;
        self.picker = Some(picker);
    }

    /// Where the part is that is chosen, for its menu to be beside.
    fn board_spot(&self) -> Option<Rect> {
        self.spot_of(&Spot::Part(self.board.as_ref()?.row()))
    }

    /// The menu of the part that is chosen, or of the whole diagram: the app's, in its order.
    pub(super) fn board_menu(&self) -> Vec<Offer> {
        let Some(board) = &self.board else {
            return Vec::new();
        };
        let item = |name: &str, key, act| Offer::new(name.to_owned(), key, doing(act));
        let part = board.part.as_ref();
        let mut menu = Vec::new();
        if let Some(sketch) = board.sketch.as_ref().filter(|_| board.is_written_in()) {
            if part.is_some_and(|part| board.words(part, false).is_some()) {
                menu.push(item(lang::diagrams::edit_words(), "↩", Drawing::Words));
            }
            if part.is_some_and(|part| sketch.details(part).is_some()) {
                menu.push(item(sketch.family().details_name(), "", Drawing::Details));
            }
            if !sketch.additions(part).is_empty() {
                menu.push(item(lang::common::add(), "▸", Drawing::AddMenu));
            }
            for (nth, choices) in sketch.choices(part).into_iter().enumerate() {
                menu.push(item(choices.title, "▸", Drawing::ChoiceMenu(nth)));
            }
            if let Some(part) = part {
                if sketch.can_join(part) && !board.others().is_empty() {
                    menu.push(item(board.join_name(), "▸", Drawing::JoinMenu));
                }
                if sketch.can_reverse(part) {
                    menu.push(item(lang::diagrams::reverse(), "", Drawing::Reverse));
                }
                if sketch.can_move(part) {
                    let up = Drawing::Move { later: false };
                    menu.push(item(lang::diagrams::move_up(), "", up));
                    let down = Drawing::Move { later: true };
                    menu.push(item(lang::diagrams::move_down(), "", down));
                }
                menu.push(item(lang::common::remove(), "⌫", Drawing::Remove));
            }
            menu.push(Offer::rule());
        }
        let larger = item(lang::diagrams::show_larger(), "z", Drawing::Larger);
        menu.push(larger.usable(self.pictures.is_some()));
        if board.is_written_in() {
            menu.push(item(lang::diagrams::edit_source(), "e", Drawing::Source));
        }
        menu.push(item(lang::diagrams::save_diagram(), "s", Drawing::Save));
        if board.is_written_in() && part.is_none() {
            let name = lang::common::remove_from_the_note();
            menu.extend([Offer::rule(), item(name, "⌫", Drawing::Remove)]);
        }
        menu
    }

    // ----- The keyboard and the mouse --------------------------------------------------------

    /// Whether the page has the keys and the mouse, and not the text of the note or a box
    /// that is over it.
    pub fn board_has_keys(&self) -> bool {
        let board = self.board.as_ref();
        board.is_some_and(|board| board.view != View::Source) && self.picker.is_none() && !self.help
    }

    pub(super) fn board_key(&mut self, key: KeyEvent) -> Option<Ask> {
        let half = isize::try_from(self.note_height / 2).unwrap_or(1).max(1);
        let board = self.board.as_mut()?;
        if board.leaving {
            return None;
        }
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        if control {
            match key.code {
                KeyCode::Char('c') => return Some(Ask::Quit),
                KeyCode::Char('z' | 'y' | 's') => return self.key_for_text(key),
                KeyCode::Char('d') => board.move_by(half),
                KeyCode::Char('u') => board.move_by(-half),
                _ => {}
            }
            return None;
        }
        let act = match key.code {
            KeyCode::Esc => {
                if board.view == View::Larger && board.has_parts() {
                    board.view = View::Parts;
                } else if board.part.take().is_none() {
                    self.leave_board();
                }
                return None;
            }
            KeyCode::Down | KeyCode::Tab | KeyCode::Char('j') => {
                board.move_by(1);
                return None;
            }
            KeyCode::Up | KeyCode::BackTab | KeyCode::Char('k') => {
                board.move_by(-1);
                return None;
            }
            KeyCode::PageDown => {
                board.move_by(half * 2);
                return None;
            }
            KeyCode::PageUp => {
                board.move_by(-half * 2);
                return None;
            }
            KeyCode::Home => {
                board.move_by(isize::MIN);
                return None;
            }
            KeyCode::End => {
                board.move_by(isize::MAX);
                return None;
            }
            // In the drawing they go to the nearest part that way, as in the app.
            KeyCode::Left | KeyCode::Right if self.pictures.is_some() => {
                let across = if key.code == KeyCode::Left { -1. } else { 1. };
                let places = board.places.as_ref()?;
                let next = places.towards(board.part.as_ref()?, across, 0.)?.clone();
                board.part = Some(next);
                board.loose = false;
                return None;
            }
            KeyCode::Enter if board.part.is_some() && board.is_written_in() => {
                // A box with nothing written on it has a menu.
                if !self.write_on_part(false) {
                    self.show_board_menu(None);
                }
                return None;
            }
            KeyCode::Enter | KeyCode::Char('.') => {
                self.show_board_menu(None);
                return None;
            }
            KeyCode::Char(':') => {
                self.offer_board_commands();
                return None;
            }
            KeyCode::Char('?') => return self.run(Command::Help),
            KeyCode::Char('q') => return Some(Ask::Quit),
            KeyCode::Char('p') => return self.run(Command::Pictures),
            KeyCode::Char('m') => return self.run(Command::Mouse),
            KeyCode::Char('a') if board.is_written_in() => Drawing::AddMenu,
            KeyCode::Char('e') if board.is_written_in() => Drawing::Source,
            KeyCode::Char('s') => Drawing::Save,
            KeyCode::Char('z') => Drawing::Larger,
            KeyCode::Backspace | KeyCode::Delete => Drawing::Remove,
            _ => return None,
        };
        self.menu_near = None;
        self.in_diagram(act)
    }

    fn show_board_menu(&mut self, near: Option<Rect>) {
        let near = near.or_else(|| self.board_spot());
        self.show_menu(Thing::Diagram, near);
    }

    /// Everything that can be done here, by its name.
    fn offer_board_commands(&mut self) {
        let mut all = self.board_menu();
        all.retain(|offer| !offer.is_rule());
        let named =
            |name: &str, key, command| Offer::new(name.to_owned(), key, Choice::Do(command));
        all.extend([
            named(lang::common::keyboard_shortcuts(), "?", Command::Help),
            named(lang::common::quit_russ_md(), "q", Command::Quit),
        ]);
        let what = For::Commands { all, on: None };
        let title = lang::commands::commands().to_owned();
        self.picker = Some(Picker::new(title, what, self.today));
    }

    pub(super) fn board_mouse(&mut self, event: &MouseEvent) -> Option<Ask> {
        let at = Position::new(event.column, event.row);
        let spot = self.spot(at).cloned();
        let area =
            self.spots.iter().rev().find_map(|(area, spot)| {
                (*spot == Spot::Drawn && area.contains(at)).then_some(*area)
            });
        let can_change = self.board.as_ref().is_some_and(Board::is_written_in);
        let board = self.board.as_mut().filter(|board| !board.leaving)?;
        let was = board.part.clone();
        let point = area.and_then(|area| board.point(area, at));
        // What is under the pointer in the drawing.
        let under = point.and_then(|(x, y)| board.places.as_ref()?.at(x, y).cloned());
        match event.kind {
            MouseEventKind::Down(button @ (MouseButton::Left | MouseButton::Right)) => {
                board.held = None;
                match spot {
                    Some(Spot::Part(row)) => board.choose_row(row),
                    Some(Spot::Drawn) => {
                        board.part = under;
                        board.loose = false;
                    }
                    Some(Spot::Do(command)) if button == MouseButton::Left => {
                        self.menu_near = Some(Rect::new(at.x, at.y, 1, 1));
                        return self.run(command);
                    }
                    _ => return None,
                }
                if button == MouseButton::Right {
                    self.show_board_menu(Some(Rect::new(at.x, at.y, 1, 1)));
                } else if let Some(part) = board.part.as_ref().filter(|_| can_change) {
                    let sketch = board.sketch.as_ref();
                    let joins =
                        area.is_some() && sketch.is_some_and(|sketch| sketch.can_join(part));
                    board.held = Some(Held {
                        at,
                        again: was.as_ref() == Some(part),
                        from: part.end().filter(|_| joins).map(str::to_owned),
                    });
                }
            }
            MouseEventKind::Up(MouseButton::Left) => {
                let held = board.held.take()?;
                if held.at == at {
                    if held.again {
                        self.write_on_part(false);
                    }
                    return None;
                }
                // A line is drawn from one box to another by dragging, as in the app.
                let (from, (x, y)) = held.from.zip(point)?;
                let family = board.sketch.as_ref()?.family();
                let to = board
                    .places
                    .as_ref()?
                    .box_at(x, y, family)?
                    .end()?
                    .to_owned();
                if from != to {
                    self.change_or_say(&Edit::Connect { from, to });
                }
            }
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
                let up = event.kind == MouseEventKind::ScrollUp;
                let turn = super::mouse::TURN;
                board.top = board
                    .top
                    .saturating_add_signed(if up { -turn } else { turn });
                board.loose = true;
            }
            _ => {}
        }
        None
    }
}

impl Board {
    /// What drawing a line from the part is called. In a mind map it moves the idea.
    fn join_name(&self) -> &'static str {
        let family = self.sketch.as_ref().map(Sketch::family);
        if family == Some(sketch::Family::MindMap) {
            lang::terminal::move_under()
        } else {
            lang::terminal::join_to()
        }
    }
}

fn doing(act: Drawing) -> Choice {
    Choice::Do(Command::Diagram(act))
}

fn offer(kind: Kind, act: Drawing) -> Offer {
    Offer::new(kind.name.to_owned(), "", doing(act))
}

/// What the text of a note says of the diagram that the caret is in.
impl Editor {
    pub fn diagram_here(&mut self) -> Option<std::ops::Range<usize>> {
        let caret = self.selection();
        let text = self.text();
        sketch::block_round(text, caret.start)
            .filter(|block| caret.end <= block.end && is_at_margin(text, block.start))
    }
}

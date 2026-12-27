//! A diagram in the inline style (the plan, section 3.26; the design document, section
//! 6.3).
//!
//! Like a picture it stays drawn, and is selected whole ([`super::pictures`]). In one of
//! the kinds `core::sketch` reads, what is in it can be selected too: a box, a line, a
//! group or a note. The bar over the diagram has what can be done with it, a double
//! click writes on it, and dragging from one box to another joins them. Every change is
//! a change to the Mermaid text in the editor state, so undo and saving are the editor's.
//!
//! Any diagram can also show its source, with the drawing under it as it is typed.

use russmd_core::lang;
use std::ops::Range;

use gpui_kit::{
    Action, AnyElement, App, AppContext, BorderStyle, Bounds, ContentMask, Context, Entity,
    EntityInputHandler, Focusable, Hsla, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, PathBuilder, Pixels, Point, Role, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Window,
    base::text::editor_host::{BlockNode, CaretAffinity},
    component::input::{Backspace, InputEvent, Textarea, TextareaState},
    div, outline, point,
    prelude::FluentBuilder,
    px,
};
use russmd_core::inline;
use russmd_core::sketch::{self, Arrangement, Edit, Family, Part as Piece, Sketch, Spot};

use super::{InlineEditor, Kind, Pin, floating};
use crate::actions::{
    AddToDiagram, ChooseInDiagram, EditDiagramDetails, EditDiagramLabel, EditDiagramSource,
    EnlargeDiagram, MoveDiagramPartDown, MoveDiagramPartUp, RemoveDiagramPart, ReverseDiagramLine,
    SaveDiagram,
};
use crate::assets::Icon;
use crate::menus::{self, Entry};
use crate::reader::{self, DiagramBlock, Diagrams, MathsBlock};
use crate::theme::{MONO, NoteType, Palette};
use crate::tip;
use crate::workspace::icon;

/// The diagram that is selected.
pub(super) struct Board {
    /// Its block in the note, fences and all, and the Mermaid text in it.
    at: Range<usize>,
    body: Range<usize>,
    /// The place its block has in the reader's record.
    place: usize,
    source: SharedString,
    theme: u64,
    /// What it was read as, and where everything in it is. Nothing for a kind that is
    /// only edited as source.
    open: Option<(Sketch, Arrangement)>,
    selected: Option<Piece>,
    /// What is to be selected once the change just made is drawn.
    next: Option<Option<Piece>>,
    hover: Option<Piece>,
    wire: Option<Wire>,
    field: Option<Field>,
    problem: Option<&'static str>,
    /// A part has just been added, and is to be written on once it is drawn.
    naming: bool,
}

/// A line being drawn from one box to another, from when the button goes down on it.
struct Wire {
    from: Piece,
    began: Point<Pixels>,
    to: Point<Pixels>,
    drawn: bool,
}

/// The field over a part whose words are being written.
struct Field {
    piece: Piece,
    /// It has the lines inside the box, and not the words on it.
    details: bool,
    was: SharedString,
    input: Entity<TextareaState>,
    _subscription: Subscription,
}

/// The drawing under a diagram's source, kept while the source does not draw.
pub(super) struct Preview {
    at: usize,
    drawn: reader::Picture,
}

/// What is painted over a drawing: outlines, and the line being drawn.
pub(super) struct Overlay {
    place: usize,
    size: (f32, f32),
    marks: Vec<(Mark, Hsla, f32)>,
    /// The middle of each side of the box a line can be drawn from.
    handles: Option<Spot>,
    wire: Option<(Spot, Point<Pixels>)>,
    colour: Hsla,
    paper: Hsla,
}

enum Mark {
    Box(Spot),
    /// A line, and where its words are, which the mark on it goes round.
    Path(Vec<(f32, f32)>, Option<Spot>),
}

/// How far the pointer goes, with the button down on a box, before a line follows it.
const PULL: f32 = 5.;
/// How big the handle at the middle of a box's side is, across.
const HANDLE: f32 = 7.;
/// The least width of the field over a part.
const FIELD_WIDTH: f32 = 150.;
const DETAILS_WIDTH: f32 = 260.;

/// The diagram a part is, if it is one that draws.
pub(super) fn diagram(node: &BlockNode) -> Option<&DiagramBlock> {
    match node {
        BlockNode::Custom { node, .. } => node.data::<DiagramBlock>(),
        _ => None,
    }
}

/// The formula a part is, whether or not it draws.
pub(super) fn maths(node: &BlockNode) -> Option<&MathsBlock> {
    match node {
        BlockNode::Custom { node, .. } => node.data::<MathsBlock>(),
        _ => None,
    }
}

/// How large a drawing is shown, and where its top left corner is. A wide one is made
/// smaller to fit the column, and sits in the middle of the height it would have had.
fn fitted(drawing: Bounds<Pixels>, size: (f32, f32)) -> (f32, Point<Pixels>) {
    let scale = (f32::from(drawing.size.width) / size.0.max(1.))
        .min(f32::from(drawing.size.height) / size.1.max(1.));
    let centre = drawing.center();
    let corner = point(
        centre.x - px(size.0 * scale / 2.),
        centre.y - px(size.1 * scale / 2.),
    );
    (scale, corner)
}

fn scaled(spot: &Spot, drawing: Bounds<Pixels>, size: (f32, f32)) -> Bounds<Pixels> {
    let (scale, _) = fitted(drawing, size);
    Bounds {
        origin: placed((spot.x, spot.y), drawing, size),
        size: gpui_kit::size(px(spot.width * scale), px(spot.height * scale)),
    }
}

fn placed(at: (f32, f32), drawing: Bounds<Pixels>, size: (f32, f32)) -> Point<Pixels> {
    let (scale, corner) = fitted(drawing, size);
    point(corner.x + px(at.0 * scale), corner.y + px(at.1 * scale))
}

impl Board {
    pub(super) fn is_at(&self, start: usize) -> bool {
        self.at.start == start
    }

    /// No line is being drawn after all: the button was the other one.
    pub(super) fn let_go(&mut self) {
        self.wire = None;
    }

    fn size(&self) -> (f32, f32) {
        self.open
            .as_ref()
            .map_or((1., 1.), |(_, laid)| (laid.width, laid.height))
    }

    fn family(&self) -> Option<Family> {
        self.open.as_ref().map(|(sketch, _)| sketch.family())
    }

    /// The name in the source of a box, which is what a line is drawn between.
    fn end(piece: &Piece) -> Option<&str> {
        match piece {
            Piece::Node(id) | Piece::Group(id) => Some(id),
            _ => None,
        }
    }

    /// What a reader of the screen is told is selected.
    fn described(&self) -> SharedString {
        let Some((sketch, _)) = &self.open else {
            return lang::common::diagram().into();
        };
        let name = sketch.family().name();
        match self.selected.as_ref().and_then(|piece| sketch.item(piece)) {
            None => name.into(),
            Some(item) => match (&item.ends, item.label.replace('\n', " ")) {
                (Some((from, to)), words) if words.is_empty() => {
                    lang::diagrams::line_from_to(from, name, to).into()
                }
                (Some((from, to)), words) => lang::diagrams::from_to(from, name, to, &words).into(),
                (None, words) => format!("{name}: {words}").into(),
            },
        }
    }
}

impl InlineEditor {
    /// Keeps what is known of the diagram that is selected, and drops it with the
    /// selection.
    pub(super) fn keep_board(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let found = self.picture_selected(cx).and_then(|(ix, at)| {
            let parsed = self.parsed.as_ref()?;
            let part = parsed.parts.get(ix)?;
            // The text has moved on from the drawing, which will follow.
            if part.pending {
                return Some(None);
            }
            let block = diagram(&part.node)?;
            let written = parsed.text.get(at.clone())?;
            let body = sketch::body(written)?;
            // Indented source is given to the reader without its indent, and is not
            // written back to.
            let same = sketch::plain(&written[body.clone()]) == block.source.as_ref();
            Some(Some((
                at.clone(),
                at.start + body.start..at.start + body.end,
                block.at,
                block.source.clone(),
                same,
            )))
        });
        let (at, body, place, source, same) = match found {
            None => {
                self.board = None;
                return;
            }
            Some(None) => return,
            Some(Some(found)) => found,
        };
        let painter = Diagrams::painter(cx);
        let theme = painter.key();
        if let Some(board) = &mut self.board
            && board.source == source
            && board.theme == theme
            && board.at.start == at.start
        {
            board.at = at;
            board.body = body;
            board.place = place;
            return;
        }
        let open = painter.theme().filter(|_| same).and_then(|theme| {
            let sketch = Sketch::read(&source)?;
            let laid = Arrangement::of(&sketch, &source, theme).ok()?;
            Some((sketch, laid))
        });
        // The same diagram, changed: by an edit here, by undo, or by a sync.
        let (before, naming) = self
            .board
            .take()
            .filter(|board| board.at.start == at.start)
            .map_or((None, false), |board| {
                (board.next.unwrap_or(board.selected), board.naming)
            });
        let selected = before
            .and_then(|piece| open.as_ref()?.0.item(&piece))
            .map(|item| (item.part, !item.label.is_empty()));
        if naming && selected.as_ref().is_some_and(|(_, words)| *words) {
            cx.defer_in(window, |this, window, cx| {
                this.open_field(false, None, window, cx);
            });
        }
        self.board = Some(Board {
            at,
            body,
            place,
            source,
            theme,
            open,
            selected: selected.map(|(piece, _)| piece),
            next: None,
            hover: None,
            wire: None,
            field: None,
            problem: None,
            naming: false,
        });
    }

    /// The place in the selected diagram's drawing that is at `position`.
    fn board_place(&self, position: Point<Pixels>) -> Option<(f32, f32)> {
        let board = self.board.as_ref()?;
        let (scale, corner) = fitted(self.places.place_of(board.place)?, board.size());
        let along = position - corner;
        (scale > 0.).then(|| (f32::from(along.x) / scale, f32::from(along.y) / scale))
    }

    /// The part of the selected diagram that is at `position`.
    fn piece_at(&self, position: Point<Pixels>) -> Option<Piece> {
        let (x, y) = self.board_place(position)?;
        let (_, laid) = self.board.as_ref()?.open.as_ref()?;
        laid.at(x, y).cloned()
    }

    /// The button has gone down on a diagram. Says whether it was on a part of it;
    /// anywhere else on it, the diagram is taken whole, as a picture is.
    pub(super) fn press_board(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.write_field(false, window, cx);
        let Some(content) = self.picture_at(event.position) else {
            return false;
        };
        let is_diagram = self
            .picture_part(content.start)
            .is_some_and(|(_, part)| part.kind == Kind::Diagram);
        if !is_diagram {
            return false;
        }
        if self.picture_selected(cx).map(|(_, at)| at) != Some(content.clone()) {
            self.select_picture(content, cx);
        }
        self.keep_board(window, cx);
        // A handle is half outside the box it is on.
        let handle = self.handle_at(event.position);
        let piece = handle.clone().or_else(|| self.piece_at(event.position));
        let Some(board) = &mut self.board else {
            return false;
        };
        board.problem = None;
        board.selected = piece.clone();
        board.wire = piece
            .clone()
            .filter(|piece| Board::end(piece).is_some())
            .map(|from| Wire {
                from,
                began: event.position,
                to: event.position,
                drawn: false,
            });
        if piece.is_none() {
            return false;
        }
        self.hover = None;
        self.offer = None;
        self.dragging = false;
        self.dismissed_bar = false;
        self.in_view = true;
        if event.click_count == 2 && handle.is_none() {
            if let Some(board) = &mut self.board {
                board.wire = None;
            }
            self.open_field(false, None, window, cx);
        }
        cx.notify();
        true
    }

    fn handle_at(&self, position: Point<Pixels>) -> Option<Piece> {
        let board = self.board.as_ref()?;
        let piece = board
            .selected
            .as_ref()
            .filter(|piece| self.can_join(piece))?;
        let (_, laid) = board.open.as_ref()?;
        let drawing = self.places.place_of(board.place)?;
        let area = scaled(laid.area(piece)?.boxes.first()?, drawing, board.size());
        sides(area)
            .into_iter()
            .any(|side| {
                (side.x - position.x).abs() <= px(HANDLE)
                    && (side.y - position.y).abs() <= px(HANDLE)
            })
            .then(|| piece.clone())
    }

    /// Whether a line can be drawn from a part.
    fn can_join(&self, piece: &Piece) -> bool {
        let family = self.board.as_ref().and_then(Board::family);
        // A mind map's root is under nothing.
        Board::end(piece).is_some_and(|id| family != Some(Family::MindMap) || id != "0")
    }

    /// The pointer has moved, with a button down or not. Says whether that was to do with
    /// a diagram.
    pub(super) fn move_on_board(
        &mut self,
        position: Point<Pixels>,
        pressed: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let hover = self.piece_at(position);
        let joins = self
            .board
            .as_ref()
            .and_then(|board| board.wire.as_ref())
            .is_some_and(|wire| self.can_join(&wire.from));
        let Some(board) = &mut self.board else {
            return false;
        };
        if !pressed {
            board.wire = None;
            if board.hover != hover {
                board.hover = hover;
                cx.notify();
            }
            return false;
        }
        let Some(wire) = &mut board.wire else {
            return false;
        };
        wire.to = position;
        let (across, down) = (position.x - wire.began.x, position.y - wire.began.y);
        wire.drawn |= joins && f32::from(across).hypot(f32::from(down)) > PULL;
        if wire.drawn {
            cx.notify();
        }
        true
    }

    /// The box a line that is let go of at `position` goes to.
    fn wire_end(&self, position: Point<Pixels>) -> Option<Piece> {
        let (x, y) = self.board_place(position)?;
        let board = self.board.as_ref()?;
        let (sketch, laid) = board.open.as_ref()?;
        laid.box_at(x, y, sketch.family())
            .filter(|piece| Some(*piece) != board.wire.as_ref().map(|wire| &wire.from))
            .cloned()
    }

    /// The button has come up: a line that was being drawn is made, if it was let go of
    /// on a box.
    pub(super) fn release_board(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let to = self.wire_end(position);
        let Some(wire) = self.board.as_mut().and_then(|board| board.wire.take()) else {
            return;
        };
        cx.notify();
        if !wire.drawn {
            return;
        }
        if let Some(to) = to
            && let (Some(from), Some(to)) = (Board::end(&wire.from), Board::end(&to))
        {
            let edit = Edit::Connect {
                from: from.to_owned(),
                to: to.to_owned(),
            };
            self.change_board(&edit, window, cx);
        }
    }

    /// The part that is selected, while the note has the keyboard.
    pub(super) fn piece_with_keys(&self, window: &Window, cx: &App) -> Option<Piece> {
        self.picture_with_keys(window, cx)?;
        self.board.as_ref()?.selected.clone()
    }

    /// The arrow keys, with a part selected: to the part that is that way, if one is.
    /// Says whether a part was selected.
    pub(super) fn step_board(
        &mut self,
        across: f32,
        down: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(from) = self.piece_with_keys(window, cx) else {
            return false;
        };
        if let Some(board) = &mut self.board {
            let next = board
                .open
                .as_ref()
                .and_then(|(_, laid)| laid.towards(&from, across, down))
                .cloned();
            if next.is_some() {
                board.selected = next;
                board.problem = None;
            }
        }
        self.dismissed_bar = false;
        cx.notify();
        true
    }

    /// `⇥` and `⇧⇥` in a diagram: through its parts in the order they are written, and
    /// back to the diagram whole after the last. Says whether a diagram was selected.
    pub(super) fn cycle_board(
        &mut self,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.keep_board(window, cx);
        if self.picture_with_keys(window, cx).is_none() {
            return false;
        }
        let Some(board) = &mut self.board else {
            return false;
        };
        if let Some((sketch, laid)) = &board.open {
            let pieces: Vec<Piece> = sketch
                .items()
                .into_iter()
                .map(|item| item.part)
                .filter(|piece| laid.area(piece).is_some())
                .collect();
            let now = board
                .selected
                .as_ref()
                .and_then(|piece| pieces.iter().position(|other| other == piece));
            let next = match (now, forward) {
                (None, true) => Some(0),
                (None, false) => pieces.len().checked_sub(1),
                (Some(ix), true) => Some(ix + 1),
                (Some(ix), false) => ix.checked_sub(1),
            };
            board.selected = next.and_then(|ix| pieces.get(ix).cloned());
            board.problem = None;
        }
        self.dismissed_bar = false;
        cx.notify();
        true
    }

    /// `Esc` with a diagram selected: out of the field, then from the part to the whole.
    /// Says whether there was anything to leave.
    pub(super) fn leave_piece(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(board) = &mut self.board else {
            return false;
        };
        let left = if board.field.take().is_some() {
            self.editor
                .update(cx, |editor, cx| editor.focus(window, cx));
            true
        } else {
            board.wire.take().is_some_and(|wire| wire.drawn) || board.selected.take().is_some()
        };
        if left {
            cx.notify();
        }
        left
    }

    pub(super) fn on_piece(&self) -> bool {
        self.board
            .as_ref()
            .is_some_and(|board| board.selected.is_some())
    }

    pub(super) fn writing_field(&self, window: &Window, cx: &App) -> bool {
        self.board
            .as_ref()
            .and_then(|board| board.field.as_ref())
            .is_some_and(|field| field.input.focus_handle(cx).is_focused(window))
    }

    /// Opens the field over the part that is selected: for the words on it, or with
    /// `details` for the lines in it. `typed` is what has been typed already, in place of
    /// what was there. Says whether there is anything to write on.
    pub(super) fn open_field(
        &mut self,
        details: bool,
        typed: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some((piece, was)) = self.board.as_ref().and_then(|board| {
            let (sketch, _) = board.open.as_ref()?;
            let piece = board.selected.clone()?;
            let was = if details {
                sketch.details(&piece)?
            } else {
                sketch.item(&piece)?.label
            };
            Some((piece, SharedString::from(was)))
        }) else {
            return false;
        };
        let shown = typed.map_or_else(|| was.clone(), |typed| typed.to_owned().into());
        let input = cx.new(|cx| {
            let mut input = TextareaState::new(window, cx)
                .auto_grow(if details { 3 } else { 1 }, if details { 14 } else { 6 })
                .submit_on_enter(!details)
                .default_value(shown.clone());
            let from = if details || typed.is_some() {
                shown.len()
            } else {
                0
            };
            input.set_selected_range(from..shown.len(), cx);
            input.focus(window, cx);
            input
        });
        let subscription = cx.subscribe_in(
            &input,
            window,
            move |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { secondary, shift }
                    if *secondary || !(details || *shift) =>
                {
                    this.write_field(true, window, cx);
                }
                InputEvent::Blur => this.write_field(false, window, cx),
                _ => {}
            },
        );
        if let Some(board) = &mut self.board {
            board.wire = None;
            board.problem = None;
            board.field = Some(Field {
                piece,
                details,
                was,
                input,
                _subscription: subscription,
            });
        }
        cx.notify();
        true
    }

    /// Writes what is in the field into the diagram and closes it. With `back`, the
    /// keyboard goes back to the note.
    fn write_field(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(field) = self.board.as_mut().and_then(|board| board.field.take()) else {
            return;
        };
        let text = field.input.read(cx).value();
        if back || field.input.focus_handle(cx).is_focused(window) {
            self.editor
                .update(cx, |editor, cx| editor.focus(window, cx));
        }
        cx.notify();
        if text.trim() == field.was.trim() {
            return;
        }
        let (part, text) = (field.piece, text.to_string());
        let edit = if field.details {
            Edit::Details { part, text }
        } else {
            Edit::Label { part, text }
        };
        self.change_board(&edit, window, cx);
    }

    /// Makes a change to the diagram that is selected, if what comes of it still draws.
    pub(super) fn change_board(
        &mut self,
        edit: &Edit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let painter = Diagrams::painter(cx);
        let Some(board) = &mut self.board else {
            return;
        };
        let text = self.editor.read(cx).value();
        // The last change, or one from a sync, is not drawn yet: this one is about a
        // diagram that is no longer there.
        let Some(written) = text
            .get(board.body.clone())
            .filter(|written| sketch::plain(written) == board.source.as_ref())
        else {
            return;
        };
        let made = board
            .open
            .as_ref()
            .zip(painter.theme())
            .and_then(|((sketch, _), theme)| sketch.edited(edit, theme));
        let Some(made) = made else {
            board.problem = Some(lang::diagrams::mermaid_cannot_draw_that());
            cx.notify();
            return;
        };
        let mut new = made.source.clone();
        if written.ends_with('\n') {
            new.push('\n');
        }
        if written.contains("\r\n") {
            new = new.replace('\n', "\r\n");
        }
        // Only what is different is replaced, so that undo is of that and no more.
        let same = |pairs: &mut dyn Iterator<Item = (char, char)>| -> usize {
            pairs
                .take_while(|(a, b)| a == b)
                .map(|(a, _)| a.len_utf8())
                .sum()
        };
        let before = same(&mut written.chars().zip(new.chars()));
        let after = same(
            &mut written[before..]
                .chars()
                .rev()
                .zip(new[before..].chars().rev()),
        );
        let start = board.body.start + before;
        let end = board.body.end - after;
        let units = inline::to_utf16(&text, start)..inline::to_utf16(&text, end);
        let with = new[before..new.len() - after].to_owned();
        let grown = new.len() as isize - written.len() as isize;
        let whole = board.at.start..board.at.end.saturating_add_signed(grown);
        board.at = whole.clone();
        board.body.end = board.body.end.saturating_add_signed(grown);
        // Read again when the note is next drawn, with this part selected in it.
        board.next = Some(made.select);
        board.hover = None;
        board.problem = None;
        self.settle();
        self.in_view = true;
        self.dismissed_bar = false;
        self.editor.update(cx, |editor, cx| {
            editor.replace_text_in_range(Some(units), &with, window, cx);
            editor.set_selected_range(whole, cx);
        });
        cx.notify();
    }

    /// Makes a change that is about the part that is selected.
    pub(super) fn change_piece(
        &mut self,
        edit: impl FnOnce(Piece) -> Edit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(piece) = self.board.as_ref().and_then(|board| board.selected.clone()) {
            self.change_board(&edit(piece), window, cx);
        }
    }

    pub(super) fn add_to_board(
        &mut self,
        key: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(board) = &self.board else {
            return;
        };
        let beside = board.selected.clone();
        self.change_board(&Edit::Add { key, beside }, window, cx);
        if let Some(board) = &mut self.board {
            board.naming = matches!(board.next, Some(Some(_)));
        }
    }

    pub(super) fn choose_in_board(
        &mut self,
        key: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(board) = &self.board else {
            return;
        };
        let part = board.selected.clone();
        self.change_board(&Edit::Choose { part, key }, window, cx);
    }

    /// Shows the source of the diagram that is selected, with the drawing under it, until
    /// the caret leaves it.
    pub(super) fn edit_source(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(board) = self.board.take() else {
            return;
        };
        let text = self.editor.read(cx).value();
        // At the end of the last line of the source, and not after the fence.
        let end = text.get(board.body.clone()).map_or(board.at.end, |body| {
            board.body.start + body.trim_end().len()
        });
        self.settle = false;
        self.writing = Some(board.at.start);
        self.editor
            .update(cx, |editor, cx| editor.focus(window, cx));
        self.move_to(end, CaretAffinity::Downstream, false, cx);
        cx.notify();
    }

    /// Back from the source to the diagram, which is then selected. Says whether it was a
    /// diagram's source that was shown.
    pub(super) fn leave_source(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(at) = self.writing else {
            return false;
        };
        let Some(content) = self.parsed.as_ref().and_then(|parsed| {
            let part = parsed.parts.iter().find(|part| part.content.start == at)?;
            (part.kind == Kind::Diagram && !part.pending).then(|| part.content.clone())
        }) else {
            return false;
        };
        self.writing = None;
        self.settle();
        self.in_view = true;
        self.select_picture(content, cx);
        true
    }

    /// What can be done with the diagram that is selected, and with the part of it that
    /// is, for the context menu.
    pub(super) fn board_menu(&self) -> Vec<Entry> {
        let Some(board) = &self.board else {
            return Vec::new();
        };
        let mut entries = Vec::new();
        if let Some((sketch, _)) = &board.open {
            let piece = board.selected.as_ref();
            if let Some(item) = piece.and_then(|piece| sketch.item(piece)) {
                if !item.label.is_empty() || item.ends.is_some() {
                    entries.push(Entry::item(lang::diagrams::edit_words(), EditDiagramLabel));
                }
                if sketch.details(&item.part).is_some() {
                    entries.push(Entry::item(
                        details_name(sketch.family()),
                        EditDiagramDetails,
                    ));
                }
            }
            let additions = additions(sketch, piece);
            if !additions.is_empty() {
                entries.push(Entry::submenu(lang::common::add(), additions));
            }
            for (title, _, options) in choices(sketch, piece) {
                entries.push(Entry::submenu(title, options));
            }
            if let Some(piece) = piece {
                if sketch.can_reverse(piece) {
                    entries.push(Entry::item(lang::diagrams::reverse(), ReverseDiagramLine));
                }
                if sketch.can_move(piece) {
                    entries.push(Entry::item(lang::diagrams::move_up(), MoveDiagramPartUp));
                    entries.push(Entry::item(
                        lang::diagrams::move_down(),
                        MoveDiagramPartDown,
                    ));
                }
                entries.push(Entry::item(lang::common::remove(), RemoveDiagramPart));
            }
            entries.push(Entry::Separator);
        }
        entries.push(Entry::item(
            lang::diagrams::show_larger(),
            EnlargeDiagram {
                source: board.source.clone(),
            },
        ));
        entries.push(Entry::item(
            lang::diagrams::edit_source(),
            EditDiagramSource,
        ));
        entries.push(Entry::item(
            lang::diagrams::save_diagram(),
            SaveDiagram {
                source: board.source.clone(),
            },
        ));
        entries.push(Entry::Separator);
        entries
    }

    /// The bar over the diagram that is selected.
    pub(super) fn board_bar(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let board = self.board.as_ref()?;
        let (hover, pressed) = (palette.hover, palette.pressed);
        let button = move |id: SharedString, name: SharedString| {
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(name)
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .gap(px(4.))
                .min_w(px(26.))
                .h(px(26.))
                .px(px(7.))
                .rounded(px(6.))
                .whitespace_nowrap()
                .hover(move |button| button.bg(hover))
                .active(move |button| button.bg(pressed))
        };
        let act = |action: Box<dyn Action>| {
            cx.listener(move |this: &mut Self, _: &MouseDownEvent, window, cx| {
                this.write_field(true, window, cx);
                let action = action.boxed_clone();
                window.defer(cx, move |window, cx| window.dispatch_action(action, cx));
                cx.stop_propagation();
            })
        };
        // A menu under its button. What is in it is made when it is opened.
        let open = |which: Menu| {
            cx.listener(move |this: &mut Self, event: &MouseDownEvent, window, cx| {
                this.write_field(true, window, cx);
                let entries = this
                    .board
                    .as_ref()
                    .and_then(|board| {
                        let (sketch, _) = board.open.as_ref()?;
                        let piece = board.selected.as_ref();
                        match which {
                            Menu::Add => Some(additions(sketch, piece)),
                            Menu::Choice(ix) => choices(sketch, piece)
                                .into_iter()
                                .nth(ix)
                                .map(|(_, _, options)| options),
                        }
                    })
                    .unwrap_or_default();
                let position = event.position;
                window.defer(cx, move |window, cx| {
                    menus::show(entries, position, window, cx)
                });
                cx.stop_propagation();
            })
        };
        let line = || div().w(px(1.)).h(px(16.)).mx(px(3.)).bg(palette.hairline);
        let chevron = || icon(Icon::ChevronDown, 10., palette.secondary);
        let mut bar = floating("inline-diagram", palette)
            .role(Role::Toolbar)
            .aria_label(board.described())
            .flex()
            .items_center()
            .gap(px(2.))
            .p(px(3.));
        let piece = board.selected.as_ref();
        if let Some((sketch, _)) = &board.open {
            if !additions(sketch, piece).is_empty() {
                bar = bar.child(
                    button("inline-diagram-add".into(), lang::common::add().into())
                        .on_mouse_down(MouseButton::Left, open(Menu::Add))
                        .child(icon(Icon::Plus, 12., palette.secondary))
                        .child(lang::common::add())
                        .child(chevron()),
                );
            }
            for (ix, (title, chosen, _)) in choices(sketch, piece).into_iter().enumerate() {
                let shown = chosen.map_or(title.to_owned(), |chosen| format!("{title}: {chosen}"));
                bar = bar.child(
                    button(format!("inline-diagram-choice-{ix}").into(), title.into())
                        .on_mouse_down(MouseButton::Left, open(Menu::Choice(ix)))
                        .child(shown)
                        .child(chevron()),
                );
            }
            if let Some(item) = piece.and_then(|piece| sketch.item(piece)) {
                if !item.label.is_empty() || item.ends.is_some() {
                    bar = bar.child(
                        button(
                            "inline-diagram-words".into(),
                            lang::diagrams::edit_words_label().into(),
                        )
                        .tooltip(tip::with_key(
                            lang::diagrams::edit_the_words_on_it(),
                            "enter",
                        ))
                        .on_mouse_down(MouseButton::Left, act(Box::new(EditDiagramLabel)))
                        .child(lang::diagrams::words()),
                    );
                }
                if sketch.details(&item.part).is_some() {
                    let name = details_name(sketch.family());
                    bar = bar.child(
                        button("inline-diagram-details".into(), name.into())
                            .on_mouse_down(MouseButton::Left, act(Box::new(EditDiagramDetails)))
                            .child(name),
                    );
                }
                if sketch.can_reverse(&item.part) {
                    bar = bar.child(
                        button(
                            "inline-diagram-reverse".into(),
                            lang::diagrams::reverse().into(),
                        )
                        .on_mouse_down(MouseButton::Left, act(Box::new(ReverseDiagramLine)))
                        .child(lang::diagrams::reverse()),
                    );
                }
                if sketch.can_move(&item.part) {
                    bar = bar
                        .child(
                            button(
                                "inline-diagram-up".into(),
                                lang::diagrams::move_up_label().into(),
                            )
                            .tooltip(tip::plain(lang::diagrams::move_before_the_one_above()))
                            .on_mouse_down(MouseButton::Left, act(Box::new(MoveDiagramPartUp)))
                            .child("↑"),
                        )
                        .child(
                            button(
                                "inline-diagram-down".into(),
                                lang::diagrams::move_down_label().into(),
                            )
                            .tooltip(tip::plain(lang::diagrams::move_after_the_one_below()))
                            .on_mouse_down(MouseButton::Left, act(Box::new(MoveDiagramPartDown)))
                            .child("↓"),
                        );
                }
            }
        }
        if piece.is_none() {
            if board.open.is_some() {
                bar = bar.child(line());
            }
            bar = bar
                .child(
                    button(
                        "inline-diagram-larger".into(),
                        lang::diagrams::show_larger_label().into(),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        act(Box::new(EnlargeDiagram {
                            source: board.source.clone(),
                        })),
                    )
                    .child(lang::diagrams::larger()),
                )
                .child(
                    button(
                        "inline-diagram-source".into(),
                        lang::diagrams::edit_source_label().into(),
                    )
                    .tooltip(tip::plain(lang::diagrams::edit_its_mermaid_source()))
                    .on_mouse_down(MouseButton::Left, act(Box::new(EditDiagramSource)))
                    .child(lang::common::source()),
                )
                .child(
                    button(
                        "inline-diagram-save".into(),
                        lang::common::save_diagram().into(),
                    )
                    .tooltip(tip::plain(lang::diagrams::save_it_as_an_svg_file()))
                    .on_mouse_down(
                        MouseButton::Left,
                        act(Box::new(SaveDiagram {
                            source: board.source.clone(),
                        })),
                    )
                    .child(lang::common::save()),
                );
        }
        let (remove, name): (Box<dyn Action>, _) = if piece.is_some() {
            (
                Box::new(RemoveDiagramPart),
                lang::diagrams::remove_from_the_diagram(),
            )
        } else {
            (Box::new(Backspace), lang::common::remove_from_the_note())
        };
        Some(
            bar.child(
                button("inline-diagram-remove".into(), name.into())
                    .tooltip(tip::with_key(name, "backspace"))
                    .on_mouse_down(MouseButton::Left, act(remove))
                    .child(icon(Icon::Trash, 13., palette.secondary)),
            )
            .when_some(board.problem, |bar, problem| {
                bar.child(line()).child(
                    div()
                        .px(px(6.))
                        .whitespace_nowrap()
                        .text_color(palette.secondary)
                        .child(problem),
                )
            })
            .into_any_element(),
        )
    }

    /// The field over the part whose words are being written, and where it goes.
    pub(super) fn board_field(&self, palette: &Palette) -> Option<(Pin, AnyElement)> {
        let board = self.board.as_ref()?;
        let field = board.field.as_ref()?;
        let (_, laid) = board.open.as_ref()?;
        let spot = laid.area(&field.piece)?.anchor()?;
        let drawing = self.places.place_of(board.place);
        let across = drawing.map_or(px(0.), |drawing| {
            scaled(&spot, drawing, board.size()).size.width
        });
        let least = if field.details {
            DETAILS_WIDTH
        } else {
            FIELD_WIDTH
        };
        let width = (across + px(12.)).max(px(least)).min(px(420.));
        let name = if field.details {
            board.family().map_or(lang::diagrams::lines(), details_name)
        } else {
            lang::diagrams::words()
        };
        Some((
            Pin::Piece {
                place: board.place,
                spot,
                size: board.size(),
                width,
            },
            floating("inline-diagram-field", palette)
                .w(width)
                .child(
                    Textarea::new(&field.input)
                        .aria_label(name)
                        .appearance(false)
                        .bordered(false)
                        .when(field.details, |input| input.font_family(MONO))
                        .text_size(px(13.)),
                )
                .into_any_element(),
        ))
    }

    /// What is painted over the drawing of the diagram that is selected.
    pub(super) fn overlay(&self, palette: &Palette) -> Option<Overlay> {
        let board = self.board.as_ref()?;
        let (_, laid) = board.open.as_ref()?;
        let mut marks = Vec::new();
        let mut mark = |piece: &Piece, colour: Hsla, width: f32| {
            let Some(area) = laid.area(piece) else {
                return;
            };
            for spot in area.boxes.iter().chain(&area.label) {
                marks.push((Mark::Box(*spot), colour, width));
            }
            if area.path.len() > 1 {
                marks.push((Mark::Path(area.path.clone(), area.label), colour, width));
            }
        };
        let wire = board.wire.as_ref().filter(|wire| wire.drawn);
        let over = match wire {
            Some(wire) => self.wire_end(wire.to),
            None => board.hover.clone(),
        };
        if let Some(piece) = over.filter(|piece| Some(piece) != board.selected.as_ref()) {
            mark(&piece, palette.muted, 1.5);
        }
        if let Some(piece) = &board.selected {
            mark(piece, palette.fg, 2.);
        }
        let first = |piece: &Piece| laid.area(piece)?.boxes.first().copied();
        Some(Overlay {
            place: board.place,
            size: board.size(),
            marks,
            handles: board
                .selected
                .as_ref()
                .filter(|piece| self.can_join(piece) && board.field.is_none())
                .and_then(first),
            wire: wire.and_then(|wire| Some((first(&wire.from)?, wire.to))),
            colour: palette.fg,
            paper: palette.bg,
        })
    }

    /// The drawing under a part's source, for a part that is a diagram or a formula showing
    /// it.
    pub(super) fn preview(
        &mut self,
        ix: usize,
        palette: &Palette,
        note_type: &NoteType,
    ) -> Option<AnyElement> {
        let part = self.parsed.as_ref()?.parts.get(ix)?;
        let drawn = match maths(&part.node) {
            Some(block) => block.drawn(palette, note_type),
            None => diagram(&part.node)?.drawn.clone(),
        };
        let at = part.content.start;
        let error = match &drawn {
            Ok(drawn) => {
                self.preview = Some(Preview {
                    at,
                    drawn: drawn.clone(),
                });
                None
            }
            Err(error) => Some(error),
        };
        let drawn = self
            .preview
            .as_ref()
            .filter(|preview| preview.at == at)
            .map(|preview| &preview.drawn);
        Some(reader::diagram_preview(drawn, error, palette, note_type).into_any_element())
    }
}

#[derive(Clone, Copy)]
enum Menu {
    Add,
    Choice(usize),
}

fn details_name(family: Family) -> &'static str {
    if family == Family::Entity {
        lang::diagrams::attributes()
    } else {
        lang::diagrams::members()
    }
}

fn additions(sketch: &Sketch, piece: Option<&Piece>) -> Vec<Entry> {
    sketch
        .additions(piece)
        .into_iter()
        .map(|addition| Entry::item(addition.name, AddToDiagram { key: addition.key }))
        .collect()
}

/// Each thing that can be chosen: its title, the name of what is chosen now, and the menu.
fn choices(
    sketch: &Sketch,
    piece: Option<&Piece>,
) -> Vec<(&'static str, Option<&'static str>, Vec<Entry>)> {
    sketch
        .choices(piece)
        .into_iter()
        .map(|choices| {
            let is_chosen = |key| choices.chosen == Some(key);
            let chosen = choices
                .options
                .iter()
                .find(|option| is_chosen(option.key))
                .map(|option| option.name);
            let options = choices
                .options
                .iter()
                .map(|option| {
                    let action = ChooseInDiagram { key: option.key };
                    Entry::ticked(option.name, is_chosen(option.key), action)
                })
                .collect();
            (choices.title, chosen, options)
        })
        .collect()
}

fn sides(area: Bounds<Pixels>) -> [Point<Pixels>; 4] {
    let centre = area.center();
    [
        point(centre.x, area.top()),
        point(area.right(), centre.y),
        point(centre.x, area.bottom()),
        point(area.left(), centre.y),
    ]
}

/// Where the field over a part goes: its top left corner, with the part's middle behind
/// the middle of its first line.
pub(super) fn field_place(
    places: &reader::NoteFolder,
    place: usize,
    spot: &Spot,
    size: (f32, f32),
    width: Pixels,
) -> Option<Point<Pixels>> {
    let area = scaled(spot, places.place_of(place)?, size);
    let centre = area.center();
    Some(point(centre.x - width / 2., centre.y - px(18.)))
}

impl Overlay {
    pub(super) fn paint(&self, places: &reader::NoteFolder, window: &mut Window) {
        let Some(drawing) = places.place_of(self.place) else {
            return;
        };
        let stroke = |points: &[Point<Pixels>], colour, width, window: &mut Window| {
            let [first, rest @ ..] = points else {
                return;
            };
            let mut path = PathBuilder::stroke(px(width));
            path.move_to(*first);
            for at in rest {
                path.line_to(*at);
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, colour);
            }
        };
        for (mark, colour, width) in &self.marks {
            match mark {
                Mark::Box(spot) => window.paint_quad(
                    outline(
                        scaled(spot, drawing, self.size).dilate(px(3.)),
                        *colour,
                        BorderStyle::Solid,
                    )
                    .corner_radii(px(6.))
                    .border_widths(px(*width)),
                ),
                Mark::Path(points, words) => {
                    let points: Vec<Point<Pixels>> = points
                        .iter()
                        .map(|at| placed(*at, drawing, self.size))
                        .collect();
                    let words =
                        words.map(|words| scaled(&words, drawing, self.size).dilate(px(3.)));
                    for bounds in around(window.content_mask().bounds, words) {
                        window.with_content_mask(Some(ContentMask { bounds }), |window| {
                            stroke(&points, *colour, *width + 0.5, window);
                        });
                    }
                }
            }
        }
        if let Some((from, to)) = &self.wire {
            let from = scaled(from, drawing, self.size).center();
            stroke(&[from, *to], self.colour, 1.5, window);
        } else if let Some(spot) = &self.handles {
            for side in sides(scaled(spot, drawing, self.size).dilate(px(3.))) {
                let half = px(HANDLE / 2.);
                let dot = Bounds::from_corners(
                    point(side.x - half, side.y - half),
                    point(side.x + half, side.y + half),
                );
                window.paint_quad(
                    gpui_kit::fill(dot, self.paper)
                        .corner_radii(half)
                        .border_widths(px(1.5))
                        .border_color(self.colour),
                );
            }
        }
    }
}

/// What is left of `whole` round `hole`: above it, below it and at its sides.
fn around(whole: Bounds<Pixels>, hole: Option<Bounds<Pixels>>) -> Vec<Bounds<Pixels>> {
    let Some(hole) = hole.map(|hole| hole.intersect(&whole)) else {
        return vec![whole];
    };
    let (left, right) = (whole.left(), whole.right());
    vec![
        Bounds::from_corners(whole.origin, point(right, hole.top())),
        Bounds::from_corners(point(left, hole.bottom()), whole.bottom_right()),
        Bounds::from_corners(point(left, hole.top()), hole.bottom_left()),
        Bounds::from_corners(hole.top_right(), point(right, hole.bottom())),
    ]
}

#[cfg(test)]
mod tests {
    use gpui_kit::size;

    use super::*;

    #[test]
    fn a_place_is_the_same_place_however_large_the_drawing_is_shown() {
        // Shown at half its size, in a box that is still as high as it was for a moment.
        let drawing = Bounds {
            origin: point(px(100.), px(50.)),
            size: size(px(200.), px(120.)),
        };
        let (scale, corner) = fitted(drawing, (400., 200.));
        assert_eq!(scale, 0.5);
        assert_eq!(corner, point(px(100.), px(60.)));
        assert_eq!(
            placed((400., 200.), drawing, (400., 200.)),
            point(px(300.), px(160.))
        );
        let spot = Spot {
            x: 40.,
            y: 20.,
            width: 80.,
            height: 60.,
        };
        assert_eq!(
            scaled(&spot, drawing, (400., 200.)),
            Bounds {
                origin: point(px(120.), px(70.)),
                size: size(px(40.), px(30.)),
            }
        );
    }

    #[test]
    fn a_line_is_marked_everywhere_but_on_its_words() {
        let whole = Bounds {
            origin: point(px(0.), px(0.)),
            size: size(px(100.), px(100.)),
        };
        let hole = Bounds {
            origin: point(px(40.), px(40.)),
            size: size(px(20.), px(10.)),
        };
        let left = around(whole, Some(hole));
        let covered = |x, y| left.iter().any(|part| part.contains(&point(px(x), px(y))));
        assert!(covered(5., 5.) && covered(50., 90.) && covered(10., 45.) && covered(90., 45.));
        assert!(!covered(50., 45.));
        assert_eq!(around(whole, None), [whole]);
    }
}

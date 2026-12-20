//! The proof milestone 9 begins with (the plan, section 5.2): one paragraph that can be
//! edited, drawn by GPUI Kit's `editor_host` and not by an editor of the library's.
//!
//! `editor_host` lays a block out and paints it, and says where each piece of its text
//! went. Everything that makes it an editor is here: the text and the selection (a
//! [`Buffer`] from `core`), the caret, the keys, the mouse, and what macOS asks of a text
//! view while an input method composes.
//!
//! It is a window of its own, opened by a key in `driver` builds only, so that the
//! answer could be had before anything in the app depended on it. The shape of
//! [`EntityInputHandler`] for a text view follows GPUI's own example,
//! `examples/input.rs` in `gpui` 0.3.0 (Apache-2.0).

use std::collections::HashMap;
use std::ops::Range;
use std::panic::Location;

use gpui_kit::{
    AnyElement, App, AppContext, Bounds, Context, Element, ElementId, ElementInputHandler, Entity,
    EntityInputHandler, FocusHandle, GlobalElementId, Hsla, InspectorElementId, InteractiveElement,
    IntoElement, KeyBinding, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, Pixels, Point, Render, Styled, TitlebarOptions, UTF16Selection, Window,
    WindowBounds, WindowOptions, actions,
    base::text::editor_host::{
        BlockNode, Caret, CaretAffinity, FlowPosition, InlineNode, LeafGeometry, Paragraph,
        RenderContext, TextMark, collect_leaf_geometry,
    },
    div, fill, point, px, relative, size,
};
use russmd_core::inline::Buffer;

use crate::reader;
use crate::theme::{NoteType, Palette};

/// The one paragraph's name among the leaves `editor_host` reports.
const LEAF: u64 = 1;
const CONTEXT: &str = "InlineProof";
const TITLE: &str = "Inline proof";
const CARET_WIDTH: f32 = 1.5;

/// What the paragraph holds when the window opens: plain words, marks to dim, a
/// character of two UTF-16 units and enough to wrap on to a second row.
const SAMPLE: &str = "A paragraph drawn by the host module, with **marks** that stay in the \
     text, an emoji 🙂 and enough words to wrap on to a second row of the window.";

actions!(
    inline_proof,
    [
        Left,
        Right,
        Up,
        Down,
        SelectLeft,
        SelectRight,
        SelectUp,
        SelectDown,
        WordLeft,
        WordRight,
        SelectWordLeft,
        SelectWordRight,
        RowStart,
        RowEnd,
        SelectRowStart,
        SelectRowEnd,
        SelectAll,
        Backspace,
        Delete,
        /// Print the text, the selection and what is being composed to standard error.
        Report,
    ]
);

pub fn bind(cx: &mut App) {
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("left", Left, context),
        KeyBinding::new("right", Right, context),
        KeyBinding::new("up", Up, context),
        KeyBinding::new("down", Down, context),
        KeyBinding::new("shift-left", SelectLeft, context),
        KeyBinding::new("shift-right", SelectRight, context),
        KeyBinding::new("shift-up", SelectUp, context),
        KeyBinding::new("shift-down", SelectDown, context),
        KeyBinding::new("alt-left", WordLeft, context),
        KeyBinding::new("alt-right", WordRight, context),
        KeyBinding::new("alt-shift-left", SelectWordLeft, context),
        KeyBinding::new("alt-shift-right", SelectWordRight, context),
        KeyBinding::new("cmd-left", RowStart, context),
        KeyBinding::new("cmd-right", RowEnd, context),
        KeyBinding::new("cmd-shift-left", SelectRowStart, context),
        KeyBinding::new("cmd-shift-right", SelectRowEnd, context),
        KeyBinding::new("cmd-a", SelectAll, context),
        KeyBinding::new("backspace", Backspace, context),
        KeyBinding::new("delete", Delete, context),
        KeyBinding::new("ctrl-alt-shift-r", Report, context),
    ]);
}

/// Opens the proof's window.
pub fn open(cx: &mut App) {
    cx.defer(|cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(560.), px(260.)),
                cx,
            ))),
            titlebar: Some(TitlebarOptions {
                title: Some(TITLE.into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let proof = Proof::new(cx);
                proof.focus.focus(window, cx);
                proof
            })
        })
        .detach();
    });
}

pub struct Proof {
    buffer: Buffer,
    focus: FocusHandle,
    /// Where the paragraph's text was laid out in the last frame.
    geometry: Option<LeafGeometry>,
    /// Which row the caret is on where a row wraps and one offset is the end of one row
    /// and the start of the next.
    affinity: CaretAffinity,
    /// The mouse button is down and the selection follows the pointer.
    selecting: bool,
    /// The column the caret keeps to as it goes up and down rows of different lengths.
    column: Option<Pixels>,
}

impl Proof {
    fn new(cx: &mut Context<Self>) -> Self {
        Proof {
            buffer: Buffer::new(SAMPLE),
            focus: cx.focus_handle(),
            geometry: None,
            affinity: CaretAffinity::Downstream,
            selecting: false,
            column: None,
        }
    }

    /// After anything that moved the caret other than up and down.
    fn moved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.column = None;
        self.affinity = CaretAffinity::Downstream;
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn edited(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.column = None;
        self.affinity = CaretAffinity::Downstream;
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }

    fn caret(&self) -> Caret {
        Caret {
            index: self.buffer.head(),
            affinity: self.affinity,
        }
    }

    /// The caret one row up or down, keeping to its column. On the first row up goes to
    /// the start, and on the last down goes to the end, as in any macOS text view.
    fn vertical(&mut self, down: bool, extend: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(geometry) = self.geometry.clone() else {
            return;
        };
        let at = geometry.position_for_caret(self.caret());
        let column = *self.column.get_or_insert(at.x);
        let row = geometry.line_height();
        let bounds = geometry.bounds();
        let y = if down { at.y + row } else { at.y - row } + row / 2.;
        if y < bounds.top() {
            self.buffer.move_to(0, extend);
            self.affinity = CaretAffinity::Downstream;
        } else if y > bounds.bottom() {
            self.buffer.move_to(self.buffer.len(), extend);
            self.affinity = CaretAffinity::Downstream;
        } else {
            let caret = geometry.caret_for_position(point(column, y));
            self.buffer.move_to(caret.index, extend);
            self.affinity = caret.affinity;
        }
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    /// The start or the end of the row the caret is on.
    fn row_edge(&mut self, end: bool, extend: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(geometry) = self.geometry.clone() else {
            return;
        };
        let at = geometry.position_for_caret(self.caret());
        let bounds = geometry.bounds();
        let x = if end {
            bounds.right() + px(1.)
        } else {
            bounds.left() - px(1.)
        };
        let caret = geometry.caret_for_position(point(x, at.y + geometry.line_height() / 2.));
        self.buffer.move_to(caret.index, extend);
        self.column = None;
        self.affinity = caret.affinity;
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        let Some(geometry) = self.geometry.clone() else {
            return;
        };
        let caret = geometry.caret_for_position(event.position);
        match event.click_count {
            2 => {
                let word = self.buffer.word_at(caret.index);
                self.buffer.select(word.start, word.end);
            }
            count if count >= 3 => self.buffer.select_all(),
            _ => self.buffer.move_to(caret.index, event.modifiers.shift),
        }
        self.selecting = event.click_count == 1;
        self.moved(window, cx);
        self.affinity = caret.affinity;
    }

    fn mouse_move(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selecting {
            return;
        }
        let Some(geometry) = self.geometry.clone() else {
            return;
        };
        let caret = geometry.caret_for_position(event.position);
        if caret.index != self.buffer.head() {
            self.buffer.move_to(caret.index, true);
            self.moved(window, cx);
            self.affinity = caret.affinity;
        }
    }

    fn mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.selecting = false;
    }

    fn report(&mut self, _: &Report, _: &mut Window, _: &mut Context<Self>) {
        eprintln!(
            "russmd: inline proof: text {:?} selection {:?}{} marked {:?}",
            self.buffer.text(),
            self.buffer.selection(),
            if self.buffer.reversed() {
                " reversed"
            } else {
                ""
            },
            self.buffer.marked(),
        );
    }

    /// The marks a markdown reader would hide, to be dimmed: the proof of what the real
    /// editor does to the block the caret is in.
    fn dimmed(&self, colour: Hsla) -> Vec<(Range<usize>, Hsla)> {
        self.buffer
            .text()
            .char_indices()
            .filter(|(_, character)| matches!(character, '*' | '_' | '`' | '#'))
            .map(|(at, character)| (at..at + character.len_utf8(), colour))
            .collect()
    }
}

impl Render for Proof {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::global(cx).clone();
        let note_type = NoteType::global(cx);

        // The paragraph as the host module takes it: its source, unparsed, as one run of
        // text, with what is being composed underlined as macOS underlines it.
        let mut run = InlineNode::new(self.buffer.text().to_owned());
        if let Some(marked) = self.buffer.marked() {
            run = run.marks(vec![(marked, TextMark::default().underline())]);
        }
        let mut paragraph = Paragraph::default();
        paragraph.push(run);
        let block = BlockNode::Paragraph(paragraph.with_leaf_key(LEAF));

        let context = RenderContext::new(reader::style(&palette, cx))
            .with_body_font_size(note_type.scaled(16.))
            .with_foreground_ranges(LEAF, self.dimmed(palette.muted));
        let drawn = block.render_with_id(
            "proof-paragraph",
            FlowPosition::at(&[&block], 0, true),
            &context,
            window,
            cx,
        );

        let selection = self.buffer.selection();
        let mut behind = HashMap::new();
        if !selection.is_empty() {
            behind.insert(LEAF, vec![(selection, palette.text_selection)]);
        }

        div()
            .id("inline-proof")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &Left, window, cx| {
                this.buffer.left(false);
                this.moved(window, cx);
            }))
            .on_action(cx.listener(|this, _: &Right, window, cx| {
                this.buffer.right(false);
                this.moved(window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectLeft, window, cx| {
                this.buffer.left(true);
                this.moved(window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectRight, window, cx| {
                this.buffer.right(true);
                this.moved(window, cx);
            }))
            .on_action(cx.listener(|this, _: &WordLeft, window, cx| {
                this.buffer.word_left(false);
                this.moved(window, cx);
            }))
            .on_action(cx.listener(|this, _: &WordRight, window, cx| {
                this.buffer.word_right(false);
                this.moved(window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectWordLeft, window, cx| {
                this.buffer.word_left(true);
                this.moved(window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectWordRight, window, cx| {
                this.buffer.word_right(true);
                this.moved(window, cx);
            }))
            .on_action(cx.listener(|this, _: &Up, window, cx| {
                this.vertical(false, false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Down, window, cx| {
                this.vertical(true, false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectUp, window, cx| {
                this.vertical(false, true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectDown, window, cx| {
                this.vertical(true, true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &RowStart, window, cx| {
                this.row_edge(false, false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &RowEnd, window, cx| {
                this.row_edge(true, false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectRowStart, window, cx| {
                this.row_edge(false, true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectRowEnd, window, cx| {
                this.row_edge(true, true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectAll, window, cx| {
                this.buffer.select_all();
                this.moved(window, cx);
            }))
            .on_action(cx.listener(|this, _: &Backspace, window, cx| {
                this.buffer.delete_backward();
                this.edited(window, cx);
            }))
            .on_action(cx.listener(|this, _: &Delete, window, cx| {
                this.buffer.delete_forward();
                this.edited(window, cx);
            }))
            .on_action(cx.listener(Self::report))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .on_mouse_move(cx.listener(Self::mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::mouse_up))
            .size_full()
            .bg(palette.bg)
            .p(px(28.))
            .font_family(note_type.family)
            .text_size(note_type.scaled(16.))
            .line_height(relative(1.6))
            .text_color(palette.fg)
            .child(Host {
                drawn: Some(drawn),
                behind,
                view: cx.entity(),
                focus: self.focus.clone(),
                caret: selection_is_caret(&self.buffer).then(|| self.caret()),
                colour: palette.fg,
            })
    }
}

fn selection_is_caret(buffer: &Buffer) -> bool {
    buffer.anchor() == buffer.head()
}

/// What stands where an editor's own element would: it lays the block out inside the
/// host module's scope, keeps the geometry that comes back, gives macOS the view to send
/// text to, and paints the caret.
struct Host {
    drawn: Option<AnyElement>,
    /// What is painted behind the text: the selection.
    behind: HashMap<u64, Vec<(Range<usize>, Hsla)>>,
    view: Entity<Proof>,
    focus: FocusHandle,
    caret: Option<Caret>,
    colour: Hsla,
}

impl Element for Host {
    type RequestLayoutState = Option<AnyElement>;
    type PrepaintState = Option<LeafGeometry>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut drawn = self.drawn.take();
        let layout = match drawn.as_mut() {
            Some(drawn) => drawn.request_layout(window, cx),
            None => window.request_layout(Default::default(), [], cx),
        };
        (layout, drawn)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        drawn: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let drawn = drawn.as_mut()?;
        let behind = std::mem::take(&mut self.behind);
        let (_, mut leaves) = collect_leaf_geometry(behind, || drawn.prepaint(window, cx));
        let geometry = leaves.remove(&LEAF);
        self.view.update(cx, |view, _| {
            view.geometry = geometry.clone();
        });
        geometry
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        drawn: &mut Self::RequestLayoutState,
        geometry: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        window.handle_input(
            &self.focus,
            ElementInputHandler::new(bounds, self.view.clone()),
            cx,
        );
        if let Some(drawn) = drawn.as_mut() {
            drawn.paint(window, cx);
        }
        let (Some(geometry), Some(caret)) = (geometry.as_ref(), self.caret) else {
            return;
        };
        if !self.focus.is_focused(window) {
            return;
        }
        // The caret is as tall as the type and sits in the middle of its row.
        let at = geometry.position_for_caret(caret);
        let height = geometry.caret_height();
        let top = at.y + (geometry.line_height() - height) / 2.;
        window.paint_quad(fill(
            Bounds::new(
                point(at.x - px(CARET_WIDTH / 2.), top),
                size(px(CARET_WIDTH), height),
            ),
            self.colour,
        ));
    }
}

impl EntityInputHandler for Proof {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.buffer.range_from_utf16(&range_utf16);
        adjusted.replace(self.buffer.range_to_utf16(&range));
        self.buffer.text().get(range).map(str::to_owned)
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.buffer.range_to_utf16(&self.buffer.selection()),
            reversed: self.buffer.reversed(),
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.buffer
            .marked()
            .map(|marked| self.buffer.range_to_utf16(&marked))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.buffer.unmark();
        self.edited(window, cx);
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16.map(|range| self.buffer.range_from_utf16(&range));
        self.buffer.replace(range, text);
        self.edited(window, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16.map(|range| self.buffer.range_from_utf16(&range));
        self.buffer
            .replace_and_mark(range, new_text, new_selected_range_utf16);
        self.edited(window, cx);
    }

    /// Where a stretch of the text is on screen: an input method puts its list of
    /// candidates under it. The geometry is the last frame's, which is the frame the
    /// stretch was drawn in unless the text has changed since.
    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let geometry = self.geometry.as_ref()?;
        let range = self.buffer.range_from_utf16(&range_utf16);
        let start = geometry.position_for_index(range.start.min(geometry.len()));
        let end = geometry.position_for_caret(Caret::upstream(range.end.min(geometry.len())));
        let row = geometry.line_height();
        // A stretch that runs over a row's end is answered with its first row.
        let right = if end.y == start.y {
            end.x
        } else {
            geometry.bounds().right()
        };
        Some(Bounds::from_corners(
            start,
            point(right.max(start.x), start.y + row),
        ))
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let geometry = self.geometry.as_ref()?;
        Some(self.buffer.to_utf16(geometry.index_for_position(point)))
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.buffer.range_from_utf16(&range_utf16);
        self.buffer.select(range.start, range.end);
        self.moved(window, cx);
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.buffer.len_utf16())
    }
}

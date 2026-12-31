//! The two comforts of writing (the plan, section 3.41): the line that is written stays at
//! the middle of the page, and the paragraphs that are not being written step back.
//!
//! Both follow the caret of the editor that Source and Inline share. What moved it matters
//! for the first: a key brings the line to the middle, and the pointer never does, because
//! the words would move away from under it.

use std::ops::Range;

use gpui_kit::{
    Context, Focusable, HighlightStyle, MouseButton, Window,
    component::input::{EditorState, TextDecoration, TextDecorationCollection},
    px,
};
use russmd_core::paragraph::{self, DIMMED};
use russmd_core::settings::EditorStyle;

use super::{Mode, Workspace};
use crate::session::Session;
use crate::theme::Palette;

/// More lines than a page can have. GPUI Kit keeps the caret this far from both edges, or
/// half the page where that is less, which is the middle.
const EVERY_LINE: usize = 10_000;

pub(super) struct Steady {
    /// The mouse button is down over the text.
    pressing: bool,
    /// What the pointer selected last, or where it put the caret, until a key changes it.
    pointed: Option<Range<usize>>,
    /// Whether the setting was on when it was last looked at.
    was_on: bool,
    /// The line with the caret is brought to the middle of the page.
    held: bool,
    /// The lines being written, while the others step back.
    lit: Option<Range<usize>>,
    /// How long the text was then. What is under the lines moves with every letter.
    length: usize,
    /// What fades the others in Source.
    faded: TextDecorationCollection,
}

impl Steady {
    /// Made before the editor's other collections, because what the first one sets is what
    /// is drawn.
    pub(super) fn new(editor: &mut EditorState, cx: &mut Context<EditorState>) -> Self {
        Steady {
            pressing: false,
            pointed: None,
            was_on: false,
            held: false,
            lit: None,
            length: 0,
            faded: editor.create_decorations_collection(Vec::new(), cx),
        }
    }

    /// Whether the line with the caret goes to the middle when it moves.
    pub(super) fn is_held(&self) -> bool {
        self.held
    }

    /// The lines that are being written, when the others are to step back.
    pub(super) fn lit(&self) -> Option<&Range<usize>> {
        self.lit.as_ref()
    }

    /// Whether something in the text is outside the lines being written.
    pub(super) fn is_dimmed(&self, range: &Range<usize>) -> bool {
        self.lit
            .as_ref()
            .is_some_and(|lit| range.start >= lit.end || range.end <= lit.start)
    }
}

impl Workspace {
    /// A mouse button went down over the text. Where it puts the caret, or what it selects,
    /// stays where it is on the page.
    pub(super) fn press_text(
        &mut self,
        button: MouseButton,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Only this one is dragged with, and a menu takes the release of the other.
        self.steady.pressing = button == MouseButton::Left;
        self.hold(false, window, cx);
        // Whoever moves the caret for it has done so by then.
        cx.defer_in(window, |this, _, cx| {
            this.steady.pointed = Some(this.editor.read(cx).selected_range());
        });
    }

    /// The mouse button came up again.
    pub(super) fn release_text(&mut self) {
        self.steady.pressing = false;
    }

    /// The caret may have moved, the text may have changed, or the keyboard may have come
    /// or gone.
    pub(super) fn follow_caret(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let settings = &Session::global(cx).settings;
        let (on, dims) = (settings.typewriter, settings.dim_paragraphs);
        let in_source = settings.editor_style() == EditorStyle::Source;
        let editor = self.editor.read(cx);
        let selection = editor.selected_range();
        let focused = editor.focus_handle(cx).is_focused(window);

        let turned_on = !std::mem::replace(&mut self.steady.was_on, on) && on;
        if self.steady.pressing {
            self.steady.pointed = Some(selection.clone());
        } else if turned_on || self.steady.pointed.as_ref() != Some(&selection) {
            self.steady.pointed = None;
        }
        let held = on && self.steady.pointed.is_none();
        self.hold(held, window, cx);
        if turned_on && focused {
            self.hold_now(in_source, cx);
        }

        // What was typed is told of a moment later, and this is asked again then.
        let current = !dims || self.editor.read(cx).value() == self.text;
        if !current {
            return;
        }
        let lit = (dims && focused && self.mode == Mode::Edit)
            .then(|| paragraph::at(&self.text, &self.scan, &selection));
        let length = self.text.len();
        if lit == self.steady.lit && (lit.is_none() || length == self.steady.length) {
            return;
        }
        let moved = lit != self.steady.lit;
        self.steady.lit = lit;
        self.steady.length = length;
        self.fade_source(in_source, cx);
        if moved {
            cx.notify();
        }
    }

    fn hold(&mut self, held: bool, window: &mut Window, cx: &mut Context<Self>) {
        if held != self.steady.held {
            self.steady.held = held;
            let lines = held.then_some(EVERY_LINE);
            self.editor.update(cx, |editor, cx| {
                editor.set_cursor_surrounding_lines(lines, window, cx);
            });
        }
    }

    /// Brings the line with the caret to the middle although nothing has moved it: the
    /// setting has just been turned on.
    fn hold_now(&mut self, in_source: bool, cx: &mut Context<Self>) {
        if !in_source {
            self.inline.update(cx, |inline, cx| inline.hold_now(cx));
            return;
        }
        self.editor.update(cx, |editor, cx| {
            let caret = editor.cursor();
            let Some(row) = editor.range_to_bounds(&(caret..caret)) else {
                return;
            };
            let page = editor.input_bounds();
            let by = page.center().y - row.center().y;
            if by != px(0.) {
                let to = editor.scroll_y_f64() + f64::from(f32::from(by));
                editor.set_scroll_y_f64(to.min(0.), cx);
            }
        });
    }

    /// Fades the paragraphs that are not being written, in Source. Inline draws its blocks
    /// itself and asks [`Steady::lit`].
    pub(super) fn fade_source(&mut self, in_source: bool, cx: &mut Context<Self>) {
        let lit = self.steady.lit.clone().filter(|_| in_source);
        let faded = lit.map_or_else(Vec::new, |lit| {
            let style = HighlightStyle {
                fade_out: Some(1. - DIMMED),
                ..Default::default()
            };
            let mut faded: Vec<TextDecoration> = [0..lit.start, lit.end..self.text.len()]
                .into_iter()
                .filter(|range| !range.is_empty())
                .map(|range| TextDecoration::new(range, style))
                .collect();
            // The pen is behind the letters, and does not fade with them.
            let pen = HighlightStyle {
                background_color: Some(Palette::source(cx).marker().opacity(DIMMED)),
                ..Default::default()
            };
            faded.extend(
                self.scan
                    .spans
                    .iter()
                    .filter(|span| span.style.highlight && !span.style.code)
                    .filter(|span| self.steady.is_dimmed(&span.range))
                    .map(|span| TextDecoration::new(span.range.clone(), pen)),
            );
            faded
        });
        self.steady.faded.set(faded, cx);
    }
}

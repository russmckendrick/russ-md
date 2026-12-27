//! The bar of formatting that comes up over selected text (the design document, section
//! 6.3). Source and Inline have the same one, so that a word is made bold in the same way
//! in both. Inline pins it to the block it drew; here it is pinned to the source editor.

use russmd_core::lang;
use std::ops::Range;

use gpui_kit::{
    Action, Anchor as Corner, Animation, AnimationExt as _, AnyElement, App, AppContext as _,
    AvailableSpace, Bounds, Context, Div, ElementId, Entity, Focusable as _, FontWeight,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, Point, Role, SharedString,
    Stateful, StatefulInteractiveElement as _, Styled, Subscription, Window, anchored, canvas,
    component::input::{EditorState, Escape, Input, InputEvent, InputState},
    deferred, div, point,
    prelude::FluentBuilder as _,
    px,
};
use russmd_core::formatting::{self, Block, Emphasis, State};

use super::{Mode, SheetState, Workspace, icon, inline};
use crate::actions::{
    MakeLink, RemoveLink, ToggleBlock, ToggleBold, ToggleCode, ToggleHighlight, ToggleItalic,
    ToggleStrikethrough, ToggleTaskAtCaret,
};
use crate::assets::Icon;
use crate::motion;
use crate::theme::{MONO, Palette, SERIF};
use crate::tip;

/// The room the bar takes above a row, with the gap between them.
const ROOM: f32 = 44.;

/// What is known of the bar over the source editor.
#[derive(Default)]
pub(super) struct FormatBar {
    /// The mouse button is down: the bar waits until the selection is finished.
    pressed: bool,
    /// What was selected when `esc` put the bar away. It comes back for another selection.
    dismissed: Option<Range<usize>>,
    /// Where a link goes is being typed, in the bar's place.
    asking: Option<Asking>,
}

/// The address of a link, while it is typed on the bar.
struct Asking {
    input: Entity<InputState>,
    /// The words that are the link or are to be it, and the note they were in.
    at: Range<usize>,
    text: SharedString,
    /// They are a link already.
    is_link: bool,
    _subscription: Subscription,
}

/// A button of the bar. What it does is done on the press: a click would come after the
/// press had cleared the selection.
fn button(
    id: impl Into<ElementId>,
    name: &'static str,
    action: Box<dyn Action>,
    on: bool,
    palette: &Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(name)
        .aria_selected(on)
        .tooltip({
            let action = action.boxed_clone();
            move |window, cx| tip::boxed(name, action.as_ref(), window, cx)
        })
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .min_w(px(26.))
        .h(px(26.))
        .px(px(6.))
        .rounded(px(6.))
        .whitespace_nowrap()
        .when(on, |button| button.bg(palette.selection))
        .hover(|button| button.bg(palette.hover))
        .active(|button| button.bg(palette.pressed))
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            window.dispatch_action(action.boxed_clone(), cx);
            // The keyboard stays in the note.
            window.prevent_default();
            cx.stop_propagation();
        })
}

fn divider(palette: &Palette) -> Div {
    div()
        .flex_none()
        .w(px(1.))
        .h(px(16.))
        .mx(px(3.))
        .bg(palette.hairline)
}

/// The bar. Each button is the action of the same name in the Format menu, and is tinted
/// while what is selected has what it gives.
pub(super) fn bar(state: &State, palette: &Palette) -> AnyElement {
    let format = |id: &'static str, name, action: Box<dyn Action>, kind: Emphasis| {
        button(id, name, action, state.has(kind), palette)
    };
    let block = |id: &'static str, name, block: Block| {
        let action = Box::new(ToggleBlock { block });
        button(id, name, action, state.is(block), palette)
    };
    let heading = |id: &'static str, name, level: u8| {
        block(id, name, Block::Heading(level))
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(11.5))
            .child(lang::editing::heading_letter(level))
    };
    inline::floating("format-bar", palette)
        .role(Role::Toolbar)
        .aria_label(lang::editing::formatting())
        .flex()
        .items_center()
        .gap(px(2.))
        .p(px(3.))
        .child(
            format(
                "format-bold",
                lang::common::bold(),
                Box::new(ToggleBold),
                Emphasis::Bold,
            )
            .font_weight(FontWeight::BOLD)
            .child(lang::editing::bold_letter()),
        )
        .child(
            format(
                "format-italic",
                lang::common::italic(),
                Box::new(ToggleItalic),
                Emphasis::Italic,
            )
            .font_family(SERIF)
            .italic()
            .child(lang::editing::italic_letter()),
        )
        .child(
            format(
                "format-strike",
                lang::common::strikethrough(),
                Box::new(ToggleStrikethrough),
                Emphasis::Strike,
            )
            .line_through()
            .child(lang::editing::strikethrough_letter()),
        )
        .child(
            format(
                "format-highlight",
                lang::common::highlight(),
                Box::new(ToggleHighlight),
                Emphasis::Highlight,
            )
            .child(icon(Icon::Highlight, 14., palette.fg)),
        )
        .child(
            format(
                "format-code",
                lang::common::code(),
                Box::new(ToggleCode),
                Emphasis::Code,
            )
            .font_family(MONO)
            .text_size(px(11.))
            .child("<>"),
        )
        .child(
            button(
                "format-link",
                lang::common::link(),
                Box::new(MakeLink),
                state.link,
                palette,
            )
            .child(lang::common::link()),
        )
        .when(state.lines, |bar| {
            bar.child(divider(palette))
                .child(heading("format-heading-1", lang::common::heading_1(), 1))
                .child(heading("format-heading-2", lang::common::heading_2(), 2))
                .child(heading("format-heading-3", lang::common::heading_3(), 3))
                .child(
                    block(
                        "format-bulleted",
                        lang::common::bulleted_list(),
                        Block::Bulleted,
                    )
                    .child(icon(Icon::Bulleted, 14., palette.fg)),
                )
                .child(
                    block(
                        "format-numbered",
                        lang::common::numbered_list(),
                        Block::Numbered,
                    )
                    .child(icon(Icon::Numbered, 14., palette.fg)),
                )
                .child(
                    button(
                        "format-task",
                        lang::common::toggle_todo(),
                        Box::new(ToggleTaskAtCaret),
                        state.todo,
                        palette,
                    )
                    .child(lang::common::todo()),
                )
                .child(
                    block(
                        "format-quotation",
                        lang::common::quotation(),
                        Block::Quotation,
                    )
                    .child(icon(Icon::Quote, 14., palette.fg)),
                )
        })
        .with_animation(
            "format-appear",
            Animation::new(motion::moving(100)),
            |bar, t| bar.opacity(t),
        )
        .into_any_element()
}

/// Which side of its row something floats on.
#[derive(Clone, Copy)]
pub(super) enum Side {
    /// Over it. Under the row that has `end`, if there is no room above, and at the top of
    /// the view when the row is above what can be seen.
    Over { end: usize },
    /// Under it, or over it when there is no room for its `height` below.
    Under { height: Pixels },
}

/// Puts `float` beside the row that `offset` is in, in the source editor's text. It goes
/// after the editor in the tree, which has by then worked out where its text is in this
/// frame, so that what floats does not lag behind a scroll.
pub(super) fn pinned(
    editor: Entity<EditorState>,
    offset: usize,
    side: Side,
    float: AnyElement,
) -> AnyElement {
    canvas(
        move |bounds, window, cx| {
            let window_foot = window.viewport_size().height;
            let (at, corner) = place(&editor, offset, bounds, window_foot, side, cx)?;
            let mut float = deferred(
                anchored()
                    .position(at)
                    .anchor(corner)
                    .snap_to_window_with_margin(px(8.))
                    .child(float),
            )
            .with_priority(1)
            .into_any_element();
            float.prepaint_as_root(at, AvailableSpace::min_size(), window, cx);
            Some(float)
        },
        |_, float: Option<AnyElement>, window, cx| {
            if let Some(mut float) = float {
                float.paint(window, cx);
            }
        },
    )
    .absolute()
    .inset_0()
    .into_any_element()
}

/// Where it goes, and which of its corners goes there. `None` before the editor has been
/// drawn, and when the row has gone out of sight.
fn place(
    editor: &Entity<EditorState>,
    offset: usize,
    view: Bounds<Pixels>,
    window_foot: Pixels,
    side: Side,
    cx: &App,
) -> Option<(Point<Pixels>, Corner)> {
    let editor = editor.read(cx);
    let row = editor.range_to_bounds(&(offset..offset));
    let end = match side {
        Side::Under { height } => return Some(under(row?, height, window_foot)),
        Side::Over { end } => editor.range_to_bounds(&(end..end)),
    };
    // A selection that begins above what can be seen has its bar at the top, for as long
    // as some of it can be seen.
    let highest = view.top() + px(ROOM);
    match row {
        Some(row) if row.top() < view.bottom() => Some(over(row, end, view)),
        Some(_) => None,
        None => {
            let head = editor.cursor();
            let caret = editor.range_to_bounds(&(head..head))?;
            Some((point(caret.left(), highest), Corner::BottomLeft))
        }
    }
}

/// Where the bar goes for a selection that begins in `row` and ends in `last`: over the
/// first row, so that it does not cover what is selected. At the top of a note there is no
/// room there, and it goes under the last one. It stays in the view when the selection
/// begins above it.
pub(super) fn over(
    row: Bounds<Pixels>,
    last: Option<Bounds<Pixels>>,
    view: Bounds<Pixels>,
) -> (Point<Pixels>, Corner) {
    let highest = view.top() + px(ROOM);
    let lowest = (view.bottom() - px(8.)).max(highest);
    let top = row.top() - px(4.);
    if top < highest
        && row.bottom() > view.top()
        && let Some(last) = last
        && last.bottom() + px(ROOM) < lowest
    {
        return (point(row.left(), last.bottom() + px(4.)), Corner::TopLeft);
    }
    (
        point(row.left(), top.clamp(highest, lowest)),
        Corner::BottomLeft,
    )
}

/// Where a list of this `height` goes for the text in `row`: under it, or over it when it
/// would run off the foot of the window and there is more room above.
pub(super) fn under(
    row: Bounds<Pixels>,
    height: Pixels,
    window_foot: Pixels,
) -> (Point<Pixels>, Corner) {
    let top = row.bottom() + px(2.);
    if top + height + px(8.) > window_foot && row.top() > window_foot - row.bottom() {
        (point(row.left(), row.top() - px(2.)), Corner::BottomLeft)
    } else {
        (point(row.left(), top), Corner::TopLeft)
    }
}

impl Workspace {
    /// The bar over what is selected in the source editor, if there is something to format.
    pub(super) fn render_format_bar(
        &self,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (over, float) = match self.address_bar(palette, cx) {
            Some(asking) => asking,
            None => {
                let selection = self.formatting_selection(window, cx)?;
                let state = self.formats(&selection, cx);
                (selection, bar(&state, palette))
            }
        };
        let side = Side::Over { end: over.end };
        Some(pinned(self.editor.clone(), over.start, side, float))
    }

    /// What the selection has already.
    pub(super) fn formats(&self, selection: &Range<usize>, cx: &App) -> State {
        let text = self.editor.read(cx).value();
        formatting::state(&text, selection, &self.linked.scan().literal_lines())
    }

    // ----- Where a link goes ------------------------------------------------------------------

    pub(super) fn is_asking_for_address(&self) -> bool {
        self.format_bar.asking.is_some()
    }

    /// Whether the keyboard is in the field for a link's address.
    pub(super) fn is_typing_address(&self, window: &Window, cx: &App) -> bool {
        self.format_bar
            .asking
            .as_ref()
            .is_some_and(|asking| asking.input.focus_handle(cx).is_focused(window))
    }

    /// Puts a field for the address in the bar's place, for the link that the selection or
    /// the caret is in, or for the words that are to be one. Says whether there was
    /// anything to ask about.
    pub(super) fn ask_for_address(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.mode != Mode::Edit || !matches!(self.sheet, SheetState::Note) {
            return false;
        }
        let editor = self.editor.read(cx);
        if !editor.focus_handle(cx).is_focused(window) {
            return false;
        }
        let (text, selection) = (editor.value(), editor.selected_range());
        let literal = self.linked.scan().literal_lines();
        let link = formatting::link_at(&text, &selection, &literal);
        let is_link = link.is_some();
        let (at, address) = match link {
            // The words of the link are selected, to be seen to be what this is about.
            Some(link) if selection.is_empty() => (link.words, link.address),
            Some(link) => (selection, link.address),
            None if formatting::can_link(&text, &selection, &literal) => (selection, String::new()),
            None => return false,
        };
        self.editor.update(cx, |editor, cx| {
            editor.set_selected_range(at.clone(), cx);
        });
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(lang::editing::web_address_or_note())
                .default_value(address)
        });
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => this.give_address(true, window, cx),
                // Going to another app for the address, and coming back with it, leaves the
                // field as it was.
                InputEvent::Blur if window.is_window_active() => {
                    this.give_address(false, window, cx);
                }
                _ => {}
            },
        );
        input.update(cx, |input, cx| {
            input.select_all(window, cx);
            input.focus(window, cx);
        });
        self.format_bar.asking = Some(Asking {
            input,
            at,
            text,
            is_link,
            _subscription: subscription,
        });
        cx.notify();
        true
    }

    /// Whether there is a note of this file name beside the one that is open. Beside a file
    /// from outside the notes folder it is taken that there is.
    fn is_beside(&self, name: &str) -> bool {
        match (&self.open, &self.outside) {
            (Some(open), None) => self.library.note_at(&open.with_file_name(name)).is_some(),
            _ => true,
        }
    }

    /// Writes the address that was typed, if one was being typed, before the note is left or
    /// is shown another way.
    pub(super) fn settle_address(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_asking_for_address() {
            self.give_address(true, window, cx);
        }
    }

    /// Writes the address that was typed. With `back` the keyboard goes back to the note
    /// and the words are selected; without, it has gone somewhere else already, and what is
    /// selected there stays selected.
    fn give_address(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(asking) = self.format_bar.asking.take() else {
            return;
        };
        let editor = self.editor.read(cx);
        let (text, selection) = (editor.value(), editor.selected_range());
        let typed = asking.input.read(cx).value();
        // The note may have changed under the bar, as it does when it is synced.
        let change = (text == asking.text)
            .then(|| {
                let literal = self.linked.scan().literal_lines();
                let is_beside = |name: &str| self.is_beside(name);
                formatting::set_link(&text, asking.at.clone(), &typed, &literal, is_beside)
            })
            .flatten();
        if let Some(mut change) = change {
            if !back && selection != asking.at {
                let (range, new) = (change.range.clone(), change.with.len());
                let moved = |at: usize| {
                    if at >= range.end {
                        at - range.end + range.start + new
                    } else {
                        at.min(range.start + new)
                    }
                };
                change.select = moved(selection.start)..moved(selection.end);
            }
            self.make(change, window, cx);
        }
        self.leave_address(back, window, cx);
    }

    /// Puts the field away, with the link as it is in the note.
    pub(super) fn leave_address(
        &mut self,
        back: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.format_bar.asking = None;
        if back {
            self.editor
                .update(cx, |editor, cx| editor.focus(window, cx));
        }
        cx.notify();
    }

    /// The field, and the place in the note it is about.
    pub(super) fn address_bar(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<(Range<usize>, AnyElement)> {
        let asking = self.format_bar.asking.as_ref()?;
        if self.mode != Mode::Edit || !matches!(self.sheet, SheetState::Note) {
            return None;
        }
        let bar = inline::floating("link-bar", palette)
            .flex()
            .items_center()
            .gap(px(2.))
            .p(px(3.))
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                this.leave_address(true, window, cx);
                cx.stop_propagation();
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .w(px(260.))
                    .h(px(26.))
                    .pl(px(8.))
                    .pr(px(4.))
                    .child(
                        Input::new(&asking.input)
                            .aria_label(lang::editing::link_address())
                            .appearance(false)
                            .bordered(false)
                            .px_0()
                            .py_0()
                            .h_5()
                            .text_size(px(12.5)),
                    ),
            )
            .when(asking.is_link, |bar| {
                let name = lang::common::remove_link();
                bar.child(divider(palette)).child(
                    button("link-remove", name, Box::new(RemoveLink), false, palette)
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| {
                                // The words are the note's, which has the keyboard again
                                // before the action is done.
                                this.leave_address(true, window, cx);
                            }),
                        )
                        .child(lang::common::remove()),
                )
            });
        Some((asking.at.clone(), bar.into_any_element()))
    }

    /// What the bar is for, while it is up.
    fn formatting_selection(&self, window: &Window, cx: &App) -> Option<Range<usize>> {
        if self.mode != Mode::Edit
            || !matches!(self.sheet, SheetState::Note)
            || self.format_bar.pressed
            || self.format_bar.asking.is_some()
        {
            return None;
        }
        let editor = self.editor.read(cx);
        let selection = editor.selected_range();
        if selection.is_empty()
            || self.format_bar.dismissed.as_ref() == Some(&selection)
            || !editor.focus_handle(cx).is_focused(window)
        {
            return None;
        }
        let literal = self.linked.scan().literal_lines();
        formatting::has_words(&editor.value(), &selection, &literal).then_some(selection)
    }

    /// The mouse button has gone down in the source editor, or come up.
    pub(super) fn format_bar_waits(&mut self, pressed: bool, cx: &mut Context<Self>) {
        if self.format_bar.pressed != pressed {
            self.format_bar.pressed = pressed;
            if pressed {
                self.format_bar.dismissed = None;
            }
            cx.notify();
        }
    }

    /// `esc` puts the bar away and leaves the text selected. Says whether it was up.
    pub(super) fn dismiss_format_bar(&mut self, window: &Window, cx: &mut Context<Self>) -> bool {
        let Some(selection) = self.formatting_selection(window, cx) else {
            return false;
        };
        self.format_bar.dismissed = Some(selection);
        cx.notify();
        true
    }
}

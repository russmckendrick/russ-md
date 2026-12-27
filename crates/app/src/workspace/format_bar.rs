//! The bar of formatting that comes up over selected text (the design document, section
//! 6.3). Source and Inline have the same one, so that a word is made bold in the same way
//! in both. Inline pins it to the block it drew; here it is pinned to the source editor.

use std::ops::Range;

use gpui_kit::{
    Action, Anchor as Corner, Animation, AnimationExt as _, AnyElement, App, AvailableSpace,
    Bounds, Context, Entity, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Pixels, Point, Role, StatefulInteractiveElement as _, Styled, anchored, canvas,
    component::input::EditorState, deferred, div, point, px,
};
use russmd_core::markdown::Scan;

use super::{Mode, SheetState, Workspace, icon, inline};
use crate::actions::{
    MakeLink, ToggleBold, ToggleCode, ToggleHighlight, ToggleItalic, ToggleStrikethrough,
    ToggleTaskAtCaret,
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
}

/// Whether there is something in `selection` to format: words, and not only code or front
/// matter, which are left as they were written.
pub(super) fn has_words(text: &str, selection: &Range<usize>, scan: &Scan) -> bool {
    let Some(selected) = text.get(selection.clone()) else {
        return false;
    };
    let words = selected.trim();
    if words.is_empty() {
        return false;
    }
    let literal = scan.literal_lines();
    if literal.is_empty() {
        return true;
    }
    let from = selection.start + (selected.len() - selected.trim_start().len());
    let first = text[..from].matches('\n').count();
    let last = first + words.matches('\n').count();
    !literal
        .iter()
        .any(|lines| lines.start <= first && last < lines.end)
}

/// The bar. Each button is the action of the same name in the Format menu, done on the
/// press: a click would come after the press had cleared the selection.
pub(super) fn bar(palette: &Palette) -> AnyElement {
    let button = |id: &'static str, name: &'static str, action: Box<dyn Action>| {
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(name)
            .tooltip({
                let action = action.boxed_clone();
                move |window, cx| tip::boxed(name, action.as_ref(), window, cx)
            })
            .flex()
            .items_center()
            .justify_center()
            .min_w(px(26.))
            .h(px(26.))
            .px(px(7.))
            .rounded(px(6.))
            .hover(|button| button.bg(palette.hover))
            .active(|button| button.bg(palette.pressed))
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                window.dispatch_action(action.boxed_clone(), cx);
                // The keyboard stays in the note.
                window.prevent_default();
                cx.stop_propagation();
            })
    };
    inline::floating("format-bar", palette)
        .role(Role::Toolbar)
        .aria_label("Formatting")
        .flex()
        .items_center()
        .gap(px(2.))
        .p(px(3.))
        .child(
            button("format-bold", "Bold", Box::new(ToggleBold))
                .font_weight(FontWeight::BOLD)
                .child("B"),
        )
        .child(
            button("format-italic", "Italic", Box::new(ToggleItalic))
                .font_family(SERIF)
                .italic()
                .child("I"),
        )
        .child(
            button(
                "format-strike",
                "Strikethrough",
                Box::new(ToggleStrikethrough),
            )
            .line_through()
            .child("S"),
        )
        .child(
            button("format-highlight", "Highlight", Box::new(ToggleHighlight)).child(icon(
                Icon::Highlight,
                14.,
                palette.fg,
            )),
        )
        .child(
            button("format-code", "Code", Box::new(ToggleCode))
                .font_family(MONO)
                .text_size(px(11.))
                .child("<>"),
        )
        .child(div().w(px(1.)).h(px(16.)).mx(px(3.)).bg(palette.hairline))
        .child(button("format-link", "Link", Box::new(MakeLink)).child("Link"))
        .child(button("format-task", "Toggle Task", Box::new(ToggleTaskAtCaret)).child("Task"))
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
    /// Over it, or at the top of the view when the row is above what can be seen.
    Over,
    /// Under it, or over it when there is no room for its `height` below.
    Under { height: Pixels },
}

/// Puts `float` beside the row that `offset` is in, in the source editor's text. It goes after the editor in the tree, which has by then
/// worked out where its text is in this frame, so that what floats does not lag behind a
/// scroll.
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
    if let Side::Under { height } = side {
        return Some(under(row?, height, window_foot));
    }
    // A selection that begins above what can be seen has its bar at the top, for as long
    // as some of it can be seen.
    let highest = view.top() + px(ROOM);
    match row {
        Some(row) if row.top() < view.bottom() => Some((
            point(row.left(), (row.top() - px(4.)).max(highest)),
            Corner::BottomLeft,
        )),
        Some(_) => None,
        None => {
            let head = editor.cursor();
            let caret = editor.range_to_bounds(&(head..head))?;
            Some((point(caret.left(), highest), Corner::BottomLeft))
        }
    }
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
        window: &gpui_kit::Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let selection = self.formatting_selection(window, cx)?;
        Some(pinned(
            self.editor.clone(),
            selection.start,
            Side::Over,
            bar(palette),
        ))
    }

    /// What the bar is for, while it is up.
    fn formatting_selection(&self, window: &gpui_kit::Window, cx: &App) -> Option<Range<usize>> {
        if self.mode != Mode::Edit
            || !matches!(self.sheet, SheetState::Note)
            || self.format_bar.pressed
        {
            return None;
        }
        let editor = self.editor.read(cx);
        let selection = editor.selected_range();
        if selection.is_empty()
            || self.format_bar.dismissed.as_ref() == Some(&selection)
            || !gpui_kit::Focusable::focus_handle(editor, cx).is_focused(window)
        {
            return None;
        }
        has_words(&editor.value(), &selection, &self.linked.scan()).then_some(selection)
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
    pub(super) fn dismiss_format_bar(
        &mut self,
        window: &gpui_kit::Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(selection) = self.formatting_selection(window, cx) else {
            return false;
        };
        self.format_bar.dismissed = Some(selection);
        cx.notify();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use russmd_core::markdown;

    fn words(text: &str, selected: &str) -> bool {
        let Some(start) = text.find(selected) else {
            panic!("{selected:?} is not in the text");
        };
        has_words(
            text,
            &(start..start + selected.len()),
            &markdown::scan(text),
        )
    }

    #[test]
    fn only_words_that_can_be_formatted_have_the_bar() {
        let text = "---\ntitle: x\n---\n\nSome words.\n\n```\nlet code = 1;\n```\n\nMore.\n";
        assert!(words(text, "words"));
        assert!(words(text, "words.\n\n```\nlet"));
        assert!(words(text, "More"));
        assert!(!words(text, "title"));
        assert!(!words(text, "code"));
        assert!(!words(text, "\n\n"));
        assert!(!words(text, " "));
    }
}

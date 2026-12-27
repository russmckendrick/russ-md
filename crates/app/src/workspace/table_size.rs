//! The grid that a new table's columns and rows are chosen on (the plan, section 3.36; the
//! design document, section 6.3). It takes the place of the list at a slash, or comes up at
//! the caret for Insert Table…, and like that list it leaves the keyboard in the text: the
//! arrows change the size, `↩` puts the table in and `esc` puts the grid away.

use std::ops::Range;

use gpui_kit::{
    AnyElement, App, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels,
    Role, SharedString, StatefulInteractiveElement as _, Styled, Window, div, px,
};
use russmd_core::lang;
use russmd_core::slash::{self, Typing};
use russmd_core::table::{self, Size};

use super::{Mode, SheetState, Workspace, inline};
use crate::actions::InsertTable;
use crate::theme::Palette;

/// A square of the grid, and what is between two.
const SQUARE: f32 = 20.;
const GAP: f32 = 3.;
const EDGE: f32 = 10.;
/// The two lines under the squares, with the space over them.
const WORDS: f32 = 8. + 2. * 18.;

/// A table whose size is being chosen.
pub(super) struct Sizing {
    /// The slash that asked for it, which the table takes the place of.
    typing: Option<Typing>,
    /// Where the caret is.
    at: usize,
    size: Size,
}

impl Sizing {
    pub(super) fn after(typing: Typing) -> Self {
        Sizing {
            at: typing.range.end,
            typing: Some(typing),
            size: Size::USUAL,
        }
    }

    /// Where in the note the grid is put: under the slash, or under the caret.
    pub(super) fn place(&self) -> usize {
        self.typing
            .as_ref()
            .map_or(self.at, |typing| typing.range.start)
    }

    pub(super) fn typing(&self) -> Option<&Typing> {
        self.typing.as_ref()
    }
}

fn described(size: Size) -> String {
    lang::common::columns_and_rows(
        lang::common::columns(size.columns),
        lang::common::rows(size.rows),
    )
}

impl Workspace {
    /// Insert Table…: asks how big it is to be, where one can go.
    pub(super) fn insert_table(
        &mut self,
        _: &InsertTable,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.mode != Mode::Edit || !matches!(self.sheet, SheetState::Note) {
            return;
        }
        let editor = self.editor.read(cx);
        let selection = editor.selected_range();
        let literal = self.linked.scan().literal_lines();
        if !table::can_insert(&editor.value(), &selection, &literal) {
            return;
        }
        let at = selection.end;
        self.editor.update(cx, |editor, cx| {
            editor.set_selected_range(at..at, cx);
            editor.focus(window, cx);
        });
        self.slash.ask_for_size(Sizing {
            typing: None,
            at,
            size: Size::USUAL,
        });
        cx.notify();
    }

    /// Whether the grid is still for the place that the caret is at.
    pub(super) fn is_sizing_at(&self, caret: &Range<usize>) -> bool {
        self.slash
            .sizing
            .as_ref()
            .is_some_and(|sizing| *caret == (sizing.at..sizing.at))
    }

    /// An arrow while the grid is up: so many more columns and rows.
    pub(super) fn resize_table(
        &mut self,
        columns: isize,
        rows: isize,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(sizing) = &mut self.slash.sizing else {
            return false;
        };
        sizing.size = sizing.size.with(columns, rows);
        cx.notify();
        true
    }

    /// Puts the table in, at the size that has been chosen.
    pub(super) fn take_table(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(sizing) = self.slash.sizing.take() else {
            return false;
        };
        cx.notify();
        self.format(window, cx, |text, selection, literal| {
            match &sizing.typing {
                Some(typing) => slash::insert_table(text, typing, sizing.size, literal),
                None => table::insert(text, selection, literal, sizing.size),
            }
        });
        true
    }

    /// The grid and how high it is, for whoever places it.
    pub(super) fn render_table_size(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<(AnyElement, Pixels)> {
        let size = self.slash.sizing.as_ref()?.size;
        let square = |column: usize, row: usize| {
            let this = Size::of(column, row);
            let is_in = column <= size.columns && row <= size.rows;
            // The first row is the header, as it is drawn in a table.
            let ground = match (is_in, row) {
                (true, 1) => palette.muted.opacity(0.5),
                (true, _) => palette.pressed,
                (false, _) => palette.bg,
            };
            div()
                .id(("table-square", row * 100 + column))
                .role(Role::Button)
                .aria_label(SharedString::from(described(this)))
                .size(px(SQUARE))
                .rounded(px(3.))
                .border_1()
                .border_color(palette.hairline)
                .bg(ground)
                .on_mouse_move(cx.listener(move |workspace, _, _, cx| {
                    if let Some(sizing) = &mut workspace.slash.sizing
                        && sizing.size != this
                    {
                        sizing.size = this;
                        cx.notify();
                    }
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |workspace, _, window, cx| {
                        // The keyboard stays in the note.
                        window.prevent_default();
                        if let Some(sizing) = &mut workspace.slash.sizing {
                            sizing.size = this;
                        }
                        workspace.take_table(window, cx);
                        cx.stop_propagation();
                    }),
                )
        };
        let rows: Vec<_> = (1..=Size::MOST.rows)
            .map(|row| {
                div()
                    .flex()
                    .gap(px(GAP))
                    .children((1..=Size::MOST.columns).map(|column| square(column, row)))
            })
            .collect();
        let count = Size::MOST.rows as f32;
        let height = px(2. * EDGE + count * SQUARE + (count - 1.) * GAP + WORDS);
        let grid = inline::floating("table-size", palette)
            .role(Role::Group)
            .aria_label(lang::editing::size_of_the_table())
            .flex()
            .flex_col()
            .gap(px(GAP))
            .p(px(EDGE))
            .children(rows)
            .child(
                div()
                    .pt(px(8. - GAP))
                    .child(SharedString::from(described(size))),
            )
            .child(
                div()
                    .mt(px(-GAP))
                    .text_size(px(11.))
                    .text_color(palette.muted)
                    .child(lang::editing::arrows_change_it()),
            )
            .into_any_element();
        Some((grid, height))
    }
}

/// Whether the caret is where the grid was asked for, and the text has the keyboard.
pub(super) fn is_at_caret(workspace: &Workspace, window: &Window, cx: &App) -> bool {
    use gpui_kit::Focusable as _;
    let editor = workspace.editor.read(cx);
    editor.focus_handle(cx).is_focused(window) && workspace.is_sizing_at(&editor.selected_range())
}

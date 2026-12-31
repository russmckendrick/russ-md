//! The list that comes up when a line begins with `/`: a table, an image, a list and the
//! rest, by name (the plan, section 3.36; the design document, section 6.3). What is
//! offered and what each writes are worked out in `russmd_core::slash`; here is the list,
//! its keys, and what asks for something more, as an image does.
//!
//! Source and Inline have the same list. It is a list of the note's and not a menu: the
//! keyboard stays in the text, and what is typed narrows it.

use gpui_kit::component::input::{
    Enter, Escape, IndentInline, MoveDown, MoveLeft, MoveRight, MoveUp,
};
use gpui_kit::{
    AnyElement, App, Context, Div, Focusable as _, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Pixels, Role, ScrollHandle, SharedString, StatefulInteractiveElement as _,
    Styled, Window, div, prelude::FluentBuilder as _, px,
};
use russmd_core::dates::LocalTime;
use russmd_core::lang;
use russmd_core::slash::{self, Insertion, Typing};

use super::format_bar::{Side, pinned};
use super::table_size::{self, Sizing};
use super::{Mode, SheetState, Workspace, inline};
use crate::actions::{AddImageFromUrl, AddImageOrFile};
use crate::session::Session;
use crate::theme::{MONO, Palette};

/// The height of a row, and the most of them seen at once.
const ROW: f32 = 26.;
const ROWS: usize = 10;
const EDGE: f32 = 4.;

/// What is known of the list.
#[derive(Default)]
pub(super) struct Slash {
    open: Option<Open>,
    /// Where the slash is that `esc` left as it was written. It is only a slash until its
    /// line is something else.
    left: Option<usize>,
    /// The size of the table that was chosen, while that is asked for in the list's place.
    pub(super) sizing: Option<Sizing>,
}

impl Slash {
    pub(super) fn ask_for_size(&mut self, sizing: Sizing) {
        self.open = None;
        self.sizing = Some(sizing);
    }
}

struct Open {
    typing: Typing,
    offered: Vec<Insertion>,
    chosen: usize,
    scroll: ScrollHandle,
}

impl Workspace {
    /// The slash being typed at the caret, if there is one and it is not in code.
    fn slash_at_caret(&self, window: &Window, cx: &App) -> Option<Typing> {
        if self.mode != Mode::Edit || !matches!(self.sheet, SheetState::Note) {
            return None;
        }
        let editor = self.editor.read(cx);
        let selection = editor.selected_range();
        if !selection.is_empty() || !editor.focus_handle(cx).is_focused(window) {
            return None;
        }
        let text = editor.value();
        let caret = selection.start;
        let start = text.get(..caret)?.rfind('\n').map_or(0, |at| at + 1);
        // Most lines do not begin with one, and are not looked at any further.
        if !text[start..]
            .trim_start_matches([' ', '\t'])
            .starts_with('/')
        {
            return None;
        }
        let end = text[caret..].find('\n').map_or(text.len(), |at| caret + at);
        let typing = slash::typing(&text[start..caret], &text[caret..end], start)?;
        let row = text[..start].matches('\n').count();
        let in_code = self
            .linked
            .scan()
            .literal_lines()
            .iter()
            .any(|lines| lines.contains(&row));
        (!in_code).then_some(typing)
    }

    /// Something was typed: the list opens at a slash, follows what is typed after it, and
    /// closes when nothing answers to that.
    pub(super) fn slash_typed(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.slash.sizing.take().is_some() {
            cx.notify();
        }
        let typing = self.slash_at_caret(window, cx);
        if typing.as_ref().map(|typing| typing.range.start) != self.slash.left {
            self.slash.left = None;
        }
        let open = typing
            .filter(|_| self.slash.left.is_none())
            .map(|typing| Open {
                offered: slash::offer(&typing.typed),
                typing,
                chosen: 0,
                scroll: ScrollHandle::new(),
            })
            .filter(|open| !open.offered.is_empty());
        if open.is_some() || self.slash.open.is_some() {
            self.slash.open = open;
            cx.notify();
        }
    }

    /// The caret moved, or the keyboard went somewhere else: the list closes unless it is
    /// still for what is at the caret.
    pub(super) fn slash_moved(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.slash.sizing.is_some() && !table_size::is_at_caret(self, window, cx) {
            self.slash.sizing = None;
            cx.notify();
        }
        let Some(open) = &self.slash.open else {
            return;
        };
        if self.slash_at_caret(window, cx).as_ref() != Some(&open.typing) {
            self.slash.open = None;
            cx.notify();
        }
    }

    fn move_in_slash(&mut self, down: bool, cx: &mut Context<Self>) -> bool {
        if self.resize_table(0, if down { 1 } else { -1 }, cx) {
            return true;
        }
        let Some(open) = self.slash.open.as_mut() else {
            return false;
        };
        let count = open.offered.len();
        open.chosen = if down {
            (open.chosen + 1) % count
        } else {
            (open.chosen + count - 1) % count
        };
        open.scroll.scroll_to_item(open.chosen);
        cx.notify();
        true
    }

    /// Puts the list away and leaves the slash as it was written.
    fn leave_slash(&mut self, cx: &mut Context<Self>) -> bool {
        if let Some(sizing) = self.slash.sizing.take() {
            self.slash.left = sizing.typing().map(|typing| typing.range.start);
            cx.notify();
            return true;
        }
        let Some(open) = self.slash.open.take() else {
            return false;
        };
        self.slash.left = Some(open.typing.range.start);
        cx.notify();
        true
    }

    /// Puts in what was chosen, where the slash was.
    fn take_from_slash(
        &mut self,
        chosen: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.take_table(window, cx) {
            return true;
        }
        let Some(open) = self.slash.open.take() else {
            return false;
        };
        cx.notify();
        let Some(insertion) = open.offered.get(chosen.unwrap_or(open.chosen)).copied() else {
            return true;
        };
        if insertion == Insertion::Table {
            self.slash.ask_for_size(Sizing::after(open.typing));
            return true;
        }
        let when = self.slash_when(cx);
        let made = self.format(window, cx, |text, _, literal| {
            slash::insert(text, &open.typing, insertion, literal, when)
        });
        if !made {
            return true;
        }
        match insertion {
            Insertion::File => window.dispatch_action(Box::new(AddImageOrFile), cx),
            Insertion::ImageAddress => window.dispatch_action(Box::new(AddImageFromUrl), cx),
            Insertion::NoteLink => self.offer_links(cx),
            // In the inline style it is drawn at once, and selected.
            Insertion::Diagram(_) => self.inline.update(cx, |inline, _| inline.settle()),
            _ => {}
        }
        true
    }

    /// The moment a day or a time is written for: now, or none in a template, which has
    /// words that are filled in when a note is made from it.
    fn slash_when(&self, cx: &App) -> Option<LocalTime> {
        let in_template = self
            .doc
            .as_ref()
            .and_then(|doc| doc.place.note())
            .is_some_and(|note| self.is_template(note));
        (!in_template).then(|| Session::global(cx).clock.now())
    }

    /// The notes there are to link to, offered after a `[[` that was written for the user.
    /// The inline style offers them by itself, wherever the caret comes to be in one.
    fn offer_links(&mut self, cx: &mut Context<Self>) {
        let today = Session::global(cx).clock.today();
        self.editor.update(cx, |editor, cx| {
            let caret = editor.cursor();
            if !self.linked.is_inline() {
                let items = self
                    .linked
                    .offer(editor.text(), caret, today, &self.todos.columns);
                editor.present_completion_items(caret, "", items, cx);
            }
        });
    }

    /// The keys of the list, taken on the way down to the editor while it is up. `page` is
    /// what holds the editor, in either style.
    pub(super) fn with_slash_keys(page: Div, cx: &mut Context<Self>) -> Div {
        page.capture_action(cx.listener(|this, _: &MoveDown, _, cx| {
            if this.move_in_slash(true, cx) {
                cx.stop_propagation();
            }
        }))
        .capture_action(cx.listener(|this, _: &MoveUp, _, cx| {
            if this.move_in_slash(false, cx) {
                cx.stop_propagation();
            }
        }))
        .capture_action(cx.listener(|this, _: &MoveLeft, _, cx| {
            if this.resize_table(-1, 0, cx) {
                cx.stop_propagation();
            }
        }))
        .capture_action(cx.listener(|this, _: &MoveRight, _, cx| {
            if this.resize_table(1, 0, cx) {
                cx.stop_propagation();
            }
        }))
        .capture_action(cx.listener(|this, _: &Enter, window, cx| {
            if this.take_from_slash(None, window, cx) {
                cx.stop_propagation();
            }
        }))
        .capture_action(cx.listener(|this, _: &IndentInline, window, cx| {
            if this.take_from_slash(None, window, cx) {
                cx.stop_propagation();
            }
        }))
        .capture_action(cx.listener(|this, _: &Escape, _, cx| {
            if this.leave_slash(cx) {
                cx.stop_propagation();
            }
        }))
    }

    /// The list, under the caret in the source editor.
    pub(super) fn render_slash_in_source(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let at = match (&self.slash.sizing, &self.slash.open) {
            (Some(sizing), _) => sizing.place(),
            (None, open) => open.as_ref()?.typing.range.start,
        };
        let (list, height) = self.render_slash(palette, cx)?;
        Some(pinned(
            self.editor.clone(),
            at,
            Side::Under { height },
            list,
        ))
    }

    /// The list and how high it is, for whoever places it.
    pub(super) fn render_slash(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<(AnyElement, Pixels)> {
        if self.slash.sizing.is_some() {
            return self.render_table_size(palette, cx);
        }
        let open = self.slash.open.as_ref()?;
        let when = self.slash_when(cx);
        let height = px(open.offered.len().min(ROWS) as f32 * ROW + 2. * EDGE);
        let rows = open.offered.iter().enumerate().map(|(at, insertion)| {
            let name = SharedString::from(insertion.name());
            div()
                .id(("slash-row", at))
                .role(Role::ListBoxOption)
                .aria_label(name.clone())
                .aria_selected(at == open.chosen)
                .flex()
                .flex_none()
                .items_center()
                .justify_between()
                .gap(px(24.))
                .h(px(ROW))
                .px(px(8.))
                .rounded(px(5.))
                .map(|row| {
                    if at == open.chosen {
                        row.bg(palette.selection)
                    } else {
                        row.hover(|row| row.bg(palette.hover))
                    }
                })
                .child(div().whitespace_nowrap().child(name))
                .child(
                    div()
                        .flex_none()
                        .whitespace_nowrap()
                        .font_family(MONO)
                        .text_size(px(11.))
                        .text_color(palette.muted)
                        .child(SharedString::from(insertion.hint(when))),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        // The keyboard stays in the note.
                        window.prevent_default();
                        this.take_from_slash(Some(at), window, cx);
                        cx.stop_propagation();
                    }),
                )
        });
        let list = inline::floating("slash", palette)
            .role(Role::ListBox)
            .aria_label(lang::common::insert())
            .flex()
            .flex_col()
            .min_w(px(260.))
            .max_h(height)
            .p(px(EDGE))
            .overflow_y_scroll()
            .track_scroll(&open.scroll)
            .children(rows)
            .into_any_element();
        Some((list, height))
    }
}

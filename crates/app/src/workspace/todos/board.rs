//! The Todo view as a board (the plan, section 3.14; the design document, section 7.15.2): a
//! column for each status, from To do to Done, with the todos in it as cards. A card is put in
//! another column by dragging it there or from its menu.

use gpui_kit::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, Role, SharedString, StatefulInteractiveElement, Styled, Window, canvas, div,
    prelude::FluentBuilder, px,
};
use russmd_core::board::{self, Column, Lane};
use russmd_core::calendar::name_of;
use russmd_core::lang;
use russmd_core::todo::{Group, Item};

use super::card::{AWAY, Hold, card_of};
use super::month::span_title;
use super::{DraggedTodo, todo_menu};
use crate::actions::ToggleWholeColumn;
use crate::menus;
use crate::theme::Palette;
use crate::workspace::Workspace;

/// The least a column is wide, and the most.
const LEAST: f32 = 208.;
const MOST: f32 = 420.;
/// The cards of a column that are drawn before the rest are asked for.
const CARDS: usize = 100;
/// The space at either side of a column's cards.
const BESIDE: f32 = 8.;
impl Workspace {
    pub(in crate::workspace) fn toggle_whole_column(
        &mut self,
        action: &ToggleWholeColumn,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.todos.whole.remove(&action.column) {
            self.todos.whole.insert(action.column.clone());
        }
        cx.notify();
    }

    /// The column that an item is shown in. One whose box has just been ticked where it is
    /// stays there until it has been seen to be, and `None` is out of sight.
    fn column_shown(&self, group: &Group, item: &Item, with_done: bool) -> Option<Column> {
        match self.todos.completion(group, item) {
            Some(turning) if item.done && !turning.put => Some(Column::while_open(item)),
            Some(_) => Some(Column::of(item)),
            None => (with_done || !item.done).then(|| Column::of(item)),
        }
    }

    pub(super) fn render_todo_board(
        &self,
        field: AnyElement,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let with_done = Self::with_done(cx);
        let groups = &self.todos.groups;
        let lanes = board::board(groups, &self.todos.columns, |group, item| {
            self.column_shown(group, item, with_done)
        });
        let body = if groups.is_empty() {
            self.render_no_todos(palette)
        } else {
            div()
                .id("board-columns")
                .flex_1()
                .min_h_0()
                .mt(px(16.))
                // It scrolls out to the edges of the sheet.
                .mx(px(-28.))
                .px(px(28.))
                .overflow_x_scroll()
                // Up and down is for the column under the pointer.
                .restrict_scroll_to_axis()
                .flex()
                .gap(px(12.))
                .children(
                    lanes
                        .iter()
                        .enumerate()
                        .map(|(at, lane)| self.render_lane(at, lane, with_done, palette, cx))
                        .collect::<Vec<_>>(),
                )
                .into_any_element()
        };
        div()
            .id("todo-board")
            .flex_1()
            .min_h_0()
            .px(px(28.))
            .py(px(20.))
            .flex()
            .flex_col()
            .child(span_title(lang::common::todo().to_owned(), palette))
            .child(field)
            .child(body)
            .into_any_element()
    }

    /// A column: its name, how many are in it, and their cards.
    fn render_lane(
        &self,
        at: usize,
        lane: &Lane,
        with_done: bool,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let groups = &self.todos.groups;
        let hides_done = lane.column == Column::Done && !with_done;
        let count = if hides_done {
            let items = groups.iter().flat_map(|group| &group.items);
            items.filter(|item| item.done).count()
        } else {
            lane.items.len()
        };
        let whole = self.todos.whole.contains(&lane.column);
        let shown = if whole { usize::MAX } else { CARDS };
        let cards: Vec<AnyElement> = lane
            .items
            .iter()
            .take(shown)
            .enumerate()
            .filter_map(|(number, place)| {
                self.render_todo_card(at * 10_000 + number, *place, palette, cx)
            })
            .collect();
        // An empty one says so, and Done why.
        let nothing = cards.is_empty().then(|| {
            div()
                .px(px(6.))
                .py(px(10.))
                .text_size(px(12.))
                .text_color(palette.muted)
                .child(if hides_done && count > 0 {
                    lang::todos::completed_todos_are_not_shown()
                } else {
                    lang::todos::nothing_in_this_column()
                })
        });
        let fg = palette.fg;
        let rest = (lane.items.len() > CARDS).then(|| {
            let label = if whole {
                lang::calendar::show_less().to_owned()
            } else {
                lang::calendar::show_more(lane.items.len() - CARDS)
            };
            let column = lane.column.clone();
            div()
                .id(("board-more", at))
                .role(Role::Button)
                .aria_label(SharedString::from(label.clone()))
                .flex_none()
                .px(px(6.))
                .py(px(4.))
                .text_size(px(13.))
                .text_color(palette.secondary)
                .hover(move |style| style.text_color(fg).underline())
                .child(label)
                .on_click(move |_, window, cx| {
                    let column = column.clone();
                    window.dispatch_action(Box::new(ToggleWholeColumn { column }), cx);
                })
        });
        let said = match count {
            1 => lang::calendar::one_todo(&lane.name),
            count => lang::calendar::todos(count, &lane.name),
        };
        let (tint, ring) = (palette.selection, palette.drop_ring_shadow());
        let to = lane.column.clone();
        // They are all as wide as the first.
        let width = self.todos.card_width.clone();
        let measured = (at == 0).then(|| {
            let measure = canvas(
                move |bounds, _, _| width.set(bounds.size.width - px(2. * BESIDE)),
                |_, (), _, _| (),
            );
            measure.absolute().inset_0().size_full()
        });
        div()
            .id(("board-column", at))
            .relative()
            .role(Role::Group)
            .aria_label(SharedString::from(said))
            .aria_description(lang::todos::moves_a_todo_here())
            .flex_1()
            .min_w(px(LEAST))
            .max_w(px(MOST))
            .h_full()
            .min_h_0()
            .flex()
            .flex_col()
            .rounded(px(10.))
            .bg(palette.field)
            .drag_over::<DraggedTodo>(move |style, _, _, _| style.bg(tint).shadow(ring.clone()))
            .on_drop(move |dragged: &DraggedTodo, window, cx| {
                window.dispatch_action(Box::new(dragged.to(to.clone())), cx);
            })
            .children(measured)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_baseline()
                    .gap(px(7.))
                    .px(px(14.))
                    .pt(px(11.))
                    .pb(px(7.))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(palette.fg)
                            .child(lane.name.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(12.))
                            .text_color(palette.muted)
                            .child(lang::grouped(count)),
                    ),
            )
            .child(
                div()
                    .id(("board-cards", at))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(BESIDE))
                    .pb(px(8.))
                    .flex()
                    .flex_col()
                    .children(cards)
                    .children(nothing)
                    .children(rest),
            )
            .into_any_element()
    }

    /// One todo: its box and its words, and under them its note and the day it is due.
    fn render_todo_card(
        &self,
        id: usize,
        at: (usize, usize),
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let group = self.todos.groups.get(at.0)?;
        let item = group.items.get(at.1)?;
        let completion = self.todos.completion(group, item);
        let name: SharedString = name_of(item).to_owned().into();
        let entries = todo_menu(&group.rel, item, self.today, &self.todos.columns);
        let named: SharedString = format!("todo-card-{id}").into();
        let due = (!item.done).then(|| self.render_due(id, group, item, named.clone(), palette));
        let away = self.is_held(group, item, cx);
        let width = self.todos.card_width.clone();
        let card = card_of(
            self.render_todo_box(id, group, item, &name, palette),
            self.render_todo_words(id, group, item, &name, palette),
            self.render_todo_source(id, group, palette),
            due,
            palette,
        )
        .id(("todo-card", id))
        .group(named)
        .when(away, |card| card.opacity(AWAY))
        .on_mouse_down(MouseButton::Left, self.presses())
        .on_drag(
            DraggedTodo::of(group, item),
            self.holds(move || width.get(), Hold::There),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |_, event: &MouseDownEvent, window, cx| {
                menus::show(entries(), event.position, window, cx);
            }),
        )
        .into_any_element();
        // The space under it is its own, so that it closes up with it.
        let card = div().flex_none().pb(px(8.)).child(card).into_any_element();
        Some(match completion {
            Some(c) if item.done && !Self::with_done(cx) => c.dismiss(card, &c.row_height),
            _ => card,
        })
    }
}

//! The card of a todo (the design document, section 7.15.2): in its column on the board, and
//! under the pointer while a todo is dragged on the board or on the calendar. A note on its
//! board is held in the same way.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::{
    App, AppContext, Context, Div, Entity, IntoElement, MouseDownEvent, ParentElement, Pixels,
    Point, Render, Styled, Window, component::checkbox::Checkbox, div, prelude::FluentBuilder, px,
    relative,
};
use russmd_core::calendar::name_of;
use russmd_core::emoji;
use russmd_core::todo::{Group, Item};

use super::{DraggedTodo, day_of};
use crate::theme::{Palette, SANS};
use crate::workspace::Workspace;

/// How much is left to see of a todo where it was while it is being dragged.
pub(in crate::workspace) const AWAY: f32 = 0.4;
/// The least of the card that is to the right of the pointer.
const BEYOND: f32 = 24.;
/// The space between it and the side of the window, which it does not go past.
const EDGE: f32 = 8.;
/// How far under the pointer it hangs.
const UNDER: f32 = 8.;

/// Where the card of a todo is while it is dragged.
#[derive(Clone, Copy, PartialEq)]
pub(in crate::workspace) enum Hold {
    /// Where the todo was pressed on.
    There,
    /// Under the pointer. The days of a month are not much larger than the card, which would
    /// hide the number of the one that it is over.
    Under,
}

/// What draws a card.
type Draw = Box<dyn Fn(&Palette) -> Div>;

/// What follows the pointer while a card is dragged: the card, held where it was picked up,
/// which is where GPUI draws it.
pub(in crate::workspace) struct HeldCard {
    /// `None` when what it was of has gone.
    draw: Option<Draw>,
    width: Pixels,
    /// How far it is moved to be held where it was pressed on. GPUI takes that to be where the
    /// pointer is after its first move, which is some way off when that is quick. What was
    /// picked up on the calendar can be wider than the card, too.
    moved: Point<Pixels>,
    /// How far into the card the pointer is.
    grip: Pixels,
}

impl HeldCard {
    /// The card as it is picked up at `picked_up`, a place in what it was picked up from, after
    /// the button went down at `pressed`.
    pub(in crate::workspace) fn new(
        draw: Option<Draw>,
        width: Pixels,
        hold: Hold,
        (pressed, picked_up): (Point<Pixels>, Point<Pixels>),
        window: &Window,
    ) -> HeldCard {
        let mut moved = window.mouse_position() - pressed;
        let grip = picked_up.x - moved.x;
        moved.x += (grip + px(BEYOND) - width).max(px(0.));
        if hold == Hold::Under {
            moved.y = picked_up.y + px(UNDER);
        }
        HeldCard {
            draw,
            width,
            moved,
            grip: picked_up.x - moved.x,
        }
    }
}

impl Render for HeldCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::global(cx);
        let Some(draw) = &self.draw else {
            return div();
        };
        let card = draw(palette)
            .w(self.width)
            .font_family(SANS)
            .shadow(palette.overlay_shadow());
        let end = window.mouse_position().x - self.grip + self.width;
        let past = (end + px(EDGE) - window.viewport_size().width).max(px(0.));
        let card = card.relative().left(self.moved.x - past).top(self.moved.y);
        div().child(card)
    }
}

impl Workspace {
    /// What makes the card of a todo as it is picked up. `width` is asked for then.
    pub(super) fn holds<W: Fn() -> Pixels + 'static>(
        &self,
        width: W,
        hold: Hold,
    ) -> impl Fn(&DraggedTodo, Point<Pixels>, &mut Window, &mut App) -> Entity<HeldCard> + use<W>
    {
        let (groups, held) = (self.todos.groups.clone(), self.todos.held.clone());
        let (pressed, today) = (self.todos.pressed.clone(), self.today);
        move |dragged, picked_up, window, cx| {
            held.replace(Some((dragged.note.clone(), dragged.line)));
            let group = groups.iter().find(|group| group.rel == dragged.note);
            let draw = group.and_then(|group| {
                let item = group.items.iter().find(|item| item.line == dragged.line)?;
                let (title, item) = (group.title.clone(), item.clone());
                Some(Box::new(move |palette: &Palette| {
                    let words = div()
                        .text_color(if item.done { palette.muted } else { palette.fg })
                        .when(item.done, |words| words.line_through())
                        .child(name_of(&item).to_owned());
                    let source = div()
                        .text_size(px(12.))
                        .text_color(palette.muted)
                        .child(emoji::shown(&title).into_owned());
                    let due = (!item.done).then(|| day_of(&item, today, palette));
                    let check = Checkbox::new("held-card").checked(item.done);
                    card_of(check, words, source, due, palette)
                }) as Draw)
            });
            let at = (pressed.get(), picked_up);
            let card = HeldCard::new(draw, width(), hold, at, window);
            cx.new(|_| card)
        }
    }

    /// Remembers where a todo is pressed on, for [`Self::holds`].
    pub(super) fn presses(&self) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + use<> {
        presses(self.todos.pressed.clone())
    }

    /// Whether a todo is the one that is being dragged now.
    pub(super) fn is_held(&self, group: &Group, item: &Item, cx: &App) -> bool {
        let held = self.todos.held.borrow();
        let held = held.as_ref().filter(|_| cx.has_active_drag());
        held.is_some_and(|(note, line)| *note == group.rel && *line == item.line)
    }
}

/// Remembers in `pressed` where something is pressed on.
pub(in crate::workspace) fn presses(
    pressed: Rc<Cell<Point<Pixels>>>,
) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) {
    move |event, _, _| pressed.set(event.position)
}

/// A card: a box and words, and under them the note and the day.
pub(super) fn card_of(
    check: impl IntoElement,
    words: impl IntoElement + Styled,
    source: impl IntoElement + Styled,
    due: Option<impl IntoElement>,
    palette: &Palette,
) -> Div {
    div()
        .flex_none()
        .flex()
        .items_start()
        .gap(px(9.))
        .pl(px(10.))
        .pr(px(6.))
        .pt(px(8.))
        .pb(px(6.))
        .rounded(px(8.))
        .border_1()
        .border_color(palette.hairline)
        .bg(palette.bg)
        .child(div().flex_none().pt(px(1.)).child(check))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    words
                        .min_w_0()
                        .pr(px(4.))
                        .text_size(px(13.5))
                        .line_height(relative(1.4)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(4.))
                        .min_h(px(22.))
                        .child(source.min_w_0().truncate())
                        .children(due),
                ),
        )
}

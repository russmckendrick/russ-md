//! A template drawn as a small page, with its name under it (the design document, section
//! 7.28): in the window where one is chosen, on a note with nothing in it yet and in
//! Settings.

use gpui_kit::{
    Div, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement, Stateful, Styled,
    div, prelude::FluentBuilder, px, relative,
};
use russmd_core::template::Part;

use crate::assets::Icon;
use crate::theme::{Palette, SANS};
use crate::workspace::icon;

/// The size of the page, and how many of a template's lines are read for it.
pub const PAGE_WIDTH: f32 = 146.;
const PAGE_HEIGHT: f32 = 118.;
pub const PAGE_LINES: usize = 10;
/// The room round the page, which the tint under the pointer fills.
pub const ROOM: f32 = 6.;

/// A page with a name under it, which can be clicked.
pub fn card(
    id: impl Into<ElementId>,
    page: Div,
    name: impl IntoElement,
    palette: &Palette,
) -> Stateful<Div> {
    let hover = palette.hover;
    named(id, page, name)
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
}

/// The same while its name is being typed.
pub fn named(id: impl Into<ElementId>, page: Div, name: impl IntoElement) -> Stateful<Div> {
    div()
        .id(id)
        .w(px(PAGE_WIDTH + 2. * ROOM))
        .flex_none()
        .p(px(ROOM))
        .m(px(-ROOM))
        .rounded(px(10.))
        .flex()
        .flex_col()
        .child(page)
        .child(
            div()
                .mt(px(8.))
                .truncate()
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .child(name),
        )
}

/// The page of a card that makes something new: only its edge, and a plus.
pub fn blank_page(palette: &Palette) -> Div {
    div()
        .w(px(PAGE_WIDTH))
        .h(px(PAGE_HEIGHT))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(7.))
        .border_1()
        .border_dashed()
        .border_color(palette.muted.opacity(0.6))
        .child(icon(Icon::Plus, 18., palette.secondary))
}

/// A template drawn small, as a sheet of paper with the start of what it says.
pub fn page(parts: &[(Part, String)], palette: &Palette) -> Div {
    let lines = parts.iter().enumerate().map(|(at, (part, words))| {
        let line = div()
            .flex_none()
            .truncate()
            .line_height(relative(1.3))
            .child(words.clone());
        let mark = |mark: Div| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(4.))
                .h(px(9.))
                .child(mark.flex_none())
                .child(if words.is_empty() {
                    // Where something is to be written.
                    div()
                        .w(px(44.))
                        .h(px(2.))
                        .rounded(px(1.))
                        .bg(palette.hairline)
                } else {
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(7.))
                        .text_color(palette.secondary)
                        .child(words.clone())
                })
        };
        match part {
            Part::Title => line
                .font_family(SANS)
                .font_weight(FontWeight::BOLD)
                .text_size(px(11.)),
            Part::Heading => line
                .when(at > 0, |line| line.mt(px(3.)))
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(7.5)),
            Part::Text => line.text_size(px(7.)).text_color(palette.secondary),
            Part::Task => mark(
                div()
                    .size(px(6.))
                    .rounded(px(1.5))
                    .border_1()
                    .border_color(palette.muted),
            ),
            Part::Bullet => mark(div().size(px(2.5)).rounded(px(1.5)).bg(palette.muted)),
        }
    });
    div()
        .w(px(PAGE_WIDTH))
        .h(px(PAGE_HEIGHT))
        .overflow_hidden()
        .flex()
        .flex_col()
        .gap(px(2.))
        .p(px(10.))
        .rounded(px(7.))
        .bg(palette.bg)
        .shadow(palette.paper_shadow())
        .text_color(palette.fg)
        .children(lines)
}

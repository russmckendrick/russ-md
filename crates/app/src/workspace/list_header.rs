//! The note list's header (the design document, section 7.2): the name of what the list
//! is of, which opens the menu of its order, a button for the palette and one for a new
//! note, with one before it that shows what the list leaves out, where it leaves something
//! out. While a search is on, its field takes the place of all but the new note.

use russmd_core::lang;
use std::path::Path;

use gpui_kit::{
    Action, AnyElement, App, Context, FontWeight, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, Role, SharedString, StatefulInteractiveElement, Styled, Window,
    div, prelude::FluentBuilder, px,
};

use super::{Selection, Workspace, icon};
use crate::actions::{NewNote, OpenPalette, SetDaysInAllNotes, SetShowEmptyDays, ShowSortMenu};
use crate::assets::Icon;
use crate::theme::Palette;
use crate::tip;

/// The name of a folder: the last part of its path.
pub(super) fn folder_name(folder: &Path) -> SharedString {
    folder
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
        .into()
}

/// One of the header's buttons: an icon with nothing behind it until it is pointed at.
pub(super) fn button(
    id: &'static str,
    label: &'static str,
    glyph: Icon,
    palette: &Palette,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let (hover, pressed) = (palette.hover, palette.pressed);
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .size(px(28.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(7.))
        .hover(move |style| style.bg(hover))
        .active(move |style| style.bg(pressed))
        .child(icon(glyph, 16., palette.secondary))
}

impl Workspace {
    /// What the list is of, as the sidebar names it.
    pub(super) fn list_name(&self) -> SharedString {
        match &self.selection {
            Selection::Today => lang::common::daily_notes().into(),
            Selection::AllNotes => lang::common::all_notes().into(),
            Selection::Inbox => lang::common::inbox().into(),
            Selection::Folder(folder) => folder_name(folder),
            Selection::Tag(key) => format!("#{}", self.tag_written(key)).into(),
            Selection::Search(_) => lang::common::all_notes().into(),
            Selection::Trash => lang::common::trash().into(),
            Selection::Todo => lang::common::todo().into(),
            Selection::Explore => lang::common::explore().into(),
            Selection::Links(_) => self.links_place_name(),
        }
    }

    pub(super) fn render_list_header(
        &self,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(2.))
            .px(px(4.))
            .pb(px(10.));
        let header = match &self.search {
            Some(search) => header
                .gap(px(6.))
                .child(self.render_search_field(search, palette, window, cx)),
            None => header
                .child(self.render_place(palette))
                .children(self.render_eye(palette, cx))
                .children(self.render_board_button(palette)),
        };
        let header = header.child(
            button("new-note", lang::notes::new_note(), Icon::Compose, palette)
                .tooltip(tip::keyed(lang::notes::new_note(), NewNote))
                .on_click(|_, window, cx| window.dispatch_action(Box::new(NewNote), cx))
                // What else a new note can begin as.
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, event: &MouseDownEvent, window, cx| {
                        this.show_new_note_menu(event.position, window, cx);
                    }),
                ),
        );
        div()
            .flex()
            .flex_col()
            .flex_none()
            .child(header)
            .when(self.search.is_none(), |stack| {
                let hover = palette.selection;
                stack.child(
                    div()
                        .id("search-notes")
                        .role(Role::Button)
                        .aria_label(lang::common::search())
                        .mx(px(4.))
                        .mb(px(9.))
                        .px(px(9.))
                        .h(px(29.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .rounded(px(8.))
                        .bg(palette.field)
                        .text_color(palette.secondary)
                        .text_size(px(12.5))
                        .child(icon(Icon::Search, 14., palette.secondary))
                        .child(lang::common::search())
                        .child(
                            div()
                                .ml_auto()
                                .text_color(palette.muted)
                                .text_size(px(11.))
                                .child("⌘K"),
                        )
                        .hover(move |style| style.bg(hover))
                        .tooltip(tip::keyed(lang::common::search(), OpenPalette))
                        .on_click(|_, window, cx| {
                            window.dispatch_action(Box::new(OpenPalette), cx)
                        }),
                )
            })
    }

    /// The button that shows what the list leaves out, or hides it again: the daily notes in
    /// All notes, and in the list of the days those with nothing written in them. It is there
    /// while there are any.
    fn render_eye(&self, palette: &Palette, cx: &App) -> Option<AnyElement> {
        // It is another button once it is pressed, so that a tooltip that is waiting to come up
        // does not come with the words of the one before.
        let (on, id, label, action): (_, _, _, Box<dyn Action>) =
            if let Some(on) = self.empty_days(cx) {
                let (id, label) = if on {
                    ("hide-empty-days", lang::notes::hide_empty_daily_notes())
                } else {
                    ("show-empty-days", lang::notes::show_empty_daily_notes())
                };
                (on, id, label, Box::new(SetShowEmptyDays { on: !on }))
            } else {
                let on = self.days_in_all_notes(cx)?;
                let (id, label) = if on {
                    ("hide-days", lang::notes::hide_daily_notes())
                } else {
                    ("show-days", lang::notes::show_daily_notes())
                };
                (on, id, label, Box::new(SetDaysInAllNotes { on: !on }))
            };
        let tint = palette.selection;
        let button = button(id, label, Icon::Eye, palette)
            .when(on, |button| button.bg(tint))
            .tooltip(tip::plain(label))
            .on_click(move |_, window, cx| {
                window.dispatch_action(action.boxed_clone(), cx);
            });
        Some(button.into_any_element())
    }

    /// The name, and the way to the list's order where it has one that can be chosen: the
    /// Todo page's list is in the order of its page.
    fn render_place(&self, palette: &Palette) -> AnyElement {
        let name = self.list_name();
        let sorts = self.can_order();
        let hover = palette.hover;
        let place = div()
            .id("list-place")
            .min_w_0()
            .h(px(28.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(5.))
            .rounded(px(7.))
            .text_size(px(14.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(palette.fg)
            .child(div().min_w_0().truncate().child(name.clone()))
            .when(sorts, |place| {
                place
                    .role(Role::Button)
                    .aria_label(lang::notes::said_sort_notes(&name))
                    .hover(move |style| style.bg(hover))
                    .child(icon(Icon::ChevronDown, 10., palette.muted))
                    .tooltip(tip::plain(lang::notes::sort_notes()))
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(ShowSortMenu), cx))
            });
        // The box takes the room there is, and the button in it only what its name needs.
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .child(place)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_named_by_the_last_part_of_its_path() {
        assert_eq!(folder_name(Path::new("Work/Projects")), "Projects");
        assert_eq!(folder_name(Path::new("Daily")), "Daily");
    }
}

//! The note list's header (the design document, section 7.2): the name of what the list
//! is of, which opens the menu of its order, a button for the palette and one for a new
//! note. While a search is on, its field takes the place of the first two.

use std::path::Path;

use gpui_kit::{
    AnyElement, App, FontWeight, InteractiveElement, IntoElement, ParentElement, Role,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

use super::{Selection, Workspace, icon};
use crate::actions::{NewNote, OpenPalette, ShowSortMenu};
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
    let hover = palette.hover;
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
        .child(icon(glyph, 16., palette.secondary))
}

impl Workspace {
    /// What the list is of, as the sidebar names it.
    fn list_name(&self) -> SharedString {
        match &self.selection {
            Selection::Today => "Daily notes".into(),
            Selection::AllNotes => "All notes".into(),
            Selection::Inbox => "Inbox".into(),
            Selection::Folder(folder) => folder_name(folder),
            Selection::Tag(key) => {
                // As it is written in the notes, where the tag is still in one.
                let name = self.tags.iter().find(|tag| tag.key == *key);
                format!("#{}", name.map_or(key.as_str(), |tag| tag.name.as_str())).into()
            }
            Selection::Trash => "Trash".into(),
            Selection::Todo => "Todo".into(),
            Selection::Explore => "Explore".into(),
            Selection::Links(place) => super::saved::place_name(place),
        }
    }

    pub(super) fn render_list_header(
        &self,
        palette: &Palette,
        window: &Window,
        cx: &App,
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
            None => header.child(self.render_place(palette)).child(
                button("search-notes", "Search", Icon::Search, palette)
                    .tooltip(tip::keyed("Search", OpenPalette))
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenPalette), cx)),
            ),
        };
        header.child(
            button("new-note", "New note", Icon::Compose, palette)
                .tooltip(tip::keyed("New note", NewNote))
                .on_click(|_, window, cx| window.dispatch_action(Box::new(NewNote), cx)),
        )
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
                    .aria_label(format!("{name}, sort notes"))
                    .hover(move |style| style.bg(hover))
                    .child(icon(Icon::ChevronDown, 10., palette.muted))
                    .tooltip(tip::plain("Sort notes"))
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

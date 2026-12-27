//! The choice of a notes folder, as rows: the locations found on this Mac, then
//! "Choose…". First run and the Settings window both show it (the plan, section 3.4).

use russmd_core::lang;
use std::path::Path;

use gpui_kit::{
    Action, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, Role, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};
use russmd_core::locations::{self, Location};

use crate::actions::{ChooseNotesFolder, UseLocation};
use crate::theme::Palette;

/// The rows for `locations`. `None` means the detection has not finished, and gives no
/// rows yet.
pub fn rows(locations: Option<&[Location]>, home: &Path, palette: &Palette) -> Div {
    let mut rows = div().flex().flex_col().gap(px(6.));
    let Some(locations) = locations else {
        return rows;
    };
    for (index, location) in locations.iter().enumerate() {
        rows = rows.child(row(
            index,
            location.label.clone().into(),
            locations::display_path(&location.folder, home).into(),
            Box::new(UseLocation {
                folder: location.folder.clone(),
            }),
            palette,
        ));
    }
    rows.child(row(
        usize::MAX,
        lang::settings::choose().into(),
        lang::settings::any_folder_including_an_existing_folder().into(),
        Box::new(ChooseNotesFolder),
        palette,
    ))
}

fn row(
    id: usize,
    label: SharedString,
    detail: SharedString,
    action: Box<dyn Action>,
    palette: &Palette,
) -> impl IntoElement + use<> {
    div()
        .id(("location", id))
        .role(Role::Button)
        .aria_label(label.clone())
        .aria_description(detail.clone())
        .flex()
        .flex_col()
        .gap(px(2.))
        .px(px(12.))
        .py(px(9.))
        .rounded(px(8.))
        .bg(palette.field)
        .hover(|style| style.bg(palette.selection))
        .active(|style| style.bg(palette.pressed))
        .child(
            div()
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.fg)
                .child(label),
        )
        .child(
            div()
                .text_size(px(11.5))
                .text_color(palette.muted)
                .truncate()
                .child(detail),
        )
        .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
}

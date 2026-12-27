//! The two ends of the sidebar that do not scroll with the folders: the Settings button at
//! the top, and the Trash and any update at the foot (the plan, decisions 32 and 55; the
//! design document, section 7.1).

use gpui_kit::{
    Context, InteractiveElement, IntoElement, ParentElement, Role, StatefulInteractiveElement,
    Styled, div, px,
};
use russmd_core::lang;

use super::{Workspace, icon};
use crate::actions::OpenSettings;
use crate::assets::Icon;
use crate::theme::Palette;
use crate::tip;

impl Workspace {
    /// The Settings button at the top of the sidebar, level with the traffic lights and
    /// in line with the right-hand edge of the rows (decision 55 of the plan).
    pub(super) fn render_settings_button(&self, palette: &Palette) -> impl IntoElement + use<> {
        let hover = palette.hover;
        div()
            .id("settings-button")
            .role(Role::Button)
            .aria_label(lang::common::settings_label())
            .absolute()
            .top(px(11.))
            .right(px(8.))
            .size(px(28.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(7.))
            .hover(move |style| style.bg(hover))
            .child(icon(Icon::Settings, 16., palette.secondary))
            .tooltip(tip::keyed(lang::common::settings_label(), OpenSettings))
            .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenSettings), cx))
    }

    /// The foot of the sidebar, fixed below the folder tree.
    pub(super) fn render_foot(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(2.))
            // At least 8 clear of the folder tree above.
            .pt(px(8.))
            .children(super::updating::render_update_row(palette, cx))
            .child(self.render_trash_row(palette, cx))
    }
}

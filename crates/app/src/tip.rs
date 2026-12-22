//! The tooltips of controls that show no words of their own (the design document, section
//! 7.16): what the control does, and the key that does the same.

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::{Action, AnyView, App, Window};

use crate::workspace::KEY_CONTEXT;

/// A tooltip that says what a control does.
pub fn plain(label: &'static str) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |window, cx| Tooltip::new(label).build(window, cx)
}

/// A tooltip that says what a control does, with the key bound to `action` in the main
/// window, if there is one.
pub fn keyed(
    label: &'static str,
    action: impl Action,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |window, cx| {
        Tooltip::new(label)
            .action(&action, Some(KEY_CONTEXT))
            .build(window, cx)
    }
}

/// The same, for an action that is held in a box.
pub fn boxed(
    label: &'static str,
    action: &dyn Action,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    Tooltip::new(label)
        .action(action, Some(KEY_CONTEXT))
        .build(window, cx)
}

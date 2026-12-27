//! The tooltips of controls that show no words of their own (the design document, section
//! 7.16): what the control does, and the key that does the same.

use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::{Action, AnyView, App, Keystroke, SharedString, Styled, Window, px};

use crate::workspace::KEY_CONTEXT;

/// A tooltip that says what a control does.
pub fn plain(label: &'static str) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |window, cx| Tooltip::new(label).build(window, cx)
}

/// How wide a tooltip grows before its words go on to another line.
const WIDEST: f32 = 280.;

/// A tooltip with words that are not the app's own, which may be long.
pub fn words(words: SharedString) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |window, cx| {
        Tooltip::new(words.clone())
            .max_w(px(WIDEST))
            .build(window, cx)
    }
}

/// A tooltip that says what a control does, with the key bound to `action` in the main
/// window, if there is one.
pub fn keyed(
    label: &'static str,
    action: impl Action,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    keyed_in(label, action, KEY_CONTEXT)
}

/// The same, for a key that the window has only while `context` is part of its own.
pub fn keyed_in(
    label: &'static str,
    action: impl Action,
    context: &'static str,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |window, cx| {
        Tooltip::new(label)
            .action(&action, Some(context))
            .build(window, cx)
    }
}

/// The same, for a key that no binding has: a field or a page takes it as it comes.
/// `key` is written as in a binding, such as `escape`.
pub fn with_key(
    label: &'static str,
    key: &'static str,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |window, cx| {
        Tooltip::new(label)
            .key_binding(Keystroke::parse(key).ok().map(Kbd::new))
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

//! Russ.MD: a native macOS markdown notes app.
//!
//! Milestone 0 opens a blank GPUI Kit window and nothing else. The real window (the three
//! columns, the sheet, the themes) starts in milestone 1.

use gpui_kit::{
    App, AppContext, Bounds, Context, IntoElement, ParentElement, Render, Styled, TaskExt,
    TitlebarOptions, Window, WindowBounds, WindowOptions, actions, component::ActiveTheme, div, px,
    size,
};

actions!(russmd, [Quit]);

/// The reference window size from the design document, section 3.
const REFERENCE_WIDTH: f32 = 1200.;
const REFERENCE_HEIGHT: f32 = 760.;

struct BlankWindow;

impl Render for BlankWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(cx.theme().background)
            .text_color(cx.theme().muted_foreground)
            .child(russmd_core::APP_NAME)
    }
}

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx: &mut App| {
            gpui_kit::init(cx);
            cx.on_action(|_: &Quit, cx| cx.quit());
            cx.bind_keys([gpui_kit::KeyBinding::new("cmd-q", Quit, None)]);
            cx.activate(true);

            let bounds =
                Bounds::centered(None, size(px(REFERENCE_WIDTH), px(REFERENCE_HEIGHT)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some(russmd_core::APP_NAME.into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, |_, cx| cx.new(|_| BlankWindow))
                .detach_and_log_err(cx);
        });
}

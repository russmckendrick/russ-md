//! The About window: the notebook and the word mark from the website, the version, a link
//! to the website and the copyright line (the plan, section 3.9; the design document,
//! section 14.2).
//!
//! It replaced the panel macOS gives every app, at the user's request on 20 December
//! 2026, because that panel can show only the app's icon and its name as plain text.
//! The drawings are the website's own files in `assets/brand/website/`, so there is one
//! copy of each. The notebook is drawn as it is. The word mark is drawn in the theme:
//! its ink takes the theme's text colour and its ".MD" and underline the accent, as the
//! website draws them in its ink and its blue.

use std::sync::Arc;

use gpui_kit::{
    AnyWindowHandle, App, AppContext, Bounds, Context, FocusHandle, Hsla, Image, ImageFormat,
    ImageSource, InteractiveElement, IntoElement, ParentElement, Render, Rgba, Role,
    StatefulInteractiveElement, Styled, Subscription, TaskExt, TitlebarOptions, Window,
    WindowBounds, WindowOptions, div, img, point, px, relative, size,
};

use crate::actions::OpenWebsite;
use crate::theme::{self, Palette, SANS};

/// The key context of the window, for the keys that belong to it alone.
pub const KEY_CONTEXT: &str = "AboutWindow";

/// The website, which the window links to.
pub const WEBSITE: &str = "https://russ.md/";

/// The copyright line. It is the bundle's `NSHumanReadableCopyright` too; a test keeps
/// the two the same.
const COPYRIGHT: &str = "Copyright © 2026 Russ McKendrick. Released under the MIT licence.";

const WIDTH: f32 = 300.;
const HEIGHT: f32 = 392.;

/// The notebook, tilted, as the website's About page shows it. Its drawing is 800 by
/// 1,060, with room for its shadow.
const NOTEBOOK: &str = include_str!("../../../assets/brand/website/notebook-tilted.svg");
const NOTEBOOK_WIDTH: f32 = 116.;
const NOTEBOOK_HEIGHT: f32 = NOTEBOOK_WIDTH * 1060. / 800.;

/// The word mark, in the website's ink and blue, which are replaced with the theme's.
/// Its drawing is 552 by 127.
const WORDMARK: &str = include_str!("../../../assets/brand/website/wordmark.svg");
const WORDMARK_INK: &str = "#26221e";
const WORDMARK_BLUE: &str = "#2f5aa8";
const WORDMARK_WIDTH: f32 = 172.;
const WORDMARK_HEIGHT: f32 = WORDMARK_WIDTH * 127. / 552.;

/// The About window, while there is one.
#[derive(Default)]
struct OpenWindow {
    opening: bool,
    window: Option<AnyWindowHandle>,
}

impl gpui_kit::Global for OpenWindow {}

/// Opens the About window, or brings it to the front if it is already open.
pub fn open(cx: &mut App) {
    // The action may have come from a window that is still handling it.
    cx.defer(open_now);
}

fn open_now(cx: &mut App) {
    let state = cx.default_global::<OpenWindow>();
    if state.opening {
        return;
    }
    if let Some(window) = state.window {
        if window
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
        {
            return;
        }
        cx.default_global::<OpenWindow>().window = None;
    }

    cx.default_global::<OpenWindow>().opening = true;
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(WIDTH), px(HEIGHT)),
            cx,
        ))),
        titlebar: Some(TitlebarOptions {
            title: Some("About Russ.MD".into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(13.), px(12.))),
        }),
        is_resizable: false,
        is_minimizable: false,
        ..Default::default()
    };
    let opened = gpui_kit::open_window(options, cx, |window, cx| {
        cx.new(|cx| AboutView::new(window, cx))
    });
    cx.spawn(async move |cx| {
        let opened = opened.await;
        cx.update(|cx| {
            let state = cx.default_global::<OpenWindow>();
            state.opening = false;
            if let Ok((window, _)) = &opened {
                state.window = Some(*window);
            }
        });
        opened.map(|_| ())
    })
    .detach_and_log_err(cx);
}

/// Closes the About window.
pub fn close(cx: &mut App) {
    cx.defer(|cx| {
        if let Some(window) = cx.default_global::<OpenWindow>().window.take() {
            let _ = window.update(cx, |_, window, _| window.remove_window());
        }
    });
}

/// Whether the About window is the one in front.
pub fn is_in_front(cx: &mut App) -> bool {
    let window = cx.default_global::<OpenWindow>().window;
    window.is_some() && window == cx.active_window()
}

pub struct AboutView {
    /// The two drawings as they were last made, with the colours and the scale they were
    /// made for, so that they are made again only when one of those changes.
    drawn: Option<(Drawn, Drawings)>,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

/// What the drawings depend on: the theme's text colour and accent, and the display's
/// scale.
type Drawn = (Hsla, Hsla, u32);

#[derive(Clone)]
struct Drawings {
    notebook: Arc<Image>,
    wordmark: Arc<Image>,
}

impl AboutView {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        AboutView {
            drawn: None,
            focus,
            _subscriptions: vec![
                cx.observe_window_appearance(window, |_, _, cx| theme::refresh(cx)),
                cx.observe_global::<Palette>(|_, cx| cx.notify()),
            ],
        }
    }

    /// The notebook and the word mark, for this theme and this display. GPUI draws an
    /// SVG image at the size its file gives, so each is given the size it is shown at, in
    /// the display's pixels: drawn at the website's size and scaled down, the notebook
    /// took seconds to appear in a debug build and its cloth showed a moiré.
    fn drawings(&mut self, palette: &Palette, scale: f32) -> Drawings {
        let key = (palette.fg, palette.accent, scale.to_bits());
        if let Some((drawn, drawings)) = &self.drawn
            && *drawn == key
        {
            return drawings.clone();
        }
        let image = |svg: String| Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into_bytes()));
        let drawings = Drawings {
            notebook: image(sized(
                NOTEBOOK,
                NOTEBOOK_WIDTH * scale,
                NOTEBOOK_HEIGHT * scale,
            )),
            wordmark: image(sized(
                &recolour_wordmark(palette.fg, palette.accent),
                WORDMARK_WIDTH * scale,
                WORDMARK_HEIGHT * scale,
            )),
        };
        self.drawn = Some((key, drawings.clone()));
        drawings
    }
}

impl Render for AboutView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::global(cx).clone();
        let drawings = self.drawings(&palette, window.scale_factor());

        let link = div()
            .id("website")
            .role(Role::Link)
            .aria_label("russ.md")
            .aria_description(WEBSITE)
            .cursor_pointer()
            .text_size(px(13.))
            .text_color(palette.accent)
            .hover(|style| style.underline())
            .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenWebsite), cx))
            .child("russ.md");

        div()
            .id("about")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .pt(px(40.))
            .px(px(28.))
            .bg(palette.bg)
            .text_color(palette.fg)
            .font_family(SANS)
            .text_size(px(13.))
            .line_height(relative(1.4))
            .child(
                img(ImageSource::Image(drawings.notebook))
                    .w(px(NOTEBOOK_WIDTH))
                    .h(px(NOTEBOOK_HEIGHT)),
            )
            .child(
                img(ImageSource::Image(drawings.wordmark))
                    .mt(px(14.))
                    .w(px(WORDMARK_WIDTH))
                    .h(px(WORDMARK_HEIGHT)),
            )
            .child(
                div()
                    .mt(px(10.))
                    .text_size(px(12.))
                    .text_color(palette.secondary)
                    .child(format!("Version {}", env!("CARGO_PKG_VERSION"))),
            )
            .child(div().mt(px(6.)).child(link))
            .child(
                div()
                    .mt(px(14.))
                    .text_size(px(11.))
                    .line_height(relative(1.45))
                    .text_center()
                    .text_color(palette.secondary)
                    .child(COPYRIGHT),
            )
    }
}

/// The word mark with the website's ink and blue replaced by `ink` and `accent`.
fn recolour_wordmark(ink: Hsla, accent: Hsla) -> String {
    WORDMARK
        .replace(WORDMARK_INK, &hex(ink))
        .replace(WORDMARK_BLUE, &hex(accent))
}

/// `svg` with the width and height, in pixels, it is to be drawn at. Its `viewBox` keeps
/// the drawing's own units, so the whole drawing is scaled to fit.
fn sized(svg: &str, width: f32, height: f32) -> String {
    let size = format!(
        "<svg width=\"{}\" height=\"{}\"",
        width.round(),
        height.round()
    );
    svg.replacen("<svg", &size, 1)
}

/// `#rrggbb` for an opaque colour.
fn hex(colour: Hsla) -> String {
    let colour = Rgba::from(colour);
    let channel = |value: f32| (value.clamp(0., 1.) * 255.).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        channel(colour.r),
        channel(colour.g),
        channel(colour.b)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_copyright_line_is_the_bundles() {
        let plist = include_str!("../../../packaging/Info.plist");
        assert!(
            plist.contains(&format!("<string>{COPYRIGHT}</string>")),
            "packaging/Info.plist has another copyright line"
        );
    }

    #[test]
    fn the_word_mark_takes_the_themes_colours() {
        // If the website's file changes its colours, the word mark would keep the old
        // ones without this.
        assert!(WORDMARK.starts_with("<svg"));
        assert!(WORDMARK.contains(WORDMARK_INK));
        assert!(WORDMARK.contains(WORDMARK_BLUE));

        let ink = gpui_kit::rgb(0x112233).into();
        let accent = gpui_kit::rgb(0xaabbcc).into();
        let drawn = recolour_wordmark(ink, accent);
        assert!(!drawn.contains(WORDMARK_INK));
        assert!(!drawn.contains(WORDMARK_BLUE));
        assert!(drawn.contains("#112233"));
        assert!(drawn.contains("#aabbcc"));
    }

    #[test]
    fn the_notebook_is_the_websites() {
        assert!(NOTEBOOK.starts_with("<svg"));
        assert!(NOTEBOOK.contains("<title>Russ.MD notebook"));
    }

    #[test]
    fn a_drawing_is_given_the_size_it_is_shown_at() {
        // The files give no size of their own, or it would be given twice.
        for svg in [NOTEBOOK, WORDMARK] {
            let root = svg.lines().next().unwrap_or_default();
            assert!(
                !root.contains("width=") && !root.contains("height="),
                "{root}"
            );
        }
        let drawn = sized(NOTEBOOK, 232., 307.4);
        assert!(drawn.starts_with("<svg width=\"232\" height=\"307\" xmlns="));
    }
}

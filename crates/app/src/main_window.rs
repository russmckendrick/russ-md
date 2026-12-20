//! The main window: opening it, bringing it forward, and opening it again.
//!
//! The app keeps running when the window is closed, so that the system-wide shortcuts go
//! on working (the plan, section 3.3). The window is opened again from the Dock, from the
//! Window menu, and by the shortcut that brings up today's note.

use gpui_kit::{
    AnyWindowHandle, App, AppContext, Bounds, Context, Global, TitlebarOptions, Window,
    WindowBackgroundAppearance, WindowBounds, WindowOptions, point, px, size,
};

use crate::layout;
use crate::menu_bar;
use crate::shell::Shell;
use crate::theme;
use crate::workspace::{self, Workspace};

/// The reference window size from the design document, section 3.
const REFERENCE_WIDTH: f32 = 1200.;
const REFERENCE_HEIGHT: f32 = 760.;
/// Below this the three columns no longer fit.
const MINIMUM_WIDTH: f32 = 860.;
const MINIMUM_HEIGHT: f32 = 480.;

/// What is to be done in the workspace once the window is there.
type Then = Box<dyn FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>)>;

/// The main window, while there is one.
#[derive(Default)]
struct MainWindow {
    window: Option<AnyWindowHandle>,
    /// The window fills a screen of its own, which the View menu's item is named for.
    full_screen: bool,
    /// The window has been asked for and is not open yet.
    opening: bool,
    /// What was asked of the workspace while the window was opening.
    waiting: Vec<Then>,
}

impl Global for MainWindow {}

/// The window, if it is open.
fn open_window(cx: &mut App) -> Option<AnyWindowHandle> {
    let window = cx.default_global::<MainWindow>().window?;
    // A handle to a closed window can no longer be updated.
    if window.update(cx, |_, _, _| ()).is_ok() {
        Some(window)
    } else {
        cx.default_global::<MainWindow>().window = None;
        None
    }
}

/// The main window, if it is open: what an alert is shown on when no window is in front.
pub fn handle(cx: &mut App) -> Option<AnyWindowHandle> {
    open_window(cx)
}

/// Whether the main window is the one in front.
pub fn is_in_front(cx: &mut App) -> bool {
    let window = cx.default_global::<MainWindow>().window;
    window.is_some() && window == cx.active_window()
}

/// Whether there is a main window now. The Window menu offers to open one when not.
pub fn is_open(cx: &App) -> bool {
    cx.try_global::<MainWindow>()
        .and_then(|state| state.window)
        .is_some_and(|window| cx.windows().contains(&window))
}

/// Whether the main window fills a screen of its own.
pub fn is_full_screen(cx: &App) -> bool {
    is_open(cx)
        && cx
            .try_global::<MainWindow>()
            .is_some_and(|state| state.full_screen)
}

/// Keeps the menu bar in step with the main window: called once, when the app starts.
/// The Window menu offers the window while it is closed, and the View menu names its
/// full screen item for what it would do.
pub fn init(cx: &mut App) {
    cx.on_window_closed(|cx, _| menu_bar::refresh(cx)).detach();
}

/// The main window was moved or resized, which is also how it is known to have gone
/// full screen or come back.
pub fn frame_changed(window: &Window, cx: &mut App) {
    let full_screen = window.is_fullscreen();
    let state = cx.default_global::<MainWindow>();
    if state.full_screen != full_screen {
        state.full_screen = full_screen;
        menu_bar::refresh(cx);
    }
}

/// Shows the main window: brings it forward if it is open, opens it if it is not.
pub fn show(cx: &mut App) {
    show_then(cx, None);
}

/// Shows the main window, then does something in its workspace. If the window is showing
/// the first-run choice there is no workspace, and nothing more is done.
pub fn show_and(
    cx: &mut App,
    then: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static,
) {
    show_then(cx, Some(Box::new(then)));
}

fn show_then(cx: &mut App, then: Option<Then>) {
    // The request may come from the window itself, which cannot be reached while it is
    // handling an event.
    cx.defer(move |cx| {
        cx.activate(true);
        if let Some(window) = open_window(cx) {
            let _ = window.update(cx, |_, window, _| window.activate_window());
            if let Some(then) = then {
                in_workspace(cx, then);
            }
            return;
        }
        let state = cx.default_global::<MainWindow>();
        state.waiting.extend(then);
        if state.opening {
            return;
        }
        state.opening = true;
        open(cx);
    });
}

fn in_workspace(cx: &mut App, then: Then) {
    let Some((window, workspace)) = workspace::Current::get(cx) else {
        return;
    };
    let _ = window.update(cx, |_, window, cx| {
        workspace.update(cx, |workspace, cx| then(workspace, window, cx));
    });
}

fn open(cx: &mut App) {
    // Where it was when it was last open, if that place can still be seen (the plan,
    // section 3.4); otherwise the middle of the screen at the reference size.
    let bounds =
        layout::remembered_bounds((MINIMUM_WIDTH, MINIMUM_HEIGHT), cx).unwrap_or_else(|| {
            Bounds::centered(None, size(px(REFERENCE_WIDTH), px(REFERENCE_HEIGHT)), cx)
        });
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(russmd_core::APP_NAME.into()),
            // No title bar of our own: the traffic lights sit over the sidebar,
            // inset 4 from its padding (the design document, section 3).
            appears_transparent: true,
            traffic_light_position: Some(point(px(16.), px(18.))),
        }),
        // The whole window is frosted glass; only the sheet is solid.
        window_background: WindowBackgroundAppearance::Blurred,
        window_min_size: Some(size(px(MINIMUM_WIDTH), px(MINIMUM_HEIGHT))),
        ..Default::default()
    };
    let opened = gpui_kit::open_window(options, cx, |window, cx| {
        // GPUI Kit's root view is created when this returns; tint it then.
        window.defer(cx, theme::tint_window);
        cx.new(|cx| Shell::new(window, cx))
    });
    cx.spawn(async move |cx| {
        let opened = opened.await;
        cx.update(|cx| {
            let state = cx.default_global::<MainWindow>();
            state.opening = false;
            let waiting = std::mem::take(&mut state.waiting);
            match opened {
                Ok((window, _)) => {
                    state.window = Some(window);
                    state.full_screen = false;
                    // The Window menu stops offering to open it.
                    menu_bar::refresh(cx);
                    let _ = window.update(cx, |_, window, cx| theme::tint_window(window, cx));
                    for then in waiting {
                        in_workspace(cx, then);
                    }
                }
                Err(error) => eprintln!("russmd: could not open the main window: {error}"),
            }
        });
    })
    .detach();
}

/// Closes the main window. The app keeps running; the note on the sheet is saved as the
/// window goes.
pub fn close(cx: &mut App) {
    cx.defer(|cx| {
        if let Some(window) = cx.default_global::<MainWindow>().window.take() {
            let _ = window.update(cx, |_, window, _| window.remove_window());
        }
    });
}

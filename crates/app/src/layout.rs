//! The main window's layout as the running app holds it (the plan, sections 3.1 and 3.4).
//!
//! `core::layout` is what is remembered and how the columns share the window; this is the
//! copy the window draws from. Every change goes through [`change`], which writes
//! `window.json` in the app's data folder a moment later, off the main thread, so that a
//! drag of a divider is one write and not hundreds.

use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::{App, AppContext, Bounds, Global, Pixels, Task, Window, WindowBounds, point, px};
use russmd_core::layout::{Frame, Layout};

use crate::menu_bar;
use crate::session::Session;

/// How long after the last change the file is written.
const SAVE_DELAY: Duration = Duration::from_millis(400);

struct WindowLayout {
    layout: Layout,
    dir: PathBuf,
    /// The write that is waiting for the changes to stop.
    saving: Option<Task<()>>,
    /// Whether there is a change the file does not have yet.
    unsaved: bool,
}

impl Global for WindowLayout {}

/// Takes up the layout read at launch, and sees that the last change is written before
/// the app quits.
pub fn init(layout: Layout, cx: &mut App) {
    let dir = Session::global(cx).data_dir.clone();
    cx.set_global(WindowLayout {
        layout,
        dir,
        saving: None,
        unsaved: false,
    });
    cx.on_app_quit(|cx| {
        let state = cx.global_mut::<WindowLayout>();
        // The waiting write is given up for one made now.
        state.saving = None;
        let unsaved = std::mem::take(&mut state.unsaved);
        let (layout, dir) = (state.layout, state.dir.clone());
        let writing = unsaved.then(|| cx.background_spawn(async move { write(layout, dir) }));
        async move {
            if let Some(writing) = writing {
                writing.await;
            }
        }
    })
    .detach();
}

fn write(layout: Layout, dir: PathBuf) {
    if let Err(error) = layout.save(&dir) {
        eprintln!("russmd: {error}");
    }
}

/// The layout as it is now.
pub fn get(cx: &App) -> Layout {
    cx.try_global::<WindowLayout>()
        .map(|state| state.layout)
        .unwrap_or_default()
}

/// Changes the layout. If anything is different the file is written shortly, the menu
/// bar names its items for the new state, and every window is drawn again.
pub fn change(cx: &mut App, change: impl FnOnce(&mut Layout)) {
    let Some(state) = cx.try_global::<WindowLayout>() else {
        return;
    };
    let before = state.layout;
    let mut after = before;
    change(&mut after);
    if after == before {
        return;
    }
    let dir = state.dir.clone();
    let saving = cx.spawn(async move |cx| {
        cx.background_executor().timer(SAVE_DELAY).await;
        // Whatever the layout is by now is what is written.
        let layout = cx.update(|cx| {
            let state = cx.global_mut::<WindowLayout>();
            state.unsaved = false;
            state.layout
        });
        cx.background_spawn(async move { write(layout, dir) }).await;
    });
    let state = cx.global_mut::<WindowLayout>();
    state.layout = after;
    state.unsaved = true;
    state.saving = Some(saving);
    if (after.sidebar, after.list, after.note_info)
        != (before.sidebar, before.list, before.note_info)
    {
        menu_bar::refresh(cx);
    }
    // A window that has only moved draws itself; one whose columns changed is told to.
    if (Layout {
        frame: None,
        ..after
    }) != (Layout {
        frame: None,
        ..before
    }) {
        cx.refresh_windows();
    }
}

/// Where to open the main window: the remembered place, if it can still be seen on one
/// of the displays there are now.
pub fn remembered_bounds(least: (f32, f32), cx: &App) -> Option<Bounds<Pixels>> {
    bounds_on_show(get(cx).frame?, least, cx)
}

/// `frame` as a window's bounds, if a window there can still be seen on one of the
/// displays there are now.
pub fn bounds_on_show(frame: Frame, least: (f32, f32), cx: &App) -> Option<Bounds<Pixels>> {
    let displays: Vec<Frame> = cx
        .displays()
        .iter()
        .map(|display| frame_of(display.bounds()))
        .collect();
    frame.is_shown_on(&displays, least).then(|| {
        Bounds::new(
            point(px(frame.x), px(frame.y)),
            gpui_kit::size(px(frame.width), px(frame.height)),
        )
    })
}

/// Where a window is, to be remembered. A full-screen or zoomed window is where it would
/// go back to.
pub fn window_frame(window: &Window) -> Frame {
    frame_of(match window.window_bounds() {
        WindowBounds::Windowed(bounds)
        | WindowBounds::Maximized(bounds)
        | WindowBounds::Fullscreen(bounds) => bounds,
    })
}

/// The main window was moved or resized. A full-screen or zoomed window is not
/// remembered as such: the place it would go back to is.
pub fn window_moved(window: &Window, cx: &mut App) {
    let now = window_frame(window);
    change(cx, |layout| layout.frame = Some(now));
}

fn frame_of(bounds: Bounds<Pixels>) -> Frame {
    Frame {
        x: f32::from(bounds.origin.x),
        y: f32::from(bounds.origin.y),
        width: f32::from(bounds.size.width),
        height: f32::from(bounds.size.height),
    }
}

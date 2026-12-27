//! The files from outside the notes folder that Open Recent offers, and the windows that
//! are open on them, which come back at the next launch (the plan, section 3.35).
//!
//! `core::recent` is what is kept, in `outside.json` in the app's data folder. The terminal
//! version opens such files too, so the running app's copy is held by [`shared`].

use std::path::{Path, PathBuf};

use gpui_kit::{App, AppContext, Global, Task};
use russmd_core::layout::Frame;
use russmd_core::recent::{OpenWindow, Recent, View, is_away};
use russmd_core::vault;

use crate::main_window;
use crate::menu_bar;
use crate::note_window;
use crate::session::Session;
use crate::shared;

/// The app is quitting. Its windows go, and that is not the user closing them.
struct Quitting(bool);

impl Global for Quitting {}

/// Takes up what was read at launch, and sees that what each window shows is kept as the app
/// quits.
pub fn init(recent: Recent, cx: &mut App) {
    cx.set_global(Quitting(false));
    // Registered before there is any window, so that it looks at them first, and before the
    // file is written for the last time.
    cx.on_app_quit(|cx| {
        // What each window shows is looked at once, now: scrolling tells nobody.
        for (path, workspace) in note_window::files(cx) {
            if let Some(view) = workspace.read(cx).file_view(cx) {
                showing(&path, view, cx);
            }
        }
        cx.set_global(Quitting(true));
        async {}
    })
    .detach();
    shared::init(recent, cx);
}

/// Changes what is kept. `change` says whether it changed anything; if it did, the file
/// is written shortly. Returns what `change` said.
fn change(cx: &mut App, change: impl FnOnce(&mut Recent) -> bool) -> bool {
    if cx
        .try_global::<Quitting>()
        .is_none_or(|quitting| quitting.0)
    {
        return false;
    }
    shared::change(cx, change)
}

/// The files Open Recent offers, the latest first.
pub fn files(cx: &App) -> Vec<PathBuf> {
    shared::get::<Recent>(cx)
        .map(|recent| recent.files().to_vec())
        .unwrap_or_default()
}

/// The user has opened this file.
pub fn opened(path: &Path, cx: &mut App) {
    if change(cx, |recent| recent.opened(path)) {
        menu_bar::refresh(cx);
    }
}

/// There is nothing at this path: it is not offered again.
pub fn forget(path: &Path, cx: &mut App) {
    if change(cx, |recent| recent.forget(path)) {
        menu_bar::refresh(cx);
    }
}

/// Clear Menu.
pub fn clear(cx: &mut App) {
    if change(cx, Recent::clear) {
        menu_bar::refresh(cx);
    }
}

/// There is a window on this file, and this is where it is.
pub fn window_at(path: &Path, frame: Frame, cx: &mut App) {
    change(cx, |recent| recent.window_at(path, Some(frame)));
}

/// What the window on this file is showing.
fn showing(path: &Path, view: View, cx: &mut App) {
    change(cx, |recent| recent.showing(path, view));
}

/// What is remembered of a window on this file.
pub fn remembered(path: &Path, cx: &App) -> Option<OpenWindow> {
    shared::get::<Recent>(cx)?.remembered(path).cloned()
}

/// The window on this file has been closed.
pub fn window_closed(path: &Path, cx: &mut App) {
    change(cx, |recent| recent.window_closed(path));
}

/// The window on this file has come to the front, or with `None` another of the app's.
pub fn brought_forward(path: Option<&Path>, cx: &mut App) {
    change(cx, |recent| recent.brought_forward(path));
}

/// What has become of the file of a window from the last run.
enum Found {
    Outside,
    /// On a drive that is not connected.
    Away,
    /// Deleted or moved, or in the notes folder that is chosen now, where it is a note.
    Gone,
}

/// Opens again the windows that were open when the app was last quit, each where it was,
/// and leaves in front what was in front. The job is done when they are open.
///
/// Called as the app starts, before any window can say it has come to the front.
pub fn reopen(cx: &mut App) -> Task<()> {
    let Some(root) = Session::global(cx).notes_folder().map(PathBuf::from) else {
        return Task::ready(());
    };
    let Some((windows, in_front)) =
        shared::get::<Recent>(cx).map(|recent| (recent.windows().to_vec(), recent.in_front()))
    else {
        return Task::ready(());
    };
    if windows.is_empty() {
        return Task::ready(());
    }
    let notes = root.clone();
    let looked = cx.background_spawn(async move {
        windows
            .into_iter()
            .map(|open| {
                let found = if is_away(&open.path) {
                    Found::Away
                } else if open.path.is_file() && vault::inside(&notes, &open.path).is_none() {
                    Found::Outside
                } else {
                    Found::Gone
                };
                (open, found)
            })
            .collect::<Vec<_>>()
    });
    cx.spawn(async move |cx| {
        let looked = looked.await;
        let (opening, last) = cx.update(|cx| {
            let mut opening = Vec::new();
            let mut last = None;
            for (open, found) in looked {
                match found {
                    Found::Outside => {
                        let path = open.path.clone();
                        last = Some(path.clone());
                        opening.push(note_window::open_file(root.clone(), path, Some(open), cx));
                    }
                    // It stays remembered, for when the drive is there.
                    Found::Away => {}
                    Found::Gone => window_closed(&open.path, cx),
                }
            }
            (opening, last)
        });
        for window in opening {
            window.await;
        }
        cx.update(|cx| match last {
            Some(last) if in_front => note_window::show(&last, cx),
            Some(_) => main_window::show(cx),
            None => {}
        });
    })
}

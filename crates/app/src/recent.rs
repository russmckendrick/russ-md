//! The files from outside the notes folder that Open Recent offers, and the windows that
//! are open on them, which come back at the next launch (the plan, section 3.35).
//!
//! `core::recent` is what is kept; this is the running app's copy. A change is written to
//! `outside.json` in the app's data folder a moment later, off the main thread.

use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::{App, AppContext, Global, Task};
use russmd_core::layout::Frame;
use russmd_core::recent::{OpenWindow, Recent, View, is_away};
use russmd_core::vault;

use crate::main_window;
use crate::menu_bar;
use crate::note_window;
use crate::session::Session;

/// How long after the last change the file is written.
const SAVE_DELAY: Duration = Duration::from_millis(200);

struct Store {
    recent: Recent,
    dir: PathBuf,
    /// The write that is waiting for the changes to stop.
    saving: Option<Task<()>>,
    /// Whether there is a change the file does not have yet.
    unsaved: bool,
    /// The app is quitting. Its windows go, and that is not the user closing them.
    quitting: bool,
}

impl Global for Store {}

/// Takes up what was read at launch, and sees that the last change is written before the
/// app quits.
pub fn init(recent: Recent, cx: &mut App) {
    let dir = Session::global(cx).data_dir.clone();
    cx.set_global(Store {
        recent,
        dir,
        saving: None,
        unsaved: false,
        quitting: false,
    });
    // Registered before there is any window, so that it looks at them first.
    cx.on_app_quit(|cx| {
        // What each window shows is looked at once, now: scrolling tells nobody.
        for (path, workspace) in note_window::files(cx) {
            if let Some(view) = workspace.read(cx).file_view(cx) {
                showing(&path, view, cx);
            }
        }
        let state = cx.global_mut::<Store>();
        state.quitting = true;
        // The waiting write is given up for one made now.
        state.saving = None;
        let unsaved = std::mem::take(&mut state.unsaved);
        let (recent, dir) = (state.recent.clone(), state.dir.clone());
        let writing = unsaved.then(|| cx.background_spawn(async move { write(recent, dir) }));
        async move {
            if let Some(writing) = writing {
                writing.await;
            }
        }
    })
    .detach();
}

fn write(recent: Recent, dir: PathBuf) {
    if let Err(error) = recent.save(&dir) {
        eprintln!("russmd: {error}");
    }
}

/// Changes what is kept. `change` says whether it changed anything; if it did, the file
/// is written shortly. Returns what `change` said.
fn change(cx: &mut App, change: impl FnOnce(&mut Recent) -> bool) -> bool {
    if !cx.has_global::<Store>() {
        return false;
    }
    let state = cx.global_mut::<Store>();
    if state.quitting || !change(&mut state.recent) {
        return false;
    }
    state.unsaved = true;
    let saving = cx.spawn(async move |cx| {
        cx.background_executor().timer(SAVE_DELAY).await;
        let (recent, dir) = cx.update_global::<Store, _>(|state, _| {
            state.unsaved = false;
            (state.recent.clone(), state.dir.clone())
        });
        cx.background_spawn(async move { write(recent, dir) }).await;
    });
    cx.global_mut::<Store>().saving = Some(saving);
    true
}

/// The files Open Recent offers, the latest first.
pub fn files(cx: &App) -> Vec<PathBuf> {
    cx.try_global::<Store>()
        .map(|state| state.recent.files().to_vec())
        .unwrap_or_default()
}

/// Each file with what the menu calls it: its name, and its folder too where another has
/// the same name.
pub fn labelled(files: &[PathBuf], home: &Path) -> Vec<(String, PathBuf)> {
    let name = |path: &Path| {
        path.file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string())
    };
    files
        .iter()
        .map(|path| {
            let own = name(path);
            let shared = files
                .iter()
                .any(|other| other != path && name(other) == own);
            let label = if shared {
                format!("{own} — {}", folder_shown(path, home))
            } else {
                own
            };
            (label, path.clone())
        })
        .collect()
}

/// The folder a file is in, with the home folder written `~`.
pub fn folder_shown(path: &Path, home: &Path) -> String {
    let folder = path.parent().unwrap_or(path);
    match folder.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => folder.display().to_string(),
    }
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
    cx.try_global::<Store>()?.recent.remembered(path).cloned()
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
    let Some((windows, in_front)) = cx
        .try_global::<Store>()
        .map(|state| (state.recent.windows().to_vec(), state.recent.in_front()))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_with_one_name_are_told_apart_by_their_folders() {
        let files = [
            PathBuf::from("/Users/me/Code/app/README.md"),
            PathBuf::from("/tmp/README.md"),
            PathBuf::from("/Users/me/notes.md"),
        ];
        let labels: Vec<String> = labelled(&files, Path::new("/Users/me"))
            .into_iter()
            .map(|(label, _)| label)
            .collect();
        assert_eq!(
            labels,
            ["README.md — ~/Code/app", "README.md — /tmp", "notes.md"]
        );
    }
}

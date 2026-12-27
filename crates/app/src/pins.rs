//! The pinned notes as the running app holds them (the plan, section 3.1).
//!
//! `core::pins` is what is kept and how a pin follows its note; the copy the note list draws
//! from is one of [`shared`]'s, which writes `pins.json` in the app's data folder.

use std::path::Path;

use gpui_kit::{App, Global};
use russmd_core::pins::Pins;

use crate::{menu_bar, shared};

/// Whether the note on the sheet is pinned, which the File menu names its item for.
#[derive(Default)]
struct OpenPinned(bool);

impl Global for OpenPinned {}

/// Reads the pins as they are now.
pub fn with<T>(cx: &App, read: impl FnOnce(&Pins) -> T) -> T {
    match shared::get::<Pins>(cx) {
        Some(pins) => read(pins),
        None => read(&Pins::default()),
    }
}

/// Whether the note at `note` in the notes folder `root` is pinned.
pub fn is_pinned(root: &Path, note: &Path, cx: &App) -> bool {
    with(cx, |pins| pins.is_pinned(root, note))
}

/// Changes the pins. `change` says whether it changed anything; if it did, the file is
/// written shortly. Returns what `change` said.
pub fn change(cx: &mut App, change: impl FnOnce(&mut Pins) -> bool) -> bool {
    shared::change(cx, change)
}

/// Whether the File menu's item should offer to unpin: the note on the sheet is pinned.
pub fn open_pinned(cx: &App) -> bool {
    cx.try_global::<OpenPinned>().is_some_and(|open| open.0)
}

/// Told by the main window whether the note on its sheet is pinned, so that the menu bar
/// can name its item for it.
pub fn show_open(pinned: bool, cx: &mut App) {
    if open_pinned(cx) != pinned {
        cx.set_global(OpenPinned(pinned));
        menu_bar::refresh(cx);
    }
}

/// Carries a pin with a note renamed as the app quits, when there is no app left to hold
/// it: the file is read, changed and written where the caller is, off the main thread.
pub fn note_moved_at_exit(dir: &Path, root: &Path, from: &Path, to: &Path) {
    let moved = russmd_core::shared::change::<Pins>(dir, |pins| pins.note_moved(root, from, to));
    if let Err(error) = moved {
        eprintln!("russmd: {error}");
    }
}

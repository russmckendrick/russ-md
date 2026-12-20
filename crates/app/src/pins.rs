//! The pinned notes as the running app holds them (the plan, section 3.1).
//!
//! `core::pins` is what is kept and how a pin follows its note; this is the copy the
//! note list draws from. Every change goes through [`change`], which writes `pins.json`
//! in the app's data folder a moment later, off the main thread.

use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::{App, AppContext, Global, Task};
use russmd_core::pins::Pins;

use crate::menu_bar;
use crate::session::Session;

/// How long after the last change the file is written.
const SAVE_DELAY: Duration = Duration::from_millis(200);

struct PinStore {
    pins: Pins,
    dir: PathBuf,
    /// The write that is waiting for the changes to stop.
    saving: Option<Task<()>>,
    /// Whether there is a change the file does not have yet.
    unsaved: bool,
    /// Whether the note on the sheet is pinned, which the File menu names its item for.
    open_pinned: bool,
}

impl Global for PinStore {}

/// Takes up the pins read at launch, and sees that the last change is written before
/// the app quits.
pub fn init(pins: Pins, cx: &mut App) {
    let dir = Session::global(cx).data_dir.clone();
    cx.set_global(PinStore {
        pins,
        dir,
        saving: None,
        unsaved: false,
        open_pinned: false,
    });
    cx.on_app_quit(|cx| {
        let state = cx.global_mut::<PinStore>();
        // The waiting write is given up for one made now.
        state.saving = None;
        let unsaved = std::mem::take(&mut state.unsaved);
        let (pins, dir) = (state.pins.clone(), state.dir.clone());
        let writing = unsaved.then(|| cx.background_spawn(async move { write(pins, dir) }));
        async move {
            if let Some(writing) = writing {
                writing.await;
            }
        }
    })
    .detach();
}

fn write(pins: Pins, dir: PathBuf) {
    if let Err(error) = pins.save(&dir) {
        eprintln!("russmd: {error}");
    }
}

/// Reads the pins as they are now.
pub fn with<T>(cx: &App, read: impl FnOnce(&Pins) -> T) -> T {
    match cx.try_global::<PinStore>() {
        Some(state) => read(&state.pins),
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
    if !cx.has_global::<PinStore>() {
        return false;
    }
    let state = cx.global_mut::<PinStore>();
    if !change(&mut state.pins) {
        return false;
    }
    let dir = state.dir.clone();
    let saving = cx.spawn(async move |cx| {
        cx.background_executor().timer(SAVE_DELAY).await;
        // Whatever the pins are by now is what is written.
        let pins = cx.update(|cx| {
            let state = cx.global_mut::<PinStore>();
            state.unsaved = false;
            state.pins.clone()
        });
        cx.background_spawn(async move { write(pins, dir) }).await;
    });
    let state = cx.global_mut::<PinStore>();
    state.unsaved = true;
    state.saving = Some(saving);
    true
}

/// Whether the File menu's item should offer to unpin: the note on the sheet is pinned.
pub fn open_pinned(cx: &App) -> bool {
    cx.try_global::<PinStore>()
        .is_some_and(|state| state.open_pinned)
}

/// Told by the main window whether the note on its sheet is pinned, so that the menu bar
/// can name its item for it.
pub fn show_open(pinned: bool, cx: &mut App) {
    if !cx.has_global::<PinStore>() {
        return;
    }
    let state = cx.global_mut::<PinStore>();
    if state.open_pinned != pinned {
        state.open_pinned = pinned;
        menu_bar::refresh(cx);
    }
}

/// Carries a pin with a note renamed as the app quits, when there is no app left to hold
/// it: the file is read, changed and written where the caller is, off the main thread.
pub fn note_moved_at_exit(dir: &Path, root: &Path, from: &Path, to: &Path) {
    let moved = Pins::load(dir).and_then(|mut pins| {
        if pins.note_moved(root, from, to) {
            pins.save(dir)?;
        }
        Ok(())
    });
    if let Err(error) = moved {
        eprintln!("russmd: {error}");
    }
}

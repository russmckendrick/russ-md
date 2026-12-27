//! What the app keeps in its data folder beside the terminal version, which writes the same
//! files (the plan, section 3.30): the pinned notes, what folders have been given, what is
//! folded, which links are dead and which files have been opened from outside the notes. The
//! settings are [`Session`]'s, and are taken in here too.
//!
//! The app draws from a copy in memory. A change is made in the copy at once and written a
//! moment later, off the main thread, by `core::shared`, which puts in the file only what
//! was changed here. The files are watched, and so is the Trash, so that what the terminal
//! version does to them shows as it does when it is done here.

use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::{App, AppContext, Global, Task};
use russmd_core::deleted::Trash;
use russmd_core::folders::Folders;
use russmd_core::folds::Folds;
use russmd_core::pins::Pins;
use russmd_core::reach::Checks;
use russmd_core::recent::Recent;
use russmd_core::settings::{self, Settings};
use russmd_core::shared::{self, Held, State};
use russmd_core::watch;

use crate::session::Session;
use crate::{menu_bar, note_window};

/// How long after the last change the file is written.
const SAVE_DELAY: Duration = Duration::from_millis(200);
/// How long the files have to be quiet before they are read again. A save is several events.
const SETTLE: Duration = Duration::from_millis(100);

/// One of the files, as the running app has it.
struct Store<T> {
    now: T,
    held: Held<T>,
    dir: PathBuf,
    /// The write that is waiting for the changes to stop, or is being done.
    saving: Option<Task<()>>,
    /// Whether there is a change the file does not have yet.
    unsaved: bool,
    /// Whether the file is being written, which says itself what is in it then.
    writing: bool,
}

impl<T: State + Send + 'static> Global for Store<T> {}

/// Takes up what was read at launch, and sees that the last change is written before the
/// app quits.
pub fn init<T: State + Send + 'static>(now: T, cx: &mut App) {
    let dir = Session::global(cx).data_dir.clone();
    cx.set_global(Store {
        held: Held::new(now.clone()),
        now,
        dir,
        saving: None,
        unsaved: false,
        writing: false,
    });
    cx.on_app_quit(|cx| {
        let store = cx.global_mut::<Store<T>>();
        let saving = store.saving.take();
        // A write that is waiting is given up for one made now. One that is being done is
        // waited for.
        let last = std::mem::take(&mut store.unsaved).then(|| {
            (
                store.dir.clone(),
                store.held.known().clone(),
                store.now.clone(),
            )
        });
        let writing = last.map(|(dir, known, now)| {
            cx.background_spawn(async move {
                if let Err(error) = shared::save(&dir, &known, &now) {
                    eprintln!("russmd: {error}");
                }
            })
        });
        async move {
            match (writing, saving) {
                (Some(writing), _) | (None, Some(writing)) => writing.await,
                (None, None) => {}
            }
        }
    })
    .detach();
}

/// What there is now. `None` before the app has taken it up, as in a test.
pub fn get<T: State + Send + 'static>(cx: &App) -> Option<&T> {
    cx.try_global::<Store<T>>().map(|store| &store.now)
}

/// Makes a change. `change` says whether it changed anything; if it did, the file is
/// written shortly. Gives back what `change` said.
pub fn change<T: State + Send + 'static>(
    cx: &mut App,
    change: impl FnOnce(&mut T) -> bool,
) -> bool {
    if !cx.has_global::<Store<T>>() || !change(&mut cx.global_mut::<Store<T>>().now) {
        return false;
    }
    let before = cx.global_mut::<Store<T>>().saving.take();
    let saving = cx.spawn(async move |cx| {
        cx.background_executor().timer(SAVE_DELAY).await;
        // One at a time, so that each knows what the last one left in the file.
        if let Some(before) = before {
            before.await;
        }
        let next = cx.update(|cx| {
            let store = cx.global_mut::<Store<T>>();
            // The one before may have written this change too.
            std::mem::take(&mut store.unsaved).then(|| {
                store.writing = true;
                (
                    store.dir.clone(),
                    store.held.known().clone(),
                    store.now.clone(),
                )
            })
        });
        let Some((dir, known, sent)) = next else {
            return;
        };
        let (saved, sent) = cx
            .background_spawn(async move { (shared::save(&dir, &known, &sent), sent) })
            .await;
        cx.update(|cx| {
            let store = cx.global_mut::<Store<T>>();
            store.writing = false;
            match saved {
                Ok(holds) => {
                    if store.held.saved(&mut store.now, &sent, holds) {
                        show(cx);
                    }
                }
                Err(error) => eprintln!("russmd: {error}"),
            }
        });
    });
    let store = cx.global_mut::<Store<T>>();
    store.unsaved = true;
    store.saving = Some(saving);
    true
}

/// Another program changed one of the files: the windows are drawn again, and the list,
/// which has the pinned notes first, is put in order. Open Recent is in the menu bar.
fn show(cx: &mut App) {
    menu_bar::refresh(cx);
    note_window::tell_main(cx, |main, _, cx| main.pins_changed(cx));
    cx.refresh_windows();
}

/// The files as they are on the disk. One that cannot be read is left as it is here.
struct Read {
    settings: Option<Settings>,
    pins: Option<Pins>,
    folders: Option<Folders>,
    folds: Option<Folds>,
    checks: Option<Checks>,
    recent: Option<Recent>,
}

/// Takes in what another program writes to the files, for as long as the app runs.
pub fn watch(cx: &mut App) {
    let dir = Session::global(cx).data_dir.clone();
    cx.spawn(async move |cx| {
        let (changed, changes) = async_channel::unbounded::<()>();
        let watched = dir.clone();
        let watcher = cx
            .background_spawn(async move {
                let files = [
                    settings::file(&watched),
                    Pins::file(&watched),
                    Folders::file(&watched),
                    Folds::file(&watched),
                    Checks::file(&watched),
                    Recent::file(&watched),
                ];
                // A first launch has no folder yet.
                let _ = std::fs::create_dir_all(&watched);
                watch::watch_files(&watched, &files, move || {
                    let _ = changed.try_send(());
                })
            })
            .await;
        let _watcher = match watcher {
            Ok(watcher) => watcher,
            Err(error) => {
                eprintln!("russmd: {error}");
                return;
            }
        };
        while changes.recv().await.is_ok() {
            loop {
                cx.background_executor().timer(SETTLE).await;
                while changes.try_recv().is_ok() {}
                let from = dir.clone();
                let read = cx
                    .background_spawn(async move {
                        Read {
                            settings: Settings::load(&from).ok(),
                            pins: Pins::load(&from).ok(),
                            folders: Folders::load(&from).ok(),
                            folds: Folds::load(&from).ok(),
                            checks: Checks::load(&from).ok(),
                            recent: Recent::load(&from).ok(),
                        }
                    })
                    .await;
                if cx.update(|cx| take_in(read, cx)) {
                    break;
                }
            }
        }
    })
    .detach();
}

/// Has the Trash read again when another program deletes something, or puts it back.
pub fn watch_trash(cx: &mut App) {
    let trash = Trash::new(&Session::global(cx).data_dir);
    cx.spawn(async move |cx| {
        let (changed, changes) = async_channel::unbounded::<()>();
        let watcher = cx
            .background_spawn(async move {
                // Nothing has been deleted yet on a first launch.
                let _ = std::fs::create_dir_all(trash.dir());
                watch::watch(trash.dir(), move || {
                    let _ = changed.try_send(());
                })
            })
            .await;
        let _watcher = match watcher {
            Ok(watcher) => watcher,
            Err(error) => {
                eprintln!("russmd: {error}");
                return;
            }
        };
        while changes.recv().await.is_ok() {
            cx.background_executor().timer(SETTLE).await;
            while changes.try_recv().is_ok() {}
            cx.update(|cx| note_window::tell_main(cx, |main, _, cx| main.load_trash(cx)));
        }
    })
    .detach();
}

/// Says whether it was done. It is not while one of the files is being written from here.
fn take_in(read: Read, cx: &mut App) -> bool {
    fn is_writing<T: State + Send + 'static>(cx: &App) -> bool {
        cx.try_global::<Store<T>>()
            .is_some_and(|store| store.writing)
    }
    fn found<T: State + Send + 'static>(holds: Option<T>, cx: &mut App) -> bool {
        let (Some(holds), true) = (holds, cx.has_global::<Store<T>>()) else {
            return false;
        };
        let store = cx.global_mut::<Store<T>>();
        store.held.found(&mut store.now, holds)
    }
    if Session::is_saving(cx)
        || is_writing::<Pins>(cx)
        || is_writing::<Folders>(cx)
        || is_writing::<Folds>(cx)
        || is_writing::<Checks>(cx)
        || is_writing::<Recent>(cx)
    {
        return false;
    }
    if let Some(settings) = read.settings {
        Session::found(settings, cx);
    }
    let new = [
        found(read.pins, cx),
        found(read.folders, cx),
        found(read.folds, cx),
        found(read.checks, cx),
        found(read.recent, cx),
    ];
    if new.contains(&true) {
        show(cx);
    }
    true
}

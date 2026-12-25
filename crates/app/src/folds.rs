//! The folded headings as the running app holds them (the plan, section 3.7).
//!
//! `core::folds` is what is kept and how it follows a note; this is the copy the note is
//! drawn from. Every change goes through [`change`], which writes `folds.json` in the app's
//! data folder a moment later, off the main thread.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::{App, AppContext, Global, Task};
use russmd_core::folds::{Folded, Folds};

use crate::session::Session;

/// How long after the last change the file is written.
const SAVE_DELAY: Duration = Duration::from_millis(200);

struct FoldStore {
    folds: Folds,
    dir: PathBuf,
    /// The write that is waiting for the changes to stop.
    saving: Option<Task<()>>,
    /// Whether there is a change the file does not have yet.
    unsaved: bool,
}

impl Global for FoldStore {}

/// Takes up what was read at launch, and sees that the last change is written before the
/// app quits.
pub fn init(folds: Folds, cx: &mut App) {
    let dir = Session::global(cx).data_dir.clone();
    cx.set_global(FoldStore {
        folds,
        dir,
        saving: None,
        unsaved: false,
    });
    cx.on_app_quit(|cx| {
        let store = cx.global_mut::<FoldStore>();
        // The waiting write is given up for one made now.
        store.saving = None;
        let unsaved = std::mem::take(&mut store.unsaved);
        let (folds, dir) = (store.folds.clone(), store.dir.clone());
        let writing = unsaved.then(|| cx.background_spawn(async move { write(folds, dir) }));
        async move {
            if let Some(writing) = writing {
                writing.await;
            }
        }
    })
    .detach();
}

fn write(folds: Folds, dir: PathBuf) {
    if let Err(error) = folds.save(&dir) {
        eprintln!("russmd: {error}");
    }
}

/// What is folded in the note at `note` in the notes folder `root`.
pub fn of(root: &Path, note: &Path, cx: &App) -> BTreeSet<Folded> {
    cx.try_global::<FoldStore>()
        .map(|store| store.folds.of(root, note))
        .unwrap_or_default()
}

/// Changes what is folded. `change` says whether it changed anything; if it did, the file
/// is written shortly.
pub fn change(cx: &mut App, change: impl FnOnce(&mut Folds) -> bool) -> bool {
    if !cx.has_global::<FoldStore>() || !change(&mut cx.global_mut::<FoldStore>().folds) {
        return false;
    }
    let saving = cx.spawn(async move |cx| {
        cx.background_executor().timer(SAVE_DELAY).await;
        let (folds, dir) = cx.update(|cx| {
            let store = cx.global_mut::<FoldStore>();
            store.unsaved = false;
            (store.folds.clone(), store.dir.clone())
        });
        cx.background_spawn(async move { write(folds, dir) }).await;
    });
    let store = cx.global_mut::<FoldStore>();
    store.unsaved = true;
    store.saving = Some(saving);
    true
}

/// Follows a note renamed as the app quits, when there is no app left to hold this: the
/// file is read, changed and written where the caller is, off the main thread.
pub fn moved_at_exit(dir: &Path, root: &Path, from: &Path, to: &Path) {
    let moved = Folds::load(dir).and_then(|mut folds| {
        if folds.moved(root, from, to) {
            folds.save(dir)?;
        }
        Ok(())
    });
    if let Err(error) = moved {
        eprintln!("russmd: {error}");
    }
}

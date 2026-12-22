//! The folders' icons and descriptions as the running app holds them (the plan, section
//! 3.22).
//!
//! `core::folders` is what is kept and how it follows a folder; this is the copy the
//! sidebar draws from. Every change goes through [`change`], which writes `folders.json`
//! in the app's data folder a moment later, off the main thread.

use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::{App, AppContext, Global, Task};
use russmd_core::folders::{Details, Folders};

use crate::session::Session;

/// How long after the last change the file is written.
const SAVE_DELAY: Duration = Duration::from_millis(200);

struct FolderStore {
    folders: Folders,
    dir: PathBuf,
    /// The write that is waiting for the changes to stop.
    saving: Option<Task<()>>,
    /// Whether there is a change the file does not have yet.
    unsaved: bool,
}

impl Global for FolderStore {}

/// Takes up what was read at launch, and sees that the last change is written before the
/// app quits.
pub fn init(folders: Folders, cx: &mut App) {
    let dir = Session::global(cx).data_dir.clone();
    cx.set_global(FolderStore {
        folders,
        dir,
        saving: None,
        unsaved: false,
    });
    cx.on_app_quit(|cx| {
        let state = cx.global_mut::<FolderStore>();
        // The waiting write is given up for one made now.
        state.saving = None;
        let unsaved = std::mem::take(&mut state.unsaved);
        let (folders, dir) = (state.folders.clone(), state.dir.clone());
        let writing = unsaved.then(|| cx.background_spawn(async move { write(folders, dir) }));
        async move {
            if let Some(writing) = writing {
                writing.await;
            }
        }
    })
    .detach();
}

fn write(folders: Folders, dir: PathBuf) {
    if let Err(error) = folders.save(&dir) {
        eprintln!("russmd: {error}");
    }
}

/// What is said about the folder at `folder` in the notes folder `root`.
pub fn get<'a>(root: &Path, folder: &Path, cx: &'a App) -> Option<&'a Details> {
    cx.try_global::<FolderStore>()?.folders.get(root, folder)
}

/// Makes a change. `change` says whether it changed anything; if it did, the file is
/// written shortly.
pub fn change(cx: &mut App, change: impl FnOnce(&mut Folders) -> bool) {
    if !cx.has_global::<FolderStore>() {
        return;
    }
    if !change(&mut cx.global_mut::<FolderStore>().folders) {
        return;
    }
    let saving = cx.spawn(async move |cx| {
        cx.background_executor().timer(SAVE_DELAY).await;
        // Whatever there is by now is what is written.
        let (folders, dir) = cx.update(|cx| {
            let state = cx.global_mut::<FolderStore>();
            state.unsaved = false;
            (state.folders.clone(), state.dir.clone())
        });
        cx.background_spawn(async move { write(folders, dir) })
            .await;
    });
    let state = cx.global_mut::<FolderStore>();
    state.unsaved = true;
    state.saving = Some(saving);
}

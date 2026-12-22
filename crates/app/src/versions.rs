//! Earlier versions of notes, as the app keeps them (the plan, section 3.25).
//!
//! `core::history` does the keeping. This holds the one [`History`] that every window and
//! every background job of a notes folder shares, so that each knows what the others have
//! written, and clears out what is old enough to go.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::{App, AppContext, Global};
use russmd_core::deleted::Trash;
use russmd_core::history::History;

use crate::notices::{self, Answer, Level};
use crate::session::Session;

/// How often old versions are cleared out while the app runs. They are at launch too.
const CLEAR_EVERY: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Default)]
struct Histories(HashMap<PathBuf, History>);

impl Global for Histories {}

/// What Settings says of the history of the notes folder in use. The windows look at it
/// for when the history was cleared, too.
#[derive(Default)]
pub struct Kept {
    /// How many bytes the versions take on the disk, once that is known.
    pub size: Option<u64>,
    /// How many times every version has been deleted while the app has been running.
    pub cleared: usize,
}

impl Global for Kept {}

/// The history of the notes in `root`, as the settings are now.
pub fn of(root: &Path, cx: &mut App) -> History {
    let session = Session::global(cx);
    let (on, clock) = (session.settings.keep_history, session.clock);
    let data_dir = session.data_dir.clone();
    cx.default_global::<Histories>()
        .0
        .entry(root.to_path_buf())
        .or_insert_with(|| History::new(&data_dir, root).with_clock(clock))
        .clone()
        .keeping(on)
}

/// Clears out old versions now and once a day from now on, off the main thread.
pub fn init(cx: &mut App) {
    cx.spawn(async move |cx| {
        loop {
            cx.update(thin);
            cx.background_executor().timer(CLEAR_EVERY).await;
        }
    })
    .detach();
}

/// Deletes the versions that are old enough to go.
pub fn thin(cx: &mut App) {
    let Some(root) = Session::global(cx).notes_folder().map(Path::to_path_buf) else {
        return;
    };
    let days = Session::global(cx).settings.history_kept_for().days();
    let history = of(&root, cx);
    cx.background_spawn(async move {
        if let Err(error) = history.thin(days) {
            eprintln!("russmd: {error}");
        }
    })
    .detach();
}

/// Finds how much space the versions take, off the main thread.
pub fn measure(cx: &mut App) {
    let Some(root) = Session::global(cx).notes_folder().map(Path::to_path_buf) else {
        cx.default_global::<Kept>().size = None;
        return;
    };
    let history = of(&root, cx);
    let size = cx.background_spawn(async move { history.size() });
    cx.spawn(async move |cx| {
        let size = size.await;
        cx.update(|cx| cx.default_global::<Kept>().size = Some(size));
    })
    .detach();
}

/// Asks whether every version of every note is to go, and deletes them on a yes.
pub fn ask_to_clear(cx: &mut App) {
    let Some(root) = Session::global(cx).notes_folder().map(Path::to_path_buf) else {
        return;
    };
    notices::alert(
        Level::Warning,
        "Clear the history of every note?",
        "Every earlier version of every note in this notes folder is deleted, with those of \
         the notes in the Trash. The notes themselves stay as they are. This can’t be undone.",
        &[Answer::Other("Clear History"), Answer::Cancel("Cancel")],
        cx,
        move |chosen, cx| {
            if chosen == 0 {
                clear(root, cx);
            }
        },
    );
}

fn clear(root: PathBuf, cx: &mut App) {
    let history = of(&root, cx);
    let bin = Trash::new(&Session::global(cx).data_dir);
    let cleared = cx.background_spawn(async move {
        let (entries, _) = bin.list(&root);
        let trashed: Vec<PathBuf> = entries
            .iter()
            .map(|entry| bin.dir().join(&entry.id))
            .collect();
        history.clear(&trashed)
    });
    cx.spawn(async move |cx| {
        let cleared = cleared.await;
        cx.update(|cx| {
            if let Err(error) = cleared {
                notices::alert(
                    Level::Error,
                    "The history could not be cleared",
                    error.to_string(),
                    &[],
                    cx,
                    |_, _| {},
                );
            }
            cx.default_global::<Kept>().cleared += 1;
            measure(cx);
        });
    })
    .detach();
}

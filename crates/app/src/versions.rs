//! Earlier versions of notes, as the app keeps them (the plan, section 3.25).
//!
//! `core::history` does the keeping. This holds the one [`History`] that every window and
//! every background job of a notes folder shares, so that each knows what the others have
//! written, and clears out what is old enough to go.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::{App, AppContext, Global};
use russmd_core::history::History;

use crate::session::Session;

/// How often old versions are cleared out while the app runs. They are at launch too.
const CLEAR_EVERY: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Default)]
struct Histories(HashMap<PathBuf, History>);

impl Global for Histories {}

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

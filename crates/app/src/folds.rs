//! The folded headings as the running app holds them (the plan, section 3.7).
//!
//! `core::folds` is what is kept and how it follows a note; the copy the note is drawn from
//! is one of [`shared`]'s, which writes `folds.json` in the app's data folder.

use std::collections::BTreeSet;
use std::path::Path;

use gpui_kit::App;
use russmd_core::folds::{Folded, Folds};

use crate::shared;

/// What is folded in the note at `note` in the notes folder `root`.
pub fn of(root: &Path, note: &Path, cx: &App) -> BTreeSet<Folded> {
    shared::get::<Folds>(cx)
        .map(|folds| folds.of(root, note))
        .unwrap_or_default()
}

/// Changes what is folded. `change` says whether it changed anything; if it did, the file
/// is written shortly.
pub fn change(cx: &mut App, change: impl FnOnce(&mut Folds) -> bool) -> bool {
    shared::change(cx, change)
}

/// Follows a note renamed as the app quits, when there is no app left to hold this: the
/// file is read, changed and written where the caller is, off the main thread.
pub fn moved_at_exit(dir: &Path, root: &Path, from: &Path, to: &Path) {
    let moved = russmd_core::shared::change::<Folds>(dir, |folds| folds.moved(root, from, to));
    if let Err(error) = moved {
        eprintln!("russmd: {error}");
    }
}

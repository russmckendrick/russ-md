//! The folders' icons and descriptions as the running app holds them (the plan, section
//! 3.22).
//!
//! `core::folders` is what is kept and how it follows a folder; the copy the sidebar draws
//! from is one of [`shared`]'s, which writes `folders.json` in the app's data folder.

use std::path::Path;

use gpui_kit::App;
use russmd_core::folders::{Details, Folders};

use crate::shared;

/// What is said about the folder at `folder` in the notes folder `root`.
pub fn get<'a>(root: &Path, folder: &Path, cx: &'a App) -> Option<&'a Details> {
    shared::get::<Folders>(cx)?.get(root, folder)
}

/// Makes a change. `change` says whether it changed anything; if it did, the file is
/// written shortly.
pub fn change(cx: &mut App, change: impl FnOnce(&mut Folders) -> bool) {
    shared::change(cx, change);
}

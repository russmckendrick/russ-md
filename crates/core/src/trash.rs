//! Moving a file or folder to the macOS Trash, where the user can get it back.
//!
//! Deleting in Russ.MD never removes anything outright (the plan, section 3.5).

use std::io;
use std::path::Path;

use crate::{Error, Result, lang};

/// Moves the file or folder at `path` to the Trash. The system gives it another name
/// there if one of that name is in the Trash already.
#[cfg(target_os = "macos")]
pub fn move_to_trash(path: &Path) -> Result<()> {
    use objc2_foundation::{NSFileManager, NSURL};

    let failed = |detail: String| {
        Error::io(
            lang::doing::to_move_to_the_trash(),
            path,
            io::Error::other(detail),
        )
    };
    let url = if path.is_dir() {
        NSURL::from_directory_path(path)
    } else {
        NSURL::from_file_path(path)
    }
    .ok_or_else(|| failed(lang::common::the_path_cannot_be_given_to().to_owned()))?;
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, None)
        .map_err(|error| failed(error.localizedDescription().to_string()))
}

/// There is no Trash to move to on other systems, and nothing is deleted outright.
#[cfg(not(target_os = "macos"))]
pub fn move_to_trash(path: &Path) -> Result<()> {
    Err(Error::io(
        lang::doing::to_move_to_the_trash(),
        path,
        io::Error::new(
            io::ErrorKind::Unsupported,
            lang::trash::the_trash_is_only_known_on(),
        ),
    ))
}

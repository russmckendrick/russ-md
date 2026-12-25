//! Notes a sync client has not downloaded yet (the plan, section 3.6; the design
//! document, section 8). `russmd_core::cloud` says how one is recognised and why
//! reading it is what fetches it; here the list marks such a note, and the sheet says
//! that it is being downloaded while the read that fetches it is under way.
//!
//! A build with the `driver` feature can be told to treat notes as still in the cloud,
//! because a real one cannot be made for a test and a test build is never pointed at a
//! sync client's folder. `RUSSMD_DRIVER_CLOUD` names the files, separated by `:`; one
//! takes `RUSSMD_DRIVER_CLOUD_DELAY` milliseconds to arrive when it is opened, and is an
//! ordinary note from then on; one also named in `RUSSMD_DRIVER_CLOUD_FAIL` does not
//! arrive, as when the Mac is offline. None of this is in a build without the feature.

use std::path::Path;

use gpui_kit::SharedString;
use russmd_core::library::{self, Library, Places};
use russmd_core::{Error, Result, cloud};

use crate::document::sentence;

/// What the sheet says while a note is being fetched.
pub(super) const FETCHING: &str = "Downloading this note from the cloud…";

/// Reads the notes folder. A note that has not been downloaded is listed and not read.
/// `places` are the folders Settings names.
pub(super) fn scan(root: &Path, places: Places) -> Result<Library> {
    #[cfg(feature = "driver")]
    if pretend::any() {
        return library::scan_with(root, places, &|path, metadata| {
            cloud::is_dataless(metadata) || pretend::in_cloud(path)
        });
    }
    library::scan_with(root, places, &|_, metadata| cloud::is_dataless(metadata))
}

/// Reads a note to show it. For one that has not been downloaded this is the fetch: the
/// read does not come back until the system has the file, or cannot get it. Always
/// called off the main thread.
pub(super) fn read(path: &Path) -> Result<String> {
    #[cfg(feature = "driver")]
    pretend::fetch(path)?;
    library::read_note(path)
}

/// What the sheet says when the read that should have fetched a note failed. The system
/// gives the reason (no connection, as a rule, or the download timing out); the whole
/// error, with the file's path, goes to standard error. Choosing the note again tries
/// again.
pub(super) fn not_fetched(error: &Error) -> SharedString {
    eprintln!("russmd: {error}");
    match error {
        Error::Io { source, .. } => {
            format!("This note could not be downloaded from the cloud. {source}.").into()
        }
        // It arrived, and is not something the app can show.
        other => sentence(other),
    }
}

#[cfg(feature = "driver")]
mod pretend {
    use std::ffi::OsString;
    use std::io;
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;
    use std::time::Duration;

    use russmd_core::{Error, Result};

    /// The notes that have been opened, and so are no longer in the cloud.
    static FETCHED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

    fn named(variable: &str, path: &Path) -> bool {
        let Some(names) = std::env::var_os(variable) else {
            return false;
        };
        let name = path.file_name().map(OsString::from);
        std::env::split_paths(&names).any(|listed| Some(listed.into_os_string()) == name)
    }

    pub fn any() -> bool {
        std::env::var_os("RUSSMD_DRIVER_CLOUD").is_some()
    }

    pub fn in_cloud(path: &Path) -> bool {
        named("RUSSMD_DRIVER_CLOUD", path)
            && FETCHED
                .lock()
                .is_ok_and(|fetched| !fetched.iter().any(|done| done == path))
    }

    pub fn fetch(path: &Path) -> Result<()> {
        if !in_cloud(path) {
            return Ok(());
        }
        let delay = std::env::var("RUSSMD_DRIVER_CLOUD_DELAY")
            .ok()
            .and_then(|delay| delay.parse().ok())
            .unwrap_or(0);
        std::thread::sleep(Duration::from_millis(delay));
        if named("RUSSMD_DRIVER_CLOUD_FAIL", path) {
            // What a read gives when the download does not finish (`ETIMEDOUT`).
            return Err(Error::Io {
                action: "read",
                path: path.to_path_buf(),
                source: io::Error::from_raw_os_error(60),
            });
        }
        if let Ok(mut fetched) = FETCHED.lock() {
            fetched.push(path.to_path_buf());
        }
        Ok(())
    }
}

impl super::Workspace {
    /// Has the notes folder read again, as a change in it would. After a note has been
    /// fetched the sync client may or may not report the file as changed, so the list
    /// is not left to find out by itself.
    pub(super) fn read_folder_again(&self) {
        if let Some(rescan) = &self.rescan {
            let _ = rescan.try_send(());
        }
    }
}

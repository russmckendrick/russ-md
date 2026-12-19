//! Watching the notes folder for changes made outside the app.

use std::path::Path;

use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};

use crate::{Error, Result};

/// A running watch on a folder. Dropping it stops the watch.
pub struct FolderWatcher {
    _watcher: RecommendedWatcher,
}

/// Calls `on_change` whenever something is created, changed, renamed or removed anywhere
/// under `root`.
///
/// The callback runs on the watcher's own thread and says only that something changed.
/// Changes arrive in bursts (a save is several events), so the caller is expected to
/// wait for a pause before rescanning.
pub fn watch(root: &Path, on_change: impl Fn() + Send + 'static) -> Result<FolderWatcher> {
    let failed = |error: notify::Error| Error::Watch {
        path: root.to_path_buf(),
        detail: error.to_string(),
    };
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        match event {
            // Reading a file is not a change.
            Ok(event) if matches!(event.kind, EventKind::Access(_)) => {}
            // An error here usually means events were dropped, so rescan to be safe.
            Ok(_) | Err(_) => on_change(),
        }
    })
    .map_err(failed)?;
    watcher
        .watch(root, RecursiveMode::Recursive)
        .map_err(failed)?;
    Ok(FolderWatcher { _watcher: watcher })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::mpsc;
    use std::time::Duration;

    fn temporary() -> Result<tempfile::TempDir> {
        tempfile::tempdir().map_err(|e| Error::io("create", Path::new("a temporary folder"), e))
    }

    /// Waits for at least one change, then lets the burst finish.
    fn wait_for_change(changes: &mpsc::Receiver<()>) -> bool {
        let seen = changes.recv_timeout(Duration::from_secs(10)).is_ok();
        while changes.recv_timeout(Duration::from_millis(300)).is_ok() {}
        seen
    }

    #[test]
    fn creating_renaming_and_deleting_a_note_are_all_seen() -> Result<()> {
        let dir = temporary()?;
        let sub = dir.path().join("Work");
        fs::create_dir(&sub).map_err(|e| Error::io("create", &sub, e))?;
        let (sender, changes) = mpsc::channel();
        let _watcher = watch(dir.path(), move || {
            let _ = sender.send(());
        })?;
        // FSEvents can report the folder's own creation just after the watch starts.
        while changes.recv_timeout(Duration::from_millis(500)).is_ok() {}

        let first = sub.join("One.md");
        fs::write(&first, "# One\n").map_err(|e| Error::io("write", &first, e))?;
        assert!(wait_for_change(&changes), "a new file in a subfolder");

        let second = sub.join("Two.md");
        fs::rename(&first, &second).map_err(|e| Error::io("rename", &first, e))?;
        assert!(wait_for_change(&changes), "a rename");

        fs::remove_file(&second).map_err(|e| Error::io("remove", &second, e))?;
        assert!(wait_for_change(&changes), "a deletion");
        Ok(())
    }

    #[test]
    fn a_missing_folder_is_reported_with_its_path() {
        let message = watch(Path::new("/nonexistent-russmd-test"), || {})
            .err()
            .map(|error| error.to_string());
        assert!(message.is_some_and(|m| m.contains("nonexistent-russmd-test")));
    }
}

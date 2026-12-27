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

/// Calls `on_change` whenever the file at `path` is created, changed, renamed or removed.
///
/// The folder the file is in is watched and not the file, so that a save made by putting
/// another file in its place is seen. Nothing below that folder is watched, and what
/// happens to the other files in it is not passed on.
pub fn watch_file(path: &Path, on_change: impl Fn() + Send + 'static) -> Result<FolderWatcher> {
    watch_files(path.parent().unwrap_or(path), &[path], on_change)
}

/// The same for several files, which are all in `folder`.
pub fn watch_files(
    folder: &Path,
    paths: &[impl AsRef<Path>],
    on_change: impl Fn() + Send + 'static,
) -> Result<FolderWatcher> {
    // A failure is said of the file, if there is one alone.
    let about = match paths {
        [path] => path.as_ref(),
        _ => folder,
    };
    let failed = |error: notify::Error| Error::Watch {
        path: about.to_path_buf(),
        detail: error.to_string(),
    };
    let names: Vec<_> = paths
        .iter()
        .filter_map(|path| path.as_ref().file_name())
        .map(std::ffi::OsStr::to_owned)
        .collect();
    let mut watcher =
        notify::recommended_watcher(move |event: notify::Result<notify::Event>| match event {
            Ok(event) if matches!(event.kind, EventKind::Access(_)) => {}
            Ok(event) => {
                let about = event.need_rescan()
                    || event
                        .paths
                        .iter()
                        .filter_map(|path| path.file_name())
                        .any(|name| names.iter().any(|watched| watched == name));
                if about {
                    on_change();
                }
            }
            Err(_) => on_change(),
        })
        .map_err(failed)?;
    watcher
        .watch(folder, RecursiveMode::NonRecursive)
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
    fn a_change_to_one_file_is_seen_and_one_beside_it_is_not() -> Result<()> {
        let dir = temporary()?;
        let watched = dir.path().join("watched.md");
        fs::write(&watched, "one").map_err(|e| Error::io("write", &watched, e))?;
        // FSEvents can report what was just made after the watch starts.
        std::thread::sleep(Duration::from_millis(500));
        let (sender, changes) = mpsc::channel();
        let _watcher = watch_file(&watched, move || {
            let _ = sender.send(());
        })?;
        while changes.recv_timeout(Duration::from_millis(500)).is_ok() {}

        let other = dir.path().join("other.md");
        fs::write(&other, "two").map_err(|e| Error::io("write", &other, e))?;
        assert!(
            changes.recv_timeout(Duration::from_millis(800)).is_err(),
            "another file"
        );

        fs::write(&watched, "three").map_err(|e| Error::io("write", &watched, e))?;
        assert!(wait_for_change(&changes), "the file itself");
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

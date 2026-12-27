//! Writing files safely.

use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

use crate::{Error, Result, lang};

/// What ends the name of the temporary file of a write that replaces a file, and of one
/// that creates a file.
pub(crate) const REPLACING: &str = "tmp";
pub(crate) const CREATING: &str = "new";

/// The name of the temporary file an atomic write of the file called `name` makes beside
/// it: `.<name>.<process id>.<ending>`. It is hidden, and it carries the id of the process
/// that writes it, so that two copies of the app never write through the same file.
///
/// Both kinds of write take their name from here and nowhere else, because
/// [`stray`](crate::stray) removes files with these names from the notes folder and has to
/// know exactly what they are.
pub(crate) fn temporary_name(name: &OsStr, ending: &str) -> OsString {
    let mut temporary = OsString::from(".");
    temporary.push(name);
    temporary.push(format!(".{}.{ending}", std::process::id()));
    temporary
}

/// Writes `contents` to `path` by writing a temporary file beside it and renaming that
/// over the original, so a crash or a sync client can never see a half-written file.
///
/// The new file takes the original's creation date, as a file saved in place would keep
/// it, so that a note can be listed by when it was made.
///
/// The parent folder must already exist.
pub fn write_atomic(path: &Path, contents: &[u8]) -> Result<()> {
    let parent = path.parent().ok_or_else(|| {
        Error::io(
            lang::doing::to_find_the_folder_of(),
            path,
            std::io::Error::other(lang::problems::the_path_has_no_parent_folder()),
        )
    })?;
    let name = path.file_name().ok_or_else(|| {
        Error::io(
            lang::doing::to_find_the_name_of(),
            path,
            std::io::Error::other(lang::problems::the_path_has_no_file_name()),
        )
    })?;
    let temporary = parent.join(temporary_name(name, REPLACING));

    let written = (|| {
        let mut file = File::create(&temporary)?;
        file.write_all(contents)?;
        keep_creation_date(path, &file);
        file.sync_all()
    })();
    if let Err(source) = written {
        let _ = fs::remove_file(&temporary);
        // The temporary file is our own business: the failure is said of the file that
        // was to be written, which is the one the person asked for.
        return Err(Error::io(lang::doing::to_write(), path, source));
    }
    fs::rename(&temporary, path).map_err(|source| {
        let _ = fs::remove_file(&temporary);
        Error::io(lang::doing::to_replace(), path, source)
    })
}

/// Gives `file`, which is about to replace the one at `path`, that file's creation date.
/// A file system that keeps none, or will not have it set, is no reason to fail a save.
#[cfg(target_os = "macos")]
fn keep_creation_date(path: &Path, file: &File) {
    use std::os::macos::fs::FileTimesExt as _;
    if let Ok(created) = fs::metadata(path).and_then(|metadata| metadata.created()) {
        let _ = file.set_times(fs::FileTimes::new().set_created(created));
    }
}

#[cfg(not(target_os = "macos"))]
fn keep_creation_date(_: &Path, _: &File) {}

/// Writes a copy of the file at `from` to `to`, atomically, replacing what is there.
/// The copy is read whole, so this is for files the size of an image.
pub fn copy_atomic(from: &Path, to: &Path) -> Result<()> {
    let contents = std::fs::read(from).map_err(|source| Error::Io {
        action: "read",
        path: from.to_path_buf(),
        source,
    })?;
    write_atomic(to, &contents)
}

/// Creates the file at `path` holding `contents`, unless something is already there.
/// Returns whether it made the file.
///
/// The file appears whole or not at all, and a file that is already there is never
/// replaced: the contents are written to a temporary file beside it, which is then given
/// the name with a hard link, and a hard link fails if the name is taken. On a file system
/// without hard links the file is created in place instead, which still cannot replace
/// one that is there.
///
/// The parent folder must already exist.
pub fn create_atomic(path: &Path, contents: &[u8]) -> Result<bool> {
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(Error::io(
            lang::doing::to_find_the_folder_of(),
            path,
            std::io::Error::other(lang::problems::the_path_has_no_parent_folder_or_no_file_name()),
        ));
    };
    let temporary = parent.join(temporary_name(name, CREATING));

    let written = (|| {
        let mut file = File::create(&temporary)?;
        file.write_all(contents)?;
        file.sync_all()
    })();
    if let Err(source) = written {
        let _ = fs::remove_file(&temporary);
        return Err(Error::io(lang::doing::to_create(), path, source));
    }
    let linked = fs::hard_link(&temporary, path);
    let _ = fs::remove_file(&temporary);
    match linked {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
        // No hard links here (some network and FAT volumes): create it in place.
        Err(_) => match File::options().write(true).create_new(true).open(path) {
            Ok(mut file) => file
                .write_all(contents)
                .and_then(|()| file.sync_all())
                .map(|()| true)
                .map_err(|error| Error::io(lang::doing::to_write(), path, error)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
            Err(error) => Err(Error::io(lang::doing::to_create(), path, error)),
        },
    }
}

/// Moves a finished file to where the user asked for it, replacing what is there. The
/// file arrives whole: it is renamed into place, or, when it was made on another volume,
/// copied to a temporary file beside the destination and that is renamed.
///
/// PDF export uses this. The system writes the PDF where it is told to, a page at a time,
/// so it is told to write it in the app's cache and the finished file is moved.
pub fn move_into_place(from: &Path, to: &Path) -> Result<()> {
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    let contents =
        fs::read(from).map_err(|error| Error::io(lang::doing::to_read(), from, error))?;
    write_atomic(to, &contents)?;
    let _ = fs::remove_file(from);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_finished_file_is_moved_over_what_was_there() -> Result<()> {
        let dir = tempfile::tempdir().map_err(|e| Error::io("create", Path::new("tmp"), e))?;
        let made = dir.path().join("made.pdf");
        let wanted = dir.path().join("Note.pdf");
        fs::write(&made, b"new").map_err(|e| Error::io("write", &made, e))?;
        fs::write(&wanted, b"old").map_err(|e| Error::io("write", &wanted, e))?;
        move_into_place(&made, &wanted)?;
        assert_eq!(fs::read(&wanted).ok().as_deref(), Some(&b"new"[..]));
        assert!(!made.exists());
        // A file that was never made is an error that names it, and the destination is
        // left as it was.
        let error = move_into_place(&made, &wanted).err().map(|e| e.to_string());
        assert!(error.is_some_and(|text| text.contains("made.pdf")));
        assert_eq!(fs::read(&wanted).ok().as_deref(), Some(&b"new"[..]));
        Ok(())
    }

    #[test]
    fn a_copy_is_whole_and_leaves_the_original_and_nothing_else() -> Result<()> {
        let dir = tempfile::tempdir().map_err(|e| Error::io("create", Path::new("tmp"), e))?;
        let from = dir.path().join("sketch.png");
        let to = dir.path().join("saved.png");
        fs::write(&from, b"picture").map_err(|e| Error::io("write", &from, e))?;
        fs::write(&to, b"old").map_err(|e| Error::io("write", &to, e))?;
        copy_atomic(&from, &to)?;
        assert_eq!(fs::read(&to).ok().as_deref(), Some(&b"picture"[..]));
        assert_eq!(fs::read(&from).ok().as_deref(), Some(&b"picture"[..]));
        let left = fs::read_dir(dir.path())
            .map_err(|e| Error::io("list", dir.path(), e))?
            .count();
        assert_eq!(left, 2);
        // A file that is not there is named in what went wrong.
        let missing = dir.path().join("not-there.png");
        let error = copy_atomic(&missing, &to)
            .err()
            .map(|error| error.to_string());
        assert!(error.is_some_and(|error| error.contains("not-there.png")));
        assert_eq!(fs::read(&to).ok().as_deref(), Some(&b"picture"[..]));
        Ok(())
    }

    #[test]
    fn a_new_file_is_made_once_and_never_replaced() -> Result<()> {
        let dir = tempfile::tempdir().map_err(|e| Error::io("create", Path::new("tmp"), e))?;
        let path = dir.path().join("2026-12-19.md");
        assert!(create_atomic(&path, b"first")?);
        assert!(!create_atomic(&path, b"second")?);
        assert_eq!(fs::read(&path).ok().as_deref(), Some(&b"first"[..]));
        let names: Vec<_> = fs::read_dir(dir.path())
            .map_err(|e| Error::io("list", dir.path(), e))?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from("2026-12-19.md")]);
        Ok(())
    }

    #[test]
    fn a_failure_names_the_file_that_was_to_be_written() -> Result<()> {
        let dir = tempfile::tempdir().map_err(|e| Error::io("create", Path::new("tmp"), e))?;
        // The folder is not there, so the temporary file cannot be made.
        let path = dir.path().join("missing").join("note.md");
        match write_atomic(&path, b"text") {
            Err(Error::Io { path: named, .. }) => assert_eq!(named, path),
            other => panic!("expected a failure to write, got {other:?}"),
        }
        Ok(())
    }

    #[test]
    fn replaces_the_file_and_leaves_nothing_behind() -> Result<()> {
        let dir = tempfile::tempdir().map_err(|e| Error::io("create", Path::new("tmp"), e))?;
        let path = dir.path().join("settings.json");
        write_atomic(&path, b"one")?;
        write_atomic(&path, b"two")?;
        assert_eq!(fs::read(&path).ok().as_deref(), Some(&b"two"[..]));
        let names: Vec<_> = fs::read_dir(dir.path())
            .map_err(|e| Error::io("list", dir.path(), e))?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from("settings.json")]);
        Ok(())
    }

    #[test]
    fn says_which_path_failed() {
        let missing = Path::new("/nonexistent-russmd-test/settings.json");
        let error = write_atomic(missing, b"x").err().map(|e| e.to_string());
        assert!(error.is_some_and(|message| message.contains("nonexistent-russmd-test")));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_file_written_again_keeps_the_date_it_was_made() -> Result<()> {
        use std::os::macos::fs::FileTimesExt as _;
        let dir = tempfile::tempdir()
            .map_err(|e| Error::io("create", Path::new("a temporary folder"), e))?;
        let path = dir.path().join("Note.md");
        let io = |e| Error::io("look at", &path, e);
        write_atomic(&path, b"one")?;
        let made = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_500_000_000);
        File::options()
            .write(true)
            .open(&path)
            .and_then(|file| file.set_times(fs::FileTimes::new().set_created(made)))
            .map_err(io)?;
        write_atomic(&path, b"two")?;
        let metadata = fs::metadata(&path).map_err(io)?;
        assert_eq!(metadata.created().map_err(io)?, made);
        assert!(metadata.modified().map_err(io)? > made);
        Ok(())
    }
}

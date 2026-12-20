//! Clearing up after a save that was cut short.
//!
//! Every write the app makes in the notes folder goes to a temporary file beside the file
//! it is for, which is then given the file's name ([`fs`](crate::fs)). If the app is killed
//! or the power goes between the two, the note is whole and the temporary file is left
//! behind, in a folder that is meant to hold nothing but notes (the plan, section 7).
//!
//! This module finds those files when the app starts, and moves them to the Trash. It
//! works in the user's own folder, so it is narrow on purpose. A file is taken only when
//! all of this is true:
//!
//! - Its name is exactly one an atomic write of ours gives: a dot, the name of a file the
//!   app writes in a notes folder (a note, an image, or an exported page or PDF), a dot,
//!   a process id written as the standard library writes one, a dot, and `tmp` or `new`.
//!   [`writer`] is the whole of that test.
//! - It is an ordinary file. A folder or a link with such a name is left alone.
//! - It is not in a hidden folder. The app never writes in one.
//! - It has not been touched for [`SETTLED`]. A write is over in a moment, so a file this
//!   old is not being written, by this Mac or by another one that shares the folder.
//! - The process named in it is not this one, and is known not to be running. If that
//!   cannot be told, the file is left alone.
//!
//! What is taken goes to the Trash and is not deleted, like everything else the app
//! removes (the plan, section 3.5): a temporary file can hold the last words of a save
//! that never finished, and they can be got back from there.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::fs::{CREATING, REPLACING};
use crate::{Error, Result, trash};

/// How long a temporary file must have lain untouched before it is taken for a stray.
pub const SETTLED: Duration = Duration::from_secs(10 * 60);

/// The extensions of the files the app writes in a notes folder: notes
/// ([`library`](crate::library)), images ([`images`](crate::images)), and a web page or a
/// PDF exported to somewhere inside the folder.
const WRITTEN: [&str; 12] = [
    "md", "markdown", "png", "jpg", "gif", "webp", "svg", "bmp", "tiff", "ico", "html", "pdf",
];

/// The id of the process that made the temporary file called `name`, if `name` is exactly
/// a name one of our atomic writes gives its temporary file, and `None` for every other
/// name.
///
/// The name is `.<file>.<process id>.<tmp or new>`, where `<file>` is the name of a file
/// the app writes in a notes folder, not itself hidden, and the process id is in decimal
/// with no sign and no leading zero.
pub fn writer(name: &str) -> Option<u32> {
    let rest = name.strip_prefix('.')?;
    let rest = [REPLACING, CREATING]
        .iter()
        .find_map(|ending| rest.strip_suffix(ending)?.strip_suffix('.'))?;
    let (file, id) = rest.rsplit_once('.')?;

    let written_as_a_number =
        !id.is_empty() && !id.starts_with('0') && id.bytes().all(|byte| byte.is_ascii_digit());
    if !written_as_a_number {
        return None;
    }
    let id: u32 = id.parse().ok()?;
    // A process id fits in a signed 32-bit number. Anything larger was not written by us.
    i32::try_from(id).ok()?;

    let (stem, extension) = file.rsplit_once('.')?;
    let ours = !stem.is_empty()
        && !file.starts_with('.')
        && WRITTEN
            .iter()
            .any(|written| extension.eq_ignore_ascii_case(written));
    ours.then_some(id)
}

/// A temporary file left in the notes folder by a save that never finished.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stray {
    pub path: PathBuf,
    /// The process that wrote it, which is no longer running.
    pub writer: u32,
}

/// What can be told about a process from its id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Process {
    Running,
    Gone,
    /// It could not be told. Its files are left alone.
    Unknown,
}

/// The temporary files of ours in the notes folder `root` that no running process owns
/// and that have lain untouched for [`SETTLED`]. Nothing is changed.
pub fn find(root: &Path) -> Vec<Stray> {
    find_at(root, SystemTime::now(), std::process::id(), &process)
}

fn find_at(root: &Path, now: SystemTime, own: u32, process: &dyn Fn(u32) -> Process) -> Vec<Stray> {
    let mut found = Vec::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        // A folder that cannot be read is passed over: this is tidying, and nothing
        // depends on it.
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            // What the entry itself is. A link is neither a folder nor a file here, so
            // it is never followed and never taken.
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if kind.is_dir() {
                if !name.starts_with('.') {
                    folders.push(entry.path());
                }
                continue;
            }
            if !kind.is_file() {
                continue;
            }
            let Some(writer) = writer(name) else {
                continue;
            };
            if writer == own {
                continue;
            }
            let settled = entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .ok()
                // A time in the future has no age, and the file is left alone.
                .and_then(|modified| now.duration_since(modified).ok())
                .is_some_and(|age| age >= SETTLED);
            if settled && process(writer) == Process::Gone {
                found.push(Stray {
                    path: entry.path(),
                    writer,
                });
            }
        }
    }
    found.sort_by(|a, b| a.path.cmp(&b.path));
    found
}

/// What [`clear`] did.
#[derive(Debug, Default)]
pub struct Cleared {
    /// The files that are now in the Trash, as they were in the notes folder.
    pub moved: Vec<PathBuf>,
    /// The files that could not be moved, which are still where they were.
    pub failed: Vec<Error>,
}

/// Moves the stray temporary files in the notes folder `root` to the Trash. It reads the
/// disk, so it is called off the main thread.
pub fn clear(root: &Path) -> Cleared {
    clear_with(find(root), &trash::move_to_trash)
}

fn clear_with(strays: Vec<Stray>, remove: &dyn Fn(&Path) -> Result<()>) -> Cleared {
    let mut cleared = Cleared::default();
    for stray in strays {
        match remove(&stray.path) {
            Ok(()) => cleared.moved.push(stray.path),
            Err(error) => cleared.failed.push(error),
        }
    }
    cleared
}

/// Whether the process with this id is running, as the system says.
#[cfg(unix)]
fn process(id: u32) -> Process {
    /// "No such process", on macOS and on Linux.
    const ESRCH: i32 = 3;
    /// "Operation not permitted": the process is there and belongs to someone else.
    const EPERM: i32 = 1;

    // Zero and negative numbers name groups of processes, not one process.
    let Some(id) = i32::try_from(id).ok().filter(|id| *id > 0) else {
        return Process::Unknown;
    };
    // SAFETY: `kill` takes two integers and touches no memory of ours. With signal 0 it
    // sends nothing: it only reports whether a signal could be sent, which is how POSIX
    // has a process's existence asked about.
    #[allow(unsafe_code)]
    let answer = unsafe { kill(id, 0) };
    if answer == 0 {
        return Process::Running;
    }
    match std::io::Error::last_os_error().raw_os_error() {
        Some(ESRCH) => Process::Gone,
        Some(EPERM) => Process::Running,
        _ => Process::Unknown,
    }
}

#[cfg(unix)]
#[allow(unsafe_code)]
unsafe extern "C" {
    /// `kill(2)` from the C library, which the standard library already links.
    fn kill(process: i32, signal: i32) -> i32;
}

/// Elsewhere it cannot be told, and nothing is taken.
#[cfg(not(unix))]
fn process(_: u32) -> Process {
    Process::Unknown
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::ffi::OsStr;
    use std::fs::File;

    use super::*;

    const GONE: u32 = 4242;
    const RUNNING: u32 = 5151;
    const UNKNOWN: u32 = 6262;
    const OWN: u32 = 7373;

    fn told(id: u32) -> Process {
        match id {
            RUNNING => Process::Running,
            UNKNOWN => Process::Unknown,
            _ => Process::Gone,
        }
    }

    fn temporary() -> Result<tempfile::TempDir> {
        tempfile::tempdir().map_err(|error| Error::io("create", Path::new("tmp"), error))
    }

    /// Writes a file and makes it look as if it was last touched `age` ago.
    fn aged(path: &Path, contents: &str, age: Duration) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| Error::io("create", parent, error))?;
        }
        fs::write(path, contents).map_err(|error| Error::io("write", path, error))?;
        let then = SystemTime::now() - age;
        File::options()
            .write(true)
            .open(path)
            .and_then(|file| file.set_modified(then))
            .map_err(|error| Error::io("date", path, error))
    }

    const OLD: Duration = Duration::from_secs(60 * 60);

    /// Every file under `root`, hidden or not, with what it holds.
    fn everything(root: &Path) -> Vec<(PathBuf, String)> {
        let mut all = Vec::new();
        let mut folders = vec![root.to_path_buf()];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
                let path = entry.path();
                match entry.file_type() {
                    Ok(kind) if kind.is_dir() => folders.push(path),
                    Ok(kind) if kind.is_file() => {
                        let text = fs::read_to_string(&path).unwrap_or_default();
                        all.push((path, text));
                    }
                    _ => {}
                }
            }
        }
        all.sort();
        all
    }

    #[test]
    fn the_names_our_writes_give_are_known() {
        assert_eq!(writer(".Call with Sam.md.4242.tmp"), Some(4242));
        assert_eq!(writer(".2026-12-19.md.77.new"), Some(77));
        assert_eq!(writer(".chart 2.png.123.tmp"), Some(123));
        assert_eq!(writer(".2026-12-19-143212.jpg.9.tmp"), Some(9));
        assert_eq!(writer(".Project kickoff.html.31337.tmp"), Some(31337));
        assert_eq!(writer(".Project kickoff.pdf.31337.tmp"), Some(31337));
        // A note keeps its own capitals, and a name can have dots of its own.
        assert_eq!(writer(".NOTES.MD.5.tmp"), Some(5));
        assert_eq!(writer(".v1.2 plan.markdown.5.new"), Some(5));
        assert_eq!(writer(".Notes on .tmp files.md.5.tmp"), Some(5));
        assert_eq!(writer(".x.md.2147483647.tmp"), Some(2147483647));
    }

    #[test]
    fn the_names_are_the_ones_the_writes_really_use() {
        // Taken from `fs` itself, so the two cannot drift apart.
        for ending in [REPLACING, CREATING] {
            for file in ["Call with Sam.md", "chart.png", "Page.html"] {
                let name = crate::fs::temporary_name(OsStr::new(file), ending);
                assert_eq!(
                    name.to_str().and_then(writer),
                    Some(std::process::id()),
                    "{name:?}"
                );
            }
        }
    }

    #[test]
    fn names_that_only_look_like_ours_are_not_known() {
        for name in [
            // Not hidden, or not ending as ours do.
            "Call with Sam.md.4242.tmp",
            ".Call with Sam.md.4242.temp",
            ".Call with Sam.md.4242.tmp.bak",
            ".Call with Sam.md.4242.tmp ",
            ".Call with Sam.md.4242.TMP",
            ".Call with Sam.md.4242.NEW",
            ".Call with Sam.md.4242.old",
            ".Call with Sam.md.4242.",
            ".Call with Sam.md.4242",
            ".Call with Sam.md.4242tmp",
            // No process id, or something that is not one as we write it.
            ".Call with Sam.md.tmp",
            ".Call with Sam.md..tmp",
            ".Call with Sam.md.042.tmp",
            ".Call with Sam.md.0.tmp",
            ".Call with Sam.md.-42.tmp",
            ".Call with Sam.md.+42.tmp",
            ".Call with Sam.md. 42.tmp",
            ".Call with Sam.md.4x2.tmp",
            ".Call with Sam.md.0x2a.tmp",
            ".Call with Sam.md.４２.tmp",
            ".Call with Sam.md.2147483648.tmp",
            ".Call with Sam.md.99999999999999999999.tmp",
            // Not the name of a file the app writes in a notes folder.
            ".Call with Sam.4242.tmp",
            ".Call with Sam.txt.4242.tmp",
            ".settings.json.4242.tmp",
            ".notes.db.4242.tmp",
            ".md.4242.tmp",
            "..md.4242.tmp",
            "..hidden.md.4242.tmp",
            ".4242.tmp",
            // What other programs leave beside a note.
            ".Call with Sam.md.icloud",
            ".Call with Sam.md.swp",
            ".syncthing.Call with Sam.md.tmp",
            ".Call with Sam.md.sb-1a2b3c4d-AbCdEf",
            ".~lock.Call with Sam.md#",
            ".#Call with Sam.md",
            "~$ll with Sam.md",
            ".DS_Store",
            ".tmp",
            ".new",
            ".",
            "",
            // A note, and a note about temporary files.
            "Call with Sam.md",
            "4242.tmp",
            ".Call with Sam.md",
        ] {
            assert_eq!(writer(name), None, "{name:?}");
        }
    }

    #[test]
    fn only_settled_files_of_a_process_that_has_gone_are_found() -> Result<()> {
        let dir = temporary()?;
        let root = dir.path();
        let young = Duration::from_secs(30);
        // Strays: in the folder, in a folder inside it, and beside an image.
        aged(
            &root.join(format!(".Note.md.{GONE}.tmp")),
            "last words",
            OLD,
        )?;
        aged(&root.join(format!("Work/.Plan.md.{GONE}.new")), "", OLD)?;
        aged(&root.join(format!("assets/.chart.png.{GONE}.tmp")), "", OLD)?;
        // Exactly old enough.
        aged(&root.join(format!(".Edge.md.{GONE}.tmp")), "", SETTLED)?;
        // Not strays, each for one reason.
        aged(&root.join(format!(".Young.md.{GONE}.tmp")), "", young)?;
        aged(&root.join(format!(".Running.md.{RUNNING}.tmp")), "", OLD)?;
        aged(&root.join(format!(".Unknown.md.{UNKNOWN}.tmp")), "", OLD)?;
        aged(&root.join(format!(".Own.md.{OWN}.tmp")), "", OLD)?;
        aged(
            &root.join(format!(".obsidian/.Note.md.{GONE}.tmp")),
            "",
            OLD,
        )?;
        aged(&root.join(format!(".Notes.txt.{GONE}.tmp")), "", OLD)?;
        aged(&root.join(format!("Note.md.{GONE}.tmp")), "", OLD)?;
        aged(&root.join("Note.md"), "# Note\n", OLD)?;
        aged(&root.join(".Note.md.icloud"), "", OLD)?;
        // A folder with the name of a stray, and a note inside it.
        aged(
            &root.join(format!(".Folder.md.{GONE}.tmp/Inside.md")),
            "# Inside\n",
            OLD,
        )?;

        let found = find_at(root, SystemTime::now(), OWN, &told);
        let names: Vec<String> = found
            .iter()
            .filter_map(|stray| stray.path.strip_prefix(root).ok())
            .map(|path| path.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            vec![
                format!(".Edge.md.{GONE}.tmp"),
                format!(".Note.md.{GONE}.tmp"),
                format!("Work/.Plan.md.{GONE}.new"),
                format!("assets/.chart.png.{GONE}.tmp"),
            ]
        );
        assert!(found.iter().all(|stray| stray.writer == GONE));
        Ok(())
    }

    #[test]
    fn a_file_dated_in_the_future_is_left_alone() -> Result<()> {
        let dir = temporary()?;
        let path = dir.path().join(format!(".Note.md.{GONE}.tmp"));
        aged(&path, "", OLD)?;
        // Looked at from two hours ago, the file is from the future.
        let earlier = SystemTime::now() - Duration::from_secs(2 * 60 * 60);
        assert_eq!(find_at(dir.path(), earlier, OWN, &told), Vec::new());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn a_link_with_the_name_of_a_stray_is_left_alone_and_never_followed() -> Result<()> {
        let dir = temporary()?;
        let root = dir.path();
        let elsewhere = temporary()?;
        // A note, and a hidden link to it named as a stray is.
        aged(&root.join("Real.md"), "# Real\n", OLD)?;
        let link = root.join(format!(".Real.md.{GONE}.tmp"));
        std::os::unix::fs::symlink(root.join("Real.md"), &link)
            .map_err(|error| Error::io("link", &link, error))?;
        // A link to a folder outside the notes folder, with a stray in it.
        aged(
            &elsewhere.path().join(format!(".Other.md.{GONE}.tmp")),
            "",
            OLD,
        )?;
        let outside = root.join("Outside");
        std::os::unix::fs::symlink(elsewhere.path(), &outside)
            .map_err(|error| Error::io("link", &outside, error))?;

        assert_eq!(find_at(root, SystemTime::now(), OWN, &told), Vec::new());
        Ok(())
    }

    #[test]
    fn clearing_takes_the_strays_and_nothing_else() -> Result<()> {
        let dir = temporary()?;
        let root = dir.path();
        aged(&root.join("Note.md"), "# Note\n\nKept.\n", OLD)?;
        aged(&root.join("Work/Plan.md"), "# Plan\n", OLD)?;
        aged(&root.join("assets/chart.png"), "not really a picture", OLD)?;
        aged(&root.join(".hidden.md"), "the user's own hidden file", OLD)?;
        aged(&root.join(format!(".Notes.txt.{GONE}.tmp")), "theirs", OLD)?;
        aged(&root.join(format!(".Note.md.{RUNNING}.tmp")), "in use", OLD)?;
        aged(&root.join(".git/index.lock"), "not ours", OLD)?;
        let before = everything(root);

        aged(&root.join(format!(".Note.md.{GONE}.tmp")), "half", OLD)?;
        aged(&root.join(format!("Work/.Plan.md.{GONE}.new")), "", OLD)?;
        assert_eq!(everything(root).len(), before.len() + 2);

        let asked = RefCell::new(Vec::new());
        let cleared = clear_with(find_at(root, SystemTime::now(), OWN, &told), &|path| {
            asked.borrow_mut().push(path.to_path_buf());
            fs::remove_file(path).map_err(|error| Error::io("remove", path, error))
        });
        assert_eq!(
            cleared.moved,
            vec![
                root.join(format!(".Note.md.{GONE}.tmp")),
                root.join(format!("Work/.Plan.md.{GONE}.new")),
            ]
        );
        assert!(cleared.failed.is_empty());
        assert_eq!(*asked.borrow(), cleared.moved);
        // Every other file is there, and holds what it held.
        assert_eq!(everything(root), before);
        // A second pass finds nothing to do.
        assert_eq!(find_at(root, SystemTime::now(), OWN, &told), Vec::new());
        Ok(())
    }

    #[test]
    fn a_stray_that_cannot_be_moved_is_reported_and_stays() -> Result<()> {
        let dir = temporary()?;
        let path = dir.path().join(format!(".Note.md.{GONE}.tmp"));
        aged(&path, "half", OLD)?;
        let cleared = clear_with(
            find_at(dir.path(), SystemTime::now(), OWN, &told),
            &|path| {
                Err(Error::io(
                    "move to the Trash",
                    path,
                    std::io::Error::other("the Trash is not to be had"),
                ))
            },
        );
        assert!(cleared.moved.is_empty());
        assert_eq!(cleared.failed.len(), 1);
        assert!(cleared.failed[0].to_string().contains(".Note.md.4242.tmp"));
        assert!(path.exists());
        Ok(())
    }

    #[test]
    fn a_notes_folder_that_is_not_there_has_no_strays() {
        let found = find_at(
            Path::new("/nonexistent-russmd-test/notes"),
            SystemTime::now(),
            OWN,
            &told,
        );
        assert_eq!(found, Vec::new());
    }

    #[cfg(unix)]
    #[test]
    fn the_system_is_asked_whether_a_process_is_running() -> Result<()> {
        // This test is running.
        assert_eq!(process(std::process::id()), Process::Running);
        // Zero is not one process, and nothing is asked about it.
        assert_eq!(process(0), Process::Unknown);
        assert_eq!(process(u32::MAX), Process::Unknown);
        // A process that has ended and been waited for has gone.
        let mut child = std::process::Command::new("true")
            .spawn()
            .map_err(|error| Error::io("run", Path::new("true"), error))?;
        let id = child.id();
        child
            .wait()
            .map_err(|error| Error::io("wait for", Path::new("true"), error))?;
        assert_eq!(process(id), Process::Gone);
        Ok(())
    }

    #[test]
    fn the_real_find_leaves_this_process_s_own_file_and_a_fresh_one_alone() -> Result<()> {
        let dir = temporary()?;
        let own = dir
            .path()
            .join(format!(".Note.md.{}.tmp", std::process::id()));
        aged(&own, "", OLD)?;
        // One second short of settled, whoever wrote it.
        aged(
            &dir.path().join(".Fresh.md.1.tmp"),
            "",
            SETTLED - Duration::from_secs(1),
        )?;
        assert_eq!(find(dir.path()), Vec::new());
        Ok(())
    }
}

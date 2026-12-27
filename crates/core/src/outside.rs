//! Markdown files outside the notes folder, edited where they are (the plan, section
//! 3.35).
//!
//! Such a file belongs to someone else's arrangement: a repository, a folder of dot files,
//! a shared drive. So a save here keeps what a save of a note need not think about. A
//! symbolic link stays a link and its target is written, the file keeps its permissions
//! and extended attributes, and one that may not be written is left alone. Nothing is
//! added beside it: text that cannot be saved is kept in the app's own folder.

use std::fs;
use std::io::{ErrorKind, Write as _};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::{Error, Result, lang, library, reading, recent, vault};

/// The folder, in the app's own, for text that could not be saved to its file.
const UNSAVED: &str = "unsaved";

/// What became of a save.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Saved {
    Written,
    /// The file holds something else than was expected, and nothing was written.
    Changed {
        on_disk: String,
    },
    /// The file is no longer there, and nothing was written.
    Gone,
}

/// Writes `contents` over the file at `path`.
///
/// `expected` is what the file held when the app last read or wrote it. If it holds
/// something else now, or has gone, nothing is written and the caller asks the user what
/// to keep. `None` writes whatever is there, and makes the file again if it has gone.
///
/// The write is atomic. A file that is now something other than UTF-8 text is an error,
/// so that it can never be taken into the editor in part and written back.
pub fn save(path: &Path, contents: &str, expected: Option<&str>) -> Result<Saved> {
    // The target of a link, so that the link itself is left as it is.
    let target = match fs::canonicalize(path) {
        Ok(target) => target,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            if expected.is_some() {
                return Ok(Saved::Gone);
            }
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|error| Error::io(lang::doing::to_create(), parent, error))?;
            }
            crate::fs::write_atomic(path, contents.as_bytes())?;
            return Ok(Saved::Written);
        }
        Err(error) => return Err(Error::io(lang::doing::to_find(), path, error)),
    };
    if let Some(expected) = expected {
        let bytes =
            fs::read(&target).map_err(|error| Error::io(lang::doing::to_read(), path, error))?;
        if bytes != expected.as_bytes() {
            let on_disk = String::from_utf8(bytes).map_err(|_| Error::Format {
                what: lang::common::the_file(),
                path: path.to_path_buf(),
                detail: lang::problems::it_is_no_longer_utf_8().into(),
            })?;
            return Ok(Saved::Changed { on_disk });
        }
    }
    // Replacing a file needs only the folder to be writable, so ask about the file: one
    // that is read-only, locked in Finder or somebody else's is not to be replaced.
    fs::File::options()
        .write(true)
        .open(&target)
        .map_err(|error| Error::io(lang::doing::to_write(), path, error))?;
    replace(&target, contents.as_bytes())
        .map_err(|error| Error::io(lang::doing::to_write(), path, error))?;
    Ok(Saved::Written)
}

/// Puts a new file holding `contents` in the place of the one at `target`, keeping that
/// one's permissions and extended attributes.
fn replace(target: &Path, contents: &[u8]) -> std::io::Result<()> {
    let (Some(parent), Some(name)) = (target.parent(), target.file_name()) else {
        return Err(std::io::Error::other(
            lang::problems::the_path_has_no_parent_folder_or_no_file_name(),
        ));
    };
    let temporary = parent.join(crate::fs::temporary_name(name, crate::fs::REPLACING));
    let written = (|| {
        let mut options = fs::File::options();
        options.write(true).create(true).truncate(true);
        // Nobody else may read it before it has the permissions of the file it replaces.
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(&temporary)?;
        file.write_all(contents)?;
        file.sync_all()?;
        put_in_place(&temporary, target)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    written
}

/// The system's own safe save, which carries the old file's permissions, extended
/// attributes and creation date over to the new one.
#[cfg(target_os = "macos")]
fn put_in_place(temporary: &Path, target: &Path) -> std::io::Result<()> {
    use objc2_foundation::{NSFileManager, NSFileManagerItemReplacementOptions, NSURL};

    let (Some(old), Some(new)) = (
        NSURL::from_file_path(target),
        NSURL::from_file_path(temporary),
    ) else {
        return Err(std::io::Error::other(
            lang::common::the_path_cannot_be_given_to(),
        ));
    };
    NSFileManager::defaultManager()
        .replaceItemAtURL_withItemAtURL_backupItemName_options_resultingItemURL_error(
            &old,
            &new,
            None,
            NSFileManagerItemReplacementOptions::empty(),
            None,
        )
        .map_err(|error| std::io::Error::other(error.localizedDescription().to_string()))
}

#[cfg(not(target_os = "macos"))]
fn put_in_place(temporary: &Path, target: &Path) -> std::io::Result<()> {
    fs::set_permissions(temporary, fs::metadata(target)?.permissions())?;
    fs::rename(temporary, target)
}

/// Why nothing is saved until the user has said what to keep.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Clash {
    /// The file holds this now, and there is typing that is not saved.
    Changed(String),
    /// There was typing from before that could not be saved. The file holds this.
    Unsaved(String),
    /// The file has been moved or deleted.
    Gone,
}

impl Clash {
    pub fn title(&self) -> &'static str {
        match self {
            Clash::Changed(_) => lang::opening::this_file_was_changed_by_something(),
            Clash::Unsaved(_) => lang::opening::your_last_changes_to_this_file(),
            Clash::Gone => lang::opening::this_file_has_been_moved_or(),
        }
    }

    /// What there is to choose, for a window with a file in it.
    pub fn about(&self) -> &'static str {
        match self {
            Clash::Changed(_) => lang::opening::you_have_changes_that_are_not(),
            Clash::Unsaved(_) => lang::opening::they_are_shown_here_keep_them(),
            Clash::Gone => lang::opening::save_it_again_where_it_was(),
        }
    }

    /// What puts the text that is here in the file.
    pub fn keep(&self) -> &'static str {
        match self {
            Clash::Changed(_) | Clash::Unsaved(_) => lang::opening::keep_mine(),
            Clash::Gone => lang::opening::save_it_again(),
        }
    }

    /// What the file holds, if it is there.
    pub fn theirs(&self) -> Option<&str> {
        match self {
            Clash::Changed(theirs) | Clash::Unsaved(theirs) => Some(theirs),
            Clash::Gone => None,
        }
    }
}

/// What a path that was chosen, dropped or typed leads to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// A note, by its path in the notes folder.
    Note(PathBuf),
    /// A markdown file from elsewhere, by its full path with no links in it, so that one file
    /// is known by one path.
    File(PathBuf),
    /// It is not a markdown file.
    NotANote,
    /// There is no file there. It may be on a drive that is not connected.
    Missing { away: bool },
}

/// Looks for the file at `path`. `root` is the notes folder.
pub fn find(root: &Path, path: &Path) -> Found {
    let extension = path.extension().and_then(|extension| extension.to_str());
    if !extension.is_some_and(reading::is_markdown) {
        return Found::NotANote;
    }
    if let Some(rel) = vault::inside(root, path) {
        return Found::Note(rel);
    }
    match fs::canonicalize(path) {
        Ok(path) if path.is_file() => Found::File(path),
        _ => Found::Missing {
            away: recent::is_away(path),
        },
    }
}

impl Found {
    /// Why it cannot be opened, for the file called `name`.
    pub fn problem(&self, name: &str) -> Option<(String, &'static str)> {
        match self {
            Found::Note(_) | Found::File(_) => None,
            Found::NotANote => Some((
                lang::opening::is_not_a_note(name),
                lang::opening::russ_md_opens_markdown_files_whose(),
            )),
            Found::Missing { away } => Some((
                lang::opening::cannot_be_opened(name),
                if *away {
                    lang::opening::the_drive_it_is_on_is()
                } else {
                    lang::opening::there_is_no_file_there()
                },
            )),
        }
    }
}

/// A file as it is when it is opened.
#[derive(Debug)]
pub struct Opened {
    pub contents: String,
    /// What was typed the last time and could not be saved, if the file does not hold it.
    pub kept: Option<String>,
    pub writable: bool,
}

/// Reads the file at `path`, with what was kept for it in the app's own folder.
pub fn open(data_dir: &Path, path: &Path) -> Result<Opened> {
    let contents = library::read_note(path)?;
    let kept = unsaved(data_dir, path);
    if kept.as_ref() == Some(&contents)
        && let Err(error) = forget_unsaved(data_dir, path)
    {
        eprintln!("russmd: {error}");
    }
    Ok(Opened {
        kept: kept.filter(|kept| *kept != contents),
        writable: fs::File::options().write(true).open(path).is_ok(),
        contents,
    })
}

/// The folder a file's images and relative links are looked for in: the repository it is
/// in, so that `../images/plan.png` works, or else the folder it is in.
pub fn base(path: &Path) -> PathBuf {
    let folder = path.parent().unwrap_or(path);
    folder
        .ancestors()
        .find(|ancestor| ancestor.join(".git").exists())
        .unwrap_or(folder)
        .to_path_buf()
}

/// Where the text meant for `path` is kept if it cannot be saved there.
fn unsaved_path(data_dir: &Path, path: &Path) -> PathBuf {
    let digest = Sha256::digest(path.as_os_str().as_encoded_bytes());
    let short: String = digest
        .iter()
        .take(6)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    data_dir.join(UNSAVED).join(format!("{stem} {short}.md"))
}

/// Keeps `contents`, which could not be saved to the file at `path`, and returns where.
pub fn keep_unsaved(data_dir: &Path, path: &Path, contents: &str) -> Result<PathBuf> {
    let kept = unsaved_path(data_dir, path);
    if let Some(folder) = kept.parent() {
        fs::create_dir_all(folder)
            .map_err(|error| Error::io(lang::doing::to_create(), folder, error))?;
    }
    crate::fs::write_atomic(&kept, contents.as_bytes())?;
    Ok(kept)
}

/// The text kept for the file at `path`, if there is any.
pub fn unsaved(data_dir: &Path, path: &Path) -> Option<String> {
    fs::read_to_string(unsaved_path(data_dir, path)).ok()
}

/// Lets go of the text kept for the file at `path`: it has been saved, or is not wanted.
pub fn forget_unsaved(data_dir: &Path, path: &Path) -> Result<()> {
    let kept = unsaved_path(data_dir, path);
    match fs::remove_file(&kept) {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            Err(Error::io(lang::doing::to_remove(), &kept, error))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Test = std::result::Result<(), Box<dyn std::error::Error>>;

    fn file(folder: &Path, name: &str, contents: &str) -> std::io::Result<PathBuf> {
        let path = folder.join(name);
        fs::write(&path, contents)?;
        Ok(path)
    }

    /// The names in a folder, so that a test can tell that nothing was left in it.
    fn names(folder: &Path) -> std::io::Result<Vec<String>> {
        let mut names = fs::read_dir(folder)?
            .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
            .collect::<std::io::Result<Vec<_>>>()?;
        names.sort();
        Ok(names)
    }

    #[test]
    fn a_file_is_written_and_nothing_is_left_beside_it() -> Test {
        let dir = tempfile::tempdir()?;
        let path = file(dir.path(), "README.md", "old\r\n")?;
        assert_eq!(save(&path, "new\r\n", Some("old\r\n"))?, Saved::Written);
        assert_eq!(fs::read_to_string(&path)?, "new\r\n");
        assert_eq!(names(dir.path())?, ["README.md"]);
        Ok(())
    }

    #[test]
    fn a_file_changed_or_gone_is_not_written() -> Test {
        let dir = tempfile::tempdir()?;
        let path = file(dir.path(), "a.md", "theirs")?;
        assert_eq!(
            save(&path, "mine", Some("old"))?,
            Saved::Changed {
                on_disk: "theirs".into()
            }
        );
        assert_eq!(fs::read_to_string(&path)?, "theirs");
        fs::remove_file(&path)?;
        assert_eq!(save(&path, "mine", Some("theirs"))?, Saved::Gone);
        assert!(!path.exists());
        assert_eq!(save(&path, "mine", None)?, Saved::Written);
        assert_eq!(fs::read_to_string(&path)?, "mine");
        Ok(())
    }

    #[test]
    fn a_file_that_stopped_being_text_is_left_alone() -> Test {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("a.md");
        fs::write(&path, [0xff, 0xfe, 0x00])?;
        assert!(save(&path, "mine", Some("old")).is_err());
        assert_eq!(fs::read(&path)?, [0xff, 0xfe, 0x00]);
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn a_link_stays_a_link_and_its_target_keeps_its_permissions() -> Test {
        use std::os::unix::fs::PermissionsExt as _;

        let dir = tempfile::tempdir()?;
        let target = file(dir.path(), "real.md", "old")?;
        fs::set_permissions(&target, fs::Permissions::from_mode(0o750))?;
        let link = dir.path().join("link.md");
        std::os::unix::fs::symlink(&target, &link)?;
        assert_eq!(save(&link, "new", Some("old"))?, Saved::Written);
        assert!(fs::symlink_metadata(&link)?.file_type().is_symlink());
        assert_eq!(fs::read_to_string(&target)?, "new");
        assert_eq!(fs::metadata(&target)?.permissions().mode() & 0o777, 0o750);
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn a_file_only_its_owner_reads_stays_that_way() -> Test {
        use std::os::unix::fs::PermissionsExt as _;

        let dir = tempfile::tempdir()?;
        let path = file(dir.path(), "private.md", "old")?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
        save(&path, "new", Some("old"))?;
        assert_eq!(fs::metadata(&path)?.permissions().mode() & 0o777, 0o600);
        Ok(())
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_save_keeps_extended_attributes_and_moves_the_date_on() -> Test {
        let dir = tempfile::tempdir()?;
        let path = file(dir.path(), "a.md", "old")?;
        let set = std::process::Command::new("/usr/bin/xattr")
            .args(["-w", "md.russ.test", "kept"])
            .arg(&path)
            .status()?;
        assert!(set.success());
        let long_ago =
            std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
        fs::File::options()
            .write(true)
            .open(&path)?
            .set_modified(long_ago)?;
        save(&path, "new", Some("old"))?;
        let got = std::process::Command::new("/usr/bin/xattr")
            .args(["-p", "md.russ.test"])
            .arg(&path)
            .output()?;
        assert_eq!(String::from_utf8_lossy(&got.stdout).trim(), "kept");
        assert!(fs::metadata(&path)?.modified()? > long_ago);
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn a_read_only_file_is_not_replaced() -> Test {
        use std::os::unix::fs::PermissionsExt as _;

        let dir = tempfile::tempdir()?;
        let path = file(dir.path(), "a.md", "old")?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o444))?;
        assert!(save(&path, "new", Some("old")).is_err());
        assert_eq!(fs::read_to_string(&path)?, "old");
        assert_eq!(names(dir.path())?, ["a.md"]);
        Ok(())
    }

    #[test]
    fn text_that_cannot_be_saved_is_kept_in_the_app_s_folder() -> Test {
        let data = tempfile::tempdir()?;
        let one = Path::new("/somewhere/README.md");
        let other = Path::new("/elsewhere/README.md");
        assert_eq!(unsaved(data.path(), one), None);
        let kept = keep_unsaved(data.path(), one, "mine")?;
        assert!(kept.starts_with(data.path()));
        assert_eq!(unsaved(data.path(), one).as_deref(), Some("mine"));
        assert_eq!(unsaved(data.path(), other), None);
        forget_unsaved(data.path(), one)?;
        forget_unsaved(data.path(), one)?;
        assert_eq!(unsaved(data.path(), one), None);
        Ok(())
    }

    #[test]
    fn images_are_looked_for_in_the_repository_or_else_beside_the_file() -> Test {
        let dir = tempfile::tempdir()?;
        let docs = dir.path().join("project/docs");
        fs::create_dir_all(&docs)?;
        assert_eq!(base(&docs.join("a.md")), docs);
        fs::create_dir(dir.path().join("project/.git"))?;
        assert_eq!(base(&docs.join("a.md")), dir.path().join("project"));
        Ok(())
    }

    #[test]
    fn a_path_leads_to_a_note_a_file_or_a_reason() -> Test {
        let dir = tempfile::tempdir()?;
        let notes = dir.path().join("Notes");
        fs::create_dir_all(notes.join("Work"))?;
        let note = file(&notes, "Work/Plan.md", "# Plan\n")?;
        let readme = file(dir.path(), "README.md", "# Read me\n")?;
        let picture = file(dir.path(), "dot.png", "")?;
        assert_eq!(find(&notes, &note), Found::Note("Work/Plan.md".into()));
        assert_eq!(
            find(&notes, &readme),
            Found::File(fs::canonicalize(&readme)?)
        );
        assert_eq!(find(&notes, &picture), Found::NotANote);
        let gone = find(&notes, &dir.path().join("gone.md"));
        assert_eq!(gone, Found::Missing { away: false });
        let (title, why) = gone.problem("gone.md").ok_or("no reason")?;
        assert_eq!(title, "“gone.md” cannot be opened");
        assert_eq!(why, "There is no file there.");
        Ok(())
    }

    #[test]
    fn a_file_is_opened_with_what_could_not_be_saved_before() -> Test {
        let (dir, data) = (tempfile::tempdir()?, tempfile::tempdir()?);
        let path = file(dir.path(), "a.md", "theirs\n")?;
        keep_unsaved(data.path(), &path, "mine\n")?;
        let opened = open(data.path(), &path)?;
        assert_eq!(opened.contents, "theirs\n");
        assert_eq!(opened.kept.as_deref(), Some("mine\n"));
        assert!(opened.writable);
        // Once the file says the same there is nothing to ask.
        fs::write(&path, "mine\n")?;
        assert_eq!(open(data.path(), &path)?.kept, None);
        assert_eq!(unsaved(data.path(), &path), None);
        Ok(())
    }

    #[test]
    fn a_library_of_one_file_has_nothing_else_in_it() -> Test {
        let dir = tempfile::tempdir()?;
        fs::create_dir_all(dir.path().join("Daily"))?;
        file(
            dir.path(),
            "Daily/2026-12-24.md",
            "# A changelog\n\nWords.\n",
        )?;
        file(dir.path(), "other.md", "# Other\n")?;
        let library = library::of_file(dir.path(), Path::new("Daily/2026-12-24.md"))?;
        assert_eq!(library.notes.len(), 1);
        assert_eq!(library.notes[0].title, "A changelog");
        assert_eq!(library.notes[0].daily, None);
        assert!(library.folders.is_empty());
        Ok(())
    }
}

//! Changing the notes folder: saving a note, and creating, renaming, moving and deleting
//! notes and folders (the plan, sections 3.5 and 3.6).
//!
//! Every function takes the notes folder and a path inside it, and refuses a path that
//! would leave the folder or that names a hidden file. Nothing here overwrites a file it
//! was not asked to: a new or renamed note whose name is taken gets ` 2`, ` 3` and so on.
//! Notes are written atomically, and deleting moves to the Trash.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};

use jiff::civil::Date;

use crate::dates::LocalTime;
use crate::library::Places;
use crate::{Error, Result, lang, note};

/// The name of a note that has no title yet.
pub const UNTITLED: &str = "Untitled";
/// The name a new folder starts with.
pub const NEW_FOLDER: &str = "New Folder";
/// The extension of a note the app creates.
const EXTENSION: &str = "md";
/// What a new note holds: a heading mark, ready for its title.
pub const NEW_NOTE_TEXT: &str = "# ";

fn refuse(action: &'static str, path: &Path, reason: &str) -> Error {
    Error::io(
        action,
        path,
        io::Error::new(ErrorKind::InvalidInput, reason),
    )
}

/// The full path of `rel` inside `root`. `rel` must be made of plain names only, none of
/// them hidden, so that it cannot leave the notes folder or reach a hidden file.
pub fn resolve(root: &Path, rel: &Path) -> Result<PathBuf> {
    for component in rel.components() {
        match component {
            Component::Normal(name) => {
                if name.to_string_lossy().starts_with('.') {
                    return Err(refuse(
                        lang::doing::to_use(),
                        rel,
                        lang::problems::hidden_files_are_not_notes(),
                    ));
                }
            }
            _ => {
                return Err(refuse(
                    lang::doing::to_use(),
                    rel,
                    lang::problems::the_path_is_not_inside_the(),
                ));
            }
        }
    }
    Ok(root.join(rel))
}

/// Whether two paths are the same file on disk. On a file system that ignores case,
/// `sam.md` and `Sam.md` are.
#[cfg(unix)]
fn same_file(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (fs::symlink_metadata(a), fs::symlink_metadata(b)) {
        (Ok(a), Ok(b)) => a.dev() == b.dev() && a.ino() == b.ino(),
        _ => false,
    }
}

/// `crates/web` builds this crate for a browser, where there are no files.
#[cfg(not(unix))]
fn same_file(a: &Path, b: &Path) -> bool {
    a == b
}

/// A name in `dir` that nothing else has: `stem.md`, then `stem 2.md`, `stem 3.md`.
/// `current`, the file being renamed, does not count as taking a name.
pub(crate) fn free_name(
    dir: &Path,
    stem: &str,
    extension: Option<&str>,
    current: Option<&Path>,
) -> PathBuf {
    let named = |stem: &str| match extension {
        Some(extension) => dir.join(format!("{stem}.{extension}")),
        None => dir.join(stem),
    };
    let free = |path: &Path| {
        fs::symlink_metadata(path).is_err()
            || current.is_some_and(|current| same_file(path, current))
    };
    let first = named(stem);
    if free(&first) {
        return first;
    }
    let mut number = 2u32;
    loop {
        let candidate = named(&format!("{stem} {number}"));
        if free(&candidate) {
            return candidate;
        }
        number += 1;
    }
}

fn rel_of(root: &Path, path: &Path) -> PathBuf {
    path.strip_prefix(root).unwrap_or(path).to_path_buf()
}

fn extension_of(path: &Path) -> Option<&str> {
    path.extension().and_then(|extension| extension.to_str())
}

// ----- Saving ----------------------------------------------------------------------------

/// What became of a save.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Saved {
    /// The file now holds the contents given.
    Written,
    /// The file had been changed by something else since it was last read, so it was
    /// left alone. This is what it holds now.
    Changed { on_disk: String },
}

/// Writes a note, unless the file has changed underneath the app.
///
/// `expected` is what the file held when the app last read or wrote it. If the file now
/// holds something else, a sync client or another editor has been at it, and nothing is
/// written: the caller keeps both versions (section 3.6). A file that has gone is simply
/// written again. `None` writes whatever is there.
pub fn save_note(path: &Path, contents: &str, expected: Option<&str>) -> Result<Saved> {
    if let Some(expected) = expected {
        match fs::read(path) {
            Ok(bytes) if bytes == expected.as_bytes() => {}
            Ok(bytes) => {
                return Ok(Saved::Changed {
                    on_disk: String::from_utf8_lossy(&bytes).into_owned(),
                });
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent)
                        .map_err(|error| Error::io(lang::doing::to_create(), parent, error))?;
                }
            }
            Err(error) => return Err(Error::io(lang::doing::to_read(), path, error)),
        }
        if path.exists() {
            crate::history::before_write(path, expected, contents);
        }
    }
    crate::fs::write_atomic(path, contents.as_bytes())?;
    Ok(Saved::Written)
}

/// The name of the copy that keeps the app's version when a note has changed on disk
/// under unsaved edits: `Title (conflict 2026-12-19 14.32)`.
pub fn conflict_stem(stem: &str, when: LocalTime) -> String {
    format!(
        "{stem} (conflict {} {:02}.{:02})",
        when.date, when.hour, when.minute
    )
}

/// The note that the conflict copy at `copy` was made from, by the copy's name: only the
/// app writes one of that form. `None` if it is not a conflict copy. Whether the note is
/// still there is not looked at.
pub fn conflict_original(copy: &Path) -> Option<PathBuf> {
    let stem = copy.file_stem()?.to_str()?;
    let (of, rest) = stem.rsplit_once(" (conflict ")?;
    let (when, number) = rest.split_once(')')?;
    // `2026-12-19 14.32`, and ` 2` after it for a second in the same minute.
    let form = when.len() == 16
        && when.bytes().enumerate().all(|(at, byte)| match at {
            4 | 7 => byte == b'-',
            10 => byte == b' ',
            13 => byte == b'.',
            _ => byte.is_ascii_digit(),
        });
    let numbered = number.is_empty()
        || number.strip_prefix(' ').is_some_and(|number| {
            !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
        });
    if of.is_empty() || !form || !numbered {
        return None;
    }
    let name = match copy.extension() {
        Some(extension) => format!("{of}.{}", extension.to_string_lossy()),
        None => of.to_owned(),
    };
    Some(copy.with_file_name(name))
}

/// The whole text of the note at `rel`, as the file has it.
pub fn read_whole(root: &Path, rel: &Path) -> Result<String> {
    let path = resolve(root, rel)?;
    fs::read_to_string(&path).map_err(|error| Error::io(lang::doing::to_read(), &path, error))
}

/// Saves `contents` beside the note at `rel` as its conflict copy, and returns the copy's
/// path inside the notes folder. A second conflict in the same minute gets ` 2`.
pub fn save_conflict_copy(
    root: &Path,
    rel: &Path,
    contents: &str,
    when: LocalTime,
) -> Result<PathBuf> {
    let path = resolve(root, rel)?;
    let dir = path.parent().unwrap_or(root);
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| UNTITLED.to_owned());
    let copy = free_name(
        dir,
        &conflict_stem(&stem, when),
        extension_of(&path).or(Some(EXTENSION)),
        None,
    );
    fs::create_dir_all(dir).map_err(|error| Error::io(lang::doing::to_create(), dir, error))?;
    crate::fs::write_atomic(&copy, contents.as_bytes())?;
    Ok(rel_of(root, &copy))
}

// ----- Notes -----------------------------------------------------------------------------

/// Where a new note in `folder` (a path inside the notes folder; empty for the top) goes,
/// as a path inside the notes folder: `Untitled.md`, or the first ` 2`, ` 3` that is free.
///
/// Nothing is made. A note begins with [`NEW_NOTE_TEXT`] on the sheet, and its first save
/// writes it, so one that is left with nothing in it leaves nothing behind.
pub fn new_note_place(root: &Path, folder: &Path) -> Result<PathBuf> {
    let dir = resolve(root, folder)?;
    Ok(rel_of(
        root,
        &free_name(&dir, UNTITLED, Some(EXTENSION), None),
    ))
}

/// Where a new note with this title goes in `folder`, as a path inside the notes folder:
/// `Title.md`, or the first ` 2`, ` 3` that is free. `None` when the title gives no name.
/// Nothing is made.
pub fn place_for(root: &Path, folder: &Path, title: &str) -> Result<Option<PathBuf>> {
    let dir = resolve(root, folder)?;
    let stem = note::file_stem(title);
    Ok(stem.map(|stem| rel_of(root, &free_name(&dir, &stem, Some(EXTENSION), None))))
}

/// Makes the note at `rel`, holding `text`. A note that is there already is left as it is,
/// and is a problem.
pub fn make_note(root: &Path, rel: &Path, text: &str) -> Result<()> {
    let path = resolve(root, rel)?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|error| Error::io(lang::doing::to_create(), dir, error))?;
    }
    if crate::fs::create_atomic(&path, text.as_bytes())? {
        return Ok(());
    }
    let taken = io::Error::from(ErrorKind::AlreadyExists);
    Err(Error::io(lang::doing::to_create(), &path, taken))
}

/// Whether the note at `rel` takes its file name from its title. A daily note does not:
/// its name is its date (the plan, section 3.2). Nor does a template, whose title is
/// mostly words to be filled in (section 3.32).
pub fn follows_title(places: Places, rel: &Path) -> bool {
    crate::library::daily_date(places.daily, rel).is_none()
        && !crate::template::is_template(places.templates, rel)
}

/// Gives the file of the note at `rel` another name and changes nothing in it, which is
/// how a template is renamed. Returns the new path inside the notes folder, or `None` if
/// that is its name already.
pub fn rename_file(root: &Path, rel: &Path, name: &str) -> Result<Option<PathBuf>> {
    rename_for_title(root, rel, name)
}

/// Renames the note at `rel` to the name its title asks for, and returns its new path
/// inside the notes folder, or `None` if it already has that name or the title gives no
/// name. A clash with another file adds ` 2`, ` 3` and so on. The note's text is not
/// touched.
///
/// The caller decides when the title has settled, and leaves daily notes alone.
pub fn rename_for_title(root: &Path, rel: &Path, title: &str) -> Result<Option<PathBuf>> {
    let Some(stem) = note::file_stem(title) else {
        return Ok(None);
    };
    let path = resolve(root, rel)?;
    if path.file_stem().and_then(|current| current.to_str()) == Some(stem.as_str()) {
        return Ok(None);
    }
    let dir = path.parent().unwrap_or(root);
    let target = free_name(
        dir,
        &stem,
        extension_of(&path).or(Some(EXTENSION)),
        Some(&path),
    );
    if target == path {
        return Ok(None);
    }
    // "Title 2" is this note's name already when "Title" belongs to another note.
    if same_file(&target, &path) && target.file_name() == path.file_name() {
        return Ok(None);
    }
    fs::rename(&path, &target)
        .map_err(|error| Error::io(lang::doing::to_rename(), &path, error))?;
    crate::history::moved(&path, &target);
    Ok(Some(rel_of(root, &target)))
}

/// Moves the note at `rel` into `folder` and returns its new path inside the notes
/// folder, or `None` if it is in that folder already. A clash adds ` 2`, ` 3` and so on.
pub fn move_note(root: &Path, rel: &Path, folder: &Path) -> Result<Option<PathBuf>> {
    let path = resolve(root, rel)?;
    let dir = resolve(root, folder)?;
    if path.parent() == Some(dir.as_path()) {
        return Ok(None);
    }
    if !dir.is_dir() {
        return Err(refuse(
            lang::doing::to_move_a_note_into(),
            &dir,
            lang::problems::it_is_not_a_folder(),
        ));
    }
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .ok_or_else(|| {
            refuse(
                lang::doing::to_move(),
                &path,
                lang::problems::it_has_no_name(),
            )
        })?;
    let target = free_name(&dir, &stem, extension_of(&path), None);
    fs::rename(&path, &target).map_err(|error| Error::io(lang::doing::to_move(), &path, error))?;
    crate::history::moved(&path, &target);
    Ok(Some(rel_of(root, &target)))
}

/// Moves the note at `rel` to `to`, both paths inside the notes folder, and returns where
/// it is: for taking back a move or a rename. The folder is made if it has gone since,
/// and a clash adds ` 2`, ` 3` and so on.
pub fn place_note(root: &Path, rel: &Path, to: &Path) -> Result<PathBuf> {
    let path = resolve(root, rel)?;
    let wanted = resolve(root, to)?;
    let dir = wanted.parent().unwrap_or(root);
    let stem = wanted
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .ok_or_else(|| {
            refuse(
                lang::doing::to_move(),
                &path,
                lang::problems::the_new_place_has_no_name(),
            )
        })?;
    fs::create_dir_all(dir).map_err(|error| Error::io(lang::doing::to_create(), dir, error))?;
    let target = free_name(dir, &stem, extension_of(&wanted), Some(&path));
    fs::rename(&path, &target).map_err(|error| Error::io(lang::doing::to_move(), &path, error))?;
    crate::history::moved(&path, &target);
    Ok(rel_of(root, &target))
}

/// A note given a new title: where it is now, and the line that holds its title before
/// and after, for taking it back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Retitled {
    pub rel: PathBuf,
    /// `None` when the note had no text.
    pub was: Option<String>,
    pub line: String,
}

/// Gives the note at `rel` a new title: the line that holds it, and the file name after
/// it (decision 6 in the plan). The caller leaves daily notes alone.
pub fn retitle_note(root: &Path, rel: &Path, title: &str) -> Result<Retitled> {
    let path = resolve(root, rel)?;
    let whole = crate::library::read_note(&path)?;
    let now = note::retitled(&whole, title);
    write_over(&path, &whole, &now)?;
    let line = |text: &str| note::title_line(text).map(|line| text[line].to_owned());
    Ok(Retitled {
        rel: rename_for_title(root, rel, title)?.unwrap_or_else(|| rel.to_path_buf()),
        was: line(&whole),
        line: line(&now).unwrap_or_default(),
    })
}

/// Puts the line that holds the title of the note at `rel` to `line`, if it is still
/// `expected`, and the note at `to`. Returns where the note is.
pub fn put_title_back(
    root: &Path,
    rel: &Path,
    expected: Option<&str>,
    line: Option<&str>,
    to: &Path,
) -> Result<PathBuf> {
    let path = resolve(root, rel)?;
    let whole = crate::library::read_note(&path)?;
    let now = note::with_title_line(&whole, expected, line).ok_or_else(|| title_changed(&path))?;
    write_over(&path, &whole, &now)?;
    place_note(root, rel, to)
}

/// Why a rename cannot be taken back: the title is no longer the one it was given.
pub fn title_changed(path: &Path) -> Error {
    refuse(
        lang::doing::to_rename(),
        path,
        lang::problems::its_title_has_been_changed_since(),
    )
}

/// Writes `now` over a note that was just read as `whole`.
fn write_over(path: &Path, whole: &str, now: &str) -> Result<()> {
    match save_note(path, now, Some(whole))? {
        Saved::Written => Ok(()),
        Saved::Changed { .. } => Err(changed_meanwhile(path)),
    }
}

/// Why a note was not written: it is not as it was when it was read.
pub fn changed_meanwhile(path: &Path) -> Error {
    refuse(
        lang::doing::to_save(),
        path,
        lang::problems::something_else_changed_it_at_the(),
    )
}

/// Makes a copy of the note at `rel` beside it and returns the copy's path. The copy is
/// called "Title copy", then "Title copy 2", in its heading and in its file name.
pub fn duplicate_note(root: &Path, rel: &Path) -> Result<PathBuf> {
    let path = resolve(root, rel)?;
    let whole = crate::library::read_note(&path)?;
    let title = note::title(&whole);
    let dir = path.parent().unwrap_or(root);
    let extension = extension_of(&path).unwrap_or(EXTENSION);
    let name = title.clone().unwrap_or_else(|| {
        path.file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_else(|| UNTITLED.to_owned())
    });
    let mut number = 1u32;
    loop {
        let ending = match number {
            1 => " copy".to_owned(),
            number => format!(" copy {number}"),
        };
        let copy = format!("{name}{ending}");
        // A long title's file name is cut short, and the ending with it: it is put back.
        let stem = note::file_stem(&copy)
            .filter(|stem| stem.ends_with(&ending))
            .unwrap_or_else(|| {
                let stem = note::file_stem(&name).unwrap_or_else(|| UNTITLED.to_owned());
                format!("{stem}{ending}")
            });
        let target = dir.join(format!("{stem}.{extension}"));
        let text = match title {
            Some(_) => note::retitled(&whole, &copy),
            None => whole.clone(),
        };
        // It fails if the name is taken, so nothing is ever written over.
        if crate::fs::create_atomic(&target, text.as_bytes())? {
            return Ok(rel_of(root, &target));
        }
        number += 1;
    }
}

/// A file from elsewhere that is now a note.
#[derive(Debug, PartialEq, Eq)]
pub struct Brought {
    /// The note's path inside the notes folder.
    pub rel: PathBuf,
    /// The addresses of files it names that are there and were not copied with it.
    pub left: Vec<String>,
}

/// Puts a copy of the file at `from`, which is somewhere else on the disk, into `folder`.
/// The pictures and documents it names are copied into `assets/`, filed under `date`, and
/// their addresses rewritten ([`crate::carried`]); every other byte is as it was. The
/// file itself is left as it is. A file that is not text is refused.
pub fn bring_in(root: &Path, from: &Path, folder: &Path, date: Date) -> Result<Brought> {
    let whole = crate::library::read_note(from)?;
    let dir = resolve(root, folder)?;
    fs::create_dir_all(&dir).map_err(|error| Error::io(lang::doing::to_create(), &dir, error))?;
    // Its own name, unless a wiki link could not say it or the app would not show it.
    let stem = from
        .file_stem()
        .and_then(|stem| note::file_stem(&stem.to_string_lossy()))
        .unwrap_or_else(|| UNTITLED.to_owned());
    let (whole, left) = crate::carried::carry(root, from, folder, &whole, date);
    let mut number = 1u32;
    loop {
        let name = match number {
            1 => format!("{stem}.{EXTENSION}"),
            number => format!("{stem} {number}.{EXTENSION}"),
        };
        let target = dir.join(name);
        // It fails if the name is taken, so nothing is ever written over.
        if crate::fs::create_atomic(&target, whole.as_bytes())? {
            return Ok(Brought {
                rel: rel_of(root, &target),
                left,
            });
        }
        number += 1;
    }
}

/// The path inside the notes folder of the file at `path`, if that is where it is. Both
/// are resolved first, so that a link or `/tmp` for `/private/tmp` makes no difference.
/// `None` for a file elsewhere, one that is not there, and a hidden one.
pub fn inside(root: &Path, path: &Path) -> Option<PathBuf> {
    let root = fs::canonicalize(root).ok()?;
    let path = fs::canonicalize(path).ok()?;
    let rel = path.strip_prefix(&root).ok()?.to_path_buf();
    resolve(&root, &rel).ok().map(|_| rel)
}

// ----- Folders ---------------------------------------------------------------------------

/// The characters a wiki link reads as its own marks: `#` starts a heading, `|` the
/// shown text, and brackets open and close the link. A title's file name leaves them out
/// ([`note::file_stem`]), and a folder name given in the app may not hold them, because
/// a link that has to name the folder would not find its note: `[[Z# work/Kickoff]]` is
/// the heading "work/Kickoff" of a note "Z".
const LINK_MARKS: [char; 4] = ['#', '|', '[', ']'];

/// A folder name as typed, checked: trimmed, not empty, not hidden, one name and not a
/// path, and without the marks a wiki link reads as its own (`#`, `|`, `[` and `]`).
pub fn folder_name(name: &str) -> std::result::Result<&str, &'static str> {
    let name = plain_folder_name(name)?;
    if name.contains(LINK_MARKS) {
        Err(lang::problems::a_folder_name_cannot_contain_or())
    } else {
        Ok(name)
    }
}

/// A folder name as a setting holds it: checked as [`folder_name`] checks a typed one,
/// but with a wiki link's marks allowed. A daily folder or an assistant's folder named
/// with them before they were refused is still the folder the setting names, and does
/// not quietly become the default. A name being given goes through [`folder_name`].
pub fn plain_folder_name(name: &str) -> std::result::Result<&str, &'static str> {
    let name = name.trim();
    if name.is_empty() {
        Err(lang::problems::a_folder_needs_a_name())
    } else if name.starts_with('.') {
        Err(lang::problems::a_name_that_starts_with_a())
    } else if name.contains(['/', ':']) || name.chars().any(char::is_control) {
        Err(lang::problems::a_folder_name_cannot_contain_or_phrase())
    } else {
        Ok(name)
    }
}

/// Creates a folder called "New Folder" in `parent` (a path inside the notes folder;
/// empty for the top) and returns its path inside the notes folder. A clash adds ` 2`.
pub fn create_folder(root: &Path, parent: &Path) -> Result<PathBuf> {
    create_folder_called(root, parent, NEW_FOLDER)
}

/// The same, called `name`, which is one of the app's own.
pub(crate) fn create_folder_called(root: &Path, parent: &Path, name: &str) -> Result<PathBuf> {
    let dir = resolve(root, parent)?;
    let mut number = 1u32;
    loop {
        let name = if number == 1 {
            name.to_owned()
        } else {
            format!("{name} {number}")
        };
        let path = dir.join(name);
        // `create_dir` fails if the name is taken.
        match fs::create_dir(&path) {
            Ok(()) => return Ok(rel_of(root, &path)),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => number += 1,
            Err(error) => return Err(Error::io(lang::doing::to_create(), &path, error)),
        }
    }
}

/// Makes a folder in `parent` with the name it has been given, and returns its path inside the
/// notes folder. As with a renamed one, a name that is taken is an error the user can act on.
pub fn create_folder_named(root: &Path, parent: &Path, name: &str) -> Result<PathBuf> {
    let dir = resolve(root, parent)?;
    let name =
        folder_name(name).map_err(|reason| refuse(lang::doing::to_create(), &dir, reason))?;
    let path = dir.join(name);
    fs::create_dir(&path).map_err(|error| {
        let error = if error.kind() == ErrorKind::AlreadyExists {
            let taken = lang::problems::there_is_already_something_called_here(name);
            io::Error::new(ErrorKind::AlreadyExists, taken)
        } else {
            error
        };
        Error::io(lang::doing::to_create(), &path, error)
    })?;
    Ok(rel_of(root, &path))
}

/// Renames the folder at `rel` and returns its new path inside the notes folder, or
/// `None` if that is its name already. Unlike a note, a folder is never given another
/// name than the one asked for: a clash is an error the user can act on.
pub fn rename_folder(root: &Path, rel: &Path, name: &str) -> Result<Option<PathBuf>> {
    let path = resolve(root, rel)?;
    if rel.as_os_str().is_empty() || !path.is_dir() {
        return Err(refuse(
            lang::doing::to_rename(),
            &path,
            lang::problems::it_is_not_a_folder(),
        ));
    }
    let name =
        folder_name(name).map_err(|reason| refuse(lang::doing::to_rename(), &path, reason))?;
    if path.file_name().and_then(|current| current.to_str()) == Some(name) {
        return Ok(None);
    }
    let target = path.parent().unwrap_or(root).join(name);
    if fs::symlink_metadata(&target).is_ok() && !same_file(&target, &path) {
        return Err(Error::io(
            lang::doing::to_rename(),
            &path,
            io::Error::new(
                ErrorKind::AlreadyExists,
                lang::problems::there_is_already_something_called_here(name),
            ),
        ));
    }
    fs::rename(&path, &target)
        .map_err(|error| Error::io(lang::doing::to_rename(), &path, error))?;
    crate::history::moved(&path, &target);
    Ok(Some(rel_of(root, &target)))
}

/// Moves the folder at `rel`, with everything in it, into the folder at `into`, which is
/// empty for the top of the notes folder. Returns the folder's new path inside the notes
/// folder, or `None` if it is in `into` already.
///
/// A folder cannot be moved into itself or into a folder inside it. As with a rename,
/// a clash is an error the user can act on: the folder is never given another name.
pub fn move_folder(root: &Path, rel: &Path, into: &Path) -> Result<Option<PathBuf>> {
    let path = resolve(root, rel)?;
    if rel.as_os_str().is_empty() || !path.is_dir() {
        return Err(refuse(
            lang::doing::to_move(),
            &path,
            lang::problems::it_is_not_a_folder(),
        ));
    }
    let target_dir = resolve(root, into)?;
    if !target_dir.is_dir() {
        return Err(refuse(
            lang::doing::to_move(),
            &path,
            lang::problems::the_place_to_move_it_to(),
        ));
    }
    if into.starts_with(rel) {
        return Err(refuse(
            lang::doing::to_move(),
            &path,
            lang::problems::a_folder_cannot_be_moved_into(),
        ));
    }
    if rel.parent() == Some(into) {
        return Ok(None);
    }
    let Some(name) = path.file_name() else {
        return Err(refuse(
            lang::doing::to_move(),
            &path,
            lang::problems::it_has_no_name(),
        ));
    };
    let target = target_dir.join(name);
    // Anything there already is in the way, whatever its case: the Mac's file system
    // would take a folder that differs only in case for the same one.
    if fs::symlink_metadata(&target).is_ok() {
        return Err(Error::io(
            lang::doing::to_move(),
            &path,
            io::Error::new(
                ErrorKind::AlreadyExists,
                lang::problems::there_is_already_something_called_there(name.to_string_lossy()),
            ),
        ));
    }
    fs::rename(&path, &target).map_err(|error| Error::io(lang::doing::to_move(), &path, error))?;
    crate::history::moved(&path, &target);
    Ok(Some(rel_of(root, &target)))
}

/// Moves the folder at `rel` to `to`, both paths inside the notes folder: for taking back
/// a move or a rename. The folder it goes into is made if it has gone since. As with a
/// rename, a clash is an error.
pub fn place_folder(root: &Path, rel: &Path, to: &Path) -> Result<PathBuf> {
    let path = resolve(root, rel)?;
    let target = resolve(root, to)?;
    if rel.as_os_str().is_empty() || to.as_os_str().is_empty() || !path.is_dir() {
        return Err(refuse(
            lang::doing::to_move(),
            &path,
            lang::problems::it_is_not_a_folder(),
        ));
    }
    if to != rel && to.starts_with(rel) {
        return Err(refuse(
            lang::doing::to_move(),
            &path,
            lang::problems::a_folder_cannot_be_moved_into(),
        ));
    }
    if fs::symlink_metadata(&target).is_ok() && !same_file(&target, &path) {
        return Err(Error::io(
            lang::doing::to_move(),
            &path,
            io::Error::new(
                ErrorKind::AlreadyExists,
                lang::problems::there_is_something_else_in_its(),
            ),
        ));
    }
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| Error::io(lang::doing::to_create(), parent, error))?;
    }
    fs::rename(&path, &target).map_err(|error| Error::io(lang::doing::to_move(), &path, error))?;
    crate::history::moved(&path, &target);
    Ok(rel_of(root, &target))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dates;

    fn temporary() -> Result<tempfile::TempDir> {
        tempfile::tempdir().map_err(|e| Error::io("create", Path::new("a temporary folder"), e))
    }

    fn write(root: &Path, rel: &str, text: &str) -> Result<()> {
        let path = root.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| Error::io("create", parent, e))?;
        }
        fs::write(&path, text).map_err(|e| Error::io("write", &path, e))
    }

    fn read(root: &Path, rel: &str) -> Option<String> {
        fs::read_to_string(root.join(rel)).ok()
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .into_iter()
            .flatten()
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    fn when() -> Result<LocalTime> {
        let date = dates::Date::new(2026, 12, 19).map_err(|e| Error::Format {
            what: "a date",
            path: PathBuf::new(),
            detail: e.to_string(),
        })?;
        Ok(LocalTime {
            date,
            hour: 14,
            minute: 32,
        })
    }

    #[test]
    fn paths_that_leave_the_notes_folder_or_are_hidden_are_refused() {
        let root = Path::new("/notes");
        assert_eq!(
            resolve(root, Path::new("Work/Plan.md")).ok(),
            Some(PathBuf::from("/notes/Work/Plan.md"))
        );
        assert_eq!(resolve(root, Path::new("")).ok(), Some(root.join("")));
        for bad in [
            "../other/Plan.md",
            "Work/../../Plan.md",
            "/etc/hosts",
            ".git/config",
            "Work/.hidden.md",
            "./Plan.md",
        ] {
            assert!(resolve(root, Path::new(bad)).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_save_writes_the_file_and_leaves_no_temporary_file() -> Result<()> {
        let dir = temporary()?;
        write(dir.path(), "One.md", "# One\n")?;
        let path = dir.path().join("One.md");
        assert_eq!(
            save_note(&path, "# One\n\nMore.\n", Some("# One\n"))?,
            Saved::Written
        );
        assert_eq!(
            read(dir.path(), "One.md").as_deref(),
            Some("# One\n\nMore.\n")
        );
        assert_eq!(names(dir.path()), ["One.md"]);
        Ok(())
    }

    #[test]
    fn a_save_leaves_a_file_alone_that_changed_on_disk() -> Result<()> {
        let dir = temporary()?;
        write(dir.path(), "One.md", "# One\n\nFrom the sync client.\n")?;
        let path = dir.path().join("One.md");
        let saved = save_note(&path, "# One\n\nFrom the app.\n", Some("# One\n"))?;
        assert_eq!(
            saved,
            Saved::Changed {
                on_disk: "# One\n\nFrom the sync client.\n".into()
            }
        );
        assert_eq!(
            read(dir.path(), "One.md").as_deref(),
            Some("# One\n\nFrom the sync client.\n")
        );
        Ok(())
    }

    #[test]
    fn a_save_writes_again_a_file_that_has_gone() -> Result<()> {
        let dir = temporary()?;
        let path = dir.path().join("Gone").join("One.md");
        assert_eq!(
            save_note(&path, "# One\n", Some("# One\n"))?,
            Saved::Written
        );
        assert_eq!(read(dir.path(), "Gone/One.md").as_deref(), Some("# One\n"));
        Ok(())
    }

    #[test]
    fn front_matter_and_line_endings_come_back_byte_for_byte() -> Result<()> {
        let dir = temporary()?;
        let original = "\u{feff}---\r\ntitle: \"Kept: as it is\"\r\ntags: [a, b]\r\n---\r\n# Northwind\r\n\r\nRenewal is due.\r\n";
        write(dir.path(), "Northwind.md", original)?;
        let path = dir.path().join("Northwind.md");

        // As the app does it: read, show without the marks, edit the body, put them back.
        let on_disk = crate::library::read_note(&path)?;
        let (text, format) = crate::text::decode(&on_disk);
        assert!(!text.contains('\r'));
        let edited = format!("{text}Ask about the add-on.\n");
        let contents = crate::text::encode(&edited, format);
        assert_eq!(save_note(&path, &contents, Some(&on_disk))?, Saved::Written);

        let saved = fs::read(&path).map_err(|e| Error::io("read", &path, e))?;
        let expected = format!("{original}Ask about the add-on.\r\n");
        assert_eq!(saved, expected.as_bytes());
        // Saving with no edit at all changes nothing.
        let untouched = crate::text::encode(&text, format);
        assert_eq!(untouched, original);
        Ok(())
    }

    #[test]
    fn a_conflict_copy_names_the_note_it_came_from() {
        let of = |copy: &str| conflict_original(Path::new(copy));
        let plan = Some(PathBuf::from("Work/Plan.md"));
        assert_eq!(of("Work/Plan (conflict 2026-12-19 14.32).md"), plan);
        assert_eq!(of("Work/Plan (conflict 2026-12-19 14.32) 2.md"), plan);
        // A copy of a copy is the first copy's.
        assert_eq!(
            of("Plan (conflict 2026-12-19 14.32) (conflict 2026-12-20 09.00).markdown"),
            Some(PathBuf::from("Plan (conflict 2026-12-19 14.32).markdown"))
        );
        for other in [
            "Work/Plan.md",
            "Plan (conflict).md",
            "Plan (conflict of interest).md",
            "Plan (conflict 2026-12-19 14.32) and more.md",
            "Plan (conflict 2026-12-19 14:32).md",
            " (conflict 2026-12-19 14.32).md",
        ] {
            assert_eq!(of(other), None, "{other}");
        }
    }

    #[test]
    fn a_conflict_copy_is_saved_beside_the_note() -> Result<()> {
        let dir = temporary()?;
        write(dir.path(), "Work/Plan.md", "# Plan\n\nTheirs.\n")?;
        let rel = Path::new("Work/Plan.md");
        let copy = save_conflict_copy(dir.path(), rel, "# Plan\n\nMine.\n", when()?)?;
        assert_eq!(
            copy,
            PathBuf::from("Work/Plan (conflict 2026-12-19 14.32).md")
        );
        assert_eq!(
            read(dir.path(), "Work/Plan.md").as_deref(),
            Some("# Plan\n\nTheirs.\n")
        );
        assert_eq!(
            fs::read_to_string(dir.path().join(&copy)).ok().as_deref(),
            Some("# Plan\n\nMine.\n")
        );
        // A second conflict in the same minute keeps both copies.
        let second = save_conflict_copy(dir.path(), rel, "# Plan\n\nMine again.\n", when()?)?;
        assert_eq!(
            second,
            PathBuf::from("Work/Plan (conflict 2026-12-19 14.32) 2.md")
        );
        assert_eq!(names(&dir.path().join("Work")).len(), 3);
        Ok(())
    }

    #[test]
    fn a_new_note_is_untitled_and_makes_nothing_until_it_is_saved() -> Result<()> {
        let dir = temporary()?;
        let place = |folder: &str| new_note_place(dir.path(), Path::new(folder));
        assert_eq!(place("")?, PathBuf::from("Untitled.md"));
        assert_eq!(place("")?, PathBuf::from("Untitled.md"));
        assert!(names(dir.path()).is_empty());
        // Its first save is told what the sheet began with, and there is no file yet. The
        // folder is made with it if it is not there, as Inbox may not be.
        let first = place("Inbox")?;
        assert_eq!(first, PathBuf::from("Inbox/Untitled.md"));
        assert_eq!(
            save_note(&dir.path().join(&first), "# Shed\n", Some(NEW_NOTE_TEXT))?,
            Saved::Written
        );
        assert_eq!(
            read(dir.path(), "Inbox/Untitled.md").as_deref(),
            Some("# Shed\n")
        );
        // The name is taken now, by this note or by any other.
        assert_eq!(place("Inbox")?, PathBuf::from("Inbox/Untitled 2.md"));
        assert_eq!(
            save_note(&dir.path().join(&first), "# Mine\n", Some(NEW_NOTE_TEXT))?,
            Saved::Changed {
                on_disk: "# Shed\n".into()
            }
        );
        assert!(place("../outside").is_err());
        Ok(())
    }

    #[test]
    fn a_note_is_renamed_to_its_title() -> Result<()> {
        let dir = temporary()?;
        write(
            dir.path(),
            "Inbox/Untitled.md",
            "# Shopping: Friday/Saturday\n",
        )?;
        let rel = Path::new("Inbox/Untitled.md");
        let renamed = rename_for_title(dir.path(), rel, "Shopping: Friday/Saturday")?;
        assert_eq!(
            renamed,
            Some(PathBuf::from("Inbox/Shopping FridaySaturday.md"))
        );
        assert_eq!(
            names(&dir.path().join("Inbox")),
            ["Shopping FridaySaturday.md"]
        );
        // The text is the user's and is not touched by a rename.
        assert_eq!(
            read(dir.path(), "Inbox/Shopping FridaySaturday.md").as_deref(),
            Some("# Shopping: Friday/Saturday\n")
        );
        Ok(())
    }

    #[test]
    fn a_daily_note_keeps_its_date_for_a_name() {
        assert!(!follows_title(
            Places::default(),
            Path::new("Daily/2026-12-19.md")
        ));
        assert!(!follows_title(
            Places::default(),
            Path::new("Templates/Meeting.md")
        ));
        assert!(follows_title(
            Places::default(),
            Path::new("Daily/Notes on the week.md")
        ));
        assert!(follows_title(
            Places::default(),
            Path::new("Work/2026-12-19.md")
        ));
        assert!(follows_title(Places::default(), Path::new("Plan.md")));
    }

    #[test]
    fn a_rename_that_changes_nothing_does_nothing() -> Result<()> {
        let dir = temporary()?;
        write(dir.path(), "Plan.md", "# Plan\n")?;
        write(dir.path(), "Untitled.md", "# \n")?;
        assert_eq!(
            rename_for_title(dir.path(), Path::new("Plan.md"), "Plan")?,
            None
        );
        // A title that gives no file name leaves the name alone.
        assert_eq!(
            rename_for_title(dir.path(), Path::new("Untitled.md"), " / ")?,
            None
        );
        assert_eq!(names(dir.path()), ["Plan.md", "Untitled.md"]);
        Ok(())
    }

    #[test]
    fn a_clash_adds_a_number_and_is_stable() -> Result<()> {
        let dir = temporary()?;
        write(dir.path(), "Plan.md", "# Plan\n\nThe first.\n")?;
        write(dir.path(), "Untitled.md", "# Plan\n\nThe second.\n")?;
        write(dir.path(), "Untitled 2.md", "# Plan\n\nThe third.\n")?;
        let second = rename_for_title(dir.path(), Path::new("Untitled.md"), "Plan")?;
        assert_eq!(second, Some(PathBuf::from("Plan 2.md")));
        let third = rename_for_title(dir.path(), Path::new("Untitled 2.md"), "Plan")?;
        assert_eq!(third, Some(PathBuf::from("Plan 3.md")));
        // Asked again, the numbered note keeps its name: it does not climb to "Plan 4".
        assert_eq!(
            rename_for_title(dir.path(), Path::new("Plan 2.md"), "Plan")?,
            None
        );
        assert_eq!(
            read(dir.path(), "Plan.md").as_deref(),
            Some("# Plan\n\nThe first.\n")
        );
        assert_eq!(names(dir.path()), ["Plan 2.md", "Plan 3.md", "Plan.md"]);
        Ok(())
    }

    #[test]
    fn a_change_of_capitals_alone_renames_the_note() -> Result<()> {
        let dir = temporary()?;
        write(dir.path(), "sam.md", "# Sam\n")?;
        let renamed = rename_for_title(dir.path(), Path::new("sam.md"), "Sam")?;
        assert_eq!(renamed, Some(PathBuf::from("Sam.md")));
        assert_eq!(names(dir.path()), ["Sam.md"]);
        Ok(())
    }

    #[test]
    fn the_extension_is_kept() -> Result<()> {
        let dir = temporary()?;
        write(dir.path(), "old.markdown", "# New\n")?;
        let renamed = rename_for_title(dir.path(), Path::new("old.markdown"), "New")?;
        assert_eq!(renamed, Some(PathBuf::from("New.markdown")));
        Ok(())
    }

    #[test]
    fn a_note_moves_between_folders_without_replacing_another() -> Result<()> {
        let dir = temporary()?;
        write(dir.path(), "Inbox/Call.md", "# Call\n\nFrom the inbox.\n")?;
        write(dir.path(), "Work/Call.md", "# Call\n\nAlready here.\n")?;
        write(dir.path(), "Work/Projects/Kickoff.md", "# Kickoff\n")?;
        let rel = Path::new("Inbox/Call.md");
        assert_eq!(move_note(dir.path(), rel, Path::new("Inbox"))?, None);
        let moved = move_note(dir.path(), rel, Path::new("Work"))?;
        assert_eq!(moved, Some(PathBuf::from("Work/Call 2.md")));
        assert_eq!(
            read(dir.path(), "Work/Call.md").as_deref(),
            Some("# Call\n\nAlready here.\n")
        );
        assert_eq!(
            read(dir.path(), "Work/Call 2.md").as_deref(),
            Some("# Call\n\nFrom the inbox.\n")
        );
        assert!(names(&dir.path().join("Inbox")).is_empty());
        // To the top of the notes folder.
        let top = move_note(
            dir.path(),
            Path::new("Work/Projects/Kickoff.md"),
            Path::new(""),
        )?;
        assert_eq!(top, Some(PathBuf::from("Kickoff.md")));
        // Not into a folder that is not there, and not out of the notes folder.
        assert!(move_note(dir.path(), Path::new("Kickoff.md"), Path::new("Nowhere")).is_err());
        assert!(move_note(dir.path(), Path::new("Kickoff.md"), Path::new("..")).is_err());
        assert!(read(dir.path(), "Kickoff.md").is_some());
        Ok(())
    }

    #[test]
    fn folders_are_created_and_renamed() -> Result<()> {
        let dir = temporary()?;
        assert_eq!(
            create_folder(dir.path(), Path::new(""))?,
            PathBuf::from("New Folder")
        );
        assert_eq!(
            create_folder(dir.path(), Path::new(""))?,
            PathBuf::from("New Folder 2")
        );
        assert_eq!(
            create_folder(dir.path(), Path::new("New Folder"))?,
            PathBuf::from("New Folder/New Folder")
        );
        write(dir.path(), "New Folder/Note.md", "# Note\n")?;

        let renamed = rename_folder(dir.path(), Path::new("New Folder"), "  Work  ")?;
        assert_eq!(renamed, Some(PathBuf::from("Work")));
        // What was in it came with it.
        assert_eq!(
            read(dir.path(), "Work/Note.md").as_deref(),
            Some("# Note\n")
        );
        assert_eq!(rename_folder(dir.path(), Path::new("Work"), "Work")?, None);
        assert_eq!(
            rename_folder(dir.path(), Path::new("Work"), "work")?,
            Some(PathBuf::from("work"))
        );
        Ok(())
    }

    #[test]
    fn a_folder_moves_with_everything_in_it() -> Result<()> {
        let dir = temporary()?;
        let root = dir.path();
        write(root, "Work/Plan.md", "# Plan\n")?;
        write(root, "Work/Projects/Kickoff.md", "# Kickoff\n")?;
        write(root, "Work/pictures/a.png", "png")?;
        write(root, "Archive/Old.md", "# Old\n")?;

        // Into another folder.
        assert_eq!(
            move_folder(root, Path::new("Work"), Path::new("Archive"))?,
            Some(PathBuf::from("Archive/Work"))
        );
        assert_eq!(
            read(root, "Archive/Work/Plan.md").as_deref(),
            Some("# Plan\n")
        );
        assert_eq!(
            read(root, "Archive/Work/Projects/Kickoff.md").as_deref(),
            Some("# Kickoff\n")
        );
        assert_eq!(
            read(root, "Archive/Work/pictures/a.png").as_deref(),
            Some("png")
        );
        assert!(!root.join("Work").exists());

        // A folder inside it, out to the top of the notes folder.
        assert_eq!(
            move_folder(root, Path::new("Archive/Work/Projects"), Path::new(""))?,
            Some(PathBuf::from("Projects"))
        );
        assert_eq!(
            read(root, "Projects/Kickoff.md").as_deref(),
            Some("# Kickoff\n")
        );

        // Where it is already: nothing to do, and nothing is touched.
        assert_eq!(
            move_folder(root, Path::new("Projects"), Path::new(""))?,
            None
        );
        assert_eq!(
            move_folder(root, Path::new("Archive/Work"), Path::new("Archive"))?,
            None
        );
        Ok(())
    }

    #[test]
    fn a_folder_move_that_cannot_be_done_says_why_and_moves_nothing() -> Result<()> {
        let dir = temporary()?;
        let root = dir.path();
        write(root, "Work/Projects/Kickoff.md", "# Kickoff\n")?;
        write(root, "Archive/Work/Other.md", "# Other\n")?;
        write(root, "Note.md", "# Note\n")?;
        let refused = |rel: &str, into: &str| {
            move_folder(root, Path::new(rel), Path::new(into))
                .err()
                .map(|error| error.to_string())
                .unwrap_or_default()
        };

        // Into itself, or into a folder inside it.
        assert!(refused("Work", "Work").contains("into itself"));
        assert!(refused("Work", "Work/Projects").contains("into itself"));
        // Something of that name is there already.
        assert!(refused("Work", "Archive").contains("already something called Work"));
        // Not folders, and not inside the notes folder.
        assert!(refused("Note.md", "Archive").contains("not a folder"));
        assert!(refused("Work", "Note.md").contains("not a folder"));
        assert!(refused("Work", "Missing").contains("not a folder"));
        assert!(!refused("", "Archive").is_empty());
        assert!(!refused("Work", "../elsewhere").is_empty());
        assert!(!refused("../elsewhere", "Archive").is_empty());

        // Nothing moved.
        assert_eq!(
            read(root, "Work/Projects/Kickoff.md").as_deref(),
            Some("# Kickoff\n")
        );
        assert_eq!(
            read(root, "Archive/Work/Other.md").as_deref(),
            Some("# Other\n")
        );
        Ok(())
    }

    #[test]
    fn a_folder_rename_that_cannot_be_done_says_why() -> Result<()> {
        let dir = temporary()?;
        write(dir.path(), "Work/Note.md", "# Note\n")?;
        write(dir.path(), "Personal/Other.md", "# Other\n")?;
        let message = |name: &str| {
            rename_folder(dir.path(), Path::new("Work"), name)
                .err()
                .map(|error| error.to_string())
                .unwrap_or_default()
        };
        assert!(message("Personal").contains("already something called Personal"));
        assert!(message("").contains("needs a name"));
        assert!(message("a/b").contains("cannot contain"));
        assert!(message(".hidden").contains("full stop"));
        for marked in ["C# work", "A | B", "[x] work", "Work ]] old", "Work [[2]]"] {
            assert!(message(marked).contains("wiki link"), "{marked:?}");
        }
        // Nothing moved.
        assert_eq!(names(dir.path()), ["Personal", "Work"]);
        // The notes folder itself is not a folder in it.
        assert!(rename_folder(dir.path(), Path::new(""), "Other").is_err());
        assert!(rename_folder(dir.path(), Path::new("Work/Note.md"), "Other").is_err());
        Ok(())
    }

    #[test]
    fn a_folder_name_holds_none_of_a_wiki_link_s_marks() {
        for marked in [
            "C# work",
            "Issue #42",
            "A | B",
            "[x] work",
            "work ]]",
            "Q[3]",
        ] {
            assert!(folder_name(marked).is_err(), "{marked:?}");
            // A setting that already names such a folder still names it.
            assert_eq!(plain_folder_name(marked), Ok(marked), "{marked:?}");
        }
        assert_eq!(folder_name("  Q3 plans  "), Ok("Q3 plans"));
        // What both refuse.
        for refused in ["", " ", ".hidden", "a/b", "a:b", "a\tb"] {
            assert!(folder_name(refused).is_err(), "{refused:?}");
            assert!(plain_folder_name(refused).is_err(), "{refused:?}");
        }
    }

    #[test]
    fn a_note_goes_back_to_where_it_was() -> Result<()> {
        let dir = temporary()?;
        let root = dir.path();
        write(root, "Inbox/Plan 2.md", "one")?;
        // Its folder has gone since, and is made again.
        let at = place_note(
            root,
            Path::new("Inbox/Plan 2.md"),
            Path::new("Work/Plan.md"),
        )?;
        assert_eq!(at, Path::new("Work/Plan.md"));
        // Its name has been taken since: neither note is lost.
        write(root, "Inbox/Plan.md", "two")?;
        let at = place_note(root, Path::new("Inbox/Plan.md"), Path::new("Work/Plan.md"))?;
        assert_eq!(at, Path::new("Work/Plan 2.md"));
        assert_eq!(read(root, "Work/Plan.md").as_deref(), Some("one"));
        assert_eq!(read(root, "Work/Plan 2.md").as_deref(), Some("two"));
        assert!(place_note(root, Path::new("Work/Plan.md"), Path::new("../Plan.md")).is_err());
        Ok(())
    }

    #[test]
    fn a_folder_goes_back_unless_something_is_there() -> Result<()> {
        let dir = temporary()?;
        let root = dir.path();
        write(root, "Old/Work/Plan.md", "one")?;
        let at = place_folder(root, Path::new("Old/Work"), Path::new("New/Job"))?;
        assert_eq!(at, Path::new("New/Job"));
        assert_eq!(read(root, "New/Job/Plan.md").as_deref(), Some("one"));
        write(root, "Work/Other.md", "two")?;
        assert!(place_folder(root, Path::new("New/Job"), Path::new("Work")).is_err());
        assert!(place_folder(root, Path::new("New"), Path::new("New/Job/New")).is_err());
        assert_eq!(read(root, "New/Job/Plan.md").as_deref(), Some("one"));
        Ok(())
    }

    #[test]
    fn a_rename_changes_the_title_and_the_file_and_can_be_taken_back() -> Result<()> {
        let dir = temporary()?;
        let root = dir.path();
        // The file is not named by the title to begin with, and it ends its lines as
        // Windows does.
        let first = "---\ntags: [a]\n---\r\n# **Plan**\r\nText\r\n";
        write(root, "Work/meeting-notes.md", first)?;
        let done = retitle_note(root, Path::new("Work/meeting-notes.md"), "Kickoff")?;
        assert_eq!(done.rel, Path::new("Work/Kickoff.md"));
        assert_eq!(
            read(root, "Work/Kickoff.md").as_deref(),
            Some("---\ntags: [a]\n---\r\n# Kickoff\r\nText\r\n")
        );
        let to = Path::new("Work/meeting-notes.md");
        let at = put_title_back(root, &done.rel, Some(&done.line), done.was.as_deref(), to)?;
        assert_eq!(at, to);
        assert_eq!(read(root, "Work/meeting-notes.md").as_deref(), Some(first));

        // A title that was changed in between is left as it is, and so is the file.
        let done = retitle_note(root, to, "Kickoff")?;
        write(root, "Work/Kickoff.md", "# Something else\n")?;
        assert!(
            put_title_back(root, &done.rel, Some(&done.line), done.was.as_deref(), to).is_err()
        );
        assert_eq!(
            read(root, "Work/Kickoff.md").as_deref(),
            Some("# Something else\n")
        );
        Ok(())
    }

    #[test]
    fn a_copy_has_a_title_and_a_file_name_of_its_own() -> Result<()> {
        let dir = temporary()?;
        let root = dir.path();
        write(root, "Work/Plan.md", "# Plan\n\nText\n")?;
        let plan = Path::new("Work/Plan.md");
        assert_eq!(duplicate_note(root, plan)?, Path::new("Work/Plan copy.md"));
        assert_eq!(
            duplicate_note(root, plan)?,
            Path::new("Work/Plan copy 2.md")
        );
        assert_eq!(
            read(root, "Work/Plan copy 2.md").as_deref(),
            Some("# Plan copy 2\n\nText\n")
        );
        assert_eq!(
            read(root, "Work/Plan.md").as_deref(),
            Some("# Plan\n\nText\n")
        );

        // No text to give a title to: the file name alone.
        write(root, "Empty.md", "")?;
        assert_eq!(
            duplicate_note(root, Path::new("Empty.md"))?,
            Path::new("Empty copy.md")
        );
        assert_eq!(read(root, "Empty copy.md").as_deref(), Some(""));

        // A title too long for a file name.
        let long = "word ".repeat(30);
        write(root, "Long.md", &format!("# {long}\n"))?;
        let one = duplicate_note(root, Path::new("Long.md"))?;
        let two = duplicate_note(root, Path::new("Long.md"))?;
        assert!(one.to_string_lossy().ends_with(" copy.md"));
        assert!(two.to_string_lossy().ends_with(" copy 2.md"));
        Ok(())
    }

    #[test]
    fn a_file_from_elsewhere_is_copied_and_left_as_it_is() -> Result<()> {
        let dir = temporary()?;
        let away = temporary()?;
        let root = dir.path();
        let whole = "---\r\nkind: x\r\n---\r\nText\r\n";
        write(away.path(), "Plan #1.markdown", whole)?;
        let from = away.path().join("Plan #1.markdown");
        let inbox = Path::new("Inbox");
        let date = jiff::civil::date(2026, 12, 26);
        let first = bring_in(root, &from, inbox, date)?.rel;
        let second = bring_in(root, &from, inbox, date)?.rel;
        assert_eq!(first, Path::new("Inbox/Plan 1.md"));
        assert_eq!(second, Path::new("Inbox/Plan 1 2.md"));
        assert_eq!(
            read(root, "Inbox/Plan 1.md").as_deref(),
            Some("---\r\nkind: x\r\n---\r\nText\r\n")
        );
        assert_eq!(
            read(away.path(), "Plan #1.markdown").as_deref(),
            Some(whole)
        );

        // Not text, and not there.
        let picture = away.path().join("picture.md");
        fs::write(&picture, [0xff, 0xfe, 0x00]).map_err(|e| Error::io("write", &picture, e))?;
        assert!(bring_in(root, &picture, inbox, date).is_err());
        assert!(bring_in(root, &away.path().join("gone.md"), inbox, date).is_err());
        Ok(())
    }

    #[test]
    fn a_path_is_inside_the_notes_folder_only_if_the_file_is() -> Result<()> {
        let dir = temporary()?;
        let away = temporary()?;
        let root = dir.path();
        write(root, "Work/Plan.md", "Text")?;
        write(root, ".hidden/Plan.md", "Text")?;
        write(away.path(), "Plan.md", "Text")?;
        assert_eq!(
            inside(root, &root.join("Work/../Work/Plan.md")).as_deref(),
            Some(Path::new("Work/Plan.md"))
        );
        assert_eq!(inside(root, &root.join("Gone.md")), None);
        assert_eq!(inside(root, &root.join(".hidden/Plan.md")), None);
        assert_eq!(inside(root, &away.path().join("Plan.md")), None);
        // A link in the notes folder to a file elsewhere is that file.
        std::os::unix::fs::symlink(away.path().join("Plan.md"), root.join("Link.md"))
            .map_err(|e| Error::io("link", root, e))?;
        assert_eq!(inside(root, &root.join("Link.md")), None);
        Ok(())
    }
}

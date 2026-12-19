//! What an AI assistant may reach in the notes folder (the plan, section 3.10).
//!
//! Two things are settled here, both for the MCP server and both checked on every call:
//! how much an assistant may do ([`AccessLevel`]), and which paths it may name at all
//! ([`Guard`]). A path an assistant gives is never trusted. It is resolved on the disk,
//! symbolic links included, and the result is compared with the notes folder one path
//! component at a time. Comparing paths as text is not enough: a link inside the folder
//! can lead out of it, and on a volume that ignores case `journal` and `Journal` are the
//! same folder.
//!
//! What this cannot see is a hard link, which is a second name for a file and not a path
//! to one, and a link swapped in between the check and the write. Neither is something an
//! assistant can make with the tools it is given.

use std::fmt;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// How much an assistant may do. Each level includes the ones before it. No level lets an
/// assistant delete a note.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccessLevel {
    /// Search, list and read notes.
    Read,
    /// The above, and create notes and add to the end of existing ones. Nothing already
    /// written can be changed or removed. The level access starts at when it is turned on.
    #[default]
    Add,
    /// The above, and replace text, tick tasks, and move or rename notes.
    Full,
}

impl AccessLevel {
    pub const ALL: [AccessLevel; 3] = [AccessLevel::Read, AccessLevel::Add, AccessLevel::Full];

    /// Whether this level covers something that needs `needed`.
    pub fn allows(self, needed: AccessLevel) -> bool {
        self >= needed
    }

    /// The level's name, as Settings shows it.
    pub fn label(self) -> &'static str {
        match self {
            AccessLevel::Read => "Read only",
            AccessLevel::Add => "Read and add",
            AccessLevel::Full => "Full editing",
        }
    }

    /// What the level lets an assistant do, in a line.
    pub fn explanation(self) -> &'static str {
        match self {
            AccessLevel::Read => "Search, list and read notes",
            AccessLevel::Add => {
                "Also create notes and add to the end of existing ones. \
                 Nothing already written can be changed"
            }
            AccessLevel::Full => "Also replace text, tick tasks, and move or rename notes",
        }
    }
}

/// Why a path an assistant named was refused. The wording is for the assistant to read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// No path was given where one is needed.
    Empty,
    /// An absolute path, or one that starts from the home folder.
    Absolute,
    /// A step up (`..`) or a step that goes nowhere (`.`).
    Steps,
    /// A file or folder whose name starts with a dot.
    Hidden,
    /// The path, once its links are followed, is not in the notes folder.
    Outside,
    /// The path is in a folder the user has made private.
    Private,
    /// The path does not end in `.md`.
    NotANote,
    /// A note was named and there is a folder there, or the other way round.
    WrongKind { wanted: Kind },
    /// Nothing is at the path.
    Missing,
    /// The path could not be looked at.
    Unreadable(String),
}

/// What a path is expected to lead to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Note,
    Folder,
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refused::Empty => f.write_str("no path was given"),
            Refused::Absolute => f.write_str(
                "paths are relative to the notes folder, such as \"Work/Project kickoff.md\"; \
                 an absolute path is refused",
            ),
            Refused::Steps => f.write_str("a path may not contain \".\" or \"..\" steps"),
            Refused::Hidden => {
                f.write_str("files and folders whose names start with a dot are not available")
            }
            Refused::Outside => f.write_str("that path leads outside the notes folder"),
            Refused::Private => f.write_str(
                "that path is in a folder the user has made private, which is not available",
            ),
            Refused::NotANote => f.write_str("a note is a file whose name ends in .md"),
            Refused::WrongKind { wanted: Kind::Note } => {
                f.write_str("that path is a folder, not a note")
            }
            Refused::WrongKind {
                wanted: Kind::Folder,
            } => f.write_str("that path is a note, not a folder"),
            Refused::Missing => f.write_str("nothing is at that path"),
            Refused::Unreadable(detail) => write!(f, "that path could not be read: {detail}"),
        }
    }
}

/// A path that passed the guard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reached {
    /// Where it is on the disk, with every link followed.
    pub path: PathBuf,
    /// The same place, relative to the notes folder. This is the path to show and to
    /// look up, which may differ from the one given: in the case of its letters, or
    /// because a link was followed.
    pub rel: PathBuf,
    /// Whether anything is there yet.
    pub exists: bool,
}

/// The notes folder as an assistant may reach it: its boundary and the private folders.
#[derive(Clone, Debug)]
pub struct Guard {
    /// The notes folder, with every link in its own path followed.
    root: PathBuf,
    /// The private folders, relative to the notes folder, as the settings give them.
    private: Vec<PathBuf>,
}

impl Guard {
    /// A guard for the notes folder at `root`. `private` are folders inside it, as paths
    /// relative to it. One that is not a plain relative path names nothing and is left
    /// out; an absolute one inside the folder is taken as relative to it.
    pub fn new(root: &Path, private: &[PathBuf]) -> Result<Guard> {
        let resolved =
            std::fs::canonicalize(root).map_err(|source| Error::io("open", root, source))?;
        let private = private
            .iter()
            .filter_map(|folder| {
                let folder = folder
                    .strip_prefix(&resolved)
                    .or_else(|_| folder.strip_prefix(root))
                    .unwrap_or(folder);
                let plain = !folder.as_os_str().is_empty()
                    && folder
                        .components()
                        .all(|part| matches!(part, Component::Normal(_)));
                plain.then(|| folder.to_path_buf())
            })
            .collect();
        Ok(Guard {
            root: resolved,
            private,
        })
    }

    /// The notes folder, resolved.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// A note that is there.
    pub fn note(&self, given: &str) -> std::result::Result<Reached, Refused> {
        let reached = self.reach(given, Kind::Note)?;
        if reached.exists {
            Ok(reached)
        } else {
            Err(Refused::Missing)
        }
    }

    /// A note that may not be there yet: where one is to be made or moved to.
    pub fn note_place(&self, given: &str) -> std::result::Result<Reached, Refused> {
        self.reach(given, Kind::Note)
    }

    /// A folder that is there. The empty path is the notes folder itself.
    pub fn folder(&self, given: &str) -> std::result::Result<Reached, Refused> {
        let reached = self.reach(given, Kind::Folder)?;
        if reached.exists {
            Ok(reached)
        } else {
            Err(Refused::Missing)
        }
    }

    /// A folder that may not be there yet: where a note is to be made.
    pub fn folder_place(&self, given: &str) -> std::result::Result<Reached, Refused> {
        self.reach(given, Kind::Folder)
    }

    /// Checks a place again once the folders leading to it have been made. Until they
    /// exist, a private folder that is not there yet can only be compared by its name;
    /// afterwards the disk says which folder it really is.
    pub fn recheck(&self, reached: &Reached, kind: Kind) -> std::result::Result<Reached, Refused> {
        let rel = reached.rel.to_str().ok_or(Refused::Outside)?;
        self.reach(rel, kind)
    }

    /// Whether a path relative to the notes folder, as a scan of the folder gives it, is
    /// in a private folder. A scan follows no links and reports names as the disk has
    /// them, so this compares names, without regard to case.
    pub fn is_private(&self, rel: &Path) -> bool {
        self.private.iter().any(|folder| within(rel, folder))
    }

    /// The private folders, relative to the notes folder.
    pub fn private(&self) -> &[PathBuf] {
        &self.private
    }

    fn reach(&self, given: &str, kind: Kind) -> std::result::Result<Reached, Refused> {
        let steps = steps(given)?;
        if steps.is_empty() {
            return match kind {
                Kind::Note => Err(Refused::Empty),
                Kind::Folder => Ok(Reached {
                    path: self.root.clone(),
                    rel: PathBuf::new(),
                    exists: true,
                }),
            };
        }
        if kind == Kind::Note && !is_note_name(steps[steps.len() - 1]) {
            return Err(Refused::NotANote);
        }

        let mut wanted = self.root.clone();
        wanted.extend(&steps);
        let (path, exists) = resolve(&wanted)?;

        // The comparison that matters: by path component, against the resolved folder.
        let rel = path
            .strip_prefix(&self.root)
            .map_err(|_| Refused::Outside)?
            .to_path_buf();
        // A link inside the folder can lead to a hidden place inside it.
        if rel.components().any(|part| is_hidden(part.as_os_str())) {
            return Err(Refused::Hidden);
        }
        if self.private_holds(&path, &rel) {
            return Err(Refused::Private);
        }
        if exists {
            let found =
                std::fs::metadata(&path).map_err(|error| Refused::Unreadable(error.to_string()))?;
            let right = match kind {
                Kind::Note => found.is_file(),
                Kind::Folder => found.is_dir(),
            };
            if !right {
                return Err(Refused::WrongKind { wanted: kind });
            }
            // The name on the disk decides, not the one that was given.
            if kind == Kind::Note && !rel.to_str().is_some_and(is_note_name) {
                return Err(Refused::NotANote);
            }
        }
        Ok(Reached { path, rel, exists })
    }

    /// Whether a resolved path is in a private folder. A private folder that exists is
    /// resolved too, so one reached through a link, or named in other letters on a
    /// volume that ignores case, is found; one that does not exist is compared by name.
    fn private_holds(&self, path: &Path, rel: &Path) -> bool {
        self.private.iter().any(|folder| {
            if within(rel, folder) {
                return true;
            }
            match std::fs::canonicalize(self.root.join(folder)) {
                Ok(resolved) => path.starts_with(&resolved),
                Err(_) => false,
            }
        })
    }
}

/// The steps of a path an assistant gave, each a plain name. Nothing is looked up.
fn steps(given: &str) -> std::result::Result<Vec<&str>, Refused> {
    if given.contains('\0') {
        return Err(Refused::Outside);
    }
    if given.starts_with(['/', '\\', '~']) {
        return Err(Refused::Absolute);
    }
    let mut steps = Vec::new();
    // A folder may be written with a slash after it.
    let given = given.strip_suffix('/').unwrap_or(given);
    if given.is_empty() {
        return Ok(steps);
    }
    for step in given.split('/') {
        match step {
            "" | "." | ".." => return Err(Refused::Steps),
            hidden if hidden.starts_with('.') => return Err(Refused::Hidden),
            plain => steps.push(plain),
        }
    }
    // What the system would make of it has to agree: every step a plain name.
    let agreed = Path::new(given)
        .components()
        .all(|part| matches!(part, Component::Normal(_)))
        && Path::new(given).components().count() == steps.len();
    if agreed {
        Ok(steps)
    } else {
        Err(Refused::Absolute)
    }
}

/// Follows every link in `wanted`. When the end of the path does not exist yet, the part
/// that does is resolved and the rest is put back after it. A link that leads nowhere is
/// refused: writing through it would make a file wherever it points.
fn resolve(wanted: &Path) -> std::result::Result<(PathBuf, bool), Refused> {
    let mut there = wanted.to_path_buf();
    let mut rest: Vec<std::ffi::OsString> = Vec::new();
    loop {
        match std::fs::canonicalize(&there) {
            Ok(mut resolved) => {
                let exists = rest.is_empty();
                resolved.extend(rest.iter().rev());
                return Ok((resolved, exists));
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {
                // Something is there and still could not be followed: a link to nothing.
                if std::fs::symlink_metadata(&there).is_ok() {
                    return Err(Refused::Outside);
                }
                let Some(name) = there.file_name().map(|name| name.to_os_string()) else {
                    return Err(Refused::Outside);
                };
                rest.push(name);
                if !there.pop() {
                    return Err(Refused::Outside);
                }
            }
            Err(error) => return Err(Refused::Unreadable(error.to_string())),
        }
    }
}

/// Whether `rel` is `folder` or inside it, comparing names without regard to case.
fn within(rel: &Path, folder: &Path) -> bool {
    let mut rel = rel.components();
    folder.components().all(|wanted| {
        rel.next()
            .is_some_and(|part| same_name(part.as_os_str(), wanted.as_os_str()))
    })
}

fn same_name(one: &std::ffi::OsStr, other: &std::ffi::OsStr) -> bool {
    match (one.to_str(), other.to_str()) {
        (Some(one), Some(other)) => one.to_lowercase() == other.to_lowercase(),
        _ => one == other,
    }
}

fn is_hidden(name: &std::ffi::OsStr) -> bool {
    name.as_encoded_bytes().first() == Some(&b'.')
}

/// Whether a name is a note's: it ends in `.md` or `.markdown`, in any case, as the
/// notes the app lists do.
fn is_note_name(name: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("md") || extension.eq_ignore_ascii_case("markdown")
        })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    use super::*;

    type Test = std::result::Result<(), Box<dyn std::error::Error>>;

    /// A notes folder with a note in `Work`, a private `Journal`, a hidden folder, and a
    /// folder beside it that is not part of it.
    struct Sample {
        _dir: tempfile::TempDir,
        root: PathBuf,
        outside: PathBuf,
    }

    fn sample() -> std::result::Result<Sample, Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().join("Notes");
        let outside = dir.path().join("Elsewhere");
        fs::create_dir_all(root.join("Work"))?;
        fs::create_dir_all(root.join("Journal/2026"))?;
        fs::create_dir_all(root.join(".obsidian"))?;
        fs::create_dir_all(&outside)?;
        fs::write(root.join("Work/Kickoff.md"), "# Kickoff\n")?;
        fs::write(root.join("Journal/Secret.md"), "# Secret\n")?;
        fs::write(root.join("Journal/2026/Deeper.md"), "# Deeper\n")?;
        fs::write(root.join(".obsidian/app.md"), "# Hidden\n")?;
        fs::write(root.join("Work/picture.png"), "png")?;
        fs::write(outside.join("Other.md"), "# Other\n")?;
        Ok(Sample {
            _dir: dir,
            root,
            outside,
        })
    }

    fn guard(sample: &Sample) -> Result<Guard> {
        Guard::new(&sample.root, &[PathBuf::from("Journal")])
    }

    #[test]
    fn levels_include_the_ones_before_them() {
        assert!(AccessLevel::Read.allows(AccessLevel::Read));
        assert!(!AccessLevel::Read.allows(AccessLevel::Add));
        assert!(!AccessLevel::Read.allows(AccessLevel::Full));
        assert!(AccessLevel::Add.allows(AccessLevel::Read));
        assert!(AccessLevel::Add.allows(AccessLevel::Add));
        assert!(!AccessLevel::Add.allows(AccessLevel::Full));
        assert!(AccessLevel::Full.allows(AccessLevel::Add));
        assert!(AccessLevel::Full.allows(AccessLevel::Full));
        // What access starts at when it is turned on.
        assert_eq!(AccessLevel::default(), AccessLevel::Add);
    }

    #[test]
    fn a_level_is_written_as_one_word() -> Test {
        assert_eq!(serde_json::to_string(&AccessLevel::Add)?, "\"add\"");
        assert_eq!(
            serde_json::from_str::<AccessLevel>("\"full\"")?,
            AccessLevel::Full
        );
        assert!(serde_json::from_str::<AccessLevel>("\"everything\"").is_err());
        Ok(())
    }

    #[test]
    fn a_note_in_the_folder_is_reached() -> Test {
        let sample = sample()?;
        let guard = guard(&sample)?;
        let reached = guard.note("Work/Kickoff.md").map_err(|r| r.to_string())?;
        assert_eq!(reached.rel, Path::new("Work/Kickoff.md"));
        assert_eq!(reached.path, guard.root().join("Work/Kickoff.md"));
        assert!(reached.exists);
        assert_eq!(guard.note("Work/Missing.md"), Err(Refused::Missing));
        assert_eq!(guard.note(""), Err(Refused::Empty));
        Ok(())
    }

    #[test]
    fn steps_up_are_refused_wherever_they_are() -> Test {
        let sample = sample()?;
        let guard = guard(&sample)?;
        for given in [
            "../Elsewhere/Other.md",
            "Work/../../Elsewhere/Other.md",
            "Work/../Work/Kickoff.md",
            "./Work/Kickoff.md",
            "Work/./Kickoff.md",
            "Work//Kickoff.md",
            "..",
        ] {
            assert_eq!(guard.note(given), Err(Refused::Steps), "{given}");
            assert_eq!(guard.note_place(given), Err(Refused::Steps), "{given}");
            assert_eq!(guard.folder(given), Err(Refused::Steps), "{given}");
        }
        Ok(())
    }

    #[test]
    fn absolute_paths_are_refused_even_into_the_folder() -> Test {
        let sample = sample()?;
        let guard = guard(&sample)?;
        let inside = guard.root().join("Work/Kickoff.md");
        let inside = inside.to_str().ok_or("path")?;
        let other = sample.outside.join("Other.md");
        let other = other.to_str().ok_or("path")?;
        for given in [
            inside,
            other,
            "/etc/hosts.md",
            "~/notes.md",
            "\\Work\\Kickoff.md",
        ] {
            assert_eq!(guard.note(given), Err(Refused::Absolute), "{given}");
            assert_eq!(guard.note_place(given), Err(Refused::Absolute), "{given}");
        }
        assert_eq!(guard.note("Work/Kick\0off.md"), Err(Refused::Outside));
        Ok(())
    }

    #[test]
    fn hidden_names_are_refused_whatever_the_capitalisation() -> Test {
        let sample = sample()?;
        let guard = guard(&sample)?;
        for given in [
            ".obsidian/app.md",
            ".Obsidian/app.md",
            ".OBSIDIAN/APP.MD",
            ".git/config.md",
            "Work/.secret.md",
            "Work/.Drafts/Note.md",
        ] {
            assert_eq!(guard.note(given), Err(Refused::Hidden), "{given}");
            assert_eq!(guard.note_place(given), Err(Refused::Hidden), "{given}");
        }
        assert_eq!(guard.folder(".obsidian"), Err(Refused::Hidden));
        assert_eq!(guard.folder_place("Work/.cache"), Err(Refused::Hidden));
        Ok(())
    }

    #[test]
    fn a_link_that_leaves_the_folder_is_refused() -> Test {
        let sample = sample()?;
        let guard = guard(&sample)?;
        // A link to a file outside, a link to a folder outside, and a path through one.
        symlink(
            sample.outside.join("Other.md"),
            sample.root.join("Work/Linked.md"),
        )?;
        symlink(&sample.outside, sample.root.join("Away"))?;
        assert_eq!(guard.note("Work/Linked.md"), Err(Refused::Outside));
        assert_eq!(guard.note("Away/Other.md"), Err(Refused::Outside));
        assert_eq!(guard.folder("Away"), Err(Refused::Outside));
        // Nor may a new note be made through it.
        assert_eq!(guard.note_place("Away/New.md"), Err(Refused::Outside));
        assert_eq!(guard.folder_place("Away/Deeper"), Err(Refused::Outside));
        Ok(())
    }

    #[test]
    fn a_link_to_nothing_is_refused_for_a_new_note() -> Test {
        let sample = sample()?;
        let guard = guard(&sample)?;
        // Writing "through" this would make a file outside the folder.
        symlink(
            sample.outside.join("Made.md"),
            sample.root.join("Work/Dangling.md"),
        )?;
        assert_eq!(guard.note_place("Work/Dangling.md"), Err(Refused::Outside));
        assert_eq!(guard.note("Work/Dangling.md"), Err(Refused::Outside));
        assert!(!sample.outside.join("Made.md").exists());
        Ok(())
    }

    #[test]
    fn a_link_that_stays_in_the_folder_is_followed() -> Test {
        let sample = sample()?;
        let guard = guard(&sample)?;
        symlink(
            sample.root.join("Work/Kickoff.md"),
            sample.root.join("Shortcut.md"),
        )?;
        let reached = guard.note("Shortcut.md").map_err(|r| r.to_string())?;
        // The note is known by where it really is.
        assert_eq!(reached.rel, Path::new("Work/Kickoff.md"));
        Ok(())
    }

    #[test]
    fn a_link_into_a_hidden_folder_is_refused() -> Test {
        let sample = sample()?;
        let guard = guard(&sample)?;
        symlink(sample.root.join(".obsidian"), sample.root.join("Config"))?;
        assert_eq!(guard.note("Config/app.md"), Err(Refused::Hidden));
        assert_eq!(guard.folder("Config"), Err(Refused::Hidden));
        Ok(())
    }

    #[test]
    fn a_private_folder_is_refused_at_every_depth() -> Test {
        let sample = sample()?;
        let guard = guard(&sample)?;
        assert_eq!(guard.note("Journal/Secret.md"), Err(Refused::Private));
        assert_eq!(guard.note("Journal/2026/Deeper.md"), Err(Refused::Private));
        assert_eq!(guard.folder("Journal"), Err(Refused::Private));
        assert_eq!(guard.folder("Journal/2026"), Err(Refused::Private));
        assert_eq!(guard.note_place("Journal/New.md"), Err(Refused::Private));
        assert_eq!(
            guard.note_place("Journal/New folder/New.md"),
            Err(Refused::Private)
        );
        // A folder whose name only starts the same way is not private.
        fs::create_dir_all(sample.root.join("Journal club"))?;
        fs::write(sample.root.join("Journal club/Paper.md"), "# Paper\n")?;
        assert!(guard.note("Journal club/Paper.md").is_ok());
        Ok(())
    }

    #[test]
    fn a_private_folder_is_refused_in_other_letters() -> Test {
        let sample = sample()?;
        let guard = guard(&sample)?;
        // On a volume that ignores case these are the private folder; on one that does
        // not, they are still refused by name, which errs on the safe side.
        for given in [
            "journal/Secret.md",
            "JOURNAL/Secret.md",
            "JoUrNaL/2026/Deeper.md",
        ] {
            assert_eq!(guard.note_place(given), Err(Refused::Private), "{given}");
            assert!(guard.note(given).is_err(), "{given}");
        }
        assert_eq!(guard.folder_place("journal"), Err(Refused::Private));
        Ok(())
    }

    #[test]
    fn a_private_folder_reached_through_a_link_is_refused() -> Test {
        let sample = sample()?;
        let guard = guard(&sample)?;
        symlink(sample.root.join("Journal"), sample.root.join("Work/Diary"))?;
        symlink(
            sample.root.join("Journal/Secret.md"),
            sample.root.join("Work/Plain.md"),
        )?;
        assert_eq!(guard.note("Work/Diary/Secret.md"), Err(Refused::Private));
        assert_eq!(guard.note("Work/Plain.md"), Err(Refused::Private));
        assert_eq!(guard.folder("Work/Diary"), Err(Refused::Private));
        assert_eq!(guard.note_place("Work/Diary/New.md"), Err(Refused::Private));
        Ok(())
    }

    #[test]
    fn a_private_folder_that_is_a_link_covers_what_it_leads_to() -> Test {
        let sample = sample()?;
        // The setting names a link; the folder it leads to is private under both names.
        fs::create_dir_all(sample.root.join("Health"))?;
        fs::write(sample.root.join("Health/Notes.md"), "# Notes\n")?;
        symlink(sample.root.join("Health"), sample.root.join("Body"))?;
        let guard = Guard::new(&sample.root, &[PathBuf::from("Body")])?;
        assert_eq!(guard.note("Body/Notes.md"), Err(Refused::Private));
        assert_eq!(guard.note("Health/Notes.md"), Err(Refused::Private));
        Ok(())
    }

    #[test]
    fn a_private_folder_made_later_is_found_by_the_second_check() -> Test {
        let sample = sample()?;
        let guard = Guard::new(&sample.root, &[PathBuf::from("Later")])?;
        // Not there yet, so the first check goes by name alone.
        assert_eq!(guard.note_place("later/New.md"), Err(Refused::Private));
        // The folder appears under a link's name between the check and the write.
        let place = guard
            .note_place("Work/Fresh/New.md")
            .map_err(|r| r.to_string())?;
        assert!(!place.exists);
        fs::create_dir_all(sample.root.join("Later"))?;
        symlink(sample.root.join("Later"), sample.root.join("Work/Fresh"))?;
        assert_eq!(guard.recheck(&place, Kind::Note), Err(Refused::Private));
        Ok(())
    }

    #[test]
    fn only_notes_are_notes() -> Test {
        let sample = sample()?;
        let guard = guard(&sample)?;
        assert_eq!(guard.note("Work/picture.png"), Err(Refused::NotANote));
        assert_eq!(guard.note("Work/Kickoff"), Err(Refused::NotANote));
        assert_eq!(guard.note_place("Work/script.sh"), Err(Refused::NotANote));
        assert_eq!(
            guard.note("Work"),
            Err(Refused::NotANote),
            "a folder has no extension"
        );
        fs::create_dir_all(sample.root.join("Odd.md"))?;
        assert_eq!(
            guard.note("Odd.md"),
            Err(Refused::WrongKind { wanted: Kind::Note })
        );
        assert_eq!(
            guard.folder("Work/Kickoff.md"),
            Err(Refused::WrongKind {
                wanted: Kind::Folder
            })
        );
        // A link with a note's name does not make a note of what it points at.
        symlink(
            sample.root.join("Work/picture.png"),
            sample.root.join("Work/Picture.md"),
        )?;
        assert_eq!(guard.note("Work/Picture.md"), Err(Refused::NotANote));
        Ok(())
    }

    #[test]
    fn a_place_for_a_new_note_keeps_the_names_given() -> Test {
        let sample = sample()?;
        let guard = guard(&sample)?;
        let place = guard
            .note_place("Work/Plans/Next year.md")
            .map_err(|r| r.to_string())?;
        assert!(!place.exists);
        assert_eq!(place.rel, Path::new("Work/Plans/Next year.md"));
        assert_eq!(place.path, guard.root().join("Work/Plans/Next year.md"));
        Ok(())
    }

    #[test]
    fn the_folder_itself_is_the_empty_path() -> Test {
        let sample = sample()?;
        let guard = guard(&sample)?;
        let top = guard.folder("").map_err(|r| r.to_string())?;
        assert_eq!(top.path, guard.root());
        assert_eq!(top.rel, Path::new(""));
        let work = guard.folder("Work/").map_err(|r| r.to_string())?;
        assert_eq!(work.rel, Path::new("Work"));
        Ok(())
    }

    #[test]
    fn the_notes_folder_may_itself_be_reached_through_a_link() -> Test {
        let sample = sample()?;
        let link = sample.outside.join("My notes");
        symlink(&sample.root, &link)?;
        let guard = Guard::new(&link, &[PathBuf::from("Journal")])?;
        let reached = guard.note("Work/Kickoff.md").map_err(|r| r.to_string())?;
        assert_eq!(reached.rel, Path::new("Work/Kickoff.md"));
        assert_eq!(guard.note("Journal/Secret.md"), Err(Refused::Private));
        Ok(())
    }

    #[test]
    fn scanned_paths_are_private_by_name() -> Test {
        let sample = sample()?;
        let guard = Guard::new(
            &sample.root,
            &[
                PathBuf::from("Journal"),
                PathBuf::from("Work/Clients"),
                // Neither of these names a folder in the notes folder.
                PathBuf::from("../Elsewhere"),
                PathBuf::from(""),
            ],
        )?;
        assert_eq!(guard.private().len(), 2);
        assert!(guard.is_private(Path::new("Journal")));
        assert!(guard.is_private(Path::new("Journal/Secret.md")));
        assert!(guard.is_private(Path::new("journal/2026/Deeper.md")));
        assert!(guard.is_private(Path::new("Work/Clients/Acme.md")));
        assert!(!guard.is_private(Path::new("Work/Kickoff.md")));
        assert!(!guard.is_private(Path::new("Journal club/Paper.md")));
        assert!(!guard.is_private(Path::new("Work")));
        Ok(())
    }

    #[test]
    fn a_private_folder_given_in_full_is_taken_as_relative() -> Test {
        let sample = sample()?;
        let guard = Guard::new(&sample.root, &[sample.root.join("Journal")])?;
        assert_eq!(guard.private(), [PathBuf::from("Journal")]);
        assert_eq!(guard.note("Journal/Secret.md"), Err(Refused::Private));
        Ok(())
    }
}

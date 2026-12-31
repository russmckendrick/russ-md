//! What the user has said about a folder: its icon, the icon's colour and its description
//! (the plan, section 3.22).
//!
//! They are kept in `folders.json` in the folder the app keeps its state in, beside the
//! pins and for the same reason: the notes folder holds only the user's notes. So they are
//! this Mac's, and do not sync with the notes.
//!
//! A folder is known by its path inside its notes folder, and the file keeps one set for
//! each notes folder. A move or a rename made in the app carries what is said about a
//! folder, and about the folders in it. One made outside the app cannot be followed.
//!
//! What is said about a folder in the Trash is kept under the entry's id, away from the
//! paths, so that a new folder with the old name starts plain and the old one has its icon
//! again when it is put back. It goes when the entry is deleted.

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize};

use crate::note_board::{Board, Place};
use crate::theme::Accent;
use crate::{Error, Result, lang};

const FILE_NAME: &str = "folders.json";
/// The longest description, in characters.
pub const LONGEST: usize = 300;

/// What is said about one folder.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Details {
    /// The name of one of the icons in [`crate::folder_icons`]. None is the plain folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// The colour of the icon. None is the neutral one the other icons have. One that a
    /// later version wrote and this one does not know is none too: it must not cost the
    /// user the rest of the file.
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "known_colour"
    )]
    pub colour: Option<Accent>,
    /// What the folder is for, on one line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The template that new notes in the folder begin from, by its path inside the notes
    /// folder ([`crate::template`]). It is for this folder and not for those in it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template: Option<PathBuf>,
    /// How its notes are shown as a board ([`crate::note_board`]). It is not in the panel that
    /// the rest is given in.
    #[serde(skip_serializing_if = "Board::is_plain")]
    pub board: Board,
}

fn known_colour<'de, D: Deserializer<'de>>(
    from: D,
) -> std::result::Result<Option<Accent>, D::Error> {
    let written = serde_json::Value::deserialize(from)?;
    Ok(serde_json::from_value(written).ok())
}

impl Details {
    /// The description is taken as typed: white space is tidied, and nothing is none.
    pub fn new(icon: Option<&str>, description: &str) -> Details {
        let tidy = description.split_whitespace().collect::<Vec<_>>().join(" ");
        let cut: String = tidy.chars().take(LONGEST).collect();
        let cut = cut.trim_end();
        Details {
            icon: icon.map(str::to_owned),
            colour: None,
            description: (!cut.is_empty()).then(|| cut.to_owned()),
            template: None,
            board: Board::default(),
        }
    }

    /// The same, with the board that `had` has.
    pub fn with_board_of(self, had: Option<&Details>) -> Details {
        let board = had.map(|had| had.board.clone()).unwrap_or_default();
        Details { board, ..self }
    }

    /// The same, with new notes begun from `template`.
    pub fn begun_from(self, template: Option<PathBuf>) -> Details {
        Details { template, ..self }
    }

    /// The same, with the icon in `colour`.
    pub fn coloured(self, colour: Option<Accent>) -> Details {
        Details { colour, ..self }
    }

    fn is_plain(&self) -> bool {
        *self == Details::default()
    }
}

type ByPath = BTreeMap<PathBuf, Details>;

/// One notes folder's.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// By path inside the notes folder.
    folders: ByPath,
    /// By the id of the entry in the Trash, then by path inside what was deleted: the
    /// folder itself is the empty path.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    trashed: BTreeMap<String, ByPath>,
    /// The boards of the notes with a tag, by its key.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    tags: BTreeMap<String, Board>,
}

/// What is said about the folders of every notes folder the app has been pointed at.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Folders {
    roots: BTreeMap<PathBuf, Kept>,
}

/// Takes out of `from` what is at `path` or inside it, with the paths from there.
fn taken(from: &mut ByPath, path: &Path) -> ByPath {
    let inside: Vec<PathBuf> = from
        .keys()
        .filter(|folder| folder.starts_with(path))
        .cloned()
        .collect();
    inside
        .into_iter()
        .filter_map(|folder| {
            let details = from.remove(&folder)?;
            let rest = folder.strip_prefix(path).ok()?.to_path_buf();
            Some((rest, details))
        })
        .collect()
}

/// `inside` a folder at `path`. Joining an empty path would leave a `/` at the end.
fn placed(path: &Path, inside: &Path) -> PathBuf {
    if inside.as_os_str().is_empty() {
        path.to_path_buf()
    } else {
        path.join(inside)
    }
}

impl Folders {
    pub fn file(dir: &Path) -> PathBuf {
        dir.join(FILE_NAME)
    }

    /// Reads the file in `dir`. A missing file is not an error.
    pub fn load(dir: &Path) -> Result<Folders> {
        let path = Folders::file(dir);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Folders::default()),
            Err(error) => return Err(Error::io(lang::doing::to_read(), &path, error)),
        };
        serde_json::from_str(&text).map_err(|error| Error::Format {
            what: lang::problems::the_file_of_folder_icons_and(),
            path,
            detail: error.to_string(),
        })
    }

    /// Writes the file into `dir`, creating the folder if it is not there. The write is
    /// atomic.
    pub fn save(&self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir).map_err(|error| Error::io(lang::doing::to_create(), dir, error))?;
        let path = Folders::file(dir);
        let mut text = serde_json::to_string_pretty(self).map_err(|error| Error::Format {
            what: lang::problems::the_folder_icons_and_descriptions(),
            path: path.clone(),
            detail: error.to_string(),
        })?;
        text.push('\n');
        crate::fs::write_atomic(&path, text.as_bytes())
    }

    /// What is said about the folder at `folder`, a path inside the notes folder `root`.
    pub fn get(&self, root: &Path, folder: &Path) -> Option<&Details> {
        self.roots.get(root)?.folders.get(folder)
    }

    /// Returns whether anything changed, as every change here does.
    pub fn set(&mut self, root: &Path, folder: &Path, details: Details) -> bool {
        self.change(root, |kept| {
            if details.is_plain() {
                kept.folders.remove(folder);
            } else {
                kept.folders.insert(folder.to_owned(), details);
            }
        })
    }

    /// How the notes of a place are shown as a board. `None` when nothing is kept of it.
    pub fn board(&self, root: &Path, place: &Place) -> Option<&Board> {
        match place {
            Place::Folder(folder) => self.get(root, folder).map(|details| &details.board),
            Place::Tag(key) => self.roots.get(root)?.tags.get(key),
        }
    }

    /// Changes what is kept of the board of a place.
    pub fn change_board(
        &mut self,
        root: &Path,
        place: &Place,
        change: impl FnOnce(&mut Board),
    ) -> bool {
        self.change(root, |kept| match place {
            Place::Folder(folder) => {
                let details = kept.folders.entry(folder.clone()).or_default();
                change(&mut details.board);
                if details.is_plain() {
                    kept.folders.remove(folder);
                }
            }
            Place::Tag(key) => {
                let board = kept.tags.entry(key.clone()).or_default();
                change(board);
                if board.is_plain() {
                    kept.tags.remove(key);
                }
            }
        })
    }

    /// Keeps the board of a tag when the tag is given another name. `now` gives the one that
    /// a tag has become, by key, and nothing for one that is still what it was. One that there
    /// was before keeps its own board.
    pub fn tags_renamed(&mut self, root: &Path, now: impl Fn(&str) -> Option<String>) -> bool {
        self.change(root, |kept| {
            let moved: Vec<(String, String)> = kept
                .tags
                .keys()
                .filter_map(|key| Some((key.clone(), now(key)?)))
                .collect();
            for (from, to) in moved {
                if let Some(board) = kept.tags.remove(&from) {
                    kept.tags.entry(to).or_insert(board);
                }
            }
        })
    }

    /// A folder was moved or renamed.
    pub fn moved(&mut self, root: &Path, from: &Path, to: &Path) -> bool {
        self.change(root, |kept| {
            for (inside, details) in taken(&mut kept.folders, from) {
                kept.folders.insert(placed(to, &inside), details);
            }
        })
    }

    /// A template, or a folder that may have templates in it, was moved or renamed: the
    /// folders whose notes begin from one go on so.
    pub fn template_moved(&mut self, root: &Path, from: &Path, to: &Path) -> bool {
        self.change(root, |kept| {
            let trashed = kept.trashed.values_mut().flat_map(BTreeMap::values_mut);
            for details in kept.folders.values_mut().chain(trashed) {
                if let Some(template) = &mut details.template
                    && let Ok(inside) = template.strip_prefix(from)
                {
                    *template = placed(to, inside);
                }
            }
        })
    }

    /// A folder went to the Trash, as the entry `id`.
    pub fn trashed(&mut self, root: &Path, folder: &Path, id: &str) -> bool {
        self.change(root, |kept| {
            let details = taken(&mut kept.folders, folder);
            if !details.is_empty() {
                kept.trashed.insert(id.to_owned(), details);
            }
        })
    }

    /// A folder has gone, and not to the app's Trash.
    pub fn gone(&mut self, root: &Path, folder: &Path) -> bool {
        self.change(root, |kept| {
            taken(&mut kept.folders, folder);
        })
    }

    /// The entry `id` was put back, and is now at `folder`.
    pub fn put_back(&mut self, root: &Path, id: &str, folder: &Path) -> bool {
        self.change(root, |kept| {
            for (inside, details) in kept.trashed.remove(id).unwrap_or_default() {
                kept.folders.insert(placed(folder, &inside), details);
            }
        })
    }

    /// The entry `id` was deleted from the Trash for good.
    pub fn deleted(&mut self, root: &Path, id: &str) -> bool {
        self.change(root, |kept| {
            kept.trashed.remove(id);
        })
    }

    /// Everything in the Trash of `root` was deleted for good.
    pub fn trash_emptied(&mut self, root: &Path) -> bool {
        self.change(root, |kept| kept.trashed.clear())
    }

    fn change(&mut self, root: &Path, change: impl FnOnce(&mut Kept)) -> bool {
        let before = self.roots.get(root).cloned().unwrap_or_default();
        let mut after = before.clone();
        change(&mut after);
        let changed = after != before;
        // A notes folder with nothing said about it has no entry in the file.
        if after == Kept::default() {
            self.roots.remove(root);
        } else if changed {
            self.roots.insert(root.to_owned(), after);
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOT: &str = "/notes";

    fn root() -> &'static Path {
        Path::new(ROOT)
    }

    fn sample() -> Folders {
        let mut folders = Folders::default();
        folders.set(root(), "Work".as_ref(), Details::new(Some("briefcase"), ""));
        let clients = Details::new(None, "Who the work is for");
        folders.set(root(), "Work/Clients".as_ref(), clients);
        folders.set(
            root(),
            "Workshop".as_ref(),
            Details::new(Some("wrench"), ""),
        );
        folders
    }

    fn icon(folders: &Folders, folder: &str) -> Option<String> {
        folders.get(root(), folder.as_ref())?.icon.clone()
    }

    fn description(folders: &Folders, folder: &str) -> Option<String> {
        folders.get(root(), folder.as_ref())?.description.clone()
    }

    #[test]
    fn a_folder_goes_on_with_its_template_when_that_is_moved()
    -> std::result::Result<(), Box<dyn std::error::Error>> {
        let root = Path::new("/notes");
        let mut folders = Folders::default();
        let said = Details::default().begun_from(Some("Templates/Work/Meeting.md".into()));
        assert!(folders.set(root, Path::new("Meetings"), said));
        assert!(!folders.template_moved(root, Path::new("Templates/Other.md"), Path::new("X.md")));
        assert!(folders.template_moved(root, Path::new("Templates"), Path::new("Forms")));
        assert!(folders.template_moved(
            root,
            Path::new("Forms/Work/Meeting.md"),
            Path::new("Forms/Call.md")
        ));
        let now = folders.get(root, Path::new("Meetings"));
        assert_eq!(
            now.and_then(|said| said.template.as_deref()),
            Some(Path::new("Forms/Call.md"))
        );
        // It is enough to be kept for, and is read back.
        let dir = tempfile::tempdir()?;
        folders.save(dir.path())?;
        assert_eq!(Folders::load(dir.path())?, folders);
        Ok(())
    }

    #[test]
    fn what_is_typed_is_tidied() {
        let details = Details::new(None, "  Client\n work  ");
        assert_eq!(details.description.as_deref(), Some("Client work"));
        assert!(Details::new(None, " \n ").is_plain());
        let long = Details::new(None, &"é".repeat(LONGEST + 10));
        let kept = long.description.unwrap_or_default();
        assert_eq!(kept.chars().count(), LONGEST);
    }

    #[test]
    fn a_plain_folder_is_not_kept() {
        let mut folders = Folders::default();
        assert!(!folders.set(root(), "Work".as_ref(), Details::default()));
        assert!(folders.set(root(), "Work".as_ref(), Details::new(Some("star"), "")));
        assert!(!folders.set(root(), "Work".as_ref(), Details::new(Some("star"), "")));
        assert!(folders.set(root(), "Work".as_ref(), Details::default()));
        assert_eq!(folders, Folders::default());
    }

    #[test]
    fn a_move_takes_the_folders_inside_and_no_others() {
        let mut folders = sample();
        assert!(folders.moved(root(), "Work".as_ref(), "Old/Jobs".as_ref()));
        assert_eq!(icon(&folders, "Old/Jobs").as_deref(), Some("briefcase"));
        assert!(description(&folders, "Old/Jobs/Clients").is_some());
        assert_eq!(icon(&folders, "Workshop").as_deref(), Some("wrench"));
        assert_eq!(icon(&folders, "Work"), None);
        // Another notes folder is not touched.
        assert!(!folders.moved("/other".as_ref(), "Old".as_ref(), "New".as_ref()));
    }

    #[test]
    fn the_trash_keeps_it_for_when_the_folder_is_put_back() {
        let mut folders = sample();
        assert!(folders.trashed(root(), "Work".as_ref(), "1"));
        assert_eq!(icon(&folders, "Work"), None);
        // A new folder with the name has its own, and the old one comes back beside it.
        folders.set(root(), "Work".as_ref(), Details::new(Some("star"), ""));
        assert!(folders.put_back(root(), "1", "Work 2".as_ref()));
        assert_eq!(icon(&folders, "Work").as_deref(), Some("star"));
        assert_eq!(icon(&folders, "Work 2").as_deref(), Some("briefcase"));
        assert!(description(&folders, "Work 2/Clients").is_some());
        assert!(!folders.put_back(root(), "1", "Work 3".as_ref()));
    }

    #[test]
    fn deleting_for_good_forgets_it() {
        let mut folders = sample();
        folders.trashed(root(), "Work".as_ref(), "1");
        folders.trashed(root(), "Workshop".as_ref(), "2");
        assert!(folders.deleted(root(), "1"));
        assert!(!folders.deleted(root(), "1"));
        assert!(folders.trash_emptied(root()));
        assert_eq!(folders, Folders::default());
    }

    #[test]
    fn it_is_read_back_as_it_was_written() -> std::result::Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        assert_eq!(Folders::load(dir.path())?, Folders::default());
        let mut folders = sample();
        folders.trashed(root(), "Work".as_ref(), "1");
        folders.save(dir.path())?;
        assert_eq!(Folders::load(dir.path())?, folders);
        fs::write(Folders::file(dir.path()), "{ not json")?;
        assert!(Folders::load(dir.path()).is_err());
        Ok(())
    }

    #[test]
    fn a_colour_is_kept_and_one_not_known_here_costs_nothing_else()
    -> std::result::Result<(), Box<dyn std::error::Error>> {
        let details = Details::new(None, "").coloured(Some(Accent::InkBlue));
        assert!(!details.is_plain());
        let text = serde_json::to_string(&details)?;
        assert_eq!(text, r#"{"colour":"ink-blue"}"#);
        assert_eq!(serde_json::from_str::<Details>(&text)?, details);
        let later = r#"{"icon":"star","colour":"mauve"}"#;
        assert_eq!(
            serde_json::from_str::<Details>(later)?,
            Details::new(Some("star"), "")
        );
        Ok(())
    }

    fn columns(folders: &Folders, place: &Place) -> Vec<String> {
        let board = folders.board(root(), place).cloned();
        board.unwrap_or_default().columns
    }

    #[test]
    fn the_board_of_a_folder_goes_where_the_folder_does() {
        let mut folders = sample();
        let plain = folders.clone();
        let place = |folder: &str| Place::Folder(folder.into());
        assert!(folders.change_board(root(), &place("Work/Plans"), |board| {
            board.shown = true;
            board.columns = vec!["draft".to_owned()];
        }));
        folders.moved(root(), "Work".as_ref(), "Jobs".as_ref());
        assert_eq!(columns(&folders, &place("Jobs/Plans")), ["draft"]);
        assert_eq!(icon(&folders, "Jobs").as_deref(), Some("briefcase"));
        // The panel that gives the rest does not take it away.
        let had = folders.get(root(), "Jobs/Plans".as_ref()).cloned();
        let given = Details::new(None, "Plans").with_board_of(had.as_ref());
        folders.set(root(), "Jobs/Plans".as_ref(), given);
        assert_eq!(columns(&folders, &place("Jobs/Plans")), ["draft"]);
        // One with nothing kept of it is as if it had never been.
        folders.set(root(), "Jobs/Plans".as_ref(), Details::default());
        folders.moved(root(), "Jobs".as_ref(), "Work".as_ref());
        assert_eq!(folders, plain);
    }

    #[test]
    fn the_board_of_a_tag_goes_with_its_name() {
        let mut folders = Folders::default();
        let place = |key: &str| Place::Tag(key.to_owned());
        for (key, column) in [("work", "a"), ("work/plans", "b"), ("workshop", "c")] {
            folders.change_board(root(), &place(key), |board| {
                board.columns = vec![column.to_owned()];
            });
        }
        let now = |key: &str| {
            let under = crate::tags::is_under(key, "work");
            under.then(|| format!("jobs{}", &key["work".len()..]))
        };
        assert!(folders.tags_renamed(root(), now));
        assert!(!folders.tags_renamed(root(), now));
        assert_eq!(columns(&folders, &place("jobs")), ["a"]);
        assert_eq!(columns(&folders, &place("jobs/plans")), ["b"]);
        assert_eq!(columns(&folders, &place("workshop")), ["c"]);
        assert!(folders.board(root(), &place("work")).is_none());
        let text = serde_json::to_string(&folders).unwrap_or_default();
        assert_eq!(serde_json::from_str::<Folders>(&text).ok(), Some(folders));
    }
}

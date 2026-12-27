//! An import, from the file that was chosen to what is said when it is done (the plan,
//! sections 3.20 and 3.31). [`crate::bear`] and [`crate::bookmarks`] do the reading and the
//! writing. What can be chosen about it and how it is said is here, the same for the app's
//! window and for the terminal version's box.

use std::path::{Path, PathBuf};

use crate::bear::{self, Export};
use crate::bookmarks::{self, Bookmarks};
use crate::dates::LocalTime;
use crate::library::{self, SavedLink};
use crate::settings::Settings;
use crate::{Result, lang};

/// How many things that went wrong are listed before the rest are only counted.
const MOST_PROBLEMS: usize = 20;

/// What is brought in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Notes, from a backup or an export of Bear's.
    Bear,
    /// Saved links, from the file a browser or Raindrop exports.
    Links,
}

impl Kind {
    pub fn title(self) -> &'static str {
        match self {
            Kind::Bear => lang::importing::import_from_bear(),
            Kind::Links => lang::importing::import_links(),
        }
    }

    pub fn counted(self, count: usize) -> String {
        match self {
            Kind::Bear => lang::common::notes(count),
            Kind::Links => lang::common::links(count),
        }
    }

    /// Whether several things can be chosen at once, and folders: Bear exports its notes one
    /// to a file, and a browser everything in one.
    pub fn takes_several(self) -> bool {
        self == Kind::Bear
    }

    /// Where what is brought goes. `folder` is the one that [`read`] gave.
    pub fn place(self, folder: &str) -> String {
        match self {
            Kind::Bear => lang::importing::the_notes_go_in_a_new(folder),
            Kind::Links => lang::importing::each_link_is_a_file_in(folder),
        }
    }
}

/// Something that can be turned off before an import.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    /// Make folders from the notes' tags.
    TagFolders,
    /// Bring the notes that were archived in Bear.
    Archived,
    /// Make collections from the folders the links are in.
    Collections,
}

impl Switch {
    pub fn title(self) -> &'static str {
        match self {
            Switch::TagFolders => lang::importing::make_folders_from_tags(),
            Switch::Archived => lang::importing::bring_archived_notes(),
            Switch::Collections => lang::importing::make_collections_from_folders(),
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Switch::TagFolders => lang::importing::a_note_goes_in_a_folder(),
            Switch::Archived => lang::importing::they_go_in_a_folder_of(),
            Switch::Collections => lang::importing::without_it_every_link_goes_in(),
        }
    }
}

/// Which of the switches are on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choices {
    folders: bool,
    archived: bool,
}

impl Default for Choices {
    fn default() -> Self {
        Self {
            folders: true,
            archived: true,
        }
    }
}

impl Choices {
    pub fn is_on(self, switch: Switch) -> bool {
        match switch {
            Switch::TagFolders | Switch::Collections => self.folders,
            Switch::Archived => self.archived,
        }
    }

    pub fn set(&mut self, switch: Switch, on: bool) {
        match switch {
            Switch::TagFolders | Switch::Collections => self.folders = on,
            Switch::Archived => self.archived = on,
        }
    }

    fn of_bear(self) -> bear::Choices {
        bear::Choices {
            tag_folders: self.folders,
            archived: self.archived,
        }
    }
}

/// What was read.
pub enum Found {
    Bear(Box<Export>),
    Links {
        bookmarks: Box<Bookmarks>,
        /// The links that are saved now, which are not brought again.
        saved: Vec<SavedLink>,
    },
}

/// The name of what was chosen.
pub fn name_of(paths: &[PathBuf]) -> String {
    match paths {
        [path] => path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
        several => lang::importing::items(several.len()),
    }
}

/// Reads what was chosen, without writing anything. With it comes the name of the folder
/// that an import would make now, or that links go in.
pub fn read(
    kind: Kind,
    paths: &[PathBuf],
    root: &Path,
    settings: &Settings,
) -> (Result<Found>, String) {
    match kind {
        Kind::Bear => {
            let export = Export::open(paths).map(|export| Found::Bear(Box::new(export)));
            (export, bear::next_folder(root))
        }
        Kind::Links => {
            let path = paths.first().cloned().unwrap_or_default();
            let found = Bookmarks::open(&path).and_then(|bookmarks| {
                Ok(Found::Links {
                    bookmarks: Box::new(bookmarks),
                    saved: library::scan(root, settings.places())?.links,
                })
            });
            (found, settings.links_folder().to_owned())
        }
    }
}

impl Found {
    pub fn kind(&self) -> Kind {
        match self {
            Found::Bear(_) => Kind::Bear,
            Found::Links { .. } => Kind::Links,
        }
    }

    /// How many notes or links an import would bring.
    pub fn count(&self, choices: Choices) -> usize {
        match self {
            Found::Bear(export) => export.amount(choices.of_bear()).notes,
            Found::Links { bookmarks, saved } => bookmarks.amount(saved, choices.folders).links,
        }
    }

    /// Where they are from, and what comes with them. `name` is [`name_of`] what was chosen.
    pub fn about(&self, name: &str, choices: Choices) -> String {
        let with = match self {
            Found::Bear(export) => {
                let amount = export.amount(choices.of_bear());
                listed([
                    (amount.images, lang::importing::images),
                    (amount.files, lang::importing::other_files),
                    (amount.tags, lang::importing::tags),
                ])
            }
            Found::Links { bookmarks, saved } => {
                let amount = bookmarks.amount(saved, choices.folders);
                listed([
                    (amount.collections, lang::importing::collections),
                    (amount.tags, lang::importing::tags),
                ])
            }
        };
        match with {
            Some(with) => lang::importing::source_with(name, &with),
            None => name.to_owned(),
        }
    }

    /// What there is to choose.
    pub fn switches(&self) -> Vec<Switch> {
        match self {
            Found::Bear(export) if export.archived() > 0 => {
                vec![Switch::TagFolders, Switch::Archived]
            }
            Found::Bear(_) => vec![Switch::TagFolders],
            Found::Links { bookmarks, .. } if bookmarks.has_folders() => vec![Switch::Collections],
            Found::Links { .. } => Vec::new(),
        }
    }

    /// What is in the file and will not be brought, a sentence or a count to a line.
    pub fn left_out(&self, choices: Choices) -> Vec<String> {
        match self {
            Found::Bear(export) => {
                let left_out = export.left_out();
                let mut lines = told([
                    (left_out.trashed, lang::importing::notes_in_bears_trash),
                    (left_out.locked, lang::importing::locked_notes),
                    (left_out.empty, lang::importing::empty_notes),
                    (left_out.unused, lang::importing::files_no_note_shows),
                    (left_out.missing, lang::importing::missing_files),
                ]);
                lines.extend(cut_short(&left_out.problems));
                lines
            }
            Found::Links { bookmarks, saved } => {
                let amount = bookmarks.amount(saved, choices.folders);
                told([
                    (amount.saved, lang::importing::links_saved_already),
                    (amount.twice, lang::importing::links_in_the_file_twice),
                    (bookmarks.not_web, lang::importing::links_not_on_the_web),
                ])
            }
        }
    }

    /// Writes it in the notes folder at `root`. `written` is told how many have been done
    /// after each.
    pub fn import(
        self,
        root: &Path,
        settings: &Settings,
        choices: Choices,
        now: LocalTime,
        written: &dyn Fn(usize),
    ) -> Result<Done> {
        let library = library::scan(root, settings.places())?;
        match self {
            Found::Bear(mut export) => {
                // The notes that are there decide how a link has to be written.
                let existing: Vec<PathBuf> =
                    library.notes.into_iter().map(|note| note.rel).collect();
                let done = export.import(root, &existing, choices.of_bear(), written)?;
                Ok(Done::Bear(done))
            }
            Found::Links { bookmarks, .. } => Ok(Done::Links(bookmarks.import(
                root,
                Path::new(settings.links_folder()),
                &library.links,
                choices.folders,
                now,
                written,
            ))),
        }
    }
}

/// What an import did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Done {
    Bear(bear::Done),
    Links(bookmarks::Done),
}

impl Done {
    pub fn title(&self) -> String {
        let count = match self {
            Done::Bear(done) => Kind::Bear.counted(done.notes),
            Done::Links(done) => Kind::Links.counted(done.links),
        };
        lang::importing::imported(count)
    }

    /// Where it all is. `folder` is the one that [`read`] gave.
    pub fn place(&self, folder: &str) -> String {
        match self {
            Done::Bear(done) => {
                let with = if done.files > 0 {
                    lang::importing::with(lang::common::files(done.files))
                } else {
                    String::new()
                };
                lang::importing::in_the_folder(done.folder.display(), &with)
            }
            Done::Links(done) => match done.collections {
                0 => lang::importing::in_a_folder(folder),
                count => lang::importing::in_collections(lang::importing::collections(count)),
            },
        }
    }

    /// What was not brought and why, a sentence to a line.
    pub fn problems(&self) -> Vec<String> {
        cut_short(match self {
            Done::Bear(done) => &done.problems,
            Done::Links(done) => &done.problems,
        })
    }

    /// What the button that shows it says.
    pub fn show(&self) -> &'static str {
        match self {
            Done::Bear(_) => lang::importing::show_notes(),
            Done::Links(_) => lang::common::show_links(),
        }
    }
}

/// What went wrong, with a long list cut short and the rest counted.
fn cut_short(all: &[String]) -> Vec<String> {
    let mut lines: Vec<String> = all.iter().take(MOST_PROBLEMS).cloned().collect();
    if all.len() > MOST_PROBLEMS {
        lines.push(lang::importing::and_more(all.len() - MOST_PROBLEMS));
    }
    lines
}

/// Each count in words, without those there are none of.
fn told<const N: usize>(counts: [(usize, lang::Counted); N]) -> Vec<String> {
    counts
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, said)| said(count))
        .collect()
}

/// `3 images, 1 other file and 12 tags`, without those there are none of.
fn listed<const N: usize>(counts: [(usize, lang::Counted); N]) -> Option<String> {
    let mut parts = told(counts);
    let last = parts.pop()?;
    Some(if parts.is_empty() {
        last
    } else {
        lang::common::and_the_last(&last, parts.join(", "))
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn what_comes_with_the_notes_reads_as_a_sentence() {
        let list = |images, files, tags| {
            listed([
                (images, lang::importing::images),
                (files, lang::importing::other_files),
                (tags, lang::importing::tags),
            ])
        };
        assert_eq!(list(0, 0, 0), None);
        assert_eq!(list(1, 0, 0).as_deref(), Some("1 image"));
        assert_eq!(
            list(3, 1, 12).as_deref(),
            Some("3 images, 1 other file and 12 tags")
        );
    }

    #[test]
    fn a_long_list_of_problems_is_cut_short() {
        let all: Vec<String> = (0..25).map(|n| n.to_string()).collect();
        let shown = cut_short(&all);
        assert_eq!(shown.len(), MOST_PROBLEMS + 1);
        assert_eq!(shown.last().map(String::as_str), Some("And 5 more"));
    }

    #[test]
    fn notes_from_bear_are_read_and_then_brought_as_was_chosen() {
        let dir = tempfile::tempdir().unwrap();
        let (root, chosen) = (dir.path().join("Notes"), dir.path().join("Export"));
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&chosen).unwrap();
        fs::write(chosen.join("Plan.md"), "# Plan\n\n#work\n").unwrap();
        fs::write(chosen.join("Bread.md"), "# Bread\n\nFlour.\n").unwrap();
        let settings = Settings::default();
        let paths = [chosen];
        assert_eq!(name_of(&paths), "Export");

        let (found, folder) = read(Kind::Bear, &paths, &root, &settings);
        let found = found.unwrap();
        let mut choices = Choices::default();
        assert_eq!(folder, "Bear");
        assert_eq!(found.count(choices), 2);
        assert_eq!(found.about("Export", choices), "Export, with 1 tag");
        assert_eq!(found.switches(), [Switch::TagFolders]);
        assert!(found.left_out(choices).is_empty());
        assert!(fs::read_dir(&root).unwrap().next().is_none());

        choices.set(Switch::TagFolders, false);
        let now = crate::dates::Clock::default().now();
        let done = found.import(&root, &settings, choices, now, &|_| {});
        let done = done.unwrap();
        assert_eq!(done.title(), "2 notes imported");
        assert_eq!(done.place(&folder), "In the folder Bear");
        assert!(root.join("Bear/Plan.md").is_file());
    }

    #[test]
    fn links_say_what_is_not_brought() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Notes");
        fs::create_dir_all(&root).unwrap();
        let file = dir.path().join("links.csv");
        let rows = "url,title,folder\nhttps://a.example/,A,Recipes\n\
                    https://a.example/,A again,Recipes\njavascript:void(0),Script,\n";
        fs::write(&file, rows).unwrap();
        let settings = Settings::default();
        let (found, folder) = read(Kind::Links, &[file], &root, &settings);
        let (found, choices) = (found.unwrap(), Choices::default());
        assert_eq!(found.count(choices), 1);
        assert_eq!(
            found.about("links.csv", choices),
            "links.csv, with 1 collection"
        );
        assert_eq!(found.switches(), [Switch::Collections]);
        assert_eq!(
            found.left_out(choices),
            [
                "1 link in the file more than once",
                "1 link not on the web, such as a script"
            ]
        );
        assert_eq!(folder, "Links");
        assert!(
            Kind::Links
                .place(&folder)
                .starts_with("Each link is a file in Links.")
        );
    }
}

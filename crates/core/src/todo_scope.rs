//! Which todos the Todo page shows: all of them, or those of one folder or one tag (the plan,
//! section 3.14). It is one choice for the list, the calendar and the board.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::index::Index;
use crate::library::{Folder, Library};
use crate::todo::Group;
use crate::{lang, tags};

/// How one is written in the settings.
const FOLDER: &str = "folder:";
const TAG: &str = "tag:";

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum TodoScope {
    #[default]
    All,
    /// Those in the notes of a folder and of the folders in it.
    Folder(PathBuf),
    /// Those with a tag, by its key, or with one under it. A tag in the line of a todo is that
    /// todo's own, and any other that a note has is for all of its todos.
    Tag(String),
}

impl TodoScope {
    pub fn read(written: &str) -> TodoScope {
        if let Some(folder) = written.strip_prefix(FOLDER).filter(|rel| !rel.is_empty()) {
            TodoScope::Folder(PathBuf::from(folder))
        } else if let Some(tag) = written.strip_prefix(TAG).filter(|tag| tags::is_name(tag)) {
            TodoScope::Tag(tags::key(tag))
        } else {
            TodoScope::All
        }
    }

    pub fn written(&self) -> String {
        match self {
            TodoScope::All => String::new(),
            TodoScope::Folder(folder) => format!("{FOLDER}{}", folder.display()),
            TodoScope::Tag(tag) => format!("{TAG}{tag}"),
        }
    }

    /// The same, or all of them when its folder or its tag is not in the notes any more, so
    /// that nothing is kept out of sight by something that has gone.
    pub fn in_use(self, library: &Library, index: &Index) -> TodoScope {
        let is_there = match &self {
            TodoScope::All => true,
            TodoScope::Folder(folder) => library.has_folder(folder),
            TodoScope::Tag(key) => index.tags().iter().any(|tag| tag.key == *key),
        };
        if is_there { self } else { TodoScope::All }
    }

    /// What it is called where it is chosen: `All todos`, `Work / Clients` or `#home`.
    pub fn name(&self, index: &Index) -> String {
        match self {
            TodoScope::All => lang::todos::all_todos().to_owned(),
            TodoScope::Folder(folder) => {
                let parts = folder.iter().map(|part| part.to_string_lossy());
                parts.collect::<Vec<_>>().join(" / ")
            }
            TodoScope::Tag(key) => {
                let tag = index.tags().iter().find(|tag| tag.key == *key);
                format!("#{}", tag.map_or(key, |tag| &tag.name))
            }
        }
    }

    /// Whether it has the todo that says `text` in the note at `rel`.
    pub fn has(&self, rel: &Path, text: &str, index: &Index) -> bool {
        match self {
            TodoScope::All => true,
            TodoScope::Folder(folder) => rel.starts_with(folder),
            TodoScope::Tag(key) => {
                index.tags_for_todos(rel).contains(key)
                    || own_tags(text).any(|tag| tags::is_under(&tag, key))
            }
        }
    }

    /// The todos it has, with a note that has none of them left out.
    pub fn of(&self, groups: &[Group], index: &Index) -> Vec<Group> {
        let within = |group: &Group| {
            let whole = match self {
                TodoScope::All => true,
                TodoScope::Folder(folder) => group.rel.starts_with(folder),
                TodoScope::Tag(key) => index.tags_for_todos(&group.rel).contains(key),
            };
            if whole {
                return Some(group.clone());
            }
            if !matches!(self, TodoScope::Tag(_)) {
                return None;
            }
            let items = group.items.iter();
            let items = items.filter(|item| self.has(&group.rel, &item.text, index));
            let items: Vec<_> = items.cloned().collect();
            (!items.is_empty()).then(|| Group {
                rel: group.rel.clone(),
                title: group.title.clone(),
                daily: group.daily,
                items,
            })
        };
        groups.iter().filter_map(within).collect()
    }
}

/// The keys of the tags in the line of a todo.
fn own_tags(text: &str) -> impl Iterator<Item = String> {
    let found = tags::find(text).into_iter();
    found.map(|found| tags::key(&found.name))
}

/// What there is to choose from: the folders and the tags that have todos, in the order the
/// sidebar has them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Choices {
    pub folders: Vec<PathBuf>,
    /// By their names as written, without the `#`.
    pub tags: Vec<String>,
}

/// The choices for these todos, which are all there are. The one that is made is among them
/// even if the last of its todos has gone.
pub fn choices(groups: &[Group], library: &Library, index: &Index, now: &TodoScope) -> Choices {
    let mut within: BTreeSet<&Path> = BTreeSet::new();
    let mut tagged: BTreeSet<String> = BTreeSet::new();
    for group in groups {
        within.extend(group.rel.ancestors().skip(1));
        tagged.extend(index.tags_for_todos(&group.rel).iter().cloned());
        for item in group.items.iter().filter(|item| item.text.contains('#')) {
            for tag in own_tags(&item.text) {
                tagged.extend(tags::with_parents(&tag).map(str::to_owned));
            }
        }
    }
    let folders = Folder::all(&library.folders).into_iter();
    let folders = folders.map(|(folder, _)| folder.rel.clone());
    let tags = index.tags().iter();
    Choices {
        folders: folders
            .filter(|rel| within.contains(rel.as_path()) || *now == TodoScope::Folder(rel.clone()))
            .collect(),
        tags: tags
            .filter(|tag| tagged.contains(&tag.key) || *now == TodoScope::Tag(tag.key.clone()))
            .map(|tag| tag.name.clone())
            .collect(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::fs;

    use super::*;
    use crate::library::Places;
    use crate::settings::Settings;

    fn notes(files: &[(&str, &str)]) -> (tempfile::TempDir, Library, Index, Vec<Group>) {
        let root = tempfile::tempdir().unwrap();
        for (rel, text) in files {
            let path = root.path().join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let settings = Settings::default();
        let places = Places {
            daily: settings.daily_folder(),
            links: settings.links_folder(),
            templates: settings.templates_folder(),
        };
        let library = crate::library::scan(root.path(), places).unwrap();
        let index = Index::build(&library);
        let groups = index.todos(&library, places);
        (root, library, index, groups)
    }

    fn said(groups: &[Group]) -> Vec<String> {
        let items = groups.iter().flat_map(|group| &group.items);
        let mut items: Vec<String> = items.map(|item| item.text.clone()).collect();
        items.sort();
        items
    }

    const FILES: [(&str, &str); 5] = [
        (
            "Daily/2026-12-31.md",
            "# Day\n\n- [ ] Call Mum #Home/family\n- [ ] Bins\n",
        ),
        ("Work/Site.md", "# Site\n\n#web\n\n- [ ] Copy\n- [x] Logo\n"),
        (
            "Work/Clients/Hill.md",
            "---\ntags: [web]\n---\n\n- [ ] Invoice #money\n",
        ),
        ("House.md", "# House\n\n#home\n\n- [ ] Paint\n"),
        ("Worked.md", "# Worked\n\n- [ ] Not in Work\n"),
    ];

    #[test]
    fn a_folder_has_the_todos_of_the_folders_in_it() {
        let (_root, _, index, groups) = notes(&FILES);
        let of = |scope: &str| said(&TodoScope::read(scope).of(&groups, &index));
        assert_eq!(of("folder:Work"), ["Copy", "Invoice #money", "Logo"]);
        assert_eq!(of("folder:Work/Clients"), ["Invoice #money"]);
        assert_eq!(of("").len(), 7);
    }

    #[test]
    fn a_tag_in_a_todo_is_its_own_and_one_in_the_note_is_for_them_all() {
        let (_root, _, index, groups) = notes(&FILES);
        let of = |scope: &str| said(&TodoScope::read(scope).of(&groups, &index));
        assert_eq!(of("tag:web"), ["Copy", "Invoice #money", "Logo"]);
        assert_eq!(of("tag:money"), ["Invoice #money"]);
        // The one under it counts, and the other todo of that day does not.
        assert_eq!(of("tag:home"), ["Call Mum #Home/family", "Paint"]);
        assert_eq!(of("tag:home/family"), ["Call Mum #Home/family"]);
        // What is about to be added is asked about in the same way.
        let day = Path::new("Daily/2026-12-31.md");
        let home = TodoScope::Tag("home".to_owned());
        assert!(home.has(day, "Post the form #home", &index));
        assert!(!home.has(day, "Post the form", &index));
    }

    #[test]
    fn what_has_todos_is_offered_and_what_has_gone_is_let_go_of() {
        let (_root, library, index, groups) = notes(&FILES);
        let all = choices(&groups, &library, &index, &TodoScope::All);
        let folders: Vec<_> = all.folders.iter().map(|rel| rel.display()).collect();
        let folders: Vec<String> = folders.iter().map(ToString::to_string).collect();
        assert_eq!(folders, ["Daily", "Work", "Work/Clients"]);
        let tags: Vec<String> = all.tags.iter().map(|tag| tag.to_lowercase()).collect();
        assert_eq!(tags, ["home", "home/family", "money", "web"]);

        let in_use = |scope: &str| TodoScope::read(scope).in_use(&library, &index);
        assert_eq!(in_use("folder:Work"), TodoScope::Folder("Work".into()));
        assert_eq!(in_use("folder:Gone"), TodoScope::All);
        assert_eq!(in_use("tag:WEB"), TodoScope::Tag("web".to_owned()));
        assert_eq!(in_use("tag:gone"), TodoScope::All);
        let name = |scope: &str| TodoScope::read(scope).name(&index);
        assert_eq!(name("folder:Work/Clients"), "Work / Clients");
        assert_eq!(name("tag:web"), "#web");
    }

    #[test]
    fn it_is_written_as_it_is_read() {
        for written in ["", "folder:Work/Clients", "tag:home/family"] {
            assert_eq!(TodoScope::read(written).written(), written);
        }
        for odd in ["folder:", "tag:", "tag:a b", "Work"] {
            assert_eq!(TodoScope::read(odd), TodoScope::All, "{odd}");
        }
    }
}

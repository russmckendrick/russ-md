//! The icons a folder can be given (the plan, section 3.22), and finding one by a word.
//!
//! They are Lucide's (ISC, and MIT for those that came from Feather), at the version GPUI
//! Kit's assets crate has. That crate has the drawings, which the app embeds; what is here
//! is each icon's name and the words Lucide lists it under, so that "work" finds the
//! briefcase. `icons/lucide.tsv` is made from the `tags.json` of `lucide-static` 1.43.0:
//! a name, a tab, and its words with commas between them. When GPUI Kit is updated and
//! brings another Lucide, the file is made again; a test in the app fails if a name in it
//! has no drawing.

use std::sync::LazyLock;

use crate::lang;

const TABLE: &str = include_str!("../icons/lucide.tsv");

/// The ones offered first, before anything is typed: what folders of notes are often about.
const FIRST: &[&str] = &[
    "briefcase",
    "users",
    "rocket",
    "house",
    "book-open",
    "lightbulb",
    "star",
    "heart",
    "calendar",
    "camera",
    "music",
    "plane",
    "utensils",
    "dumbbell",
    "graduation-cap",
    "flask-conical",
    "code",
    "terminal",
    "server",
    "palette",
    "pen-line",
    "shopping-cart",
    "wallet",
    "leaf",
    "bike",
    "coffee",
    "gamepad-2",
    "film",
    "wrench",
    "key",
    "lock",
    "globe",
    "map",
    "mountain",
    "sun",
    "cloud",
    "umbrella",
    "dog",
    "cat",
];

struct Listed {
    name: &'static str,
    tags: Vec<&'static str>,
}

static ICONS: LazyLock<Vec<Listed>> = LazyLock::new(|| {
    TABLE
        .lines()
        .filter_map(|line| {
            let (name, tags) = line.split_once('\t')?;
            Some(Listed {
                name,
                tags: tags.split(',').filter(|tag| !tag.is_empty()).collect(),
            })
        })
        .collect()
});

/// Every icon's name, in order.
pub fn all() -> impl Iterator<Item = &'static str> {
    ICONS.iter().map(|icon| icon.name)
}

/// The icon called `name`, if there is one: a file written by a later version may name one
/// this version does not have.
pub fn known(name: &str) -> Option<&'static str> {
    ICONS
        .binary_search_by(|icon| icon.name.cmp(name))
        .ok()
        .and_then(|at| ICONS.get(at))
        .map(|icon| icon.name)
}

/// An icon's name as words: "book open" for `book-open`.
pub fn label(name: &str) -> String {
    name.replace('-', " ")
}

/// How well one typed word fits an icon. Lower is better.
fn fit(icon: &Listed, word: &str) -> Option<u8> {
    if icon.name == word {
        return Some(0);
    }
    if icon.name.split('-').any(|part| part == word) {
        return Some(1);
    }
    if icon.tags.contains(&word) {
        return Some(2);
    }
    if icon.name.split('-').any(|part| part.starts_with(word)) {
        return Some(3);
    }
    let begins = |tag: &&str| tag.split([' ', '-']).any(|part| part.starts_with(word));
    icon.tags.iter().any(begins).then_some(4)
}

/// The icons that fit every word of `typed`, the best first. With nothing typed it is all
/// of them, those folders often want before the rest.
pub fn find(typed: &str) -> Vec<&'static str> {
    let typed = typed.to_lowercase();
    let words: Vec<&str> = typed
        .split(|character: char| character.is_whitespace() || character == '-')
        .filter(|word| !word.is_empty())
        .collect();
    if words.is_empty() {
        let first = FIRST.iter().filter_map(|name| known(name));
        return first
            .chain(all().filter(|name| !FIRST.contains(name)))
            .collect();
    }
    let mut found: Vec<(u32, &'static str)> = ICONS
        .iter()
        .filter_map(|icon| {
            let score = words.iter().try_fold(0, |score, word| {
                fit(icon, word).map(|fit| score + u32::from(fit))
            })?;
            Some((score, icon.name))
        })
        .collect();
    // Of two that fit as well, one folders often want, and then the shorter name, which is
    // the plainer drawing.
    found.sort_by_key(|(score, name)| (*score, !FIRST.contains(name), name.len(), *name));
    found.into_iter().map(|(_, name)| name).collect()
}

/// What a folder can have for `typed`: the icons that fit, by name, and none, which is the
/// plain folder. That is first when nothing is typed, and when "folder" is.
pub fn offered(typed: &str) -> Vec<Option<&'static str>> {
    let word = typed.trim().to_lowercase();
    let plain = "folder".starts_with(&word) || lang::folders::plain_folder().starts_with(&word);
    let icons = find(typed).into_iter().map(Some);
    plain.then_some(None).into_iter().chain(icons).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_whole_and_in_order() {
        assert_eq!(ICONS.len(), 1818);
        assert!(ICONS.windows(2).all(|pair| pair[0].name < pair[1].name));
        for name in FIRST {
            assert_eq!(known(name), Some(*name));
        }
        assert_eq!(known("no-such-icon"), None);
    }

    #[test]
    fn an_icon_is_found_by_its_name_and_by_what_it_is_for() {
        assert_eq!(find("briefcase").first(), Some(&"briefcase"));
        assert_eq!(find("work").first(), Some(&"briefcase"));
        assert!(find("Book OPEN").first() == Some(&"book-open"));
        assert_eq!(find("book-open"), find("book open"));
        assert!(find("brief").contains(&"briefcase"));
        assert!(find("zzzz").is_empty());
    }

    #[test]
    fn with_nothing_typed_every_icon_is_offered_once() {
        let mut offered = find("  ");
        assert_eq!(offered.first(), Some(&"briefcase"));
        offered.sort_unstable();
        assert!(offered.iter().copied().eq(all()));
    }

    #[test]
    fn the_plain_folder_is_offered_first_until_something_else_is_typed() {
        for typed in ["", "fold", "Plain"] {
            assert_eq!(offered(typed).first(), Some(&None), "{typed}");
        }
        assert_eq!(offered("work").first(), Some(&Some("briefcase")));
        assert!(offered("zzzz").is_empty());
    }
}

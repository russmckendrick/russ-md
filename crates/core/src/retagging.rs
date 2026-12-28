//! What putting a tag in notes, renaming one or taking it out would do, and what is said of
//! it, before and after (the plan, section 3.13). The change to one note's text is
//! [`retag`](crate::retag), and it is written as [`filing`](crate::filing) does everything.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::compare::Kind;
use crate::compared::{self, Drawn};
use crate::filing::stem_of;
use crate::index::{Index, TagCount};
use crate::library::Library;
use crate::retag::{NotExactly, Retag};
use crate::{lang, link, rank, tags, vault};

/// How many lines of the notes are shown. The rest are counted.
const SHOWN: usize = 300;
/// How many of the tags most used are in the menu of a note.
const IN_MENU: usize = 12;

// ----- A name ------------------------------------------------------------------------------

/// What is wrong with a name that is typed for the tag `name`.
pub fn trouble(typed: &str, name: &str) -> Option<&'static str> {
    if typed.is_empty() {
        Some(lang::tags::type_the_tags_new_name())
    } else if typed == name {
        Some(lang::tags::that_is_its_name_now_type())
    } else if tags::is_name(typed) {
        None
    } else if typed.chars().any(char::is_alphabetic)
        || !typed
            .chars()
            .all(|character| character.is_numeric() || matches!(character, '_' | '-' | '/'))
    {
        Some(lang::tags::a_tag_can_hold_letters_digits())
    } else {
        Some(lang::tags::a_tag_needs_at_least_one())
    }
}

/// The name that is typed, without the `#` that may be typed out of habit.
pub fn named(typed: &str) -> &str {
    let typed = typed.trim();
    typed.strip_prefix('#').unwrap_or(typed)
}

/// The tag that what is typed adds, if it can be one. A tag there is keeps the spelling it
/// has.
pub fn to_add(known: &[TagCount], typed: &str) -> Option<String> {
    let typed = named(typed);
    if !tags::is_name(typed) {
        return None;
    }
    let key = tags::key(typed);
    let there = known.iter().find(|tag| tag.key == key);
    Some(there.map_or(typed, |tag| &tag.name).to_owned())
}

// ----- The tags of notes ---------------------------------------------------------------------

/// How many of `notes` have the tag `key` itself.
fn with(index: &Index, notes: &[PathBuf], key: &str) -> usize {
    let has = |note: &&PathBuf| {
        index
            .tags_of(note)
            .iter()
            .any(|name| tags::key(name) == key)
    };
    notes.iter().filter(has).count()
}

/// What the Tags menu of `notes` lists, in the order of the tags: those most used and those
/// that the notes have, each with whether every one of them has it.
pub fn in_menu<'a>(
    known: &'a [TagCount],
    index: &Index,
    notes: &[PathBuf],
) -> Vec<(&'a TagCount, bool)> {
    let mut listed: Vec<_> = known.iter().filter(|tag| tag.notes > 0).collect();
    listed.sort_by_key(|tag| std::cmp::Reverse(tag.notes));
    let mut listed: Vec<_> = listed
        .into_iter()
        .enumerate()
        .filter_map(|(at, tag)| {
            let with = with(index, notes, &tag.key);
            (at < IN_MENU || with > 0).then_some((tag, with == notes.len()))
        })
        .collect();
    listed.sort_by(|(one, _), (other, _)| one.key.cmp(&other.key));
    listed
}

/// The tags that match what is typed, those most used first when nothing is, without those
/// that every one of `notes` has already.
pub fn matching<'a>(
    known: &'a [TagCount],
    index: &Index,
    notes: &[PathBuf],
    typed: &str,
    most: usize,
) -> Vec<&'a TagCount> {
    let mut all: Vec<_> = known
        .iter()
        .filter(|tag| tag.notes > 0 && with(index, notes, &tag.key) < notes.len())
        .collect();
    all.sort_by_key(|tag| std::cmp::Reverse(tag.notes));
    let all = all.into_iter().map(|tag| (tag, tag.name.as_str()));
    let ranked = rank::rank(named(typed), all, most).into_iter();
    ranked.map(|(tag, _)| tag).collect()
}

/// What the tag `key` is called after a change, once no note has it under its old name. None
/// for one that stays. `known` is of the tags after the change.
pub fn follows(retag: &Retag, known: &[TagCount], key: &str) -> Option<String> {
    let there = |key: &str| known.iter().any(|tag| tag.key == key);
    let now = tags::key(&retag.named(key)?);
    (!there(key) && there(&now)).then_some(now)
}

/// What each note is to hold.
#[derive(Default)]
pub struct Edits {
    pub notes: Vec<PathBuf>,
    /// What each of them holds, and is to hold.
    pub edits: Vec<(String, String)>,
    /// Those that cannot be read, or changed without changing something else.
    pub left: Vec<PathBuf>,
}

/// Works out what a change does to `notes`, from their files.
pub fn edits(root: &Path, notes: Vec<PathBuf>, retag: &Retag) -> Edits {
    let mut done = Edits::default();
    for rel in notes {
        let Ok(text) = vault::read_whole(root, &rel) else {
            done.left.push(rel);
            continue;
        };
        match retag.apply(&text) {
            Ok(Some(after)) => {
                done.notes.push(rel);
                done.edits.push((text, after));
            }
            Ok(None) => {}
            Err(NotExactly) => done.left.push(rel),
        }
    }
    done
}

// ----- Everywhere ----------------------------------------------------------------------------

/// A note or a saved page that has the tag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Has {
    pub rel: PathBuf,
    pub title: String,
    pub folder: String,
    /// It is a saved web page and not a note.
    pub link: bool,
}

/// The same with its text, as it is on the disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tagged {
    pub has: Has,
    pub text: String,
}

/// The saved pages with the tag `key` or one under it, in their text or in what they keep
/// of a page.
pub fn links_with(library: &Library, index: &Index, key: &str) -> Vec<PathBuf> {
    let tagged = index.links_tagged(key);
    let under = |tag: &String| tags::is_under(&tags::key(tag), key);
    let links = library.links.iter();
    links
        .filter(|link| tagged.contains(&link.rel) || link.page.tags.iter().any(under))
        .map(|link| link.rel.clone())
        .collect()
}

/// The notes and then the saved pages that have the tag `key` or one under it. One that a
/// sync client has not downloaded is left out, since reading it would fetch it.
pub fn with_tag(library: &Library, index: &Index, key: &str) -> Vec<Has> {
    let has = |rel: &Path, title: &str, link: bool| Has {
        rel: rel.to_owned(),
        title: title.to_owned(),
        folder: {
            let folder = rel.parent().unwrap_or(Path::new(""));
            folder.display().to_string().replace('/', " / ")
        },
        link,
    };
    let notes = index.tagged(key);
    let links = links_with(library, index, key);
    let notes = library
        .notes
        .iter()
        .filter(|note| notes.contains(&note.rel) && !note.cloud)
        .map(|note| has(&note.rel, &note.title, false));
    let links = library
        .links
        .iter()
        .filter(|link| links.contains(&link.rel) && !link.cloud)
        .map(|link| has(&link.rel, &link.page.title, true));
    notes.chain(links).collect()
}

/// Reads them. The number is of those that could not be read.
pub fn read(root: &Path, notes: Vec<Has>) -> (Vec<Tagged>, usize) {
    let count = notes.len();
    let tagged: Vec<Tagged> = notes
        .into_iter()
        .filter_map(|has| {
            let text = vault::read_whole(root, &has.rel).ok()?;
            Some(Tagged { has, text })
        })
        .collect();
    let unread = count - tagged.len();
    (tagged, unread)
}

fn changed(note: &Tagged, retag: &Retag) -> Result<Option<String>, NotExactly> {
    if note.has.link {
        link::retagged(&note.text, &note.has.rel, retag)
    } else {
        retag.apply(&note.text)
    }
}

/// What the sheet's button would do, and what is said about it.
#[derive(Default)]
pub struct Ready {
    pub retag: Option<Retag>,
    /// The notes that change, with what each holds and is to hold.
    pub notes: Vec<PathBuf>,
    pub edits: Vec<(String, String)>,
    /// How many of them are links.
    pub links: usize,
    /// How many of them change in their front matter.
    pub in_front: usize,
    /// Those that cannot be changed without changing something else, by title.
    pub left: Vec<String>,
    pub rows: Vec<Row>,
    /// How many notes are not among the rows.
    pub more: usize,
}

pub enum Row {
    Note { title: String, folder: String },
    Line(Drawn),
}

/// Goes through the notes that have the tag. Without a change to make, the lines that have
/// the tag are shown as they are.
pub fn go_through(tagged: &[Tagged], key: &str, retag: Option<Retag>) -> Ready {
    let mut ready = Ready::default();
    // Any other name finds the lines that have the tag.
    let other = Retag::rename(key, &format!("{key}-"));
    let mut full = false;
    for note in tagged {
        let after = match &retag {
            Some(retag) => match changed(note, retag) {
                Ok(Some(after)) => Some(after),
                Ok(None) => continue,
                Err(NotExactly) => {
                    ready.left.push(note.has.title.clone());
                    continue;
                }
            },
            None => None,
        };
        if !full {
            let lines: Vec<Drawn> = match &after {
                Some(after) => compared::changed(&note.text, after),
                None => other
                    .as_ref()
                    .and_then(|other| changed(note, other).ok().flatten())
                    .map(|after| compared::changed(&note.text, &after))
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|line| line.kind == Kind::Removed)
                    .map(Drawn::unmarked)
                    .collect(),
            };
            ready.rows.push(Row::Note {
                title: note.has.title.clone(),
                folder: note.has.folder.clone(),
            });
            ready.rows.extend(lines.into_iter().map(Row::Line));
            full = ready.rows.len() >= SHOWN;
        } else {
            ready.more += 1;
        }
        if let Some(after) = after {
            if tags::front_matter(&note.text) != tags::front_matter(&after) {
                ready.in_front += 1;
            }
            ready.links += usize::from(note.has.link);
            ready.notes.push(note.has.rel.clone());
            ready.edits.push((note.text.clone(), after));
        }
    }
    ready.retag = retag;
    ready
}

/// The sheet that renames a tag or takes it out, but for its window: what it is about, what
/// it has found, and what it says. `typed` is the name in its field, and nothing where the
/// tag is to go.
pub struct Sheet {
    /// The tag, by its key, and its name as the sidebar has it.
    pub key: String,
    pub name: String,
    /// The tags nested under it, by name.
    under: Vec<String>,
    /// Every tag there is, by key, to know when two become one.
    keys: Vec<String>,
    pub tagged: Arc<Vec<Tagged>>,
    /// How many notes were not looked at, since they have not been downloaded, and how
    /// many could not be read.
    away: usize,
    pub unread: usize,
    pub ready: Option<Ready>,
}

impl Sheet {
    /// None when there is no such tag.
    pub fn new(known: &[TagCount], library: &Library, tag: &str) -> Option<Sheet> {
        let key = tags::key(tag.trim_start_matches('#'));
        let name = known.iter().find(|tag| tag.key == key)?.name.clone();
        let under = known
            .iter()
            .filter(|tag| tag.key != key && tags::is_under(&tag.key, &key))
            .map(|tag| tag.name.clone())
            .collect();
        Some(Sheet {
            name,
            under,
            keys: known.iter().map(|tag| tag.key.clone()).collect(),
            tagged: Arc::default(),
            away: library.notes.iter().filter(|note| note.cloud).count()
                + library.links.iter().filter(|link| link.cloud).count(),
            unread: 0,
            ready: None,
            key,
        })
    }

    pub fn title(&self, rename: bool) -> String {
        let what = if rename {
            lang::common::rename()
        } else {
            lang::common::remove()
        };
        format!("{what} “{}”", self.name)
    }

    /// The change that is asked for, or what stands in its way.
    pub fn asked(&self, typed: Option<&str>) -> Result<Retag, &'static str> {
        const NOT_A_TAG: &str = lang::tags::this_tag_cannot_be_changed();
        match typed.map(named) {
            Some(typed) => match trouble(typed, &self.name) {
                Some(trouble) => Err(trouble),
                None => Retag::rename(&self.key, typed).ok_or(NOT_A_TAG),
            },
            None => Retag::remove(&self.key).ok_or(NOT_A_TAG),
        }
    }

    /// What is ready to be done, if it is what is asked for now.
    pub fn to_do(&self, typed: Option<&str>) -> Option<&Ready> {
        let asked = self.asked(typed).ok()?;
        self.ready
            .as_ref()
            .filter(|ready| ready.retag.as_ref() == Some(&asked) && !ready.notes.is_empty())
    }

    /// The words on its button.
    pub fn button(&self, typed: Option<&str>) -> String {
        let to_do = self.to_do(typed);
        let count = to_do.map_or(0, |ready| ready.notes.len());
        let links = to_do.map_or(0, |ready| ready.links);
        let what = match links {
            0 => lang::tags::notes(count),
            links if links == count => lang::tags::links(count),
            // Which are which is said above the lines.
            _ => lang::tags::places(count),
        };
        match (typed.is_some(), count) {
            (true, 0) => lang::common::rename().to_owned(),
            (true, _) => lang::tags::rename_in(&what),
            (false, 0) => lang::common::remove().to_owned(),
            (false, _) => lang::tags::remove_from(&what),
        }
    }

    /// What is said of the change, in pieces, with whether each is one that matters most.
    pub fn words(&self, typed: Option<&str>) -> Vec<(String, bool)> {
        let retag = match self.asked(typed) {
            Ok(retag) => retag,
            Err(trouble) => return vec![(trouble.to_owned(), false)],
        };
        let ready = self.ready.as_ref();
        let Some(ready) = ready.filter(|ready| ready.retag.as_ref() == Some(&retag)) else {
            // For a moment, while it is worked out.
            return Vec::new();
        };
        let mut words: Vec<(String, bool)> = Vec::new();
        let mut say = |text: &str| words.push((text.to_owned(), false));
        let count = ready.notes.len();
        let notes = notes_and_links(count - ready.links, ready.links);
        let front = match ready.in_front {
            0 => String::new(),
            _ if count == 1 => lang::tags::in_its_front_matter().to_owned(),
            front if front == count => lang::tags::in_their_front_matter().to_owned(),
            front => lang::tags::of_them_in_their_front_matter(front),
        };
        let under = self
            .under
            .first()
            .map(|first| (first, retag.named(first), self.under.len()));
        if count == 0 {
            say(lang::tags::nothing_changes());
        } else if let Some(to) = retag.to() {
            let to_key = tags::key(to);
            if to_key != self.key && self.keys.contains(&to_key) {
                say(lang::tags::there_is_already_a());
                words.push((format!("#{to}"), true));
                words.push((lang::tags::the_two_become_one().into(), false));
            }
            words.push((notes, true));
            words.push((lang::tags::changes(count, front), false));
            if let Some((first, Some(now), under)) = under {
                let more = match under {
                    1 => " ".to_owned(),
                    more => lang::tags::the_tags_under_it_go_with(more),
                };
                words.push((more, false));
                words.push((format!("#{first}"), true));
                words.push((lang::tags::becomes().into(), false));
                words.push((format!("#{now}"), true));
                let rest = if under == 1 {
                    "."
                } else {
                    lang::tags::and_so_on()
                };
                words.push((rest.into(), false));
            }
        } else {
            say(lang::tags::it_is_taken_out_of());
            words.push((notes, true));
            words.push((format!("{front}."), false));
            if let Some((first, _, under)) = under {
                words.push((" ".into(), false));
                words.push((format!("#{first}"), true));
                let rest = match under {
                    1 => lang::tags::is_under_it_and_goes_too().to_owned(),
                    2 => lang::tags::and_one_more_under_it_go().to_owned(),
                    more => lang::tags::and_more_under_it_go_too(more - 1),
                };
                words.push((rest, false));
            }
        }
        if !ready.left.is_empty() {
            let left = ready.left.iter().map(|title| format!("“{title}”"));
            let names: Vec<String> = left.collect();
            words.push((
                lang::tags::stay_as_written(names.len(), in_a_row(&names)),
                false,
            ));
        }
        let of_files: [(usize, lang::Counted); 2] = [
            (self.away, lang::tags::files_not_downloaded),
            (self.unread, lang::tags::files_not_read),
        ];
        for (count, said) in of_files {
            if count > 0 {
                words.push((said(count), false));
            }
        }
        words
    }
}

// ----- What is said afterwards ---------------------------------------------------------------

/// Which notes a change left as they were, because something else had changed them or they
/// could not be written: a title, and more about it.
pub fn left_after(
    library: &Library,
    changed: &[PathBuf],
    failed: &[PathBuf],
) -> Option<(String, String)> {
    let mut said = Vec::new();
    if !changed.is_empty() {
        let names = quoted(library, changed);
        said.push(lang::tags::changed_since_so_the_tag_was(
            changed.len(),
            names,
        ));
    }
    if !failed.is_empty() {
        said.push(lang::tags::could_not_be_written(quoted(library, failed)));
    }
    let count = lang::common::files(changed.len() + failed.len());
    (!said.is_empty()).then(|| {
        (
            lang::tags::the_tag_was_not_changed_in(count),
            said.join(" "),
        )
    })
}

/// Which notes a tag could not be put in or taken off, because more than the tag would
/// change or they are not on this Mac.
pub fn left_before(
    library: &Library,
    left: &[PathBuf],
    away: &[PathBuf],
) -> Option<(String, String)> {
    let mut said = Vec::new();
    if !left.is_empty() {
        let names = quoted(library, left);
        said.push(lang::tags::could_not_be_changed_without_changing(names));
    }
    if !away.is_empty() {
        let names = quoted(library, away);
        said.push(lang::tags::not_been_downloaded(away.len(), names));
    }
    let count = lang::common::notes(left.len() + away.len());
    (!said.is_empty()).then(|| {
        (
            lang::tags::the_tag_was_not_changed_in(count),
            said.join(" "),
        )
    })
}

/// The titles of notes and saved pages, in quotation marks.
fn quoted(library: &Library, notes: &[PathBuf]) -> String {
    let title = |rel: &PathBuf| {
        let note = library.note_at(rel).map(|note| note.title.clone());
        let link = || Some(library.link_at(rel)?.page.title.clone());
        let title = note.or_else(link);
        format!("“{}”", title.unwrap_or_else(|| stem_of(rel)))
    };
    in_a_row(&notes.iter().map(title).collect::<Vec<_>>())
}

/// How many notes and links there are, without the kind of which there are none.
pub fn notes_and_links(notes: usize, links: usize) -> String {
    let (n, l) = (lang::common::notes(notes), lang::common::links(links));
    match (notes, links) {
        (_, 0) => n,
        (0, _) => l,
        _ => lang::tags::notes_and_links(&l, &n),
    }
}

/// `a`, `a and b`, `a, b and c`; of more than four, the first three and how many more.
pub fn in_a_row(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [name] => name.clone(),
        [first @ .., last] if names.len() <= 4 => {
            lang::common::and_the_last(last, first.join(", "))
        }
        names => lang::tags::names_and_more(names.len() - 3, names[..3].join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_that_is_not_a_tag_is_told_why() {
        assert_eq!(trouble("job", "work"), None);
        assert_eq!(trouble("Work", "work"), None);
        for (typed, starts) in [
            ("", "Type the"),
            ("work", "That is its name"),
            ("two words", "A tag can hold"),
            ("a//b", "A tag can hold"),
            ("a.b", "A tag can hold"),
            ("2027!", "A tag can hold"),
            ("2027", "A tag needs"),
        ] {
            let told = trouble(typed, "work").unwrap_or_default();
            assert!(told.starts_with(starts), "{typed:?}: {told}");
        }
        assert_eq!(named(" #job "), "job");
    }

    #[test]
    fn notes_are_gone_through_with_what_changes_in_each() {
        let note = |name: &str, text: &str| Tagged {
            has: Has {
                rel: format!("{name}.md").into(),
                title: name.to_owned(),
                folder: String::new(),
                link: false,
            },
            text: text.to_owned(),
        };
        let notes = [
            note("A", "---\ntags: [work]\n---\nOne #work line\nAnother\n"),
            note("B", "#work - and a list\n"),
            note("C", "Nothing\n"),
        ];
        let renamed = go_through(&notes, "work", Retag::rename("work", "job"));
        assert_eq!(renamed.notes, [Path::new("A.md"), Path::new("B.md")]);
        assert_eq!((renamed.in_front, renamed.left.len()), (1, 0));
        // A note's name, then two lines each before and after; then one.
        assert_eq!(renamed.rows.len(), 1 + 4 + 1 + 2);

        let removed = go_through(&notes, "work", Retag::remove("work"));
        assert_eq!(removed.notes, [Path::new("A.md")]);
        assert_eq!(removed.left, ["B"]);

        // Nothing asked for yet: the lines that have the tag, as they are.
        let before = go_through(&notes[..1], "work", None);
        assert!(before.notes.is_empty());
        let lines: Vec<_> = before
            .rows
            .iter()
            .filter_map(|row| match row {
                Row::Line(line) => Some((line.kind, line.text.as_str())),
                Row::Note { .. } => None,
            })
            .collect();
        assert_eq!(
            lines,
            [(Kind::Same, "tags: [work]"), (Kind::Same, "One #work line")]
        );
    }

    #[test]
    fn names_are_put_in_a_row() {
        let names: Vec<String> = ["a", "b", "c", "d", "e"].map(str::to_owned).into();
        assert_eq!(in_a_row(&names[..1]), "a");
        assert_eq!(in_a_row(&names[..2]), "a and b");
        assert_eq!(in_a_row(&names[..4]), "a, b, c and d");
        assert_eq!(in_a_row(&names), "a, b, c and 2 more");
    }
}

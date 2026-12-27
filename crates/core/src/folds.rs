//! The headings that are folded: what is under them is not drawn (the plan, decision 67
//! and section 3.7).
//!
//! What is folded is kept in `folds.json` in the folder the app keeps its state in, never
//! in the notes folder and never in the note, as a pin is (`core::pins`). A folded heading
//! is known by its level and what it says, and by which of those that say the same it is,
//! so it stays folded as the text round it changes. One that is reworded opens.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::ops::Range;
use std::path::{Path, PathBuf};

use pulldown_cmark::{Event, Parser, Tag};
use serde::{Deserialize, Serialize};

use crate::{Error, Result, lang, links, passage};

const FILE_NAME: &str = "folds.json";

/// A heading that is folded.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Folded {
    level: u8,
    text: String,
    /// Which it is of the headings that say this, from the top of the note.
    #[serde(default, skip_serializing_if = "is_first")]
    nth: usize,
}

fn is_first(nth: &usize) -> bool {
    *nth == 0
}

/// A heading that has something to fold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    /// The heading's line, without its line break.
    pub heading: Range<usize>,
    /// What is not drawn when it is folded: from the end of the heading to the end of the
    /// last line with something on it. The blank lines after that stay.
    pub hides: Range<usize>,
    pub key: Folded,
}

impl Section {
    /// Whether it is drawn as the start of a section, with a rule after its words.
    pub fn is_second_level(&self) -> bool {
        self.key.level == 2
    }
}

/// The headings of a note that can be folded, in order. The note's own title is not one,
/// and nor is a heading with nothing under it, or one inside a quotation or a list.
pub fn sections(text: &str) -> Vec<Section> {
    let headings: Vec<_> = passage::headings(text)
        .into_iter()
        .filter(|heading| {
            heading.range.start == 0 || text.as_bytes()[heading.range.start - 1] == b'\n'
        })
        .collect();
    // Where each one's section ends, found from the last heading to the first: `open` is
    // the headings below that nothing has ended yet, the nearest last.
    let mut ends = vec![text.len(); headings.len()];
    let mut open: Vec<usize> = Vec::new();
    for (at, heading) in headings.iter().enumerate().rev() {
        while open
            .last()
            .is_some_and(|&next| headings[next].level > heading.level)
        {
            open.pop();
        }
        if let Some(&next) = open.last() {
            ends[at] = headings[next].range.start;
        }
        open.push(at);
    }
    let body = passage::body_start(text);
    let mut seen: BTreeMap<(u8, &str), usize> = BTreeMap::new();
    let mut found = Vec::new();
    for (at, (heading, end)) in headings.iter().zip(ends).enumerate() {
        let count = seen.entry((heading.level, &heading.text)).or_default();
        let nth = *count;
        *count += 1;
        let is_title = at == 0
            && heading.level == 1
            && text
                .get(body..heading.range.start)
                .is_none_or(|before| before.trim().is_empty());
        let start = heading.range.end;
        let under = text[start..end].trim_end();
        if is_title || under.is_empty() {
            continue;
        }
        found.push(Section {
            heading: heading.range.clone(),
            hides: start..start + under.len(),
            key: Folded {
                level: heading.level,
                text: heading.text.clone(),
                nth,
            },
        });
    }
    found
}

/// What is not drawn, in order: one stretch for each folded heading that is not itself
/// under another.
pub fn hidden(sections: &[Section], folded: &BTreeSet<Folded>) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    for section in sections {
        if folded.contains(&section.key)
            && out
                .last()
                .is_none_or(|last| last.end <= section.heading.start)
        {
            out.push(section.hides.clone());
        }
    }
    out
}

/// Whether a caret at `at` would be where nothing is drawn. The end of the heading is not.
pub fn holds(hidden: &Range<usize>, at: usize) -> bool {
    hidden.start < at && at <= hidden.end
}

/// The headings of `folded` that have to be opened for `at` to be drawn.
pub fn over(sections: &[Section], folded: &BTreeSet<Folded>, at: usize) -> Vec<Folded> {
    sections
        .iter()
        .filter(|section| holds(&section.hides, at) && folded.contains(&section.key))
        .map(|section| section.key.clone())
        .collect()
}

/// `hidden` without what the rest of the note needs from it: the text of a footnote and the
/// address of a link that is written by its name.
pub(crate) fn without_definitions(note: &str, hidden: &[Range<usize>]) -> Vec<Range<usize>> {
    if hidden.is_empty() {
        return Vec::new();
    }
    let mut parser = Parser::new_ext(note, links::options()).into_offset_iter();
    let mut kept: Vec<Range<usize>> = parser
        .by_ref()
        .filter_map(|(event, range)| match event {
            Event::Start(Tag::FootnoteDefinition(_)) => Some(range),
            _ => None,
        })
        .collect();
    kept.extend(
        parser
            .reference_definitions()
            .iter()
            .map(|(_, definition)| definition.span.clone()),
    );
    kept.retain(|range| range.start == 0 || note.as_bytes()[range.start - 1] == b'\n');
    kept.sort_by_key(|range| range.start);
    let mut out = Vec::new();
    for hidden in hidden {
        let mut from = hidden.start;
        for kept in &kept {
            if from <= kept.start && kept.start < hidden.end {
                if from < kept.start {
                    out.push(from..kept.start);
                }
                from = kept.end;
            }
        }
        if from < hidden.end {
            out.push(from..hidden.end);
        }
    }
    out
}

/// The folded headings of every note, for each notes folder the app has been pointed at.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Folds {
    folders: BTreeMap<PathBuf, BTreeMap<PathBuf, BTreeSet<Folded>>>,
}

impl Folds {
    /// Where they are kept, given the folder the app keeps its state in.
    pub fn file(dir: &Path) -> PathBuf {
        dir.join(FILE_NAME)
    }

    /// Reads them from `dir`. A missing file gives none and is not an error.
    pub fn load(dir: &Path) -> Result<Folds> {
        let path = Folds::file(dir);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Folds::default()),
            Err(error) => return Err(Error::io(lang::doing::to_read(), &path, error)),
        };
        serde_json::from_str(&text).map_err(|error| Error::Format {
            what: lang::problems::the_folded_headings_file(),
            path,
            detail: error.to_string(),
        })
    }

    /// Writes them into `dir`, creating the folder if it is not there.
    pub fn save(&self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir).map_err(|error| Error::io(lang::doing::to_create(), dir, error))?;
        let path = Folds::file(dir);
        let mut text = serde_json::to_string(self).map_err(|error| Error::Format {
            what: lang::problems::the_folded_headings(),
            path: path.clone(),
            detail: error.to_string(),
        })?;
        text.push('\n');
        crate::fs::write_atomic(&path, text.as_bytes())
    }

    /// What is folded in a note.
    pub fn of(&self, root: &Path, note: &Path) -> BTreeSet<Folded> {
        self.folders
            .get(root)
            .and_then(|notes| notes.get(note))
            .cloned()
            .unwrap_or_default()
    }

    /// Changes what is folded in a note. Returns whether that is anything new.
    pub fn set(&mut self, root: &Path, note: &Path, folded: BTreeSet<Folded>) -> bool {
        if self.of(root, note) == folded {
            return false;
        }
        let notes = self.folders.entry(root.to_owned()).or_default();
        if folded.is_empty() {
            notes.remove(note);
        } else {
            notes.insert(note.to_owned(), folded);
        }
        if notes.is_empty() {
            self.folders.remove(root);
        }
        true
    }

    /// Follows a note or a folder that was moved or renamed. Returns whether anything
    /// changed.
    pub fn moved(&mut self, root: &Path, from: &Path, to: &Path) -> bool {
        let Some(notes) = self.folders.get_mut(root).filter(|_| from != to) else {
            return false;
        };
        let inside: Vec<PathBuf> = notes
            .keys()
            .filter(|note| note.starts_with(from))
            .cloned()
            .collect();
        for note in &inside {
            if let (Some(folded), Ok(rest)) = (notes.remove(note), note.strip_prefix(from)) {
                let to = if rest.as_os_str().is_empty() {
                    to.to_owned()
                } else {
                    to.join(rest)
                };
                notes.insert(to, folded);
            }
        }
        !inside.is_empty()
    }

    /// Forgets a note, or those in a folder, that went to the Trash.
    pub fn removed(&mut self, root: &Path, path: &Path) -> bool {
        let Some(notes) = self.folders.get_mut(root) else {
            return false;
        };
        let before = notes.len();
        notes.retain(|note, _| !note.starts_with(path));
        let changed = notes.len() != before;
        if notes.is_empty() {
            self.folders.remove(root);
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE: &str = "---\na: b\n---\n# Title\n\nIntro\n\n## One\n\nText\n\n### Deep\n\nMore\n\n## Two\n\n## One\n\nLast\n\n";

    fn at(note: &str, text: &str) -> usize {
        note.find(text).unwrap_or_else(|| panic!("no {text}"))
    }

    fn folded(note: &str, wanted: &[usize]) -> BTreeSet<Folded> {
        let sections = sections(note);
        wanted.iter().map(|&at| sections[at].key.clone()).collect()
    }

    #[test]
    fn a_heading_hides_what_is_under_it_and_not_the_blank_lines_after() {
        let hides: Vec<(&str, &str)> = sections(NOTE)
            .iter()
            .map(|section| (&NOTE[section.heading.clone()], &NOTE[section.hides.clone()]))
            .collect();
        // The title and a heading with nothing under it are not to be folded.
        assert_eq!(
            hides,
            [
                ("## One", "\n\nText\n\n### Deep\n\nMore"),
                ("### Deep", "\n\nMore"),
                ("## One", "\n\nLast"),
            ]
        );
    }

    #[test]
    fn only_a_heading_of_the_note_itself_is_folded() {
        let none: [Section; 0] = [];
        assert_eq!(
            sections("> ## Said\n> x\n\n- # Item\n  x\n\n```\n# code\nx\n```\n"),
            none
        );
        // A second first-level heading is, and so is one with text before it.
        assert_eq!(sections("# A\n\nx\n\n# B\n\ny\n").len(), 1);
        assert_eq!(sections("x\n\n# B\n\ny\n").len(), 1);
        // Underlined headings take both their lines.
        let note = "Big\n---\n\nx\n";
        assert_eq!(&note[sections(note)[0].hides.clone()], "\n\nx");
    }

    #[test]
    fn those_under_a_folded_heading_are_hidden_with_it() {
        let sections = sections(NOTE);
        let all = folded(NOTE, &[0, 1, 2]);
        assert_eq!(
            hidden(&sections, &all),
            [sections[0].hides.clone(), sections[2].hides.clone()]
        );
        // To get to the deepest, both over it are opened.
        assert_eq!(over(&sections, &all, at(NOTE, "More")).len(), 2);
        assert_eq!(over(&sections, &all, at(NOTE, "Text")).len(), 1);
        // The end of the heading is drawn, and so is the blank line before the next.
        assert_eq!(over(&sections, &all, sections[0].heading.end).len(), 0);
        assert_eq!(over(&sections, &all, sections[0].hides.end).len(), 2);
        assert_eq!(over(&sections, &all, sections[0].hides.end + 1).len(), 0);
    }

    #[test]
    fn it_stays_folded_as_the_text_changes_and_opens_when_reworded() {
        let second = folded(NOTE, &[2]);
        let changed = NOTE.replace("Text", "Text and more\n\n- a list");
        let after = sections(&changed);
        assert_eq!(hidden(&after, &second), [after[2].hides.clone()]);
        let reworded = NOTE.replace("## One\n\nLast", "## Once\n\nLast");
        assert!(hidden(&sections(&reworded), &second).is_empty());
    }

    #[test]
    fn what_the_rest_of_the_note_needs_is_kept() {
        let note = "a[^1] [b][c]\n\n## Notes\n\nx\n\n[^1]: Said\n\n[c]: https://x.y\n\nz\n";
        let hides = sections(note)[0].hides.clone();
        let gone = without_definitions(note, &[hides]);
        let mut left = String::new();
        let mut from = 0;
        for range in &gone {
            left.push_str(&note[from..range.start]);
            left.push('|');
            from = range.end;
        }
        left.push_str(&note[from..]);
        assert!(left.contains("[^1]: Said"), "{left}");
        assert!(left.contains("[c]: https://x.y"), "{left}");
        assert!(!left.contains("\nx\n"), "{left}");
        assert!(!left.contains("\nz"), "{left}");
    }

    #[test]
    fn they_are_kept_for_each_note_and_go_with_it() -> std::result::Result<(), String> {
        let dir = tempfile::tempdir().map_err(|error| error.to_string())?;
        let (root, one) = (Path::new("/notes"), folded(NOTE, &[0]));
        let mut folds = Folds::default();
        assert!(folds.set(root, Path::new("Work/A.md"), one.clone()));
        assert!(!folds.set(root, Path::new("Work/A.md"), one.clone()));
        assert!(folds.moved(root, Path::new("Work"), Path::new("Old/Work")));
        assert!(folds.moved(root, Path::new("Old/Work/A.md"), Path::new("B.md")));
        folds.save(dir.path()).map_err(|error| error.to_string())?;
        let mut read = Folds::load(dir.path()).map_err(|error| error.to_string())?;
        assert_eq!(read, folds);
        assert_eq!(read.of(root, Path::new("B.md")), one);
        assert!(read.removed(root, Path::new("B.md")));
        assert_eq!(read, Folds::default());
        Ok(())
    }

    /// Every key typed in a note asks for these, so a long one must not wait for them.
    #[test]
    #[ignore = "a measurement: run it with --release --ignored --nocapture"]
    fn how_long_a_long_note_takes() {
        let note =
            "## A heading\n\nSome words with **marks** and a [[Link]].\n\n- [ ] one\n- [x] two\n\n"
                .repeat(1430);
        let began = std::time::Instant::now();
        let found = sections(&note).len();
        println!(
            "{} bytes, {found} sections: {:?}",
            note.len(),
            began.elapsed()
        );
    }
}

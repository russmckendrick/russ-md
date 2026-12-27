//! What the app remembers about spelling, so that the system's checker is asked as
//! little as possible and never while the user waits (the plan, sections 3.11 and 5.1).
//!
//! The checker itself is the system's, and is asked in `crate::speller`. This is the part
//! that needs no system: a cache of lines already checked, keyed by their prose, and the arithmetic
//! between a whole note and its lines. Typing changes one line, so one line is checked;
//! the rest of the note is answered from here.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use crate::markdown::Scan;

/// The most lines remembered. A line is a few hundred bytes, so this is a few megabytes
/// at the outside; past it the cache starts again, which costs one more check of the
/// note on screen.
const CAPACITY: usize = 20_000;

/// What the checker found in some lines: each line's prose, and the byte ranges of the
/// misspelt words in it.
pub type Checked = Vec<(String, Vec<Range<usize>>)>;

/// Lines that have been checked, and what was found in them.
#[derive(Debug, Default)]
pub struct Cache {
    /// A line's prose, and the byte ranges in it of the words not in the dictionary.
    lines: HashMap<String, Vec<Range<usize>>>,
}

/// What the cache knows about a note.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Lookup {
    /// The misspelt words found so far, as byte ranges of the note's text, in order.
    pub misspelt: Vec<Range<usize>>,
    /// The lines, as their prose, that have not been checked yet. No line is here twice.
    pub unchecked: Vec<String>,
}

impl Cache {
    /// The misspelt words of `text` in the lines already checked, and the lines still to
    /// check. Words in `ignored` are left out.
    pub fn lookup(&self, text: &str, scan: &Scan, ignored: &HashSet<String>) -> Lookup {
        let mut lookup = Lookup::default();
        let mut asked = HashSet::new();
        let mut start = 0;
        for line in text.split('\n') {
            let prose = scan.prose_of(line, start);
            if !prose.trim().is_empty() {
                match self.lines.get(&prose) {
                    Some(found) => {
                        for range in found {
                            if !ignored.contains(&prose[range.clone()]) {
                                lookup.misspelt.push(start + range.start..start + range.end);
                            }
                        }
                    }
                    None => {
                        if asked.insert(prose.clone()) {
                            lookup.unchecked.push(prose);
                        }
                    }
                }
            }
            start += line.len() + 1;
        }
        lookup
    }

    /// Remembers what the checker found in a line. Ranges that are not on character
    /// boundaries of the line, or are empty, are dropped.
    pub fn store(&mut self, prose: String, found: Vec<Range<usize>>) {
        if self.lines.len() >= CAPACITY {
            self.lines.clear();
        }
        let found = found
            .into_iter()
            .filter(|range| {
                range.start < range.end
                    && prose.is_char_boundary(range.start)
                    && prose.is_char_boundary(range.end)
                    && range.end <= prose.len()
            })
            .collect();
        self.lines.insert(prose, found);
    }

    /// Forgets everything: after a word is learned, every line that held it is stale.
    pub fn clear(&mut self) {
        self.lines.clear();
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
}

/// Shares out what the checker found in `lines` joined by `\n`.
///
/// The system counts in UTF-16 code units; `found` is its ranges in the joined text, as
/// `(location, length)`. The result has, for each line, the byte ranges within it. A
/// range that crosses a line end, or falls outside the text, is dropped.
pub fn share_out(lines: &[String], found: &[(usize, usize)]) -> Vec<Vec<Range<usize>>> {
    // Where each line starts in the joined text, in UTF-16 units.
    let mut starts = Vec::with_capacity(lines.len());
    let mut at = 0;
    for line in lines {
        starts.push(at);
        at += line.encode_utf16().count() + 1;
    }
    let mut shared = vec![Vec::new(); lines.len()];
    for &(location, length) in found {
        let index = match starts.binary_search(&location) {
            Ok(index) => index,
            Err(0) => continue,
            Err(index) => index - 1,
        };
        let line = &lines[index];
        let from = location - starts[index];
        let (Some(start), Some(end)) = (byte_offset(line, from), byte_offset(line, from + length))
        else {
            continue;
        };
        if start < end {
            shared[index].push(start..end);
        }
    }
    shared
}

/// The byte offset in `line` of the UTF-16 offset `units`, if that is on a character
/// boundary and inside the line.
fn byte_offset(line: &str, units: usize) -> Option<usize> {
    let mut counted = 0;
    for (offset, character) in line.char_indices() {
        if counted == units {
            return Some(offset);
        }
        counted += character.len_utf16();
    }
    (counted == units).then_some(line.len())
}

/// The misspelt words to underline: all of them but the word the caret is in or at the
/// end of, which is still being typed (section 3.11). `caret` is `None` when there is a
/// selection, or the editor is not focused.
pub fn to_underline(misspelt: &[Range<usize>], caret: Option<usize>) -> Vec<Range<usize>> {
    misspelt
        .iter()
        .filter(|range| caret.is_none_or(|caret| caret < range.start || caret > range.end))
        .cloned()
        .collect()
}

/// The misspelt word at `offset`, if there is one: the word a right-click landed on.
pub fn word_at(misspelt: &[Range<usize>], offset: usize) -> Option<Range<usize>> {
    misspelt
        .iter()
        .find(|range| range.start <= offset && offset <= range.end)
        .cloned()
}

#[cfg(test)]
// A list of one range is what these tests mean to compare with.
#[allow(clippy::single_range_in_vec_init)]
mod tests {
    use super::*;
    use crate::markdown::scan;

    fn found_in(text: &str, cache: &Cache, ignored: &[&str]) -> Vec<String> {
        let ignored = ignored.iter().map(|word| (*word).to_owned()).collect();
        cache
            .lookup(text, &scan(text), &ignored)
            .misspelt
            .into_iter()
            .map(|range| text[range].to_owned())
            .collect()
    }

    /// A stand-in for the system's checker: every word of the prose that is in `wrong`.
    fn check(cache: &mut Cache, text: &str, wrong: &[&str]) -> usize {
        let lookup = cache.lookup(text, &scan(text), &HashSet::new());
        let asked = lookup.unchecked.len();
        for prose in lookup.unchecked {
            let mut found = Vec::new();
            for word in wrong {
                let mut from = 0;
                while let Some(at) = prose[from..].find(word) {
                    found.push(from + at..from + at + word.len());
                    from += at + word.len();
                }
            }
            found.sort_by_key(|range| range.start);
            cache.store(prose, found);
        }
        asked
    }

    #[test]
    fn a_note_is_checked_once_and_then_answered_from_the_cache() {
        let text = "# Teh plan\n\nRenew teh domain.\n\nRenew teh domain.\n";
        let mut cache = Cache::default();
        // Nothing is known at first; the repeated line is asked about once.
        assert!(found_in(text, &cache, &[]).is_empty());
        assert_eq!(check(&mut cache, text, &["Teh", "teh"]), 2);
        assert_eq!(found_in(text, &cache, &[]), ["Teh", "teh", "teh"]);
        assert_eq!(check(&mut cache, text, &["Teh", "teh"]), 0);
    }

    #[test]
    fn typing_in_one_line_asks_about_that_line_only() {
        let before = "First lien here.\nSecond line.\nThird line.\n";
        let after = "First lien here.\nSecond line, with moer.\nThird line.\n";
        let mut cache = Cache::default();
        assert_eq!(check(&mut cache, before, &["lien", "moer"]), 3);
        let lookup = cache.lookup(after, &scan(after), &HashSet::new());
        assert_eq!(lookup.unchecked, ["Second line, with moer."]);
        // What was known is still shown while the new line is checked.
        assert_eq!(lookup.misspelt, [6..10]);
        assert_eq!(check(&mut cache, after, &["lien", "moer"]), 1);
        assert_eq!(found_in(after, &cache, &[]), ["lien", "moer"]);
    }

    #[test]
    fn only_prose_is_checked() {
        let text = "---\ntitle: Nrothwind\n---\n# Teh **plann**\n\n`teh code` and [[Teh note]] at https://teh.example\n\n```\nteh\n```\n";
        let mut cache = Cache::default();
        check(&mut cache, text, &["Nrothwind", "Teh", "teh", "plann"]);
        assert_eq!(found_in(text, &cache, &[]), ["Teh", "plann"]);
        // The checker was never shown the code, the link target or the address.
        assert!(cache.lines.keys().all(|line| !line.contains("teh")));
        assert!(cache.lines.keys().all(|line| !line.contains("Nrothwind")));
    }

    #[test]
    fn an_ignored_word_is_left_out_for_that_note_only() {
        let text = "Ask Sam about Nrothwind and teh renewal.\n";
        let mut cache = Cache::default();
        check(&mut cache, text, &["Nrothwind", "teh"]);
        assert_eq!(found_in(text, &cache, &["Nrothwind"]), ["teh"]);
        // Another note, with nothing ignored, still shows it: the cache is shared.
        assert_eq!(found_in(text, &cache, &[]), ["Nrothwind", "teh"]);
    }

    #[test]
    fn learning_a_word_starts_again() {
        let text = "Ask about Nrothwind.\n";
        let mut cache = Cache::default();
        check(&mut cache, text, &["Nrothwind"]);
        assert_eq!(cache.len(), 1);
        cache.clear();
        assert!(cache.is_empty());
        assert_eq!(check(&mut cache, text, &[]), 1);
        assert!(found_in(text, &cache, &[]).is_empty());
    }

    #[test]
    fn the_checker_s_ranges_are_shared_out_by_line() {
        let lines = [
            "Teh plan".to_owned(),
            "naïve 🦀 wrnog".to_owned(),
            "日本語 teh".to_owned(),
        ];
        // In UTF-16 units of "Teh plan\nnaïve 🦀 wrnog\n日本語 teh": the crab is two units.
        let found = [(0, 3), (18, 5), (28, 3)];
        let shared = share_out(&lines, &found);
        assert_eq!(&lines[0][shared[0][0].clone()], "Teh");
        assert_eq!(&lines[1][shared[1][0].clone()], "wrnog");
        assert_eq!(&lines[2][shared[2][0].clone()], "teh");
        assert_eq!(shared.iter().map(Vec::len).sum::<usize>(), 3);
    }

    #[test]
    fn ranges_that_make_no_sense_are_dropped() {
        let lines = ["one 🦀".to_owned(), "two".to_owned()];
        // Across a line end, inside the crab, past the end, and empty.
        let found = [(4, 5), (5, 1), (40, 2), (0, 0)];
        assert_eq!(
            share_out(&lines, &found),
            vec![Vec::<Range<usize>>::new(); 2]
        );
        assert!(share_out(&[], &[(0, 1)]).is_empty());

        let mut cache = Cache::default();
        cache.store("é".to_owned(), vec![0..1, 0..9, 2..2, 0..2]);
        assert_eq!(cache.lines.get("é"), Some(&vec![0..2]));
    }

    #[test]
    fn the_word_being_typed_is_not_underlined() {
        let misspelt = [4..7, 12..17];
        assert_eq!(to_underline(&misspelt, None), misspelt);
        // The caret at the end of a word, or in it: still typing.
        assert_eq!(to_underline(&misspelt, Some(7)), [12..17]);
        assert_eq!(to_underline(&misspelt, Some(14)), [4..7]);
        // One past the word (a space was typed): the underline appears.
        assert_eq!(to_underline(&misspelt, Some(8)), misspelt);
        assert_eq!(word_at(&misspelt, 5), Some(4..7));
        assert_eq!(word_at(&misspelt, 17), Some(12..17));
        assert_eq!(word_at(&misspelt, 9), None);
    }

    #[test]
    fn the_cache_does_not_grow_without_end() {
        let mut cache = Cache::default();
        for line in 0..CAPACITY + 10 {
            cache.store(format!("line {line}"), Vec::new());
        }
        assert!(cache.len() <= CAPACITY);
        assert!(cache.lines.contains_key(&format!("line {}", CAPACITY + 9)));
    }
}

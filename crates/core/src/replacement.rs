//! The text replacements the user has set in macOS, while a note is written (the plan, section
//! 3.41): "omw" and a space is "On my way! ".
//!
//! Which words are replaced, and with what, is the system's to say, and it is asked in
//! `crate::speller`. What is settled here is when a word has been finished, which part of the
//! note is asked about, and where nothing is replaced: in code, links, tags and front matter,
//! as with spelling. Nothing here touches the disk, the system or an editor.

use std::ops::Range;

use crate::formatting::Change;
use crate::markdown::Scan;
use crate::{links, table};

/// What the system would replace in a piece of text, as its bytes, and with what.
pub type Found = Vec<(Range<usize>, String)>;

/// The most of a line that is asked about, in bytes. It has to hold the longest shortcut and
/// what is before it, since a longer shortcut wins over the end of it.
const CONTEXT: usize = 160;

/// A word that has just been finished.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    /// Where it ends.
    end: usize,
    /// Where the caret is, with what finished the word before it.
    caret: usize,
}

impl Word {
    /// The word that was finished by the change from `was` to `now`, which has the caret at
    /// `caret`: one character was typed that ends a word, or a new line begun.
    pub fn finished(was: &str, now: &str, caret: usize) -> Option<Word> {
        let typed = typed(was, now, caret)?;
        finishes(&now[typed.clone()]).then_some(Word {
            end: typed.start,
            caret,
        })
    }

    /// The word before the caret, when a key that types nothing goes on from it, such as `tab`
    /// to the next cell of a table. For when it has just been [`typed`]: going through cells
    /// that were written before changes nothing in them.
    pub fn before(text: &str, caret: usize) -> Option<Word> {
        let goes_on = text.get(caret..)?.chars().next();
        (!goes_on.is_some_and(char::is_alphanumeric)).then_some(Word { end: caret, caret })
    }

    /// Puts what the system has for the word in its place, if it has anything. `ask` is given
    /// a piece of the line it is in. The caret stays after what finished the word.
    pub fn replaced(
        &self,
        text: &str,
        scan: &Scan,
        ask: impl FnOnce(&str) -> Found,
    ) -> Option<Change> {
        let start = text[..self.end].rfind('\n').map_or(0, |at| at + 1);
        let before = &text[start..self.end];
        if before.is_empty() || before.ends_with(char::is_whitespace) {
            return None;
        }
        // With what finished the word, so that a shortcut that goes on past it is left to be
        // finished too.
        let line_end = text[self.end..]
            .find('\n')
            .map_or(text.len(), |at| self.end + at);
        let asked = start + cut(before)..self.caret.min(line_end);
        let found = ask(&text[asked.clone()]);
        let (range, with) = found.into_iter().find_map(|(range, with)| {
            let range = asked.start + range.start..asked.start + range.end;
            (range.end == self.end && !range.is_empty()).then_some((range, with))
        })?;
        let word = text.get(range.clone())?;
        if with == word || !is_prose(scan, text, start, &range) {
            return None;
        }
        let with = if table::is_in_table(text, range.start) {
            table::in_cell(&with)
        } else {
            with
        };
        // What finished the word is in the change too, so that undoing and redoing it leave
        // the caret after that, as typing did.
        let with = with + &text[self.end..self.caret];
        let caret = range.start + with.len();
        Some(Change {
            range: range.start..self.caret,
            with,
            select: caret..caret,
        })
    }
}

/// What was put in before the caret, if that is all that the change from `was` to `now` did.
pub fn typed(was: &str, now: &str, caret: usize) -> Option<Range<usize>> {
    let added = now.len().checked_sub(was.len()).filter(|len| *len > 0)?;
    let start = caret.checked_sub(added)?;
    let same = was.get(..start)? == now.get(..start)? && was.get(start..)? == now.get(caret..)?;
    (same && now.is_char_boundary(start)).then_some(start..caret)
}

/// Whether what was typed finishes the word before it.
fn finishes(typed: &str) -> bool {
    let mut characters = typed.chars();
    match characters.next() {
        // A new line may begin with the space, the mark or the box of the one above.
        Some('\n') => characters.all(|c| {
            c.is_whitespace()
                || c.is_ascii_digit()
                || matches!(c, '-' | '*' | '+' | '>' | '.')
                || matches!(c, ')' | '[' | ']')
        }),
        // Not a hyphen, an apostrophe, a slash or an underscore, which go on with a word.
        Some(c) => {
            characters.next().is_none()
                && (c.is_whitespace()
                    || matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | '…' | '–' | '—')
                    || matches!(c, ')' | ']' | '}' | '"' | '”' | '»' | '*' | '=' | '~' | '|'))
        }
        None => false,
    }
}

/// Where in `line` to begin asking: its start, or for a long one the first place near its end
/// that a word is not in the middle of.
fn cut(line: &str) -> usize {
    let mut at = line.len().saturating_sub(CONTEXT);
    while !line.is_char_boundary(at) {
        at += 1;
    }
    if at == 0 {
        return 0;
    }
    let space = line[at..].find(char::is_whitespace);
    space.map_or(line.len(), |space| at + space)
}

/// Whether the word is prose, and not in something that is still being typed: code whose
/// second backtick is to come, or the name of a note.
fn is_prose(scan: &Scan, text: &str, line_start: usize, word: &Range<usize>) -> bool {
    let prose = |at: usize| scan.is_prose(at);
    if !text[word.clone()]
        .char_indices()
        .all(|(at, _)| prose(word.start + at))
    {
        return false;
    }
    let before = &text[line_start..word.start];
    let open = before
        .char_indices()
        .any(|(at, c)| c == '`' && prose(line_start + at));
    !open && links::typing(before).is_none()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::markdown;

    /// As the system answers for a made-up list: the longest shortcut, alone in the text.
    fn list(asked: &str) -> Found {
        let mut found: Found = Vec::new();
        for (shortcut, with) in [
            ("omw!", "Nearly there!"),
            ("omw", "On my way!"),
            ("(c)", "©"),
            ("my sig", "Kind regards"),
            ("addr", "1 High St\nTown"),
            ("or", "a|b"),
        ] {
            for (at, _) in asked.match_indices(shortcut) {
                let end = at + shortcut.len();
                let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
                let alone = !word(asked[..at].chars().next_back())
                    && !word(asked[end..].chars().next())
                    && !found.iter().any(|(range, _)| range.contains(&at));
                if alone {
                    found.push((at..end, with.to_owned()));
                }
            }
        }
        found
    }

    /// Types `typed` at the `‸` in `text`, and gives back the text with the caret.
    fn types(text: &str, typed: &str) -> String {
        let caret = text.find('‸').unwrap();
        let was = text.replace('‸', "");
        let mut now = was.clone();
        now.insert_str(caret, typed);
        let mut caret = caret + typed.len();
        if let Some(word) = Word::finished(&was, &now, caret)
            && let Some(change) = word.replaced(&now, &markdown::scan(&now), list)
        {
            now.replace_range(change.range, &change.with);
            caret = change.select.end;
        }
        now.insert(caret, '‸');
        now
    }

    #[test]
    fn a_word_is_replaced_once_it_is_finished() {
        for (text, typed, now) in [
            ("omw‸", " ", "On my way! ‸"),
            ("Now omw‸", ",", "Now On my way!,‸"),
            ("(omw‸", ")", "(On my way!)‸"),
            ("**omw‸", "*", "**On my way!*‸"),
            ("omw‸", "\n", "On my way!\n‸"),
            ("- omw‸", "\n- ", "- On my way!\n- ‸"),
            ("1. omw‸", "\n2. ", "1. On my way!\n2. ‸"),
            ("- [ ] omw‸", "\n- [ ] ", "- [ ] On my way!\n- [ ] ‸"),
            ("omw‸ and on\nmore", " ", "On my way! ‸ and on\nmore"),
            ("(c)‸", " ", "© ‸"),
            ("Bye my sig‸", ".", "Bye Kind regards.‸"),
            ("é omw‸ é", " ", "é On my way! ‸ é"),
            ("addr‸", " ", "1 High St\nTown ‸"),
        ] {
            assert_eq!(types(text, typed), now, "{text:?}");
        }
    }

    #[test]
    fn what_goes_on_with_a_word_does_not_finish_it() {
        for (text, typed) in [
            ("omw‸", "'"),
            ("omw‸", "-"),
            ("omw‸", "/"),
            ("omw‸", "_"),
            ("omw‸", "s"),
            ("xomw‸", " "),
            ("omw ‸", " "),
            ("‸", " "),
            ("\n‸", "\n"),
            // The longer one may be what is being typed, and is itself finished by a space.
            ("omw‸", "!"),
            // What is pasted or put in by a command is not typed.
            ("omw‸", " x"),
            ("omw‸", "\nx"),
            ("omw‸", "  "),
        ] {
            assert_eq!(types(text, typed), text.replace('‸', &format!("{typed}‸")));
        }
        assert_eq!(types("omw!‸", " "), "Nearly there! ‸");
    }

    #[test]
    fn only_prose_is_replaced() {
        for text in [
            "`omw‸`",
            "Some `code and omw‸",
            "```\nomw‸\n```",
            "---\ntitle: omw‸\n---\n",
            "https://example.com/omw‸",
            "[[omw‸",
            "[[omw‸]]",
            "[words](omw‸)",
            "$x = omw‸+ 1$",
        ] {
            assert_eq!(types(text, " "), text.replace('‸', " ‸"), "{text:?}");
        }
        // Code that is closed is out of the way.
        assert_eq!(types("`code` omw‸", " "), "`code` On my way! ‸");
        assert_eq!(types("[[Note]] omw‸", " "), "[[Note]] On my way! ‸");
    }

    #[test]
    fn a_table_is_still_one() {
        let table = |cell: &str| format!("| a | b |\n| - | - |\n| {cell} | x |");
        assert_eq!(types(&table("addr‸"), " "), table("1 High St Town ‸"));
        assert_eq!(types(&table("or‸"), " "), table("a\\|b ‸"));
        // `tab` goes on from the word, with nothing typed.
        let text = table("omw");
        let caret = text.find("omw").unwrap() + 3;
        let word = Word::before(&text, caret).unwrap();
        let change = word.replaced(&text, &markdown::scan(&text), list).unwrap();
        assert_eq!(change.with, "On my way!");
        assert_eq!(change.select, caret + 7..caret + 7);
        assert_eq!(Word::before("omw", 1), None);
    }

    #[test]
    fn only_the_end_of_a_long_line_is_asked_about() {
        let long = format!("{} omw", "é word ".repeat(200));
        let text = format!("{long} ");
        let word = Word::finished(&long, &text, text.len()).unwrap();
        let mut length = 0;
        let change = word.replaced(&text, &markdown::scan(&text), |asked| {
            length = asked.len();
            assert!(asked.starts_with(' '), "{asked:?}");
            list(asked)
        });
        assert!((10..=CONTEXT + 2).contains(&length), "{length}");
        assert_eq!(change.unwrap().range, long.len() - 3..text.len());
        // One long word has no place to begin.
        let long = format!("{}omw", "x".repeat(400));
        assert_eq!(types(&format!("{long}‸"), " "), format!("{long} ‸"));
    }

    #[test]
    fn a_change_that_takes_something_away_is_not_typing() {
        assert_eq!(Word::finished("omw  ", "omw ", 4), None);
        assert_eq!(Word::finished("On my way! ", "omw ", 4), None);
        assert_eq!(Word::finished("omw", "omw ", 9), None);
        assert_eq!(Word::finished("omx", "omw ", 4), None);
    }
}

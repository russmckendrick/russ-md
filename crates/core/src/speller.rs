//! The spelling checker of macOS, `NSSpellChecker`: the one every Mac app uses, with the
//! user's own dictionary and languages (the plan, sections 3.11 and 5.1). What it finds is
//! kept in [`crate::spelling`]'s cache. The app and the terminal version both ask it here.

use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSSpellChecker, NSTextCheckingOptionKey, NSTextCheckingReplacementsKey};
use objc2_foundation::{
    NSArray, NSDictionary, NSInteger, NSOrthography, NSRange, NSString, NSTextCheckingResult,
    NSTextCheckingType,
};

use crate::inline::from_utf16;
use crate::replacement::Found;
use crate::spelling::{self, Checked};

/// The most guesses offered for a word.
const GUESSES: usize = 6;

/// Asks about `lines`, in the background. `answer` is called with what was found, from
/// whatever thread the system calls back on.
pub fn check(lines: Vec<String>, answer: impl Fn(Checked) + 'static) {
    let joined = NSString::from_str(&lines.join("\n"));
    let range = NSRange::new(0, joined.length());
    let handler = RcBlock::new(
        move |_sequence: NSInteger,
              results: NonNull<NSArray<NSTextCheckingResult>>,
              _orthography: NonNull<NSOrthography>,
              _words: NSInteger| {
            // SAFETY: AppKit passes a valid array that lives for the length of this call.
            #[allow(unsafe_code)]
            let results = unsafe { results.as_ref() };
            let found: Vec<(usize, usize)> = results
                .iter()
                .filter(|result| result.resultType() == NSTextCheckingType::Spelling)
                .map(|result| {
                    let range = result.range();
                    (range.location, range.length)
                })
                .collect();
            let shared = spelling::share_out(&lines, &found);
            answer(lines.iter().cloned().zip(shared).collect());
        },
    );
    // SAFETY: no options are passed, so there is no dictionary whose value types could be
    // wrong; the string and the block are valid, and AppKit copies the block.
    #[allow(unsafe_code)]
    unsafe {
        NSSpellChecker::sharedSpellChecker()
            .requestCheckingOfString_range_types_options_inSpellDocumentWithTag_completionHandler(
                &joined,
                range,
                NSTextCheckingType::Spelling.0,
                None,
                0,
                Some(&handler),
            );
    }
}

/// What `word` may have been meant to be, best first. For one word that was asked about: the
/// system answers this at once.
pub fn guesses(word: &str) -> Vec<String> {
    let string = NSString::from_str(word);
    let range = NSRange::new(0, string.length());
    NSSpellChecker::sharedSpellChecker()
        .guessesForWordRange_inString_language_inSpellDocumentWithTag(range, &string, None, 0)
        .map(|found| {
            found
                .iter()
                .take(GUESSES)
                .map(|guess| guess.to_string())
                .collect()
        })
        .unwrap_or_default()
}

/// What the user's text replacements, from System Settings → Keyboard, have for the words of
/// `text`. For a piece of a line: the system answers in well under a millisecond. The list
/// itself is never read, and what it says is kept nowhere but in the note.
pub fn replacements(text: &str) -> Found {
    replacements_from(None, text)
}

/// The same from a list that was made up, which is how this is tried without the user's own.
pub fn replacements_in(list: &[(String, String)], text: &str) -> Found {
    let string = |value: &String| NSString::from_str(value);
    let shortcuts: Vec<_> = list.iter().map(|(shortcut, _)| string(shortcut)).collect();
    let shortcuts: Vec<&NSString> = shortcuts.iter().map(|shortcut| &**shortcut).collect();
    let with: Vec<_> = list.iter().map(|(_, with)| string(with)).collect();
    replacements_from(
        Some(&NSDictionary::from_retained_objects(&shortcuts, &with)),
        text,
    )
}

fn replacements_from(list: Option<&NSDictionary<NSString, NSString>>, text: &str) -> Found {
    let string = NSString::from_str(text);
    let range = NSRange::new(0, string.length());
    // SAFETY: the key is a constant of AppKit's.
    #[allow(unsafe_code)]
    let key: &NSTextCheckingOptionKey = unsafe { NSTextCheckingReplacementsKey };
    let options = list.map(|list| {
        let list: Retained<AnyObject> = Retained::from(list);
        NSDictionary::from_retained_objects(&[key], &[list])
    });
    // SAFETY: the one option there can be is a dictionary of strings, as its key asks for. The
    // orthography and the count of words are not asked for, which a null pointer says.
    #[allow(unsafe_code)]
    let results = unsafe {
        NSSpellChecker::sharedSpellChecker()
            .checkString_range_types_options_inSpellDocumentWithTag_orthography_wordCount(
                &string,
                range,
                NSTextCheckingType::Replacement.0,
                options.as_deref(),
                0,
                None,
                std::ptr::null_mut(),
            )
    };
    let found = results.iter().filter_map(|result| {
        if result.resultType() != NSTextCheckingType::Replacement {
            return None;
        }
        let range = result.range();
        let start = from_utf16(text, range.location);
        let end = from_utf16(text, range.location + range.length);
        Some((start..end, result.replacementString()?.to_string()))
    });
    found.collect()
}

/// Teaches the checker a word, for every app.
pub fn learn(word: &str) {
    NSSpellChecker::sharedSpellChecker().learnWord(&NSString::from_str(word));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    /// It asks the system, with a list of its own and not the user's.
    #[test]
    fn the_system_replaces_what_a_list_has() {
        let list = [
            ("omw", "On my way!"),
            ("omw!", "Nearly there!"),
            ("addr", "1 High St\nTown"),
        ];
        let list = list.map(|(shortcut, with)| (shortcut.to_owned(), with.to_owned()));
        let found = |text: &str| replacements_in(&list, text);
        assert_eq!(found("é omw "), [(3..6, "On my way!".to_owned())]);
        assert_eq!(found("omw!"), [(0..4, "Nearly there!".to_owned())]);
        assert_eq!(found("addr\t"), [(0..4, "1 High St\nTown".to_owned())]);
        assert_eq!(found("xomw omws "), []);
        assert_eq!(found(""), []);
    }

    /// It asks the checker of this Mac, whose languages and dictionary are the user's own.
    #[test]
    #[ignore = "asks the system"]
    fn a_program_with_no_window_is_answered() {
        let (tell, told) = mpsc::channel();
        let lines = ["Teh budgett was approved.", "Nothing wrong here."];
        check(lines.map(str::to_owned).into(), move |checked| {
            let _ = tell.send(checked);
        });
        let checked = told.recv_timeout(Duration::from_secs(20));
        println!("{checked:?} {:?}", guesses("budgett"));
        assert!(checked.is_ok_and(|checked| checked.len() == 2));
    }
}

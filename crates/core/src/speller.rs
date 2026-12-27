//! The spelling checker of macOS, `NSSpellChecker`: the one every Mac app uses, with the
//! user's own dictionary and languages (the plan, sections 3.11 and 5.1). What it finds is
//! kept in [`crate::spelling`]'s cache. The app and the terminal version both ask it here.

use std::ptr::NonNull;

use block2::RcBlock;
use objc2_app_kit::NSSpellChecker;
use objc2_foundation::{
    NSArray, NSInteger, NSOrthography, NSRange, NSString, NSTextCheckingResult, NSTextCheckingType,
};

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

/// Teaches the checker a word, for every app.
pub fn learn(word: &str) {
    NSSpellChecker::sharedSpellChecker().learnWord(&NSString::from_str(word));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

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

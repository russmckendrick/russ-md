//! Spell checking with the macOS checker (the plan, sections 3.11 and 5.1).
//!
//! The checker is `NSSpellChecker`, the one every Mac app uses, with the user's own
//! dictionary and languages. It is never asked while a key press waits: a note's lines go
//! to it in one request that it answers in the background, and what it finds is kept in
//! `core`'s cache, so that typing in a line asks about that line only. The underlines
//! are drawn by the workspace from the cache.
//!
//! GPUI Kit's own spell-checking hook hands the checker the whole text on the main
//! thread. Here it is given a checker that only reads the cache, which is what lets its
//! context-menu actions (replace with a guess, Learn Spelling) work unchanged.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;

use block2::RcBlock;
use gpui_kit::{App, Global, SharedString, component::input::SpellChecker};
use objc2_app_kit::NSSpellChecker;
use objc2_foundation::{
    NSArray, NSInteger, NSOrthography, NSRange, NSString, NSTextCheckingResult, NSTextCheckingType,
};
use russmd_core::markdown::{self, Scan};
use russmd_core::spelling::{self, Cache};

/// The most guesses offered for a word.
const GUESSES: usize = 6;

/// What the checker found in some lines: each line's prose, and the byte ranges of the
/// misspelt words in it.
type Checked = Vec<(String, Vec<Range<usize>>)>;

/// What the app knows about spelling. Changing it tells the workspace to draw again.
pub struct Spelling {
    cache: Cache,
    /// Words ignored in a note, until the app quits (section 3.11).
    ignored: HashMap<PathBuf, HashSet<String>>,
    /// The note in the editor, for GPUI Kit's hook, which is not told.
    current: RefCell<Option<PathBuf>>,
    /// Lines the checker has been asked about and has not answered yet.
    asked: RefCell<HashSet<String>>,
    answers: async_channel::Sender<Checked>,
}

impl Global for Spelling {}

impl Spelling {
    /// Sets up spell checking for the app. Called once at launch.
    pub fn init(cx: &mut App) {
        let (answers, answered) = async_channel::unbounded::<Checked>();
        cx.set_global(Spelling {
            cache: Cache::default(),
            ignored: HashMap::new(),
            current: RefCell::new(None),
            asked: RefCell::new(HashSet::new()),
            answers,
        });
        // The checker answers on a thread of its own; this brings each answer back.
        cx.spawn(async move |cx| {
            while let Ok(checked) = answered.recv().await {
                cx.update(|cx| {
                    let spelling = cx.global_mut::<Spelling>();
                    for (line, found) in checked {
                        spelling.asked.borrow_mut().remove(&line);
                        spelling.cache.store(line, found);
                    }
                });
            }
        })
        .detach();
    }

    /// Says which note the editor holds, so that words ignored in it are left alone.
    pub fn set_current(note: Option<&Path>, cx: &App) {
        *cx.global::<Spelling>().current.borrow_mut() = note.map(Path::to_path_buf);
    }

    /// The note has a new path; what was ignored in it goes with it.
    pub fn renamed(from: &Path, to: &Path, cx: &mut App) {
        // Without going through `global_mut` unless there is something to move, so that a
        // rename does not make every view draw again.
        if cx.global::<Spelling>().ignored.contains_key(from) {
            let spelling = cx.global_mut::<Spelling>();
            if let Some(words) = spelling.ignored.remove(from) {
                spelling.ignored.insert(to.to_path_buf(), words);
            }
        }
    }

    /// The misspelt words of `text` that are known now, as byte ranges. Lines that have
    /// not been checked are sent to the system's checker; the answer arrives later and
    /// changes this global, which is the cue to call this again.
    pub fn check(note: &Path, text: &str, scan: &Scan, cx: &App) -> Vec<Range<usize>> {
        let spelling = cx.global::<Spelling>();
        let none = HashSet::new();
        let ignored = spelling.ignored.get(note).unwrap_or(&none);
        let lookup = spelling.cache.lookup(text, scan, ignored);
        let lines: Vec<String> = {
            let mut asked = spelling.asked.borrow_mut();
            lookup
                .unchecked
                .into_iter()
                .filter(|line| asked.insert(line.clone()))
                .collect()
        };
        if !lines.is_empty() {
            request(lines, spelling.answers.clone());
        }
        lookup.misspelt
    }

    /// Leaves `word` alone in `note` until the app quits.
    pub fn ignore(note: &Path, word: &str, cx: &mut App) {
        cx.global_mut::<Spelling>()
            .ignored
            .entry(note.to_path_buf())
            .or_default()
            .insert(word.to_owned());
    }

    /// The system has learned a word, so every line that held it is to be checked again.
    fn learned(cx: &mut App) {
        let spelling = cx.global_mut::<Spelling>();
        spelling.cache.clear();
        // An answer on its way was given before the word was learned; when it lands it is
        // stored, and then replaced, because its lines are asked about again here.
        spelling.asked.borrow_mut().clear();
    }
}

/// The checker given to GPUI Kit's editor. It answers from the cache.
pub struct SystemChecker;

impl SpellChecker for SystemChecker {
    fn misspelled_words(&self, text: &str, cx: &App) -> Vec<Range<usize>> {
        let current = cx.global::<Spelling>().current.borrow().clone();
        known(current.as_deref(), text, cx)
    }

    fn guesses(&self, word: &str, _: &App) -> Vec<SharedString> {
        guesses(word)
    }

    fn learn(&self, word: &str, cx: &mut App) {
        learn(word, cx);
    }
}

/// The checker given to the capture panel's text area: the same cache, the same guesses
/// and the same learned words as the editor (the plan, section 3.11). The panel draws
/// the underlines with GPUI Kit's own drawing, from what this says.
pub struct PanelChecker;

/// What the capture panel's text goes by where the editor's goes by its note: the words
/// ignored in the panel are kept under it. It is hidden, so it can never be a note.
pub const PANEL: &str = ".capture-panel";

impl SpellChecker for PanelChecker {
    fn misspelled_words(&self, text: &str, cx: &App) -> Vec<Range<usize>> {
        known(Some(Path::new(PANEL)), text, cx)
    }

    fn guesses(&self, word: &str, _: &App) -> Vec<SharedString> {
        guesses(word)
    }

    fn learn(&self, word: &str, cx: &mut App) {
        learn(word, cx);
    }
}

/// The misspelt words of `text` that are in the cache, without asking the system for the
/// lines that are not.
fn known(note: Option<&Path>, text: &str, cx: &App) -> Vec<Range<usize>> {
    let spelling = cx.global::<Spelling>();
    let none = HashSet::new();
    let ignored = note
        .and_then(|note| spelling.ignored.get(note))
        .unwrap_or(&none);
    spelling
        .cache
        .lookup(text, &markdown::scan(text), ignored)
        .misspelt
}

/// Teaches the system's checker a word, for every app.
fn learn(word: &str, cx: &mut App) {
    NSSpellChecker::sharedSpellChecker().learnWord(&NSString::from_str(word));
    // An input is in the middle of an update here; the cache is cleared after it.
    cx.defer(Spelling::learned);
}

/// What `word` may have been meant to be, best first. One word, asked for by a right
/// click: the system answers this at once.
pub fn guesses(word: &str) -> Vec<SharedString> {
    let string = NSString::from_str(word);
    let range = NSRange::new(0, string.length());
    NSSpellChecker::sharedSpellChecker()
        .guessesForWordRange_inString_language_inSpellDocumentWithTag(range, &string, None, 0)
        .map(|found| {
            found
                .iter()
                .take(GUESSES)
                .map(|guess| SharedString::from(guess.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

/// Asks the system's checker about `lines`, in the background. The answer is sent to
/// `answers` from whatever thread the system calls back on.
fn request(lines: Vec<String>, answers: async_channel::Sender<Checked>) {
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
            let checked: Checked = lines.iter().cloned().zip(shared).collect();
            let _ = answers.try_send(checked);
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

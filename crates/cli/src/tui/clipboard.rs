//! Text with its formatting, on the clipboard of the Mac this runs on (the plan, section
//! 3.39).
//!
//! A terminal passes on the words of a paste and nothing else, so macOS is asked itself. That
//! only works where the clipboard is the one that was copied to: over SSH it is another
//! Mac's, and neither command is offered.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Sender;

use russmd_core::pasted::Picture;

use super::Told;
use crate::notes::Notes;

/// Whether the clipboard of this Mac is the one that is copied to.
pub fn is_here() -> bool {
    let is_far = ["SSH_CONNECTION", "SSH_CLIENT", "SSH_TTY"]
        .iter()
        .any(|name| std::env::var_os(name).is_some());
    cfg!(target_os = "macos") && !is_far
}

/// Puts words on the clipboard, and their formatting beside them.
pub fn copy(words: &str, html: &str) -> bool {
    #[cfg(target_os = "macos")]
    return russmd_core::clipboard::copy(words, html);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (words, html);
        false
    }
}

/// Reads what was copied for the text at `rel`, and says what it is in markdown. What came
/// with it is saved, if that text `is_note`.
pub fn read(notes: &Arc<Notes>, tell: &Sender<Told>, rel: PathBuf, is_note: bool) {
    #[cfg(target_os = "macos")]
    let (html, words) = (
        russmd_core::clipboard::formatted(),
        russmd_core::clipboard::words(),
    );
    #[cfg(not(target_os = "macos"))]
    let (html, words): (Option<String>, Option<String>) = (None, None);
    let (notes, tell) = (notes.clone(), tell.clone());
    // A long page takes a moment to read.
    std::thread::spawn(move || {
        let pasted = html.and_then(|html| notes.read_pasted(&html, is_note.then_some(&*rel)));
        let _ = tell.send(Told::Formatted {
            rel,
            pasted: pasted.map(Box::new),
            words,
        });
    });
}

/// Fetches the pictures of a paste, on a thread of its own: nothing that is written in the
/// notes waits for a website.
pub fn fetch(
    notes: &Arc<Notes>,
    tell: &Sender<Told>,
    rel: PathBuf,
    near: usize,
    pictures: Vec<Picture>,
) {
    let (notes, tell) = (notes.clone(), tell.clone());
    std::thread::spawn(move || {
        let (saved, lost) = notes.save_pictures(&rel, &pictures);
        let _ = tell.send(Told::Pictures {
            rel,
            near,
            saved,
            lost,
        });
    });
}

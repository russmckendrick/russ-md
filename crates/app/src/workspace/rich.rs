//! Text with its formatting, in and out of a note (the plan, section 3.39).
//!
//! Paste with Formatting puts what was copied from a web page or a word processor in the
//! note as markdown, in one step for undo. Its pictures are fetched after that and saved in
//! `assets/`, and their addresses in the note are changed when they have arrived. What is
//! copied in Inline and Read has its formatting beside the words, for Mail, Word and Pages.
//!
//! What the text becomes is worked out in `russmd_core::pasted` and `russmd_core::copied`.

use std::path::{Path, PathBuf};

use gpui_kit::{
    App, AppContext, ClipboardEntry, ClipboardItem, Context, Entity, Focusable, Window,
    base::{TextSelection, text::TextViewState},
    component::input::Paste,
};
use russmd_core::formatting::{self, Change};
use russmd_core::pasted::{self, Keep, Pasted, Picture, Saved};
use russmd_core::theme::Status;
use russmd_core::{clipboard, copied, images, lang, markdown};

use super::{Mode, SheetState, Workspace};
use crate::actions::PasteWithFormatting;
use crate::session::Session;

/// How much HTML is made into markdown at once, in bytes. More is done off the main thread.
const AT_ONCE: usize = 128 * 1024;

// ----- The clipboard --------------------------------------------------------------------------

/// What was copied, as HTML, if it has its formatting with it.
pub(crate) fn formatted() -> Option<String> {
    // A driver run names a file in place of the clipboard, which is the user's.
    #[cfg(feature = "driver")]
    {
        if let Some(path) = std::env::var_os("RUSSMD_DRIVER_PASTE").map(PathBuf::from) {
            let is_html = path.extension().is_some_and(|kind| kind == "html");
            return is_html
                .then(|| std::fs::read_to_string(path).ok())
                .flatten();
        }
        if std::env::var_os("RUSSMD_DRIVER_KEEP_CLIPBOARD").is_some() {
            return None;
        }
    }
    clipboard::formatted()
}

/// Pastes as `⌘V` does, into whatever has the keyboard.
pub(crate) fn paste_words(window: &mut Window, cx: &mut App) {
    #[cfg(feature = "driver")]
    if std::env::var_os("RUSSMD_DRIVER_KEEP_CLIPBOARD").is_some() {
        window.dispatch_action(Box::new(crate::actions::PasteDriverImage), cx);
        return;
    }
    window.dispatch_action(Box::new(Paste), cx);
}

/// Puts what was copied on the clipboard: its words, and its formatting if it has any. A
/// driver run can ask for the user's to be left alone, and is told what it was.
pub(super) fn keep(words: String, html: Option<String>, cx: &mut App) {
    #[cfg(feature = "driver")]
    if std::env::var_os("RUSSMD_DRIVER_KEEP_CLIPBOARD").is_some() {
        eprintln!("russmd: copied: {}", words.replace('\n', "\\n"));
        if let Some(html) = html {
            eprintln!("russmd: copied as: {}", html.replace('\n', "\\n"));
        }
        return;
    }
    if !html.is_some_and(|html| clipboard::copy(&words, &html)) {
        cx.write_to_clipboard(ClipboardItem::new_string(words));
    }
}

/// Copies what is selected in a read view with its formatting, or the words alone where its
/// `text` is not to be had. `false` where nothing is selected.
pub(super) fn copy_read(
    view: &Entity<TextViewState>,
    text: Option<&str>,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let words = TextSelection::selected_text(window, cx).trim().to_owned();
    if words.is_empty() {
        return false;
    }
    let selected = view.read(cx).selected_source_range();
    let html = selected
        .zip(text)
        .and_then(|(range, text)| copied::html_of_read(text, &range));
    keep(words, html, cx);
    true
}

/// Whether the clipboard has a picture itself, or files.
fn has_picture(cx: &App) -> bool {
    if cfg!(feature = "driver") {
        return false;
    }
    cx.read_from_clipboard().is_some_and(|item| {
        item.entries()
            .iter()
            .any(|entry| !matches!(entry, ClipboardEntry::String(_)))
    })
}

// ----- Pictures -------------------------------------------------------------------------------

/// Makes markdown of `html`, and saves the pictures that came with it.
pub(crate) fn read(html: &str, keep: Option<&Keep>) -> Option<Pasted> {
    pasted::read(html, keep, |error| eprintln!("russmd: {error}"))
}

/// Fetches the pictures and saves them. Gives those that are saved, and how many are not.
/// Blocks, so it is called off the main thread.
pub(crate) fn fetch(pictures: &[Picture], keep: &Keep) -> (Saved, usize) {
    let (saved, failed) = pasted::save_all(pictures, keep);
    for error in &failed {
        eprintln!("russmd: {error}");
    }
    (saved, failed.len())
}

/// One change that does what `first` and then `second` do to `text`.
fn after(
    text: &str,
    first: Change,
    second: impl FnOnce(&str, std::ops::Range<usize>) -> Option<Change>,
) -> Option<Change> {
    let mut whole = text.to_owned();
    whole.replace_range(first.range.clone(), &first.with);
    let second = second(&whole, first.select)?;
    whole.replace_range(second.range, &second.with);
    // What is the same at either end is not changed.
    let same = |(one, other): &(char, char)| one == other;
    let start = |a: &str, b: &str| -> usize {
        let pairs = a.chars().zip(b.chars()).take_while(same);
        pairs.map(|(c, _)| c.len_utf8()).sum()
    };
    let before = start(text, &whole);
    let (old, new) = (&text[before..], &whole[before..]);
    let pairs = old.chars().rev().zip(new.chars().rev()).take_while(same);
    let behind: usize = pairs.map(|(c, _)| c.len_utf8()).sum();
    Some(Change {
        range: before..text.len() - behind,
        with: new[..new.len() - behind].to_owned(),
        select: second.select,
    })
}

// ----- The note -------------------------------------------------------------------------------

impl Workspace {
    /// Paste with Formatting. Where only words can go, and when what was copied has no
    /// formatting, it is what `⌘V` does.
    pub(super) fn paste_with_formatting(
        &mut self,
        _: &PasteWithFormatting,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_note = self.mode == Mode::Edit
            && matches!(self.sheet, SheetState::Note)
            && self.editor.read(cx).focus_handle(cx).is_focused(window);
        let html = is_note.then(formatted).flatten();
        let (Some(html), Some(doc)) = (html, self.doc.as_ref()) else {
            return paste_words(window, cx);
        };
        let key = doc.place.key().to_path_buf();
        let keep = self.keep_for(doc.place.note(), cx);
        if html.len() <= AT_ONCE && !html.contains("data:image/") {
            let pasted = read(&html, None);
            return self.put_formatted(pasted, window, cx);
        }
        self.run(
            window,
            cx,
            false,
            move || Ok(read(&html, keep.as_ref())),
            move |this, pasted, window, cx| {
                let is_open = this.doc.as_ref().is_some_and(|doc| doc.place.key() == key);
                if is_open {
                    this.put_formatted(pasted, window, cx);
                }
            },
        );
    }

    fn keep_for(&self, note: Option<&Path>, cx: &App) -> Option<Keep> {
        let clock = &Session::global(cx).clock;
        note.map(|note| Keep {
            root: self.root.clone(),
            note: note.to_path_buf(),
            today: clock.today(),
            stamp: clock.stamp(),
        })
    }

    fn put_formatted(
        &mut self,
        pasted: Option<Pasted>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A picture copied by itself is on the clipboard, and need not be fetched.
        let Some(mut pasted) =
            pasted.filter(|pasted| !(pasted.is_one_picture() && has_picture(cx)))
        else {
            return paste_words(window, cx);
        };
        let keep = self
            .doc
            .as_ref()
            .and_then(|doc| self.keep_for(doc.place.note(), cx));
        if pasted.holds_pictures() {
            // One by itself, which was left to see whether it is on the clipboard.
            pasted.keep_held(|picture| {
                let keep = keep.as_ref()?;
                let added = picture.save(&keep.root, keep.today, &keep.stamp).ok()?;
                Some(images::address(&keep.note, &added.rel))
            });
        }
        let near = self.editor.read(cx).selected_range().start;
        let hides_marks = self.inline.update(cx, |inline, cx| {
            inline.settle();
            inline.hides_marks(cx)
        });
        let is_done = self.format(window, cx, |text, selection, literal| {
            // Marks that are out of sight go with what is selected, or stay with the rest.
            let first = hides_marks
                .then(|| formatting::replace(text, selection.clone(), "", literal))
                .flatten();
            match first {
                None => pasted::change(text, selection, &pasted, literal),
                Some(first) => after(text, first, |text, selection| {
                    let literal = markdown::scan(text).literal_lines();
                    pasted::change(text, selection, &pasted, &literal)
                }),
            }
        });
        if !is_done {
            return paste_words(window, cx);
        }
        // In a file outside the notes folder they stay on the web.
        let (Some(keep), false) = (keep, pasted.pictures.is_empty()) else {
            return;
        };
        let note = keep.note.clone();
        let pictures = pasted.pictures;
        self.run(
            window,
            cx,
            false,
            move || Ok(fetch(&pictures, &keep)),
            move |this, (saved, lost), window, cx| {
                this.put_pictures(note, near, saved, lost, window, cx);
            },
        );
    }

    /// The pictures of a paste have arrived: puts their new addresses in the note, or in
    /// its file if it has been closed since.
    fn put_pictures(
        &mut self,
        note: PathBuf,
        near: usize,
        saved: Saved,
        lost: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if lost > 0 {
            self.call_out(
                Status::Info,
                lang::editing::pictures_were_not_saved(lost),
                lang::editing::the_website_did_not_send_them(lost),
                None,
                cx,
            );
        }
        if saved.is_empty() {
            return;
        }
        // The note can have another name by now: its first heading may have been pasted.
        let open = self
            .doc
            .as_ref()
            .filter(|_| matches!(self.sheet, SheetState::Note))
            .and_then(|doc| doc.place.note());
        let swap = open.and_then(|open| {
            let text = self.editor.read(cx).value();
            pasted::swap(&text, open, near, &saved)
        });
        if let Some(swap) = swap {
            let (range, with) = (swap.range.clone(), swap.with.clone());
            self.change_apart(range, &with, |offset| swap.moved(offset), window, cx);
        } else if open != Some(note.as_path()) {
            let root = self.root.clone();
            cx.background_spawn(async move {
                if let Err(error) = pasted::swap_in_file(&root, &note, near, &saved) {
                    eprintln!("russmd: {error}");
                }
            })
            .detach();
        }
    }
}

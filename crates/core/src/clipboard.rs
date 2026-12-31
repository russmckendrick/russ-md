//! What macOS's clipboard has besides words: the formatting of what was copied, as HTML
//! (the plan, section 3.39).
//!
//! GPUI's clipboard has text, pictures and files, and a terminal hands on only the words of
//! a paste, so both versions of the app ask the pasteboard itself. Reading it is quick; what
//! is read is made into markdown by [`crate::pasted`].

#![allow(unsafe_code)]

use objc2::AnyThread;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSAttributedStringAppKitDocumentFormats, NSAttributedStringDocumentFormats,
    NSDocumentTypeDocumentAttribute, NSHTMLTextDocumentType, NSPasteboard, NSPasteboardTypeHTML,
    NSPasteboardTypeRTF, NSPasteboardTypeRTFD, NSPasteboardTypeString,
};
use objc2_foundation::{NSAttributedString, NSData, NSDictionary, NSRange, NSString};

/// The most that is read, in bytes.
const LONGEST: usize = 24 * 1024 * 1024;

/// What was copied, as HTML, if it was copied with its formatting. Where an app gave rich
/// text and no HTML, as TextEdit and Pages do, macOS turns the one into the other.
pub fn formatted() -> Option<String> {
    autoreleasepool(|_| formatted_on(&pasteboard()))
}

/// The words of what was copied, without their formatting.
pub fn words() -> Option<String> {
    autoreleasepool(|_| words_on(&pasteboard()))
}

/// Puts `words` on the clipboard, and beside them `html`, which is the same with its
/// formatting. What pastes it takes the one it knows. Returns whether it was done.
pub fn copy(words: &str, html: &str) -> bool {
    autoreleasepool(|_| copy_to(&pasteboard(), words, html))
}

/// The clipboard. A debug build can be given another by its name, so that it can be tried
/// without touching what the user has copied.
fn pasteboard() -> Retained<NSPasteboard> {
    #[cfg(debug_assertions)]
    if let Ok(name) = std::env::var("RUSSMD_PASTEBOARD") {
        return NSPasteboard::pasteboardWithName(&NSString::from_str(&name));
    }
    NSPasteboard::generalPasteboard()
}

fn formatted_on(pasteboard: &NSPasteboard) -> Option<String> {
    // SAFETY: these are constants of AppKit's.
    let (html, rtf, rtfd) = unsafe {
        (
            NSPasteboardTypeHTML,
            NSPasteboardTypeRTF,
            NSPasteboardTypeRTFD,
        )
    };
    let bytes = |kind| {
        let data = pasteboard.dataForType(kind)?;
        (1..=LONGEST).contains(&data.length()).then_some(data)
    };
    if let Some(data) = bytes(html) {
        return match String::from_utf8(data.to_vec()) {
            Ok(html) => Some(html),
            Err(other) => crate::page::decode(other.as_bytes()),
        };
    }
    let new = NSAttributedString::alloc;
    // SAFETY: nothing is asked for in the dictionary, so its types are no matter.
    let text = match (bytes(rtf), bytes(rtfd)) {
        (Some(data), _) => unsafe {
            NSAttributedString::initWithRTF_documentAttributes(new(), &data, None)
        },
        (None, Some(data)) => unsafe {
            NSAttributedString::initWithRTFD_documentAttributes(new(), &data, None)
        },
        (None, None) => None,
    }?;
    as_html(&text)
}

fn as_html(text: &NSAttributedString) -> Option<String> {
    let whole = NSRange::new(0, text.length());
    // SAFETY: the constants are AppKit's, and the kind of document is a string, as that
    // attribute wants. The range is all of the text.
    let data = unsafe {
        let kind: &AnyObject = NSHTMLTextDocumentType;
        let wanted: Retained<NSDictionary<NSString, AnyObject>> =
            NSDictionary::from_slices(&[NSDocumentTypeDocumentAttribute], &[kind]);
        text.dataFromRange_documentAttributes_error(whole, &wanted)
    }
    .ok()?;
    String::from_utf8(data.to_vec()).ok()
}

fn words_on(pasteboard: &NSPasteboard) -> Option<String> {
    // SAFETY: a constant of AppKit's.
    let words = pasteboard.stringForType(unsafe { NSPasteboardTypeString })?;
    Some(words.to_string()).filter(|words| !words.is_empty() && words.len() <= LONGEST)
}

fn copy_to(pasteboard: &NSPasteboard, words: &str, html: &str) -> bool {
    // SAFETY: these are constants of AppKit's.
    let (plain, formatted) = unsafe { (NSPasteboardTypeString, NSPasteboardTypeHTML) };
    // An app that is not told otherwise reads it as another alphabet.
    let html = format!("<meta charset=\"utf-8\">{html}");
    pasteboard.clearContents();
    let is_done = pasteboard.setString_forType(&NSString::from_str(words), plain);
    pasteboard.setData_forType(Some(&NSData::with_bytes(html.as_bytes())), formatted);
    is_done
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    // Each has a pasteboard of its own: the one the user copies to is left alone.

    #[test]
    fn what_is_copied_comes_back() {
        let pasteboard = NSPasteboard::pasteboardWithUniqueName();
        assert_eq!(formatted_on(&pasteboard), None);
        assert!(copy_to(&pasteboard, "**é**", "<p><b>é</b></p>"));
        assert_eq!(words_on(&pasteboard).as_deref(), Some("**é**"));
        let html = formatted_on(&pasteboard).unwrap();
        assert_eq!(crate::pasted::markdown(&html).unwrap().text, "**é**");
    }

    #[test]
    fn rich_text_is_read_as_html() {
        let pasteboard = NSPasteboard::pasteboardWithUniqueName();
        let rtf = br"{\rtf1\ansi{\fonttbl\f0\fswiss Helvetica;\f1\fmodern Menlo;}\f0\fs24 Some \b bold\b0  and \i italic\i0 .\par\f1 let a = 1;\par   let b = 2;}";
        pasteboard.clearContents();
        pasteboard.setData_forType(Some(&NSData::with_bytes(rtf)), unsafe {
            NSPasteboardTypeRTF
        });
        let html = formatted_on(&pasteboard).unwrap();
        assert_eq!(
            crate::pasted::markdown(&html).unwrap().text,
            "Some **bold** and *italic*.\n\n```\nlet a = 1;\n  let b = 2;\n```",
            "{html}"
        );
    }
}

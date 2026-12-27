//! The paper of an exported PDF: the theme's sheet colour, over the whole page.
//!
//! The app makes a PDF by having the system's web view print the exported page. WebKit
//! paints nothing in a printed page's margins, nor below the end of the note on the
//! last page, so what it prints is a tinted block on white paper. This module makes the
//! finished file from that one: each page is the paper colour from edge to edge, with
//! the printed page drawn over it.
//!
//! Drawing a page into a new file carries its text and drawings over as they are, but
//! not its links, which a PDF keeps beside the page. They are read from the printed
//! file and written again: links to the web, and links to a place in the document (a
//! footnote and its reference, a link to a heading).
//!
//! This is CoreGraphics, called directly: it is part of macOS, it needs no crate, and it
//! does not need the main thread. It is called off it.

use std::path::Path;

use crate::colour::Rgb;
use crate::{Error, Result, lang};

/// A link on a page, as [`inspect`] reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Link {
    /// To an address.
    Web(String),
    /// To another place in the document: the page it is on, counted from 0.
    Page(usize),
}

/// What a PDF holds, for checking one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    /// The links of each page, in the order the file lists them.
    pub pages: Vec<Vec<Link>>,
}

fn failed(action: &'static str, path: &Path, detail: String) -> Error {
    Error::io(action, path, std::io::Error::other(detail))
}

/// Writes `to` as the PDF at `printed` with every page painted `paper` first, and says
/// how many pages it has. `title` is the document's title, as a PDF reader shows it.
/// When there is more than one page, each has the title and its number at its foot, in
/// `ink`.
///
/// `to` is written a page at a time, so it should be a file nobody is looking at yet;
/// the caller moves it into place when it is whole.
pub fn paint(printed: &Path, to: &Path, paper: Rgb, ink: Rgb, title: &str) -> Result<usize> {
    system::paint(printed, to, paper, ink, title)
        .map_err(|detail| failed(lang::exporting::make_the_pdf(), to, detail))
}

/// How many pages the PDF at `path` has, and the links on each.
pub fn inspect(path: &Path) -> Result<Summary> {
    system::inspect(path).map_err(|detail| failed(lang::exporting::read_the_pdf(), path, detail))
}

#[cfg(not(target_os = "macos"))]
mod system {
    use super::*;

    pub(super) fn paint(
        _: &Path,
        _: &Path,
        _: Rgb,
        _: Rgb,
        _: &str,
    ) -> std::result::Result<usize, String> {
        Err(lang::exporting::pdfs_are_only_made_on_macos().to_owned())
    }

    pub(super) fn inspect(_: &Path) -> std::result::Result<Summary, String> {
        Err(lang::exporting::pdfs_are_only_read_on_macos().to_owned())
    }
}

/// Everything that talks to CoreGraphics. The references it is handed are either owned
/// here and released by [`Owned`], or belong to the document they came from and are
/// used only while that document is alive.
#[cfg(target_os = "macos")]
#[allow(unsafe_code, non_snake_case, non_upper_case_globals)]
mod system {
    use std::ffi::{CStr, c_char, c_void};
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;
    use std::ptr;

    use super::{Link, Summary};
    use crate::colour::Rgb;
    use crate::lang;

    type Ref = *const c_void;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Point {
        x: f64,
        y: f64,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Size {
        width: f64,
        height: f64,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Rect {
        origin: Point,
        size: Size,
    }

    /// A set of callbacks CoreFoundation exports; only its address is used.
    #[repr(C)]
    struct Callbacks {
        _opaque: [u8; 0],
    }

    const UTF8: u32 = 0x0800_0100;
    const MEDIA_BOX: i32 = 0;

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        static kCFTypeDictionaryKeyCallBacks: Callbacks;
        static kCFTypeDictionaryValueCallBacks: Callbacks;
        fn CFRelease(object: Ref);
        fn CFURLCreateFromFileSystemRepresentation(
            allocator: Ref,
            buffer: *const u8,
            length: isize,
            is_directory: u8,
        ) -> Ref;
        fn CFURLCreateWithBytes(
            allocator: Ref,
            bytes: *const u8,
            length: isize,
            encoding: u32,
            base: Ref,
        ) -> Ref;
        fn CFStringCreateWithBytes(
            allocator: Ref,
            bytes: *const u8,
            length: isize,
            encoding: u32,
            is_external: u8,
        ) -> Ref;
        fn CFDictionaryCreate(
            allocator: Ref,
            keys: *const Ref,
            values: *const Ref,
            count: isize,
            key_callbacks: *const Callbacks,
            value_callbacks: *const Callbacks,
        ) -> Ref;
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        static kCGPDFContextTitle: Ref;
        static kCGPDFContextCreator: Ref;
        fn CGPDFDocumentCreateWithURL(url: Ref) -> Ref;
        fn CGPDFDocumentGetNumberOfPages(document: Ref) -> usize;
        fn CGPDFDocumentGetPage(document: Ref, number: usize) -> Ref;
        fn CGPDFPageGetBoxRect(page: Ref, which: i32) -> Rect;
        fn CGPDFPageGetDictionary(page: Ref) -> Ref;
        fn CGPDFDictionaryGetArray(dictionary: Ref, key: *const c_char, value: *mut Ref) -> bool;
        fn CGPDFDictionaryGetDictionary(
            dictionary: Ref,
            key: *const c_char,
            value: *mut Ref,
        ) -> bool;
        fn CGPDFDictionaryGetName(
            dictionary: Ref,
            key: *const c_char,
            value: *mut *const c_char,
        ) -> bool;
        fn CGPDFDictionaryGetString(dictionary: Ref, key: *const c_char, value: *mut Ref) -> bool;
        fn CGPDFArrayGetCount(array: Ref) -> usize;
        fn CGPDFArrayGetDictionary(array: Ref, index: usize, value: *mut Ref) -> bool;
        fn CGPDFArrayGetNumber(array: Ref, index: usize, value: *mut f64) -> bool;
        fn CGPDFArrayGetName(array: Ref, index: usize, value: *mut *const c_char) -> bool;
        fn CGPDFStringGetLength(string: Ref) -> usize;
        fn CGPDFStringGetBytePtr(string: Ref) -> *const u8;
        fn CGPDFContextCreateWithURL(url: Ref, media_box: *const Rect, information: Ref) -> Ref;
        fn CGPDFContextClose(context: Ref);
        fn CGPDFContextSetURLForRect(context: Ref, url: Ref, rect: Rect);
        fn CGPDFContextAddDestinationAtPoint(context: Ref, name: Ref, point: Point);
        fn CGPDFContextSetDestinationForRect(context: Ref, name: Ref, rect: Rect);
        fn CGContextBeginPage(context: Ref, media_box: *const Rect);
        fn CGContextEndPage(context: Ref);
        #[cfg(test)]
        fn CGContextSetRGBFillColor(context: Ref, red: f64, green: f64, blue: f64, alpha: f64);
        fn CGColorCreateSRGB(red: f64, green: f64, blue: f64, alpha: f64) -> Ref;
        fn CGContextSetFillColorWithColor(context: Ref, colour: Ref);
        fn CGContextFillRect(context: Ref, rect: Rect);
        fn CGContextDrawPDFPage(context: Ref, page: Ref);
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFAttributedStringCreate(allocator: Ref, text: Ref, attributes: Ref) -> Ref;
    }

    #[link(name = "CoreText", kind = "framework")]
    unsafe extern "C" {
        static kCTFontAttributeName: Ref;
        static kCTForegroundColorAttributeName: Ref;
        fn CTFontCreateUIFontForLanguage(which: u32, size: f64, language: Ref) -> Ref;
        fn CTLineCreateWithAttributedString(text: Ref) -> Ref;
        fn CTLineCreateTruncatedLine(line: Ref, width: f64, cut: u32, mark: Ref) -> Ref;
        fn CTLineGetTypographicBounds(
            line: Ref,
            ascent: *mut f64,
            descent: *mut f64,
            leading: *mut f64,
        ) -> f64;
        fn CTLineDraw(line: Ref, context: Ref);
        fn CGContextSetTextPosition(context: Ref, x: f64, y: f64);
    }

    /// Something made here, released when it goes.
    struct Owned(Ref);

    impl Owned {
        fn new(made: Ref, what: &str) -> Result<Self, String> {
            if made.is_null() {
                Err(lang::exporting::could_not_be_made(what))
            } else {
                Ok(Owned(made))
            }
        }
    }

    impl Drop for Owned {
        fn drop(&mut self) {
            // SAFETY: the reference is not null, was made by a Create function, and is
            // released exactly once, here.
            unsafe { CFRelease(self.0) }
        }
    }

    fn file_url(path: &Path) -> Result<Owned, String> {
        let bytes = path.as_os_str().as_bytes();
        let length = isize::try_from(bytes.len())
            .map_err(|_| lang::exporting::the_path_is_too_long().to_owned())?;
        // SAFETY: the buffer is `length` bytes long and is only read during the call.
        let url = unsafe {
            CFURLCreateFromFileSystemRepresentation(ptr::null(), bytes.as_ptr(), length, 0)
        };
        Owned::new(url, lang::exporting::the_files_address())
    }

    fn string(text: &str) -> Result<Owned, String> {
        let length = isize::try_from(text.len())
            .map_err(|_| lang::exporting::the_text_is_too_long().to_owned())?;
        // SAFETY: the buffer is `length` bytes of UTF-8 and is only read during the call.
        let made = unsafe { CFStringCreateWithBytes(ptr::null(), text.as_ptr(), length, UTF8, 0) };
        Owned::new(made, lang::exporting::a_string())
    }

    fn colour(colour: Rgb) -> Result<Owned, String> {
        // SAFETY: four numbers in; the colour is released when it goes.
        let made = unsafe {
            CGColorCreateSRGB(
                f64::from(colour.r) / 255.,
                f64::from(colour.g) / 255.,
                f64::from(colour.b) / 255.,
                1.,
            )
        };
        Owned::new(made, lang::exporting::a_colour())
    }

    /// The text at the foot of a page: its size, how far it is from the sides, which is
    /// the margin the page is printed with, and how far up its baseline is.
    const FOOT_SIZE: f64 = 8.5;
    const FOOT_SIDE: f64 = 48.;
    const FOOT_UP: f64 = 25.;
    /// `kCTFontUIFontSystem` and `kCTLineTruncationEnd`.
    const SYSTEM_FONT: u32 = 2;
    const CUT_AT_END: u32 = 1;

    /// One line of text in a font and a colour.
    fn line(text: &str, font: &Owned, ink: &Owned) -> Result<Owned, String> {
        let text = string(text)?;
        // SAFETY: two keys and two values that live through the call, with the callbacks
        // CoreFoundation provides for its own types; the string made from them holds on
        // to what it needs, as the line does to the string.
        unsafe {
            let keys = [kCTFontAttributeName, kCTForegroundColorAttributeName];
            let values = [font.0, ink.0];
            let look = Owned::new(
                CFDictionaryCreate(
                    ptr::null(),
                    keys.as_ptr(),
                    values.as_ptr(),
                    2,
                    &raw const kCFTypeDictionaryKeyCallBacks,
                    &raw const kCFTypeDictionaryValueCallBacks,
                ),
                lang::exporting::the_look_of_a_line(),
            )?;
            let text = Owned::new(
                CFAttributedStringCreate(ptr::null(), text.0, look.0),
                lang::exporting::a_lines_text(),
            )?;
            Owned::new(
                CTLineCreateWithAttributedString(text.0),
                lang::exporting::a_line(),
            )
        }
    }

    /// Where a link leads, as the printed file has it.
    enum Target {
        Web(Vec<u8>),
        /// A page, counted from 0, and the point on it.
        Place(usize, Point),
    }

    struct Found {
        rect: Rect,
        target: Target,
    }

    /// An open PDF, and what is needed to read its pages' links.
    struct Document {
        document: Owned,
        /// Each page's dictionary and media box. A link to a place names its page by
        /// that dictionary.
        pages: Vec<(Ref, Rect)>,
    }

    impl Document {
        fn open(path: &Path) -> Result<Self, String> {
            let url = file_url(path)?;
            // SAFETY: `url` is a file address that lives through the call.
            let document = Owned::new(
                unsafe { CGPDFDocumentCreateWithURL(url.0) },
                lang::exporting::the_pdf(),
            )
            .map_err(|_| lang::exporting::it_is_not_a_pdf_that().to_owned())?;
            // SAFETY: `document` is an open document. Pages are numbered from 1, and a
            // page and its dictionary belong to the document, which outlives their use.
            let pages = unsafe {
                (1..=CGPDFDocumentGetNumberOfPages(document.0))
                    .map(|number| CGPDFDocumentGetPage(document.0, number))
                    .filter(|page| !page.is_null())
                    .map(|page| {
                        (
                            CGPDFPageGetDictionary(page),
                            CGPDFPageGetBoxRect(page, MEDIA_BOX),
                        )
                    })
                    .collect::<Vec<_>>()
            };
            if pages.is_empty() {
                return Err(lang::exporting::it_has_no_pages().to_owned());
            }
            Ok(Document { document, pages })
        }

        /// The page numbered from 0, to draw.
        fn page(&self, index: usize) -> Ref {
            // SAFETY: the document is open, and `index` is one of its pages.
            unsafe { CGPDFDocumentGetPage(self.document.0, index + 1) }
        }

        /// The links of the page numbered from 0.
        fn links(&self, index: usize) -> Vec<Found> {
            let mut found = Vec::new();
            let Some(&(dictionary, _)) = self.pages.get(index) else {
                return found;
            };
            // SAFETY: every reference read here belongs to the open document. Each
            // getter writes its out-value only when it returns true, the keys are C
            // strings, and names and strings are read before the document is closed.
            unsafe {
                let mut annotations: Ref = ptr::null();
                if !CGPDFDictionaryGetArray(dictionary, c"Annots".as_ptr(), &mut annotations) {
                    return found;
                }
                for at in 0..CGPDFArrayGetCount(annotations) {
                    let mut annotation: Ref = ptr::null();
                    if !CGPDFArrayGetDictionary(annotations, at, &mut annotation) {
                        continue;
                    }
                    if name_in(annotation, c"Subtype") != Some(c"Link") {
                        continue;
                    }
                    let mut corners: Ref = ptr::null();
                    if !CGPDFDictionaryGetArray(annotation, c"Rect".as_ptr(), &mut corners) {
                        continue;
                    }
                    let (Some(x0), Some(y0), Some(x1), Some(y1)) = (
                        number_at(corners, 0),
                        number_at(corners, 1),
                        number_at(corners, 2),
                        number_at(corners, 3),
                    ) else {
                        continue;
                    };
                    let rect = Rect {
                        origin: Point {
                            x: x0.min(x1),
                            y: y0.min(y1),
                        },
                        size: Size {
                            width: (x1 - x0).abs(),
                            height: (y1 - y0).abs(),
                        },
                    };
                    if let Some(target) = self.target(annotation) {
                        found.push(Found { rect, target });
                    }
                }
            }
            found
        }

        /// Where a link annotation leads: its action, or its destination.
        ///
        /// # Safety
        /// `annotation` is a dictionary of this document.
        unsafe fn target(&self, annotation: Ref) -> Option<Target> {
            // SAFETY: as for `links`.
            unsafe {
                let mut place: Ref = ptr::null();
                let mut action: Ref = ptr::null();
                if CGPDFDictionaryGetDictionary(annotation, c"A".as_ptr(), &mut action) {
                    let kind = name_in(action, c"S")?;
                    if kind == c"URI" {
                        let mut address: Ref = ptr::null();
                        if !CGPDFDictionaryGetString(action, c"URI".as_ptr(), &mut address) {
                            return None;
                        }
                        let bytes = std::slice::from_raw_parts(
                            CGPDFStringGetBytePtr(address),
                            CGPDFStringGetLength(address),
                        );
                        return Some(Target::Web(bytes.to_vec()));
                    }
                    if kind != c"GoTo"
                        || !CGPDFDictionaryGetArray(action, c"D".as_ptr(), &mut place)
                    {
                        return None;
                    }
                } else if !CGPDFDictionaryGetArray(annotation, c"Dest".as_ptr(), &mut place) {
                    return None;
                }
                // A destination: the page, how to show it, and where on it.
                let mut page: Ref = ptr::null();
                if !CGPDFArrayGetDictionary(place, 0, &mut page) {
                    return None;
                }
                let index = self.pages.iter().position(|(known, _)| *known == page)?;
                let media = self.pages[index].1;
                let top = media.origin.y + media.size.height;
                let mut how: *const c_char = ptr::null();
                let how = CGPDFArrayGetName(place, 1, &mut how).then(|| CStr::from_ptr(how));
                let point = if how == Some(c"XYZ") {
                    Point {
                        x: number_at(place, 2).unwrap_or(media.origin.x),
                        y: number_at(place, 3).unwrap_or(top),
                    }
                } else if how == Some(c"FitH") || how == Some(c"FitBH") {
                    Point {
                        x: media.origin.x,
                        y: number_at(place, 2).unwrap_or(top),
                    }
                } else {
                    Point {
                        x: media.origin.x,
                        y: top,
                    }
                };
                Some(Target::Place(index, point))
            }
        }
    }

    /// The name under `key`, which lives as long as the document.
    ///
    /// # Safety
    /// `dictionary` is a dictionary of an open document, and the name is not used after
    /// the document is closed.
    unsafe fn name_in<'a>(dictionary: Ref, key: &CStr) -> Option<&'a CStr> {
        let mut name: *const c_char = ptr::null();
        // SAFETY: the caller's; the name is written only when the call returns true.
        unsafe {
            CGPDFDictionaryGetName(dictionary, key.as_ptr(), &mut name)
                .then(|| CStr::from_ptr(name))
        }
    }

    /// The number at `index`.
    ///
    /// # Safety
    /// `array` is an array of an open document.
    unsafe fn number_at(array: Ref, index: usize) -> Option<f64> {
        let mut number = 0.;
        // SAFETY: the caller's.
        unsafe { CGPDFArrayGetNumber(array, index, &mut number).then_some(number) }
    }

    pub(super) fn paint(
        printed: &Path,
        to: &Path,
        paper: Rgb,
        ink: Rgb,
        title: &str,
    ) -> Result<usize, String> {
        let source = Document::open(printed)?;
        let count = source.pages.len();
        let links: Vec<Vec<Found>> = (0..count).map(|index| source.links(index)).collect();

        // Each link to a place gets a name, and the place is marked with that name when
        // its page is drawn.
        let mut places: Vec<Vec<(Owned, Point)>> = (0..count).map(|_| Vec::new()).collect();
        let mut named: Vec<Vec<Option<Ref>>> = Vec::new();
        let mut made = 0;
        for page in &links {
            let mut names = Vec::new();
            for link in page {
                names.push(match &link.target {
                    Target::Place(index, point) => {
                        made += 1;
                        let name = string(&format!("place-{made}"))?;
                        let reference = name.0;
                        places[*index].push((name, *point));
                        Some(reference)
                    }
                    Target::Web(_) => None,
                });
            }
            named.push(names);
        }

        let address = file_url(to)?;
        let words = title;
        let (title, creator) = (string(title)?, string(crate::APP_NAME)?);
        // SAFETY: two keys and two values, all strings that live through the call, with
        // the callbacks CoreFoundation provides for its own types.
        let information = Owned::new(
            unsafe {
                let keys = [kCGPDFContextTitle, kCGPDFContextCreator];
                let values = [title.0, creator.0];
                CFDictionaryCreate(
                    ptr::null(),
                    keys.as_ptr(),
                    values.as_ptr(),
                    2,
                    &raw const kCFTypeDictionaryKeyCallBacks,
                    &raw const kCFTypeDictionaryValueCallBacks,
                )
            },
            lang::exporting::the_pdfs_description(),
        )?;
        // SAFETY: the address and the description live through the call. With no media
        // box here, each page gives its own.
        let context = Owned::new(
            unsafe { CGPDFContextCreateWithURL(address.0, ptr::null(), information.0) },
            lang::exporting::the_pdf(),
        )
        .map_err(|_| lang::exporting::the_file_could_not_be_written().to_owned())?;

        // In sRGB, as the page's own colours are, so that the paper around the printed
        // page is the same colour as the paper under it.
        // SAFETY: four numbers in; the colour is released when it goes.
        let colour = colour(paper)?;
        let ink = self::colour(ink)?;
        // SAFETY: no name is given, so the system's own font is made at this size.
        let font = Owned::new(
            unsafe { CTFontCreateUIFontForLanguage(SYSTEM_FONT, FOOT_SIZE, ptr::null()) },
            lang::exporting::the_font(),
        )?;
        for index in 0..count {
            let media = source.pages[index].1;
            // SAFETY: `context` is an open PDF context, the page belongs to `source`,
            // which is open, and every name and address lives until the page is ended.
            unsafe {
                CGContextBeginPage(context.0, &media);
                CGContextSetFillColorWithColor(context.0, colour.0);
                CGContextFillRect(context.0, media);
                CGContextDrawPDFPage(context.0, source.page(index));
                for (name, point) in &places[index] {
                    CGPDFContextAddDestinationAtPoint(context.0, name.0, *point);
                }
                for (link, name) in links[index].iter().zip(&named[index]) {
                    match (&link.target, name) {
                        (Target::Web(bytes), _) => {
                            let Ok(length) = isize::try_from(bytes.len()) else {
                                continue;
                            };
                            let url = CFURLCreateWithBytes(
                                ptr::null(),
                                bytes.as_ptr(),
                                length,
                                UTF8,
                                ptr::null(),
                            );
                            if let Ok(url) = Owned::new(url, lang::exporting::a_link()) {
                                CGPDFContextSetURLForRect(context.0, url.0, link.rect);
                            }
                        }
                        (Target::Place(..), Some(name)) => {
                            CGPDFContextSetDestinationForRect(context.0, *name, link.rect);
                        }
                        (Target::Place(..), None) => {}
                    }
                }
                if count > 1 {
                    let number = line(
                        &lang::common::number_of_count(count, index + 1),
                        &font,
                        &ink,
                    )?;
                    let taken = CTLineGetTypographicBounds(
                        number.0,
                        ptr::null_mut(),
                        ptr::null_mut(),
                        ptr::null_mut(),
                    );
                    let right = media.origin.x + media.size.width - FOOT_SIDE;
                    let left = media.origin.x + FOOT_SIDE;
                    let up = media.origin.y + FOOT_UP;
                    CGContextSetTextPosition(context.0, right - taken, up);
                    CTLineDraw(number.0, context.0);
                    // A long title is cut, with an ellipsis, short of the number.
                    let name = line(words, &font, &ink)?;
                    let mark = line("\u{2026}", &font, &ink)?;
                    let room = right - taken - 24. - left;
                    if let Ok(name) = Owned::new(
                        CTLineCreateTruncatedLine(name.0, room, CUT_AT_END, mark.0),
                        lang::exporting::the_title(),
                    ) {
                        CGContextSetTextPosition(context.0, left, up);
                        CTLineDraw(name.0, context.0);
                    }
                }
                CGContextEndPage(context.0);
            }
        }
        // SAFETY: the context is open and is closed once; closing writes the file.
        unsafe { CGPDFContextClose(context.0) };
        Ok(count)
    }

    pub(super) fn inspect(path: &Path) -> Result<Summary, String> {
        let document = Document::open(path)?;
        let pages = (0..document.pages.len())
            .map(|index| {
                document
                    .links(index)
                    .into_iter()
                    .map(|link| match link.target {
                        Target::Web(bytes) => {
                            Link::Web(String::from_utf8_lossy(&bytes).into_owned())
                        }
                        Target::Place(page, _) => Link::Page(page),
                    })
                    .collect()
            })
            .collect();
        Ok(Summary { pages })
    }

    /// Writes a two-page PDF with a link to the web and a link to its second page, as
    /// the system's printing would, for the tests.
    #[cfg(test)]
    pub(super) fn sample(to: &Path) -> Result<(), String> {
        let address = file_url(to)?;
        let media = Rect {
            origin: Point { x: 0., y: 0. },
            size: Size {
                width: 595.,
                height: 842.,
            },
        };
        let link = Rect {
            origin: Point { x: 48., y: 700. },
            size: Size {
                width: 120.,
                height: 14.,
            },
        };
        let jump = Rect {
            origin: Point { x: 48., y: 600. },
            size: Size {
                width: 40.,
                height: 14.,
            },
        };
        let web = b"https://example.com/guide";
        let name = string("second")?;
        // SAFETY: as in `paint`: an open context, and references that live through it.
        unsafe {
            let context = Owned::new(
                CGPDFContextCreateWithURL(address.0, &media, ptr::null()),
                "the sample",
            )?;
            CGContextBeginPage(context.0, &media);
            CGContextSetRGBFillColor(context.0, 0.2, 0.3, 0.6, 1.);
            CGContextFillRect(context.0, link);
            let url = Owned::new(
                CFURLCreateWithBytes(
                    ptr::null(),
                    web.as_ptr(),
                    web.len() as isize,
                    UTF8,
                    ptr::null(),
                ),
                "a link",
            )?;
            CGPDFContextSetURLForRect(context.0, url.0, link);
            CGPDFContextSetDestinationForRect(context.0, name.0, jump);
            CGContextEndPage(context.0);
            CGContextBeginPage(context.0, &media);
            CGPDFContextAddDestinationAtPoint(context.0, name.0, Point { x: 48., y: 800. });
            CGContextFillRect(context.0, jump);
            CGContextEndPage(context.0);
            CGPDFContextClose(context.0);
        }
        Ok(())
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    fn temporary() -> Result<tempfile::TempDir> {
        tempfile::tempdir().map_err(|error| Error::io("create", Path::new("tmp"), error))
    }

    #[test]
    fn every_page_is_painted_and_keeps_its_links() -> Result<()> {
        let dir = temporary()?;
        let printed = dir.path().join("printed.pdf");
        let painted = dir.path().join("painted.pdf");
        system::sample(&printed).map_err(|detail| failed("make", &printed, detail))?;
        let before = inspect(&printed)?;
        assert_eq!(
            before.pages,
            vec![
                vec![Link::Web("https://example.com/guide".into()), Link::Page(1)],
                vec![]
            ]
        );

        let pages = paint(
            &printed,
            &painted,
            Rgb::hex(0x1c1b1a),
            Rgb::hex(0x9a9288),
            "Kitchen sink",
        )?;
        assert_eq!(pages, 2);
        // The same links, on the same pages, in the painted file.
        assert_eq!(inspect(&painted)?, before);
        // The printed file is left as it was.
        assert_eq!(inspect(&printed)?, before);
        let bytes = std::fs::read(&painted).map_err(|error| Error::io("read", &painted, error))?;
        assert!(bytes.starts_with(b"%PDF"));
        Ok(())
    }

    #[test]
    fn a_file_that_is_not_a_pdf_is_an_error_that_names_it() -> Result<()> {
        let dir = temporary()?;
        let not_one = dir.path().join("note.pdf");
        std::fs::write(&not_one, b"# A note")
            .map_err(|error| Error::io("write", &not_one, error))?;
        let painted = dir.path().join("painted.pdf");
        let error = paint(
            &not_one,
            &painted,
            Rgb::hex(0xfcfbf8),
            Rgb::hex(0x6d655a),
            "Note",
        )
        .err();
        assert!(error.is_some_and(|error| error.to_string().contains("painted.pdf")));
        assert!(inspect(&dir.path().join("missing.pdf")).is_err());
        Ok(())
    }
}

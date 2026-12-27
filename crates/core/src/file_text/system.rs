//! Having macOS read the text of PDFs and pictures: PDFKit for the text a PDF holds, and
//! Vision for a picture and for a page that is one, as a scan is.
//!
//! It is done on this Mac. Nothing is fetched and nothing is sent.
//!
//! The first picture a new build of a program reads takes far longer than the rest, 12 to
//! 25 seconds when it was measured, while macOS gets the model for [`Level::Accurate`]
//! ready; the next run of the same build has it. [`Level::Fast`] has no such wait.

use crate::lang;
use std::path::Path;

use objc2::AnyThread as _;
use objc2::rc::{Retained, autoreleasepool};
use objc2_core_foundation::{CFRetained, CGFloat, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGBitmapContextCreateImage, CGColorSpace, CGContext, CGImage,
    CGImageAlphaInfo,
};
use objc2_foundation::{NSArray, NSDictionary, NSString, NSURL};
use objc2_pdf_kit::{PDFDisplayBox, PDFDocument, PDFPage};
use objc2_vision::{
    VNImageRequestHandler, VNRecognizeTextRequest, VNRequest, VNRequestTextRecognitionLevel,
};

use super::{Answer, Found, Kind, Reader, Text};
use crate::picture;

/// The most pages of a PDF that are read, and the most of those that are read as pictures,
/// which takes a quarter of a second each.
const MOST_PAGES: usize = 5_000;
const MOST_SCANS: usize = 300;
/// A picture is read at no more than this on its longer side, in pixels. A photo from a
/// phone is about this.
const PICTURE_SIDE: i32 = 4096;
/// A picture smaller than this on either side has no words to read.
const LEAST_SIDE: usize = 16;
/// A page is drawn at twice its size in points, 144 dots to the inch, and no larger than
/// this on its longer side.
const PAGE_SCALE: CGFloat = 2.;
const PAGE_SIDE: CGFloat = 3000.;

/// How hard to look at a picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Level {
    #[default]
    Accurate,
    Fast,
}

/// Has macOS read files.
#[derive(Clone, Copy, Debug, Default)]
pub struct System {
    pub level: Level,
}

impl Reader for System {
    fn read(&self, path: &Path, kind: Kind, go_on: &dyn Fn() -> bool) -> Answer {
        if !go_on() {
            return Answer::Stopped;
        }
        // One that may not be opened is not damaged, and may be opened another time.
        if let Err(why) = std::fs::File::open(path) {
            return Answer::Failed(why.to_string());
        }
        match kind {
            Kind::Pdf => self.pdf(path, go_on),
            Kind::Picture => autoreleasepool(|_| {
                let Some(image) = picture::photo(path, PICTURE_SIDE) else {
                    return Answer::Found(Found::Damaged);
                };
                match self.words(&image) {
                    Ok(words) => {
                        let mut text = Text::default();
                        text.push(&words);
                        Answer::Found(Found::Text(text))
                    }
                    Err(why) => Answer::Failed(why),
                }
            }),
        }
    }
}

impl System {
    #[allow(unsafe_code)]
    fn pdf(&self, path: &Path, go_on: &dyn Fn() -> bool) -> Answer {
        let Some(url) = NSURL::from_file_path(path) else {
            return Answer::Failed(lang::files::its_path_cannot_be_given_to().to_owned());
        };
        // SAFETY: the document is made, used and let go of on this thread alone.
        let Some(document) = (unsafe { PDFDocument::initWithURL(PDFDocument::alloc(), &url) })
        else {
            return Answer::Found(Found::Damaged);
        };
        // SAFETY: as above.
        let (locked, count) = unsafe { (document.isLocked(), document.pageCount()) };
        if locked {
            return Answer::Found(Found::Locked);
        }
        let mut text = Text {
            pages: Vec::new(),
            cut: count > MOST_PAGES,
        };
        let mut scans = 0;
        for index in 0..count.min(MOST_PAGES) {
            if !go_on() {
                return Answer::Stopped;
            }
            // What is made for a page is let go of before the next, or a long scan would
            // hold every page's picture at once.
            let page = autoreleasepool(|_| {
                // SAFETY: `index` is one of the document's pages.
                let Some(page) = (unsafe { document.pageAtIndex(index) }) else {
                    return Ok(String::new());
                };
                // SAFETY: the page is of a document that is open.
                let written = unsafe { page.string() }
                    .map(|written| written.to_string())
                    .unwrap_or_default();
                if !written.trim().is_empty() {
                    return Ok(written);
                }
                if scans == MOST_SCANS {
                    text.cut = true;
                    return Ok(String::new());
                }
                scans += 1;
                match drawn(&page) {
                    Some(image) => self.words(&image),
                    None => Ok(String::new()),
                }
            });
            match page {
                Ok(page) if text.push(&page) => {}
                Ok(_) => break,
                Err(why) => return Answer::Failed(why),
            }
        }
        Answer::Found(Found::Text(text))
    }

    /// The words in a picture, a line to a line, in the order Vision gives them.
    #[allow(unsafe_code)]
    fn words(&self, image: &CGImage) -> Result<String, String> {
        let (width, height) = picture::size(image);
        if width < LEAST_SIDE || height < LEAST_SIDE {
            return Ok(String::new());
        }
        let request = VNRecognizeTextRequest::new();
        request.setRecognitionLevel(match self.level {
            Level::Accurate => VNRequestTextRecognitionLevel::Accurate,
            Level::Fast => VNRequestTextRecognitionLevel::Fast,
        });
        request.setAutomaticallyDetectsLanguage(true);
        // SAFETY: there are no options, so there is none of the wrong kind.
        let handler = unsafe {
            VNImageRequestHandler::initWithCGImage_options(
                VNImageRequestHandler::alloc(),
                image,
                &NSDictionary::new(),
            )
        };
        let asked: Retained<VNRequest> =
            Retained::into_super(Retained::into_super(request.clone()));
        handler
            .performRequests_error(&NSArray::from_retained_slice(&[asked]))
            .map_err(|error| error.localizedDescription().to_string())?;
        let mut words = String::new();
        for line in request.results().iter().flatten() {
            if let Some(best) = line.topCandidates(1).firstObject() {
                let best: Retained<NSString> = best.string();
                words.push_str(&best.to_string());
                words.push('\n');
            }
        }
        Ok(words)
    }
}

/// A page as a picture, on white paper and the way up it is read.
#[allow(unsafe_code)]
fn drawn(page: &PDFPage) -> Option<CFRetained<CGImage>> {
    // SAFETY: the page is of a document that is open.
    let (area, turned) = unsafe {
        (
            page.boundsForBox(PDFDisplayBox::CropBox).size,
            page.rotation().rem_euclid(180) != 0,
        )
    };
    let (wide, high) = if turned {
        (area.height, area.width)
    } else {
        (area.width, area.height)
    };
    if !(wide.is_finite() && high.is_finite() && wide >= 1. && high >= 1.) {
        return None;
    }
    let scale = PAGE_SCALE.min(PAGE_SIDE / wide.max(high));
    let (width, height) = ((wide * scale).max(1.), (high * scale).max(1.));
    let space = CGColorSpace::new_device_rgb()?;
    // SAFETY: with no buffer given, Core Graphics makes and owns one of the right size.
    let context = unsafe {
        CGBitmapContextCreate(
            std::ptr::null_mut(),
            width as usize,
            height as usize,
            8,
            0,
            Some(&space),
            CGImageAlphaInfo::PremultipliedLast.0,
        )
    }?;
    CGContext::set_rgb_fill_color(Some(&context), 1., 1., 1., 1.);
    CGContext::fill_rect(
        Some(&context),
        CGRect::new(CGPoint::new(0., 0.), CGSize::new(width, height)),
    );
    CGContext::scale_ctm(Some(&context), scale, scale);
    // SAFETY: the page is of a document that is open, and the context is a bitmap's.
    unsafe { page.drawWithBox_toContext(PDFDisplayBox::CropBox, &context) };
    CGBitmapContextCreateImage(Some(&context))
}

#[cfg(test)]
mod tests;

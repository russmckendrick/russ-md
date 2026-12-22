//! Pictures of files the app cannot draw itself: the first page of a PDF, and photos in
//! the kinds macOS reads and GPUI does not, such as HEIC (the plan, section 3.21).
//!
//! Core Graphics and ImageIO do the reading, off the main thread. A picture is made when
//! a note that shows the file is first drawn, and kept in memory for as long as the app
//! runs; nothing is written to the disk.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::{App, Asset, Image, ImageFormat, RenderImage};
use objc2_core_foundation::{
    CFBoolean, CFDictionary, CFMutableData, CFNumber, CFRetained, CFString, CFType, CFURL, CGFloat,
    CGPoint, CGRect, CGSize,
};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGBitmapContextCreateImage, CGColorSpace, CGContext, CGImage,
    CGImageAlphaInfo, CGPDFBox, CGPDFDocument, CGPDFPage,
};
use objc2_image_io::{
    CGImageDestination, CGImageSource, kCGImageSourceCreateThumbnailFromImageAlways,
    kCGImageSourceCreateThumbnailWithTransform, kCGImageSourceThumbnailMaxPixelSize,
};
use russmd_core::attachment::{Shown, shown};
use russmd_core::export::{Preview, Previews};

/// The longest side of a page's picture, in pixels: twice what the card shows, for a
/// display with two pixels to the point, and enough for a page in an export.
const PAGE_SIDE: CGFloat = 1100.;
/// The longest side of a photo's.
const PHOTO_SIDE: i32 = 2400;

/// Draws previews for an exported page.
pub struct System;

impl Previews for System {
    fn preview(&self, path: &Path) -> Option<Preview> {
        draw(path)
    }
}

/// Reads the file and draws it. `None` when it is damaged, is locked with a password, or
/// is not something with a picture.
pub fn draw(path: &Path) -> Option<Preview> {
    match shown(&path.file_name()?.to_string_lossy()) {
        Shown::Pdf => {
            let document = CGPDFDocument::with_url(Some(&*CFURL::from_file_path(path)?))?;
            if !CGPDFDocument::is_unlocked(Some(&document)) {
                return None;
            }
            let image = first_page(&document)?;
            Some(Preview {
                png: png(&image)?,
                pages: Some(CGPDFDocument::number_of_pages(Some(&document))),
            })
        }
        Shown::Photo => {
            let image = photo(path)?;
            Some(Preview {
                png: png(&image)?,
                pages: None,
            })
        }
        Shown::Image | Shown::Card => None,
    }
}

#[allow(unsafe_code)]
fn first_page(document: &CGPDFDocument) -> Option<CFRetained<CGImage>> {
    let page = CGPDFDocument::page(Some(document), 1)?;
    let page = Some(&*page);
    let area = CGPDFPage::box_rect(page, CGPDFBox::CropBox).size;
    // A page can be stored on its side.
    let turned = CGPDFPage::rotation_angle(page).rem_euclid(180) != 0;
    let (wide, high) = if turned {
        (area.height, area.width)
    } else {
        (area.width, area.height)
    };
    if !(wide.is_finite() && high.is_finite() && wide >= 1. && high >= 1.) {
        return None;
    }
    let scale = PAGE_SIDE / wide.max(high);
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
    let context = Some(&*context);
    let whole = |width, height| CGRect::new(CGPoint::new(0., 0.), CGSize::new(width, height));
    // A page is on white paper, whatever the theme.
    CGContext::set_rgb_fill_color(context, 1., 1., 1., 1.);
    CGContext::fill_rect(context, whole(width, height));
    CGContext::scale_ctm(context, scale, scale);
    let fit = CGPDFPage::drawing_transform(page, CGPDFBox::CropBox, whole(wide, high), 0, true);
    CGContext::concat_ctm(context, fit);
    CGContext::draw_pdf_page(context, page);
    CGBitmapContextCreateImage(context)
}

#[allow(unsafe_code)]
fn photo(path: &Path) -> Option<CFRetained<CGImage>> {
    let url = CFURL::from_file_path(path)?;
    let side = CFNumber::new_i32(PHOTO_SIDE);
    let yes = CFBoolean::new(true);
    // SAFETY: the keys are ImageIO's own constants, each with a value of the kind it is
    // documented to take, and the source and options outlive the calls.
    unsafe {
        let options = CFDictionary::<CFString, CFType>::from_slices(
            &[
                kCGImageSourceCreateThumbnailFromImageAlways,
                // Turned the way up the camera was held.
                kCGImageSourceCreateThumbnailWithTransform,
                kCGImageSourceThumbnailMaxPixelSize,
            ],
            &[yes.as_ref(), yes.as_ref(), side.as_ref()],
        );
        CGImageSource::with_url(&url, None)?.thumbnail_at_index(0, Some(options.as_opaque()))
    }
}

#[allow(unsafe_code)]
fn png(image: &CGImage) -> Option<Vec<u8>> {
    let data = CFMutableData::new(None, 0)?;
    let kind = CFString::from_static_str("public.png");
    // SAFETY: the data is written only between here and `finalize`, and read after it.
    unsafe {
        let destination = CGImageDestination::with_data(&data, &kind, 1, None)?;
        destination.add_image(image, None);
        destination.finalize().then(|| data.to_vec())
    }
}

/// What a card or a photo in a note needs to know of its file.
#[derive(Clone)]
pub struct Look {
    pub size: u64,
    pub pages: Option<usize>,
    pub picture: Option<Arc<RenderImage>>,
}

/// Reads a file for a view, once, off the main thread. `None` when it is not there.
pub enum Looks {}

impl Asset for Looks {
    type Source = PathBuf;
    type Output = Option<Look>;

    fn load(path: PathBuf, cx: &mut App) -> impl Future<Output = Option<Look>> + Send + 'static {
        let renderer = cx.svg_renderer();
        async move {
            let about = std::fs::metadata(&path)
                .ok()
                .filter(|about| about.is_file())?;
            let preview = draw(&path);
            Some(Look {
                size: about.len(),
                pages: preview.as_ref().and_then(|preview| preview.pages),
                picture: preview.and_then(|preview| {
                    Image::from_bytes(ImageFormat::Png, preview.png)
                        .to_image_data(renderer)
                        .ok()
                }),
            })
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_first_page_of_a_pdf_is_drawn_and_its_pages_counted() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("two.pdf");
        std::fs::write(
            &path,
            b"%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Kids[3 0 R 4 0 R]/Count 2>>endobj\n3 0 obj<</Type/Page/Parent 2 0 R/Rotate 90/MediaBox[0 0 200 100]>>endobj\n4 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 100]>>endobj\ntrailer<</Root 1 0 R>>\n%%EOF",
        )
        .unwrap();
        let drawn = draw(&path).unwrap();
        assert_eq!(drawn.pages, Some(2));
        assert!(drawn.png.starts_with(b"\x89PNG"));
        // Its sides, from the header: the page is on its side, so it is tall.
        let side = |at: usize| u32::from_be_bytes(drawn.png[at..at + 4].try_into().unwrap());
        assert_eq!((side(16), side(20)), (550, 1100));

        std::fs::write(&path, b"not a page").unwrap();
        assert!(draw(&path).is_none());
        assert!(draw(&dir.path().join("gone.heic")).is_none());
    }
}

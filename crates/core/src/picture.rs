//! Reading a picture with ImageIO, in whatever kind macOS knows, and writing it as PNG. The
//! app uses it for the kinds GPUI does not read (the plan, section 3.21), and the terminal
//! version for every kind (section 3.30). It reads the disk, so it is called off the main
//! thread.

use std::path::Path;

use objc2_core_foundation::{
    CFBoolean, CFDictionary, CFMutableData, CFNumber, CFRetained, CFString, CFType, CFURL,
};
use objc2_core_graphics::CGImage;
use objc2_image_io::{
    CGImageDestination, CGImageSource, kCGImageSourceCreateThumbnailFromImageAlways,
    kCGImageSourceCreateThumbnailWithTransform, kCGImageSourceThumbnailMaxPixelSize,
};

/// The picture in the file at `path`, no more than `side` pixels on its longer side.
#[allow(unsafe_code)]
pub fn photo(path: &Path, side: i32) -> Option<CFRetained<CGImage>> {
    let url = CFURL::from_file_path(path)?;
    let side = CFNumber::new_i32(side);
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

/// The picture as a PNG file.
#[allow(unsafe_code)]
pub fn png(image: &CGImage) -> Option<Vec<u8>> {
    let data = CFMutableData::new(None, 0)?;
    let kind = CFString::from_static_str("public.png");
    // SAFETY: the data is written only between here and `finalize`, and read after it.
    unsafe {
        let destination = CGImageDestination::with_data(&data, &kind, 1, None)?;
        destination.add_image(image, None);
        destination.finalize().then(|| data.to_vec())
    }
}

/// The width and height of a picture, in pixels.
pub fn size(image: &CGImage) -> (usize, usize) {
    (CGImage::width(Some(image)), CGImage::height(Some(image)))
}

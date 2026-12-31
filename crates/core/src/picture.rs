//! Reading a picture with ImageIO, in whatever kind macOS knows, and writing it as PNG. The
//! app uses it for the kinds GPUI does not read (the plan, section 3.21), and the terminal
//! version for every kind (section 3.30). It reads the disk, so it is called off the main
//! thread.

use std::path::Path;

use objc2_core_foundation::{
    CFBoolean, CFData, CFDictionary, CFMutableData, CFNumber, CFRetained, CFString, CFType, CFURL,
};
use objc2_core_graphics::CGImage;
use objc2_image_io::{
    CGImageDestination, CGImageSource, kCGImagePropertyOrientation, kCGImagePropertyPixelHeight,
    kCGImagePropertyPixelWidth, kCGImageSourceCreateThumbnailFromImageAlways,
    kCGImageSourceCreateThumbnailWithTransform, kCGImageSourceThumbnailMaxPixelSize,
};

/// The picture in the file at `path`, no more than `side` pixels on its longer side.
#[allow(unsafe_code)]
pub fn photo(path: &Path, side: i32) -> Option<CFRetained<CGImage>> {
    let url = CFURL::from_file_path(path)?;
    // SAFETY: the address and the source outlive the calls, and there are no options.
    drawn(&*unsafe { CGImageSource::with_url(&url, None) }?, side)
}

#[allow(unsafe_code)]
fn drawn(source: &CGImageSource, side: i32) -> Option<CFRetained<CGImage>> {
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
        source.thumbnail_at_index(0, Some(options.as_opaque()))
    }
}

/// How large a picture is, in pixels, the way up it is looked at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Facts {
    pub width: u32,
    pub height: u32,
    /// Whether it is stored another way up, and says how it is to be turned. A camera does
    /// that, and not everything that shows a picture reads it.
    pub is_turned: bool,
}

/// What the picture in `bytes` says of itself. It is not decoded for it.
#[allow(unsafe_code)]
pub fn facts(bytes: &[u8]) -> Option<Facts> {
    let data = CFData::from_bytes(bytes);
    // SAFETY: the data and the source outlive the calls, and there are no options. The
    // properties of an image are a dictionary with strings for keys.
    let properties = unsafe {
        let source = CGImageSource::with_data(&data, None)?;
        let properties = source.properties_at_index(0, None)?;
        CFRetained::cast_unchecked::<CFDictionary<CFString, CFType>>(properties)
    };
    let number = |key: &CFString| properties.get(key)?.downcast::<CFNumber>().ok()?.as_i32();
    // SAFETY: these are ImageIO's own constants.
    let (wide, high, turned) = unsafe {
        (
            kCGImagePropertyPixelWidth,
            kCGImagePropertyPixelHeight,
            kCGImagePropertyOrientation,
        )
    };
    let (width, height) = (
        u32::try_from(number(wide)?).ok()?,
        u32::try_from(number(high)?).ok()?,
    );
    let turned = number(turned).unwrap_or(1);
    // From 5 to 8 it lies on its side.
    let (width, height) = if turned >= 5 {
        (height, width)
    } else {
        (width, height)
    };
    (width > 0 && height > 0).then_some(Facts {
        width,
        height,
        is_turned: turned > 1,
    })
}

/// The picture in `bytes`, the right way up, as a file that anything can show: a JPEG when
/// it `is_photo`, and otherwise a PNG.
#[allow(unsafe_code)]
pub fn upright(bytes: &[u8], is_photo: bool) -> Option<Vec<u8>> {
    let about = facts(bytes)?;
    let data = CFData::from_bytes(bytes);
    // SAFETY: the data outlives the source, and there are no options.
    let source = unsafe { CGImageSource::with_data(&data, None) }?;
    let side = i32::try_from(about.width.max(about.height)).ok()?;
    let image = drawn(&source, side)?;
    encoded(
        &image,
        if is_photo {
            "public.jpeg"
        } else {
            "public.png"
        },
    )
}

/// The picture as a PNG file.
pub fn png(image: &CGImage) -> Option<Vec<u8>> {
    encoded(image, "public.png")
}

#[allow(unsafe_code)]
fn encoded(image: &CGImage, kind: &'static str) -> Option<Vec<u8>> {
    let data = CFMutableData::new(None, 0)?;
    let kind = CFString::from_static_str(kind);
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

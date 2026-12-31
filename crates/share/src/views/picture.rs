//! Draws the box to a file, without opening it over another app:
//! `russmd-share --picture <file.png> [--dark] [--page <address>] [--words <words>]`.

use objc2::{MainThreadMarker, MainThreadOnly, msg_send};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    NSApplication, NSBackingStoreType, NSBitmapImageFileType, NSColor, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{NSDictionary, NSString};

use super::Controller;

pub fn asked() -> bool {
    let mut arguments = std::env::args().skip(1);
    let (mut file, mut dark, mut page, mut words) = (None, false, None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--picture" => file = arguments.next(),
            "--dark" => dark = true,
            "--page" => page = arguments.next(),
            "--words" => words = arguments.next(),
            _ => {}
        }
    }
    let (Some(file), Some(main)) = (file, MainThreadMarker::new()) else {
        return false;
    };
    let _app = NSApplication::sharedApplication(main);
    let none: *const objc2::runtime::AnyObject = std::ptr::null();
    let controller: objc2::rc::Retained<Controller> =
        unsafe { msg_send![Controller::alloc(main), initWithNibName: none, bundle: none] };
    let view = controller.view();
    // It is never put on the screen.
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(main),
            view.frame(),
            NSWindowStyleMask::Borderless,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    let look = unsafe {
        if dark {
            NSAppearanceNameDarkAqua
        } else {
            NSAppearanceNameAqua
        }
    };
    window.setAppearance(NSAppearance::appearanceNamed(look).as_deref());
    window.setBackgroundColor(Some(&NSColor::windowBackgroundColor()));
    window.setContentView(Some(&view));
    if let Some(words) = words {
        controller.take(|shared| shared.take_words(&words));
    }
    if let Some(page) = page {
        controller.take(|shared| shared.take_address(&page));
    }
    if controller.typed().is_empty() {
        controller.show();
    }
    let Some(frame) = window
        .contentView()
        .and_then(|view| unsafe { view.superview() })
    else {
        return true;
    };
    frame.layoutSubtreeIfNeeded();
    if let Some(drawn) = frame.bitmapImageRepForCachingDisplayInRect(frame.bounds()) {
        frame.cacheDisplayInRect_toBitmapImageRep(frame.bounds(), &drawn);
        let png = unsafe {
            drawn.representationUsingType_properties(
                NSBitmapImageFileType::PNG,
                &NSDictionary::new(),
            )
        };
        if let Some(png) = png {
            png.writeToFile_atomically(&NSString::from_str(&file), true);
        }
    }
    true
}

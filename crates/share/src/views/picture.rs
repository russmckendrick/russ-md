//! Draws the box to a file, without opening it over another app:
//! `russmd-share --picture <file.png> [--dark] [--page <address>] [--title <title>]
//! [--words <words>] [--icon <file.png>]`.

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly, msg_send};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    NSApplication, NSBackingStoreType, NSBitmapImageFileType, NSColor, NSPasteboard,
    NSPasteboardTypePNG, NSPasteboardTypeString, NSView, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{NSData, NSDictionary, NSString};

use super::Controller;

/// The icon to show, since there is no bundle round a program that is run by itself.
pub fn icon() -> Option<String> {
    let mut arguments = std::env::args().skip_while(|argument| argument != "--icon");
    arguments.nth(1)
}

pub fn asked() -> bool {
    let mut arguments = std::env::args().skip(1);
    let (mut file, mut dark, mut page, mut words) = (None, false, None, None);
    let mut title = None;
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--picture" => file = arguments.next(),
            "--dark" => dark = true,
            "--page" => page = arguments.next(),
            "--words" => words = arguments.next(),
            "--title" => title = arguments.next(),
            _ => {}
        }
    }
    let (Some(file), Some(main)) = (file, MainThreadMarker::new()) else {
        return false;
    };
    let _app = NSApplication::sharedApplication(main);
    let none: *const objc2::runtime::AnyObject = std::ptr::null();
    let controller: Retained<Controller> =
        unsafe { msg_send![Controller::alloc(main), initWithNibName: none, bundle: none] };
    let view = controller.view();
    // It is never put on the screen.
    let window: Retained<NSWindow> = unsafe {
        msg_send![
            NSWindow::alloc(main),
            initWithContentRect: view.frame(),
            styleMask: NSWindowStyleMask::Borderless,
            backing: NSBackingStoreType::Buffered,
            defer: false,
        ]
    };
    let look = unsafe {
        if dark {
            NSAppearanceNameDarkAqua
        } else {
            NSAppearanceNameAqua
        }
    };
    window.setAppearance(NSAppearance::appearanceNamed(look).as_deref());
    // About the grey of a sheet over Safari, so that what is on it is seen as it will be.
    window.setBackgroundColor(Some(&NSColor::unemphasizedSelectedContentBackgroundColor()));
    window.setContentView(Some(&view));
    if let Some(words) = words {
        controller.take(|shared| shared.take_words(&words));
    }
    if let Some(page) = page {
        controller.take(|shared| shared.take_address(&page));
    }
    if let Some(title) = title {
        controller.take(|shared| shared.take_title(&title));
    }
    if controller.typed().is_empty() {
        controller.show();
    }
    if let Some(png) = window
        .contentView()
        .and_then(|view| unsafe { view.superview() })
        .and_then(|frame| drawn(&frame))
    {
        png.writeToFile_atomically(&NSString::from_str(&file), true);
    }
    true
}

/// A view as a PNG.
fn drawn(view: &NSView) -> Option<Retained<NSData>> {
    view.layoutSubtreeIfNeeded();
    let bitmap = view.bitmapImageRepForCachingDisplayInRect(view.bounds())?;
    view.cacheDisplayInRect_toBitmapImageRep(view.bounds(), &bitmap);
    unsafe {
        bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }
}

/// Leaves a picture of the box on a pasteboard, when it is tried in a test app: in its sandbox
/// it can write no file that anybody else can read.
pub fn leave(view: &NSView) {
    let board = NSPasteboard::pasteboardWithName(&NSString::from_str("md.russ.spike.picture"));
    board.clearContents();
    if let Some(png) = drawn(view) {
        board.setData_forType(Some(&png), unsafe { NSPasteboardTypePNG });
    }
}

/// Leaves a list of what another app gave, on a pasteboard of its own, when the box is tried
/// in a test app: the kinds of its parts, and what came of the ones that are read.
pub fn tell(what: &str) {
    let board = NSPasteboard::pasteboardWithName(&NSString::from_str("md.russ.spike.sent"));
    let kind = unsafe { NSPasteboardTypeString };
    let had = board.stringForType(kind).map(|had| had.to_string());
    board.clearContents();
    let now = format!("{}{what}\n", had.unwrap_or_default());
    board.setString_forType(&NSString::from_str(&now), kind);
}

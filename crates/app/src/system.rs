//! What macOS knows and GPUI does not report.

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSWorkspace};

/// Whether Reduce Transparency is on (System Settings → Accessibility → Display). With it
/// on the window's glass is solid, whatever the glass setting says (the design document,
/// section 10).
pub fn reduce_transparency() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceTransparency()
}

/// Whether Increase Contrast is on (System Settings → Accessibility → Display). With it
/// on, hairlines and tints are stronger and secondary text is the text colour (the design
/// document, section 10).
pub fn increase_contrast() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast()
}

/// Whether Reduce Motion is on (System Settings → Accessibility → Motion). With it on,
/// slides and scales become short plain fades (the design document, section 9).
pub fn reduce_motion() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

/// Shows the About panel macOS gives every app. It reads the name, the version, the icon
/// and the copyright line from the bundle's `Info.plist`, so nothing about the app is
/// written a second time here. A build that is not in a bundle shows its file's name.
pub fn show_about() {
    let Some(main) = MainThreadMarker::new() else {
        return;
    };
    NSApplication::sharedApplication(main).orderFrontStandardAboutPanel(None);
}

/// Prints where macOS has each window's three buttons, in points from the window's top
/// left, as the driver's screenshots measure. The driver's pictures are of what the app
/// draws and so leave the buttons out; this says where they are, to be set beside what
/// is drawn there. It is the app reading its own windows, so no permission is needed.
/// Driver builds only.
#[cfg(feature = "driver")]
pub fn print_window_buttons() {
    use objc2_app_kit::NSWindowButton;

    let Some(main) = MainThreadMarker::new() else {
        return;
    };
    let windows = NSApplication::sharedApplication(main).windows();
    for index in 0..windows.count() {
        let window = windows.objectAtIndex(index);
        let title = window.title().to_string();
        let height = window.frame().size.height;
        for (name, button) in [
            ("close", NSWindowButton::CloseButton),
            ("minimise", NSWindowButton::MiniaturizeButton),
            ("zoom", NSWindowButton::ZoomButton),
        ] {
            let Some(button) = window.standardWindowButton(button) else {
                continue;
            };
            // The button's frame in the window, which measures from the bottom left.
            let frame = button.convertRect_toView(button.bounds(), None);
            eprintln!(
                "russmd: window buttons: {title:?} {name}: x {:.1} to {:.1}, y {:.1} to {:.1}{}",
                frame.origin.x,
                frame.origin.x + frame.size.width,
                height - frame.origin.y - frame.size.height,
                height - frame.origin.y,
                if button.isHiddenOrHasHiddenAncestor() {
                    " (hidden)"
                } else {
                    ""
                },
            );
        }
    }
}

/// Asks each of the app's windows for its accessibility children, which is the first
/// thing an assistive program asks. It is the app asking its own windows, so no system
/// setting is touched and no permission is needed. Driver builds only.
#[cfg(feature = "driver")]
pub fn wake_accessibility() {
    use objc2_app_kit::NSAccessibility;

    let Some(main) = MainThreadMarker::new() else {
        return;
    };
    let windows = NSApplication::sharedApplication(main).windows();
    for index in 0..windows.count() {
        let window = windows.objectAtIndex(index);
        if let Some(view) = window.contentView() {
            let children = view
                .accessibilityChildren()
                .map_or(0, |children| children.count());
            eprintln!(
                "russmd: accessibility: asked the window {:?}, which has {children} children",
                window.title().to_string()
            );
        }
    }
}

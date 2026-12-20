//! What macOS knows and GPUI does not report.

use objc2_app_kit::NSWorkspace;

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

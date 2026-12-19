//! What macOS knows and GPUI does not report.

use objc2_app_kit::NSWorkspace;

/// Whether Reduce Transparency is on (System Settings → Accessibility → Display). With it
/// on the window's glass is solid, whatever the glass setting says (the design document,
/// section 10).
pub fn reduce_transparency() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceTransparency()
}

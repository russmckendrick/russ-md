//! The app's icon in the Dock while it runs (the design document, section 14.3).
//!
//! The bundle's own icon, `packaging/AppIcon.icns`, is the notebook in graphite, and it
//! is what Finder, Launchpad and the Dock show while the app is not running. While it
//! runs, its Dock icon is the notebook in the accent chosen in Settings, in the light or
//! the dark appearance as macOS is set. macOS lets a running app change its own icon
//! this way, and puts the bundle's back when the app quits.
//!
//! The pictures are the SVG files in `assets/brand/icon/accents/`. AppKit draws SVG
//! itself, so the artwork is used as it is drawn and there is no second copy of it.

use gpui_kit::{App, Global, WindowAppearance};
use russmd_core::theme::Accent;

use crate::session::Session;

/// What the Dock shows now, so that the picture is replaced only when it would change.
#[derive(Default)]
struct DockIcon {
    shown: Option<(Accent, bool)>,
}

impl Global for DockIcon {}

/// The notebook in `accent`: its drawing for the default appearance and for dark.
fn artwork(accent: Accent) -> (&'static [u8], &'static [u8]) {
    match accent {
        Accent::InkBlue => (
            include_bytes!("../../../assets/brand/icon/accents/ink-blue-default.svg"),
            include_bytes!("../../../assets/brand/icon/accents/ink-blue-dark.svg"),
        ),
        Accent::Petrol => (
            include_bytes!("../../../assets/brand/icon/accents/petrol-default.svg"),
            include_bytes!("../../../assets/brand/icon/accents/petrol-dark.svg"),
        ),
        Accent::Forest => (
            include_bytes!("../../../assets/brand/icon/accents/forest-default.svg"),
            include_bytes!("../../../assets/brand/icon/accents/forest-dark.svg"),
        ),
        Accent::Ochre => (
            include_bytes!("../../../assets/brand/icon/accents/ochre-default.svg"),
            include_bytes!("../../../assets/brand/icon/accents/ochre-dark.svg"),
        ),
        Accent::Plum => (
            include_bytes!("../../../assets/brand/icon/accents/plum-default.svg"),
            include_bytes!("../../../assets/brand/icon/accents/plum-dark.svg"),
        ),
        Accent::Graphite => (
            include_bytes!("../../../assets/brand/icon/accents/graphite-default.svg"),
            include_bytes!("../../../assets/brand/icon/accents/graphite-dark.svg"),
        ),
        Accent::Red => (
            include_bytes!("../../../assets/brand/icon/accents/red-default.svg"),
            include_bytes!("../../../assets/brand/icon/accents/red-dark.svg"),
        ),
    }
}

/// Puts the notebook in the chosen accent in the Dock, for the appearance macOS is in
/// now. Called with the theme: at launch, when a setting changes and when macOS
/// switches between light and dark.
pub fn refresh(cx: &mut App) {
    let accent = Session::global(cx)
        .settings
        .accent
        .unwrap_or(Accent::Graphite);
    let dark = matches!(
        cx.window_appearance(),
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    );
    let state = cx.default_global::<DockIcon>();
    if state.shown == Some((accent, dark)) {
        return;
    }
    let (default, night) = artwork(accent);
    if native::set(if dark { night } else { default }) {
        state.shown = Some((accent, dark));
    }
}

#[allow(unsafe_code)]
mod native {
    use objc2::{AllocAnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::NSData;

    /// Makes the SVG drawing `svg` the app's icon. Says whether it was: not if this is
    /// not the main thread, or if AppKit could not read the drawing.
    pub fn set(svg: &[u8]) -> bool {
        let Some(mtm) = MainThreadMarker::new() else {
            return false;
        };
        let data = NSData::with_bytes(svg);
        let Some(image) = NSImage::initWithData(NSImage::alloc(), &data) else {
            eprintln!("russmd: the Dock icon's drawing could not be read");
            return false;
        };
        // SAFETY: an image is always given. The binding is marked unsafe only because
        // AppKit may not accept `None`, which is never passed here.
        unsafe { NSApplication::sharedApplication(mtm).setApplicationIconImage(Some(&image)) };
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_accent_has_its_own_drawing_in_each_appearance() {
        for accent in Accent::ALL {
            let (default, dark) = artwork(accent);
            let name = accent.label().to_lowercase();
            for (drawing, appearance) in
                [(default, "default appearance"), (dark, "dark appearance")]
            {
                let text = std::str::from_utf8(drawing).unwrap_or_default();
                assert!(text.starts_with("<svg"), "{name}, {appearance}: not an SVG");
                let title = format!("Russ.MD app icon, {name}, {appearance}");
                assert!(
                    text.contains(&title),
                    "{name}, {appearance}: the file has another title"
                );
            }
        }
    }
}

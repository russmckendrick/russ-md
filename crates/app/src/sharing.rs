//! The system's Share menu, for notes as files.
//!
//! What it offers, such as AirDrop, Mail and Messages, is macOS's own and the user's to
//! arrange in System Settings. The app hands it the files and hears nothing more.

use std::path::PathBuf;

use gpui_kit::{App, Pixels, Point};

/// Opens the Share menu for these files, below `at` in the window in front.
///
/// A `driver` build only says what it would share: the menu belongs to the system, and the
/// driver could neither see it nor close it. With `RUSSMD_DRIVER_SHARE` set it is opened.
pub fn share(paths: Vec<PathBuf>, at: Point<Pixels>, cx: &mut App) {
    if cfg!(feature = "driver") && std::env::var_os("RUSSMD_DRIVER_SHARE").is_none() {
        for path in &paths {
            eprintln!("russmd: share: {} at {at:?}", path.display());
        }
        return;
    }
    // The menu runs a loop of its own, in which GPUI must be free to draw.
    cx.spawn(async move |_| native::share(&paths, f32::from(at.x).into(), f32::from(at.y).into()))
        .detach();
}

#[allow(unsafe_code)]
mod native {
    use std::cell::RefCell;
    use std::path::PathBuf;

    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{AllocAnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSSharingServicePicker};
    use objc2_foundation::{NSArray, NSPoint, NSRect, NSRectEdge, NSSize, NSURL};

    thread_local! {
        /// The menu that was opened last, kept while it may still be on screen.
        static PICKER: RefCell<Option<Retained<NSSharingServicePicker>>> =
            const { RefCell::new(None) };
    }

    pub(super) fn share(paths: &[PathBuf], x: f64, y: f64) {
        let Some(main) = MainThreadMarker::new() else {
            return;
        };
        let app = NSApplication::sharedApplication(main);
        let Some(view) = app.keyWindow().and_then(|window| window.contentView()) else {
            return;
        };
        let urls: Vec<Retained<AnyObject>> = paths
            .iter()
            .filter_map(NSURL::from_file_path)
            .map(|url| Retained::into_super(Retained::into_super(url)))
            .collect();
        if urls.is_empty() {
            return;
        }
        let items = NSArray::from_retained_slice(&urls);
        // SAFETY: the items are file addresses, which the picker takes.
        let picker = unsafe {
            NSSharingServicePicker::initWithItems(NSSharingServicePicker::alloc(), &items)
        };
        // The place is measured from the window's top left. AppKit measures up from the
        // bottom unless the view says otherwise.
        let (y, below) = if view.isFlipped() {
            (y, NSRectEdge::MaxY)
        } else {
            (view.bounds().size.height - y, NSRectEdge::MinY)
        };
        let at = NSRect::new(NSPoint::new(x - 1., y - 1.), NSSize::new(2., 2.));
        PICKER.with_borrow_mut(|held| *held = Some(picker.clone()));
        picker.showRelativeToRect_ofView_preferredEdge(at, &view, below);
    }
}

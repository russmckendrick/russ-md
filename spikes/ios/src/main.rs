//! Spike 6: can a GPUI Kit app on iOS open one of our notes, take typing and save it, and
//! keep hold of a folder outside the app?
//!
//! Usage: spikes/ios/build.sh, then install the bundle it names in a simulator; or, for an
//! iPhone, spikes/ios/device.sh, which opens a project to sign and run in Xcode.
//!
//! Throwaway code. Findings are in docs/development/spikes.md. The notes are samples, written
//! into the app's own Documents folder the first time it runs, until a folder is chosen.
//! Reading, titles, saving and watching are `russmd-core`'s, unchanged.

#[cfg(target_os = "ios")]
mod app;
#[cfg(target_os = "ios")]
mod folder;
#[cfg(target_os = "ios")]
mod report;

#[cfg(target_os = "ios")]
fn main() {
    app::run();
}

#[cfg(not(target_os = "ios"))]
fn main() {
    eprintln!("This spike is for iOS: build it with spikes/ios/build.sh.");
}

//! Spike 6: can a GPUI Kit app on iOS open one of our notes, take typing and save it?
//!
//! Usage: spikes/ios/build.sh, then install the bundle it names in a simulator.
//!
//! Throwaway code. Findings are in docs/development/spikes.md. The notes are samples, written
//! into the app's own Documents folder the first time it runs. Reading, titles and saving are
//! `russmd-core`'s, unchanged.

#[cfg(target_os = "ios")]
mod app;

#[cfg(target_os = "ios")]
fn main() {
    app::run();
}

#[cfg(not(target_os = "ios"))]
fn main() {
    eprintln!("This spike is for iOS: build it with spikes/ios/build.sh.");
}

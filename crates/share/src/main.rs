//! Russ.MD in the Share menu of other apps (the plan, section 3.17).
//!
//! It is an app extension: a program of its own inside the app's bundle, which macOS starts
//! when Russ.MD is chosen in a Share menu, and which has nothing of GPUI in it. `main` makes
//! the class that `packaging/Share-Info.plist` names and leaves the rest to Foundation.
//!
//! macOS runs an extension only in a sandbox, so this one cannot read or write the notes. It
//! shows what was shared in a small box, where it can be changed, and hands it to the app:
//!
//! - **Add to Today’s Note** leaves the words on a pasteboard of their own, and has the app
//!   collect them. The app saves them at once and says so in a notification
//!   (`crates/app/src/services.rs`).
//! - **Add a Link…**, for a web page, opens the app's box for one with the page in it.
//!
//! Both are done by opening one of the app's `russmd://` addresses. The app's entry in the
//! Services menu would take the words as well, but only while the app is running. macOS
//! closes an app's extensions as it starts the app, and with this one goes a service that has
//! not been answered yet. An address is macOS's to deliver, whatever happens to who opened it.
//!
//! What is made of what was shared is `core::share`, where it is tested.

// SAFETY: everything here is AppKit's and Foundation's own, called on the main thread, which
// `MainThreadOnly` and `MainThreadMarker` make sure of. The one thing that is called on
// another is said where it is.
#![allow(unsafe_code)]

mod views;

use std::ffi::{CString, c_char, c_int};

use objc2::ClassType;
use objc2_app_kit::{NSPasteboard, NSWorkspace, NSWorkspaceOpenConfiguration};
use objc2_foundation::{NSString, NSURL, NSUUID};
use russmd_core::address;

unsafe extern "C" {
    /// Foundation's own `main` for an extension.
    fn NSExtensionMain(count: c_int, arguments: *mut *mut c_char) -> c_int;
}

fn main() {
    // macOS looks for the class by its name, so it has to be there first.
    let _ = views::Controller::class();
    #[cfg(feature = "driver")]
    if views::picture::asked() {
        return;
    }
    let mut arguments: Vec<*mut c_char> = std::env::args()
        .map(|argument| CString::new(argument).unwrap_or_default().into_raw())
        .collect();
    let count = c_int::try_from(arguments.len()).unwrap_or(0);
    arguments.push(std::ptr::null_mut());
    std::process::exit(unsafe { NSExtensionMain(count, arguments.as_mut_ptr()) });
}

/// The address that has the app add `text` to today's note, with the words left where it
/// will look for them.
fn left_for_today(text: &str) -> Option<String> {
    let name = format!("{}{}", address::SHARED_BOARD, NSUUID::UUID().UUIDString());
    let board = NSPasteboard::pasteboardWithName(&NSString::from_str(&name));
    board.clearContents();
    board
        .setString_forType(
            &NSString::from_str(text),
            &NSString::from_str(address::SHARED_TYPE),
        )
        .then(|| address::to_shared(&name))
}

/// One of the app's own addresses, if there is an app on this Mac to open it.
fn reachable(address: &str) -> Option<objc2::rc::Retained<NSURL>> {
    let address = NSURL::URLWithString(&NSString::from_str(&trial::address(address)))?;
    NSWorkspace::sharedWorkspace()
        .URLForApplicationToOpenURL(&address)
        .map(|_| address)
}

/// Has macOS give the app an address. It comes to the front only if there is something in it
/// for the user to do.
fn open(address: &NSURL, in_front: bool) {
    let how = NSWorkspaceOpenConfiguration::configuration();
    how.setActivates(in_front);
    NSWorkspace::sharedWorkspace().openURL_configuration_completionHandler(address, &how, None);
}

/// A test app to hand things to in place of Russ.MD, so that trying the extension never
/// writes to anybody's notes. Its bundle names the scheme of the test app's addresses, and a
/// button to press by itself. Only a `driver` build looks.
mod trial {
    #[cfg(feature = "driver")]
    fn named(key: &str) -> Option<String> {
        use objc2_foundation::{NSBundle, NSString};
        NSBundle::mainBundle()
            .objectForInfoDictionaryKey(&NSString::from_str(key))?
            .downcast::<NSString>()
            .ok()
            .map(|value| value.to_string())
    }

    #[cfg(not(feature = "driver"))]
    fn named(_: &str) -> Option<String> {
        None
    }

    /// `add:`, `addLink:` or `cancel:`, once everything that was shared is in the box.
    pub fn press() -> Option<String> {
        named("TrialPress")
    }

    pub fn address(address: &str) -> String {
        match (named("TrialScheme"), address.split_once(':')) {
            (Some(scheme), Some((_, rest))) => format!("{scheme}:{rest}"),
            _ => address.to_owned(),
        }
    }
}

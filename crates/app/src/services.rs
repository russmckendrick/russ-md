//! What another app's menus send to today's note: the app's entry in the Services menu, which
//! adds the selected text, and what was shared with Russ.MD from the Share menu (the plan,
//! section 3.17).
//!
//! Unlike a `russmd://` address, which a web page can open, a service is only ever chosen by
//! the user, from a menu of macOS's own. So it writes to the note at once, as the capture
//! panel does when its button is pressed. The entry is in `packaging/Info.plist`, where macOS
//! reads it, and sends [`native`]'s object the message that is named there. macOS starts the
//! app for it if it is not running.
//!
//! The Share menu is the same, by another way. What answers there is an extension
//! (`crates/share`), which macOS closes as it starts the app. So the extension leaves the
//! words on a pasteboard of their own and opens an address that names it, which macOS keeps
//! until the app is ready ([`collect`]).
//!
//! A `driver` build is not in a bundle, so macOS sends it nothing. There the action
//! `AskDriverService` gives the object the words in `RUSSMD_DRIVER_SERVICE`, on a pasteboard
//! of its own, as macOS would.

use gpui_kit::App;
use russmd_core::{lang, text};

use crate::capture;
use crate::notices;

/// The tag of the notification that says that words were added. The next takes its place.
pub const TAG: &str = "added-to-today";

/// The most of what was added that its notification has, in characters. macOS shows two
/// lines or so.
const SHOWN: usize = 120;

/// Offers the service, and does what it is asked for from then on.
pub fn init(cx: &mut App) {
    let (sender, asked) = async_channel::unbounded();
    native::provide(sender);
    cx.spawn(async move |cx| {
        while let Ok(words) = asked.recv().await {
            cx.update(|cx| add(&words, cx));
        }
    })
    .detach();
}

/// Adds what the extension for the Share menu has left on this pasteboard. Nothing is there if
/// it has been collected already, or if the address did not come from the extension.
pub fn collect(board: &str, cx: &mut App) {
    if let Some(words) = native::collect(board) {
        add(&words, cx);
    }
}

/// Adds words from another app to today's note. The app stays where it is, behind the one
/// that the user is in, so a notification says that it was done. If it could not be, the
/// words are in the capture panel, with the reason.
fn add(words: &str, cx: &mut App) {
    let words = text::plain(words);
    let words = words.trim_matches('\n').trim_end().to_owned();
    if words.trim().is_empty() {
        return;
    }
    let added = capture::add_to_today(words.clone(), cx);
    cx.spawn(async move |cx| {
        let done = added.await;
        cx.update(|cx| match done {
            Ok(()) => {
                notices::post(
                    TAG,
                    lang::services::added_to_todays_note(),
                    said(&words),
                    &[],
                    cx,
                );
            }
            Err(problem) => capture::with_problem(words, problem, cx),
        });
    })
    .detach();
}

/// The beginning of what was added, on one line.
fn said(words: &str) -> String {
    let line = words.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= SHOWN {
        return line;
    }
    let kept: String = line.chars().take(SHOWN - 1).collect();
    format!("{}…", kept.trim_end())
}

/// Asks for the service as macOS would, with `words` selected.
#[cfg(feature = "driver")]
pub fn ask(words: &str) {
    native::ask(words);
}

/// SAFETY: AppKit calls the object on the main thread, with the pasteboard that the text is
/// on. Everything else here is AppKit's own, called from the main thread, which
/// `MainThreadMarker` makes sure of.
#[allow(unsafe_code)]
mod native {
    use std::cell::RefCell;

    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
    use objc2_app_kit::{NSApplication, NSPasteboard, NSPasteboardTypeString};
    use objc2_foundation::{NSObject, NSObjectProtocol, NSString};
    use russmd_core::address;

    pub(super) struct Ivars {
        asked: async_channel::Sender<String>,
    }

    define_class!(
        // SAFETY: `NSObject` asks nothing of its subclasses, and `Provider` has no `Drop`.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "RussMDServices"]
        #[ivars = Ivars]
        pub(super) struct Provider;

        impl Provider {
            /// `NSMessage` in `Info.plist` is `addToToday`.
            #[unsafe(method(addToToday:userData:error:))]
            fn add_to_today(
                &self,
                board: Option<&NSPasteboard>,
                _data: Option<&NSString>,
                _error: *mut *mut NSString,
            ) {
                // SAFETY: the name is a constant of AppKit's.
                let words = board.and_then(|board| {
                    board.stringForType(unsafe { NSPasteboardTypeString })
                });
                if let Some(words) = words {
                    let _ = self.ivars().asked.try_send(words.to_string());
                }
            }
        }

        unsafe impl NSObjectProtocol for Provider {}
    );

    impl Provider {
        pub(super) fn new(
            main: MainThreadMarker,
            asked: async_channel::Sender<String>,
        ) -> Retained<Self> {
            let this = Self::alloc(main).set_ivars(Ivars { asked });
            // SAFETY: `init` is `NSObject`'s, which takes no arguments and cannot fail.
            unsafe { msg_send![super(this), init] }
        }
    }

    thread_local! {
        /// AppKit does not keep the object itself.
        static PROVIDER: RefCell<Option<Retained<Provider>>> = const { RefCell::new(None) };
    }

    pub(super) fn provide(asked: async_channel::Sender<String>) {
        let Some(main) = MainThreadMarker::new() else {
            return;
        };
        let provider = Provider::new(main, asked);
        let object: &AnyObject = provider.as_ref();
        // SAFETY: the object answers the message in `Info.plist`.
        unsafe { NSApplication::sharedApplication(main).setServicesProvider(Some(object)) };
        PROVIDER.with_borrow_mut(|kept| *kept = Some(provider));
    }

    /// Takes what is on a pasteboard of the extension's, and the pasteboard with it.
    pub(super) fn collect(board: &str) -> Option<String> {
        let board = NSPasteboard::pasteboardWithName(&NSString::from_str(board));
        let words = board.stringForType(&NSString::from_str(address::SHARED_TYPE));
        board.clearContents();
        // SAFETY: the message takes nothing. The pasteboard is not used after it.
        let () = unsafe { msg_send![&*board, releaseGlobally] };
        words.map(|words| words.to_string())
    }

    /// Sends `provider` the message that macOS does, with `words` on a pasteboard of its own:
    /// the clipboard is the user's.
    #[cfg(feature = "driver")]
    fn send(provider: &AnyObject, words: &str) {
        let board = NSPasteboard::pasteboardWithUniqueName();
        board.clearContents();
        // SAFETY: the name is a constant of AppKit's.
        board.setString_forType(&NSString::from_str(words), unsafe {
            NSPasteboardTypeString
        });
        let nothing: *mut *mut NSString = std::ptr::null_mut();
        // SAFETY: the types are those of the method above.
        let () = unsafe {
            msg_send![
                provider,
                addToToday: &*board,
                userData: Option::<&NSString>::None,
                error: nothing
            ]
        };
    }

    #[cfg(feature = "driver")]
    pub(super) fn ask(words: &str) {
        let provider = MainThreadMarker::new()
            .and_then(|main| NSApplication::sharedApplication(main).servicesProvider());
        if let Some(provider) = provider {
            send(&provider, words);
        }
    }
}

#[cfg(test)]
#[allow(unsafe_code)]
mod tests {
    use super::*;

    const PLIST: &str = include_str!("../../../packaging/Info.plist");

    #[test]
    fn the_entry_in_the_bundle_is_the_one_that_is_answered() {
        let entry = PLIST
            .split("<key>NSServices</key>")
            .nth(1)
            .unwrap_or_default();
        let has = |key: &str, value: &str| {
            let after = entry.split(&format!("<key>{key}</key>")).nth(1);
            after.is_some_and(|after| after.trim_start().starts_with(value))
        };
        // `addToToday:userData:error:` is what the object has.
        assert!(has("NSMessage", "<string>addToToday</string>"));
        let name = lang::services::add_to_todays_note_in_russ_md();
        assert!(has("default", &format!("<string>{name}</string>")));
        // Without this one macOS leaves it out of the menu until the user looks for it in
        // System Settings.
        assert!(has("NSRequiredContext", "<dict/>"));
    }

    #[test]
    fn what_was_shared_is_collected_once_and_only_from_the_extension() {
        use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
        use objc2_foundation::NSString;
        use russmd_core::address;

        let put = |name: &str, kind: &NSString| {
            let board = NSPasteboard::pasteboardWithName(&NSString::from_str(name));
            board.clearContents();
            assert!(board.setString_forType(&NSString::from_str("Call Sam"), kind));
        };
        let name = format!("{}test-{}", address::SHARED_BOARD, std::process::id());
        put(&name, &NSString::from_str(address::SHARED_TYPE));
        assert_eq!(native::collect(&name).as_deref(), Some("Call Sam"));
        assert_eq!(native::collect(&name), None);
        // Words of a kind that any app could have put there.
        // SAFETY: the name is a constant of AppKit's.
        put(&name, unsafe { NSPasteboardTypeString });
        assert_eq!(native::collect(&name), None);
    }

    #[test]
    fn a_long_selection_is_said_by_its_beginning() {
        assert_eq!(said("One line\n\n  and more"), "One line and more");
        let long = said(&"word ".repeat(80));
        assert!(long.ends_with("word…") || long.ends_with("wor…"), "{long}");
        assert!(long.chars().count() <= SHOWN);
    }
}

//! The box: what was shared, in a field where it can be changed, and what to do with it.
//!
//! It is AppKit's own controls and colours, in the light or dark of the app it opens over,
//! and not the app's themes: it is a part of that app's window for as long as it is there.

use std::cell::{Cell, RefCell};
use std::mem::ManuallyDrop;

use block2::RcBlock;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyObject, NSObjectProtocol, Sel};
use objc2::{DefinedClass, MainThreadOnly, Message, define_class, msg_send, sel};
use objc2_app_kit::{
    NSBezelStyle, NSBorderType, NSButton, NSColor, NSEventModifierFlags, NSFont, NSScrollView,
    NSTextDelegate, NSTextField, NSTextView, NSTextViewDelegate, NSView, NSViewController,
};
use objc2_foundation::{
    NSArray, NSCocoaErrorDomain, NSData, NSError, NSExtensionItem, NSItemProvider, NSNotification,
    NSPoint, NSRect, NSSize, NSString, NSURL, NSUserCancelledError,
};
use russmd_core::lang;
use russmd_core::share::Shared;

const WIDTH: f64 = 440.;
const HEIGHT: f64 = 204.;
/// Round the edge of the box, and between a button and the next.
const EDGE: f64 = 20.;
const GAP: f64 = 8.;
const BUTTON: f64 = 28.;
/// The line that says what went wrong, between the field and the buttons.
const PROBLEM: f64 = 16.;

const ADDRESS: &str = "public.url";
const WORDS: &str = "public.plain-text";

#[derive(Default)]
pub struct Ivars {
    shared: RefCell<Shared>,
    /// What the box put in the field, so that what the user has typed since is not lost when
    /// another part arrives.
    shown: RefCell<String>,
    /// Parts that have been asked for and have not come.
    waiting: Cell<usize>,
    field: RefCell<Option<Retained<NSTextView>>>,
    problem: RefCell<Option<Retained<NSTextField>>>,
    /// Add to Today’s Note, Add a Link… and Cancel: from the right, as they are placed.
    buttons: RefCell<Vec<Retained<NSButton>>>,
}

define_class!(
    #[unsafe(super(NSViewController))]
    #[thread_kind = MainThreadOnly]
    // As NSExtensionPrincipalClass in packaging/Share-Info.plist.
    #[name = "RussMDShare"]
    #[ivars = Ivars]
    pub struct Controller;

    unsafe impl NSObjectProtocol for Controller {}

    impl Controller {
        #[unsafe(method_id(initWithNibName:bundle:))]
        fn init(
            this: Allocated<Self>,
            _: Option<&NSString>,
            _: Option<&AnyObject>,
        ) -> Retained<Self> {
            let this = this.set_ivars(Ivars::default());
            let none: *const AnyObject = std::ptr::null();
            unsafe { msg_send![super(this), initWithNibName: none, bundle: none] }
        }

        #[unsafe(method(loadView))]
        fn load_view(&self) {
            self.build();
        }

        #[unsafe(method(viewDidLoad))]
        fn view_did_load(&self) {
            self.read();
        }

        #[unsafe(method(viewDidAppear))]
        fn view_did_appear(&self) {
            let () = unsafe { msg_send![super(self), viewDidAppear] };
            if let (Some(window), Some(field)) = (self.view().window(), &*self.ivars().field.borrow())
            {
                window.makeFirstResponder(Some(field));
            }
        }

        #[unsafe(method(takeAddress:))]
        fn address_came(&self, address: &NSString) {
            self.take(|shared| shared.take_address(&address.to_string()));
        }

        #[unsafe(method(takeWords:))]
        fn words_came(&self, words: &NSString) {
            self.take(|shared| shared.take_words(&words.to_string()));
        }

        #[unsafe(method(add:))]
        fn add(&self, _: Option<&AnyObject>) {
            let typed = self.typed();
            if !typed.trim().is_empty() {
                self.hand_over(crate::left_for_today(&typed), false);
            }
        }

        #[unsafe(method(addLink:))]
        fn add_link(&self, _: Option<&AnyObject>) {
            let address = self.ivars().shared.borrow().to_links(&self.typed());
            self.hand_over(address, true);
        }

        #[unsafe(method(cancel:))]
        fn cancel(&self, _: Option<&AnyObject>) {
            self.leave();
        }
    }

    unsafe impl NSTextDelegate for Controller {
        #[unsafe(method(textDidChange:))]
        fn text_did_change(&self, _: &NSNotification) {
            self.refresh();
        }
    }

    unsafe impl NSTextViewDelegate for Controller {
        /// `esc` puts the box away. In a field of several lines AppKit has it finish a word.
        #[unsafe(method(textView:doCommandBySelector:))]
        fn command(&self, _: &NSTextView, command: Sel) -> bool {
            let leaves = command == sel!(cancelOperation:) || command == sel!(complete:);
            if leaves {
                self.leave();
            }
            leaves
        }
    }
);

impl Controller {
    fn build(&self) {
        let main = self.mtm();
        let frame = |x, y, w, h| NSRect::new(NSPoint::new(x, y), NSSize::new(w, h));
        let view = NSView::initWithFrame(NSView::alloc(main), frame(0., 0., WIDTH, HEIGHT));

        let below = EDGE + BUTTON + GAP + PROBLEM + GAP;
        let scroll = NSTextView::scrollableTextView(main);
        scroll.setFrame(frame(EDGE, below, WIDTH - 2. * EDGE, HEIGHT - below - EDGE));
        scroll.setBorderType(NSBorderType::BezelBorder);
        view.addSubview(&scroll);
        let field = field_of(&scroll);
        if let Some(field) = &field {
            field.setRichText(false);
            field.setAllowsUndo(true);
            field.setFont(Some(&NSFont::systemFontOfSize(13.)));
            field.setTextContainerInset(NSSize::new(4., 6.));
            // What is added is what is shown: a quotation mark in an address stays as it is.
            field.setAutomaticQuoteSubstitutionEnabled(false);
            field.setAutomaticDashSubstitutionEnabled(false);
            field.setDelegate(Some(objc2::runtime::ProtocolObject::from_ref(self)));
            let label = NSString::from_str(lang::share::what_will_be_added());
            let () = unsafe { msg_send![&**field, setAccessibilityLabel: &*label] };
        }

        let problem = NSTextField::labelWithString(&NSString::new(), main);
        problem.setFrame(frame(EDGE, EDGE + BUTTON + GAP, WIDTH - 2. * EDGE, PROBLEM));
        problem.setFont(Some(&NSFont::systemFontOfSize(11.)));
        problem.setTextColor(Some(&NSColor::systemRedColor()));
        view.addSubview(&problem);

        let target: &AnyObject = self.as_ref();
        let button = |title: &str, action: Sel| {
            let title = NSString::from_str(title);
            let button = unsafe {
                NSButton::buttonWithTitle_target_action(&title, Some(target), Some(action), main)
            };
            button.setBezelStyle(NSBezelStyle::Push);
            button.sizeToFit();
            let width = button.frame().size.width.max(80.);
            button.setFrame(frame(0., EDGE, width, BUTTON));
            view.addSubview(&button);
            button
        };
        let add = button(lang::share::add_to_todays_note(), sel!(add:));
        add.setKeyEquivalent(&NSString::from_str("\r"));
        add.setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
        add.setBezelColor(Some(&NSColor::controlAccentColor()));
        let link = button(lang::common::add_a_link(), sel!(addLink:));
        let cancel = button(lang::common::cancel(), sel!(cancel:));

        *self.ivars().field.borrow_mut() = field;
        *self.ivars().problem.borrow_mut() = Some(problem);
        *self.ivars().buttons.borrow_mut() = vec![add, link, cancel];
        self.setView(&view);
        self.setPreferredContentSize(NSSize::new(WIDTH, HEIGHT));
        self.refresh();
    }

    /// Asks for everything that was shared. Each part comes when it is ready.
    fn read(&self) {
        let Some(context) = self.extensionContext() else {
            return;
        };
        for item in context.inputItems().iter() {
            let Ok(item) = item.downcast::<NSExtensionItem>() else {
                continue;
            };
            {
                let mut shared = self.ivars().shared.borrow_mut();
                if let Some(title) = item.attributedTitle() {
                    shared.take_title(&title.string().to_string());
                }
                // Words on their own come this way, with no part to ask for.
                if let Some(words) = item.attributedContentText() {
                    shared.take_words(&words.string().to_string());
                }
            }
            for part in item.attachments().iter().flat_map(|parts| parts.iter()) {
                self.ask_for(&part);
            }
        }
        self.show();
    }

    fn ask_for(&self, part: &NSItemProvider) {
        let has = |kind| part.hasItemConformingToTypeIdentifier(&NSString::from_str(kind));
        let (kind, take) = if has(ADDRESS) {
            (ADDRESS, sel!(takeAddress:))
        } else if has(WORDS) {
            (WORDS, sel!(takeWords:))
        } else {
            return;
        };
        self.ivars().waiting.set(self.ivars().waiting.get() + 1);
        // The answer comes on a thread of its own, and a view controller must be let go on the
        // main one. So this hold on it is never let go: the program ends with the box.
        let to = ManuallyDrop::new(self.retain());
        let answer = RcBlock::new(move |value: *mut AnyObject, _: *mut NSError| {
            // SAFETY: Foundation gives an object that lives for the call, or null.
            let words = unsafe { value.as_ref() }.map(words_in).unwrap_or_default();
            // SAFETY: this message may be sent from any thread, and is what goes to the main
            // one. It keeps the words until they have been taken.
            let () = unsafe {
                msg_send![&**to, performSelectorOnMainThread: take, withObject: &*words, waitUntilDone: false]
            };
        });
        let none: *const AnyObject = std::ptr::null();
        let kind = NSString::from_str(kind);
        let () = unsafe {
            msg_send![part, loadItemForTypeIdentifier: &*kind, options: none, completionHandler: &*answer]
        };
    }

    /// Takes a part that was asked for.
    fn take(&self, part: impl FnOnce(&mut Shared)) {
        part(&mut self.ivars().shared.borrow_mut());
        let waiting = self.ivars().waiting.get();
        self.ivars().waiting.set(waiting.saturating_sub(1));
        self.show();
    }

    /// Puts what has arrived in the field, unless the user has begun to change it.
    fn show(&self) {
        let ivars = self.ivars();
        let text = ivars.shared.borrow().text();
        if self.typed() == *ivars.shown.borrow() {
            if let Some(field) = &*ivars.field.borrow() {
                field.setString(&NSString::from_str(&text));
            }
            *ivars.shown.borrow_mut() = text;
        }
        let nothing = ivars.waiting.get() == 0 && ivars.shared.borrow().text().is_empty();
        self.say(if nothing {
            lang::share::there_is_nothing_here_to_add()
        } else {
            ""
        });
        self.refresh();
        if ivars.waiting.get() == 0
            && let Some(press) = crate::trial::press()
        {
            for button in ivars.buttons.borrow().iter() {
                if button
                    .action()
                    .is_some_and(|action| action.name().to_bytes() == press.as_bytes())
                {
                    let () = unsafe {
                        msg_send![&**button, performSelector: sel!(performClick:), withObject: std::ptr::null::<AnyObject>(), afterDelay: 1.0f64]
                    };
                }
            }
        }
    }

    fn say(&self, problem: &str) {
        if let Some(label) = &*self.ivars().problem.borrow() {
            label.setStringValue(&NSString::from_str(problem));
        }
    }

    /// What can be done with what is in the field.
    fn refresh(&self) {
        let buttons = self.ivars().buttons.borrow();
        let [add, link, _] = buttons.as_slice() else {
            return;
        };
        add.setEnabled(!self.typed().trim().is_empty());
        link.setHidden(!self.ivars().shared.borrow().is_a_page());
        let mut right = WIDTH - EDGE;
        for button in buttons.iter().filter(|button| !button.isHidden()) {
            let width = button.frame().size.width;
            button.setFrameOrigin(NSPoint::new(right - width, EDGE));
            right -= width + GAP;
        }
    }

    fn typed(&self) -> String {
        let field = self.ivars().field.borrow();
        field
            .as_ref()
            .map(|field| field.string().to_string())
            .unwrap_or_default()
    }

    /// Closes the box with nothing done.
    fn leave(&self) {
        if let Some(context) = self.extensionContext() {
            let error = unsafe {
                NSError::errorWithDomain_code_userInfo(
                    NSCocoaErrorDomain,
                    NSUserCancelledError,
                    None,
                )
            };
            context.cancelRequestWithError(&error);
        }
    }

    /// Closes the box and gives the app an address. If there is no app to give it to, the box
    /// stays, with the words.
    fn hand_over(&self, address: Option<String>, in_front: bool) {
        let Some(address) = address.and_then(|address| crate::reachable(&address)) else {
            self.say(lang::share::russ_md_could_not_be_reached());
            return;
        };
        // The box is closed first, and the app is asked for at once. When the app has to be
        // started, macOS ends this program as it does so. Asked for later, from the
        // handler for when the box has gone or 0.4 s after, the app never heard of it. As it
        // is it always did, and the one cost is that the first share after the app has been
        // changed on the disk can be reported to the other app as having failed.
        if let Some(context) = self.extensionContext() {
            unsafe {
                context
                    .completeRequestReturningItems_completionHandler(Some(&NSArray::new()), None);
            }
        }
        crate::open(&address, in_front);
    }
}

fn field_of(scroll: &NSScrollView) -> Option<Retained<NSTextView>> {
    scroll.documentView()?.downcast::<NSTextView>().ok()
}

/// The words in a part. Safari gives an address as bytes, and others give it as an address.
fn words_in(value: &AnyObject) -> Retained<NSString> {
    if let Some(address) = value.downcast_ref::<NSURL>() {
        address.absoluteString().unwrap_or_default()
    } else if let Some(words) = value.downcast_ref::<NSString>() {
        words.into()
    } else if let Some(bytes) = value.downcast_ref::<NSData>() {
        NSString::from_str(&String::from_utf8_lossy(&bytes.to_vec()))
    } else {
        NSString::new()
    }
}

#[cfg(feature = "driver")]
pub mod picture;

#[cfg(test)]
mod tests {
    use super::*;

    const PLIST: &str = include_str!("../../../packaging/Share-Info.plist");

    /// macOS finds the class by the name in the bundle, and says nothing if there is none.
    #[test]
    fn the_class_in_the_bundle_is_this_one() {
        let named = PLIST
            .split("<key>NSExtensionPrincipalClass</key>")
            .nth(1)
            .unwrap_or_default()
            .trim_start();
        let name = <Controller as objc2::ClassType>::NAME;
        assert!(named.starts_with(&format!("<string>{name}</string>")));
    }

    #[test]
    fn an_address_that_comes_as_bytes_is_read() {
        let bytes = NSData::with_bytes("https://example.com/café".as_bytes());
        assert_eq!(words_in(&bytes).to_string(), "https://example.com/café");
        assert_eq!(
            words_in(&NSString::from_str("Call Sam")).to_string(),
            "Call Sam"
        );
        assert_eq!(words_in(&NSArray::<NSString>::new()).to_string(), "");
    }
}

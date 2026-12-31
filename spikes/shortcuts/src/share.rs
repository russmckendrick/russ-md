//! The Share extension of milestone 33b, in Rust alone: a principal class of its own and
//! Foundation's `NSExtensionMain`. It shows what was shared with two buttons, and Add tries
//! each way there might be of getting it to the app or into the notes, and logs what
//! happened to `log/share.log`, which its entitlements let it write to.
//!
//! Text with `AUTO` in it is added without a click, so that a script can try it.
//!
//! Throwaway code. Findings are in docs/development/spikes.md.

use std::cell::RefCell;
use std::ffi::{c_char, c_int};
use std::io::Write;
use std::path::Path;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol};
use objc2::{ClassType, DefinedClass, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSButton, NSPasteboard, NSPasteboardTypeString, NSTextField, NSView, NSViewController,
    NSWorkspace,
};
use objc2_foundation::{
    MainThreadMarker, NSArray, NSData, NSError, NSExtensionItem, NSItemProvider, NSPoint, NSRect,
    NSSize, NSString, NSURL, ns_string,
};

const DIR: &str = env!("SPIKE_DIR");

unsafe extern "C" {
    fn NSExtensionMain(argc: c_int, argv: *mut *mut c_char) -> c_int;
    fn NSPerformService(item: &NSString, board: &NSPasteboard) -> objc2::runtime::Bool;
}

fn log(what: &str) {
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(Path::new(DIR).join("log/share.log"));
    if let Ok(mut file) = file {
        let _ = writeln!(file, "{}: {what}", std::process::id());
    }
}

#[derive(Default)]
struct Ivars {
    words: RefCell<String>,
    label: RefCell<Option<Retained<NSTextField>>>,
}

define_class!(
    #[unsafe(super(NSViewController))]
    #[thread_kind = MainThreadOnly]
    #[name = "SpikeShareController"]
    #[ivars = Ivars]
    struct Controller;

    unsafe impl NSObjectProtocol for Controller {}

    impl Controller {
        #[unsafe(method_id(initWithNibName:bundle:))]
        fn init(this: objc2::rc::Allocated<Self>, _: Option<&NSString>, _: Option<&AnyObject>) -> Retained<Self> {
            let this = this.set_ivars(Ivars::default());
            let none: *const AnyObject = std::ptr::null();
            unsafe { msg_send![super(this), initWithNibName: none, bundle: none] }
        }

        #[unsafe(method(loadView))]
        fn load_view(&self) {
            log("load view");
            let main = self.mtm();
            let frame = |x, y, w, h| NSRect::new(NSPoint::new(x, y), NSSize::new(w, h));
            let view = NSView::initWithFrame(NSView::alloc(main), frame(0., 0., 380., 150.));
            let label = NSTextField::wrappingLabelWithString(ns_string!("Reading…"), main);
            label.setFrame(frame(20., 56., 340., 74.));
            view.addSubview(&label);
            let target: &AnyObject = self.as_ref();
            let button = |title: &NSString, action, x| {
                let button = unsafe {
                    NSButton::buttonWithTitle_target_action(title, Some(target), Some(action), main)
                };
                button.setFrame(frame(x, 14., 100., 30.));
                view.addSubview(&button);
            };
            button(ns_string!("Cancel"), sel!(cancel:), 160.);
            button(ns_string!("Add"), sel!(add:), 262.);
            *self.ivars().label.borrow_mut() = Some(label);
            self.setView(&view);
        }

        #[unsafe(method(viewDidLoad))]
        fn view_did_load(&self) {
            self.read();
        }

        #[unsafe(method(heard:))]
        fn heard(&self, words: &NSString) {
            self.take(words);
        }

        #[unsafe(method(add:))]
        fn add(&self, _: Option<&AnyObject>) {
            self.hand_over();
        }

        #[unsafe(method(cancel:))]
        fn cancel(&self, _: Option<&AnyObject>) {
            log("cancelled");
            self.done();
        }
    }
);

impl Controller {
    /// Shows what was shared, and goes on by itself if a script shared it.
    fn take(&self, words: &NSString) {
        log(&format!("shared: {words}"));
        *self.ivars().words.borrow_mut() = words.to_string();
        if let Some(label) = &*self.ivars().label.borrow() {
            label.setStringValue(words);
        }
        if words.to_string().contains("AUTO") {
            self.hand_over();
        }
    }

    /// Reads the text and the addresses that were shared.
    fn read(&self) {
        let Some(context) = self.extensionContext() else {
            return log("no context");
        };
        let items = context.inputItems();
        log(&format!("items: {}", items.count()));
        for item in items.iter() {
            let Ok(item) = item.downcast::<NSExtensionItem>() else {
                continue;
            };
            log(&format!(
                "titled {:?}, with the text {:?}",
                item.attributedTitle().map(|text| text.string().to_string()),
                item.attributedContentText()
                    .map(|text| text.string().to_string())
            ));
            // Words on their own come this way, with no attachment.
            let text = item.attributedContentText().map(|text| text.string());
            if let Some(text) = text.filter(|_| item.attachments().is_none_or(|all| all.is_empty()))
            {
                self.take(&text);
                continue;
            }
            for provider in item.attachments().iter().flat_map(|all| all.iter()) {
                let provider: Retained<NSItemProvider> = provider;
                let kinds = provider.registeredTypeIdentifiers();
                log(&format!("an attachment of {kinds:?}"));
                for kind in ["public.url", "public.plain-text"] {
                    let kind = NSString::from_str(kind);
                    if !provider.hasItemConformingToTypeIdentifier(&kind) {
                        continue;
                    }
                    let to: Retained<Controller> = unsafe {
                        Retained::retain(std::ptr::from_ref(self).cast_mut()).expect("self")
                    };
                    let to = MainOnly(to);
                    let told = RcBlock::new(move |value: *mut AnyObject, why: *mut NSError| {
                        let to = &to;
                        let Some(value) = (unsafe { value.as_ref() }) else {
                            return log(&format!("not read: {:?}", unsafe { why.as_ref() }));
                        };
                        let words: Retained<NSString> =
                            if let Some(url) = value.downcast_ref::<NSURL>() {
                                url.absoluteString().unwrap_or_default()
                            } else if let Some(text) = value.downcast_ref::<NSString>() {
                                text.into()
                            } else if let Some(bytes) = value.downcast_ref::<NSData>() {
                                // What Safari gives for an address.
                                NSString::from_str(&String::from_utf8_lossy(&bytes.to_vec()))
                            } else {
                                unsafe { msg_send![value, description] }
                            };
                        let () = unsafe {
                            msg_send![&*to.0, performSelectorOnMainThread: sel!(heard:), withObject: &*words, waitUntilDone: false]
                        };
                    });
                    let none: *const AnyObject = std::ptr::null();
                    let () = unsafe {
                        msg_send![&*provider, loadItemForTypeIdentifier: &*kind, options: none, completionHandler: &*told]
                    };
                    break;
                }
            }
        }
    }

    fn hand_over(&self) {
        try_each_way(&self.ivars().words.borrow());
        self.done();
    }

    fn done(&self) {
        if let Some(context) = self.extensionContext() {
            unsafe {
                context.completeRequestReturningItems_completionHandler(Some(&NSArray::new()), None)
            };
        }
    }
}

/// Tries every way of handing it over, and says how each went.
fn try_each_way(words: &str) {
    // 1. Straight into the notes folder, which nothing in the entitlements allows.
    let written = std::fs::write(Path::new(DIR).join("notes/From the extension.md"), &words);
    log(&format!(
        "a note written straight into the folder: {written:?}"
    ));
    // 2. The app's address, as a web page would open it.
    let encoded: String = words.bytes().map(|byte| format!("%{byte:02X}")).collect();
    let address = format!("russmd-spike://capture?text={encoded}");
    let url = NSURL::URLWithString(&NSString::from_str(&address)).expect("an address");
    log(&format!(
        "the address opened: {}",
        NSWorkspace::sharedWorkspace().openURL(&url)
    ));
    // 3. The app's own entry in the Services menu, which writes without asking.
    let board = NSPasteboard::pasteboardWithUniqueName();
    board.clearContents();
    board.setString_forType(&NSString::from_str(&words), unsafe {
        NSPasteboardTypeString
    });
    let served = unsafe { NSPerformService(ns_string!("Add to Spike’s Note"), &board) };
    log(&format!("the service performed: {}", served.as_bool()));
}

/// The controller, on its way back to the main thread. Nothing is asked of it anywhere else.
struct MainOnly(Retained<Controller>);
unsafe impl Send for MainOnly {}
unsafe impl Sync for MainOnly {}

fn main() {
    log("started");
    // In the same sandbox, without macOS having to start it as an extension.
    if std::env::args().nth(1).as_deref() == Some("--probe") {
        return try_each_way("From the sandbox & back");
    }
    // The class is made here, before macOS looks for it by the name in Info.plist.
    let _ = Controller::class();
    let _ = MainThreadMarker::new();
    let mut args: Vec<*mut c_char> = std::env::args()
        .map(|arg| std::ffi::CString::new(arg).unwrap_or_default().into_raw())
        .collect();
    let count = c_int::try_from(args.len()).unwrap_or(0);
    args.push(std::ptr::null_mut());
    std::process::exit(unsafe { NSExtensionMain(count, args.as_mut_ptr()) });
}

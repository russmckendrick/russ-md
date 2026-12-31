//! The box: what was shared, a field for a note about it, and what to do with them.
//!
//! It is laid out as the app's own box for a link is (section 7.14.1 of the design document):
//! the page is a card, the field is on a soft fill, and the buttons are under a line. Its
//! colours are macOS's and not a theme's, because it is a part of another app's window for as
//! long as it is there, and follows that app's light or dark. A sandboxed program cannot read
//! which theme Russ.MD is in.

use std::cell::{Cell, RefCell};
use std::mem::ManuallyDrop;

use block2::RcBlock;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyObject, NSObjectProtocol, Sel};
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send, sel,
};
use objc2_app_kit::{
    NSBezelStyle, NSBorderType, NSBox, NSBoxType, NSButton, NSColor, NSEventModifierFlags, NSFont,
    NSFontWeightSemibold, NSImage, NSImageView, NSLineBreakMode, NSScrollView, NSScrollerStyle,
    NSTextAlignment, NSTextDelegate, NSTextField, NSTextView, NSTextViewDelegate, NSTitlePosition,
    NSView, NSViewController,
};
use objc2_foundation::{
    NSArray, NSBundle, NSCocoaErrorDomain, NSData, NSDictionary, NSError, NSExtensionItem,
    NSExtensionJavaScriptPreprocessingResultsKey, NSItemProvider, NSNotification, NSPoint,
    NSPropertyListMutabilityOptions, NSPropertyListSerialization, NSRect, NSSize, NSString, NSURL,
    NSUserCancelledError,
};
use russmd_core::lang;
use russmd_core::share::Shared;

const WIDTH: f64 = 460.;
const HEIGHT: f64 = 298.;
/// Round the edge of the box, and between a button and the next.
const EDGE: f64 = 16.;
const GAP: f64 = 8.;
/// The line that says whose box it is, with the app's icon.
const HEAD: f64 = 22.;
/// The icon has a margin of its own, so it is drawn a little over the edge.
const ICON: f64 = 26.;
/// What is under it: the card and the field, or the field alone in the place of both, so that
/// the box is as tall whatever arrives and nothing moves when it does.
const BODY: f64 = EDGE + HEAD + 12.;
const CARD: f64 = 76.;
const TILE: f64 = CARD - 2. * 10.;
const LABEL: f64 = 16.;
const FIELD: f64 = 66.;
/// What is in the field, from its edge.
const INSIDE: f64 = 9.;
/// What AppKit leaves at each side of a label's words.
const INSET: f64 = 2.;
/// The line that says what went wrong, between the field and the line over the buttons.
const PROBLEM: f64 = 16.;
const BUTTON: f64 = 28.;
/// The buttons, and as much above them as below.
const FOOT: f64 = BUTTON + 2. * 10.;

const ADDRESS: &str = "public.url";
const WORDS: &str = "public.plain-text";
/// What packaging/SharePage.js returned.
const PAGE: &str = "com.apple.property-list";

#[derive(Default)]
pub struct Ivars {
    shared: RefCell<Shared>,
    /// What the box put in the field, so that what the user has typed since is not lost when
    /// another part arrives.
    shown: RefCell<String>,
    /// Parts that have been asked for and have not come.
    waiting: Cell<usize>,
    parts: RefCell<Option<Parts>>,
}

/// What is in the box and changes.
struct Parts {
    /// The card, and what is on it.
    card: [Retained<NSView>; 4],
    letter: Retained<NSTextField>,
    title: Retained<NSTextField>,
    address: Retained<NSTextField>,
    /// Over the field while there is a card above it.
    label: Retained<NSTextField>,
    fill: Retained<NSBox>,
    scroll: Retained<NSScrollView>,
    field: Retained<NSTextView>,
    /// What the field is for, while nothing is in it.
    hint: Retained<NSTextField>,
    problem: Retained<NSTextField>,
    add: Retained<NSButton>,
    link: Retained<NSButton>,
    cancel: Retained<NSButton>,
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
            if let (Some(window), Some(parts)) = (self.view().window(), &*self.ivars().parts.borrow())
            {
                window.makeFirstResponder(Some(&parts.field));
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

        #[unsafe(method(takePage:))]
        fn page_came(&self, page: &NSDictionary) {
            let said = |name| said(page, name);
            self.take(|shared| shared.take_page(&said("address"), &said("title"), &said("words")));
        }

        #[unsafe(method(add:))]
        fn add(&self, _: Option<&AnyObject>) {
            let text = self.ivars().shared.borrow().text(&self.typed());
            if !text.is_empty() {
                self.hand_over(crate::left_for_today(&text), false);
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
        let view = NSView::initWithFrame(NSView::alloc(main), from_top(0., 0., WIDTH, HEIGHT));

        let head = match icon() {
            Some(icon) => {
                let shown = NSImageView::imageViewWithImage(&icon, main);
                shown.setFrame(from_top(EDGE - 3., EDGE + (HEAD - ICON) / 2., ICON, ICON));
                unseen(&shown);
                view.addSubview(&shown);
                EDGE + ICON - 1.
            }
            None => EDGE - INSET,
        };
        let name = line(
            lang::share::add_to_russ_md(),
            13.,
            true,
            &NSColor::labelColor(),
            main,
        );
        name.setFrame(from_top(head, EDGE + 3., WIDTH - head - EDGE, HEAD - 4.));
        view.addSubview(&name);

        // The card.
        let white = panel(12., &NSColor::textBackgroundColor(), true, main);
        white.setFrame(from_top(EDGE, BODY, WIDTH - 2. * EDGE, CARD));
        let tile = panel(7., &NSColor::tertiarySystemFillColor(), false, main);
        tile.setFrame(from_top(EDGE + 10., BODY + 10., TILE, TILE));
        let letter = line("", 24., true, &NSColor::secondaryLabelColor(), main);
        letter.setAlignment(NSTextAlignment::Center);
        letter.setFrame(from_top(
            EDGE + 10.,
            BODY + 10. + (TILE - 30.) / 2.,
            TILE,
            30.,
        ));
        unseen(&letter);
        let beside = EDGE + 10. + TILE + 12.;
        let wide = WIDTH - EDGE - 12. - beside;
        let title = line("", 15., true, &NSColor::labelColor(), main);
        title.setFrame(from_top(beside, BODY + 10., wide, 20.));
        let address = line("", 12., false, &NSColor::secondaryLabelColor(), main);
        address.setLineBreakMode(NSLineBreakMode::ByWordWrapping);
        address.setMaximumNumberOfLines(2);
        if let Some(cell) = address.cell() {
            cell.setTruncatesLastVisibleLine(true);
        }
        address.setFrame(from_top(beside, BODY + 33., wide, 32.));
        let words: Retained<NSView> =
            NSView::initWithFrame(NSView::alloc(main), from_top(0., 0., WIDTH, HEIGHT));
        for part in [&letter, &title, &address] {
            words.addSubview(part);
        }

        // The field, on its fill. The scroll view draws nothing of its own.
        let label = line(
            lang::links::your_note(),
            12.,
            true,
            &NSColor::secondaryLabelColor(),
            main,
        );
        let fill = panel(8., &NSColor::tertiarySystemFillColor(), false, main);
        let hint = line(
            lang::links::why_you_kept_it(),
            13.,
            false,
            &NSColor::tertiaryLabelColor(),
            main,
        );
        unseen(&hint);
        let scroll = NSTextView::scrollableTextView(main);
        scroll.setBorderType(NSBorderType::NoBorder);
        scroll.setDrawsBackground(false);
        scroll.setScrollerStyle(NSScrollerStyle::Overlay);
        scroll.setAutohidesScrollers(true);
        let Some(field) = field_of(&scroll) else {
            self.setView(&view);
            return;
        };
        field.setDrawsBackground(false);
        field.setRichText(false);
        field.setAllowsUndo(true);
        field.setFont(Some(&NSFont::systemFontOfSize(13.)));
        field.setTextColor(Some(&NSColor::labelColor()));
        field.setTextContainerInset(NSSize::new(0., INSIDE - 2.));
        // What is added is what is shown: a quotation mark in an address stays as it is.
        field.setAutomaticQuoteSubstitutionEnabled(false);
        field.setAutomaticDashSubstitutionEnabled(false);
        field.setDelegate(Some(objc2::runtime::ProtocolObject::from_ref(self)));

        let problem = line("", 11., false, &NSColor::systemRedColor(), main);
        problem.setFrame(from_top(
            EDGE - INSET,
            HEIGHT - FOOT - PROBLEM - 4.,
            WIDTH - 2. * EDGE,
            PROBLEM,
        ));

        let rule = panel(0., &NSColor::separatorColor(), false, main);
        rule.setFrame(from_top(0., HEIGHT - FOOT, WIDTH, 1.));

        view.addSubview(&white);
        view.addSubview(&tile);
        view.addSubview(&words);
        view.addSubview(&label);
        view.addSubview(&fill);
        view.addSubview(&hint);
        view.addSubview(&scroll);
        view.addSubview(&problem);
        view.addSubview(&rule);

        let target: &AnyObject = self.as_ref();
        let button = |title: &str, action: Sel| {
            let title = NSString::from_str(title);
            let button = unsafe {
                NSButton::buttonWithTitle_target_action(&title, Some(target), Some(action), main)
            };
            button.setBezelStyle(NSBezelStyle::Push);
            button.sizeToFit();
            let width = button.frame().size.width.max(76.);
            button.setFrame(from_top(0., HEIGHT - FOOT + 10., width, BUTTON));
            view.addSubview(&button);
            button
        };
        let add = button(lang::share::add_to_todays_note(), sel!(add:));
        add.setKeyEquivalent(&NSString::from_str("\r"));
        add.setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
        add.setBezelColor(Some(&NSColor::controlAccentColor()));
        let link = button(lang::common::add_a_link(), sel!(addLink:));
        let cancel = button(lang::common::cancel(), sel!(cancel:));

        *self.ivars().parts.borrow_mut() = Some(Parts {
            card: [
                white.into_super(),
                tile.into_super(),
                words,
                label.retain().into_super().into_super(),
            ],
            letter,
            title,
            address,
            label,
            fill,
            scroll,
            field,
            hint,
            problem,
            add,
            link,
            cancel,
        });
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
            #[cfg(feature = "driver")]
            picture::tell(&format!("an item: {item:?}"));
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
                #[cfg(feature = "driver")]
                picture::tell(&format!("a part: {:?}", part.registeredTypeIdentifiers()));
                self.ask_for(&part);
            }
        }
        self.show();
    }

    fn ask_for(&self, part: &NSItemProvider) {
        let has = |kind| part.hasItemConformingToTypeIdentifier(&NSString::from_str(kind));
        // What a page says of itself, which can come in the same part as its address.
        if has(PAGE) {
            self.ask_for_kind(part, PAGE, sel!(takePage:), |value| said_in(value).into());
        }
        if has(ADDRESS) {
            self.ask_for_kind(part, ADDRESS, sel!(takeAddress:), |value| {
                words_in(value).into()
            });
        } else if has(WORDS) {
            self.ask_for_kind(part, WORDS, sel!(takeWords:), |value| {
                words_in(value).into()
            });
        }
    }

    /// Asks for one kind of what is in a part, to be read by `read` and given to `take`.
    fn ask_for_kind(
        &self,
        part: &NSItemProvider,
        kind: &str,
        take: Sel,
        read: fn(Option<&AnyObject>) -> Retained<AnyObject>,
    ) {
        self.ivars().waiting.set(self.ivars().waiting.get() + 1);
        // The answer comes on a thread of its own, and a view controller must be let go on the
        // main one. So this hold on it is never let go: the program ends with the box.
        let to = ManuallyDrop::new(self.retain());
        let answer = RcBlock::new(move |value: *mut AnyObject, _: *mut NSError| {
            // SAFETY: Foundation gives an object that lives for the call, or null.
            let read = read(unsafe { value.as_ref() });
            // SAFETY: this message may be sent from any thread, and is what goes to the main
            // one. It keeps what was read until that has been taken.
            let () = unsafe {
                msg_send![&**to, performSelectorOnMainThread: take, withObject: &*read, waitUntilDone: false]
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
        #[cfg(feature = "driver")]
        picture::tell(&format!("so far: {:?}", self.ivars().shared.borrow()));
        let waiting = self.ivars().waiting.get();
        self.ivars().waiting.set(waiting.saturating_sub(1));
        self.show();
    }

    /// Shows what has arrived. What the user has begun to change in the field stays.
    fn show(&self) {
        let ivars = self.ivars();
        let words = ivars.shared.borrow().words();
        if self.typed() == *ivars.shown.borrow() {
            if let Some(parts) = &*ivars.parts.borrow() {
                parts.field.setString(&NSString::from_str(&words));
            }
            *ivars.shown.borrow_mut() = words;
        }
        let nothing =
            ivars.waiting.get() == 0 && ivars.shared.borrow().text(&self.typed()).is_empty();
        self.say(if nothing {
            lang::share::there_is_nothing_here_to_add()
        } else {
            ""
        });
        self.refresh();
        if ivars.waiting.get() == 0
            && let Some(press) = crate::trial::press()
        {
            #[cfg(feature = "driver")]
            picture::leave(&self.view());
            let parts = ivars.parts.borrow();
            for button in parts
                .iter()
                .flat_map(|parts| [&parts.add, &parts.link, &parts.cancel])
            {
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
        if let Some(parts) = &*self.ivars().parts.borrow() {
            parts.problem.setStringValue(&NSString::from_str(problem));
        }
    }

    /// Puts everything where it goes for what there is: the card and a note about the page, or
    /// the words that were shared.
    fn refresh(&self) {
        let parts = self.ivars().parts.borrow();
        let Some(parts) = &*parts else {
            return;
        };
        let shared = self.ivars().shared.borrow();
        let typed = parts.field.string().to_string();
        let page = shared.page();
        for part in &parts.card {
            part.setHidden(page.is_none());
        }
        let (top, height) = match &page {
            Some(page) => {
                let put = |label: &NSTextField, words: &str| {
                    label.setStringValue(&NSString::from_str(words));
                };
                put(&parts.letter, &page.letter);
                put(&parts.title, &page.title);
                put(&parts.address, &page.shown);
                let whole = NSString::from_str(page.address);
                parts.title.setToolTip(Some(&whole));
                parts.address.setToolTip(Some(&whole));
                parts.label.setFrame(from_top(
                    EDGE - INSET,
                    BODY + CARD + 12.,
                    WIDTH - 2. * EDGE,
                    LABEL,
                ));
                (BODY + CARD + 12. + LABEL + 5., FIELD)
            }
            None => (BODY, CARD + 12. + LABEL + 5. + FIELD),
        };
        let wide = WIDTH - 2. * EDGE;
        parts.fill.setFrame(from_top(EDGE, top, wide, height));
        parts.scroll.setFrame(from_top(
            EDGE + INSIDE - 5.,
            top,
            wide - INSIDE + 5.,
            height,
        ));
        parts.hint.setFrame(from_top(
            EDGE + INSIDE - 2.,
            top + INSIDE - 2.,
            wide - 2. * INSIDE,
            18.,
        ));
        parts.hint.setHidden(page.is_none() || !typed.is_empty());
        let label = NSString::from_str(if page.is_some() {
            lang::links::your_note()
        } else {
            lang::share::what_will_be_added()
        });
        let () = unsafe { msg_send![&*parts.field, setAccessibilityLabel: &*label] };

        parts.add.setEnabled(!shared.text(&typed).is_empty());
        parts.link.setHidden(page.is_none());
        let mut right = WIDTH - EDGE;
        for button in [&parts.add, &parts.link, &parts.cancel] {
            if !button.isHidden() {
                let frame = button.frame();
                button.setFrameOrigin(NSPoint::new(right - frame.size.width, frame.origin.y));
                right -= frame.size.width + GAP;
            }
        }
    }

    fn typed(&self) -> String {
        let parts = self.ivars().parts.borrow();
        parts
            .as_ref()
            .map(|parts| parts.field.string().to_string())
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

/// A place in the box, measured from its top left as the design is. AppKit measures from the
/// bottom.
fn from_top(left: f64, top: f64, width: f64, height: f64) -> NSRect {
    NSRect::new(
        NSPoint::new(left, HEIGHT - top - height),
        NSSize::new(width, height),
    )
}

/// One line of text that is only read.
fn line(
    words: &str,
    size: f64,
    strong: bool,
    colour: &NSColor,
    main: MainThreadMarker,
) -> Retained<NSTextField> {
    let label = NSTextField::labelWithString(&NSString::from_str(words), main);
    // SAFETY: the weight is a constant of AppKit's.
    let font = if strong {
        NSFont::systemFontOfSize_weight(size, unsafe { NSFontWeightSemibold })
    } else {
        NSFont::systemFontOfSize(size)
    };
    label.setFont(Some(&font));
    label.setTextColor(Some(colour));
    label.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    label
}

/// A filled shape with round corners. `NSBox` draws its colours again when light turns to dark.
fn panel(radius: f64, fill: &NSColor, edged: bool, main: MainThreadMarker) -> Retained<NSBox> {
    let panel = NSBox::initWithFrame(NSBox::alloc(main), NSRect::ZERO);
    panel.setBoxType(NSBoxType::Custom);
    panel.setTitlePosition(NSTitlePosition::NoTitle);
    panel.setCornerRadius(radius);
    panel.setFillColor(fill);
    panel.setBorderWidth(if edged { 1. } else { 0. });
    panel.setBorderColor(&NSColor::separatorColor());
    unseen(&panel);
    panel
}

/// Leaves a view out of what VoiceOver reads: a decoration, or words that are said elsewhere.
fn unseen(view: &NSView) {
    let () = unsafe { msg_send![view, setAccessibilityElement: false] };
}

/// The app's icon, which `scripts/bundle.sh` puts in the extension's own bundle.
fn icon() -> Option<Retained<NSImage>> {
    #[cfg(feature = "driver")]
    if let Some(file) = picture::icon() {
        return NSImage::initWithContentsOfFile(NSImage::alloc(), &NSString::from_str(&file));
    }
    let file = NSBundle::mainBundle().pathForResource_ofType(
        Some(&NSString::from_str("Icon")),
        Some(&NSString::from_str("png")),
    )?;
    NSImage::initWithContentsOfFile(NSImage::alloc(), &file)
}

fn field_of(scroll: &NSScrollView) -> Option<Retained<NSTextView>> {
    scroll.documentView()?.downcast::<NSTextView>().ok()
}

/// The words in a part. Safari gives an address as bytes, and others give it as an address.
fn words_in(value: Option<&AnyObject>) -> Retained<NSString> {
    let Some(value) = value else {
        return NSString::new();
    };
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

/// What packaging/SharePage.js returned, or nothing. It comes inside a dictionary of
/// Foundation's, and that as itself or as bytes, as an address does.
fn said_in(value: Option<&AnyObject>) -> Retained<NSDictionary> {
    let read = value.and_then(|value| {
        value
            .downcast_ref::<NSDictionary>()
            .map(Message::retain)
            .or_else(|| {
                let bytes = value.downcast_ref::<NSData>()?;
                // SAFETY: the format is not asked for.
                unsafe {
                    NSPropertyListSerialization::propertyListWithData_options_format_error(
                        bytes,
                        NSPropertyListMutabilityOptions::Immutable,
                        std::ptr::null_mut(),
                    )
                }
                .ok()?
                .downcast::<NSDictionary>()
                .ok()
            })
    });
    // SAFETY: the name is a constant of Foundation's.
    let inside = unsafe { NSExtensionJavaScriptPreprocessingResultsKey };
    read.and_then(|read| read.objectForKey(inside?)?.downcast::<NSDictionary>().ok())
        .unwrap_or_default()
}

/// One of the things that the page said.
fn said(of: &NSDictionary, name: &str) -> String {
    of.objectForKey(&NSString::from_str(name))
        .and_then(|value| value.downcast::<NSString>().ok())
        .map(|value| value.to_string())
        .unwrap_or_default()
}

#[cfg(feature = "driver")]
pub mod picture;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use objc2_foundation::NSPropertyListFormat;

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
        assert_eq!(
            words_in(Some(&bytes)).to_string(),
            "https://example.com/café"
        );
        let words = NSString::from_str("Call Sam");
        assert_eq!(words_in(Some(&words)).to_string(), "Call Sam");
        let other = NSArray::<NSString>::new();
        assert_eq!(words_in(Some(&other)).to_string(), "");
        assert_eq!(words_in(None).to_string(), "");
    }

    /// As Safari gives it: the results inside a dictionary of their own.
    #[test]
    fn what_a_page_says_is_read_as_itself_and_as_bytes() {
        let results = NSDictionary::from_slices(
            &[&*NSString::from_str("title")],
            &[&*NSString::from_str("Café & bar")],
        );
        let inside = unsafe { NSExtensionJavaScriptPreprocessingResultsKey }.unwrap();
        let whole = NSDictionary::from_slices(&[inside], &[&*results]);
        let bytes = unsafe {
            NSPropertyListSerialization::dataWithPropertyList_format_options_error(
                &whole,
                NSPropertyListFormat::BinaryFormat_v1_0,
                0,
            )
        }
        .unwrap();
        for value in [AsRef::<AnyObject>::as_ref(&*whole), (*bytes).as_ref()] {
            let read = said_in(Some(value));
            assert_eq!(said(&read, "title"), "Café & bar");
            assert_eq!(said(&read, "words"), "");
        }
        assert_eq!(said(&said_in(None), "title"), "");
    }

    #[test]
    fn the_script_in_the_bundle_is_the_one_that_is_named() {
        let script = include_str!("../../../packaging/SharePage.js");
        assert!(PLIST.contains(
            "<key>NSExtensionJavaScriptPreprocessingFile</key>\n            <string>SharePage</string>"
        ));
        assert!(script.contains("var ExtensionPreprocessingJS = {"));
        for name in ["address:", "title:", "words:"] {
            assert!(script.contains(name), "{name}");
        }
    }
}

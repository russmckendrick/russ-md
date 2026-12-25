//! What macOS knows and GPUI does not report.

use objc2::MainThreadMarker;
#[cfg(feature = "driver")]
use objc2_app_kit::NSApplication;
use objc2_app_kit::NSWorkspace;
use objc2_app_kit::{NSEvent, NSScreen};
use objc2_foundation::{NSNumber, NSPoint, NSRect, ns_string};

/// Whether Reduce Transparency is on (System Settings → Accessibility → Display). With it
/// on the window's glass is solid, whatever the glass setting says (the design document,
/// section 10).
pub fn reduce_transparency() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceTransparency()
}

/// Whether Increase Contrast is on (System Settings → Accessibility → Display). With it
/// on, hairlines and tints are stronger and secondary text is the text colour (the design
/// document, section 10).
pub fn increase_contrast() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast()
}

/// Whether Reduce Motion is on (System Settings → Accessibility → Motion). With it on,
/// slides and scales become short plain fades (the design document, section 9).
pub fn reduce_motion() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

/// The number of the display the pointer is on, as macOS counts them.
pub fn pointer_display() -> Option<u32> {
    let screens = NSScreen::screens(MainThreadMarker::new()?);
    let frames: Vec<NSRect> = screens.iter().map(|screen| screen.frame()).collect();
    let screen = screens.objectAtIndex(holding(NSEvent::mouseLocation(), &frames)?);
    screen
        .deviceDescription()
        .objectForKey(ns_string!("NSScreenNumber"))
        .and_then(|number| number.downcast::<NSNumber>().ok())
        .map(|number| number.unsignedIntValue())
}

/// Which of the frames a point is in. AppKit measures up, and gives a pointer pushed against
/// the top of a screen the frame's own height, so that edge is in it and the bottom is not.
fn holding(point: NSPoint, frames: &[NSRect]) -> Option<usize> {
    frames.iter().position(|frame| {
        let (left, bottom) = (frame.origin.x, frame.origin.y);
        point.x >= left
            && point.x < left + frame.size.width
            && point.y > bottom
            && point.y <= bottom + frame.size.height
    })
}

/// Prints where macOS has each window's three buttons, in points from the window's top
/// left, as the driver's screenshots measure. The driver's pictures are of what the app
/// draws and so leave the buttons out; this says where they are, to be set beside what
/// is drawn there. It is the app reading its own windows, so no permission is needed.
/// Driver builds only.
#[cfg(feature = "driver")]
pub fn print_window_buttons() {
    use objc2_app_kit::NSWindowButton;

    let Some(main) = MainThreadMarker::new() else {
        return;
    };
    let windows = NSApplication::sharedApplication(main).windows();
    for index in 0..windows.count() {
        let window = windows.objectAtIndex(index);
        let title = window.title().to_string();
        let height = window.frame().size.height;
        for (name, button) in [
            ("close", NSWindowButton::CloseButton),
            ("minimise", NSWindowButton::MiniaturizeButton),
            ("zoom", NSWindowButton::ZoomButton),
        ] {
            let Some(button) = window.standardWindowButton(button) else {
                continue;
            };
            // The button's frame in the window, which measures from the bottom left.
            let frame = button.convertRect_toView(button.bounds(), None);
            eprintln!(
                "russmd: window buttons: {title:?} {name}: x {:.1} to {:.1}, y {:.1} to {:.1}{}",
                frame.origin.x,
                frame.origin.x + frame.size.width,
                height - frame.origin.y - frame.size.height,
                height - frame.origin.y,
                if button.isHiddenOrHasHiddenAncestor() {
                    " (hidden)"
                } else {
                    ""
                },
            );
        }
    }
}

/// What macOS sends a text view while text is composed, as a script: a Pinyin input
/// method composing two characters and committing them, a dead key, and the accent menu
/// that a held key opens. Driver builds only.
#[cfg(feature = "driver")]
#[derive(Clone, Copy)]
pub enum Composing {
    /// `setMarkedText:selectedRange:replacementRange:` with the caret this many UTF-16
    /// units into the text and no range named.
    Mark(&'static str, usize),
    /// `insertText:replacementRange:` with no range named.
    Insert(&'static str),
    /// `insertText:replacementRange:` over the one unit before the caret.
    InsertOverLast(&'static str),
    /// `firstRectForCharacterRange:actualRange:` for what is marked, then
    /// `characterIndexForPoint:` at the middle of the rectangle it gave.
    Where,
}

#[cfg(feature = "driver")]
pub const COMPOSING: [Composing; 12] = [
    Composing::Mark("n", 1),
    Composing::Mark("ni", 2),
    Composing::Mark("ni h", 4),
    Composing::Mark("ni hao", 6),
    Composing::Where,
    Composing::Insert("你好"),
    Composing::Mark("´", 1),
    Composing::Where,
    Composing::Insert("é"),
    Composing::Insert("e"),
    Composing::InsertOverLast("è"),
    Composing::Where,
];

/// Sends one step of [`COMPOSING`] to the view that has the keyboard in the window
/// called `title`, by the messages of `NSTextInputClient`, which are what an input method
/// reaches a text view through, and prints what the view then says of itself. It is the
/// app messaging its own view: no input source is switched and no setting is touched.
#[cfg(feature = "driver")]
#[allow(unsafe_code)]
pub fn compose_step(title: &str, step: Composing) {
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObjectProtocol};
    use objc2::{msg_send, sel};
    use objc2_foundation::{NSAttributedString, NSPoint, NSRange, NSRect, NSString};

    const NOT_FOUND: usize = isize::MAX as usize;
    let nowhere = NSRange::new(NOT_FOUND, 0);
    let said = |range: NSRange| {
        if range.location == NOT_FOUND {
            "none".to_owned()
        } else {
            format!("{}+{}", range.location, range.length)
        }
    };

    let Some(main) = MainThreadMarker::new() else {
        return;
    };
    let windows = NSApplication::sharedApplication(main).windows();
    let window = (0..windows.count())
        .map(|index| windows.objectAtIndex(index))
        .find(|window| window.title().to_string() == title);
    let Some(view) = window.and_then(|window| window.firstResponder()) else {
        eprintln!("russmd: compose: no window called {title:?} has a view with the keyboard");
        return;
    };
    if !view.respondsToSelector(sel!(setMarkedText:selectedRange:replacementRange:)) {
        eprintln!("russmd: compose: the view with the keyboard takes no composed text");
        return;
    }
    let view: &AnyObject = &view;

    // SAFETY: each message is one of `NSTextInputClient`, which the view has just said
    // it answers, sent on the main thread with the argument and return types AppKit
    // declares for it. The strings and the out-pointer outlive the calls.
    let what = unsafe {
        match step {
            Composing::Mark(text, caret) => {
                let string = NSString::from_str(text);
                let _: () = msg_send![
                    view,
                    setMarkedText: &*string,
                    selectedRange: NSRange::new(caret, 0),
                    replacementRange: nowhere,
                ];
                format!("marked {text:?}")
            }
            Composing::Insert(text) => {
                let string = NSString::from_str(text);
                let _: () = msg_send![view, insertText: &*string, replacementRange: nowhere];
                format!("inserted {text:?}")
            }
            Composing::InsertOverLast(text) => {
                let selected: NSRange = msg_send![view, selectedRange];
                let over = NSRange::new(selected.location.saturating_sub(1), 1);
                let string = NSString::from_str(text);
                let _: () = msg_send![view, insertText: &*string, replacementRange: over];
                format!("inserted {text:?} over {}", said(over))
            }
            Composing::Where => {
                let marked: NSRange = msg_send![view, markedRange];
                let selected: NSRange = msg_send![view, selectedRange];
                let asked = if marked.location == NOT_FOUND {
                    selected
                } else {
                    marked
                };
                let mut actual = nowhere;
                let rect: NSRect = msg_send![
                    view,
                    firstRectForCharacterRange: asked,
                    actualRange: &mut actual as *mut NSRange,
                ];
                let middle = NSPoint::new(
                    rect.origin.x + rect.size.width / 2.,
                    rect.origin.y + rect.size.height / 2.,
                );
                let index: usize = msg_send![view, characterIndexForPoint: middle];
                format!(
                    "asked where {} is: on the screen at x {:.0} y {:.0}, {:.0} by {:.0}; \
                     the character at its middle is {index}",
                    said(asked),
                    rect.origin.x,
                    rect.origin.y,
                    rect.size.width,
                    rect.size.height,
                )
            }
        }
    };
    // SAFETY: as above.
    let (marked, selected, text) = unsafe {
        let marked: NSRange = msg_send![view, markedRange];
        let selected: NSRange = msg_send![view, selectedRange];
        let mut actual = nowhere;
        let all: Option<Retained<NSAttributedString>> = msg_send![
            view,
            attributedSubstringForProposedRange: NSRange::new(0, 100_000),
            actualRange: &mut actual as *mut NSRange,
        ];
        (
            marked,
            selected,
            all.map(|all| all.string().to_string()).unwrap_or_default(),
        )
    };
    eprintln!(
        "russmd: compose: {what}. marked {}, selected {}, text {text:?}",
        said(marked),
        said(selected),
    );
}

/// Lets an assistive client that asks the application for its focused element reach the
/// focused text field, as a writing tool such as LanguageTool does first (the plan,
/// section 5.8, gap 4).
///
/// GPUI's view is the window's first responder but not an accessibility element, so
/// AppKit answers that question with the window itself, and AccessKit, which answers for
/// the view, is never asked. This gives GPUI's window and panel classes an
/// `accessibilityFocusedUIElement` that asks the content view first, and gives AppKit's
/// own answer when the view has none. Called once, at launch, after GPUI has made the two
/// classes; a class that is not there is reported and left alone.
#[allow(unsafe_code)]
pub fn forward_window_focus() {
    use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
    use objc2::{ClassType, msg_send, sel};
    use objc2_app_kit::{NSPanel, NSWindow};

    /// The element AccessKit has focused in the window's content view, or null.
    unsafe fn focused_in_view(window: &AnyObject) -> *mut AnyObject {
        let view: *mut AnyObject = unsafe { msg_send![window, contentView] };
        match unsafe { view.as_ref() } {
            Some(view) => unsafe { msg_send![view, accessibilityFocusedUIElement] },
            None => std::ptr::null_mut(),
        }
    }
    unsafe extern "C-unwind" fn window_focused(this: &AnyObject, _cmd: Sel) -> *mut AnyObject {
        let element = unsafe { focused_in_view(this) };
        if !element.is_null() {
            return element;
        }
        unsafe {
            msg_send![
                super(this, NSWindow::class()),
                accessibilityFocusedUIElement
            ]
        }
    }
    unsafe extern "C-unwind" fn panel_focused(this: &AnyObject, _cmd: Sel) -> *mut AnyObject {
        let element = unsafe { focused_in_view(this) };
        if !element.is_null() {
            return element;
        }
        unsafe { msg_send![super(this, NSPanel::class()), accessibilityFocusedUIElement] }
    }
    type Focused = unsafe extern "C-unwind" fn(&AnyObject, Sel) -> *mut AnyObject;

    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        for (name, focused) in [
            (c"GPUIWindow", window_focused as Focused),
            (c"GPUIPanel", panel_focused as Focused),
        ] {
            let Some(class) = AnyClass::get(name) else {
                eprintln!(
                    "russmd: accessibility: GPUI has no {} class, so writing tools may not reach its text",
                    name.to_string_lossy()
                );
                continue;
            };
            // The method takes the receiver and the selector and returns an object, which
            // is what the type encoding "@@:" says.
            let imp: Imp = unsafe { std::mem::transmute::<Focused, Imp>(focused) };
            let added = unsafe {
                objc2::ffi::class_addMethod(
                    class as *const AnyClass as *mut AnyClass,
                    sel!(accessibilityFocusedUIElement),
                    imp,
                    c"@@:".as_ptr(),
                )
            };
            if !added.as_bool() {
                eprintln!(
                    "russmd: accessibility: {} already answers for its focused element; left as it is",
                    name.to_string_lossy()
                );
            }
        }
    });
}

/// Asks each of the app's windows for its accessibility children, which is the first
/// thing an assistive program asks, and then the application for its focused element,
/// which is what a writing tool asks next. It is the app asking its own windows, so no
/// system setting is touched and no permission is needed. Driver builds only.
#[cfg(feature = "driver")]
#[allow(unsafe_code)]
pub fn wake_accessibility() {
    use objc2::runtime::AnyObject;
    use objc2_app_kit::NSAccessibility;

    let Some(main) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(main);
    let focused: Option<objc2::rc::Retained<AnyObject>> =
        unsafe { objc2::msg_send![&*app, accessibilityFocusedUIElement] };
    let role = focused.as_deref().and_then(|element| {
        let role: Option<objc2::rc::Retained<objc2_foundation::NSString>> =
            unsafe { objc2::msg_send![element, accessibilityRole] };
        role.map(|role| role.to_string())
    });
    eprintln!(
        "russmd: accessibility: the app's focused element is {}",
        role.as_deref().unwrap_or("none")
    );
    let windows = app.windows();
    for index in 0..windows.count() {
        let window = windows.objectAtIndex(index);
        if let Some(view) = window.contentView() {
            let children = view
                .accessibilityChildren()
                .map_or(0, |children| children.count());
            eprintln!(
                "russmd: accessibility: asked the window {:?}, which has {children} children",
                window.title().to_string()
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use objc2_foundation::{NSPoint, NSRect, NSSize};

    use super::holding;

    #[test]
    fn a_point_is_on_one_screen_at_most() {
        let frame = |x: f64, y: f64, width: f64, height: f64| {
            NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
        };
        // A laptop, a larger screen to its left and one above it.
        let screens = [
            frame(0., 0., 1512., 982.),
            frame(-2560., -200., 2560., 1440.),
            frame(0., 982., 1920., 1080.),
        ];
        let on = |x: f64, y: f64| holding(NSPoint::new(x, y), &screens);
        assert_eq!(on(700., 500.), Some(0));
        assert_eq!(on(-1., 500.), Some(1));
        assert_eq!(on(0., 982.), Some(0));
        assert_eq!(on(10., 983.), Some(2));
        assert_eq!(on(1600., 500.), None);
    }
}

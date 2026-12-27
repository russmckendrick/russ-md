//! The app's icon in the menu bar (the plan, decision 27 and section 3.3; the design
//! document, section 7.8).
//!
//! A click on it opens the quick entry box under it. A right click, or a click with `⌃`
//! held, shows a short menu. It is also the sign that the app is still running when its
//! window is closed. A setting hides it.
//!
//! GPUI has no status item, so this is AppKit's `NSStatusItem`, made directly. AppKit
//! reports a click by sending a message to an Objective-C object, so there is one small
//! object here to receive it. It does nothing itself: it passes what happened through a
//! channel to a GPUI task, which sends the same named action a menu item or a key would.

use gpui_kit::{Action, App, Global};
use russmd_core::lang;

use crate::actions::{BringUpToday, OpenSettings, Quit, ShowMainWindow, ToggleCapture};
use crate::session::Session;

/// Where the icon is, for placing the quick entry box under it. Lengths are in points on
/// the display the icon is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    /// The display, as macOS numbers it.
    pub display: Option<u32>,
    /// From the display's left edge to the middle of the icon.
    pub middle: f32,
    /// From the display's top edge to the bottom of the menu bar.
    pub below: f32,
    /// The display's width.
    pub width: f32,
}

/// How far below the menu bar the box's top edge is, and how close to the display's
/// edge it may come (the design document, section 7.8).
const GAP: f32 = 6.;
const MARGIN: f32 = 8.;

impl Anchor {
    /// The top left corner of a box `width` wide placed under the icon: centred on it,
    /// and moved as far as it must be to stay on the display.
    pub fn origin(&self, width: f32) -> (f32, f32) {
        let furthest = (self.width - width - MARGIN).max(MARGIN);
        let left = (self.middle - width / 2.).clamp(MARGIN, furthest);
        (left, self.below + GAP)
    }
}

/// One line of the icon's menu: a label and the named action it sends, or a separator.
pub type MenuLine = Option<(&'static str, Box<dyn Action>)>;

/// The menu a right click shows (the plan, section 3.3). Each entry is one of the app's
/// named actions.
pub fn menu() -> Vec<MenuLine> {
    vec![
        Some((lang::menus::open_russ_md(), Box::new(ShowMainWindow))),
        Some((lang::menus::todays_note(), Box::new(BringUpToday))),
        Some((lang::common::quick_capture(), Box::new(ToggleCapture))),
        None,
        Some((lang::common::settings(), Box::new(OpenSettings))),
        None,
        Some((lang::common::quit_russ_md(), Box::new(Quit))),
    ]
}

/// What the icon reports.
#[derive(Clone, Copy, Debug)]
enum Told {
    /// A plain click.
    Clicked,
    /// The menu's entry with this number, counting every line of [`menu`].
    Picked(usize),
}

/// Whether the icon is in the menu bar now.
#[derive(Default)]
struct StatusItem {
    shown: bool,
    told: Option<async_channel::Sender<Told>>,
}

impl Global for StatusItem {}

/// Puts the icon in the menu bar if the setting asks for it, and keeps it in step with
/// the setting. Called once, when the app starts.
pub fn init(cx: &mut App) {
    let (told, heard) = async_channel::unbounded();
    cx.set_global(StatusItem {
        shown: false,
        told: Some(told),
    });
    cx.spawn(async move |cx| {
        while let Ok(told) = heard.recv().await {
            cx.update(|cx| match told {
                Told::Clicked => cx.dispatch_action(&crate::actions::ToggleQuickEntry),
                Told::Picked(line) => {
                    if let Some(Some((_, action))) = menu().get(line) {
                        cx.dispatch_action(action.as_ref());
                    }
                }
            });
        }
    })
    .detach();
    apply(cx);
    cx.observe_global::<Session>(apply).detach();
}

/// Shows or hides the icon as the setting says.
fn apply(cx: &mut App) {
    let wanted = Session::global(cx).settings.menu_bar_icon;
    let state = cx.default_global::<StatusItem>();
    if state.shown == wanted {
        return;
    }
    let Some(told) = state.told.clone() else {
        return;
    };
    state.shown = native::set_shown(wanted, told);
}

/// Where the icon is now. `None` when it is hidden or macOS has not placed it.
pub fn anchor() -> Option<Anchor> {
    native::anchor()
}

/// For builds with the test driver, which cannot click in the menu bar: presses the icon
/// as a click would, through the same Objective-C object. Says whether there was an icon
/// to press.
#[cfg(feature = "driver")]
pub fn press() -> bool {
    native::press()
}

/// The path data of the mark, from the drawing itself (`assets/brand/mark.svg`; the
/// design document, section 14.2): each `d` attribute in the file, in order.
fn mark_paths(svg: &str) -> Vec<&str> {
    svg.split(" d=\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .collect()
}

/// The mark's drawing, and the side of the square it is drawn in.
const MARK: &str = include_str!("../../../assets/brand/mark.svg");
const MARK_SIDE: f64 = 512.;
/// The icon's size in the menu bar, in points.
const ICON_SIDE: f64 = 18.;

/// Everything that talks to AppKit. It runs on the main thread only, which is where
/// GPUI calls it from and where AppKit sends its messages.
#[allow(unsafe_code)]
mod native {
    use std::cell::RefCell;

    use block2::RcBlock;
    use kurbo::{BezPath, PathEl, Point};
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool};
    use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
    use objc2_app_kit::{
        NSApplication, NSBezierPath, NSColor, NSEventMask, NSEventModifierFlags, NSEventType,
        NSImage, NSMenu, NSMenuItem, NSStatusBar, NSStatusItem, NSVariableStatusItemLength,
        NSWindingRule,
    };
    use objc2_foundation::{
        NSNumber, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString, ns_string,
    };

    use super::{Anchor, ICON_SIDE, MARK, MARK_SIDE, Told, mark_paths};

    struct Ivars {
        told: async_channel::Sender<Told>,
    }

    define_class!(
        // SAFETY: `NSObject` asks nothing of its subclasses, and `Target` has no `Drop`.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "RussMDStatusItemTarget"]
        #[ivars = Ivars]
        struct Target;

        impl Target {
            /// The icon was clicked, with either button.
            #[unsafe(method(clicked:))]
            fn clicked(&self, _sender: Option<&AnyObject>) {
                let mtm = self.mtm();
                if wants_menu(mtm) {
                    show_menu(mtm);
                } else {
                    let _ = self.ivars().told.try_send(Told::Clicked);
                }
            }

            /// An entry of the menu was chosen. Its tag is its line in [`menu`].
            #[unsafe(method(picked:))]
            fn picked(&self, sender: Option<&NSMenuItem>) {
                if let Some(line) = sender.and_then(|item| usize::try_from(item.tag()).ok()) {
                    let _ = self.ivars().told.try_send(Told::Picked(line));
                }
            }
        }

        unsafe impl NSObjectProtocol for Target {}
    );

    impl Target {
        fn new(mtm: MainThreadMarker, told: async_channel::Sender<Told>) -> Retained<Self> {
            let this = Self::alloc(mtm).set_ivars(Ivars { told });
            // SAFETY: `init` is `NSObject`'s, which takes no arguments and cannot fail.
            unsafe { msg_send![super(this), init] }
        }
    }

    /// The icon while it is in the menu bar. The menu and the object that hears the
    /// clicks are kept alive with it.
    struct Shown {
        item: Retained<NSStatusItem>,
        menu: Retained<NSMenu>,
        _target: Retained<Target>,
    }

    thread_local! {
        static SHOWN: RefCell<Option<Shown>> = const { RefCell::new(None) };
    }

    /// Adds the icon to the menu bar or takes it away, and says whether it is there now.
    pub fn set_shown(shown: bool, told: async_channel::Sender<Told>) -> bool {
        let Some(mtm) = MainThreadMarker::new() else {
            return false;
        };
        let bar = NSStatusBar::systemStatusBar();
        if !shown {
            if let Some(was) = SHOWN.with(|slot| slot.borrow_mut().take()) {
                bar.removeStatusItem(&was.item);
            }
            return false;
        }
        if SHOWN.with(|slot| slot.borrow().is_some()) {
            return true;
        }

        let target = Target::new(mtm, told);
        let item = bar.statusItemWithLength(NSVariableStatusItemLength);
        let Some(button) = item.button(mtm) else {
            bar.removeStatusItem(&item);
            return false;
        };
        button.setImage(Some(&mark()));
        button.setToolTip(Some(ns_string!("Russ.MD")));
        // SAFETY: the target outlives the button, being kept beside the item, and
        // `clicked:` takes the one argument an action is sent with.
        unsafe {
            button.setTarget(Some(&target));
            button.setAction(Some(sel!(clicked:)));
        }
        // On the press, as a menu bar icon answers, and a right click is reported like a
        // left one; `clicked:` tells them apart.
        button.sendActionOn(NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown);

        let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Russ.MD"));
        for (line, entry) in super::menu().into_iter().enumerate() {
            let Some((label, _)) = entry else {
                menu.addItem(&NSMenuItem::separatorItem(mtm));
                continue;
            };
            // SAFETY: `picked:` takes the one argument an action is sent with, and the
            // target is kept for as long as the menu.
            let entry = unsafe {
                let entry = NSMenuItem::initWithTitle_action_keyEquivalent(
                    NSMenuItem::alloc(mtm),
                    &NSString::from_str(label),
                    Some(sel!(picked:)),
                    ns_string!(""),
                );
                entry.setTarget(Some(&target));
                entry
            };
            entry.setTag(isize::try_from(line).unwrap_or_default());
            menu.addItem(&entry);
        }

        SHOWN.with(|slot| {
            *slot.borrow_mut() = Some(Shown {
                item,
                menu,
                _target: target,
            });
        });
        true
    }

    /// Whether the click that is being handled asks for the menu: a right click, or a
    /// click with `⌃` held.
    fn wants_menu(mtm: MainThreadMarker) -> bool {
        let Some(event) = NSApplication::sharedApplication(mtm).currentEvent() else {
            return false;
        };
        event.r#type() == NSEventType::RightMouseDown
            || event
                .modifierFlags()
                .contains(NSEventModifierFlags::Control)
    }

    /// Shows the menu under the icon. A status item with a menu shows it on any click, so
    /// the menu is given to the item only for as long as it is open.
    fn show_menu(mtm: MainThreadMarker) {
        let Some((item, menu)) = SHOWN.with(|slot| {
            slot.borrow()
                .as_ref()
                .map(|shown| (shown.item.clone(), shown.menu.clone()))
        }) else {
            return;
        };
        let Some(button) = item.button(mtm) else {
            return;
        };
        item.setMenu(Some(&menu));
        // SAFETY: the sender may be nil, and the button is alive: the item holds it.
        unsafe { button.performClick(None) };
        item.setMenu(None);
    }

    /// Sends the button its own action, as a click does.
    #[cfg(feature = "driver")]
    pub fn press() -> bool {
        let Some(mtm) = MainThreadMarker::new() else {
            return false;
        };
        let Some(button) = SHOWN
            .with(|slot| slot.borrow().as_ref().map(|shown| shown.item.clone()))
            .and_then(|item| item.button(mtm))
        else {
            return false;
        };
        // SAFETY: the sender may be nil, and the button is alive: the item holds it.
        unsafe { button.performClick(None) };
        true
    }

    /// Where the icon is, on the display it is on.
    pub fn anchor() -> Option<Anchor> {
        let mtm = MainThreadMarker::new()?;
        let item = SHOWN.with(|slot| slot.borrow().as_ref().map(|shown| shown.item.clone()))?;
        let window = item.button(mtm)?.window()?;
        let screen = window.screen()?;
        let icon = window.frame();
        let display = screen.frame();
        let number = screen
            .deviceDescription()
            .objectForKey(ns_string!("NSScreenNumber"))
            .and_then(|number| number.downcast::<NSNumber>().ok())
            .map(|number| number.unsignedIntValue());
        // AppKit measures up from the bottom; the box is placed down from the top.
        Some(Anchor {
            display: number,
            middle: (icon.origin.x + icon.size.width / 2. - display.origin.x) as f32,
            below: (display.origin.y + display.size.height - icon.origin.y) as f32,
            width: display.size.width as f32,
        })
    }

    /// The mark as a template image: macOS draws it in the menu bar's own colour, light
    /// or dark, and reverses it while the icon is pressed.
    fn mark() -> Retained<NSImage> {
        let paths: Vec<BezPath> = mark_paths(MARK)
            .into_iter()
            .filter_map(|data| BezPath::from_svg(data).ok())
            .collect();
        let draw = RcBlock::new(move |_: NSRect| -> Bool {
            let scale = ICON_SIDE / MARK_SIDE;
            let at = |point: Point| NSPoint::new(point.x * scale, point.y * scale);
            NSColor::blackColor().setFill();
            for path in &paths {
                let outline = NSBezierPath::bezierPath();
                // Even-odd, as the drawing's file says, so that a contour inside
                // another would cut it out.
                outline.setWindingRule(NSWindingRule::EvenOdd);
                let mut last = Point::ZERO;
                for element in path.elements() {
                    match *element {
                        PathEl::MoveTo(to) => {
                            outline.moveToPoint(at(to));
                            last = to;
                        }
                        PathEl::LineTo(to) => {
                            outline.lineToPoint(at(to));
                            last = to;
                        }
                        PathEl::QuadTo(control, to) => {
                            // The same curve with two control points.
                            let first = last + (control - last) * (2. / 3.);
                            let second = to + (control - to) * (2. / 3.);
                            outline.curveToPoint_controlPoint1_controlPoint2(
                                at(to),
                                at(first),
                                at(second),
                            );
                            last = to;
                        }
                        PathEl::CurveTo(first, second, to) => {
                            outline.curveToPoint_controlPoint1_controlPoint2(
                                at(to),
                                at(first),
                                at(second),
                            );
                            last = to;
                        }
                        PathEl::ClosePath => outline.closePath(),
                    }
                }
                outline.fill();
            }
            Bool::YES
        });
        // Flipped, so that the drawing's coordinates run down the page as its file's do.
        let image = NSImage::imageWithSize_flipped_drawingHandler(
            NSSize::new(ICON_SIDE, ICON_SIDE),
            true,
            &draw,
        );
        image.setTemplate(true);
        image
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn icon_at(middle: f32) -> Anchor {
        Anchor {
            display: Some(1),
            middle,
            below: 25.,
            width: 1440.,
        }
    }

    #[test]
    fn the_box_is_centred_under_the_icon() {
        assert_eq!(icon_at(900.).origin(420.), (690., 31.));
    }

    #[test]
    fn the_box_stays_on_the_display() {
        // An icon near the right edge, which is where menu bar icons are.
        assert_eq!(icon_at(1400.).origin(420.), (1012., 31.));
        assert_eq!(icon_at(20.).origin(420.), (8., 31.));
        // A display narrower than the box: the box starts at the margin.
        let narrow = Anchor {
            width: 400.,
            ..icon_at(200.)
        };
        assert_eq!(narrow.origin(420.), (8., 31.));
    }

    #[test]
    fn the_mark_is_the_drawing_in_the_brand_folder() {
        let paths = mark_paths(MARK);
        // The notebook's outline, its band and its ribbon.
        assert_eq!(paths.len(), 3);
        for data in paths {
            let parsed = kurbo::BezPath::from_svg(data);
            assert!(parsed.is_ok(), "the path could not be read: {data}");
            if let Ok(path) = parsed {
                use kurbo::Shape;
                let bounds = path.bounding_box();
                assert!(bounds.x0 >= 0. && bounds.y0 >= 0.);
                assert!(bounds.x1 <= MARK_SIDE && bounds.y1 <= MARK_SIDE);
            }
        }
    }

    #[test]
    fn every_menu_entry_has_a_label_and_the_menu_ends_with_quit() {
        let menu = menu();
        assert!(menu.iter().flatten().all(|(label, _)| !label.is_empty()));
        assert_eq!(
            menu.last()
                .and_then(|line| line.as_ref())
                .map(|line| line.0),
            Some("Quit Russ.MD")
        );
        // No separator first, last or doubled.
        assert!(menu.first().is_some_and(Option::is_some));
        assert!(
            !menu
                .windows(2)
                .any(|pair| pair[0].is_none() && pair[1].is_none())
        );
    }
}

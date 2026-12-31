//! Milestone 33b: do actions for Shortcuts, and a Share extension, work in an app like ours,
//! built by a script and with no Xcode project?
//!
//! A GPUI window with the Swift of `swift/Intents.swift` linked into it. What the actions do is
//! done here, by `russmd-core`, in a folder of sample notes under `target/`. Everything that
//! happens is a line in `log/app.log` beside it.
//!
//! Throwaway code. Findings are in docs/development/spikes.md.

use std::ffi::{CStr, CString, c_char};
use std::io::Write;
use std::path::{Path, PathBuf};

use block2::RcBlock;
use gpui_kit::{
    App, AppContext, Context, FontWeight, Global, IntoElement, ParentElement, Render, Styled,
    Window, WindowOptions, div, px, rgb,
};
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSApplication, NSPasteboard, NSPasteboardTypeString};
use objc2_foundation::{
    NSNotification, NSNotificationCenter, NSObject, NSObjectProtocol, NSString, ns_string,
};
use russmd_core::{daily, dates, library};

const DIR: &str = env!("SPIKE_DIR");

fn notes() -> PathBuf {
    Path::new(DIR).join("notes")
}

fn log(what: &str) {
    let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(Path::new(DIR).join("log/app.log"))
    else {
        return;
    };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let now = now.unwrap_or_default();
    let main = if MainThreadMarker::new().is_some() {
        "main"
    } else {
        "other"
    };
    let _ = writeln!(
        file,
        "{}.{:03} {} {main}: {what}",
        now.as_secs() % 86400,
        now.subsec_millis(),
        std::process::id()
    );
}

unsafe extern "C" {
    /// In `swift/Intents.swift`.
    fn spike_try_actions();
}

// ----- What Swift asks for ---------------------------------------------------------------------

fn told(text: impl Into<Vec<u8>>) -> *mut c_char {
    CString::new(text).map_or(std::ptr::null_mut(), CString::into_raw)
}

/// # Safety
/// `text` is a C string.
unsafe fn heard(text: *const c_char) -> String {
    unsafe { CStr::from_ptr(text) }
        .to_string_lossy()
        .into_owned()
}

/// # Safety
/// `text` is a C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn spike_add_to_today(text: *const c_char) -> *mut c_char {
    let text = unsafe { heard(text) };
    log(&format!("asked to add {text:?}"));
    match add(&text) {
        Ok(note) => told(note),
        Err(why) => {
            log(&format!("not added: {why}"));
            std::ptr::null_mut()
        }
    }
}

fn add(text: &str) -> Result<String, String> {
    let when = dates::Clock::default().now();
    let days = daily::Days::from("Daily");
    let added = daily::capture(&notes(), days, when, text).map_err(|why| why.to_string())?;
    log(&format!("added: {added:?}"));
    Ok(daily::rel("Daily", dates::today()).display().to_string())
}

#[unsafe(no_mangle)]
pub extern "C" fn spike_notes() -> *mut c_char {
    log("asked for the notes");
    let Ok(library) = library::scan(
        &notes(),
        library::Places {
            daily: "Daily",
            links: "Links",
            templates: "Templates",
        },
    ) else {
        return std::ptr::null_mut();
    };
    let rows = library
        .notes
        .iter()
        .map(|note| format!("{}\t{}", note.rel.display(), note.title));
    told(rows.collect::<Vec<_>>().join("\n"))
}

/// # Safety
/// `rel` is a C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn spike_read(rel: *const c_char) -> *mut c_char {
    let rel = unsafe { heard(rel) };
    log(&format!("asked to read {rel:?}"));
    std::fs::read_to_string(notes().join(rel)).map_or(std::ptr::null_mut(), told)
}

/// # Safety
/// `rel` is a C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn spike_open(rel: *const c_char) {
    log(&format!("asked to open {:?}", unsafe { heard(rel) }));
}

/// # Safety
/// `text` came from one of the functions above.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn spike_free(text: *mut c_char) {
    drop(unsafe { CString::from_raw(text) });
}

// ----- The service, as the app has it ----------------------------------------------------------

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SpikeServices"]
    struct Provider;

    impl Provider {
        #[unsafe(method(addToToday:userData:error:))]
        fn add_to_today(&self, board: Option<&NSPasteboard>, _: Option<&NSString>, _: *mut *mut NSString) {
            let words = board.and_then(|board| board.stringForType(unsafe { NSPasteboardTypeString }));
            log(&format!("the service was asked to add {words:?}"));
            if let Some(Err(why)) = words.map(|words| add(&words.to_string())) {
                log(&format!("not added: {why}"));
            }
        }
    }

    unsafe impl NSObjectProtocol for Provider {}
);

// ----- The window ------------------------------------------------------------------------------

struct Held(#[allow(dead_code)] objc2::rc::Retained<Provider>);
impl Global for Held {}

/// Shows today's sample note and what has happened, for whoever is trying it by hand.
struct Page;

impl Page {
    fn new(cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(500))
                    .await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        })
        .detach();
        Page
    }
}

/// The last `count` lines of a file under the test's folder, without its blank ones.
fn last_lines(path: PathBuf, count: usize) -> Vec<String> {
    let text = std::fs::read_to_string(Path::new(DIR).join(path)).unwrap_or_default();
    let lines: Vec<_> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let from = lines.len().saturating_sub(count);
    lines[from..]
        .iter()
        .map(|line| line.chars().take(110).collect())
        .collect()
}

fn part(title: &'static str, lines: Vec<String>) -> impl IntoElement {
    let lines = if lines.is_empty() {
        vec!["Nothing yet".to_owned()]
    } else {
        lines
    };
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .text_size(px(15.))
                .font_weight(FontWeight::BOLD)
                .child(title),
        )
        .children(
            lines
                .into_iter()
                .map(|line| div().text_size(px(13.)).child(line)),
        )
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let today = Path::new("notes").join(daily::rel("Daily", dates::today()));
        div()
            .size_full()
            .p(px(28.))
            .pt(px(44.))
            .flex()
            .flex_col()
            .gap(px(20.))
            .bg(rgb(0xffffff))
            .text_color(rgb(0x1d1d1f))
            .child(
                div()
                    .text_size(px(20.))
                    .child("Russ.MD Spike: a test app with sample notes of its own"),
            )
            .child(part("Today’s sample note", last_lines(today, 10)))
            .child(part(
                "What the app was asked",
                last_lines("log/app.log".into(), 8),
            ))
            .child(part(
                "What the Share extension did",
                last_lines("log/share.log".into(), 8),
            ))
    }
}

/// What the real extension (`crates/share`) leaves for the app, when it is tried with this one.
fn collect(url: &str) {
    let Some((_, board)) = url.split_once("shared?on=") else {
        return;
    };
    let board = NSPasteboard::pasteboardWithName(&NSString::from_str(board));
    let words = board.stringForType(ns_string!("md.russ.RussMD.shared"));
    log(&format!("collected {words:?}"));
    if let Some(words) = words {
        let _ = add(&words.to_string());
    }
    board.clearContents();
}

/// How the app was started, which is what decides whether it should show a window.
fn watch_launch() {
    let told = RcBlock::new(|note: std::ptr::NonNull<NSNotification>| {
        let note = unsafe { note.as_ref() };
        log(&format!(
            "did finish launching: {:?}",
            note.userInfo().map(|info| info.description().to_string())
        ));
        let main = MainThreadMarker::new().expect("the main thread");
        let app = NSApplication::sharedApplication(main);
        log(&format!(
            "active: {}, policy: {:?}",
            app.isActive(),
            app.activationPolicy()
        ));
    });
    let kept = unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(ns_string!("NSApplicationDidFinishLaunchingNotification")),
            None,
            None,
            &told,
        )
    };
    std::mem::forget(kept);
}

fn main() {
    log(&format!(
        "started: {:?}",
        std::env::args().skip(1).collect::<Vec<_>>()
    ));
    watch_launch();
    let application = gpui_kit::application();
    application.on_open_urls(|urls| {
        log(&format!("asked to open the address {urls:?}"));
        urls.iter().for_each(|url| collect(url));
    });
    application.run(|cx: &mut App| {
        gpui_kit::init(cx);
        let main = MainThreadMarker::new().expect("the main thread");
        let provider: objc2::rc::Retained<Provider> =
            unsafe { msg_send![Provider::alloc(main), init] };
        let object: &AnyObject = provider.as_ref();
        unsafe { NSApplication::sharedApplication(main).setServicesProvider(Some(object)) };
        cx.set_global(Held(provider));
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(Page::new)).detach();
        log("window asked for");
        if std::env::args().any(|arg| arg == "--try-actions") {
            unsafe { spike_try_actions() };
        }
    });
}

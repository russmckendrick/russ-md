//! PDF export: the exported page, printed to a file by the system's own web view (the
//! plan, section 5.1).
//!
//! `core::export` writes the note as a web page. Here that page is loaded into a
//! `WKWebView` that is never put on screen, and WebKit is asked to print it to a PDF
//! file. Printing, and not WebKit's "make a PDF of this view", is what cuts the note
//! into pages of the paper's size; the other gives one page as tall as the note.
//!
//! WebKit paints nothing in a printed page's margins, so the page's own style sheet
//! prints it with no background, and `core::paper` then gives every page the theme's
//! paper colour from edge to edge. The page's style sheet also sets the scale it is
//! printed at, so none is set here.
//!
//! For a file nothing is shown: no print panel and no progress panel. Print… (`⌘P`) goes
//! the same way to paper, and there the system's panel is what asks how. Nothing is fetched either:
//! the page carries its images and its diagrams, its own policy forbids it everything
//! else, and scripts are switched off in the view as well.
//!
//! WebKit works on the main thread and answers through the run loop, so a [`Job`] is
//! made and then asked how it is getting on, a few times a second, from a GPUI task on
//! the main thread. It never blocks.

use russmd_core::lang;
use std::path::Path;
use std::time::{Duration, Instant};

/// The space left clear at each edge of the paper, in points.
const MARGIN: f64 = 48.;
/// How long the page may take to load, and the printing to finish.
const LOAD_LIMIT: Duration = Duration::from_secs(20);
const PRINT_LIMIT: Duration = Duration::from_secs(120);
/// How long the loaded page is left before it is printed, so that it is laid out.
const SETTLE: Duration = Duration::from_millis(150);

/// The width and the height of the paper macOS has as its default, in points.
pub fn paper() -> (f32, f32) {
    let size = objc2_app_kit::NSPrintInfo::sharedPrintInfo().paperSize();
    (size.width as f32, size.height as f32)
}

/// How a print job is getting on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Progress {
    /// Still loading the page or printing it. Ask again shortly.
    Working,
    /// The PDF is written.
    Done,
    /// It could not be made, and why.
    Failed(String),
}

enum Stage {
    Loading { since: Instant },
    Settling { until: Instant },
    Printing { since: Instant },
    Finished(Progress),
}

/// One note being printed to a PDF file.
pub struct Job {
    native: native::Printer,
    /// The user is asked, in the system's panel, and may take as long as they like.
    on_paper: bool,
    stage: Stage,
}

impl Job {
    /// Starts printing `html`, a page from `core::export`, to the file at `to`, which
    /// must be a full path in a folder that exists. Call on the main thread, then call
    /// [`Job::progress`] until it is not [`Progress::Working`].
    pub fn start(html: &str, to: &Path) -> Result<Job, String> {
        Self::new(html, Some(to))
    }

    /// Starts printing `html` on paper: the system's print panel opens on the window in
    /// front once the page is laid out. Call [`Job::progress`] as for a file. It is done
    /// when the panel has been answered, whether the note was printed or not.
    pub fn on_paper(html: &str) -> Result<Job, String> {
        Self::new(html, None)
    }

    fn new(html: &str, to: Option<&Path>) -> Result<Job, String> {
        let native = native::Printer::new(html, to, MARGIN)?;
        Ok(Job {
            native,
            on_paper: to.is_none(),
            stage: Stage::Loading {
                since: Instant::now(),
            },
        })
    }

    /// Moves the job on if it can be, and says where it has got to.
    pub fn progress(&mut self) -> Progress {
        let now = Instant::now();
        match &self.stage {
            Stage::Loading { since } => {
                if !self.native.is_loading() {
                    self.stage = Stage::Settling {
                        until: now + SETTLE,
                    };
                } else if now.duration_since(*since) > LOAD_LIMIT {
                    self.finish(Progress::Failed(
                        lang::exporting::the_page_took_too_long_to().to_owned(),
                    ));
                }
            }
            Stage::Settling { until } => {
                if now >= *until {
                    match self.native.print() {
                        Ok(()) => self.stage = Stage::Printing { since: now },
                        Err(reason) => self.finish(Progress::Failed(reason)),
                    }
                }
            }
            Stage::Printing { since } => match self.native.printed() {
                Some(true) => self.finish(Progress::Done),
                // Cancelled in the panel. A printer that fails is macOS's to report.
                Some(false) if self.on_paper => self.finish(Progress::Done),
                Some(false) => self.finish(Progress::Failed(
                    lang::exporting::macos_could_not_print_the_page().to_owned(),
                )),
                None if !self.on_paper && now.duration_since(*since) > PRINT_LIMIT => {
                    self.finish(Progress::Failed(
                        lang::exporting::printing_took_too_long().to_owned(),
                    ));
                }
                None => {}
            },
            Stage::Finished(_) => {}
        }
        match &self.stage {
            Stage::Finished(progress) => progress.clone(),
            _ => Progress::Working,
        }
    }

    fn finish(&mut self, progress: Progress) {
        self.stage = Stage::Finished(progress);
    }
}

/// Everything that talks to WebKit and AppKit. Main thread only.
#[allow(unsafe_code)]
mod native {
    use std::cell::Cell;
    use std::path::Path;

    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
    use objc2_app_kit::{
        NSApplication, NSBackingStoreType, NSPrintInfo, NSPrintJobDisposition, NSPrintJobSavingURL,
        NSPrintOperation, NSPrintSaveJob, NSPrintingPaginationMode, NSWindow, NSWindowStyleMask,
    };
    use objc2_foundation::{
        NSCopying, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString, NSURL,
    };
    use objc2_web_kit::{WKWebView, WKWebViewConfiguration};
    use russmd_core::lang;

    struct Ivars {
        /// Whether the printing has ended, and whether it worked.
        result: Cell<Option<bool>>,
    }

    define_class!(
        // SAFETY: `NSObject` asks nothing of its subclasses, and `Listener` has no `Drop`.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "RussMDPrintListener"]
        #[ivars = Ivars]
        struct Listener;

        impl Listener {
            /// AppKit says the print operation has ended.
            #[unsafe(method(printOperationDidRun:success:contextInfo:))]
            fn did_run(
                &self,
                _operation: Option<&AnyObject>,
                success: bool,
                _context: *mut std::ffi::c_void,
            ) {
                self.ivars().result.set(Some(success));
            }
        }

        unsafe impl NSObjectProtocol for Listener {}
    );

    impl Listener {
        fn new(mtm: MainThreadMarker) -> Retained<Self> {
            let this = Self::alloc(mtm).set_ivars(Ivars {
                result: Cell::new(None),
            });
            // SAFETY: `init` is `NSObject`'s, which takes no arguments and cannot fail.
            unsafe { msg_send![super(this), init] }
        }
    }

    /// The web view with the page in it, the window that holds it, and what is needed
    /// to print it. All of it is kept until the job is dropped.
    pub(super) struct Printer {
        view: Retained<WKWebView>,
        window: Retained<NSWindow>,
        listener: Retained<Listener>,
        info: Retained<NSPrintInfo>,
        on_paper: bool,
        operation: Option<Retained<NSPrintOperation>>,
    }

    impl Printer {
        pub(super) fn new(html: &str, to: Option<&Path>, margin: f64) -> Result<Self, String> {
            let mtm = MainThreadMarker::new()
                .ok_or_else(|| lang::exporting::a_pdf_can_only_be_made().to_owned())?;
            let url =
                match to {
                    Some(to) if !to.is_absolute() => {
                        return Err(lang::exporting::the_pdf_needs_a_full_path().to_owned());
                    }
                    Some(to) => Some(NSURL::from_file_path(to).ok_or_else(|| {
                        lang::exporting::the_pdfs_path_cannot_be_given().to_owned()
                    })?),
                    None => None,
                };

            // The view's size on screen. Printing lays the page out again for the paper.
            let frame = NSRect::new(NSPoint::new(0., 0.), NSSize::new(640., 800.));
            // SAFETY: plain AppKit and WebKit calls on the main thread, with arguments
            // of the kinds they take. The window is never shown and is not released when
            // closed, so it lives exactly as long as this value.
            let (view, window) = unsafe {
                let configuration = WKWebViewConfiguration::new(mtm);
                // The page has no script, and its own policy forbids one. This is the
                // same again from the outside.
                configuration
                    .defaultWebpagePreferences()
                    .setAllowsContentJavaScript(false);
                let view = WKWebView::initWithFrame_configuration(
                    WKWebView::alloc(mtm),
                    frame,
                    &configuration,
                );
                let window = NSWindow::initWithContentRect_styleMask_backing_defer(
                    NSWindow::alloc(mtm),
                    frame,
                    NSWindowStyleMask::Borderless,
                    NSBackingStoreType::Buffered,
                    false,
                );
                window.setReleasedWhenClosed(false);
                window.setContentView(Some(&view));
                // No base address: the page stands alone, and has nothing to be
                // relative to.
                view.loadHTMLString_baseURL(&NSString::from_str(html), None);
                (view, window)
            };

            // The system's paper, with this export's margins, saved to a file and not
            // sent to a printer.
            let shared = NSPrintInfo::sharedPrintInfo();
            // SAFETY: a copy of an `NSPrintInfo` is an `NSPrintInfo`.
            let info: Retained<NSPrintInfo> = unsafe { Retained::cast_unchecked(shared.copy()) };
            if let Some(url) = &url {
                // SAFETY: the dictionary is the print info's own mutable one, and the two
                // keys take a string and a file address, which is what they are given.
                unsafe {
                    let settings = info.dictionary();
                    let _: () = msg_send![&*settings, setObject: NSPrintSaveJob, forKey: NSPrintJobDisposition];
                    let _: () =
                        msg_send![&*settings, setObject: &**url, forKey: NSPrintJobSavingURL];
                }
            }
            info.setTopMargin(margin);
            info.setBottomMargin(margin);
            info.setLeftMargin(margin);
            info.setRightMargin(margin);
            info.setHorizontalPagination(NSPrintingPaginationMode::Fit);
            info.setVerticalPagination(NSPrintingPaginationMode::Automatic);
            info.setHorizontallyCentered(false);
            info.setVerticallyCentered(false);
            // The scale is the page's own (its style sheet's, for print). A scale left
            // in the system's print settings by another app is not wanted here.
            info.setScalingFactor(1.);

            Ok(Printer {
                view,
                window,
                listener: Listener::new(mtm),
                info,
                on_paper: url.is_none(),
                operation: None,
            })
        }

        pub(super) fn is_loading(&self) -> bool {
            // SAFETY: a getter, on the main thread.
            unsafe { self.view.isLoading() }
        }

        /// Asks WebKit to print the page to the file. The answer comes to the listener.
        pub(super) fn print(&mut self) -> Result<(), String> {
            // The panel is a sheet on the window in front, and not on the one that holds
            // the page, which is never shown.
            let over = if self.on_paper {
                let mtm = MainThreadMarker::from(&*self.window);
                NSApplication::sharedApplication(mtm)
                    .mainWindow()
                    .ok_or_else(|| lang::exporting::there_is_no_window_to_ask().to_owned())?
            } else {
                self.window.clone()
            };
            // SAFETY: the view has finished loading; the operation is WebKit's own for
            // this view, run with no panels but the one asked for, and the listener's method has the
            // signature AppKit sends `didRunSelector` with.
            unsafe {
                let operation = self.view.printOperationWithPrintInfo(&self.info);
                operation.setShowsPrintPanel(self.on_paper);
                operation.setShowsProgressPanel(self.on_paper);
                // WebKit's printing view has no size until it is given one.
                if let Some(printing) = operation.view() {
                    printing.setFrame(self.view.bounds());
                }
                operation.runOperationModalForWindow_delegate_didRunSelector_contextInfo(
                    &over,
                    Some(&self.listener),
                    Some(sel!(printOperationDidRun:success:contextInfo:)),
                    std::ptr::null_mut(),
                );
                self.operation = Some(operation);
            }
            Ok(())
        }

        /// Whether the printing has ended, and whether it worked.
        pub(super) fn printed(&self) -> Option<bool> {
            self.listener.ivars().result.get()
        }
    }
}

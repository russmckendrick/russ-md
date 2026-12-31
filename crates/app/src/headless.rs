//! `russmd --export`: an export made for the terminal version, with no window (the plan,
//! section 3.30).
//!
//! What to make comes as JSON on standard input, and what became of it goes to standard
//! output in the same way (`core::exporting`). Nothing else is started: no settings are
//! written, no shortcut is taken and nothing is in the Dock. The app that may be open knows
//! nothing of it.

use std::io::Read;
use std::process::ExitCode;
use std::sync::Arc;

use russmd_core::exporting::{Answer, Kind, Order};
use russmd_core::index::Index;
use russmd_core::settings::Settings;
use russmd_core::theme::{self, ThemeTokens, Themes};
use russmd_core::{exporting, library, note};

use crate::document::sentence;
use crate::making::{Made, Making, ToPrint, on_white};
use crate::pdf::{self, Progress};

pub fn export() -> ExitCode {
    let mut asked = String::new();
    let answer: Answer = match std::io::stdin().read_to_string(&mut asked) {
        Ok(_) => serde_json::from_str::<Order>(&asked)
            .map_err(|problem| problem.to_string())
            .and_then(make),
        Err(problem) => Err(problem.to_string()),
    };
    match serde_json::to_string(&answer) {
        Ok(answer) => println!("{answer}"),
        Err(problem) => eprintln!("russmd: {problem}"),
    }
    match answer {
        Ok(_) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

fn make(order: Order) -> Answer {
    let said = |problem: russmd_core::Error| sentence(&problem).to_string();
    let settings = Settings::load(&order.data_dir).map_err(said)?;
    let library = library::scan(&order.root, settings.places()).map_err(said)?;
    let making = Making {
        kind: order.kind,
        title: note::title(&order.text).unwrap_or_else(|| exporting::stem(&order.rel)),
        tokens: match order.kind {
            Kind::Word => on_white(&settings),
            Kind::Html | Kind::Pdf => tokens(&settings, &order),
        },
        paper: pdf::paper(),
        index: Arc::new(Index::default().updated(&library)),
        cache: order.caches.join("exports"),
        root: order.root,
        rel: order.rel,
        text: order.text,
        to: order.to,
        replaces: order.replaces,
    };
    // A PDF is printed on this thread, and it is the main one.
    match making.begin().map_err(said)? {
        Made::Done(left_out) => Ok(left_out),
        Made::ToPrint(mut to_print) => {
            let printed = print(&mut to_print).and_then(|()| to_print.finish().map_err(said));
            to_print.tidy();
            printed.map(|()| to_print.left_out)
        }
    }
}

/// The colours it is made in, as the app has them (`Session::export_tokens`).
fn tokens(settings: &Settings, order: &Order) -> ThemeTokens {
    let themes = Themes::with_folder(&theme::themes_folder(&order.data_dir));
    let in_use = themes.find(&order.theme);
    let theme = in_use.map_or(theme::PRO_LIGHT, |in_use| {
        &settings.export_theme(&themes, in_use).id
    });
    themes
        .tokens(theme, settings.accent)
        .unwrap_or_else(|| ThemeTokens::pro_light(settings.accent))
        .with_highlight(settings.highlight)
}

/// WebKit works through the run loop, which nothing else turns here.
fn print(to_print: &mut ToPrint) -> Result<(), String> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
    use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSRunLoop};

    let main = MainThreadMarker::new()
        .ok_or_else(|| russmd_core::lang::exporting::a_pdf_can_only_be_made().to_owned())?;
    // Before there is anything to show: it has no place in the Dock and never comes forward.
    let app = NSApplication::sharedApplication(main);
    app.setActivationPolicy(NSApplicationActivationPolicy::Prohibited);
    let mut job = to_print.start()?;
    loop {
        let until = NSDate::dateWithTimeIntervalSinceNow(0.05);
        #[allow(unsafe_code)]
        // SAFETY: the mode is Foundation's own constant.
        NSRunLoop::currentRunLoop().runMode_beforeDate(unsafe { NSDefaultRunLoopMode }, &until);
        match job.progress() {
            Progress::Working => {}
            Progress::Done => return Ok(()),
            Progress::Failed(reason) => return Err(reason),
        }
    }
}

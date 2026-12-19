//! Russ.MD: a native macOS markdown notes app.
//!
//! Milestone 1: the first-run folder choice and the main window in the Paper Glass design,
//! showing the notes folder and a note's text, read-only.

// GPUI's `Action` derive names the `gpui` crate; GPUI Kit re-exports it.
extern crate gpui_kit as gpui;

mod actions;
mod assets;
mod first_run;
mod session;
mod shell;
mod theme;
mod workspace;

use std::path::PathBuf;
use std::process::ExitCode;

use gpui_kit::{
    App, AppContext, Bounds, KeyBinding, Menu, MenuItem, TaskExt, TitlebarOptions,
    WindowBackgroundAppearance, WindowBounds, WindowOptions, point, px, size,
};
use russmd_core::settings::{self, Settings, ThemeChoice};

use crate::actions::Quit;
use crate::session::Session;
use crate::shell::Shell;

/// The reference window size from the design document, section 3.
const REFERENCE_WIDTH: f32 = 1200.;
const REFERENCE_HEIGHT: f32 = 760.;
/// Below this the three columns no longer fit.
const MINIMUM_WIDTH: f32 = 860.;
const MINIMUM_HEIGHT: f32 = 480.;

const USAGE: &str = "\
Usage: russmd [options]

Options for development and testing. None of them is saved.
  --notes <folder>     Use this notes folder for this run, skipping the first-run choice
  --data-dir <folder>  Keep the settings file here, not in Application Support
  --theme <name>       system, paper-light or paper-dark, for this run
  --glass <percent>    How opaque the window's glass is, 0 to 100, for this run
  --help               Show this text
";

/// What the command line asked for.
#[derive(Debug, Default, PartialEq)]
struct Launch {
    notes: Option<PathBuf>,
    data_dir: Option<PathBuf>,
    theme: Option<ThemeChoice>,
    glass: Option<f32>,
    help: bool,
}

fn parse_arguments(arguments: impl IntoIterator<Item = String>) -> Result<Launch, String> {
    let mut launch = Launch::default();
    let mut arguments = arguments.into_iter();
    while let Some(argument) = arguments.next() {
        let mut value = |name: &str| {
            arguments
                .next()
                .ok_or_else(|| format!("{name} needs a value"))
        };
        match argument.as_str() {
            "--notes" => launch.notes = Some(PathBuf::from(value("--notes")?)),
            "--data-dir" => launch.data_dir = Some(PathBuf::from(value("--data-dir")?)),
            "--theme" => {
                let name = value("--theme")?;
                launch.theme = Some(
                    ThemeChoice::parse(&name)
                        .ok_or_else(|| format!("{name} is not a theme this build knows"))?,
                );
            }
            "--glass" => {
                let percent = value("--glass")?;
                launch.glass = match percent.parse::<f32>() {
                    Ok(percent) if (0. ..=100.).contains(&percent) => Some(percent / 100.),
                    _ => return Err(format!("{percent} is not a percentage from 0 to 100")),
                };
            }
            "--help" | "-h" => launch.help = true,
            other => return Err(format!("{other} is not an option")),
        }
    }
    Ok(launch)
}

fn main() -> ExitCode {
    let launch = match parse_arguments(std::env::args().skip(1)) {
        Ok(launch) if launch.help => {
            print!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Ok(launch) => launch,
        Err(problem) => {
            eprintln!("russmd: {problem}\n\n{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    let Some(home) = std::env::home_dir() else {
        eprintln!("russmd: could not find your home folder");
        return ExitCode::FAILURE;
    };
    let absolute = |path: PathBuf| std::path::absolute(&path).unwrap_or(path);
    let data_dir = launch
        .data_dir
        .map(absolute)
        .unwrap_or_else(|| settings::data_dir(&home));
    // A damaged settings file is reported and the defaults are used. It is only replaced
    // if a setting is then changed.
    let settings = Settings::load(&data_dir).unwrap_or_else(|error| {
        eprintln!("russmd: {error}");
        Settings::default()
    });
    let session = Session {
        home,
        data_dir,
        settings,
        notes_override: launch.notes.map(absolute),
        theme_override: launch.theme,
        glass_override: launch.glass,
    };

    gpui_kit::application()
        .with_assets(assets::Assets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            cx.set_global(session);
            cx.on_action(|_: &Quit, cx| cx.quit());
            cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
            cx.set_menus([Menu {
                name: russmd_core::APP_NAME.into(),
                items: vec![MenuItem::action(
                    format!("Quit {}", russmd_core::APP_NAME),
                    Quit,
                )],
                disabled: false,
            }]);
            cx.activate(true);

            let bounds =
                Bounds::centered(None, size(px(REFERENCE_WIDTH), px(REFERENCE_HEIGHT)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some(russmd_core::APP_NAME.into()),
                    // No title bar of our own: the traffic lights sit over the sidebar,
                    // inset 4 from its padding (the design document, section 3).
                    appears_transparent: true,
                    traffic_light_position: Some(point(px(16.), px(18.))),
                }),
                // The whole window is frosted glass; only the sheet is solid.
                window_background: WindowBackgroundAppearance::Blurred,
                window_min_size: Some(size(px(MINIMUM_WIDTH), px(MINIMUM_HEIGHT))),
                ..Default::default()
            };
            let opened = gpui_kit::open_window(options, cx, |window, cx| {
                // GPUI Kit's root view is created when this returns; tint it then.
                window.defer(cx, theme::tint_window);
                cx.new(|cx| Shell::new(window, cx))
            });
            cx.spawn(async move |cx| {
                let (window, _) = opened.await?;
                window.update(cx, |_, window, cx| theme::tint_window(window, cx))
            })
            .detach_and_log_err(cx);
        });
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(arguments: &[&str]) -> Result<Launch, String> {
        parse_arguments(arguments.iter().map(|argument| argument.to_string()))
    }

    #[test]
    fn no_arguments_means_an_ordinary_launch() {
        assert_eq!(parse(&[]), Ok(Launch::default()));
    }

    #[test]
    fn development_options_are_read() {
        let launch = parse(&[
            "--notes",
            "target/sample-notes",
            "--data-dir",
            "target/dev-data",
            "--theme",
            "paper-dark",
        ]);
        assert_eq!(
            launch,
            Ok(Launch {
                notes: Some(PathBuf::from("target/sample-notes")),
                data_dir: Some(PathBuf::from("target/dev-data")),
                theme: Some(ThemeChoice::PaperDark),
                glass: None,
                help: false,
            })
        );
    }

    #[test]
    fn mistakes_are_explained() {
        assert_eq!(parse(&["--notes"]), Err("--notes needs a value".into()));
        assert_eq!(
            parse(&["--theme", "dracula"]),
            Err("dracula is not a theme this build knows".into())
        );
        assert_eq!(
            parse(&["--verbose"]),
            Err("--verbose is not an option".into())
        );
        assert_eq!(
            parse(&["--glass", "140"]),
            Err("140 is not a percentage from 0 to 100".into())
        );
        assert_eq!(
            parse(&["--glass", "80"]).map(|launch| launch.glass),
            Ok(Some(0.8))
        );
        assert_eq!(parse(&["--help"]).map(|launch| launch.help), Ok(true));
    }
}

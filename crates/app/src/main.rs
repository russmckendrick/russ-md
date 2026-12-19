//! Russ.MD: a native macOS markdown notes app.
//!
//! Milestone 1 brought the first-run folder choice and the main window in the Paper Glass
//! design. Milestone 2 made it a place to write: an edit view with styled source that
//! saves as it is typed, notes and folders that can be made, moved, renamed and deleted,
//! and spell checking. Milestone 3 added the read view. Milestone 4 added the daily note,
//! the two system-wide shortcuts and the capture panel, and with them an app that keeps
//! running when its window is closed.

// GPUI's `Action` derive names the `gpui` crate; GPUI Kit re-exports it.
extern crate gpui_kit as gpui;

mod actions;
mod ai_access;
mod assets;
mod callout;
mod capture;
mod code_tokens;
mod document;
mod first_run;
mod folder_choice;
mod hotkeys;
mod main_window;
mod menus;
mod pdf;
mod reader;
mod session;
mod settings_window;
mod shell;
mod spelling;
mod status_item;
mod system;
mod theme;
mod workspace;

use std::path::PathBuf;
use std::process::ExitCode;

use gpui_kit::{
    App, Menu, MenuItem, OsAction, QuitMode,
    component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo},
};
use russmd_core::clients::Places;
use russmd_core::dates::Clock;
use russmd_core::settings::{self, Settings};

use crate::actions::{
    AddImageFromUrl, CloseWindow, ExportHtml, ExportPdf, FindInNote, FindNext, FindPrevious,
    FollowLink, NewFolder, NewNote, NextDay, OpenPalette, OpenSettings, PreviousDay, Quit,
    SearchNotes, ShowMainWindow, ShowToday, ToggleCapture, ToggleEditRead, TrashOpenNote,
};
use crate::session::{Session, ThemeOverride};

const USAGE: &str = "\
Usage: russmd [options]

Options for development and testing. None of them is saved.
  --notes <folder>       Use this notes folder for this run, skipping the first-run choice
  --data-dir <folder>    Keep the settings file in this folder
  --theme <name>         system or a theme such as paper-dark, for this run
  --glass <percent>      How opaque the window's glass is, 0 to 100, for this run
  --settings             Open the Settings window at launch
  --now <date and time>  Start the clock at this local time, such as 2026-12-19T23:59:30
  --no-hotkeys           Leave the system-wide shortcuts alone
  --clients-home <folder>  Look for AI clients' configuration under this folder, in
                         place of your home folder
  --help                 Show this text
";

/// What the command line asked for.
#[derive(Debug, Default, PartialEq)]
struct Launch {
    notes: Option<PathBuf>,
    data_dir: Option<PathBuf>,
    theme: Option<ThemeOverride>,
    glass: Option<f32>,
    settings: bool,
    /// The clock for this run, when it does not start at the time it is.
    now: Option<Clock>,
    no_hotkeys: bool,
    /// A folder that stands in for the home folder when AI clients are looked for.
    clients_home: Option<PathBuf>,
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
                    ThemeOverride::parse(&name)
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
            "--settings" => launch.settings = true,
            "--now" => {
                let time = value("--now")?;
                launch.now = Some(Clock::starting_at(&time).ok_or_else(|| {
                    format!("{time} is not a date and time such as 2026-12-19T23:59:30")
                })?);
            }
            "--no-hotkeys" => launch.no_hotkeys = true,
            "--clients-home" => {
                launch.clients_home = Some(PathBuf::from(value("--clients-home")?));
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

    // A development build keeps its settings apart from an installed copy's, so it can
    // never open that copy's notes folder or write a sample folder into its settings.
    let development = cfg!(debug_assertions);
    let installed_data_dir = settings::data_dir(&home);
    let (default_data_dir, cache_dir) = if development {
        (
            settings::dev_data_dir(&home),
            settings::dev_cache_dir(&home),
        )
    } else {
        (installed_data_dir.clone(), settings::cache_dir(&home))
    };
    let data_dir_given = launch.data_dir.is_some();
    let data_dir = launch.data_dir.map(absolute).unwrap_or(default_data_dir);
    if development && data_dir == installed_data_dir {
        eprintln!(
            "russmd: a development build does not use the installed app's settings in {}",
            installed_data_dir.display()
        );
        return ExitCode::FAILURE;
    }
    let settings = Settings::load(&data_dir).unwrap_or_else(|error| {
        eprintln!("russmd: {error}");
        Settings::default()
    });
    // Where AI clients are looked for. A development build looks under a folder of its
    // own unless it is told where, so that trying Connect can never change the
    // configuration of the clients the user really has.
    let clients = match launch.clients_home.map(absolute) {
        Some(folder) => Places::under(&folder),
        None if development => Places::under(&data_dir.join("clients")),
        None => Places::of_this_mac(&home, std::env::var("PATH").ok().as_deref()),
    };
    // A client starts the MCP server with the folders this run was given, so that a run
    // against a sample folder connects a server that uses the same sample folder.
    let notes = launch.notes.map(absolute);
    let mut server_args = Vec::new();
    if data_dir_given {
        server_args.push("--data-dir".to_owned());
        server_args.push(data_dir.to_string_lossy().into_owned());
    }
    if let Some(notes) = &notes {
        server_args.push("--notes".to_owned());
        server_args.push(notes.to_string_lossy().into_owned());
    }
    let mut session = Session::new(home, data_dir, cache_dir, settings);
    session.clients = clients;
    session.server_args = server_args;
    session.notes_override = notes;
    session.theme_override = launch.theme;
    session.glass_override = launch.glass;
    session.clock = launch.now.unwrap_or_default();
    session.hotkeys = !launch.no_hotkeys;
    let open_settings = launch.settings;

    let application = gpui_kit::application()
        .with_assets(assets::Assets)
        // Closing the window does not quit: the system-wide shortcuts go on working (the
        // plan, section 3.3). Quitting is asked for, from the menu or with ⌘Q.
        .with_quit_mode(QuitMode::Explicit);
    // A click on the Dock icon while no window is open.
    application.on_reopen(main_window::show);
    application.run(move |cx: &mut App| {
        gpui_kit::init(cx);
        cx.set_global(session);
        // Before any window, so that each one is drawn in the theme from its first frame.
        theme::refresh(cx);
        actions::register(cx);
        spelling::Spelling::init(cx);
        capture::init(cx);
        ai_access::init(cx);
        #[cfg(feature = "driver")]
        {
            menus::register(cx);
            actions::register_for_driver(cx);
        }
        cx.set_menus(menu_bar());
        // After the actions, which a press of a shortcut sends.
        hotkeys::init(cx);
        // The icon in the menu bar, if the setting asks for it.
        status_item::init(cx);

        cx.activate(true);
        main_window::show(cx);
        if open_settings {
            settings_window::open(cx);
        }
    });
    ExitCode::SUCCESS
}

/// The menu bar. Every item sends a named action, the same one its key sends.
fn menu_bar() -> Vec<Menu> {
    let app = russmd_core::APP_NAME;
    vec![
        Menu {
            name: app.into(),
            items: vec![
                MenuItem::action("Settings…", OpenSettings),
                MenuItem::separator(),
                MenuItem::action(format!("Quit {app}"), Quit),
            ],
            disabled: false,
        },
        Menu {
            name: "File".into(),
            items: vec![
                MenuItem::action("New Note", NewNote),
                MenuItem::action("New Folder", NewFolder),
                MenuItem::action("Quick Capture", ToggleCapture),
                MenuItem::separator(),
                MenuItem::action("Close Window", CloseWindow),
                MenuItem::separator(),
                MenuItem::action("Export as Web Page…", ExportHtml),
                MenuItem::action("Export as PDF…", ExportPdf),
                MenuItem::separator(),
                MenuItem::action("Move to Trash", TrashOpenNote),
            ],
            disabled: false,
        },
        Menu {
            name: "Edit".into(),
            items: vec![
                MenuItem::os_action("Undo", Undo, OsAction::Undo),
                MenuItem::os_action("Redo", Redo, OsAction::Redo),
                MenuItem::separator(),
                MenuItem::os_action("Cut", Cut, OsAction::Cut),
                MenuItem::os_action("Copy", Copy, OsAction::Copy),
                MenuItem::os_action("Paste", Paste, OsAction::Paste),
                MenuItem::os_action("Select All", SelectAll, OsAction::SelectAll),
                MenuItem::separator(),
                MenuItem::action("Add Image from Address…", AddImageFromUrl),
                MenuItem::separator(),
                MenuItem::action("Find in Note", FindInNote),
                MenuItem::action("Find Next", FindNext),
                MenuItem::action("Find Previous", FindPrevious),
                MenuItem::separator(),
                MenuItem::action("Search All Notes", SearchNotes),
            ],
            disabled: false,
        },
        Menu {
            name: "View".into(),
            items: vec![MenuItem::action(
                "Switch Between Edit and Read",
                ToggleEditRead,
            )],
            disabled: false,
        },
        Menu {
            name: "Go".into(),
            items: vec![
                MenuItem::action("Go to Note or Command…", OpenPalette),
                MenuItem::action("Follow Link", FollowLink),
                MenuItem::separator(),
                MenuItem::action("Today", ShowToday),
                MenuItem::separator(),
                MenuItem::action("Previous Day", PreviousDay),
                MenuItem::action("Next Day", NextDay),
            ],
            disabled: false,
        },
        Menu {
            name: "Window".into(),
            // Opens the main window again after it has been closed.
            items: vec![MenuItem::action(app, ShowMainWindow)],
            disabled: false,
        },
    ]
}

#[cfg(test)]
mod tests {
    use russmd_core::theme as themes;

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
                theme: themes::find("paper-dark").map(ThemeOverride::Theme),
                glass: None,
                settings: false,
                now: None,
                no_hotkeys: false,
                clients_home: None,
                help: false,
            })
        );
    }

    #[test]
    fn a_theme_for_one_run_is_a_theme_the_app_has_or_the_system() {
        assert_eq!(
            parse(&["--theme", "system"]).map(|launch| launch.theme),
            Ok(Some(ThemeOverride::System))
        );
        for theme in themes::built_in() {
            assert_eq!(
                parse(&["--theme", theme.id]).map(|launch| launch.theme),
                Ok(Some(ThemeOverride::Theme(theme)))
            );
        }
        assert_eq!(
            parse(&["--settings"]).map(|launch| launch.settings),
            Ok(true)
        );
    }

    #[test]
    fn a_run_can_start_its_clock_elsewhere_and_leave_the_shortcuts_alone() {
        let launch = parse(&["--now", "2026-12-19T12:00:00", "--no-hotkeys"]);
        assert_eq!(launch.as_ref().map(|launch| launch.no_hotkeys), Ok(true));
        let today = launch.map(|launch| launch.now.map(|clock| clock.today().to_string()));
        assert_eq!(today, Ok(Some("2026-12-19".to_owned())));
        assert_eq!(
            parse(&["--now", "tomorrow"]),
            Err("tomorrow is not a date and time such as 2026-12-19T23:59:30".into())
        );
        assert_eq!(parse(&[]).map(|launch| launch.no_hotkeys), Ok(false));
    }

    #[test]
    fn ai_clients_can_be_looked_for_under_a_stand_in_home() {
        assert_eq!(
            parse(&["--clients-home", "target/clients"]).map(|launch| launch.clients_home),
            Ok(Some(PathBuf::from("target/clients")))
        );
        assert_eq!(
            parse(&["--clients-home"]),
            Err("--clients-home needs a value".into())
        );
        assert_eq!(parse(&[]).map(|launch| launch.clients_home), Ok(None));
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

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

mod about_window;
mod actions;
mod ai_access;
mod assets;
mod callout;
mod capture;
mod code_tokens;
mod dock_icon;
mod document;
mod drawings;
mod file_text;
mod film;
mod first_run;
mod folder_choice;
mod folders;
mod folds;
mod headless;
mod hotkeys;
mod import_window;
#[cfg(feature = "driver")]
mod inline_proof;
mod keeping;
mod layout;
mod login_item;
mod main_window;
mod making;
mod menu_bar;
mod menus;
mod motion;
mod note_window;
mod notices;
mod opening;
mod pdf;
mod pins;
mod preview;
mod reader;
mod recent;
mod reminders;
mod services;
mod session;
mod settings_window;
mod shared;
mod sharing;
mod shell;
mod spelling;
mod status_item;
mod system;
mod template_card;
mod terminal_command;
mod theme;
mod tip;
mod update_notices;
mod updates;
mod versions;
mod workspace;

use std::path::PathBuf;
use std::process::ExitCode;

use gpui_kit::{App, QuitMode};
use russmd_core::clients::Places;
use russmd_core::dates::Clock;
use russmd_core::settings::{self, Settings};
use russmd_core::theme::Themes;

use crate::session::{Session, ThemeOverride};

const USAGE: &str = "\
Usage: russmd [options]

Options for development and testing. None of them is saved.
  --notes <folder>       Use this notes folder for this run, skipping the first-run choice
  --data-dir <folder>    Keep the settings and the caches in this folder
  --theme <name>         system or a theme such as pro-dark or dracula, or the name of
                         a file in the themes folder without .json, for this run
  --glass <percent>      How opaque the window's glass is, 0 to 100, for this run
  --increase-contrast    Draw this run as it is drawn when macOS Increase Contrast is on
  --settings             Open the Settings window at launch
  --about                Open the About window at launch
  --now <date and time>  Start the clock at this local time, such as 2026-12-19T23:59:30
  --no-hotkeys           Leave the system-wide shortcuts alone
  --clients-home <folder>  Look for AI clients' configuration under this folder, in
                         place of your home folder
  --export               Make the export that standard input asks for, and stop. The
                         terminal version uses it
  --help                 Show this text
";

/// What the command line asked for.
#[derive(Debug, Default, PartialEq)]
struct Launch {
    notes: Option<PathBuf>,
    data_dir: Option<PathBuf>,
    theme: Option<ThemeOverride>,
    glass: Option<f32>,
    /// Draw this run as macOS Increase Contrast would have it, whatever macOS says.
    increase_contrast: bool,
    settings: bool,
    about: bool,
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
                launch.theme = Some(ThemeOverride::parse(&name));
            }
            "--glass" => {
                let percent = value("--glass")?;
                launch.glass = match percent.parse::<f32>() {
                    Ok(percent) if (0. ..=100.).contains(&percent) => Some(percent / 100.),
                    _ => return Err(format!("{percent} is not a percentage from 0 to 100")),
                };
            }
            "--increase-contrast" => launch.increase_contrast = true,
            "--settings" => launch.settings = true,
            "--about" => launch.about = true,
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
    // Before anything of the app's own is read or written.
    if std::env::args().nth(1).as_deref() == Some(russmd_core::exporting::FLAG) {
        return headless::export();
    }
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
    // A run with a settings folder of its own has its caches in it. They hold what the files
    // in the notes say, which is one folder's business, and the setting that deletes it.
    let cache_dir = if data_dir_given {
        settings::cache_dir_in(&data_dir)
    } else {
        cache_dir
    };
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
    // Where the window was and how its columns were. Nothing in it is worth stopping a
    // launch for.
    let window_layout = russmd_core::layout::Layout::load(&data_dir).unwrap_or_else(|error| {
        eprintln!("russmd: {error}");
        russmd_core::layout::Layout::default()
    });
    let dead_links = russmd_core::reach::Checks::load(&data_dir).unwrap_or_else(|error| {
        eprintln!("russmd: {error}");
        Default::default()
    });
    let pinned = russmd_core::pins::Pins::load(&data_dir).unwrap_or_else(|error| {
        eprintln!("russmd: {error}");
        russmd_core::pins::Pins::default()
    });
    let outside_files = russmd_core::recent::Recent::load(&data_dir).unwrap_or_else(|error| {
        eprintln!("russmd: {error}");
        russmd_core::recent::Recent::default()
    });
    let folded = russmd_core::folds::Folds::load(&data_dir).unwrap_or_else(|error| {
        eprintln!("russmd: {error}");
        russmd_core::folds::Folds::default()
    });
    let folder_details = russmd_core::folders::Folders::load(&data_dir).unwrap_or_else(|error| {
        eprintln!("russmd: {error}");
        russmd_core::folders::Folders::default()
    });
    // The themes: the app's own and any file in its themes folder. Read before the first
    // window, so that it is drawn in the theme the settings name from its first frame.
    let themes = Themes::with_folder(&russmd_core::theme::themes_folder(&data_dir));
    for problem in themes.problems() {
        eprintln!("russmd: theme {}: {}", problem.file, problem.reason);
    }
    if let Some(asked @ ThemeOverride::Theme(name)) = &launch.theme
        && !asked.known(&themes)
    {
        eprintln!("russmd: {name} is not a theme this build has\n\n{USAGE}");
        return ExitCode::FAILURE;
    }
    let mut session = Session::new(home, data_dir, cache_dir, settings);
    session.themes = themes;
    session.clients = clients;
    session.server_args = server_args;
    session.notes_override = notes;
    session.theme_override = launch.theme;
    session.glass_override = launch.glass;
    session.contrast_override = launch.increase_contrast;
    session.clock = launch.now.unwrap_or_default();
    session.hotkeys = !launch.no_hotkeys;
    let open_settings = launch.settings;
    let open_about = launch.about;

    let application = gpui_kit::application()
        .with_assets(assets::Assets)
        // Closing the window does not quit: the system-wide shortcuts go on working (the
        // plan, section 3.3). Quitting is asked for, from the menu or with ⌘Q.
        .with_quit_mode(QuitMode::Explicit);
    // A click on the Dock icon while no window is open. GPUI calls this outside an update,
    // so what `show` defers would wait in the queue until some later event; it is run as a
    // task instead, whose update carries it through at once.
    application.on_reopen(|cx| {
        cx.spawn(async |cx| cx.update(main_window::show)).detach();
    });
    let asked = opening::listen(&application);
    application.run(move |cx: &mut App| {
        gpui_kit::init(cx);
        // So that writing tools reach the focused text field (system.rs).
        system::forward_window_focus();
        cx.set_global(session);
        // What a save that was cut short left in the notes folder goes to the Trash.
        Session::clear_strays(cx);
        versions::init(cx);
        layout::init(window_layout, cx);
        shared::init(pinned, cx);
        recent::init(outside_files, cx);
        shared::init(folded, cx);
        shared::init(folder_details, cx);
        shared::init(dead_links, cx);
        shared::watch(cx);
        shared::watch_trash(cx);
        // Before any window, so that each one is drawn in the theme from its first frame.
        theme::refresh(cx);
        actions::register(cx);
        spelling::Spelling::init(cx);
        capture::init(cx);
        ai_access::init(cx);
        login_item::init(cx);
        terminal_command::init(cx);
        updates::init(cx);
        update_notices::init(cx);
        notices::init(cx);
        reminders::init(cx);
        #[cfg(feature = "driver")]
        {
            menus::register(cx);
            actions::register_for_driver(cx);
        }
        main_window::init(cx);
        menu_bar::refresh(cx);
        menu_bar::set_dock_menu(cx);
        // After the actions, which a press of a shortcut sends.
        hotkeys::init(cx);
        // The icon in the menu bar, if the setting asks for it.
        status_item::init(cx);

        cx.activate(true);
        main_window::show(cx);
        // The windows of files that were open when the app was last quit.
        let reopened = recent::reopen(cx);
        // What macOS asked for while the app started, and whatever it asks for later.
        opening::init(asked, reopened, cx);
        // The entry in the Services menu of other apps, which may have started this one.
        services::init(cx);
        if open_settings {
            settings_window::open(cx);
        }
        if open_about {
            about_window::open(cx);
        }
    });
    ExitCode::SUCCESS
}

/// The menu bar. Every item sends a named action, the same one its key sends.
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
            "pro-dark",
        ]);
        assert_eq!(
            launch,
            Ok(Launch {
                notes: Some(PathBuf::from("target/sample-notes")),
                data_dir: Some(PathBuf::from("target/dev-data")),
                theme: Some(ThemeOverride::Theme("pro-dark".to_owned())),
                glass: None,
                increase_contrast: false,
                settings: false,
                about: false,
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
        let themes = Themes::bundled();
        for theme in themes.list() {
            let asked = parse(&["--theme", &theme.id]).map(|launch| launch.theme);
            assert_eq!(asked, Ok(Some(ThemeOverride::Theme(theme.id.clone()))));
            assert!(asked.is_ok_and(|asked| asked.is_some_and(|asked| asked.known(&themes))));
        }
        // A name is only known to be a theme once the themes folder has been read.
        let unknown = ThemeOverride::parse("no-such-theme");
        assert!(!unknown.known(&themes));
        assert!(ThemeOverride::System.known(&themes));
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
        // A theme's name is checked later, against the themes folder; see
        // `a_theme_for_one_run_is_a_theme_the_app_has_or_the_system`.
        assert_eq!(parse(&["--theme"]), Err("--theme needs a value".into()));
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
        assert_eq!(
            parse(&["--increase-contrast"]).map(|launch| launch.increase_contrast),
            Ok(true)
        );
        assert_eq!(parse(&[]).map(|launch| launch.increase_contrast), Ok(false));
    }
}

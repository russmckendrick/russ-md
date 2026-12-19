//! `russmd-mcp`: the MCP server that gives AI assistants access to a Russ.MD notes folder
//! (the plan, sections 3.10 and 5.7).
//!
//! An assistant starts this program and talks to it over standard input and output.
//! Nothing but protocol messages is written to standard output; anything for a person
//! goes to standard error. It reads the settings file the app writes, and offers no tool
//! until AI access has been turned on there. It opens no port and sends nothing anywhere.

mod server;
mod tools;
mod vault;

use std::path::PathBuf;
use std::process::ExitCode;

use rmcp::ServiceExt;
use russmd_core::dates::Clock;
use russmd_core::{APP_NAME, settings};

use crate::server::Server;
use crate::vault::{Options, Vault};

/// What was asked for on the command line.
#[derive(Debug, Default, PartialEq)]
struct Launch {
    data_dir: Option<PathBuf>,
    notes: Option<PathBuf>,
    now: Option<Clock>,
    help: bool,
    version: bool,
}

fn parse(arguments: impl IntoIterator<Item = String>) -> Result<Launch, String> {
    let mut launch = Launch::default();
    let mut arguments = arguments.into_iter();
    while let Some(argument) = arguments.next() {
        let mut value = |option: &str| {
            arguments
                .next()
                .ok_or_else(|| format!("{option} needs a value"))
        };
        match argument.as_str() {
            "--data-dir" => launch.data_dir = Some(PathBuf::from(value("--data-dir")?)),
            "--notes" => launch.notes = Some(PathBuf::from(value("--notes")?)),
            "--now" => {
                let time = value("--now")?;
                launch.now = Some(Clock::starting_at(&time).ok_or_else(|| {
                    format!("--now needs a date and time such as 2026-12-19T14:32:00, not {time}")
                })?);
            }
            "--help" | "-h" => launch.help = true,
            "--version" | "-V" => launch.version = true,
            other => return Err(format!("{other} is not an option")),
        }
    }
    Ok(launch)
}

fn help() -> String {
    format!(
        "russmd-mcp {version}: the {APP_NAME} MCP server\n\
         \n\
         An AI assistant starts this program and talks to it over standard input and\n\
         output. It gives the assistant the notes folder chosen in {APP_NAME}, within the\n\
         limits set in Settings → AI access, and nothing while AI access is off.\n\
         \n\
         Options, for development and testing:\n\
         \x20 --data-dir <folder>  read settings.json from this folder, and keep the list\n\
         \x20                      of changes there, in place of {APP_NAME}'s own\n\
         \x20 --notes <folder>     use this notes folder in place of the one in the settings\n\
         \x20 --now <date-time>    start the clock at this local time, as 2026-12-19T14:32:00\n\
         \x20 --version            print the version\n\
         \x20 --help               print this\n",
        version = env!("CARGO_PKG_VERSION"),
    )
}

/// Where the app keeps its settings: a development build has a folder of its own, as a
/// development build of the app does, so that neither ever opens an installed copy's
/// notes.
fn usual_data_dir() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or("the HOME folder is not set, so the settings cannot be found")?;
    Ok(if cfg!(debug_assertions) {
        settings::dev_data_dir(&home)
    } else {
        settings::data_dir(&home)
    })
}

fn main() -> ExitCode {
    let launch = match parse(std::env::args().skip(1)) {
        Ok(launch) => launch,
        Err(problem) => {
            eprintln!("russmd-mcp: {problem}\n\n{}", help());
            return ExitCode::from(2);
        }
    };
    // These two are for a person at a terminal, not for a client, so they are the one
    // place anything but the protocol is printed, and nothing is served afterwards.
    if launch.help {
        eprint!("{}", help());
        return ExitCode::SUCCESS;
    }
    if launch.version {
        eprintln!("russmd-mcp {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let data_dir = match launch.data_dir.map(Ok).unwrap_or_else(usual_data_dir) {
        Ok(data_dir) => data_dir,
        Err(problem) => {
            eprintln!("russmd-mcp: {problem}");
            return ExitCode::FAILURE;
        }
    };
    let vault = Vault::new(Options {
        data_dir,
        notes: launch.notes,
        clock: launch.now.unwrap_or_default(),
    });

    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(problem) => {
            eprintln!("russmd-mcp: could not start: {problem}");
            return ExitCode::FAILURE;
        }
    };
    let served = runtime.block_on(serve(Server::new(vault)));
    // A thread may still be waiting on standard input, which never ends on its own.
    runtime.shutdown_background();
    match served {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("russmd-mcp: {problem}");
            ExitCode::FAILURE
        }
    }
}

/// Serves one client until it goes away.
async fn serve(server: Server) -> Result<(), String> {
    let running = server
        .clone()
        .serve(rmcp::transport::stdio())
        .await
        .map_err(|problem| format!("could not start serving: {problem}"))?;
    let watching = tokio::spawn(server.watch_settings(running.peer().clone()));
    let ended = running.waiting().await;
    watching.abort();
    ended
        .map(|_| ())
        .map_err(|problem| format!("stopped serving: {problem}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(arguments: &[&str]) -> Result<Launch, String> {
        parse(arguments.iter().map(|argument| (*argument).to_owned()))
    }

    #[test]
    fn options_are_read_and_anything_else_is_refused() {
        let launch = parsed(&["--data-dir", "/tmp/data", "--notes", "/tmp/notes"]);
        assert_eq!(
            launch,
            Ok(Launch {
                data_dir: Some(PathBuf::from("/tmp/data")),
                notes: Some(PathBuf::from("/tmp/notes")),
                ..Launch::default()
            })
        );
        assert!(parsed(&["--now", "2026-12-19T14:32:00"]).is_ok_and(|launch| launch.now.is_some()));
        assert_eq!(parsed(&[]), Ok(Launch::default()));
        assert_eq!(
            parsed(&["--notes"]),
            Err("--notes needs a value".to_owned())
        );
        assert!(parsed(&["--now", "tomorrow"]).is_err());
        // There is no option that turns access on or widens it: only the settings do.
        for refused in ["--level", "--allow", "--access", "--full", "--write"] {
            assert_eq!(
                parsed(&[refused]),
                Err(format!("{refused} is not an option"))
            );
        }
    }

    #[test]
    fn the_help_names_every_option() {
        let help = help();
        for option in ["--data-dir", "--notes", "--now", "--version", "--help"] {
            assert!(help.contains(option), "{option}");
        }
    }
}

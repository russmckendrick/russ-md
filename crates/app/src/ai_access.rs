//! AI access as the app sees it (the plan, section 3.10): whether each client is set up
//! to start the MCP server, the changes that connect and disconnect one, and the list of
//! what assistants have changed.
//!
//! The work itself is in `core`: [`connecting`] reads and changes a client's configuration,
//! [`activity`] keeps the list, [`assistant`] makes the instructions note. This module
//! runs them off the main thread and holds what the Settings pane shows.
//!
//! A change to a client is never made at a click. Connect and Disconnect work the change
//! out and show it; it is made when the user confirms it.

use russmd_core::lang;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use gpui_kit::{App, AppContext, Global, SharedString};
use russmd_core::activity::{self, Entry};
use russmd_core::assistant;
use russmd_core::clients::{Server, State};
use russmd_core::connecting;
pub use russmd_core::connecting::{Client, Pending};
use russmd_core::dates::Date;

use crate::session::Session;

/// What assistants have changed, by day, and newest first in each.
pub type Changes = Arc<BTreeMap<Date, Vec<Entry>>>;

/// How the last thing asked of a client went.
#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub client: Option<Client>,
    pub problem: bool,
    pub text: SharedString,
    /// Whether the client's configuration has been read since this was said. Until it
    /// has, a change in what is read is the one this speaks of; after it, a change is
    /// someone else's, and this no longer describes what is there.
    settled: bool,
}

/// What the AI access pane shows that is not a setting.
#[derive(Default)]
pub struct AiAccess {
    /// How a client is to start the server. `None` when the server's program is not
    /// beside the app's own, in which case nothing can be connected.
    pub server: Option<Server>,
    /// Whether each client starts the server. `None` until it has been looked at.
    pub desktop: Option<State>,
    pub code: Option<State>,
    /// Whether the Claude Code command was found, without which the app cannot connect
    /// it and can only show the line to run.
    pub code_program: bool,
    pub pending: Option<Pending>,
    /// A change is being worked out or made.
    pub working: bool,
    pub said: Option<Said>,
    pub activity: Changes,
    /// Whether the instructions note is there.
    pub instructions: bool,
    /// What the files looked like when they were last read.
    seen: Option<Stamps>,
    /// How many changes the pane has made itself. A read that began before the latest of
    /// them is out of date and is dropped.
    made: u64,
}

impl Global for AiAccess {}

/// The size and the time of the files the pane is drawn from, to tell when to read them
/// again.
type Stamps = Vec<Option<(SystemTime, u64)>>;

fn stamp(path: &Path) -> Option<(SystemTime, u64)> {
    let about = fs::metadata(path).ok()?;
    Some((about.modified().ok()?, about.len()))
}

/// Everything read from the disk for the pane, in one go.
struct Looked {
    stamps: Stamps,
    desktop: State,
    code: State,
    code_program: bool,
    activity: Changes,
    instructions: bool,
}

/// Works out how a client is to start the server, once, at launch.
pub fn init(cx: &mut App) {
    let args = Session::global(cx).server_args.clone();
    let server = std::env::current_exe()
        .ok()
        .and_then(|app| Server::beside(&app))
        .map(|command| Server { command, args });
    cx.set_global(AiAccess {
        server,
        ..AiAccess::default()
    });
}

/// Reads the clients' configuration and the list of changes again, off the main thread.
/// With `only_if_changed`, nothing is read when the files are as they were.
pub fn look(only_if_changed: bool, cx: &mut App) {
    let session = Session::global(cx);
    let places = session.clients.clone();
    let data_dir = session.data_dir.clone();
    let instructions = session
        .notes_folder()
        .map(|root| root.join(assistant::instructions_rel(session.settings.ai_folder())));
    // Read, not written: writing to it would have the pane drawn again at every look.
    let state = cx.global::<AiAccess>();
    let server = state.server.clone();
    let seen = state.seen.clone();
    let made = state.made;
    let looked = cx.background_spawn(async move {
        let list = activity::file(&data_dir);
        let stamps: Stamps = [
            Some(places.claude_desktop.as_path()),
            Some(places.claude_code.as_path()),
            Some(list.as_path()),
            instructions.as_deref(),
        ]
        .into_iter()
        .map(|path| path.and_then(stamp))
        .collect();
        if only_if_changed && seen.as_ref() == Some(&stamps) {
            return None;
        }
        let listed = activity::recent(&data_dir, usize::MAX).unwrap_or_else(|problem| {
            eprintln!("russmd: {problem}");
            Vec::new()
        });
        Some(Looked {
            stamps,
            desktop: Client::ClaudeDesktop.state(&places, server.as_ref()),
            code: Client::ClaudeCode.state(&places, server.as_ref()),
            code_program: places.claude_code_program.is_some(),
            activity: Arc::new(activity::by_day(listed)),
            instructions: instructions.is_some_and(|path| path.is_file()),
        })
    });
    cx.spawn(async move |cx| {
        let Some(looked) = looked.await else {
            return;
        };
        cx.update(|cx| {
            let state = cx.global_mut::<AiAccess>();
            if state.made != made {
                return;
            }
            let moved = |client| match client {
                Client::ClaudeDesktop => state.desktop.as_ref() != Some(&looked.desktop),
                Client::ClaudeCode => state.code.as_ref() != Some(&looked.code),
            };
            let stale = match &state.said {
                Some(Said {
                    client: Some(client),
                    settled: true,
                    ..
                }) => moved(*client),
                _ => false,
            };
            if stale {
                state.said = None;
            } else if let Some(said) = &mut state.said {
                said.settled = true;
            }
            state.seen = Some(looked.stamps);
            state.desktop = Some(looked.desktop);
            state.code = Some(looked.code);
            state.code_program = looked.code_program;
            state.activity = looked.activity;
            state.instructions = looked.instructions;
        });
    })
    .detach();
}

/// Works out the change that connects a client, or disconnects it, and shows it. Nothing
/// is changed until it is confirmed.
pub fn propose(client: Client, connect: bool, cx: &mut App) {
    let places = Session::global(cx).clients.clone();
    let state = cx.global_mut::<AiAccess>();
    let Some(server) = state.server.clone() else {
        state.said = Some(problem(
            client,
            lang::assistants::the_server_russmd_mcp_is_not().to_owned(),
        ));
        return;
    };
    if state.working {
        return;
    }
    state.working = true;
    state.said = None;
    state.pending = None;
    let worked_out =
        cx.background_spawn(
            async move { connecting::propose(client, connect, &places, Some(&server)) },
        );
    cx.spawn(async move |cx| {
        let worked_out = worked_out.await;
        cx.update(|cx| {
            let state = cx.global_mut::<AiAccess>();
            state.working = false;
            match worked_out {
                Ok(Some(pending)) => state.pending = Some(pending),
                Ok(None) => {
                    state.said = Some(Said {
                        client: Some(client),
                        problem: false,
                        text: lang::assistants::it_is_not_connected_so_there().into(),
                        settled: false,
                    });
                }
                Err(why) => state.said = Some(problem(client, why)),
            }
            look(false, cx);
        });
    })
    .detach();
}

/// Makes the change that is on show.
pub fn confirm(cx: &mut App) {
    let session = Session::global(cx);
    let data_dir = session.data_dir.clone();
    let stamp = session.clock.stamp();
    let state = cx.global_mut::<AiAccess>();
    if state.working {
        return;
    }
    let Some(pending) = state.pending.take() else {
        return;
    };
    state.working = true;
    let client = pending.client;
    let made = cx.background_spawn(async move { pending.make(&data_dir, &stamp) });
    cx.spawn(async move |cx| {
        let made = made.await;
        cx.update(|cx| {
            let state = cx.global_mut::<AiAccess>();
            state.working = false;
            state.made += 1;
            state.said = Some(match made {
                Ok(done) => Said {
                    client: Some(client),
                    problem: false,
                    text: done.into(),
                    settled: false,
                },
                Err(why) => problem(client, why),
            });
            look(false, cx);
        });
    })
    .detach();
}

/// Puts away the change that is on show, without making it.
pub fn cancel(cx: &mut App) {
    let state = cx.global_mut::<AiAccess>();
    state.pending = None;
    state.said = None;
}

fn problem(client: Client, why: String) -> Said {
    Said {
        client: Some(client),
        problem: true,
        text: why.into(),
        settled: false,
    }
}

/// Puts the configuration for any other client on the clipboard.
pub fn copy_snippet(cx: &mut App) {
    let Some(snippet) = cx.global::<AiAccess>().server.as_ref().map(Server::snippet) else {
        return;
    };
    // A driver run has no clipboard of its own and leaves the user's alone.
    #[cfg(feature = "driver")]
    eprintln!("russmd: copied: {}", snippet.replace('\n', " "));
    #[cfg(not(feature = "driver"))]
    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(snippet));
    cx.global_mut::<AiAccess>().said = Some(Said {
        client: None,
        problem: false,
        text: lang::common::copied().into(),
        settled: false,
    });
}

/// Makes the instructions note if it is not there, with the assistant's folder. A note
/// that is there is never replaced. `then` runs on the main thread afterwards, with the
/// note's path inside the notes folder, if it is there.
pub fn ensure_instructions(cx: &mut App, then: impl FnOnce(PathBuf, &mut App) + 'static) {
    let session = Session::global(cx);
    let Some(root) = session.notes_folder().map(Path::to_path_buf) else {
        return;
    };
    let folder = session.settings.ai_folder().to_owned();
    let daily = session.settings.daily_folder().to_owned();
    let rel = assistant::instructions_rel(&folder);
    let made =
        cx.background_spawn(async move { assistant::ensure_instructions(&root, &folder, &daily) });
    cx.spawn(async move |cx| {
        let made = made.await;
        cx.update(|cx| match made {
            Ok(_) => {
                look(false, cx);
                then(rel, cx);
            }
            Err(error) => {
                eprintln!("russmd: {error}");
                cx.global_mut::<AiAccess>().said = Some(Said {
                    client: None,
                    problem: true,
                    text: error.to_string().into(),
                    settled: false,
                });
            }
        });
    })
    .detach();
}

//! The `russmd` command as Settings → Terminal shows it (the plan, section 3.30).
//!
//! `core::command` finds the link a terminal needs, makes it and takes it away. This keeps
//! what was last found, asked again when Settings opens and when its window comes forward,
//! since Homebrew or the user may have changed it meanwhile.
//!
//! Only an installed copy makes the link, for the reasons it alone opens at login
//! (`login_item`). A build with the `driver` feature can be given folders to use in place
//! of the real ones, `homebrew` and `local` in the folder `RUSSMD_DRIVER_COMMAND` names, so
//! that the pane can be tried in each state. macOS is then never asked for an
//! administrator.

use std::path::PathBuf;

use gpui_kit::{App, AppContext, BorrowAppContext, Global, SharedString, Task};
use russmd_core::command::{self, Folders, Link, Refused};
use russmd_core::login::{self, LoginItem};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    Link(Link),
    /// This copy cannot make one: it is not the installed app.
    NotInstalled,
    /// Nor can one macOS is running from a temporary place.
    Translocated,
}

pub struct TerminalCommand {
    pub found: Found,
    /// Why the last change was not made.
    pub problem: Option<SharedString>,
    /// A change is being made, or macOS is asking for a password.
    pub changing: bool,
    working: Option<Task<()>>,
}

impl Global for TerminalCommand {}

#[derive(Clone, Copy, PartialEq)]
enum Change {
    Install,
    Remove,
}

pub fn init(cx: &mut App) {
    cx.set_global(TerminalCommand {
        found: Found::NotInstalled,
        problem: None,
        changing: false,
        working: None,
    });
}

/// Looks again, off the main thread.
pub fn refresh(cx: &mut App) {
    if !cx.global::<TerminalCommand>().changing {
        run(None, cx);
    }
}

pub fn install(cx: &mut App) {
    change(Change::Install, cx);
}

pub fn remove(cx: &mut App) {
    change(Change::Remove, cx);
}

fn change(change: Change, cx: &mut App) {
    if cx.global::<TerminalCommand>().changing {
        return;
    }
    cx.update_global::<TerminalCommand, _>(|state, _| {
        state.changing = true;
        state.problem = None;
    });
    run(Some(change), cx);
}

fn run(change: Option<Change>, cx: &mut App) {
    let asked = cx.background_spawn(async move {
        let place = place();
        let refused = match (&place, change) {
            (Ok(place), Some(Change::Install)) => {
                command::install(&place.program, &place.folders, place.may_ask).err()
            }
            (Ok(place), Some(Change::Remove)) => {
                command::remove(&place.program, &place.folders, place.may_ask).err()
            }
            _ => None,
        };
        let found = match place {
            Ok(place) => Found::Link(command::find(&place.program, &place.folders)),
            Err(why) => why,
        };
        (found, refused)
    });
    let working = cx.spawn(async move |cx| {
        let (found, refused) = asked.await;
        cx.update(|cx| {
            let state = cx.global::<TerminalCommand>();
            if change.is_none() && state.found == found {
                return;
            }
            cx.update_global::<TerminalCommand, _>(|state, _| {
                state.found = found;
                if change.is_some() {
                    state.changing = false;
                    // A password box that was closed is an answer and not a problem.
                    state.problem = match refused {
                        Some(Refused::Because(reason)) => Some(reason.into()),
                        Some(Refused::Cancelled) | None => None,
                    };
                }
            });
        });
    });
    cx.global_mut::<TerminalCommand>().working = Some(working);
}

struct Place {
    program: PathBuf,
    folders: Folders,
    may_ask: bool,
}

/// Where this copy's program and the links are, or why it cannot make one.
fn place() -> Result<Place, Found> {
    let app = std::env::current_exe().map_err(|_| Found::NotInstalled)?;
    let program = command::beside(&app).ok_or(Found::NotInstalled)?;
    if let Some(folders) = stand_in() {
        return Ok(Place {
            program,
            folders,
            may_ask: false,
        });
    }
    if cfg!(debug_assertions) {
        return Err(Found::NotInstalled);
    }
    match login::unavailable(&app) {
        None => Ok(Place {
            program,
            folders: Folders::default(),
            may_ask: true,
        }),
        Some(LoginItem::Translocated) => Err(Found::Translocated),
        Some(_) => Err(Found::NotInstalled),
    }
}

#[cfg(feature = "driver")]
fn stand_in() -> Option<Folders> {
    let folder = PathBuf::from(std::env::var_os("RUSSMD_DRIVER_COMMAND")?);
    Some(Folders {
        homebrew: folder.join("homebrew"),
        own: folder.join("local"),
    })
}

#[cfg(not(feature = "driver"))]
fn stand_in() -> Option<Folders> {
    None
}

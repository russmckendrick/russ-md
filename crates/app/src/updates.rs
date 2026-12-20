//! Updates (the plan, section 10).
//!
//! `russmd_core::update` does the work: it asks GitHub for the latest release, downloads
//! and checks its disk image, and puts the new app in place. This holds what the app
//! shows of it, in one global that the main window's callout and Settings both read, and
//! runs each step off the main thread.
//!
//! The app looks by itself a few seconds after it opens and once a day after that, while
//! the setting is on, and whenever Check for Updates is chosen. Only an installed copy
//! looks: a release build running from an app bundle. A copy the Homebrew cask installed
//! is told of a new release and given the command that updates it; any other installed
//! copy can download the release and replace itself, then restart.
//!
//! A build with the `driver` feature can be given a stand-in for GitHub with
//! `RUSSMD_DRIVER_UPDATE`, set to `available`, `homebrew`, `latest`, `failed` or
//! `refused`, so that each state can be looked at without a release or a network. With
//! `available`, Install Update pretends to download for a few seconds and then says the
//! update is ready; `refused` does the same and then fails as a bad signature would.
//! The stand-in is not in a build without the feature.

use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::{App, AppContext, BorrowAppContext, ClipboardItem, Global, SharedString, Task};
use russmd_core::update::{self, Install, Release, Version};

use crate::session::Session;

/// How long after the app opens it first looks, so that looking is not part of opening.
const FIRST_LOOK: Duration = Duration::from_secs(8);
/// How often it looks after that, while it is open.
const LOOK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);

/// Where an update is.
#[derive(Clone, Debug)]
pub enum Phase {
    /// Nothing has been looked for since the app opened.
    Idle,
    Checking,
    /// This is the latest version.
    Latest,
    Available(Release),
    Downloading {
        release: Release,
        received: u64,
        /// In bytes, when the server says.
        total: Option<u64>,
    },
    /// Downloaded and checked against its checksum; its app is being checked and put in
    /// place.
    Installing(Release),
    /// In place: a restart starts it.
    Ready(Release),
    Failed {
        /// The release that could not be installed, or `None` when looking failed.
        release: Option<Release>,
        problem: SharedString,
    },
}

impl Phase {
    /// The release this phase is about, if any.
    pub fn release(&self) -> Option<&Release> {
        match self {
            Phase::Available(release)
            | Phase::Installing(release)
            | Phase::Ready(release)
            | Phase::Downloading { release, .. } => Some(release),
            Phase::Failed { release, .. } => release.as_ref(),
            Phase::Idle | Phase::Checking | Phase::Latest => None,
        }
    }

    /// Whether something is under way, so that another step waits.
    pub fn busy(&self) -> bool {
        matches!(
            self,
            Phase::Checking | Phase::Downloading { .. } | Phase::Installing(_)
        )
    }
}

/// What the app knows of updates.
pub struct Updates {
    /// How this copy was installed.
    pub install: Install,
    /// The version of this build.
    pub current: Option<Version>,
    pub phase: Phase,
    /// Whether the phase came from Check for Updates rather than from the app looking by
    /// itself: then even "this is the latest version" is said.
    pub asked: bool,
    cache_dir: PathBuf,
    working: Vec<Task<()>>,
    _looking: Option<Task<()>>,
}

impl Global for Updates {}

impl Updates {
    pub fn global(cx: &App) -> &Updates {
        cx.global::<Updates>()
    }

    /// The bundle this copy runs from, if it replaces itself.
    fn bundle(&self) -> Option<&Path> {
        match &self.install {
            Install::Direct(bundle) => Some(bundle),
            _ => None,
        }
    }
}

/// How this copy was installed. A development build is never updated.
fn install_kind() -> Install {
    if let Some(stand_in) = stand_in::kind() {
        return stand_in;
    }
    if cfg!(debug_assertions) {
        return Install::NotInstalled;
    }
    let prefixes: Vec<&Path> = update::BREW_PREFIXES.iter().map(Path::new).collect();
    match std::env::current_exe() {
        Ok(executable) => update::install_kind(&executable, &prefixes),
        Err(_) => Install::NotInstalled,
    }
}

/// Sets up the state, and starts looking now and then if this copy can be updated.
pub fn init(cx: &mut App) {
    let install = install_kind();
    let looking = install.can_check().then(|| {
        cx.spawn(async move |cx| {
            let mut wait = FIRST_LOOK;
            loop {
                cx.background_executor().timer(wait).await;
                wait = LOOK_EVERY;
                cx.update(|cx| {
                    let on = Session::global(cx).settings.check_for_updates;
                    // A release already found, or one being installed, is not looked for
                    // again: the callout for it stays as it is.
                    let idle = matches!(
                        Updates::global(cx).phase,
                        Phase::Idle | Phase::Latest | Phase::Failed { release: None, .. }
                    );
                    if on && idle {
                        check(false, cx);
                    }
                });
            }
        })
    });
    cx.set_global(Updates {
        install,
        current: Version::current(),
        phase: Phase::Idle,
        asked: false,
        cache_dir: Session::global(cx).cache_dir.join("Updates"),
        working: Vec::new(),
        _looking: looking,
    });
}

fn set_phase(phase: Phase, asked: bool, cx: &mut App) {
    cx.update_global::<Updates, _>(|updates, _| {
        updates.phase = phase;
        updates.asked = asked;
    });
}

/// Looks for a newer release, off the main thread. `asked` is true when the user chose
/// Check for Updates.
pub fn check(asked: bool, cx: &mut App) {
    let updates = Updates::global(cx);
    if updates.phase.busy() {
        return;
    }
    match &updates.install {
        Install::Direct(_) | Install::Homebrew(_) => {}
        Install::NotInstalled => {
            set_phase(
                Phase::Failed {
                    release: None,
                    problem: "Only the installed app is updated, and this copy is run from a \
                              build folder"
                        .into(),
                },
                asked,
                cx,
            );
            return;
        }
        Install::Translocated => {
            set_phase(
                Phase::Failed {
                    release: None,
                    problem: "macOS is running this copy from a temporary place. Move Russ.MD \
                              to your Applications folder and open it from there to update it"
                        .into(),
                },
                asked,
                cx,
            );
            return;
        }
    }
    let current = updates.current;
    set_phase(Phase::Checking, asked, cx);
    let looked = cx.background_spawn(async move {
        match stand_in::check() {
            Some(answer) => answer,
            None => update::check(),
        }
    });
    let working = cx.spawn(async move |cx| {
        let answer = looked.await;
        cx.update(|cx| {
            let phase = match (answer, current) {
                (Ok(release), Some(current)) if release.is_newer_than(current) => {
                    Phase::Available(release)
                }
                (Ok(_), _) => Phase::Latest,
                (Err(error), _) => Phase::Failed {
                    release: None,
                    problem: error.to_string().into(),
                },
            };
            set_phase(phase, asked, cx);
        });
    });
    cx.global_mut::<Updates>().working = vec![working];
}

/// What the download says while it runs.
enum Heard {
    Progress(u64, Option<u64>),
    /// The download is done and checked; the app in it is being put in place.
    Installing,
}

/// Downloads the release that was found and puts it in place of this copy, off the main
/// thread. Only a copy that replaces itself does this.
pub fn install(cx: &mut App) {
    let updates = Updates::global(cx);
    let (Phase::Available(release)
    | Phase::Failed {
        release: Some(release),
        ..
    }) = updates.phase.clone()
    else {
        return;
    };
    let Some(bundle) = updates.bundle().map(Path::to_path_buf) else {
        return;
    };
    let folder = updates.cache_dir.clone();
    set_phase(
        Phase::Downloading {
            release: release.clone(),
            received: 0,
            total: Some(release.image.size).filter(|size| *size > 0),
        },
        true,
        cx,
    );

    let (sender, receiver) = async_channel::unbounded::<Heard>();
    let wanted = release.clone();
    let done = cx.background_spawn(async move {
        if let Some(answer) = stand_in::install(&sender) {
            return answer;
        }
        // A step of the progress is sent for each whole percent, or each megabyte when
        // the size is not known, so that the window is not redrawn for every packet.
        let mut last = u64::MAX;
        let image = update::download(&wanted, &folder, &mut |received, total| {
            let step = match total {
                Some(total) if total > 0 => received.saturating_mul(100) / total,
                _ => received / (1024 * 1024),
            };
            if step != last {
                last = step;
                let _ = sender.try_send(Heard::Progress(received, total));
            }
        })?;
        let _ = sender.try_send(Heard::Installing);
        update::install(&image, &bundle, wanted.version)?;
        // The image is not needed once it is in place.
        let _ = std::fs::remove_file(&image);
        Ok(())
    });
    let progress = cx.spawn(async move |cx| {
        while let Ok(heard) = receiver.recv().await {
            cx.update(|cx| {
                cx.update_global::<Updates, _>(|updates, _| {
                    let Some(release) = updates.phase.release().cloned() else {
                        return;
                    };
                    match heard {
                        Heard::Progress(received, total) => {
                            if let Phase::Downloading { .. } = updates.phase {
                                // GitHub's size stands in when the server does not say.
                                let total =
                                    total.or(Some(release.image.size)).filter(|size| *size > 0);
                                updates.phase = Phase::Downloading {
                                    release,
                                    received,
                                    total,
                                };
                            }
                        }
                        Heard::Installing => updates.phase = Phase::Installing(release),
                    }
                });
            });
        }
    });
    let finished = cx.spawn(async move |cx| {
        let answer = done.await;
        cx.update(|cx| {
            let phase = match answer {
                Ok(()) => Phase::Ready(release),
                Err(error) => Phase::Failed {
                    release: Some(release),
                    problem: error.to_string().into(),
                },
            };
            set_phase(phase, true, cx);
        });
    });
    cx.global_mut::<Updates>().working = vec![progress, finished];
}

/// Quits and opens the copy that is now in place. What is open is saved on the way out,
/// as it is for Quit.
pub fn restart(cx: &mut App) {
    let updates = Updates::global(cx);
    if !matches!(updates.phase, Phase::Ready(_)) {
        return;
    }
    let Some(bundle) = updates.bundle().map(Path::to_path_buf) else {
        return;
    };
    if stand_in::restart() {
        return;
    }
    cx.set_restart_path(bundle);
    cx.restart();
}

/// Puts the command that updates a Homebrew install on the clipboard.
pub fn copy_command(cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(
        update::UPGRADE_COMMAND.to_owned(),
    ));
}

/// Opens the release's page, with its notes, or the latest release's.
pub fn open_release_page(cx: &mut App) {
    let page = Updates::global(cx)
        .phase
        .release()
        .map_or(update::RELEASES_PAGE.to_owned(), |release| {
            release.page.clone()
        });
    cx.open_url(&page);
}

/// The percentage downloaded, when the size is known.
pub fn percent(received: u64, total: Option<u64>) -> Option<u64> {
    total
        .filter(|total| *total > 0)
        .map(|total| (received.saturating_mul(100) / total).min(100))
}

#[cfg(not(feature = "driver"))]
mod stand_in {
    use russmd_core::Result;
    use russmd_core::update::{Install, Release};

    pub fn kind() -> Option<Install> {
        None
    }

    pub fn check() -> Option<Result<Release>> {
        None
    }

    pub fn install(_: &async_channel::Sender<super::Heard>) -> Option<Result<()>> {
        None
    }

    pub fn restart() -> bool {
        false
    }
}

#[cfg(feature = "driver")]
mod stand_in {
    use std::path::PathBuf;
    use std::time::Duration;

    use russmd_core::update::{Asset, Install, RELEASES_PAGE, Release, Version, image_name};
    use russmd_core::{Error, Result};

    use super::Heard;

    fn mode() -> Option<String> {
        std::env::var("RUSSMD_DRIVER_UPDATE").ok()
    }

    pub fn kind() -> Option<Install> {
        let bundle = PathBuf::from("/Applications/Russ.MD.app");
        mode().map(|mode| match mode.as_str() {
            "homebrew" => Install::Homebrew(bundle),
            _ => Install::Direct(bundle),
        })
    }

    fn release() -> Release {
        let version = Version {
            major: 9,
            minor: 9,
            patch: 9,
        };
        let name = image_name(version);
        Release {
            version,
            page: RELEASES_PAGE.to_owned(),
            image: Asset {
                url: format!("https://example.com/{name}"),
                name: name.clone(),
                size: 35 * 1024 * 1024,
            },
            checksum: Some(Asset {
                url: format!("https://example.com/{name}.sha256"),
                name: format!("{name}.sha256"),
                size: 90,
            }),
        }
    }

    pub fn check() -> Option<Result<Release>> {
        let mode = mode()?;
        std::thread::sleep(Duration::from_millis(600));
        Some(match mode.as_str() {
            "latest" => Ok(Release {
                version: Version::current()?,
                ..release()
            }),
            "failed" => Err(Error::Update {
                action: "look for an update",
                detail: "The Internet connection appears to be offline.".to_owned(),
            }),
            _ => Ok(release()),
        })
    }

    pub fn install(sender: &async_channel::Sender<Heard>) -> Option<Result<()>> {
        let mode = mode()?;
        let total = release().image.size;
        for step in 1..=20 {
            std::thread::sleep(Duration::from_millis(150));
            let _ = sender.try_send(Heard::Progress(total * step / 20, Some(total)));
        }
        let _ = sender.try_send(Heard::Installing);
        std::thread::sleep(Duration::from_millis(800));
        Some(match mode.as_str() {
            "refused" => Err(Error::Update {
                action: "install the update",
                detail: "the new app is signed by team ABCDE12345, not 2X7Q9MS6KD".to_owned(),
            }),
            _ => Ok(()),
        })
    }

    pub fn restart() -> bool {
        if mode().is_some() {
            eprintln!("russmd: update: would restart into /Applications/Russ.MD.app");
            return true;
        }
        false
    }
}

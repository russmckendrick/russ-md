//! What the app says about an update, and where (the plan, section 3.15; the design
//! document, section 7.15).
//!
//! - A release the app found by itself is said in a notification, with Install Update,
//!   or Copy Command for a copy Homebrew installed. One found by Check for Updates is
//!   said in an alert, since the user is waiting for the answer.
//! - "Russ.MD is up to date", and a look that failed, are said in an alert, and only
//!   when Check for Updates was chosen.
//! - The download and the install are not said anywhere but in the sidebar's update row
//!   and in Settings, which show how far they have got.
//! - An update that is installed is said in a notification, with Restart.
//! - One that could not be installed is said in an alert, with Open Release Page.
//!
//! The sidebar's row (in `workspace::updating`) shows every step until the update is
//! done, so a notification the user did not see, or has turned off, is not lost.
//!
//! What is said is said once, by the app and not by each window: a step is told when it
//! changes, and the download's progress is not a change.

use gpui_kit::{App, BorrowAppContext, Global};
use russmd_core::lang;
use russmd_core::update::{Install, UPGRADE_COMMAND, Version};

use crate::actions::{CopyUpgradeCommand, InstallUpdate, OpenReleasePage};
use crate::notices::{self, Answer, Button, Level};
use crate::updates::{self, Phase, Updates};

/// The step of an update that was last told.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    Latest,
    Available(Version),
    Working(Version),
    Ready(Version),
    Failed(Option<Version>),
}

#[derive(Default)]
struct Told {
    last: Option<Step>,
}

impl Global for Told {}

/// Starts telling of updates as they happen. Called once, after `updates::init`.
pub fn init(cx: &mut App) {
    cx.set_global(Told::default());
    cx.observe_global::<Updates>(tell).detach();
}

/// The step the app is at, if it is one that is told of.
fn step(updates: &Updates) -> Option<Step> {
    Some(match &updates.phase {
        Phase::Idle | Phase::Checking => return None,
        Phase::Latest => Step::Latest,
        Phase::Available(release) => Step::Available(release.version),
        Phase::Downloading { release, .. } | Phase::Installing(release) => {
            Step::Working(release.version)
        }
        Phase::Ready(release) => Step::Ready(release.version),
        Phase::Failed { release, .. } => Step::Failed(release.as_ref().map(|r| r.version)),
    })
}

/// Tells of the step the update has reached, if it has not been told already.
fn tell(cx: &mut App) {
    let updates = Updates::global(cx);
    if let Phase::Checking = updates.phase {
        // A check that was asked for says what it finds, even if that was said before.
        if updates.asked {
            cx.update_global::<Told, _>(|told, _| told.last = None);
        }
        return;
    }
    let step = step(updates);
    if cx.global::<Told>().last == step {
        return;
    }
    let asked = updates.asked;
    cx.update_global::<Told, _>(|told, _| told.last = step.clone());
    match step {
        None => {}
        Some(Step::Latest) => {
            if asked {
                up_to_date(cx);
            }
        }
        Some(Step::Available(version)) => {
            if asked {
                offer(cx);
            } else {
                found(version, cx);
            }
        }
        Some(Step::Working(_)) => notices::withdraw(notices::UPDATE_TAG, cx),
        Some(Step::Ready(version)) => {
            notices::post(
                notices::UPDATE_TAG,
                lang::updates::russ_md_is_installed(version),
                lang::updates::restart_to_start_using_it_what(),
                &[Button::Restart],
                cx,
            );
        }
        Some(Step::Failed(release)) => {
            // A look the app made by itself that failed is not worth saying: it looks
            // again tomorrow. An install that failed always is.
            if release.is_some() || asked {
                failed(cx);
            }
        }
    }
}

/// What a click on the sidebar's update row says: the release that was found, or why it
/// could not be installed.
pub fn show(cx: &mut App) {
    match Updates::global(cx).phase {
        Phase::Available(_) => offer(cx),
        Phase::Failed { .. } => failed(cx),
        _ => {}
    }
}

/// The version that is running, in words.
fn current(updates: &Updates) -> String {
    updates.current.map_or_else(
        || lang::updates::this_version().to_owned(),
        |version| version.to_string(),
    )
}

/// A release the app found by itself, said in a notification.
fn found(version: Version, cx: &mut App) {
    let updates = Updates::global(cx);
    let homebrew = matches!(updates.install, Install::Homebrew(_));
    let current = current(updates);
    let (body, button) = if homebrew {
        (
            lang::updates::you_have_update_it_with_homebrew(&current),
            Button::CopyCommand,
        )
    } else {
        (lang::updates::you_have(&current), Button::InstallUpdate)
    };
    notices::post(
        notices::UPDATE_TAG,
        lang::common::russ_md_is_available(version),
        body,
        &[button],
        cx,
    );
}

/// The release that was found, in an alert with what can be done about it: what Check
/// for Updates says when there is one, and what a click on the sidebar's row says.
fn offer(cx: &mut App) {
    let updates = Updates::global(cx);
    let Phase::Available(release) = &updates.phase else {
        return;
    };
    let version = release.version;
    let homebrew = matches!(updates.install, Install::Homebrew(_));
    let current = current(updates);
    let (detail, first) = if homebrew {
        (
            lang::updates::you_have_russ_md_was_installed(&current, UPGRADE_COMMAND),
            lang::common::copy_command(),
        )
    } else {
        (
            lang::updates::you_have_installing_downloads_it_checks(&current),
            lang::common::install_update(),
        )
    };
    notices::alert(
        Level::Info,
        lang::common::russ_md_is_available(version),
        detail,
        &[
            Answer::Default(first),
            Answer::Other(lang::common::release_notes()),
            Answer::Cancel(lang::updates::later()),
        ],
        cx,
        move |chosen, cx| match chosen {
            0 if homebrew => cx.dispatch_action(&CopyUpgradeCommand),
            0 => cx.dispatch_action(&InstallUpdate),
            1 => cx.dispatch_action(&OpenReleasePage),
            _ => {}
        },
    );
}

fn up_to_date(cx: &mut App) {
    let current = current(Updates::global(cx));
    notices::alert(
        Level::Info,
        lang::updates::russ_md_is_up_to_date(),
        lang::updates::is_the_latest_version(&current),
        &[],
        cx,
        |_, _| {},
    );
}

/// What went wrong, in an alert: an install that failed, with Open Release Page, or a
/// look that failed. Also what a click on the sidebar's row says after a failed install.
fn failed(cx: &mut App) {
    let Phase::Failed { release, problem } = &Updates::global(cx).phase else {
        return;
    };
    let text = sentence(problem);
    match release.as_ref().map(|release| release.version) {
        Some(version) => notices::alert(
            Level::Warning,
            lang::updates::russ_md_could_not_be_installed(version),
            text,
            &[
                Answer::Default(lang::common::ok()),
                Answer::Other(lang::common::try_again()),
                Answer::Other(lang::updates::open_release_page()),
            ],
            cx,
            |chosen, cx| match chosen {
                1 => cx.dispatch_action(&InstallUpdate),
                2 => cx.dispatch_action(&OpenReleasePage),
                _ => {}
            },
        ),
        None => notices::alert(
            Level::Warning,
            lang::updates::russ_md_could_not_look_for(),
            text,
            &[],
            cx,
            |_, _| {},
        ),
    }
}

/// An error's message as a sentence: what follows "could not …:", with a capital and a
/// full stop.
fn sentence(problem: &str) -> String {
    // What such an error begins with, up to what was being done.
    let lead = lang::problems::could_not("\0", "");
    let could_not = lead.split('\0').next().unwrap_or_default();
    let detail = problem
        .split_once(": ")
        .filter(|(lead, _)| lead.starts_with(could_not))
        .map_or(problem, |(_, detail)| detail)
        .trim();
    let mut characters = detail.chars();
    let mut text: String = match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => String::new(),
    };
    if !text.ends_with(['.', '!', '?']) {
        text.push('.');
    }
    text
}

/// How far a download has got, in words.
pub fn progress(received: u64, total: Option<u64>) -> String {
    let megabytes = |bytes: u64| bytes.div_ceil(1024 * 1024);
    match (updates::percent(received, total), total) {
        (Some(percent), Some(total)) => {
            lang::updates::percent_of_megabytes(megabytes(total), percent)
        }
        _ => lang::updates::mb_so_far(megabytes(received)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_problem_is_said_as_a_sentence() {
        assert_eq!(
            sentence("could not look for an update: no release has been published yet"),
            "No release has been published yet."
        );
        assert_eq!(
            sentence("Only the installed app is updated"),
            "Only the installed app is updated."
        );
        assert_eq!(
            sentence("could not install the update: it failed."),
            "It failed."
        );
    }

    #[test]
    fn progress_is_said_in_megabytes() {
        let mb = 1024 * 1024;
        assert_eq!(progress(0, Some(35 * mb)), "0% of 35 MB");
        assert_eq!(progress(35 * mb / 2, Some(35 * mb)), "50% of 35 MB");
        assert_eq!(progress(3 * mb, None), "3 MB so far");
    }
}

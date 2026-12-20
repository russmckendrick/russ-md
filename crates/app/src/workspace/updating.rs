//! The callout about an update (the plan, section 10; the design document, section 7.11).
//!
//! There is at most one. It says a new release is out, with a button that installs it or,
//! for a copy Homebrew installed, one that copies the command that updates it; then how
//! the download is going, and that the new version is ready, with a button that restarts
//! into it. A release the app found by itself is told of once: closing the callout puts
//! it away until there is something new to say. "This is the latest version", and a
//! check that failed, are said only when Check for Updates was chosen.

use gpui_kit::{Context, SharedString};
use russmd_core::theme::Status;
use russmd_core::update::{Install, UPGRADE_COMMAND, Version};

use super::Workspace;
use crate::actions::{CopyUpgradeCommand, InstallUpdate, OpenReleasePage, RestartToUpdate};
use crate::callout::Offer;
use crate::updates::{self, Phase, Updates};

/// Which callout about an update was last put up. A new one is put up when this changes;
/// while it is the same, the one showing is brought up to date, if it has not been closed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum UpdateTold {
    Latest,
    Available(Version),
    Downloading(Version),
    Installing(Version),
    Ready(Version),
    Failed(Option<Version>, SharedString),
}

/// What a callout says, from what the app knows.
struct Said {
    told: UpdateTold,
    status: Status,
    title: String,
    text: String,
    offer: Option<Offer>,
}

/// An error's message as a sentence: what follows "could not …:", with a capital and a
/// full stop.
fn sentence(problem: &str) -> String {
    let detail = problem
        .split_once(": ")
        .filter(|(lead, _)| lead.starts_with("could not"))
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

/// The command as it is shown: its words are not broken at a hyphen, as the cask's name
/// would otherwise be at the end of a line. What is copied is the command itself.
pub fn unbroken(command: &str) -> String {
    command
        .split(' ')
        .map(|word| {
            if word.starts_with('-') {
                word.to_owned()
            } else {
                word.replace('-', "\u{2011}")
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// How far a download has got, in words.
pub fn progress(received: u64, total: Option<u64>) -> String {
    let megabytes = |bytes: u64| bytes.div_ceil(1024 * 1024);
    match (updates::percent(received, total), total) {
        (Some(percent), Some(total)) => format!("{percent}% of {} MB", megabytes(total)),
        _ => format!("{} MB so far", megabytes(received)),
    }
}

fn said(updates: &Updates) -> Option<Said> {
    let asked = updates.asked;
    let homebrew = matches!(updates.install, Install::Homebrew(_));
    let current = updates
        .current
        .map_or_else(|| "this version".to_owned(), |version| version.to_string());
    Some(match &updates.phase {
        Phase::Idle | Phase::Checking => return None,
        Phase::Latest => {
            if !asked {
                return None;
            }
            Said {
                told: UpdateTold::Latest,
                status: Status::Success,
                title: "Russ.MD is up to date".to_owned(),
                text: format!("{current} is the latest version."),
                offer: None,
            }
        }
        Phase::Available(release) => {
            let version = release.version;
            let (text, offer) = if homebrew {
                (
                    format!(
                        "You have {current}. Russ.MD was installed with Homebrew, so update \
                         it there: {}",
                        unbroken(UPGRADE_COMMAND)
                    ),
                    Offer::action_button("Copy Command", CopyUpgradeCommand),
                )
            } else {
                (
                    format!(
                        "You have {current}. Installing downloads it, checks it and puts it \
                         in place of this copy."
                    ),
                    Offer::action_button("Install Update", InstallUpdate),
                )
            };
            Said {
                told: UpdateTold::Available(version),
                status: Status::Info,
                title: format!("Russ.MD {version} is available"),
                text,
                offer: Some(offer),
            }
        }
        Phase::Downloading {
            release,
            received,
            total,
        } => Said {
            told: UpdateTold::Downloading(release.version),
            status: Status::Info,
            title: format!("Downloading Russ.MD {}", release.version),
            text: format!("{}.", progress(*received, *total)),
            offer: None,
        },
        Phase::Installing(release) => Said {
            told: UpdateTold::Installing(release.version),
            status: Status::Info,
            title: format!("Installing Russ.MD {}", release.version),
            text: "Checking its signature and putting it in place.".to_owned(),
            offer: None,
        },
        Phase::Ready(release) => Said {
            told: UpdateTold::Ready(release.version),
            status: Status::Success,
            title: format!("Russ.MD {} is installed", release.version),
            text: "Restart to start using it. What you have open is saved first.".to_owned(),
            offer: Some(Offer::action_button("Restart", RestartToUpdate)),
        },
        Phase::Failed { release, problem } => {
            // A failed look the app made by itself is not worth a callout: it looks
            // again tomorrow. An install that failed always is.
            if release.is_none() && !asked {
                return None;
            }
            let version = release.as_ref().map(|release| release.version);
            Said {
                told: UpdateTold::Failed(version, problem.clone()),
                status: Status::Warning,
                title: match version {
                    Some(version) => format!("Russ.MD {version} could not be installed"),
                    None => "Russ.MD could not look for updates".to_owned(),
                },
                text: sentence(problem),
                offer: version.map(|_| Offer::action_button("Open Release Page", OpenReleasePage)),
            }
        }
    })
}

impl Workspace {
    /// Brings the callout about an update in line with what the app knows.
    pub(super) fn tell_of_update(&mut self, cx: &mut Context<Self>) {
        let updates = Updates::global(cx);
        if let Phase::Checking = updates.phase {
            // A check that was asked for says what it finds, even if that was said before.
            if updates.asked {
                self.update_told = None;
            }
            return;
        }
        let Some(said) = said(updates) else {
            if self.callouts.iter().any(|callout| callout.update) {
                self.callouts.retain(|callout| !callout.update);
                cx.notify();
            }
            self.update_told = None;
            return;
        };
        if self.update_told.as_ref() == Some(&said.told) {
            if let Some(callout) = self.callouts.iter_mut().find(|callout| callout.update) {
                callout.text = said.text.into();
                cx.notify();
            }
            return;
        }
        self.callouts.retain(|callout| !callout.update);
        self.call_out(said.status, said.title, said.text, said.offer, cx);
        if let Some(callout) = self.callouts.last_mut() {
            callout.update = true;
        }
        self.update_told = Some(said.told);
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

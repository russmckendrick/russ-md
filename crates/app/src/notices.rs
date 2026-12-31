//! What the app has to tell the user that is not about the note in front of them (the
//! design document, section 7.15).
//!
//! Two kinds, both the system's own:
//!
//! - A **notification**, in macOS's Notification Centre, for what happened while the user
//!   was doing something else: a release the app found by itself, an update that has
//!   finished installing, an export that is written, a todo that is due
//!   ([`crate::reminders`]), words that another app's Services menu added
//!   ([`crate::services`]). It may carry a button.
//! - An **alert**, the system's sheet on the window in front, for the answer to something
//!   the user has just asked for: Check for Updates, an export that could not be made,
//!   a note put back under a new name.
//!
//! A callout above the note (section 7.11) is kept for what is about the note itself.
//!
//! macOS shows notifications only for an app run from its bundle, and only once the user
//! has allowed them. A development build is not in a bundle, so there [`post`] says it
//! could not and the caller says the same thing in an alert, or relies on the sidebar's
//! update row. Whether the user has turned notifications off is not something macOS tells
//! an app without asking, so what a notification says is never the only place it is said
//! when it matters: an update also shows in the sidebar and in Settings.
//!
//! A build with the `driver` feature prints every notification and alert to standard
//! error as it is made, since the driver cannot see either, and with
//! `RUSSMD_DRIVER_ALERT` set to a button's number answers an alert with that button
//! without showing it. `RUSSMD_DRIVER_NOTIFICATION` set to a button's id presses that
//! button on every notification that has it.

use russmd_core::lang;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use gpui_kit::{
    App, PromptButton, PromptLevel, SharedString, SystemNotification, SystemNotificationAction,
};

use crate::actions::{
    CopyUpgradeCommand, InstallUpdate, RestartToUpdate, RevealInFinder, ShowMainWindow,
};
use crate::main_window;
use crate::reminders;
use crate::{capture, services};

/// A button on a notification, by what it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    InstallUpdate,
    CopyCommand,
    Restart,
    /// Shows in Finder the file named by the notification's tag.
    ShowInFinder,
    /// Ticks the todo a reminder is of.
    MarkAsDone,
    /// Gives a reminder again a little later.
    InTenMinutes,
    InAnHour,
}

const BUTTONS: [Button; 7] = [
    Button::InstallUpdate,
    Button::CopyCommand,
    Button::Restart,
    Button::ShowInFinder,
    Button::MarkAsDone,
    Button::InTenMinutes,
    Button::InAnHour,
];

impl Button {
    fn id(self) -> &'static str {
        match self {
            Button::InstallUpdate => "install-update",
            Button::CopyCommand => "copy-command",
            Button::Restart => "restart",
            Button::ShowInFinder => "show-in-finder",
            Button::MarkAsDone => "mark-as-done",
            Button::InTenMinutes => "in-ten-minutes",
            Button::InAnHour => "in-an-hour",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Button::InstallUpdate => lang::common::install_update(),
            Button::CopyCommand => lang::common::copy_command(),
            Button::Restart => lang::common::restart(),
            Button::ShowInFinder => lang::common::show_in_finder(),
            Button::MarkAsDone => lang::common::mark_as_done(),
            Button::InTenMinutes => lang::notices::remind_me_in_10_minutes(),
            Button::InAnHour => lang::notices::remind_me_in_an_hour(),
        }
    }

    fn from_id(id: &str) -> Option<Self> {
        BUTTONS.into_iter().find(|button| button.id() == id)
    }
}

/// The tag of the one notification about an update. A newer one replaces it.
pub const UPDATE_TAG: &str = "update";

/// What the tag of a notification about a saved file starts with. The file's path
/// follows, so that Show in Finder knows what to show.
const FILE_TAG: &str = "file:";

/// The tag of a notification about the file at `path`.
pub fn file_tag(path: &Path) -> String {
    format!("{FILE_TAG}{}", path.display())
}

/// Hears the buttons on the app's notifications. Called once, when the app starts.
pub fn init(cx: &mut App) {
    cx.on_system_notification_response(|response, cx| {
        answered(&response.tag, response.action_id.as_deref(), cx);
    });
}

/// What a click on a notification, or on one of its buttons, does: the button's named
/// action, or, for a click on the notification itself, the main window brought forward,
/// with today's note if it is about that.
fn answered(tag: &str, button: Option<&str>, cx: &mut App) {
    let button = button.and_then(Button::from_id);
    if reminders::answered(tag, button, cx) {
        return;
    }
    match button {
        Some(Button::InstallUpdate) => cx.dispatch_action(&InstallUpdate),
        Some(Button::CopyCommand) => cx.dispatch_action(&CopyUpgradeCommand),
        Some(Button::Restart) => cx.dispatch_action(&RestartToUpdate),
        Some(Button::ShowInFinder) => {
            if let Some(path) = tag.strip_prefix(FILE_TAG) {
                cx.dispatch_action(&RevealInFinder {
                    path: PathBuf::from(path),
                });
            }
        }
        None if tag == services::TAG => capture::show_today(cx),
        Some(Button::MarkAsDone | Button::InTenMinutes | Button::InAnHour) | None => {
            cx.dispatch_action(&ShowMainWindow)
        }
    }
}

/// Whether this copy runs from an app bundle, which macOS needs before it shows the
/// app's notifications: its program is in `Contents/MacOS`, beside `Contents/Info.plist`.
fn in_bundle() -> bool {
    static IN_BUNDLE: OnceLock<bool> = OnceLock::new();
    *IN_BUNDLE.get_or_init(|| {
        let Ok(program) = std::env::current_exe() else {
            return false;
        };
        let Some(macos) = program.parent() else {
            return false;
        };
        let Some(contents) = macos.parent() else {
            return false;
        };
        macos.file_name().is_some_and(|name| name == "MacOS")
            && contents.file_name().is_some_and(|name| name == "Contents")
            && contents.join("Info.plist").is_file()
    })
}

/// Posts a notification. A newer one with the same tag takes its place. Says whether it
/// could be posted: not in a development build, which is not in a bundle. Whether the
/// user has allowed notifications is not known, and a notification they have not allowed
/// is quietly not shown.
pub fn post(
    tag: impl Into<SharedString>,
    title: impl Into<SharedString>,
    body: impl Into<SharedString>,
    buttons: &[Button],
    cx: &App,
) -> bool {
    let (tag, title, body) = (tag.into(), title.into(), body.into());
    #[cfg(feature = "driver")]
    eprintln!(
        "russmd: notification: {title} | {body} | {}",
        buttons
            .iter()
            .map(|button| button.label())
            .collect::<Vec<_>>()
            .join(", ")
    );
    #[cfg(feature = "driver")]
    if let Some(id) = std::env::var("RUSSMD_DRIVER_NOTIFICATION")
        .ok()
        .filter(|id| buttons.iter().any(|button| button.id() == id))
    {
        let tag = tag.clone();
        cx.spawn(async move |cx| cx.update(|cx| answered(&tag, Some(&id), cx)))
            .detach();
    }
    if !in_bundle() {
        return false;
    }
    cx.show_system_notification(SystemNotification {
        tag,
        title,
        body,
        actions: buttons
            .iter()
            .map(|button| SystemNotificationAction {
                id: button.id().into(),
                label: button.label().into(),
            })
            .collect(),
    });
    true
}

/// Takes a notification away from Notification Centre, if it is still there: one that
/// no longer holds, such as a release that is now being installed.
pub fn withdraw(tag: &str, cx: &App) {
    if in_bundle() {
        cx.dismiss_system_notification(tag).detach();
    }
}

/// One button of an alert.
pub enum Answer {
    /// The button that is pressed with `↩`. Its number is 0, and it is the first given.
    Default(&'static str),
    /// Another button.
    Other(&'static str),
    /// The button that is pressed with `⎋`, which does nothing.
    Cancel(&'static str),
}

impl Answer {
    #[cfg_attr(not(feature = "driver"), allow(dead_code))]
    fn label(&self) -> &'static str {
        match self {
            Answer::Default(label) | Answer::Other(label) | Answer::Cancel(label) => label,
        }
    }

    fn button(&self) -> PromptButton {
        match self {
            Answer::Default(label) => PromptButton::ok(*label),
            Answer::Other(label) => PromptButton::new(*label),
            Answer::Cancel(label) => PromptButton::cancel(*label),
        }
    }
}

/// How serious an alert is, which is the icon macOS gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Warning,
    Error,
}

/// Shows the system's alert on the window in front, or on the main window when none of
/// the app's windows is, and hands the number of the button pressed to `then`. With no
/// window open at all the alert is said in a notification instead, without its buttons.
pub fn alert(
    level: Level,
    message: impl Into<String>,
    detail: impl Into<String>,
    answers: &[Answer],
    cx: &mut App,
    then: impl FnOnce(usize, &mut App) + 'static,
) {
    let (message, detail) = (message.into(), detail.into());
    #[cfg(feature = "driver")]
    {
        eprintln!(
            "russmd: alert: {message} | {detail} | {}",
            answers
                .iter()
                .map(Answer::label)
                .collect::<Vec<_>>()
                .join(", ")
        );
        let chosen = std::env::var("RUSSMD_DRIVER_ALERT")
            .ok()
            .and_then(|answer| answer.parse::<usize>().ok());
        if let Some(chosen) = chosen {
            then(chosen, cx);
            return;
        }
    }
    let level = match level {
        Level::Info => PromptLevel::Info,
        Level::Warning => PromptLevel::Warning,
        Level::Error => PromptLevel::Critical,
    };
    let buttons: Vec<PromptButton> = if answers.is_empty() {
        vec![PromptButton::ok(lang::common::ok())]
    } else {
        answers.iter().map(Answer::button).collect()
    };
    // The window in front may be the one handling the click that asked for this, and a
    // window cannot be reached while it is handling an event, so the alert waits until
    // it has finished.
    cx.defer(move |cx| {
        let shown = cx
            .active_window()
            .or_else(|| main_window::handle(cx))
            .and_then(|window| {
                window
                    .update(cx, |_, window, cx| {
                        let detail = (!detail.is_empty()).then_some(detail.as_str());
                        window.prompt(level, &message, detail, &buttons, cx)
                    })
                    .ok()
            });
        match shown {
            Some(answer) => cx
                .spawn(async move |cx| {
                    if let Ok(chosen) = answer.await {
                        cx.update(|cx| then(chosen, cx));
                    }
                })
                .detach(),
            None => {
                post("alert", message, detail, &[], cx);
            }
        }
    });
}

/// Says that a file was saved where the user asked, with Show in Finder: in a
/// notification, or in an alert where notifications cannot be shown.
pub fn saved(title: String, text: String, path: &Path, warning: bool, cx: &mut App) {
    if post(
        file_tag(path),
        title.clone(),
        text.clone(),
        &[Button::ShowInFinder],
        cx,
    ) {
        return;
    }
    let path = path.to_path_buf();
    let level = if warning { Level::Warning } else { Level::Info };
    alert(
        level,
        title,
        text,
        &[
            Answer::Default(lang::common::ok()),
            Answer::Other(lang::common::show_in_finder()),
        ],
        cx,
        move |chosen, cx| {
            if chosen == 1 {
                cx.dispatch_action(&RevealInFinder { path });
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_is_known_by_its_id() {
        for button in BUTTONS {
            assert_eq!(Button::from_id(button.id()), Some(button));
        }
        assert_eq!(
            Button::from_id("com.apple.UNNotificationDefaultActionIdentifier"),
            None
        );
    }

    #[test]
    fn a_file_tag_carries_its_path() {
        let path = Path::new("/Users/someone/Downloads/Project kickoff.pdf");
        assert_eq!(
            file_tag(path).strip_prefix(FILE_TAG),
            Some("/Users/someone/Downloads/Project kickoff.pdf")
        );
    }

    #[test]
    fn a_build_run_from_cargo_is_not_in_a_bundle() {
        assert!(!in_bundle());
    }
}

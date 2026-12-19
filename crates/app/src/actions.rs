//! Every user action, as a named GPUI action, so that a click, a menu item, a key binding
//! and (later) the palette all take the same path.

use std::path::PathBuf;

use gpui_kit::{Action, App, KeyBinding, PathPromptOptions, SharedString, actions};
use russmd_core::settings::{GLASS_DEFAULT, ThemeSlot};
use russmd_core::theme::Accent;

use crate::session::Session;
use crate::settings_window;

actions!(
    russmd,
    [
        /// Quit the app.
        Quit,
        /// Open the Settings window, or bring it to the front.
        OpenSettings,
        /// Close the Settings window.
        CloseSettings,
        /// Show or hide the choice of notes folder in Settings.
        ChangeNotesFolder,
        /// Put the window's glass back to its default opacity.
        ResetGlass,
        /// Ask for a notes folder with the system's folder panel.
        ChooseNotesFolder,
        /// Show today's daily note.
        ShowToday,
        /// List every note.
        ShowAllNotes,
        /// List the notes in the Inbox folder.
        ShowInbox,
    ]
);

/// Use one of the detected first-run locations as the notes folder.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct UseLocation {
    pub folder: PathBuf,
}

/// List the notes in a folder. The path is inside the notes folder.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ShowFolder {
    pub folder: PathBuf,
}

/// Open or close a folder in the sidebar tree.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct ToggleFolder {
    pub folder: PathBuf,
}

/// Show a note. The path is inside the notes folder.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct OpenNote {
    pub note: PathBuf,
}

/// Follow macOS between a light and a dark theme, or keep one theme.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetFollowSystem {
    pub follow: bool,
}

/// Choose a theme: the one theme, or the one for light or for dark when following macOS.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetTheme {
    pub slot: ThemeSlot,
    pub theme: SharedString,
}

/// Choose the accent colour.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetAccent {
    pub accent: Accent,
}

/// Set how opaque the window's glass is, in percent.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct SetGlass {
    pub percent: u8,
}

/// Show a file or folder in Finder.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = russmd, no_json)]
pub struct RevealInFinder {
    pub path: PathBuf,
}

/// Registers the actions that change the app as a whole, and their keys. They are handled
/// here, not in a view, so they work whichever window is in front and whatever has the
/// keyboard focus.
pub fn register(cx: &mut App) {
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.on_action(|_: &OpenSettings, cx| settings_window::open(cx));
    cx.on_action(|_: &CloseSettings, cx| settings_window::close(cx));
    cx.on_action(|_: &ChangeNotesFolder, cx| settings_window::toggle_folder_choice(cx));
    cx.on_action(|action: &UseLocation, cx| {
        settings_window::end_folder_choice(cx);
        Session::use_folder(action.folder.clone(), cx);
    });
    cx.on_action(|_: &ChooseNotesFolder, cx| choose_notes_folder(cx));
    cx.on_action(|action: &SetFollowSystem, cx| {
        let follow = action.follow;
        Session::change(cx, |session| {
            session.settings.follow_system = follow;
            session.theme_override = None;
        });
    });
    cx.on_action(|action: &SetTheme, cx| {
        let action = action.clone();
        Session::change(cx, |session| {
            session.settings.set_theme(action.slot, &action.theme);
            session.theme_override = None;
        });
    });
    cx.on_action(|action: &SetAccent, cx| {
        let accent = action.accent;
        Session::change(cx, |session| session.settings.accent = accent);
    });
    cx.on_action(|action: &SetGlass, cx| set_glass(action.percent, cx));
    cx.on_action(|_: &ResetGlass, cx| set_glass(GLASS_DEFAULT, cx));
    cx.on_action(|action: &RevealInFinder, cx| cx.reveal_path(&action.path));

    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-,", OpenSettings, None),
        KeyBinding::new("cmd-w", CloseSettings, Some(settings_window::KEY_CONTEXT)),
    ]);
}

fn set_glass(percent: u8, cx: &mut App) {
    Session::change(cx, |session| {
        session.settings.set_glass(percent);
        // As with the theme: a choice made in Settings replaces the option for this run.
        session.glass_override = None;
    });
}

/// Asks for a notes folder with the system's folder panel.
fn choose_notes_folder(cx: &mut App) {
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: Some("Use This Folder".into()),
    });
    cx.spawn(async move |cx| {
        let folder = match chosen.await {
            Ok(Ok(Some(mut paths))) => paths.pop(),
            // Cancelled, or the panel could not be shown.
            _ => None,
        };
        if let Some(folder) = folder {
            cx.update(|cx| {
                settings_window::end_folder_choice(cx);
                Session::use_folder(folder, cx);
            });
        }
    })
    .detach();
}

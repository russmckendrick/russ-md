//! Every user action, as a named GPUI action, so that a click, a menu item, a key binding
//! and (later) the palette all take the same path.

use std::path::PathBuf;

use gpui_kit::{Action, actions};

actions!(
    russmd,
    [
        /// Quit the app.
        Quit,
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

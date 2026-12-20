//! The menu bar.
//!
//! Every item sends a named action, the same one its key and the palette send. An item
//! that shows or hides something names what it would do next, as such items do on macOS,
//! so the bar is made again whenever one of those states changes.

use gpui_kit::{
    App, Menu, MenuItem, OsAction,
    component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo},
};

use crate::actions::{
    AddImageFromUrl, CloseWindow, DecreaseTextSize, ExportHtml, ExportPdf, FindInNote, FindNext,
    FindPrevious, FollowLink, IncreaseTextSize, NewFolder, NewNote, NextDay, OpenPalette,
    OpenSettings, PreviousDay, Quit, ResetTextSize, SearchNotes, ShowMainWindow, ShowToday,
    ToggleBold, ToggleCalendar, ToggleCapture, ToggleEditRead, ToggleFocusMode, ToggleItalic,
    ToggleNoteList, TogglePinOpenNote, ToggleSidebar, ToggleTaskAtCaret, TrashOpenNote,
};
use crate::layout;
use crate::pins;
use crate::session::Session;

/// What the items that show or hide something are named for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    /// The month calendar at the foot of the sidebar is expanded.
    pub calendar: bool,
    pub sidebar: bool,
    pub list: bool,
    /// The note on the sheet is pinned.
    pub pinned: bool,
}

/// Sets the menu bar from the state of the app as it is now.
pub fn refresh(cx: &mut App) {
    let columns = layout::get(cx);
    let shown = Shown {
        calendar: Session::global(cx).settings.show_calendar,
        sidebar: columns.sidebar,
        list: columns.list,
        pinned: pins::open_pinned(cx),
    };
    cx.set_menus(menus(shown));
}

/// "Show" or "Hide" before the name of something, by whether it is on show.
fn show_or_hide(shown: bool, what: &str) -> String {
    if shown {
        format!("Hide {what}")
    } else {
        format!("Show {what}")
    }
}

fn menus(shown: Shown) -> Vec<Menu> {
    let app = russmd_core::APP_NAME;
    vec![
        Menu {
            name: app.into(),
            items: vec![
                MenuItem::action("Settings…", OpenSettings),
                MenuItem::separator(),
                MenuItem::action(format!("Quit {app}"), Quit),
            ],
            disabled: false,
        },
        Menu {
            name: "File".into(),
            items: vec![
                MenuItem::action("New Note", NewNote),
                MenuItem::action("New Folder", NewFolder),
                MenuItem::action("Quick Capture", ToggleCapture),
                MenuItem::separator(),
                MenuItem::action("Close Window", CloseWindow),
                MenuItem::separator(),
                MenuItem::action("Export as Web Page…", ExportHtml),
                MenuItem::action("Export as PDF…", ExportPdf),
                MenuItem::separator(),
                MenuItem::action(
                    if shown.pinned {
                        "Unpin Note"
                    } else {
                        "Pin Note"
                    },
                    TogglePinOpenNote,
                ),
                MenuItem::action("Move to Trash", TrashOpenNote),
            ],
            disabled: false,
        },
        Menu {
            name: "Edit".into(),
            items: vec![
                MenuItem::os_action("Undo", Undo, OsAction::Undo),
                MenuItem::os_action("Redo", Redo, OsAction::Redo),
                MenuItem::separator(),
                MenuItem::os_action("Cut", Cut, OsAction::Cut),
                MenuItem::os_action("Copy", Copy, OsAction::Copy),
                MenuItem::os_action("Paste", Paste, OsAction::Paste),
                MenuItem::os_action("Select All", SelectAll, OsAction::SelectAll),
                MenuItem::separator(),
                MenuItem::action("Add Image from Address…", AddImageFromUrl),
                MenuItem::separator(),
                MenuItem::action("Find in Note", FindInNote),
                MenuItem::action("Find Next", FindNext),
                MenuItem::action("Find Previous", FindPrevious),
                MenuItem::separator(),
                MenuItem::action("Search All Notes", SearchNotes),
            ],
            disabled: false,
        },
        Menu {
            name: "Format".into(),
            items: vec![
                MenuItem::action("Bold", ToggleBold),
                MenuItem::action("Italic", ToggleItalic),
                MenuItem::separator(),
                MenuItem::action("Toggle Task", ToggleTaskAtCaret),
            ],
            disabled: false,
        },
        Menu {
            name: "View".into(),
            items: vec![
                MenuItem::action("Switch Between Edit and Read", ToggleEditRead),
                MenuItem::separator(),
                // The size of a note's text, which is a setting (Settings → Editor).
                MenuItem::action("Make Text Bigger", IncreaseTextSize),
                MenuItem::action("Make Text Smaller", DecreaseTextSize),
                MenuItem::action("Actual Size", ResetTextSize),
                MenuItem::separator(),
                MenuItem::action(show_or_hide(shown.sidebar, "Sidebar"), ToggleSidebar),
                MenuItem::action(show_or_hide(shown.list, "Note List"), ToggleNoteList),
                MenuItem::action(
                    if shown.sidebar || shown.list {
                        "Enter Focus Mode"
                    } else {
                        "Exit Focus Mode"
                    },
                    ToggleFocusMode,
                ),
                MenuItem::separator(),
                MenuItem::action(show_or_hide(shown.calendar, "Calendar"), ToggleCalendar),
            ],
            disabled: false,
        },
        Menu {
            name: "Go".into(),
            items: vec![
                MenuItem::action("Go to Note or Command…", OpenPalette),
                MenuItem::action("Follow Link", FollowLink),
                MenuItem::separator(),
                MenuItem::action("Today", ShowToday),
                MenuItem::separator(),
                MenuItem::action("Previous Day", PreviousDay),
                MenuItem::action("Next Day", NextDay),
            ],
            disabled: false,
        },
        Menu {
            name: "Window".into(),
            // Opens the main window again after it has been closed.
            items: vec![MenuItem::action(app, ShowMainWindow)],
            disabled: false,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names of the items of one menu, with `-` for a separator.
    fn names(menus: &[Menu], menu: &str) -> Vec<String> {
        menus
            .iter()
            .find(|candidate| candidate.name == menu)
            .map(|menu| {
                menu.items
                    .iter()
                    .map(|item| match item {
                        MenuItem::Action { name, .. } => name.to_string(),
                        MenuItem::Separator => "-".to_owned(),
                        _ => "?".to_owned(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    #[test]
    fn the_view_menu_names_what_each_item_would_do() {
        let all = Shown {
            calendar: false,
            sidebar: true,
            list: true,
            pinned: false,
        };
        assert!(names(&menus(all), "File").contains(&"Pin Note".to_owned()));
        assert_eq!(
            names(&menus(all), "View"),
            [
                "Switch Between Edit and Read",
                "-",
                "Make Text Bigger",
                "Make Text Smaller",
                "Actual Size",
                "-",
                "Hide Sidebar",
                "Hide Note List",
                "Enter Focus Mode",
                "-",
                "Show Calendar"
            ]
        );
        let sheet_alone = Shown {
            calendar: true,
            sidebar: false,
            list: false,
            pinned: true,
        };
        assert!(names(&menus(sheet_alone), "File").contains(&"Unpin Note".to_owned()));
        assert_eq!(
            names(&menus(sheet_alone), "View"),
            [
                "Switch Between Edit and Read",
                "-",
                "Make Text Bigger",
                "Make Text Smaller",
                "Actual Size",
                "-",
                "Show Sidebar",
                "Show Note List",
                "Exit Focus Mode",
                "-",
                "Hide Calendar"
            ]
        );
        let list_only = Shown {
            calendar: false,
            sidebar: false,
            list: true,
            pinned: false,
        };
        assert_eq!(names(&menus(list_only), "View")[8], "Enter Focus Mode");
    }
}

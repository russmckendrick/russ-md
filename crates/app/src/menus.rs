//! Context menus. They are native macOS menus (the design document, section 7.9), built
//! from a list of entries that each carry a named action.
//!
//! A build with the `driver` feature does not show them: a native menu runs its own
//! event loop, which the in-process driver cannot reach, so a test would hang on it.
//! Such a build keeps the entries instead, prints their labels, and binds keys that pick
//! one, so that what a menu item does can still be checked through the driver. The menu
//! itself, as macOS draws it, has to be looked at by a person.

use gpui_kit::{
    Action, App, Pixels, Point, SharedString, Window, component::native_menu::NativeMenu,
};

/// One line of a context menu.
pub enum Entry {
    Item {
        label: SharedString,
        action: Box<dyn Action>,
        disabled: bool,
        ticked: bool,
    },
    Separator,
    Submenu {
        label: SharedString,
        entries: Vec<Entry>,
    },
}

impl Entry {
    pub fn item(label: impl Into<SharedString>, action: impl Action) -> Entry {
        Entry::Item {
            label: label.into(),
            action: Box::new(action),
            disabled: false,
            ticked: false,
        }
    }

    /// One of a choice, with a tick if it is the one in force.
    pub fn ticked(label: impl Into<SharedString>, ticked: bool, action: impl Action) -> Entry {
        Entry::Item {
            label: label.into(),
            action: Box::new(action),
            disabled: false,
            ticked,
        }
    }

    pub fn disabled(label: impl Into<SharedString>, action: impl Action) -> Entry {
        Entry::Item {
            label: label.into(),
            action: Box::new(action),
            disabled: true,
            ticked: false,
        }
    }

    pub fn submenu(label: impl Into<SharedString>, entries: Vec<Entry>) -> Entry {
        Entry::Submenu {
            label: label.into(),
            entries,
        }
    }
}

/// Adds `entries` to a native menu. A separator at either end, or after another, is left
/// out, so callers can add groups without counting them.
#[cfg_attr(feature = "driver", allow(dead_code))]
pub fn fill(mut menu: NativeMenu, entries: Vec<Entry>) -> NativeMenu {
    let mut pending_separator = false;
    let mut any = false;
    for entry in entries {
        match entry {
            Entry::Separator => pending_separator = any,
            Entry::Item {
                label,
                action,
                disabled,
                ticked,
            } => {
                if std::mem::take(&mut pending_separator) {
                    menu = menu.separator();
                }
                menu = if ticked {
                    menu.menu_with_check(label, true, action)
                } else {
                    menu.menu_with_disabled(label, disabled, action)
                };
                any = true;
            }
            Entry::Submenu { label, entries } => {
                if entries.is_empty() {
                    continue;
                }
                if std::mem::take(&mut pending_separator) {
                    menu = menu.separator();
                }
                menu = menu.submenu(label, fill(NativeMenu::new(), entries));
                any = true;
            }
        }
    }
    menu
}

/// Shows `entries` as a context menu at `position`, in window coordinates.
#[cfg(not(feature = "driver"))]
pub fn show(entries: Vec<Entry>, position: Point<Pixels>, window: &mut Window, cx: &mut App) {
    fill(NativeMenu::new(), entries).show(position, window, cx);
}

/// What the editor's own context-menu hook returns: the menu to show.
#[cfg(not(feature = "driver"))]
pub fn for_editor(menu: NativeMenu, entries: Vec<Entry>, _: &mut App) -> NativeMenu {
    fill(menu, entries)
}

#[cfg(feature = "driver")]
pub use driver::{for_editor, pick, print, register, show};

#[cfg(feature = "driver")]
mod driver {
    use gpui_kit::{Global, KeyBinding};

    use super::*;

    /// Pick an entry of the menu that would be showing. Driver builds only.
    #[derive(Clone, Debug, PartialEq, Action)]
    #[action(namespace = russmd, no_json)]
    pub struct PickMenuEntry {
        /// Counted from 1, over the entries that can be picked, submenus flattened.
        pub index: usize,
    }

    /// The menu that would be showing.
    #[derive(Default)]
    struct Pending(Vec<Box<dyn Action>>);

    impl Global for Pending {}

    fn flatten(entries: Vec<Entry>, prefix: &str, into: &mut Vec<(String, Box<dyn Action>)>) {
        for entry in entries {
            match entry {
                Entry::Separator => {}
                Entry::Item {
                    label,
                    action,
                    disabled,
                    ticked,
                } => {
                    if !disabled {
                        let tick = if ticked { "✓ " } else { "" };
                        into.push((format!("{prefix}{tick}{label}"), action));
                    }
                }
                Entry::Submenu { label, entries } => {
                    flatten(entries, &format!("{prefix}{label} ▸ "), into);
                }
            }
        }
    }

    fn keep(entries: Vec<Entry>, cx: &mut App) {
        let mut flat = Vec::new();
        flatten(entries, "", &mut flat);
        let labels: Vec<String> = flat
            .iter()
            .enumerate()
            .map(|(index, (label, _))| format!("{} {label}", index + 1))
            .collect();
        eprintln!("russmd: menu: {}", labels.join(" | "));
        cx.set_global(Pending(
            flat.into_iter().map(|(_, action)| action).collect(),
        ));
    }

    pub fn show(entries: Vec<Entry>, _: Point<Pixels>, _: &mut Window, cx: &mut App) {
        keep(entries, cx);
    }

    /// Prints a menu that belongs to no window: the menu bar icon's.
    pub fn print(entries: Vec<Entry>, cx: &mut App) {
        keep(entries, cx);
    }

    /// An empty menu, which GPUI Kit does not show.
    pub fn for_editor(_: NativeMenu, entries: Vec<Entry>, cx: &mut App) -> NativeMenu {
        // The editor is being updated while it asks for its menu.
        cx.defer(move |cx| keep(entries, cx));
        NativeMenu::new()
    }

    pub fn register(cx: &mut App) {
        cx.set_global(Pending::default());
        // Entries 1 to 9, then a for 10, b for 11 and so on.
        const KEYS: [&str; 18] = [
            "ctrl-alt-shift-1",
            "ctrl-alt-shift-2",
            "ctrl-alt-shift-3",
            "ctrl-alt-shift-4",
            "ctrl-alt-shift-5",
            "ctrl-alt-shift-6",
            "ctrl-alt-shift-7",
            "ctrl-alt-shift-8",
            "ctrl-alt-shift-9",
            "ctrl-alt-shift-a",
            "ctrl-alt-shift-b",
            "ctrl-alt-shift-c",
            "ctrl-alt-shift-d",
            "ctrl-alt-shift-e",
            "ctrl-alt-shift-f",
            "ctrl-alt-shift-g",
            "ctrl-alt-shift-h",
            "ctrl-alt-shift-i",
        ];
        cx.bind_keys(
            KEYS.iter()
                .enumerate()
                .map(|(index, key)| KeyBinding::new(key, PickMenuEntry { index: index + 1 }, None)),
        );
        // Not a menu: the key that shows one callout of each kind.
        cx.bind_keys([KeyBinding::new(
            "ctrl-alt-shift-0",
            crate::actions::ShowSampleCallouts,
            None,
        )]);
    }

    /// Does what the picked entry of the kept menu does.
    pub fn pick(action: &PickMenuEntry, window: &mut Window, cx: &mut App) {
        let picked = cx
            .global::<Pending>()
            .0
            .get(action.index.wrapping_sub(1))
            .map(|action| action.boxed_clone());
        match picked {
            Some(picked) => {
                cx.set_global(Pending::default());
                window.dispatch_action(picked, cx);
            }
            None => eprintln!("russmd: menu: no entry {}", action.index),
        }
    }
}

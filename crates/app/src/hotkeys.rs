//! The system-wide shortcuts: one opens the capture panel over whatever app is in front,
//! one brings the main window forward on today's note (the plan, section 3.3), and one
//! opens the quick add box for a todo (section 3.14).
//!
//! They are registered with the `global-hotkey` crate, which uses Carbon's hot key API
//! and needs no Accessibility permission. A press arrives on a thread of the system's, is
//! passed to the main thread over a channel, and is dispatched there as the same named
//! action a menu item would send.
//!
//! macOS gives a shortcut to one app at a time. If another app, or another copy of this
//! one, already has a shortcut, the registration fails; that is kept here and shown in
//! Settings and above the note, and nothing else stops working.

use russmd_core::lang;
use std::collections::HashMap;

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use gpui_kit::{App, Global, SharedString};
use russmd_core::settings::Hotkey;
use russmd_core::shortcut::Shortcut;

use crate::actions::{BringUpToday, ToggleCapture, ToggleLinkCapture, ToggleTodoCapture};
use crate::session::Session;

/// A shortcut that could not be taken, and why.
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    /// The shortcut as shown: `⌃⌥Space`.
    pub shortcut: String,
    /// Another app, or another copy of this one, has it.
    pub taken: bool,
    /// The system's reason, when it is not that.
    pub detail: SharedString,
}

impl Problem {
    /// The problem in a few words, for a callout's title.
    pub fn title(&self) -> String {
        if self.taken {
            lang::shortcuts::the_shortcut_is_in_use_by(&self.shortcut)
        } else {
            lang::shortcuts::the_shortcut_could_not_be_set(&self.shortcut)
        }
    }

    /// The same for the Shortcuts pane, where the shortcut is beside it.
    pub fn caption(&self) -> String {
        if self.taken {
            lang::shortcuts::in_use_by_another_app_or().to_owned()
        } else {
            lang::shortcuts::could_not_be_set(&self.detail)
        }
    }
}

/// The system-wide shortcuts as they stand.
#[derive(Default)]
pub struct Hotkeys {
    /// `None` when this run does not take the shortcuts, or the system would not let it.
    manager: Option<GlobalHotKeyManager>,
    /// What is registered with the system now.
    registered: HashMap<Hotkey, (Shortcut, HotKey)>,
    problems: HashMap<Hotkey, Problem>,
    /// Whether the shortcuts are let go for a moment, while a new one is being pressed in
    /// Settings: the press must reach the window, not open the panel.
    paused: bool,
}

impl Global for Hotkeys {}

impl Hotkeys {
    /// Why `hotkey` is not working, if it is not.
    pub fn problem(hotkey: Hotkey, cx: &App) -> Option<Problem> {
        cx.try_global::<Hotkeys>()?.problems.get(&hotkey).cloned()
    }

    /// Whether this run takes the system-wide shortcuts at all.
    pub fn in_use(cx: &App) -> bool {
        cx.try_global::<Hotkeys>()
            .is_some_and(|hotkeys| hotkeys.manager.is_some())
    }
}

/// The key of a shortcut as `global-hotkey` names it. `None` for a key it has no name for.
fn code(shortcut: &Shortcut) -> Option<Code> {
    let key = shortcut.key();
    let named = match key {
        "space" => "Space",
        "enter" => "Enter",
        "tab" => "Tab",
        "backspace" => "Backspace",
        "delete" => "Delete",
        "escape" => "Escape",
        "left" => "ArrowLeft",
        "right" => "ArrowRight",
        "up" => "ArrowUp",
        "down" => "ArrowDown",
        "home" => "Home",
        "end" => "End",
        "pageup" => "PageUp",
        "pagedown" => "PageDown",
        "-" => "Minus",
        "=" => "Equal",
        "[" => "BracketLeft",
        "]" => "BracketRight",
        "\\" => "Backslash",
        ";" => "Semicolon",
        "'" => "Quote",
        "," => "Comma",
        "." => "Period",
        "/" => "Slash",
        "`" => "Backquote",
        _ => "",
    };
    let name = if !named.is_empty() {
        named.to_owned()
    } else if let Some(number) = shortcut.function_key() {
        format!("F{number}")
    } else {
        let mut characters = key.chars();
        match (characters.next(), characters.next()) {
            (Some(letter), None) if letter.is_ascii_lowercase() => {
                format!("Key{}", letter.to_ascii_uppercase())
            }
            (Some(digit), None) if digit.is_ascii_digit() => format!("Digit{digit}"),
            _ => return None,
        }
    };
    name.parse().ok()
}

/// A shortcut as `global-hotkey` registers it.
fn system_hotkey(shortcut: &Shortcut) -> Option<HotKey> {
    let mut modifiers = Modifiers::empty();
    modifiers.set(Modifiers::CONTROL, shortcut.control);
    modifiers.set(Modifiers::ALT, shortcut.option);
    modifiers.set(Modifiers::SHIFT, shortcut.shift);
    modifiers.set(Modifiers::META, shortcut.command);
    Some(HotKey::new(
        (!modifiers.is_empty()).then_some(modifiers),
        code(shortcut)?,
    ))
}

/// Starts listening for the shortcuts and registers the ones in the settings. Called
/// once, on the main thread, when the app starts.
pub fn init(cx: &mut App) {
    cx.set_global(Hotkeys::default());
    if !Session::global(cx).hotkeys {
        return;
    }
    let manager = match GlobalHotKeyManager::new() {
        Ok(manager) => manager,
        Err(error) => {
            eprintln!("russmd: the system-wide shortcuts are not available: {error}");
            return;
        }
    };
    cx.global_mut::<Hotkeys>().manager = Some(manager);

    // The handler is called on a thread of the system's; the press is acted on here.
    let (pressed, presses) = async_channel::unbounded();
    GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
        if event.state() == HotKeyState::Pressed {
            let _ = pressed.try_send(event.id());
        }
    }));
    cx.spawn(async move |cx| {
        while let Ok(id) = presses.recv().await {
            cx.update(|cx| press(id, cx));
        }
    })
    .detach();

    apply(cx);
}

/// A registered shortcut was pressed, in whatever app is in front.
fn press(id: u32, cx: &mut App) {
    let hotkeys = cx.global::<Hotkeys>();
    let Some(hotkey) = hotkeys
        .registered
        .iter()
        .find(|(_, (_, registered))| registered.id() == id)
        .map(|(hotkey, _)| *hotkey)
    else {
        return;
    };
    // The same named action a menu item would send. Nothing but the app handles these,
    // so they are acted on whichever window is in front, and with none at all.
    match hotkey {
        Hotkey::Capture => cx.dispatch_action(&ToggleCapture),
        Hotkey::Today => cx.dispatch_action(&BringUpToday),
        Hotkey::Todo => cx.dispatch_action(&ToggleTodoCapture),
        Hotkey::Link => cx.dispatch_action(&ToggleLinkCapture),
    }
}

/// Makes what is registered with the system match the settings: lets go of a shortcut
/// that was changed or turned off, and takes the ones that are wanted and not held.
/// Called when the app starts and after every change to the settings.
pub fn apply(cx: &mut App) {
    let wanted: Vec<(Hotkey, Option<Shortcut>)> = Hotkey::ALL
        .into_iter()
        .map(|hotkey| (hotkey, Session::global(cx).settings.hotkey(hotkey)))
        .collect();
    let hotkeys = cx.global_mut::<Hotkeys>();
    let Some(manager) = hotkeys.manager.as_ref() else {
        return;
    };
    // Let go first, so that the two can swap shortcuts.
    for (hotkey, shortcut) in &wanted {
        let held = hotkeys.registered.get(hotkey);
        let keep = !hotkeys.paused && held.map(|(held, _)| held) == shortcut.as_ref();
        if !keep
            && let Some((_, registered)) = hotkeys.registered.remove(hotkey)
            && let Err(error) = manager.unregister(registered)
        {
            eprintln!("russmd: could not let go of a shortcut: {error}");
        }
    }
    if !hotkeys.paused {
        for (hotkey, shortcut) in wanted {
            let Some(shortcut) = shortcut else {
                hotkeys.problems.remove(&hotkey);
                continue;
            };
            if hotkeys.registered.contains_key(&hotkey) {
                continue;
            }
            let shown = shortcut.glyphs();
            let outcome = match system_hotkey(&shortcut) {
                Some(system) => manager.register(system).map(|()| system),
                None => Err(global_hotkey::Error::FailedToRegister(
                    lang::shortcuts::this_key_has_no_system_wide().to_owned(),
                )),
            };
            match outcome {
                Ok(system) => {
                    hotkeys.problems.remove(&hotkey);
                    hotkeys.registered.insert(hotkey, (shortcut, system));
                }
                Err(error) => {
                    eprintln!(
                        "russmd: the shortcut {shown} for “{}” could not be set: {error}",
                        hotkey.label()
                    );
                    let taken = matches!(error, global_hotkey::Error::AlreadyRegistered(_));
                    hotkeys.problems.insert(
                        hotkey,
                        Problem {
                            shortcut: shown,
                            taken,
                            detail: error.to_string().into(),
                        },
                    );
                }
            }
        }
    }
}

/// Lets go of the shortcuts while a new one is pressed in Settings, or takes them again.
pub fn pause(paused: bool, cx: &mut App) {
    let hotkeys = cx.global_mut::<Hotkeys>();
    if hotkeys.paused == paused {
        return;
    }
    hotkeys.paused = paused;
    apply(cx);
}

#[cfg(test)]
mod tests {
    use russmd_core::settings::{CAPTURE_HOTKEY_DEFAULT, TODAY_HOTKEY_DEFAULT};

    use super::*;

    #[test]
    fn the_default_shortcuts_have_a_system_form() {
        let capture = Shortcut::parse(CAPTURE_HOTKEY_DEFAULT)
            .as_ref()
            .and_then(system_hotkey);
        assert_eq!(
            capture,
            Some(HotKey::new(
                Some(Modifiers::CONTROL | Modifiers::ALT),
                Code::Space
            ))
        );
        let today = Shortcut::parse(TODAY_HOTKEY_DEFAULT)
            .as_ref()
            .and_then(system_hotkey);
        assert_eq!(
            today,
            Some(HotKey::new(
                Some(Modifiers::CONTROL | Modifiers::ALT),
                Code::KeyT
            ))
        );
        // The two must not be taken for each other when one is pressed.
        assert_ne!(
            capture.map(|hotkey| hotkey.id()),
            today.map(|hotkey| hotkey.id())
        );
    }

    #[test]
    fn every_key_a_shortcut_can_end_in_has_a_system_form() {
        let mut keys: Vec<String> = ('a'..='z').map(String::from).collect();
        keys.extend(('0'..='9').map(String::from));
        keys.extend((1..=20).map(|number| format!("f{number}")));
        keys.extend(
            [
                "space",
                "enter",
                "tab",
                "backspace",
                "delete",
                "escape",
                "left",
                "right",
                "up",
                "down",
                "home",
                "end",
                "pageup",
                "pagedown",
                "-",
                "=",
                "[",
                "]",
                "\\",
                ";",
                "'",
                ",",
                ".",
                "/",
                "`",
            ]
            .map(String::from),
        );
        for key in keys {
            let shortcut = Shortcut::new(true, true, false, false, &key);
            assert!(
                shortcut
                    .as_ref()
                    .is_ok_and(|shortcut| code(shortcut).is_some()),
                "{key}"
            );
        }
    }

    #[test]
    fn command_and_shift_are_carried() {
        let shortcut = Shortcut::parse("ctrl+shift+cmd+k");
        assert_eq!(
            shortcut.as_ref().and_then(system_hotkey),
            Some(HotKey::new(
                Some(Modifiers::CONTROL | Modifiers::SHIFT | Modifiers::META),
                Code::KeyK
            ))
        );
        let function = Shortcut::parse("f13");
        assert_eq!(
            function.as_ref().and_then(system_hotkey),
            Some(HotKey::new(None, Code::F13))
        );
    }
}

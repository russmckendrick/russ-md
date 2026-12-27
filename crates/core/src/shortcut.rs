//! A system-wide keyboard shortcut: how one is written in the settings file, how it is
//! shown, and which ones the app will take (the plan, section 3.3).
//!
//! The settings file holds a shortcut as its modifiers and its key joined by `+`, in a
//! fixed order: `ctrl+alt+space`. The app shows it with the keys' own glyphs: `⌃⌥Space`.
//! Registering it with macOS is the app's work; nothing here touches the system.

use crate::lang;
use std::fmt;

/// The keys a shortcut can end in: the name used in the settings file, and how the key is
/// shown. Letters and digits are added by [`key`]; these are the rest.
const NAMED_KEYS: &[(&str, &str)] = &[
    ("space", "Space"),
    ("enter", "↩"),
    ("tab", "⇥"),
    ("backspace", "⌫"),
    ("delete", "⌦"),
    ("escape", "⎋"),
    ("left", "←"),
    ("right", "→"),
    ("up", "↑"),
    ("down", "↓"),
    ("home", "↖"),
    ("end", "↘"),
    ("pageup", "⇞"),
    ("pagedown", "⇟"),
    ("-", "-"),
    ("=", "="),
    ("[", "["),
    ("]", "]"),
    ("\\", "\\"),
    (";", ";"),
    ("'", "'"),
    (",", ","),
    (".", "."),
    ("/", "/"),
    ("`", "`"),
];

/// The highest function key a Mac keyboard has.
const FUNCTION_KEYS: u8 = 20;

/// A key and the modifiers held with it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Shortcut {
    pub control: bool,
    pub option: bool,
    pub shift: bool,
    pub command: bool,
    /// The key's name, as [`key`] gives it: `space`, `t`, `f5`, `left`.
    key: String,
}

/// Why a combination of keys cannot be a system-wide shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The key is not one a shortcut can end in.
    UnknownKey,
    /// Neither `⌃` nor `⌥` is held, and the key is not a function key. Such a shortcut
    /// would take a key that types, or a menu command such as `⌘Q`, away from every app.
    NeedsModifier,
}

impl Refused {
    /// The reason, as the Shortcuts pane says it.
    pub fn message(self) -> &'static str {
        match self {
            Refused::UnknownKey => lang::shortcuts::that_key_cannot_be_used_in(),
            Refused::NeedsModifier => lang::shortcuts::a_shortcut_needs_or_or_a(),
        }
    }
}

/// The name of a key as shortcuts write it, from the name the keyboard gives it. Letters
/// are lower case. `None` for a key a shortcut cannot end in.
pub fn key(name: &str) -> Option<String> {
    let name = name.to_lowercase();
    let mut characters = name.chars();
    if let (Some(only), None) = (characters.next(), characters.next())
        && (only.is_ascii_lowercase() || only.is_ascii_digit())
    {
        return Some(name);
    }
    if function_key(&name).is_some() || NAMED_KEYS.iter().any(|(known, _)| *known == name) {
        return Some(name);
    }
    None
}

/// The number of a function key: 5 for `f5`.
fn function_key(name: &str) -> Option<u8> {
    let number: u8 = name.strip_prefix('f')?.parse().ok()?;
    // `f05` is not a key's name.
    ((1..=FUNCTION_KEYS).contains(&number) && name.len() == number.to_string().len() + 1)
        .then_some(number)
}

impl Shortcut {
    /// A shortcut from the modifiers held and the name of the key pressed, or the reason
    /// it cannot be one.
    pub fn new(
        control: bool,
        option: bool,
        shift: bool,
        command: bool,
        key_name: &str,
    ) -> Result<Shortcut, Refused> {
        let key = key(key_name).ok_or(Refused::UnknownKey)?;
        if !(control || option || function_key(&key).is_some()) {
            return Err(Refused::NeedsModifier);
        }
        Ok(Shortcut {
            control,
            option,
            shift,
            command,
            key,
        })
    }

    /// Reads a shortcut as the settings file writes it: `ctrl+alt+space`. The modifiers
    /// may come in any order and any capitalisation. `None` if it is not a shortcut the
    /// app will take.
    pub fn parse(written: &str) -> Option<Shortcut> {
        Shortcut::read(written).ok()
    }

    /// The same, with the reason for one that will not be taken.
    pub fn read(written: &str) -> Result<Shortcut, Refused> {
        let written = written.trim();
        // The key is last, and may itself be `+`-free only: `+` is `=` with shift held.
        let (modifiers, key_name) = match written.rsplit_once('+') {
            Some((modifiers, key_name)) => (modifiers, key_name),
            None => ("", written),
        };
        let (mut control, mut option, mut shift, mut command) = (false, false, false, false);
        for modifier in modifiers.split('+').filter(|part| !part.is_empty()) {
            match modifier.trim().to_lowercase().as_str() {
                "ctrl" | "control" => control = true,
                "alt" | "option" | "opt" => option = true,
                "shift" => shift = true,
                "cmd" | "command" | "super" | "meta" => command = true,
                _ => return Err(Refused::UnknownKey),
            }
        }
        Shortcut::new(control, option, shift, command, key_name.trim())
    }

    /// The key's name: `space`, `t`, `f5`.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// The number of the function key this shortcut ends in, if it does.
    pub fn function_key(&self) -> Option<u8> {
        function_key(&self.key)
    }

    /// The shortcut as macOS shows one: the modifiers in the system's order, then the
    /// key. `⌃⌥Space`, `⌃⌥T`, `⇧F5`.
    pub fn glyphs(&self) -> String {
        glyphs(
            self.control,
            self.option,
            self.shift,
            self.command,
            &self.key,
        )
    }
}

/// Any keys as macOS shows them, whether or not they could be a system-wide shortcut:
/// the modifiers in the system's order, then the key. `⌘K`, `⇧⌘F`, `⌥↩`. The palette
/// shows the keys of its commands with this.
pub fn glyphs(control: bool, option: bool, shift: bool, command: bool, key_name: &str) -> String {
    let mut shown = String::new();
    for (held, glyph) in [(control, '⌃'), (option, '⌥'), (shift, '⇧'), (command, '⌘')] {
        if held {
            shown.push(glyph);
        }
    }
    let name = key_name.to_lowercase();
    match NAMED_KEYS.iter().find(|(known, _)| *known == name) {
        Some((_, label)) => shown.push_str(label),
        None => shown.push_str(&name.to_uppercase()),
    }
    shown
}

/// The shortcut as the settings file holds it: `ctrl+alt+space`.
impl fmt::Display for Shortcut {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (held, name) in [
            (self.control, "ctrl"),
            (self.option, "alt"),
            (self.shift, "shift"),
            (self.command, "cmd"),
        ] {
            if held {
                write!(formatter, "{name}+")?;
            }
        }
        formatter.write_str(&self.key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_read_and_show_as_the_plan_has_them() {
        let capture = Shortcut::parse("ctrl+alt+space");
        assert_eq!(
            capture.as_ref().map(Shortcut::glyphs).as_deref(),
            Some("⌃⌥Space")
        );
        let today = Shortcut::parse("ctrl+alt+t");
        assert_eq!(today.as_ref().map(Shortcut::glyphs).as_deref(), Some("⌃⌥T"));
        assert_eq!(
            today.map(|today| today.to_string()).as_deref(),
            Some("ctrl+alt+t")
        );
    }

    #[test]
    fn a_shortcut_survives_being_written_and_read() {
        for written in [
            "ctrl+alt+space",
            "ctrl+alt+shift+cmd+k",
            "alt+f5",
            "f13",
            "ctrl+left",
            "ctrl+alt+-",
            "ctrl+alt+=",
            "alt+cmd+\\",
            "ctrl+9",
        ] {
            let shortcut = Shortcut::parse(written);
            assert_eq!(
                shortcut.map(|shortcut| shortcut.to_string()).as_deref(),
                Some(written)
            );
        }
    }

    #[test]
    fn modifiers_are_read_in_any_order_and_spelling() {
        let tidy = Shortcut::parse("ctrl+alt+shift+cmd+k");
        assert_eq!(Shortcut::parse("Command+Shift+Option+Control+K"), tidy);
        assert_eq!(Shortcut::parse(" cmd + shift + alt + ctrl + k "), tidy);
        assert_eq!(tidy.map(|tidy| tidy.glyphs()).as_deref(), Some("⌃⌥⇧⌘K"));
    }

    #[test]
    fn a_shortcut_that_would_take_a_typing_key_or_a_menu_command_is_refused() {
        assert_eq!(
            Shortcut::new(false, false, false, false, "t"),
            Err(Refused::NeedsModifier)
        );
        assert_eq!(
            Shortcut::new(false, false, true, false, "space"),
            Err(Refused::NeedsModifier)
        );
        // ⌘Q everywhere would stop every app from quitting.
        assert_eq!(
            Shortcut::new(false, false, false, true, "q"),
            Err(Refused::NeedsModifier)
        );
        assert!(Shortcut::new(false, true, false, true, "q").is_ok());
        // A function key types nothing and can stand alone.
        assert!(Shortcut::new(false, false, false, false, "F5").is_ok());
        assert_eq!(Shortcut::parse("cmd+q"), None);
        assert_eq!(Shortcut::parse("t"), None);
    }

    #[test]
    fn what_is_not_a_shortcut_is_not_read_as_one() {
        for written in [
            "",
            "ctrl+alt",
            "ctrl+alt+",
            "hyper+t",
            "ctrl+alt+f0",
            "ctrl+alt+f21",
            "ctrl+alt+f05",
            "ctrl+alt+é",
            "ctrl+alt+tt",
        ] {
            assert_eq!(Shortcut::parse(written), None, "{written:?}");
        }
        assert_eq!(
            Shortcut::new(true, true, false, false, "capslock"),
            Err(Refused::UnknownKey)
        );
    }

    #[test]
    fn keys_are_shown_as_a_mac_shows_them() {
        let shown = |written: &str| Shortcut::parse(written).map(|shortcut| shortcut.glyphs());
        assert_eq!(shown("ctrl+enter").as_deref(), Some("⌃↩"));
        assert_eq!(shown("ctrl+alt+left").as_deref(), Some("⌃⌥←"));
        assert_eq!(shown("shift+f5").as_deref(), Some("⇧F5"));
        assert_eq!(shown("ctrl+alt+/").as_deref(), Some("⌃⌥/"));
        assert_eq!(shown("alt+backspace").as_deref(), Some("⌥⌫"));
    }

    #[test]
    fn the_keyboard_s_names_are_made_plain() {
        assert_eq!(key("T").as_deref(), Some("t"));
        assert_eq!(key("Space").as_deref(), Some("space"));
        assert_eq!(key("F12").as_deref(), Some("f12"));
        assert_eq!(key("shift"), None);
        assert_eq!(key(""), None);
    }
}

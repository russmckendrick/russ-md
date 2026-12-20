//! A theme as a file (the plan, section 4.1).
//!
//! A theme is a small JSON file holding the nine colours of the design document's
//! section 5.1 and nothing else: every other colour in the window is worked out from
//! them, so a theme cannot leave part of the window unstyled.
//!
//! ```json
//! {
//!   "name": "Dracula",
//!   "appearance": "dark",
//!   "colours": {
//!     "bg": "#282a36",
//!     "panel": "#21222c",
//!     "fg": "#f8f8f2",
//!     "muted": "#6272a4",
//!     "accent": "#bd93f9",
//!     "keyword": "#ff79c6",
//!     "function": "#50fa7b",
//!     "type": "#8be9fd",
//!     "string": "#f1fa8c"
//!   }
//! }
//! ```
//!
//! - `colours` may be spelt `colors`. All nine are needed, each as `#rrggbb`.
//! - `name` is what the picker shows. Without it the file's name is shown.
//! - `appearance` is `light` or `dark`, and decides which column of the picker the theme
//!   is in when the app follows the system. Without it, a theme whose `bg` is dark is a
//!   dark theme.
//! - Anything else in the file is ignored, so a file can carry a comment or a credit in
//!   a key of its own.
//!
//! The thirteen themes the app is shipped with are files of this kind, in
//! `crates/core/themes/`, read by this same code.

use serde::Deserialize;

use crate::colour::Rgb;
use crate::theme::{Appearance, Nine};

/// A theme as its file gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeFile {
    pub name: String,
    pub appearance: Appearance,
    pub colours: Nine,
}

/// The names of the nine colours, in the order the design document lists them.
pub const COLOUR_NAMES: [&str; 9] = [
    "bg", "panel", "fg", "muted", "accent", "keyword", "function", "type", "string",
];

#[derive(Deserialize)]
struct Raw {
    name: Option<String>,
    appearance: Option<String>,
    #[serde(alias = "colors")]
    colours: Option<serde_json::Map<String, serde_json::Value>>,
}

/// Reads the text of a theme file. `stem` is the file's name without `.json`, which is
/// the theme's name when the file gives none. The error is a sentence for the user.
pub fn parse(stem: &str, text: &str) -> Result<ThemeFile, String> {
    let raw: Raw = serde_json::from_str(text)
        .map_err(|error| format!("The file is not JSON that can be read: {error}"))?;
    let colours = raw
        .colours
        .ok_or("The file has no “colours”, which is where a theme's nine colours go")?;
    let colour = |name: &str| -> Result<Rgb, String> {
        let value = colours
            .get(name)
            .ok_or_else(|| format!("“{name}” is missing from the colours"))?;
        value
            .as_str()
            .and_then(|text| Rgb::parse(text.trim()))
            .ok_or_else(|| format!("“{name}” is not a colour written like #1a2b3c"))
    };
    let nine = Nine {
        bg: colour("bg")?,
        panel: colour("panel")?,
        fg: colour("fg")?,
        muted: colour("muted")?,
        accent: colour("accent")?,
        keyword: colour("keyword")?,
        function: colour("function")?,
        type_: colour("type")?,
        string: colour("string")?,
    };
    let appearance = match raw.appearance.as_deref().map(str::trim) {
        None => by_lightness(nine.bg),
        Some(named) if named.eq_ignore_ascii_case("light") => Appearance::Light,
        Some(named) if named.eq_ignore_ascii_case("dark") => Appearance::Dark,
        Some(other) => {
            return Err(format!(
                "“appearance” is “{other}”, and can only be light or dark"
            ));
        }
    };
    let name = raw
        .name
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty() && !name.chars().any(char::is_control))
        .unwrap_or_else(|| stem.to_owned());
    Ok(ThemeFile {
        name,
        appearance,
        colours: nine,
    })
}

/// Whether a sheet of this colour makes a light theme or a dark one, for a file that
/// does not say: by how light the colour is to the eye.
fn by_lightness(bg: Rgb) -> Appearance {
    let lightness = 0.2126 * f32::from(bg.r) + 0.7152 * f32::from(bg.g) + 0.0722 * f32::from(bg.b);
    if lightness >= 127.5 {
        Appearance::Light
    } else {
        Appearance::Dark
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHOLE: &str = r##"{
        "name": "Harbour",
        "appearance": "dark",
        "colours": {
            "bg": "#101820", "panel": "#0b1118", "fg": "#e8eef2", "muted": "#6b7a86",
            "accent": "#5fb3c8", "keyword": "#c594c5", "function": "#6699cc",
            "type": "#fac863", "string": "#99c794"
        }
    }"##;

    #[test]
    fn a_whole_file_gives_its_name_its_appearance_and_its_nine_colours() -> Result<(), String> {
        let theme = parse("harbour", WHOLE)?;
        assert_eq!(theme.name, "Harbour");
        assert_eq!(theme.appearance, Appearance::Dark);
        assert_eq!(theme.colours.bg.to_string(), "#101820");
        assert_eq!(theme.colours.panel.to_string(), "#0b1118");
        assert_eq!(theme.colours.fg.to_string(), "#e8eef2");
        assert_eq!(theme.colours.muted.to_string(), "#6b7a86");
        assert_eq!(theme.colours.accent.to_string(), "#5fb3c8");
        assert_eq!(theme.colours.keyword.to_string(), "#c594c5");
        assert_eq!(theme.colours.function.to_string(), "#6699cc");
        assert_eq!(theme.colours.type_.to_string(), "#fac863");
        assert_eq!(theme.colours.string.to_string(), "#99c794");
        Ok(())
    }

    #[test]
    fn the_american_spelling_a_missing_name_and_a_missing_appearance_are_all_read()
    -> Result<(), String> {
        let text = WHOLE
            .replace("\"colours\"", "\"colors\"")
            .replace("\"name\": \"Harbour\",", "")
            .replace("\"appearance\": \"dark\",", "\"credit\": [\"someone\"],");
        let theme = parse("harbour-night", &text)?;
        assert_eq!(theme.name, "harbour-night");
        // A dark sheet makes a dark theme, and a light one a light theme.
        assert_eq!(theme.appearance, Appearance::Dark);
        let light = text.replace("#101820", "#f4f1ea");
        assert_eq!(parse("day", &light)?.appearance, Appearance::Light);
        // What the file says wins over what the sheet looks like.
        let said = light.replace("\"credit\"", "\"appearance\": \"Dark\", \"credit\"");
        assert_eq!(parse("day", &said)?.appearance, Appearance::Dark);
        // The hash may be left off a colour, and space round it does not matter.
        let bare = text.replace("\"#5fb3c8\"", "\" 5FB3C8 \"");
        assert_eq!(parse("x", &bare)?.colours.accent.to_string(), "#5fb3c8");
        Ok(())
    }

    #[test]
    fn a_file_that_cannot_be_a_theme_says_what_is_wrong_with_it() {
        let refused = |text: &str| parse("x", text).err().unwrap_or_default();
        assert!(refused("not json").starts_with("The file is not JSON"));
        assert!(refused("[]").starts_with("The file is not JSON"));
        assert!(refused("{}").contains("no “colours”"));
        assert!(refused(r#"{"colours": []}"#).starts_with("The file is not JSON"));
        for name in COLOUR_NAMES {
            let without = WHOLE.replacen(&format!("\"{name}\":"), "\"spare\":", 1);
            assert_eq!(
                refused(&without),
                format!("“{name}” is missing from the colours")
            );
        }
        for bad in [
            "\"red\"",
            "\"#12345\"",
            "\"#12345g\"",
            "\"#1234567\"",
            "12",
            "null",
            "\"\"",
        ] {
            let text = WHOLE.replace("\"#5fb3c8\"", bad);
            assert_eq!(
                refused(&text),
                "“accent” is not a colour written like #1a2b3c",
                "{bad}"
            );
        }
        assert_eq!(
            refused(&WHOLE.replace("\"dark\"", "\"dim\"")),
            "“appearance” is “dim”, and can only be light or dark"
        );
    }

    #[test]
    fn a_name_that_is_empty_or_has_a_control_character_gives_way_to_the_file_s() {
        for name in ["", "   ", "two\\nlines"] {
            let text = WHOLE.replace("Harbour", name);
            assert_eq!(
                parse("harbour", &text).map(|theme| theme.name),
                Ok("harbour".to_owned()),
                "{name:?}"
            );
        }
    }
}

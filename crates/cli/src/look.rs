//! How things are drawn: a style for each thing a note or a page has in it (the design
//! document, section 7.24).
//!
//! The terminal version is painted in the theme chosen for it in Settings. The commands print on
//! a background they know nothing of, and so use the terminal's own named colours. With
//! no colour, bold, underline and reverse carry the meaning.

use ratatui::style::{Color, Modifier, Style};
use russmd_core::callout::Callout;
use russmd_core::colour::{Rgb, Rgba};
use russmd_core::markdown::colour::Colour;
use russmd_core::settings::Settings;
use russmd_core::theme::{self, Accent, Appearance, MARKER, ThemeTokens, Themes};

/// How many colours the terminal has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Depth {
    None,
    /// The 256 of the xterm palette.
    Indexed,
    Full,
}

#[derive(Clone, Debug)]
pub struct Look {
    /// The sheet, and running text on it.
    pub text: Style,
    pub strong: Style,
    pub muted: Style,
    pub link: Style,
    pub tag: Style,
    pub code: Style,
    /// Behind words the user has highlighted.
    pub highlight: Style,
    /// A code block, and whether it is filled to the edge of the column.
    pub block: Style,
    /// Keywords, functions, types and strings in code, over the block's own style.
    syntax: [Style; 4],
    pub filled: bool,
    pub ticked: Style,
    pub done: Style,
    pub rule: Style,
    /// The row that is chosen.
    pub chosen: Style,
    /// What a search found.
    pub found: Style,
    /// The caret of a line being typed.
    pub caret: Style,
    pub trouble: Style,
    /// The theme itself, for drawing diagrams in.
    pub tokens: Option<ThemeTokens>,
    callouts: [Style; 5],
}

/// Whether the user has asked for no colour (<https://no-color.org>).
fn no_colour() -> bool {
    std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty())
}

impl Depth {
    pub fn of_terminal() -> Depth {
        if no_colour() {
            return Depth::None;
        }
        match std::env::var("COLORTERM") {
            Ok(value) if matches!(value.as_str(), "truecolor" | "24bit") => Depth::Full,
            _ => Depth::Indexed,
        }
    }

    fn colour(self, colour: Rgb) -> Color {
        match self {
            Depth::None => Color::Reset,
            Depth::Indexed => Color::Indexed(nearest(colour)),
            Depth::Full => Color::Rgb(colour.r, colour.g, colour.b),
        }
    }
}

/// The nearest of the 256: one of the cube of six steps a channel, or one of the greys.
fn nearest(colour: Rgb) -> u8 {
    const STEPS: [u8; 6] = [0, 95, 135, 175, 215, 255];
    let step = |value: u8| {
        (0u8..6)
            .min_by_key(|&step| STEPS[usize::from(step)].abs_diff(value))
            .unwrap_or(0)
    };
    let apart = |r: u8, g: u8, b: u8| {
        let square = |one: u8, other: u8| u32::from(one.abs_diff(other)).pow(2);
        square(r, colour.r) + square(g, colour.g) + square(b, colour.b)
    };
    let (r, g, b) = (step(colour.r), step(colour.g), step(colour.b));
    let mean = (u16::from(colour.r) + u16::from(colour.g) + u16::from(colour.b)) / 3;
    let grey = u8::try_from((mean.saturating_sub(3) / 10).min(23)).unwrap_or(23);
    let level = 8 + 10 * grey;
    let cube = |value: u8| STEPS[usize::from(value)];
    if apart(level, level, level) < apart(cube(r), cube(g), cube(b)) {
        232 + grey
    } else {
        16 + 36 * r + 6 * g + b
    }
}

/// Whether macOS is dark, for a theme that follows it.
fn system_appearance() -> Appearance {
    // The key is there only while macOS is dark, whether it is set so or follows the sun.
    let dark = std::process::Command::new("/usr/bin/defaults")
        .args(["read", "-g", "AppleInterfaceStyle"])
        .output()
        .is_ok_and(|said| said.stdout.starts_with(b"Dark"));
    if dark {
        Appearance::Dark
    } else {
        Appearance::Light
    }
}

impl Look {
    /// The theme chosen for the terminal in Settings.
    pub fn of_settings(settings: &Settings, data_dir: &std::path::Path) -> Look {
        let depth = Depth::of_terminal();
        if depth == Depth::None {
            return Look::plain();
        }
        let themes = Themes::with_folder(&theme::themes_folder(data_dir));
        let system = if settings.terminal_follows_app && settings.follow_system {
            system_appearance()
        } else {
            Appearance::Light
        };
        let id = &settings.terminal_theme_in_use(&themes, system).id;
        match themes.tokens(id, settings.accent) {
            Some(tokens) => Look::theme(&tokens, depth),
            None => Look::plain(),
        }
    }

    pub fn theme(tokens: &ThemeTokens, depth: Depth) -> Look {
        let derived = tokens.derived();
        let ink = |colour: Rgb| Style::new().fg(depth.colour(colour));
        // A colour that can be seen through, as it looks on the sheet.
        let laid = |colour: Rgba| depth.colour(colour.rgb.mix(tokens.bg, colour.alpha));
        let text = ink(tokens.fg).bg(depth.colour(tokens.bg));
        Look {
            text,
            strong: ink(tokens.fg).add_modifier(Modifier::BOLD),
            muted: ink(tokens.muted),
            link: ink(tokens.accent).add_modifier(Modifier::UNDERLINED),
            tag: ink(derived.secondary).bg(laid(derived.field)),
            // The code background is too near the sheet to be seen behind one word.
            code: ink(tokens.fg).bg(laid(derived.field)),
            highlight: Style::new().bg(laid(Accent::Ochre.colour(tokens.appearance).alpha(MARKER))),
            block: ink(tokens.fg).bg(depth.colour(derived.code_background)),
            syntax: [tokens.keyword, tokens.function, tokens.type_, tokens.string].map(ink),
            filled: true,
            ticked: ink(tokens.accent),
            done: ink(tokens.muted).add_modifier(Modifier::CROSSED_OUT),
            rule: Style::new().fg(laid(derived.hairline)),
            chosen: Style::new().bg(laid(derived.selection)),
            found: Style::new().bg(laid(tokens.accent.alpha(0.35))),
            caret: Style::new()
                .fg(depth.colour(tokens.bg))
                .bg(depth.colour(tokens.accent)),
            trouble: ink(Callout::Caution.accent().colour(tokens.appearance)),
            tokens: Some(tokens.clone()),
            callouts: Callout::ALL.map(|callout| ink(callout.accent().colour(tokens.appearance))),
        }
    }

    /// The terminal's own colours, for what a command prints.
    pub fn terminal() -> Look {
        let ink = |colour| Style::new().fg(colour);
        Look {
            muted: ink(Color::DarkGray),
            link: ink(Color::Blue).add_modifier(Modifier::UNDERLINED),
            tag: ink(Color::Magenta),
            code: ink(Color::Cyan),
            highlight: Style::new().fg(Color::Black).bg(Color::Yellow),
            block: ink(Color::Cyan),
            syntax: [Color::Magenta, Color::Blue, Color::Yellow, Color::Green].map(ink),
            ticked: ink(Color::Blue),
            done: ink(Color::DarkGray).add_modifier(Modifier::CROSSED_OUT),
            rule: ink(Color::DarkGray),
            found: Style::new().add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
            trouble: ink(Color::Red),
            callouts: Callout::ALL.map(|callout| {
                ink(match callout {
                    Callout::Note => Color::Blue,
                    Callout::Tip => Color::Green,
                    Callout::Important => Color::Magenta,
                    Callout::Warning => Color::Yellow,
                    Callout::Caution => Color::Red,
                })
            }),
            ..Look::plain()
        }
    }

    /// No colour.
    pub fn plain() -> Look {
        let plain = Style::new();
        Look {
            text: plain,
            strong: plain.add_modifier(Modifier::BOLD),
            muted: plain,
            link: plain.add_modifier(Modifier::UNDERLINED),
            tag: plain,
            code: plain,
            highlight: plain.add_modifier(Modifier::REVERSED),
            block: plain,
            syntax: [plain; 4],
            filled: false,
            ticked: plain,
            done: plain.add_modifier(Modifier::CROSSED_OUT),
            rule: plain,
            chosen: plain.add_modifier(Modifier::REVERSED),
            found: plain.add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
            caret: plain.add_modifier(Modifier::REVERSED),
            trouble: plain.add_modifier(Modifier::BOLD),
            tokens: None,
            callouts: [plain.add_modifier(Modifier::BOLD); 5],
        }
    }

    /// What a command prints in: the terminal's colours, or none if the user wants none.
    pub fn printed() -> Look {
        if no_colour() {
            Look::plain()
        } else {
            Look::terminal()
        }
    }

    /// What a piece of code in this colour is patched with.
    pub fn code_colour(&self, colour: Colour) -> Style {
        match colour {
            Colour::Keyword => self.syntax[0],
            Colour::Function => self.syntax[1],
            Colour::Type => self.syntax[2],
            Colour::String => self.syntax[3],
            Colour::Muted => Style {
                fg: self.muted.fg,
                ..Style::new()
            },
        }
    }

    pub fn callout(&self, callout: Callout) -> Style {
        Callout::ALL
            .iter()
            .position(|&other| other == callout)
            .map_or(self.text, |index| self.callouts[index])
    }
}

#[cfg(test)]
mod tests {
    use russmd_core::theme::Accent;

    use super::*;

    #[test]
    fn a_terminal_with_fewer_colours_gets_the_nearest() {
        assert_eq!(nearest(Rgb::hex(0xffffff)), 231);
        assert_eq!(nearest(Rgb::hex(0x000000)), 16);
        assert_eq!(nearest(Rgb::hex(0x808080)), 244);
        // Paper Dark's sheet is a dark grey and not black.
        assert_eq!(nearest(Rgb::hex(0x211f1d)), 234);
    }

    #[test]
    fn the_sheet_is_the_theme_s() {
        let look = Look::theme(&ThemeTokens::paper_light(Accent::default()), Depth::Full);
        assert_eq!(look.text.bg, Some(Color::Rgb(0xfc, 0xfb, 0xf8)));
        assert_eq!(look.text.fg, Some(Color::Rgb(0x26, 0x22, 0x1e)));
    }
}

//! How things are drawn: a style for each thing a note or a page has in it (the design
//! document, section 7.24).
//!
//! The terminal version is painted in the theme chosen for it in Settings. The commands print on
//! a background they know nothing of, and so use the terminal's own named colours. With
//! no colour, bold, underline and reverse carry the meaning.

use std::path::Path;

use ratatui::style::{Color, Modifier, Style};
use russmd_core::callout::Callout;
use russmd_core::colour::{Rgb, Rgba};
use russmd_core::markdown::colour::Colour;
use russmd_core::settings::{Settings, SidebarRow};
use russmd_core::theme::{self, Accent, Appearance, Highlight, ThemeTokens, Themes};

/// What the words of a diagram are in, as in the app.
pub const DIAGRAM_FONT: &str = "Helvetica Neue";

/// How much of a callout's colour is behind it.
const CARD: f32 = 0.09;

fn nth_of<T: PartialEq>(all: &[T], one: T) -> Option<usize> {
    all.iter().position(|other| *other == one)
}

/// How many colours the terminal has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Depth {
    None,
    /// The 256 of the xterm palette.
    Indexed,
    Full,
}

/// The name of the theme that the terminal version is in.
pub fn theme_in_use(settings: &Settings, data_dir: &Path) -> String {
    in_use(
        settings,
        &Themes::with_folder(&theme::themes_folder(data_dir)),
    )
}

fn in_use(settings: &Settings, themes: &Themes) -> String {
    let system = if settings.terminal_follows_app && settings.follow_system {
        system_appearance()
    } else {
        Appearance::Light
    };
    settings.terminal_theme_in_use(themes, system).id.clone()
}

/// Its colours, with those that are chosen besides.
pub fn tokens_in_use(settings: &Settings, data_dir: &Path) -> ThemeTokens {
    let themes = Themes::with_folder(&theme::themes_folder(data_dir));
    themes
        .tokens(&in_use(settings, &themes), settings.accent)
        .unwrap_or_else(|| ThemeTokens::pro_light(settings.accent))
        .with_highlight(settings.highlight)
}

#[derive(Clone, Debug)]
pub struct Look {
    /// The sheet, and running text on it.
    pub text: Style,
    pub strong: Style,
    /// Between text and what is muted: the smaller headings of a note.
    pub secondary: Style,
    pub muted: Style,
    /// What stands over a section of the sidebar or a group of the list.
    pub label: Style,
    pub accent: Style,
    /// The tones under the sidebar and the foot, and under the list.
    pub sidebar: Style,
    pub list: Style,
    /// Whether those can be told from the sheet and from each other. When they cannot,
    /// lines part the columns.
    pub toned: bool,
    /// The field that is searched in, over the list.
    pub field: Style,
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
    /// The row that is chosen: on the sheet, in the sidebar, and in the list, where it is a
    /// note and takes the accent.
    pub chosen: Style,
    pub chosen_place: Style,
    pub chosen_note: Style,
    /// The day of a todo that has passed.
    pub overdue: Style,
    /// A bar over the text of a note.
    pub raised: Style,
    /// Beside and under a box over the page.
    pub shadow: Style,
    /// What a search found, or the one of the places that the find bar is on, and the others
    /// that it has found.
    pub found: Style,
    pub also_found: Style,
    /// Behind today, on a calendar.
    pub today: Style,
    /// A word that is not in the dictionary.
    pub misspelt: Style,
    /// The caret of a line being typed.
    pub caret: Style,
    pub trouble: Style,
    /// The theme itself, for drawing diagrams in.
    pub tokens: Option<ThemeTokens>,
    depth: Depth,
    callouts: [Style; 5],
    /// Behind a callout, if it is on a card.
    washes: Option<[Style; 5]>,
    accents: [Style; 7],
    /// The icons of the sidebar's fixed rows, in the colours chosen for them.
    rows: [Style; 6],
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
    pub fn of_settings(settings: &Settings, data_dir: &Path) -> Look {
        let depth = Depth::of_terminal();
        if depth == Depth::None {
            return Look::plain();
        }
        Look::theme(&tokens_in_use(settings, data_dir), depth).with_rows(settings)
    }

    pub fn theme(tokens: &ThemeTokens, depth: Depth) -> Look {
        let derived = tokens.derived();
        let ink = |colour: Rgb| Style::new().fg(depth.colour(colour));
        // A colour that can be seen through, as it looks on the sheet.
        let laid_on = |under: Rgb, colour: Rgba| depth.colour(colour.rgb.mix(under, colour.alpha));
        let laid = |colour: Rgba| laid_on(tokens.bg, colour);
        // The app lets the desktop through these two. A terminal has them as they are.
        let list = tokens.list_panel();
        let tones = [tokens.bg, tokens.panel, list].map(|tone| depth.colour(tone));
        let accents = Accent::ALL.map(|accent| ink(accent.colour(tokens.appearance)));
        let text = ink(tokens.fg).bg(depth.colour(tokens.bg));
        Look {
            text,
            strong: ink(tokens.fg).add_modifier(Modifier::BOLD),
            secondary: ink(derived.secondary),
            muted: ink(tokens.muted),
            label: ink(tokens.muted).add_modifier(Modifier::BOLD),
            accent: ink(tokens.accent),
            sidebar: ink(tokens.fg).bg(tones[1]),
            list: ink(tokens.fg).bg(tones[2]),
            toned: tones[0] != tones[1] && tones[0] != tones[2] && tones[1] != tones[2],
            field: Style::new().bg(laid_on(list, derived.field)),
            link: ink(tokens.accent).add_modifier(Modifier::UNDERLINED),
            tag: ink(derived.secondary).bg(laid(derived.field)),
            // The code background is too near the sheet to be seen behind one word.
            code: ink(tokens.fg).bg(laid(derived.field)),
            highlight: Style::new().bg(laid(tokens.highlight_ink())),
            block: ink(tokens.fg).bg(depth.colour(derived.code_background)),
            syntax: [tokens.keyword, tokens.function, tokens.type_, tokens.string].map(ink),
            filled: true,
            ticked: ink(tokens.accent),
            done: ink(tokens.muted).add_modifier(Modifier::CROSSED_OUT),
            rule: Style::new().fg(laid(derived.hairline)),
            chosen: Style::new().bg(laid(derived.selection)),
            chosen_place: Style::new().bg(laid_on(tokens.panel, derived.selection)),
            chosen_note: Style::new().bg(laid_on(list, derived.selected_note)),
            overdue: ink(Accent::Ochre.colour(tokens.appearance)),
            raised: Style::new().bg(if tokens.panel == tokens.bg {
                laid(derived.field)
            } else {
                tones[1]
            }),
            shadow: Style::new().bg(laid(derived.panel_shadow)),
            found: Style::new().bg(laid(tokens.accent.alpha(0.35))),
            also_found: Style::new().bg(laid(derived.accent_wash)),
            today: Style::new().bg(laid(derived.accent_wash)),
            misspelt: ink(Accent::Red.colour(tokens.appearance)).add_modifier(Modifier::UNDERLINED),
            caret: Style::new()
                .fg(depth.colour(tokens.bg))
                .bg(depth.colour(tokens.accent)),
            trouble: ink(Callout::Caution.accent().colour(tokens.appearance)),
            tokens: Some(tokens.clone()),
            depth,
            callouts: Callout::ALL.map(|callout| ink(callout.accent().colour(tokens.appearance))),
            washes: Some(Callout::ALL.map(|callout| {
                let colour = callout.accent().colour(tokens.appearance);
                Style::new().bg(laid(colour.alpha(CARD)))
            })),
            accents,
            rows: [Style::new(); 6],
        }
        .with_rows(&Settings::default())
    }

    /// The colours chosen in Settings for the icons of the sidebar's fixed rows.
    /// The same theme, with the colours that these settings choose for the icons and for
    /// highlighted words.
    pub fn dressed(&self, settings: &Settings) -> Look {
        match self.tokens.clone() {
            Some(tokens) => {
                let tokens = tokens.with_highlight(settings.highlight);
                Look::theme(&tokens, self.depth).with_rows(settings)
            }
            None => self.clone(),
        }
    }

    fn with_rows(mut self, settings: &Settings) -> Look {
        self.rows = SidebarRow::ALL.map(|row| {
            let colour = settings.sidebar_colour(row);
            colour.map_or(self.accent, |colour| self.ink(colour))
        });
        self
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
            secondary: plain,
            muted: plain,
            label: plain,
            accent: plain,
            sidebar: plain,
            list: plain,
            toned: false,
            field: plain,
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
            chosen_place: plain.add_modifier(Modifier::REVERSED),
            chosen_note: plain.add_modifier(Modifier::REVERSED),
            overdue: plain.add_modifier(Modifier::BOLD),
            raised: plain,
            shadow: plain,
            found: plain.add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
            also_found: plain.add_modifier(Modifier::UNDERLINED),
            today: plain,
            misspelt: plain.add_modifier(Modifier::UNDERLINED),
            caret: plain.add_modifier(Modifier::REVERSED),
            trouble: plain.add_modifier(Modifier::BOLD),
            tokens: None,
            depth: Depth::None,
            callouts: [plain.add_modifier(Modifier::BOLD); 5],
            washes: None,
            accents: [plain; 7],
            rows: [plain; 6],
        }
    }

    /// A colour that can be seen through, for something drawn on the sheet.
    pub fn faint(&self, colour: Rgba) -> Style {
        let Some(tokens) = &self.tokens else {
            return self.muted;
        };
        let mixed = colour.rgb.mix(tokens.bg, colour.alpha);
        Style::new().fg(self.depth.colour(mixed))
    }

    /// A colour as it is.
    pub fn solid(&self, colour: Rgb) -> Style {
        Style::new().fg(self.depth.colour(colour))
    }

    /// A colour behind what is written.
    pub fn ground(&self, colour: Rgb) -> Style {
        Style::new().bg(self.depth.colour(colour))
    }

    /// One of the accents by its number, where a drawing wants a few that can be told apart
    /// and there is no theme to have them from.
    pub fn nth_ink(&self, nth: usize) -> Style {
        self.accents.get(nth).copied().unwrap_or(self.muted)
    }

    /// `style` with only so much of its colour over `ground`.
    pub fn through(&self, style: Style, strength: f32, ground: Color) -> Style {
        match (style.fg, ground) {
            (Some(Color::Rgb(r, g, b)), Color::Rgb(under_r, under_g, under_b)) => {
                let under = Rgb {
                    r: under_r,
                    g: under_g,
                    b: under_b,
                };
                let mixed = Rgb { r, g, b }.mix(under, strength);
                style.fg(self.depth.colour(mixed))
            }
            _ => Style {
                fg: self.rule.fg,
                ..style
            },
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
        nth_of(&Callout::ALL, callout).map_or(self.text, |index| self.callouts[index])
    }

    /// What is behind a callout, where one is drawn as a card.
    pub fn wash(&self, callout: Callout) -> Option<Style> {
        Some(self.washes?[nth_of(&Callout::ALL, callout)?])
    }

    /// A pen that words can be highlighted with, in its own colour.
    pub fn pen(&self, highlight: Highlight) -> Style {
        self.tokens.as_ref().map_or(self.text, |tokens| {
            let ink = highlight.ink(tokens.appearance).rgb;
            Style::new().fg(self.depth.colour(ink))
        })
    }

    /// One of the seven accents, whichever is chosen for the theme.
    pub fn ink(&self, accent: Accent) -> Style {
        nth_of(&Accent::ALL, accent).map_or(self.accent, |index| self.accents[index])
    }

    /// The icon of a fixed row of the sidebar.
    pub fn row(&self, row: SidebarRow) -> Style {
        nth_of(&SidebarRow::ALL, row).map_or(self.accent, |index| self.rows[index])
    }

    /// `colour` as it is under the scrim of a box over the page.
    pub fn dimmed(&self, colour: Color) -> Color {
        let scrim = self.tokens.as_ref().map(|tokens| tokens.derived().scrim);
        match (colour, scrim) {
            (Color::Rgb(r, g, b), Some(scrim)) => {
                let under = Rgb { r, g, b };
                Depth::Full.colour(scrim.rgb.mix(under, scrim.alpha))
            }
            _ => colour,
        }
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
        // A dark grey is distinct from black.
        assert_eq!(nearest(Rgb::hex(0x211f1d)), 234);
    }

    #[test]
    fn the_sheet_is_the_theme_s() {
        let look = Look::theme(&ThemeTokens::pro_light(Accent::default()), Depth::Full);
        assert_eq!(look.text.bg, Some(Color::Rgb(0xff, 0xff, 0xff)));
        assert_eq!(look.text.fg, Some(Color::Rgb(0x1c, 0x20, 0x26)));
    }
}

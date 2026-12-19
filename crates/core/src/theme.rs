//! Themes: the nine colours a theme supplies, and everything the app derives from them.
//!
//! The values and formulas are those of the design document, section 5, which took them
//! from the mockup. A view never holds a colour of its own; it asks for one of these.

use serde::{Deserialize, Serialize};

use crate::colour::{Rgb, Rgba};

/// Whether a theme is light or dark. A few derived colours depend on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appearance {
    Light,
    Dark,
}

/// The accent setting (the design document, section 5.4). It applies to the Paper themes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Accent {
    #[default]
    InkBlue,
    Petrol,
    Forest,
    Ochre,
    Plum,
    Graphite,
    Red,
}

impl Accent {
    /// Every accent, in the order the settings show them.
    pub const ALL: [Accent; 7] = [
        Accent::InkBlue,
        Accent::Petrol,
        Accent::Forest,
        Accent::Ochre,
        Accent::Plum,
        Accent::Graphite,
        Accent::Red,
    ];

    /// The name shown to the user.
    pub fn label(self) -> &'static str {
        match self {
            Accent::InkBlue => "Ink blue",
            Accent::Petrol => "Petrol",
            Accent::Forest => "Forest",
            Accent::Ochre => "Ochre",
            Accent::Plum => "Plum",
            Accent::Graphite => "Graphite",
            Accent::Red => "Red",
        }
    }

    /// The accent's value against a light or a dark sheet.
    pub fn colour(self, appearance: Appearance) -> Rgb {
        let (light, dark) = match self {
            Accent::InkBlue => (0x2f5aa8, 0x8fb0f0),
            Accent::Petrol => (0x1c6e78, 0x6fc7cf),
            Accent::Forest => (0x2f6f4f, 0x86c9a3),
            Accent::Ochre => (0xa8690f, 0xe3b262),
            Accent::Plum => (0x7b4a94, 0xc9a2e0),
            Accent::Graphite => (0x3d3833, 0xd9d2c8),
            Accent::Red => (0xc4432e, 0xf0705a),
        };
        Rgb::hex(match appearance {
            Appearance::Light => light,
            Appearance::Dark => dark,
        })
    }
}

/// What a callout is telling the user (the design document, section 7.11).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Something worth knowing, with nothing to do about it.
    Info,
    /// Something asked for was done.
    Success,
    /// Something happened that the user may want to act on.
    Warning,
    /// Something asked for could not be done.
    Error,
}

impl Status {
    /// Every status, in the order the design document lists them.
    pub const ALL: [Status; 4] = [
        Status::Info,
        Status::Success,
        Status::Warning,
        Status::Error,
    ];

    /// The accent a status borrows its colour from. The colour is that accent's value
    /// whatever accent the user has chosen, so a warning reads as a warning under every
    /// one of them. A status colour is not a use of the accent.
    pub fn accent(self) -> Accent {
        match self {
            Status::Info => Accent::InkBlue,
            Status::Success => Accent::Forest,
            Status::Warning => Accent::Ochre,
            Status::Error => Accent::Red,
        }
    }

    /// The colours of a callout with this status, against a light or a dark sheet.
    pub fn tint(self, appearance: Appearance) -> StatusTint {
        let mark = self.accent().colour(appearance);
        StatusTint {
            mark,
            wash: mark.alpha(0.09),
            edge: mark.alpha(0.28),
        }
    }
}

/// The three colours a callout takes from its status.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StatusTint {
    /// The icon.
    pub mark: Rgb,
    /// The fill, over the sheet: the mark at 9%.
    pub wash: Rgba,
    /// The edge: the mark at 28%.
    pub edge: Rgba,
}

/// How opaque the window's glass is unless the user says otherwise: the theme's `panel`
/// colour at this much, over the blurred desktop (the design document, section 5.2). It is
/// the one derived value a user can change, in Settings.
pub const DEFAULT_GLASS_OPACITY: f32 = 0.70;

/// A theme the app has, as the theme picker lists it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemeInfo {
    /// The name in the settings file: `paper-light`.
    pub id: &'static str,
    /// The name in the picker: `Paper Light`.
    pub name: &'static str,
    pub appearance: Appearance,
    /// Whether the accent setting applies. The Paper themes take it; a bundled IDE theme
    /// brings its own accent (the design document, section 5.4).
    pub uses_accent: bool,
}

pub const PAPER_LIGHT: &str = "paper-light";
pub const PAPER_DARK: &str = "paper-dark";

const BUILT_IN: [ThemeInfo; 2] = [
    ThemeInfo {
        id: PAPER_LIGHT,
        name: "Paper Light",
        appearance: Appearance::Light,
        uses_accent: true,
    },
    ThemeInfo {
        id: PAPER_DARK,
        name: "Paper Dark",
        appearance: Appearance::Dark,
        uses_accent: true,
    },
];

/// Every theme the app has, in the order the picker shows them. A theme added here, with
/// its colours in [`ThemeTokens::built_in`], appears in Settings with nothing else to do.
pub fn built_in() -> &'static [ThemeInfo] {
    &BUILT_IN
}

/// The theme with this id, if the app has one.
pub fn find(id: &str) -> Option<&'static ThemeInfo> {
    BUILT_IN.iter().find(|theme| theme.id == id)
}

/// The theme used when a setting names one the app does not have: the first of that
/// appearance.
pub fn fallback(appearance: Appearance) -> &'static ThemeInfo {
    BUILT_IN
        .iter()
        .find(|theme| theme.appearance == appearance)
        .unwrap_or(&BUILT_IN[0])
}

/// The nine colours a theme supplies (the design document, section 5.1).
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeTokens {
    pub name: &'static str,
    pub appearance: Appearance,
    /// The sheet. Also the text colour on accent-filled marks.
    pub bg: Rgb,
    /// The glass tint and, mixed with `bg`, code blocks.
    pub panel: Rgb,
    /// Text.
    pub fg: Rgb,
    /// Tertiary text: dates, counts, markdown marks, placeholders.
    pub muted: Rgb,
    /// The single accent.
    pub accent: Rgb,
    pub keyword: Rgb,
    pub function: Rgb,
    pub type_: Rgb,
    pub string: Rgb,
}

impl ThemeTokens {
    /// The colours of the theme with this id. The accent is used only by themes that
    /// take one.
    pub fn built_in(id: &str, accent: Accent) -> Option<Self> {
        match id {
            PAPER_LIGHT => Some(Self::paper_light(accent)),
            PAPER_DARK => Some(Self::paper_dark(accent)),
            _ => None,
        }
    }

    /// Paper Light, the app's own light theme.
    pub fn paper_light(accent: Accent) -> Self {
        ThemeTokens {
            name: "Paper Light",
            appearance: Appearance::Light,
            bg: Rgb::hex(0xfcfbf8),
            panel: Rgb::hex(0xece4d8),
            fg: Rgb::hex(0x26221e),
            muted: Rgb::hex(0xa0968a),
            accent: accent.colour(Appearance::Light),
            keyword: Rgb::hex(0x8f3f8c),
            function: Rgb::hex(0x2f5aa8),
            type_: Rgb::hex(0x9a5f14),
            string: Rgb::hex(0x3c7a45),
        }
    }

    /// Paper Dark, the app's own dark theme.
    pub fn paper_dark(accent: Accent) -> Self {
        ThemeTokens {
            name: "Paper Dark",
            appearance: Appearance::Dark,
            bg: Rgb::hex(0x211f1d),
            panel: Rgb::hex(0x161412),
            fg: Rgb::hex(0xebe5dd),
            muted: Rgb::hex(0x7a7168),
            accent: accent.colour(Appearance::Dark),
            keyword: Rgb::hex(0xdd98d4),
            function: Rgb::hex(0x8fb4ee),
            type_: Rgb::hex(0xdfb074),
            string: Rgb::hex(0x93cc98),
        }
    }

    /// The colours the app computes from the nine. A theme cannot override them.
    pub fn derived(&self) -> Derived {
        let selection = self.fg.alpha(0.08);
        Derived {
            glass: self.panel.alpha(DEFAULT_GLASS_OPACITY),
            secondary: self.fg.mix(self.bg, 0.64),
            hairline: self.fg.alpha(0.10),
            selection,
            hover: self.fg.alpha(0.04),
            field: self.fg.alpha(0.07),
            pressed: self.fg.alpha(0.14),
            focus_ring: self.fg.alpha(0.30),
            code_background: self.panel.mix(self.bg, 0.5),
            accent_wash: self.accent.alpha(0.12),
            link_underline: self.accent.alpha(0.35),
            text_selection: self.accent.alpha(0.22),
            capture_panel: self.bg.alpha(0.82),
            selected_note: match self.appearance {
                Appearance::Light => self.bg.alpha(0.38),
                Appearance::Dark => selection,
            },
            selected_note_edge: match self.appearance {
                Appearance::Light => Some(self.fg.alpha(0.10)),
                Appearance::Dark => None,
            },
            sheet_shadow_near: Rgb::BLACK.alpha(0.05),
            sheet_shadow_far: Rgb::BLACK.alpha(0.11),
            control_shadow: Rgb::BLACK.alpha(0.16),
            panel_shadow: Rgb::BLACK.alpha(0.34),
            scrim: Rgb::BLACK.alpha(0.16),
        }
    }
}

/// The derived colours (the design document, sections 4, 5.2 and 8).
#[derive(Clone, Debug, PartialEq)]
pub struct Derived {
    /// The window background: `panel` at 64% over the blurred desktop.
    pub glass: Rgba,
    /// Secondary text: 64% `fg` mixed with 36% `bg`.
    pub secondary: Rgb,
    /// Dividers and the edge of the sheet: `fg` at 10%.
    pub hairline: Rgba,
    /// The selected sidebar row: `fg` at 8%.
    pub selection: Rgba,
    /// A hovered row: the selection tint at half strength.
    pub hover: Rgba,
    /// Search field, buttons and the switch track: `fg` at 7%.
    pub field: Rgba,
    /// A pressed control: the field tint at double strength.
    pub pressed: Rgba,
    /// Keyboard focus: `fg` at 30%.
    pub focus_ring: Rgba,
    /// Code blocks: half `panel`, half `bg`.
    pub code_background: Rgb,
    /// `accent` at 12%.
    pub accent_wash: Rgba,
    /// `accent` at 35%.
    pub link_underline: Rgba,
    /// Selected text in the note: `accent` at 22%.
    pub text_selection: Rgba,
    /// The capture panel: `bg` at 82% over blur.
    pub capture_panel: Rgba,
    /// The selected note in the list: `bg` at 38% in light themes, the selection tint in
    /// dark ones. Deliberately quieter than the sheet.
    pub selected_note: Rgba,
    /// The hairline inset edge of the selected note, in light themes only.
    pub selected_note_edge: Option<Rgba>,
    /// The sheet's shadow close to it: `0 2 4` at 5% black.
    pub sheet_shadow_near: Rgba,
    /// The sheet's wider shadow: `0 8 26` at 11% black.
    pub sheet_shadow_far: Rgba,
    /// The shadow under the active segment of a switch: `0 1 2` at 16% black.
    pub control_shadow: Rgba,
    /// The shadow under a panel that floats over the window, as the capture panel's:
    /// `0 26 76` at 34% black.
    pub panel_shadow: Rgba,
    /// What dims the window behind something shown over it: 16% black, as the mockup
    /// puts behind the capture panel.
    pub scrim: Rgba,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paper_themes_match_the_design_document() {
        let light = ThemeTokens::paper_light(Accent::default());
        assert_eq!(light.bg.to_string(), "#fcfbf8");
        assert_eq!(light.panel.to_string(), "#ece4d8");
        assert_eq!(light.fg.to_string(), "#26221e");
        assert_eq!(light.muted.to_string(), "#a0968a");
        assert_eq!(light.accent.to_string(), "#2f5aa8");

        let dark = ThemeTokens::paper_dark(Accent::default());
        assert_eq!(dark.bg.to_string(), "#211f1d");
        assert_eq!(dark.panel.to_string(), "#161412");
        assert_eq!(dark.fg.to_string(), "#ebe5dd");
        assert_eq!(dark.muted.to_string(), "#7a7168");
        assert_eq!(dark.accent.to_string(), "#8fb0f0");
    }

    #[test]
    fn every_accent_has_a_light_and_a_dark_value() {
        for accent in Accent::ALL {
            assert_ne!(
                accent.colour(Appearance::Light),
                accent.colour(Appearance::Dark),
                "{}",
                accent.label()
            );
        }
        assert_eq!(Accent::Red.colour(Appearance::Light).to_string(), "#c4432e");
        assert_eq!(Accent::Red.colour(Appearance::Dark).to_string(), "#f0705a");
    }

    #[test]
    fn a_status_takes_its_colours_from_a_fixed_accent() {
        let warning = Status::Warning.tint(Appearance::Light);
        assert_eq!(warning.mark.to_string(), "#a8690f");
        assert_eq!(warning.wash, warning.mark.alpha(0.09));
        assert_eq!(warning.edge, warning.mark.alpha(0.28));
        assert_eq!(
            Status::Error.tint(Appearance::Dark).mark.to_string(),
            "#f0705a"
        );
        // No two statuses share a colour, in either appearance.
        for appearance in [Appearance::Light, Appearance::Dark] {
            for (index, status) in Status::ALL.iter().enumerate() {
                for other in &Status::ALL[index + 1..] {
                    assert_ne!(status.tint(appearance).mark, other.tint(appearance).mark);
                }
            }
        }
    }

    #[test]
    fn derived_colours_follow_the_formulas() {
        let theme = ThemeTokens::paper_light(Accent::default());
        let derived = theme.derived();
        assert_eq!(derived.glass, theme.panel.alpha(0.70));
        assert_eq!(derived.hairline, theme.fg.alpha(0.10));
        assert_eq!(derived.selection, theme.fg.alpha(0.08));
        assert_eq!(derived.field, theme.fg.alpha(0.07));
        assert_eq!(derived.accent_wash, theme.accent.alpha(0.12));
        assert_eq!(derived.capture_panel, theme.bg.alpha(0.82));
        // 64% #26221e over 36% #fcfbf8.
        assert_eq!(derived.secondary.to_string(), "#73706c");
        assert_eq!(derived.code_background.to_string(), "#f4f0e8");
    }

    #[test]
    fn the_selected_note_is_paper_in_light_themes_and_a_tint_in_dark_ones() {
        let light = ThemeTokens::paper_light(Accent::default()).derived();
        let dark_theme = ThemeTokens::paper_dark(Accent::default());
        let dark = dark_theme.derived();
        assert_eq!(light.selected_note.alpha, 0.38);
        assert!(light.selected_note_edge.is_some());
        assert_eq!(dark.selected_note, dark_theme.fg.alpha(0.08));
        assert!(dark.selected_note_edge.is_none());
    }

    #[test]
    fn accents_are_stored_by_a_stable_name() {
        assert_eq!(
            serde_json::to_string(&Accent::InkBlue).ok().as_deref(),
            Some("\"ink-blue\"")
        );
        assert_eq!(
            serde_json::from_str::<Accent>("\"graphite\"").ok(),
            Some(Accent::Graphite)
        );
    }

    #[test]
    fn every_listed_theme_has_colours_of_its_own_appearance() {
        assert!(!built_in().is_empty());
        for theme in built_in() {
            let tokens = ThemeTokens::built_in(theme.id, Accent::default());
            assert_eq!(
                tokens.as_ref().map(|tokens| tokens.appearance),
                Some(theme.appearance),
                "{}",
                theme.id
            );
            assert_eq!(tokens.map(|tokens| tokens.name), Some(theme.name));
            assert_eq!(find(theme.id), Some(theme));
        }
        assert_eq!(find("dracula"), None);
        assert_eq!(ThemeTokens::built_in("dracula", Accent::default()), None);
    }

    #[test]
    fn there_is_a_fallback_for_each_appearance() {
        assert_eq!(fallback(Appearance::Light).appearance, Appearance::Light);
        assert_eq!(fallback(Appearance::Dark).appearance, Appearance::Dark);
    }
}

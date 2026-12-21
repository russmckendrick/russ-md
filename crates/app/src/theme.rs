//! The colours every view paints with.
//!
//! `core` holds a theme's nine colours and the arithmetic that derives the rest. This
//! module turns them into GPUI colours once, when the theme changes, and keeps them in a
//! global. Views read the global and hold no colour of their own.

use std::sync::Arc;

use gpui_kit::{
    App, BoxShadow, Div, Global, Hsla, Pixels, Rgba, Styled, Window, base::Root, component::Theme,
    component::ThemeMode, component::highlighter::HighlightTheme, div, point, px,
};
use russmd_core::colour;
use russmd_core::settings::NoteFont;
use russmd_core::theme::{Accent, Appearance, Contrast, Status, ThemeTokens};

use crate::reader::Diagrams;
use crate::session::Session;
use crate::system;

/// The system serif, New York. GPUI does not resolve it by its public name.
pub const SERIF: &str = ".AppleSystemUIFontSerif";
/// The system sans-serif, SF Pro.
pub const SANS: &str = ".SystemUIFont";
/// The system monospace, SF Mono.
pub const MONO: &str = ".AppleSystemUIFontMonospaced";

/// How a note's text is set, as Settings → Editor has it: the family of its body, its
/// size, and how wide its column may grow (the plan, section 4; the design document,
/// section 6.1). The design's values are the defaults.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteType {
    /// The family of the body. Titles and headings stay in the serif, code in the
    /// monospace.
    pub family: &'static str,
    /// The body's size in the read view, in points.
    pub size: f32,
    /// What the design's other sizes in a note are multiplied by: 1 at the default size.
    pub scale: f32,
    /// The widest the note's column grows, in points.
    pub width: f32,
    full_width: bool,
}

impl NoteType {
    pub fn global(cx: &App) -> NoteType {
        let settings = &Session::global(cx).settings;
        NoteType {
            family: match settings.note_font() {
                NoteFont::System => SANS,
                NoteFont::Serif => SERIF,
                NoteFont::Mono => MONO,
            },
            size: f32::from(settings.text_size()),
            scale: settings.text_scale(),
            width: f32::from(settings.line_width()),
            full_width: settings.editor_full_width,
        }
    }

    /// The surrounding page supplies the same side padding at either width.
    pub fn column(&self) -> Div {
        let column = div().w_full();
        if self.full_width {
            column
        } else {
            column.max_w(px(self.width))
        }
    }

    /// One of the design's sizes for a note, at the size the user has set, to the
    /// nearest half point.
    pub fn scaled(&self, points: f32) -> Pixels {
        px((points * self.scale * 2.).round() / 2.)
    }

    /// The size of the text in the edit view: half a point under the read view's, as
    /// the design has them (15.5 and 16).
    pub fn edit_size(&self) -> Pixels {
        px(self.size - 0.5)
    }
}

/// The theme in use, as GPUI colours.
#[derive(Clone, Debug)]
pub struct Palette {
    pub dark: bool,
    /// The sheet.
    pub bg: Hsla,
    pub fg: Hsla,
    pub muted: Hsla,
    pub accent: Hsla,
    /// Secondary text.
    pub secondary: Hsla,
    /// The window's own background, over the blurred desktop.
    pub glass: Hsla,
    /// The glass tint with nothing behind it, for the theme previews in Settings.
    pub panel: Hsla,
    /// Whether macOS Reduce Transparency has made the glass solid.
    pub reduce_transparency: bool,
    /// Whether this is drawn as macOS Increase Contrast has it: stronger hairlines and
    /// tints, and secondary text in the text colour (the design document, section 10).
    pub increase_contrast: bool,
    pub hairline: Hsla,
    pub selection: Hsla,
    pub hover: Hsla,
    pub field: Hsla,
    pub pressed: Hsla,
    pub focus_ring: Hsla,
    pub text_selection: Hsla,
    /// A place find-in-note found: a wash of the accent, at 12%.
    pub accent_wash: Hsla,
    /// The place find-in-note is on: the accent at 35%.
    pub current_match: Hsla,
    pub selected_note: Hsla,
    pub selected_note_edge: Option<Hsla>,
    /// Behind code, in the edit view and the read view.
    pub code_background: Hsla,
    /// The wavy line under a misspelt word: the red accent for the theme's appearance,
    /// whatever accent is chosen.
    pub misspelling: Hsla,
    /// The ring round a folder that a dragged note is over: `fg` at 30%.
    pub drop_ring: Hsla,
    /// What dims the window behind an enlarged diagram: black at 16%.
    pub scrim: Hsla,
    /// The capture panel's tint over its blur: `bg` at 82%, or solid `bg` when macOS
    /// Reduce Transparency is on.
    pub capture_panel: Hsla,
    /// The colours of the four kinds of callout, in the order of `Status::ALL`.
    status: [Tint; 4],
    sheet_shadow_near: Hsla,
    sheet_shadow_far: Hsla,
    control_shadow: Hsla,
    panel_shadow: Hsla,
}

impl Global for Palette {}

/// The colours a callout takes from its status: its icon, its fill and its edge.
#[derive(Clone, Copy, Debug)]
pub struct Tint {
    pub mark: Hsla,
    pub wash: Hsla,
    pub edge: Hsla,
}

pub fn solid(colour: colour::Rgb) -> Hsla {
    translucent(colour.opaque())
}

fn translucent(colour: colour::Rgba) -> Hsla {
    Rgba {
        r: f32::from(colour.rgb.r) / 255.,
        g: f32::from(colour.rgb.g) / 255.,
        b: f32::from(colour.rgb.b) / 255.,
        a: colour.alpha,
    }
    .into()
}

impl Palette {
    /// The theme at the usual contrast, which is how a preview of it is drawn.
    pub fn new(theme: &ThemeTokens) -> Self {
        Palette::at(theme, Contrast::Standard)
    }

    /// The theme at the contrast macOS asks for.
    pub fn at(theme: &ThemeTokens, contrast: Contrast) -> Self {
        let derived = theme.derived_at(contrast);
        Palette {
            dark: theme.appearance == Appearance::Dark,
            bg: solid(theme.bg),
            fg: solid(theme.fg),
            muted: solid(theme.muted),
            accent: solid(theme.accent),
            secondary: solid(derived.secondary),
            glass: translucent(derived.glass),
            panel: solid(theme.panel),
            reduce_transparency: false,
            increase_contrast: contrast.increased(),
            hairline: translucent(derived.hairline),
            selection: translucent(derived.selection),
            hover: translucent(derived.hover),
            field: translucent(derived.field),
            pressed: translucent(derived.pressed),
            focus_ring: translucent(derived.focus_ring),
            text_selection: translucent(derived.text_selection),
            accent_wash: translucent(derived.accent_wash),
            current_match: translucent(derived.link_underline),
            selected_note: translucent(derived.selected_note),
            selected_note_edge: derived.selected_note_edge.map(translucent),
            code_background: solid(derived.code_background),
            misspelling: solid(Accent::Red.colour(theme.appearance)),
            drop_ring: translucent(theme.fg.alpha(0.3)),
            scrim: translucent(derived.scrim),
            capture_panel: translucent(derived.capture_panel),
            status: Status::ALL.map(|status| {
                let tint = status.tint_at(theme.appearance, contrast);
                Tint {
                    mark: solid(tint.mark),
                    wash: translucent(tint.wash),
                    edge: translucent(tint.edge),
                }
            }),
            sheet_shadow_near: translucent(derived.sheet_shadow_near),
            sheet_shadow_far: translucent(derived.sheet_shadow_far),
            control_shadow: translucent(derived.control_shadow),
            panel_shadow: translucent(derived.panel_shadow),
        }
    }

    pub fn global(cx: &App) -> &Palette {
        cx.global::<Palette>()
    }

    /// The colours of a callout with this status.
    pub fn status(&self, status: Status) -> Tint {
        let index = Status::ALL
            .iter()
            .position(|other| *other == status)
            .unwrap_or_default();
        self.status[index]
    }

    /// The sheet's edge and shadow: a half-point hairline, `0 2 4` at 5% black and
    /// `0 8 26` at 11% black (the design document, section 4).
    pub fn sheet_shadow(&self) -> Vec<BoxShadow> {
        vec![
            BoxShadow {
                color: self.hairline,
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(0.5),
                inset: false,
            },
            BoxShadow {
                color: self.sheet_shadow_near,
                offset: point(px(0.), px(2.)),
                blur_radius: px(4.),
                spread_radius: px(0.),
                inset: false,
            },
            BoxShadow {
                color: self.sheet_shadow_far,
                offset: point(px(0.), px(8.)),
                blur_radius: px(26.),
                spread_radius: px(0.),
                inset: false,
            },
        ]
    }

    /// The edge and shadow of a panel that floats over the window, as the design gives
    /// the capture panel (section 7.8): a hairline, and `0 26 76` at 34% black.
    pub fn panel_shadow(&self) -> Vec<BoxShadow> {
        vec![
            BoxShadow {
                color: self.hairline,
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(0.5),
                inset: false,
            },
            BoxShadow {
                color: self.panel_shadow,
                offset: point(px(0.), px(26.)),
                blur_radius: px(76.),
                spread_radius: px(0.),
                inset: false,
            },
        ]
    }

    /// The shadow under the active segment of a switch: `0 1 2` at 16% black.
    pub fn control_shadow(&self) -> Vec<BoxShadow> {
        vec![BoxShadow {
            color: self.control_shadow,
            offset: point(px(0.), px(1.)),
            blur_radius: px(2.),
            spread_radius: px(0.),
            inset: false,
        }]
    }

    /// The ring round a folder that a dragged note is over: 1.5 wide.
    pub fn drop_ring_shadow(&self) -> Vec<BoxShadow> {
        vec![BoxShadow {
            color: self.drop_ring,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.5),
            inset: true,
        }]
    }

    /// The hairline inset edge of the selected note, in light themes.
    pub fn selected_note_shadow(&self) -> Vec<BoxShadow> {
        self.selected_note_edge
            .map(|color| BoxShadow {
                color,
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(0.5),
                inset: true,
            })
            .into_iter()
            .collect()
    }
}

/// Applies the theme the session calls for, given how macOS is set now. Called at launch,
/// when a setting changes and when macOS switches between light and dark. The Dock icon
/// follows the accent and the appearance too, so it is brought up to date here.
pub fn refresh(cx: &mut App) {
    let reduce_transparency = system::reduce_transparency();
    let session = Session::global(cx);
    let tokens = session.tokens(cx.window_appearance());
    let glass = session.glass(reduce_transparency);
    let contrast = session.contrast(system::increase_contrast());
    apply(&tokens, glass, reduce_transparency, contrast, cx);
    crate::dock_icon::refresh(cx);
}

/// Applies the theme again if Reduce Transparency or Increase Contrast has been switched
/// since it was last applied. macOS does not tell GPUI, so each window asks when it
/// comes to the front.
pub fn refresh_if_system_changed(cx: &mut App) {
    let contrast = Session::global(cx).contrast(system::increase_contrast());
    let palette = Palette::global(cx);
    if system::reduce_transparency() != palette.reduce_transparency
        || contrast.increased() != palette.increase_contrast
    {
        refresh(cx);
    }
}

/// Makes `theme` the theme of the whole app: our own palette, and GPUI Kit's theme, so
/// that the Kit components we use (the editor, scrollbars) take the same colours.
///
/// `glass` is how opaque the window's glass is, from 0 to 1.
pub fn apply(
    theme: &ThemeTokens,
    glass: f32,
    reduce_transparency: bool,
    contrast: Contrast,
    cx: &mut App,
) {
    let mut palette = Palette::at(theme, contrast);
    palette.glass = translucent(theme.panel.alpha(glass));
    palette.reduce_transparency = reduce_transparency;
    if reduce_transparency {
        palette.capture_panel = palette.bg;
    }
    let mode = if palette.dark {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    // Switching mode loads GPUI Kit's own colours for it, so it comes first.
    Theme::change(mode, None, cx);
    Theme::update(cx, |kit| {
        kit.font_family = SANS.into();
        kit.colors.background = palette.bg;
        kit.colors.foreground = palette.fg;
        kit.colors.muted_foreground = palette.muted;
        kit.colors.border = palette.hairline;
        kit.colors.input = palette.hairline;
        kit.colors.caret = palette.accent;
        kit.colors.link = palette.accent;
        kit.colors.ring = palette.focus_ring;
        kit.colors.selection = palette.text_selection;
        kit.colors.primary = palette.accent;
        kit.colors.primary_foreground = palette.bg;
        kit.colors.popover = palette.bg;
        kit.colors.popover_foreground = palette.fg;
        // What GPUI Kit calls the accent is its highlighted row, in the palette and in
        // the list of notes offered after `[[`. Here that is the selection tint; the
        // theme's accent is kept for the places the design lists (section 5.5).
        kit.colors.accent = palette.selection;
        kit.colors.accent_foreground = palette.fg;
        // The Settings window is built from GPUI Kit's sidebar, group boxes and switch.
        kit.colors.sidebar = palette.bg;
        kit.colors.sidebar_foreground = palette.fg;
        kit.colors.sidebar_border = palette.hairline;
        kit.colors.sidebar_accent = palette.selection;
        kit.colors.sidebar_accent_foreground = palette.fg;
        kit.colors.group_box = palette.field;
        kit.colors.group_box_foreground = palette.fg;
        kit.colors.switch = palette.pressed;
        kit.colors.switch_thumb = palette.bg;
        kit.colors.slider_bar = palette.secondary;
        kit.colors.slider_thumb = palette.bg;
        kit.colors.scrollbar = palette.glass.opacity(0.);
        kit.colors.scrollbar_thumb = palette.focus_ring;
        kit.colors.scrollbar_thumb_hover = palette.muted;
        if let Some(syntax) = syntax_colours(theme) {
            kit.highlight_theme = syntax;
        }
    });
    Diagrams::set_theme(theme, cx);
    cx.set_global(palette);
    cx.refresh_windows();
}

/// The colours of highlighted code in the read view: the theme's four syntax colours, and
/// nothing else, so that everything the four do not name stays in the text colour (the
/// design document, section 7.6).
///
/// GPUI Kit's highlight theme cannot be built field by field from outside the Kit, so it
/// is read from the same JSON a theme file would hold.
pub fn syntax_colours(theme: &ThemeTokens) -> Option<Arc<HighlightTheme>> {
    let colour = |colour: colour::Rgb| serde_json::json!({ "color": colour.to_string() });
    let appearance = match theme.appearance {
        Appearance::Light => "light",
        Appearance::Dark => "dark",
    };
    let syntax = serde_json::json!({
        "name": theme.name,
        "appearance": appearance,
        "style": {
            // What GPUI Kit underlines a misspelt word with in a text area: the capture
            // panel's. The editor's underlines are drawn by the workspace in the same red.
            "error": Accent::Red.colour(theme.appearance).to_string(),
            "syntax": {
                "keyword": colour(theme.keyword),
                "function": colour(theme.function),
                "constructor": colour(theme.function),
                "type": colour(theme.type_),
                "enum": colour(theme.type_),
                "string": colour(theme.string),
                "string.escape": colour(theme.string),
                "string.regex": colour(theme.string),
                "string.special": colour(theme.string),
                "string.special.symbol": colour(theme.string)
            }
        }
    });
    match serde_json::from_value::<HighlightTheme>(syntax) {
        Ok(syntax) => Some(Arc::new(syntax)),
        Err(error) => {
            eprintln!("russmd: the code colours could not be set: {error}");
            None
        }
    }
}

/// Paints the window itself with the glass tint. GPUI Kit's root view would otherwise
/// fill the window with the opaque background colour and hide the blur.
pub fn tint_window(window: &mut Window, cx: &mut App) {
    use gpui_kit::Styled as _;
    let glass = Palette::global(cx).glass;
    // The root is not there yet while the window is still being built.
    if let Some(Some(root)) = window.root::<Root>() {
        root.update(cx, |root, cx| {
            root.style().background = Some(glass.into());
            cx.notify();
        });
    }
}

#[cfg(test)]
mod syntax_tests {
    use super::*;

    #[test]
    fn the_code_colours_are_read_for_every_built_in_theme() {
        let themes = russmd_core::theme::Themes::bundled();
        for info in themes.list() {
            let theme = themes.tokens(&info.id, Default::default());
            assert!(
                theme.as_ref().and_then(syntax_colours).is_some(),
                "{}",
                info.id
            );
        }
    }
}

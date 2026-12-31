//! Themes: the nine colours a theme supplies, and everything the app derives from them.
//!
//! The values and formulas are those of the design document, section 5, which took them
//! from the mockup. A view never holds a colour of its own; it asks for one of these.
//!
//! The list of themes is a value, [`Themes`]: the app's own two, the thirteen it is
//! shipped with, and any file in the app's themes folder (`theme_file` has the format).

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::colour::{Rgb, Rgba};
use crate::terrain::{COLOURS, Inks};
use crate::theme_file::{self, ThemeFile};
use crate::{Error, Result, lang};

/// Whether a theme is light or dark. A few derived colours depend on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appearance {
    Light,
    Dark,
}

/// An accent the user can choose for every theme (the design document, section 5.4).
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
            Accent::InkBlue => lang::themes::ink_blue(),
            Accent::Petrol => lang::themes::petrol(),
            Accent::Forest => lang::themes::forest(),
            Accent::Ochre => lang::themes::ochre(),
            Accent::Plum => lang::themes::plum(),
            Accent::Graphite => lang::themes::graphite(),
            Accent::Red => lang::themes::red(),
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

    /// The colours of a callout that borrows this accent. With Increase Contrast the
    /// fill and the edge are twice as strong; the mark is the same.
    pub fn tint_at(self, appearance: Appearance, contrast: Contrast) -> StatusTint {
        let mark = self.colour(appearance);
        let tints = contrast.tints();
        StatusTint {
            mark,
            wash: mark.alpha(0.09 * tints),
            edge: mark.alpha(0.28 * tints),
        }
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
        self.tint_at(appearance, Contrast::Standard)
    }

    /// The same, at the contrast macOS asks for.
    pub fn tint_at(self, appearance: Appearance, contrast: Contrast) -> StatusTint {
        self.accent().tint_at(appearance, contrast)
    }
}

/// The pen that highlighted words are marked with, which the user chooses for every theme
/// (the design document, section 5.4). Each is an ink that the sheet shows through.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Highlight {
    #[default]
    Yellow,
    Orange,
    Pink,
    Purple,
    Blue,
    Green,
}

impl Highlight {
    /// Every pen, in the order they are offered.
    pub const ALL: [Highlight; 6] = [
        Highlight::Yellow,
        Highlight::Orange,
        Highlight::Pink,
        Highlight::Purple,
        Highlight::Blue,
        Highlight::Green,
    ];

    /// The least that the ink is thinned to for the words on it to be read.
    const THINNEST: f32 = 0.17;

    /// The name shown to the user.
    pub fn label(self) -> &'static str {
        match self {
            Highlight::Yellow => lang::themes::yellow(),
            Highlight::Orange => lang::themes::orange(),
            Highlight::Pink => lang::themes::pink(),
            Highlight::Purple => lang::themes::purple(),
            Highlight::Blue => lang::themes::blue(),
            Highlight::Green => lang::themes::green(),
        }
    }

    /// The ink over a light or a dark sheet, as strong as it is ever laid on.
    pub fn ink(self, appearance: Appearance) -> Rgba {
        let (light, dark) = match self {
            Highlight::Yellow => ((0xffd60a, 0.50), (0xffbe0b, 0.50)),
            Highlight::Orange => ((0xff9f0a, 0.40), (0xff8a1f, 0.42)),
            Highlight::Pink => ((0xff4f8b, 0.28), (0xff5c93, 0.42)),
            Highlight::Purple => ((0xa259ff, 0.24), (0xb07cff, 0.42)),
            Highlight::Blue => ((0x2f9bff, 0.28), (0x3ba0ff, 0.40)),
            Highlight::Green => ((0x30c558, 0.34), (0x34d167, 0.36)),
        };
        let (colour, strength) = match appearance {
            Appearance::Light => light,
            Appearance::Dark => dark,
        };
        Rgb::hex(colour).alpha(strength)
    }
}

/// How much contrast macOS asks for: its Increase Contrast setting (System Settings →
/// Accessibility → Display), which the design document's section 10 answers with
/// stronger hairlines, stronger tints and secondary text in the text colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Contrast {
    #[default]
    Standard,
    Increased,
}

impl Contrast {
    /// From what macOS says.
    pub fn from_system(increase: bool) -> Self {
        if increase {
            Contrast::Increased
        } else {
            Contrast::Standard
        }
    }

    pub fn increased(self) -> bool {
        self == Contrast::Increased
    }

    /// How opaque a hairline is: `fg` at 10%, or at 30%.
    fn hairline(self) -> f32 {
        match self {
            Contrast::Standard => 0.10,
            Contrast::Increased => 0.30,
        }
    }

    /// What a tint's strength is multiplied by: tints double.
    fn tints(self) -> f32 {
        match self {
            Contrast::Standard => 1.,
            Contrast::Increased => 2.,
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

/// How much of the note list's glass is `panel`; the rest is `bg`.
const LIST_GLASS: f32 = 0.40;

/// Where a theme comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// One of the themes the app is shipped with (the design document, section 5.6).
    Bundled,
    /// A file in the app's themes folder.
    Added,
}

/// A theme the app has, as the theme picker lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeInfo {
    /// The name in the settings file: `pro-light`. For a theme from a file it is the
    /// file's name without `.json`.
    pub id: String,
    /// The name in the picker: `Pro Light`.
    pub name: String,
    pub appearance: Appearance,
    pub origin: Origin,
}

pub const PRO_LIGHT: &str = "pro-light";
pub const PRO_DARK: &str = "pro-dark";
/// Preserve the appearance of settings and launch arguments from older versions.
pub(crate) fn current_id(id: &str) -> &str {
    match id {
        "paper-light" => PRO_LIGHT,
        "paper-dark" => PRO_DARK,
        _ => id,
    }
}

/// The folder of theme files inside the folder the app keeps its state in. It is never
/// in the notes folder.
pub const THEMES_FOLDER: &str = "themes";

/// Where the user's theme files are, given the folder the app keeps its state in.
pub fn themes_folder(data_dir: &Path) -> PathBuf {
    data_dir.join(THEMES_FOLDER)
}

/// The note left in a themes folder when the app makes it, so that the folder explains
/// itself. It does not end in `.json`, so it is never read as a theme.
const README_NAME: &str = "How to add a theme.txt";

const README: &str = "\
Russ.MD themes

A theme is a small JSON file of nine colours. Put one in this folder, go back to
Settings, and it is listed under Appearance with the others. Its file name, without
.json, is how the settings remember it, so renaming the file makes it a different theme.

{
  \"name\": \"Harbour\",
  \"appearance\": \"dark\",
  \"colours\": {
    \"bg\": \"#101820\",
    \"panel\": \"#0b1118\",
    \"fg\": \"#e8eef2\",
    \"muted\": \"#6b7a86\",
    \"accent\": \"#5fb3c8\",
    \"keyword\": \"#c594c5\",
    \"function\": \"#6699cc\",
    \"type\": \"#fac863\",
    \"string\": \"#99c794\"
  }
}

bg        the sheet a note is written on
panel     the glass behind it: the sidebar, and mixed with bg the note list
fg        text
muted     dates, counts, markdown marks, placeholders
accent    the caret, links, ticked boxes, today
keyword, function, type, string    code

All nine are needed, each written as #rrggbb. Every other colour in the window is worked
out from these. \"name\" is what Settings shows; without it the file's name is shown.
\"appearance\" is light or dark; without it a theme with a dark bg is a dark theme.
\"colors\" is read as well as \"colours\". Anything else in the file is ignored.

A file that cannot be used is named in Settings with the reason.
";

/// Makes the themes folder if it is not there, with a note in it that sets out the
/// format, and returns the folder. A note that is already there is left as it is. This
/// is the only thing the app ever writes into the themes folder.
pub fn ensure_themes_folder(data_dir: &Path) -> Result<PathBuf> {
    let folder = themes_folder(data_dir);
    fs::create_dir_all(&folder)
        .map_err(|error| Error::io(lang::doing::to_create(), &folder, error))?;
    let readme = folder.join(README_NAME);
    if !readme.exists() {
        crate::fs::write_atomic(&readme, README.as_bytes())?;
    }
    Ok(folder)
}

/// The most theme files read from the themes folder, and the largest one read. A theme
/// is a few hundred bytes; these only keep a folder that is not a themes folder from
/// being read whole.
const MAX_ADDED: usize = 100;
const MAX_FILE_BYTES: u64 = 64 * 1024;

/// The themes the app is shipped with beside its own two, in the order of the design
/// document's table (section 5.6), each as the file it is written in. They are read by
/// the same code as a file in the themes folder, so the format a user writes is the one
/// the app itself depends on.
const BUNDLED: [(&str, &str); 15] = [
    (PRO_LIGHT, include_str!("../themes/pro-light.json")),
    (PRO_DARK, include_str!("../themes/pro-dark.json")),
    ("dracula", include_str!("../themes/dracula.json")),
    ("nord", include_str!("../themes/nord.json")),
    ("tokyo-night", include_str!("../themes/tokyo-night.json")),
    ("one-dark", include_str!("../themes/one-dark.json")),
    (
        "catppuccin-mocha",
        include_str!("../themes/catppuccin-mocha.json"),
    ),
    ("gruvbox-dark", include_str!("../themes/gruvbox-dark.json")),
    (
        "solarized-dark",
        include_str!("../themes/solarized-dark.json"),
    ),
    ("monokai", include_str!("../themes/monokai.json")),
    ("github-dark", include_str!("../themes/github-dark.json")),
    ("github-light", include_str!("../themes/github-light.json")),
    (
        "solarized-light",
        include_str!("../themes/solarized-light.json"),
    ),
    (
        "catppuccin-latte",
        include_str!("../themes/catppuccin-latte.json"),
    ),
    (
        "gruvbox-light",
        include_str!("../themes/gruvbox-light.json"),
    ),
];

/// A file in the themes folder that could not be used, and why, in words for the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeProblem {
    /// The file's name, such as `my-theme.json`.
    pub file: String,
    pub reason: String,
}

/// A picker entry and its nine colours.
#[derive(Clone, Debug, PartialEq)]
struct Entry {
    info: ThemeInfo,
    colours: Nine,
}

/// Every theme the app has: the bundled set and the files in the themes
/// folder. The picker in Settings is drawn from this, so a theme in the list appears
/// there with nothing else to do.
#[derive(Clone, Debug, PartialEq)]
pub struct Themes {
    entries: Vec<Entry>,
    problems: Vec<ThemeProblem>,
}

impl Default for Themes {
    fn default() -> Self {
        Themes::bundled()
    }
}

impl Themes {
    /// Bundled themes in picker order, starting with Pro Light and Pro Dark.
    pub fn bundled() -> Themes {
        // A bundled file that could not be read would be a mistake in the app, caught by
        // the tests; it is left out and nothing else is lost.
        let entries = BUNDLED
            .iter()
            .filter_map(|(id, text)| Some((id, theme_file::parse(id, text).ok()?)))
            .map(|(id, file)| entry(id, file, Origin::Bundled))
            .collect();
        Themes {
            entries,
            problems: Vec::new(),
        }
    }

    /// The bundled themes and, after them, every theme file in `folder` that can be
    /// used, in the order of their file names. A file that cannot be used is left out
    /// and listed in [`Themes::problems`]. A folder that is not there adds nothing and
    /// is not a problem. Nothing is written.
    pub fn with_folder(folder: &Path) -> Themes {
        let mut themes = Themes::bundled();
        let mut files: Vec<PathBuf> = match fs::read_dir(folder) {
            Ok(entries) => entries
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.path())
                .filter(|path| is_theme_file(path))
                .collect(),
            Err(error) if error.kind() == ErrorKind::NotFound => Vec::new(),
            Err(error) => {
                themes.problems.push(ThemeProblem {
                    file: folder.display().to_string(),
                    reason: lang::themes::the_themes_folder_could_not_be(&error),
                });
                Vec::new()
            }
        };
        files.sort();
        for path in files {
            let file = file_name(&path);
            if themes.added().count() >= MAX_ADDED {
                themes.problems.push(ThemeProblem {
                    file,
                    reason: lang::themes::only_the_first_theme_files_are(MAX_ADDED),
                });
                break;
            }
            match themes.read_file(&path) {
                Ok(added) => themes.entries.push(added),
                Err(reason) => themes.problems.push(ThemeProblem { file, reason }),
            }
        }
        themes
    }

    /// Reads one file of the themes folder as a theme to add to this list.
    fn read_file(&self, path: &Path) -> std::result::Result<Entry, String> {
        let id = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .map(str::trim)
            .filter(|stem| !stem.is_empty())
            .ok_or(lang::themes::the_files_name_cannot_be_used())?;
        let canonical = id.to_ascii_lowercase();
        if let Some(taken) = self
            .entries
            .iter()
            .find(|entry| entry.info.id.eq_ignore_ascii_case(current_id(&canonical)))
        {
            return Err(match taken.info.origin {
                Origin::Added => lang::themes::another_file_is_already_the_theme(id),
                _ => lang::themes::russ_md_already_has_a_theme(id),
            });
        }
        let size = fs::metadata(path)
            .map_err(|error| lang::themes::the_file_could_not_be_read(&error))?
            .len();
        if size > MAX_FILE_BYTES {
            return Err(lang::themes::the_file_is_too_large_to().to_owned());
        }
        let text = fs::read_to_string(path)
            .map_err(|error| lang::themes::the_file_could_not_be_read(&error))?;
        Ok(entry(id, theme_file::parse(id, &text)?, Origin::Added))
    }

    fn added(&self) -> impl Iterator<Item = &Entry> {
        self.entries
            .iter()
            .filter(|entry| entry.info.origin == Origin::Added)
    }

    /// Every theme, in the order the picker shows them.
    pub fn list(&self) -> impl Iterator<Item = &ThemeInfo> {
        self.entries.iter().map(|entry| &entry.info)
    }

    /// The theme with this id, if the app has one.
    pub fn find(&self, id: &str) -> Option<&ThemeInfo> {
        self.list().find(|theme| theme.id == current_id(id))
    }

    /// The theme used when a setting names one the app does not have: the first of that
    /// appearance, which is the Pro theme of that appearance.
    pub fn fallback(&self, appearance: Appearance) -> &ThemeInfo {
        &self.fallback_entry(appearance).info
    }

    fn fallback_entry(&self, appearance: Appearance) -> &Entry {
        self.entries
            .iter()
            .find(|entry| entry.info.appearance == appearance)
            .unwrap_or(&self.entries[0])
    }

    /// The colours of the theme with this id, with `accent` in place of its own if one is
    /// given. The accent's light or dark value is used, whichever suits the theme.
    pub fn tokens(&self, id: &str, accent: Option<Accent>) -> Option<ThemeTokens> {
        let entry = self
            .entries
            .iter()
            .find(|entry| entry.info.id == current_id(id))?;
        Some(entry.tokens(accent))
    }

    /// The files in the themes folder that could not be used, in the order they were met.
    pub fn problems(&self) -> &[ThemeProblem] {
        &self.problems
    }
}

fn entry(id: &str, file: ThemeFile, origin: Origin) -> Entry {
    Entry {
        info: ThemeInfo {
            id: id.to_owned(),
            name: file.name,
            appearance: file.appearance,
            origin,
        },
        colours: file.colours,
    }
}

/// Whether a path in the themes folder is a theme file: a file ending in `.json` that is
/// not hidden.
fn is_theme_file(path: &Path) -> bool {
    let json = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("json"));
    let hidden = path
        .file_name()
        .is_some_and(|name| name.to_string_lossy().starts_with('.'));
    json && !hidden && path.is_file()
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The nine colours of a theme that brings all of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Nine {
    pub bg: Rgb,
    pub panel: Rgb,
    pub fg: Rgb,
    pub muted: Rgb,
    pub accent: Rgb,
    pub keyword: Rgb,
    pub function: Rgb,
    pub type_: Rgb,
    pub string: Rgb,
}

impl Nine {
    fn tokens(&self, info: &ThemeInfo) -> ThemeTokens {
        ThemeTokens {
            name: info.name.clone(),
            appearance: info.appearance,
            bg: self.bg,
            panel: self.panel,
            fg: self.fg,
            muted: self.muted,
            accent: self.accent,
            keyword: self.keyword,
            function: self.function,
            type_: self.type_,
            string: self.string,
            highlight: Highlight::default(),
        }
    }
}

/// The nine colours a theme supplies (the design document, section 5.1).
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeTokens {
    pub name: String,
    pub appearance: Appearance,
    /// The sheet. Also the text colour on accent-filled marks.
    pub bg: Rgb,
    /// The sidebar's glass and, mixed with `bg`, the glass of everything else and code
    /// blocks.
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
    /// The pen for highlighted words, which is the user's and no theme's.
    pub highlight: Highlight,
}

impl Entry {
    fn tokens(&self, accent: Option<Accent>) -> ThemeTokens {
        let mut tokens = self.colours.tokens(&self.info);
        if let Some(accent) = accent {
            tokens.accent = accent.colour(tokens.appearance);
        }
        tokens
    }
}

impl ThemeTokens {
    /// The same colours with this pen for highlighted words.
    pub fn with_highlight(self, highlight: Highlight) -> Self {
        Self { highlight, ..self }
    }

    /// The ink behind highlighted words. In a theme whose text is faint it is thinned until
    /// the words on it have the contrast that text needs, or nearly.
    pub fn highlight_ink(&self) -> Rgba {
        let mut ink = self.highlight.ink(self.appearance);
        while ink.alpha > Highlight::THINNEST
            && self.fg.contrast(ink.rgb.mix(self.bg, ink.alpha)) < 4.5
        {
            ink.alpha -= 0.01;
        }
        ink
    }

    /// Use the same compiled palettes for standalone renders and the picker.
    fn pro(appearance: Appearance, accent: Option<Accent>) -> Self {
        static THEMES: std::sync::LazyLock<Themes> = std::sync::LazyLock::new(Themes::bundled);
        THEMES.fallback_entry(appearance).tokens(accent)
    }

    pub fn pro_light(accent: impl Into<Option<Accent>>) -> Self {
        Self::pro(Appearance::Light, accent.into())
    }

    pub fn pro_dark(accent: impl Into<Option<Accent>>) -> Self {
        Self::pro(Appearance::Dark, accent.into())
    }

    /// The colour of the glass under the note list and round the sheet: a step from the
    /// sidebar's `panel` towards the sheet. It lies between two colours a theme's text is
    /// already read on, so no theme's quiet text is harder to read on it than on both.
    pub fn list_panel(&self) -> Rgb {
        self.panel.mix(self.bg, LIST_GLASS)
    }

    /// The colours of the Explore page's map (the design document, section 5.7): the dots,
    /// one colour for each of the folders the map tells apart and last the one for notes
    /// in none of them.
    ///
    /// They are the colours of the three drawings along the top of russ.md, as the user
    /// asked on 26 December 2026, and the same in every theme of an appearance. Each two of
    /// the first four can be told apart with red-green colour blindness; the last two are
    /// for a fifth and a sixth folder and lean on the names beside the dots.
    pub fn map_dots(&self) -> [Rgb; COLOURS] {
        let light = [0x338eff, 0xee526f, 0x7834ea, 0x006558, 0x283782, 0x009581];
        let dark = [0x338eff, 0xee526f, 0xbeabff, 0x67e4ce, 0x5462f3, 0x009581];
        let dots = match self.appearance {
            Appearance::Light => light,
            Appearance::Dark => dark,
        };
        let mut all = [self.muted; COLOURS];
        for (dot, colour) in all.iter_mut().zip(dots) {
            *dot = Rgb::hex(colour);
        }
        all
    }

    /// The wash over the ground of the map and the lines round it, in the order of
    /// [`ThemeTokens::map_dots`].
    pub fn map_inks(&self, contrast: Contrast) -> Inks {
        let line = [
            0x0079e7, 0xee526f, 0x7834ea, 0x009581, 0x5462f3, 0x36c5d4, 0x8d99ad,
        ];
        let light = [
            0x9ce0ff, 0xffd4cc, 0xd5b9ff, 0x86ecd6, 0xb9bdff, 0xa4e5ec, 0xd9dee6,
        ];
        let dark = [
            0x0d4773, 0x763553, 0x4c318f, 0x006558, 0x283782, 0x15535c, 0x4a5160,
        ];
        let (wash, wash_strength, line_strength) = match self.appearance {
            Appearance::Light => (light, 0.72, 0.95),
            Appearance::Dark => (dark, 0.8, 0.8),
        };
        Inks {
            page: self.bg,
            wash: wash.map(Rgb::hex),
            line: line.map(Rgb::hex),
            wash_strength,
            line_strength: match contrast {
                Contrast::Standard => line_strength,
                Contrast::Increased => line_strength * 1.5,
            },
        }
    }

    /// The colours the app computes from the nine. A theme cannot override them.
    pub fn derived(&self) -> Derived {
        self.derived_at(Contrast::Standard)
    }

    /// The same, at the contrast macOS asks for. With Increase Contrast, hairlines rise
    /// from 10% to 30%, the tints double and secondary text is `fg` (the design
    /// document, section 10). Everything else is as it was: the glass, the code
    /// background, the washes behind selected text and under links, and the shadows.
    pub fn derived_at(&self, contrast: Contrast) -> Derived {
        let tints = contrast.tints();
        let hairline = self.fg.alpha(contrast.hairline());
        let selection = self.fg.alpha(0.08 * tints);
        Derived {
            glass: self.list_panel().alpha(DEFAULT_GLASS_OPACITY),
            sidebar_glass: self.panel.alpha(DEFAULT_GLASS_OPACITY),
            secondary: match contrast {
                Contrast::Standard => self.fg.mix(self.bg, 0.76),
                Contrast::Increased => self.fg,
            },
            hairline,
            selection,
            hover: self.fg.alpha(0.04 * tints),
            field: self.fg.alpha(0.07 * tints),
            pressed: self.fg.alpha(0.14 * tints),
            focus_ring: self.fg.alpha(0.30),
            code_background: self.panel.mix(self.bg, 0.5),
            accent_wash: self.accent.alpha(0.12 * tints),
            link_underline: self.accent.alpha(0.35),
            text_selection: self.accent.alpha(0.22),
            capture_panel: self.bg.alpha(0.82),
            selected_note: match self.appearance {
                Appearance::Light => self.accent.alpha(0.12 * tints),
                Appearance::Dark => self.accent.alpha(0.16 * tints),
            },
            selected_note_edge: match self.appearance {
                Appearance::Light => Some(hairline),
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
    /// The window background: 40% `panel` with 60% `bg`, at 70% over the blurred desktop.
    pub glass: Rgba,
    /// The sidebar's background, a tone deeper: `panel` at 70%.
    pub sidebar_glass: Rgba,
    /// Secondary text: 76% `fg` mixed with 24% `bg`.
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
    /// The active note uses the chosen accent. Sidebar and menu selections stay neutral.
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
    fn pro_themes_match_the_design_document() {
        let light = ThemeTokens::pro_light(None);
        assert_eq!(light.bg.to_string(), "#ffffff");
        assert_eq!(light.panel.to_string(), "#e3ecf8");
        assert_eq!(light.fg.to_string(), "#1c2026");
        assert_eq!(light.muted.to_string(), "#5d6777");
        assert_eq!(light.accent.to_string(), "#0068d4");

        let dark = ThemeTokens::pro_dark(None);
        assert_eq!(dark.bg.to_string(), "#202124");
        assert_eq!(dark.panel.to_string(), "#1a2231");
        assert_eq!(dark.fg.to_string(), "#f1f2f5");
        assert_eq!(dark.muted.to_string(), "#aab4c5");
        assert_eq!(dark.accent.to_string(), "#65b3ff");
    }

    #[test]
    fn quiet_text_in_the_pro_themes_can_be_read_on_the_sheet_and_the_glass() {
        for theme in [
            ThemeTokens::pro_light(Accent::default()),
            ThemeTokens::pro_dark(Accent::default()),
        ] {
            let secondary = theme.derived().secondary;
            for behind in [theme.bg, theme.panel, theme.list_panel()] {
                let muted = theme.muted.contrast(behind);
                assert!(muted >= 4.5, "{}: {muted:.2}", theme.name);
                // The two stay apart.
                assert!(secondary.contrast(behind) > muted + 1., "{}", theme.name);
            }
        }
    }

    #[test]
    fn highlighted_words_can_be_read_in_every_theme() {
        let themes = Themes::bundled();
        for theme in themes.list() {
            for highlight in Highlight::ALL {
                let Some(tokens) = themes.tokens(&theme.id, None) else {
                    continue;
                };
                let tokens = tokens.with_highlight(highlight);
                let ink = tokens.highlight_ink();
                let behind = ink.rgb.mix(tokens.bg, ink.alpha);
                let contrast = tokens.fg.contrast(behind);
                let name = format!("{} on {}: {contrast:.2}", highlight.label(), theme.id);
                // The text of Solarized is faint before anything is laid under it.
                let least = if theme.id.starts_with("solarized") {
                    3.
                } else {
                    4.5
                };
                assert!(contrast >= least, "{name}");
                assert!(behind.contrast(tokens.bg) > 1.05, "{name} cannot be seen");
            }
        }
    }

    #[test]
    fn a_highlight_is_kept_by_name() {
        let named = serde_json::to_string(&Highlight::Purple).unwrap_or_default();
        assert_eq!(named, "\"purple\"");
        assert_eq!(Highlight::default(), Highlight::Yellow);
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
        let theme = ThemeTokens::pro_light(Accent::default());
        let derived = theme.derived();
        assert_eq!(derived.sidebar_glass, theme.panel.alpha(0.70));
        // 40% #e3ecf8 over 60% #ffffff.
        assert_eq!(theme.list_panel().to_string(), "#f4f7fc");
        assert_eq!(derived.glass, theme.list_panel().alpha(0.70));
        assert_eq!(derived.hairline, theme.fg.alpha(0.10));
        assert_eq!(derived.selection, theme.fg.alpha(0.08));
        assert_eq!(derived.field, theme.fg.alpha(0.07));
        assert_eq!(derived.accent_wash, theme.accent.alpha(0.12));
        assert_eq!(derived.capture_panel, theme.bg.alpha(0.82));
        // 76% #1c2026 over 24% #ffffff.
        assert_eq!(derived.secondary.to_string(), "#52565a");
        assert_eq!(derived.code_background.to_string(), "#f1f6fc");
    }

    #[test]
    fn selected_notes_follow_the_accent_without_recolouring_other_selections() {
        for accent in Accent::ALL {
            let light = ThemeTokens::pro_light(accent);
            let dark = ThemeTokens::pro_dark(accent);
            for (theme, opacity) in [(light, 0.12), (dark, 0.16)] {
                let colours = theme.derived();
                assert_eq!(colours.selected_note, theme.accent.alpha(opacity));
                assert_eq!(colours.selection, theme.fg.alpha(0.08));
                assert_eq!(
                    colours.selected_note_edge,
                    (theme.appearance == Appearance::Light).then_some(colours.hairline)
                );
            }
        }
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
        let themes = Themes::bundled();
        assert_eq!(themes.list().count(), 15);
        for theme in themes.list() {
            let tokens = themes.tokens(&theme.id, None);
            assert_eq!(
                tokens.as_ref().map(|tokens| tokens.appearance),
                Some(theme.appearance),
                "{}",
                theme.id
            );
            assert_eq!(tokens.map(|tokens| tokens.name).as_ref(), Some(&theme.name));
            assert_eq!(themes.find(&theme.id), Some(theme));
        }
        assert_eq!(themes.find("no-such-theme"), None);
        assert_eq!(themes.tokens("no-such-theme", None), None);
        assert!(themes.problems().is_empty());
    }

    #[test]
    fn the_pro_themes_come_first_and_every_theme_takes_an_accent() {
        let themes = Themes::bundled();
        let ids: Vec<&str> = themes.list().map(|theme| theme.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "pro-light",
                "pro-dark",
                "dracula",
                "nord",
                "tokyo-night",
                "one-dark",
                "catppuccin-mocha",
                "gruvbox-dark",
                "solarized-dark",
                "monokai",
                "github-dark",
                "github-light",
                "solarized-light",
                "catppuccin-latte",
                "gruvbox-light",
            ]
        );
        for theme in themes.list() {
            let own = themes.tokens(&theme.id, None);
            let red = themes.tokens(&theme.id, Some(Accent::Red));
            assert_eq!(
                red.as_ref().map(|tokens| tokens.accent),
                Some(Accent::Red.colour(theme.appearance)),
                "{}",
                theme.id
            );
            // The accent is all that changes.
            let accent = own.as_ref().map(|tokens| tokens.accent);
            assert_eq!(
                red.zip(accent)
                    .map(|(red, accent)| ThemeTokens { accent, ..red }),
                own,
                "{}",
                theme.id
            );
        }
        let dark = themes
            .list()
            .filter(|theme| theme.appearance == Appearance::Dark);
        assert_eq!(dark.count(), 10);
    }

    /// The table of a section of the design document, read from the document itself: each
    /// row as its first cell, such as a theme's name, and its colours.
    fn design_table(heading: &str) -> Vec<(String, Vec<String>)> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/development/design.md");
        let text = fs::read_to_string(path).unwrap_or_default();
        let section = text
            .split(heading)
            .nth(1)
            .and_then(|rest| rest.split("\n##").next())
            .unwrap_or_default();
        section
            .lines()
            .filter(|line| line.starts_with("| ") && line.contains("`#"))
            .map(|line| {
                let mut cells = line
                    .trim_matches('|')
                    .split('|')
                    .map(|cell| cell.trim().trim_matches('`').to_owned());
                (cells.next().unwrap_or_default(), cells.collect())
            })
            .collect()
    }

    /// The notices in the app are made from this list (scripts/notices.py), so a theme that
    /// is added is not shipped without saying whose it is.
    #[test]
    fn every_theme_that_was_not_made_for_the_app_says_whose_it_is() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging/licences/themes.json");
        let text = fs::read_to_string(path).unwrap_or_default();
        let list: Vec<serde_json::Value> = serde_json::from_str(&text).unwrap_or_default();
        let mut named: Vec<&str> = Vec::new();
        for entry in &list {
            named.extend(
                entry["themes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|id| id.as_str()),
            );
            let sources = entry["sources"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default();
            assert!(!sources.is_empty(), "{entry}");
            for source in sources {
                let licence = source["licence"].as_str().unwrap_or_default();
                assert!(["MIT", "Apache-2.0"].contains(&licence), "{source}");
                assert!(
                    source["address"]
                        .as_str()
                        .is_some_and(|at| at.starts_with("https://"))
                );
            }
        }
        named.sort_unstable();
        let mut shipped: Vec<&str> = BUNDLED
            .iter()
            .map(|(id, _)| *id)
            .filter(|id| ![PRO_LIGHT, PRO_DARK].contains(id))
            .collect();
        shipped.sort_unstable();
        assert_eq!(named, shipped);
    }

    #[test]
    fn the_bundled_themes_are_the_design_document_s_table_value_for_value() {
        let table = design_table("### 5.6 Bundled themes");
        assert_eq!(table.len(), 15, "the table of section 5.6 was not found");
        let themes = Themes::bundled();
        let bundled: Vec<&ThemeInfo> = themes
            .list()
            .filter(|theme| theme.origin == Origin::Bundled)
            .collect();
        assert_eq!(bundled.len(), table.len());
        for (theme, (name, colours)) in bundled.iter().zip(&table) {
            assert_eq!(&theme.name, name);
            let tokens = themes.tokens(&theme.id, None);
            let got = tokens.map(|theme| {
                [
                    theme.bg,
                    theme.panel,
                    theme.fg,
                    theme.muted,
                    theme.accent,
                    theme.keyword,
                    theme.function,
                    theme.type_,
                    theme.string,
                ]
                .map(|colour| colour.to_string())
                .to_vec()
            });
            assert_eq!(got.as_ref(), Some(colours), "{name}");
        }
    }

    #[test]
    fn the_colours_of_the_map_are_the_design_document_s_table_value_for_value() {
        let table = design_table("### 5.7 The colours of the map");
        assert_eq!(table.len(), 5, "the table of section 5.7 was not found");
        let themes = Themes::bundled();
        for theme in themes.list() {
            let Some(tokens) = themes.tokens(&theme.id, None) else {
                panic!("{} has no colours", theme.name);
            };
            let inks = tokens.map_inks(Contrast::Standard);
            let (dots, wash) = match tokens.appearance {
                Appearance::Light => (0, 3),
                Appearance::Dark => (1, 4),
            };
            let hex = |colours: [Rgb; COLOURS]| colours.map(|colour| colour.to_string());
            assert_eq!(table[dots].1[..6], hex(tokens.map_dots())[..6]);
            assert_eq!(table[dots].1[6], "muted");
            assert_eq!(tokens.map_dots()[6], tokens.muted);
            assert_eq!(table[2].1, hex(inks.line));
            assert_eq!(table[wash].1, hex(inks.wash));
        }
    }

    #[test]
    fn legacy_launch_ids_resolve_to_the_matching_pro_palette() {
        let themes = Themes::bundled();
        for (old, new) in [("paper-light", PRO_LIGHT), ("paper-dark", PRO_DARK)] {
            assert_eq!(themes.find(old), themes.find(new));
            assert_eq!(themes.tokens(old, None), themes.tokens(new, None));
            assert!(!themes.list().any(|theme| theme.id == old));
        }
    }

    #[test]
    fn there_is_a_fallback_for_each_appearance() {
        let themes = Themes::bundled();
        assert_eq!(themes.fallback(Appearance::Light).id, PRO_LIGHT);
        assert_eq!(themes.fallback(Appearance::Dark).id, PRO_DARK);
    }

    fn temporary() -> Option<tempfile::TempDir> {
        tempfile::tempdir().ok()
    }

    const HARBOUR: &str = r##"{"name": "Harbour", "colours": {
        "bg": "#101820", "panel": "#0b1118", "fg": "#e8eef2", "muted": "#6b7a86",
        "accent": "#5fb3c8", "keyword": "#c594c5", "function": "#6699cc",
        "type": "#fac863", "string": "#99c794"}}"##;

    #[test]
    fn a_folder_that_is_not_there_adds_nothing_and_is_not_a_problem() {
        let Some(dir) = temporary() else { return };
        let themes = Themes::with_folder(&themes_folder(dir.path()));
        assert_eq!(themes, Themes::bundled());
        // Looking made nothing.
        assert!(!themes_folder(dir.path()).exists());
    }

    #[test]
    fn a_file_in_the_themes_folder_is_a_theme_named_for_the_file() {
        let Some(dir) = temporary() else { return };
        let folder = themes_folder(dir.path());
        assert!(fs::create_dir_all(&folder).is_ok());
        assert!(fs::write(folder.join("harbour.json"), HARBOUR).is_ok());
        assert!(
            fs::write(
                folder.join("Zed Light.JSON"),
                HARBOUR.replace("#101820", "#f7f7f2")
            )
            .is_ok()
        );

        let themes = Themes::with_folder(&folder);
        assert!(themes.problems().is_empty(), "{:?}", themes.problems());
        let added: Vec<&ThemeInfo> = themes
            .list()
            .filter(|theme| theme.origin == Origin::Added)
            .collect();
        // After the bundled themes, in the order of the file names.
        assert_eq!(themes.list().count(), 17);
        assert_eq!(added.len(), 2);
        assert_eq!(added[0].id, "Zed Light");
        assert_eq!(added[0].appearance, Appearance::Light);
        assert_eq!(added[1].id, "harbour");
        assert_eq!(added[1].name, "Harbour");
        assert_eq!(added[1].appearance, Appearance::Dark);
        let tokens = themes.tokens("harbour", None);
        assert_eq!(
            tokens.map(|theme| theme.accent.to_string()).as_deref(),
            Some("#5fb3c8")
        );
        // The fallbacks are still the app's own.
        assert_eq!(themes.fallback(Appearance::Dark).id, PRO_DARK);
    }

    #[test]
    fn what_is_not_a_theme_file_is_passed_over_and_what_is_a_bad_one_is_reported() {
        let Some(dir) = temporary() else { return };
        let folder = themes_folder(dir.path());
        assert!(fs::create_dir_all(folder.join("nested.json")).is_ok());
        assert!(fs::write(folder.join("notes.txt"), "not a theme").is_ok());
        assert!(fs::write(folder.join(".hidden.json"), HARBOUR).is_ok());
        assert!(fs::write(folder.join("nested.json").join("inner.json"), HARBOUR).is_ok());
        // Three that are theme files and cannot be used.
        assert!(fs::write(folder.join("broken.json"), "{ not json").is_ok());
        assert!(fs::write(folder.join("Dracula.json"), HARBOUR).is_ok());
        assert!(fs::write(folder.join("huge.json"), " ".repeat(70 * 1024)).is_ok());
        // And one that can.
        assert!(fs::write(folder.join("harbour.json"), HARBOUR).is_ok());

        let themes = Themes::with_folder(&folder);
        let added: Vec<&str> = themes
            .list()
            .filter(|theme| theme.origin == Origin::Added)
            .map(|theme| theme.id.as_str())
            .collect();
        assert_eq!(added, ["harbour"]);
        let problems: Vec<(&str, &str)> = themes
            .problems()
            .iter()
            .map(|problem| (problem.file.as_str(), problem.reason.as_str()))
            .collect();
        assert_eq!(problems.len(), 3, "{problems:?}");
        assert_eq!(problems[0].0, "Dracula.json");
        assert!(
            problems[0]
                .1
                .contains("already has a theme called “Dracula”")
        );
        assert_eq!(problems[1].0, "broken.json");
        assert!(problems[1].1.starts_with("The file is not JSON"));
        assert_eq!(
            problems[2],
            ("huge.json", "The file is too large to be a theme")
        );
        // The bundled theme of that name is untouched.
        let dracula = themes.tokens("dracula", None);
        assert_eq!(
            dracula.map(|theme| theme.bg.to_string()).as_deref(),
            Some("#282a36")
        );
        // Reading the folder changed nothing in it.
        assert_eq!(
            fs::read_dir(&folder).map(|entries| entries.count()).ok(),
            Some(7)
        );
    }

    #[test]
    fn the_themes_folder_is_made_with_a_note_that_is_not_a_theme() {
        let Some(dir) = temporary() else { return };
        let folder = ensure_themes_folder(dir.path());
        assert_eq!(folder.as_ref().ok(), Some(&themes_folder(dir.path())));
        let names: Vec<String> = fs::read_dir(themes_folder(dir.path()))
            .map(|entries| {
                entries
                    .filter_map(|entry| entry.ok())
                    .map(|entry| entry.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        assert_eq!(names, ["How to add a theme.txt"]);
        // The note adds no theme and is not reported as a bad one.
        assert_eq!(
            Themes::with_folder(&themes_folder(dir.path())),
            Themes::bundled()
        );
        // The example in it is a theme the app can read.
        let example = README
            .find('{')
            .zip(README.rfind('}'))
            .map(|(start, end)| &README[start..=end])
            .unwrap_or_default();
        let read = theme_file::parse("harbour", example);
        assert_eq!(read.map(|theme| theme.name), Ok("Harbour".to_owned()));
        // A note the user has changed is not written over.
        let readme = themes_folder(dir.path()).join("How to add a theme.txt");
        assert!(fs::write(&readme, "mine").is_ok());
        assert!(ensure_themes_folder(dir.path()).is_ok());
        assert_eq!(fs::read_to_string(&readme).ok().as_deref(), Some("mine"));
    }

    #[test]
    fn increase_contrast_strengthens_hairlines_and_tints_and_darkens_secondary_text() {
        for theme in [
            ThemeTokens::pro_light(Accent::default()),
            ThemeTokens::pro_dark(Accent::default()),
        ] {
            let usual = theme.derived();
            let more = theme.derived_at(Contrast::Increased);
            assert_eq!(theme.derived_at(Contrast::Standard), usual);
            // Hairlines rise from 10% to 30%.
            assert_eq!(usual.hairline, theme.fg.alpha(0.10));
            assert_eq!(more.hairline, theme.fg.alpha(0.30));
            // Tints double.
            assert_eq!(more.selection, theme.fg.alpha(0.16));
            assert_eq!(more.hover, theme.fg.alpha(0.08));
            assert_eq!(more.field, theme.fg.alpha(0.14));
            assert_eq!(more.pressed, theme.fg.alpha(0.28));
            assert_eq!(more.accent_wash, theme.accent.alpha(0.24));
            // Secondary text is the text colour.
            assert_ne!(usual.secondary, theme.fg);
            assert_eq!(more.secondary, theme.fg);
            // The selected note follows: its tint doubles and its edge is a hairline.
            match theme.appearance {
                Appearance::Light => {
                    assert_eq!(more.selected_note, theme.accent.alpha(0.24));
                    assert_eq!(more.selected_note_edge, Some(more.hairline));
                }
                Appearance::Dark => {
                    assert_eq!(more.selected_note, theme.accent.alpha(0.32));
                    assert_eq!(more.selected_note_edge, None);
                }
            }
            // Nothing else moves.
            assert_eq!(more.glass, usual.glass);
            assert_eq!(more.sidebar_glass, usual.sidebar_glass);
            assert_eq!(more.code_background, usual.code_background);
            assert_eq!(more.text_selection, usual.text_selection);
            assert_eq!(more.link_underline, usual.link_underline);
            assert_eq!(more.focus_ring, usual.focus_ring);
            assert_eq!(more.capture_panel, usual.capture_panel);
            assert_eq!(more.scrim, usual.scrim);
            assert_eq!(more.panel_shadow, usual.panel_shadow);
        }
    }

    #[test]
    fn increase_contrast_doubles_a_callout_s_fill_and_edge_and_keeps_its_mark() {
        for status in Status::ALL {
            for appearance in [Appearance::Light, Appearance::Dark] {
                let usual = status.tint(appearance);
                let more = status.tint_at(appearance, Contrast::Increased);
                assert_eq!(status.tint_at(appearance, Contrast::Standard), usual);
                assert_eq!(more.mark, usual.mark);
                assert_eq!(more.wash, usual.mark.alpha(0.18));
                assert_eq!(more.edge, usual.mark.alpha(0.56));
            }
        }
        assert!(Contrast::from_system(true).increased());
        assert!(!Contrast::from_system(false).increased());
        assert_eq!(Contrast::default(), Contrast::Standard);
    }
}

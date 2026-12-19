//! The app's settings file.
//!
//! It lives in `~/Library/Application Support/Russ.MD/settings.json`, never in the notes
//! folder, so nothing of ours is synced or can conflict (the plan, section 3.4).

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::shortcut::Shortcut;
use crate::theme::{self, Accent, Appearance, ThemeInfo};
use crate::{Error, Result};

const FILE_NAME: &str = "settings.json";

/// The glass opacity a new settings file starts with, in percent.
pub const GLASS_DEFAULT: u8 = 70;
/// The least opaque the glass may be. Below this the sidebar's text is lost over a
/// backdrop of the opposite brightness.
pub const GLASS_MIN: u8 = 50;
/// A solid window.
pub const GLASS_MAX: u8 = 100;
/// The step of the slider in Settings. The file may hold any whole number in the range.
pub const GLASS_STEP: u8 = 5;

/// The system-wide shortcut that opens the capture panel, until the user chooses another
/// (the plan, section 3.3).
pub const CAPTURE_HOTKEY_DEFAULT: &str = "ctrl+alt+space";
/// The system-wide shortcut that brings the app forward on today's note.
pub const TODAY_HOTKEY_DEFAULT: &str = "ctrl+alt+t";

/// One of the app's two system-wide shortcuts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hotkey {
    /// Opens the capture panel over whatever app is in front.
    Capture,
    /// Brings the main window forward on today's note.
    Today,
}

impl Hotkey {
    pub const ALL: [Hotkey; 2] = [Hotkey::Capture, Hotkey::Today];

    /// The shortcut a new settings file starts with.
    pub fn default_shortcut(self) -> &'static str {
        match self {
            Hotkey::Capture => CAPTURE_HOTKEY_DEFAULT,
            Hotkey::Today => TODAY_HOTKEY_DEFAULT,
        }
    }

    /// What the shortcut does, as the Shortcuts pane names it.
    pub fn label(self) -> &'static str {
        match self {
            Hotkey::Capture => "Quick capture",
            Hotkey::Today => "Show today’s note",
        }
    }
}

/// Everything the app remembers between launches.
///
/// The file is plain JSON with one flat object, so that the MCP server can read the notes
/// folder from it without any of the app's code (the plan, section 5.7). Keys this version
/// does not know are ignored, and missing keys take their defaults.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The folder the notes live in. `None` until the first-run choice has been made.
    pub notes_folder: Option<PathBuf>,
    /// Whether the theme follows macOS between light and dark.
    pub follow_system: bool,
    /// The theme when not following macOS: a theme id such as `paper-light`.
    pub theme: String,
    /// The theme while macOS is light, when following it.
    pub light_theme: String,
    /// The theme while macOS is dark, when following it.
    pub dark_theme: String,
    pub accent: Accent,
    /// How opaque the window's glass is, in percent: 50 to 100, where 100 is a solid
    /// window. Read it with [`Settings::glass`], which keeps it in range.
    pub glass_opacity: u8,
    /// Whether spelling is checked in the editor (the plan, section 3.11).
    pub spell_check: bool,
    /// The system-wide shortcut for the capture panel, written as `ctrl+alt+space`. Empty
    /// for none. Read it with [`Settings::hotkey`].
    pub capture_hotkey: String,
    /// The system-wide shortcut that shows today's note, in the same form.
    pub today_hotkey: String,
    /// Whether the app's icon is in the menu bar (the plan, decision 27).
    pub menu_bar_icon: bool,
    /// Whether a note saved from the menu bar's quick entry box is then opened in the
    /// main window.
    pub open_after_quick_entry: bool,
    /// Whether a note is exported in the theme the app is showing. Off, an export is in
    /// Paper Light whatever the theme (the design document, section 11).
    pub export_in_current_theme: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            notes_folder: None,
            follow_system: true,
            theme: theme::PAPER_LIGHT.to_owned(),
            light_theme: theme::PAPER_LIGHT.to_owned(),
            dark_theme: theme::PAPER_DARK.to_owned(),
            accent: Accent::default(),
            glass_opacity: GLASS_DEFAULT,
            spell_check: true,
            capture_hotkey: CAPTURE_HOTKEY_DEFAULT.to_owned(),
            today_hotkey: TODAY_HOTKEY_DEFAULT.to_owned(),
            menu_bar_icon: true,
            open_after_quick_entry: false,
            export_in_current_theme: false,
        }
    }
}

/// Which of the three theme settings a choice is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeSlot {
    /// The one theme used when not following macOS.
    Fixed,
    /// The theme while macOS is light.
    Light,
    /// The theme while macOS is dark.
    Dark,
}

/// The folder the app keeps its own state in, under the given home folder.
pub fn data_dir(home: &Path) -> PathBuf {
    home.join("Library")
        .join("Application Support")
        .join(crate::APP_NAME)
}

/// The folder a development build keeps its state in, so that it never reads or writes
/// the settings of an installed copy, and so never opens that copy's notes folder.
pub fn dev_data_dir(home: &Path) -> PathBuf {
    home.join("Library")
        .join("Application Support")
        .join(format!("{} Dev", crate::APP_NAME))
}

/// The folder for anything the app can rebuild, under the given home folder.
pub fn cache_dir(home: &Path) -> PathBuf {
    home.join("Library").join("Caches").join(crate::APP_NAME)
}

/// The cache folder of a development build.
pub fn dev_cache_dir(home: &Path) -> PathBuf {
    home.join("Library")
        .join("Caches")
        .join(format!("{} Dev", crate::APP_NAME))
}

impl Settings {
    /// The theme to show, given how macOS is set. A setting that names a theme the app
    /// does not have (a newer version's, or a mistyped one) gives the first theme of the
    /// right appearance, and the file is left as it is.
    pub fn theme_in_use(&self, system: Appearance) -> &'static ThemeInfo {
        let (id, appearance) = match (self.follow_system, system) {
            (false, _) => (&self.theme, system),
            (true, Appearance::Light) => (&self.light_theme, Appearance::Light),
            (true, Appearance::Dark) => (&self.dark_theme, Appearance::Dark),
        };
        theme::find(id).unwrap_or_else(|| theme::fallback(appearance))
    }

    /// The theme a note is exported in: Paper Light, unless the user has asked for
    /// exports to follow the theme in use, which is then `in_use`.
    pub fn export_theme(&self, in_use: &'static ThemeInfo) -> &'static ThemeInfo {
        if self.export_in_current_theme {
            in_use
        } else {
            theme::find(theme::PAPER_LIGHT).unwrap_or(in_use)
        }
    }

    /// How opaque the window's glass is, from 0.5 to 1. A value outside the range, which
    /// only a hand-edited file can hold, is brought into it.
    pub fn glass(&self) -> f32 {
        f32::from(self.glass_opacity.clamp(GLASS_MIN, GLASS_MAX)) / 100.
    }

    /// Sets the glass opacity in percent, kept within the range.
    pub fn set_glass(&mut self, percent: u8) {
        self.glass_opacity = percent.clamp(GLASS_MIN, GLASS_MAX);
    }

    /// Records a choice made in the theme picker.
    pub fn set_theme(&mut self, slot: ThemeSlot, id: &str) {
        let id = id.to_owned();
        match slot {
            ThemeSlot::Fixed => self.theme = id,
            ThemeSlot::Light => self.light_theme = id,
            ThemeSlot::Dark => self.dark_theme = id,
        }
    }

    fn hotkey_text(&self, hotkey: Hotkey) -> &str {
        match hotkey {
            Hotkey::Capture => &self.capture_hotkey,
            Hotkey::Today => &self.today_hotkey,
        }
    }

    /// The shortcut set for `hotkey`, or `None` if the user has turned it off. A setting
    /// that cannot be read as a shortcut, which only a hand-edited file can hold, gives
    /// the default, and the file is left as it is.
    pub fn hotkey(&self, hotkey: Hotkey) -> Option<Shortcut> {
        let written = self.hotkey_text(hotkey).trim();
        if written.is_empty() {
            return None;
        }
        Shortcut::parse(written).or_else(|| Shortcut::parse(hotkey.default_shortcut()))
    }

    /// Sets the shortcut for `hotkey`; `None` turns it off.
    pub fn set_hotkey(&mut self, hotkey: Hotkey, shortcut: Option<&Shortcut>) {
        let written = shortcut.map(Shortcut::to_string).unwrap_or_default();
        match hotkey {
            Hotkey::Capture => self.capture_hotkey = written,
            Hotkey::Today => self.today_hotkey = written,
        }
    }

    /// Whether `hotkey` is set to the shortcut it started with.
    pub fn hotkey_is_default(&self, hotkey: Hotkey) -> bool {
        self.hotkey(hotkey) == Shortcut::parse(hotkey.default_shortcut())
    }

    /// The other hotkey, if it is set to `shortcut` already: one shortcut cannot do both.
    pub fn hotkey_taken_by(&self, hotkey: Hotkey, shortcut: &Shortcut) -> Option<Hotkey> {
        Hotkey::ALL
            .into_iter()
            .find(|other| *other != hotkey && self.hotkey(*other).as_ref() == Some(shortcut))
    }

    /// Reads the settings from `dir`. A missing file is not an error: it means a first
    /// launch, and gives the defaults.
    pub fn load(dir: &Path) -> Result<Self> {
        let path = dir.join(FILE_NAME);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Settings::default()),
            Err(error) => return Err(Error::io("read", &path, error)),
        };
        serde_json::from_str(&text).map_err(|error| Error::Format {
            what: "the settings file",
            path,
            detail: error.to_string(),
        })
    }

    /// Writes the settings into `dir`, creating the folder if it is not there.
    pub fn save(&self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir).map_err(|error| Error::io("create", dir, error))?;
        let path = dir.join(FILE_NAME);
        let mut text = serde_json::to_string_pretty(self).map_err(|error| Error::Format {
            what: "the settings",
            path: path.clone(),
            detail: error.to_string(),
        })?;
        text.push('\n');
        crate::fs::write_atomic(&path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary() -> Result<tempfile::TempDir> {
        tempfile::tempdir().map_err(|e| Error::io("create", Path::new("a temporary folder"), e))
    }

    #[test]
    fn a_missing_file_gives_the_defaults() -> Result<()> {
        let dir = temporary()?;
        let settings = Settings::load(dir.path())?;
        assert_eq!(settings, Settings::default());
        assert_eq!(settings.notes_folder, None);
        assert!(settings.follow_system);
        assert_eq!(settings.light_theme, "paper-light");
        assert_eq!(settings.dark_theme, "paper-dark");
        assert_eq!(settings.accent, Accent::InkBlue);
        assert_eq!(settings.glass_opacity, 70);
        Ok(())
    }

    #[test]
    fn settings_survive_a_save_and_a_load() -> Result<()> {
        let dir = temporary()?;
        let state = dir.path().join("Application Support").join("Russ.MD");
        let settings = Settings {
            notes_folder: Some(PathBuf::from("/Users/someone/Notes")),
            follow_system: false,
            theme: "paper-dark".into(),
            accent: Accent::Forest,
            glass_opacity: 85,
            spell_check: false,
            menu_bar_icon: false,
            open_after_quick_entry: true,
            ..Settings::default()
        };
        settings.save(&state)?;
        assert_eq!(Settings::load(&state)?, settings);
        Ok(())
    }

    #[test]
    fn unknown_and_missing_keys_are_tolerated() -> Result<()> {
        let dir = temporary()?;
        fs::write(
            dir.path().join(FILE_NAME),
            r#"{"theme": "paper-dark", "something_newer": true}"#,
        )
        .map_err(|e| Error::io("write", dir.path(), e))?;
        let settings = Settings::load(dir.path())?;
        assert_eq!(settings.theme, "paper-dark");
        assert!(settings.follow_system);
        assert_eq!(settings.accent, Accent::InkBlue);
        assert!(settings.spell_check);
        // The menu bar icon is there, and a saved note is not opened, until asked.
        assert!(settings.menu_bar_icon);
        assert!(!settings.open_after_quick_entry);
        Ok(())
    }

    #[test]
    fn a_damaged_file_is_reported_with_its_path() -> Result<()> {
        let dir = temporary()?;
        fs::write(dir.path().join(FILE_NAME), "{not json")
            .map_err(|e| Error::io("write", dir.path(), e))?;
        let message = Settings::load(dir.path()).err().map(|e| e.to_string());
        assert!(
            message.is_some_and(|m| m.contains("settings.json") && m.contains("settings file"))
        );
        Ok(())
    }

    #[test]
    fn the_data_folder_is_in_application_support() {
        assert_eq!(
            data_dir(Path::new("/Users/someone")),
            PathBuf::from("/Users/someone/Library/Application Support/Russ.MD")
        );
    }

    #[test]
    fn the_default_glass_is_the_one_the_themes_are_derived_with() {
        let settings = Settings::default();
        assert_eq!(settings.glass(), theme::DEFAULT_GLASS_OPACITY);
        assert_eq!(GLASS_DEFAULT % GLASS_STEP, 0);
    }

    #[test]
    fn the_glass_stays_within_its_range() -> Result<()> {
        let mut settings = Settings::default();
        settings.set_glass(20);
        assert_eq!(settings.glass_opacity, 50);
        settings.set_glass(255);
        assert_eq!(settings.glass_opacity, 100);
        assert_eq!(settings.glass(), 1.);
        settings.set_glass(85);
        assert_eq!(settings.glass(), 0.85);

        // A hand-edited file is read as it is and brought into range when used.
        let dir = temporary()?;
        fs::write(dir.path().join(FILE_NAME), r#"{"glass_opacity": 10}"#)
            .map_err(|e| Error::io("write", dir.path(), e))?;
        let edited = Settings::load(dir.path())?;
        assert_eq!(edited.glass_opacity, 10);
        assert_eq!(edited.glass(), 0.5);

        // A file from before the setting existed takes the default.
        fs::write(dir.path().join(FILE_NAME), r#"{"accent": "plum"}"#)
            .map_err(|e| Error::io("write", dir.path(), e))?;
        assert_eq!(Settings::load(dir.path())?.glass_opacity, GLASS_DEFAULT);
        Ok(())
    }

    #[test]
    fn the_hotkeys_start_as_the_plan_has_them() {
        let settings = Settings::default();
        let shown = |hotkey| settings.hotkey(hotkey).map(|shortcut| shortcut.glyphs());
        assert_eq!(shown(Hotkey::Capture).as_deref(), Some("⌃⌥Space"));
        assert_eq!(shown(Hotkey::Today).as_deref(), Some("⌃⌥T"));
        assert!(settings.hotkey_is_default(Hotkey::Capture));
        assert!(settings.hotkey_is_default(Hotkey::Today));
    }

    #[test]
    fn a_hotkey_can_be_changed_turned_off_and_is_kept() -> Result<()> {
        let dir = temporary()?;
        let mut settings = Settings::default();
        let chosen = Shortcut::parse("ctrl+shift+n");
        settings.set_hotkey(Hotkey::Capture, chosen.as_ref());
        settings.set_hotkey(Hotkey::Today, None);
        assert_eq!(settings.capture_hotkey, "ctrl+shift+n");
        assert_eq!(settings.today_hotkey, "");
        assert!(!settings.hotkey_is_default(Hotkey::Capture));
        settings.save(dir.path())?;

        let loaded = Settings::load(dir.path())?;
        assert_eq!(loaded.hotkey(Hotkey::Capture), chosen);
        assert_eq!(loaded.hotkey(Hotkey::Today), None);
        Ok(())
    }

    #[test]
    fn a_hotkey_that_cannot_be_read_gives_the_default() -> Result<()> {
        let dir = temporary()?;
        fs::write(
            dir.path().join(FILE_NAME),
            r#"{"capture_hotkey": "cmd+q", "theme": "paper-dark"}"#,
        )
        .map_err(|e| Error::io("write", dir.path(), e))?;
        let settings = Settings::load(dir.path())?;
        assert_eq!(settings.capture_hotkey, "cmd+q");
        assert_eq!(
            settings.hotkey(Hotkey::Capture),
            Shortcut::parse(CAPTURE_HOTKEY_DEFAULT)
        );
        // A file from before the setting existed takes the default.
        assert_eq!(settings.today_hotkey, TODAY_HOTKEY_DEFAULT);
        Ok(())
    }

    #[test]
    fn one_shortcut_cannot_do_both_things() {
        let settings = Settings::default();
        let capture = settings.hotkey(Hotkey::Capture);
        let today = settings.hotkey(Hotkey::Today);
        let taken = |hotkey, shortcut: &Option<Shortcut>| {
            shortcut
                .as_ref()
                .and_then(|shortcut| settings.hotkey_taken_by(hotkey, shortcut))
        };
        assert_eq!(taken(Hotkey::Today, &capture), Some(Hotkey::Capture));
        assert_eq!(taken(Hotkey::Capture, &today), Some(Hotkey::Today));
        // Choosing the shortcut a hotkey already has is not a clash.
        assert_eq!(taken(Hotkey::Capture, &capture), None);
    }

    #[test]
    fn a_development_build_has_a_data_folder_of_its_own() {
        let home = Path::new("/Users/someone");
        assert_ne!(dev_data_dir(home), data_dir(home));
        assert_ne!(dev_cache_dir(home), cache_dir(home));
        assert!(dev_data_dir(home).starts_with("/Users/someone/Library/Application Support"));
        assert_eq!(
            cache_dir(home),
            PathBuf::from("/Users/someone/Library/Caches/Russ.MD")
        );
    }

    #[test]
    fn the_theme_follows_macos_or_stays_fixed() {
        let mut settings = Settings::default();
        assert_eq!(settings.theme_in_use(Appearance::Light).id, "paper-light");
        assert_eq!(settings.theme_in_use(Appearance::Dark).id, "paper-dark");

        settings.follow_system = false;
        settings.set_theme(ThemeSlot::Fixed, "paper-dark");
        assert_eq!(settings.theme_in_use(Appearance::Light).id, "paper-dark");
        assert_eq!(settings.theme_in_use(Appearance::Dark).id, "paper-dark");

        settings.follow_system = true;
        settings.set_theme(ThemeSlot::Light, "paper-dark");
        assert_eq!(settings.theme_in_use(Appearance::Light).id, "paper-dark");
    }

    #[test]
    fn an_export_is_in_paper_light_unless_asked_to_follow_the_theme() {
        let dark =
            theme::find(theme::PAPER_DARK).unwrap_or_else(|| theme::fallback(Appearance::Dark));
        let mut settings = Settings::default();
        assert!(!settings.export_in_current_theme);
        assert_eq!(settings.export_theme(dark).id, "paper-light");
        settings.export_in_current_theme = true;
        assert_eq!(settings.export_theme(dark).id, "paper-dark");
    }

    #[test]
    fn a_theme_the_app_does_not_have_falls_back_without_changing_the_setting() {
        let mut settings = Settings {
            follow_system: true,
            dark_theme: "tokyo-night".into(),
            ..Settings::default()
        };
        assert_eq!(settings.theme_in_use(Appearance::Dark).id, "paper-dark");
        assert_eq!(settings.dark_theme, "tokyo-night");

        // An older file said "system" where a theme id now goes.
        settings.follow_system = false;
        settings.theme = "system".into();
        assert_eq!(settings.theme_in_use(Appearance::Dark).id, "paper-dark");
        assert_eq!(settings.theme_in_use(Appearance::Light).id, "paper-light");
    }
}

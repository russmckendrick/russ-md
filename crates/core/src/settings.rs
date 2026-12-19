//! The app's settings file.
//!
//! It lives in `~/Library/Application Support/Russ.MD/settings.json`, never in the notes
//! folder, so nothing of ours is synced or can conflict (the plan, section 3.4).

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::theme::{self, Accent, Appearance, ThemeInfo};
use crate::{Error, Result};

const FILE_NAME: &str = "settings.json";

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

    /// Records a choice made in the theme picker.
    pub fn set_theme(&mut self, slot: ThemeSlot, id: &str) {
        let id = id.to_owned();
        match slot {
            ThemeSlot::Fixed => self.theme = id,
            ThemeSlot::Light => self.light_theme = id,
            ThemeSlot::Dark => self.dark_theme = id,
        }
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

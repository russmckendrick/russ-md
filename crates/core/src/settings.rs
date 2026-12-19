//! The app's settings file.
//!
//! It lives in `~/Library/Application Support/Russ.MD/settings.json`, never in the notes
//! folder, so nothing of ours is synced or can conflict (the plan, section 3.4).

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::theme::Accent;
use crate::{Error, Result};

const FILE_NAME: &str = "settings.json";

/// Which theme the window uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeChoice {
    /// Paper Light or Paper Dark, following macOS.
    #[default]
    System,
    PaperLight,
    PaperDark,
}

impl ThemeChoice {
    /// Parses the name used in the settings file and on the command line.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "system" => Some(ThemeChoice::System),
            "paper-light" => Some(ThemeChoice::PaperLight),
            "paper-dark" => Some(ThemeChoice::PaperDark),
            _ => None,
        }
    }
}

/// Everything the app remembers between launches.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The folder the notes live in. `None` until the first-run choice has been made.
    pub notes_folder: Option<PathBuf>,
    pub theme: ThemeChoice,
    pub accent: Accent,
}

/// The folder the app keeps its own state in, under the given home folder.
pub fn data_dir(home: &Path) -> PathBuf {
    home.join("Library")
        .join("Application Support")
        .join(crate::APP_NAME)
}

impl Settings {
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
        assert_eq!(settings.theme, ThemeChoice::System);
        assert_eq!(settings.accent, Accent::InkBlue);
        Ok(())
    }

    #[test]
    fn settings_survive_a_save_and_a_load() -> Result<()> {
        let dir = temporary()?;
        let state = dir.path().join("Application Support").join("Russ.MD");
        let settings = Settings {
            notes_folder: Some(PathBuf::from("/Users/someone/Notes")),
            theme: ThemeChoice::PaperDark,
            accent: Accent::Forest,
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
            r#"{"theme": "paper-light", "something_newer": true}"#,
        )
        .map_err(|e| Error::io("write", dir.path(), e))?;
        let settings = Settings::load(dir.path())?;
        assert_eq!(settings.theme, ThemeChoice::PaperLight);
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
    fn theme_names_parse() {
        assert_eq!(
            ThemeChoice::parse("paper-dark"),
            Some(ThemeChoice::PaperDark)
        );
        assert_eq!(ThemeChoice::parse("system"), Some(ThemeChoice::System));
        assert_eq!(ThemeChoice::parse("dracula"), None);
    }
}

//! What the running app knows about itself: where it keeps its state, the settings, and
//! anything given on the command line for this run only.

use std::path::{Path, PathBuf};

use gpui_kit::{App, Global, WindowAppearance};
use russmd_core::settings::{Settings, ThemeChoice};
use russmd_core::theme::ThemeTokens;

use crate::theme;

pub struct Session {
    /// The user's home folder.
    pub home: PathBuf,
    /// Where the settings file lives.
    pub data_dir: PathBuf,
    pub settings: Settings,
    /// A notes folder for this run only (`--notes`). It is never saved.
    pub notes_override: Option<PathBuf>,
    /// A theme for this run only (`--theme`). It is never saved.
    pub theme_override: Option<ThemeChoice>,
    /// The opacity of the glass for this run only (`--glass`), for tuning it by eye.
    pub glass_override: Option<f32>,
}

impl Global for Session {}

impl Session {
    pub fn global(cx: &App) -> &Session {
        cx.global::<Session>()
    }

    /// The notes folder in use, if one has been chosen.
    pub fn notes_folder(&self) -> Option<&Path> {
        self.notes_override
            .as_deref()
            .or(self.settings.notes_folder.as_deref())
    }

    /// The theme in use, given how macOS is set.
    pub fn theme(&self, system: WindowAppearance) -> ThemeTokens {
        theme::resolve(
            self.theme_override.unwrap_or(self.settings.theme),
            self.settings.accent,
            system,
        )
    }
}

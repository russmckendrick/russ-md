//! What the running app knows about itself: where it keeps its state, the settings, and
//! anything given on the command line for this run only.
//!
//! Every change to the settings goes through [`Session::change`], which saves the file
//! off the main thread and re-applies the theme, so that a change made in the Settings
//! window shows in every window at once.

use std::path::{Path, PathBuf};

use gpui_kit::{App, AppContext, Global, SharedString, Task, WindowAppearance};
use russmd_core::clients::Places;
use russmd_core::dates::Clock;
use russmd_core::locations;
use russmd_core::settings::{Hotkey, Settings};
use russmd_core::shared::{self, Held};
use russmd_core::theme::{self as themes, Appearance, Contrast, ThemeInfo, ThemeTokens, Themes};

use crate::theme;

/// A theme for this run only (`--theme`).
#[derive(Clone, Debug, PartialEq)]
pub enum ThemeOverride {
    /// Follow macOS, whatever the settings say.
    System,
    /// The theme with this id. Whether the app has such a theme is known once the
    /// themes folder has been read ([`ThemeOverride::known`]).
    Theme(String),
}

impl ThemeOverride {
    /// Reads the value of `--theme`: `system` or a theme id.
    pub fn parse(name: &str) -> Self {
        match name {
            "system" => ThemeOverride::System,
            id => ThemeOverride::Theme(id.to_owned()),
        }
    }

    /// Whether this names a theme the app has.
    pub fn known(&self, themes: &Themes) -> bool {
        match self {
            ThemeOverride::System => true,
            ThemeOverride::Theme(id) => themes.find(id).is_some(),
        }
    }
}

pub struct Session {
    /// The user's home folder.
    pub home: PathBuf,
    /// Where the settings file lives.
    pub data_dir: PathBuf,
    /// Where anything the app can rebuild will live.
    pub cache_dir: PathBuf,
    pub settings: Settings,
    /// Every theme the app has: its own, the bundled set, and the files in the themes
    /// folder as they were when it was last read.
    pub themes: Themes,
    /// A notes folder for this run only (`--notes`). It is never saved.
    pub notes_override: Option<PathBuf>,
    /// A theme for this run only (`--theme`). It is never saved.
    pub theme_override: Option<ThemeOverride>,
    /// The opacity of the glass for this run only (`--glass`). It is never saved.
    pub glass_override: Option<f32>,
    /// Set by `--increase-contrast`: this run is drawn as macOS Increase Contrast has
    /// it, whatever macOS says. There is no setting for it; the setting is macOS's.
    pub contrast_override: bool,
    /// The clock the date and the time are read from. It is the system's, unless this
    /// run was started at a time of its own (`--now`).
    pub clock: Clock,
    /// Whether this run takes the system-wide shortcuts. A run made to look at the
    /// windows leaves them alone (`--no-hotkeys`).
    pub hotkeys: bool,
    /// Where AI clients keep their configuration (the plan, section 3.10). An installed
    /// copy looks in the user's home folder. A development build, and anything made with
    /// [`Session::new`], looks under a folder of its own, so it cannot change the
    /// configuration of the clients the user really has unless it is told to
    /// (`--clients-home`).
    pub clients: Places,
    /// What a client is to pass the MCP server when it starts it: the folders this run
    /// was itself given (`--data-dir`, `--notes`), and nothing for an ordinary run.
    pub server_args: Vec<String>,
    /// Why the last change could not be carried out or saved, for the views to show.
    pub problem: Option<SharedString>,
}

impl Global for Session {}

/// The settings file, which the terminal version writes too. It is not in the [`Session`],
/// because every view draws again when that is written to.
#[derive(Default)]
struct SettingsFile {
    /// What it is known to hold. Before the first change that is what the session began with.
    held: Option<Held<Settings>>,
    /// The save in progress. The next one waits for it, so the file always ends up
    /// holding the latest settings.
    saving: Option<Task<()>>,
    /// How many saves have been asked for and are not done.
    saves: usize,
}

impl Global for SettingsFile {}

impl Session {
    pub fn new(home: PathBuf, data_dir: PathBuf, cache_dir: PathBuf, settings: Settings) -> Self {
        let clients = Places::under(&data_dir.join("clients"));
        Session {
            home,
            data_dir,
            cache_dir,
            settings,
            themes: Themes::bundled(),
            notes_override: None,
            theme_override: None,
            glass_override: None,
            contrast_override: false,
            clock: Clock::default(),
            hotkeys: true,
            clients,
            server_args: Vec::new(),
            problem: None,
        }
    }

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
    pub fn theme_in_use(&self, system: WindowAppearance) -> &ThemeInfo {
        let system = match system {
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Appearance::Dark,
            WindowAppearance::Light | WindowAppearance::VibrantLight => Appearance::Light,
        };
        match &self.theme_override {
            Some(ThemeOverride::Theme(id)) => self
                .themes
                .find(id)
                .unwrap_or_else(|| self.themes.fallback(system)),
            Some(ThemeOverride::System) => {
                let mut settings = self.settings.clone();
                settings.follow_system = true;
                settings.theme_in_use(&self.themes, system)
            }
            None => self.settings.theme_in_use(&self.themes, system),
        }
    }

    /// Where the user's theme files are.
    pub fn themes_folder(&self) -> PathBuf {
        themes::themes_folder(&self.data_dir)
    }

    /// Reads the themes folder again, off the main thread, and repaints every window if
    /// the list has changed: a file was added, changed or taken away. Settings asks for
    /// this when it opens and each time it comes forward, which is when a theme that has
    /// just been put in the folder is looked for.
    pub fn reload_themes(cx: &mut App) {
        let folder = Session::global(cx).themes_folder();
        let read = cx.background_spawn(async move { Themes::with_folder(&folder) });
        cx.spawn(async move |cx| {
            let themes = read.await;
            cx.update(|cx| {
                if Session::global(cx).themes != themes {
                    cx.global_mut::<Session>().themes = themes;
                    theme::refresh(cx);
                }
            });
        })
        .detach();
    }

    /// Moves to the Trash what a save that was cut short left in the notes folder: the
    /// temporary files of atomic writes that never finished (the plan, section 7).
    /// Called once, at start-up. The folder is read off the main thread, and what was
    /// moved is said on standard error; `core::stray` says what counts and what does not.
    pub fn clear_strays(cx: &mut App) {
        let Some(root) = Session::global(cx).notes_folder().map(Path::to_path_buf) else {
            return;
        };
        cx.background_spawn(async move {
            let cleared = russmd_core::stray::clear(&root);
            for path in &cleared.moved {
                eprintln!(
                    "russmd: moved to the Trash a temporary file left by a save that was cut short: {}",
                    path.display()
                );
            }
            for error in &cleared.failed {
                eprintln!("russmd: {error}");
            }
        })
        .detach();
    }

    /// How opaque the window's glass is, from 0 to 1. Reduce Transparency makes it solid
    /// whatever the setting or the option for this run says.
    pub fn glass(&self, reduce_transparency: bool) -> f32 {
        if reduce_transparency {
            1.
        } else {
            self.glass_override.unwrap_or_else(|| self.settings.glass())
        }
    }

    /// How much contrast to draw with: what macOS asks for, or more for a run started
    /// with `--increase-contrast`.
    pub fn contrast(&self, system_increases: bool) -> Contrast {
        Contrast::from_system(system_increases || self.contrast_override)
    }

    /// The colours of the theme in use.
    pub fn tokens(&self, system: WindowAppearance) -> ThemeTokens {
        let theme = self.theme_in_use(system);
        self.themes
            .tokens(&theme.id, self.settings.accent)
            .unwrap_or_else(|| match theme.appearance {
                Appearance::Light => ThemeTokens::pro_light(self.settings.accent),
                Appearance::Dark => ThemeTokens::pro_dark(self.settings.accent),
            })
            .with_highlight(self.settings.highlight)
    }

    /// The colours an export is made in: Pro Light, unless the setting says to use the
    /// theme in use (the design document, section 11).
    pub fn export_tokens(&self, system: WindowAppearance) -> ThemeTokens {
        let theme = self
            .settings
            .export_theme(&self.themes, self.theme_in_use(system));
        self.themes
            .tokens(&theme.id, self.settings.accent)
            .unwrap_or_else(|| ThemeTokens::pro_light(self.settings.accent))
            .with_highlight(self.settings.highlight)
    }

    /// Changes the session, saves the settings and shows the result at once.
    ///
    /// Only `settings` is written to the file, and of them only what was changed here: the
    /// terminal version may have changed others. The overrides from the command line stay
    /// out of it, so a sample folder given with `--notes` can never become the saved
    /// notes folder.
    pub fn change(cx: &mut App, change: impl FnOnce(&mut Session)) {
        let before = Session::global(cx).settings.clone();
        let file = cx.default_global::<SettingsFile>();
        file.held.get_or_insert_with(|| Held::new(before));
        file.saves += 1;
        let previous = file.saving.take();
        change(cx.global_mut::<Session>());
        let saving = cx.spawn(async move |cx| {
            if let Some(previous) = previous {
                previous.await;
            }
            // As they are by now, beside what the last save left in the file.
            let (dir, known, sent) = cx.update(|cx| {
                let known = cx.default_global::<SettingsFile>().held.clone();
                let session = Session::global(cx);
                let sent = session.settings.clone();
                let known = known.map_or_else(|| sent.clone(), |held| held.known().clone());
                (session.data_dir.clone(), known, sent)
            });
            let (saved, sent) = cx
                .background_spawn(async move { (shared::save(&dir, &known, &sent), sent) })
                .await;
            cx.update(|cx| {
                cx.default_global::<SettingsFile>().saves -= 1;
                match saved {
                    Ok(holds) => {
                        Session::take_in(cx, |held, settings| {
                            held.saved(settings, &sent, holds);
                        });
                        // Only when there is something to clear: writing to the session tells
                        // every view that shows it to draw again.
                        if Session::global(cx).problem.is_some() {
                            cx.global_mut::<Session>().problem = None;
                        }
                    }
                    Err(error) => {
                        eprintln!("russmd: {error}");
                        cx.global_mut::<Session>().problem = Some(error.to_string().into());
                    }
                }
            });
        });
        cx.default_global::<SettingsFile>().saving = Some(saving);
        theme::refresh(cx);
    }

    /// Whether the settings are being saved, which says itself what is in the file then.
    pub fn is_saving(cx: &App) -> bool {
        cx.try_global::<SettingsFile>()
            .is_some_and(|file| file.saves > 0)
    }

    /// The settings file was read again. What another program changed in it is taken in and
    /// shown, as if it had been changed here.
    pub fn found(holds: Settings, cx: &mut App) {
        Session::take_in(cx, |held, settings| {
            held.found(settings, holds);
        });
    }

    /// Lets `take` change the settings by what the file holds. The session is written to only
    /// if that brought anything new.
    fn take_in(cx: &mut App, take: impl FnOnce(&mut Held<Settings>, &mut Settings)) {
        let mut settings = Session::global(cx).settings.clone();
        let file = cx.default_global::<SettingsFile>();
        let held = file.held.get_or_insert_with(|| Held::new(settings.clone()));
        take(held, &mut settings);
        let before = &Session::global(cx).settings;
        if settings != *before {
            let hotkeys = Hotkey::ALL
                .iter()
                .any(|hotkey| settings.hotkey(*hotkey) != before.hotkey(*hotkey));
            let files = settings.search_files != before.search_files;
            let menus = settings.highlight != before.highlight
                || settings.editor_full_width != before.editor_full_width
                || settings.typewriter != before.typewriter
                || settings.dim_paragraphs != before.dim_paragraphs;
            let on = settings.search_files;
            cx.global_mut::<Session>().settings = settings;
            theme::refresh(cx);
            // What the actions do besides, when one of these is chosen here.
            if hotkeys && cx.has_global::<crate::hotkeys::Hotkeys>() {
                crate::hotkeys::apply(cx);
            }
            if files {
                crate::file_text::turned(on, cx);
            }
            if menus {
                crate::menu_bar::refresh(cx);
            }
        }
    }

    /// Makes `folder` the notes folder: creates it if it is not there, then remembers it.
    /// Nothing is moved or copied. The disk work runs off the main thread.
    pub fn use_folder(folder: PathBuf, cx: &mut App) {
        let target = folder.clone();
        let prepared = cx.background_spawn(async move { locations::prepare(&target) });
        cx.spawn(async move |cx| {
            let prepared = prepared.await;
            cx.update(|cx| match prepared {
                Ok(()) => Session::change(cx, |session| {
                    session.settings.notes_folder = Some(folder);
                    // Choosing a folder is a decision for this run too.
                    session.notes_override = None;
                    session.problem = None;
                }),
                Err(error) => {
                    cx.global_mut::<Session>().problem = Some(error.to_string().into());
                }
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> Session {
        Session::new(
            PathBuf::from("/Users/someone"),
            PathBuf::from("/Users/someone/data"),
            PathBuf::from("/Users/someone/cache"),
            Settings::default(),
        )
    }

    #[test]
    fn the_glass_comes_from_the_setting_unless_this_run_says_otherwise() {
        let mut session = session();
        assert_eq!(session.glass(false), 0.7);
        session.settings.set_glass(85);
        assert_eq!(session.glass(false), 0.85);
        session.glass_override = Some(0.4);
        assert_eq!(session.glass(false), 0.4);
        // The option for one run does not touch the setting that is saved.
        assert_eq!(session.settings.glass_opacity, 85);
    }

    #[test]
    fn reduce_transparency_makes_the_glass_solid_whatever_else_is_set() {
        let mut session = session();
        assert_eq!(session.glass(true), 1.);
        session.settings.set_glass(50);
        session.glass_override = Some(0.3);
        assert_eq!(session.glass(true), 1.);
    }
}

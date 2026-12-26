//! The Settings window (the plan, section 3.12; the design document, section 7.10).
//!
//! It is GPUI Kit's `Settings` component, a sidebar of panes beside the pane on show,
//! wearing the theme. There are eight panes: General, Appearance, Editor, Shortcuts, Quick
//! add, Notes folder, Terminal and AI access. General also holds updates (the plan, section 10). Nothing here changes a setting itself:
//! every control dispatches a named action, and `actions::register` holds the handlers.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{
    Action, AnyElement, AnyWindowHandle, App, AppContext, Bounds, ClipboardItem, Context, Div,
    ElementId, Entity, FocusHandle, FontWeight, Global, HighlightStyle, InteractiveElement,
    IntoElement, KeyDownEvent, ParentElement, Render, Role, SharedString, Stateful,
    StatefulInteractiveElement, Styled, StyledText, Subscription, Task, TaskExt, TitlebarOptions,
    WeakEntity, Window, WindowAppearance, WindowBounds, WindowOptions,
    component::Disableable,
    component::IconName,
    component::group_box::GroupBoxVariant,
    component::input::{Input, InputEvent, InputState},
    component::setting::{SettingGroup, SettingItem, SettingPage, Settings},
    component::slider::{Slider, SliderEvent, SliderState},
    component::switch::Switch,
    component::text::TextView,
    div, point,
    prelude::FluentBuilder,
    px, relative, size,
};
use russmd_core::access::AccessLevel;
use russmd_core::activity;
use russmd_core::assistant;
use russmd_core::attachment::size_label;
use russmd_core::clients::{self, Server, State};
use russmd_core::command::Link;
use russmd_core::daily;
use russmd_core::dates::LocalTime;
use russmd_core::due;
use russmd_core::file_text::work::Standing;
use russmd_core::locations::{self, Location};
use russmd_core::login::LoginItem;
use russmd_core::remind;
use russmd_core::settings::{
    Collections, GLASS_DEFAULT, GLASS_MAX, GLASS_MIN, GLASS_STEP, Hotkey, KeptFor,
    LINE_WIDTH_DEFAULT, LINE_WIDTH_MAX, LINE_WIDTH_MIN, LINE_WIDTH_STEP, NoteFont,
    QuickEntryDestination, TEXT_SIZE_DEFAULT, TEXT_SIZE_MAX, TEXT_SIZE_MIN, ThemeSlot,
};
use russmd_core::shortcut::{Refused, Shortcut};
use russmd_core::template::{self, Part, Template};
use russmd_core::theme::{Accent, Appearance, Status};
use russmd_core::update::{Install, UPGRADE_COMMAND};
use russmd_core::{library, text, vault};

use crate::actions::{
    AddStarterTemplate, CancelClientChange, CancelHotkeyRecording, ChangeNotesFolder,
    CheckForUpdates, ClearHistory, ConfirmClientChange, ConnectClient, CopyClientSnippet,
    CopyUpgradeCommand, DisconnectClient, ImportLinks, InstallCommand, InstallUpdate,
    MakeDailyTemplate, NewTemplate, OpenAssistantInstructions, OpenLoginItems, OpenReleasePage,
    OpenThemesFolder, RecordHotkey, RemoveCommand, ResetGlass, ResetHotkey, ResetLineWidth,
    ResetTextSize, RestartToUpdate, RevealInFinder, SetAccent, SetAiAccess, SetAiAccessLevel,
    SetAssistantFolder, SetCheckForUpdates, SetCollections, SetDailyFolder, SetDailyTemplate,
    SetDefaultQuickEntryDestination, SetExportInCurrentTheme, SetFolderPrivate, SetFollowSystem,
    SetGlass, SetHistoryKeptFor, SetHotkey, SetKeepHistory, SetKeepPageText, SetLaunchAtLogin,
    SetLineWidth, SetLinksAsList, SetLinksFolder, SetMenuBarIcon, SetNoteFont,
    SetOpenAfterQuickEntry, SetReminderAhead, SetReminderTime, SetReopenLastNote, SetSearchFiles,
    SetSpellChecking, SetTemplatesFolder, SetTerminalFollowsApp, SetTerminalList,
    SetTerminalSidebar, SetTextSize, SetTheme, SetTodoReminders, ShowBookmark, ShowNote,
    ToggleFullWidth, TryReminder,
};
use crate::ai_access::{self, AiAccess, Client, Pending, Said, Step};
use crate::assets::Icon;
use crate::file_text::FileText;
use crate::folder_choice;
use crate::hotkeys::{self, Hotkeys};
use crate::login_item::{self, LoginState};
use crate::menus::{self, Entry};
use crate::session::Session;
use crate::terminal_command::{self, Found, TerminalCommand};
use crate::theme::{self, MONO, Palette, SANS};
use crate::tip;
use crate::updates::{Phase, Updates};
use crate::versions::{self, Kept};
use crate::workspace::{LibraryCounts, grouped, icon as svg_icon, segment_shape, templates_of};

/// The key context of the window, for the keys that belong to it alone.
pub const KEY_CONTEXT: &str = "SettingsWindow";

const WIDTH: f32 = 720.;
const HEIGHT: f32 = 620.;
const SIDEBAR_WIDTH: f32 = 190.;
/// The strip across the top with the traffic lights and the window's title.
const TITLE_BAR: f32 = 38.;
const PREVIEW_WIDTH: f32 = 132.;
const PREVIEW_HEIGHT: f32 = 84.;
const SWATCH: f32 = 20.;
const SLIDER_WIDTH: f32 = 150.;
/// The field that names the assistant's folder.
const NAME_WIDTH: f32 = 150.;
/// A template drawn as a small page, and how many of its lines are read for that.
const PAGE_WIDTH: f32 = 146.;
const PAGE_HEIGHT: f32 = 118.;
const PAGE_LINES: usize = 10;
/// The column that says when an assistant made a change.
const WHEN_WIDTH: f32 = 128.;
/// How often the list of what assistants have changed is looked at while the window is
/// open.
const LOOK_EVERY: Duration = Duration::from_secs(2);

/// The Settings window, while there is one.
#[derive(Default)]
struct OpenWindow {
    opening: bool,
    window: Option<(AnyWindowHandle, WeakEntity<SettingsView>)>,
}

impl Global for OpenWindow {}

/// Opens the Settings window, or brings it to the front if it is already open.
pub fn open(cx: &mut App) {
    // The action may have come from the Settings window itself, and a window cannot be
    // reached while it is handling an event, so this waits until it has finished.
    cx.defer(open_now);
}

fn open_now(cx: &mut App) {
    let state = cx.default_global::<OpenWindow>();
    if state.opening {
        return;
    }
    if let Some((window, _)) = state.window.clone() {
        if window
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
        {
            return;
        }
        cx.default_global::<OpenWindow>().window = None;
    }

    cx.default_global::<OpenWindow>().opening = true;
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(WIDTH), px(HEIGHT)),
            cx,
        ))),
        titlebar: Some(TitlebarOptions {
            title: Some("Settings".into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(13.), px(12.))),
        }),
        is_resizable: false,
        is_minimizable: false,
        ..Default::default()
    };
    let opened = gpui_kit::open_window(options, cx, |window, cx| {
        cx.new(|cx| SettingsView::new(window, cx))
    });
    cx.spawn(async move |cx| {
        let opened = opened.await;
        cx.update(|cx| {
            let state = cx.default_global::<OpenWindow>();
            state.opening = false;
            if let Ok((window, view)) = &opened {
                state.window = Some((*window, view.downgrade()));
            }
        });
        opened.map(|_| ())
    })
    .detach_and_log_err(cx);
}

/// Closes the Settings window.
pub fn close(cx: &mut App) {
    cx.defer(|cx| {
        if let Some((window, _)) = cx.default_global::<OpenWindow>().window.take() {
            let _ = window.update(cx, |_, window, _| window.remove_window());
        }
    });
}

/// Whether the Settings window is the one in front.
pub fn is_in_front(cx: &mut App) -> bool {
    let window = cx
        .default_global::<OpenWindow>()
        .window
        .as_ref()
        .map(|(window, _)| *window);
    window.is_some() && window == cx.active_window()
}

/// Starts waiting for the keys of a system-wide shortcut, or stops. While it waits the
/// shortcuts are let go, so that pressing the one a shortcut already has reaches the
/// window and does not open the panel.
pub fn record_hotkey(hotkey: Option<Hotkey>, cx: &mut App) {
    update_view(cx, |view| {
        view.recording = hotkey;
        view.refused = None;
    });
    hotkeys::pause(hotkey.is_some(), cx);
}

/// Shows or hides the choice of notes folder.
pub fn toggle_folder_choice(cx: &mut App) {
    update_view(cx, |view| view.choosing = !view.choosing);
}

/// Hides the choice of notes folder, once a folder has been chosen.
pub fn end_folder_choice(cx: &mut App) {
    update_view(cx, |view| view.choosing = false);
}

fn update_view(cx: &mut App, change: impl FnOnce(&mut SettingsView)) {
    let view = cx
        .default_global::<OpenWindow>()
        .window
        .as_ref()
        .and_then(|(_, view)| view.upgrade());
    if let Some(view) = view {
        view.update(cx, |view, cx| {
            change(view);
            cx.notify();
        });
    }
}

pub struct SettingsView {
    /// Whether the choice of notes folder is on show.
    choosing: bool,
    /// The locations found on this Mac. `None` until the detection has run.
    locations: Option<Vec<Location>>,
    /// Which of the app's own folders exist yet, so that Reveal in Finder is only
    /// offered for one that does.
    existing: Vec<PathBuf>,
    /// The glass slider. It holds the position of its thumb; the setting is the session's.
    glass: Entity<SliderState>,
    /// The system-wide shortcut whose new keys are being waited for.
    recording: Option<Hotkey>,
    /// Why the keys last pressed for it were not taken.
    refused: Option<SharedString>,
    /// The name of the assistant's folder, as it is typed.
    assistant_folder: Entity<InputState>,
    /// Why the name last typed for it was not taken.
    folder_refused: Option<SharedString>,
    /// The sliders for the size of a note's text and the width of its column. Each holds
    /// the position of its thumb; the settings are the session's.
    text_size: Entity<SliderState>,
    line_width: Entity<SliderState>,
    /// The name of the daily folder, as it is typed, and why the last one was not taken.
    daily_folder: Entity<InputState>,
    daily_refused: Option<SharedString>,
    /// The name of the folder saved links are in, and why the last one typed was refused.
    links_folder: Entity<InputState>,
    links_refused: Option<SharedString>,
    /// The same for the folder templates are in.
    templates_folder: Entity<InputState>,
    templates_refused: Option<SharedString>,
    /// The start of each template, for its small page.
    template_pictures: HashMap<PathBuf, Vec<(Part, String)>>,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
    /// Looks, while the window is open, for what an assistant has changed.
    _looking: Task<()>,
}

impl SettingsView {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);

        // Both look at the disk, so they run off the main thread.
        let session = Session::global(cx);
        let home = session.home.clone();
        let own = vec![session.data_dir.clone(), session.cache_dir.clone()];
        let looked = cx.background_spawn(async move {
            let locations = locations::detect(&home);
            let existing = own.into_iter().filter(|folder| folder.is_dir()).collect();
            (locations, existing)
        });
        cx.spawn(async move |this, cx| {
            let (locations, existing) = looked.await;
            let _ = this.update(cx, |this, cx| {
                this.locations = Some(locations);
                this.existing = existing;
                cx.notify();
            });
        })
        .detach();

        let percent = session_glass(cx);
        let glass = cx.new(|_| {
            SliderState::new()
                .min(f32::from(GLASS_MIN))
                .max(f32::from(GLASS_MAX))
                .step(f32::from(GLASS_STEP))
                .default_value(f32::from(percent))
        });
        let glass_moved =
            cx.subscribe_in(&glass, window, |_, _, event: &SliderEvent, window, cx| {
                // Applied while the thumb is dragged, so the window is its own preview.
                if let SliderEvent::Change(value) = event {
                    let percent = value.start().round().clamp(0., 255.) as u8;
                    if percent != session_glass(cx) {
                        window.dispatch_action(Box::new(SetGlass { percent }), cx);
                    }
                }
            });

        let name = Session::global(cx).settings.ai_folder().to_owned();
        let assistant_folder = cx.new(|cx| InputState::new(window, cx).default_value(name));
        let folder_typed = cx.subscribe_in(
            &assistant_folder,
            window,
            |this, _, event: &InputEvent, window, cx| {
                // The name is taken when it is finished with, not at every letter.
                if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    this.name_assistant_folder(window, cx);
                }
            },
        );
        let settings = &Session::global(cx).settings;
        let (size, width) = (settings.text_size(), settings.line_width());
        let named_links = settings.links_folder().to_owned();
        let named_templates = settings.templates_folder().to_owned();
        let named = settings.daily_folder().to_owned();
        let text_size = cx.new(|_| {
            SliderState::new()
                .min(f32::from(TEXT_SIZE_MIN))
                .max(f32::from(TEXT_SIZE_MAX))
                .step(1.)
                .default_value(f32::from(size))
        });
        let size_moved = cx.subscribe_in(
            &text_size,
            window,
            |_, _, event: &SliderEvent, window, cx| {
                // Applied while the thumb is dragged, so the note is its own preview.
                if let SliderEvent::Change(value) = event {
                    let points = value.start().round().clamp(0., 255.) as u8;
                    if points != Session::global(cx).settings.text_size() {
                        window.dispatch_action(Box::new(SetTextSize { points }), cx);
                    }
                }
            },
        );
        let line_width = cx.new(|_| {
            SliderState::new()
                .min(f32::from(LINE_WIDTH_MIN))
                .max(f32::from(LINE_WIDTH_MAX))
                .step(f32::from(LINE_WIDTH_STEP))
                .default_value(f32::from(width))
        });
        let width_moved = cx.subscribe_in(
            &line_width,
            window,
            |_, _, event: &SliderEvent, window, cx| {
                if let SliderEvent::Change(value) = event {
                    let points = value.start().round().clamp(0., 65535.) as u16;
                    if points != Session::global(cx).settings.line_width() {
                        window.dispatch_action(Box::new(SetLineWidth { points }), cx);
                    }
                }
            },
        );
        let links_folder = cx.new(|cx| InputState::new(window, cx).default_value(named_links));
        let links_typed = cx.subscribe_in(
            &links_folder,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    this.name_links_folder(window, cx);
                }
            },
        );
        let templates_folder =
            cx.new(|cx| InputState::new(window, cx).default_value(named_templates));
        let templates_typed = cx.subscribe_in(
            &templates_folder,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    this.name_templates_folder(window, cx);
                }
            },
        );
        let daily_folder = cx.new(|cx| InputState::new(window, cx).default_value(named));
        let daily_typed = cx.subscribe_in(
            &daily_folder,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    this.name_daily_folder(window, cx);
                }
            },
        );

        // The clients' configuration and the list of changes are read off the main
        // thread, now and whenever they change while the window is open.
        ai_access::look(false, cx);
        // What macOS says about opening at login, asked each time the window opens.
        login_item::refresh(cx);
        // Whether a terminal finds the russmd command.
        terminal_command::refresh(cx);
        // How much space the earlier versions of notes take.
        versions::measure(cx);
        // And what is in the themes folder now.
        Session::reload_themes(cx);
        let looking = cx.spawn(async move |_, cx| {
            loop {
                cx.background_executor().timer(LOOK_EVERY).await;
                cx.update(|cx| ai_access::look(true, cx));
            }
        });

        let mut view = SettingsView {
            choosing: false,
            locations: None,
            existing: Vec::new(),
            glass,
            recording: None,
            refused: None,
            assistant_folder,
            folder_refused: None,
            text_size,
            line_width,
            daily_folder,
            daily_refused: None,
            links_folder,
            links_refused: None,
            templates_folder,
            templates_refused: None,
            template_pictures: HashMap::new(),
            focus,
            _looking: looking,
            _subscriptions: vec![
                folder_typed,
                size_moved,
                width_moved,
                links_typed,
                templates_typed,
                daily_typed,
                cx.observe_global::<AiAccess>(|_, cx| cx.notify()),
                cx.observe_global::<LoginState>(|_, cx| cx.notify()),
                cx.observe_global::<Updates>(|_, cx| cx.notify()),
                cx.observe_global::<LibraryCounts>(Self::picture_templates),
                cx.observe_global::<TerminalCommand>(|_, cx| cx.notify()),
                cx.observe_global::<Kept>(|_, cx| cx.notify()),
                cx.observe_global::<FileText>(|_, cx| cx.notify()),
                // The main window does this too, but it may have been closed.
                cx.observe_window_appearance(window, |_, _, cx| theme::refresh(cx)),
                cx.observe_window_activation(window, |this, window, cx| {
                    if window.is_window_active() {
                        theme::refresh_if_system_changed(cx);
                        // A client may have been set up, or taken away, meanwhile.
                        ai_access::look(false, cx);
                        // And opening at login may have been changed in System Settings.
                        login_item::refresh(cx);
                        // So may the command, by Homebrew or by hand.
                        terminal_command::refresh(cx);
                        // A theme may have been put in the themes folder, or taken out.
                        Session::reload_themes(cx);
                    } else if this.recording.is_some() {
                        // The shortcuts are not left let go behind another app.
                        window.dispatch_action(Box::new(CancelHotkeyRecording), cx);
                    }
                }),
                // Nor when the window goes while it waits.
                cx.on_release(|this, cx| {
                    if this.recording.is_some() {
                        hotkeys::pause(false, cx);
                    }
                }),
                cx.observe_global::<Hotkeys>(|_, cx| cx.notify()),
                glass_moved,
                cx.observe_global_in::<Session>(window, |this, window, cx| {
                    // Reset, or a change from elsewhere, moves the thumb to match.
                    let percent = f32::from(session_glass(cx));
                    if this.glass.read(cx).value().start() != percent {
                        this.glass.update(cx, |glass, cx| {
                            glass.set_value(percent, window, cx);
                        });
                    }
                    // So do Reset and the View menu's text sizes.
                    let settings = &Session::global(cx).settings;
                    let size = f32::from(settings.text_size());
                    let width = f32::from(settings.line_width());
                    if this.text_size.read(cx).value().start() != size {
                        this.text_size.update(cx, |slider, cx| {
                            slider.set_value(size, window, cx);
                        });
                    }
                    if this.line_width.read(cx).value().start() != width {
                        this.line_width.update(cx, |slider, cx| {
                            slider.set_value(width, window, cx);
                        });
                    }
                    cx.notify();
                }),
                cx.observe_global::<Palette>(|_, cx| cx.notify()),
                cx.observe_global::<LibraryCounts>(|_, cx| cx.notify()),
            ],
        };
        view.picture_templates(cx);
        view
    }

    /// A key pressed while a system-wide shortcut waits for its new keys.
    fn key_pressed(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(hotkey) = self.recording else {
            return;
        };
        cx.stop_propagation();
        let keystroke = &event.keystroke;
        let held = keystroke.modifiers;
        if !held.modified() {
            match keystroke.key.as_str() {
                "escape" => {
                    window.dispatch_action(Box::new(CancelHotkeyRecording), cx);
                    return;
                }
                // Turns the shortcut off.
                "backspace" | "delete" => {
                    let off = SetHotkey {
                        hotkey,
                        shortcut: None,
                    };
                    window.dispatch_action(Box::new(off), cx);
                    return;
                }
                _ => {}
            }
        }
        let pressed = Shortcut::new(
            held.control,
            held.alt,
            held.shift,
            held.platform,
            &keystroke.key,
        );
        match pressed {
            Ok(shortcut) => {
                let other = Session::global(cx)
                    .settings
                    .hotkey_taken_by(hotkey, &shortcut);
                if let Some(other) = other {
                    self.refused = Some(
                        format!(
                            "{} is the shortcut for “{}”",
                            shortcut.glyphs(),
                            other.label()
                        )
                        .into(),
                    );
                    cx.notify();
                } else {
                    let set = SetHotkey {
                        hotkey,
                        shortcut: Some(shortcut),
                    };
                    window.dispatch_action(Box::new(set), cx);
                }
            }
            Err(refused @ Refused::NeedsModifier) => {
                self.refused = Some(refused.message().into());
                cx.notify();
            }
            // A key that cannot end a shortcut: go on waiting.
            Err(Refused::UnknownKey) => {}
        }
    }

    /// Takes the name typed for the assistant's folder, or says why it cannot be one.
    fn name_assistant_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.assistant_folder.read(cx).value().to_string();
        let now = Session::global(cx).settings.ai_folder().to_owned();
        self.folder_refused = match russmd_core::vault::folder_name(&typed) {
            Ok(name) => {
                if name != now {
                    let name = name.to_owned().into();
                    window.dispatch_action(Box::new(SetAssistantFolder { name }), cx);
                }
                None
            }
            Err(why) => Some(sentence(why).into()),
        };
        cx.notify();
    }

    /// Takes the name typed for the daily folder, or says why it cannot be one. The
    /// check is `core`'s, tried on a copy of the settings, so that what is refused here
    /// and what the action would refuse are the same thing.
    fn name_daily_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.daily_folder.read(cx).value().to_string();
        let mut tried = Session::global(cx).settings.clone();
        self.daily_refused = match tried.set_daily_folder(&typed) {
            Ok(changed) => {
                if changed {
                    let name = tried.daily_folder().to_owned().into();
                    window.dispatch_action(Box::new(SetDailyFolder { name }), cx);
                }
                None
            }
            Err(why) => Some(sentence(why).into()),
        };
        cx.notify();
    }

    /// The same for the folder saved links are in.
    fn name_links_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.links_folder.read(cx).value().to_string();
        let mut tried = Session::global(cx).settings.clone();
        self.links_refused = match tried.set_links_folder(&typed) {
            Ok(changed) => {
                if changed {
                    let name = tried.links_folder().to_owned().into();
                    window.dispatch_action(Box::new(SetLinksFolder { name }), cx);
                }
                None
            }
            Err(why) => Some(sentence(why).into()),
        };
        cx.notify();
    }

    /// Reads the start of each template, off the main thread, for the small pages.
    fn picture_templates(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let session = Session::global(cx);
        let now = session.clock.now();
        let Some(root) = session.notes_folder().map(Path::to_path_buf) else {
            return;
        };
        let templates = templates_of(&root, cx);
        let read = cx.background_spawn(async move {
            templates
                .into_iter()
                .filter_map(|had| {
                    let text = library::read_note(&vault::resolve(&root, &had.rel).ok()?).ok()?;
                    let parts = template::picture(&text::decode(&text).0, now, PAGE_LINES);
                    Some((had.rel, parts))
                })
                .collect::<HashMap<_, _>>()
        });
        cx.spawn(async move |this, cx| {
            let pictures = read.await;
            let _ = this.update(cx, |this, cx| {
                this.template_pictures = pictures;
                cx.notify();
            });
        })
        .detach();
    }

    /// The same for the folder templates are in.
    fn name_templates_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.templates_folder.read(cx).value().to_string();
        let mut tried = Session::global(cx).settings.clone();
        self.templates_refused = match tried.set_templates_folder(&typed) {
            Ok(changed) => {
                if changed {
                    let name = tried.templates_folder().to_owned().into();
                    window.dispatch_action(Box::new(SetTemplatesFolder { name }), cx);
                }
                None
            }
            Err(why) => Some(sentence(why).into()),
        };
        cx.notify();
    }

    /// How many links are saved in the folder in use.
    fn links_count(&self, cx: &App) -> usize {
        cx.try_global::<LibraryCounts>()
            .filter(|counts| Some(counts.root.as_path()) == Session::global(cx).notes_folder())
            .map_or(0, |counts| counts.links)
    }

    /// What the AI access pane shows.
    fn ai_model(&self, cx: &App) -> AiModel {
        let session = Session::global(cx);
        let settings = &session.settings;
        let folder = session.notes_folder();
        let own = Path::new(settings.ai_folder());
        let tree = cx
            .try_global::<LibraryCounts>()
            .filter(|counts| Some(counts.root.as_path()) == folder)
            .map(|counts| counts.tree.as_slice())
            .unwrap_or_default();
        // The assistant's own folder is left out: kept from assistants, it would be no
        // use to them.
        let mut folders: Vec<FolderRow> = tree
            .iter()
            .filter(|rel| !rel.starts_with(own))
            .map(|rel| {
                let private = settings.ai_private_folders.contains(rel);
                FolderRow {
                    rel: rel.clone(),
                    depth: rel.components().count().saturating_sub(1),
                    private,
                    covered: !private && settings.is_private(rel),
                    gone: false,
                }
            })
            .collect();
        // A folder that was made private and has since gone can still be let go of.
        for listed in &settings.ai_private_folders {
            if !tree.contains(listed) {
                folders.push(FolderRow {
                    rel: listed.clone(),
                    depth: 0,
                    private: true,
                    covered: false,
                    gone: true,
                });
            }
        }

        let state = cx.global::<AiAccess>();
        let today = session.clock.today();
        AiModel {
            on: settings.ai_access,
            level: settings.ai_access_level,
            folders,
            has_folder: folder.is_some(),
            assistant_folder: settings.ai_folder().to_owned(),
            folder_input: self.assistant_folder.clone(),
            folder_refused: self.folder_refused.clone(),
            instructions: state.instructions,
            server: state.server.clone(),
            clients: Client::ALL
                .into_iter()
                .map(|client| {
                    let state = match client {
                        Client::ClaudeDesktop => state.desktop.clone(),
                        Client::ClaudeCode => state.code.clone(),
                    };
                    (client, state)
                })
                .collect(),
            code_program: state.code_program,
            pending: state.pending.clone(),
            working: state.working,
            said: state.said.clone(),
            activity: state
                .activity
                .iter()
                .map(|entry| ActivityRow {
                    when: activity::when_label(entry.at, today).into(),
                    who: entry.assistant.clone().into(),
                    what: entry.change.label(),
                    note: entry.note.clone(),
                    from: entry.from.as_deref().map(|from| note_name(from).into()),
                })
                .collect(),
        }
    }

    /// Everything the panes show, gathered once a frame so that the pieces GPUI Kit
    /// draws later all see the same state.
    fn model(&self, cx: &App) -> Model {
        let session = Session::global(cx);
        let system = match cx.window_appearance() {
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Appearance::Dark,
            WindowAppearance::Light | WindowAppearance::VibrantLight => Appearance::Light,
        };
        let in_use = session.theme_in_use(cx.window_appearance());
        let mut fixed = session.settings.clone();
        fixed.follow_system = false;
        let mut following = session.settings.clone();
        following.follow_system = true;

        let folder = session.notes_folder().map(PathBuf::from);
        let counts = cx
            .try_global::<LibraryCounts>()
            .filter(|counts| Some(counts.root.as_path()) == folder.as_deref())
            .map(|counts| (counts.notes, counts.folders));

        Model {
            palette: Palette::global(cx).clone(),
            follow_system: session.settings.follow_system,
            themes: session
                .themes
                .list()
                .filter_map(|theme| {
                    let tokens = session.themes.tokens(&theme.id, session.settings.accent)?;
                    Some(ThemeChoice {
                        id: theme.id.clone().into(),
                        name: theme.name.clone().into(),
                        appearance: theme.appearance,
                        colours: Palette::new(&tokens),
                    })
                })
                .collect(),
            theme_problems: session
                .themes
                .problems()
                .iter()
                .map(|problem| (problem.file.clone().into(), problem.reason.clone().into()))
                .collect(),
            fixed_theme: fixed
                .theme_in_use(&session.themes, system)
                .id
                .clone()
                .into(),
            light_theme: following
                .theme_in_use(&session.themes, Appearance::Light)
                .id
                .clone()
                .into(),
            dark_theme: following
                .theme_in_use(&session.themes, Appearance::Dark)
                .id
                .clone()
                .into(),
            terminal: TerminalModel {
                follows_app: session.settings.terminal_follows_app,
                sidebar: session.settings.terminal_sidebar,
                list: session.settings.terminal_list,
                theme: session
                    .settings
                    .terminal_theme_in_use(&session.themes, system)
                    .id
                    .clone()
                    .into(),
                command: cx.global::<TerminalCommand>().found.clone(),
                changing: cx.global::<TerminalCommand>().changing,
                problem: cx.global::<TerminalCommand>().problem.clone(),
            },
            accent: session.settings.accent,
            theme_accent: session
                .themes
                .tokens(&in_use.id, None)
                .map_or(Palette::global(cx).accent, |tokens| {
                    theme::solid(tokens.accent)
                }),
            appearance: in_use.appearance,
            glass: self.glass.clone(),
            glass_percent: session_glass(cx),
            reduce_transparency: Palette::global(cx).reduce_transparency,
            spell_check: session.settings.spell_check,
            source: session.settings.source,
            note_font: session.settings.note_font(),
            text_size: session.settings.text_size(),
            text_size_slider: self.text_size.clone(),
            full_width: session.settings.editor_full_width,
            line_width: session.settings.line_width(),
            line_width_slider: self.line_width.clone(),
            daily_today: daily::rel(session.settings.daily_folder(), session.clock.today())
                .display()
                .to_string(),
            daily_input: self.daily_folder.clone(),
            daily_refused: self.daily_refused.clone(),
            links_input: self.links_folder.clone(),
            links_refused: self.links_refused.clone(),
            links_count: self.links_count(cx),
            templates: session
                .notes_folder()
                .map(|root| templates_of(root, cx))
                .unwrap_or_default(),
            daily_template: session.settings.daily_template(),
            templates_folder: session.settings.templates_folder().to_owned(),
            template_pictures: self.template_pictures.clone(),
            now: session.clock.now(),
            templates_input: self.templates_folder.clone(),
            templates_refused: self.templates_refused.clone(),
            links_as_list: session.settings.links_as_list,
            links_keep_text: session.settings.links_keep_text,
            collections: session.settings.collections(),
            reopen_last_note: session.settings.reopen_last_note,
            updates: UpdatesModel {
                install: Updates::global(cx).install.clone(),
                current: Updates::global(cx)
                    .current
                    .map_or_else(String::new, |version| version.to_string()),
                phase: Updates::global(cx).phase.clone(),
                automatic: session.settings.check_for_updates,
            },
            login: LoginState::global(cx).item,
            login_problem: LoginState::global(cx).problem.clone(),
            search_files: session.settings.search_files,
            files: FileText::standing(cx).cloned(),
            keep_history: session.settings.keep_history,
            history_kept_for: session.settings.history_kept_for(),
            history_size: cx.try_global::<Kept>().and_then(|kept| kept.size),
            export_in_current_theme: session.settings.export_in_current_theme,
            menu_bar_icon: session.settings.menu_bar_icon,
            quick_entry_destination: session.settings.quick_entry_destination(),
            open_after_quick_entry: session.settings.open_after_quick_entry,
            todo_reminders: session.settings.todo_reminders,
            reminder_ahead: session.settings.todo_reminder_ahead,
            reminder_time: session.settings.reminder_time(),
            hotkeys: Hotkey::ALL
                .into_iter()
                .map(|hotkey| HotkeyRow {
                    hotkey,
                    keys: session
                        .settings
                        .hotkey(hotkey)
                        .map(|shortcut| shortcut.glyphs().into()),
                    is_default: session.settings.hotkey_is_default(hotkey),
                    recording: self.recording == Some(hotkey),
                    refused: self
                        .refused
                        .clone()
                        .filter(|_| self.recording == Some(hotkey)),
                    problem: Hotkeys::problem(hotkey, cx).map(|problem| problem.caption().into()),
                })
                .collect(),
            hotkeys_in_use: Hotkeys::in_use(cx),
            home: session.home.clone(),
            folder,
            counts,
            choosing: self.choosing,
            locations: self.locations.clone(),
            data_dir: session.data_dir.clone(),
            cache_dir: session.cache_dir.clone(),
            existing: self.existing.clone(),
            problem: session.problem.clone(),
            ai: self.ai_model(cx),
        }
    }
}

/// A theme as the picker shows it.
struct ThemeChoice {
    id: SharedString,
    name: SharedString,
    appearance: Appearance,
    /// The theme's own colours, which its preview is drawn in.
    colours: Palette,
}

struct Model {
    palette: Palette,
    follow_system: bool,
    /// Every theme the app has, in the order the picker shows them, each with the
    /// colours its preview is drawn in.
    themes: Vec<ThemeChoice>,
    /// The files in the themes folder that could not be used: the file and the reason.
    theme_problems: Vec<(SharedString, SharedString)>,
    fixed_theme: SharedString,
    light_theme: SharedString,
    dark_theme: SharedString,
    terminal: TerminalModel,
    /// The accent chosen, or `None` for each theme's own.
    accent: Option<Accent>,
    /// The accent the theme in use brings, which is what `None` gives.
    theme_accent: gpui_kit::Hsla,
    /// Of the theme in use: the swatches show the accents as that theme would.
    appearance: Appearance,
    glass: Entity<SliderState>,
    /// The glass setting, in percent.
    glass_percent: u8,
    /// macOS Reduce Transparency is on, so the glass is solid whatever the setting.
    reduce_transparency: bool,
    spell_check: bool,
    /// How a note's text is set: the family, the size in points and the column's width.
    source: russmd_core::settings::SourceSettings,
    note_font: NoteFont,
    text_size: u8,
    text_size_slider: Entity<SliderState>,
    full_width: bool,
    line_width: u16,
    line_width_slider: Entity<SliderState>,
    /// Where today's note is, inside the notes folder: the daily folder as the settings
    /// name it, and the day.
    daily_today: String,
    daily_input: Entity<InputState>,
    daily_refused: Option<SharedString>,
    /// The Links pane: the name of its folder, how many links are in it, how they are
    /// shown, and where their collections are.
    links_input: Entity<InputState>,
    links_refused: Option<SharedString>,
    links_count: usize,
    /// The Templates pane: the templates there are, the one new daily notes begin from as a
    /// path inside the notes folder, and the name of their folder.
    templates: Vec<Template>,
    daily_template: Option<PathBuf>,
    templates_folder: String,
    template_pictures: HashMap<PathBuf, Vec<(Part, String)>>,
    /// The moment it is, for what a template's words would be.
    now: LocalTime,
    templates_input: Entity<InputState>,
    templates_refused: Option<SharedString>,
    links_as_list: bool,
    links_keep_text: bool,
    collections: Collections,
    reopen_last_note: bool,
    updates: UpdatesModel,
    /// Whether the app opens at login, as macOS has it, and why the last change to that
    /// was not made.
    login: LoginItem,
    login_problem: Option<SharedString>,
    /// Whether earlier versions of notes are kept, for how long, and the bytes they take.
    search_files: bool,
    /// How reading the files stands, once the notes have been read.
    files: Option<Standing>,
    keep_history: bool,
    history_kept_for: KeptFor,
    history_size: Option<u64>,
    export_in_current_theme: bool,
    menu_bar_icon: bool,
    /// How the menu bar's quick entry box starts: where it saves to, and whether it opens
    /// what it saved.
    quick_entry_destination: QuickEntryDestination,
    open_after_quick_entry: bool,
    todo_reminders: bool,
    reminder_ahead: u16,
    reminder_time: due::Time,
    hotkeys: Vec<HotkeyRow>,
    /// Whether this run takes the system-wide shortcuts at all.
    hotkeys_in_use: bool,
    home: PathBuf,
    folder: Option<PathBuf>,
    /// Notes and folders, once the notes folder has been read.
    counts: Option<(usize, usize)>,
    choosing: bool,
    locations: Option<Vec<Location>>,
    data_dir: PathBuf,
    cache_dir: PathBuf,
    existing: Vec<PathBuf>,
    problem: Option<SharedString>,
    ai: AiModel,
}

/// What the updates group shows.
struct UpdatesModel {
    install: Install,
    /// This build's version.
    current: String,
    phase: Phase,
    /// The setting: whether the app looks by itself.
    automatic: bool,
}

/// What the Terminal pane shows.
struct TerminalModel {
    follows_app: bool,
    sidebar: bool,
    list: bool,
    theme: SharedString,
    command: Found,
    /// The command is being installed or removed.
    changing: bool,
    problem: Option<SharedString>,
}

/// What the AI access pane shows.
struct AiModel {
    on: bool,
    level: AccessLevel,
    /// Every folder but the assistant's own, with whether it is kept from assistants.
    folders: Vec<FolderRow>,
    /// Whether a notes folder has been chosen.
    has_folder: bool,
    /// The name of the assistant's folder, as the settings have it.
    assistant_folder: String,
    folder_input: Entity<InputState>,
    folder_refused: Option<SharedString>,
    /// Whether the instructions note is there.
    instructions: bool,
    /// How a client starts the server, if the server is beside the app.
    server: Option<Server>,
    /// Each client the app can connect, and whether it is. `None` until it is known.
    clients: Vec<(Client, Option<State>)>,
    /// Whether the Claude Code command was found.
    code_program: bool,
    pending: Option<Pending>,
    working: bool,
    said: Option<Said>,
    activity: Vec<ActivityRow>,
}

/// One folder, as the list of private folders shows it.
struct FolderRow {
    rel: PathBuf,
    /// How far inside the notes folder it is: 0 for a folder at the top.
    depth: usize,
    /// It is itself kept from assistants.
    private: bool,
    /// A folder it is inside is.
    covered: bool,
    /// It is listed as private and is no longer in the notes folder.
    gone: bool,
}

/// One change an assistant made.
struct ActivityRow {
    when: SharedString,
    who: SharedString,
    what: &'static str,
    note: PathBuf,
    /// Where the note was, when it was moved.
    from: Option<SharedString>,
}

/// One system-wide shortcut, as the Shortcuts pane shows it.
struct HotkeyRow {
    hotkey: Hotkey,
    /// Its keys as glyphs, or none when it is turned off.
    keys: Option<SharedString>,
    is_default: bool,
    /// Its new keys are being waited for.
    recording: bool,
    /// Why the keys last pressed were not taken.
    refused: Option<SharedString>,
    /// Why the system would not give it to the app.
    problem: Option<SharedString>,
}

impl Render for SettingsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let model = Rc::new(self.model(cx));
        let palette = &model.palette;
        // Each group is drawn here whole, heading and box, and handed to GPUI Kit without
        // a title of its own: a titled group would also be listed under its pane in the
        // sidebar, which two panes of two groups do not need.
        let group = |title: SharedString, draw: fn(&Model) -> AnyElement| {
            let model = model.clone();
            SettingGroup::new().item(SettingItem::render(move |_, _, _| {
                section(title.clone(), draw(&model), &model.palette)
            }))
        };

        let general = SettingPage::new("General")
            .icon(pane_icon(Icon::Settings))
            .resettable(false)
            .group(group("When Russ.MD opens".into(), start_up))
            .group(group("Daily notes".into(), daily_notes))
            .group(group("Search".into(), search))
            .group(group("History".into(), history))
            .group(group("Updates".into(), updates_group));
        let appearance = SettingPage::new("Appearance")
            .icon(IconName::Palette)
            .resettable(false)
            .group(group("Theme".into(), theme_picker))
            .group(group("Your own themes".into(), own_themes))
            .group(group("Accent".into(), accent_row))
            .group(group("Window".into(), window_controls))
            .group(group("Exports".into(), exports));
        let editor = SettingPage::new("Editor")
            .icon(IconName::FileText)
            .resettable(false)
            .group(group("Text".into(), note_text))
            .group(group("Source".into(), source_settings))
            .group(group("Spelling".into(), spelling));
        let shortcuts = SettingPage::new("Shortcuts")
            .icon(pane_icon(Icon::Keyboard))
            .resettable(false)
            .group(group("Anywhere on this Mac".into(), shortcuts))
            .group(group("Menu bar".into(), menu_bar));
        let quick_add = SettingPage::new("Quick add")
            .icon(IconName::Plus)
            .resettable(false)
            .group(group("When the quick entry box opens".into(), quick_add));
        let todos = SettingPage::new("Todos")
            .icon(pane_icon(Icon::Todo))
            .resettable(false)
            .group(group("Reminders".into(), todo_reminders))
            .group(group("What to write".into(), todo_words));
        let links = SettingPage::new("Links")
            .icon(pane_icon(Icon::Links))
            .resettable(false)
            .group(group("On the Links page".into(), links_page))
            .group(group("Saving links".into(), links_saving))
            .group(group("Where links are kept".into(), links_kept));
        let ready = templates_ready(&model).is_some();
        let templates = SettingPage::new("Templates")
            .icon(pane_icon(Icon::Template))
            .resettable(false)
            .group(group("Your templates".into(), templates_list))
            .groups(ready.then(|| {
                group("Ready to add".into(), |model| {
                    templates_ready(model).unwrap_or_else(|| div().into_any_element())
                })
            }))
            .group(group("Daily notes".into(), templates_daily))
            .group(group("Words that are filled in".into(), templates_words))
            .group(group("Where templates are kept".into(), templates_kept));
        let notes_folder = SettingPage::new("Notes folder")
            .icon(IconName::Folder)
            .resettable(false)
            .group(group("Current folder".into(), folder))
            .group(group(
                format!("{}’s own files", russmd_core::APP_NAME).into(),
                own_files,
            ));
        let terminal = SettingPage::new("Terminal")
            .icon(IconName::SquareTerminal)
            .resettable(false)
            .group(group("The russmd command".into(), terminal_command))
            .group(group("Columns".into(), terminal_columns))
            .group(group("Theme".into(), terminal_theme));
        let ai_access = SettingPage::new("AI access")
            .icon(IconName::Bot)
            .resettable(false)
            .group(group("Assistants".into(), ai_switch))
            .group(group("What an assistant can do".into(), ai_level))
            .group(group("Private folders".into(), ai_private))
            .group(group("The assistant’s folder".into(), ai_folder))
            .group(group("Connect".into(), ai_connect))
            .group(group("Changes made by assistants".into(), ai_activity));

        // The window's own title bar is transparent, so the title is drawn here, over
        // the sheet colour, with the traffic lights at its left.
        let title_bar = div()
            .h(px(TITLE_BAR))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .border_b_1()
            .border_color(palette.hairline)
            .text_color(palette.secondary)
            .font_weight(FontWeight::SEMIBOLD)
            .child("Settings");

        div()
            .id("settings")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_pressed))
            .size_full()
            .flex()
            .flex_col()
            .bg(palette.bg)
            .text_color(palette.fg)
            .font_family(SANS)
            .text_size(px(13.))
            .line_height(relative(1.4))
            .child(title_bar)
            .child(
                div().flex_1().min_h_0().child(
                    Settings::new("settings-panes")
                        .searchable(false)
                        .sidebar_width(px(SIDEBAR_WIDTH))
                        .sidebar_size_range(px(SIDEBAR_WIDTH)..px(SIDEBAR_WIDTH))
                        .with_group_variant(GroupBoxVariant::Normal)
                        .page(general)
                        .page(appearance)
                        .page(editor)
                        .page(shortcuts)
                        .page(quick_add)
                        .page(todos)
                        .page(links)
                        .page(templates)
                        .page(notes_folder)
                        .page(terminal)
                        .page(ai_access),
                ),
            )
    }
}

/// A group in a pane: a quiet heading over a box.
fn section(title: SharedString, body: AnyElement, palette: &Palette) -> impl IntoElement + use<> {
    div()
        .flex()
        .flex_col()
        .gap(px(7.))
        .child(
            div()
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.secondary)
                .child(title),
        )
        .child(
            div()
                .p(px(14.))
                .rounded(px(8.))
                .bg(palette.field)
                .child(body),
        )
}

/// The theme picker: the switch that follows macOS, then one row of previews, or one row
/// for light and one for dark.
fn theme_picker(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let follow = model.follow_system;
    let switch = Switch::new("follow-system")
        .accessibility_label("Follow the system")
        .checked(follow)
        // The accent is not used for controls (the design document, section 5.5).
        .color(palette.secondary)
        .on_click(|follow, window, cx| {
            window.dispatch_action(Box::new(SetFollowSystem { follow: *follow }), cx);
        });
    let heading = setting_row(
        "Follow the system",
        "Use one theme while macOS is light and another while it is dark",
        switch,
        palette,
    );

    let row = |slot, chosen, only| previews(model, slot, chosen, only);
    let mut picker = div().flex().flex_col().gap(px(14.)).child(heading);
    if follow {
        // The two choices are one above the other, light first as in System Settings:
        // with the whole bundled set, a column half the pane wide holds one to a line.
        let set = |label: &'static str, row| {
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(caption(label, palette))
                .child(row)
        };
        picker = picker
            .child(set(
                "When macOS is light",
                row(
                    ThemeSlot::Light,
                    &model.light_theme,
                    Some(Appearance::Light),
                ),
            ))
            .child(set(
                "When macOS is dark",
                row(ThemeSlot::Dark, &model.dark_theme, Some(Appearance::Dark)),
            ));
    } else {
        picker = picker.child(row(ThemeSlot::Fixed, &model.fixed_theme, None));
    }
    picker.into_any_element()
}

/// A row of themes to choose from, or of the light or the dark ones alone.
fn previews(
    model: &Model,
    slot: ThemeSlot,
    chosen: &SharedString,
    only: Option<Appearance>,
) -> Div {
    div().flex().flex_wrap().gap(px(10.)).children(
        model
            .themes
            .iter()
            .enumerate()
            .filter(|(_, theme)| only.is_none_or(|appearance| theme.appearance == appearance))
            .map(|(index, theme)| preview(theme, index, slot, &theme.id == chosen, model)),
    )
}

/// The themes folder, and the files in it that could not be used (the plan, section
/// 4.1; the design document, section 7.10).
fn own_themes(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let warning = palette.status(Status::Warning).mark;
    let open = button(
        "open-themes-folder",
        "Open Folder",
        Some(Box::new(OpenThemesFolder)),
        palette,
    );
    let problems = model.theme_problems.iter().map(|(file, reason)| {
        // One run of text, so that a long reason wraps on from the file's name.
        let name = HighlightStyle {
            font_weight: Some(FontWeight::SEMIBOLD),
            ..Default::default()
        };
        let line = StyledText::new(SharedString::from(format!("{file}: {reason}")))
            .with_highlights([(0..file.len() + 1, name)]);
        div()
            .text_size(px(12.))
            .line_height(relative(1.45))
            .text_color(warning)
            .child(line)
    });
    div()
        .flex()
        .flex_col()
        .child(setting_row(
            "Themes folder",
            "A theme is a small file of nine colours. One put in this folder is listed \
             above when this window next comes forward",
            open,
            palette,
        ))
        .children((!model.theme_problems.is_empty()).then(|| {
            div()
                .pt(px(10.))
                .flex()
                .flex_col()
                .gap(px(6.))
                .children(problems)
        }))
        .into_any_element()
}

/// One theme, drawn small in its own colours: the glass with the marks of a sidebar, and
/// the sheet with a title and three lines of text.
fn preview(
    theme: &ThemeChoice,
    index: usize,
    slot: ThemeSlot,
    chosen: bool,
    model: &Model,
) -> AnyElement {
    let palette = &model.palette;
    let colours = &theme.colours;
    let bar = |width: f32, height: f32, colour| {
        div()
            .w(px(width))
            .h(px(height))
            .rounded(px(height / 2.))
            .bg(colour)
    };
    let picture = div()
        .w(px(PREVIEW_WIDTH))
        .h(px(PREVIEW_HEIGHT))
        .flex()
        .rounded(px(7.))
        .overflow_hidden()
        .border_1()
        .border_color(palette.hairline)
        .bg(colours.panel)
        .child(
            div()
                .w(px(40.))
                .flex()
                .flex_col()
                .gap(px(5.))
                .pt(px(24.))
                .pl(px(9.))
                .child(bar(22., 3., colours.secondary))
                .child(bar(16., 3., colours.muted))
                .child(bar(19., 3., colours.muted)),
        )
        .child(
            div()
                .flex_1()
                .mt(px(9.))
                .flex()
                .flex_col()
                .gap(px(5.))
                .p(px(10.))
                .rounded_tl(px(5.))
                // GPUI does not clip children to a rounded corner.
                .rounded_br(px(6.))
                .bg(colours.bg)
                .child(bar(38., 5., colours.fg))
                .child(div().h(px(1.)))
                .child(bar(64., 3., colours.secondary))
                .child(bar(70., 3., colours.secondary))
                .child(bar(46., 3., colours.secondary)),
        );

    let slot_id = match slot {
        ThemeSlot::Fixed => "theme",
        ThemeSlot::Light => "light-theme",
        ThemeSlot::Dark => "dark-theme",
        ThemeSlot::Terminal => "terminal-theme",
    };
    div()
        .id(ElementId::from((slot_id, index)))
        // One of a set: which is in force is its selected state.
        .role(Role::RadioButton)
        .aria_label(theme.name.clone())
        .aria_selected(chosen)
        .flex()
        .flex_col()
        .items_center()
        .gap(px(4.))
        .child(
            // The ring round the chosen theme is neutral.
            div()
                .p(px(2.))
                .rounded(px(11.))
                .border_2()
                .border_color(if chosen {
                    palette.fg
                } else {
                    palette.bg.opacity(0.)
                })
                .child(picture),
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(if chosen {
                    palette.fg
                } else {
                    palette.secondary
                })
                .when_chosen(chosen)
                .child(theme.name.clone()),
        )
        .on_click({
            let theme = theme.id.clone();
            move |_, window, cx| {
                window.dispatch_action(
                    Box::new(SetTheme {
                        slot,
                        theme: theme.clone(),
                    }),
                    cx,
                );
            }
        })
        .into_any_element()
}

/// One of the app's own icons, for a pane in the list at the left.
fn pane_icon(icon: Icon) -> gpui_kit::component::Icon {
    gpui_kit::component::Icon::empty().path(icon.path())
}

/// The accent the theme in use brings, then, past a hairline, the seven that can take
/// its place in every theme, as the theme in use shows them.
fn accent_row(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let swatch = |index: usize, accent: Option<Accent>| {
        let chosen = accent == model.accent;
        div()
            .id(("accent", index))
            .role(Role::RadioButton)
            .aria_label(accent_label(accent))
            .aria_selected(chosen)
            .p(px(2.))
            .rounded_full()
            .border_2()
            .border_color(if chosen {
                palette.fg
            } else {
                palette.bg.opacity(0.)
            })
            .child(div().size(px(SWATCH)).rounded_full().bg(
                accent.map_or(model.theme_accent, |accent| {
                    theme::solid(accent.colour(model.appearance))
                }),
            ))
            .tooltip(tip::plain(accent_label(accent)))
            .on_click(move |_, window, cx| {
                window.dispatch_action(Box::new(SetAccent { accent }), cx);
            })
    };
    let own = swatch(0, None);
    let others = Accent::ALL
        .into_iter()
        .enumerate()
        .map(|(index, accent)| swatch(index + 1, Some(accent)));
    let row = div()
        .flex()
        .items_center()
        .gap(px(6.))
        .child(own)
        .child(div().mx(px(4.)).w(px(1.)).h(px(18.)).bg(palette.hairline))
        .children(others)
        .child(
            div()
                .ml(px(8.))
                .text_size(px(12.))
                .text_color(palette.secondary)
                .child(accent_label(model.accent)),
        );
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(row)
        .child(caption(
            "The first is the theme’s own. Any other is used in every theme",
            palette,
        ))
        .into_any_element()
}

fn accent_label(accent: Option<Accent>) -> &'static str {
    accent.map_or("Theme default", Accent::label)
}

/// What the window itself is made of. One row per setting, so that the next one is
/// another row.
fn window_controls(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let solid = model.reduce_transparency;
    let at_default = model.glass_percent == GLASS_DEFAULT;
    let control = div()
        .flex()
        .items_center()
        .gap(px(10.))
        // Dimmed while macOS keeps the window solid: the setting is kept, not in use.
        .opacity(if solid { 0.5 } else { 1. })
        .child(
            div().w(px(SLIDER_WIDTH)).child(
                Slider::new(&model.glass)
                    .accessibility_label("Glass")
                    .disabled(solid),
            ),
        )
        .child(
            div()
                .w(px(36.))
                .flex()
                .justify_end()
                .text_size(px(12.5))
                .text_color(palette.secondary)
                .child(format!("{}%", model.glass_percent)),
        )
        .child(button(
            "reset-glass",
            "Reset",
            (!at_default && !solid).then(|| Box::new(ResetGlass) as Box<dyn Action>),
            palette,
        ));
    let explanation = if solid {
        "Reduce Transparency is on"
    } else {
        "100% is a solid window"
    };
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(setting_row("Glass", explanation, control, palette))
        .into_any_element()
}

/// The theme a web page or a PDF is exported in (the design document, section 11).
fn exports(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let switch = Switch::new("export-in-current-theme")
        .accessibility_label("Export in the current theme")
        .checked(model.export_in_current_theme)
        .color(palette.secondary)
        .on_click(|on, window, cx| {
            window.dispatch_action(Box::new(SetExportInCurrentTheme { on: *on }), cx);
        });
    setting_row(
        "Export in the current theme",
        "When this is off, a web page or a PDF is exported in Paper Light, whatever theme the app is in",
        switch,
        palette,
    )
    .into_any_element()
}

/// What the app does when it starts (the plan, sections 3.2 and 3.3).
fn start_up(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let reopen = Switch::new("reopen-last-note")
        .accessibility_label("Reopen the last note")
        .checked(model.reopen_last_note)
        .color(palette.secondary)
        .on_click(|on, window, cx| {
            window.dispatch_action(Box::new(SetReopenLastNote { on: *on }), cx);
        });
    // Opening at login is the system's to say: the switch shows its answer.
    let warning = palette.status(Status::Warning).mark;
    let (about, colour): (SharedString, _) = match (&model.login_problem, model.login) {
        (Some(problem), _) => (
            format!("macOS did not make the change: {problem}").into(),
            warning,
        ),
        (None, LoginItem::NeedsApproval) => (
            "macOS is waiting for you to allow this in System Settings → General → Login Items"
                .into(),
            warning,
        ),
        (None, LoginItem::NotInstalled) => (
            "Only the installed app can be opened at login".into(),
            palette.secondary,
        ),
        (None, LoginItem::Translocated) => (
            "macOS is running this copy from a temporary place. Move Russ.MD to your \
             Applications folder and open it from there to use this"
                .into(),
            warning,
        ),
        (None, LoginItem::Off | LoginItem::On) => (
            "Starts Russ.MD when you log in, so capture is ready from the start".into(),
            palette.secondary,
        ),
    };
    let at_login = Switch::new("open-at-login")
        .accessibility_label("Open at login")
        .checked(model.login.registered())
        .color(palette.secondary)
        .disabled(!model.login.can_change())
        .on_click(|on, window, cx| {
            window.dispatch_action(Box::new(SetLaunchAtLogin { on: *on }), cx);
        });
    let approve = (model.login == LoginItem::NeedsApproval).then(|| {
        button(
            "open-login-items",
            "Login Items…",
            Some(Box::new(OpenLoginItems)),
            palette,
        )
    });
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(labelled_row(
            "Open at login",
            caption(about, palette).text_color(colour),
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .children(approve)
                .child(at_login),
        ))
        .child(setting_row(
            "Reopen the last note",
            "When this is off, Russ.MD opens on today’s note, making it if there is none yet",
            reopen,
            palette,
        ))
        .into_any_element()
}

/// Earlier versions of notes: whether they are kept, for how long, and clearing them (the
/// plan, section 3.25).
/// Searching what the PDFs and pictures in the notes say (the plan, section 3.34).
fn search(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let switch = Switch::new("search-files")
        .accessibility_label("Search the text in PDFs and images")
        .checked(model.search_files)
        .color(palette.secondary)
        .on_click(|on, window, cx| {
            window.dispatch_action(Box::new(SetSearchFiles { on: *on }), cx);
        });
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(setting_row(
            "Search the text in PDFs and images",
            "Read on this Mac. Nothing is sent anywhere",
            switch,
            palette,
        ))
        .child(labelled_row(
            "Files read",
            caption(
                files_read(model.search_files, model.files.as_ref()),
                palette,
            ),
            div(),
        ))
        .into_any_element()
}

fn files_read(on: bool, files: Option<&Standing>) -> SharedString {
    match files {
        _ if !on => "None. The text that was kept has been deleted".into(),
        None => "".into(),
        Some(files) if files.files == 0 => "There are none in your notes".into(),
        Some(files) => format!(
            "{} of {}. Their text takes {} on this Mac",
            grouped(files.read),
            grouped(files.files),
            size_label(files.takes)
        )
        .into(),
    }
}

fn history(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let keep = Switch::new("keep-history")
        .accessibility_label("Keep earlier versions of notes")
        .checked(model.keep_history)
        .color(palette.secondary)
        .on_click(|on, window, cx| {
            window.dispatch_action(Box::new(SetKeepHistory { on: *on }), cx);
        });
    let kept_for = div()
        .flex()
        .flex_none()
        .p(px(2.))
        .rounded(px(8.))
        .bg(palette.field)
        .children(KeptFor::ALL.into_iter().map(|kept| {
            segment_shape(kept.label(), kept == model.history_kept_for, palette).on_click(
                move |_, window, cx| {
                    window.dispatch_action(Box::new(SetHistoryKeptFor { kept }), cx);
                },
            )
        }));
    let (space, any) = match model.history_size {
        None => ("".into(), false),
        Some(0) => ("There are none on this Mac".into(), false),
        Some(size) => (format!("They take {} on this Mac", size_label(size)), true),
    };
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(setting_row(
            "Keep earlier versions of notes",
            "Copies of a note from before each change, on this Mac only. Note info shows them \
             under History",
            keep,
            palette,
        ))
        .child(setting_row(
            "Keep them for",
            "After a week, the last of each day",
            kept_for,
            palette,
        ))
        .child(labelled_row(
            "Space used",
            caption(space, palette),
            button(
                "clear-history",
                "Clear History…",
                any.then(|| Box::new(ClearHistory) as Box<dyn Action>),
                palette,
            ),
        ))
        .into_any_element()
}

/// Looking for and taking updates (the plan, section 10).
fn updates_group(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let updates = &model.updates;
    let warning = palette.status(Status::Warning).mark;
    let can_check = updates.install.can_check();
    let homebrew = matches!(updates.install, Install::Homebrew(_));

    let about_automatic: SharedString = match &updates.install {
        Install::NotInstalled => "Only the installed app looks for updates".into(),
        Install::Translocated => "macOS is running this copy from a temporary place. Move \
                                  Russ.MD to your Applications folder and open it from there \
                                  to update it"
            .into(),
        Install::Direct(_) | Install::Homebrew(_) => {
            "Looks for a new release when Russ.MD opens and once a day after that".into()
        }
    };
    let automatic = Switch::new("check-for-updates")
        .accessibility_label("Check for updates automatically")
        .checked(updates.automatic && can_check)
        .color(palette.secondary)
        .disabled(!can_check)
        .on_click(|on, window, cx| {
            window.dispatch_action(Box::new(SetCheckForUpdates { on: *on }), cx);
        });

    let (status, colour): (String, _) = match &updates.phase {
        Phase::Idle => (
            "Not looked for since Russ.MD opened".into(),
            palette.secondary,
        ),
        Phase::Checking => ("Looking for a new release…".into(), palette.secondary),
        Phase::Latest => ("This is the latest version".into(), palette.secondary),
        Phase::Available(release) => (
            format!("Russ.MD {} is available", release.version),
            palette.fg,
        ),
        Phase::Downloading {
            release,
            received,
            total,
        } => (
            format!(
                "Downloading Russ.MD {}: {}",
                release.version,
                crate::update_notices::progress(*received, *total)
            ),
            palette.secondary,
        ),
        Phase::Installing(release) => (
            format!(
                "Checking Russ.MD {} and putting it in place…",
                release.version
            ),
            palette.secondary,
        ),
        Phase::Ready(release) => (
            format!(
                "Russ.MD {} is installed. Restart to start using it",
                release.version
            ),
            palette.fg,
        ),
        Phase::Failed { problem, .. } => {
            let mut characters = problem.chars();
            let problem: String = match characters.next() {
                Some(first) => first.to_uppercase().chain(characters).collect(),
                None => String::new(),
            };
            (problem, warning)
        }
    };
    let status = if homebrew {
        format!("{status}. Homebrew installed this copy, so it is updated with {UPGRADE_COMMAND}")
    } else {
        status
    };

    let busy = updates.phase.busy();
    let primary = match (&updates.phase, homebrew) {
        (Phase::Available(_), true) => Some(button(
            "copy-upgrade-command",
            "Copy Command",
            Some(Box::new(CopyUpgradeCommand)),
            palette,
        )),
        (Phase::Available(_), false) => Some(button(
            "install-update",
            "Install Update",
            Some(Box::new(InstallUpdate)),
            palette,
        )),
        (
            Phase::Failed {
                release: Some(_), ..
            },
            false,
        ) => Some(button(
            "install-update",
            "Try Again",
            Some(Box::new(InstallUpdate)),
            palette,
        )),
        (Phase::Ready(_), _) => Some(button(
            "restart-to-update",
            "Restart",
            Some(Box::new(RestartToUpdate)),
            palette,
        )),
        _ => None,
    };
    let notes = matches!(updates.phase, Phase::Available(_) | Phase::Ready(_)).then(|| {
        button(
            "release-notes",
            "Release Notes",
            Some(Box::new(OpenReleasePage)),
            palette,
        )
    });
    let check_now = button(
        "check-for-updates-now",
        "Check Now",
        (can_check && !busy).then(|| Box::new(CheckForUpdates) as Box<dyn Action>),
        palette,
    );

    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(labelled_row(
            "Check for updates automatically",
            caption(about_automatic, palette),
            automatic,
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(div().child(format!("Russ.MD {}", updates.current)))
                .child(caption(status, palette).text_color(colour))
                .child(
                    div()
                        .mt(px(8.))
                        .flex()
                        .flex_wrap()
                        .gap(px(8.))
                        .children(primary)
                        .children(notes)
                        .child(check_now),
                ),
        )
        .into_any_element()
}

/// The folder the daily notes are in (the plan, section 3.2).
fn daily_notes(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let warning = palette.status(Status::Warning).mark;
    let (about, colour): (SharedString, _) = match &model.daily_refused {
        Some(refused) => (refused.clone(), warning),
        None => (
            format!(
                "Daily notes are read from this folder and made in it: today’s is {}. \
                 A new name does not rename or move the notes that are already there",
                model.daily_today
            )
            .into(),
            palette.secondary,
        ),
    };
    labelled_row(
        "Folder name",
        caption(about, palette).text_color(colour),
        name_field(&model.daily_input, palette),
    )
    .into_any_element()
}

/// How the Links page shows what is saved (the plan, section 3.31).
fn links_page(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let switch = |segments: Vec<AnyElement>| {
        div()
            .flex()
            .flex_none()
            .p(px(2.))
            .rounded(px(8.))
            .bg(palette.field)
            .children(segments)
    };
    let places = Collections::ALL.map(|at| {
        segment_shape(at.label(), at == model.collections, palette)
            .on_click(move |_, window, cx| {
                window.dispatch_action(Box::new(SetCollections { at }), cx);
            })
            .into_any_element()
    });
    let views = [("Cards", false), ("List", true)].map(|(label, on)| {
        segment_shape(label, on == model.links_as_list, palette)
            .on_click(move |_, window, cx| {
                window.dispatch_action(Box::new(SetLinksAsList { on }), cx);
            })
            .into_any_element()
    });
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(setting_row(
            "Collections",
            match model.collections {
                Collections::Top => "Above the links. The sidebar keeps Folders",
                Collections::Sidebar => "In place of Folders, while Links is on show",
            },
            switch(places.into()),
            palette,
        ))
        .child(setting_row(
            "Show links as",
            "The two buttons at the top of the page choose this as well",
            switch(views.into()),
            palette,
        ))
        .into_any_element()
}

/// The ways of saving a link from another app.
fn links_saving(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let shortcut = model
        .hotkeys
        .iter()
        .find(|row| row.hotkey == Hotkey::Link)
        .and_then(|row| row.keys.clone());
    let keep_text = Switch::new("keep-page-text")
        .accessibility_label("Save the page’s text")
        .checked(model.links_keep_text)
        .color(palette.secondary)
        .on_click(|on, window, cx| {
            window.dispatch_action(Box::new(SetKeepPageText { on: *on }), cx);
        });
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(setting_row(
            "Save the page’s text",
            "As markdown in the link’s file, to read here. When this is off, it is saved the first time you read the page",
            keep_text,
            palette,
        ))
        .child(setting_row(
            "From a browser",
            "A bookmark that sends the page you are on",
            button(
                "show-bookmark",
                "Save from Your Browser…",
                Some(Box::new(ShowBookmark)),
                palette,
            ),
            palette,
        ))
        .child(setting_row(
            "From another app",
            "The bookmarks a browser or Raindrop exports, as HTML or CSV",
            button(
                "import-links",
                "Import Links…",
                Some(Box::new(ImportLinks)),
                palette,
            ),
            palette,
        ))
        .child(setting_row(
            "From any app",
            "Opens a box with the address you copied. Change it in Shortcuts",
            div()
                .text_size(px(13.))
                .text_color(palette.secondary)
                .child(shortcut.unwrap_or_else(|| "Off".into())),
            palette,
        ))
        .into_any_element()
}

/// The folder saved links are in. A new name moves nothing, and that is said before one is
/// typed.
fn links_kept(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let (about, colour): (SharedString, _) = match &model.links_refused {
        Some(refused) => (refused.clone(), palette.status(Status::Warning).mark),
        None => {
            let kept = match model.links_count {
                0 => "Each link is a file in this folder, inside the notes folder.".to_owned(),
                1 => "The 1 link you have saved is a file in this folder.".to_owned(),
                many => format!("The {many} links you have saved are files in this folder."),
            };
            (
                format!(
                    "{kept} A new name does not rename the folder or move them: links left \
                     in the old folder become ordinary notes"
                )
                .into(),
                palette.secondary,
            )
        }
    };
    labelled_row(
        "Folder name",
        caption(about, palette).text_color(colour),
        name_field(&model.links_input, palette),
    )
    .into_any_element()
}

// ----- Templates (the plan, section 3.32) ------------------------------------------------

/// The templates there are, as small pages. Each opens to be changed, and the last makes
/// another.
fn templates_list(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let cards = model.templates.iter().enumerate().map(|(at, template)| {
        let note = template.rel.clone();
        let picture = model.template_pictures.get(&note);
        let page = small_page(picture.map_or(&[], Vec::as_slice), palette);
        let daily = model.daily_template.as_ref() == Some(&note);
        template_card(("template", at), page, &template.name, palette)
            .role(Role::Link)
            .aria_label(format!("Open the template {}", template.name))
            .children(daily.then(|| caption("For daily notes", palette)))
            .on_click(move |_, window, cx| {
                window.dispatch_action(Box::new(ShowNote { note: note.clone() }), cx);
            })
            .into_any_element()
    });
    let blank = div()
        .w(px(PAGE_WIDTH))
        .h(px(PAGE_HEIGHT))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(7.))
        .border_1()
        .border_dashed()
        .border_color(palette.muted.opacity(0.6))
        .child(svg_icon(Icon::Plus, 18., palette.secondary));
    let new = model.folder.is_some().then(|| {
        template_card("new-template", blank, "New Template", palette)
            .role(Role::Button)
            .aria_label("New Template")
            .on_click(|_, window, cx| window.dispatch_action(Box::new(NewTemplate), cx))
            .into_any_element()
    });
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(caption(
            "A new note can start as a copy of one of these: File → New from Template",
            palette,
        ))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(14.))
                .children(cards)
                .children(new),
        )
        .into_any_element()
}

/// The templates the app has ready that the user does not have, until they have a few.
fn templates_ready(model: &Model) -> Option<AnyElement> {
    let palette = &model.palette;
    if model.templates.len() > template::STARTERS.len() || model.folder.is_none() {
        return None;
    }
    let cards: Vec<AnyElement> = template::STARTERS
        .iter()
        .filter(|(name, _)| !model.templates.iter().any(|had| had.name == *name))
        .map(|(name, text)| {
            let page = small_page(&template::picture(text, model.now, PAGE_LINES), palette);
            let add = AddStarterTemplate {
                name: (*name).into(),
            };
            template_card(*name, page, name, palette)
                .role(Role::Button)
                .aria_label(format!("Add the template {name}"))
                .tooltip(tip::plain("Add to your templates"))
                .on_click(move |_, window, cx| {
                    window.dispatch_action(add.boxed_clone(), cx);
                })
                .into_any_element()
        })
        .collect();
    (!cards.is_empty()).then(|| {
        div()
            .flex()
            .flex_wrap()
            .gap(px(14.))
            .children(cards)
            .into_any_element()
    })
}

/// A page with a name under it.
fn template_card(
    id: impl Into<ElementId>,
    page: Div,
    name: &str,
    palette: &Palette,
) -> Stateful<Div> {
    let hover = palette.hover;
    div()
        .id(id)
        .w(px(PAGE_WIDTH + 12.))
        .p(px(6.))
        .m(px(-6.))
        .rounded(px(10.))
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .flex()
        .flex_col()
        .child(page)
        .child(
            div()
                .mt(px(8.))
                .truncate()
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .child(name.to_owned()),
        )
}

/// A template drawn small, as a sheet of paper with the start of what it says.
fn small_page(parts: &[(Part, String)], palette: &Palette) -> Div {
    let lines = parts.iter().enumerate().map(|(at, (part, words))| {
        let line = div()
            .flex_none()
            .truncate()
            .line_height(relative(1.3))
            .child(words.clone());
        let mark = |mark: Div| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(4.))
                .h(px(9.))
                .child(mark.flex_none())
                .child(if words.is_empty() {
                    // Where something is to be written.
                    div()
                        .w(px(44.))
                        .h(px(2.))
                        .rounded(px(1.))
                        .bg(palette.hairline)
                } else {
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(7.))
                        .text_color(palette.secondary)
                        .child(words.clone())
                })
        };
        match part {
            Part::Title => line
                .font_family(SANS)
                .font_weight(FontWeight::BOLD)
                .text_size(px(11.)),
            Part::Heading => line
                .when(at > 0, |line| line.mt(px(3.)))
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(7.5)),
            Part::Text => line.text_size(px(7.)).text_color(palette.secondary),
            Part::Task => mark(
                div()
                    .size(px(6.))
                    .rounded(px(1.5))
                    .border_1()
                    .border_color(palette.muted),
            ),
            Part::Bullet => mark(div().size(px(2.5)).rounded(px(1.5)).bg(palette.muted)),
        }
    });
    div()
        .w(px(PAGE_WIDTH))
        .h(px(PAGE_HEIGHT))
        .overflow_hidden()
        .flex()
        .flex_col()
        .gap(px(2.))
        .p(px(10.))
        .rounded(px(7.))
        .bg(palette.bg)
        .shadow(palette.paper_shadow())
        .text_color(palette.fg)
        .children(lines)
}

/// Which template new daily notes begin from.
fn templates_daily(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let own = format!("{}’s own", russmd_core::APP_NAME);
    let folder = PathBuf::from(&model.templates_folder);
    let (label, about) = match &model.daily_template {
        None => (
            own.clone(),
            "The date, then a Todo section. The notes you have stay as they are".to_owned(),
        ),
        Some(chosen) => {
            let found = model.templates.iter().find(|had| had.rel == *chosen);
            match found {
                Some(found) => (
                    found.name.clone(),
                    "The notes you have stay as they are".to_owned(),
                ),
                None => (
                    note_name(chosen.strip_prefix(&folder).unwrap_or(chosen)),
                    format!("This template is not there now, so a new daily note is {own}"),
                ),
            }
        }
    };
    let chosen = model.daily_template.clone();
    let templates = model.templates.clone();
    let can_make = model.folder.is_some();
    let choose = button_labelled("daily-template", label.clone().into(), None, palette)
        .aria_label(format!("New daily notes start as: {label}"))
        .text_color(palette.fg)
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(6.))
        .child(svg_icon(Icon::ChevronDown, 10., palette.secondary))
        .on_click(move |event, window, cx| {
            let choice = |name: String, template: Option<PathBuf>, on: bool| {
                Entry::ticked(name, on, SetDailyTemplate { template })
            };
            let mut entries = vec![
                choice(own.clone(), None, chosen.is_none()),
                Entry::Separator,
            ];
            entries.extend(templates.iter().map(|had| {
                let within = had.rel.strip_prefix(&folder).ok().map(Path::to_path_buf);
                choice(had.name.clone(), within, chosen.as_ref() == Some(&had.rel))
            }));
            if can_make {
                entries.push(Entry::Separator);
                entries.push(Entry::item(
                    format!("New Template from {own}"),
                    MakeDailyTemplate,
                ));
            }
            menus::show(entries, event.position(), window, cx);
        });
    labelled_row("New daily notes start as", caption(about, palette), choose).into_any_element()
}

/// The words a template can have in it, each with what it would be now. A click copies one.
fn templates_words(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let words =
        template::WORDS.map(|word| copied_word(word, template::example(word, model.now), palette));
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(caption(
            "Write any of these in a template. Click one to copy it",
            palette,
        ))
        .child(div().flex().flex_wrap().mx(px(-6.)).children(words))
        .into_any_element()
}

/// A word that can be written, with what it does under it. A click copies it.
fn copied_word(word: &'static str, about: String, palette: &Palette) -> Stateful<Div> {
    let hover = palette.hover;
    div()
        .id(word)
        .role(Role::Button)
        .aria_label(format!("Copy {word}: {about}"))
        .tooltip(tip::plain("Copy"))
        .w(relative(0.5))
        .px(px(6.))
        .py(px(4.))
        .rounded(px(7.))
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .flex()
        .flex_col()
        .items_start()
        .gap(px(3.))
        .child(
            div()
                .px(px(5.))
                .rounded(px(4.))
                .bg(palette.bg)
                .font_family(MONO)
                .text_size(px(11.5))
                .child(word),
        )
        .child(caption(about, palette).pl(px(5.)))
        .on_click(move |_, _, cx| copy_word(word, cx))
}

fn copy_word(word: &str, cx: &mut App) {
    if cfg!(feature = "driver") && std::env::var_os("RUSSMD_DRIVER_KEEP_CLIPBOARD").is_some() {
        eprintln!("russmd: copied: {word}");
    } else {
        cx.write_to_clipboard(ClipboardItem::new_string(word.to_owned()));
    }
}

/// The folder templates are in.
fn templates_kept(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let (about, colour): (SharedString, _) = match &model.templates_refused {
        Some(refused) => (refused.clone(), palette.status(Status::Warning).mark),
        None => (
            "Every note in this folder is a template. A new name here moves nothing".into(),
            palette.secondary,
        ),
    };
    labelled_row(
        "Folder name",
        caption(about, palette).text_color(colour),
        name_field(&model.templates_input, palette),
    )
    .into_any_element()
}

/// The field a folder's name is typed in.
fn name_field(input: &Entity<InputState>, palette: &Palette) -> Div {
    div()
        .w(px(NAME_WIDTH))
        .h(px(26.))
        .px(px(8.))
        .flex()
        .items_center()
        .rounded(px(6.))
        .bg(palette.field)
        .child(
            Input::new(input)
                .aria_label("Folder name")
                .appearance(false)
                .bordered(false)
                .px_0()
                .py_0()
                .h_5()
                .text_size(px(13.)),
        )
}

/// How a note's text is set: its family, its size and the width of its column (the plan,
/// sections 3.12 and 4; the design document, section 6.1).
fn note_text(model: &Model) -> AnyElement {
    let palette = &model.palette;
    // The three families, as a row of segments with the one in force raised.
    let font = div()
        .flex()
        .flex_none()
        .p(px(2.))
        .rounded(px(8.))
        .bg(palette.field)
        .children(NoteFont::ALL.into_iter().map(|font| {
            segment_shape(font.label(), font == model.note_font, palette).on_click(
                move |_, window, cx| {
                    window.dispatch_action(Box::new(SetNoteFont { font }), cx);
                },
            )
        }));
    let slider = |state: &Entity<SliderState>,
                  name: &'static str,
                  value: String,
                  reset: Option<Box<dyn Action>>,
                  id| {
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(
                div()
                    .w(px(SLIDER_WIDTH))
                    .child(Slider::new(state).accessibility_label(name)),
            )
            .child(
                div()
                    .w(px(44.))
                    .flex()
                    .justify_end()
                    .text_size(px(12.5))
                    .text_color(palette.secondary)
                    .child(value),
            )
            .child(button(id, "Reset", reset, palette))
    };
    let size = slider(
        &model.text_size_slider,
        "Size",
        format!("{} pt", model.text_size),
        (model.text_size != TEXT_SIZE_DEFAULT).then(|| Box::new(ResetTextSize) as Box<dyn Action>),
        "reset-text-size",
    );
    let width = slider(
        &model.line_width_slider,
        "Line width",
        format!("{} pt", model.line_width),
        (model.line_width != LINE_WIDTH_DEFAULT)
            .then(|| Box::new(ResetLineWidth) as Box<dyn Action>),
        "reset-line-width",
    );
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(setting_row(
            "Font",
            "For Inline and Read. Headings use the system font and code uses monospace",
            font,
            palette,
        ))
        .child(setting_row(
            "Size",
            "Of the body in the read view. Everything else in a note keeps its proportion",
            size,
            palette,
        ))
        .child(setting_row(
            "Use full width",
            "Fill the available space in Inline and Read",
            Switch::new("full-width")
                .accessibility_label("Use full width")
                .checked(model.full_width)
                .color(palette.secondary)
                .on_click(|_, window, cx| {
                    window.dispatch_action(Box::new(ToggleFullWidth), cx);
                }),
            palette,
        ))
        .children((!model.full_width).then(|| {
            setting_row(
                "Line width",
                "The widest the note’s column grows in a wide window",
                width,
                palette,
            )
        }))
        .into_any_element()
}

fn source_settings(model: &Model) -> AnyElement {
    use crate::actions::SetSource;
    use russmd_core::settings::SourceSettings;
    let s = model.source;
    let p = &model.palette;
    let choices = |items: Vec<(&'static str, SourceSettings)>| {
        div()
            .flex()
            .flex_none()
            .p(px(2.))
            .rounded(px(8.))
            .bg(p.field)
            .children(items.into_iter().map(|(label, value)| {
                segment_shape(label, value == s, p).on_click(move |_, window, cx| {
                    window.dispatch_action(Box::new(SetSource(value)), cx)
                })
            }))
    };
    let toggle = |label: &'static str, checked: bool, change: fn(&mut SourceSettings, bool)| {
        Switch::new(label)
            .accessibility_label(label)
            .checked(checked)
            .color(p.secondary)
            .on_click(move |on, window, cx| {
                let mut next = s;
                change(&mut next, *on);
                window.dispatch_action(Box::new(SetSource(next)), cx)
            })
    };
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(setting_row(
            "Font",
            "For Markdown source only",
            choices(vec![
                ("SF Mono", SourceSettings { menlo: false, ..s }),
                ("Menlo", SourceSettings { menlo: true, ..s }),
            ]),
            p,
        ))
        .child(setting_row(
            "Size",
            "In points",
            choices(
                [("12", 12), ("14", 14), ("16", 16), ("18", 18)]
                    .map(|(label, size)| (label, SourceSettings { size, ..s }))
                    .to_vec(),
            ),
            p,
        ))
        .child(setting_row(
            "Appearance",
            "Use the window theme or a Pro theme",
            choices(
                [
                    ("Window", None),
                    ("Light", Some(false)),
                    ("Dark", Some(true)),
                ]
                .map(|(label, dark)| (label, SourceSettings { dark, ..s }))
                .to_vec(),
            ),
            p,
        ))
        .child(setting_row(
            "Line numbers",
            "Count each wrapped line once",
            toggle("Line numbers", s.line_numbers, |s, v| s.line_numbers = v),
            p,
        ))
        .child(setting_row(
            "Cursor position",
            "Show the line and column below the text",
            toggle("Cursor position", s.status, |s, v| s.status = v),
            p,
        ))
        .into_any_element()
}

/// Spell checking in the note editor (the plan, section 3.11).
fn spelling(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let switch = Switch::new("spell-check")
        .accessibility_label("Check spelling while typing")
        .checked(model.spell_check)
        .color(palette.secondary)
        .on_click(|on, window, cx| {
            window.dispatch_action(Box::new(SetSpellChecking { on: *on }), cx);
        });
    setting_row(
        "Check spelling while typing",
        "Uses the macOS spelling checker and its languages. Code, links and front matter are not checked",
        switch,
        palette,
    )
    .into_any_element()
}

/// The icon in the menu bar (the plan, decision 27).
fn menu_bar(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let switch = Switch::new("menu-bar-icon")
        .accessibility_label("Show Russ.MD in the menu bar")
        .checked(model.menu_bar_icon)
        .color(palette.secondary)
        .on_click(|on, window, cx| {
            window.dispatch_action(Box::new(SetMenuBarIcon { on: *on }), cx);
        });
    setting_row(
        "Show Russ.MD in the menu bar",
        "A click opens a quick entry box. A right click shows a menu",
        switch,
        palette,
    )
    .into_any_element()
}

/// How the menu bar's quick entry box starts (the plan, decision 27): where it saves to,
/// and whether it opens what it saved. Either can be changed in the box for one entry.
fn quick_add(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let destinations = div()
        .flex()
        .flex_none()
        .p(px(2.))
        .rounded(px(8.))
        .bg(palette.field)
        .children(QuickEntryDestination::ALL.into_iter().map(|to| {
            segment_shape(to.label(), to == model.quick_entry_destination, palette).on_click(
                move |_, window, cx| {
                    window.dispatch_action(Box::new(SetDefaultQuickEntryDestination { to }), cx);
                },
            )
        }));
    let open_after = Switch::new("open-after-quick-entry")
        .accessibility_label("Open in Russ.MD after saving")
        .checked(model.open_after_quick_entry)
        .color(palette.secondary)
        .on_click(|on, window, cx| {
            window.dispatch_action(Box::new(SetOpenAfterQuickEntry { on: *on }), cx);
        });
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(setting_row(
            "Save to",
            "Where the box saves to when it opens",
            destinations,
            palette,
        ))
        .child(setting_row(
            "Open in Russ.MD after saving",
            "Whether the box starts with this ticked",
            open_after,
            palette,
        ))
        .into_any_element()
}

/// How long before its time a todo's reminder is, in words.
fn ahead_label(minutes: u16) -> String {
    match minutes {
        0 => "At its time".to_owned(),
        1 => "1 minute before".to_owned(),
        60 => "1 hour before".to_owned(),
        minutes => format!("{minutes} minutes before"),
    }
}

/// Whether todos that are due are said, and when the day's are.
fn todo_reminders(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let on = Switch::new("todo-reminders")
        .accessibility_label("Remind me of todos that are due")
        .checked(model.todo_reminders)
        .color(palette.secondary)
        .on_click(|on, window, cx| {
            window.dispatch_action(Box::new(SetTodoReminders { on: *on }), cx);
        });
    let now = model.reminder_time;
    let time = button_labelled("reminder-time", due::clock(now).into(), None, palette)
        .aria_label(format!("The day’s todos at {}", due::clock(now)))
        .text_color(palette.fg)
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(6.))
        .child(svg_icon(Icon::ChevronDown, 10., palette.secondary))
        .on_click(move |event, window, cx| {
            let mut times: Vec<due::Time> = (6..=12)
                .flat_map(|hour| [(hour, 0), (hour, 30)])
                .chain([(17, 0), (18, 0), (20, 0)])
                .collect();
            // One written in the settings file by hand is kept in the list.
            if !times.contains(&now) {
                times.push(now);
                times.sort_unstable();
            }
            let entries = times
                .into_iter()
                .map(|time| Entry::ticked(due::clock(time), time == now, SetReminderTime { time }))
                .collect();
            menus::show(entries, event.position(), window, cx);
        });
    let before = model.reminder_ahead;
    let ahead = button_labelled("reminder-ahead", ahead_label(before).into(), None, palette)
        .aria_label(format!("A todo with a time, {}", ahead_label(before)))
        .text_color(palette.fg)
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(6.))
        .child(svg_icon(Icon::ChevronDown, 10., palette.secondary))
        .on_click(move |event, window, cx| {
            let mut choices = remind::AHEAD.to_vec();
            if !choices.contains(&before) {
                choices.push(before);
                choices.sort_unstable();
            }
            let entries = choices
                .into_iter()
                .map(|minutes| {
                    let action = SetReminderAhead { minutes };
                    Entry::ticked(ahead_label(minutes), minutes == before, action)
                })
                .collect();
            menus::show(entries, event.position(), window, cx);
        });
    let try_one = button(
        "try-reminder",
        "Try It",
        Some(Box::new(TryReminder)),
        palette,
    );
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(setting_row(
            "Remind me of todos that are due",
            "In a notification, while the app is running. macOS asks once whether it may",
            on,
            palette,
        ))
        .children(model.todo_reminders.then(|| {
            setting_row(
                "The day’s todos at",
                "One reminder for everything due that day and overdue",
                time,
                palette,
            )
        }))
        .children(model.todo_reminders.then(|| {
            setting_row(
                "A todo with a time",
                "Has a reminder of its own, which can be put off for 10 minutes or an hour",
                ahead,
                palette,
            )
        }))
        .children(model.todo_reminders.then(|| {
            setting_row(
                "See a reminder",
                "If nothing appears, look in System Settings → Notifications",
                try_one,
                palette,
            )
        }))
        .into_any_element()
}

/// What can be written in a todo to say when it is due. A click copies one.
fn todo_words(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let words = [
        ("due:friday", "The day it is due"),
        ("at:15:30", "A time, with a reminder then"),
        ("every:week", "Again each time it is done"),
        ("every:2-months", "And so on, for days to years"),
    ];
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(caption(
            "Write these at the end of a todo. Click one to copy it",
            palette,
        ))
        .child(
            div()
                .flex()
                .flex_wrap()
                .mx(px(-6.))
                .children(words.map(|(word, about)| copied_word(word, about.to_owned(), palette))),
        )
        .into_any_element()
}

/// The notes folder: where it is, what it holds, and the way to change it.
/// What each system-wide shortcut is for, under its name.
fn hotkey_purpose(hotkey: Hotkey) -> &'static str {
    match hotkey {
        Hotkey::Capture => "Opens the capture panel over any app",
        Hotkey::Today => "Brings up today’s note, ready to type",
        Hotkey::Todo => "Opens a box that adds a todo to today’s note",
        Hotkey::Link => "Opens a box with the address you copied, over any app",
    }
}

/// The Shortcuts pane: the system-wide shortcuts, each with the keys it has. A click
/// on the keys waits for new ones.
fn shortcuts(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let warning = palette.status(Status::Warning).mark;
    let mut rows = div().flex().flex_col().gap(px(14.));
    for (index, row) in model.hotkeys.iter().enumerate() {
        let hotkey = row.hotkey;
        // What is wrong comes first: the keys just refused, then a shortcut the system
        // would not give.
        let (note, colour) = if let Some(refused) = &row.refused {
            (refused.clone(), warning)
        } else if row.recording {
            (
                "Press the new shortcut. ⌫ turns it off, esc cancels".into(),
                palette.secondary,
            )
        } else if let Some(problem) = row.problem.clone().filter(|_| row.keys.is_some()) {
            (problem, warning)
        } else {
            (hotkey_purpose(hotkey).into(), palette.secondary)
        };
        let keys: SharedString = if row.recording {
            "Press keys…".into()
        } else {
            row.keys.clone().unwrap_or_else(|| "Off".into())
        };
        let recorder = div()
            .id(("hotkey", index))
            .role(Role::Button)
            .aria_label(format!("{}, shortcut", hotkey.label()))
            .aria_value(keys.clone())
            .flex_none()
            .h(px(26.))
            .w(px(104.))
            .flex()
            .items_center()
            .justify_center()
            // Always there, so that the keys do not move when the ring is drawn.
            .border_1()
            .rounded(px(6.))
            .text_size(px(12.5))
            .font_weight(FontWeight::MEDIUM)
            .child(keys)
            .on_click(move |_, window, cx| {
                window.dispatch_action(Box::new(RecordHotkey { hotkey }), cx);
            });
        let recorder = if row.recording {
            recorder
                .bg(palette.selection)
                .text_color(palette.secondary)
                .border_color(palette.focus_ring)
        } else {
            recorder
                .bg(palette.field)
                .border_color(palette.field.opacity(0.))
                .text_color(if row.keys.is_some() {
                    palette.fg
                } else {
                    palette.muted
                })
                .hover(|style| style.bg(palette.selection))
                .active(|style| style.bg(palette.pressed))
        };
        let reset = (!row.is_default).then(|| Box::new(ResetHotkey { hotkey }) as Box<dyn Action>);
        rows = rows.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(16.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(div().child(hotkey.label()))
                        .child(caption(note, palette).text_color(colour)),
                )
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(recorder)
                        .child(button(("hotkey-reset", index), "Reset", reset, palette)),
                ),
        );
    }
    if !model.hotkeys_in_use {
        rows = rows.child(caption(
            "This run of the app is not using the system-wide shortcuts.",
            palette,
        ));
    }
    rows.into_any_element()
}

fn folder(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let mut pane = div().flex().flex_col().gap(px(10.));
    match &model.folder {
        Some(folder) => {
            let holds = match model.counts {
                Some((notes, folders)) => format!(
                    "{} in {}",
                    counted(notes, "note", "notes"),
                    counted(folders, "folder", "folders")
                ),
                None => "Counting…".to_owned(),
            };
            pane = pane.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(path_text("notes-folder-path", folder))
                    .child(caption(holds, palette)),
            );
            pane = pane.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(button(
                        "reveal-notes-folder",
                        "Reveal in Finder",
                        Some(Box::new(RevealInFinder {
                            path: folder.clone(),
                        })),
                        palette,
                    ))
                    .child(button(
                        "change-notes-folder",
                        if model.choosing {
                            "Cancel"
                        } else {
                            "Change…"
                        },
                        Some(Box::new(ChangeNotesFolder)),
                        palette,
                    )),
            );
        }
        None => {
            pane = pane.child(caption("No folder has been chosen yet", palette));
        }
    }
    pane = pane.child(caption(
        "Changing the folder never moves or copies notes. \
         The notes in the old folder stay where they are.",
        palette,
    ));
    if model.choosing || model.folder.is_none() {
        pane = pane.child(folder_choice::rows(
            model.locations.as_deref(),
            &model.home,
            palette,
        ));
    }
    if let Some(problem) = &model.problem {
        pane = pane.child(
            div()
                .text_size(px(12.))
                .line_height(relative(1.45))
                .child(problem.clone()),
        );
    }
    pane.into_any_element()
}

/// Where the app keeps what is its own.
fn own_files(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let row = |id: &'static str, label: &'static str, folder: &Path| {
        let exists = model.existing.iter().any(|existing| existing == folder);
        div()
            .flex()
            .items_start()
            .gap(px(12.))
            .child(
                div()
                    .w(px(56.))
                    .flex_none()
                    .text_color(palette.secondary)
                    .child(label),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(path_text(id, folder))
                    .children((!exists).then(|| caption("Not created yet", palette))),
            )
            .child(button(
                (id, 1usize),
                "Reveal in Finder",
                exists.then(|| {
                    Box::new(RevealInFinder {
                        path: folder.to_path_buf(),
                    }) as Box<dyn Action>
                }),
                palette,
            ))
    };
    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(row("settings-path", "Settings", &model.data_dir))
        .child(row("cache-path", "Cache", &model.cache_dir))
        .child(caption(
            format!(
                "Nothing of {}’s is stored in the notes folder.",
                russmd_core::APP_NAME
            ),
            palette,
        ))
        .into_any_element()
}

// ----- Terminal (the plan, section 3.30) -------------------------------------------------

/// Whether a terminal finds the command, a button that sees to it, and what to type.
fn terminal_command(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let terminal = &model.terminal;
    let warning = palette.status(Status::Warning).mark;
    let quiet = palette.secondary;
    let install = || Some(Box::new(InstallCommand) as Box<dyn Action>);
    let mut button_shown = None;
    let (about, colour): (SharedString, _) = match &terminal.command {
        Found::Link(Link::Missing) => {
            button_shown = Some(("Install…", install()));
            (
                "Puts the command in /usr/local/bin, where every terminal looks. macOS asks \
                 for your password"
                    .into(),
                quiet,
            )
        }
        Found::Link(Link::Here) => {
            let remove = Box::new(RemoveCommand) as Box<dyn Action>;
            button_shown = Some(("Remove…", Some(remove)));
            (
                "Installed in /usr/local/bin. It is kept up to date with the app".into(),
                quiet,
            )
        }
        Found::Link(Link::Homebrew) => (
            "Installed by Homebrew, which keeps it up to date with the app".into(),
            quiet,
        ),
        Found::Link(Link::Taken(at)) => {
            button_shown = Some(("Install…", None));
            (
                format!(
                    "There is something else called russmd at {}. Move it away to install \
                     this one",
                    at.display()
                )
                .into(),
                warning,
            )
        }
        Found::NotInstalled => {
            button_shown = Some(("Install…", None));
            (
                "Only the installed app can install the command".into(),
                quiet,
            )
        }
        Found::Translocated => {
            button_shown = Some(("Install…", None));
            (
                "macOS is running this copy from a temporary place. Move Russ.MD to your \
                 Applications folder and open it from there to use this"
                    .into(),
                warning,
            )
        }
    };
    let (about, colour) = match &terminal.problem {
        Some(problem) => (format!("Nothing was changed: {problem}").into(), warning),
        None => (about, colour),
    };
    let control = button_shown.map(|(label, action)| {
        // While macOS asks for the password there is nothing more to press.
        let action = action.filter(|_| !terminal.changing);
        button("terminal-command", label, action, palette)
    });
    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(labelled_row(
            "Use your notes from a terminal",
            caption(about, palette).text_color(colour),
            div().children(control),
        ))
        .child(code_box(
            "terminal-examples",
            "russmd                          your notes, todos and links\n\
             russmd add Spoke to Dana        an entry in today’s note\n\
             russmd todo Call the plumber    a todo for today\n\
             russmd --help                   everything it can do",
            palette,
        ))
        .into_any_element()
}

/// Which columns the terminal version opens with.
fn terminal_columns(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let sidebar = Switch::new("terminal-sidebar")
        .accessibility_label("Show the sidebar in the terminal")
        .checked(model.terminal.sidebar)
        .color(palette.secondary)
        .on_click(|on, window, cx| {
            window.dispatch_action(Box::new(SetTerminalSidebar { on: *on }), cx);
        });
    let list = Switch::new("terminal-list")
        .accessibility_label("Show the list in the terminal")
        .checked(model.terminal.list)
        .color(palette.secondary)
        .on_click(|on, window, cx| {
            window.dispatch_action(Box::new(SetTerminalList { on: *on }), cx);
        });
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(setting_row(
            "Show the sidebar",
            "Press b in the terminal to show or hide it for now",
            sidebar,
            palette,
        ))
        .child(setting_row(
            "Show the list",
            "Press v to show or hide it for now, and z for the note alone",
            list,
            palette,
        ))
        .into_any_element()
}

/// The theme of the terminal version: the app's, or one of its own.
fn terminal_theme(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let follows = model.terminal.follows_app;
    let switch = Switch::new("terminal-follows-app")
        .accessibility_label("Use the app’s theme")
        .checked(follows)
        .color(palette.secondary)
        .on_click(|on, window, cx| {
            window.dispatch_action(Box::new(SetTerminalFollowsApp { on: *on }), cx);
        });
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(setting_row(
            "Use the app’s theme",
            "When this is off, the terminal has a theme of its own",
            switch,
            palette,
        ))
        .children(
            (!follows).then(|| previews(model, ThemeSlot::Terminal, &model.terminal.theme, None)),
        )
        .child(caption(
            "This is for what russmd opens on its own. Commands such as russmd todos print \
             in your terminal’s own colours.",
            palette,
        ))
        .into_any_element()
}

// ----- AI access (the plan, section 3.10) ------------------------------------------------

/// The switch, and what turning it on means.
fn ai_switch(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let switch = Switch::new("ai-access")
        .accessibility_label("Let AI assistants use your notes")
        .checked(model.ai.on)
        .color(palette.secondary)
        .on_click(|on, window, cx| {
            window.dispatch_action(Box::new(SetAiAccess { on: *on }), cx);
        });
    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(setting_row(
            "Let AI assistants use your notes",
            "Off until you turn it on. While it is off an assistant is offered nothing",
            switch,
            palette,
        ))
        .child(caption(
            format!(
                "Anything an assistant reads from your notes is sent to that assistant’s \
                 provider. {} itself sends it nowhere else.",
                russmd_core::APP_NAME
            ),
            palette,
        ))
        // The plan, section 3.30: the command acts as the user, and has no such limits.
        .child(caption(
            "The limits below are for what an assistant does through this access. One that \
             can run commands on this Mac could read the files directly, or use the russmd \
             command, as you can.",
            palette,
        ))
        .into_any_element()
}

/// The three levels, one of which is chosen.
fn ai_level(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let mut rows = div().flex().flex_col().gap(px(12.));
    for (index, level) in AccessLevel::ALL.into_iter().enumerate() {
        let chosen = model.ai.level == level;
        // A ring with a dot in it when chosen, in the neutral colours of the switch.
        let mark = div()
            .flex_none()
            .mt(px(2.))
            .size(px(14.))
            .rounded_full()
            .border_1()
            .border_color(if chosen {
                palette.secondary
            } else {
                palette.muted
            })
            .flex()
            .items_center()
            .justify_center()
            .children(chosen.then(|| div().size(px(6.)).rounded_full().bg(palette.secondary)));
        rows = rows.child(
            div()
                .id(("ai-level", index))
                .role(Role::RadioButton)
                .aria_label(level.label())
                .aria_description(level.explanation())
                .aria_selected(chosen)
                .flex()
                .items_start()
                .gap(px(10.))
                .child(mark)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(div().child(level.label()).when_chosen(chosen))
                        .child(caption(level.explanation(), palette)),
                )
                .on_click(move |_, window, cx| {
                    window.dispatch_action(Box::new(SetAiAccessLevel { level }), cx);
                }),
        );
    }
    // The plan's section 7: an assistant can be steered by what it reads, so a way back
    // is recommended at the place the level is chosen.
    rows.child(caption(
        if model.keep_history {
            "No level lets an assistant delete a note. What a note said before an assistant \
             changed it is kept, and can be put back from History in note info."
        } else {
            "No level lets an assistant delete a note. Earlier versions of notes are not being \
             kept, so a change an assistant makes to what is there can’t be put back. That is \
             in General."
        },
        palette,
    ))
    .into_any_element()
}

/// Every folder, with a switch that keeps it from assistants.
fn ai_private(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let mut rows = div().flex().flex_col().gap(px(10.)).child(caption(
        "An assistant never lists, searches or reads a private folder, whatever it is \
         allowed to do elsewhere.",
        palette,
    ));
    if !model.ai.has_folder {
        return rows
            .child(caption("No notes folder has been chosen yet", palette))
            .into_any_element();
    }
    if model.ai.folders.is_empty() {
        return rows
            .child(caption("There are no folders to keep private yet", palette))
            .into_any_element();
    }
    for (index, row) in model.ai.folders.iter().enumerate() {
        let folder = row.rel.clone();
        let name = row
            .rel
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let note = if row.gone {
            Some("Not in the notes folder now")
        } else if row.covered {
            Some("Inside a private folder")
        } else {
            None
        };
        let switch = Switch::new(("ai-private", index))
            .accessibility_label(format!("Keep {name} private"))
            .checked(row.private || row.covered)
            .color(palette.secondary)
            // A folder inside a private one is private with it, and is changed there.
            .disabled(row.covered)
            .on_click(move |on, window, cx| {
                let private = SetFolderPrivate {
                    folder: folder.clone(),
                    private: *on,
                };
                window.dispatch_action(Box::new(private), cx);
            });
        rows = rows.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(16.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .pl(px(16. * row.depth as f32))
                        .flex()
                        .items_baseline()
                        .gap(px(8.))
                        .child(div().truncate().child(if row.gone {
                            row.rel.to_string_lossy().into_owned()
                        } else {
                            name
                        }))
                        .children(note.map(|note| caption(note, palette).flex_none())),
                )
                .child(div().flex_none().child(switch)),
        );
    }
    rows.into_any_element()
}

/// The folder an assistant keeps its own notes in, and the note that tells it how the
/// notes are to be used.
fn ai_folder(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let warning = palette.status(Status::Warning).mark;
    let field = name_field(&model.ai.folder_input, palette);
    let (about, colour): (SharedString, _) = match &model.ai.folder_refused {
        Some(refused) => (refused.clone(), warning),
        None => (
            "Where an assistant puts a note when it is not told where. A new name does not \
             rename a folder that is already there"
                .into(),
            palette.secondary,
        ),
    };
    let instructions = assistant::instructions_rel(&model.ai.assistant_folder);
    let open = model
        .ai
        .has_folder
        .then(|| Box::new(OpenAssistantInstructions) as Box<dyn Action>);
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(labelled_row(
            "Folder name",
            caption(about, palette).text_color(colour),
            field,
        ))
        .child(labelled_row(
            "Instructions",
            caption(
                if model.ai.instructions {
                    format!(
                        "{} is handed to every assistant when it connects. Say in it how \
                         your notes are organised and how you want them used",
                        note_path(&instructions)
                    )
                } else {
                    format!(
                        "{} is not there yet. Once made, it is handed to every assistant \
                         when it connects",
                        note_path(&instructions)
                    )
                },
                palette,
            ),
            button(
                "open-instructions",
                if model.ai.instructions {
                    "Open"
                } else {
                    "Create"
                },
                open,
                palette,
            ),
        ))
        .into_any_element()
}

/// A row for each client the app can connect itself, the change on show if there is one,
/// and the configuration for any other client.
fn ai_connect(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let warning = palette.status(Status::Warning).mark;
    let mut pane = div().flex().flex_col().gap(px(14.));
    let Some(server) = &model.ai.server else {
        return pane
            .child(caption(
                format!(
                    "The server, {}, was not found beside the app, so there is nothing to \
                     connect an assistant to.",
                    clients::SERVER_PROGRAM
                ),
                palette,
            ))
            .into_any_element();
    };
    // While a change is on show or being made, nothing else is started.
    let idle = model.ai.pending.is_none() && !model.ai.working;
    for (index, (client, state)) in model.ai.clients.iter().enumerate() {
        let client = *client;
        let connect = || Box::new(ConnectClient { client }) as Box<dyn Action>;
        let disconnect = || Box::new(DisconnectClient { client }) as Box<dyn Action>;
        // Claude Code is changed with its own command, which has to be there.
        let able = idle && (client != Client::ClaudeCode || model.ai.code_program);
        let (about, colour, first, second): (SharedString, _, _, _) = match state {
            None => ("Looking…".into(), palette.secondary, None, None),
            Some(State::Absent) => (
                "Not found on this Mac".into(),
                palette.secondary,
                Some(("Connect", None)),
                None,
            ),
            Some(State::NotConnected) => (
                "Not connected".into(),
                palette.secondary,
                Some(("Connect", able.then(connect))),
                None,
            ),
            Some(State::Connected) => (
                "Connected".into(),
                palette.secondary,
                Some(("Disconnect", able.then(disconnect))),
                None,
            ),
            Some(State::Elsewhere { command }) => (
                format!("Set up to start another copy of the server: {command}").into(),
                warning,
                Some(("Repair", able.then(connect))),
                Some(("Disconnect", able.then(disconnect))),
            ),
            Some(State::Unreadable(why)) => (why.clone().into(), warning, None, None),
        };
        let mut buttons = div().flex_none().flex().items_center().gap(px(8.));
        if let Some((label, action)) = first {
            buttons = buttons.child(button(("client", index), label, action, palette));
        }
        if let Some((label, action)) = second {
            buttons = buttons.child(button(("client-second", index), label, action, palette));
        }
        pane = pane.child(labelled_row(
            client.name(),
            caption(about, palette).text_color(colour),
            buttons,
        ));
        // Without its command the app cannot change Claude Code, and says what would.
        let by_hand = client == Client::ClaudeCode
            && !model.ai.code_program
            && matches!(state, Some(State::NotConnected | State::Elsewhere { .. }));
        if by_hand {
            pane = pane.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(caption(
                        "The claude command was not found. To connect it, run this in a \
                         terminal:",
                        palette,
                    ))
                    .child(code_box(
                        "claude-code-line",
                        server.claude_code_line(),
                        palette,
                    )),
            );
        }
        if let Some(pending) = model.ai.pending.as_ref().filter(|p| p.client == client) {
            pane = pane.child(pending_change(pending, server, palette));
        }
        if let Some(said) = model.ai.said.as_ref().filter(|s| s.client == Some(client)) {
            pane = pane.child(
                caption(said.text.clone(), palette).text_color(if said.problem {
                    warning
                } else {
                    palette.secondary
                }),
            );
        }
    }

    let copied = model
        .ai
        .said
        .as_ref()
        .filter(|said| said.client.is_none())
        .map(|said| said.text.clone());
    pane.child(div().h(px(1.)).bg(palette.hairline))
        .child(labelled_row(
            "Another assistant",
            caption(
                copied.unwrap_or_else(|| {
                    "Cursor, VS Code and most others take this in their own configuration".into()
                }),
                palette,
            ),
            button(
                "copy-snippet",
                "Copy",
                Some(Box::new(CopyClientSnippet)),
                palette,
            ),
        ))
        .child(code_box(
            "client-snippet",
            server.snippet().trim_end().to_owned(),
            palette,
        ))
        .into_any_element()
}

/// A change to a client, shown before it is made, with the buttons that make it or put
/// it away.
fn pending_change(
    pending: &Pending,
    server: &Server,
    palette: &Palette,
) -> impl IntoElement + use<> {
    let kept = format!(
        "The rest of the file is kept, and a copy of the file as it is now is kept with {}’s \
         settings.",
        russmd_core::APP_NAME
    );
    let (about, shown): (String, Option<String>) = match &pending.step {
        Step::Write(change) if pending.connect && change.before.is_some() => (
            format!("This will be merged into {}. {kept}", change.path.display()),
            Some(server.snippet().trim_end().to_owned()),
        ),
        Step::Write(change) if pending.connect => (
            format!("{} will be made, holding this.", change.path.display()),
            Some(server.snippet().trim_end().to_owned()),
        ),
        Step::Write(change) => (
            format!(
                "The entry “{}” will be taken out of {}. {kept}",
                clients::SERVER_NAME,
                change.path.display()
            ),
            None,
        ),
        Step::Run { commands, .. } => (
            "This will be run:".to_owned(),
            Some(
                commands
                    .iter()
                    .map(|command| clients::command_line(command))
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
        ),
    };
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(caption(about, palette))
        .children(shown.map(|shown| code_box("pending-change", shown, palette)))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(button(
                    "confirm-client-change",
                    if pending.connect {
                        "Connect"
                    } else {
                        "Disconnect"
                    },
                    Some(Box::new(ConfirmClientChange)),
                    palette,
                ))
                .child(button(
                    "cancel-client-change",
                    "Cancel",
                    Some(Box::new(CancelClientChange)),
                    palette,
                )),
        )
}

/// What assistants have changed, newest first, each with a way to the note.
fn ai_activity(model: &Model) -> AnyElement {
    let palette = &model.palette;
    if model.ai.activity.is_empty() {
        return caption("No assistant has changed anything yet", palette).into_any_element();
    }
    let mut rows = div().flex().flex_col().gap(px(8.));
    for (index, row) in model.ai.activity.iter().enumerate() {
        let note = row.note.clone();
        let link = div()
            .id(("activity", index))
            .role(Role::Link)
            .aria_label(format!("Show {}", note_name(&row.note)))
            .font_weight(FontWeight::MEDIUM)
            .rounded(px(4.))
            .px(px(4.))
            .mx(px(-4.))
            .hover(|style| style.bg(palette.selection))
            .active(|style| style.bg(palette.pressed))
            .child(note_name(&row.note))
            .on_click(move |_, window, cx| {
                window.dispatch_action(Box::new(ShowNote { note: note.clone() }), cx);
            });
        rows = rows.child(
            div()
                .flex()
                .items_start()
                .gap(px(10.))
                .text_size(px(12.5))
                .line_height(relative(1.45))
                .child(
                    div()
                        .w(px(WHEN_WIDTH))
                        .flex_none()
                        .text_color(palette.secondary)
                        .child(row.when.clone()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_wrap()
                        .gap_x(px(5.))
                        .child(
                            div()
                                .text_color(palette.secondary)
                                .child(format!("{} · {}", row.who, row.what)),
                        )
                        .child(link)
                        .children(row.from.clone().map(|from| {
                            div()
                                .text_color(palette.secondary)
                                .child(format!("from {from}"))
                        })),
                ),
        );
    }
    rows.into_any_element()
}

/// A note as the list names it: its path inside the notes folder, without the `.md`.
fn note_name(rel: &Path) -> String {
    note_path(&rel.with_extension(""))
}

/// A path inside the notes folder, written with `/` whatever the system uses.
fn note_path(rel: &Path) -> String {
    rel.components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// A reason as `core` gives it, which starts in lower case, as a sentence of its own.
pub(crate) fn sentence(reason: &str) -> String {
    let mut letters = reason.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

/// Text to be read exactly: a configuration, or a line for a terminal.
fn code_box(id: &'static str, text: impl Into<SharedString>, palette: &Palette) -> Stateful<Div> {
    div()
        .id(id)
        .p(px(10.))
        .rounded(px(6.))
        .bg(palette.code_background)
        .font_family(MONO)
        .text_size(px(11.5))
        .line_height(relative(1.5))
        .child(text.into())
}

/// A row whose caption changes: a name with a line under it at the left, a control at
/// the right.
fn labelled_row(label: &'static str, about: Div, control: impl IntoElement) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(div().child(label))
                .child(about),
        )
        .child(div().flex_none().child(control))
}

/// One setting: its name and a line about it at the left, its control at the right.
pub(crate) fn setting_row(
    label: &'static str,
    explanation: &'static str,
    control: impl IntoElement,
    palette: &Palette,
) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(div().child(label))
                .child(caption(explanation, palette)),
        )
        .child(div().flex_none().child(control))
}

/// The glass setting, in percent and in range.
fn session_glass(cx: &App) -> u8 {
    Session::global(cx)
        .settings
        .glass_opacity
        .clamp(GLASS_MIN, GLASS_MAX)
}

/// A path the user can select and copy. It is drawn by GPUI Kit's text view, which reads
/// markdown, so every mark that could mean something to markdown is escaped.
fn path_text(id: &'static str, path: &Path) -> impl IntoElement + use<> {
    let mut literal = String::new();
    for character in path.to_string_lossy().chars() {
        if character.is_ascii_punctuation() {
            literal.push('\\');
        }
        literal.push(character);
    }
    div()
        .text_size(px(12.5))
        .line_height(relative(1.45))
        .child(TextView::markdown(id, literal).selectable(true))
}

pub(crate) fn caption(text: impl Into<SharedString>, palette: &Palette) -> Div {
    div()
        .text_size(px(12.))
        .line_height(relative(1.45))
        .text_color(palette.secondary)
        .child(text.into())
}

/// A plain push button. Without an action it is drawn as unavailable.
pub(crate) fn button(
    id: impl Into<ElementId>,
    label: &'static str,
    action: Option<Box<dyn Action>>,
    palette: &Palette,
) -> Stateful<Div> {
    button_labelled(id, label.into(), action, palette)
}

/// The same, with a label that is put together as it is drawn.
pub(crate) fn button_labelled(
    id: impl Into<ElementId>,
    label: SharedString,
    action: Option<Box<dyn Action>>,
    palette: &Palette,
) -> Stateful<Div> {
    let button = div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .flex_none()
        .h(px(26.))
        .px(px(11.))
        .flex()
        .items_center()
        .rounded(px(7.))
        .border_1()
        .border_color(palette.hairline)
        .bg(palette.field)
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .child(label);
    match action {
        Some(action) => button
            .text_color(palette.fg)
            .hover(|style| style.bg(palette.selection))
            .active(|style| style.bg(palette.pressed))
            .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx)),
        None => button
            .aria_description("Not available now")
            .text_color(palette.muted),
    }
}

pub(crate) fn counted(count: usize, one: &str, many: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {many}")
    }
}

/// Weight for the name of the chosen theme.
trait ChosenStyle: Styled + Sized {
    fn when_chosen(self, chosen: bool) -> Self {
        if chosen {
            self.font_weight(FontWeight::SEMIBOLD)
        } else {
            self
        }
    }
}

impl<T: Styled> ChosenStyle for T {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_is_named_by_its_path_without_the_extension() {
        assert_eq!(
            note_name(Path::new("Daily/2026-12-19.md")),
            "Daily/2026-12-19"
        );
        assert_eq!(note_name(Path::new("Plan.md")), "Plan");
        assert_eq!(
            note_path(Path::new("AI/Instructions.md")),
            "AI/Instructions.md"
        );
    }

    #[test]
    fn a_reason_starts_with_a_capital() {
        assert_eq!(sentence("a folder needs a name"), "A folder needs a name");
        assert_eq!(sentence(""), "");
    }

    #[test]
    fn counts_read_naturally() {
        assert_eq!(counted(0, "note", "notes"), "0 notes");
        assert_eq!(counted(1, "note", "notes"), "1 note");
        assert_eq!(counted(15, "folder", "folders"), "15 folders");
    }
}

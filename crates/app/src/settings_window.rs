//! The Settings window (the plan, section 3.12; the design document, section 7.10).
//!
//! It is GPUI Kit's `Settings` component, a sidebar of panes beside the pane on show,
//! wearing the theme. There are eight panes: General, Appearance, Editor, Shortcuts, Quick
//! add, Notes folder, Terminal and AI access. General also holds updates (the plan, section 10). Nothing here changes a setting itself:
//! every control dispatches a named action, and `actions::register` holds the handlers.

pub mod log;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{
    Action, AnyElement, AnyWindowHandle, App, AppContext, Bounds, ClipboardItem, Context, Div,
    ElementId, Entity, FocusHandle, Focusable, FontWeight, Global, HighlightStyle,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, ParentElement, Render, Role,
    SharedString, Stateful, StatefulInteractiveElement, Styled, StyledText, Subscription, Task,
    TaskExt, TitlebarOptions, WeakEntity, Window, WindowAppearance, WindowBounds, WindowOptions,
    component::Disableable,
    component::IconName,
    component::group_box::GroupBoxVariant,
    component::input::{Escape, Input, InputEvent, InputState},
    component::setting::{
        SelectIndex, SettingGroup, SettingItem, SettingPage, Settings, SettingsState,
    },
    component::slider::{Slider, SliderEvent, SliderState},
    component::switch::Switch,
    component::text::TextView,
    div, point, px, relative, size,
};
use russmd_core::access::AccessLevel;
use russmd_core::assistant;
use russmd_core::clients::{self, Server, State};
use russmd_core::command::Link;
use russmd_core::daily;
use russmd_core::due;
use russmd_core::file_text::work::Standing;
use russmd_core::locations::{self, Location};
use russmd_core::login::LoginItem;
use russmd_core::preferences::{self, Private, ahead_label, note_name, note_path, sentence};
use russmd_core::settings::{
    Collections, GLASS_DEFAULT, GLASS_MAX, GLASS_MIN, GLASS_STEP, Hotkey, KeptFor,
    LINE_WIDTH_DEFAULT, LINE_WIDTH_MAX, LINE_WIDTH_MIN, LINE_WIDTH_STEP, NoteFont,
    QuickEntryDestination, SidebarRow, TEXT_SIZE_DEFAULT, TEXT_SIZE_MAX, TEXT_SIZE_MIN, ThemeSlot,
};
use russmd_core::shortcut::{Refused, Shortcut};
use russmd_core::template::{self, Part, Template};
use russmd_core::theme::{Accent, Appearance, Highlight, Status};
use russmd_core::update::{Install, UPGRADE_COMMAND};
use russmd_core::{lang, text};

use crate::actions::{
    CancelClientChange, CancelHotkeyRecording, ChangeNotesFolder, CheckForUpdates, ClearHistory,
    ConfirmClientChange, ConnectClient, CopyClientSnippet, CopyUpgradeCommand, DisconnectClient,
    DuplicateNotes, ImportLinks, InstallCommand, InstallUpdate, MakeDailyTemplate, NameTemplate,
    NewFromTemplate, NewTemplate, OpenAssistantInstructions, OpenLoginItems, OpenReleasePage,
    OpenThemesFolder, PutBackTemplates, RecordHotkey, RemoveCommand, RemoveTemplate,
    RenameTemplate, ResetGlass, ResetHotkey, ResetLineWidth, ResetTextSize, RestartToUpdate,
    RevealInFinder, SetAccent, SetAiAccess, SetAiAccessLevel, SetAssistantFolder, SetBoardColumns,
    SetCheckForUpdates, SetCollections, SetDailyFolder, SetDailyTemplate,
    SetDefaultQuickEntryDestination, SetExportInCurrentTheme, SetFolderPrivate, SetFollowSystem,
    SetGlass, SetHighlight, SetHistoryKeptFor, SetHotkey, SetKeepHistory, SetKeepPageText,
    SetLaunchAtLogin, SetLineWidth, SetLinksAsList, SetLinksFolder, SetMenuBarIcon, SetNoteFont,
    SetOpenAfterQuickEntry, SetReminderAhead, SetReminderTime, SetReopenLastNote, SetSearchFiles,
    SetSidebarColour, SetSpellChecking, SetTemplatesFolder, SetTerminalFollowsApp, SetTerminalList,
    SetTerminalSidebar, SetTextReplacements, SetTextSize, SetTheme, SetTodoReminders, ShowBookmark,
    ShowNote, ToggleDimming, ToggleFullWidth, ToggleTypewriter, TrashNotes, TryReminder,
};
use crate::ai_access::{self, AiAccess, Client, Pending, Said};
use crate::assets::Icon;
use crate::file_text::FileText;
use crate::folder_choice;
use crate::hotkeys::{self, Hotkeys};
use crate::login_item::{self, LoginState};
use crate::menus::{self, Entry};
use crate::session::Session;
use crate::template_card;
use crate::terminal_command::{self, Found, TerminalCommand};
use crate::theme::{self, MONO, Palette, SANS};
use crate::tip;
use crate::updates::{Phase, Updates};
use crate::versions::{self, Kept};
use crate::workspace::{
    LibraryCounts, icon as svg_icon, segment_shape, sidebar_glyph, templates_of, uses_of,
};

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

/// The size of the button beside a template's name.
const MORE: f32 = 20.;

/// Where the Templates pane is among the panes, as they are added in `render`.
const TEMPLATES_PANE: usize = 7;

/// Opens the Settings window, or brings it to the front if it is already open.
pub fn open(cx: &mut App) {
    // The action may have come from the Settings window itself, and a window cannot be
    // reached while it is handling an event, so this waits until it has finished.
    cx.defer(|cx| open_now(None, cx));
}

/// The same, with the templates on show, which are managed there (decision 94).
pub fn open_templates(cx: &mut App) {
    cx.defer(|cx| open_now(Some(TEMPLATES_PANE), cx));
}

fn open_now(pane: Option<usize>, cx: &mut App) {
    let state = cx.default_global::<OpenWindow>();
    if state.opening {
        return;
    }
    if let Some((window, view)) = state.window.clone() {
        if window
            .update(cx, |_, window, cx| {
                window.activate_window();
                if let Some(pane) = pane {
                    let _ = view.update(cx, |view, cx| view.show_pane(pane, cx));
                }
            })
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
            title: Some(lang::common::settings_label().into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(13.), px(12.))),
        }),
        is_resizable: false,
        is_minimizable: false,
        ..Default::default()
    };
    let opened = gpui_kit::open_window(options, cx, move |window, cx| {
        cx.new(|cx| {
            let view = SettingsView::new(window, cx);
            if let Some(pane) = pane {
                view.show_pane(pane, cx);
            }
            view
        })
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
    /// Which of the app's own folders exist yet, so that Show in Finder is only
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
    /// The names of the board's columns, as they are typed, and why they cannot be used.
    board_columns: Entity<InputState>,
    columns_refused: Option<SharedString>,
    daily_refused: Option<SharedString>,
    /// The name of the folder saved links are in, and why the last one typed was refused.
    links_folder: Entity<InputState>,
    links_refused: Option<SharedString>,
    /// The same for the folder templates are in.
    templates_folder: Entity<InputState>,
    templates_refused: Option<SharedString>,
    /// The start of each template, for its small page.
    template_pictures: HashMap<PathBuf, Vec<(Part, String)>>,
    /// The template whose name is being typed on its card.
    naming: Option<Naming>,
    /// Which pane is on show.
    panes: Entity<SettingsState>,
    /// What is on show of the changes assistants have made.
    log: log::OnShow,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
    /// Looks, while the window is open, for what an assistant has changed.
    _looking: Task<()>,
}

/// A template being given another name.
struct Naming {
    template: PathBuf,
    /// The name it has.
    was: String,
    input: Entity<InputState>,
    _typed: Subscription,
}

impl SettingsView {
    fn show_pane(&self, pane: usize, cx: &mut Context<Self>) {
        let index = SelectIndex {
            page_ix: pane,
            group_ix: None,
        };
        self.panes
            .update(cx, |panes, cx| panes.set_selected_index(index, cx));
    }

    /// Puts a field in place of a template's name. Return or leaving the field takes the new
    /// name; Escape leaves the old one.
    fn rename_template(
        &mut self,
        action: &RenameTemplate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let file = |path: &Path| {
            path.file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
        };
        let was = file(&action.template).unwrap_or_default();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(was.clone()));
        input.update(cx, |input, cx| {
            input.select_all(window, cx);
            input.focus(window, cx);
        });
        let typed = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                this.take_template_name(window, cx);
            }
        });
        self.naming = Some(Naming {
            template: action.template.clone(),
            was,
            input,
            _typed: typed,
        });
        cx.notify();
    }

    fn take_template_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(naming) = self.naming.take() else {
            return;
        };
        let name = naming.input.read(cx).value().trim().to_owned();
        self.focus_after_naming(&naming, window, cx);
        if !name.is_empty() && name != naming.was {
            let action = NameTemplate {
                template: naming.template,
                name: name.into(),
            };
            cx.dispatch_action(&action);
        }
    }

    fn leave_template_name(&mut self, _: &Escape, window: &mut Window, cx: &mut Context<Self>) {
        match self.naming.take() {
            Some(naming) => self.focus_after_naming(&naming, window, cx),
            None => cx.propagate(),
        }
    }

    /// The keyboard goes back to the window, unless it has gone somewhere by itself.
    fn focus_after_naming(&self, naming: &Naming, window: &mut Window, cx: &mut Context<Self>) {
        if naming.input.focus_handle(cx).is_focused(window) {
            self.focus.focus(window, cx);
        }
        cx.notify();
    }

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

        let columns = Session::global(cx).settings.board_columns().written();
        let board_columns = cx.new(|cx| InputState::new(window, cx).default_value(columns));
        let columns_typed = cx.subscribe_in(
            &board_columns,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    this.name_board_columns(window, cx);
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
            board_columns,
            columns_refused: None,
            links_folder,
            links_refused: None,
            templates_folder,
            templates_refused: None,
            template_pictures: HashMap::new(),
            naming: None,
            panes: cx.new(|cx| SettingsState::new(window, cx)),
            log: log::OnShow::default(),
            focus,
            _looking: looking,
            _subscriptions: vec![
                folder_typed,
                size_moved,
                width_moved,
                links_typed,
                templates_typed,
                daily_typed,
                columns_typed,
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
                        lang::settings::is_the_shortcut_for(shortcut.glyphs(), other.label())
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

    /// The same for the columns of the board.
    fn name_board_columns(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let names = self.board_columns.read(cx).value();
        let mut tried = Session::global(cx).settings.clone();
        self.columns_refused = match tried.set_board_columns(&names) {
            Ok(changed) => {
                if changed {
                    window.dispatch_action(Box::new(SetBoardColumns { names }), cx);
                }
                None
            }
            Err(why) => Some(why.into()),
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
                    let text = template::read(&root, &had.rel).ok()?;
                    let parts =
                        template::picture(&text::decode(&text).0, now, template_card::PAGE_LINES);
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
        let tree = cx
            .try_global::<LibraryCounts>()
            .filter(|counts| Some(counts.root.as_path()) == folder)
            .map(|counts| counts.tree.as_slice())
            .unwrap_or_default();
        let folders = preferences::private_folders(tree, settings);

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
            log: self.log.of(state.activity.clone(), today),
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
            highlight: session.settings.highlight,
            sidebar_colours: SidebarRow::ALL.map(|row| session.settings.sidebar_choice(row)),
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
            text_replacements: session.settings.text_replacements,
            typewriter: session.settings.typewriter,
            dim_paragraphs: session.settings.dim_paragraphs,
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
            columns_input: self.board_columns.clone(),
            columns_refused: self.columns_refused.clone(),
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
            template_uses: session
                .notes_folder()
                .map(|root| templates_of(root, cx))
                .unwrap_or_default()
                .into_iter()
                .filter_map(|had| Some((had.rel.clone(), uses_of(&had.rel, cx).0?)))
                .collect(),
            templates_missing: cx
                .try_global::<LibraryCounts>()
                .map(|counts| counts.templates_missing.clone())
                .unwrap_or_default(),
            naming: self
                .naming
                .as_ref()
                .map(|naming| (naming.template.clone(), naming.input.clone())),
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
    /// The pen for highlighted words.
    highlight: Highlight,
    /// The colours chosen for the icons at the top of the sidebar.
    sidebar_colours: [Option<Accent>; 6],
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
    text_replacements: bool,
    /// Whether the line being written stays at the middle, and whether the paragraphs
    /// round it are faded.
    typewriter: bool,
    dim_paragraphs: bool,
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
    columns_input: Entity<InputState>,
    columns_refused: Option<SharedString>,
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
    /// What each is used for, if it is.
    template_uses: HashMap<PathBuf, String>,
    templates_missing: Vec<&'static str>,
    /// The one whose name is being typed, and the field for it.
    naming: Option<(PathBuf, Entity<InputState>)>,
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
    folders: Vec<Private>,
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
    log: log::Log,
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

        let general = SettingPage::new(lang::settings::general())
            .icon(pane_icon(Icon::Settings))
            .resettable(false)
            .group(group(lang::settings::when_russ_md_opens().into(), start_up))
            .group(group(lang::common::daily_notes().into(), daily_notes))
            .group(group(lang::common::search().into(), search))
            .group(group(lang::common::history().into(), history))
            .group(group(lang::settings::updates().into(), updates_group));
        let appearance = SettingPage::new(lang::settings::appearance())
            .icon(IconName::Palette)
            .resettable(false)
            .group(group(lang::settings::theme().into(), theme_picker))
            .group(group(lang::settings::your_own_themes().into(), own_themes))
            .group(group(lang::settings::accent().into(), accent_row))
            .group(group(lang::common::highlight().into(), highlight_row))
            .group(group(lang::settings::sidebar_icons().into(), sidebar_icons))
            .group(group(lang::common::window().into(), window_controls))
            .group(group(lang::settings::exports().into(), exports));
        let editor = SettingPage::new(lang::settings::editor())
            .icon(IconName::FileText)
            .resettable(false)
            .group(group(lang::settings::text().into(), note_text))
            .group(group(lang::common::source().into(), source_settings))
            .group(group(lang::settings::writing().into(), writing))
            .group(group(
                lang::settings::spelling_and_replacements().into(),
                spelling,
            ));
        let shortcuts = SettingPage::new(lang::settings::shortcuts())
            .icon(pane_icon(Icon::Keyboard))
            .resettable(false)
            .group(group(
                lang::settings::anywhere_on_this_mac().into(),
                shortcuts,
            ))
            .group(group(lang::settings::menu_bar().into(), menu_bar));
        let quick_add = SettingPage::new(lang::settings::quick_add())
            .icon(IconName::Plus)
            .resettable(false)
            .group(group(
                lang::settings::when_the_quick_entry_box_opens().into(),
                quick_add,
            ));
        let todos = SettingPage::new(lang::settings::todos())
            .icon(pane_icon(Icon::Todo))
            .resettable(false)
            .group(group(lang::settings::reminders().into(), todo_reminders))
            .group(group(lang::settings::the_board().into(), board_columns))
            .group(group(lang::settings::what_to_write().into(), todo_words));
        let links = SettingPage::new(lang::common::links_label())
            .icon(pane_icon(Icon::Links))
            .resettable(false)
            .group(group(
                lang::settings::on_the_links_page().into(),
                links_page,
            ))
            .group(group(lang::settings::saving_links().into(), links_saving))
            .group(group(
                lang::settings::where_links_are_kept().into(),
                links_kept,
            ));
        let templates = SettingPage::new(lang::settings::templates())
            .icon(pane_icon(Icon::Template))
            .resettable(false)
            .group(group(lang::settings::templates().into(), templates_list))
            .group(group(lang::common::daily_notes().into(), templates_daily))
            .group(group(
                lang::settings::where_templates_are_kept().into(),
                templates_kept,
            ));
        let notes_folder = SettingPage::new(lang::common::notes_folder())
            .icon(IconName::Folder)
            .resettable(false)
            .group(group(lang::settings::current_folder().into(), folder))
            .group(group(
                lang::settings::own_files(russmd_core::APP_NAME).into(),
                own_files,
            ));
        let terminal = SettingPage::new(lang::settings::terminal())
            .icon(IconName::SquareTerminal)
            .resettable(false)
            .group(group(
                lang::settings::the_russmd_command().into(),
                terminal_command,
            ))
            .group(group(lang::settings::columns().into(), terminal_columns))
            .group(group(lang::settings::theme().into(), terminal_theme));
        let ai_access = SettingPage::new(lang::settings::ai_access())
            .icon(IconName::Bot)
            .resettable(false)
            .group(group(lang::settings::assistants().into(), ai_switch))
            // Setting up is done once and this is come back to, so it is near the top. It
            // is one line until there is something in it.
            .group(group(
                lang::settings::changes_made_by_assistants().into(),
                log::pane,
            ))
            .group(group(
                lang::settings::what_an_assistant_can_do().into(),
                ai_level,
            ))
            .group(group(lang::settings::private_folders().into(), ai_private))
            .group(group(
                lang::settings::the_assistants_folder().into(),
                ai_folder,
            ))
            .group(group(lang::settings::connect().into(), ai_connect));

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
            .child(lang::common::settings_label());

        let root = div()
            .id("settings")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_pressed))
            .on_action(cx.listener(Self::rename_template))
            .on_action(cx.listener(Self::leave_template_name));
        #[cfg(feature = "driver")]
        let root = root.on_action(menus::pick);
        root.size_full()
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
                        .state(&self.panes)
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
        .accessibility_label(lang::settings::follow_the_system())
        .checked(follow)
        // The accent is not used for controls (the design document, section 5.5).
        .color(palette.secondary)
        .on_click(|follow, window, cx| {
            window.dispatch_action(Box::new(SetFollowSystem { follow: *follow }), cx);
        });
    let heading = setting_row(
        lang::settings::follow_the_system(),
        lang::settings::use_one_theme_while_macos_is(),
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
                lang::settings::when_macos_is_light(),
                row(
                    ThemeSlot::Light,
                    &model.light_theme,
                    Some(Appearance::Light),
                ),
            ))
            .child(set(
                lang::settings::when_macos_is_dark(),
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
        lang::settings::open_folder(),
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
            lang::settings::themes_folder(),
            lang::settings::a_theme_is_a_small_file(),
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
    let row = colour_choice("accent", model.accent, model, |accent| {
        Box::new(SetAccent { accent })
    });
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            row.child(
                div()
                    .ml(px(8.))
                    .text_size(px(12.))
                    .text_color(palette.secondary)
                    .child(accent_label(model.accent)),
            ),
        )
        .child(caption(
            lang::settings::the_first_is_the_themes_own(),
            palette,
        ))
        .into_any_element()
}

/// Every accent, with the usual colour before them and apart from them.
fn colour_choice(
    id: &'static str,
    chosen: Option<Accent>,
    model: &Model,
    choose: fn(Option<Accent>) -> Box<dyn Action>,
) -> Div {
    swatches(
        id,
        chosen,
        (model.theme_accent, accent_label(None)),
        model,
        choose,
    )
}

/// The same, with the usual colour and what it is called given.
fn swatches(
    id: impl Into<SharedString>,
    chosen: Option<Accent>,
    (usual, usual_label): (gpui_kit::Hsla, &'static str),
    model: &Model,
    choose: impl Fn(Option<Accent>) -> Box<dyn Action> + Clone + 'static,
) -> Div {
    let palette = &model.palette;
    let id = id.into();
    let swatch = |index: usize, accent: Option<Accent>| {
        let choose = choose.clone();
        swatch(
            ElementId::NamedInteger(id.clone(), index as u64),
            accent == chosen,
            accent.map_or(usual_label, Accent::label),
            accent.map_or(usual, |accent| {
                theme::solid(accent.colour(model.appearance))
            }),
            palette,
        )
        .on_click(move |_, window, cx| window.dispatch_action(choose(accent), cx))
    };
    let others = Accent::ALL
        .into_iter()
        .enumerate()
        .map(|(index, accent)| swatch(index + 1, Some(accent)));
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .child(swatch(0, None))
        .child(div().mx(px(4.)).w(px(1.)).h(px(18.)).bg(palette.hairline))
        .children(others)
}

/// The pens that highlighted words can be marked with, and the one in use on its name.
fn highlight_row(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let swatches = Highlight::ALL.map(|highlight| {
        swatch(
            ElementId::NamedInteger("highlight".into(), highlight as u64),
            highlight == model.highlight,
            highlight.label(),
            palette.pen(highlight),
            palette,
        )
        .on_click(move |_, window, cx| {
            window.dispatch_action(Box::new(SetHighlight { highlight }), cx);
        })
    });
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .children(swatches)
                .child(
                    div()
                        .ml(px(8.))
                        .px(px(3.))
                        .bg(palette.marker())
                        .child(model.highlight.label()),
                ),
        )
        .child(caption(
            lang::settings::words_marked_with_highlight(),
            palette,
        ))
        .into_any_element()
}

/// A colour to choose, with a ring round the one that is chosen.
fn swatch(
    id: ElementId,
    chosen: bool,
    label: &'static str,
    colour: gpui_kit::Hsla,
    palette: &Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::RadioButton)
        .aria_label(label)
        .aria_selected(chosen)
        .p(px(2.))
        .rounded_full()
        .border_2()
        .border_color(if chosen {
            palette.fg
        } else {
            palette.bg.opacity(0.)
        })
        .child(div().size(px(SWATCH)).rounded_full().bg(colour))
        .tooltip(tip::plain(label))
}

/// The icons at the top of the sidebar, each with the colours it can have.
fn sidebar_icons(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let rows = SidebarRow::ALL
        .into_iter()
        .zip(model.sidebar_colours)
        .map(|(row, chosen)| {
            let usual = row
                .usual_colour()
                .map_or(palette.accent, |colour| palette.folder_colour(colour));
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(svg_icon(sidebar_glyph(row), 16., palette.sidebar_icon(row)))
                .child(div().flex_1().min_w_0().child(row.label()))
                .child(swatches(
                    format!("sidebar-{}", row.label()),
                    chosen,
                    (usual, lang::common::default()),
                    model,
                    move |colour| Box::new(SetSidebarColour { row, colour }),
                ))
        });
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .children(rows)
        .child(caption(
            lang::settings::the_first_is_the_usual_colour(),
            palette,
        ))
        .into_any_element()
}

fn accent_label(accent: Option<Accent>) -> &'static str {
    accent.map_or(lang::settings::theme_default(), Accent::label)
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
                    .accessibility_label(lang::settings::glass())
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
            lang::settings::reset(),
            (!at_default && !solid).then(|| Box::new(ResetGlass) as Box<dyn Action>),
            palette,
        ));
    let explanation = if solid {
        lang::settings::reduce_transparency_is_on()
    } else {
        lang::settings::hundred_is_a_solid_window()
    };
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(setting_row(
            lang::settings::glass(),
            explanation,
            control,
            palette,
        ))
        .into_any_element()
}

/// The theme a web page or a PDF is exported in (the design document, section 11).
fn exports(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let switch = Switch::new("export-in-current-theme")
        .accessibility_label(lang::settings::export_in_the_current_theme())
        .checked(model.export_in_current_theme)
        .color(palette.secondary)
        .on_click(|on, window, cx| {
            window.dispatch_action(Box::new(SetExportInCurrentTheme { on: *on }), cx);
        });
    setting_row(
        lang::settings::export_in_the_current_theme(),
        lang::settings::when_this_is_off_a_web(),
        switch,
        palette,
    )
    .into_any_element()
}

/// What the app does when it starts (the plan, sections 3.2 and 3.3).
fn start_up(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let reopen = Switch::new("reopen-last-note")
        .accessibility_label(lang::settings::reopen_the_last_note())
        .checked(model.reopen_last_note)
        .color(palette.secondary)
        .on_click(|on, window, cx| {
            window.dispatch_action(Box::new(SetReopenLastNote { on: *on }), cx);
        });
    // Opening at login is the system's to say: the switch shows its answer.
    let warning = palette.status(Status::Warning).mark;
    let (about, colour): (SharedString, _) = match (&model.login_problem, model.login) {
        (Some(problem), _) => (
            lang::settings::macos_did_not_make_the_change(problem).into(),
            warning,
        ),
        (None, LoginItem::NeedsApproval) => (
            lang::settings::macos_is_waiting_for_you_to().into(),
            warning,
        ),
        (None, LoginItem::NotInstalled) => (
            lang::settings::only_the_installed_app_can_be().into(),
            palette.secondary,
        ),
        (None, LoginItem::Translocated) => (
            lang::settings::macos_is_running_this_copy_from().into(),
            warning,
        ),
        (None, LoginItem::Off | LoginItem::On) => (
            lang::settings::starts_russ_md_when_you_log().into(),
            palette.secondary,
        ),
    };
    let at_login = Switch::new("open-at-login")
        .accessibility_label(lang::settings::open_at_login())
        .checked(model.login.registered())
        .color(palette.secondary)
        .disabled(!model.login.can_change())
        .on_click(|on, window, cx| {
            window.dispatch_action(Box::new(SetLaunchAtLogin { on: *on }), cx);
        });
    let approve = (model.login == LoginItem::NeedsApproval).then(|| {
        button(
            "open-login-items",
            lang::settings::login_items(),
            Some(Box::new(OpenLoginItems)),
            palette,
        )
    });
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(labelled_row(
            lang::settings::open_at_login(),
            caption(about, palette).text_color(colour),
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .children(approve)
                .child(at_login),
        ))
        .child(setting_row(
            lang::settings::reopen_the_last_note(),
            lang::settings::when_this_is_off_russ_md(),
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
        .accessibility_label(lang::settings::search_the_text_in_pdfs_and())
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
            lang::settings::search_the_text_in_pdfs_and(),
            lang::settings::read_on_this_mac_nothing_is(),
            switch,
            palette,
        ))
        .child(labelled_row(
            lang::settings::files_read(),
            caption(
                preferences::files_read(
                    model.search_files,
                    model
                        .files
                        .as_ref()
                        .map(|files| (files.files, files.read, files.takes)),
                ),
                palette,
            ),
            div(),
        ))
        .into_any_element()
}

fn history(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let keep = Switch::new("keep-history")
        .accessibility_label(lang::settings::keep_earlier_versions_of_notes())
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
    let any = model.history_size.is_some_and(|size| size > 0);
    let space = preferences::history_takes(model.history_size);
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(setting_row(
            lang::settings::keep_earlier_versions_of_notes(),
            lang::settings::copies_of_a_note_from_before(),
            keep,
            palette,
        ))
        .child(setting_row(
            lang::settings::keep_them_for(),
            lang::settings::after_a_week_the_last_of(),
            kept_for,
            palette,
        ))
        .child(labelled_row(
            lang::settings::space_used(),
            caption(space, palette),
            button(
                "clear-history",
                lang::settings::clear_history(),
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
        Install::NotInstalled => lang::settings::only_the_installed_app_looks_for().into(),
        Install::Translocated => lang::common::macos_is_running_this_copy_from().into(),
        Install::Direct(_) | Install::Homebrew(_) => {
            lang::settings::looks_for_a_new_release_when().into()
        }
    };
    let automatic = Switch::new("check-for-updates")
        .accessibility_label(lang::settings::check_for_updates_automatically())
        .checked(updates.automatic && can_check)
        .color(palette.secondary)
        .disabled(!can_check)
        .on_click(|on, window, cx| {
            window.dispatch_action(Box::new(SetCheckForUpdates { on: *on }), cx);
        });

    let (status, colour): (String, _) = match &updates.phase {
        Phase::Idle => (
            lang::settings::not_looked_for_since_russ_md().into(),
            palette.secondary,
        ),
        Phase::Checking => (
            lang::settings::looking_for_a_new_release().into(),
            palette.secondary,
        ),
        Phase::Latest => (
            lang::settings::this_is_the_latest_version().into(),
            palette.secondary,
        ),
        Phase::Available(release) => (
            lang::common::russ_md_is_available(release.version),
            palette.fg,
        ),
        Phase::Downloading {
            release,
            received,
            total,
        } => (
            lang::settings::downloading_russ_md(
                crate::update_notices::progress(*received, *total),
                release.version,
            ),
            palette.secondary,
        ),
        Phase::Installing(release) => (
            lang::settings::checking_russ_md_and_putting_it(release.version),
            palette.secondary,
        ),
        Phase::Ready(release) => (
            lang::settings::russ_md_is_installed_restart_to(release.version),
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
        lang::settings::homebrew_installed_this_copy_so_it(&status, UPGRADE_COMMAND)
    } else {
        status
    };

    let busy = updates.phase.busy();
    let primary = match (&updates.phase, homebrew) {
        (Phase::Available(_), true) => Some(button(
            "copy-upgrade-command",
            lang::common::copy_command(),
            Some(Box::new(CopyUpgradeCommand)),
            palette,
        )),
        (Phase::Available(_), false) => Some(button(
            "install-update",
            lang::common::install_update(),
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
            lang::common::try_again(),
            Some(Box::new(InstallUpdate)),
            palette,
        )),
        (Phase::Ready(_), _) => Some(button(
            "restart-to-update",
            lang::common::restart(),
            Some(Box::new(RestartToUpdate)),
            palette,
        )),
        _ => None,
    };
    let notes = matches!(updates.phase, Phase::Available(_) | Phase::Ready(_)).then(|| {
        button(
            "release-notes",
            lang::common::release_notes(),
            Some(Box::new(OpenReleasePage)),
            palette,
        )
    });
    let check_now = button(
        "check-for-updates-now",
        lang::settings::check_now(),
        (can_check && !busy).then(|| Box::new(CheckForUpdates) as Box<dyn Action>),
        palette,
    );

    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(labelled_row(
            lang::settings::check_for_updates_automatically(),
            caption(about_automatic, palette),
            automatic,
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(div().child(lang::settings::russ_md(&updates.current)))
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
            lang::settings::daily_notes_are_read_from_this(&model.daily_today).into(),
            palette.secondary,
        ),
    };
    labelled_row(
        lang::common::folder_name(),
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
    let views =
        [(lang::common::cards(), false), (lang::common::list(), true)].map(|(label, on)| {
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
            lang::common::collections(),
            match model.collections {
                Collections::Top => lang::settings::above_the_links_the_sidebar_keeps(),
                Collections::Sidebar => lang::settings::in_place_of_folders_while_links(),
            },
            switch(places.into()),
            palette,
        ))
        .child(setting_row(
            lang::settings::show_links_as(),
            lang::settings::the_two_buttons_at_the_top(),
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
        .accessibility_label(lang::settings::save_the_pages_text())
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
            lang::settings::save_the_pages_text(),
            lang::settings::as_markdown_in_the_links_file(),
            keep_text,
            palette,
        ))
        .child(setting_row(
            lang::settings::from_a_browser(),
            lang::settings::a_bookmark_that_sends_the_page(),
            button(
                "show-bookmark",
                lang::common::save_from_your_browser(),
                Some(Box::new(ShowBookmark)),
                palette,
            ),
            palette,
        ))
        .child(setting_row(
            lang::settings::from_another_app(),
            lang::settings::the_bookmarks_a_browser_or_raindrop(),
            button(
                "import-links",
                lang::common::import_links(),
                Some(Box::new(ImportLinks)),
                palette,
            ),
            palette,
        ))
        .child(setting_row(
            lang::settings::from_any_app(),
            lang::settings::opens_a_box_with_the_address(),
            div()
                .text_size(px(13.))
                .text_color(palette.secondary)
                .child(shortcut.unwrap_or_else(|| lang::settings::off().into())),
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
        None => (
            preferences::links_kept(model.links_count).into(),
            palette.secondary,
        ),
    };
    labelled_row(
        lang::common::folder_name(),
        caption(about, palette).text_color(colour),
        name_field(&model.links_input, palette),
    )
    .into_any_element()
}

// ----- Templates (the plan, section 3.32) ------------------------------------------------

/// The templates there are, as small pages. Each opens to be changed, and has a menu of what
/// else can be done to it. The last makes another.
fn templates_list(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let cards = model.templates.iter().enumerate().map(|(at, template)| {
        let note = template.rel.clone();
        let picture = model.template_pictures.get(&note);
        let page = template_card::page(picture.map(Vec::as_slice).unwrap_or_default(), palette);
        let (id, card_id) = (("template-menu", at), ("template", at));
        if let Some((naming, input)) = &model.naming
            && *naming == note
        {
            let field = name_field(input, palette).w_full();
            return template_card::named(card_id, page, field).into_any_element();
        }
        let menu = {
            let (template, root) = (template.clone(), model.folder.clone());
            move |at, window: &mut Window, cx: &mut App| {
                let entries = template_menu(&template, root.as_deref(), cx);
                menus::show(entries, at, window, cx);
            }
        };
        let (hover, pressed) = (palette.hover, palette.pressed);
        let more = div()
            .id(id)
            .role(Role::Button)
            .aria_label(lang::templates::template_actions(&template.name))
            .tooltip(tip::plain(lang::templates::template_actions_label()))
            .flex_none()
            .size(px(MORE))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(5.))
            .hover(move |style| style.bg(hover))
            .active(move |style| style.bg(pressed))
            .child(svg_icon(Icon::More, 14., palette.secondary))
            .on_click({
                let menu = menu.clone();
                move |event, window, cx| {
                    cx.stop_propagation();
                    menu(event.position(), window, cx);
                }
            });
        let name = div()
            .flex()
            .items_center()
            .gap(px(4.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(template.name.clone()),
            )
            .child(more);
        let about = template
            .ready
            .then(|| lang::templates::ready_made().to_owned());
        let about = model.template_uses.get(&note).cloned().or(about);
        let open = ShowNote { note };
        template_card::card(card_id, page, name, palette)
            .role(Role::Link)
            .aria_label(lang::settings::open_the_template(&template.name))
            .children(about.map(|about| caption(about, palette).truncate()))
            .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                menu(event.position, window, cx);
            })
            .on_click(move |_, window, cx| {
                window.dispatch_action(Box::new(open.clone()), cx);
            })
            .into_any_element()
    });
    let new = model.folder.is_some().then(|| {
        let page = template_card::blank_page(palette);
        // As high as a name with its menu's button beside it.
        let name = div()
            .h(px(MORE))
            .flex()
            .items_center()
            .child(lang::common::new_template());
        template_card::card("new-template", page, name, palette)
            .role(Role::Button)
            .aria_label(lang::common::new_template())
            .on_click(|_, window, cx| window.dispatch_action(Box::new(NewTemplate), cx))
            .into_any_element()
    });
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(caption(
            lang::settings::click_one_to_change_it_to(),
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
        .children((!model.templates_missing.is_empty()).then(|| {
            labelled_row(
                lang::templates::ready_made_templates(),
                caption(
                    preferences::templates_not_listed(&model.templates_missing),
                    palette,
                ),
                button(
                    "put-back-templates",
                    lang::common::put_back(),
                    Some(Box::new(PutBackTemplates)),
                    palette,
                ),
            )
        }))
        .into_any_element()
}

/// What can be done to a template: the order is that of a note's menu.
fn template_menu(template: &Template, root: Option<&Path>, cx: &App) -> Vec<Entry> {
    let note = template.rel.clone();
    let (_, uses) = uses_of(&note, cx);
    let mut entries = vec![
        Entry::item(
            lang::common::new_note(),
            NewFromTemplate {
                template: note.clone(),
                folder: None,
            },
        ),
        Entry::item(
            lang::common::edit_template(),
            ShowNote { note: note.clone() },
        ),
        Entry::Separator,
    ];
    if !uses.is_empty() {
        entries.push(Entry::submenu(lang::templates::use_for(), uses));
        entries.push(Entry::Separator);
    }
    entries.extend([
        Entry::item(
            lang::common::rename(),
            RenameTemplate {
                template: note.clone(),
            },
        ),
        Entry::item(
            lang::common::duplicate(),
            DuplicateNotes {
                notes: vec![note.clone()],
            },
        ),
    ]);
    if template.ready {
        // It has no file to show, or to put in the Trash.
        entries.extend([
            Entry::Separator,
            Entry::item(lang::common::remove(), RemoveTemplate { template: note }),
        ]);
        return entries;
    }
    entries.extend(root.map(|root| {
        Entry::item(
            lang::common::show_in_finder(),
            RevealInFinder {
                path: root.join(&note),
            },
        )
    }));
    entries.extend([
        Entry::Separator,
        Entry::item(
            lang::common::move_to_trash(),
            TrashNotes { notes: vec![note] },
        ),
    ]);
    entries
}

/// Which template new daily notes begin from.
fn templates_daily(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let own = lang::settings::the_apps_own(russmd_core::APP_NAME);
    let folder = PathBuf::from(&model.templates_folder);
    let (label, about) = match &model.daily_template {
        None => (
            own.clone(),
            lang::settings::the_date_then_a_todo_section().to_owned(),
        ),
        Some(chosen) => {
            let found = model.templates.iter().find(|had| had.rel == *chosen);
            match found {
                Some(found) => (
                    found.name.clone(),
                    lang::settings::the_notes_you_have_stay_as().to_owned(),
                ),
                None => (
                    note_name(chosen.strip_prefix(&folder).unwrap_or(chosen)),
                    lang::settings::this_template_is_not_there_now(&own),
                ),
            }
        }
    };
    let chosen = model.daily_template.clone();
    let templates = model.templates.clone();
    let can_make = model.folder.is_some();
    let choose = button_labelled("daily-template", label.clone().into(), None, palette)
        .aria_label(lang::settings::new_daily_notes_start_as(&label))
        .text_color(palette.fg)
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
                    lang::settings::new_template_from(&own),
                    MakeDailyTemplate,
                ));
            }
            menus::show(entries, event.position(), window, cx);
        });
    labelled_row(
        lang::settings::new_daily_notes_start_as_label(),
        caption(about, palette),
        choose,
    )
    .into_any_element()
}

/// A word that can be written, with what it does under it. A click copies it.
fn copied_word(word: &'static str, about: String, palette: &Palette) -> Stateful<Div> {
    let hover = palette.hover;
    div()
        .id(word)
        .role(Role::Button)
        .aria_label(lang::settings::copy(&about, word))
        .tooltip(tip::plain(lang::common::copy()))
        .w(relative(0.5))
        .px(px(6.))
        .py(px(4.))
        .rounded(px(7.))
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
            lang::settings::every_note_in_this_folder_is().into(),
            palette.secondary,
        ),
    };
    labelled_row(
        lang::common::folder_name(),
        caption(about, palette).text_color(colour),
        name_field(&model.templates_input, palette),
    )
    .into_any_element()
}

/// The field a folder's name is typed in.
fn name_field(input: &Entity<InputState>, palette: &Palette) -> Div {
    named_field(input, lang::common::folder_name(), palette)
}

/// A field of a line, and what a screen reader calls it.
fn named_field(input: &Entity<InputState>, name: &'static str, palette: &Palette) -> Div {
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
                .aria_label(name)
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
            .child(button(id, lang::settings::reset(), reset, palette))
    };
    let size = slider(
        &model.text_size_slider,
        lang::settings::size(),
        lang::settings::points(model.text_size),
        (model.text_size != TEXT_SIZE_DEFAULT).then(|| Box::new(ResetTextSize) as Box<dyn Action>),
        "reset-text-size",
    );
    let width = slider(
        &model.line_width_slider,
        lang::settings::line_width(),
        lang::settings::points(model.line_width),
        (model.line_width != LINE_WIDTH_DEFAULT)
            .then(|| Box::new(ResetLineWidth) as Box<dyn Action>),
        "reset-line-width",
    );
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(setting_row(
            lang::settings::font(),
            lang::settings::for_inline_and_read_headings_use(),
            font,
            palette,
        ))
        .child(setting_row(
            lang::settings::size(),
            lang::settings::of_the_body_in_the_read(),
            size,
            palette,
        ))
        .child(setting_row(
            lang::settings::use_full_width(),
            lang::settings::fill_the_available_space_in_inline(),
            Switch::new("full-width")
                .accessibility_label(lang::settings::use_full_width())
                .checked(model.full_width)
                .color(palette.secondary)
                .on_click(|_, window, cx| {
                    window.dispatch_action(Box::new(ToggleFullWidth), cx);
                }),
            palette,
        ))
        .children((!model.full_width).then(|| {
            setting_row(
                lang::settings::line_width(),
                lang::settings::the_widest_the_notes_column_grows(),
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
    let choices = |items: Vec<(SharedString, SourceSettings)>| {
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
            lang::settings::font(),
            lang::settings::for_markdown_source_only(),
            choices(
                [false, true]
                    .map(|menlo| {
                        (
                            SourceSettings::font(menlo).into(),
                            SourceSettings { menlo, ..s },
                        )
                    })
                    .to_vec(),
            ),
            p,
        ))
        .child(setting_row(
            lang::settings::size(),
            lang::settings::in_points(),
            choices(
                SourceSettings::SIZES
                    .map(|size| (size.to_string().into(), SourceSettings { size, ..s }))
                    .to_vec(),
            ),
            p,
        ))
        .child(setting_row(
            lang::settings::appearance(),
            lang::settings::use_the_window_theme_or_a(),
            choices(
                [
                    (lang::common::window(), None),
                    (lang::settings::light(), Some(false)),
                    (lang::settings::dark(), Some(true)),
                ]
                .map(|(label, dark)| (label.into(), SourceSettings { dark, ..s }))
                .to_vec(),
            ),
            p,
        ))
        .child(setting_row(
            lang::settings::line_numbers(),
            lang::settings::count_each_wrapped_line_once(),
            toggle(lang::settings::line_numbers(), s.line_numbers, |s, v| {
                s.line_numbers = v
            }),
            p,
        ))
        .child(setting_row(
            lang::settings::cursor_position(),
            lang::settings::show_the_line_and_column_below(),
            toggle(lang::settings::cursor_position(), s.status, |s, v| {
                s.status = v
            }),
            p,
        ))
        .into_any_element()
}

/// What makes a note easier to write in (the plan, section 3.41).
fn writing(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let typewriter = Switch::new("typewriter")
        .accessibility_label(lang::settings::typewriter_scrolling())
        .checked(model.typewriter)
        .color(palette.secondary)
        .on_click(|_, window, cx| {
            window.dispatch_action(Box::new(ToggleTypewriter), cx);
        });
    let dimming = Switch::new("dim-paragraphs")
        .accessibility_label(lang::settings::dim_other_paragraphs())
        .checked(model.dim_paragraphs)
        .color(palette.secondary)
        .on_click(|_, window, cx| {
            window.dispatch_action(Box::new(ToggleDimming), cx);
        });
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(setting_row(
            lang::settings::typewriter_scrolling(),
            lang::settings::keep_the_line_you_are_writing(),
            typewriter,
            palette,
        ))
        .child(setting_row(
            lang::settings::dim_other_paragraphs(),
            lang::settings::fade_all_but_the_paragraph_you(),
            dimming,
            palette,
        ))
        .into_any_element()
}

/// Spell checking in the note editor (the plan, section 3.11), and the text replacements of
/// macOS (section 3.41).
fn spelling(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let switch = Switch::new("spell-check")
        .accessibility_label(lang::settings::check_spelling_while_typing())
        .checked(model.spell_check)
        .color(palette.secondary)
        .on_click(|on, window, cx| {
            window.dispatch_action(Box::new(SetSpellChecking { on: *on }), cx);
        });
    let replacements = Switch::new("text-replacements")
        .accessibility_label(lang::settings::use_your_text_replacements())
        .checked(model.text_replacements)
        .color(palette.secondary)
        .on_click(|on, window, cx| {
            window.dispatch_action(Box::new(SetTextReplacements { on: *on }), cx);
        });
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(setting_row(
            lang::settings::check_spelling_while_typing(),
            lang::settings::uses_the_macos_spelling_checker_and(),
            switch,
            palette,
        ))
        .child(setting_row(
            lang::settings::use_your_text_replacements(),
            lang::settings::the_ones_in_system_settings_keyboard(),
            replacements,
            palette,
        ))
        .into_any_element()
}

/// The icon in the menu bar (the plan, decision 27).
fn menu_bar(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let switch = Switch::new("menu-bar-icon")
        .accessibility_label(lang::settings::show_russ_md_in_the_menu())
        .checked(model.menu_bar_icon)
        .color(palette.secondary)
        .on_click(|on, window, cx| {
            window.dispatch_action(Box::new(SetMenuBarIcon { on: *on }), cx);
        });
    setting_row(
        lang::settings::show_russ_md_in_the_menu(),
        lang::settings::a_click_opens_a_quick_entry(),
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
        .accessibility_label(lang::common::open_in_russ_md_after_saving())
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
            lang::settings::save_to(),
            lang::settings::where_the_box_saves_to_when(),
            destinations,
            palette,
        ))
        .child(setting_row(
            lang::common::open_in_russ_md_after_saving(),
            lang::settings::whether_the_box_starts_with_this(),
            open_after,
            palette,
        ))
        .into_any_element()
}

/// Whether todos that are due are said, and when the day's are.
fn todo_reminders(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let on = Switch::new("todo-reminders")
        .accessibility_label(lang::settings::remind_me_of_todos_that_are())
        .checked(model.todo_reminders)
        .color(palette.secondary)
        .on_click(|on, window, cx| {
            window.dispatch_action(Box::new(SetTodoReminders { on: *on }), cx);
        });
    let now = model.reminder_time;
    let time = button_labelled("reminder-time", due::clock(now).into(), None, palette)
        .aria_label(lang::settings::the_days_todos_at(due::clock(now)))
        .text_color(palette.fg)
        .flex()
        .items_center()
        .gap(px(6.))
        .child(svg_icon(Icon::ChevronDown, 10., palette.secondary))
        .on_click(move |event, window, cx| {
            let entries = preferences::reminder_times(now)
                .into_iter()
                .map(|time| Entry::ticked(due::clock(time), time == now, SetReminderTime { time }))
                .collect();
            menus::show(entries, event.position(), window, cx);
        });
    let before = model.reminder_ahead;
    let ahead = button_labelled("reminder-ahead", ahead_label(before).into(), None, palette)
        .aria_label(lang::settings::a_todo_with_a_time(ahead_label(before)))
        .text_color(palette.fg)
        .flex()
        .items_center()
        .gap(px(6.))
        .child(svg_icon(Icon::ChevronDown, 10., palette.secondary))
        .on_click(move |event, window, cx| {
            let entries = preferences::aheads(before)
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
        lang::settings::try_it(),
        Some(Box::new(TryReminder)),
        palette,
    );
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(setting_row(
            lang::settings::remind_me_of_todos_that_are(),
            lang::settings::in_a_notification_while_the_app(),
            on,
            palette,
        ))
        .children(model.todo_reminders.then(|| {
            setting_row(
                lang::settings::the_days_todos_at_label(),
                lang::settings::one_reminder_for_everything_due_that(),
                time,
                palette,
            )
        }))
        .children(model.todo_reminders.then(|| {
            setting_row(
                lang::settings::a_todo_with_a_time_label(),
                lang::settings::has_a_reminder_of_its_own(),
                ahead,
                palette,
            )
        }))
        .children(model.todo_reminders.then(|| {
            setting_row(
                lang::settings::see_a_reminder(),
                lang::settings::if_nothing_appears_look_in_system(),
                try_one,
                palette,
            )
        }))
        .into_any_element()
}

/// The columns of the board between To do and Done (the plan, section 3.14).
fn board_columns(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let (about, colour): (SharedString, _) = match &model.columns_refused {
        Some(refused) => (refused.clone(), palette.status(Status::Warning).mark),
        None => (
            lang::settings::the_columns_between_to_do_and().into(),
            palette.secondary,
        ),
    };
    labelled_row(
        lang::settings::columns(),
        caption(about, palette).text_color(colour),
        named_field(&model.columns_input, lang::settings::columns(), palette),
    )
    .into_any_element()
}

/// What can be written in a todo to say when it is due. A click copies one.
fn todo_words(model: &Model) -> AnyElement {
    let palette = &model.palette;
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(caption(
            lang::settings::write_these_at_the_end_of(),
            palette,
        ))
        .child(
            div().flex().flex_wrap().mx(px(-6.)).children(
                preferences::todo_words()
                    .map(|(word, about)| copied_word(word, about.to_owned(), palette)),
            ),
        )
        .into_any_element()
}

/// The notes folder: where it is, what it holds, and the way to change it.
/// What each system-wide shortcut is for, under its name.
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
                lang::settings::press_the_new_shortcut_turns_it().into(),
                palette.secondary,
            )
        } else if let Some(problem) = row.problem.clone().filter(|_| row.keys.is_some()) {
            (problem, warning)
        } else {
            (preferences::purpose(hotkey).into(), palette.secondary)
        };
        let keys: SharedString = if row.recording {
            lang::settings::press_keys().into()
        } else {
            row.keys
                .clone()
                .unwrap_or_else(|| lang::settings::off().into())
        };
        let recorder = div()
            .id(("hotkey", index))
            .role(Role::Button)
            .aria_label(lang::settings::said_shortcut(hotkey.label()))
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
                        .child(button(
                            ("hotkey-reset", index),
                            lang::settings::reset(),
                            reset,
                            palette,
                        )),
                ),
        );
    }
    if !model.hotkeys_in_use {
        rows = rows.child(caption(lang::settings::this_run_of_the_app_is(), palette));
    }
    rows.into_any_element()
}

fn folder(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let mut pane = div().flex().flex_col().gap(px(10.));
    match &model.folder {
        Some(folder) => {
            let holds = match model.counts {
                Some((notes, folders)) => lang::common::notes_in_folders(
                    lang::settings::folders(folders),
                    lang::common::notes(notes),
                ),
                None => lang::settings::counting().to_owned(),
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
                        lang::common::show_in_finder(),
                        Some(Box::new(RevealInFinder {
                            path: folder.clone(),
                        })),
                        palette,
                    ))
                    .child(button(
                        "change-notes-folder",
                        if model.choosing {
                            lang::common::cancel()
                        } else {
                            lang::settings::change()
                        },
                        Some(Box::new(ChangeNotesFolder)),
                        palette,
                    )),
            );
        }
        None => {
            pane = pane.child(caption(
                lang::settings::no_folder_has_been_chosen_yet(),
                palette,
            ));
        }
    }
    pane = pane.child(caption(
        lang::settings::changing_the_folder_never_moves_or(),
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
                    .children(
                        (!exists).then(|| caption(lang::settings::not_created_yet(), palette)),
                    ),
            )
            .child(button(
                (id, 1usize),
                lang::common::show_in_finder(),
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
        .child(row(
            "settings-path",
            lang::common::settings_label(),
            &model.data_dir,
        ))
        .child(row("cache-path", lang::settings::cache(), &model.cache_dir))
        .child(caption(
            lang::settings::nothing_of_s_is_stored_in(russmd_core::APP_NAME),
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
            button_shown = Some((lang::settings::install(), install()));
            (
                lang::settings::puts_the_command_in_usr_local().into(),
                quiet,
            )
        }
        Found::Link(Link::Here) => {
            let remove = Box::new(RemoveCommand) as Box<dyn Action>;
            button_shown = Some((lang::settings::remove(), Some(remove)));
            (
                lang::settings::installed_in_usr_local_bin_it().into(),
                quiet,
            )
        }
        Found::Link(Link::Homebrew) => (
            lang::settings::installed_by_homebrew_which_keeps_it().into(),
            quiet,
        ),
        Found::Link(Link::Taken(at)) => {
            button_shown = Some((lang::settings::install(), None));
            (
                lang::settings::there_is_something_else_called_russmd(at.display()).into(),
                warning,
            )
        }
        Found::NotInstalled => {
            button_shown = Some((lang::settings::install(), None));
            (
                lang::settings::only_the_installed_app_can_install().into(),
                quiet,
            )
        }
        Found::Translocated => {
            button_shown = Some((lang::settings::install(), None));
            (
                lang::settings::macos_is_running_this_copy_from().into(),
                warning,
            )
        }
    };
    let (about, colour) = match &terminal.problem {
        Some(problem) => (lang::settings::nothing_was_changed(problem).into(), warning),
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
            lang::settings::use_your_notes_from_a_terminal(),
            caption(about, palette).text_color(colour),
            div().children(control),
        ))
        .child(code_box(
            "terminal-examples",
            lang::settings::russmd_your_notes_todos_and_links(),
            palette,
        ))
        .into_any_element()
}

/// Which columns the terminal version opens with.
fn terminal_columns(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let sidebar = Switch::new("terminal-sidebar")
        .accessibility_label(lang::settings::show_the_sidebar_in_the_terminal())
        .checked(model.terminal.sidebar)
        .color(palette.secondary)
        .on_click(|on, window, cx| {
            window.dispatch_action(Box::new(SetTerminalSidebar { on: *on }), cx);
        });
    let list = Switch::new("terminal-list")
        .accessibility_label(lang::settings::show_the_list_in_the_terminal())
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
            lang::settings::show_the_sidebar(),
            lang::settings::press_b_in_the_terminal_to(),
            sidebar,
            palette,
        ))
        .child(setting_row(
            lang::settings::show_the_list(),
            lang::settings::press_v_to_show_or_hide(),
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
        .accessibility_label(lang::settings::use_the_apps_theme())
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
            lang::settings::use_the_apps_theme(),
            lang::settings::when_this_is_off_the_terminal(),
            switch,
            palette,
        ))
        .children(
            (!follows).then(|| previews(model, ThemeSlot::Terminal, &model.terminal.theme, None)),
        )
        .child(caption(
            lang::settings::this_is_for_what_russmd_opens(),
            palette,
        ))
        .into_any_element()
}

// ----- AI access (the plan, section 3.10) ------------------------------------------------

/// The switch, and what turning it on means.
fn ai_switch(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let switch = Switch::new("ai-access")
        .accessibility_label(lang::settings::let_ai_assistants_use_your_notes())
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
            lang::settings::let_ai_assistants_use_your_notes(),
            lang::settings::off_until_you_turn_it_on(),
            switch,
            palette,
        ))
        .child(caption(
            lang::settings::anything_an_assistant_reads_from_your(russmd_core::APP_NAME),
            palette,
        ))
        // The plan, section 3.30: the command acts as the user, and has no such limits.
        .child(caption(
            lang::settings::the_limits_below_are_for_what(),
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
            lang::settings::no_level_lets_an_assistant_delete()
        } else {
            lang::settings::no_level_lets_an_assistant_delete_a_note_earlier_versions()
        },
        palette,
    ))
    .into_any_element()
}

/// Every folder, with a switch that keeps it from assistants.
fn ai_private(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let mut rows = div().flex().flex_col().gap(px(10.)).child(caption(
        lang::settings::an_assistant_never_lists_searches_or(),
        palette,
    ));
    if !model.ai.has_folder {
        return rows
            .child(caption(
                lang::settings::no_notes_folder_has_been_chosen(),
                palette,
            ))
            .into_any_element();
    }
    if model.ai.folders.is_empty() {
        return rows
            .child(caption(
                lang::settings::there_are_no_folders_to_keep(),
                palette,
            ))
            .into_any_element();
    }
    for (index, row) in model.ai.folders.iter().enumerate() {
        let folder = row.rel.clone();
        let (name, note) = (row.name(), row.about());
        let switch = Switch::new(("ai-private", index))
            .accessibility_label(lang::settings::keep_private(&name))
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
                        .child(div().truncate().child(name))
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
            lang::settings::where_an_assistant_puts_a_note().into(),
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
            lang::common::folder_name(),
            caption(about, palette).text_color(colour),
            field,
        ))
        .child(labelled_row(
            lang::settings::instructions(),
            caption(
                if model.ai.instructions {
                    lang::settings::is_handed_to_every_assistant_when(note_path(&instructions))
                } else {
                    lang::settings::is_not_there_yet_once_made(note_path(&instructions))
                },
                palette,
            ),
            button(
                "open-instructions",
                if model.ai.instructions {
                    lang::common::open()
                } else {
                    lang::settings::create()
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
                lang::settings::the_server_was_not_found_beside(clients::SERVER_PROGRAM),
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
            None => (
                lang::settings::looking().into(),
                palette.secondary,
                None,
                None,
            ),
            Some(State::Absent) => (
                lang::settings::not_found_on_this_mac().into(),
                palette.secondary,
                Some((lang::settings::connect(), None)),
                None,
            ),
            Some(State::NotConnected) => (
                lang::settings::not_connected().into(),
                palette.secondary,
                Some((lang::settings::connect(), able.then(connect))),
                None,
            ),
            Some(State::Connected) => (
                lang::settings::connected().into(),
                palette.secondary,
                Some((lang::settings::disconnect(), able.then(disconnect))),
                None,
            ),
            Some(State::Elsewhere { command }) => (
                lang::settings::set_up_to_start_another_copy(command).into(),
                warning,
                Some((lang::settings::repair(), able.then(connect))),
                Some((lang::settings::disconnect(), able.then(disconnect))),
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
                        lang::settings::the_claude_command_was_not_found(),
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
            lang::settings::another_assistant(),
            caption(
                copied.unwrap_or_else(|| lang::settings::cursor_vs_code_and_most_others().into()),
                palette,
            ),
            button(
                "copy-snippet",
                lang::common::copy(),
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
    let (about, shown) = (pending.about(), pending.shows(server));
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
                    pending.verb(),
                    Some(Box::new(ConfirmClientChange)),
                    palette,
                ))
                .child(button(
                    "cancel-client-change",
                    lang::common::cancel(),
                    Some(Box::new(CancelClientChange)),
                    palette,
                )),
        )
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
            .aria_description(lang::settings::not_available_now())
            .text_color(palette.muted),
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

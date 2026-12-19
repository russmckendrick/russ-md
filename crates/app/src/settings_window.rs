//! The Settings window (the plan, section 3.12; the design document, section 7.10).
//!
//! It is GPUI Kit's `Settings` component, a sidebar of panes beside the pane on show,
//! wearing the theme. Four panes exist so far, Appearance, Editor, Shortcuts and Notes
//! folder; the others arrive with the milestones that need them. Nothing here changes a setting itself:
//! every control dispatches a named action, and `actions::register` holds the handlers.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::{
    Action, AnyElement, AnyWindowHandle, App, AppContext, Bounds, Context, Div, ElementId, Entity,
    FocusHandle, FontWeight, Global, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    Render, SharedString, Stateful, StatefulInteractiveElement, Styled, Subscription, TaskExt,
    TitlebarOptions, WeakEntity, Window, WindowAppearance, WindowBounds, WindowOptions,
    component::IconName,
    component::group_box::GroupBoxVariant,
    component::setting::{SettingGroup, SettingItem, SettingPage, Settings},
    component::slider::{Slider, SliderEvent, SliderState},
    component::switch::Switch,
    component::text::TextView,
    div, point, px, relative, size,
};
use russmd_core::locations::{self, Location};
use russmd_core::settings::{GLASS_DEFAULT, GLASS_MAX, GLASS_MIN, GLASS_STEP, Hotkey, ThemeSlot};
use russmd_core::shortcut::{Refused, Shortcut};
use russmd_core::theme::{self as themes, Accent, Appearance, Status, ThemeInfo, ThemeTokens};

use crate::actions::{
    CancelHotkeyRecording, ChangeNotesFolder, RecordHotkey, ResetGlass, ResetHotkey,
    RevealInFinder, SetAccent, SetExportInCurrentTheme, SetFollowSystem, SetGlass, SetHotkey,
    SetMenuBarIcon, SetSpellChecking, SetTheme,
};
use crate::folder_choice;
use crate::hotkeys::{self, Hotkeys};
use crate::session::Session;
use crate::theme::{self, Palette, SANS};
use crate::workspace::LibraryCounts;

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
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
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

        SettingsView {
            choosing: false,
            locations: None,
            existing: Vec::new(),
            glass,
            recording: None,
            refused: None,
            focus,
            _subscriptions: vec![
                // The main window does this too, but it may have been closed.
                cx.observe_window_appearance(window, |_, _, cx| theme::refresh(cx)),
                cx.observe_window_activation(window, |this, window, cx| {
                    if window.is_window_active() {
                        theme::refresh_if_system_changed(cx);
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
                    cx.notify();
                }),
                cx.observe_global::<Palette>(|_, cx| cx.notify()),
                cx.observe_global::<LibraryCounts>(|_, cx| cx.notify()),
            ],
        }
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
            fixed_theme: fixed.theme_in_use(system).id,
            light_theme: following.theme_in_use(Appearance::Light).id,
            dark_theme: following.theme_in_use(Appearance::Dark).id,
            accent: session.settings.accent,
            accent_applies: in_use.uses_accent,
            appearance: in_use.appearance,
            glass: self.glass.clone(),
            glass_percent: session_glass(cx),
            reduce_transparency: Palette::global(cx).reduce_transparency,
            spell_check: session.settings.spell_check,
            export_in_current_theme: session.settings.export_in_current_theme,
            menu_bar_icon: session.settings.menu_bar_icon,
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
        }
    }
}

struct Model {
    palette: Palette,
    follow_system: bool,
    fixed_theme: &'static str,
    light_theme: &'static str,
    dark_theme: &'static str,
    accent: Accent,
    /// Whether the theme in use takes the accent setting.
    accent_applies: bool,
    /// Of the theme in use: the swatches show the accents as that theme would.
    appearance: Appearance,
    glass: Entity<SliderState>,
    /// The glass setting, in percent.
    glass_percent: u8,
    /// macOS Reduce Transparency is on, so the glass is solid whatever the setting.
    reduce_transparency: bool,
    spell_check: bool,
    export_in_current_theme: bool,
    menu_bar_icon: bool,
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

        let appearance = SettingPage::new("Appearance")
            .icon(IconName::Palette)
            .resettable(false)
            .group(group("Theme".into(), theme_picker))
            .group(group("Accent".into(), accent_row))
            .group(group("Window".into(), window_controls))
            .group(group("Exports".into(), exports));
        let editor = SettingPage::new("Editor")
            .icon(IconName::FileText)
            .resettable(false)
            .group(group("Spelling".into(), spelling));
        let shortcuts = SettingPage::new("Shortcuts")
            .icon(IconName::Settings)
            .resettable(false)
            .group(group("Anywhere on this Mac".into(), shortcuts))
            .group(group("Menu bar".into(), menu_bar));
        let notes_folder = SettingPage::new("Notes folder")
            .icon(IconName::Folder)
            .resettable(false)
            .group(group("Current folder".into(), folder))
            .group(group(
                format!("{}’s own files", russmd_core::APP_NAME).into(),
                own_files,
            ));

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
                        .page(appearance)
                        .page(editor)
                        .page(shortcuts)
                        .page(notes_folder),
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

    let row = |slot: ThemeSlot, chosen: &'static str, only: Option<Appearance>| {
        div().flex().flex_wrap().gap(px(10.)).children(
            themes::built_in()
                .iter()
                .filter(|theme| only.is_none_or(|appearance| theme.appearance == appearance))
                .map(|theme| preview(theme, slot, theme.id == chosen, model)),
        )
    };
    let mut picker = div().flex().flex_col().gap(px(14.)).child(heading);
    if follow {
        // The two choices sit side by side, light on the left as in System Settings.
        let column = |label: &'static str, row| {
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(caption(label, palette))
                .child(row)
        };
        picker = picker.child(
            div()
                .flex()
                .items_start()
                .gap(px(16.))
                .child(column(
                    "When macOS is light",
                    row(ThemeSlot::Light, model.light_theme, Some(Appearance::Light)),
                ))
                .child(column(
                    "When macOS is dark",
                    row(ThemeSlot::Dark, model.dark_theme, Some(Appearance::Dark)),
                )),
        );
    } else {
        picker = picker.child(row(ThemeSlot::Fixed, model.fixed_theme, None));
    }
    picker.into_any_element()
}

/// One theme, drawn small in its own colours: the glass with the marks of a sidebar, and
/// the sheet with a title and three lines of text.
fn preview(theme: &'static ThemeInfo, slot: ThemeSlot, chosen: bool, model: &Model) -> AnyElement {
    let palette = &model.palette;
    let Some(tokens) = ThemeTokens::built_in(theme.id, model.accent) else {
        return div().into_any_element();
    };
    let colours = Palette::new(&tokens);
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
    };
    div()
        .id(ElementId::from((ElementId::from(slot_id), theme.id)))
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
                .child(theme.name),
        )
        .on_click(move |_, window, cx| {
            window.dispatch_action(
                Box::new(SetTheme {
                    slot,
                    theme: theme.id.into(),
                }),
                cx,
            );
        })
        .into_any_element()
}

/// The seven accents, as the theme in use shows them.
fn accent_row(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let applies = model.accent_applies;
    let swatches = Accent::ALL.into_iter().enumerate().map(|(index, accent)| {
        let chosen = accent == model.accent;
        let swatch = div()
            .id(("accent", index))
            .p(px(2.))
            .rounded_full()
            .border_2()
            .border_color(if chosen {
                palette.fg
            } else {
                palette.bg.opacity(0.)
            })
            .child(
                div()
                    .size(px(SWATCH))
                    .rounded_full()
                    .bg(theme::solid(accent.colour(model.appearance))),
            );
        if applies {
            swatch.on_click(move |_, window, cx| {
                window.dispatch_action(Box::new(SetAccent { accent }), cx);
            })
        } else {
            swatch
        }
    });
    let row = div()
        .flex()
        .items_center()
        .gap(px(6.))
        .children(swatches)
        .child(
            div()
                .ml(px(8.))
                .text_size(px(12.))
                .text_color(palette.secondary)
                .child(model.accent.label()),
        );
    if applies {
        row.into_any_element()
    } else {
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(row.opacity(0.4))
            .child(caption("This theme has an accent of its own", palette))
            .into_any_element()
    }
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
            div()
                .w(px(SLIDER_WIDTH))
                .child(Slider::new(&model.glass).disabled(solid)),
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

/// Spell checking in the note editor (the plan, section 3.11).
fn spelling(model: &Model) -> AnyElement {
    let palette = &model.palette;
    let switch = Switch::new("spell-check")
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

/// The notes folder: where it is, what it holds, and the way to change it.
/// What each system-wide shortcut is for, under its name.
fn hotkey_purpose(hotkey: Hotkey) -> &'static str {
    match hotkey {
        Hotkey::Capture => "Opens the capture panel over any app",
        Hotkey::Today => "Brings up today’s note, ready to type",
    }
}

/// The Shortcuts pane: the two system-wide shortcuts, each with the keys it has. A click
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

/// One setting: its name and a line about it at the left, its control at the right.
fn setting_row(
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

fn caption(text: impl Into<SharedString>, palette: &Palette) -> Div {
    div()
        .text_size(px(12.))
        .line_height(relative(1.45))
        .text_color(palette.secondary)
        .child(text.into())
}

/// A plain push button. Without an action it is drawn as unavailable.
fn button(
    id: impl Into<ElementId>,
    label: &'static str,
    action: Option<Box<dyn Action>>,
    palette: &Palette,
) -> Stateful<Div> {
    let button = div()
        .id(id)
        .flex_none()
        .h(px(26.))
        .px(px(11.))
        .flex()
        .items_center()
        .rounded(px(6.))
        .bg(palette.field)
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .child(label);
    match action {
        Some(action) => button
            .text_color(palette.fg)
            .hover(|style| style.bg(palette.selection))
            .active(|style| style.bg(palette.pressed))
            .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx)),
        None => button.text_color(palette.muted),
    }
}

fn counted(count: usize, one: &str, many: &str) -> String {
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
    fn counts_read_naturally() {
        assert_eq!(counted(0, "note", "notes"), "0 notes");
        assert_eq!(counted(1, "note", "notes"), "1 note");
        assert_eq!(counted(15, "folder", "folders"), "15 folders");
    }
}

//! Spike 2: `global-hotkey` beside GPUI's event loop, and a floating capture panel.
//!
//! Registers the plan's default hotkeys (control-option-space for the panel,
//! control-option-T for the main window) and logs what happens to standard error.
//! Set SPIKE_SELF_TEST=1 to open the panel on a timer as well, so the panel's native
//! state can be checked without a key press.
//!
//! Throwaway code. Findings are in docs/development/spikes.md.

use std::time::{Duration, Instant};

use global_hotkey::{
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    hotkey::{Code, HotKey, Modifiers},
};
use gpui_kit::{
    App, AppContext, Bounds, Context, Entity, Global, InteractiveElement, IntoElement, KeyBinding,
    ParentElement, Render, Styled, TaskExt, TitlebarOptions, Window, WindowBackgroundAppearance,
    WindowBounds, WindowHandle, WindowKind, WindowOptions, actions,
    base::Root,
    component::{
        ActiveTheme,
        input::{Textarea, TextareaState},
    },
    div, point, px, size,
};
use objc2::{class, msg_send, runtime::AnyObject};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

actions!(spike, [ClosePanel, AddToToday, Quit]);

/// App-wide state for the spike.
struct Capture {
    /// Text typed into the panel and not yet sent (kept across Esc, as the plan asks).
    draft: String,
    panel: Option<WindowHandle<Root>>,
    main: Option<gpui_kit::AnyWindowHandle>,
}

impl Global for Capture {}

struct MainWindow;

impl Render for MainWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(format!(
                "Main window. Active: {}. Press control-option-space for the panel.",
                window.is_window_active()
            ))
    }
}

struct Panel {
    input: Entity<TextareaState>,
    opened: Instant,
    reported: bool,
}

impl Panel {
    fn close(&mut self, _: &ClosePanel, window: &mut Window, cx: &mut Context<Self>) {
        let draft = self.input.read(cx).value().to_string();
        eprintln!("panel: esc, keeping draft {draft:?}");
        cx.global_mut::<Capture>().draft = draft;
        cx.global_mut::<Capture>().panel = None;
        window.remove_window();
    }

    fn add(&mut self, _: &AddToToday, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value().to_string();
        eprintln!("panel: cmd-enter, would append to today's note: {text:?}");
        cx.global_mut::<Capture>().draft.clear();
        cx.global_mut::<Capture>().panel = None;
        window.remove_window();
    }
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.reported {
            self.reported = true;
            let opened = self.opened;
            eprintln!(
                "panel: first render {:?} after the request",
                opened.elapsed()
            );
            window.on_next_frame(move |window, _| {
                eprintln!(
                    "panel: first frame presented {:?} after the request; {}",
                    opened.elapsed(),
                    native_state(window)
                );
            });
        }
        div()
            .id("panel")
            .key_context("CapturePanel")
            .on_action(cx.listener(Self::close))
            .on_action(cx.listener(Self::add))
            .size_full()
            .rounded(px(18.))
            .bg(cx.theme().background.opacity(0.82))
            .border_1()
            .border_color(cx.theme().foreground.opacity(0.1))
            .p(px(22.))
            .child(
                Textarea::new(&self.input)
                    .appearance(false)
                    .bordered(false)
                    .text_size(px(19.))
                    .h_full(),
            )
    }
}

/// What AppKit says about a GPUI window and about the app.
fn native_state(window: &Window) -> String {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return "no native handle".into();
    };
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return "not an AppKit window".into();
    };
    let view = handle.ns_view.as_ptr().cast::<AnyObject>();
    // SAFETY: `view` is the live NSView of a GPUI window and this runs on the main thread.
    unsafe {
        let native: *mut AnyObject = msg_send![view, window];
        let level: isize = msg_send![native, level];
        let key: bool = msg_send![native, isKeyWindow];
        let main: bool = msg_send![native, isMainWindow];
        let visible: bool = msg_send![native, isVisible];
        let behaviour: usize = msg_send![native, collectionBehavior];
        let mask: usize = msg_send![native, styleMask];
        let is_panel: bool = msg_send![native, isKindOfClass: class!(NSPanel)];
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let app_active: bool = msg_send![app, isActive];
        format!(
            "native: panel_class={is_panel} level={level} key={key} main={main} visible={visible} \
             collection_behaviour={behaviour:#x} (all_spaces={} full_screen_auxiliary={}) \
             style_mask={mask:#x} (nonactivating={}) app_active={app_active}",
            behaviour & 0x1 != 0,
            behaviour & 0x100 != 0,
            mask & 0x80 != 0,
        )
    }
}

/// The name of the frontmost application, as NSWorkspace reports it.
fn frontmost() -> String {
    // SAFETY: plain AppKit getters on the main thread.
    unsafe {
        let workspace: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
        let app: *mut AnyObject = msg_send![workspace, frontmostApplication];
        if app.is_null() {
            return "none".into();
        }
        let pid: i32 = msg_send![app, processIdentifier];
        format!(
            "frontmost pid={pid} ({})",
            if pid == std::process::id() as i32 {
                "this app"
            } else {
                "another app"
            }
        )
    }
}

/// Sends a window behind every other window, so the spike can tell whether opening the
/// panel pulls it forward again.
fn order_back(window: &Window) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return;
    };
    let view = handle.ns_view.as_ptr().cast::<AnyObject>();
    // SAFETY: as in `native_state`.
    unsafe {
        let native: *mut AnyObject = msg_send![view, window];
        let _: () = msg_send![native, orderBack: std::ptr::null_mut::<AnyObject>()];
    }
}

fn toggle_panel(requested: Instant, cx: &mut App) {
    if let Some(panel) = cx.global_mut::<Capture>().panel.take() {
        let _ = panel.update(cx, |_, window, cx| {
            // Same as Esc: keep the draft.
            window.dispatch_action(Box::new(ClosePanel), cx);
        });
        return;
    }
    let display = cx.primary_display();
    let screen = display
        .as_ref()
        .map(|display| display.bounds())
        .unwrap_or_else(|| Bounds::new(point(px(0.), px(0.)), size(px(1440.), px(900.))));
    let panel_size = size(px(580.), px(170.));
    let origin = point(
        screen.origin.x + (screen.size.width - panel_size.width) / 2.,
        screen.origin.y + screen.size.height * 0.22,
    );
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(origin, panel_size))),
        titlebar: None,
        kind: WindowKind::PopUp,
        focus: true,
        show: true,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Blurred,
        display_id: display.map(|display| display.id()),
        ..Default::default()
    };
    let draft = cx.global::<Capture>().draft.clone();
    let task = gpui_kit::open_window(options, cx, move |window, cx| {
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Capture a thought")
                .default_value(draft)
        });
        input.update(cx, |input, cx| input.focus(window, cx));
        cx.new(|_| Panel {
            input,
            opened: requested,
            reported: false,
        })
    });
    cx.spawn(async move |cx| {
        let (window, _) = task.await?;
        cx.update(|cx| {
            cx.global_mut::<Capture>().panel = window.downcast::<Root>();
            if let Some(main) = cx.global::<Capture>().main {
                let _ = main.update(cx, |_, window, _| {
                    eprintln!(
                        "main window after the panel opened: {}",
                        native_state(window)
                    );
                    window.refresh();
                });
            }
        });
        gpui_kit::Result::<()>::Ok(())
    })
    .detach_and_log_err(cx);
}

fn show_main(cx: &mut App) {
    cx.activate(true);
    if let Some(main) = cx.global::<Capture>().main {
        let _ = main.update(cx, |_, window, _| {
            window.activate_window();
            eprintln!("main window brought forward: {}", native_state(window));
        });
    }
}

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx: &mut App| {
            gpui_kit::init(cx);
            cx.set_global(Capture {
                draft: String::new(),
                panel: None,
                main: None,
            });
            cx.bind_keys([
                KeyBinding::new("escape", ClosePanel, Some("CapturePanel")),
                KeyBinding::new("cmd-enter", AddToToday, Some("CapturePanel")),
                KeyBinding::new("cmd-q", Quit, None),
            ]);
            cx.on_action(|_: &Quit, cx| cx.quit());

            // The manager must be created on the main thread, which this closure is on, and
            // must stay alive for as long as the hotkeys should work.
            let manager = match GlobalHotKeyManager::new() {
                Ok(manager) => manager,
                Err(error) => {
                    eprintln!("hotkey: could not create the manager: {error}");
                    return;
                }
            };
            let capture = HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::Space);
            let today = HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyT);
            for (name, hotkey) in [("capture", capture), ("today", today)] {
                match manager.register(hotkey) {
                    Ok(()) => eprintln!("hotkey: registered {name} (id {})", hotkey.id()),
                    Err(error) => eprintln!("hotkey: could not register {name}: {error}"),
                }
            }

            // The Carbon handler runs on the main thread inside GPUI's run loop. It cannot
            // reach `cx`, so it forwards into a channel that a foreground task awaits.
            let (sender, receiver) = async_channel::unbounded::<(GlobalHotKeyEvent, Instant)>();
            GlobalHotKeyEvent::set_event_handler(Some(move |event| {
                let _ = sender.try_send((event, Instant::now()));
            }));
            let (capture_id, today_id) = (capture.id(), today.id());
            cx.spawn(async move |cx| {
                // Keep the manager alive for the life of the app.
                let _manager = manager;
                while let Ok((event, at)) = receiver.recv().await {
                    eprintln!(
                        "hotkey: event id={} state={:?}, reached GPUI {:?} after the handler",
                        event.id,
                        event.state,
                        at.elapsed()
                    );
                    if event.state != HotKeyState::Pressed {
                        continue;
                    }
                    cx.update(|cx| {
                        if event.id == capture_id {
                            toggle_panel(at, cx);
                        } else if event.id == today_id {
                            show_main(cx);
                        }
                    });
                }
            })
            .detach();

            let bounds = Bounds::centered(None, size(px(900.), px(560.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Spike 2: main window".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            let task = gpui_kit::open_window(options, cx, |_, cx| cx.new(|_| MainWindow));
            let self_test = std::env::var_os("SPIKE_SELF_TEST").is_some();
            cx.spawn(async move |cx| {
                let (main, _) = task.await?;
                cx.update(|cx| {
                    cx.global_mut::<Capture>().main = Some(main);
                    let _ = main.update(cx, |_, window, _| {
                        eprintln!("main window at start: {}", native_state(window));
                    });
                });
                if self_test {
                    cx.background_executor()
                        .timer(Duration::from_millis(1500))
                        .await;
                    cx.update(|cx| {
                        let _ = main.update(cx, |_, window, _| {
                            order_back(window);
                            eprintln!(
                                "self test: main window sent to the back; {}; {}",
                                native_state(window),
                                frontmost()
                            );
                        });
                    });
                    cx.background_executor()
                        .timer(Duration::from_millis(1500))
                        .await;
                    eprintln!("self test: opening the panel without a key press");
                    cx.update(|cx| toggle_panel(Instant::now(), cx));
                    cx.background_executor()
                        .timer(Duration::from_millis(1500))
                        .await;
                    cx.update(|cx| {
                        let _ = main.update(cx, |_, window, _| {
                            eprintln!(
                                "self test: 1.5 s after the panel opened: main window {}; {}",
                                native_state(window),
                                frontmost()
                            );
                        });
                    });
                }
                gpui_kit::Result::<()>::Ok(())
            })
            .detach_and_log_err(cx);
        });
}

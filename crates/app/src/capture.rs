//! The capture panel (the plan, section 3.3; the design document, section 7.8): a small
//! floating panel over whatever app is in front, with a text area and nothing else.
//!
//! `⌘↩` adds what was typed to today's note under a time heading and closes the panel.
//! `⌥⌘↩` saves it as a new note in `Inbox/`. `Esc` closes the panel and keeps the text for
//! next time. The panel closes only once the text is saved: if it could not be, the panel
//! stays, says why, and the text is still in it.
//!
//! The panel is a macOS panel that does not make the app active, so the app the user was
//! in stays in front behind it. GPUI cannot hide a window and show it again, so the panel
//! is made each time it is asked for; the unsent text lives outside it, in [`Draft`], and
//! in a file in the app's own folder so that it outlasts the app.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{
    Animation, AnimationExt, AnyWindowHandle, App, AppContext, Bounds, Context, Entity, Global,
    InteractiveElement, IntoElement, KeyBinding, ParentElement, Render, SharedString, Styled,
    Subscription, Task, Window, WindowBackgroundAppearance, WindowBounds, WindowKind,
    WindowOptions,
    base::Root,
    component::input::{
        Copy, Cut, Escape, InputEvent, Paste, SelectAll, SpellChecker, Textarea, TextareaState,
    },
    div, ease_out_quint, point, px, relative, size,
};
use russmd_core::theme::Status;
use russmd_core::{daily, draft, markdown};

use crate::actions::{CaptureToInbox, CaptureToToday, CloseCapture, IgnoreSpelling};
use crate::document::{self, Outcome};
use crate::main_window;
use crate::menus::{self, Entry};
use crate::session::Session;
use crate::spelling::{PANEL, PanelChecker, Spelling};
use crate::system;
use crate::theme::{Palette, SANS, SERIF};
use crate::workspace;

/// The key context of the panel, for the keys that belong to it.
pub const KEY_CONTEXT: &str = "CapturePanel";

/// The design document, section 7.8.
const WIDTH: f32 = 580.;
const TEXT_SIZE: f32 = 19.;
const LINE_HEIGHT: f32 = 1.5;
const PAD_X: f32 = 26.;
const PAD_Y: f32 = 22.;
/// GPUI Kit's text area keeps this much room of its own round the text, across and down,
/// at its default size. The panel's padding is what is left to add.
const INPUT_PAD_X: f32 = 10.;
const INPUT_PAD_Y: f32 = 8.;
/// The text area's least height, padding included.
const LEAST_HEIGHT: f32 = 104.;
/// Two lines fit in that height.
const LEAST_ROWS: usize = 2;
/// After this many lines the text scrolls inside the panel.
const MOST_ROWS: usize = 12;
/// The footer: 11.5-point text, padded 10 above and below, under a hairline.
const FOOTER_HEIGHT: f32 = 37.;
/// How far down the screen the panel's top edge is, as a share of the screen's height:
/// the upper third, as the mockup places it.
const FROM_TOP: f32 = 0.2;
/// The design document, section 9.
const APPEAR: Duration = Duration::from_millis(120);
const DISAPPEAR: Duration = Duration::from_millis(80);
const RISE: f32 = 6.;

/// The panel's least height: what it opens at before the text has been measured.
fn least_height() -> f32 {
    LEAST_HEIGHT + FOOTER_HEIGHT
}

/// What was typed into the panel and not sent. It is kept while the app runs, whether or
/// not the panel is open, and in a file so that quitting does not lose it.
#[derive(Default)]
pub struct Draft {
    text: String,
    /// The write of the file in progress. The next one waits for it, so the file always
    /// ends up holding the latest text.
    saving: Option<Task<()>>,
}

impl Global for Draft {}

impl Draft {
    /// Keeps `text` as the unsent text, here and in the file, off the main thread.
    fn keep(text: String, cx: &mut App) {
        let draft = cx.default_global::<Draft>();
        if draft.text == text {
            return;
        }
        draft.text = text.clone();
        let previous = draft.saving.take();
        let dir = Session::global(cx).data_dir.clone();
        let saving = cx.background_spawn(async move {
            if let Some(previous) = previous {
                previous.await;
            }
            if let Err(error) = draft::save(&dir, &text) {
                eprintln!("russmd: {error}");
            }
        });
        cx.default_global::<Draft>().saving = Some(saving);
    }
}

/// The panel's window, while there is one.
#[derive(Default)]
struct Panel {
    window: Option<AnyWindowHandle>,
    opening: bool,
}

impl Global for Panel {}

/// Reads the text left unsent by the last run, and sets the panel's keys. Called once,
/// when the app starts.
pub fn init(cx: &mut App) {
    cx.set_global(Draft::default());
    let dir = Session::global(cx).data_dir.clone();
    let read = cx.background_spawn(async move { draft::load(&dir) });
    cx.spawn(async move |cx| {
        match read.await {
            Ok(text) => cx.update(|cx| {
                // Typed into before the file was read: what was typed is newer.
                let draft = cx.global_mut::<Draft>();
                if draft.text.is_empty() {
                    draft.text = text;
                }
            }),
            Err(error) => eprintln!("russmd: {error}"),
        }
    })
    .detach();

    cx.bind_keys([
        // In the text area `⌘↩` and `Esc` are GPUI Kit's own keys; the panel acts on what
        // they report. These are for when the keyboard is in the panel and not in the text.
        KeyBinding::new("cmd-enter", CaptureToToday, Some(KEY_CONTEXT)),
        KeyBinding::new("alt-cmd-enter", CaptureToInbox, Some(KEY_CONTEXT)),
        KeyBinding::new("escape", CloseCapture, Some(KEY_CONTEXT)),
    ]);
}

/// The panel's window, if it is open.
fn open_panel(cx: &mut App) -> Option<AnyWindowHandle> {
    let window = cx.default_global::<Panel>().window?;
    if window.update(cx, |_, _, _| ()).is_ok() {
        Some(window)
    } else {
        cx.default_global::<Panel>().window = None;
        None
    }
}

/// Opens the panel, or closes it if it is open: the capture shortcut pressed again puts
/// it away, with what was typed kept.
pub fn toggle(cx: &mut App) {
    cx.defer(|cx| {
        if let Some(window) = open_panel(cx) {
            let _ = window.update(cx, |_, window, cx| {
                window.dispatch_action(Box::new(CloseCapture), cx);
            });
        } else {
            open(cx);
        }
    });
}

fn open(cx: &mut App) {
    // Without a notes folder there is nowhere to capture to: show the first-run choice.
    if Session::global(cx).notes_folder().is_none() {
        main_window::show(cx);
        return;
    }
    if std::mem::replace(&mut cx.default_global::<Panel>().opening, true) {
        return;
    }
    // On the main display, in its upper third and centred across it.
    let display = cx.primary_display();
    let screen = display
        .as_ref()
        .map(|display| display.visible_bounds())
        .unwrap_or_else(|| Bounds::new(point(px(0.), px(0.)), size(px(1440.), px(900.))));
    let origin = point(
        screen.origin.x + (screen.size.width - px(WIDTH)) / 2.,
        screen.origin.y + screen.size.height * FROM_TOP,
    );
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            origin,
            size(px(WIDTH), px(least_height())),
        ))),
        // No title bar. macOS gives a panel made this way its own rounded corners and
        // its own shadow.
        titlebar: None,
        // A panel that floats over other apps' windows, full-screen ones included, and
        // does not make this app the active one.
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
    let opened = gpui_kit::open_window(options, cx, |window, cx| {
        window.defer(cx, tint);
        cx.new(|cx| CaptureView::new(window, cx))
    });
    cx.spawn(async move |cx| {
        let opened = opened.await;
        cx.update(|cx| {
            let panel = cx.default_global::<Panel>();
            panel.opening = false;
            match opened {
                Ok((window, _)) => {
                    panel.window = Some(window);
                    let _ = window.update(cx, |_, window, cx| tint(window, cx));
                }
                Err(error) => eprintln!("russmd: could not open the capture panel: {error}"),
            }
        });
    })
    .detach();
}

/// Paints the panel's window with the capture-panel tint. GPUI Kit's root view would
/// otherwise fill it with the opaque background colour and hide the blur.
fn tint(window: &mut Window, cx: &mut App) {
    let tint = Palette::global(cx).capture_panel;
    if let Some(Some(root)) = window.root::<Root>() {
        root.update(cx, |root, cx| {
            root.style().background = Some(tint.into());
            cx.notify();
        });
    }
}

/// Where a capture is to go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum To {
    Today,
    Inbox,
}

struct CaptureView {
    input: Entity<TextareaState>,
    /// What was typed is being saved; the panel closes when it has been.
    sending: bool,
    /// Why what was typed could not be saved. The text is still in the panel.
    problem: Option<SharedString>,
    /// The panel is fading out and will close.
    closing: bool,
    /// Whether the panel has had the keyboard. Until it has, losing it means nothing.
    was_active: bool,
    _subscriptions: Vec<Subscription>,
}

impl CaptureView {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let kept = cx.default_global::<Draft>().text.clone();
        let input = cx.new(|cx| {
            let mut input = TextareaState::new(window, cx)
                .auto_grow(LEAST_ROWS, MOST_ROWS)
                .default_value(kept.clone());
            // What was kept is carried on from: the caret goes after it.
            input.set_selected_range(kept.len()..kept.len(), cx);
            input.focus(window, cx);
            input
        });
        let subscriptions = vec![
            cx.subscribe_in(&input, window, Self::on_input),
            // The checker has answered, or a word was learned or ignored.
            cx.observe_global::<Spelling>(|this, cx| this.respell(cx)),
            // Spell checking was switched in Settings, or the theme changed.
            cx.observe_global::<Session>(|this, cx| this.respell(cx)),
            cx.observe_global_in::<Palette>(window, |_, window, cx| {
                tint(window, cx);
                cx.notify();
            }),
            // The panel is not left open behind another app: clicking away closes it,
            // and what was typed is kept.
            cx.observe_window_activation(window, |this, window, cx| {
                if window.is_window_active() {
                    this.was_active = true;
                } else if this.was_active && !this.sending {
                    this.close(window, cx);
                }
            }),
        ];
        let mut view = CaptureView {
            input,
            sending: false,
            problem: None,
            closing: false,
            was_active: false,
            _subscriptions: subscriptions,
        };
        view.respell(cx);
        view
    }

    fn on_input(
        &mut self,
        _: &Entity<TextareaState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => {
                let text = self.input.read(cx).value().to_string();
                Draft::keep(text, cx);
                // A new try: what went wrong last time is no longer the news.
                if self.problem.take().is_some() {
                    cx.notify();
                }
                self.respell(cx);
            }
            // `⌘↩` in the text area. It never types a line break.
            InputEvent::PressEnter {
                secondary: true, ..
            } => window.dispatch_action(Box::new(CaptureToToday), cx),
            InputEvent::PressEnter { .. } | InputEvent::Focus | InputEvent::Blur => {}
        }
    }

    /// Asks the system's checker about lines it has not seen, and has the text area draw
    /// what is known now. Spelling is checked here on the same footing as in the editor
    /// (the plan, section 3.11): the same setting, cache, guesses and learned words.
    fn respell(&mut self, cx: &mut Context<Self>) {
        let on = Session::global(cx).settings.spell_check;
        if on {
            let text = self.input.read(cx).value();
            Spelling::check(Path::new(PANEL), &text, &markdown::scan(&text), cx);
        }
        // GPUI Kit keeps what its checker last said about this text. Giving it the
        // checker again makes it ask again.
        let checker = on.then(|| Rc::new(PanelChecker) as Rc<dyn SpellChecker>);
        self.input
            .update(cx, |input, cx| input.set_spell_checker(checker, cx));
    }

    fn add_to_today(&mut self, _: &CaptureToToday, window: &mut Window, cx: &mut Context<Self>) {
        self.send(To::Today, window, cx);
    }

    fn save_to_inbox(&mut self, _: &CaptureToInbox, window: &mut Window, cx: &mut Context<Self>) {
        self.send(To::Inbox, window, cx);
    }

    /// Saves what was typed and closes the panel once it is saved.
    fn send(&mut self, to: To, window: &mut Window, cx: &mut Context<Self>) {
        if self.sending || self.closing {
            return;
        }
        let typed = self.input.read(cx).value().to_string();
        if daily::captured(&typed).is_none() {
            // Nothing to save.
            Draft::keep(String::new(), cx);
            self.close(window, cx);
            return;
        }
        let Some(root) = Session::global(cx).notes_folder().map(PathBuf::from) else {
            self.problem = Some("There is no notes folder to save to".into());
            cx.notify();
            return;
        };
        let saved = match to {
            To::Inbox => document::capture_to_inbox(root, typed, cx),
            To::Today => {
                let when = Session::global(cx).clock.now();
                capture_to_today(root, when, typed, cx)
            }
        };
        self.sending = true;
        self.problem = None;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let outcome = saved.recv().await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.sending = false;
                match outcome {
                    Ok(Ok(())) => {
                        Draft::keep(String::new(), cx);
                        this.close(window, cx);
                    }
                    Ok(Err(problem)) => this.problem = Some(problem),
                    // The job went away without an answer; the text is still here.
                    Err(_) => this.problem = Some("That could not be saved".into()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn close_asked(&mut self, _: &CloseCapture, window: &mut Window, cx: &mut Context<Self>) {
        self.close(window, cx);
    }

    /// `Esc` in the text area, once GPUI Kit has done what it does with it.
    fn escape(&mut self, _: &Escape, window: &mut Window, cx: &mut Context<Self>) {
        self.close(window, cx);
    }

    /// Fades the panel out and closes it. What is in the text area has already been kept.
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.closing, true) {
            return;
        }
        cx.notify();
        cx.spawn_in(window, async move |_, cx| {
            cx.background_executor().timer(DISAPPEAR).await;
            let _ = cx.update(|window, cx| {
                cx.default_global::<Panel>().window = None;
                window.remove_window();
            });
        })
        .detach();
    }

    fn ignore_spelling(&mut self, _: &IgnoreSpelling, _: &mut Window, cx: &mut Context<Self>) {
        let word = self
            .input
            .read(cx)
            .context_menu_misspelling(cx)
            .map(|misspelling| misspelling.word);
        if let Some(word) = word {
            Spelling::ignore(Path::new(PANEL), &word, cx);
        }
    }

    /// The text area's context menu: for a misspelt word, the guesses, Learn Spelling and
    /// Ignore Spelling, as in the editor; then the editing items.
    fn menu(&self, cx: &App) -> Vec<Entry> {
        let input = self.input.read(cx);
        let mut entries = Vec::new();
        if let Some(misspelling) = input.context_menu_misspelling(cx) {
            if misspelling.guesses.is_empty() {
                entries.push(Entry::disabled("No Guesses Found", IgnoreSpelling));
            }
            for guess in &misspelling.guesses {
                entries.push(Entry::item(
                    guess.clone(),
                    gpui_kit::component::input::CorrectSpelling {
                        replacement: guess.clone(),
                    },
                ));
            }
            entries.push(Entry::Separator);
            entries.push(Entry::item(
                "Learn Spelling",
                gpui_kit::component::input::LearnSpelling,
            ));
            entries.push(Entry::item("Ignore Spelling", IgnoreSpelling));
            entries.push(Entry::Separator);
        }
        let selected = !input.selected_range().is_empty();
        let item =
            |label: &'static str, enabled: bool, action: Box<dyn gpui_kit::Action>| Entry::Item {
                label: label.into(),
                action,
                disabled: !enabled,
            };
        entries.push(item("Cut", selected, Box::new(Cut)));
        entries.push(item("Copy", selected, Box::new(Copy)));
        entries.push(item("Paste", true, Box::new(Paste)));
        entries.push(Entry::Separator);
        entries.push(item("Select All", true, Box::new(SelectAll)));
        entries
    }
}

/// Adds a capture to today's note: through the main window if it has the notes folder
/// open, so that a note open there is typed into and saved by its own save; otherwise
/// straight to the file.
fn capture_to_today(
    root: PathBuf,
    when: russmd_core::dates::LocalTime,
    typed: String,
    cx: &mut App,
) -> async_channel::Receiver<Outcome> {
    if let Some((window, workspace)) = workspace::Current::get(cx)
        && workspace.read(cx).root() == root
    {
        let text = typed.clone();
        let placed = window.update(cx, |_, window, cx| {
            workspace.update(cx, |workspace, cx| {
                workspace.capture(when, text, window, cx)
            })
        });
        if let Ok(outcome) = placed {
            return outcome;
        }
    }
    document::capture_to_file(root, when, typed, cx)
}

impl Render for CaptureView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // A panel that opens with the keyboard is not told that it gained it.
        self.was_active |= window.is_window_active();
        let palette = Palette::global(cx).clone();
        let weak = cx.weak_entity();
        let text = div()
            .min_h(px(LEAST_HEIGHT))
            .px(px(PAD_X - INPUT_PAD_X))
            .py(px(PAD_Y - INPUT_PAD_Y))
            .child(
                Textarea::new(&self.input)
                    .context_menu(move |menu, _, cx| {
                        let entries = weak
                            .read_with(cx, |this, cx| this.menu(cx))
                            .unwrap_or_default();
                        menus::for_editor(menu, entries, cx)
                    })
                    .appearance(false)
                    .bordered(false)
                    .aria_label("Capture")
                    .font_family(SERIF)
                    .text_size(px(TEXT_SIZE))
                    .line_height(relative(LINE_HEIGHT))
                    .text_color(palette.fg),
            );

        let hint = |keys: &'static str, label: &'static str| {
            div()
                .flex()
                .gap(px(5.))
                .child(div().text_color(palette.muted).child(keys))
                .child(label)
        };
        let footer = div()
            .h(px(FOOTER_HEIGHT))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(18.))
            .px(px(20.))
            .border_t_1()
            .border_color(palette.hairline)
            .font_family(SANS)
            .text_size(px(11.5))
            .text_color(palette.secondary);
        let footer = match &self.problem {
            // What went wrong takes the place of the two ways to save; the text is kept.
            Some(problem) => footer.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(palette.status(Status::Error).mark)
                    .child(problem.clone()),
            ),
            None => footer
                .child(hint("⌘↩", "Add to today"))
                .child(hint("⌥⌘↩", "New note in Inbox")),
        };
        let footer = footer.child(div().ml_auto().flex_none().child(hint("esc", "Close")));

        // The panel is as tall as what is in it. The text area grows with the text, so
        // the window is made to fit after each layout.
        let viewport = window.viewport_size();
        let card = div()
            .w_full()
            .flex()
            .flex_col()
            .child(text)
            .child(footer)
            .on_children_prepainted(move |children, window, _| {
                let Some(bottom) = children.iter().map(|child| child.bottom()).reduce(Ord::max)
                else {
                    return;
                };
                let top = children
                    .iter()
                    .map(|child| child.top())
                    .reduce(Ord::min)
                    .unwrap_or_default();
                let wanted = bottom - top;
                if (wanted - viewport.height).abs() > px(0.5) {
                    window.on_next_frame(move |window, _| {
                        window.resize(size(px(WIDTH), wanted));
                    });
                }
            });

        // The design document, section 9: in with a 120 ms fade and a 6-point rise, out
        // in 80 ms; with Reduce Motion, plain fades of no more than 80 ms.
        let still = system::reduce_motion();
        let closing = self.closing;
        let duration = if closing || still { DISAPPEAR } else { APPEAR };
        let root = div()
            .id("capture-panel")
            .key_context(KEY_CONTEXT)
            .on_action(cx.listener(Self::add_to_today))
            .on_action(cx.listener(Self::save_to_inbox))
            .on_action(cx.listener(Self::close_asked))
            .on_action(cx.listener(Self::escape))
            .on_action(cx.listener(Self::ignore_spelling));
        #[cfg(feature = "driver")]
        let root = root.on_action(menus::pick);
        root.size_full()
            .overflow_hidden()
            .child(card.relative().with_animation(
                if closing { "capture-out" } else { "capture-in" },
                Animation::new(duration).with_easing(ease_out_quint()),
                move |card, delta| {
                    if closing {
                        card.opacity(1. - delta)
                    } else if still {
                        card.opacity(delta)
                    } else {
                        card.top(px(RISE * (1. - delta))).opacity(delta)
                    }
                },
            ))
    }
}

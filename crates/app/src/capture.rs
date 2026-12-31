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
//!
//! The quick entry box under the menu bar icon (the plan, decision 27) is the same view
//! in a smaller form: a title above the text, a choice of where it goes, and whether to
//! open the note afterwards. It shares the panel's window, its kept text, its spelling,
//! its ways of saving and its failure line.
//!
//! The quick add box for a todo (section 3.14) is a third form: one line, and `↩` adds it
//! to the Todo section of today's note. It has its own kept text. Only one of the three
//! is open at a time.
//!
//! An image pasted into any of the three, or image files copied in Finder, are saved into
//! `assets/` as the editor saves them (section 3.7), and linked where the caret is. Which
//! note the text will go into is not known until it is saved, so the link is written
//! from the top of the notes folder and made right for that note when it is.
//!
//! The address of a video or a web page on a line of its own becomes a card, as one pasted
//! in the editor does (section 3.28), but only once the text is saved, and typed as well as
//! pasted: saving it is what asks for the card. Until then the address is what is shown, and nothing is fetched for text that is never sent. The panel
//! does not wait for the site. The card takes the address's place in the note when the
//! site has answered.

pub mod link;

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::{
    Animation, AnimationExt, AnyWindowHandle, App, AppContext, Bounds, ClipboardItem, Context,
    DisplayId, Entity, EntityInputHandler, Focusable, FontWeight, Global, InteractiveElement,
    IntoElement, KeyBinding, ParentElement, Render, Role, SharedString, StatefulInteractiveElement,
    Styled, Subscription, Task, Window, WindowBackgroundAppearance, WindowBounds, WindowKind,
    WindowOptions,
    base::Root,
    component::checkbox::Checkbox,
    component::input::{
        Copy, Cut, Escape, Input, InputEvent, InputState, Paste, Redo, SelectAll, SpellChecker,
        Textarea, TextareaState,
    },
    div, ease_out_quint, point, px, relative, size,
};
use russmd_core::inline::to_utf16;
use russmd_core::link as saved_link;
use russmd_core::pasted::{self, Keep, Pasted, Picture};
use russmd_core::replacement::Word;
use russmd_core::theme::Status;
use russmd_core::{clip, daily, draft, images, lang, library, links, markdown, todo};

use crate::actions::{
    CaptureToInbox, CaptureToToday, CloseCapture, Destination, IgnoreSpelling, PasteWithFormatting,
    SaveQuickEntry, SaveTodoCapture, SetOpenAfterSaving, SetQuickEntryDestination,
};
use crate::document::{self, NewNote, Outcome};
use crate::keeping::{self, Then};
use crate::main_window;
use crate::menus::{self, Entry};
use crate::motion;
use crate::note_window;
use crate::session::Session;
use crate::spelling::{self, PANEL, PanelChecker, Spelling};
use crate::status_item::{self, Anchor};
use crate::system;
use crate::theme::{Palette, SANS};
use crate::workspace;
use crate::workspace::images::{self as pasting, Linked};
use crate::workspace::rich;

/// The key context of the panel, for the keys that belong to it.
pub const KEY_CONTEXT: &str = "CapturePanel";
/// The key context of the quick entry box.
pub const BOX_KEY_CONTEXT: &str = "QuickEntry";
/// The key context of the quick add box for a todo.
pub const TODO_KEY_CONTEXT: &str = "TodoCapture";
/// The key context of the panel that saves a link.
pub const LINK_KEY_CONTEXT: &str = "LinkCapture";

/// Which of the two capture surfaces a window is. They are one view: the box is the
/// panel in a smaller form, with a title and two options added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// The panel the capture shortcut opens, in the upper third of the screen.
    Panel,
    /// The quick entry box under the menu bar icon.
    Box,
    /// The quick add box for a todo, where the panel goes.
    Todo,
    /// The box that saves a link, where the panel goes. It is a view of its own, in
    /// [`link`], and has only its window in common with the others.
    Link,
}

/// The design document, section 7.8: the panel's measures, then the box's.
impl Form {
    fn width(self) -> f32 {
        match self {
            Form::Panel => 580.,
            Form::Box => 520.,
            Form::Todo => 520.,
            Form::Link => workspace::BOX_WIDTH,
        }
    }

    fn text_size(self) -> f32 {
        match self {
            Form::Panel | Form::Todo | Form::Link => 19.,
            Form::Box => 17.,
        }
    }

    /// The room round the text, across and down.
    fn pad(self) -> (f32, f32) {
        match self {
            Form::Panel => (26., 22.),
            Form::Box => (20., 14.),
            Form::Todo | Form::Link => (26., 18.),
        }
    }

    /// The fewest lines the text area shows, and the most before the text scrolls.
    fn rows(self) -> (usize, usize) {
        match self {
            Form::Panel => (2, 12),
            Form::Box => (3, 10),
            // The box's text area is not shown: it has a line of its own.
            Form::Todo | Form::Link => (1, 1),
        }
    }

    /// The text area's least height, padding included: the fewest lines fit in it.
    fn least_text_height(self) -> f32 {
        match self {
            Form::Panel => 104.,
            Form::Box => 105.,
            Form::Todo | Form::Link => TODO_LINE_HEIGHT,
        }
    }

    /// What assistive software calls the form. It is the name of what the window holds
    /// and not the window's title: macOS lists a window that is given a title in the
    /// Window menu, where a panel does not belong.
    fn title(self) -> &'static str {
        match self {
            Form::Panel => lang::common::quick_capture_label(),
            Form::Box => lang::capture::quick_entry(),
            Form::Todo => lang::common::add_a_todo_label(),
            Form::Link => lang::common::add_a_link_label(),
        }
    }

    /// What the window opens at, before what is in it has been measured.
    fn opening_height(self) -> f32 {
        match self {
            Form::Panel | Form::Todo => self.least_text_height() + FOOTER_HEIGHT,
            Form::Link => 340.,
            Form::Box => TITLE_HEIGHT + self.least_text_height() + OPTIONS_HEIGHT + FOOTER_HEIGHT,
        }
    }

    fn key_context(self) -> &'static str {
        match self {
            Form::Panel => KEY_CONTEXT,
            Form::Box => BOX_KEY_CONTEXT,
            Form::Todo => TODO_KEY_CONTEXT,
            Form::Link => LINK_KEY_CONTEXT,
        }
    }
}

const LINE_HEIGHT: f32 = 1.5;
/// GPUI Kit's text area keeps this much room of its own round the text, across and down,
/// at its default size. The panel's padding is what is left to add.
const INPUT_PAD_X: f32 = 10.;
const INPUT_PAD_Y: f32 = 8.;
/// The box's title: one line of 17-point text, padded 14 above and below.
const TITLE_HEIGHT: f32 = 54.;
/// GPUI Kit's one-line input keeps this much room of its own to the left and right of
/// the text, at its default size.
const TITLE_PAD_X: f32 = 10.;
/// The box's options: a row padded 10 above and below, under a hairline.
const OPTIONS_HEIGHT: f32 = 47.;
/// A title that is not used, because the text is going to today's note, is drawn at this.
const UNUSED: f32 = 0.4;
/// The quick add box's line: one line of 19-point text, padded 18 above and below.
const TODO_LINE_HEIGHT: f32 = 66.;
/// The footer: 11.5-point text, padded 10 above and below, under a hairline.
const FOOTER_HEIGHT: f32 = 37.;
/// How far down the screen the panel's top edge is, as a share of the screen's height:
/// the upper third, as the mockup places it.
const FROM_TOP: f32 = 0.2;
/// The design document, section 9.
/// In milliseconds.
const APPEAR: u64 = 120;
const DISAPPEAR: u64 = 80;
const RISE: f32 = 6.;

/// A click on the menu bar icon while the box is open takes the keyboard from the box,
/// which closes it. If the click is reported after that, it is the same click and does
/// not open the box again.
const SAME_CLICK: Duration = Duration::from_millis(250);

/// What was typed into the panel and not sent. It is kept while the app runs, whether or
/// not the panel is open, and in a file so that quitting does not lose it.
#[derive(Default)]
pub struct Draft {
    text: String,
    /// The title typed into the quick entry box and not sent. The panel has no title.
    title: String,
    /// The line typed into the quick add box and not sent. It is kept while the app runs,
    /// and not in a file.
    todo: String,
    /// The write of a file in progress. The next one waits for it, so each file always
    /// ends up holding the latest of what it keeps.
    saving: Option<Task<()>>,
}

impl Global for Draft {}

/// The two things kept.
#[derive(Clone, Copy)]
enum Kept {
    Text,
    Title,
}

impl Draft {
    /// Keeps `text` as the unsent text, here and in the file, off the main thread.
    fn keep(text: String, cx: &mut App) {
        Self::keep_as(Kept::Text, text, cx);
    }

    /// Keeps `title` as the unsent title, in the same way.
    fn keep_title(title: String, cx: &mut App) {
        Self::keep_as(Kept::Title, title, cx);
    }

    /// Keeps the line typed into the quick add box, for as long as the app runs.
    fn keep_todo(line: String, cx: &mut App) {
        cx.default_global::<Draft>().todo = line;
    }

    fn keep_as(kept: Kept, value: String, cx: &mut App) {
        let draft = cx.default_global::<Draft>();
        let held = match kept {
            Kept::Text => &mut draft.text,
            Kept::Title => &mut draft.title,
        };
        if *held == value {
            return;
        }
        held.clone_from(&value);
        let previous = draft.saving.take();
        let dir = Session::global(cx).data_dir.clone();
        let saving = cx.background_spawn(async move {
            if let Some(previous) = previous {
                previous.await;
            }
            let saved = match kept {
                Kept::Text => draft::save(&dir, &value),
                Kept::Title => draft::save_title(&dir, &value),
            };
            if let Err(error) = saved {
                eprintln!("russmd: {error}");
            }
        });
        cx.default_global::<Draft>().saving = Some(saving);
    }
}

/// The window of the panel or of the box, while there is one.
#[derive(Default)]
struct Panel {
    window: Option<AnyWindowHandle>,
    /// Which of the two the window is.
    form: Option<Form>,
    opening: bool,
    /// When the box last closed because the keyboard was taken from it.
    box_lost_keyboard: Option<Instant>,
    /// Why the words that the panel is about to open with could not be saved.
    problem: Option<SharedString>,
}

impl Global for Panel {}

/// Reads the text left unsent by the last run, and sets the panel's keys. Called once,
/// when the app starts.
pub fn init(cx: &mut App) {
    cx.set_global(Draft::default());
    let dir = Session::global(cx).data_dir.clone();
    let read = cx.background_spawn(async move { (draft::load(&dir), draft::load_title(&dir)) });
    cx.spawn(async move |cx| {
        let (text, title) = read.await;
        cx.update(|cx| {
            // Typed into before the files were read: what was typed is newer.
            let draft = cx.global_mut::<Draft>();
            match text {
                Ok(text) if draft.text.is_empty() => draft.text = text,
                Ok(_) => {}
                Err(error) => eprintln!("russmd: {error}"),
            }
            match title {
                Ok(title) if draft.title.is_empty() => draft.title = title,
                Ok(_) => {}
                Err(error) => eprintln!("russmd: {error}"),
            }
        });
    })
    .detach();

    cx.bind_keys([
        // In the text area `⌘↩` and `Esc` are GPUI Kit's own keys; the panel acts on what
        // they report. These are for when the keyboard is in the panel and not in the text.
        KeyBinding::new("cmd-enter", CaptureToToday, Some(KEY_CONTEXT)),
        KeyBinding::new("alt-cmd-enter", CaptureToInbox, Some(KEY_CONTEXT)),
        KeyBinding::new("escape", CloseCapture, Some(KEY_CONTEXT)),
        // The box has one way to save, to the place chosen in it.
        KeyBinding::new("cmd-enter", SaveQuickEntry, Some(BOX_KEY_CONTEXT)),
        KeyBinding::new("escape", CloseCapture, Some(BOX_KEY_CONTEXT)),
        // The quick add box saves with `↩` in its line, which the line reports.
        KeyBinding::new("cmd-enter", SaveTodoCapture, Some(TODO_KEY_CONTEXT)),
        KeyBinding::new("escape", CloseCapture, Some(TODO_KEY_CONTEXT)),
        KeyBinding::new("escape", CloseCapture, Some(LINK_KEY_CONTEXT)),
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
    toggle_form(Form::Panel, cx);
}

/// Opens the quick entry box under the menu bar icon, or closes it if it is open: what
/// a click on the icon does.
pub fn toggle_quick_entry(cx: &mut App) {
    toggle_form(Form::Box, cx);
}

/// Opens the quick add box for a todo, or closes it if it is open: what the quick add
/// shortcut does.
pub fn toggle_todo(cx: &mut App) {
    toggle_form(Form::Todo, cx);
}

/// How long until a panel that was told to close has gone.
fn faded_out() -> Duration {
    motion::lasting(DISAPPEAR) + Duration::from_millis(40)
}

fn toggle_form(form: Form, cx: &mut App) {
    cx.defer(move |cx| {
        let Some(window) = open_panel(cx) else {
            let panel = cx.default_global::<Panel>();
            let same_click = form == Form::Box
                && panel
                    .box_lost_keyboard
                    .take()
                    .is_some_and(|at| at.elapsed() < SAME_CLICK);
            if !same_click {
                open(form, cx);
            }
            return;
        };
        let showing = cx.default_global::<Panel>().form;
        let _ = window.update(cx, |_, window, cx| {
            window.dispatch_action(Box::new(CloseCapture), cx);
        });
        if showing.is_some_and(|showing| showing != form) {
            // The other of the two was open. This one takes its place once that has
            // faded out, with the same text in it.
            cx.spawn(async move |cx| {
                cx.background_executor().timer(faded_out()).await;
                cx.update(|cx| {
                    if open_panel(cx).is_none() {
                        open(form, cx);
                    }
                });
            })
            .detach();
        }
    });
}

/// Opens the panel, or the quick add box, with these words in it, for the user to save or
/// not: what a `russmd://` address asks for. What was typed there before and not sent is
/// kept, and the words go after it.
pub fn with_words(form: Form, words: String, cx: &mut App) {
    cx.defer(move |cx| {
        let showing = open_panel(cx);
        if let Some(window) = showing {
            let _ = window.update(cx, |_, window, cx| {
                window.dispatch_action(Box::new(CloseCapture), cx);
            });
        }
        cx.spawn(async move |cx| {
            if showing.is_some() {
                cx.background_executor().timer(faded_out()).await;
            }
            cx.update(|cx| {
                let draft = cx.default_global::<Draft>();
                let (kept, between) = match form {
                    Form::Todo => (draft.todo.trim_end(), " "),
                    Form::Panel | Form::Box | Form::Link => (draft.text.trim_end(), "\n\n"),
                };
                let words = words.trim_end();
                let whole = match (kept.is_empty(), words.is_empty()) {
                    (_, true) => None,
                    (true, false) => Some(words.to_owned()),
                    // The same address opened again adds nothing.
                    (false, false) if kept.ends_with(words) => None,
                    (false, false) => Some(format!("{kept}{between}{words}")),
                };
                if let Some(whole) = whole {
                    match form {
                        Form::Todo => Draft::keep_todo(whole, cx),
                        Form::Panel | Form::Box | Form::Link => Draft::keep(whole, cx),
                    }
                }
                if open_panel(cx).is_none() {
                    open(form, cx);
                }
            });
        })
        .detach();
    });
}

/// Where a window of this form goes: the display, and its top left corner on it.
fn place(form: Form, cx: &App) -> (Option<DisplayId>, gpui_kit::Point<gpui_kit::Pixels>) {
    let primary = cx.primary_display();
    let screen = primary
        .as_ref()
        .map(|display| display.visible_bounds())
        .unwrap_or_else(|| Bounds::new(point(px(0.), px(0.)), size(px(1440.), px(900.))));
    let primary = primary.map(|display| display.id());
    match form {
        // On the display the pointer is on, which is the one in use, in its upper third and
        // centred across it.
        Form::Panel | Form::Todo | Form::Link => {
            let pointed = system::pointer_display()
                .map(|number| DisplayId::new(u64::from(number)))
                .and_then(|id| cx.displays().into_iter().find(|display| display.id() == id));
            let (display, screen) = match pointed {
                Some(display) => (Some(display.id()), display.visible_bounds()),
                None => (primary, screen),
            };
            (
                display,
                point(
                    screen.origin.x + (screen.size.width - px(form.width())) / 2.,
                    screen.origin.y + screen.size.height * FROM_TOP,
                ),
            )
        }
        // Under the icon, on the display the icon is on.
        Form::Box => {
            let anchor = status_item::anchor();
            let display = anchor
                .and_then(|anchor| anchor.display)
                .map(|number| DisplayId::new(u64::from(number)))
                .filter(|id| cx.displays().iter().any(|display| display.id() == *id));
            // With the icon hidden the box is asked for some other way, and goes where
            // the icon would be: under the right-hand end of the main display's menu bar.
            let anchor = anchor
                .filter(|_| display.is_some())
                .unwrap_or_else(|| Anchor {
                    display: None,
                    middle: f32::from(screen.size.width),
                    below: f32::from(screen.origin.y),
                    width: f32::from(screen.size.width),
                });
            let (left, top) = anchor.origin(form.width());
            (display.or(primary), point(px(left), px(top)))
        }
    }
}

fn open(form: Form, cx: &mut App) {
    // Without a notes folder there is nowhere to capture to: show the first-run choice.
    if Session::global(cx).notes_folder().is_none() {
        main_window::show(cx);
        return;
    }
    if std::mem::replace(&mut cx.default_global::<Panel>().opening, true) {
        return;
    }
    let (display, origin) = place(form, cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            origin,
            size(px(form.width()), px(form.opening_height())),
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
        display_id: display,
        ..Default::default()
    };
    if form == Form::Link {
        let opened = gpui_kit::open_window(options, cx, |window, cx| {
            window.defer(cx, tint);
            cx.new(|cx| link::LinkPanel::new(window, cx))
        });
        is_opening(opened, form, cx);
    } else {
        let opened = gpui_kit::open_window(options, cx, move |window, cx| {
            window.defer(cx, tint);
            cx.new(|cx| CaptureView::new(form, window, cx))
        });
        is_opening(opened, form, cx);
    }
}

fn is_opening<V: 'static>(
    opened: Task<gpui_kit::Result<(AnyWindowHandle, Entity<V>)>>,
    form: Form,
    cx: &mut App,
) {
    cx.spawn(async move |cx| {
        let opened = opened.await;
        cx.update(|cx| {
            let panel = cx.default_global::<Panel>();
            panel.opening = false;
            match opened {
                Ok((window, _)) => {
                    panel.window = Some(window);
                    panel.form = Some(form);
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
    /// The Todo section of today's note.
    Todo,
    /// A link of its own, in Links.
    Link,
}

impl To {
    /// Whether what is saved there has a title. An entry in today's note has none.
    fn has_title(self) -> bool {
        matches!(self, To::Inbox | To::Link)
    }
}

impl From<Destination> for To {
    fn from(to: Destination) -> To {
        match to {
            Destination::Today => To::Today,
            Destination::Todo => To::Todo,
            Destination::Inbox => To::Inbox,
            Destination::Link => To::Link,
        }
    }
}

struct CaptureView {
    form: Form,
    input: Entity<TextareaState>,
    /// The box's title field. The panel has none.
    title: Option<Entity<InputState>>,
    /// The quick add box's one line, in place of the text area.
    line: Option<Entity<InputState>>,
    /// Where the box saves to. Each time the box opens it is where Settings says.
    to: To,
    /// Whether the box opens what it saved in the main window. Each time the box opens it
    /// is as Settings says; ticking it in the box holds for this entry only.
    open_after: bool,
    /// What was typed is being saved; the panel closes when it has been.
    sending: bool,
    /// Why what was typed could not be saved. The text is still in the panel.
    problem: Option<SharedString>,
    /// The panel is fading out and will close.
    closing: bool,
    /// Whether the panel has had the keyboard. Until it has, losing it means nothing.
    was_active: bool,
    /// The text as it was before the last change, for the word that may have been finished.
    text: SharedString,
    /// Redo was pressed, and what it puts back is not typed.
    redone: bool,
    _subscriptions: Vec<Subscription>,
}

impl CaptureView {
    fn new(form: Form, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let kept = cx.default_global::<Draft>().text.clone();
        let (least, most) = form.rows();
        let settings = &Session::global(cx).settings;
        let to = match form {
            Form::Panel => To::Today,
            Form::Box => To::from(settings.quick_entry_destination()),
            Form::Todo => To::Todo,
            Form::Link => To::Link,
        };
        let open_after = settings.open_after_quick_entry;
        let title = (form == Form::Box).then(|| {
            let kept = cx.default_global::<Draft>().title.clone();
            cx.new(|cx| {
                let mut title = InputState::new(window, cx)
                    .placeholder(lang::common::title())
                    .default_value(kept);
                // A title has no place in today's note or its todos.
                title.set_disabled(!to.has_title(), cx);
                title
            })
        });
        let line = (form == Form::Todo).then(|| {
            let kept = cx.default_global::<Draft>().todo.clone();
            cx.new(|cx| {
                let mut line = InputState::new(window, cx)
                    .placeholder(lang::common::add_a_todo_for_today())
                    .default_value(kept.clone());
                // As in the panel, what was kept is carried on from.
                line.set_selected_range(kept.len()..kept.len(), cx);
                line.focus(window, cx);
                line
            })
        });
        let input = cx.new(|cx| {
            let mut input = TextareaState::new(window, cx)
                .auto_grow(least, most)
                .default_value(kept.clone());
            // What was kept is carried on from: the caret goes after it.
            input.set_selected_range(kept.len()..kept.len(), cx);
            if form != Form::Todo {
                input.focus(window, cx);
            }
            input
        });
        let mut subscriptions = vec![
            cx.subscribe_in(&input, window, Self::on_input),
            // The checker has answered, or a word was learned or ignored.
            cx.observe_global::<Spelling>(|this, cx| this.respell(cx)),
            // Spell checking was switched in Settings, the theme changed, or the box's
            // own setting was ticked.
            cx.observe_global::<Session>(|this, cx| {
                this.respell(cx);
                cx.notify();
            }),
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
                    if this.form == Form::Box && !this.closing {
                        cx.default_global::<Panel>().box_lost_keyboard = Some(Instant::now());
                    }
                    this.close(window, cx);
                }
            }),
        ];
        if let Some(title) = &title {
            subscriptions.push(cx.subscribe_in(title, window, Self::on_title));
        }
        if let Some(line) = &line {
            subscriptions.push(cx.subscribe_in(line, window, Self::on_line));
        }
        let mut view = CaptureView {
            form,
            input,
            title,
            line,
            to,
            open_after,
            sending: false,
            problem: cx.default_global::<Panel>().problem.take(),
            closing: false,
            was_active: false,
            text: kept.into(),
            redone: false,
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
                self.replace_finished(window, cx);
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
            } => match self.form {
                Form::Panel => window.dispatch_action(Box::new(CaptureToToday), cx),
                Form::Box => window.dispatch_action(Box::new(SaveQuickEntry), cx),
                Form::Todo => window.dispatch_action(Box::new(SaveTodoCapture), cx),
                Form::Link => {}
            },
            InputEvent::PressEnter { .. } | InputEvent::Focus | InputEvent::Blur => {}
        }
    }

    fn on_title(
        &mut self,
        title: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => {
                Draft::keep_title(title.read(cx).value().to_string(), cx);
                if self.problem.take().is_some() {
                    cx.notify();
                }
            }
            InputEvent::PressEnter {
                secondary: true, ..
            } => window.dispatch_action(Box::new(SaveQuickEntry), cx),
            // `↩` in the title goes on to the text.
            InputEvent::PressEnter { .. } => {
                self.input.update(cx, |input, cx| input.focus(window, cx));
            }
            InputEvent::Focus | InputEvent::Blur => {}
        }
    }

    /// The quick add box's line: kept as it is typed, and `↩` adds it.
    fn on_line(
        &mut self,
        line: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => {
                Draft::keep_todo(line.read(cx).value().to_string(), cx);
                if self.problem.take().is_some() {
                    cx.notify();
                }
            }
            InputEvent::PressEnter { .. } => {
                window.dispatch_action(Box::new(SaveTodoCapture), cx);
            }
            InputEvent::Focus | InputEvent::Blur => {}
        }
    }

    /// Puts a text replacement of macOS in place of the word that was just finished, as in a
    /// note (the plan, section 3.41), as a step of its own to undo.
    fn replace_finished(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.input.read(cx);
        let (text, selection) = (input.value(), input.selected_range());
        let composing = input.is_composing();
        let was = std::mem::replace(&mut self.text, text.clone());
        let redone = std::mem::take(&mut self.redone);
        if redone
            || composing
            || !selection.is_empty()
            || !Session::global(cx).settings.text_replacements
        {
            return;
        }
        let change = Word::finished(&was, &text, selection.end)
            .and_then(|word| word.replaced(&text, &markdown::scan(&text), spelling::replacements));
        let Some(change) = change else {
            return;
        };
        let units = to_utf16(&text, change.range.start)..to_utf16(&text, change.range.end);
        self.input.update(cx, |input, cx| {
            input.replace_text_in_range(Some(units), &change.with, window, cx);
            input.set_selected_range(change.select, cx);
        });
        self.text = self.input.read(cx).value();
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

    /// `↩` in the quick add box.
    fn save_todo(&mut self, _: &SaveTodoCapture, window: &mut Window, cx: &mut Context<Self>) {
        self.send(To::Todo, window, cx);
    }

    /// `⌘↩` in the box: to the place chosen in it.
    fn save_quick_entry(
        &mut self,
        _: &SaveQuickEntry,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.send(self.to, window, cx);
    }

    /// The box's choice of where the text goes. A title has no place in today's note or
    /// its todos, so the title field is put out of use while either is chosen; what is in
    /// it is kept.
    fn set_destination(
        &mut self,
        action: &SetQuickEntryDestination,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.to = To::from(action.to);
        let unused = !self.to.has_title();
        if let Some(title) = &self.title {
            title.update(cx, |title, cx| title.set_disabled(unused, cx));
        }
        self.input.update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    /// The box's "Open in Russ.MD after saving", for this entry only.
    fn set_open_after(
        &mut self,
        action: &SetOpenAfterSaving,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_after = action.on;
        cx.notify();
    }

    /// Saves what was typed and closes the panel once it is saved.
    fn send(&mut self, to: To, window: &mut Window, cx: &mut Context<Self>) {
        if self.sending || self.closing {
            return;
        }
        // The quick add box has its line; the others their text area.
        let typed = match &self.line {
            Some(line) => line.read(cx).value().to_string(),
            None => self.input.read(cx).value().to_string(),
        };
        // The title goes with a note of its own, and only the box has one.
        let title = match (&self.title, to) {
            (Some(title), To::Inbox | To::Link) => Some(title.read(cx).value().to_string()),
            _ => None,
        };
        let nothing = match (&title, to) {
            (Some(title), _) => daily::inbox_text(title, &typed).is_none(),
            (None, To::Todo) => todo::items(&typed).is_empty(),
            (None, _) => daily::captured(&typed).is_none(),
        };
        if nothing {
            // Nothing to save.
            self.forget_typed(cx);
            if title.is_some() {
                Draft::keep_title(String::new(), cx);
            }
            self.close(window, cx);
            return;
        }
        let Some(root) = Session::global(cx).notes_folder().map(PathBuf::from) else {
            self.problem = Some(lang::common::there_is_no_notes_folder_to().into());
            cx.notify();
            return;
        };
        // An item in the Todo section has no line that is only an address.
        let cards = match to {
            To::Today | To::Inbox => clip::captured(&typed),
            To::Todo | To::Link => Vec::new(),
        };
        let folder = root.clone();
        // Pasted images were linked from the top of the notes folder. The link is made
        // right for the note the text goes into; what is kept is left as it was.
        let saved = match to {
            To::Inbox => {
                // The note's name is not known yet, but only its folder matters here.
                let note = Path::new(library::INBOX_FOLDER).join("Note.md");
                let typed = links::assets_for(&typed, &note);
                Wait::Inbox(document::capture_to_inbox(
                    root,
                    title.unwrap_or_default(),
                    typed,
                    cx,
                ))
            }
            To::Link => match self.link_typed(title.unwrap_or_default(), &typed, cx) {
                Ok(saved) => Wait::Link(saved),
                Err(problem) => {
                    self.problem = Some(problem);
                    cx.notify();
                    return;
                }
            },
            To::Today | To::Todo => {
                let session = Session::global(cx);
                let when = session.clock.now();
                let rel = daily::rel(session.settings.daily_folder(), when.date);
                let typed = links::assets_for(&typed, &rel);
                Wait::Today(capture_to_today(root, when, typed, to == To::Todo, cx), rel)
            }
        };
        self.sending = true;
        self.problem = None;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let outcome = saved.outcome().await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.sending = false;
                match outcome {
                    Ok(note) => {
                        // Saved: the box is empty the next time it opens.
                        this.forget_typed(cx);
                        if let Some(note) = &note
                            && to != To::Link
                        {
                            make_cards(folder, note.clone(), cards, cx);
                        }
                        if this.form == Form::Box {
                            Draft::keep_title(String::new(), cx);
                            if this.open_after {
                                show_saved(to, note, cx);
                            }
                        }
                        this.close(window, cx);
                    }
                    Err(problem) => this.problem = Some(problem),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Saves the address in what was typed to Links, with the other words as its note.
    fn link_typed(
        &self,
        title: String,
        typed: &str,
        cx: &mut App,
    ) -> Result<Task<Result<PathBuf, SharedString>>, SharedString> {
        let Some((address, words)) = saved_link::from_words(typed) else {
            return Err(lang::capture::type_or_paste_the_address_of().into());
        };
        if keeping::Kept::at(&address, cx).is_some() {
            return Err(lang::capture::that_page_is_in_links_already().into());
        }
        let new = saved_link::New {
            address,
            title,
            words,
            ..saved_link::New::default()
        };
        let folder = Session::global(cx).settings.places().links.into();
        Ok(keeping::save(new, folder, Then::Ask, cx))
    }

    /// Empties what this form keeps of what was typed: the quick add box its line, the
    /// others the text they share.
    fn forget_typed(&self, cx: &mut App) {
        match self.form {
            Form::Todo => Draft::keep_todo(String::new(), cx),
            Form::Link => {}
            Form::Panel | Form::Box => Draft::keep(String::new(), cx),
        }
    }

    /// Something was pasted into the text or the quick add box's line. Takes it if it is
    /// an image, or files of which at least one is an image, and says whether it did;
    /// anything else is the field's to paste as text.
    fn pasted(
        &mut self,
        item: &ClipboardItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let sources = pasting::from_clipboard(item, cx);
        if sources.is_empty() {
            return false;
        }
        let Some(root) = Session::global(cx).notes_folder().map(PathBuf::from) else {
            return false;
        };
        // Images are filed by the month they were added in.
        let today = Session::global(cx).clock.today();
        let job = cx.background_spawn(async move {
            sources
                .into_iter()
                .map(|source| source.save(&root, today))
                .collect::<Vec<_>>()
        });
        cx.spawn_in(window, async move |this, cx| {
            let made = job.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.link_images(made, window, cx);
            });
        })
        .detach();
        true
    }

    /// Paste with Formatting, into the text. A todo and a link are one line, and take the
    /// words alone. The pictures are fetched after that, and are linked to from the top of
    /// the notes folder, as [`Self::link_images`] says. In text that has been sent by then
    /// they stay on the web.
    fn paste_with_formatting(
        &mut self,
        _: &PasteWithFormatting,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let takes_it = matches!(self.form, Form::Panel | Form::Box)
            && self.input.read(cx).focus_handle(cx).is_focused(window);
        let root = Session::global(cx).notes_folder().map(PathBuf::from);
        let (Some(root), Some(html)) = (root, takes_it.then(rich::formatted).flatten()) else {
            return rich::paste_words(window, cx);
        };
        let clock = &Session::global(cx).clock;
        let keep = Keep {
            root,
            note: PathBuf::new(),
            today: clock.today(),
            stamp: clock.stamp(),
        };
        let read = {
            let keep = keep.clone();
            cx.background_spawn(async move { rich::read(&html, Some(&keep)) })
        };
        cx.spawn_in(window, async move |this, cx| {
            let pasted = read.await;
            let pictures = this.update_in(cx, |this, window, cx| {
                this.put_formatted(pasted, window, cx)
            });
            let Ok(Some((near, pictures))) = pictures else {
                return;
            };
            let fetched = cx.background_spawn(async move { rich::fetch(&pictures, &keep) });
            let (saved, _) = fetched.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let text = this.input.read(cx).value();
                let Some(swap) = pasted::swap(&text, Path::new(""), near, &saved) else {
                    return;
                };
                let value = this.input.update(cx, |input, cx| {
                    let selection = input.selected_range();
                    input.set_selected_range(swap.range.clone(), cx);
                    input.replace(swap.with.as_str(), window, cx);
                    let selection = swap.moved(selection.start)..swap.moved(selection.end);
                    input.set_selected_range(selection, cx);
                    input.value().to_string()
                });
                Draft::keep(value, cx);
                this.respell(cx);
            });
        })
        .detach();
    }

    /// Puts what was pasted in the text, and gives the pictures that are to be fetched and
    /// where they are.
    fn put_formatted(
        &mut self,
        pasted: Option<Pasted>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<(usize, Vec<Picture>)> {
        let (text, selection) = {
            let input = self.input.read(cx);
            (input.value(), input.selected_range())
        };
        let near = selection.start;
        let literal = markdown::scan(&text).literal_lines();
        let change = pasted
            .as_ref()
            .filter(|pasted| !pasted.is_one_picture())
            .and_then(|pasted| pasted::change(&text, selection, pasted, &literal));
        let (Some(change), Some(pasted)) = (change, pasted) else {
            rich::paste_words(window, cx);
            return None;
        };
        let value = self.input.update(cx, |input, cx| {
            input.set_selected_range(change.range, cx);
            input.replace(change.with.as_str(), window, cx);
            input.set_selected_range(change.select, cx);
            input.value().to_string()
        });
        Draft::keep(value, cx);
        self.respell(cx);
        (!pasted.pictures.is_empty()).then_some((near, pasted.pictures))
    }

    /// Writes links to the images now in `assets/` where the caret is, and says what
    /// could not be added. The links are from the top of the notes folder; [`Self::send`]
    /// makes them right for the note the text goes into.
    fn link_images(
        &mut self,
        made: Vec<russmd_core::Result<Linked>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut linked = Vec::new();
        let mut problem = None;
        for one in made {
            match one {
                Ok(one) => linked.push(images::markdown(Path::new(""), &one.rel, &one.alt)),
                Err(error) => {
                    eprintln!("russmd: {error}");
                    problem = Some(document::brief(&error));
                }
            }
        }
        if !linked.is_empty() {
            match &self.line {
                // A todo is one line: images sit side by side in it.
                Some(line) => {
                    let text = linked.join(" ");
                    let value = line.update(cx, |line, cx| {
                        line.replace(text.as_str(), window, cx);
                        line.value().to_string()
                    });
                    Draft::keep_todo(value, cx);
                }
                None => {
                    let text = linked.join("\n\n");
                    let value = self.input.update(cx, |input, cx| {
                        input.replace(text.as_str(), window, cx);
                        input.value().to_string()
                    });
                    Draft::keep(value, cx);
                    self.respell(cx);
                }
            }
        }
        self.problem = problem;
        cx.notify();
    }

    /// Stands in for pasting, as the editor's stand-in does: the text of a `.txt` file, or
    /// the bytes of any other as an image, of the
    /// file named by `RUSSMD_DRIVER_PASTE` are handed to [`Self::pasted`] as the
    /// clipboard would hand them, and the real clipboard is left alone.
    #[cfg(feature = "driver")]
    fn paste_driver_image(
        &mut self,
        _: &crate::actions::PasteDriverImage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(path) = std::env::var_os("RUSSMD_DRIVER_PASTE") else {
            eprintln!("russmd: paste: RUSSMD_DRIVER_PASTE is not set");
            return;
        };
        if Path::new(&path)
            .extension()
            .is_some_and(|kind| kind == "txt")
        {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            let taken = self.pasted(&ClipboardItem::new_string(text.clone()), window, cx);
            eprintln!("russmd: paste: taken: {taken}");
            if !taken {
                let value = self.input.update(cx, |input, cx| {
                    input.replace(text, window, cx);
                    input.value().to_string()
                });
                Draft::keep(value, cx);
            }
            return;
        }
        match std::fs::read(&path) {
            Ok(bytes) => {
                let image = gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Png, bytes);
                let taken = self.pasted(&ClipboardItem::new_image(&image), window, cx);
                eprintln!("russmd: paste: taken as an image: {taken}");
            }
            Err(error) => eprintln!("russmd: paste: {}: {error}", PathBuf::from(path).display()),
        }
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
            cx.background_executor()
                .timer(motion::lasting(DISAPPEAR))
                .await;
            let _ = cx.update(|window, cx| {
                let panel = cx.default_global::<Panel>();
                panel.window = None;
                panel.form = None;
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
                entries.push(Entry::disabled(
                    lang::common::no_guesses_found(),
                    IgnoreSpelling,
                ));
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
                lang::common::learn_spelling(),
                gpui_kit::component::input::LearnSpelling,
            ));
            entries.push(Entry::item(lang::common::ignore_spelling(), IgnoreSpelling));
            entries.push(Entry::Separator);
        }
        let selected = !input.selected_range().is_empty();
        let item =
            |label: &'static str, enabled: bool, action: Box<dyn gpui_kit::Action>| Entry::Item {
                label: label.into(),
                action,
                disabled: !enabled,
                ticked: false,
            };
        entries.push(item(lang::common::cut(), selected, Box::new(Cut)));
        entries.push(item(lang::common::copy(), selected, Box::new(Copy)));
        entries.push(item(lang::common::paste(), true, Box::new(Paste)));
        if matches!(self.form, Form::Panel | Form::Box) {
            entries.push(item(
                lang::common::paste_with_formatting(),
                true,
                Box::new(PasteWithFormatting),
            ));
        }
        entries.push(Entry::Separator);
        entries.push(item(lang::common::select_all(), true, Box::new(SelectAll)));
        entries
    }
}

/// A save that is under way, and what it will have made.
enum Wait {
    /// Into today's note, whose path is known beforehand.
    Today(async_channel::Receiver<Outcome>, PathBuf),
    /// A new note in Inbox, named when it is made.
    Inbox(async_channel::Receiver<NewNote>),
    /// A new link, named when it is made.
    Link(Task<Result<PathBuf, SharedString>>),
}

impl Wait {
    /// The note that was saved to, or why it could not be.
    async fn outcome(self) -> NewNote {
        // A job that went away without an answer: the text is still in the panel.
        let lost = || Err(SharedString::from(lang::capture::that_could_not_be_saved()));
        match self {
            Wait::Today(saved, note) => match saved.recv().await {
                Ok(Ok(())) => Ok(Some(note)),
                Ok(Err(problem)) => Err(problem),
                Err(_) => lost(),
            },
            Wait::Link(saved) => saved.await.map(Some),
            Wait::Inbox(saved) => saved.recv().await.unwrap_or_else(|_| lost()),
        }
    }
}

/// "Open in Russ.MD after saving": the main window, with the note that was saved to.
fn show_saved(to: To, note: Option<PathBuf>, cx: &mut App) {
    if matches!(to, To::Today | To::Todo) {
        return show_today(cx);
    }
    main_window::show_and(cx, move |workspace, window, cx| match (to, note) {
        (To::Inbox, Some(note)) => workspace.show_saved_note(note, window, cx),
        (To::Link, Some(link)) => workspace.show_saved_link(link, window, cx),
        _ => {}
    });
}

/// Brings the main window forward with today's note.
pub fn show_today(cx: &mut App) {
    main_window::show_and(cx, |workspace, window, cx| {
        workspace.bring_up_today(window, cx)
    });
}

/// Adds words from another app to today's note as an entry, as the panel does with what is
/// typed in it.
pub fn add_to_today(typed: String, cx: &mut App) -> Task<Result<(), SharedString>> {
    let session = Session::global(cx);
    let Some(root) = session.notes_folder().map(PathBuf::from) else {
        return Task::ready(Err(lang::common::there_is_no_notes_folder_to().into()));
    };
    let when = session.clock.now();
    let note = daily::rel(session.settings.daily_folder(), when.date);
    let cards = clip::captured(&typed);
    let saved = capture_to_today(root.clone(), when, typed, false, cx);
    let saved = Wait::Today(saved, note.clone());
    cx.spawn(async move |cx| {
        saved.outcome().await?;
        cx.update(|cx| make_cards(root, note, cards, cx));
        Ok(())
    })
}

/// Opens the panel with words that could not be saved, and why.
pub fn with_problem(words: String, problem: SharedString, cx: &mut App) {
    with_words(Form::Panel, words, cx);
    cx.default_global::<Panel>().problem = Some(problem);
}

/// How often, and how many times, a note that is being read is looked at again before its
/// card is written to its file.
const READING: (Duration, usize) = (Duration::from_millis(100), 50);

/// Asks the sites about the addresses that were captured into `note`, one after another,
/// and puts each card where its address is. A site that does not answer leaves its address
/// as it is, and nothing is said: it is what was written.
fn make_cards(root: PathBuf, note: PathBuf, links: Vec<clip::Link>, cx: &mut App) {
    if links.is_empty() {
        return;
    }
    cx.spawn(async move |cx| {
        for link in links {
            let wanted = link.clone();
            let found = cx.background_spawn(async move { clip::fetch(&wanted) });
            let Ok(found) = found.await else {
                continue;
            };
            for _ in 0..READING.1 {
                if !cx.update(|cx| being_read(&root, &note, cx)) {
                    break;
                }
                cx.background_executor().timer(READING.0).await;
            }
            cx.update(|cx| put_card(&root, &note, link, found, cx));
        }
    })
    .detach();
}

/// The window that has the note open, or may have: its own, or else the main one.
fn window_of(
    root: &Path,
    note: &Path,
    cx: &App,
) -> Option<(AnyWindowHandle, Entity<workspace::Workspace>)> {
    note_window::of(note, cx)
        .or_else(|| workspace::Current::get(cx))
        .filter(|(_, workspace)| workspace.read(cx).root() == root)
}

fn being_read(root: &Path, note: &Path, cx: &App) -> bool {
    window_of(root, note, cx).is_some_and(|(_, workspace)| workspace.read(cx).is_reading(note))
}

/// Puts a card in the note, as a capture is: through the editor of the window that has the
/// note open, and otherwise straight into the file.
fn put_card(root: &Path, note: &Path, link: clip::Link, found: clip::Clip, cx: &mut App) {
    let mut left = Some(found);
    if let Some((window, workspace)) = window_of(root, note, cx) {
        let _ = window.update(cx, |_, window, cx| {
            workspace.update(cx, |workspace, cx| {
                left = left
                    .take()
                    .and_then(|found| workspace.captured_clip(note, &link, found, window, cx));
            });
        });
    }
    if let Some(found) = left {
        document::card_to_file(root.to_owned(), note.to_owned(), link, found, cx);
    }
}

/// Adds a capture to today's note, or with `todo` items to its Todo section: through the
/// main window if it has the notes folder open, so that a note open there is typed into
/// and saved by its own save; otherwise straight to the file.
fn capture_to_today(
    root: PathBuf,
    when: russmd_core::dates::LocalTime,
    typed: String,
    todo: bool,
    cx: &mut App,
) -> async_channel::Receiver<Outcome> {
    if let Some((window, workspace)) = workspace::Current::get(cx)
        && workspace.read(cx).root() == root
    {
        let text = typed.clone();
        let placed = window.update(cx, |_, window, cx| {
            workspace.update(cx, |workspace, cx| {
                if todo {
                    workspace.add_todos(when, text, window, cx)
                } else {
                    workspace.capture(when, text, window, cx)
                }
            })
        });
        if let Ok(outcome) = placed {
            return outcome;
        }
    }
    if todo {
        document::todo_to_file(root, when.date, typed, cx)
    } else {
        document::capture_to_file(root, when, typed, cx)
    }
}

impl Render for CaptureView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // A panel that opens with the keyboard is not told that it gained it.
        self.was_active |= window.is_window_active();
        let palette = Palette::global(cx).clone();
        let weak = cx.weak_entity();
        let form = self.form;
        let (pad_x, pad_y) = form.pad();
        let line = self.line.as_ref().map(|line| {
            let weak = weak.clone();
            div()
                .h(px(TODO_LINE_HEIGHT))
                .flex_none()
                .flex()
                .items_center()
                .px(px(pad_x - TITLE_PAD_X))
                .child(
                    Input::new(line)
                        .aria_label(lang::common::todo())
                        .on_paste(move |item, window, cx| {
                            weak.update(cx, |this, cx| this.pasted(item, window, cx))
                                .unwrap_or(false)
                        })
                        .appearance(false)
                        .bordered(false)
                        .font_family(SANS)
                        .text_size(px(form.text_size()))
                        .text_color(palette.fg),
                )
        });
        let text = (form != Form::Todo).then(|| {
            let pasting = weak.clone();
            div()
                .min_h(px(form.least_text_height()))
                .px(px(pad_x - INPUT_PAD_X))
                .py(px(pad_y - INPUT_PAD_Y))
                .capture_action(cx.listener(|this, _: &Redo, _, _| this.redone = true))
                .child(
                    Textarea::new(&self.input)
                        .aria_label(lang::capture::capture())
                        .context_menu(move |menu, _, cx| {
                            let entries = weak
                                .read_with(cx, |this, cx| this.menu(cx))
                                .unwrap_or_default();
                            menus::for_editor(menu, entries, cx)
                        })
                        // An image on the clipboard, or image files copied in Finder,
                        // go into `assets/`. Anything else is pasted as text.
                        .on_paste(move |item, window, cx| {
                            pasting
                                .update(cx, |this, cx| this.pasted(item, window, cx))
                                .unwrap_or(false)
                        })
                        .appearance(false)
                        .bordered(false)
                        .aria_label(lang::capture::capture())
                        .font_family(SANS)
                        .text_size(px(form.text_size()))
                        .line_height(relative(LINE_HEIGHT))
                        .text_color(palette.fg),
                )
        });

        // The box's title, above the text and divided from it by a hairline.
        let unused = !self.to.has_title();
        let title = self.title.as_ref().map(|title| {
            div()
                .h(px(TITLE_HEIGHT))
                .flex_none()
                .flex()
                .items_center()
                .px(px(pad_x - TITLE_PAD_X))
                .border_b_1()
                .border_color(palette.hairline)
                .opacity(if unused { UNUSED } else { 1. })
                .child(
                    Input::new(title)
                        .aria_label(lang::common::title())
                        .appearance(false)
                        .bordered(false)
                        .disabled(unused)
                        .aria_label(lang::common::title())
                        .font_family(SANS)
                        .text_size(px(form.text_size()))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette.fg),
                )
        });

        // The box's options: where the text goes, and whether to open it afterwards.
        let options = (form == Form::Box).then(|| {
            let open_after = self.open_after;
            let chosen = self.to;
            let destination = |sent: Destination| {
                workspace::segment_shape(sent.label(), chosen == To::from(sent), &palette).on_click(
                    move |_, window, cx| {
                        window.dispatch_action(Box::new(SetQuickEntryDestination { to: sent }), cx);
                    },
                )
            };
            div()
                .h(px(OPTIONS_HEIGHT))
                .flex_none()
                .flex()
                .items_center()
                .px(px(20.))
                .border_t_1()
                .border_color(palette.hairline)
                .font_family(SANS)
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .p(px(2.))
                        .rounded(px(8.))
                        .bg(palette.field)
                        .children(Destination::ALL.map(destination)),
                )
                .child(
                    div().ml_auto().flex_none().child(
                        Checkbox::new("open-after-saving")
                            .accessibility_label(lang::common::open_in_russ_md_after_saving())
                            .checked(open_after)
                            // The label is drawn here: GPUI Kit's own is in `fg`.
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(palette.secondary)
                                    .child(lang::common::open_in_russ_md_after_saving()),
                            )
                            .on_click(|on, window, cx| {
                                window
                                    .dispatch_action(Box::new(SetOpenAfterSaving { on: *on }), cx);
                            }),
                    ),
                )
        });

        let hint = |keys: &'static str, label: &'static str| {
            div()
                .flex()
                .gap(px(5.))
                .child(div().text_color(palette.muted).child(keys))
                .child(label)
        };
        // The footer is one line high. A reason too long for the line, which in the
        // narrower box it often is, is given in full on as many lines as it needs.
        let footer = div()
            .min_h(px(FOOTER_HEIGHT))
            .py(px(8.))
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
                    .id("capture-problem")
                    .role(Role::Alert)
                    .aria_label(problem.clone())
                    .flex_1()
                    .min_w_0()
                    .text_color(palette.status(Status::Error).mark)
                    .child(problem.clone()),
            ),
            None => match (form, self.to) {
                (Form::Panel, _) => footer
                    .child(hint("⌘↩", lang::capture::add_to_today()))
                    .child(hint("⌥⌘↩", lang::capture::new_note_in_inbox())),
                (Form::Box, To::Inbox) => footer.child(hint("⌘↩", lang::capture::save_to_inbox())),
                (Form::Box, To::Today) => footer.child(hint("⌘↩", lang::capture::add_to_today())),
                (Form::Box, To::Todo) => {
                    footer.child(hint("⌘↩", lang::capture::add_to_todays_todos()))
                }
                (Form::Box, To::Link) => footer.child(hint("⌘↩", lang::common::save_to_links())),
                (Form::Link, _) => footer,
                (Form::Todo, _) => footer.child(hint("↩", lang::capture::add_to_todays_todos())),
            },
        };
        let footer = footer.child(
            div()
                .ml_auto()
                .flex_none()
                .child(hint("esc", lang::common::close())),
        );

        // The panel is as tall as what is in it. The text area grows with the text, so
        // the window is made to fit after each layout.
        let viewport = window.viewport_size();
        let card = div()
            .w_full()
            .flex()
            .flex_col()
            .children(title)
            .children(line)
            .children(text)
            .children(options)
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
                        window.resize(size(px(form.width()), wanted));
                    });
                }
            });

        // The design document, section 9: in with a 120 ms fade and a 6-point rise, out
        // in 80 ms; with Reduce Motion, plain fades of no more than 80 ms.
        let still = motion::still();
        let closing = self.closing;
        let duration = motion::lasting(if closing || still { DISAPPEAR } else { APPEAR });
        let root = div()
            .id("capture-panel")
            .role(Role::Dialog)
            .aria_label(form.title())
            .key_context(form.key_context())
            .on_action(cx.listener(Self::close_asked))
            .on_action(cx.listener(Self::paste_with_formatting))
            .on_action(cx.listener(Self::escape))
            .on_action(cx.listener(Self::ignore_spelling));
        // Each form has its own ways to save.
        let root = match form {
            Form::Panel => root
                .on_action(cx.listener(Self::add_to_today))
                .on_action(cx.listener(Self::save_to_inbox)),
            Form::Box => root
                .on_action(cx.listener(Self::save_quick_entry))
                .on_action(cx.listener(Self::set_destination))
                .on_action(cx.listener(Self::set_open_after)),
            Form::Todo | Form::Link => root.on_action(cx.listener(Self::save_todo)),
        };
        #[cfg(feature = "driver")]
        let root = root
            .on_action(menus::pick)
            .on_action(cx.listener(Self::paste_driver_image));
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

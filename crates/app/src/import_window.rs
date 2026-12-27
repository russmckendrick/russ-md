//! The window that brings notes in from Bear (the plan, section 3.20 and decision 38; the
//! design document, section 7.18), and links from a browser or Raindrop (section 3.31).
//!
//! File → Import from Bear… and Import Links… ask for a file with the system's panel and
//! open this window on it. The window says what is in it and what an import would do, and
//! nothing is written until Import is pressed. Reading, writing and what is said of them are
//! `core::importing`, which does the first two off the main thread. An import that has
//! started is finished even if the window is closed.

use russmd_core::lang;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use gpui_kit::{
    Action, AnyElement, AnyWindowHandle, App, AppContext, Bounds, Context, Div, FocusHandle,
    FontWeight, Global, InteractiveElement, IntoElement, ParentElement, PathPromptOptions, Render,
    Role, SharedString, StatefulInteractiveElement, Styled, Subscription, TaskExt, TitlebarOptions,
    Window, WindowBounds, WindowOptions, component::switch::Switch, div, point, px, relative, size,
};
pub use russmd_core::importing::Kind as From;
use russmd_core::importing::{self, Choices, Done, Found, Switch as Chosen};

use crate::actions::{
    CloseImport, ImportFromBear, ImportLinks, SetImportArchived, SetImportTagFolders, ShowFolder,
    ShowImported, ShowLinks, StartImport,
};
use crate::main_window;
use crate::session::Session;
use crate::settings_window::{button, caption, setting_row};
use crate::theme::{self, Palette, SANS};

/// The key context of the window, for the keys that belong to it alone.
pub const KEY_CONTEXT: &str = "ImportWindow";

const WIDTH: f32 = 480.;
const HEIGHT: f32 = 460.;
const TITLE_BAR: f32 = 38.;
/// How often the count of notes written is looked at while an import runs.
const LOOK_EVERY: Duration = Duration::from_millis(100);

/// The window, while there is one.
#[derive(Default)]
struct OpenWindow {
    window: Option<AnyWindowHandle>,
    /// Whether an import is being written, which another does not interrupt.
    importing: bool,
}

impl Global for OpenWindow {}

/// Asks what to import, then opens the window on it. While an import is running its
/// window is brought to the front instead.
pub fn choose(from: From, cx: &mut App) {
    let state = cx.default_global::<OpenWindow>();
    if state.importing {
        if let Some(window) = state.window {
            cx.defer(move |cx| {
                let _ = window.update(cx, |_, window, _| window.activate_window());
            });
        }
        return;
    }
    if Session::global(cx).notes_folder().is_none() {
        // The first-run choice comes before there is anywhere to put a note.
        main_window::show(cx);
        return;
    }
    // The test driver cannot work the system's panel.
    #[cfg(feature = "driver")]
    if let Some(named) = std::env::var_os("RUSSMD_DRIVER_IMPORT") {
        open(from, std::env::split_paths(&named).collect(), cx);
        return;
    }
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: from.takes_several(),
        multiple: from.takes_several(),
        prompt: Some(lang::importing::choose().into()),
    });
    cx.spawn(async move |cx| {
        if let Ok(Ok(Some(paths))) = chosen.await
            && !paths.is_empty()
        {
            cx.update(|cx| open(from, paths, cx));
        }
    })
    .detach();
}

/// Opens the window on what was chosen, in place of the one that is open.
fn open(from: From, paths: Vec<PathBuf>, cx: &mut App) {
    cx.defer(move |cx| {
        if let Some(window) = cx.default_global::<OpenWindow>().window.take() {
            let _ = window.update(cx, |_, window, _| window.remove_window());
        }
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(WIDTH), px(HEIGHT)),
                cx,
            ))),
            titlebar: Some(TitlebarOptions {
                title: Some(from.title().into()),
                appears_transparent: true,
                traffic_light_position: Some(point(px(13.), px(12.))),
            }),
            is_resizable: false,
            is_minimizable: false,
            ..Default::default()
        };
        let opened = gpui_kit::open_window(options, cx, move |window, cx| {
            cx.new(|cx| ImportView::new(from, paths, window, cx))
        });
        cx.spawn(async move |cx| {
            let opened = opened.await;
            cx.update(|cx| {
                if let Ok((window, _)) = &opened {
                    cx.default_global::<OpenWindow>().window = Some(*window);
                }
            });
            opened.map(|_| ())
        })
        .detach_and_log_err(cx);
    });
}

/// Closes the window. An import that is running goes on.
pub fn close(cx: &mut App) {
    cx.defer(|cx| {
        if let Some(window) = cx.default_global::<OpenWindow>().window.take() {
            let _ = window.update(cx, |_, window, _| window.remove_window());
        }
    });
}

/// Whether this window is the one in front.
pub fn is_in_front(cx: &mut App) -> bool {
    let window = cx.default_global::<OpenWindow>().window;
    window.is_some() && window == cx.active_window()
}

enum State {
    Reading,
    /// What was chosen could not be read, and why.
    Failed(SharedString),
    Ready(Found),
    Importing {
        written: usize,
        of: usize,
    },
    Done(Done),
}

pub struct ImportView {
    from: From,
    /// The name of what was chosen.
    source: SharedString,
    state: State,
    choices: Choices,
    /// The name of the folder an import would make now, or that links go in.
    folder: SharedString,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl ImportView {
    fn new(from: From, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let source = importing::name_of(&paths);
        let session = Session::global(cx);
        let root = session
            .notes_folder()
            .map(PathBuf::from)
            .unwrap_or_default();
        let settings = session.settings.clone();
        let read =
            cx.background_spawn(async move { importing::read(from, &paths, &root, &settings) });
        cx.spawn(async move |this, cx| {
            let (read, folder) = read.await;
            let _ = this.update(cx, |this, cx| {
                this.folder = folder.into();
                this.state = match read {
                    Ok(found) => State::Ready(found),
                    Err(error) => State::Failed(crate::document::sentence(&error)),
                };
                cx.notify();
            });
        })
        .detach();
        ImportView {
            from,
            source: source.into(),
            state: State::Reading,
            choices: Choices::default(),
            folder: SharedString::default(),
            focus,
            _subscriptions: vec![
                cx.observe_window_appearance(window, |_, _, cx| theme::refresh(cx)),
                cx.observe_global::<Palette>(|_, cx| cx.notify()),
            ],
        }
    }

    fn start(&mut self, _: &StartImport, _: &mut Window, cx: &mut Context<Self>) {
        let session = Session::global(cx);
        let Some(root) = session.notes_folder().map(PathBuf::from) else {
            return;
        };
        let settings = session.settings.clone();
        let now = session.clock.now();
        let choices = self.choices;
        let of = match &self.state {
            State::Ready(found) => found.count(choices),
            _ => return,
        };
        if of == 0 {
            return;
        }
        let State::Ready(found) =
            std::mem::replace(&mut self.state, State::Importing { written: 0, of })
        else {
            return;
        };
        cx.default_global::<OpenWindow>().importing = true;
        cx.notify();

        let written = Arc::new(AtomicUsize::new(0));
        let counter = written.clone();
        let import = cx.background_spawn(async move {
            let count = |count| counter.store(count, Ordering::Relaxed);
            found.import(&root, &settings, choices, now, &count)
        });
        cx.spawn(async move |this, cx| {
            let done = import.await;
            cx.update(|cx| cx.default_global::<OpenWindow>().importing = false);
            let _ = this.update(cx, |this, cx| {
                this.state = match done {
                    Ok(done) => State::Done(done),
                    Err(error) => State::Failed(crate::document::sentence(&error)),
                };
                cx.notify();
            });
        })
        .detach();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(LOOK_EVERY).await;
                let going = this.update(cx, |this, cx| match &mut this.state {
                    State::Importing { written: shown, .. } => {
                        let now = written.load(Ordering::Relaxed);
                        if *shown != now {
                            *shown = now;
                            cx.notify();
                        }
                        true
                    }
                    _ => false,
                });
                if !going.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }

    fn set_tag_folders(
        &mut self,
        action: &SetImportTagFolders,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Collections go by the same choice.
        self.choices.set(Chosen::TagFolders, action.on);
        cx.notify();
    }

    fn set_archived(&mut self, action: &SetImportArchived, _: &mut Window, cx: &mut Context<Self>) {
        self.choices.set(Chosen::Archived, action.on);
        cx.notify();
    }

    /// Lists what was imported in the main window, and closes this one.
    fn show_imported(&mut self, _: &ShowImported, _: &mut Window, cx: &mut Context<Self>) {
        let State::Done(done) = &self.state else {
            return;
        };
        let show: Box<dyn Action> = match done {
            Done::Bear(done) => Box::new(ShowFolder {
                folder: done.folder.clone(),
            }),
            Done::Links(_) => Box::new(ShowLinks),
        };
        close(cx);
        main_window::show_and(cx, move |_, window, cx| window.dispatch_action(show, cx));
    }

    /// What the window holds, and the buttons under it.
    fn contents(&self, palette: &Palette) -> (Div, Vec<AnyElement>) {
        let action = |id, label, action: Option<Box<dyn Action>>| {
            button(id, label, action, palette).into_any_element()
        };
        let cancel = |label| action("close", label, Some(Box::new(CloseImport)));
        let another = || {
            action(
                "choose-another",
                lang::importing::choose_another(),
                Some(match self.from {
                    From::Bear => Box::new(ImportFromBear) as Box<dyn Action>,
                    From::Links => Box::new(ImportLinks),
                }),
            )
        };
        match &self.state {
            State::Reading => (
                page(
                    lang::importing::reading().into(),
                    self.source.clone(),
                    palette,
                ),
                vec![cancel(lang::common::cancel())],
            ),
            State::Failed(problem) => (
                page(
                    lang::importing::nothing_was_imported().into(),
                    problem.clone(),
                    palette,
                ),
                vec![another(), cancel(lang::common::close())],
            ),
            State::Ready(found) => {
                let count = found.count(self.choices);
                let mut page = page(
                    self.from.counted(count).into(),
                    found.about(&self.source, self.choices).into(),
                    palette,
                );
                let switches = found.switches();
                if !switches.is_empty() {
                    let rows = switches
                        .into_iter()
                        .map(|chosen| switch_row(chosen, self.choices, palette));
                    let rows = div().flex().flex_col().gap(px(14.)).children(rows);
                    page = page.child(card(rows, palette));
                }
                page = page.child(caption(self.from.place(&self.folder), palette));
                let left_out = found.left_out(self.choices);
                if !left_out.is_empty() {
                    page = page.child(sentences(lang::importing::left_out(), left_out, palette));
                }
                let start = (count > 0).then(|| Box::new(StartImport) as Box<dyn Action>);
                (
                    page,
                    vec![
                        cancel(lang::common::cancel()),
                        action("import", lang::importing::import(), start),
                    ],
                )
            }
            State::Importing { written, of } => (
                page(
                    lang::importing::importing().into(),
                    lang::importing::written_of(self.from.counted(*of), written).into(),
                    palette,
                )
                .child(progress(*written, *of, palette)),
                vec![],
            ),
            State::Done(done) => {
                let mut page = page(
                    done.title().into(),
                    done.place(&self.folder).into(),
                    palette,
                );
                let problems = done.problems();
                if !problems.is_empty() {
                    page = page.child(sentences(
                        lang::importing::not_imported(),
                        problems,
                        palette,
                    ));
                }
                (
                    page,
                    vec![
                        action("show-imported", done.show(), Some(Box::new(ShowImported))),
                        cancel(lang::common::done()),
                    ],
                )
            }
        }
    }
}

impl Render for ImportView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::global(cx).clone();
        let (page, buttons) = self.contents(&palette);
        div()
            .id("import")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::start))
            .on_action(cx.listener(Self::set_tag_folders))
            .on_action(cx.listener(Self::set_archived))
            .on_action(cx.listener(Self::show_imported))
            .size_full()
            .flex()
            .flex_col()
            .bg(palette.bg)
            .text_color(palette.fg)
            .font_family(SANS)
            .text_size(px(13.))
            .line_height(relative(1.4))
            .child(
                div()
                    .h(px(TITLE_BAR))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .border_b_1()
                    .border_color(palette.hairline)
                    .text_color(palette.secondary)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.from.title()),
            )
            .child(
                div()
                    .id("import-page")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(page),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .px(px(20.))
                    .py(px(14.))
                    .children(buttons),
            )
    }
}

/// The start of a page: what it is about, and a line under that.
fn page(title: SharedString, about: SharedString, palette: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .px(px(20.))
        .pt(px(18.))
        .pb(px(6.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(
                    div()
                        .id("import-title")
                        .role(Role::Heading)
                        .text_size(px(17.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .child(caption(about, palette)),
        )
}

fn card(body: Div, palette: &Palette) -> Div {
    div()
        .p(px(14.))
        .rounded(px(8.))
        .bg(palette.field)
        .child(body)
}

/// How far an import has got, as a bar.
fn progress(written: usize, of: usize, palette: &Palette) -> impl IntoElement {
    let share = if of == 0 {
        0.
    } else {
        written as f32 / of as f32
    };
    div()
        .id("import-progress")
        .role(Role::ProgressIndicator)
        .aria_label(lang::importing::imported_so_far())
        .w_full()
        .h(px(6.))
        .rounded(px(3.))
        .bg(palette.field)
        .child(
            div()
                .h_full()
                .w(relative(share.clamp(0., 1.)))
                .rounded(px(3.))
                .bg(palette.secondary),
        )
}

/// Something that can be turned off, with what it does under its name.
fn switch_row(chosen: Chosen, choices: Choices, palette: &Palette) -> Div {
    let id = match chosen {
        Chosen::TagFolders => "import-tag-folders",
        Chosen::Archived => "import-archived",
        Chosen::Collections => "import-collections",
    };
    let switch = Switch::new(id)
        .accessibility_label(chosen.title())
        .checked(choices.is_on(chosen))
        .color(palette.secondary)
        .on_click(move |on, window, cx| {
            let on = *on;
            let action: Box<dyn Action> = match chosen {
                Chosen::Archived => Box::new(SetImportArchived { on }),
                Chosen::TagFolders | Chosen::Collections => Box::new(SetImportTagFolders { on }),
            };
            window.dispatch_action(action, cx);
        });
    setting_row(chosen.title(), chosen.about(), switch, palette)
}

fn sentences(title: &'static str, lines: Vec<String>, palette: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(3.))
        .child(
            div()
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.secondary)
                .child(title),
        )
        .children(lines.into_iter().map(|line| caption(line, palette)))
}

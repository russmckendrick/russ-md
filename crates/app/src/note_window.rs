//! Notes in windows of their own (the plan, section 3.17). A window here holds one note
//! and nothing else: a workspace that is only its sheet. The main window stays the place
//! where notes are found and filed.
//!
//! A note is edited in one place at a time. This keeps the list of which notes have a
//! window, which the main window looks at before it opens one, and carries word between
//! the two.
//!
//! A markdown file from outside the notes folder (section 3.35) has such a window too.
//! It is listed by its full path, which no note's path can be, so nothing done to notes
//! touches it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::{
    AnyWindowHandle, App, AppContext, Bounds, Context, Entity, Global, InteractiveElement,
    IntoElement, ParentElement, Pixels, Render, Styled, Subscription, Task, TitlebarOptions,
    WeakEntity, Window, WindowBackgroundAppearance, WindowBounds, WindowOptions, div, point, px,
    size,
};
use russmd_core::index::Index;
use russmd_core::library::Library;
use russmd_core::recent::{OpenWindow, View};

use crate::actions::{CloseWindow, MinimiseWindow, ToggleFullScreen, ZoomWindow};
use crate::layout;
use crate::main_window;
use crate::menu_bar;
use crate::recent;
use crate::session::Session;
use crate::theme::{self, Palette};
use crate::workspace::{Current, Workspace};

/// The design document, section 3.
const WIDTH: f32 = 720.;
const HEIGHT: f32 = 720.;
const MINIMUM_WIDTH: f32 = 420.;
const MINIMUM_HEIGHT: f32 = 320.;
/// How far a new window stands from the main window's corner, and from the one before it.
const STEP: f32 = 28.;

/// A note with a window, from the moment the window is asked for.
struct Open {
    note: PathBuf,
    shown: Option<(AnyWindowHandle, WeakEntity<Workspace>)>,
}

#[derive(Default)]
struct NoteWindows(Vec<Open>);

impl Global for NoteWindows {}

/// What a new window starts from: what the main window knows of the notes folder, so that
/// it is not all read again before the note can be shown.
pub struct Seed {
    pub root: PathBuf,
    pub note: PathBuf,
    pub library: Arc<Library>,
    pub index: Option<Arc<Index>>,
}

/// Whether the note has a window, or one is being opened for it.
pub fn has(note: &Path, cx: &App) -> bool {
    cx.try_global::<NoteWindows>()
        .is_some_and(|open| open.0.iter().any(|open| open.note == note))
}

/// The window of a note, and its workspace.
pub fn of(note: &Path, cx: &App) -> Option<(AnyWindowHandle, Entity<Workspace>)> {
    let open = cx.try_global::<NoteWindows>()?;
    let (window, workspace) = open
        .0
        .iter()
        .find(|open| open.note == note)?
        .shown
        .as_ref()?;
    Some((*window, workspace.upgrade()?))
}

fn all(cx: &App) -> Vec<(PathBuf, AnyWindowHandle, Entity<Workspace>)> {
    cx.try_global::<NoteWindows>()
        .map(|open| {
            open.0
                .iter()
                .filter_map(|open| {
                    let (window, workspace) = open.shown.as_ref()?;
                    Some((open.note.clone(), *window, workspace.upgrade()?))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The windows of files from outside the notes folder, each with its workspace.
pub fn files(cx: &App) -> Vec<(PathBuf, Entity<Workspace>)> {
    all(cx)
        .into_iter()
        // A note is listed by its path in the notes folder, a file by its full path.
        .filter(|(path, ..)| path.is_absolute())
        .map(|(path, _, workspace)| (path, workspace))
        .collect()
}

/// Whether one of these windows is in front.
pub fn is_in_front(cx: &App) -> bool {
    let front = cx.active_window();
    front.is_some() && all(cx).iter().any(|(_, window, _)| Some(*window) == front)
}

/// Brings a note's window forward.
pub fn show(note: &Path, cx: &mut App) {
    if let Some((window, _)) = of(note, cx) {
        cx.defer(move |cx| {
            cx.activate(true);
            let _ = window.update(cx, |_, window, _| window.activate_window());
        });
    }
}

/// Lists the note as having a window, before there is one.
pub fn reserve(note: PathBuf, cx: &mut App) {
    cx.default_global::<NoteWindows>()
        .0
        .push(Open { note, shown: None });
}

/// What a window here is opened for.
enum Contents {
    Note(Seed),
    /// A file from outside the notes folder `root`.
    File {
        root: PathBuf,
        path: PathBuf,
        /// What it showed in the last run, if it is coming back.
        view: Option<View>,
    },
}

/// Opens the window of a note that has been reserved, beside the main window.
pub fn open(seed: Seed, beside: Bounds<Pixels>, cx: &mut App) {
    let note = seed.note.clone();
    open_for(note, Contents::Note(seed), Some(beside), None, cx).detach();
}

/// Opens the window of the file at `path`, which is outside the notes folder `root`, or
/// brings the one it has forward. `path` is its full path with no links in it. If how the
/// window `was` before is remembered, it opens where it was, if it can still be seen
/// there, and shows what it showed. The job is done when the window is open.
pub fn open_file(root: PathBuf, path: PathBuf, was: Option<OpenWindow>, cx: &mut App) -> Task<()> {
    if has(&path, cx) {
        show(&path, cx);
        return Task::ready(());
    }
    reserve(path.clone(), cx);
    let beside =
        Current::get(cx).and_then(|(main, _)| main.update(cx, |_, window, _| window.bounds()).ok());
    let bounds = was
        .as_ref()
        .and_then(|was| was.frame)
        .and_then(|frame| layout::bounds_on_show(frame, (MINIMUM_WIDTH, MINIMUM_HEIGHT), cx));
    let view = was.and_then(|was| was.view);
    cx.activate(true);
    let contents = Contents::File {
        root,
        path: path.clone(),
        view,
    };
    open_for(path, contents, beside, bounds, cx)
}

/// Opens a window at `was`, or beside `beside`, or in the middle of the screen with no
/// main window.
fn open_for(
    key: PathBuf,
    contents: Contents,
    beside: Option<Bounds<Pixels>>,
    was: Option<Bounds<Pixels>>,
    cx: &mut App,
) -> Task<()> {
    let place = cx.default_global::<NoteWindows>().0.len().max(1);
    let off = px(STEP * (1 + (place - 1) % 8) as f32);
    let bounds = match beside {
        Some(beside) => Bounds::new(
            point(beside.origin.x + off, beside.origin.y + off),
            size(px(WIDTH), px(HEIGHT)),
        ),
        None => {
            let mut centred = Bounds::centered(None, size(px(WIDTH), px(HEIGHT)), cx);
            centred.origin.x += off;
            centred.origin.y += off;
            centred
        }
    };
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(was.unwrap_or(bounds))),
        titlebar: Some(TitlebarOptions {
            title: None,
            appears_transparent: true,
            // Level with the path in the strip above the note.
            traffic_light_position: Some(point(px(22.), px(28.))),
        }),
        window_background: WindowBackgroundAppearance::Blurred,
        window_min_size: Some(size(px(MINIMUM_WIDTH), px(MINIMUM_HEIGHT))),
        ..Default::default()
    };
    let opened = gpui_kit::open_window(options, cx, |window, cx| {
        window.defer(cx, theme::tint_window);
        cx.new(|cx| NoteWindow::new(contents, window, cx))
    });
    cx.spawn(async move |cx| {
        if let Err(error) = opened.await {
            eprintln!("russmd: could not open a window for the note: {error}");
            cx.update(|cx| {
                forget(&key, cx);
                recent::window_closed(&key, cx);
                tell_main(cx, move |main, window, cx| {
                    main.note_came_back(&key, None, true, window, cx);
                });
            });
        }
    })
}

/// The window is there, and this is its workspace.
pub fn opened(
    note: &Path,
    window: AnyWindowHandle,
    workspace: WeakEntity<Workspace>,
    cx: &mut App,
) {
    let windows = cx.default_global::<NoteWindows>();
    match windows.0.iter_mut().find(|open| open.note == note) {
        Some(open) => open.shown = Some((window, workspace)),
        None => windows.0.push(Open {
            note: note.to_path_buf(),
            shown: Some((window, workspace)),
        }),
    }
}

/// The note no longer has a window.
pub fn forget(note: &Path, cx: &mut App) {
    cx.default_global::<NoteWindows>()
        .0
        .retain(|open| open.note != note);
}

/// The note has another path.
pub fn renamed(from: &Path, to: &Path, cx: &mut App) {
    for open in &mut cx.default_global::<NoteWindows>().0 {
        if open.note == from {
            open.note = to.to_path_buf();
        }
    }
}

/// Saves what has been typed in every one of these windows: something is about to be done
/// to notes on the disk.
pub fn save_all(cx: &mut App) -> Vec<Task<()>> {
    all(cx)
        .into_iter()
        .filter_map(|(_, window, workspace)| {
            window
                .update(cx, |_, window, cx| {
                    workspace.update(cx, |workspace, cx| workspace.saved_now(window, cx))
                })
                .ok()
        })
        .collect()
}

/// Does something in the workspace of each of these windows whose note `which` picks out.
pub fn each(
    which: impl Fn(&Path) -> bool,
    cx: &mut App,
    mut then: impl FnMut(&mut Workspace, &mut Window, &mut Context<Workspace>),
) {
    for (note, window, workspace) in all(cx) {
        if which(&note) {
            let _ = window.update(cx, |_, window, cx| {
                workspace.update(cx, |workspace, cx| then(workspace, window, cx));
            });
        }
    }
}

/// Has the main window do something. It is brought forward if `bring` says so, and opened
/// if it is closed.
pub fn in_main(
    bring: bool,
    cx: &mut App,
    then: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static,
) {
    if bring || Current::get(cx).is_none() {
        main_window::show_and(cx, then);
    } else {
        tell_main(cx, then);
    }
}

/// Tells the main window something, if it is open.
pub fn tell_main(
    cx: &mut App,
    then: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static,
) {
    cx.defer(move |cx| {
        if let Some((window, workspace)) = Current::get(cx) {
            let _ = window.update(cx, |_, window, cx| {
                workspace.update(cx, |workspace, cx| then(workspace, window, cx));
            });
        }
    });
}

/// The window's root view.
struct NoteWindow {
    view: Entity<Workspace>,
    _subscriptions: Vec<Subscription>,
}

impl NoteWindow {
    fn new(contents: Contents, window: &mut Window, cx: &mut Context<Self>) -> Self {
        theme::refresh(cx);
        // A note's window goes with the notes folder it is in. A file from elsewhere is
        // not in one, and stays.
        let root = match &contents {
            Contents::Note(seed) => Some(seed.root.clone()),
            Contents::File { .. } => None,
        };
        // A file's window is remembered, to come back at the next launch.
        let file = match &contents {
            Contents::Note(_) => None,
            Contents::File { path, .. } => Some(path.clone()),
        };
        if let Some(file) = &file {
            recent::window_at(file, layout::window_frame(window), cx);
        }
        let moved = file.clone();
        let subscriptions = vec![
            cx.observe_window_bounds(window, move |_, window, cx| {
                if let Some(file) = &moved {
                    recent::window_at(file, layout::window_frame(window), cx);
                }
            }),
            cx.observe_window_appearance(window, |_, _, cx| theme::refresh(cx)),
            cx.observe_window_activation(window, move |_, window, cx| {
                if window.is_window_active() {
                    recent::brought_forward(file.as_deref(), cx);
                    theme::refresh_if_system_changed(cx);
                    // The pin and the order in the menu bar are another window's.
                    menu_bar::refresh(cx);
                }
            }),
            cx.observe_global_in::<Palette>(window, |_, window, cx| {
                theme::tint_window(window, cx);
            }),
            // The note is in the folder it was opened from. With another chosen, it goes.
            cx.observe_global_in::<Session>(window, move |_, window, cx| {
                if root.is_some() && Session::global(cx).notes_folder() != root.as_deref() {
                    window.remove_window();
                }
            }),
        ];
        NoteWindow {
            view: cx.new(|cx| match contents {
                Contents::Note(seed) => Workspace::alone(seed, window, cx),
                Contents::File { root, path, view } => {
                    Workspace::outside(root, path, view, window, cx)
                }
            }),
            _subscriptions: subscriptions,
        }
    }
}

impl Render for NoteWindow {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .on_action(|_: &CloseWindow, window, _| window.remove_window())
            .on_action(|_: &MinimiseWindow, window, _| window.minimize_window())
            .on_action(|_: &ZoomWindow, window, _| window.zoom_window())
            .on_action(|_: &ToggleFullScreen, window, _| window.toggle_fullscreen())
            .child(self.view.clone())
    }
}

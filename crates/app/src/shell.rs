//! The window's root view: the first-run choice until a notes folder is set, then the
//! workspace.

use std::path::PathBuf;

use gpui_kit::{
    AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement, Render, Styled,
    Subscription, Window, div,
};

use crate::actions::ToggleFullScreen;
use crate::first_run::FirstRun;
use crate::layout;
use crate::session::Session;
use crate::theme::{self, Palette};
use crate::workspace::Workspace;

enum Screen {
    FirstRun(Entity<FirstRun>),
    Workspace {
        folder: PathBuf,
        view: Entity<Workspace>,
    },
}

pub struct Shell {
    screen: Screen,
    _subscriptions: Vec<Subscription>,
}

impl Shell {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        theme::refresh(cx);
        let subscriptions = vec![
            // Follow macOS between light and dark.
            cx.observe_window_appearance(window, |_, _, cx| theme::refresh(cx)),
            // Reduce Transparency may have been switched while the app was in the background.
            cx.observe_window_activation(window, |_, window, cx| {
                if window.is_window_active() {
                    crate::recent::brought_forward(None, cx);
                }
                if window.is_window_active() {
                    theme::refresh_if_system_changed(cx);
                }
            }),
            // Applying a theme gives GPUI Kit's root view its background back.
            cx.observe_global_in::<Palette>(window, |_, window, cx| {
                theme::tint_window(window, cx);
            }),
            // Where the window is and how big it is are remembered (the plan, section 3.4).
            cx.observe_window_bounds(window, |_, window, cx| {
                layout::window_moved(window, cx);
            }),
            // The notes folder is chosen at first run and can be changed in Settings.
            cx.observe_global_in::<Session>(window, |this, window, cx| {
                this.follow_notes_folder(window, cx);
            }),
        ];
        // Where the window has opened is remembered from the start, not only once it has
        // been moved.
        cx.defer_in(window, |_, window, cx| layout::window_moved(window, cx));
        Shell {
            screen: Self::screen_for(window, cx),
            _subscriptions: subscriptions,
        }
    }

    fn screen_for(window: &mut Window, cx: &mut Context<Self>) -> Screen {
        match Session::global(cx).notes_folder().map(PathBuf::from) {
            Some(folder) => Screen::Workspace {
                view: cx.new(|cx| Workspace::new(folder.clone(), window, cx)),
                folder,
            },
            None => Screen::FirstRun(cx.new(|cx| FirstRun::new(window, cx))),
        }
    }

    /// Shows the notes folder the session now names, if it is not the one on screen.
    fn follow_notes_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let wanted = Session::global(cx).notes_folder();
        let shown = match &self.screen {
            Screen::Workspace { folder, .. } => Some(folder.as_path()),
            Screen::FirstRun(_) => None,
        };
        if wanted != shown {
            self.screen = Self::screen_for(window, cx);
            cx.notify();
        }
    }
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            // The main window alone goes full screen, so the action is answered here and
            // the View menu's item is dimmed when another window is in front.
            .on_action(|_: &ToggleFullScreen, window, _| window.toggle_fullscreen())
            .child(match &self.screen {
                Screen::FirstRun(view) => div()
                    .size_full()
                    .bg(Palette::global(cx).glass)
                    .child(view.clone())
                    .into_any_element(),
                Screen::Workspace { view, .. } => view.clone().into_any_element(),
            })
    }
}

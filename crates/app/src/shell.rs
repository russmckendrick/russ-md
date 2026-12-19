//! The window's root view: the first-run choice until a notes folder is set, then the
//! workspace.

use std::path::PathBuf;

use gpui_kit::{
    AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Subscription, Window,
    div,
};
use russmd_core::locations;

use crate::first_run::{FirstRun, FolderChosen};
use crate::session::Session;
use crate::theme;
use crate::workspace::Workspace;

enum Screen {
    FirstRun(Entity<FirstRun>),
    Workspace(Entity<Workspace>),
}

pub struct Shell {
    screen: Screen,
    _subscriptions: Vec<Subscription>,
}

impl Shell {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        apply_theme(window, cx);
        // Follow macOS between light and dark.
        let mut subscriptions = vec![cx.observe_window_appearance(window, |_, window, cx| {
            apply_theme(window, cx);
            theme::tint_window(window, cx);
        })];

        let screen = match Session::global(cx).notes_folder().map(PathBuf::from) {
            Some(folder) => Screen::Workspace(cx.new(|cx| Workspace::new(folder, window, cx))),
            None => {
                let first_run = cx.new(|cx| FirstRun::new(window, cx));
                subscriptions.push(cx.subscribe_in(
                    &first_run,
                    window,
                    |this, _, event: &FolderChosen, window, cx| {
                        this.use_folder(event.0.clone(), window, cx);
                    },
                ));
                Screen::FirstRun(first_run)
            }
        };
        Shell {
            screen,
            _subscriptions: subscriptions,
        }
    }

    /// Makes `folder` the notes folder: creates it if it is not there, remembers it, and
    /// shows the workspace. The disk work runs off the main thread.
    fn use_folder(&mut self, folder: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let data_dir = Session::global(cx).data_dir.clone();
        let mut settings = Session::global(cx).settings.clone();
        settings.notes_folder = Some(folder.clone());
        let to_save = settings.clone();
        let target = folder.clone();
        let prepared = cx.background_spawn(async move {
            locations::prepare(&target)?;
            to_save.save(&data_dir)
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = prepared.await;
            let _ = this.update_in(cx, |this, window, cx| match result {
                Ok(()) => {
                    cx.global_mut::<Session>().settings = settings;
                    this.screen =
                        Screen::Workspace(cx.new(|cx| Workspace::new(folder, window, cx)));
                    cx.notify();
                }
                Err(error) => {
                    if let Screen::FirstRun(first_run) = &this.screen {
                        first_run.update(cx, |first_run, cx| {
                            first_run.show_problem(error.to_string(), cx);
                        });
                    }
                }
            });
        })
        .detach();
    }
}

fn apply_theme(window: &mut Window, cx: &mut Context<Shell>) {
    let session = Session::global(cx);
    let tokens = session.theme(window.appearance());
    let glass = session.glass_override;
    theme::apply(&tokens, glass, cx);
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(match &self.screen {
            Screen::FirstRun(view) => view.clone().into_any_element(),
            Screen::Workspace(view) => view.clone().into_any_element(),
        })
    }
}

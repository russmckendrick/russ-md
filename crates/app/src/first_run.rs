//! The first-run choice: where should the notes live (the plan, section 3.4).
//!
//! Only locations that exist on this Mac are offered, plus "Choose…". This surface is not
//! in the mockup; it follows the same rules as the rest (the design document, section
//! 7.9): the window is glass and the one solid thing on it is a sheet.

use std::path::PathBuf;

use gpui_kit::{
    AppContext, Context, EventEmitter, FocusHandle, FontWeight, InteractiveElement, IntoElement,
    ParentElement, PathPromptOptions, Render, SharedString, StatefulInteractiveElement, Styled,
    Window, div, px, relative,
};
use russmd_core::locations::{self, Location};

use crate::actions::{ChooseNotesFolder, UseLocation};
use crate::session::Session;
use crate::theme::{Palette, SANS, SERIF};

/// The user picked a notes folder.
pub struct FolderChosen(pub PathBuf);

pub struct FirstRun {
    home: PathBuf,
    /// `None` until the detection has run.
    locations: Option<Vec<Location>>,
    problem: Option<SharedString>,
    focus: FocusHandle,
}

impl EventEmitter<FolderChosen> for FirstRun {}

impl FirstRun {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let home = Session::global(cx).home.clone();
        let focus = cx.focus_handle();
        focus.focus(window, cx);

        // Looking for the folders touches the disk, so it runs off the main thread.
        let detect_in = home.clone();
        let detected = cx.background_spawn(async move { locations::detect(&detect_in) });
        cx.spawn(async move |this, cx| {
            let found = detected.await;
            let _ = this.update(cx, |this, cx| {
                this.locations = Some(found);
                cx.notify();
            });
        })
        .detach();

        FirstRun {
            home,
            locations: None,
            problem: None,
            focus,
        }
    }

    /// Shows why the chosen folder could not be used.
    pub fn show_problem(&mut self, problem: String, cx: &mut Context<Self>) {
        self.problem = Some(problem.into());
        cx.notify();
    }

    fn use_location(&mut self, action: &UseLocation, _: &mut Window, cx: &mut Context<Self>) {
        self.problem = None;
        cx.emit(FolderChosen(action.folder.clone()));
    }

    fn choose(&mut self, _: &ChooseNotesFolder, _: &mut Window, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Use This Folder".into()),
        });
        cx.spawn(async move |this, cx| {
            let folder = match chosen.await {
                Ok(Ok(Some(mut paths))) => paths.pop(),
                // Cancelled, or the panel could not be shown.
                _ => None,
            };
            if let Some(folder) = folder {
                let _ = this.update(cx, |this, cx| {
                    this.problem = None;
                    cx.emit(FolderChosen(folder));
                });
            }
        })
        .detach();
    }

    fn row(
        &self,
        id: usize,
        label: SharedString,
        detail: SharedString,
        action: Box<dyn gpui_kit::Action>,
        palette: &Palette,
    ) -> impl IntoElement + use<> {
        div()
            .id(("location", id))
            .flex()
            .flex_col()
            .gap(px(2.))
            .px(px(12.))
            .py(px(9.))
            .rounded(px(8.))
            .bg(palette.field)
            .hover(|style| style.bg(palette.selection))
            .active(|style| style.bg(palette.pressed))
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.fg)
                    .child(label),
            )
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(palette.muted)
                    .truncate()
                    .child(detail),
            )
            .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
    }
}

impl Render for FirstRun {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::global(cx).clone();

        let mut rows = div().flex().flex_col().gap(px(6.));
        for (index, location) in self.locations.iter().flatten().enumerate() {
            rows = rows.child(self.row(
                index,
                location.label.clone().into(),
                locations::display_path(&location.folder, &self.home).into(),
                Box::new(UseLocation {
                    folder: location.folder.clone(),
                }),
                &palette,
            ));
        }
        if self.locations.is_some() {
            rows = rows.child(self.row(
                usize::MAX,
                "Choose…".into(),
                "Any folder, including an existing folder of markdown files".into(),
                Box::new(ChooseNotesFolder),
                &palette,
            ));
        }

        let sheet = div()
            .w(px(440.))
            .flex()
            .flex_col()
            .gap(px(18.))
            .p(px(32.))
            .rounded(px(12.))
            .bg(palette.bg)
            .shadow(palette.sheet_shadow())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .font_family(SERIF)
                            .text_size(px(24.))
                            .line_height(relative(1.2))
                            .font_weight(FontWeight::BOLD)
                            .text_color(palette.fg)
                            .child("Where should your notes live?"),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .line_height(relative(1.5))
                            .text_color(palette.secondary)
                            .child(
                                "Notes are plain .md files in a folder you choose. \
                                 You can change the folder later in Settings.",
                            ),
                    ),
            )
            .child(rows)
            .children(self.problem.clone().map(|problem| {
                div()
                    .text_size(px(12.))
                    .line_height(relative(1.45))
                    .text_color(palette.fg)
                    .child(problem)
            }));

        div()
            .id("first-run")
            .key_context("FirstRun")
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::use_location))
            .on_action(cx.listener(Self::choose))
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .font_family(SANS)
            .line_height(relative(1.4))
            .child(sheet)
    }
}

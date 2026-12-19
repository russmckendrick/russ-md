//! The first-run choice: where should the notes live (the plan, section 3.4).
//!
//! Only locations that exist on this Mac are offered, plus "Choose…". This surface is not
//! in the mockup; it follows the same rules as the rest (the design document, section
//! 7.9): the window is glass and the one solid thing on it is a sheet.

use std::path::PathBuf;

use gpui_kit::{
    AppContext, Context, FocusHandle, FontWeight, InteractiveElement, IntoElement, ParentElement,
    Render, Styled, Subscription, Window, div, px, relative,
};
use russmd_core::locations::{self, Location};

use crate::folder_choice;
use crate::session::Session;
use crate::theme::{Palette, SANS, SERIF};

pub struct FirstRun {
    home: PathBuf,
    /// `None` until the detection has run.
    locations: Option<Vec<Location>>,
    focus: FocusHandle,
    _session: Subscription,
}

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
            focus,
            // A folder that could not be used is reported through the session.
            _session: cx.observe_global::<Session>(|_, cx| cx.notify()),
        }
    }
}

impl Render for FirstRun {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::global(cx).clone();

        let problem = Session::global(cx).problem.clone();
        let rows = folder_choice::rows(self.locations.as_deref(), &self.home, &palette);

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
            .children(problem.map(|problem| {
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
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .font_family(SANS)
            .line_height(relative(1.4))
            .child(sheet)
    }
}

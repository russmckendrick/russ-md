//! Callouts: what the app has to tell the user about the note in front of them (the
//! design document, section 7.11).
//!
//! A callout is a card at the top of the sheet with an icon, a title, a sentence or two
//! and, where there is something to do about it, one button. Its status (info, success,
//! warning or error) chooses the icon and the three colours, which come from the theme.
//!
//! GPUI Kit's `Alert` is the same idea and is not used: it has no place for a button, and
//! it brings the Kit's own icons and status colours where the design has its own.

use std::path::{Path, PathBuf};

use gpui_kit::{
    Action, FontWeight, InteractiveElement, IntoElement, ParentElement, Role, SharedString,
    StatefulInteractiveElement, Styled, div, px, relative, svg,
};
use russmd_core::settings::Hotkey;
use russmd_core::theme::Status;

use crate::actions::{DismissCallout, OpenNote, RevealInFinder};
use crate::assets::Icon;
use crate::theme::Palette;

/// The most callouts shown at once. An older one makes way for a newer one.
pub const MOST: usize = 3;

pub struct Callout {
    /// Which callout a click on its close button puts away.
    pub id: u64,
    pub status: Status,
    /// What happened, in a few words.
    pub title: SharedString,
    /// The rest of it. May be empty.
    pub text: SharedString,
    pub offer: Option<Offer>,
    /// Whether the next save that works answers it: it says that a save failed.
    pub until_saved: bool,
    /// The system-wide shortcut it is about, if it says that one could not be taken. It
    /// goes when the shortcut is taken after all, changed or turned off.
    pub hotkey: Option<Hotkey>,
    /// Whether it is the one about an update, which changes as the update goes on.
    pub update: bool,
}

/// The one thing a callout offers to do about what it says.
pub enum Offer {
    /// Open a note, which is inside the notes folder.
    Open { label: &'static str, note: PathBuf },
    /// Show a file in Finder: an export, which is wherever the user saved it.
    Reveal(PathBuf),
    /// Anything else, by its named action: what an update offers.
    Do {
        label: &'static str,
        action: Box<dyn Action>,
    },
}

impl Offer {
    /// A button that opens a note.
    pub fn open(label: &'static str, note: PathBuf) -> Self {
        Offer::Open { label, note }
    }

    /// A button that shows a file in Finder.
    pub fn reveal(path: PathBuf) -> Self {
        Offer::Reveal(path)
    }

    /// A button that sends `action`.
    pub fn action_button(label: &'static str, action: impl Action) -> Self {
        Offer::Do {
            label,
            action: Box::new(action),
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Offer::Open { label, .. } | Offer::Do { label, .. } => label,
            Offer::Reveal(_) => "Show in Finder",
        }
    }

    /// The named action the button sends.
    pub fn action(&self) -> Box<dyn Action> {
        match self {
            Offer::Open { note, .. } => Box::new(OpenNote { note: note.clone() }),
            Offer::Reveal(path) => Box::new(RevealInFinder { path: path.clone() }),
            Offer::Do { action, .. } => action.boxed_clone(),
        }
    }

    /// The note it offers to open, if that is what it offers.
    pub fn note(&self) -> Option<&PathBuf> {
        match self {
            Offer::Open { note, .. } => Some(note),
            Offer::Reveal(_) | Offer::Do { .. } => None,
        }
    }

    /// The note it offers has been renamed or moved.
    pub fn note_moved(&mut self, from: &Path, to: &Path) {
        if let Offer::Open { note, .. } = self
            && note == from
        {
            *note = to.to_path_buf();
        }
    }
}

fn glyph(status: Status) -> Icon {
    match status {
        Status::Info => Icon::Info,
        Status::Success => Icon::Success,
        Status::Warning => Icon::Warning,
        Status::Error => Icon::Error,
    }
}

/// What a screen reader says before the title.
fn spoken(status: Status) -> &'static str {
    match status {
        Status::Info => "Information",
        Status::Success => "Done",
        Status::Warning => "Warning",
        Status::Error => "Error",
    }
}

impl Callout {
    pub fn render(&self, palette: &Palette) -> impl IntoElement + use<> {
        let tint = palette.status(self.status);
        let id = self.id;
        let (field, selection, pressed) = (palette.field, palette.selection, palette.pressed);

        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.fg)
                    .child(self.title.clone()),
            )
            .children((!self.text.is_empty()).then(|| {
                div()
                    .mt(px(2.))
                    .text_size(px(12.5))
                    .line_height(relative(1.45))
                    .text_color(palette.secondary)
                    .child(self.text.clone())
            }))
            .children(self.offer.as_ref().map(|offer| {
                let action = offer.action();
                let label = offer.label();
                div().mt(px(9.)).mb(px(1.)).flex().child(
                    div()
                        .id(("callout-offer", id))
                        .role(Role::Button)
                        .aria_label(label)
                        .h(px(26.))
                        .px(px(11.))
                        .flex()
                        .items_center()
                        .rounded(px(6.))
                        .bg(field)
                        .text_size(px(12.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(palette.fg)
                        .hover(move |style| style.bg(selection))
                        .active(move |style| style.bg(pressed))
                        .child(label)
                        .on_click(move |_, window, cx| {
                            window.dispatch_action(action.boxed_clone(), cx);
                        }),
                )
            }));

        let close = div()
            .id(("callout-close", id))
            .role(Role::Button)
            .aria_label("Dismiss")
            .flex_none()
            .size(px(22.))
            .mt(px(-2.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.))
            .hover(move |style| style.bg(field))
            .active(move |style| style.bg(pressed))
            .child(
                svg()
                    .path(Icon::Close.path())
                    .size(px(12.))
                    .flex_none()
                    .text_color(palette.secondary),
            )
            .on_click(move |_, window, cx| {
                window.dispatch_action(DismissCallout { id }.boxed_clone(), cx);
            });

        div()
            .id(("callout", id))
            .role(Role::Alert)
            .aria_label(format!("{}: {}", spoken(self.status), self.title))
            .flex()
            .items_start()
            .gap(px(10.))
            .pl(px(12.))
            .pr(px(8.))
            .py(px(10.))
            .rounded(px(10.))
            .bg(tint.wash)
            .border_1()
            .border_color(tint.edge)
            .child(
                svg()
                    .path(glyph(self.status).path())
                    .size(px(16.))
                    .mt(px(1.))
                    .flex_none()
                    .text_color(tint.mark),
            )
            .child(words)
            .child(close)
    }
}

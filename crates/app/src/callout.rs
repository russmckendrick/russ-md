//! Callouts: what the app has to tell the user about the note in front of them (the
//! design document, section 7.11). Anything else, such as an update or an export, is said
//! in a notification or the system's alert (`crate::notices`, section 7.15).
//!
//! A callout is a card at the top of the sheet with an icon, a title, a sentence or two
//! and, where there is something to do about it, a button, or two for a conflict. Its status (info, success,
//! warning or error) chooses the icon and the three colours, which come from the theme.
//!
//! GPUI Kit's `Alert` is the same idea and is not used: it has no place for a button, and
//! it brings the Kit's own icons and status colours where the design has its own.

use russmd_core::lang;
use std::path::{Path, PathBuf};

use gpui_kit::{
    Action, FontWeight, InteractiveElement, IntoElement, ParentElement, Role, SharedString,
    StatefulInteractiveElement, Styled, div, px, relative, svg,
};
use russmd_core::settings::Hotkey;
use russmd_core::theme::Status;

use crate::actions::{CompareCopy, DismissCallout, OpenNote};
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
    pub offers: Vec<Offer>,
    /// Whether the next save that works answers it: it says that a save failed.
    pub until_saved: bool,
    /// The system-wide shortcut it is about, if it says that one could not be taken. It
    /// goes when the shortcut is taken after all, changed or turned off.
    pub hotkey: Option<Hotkey>,
}

/// What a callout offers to do about what it says: open a note, which is inside the notes
/// folder, or compare a conflict copy with the note it came from. What used to offer other things, an update or an export, is now
/// said in a notification or an alert (`crate::notices`).
pub enum Offer {
    Open {
        label: &'static str,
        note: PathBuf,
    },
    Compare {
        copy: PathBuf,
    },
    /// A button that sends an action of the window it is in.
    Act {
        label: &'static str,
        action: Box<dyn Action>,
    },
}

impl Offer {
    /// A button that opens a note.
    pub fn open(label: &'static str, note: PathBuf) -> Self {
        Offer::Open { label, note }
    }

    /// A button that does something to what is on the sheet.
    pub fn act(label: &'static str, action: impl Action) -> Self {
        Offer::Act {
            label,
            action: Box::new(action),
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Offer::Open { label, .. } | Offer::Act { label, .. } => label,
            Offer::Compare { .. } => lang::notices::compare(),
        }
    }

    /// The named action the button sends.
    pub fn action(&self) -> Box<dyn Action> {
        match self {
            Offer::Open { note, .. } => Box::new(OpenNote { note: note.clone() }),
            Offer::Compare { copy } => Box::new(CompareCopy { copy: copy.clone() }),
            Offer::Act { action, .. } => action.boxed_clone(),
        }
    }

    /// The two things there are to do about a conflict copy.
    pub fn conflict(copy: PathBuf) -> [Offer; 2] {
        [
            Offer::Compare { copy: copy.clone() },
            Offer::open(lang::notices::show_my_version(), copy),
        ]
    }

    /// The note it is about, if it is about one.
    pub fn note(&self) -> Option<&PathBuf> {
        match self {
            Offer::Open { note, .. } | Offer::Compare { copy: note } => Some(note),
            Offer::Act { .. } => None,
        }
    }

    /// The note it offers has been renamed or moved.
    pub fn note_moved(&mut self, from: &Path, to: &Path) {
        if let Offer::Open { note, .. } | Offer::Compare { copy: note } = self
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
        Status::Info => lang::notices::information(),
        Status::Success => lang::common::done(),
        Status::Warning => lang::common::warning(),
        Status::Error => lang::notices::error(),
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
            .children((!self.offers.is_empty()).then(|| {
                let buttons = self.offers.iter().enumerate().map(|(at, offer)| {
                    let action = offer.action();
                    let label = offer.label();
                    div()
                        .id(SharedString::from(format!("callout-offer-{id}-{at}")))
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
                        })
                });
                div()
                    .mt(px(9.))
                    .mb(px(1.))
                    .flex()
                    .gap(px(8.))
                    .children(buttons)
            }));

        let close = div()
            .id(("callout-close", id))
            .role(Role::Button)
            .aria_label(lang::notices::dismiss())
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

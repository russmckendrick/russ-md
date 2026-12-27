//! The update row at the foot of the sidebar (the plan, section 3.15; the design
//! document, section 7.15).
//!
//! It is there from the moment a release is found until the update is done, above the
//! Trash row, and says where the update is: available, downloading, installing,
//! ready, or failed. A click does the next thing: says what the release is, with Install
//! Update or Copy Command; restarts into it once it is installed; or says why it could
//! not be installed. While it downloads and installs, the row only shows how far it has
//! got. What the app says about an update elsewhere is in `update_notices`.

use gpui_kit::{
    Action, App, FontWeight, InteractiveElement, IntoElement, ParentElement, Role, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};
use russmd_core::lang;

use super::{RowStyle, icon};
use crate::actions::{RestartToUpdate, ShowUpdate};
use crate::assets::Icon;
use crate::theme::Palette;
use crate::updates::{self, Phase, Updates};

/// What the row shows: its words, the muted words at its end, and what a click does.
struct Row {
    label: &'static str,
    end: Option<String>,
    glyph: Icon,
    click: Option<Box<dyn Action>>,
}

fn row(phase: &Phase) -> Option<Row> {
    Some(match phase {
        Phase::Idle | Phase::Checking | Phase::Latest | Phase::Failed { release: None, .. } => {
            return None;
        }
        Phase::Available(release) => Row {
            label: lang::updates::update_available(),
            end: Some(release.version.to_string()),
            glyph: Icon::Update,
            click: Some(Box::new(ShowUpdate)),
        },
        Phase::Downloading {
            received, total, ..
        } => Row {
            label: lang::updates::downloading(),
            end: Some(match updates::percent(*received, *total) {
                Some(percent) => format!("{percent}%"),
                None => lang::common::mb(received.div_ceil(1024 * 1024)),
            }),
            glyph: Icon::Update,
            click: None,
        },
        Phase::Installing(_) => Row {
            label: lang::updates::installing(),
            end: None,
            glyph: Icon::Update,
            click: None,
        },
        // The version is left off: the words are what matter now, and they need the room.
        Phase::Ready(_) => Row {
            label: lang::updates::restart_to_update(),
            end: None,
            glyph: Icon::Update,
            click: Some(Box::new(RestartToUpdate)),
        },
        Phase::Failed {
            release: Some(_), ..
        } => Row {
            label: lang::updates::update_failed(),
            end: None,
            glyph: Icon::Warning,
            click: Some(Box::new(ShowUpdate)),
        },
    })
}

/// The row, while there is an update to show.
pub(super) fn render_update_row(palette: &Palette, cx: &App) -> Option<impl IntoElement + use<>> {
    let row = row(&Updates::global(cx).phase)?;
    let spoken: SharedString = match &row.end {
        Some(end) => format!("{}, {end}", row.label).into(),
        None => row.label.into(),
    };
    let base = div()
        .id("update-row")
        .aria_label(spoken)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .px(px(8.))
        .py(px(6.))
        .rounded(px(7.))
        .text_size(px(13.))
        .text_color(palette.fg)
        .child(icon(row.glyph, 16., palette.secondary))
        // The words give way before the figure at the end, which is the news.
        .child(div().flex_1().min_w_0().truncate().child(row.label))
        .children(row.end.map(|end| {
            div()
                .flex_none()
                .text_size(px(11.))
                .font_weight(FontWeight::NORMAL)
                .text_color(palette.muted)
                .child(end)
        }));
    Some(match row.click {
        Some(action) => base
            .role(Role::Button)
            // Something to do, not a place to go: it is never the selected row.
            .map_selected(false, palette)
            .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx)),
        None => base.role(Role::Status),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use russmd_core::update::{Asset, Release, Version};

    fn release() -> Release {
        Release {
            version: Version::parse("0.0.5").unwrap_or_else(|| unreachable!("a version")),
            page: String::new(),
            image: Asset {
                name: String::new(),
                url: String::new(),
                size: 100,
            },
            checksum: None,
        }
    }

    #[test]
    fn the_row_is_shown_only_while_there_is_an_update() {
        assert!(row(&Phase::Idle).is_none());
        assert!(row(&Phase::Latest).is_none());
        assert!(
            row(&Phase::Failed {
                release: None,
                problem: "offline".into()
            })
            .is_none()
        );
        let available = row(&Phase::Available(release())).map(|row| (row.label, row.end));
        assert_eq!(
            available,
            Some(("Update available", Some("0.0.5".to_owned())))
        );
    }

    #[test]
    fn the_download_shows_how_far_it_has_got() {
        let downloading = row(&Phase::Downloading {
            release: release(),
            received: 42,
            total: Some(100),
        })
        .map(|row| (row.label, row.end, row.click.is_some()));
        assert_eq!(
            downloading,
            Some(("Downloading", Some("42%".to_owned()), false))
        );
    }
}

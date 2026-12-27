//! A tag is on links and notes alike, so where one is listed the others are too. On the
//! Links page the links come first, and in the note list the notes do.

use std::collections::HashSet;
use std::path::PathBuf;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Role,
    SharedString, StatefulInteractiveElement, Styled, Window, div, list, px,
};
use russmd_core::link::Place;
use russmd_core::{dates, lang, tags};

use super::super::pinning::render_label;
use super::super::{Selection, Workspace};
use super::{SIDE, Shown, letter, link_title, said_from, shot};
use crate::actions::ShowNote;
use crate::theme::Palette;
use russmd_core::emoji;

/// A row of a tag's page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Row {
    Label {
        text: &'static str,
        second: bool,
    },
    /// A row of cards, or one link of the list.
    Links(usize),
    /// A note, by its place in the library.
    Note(usize),
}

/// The rows of a tag's page. The links have a label only to part them from the notes.
fn rows(links: usize, notes: &[usize]) -> Vec<Row> {
    let mut rows = Vec::with_capacity(links + notes.len() + 2);
    if links > 0 && !notes.is_empty() {
        rows.push(Row::Label {
            text: lang::common::links_caps(),
            second: false,
        });
    }
    rows.extend((0..links).map(Row::Links));
    if !notes.is_empty() {
        rows.push(Row::Label {
            text: lang::common::notes_caps(),
            second: links > 0,
        });
        rows.extend(notes.iter().copied().map(Row::Note));
    }
    rows
}

impl Workspace {
    /// The tag whose links and notes are shown, on the page or in the note list.
    pub(in crate::workspace) fn tag_on_show(&self) -> Option<&str> {
        match &self.selection {
            Selection::Tag(key) | Selection::Links(Place::Tag(key)) => Some(key),
            _ => None,
        }
    }

    /// A tag as it is written, where it is still in a note or a link.
    pub(in crate::workspace) fn tag_written(&self, key: &str) -> String {
        self.tags
            .iter()
            .find(|tag| tag.key == key)
            .map_or_else(|| key.to_owned(), |tag| tag.name.clone())
    }

    /// The links with a tag. The index says, which has read all of each file, and so does
    /// a link that it has not read again yet.
    pub(in crate::workspace) fn links_with_tag(&self, key: &str) -> HashSet<PathBuf> {
        let mut with = self.index.links_tagged(key);
        with.extend(
            self.library
                .links
                .iter()
                .filter(|link| {
                    link.page
                        .tags
                        .iter()
                        .any(|tag| tags::is_under(&tags::key(tag), key))
                })
                .map(|link| link.rel.clone()),
        );
        with
    }

    /// The links the note list has under a tag's notes, the last one saved first, as places
    /// in the library.
    pub(in crate::workspace) fn links_listed(&self) -> Vec<usize> {
        let Selection::Tag(key) = &self.selection else {
            return Vec::new();
        };
        let with = self.links_with_tag(key);
        self.library
            .links
            .iter()
            .enumerate()
            .filter(|(_, link)| with.contains(&link.rel))
            .map(|(at, _)| at)
            .collect()
    }

    /// The notes a tag's page has under its links. A search is of links only.
    pub(super) fn notes_with_tag(&self, searching: bool) -> Vec<usize> {
        let Selection::Links(Place::Tag(key)) = &self.selection else {
            return Vec::new();
        };
        if searching {
            return Vec::new();
        }
        let with = self.index.tagged(key);
        self.library
            .notes
            .iter()
            .enumerate()
            .filter(|(_, note)| with.contains(&note.rel))
            .map(|(at, _)| at)
            .collect()
    }

    /// Links and then notes. Unlike the page's other places its rows are not all as high.
    pub(super) fn render_tag_page(
        &mut self,
        as_list: bool,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let across = self.saved.across;
        let now = rows(
            self.saved.shown.len().div_ceil(across),
            &self.saved.tag_notes,
        );
        if now != self.saved.tag_rows || (as_list, self.saved.size) != self.saved.tag_drawn {
            let top = self.saved.tag_list.logical_scroll_top();
            self.saved.tag_list.reset(now.len());
            self.saved.tag_list.scroll_to(top);
            self.saved.tag_rows = now;
            self.saved.tag_drawn = (as_list, self.saved.size);
        }
        let palette = palette.clone();
        list(
            self.saved.tag_list.clone(),
            cx.processor(move |this, row: usize, window, cx| {
                let today = crate::session::Session::global(cx).clock.today();
                let drawn = match this.saved.tag_rows.get(row).cloned() {
                    Some(Row::Label { text, second }) => div()
                        .px(px(SIDE - 10.))
                        .pb(px(6.))
                        .child(render_label(text.into(), second, &palette))
                        .into_any_element(),
                    Some(Row::Links(row)) if as_list => {
                        this.render_link_row(row, today, &palette, window, cx)
                    }
                    Some(Row::Links(row)) => {
                        this.render_card_row(row, across, today, &palette, window, cx)
                    }
                    Some(Row::Note(at)) => this.render_note_row(at, &palette),
                    None => div().into_any_element(),
                };
                this.read_link_pictures(window, cx);
                drawn
            }),
        )
        .flex_1()
        .min_h_0()
        .into_any_element()
    }

    fn render_note_row(&self, at: usize, palette: &Palette) -> AnyElement {
        let Some(note) = self.library.notes.get(at) else {
            return div().into_any_element();
        };
        let title: SharedString = emoji::shown(&note.title).into_owned().into();
        let date = dates::local(note.modified)
            .map(|when| dates::relative_label(when, self.today))
            .unwrap_or_default();
        let show = ShowNote {
            note: note.rel.clone(),
        };
        let hover = palette.hover;
        div()
            .px(px(SIDE))
            .child(
                div()
                    .id(("note-with-tag", at))
                    .role(Role::Button)
                    .aria_label(title.clone())
                    .aria_description(date.clone())
                    .relative()
                    .px(px(12.))
                    .py(px(10.))
                    .rounded(px(10.))
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(14.))
                            .child(link_title(14.5).flex_1().min_w_0().truncate().child(title))
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(px(11.))
                                    .text_color(palette.muted)
                                    .child(date),
                            ),
                    )
                    .when(!note.snippet.is_empty(), |row| {
                        row.child(
                            div()
                                .mt(px(2.))
                                .truncate()
                                .text_size(px(12.5))
                                .text_color(palette.secondary)
                                .child(emoji::shown(&note.snippet).into_owned()),
                        )
                    })
                    .child(rule(palette))
                    .on_click(move |_, window, cx| {
                        window.dispatch_action(Box::new(show.clone()), cx);
                    }),
            )
            .into_any_element()
    }

    /// A link in the note list, under the notes with the same tag. A click opens its page,
    /// as it does everywhere.
    pub(in crate::workspace) fn render_listed_link(
        &mut self,
        at: usize,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(link) = self.library.links.get(at).cloned() else {
            return div().into_any_element();
        };
        let title = link.page.title.clone();
        let thumb = div()
            .relative()
            .flex_none()
            .w(px(46.))
            .h(px(30.))
            .rounded(px(6.))
            .bg(palette.code_background)
            .child(match self.picture_of(&link) {
                Shown::Picture(picture) => shot(picture).rounded(px(6.)).into_any_element(),
                Shown::None | Shown::Letter => letter(&title, 14., palette).into_any_element(),
                Shown::Reading => div().into_any_element(),
            });
        self.read_link_pictures(window, cx);
        let hover = palette.hover;
        let row = div()
            .id(("listed-link", at))
            .relative()
            .w_full()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(12.))
            .py(px(8.))
            .rounded(px(10.))
            .hover(move |style| style.bg(hover));
        self.linked_to(row, at, &link, cx)
            .child(thumb)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(link_title(14.5).truncate().child(title))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::NORMAL)
                            .text_color(palette.muted)
                            .child(said_from(&link)),
                    ),
            )
            .child(rule(palette))
            .into_any_element()
    }
}

fn rule(palette: &Palette) -> gpui_kit::Div {
    div()
        .absolute()
        .left(px(12.))
        .right(px(12.))
        .bottom_0()
        .h(px(1.))
        .bg(palette.hairline)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_part_the_links_from_the_notes() {
        let label = |text, second| Row::Label { text, second };
        assert_eq!(rows(0, &[]), []);
        assert_eq!(rows(2, &[]), [Row::Links(0), Row::Links(1)]);
        assert_eq!(rows(0, &[4]), [label("NOTES", false), Row::Note(4)]);
        assert_eq!(
            rows(1, &[4, 7]),
            [
                label("LINKS", false),
                Row::Links(0),
                label("NOTES", true),
                Row::Note(4),
                Row::Note(7)
            ]
        );
    }
}

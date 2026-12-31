//! The strip above the note: the path of the note, each folder in it a way to that folder,
//! and the button that opens the note's menu (the design document, section 7.3).

use russmd_core::lang;
use std::path::{Path, PathBuf};

use gpui_kit::{
    Action, Context, InteractiveElement, IntoElement, ParentElement, Role,
    StatefulInteractiveElement, Styled, Window, div, point, px,
};
use russmd_core::library::{INBOX_FOLDER, Note};

use super::{Workspace, icon};
use crate::actions::{
    AddFileToInbox, ExportHtml, ExportPdf, ExportWord, ManageTemplates, PrintNote, RevealInFinder,
    ShowFolder, ShowHistory, ShowInbox, ShowNoteMenu, ToggleNoteInfo,
};
use crate::assets::Icon;
use crate::menus::{self, Entry};
use crate::theme::Palette;
use crate::tip;

/// The folders a note is in, from the top: the name and the path of each.
fn folders_of(rel: &Path) -> Vec<(String, PathBuf)> {
    let mut path = PathBuf::new();
    rel.parent()
        .into_iter()
        .flat_map(Path::components)
        .map(|part| {
            path.push(part);
            (
                part.as_os_str().to_string_lossy().into_owned(),
                path.clone(),
            )
        })
        .collect()
}

impl Workspace {
    /// `Work / Projects / Project kickoff`. The folders give way first when there is not
    /// room for all of it.
    pub(super) fn render_crumbs(
        &self,
        note: &Note,
        palette: &Palette,
        show_name: bool,
    ) -> impl IntoElement + use<> {
        let hover = palette.hover;
        let name = note
            .rel
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut crumbs = div().flex().items_center().min_w_0();
        for (at, (name, folder)) in folders_of(&note.rel).into_iter().enumerate() {
            // The sidebar does not have the templates' folder: Settings has what is in it.
            let templates = self.is_template(&folder);
            let label = if templates {
                lang::templates::manage_templates_label().to_owned()
            } else {
                lang::notes::show_the_folder(&name)
            };
            let show: Box<dyn Action> = if templates {
                Box::new(ManageTemplates)
            } else if folder == Path::new(INBOX_FOLDER) {
                Box::new(ShowInbox)
            } else {
                Box::new(ShowFolder { folder })
            };
            if at > 0 {
                crumbs = crumbs.child(div().flex_none().text_color(palette.muted).child("/"));
            }
            crumbs = crumbs.child(
                div()
                    .id(("crumb", at))
                    .role(Role::Button)
                    .aria_label(label)
                    .min_w(px(24.))
                    .px(px(5.))
                    .py(px(3.))
                    .rounded(px(5.))
                    .truncate()
                    .hover(move |style| style.bg(hover))
                    .child(name)
                    .on_click(move |_, window, cx| {
                        window.dispatch_action(show.boxed_clone(), cx);
                    }),
            );
        }
        if !show_name {
            return crumbs;
        }
        if note.rel.components().count() > 1 {
            crumbs = crumbs.child(div().flex_none().text_color(palette.muted).child("/"));
        }
        crumbs.child(
            div()
                .flex_shrink_0()
                .max_w(px(360.))
                .px(px(5.))
                .truncate()
                .child(name),
        )
    }

    /// The button at the end of the strip.
    pub(super) fn render_more_button(&self, palette: &Palette) -> impl IntoElement + use<> {
        let hover = palette.hover;
        div()
            .id("note-actions")
            .role(Role::Button)
            .aria_label(lang::notes::note_actions())
            .ml(px(4.))
            .size(px(28.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(7.))
            .hover(move |style| style.bg(hover))
            .child(icon(Icon::More, 16., palette.secondary))
            .tooltip(tip::plain(lang::notes::note_actions()))
            .on_click(|_, window, cx| window.dispatch_action(Box::new(ShowNoteMenu), cx))
    }

    /// The menu of the open note, under the button at the end of the strip.
    pub(super) fn show_note_menu(
        &mut self,
        _: &ShowNoteMenu,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(outside) = &self.outside {
            let entries = vec![
                Entry::item(
                    lang::common::show_in_finder(),
                    RevealInFinder {
                        path: outside.path().to_path_buf(),
                    },
                ),
                Entry::item(lang::notes::add_a_copy_to_inbox(), AddFileToInbox),
                Entry::Separator,
                Entry::item(lang::common::export_as_web_page(), ExportHtml),
                Entry::item(lang::common::export_as_pdf(), ExportPdf),
                Entry::item(lang::common::export_as_word_document(), ExportWord),
                Entry::item(lang::common::print(), PrintNote),
            ];
            let width = window.viewport_size().width;
            menus::show(entries, point(width - px(54.), px(56.)), window, cx);
            return;
        }
        let Some(open) = self.open.clone().filter(|_| !self.is_unwritten()) else {
            return;
        };
        let mut entries = self.note_menu(&[open], cx);
        // Before Move to Trash, which stays the last.
        let last = entries.len().saturating_sub(1);
        let info = if self.info_is_open() {
            lang::notes::hide_note_info()
        } else {
            lang::notes::show_note_info()
        };
        entries.splice(
            last..last,
            [
                Entry::item(info, ToggleNoteInfo),
                Entry::item(lang::common::show_earlier_versions(), ShowHistory),
                Entry::Separator,
                Entry::item(lang::common::export_as_web_page(), ExportHtml),
                Entry::item(lang::common::export_as_pdf(), ExportPdf),
                Entry::item(lang::common::export_as_word_document(), ExportWord),
                Entry::item(lang::common::print(), PrintNote),
                Entry::Separator,
            ],
        );
        let width = window.viewport_size().width;
        menus::show(entries, point(width - px(54.), px(56.)), window, cx);
    }

    /// Whether the sheet has a note the menu is about.
    pub(super) fn has_note_menu(&self) -> bool {
        (self.open.is_some() || self.outside.is_some())
            && matches!(self.sheet, super::SheetState::Note)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_names_each_folder_from_the_top() {
        assert_eq!(
            folders_of(Path::new("Work/Projects/Kickoff.md")),
            [
                ("Work".to_owned(), PathBuf::from("Work")),
                ("Projects".to_owned(), PathBuf::from("Work/Projects"))
            ]
        );
        assert!(folders_of(Path::new("Kickoff.md")).is_empty());
    }
}

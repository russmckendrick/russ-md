//! What is asked for from outside the window: an address of the app, a file opened from
//! Finder, and a note handed to another app (the plan, section 3.17).

use russmd_core::lang;
use std::path::{Path, PathBuf};

use std::time::Duration;

use gpui_kit::{ClipboardItem, Context, Pixels, Point, Task, Window, point, px};
use russmd_core::address::{self, Asked};
use russmd_core::library::INBOX_FOLDER;
use russmd_core::links::Names;
use russmd_core::theme::Status;
use russmd_core::vault;

use super::{Selection, Workspace};
use crate::Session;
use crate::actions::{CopyNoteLink, SearchNotes, ShareNotes, ShareOpenNote};
use crate::sharing;

/// How often a save that is waited for is asked whether it is over, and how many times. A
/// save that cannot be made says so above the note, and is not waited for for ever.
const SAVE_POLL: Duration = Duration::from_millis(30);
const SAVE_POLLS: usize = 100;

impl Workspace {
    /// Does what an address asks for. While the notes folder is still being read for the
    /// first time it waits for that, and takes the place of the note the app opens on.
    pub fn answer(&mut self, asked: Asked, window: &mut Window, cx: &mut Context<Self>) {
        if !self.scanned {
            self.asked = Some(asked);
            return;
        }
        match asked {
            Asked::Today => self.bring_up_today(window, cx),
            Asked::Todo => self.show_todo_page(window, cx),
            Asked::Note(name) => self.show_named(&name, window, cx),
            Asked::Search(text) => {
                self.search_notes(&SearchNotes, window, cx);
                self.search_for(text, window, cx);
            }
            // `crate::opening` answers these without the window.
            Asked::Capture(_)
            | Asked::AddTodo(_)
            | Asked::SaveLink { .. }
            | Asked::Shared(_)
            | Asked::File(_) => {}
        }
    }

    /// Shows the note at this path, or the one a wiki link with this name would lead to.
    fn show_named(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let note = self
            .library
            .note_at(Path::new(name))
            .map(|note| note.rel.clone())
            .or_else(|| {
                Names::of(&self.library)
                    .resolve(Path::new(""), name)
                    .map(Path::to_path_buf)
            });
        match note {
            Some(note) => {
                self.list_with(&note, Selection::AllNotes, window, cx);
                self.go_to_note(note, None, window, cx);
            }
            None => {
                if self.open.is_none() {
                    self.open_at_launch(window, cx);
                }
                self.call_out(
                    Status::Info,
                    lang::common::there_is_no_note_at_this(),
                    lang::folders::is_not_in_the_notes_folder(name),
                    None,
                    cx,
                );
            }
        }
    }

    /// Has the list be one the note is in: the one on show, or else `other`.
    pub(super) fn list_with(
        &mut self,
        note: &Path,
        other: Selection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(
            self.selection,
            Selection::Todo | Selection::Explore | Selection::Links(_)
        ) || self.row_of(note).is_none()
        {
            self.select(other, window, cx);
            if self.daily_date(note).is_some() {
                self.list_the_days(cx);
            }
        }
    }

    /// Adds copies of files from elsewhere to the Inbox, and shows the last of them.
    pub fn bring_in(&mut self, from: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        let root = self.root.clone();
        let today = Session::global(cx).clock.today();
        self.run(
            window,
            cx,
            false,
            move || {
                Ok(from
                    .iter()
                    .map(|path| vault::bring_in(&root, path, Path::new(INBOX_FOLDER), today))
                    .collect::<Vec<_>>())
            },
            |this, brought, window, cx| {
                this.disk_changed();
                let mut last = None;
                let mut left = Vec::new();
                for one in brought {
                    match one {
                        Ok(brought) => {
                            last = Some(brought.rel);
                            left.extend(brought.left);
                        }
                        Err(error) => this.report(&error, cx),
                    }
                }
                if !left.is_empty() {
                    this.call_out(
                        Status::Info,
                        lang::folders::some_files_were_not_copied(),
                        lang::folders::still_where_they_were(left.join(", ")),
                        None,
                        cx,
                    );
                }
                if let Some(rel) = last {
                    this.list_with(&rel, Selection::Inbox, window, cx);
                    this.go_to_note(rel, None, window, cx);
                }
            },
        );
    }

    // ----- Handing a note to another app ------------------------------------------------

    pub(super) fn copy_note_link(
        &mut self,
        action: &CopyNoteLink,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let link = address::of_note(&action.note);
        // As with Copy on a block of code, a driver run can leave the clipboard alone.
        if cfg!(feature = "driver") && std::env::var_os("RUSSMD_DRIVER_KEEP_CLIPBOARD").is_some() {
            eprintln!("russmd: copied: {link}");
        } else {
            cx.write_to_clipboard(ClipboardItem::new_string(link));
        }
    }

    /// The button above the note, and File → Share: the open note, or the selected ones.
    pub(super) fn share_open_note(
        &mut self,
        _: &ShareOpenNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let notes = self.selected_notes();
        // Under the Share button.
        let at = point(window.viewport_size().width - px(76.), px(48.));
        self.share(notes, at, window, cx);
    }

    /// Share in a note's menu: under the pointer.
    pub(super) fn share_notes(
        &mut self,
        action: &ShareNotes,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.share(action.notes.clone(), window.mouse_position(), window, cx);
    }

    fn share(
        &mut self,
        notes: Vec<PathBuf>,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if notes.is_empty() {
            return;
        }
        let paths: Vec<PathBuf> = notes.iter().map(|note| self.root.join(note)).collect();
        // What has been typed goes with the note.
        let saving = self.saved_now(window, cx);
        cx.spawn(async move |_, cx| {
            saving.await;
            cx.update(|cx| sharing::share(paths, at, cx));
        })
        .detach();
    }

    /// Saves what has been typed now, and ends when it is on the disk.
    pub fn saved_now(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Task<()> {
        self.save(window, cx);
        cx.spawn_in(window, async move |this, cx| {
            for _ in 0..SAVE_POLLS {
                let saved = this.read_with(cx, |this, _| {
                    this.doc.as_ref().is_none_or(|doc| !doc.busy && !doc.dirty)
                });
                if saved.unwrap_or(true) {
                    return;
                }
                cx.background_executor().timer(SAVE_POLL).await;
            }
        })
    }
}

//! What is done to notes and folders: new, move, rename and Trash (the plan, section
//! 3.5). Every one is a named action, runs its disk work off the main thread, and leaves
//! the sidebar and the list to the watcher, which reads the folder again when it changes.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::{
    App, AppContext, Context, Focusable, Window,
    component::input::{InputEvent, InputState},
};
use russmd_core::index::Index;
use russmd_core::library::{self, Folder, INBOX_FOLDER, Scope};
use russmd_core::{Result, images, vault};

use super::linking::Moved;
use super::{Renaming, Selection, Workspace, can_move_folder, is_within, trashed};
use crate::actions::{
    CancelFolderName, MoveFolder, MoveNote, NewFolder, NewFolderIn, NewNote, NewNoteIn,
    RenameFolder, RevealInFinder, SetNotePinned, TrashFolder, TrashNote, TrashOpenNote,
};
use crate::document;
use crate::menus::Entry;
use crate::pins;
use crate::session::Session;

impl Workspace {
    /// Runs `job` off the main thread and hands what it made to `done`. A failure is
    /// shown above the note. `holds_note` says that the job was given the open note's
    /// lock, and so the note was marked busy for it.
    pub(super) fn run<T: Send + 'static>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        holds_note: bool,
        job: impl FnOnce() -> Result<T> + Send + 'static,
        done: impl FnOnce(&mut Self, T, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let job = cx.background_spawn(async move { job() });
        cx.spawn_in(window, async move |this, cx| {
            let made = job.await;
            let _ = this.update_in(cx, |this, window, cx| match made {
                Ok(made) => done(this, made, window, cx),
                Err(error) => {
                    this.report(&error, cx);
                    if holds_note {
                        if let Some(doc) = this.doc.as_mut() {
                            doc.busy = false;
                        }
                        this.after_job(window, cx);
                    }
                }
            });
        })
        .detach();
    }

    // ----- Notes -----------------------------------------------------------------------

    pub(super) fn new_note(&mut self, _: &NewNote, window: &mut Window, cx: &mut Context<Self>) {
        // "The current folder" (the plan, section 3.8) is the folder on show. With no
        // folder on show, a new note goes where unsorted notes go.
        let folder = match &self.selection {
            Selection::Folder(folder) => folder.clone(),
            Selection::Today
            | Selection::AllNotes
            | Selection::Inbox
            | Selection::Tag(_)
            | Selection::Trash
            | Selection::Todo => PathBuf::from(INBOX_FOLDER),
        };
        self.create_note(folder, window, cx);
    }

    pub(super) fn new_note_in(
        &mut self,
        action: &NewNoteIn,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.create_note(action.folder.clone(), window, cx);
    }

    fn create_note(&mut self, folder: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let root = self.root.clone();
        let into = folder.clone();
        self.run(
            window,
            cx,
            false,
            move || vault::create_note(&root, &into),
            move |this, note, window, cx| {
                // Show the folder the note is in, if the list is showing another.
                // A new note has no tags, so a list of one tag's notes would not show it.
                let listed = !matches!(this.selection, Selection::Tag(_))
                    && match this.selection.scope(&this.daily_folder) {
                        Scope::All => true,
                        Scope::Folder(shown) => is_within(&note, &shown),
                    };
                if !listed {
                    this.selection = if folder == Path::new(INBOX_FOLDER) {
                        Selection::Inbox
                    } else {
                        Selection::Folder(folder)
                    };
                    this.refresh_list(None, cx);
                }
                // The caret goes after the heading mark, ready for the title.
                this.focus_on_load = true;
                this.show_note(note, window, cx);
            },
        );
    }

    /// Shows a note saved from the menu bar's quick entry box, ready to edit: its folder
    /// in the list if the list is showing another, the note on the sheet, the caret at
    /// its end.
    pub fn show_saved_note(&mut self, note: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let listed = !matches!(self.selection, Selection::Tag(_))
            && match self.selection.scope(&self.daily_folder) {
                Scope::All => true,
                Scope::Folder(shown) => is_within(&note, &shown),
            };
        if !listed {
            self.selection = Selection::Inbox;
            self.refresh_list(None, cx);
        }
        self.focus_on_load = true;
        self.show_note(note, window, cx);
    }

    pub(super) fn trash_open_note(
        &mut self,
        _: &TrashOpenNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(note) = self.open.clone() {
            self.delete_note(note, window, cx);
        }
    }

    pub(super) fn trash_note(
        &mut self,
        action: &TrashNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.delete_note(action.note.clone(), window, cx);
    }

    fn delete_note(&mut self, note: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let root = self.root.clone();
        let bin = self.trashed.bin();
        let now = trashed::moment(cx);
        let name = self
            .library
            .note_at(&note)
            .map(|listed| listed.title.clone())
            .unwrap_or_else(|| stem_of(&note));
        // The images only this note shows go to the Trash with it. Whether another note
        // shows one is read from the index, and from the open note as it is being typed
        // when that is another note, since the index may not have its latest text yet.
        // A note that has not been downloaded is not read for its images: reading it
        // would fetch it.
        let index = Arc::clone(&self.index);
        let open_text = self
            .doc
            .as_ref()
            .is_some_and(|doc| doc.rel != note)
            .then(|| self.editor.read(cx).value().to_string());
        let read = !self
            .library
            .note_at(&note)
            .is_some_and(|listed| listed.cloud);
        if self.open.as_ref() != Some(&note) {
            self.run(
                window,
                cx,
                false,
                {
                    let note = note.clone();
                    move || {
                        let going = images_going(&root, &note, read, &index, open_text.as_deref());
                        bin.discard(&root, &note, &going, now)
                    }
                },
                move |this, done, _, cx| {
                    this.note_trashed(&note, cx);
                    this.discarded(&name, done, cx);
                },
            );
            return;
        }
        // The note after it in the list is shown next, or the one before.
        let at = self.visible.iter().position(|index| {
            self.library
                .notes
                .get(*index)
                .is_some_and(|listed| listed.rel == note)
        });
        let next = at.and_then(|at| {
            let neighbour = if at + 1 < self.visible.len() {
                Some(at + 1)
            } else {
                at.checked_sub(1)
            };
            neighbour
                .and_then(|at| self.visible.get(at))
                .and_then(|index| self.library.notes.get(*index))
                .map(|listed| listed.rel.clone())
        });
        // The note goes to the Trash as it is on disk plus whatever was saved; what is
        // being typed this instant is not saved first, since the note is being deleted.
        // The job waits for a save that is already running, so that the save cannot put
        // the file back after it has gone.
        let disk = self.doc.take().map(|doc| doc.disk);
        self.close_note(window, cx);
        self.run(
            window,
            cx,
            false,
            {
                let note = note.clone();
                move || {
                    let going = images_going(&root, &note, read, &index, None);
                    let discard = |rel: &Path| bin.discard(&root, rel, &going, now);
                    match disk {
                        Some(disk) => document::holding(&disk, discard),
                        None => discard(&note),
                    }
                }
            },
            move |this, done, window, cx| {
                this.note_trashed(&note, cx);
                this.discarded(&name, done, cx);
                if let (Some(next), None) = (next, this.open.as_ref()) {
                    this.show_note(next, window, cx);
                }
            },
        );
    }

    pub(super) fn move_note(
        &mut self,
        action: &MoveNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let root = self.root.clone();
        let note = action.note.clone();
        let folder = action.folder.clone();
        let open = self.doc.as_mut().filter(|doc| doc.rel == note && !doc.busy);
        match open {
            Some(doc) => {
                // The open note moves under its own lock, so a save goes to the new place.
                doc.busy = true;
                let disk = doc.disk.clone();
                let from = note.clone();
                self.run(
                    window,
                    cx,
                    true,
                    move || document::move_to(&root, &disk, &folder),
                    move |this, moved, window, cx| {
                        if let Some(doc) = this.doc.as_mut() {
                            doc.busy = false;
                        }
                        if let Some(moved) = moved {
                            this.moved_to(moved.clone(), cx);
                            // Links written with the note's folder follow it.
                            this.relink(Moved::Note { from, to: moved }, window, cx);
                        }
                        this.after_job(window, cx);
                    },
                );
            }
            None => {
                // If the open note is mid-save, its `Disk` would not learn the new path;
                // the move waits for the save by trying again when it ends. In practice a
                // save lasts milliseconds and a drag does not.
                if self.doc.as_ref().is_some_and(|doc| doc.rel == note) {
                    let action = action.clone();
                    cx.spawn_in(window, async move |this, cx| {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(100))
                            .await;
                        let _ = this.update_in(cx, |this, window, cx| {
                            this.move_note(&action, window, cx);
                        });
                    })
                    .detach();
                    return;
                }
                let from = note.clone();
                self.run(
                    window,
                    cx,
                    false,
                    move || vault::move_note(&root, &note, &folder),
                    move |this, moved, window, cx| {
                        if let Some(moved) = moved {
                            this.relink(Moved::Note { from, to: moved }, window, cx);
                        }
                    },
                );
            }
        }
    }

    // ----- Folders ---------------------------------------------------------------------

    pub(super) fn new_folder(
        &mut self,
        _: &NewFolder,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.create_folder(PathBuf::new(), window, cx);
    }

    pub(super) fn new_folder_in(
        &mut self,
        action: &NewFolderIn,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.create_folder(action.parent.clone(), window, cx);
    }

    fn create_folder(&mut self, parent: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let root = self.root.clone();
        let inside = parent.clone();
        self.run(
            window,
            cx,
            false,
            move || vault::create_folder(&root, &inside),
            move |this, folder, window, cx| {
                if !parent.as_os_str().is_empty() {
                    this.expanded.insert(parent);
                }
                // As in Finder: the new folder is there, with its name ready to type over.
                this.name_folder(folder, window, cx);
            },
        );
    }

    pub(super) fn rename_folder(
        &mut self,
        action: &RenameFolder,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.name_folder(action.folder.clone(), window, cx);
    }

    /// Puts a field in place of the folder's name in the sidebar. Return or leaving the
    /// field takes the new name; Escape leaves the old one.
    fn name_folder(&mut self, folder: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        // The name is typed in the sidebar.
        self.reveal_sidebar(window, cx);
        let name = folder
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(name));
        input.update(cx, |input, cx| {
            input.select_all(window, cx);
            input.focus(window, cx);
        });
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } | InputEvent::Blur => {
                    this.take_folder_name(window, cx);
                }
                InputEvent::Change | InputEvent::Focus => {}
            },
        );
        self.renaming = Some(Renaming {
            folder,
            input,
            _subscriptions: vec![subscription],
        });
        cx.notify();
    }

    pub(super) fn cancel_folder_name(
        &mut self,
        _: &CancelFolderName,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.renaming.take().is_some() {
            self.focus.focus(window, cx);
            cx.notify();
        }
    }

    fn take_folder_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(renaming) = self.renaming.take() else {
            return;
        };
        if renaming.input.focus_handle(cx).is_focused(window) {
            self.focus.focus(window, cx);
        }
        cx.notify();
        let name = renaming.input.read(cx).value().to_string();
        let folder = renaming.folder;
        let unchanged = folder
            .file_name()
            .is_some_and(|current| current.to_string_lossy() == name.trim());
        if name.trim().is_empty() || unchanged {
            return;
        }

        self.relocate_folder(folder, window, cx, move |root, from| {
            vault::rename_folder(root, from, &name)
        });
    }

    /// Moves a folder into another: a drop on a folder in the sidebar, or Move To on its
    /// menu. Links are fixed as they are for a renamed folder.
    pub(super) fn move_folder(
        &mut self,
        action: &MoveFolder,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !can_move_folder(&action.folder, &action.into) {
            return;
        }
        let into = action.into.clone();
        // The folder it goes into is opened, so that it can be seen arriving.
        if !into.as_os_str().is_empty() {
            self.expanded.insert(into.clone());
        }
        self.relocate_folder(action.folder.clone(), window, cx, move |root, from| {
            vault::move_folder(root, from, &into)
        });
    }

    /// Renames or moves a folder with `job`, which is given the notes folder and the
    /// folder's path in it and answers with the folder's new path, and then has
    /// everything that named the folder follow it.
    fn relocate_folder(
        &mut self,
        folder: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
        job: impl FnOnce(&Path, &Path) -> Result<Option<PathBuf>> + Send + 'static,
    ) {
        let root = self.root.clone();
        let from = folder.clone();
        // If the open note is inside the folder, the job takes its lock: the note's
        // path changes with the folder's, and a save must not land in between.
        let disk = self
            .doc
            .as_mut()
            .filter(|doc| is_within(&doc.rel, &folder))
            .map(|doc| {
                doc.busy = true;
                doc.disk.clone()
            });
        let holds_note = disk.is_some();
        self.run(
            window,
            cx,
            holds_note,
            move || {
                let job = || job(&root, &from);
                match &disk {
                    Some(disk) => document::with_folder(disk, &from, job),
                    None => job(),
                }
            },
            move |this, moved, window, cx| {
                if let Some(doc) = this.doc.as_mut() {
                    doc.busy = false;
                }
                if let Some(moved) = moved {
                    this.folder_moved(&folder, &moved, cx);
                    // Links written with the folder's path follow it.
                    let moved = Moved::Folder {
                        from: folder,
                        to: moved,
                    };
                    this.relink(moved, window, cx);
                }
                this.after_job(window, cx);
            },
        );
    }

    /// A folder has a new path; everything that named it or something in it follows.
    fn folder_moved(&mut self, from: &Path, to: &Path, cx: &mut Context<Self>) {
        let moved = |path: &Path| path.strip_prefix(from).ok().map(|inside| to.join(inside));
        if let Selection::Folder(selected) = &self.selection
            && let Some(selected) = moved(selected)
        {
            self.selection = Selection::Folder(selected);
        }
        self.expanded = self
            .expanded
            .drain()
            .map(|folder| moved(&folder).unwrap_or(folder))
            .collect();
        if let Some(open) = self.doc.as_ref().and_then(|doc| moved(&doc.rel)) {
            self.moved_to(open, cx);
        } else if let Some(open) = self.open.as_deref().and_then(moved) {
            self.linked.set_note(Some(open.clone()));
            self.open = Some(open);
        }
        // A folder kept from assistants is still kept from them at its new path.
        if Session::global(cx).settings.clone().folder_moved(from, to) {
            Session::change(cx, |session| {
                session.settings.folder_moved(from, to);
            });
        }
        cx.notify();
    }

    pub(super) fn trash_folder(
        &mut self,
        action: &TrashFolder,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let root = self.root.clone();
        let folder = action.folder.clone();
        // As with a note: the open note goes with its folder, after any save in hand.
        let disk = if self
            .open
            .as_ref()
            .is_some_and(|open| is_within(open, &folder))
        {
            let disk = self.doc.take().map(|doc| doc.disk);
            self.close_note(window, cx);
            disk
        } else {
            None
        };
        if let Selection::Folder(selected) = &self.selection
            && is_within(selected, &folder)
        {
            self.selection = Selection::AllNotes;
            self.refresh_list(None, cx);
        }
        let bin = self.trashed.bin();
        let now = trashed::moment(cx);
        self.run(
            window,
            cx,
            false,
            {
                let folder = folder.clone();
                move || {
                    let discard = |_: &Path| bin.discard(&root, &folder, &[], now);
                    match &disk {
                        Some(disk) => document::holding(disk, discard),
                        None => discard(&folder),
                    }
                }
            },
            move |this, done, _, cx| {
                this.folder_trashed(&folder, cx);
                let name = stem_of(&folder);
                this.discarded(&name, done, cx);
            },
        );
    }

    // ----- Context menus ---------------------------------------------------------------

    /// The menu of a note in the list.
    pub(super) fn note_menu(&self, note: &Path, cx: &App) -> Vec<Entry> {
        let pinned = pins::is_pinned(&self.root, note, cx);
        let here = note.parent().unwrap_or(Path::new(""));
        let mut folders = Vec::new();
        if !here.as_os_str().is_empty() {
            folders.push(Entry::item(
                "Notes Folder",
                MoveNote {
                    note: note.to_path_buf(),
                    folder: PathBuf::new(),
                },
            ));
        }
        fn list(folders: &[Folder], depth: usize, note: &Path, here: &Path, into: &mut Vec<Entry>) {
            for folder in folders {
                if folder.rel != here {
                    into.push(Entry::item(
                        format!("{}{}", "    ".repeat(depth), folder.name),
                        MoveNote {
                            note: note.to_path_buf(),
                            folder: folder.rel.clone(),
                        },
                    ));
                }
                list(&folder.children, depth + 1, note, here, into);
            }
        }
        list(&self.library.folders, 0, note, here, &mut folders);
        vec![
            Entry::item(
                if pinned { "Unpin Note" } else { "Pin Note" },
                SetNotePinned {
                    note: note.to_path_buf(),
                    pinned: !pinned,
                },
            ),
            Entry::Separator,
            Entry::submenu("Move To", folders),
            Entry::Separator,
            Entry::item(
                "Reveal in Finder",
                RevealInFinder {
                    path: self.root.join(note),
                },
            ),
            Entry::Separator,
            Entry::item(
                "Move to Trash",
                TrashNote {
                    note: note.to_path_buf(),
                },
            ),
        ]
    }

    /// The menu of a folder in the sidebar.
    pub(super) fn folder_menu(&self, folder: &Path) -> Vec<Entry> {
        // Everywhere the folder could go: the top of the notes folder and every folder
        // but itself, the folders inside it and the one it is in.
        let mut places = Vec::new();
        if can_move_folder(folder, Path::new("")) {
            places.push(Entry::item(
                "Notes Folder",
                MoveFolder {
                    folder: folder.to_path_buf(),
                    into: PathBuf::new(),
                },
            ));
        }
        fn list(folders: &[Folder], depth: usize, moving: &Path, into: &mut Vec<Entry>) {
            for folder in folders {
                // Nothing inside the folder being moved can take it.
                if folder.rel == moving {
                    continue;
                }
                if can_move_folder(moving, &folder.rel) {
                    into.push(Entry::item(
                        format!("{}{}", "    ".repeat(depth), folder.name),
                        MoveFolder {
                            folder: moving.to_path_buf(),
                            into: folder.rel.clone(),
                        },
                    ));
                }
                list(&folder.children, depth + 1, moving, into);
            }
        }
        list(&self.library.folders, 0, folder, &mut places);
        let move_to = if places.is_empty() {
            Vec::new()
        } else {
            vec![Entry::submenu("Move To", places)]
        };
        let mut entries = vec![
            Entry::item(
                "New Note",
                NewNoteIn {
                    folder: folder.to_path_buf(),
                },
            ),
            Entry::item(
                "New Folder",
                NewFolderIn {
                    parent: folder.to_path_buf(),
                },
            ),
            Entry::Separator,
            Entry::item(
                "Rename",
                RenameFolder {
                    folder: folder.to_path_buf(),
                },
            ),
        ];
        entries.extend(move_to);
        entries.extend([
            Entry::item(
                "Reveal in Finder",
                RevealInFinder {
                    path: self.root.join(folder),
                },
            ),
            Entry::Separator,
            Entry::item(
                "Move to Trash",
                TrashFolder {
                    folder: folder.to_path_buf(),
                },
            ),
        ]);
        entries
    }

    /// The menu of the sidebar itself, away from any row.
    pub(super) fn sidebar_menu(&self) -> Vec<Entry> {
        vec![Entry::item("New Folder", NewFolder)]
    }
}

/// The images in `assets/` that go to the Trash with the note at `note`: those it shows
/// that no other note mentions (see [`images::going_with`]). The note's text is read,
/// unless `read` is false, and then none go. The other notes' texts come from `index`,
/// with `open`, the text of another note being typed, added to them.
fn images_going(
    root: &Path,
    note: &Path,
    read: bool,
    index: &Index,
    open: Option<&str>,
) -> Vec<PathBuf> {
    let text = read
        .then(|| vault::resolve(root, note).ok())
        .flatten()
        .and_then(|path| library::read_note(&path).ok());
    match &text {
        Some(text) => {
            let others = index.texts_but(note).map(|mut others| {
                others.extend(open);
                others
            });
            images::going_with(text, note, others.as_deref())
        }
        None => Vec::new(),
    }
}

/// A note's or a folder's name, from its path, for when the library has no title for it.
fn stem_of(rel: &Path) -> String {
    rel.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::can_move_folder;

    #[test]
    fn a_folder_can_go_anywhere_but_into_itself_or_where_it_is() {
        let can = |folder: &str, into: &str| can_move_folder(Path::new(folder), Path::new(into));
        assert!(can("Work", "Archive"));
        assert!(can("Work/Projects", ""));
        assert!(can("Work/Projects", "Work/Clients"));
        // A name that only starts the same way is another folder.
        assert!(can("Work", "Workshop"));
        // Itself, a folder inside it, and the folder it is in already.
        assert!(!can("Work", "Work"));
        assert!(!can("Work", "Work/Projects"));
        assert!(!can("Work", ""));
        assert!(!can("Work/Projects", "Work"));
        // The notes folder itself is not a folder to move.
        assert!(!can("", "Work"));
    }
}

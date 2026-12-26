//! What is done to notes and folders: new, move, rename, duplicate and Trash (the plan,
//! section 3.5), and the menus that offer it. Every one is a named action, runs its disk
//! work off the main thread, and leaves the sidebar and the list to the watcher, which
//! reads the folder again when it changes. What can be taken back goes through `filing`.

use std::path::{Path, PathBuf};

use gpui_kit::{
    App, AppContext, Context, Focusable, Window,
    component::input::{InputEvent, InputState},
};
use russmd_core::library::{Folder, INBOX_FOLDER};
use russmd_core::{Result, note, template, vault};

use super::filing::Job;
use super::{Renaming, Selection, SheetState, Workspace, can_move_folder};
use crate::actions::{
    AddStarterTemplate, CancelName, CloseSearch, CompareCopy, CopyNoteLink, CustomiseFolder,
    DuplicateNotes, DuplicateOpenNote, ExploreNote, MakeDailyTemplate, MoveFolder, MoveNotes,
    NewFolder, NewFolderIn, NewFromTemplate, NewNote, NewNoteIn, NewTemplate, OpenNoteInWindow,
    RenameFolder, RenameNote, RenameOpenNote, RevealInFinder, SetNotesPinned, ShareNotes,
    TrashFolder, TrashNotes, TrashOpenNote,
};
use crate::document::InFlight;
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

    /// The folder a new note goes in: the one on show ("the current folder", section 3.8 of
    /// the plan). With no folder on show it goes where unsorted notes go.
    fn folder_for_new(&self) -> PathBuf {
        match &self.selection {
            Selection::Folder(folder) => folder.clone(),
            Selection::Today
            | Selection::AllNotes
            | Selection::Inbox
            | Selection::Tag(_)
            | Selection::Search(_)
            | Selection::Trash
            | Selection::Todo
            | Selection::Explore
            | Selection::Links(_) => PathBuf::from(INBOX_FOLDER),
        }
    }

    pub fn new_note(&mut self, _: &NewNote, window: &mut Window, cx: &mut Context<Self>) {
        let folder = self.folder_for_new();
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
        // A note made among the templates is one.
        let template = self.is_template(&folder);
        let begins = self.folder_template(&folder, cx).filter(|_| !template);
        let when = Session::global(cx).clock.now();
        if template {
            self.create_with(folder, window, cx, move || {
                template::create_template(&root, &into).map(|note| (note, None))
            });
        } else if let Some(begins) = begins {
            self.create_with(folder, window, cx, move || {
                template::create(&root, &begins, &into, when).map(|(note, at)| (note, Some(at)))
            });
        } else {
            self.begin_note(folder, window, cx);
        }
    }

    /// Shows an empty note that is to be in `folder`. It has no file until something is
    /// written in it, so one that is left as it is leaves nothing behind (the plan, section
    /// 3.5).
    fn begin_note(&mut self, folder: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_unwritten() {
            if self.doc.as_ref().is_some_and(|doc| {
                !doc.dirty
                    && doc.on_disk == vault::NEW_NOTE_TEXT
                    && doc.place.key().parent() == Some(folder.as_path())
            }) {
                // It is on the sheet already.
                self.caret_to_end(window, cx);
                return;
            }
            if self.doc.as_ref().is_some_and(|doc| doc.dirty) {
                // What has been typed in one is saved, and takes its name, before the next is
                // given one: it may be the same.
                self.close_note(window, cx);
                self.sheet = SheetState::Loading;
            }
        }
        let root = self.root.clone();
        let into = folder.clone();
        let settled = InFlight::settled_in(&root.join(&folder), cx);
        cx.spawn_in(window, async move |this, cx| {
            settled.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let place = move || vault::new_note_place(&root, &into);
                this.run(window, cx, false, place, move |this, note, window, cx| {
                    this.unwritten = Some((note.clone(), vault::NEW_NOTE_TEXT.to_owned()));
                    this.show_new(note, folder, None, window, cx);
                });
            });
        })
        .detach();
    }

    /// Makes a note in `folder` with `make`, which says where the note is and where in it
    /// the caret goes, if that is not at its end, and shows it ready to be written.
    pub(super) fn create_with(
        &mut self,
        folder: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
        make: impl FnOnce() -> Result<(PathBuf, Option<usize>)> + Send + 'static,
    ) {
        self.run(
            window,
            cx,
            false,
            make,
            move |this, (note, caret), window, cx| this.show_new(note, folder, caret, window, cx),
        );
    }

    /// Shows a note that is new in `folder`, ready to be written, with the caret at `caret`
    /// or else at its end.
    fn show_new(
        &mut self,
        note: PathBuf,
        folder: PathBuf,
        caret: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Show the folder the note is in, if the list is showing another.
        if !self.would_list(&note, cx) {
            self.selection = if folder == Path::new(INBOX_FOLDER) {
                Selection::Inbox
            } else {
                Selection::Folder(folder)
            };
            self.refresh_list(None, cx);
        }
        // The caret goes after the heading mark, ready for the title.
        self.focus_on_load = true;
        self.caret_on_load = caret;
        self.show_note(note, window, cx);
    }

    /// Whether the list is one that a new note at `note` is in. A new note has no tags, so a
    /// list of one tag's notes is not.
    fn would_list(&self, note: &Path, cx: &App) -> bool {
        !matches!(self.selection, Selection::Tag(_))
            && self.scope(cx).holds(note, self.daily_date(note).is_some())
    }

    /// Shows a note saved from the menu bar's quick entry box, ready to edit: its folder
    /// in the list if the list is showing another, the note on the sheet, the caret at
    /// its end.
    pub fn show_saved_note(&mut self, note: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if !self.would_list(&note, cx) {
            self.selection = Selection::Inbox;
            self.refresh_list(None, cx);
        }
        self.focus_on_load = true;
        self.show_note(note, window, cx);
    }

    // ----- Templates (the plan, section 3.32) --------------------------------------------

    pub(super) fn is_template(&self, note: &Path) -> bool {
        template::is_template(&self.templates_folder, note)
    }

    /// Makes a note from a template, in the folder on show.
    pub fn new_from_template(
        &mut self,
        action: &NewFromTemplate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // With the templates on show, the note is still a note and not another of them.
        let folder = Some(self.folder_for_new())
            .filter(|folder| !self.is_template(folder))
            .unwrap_or_else(|| PathBuf::from(INBOX_FOLDER));
        let root = self.root.clone();
        let (template, into) = (action.template.clone(), folder.clone());
        let when = Session::global(cx).clock.now();
        self.create_with(folder, window, cx, move || {
            template::create(&root, &template, &into, when).map(|(note, at)| (note, Some(at)))
        });
    }

    pub fn new_template(&mut self, _: &NewTemplate, window: &mut Window, cx: &mut Context<Self>) {
        self.create_note(PathBuf::from(&self.templates_folder), window, cx);
    }

    /// Adds one of the templates the app has ready, and opens it.
    pub fn add_starter_template(
        &mut self,
        action: &AddStarterTemplate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let root = self.root.clone();
        let folder = self.templates_folder.clone();
        let name = action.name.clone();
        self.run(
            window,
            cx,
            false,
            move || template::create_starter(&root, &folder, &name),
            |this, note, window, cx| {
                if let Some(note) = note {
                    this.show_note(note, window, cx);
                }
            },
        );
    }

    /// Makes a template of what a daily note has without one, has the new daily notes begin
    /// from it, and opens it to be changed.
    pub fn make_daily_template(
        &mut self,
        _: &MakeDailyTemplate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let root = self.root.clone();
        let folder = self.templates_folder.clone();
        let into = PathBuf::from(&folder);
        self.run(
            window,
            cx,
            false,
            move || template::create_daily_template(&root, &folder),
            move |this, note, window, cx| {
                let within = note.strip_prefix(&into).ok().map(Path::to_path_buf);
                Session::change(cx, |session| session.settings.daily_template = within);
                this.focus_on_load = true;
                this.show_note(note, window, cx);
            },
        );
    }

    /// The template the daily notes begin from has another name, or is somewhere else in
    /// its folder. Moved out of the folder it is no longer a template.
    pub(super) fn daily_template_follows(&self, from: &Path, to: &Path, cx: &mut Context<Self>) {
        if Session::global(cx).settings.daily_template().as_deref() != Some(from) {
            return;
        }
        let within = to
            .strip_prefix(&self.templates_folder)
            .ok()
            .map(Path::to_path_buf);
        Session::change(cx, |session| session.settings.daily_template = within);
    }

    pub(super) fn trash_open_note(
        &mut self,
        _: &TrashOpenNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let notes = self.selected_notes();
        if !notes.is_empty() {
            self.file(Job::TrashNotes { notes }, window, cx);
        }
    }

    pub(super) fn trash_notes(
        &mut self,
        action: &TrashNotes,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let notes = action.notes.clone();
        self.file(Job::TrashNotes { notes }, window, cx);
    }

    pub(super) fn move_notes(
        &mut self,
        action: &MoveNotes,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let job = Job::MoveNotes {
            notes: action.notes.clone(),
            folder: action.folder.clone(),
        };
        self.file(job, window, cx);
    }

    pub(super) fn duplicate_open_note(
        &mut self,
        _: &DuplicateOpenNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let notes = self.selected_notes();
        if !notes.is_empty() {
            self.file(Job::Duplicate { notes }, window, cx);
        }
    }

    pub(super) fn duplicate_notes(
        &mut self,
        action: &DuplicateNotes,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let notes = action.notes.clone();
        self.file(Job::Duplicate { notes }, window, cx);
    }

    pub(super) fn rename_open_note(
        &mut self,
        _: &RenameOpenNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(note) = self.open.clone().filter(|_| !self.is_unwritten()) {
            self.name_note(note, window, cx);
        }
    }

    pub(super) fn rename_note(
        &mut self,
        action: &RenameNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.name_note(action.note.clone(), window, cx);
    }

    /// Whether a note can be given another title here. A daily note's name is its date.
    pub(super) fn can_rename(&self, note: &Path) -> bool {
        vault::follows_title(self.places(), note) || self.is_template(note)
    }

    /// Puts a field in place of the note's title in the list. Return or leaving the field
    /// takes the new title, which is the note's heading and its file name, or a template's
    /// file name alone; Escape leaves the old one.
    fn name_note(&mut self, note: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_rename(&note) {
            return;
        }
        self.reveal_list(window, cx);
        if self.search.is_some() {
            self.close_search(&CloseSearch, window, cx);
        }
        // The title is typed in the note's row, so the list must have it.
        if self.row_of(&note).is_none() {
            self.selection = Selection::AllNotes;
            self.refresh_list(None, cx);
        }
        let Some(at) = self.row_of(&note) else {
            return;
        };
        self.reveal_row(at);
        // The open note's title as it is being typed, which the list may not have yet.
        let typed = self
            .doc
            .as_ref()
            .filter(|doc| doc.place.key() == note && !self.is_template(&note))
            .and_then(|_| note::title(&self.editor.read(cx).value()));
        let title = typed
            .or_else(|| self.library.note_at(&note).map(|note| note.title.clone()))
            .unwrap_or_default();
        self.name(note, false, title, window, cx);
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
    pub(super) fn name_folder(
        &mut self,
        folder: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The name is typed in the sidebar, or in the row of collections on the page.
        if !(self.is_collection(&folder) && !self.collections_in_sidebar(cx)) {
            self.reveal_sidebar(window, cx);
        }
        let name = folder
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.name(folder, true, name, window, cx);
    }

    /// The field for a new name, with the old one in it ready to type over.
    fn name(
        &mut self,
        path: PathBuf,
        folder: bool,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| InputState::new(window, cx).default_value(name.clone()));
        input.update(cx, |input, cx| {
            input.select_all(window, cx);
            input.focus(window, cx);
        });
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } | InputEvent::Blur => {
                    this.take_name(window, cx);
                }
                InputEvent::Change | InputEvent::Focus => {}
            },
        );
        self.renaming = Some(Renaming {
            path,
            folder,
            was: name,
            input,
            _subscriptions: vec![subscription],
        });
        cx.notify();
    }

    pub(super) fn cancel_name(
        &mut self,
        _: &CancelName,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(renaming) = self.renaming.take() {
            self.focus_after_naming(&renaming, window, cx);
            cx.notify();
        }
    }

    /// The keyboard goes back to the column the name was typed in.
    fn focus_after_naming(&self, renaming: &Renaming, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_collection(&renaming.path) && self.shows_links() {
            self.saved.focus.focus(window, cx);
        } else if renaming.folder {
            self.columns.sidebar.focus(window, cx);
        } else {
            self.columns.list.focus(window, cx);
        }
    }

    fn take_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(renaming) = self.renaming.take() else {
            return;
        };
        if renaming.input.focus_handle(cx).is_focused(window) {
            self.focus_after_naming(&renaming, window, cx);
        }
        cx.notify();
        let name = renaming.input.read(cx).value().trim().to_owned();
        if name.is_empty() || name == renaming.was {
            return;
        }
        let job = if renaming.folder {
            Job::RenameFolder {
                folder: renaming.path,
                name,
            }
        } else {
            Job::RenameNote {
                note: renaming.path,
                title: name.split_whitespace().collect::<Vec<_>>().join(" "),
            }
        };
        self.file(job, window, cx);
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
        // The folder it goes into is opened, so that it can be seen arriving.
        if !action.into.as_os_str().is_empty() {
            self.expanded.insert(action.into.clone());
        }
        let job = Job::MoveFolder {
            folder: action.folder.clone(),
            into: action.into.clone(),
        };
        self.file(job, window, cx);
    }

    /// A folder has a new path; everything that named it or something in it follows.
    pub(super) fn folder_moved(&mut self, from: &Path, to: &Path, cx: &mut Context<Self>) {
        let moved = |path: &Path| path.strip_prefix(from).ok().map(|inside| to.join(inside));
        if let Selection::Folder(selected) = &self.selection
            && let Some(selected) = moved(selected)
        {
            self.selection = Selection::Folder(selected);
        }
        self.links_follow(from, to, cx);
        self.expanded = self
            .expanded
            .drain()
            .map(|folder| moved(&folder).unwrap_or(folder))
            .collect();
        if let Some(open) = self.doc.as_ref().and_then(|doc| moved(doc.place.key())) {
            self.moved_to(open, cx);
        } else if let Some(open) = self.open.as_deref().and_then(moved) {
            self.linked.set_note(Some(open.clone()));
            self.open = Some(open);
        }
        self.details_follow(from, to, cx);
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
        let folder = action.folder.clone();
        self.file(Job::TrashFolder { folder }, window, cx);
    }

    // ----- Context menus ---------------------------------------------------------------

    /// The menu of one note, or of several that are selected.
    pub(super) fn note_menu(&self, notes: &[PathBuf], cx: &App) -> Vec<Entry> {
        // Several are unpinned only if all of them are pinned.
        let pinned = notes
            .iter()
            .all(|note| pins::is_pinned(&self.root, note, cx));
        // The folder they are all in, which is not somewhere to move them to.
        let mut parents = notes.iter().map(|note| note.parent());
        let here = parents
            .next()
            .flatten()
            .filter(|first| parents.all(|parent| parent == Some(first)));
        let move_to = |folder: &Path| MoveNotes {
            notes: notes.to_vec(),
            folder: folder.to_path_buf(),
        };
        let mut folders = Vec::new();
        if here != Some(Path::new("")) {
            folders.push(Entry::item("Notes Folder", move_to(Path::new(""))));
        }
        fn list(
            folders: &[Folder],
            depth: usize,
            here: Option<&Path>,
            move_to: &impl Fn(&Path) -> MoveNotes,
            into: &mut Vec<Entry>,
        ) {
            for folder in folders {
                if Some(folder.rel.as_path()) != here {
                    into.push(Entry::item(
                        format!("{}{}", "    ".repeat(depth), folder.name),
                        move_to(&folder.rel),
                    ));
                }
                list(&folder.children, depth + 1, here, move_to, into);
            }
        }
        list(&self.library.folders, 0, here, &move_to, &mut folders);
        let one = match notes {
            [note] => Some(note),
            _ => None,
        };
        let mut entries = Vec::new();
        if let Some(note) = one.filter(|_| !self.alone) {
            entries.extend([
                Entry::item(
                    "Open in New Window",
                    OpenNoteInWindow { note: note.clone() },
                ),
                Entry::Separator,
            ]);
        }
        entries.extend([
            Entry::item(
                match (pinned, one.is_some()) {
                    (true, true) => "Unpin Note",
                    (false, true) => "Pin Note",
                    (true, false) => "Unpin Notes",
                    (false, false) => "Pin Notes",
                },
                SetNotesPinned {
                    notes: notes.to_vec(),
                    pinned: !pinned,
                },
            ),
            Entry::Separator,
        ]);
        if let Some(note) = one {
            let rename = RenameNote { note: note.clone() };
            entries.push(if self.can_rename(note) {
                Entry::item("Rename", rename)
            } else {
                Entry::disabled("Rename", rename)
            });
        }
        entries.extend([
            Entry::item(
                "Duplicate",
                DuplicateNotes {
                    notes: notes.to_vec(),
                },
            ),
            Entry::submenu("Move To", folders),
            Entry::submenu("Tags", self.tags_menu(notes)),
            Entry::Separator,
            Entry::item(
                "Share…",
                ShareNotes {
                    notes: notes.to_vec(),
                },
            ),
        ]);
        if let Some(note) = one {
            // A conflict copy, while the note it came from is there.
            if !self.alone && self.original_of(note).is_some() {
                entries.push(Entry::item(
                    "Compare with Original",
                    CompareCopy { copy: note.clone() },
                ));
            }
            entries.extend([
                Entry::item("Explore Links", ExploreNote { note: note.clone() }),
                Entry::item("Copy Link", CopyNoteLink { note: note.clone() }),
                Entry::item(
                    "Reveal in Finder",
                    RevealInFinder {
                        path: self.root.join(note),
                    },
                ),
            ]);
        }
        entries.push(Entry::Separator);
        entries.push(Entry::item(
            "Move to Trash",
            TrashNotes {
                notes: notes.to_vec(),
            },
        ));
        entries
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
            Entry::item(
                "Customise Folder…",
                CustomiseFolder {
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

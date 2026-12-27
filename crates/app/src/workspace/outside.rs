//! A markdown file from outside the notes folder, edited where it is (the plan, section
//! 3.35). Its window is a note's window with the sheet alone, and the file is all it has:
//! no name that follows the title, no conflict copy, no earlier versions, no links or
//! tags, and no image put into it.
//!
//! Nothing is written beside the file. When it has changed or gone while there is typing
//! that is not saved, the user is asked what to keep. If the window closes before they
//! have said, or a save cannot be made, the text is kept in the app's own folder and
//! offered when the file is next opened.

use std::path::{Path, PathBuf};

use gpui_kit::{
    AnyElement, App, AppContext, Context, Div, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Role, SharedString, Stateful, StatefulInteractiveElement, Styled, Task, Window,
    div, px,
};
use russmd_core::reading::{self, LinkTarget};
use russmd_core::recent::View;
use russmd_core::theme::Status;
use russmd_core::watch::{self, FolderWatcher};
use russmd_core::{lang, library, outside, passage, settings::EditorStyle, text};

use super::finding::Jump;
use super::inline::Anchor;
use super::{Mode, SETTLE, SheetState, Workspace};
use crate::actions::{
    AddFileToInbox, CloseWindow, KeepMyText, OpenFile, OpenLink, OpenWikiLink, RevealInFinder,
    ShowTag, UseFileText,
};
use crate::callout::Offer;
use crate::document::{self, Document, InFlight, Place, sentence};
use crate::note_window;
use crate::notices::{self, Answer, Level};
use crate::recent::{self, folder_shown};
use crate::session::Session;
use crate::spelling::Spelling;
use crate::theme::Palette;

/// What a window of such a file keeps of it.
pub(super) struct Outside {
    /// The file, by its full path with no links in it.
    path: PathBuf,
    /// The folder its images and relative links are looked for in.
    base: PathBuf,
    /// What the user has been asked, and has not answered. Nothing is saved until then.
    clash: Option<Clash>,
    /// The callout that asks it.
    asking: Option<u64>,
    /// What the window showed in the last run, until the file is read.
    resume: Option<View>,
    /// The next save makes the file again: it has gone, and the user wants it back.
    remake: bool,
    watcher: Option<FolderWatcher>,
}

/// Why a save waits to be asked about.
enum Clash {
    /// The file holds this now, and there is typing that is not saved.
    Changed(String),
    /// There was typing from before that could not be saved. The file holds this.
    Unsaved(String),
    /// The file has been moved or deleted.
    Gone,
}

impl Outside {
    /// The file.
    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    /// What the window is called.
    pub(super) fn name(&self) -> SharedString {
        file_name(&self.path).into()
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

impl Workspace {
    /// The workspace of a window with the file at `path` in it. `root` is the notes
    /// folder, which the file is not in.
    pub fn outside(
        root: PathBuf,
        path: PathBuf,
        resume: Option<View>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self::build(root, true, window, cx);
        this.scanned = true;
        this.outside = Some(Outside {
            base: outside::base(&path),
            path: path.clone(),
            clash: None,
            asking: None,
            resume,
            remake: false,
            watcher: None,
        });
        note_window::opened(&path, window.window_handle(), cx.weak_entity(), cx);
        this.load_file(window, cx);
        Self::keep_the_date(window, cx);
        this
    }

    /// What can be done in the window of a file, beyond editing it: answering about what
    /// to keep, copying it into the notes, and what the main window does for any window.
    pub(super) fn file_actions(
        &self,
        root: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let root = root
            .on_action(cx.listener(Self::keep_my_text))
            .on_action(cx.listener(Self::use_file_text))
            .on_action(cx.listener(Self::add_file_to_inbox));
        Self::finding_actions(root)
    }

    /// The folder that what is on the sheet is looked for from, and its path in it: a
    /// note's in the notes folder, a file's in its repository or its own folder.
    pub(super) fn place_on_show(&self) -> Option<(PathBuf, PathBuf)> {
        match &self.doc.as_ref()?.place {
            Place::Note(rel) => Some((self.root.clone(), rel.clone())),
            Place::File(path) => {
                let base = self.outside.as_ref()?.base.clone();
                let rel = path
                    .strip_prefix(&base)
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|_| PathBuf::from(file_name(path)));
                Some((base, rel))
            }
        }
    }

    // ----- Reading ---------------------------------------------------------------------

    fn load_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.outside.as_ref().map(|outside| outside.path.clone()) else {
            return;
        };
        self.watch_file(window, cx);
        let data_dir = Session::global(cx).data_dir.clone();
        let written = InFlight::settled(&path, cx);
        let extensions = (Session::global(cx).settings.editor_style() == EditorStyle::Inline)
            .then(|| std::sync::Arc::new(self.read_extensions.clone()));
        let embeds = self.embeds();
        let file = path.clone();
        let read = cx.background_spawn(async move {
            written.await;
            let contents = library::read_note(&file)?;
            let kept = outside::unsaved(&data_dir, &file);
            if kept.as_ref() == Some(&contents)
                && let Err(error) = outside::forget_unsaved(&data_dir, &file)
            {
                eprintln!("russmd: {error}");
            }
            let kept = kept.filter(|kept| *kept != contents);
            let writable = std::fs::File::options().write(true).open(&file).is_ok();
            let (text, format) = text::decode(&contents);
            let parsed = extensions
                .filter(|_| text.len() >= super::inline::LARGE_NOTE)
                .map(|ext| super::inline::Parsed::with(text.clone().into(), &ext, &embeds));
            Ok::<_, russmd_core::Error>((contents, text, format, parsed, kept, writable))
        });
        cx.spawn_in(window, async move |this, cx| {
            let read = read.await;
            let _ = this.update_in(cx, |this, window, cx| {
                match read {
                    Ok((contents, text, format, parsed, kept, writable)) => {
                        if let Some(parsed) = parsed {
                            this.inline.update(cx, |view, _| view.install(parsed));
                        }
                        let theirs = contents.clone();
                        this.doc = Some(Document::new(
                            Place::File(path.clone()),
                            contents,
                            format,
                            &text,
                        ));
                        Spelling::set_current(Some(&path), cx);
                        let body = passage::opening_caret(&text);
                        let mine = kept.as_deref().map(|kept| text::decode(kept).0);
                        this.editor.update(cx, |editor, cx| {
                            editor.set_value(mine.clone().unwrap_or(text), window, cx);
                            if body > 0 && editor.selected_range() == (0..0) {
                                editor.set_selected_range(body..body, cx);
                            }
                            editor.focus(window, cx);
                        });
                        this.sheet = SheetState::Note;
                        this.restyle(cx);
                        if !writable {
                            this.call_out(
                                Status::Info,
                                lang::opening::this_file_is_read_only(),
                                lang::opening::changes_made_here_cannot_be_saved(),
                                None,
                                cx,
                            );
                        }
                        if mine.is_some() {
                            if let Some(doc) = this.doc.as_mut() {
                                doc.dirty = true;
                                doc.revision += 1;
                            }
                            this.ask(Clash::Unsaved(theirs), cx);
                        }
                        if let Some(view) = this.outside.as_mut().and_then(|o| o.resume.take()) {
                            this.show_as_before(view, window, cx);
                        }
                    }
                    Err(error) => this.sheet = SheetState::Problem(sentence(&error)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    // ----- As it was ---------------------------------------------------------------------

    /// What the window shows, to be shown again at the next launch. `None` until the
    /// file is there to be looked at.
    pub fn file_view(&self, cx: &App) -> Option<View> {
        let outside = self.outside.as_ref()?;
        if self.doc.is_none() || outside.resume.is_some() {
            return None;
        }
        let reading = self.mode == Mode::Read;
        let top = if reading {
            self.read_top(cx)
        } else if Session::global(cx).settings.editor_style() == EditorStyle::Inline {
            self.inline.read(cx).top()
        } else {
            self.source_top(cx)
        };
        Some(View {
            reading,
            at: top.map_or(0, |top| top.at),
            within: top.map_or(0., |top| f32::from(top.within)),
        })
    }

    /// The place at the top of the source view: the row there, and how far into it the
    /// view starts.
    pub(super) fn source_top(&self, cx: &App) -> Option<Anchor> {
        let editor = self.editor.read(cx);
        let line = f64::from(f32::from(editor.line_height()?));
        let down = (-editor.scroll_y_f64()).max(0.);
        // A hair over, so that a row that starts exactly at the top is that row.
        let row = (down / line + 0.01).floor();
        Some(Anchor {
            at: editor
                .display_map()
                .display_row_column_to_offset(row as usize, 0),
            within: px((down - row * line).max(0.) as f32),
        })
    }

    /// Puts the view and the place back as `view` has them.
    fn show_as_before(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        // The file may have changed since, and the place be inside a character now.
        let text = self.editor.read(cx).value();
        let mut at = view.at.min(text.len());
        while !text.is_char_boundary(at) {
            at -= 1;
        }
        let anchor = Anchor {
            at,
            within: px(view.within),
        };
        if view.reading {
            self.set_mode(Mode::Read, window, cx);
            // Taken up once the read view has the text the place is in.
            self.mode_anchor = Some(anchor);
        } else if Session::global(cx).settings.editor_style() == EditorStyle::Inline {
            self.inline
                .update(cx, |inline, cx| inline.scroll_to(anchor, cx));
        } else {
            self.show_source_place(anchor, 0, window, cx);
        }
    }

    /// Scrolls the source view to `anchor` once it has been laid out, which it has to be
    /// before it can be scrolled.
    pub(super) fn show_source_place(
        &mut self,
        anchor: Anchor,
        frames: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let note = self.doc.as_ref().map(|doc| doc.place.key().to_owned());
        let selection = self.editor.read(cx).selected_range();
        let text = self.text.clone();
        cx.on_next_frame(window, move |this, window, cx| {
            if this.mode != Mode::Edit
                || this.doc.as_ref().map(|doc| doc.place.key().to_owned()) != note
                || this.text != text
                || this.editor.read(cx).selected_range() != selection
                || Session::global(cx).settings.editor_style() != EditorStyle::Source
            {
                return;
            }
            let Some(line) = this.editor.read(cx).line_height() else {
                if frames < 30 {
                    this.show_source_place(anchor, frames + 1, window, cx);
                }
                return;
            };
            this.editor.update(cx, |editor, cx| {
                let line = f64::from(f32::from(line));
                let row = editor.display_map().offset_to_display_row(anchor.at, false);
                let height = f64::from(f32::from(editor.input_bounds().size.height));
                let lowest = (editor.content_height_f64() - height).max(0.);
                let down = row as f64 * line + f64::from(f32::from(anchor.within));
                editor.set_scroll_y_f64(-down.min(lowest), cx);
            });
        });
        cx.notify();
    }

    /// Looks at the file again whenever something happens to it.
    fn watch_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.outside.as_ref().map(|outside| outside.path.clone()) else {
            return;
        };
        let (changed, changes) = async_channel::unbounded::<()>();
        cx.spawn_in(window, async move |this, cx| {
            let watcher = cx
                .background_spawn(async move {
                    watch::watch_file(&path, move || {
                        let _ = changed.try_send(());
                    })
                })
                .await;
            let watcher = match watcher {
                Ok(watcher) => Some(watcher),
                Err(error) => {
                    // The file is still looked at when the window comes to the front,
                    // and before every save.
                    eprintln!("russmd: {error}");
                    None
                }
            };
            let kept = this.update(cx, |this, _| {
                if let Some(outside) = this.outside.as_mut() {
                    outside.watcher = watcher;
                }
            });
            if kept.is_err() {
                return;
            }
            while changes.recv().await.is_ok() {
                cx.background_executor().timer(SETTLE).await;
                while changes.try_recv().is_ok() {}
                if this
                    .update_in(cx, |this, window, cx| this.check_file(window, cx))
                    .is_err()
                {
                    return;
                }
            }
        })
        .detach();
    }

    /// The file may have changed, or gone. Reads it and decides.
    pub(super) fn check_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.doc.as_mut() else {
            return;
        };
        if doc.busy {
            doc.check_disk = true;
            return;
        }
        let path = doc.place.key().to_path_buf();
        let read = cx.background_spawn(async move { library::read_note(&path) });
        cx.spawn_in(window, async move |this, cx| {
            let contents = read.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let Some(doc) = this.doc.as_mut() else {
                    return;
                };
                if doc.busy {
                    doc.check_disk = true;
                    return;
                }
                match contents {
                    Ok(contents) => this.file_holds(contents, window, cx),
                    Err(russmd_core::Error::Io { source, .. })
                        if source.kind() == std::io::ErrorKind::NotFound =>
                    {
                        this.ask(Clash::Gone, cx);
                    }
                    Err(error) => this.report(&error, cx),
                }
            });
        })
        .detach();
    }

    /// The file holds `contents`, and no job for it is running.
    fn file_holds(&mut self, contents: String, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(doc), Some(outside)) = (self.doc.as_ref(), self.outside.as_ref()) else {
            return;
        };
        let known = contents == doc.on_disk;
        match &outside.clash {
            // It is back, or it is as it was before whatever changed it.
            Some(Clash::Gone) => self.stop_asking(cx),
            Some(Clash::Changed(_)) if known => self.stop_asking(cx),
            Some(Clash::Unsaved(theirs)) if *theirs == contents => return,
            _ => {}
        }
        let Some(doc) = self.doc.as_mut() else {
            return;
        };
        if known {
            // The app's own save, seen by the watcher, or nothing to do but carry on.
            if doc.dirty {
                self.save_file(window, cx);
            }
            return;
        }
        let asking = self.outside.as_ref().is_some_and(|o| o.clash.is_some());
        if !doc.dirty && !asking {
            // Unchanged here: take the new version in place.
            let (text, format) = text::decode(&contents);
            doc.disk.read_again(contents.clone());
            doc.on_disk = contents;
            doc.format = format;
            self.replace_text(text, window, cx);
            return;
        }
        if contents == text::encode(&self.text, doc.format) {
            // Changed to exactly what is in the editor.
            doc.disk.read_again(contents.clone());
            doc.on_disk = contents;
            doc.dirty = false;
            self.stop_asking(cx);
            return;
        }
        self.ask(Clash::Changed(contents), cx);
    }

    // ----- Saving ----------------------------------------------------------------------

    /// Saves what has been typed, off the main thread, unless the user has a question
    /// to answer first.
    pub(super) fn save_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.editor.read(cx).value();
        let (Some(doc), Some(outside)) = (self.doc.as_mut(), self.outside.as_mut()) else {
            return;
        };
        if doc.busy || !doc.dirty {
            return;
        }
        if outside.clash.is_some() {
            // The callout may have been put away since it was asked.
            self.say_clash(cx);
            return;
        }
        doc.busy = true;
        let revision = doc.revision;
        let contents = text::encode(&text, doc.format);
        let disk = doc.disk.clone();
        let remake = std::mem::take(&mut outside.remake);
        let path = outside.path.clone();
        let data_dir = Session::global(cx).data_dir.clone();
        let written = contents.clone();
        let write = InFlight::begin(path.clone(), cx);
        let job = cx.background_spawn(async move {
            let _write = write;
            let saved = document::save_outside(&disk, &written, remake);
            if matches!(saved, Ok(outside::Saved::Written))
                && let Err(error) = outside::forget_unsaved(&data_dir, &path)
            {
                eprintln!("russmd: {error}");
            }
            saved
        });
        cx.spawn_in(window, async move |this, cx| {
            let saved = job.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let Some(doc) = this.doc.as_mut() else {
                    return;
                };
                doc.busy = false;
                match saved {
                    Ok(outside::Saved::Written) => {
                        doc.on_disk = contents;
                        if doc.revision == revision {
                            doc.dirty = false;
                        }
                        let before = this.callouts.len();
                        this.callouts.retain(|callout| !callout.until_saved);
                        if this.callouts.len() != before {
                            cx.notify();
                        }
                        this.after_job(window, cx);
                    }
                    Ok(outside::Saved::Changed { on_disk }) => {
                        this.ask(Clash::Changed(on_disk), cx);
                    }
                    Ok(outside::Saved::Gone) => this.ask(Clash::Gone, cx),
                    Err(error) => {
                        if let Some(outside) = this.outside.as_mut() {
                            outside.remake = remake;
                        }
                        this.report(&error, cx);
                        if let Some(callout) = this.callouts.last_mut() {
                            callout.until_saved = true;
                        }
                    }
                }
            });
        })
        .detach();
    }

    /// The window is closing or the app is quitting. Saves what has been typed; if it
    /// cannot be, or the user has not said what to keep, it is kept in the app's folder.
    /// The job says where, if it was.
    pub(super) fn put_away_file(&mut self, cx: &mut App) -> Option<Task<Option<PathBuf>>> {
        let doc = self.doc.take()?;
        Spelling::set_current(None, cx);
        if !doc.dirty {
            return None;
        }
        let outside = self.outside.as_ref()?;
        let asking = outside.clash.is_some();
        let remake = outside.remake;
        let path = outside.path.clone();
        let data_dir = Session::global(cx).data_dir.clone();
        let contents = text::encode(&self.editor.read(cx).value(), doc.format);
        let write = InFlight::begin(path.clone(), cx);
        Some(cx.background_spawn(async move {
            let _write = write;
            let saved = !asking
                && match document::save_outside(&doc.disk, &contents, remake) {
                    Ok(saved) => saved == outside::Saved::Written,
                    Err(error) => {
                        eprintln!("russmd: {error}");
                        false
                    }
                };
            let done = if saved {
                outside::forget_unsaved(&data_dir, &path).map(|()| None)
            } else {
                outside::keep_unsaved(&data_dir, &path, &contents).map(Some)
            };
            done.unwrap_or_else(|error| {
                eprintln!("russmd: {error}");
                None
            })
        }))
    }

    /// The window has closed.
    pub(super) fn let_file_go(&mut self, cx: &mut App) {
        let Some(path) = self.outside.as_ref().map(|outside| outside.path.clone()) else {
            return;
        };
        let job = self.put_away_file(cx);
        note_window::forget(&path, cx);
        recent::window_closed(&path, cx);
        let Some(job) = job else {
            return;
        };
        cx.spawn(async move |cx| {
            let Some(kept) = job.await else {
                return;
            };
            let name = file_name(&path);
            cx.update(|cx| {
                notices::alert(
                    Level::Warning,
                    lang::opening::your_changes_to_were_not_saved(&name),
                    lang::opening::russ_md_has_kept_them_and(),
                    &[
                        Answer::Default(lang::common::ok()),
                        Answer::Other(lang::opening::show_them_in_finder()),
                    ],
                    cx,
                    move |answer, cx| {
                        if answer == 1 {
                            cx.reveal_path(&kept);
                        }
                    },
                );
            });
        })
        .detach();
    }

    // ----- Asking what to keep ---------------------------------------------------------

    fn ask(&mut self, clash: Clash, cx: &mut Context<Self>) {
        let Some(outside) = self.outside.as_mut() else {
            return;
        };
        // Said already, and still so: the callout is not made again.
        let same = matches!(
            (&outside.clash, &clash),
            (Some(Clash::Gone), Clash::Gone) | (Some(Clash::Changed(_)), Clash::Changed(_))
        );
        outside.clash = Some(clash);
        if !same {
            self.forget_callout(cx);
        }
        self.say_clash(cx);
    }

    /// Puts the question above the file, unless it is there.
    fn say_clash(&mut self, cx: &mut Context<Self>) {
        let Some(outside) = self.outside.as_ref() else {
            return;
        };
        if let Some(asking) = outside.asking
            && self.callouts.iter().any(|callout| callout.id == asking)
        {
            return;
        }
        let keep = || Offer::act(lang::opening::keep_mine(), KeepMyText);
        let theirs = || Offer::act(lang::opening::use_the_files(), UseFileText);
        let (title, words, offers) = match &outside.clash {
            Some(Clash::Changed(_)) => (
                lang::opening::this_file_was_changed_by_something(),
                lang::opening::you_have_changes_that_are_not(),
                [keep(), theirs()],
            ),
            Some(Clash::Unsaved(_)) => (
                lang::opening::your_last_changes_to_this_file(),
                lang::opening::they_are_shown_here_keep_them(),
                [keep(), theirs()],
            ),
            Some(Clash::Gone) => (
                lang::opening::this_file_has_been_moved_or(),
                lang::opening::save_it_again_where_it_was(),
                [
                    Offer::act(lang::opening::save_it_again(), KeepMyText),
                    Offer::act(lang::common::close_window(), CloseWindow),
                ],
            ),
            None => return,
        };
        self.call_out(Status::Warning, title, words, offers, cx);
        let id = self.callouts.last().map(|callout| callout.id);
        if let Some(outside) = self.outside.as_mut() {
            outside.asking = id;
        }
    }

    fn forget_callout(&mut self, cx: &mut Context<Self>) {
        if let Some(asking) = self.outside.as_mut().and_then(|o| o.asking.take()) {
            self.callouts.retain(|callout| callout.id != asking);
            cx.notify();
        }
    }

    fn stop_asking(&mut self, cx: &mut Context<Self>) {
        if let Some(outside) = self.outside.as_mut() {
            outside.clash = None;
        }
        self.forget_callout(cx);
    }

    /// Keep Mine, and Save It Again: what is in the editor goes into the file.
    pub(super) fn keep_my_text(
        &mut self,
        _: &KeepMyText,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(doc), Some(outside)) = (self.doc.as_mut(), self.outside.as_mut()) else {
            return;
        };
        match outside.clash.take() {
            // What it holds now is what the save expects to replace.
            Some(Clash::Changed(theirs) | Clash::Unsaved(theirs)) => {
                doc.disk.read_again(theirs.clone());
                doc.on_disk = theirs;
            }
            Some(Clash::Gone) => outside.remake = true,
            None => return,
        }
        doc.dirty = true;
        self.forget_callout(cx);
        self.save_file(window, cx);
        self.hand_back_the_keyboard(window, cx);
    }

    /// Pressing a button in a notice takes the keyboard. Typing must go on in the editor.
    fn hand_back_the_keyboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.mode == Mode::Edit {
            self.editor
                .update(cx, |editor, cx| editor.focus(window, cx));
        }
    }

    /// Use the File’s: the editor takes what the file holds, as an edit that `⌘Z` takes
    /// back.
    pub(super) fn use_file_text(
        &mut self,
        _: &UseFileText,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(outside) = self.outside.as_ref() else {
            return;
        };
        let Some(Clash::Changed(theirs) | Clash::Unsaved(theirs)) = &outside.clash else {
            return;
        };
        let theirs = theirs.clone();
        let path = outside.path.clone();
        let (text, format) = text::decode(&theirs);
        self.editor.update(cx, |editor, cx| {
            let caret = editor.cursor();
            editor.set_selected_range(0..editor.value().len(), cx);
            editor.replace(text.as_str(), window, cx);
            let mut caret = caret.min(text.len());
            while !text.is_char_boundary(caret) {
                caret -= 1;
            }
            editor.set_selected_range(caret..caret, cx);
        });
        // Before the editor says it has changed, so that this is not taken for typing.
        self.restyle(cx);
        self.underline(window, cx);
        if let Some(doc) = self.doc.as_mut() {
            doc.disk.read_again(theirs.clone());
            doc.on_disk = theirs;
            doc.format = format;
            doc.dirty = false;
            doc.revision += 1;
        }
        self.stop_asking(cx);
        self.hand_back_the_keyboard(window, cx);
        let data_dir = Session::global(cx).data_dir.clone();
        cx.background_spawn(async move {
            if let Err(error) = outside::forget_unsaved(&data_dir, &path) {
                eprintln!("russmd: {error}");
            }
        })
        .detach();
    }

    // ----- What can be done with it ----------------------------------------------------

    /// Copies the file into the Inbox, and shows the copy in the main window.
    pub(super) fn add_file_to_inbox(
        &mut self,
        _: &AddFileToInbox,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(outside) = self.outside.as_ref() else {
            return;
        };
        // The copy is of the file, which is not what is on the sheet until the question
        // is answered.
        if outside.clash.is_some() {
            self.say_clash(cx);
            return;
        }
        let path = outside.path.clone();
        let saving = self.saved_now(window, cx);
        cx.spawn(async move |_, cx| {
            saving.await;
            cx.update(|cx| {
                note_window::in_main(true, cx, move |main, window, cx| {
                    main.bring_in(vec![path], window, cx);
                });
            });
        })
        .detach();
    }

    // ----- Links -----------------------------------------------------------------------

    /// Follows a link in the file. A relative one is looked for from the file's folder.
    pub(super) fn open_file_link(
        &mut self,
        action: &OpenLink,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((base, rel)) = self.place_on_show() else {
            return;
        };
        let target = reading::link_target(&rel, &action.address);
        match target {
            LinkTarget::Web(address) => cx.open_url(&address),
            LinkTarget::App(address) => crate::opening::answer(vec![address], cx),
            LinkTarget::Tag(tag) => {
                window.dispatch_action(Box::new(ShowTag { tag: tag.into() }), cx);
            }
            // A heading in this file.
            LinkTarget::Anchor => {
                let heading = action
                    .address
                    .trim()
                    .trim_start_matches('#')
                    .replace('-', " ");
                if let Some(path) = self.outside.as_ref().map(|o| o.path.clone()) {
                    self.jump = Some((path, Jump::Heading(heading)));
                    self.take_jump(window, cx);
                }
            }
            LinkTarget::Note(path) if base.join(&path).is_file() => {
                crate::opening::files(vec![base.join(path)], cx);
            }
            LinkTarget::File(path) if base.join(&path).is_file() => {
                let file = OpenFile {
                    path: base.join(path),
                    whole_card: false,
                };
                window.dispatch_action(Box::new(file), cx);
            }
            LinkTarget::Note(path) | LinkTarget::File(path) => self.call_out(
                Status::Info,
                lang::opening::there_is_nothing_at_that_link(),
                lang::opening::could_not_be_found(path.display()),
                None,
                cx,
            ),
            LinkTarget::Wiki { target, heading } => {
                window.dispatch_action(Box::new(OpenWikiLink { target, heading }), cx);
            }
            LinkTarget::Other => self.call_out(
                Status::Info,
                lang::opening::this_link_cannot_be_followed(),
                lang::opening::is_not_a_web_address_or(&action.address),
                None,
                cx,
            ),
        }
    }

    // ----- The strip above it ----------------------------------------------------------

    /// The folder and name of the file, and the button that copies it into the notes.
    pub(super) fn render_file_crumbs(
        &self,
        outside: &Outside,
        compact: bool,
        palette: &Palette,
        cx: &App,
    ) -> AnyElement {
        let folder = folder_shown(&outside.path, &Session::global(cx).home);
        let path = outside.path.clone();
        let hover = palette.hover;
        div()
            .flex()
            .items_center()
            .gap(px(5.))
            .child(
                div()
                    .id("outside-path")
                    .role(Role::Button)
                    .aria_label(lang::opening::show_the_file_in_finder())
                    .flex()
                    .min_w_0()
                    .px(px(5.))
                    .py(px(2.))
                    .rounded(px(5.))
                    .hover(move |style| style.bg(hover))
                    .child(div().min_w_0().truncate().child(format!("{folder}/")))
                    .child(
                        div()
                            .flex_none()
                            .text_color(palette.fg)
                            .font_weight(FontWeight::MEDIUM)
                            .child(outside.name()),
                    )
                    .tooltip(crate::tip::plain(lang::common::show_in_finder()))
                    .on_click(move |_, window, cx| {
                        window.dispatch_action(Box::new(RevealInFinder { path: path.clone() }), cx);
                    }),
            )
            .child(
                div()
                    .id("add-file-to-inbox")
                    .role(Role::Button)
                    .aria_label(lang::opening::add_a_copy_to_the_inbox())
                    .flex_none()
                    .px(px(8.))
                    .py(px(2.))
                    .rounded(px(6.))
                    .bg(palette.field)
                    .text_color(palette.fg)
                    .hover(move |style| style.bg(hover))
                    .child(if compact {
                        lang::opening::to_inbox()
                    } else {
                        lang::opening::add_to_inbox()
                    })
                    .tooltip(crate::tip::plain(lang::opening::add_a_copy_to_the_inbox()))
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(AddFileToInbox), cx);
                    }),
            )
            .into_any_element()
    }

    /// Says that an image or a file was not put into a file from elsewhere.
    pub(super) fn say_no_images_here(&mut self, cx: &mut Context<Self>) {
        self.call_out(
            Status::Info,
            lang::opening::images_and_files_are_not_added(),
            lang::opening::this_file_is_outside_your_notes(),
            None,
            cx,
        );
    }
}

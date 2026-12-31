//! Images and files in a note (the plan, sections 3.7 and 3.21, and decision 26).
//!
//! An image reaches a note in three ways: pasted, dropped on the note, or fetched once
//! from an address the user gives. Each ends the same way: the image is a file in
//! `assets/` at the top of the notes folder, and an ordinary markdown link to that file
//! is written into the note where the caret is. `core::images` and `core::fetch` do the
//! saving and the fetching, off the main thread; this file is what the window does
//! around them.
//!
//! The read view never fetches anything (decision 26). The app goes to the network for a
//! note from three places: the address bar and a pasted link, which becomes a card
//! (decisions 50 and 51), both here; and a link pasted into a capture, which becomes a
//! card once the capture is saved (decision 54, `crate::capture`).

use std::path::{Path, PathBuf};

use gpui_kit::{
    App, AppContext, ClipboardEntry, ClipboardItem, Context, DragMoveEvent, Entity,
    EntityInputHandler, ExternalPaths, Focusable, InteractiveElement, IntoElement, ParentElement,
    PathPromptOptions, PlatformInput, Role, StatefulInteractiveElement, Styled, Subscription,
    Window,
    component::input::{Escape, Input, InputEvent, InputState},
    div, px,
};
use russmd_core::dates::Date;
use russmd_core::settings::EditorStyle;
use russmd_core::theme::Status;
use russmd_core::{attachment, clip, fetch, images, inline, lang, markdown};

use super::{Mode, SheetState, Workspace, icon};
use crate::actions::{AddImageFromUrl, AddImageOrFile, CloseImageBar};
use crate::assets::Icon;
use crate::session::Session;
use crate::theme::Palette;
use crate::tip;

/// The key context of the bar that asks for an image's address.
const IMAGE_BAR_CONTEXT: &str = "ImageBar";

/// The bar that asks for an image's address, while it is on the sheet.
pub(super) struct ImageBar {
    input: Entity<InputState>,
    /// The image is being fetched; `↩` does nothing until it has arrived or failed.
    fetching: bool,
    _subscription: Subscription,
}

/// An image on its way into `assets/`.
pub(crate) enum Source {
    /// Bytes from the clipboard, and the name they are to have.
    Pasted { name: String, bytes: Vec<u8> },
    /// A file dropped on the note, or copied in Finder and pasted.
    File(PathBuf),
}

impl Source {
    /// Saves the image into its month's folder in `assets/`, or finds it where it is if
    /// it is in the notes folder already. Reads and writes the disk: call it off the
    /// main thread.
    pub(crate) fn save(self, root: &Path, today: Date) -> russmd_core::Result<Linked> {
        match self {
            Source::Pasted { name, bytes } => {
                images::save(root, today, &name, &bytes).map(|added| Linked {
                    rel: added.rel,
                    alt: String::new(),
                })
            }
            Source::File(path) => images::add_file(root, today, &path).map(|added| Linked {
                alt: images::alt_for(&added.rel),
                rel: added.rel,
            }),
        }
    }
}

/// An image that is in the notes folder, and the words shown where it cannot be seen.
pub(crate) struct Linked {
    pub(crate) rel: PathBuf,
    pub(crate) alt: String,
}

/// The images on the clipboard, and the files copied in Finder. An image's bytes are named for the moment of pasting; the kind is read from
/// the bytes again when they are saved, and decides the extension. Text on the clipboard
/// is not looked at: it is the field's to paste.
pub(crate) fn from_clipboard(item: &ClipboardItem, cx: &App) -> Vec<Source> {
    let mut sources = Vec::new();
    for entry in item.entries() {
        match entry {
            ClipboardEntry::Image(image) => {
                let kind = images::Kind::sniff(&image.bytes).unwrap_or(images::Kind::Png);
                let stamp = Session::global(cx).clock.stamp();
                sources.push(Source::Pasted {
                    name: images::pasted_name(&stamp, kind),
                    bytes: image.bytes.clone(),
                });
            }
            ClipboardEntry::ExternalPaths(paths) => {
                sources.extend(paths.paths().iter().cloned().map(Source::File));
            }
            ClipboardEntry::String(_) => {}
        }
    }
    sources
}

#[cfg(feature = "driver")]
use gpui::FileDropEvent;

impl Workspace {
    /// Whether an image can be put into what is on the sheet: a note, in the edit view.
    fn takes_images(&self) -> bool {
        self.doc
            .as_ref()
            .is_some_and(|doc| doc.place.note().is_some())
            && self.mode == Mode::Edit
            && matches!(self.sheet, SheetState::Note)
    }

    /// Says why an image was not added, when the note is being read and not edited.
    fn say_images_need_the_edit_view(&mut self, cx: &mut Context<Self>) {
        if self.outside.is_some() {
            self.say_no_images_here(cx);
        } else if self.doc.is_some() && matches!(self.sheet, SheetState::Note) {
            self.call_out(
                Status::Info,
                lang::editing::images_and_files_are_added_in(),
                lang::editing::press_e_to_edit_the_note(),
                None,
                cx,
            );
        }
    }

    // ----- Pasting ---------------------------------------------------------------------

    /// Something was pasted into the note. Takes it if it is an image, or files, or cells from a spreadsheet, and says whether it
    /// did; anything else is the editor's to paste as text.
    ///
    /// macOS gives the app text before an image when the clipboard holds both, so text
    /// copied from a page that also offers a picture of itself is still pasted as text.
    pub(super) fn pasted(
        &mut self,
        item: &ClipboardItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        // A spreadsheet's cells come as text, often with a picture of them as well;
        // the text is the one wanted.
        if self.pasted_table(item, window, cx) {
            return true;
        }
        if !self.takes_images() {
            // Text is pasted as in a note. An image would be lost, so it is said.
            if self.outside.is_some() && !from_clipboard(item, cx).is_empty() {
                self.say_no_images_here(cx);
                return true;
            }
            return false;
        }
        let sources = from_clipboard(item, cx);
        if sources.is_empty() {
            return self.pasted_clip(item, window, cx);
        }
        self.add_images(sources, None, window, cx);
        true
    }

    /// The address of a video or of any other web page, pasted on a line of its own, becomes
    /// a card for it (decisions 50 and 51). The address is in the note at once, and the card takes
    /// its place when the site has answered, as a change of its own to undo. If the site
    /// does not answer, or the address has gone by then, the note is left as it is and
    /// nothing is said: the address is what was pasted.
    fn pasted_clip(
        &mut self,
        item: &ClipboardItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(link) = item.text().and_then(|text| clip::pasted(&text)) else {
            return false;
        };
        let Some(note) = self
            .doc
            .as_ref()
            .and_then(|doc| doc.place.note().map(Path::to_path_buf))
        else {
            return false;
        };
        let (text, selection) = {
            let editor = self.editor.read(cx);
            (editor.value(), editor.selected_range())
        };
        let literal = markdown::scan(&text).literal_lines();
        if !clip::has_own_line(&text, &selection, &literal) {
            return false;
        }
        self.editor.update(cx, |editor, cx| {
            editor.replace(link.address.as_str(), window, cx);
        });
        self.text_changed(window, cx);
        let wanted = link.clone();
        let job = cx.background_spawn(async move { clip::fetch(&wanted) });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(found) = job.await else {
                return;
            };
            let _ = this.update_in(cx, |this, window, cx| {
                this.clip_found(note, link, selection.start, found, window, cx);
            });
        })
        .detach();
        true
    }

    /// Whether `note` is on its way to the sheet, and is in the editor in a moment.
    pub(crate) fn is_reading(&self, note: &Path) -> bool {
        self.doc.is_none()
            && self.open.as_deref() == Some(note)
            && matches!(self.sheet, SheetState::Loading | SheetState::Fetching)
    }

    /// The card for an address that was captured into `note`, if that is the note open
    /// here: it takes the address's place in the editor, as the card for a pasted one does.
    /// Gives the card back if the note is not open, or its window has not yet read the
    /// capture, which is written to the file when the note is in a window of its own.
    pub(crate) fn captured_clip(
        &mut self,
        note: &Path,
        link: &clip::Link,
        found: clip::Clip,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<clip::Clip> {
        if !self.doc.as_ref().is_some_and(|doc| doc.place.key() == note) {
            return Some(found);
        }
        // The latest entry is at the end of a daily note.
        let near = self.editor.read(cx).value().len();
        if self.place_for_clip(note, link, near, "", cx).is_none() {
            return Some(found);
        }
        self.clip_found(note.to_owned(), link.clone(), near, found, window, cx);
        None
    }

    /// A site has answered about the address of `link` in `note`: saves the picture and
    /// puts the card where the address is, nearest to `near`.
    fn clip_found(
        &mut self,
        note: PathBuf,
        link: clip::Link,
        near: usize,
        found: clip::Clip,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The picture is not saved for a card that has no place to go.
        if self.place_for_clip(&note, &link, near, "", cx).is_none() {
            return;
        }
        let root = self.root.clone();
        let today = Session::global(cx).clock.today();
        self.run(
            window,
            cx,
            false,
            move || found.save(&root, today).map(|added| (found, added)),
            move |this, (found, added), window, cx| {
                let picture = added.as_ref().map(|added| added.rel.as_path());
                let card = found.markdown(&link, &note, picture);
                this.put_clip(&note, &link, near, &card, window, cx);
            },
        );
    }

    /// The change that puts `card` where the address of `link` was pasted into `note`, if
    /// the note is still being edited and the address is still there.
    fn place_for_clip(
        &self,
        note: &Path,
        link: &clip::Link,
        near: usize,
        card: &str,
        cx: &App,
    ) -> Option<(std::ops::Range<usize>, String)> {
        let open = matches!(self.sheet, SheetState::Note)
            && self.doc.as_ref().is_some_and(|doc| doc.place.key() == note);
        open.then(|| clip::put(&self.editor.read(cx).value(), &link.address, near, card))
            .flatten()
    }

    fn put_clip(
        &mut self,
        note: &Path,
        link: &clip::Link,
        near: usize,
        card: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((line, with)) = self.place_for_clip(note, link, near, card, cx) else {
            return;
        };
        // The caret after the address is after the card.
        let card_end = line.start + with.trim_end().len();
        let moved = |offset: usize| {
            if offset > line.end {
                offset - line.end + line.start + with.len()
            } else if offset > line.start {
                card_end
            } else {
                offset
            }
        };
        self.change_apart(line.clone(), &with, moved, window, cx);
    }

    /// Puts `with` in place of `range` of the note, as a step of its own for undo, while the
    /// user may be writing somewhere else in it. Whatever is selected by now stays selected:
    /// `moved` says where a place in the note is afterwards.
    pub(super) fn change_apart(
        &mut self,
        range: std::ops::Range<usize>,
        with: &str,
        moved: impl Fn(usize) -> usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.inline.update(cx, |inline, _| inline.settle());
        self.editor.update(cx, |editor, cx| {
            let (selection, reversed) = (editor.selected_range(), editor.is_selection_reversed());
            // The text is not selected first, or undoing this would leave it selected, for
            // the next letter typed to take its place.
            let text = editor.value();
            let units = inline::to_utf16(&text, range.start)..inline::to_utf16(&text, range.end);
            editor.replace_text_in_range(Some(units), with, window, cx);
            let selection = moved(selection.start)..moved(selection.end);
            editor.set_selected_range_with_direction(selection, reversed, cx);
        });
        self.text_changed(window, cx);
    }

    // ----- Dropping --------------------------------------------------------------------

    /// Files are being dragged over the window. GPUI takes nothing to be under the
    /// pointer after a key press until the mouse has moved, and does not count a drag from
    /// Finder as the mouse moving, so files dragged in after typing would land nowhere.
    /// This tells it that the mouse has moved.
    pub(super) fn dragged_over(
        event: &DragMoveEvent<ExternalPaths>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if !window.last_input_was_keyboard() {
            return;
        }
        let moved = event.event.clone();
        window.defer(cx, move |window, cx| {
            window.dispatch_event(PlatformInput::MouseMove(moved), cx);
        });
    }

    /// Files were dropped on the note.
    pub(super) fn dropped(
        &mut self,
        paths: &ExternalPaths,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.dropped_paths(paths.paths(), window, cx);
    }

    fn dropped_paths(&mut self, paths: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        // Notes are opened, or offered a place in the notes folder, whatever is on show.
        let (notes, paths): (Vec<PathBuf>, Vec<PathBuf>) =
            paths.iter().cloned().partition(|path| {
                path.extension()
                    .and_then(|extension| extension.to_str())
                    .is_some_and(russmd_core::reading::is_markdown)
            });
        crate::opening::files(notes, cx);
        if paths.is_empty() {
            return;
        }
        if !self.takes_images() {
            self.say_images_need_the_edit_view(cx);
            return;
        }
        // Each goes under the line it was dropped on, as a block of its own.
        let position = window.mouse_position();
        let inline = Session::global(cx).settings.editor_style() == EditorStyle::Inline;
        let under = if inline {
            self.inline.read(cx).offset_at(position)
        } else {
            Some(self.editor.read(cx).index_for_mouse_position(position).0)
        };
        let under = under.unwrap_or_else(|| self.editor.read(cx).cursor());
        let sources = paths.into_iter().map(Source::File).collect();
        self.add_images(sources, Some(under), window, cx);
    }

    // ----- Saving and linking ----------------------------------------------------------

    /// Saves each image into `assets/`, off the main thread, and then writes its link
    /// into the note. A paste replaces what is selected, as any paste does. A drop goes
    /// under the line at `dropped`, a place in the note.
    fn add_images(
        &mut self,
        sources: Vec<Source>,
        dropped: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.doc.as_ref() else {
            return;
        };
        let Some(note) = doc.place.note().map(Path::to_path_buf) else {
            return;
        };
        let root = self.root.clone();
        // The caret keeps the place while the files are copied, and moves with the text.
        if let Some(dropped) = dropped {
            self.editor.update(cx, |editor, cx| {
                editor.set_selected_range(dropped..dropped, cx);
            });
        }
        // Images are filed by the month they were added in.
        let today = Session::global(cx).clock.today();
        self.run(
            window,
            cx,
            false,
            move || {
                Ok(sources
                    .into_iter()
                    .map(|source| source.save(&root, today))
                    .collect::<Vec<_>>())
            },
            move |this, made, window, cx| {
                let mut linked = Vec::new();
                for one in made {
                    match one {
                        Ok(one) => linked.push(one),
                        Err(error) => this.report(&error, cx),
                    }
                }
                this.link_images(&note, &linked, dropped.is_some(), window, cx);
            },
        );
    }

    /// Writes the links to images that are now in the notes folder into `note`, at the
    /// caret. If another note is on the sheet by now, the images stay where they were
    /// saved and the user is told where that is.
    fn link_images(
        &mut self,
        note: &Path,
        linked: &[Linked],
        dropped: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if linked.is_empty() {
            return;
        }
        let still_open = matches!(self.sheet, SheetState::Note)
            && self.doc.as_ref().is_some_and(|doc| doc.place.key() == note);
        if !still_open {
            let places = linked
                .iter()
                .map(|one| one.rel.display().to_string())
                .collect::<Vec<_>>()
                .join(", ");
            self.call_out(
                Status::Info,
                lang::editing::the_file_was_saved_but_not(),
                lang::editing::the_note_it_was_for_is(&places),
                None,
                cx,
            );
            return;
        }
        let text = linked
            .iter()
            .map(|one| images::markdown(note, &one.rel, &one.alt))
            .collect::<Vec<_>>()
            .join("\n\n");
        self.inline.update(cx, |inline, _| inline.settle());
        self.editor.update(cx, |editor, cx| {
            if dropped {
                let whole = editor.value();
                let (at, before, after) =
                    attachment::drop_place(&whole, editor.selected_range().end);
                editor.set_selected_range(at..at, cx);
                editor.replace(format!("{before}{text}{after}").as_str(), window, cx);
            } else {
                editor.replace(text.as_str(), window, cx);
            }
        });
        self.text_changed(window, cx);
    }

    // ----- By the system's panel, and by address ------------------------------------------------------------------

    /// Asks which images or other files to add, with the system's panel, and puts them where
    /// the caret is, as a paste would.
    pub(super) fn add_image_or_file(
        &mut self,
        _: &AddImageOrFile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.takes_images() {
            self.say_images_need_the_edit_view(cx);
            return;
        }
        // A driver run cannot answer the system's panel, and names the file instead.
        #[cfg(feature = "driver")]
        if let Some(path) = std::env::var_os("RUSSMD_DRIVER_OPEN") {
            self.add_images(vec![Source::File(path.into())], None, window, cx);
            return;
        }
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(lang::common::add().into()),
        });
        let note = self.doc.as_ref().map(|doc| doc.place.clone());
        cx.spawn_in(window, async move |this, cx| {
            // Cancelled, or the panel could not be shown.
            let Ok(Ok(Some(paths))) = chosen.await else {
                return;
            };
            let _ = this.update_in(cx, |this, window, cx| {
                // The note may have been left while the panel was up.
                if this.takes_images() && this.doc.as_ref().map(|doc| doc.place.clone()) == note {
                    let sources = paths.into_iter().map(Source::File).collect();
                    this.add_images(sources, None, window, cx);
                }
            });
        })
        .detach();
    }

    /// Opens the bar that asks for an image's address, or goes back to it.
    pub(super) fn add_image_from_url(
        &mut self,
        _: &AddImageFromUrl,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.takes_images() {
            self.say_images_need_the_edit_view(cx);
            return;
        }
        if let Some(bar) = &self.image_bar {
            bar.input.update(cx, |input, cx| {
                input.select_all(window, cx);
                input.focus(window, cx);
            });
            return;
        }
        // The two bars have the same place on the sheet.
        self.put_away_find(false, window, cx);
        let input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(lang::editing::address_of_an_image())
        });
        input.update(cx, |input, cx| input.focus(window, cx));
        let subscription =
            cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.fetch_image(window, cx);
                }
            });
        self.image_bar = Some(ImageBar {
            input,
            fetching: false,
            _subscription: subscription,
        });
        cx.notify();
    }

    pub(super) fn close_image_bar(
        &mut self,
        _: &CloseImageBar,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.put_away_image_bar(window, cx);
    }

    /// Takes the bar off the sheet. The keyboard goes back to the note if the bar had it.
    pub(super) fn put_away_image_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bar) = self.image_bar.take() else {
            return;
        };
        if bar.input.focus_handle(cx).is_focused(window) {
            if self.takes_images() {
                self.editor
                    .update(cx, |editor, cx| editor.focus(window, cx));
            } else {
                self.focus.focus(window, cx);
            }
        }
        cx.notify();
    }

    /// Fetches the image at the address in the bar, once, into its month's folder in
    /// `assets/`, and links to
    /// it from the note. A fetch that fails leaves the note as it was and says why; the
    /// bar stays, with the address in it to be put right.
    fn fetch_image(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bar) = self.image_bar.as_ref() else {
            return;
        };
        if bar.fetching {
            return;
        }
        let typed = bar.input.read(cx).value();
        if typed.trim().is_empty() {
            return;
        }
        let address = match fetch::address(&typed) {
            Ok(address) => address,
            Err(error) => {
                self.report(&error, cx);
                return;
            }
        };
        let Some(doc) = self.doc.as_ref() else {
            return;
        };
        let Some(note) = doc.place.note().map(Path::to_path_buf) else {
            return;
        };
        let root = self.root.clone();
        if let Some(bar) = self.image_bar.as_mut() {
            bar.fetching = true;
        }
        cx.notify();
        let today = Session::global(cx).clock.today();
        let job = cx.background_spawn(async move { fetch::add_image(&root, today, &address) });
        cx.spawn_in(window, async move |this, cx| {
            let made = job.await;
            let _ = this.update_in(cx, |this, window, cx| match made {
                Ok(added) => {
                    this.put_away_image_bar(window, cx);
                    // An earlier try that failed is no longer news.
                    this.callouts
                        .retain(|callout| callout.title.as_ref() != super::editing::FETCH_FAILED);
                    let linked = [Linked {
                        alt: images::alt_for(&added.rel),
                        rel: added.rel,
                    }];
                    // It is not to take the place of anything selected.
                    this.editor.update(cx, |editor, cx| {
                        let end = editor.selected_range().end;
                        editor.set_selected_range(end..end, cx);
                    });
                    this.link_images(&note, &linked, false, window, cx);
                }
                Err(error) => {
                    if let Some(bar) = this.image_bar.as_mut() {
                        bar.fetching = false;
                    }
                    this.report(&error, cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The bar, at the top right of the sheet where the find bar goes.
    pub(super) fn render_image_bar(&self, palette: &Palette) -> Option<impl IntoElement + use<>> {
        let bar = self.image_bar.as_ref()?;
        let hover = palette.hover;
        let hint = if bar.fetching {
            lang::editing::fetching()
        } else {
            lang::editing::to_add()
        };
        Some(
            div()
                .id("image-bar")
                .key_context(IMAGE_BAR_CONTEXT)
                .on_action(|_: &Escape, window, cx| {
                    window.dispatch_action(Box::new(CloseImageBar), cx);
                })
                .absolute()
                .top(px(10.))
                .right(px(16.))
                .occlude()
                .flex()
                .items_center()
                .gap(px(4.))
                .h(px(36.))
                .pl(px(10.))
                .pr(px(6.))
                .rounded(px(10.))
                .bg(palette.bg)
                .shadow(palette.sheet_shadow())
                .child(icon(Icon::Image, 14., palette.muted))
                .child(
                    div().w(px(300.)).ml(px(4.)).child(
                        Input::new(&bar.input)
                            .aria_label(lang::editing::image_address())
                            .appearance(false)
                            .bordered(false)
                            .px_0()
                            .py_0()
                            .h_5()
                            .text_size(px(13.)),
                    ),
                )
                .child(
                    div()
                        .flex_none()
                        .min_w(px(62.))
                        .px(px(4.))
                        .text_size(px(11.5))
                        .text_color(palette.muted)
                        .child(hint),
                )
                .child(
                    div()
                        .id("image-bar-close")
                        .role(Role::Button)
                        .aria_label(lang::common::close())
                        .size(px(24.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(6.))
                        .hover(move |style| style.bg(hover))
                        .child(icon(Icon::Close, 11., palette.secondary))
                        .tooltip(tip::with_key(lang::common::close(), "escape"))
                        .on_click(|_, window, cx| {
                            window.dispatch_action(Box::new(CloseImageBar), cx);
                        }),
                ),
        )
    }

    // ----- For the driver --------------------------------------------------------------

    /// Stands in for pasting an image: the bytes of the file named by
    /// `RUSSMD_DRIVER_PASTE` are handed to [`Self::pasted`] as the clipboard would hand
    /// them. The driver has no clipboard, and a test run leaves the user's alone. A file
    /// whose name ends `.tsv` or `.txt` is handed over as text instead, as a spreadsheet's
    /// cells would be, and pasted as text if nothing takes it.
    #[cfg(feature = "driver")]
    pub(super) fn paste_driver_image(
        &mut self,
        _: &crate::actions::PasteDriverImage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(path) = std::env::var_os("RUSSMD_DRIVER_PASTE") else {
            eprintln!("russmd: paste: RUSSMD_DRIVER_PASTE is not set");
            return;
        };
        let text = PathBuf::from(&path)
            .extension()
            .is_some_and(|extension| ["tsv", "txt", "html"].iter().any(|text| extension == *text));
        if text {
            match std::fs::read_to_string(&path) {
                Ok(text) => {
                    let item = ClipboardItem::new_string(text.clone());
                    let taken = self.pasted(&item, window, cx);
                    eprintln!("russmd: paste: taken: {taken}");
                    if !taken {
                        self.editor
                            .update(cx, |editor, cx| editor.replace(text, window, cx));
                        self.text_changed(window, cx);
                    }
                }
                Err(error) => {
                    eprintln!("russmd: paste: {}: {error}", PathBuf::from(path).display())
                }
            }
            return;
        }
        match std::fs::read(&path) {
            Ok(bytes) => {
                let image = gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Png, bytes);
                let taken = self.pasted(&ClipboardItem::new_image(&image), window, cx);
                eprintln!("russmd: paste: taken as an image: {taken}");
            }
            Err(error) => eprintln!("russmd: paste: {}: {error}", PathBuf::from(path).display()),
        }
    }

    /// Stands in for dropping files from Finder: the files named by `RUSSMD_DRIVER_DROP`,
    /// separated as a `PATH` is. The window is sent what macOS sends it for a drag, so
    /// that what is under the pointer decides whether anything takes the files.
    #[cfg(feature = "driver")]
    pub(super) fn drop_driver_files(
        &mut self,
        _: &crate::actions::DropDriverFiles,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(named) = std::env::var_os("RUSSMD_DRIVER_DROP") else {
            eprintln!("russmd: drop: RUSSMD_DRIVER_DROP is not set");
            return;
        };
        let paths = ExternalPaths(std::env::split_paths(&named).collect());
        let position = window.mouse_position();
        cx.spawn_in(window, async move |_, cx| {
            for event in [
                FileDropEvent::Entered { position, paths },
                FileDropEvent::Pending { position },
                FileDropEvent::Submit { position },
                FileDropEvent::Exited,
            ] {
                let sent = cx.update(|window, cx| {
                    window.dispatch_event(PlatformInput::FileDrop(event), cx);
                });
                if let Err(error) = sent {
                    eprintln!("russmd: drop: {error}");
                }
                // A frame or two between them, as with a hand on the mouse.
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(400))
                    .await;
            }
        })
        .detach();
    }
}

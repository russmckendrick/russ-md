//! Reading the note in front: the rendered view, and what a click in it does.
//!
//! The view never holds the note. The editor does, whichever view is on show, so a ticked
//! checkbox is an edit to the editor's text followed by the same save as typing gets: the
//! same atomic write, the same check for a change on disk, the same line endings.
//!
//! What the view is given is made from the note off the main thread (`core::reading`),
//! and the note's diagrams are drawn there too, before the view is asked to show them.

use russmd_core::lang;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::{
    Animation, AnimationExt, AnyElement, App, AppContext, Bounds, Context, FocusHandle, Hsla,
    ImageSource, InteractiveElement, IntoElement, LineCap, LineJoin, ListOffset, ParentElement,
    PathBuilder, PathStyle, Pixels, RenderImage, Role, ScrollEvent, SharedString,
    StatefulInteractiveElement, StrokeOptions, Styled, Window,
    base::text::{
        CaretAffinity, MarkdownExtensions, TextView, TextViewState, editor_host::parse_markdown,
    },
    canvas,
    component::input::Copy,
    div, ease_out_quint, fill, img, point, px,
};
use russmd_core::reading::{self, LinkTarget, ReadSource};
use russmd_core::repeat;
use russmd_core::theme::Status;

use super::finding::Jump;
use super::inline;
use super::{Mode, Workspace, rich};
use crate::actions::{
    CloseDiagram, EditCode, EnlargeDiagram, OpenFile, OpenLink, OpenWikiLink, ShowTag, ToggleTask,
};
use crate::motion;
use crate::reader::{self, Diagrams};
use crate::session::Session;
use crate::theme::{NoteType, Palette};

/// The key context of the enlarged diagram, where `Esc` puts it away.
pub const DIAGRAM_CONTEXT: &str = "EnlargedDiagram";

/// The room left round an enlarged diagram, and inside its panel.
const DIAGRAM_MARGIN: f32 = 40.;
const DIAGRAM_PADDING: f32 = 24.;
/// An enlarged diagram is at most this many times its natural size, and its picture at
/// most this many pixels on a side.
const LARGEST: f32 = 3.;

/// What the callouts about links that lead nowhere are called. They go when a link is
/// followed.
const NO_NOTE: &str = lang::common::there_is_no_note_at_this();
const NO_FILE: &str = lang::reading::there_is_no_file_at_this();
const NO_WAY: &str = lang::reading::this_link_cannot_be_opened_from();
const MOST_PIXELS: f32 = 4096.;

/// What the sheet shows of the note in front.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Show {
    /// The editor: in edit mode, and in read mode for the moment after the switch while
    /// the rendered note is made, so the switch never passes through an empty sheet.
    Editor,
    /// Nothing: in read mode, for the moment after a different note is opened. The last
    /// note's rendering is not left standing under the new note's name.
    Nothing,
    /// The rendered note.
    Reader,
}

/// The note changing from one view to the other, just after the edit/read switch is
/// thrown: for a moment both are on the sheet, one fading out and the other in (the
/// design document, section 9).
#[derive(Clone, Copy)]
pub(super) struct Fade {
    /// Which throw of the switch this follows.
    pub number: usize,
    /// The view that is going.
    pub from: Show,
}

/// How long the note takes to change from one view to the other, in milliseconds.
const CROSS_FADE: u64 = 100;
/// How long a tick takes to draw, in milliseconds.
pub(super) const TICK: u64 = 80;

/// A tick being drawn in the box of a task that was ticked a moment ago (the design
/// document, section 9).
///
/// GPUI Kit's text view draws a ticked box whole and gives no say in how. So for 80 ms
/// the app paints over that box: the same filled box, with the same tick drawn only so
/// far. When it is whole the app stops painting, and the view's own tick is what is left.
#[derive(Clone, Copy)]
pub(super) struct Tick {
    animation: TickAnimation,
    /// Where the task's text starts in the read view's source.
    offset: usize,
    /// The row that text starts on, as it was painted when the box was clicked.
    row: Bounds<Pixels>,
}

/// Start on the first frame, so parsing and saving never consume the stroke.
#[derive(Clone, Copy)]
pub(super) struct TickAnimation {
    done: bool,
    start: Option<std::time::Instant>,
    pub(super) drawn: f32,
}

impl TickAnimation {
    pub(super) fn new(done: bool) -> Self {
        Self {
            done,
            start: None,
            drawn: motion::tick_fraction(done, 0.),
        }
    }

    pub(super) fn advance(&mut self, window: &Window) -> bool {
        let now = std::time::Instant::now();
        let elapsed = now.duration_since(*self.start.get_or_insert(now));
        let progress = (elapsed.as_secs_f32() / motion::moving(TICK).as_secs_f32()).min(1.);
        self.drawn = motion::tick_fraction(self.done, progress);
        if progress < 1. {
            window.request_animation_frame();
            true
        } else {
            false
        }
    }
}

/// The two views of a note on the sheet at once, `incoming` fading in over `outgoing`
/// fading out: 100 ms, or 80 ms with Reduce Motion, which this already is a plain fade
/// for.
pub(super) fn cross_fade(number: usize, outgoing: AnyElement, incoming: AnyElement) -> AnyElement {
    let duration = motion::moving(CROSS_FADE);
    let layer = || div().flex().flex_col();
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(layer().absolute().inset_0().child(outgoing).with_animation(
            ("note-going", number),
            Animation::new(duration),
            |layer, delta| layer.opacity(1. - delta),
        ))
        // The view that is going is out of reach of the pointer from the start.
        .child(div().absolute().inset_0().occlude())
        .child(layer().flex_1().min_h_0().child(incoming).with_animation(
            ("note-coming", number),
            Animation::new(duration),
            |layer, delta| layer.opacity(delta),
        ))
        .into_any_element()
}

/// The note as the read view was last given it.
pub(super) struct ReadCopy {
    /// Inside the notes folder.
    note: PathBuf,
    /// The editor's text it was made from.
    text: SharedString,
    source: ReadSource,
    /// Where each block of the view begins in its text, in order: the view's list has a
    /// row for each.
    blocks: Vec<usize>,
    /// The diagram theme it was drawn in.
    theme: u64,
    /// What the notes it shows said ([`russmd_core::embed::Embeds::stamp`]).
    shows: u64,
    /// What it left out, under the headings that are folded.
    hidden: Vec<Range<usize>>,
}

/// A diagram shown larger, over the window.
pub(super) struct Zoom {
    image: Arc<RenderImage>,
    width: Pixels,
    height: Pixels,
    focus: FocusHandle,
    /// Which showing this is, so that each one fades in.
    showing: u64,
}

impl ReadCopy {
    pub(super) fn note(&self) -> &std::path::Path {
        &self.note
    }

    pub(super) fn text(&self) -> &SharedString {
        &self.text
    }

    pub(super) fn source(&self) -> &ReadSource {
        &self.source
    }

    pub(super) fn hidden(&self) -> &[Range<usize>] {
        &self.hidden
    }

    pub(super) fn blocks(&self) -> &[usize] {
        &self.blocks
    }
}

impl Workspace {
    // ----- Making the view's text ------------------------------------------------------

    /// Makes the read view show the note as it is now. Called after every change to the
    /// text, the mode and the theme; it does nothing unless the read view is wanted.
    pub(super) fn refresh_read(&mut self, cx: &mut Context<Self>) {
        if self.mode != Mode::Read {
            self.read_show = Show::Editor;
            return;
        }
        // While a note is being read from the disk, the last one stays on show.
        let Some(doc) = &self.doc else {
            return;
        };
        let note = doc.place.key().to_path_buf();
        let text = self.text.clone();
        let painter = Diagrams::painter(cx);
        let theme = painter.key();
        let embeds = self.embeds();
        let shows = embeds.stamp(&text);
        let hidden = self.folding(&text, cx).hidden();
        if self.read.as_ref().is_some_and(|read| {
            read.note == note
                && read.text == text
                && read.theme == theme
                && read.shows == shows
                && read.hidden == hidden
        }) {
            self.anchor_read();
            if self.read_show != Show::Reader {
                self.show_reader(cx);
                self.read_marks = None;
                cx.notify();
            }
            return;
        }
        if self.read_show == Show::Reader
            && self.read.as_ref().is_some_and(|read| read.note != note)
        {
            self.read_show = Show::Nothing;
        }
        self.read_job += 1;
        let job = self.read_job;
        let prepared = cx.background_spawn({
            let text = text.clone();
            let painter = painter.clone();
            let hidden = hidden.clone();
            async move {
                let source = reading::prepare_with(&text, &embeds, &hidden);
                for diagram in source.diagrams() {
                    painter.draw(diagram);
                }
                let blocks = block_starts(source.text());
                (source, blocks)
            }
        });
        cx.spawn(async move |this, cx| {
            let (source, blocks) = prepared.await;
            let _ = this.update(cx, |this, cx| {
                // The text, the theme or the mode has changed again since.
                if this.read_job != job || this.mode != Mode::Read {
                    return;
                }
                let moved = this.read.as_ref().is_none_or(|read| read.note != note);
                if let Some((root, rel)) = this.place_on_show() {
                    this.note_folder.set(&root, &rel);
                }
                this.read_extensions =
                    reader::extensions(&painter, &this.note_folder, Palette::global(cx).marker());
                this.reader.update(cx, |reader, cx| {
                    reader.set_text(source.text(), cx);
                    if moved {
                        // A different note starts at its top.
                        reader.list_state().scroll_to(ListOffset {
                            item_ix: 0,
                            offset_in_item: px(0.),
                        });
                    }
                });
                this.read = Some(ReadCopy {
                    note,
                    text,
                    source,
                    blocks,
                    theme,
                    shows,
                    hidden,
                });
                // The place the inline view had, as the switch was thrown, is this note's.
                this.anchor_read();
                this.show_reader(cx);
                // What is marked is drawn once the view has parsed this text.
                this.read_marks = None;
                this.draw_read_marks(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Has the notes on show read again when the theme or the pen for highlighted words is
    /// another: the ink and the diagrams are in what was made of them.
    pub(super) fn recolour(&mut self, cx: &mut Context<Self>) {
        let painter = Diagrams::painter(cx);
        let marker = Palette::global(cx).marker();
        let (theme, _) = self.read_colours;
        if self.read_colours == (painter.key(), marker) {
            return;
        }
        self.read_colours = (painter.key(), marker);
        // In another theme the read view and the Trash wait for the diagrams to be drawn,
        // and see to it themselves.
        let is_waiting = theme != painter.key();
        if self.mode != Mode::Read || !is_waiting {
            self.read_extensions = reader::extensions(&painter, &self.note_folder, marker);
        }
        if !is_waiting {
            self.trashed.repen(&painter, marker);
        }
        self.inline
            .update(cx, |inline, cx| inline.colours_changed(cx));
        cx.notify();
    }

    // ----- Keeping the place across the switch -----------------------------------------

    /// Turns the place the inline view had at its top, as the switch was thrown, into the
    /// row of the read view to scroll to, now that the view's text is known.
    fn anchor_read(&mut self) {
        let (Some(anchor), Some(read)) = (self.mode_anchor.take(), self.read.as_ref()) else {
            return;
        };
        let at = read.source.from_note(anchor.at);
        let row = read
            .blocks
            .partition_point(|start| *start <= at)
            .saturating_sub(1);
        self.read_scroll = Some((
            ListOffset {
                item_ix: row,
                offset_in_item: anchor.within,
            },
            0,
        ));
    }

    /// Scrolls the read view to the row it is to show, once the view has laid out the
    /// text the row was found in. Until then it asks for another frame.
    pub(super) fn settle_read_scroll(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((offset, frames)) = self.read_scroll else {
            return;
        };
        if self.mode != Mode::Read {
            self.read_scroll = None;
            return;
        }
        let rows = self.read.as_ref().map_or(0, |read| read.blocks.len());
        let reader = self.reader.read(cx);
        // A count that never agrees, which would be a fault, is not waited for long.
        let waiting = reader.is_parsing() || reader.list_state().item_count() != rows;
        if waiting && frames < 30 {
            self.read_scroll = Some((offset, frames + 1));
            window.request_animation_frame();
            return;
        }
        reader.list_state().scroll_to(offset);
        self.read_scroll = None;
    }

    /// The place at the top of the read view, as the inline view is to show it.
    pub(super) fn read_top(&self, cx: &App) -> Option<inline::Anchor> {
        let read = self.read.as_ref()?;
        let top = self.reader.read(cx).list_state().logical_scroll_top();
        let start = *read.blocks.get(top.item_ix)?;
        Some(inline::Anchor {
            at: read.source.to_note(start),
            within: top.offset_in_item,
        })
    }

    // ----- Clicks ----------------------------------------------------------------------

    /// Goes to the markdown of a drawn code block: the edit view, with the caret at the
    /// start of the block's code.
    pub(super) fn edit_code(
        &mut self,
        action: &EditCode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = self.editor.read(cx).value();
        let at = if action.drawn {
            // As for a task: a press on a view that is behind the note changes nothing.
            let Some(read) = self.read.as_ref().filter(|read| {
                self.doc
                    .as_ref()
                    .is_some_and(|doc| doc.place.key() == read.note)
                    && read.text == text
            }) else {
                return;
            };
            russmd_core::inline::code_start(&text, read.source.to_note(action.at))
        } else if self.doc.is_some() {
            russmd_core::inline::floor(&text, action.at)
        } else {
            return;
        };
        self.editor.update(cx, |editor, cx| {
            editor.set_selected_range(at..at, cx);
        });
        self.set_mode(Mode::Edit, window, cx);
        self.editor
            .update(cx, |editor, cx| editor.focus(window, cx));
    }

    /// Ticks or clears a task: one character of the note changes, and the note is saved.
    pub(super) fn toggle_task(
        &mut self,
        action: &ToggleTask,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.mode != Mode::Read {
            return;
        }
        let text = self.editor.read(cx).value();
        // The view may be a moment behind the note: another note is being read, or the
        // file changed on disk. A click on a stale view changes nothing.
        let Some(read) = self.read.as_ref().filter(|read| {
            self.doc
                .as_ref()
                .is_some_and(|doc| doc.place.key() == read.note)
                && read.text == text
        }) else {
            return;
        };
        let marker = read.source.range_to_note(action.start..action.end);
        let Some(flip) = reading::flip_task(&text, marker) else {
            return;
        };
        let today = Session::global(cx).clock.today();
        let after = format!(
            "{}{}{}",
            &text[..flip.range.start],
            flip.with,
            &text[flip.range.end..]
        );
        // One that comes round again is followed by its next, in the same step of undo.
        if let Some((whole, _)) = repeat::follow(&text, &after, today) {
            self.edit_to(&text, &whole, window, cx);
            self.save(window, cx);
            return;
        }
        self.draw_tick(action.end, flip.with == "x", cx);
        self.editor.update(cx, |editor, cx| {
            let selection = editor.selected_range();
            editor.set_selected_range(flip.range.clone(), cx);
            // Recorded in the editor's history, so it can be undone in the edit view.
            editor.replace(flip.with, window, cx);
            editor.set_selected_range(selection, cx);
        });
        self.text_changed(window, cx);
        // A click is a finished edit: there is no pause in typing to wait for.
        self.save(window, cx);
    }

    // ----- Motion ----------------------------------------------------------------------

    /// Puts the rendered note on the sheet. If that is because the switch was thrown,
    /// the editor fades out under it.
    fn show_reader(&mut self, cx: &mut Context<Self>) {
        let from = std::mem::replace(&mut self.read_show, Show::Reader);
        if std::mem::take(&mut self.mode_turning) && from == Show::Editor {
            self.fade_from(Show::Editor, cx);
        }
    }

    /// Starts the note changing from the view `from` to the other one. Both are on the
    /// sheet until it is over.
    pub(super) fn fade_from(&mut self, from: Show, cx: &mut Context<Self>) {
        let number = self.mode_turn;
        self.mode_fade = Some(Fade { number, from });
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(motion::moving(CROSS_FADE))
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.mode_fade.is_some_and(|fade| fade.number == number) {
                    this.mode_fade = None;
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// Starts a tick being drawn in the box of the task whose marker ends at `marker_end`
    /// in the view's source. Nothing is drawn if the view cannot say where that is, as
    /// when the task has no text: the box is then simply ticked.
    fn draw_tick(&mut self, marker_end: usize, done: bool, cx: &mut Context<Self>) {
        let reader = self.reader.read(cx);
        // The text of the task starts after the marker and the space that follows it.
        // In source that draws nothing, the view answers with where the next text is.
        let Some((offset, row)) = [marker_end + 1, marker_end].into_iter().find_map(|offset| {
            reader
                .bounds_for_source_offset(offset, CaretAffinity::Downstream)
                .map(|row| (offset, row))
        }) else {
            self.tick = None;
            return;
        };
        self.tick = Some(Tick {
            animation: TickAnimation::new(done),
            offset,
            row,
        });
    }

    pub(super) fn advance_tick(&mut self, window: &Window, cx: &App) {
        if let Some(tick) = &mut self.tick
            && !tick.animation.advance(window)
        {
            // Cover the old checkbox until the reader has painted the new text.
            if self
                .read
                .as_ref()
                .is_some_and(|read| read.text == self.text)
                && !self.reader.read(cx).is_parsing()
            {
                self.tick = None;
            }
        }
    }

    /// The tick that is being drawn, over the box the view has drawn.
    fn render_tick(&self, palette: &Palette, cx: &App) -> Option<impl IntoElement + use<>> {
        let tick = self.tick?;
        // Where the view painted the row last. Until it has painted the ticked task,
        // that is where the row was when the box was clicked.
        let row = self
            .reader
            .read(cx)
            .bounds_for_source_offset(tick.offset, CaretAffinity::Downstream)
            .unwrap_or(tick.row);
        let still = motion::still();
        let (fill_colour, stroke) = (palette.accent, palette.bg);
        Some(
            canvas(
                |_, _, _| (),
                move |_, (), window, _| {
                    paint_tick(
                        reader::task_box(row, window.rem_size()),
                        tick.animation.drawn,
                        still,
                        fill_colour,
                        stroke,
                        window,
                    );
                },
            )
            .absolute()
            .inset_0()
            .size_full(),
        )
    }

    /// Follows a link: a web or mail address goes to the system, a note opens here.
    pub(super) fn open_link(
        &mut self,
        action: &OpenLink,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.outside.is_some() {
            self.open_file_link(action, window, cx);
            return;
        }
        let Some(note) = self.open.clone() else {
            return;
        };
        match reading::link_target(&note, &action.address) {
            LinkTarget::Web(address) => cx.open_url(&address),
            LinkTarget::Note(path) => {
                if self.library.notes.iter().any(|note| note.rel == path) {
                    self.callouts.retain(|callout| {
                        ![NO_NOTE, NO_FILE, NO_WAY].contains(&callout.title.as_ref())
                    });
                    self.show_note(path, window, cx);
                } else {
                    self.call_out(
                        Status::Info,
                        NO_NOTE,
                        lang::reading::is_not_in_the_notes_folder(path.display()),
                        None,
                        cx,
                    );
                }
            }
            LinkTarget::Wiki { target, heading } => {
                self.callouts.retain(|callout| {
                    ![NO_NOTE, NO_FILE, NO_WAY].contains(&callout.title.as_ref())
                });
                window.dispatch_action(Box::new(OpenWikiLink { target, heading }), cx);
            }
            LinkTarget::Tag(tag) => {
                window.dispatch_action(Box::new(ShowTag { tag: tag.into() }), cx);
            }
            // A heading in this note.
            LinkTarget::Anchor => {
                let heading = action
                    .address
                    .trim()
                    .trim_start_matches('#')
                    .replace('-', " ");
                self.go_to_note(note, Some(Jump::Heading(heading)), window, cx);
            }
            LinkTarget::App(address) => crate::opening::answer(vec![address], cx),
            // A file beside the images, such as a PDF.
            LinkTarget::File(path) => {
                let file = self.root.join(&path);
                if file.is_file() {
                    window.dispatch_action(
                        Box::new(OpenFile {
                            path: file,
                            whole_card: false,
                        }),
                        cx,
                    );
                } else {
                    self.call_out(
                        Status::Info,
                        NO_FILE,
                        lang::reading::is_not_in_the_notes_folder(path.display()),
                        None,
                        cx,
                    );
                }
            }
            LinkTarget::Other => self.call_out(
                Status::Info,
                NO_WAY,
                lang::reading::is_not_a_web_address_or(&action.address),
                None,
                cx,
            ),
        }
    }

    // ----- The enlarged diagram --------------------------------------------------------

    /// Shows a diagram as large as the window allows. Its picture is made off the main
    /// thread, at the size and the display scale it will be shown at.
    pub(super) fn enlarge_diagram(
        &mut self,
        action: &EnlargeDiagram,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let painter = Diagrams::painter(cx);
        let source = action.source.clone();
        let viewport = window.viewport_size();
        let display_scale = window.scale_factor();
        let renderer = cx.svg_renderer();
        let picture = cx.background_spawn(async move {
            let drawn = painter.draw(&source);
            let diagram = drawn.as_ref().as_ref().ok()?;
            let room = 2. * (DIAGRAM_MARGIN + DIAGRAM_PADDING);
            let fit_width = (f32::from(viewport.width) - room) / diagram.width;
            let fit_height = (f32::from(viewport.height) - room) / diagram.height;
            let zoom = fit_width.min(fit_height).clamp(0.1, LARGEST);
            let longest = diagram.width.max(diagram.height) * zoom;
            let scale = (zoom * display_scale).min(zoom * MOST_PIXELS / longest);
            let image = renderer
                .render_single_frame(diagram.svg.as_bytes(), scale)
                .ok()?;
            Some((image, diagram.width * zoom, diagram.height * zoom))
        });
        cx.spawn_in(window, async move |this, cx| {
            let Some((image, width, height)) = picture.await else {
                return;
            };
            let _ = this.update_in(cx, |this, window, cx| {
                let focus = cx.focus_handle();
                focus.focus(window, cx);
                this.zoom_showing += 1;
                this.zoom = Some(Zoom {
                    image,
                    width: px(width),
                    height: px(height),
                    focus,
                    showing: this.zoom_showing,
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn close_diagram(
        &mut self,
        _: &CloseDiagram,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.put_away_diagram(window, cx);
    }

    /// Takes the enlarged diagram off the window, if one is on it.
    pub(super) fn put_away_diagram(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(zoom) = self.zoom.take() {
            window.drop_image(zoom.image).ok();
            if zoom.focus.is_focused(window) {
                self.focus.focus(window, cx);
            }
            cx.notify();
        }
    }

    /// The enlarged diagram: a panel in the sheet's colour over a dimmed window. A click
    /// anywhere, or `Esc`, puts it away.
    pub(super) fn render_zoom(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let zoom = self.zoom.as_ref()?;
        // The design document, section 9: 140 ms, fading in and growing from 96%; with
        // Reduce Motion, a plain fade of 80 ms.
        let still = motion::still();
        let duration = motion::moving(140);
        let (width, height) = (zoom.width, zoom.height);
        let image = zoom.image.clone();
        let panel = div()
            .p(px(DIAGRAM_PADDING))
            .rounded(px(12.))
            .bg(palette.bg)
            .shadow(palette.sheet_shadow())
            .child(
                img(ImageSource::Render(image))
                    .w(width)
                    .h(height)
                    .with_animation(
                        ("diagram-size", zoom.showing),
                        Animation::new(duration).with_easing(ease_out_quint()),
                        move |picture, delta| {
                            let grown = if still { 1. } else { 0.96 + 0.04 * delta };
                            picture.w(width * grown).h(height * grown)
                        },
                    ),
            );
        Some(
            div()
                .id("enlarged-diagram")
                .role(Role::Button)
                .aria_label(lang::reading::diagram_enlarged())
                .aria_description(lang::reading::closes_the_diagram())
                .key_context(DIAGRAM_CONTEXT)
                .track_focus(&zoom.focus)
                .on_action(cx.listener(Self::close_diagram))
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .bg(palette.scrim)
                .cursor_pointer()
                .on_click(|_, window, cx| window.dispatch_action(Box::new(CloseDiagram), cx))
                .child(panel)
                .with_animation(
                    ("diagram-fade", zoom.showing),
                    Animation::new(duration).with_easing(ease_out_quint()),
                    |overlay, delta| overlay.opacity(delta),
                ),
        )
    }

    // ----- The view --------------------------------------------------------------------

    /// Notes and saved articles share the same scrolling Markdown view. Each
    /// caller adds only its own link, image and editing behaviour.
    pub(super) fn reader_text(
        view: &gpui_kit::Entity<TextViewState>,
        extensions: MarkdownExtensions,
        cx: &App,
    ) -> TextView {
        reader::body(TextView::new(view), &NoteType::global(cx))
            .markdown_extensions(extensions)
            .selectable(true)
            .scrollable(true)
            .external_scrollbar(true)
    }

    /// The markdown that a reader is showing.
    fn text_of(&self, view: &gpui_kit::Entity<TextViewState>) -> Option<String> {
        if *view == self.reader {
            return Some(self.read.as_ref()?.source.text().to_owned());
        }
        self.saved.text_in(view)
    }

    pub(super) fn reader_page(
        id: &'static str,
        view: &gpui_kit::Entity<TextViewState>,
        text: impl IntoElement,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        let scroll = view.read(cx).list_state().clone();
        let list = scroll.clone();
        div()
            .id(id)
            .relative()
            .flex_1()
            .min_h_0()
            .flex()
            .justify_center()
            .pt(px(reader::PAGE_TOP))
            .px(px(reader::PAGE_SIDE))
            .capture_action(cx.listener({
                let view = view.clone();
                move |this, _: &Copy, window, cx| {
                    let text = this.text_of(&view);
                    if rich::copy_read(&view, text.as_deref(), window, cx) {
                        cx.stop_propagation();
                    }
                }
            }))
            // The view scrolls under the pointer; the margins beside it scroll it too.
            .on_scroll(cx.listener(move |_, event: &ScrollEvent, window, cx| {
                if list.viewport_bounds().contains(&event.position) {
                    return;
                }
                let delta = event.delta.pixel_delta(window.line_height());
                list.scroll_by(-delta.y);
                cx.notify();
            }))
            .child(NoteType::global(cx).column().h_full().child(text))
            .child(
                div()
                    .absolute()
                    .top(px(reader::PAGE_TOP))
                    .bottom_0()
                    .left_0()
                    .right_0()
                    .child(
                        gpui_kit::base::Scrollbar::vertical(&scroll)
                            .id("read-page-scrollbar")
                            .viewport_from_layout(),
                    ),
            )
    }

    /// The rendered note. It scrolls itself, a block at a time, so a long note costs no
    /// more to draw than a short one.
    pub(super) fn render_reader(&self, palette: &Palette, cx: &App) -> impl IntoElement + use<> {
        // A note's images are looked for from the notes folder, and those of a file from
        // elsewhere from its own, as the inline view does.
        let (root, note) = self
            .place_on_show()
            .filter(|_| self.outside.is_some())
            .unwrap_or_else(|| {
                let note = self.read.as_ref().map(|read| read.note.clone());
                (self.root.clone(), note.unwrap_or_default())
            });
        let dark = self
            .read
            .as_ref()
            .filter(|_| palette.dark)
            .map(|read| reading::dark_pictures(&read.text))
            .unwrap_or_default();
        Self::reader_text(&self.reader, self.read_extensions.clone(), cx)
            .style(reader::style(palette, cx))
            .image_source(move |address| reader::themed_image(&root, &note, &dark, address))
            // The language's name and Copy, in the block's corner (the design document,
            // section 7.6). They stand where the Kit would write the name alone.
            .code_block_actions(|block, _, cx| {
                let edit = EditCode {
                    at: block.span.map_or(0, |span| span.start),
                    drawn: true,
                };
                reader::code_bar_in_corner(block.lang(), block.code(), edit, cx)
            })
            .on_link_click(|address, _, window, cx| {
                window.dispatch_action(
                    Box::new(OpenLink {
                        address: address.clone(),
                    }),
                    cx,
                );
            })
            .on_task_toggle(|event, window, cx| {
                let marker = event.marker_range();
                window.dispatch_action(
                    Box::new(ToggleTask {
                        start: marker.start,
                        end: marker.end,
                    }),
                    cx,
                );
            })
    }

    /// The page the rendered note sits on: the same column as the editor.
    pub(super) fn render_read_page(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        Self::reader_page(
            "read-page",
            &self.reader,
            self.render_reader(palette, cx),
            cx,
        )
        // Over the view, which has drawn the box the tick is drawn in.
        .children(self.render_tick(palette, cx))
        .children(self.render_read_arrows(cx))
    }

    /// The view, in the tree but out of sight. It is kept there whenever a note is open
    /// and the editor is on show, so that the view knows its plugins and its theme before
    /// it is first given a note to parse.
    pub(super) fn render_reader_unseen(
        &self,
        palette: &Palette,
        cx: &App,
    ) -> impl IntoElement + use<> {
        div()
            .absolute()
            .size_0()
            .overflow_hidden()
            .invisible()
            .child(self.render_reader(palette, cx))
    }
}

/// The same tick for Inline, Read and Todo. With Reduce Motion the
/// whole stroke fades in or out.
pub(super) fn paint_tick(
    frame: Bounds<Pixels>,
    drawn: f32,
    still: bool,
    fill_colour: Hsla,
    stroke: Hsla,
    window: &mut Window,
) {
    let rem = f32::from(window.rem_size());
    let side = f32::from(frame.size.width);
    let left = f32::from(frame.left());
    let top = f32::from(frame.top());
    window.paint_quad(fill(frame, fill_colour).corner_radii(px(4.)));

    // The tick's own box is sixteen units on a side and sits in the middle of the frame.
    let across = 0.75 * rem;
    let unit = across / 16.;
    let inset = (side - across) / 2.;
    let (part, strength) = if still { (1., drawn) } else { (drawn, 1.) };
    let mut path =
        PathBuilder::stroke(px(1.8 * unit)).with_style(PathStyle::Stroke(StrokeOptions {
            line_width: 1.8 * unit,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..StrokeOptions::default()
        }));
    for (index, (x, y)) in motion::tick(part).into_iter().enumerate() {
        let at = point(px(left + inset + x * unit), px(top + inset + y * unit));
        if index == 0 {
            path.move_to(at);
        } else {
            path.line_to(at);
        }
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, stroke.opacity(strength));
    }
}

/// Where each block the read view lays out begins in `text`, in order. GPUI Kit's own
/// parser finds them, with front matter read as the view reads it. The view's plugins
/// each draw one block in place of one, so they are not needed to count them. The
/// footnotes, which the Kit gathers into a list at the end, begin at the end.
fn block_starts(text: &str) -> Vec<usize> {
    let extensions = Arc::new(
        MarkdownExtensions::default()
            .frontmatter()
            .preserve_line_breaks(),
    );
    parse_markdown(text, extensions)
        .map(|blocks| {
            blocks
                .iter()
                .map(|block| block.span().map_or(text.len(), |span| span.start))
                .collect()
        })
        .unwrap_or_default()
}

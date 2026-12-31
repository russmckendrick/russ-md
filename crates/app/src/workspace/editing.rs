//! The open note: reading it, styling its source, saving it as it is typed, keeping the
//! file name in step with the title, and what happens when the file changes on disk
//! underneath the app (the plan, sections 3.5, 3.6 and 3.11).

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::io::ErrorKind;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use gpui_kit::{
    App, AppContext, Context, Entity, Focusable, FontStyle, FontWeight, HighlightStyle,
    SharedString, StrikethroughStyle, Task, UnderlineStyle, Window,
    component::input::{
        Copy, Cut, EditorState, InputEvent, LineDecoration, LineDecorationProvider, Paste,
        SelectAll, SpellChecker, TextDecoration,
    },
    px,
};
use russmd_core::dates::{self, LocalTime};
use russmd_core::export::{Highlighter, Token};
use russmd_core::history::{self, By, History};
use russmd_core::markdown::colour::{self, Colour};
use russmd_core::paragraph::DIMMED;
use russmd_core::settings::EditorStyle;
use russmd_core::vault::{self, Saved};
use russmd_core::{Error, lang, library, markdown, note, passage, repeat, spelling, text};

use russmd_core::theme::Status;

use super::linking::Moved;
use super::{Mode, SheetState, Workspace};
use crate::actions::{
    DescribeImage, DismissCallout, EditImageMarkdown, IgnoreSpelling, MoveToNewNote,
    PasteWithFormatting, SetNoteMode, ToggleEditRead,
};
use crate::callout::{self, Callout, Offer};
use crate::code_tokens::KitHighlighter;
use crate::document::{self, Document, InFlight, Place, PutAway, sentence};
use crate::menus::Entry;
use crate::session::Session;
use crate::spelling::{Spelling, SystemChecker};
use crate::theme::Palette;
use crate::versions;

/// How long after the last key press the note is saved.
const AUTOSAVE: Duration = Duration::from_millis(700);
/// How long after a save the file name follows a title the caret is still on.
const TITLE_PAUSE: Duration = Duration::from_secs(2);

/// The lines of the fenced code blocks, for the band the editor paints behind them.
#[derive(Default)]
pub(super) struct CodeRows {
    blocks: RefCell<Vec<Range<usize>>>,
}

impl LineDecorationProvider for CodeRows {
    fn line_decorations(&self, rows: Range<usize>, cx: &App) -> Vec<LineDecoration> {
        let colour = Palette::source(cx).code_background;
        self.blocks
            .borrow()
            .iter()
            .flat_map(|block| block.start.max(rows.start)..block.end.min(rows.end))
            .map(|row| LineDecoration::new(row).with_background(colour))
            .collect()
    }
}

/// How a styled stretch of the source is drawn (the design document, section 6.3).
fn highlight(style: markdown::Style, palette: &Palette) -> HighlightStyle {
    HighlightStyle {
        // A mark inside a wiki link is a mark first.
        color: if style.muted {
            Some(palette.muted)
        } else if style.link {
            Some(palette.accent)
        } else if style.tag {
            Some(palette.secondary)
        } else {
            None
        },
        font_weight: style.bold.then_some(FontWeight::BOLD),
        font_style: style.italic.then_some(FontStyle::Italic),
        background_color: if style.code {
            Some(palette.code_background)
        } else {
            style.highlight.then(|| palette.marker())
        },
        strikethrough: style.strike.then_some(StrikethroughStyle {
            thickness: px(1.),
            color: None,
        }),
        ..Default::default()
    }
}

/// What the highlighter said of each fenced block it has read, so that a key pressed
/// elsewhere in the note does not read them all again.
#[derive(Default)]
pub(super) struct CodeColouring {
    /// Made when first asked for; `Some(None)` where the code colours cannot be built.
    highlighter: OnceCell<Option<KitHighlighter>>,
    /// By language and code: what was found, and whether it was asked for this time.
    read: RefCell<HashMap<(String, String), Block>>,
}

/// A block's coloured pieces, and whether it was asked for this time.
type Block = (Vec<(Range<usize>, Token)>, bool);

impl CodeColouring {
    /// Drops the blocks that were not asked for since the last call.
    fn forget_unused(&self) {
        self.read
            .borrow_mut()
            .retain(|_, (_, asked)| std::mem::take(asked));
    }
}

impl Highlighter for CodeColouring {
    fn highlight(&self, language: &str, code: &str) -> Vec<(Range<usize>, Token)> {
        let mut read = self.read.borrow_mut();
        let (found, asked) = read
            .entry((language.to_owned(), code.to_owned()))
            .or_insert_with(|| {
                let highlighter = self.highlighter.get_or_init(KitHighlighter::new);
                let found = highlighter
                    .as_ref()
                    .map(|highlighter| highlighter.highlight(language, code))
                    .unwrap_or_default();
                (found, true)
            });
        *asked = true;
        found.clone()
    }
}

fn now() -> LocalTime {
    dates::local(SystemTime::now()).unwrap_or(LocalTime {
        date: dates::today(),
        hour: 0,
        minute: 0,
    })
}

/// What could not be done, as a callout's title and the sentence under it.
/// What the callout for an image that could not be fetched is headed.
pub(super) const FETCH_FAILED: &str = lang::editing::could_not_fetch_the_image();

pub(super) fn failure(error: &Error) -> (SharedString, SharedString) {
    match error {
        Error::Io {
            action,
            path,
            source,
        } => {
            // `core` says "write"; to the person at the keyboard it is saving.
            let action = match *action {
                "write" | "replace" => "save",
                other => other,
            };
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string());
            (
                lang::editing::could_not(action, &name).into(),
                lang::editing::it_is_at(path.display(), source).into(),
            )
        }
        // An image that could not be fetched (the plan, section 3.7): the note is as it
        // was.
        Error::Fetch { address, detail } => (
            FETCH_FAILED.into(),
            lang::editing::nothing_was_added_to_the_note(address, capitalised(detail)).into(),
        ),
        Error::Format { what, path, detail } if *what == lang::common::the_image() => {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string());
            (
                lang::editing::was_not_added(&name).into(),
                format!("{}.", capitalised(detail)).into(),
            )
        }
        other => (
            lang::editing::something_went_wrong().into(),
            sentence(other),
        ),
    }
}

/// The text with a capital first letter.
fn capitalised(text: &str) -> String {
    let mut characters = text.chars();
    match characters.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), characters.as_str()),
        None => String::new(),
    }
}

impl Workspace {
    // ----- Reading ---------------------------------------------------------------------

    /// Reads the open note off the main thread and shows it.
    pub(super) fn load_open_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.open.clone() else {
            return;
        };
        // It has a window of its own, and is edited there.
        if !self.alone && crate::note_window::has(&open, cx) {
            self.caret_on_load = None;
            if std::mem::take(&mut self.focus_on_load) {
                crate::note_window::show(&open, cx);
            }
            self.sheet = SheetState::Elsewhere;
            self.remember_open(cx);
            self.place_waiting(false, window, cx);
            cx.notify();
            return;
        }
        let path = self.root.join(&open);
        // A write to this file that is still under way (the note being put away a moment
        // ago, or a capture) is let finish first, so that what is read is what it left.
        let written = InFlight::settled(&path, cx);
        // For a note the sync client has not downloaded, this read is what fetches it.
        let fetched = matches!(self.sheet, SheetState::Fetching);
        let extensions = (Session::global(cx).settings.editor_style() == EditorStyle::Inline)
            .then(|| std::sync::Arc::new(self.read_extensions.clone()));
        let embeds = self.embeds();
        // A note nobody has written in has no file, and is shown as it begins.
        let begins = self
            .unwritten
            .take()
            .filter(|(note, _)| *note == open)
            .map(|(_, text)| text)
            // Nor has a ready-made template that has not been changed.
            .or_else(|| self.ready_made(&open, cx).map(str::to_owned));
        let read = cx.background_spawn(async move {
            written.await;
            let (contents, unwritten) = match (super::cloud::read(&path), begins) {
                (Err(Error::Io { source, .. }), Some(begins))
                    if source.kind() == ErrorKind::NotFound =>
                {
                    (Ok(begins), true)
                }
                (contents, _) => (contents, false),
            };
            contents.map(|contents| {
                let (text, format) = text::decode(&contents);
                let parsed = extensions
                    .filter(|_| text.len() >= super::inline::LARGE_NOTE)
                    .map(|ext| super::inline::Parsed::with(text.clone().into(), &ext, &embeds));
                (contents, text, format, parsed, unwritten)
            })
        });
        cx.spawn_in(window, async move |this, cx| {
            let contents = read.await;
            let _ = this.update_in(cx, |this, window, cx| {
                // The selection may have moved on while the file was being read.
                if this.open.as_ref() != Some(&open) || this.doc.is_some() || this.is_elsewhere() {
                    this.place_waiting(true, window, cx);
                    return;
                }
                match contents {
                    Ok((contents, text, format, parsed, unwritten)) => {
                        if fetched {
                            // It is an ordinary note now: the list reads its title
                            // and its first lines, and search reads the rest.
                            this.read_folder_again();
                        }
                        if let Some(parsed) = parsed {
                            this.inline.update(cx, |view, _| view.install(parsed));
                        }
                        this.doc = Some(Document {
                            unwritten,
                            ..Document::new(Place::Note(open.clone()), contents, format, &text)
                        });
                        Spelling::set_current(Some(&open), cx);
                        let end = text.len();
                        let caret = this
                            .caret_on_load
                            .take()
                            .filter(|at| text.is_char_boundary(*at))
                            .unwrap_or(end);
                        // The caret starts below the front matter and any opening HTML,
                        // so that these are drawn as the read view draws them and not
                        // as their markdown.
                        let mut body = passage::opening_caret(&text);
                        // Both views share the caret. Start in the title itself
                        // so a first keystroke preserves its heading marker and
                        // switching from Source does not shift the Inline title.
                        if text[body..].starts_with("# ") {
                            body += 2;
                        }
                        this.editor.update(cx, |editor, cx| {
                            editor.set_value(text, window, cx);
                            if body > 0 && editor.selected_range() == (0..0) {
                                editor.set_selected_range(body..body, cx);
                            }
                        });
                        this.sheet = SheetState::Note;
                        this.remember_open(cx);
                        this.restyle(cx);
                        if this.alone {
                            // The window is for this note, so it is ready to be typed in.
                            this.editor
                                .update(cx, |editor, cx| editor.focus(window, cx));
                        }
                        if std::mem::take(&mut this.focus_on_load) {
                            this.mode = Mode::Edit;
                            this.read_show = super::reading::Show::Editor;
                            this.editor.update(cx, |editor, cx| {
                                editor.set_selected_range(caret..caret, cx);
                                editor.focus(window, cx);
                            });
                        }
                        // A capture made while the note was being read is typed in now.
                        this.place_waiting(true, window, cx);
                        // So are the links a rename changed while it was being read,
                        // and then the place that was asked for is gone to.
                        this.relink_loaded(window, cx);
                        this.take_jump(window, cx);
                    }
                    Err(error) => {
                        this.focus_on_load = false;
                        this.caret_on_load = None;
                        this.sheet = SheetState::Problem(if fetched {
                            super::cloud::not_fetched(&error)
                        } else {
                            sentence(&error)
                        });
                        this.place_waiting(false, window, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Puts new text in the editor without moving the caret or the page, as far as the
    /// new text allows.
    pub(super) fn replace_text(
        &mut self,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The words that an address was being typed for may not be there now.
        if self.is_asking_for_address() {
            self.leave_address(true, window, cx);
        }
        self.editor.update(cx, |editor, cx| {
            let selection = editor.selected_range();
            let scroll = editor.scroll_y_f64();
            let clamp = |offset: usize| {
                let mut offset = offset.min(text.len());
                while !text.is_char_boundary(offset) {
                    offset -= 1;
                }
                offset
            };
            let selection = clamp(selection.start)..clamp(selection.end);
            editor.set_value(text, window, cx);
            editor.set_selected_range(selection, cx);
            editor.set_scroll_y_f64(scroll, cx);
        });
        self.restyle(cx);
    }

    // ----- Styling and spelling --------------------------------------------------------

    /// Rebuild styles for structural edits and changes of note, theme or mode.
    pub(super) fn restyle(&mut self, cx: &mut Context<Self>) {
        let text = self.editor.read(cx).value();
        let changed = text != self.text;
        let scan = markdown::scan(&text);
        // The styles are kept in read mode too: the editor stays on show for the moment it
        // takes to make the rendered view, and comes back as it was.
        let styled = self.doc.is_some() && !Self::large_inline(&text, cx);
        let decorations = if styled {
            let palette = Palette::source(cx);
            scan.spans
                .iter()
                .map(|span| TextDecoration::new(span.range.clone(), highlight(span.style, palette)))
                .collect()
        } else {
            Vec::new()
        };
        if styled && Session::global(cx).settings.editor_style() == EditorStyle::Source {
            use gpui_kit::component::input::FoldRange;
            let lines: Vec<_> = text.match_indices('\n').map(|(i, _)| i).collect();
            let line = |byte| lines.partition_point(|&i| i < byte);
            let mut ranges = Vec::new();
            for section in self.sections.of(&text).iter() {
                let start = line(section.heading.start);
                let end = line(section.hides.end);
                if start < end {
                    // The display map leaves both boundary rows visible.
                    // Keep a closing fence, but hide a section’s final text row.
                    ranges.push(FoldRange::new(start, end + 1));
                }
            }
            if scan.front_matter > 2 {
                ranges.push(FoldRange::new(0, scan.front_matter - 1));
            }
            for block in &scan.code_blocks {
                if block.len() > 2 {
                    ranges.push(FoldRange::new(block.start, block.end - 1));
                }
            }
            self.editor.update(cx, |editor, cx| {
                editor.apply_highlighter_fold_candidates(ranges, cx)
            });
        }
        self.styles.set(decorations, cx);
        let decorations = if styled {
            let palette = Palette::source(cx);
            let [_, keyword, function, type_, string] = palette.code_colours;
            colour::colours(&text, &scan, &self.code_colouring)
                .into_iter()
                .map(|(range, colour)| {
                    let colour = match colour {
                        Colour::Keyword => keyword,
                        Colour::Function => function,
                        Colour::Type => type_,
                        Colour::String => string,
                        Colour::Muted => palette.muted,
                    };
                    let style = HighlightStyle {
                        color: Some(colour),
                        ..Default::default()
                    };
                    TextDecoration::new(range, style)
                })
                .collect()
        } else {
            Vec::new()
        };
        self.syntax.set(decorations, cx);
        self.code_colouring.forget_unused();
        *self.code_rows.blocks.borrow_mut() = if styled {
            scan.code_blocks.clone()
        } else {
            Vec::new()
        };
        self.text = text;
        self.scan = Rc::new(scan);
        self.linked.set_scan(self.scan.clone());
        self.fade_source(
            Session::global(cx).settings.editor_style() == EditorStyle::Source,
            cx,
        );
        self.check_spelling(cx);
        self.refresh_read(cx);
        // A note from the Trash on the sheet is drawn again in a new theme.
        self.draw_trashed(cx);
        if changed {
            // What was found in the text may not be where it was.
            self.marks_are_stale(cx);
        } else {
            // The theme or the view changed: the marks are drawn in the new one.
            self.draw_marks(cx);
        }
        cx.notify();
    }

    fn large_inline(text: &str, cx: &App) -> bool {
        text.len() >= super::inline::LARGE_NOTE
            && Session::global(cx).settings.editor_style() == EditorStyle::Inline
    }

    /// Inline paints its own styles and spelling. On ordinary edits only the
    /// changed line needs another lookup. Structural edits use the full path.
    fn restyle_line(&mut self, text: SharedString, cx: &mut Context<Self>) -> Option<()> {
        if self.mode != Mode::Edit
            || !Self::large_inline(&text, cx)
            || !Self::large_inline(&self.text, cx)
            || text == self.text
        {
            return None;
        }
        let doc = self.doc.as_ref()?;
        let at = if text.len() == self.text.len() {
            super::inline::difference(&self.text, &text)?
        } else {
            self.editor.read(cx).cursor()
        };
        let (scan, line) = self.scan.rescan_line(&self.text, &text, at)?;
        if Session::global(cx).settings.spell_check {
            let delta = text.len() as isize - self.text.len() as isize;
            let old_end = line.end.checked_add_signed(-delta)?;
            let first = self.misspelt.partition_point(|r| r.end <= line.start);
            let last = self.misspelt.partition_point(|r| r.start < old_end);
            let body = &text[line.clone()];
            let words = Spelling::check(doc.place.key(), body, &markdown::scan(body), cx);
            for range in &mut self.misspelt[last..] {
                range.start = range.start.saturating_add_signed(delta);
                range.end = range.end.saturating_add_signed(delta);
            }
            self.misspelt.splice(
                first..last,
                words
                    .into_iter()
                    .map(|r| line.start + r.start..line.start + r.end),
            );
        }
        self.text = text;
        self.scan = Rc::new(scan);
        self.linked.set_scan(self.scan.clone());
        self.marks_are_stale(cx);
        cx.notify();
        Some(())
    }

    /// Looks up the misspelt words again: the checker has answered, a word was learned
    /// or ignored, or spell checking was switched.
    pub(super) fn respell(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.check_spelling(cx);
        self.underline(window, cx);
    }

    fn check_spelling(&mut self, cx: &mut Context<Self>) {
        let on = Session::global(cx).settings.spell_check && self.mode == Mode::Edit;
        self.misspelt = match &self.doc {
            Some(doc) if on => Spelling::check(doc.place.key(), &self.text, &self.scan, cx),
            _ => Vec::new(),
        };
        // GPUI Kit keeps what its checker last said about this text, and uses it for the
        // context menu. Giving it the checker again makes it ask again.
        let checker = (on && !Self::large_inline(&self.text, cx))
            .then(|| Rc::new(SystemChecker) as Rc<dyn SpellChecker>);
        self.editor
            .update(cx, |editor, cx| editor.set_spell_checker(checker, cx));
        // Drawn without the window: where the caret is was noted when it last moved.
        self.draw_underlines(cx);
    }

    /// Draws the wavy lines, leaving out the word still being typed.
    pub(super) fn underline(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.slash_moved(window, cx);
        self.follow_caret(window, cx);
        let editor = self.editor.read(cx);
        let selection = editor.selected_range();
        let typing = selection.is_empty() && editor.focus_handle(cx).is_focused(window);
        self.seen_caret = typing.then_some(selection.start);
        self.draw_underlines(cx);
    }

    fn draw_underlines(&mut self, cx: &mut Context<Self>) {
        if Self::large_inline(&self.text, cx) {
            self.underlines.set(Vec::new(), cx);
            return;
        }
        let colour = Palette::source(cx).misspelling;
        let style = |colour| HighlightStyle {
            underline: Some(UnderlineStyle {
                thickness: px(1.),
                color: Some(colour),
                wavy: true,
            }),
            ..Default::default()
        };
        let decorations = spelling::to_underline(&self.misspelt, self.seen_caret)
            .into_iter()
            .map(|range| {
                // It steps back with the word it is under.
                let colour = if self.steady.is_dimmed(&range) {
                    colour.opacity(DIMMED)
                } else {
                    colour
                };
                TextDecoration::new(range, style(colour))
            })
            .collect();
        self.underlines.set(decorations, cx);
    }

    // ----- Typing ----------------------------------------------------------------------

    pub(super) fn on_editor_event(
        &mut self,
        _: &Entity<EditorState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            // A checkbox click applies and saves the edit immediately.
            // Do not re-index it when the editor delivers the same change.
            InputEvent::Change => {
                if self.editor.read(cx).value() != self.text {
                    let was = self.text.clone();
                    self.text_changed(window, cx);
                    self.slash_typed(window, cx);
                    self.replace_finished(&was, window, cx);
                }
            }
            // Leaving the note saves it at once, and the title has settled.
            InputEvent::Blur => {
                self.underline(window, cx);
                self.save(window, cx);
            }
            InputEvent::Focus => self.underline(window, cx),
            InputEvent::PressEnter { .. } => {}
        }
    }

    /// The note's text has been edited, by typing or by a click on a checkbox in the read
    /// view: it is unsaved, its styles are stale, and it is saved after a pause.
    pub(super) fn text_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.editor.read(cx).value();
        let Some(doc) = self.doc.as_mut() else {
            return;
        };
        doc.revision += 1;
        doc.dirty = true;
        // The file name follows the title only once the title is edited here.
        doc.retitled = note::title(&text) != doc.title;
        let revision = doc.revision;
        if self.restyle_line(text, cx).is_none() {
            self.restyle(cx);
        }
        self.underline(window, cx);
        self.save_after(AUTOSAVE, revision, window, cx);
    }

    /// The editor drew again. If the caret moved, the word it left may now be underlined
    /// and the title it left may now name the file.
    pub(super) fn on_editor_moved(
        &mut self,
        _: Entity<EditorState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.follow_caret(window, cx);
        let editor = self.editor.read(cx);
        let selection = editor.selected_range();
        let typing = selection.is_empty() && editor.focus_handle(cx).is_focused(window);
        if typing.then_some(selection.start) == self.seen_caret {
            return;
        }
        if Session::global(cx).settings.source.status
            && Session::global(cx).settings.editor_style() == EditorStyle::Source
        {
            cx.notify();
        }
        self.underline(window, cx);
        if self.doc.as_ref().is_some_and(|doc| doc.retitled) {
            self.settle_title(false, window, cx);
        }
    }

    // ----- Saving ----------------------------------------------------------------------

    fn save_after(
        &mut self,
        pause: Duration,
        revision: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(pause).await;
            let _ = this.update_in(cx, |this, window, cx| {
                // Typing went on: a later timer will save.
                if this
                    .doc
                    .as_ref()
                    .is_some_and(|doc| doc.revision == revision && doc.dirty)
                {
                    this.save(window, cx);
                }
            });
        })
        .detach();
    }

    /// Saves the open note if it has unsaved edits, off the main thread. If a job for the
    /// note is running, the save follows it.
    pub(super) fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.outside.is_some() {
            self.save_file(window, cx);
            return;
        }
        let text = self.editor.read(cx).value();
        let Some(doc) = self.doc.as_mut() else {
            return;
        };
        if doc.busy {
            // `after_job` looks at `dirty` when the running job ends.
            return;
        }
        if !doc.dirty {
            self.settle_title(false, window, cx);
            return;
        }
        let contents = text::encode(&text, doc.format);
        if doc.unwritten && contents == doc.on_disk {
            // What was typed has been taken out again: there is still nothing to write.
            doc.dirty = false;
            return;
        }
        doc.busy = true;
        let rel = doc.place.key().to_path_buf();
        let revision = doc.revision;
        let disk = doc.disk.clone();
        let root = self.root.clone();
        let written = contents.clone();
        let history = versions::of(&root, cx);
        let kept = history.clone();
        // Put back if the save fails, so that the next one is told apart as well.
        let apart = doc.apart.take();
        let again = apart.clone();
        let job = cx.background_spawn(async move {
            document::save_keeping(&root, &disk, &written, apart, &history)
        });
        cx.spawn_in(window, async move |this, cx| {
            let saved = job.await;
            let _ = this.update_in(cx, |this, window, cx| {
                // The workspace moved on to another note; putting this one away saved it.
                let Some(doc) = this.doc.as_mut().filter(|doc| doc.place.key() == rel) else {
                    return;
                };
                doc.busy = false;
                match saved {
                    Ok(Saved::Written) => {
                        doc.on_disk = contents;
                        doc.written = true;
                        let first = std::mem::take(&mut doc.unwritten);
                        if doc.revision == revision {
                            doc.dirty = false;
                        }
                        // Whatever stopped an earlier save has gone.
                        let before = this.callouts.len();
                        this.callouts.retain(|callout| !callout.until_saved);
                        if this.callouts.len() != before {
                            cx.notify();
                        }
                        this.say_history_failed(&kept, cx);
                        if first {
                            // It is a note like any other from now on.
                            this.remember_open(cx);
                            cx.notify();
                        }
                        this.after_job(window, cx);
                    }
                    Ok(Saved::Changed { on_disk }) => this.conflict(on_disk, window, cx),
                    Err(error) => {
                        // The text is still in the editor and still marked unsaved; the
                        // next edit tries again.
                        if doc.apart.is_none() {
                            doc.apart = again;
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

    /// A job for the open note has ended: do what was waiting for it.
    pub(super) fn after_job(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.doc.as_mut() else {
            return;
        };
        if std::mem::take(&mut doc.check_disk) {
            self.check_disk(window, cx);
        } else if doc.dirty {
            let revision = doc.revision;
            self.save_after(AUTOSAVE, revision, window, cx);
        } else {
            self.settle_title(false, window, cx);
        }
    }

    /// Renames the note's file to follow its title, once the title has settled: the caret
    /// has left the title line, the note has lost the focus, or there has been a pause.
    fn settle_title(&mut self, paused: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.doc.as_ref() else {
            return;
        };
        // After the save, so that the renamed file holds the title that named it.
        if doc.busy || doc.dirty {
            return;
        }
        let Some(title) = doc.title_to_follow(self.places(), &self.text) else {
            return;
        };
        if !paused {
            let editor = self.editor.read(cx);
            let caret = editor.cursor();
            let on_title = note::title_line(&self.text)
                .is_some_and(|line| line.start <= caret && caret <= line.end);
            if on_title && editor.focus_handle(cx).is_focused(window) {
                let revision = doc.revision;
                cx.spawn_in(window, async move |this, cx| {
                    cx.background_executor().timer(TITLE_PAUSE).await;
                    let _ = this.update_in(cx, |this, window, cx| {
                        if this
                            .doc
                            .as_ref()
                            .is_some_and(|doc| doc.revision == revision)
                        {
                            this.settle_title(true, window, cx);
                        }
                    });
                })
                .detach();
                return;
            }
        }

        let Some(doc) = self.doc.as_mut() else {
            return;
        };
        doc.busy = true;
        let rel = doc.place.key().to_path_buf();
        let disk = doc.disk.clone();
        let root = self.root.clone();
        let wanted = title.clone();
        let history = versions::of(&root, cx);
        let job = cx.background_spawn(async move {
            history::writing(&history, By::You, || {
                document::rename(&root, &disk, &wanted)
            })
        });
        cx.spawn_in(window, async move |this, cx| {
            let renamed = job.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let Some(doc) = this.doc.as_mut().filter(|doc| doc.place.key() == rel) else {
                    return;
                };
                doc.busy = false;
                // Whatever happened, this title has been dealt with.
                doc.title = Some(title);
                doc.retitled = note::title(&this.text) != doc.title;
                match renamed {
                    Ok(Some(renamed)) => {
                        this.moved_to(renamed.clone(), cx);
                        // Links to the old name now name the new one.
                        let moved = Moved::Note {
                            from: rel.clone(),
                            to: renamed,
                        };
                        this.relink(moved, window, cx);
                    }
                    Ok(None) => {}
                    Err(error) => {
                        if let Some(doc) = this.doc.as_mut() {
                            doc.retitled = false;
                        }
                        this.report(&error, cx);
                    }
                }
                this.after_job(window, cx);
            });
        })
        .detach();
    }

    /// The open note has a new path inside the notes folder.
    pub(super) fn moved_to(&mut self, rel: PathBuf, cx: &mut Context<Self>) {
        let Some(doc) = self.doc.as_mut() else {
            return;
        };
        let from = doc.place.key().to_path_buf();
        doc.place = Place::Note(rel.clone());
        Spelling::renamed(&from, &rel, cx);
        Spelling::set_current(Some(&rel), cx);
        // A callout that offers this note goes on offering it.
        for offer in self
            .callouts
            .iter_mut()
            .flat_map(|callout| callout.offers.iter_mut())
        {
            offer.note_moved(&from, &rel);
        }
        if self.alone {
            crate::note_window::renamed(&from, &rel, cx);
        }
        self.linked.set_note(Some(rel.clone()));
        self.open = Some(rel);
        // The note the next launch would open on has this name now.
        self.remember_open(cx);
        cx.notify();
    }

    // ----- Changes from outside --------------------------------------------------------

    /// The open note's file may have changed, or gone. Reads it and decides (the plan,
    /// section 3.6).
    pub(super) fn check_disk(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.outside.is_some() {
            self.check_file(window, cx);
            return;
        }
        let Some(doc) = self.doc.as_mut() else {
            // Still being read for the first time: that reading is as fresh as this.
            return;
        };
        if doc.busy {
            doc.check_disk = true;
            return;
        }
        let rel = doc.place.key().to_path_buf();
        let path = self.root.join(&rel);
        let read = cx.background_spawn(async move { library::read_note(&path) });
        cx.spawn_in(window, async move |this, cx| {
            let contents = read.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let Some(doc) = this.doc.as_mut().filter(|doc| doc.place.key() == rel) else {
                    return;
                };
                if doc.busy {
                    // A save began while the file was being read; look again after it.
                    doc.check_disk = true;
                    return;
                }
                match contents {
                    Ok(contents) => this.disk_holds(contents, window, cx),
                    Err(Error::Io { source, .. }) if source.kind() == ErrorKind::NotFound => {
                        // Renamed, moved or deleted from outside. Unsaved edits are saved
                        // where the note was; otherwise there is nothing left to show.
                        if doc.dirty {
                            this.save(window, cx);
                        } else if !doc.unwritten {
                            this.doc = None;
                            this.close_note(window, cx);
                        }
                    }
                    Err(error) => this.report(&error, cx),
                }
            });
        })
        .detach();
    }

    /// The file holds `contents`, and no job for the note is running.
    fn disk_holds(&mut self, contents: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.doc.as_mut() else {
            return;
        };
        let first = std::mem::take(&mut doc.unwritten);
        if contents == doc.on_disk {
            // The app's own save, seen by the watcher.
            return;
        }
        let (rel, was, now) = (
            doc.place.key().to_path_buf(),
            doc.on_disk.clone(),
            contents.clone(),
        );
        // A note that had no file until now has nothing earlier to keep.
        if !first {
            let history = versions::of(&self.root, cx);
            cx.background_spawn(async move {
                history.found_changed(&rel, &was, &now, SystemTime::now(), true);
            })
            .detach();
        }
        if !doc.dirty {
            // Unchanged in the app: take the new version in place.
            let (text, format) = text::decode(&contents);
            doc.disk.read_again(contents.clone());
            doc.on_disk = contents;
            doc.format = format;
            doc.title = note::title(&text);
            doc.retitled = false;
            self.replace_text(text, window, cx);
            return;
        }
        if contents == text::encode(&self.text, doc.format) {
            // Changed to exactly what is in the editor.
            doc.disk.read_again(contents.clone());
            doc.on_disk = contents;
            doc.dirty = false;
            return;
        }
        self.conflict(contents, window, cx);
    }

    /// The file changed on disk while the note had unsaved edits. Both versions are kept:
    /// the app's goes into a copy beside the note, then the note shows the disk's.
    fn conflict(&mut self, on_disk: String, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.editor.read(cx).value();
        let Some(doc) = self.doc.as_mut() else {
            return;
        };
        doc.busy = true;
        let rel = doc.place.key().to_path_buf();
        let revision = doc.revision;
        let mine = text::encode(&text, doc.format);
        let root = self.root.clone();
        let from = rel.clone();
        let job = cx
            .background_spawn(async move { vault::save_conflict_copy(&root, &from, &mine, now()) });
        cx.spawn_in(window, async move |this, cx| {
            let copied = job.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let Some(doc) = this.doc.as_mut().filter(|doc| doc.place.key() == rel) else {
                    return;
                };
                doc.busy = false;
                let copy = match copied {
                    Ok(copy) => copy,
                    Err(error) => {
                        // The app's version is still in the editor, unsaved. The next
                        // save meets the same conflict and tries the copy again.
                        this.report(&error, cx);
                        return;
                    }
                };
                if doc.revision != revision {
                    // More was typed while the copy was written; keep that too.
                    this.conflict(on_disk, window, cx);
                    return;
                }
                let (text, format) = text::decode(&on_disk);
                doc.disk.read_again(on_disk.clone());
                doc.on_disk = on_disk;
                doc.format = format;
                doc.dirty = false;
                doc.title = note::title(&text);
                doc.retitled = false;
                let name = copy
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().into_owned())
                    .unwrap_or_default();
                this.call_out(
                    Status::Warning,
                    lang::editing::this_note_was_changed_outside_russ(),
                    lang::editing::it_now_shows_that_version_yours(&name),
                    Offer::conflict(copy),
                    cx,
                );
                this.replace_text(text, window, cx);
                this.after_job(window, cx);
            });
        })
        .detach();
    }

    // ----- Moving on -------------------------------------------------------------------

    /// Lets go of the open note: saves it if it has unsaved edits and renames it if its
    /// title was edited, off the main thread. Returns the job, if there is one, with what
    /// became of the note.
    pub(super) fn put_away_job(
        &mut self,
        cx: &mut App,
    ) -> Option<Task<Option<(PathBuf, PutAway)>>> {
        // A file from elsewhere is put away by `put_away_file`.
        if self.outside.is_some() {
            return None;
        }
        let doc = self.doc.take()?;
        Spelling::set_current(None, cx);
        let text = self.editor.read(cx).value();
        let contents = doc
            .dirty
            .then(|| text::encode(&text, doc.format))
            .filter(|contents| !doc.unwritten || *contents != doc.on_disk);
        let title = doc.title_to_follow(self.places(), &text);
        if contents.is_none() && title.is_none() && !doc.written {
            return None;
        }
        let root = self.root.clone();
        let history = versions::of(&root, cx);
        // Listed, so that a capture for this note, or the note being opened again, waits
        // for this to finish and is not met as a change from outside.
        let write = InFlight::begin(root.join(doc.place.key()), cx);
        Some(cx.background_spawn(async move {
            let _write = write;
            let done = history::writing(&history, By::You, || {
                if let Some(apart) = &doc.apart
                    && contents.is_some()
                {
                    // What was there before it, so that the two are told apart. If this
                    // meets a change from outside, so does what follows, which keeps both.
                    document::save(&root, &doc.disk, &apart.before)?;
                }
                let by = doc.apart.as_ref().map_or(By::You, |apart| apart.by.clone());
                history::writing(&history, by, || {
                    document::put_away(
                        &root,
                        &doc.disk,
                        contents.as_deref(),
                        title.as_deref(),
                        now(),
                    )
                })
            });
            if done.as_ref().is_ok_and(|done| done.conflict_copy.is_none()) {
                // The user is leaving it: what it holds now is there to go back to, even
                // if something else changes the file while the app is closed.
                let kept = document::holding(&doc.disk, |disk| {
                    history.keep(&disk.rel, &disk.contents, None)
                });
                if let Err(error) = kept {
                    eprintln!("russmd: {error}");
                }
            }
            match done {
                Ok(done) => Some((doc.place.key().to_path_buf(), done)),
                Err(error) => {
                    eprintln!("russmd: {error}");
                    None
                }
            }
        }))
    }

    /// Puts the open note away and waits for nothing. For the app quitting and the
    /// window closing, which have nowhere to show a callout.
    pub(super) fn put_away(&mut self, cx: &mut App) -> Option<Task<()>> {
        if self.outside.is_some() {
            let job = self.put_away_file(cx)?;
            return Some(cx.background_spawn(async move {
                job.await;
            }));
        }
        let job = self.put_away_job(cx)?;
        let library = self.library.clone();
        let alone = self.alone;
        let index = self.indexed.then(|| self.index.clone());
        let data_dir = Session::global(cx).data_dir.clone();
        let history = versions::of(&library.root, cx);
        Some(cx.background_spawn(async move {
            // If the note was renamed on its way out, the links to it are changed
            // here: there is no window left to do it from.
            if let Some((rel, done)) = job.await
                && let Some(renamed) = done.renamed
            {
                history::writing(&history, By::Links, || {
                    super::linking::relink_at_exit(&library, index.as_deref(), &rel, &renamed);
                });
                crate::pins::note_moved_at_exit(&data_dir, &library.root, &rel, &renamed);
                crate::folds::moved_at_exit(&data_dir, &library.root, &rel, &renamed);
                // The note the next launch may open on has its new name.
                let last = russmd_core::resume::LastNote {
                    folder: library.root.clone(),
                    note: renamed,
                };
                if !alone && let Err(error) = last.save(&data_dir) {
                    eprintln!("russmd: {error}");
                }
            }
        }))
    }

    /// Puts the open note away as the workspace moves to another, and says so above the
    /// next note if the file had changed on disk and a copy was kept.
    /// What comes back is the note's new path, if it was renamed.
    pub(super) fn put_away_quietly(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Task<Option<PathBuf>> {
        let Some(job) = self.put_away_job(cx) else {
            return Task::ready(None);
        };
        cx.spawn_in(window, async move |this, cx| {
            let (rel, done) = job.await?;
            let renamed = done.renamed.clone();
            let _ = this.update_in(cx, |this, window, cx| {
                if let Some(renamed) = done.renamed {
                    Spelling::renamed(&rel, &renamed, cx);
                    let moved = Moved::Note {
                        from: rel.clone(),
                        to: renamed,
                    };
                    this.relink(moved, window, cx);
                }
                if let Some(copy) = done.conflict_copy {
                    this.say_kept(&rel, &copy, cx);
                }
            });
            renamed
        })
    }

    /// A note that was put away had changed on the disk: where the app's version is.
    pub(super) fn say_kept(&mut self, rel: &Path, copy: &Path, cx: &mut Context<Self>) {
        let (name, kept) = (super::filing::stem_of(rel), super::filing::stem_of(copy));
        self.call_out(
            Status::Warning,
            lang::editing::was_changed_outside_russ_md_while(&name),
            lang::editing::that_version_is_in_the_note(&kept),
            Offer::conflict(copy.to_path_buf()),
            cx,
        );
    }

    /// Says, once in a run, that earlier versions are not being kept. The notes themselves
    /// were saved.
    pub(super) fn say_history_failed(&mut self, history: &History, cx: &mut Context<Self>) {
        let Some(error) = history.trouble() else {
            return;
        };
        if std::mem::replace(&mut self.history_failed, true) {
            return;
        }
        self.call_out(
            Status::Warning,
            lang::editing::earlier_versions_could_not_be_kept(),
            lang::editing::the_note_itself_was_saved(document::sentence(&error)),
            None,
            cx,
        );
    }

    /// Says above the note that something could not be done.
    pub(super) fn report(&mut self, error: &Error, cx: &mut Context<Self>) {
        eprintln!("russmd: {error}");
        let (title, text) = failure(error);
        self.call_out(Status::Error, title, text, None, cx);
    }

    /// Shows a callout above the note. Saying the same thing again replaces the first
    /// telling, so a save that keeps failing does not fill the sheet.
    pub(super) fn call_out(
        &mut self,
        status: Status,
        title: impl Into<SharedString>,
        text: impl Into<SharedString>,
        offers: impl IntoIterator<Item = Offer>,
        cx: &mut Context<Self>,
    ) {
        let title = title.into();
        self.callouts
            .retain(|callout| callout.status != status || callout.title != title);
        if self.callouts.len() >= callout::MOST {
            self.callouts.remove(0);
        }
        self.last_callout += 1;
        self.callouts.push(Callout {
            id: self.last_callout,
            status,
            title,
            text: text.into(),
            offers: offers.into_iter().collect(),
            until_saved: false,
            hotkey: None,
        });
        cx.notify();
    }

    // ----- Actions ---------------------------------------------------------------------

    pub(super) fn dismiss_callout(
        &mut self,
        action: &DismissCallout,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.callouts.retain(|callout| callout.id != action.id);
        cx.notify();
    }

    /// One callout of each kind, to look at them beside the design.
    #[cfg(feature = "driver")]
    pub(super) fn show_sample_callouts(
        &mut self,
        _: &crate::actions::ShowSampleCallouts,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let samples = [
            (
                Status::Info,
                "This note is also open in another window",
                "Changes made there appear here as they are saved.",
                false,
            ),
            (
                Status::Success,
                "“Project kickoff” has finished downloading",
                "",
                false,
            ),
            (
                Status::Warning,
                "This note was changed outside Russ.MD while you were editing it",
                "It now shows that version. Yours is kept beside it as “Call with Sam \
                 (conflict 2026-12-19 14.53)”.",
                true,
            ),
            (
                Status::Error,
                "Could not save “Call with Sam.md”",
                "Permission denied (os error 13). It is at \
                 /Users/someone/Notes/Inbox/Call with Sam.md.",
                false,
            ),
        ];
        // All four at once, which is more than the app itself ever shows.
        self.callouts = samples
            .into_iter()
            .zip(1..)
            .map(|((status, title, text, offers), id)| Callout {
                id,
                status,
                title: title.into(),
                text: text.into(),
                offers: offers
                    .then(|| Offer::conflict(PathBuf::from("Inbox/Call with Sam.md")))
                    .into_iter()
                    .flatten()
                    .collect(),
                until_saved: false,
                hotkey: None,
            })
            .collect();
        self.last_callout = 4;
        cx.notify();
    }

    pub(super) fn toggle_edit_read(
        &mut self,
        _: &ToggleEditRead,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.leave_comparison(window, cx);
        self.set_mode(
            match self.mode {
                Mode::Edit => Mode::Read,
                Mode::Read => Mode::Edit,
            },
            window,
            cx,
        );
    }

    pub(super) fn set_note_mode(
        &mut self,
        action: &SetNoteMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.leave_comparison(window, cx);
        if matches!(
            self.sheet,
            super::SheetState::Trashed
                | super::SheetState::Todo
                | super::SheetState::Days
                | super::SheetState::Board
                | super::SheetState::Explore
                | super::SheetState::Links
        ) {
            return;
        }
        let previous = self.active_segment(cx);
        let Some(style) = action.editor else {
            self.set_mode(Mode::Read, window, cx);
            return;
        };
        if Session::global(cx).settings.editor_style() != style {
            if self.mode == Mode::Edit {
                if style == EditorStyle::Source {
                    if let Some(anchor) = self.inline.read(cx).top() {
                        self.show_source_place(anchor, 0, window, cx);
                    }
                } else if let Some(anchor) = self.source_top(cx) {
                    self.inline
                        .update(cx, |inline, cx| inline.scroll_to(anchor, cx));
                }
            }
            if style == EditorStyle::Source {
                self.inline.update(cx, |inline, _| inline.leave());
                self.mode_anchor = None;
                self.read_scroll = None;
            }
            Session::change(cx, |session| session.settings.set_editor_style(style));
            if self.mode == Mode::Edit {
                if style == EditorStyle::Source || self.text.len() >= super::inline::LARGE_NOTE {
                    self.restyle(cx);
                }
                self.previous_segment = previous;
                self.mode_turn += 1;
                self.mode_fade = None;
                cx.notify();
            }
        }
        self.set_mode(Mode::Edit, window, cx);
        // Clicking the switch can leave focus on the workspace, even when
        // the two editors share a buffer. Typing must reach the chosen editor.
        if matches!(self.sheet, super::SheetState::Note) {
            self.editor
                .update(cx, |editor, cx| editor.focus(window, cx));
        }
    }

    pub(super) fn set_mode(&mut self, mode: Mode, window: &mut Window, cx: &mut Context<Self>) {
        if self.mode == mode {
            return;
        }
        self.settle_address(window, cx);
        // Carry the visible block across modes without moving the insertion point.
        if Session::global(cx).settings.editor_style() == EditorStyle::Inline {
            match mode {
                Mode::Read if self.read_show == super::reading::Show::Editor => {
                    self.mode_anchor = self.inline.read(cx).top();
                    self.inline.update(cx, |inline, _| inline.leave());
                    self.read_scroll = None;
                }
                Mode::Edit if self.read_show == super::reading::Show::Reader => {
                    self.mode_anchor = None;
                    self.read_scroll = None;
                    if let Some(anchor) = self.read_top(cx) {
                        self.inline
                            .update(cx, |inline, cx| inline.scroll_to(anchor, cx));
                    }
                }
                _ => {}
            }
        } else if mode == Mode::Read {
            self.mode_anchor = self.source_top(cx);
            self.read_scroll = None;
        } else if self.read_show == super::reading::Show::Reader
            && let Some(anchor) = self.read_top(cx)
        {
            self.show_source_place(anchor, 0, window, cx);
        }
        self.previous_segment = self.active_segment(cx);
        self.mode = mode;
        self.mode_turn += 1;
        self.tick = None;
        // The editor stays on show until the rendered note is ready.
        let showed = std::mem::replace(&mut self.read_show, super::reading::Show::Editor);
        // The note cross-fades from the view that was on show to the other (the design
        // document, section 9): now, if the editor is what comes, and when the rendered
        // note is ready if that is.
        self.mode_turning = mode == Mode::Read;
        if mode == Mode::Edit && showed == super::reading::Show::Reader {
            self.fade_from(showed, cx);
        } else {
            self.mode_fade = None;
        }
        self.put_away_diagram(window, cx);
        // The keyboard follows the view. Only one of the two is on the sheet at a time, and
        // a key pressed with neither in focus would not reach the workspace's bindings.
        match mode {
            Mode::Read => {
                if self.editor.focus_handle(cx).is_focused(window) {
                    self.focus.focus(window, cx);
                }
                self.save(window, cx);
            }
            Mode::Edit => {
                let reading = self.reader.read(cx).focus_handle().is_focused(window);
                if self.doc.is_some() && (reading || self.focus.is_focused(window)) {
                    self.editor
                        .update(cx, |editor, cx| editor.focus(window, cx));
                }
            }
        }
        self.restyle(cx);
        self.underline(window, cx);
    }

    pub(super) fn ignore_spelling(
        &mut self,
        _: &IgnoreSpelling,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.doc.as_ref() else {
            return;
        };
        if let Some(misspelling) = self.editor.read(cx).context_menu_misspelling(cx) {
            Spelling::ignore(doc.place.key(), &misspelling.word, cx);
        } else if let Some(word) = self.misspelt_at(self.editor.read(cx).cursor()) {
            // The inline style has no menu of the editor's: the word is the caret's.
            let word = word.to_owned();
            Spelling::ignore(doc.place.key(), &word, cx);
        }
    }

    /// The misspelt word at `offset` of the note, if one is there.
    fn misspelt_at(&self, offset: usize) -> Option<&str> {
        self.misspelt
            .iter()
            .find(|range| range.start <= offset && offset <= range.end)
            .and_then(|range| self.text.get(range.clone()))
    }

    /// The inline style's context menu for a click at `offset` of the note: the same
    /// entries as the source view's. The caret has been put at the click, which is where
    /// the editor looks for the word to correct when it has no menu of its own open.
    pub(super) fn inline_menu(&self, offset: usize, on_picture: bool, cx: &App) -> Vec<Entry> {
        let mut entries = Vec::new();
        if on_picture {
            entries.push(Entry::item(
                lang::editing::edit_description(),
                DescribeImage,
            ));
            entries.push(Entry::item(
                lang::editing::edit_markdown(),
                EditImageMarkdown,
            ));
            entries.push(Entry::Separator);
        } else if let Some(word) = self.misspelt_at(offset) {
            let guesses = crate::spelling::guesses(word);
            if guesses.is_empty() {
                entries.push(Entry::disabled(
                    lang::common::no_guesses_found(),
                    IgnoreSpelling,
                ));
            }
            for guess in guesses {
                entries.push(Entry::item(
                    guess.clone(),
                    gpui_kit::component::input::CorrectSpelling { replacement: guess },
                ));
            }
            entries.push(Entry::Separator);
            entries.push(Entry::item(
                lang::common::learn_spelling(),
                gpui_kit::component::input::LearnSpelling,
            ));
            entries.push(Entry::item(lang::common::ignore_spelling(), IgnoreSpelling));
            entries.push(Entry::Separator);
        }
        // The rest is the source view's menu, which finds no misspelt word of its own.
        entries.extend(self.editor_menu(cx).into_iter().skip_while(|entry| {
            self.editor.read(cx).context_menu_misspelling(cx).is_some()
                && !matches!(entry, Entry::Item { label, .. } if label.as_ref() == "Cut")
        }));
        entries
    }

    /// Ticks or clears the task whose `[ ]` is at `marker` of the note: a click on its
    /// box in the inline style. One character changes, and the note is saved.
    pub(super) fn tick_in_place(
        &mut self,
        marker: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = self.editor.read(cx).value();
        let Some(flip) = russmd_core::reading::flip_task(&text, marker) else {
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
        self.editor.update(cx, |editor, cx| {
            let selection = editor.selected_range();
            editor.set_selected_range(flip.range.clone(), cx);
            // Recorded in the editor's history, so it can be undone.
            editor.replace(flip.with, window, cx);
            editor.set_selected_range(selection, cx);
        });
        self.text_changed(window, cx);
        self.save(window, cx);
    }

    /// The editor's context menu: what can be done about a misspelt word, then the usual
    /// editing items.
    pub(super) fn editor_menu(&self, cx: &App) -> Vec<Entry> {
        let editor = self.editor.read(cx);
        let mut entries = Vec::new();
        if self.mode == Mode::Edit
            && let Some(misspelling) = editor.context_menu_misspelling(cx)
        {
            if misspelling.guesses.is_empty() {
                entries.push(Entry::disabled(
                    lang::common::no_guesses_found(),
                    IgnoreSpelling,
                ));
            }
            for guess in &misspelling.guesses {
                entries.push(Entry::item(
                    guess.clone(),
                    gpui_kit::component::input::CorrectSpelling {
                        replacement: guess.clone(),
                    },
                ));
            }
            entries.push(Entry::Separator);
            entries.push(Entry::item(
                lang::common::learn_spelling(),
                gpui_kit::component::input::LearnSpelling,
            ));
            entries.push(Entry::item(lang::common::ignore_spelling(), IgnoreSpelling));
            entries.push(Entry::Separator);
        }
        let selected = !editor.selected_range().is_empty();
        let editable = self.mode == Mode::Edit;
        // In a table, its commands come first (the plan, section 3.16).
        if editable
            && russmd_core::table::is_in_table(&editor.value(), editor.selected_range().start)
        {
            entries.push(Entry::submenu(lang::common::table(), table_entries()));
            entries.push(Entry::Separator);
        }
        let item =
            |label: &'static str, enabled: bool, action: Box<dyn gpui_kit::Action>| Entry::Item {
                label: label.into(),
                action,
                disabled: !enabled,
                ticked: false,
            };
        entries.push(item(
            lang::common::cut(),
            editable && selected,
            Box::new(Cut),
        ));
        entries.push(item(lang::common::copy(), selected, Box::new(Copy)));
        entries.push(item(lang::common::paste(), editable, Box::new(Paste)));
        entries.push(item(
            lang::common::paste_with_formatting(),
            editable,
            Box::new(PasteWithFormatting),
        ));
        entries.push(Entry::Separator);
        entries.push(item(lang::common::select_all(), true, Box::new(SelectAll)));
        if self.can_move_selected(cx) {
            entries.push(Entry::Separator);
            entries.push(Entry::item(
                lang::moving_text::move_to_new_note(),
                MoveToNewNote,
            ));
        }
        entries
    }
}

/// The Table submenu of the note's context menu: the Format menu's, item for item.
fn table_entries() -> Vec<Entry> {
    use crate::actions::{
        AlignTableColumnCentre, AlignTableColumnLeft, AlignTableColumnRight, DeleteTableColumn,
        DeleteTableRow, InsertTableColumnLeft, InsertTableColumnRight, InsertTableRowAbove,
        InsertTableRowBelow, MoveTableColumnLeft, MoveTableColumnRight, MoveTableRowDown,
        MoveTableRowUp, TidyTable,
    };
    vec![
        Entry::item(lang::common::insert_row_above(), InsertTableRowAbove),
        Entry::item(lang::common::insert_row_below(), InsertTableRowBelow),
        Entry::item(lang::common::insert_column_left(), InsertTableColumnLeft),
        Entry::item(lang::common::insert_column_right(), InsertTableColumnRight),
        Entry::Separator,
        Entry::item(lang::common::delete_row(), DeleteTableRow),
        Entry::item(lang::common::delete_column(), DeleteTableColumn),
        Entry::Separator,
        Entry::item(lang::common::move_row_up(), MoveTableRowUp),
        Entry::item(lang::common::move_row_down(), MoveTableRowDown),
        Entry::item(lang::common::move_column_left(), MoveTableColumnLeft),
        Entry::item(lang::common::move_column_right(), MoveTableColumnRight),
        Entry::Separator,
        Entry::item(lang::common::align_left(), AlignTableColumnLeft),
        Entry::item(lang::common::align_centre(), AlignTableColumnCentre),
        Entry::item(lang::common::align_right(), AlignTableColumnRight),
        Entry::Separator,
        Entry::item(lang::common::tidy_table(), TidyTable),
    ]
}

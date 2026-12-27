//! Finding a place in the note in front: the find bar (`⌘F`), and going to the line a
//! search result is on or the heading a link names (the plan, section 3.7).
//!
//! Both end in the same thing: places in the note's text that are marked, one of them
//! the current one, shown in whichever view is on the sheet. In the edit view the marks
//! are painted behind the text and the caret goes to the current one, which scrolls it
//! into view. In the read view the same places are found in the rendered text and
//! painted there, and the view scrolls to the current one. The colours are the two the
//! design gives find-in-note matches (section 8): a wash of the accent, and the accent
//! at 35% for the current match.

use russmd_core::lang;
use std::ops::Range;
use std::path::PathBuf;

use gpui_kit::{
    Action, AppContext, Context, Entity, Focusable, InteractiveElement, IntoElement, ParentElement,
    Role, StatefulInteractiveElement, Styled, Subscription, Window,
    base::text::{RangeHighlight, RenderedText},
    component::input::{
        Escape, Input, InputEvent, InputState, RangeDecoration, RangeDecorationStyle,
    },
    div, px,
};
use russmd_core::links;

use super::{Mode, SheetState, Workspace, icon};
use crate::actions::{
    CloseFind, FindInNote, FindNext, FindPrevious, ReplaceAllMatches, ReplaceInNote, ReplaceMatch,
    ToggleEditRead,
};
use crate::assets::Icon;
use crate::settings_window::button as button_of_words;
use crate::theme::Palette;
use crate::tip;

/// The key context of the find bar, and of the field in it, where `⇧↩` goes back.
pub const FIND_CONTEXT: &str = "FindBar";
pub const FIND_FIELD_KEYS: &str = "FindBar > Input";

/// Where to go in a note once it is on the sheet.
#[derive(Clone, Debug)]
pub(super) enum Jump {
    /// The heading that says this.
    Heading(String),
    /// A line, counted from 1, and the match on it in bytes from the start of the line.
    Line { line: usize, column: Range<usize> },
    /// Where it shows this file, by the file's path inside the notes folder.
    File(PathBuf),
}

/// The find bar.
pub(super) struct Find {
    input: Entity<InputState>,
    /// Where the text was found, as byte ranges of the note's text.
    matches: Vec<Range<usize>>,
    current: Option<usize>,
    /// The field for what goes in the place of a match, when that is asked for.
    replace: Option<Replace>,
    /// How many were replaced at once, until something else is done.
    replaced: Option<usize>,
    _subscription: Subscription,
}

struct Replace {
    input: Entity<InputState>,
    _subscription: Subscription,
}

/// The range in `text` of a match on a line, or of the start of the line if the match is
/// not where it was.
fn on_line(text: &str, line: usize, column: &Range<usize>) -> Option<Range<usize>> {
    let mut start = 0;
    for _ in 1..line {
        start += text[start..].find('\n')? + 1;
    }
    let end = text[start..].find('\n').map_or(text.len(), |at| start + at);
    let range = start + column.start..start + column.end;
    let fits = range.start <= range.end
        && range.end <= end
        && text.is_char_boundary(range.start)
        && text.is_char_boundary(range.end);
    Some(if fits { range } else { start..start })
}

/// `text` with `new` in the place of each of the `matches`, which are in order.
fn with_replaced(text: &str, matches: &[Range<usize>], new: &str) -> String {
    let mut whole = String::with_capacity(text.len());
    let mut from = 0;
    for range in matches {
        whole.push_str(&text[from..range.start]);
        whole.push_str(new);
        from = range.end;
    }
    whole.push_str(&text[from..]);
    whole
}

impl Workspace {
    // ----- Going to a place ------------------------------------------------------------

    /// Shows `note`, and goes to a place in it once it is on the sheet.
    pub(super) fn go_to_note(
        &mut self,
        note: PathBuf,
        jump: Option<Jump>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.alone && self.open.as_ref() != Some(&note) {
            crate::note_window::in_main(true, cx, move |main, window, cx| {
                main.go_to_note(note, jump, window, cx);
            });
            return;
        }
        // A note with a window of its own is gone to there.
        if !self.alone
            && let Some((other, workspace)) = crate::note_window::of(&note, cx)
        {
            crate::note_window::show(&note, cx);
            cx.defer(move |cx| {
                let _ = other.update(cx, |_, window, cx| {
                    workspace.update(cx, |alone, cx| alone.go_to_note(note, jump, window, cx));
                });
            });
            return;
        }
        self.jump = jump.map(|jump| (note.clone(), jump));
        let on_sheet = self.doc.as_ref().is_some_and(|doc| doc.place.key() == note)
            && matches!(self.sheet, SheetState::Note);
        if on_sheet {
            self.take_jump(window, cx);
        } else {
            self.show_note(note, window, cx);
        }
    }

    /// The note in front has been read, or was in front already: goes to the place that
    /// was asked for, if it is in this note.
    pub(super) fn take_jump(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((note, jump)) = self.jump.take() else {
            return;
        };
        if self.doc.as_ref().is_none_or(|doc| doc.place.key() != note) {
            return;
        }
        self.landed_file = None;
        let found = match &jump {
            Jump::Heading(heading) => links::heading(&self.text, heading).map(|line| (line, false)),
            Jump::Line { line, column } => {
                on_line(&self.text, *line, column).map(|range| (range, true))
            }
            Jump::File(file) => {
                self.landed_file = Some(file.clone());
                links::place_of_file(&self.text, &note, file).map(|range| (range, true))
            }
        };
        let Some((range, mark)) = found else {
            return;
        };
        self.landed = (mark && !range.is_empty()).then(|| range.clone());
        self.open_folds_at(range.start, cx);
        self.editor.update(cx, |editor, cx| {
            // Moving the caret brings it into view.
            editor.set_selected_range(range.start..range.start, cx);
        });
        // The editor drops that when the note has only just been put in it and has not been
        // laid out, so it is asked again once it has: a frame to lay it out, and the next.
        if self.mode == Mode::Edit {
            let at = range.start;
            cx.on_next_frame(window, move |_, window, cx| {
                cx.on_next_frame(window, move |this, _, cx| {
                    let same = this.doc.as_ref().is_some_and(|doc| doc.place.key() == note);
                    this.editor.update(cx, |editor, cx| {
                        if same && editor.selected_range() == (at..at) {
                            editor.set_selected_range(at..at, cx);
                        }
                    });
                });
                cx.notify();
            });
        }
        self.reveal = Some(range);
        self.draw_marks(cx);
    }

    /// Paints the marks in the edit view and the read view: every place the find bar
    /// found, and the current one, or the place a search result led to.
    pub(super) fn draw_marks(&mut self, cx: &mut Context<Self>) {
        self.marks_version += 1;
        // A file has a ring round it wherever it is drawn as itself.
        let ringed = self.landed_file.as_ref().filter(|_| self.find.is_none());
        if self
            .note_folder
            .set_ringed(ringed.map(|file| self.root.join(file)))
        {
            self.reader.update(cx, |_, cx| cx.notify());
            self.inline.update(cx, |_, cx| cx.notify());
        }
        let palette = Palette::global(cx);
        let (wash, strong) = (palette.accent_wash, palette.current_match);
        let fill = |range: &Range<usize>, colour| {
            RangeDecoration::new(range.clone())
                .with_style(RangeDecorationStyle::Fill)
                .with_color(colour)
        };
        let mut decorations = Vec::new();
        if let Some(find) = &self.find {
            for (index, range) in find.matches.iter().enumerate() {
                let colour = if find.current == Some(index) {
                    strong
                } else {
                    wash
                };
                decorations.push(fill(range, colour));
            }
        } else if let Some(range) = &self.landed {
            decorations.push(fill(range, strong));
        }
        self.marks.set(decorations, cx);
        self.draw_read_marks(cx);
        cx.notify();
    }

    /// The places to mark, and which is the current one.
    fn marked(&self) -> (Vec<Range<usize>>, Option<usize>) {
        match &self.find {
            Some(find) => (find.matches.clone(), find.current),
            None => match &self.landed {
                Some(range) => (vec![range.clone()], Some(0)),
                None => (Vec::new(), None),
            },
        }
    }

    /// Paints the marks in the rendered note and scrolls to the place that was asked
    /// for. The view parses its text a moment after it is given it, so this is called
    /// again whenever the view changes, and does nothing until the view shows the text
    /// the marks are for.
    pub(super) fn draw_read_marks(&mut self, cx: &mut Context<Self>) {
        if self.mode != Mode::Read {
            return;
        }
        let rendered = self.reader.read(cx).rendered_text();
        let drawn = self
            .read_marks
            .as_ref()
            .is_some_and(|(text, version)| *text == rendered && *version == self.marks_version);
        if drawn && self.reveal.is_none() {
            return;
        }
        let Some(read) = self.read.as_ref().filter(|read| {
            self.doc
                .as_ref()
                .is_some_and(|doc| doc.place.key() == read.note())
                && read.text() == &self.text
                && read.hidden() == self.folding(&self.text, cx).hidden()
                && rendered.source() == read.source().text()
        }) else {
            return;
        };
        let palette = Palette::global(cx);
        let (wash, strong) = (palette.accent_wash, palette.current_match);
        let in_view = |range: &Range<usize>| {
            rendered.range_for_source(read.source().range_from_note(range.clone()))
        };
        let (marks, current) = self.marked();
        let highlights: Vec<RangeHighlight> = marks
            .iter()
            .enumerate()
            .filter_map(|(index, range)| {
                let colour = if current == Some(index) { strong } else { wash };
                Some(RangeHighlight::new(in_view(range)?, colour))
            })
            .collect();
        // A file may have no words drawn for it, so it is gone to by its block. One that is in
        // sight already stays where it is.
        if self.landed_file.is_some()
            && let Some(range) = self.reveal.take()
            && let Some((mut place, block)) = self.read_place(range.start, cx)
        {
            let list = self.reader.read(cx).list_state();
            let view = list.viewport_bounds();
            let seen = list
                .bounds_for_item(block)
                .is_some_and(|block| block.top() >= view.top() && block.bottom() <= view.bottom());
            if !seen {
                place.offset_in_item = px(0.);
                list.scroll_to(place);
            }
        }
        // A place with nothing drawn from it, such as a heading's marks, is gone to by
        // the line it is on.
        let reveal = self.reveal.take().and_then(|range| {
            in_view(&range).or_else(|| {
                // The place was asked for in the text as it was then. If the text has
                // changed since and no longer reaches it, there is nowhere to go.
                let end = self
                    .text
                    .get(range.start..)?
                    .find('\n')
                    .map_or(self.text.len(), |at| range.start + at);
                in_view(&(range.start..end))
            })
        });
        self.reader.update(cx, |reader, cx| {
            if highlights.is_empty() {
                reader.clear_range_highlights(cx);
            } else if let Err(error) = reader.set_range_highlights(highlights, cx) {
                eprintln!("russmd: marks in the read view: {error:?}");
            }
            if let Some(range) = reveal
                && let Err(error) = reader.reveal_range(range, cx)
            {
                eprintln!("russmd: going to a place in the read view: {error:?}");
            }
        });
        let rendered: RenderedText = self.reader.read(cx).rendered_text();
        self.read_marks = Some((rendered, self.marks_version));
    }

    /// The text changed or another note is on the sheet: what was marked may not be
    /// where it was.
    pub(super) fn marks_are_stale(&mut self, cx: &mut Context<Self>) {
        self.landed = None;
        self.landed_file = None;
        if let Some(find) = &self.find {
            let typed = find.input.read(cx).value();
            let matches = links::occurrences(&self.text, &typed);
            let current = find.current.filter(|_| !matches.is_empty()).map(|current| {
                // The match that was current, or the one that took its place.
                let was = find.matches.get(current).map_or(0, |range| range.start);
                matches
                    .iter()
                    .position(|range| range.start >= was)
                    .unwrap_or(0)
            });
            if let Some(find) = self.find.as_mut() {
                find.matches = matches;
                find.current = current;
            }
        }
        self.draw_marks(cx);
    }

    // ----- The find bar ----------------------------------------------------------------

    pub(super) fn find_in_note(
        &mut self,
        _: &FindInNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.shows_links() {
            // In a page that is being read, or else among the links.
            if !self.find_in_page(window, cx) {
                self.search_links(&crate::actions::SearchLinks, window, cx);
            }
            return;
        }
        if self.doc.is_none() || !matches!(self.sheet, SheetState::Note) {
            return;
        }
        self.leave_comparison(window, cx);
        if let Some(find) = &self.find {
            // Already open: back to the field, with what is in it ready to type over.
            find.input.update(cx, |input, cx| {
                input.select_all(window, cx);
                input.focus(window, cx);
            });
            return;
        }
        // The two bars have the same place on the sheet.
        self.put_away_image_bar(window, cx);
        // As on the Mac: a word or two selected in the note is what is looked for.
        let selected = {
            let editor = self.editor.read(cx);
            let selection = editor.selected_range();
            self.text
                .get(selection)
                .filter(|text| !text.is_empty() && !text.contains('\n') && text.len() <= 80)
                .map(str::to_owned)
                .filter(|_| self.mode == Mode::Edit)
                .unwrap_or_default()
        };
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(lang::find::find_in_note())
                .default_value(selected)
        });
        input.update(cx, |input, cx| {
            input.select_all(window, cx);
            input.focus(window, cx);
        });
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => this.find_typed(window, cx),
                InputEvent::PressEnter { .. } => this.find_step(true, window, cx),
                InputEvent::Focus | InputEvent::Blur => {}
            },
        );
        self.find = Some(Find {
            input,
            matches: Vec::new(),
            current: None,
            replace: None,
            replaced: None,
            _subscription: subscription,
        });
        self.landed = None;
        self.find_typed(window, cx);
    }

    /// What is looked for has changed: finds it again, and goes to the first place at
    /// or after the caret.
    fn find_typed(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let Some(find) = &self.find else {
            return;
        };
        let typed = find.input.read(cx).value();
        let matches = links::occurrences(&self.text, &typed);
        let caret = self.editor.read(cx).cursor();
        let current = (!matches.is_empty()).then(|| {
            matches
                .iter()
                .position(|range| range.start >= caret)
                .unwrap_or(0)
        });
        if let Some(find) = self.find.as_mut() {
            find.matches = matches;
            find.current = current;
            find.replaced = None;
        }
        self.show_current_match(cx);
    }

    /// Where Find has found what it looks for, and which of those it is on.
    pub(super) fn found(&self) -> (&[Range<usize>], Option<usize>) {
        match &self.find {
            Some(find) => (&find.matches, find.current),
            None => (&[], None),
        }
    }

    /// Brings the current match into view in both views. The keyboard stays where it is.
    fn show_current_match(&mut self, cx: &mut Context<Self>) {
        let current = self
            .find
            .as_ref()
            .and_then(|find| find.matches.get(find.current?).cloned());
        if let Some(range) = current {
            self.open_folds_at(range.start, cx);
            self.editor.update(cx, |editor, cx| {
                editor.set_selected_range(range.start..range.start, cx);
            });
            self.reveal = Some(range);
        }
        self.draw_marks(cx);
    }

    fn find_step(&mut self, forward: bool, _: &mut Window, cx: &mut Context<Self>) {
        let Some(find) = self.find.as_mut() else {
            return;
        };
        find.replaced = None;
        let count = find.matches.len();
        if count == 0 {
            return;
        }
        find.current = Some(match (find.current, forward) {
            (Some(current), true) => (current + 1) % count,
            (Some(current), false) => (current + count - 1) % count,
            (None, true) => 0,
            (None, false) => count - 1,
        });
        self.show_current_match(cx);
    }

    pub(super) fn find_next(&mut self, _: &FindNext, window: &mut Window, cx: &mut Context<Self>) {
        if self.shows_links() {
            self.page_find_step(true, window, cx);
            return;
        }
        if self.find.is_none() {
            self.find_in_note(&FindInNote, window, cx);
            return;
        }
        self.find_step(true, window, cx);
    }

    pub(super) fn find_previous(
        &mut self,
        _: &FindPrevious,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.shows_links() {
            self.page_find_step(false, window, cx);
            return;
        }
        if self.find.is_none() {
            self.find_in_note(&FindInNote, window, cx);
            return;
        }
        self.find_step(false, window, cx);
    }

    pub(super) fn close_find(
        &mut self,
        _: &CloseFind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.shows_links() {
            self.put_away_page_find(window, cx);
        } else {
            self.put_away_find(true, window, cx);
        }
    }

    // ----- Replacing -------------------------------------------------------------------

    /// Opens the find bar with a second field, for what goes in the place of what is found.
    /// Only the text can be changed, so a note that is being read is shown to be edited.
    pub(super) fn replace_in_note(
        &mut self,
        _: &ReplaceInNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.shows_links() || self.doc.is_none() || !matches!(self.sheet, SheetState::Note) {
            return;
        }
        if self.mode == Mode::Read {
            self.toggle_edit_read(&ToggleEditRead, window, cx);
        }
        let was_open = self.find.is_some();
        if !was_open {
            self.find_in_note(&FindInNote, window, cx);
        }
        let Some(find) = &mut self.find else {
            return;
        };
        if find.replace.is_none() {
            let input =
                cx.new(|cx| InputState::new(window, cx).placeholder(lang::find::replace_with()));
            let subscription =
                cx.subscribe_in(&input, window, |_, _, event: &InputEvent, window, cx| {
                    if let InputEvent::PressEnter { shift: false, .. } = event {
                        window.dispatch_action(Box::new(ReplaceMatch), cx);
                    }
                });
            find.replace = Some(Replace {
                input,
                _subscription: subscription,
            });
        }
        // With something to look for already, what to put there is what comes next.
        if let Some(replace) = &find.replace
            && !find.input.read(cx).value().is_empty()
        {
            replace.input.update(cx, |input, cx| {
                input.select_all(window, cx);
                input.focus(window, cx);
            });
        }
        cx.notify();
    }

    /// What is to go in the place of a match, if that can be done now.
    fn replacement(&self, cx: &gpui_kit::App) -> Option<String> {
        let replace = self.find.as_ref()?.replace.as_ref()?;
        (self.mode == Mode::Edit && self.doc.is_some())
            .then(|| replace.input.read(cx).value().to_string())
    }

    /// Replaces the match the bar is on, and goes to the next.
    pub(super) fn replace_match(
        &mut self,
        _: &ReplaceMatch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(new) = self.replacement(cx) else {
            return;
        };
        let Some(range) = self
            .find
            .as_ref()
            .and_then(|find| find.matches.get(find.current?).cloned())
        else {
            return;
        };
        let end = range.start + new.len();
        self.editor.update(cx, |editor, cx| {
            editor.set_selected_range(range, cx);
            editor.replace(&new, window, cx);
        });
        self.text_changed(window, cx);
        if let Some(find) = &mut self.find {
            find.replaced = None;
            // Not one in what was just put there.
            find.current = (!find.matches.is_empty()).then(|| {
                let next = find.matches.iter().position(|range| range.start >= end);
                next.unwrap_or(0)
            });
        }
        self.show_current_match(cx);
    }

    /// Replaces every match, as one step that `⌘Z` takes back whole.
    pub(super) fn replace_all_matches(
        &mut self,
        _: &ReplaceAllMatches,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(new), Some(find)) = (self.replacement(cx), &self.find) else {
            return;
        };
        let before = self.editor.read(cx).value().to_string();
        let typed = find.input.read(cx).value();
        let matches = links::occurrences(&before, &typed);
        if matches.is_empty() {
            return;
        }
        let after = with_replaced(&before, &matches, &new);
        self.edit_to(&before, &after, window, cx);
        if let Some(find) = &mut self.find {
            find.replaced = Some(matches.len());
        }
        cx.notify();
    }

    /// Takes the find bar off the sheet. With `select`, the match it was on is left
    /// selected in the edit view, ready to type over, and the keyboard goes back to the
    /// note.
    pub(super) fn put_away_find(
        &mut self,
        select: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(find) = self.find.take() else {
            return;
        };
        let had_keyboard = find.input.focus_handle(cx).is_focused(window);
        let current = find
            .current
            .and_then(|current| find.matches.get(current).cloned());
        if select {
            match self.mode {
                Mode::Edit if self.doc.is_some() => self.editor.update(cx, |editor, cx| {
                    if let Some(range) = current {
                        editor.set_selected_range(range, cx);
                    }
                    if had_keyboard {
                        editor.focus(window, cx);
                    }
                }),
                _ if had_keyboard => self.focus.focus(window, cx),
                _ => {}
            }
        } else if had_keyboard {
            self.focus.focus(window, cx);
        }
        self.draw_marks(cx);
    }

    /// The find bar, at the top right of the sheet, over the note.
    pub(super) fn render_find(
        &self,
        palette: &Palette,
        cx: &gpui_kit::App,
    ) -> Option<impl IntoElement + use<>> {
        let find = self.find.as_ref()?;
        let typed = !find.input.read(cx).value().is_empty();
        let count = match (find.current, find.matches.len()) {
            _ if find.replaced.is_some() => lang::find::replaced(find.replaced.unwrap_or_default()),
            (_, 0) if typed => lang::common::no_matches().to_owned(),
            (_, 0) => String::new(),
            (Some(current), count) => lang::common::number_of_count(count, current + 1),
            (None, count) => count.to_string(),
        };
        let replace = find
            .replace
            .as_ref()
            .filter(|_| self.mode == Mode::Edit)
            .map(|replace| (&replace.input, !find.matches.is_empty()));
        Some(bar(
            &find.input,
            lang::find::find_in_note(),
            count,
            replace,
            palette,
        ))
    }
}

/// The find bar: over a note, and over a saved page that is being read. `replace` is the
/// second field, and whether there is anything for it to replace.
pub(super) fn bar(
    input: &Entity<InputState>,
    label: &'static str,
    count: String,
    replace: Option<(&Entity<InputState>, bool)>,
    palette: &Palette,
) -> impl IntoElement + use<> {
    let hover = palette.hover;
    let button = |id: &'static str, label: &'static str, glyph: Icon| {
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(label)
            .size(px(24.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.))
            .hover(move |style| style.bg(hover))
            .child(icon(glyph, 13., palette.secondary))
    };
    let field = |input: &Entity<InputState>, label: &'static str| {
        div().w(px(190.)).ml(px(4.)).child(
            Input::new(input)
                .aria_label(label)
                .appearance(false)
                .bordered(false)
                .px_0()
                .py_0()
                .h_5()
                .text_size(px(13.)),
        )
    };
    let find = div()
        .h(px(36.))
        .flex()
        .items_center()
        .gap(px(4.))
        .child(icon(Icon::Search, 14., palette.muted))
        .child(field(input, label))
        .child(
            div()
                .flex_none()
                .min_w(px(62.))
                .px(px(4.))
                .text_size(px(11.5))
                .text_color(palette.muted)
                .child(count),
        )
        .child(
            button(
                "find-previous",
                lang::find::previous_match(),
                Icon::ChevronLeft,
            )
            .tooltip(tip::keyed(lang::find::previous_match(), FindPrevious))
            .on_click(|_, window, cx| window.dispatch_action(Box::new(FindPrevious), cx)),
        )
        .child(
            button("find-next", lang::find::next_match(), Icon::ChevronRight)
                .tooltip(tip::keyed(lang::find::next_match(), FindNext))
                .on_click(|_, window, cx| window.dispatch_action(Box::new(FindNext), cx)),
        )
        .child(
            button("find-close", lang::common::close(), Icon::Close)
                .tooltip(tip::with_key(lang::common::close(), "escape"))
                .on_click(|_, window, cx| window.dispatch_action(Box::new(CloseFind), cx)),
        );
    let replace = replace.map(|(input, any)| {
        let act = |id, label, action: Box<dyn Action>| {
            button_of_words(id, label, any.then_some(action), palette)
                .h(px(22.))
                .px(px(8.))
                .text_size(px(12.))
        };
        div()
            .h(px(32.))
            .pb(px(4.))
            .flex()
            .items_center()
            .gap(px(4.))
            // In line with the field above it.
            .pl(px(18.))
            .child(field(input, lang::find::replace_with()))
            .child(act(
                "replace-match",
                lang::find::replace(),
                Box::new(ReplaceMatch),
            ))
            .child(act(
                "replace-all",
                lang::common::all(),
                Box::new(ReplaceAllMatches),
            ))
    });
    div()
        .id("find-bar")
        .key_context(FIND_CONTEXT)
        .on_action(|_: &Escape, window, cx| {
            window.dispatch_action(Box::new(CloseFind), cx);
        })
        .absolute()
        .top(px(10.))
        .right(px(16.))
        .occlude()
        .flex()
        .flex_col()
        .pl(px(10.))
        .pr(px(6.))
        .rounded(px(10.))
        .bg(palette.bg)
        .shadow(palette.sheet_shadow())
        .child(find)
        .children(replace)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_match_is_replaced_once_even_when_the_new_words_hold_the_old() {
        let text = "Cat, cat and catalogue\n";
        let matches = links::occurrences(text, "cat");
        assert_eq!(
            with_replaced(text, &matches, "a cat"),
            "a cat, a cat and a catalogue\n"
        );
        assert_eq!(with_replaced(text, &matches, ""), ",  and alogue\n");
        assert_eq!(with_replaced(text, &[], "x"), text);
    }

    #[test]
    fn a_match_is_found_on_its_line_or_the_line_is() {
        let text = "# Title\n\nOne two\nthree four\n";
        assert_eq!(
            on_line(text, 3, &(4..7)).map(|range| &text[range]),
            Some("two")
        );
        assert_eq!(
            on_line(text, 4, &(0..5)).map(|range| &text[range]),
            Some("three")
        );
        // Past the end of the line, or of the note: the start of the line, or nothing.
        assert_eq!(on_line(text, 3, &(4..40)), Some(9..9));
        assert_eq!(on_line(text, 9, &(0..1)), None);
        assert_eq!(
            on_line(text, 1, &(2..7)).map(|range| &text[range]),
            Some("Title")
        );
    }
}

//! Searching the text of every note (`⌘⇧F`; the plan, section 3.7).
//!
//! A field to type in takes the place of the name in the note list's header, and the list
//! under it shows what was found: each note's title and its matching lines, with what
//! matched in weight 600 (the design document, section 7.9). The search itself is
//! `core::index`, run off the main thread over the text the index already holds, so
//! nothing is read from the disk as a letter is typed.

use std::path::Path;

use gpui_kit::{
    AnyElement, AppContext, Context, Entity, FocusHandle, Focusable, FontWeight, HighlightStyle,
    InteractiveElement, IntoElement, ListAlignment, ListState, ParentElement, Role, SharedString,
    StatefulInteractiveElement, Styled, StyledText, Subscription, Window,
    component::input::{Escape, Input, InputEvent, InputState},
    div, list, px, relative,
};
use russmd_core::emoji;
use russmd_core::index::{Found, Limits, Results};
use russmd_core::tags;

mod kept;
pub use kept::KEEP_SEARCH_CONTEXT;
pub(super) use kept::KeepSearchPanel;

use super::finding::Jump;
use super::keyboard::Focused;
use super::{Mode, RowStyle, Workspace, icon};
use crate::actions::{
    CloseSearch, NextSearchResult, OpenSavedLink, OpenSearchResult, PreviousSearchResult,
    SearchNotes,
};
use crate::assets::Icon;
use crate::theme::{Palette, SERIF};
use crate::tip;

/// The key context of the search field's row, and of the field in it, where the arrows
/// move through the results.
pub const SEARCH_CONTEXT: &str = "NoteSearch";
pub const SEARCH_FIELD_KEYS: &str = "NoteSearch > Input";

/// One place the keyboard can be on in the results: a matching line of a note, or the
/// note itself when only its title matched.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Hit {
    /// Which note, counted through `Results::found`.
    note: usize,
    /// Which of its lines.
    line: Option<usize>,
}

/// The search in the note list.
pub(super) struct NoteSearch {
    input: Entity<InputState>,
    /// What the results are for.
    typed: SharedString,
    /// `None` until the first answer arrives.
    results: Option<Results>,
    hits: Vec<Hit>,
    selected: usize,
    list: ListState,
    /// The number of the last search asked for.
    job: u64,
    _subscription: Subscription,
}

impl NoteSearch {
    fn focus_handle(&self, cx: &gpui_kit::App) -> FocusHandle {
        self.input.focus_handle(cx)
    }

    pub(super) fn is_for_something(&self) -> bool {
        !self.typed.trim().is_empty()
    }

    fn hit(&self, index: usize) -> Option<(&Found, Option<&russmd_core::index::Line>)> {
        let hit = self.hits.get(index)?;
        let found = self.results.as_ref()?.found.get(hit.note)?;
        Some((found, hit.line.and_then(|line| found.lines.get(line))))
    }

    fn open_action(&self, index: usize) -> Option<OpenSearchResult> {
        let (found, line) = self.hit(index)?;
        Some(match line {
            Some(line) => OpenSearchResult {
                note: found.rel.clone(),
                line: line.number,
                start: line.column.start,
                end: line.column.end,
            },
            None => OpenSearchResult {
                note: found.rel.clone(),
                line: 0,
                start: 0,
                end: 0,
            },
        })
    }
}

fn hits_of(results: &Results) -> Vec<Hit> {
    results
        .found
        .iter()
        .enumerate()
        .flat_map(|(note, found)| {
            let lines = (0..found.lines.len()).map(move |line| Hit {
                note,
                line: Some(line),
            });
            let alone = found.lines.is_empty().then_some(Hit { note, line: None });
            lines.chain(alone)
        })
        .collect()
}

impl Workspace {
    pub(super) fn search_notes(
        &mut self,
        _: &SearchNotes,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.put_away_palette(false, window, cx);
        // The field and its results are in the note list.
        self.reveal_list(window, cx);
        if let Some(search) = &self.search {
            search.input.update(cx, |input, cx| {
                input.select_all(window, cx);
                input.focus(window, cx);
            });
            return;
        }
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Search all notes"));
        input.update(cx, |input, cx| input.focus(window, cx));
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => this.search_typed(window, cx),
                InputEvent::PressEnter { .. } => this.open_selected_result(true, window, cx),
                InputEvent::Focus | InputEvent::Blur => cx.notify(),
            },
        );
        self.search = Some(NoteSearch {
            input,
            typed: SharedString::default(),
            results: None,
            hits: Vec::new(),
            selected: 0,
            list: ListState::new(0, ListAlignment::Top, px(400.)),
            job: 0,
            _subscription: subscription,
        });
        cx.notify();
    }

    pub(super) fn close_search(
        &mut self,
        _: &CloseSearch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(search) = self.search.take() else {
            return;
        };
        if search.focus_handle(cx).is_focused(window) {
            // Back to the note, if there is one to type in.
            if self.doc.is_some() && self.mode == Mode::Edit {
                self.editor
                    .update(cx, |editor, cx| editor.focus(window, cx));
            } else {
                self.focus.focus(window, cx);
            }
        }
        self.leave_kept_search(cx);
        // The match a result led to is no longer marked.
        self.landed = None;
        self.draw_marks(cx);
        cx.notify();
    }

    /// What is in the field has changed: searches for it, off the main thread.
    /// Searches for `text`, as if it had been typed in the field.
    pub(super) fn search_for(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(search) = &self.search {
            search
                .input
                .update(cx, |input, cx| input.set_value(text, window, cx));
            self.search_typed(window, cx);
        }
    }

    fn search_typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(search) = self.search.as_mut() else {
            return;
        };
        let typed = search.input.read(cx).value();
        let same = typed == search.typed;
        search.typed = typed.clone();
        search.job += 1;
        let job = search.job;
        self.leave_kept_search(cx);
        let Some(search) = self.search.as_mut() else {
            return;
        };
        if typed.trim().is_empty() {
            search.results = None;
            search.hits.clear();
            search.selected = 0;
            search.list.reset(0);
            cx.notify();
            return;
        }
        if !self.indexed {
            // `set_index` searches again when the notes have been read.
            cx.notify();
            return;
        }
        let index = self.index.clone();
        let limits = Limits {
            today: Some(self.today),
            ..Limits::default()
        };
        let found = cx.background_spawn(async move {
            let mut results = index.search(&typed, limits);
            // A tag is on saved web pages too, and those with it come after the notes. Any
            // other search is of notes: the Links page has its own.
            if typed
                .split_whitespace()
                .any(|word| tags::searched(word).is_some())
            {
                let links = index.search_links(&typed, limits).found;
                results.found.extend(links.into_iter().map(|link| Found {
                    lines: Vec::new(),
                    more: 0,
                    ..link
                }));
            }
            results
        });
        cx.spawn_in(window, async move |this, cx| {
            let results = found.await;
            let _ = this.update(cx, |this, cx| {
                let Some(search) = this.search.as_mut().filter(|search| search.job == job) else {
                    return;
                };
                search.hits = hits_of(&results);
                // The same search over newer notes keeps its place.
                search.selected = if same {
                    search.selected.min(search.hits.len().saturating_sub(1))
                } else {
                    0
                };
                let top = search.list.logical_scroll_top();
                search.list.reset(results.found.len());
                if same {
                    search.list.scroll_to(top);
                }
                search.results = Some(results);
                cx.notify();
            });
        })
        .detach();
    }

    /// The notes have been read again: what was found may have changed.
    pub(super) fn search_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.search.is_some() {
            self.search_typed(window, cx);
        }
    }

    pub(super) fn next_search_result(
        &mut self,
        _: &NextSearchResult,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_search_result(true, window, cx);
    }

    pub(super) fn previous_search_result(
        &mut self,
        _: &PreviousSearchResult,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_search_result(false, window, cx);
    }

    /// Moves to the result after or before, and shows it on the sheet. The keyboard
    /// stays in the search field.
    pub(super) fn step_search_result(
        &mut self,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(search) = self.search.as_mut() else {
            return;
        };
        if search.hits.is_empty() {
            return;
        }
        search.selected = if forward {
            (search.selected + 1).min(search.hits.len() - 1)
        } else {
            search.selected.saturating_sub(1)
        };
        if let Some(hit) = search.hits.get(search.selected) {
            search.list.scroll_to_reveal_item(hit.note);
        }
        self.open_selected_result(false, window, cx);
    }

    /// Shows the selected result on the sheet. With `take_keyboard`, the keyboard goes
    /// to the note as well.
    pub(super) fn open_selected_result(
        &mut self,
        take_keyboard: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(action) = self
            .search
            .as_ref()
            .and_then(|search| search.open_action(search.selected))
        else {
            return;
        };
        self.show_search_result(&action, take_keyboard, window, cx);
    }

    /// A result was clicked.
    pub(super) fn open_search_result(
        &mut self,
        action: &OpenSearchResult,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The row that was clicked becomes the selected one.
        if let Some(search) = self.search.as_mut()
            && let Some(at) =
                (0..search.hits.len()).find(|at| search.open_action(*at).as_ref() == Some(action))
        {
            search.selected = at;
        }
        self.show_search_result(action, true, window, cx);
    }

    fn show_search_result(
        &mut self,
        action: &OpenSearchResult,
        take_keyboard: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.library.link_at(&action.note).is_some() {
            // Going past one with the arrows opens nothing.
            if take_keyboard {
                let link = action.note.clone();
                window.dispatch_action(Box::new(OpenSavedLink { link }), cx);
            }
            cx.notify();
            return;
        }
        let jump = (action.line > 0).then_some(Jump::Line {
            line: action.line,
            column: action.start..action.end,
        });
        if jump.is_none() {
            self.landed = None;
        }
        if take_keyboard {
            if self.mode == Mode::Edit {
                self.editor
                    .update(cx, |editor, cx| editor.focus(window, cx));
            } else {
                self.focus.focus(window, cx);
            }
        }
        self.go_to_note(action.note.clone(), jump, window, cx);
        cx.notify();
    }

    // ----- Drawing ---------------------------------------------------------------------

    /// The search field, which has the note list's header to itself while a search is on.
    pub(super) fn render_search_field(
        &self,
        search: &NoteSearch,
        palette: &Palette,
        window: &Window,
        cx: &gpui_kit::App,
    ) -> AnyElement {
        let field = div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(6.))
            .h(px(28.))
            .px(px(9.))
            .rounded(px(8.))
            .bg(palette.field)
            .text_color(palette.muted)
            .text_size(px(12.5));
        let focused = search.focus_handle(cx).is_focused(window);
        let hover = palette.hover;
        field
            .id("search-field")
            .key_context(SEARCH_CONTEXT)
            .on_action(|_: &Escape, window, cx| {
                window.dispatch_action(Box::new(CloseSearch), cx);
            })
            // The design document, section 8: a 1.5 ring in `fg` at 30%.
            .when_focused(focused, palette)
            .child(icon(Icon::Search, 16., palette.muted))
            .child(
                div().flex_1().min_w_0().text_color(palette.fg).child(
                    Input::new(&search.input)
                        .aria_label("Search all notes")
                        .appearance(false)
                        .bordered(false)
                        .px_0()
                        .py_0()
                        .h_5()
                        .text_size(px(12.5)),
                ),
            )
            .children(self.render_keep_button(&search.typed, palette, cx))
            .child(
                div()
                    .id("search-close")
                    .role(Role::Button)
                    .aria_label("Close search")
                    .size(px(18.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(5.))
                    .hover(move |style| style.bg(hover))
                    .child(icon(Icon::Close, 11., palette.muted))
                    .tooltip(tip::plain("Close search (esc)"))
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(CloseSearch), cx)),
            )
            .into_any_element()
    }

    /// What the note list shows while a search is on, or `None` when none is.
    pub(super) fn render_search_results(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let search = self.search.as_ref()?;
        let say = |message: SharedString| {
            div()
                .flex_1()
                .flex()
                .justify_center()
                .pt(px(24.))
                .px(px(12.))
                .text_size(px(12.5))
                .text_color(palette.muted)
                .child(message)
                .into_any_element()
        };
        if search.typed.trim().is_empty() {
            return Some(say("Type to search every note".into()));
        }
        if !self.indexed {
            return Some(say("Reading the notes…".into()));
        }
        let Some(results) = &search.results else {
            return Some(say(SharedString::default()));
        };
        if results.found.is_empty() {
            return Some(say(
                format!("No notes contain “{}”", search.typed.trim()).into()
            ));
        }
        let found = list(
            search.list.clone(),
            cx.processor(|this, index: usize, _, cx| this.render_found(index, cx)),
        )
        .flex_1()
        .min_h_0();
        let Some(instead) = results.instead_label() else {
            return Some(found.into_any_element());
        };
        Some(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .id("search-instead")
                        .role(Role::Status)
                        .aria_label(SharedString::from(instead.clone()))
                        .flex_none()
                        .px(px(12.))
                        .pt(px(4.))
                        .pb(px(8.))
                        .text_size(px(12.))
                        .text_color(palette.muted)
                        .child(instead),
                )
                .child(found)
                .into_any_element(),
        )
    }

    /// One note the search found: its title, where it is, and its matching lines.
    fn render_found(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::global(cx).clone();
        let Some((search, found)) = self.search.as_ref().and_then(|search| {
            let found = search.results.as_ref()?.found.get(index)?;
            Some((search, found))
        }) else {
            return div().into_any_element();
        };
        let selected = search.hits.get(search.selected).copied();
        let last = search
            .results
            .as_ref()
            .is_some_and(|results| index + 1 == results.found.len());
        let hit_at = |line: Option<usize>| {
            search
                .hits
                .iter()
                .position(|hit| hit.note == index && hit.line == line)
        };
        let open = |at: Option<usize>| at.and_then(|at| search.open_action(at));
        let folder = found
            .rel
            .parent()
            .filter(|folder| !folder.as_os_str().is_empty())
            .map(crumb);

        // A click on the title goes to the note's first match.
        let first = open(hit_at(if found.lines.is_empty() {
            None
        } else {
            Some(0)
        }));
        let is_link = self.library.link_at(&found.rel).is_some();
        let title_selected =
            found.lines.is_empty() && selected.is_some_and(|hit| hit.note == index);
        let title = div()
            .id(("found-title", index))
            .role(Role::Button)
            .aria_label(emoji::shown(&found.title).into_owned())
            .aria_selected(title_selected)
            .flex()
            .items_baseline()
            .gap(px(8.))
            .px(px(8.))
            .py(px(3.))
            .rounded(px(7.))
            .map_selected(title_selected, &palette)
            // The title is weight 600 already; a selected one does not grow heavier.
            .font_weight(FontWeight::SEMIBOLD)
            .children(is_link.then(|| {
                // A drawing has no baseline, so it stands apart from the row's.
                div()
                    .self_center()
                    .child(icon(Icon::Links, 12., palette.muted))
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .font_family(SERIF)
                    .text_size(px(14.5))
                    .line_height(relative(1.3))
                    .text_color(palette.fg)
                    .truncate()
                    .child(emoji::shown(&found.title).into_owned()),
            )
            .children(folder.map(|folder| {
                div()
                    .flex_none()
                    .max_w(px(96.))
                    .truncate()
                    .font_weight(FontWeight::NORMAL)
                    .text_size(px(11.))
                    .text_color(palette.muted)
                    .child(folder)
            }))
            .on_click(move |_, window, cx| {
                if let Some(action) = first.clone() {
                    window.dispatch_action(Box::new(action), cx);
                }
            });

        let lines = found.lines.iter().enumerate().map(|(at, line)| {
            let hit = hit_at(Some(at));
            let is_selected = selected.is_some_and(|hit| hit.note == index && hit.line == Some(at));
            let action = open(hit);
            let matched = HighlightStyle {
                font_weight: Some(FontWeight::SEMIBOLD),
                color: Some(palette.fg),
                ..Default::default()
            };
            let text = StyledText::new(SharedString::from(line.text.clone())).with_highlights(
                line.ranges
                    .iter()
                    .filter(|range| {
                        range.end <= line.text.len()
                            && line.text.is_char_boundary(range.start)
                            && line.text.is_char_boundary(range.end)
                    })
                    .map(|range| (range.clone(), matched)),
            );
            div()
                .id(("found-line", index * 16 + at))
                .role(Role::Button)
                .aria_label(line.text.clone())
                .aria_selected(is_selected)
                .px(px(8.))
                .py(px(2.))
                .rounded(px(7.))
                .map_selected(is_selected, &palette)
                // The weight says what matched, not which line is selected.
                .font_weight(FontWeight::NORMAL)
                .text_size(px(12.5))
                .line_height(relative(1.45))
                .text_color(palette.secondary)
                .truncate()
                .child(text)
                .on_click(move |_, window, cx| {
                    if let Some(action) = action.clone() {
                        window.dispatch_action(Box::new(action), cx);
                    }
                })
        });
        let more = (found.more > 0).then(|| {
            div()
                .px(px(8.))
                .pt(px(2.))
                .text_size(px(11.))
                .text_color(palette.muted)
                .child(match found.more {
                    1 => "1 more line".to_owned(),
                    more => format!("{more} more lines"),
                })
        });

        div()
            .relative()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(1.))
            .pt(px(7.))
            .px(px(4.))
            .pb(px(9.))
            .child(title)
            .children(lines)
            .children(more)
            .children((!last).then(|| {
                div()
                    .absolute()
                    .left(px(12.))
                    .right(px(12.))
                    .bottom_0()
                    .h(px(1.))
                    .bg(palette.hairline)
            }))
            .into_any_element()
    }
}

/// A folder's path as the sheet's header writes one: `Work / Projects`.
fn crumb(folder: &Path) -> SharedString {
    folder
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(" / ")
        .into()
}

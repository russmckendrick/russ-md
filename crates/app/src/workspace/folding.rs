//! Folding a heading, so that what is under it is not drawn (the plan, decision 67 and
//! section 3.7; the design document, section 7.27).
//!
//! `core::folds` says what can be folded and what that hides. The inline view passes over
//! the blocks that are hidden, and the read view is given a text without them. The source
//! style shows the file, and folds nothing. The caret is never where nothing is drawn:
//! folding a heading takes it to the heading, and whatever takes it back opens the heading.

use russmd_core::lang;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, AvailableSpace, Bounds, Context, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Pixels, Role, SharedString, StatefulInteractiveElement, Styled, Window, canvas,
    div, point, px,
};
use russmd_core::folds::{self, Folded, Section};
use russmd_core::settings::EditorStyle;

use super::{Mode, Workspace, inline};
use crate::actions::{FoldAllHeadings, FoldHeading, ToggleFold, UnfoldAllHeadings, UnfoldHeading};
use crate::assets::Icon;
use crate::reader;
use crate::session::Session;
use crate::theme::{NoteType, Palette};
use crate::tip;
use gpui_kit::base::CaretAffinity;

/// How far left of a heading its arrow begins, and the side of the square it is in.
const OUT: f32 = 26.;
const SIDE: f32 = 20.;

/// The headings of the text last asked about.
#[derive(Default)]
pub(super) struct Sections(RefCell<(SharedString, Rc<Vec<Section>>)>);

impl Sections {
    pub(super) fn of(&self, text: &SharedString) -> Rc<Vec<Section>> {
        let mut last = self.0.borrow_mut();
        if last.0 != *text {
            *last = (text.clone(), Rc::new(folds::sections(text)));
        }
        last.1.clone()
    }
}

/// What is folded in a note, as a view needs it.
#[derive(Clone, Default)]
pub(super) struct Folding {
    pub(super) sections: Rc<Vec<Section>>,
    pub(super) folded: BTreeSet<Folded>,
}

impl Folding {
    pub(super) fn hidden(&self) -> Vec<Range<usize>> {
        if self.folded.is_empty() {
            return Vec::new();
        }
        folds::hidden(&self.sections, &self.folded)
    }

    /// The heading that begins at `at`, and whether it is folded.
    pub(super) fn heading_at(&self, at: usize) -> Option<(&Section, bool)> {
        let ix = self
            .sections
            .binary_search_by_key(&at, |section| section.heading.start)
            .ok()?;
        let section = &self.sections[ix];
        Some((section, self.folded.contains(&section.key)))
    }

    /// Opens what is folded over `at`. Says whether anything was.
    pub(super) fn open_at(&mut self, at: usize) -> bool {
        let over = folds::over(&self.sections, &self.folded, at);
        for key in &over {
            self.folded.remove(key);
        }
        !over.is_empty()
    }
}

/// How the read view's first line of a heading is found.
#[derive(Clone, Copy)]
enum Words {
    /// The words begin here in the view's text.
    At(usize),
    /// By how a second-level heading is drawn. `first` is one with nothing before it.
    Section { first: bool },
}

/// The arrow before a heading, which folds it or opens it. It is seen while the pointer is
/// on the heading's line, and always when the heading is folded. `row` is the first line
/// of the heading. The element is to be put at the point that comes with it.
fn arrow(
    at: usize,
    folded: bool,
    row: Bounds<Pixels>,
    palette: &Palette,
) -> (gpui_kit::Point<Pixels>, AnyElement) {
    let group = SharedString::from(format!("fold-{at}"));
    let hover = palette.hover;
    // Folded and open are two buttons, so that the tip of the one that was pressed goes.
    let (kind, name, label) = if folded {
        (
            Icon::ChevronRight,
            "unfold",
            lang::editing::unfold_heading(),
        )
    } else {
        (Icon::ChevronDown, "fold", lang::editing::fold_heading())
    };
    let button = div()
        .id((name, at))
        .role(Role::Button)
        .aria_label(label)
        .size(px(SIDE))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .when(!folded, |button| {
            button
                .opacity(0.)
                .group_hover(group.clone(), |button| button.opacity(1.))
        })
        .tooltip(tip::plain(label))
        // The press is not one in the text beside it.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| {
            window.dispatch_action(Box::new(ToggleFold { at }), cx);
        })
        .child(super::icon(kind, 12., palette.secondary));
    let line = div()
        .group(group)
        .w(row.size.width + px(OUT))
        .h(row.size.height)
        .flex()
        .items_center()
        .child(button)
        .into_any_element();
    (point(row.left() - px(OUT), row.top()), line)
}

/// Lays out the arrows of the headings that are in view, for whoever paints them next.
pub(super) fn arrows(
    rows: impl IntoIterator<Item = (usize, bool, Bounds<Pixels>)>,
    viewport: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    let palette = Palette::global(cx).clone();
    rows.into_iter()
        .filter(|(.., row)| {
            let middle = row.center().y;
            middle > viewport.top() && middle < viewport.bottom()
        })
        .map(|(at, folded, row)| {
            let (origin, mut element) = arrow(at, folded, row, &palette);
            element.prepaint_as_root(origin, AvailableSpace::min_size(), window, cx);
            element
        })
        .collect()
}

impl Workspace {
    /// What is folded in the open note, whose text is `text`.
    pub(super) fn folding(&self, text: &SharedString, cx: &App) -> Folding {
        let Some(doc) = &self.doc else {
            return Folding::default();
        };
        Folding {
            sections: self.sections.of(text),
            folded: crate::folds::of(&self.root, doc.place.key(), cx),
        }
    }

    /// Source keeps temporary folds in the editor display map. Leave the
    /// saved folds used by Inline and Read alone.
    fn source_fold(&self, folded: bool, all: bool, cx: &mut Context<Self>) -> bool {
        if self.doc.is_none()
            || self.mode != Mode::Edit
            || Session::global(cx).settings.editor_style() != EditorStyle::Source
        {
            return false;
        }
        self.editor.update(cx, |editor, cx| {
            if all {
                if folded {
                    editor.fold_all(cx)
                } else {
                    editor.unfold_all(cx)
                }
                return;
            }
            let line = editor.cursor_position().line as usize;
            if let Some(start) = editor
                .fold_candidates()
                .iter()
                .filter(|range| {
                    range.start_line <= line
                        && line < range.end_line
                        && editor.display_map().is_folded_at(range.start_line) != folded
                })
                .map(|range| range.start_line)
                .max()
            {
                editor.set_folded(start, folded, cx);
            }
        });
        true
    }

    /// Whether the view on show is one that folds.
    fn folds_here(&self, cx: &App) -> bool {
        self.doc.is_some()
            && (self.mode == Mode::Read
                || Session::global(cx).settings.editor_style() == EditorStyle::Inline)
    }

    fn set_folded(&mut self, folding: Folding, cx: &mut Context<Self>) {
        let Some(note) = self.doc.as_ref().map(|doc| doc.place.key().to_path_buf()) else {
            return;
        };
        let root = self.root.clone();
        let hidden = folding.hidden();
        // The line at the top of the view stays there, or the heading it goes under does.
        let place = |anchor: inline::Anchor| {
            hidden
                .iter()
                .find(|hidden| hidden.contains(&anchor.at))
                .and_then(|hidden| {
                    folding
                        .sections
                        .iter()
                        .find(|section| section.hides == *hidden)
                })
                .map_or(anchor, |section| inline::Anchor {
                    at: section.heading.start,
                    within: px(0.),
                })
        };
        let top = if self.mode == Mode::Read {
            self.read_top(cx)
        } else {
            self.inline.read(cx).top()
        };
        if !crate::folds::change(cx, |folds| folds.set(&root, &note, folding.folded.clone())) {
            return;
        }
        // The caret, and the start of what is selected, come out from under the heading.
        self.editor.update(cx, |editor, cx| {
            let selection = editor.selected_range();
            if let Some(hidden) = hidden.iter().find(|hidden| {
                folds::holds(hidden, selection.start) || folds::holds(hidden, selection.end)
            }) {
                editor.set_selected_range(hidden.start..hidden.start, cx);
            }
        });
        if let Some(top) = top.map(place) {
            if self.mode == Mode::Read {
                self.mode_anchor = Some(top);
            } else {
                self.inline
                    .update(cx, |inline, cx| inline.scroll_to(top, cx));
            }
        }
        self.inline.update(cx, |_, cx| cx.notify());
        self.refresh_read(cx);
        cx.notify();
    }

    /// Opens whatever is folded over a place that is being gone to.
    pub(super) fn open_folds_at(&mut self, at: usize, cx: &mut Context<Self>) {
        let mut folding = self.folding(&self.text, cx);
        if !folding.open_at(at) {
            return;
        }
        let Some(note) = self.doc.as_ref().map(|doc| doc.place.key().to_path_buf()) else {
            return;
        };
        let root = self.root.clone();
        crate::folds::change(cx, |folds| folds.set(&root, &note, folding.folded));
        self.inline.update(cx, |_, cx| cx.notify());
        self.refresh_read(cx);
        cx.notify();
    }

    pub(super) fn toggle_fold(
        &mut self,
        action: &ToggleFold,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut folding = self.folding(&self.text, cx);
        let Some((key, folded)) = folding
            .heading_at(action.at)
            .map(|(section, folded)| (section.key.clone(), folded))
        else {
            return;
        };
        if folded {
            folding.folded.remove(&key);
        } else {
            folding.folded.insert(key);
        }
        self.set_folded(folding, cx);
    }

    /// The place the keys that fold are about: the caret, or in the read view, which has
    /// none, the top of what is on show.
    fn fold_place(&self, cx: &App) -> usize {
        if self.mode == Mode::Read {
            self.read_top(cx).map_or(0, |top| top.at)
        } else {
            self.editor.read(cx).cursor()
        }
    }

    /// Folds the nearest open heading over the caret, so pressing again folds the one that
    /// one is under.
    pub(super) fn fold_heading(&mut self, _: &FoldHeading, _: &mut Window, cx: &mut Context<Self>) {
        if self.source_fold(true, false, cx) || !self.folds_here(cx) {
            return;
        }
        let at = self.fold_place(cx);
        let mut folding = self.folding(&self.text, cx);
        let nearest = folding
            .sections
            .iter()
            .rfind(|section| {
                section.heading.start <= at
                    && at <= section.hides.end
                    && !folding.folded.contains(&section.key)
            })
            .map(|section| section.key.clone());
        if let Some(key) = nearest {
            folding.folded.insert(key);
            self.set_folded(folding, cx);
        }
    }

    /// Opens the heading the caret is on.
    pub(super) fn unfold_heading(
        &mut self,
        _: &UnfoldHeading,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.source_fold(false, false, cx) || !self.folds_here(cx) {
            return;
        }
        let at = self.fold_place(cx);
        let mut folding = self.folding(&self.text, cx);
        let on = folding
            .sections
            .iter()
            .find(|section| {
                section.heading.start <= at
                    && at <= section.hides.end
                    && folding.folded.contains(&section.key)
            })
            .map(|section| section.key.clone());
        if let Some(key) = on {
            folding.folded.remove(&key);
            self.set_folded(folding, cx);
        }
    }

    pub(super) fn fold_all_headings(
        &mut self,
        _: &FoldAllHeadings,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.source_fold(true, true, cx) || !self.folds_here(cx) {
            return;
        }
        let mut folding = self.folding(&self.text, cx);
        folding.folded = folding
            .sections
            .iter()
            .map(|section| section.key.clone())
            .collect();
        self.set_folded(folding, cx);
    }

    pub(super) fn unfold_all_headings(
        &mut self,
        _: &UnfoldAllHeadings,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.source_fold(false, true, cx) || !self.folds_here(cx) {
            return;
        }
        let mut folding = self.folding(&self.text, cx);
        folding.folded.clear();
        self.set_folded(folding, cx);
    }

    /// The arrows over the read view. They are placed once it has been laid out, so that
    /// they scroll with it.
    pub(super) fn render_read_arrows(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let read = self.read.as_ref()?;
        if self.mode != Mode::Read || self.doc.as_ref()?.place.key() != read.note() {
            return None;
        }
        let folding = self.folding(read.text(), cx);
        if folding.sections.is_empty() {
            return None;
        }
        // The rows of the view that are such headings, with where the words of each begin.
        let rows: Vec<(usize, Words, usize, bool)> = read
            .blocks()
            .iter()
            .enumerate()
            .filter_map(|(row, &start)| {
                let at = read.source().to_note(start);
                let (section, folded) = folding.heading_at(at)?;
                let written = read.text().get(section.heading.clone())?;
                let marks = written
                    .find(|c: char| c != '#' && c != ' ' && c != '\t')
                    .filter(|_| written.starts_with('#'))
                    .unwrap_or(0);
                // One of the second level is a block of the app's own, which the view cannot
                // say where the words of are.
                let words = if section.is_second_level() {
                    Words::Section {
                        first: read.text()[..at].trim().is_empty(),
                    }
                } else {
                    Words::At(start + marks)
                };
                Some((row, words, at, folded))
            })
            .collect();
        let reader = self.reader.clone();
        let note_type = NoteType::global(cx);
        Some(
            canvas(
                move |_, window, cx| {
                    let (found, viewport) = {
                        let reader = reader.read(cx);
                        let list = reader.list_state();
                        let viewport = list.viewport_bounds();
                        let found: Vec<_> = rows
                            .iter()
                            .filter_map(|&(row, words, at, folded)| {
                                let block = list.bounds_for_item(row)?;
                                if block.bottom() < viewport.top()
                                    || block.top() > viewport.bottom()
                                {
                                    return None;
                                }
                                let line = match words {
                                    Words::At(at) => reader
                                        .bounds_for_source_offset(at, CaretAffinity::Downstream)?,
                                    Words::Section { first } => {
                                        reader::section_line(block, first, &note_type)
                                    }
                                };
                                let bounds = Bounds::new(
                                    point(block.left(), line.top()),
                                    gpui_kit::size(block.size.width, line.size.height),
                                );
                                Some((at, folded, bounds))
                            })
                            .collect();
                        (found, viewport)
                    };
                    arrows(found, viewport, window, cx)
                },
                |_, arrows, window, cx| {
                    for mut arrow in arrows {
                        arrow.paint(window, cx);
                    }
                },
            )
            .absolute()
            .inset_0()
            .size_full(),
        )
    }
}

//! An image, or a file's card, in the inline style (the design document, section 6.3).
//!
//! Every other block shows its markdown while the caret is in it. One of these is much
//! taller than its one line of markdown, so changing it for that line would move all
//! that is below it. It stays drawn instead, and is selected whole: a ring round it, a
//! bar over it with its description and what can be done with it, and the keys that move
//! the caret going on to it and off it as if it were one character. What is selected is
//! its markdown in the editor state, so copying, cutting and deleting are the editor's.

use std::ops::Range;

use gpui_kit::{
    Action, AnyElement, App, AppContext, BorderStyle, Bounds, Context, Entity, EntityInputHandler,
    Focusable, Hsla, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, Role,
    SharedString, Size, StatefulInteractiveElement, Styled, Subscription, Window,
    base::text::editor_host::{BlockNode, CaretAffinity},
    component::input::{Backspace, Input, InputEvent, InputState},
    div, outline, point,
    prelude::FluentBuilder,
    px,
};
use russmd_core::attachment::shown;
use russmd_core::{images, inline, lang};

use super::diagrams::diagram;
use super::{InlineEditor, Kind, Part, floating};
use crate::actions::{EditImageMarkdown, RevealInFinder};
use crate::assets::Icon;
use crate::reader::ImageBlock;
use crate::theme::Palette;
use crate::tip;
use crate::workspace::icon;

/// The bar over the picture that is selected.
pub(super) struct About {
    /// Its markdown, and where that is in the note.
    at: Range<usize>,
    written: SharedString,
    address: SharedString,
    /// It is a card, which has a button of its own.
    card: bool,
    input: Entity<InputState>,
    _subscription: Subscription,
}

/// The space a picture took when its markdown was asked for, which the markdown is shown
/// in, so that nothing below it moves.
#[derive(Clone, Copy)]
pub(super) struct Mount {
    /// Where the picture's block begins in the note.
    at: usize,
    /// The height of the block, and the size of the picture in it.
    height: Pixels,
    picture: Size<Pixels>,
    /// How far down the picture the markdown is, which is where it can be seen.
    inset: Pixels,
}

impl Mount {
    /// Whether `part` is the block whose space this is.
    pub(super) fn is_for(&self, part: &Part) -> bool {
        part.content.start == self.at && !part.content.is_empty()
    }

    /// `markdown`, drawn in the space.
    pub(super) fn hold(&self, markdown: AnyElement, palette: &Palette) -> AnyElement {
        // A picture that is not there is a line of text, with no room for an edge.
        let roomy = self.picture.height >= px(MOUNT_LEAST);
        div()
            .w_full()
            .min_h(self.height)
            .child(
                div()
                    .min_h(self.picture.height)
                    .w(self.picture.width.max(px(MOUNT_WIDTH)))
                    .max_w_full()
                    .when(roomy, |mount| {
                        mount
                            .pt(self.inset)
                            .px(px(MOUNT_PADDING))
                            .rounded(px(10.))
                            .bg(palette.code_background)
                    })
                    .child(markdown),
            )
            .into_any_element()
    }
}

/// The image or file a part is, if it is one.
pub(super) fn picture(node: &BlockNode) -> Option<&ImageBlock> {
    match node {
        BlockNode::Custom { node, .. } => node.data::<ImageBlock>(),
        _ => None,
    }
}

impl InlineEditor {
    /// The part that `offset` is in or at the edge of, if it is a picture that is drawn.
    pub(super) fn picture_part(&self, offset: usize) -> Option<(usize, &Part)> {
        let parts = &self.parsed.as_ref()?.parts;
        let ix = parts
            .partition_point(|part| part.source.end <= offset)
            .min(parts.len().checked_sub(1)?);
        let part = &parts[ix];
        (self.stays_drawn(part) && (part.content.start..=part.content.end).contains(&offset))
            .then_some((ix, part))
    }

    /// Whether what was last read as markdown is the note as it is now.
    fn fresh(&self, cx: &App) -> bool {
        self.parsed
            .as_ref()
            .is_some_and(|parsed| parsed.text == self.editor.read(cx).value())
    }

    /// Selects a picture the caret has just gone to, for a key that comes before the
    /// view is next drawn.
    fn take_pictures(&mut self, cx: &mut Context<Self>) {
        if !self.fresh(cx) {
            return;
        }
        let editor = self.editor.read(cx);
        let (selection, reversed) = (editor.selected_range(), editor.is_selection_reversed());
        if let Some((selection, reversed)) = self.whole_pictures(&selection, reversed) {
            self.editor.update(cx, |editor, cx| {
                editor.set_selected_range_with_direction(selection, reversed, cx);
            });
        }
    }

    /// Keeps the block at the caret as it is drawn once the text has next changed: an
    /// image that was just added, or that an undo has brought back, was not typed.
    pub(in crate::workspace) fn settle(&mut self) {
        self.settle = true;
    }

    /// Whether the picture whose markdown is being typed is one the caret is still in.
    /// `changed` is that the text is not as it was last drawn, and `grown` that there is
    /// more of it.
    pub(super) fn follow_writing(&mut self, head: usize, changed: bool, grown: bool) {
        let Some(parsed) = self.parsed.as_ref() else {
            return;
        };
        let ix = parsed
            .parts
            .partition_point(|part| part.source.end <= head)
            .min(parsed.parts.len().saturating_sub(1));
        let Some(part) = parsed.parts.get(ix) else {
            return;
        };
        let inside = matches!(part.kind, Kind::Picture | Kind::Diagram)
            && (part.content.start..=part.content.end).contains(&head);
        // The space is kept while its markdown is only half written, and is no picture's.
        self.mount = self
            .mount
            .filter(|mount| mount.at == part.content.start && head >= mount.at);
        if !inside {
            self.writing = None;
            self.settle &= part.pending;
            return;
        }
        let still = !changed && self.seen == Some(head);
        if self.settle {
            self.writing = None;
            self.settle = part.pending;
        } else if self.writing != Some(part.content.start) {
            let was_written = self
                .seen
                .is_some_and(|seen| self.frame.borrow().raw_at(seen).is_some());
            // Lines cut from above a picture leave the caret at its start, and it was
            // not written there. Taking a character from the end of its markdown was.
            let typed = still || grown || (changed && head > part.content.start);
            self.writing = (was_written && typed).then_some(part.content.start);
        }
    }

    /// What is to be selected in place of `selection`, so that a picture is never
    /// partly selected and the caret is never out of sight in its markdown.
    pub(super) fn whole_pictures(
        &self,
        selection: &Range<usize>,
        reversed: bool,
    ) -> Option<(Range<usize>, bool)> {
        if selection.is_empty() {
            let (_, part) = self.picture_part(selection.start)?;
            return (!part.content.is_empty()).then(|| (part.content.clone(), false));
        }
        let inside = |offset: usize| {
            self.picture_part(offset)
                .map(|(_, part)| part.content.clone())
                .filter(|content| content.start < offset && offset < content.end)
        };
        let mut wanted = selection.clone();
        if let Some(content) = inside(selection.start) {
            // The caret going back out of the picture leaves it; going in takes it.
            let leaving = reversed && self.seen.is_some_and(|seen| seen < selection.start);
            wanted.start = if leaving { content.end } else { content.start };
        }
        if let Some(content) = inside(selection.end) {
            let leaving = !reversed && self.seen.is_some_and(|seen| seen > selection.end);
            wanted.end = if leaving { content.start } else { content.end };
        }
        wanted.end = wanted.end.max(wanted.start);
        (wanted != *selection).then_some((wanted, reversed))
    }

    /// The one picture that is selected and nothing else, and its place among the parts.
    pub(super) fn picture_selected(&self, cx: &App) -> Option<(usize, Range<usize>)> {
        let selection = self.editor.read(cx).selected_range();
        let (ix, part) = self.picture_part(selection.start)?;
        (part.content == selection && !selection.is_empty()).then_some((ix, selection))
    }

    /// The same, while the note has the keyboard and not the bar.
    pub(super) fn picture_with_keys(
        &self,
        window: &Window,
        cx: &App,
    ) -> Option<(usize, Range<usize>)> {
        self.editor
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
            .then(|| self.picture_selected(cx))
            .flatten()
            .filter(|_| self.fresh(cx))
    }

    /// The picture drawn at the height of `position`.
    pub(super) fn picture_at(&self, position: gpui_kit::Point<Pixels>) -> Option<Range<usize>> {
        let frame = self.frame.borrow();
        let part = frame
            .parts
            .iter()
            .find(|part| part.bounds.top() <= position.y && position.y < part.bounds.bottom())?;
        let (_, found) = self.picture_part(part.content.start)?;
        (found.content == part.content).then(|| part.content.clone())
    }

    pub(super) fn select_picture(&mut self, content: Range<usize>, cx: &mut Context<Self>) {
        self.placed = Some(content.end);
        self.affinity = CaretAffinity::Downstream;
        self.column = None;
        self.editor.update(cx, |editor, cx| {
            editor.set_selected_range(content, cx);
        });
        cx.notify();
    }

    /// The caret off the picture that is selected, to the block after it or before it.
    /// Says whether a picture was selected.
    pub(super) fn step_off(
        &mut self,
        down: bool,
        by_row: bool,
        extend: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.describing(window, cx) {
            return false;
        }
        self.take_pictures(cx);
        let Some((ix, content)) = self.picture_with_keys(window, cx) else {
            return false;
        };
        let target = {
            let frame = self.frame.borrow();
            let next = frame.beside(ix, down);
            match next.and_then(|next| Some((next, frame.parts.get(next)?))) {
                Some((next, _)) if by_row => {
                    let x = self
                        .column
                        .or_else(|| frame.parts.get(ix).map(|part| part.bounds.left()))
                        .unwrap_or_default();
                    let hit = frame.enter(next, x, down);
                    Some((hit.offset, hit.affinity, Some(x)))
                }
                Some((_, part)) => {
                    let to = if down {
                        part.content.start
                    } else {
                        part.content.end
                    };
                    Some((to, CaretAffinity::Downstream, None))
                }
                // Nothing on that side: the picture stays selected.
                None => None,
            }
        };
        if let Some((to, affinity, column)) = target {
            if extend {
                // The picture stays in what is selected, whichever way it grows.
                self.editor.update(cx, |editor, cx| {
                    editor.set_selected_range_with_direction(content, !down, cx);
                });
            }
            self.move_to(to, affinity, extend, cx);
            self.column = column;
            cx.notify();
        }
        true
    }

    /// Starts a line below the picture that is selected, or above it, for what is about
    /// to be typed or pasted, which is not to take the picture's place. Says whether one
    /// was selected.
    pub(super) fn line_beside(
        &mut self,
        below: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.take_pictures(cx);
        let Some((_, content)) = self.picture_with_keys(window, cx) else {
            return false;
        };
        let at = if below { content.end } else { content.start };
        self.editor.update(cx, |editor, cx| {
            let text = editor.value();
            // A card with no picture is a link, which is one only while it has a
            // paragraph to itself.
            let words =
                text[content.clone()].starts_with('[') && !text[content.clone()].starts_with("[!");
            let ending = match (text.contains("\r\n"), words) {
                (true, true) => "\r\n\r\n",
                (true, false) => "\r\n",
                (false, true) => "\n\n",
                (false, false) => "\n",
            };
            editor.set_selected_range(at..at, cx);
            editor.replace_text_in_range(None, ending, window, cx);
            if !below {
                editor.set_selected_range(at..at, cx);
            }
        });
        cx.notify();
        true
    }

    /// A deletion that would run a line of text and a picture's line together, and so
    /// take the picture's markdown apart, selects the picture instead. Says whether it
    /// did.
    pub(super) fn delete_reaches_picture(
        &mut self,
        forward: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.editor.read(cx).focus_handle(cx).is_focused(window) {
            return false;
        }
        self.take_pictures(cx);
        let editor = self.editor.read(cx);
        let selection = editor.selected_range();
        if !selection.is_empty() || !self.fresh(cx) {
            return false;
        }
        let text = editor.value();
        let Some(beside) = inline::over_line_break(&text, selection.start, forward) else {
            return false;
        };
        let Some(content) = self
            .picture_part(beside)
            .map(|(_, part)| part.content.clone())
        else {
            return false;
        };
        if text[inline::line_at(&text, selection.start)]
            .trim()
            .is_empty()
        {
            // An empty line goes, and leaves the picture's line whole and selected.
            self.settle();
            return false;
        }
        self.select_picture(content, cx);
        true
    }

    /// Keeps the bar for the picture that is selected, and drops it with the selection.
    pub(super) fn keep_about(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((ix, at)) = self.picture_selected(cx) else {
            self.about = None;
            return;
        };
        let Some((alt, address, card, written)) = self.parsed.as_ref().and_then(|parsed| {
            let block = picture(&parsed.parts.get(ix)?.node)?;
            let written = parsed.text.get(at.clone())?.to_owned();
            Some((
                block.alt.clone(),
                block.address.clone(),
                block.clip.is_some() || shown(&block.address).is_file(),
                SharedString::from(written),
            ))
        }) else {
            // A diagram, which has a bar of its own.
            self.about = None;
            return;
        };
        if let Some(about) = &mut self.about
            && about.written == written
        {
            about.at = at;
            return;
        }
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(lang::common::description())
                .default_value(alt)
        });
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => this.describe(true, window, cx),
                InputEvent::Blur => this.describe(false, window, cx),
                _ => {}
            },
        );
        self.about = Some(About {
            at,
            written,
            address,
            card,
            input,
            _subscription: subscription,
        });
    }

    /// Writes the description in the bar into the note. With `back` the keyboard goes
    /// back to the note, with the picture still selected; without, it has gone somewhere
    /// else already and what is selected there stays selected.
    fn describe(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some((at, written, input)) = self
            .about
            .as_ref()
            .map(|about| (about.at.clone(), about.written.clone(), about.input.clone()))
        else {
            return;
        };
        let described = images::described(&written, &input.read(cx).value());
        let (text, selection, reversed) = {
            let editor = self.editor.read(cx);
            (
                editor.value(),
                editor.selected_range(),
                editor.is_selection_reversed(),
            )
        };
        // The note may have changed under the bar, as it does when it is synced.
        let current = text.get(at.clone()) == Some(written.as_ref());
        if let Some(new) = described.filter(|new| current && *new != *written) {
            let end = at.start + new.len();
            let moved = |offset: usize| {
                if offset >= at.end {
                    offset - at.end + end
                } else {
                    offset.min(end)
                }
            };
            let after = if back || selection == at {
                at.start..end
            } else {
                moved(selection.start)..moved(selection.end)
            };
            let units = inline::to_utf16(&text, at.start)..inline::to_utf16(&text, at.end);
            self.settle();
            self.in_view = true;
            self.editor.update(cx, |editor, cx| {
                editor.replace_text_in_range(Some(units), &new, window, cx);
                editor.set_selected_range_with_direction(after, reversed, cx);
            });
            if let Some(about) = &mut self.about {
                about.at = at.start..end;
                about.written = new.into();
            }
        }
        if back {
            self.editor
                .update(cx, |editor, cx| editor.focus(window, cx));
        }
        cx.notify();
    }

    /// The keyboard to the description in the bar.
    pub(super) fn focus_description(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dismissed_bar = false;
        self.keep_about(window, cx);
        if let Some(about) = &self.about {
            about.input.update(cx, |input, cx| {
                input.select_all(window, cx);
                input.focus(window, cx);
            });
        }
        cx.notify();
    }

    /// Whether the keyboard is in a field on a bar, whose keys the note does not take.
    pub(super) fn describing(&self, window: &Window, cx: &App) -> bool {
        self.about
            .as_ref()
            .is_some_and(|about| about.input.focus_handle(cx).is_focused(window))
            || self.writing_field(window, cx)
            || self.is_linking(window, cx)
    }

    /// The keyboard back to the note, leaving the description as it was.
    pub(super) fn leave_description(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.about = None;
        self.editor
            .update(cx, |editor, cx| editor.focus(window, cx));
        cx.notify();
    }

    /// Shows the markdown of the picture that is selected until the caret leaves it.
    pub(super) fn edit_picture_markdown(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let selection = self.editor.read(cx).selected_range();
        // The bar's place is right even when its description has only now been written.
        let Some(content) = self
            .about
            .take()
            .map(|about| about.at)
            .filter(|at| *at == selection)
        else {
            return;
        };
        self.settle = false;
        self.mount = self.mount_for(content.start);
        self.writing = Some(content.start);
        self.editor
            .update(cx, |editor, cx| editor.focus(window, cx));
        self.move_to(content.end, CaretAffinity::Downstream, false, cx);
        cx.notify();
    }

    /// The space the picture that begins at `at` has now.
    fn mount_for(&self, at: usize) -> Option<Mount> {
        let (ix, part) = self.picture_part(at)?;
        let block = picture(&part.node)?.at;
        let drawn = self.places.place_of(block)?;
        let frame = self.frame.borrow();
        let bounds = frame.parts.get(ix)?.bounds;
        // In a picture whose top is out of sight the markdown is put further down, or
        // the view would have to scroll to it.
        let seen = frame.viewport.top() + px(super::BAR_ROOM) - drawn.top();
        let lowest = drawn.size.height - px(MOUNT_LEAST);
        Some(Mount {
            at,
            height: bounds.size.height,
            picture: drawn.size,
            inset: seen.min(lowest).max(px(MOUNT_PADDING)),
        })
    }

    /// Back from the markdown to the picture, which is then selected. Says whether it was
    /// a picture's markdown that was shown in its space.
    pub(super) fn leave_markdown(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(at) = self.mount.map(|mount| mount.at).filter(|_| self.fresh(cx)) else {
            return false;
        };
        let Some(content) = self.parsed.as_ref().and_then(|parsed| {
            let part = parsed.parts.iter().find(|part| part.content.start == at)?;
            (part.kind == Kind::Picture && !part.pending).then(|| part.content.clone())
        }) else {
            return false;
        };
        self.mount = None;
        self.writing = None;
        // The caret has not moved, which would look as if the markdown were still wanted.
        self.settle();
        self.in_view = true;
        self.select_picture(content, cx);
        true
    }

    /// The bar itself: the description, and what can be done with the picture.
    pub(super) fn about_bar(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let about = self.about.as_ref()?;
        let file = self
            .workspace
            .read_with(cx, |workspace, _| {
                workspace.note_folder.file(&about.address)
            })
            .ok()
            .flatten()
            // A card's button opens the file, or shows it in Finder.
            .filter(|_| !about.card);
        let (hover, pressed) = (palette.hover, palette.pressed);
        let button = move |id: &'static str, name: &'static str| {
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(name)
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .min_w(px(26.))
                .h(px(26.))
                .px(px(7.))
                .rounded(px(6.))
                .whitespace_nowrap()
                .hover(move |button| button.bg(hover))
                .active(move |button| button.bg(pressed))
        };
        let act = |action: Box<dyn Action>| {
            cx.listener(
                move |this: &mut Self, _: &gpui_kit::MouseDownEvent, window, cx| {
                    // The description is written first. The actions are the note's, which
                    // this gives the keyboard back to.
                    this.describe(true, window, cx);
                    let action = action.boxed_clone();
                    window.defer(cx, move |window, cx| window.dispatch_action(action, cx));
                    cx.stop_propagation();
                },
            )
        };
        Some(
            floating("inline-picture", palette)
                .flex()
                .items_center()
                .gap(px(2.))
                .p(px(3.))
                .child(
                    div().w(px(190.)).pl(px(8.)).pr(px(4.)).child(
                        Input::new(&about.input)
                            .aria_label(lang::common::description())
                            .appearance(false)
                            .bordered(false)
                            .px_0()
                            .py_0()
                            .h_5()
                            .text_size(px(12.5)),
                    ),
                )
                .child(div().w(px(1.)).h(px(16.)).mx(px(3.)).bg(palette.hairline))
                .when_some(file, |bar, path| {
                    bar.child(
                        button("inline-picture-reveal", lang::common::show_in_finder())
                            .on_mouse_down(
                                MouseButton::Left,
                                act(Box::new(RevealInFinder { path })),
                            )
                            .child(lang::common::show_in_finder()),
                    )
                })
                .child(
                    button("inline-picture-markdown", lang::common::markdown())
                        .tooltip(tip::plain(lang::inline::edit_its_markdown()))
                        .on_mouse_down(MouseButton::Left, act(Box::new(EditImageMarkdown)))
                        .child(lang::common::markdown()),
                )
                .child(
                    button(
                        "inline-picture-remove",
                        lang::common::remove_from_the_note(),
                    )
                    .tooltip(tip::with_key(
                        lang::common::remove_from_the_note(),
                        "backspace",
                    ))
                    .on_mouse_down(MouseButton::Left, act(Box::new(Backspace)))
                    .child(icon(Icon::Trash, 13., palette.secondary)),
                )
                .into_any_element(),
        )
    }

    /// Where the caret goes from a picture that holds the end of a selection at `head`,
    /// up or down a row, or as far as `rows`. A picture is one row, however tall.
    pub(super) fn past_picture(
        &mut self,
        head: usize,
        down: bool,
        rows: Option<Pixels>,
    ) -> Option<(usize, CaretAffinity)> {
        let (ix, content) = self
            .picture_part(head)
            .map(|(ix, part)| (ix, part.content.clone()))?;
        let frame = self.frame.borrow();
        let bounds = frame.parts.get(ix)?.bounds;
        let column = *self.column.get_or_insert(bounds.left());
        if let Some(rows) = rows {
            let y = bounds.center().y + if down { rows } else { -rows };
            let hit = frame.hit(point(column, y))?;
            return Some((hit.offset, hit.affinity));
        }
        // From the near side of it to the far side, and from there to the next block.
        let far = if down { content.end } else { content.start };
        if head != far {
            return Some((far, CaretAffinity::Downstream));
        }
        let next = if down {
            Some(ix + 1).filter(|next| *next < frame.parts.len())
        } else {
            ix.checked_sub(1)
        }?;
        let hit = frame.enter(next, column, down);
        Some((hit.offset, hit.affinity))
    }

    /// Which parts are pictures that `selection` touches, and where the picture itself is
    /// in each, by the place its block has in the reader's record.
    pub(super) fn ringed(&self, selection: &Range<usize>) -> Vec<(usize, usize)> {
        let Some(parsed) = self.parsed.as_ref().filter(|_| !selection.is_empty()) else {
            return Vec::new();
        };
        parsed
            .parts
            .iter()
            .enumerate()
            .filter(|(_, part)| self.stays_drawn(part))
            .filter(|(_, part)| {
                selection.start < part.content.end && selection.end > part.content.start
            })
            .filter_map(|(ix, part)| {
                let at = picture(&part.node).map(|picture| picture.at);
                Some((ix, at.or_else(|| Some(diagram(&part.node)?.at))?))
            })
            .collect()
    }

    /// Whether a part is a picture that is drawn whatever the caret does.
    pub(super) fn stays_drawn(&self, part: &Part) -> bool {
        let start = part.content.start;
        match part.kind {
            Kind::Picture => !part.pending && self.writing != Some(start),
            // One that has just been changed by its parts is drawn as it was until the
            // note has been read again.
            Kind::Diagram => {
                let changing = self.board.as_ref().is_some_and(|board| board.is_at(start));
                (!part.pending || changing) && self.writing != Some(start)
            }
            _ => false,
        }
    }
}

/// How far in the markdown is from the edges of the box it is shown in.
const MOUNT_PADDING: f32 = 14.;
/// The least height that has room for the box, and the least width of the box.
const MOUNT_LEAST: f32 = 54.;
const MOUNT_WIDTH: f32 = 320.;

/// How far outside a picture its ring is, how thick it is, and how round.
const RING_GAP: f32 = 3.;
const RING_WIDTH: f32 = 2.;
const RING_CORNER: f32 = 8.;

/// The ring round a picture that is selected.
pub(super) fn paint_ring(picture: Bounds<Pixels>, colour: Hsla, window: &mut Window) {
    window.paint_quad(
        outline(picture.dilate(px(RING_GAP)), colour, BorderStyle::Solid)
            .corner_radii(px(RING_CORNER))
            .border_widths(px(RING_WIDTH)),
    );
}

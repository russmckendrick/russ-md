//! The inline editing style (the plan, section 5.2; the design document, section 6.3):
//! the note drawn block by block as the read view draws it, with the block the caret is
//! in showing its markdown.
//!
//! The markdown stays the document, and the document stays where the source editor
//! keeps it: in GPUI Kit's editor state. That state is in the tree here too, out of
//! sight and with the keyboard, so typing, deleting, the clipboard, undo and the
//! movement of the caret by character and by word are the source editor's own, and so
//! are saving, spell checking and everything else the workspace hangs on that state.
//! What is here is the other half: drawing the note through GPUI Kit's `editor_host`,
//! which lays out and paints blocks and says where their text went; the caret and the
//! selection drawn over that; the mouse; the moves that depend on how the text is laid
//! out (up, down, the ends of a row, a page); and telling macOS where the text is while
//! an input method composes.
//!
//! [`Alignment`] maps the parser's byte spans back to the note, estimating only
//! where the renderer has no span. It decides where a click lands and
//! where a found word is marked, never what the note holds.

mod diagrams;
mod pictures;

use russmd_core::lang;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::Range;
use std::panic::Location;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{
    Anchor as Corner, AnyElement, App, AppContext, AvailableSpace, Bounds, Context, Element,
    ElementId, ElementInputHandler, Entity, EntityInputHandler, FocusHandle, Focusable,
    GlobalElementId, Hsla, InspectorElementId, InteractiveElement, IntoElement, LayoutId,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point,
    Render, Role, ScrollHandle, SharedString, StatefulInteractiveElement, Style, Styled,
    Subscription, Task, TextStyleRefinement, UTF16Selection, UnderlineStyle, WeakEntity, Window,
    anchored,
    base::Scrollbar,
    base::text::{
        MarkdownExtensions,
        editor_host::{
            BlockNode, Caret, CaretAffinity, CodeBlock, ColumnAlign, FlowPosition, InlineNode,
            LeafGeometry, Paragraph, RenderContext, Table, TextMark, collect_leaf_geometry,
            parse_markdown, parse_with_footnotes,
        },
    },
    component::input::{
        Backspace, Copy, Cut, Delete, DeleteToNextWordEnd, DeleteToPreviousWordStart, Editor,
        EditorState, Enter, Escape, IndentInline, MoveDown, MoveEnd, MoveHome, MoveLeft,
        MovePageDown, MovePageUp, MoveRight, MoveToNextWord, MoveToPreviousWord, MoveUp,
        OutdentInline, Paste, Redo, SelectToEndOfLine, SelectToStartOfLine, Undo,
    },
    deferred, div, fill, point,
    prelude::FluentBuilder,
    px, relative, size,
};
use lsp_types::CompletionItem;
use russmd_core::copied;
use russmd_core::embed::{self, Embeds};
use russmd_core::formatting;
use russmd_core::inline::{self, Alignment};
use russmd_core::markdown::{self, Scan};
use russmd_core::markup;
use russmd_core::paragraph::DIMMED;
use russmd_core::passage;
use russmd_core::reading::{self, ReadSource};
use russmd_core::sketch::{Edit, Spot};
use russmd_core::table;

use super::folding::{self, Folding};
use super::format_bar;
use super::linking::Linked;
use super::{Mode, Workspace, rich};
use crate::actions::{
    AddToDiagram, ChooseInDiagram, DescribeImage, EditCode, EditDiagramDetails, EditDiagramLabel,
    EditDiagramSource, EditImageMarkdown, MoveDiagramPartDown, MoveDiagramPartUp, NewTableRow,
    NextListItem, NextTableCell, OpenClip, OpenFile, OpenLink, PasteWithFormatting,
    PreviousTableCell, RemoveDiagramPart, ReverseDiagramLine,
};
use crate::session::Session;
use crate::theme::{NoteType, Palette, SANS};
use crate::{menus, motion, reader};

const CARET_WIDTH: f32 = 1.5;
/// How far inside the edge of the view the caret is kept when the view scrolls to it.
const REVEAL_MARGIN: f32 = 28.;
/// How far inside the top of the view a selection is kept when the view scrolls up to
/// it: room for the formatting bar above its first row, which would cover the row
/// otherwise. The bar's foot is this less the gap between it and the row.
const BAR_ROOM: f32 = 48.;
/// How long the pointer rests on a link before the link's popover comes up.
const HOVER_DELAY: Duration = Duration::from_millis(500);
/// How long the popover stays once the pointer has left it and its link, which is the
/// time there is to move from one to the other.
const HOVER_GRACE: Duration = Duration::from_millis(280);
/// The most characters of an address the popover shows.
const ADDRESS_LENGTH: usize = 56;

/// What kind of block a part of the note is, which decides how its markdown is drawn
/// while it is being edited.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Text,
    Heading(u8),
    /// Fenced or indented code.
    Code,
    /// Drawn as the read view draws it, a row of its tags as chips with its other fields
    /// below, or nothing when it has neither, and shown as written while the caret is in it.
    FrontMatter,
    /// Text that no drawn block covers: a link's definition, an HTML comment, or a
    /// footnote that nothing cites, none of which the read view draws. It always shows
    /// its markdown, where it is written.
    Loose,
    /// HTML that is tags and nothing else and draws nothing, such as a `<div>` round a
    /// README's heading. It takes no room until the caret is in it.
    Wrapper,
    /// A table, which stays a grid while the caret is in it, each cell showing its own
    /// markdown (the plan, section 3.16).
    Table,
    /// An image or a file with a line to itself, which stays drawn and is selected whole
    /// (the plan, section 3.21, and [`pictures`]).
    Picture,
    /// A Mermaid diagram that draws, which stays drawn too, and whose parts can be
    /// changed where they are (the plan, section 3.26, and [`diagrams`]).
    Diagram,
}

#[derive(Clone)]
struct Code {
    text: SharedString,
    lang: Option<SharedString>,
}

struct Leaf {
    key: u64,
    /// Where in the note the leaf's markdown begins.
    base: usize,
    align: Arc<Alignment>,
    /// The `[ ]` or `[x]` of the task this leaf is the text of.
    task: Option<Range<usize>>,
    links: Links,
    /// The leaf is a code block: its code.
    code: Option<Code>,
}

/// The links in a drawn leaf: the bytes of its drawn text each covers, and its address.
type Links = Arc<Vec<(Range<usize>, SharedString)>>;

/// One block of the note and the blank lines after it. The parts are in order and cover
/// the whole text, so every offset is in exactly one.
struct Part {
    source: Range<usize>,
    /// The block itself.
    content: Range<usize>,
    kind: Kind,
    /// The block as the read view draws it, its leaves keyed.
    node: BlockNode,
    leaves: Vec<Leaf>,
    /// The key of the one leaf the block is while it shows its markdown.
    raw_key: u64,
    pending: bool,
}

pub(super) struct Parsed {
    tables: table::TableIndex,
    text: SharedString,
    parts: Vec<Part>,
    targets: HashMap<SharedString, usize>,
    /// What the notes this one shows said when it was read ([`Embeds::stamp`]).
    shows: u64,
}

pub(super) const LARGE_NOTE: usize = 32 * 1024;
/// The first changed byte for same-length replacements such as a task
/// toggled without moving the caret. Compare unchanged runs in bulk.
pub(super) fn difference(old: &str, new: &str) -> Option<usize> {
    let a = old.as_bytes();
    let b = new.as_bytes();
    let base = a.chunks(64).zip(b.chunks(64)).position(|(a, b)| a != b)? * 64;
    Some(base + a[base..].iter().zip(&b[base..]).position(|(a, b)| a != b)?)
}

impl Parsed {
    /// Whether what is selected is markdown and not what is drawn from it: a mark, the
    /// address of a link, the language of a code block, or the source of a formula.
    fn is_markdown(&self, selection: &Range<usize>, literal: &[Range<usize>]) -> bool {
        let ix = self
            .parts
            .partition_point(|part| part.source.end <= selection.start)
            .min(self.parts.len().saturating_sub(1));
        if let Some(part) = self.parts.get(ix)
            && selection.end <= part.source.end
        {
            let drawn = part.leaves.iter().any(|leaf| {
                let from = selection.start.max(leaf.base) - leaf.base;
                let to = selection.end.max(leaf.base) - leaf.base;
                !leaf.align.drawn_range(&(from..to)).is_empty()
            });
            // Code is drawn without its fences, which are written in while they are shown.
            let on_fence = part.kind == Kind::Code
                && selection.end < part.content.end
                && part
                    .leaves
                    .first()
                    .is_some_and(|leaf| selection.start < leaf.base);
            if !drawn && !part.pending || on_fence {
                return true;
            }
        }
        // Only the ends can be in a mark, however much is between them.
        [selection.start, selection.end].iter().any(|at| {
            let spans = markup::around(&self.text, &(*at..*at), literal);
            markup::is_on_marks(selection, &spans)
        })
    }

    #[cfg(test)]
    fn new(text: SharedString, extensions: &Arc<MarkdownExtensions>) -> Self {
        Self::with(text, extensions, &Embeds::default())
    }

    pub(super) fn with(
        text: SharedString,
        extensions: &Arc<MarkdownExtensions>,
        embeds: &Embeds,
    ) -> Self {
        let tables = table::TableIndex::new(&text);
        let mut targets = HashMap::new();
        let parts = parts(&text, extensions, embeds, &mut targets, &tables, 1);
        Self {
            shows: embeds.stamp(&text),
            tables,
            text,
            parts,
            targets,
        }
    }

    /// A checkbox changes a single byte. Recognise the same edit from a
    /// mouse click, a keyboard command or redo, even far from the caret.
    fn flipped(&self, text: &str) -> Option<usize> {
        if text.len() != self.text.len() {
            return None;
        }
        let a = self.text.as_bytes();
        let b = text.as_bytes();
        let at = difference(&self.text, text)?;
        let marker = at.checked_sub(1)?;
        let part = self
            .parts
            .get(self.parts.partition_point(|p| p.source.end <= marker))?;
        (matches!((a[at], b[at]), (b' ', b'x' | b'X') | (b'x' | b'X', b' '))
            && a[at + 1..] == b[at + 1..]
            && part
                .leaves
                .iter()
                .any(|l| l.task.as_ref().is_some_and(|r| r.start == marker)))
        .then_some(marker)
    }

    /// Rebuild a standalone task list with its original leaf keys. References
    /// and footnotes can depend on other blocks, so leave those to the full parse.
    fn refresh_list(
        &mut self,
        text: &SharedString,
        marker: usize,
        extensions: &Arc<MarkdownExtensions>,
    ) -> bool {
        let ix = self.parts.partition_point(|p| p.source.end <= marker);
        let part = &mut self.parts[ix];
        let start = part.source.start;
        let body = &text[part.source.clone()];
        if !matches!(part.node, BlockNode::List { .. })
            || body.lines().any(|line| {
                !line.trim().is_empty()
                    && !matches!(line.get(..6), Some("- [ ] " | "- [x] " | "- [X] "))
            })
            || body
                .lines()
                .any(|line| line.get(6..).is_some_and(|s| s.contains('[')))
        {
            return false;
        }
        let body = SharedString::from(body.to_owned());
        let mut blocks = parts(
            &body,
            extensions,
            // A list has none: one that is shown is a block of its own.
            &Embeds::default(),
            &mut HashMap::new(),
            &table::TableIndex::new(&body),
            part.leaves[0].key - 1,
        );
        if blocks.len() != 1 {
            return false;
        }
        let mut local = blocks.remove(0);
        if local.content != (part.content.start - start..part.content.end - start)
            || !local
                .leaves
                .iter()
                .map(|l| l.key)
                .eq(part.leaves.iter().map(|l| l.key))
        {
            return false;
        }
        for leaf in &mut local.leaves {
            leaf.base += start;
            if let Some(range) = &mut leaf.task {
                range.start += start;
                range.end += start;
            }
        }
        part.node = local.node;
        part.leaves = local.leaves;
        self.text = text.clone();
        true
    }

    /// The active block already displays its source. Keep it that way until
    /// the reader has checked the whole revision for non-local effects such
    /// as changes to fences and reference links. Verify both seams first.
    fn stage(&mut self, text: &SharedString, at: usize) -> bool {
        let current = self
            .parts
            .partition_point(|p| p.source.end <= at)
            .min(self.parts.len() - 1);
        let delta = text.len() as isize - self.text.len() as isize;
        // Backspace at the start of a line and forward delete at its end
        // can join two neighbouring blocks. Stage them as one source run.
        let mut ix = current;
        if ix > 0
            && (at == self.parts[ix].source.start && delta < 0
                || text.get(..self.parts[ix].source.start)
                    != self.text.get(..self.parts[ix].source.start))
        {
            ix -= 1;
        }
        let block = &self.parts[ix];
        if block.kind == Kind::FrontMatter
            || text.get(..block.content.start) != self.text.get(..block.content.start)
        {
            return false;
        }
        let Some((last, end)) =
            (current..=(current + 1).min(self.parts.len() - 1)).find_map(|last| {
                let tail = self.parts[last].source.end;
                let end = tail.checked_add_signed(delta)?;
                (end >= block.content.start
                    && text.get(end..) == self.text.get(tail..)
                    && (last + 1 == self.parts.len()
                        || (end > block.content.start && text[..end].ends_with('\n'))))
                .then_some((last, end))
            })
        else {
            return false;
        };
        if ix != last && self.parts[ix..=last].iter().any(|p| p.kind == Kind::Table) {
            return false;
        }
        let old = block.source.start..self.parts[last].source.end;
        let body = &text[block.content.start..end];
        let content_end = block.content.start + body.trim_end_matches(['\r', '\n']).len();
        let table = block.kind == Kind::Table;
        if !self
            .tables
            .replace_block(old.clone(), &text[old.start..end], table)
        {
            return false;
        }
        self.parts.drain(ix + 1..=last);
        let block = &mut self.parts[ix];
        block.source.end = end;
        block.content.end = content_end;
        block.leaves.clear();
        self.targets.retain(|_, pos| {
            if old.contains(pos) {
                return false;
            }
            if *pos >= old.end {
                *pos = pos.saturating_add_signed(delta);
            }
            true
        });
        if delta != 0 {
            let shift = |r: &mut Range<usize>| {
                r.start = r.start.saturating_add_signed(delta);
                r.end = r.end.saturating_add_signed(delta);
            };
            for part in &mut self.parts[ix + 1..] {
                shift(&mut part.source);
                shift(&mut part.content);
                for leaf in &mut part.leaves {
                    leaf.base = leaf.base.saturating_add_signed(delta);
                    if let Some(task) = &mut leaf.task {
                        shift(task);
                    }
                }
            }
        }
        self.parts[ix].pending = true;
        self.text = text.clone();
        true
    }
}

/// A part as the last frame drew it.
struct Shown {
    bounds: Bounds<Pixels>,
    source: Range<usize>,
    content: Range<usize>,
    /// The part showed its markdown: it is one leaf, and this is the stretch shown.
    raw: Option<Range<usize>>,
    /// The part is a table drawn as a grid while it is edited: each leaf is a cell, and
    /// shows the note's text from its base as it is written.
    grid: bool,
    /// It is under a folded heading and draws nothing.
    hidden: bool,
    leaves: Vec<ShownLeaf>,
}

struct ShownLeaf {
    key: u64,
    base: usize,
    align: Arc<Alignment>,
    task: Option<Range<usize>>,
    links: Links,
}

/// A link in a drawn block, found under the pointer.
#[derive(Clone, PartialEq)]
struct LinkHit {
    /// The leaf it is in, and the bytes of the leaf's drawn text it covers.
    key: u64,
    range: Range<usize>,
    address: SharedString,
    /// Where its text begins in the note.
    source: usize,
}

/// The notes offered while the target of a wiki link is typed.
struct Offer {
    /// Where the caret was when they were found.
    at: usize,
    items: Vec<CompletionItem>,
    selected: usize,
}

/// A link the pointer is on, or has just left for the popover.
struct Hover {
    link: LinkHit,
    /// The pointer has rested long enough: the popover is up.
    shown: bool,
    over_link: bool,
    over_popover: bool,
    /// Another link the pointer is on while the popover is up, whose own popover waits
    /// until this one has gone.
    next: Option<LinkHit>,
    _timer: Task<()>,
}

/// Where something that floats over the note is put: under the caret, or under a place
/// in a drawn leaf.
enum Pin {
    /// A list of this height, under the caret or over it.
    Caret {
        height: Pixels,
    },
    Leaf {
        key: u64,
        index: usize,
    },
    /// Over what is selected in the note, where the blocks show it.
    Above(Range<usize>),
    /// Over a picture, by its part's place in the note.
    Picture(usize),
    /// On a part of a diagram: the diagram's place in the reader's record, where the
    /// part is in a drawing of `size`, and how wide the thing is.
    Piece {
        place: usize,
        spot: Spot,
        size: (f32, f32),
        width: Pixels,
    },
}

/// What the last frame drew, which the keys and the mouse are answered from. Places in
/// it are in the window's coordinates and are good until the next frame.
#[derive(Default)]
struct Frame {
    rem: Pixels,
    length: usize,
    parts: Vec<Shown>,
    leaves: HashMap<u64, LeafGeometry>,
    viewport: Bounds<Pixels>,
}

/// A place in the note found from a place in the window.
struct Hit {
    offset: usize,
    /// The actual character under a click. The nearest insertion point may
    /// instead be on the far side of the last letter of a word.
    character: usize,
    affinity: CaretAffinity,
    /// The point is on the box of this task.
    task: Option<Range<usize>>,
}

/// What is painted behind the text of a leaf, and where in it.
type Tints = Vec<(Range<usize>, Hsla)>;

/// A place in the note, found in the last frame.
struct Spotted<'a> {
    part: usize,
    leaf: &'a ShownLeaf,
    /// Where it is in the text of the leaf.
    index: usize,
    geometry: &'a LeafGeometry,
}

impl ShownLeaf {
    /// Where the markdown that it shows ends in the note.
    fn end(&self) -> usize {
        self.base + self.align.to_source(self.align.drawn_len())
    }
}

impl Frame {
    /// The part that holds `offset`.
    fn part_at(&self, offset: usize) -> Option<usize> {
        let found = self.parts.partition_point(|part| part.source.end <= offset);
        if found < self.parts.len() {
            Some(found)
        } else {
            self.parts.len().checked_sub(1)
        }
    }

    /// The leaf that shows the markdown at `offset`, where it was laid out, and the index of
    /// `offset` in it. In a table it is the cell whose text holds `offset`, and in a list the
    /// item. `None` if the block was out of sight, or has no text of its own.
    fn place_at(&self, offset: usize) -> Option<Spotted<'_>> {
        let ix = self.part_at(offset)?;
        let part = &self.parts[ix];
        let leaf = if part.grid {
            part.leaves
                .iter()
                .find(|leaf| leaf.base <= offset && offset <= leaf.end())?
        } else if part.raw.is_some() {
            part.leaves.first()?
        } else {
            let after = part.leaves.partition_point(|leaf| leaf.base <= offset);
            part.leaves.get(after.saturating_sub(1))?
        };
        let geometry = self.leaves.get(&leaf.key)?;
        let index = leaf.align.to_drawn(offset.saturating_sub(leaf.base));
        Some(Spotted {
            part: ix,
            leaf,
            index: index.min(geometry.len()),
            geometry,
        })
    }

    /// The same for a block that shows its markdown, or is a table drawn as a grid.
    fn raw_at(&self, offset: usize) -> Option<Spotted<'_>> {
        let place = self.place_at(offset)?;
        let part = &self.parts[place.part];
        (part.grid || part.raw.is_some()).then_some(place)
    }

    fn tick_box(&self, marker: usize) -> Option<Bounds<Pixels>> {
        if let Some(Spotted {
            index, geometry, ..
        }) = self.raw_at(marker + 1)
        {
            let from = geometry.position_for_index(index);
            let to = geometry.position_for_index((index + 1).min(geometry.len()));
            let side = self.rem * 0.9375;
            return Some(Bounds::new(
                point(
                    (from.x + to.x - side) / 2.,
                    from.y + (geometry.line_height() - side) / 2.,
                ),
                size(side, side),
            ));
        }
        let part = &self.parts[self.part_at(marker)?];
        let leaf = part
            .leaves
            .iter()
            .find(|l| l.task.as_ref().is_some_and(|r| r.start == marker))?;
        let geometry = self.leaves.get(&leaf.key)?;
        let bounds = geometry.bounds();
        Some(reader::task_box(
            Bounds::new(
                bounds.origin,
                size(bounds.size.width, geometry.line_height()),
            ),
            self.rem,
        ))
    }

    /// The place in the note that is drawn at `position`, or nearest it.
    fn hit(&self, position: Point<Pixels>) -> Option<Hit> {
        let ix = self
            .parts
            .iter()
            .position(|part| !part.hidden && position.y < part.bounds.bottom())
            .or_else(|| self.parts.iter().rposition(|part| !part.hidden))?;
        Some(self.hit_in(ix, position))
    }

    fn hit_in(&self, ix: usize, position: Point<Pixels>) -> Hit {
        let part = &self.parts[ix];
        // The leaf the point is in, or the one nearest above or below it.
        let nearest = part
            .leaves
            .iter()
            .filter_map(|leaf| Some((leaf, self.leaves.get(&leaf.key)?)))
            .min_by_key(|(_, geometry)| {
                let bounds = geometry.bounds();
                let away = if position.y < bounds.top() {
                    bounds.top() - position.y
                } else if position.y > bounds.bottom() {
                    position.y - bounds.bottom()
                } else {
                    px(0.)
                };
                // Of leaves side by side, as a table's cells are, the one across.
                let aside = if position.x < bounds.left() {
                    bounds.left() - position.x
                } else if position.x > bounds.right() {
                    position.x - bounds.right()
                } else {
                    px(0.)
                };
                (
                    (f32::from(away) * 16.) as i64,
                    (f32::from(aside) * 16.) as i64,
                )
            });
        let Some((leaf, geometry)) = nearest else {
            // A block with no text of its own, such as a rule or a diagram, or one that
            // is out of sight: its start, or its end from below its middle.
            let below = position.y > part.bounds.center().y;
            let offset = if below {
                part.content.end
            } else {
                part.content.start
            };
            return Hit {
                offset,
                character: offset,
                affinity: CaretAffinity::Downstream,
                task: None,
            };
        };
        let bounds = geometry.bounds();
        let row = Bounds::new(
            bounds.origin,
            size(bounds.size.width, geometry.line_height()),
        );
        let on_box = leaf.task.is_some() && reader::task_box(row, self.rem).contains(&position);
        let caret = geometry.caret_for_position(position);
        let index = if position.x < geometry.position_for_caret(caret).x {
            caret.index.saturating_sub(1)
        } else {
            caret.index
        };
        Hit {
            character: leaf.base + leaf.align.to_source(index),
            offset: leaf.base + leaf.align.to_source(caret.index),
            affinity: caret.affinity,
            task: leaf.task.clone().filter(|_| on_box),
        }
    }

    /// The link drawn under `position`, in a block that is drawn as the read view draws
    /// it. The nearest place a caret could be is known; the character under the pointer
    /// is the one after it if the pointer is to its right, and the one before it if not.
    fn link_at(&self, position: Point<Pixels>) -> Option<LinkHit> {
        let part = self
            .parts
            .iter()
            .find(|part| part.bounds.contains(&position))?;
        if part.raw.is_some() || part.grid {
            return None;
        }
        part.leaves.iter().find_map(|leaf| {
            if leaf.links.is_empty() {
                return None;
            }
            let geometry = self.leaves.get(&leaf.key)?;
            if !geometry.bounds().contains(&position) {
                return None;
            }
            let caret = geometry.caret_for_position(position);
            let at = geometry.position_for_caret(caret);
            if position.y < at.y || position.y > at.y + geometry.line_height() {
                return None;
            }
            let index = if position.x >= at.x {
                // Past the end of a row there is no character.
                if caret.affinity == CaretAffinity::Upstream {
                    return None;
                }
                caret.index
            } else {
                caret.index.checked_sub(1)?
            };
            let (range, address) = leaf
                .links
                .iter()
                .find(|(range, _)| range.contains(&index))?;
            Some(LinkHit {
                key: leaf.key,
                range: range.clone(),
                address: address.clone(),
                source: leaf.base + leaf.align.to_source(range.start),
            })
        })
    }

    /// The part above or below part `ix`, passing over what is folded.
    fn beside(&self, ix: usize, down: bool) -> Option<usize> {
        if down {
            (ix + 1..self.parts.len()).find(|&ix| !self.parts[ix].hidden)
        } else {
            (0..ix).rfind(|&ix| !self.parts[ix].hidden)
        }
    }

    /// The leaf of part `ix` that is next above or below the leaf called `key`. In a table
    /// the cells beside it are passed over.
    fn leaf_beside(&self, ix: usize, key: u64, down: bool) -> Option<&LeafGeometry> {
        let from = self.leaves.get(&key)?.bounds();
        let others = self.parts[ix]
            .leaves
            .iter()
            .filter_map(|leaf| self.leaves.get(&leaf.key));
        if down {
            others
                .filter(|other| other.bounds().top() >= from.bottom() - px(1.))
                .min_by_key(|other| (f32::from(other.bounds().top()) * 16.) as i64)
        } else {
            others
                .filter(|other| other.bounds().bottom() <= from.top() + px(1.))
                .max_by_key(|other| (f32::from(other.bounds().bottom()) * 16.) as i64)
        }
    }

    /// Where the caret goes when it comes into part `ix` from the part above it
    /// (`from_above`) or below it, keeping to the column `x`.
    fn enter(&self, ix: usize, x: Pixels, from_above: bool) -> Hit {
        let part = &self.parts[ix];
        let mut leaves = part
            .leaves
            .iter()
            .filter_map(|leaf| self.leaves.get(&leaf.key));
        let edge = if from_above {
            leaves.next()
        } else {
            leaves.next_back()
        };
        let y = match edge {
            Some(geometry) if from_above => geometry.bounds().top() + geometry.line_height() / 2.,
            Some(geometry) => geometry.bounds().bottom() - geometry.line_height() / 2.,
            None if from_above => part.bounds.top(),
            None => part.bounds.bottom(),
        };
        let mut hit = self.hit_in(ix, point(x, y));
        hit.task = None;
        hit
    }
}

/// The note in the inline style. It is a view of the workspace's editor state.
pub struct InlineEditor {
    editor: Entity<EditorState>,
    workspace: WeakEntity<Workspace>,
    /// What the notes offered after `[[` are found from.
    linked: Rc<Linked>,
    tick: Option<(usize, super::reading::TickAnimation)>,
    parsed: Option<Parsed>,
    /// A note that this one shows may have changed since `parsed` was made.
    embeds_changed: bool,
    /// The ink of highlighted words may be another, or the theme of the diagrams.
    colours_changed: bool,
    frame: Rc<RefCell<Frame>>,
    scroll: ScrollHandle,
    refresh: Option<Task<()>>,
    measured: Option<(NoteType, Pixels)>,
    /// The column the caret keeps to as it goes up and down.
    column: Option<Pixels>,
    /// Which row the caret is on where a row wraps and one offset is the end of one row
    /// and the start of the next.
    affinity: CaretAffinity,
    /// Where this view last put the caret. A caret found anywhere else was moved by the
    /// editor state: by a key of its own, by typing or by the workspace.
    placed: Option<usize>,
    /// Where a space was typed at the end of a table's cell, until the caret leaves it.
    spaced: Option<usize>,
    /// Where the caret was when the view was last drawn.
    seen: Option<usize>,
    /// Where the other end of the selection was then.
    seen_tail: Option<usize>,
    /// The mouse button is down and the selection follows the pointer.
    dragging: bool,
    /// The place in the note whose marks were shown in the last frame, if any were.
    revealed: Option<usize>,
    drag_unit: Option<(Range<usize>, bool)>,
    first_click: Option<(Point<Pixels>, usize)>,
    dismissed_bar: bool,
    blink: Option<Task<()>>,
    caret_hidden: bool,
    note: Option<std::path::PathBuf>,
    hover: Option<Hover>,
    offer: Option<Offer>,
    /// Where the view is to be scrolled to once it is next laid out.
    anchor: Rc<Cell<Option<Anchor>>>,
    /// The bar over the picture that is selected.
    about: Option<pictures::About>,
    /// The diagram that is selected, and what of it is.
    board: Option<diagrams::Board>,
    /// The drawing under a diagram's source.
    preview: Option<diagrams::Preview>,
    /// Where the picture begins whose markdown is shown, until the caret leaves it.
    writing: Option<usize>,
    /// The space that picture had, which its markdown is shown in.
    mount: Option<pictures::Mount>,
    /// Where the reader put each picture in the last frame.
    places: reader::NoteFolder,
    /// The next change to the text puts a picture at the caret that was not typed.
    settle: bool,
    /// The selection was made with the mouse, on something that is in view already.
    in_view: bool,
    _subscriptions: Vec<Subscription>,
}

/// A place in the note at the top of a view: the offset where a block begins, and how
/// far the block's top is above the top of the view. Both views lay a block out to the
/// same height, so the same place keeps the same text under the eye across `⌘E`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Anchor {
    pub at: usize,
    pub within: Pixels,
}

impl InlineEditor {
    pub(super) fn new(
        editor: Entity<EditorState>,
        workspace: WeakEntity<Workspace>,
        linked: Rc<Linked>,
        cx: &mut Context<Self>,
    ) -> Self {
        let subscriptions = vec![cx.observe(&editor, |_, _, cx| cx.notify())];
        InlineEditor {
            editor,
            workspace,
            linked,
            parsed: None,
            embeds_changed: false,
            colours_changed: false,
            frame: Rc::default(),
            scroll: ScrollHandle::new(),
            refresh: None,
            measured: None,
            column: None,
            affinity: CaretAffinity::Downstream,
            placed: None,
            tick: None,
            spaced: None,
            seen: None,
            seen_tail: None,
            dragging: false,
            revealed: None,
            drag_unit: None,
            first_click: None,
            dismissed_bar: false,
            blink: None,
            caret_hidden: false,
            note: None,
            hover: None,
            offer: None,
            anchor: Rc::default(),
            about: None,
            board: None,
            preview: None,
            writing: None,
            mount: None,
            places: reader::NoteFolder::default(),
            settle: false,
            in_view: false,
            _subscriptions: subscriptions,
        }
    }

    /// Clear transient controls when this front end leaves the sheet.
    pub(super) fn leave(&mut self) {
        self.tick = None;
        self.first_click = None;
        self.blink = None;
        self.caret_hidden = false;
        self.hover = None;
        self.offer = None;
        self.dragging = false;
        self.drag_unit = None;
        self.about = None;
        self.board = None;
        self.preview = None;
        self.writing = None;
        self.mount = None;
        self.settle = false;
    }

    /// The place at the top of the view as it was last drawn: the first block whose foot
    /// is below the top.
    pub(super) fn top(&self) -> Option<Anchor> {
        let frame = self.frame.borrow();
        let top = frame.viewport.top();
        frame
            .parts
            .iter()
            .find(|part| part.bounds.size.height > px(0.) && part.bounds.bottom() > top)
            .map(|part| Anchor {
                at: part.content.start,
                within: (top - part.bounds.top()).max(px(0.)),
            })
    }

    /// The bytes of the note at the top and the foot of the view as it was last drawn. A
    /// place inside a block is judged by how far down the block it is.
    pub(super) fn span(&self) -> Option<Range<usize>> {
        let frame = self.frame.borrow();
        let place = |y: Pixels| {
            let part = frame
                .parts
                .iter()
                .find(|part| part.bounds.size.height > px(0.) && part.bounds.bottom() > y)?;
            let down = ((y - part.bounds.top()) / part.bounds.size.height).clamp(0., 1.);
            let (start, end) = (part.content.start, part.content.end.max(part.content.start));
            Some(start + ((end - start) as f32 * down) as usize)
        };
        let start = place(frame.viewport.top())?;
        let end = place(frame.viewport.bottom()).unwrap_or(frame.length);
        Some(start..end.max(start))
    }

    /// How far down its block a place in the note is.
    pub(super) fn within(&self, at: usize) -> Pixels {
        let frame = self.frame.borrow();
        let Some(part) = frame.parts.iter().rfind(|part| part.content.start <= at) else {
            return px(0.);
        };
        let length = part.content.end.saturating_sub(part.content.start).max(1);
        let down = (at - part.content.start) as f32 / length as f32;
        part.bounds.size.height * down.min(1.)
    }

    /// Scrolls the view, when it is next laid out, so that `anchor` is at its top.
    pub(super) fn scroll_to(&mut self, anchor: Anchor, cx: &mut Context<Self>) {
        self.anchor.set(Some(anchor));
        cx.notify();
    }

    /// The notes have been read again, and one that this one shows may say something else.
    pub(super) fn embeds_changed(&mut self, cx: &mut Context<Self>) {
        self.embeds_changed = true;
        cx.notify();
    }

    /// The theme or the pen is another, and both are in what was read.
    pub(super) fn colours_changed(&mut self, cx: &mut Context<Self>) {
        self.colours_changed = true;
        cx.notify();
    }

    pub(super) fn install(&mut self, parsed: Parsed) {
        self.refresh = None;
        self.measured = None;
        self.parsed = Some(parsed);
    }

    /// Reads the note's blocks again if its text has changed.
    fn parse(
        &mut self,
        text: &SharedString,
        extensions: &Arc<MarkdownExtensions>,
        embeds: &Embeds,
        cx: &mut Context<Self>,
    ) {
        if std::mem::take(&mut self.colours_changed) && self.parsed.is_some() {
            if text.len() < LARGE_NOTE {
                self.install(Parsed::with(text.clone(), extensions, embeds));
                return;
            }
            self.refresh = None;
            self.refresh_soon(extensions, embeds, cx);
        }
        if let Some(parsed) = &self.parsed
            && parsed.text == *text
        {
            // The notes it shows are looked at only when one of them may have changed.
            let stale = std::mem::take(&mut self.embeds_changed) && {
                embed::may_show(text) && parsed.shows != embeds.stamp(text)
            };
            if stale {
                self.install(Parsed::with(text.clone(), extensions, embeds));
            }
            return;
        }
        let flipped = self.seen.and_then(|_| self.parsed.as_ref()?.flipped(text));
        self.tick = flipped.map(|at| {
            let done = text.as_bytes()[at + 1] != b' ';
            (at, super::reading::TickAnimation::new(done))
        });
        if let Some(marker) = flipped {
            if text.len() >= LARGE_NOTE
                && self
                    .parsed
                    .as_mut()
                    .is_some_and(|p| p.refresh_list(text, marker, extensions))
            {
                return;
            }
            self.install(Parsed::with(text.clone(), extensions, embeds));
            return;
        }
        if text.len() >= LARGE_NOTE
            && let Some(at) = self.seen
            && self.parsed.as_mut().is_some_and(|p| p.stage(text, at))
        {
            self.refresh_soon(extensions, embeds, cx);
            return;
        }
        self.install(Parsed::with(text.clone(), extensions, embeds));
    }

    /// Reads the whole of a long note again away from the main thread, a moment from now.
    fn refresh_soon(
        &mut self,
        extensions: &Arc<MarkdownExtensions>,
        embeds: &Embeds,
        cx: &mut Context<Self>,
    ) {
        // At most one parse in flight. Coalesce edits while it runs and
        // never install a result over a newer revision.
        if self.refresh.is_some() {
            return;
        }
        let extensions = extensions.clone();
        let embeds = embeds.clone();
        self.refresh = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(160))
                    .await;
                let Ok(text) = this.read_with(cx, |view, _| view.text()) else {
                    return;
                };
                let (ext, embeds) = (extensions.clone(), embeds.clone());
                let exact = cx
                    .background_spawn(async move { Parsed::with(text, &ext, &embeds) })
                    .await;
                let again = this.update(cx, |view, cx| {
                    if view.text() != exact.text {
                        cx.background_spawn(async move { drop(exact) }).detach();
                        return true;
                    }
                    let stale = view.parsed.replace(exact);
                    cx.background_spawn(async move { drop(stale) }).detach();
                    view.refresh = None;
                    cx.notify();
                    false
                });
                if !matches!(again, Ok(true)) {
                    break;
                }
            }
        }));
    }

    fn text(&self) -> SharedString {
        self.parsed
            .as_ref()
            .map(|parsed| parsed.text.clone())
            .unwrap_or_default()
    }

    /// Puts the caret at `offset`, or with `extend` takes the selection to it.
    fn move_to(&mut self, offset: usize, affinity: CaretAffinity, extend: bool, cx: &mut App) {
        let offset = inline::floor(&self.text(), offset);
        self.editor.update(cx, |editor, cx| {
            let anchor = if extend {
                let selection = editor.selected_range();
                if editor.is_selection_reversed() {
                    selection.end
                } else {
                    selection.start
                }
            } else {
                offset
            };
            editor.set_selected_range_with_direction(
                anchor.min(offset)..anchor.max(offset),
                offset < anchor,
                cx,
            );
        });
        self.placed = Some(offset);
        self.affinity = affinity;
    }

    /// The caret one row up or down, keeping to its column. Says whether it could be
    /// done from what the last frame drew.
    fn vertical(&mut self, down: bool, extend: bool, rows: Option<Pixels>, cx: &mut App) -> bool {
        let head = self.editor.read(cx).cursor();
        if let Some((to, affinity)) = self.past_picture(head, down, rows) {
            let column = self.column;
            self.move_to(to, affinity, extend, cx);
            self.column = column;
            return true;
        }
        let target = {
            let frame = self.frame.borrow();
            let Some(Spotted {
                part: ix,
                leaf,
                index,
                geometry,
            }) = frame.place_at(head)
            else {
                return false;
            };
            let at = geometry.position_for_caret(Caret {
                index,
                affinity: self.affinity,
            });
            let column = *self.column.get_or_insert(at.x);
            // A list or a table has other leaves above and below this one.
            let several = frame.parts[ix].grid || frame.parts[ix].raw.is_none();
            let row = geometry.line_height();
            let step = rows.unwrap_or(row);
            let y = at.y + row / 2. + if down { step } else { -step };
            let bounds = geometry.bounds();
            if rows.is_some() {
                // A page: whatever is drawn that far away.
                match frame.hit(point(column, y)) {
                    Some(hit) => (hit.offset, hit.affinity),
                    None => return false,
                }
            } else if y >= bounds.top() && y <= bounds.bottom() {
                let caret = geometry.caret_for_position(point(column, y));
                (
                    leaf.base + leaf.align.to_source(caret.index),
                    caret.affinity,
                )
            } else if several && let Some(next) = frame.leaf_beside(ix, leaf.key, down) {
                let edge = next.bounds();
                let y = if down { edge.top() } else { edge.bottom() };
                let half = next.line_height() / 2.;
                let y = y + if down { half } else { -half };
                // A row up or down in a table: the cell above or below. In a list, the item.
                let hit = frame.hit_in(ix, point(column, y));
                (hit.offset, hit.affinity)
            } else if let Some(next) = frame.beside(ix, down) {
                let hit = frame.enter(next, column, down);
                (hit.offset, hit.affinity)
            } else if down {
                // The end of the note, or of the heading that the end is folded under.
                let folded = frame.parts.last().is_some_and(|part| part.hidden);
                let end = if folded { leaf.end() } else { frame.length };
                (end, CaretAffinity::Downstream)
            } else {
                (0, CaretAffinity::Downstream)
            }
        };
        let column = self.column;
        self.move_to(target.0, target.1, extend, cx);
        self.column = column;
        true
    }

    /// The caret to the start or the end of the row it is on.
    fn row_edge(&mut self, end: bool, extend: bool, cx: &mut App) -> bool {
        let head = self.editor.read(cx).cursor();
        let target = {
            let frame = self.frame.borrow();
            let Some(Spotted {
                leaf,
                index,
                geometry,
                ..
            }) = frame.place_at(head)
            else {
                return false;
            };
            let at = geometry.position_for_caret(Caret {
                index,
                affinity: self.affinity,
            });
            let bounds = geometry.bounds();
            let x = if end {
                bounds.right() + px(1.)
            } else {
                bounds.left() - px(1.)
            };
            let caret = geometry.caret_for_position(point(x, at.y + geometry.line_height() / 2.));
            (
                leaf.base + leaf.align.to_source(caret.index),
                caret.affinity,
            )
        };
        self.move_to(target.0, target.1, extend, cx);
        self.column = None;
        true
    }

    /// The place in the note drawn at `position`, for something dropped there.
    pub(super) fn offset_at(&self, position: Point<Pixels>) -> Option<usize> {
        Some(self.frame.borrow().hit(position)?.offset)
    }

    /// Says that what moves the caret now is the pointer.
    fn pressed(&mut self, button: MouseButton, window: &mut Window, cx: &mut Context<Self>) {
        let _ = self.workspace.update(cx, |workspace, cx| {
            workspace.press_text(button, window, cx);
        });
    }

    /// Brings the line with the caret to the middle of the page as the view is next laid out.
    pub(super) fn hold_now(&mut self, cx: &mut Context<Self>) {
        self.seen_tail = None;
        cx.notify();
    }

    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.pressed(event.button, window, cx);
        self.editor
            .update(cx, |editor, cx| editor.focus(window, cx));
        // Revealing markup on the first press can move the word away from
        // the pointer before a double or triple click completes.
        if event.click_count == 1 {
            self.first_click = None;
        } else if let Some((position, character)) = self.first_click
            && (position.x - event.position.x).abs() <= px(5.)
            && (position.y - event.position.y).abs() <= px(5.)
        {
            self.select_unit(character, event.click_count >= 3, cx);
            return;
        }
        // A part of a diagram is taken by itself.
        if !event.modifiers.shift
            && !event.modifiers.platform
            && self.press_board(event, window, cx)
        {
            return;
        }
        // An image or a file is taken whole, where it is, and nothing about it moves.
        if !event.modifiers.shift
            && !event.modifiers.platform
            && let Some(content) = self.picture_at(event.position)
        {
            self.hover = None;
            self.offer = None;
            self.select_picture(content.clone(), cx);
            self.drag_unit = Some((content, false));
            self.dragging = true;
            self.dismissed_bar = false;
            self.in_view = true;
            return;
        }
        // A link in a drawn block is a link: the click that follows it, which GPUI Kit
        // reports, does not also put the caret in the block.
        let link = self.frame.borrow().link_at(event.position);
        self.hover = None;
        self.offer = None;
        if link.is_some() && !event.modifiers.shift {
            cx.notify();
            return;
        }
        let Some(hit) = self.frame.borrow().hit(event.position) else {
            return;
        };
        let raw_task = self.parsed.as_ref().and_then(|parsed| {
            let frame = self.frame.borrow();
            let ix = frame.part_at(hit.offset)?;
            frame.parts[ix].raw.as_ref()?;
            parsed
                .parts
                .get(ix)?
                .leaves
                .iter()
                .filter_map(|leaf| leaf.task.as_ref())
                .find(|marker| marker.contains(&hit.character))
                .cloned()
        });
        if let Some(marker) = hit.task.or(raw_task) {
            let _ = self.workspace.update(cx, |workspace, cx| {
                workspace.tick_in_place(marker, window, cx);
            });
            return;
        }
        if event.modifiers.platform {
            // As in the source view: the link under a ⌘ click is followed.
            let followed = self
                .workspace
                .update(cx, |workspace, cx| {
                    workspace.follow_link_at(hit.offset, window, cx)
                })
                .unwrap_or(false);
            if followed {
                return;
            }
        }
        self.first_click = Some((event.position, hit.character));
        if event.click_count >= 2 {
            self.select_unit(hit.character, event.click_count >= 3, cx);
            return;
        }
        self.drag_unit = None;
        self.move_to(hit.offset, hit.affinity, event.modifiers.shift, cx);
        self.dragging = true;
        self.dismissed_bar = false;
        self.column = None;
        cx.notify();
    }

    /// The selection one character longer or shorter, by what is drawn: a mark that is out
    /// of sight is passed over with the character beside it. Says whether it did it, which
    /// it leaves to the editor while the marks are shown.
    fn grow(&mut self, forward: bool, cx: &mut Context<Self>) -> bool {
        let editor = self.editor.read(cx);
        let (text, head) = (editor.value(), editor.cursor());
        if editor.selected_range().is_empty() || self.revealed.is_some() {
            return false;
        }
        let to = {
            let frame = self.frame.borrow();
            let Some(place) = frame.place_at(head).filter(|place| {
                let leaf = place.leaf;
                (leaf.base..=leaf.end()).contains(&head)
            }) else {
                return false;
            };
            let leaf = place.leaf;
            let drawn = |at: usize| leaf.align.to_drawn(at.saturating_sub(leaf.base));
            let from = drawn(head);
            let mut to = head;
            loop {
                let next = inline::beside(&text, to, forward);
                if next == to {
                    break;
                }
                to = next;
                if !(leaf.base..=leaf.end()).contains(&to) || drawn(to) != from {
                    break;
                }
            }
            to
        };
        self.move_to(to, CaretAffinity::Downstream, true, cx);
        self.column = None;
        cx.notify();
        true
    }

    /// Leaves out of the selection a mark at either end that is out of sight and whose
    /// partner is not in it, so that what is copied is what was seen to be selected.
    fn tidy(&mut self, cx: &mut Context<Self>) {
        let editor = self.editor.read(cx);
        let selection = editor.selected_range();
        if selection.is_empty() || self.revealed.is_some() {
            return;
        }
        let (text, reversed) = (editor.value(), editor.is_selection_reversed());
        let spans = markup::around(&text, &selection, &self.linked.scan().literal_lines());
        let tidied = markup::tidy(&selection, &spans);
        if tidied != selection && !tidied.is_empty() {
            self.placed = Some(if reversed { tidied.start } else { tidied.end });
            self.editor.update(cx, |editor, cx| {
                editor.set_selected_range_with_direction(tidied, reversed, cx);
            });
        }
    }

    /// The markdown of what is selected, if it is not the note's own text there: a mark that
    /// is out of sight can have its partner outside the selection.
    fn copied(&self, cx: &App) -> Option<String> {
        let editor = self.editor.read(cx);
        let (text, selection) = (editor.value(), editor.selected_range());
        if selection.is_empty() || self.revealed.is_some() {
            return None;
        }
        let spans = markup::around(&text, &selection, &self.linked.scan().literal_lines());
        let copied = markup::completed(&text, &selection, &spans);
        (text.get(selection) != Some(&copied)).then_some(copied)
    }

    /// The part of the note that is selected, as it is written.
    fn selected(&self, cx: &App) -> String {
        let editor = self.editor.read(cx);
        let text = editor.value();
        let selected = text.get(editor.selected_range());
        selected.unwrap_or_default().to_owned()
    }

    /// Whether marks at the ends of what is selected are out of sight.
    pub(super) fn hides_marks(&self, cx: &App) -> bool {
        Session::global(cx).settings.editor_style() == russmd_core::settings::EditorStyle::Inline
            && self.revealed.is_none()
            && self.picture_selected(cx).is_none()
    }

    /// What is selected with its formatting, for another app. `None` for a picture, and
    /// where the markdown itself is on show.
    fn copied_as_html(&self, cx: &App) -> Option<String> {
        let editor = self.editor.read(cx);
        let selection = editor.selected_range();
        let is_drawn = self.revealed.is_none() && self.picture_selected(cx).is_none();
        (is_drawn && !selection.is_empty())
            .then(|| copied::html(&editor.value(), &selection))
            .flatten()
    }

    /// Puts `with` in place of what is selected, or deletes it, when marks that are out of
    /// sight have to go or to stay with it. Says whether that was so. If not, it is the
    /// editor's to do.
    fn replace_drawn(&mut self, with: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.revealed.is_some() || self.picture_selected(cx).is_some() {
            return false;
        }
        self.workspace
            .update(cx, |workspace, cx| {
                workspace.format(window, cx, |text, selection, literal| {
                    formatting::replace(text, selection, with, literal)
                })
            })
            .unwrap_or(false)
    }

    fn select_unit(&mut self, character: usize, lines: bool, cx: &mut Context<Self>) {
        let text = self.text();
        let range = if lines {
            inline::line_at(&text, character)
        } else {
            inline::word_at(&text, character)
        };
        self.editor.update(cx, |editor, cx| {
            editor.set_selected_range(range.clone(), cx)
        });
        self.drag_unit = Some((range, lines));
        self.dragging = true;
        self.dismissed_bar = false;
        self.column = None;
        cx.notify();
    }

    fn mouse_move(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        let pressed = event.pressed_button == Some(MouseButton::Left);
        if !self.dragging && self.move_on_board(event.position, pressed, cx) {
            return;
        }
        if !self.dragging {
            if event.pressed_button.is_none() {
                let link = self.frame.borrow().link_at(event.position);
                self.point_at(link, cx);
            }
            return;
        }
        if event.pressed_button != Some(MouseButton::Left) {
            self.dragging = false;
            return;
        }
        let Some(hit) = self.frame.borrow().hit(event.position) else {
            return;
        };
        if let Some((origin, lines)) = &self.drag_unit {
            let (range, reversed) = match self.picture_at(event.position) {
                Some(picture) => (
                    origin.start.min(picture.start)..origin.end.max(picture.end),
                    picture.start < origin.start,
                ),
                None => inline::drag_selection(&self.text(), origin, hit.character, *lines),
            };
            if self.editor.read(cx).selected_range() != range {
                self.editor.update(cx, |editor, cx| {
                    editor.set_selected_range_with_direction(range, reversed, cx)
                });
                cx.notify();
            }
        } else if hit.offset != self.editor.read(cx).cursor() {
            self.move_to(hit.offset, hit.affinity, true, cx);
            self.column = None;
            cx.notify();
        }
    }

    fn mouse_up(&mut self, event: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.release_board(event.position, window, cx);
        let _ = self
            .workspace
            .update(cx, |workspace, _| workspace.release_text());
        if std::mem::take(&mut self.dragging) {
            if !self.editor.read(cx).selected_range().is_empty() {
                // The marks go out of sight as the button comes up.
                self.revealed = None;
                self.tidy(cx);
            }
            // The formatting bar waits for the button to come up.
            cx.notify();
        }
    }

    /// Notes what the pointer is on: a link it stays on gets its popover after a while,
    /// and one it has left loses it unless the pointer has gone to the popover.
    fn point_at(&mut self, link: Option<LinkHit>, cx: &mut Context<Self>) {
        match (link, self.hover.as_mut()) {
            (Some(link), Some(hover)) if hover.link == link => {
                hover.over_link = true;
                hover.next = None;
            }
            // Another link while a popover is up. The popover sits under its link, over
            // the line below, so the pointer can cross another link on its way there:
            // that is leaving the link, and the popover has its moment as it would have.
            (Some(link), Some(hover)) if hover.shown => {
                hover.next = Some(link);
                if hover.over_link {
                    hover.over_link = false;
                    self.leave_soon(cx);
                }
            }
            (Some(link), _) => self.rest_on(link, cx),
            (None, Some(hover)) if hover.shown => {
                hover.next = None;
                if hover.over_link {
                    hover.over_link = false;
                    self.leave_soon(cx);
                }
            }
            (None, Some(_)) => self.hover = None,
            (None, None) => {}
        }
    }

    /// The pointer is on `link`: its popover comes up if it stays there a while.
    fn rest_on(&mut self, link: LinkHit, cx: &mut Context<Self>) {
        let timer = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(HOVER_DELAY).await;
            let _ = this.update(cx, |this, cx| {
                if let Some(hover) = this.hover.as_mut()
                    && hover.over_link
                    && !hover.shown
                {
                    hover.shown = true;
                    cx.notify();
                }
            });
        });
        let replaced = self.hover.replace(Hover {
            link,
            shown: false,
            over_link: true,
            over_popover: false,
            next: None,
            _timer: timer,
        });
        if replaced.is_some_and(|hover| hover.shown) {
            cx.notify();
        }
    }

    /// Takes the popover down in a moment, unless the pointer is on it or back on its
    /// link by then. If the pointer has gone to another link, that link's popover is
    /// then on its way.
    fn leave_soon(&mut self, cx: &mut Context<Self>) {
        let timer = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(HOVER_GRACE).await;
            let _ = this.update(cx, |this, cx| {
                if this
                    .hover
                    .as_ref()
                    .is_some_and(|hover| !hover.over_link && !hover.over_popover)
                {
                    let next = this.hover.take().and_then(|hover| hover.next);
                    if let Some(next) = next {
                        this.rest_on(next, cx);
                    }
                    cx.notify();
                }
            });
        });
        if let Some(hover) = self.hover.as_mut() {
            hover._timer = timer;
        }
    }

    /// Whether the keyboard is in the field for where a link goes, on the formatting bar.
    fn is_linking(&self, window: &Window, cx: &App) -> bool {
        self.workspace
            .read_with(cx, |workspace, cx| workspace.is_typing_address(window, cx))
            .unwrap_or(false)
    }

    /// Edit, in a link's popover: a field for where it goes. For an address written by
    /// itself, whose words are the address, the caret goes into it instead.
    fn edit_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(hover) = self.hover.take() else {
            return;
        };
        let text = self.text();
        let mut at = hover.link.source.min(text.len());
        // A wiki link is found by where it begins: the caret goes inside its brackets.
        if text.get(at..).is_some_and(|rest| rest.starts_with("[[")) {
            at += 2;
        }
        self.editor
            .update(cx, |editor, cx| editor.focus(window, cx));
        self.move_to(at, CaretAffinity::Downstream, false, cx);
        self.column = None;
        let workspace = self.workspace.clone();
        // The keyboard is the note's from the next frame on, which the field is asked for in.
        window.defer(cx, move |window, cx| {
            let _ = workspace.update(cx, |workspace, cx| workspace.ask_for_address(window, cx));
        });
        cx.notify();
    }

    /// Moves the choice in the list of notes offered, if it is up. Says whether it was.
    fn choose(&mut self, down: bool, cx: &mut Context<Self>) -> bool {
        let Some(offer) = self.offer.as_mut() else {
            return false;
        };
        let count = offer.items.len().max(1);
        offer.selected = if down {
            (offer.selected + 1) % count
        } else {
            (offer.selected + count - 1) % count
        };
        cx.notify();
        true
    }

    /// Writes the link to the note chosen from those offered.
    fn accept(&mut self, chosen: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(offer) = self.offer.take() else {
            return;
        };
        if let Some(item) = offer.items.get(chosen) {
            self.editor.update(cx, |editor, cx| {
                editor.insert_completion(item, offer.at..offer.at, window, cx);
            });
        }
        cx.notify();
    }

    /// A right click: the caret goes to the place clicked, unless the click is inside
    /// what is selected, so that the menu acts on what is under the pointer.
    /// The cell of a table drawn as a grid that the caret is in, with nothing selected.
    fn cell_at_caret(&self, cx: &App) -> Option<Range<usize>> {
        let editor = self.editor.read(cx);
        let selection = editor.selected_range();
        if !selection.is_empty() || self.frame.borrow().raw_at(selection.start).is_none() {
            return None;
        }
        let in_grid = {
            let frame = self.frame.borrow();
            frame
                .part_at(selection.start)
                .is_some_and(|ix| frame.parts[ix].grid)
        };
        if !in_grid {
            return None;
        }
        let parsed = self
            .parsed
            .as_ref()
            .filter(|parsed| parsed.text == editor.value())?;
        parsed.tables.at(selection.start)?.reaching(selection.start)
    }

    /// Whether the keys that move through a table are the table's: never while notes
    /// are offered after `[[`, whose keys those are.
    fn takes_table_keys(&self, cx: &App) -> bool {
        self.offer.is_none()
            && self
                .workspace
                .read_with(cx, |workspace, cx| workspace.takes_table_keys(cx))
                .unwrap_or(false)
    }

    /// The same for `↩` in a list.
    fn takes_list_keys(&self, cx: &App) -> bool {
        self.offer.is_none()
            && self
                .workspace
                .read_with(cx, |workspace, cx| workspace.takes_list_keys(cx))
                .unwrap_or(false)
    }

    fn secondary_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pressed(event.button, window, cx);
        self.editor
            .update(cx, |editor, cx| editor.focus(window, cx));
        // The menu is for the part of a diagram that is under the pointer.
        let on_piece = self.press_board(event, window, cx);
        if on_piece && let Some(board) = &mut self.board {
            board.let_go();
        }
        let Some(hit) = self.frame.borrow().hit(event.position) else {
            return;
        };
        let selection = self.editor.read(cx).selected_range();
        if on_piece {
        } else if !(selection.start..=selection.end).contains(&hit.offset) || selection.is_empty() {
            match self.picture_at(event.position) {
                Some(content) => {
                    self.select_picture(content, cx);
                    self.in_view = true;
                    self.dismissed_bar = false;
                }
                None => self.move_to(hit.offset, hit.affinity, false, cx),
            }
        }
        self.keep_board(window, cx);
        let mut board = self.board_menu();
        let on_picture = self.picture_selected(cx).is_some() && board.is_empty();
        let entries = self
            .workspace
            .update(cx, |workspace, cx| {
                workspace.inline_menu(hit.offset, on_picture, cx)
            })
            .unwrap_or_default();
        board.extend(entries);
        menus::show(board, event.position, window, cx);
        cx.notify();
    }
}

/// The text the note's blocks are read from, and how a place in it is a place in the
/// note. It is the text the read view is given (`core::reading`): the note, with each
/// wiki link written as a link and each done task struck through.
struct Place<'a> {
    tables: &'a table::TableIndex,
    note: &'a str,
    read: &'a ReadSource,
    /// Where in the read view's text the note's body begins.
    from: usize,
}

impl Place<'_> {
    fn alignment(
        &self,
        paragraph: &Paragraph,
        drawn: &str,
        span: Range<usize>,
        base: usize,
    ) -> Alignment {
        let Some(source) = self.read.text().get(span.clone()) else {
            return Alignment::new("", drawn);
        };
        let mut start = 0;
        let segments = paragraph.children().iter().flat_map(|run| {
            let offset = start;
            let atom = run.as_custom().is_some() || run.as_image().is_some();
            start += if atom {
                inline::ATOM.len_utf8()
            } else {
                run.text().len()
            };
            let from = self.from;
            let base = span.start;
            run.markdown_segments()
                .filter_map(move |(visible, original, linear)| {
                    if atom {
                        return None;
                    }
                    let lo = (from + original.start).checked_sub(base)?;
                    let hi = (from + original.end).checked_sub(base)?;
                    Some((offset + visible.start..offset + visible.end, lo..hi, linear))
                })
        });
        Alignment::from_segments(source, drawn, segments)
            .mapped(|offset| self.to_note(span.start + offset).saturating_sub(base))
    }

    /// The stretch of the read view's text a block came from, given where the parser
    /// says it is in the body.
    fn range(&self, start: usize, end: usize) -> Option<Range<usize>> {
        let text = self.read.text();
        let range = self.from + start..(self.from + end).min(text.len());
        (range.start <= range.end
            && text.is_char_boundary(range.start)
            && text.is_char_boundary(range.end))
        .then_some(range)
    }

    /// The place in the note that a place in the read view's text stands for.
    fn to_note(&self, offset: usize) -> usize {
        inline::floor(self.note, self.read.to_note(offset))
    }
}

/// Divides the note into its parts.
fn parts(
    text: &SharedString,
    extensions: &Arc<MarkdownExtensions>,
    embeds: &Embeds,
    targets: &mut HashMap<SharedString, usize>,
    tables: &table::TableIndex,
    mut next_key: u64,
) -> Vec<Part> {
    let mut key = || {
        next_key += 1;
        next_key
    };
    let read = reading::prepare_with(text, embeds, &[]);
    let body = passage::front_matter(text).map_or(0, |front| front.end);
    let from = Some(read.from_note(body))
        .filter(|from| read.text().is_char_boundary(*from))
        .unwrap_or(0);
    let place = Place {
        tables,
        note: text,
        read: &read,
        from,
    };
    let mut blocks: Vec<(Range<usize>, Kind, BlockNode, Vec<Leaf>)> = Vec::new();
    if body > 0 {
        let end = text[..body].trim_end().len();
        // Front matter is drawn as the read view draws it, from the same parse of the same
        // text: a row of its tags as chips and its other fields, or, with neither, nothing,
        // which the blocks below pass over as the read view does.
        let head = Place {
            tables,
            note: text,
            read: &read,
            from: 0,
        };
        let mut leaves = Vec::new();
        let mut drawn = parse_markdown(&read.text()[..from], extensions.clone())
            .unwrap_or_default()
            .into_iter()
            .filter(|node| matches!(node, BlockNode::Paragraph(_) | BlockNode::Custom { .. }));
        let mut node = match (drawn.next(), drawn.next()) {
            (Some(tags), Some(fields)) => BlockNode::Root {
                children: vec![tags, fields],
                align: None,
                indent: false,
                span: None,
            },
            (Some(only), None) => only,
            (None, _) => BlockNode::Unknown,
        };
        key_leaves(&mut node, &head, None, &mut key, &mut leaves);
        blocks.push((0..end, Kind::FrontMatter, node, leaves));
    }
    let (mut nodes, footnotes) = parse_with_footnotes(&read.text()[from..], extensions.clone())
        .unwrap_or_else(|error| {
            eprintln!("russmd: the note could not be read as markdown: {error}");
            Default::default()
        });
    targets.extend(
        footnotes
            .into_iter()
            .map(|(name, span)| (name, place.to_note(from + span.start))),
    );
    // The Kit gathers the footnotes into a numbered list at the end, a list that stands
    // for no one place in the note. Each is drawn where it is written instead, as an item
    // of that list, numbered as there, so that what is edited is where it is seen.
    if let Some(BlockNode::List {
        span: None,
        ordered: true,
        ..
    }) = nodes.last()
        && let Some(BlockNode::List { children, .. }) = nodes.pop()
    {
        for (number, item) in (1..).zip(children) {
            let BlockNode::ListItem {
                span: Some(span), ..
            } = &item
            else {
                continue;
            };
            let span = Some(*span);
            nodes.push(BlockNode::List {
                children: vec![item],
                ordered: true,
                start: Some(number),
                span,
            });
        }
    }
    for mut node in nodes {
        let Some(content) = node
            .span()
            .and_then(|span| place.range(span.start, span.end))
            .map(|range| place.to_note(range.start)..place.to_note(range.end))
        else {
            continue;
        };
        // What the read view's text ends with, after the note, is not part of the note.
        // The synthetic line before the end marker completes the final
        // blank row when the file ends in a newline. It has a caret at EOF.
        if content.start < body
            || (content.start >= text.len()
                && !(text.ends_with('\n') && matches!(&node, BlockNode::Paragraph(_))))
        {
            continue;
        }
        // A block ends with its last character, not with the line break after it.
        let content = content.start
            ..content.start + text[content.clone()].trim_end_matches(['\n', '\r']).len();
        let kind = match &node {
            BlockNode::Heading { level, .. } => Kind::Heading(*level),
            BlockNode::CodeBlock(_) => Kind::Code,
            BlockNode::Table(_) => Kind::Table,
            // A second-level heading is drawn by the reader's own plugin.
            BlockNode::Custom { node, .. } if node.data::<reader::HeadingLine>().is_some() => {
                Kind::Heading(2)
            }
            _ if diagrams::diagram(&node).is_some_and(|diagram| diagram.drawn.is_ok()) => {
                Kind::Diagram
            }
            // A formula's markdown is shown as code is.
            _ if diagrams::maths(&node).is_some() => Kind::Code,
            // A diagram that does not draw is fenced code.
            BlockNode::Custom { .. }
                if text[content.clone()].starts_with("```")
                    || text[content.clone()].starts_with("~~~") =>
            {
                Kind::Code
            }
            _ if pictures::picture(&node).is_some() => Kind::Picture,
            _ if draws_nothing(&node) => undrawn(&text[content.clone()]),
            _ => Kind::Text,
        };
        let mut leaves = Vec::new();
        key_leaves(&mut node, &place, None, &mut key, &mut leaves);
        blocks.push((content, kind, node, leaves));
    }
    // In the order they are written: the footnotes came last.
    blocks.sort_by_key(|(content, ..)| content.start);
    let covered: Vec<Range<usize>> = blocks.iter().map(|(content, ..)| content.clone()).collect();
    for stretch in inline::uncovered(text, &covered) {
        let kind = undrawn(&text[stretch.clone()]);
        blocks.push((
            stretch,
            kind,
            BlockNode::Paragraph(Paragraph::default()),
            Vec::new(),
        ));
    }
    blocks.sort_by_key(|(content, ..)| content.start);
    if blocks.is_empty() {
        blocks.push((
            0..0,
            Kind::Text,
            BlockNode::Paragraph(Paragraph::default()),
            Vec::new(),
        ));
    }
    let starts: Vec<usize> = blocks
        .iter()
        .skip(1)
        .map(|(content, ..)| content.start)
        .chain(std::iter::once(text.len()))
        .collect();
    let mut from = 0;
    blocks
        .into_iter()
        .zip(starts)
        .map(|((content, kind, node, leaves), next)| {
            let source = from..next.max(from);
            from = source.end;
            Part {
                source,
                content,
                kind,
                node,
                leaves,
                raw_key: key(),
                pending: false,
            }
        })
        .collect()
}

/// A block the read view draws as nothing at all: a link's definition, which a
/// reference link uses, or an HTML block with nothing in it to draw, as a comment is.
fn draws_nothing(node: &BlockNode) -> bool {
    match node {
        BlockNode::Definition { .. } | BlockNode::Unknown => true,
        BlockNode::Root { children, .. } => children.iter().all(draws_nothing),
        _ => false,
    }
}

/// What a block that draws nothing is: its markdown is shown where it is written, unless
/// it is only tags.
fn undrawn(written: &str) -> Kind {
    if reading::only_tags(written) {
        Kind::Wrapper
    } else {
        Kind::Loose
    }
}

/// Gives every text leaf of a drawn block a key, and works out where its characters
/// came from in the note and which of them are links.
fn key_leaves(
    node: &mut BlockNode,
    place: &Place<'_>,
    task: Option<Range<usize>>,
    key: &mut impl FnMut() -> u64,
    leaves: &mut Vec<Leaf>,
) {
    let span = node
        .span()
        .and_then(|span| place.range(span.start, span.end));
    let mut leaf = |paragraph: &mut Paragraph, leaves: &mut Vec<Leaf>| {
        let Some(span) = span.clone() else {
            return;
        };
        let (drawn, links) = drawn_of(paragraph);
        let base = place.to_note(span.start);
        // Both edges of a blank row land before its line ending.
        let align = if place
            .note
            .get(base..place.to_note(span.end))
            .is_some_and(|s| s.trim_matches(['\r', '\n']).is_empty())
        {
            Alignment::same(0)
        } else {
            place.alignment(paragraph, &drawn, span, base)
        };
        let leaf_key = key();
        *paragraph = std::mem::take(paragraph).with_leaf_key(leaf_key);
        leaves.push(Leaf {
            key: leaf_key,
            base,
            align: Arc::new(align),
            task: task.clone(),
            links: Arc::new(links),
            code: None,
        });
    };
    match node {
        BlockNode::Paragraph(paragraph) => leaf(paragraph, leaves),
        BlockNode::Heading { children, .. } => leaf(children, leaves),
        BlockNode::Custom { node, .. } => {
            if let (Some(line), Some(span)) = (node.data::<reader::HeadingLine>(), span) {
                let base = place.to_note(span.start);
                let align = Alignment::new(&place.read.text()[span.clone()], node.as_text())
                    .mapped(|offset| place.to_note(span.start + offset).saturating_sub(base));
                leaves.push(Leaf {
                    key: line.leaf_key(),
                    base,
                    align: Arc::new(align),
                    task,
                    links: Arc::new(line.links.clone()),
                    code: None,
                });
            }
        }
        BlockNode::Table(drawn) => {
            // A cell has no place in the note of its own, so each is found from the
            // table's markdown: a click on a cell puts the caret in it.
            let Some(cells) = span
                .clone()
                .and_then(|span| place.tables.at(place.to_note(span.start)))
            else {
                return;
            };
            let rows: Vec<Vec<Paragraph>> = drawn
                .rows()
                .zip(&cells.rows)
                .map(|(row, ranges)| {
                    row.zip(ranges)
                        .map(|(paragraph, range)| {
                            let (text, links) = drawn_of(paragraph);
                            let leaf_key = key();
                            leaves.push(Leaf {
                                key: leaf_key,
                                base: range.start,
                                align: Arc::new(place.alignment(
                                    paragraph,
                                    &text,
                                    place.read.range_from_note(range.clone()),
                                    range.start,
                                )),
                                task: None,
                                links: Arc::new(links),
                                code: None,
                            });
                            paragraph.clone().with_leaf_key(leaf_key)
                        })
                        .collect()
                })
                .collect();
            *drawn = Table::new(rows, drawn.column_aligns().to_vec());
        }
        BlockNode::CodeBlock(code) => {
            let Some(span) = span else {
                return;
            };
            let drawn = code.code();
            let source = &place.read.text()[span.clone()];
            // The code is in the block as it is drawn, after the opening fence.
            let (at, align) = match source.find(drawn.as_ref()) {
                Some(at) if !drawn.is_empty() => (at, Alignment::same(drawn.len())),
                _ => (0, Alignment::new(source, &drawn)),
            };
            let leaf_key = key();
            *code = code.clone().with_leaf_key(leaf_key);
            leaves.push(Leaf {
                key: leaf_key,
                base: place.to_note(span.start + at),
                align: Arc::new(align),
                task: None,
                links: Arc::default(),
                code: Some(Code {
                    text: drawn.clone(),
                    lang: code.lang().filter(|lang| !lang.is_empty()),
                }),
            });
        }
        BlockNode::ListItem {
            children,
            task_marker,
            ..
        } => {
            let mut task = task_marker
                .as_ref()
                .and_then(|marker| place.range(marker.start, marker.end))
                .map(|marker| place.to_note(marker.start)..place.to_note(marker.end));
            for child in children {
                // The box belongs to the first line of the task's text.
                key_leaves(child, place, task.take(), key, leaves);
            }
        }
        BlockNode::Root { children, .. }
        | BlockNode::Blockquote { children, .. }
        | BlockNode::Surface { children, .. }
        | BlockNode::List { children, .. } => {
            for child in children {
                key_leaves(child, place, None, key, leaves);
            }
        }
        _ => {}
    }
}

/// What a paragraph draws, an image or a chip as one mark, and where its links are in it.
fn drawn_of(paragraph: &Paragraph) -> (String, Vec<(Range<usize>, SharedString)>) {
    let mut drawn = String::new();
    let mut links: Vec<(Range<usize>, SharedString)> = Vec::new();
    for run in paragraph.children() {
        if run.as_image().is_some() || run.as_custom().is_some() {
            // A tag's chip is drawn in place of the tag's link, and the Kit gives it
            // the link's mark, as it does an image in a link: either is followed as
            // the link would be.
            let link = run
                .mark_runs()
                .iter()
                .find_map(|(_, mark)| mark.link.clone());
            if let Some(link) = link {
                let range = drawn.len()..drawn.len() + inline::ATOM.len_utf8();
                links.push((range, link.url.clone()));
            }
            drawn.push(inline::ATOM);
            continue;
        }
        for (range, mark) in run.mark_runs() {
            let Some(link) = &mark.link else {
                continue;
            };
            let range = drawn.len() + range.start..drawn.len() + range.end;
            match links.last_mut() {
                // One link in several runs, as where part of it is bold.
                Some((last, address)) if last.end == range.start && *address == link.url => {
                    last.end = range.end;
                }
                _ => links.push((range, link.url.clone())),
            }
        }
        drawn.push_str(run.text());
    }
    (drawn, links)
}

/// Where the text of `range` is, row by row.
fn rows(geometry: &LeafGeometry, range: &Range<usize>) -> Vec<Bounds<Pixels>> {
    let end = range.end.min(geometry.len());
    let height = geometry.line_height();
    let mut rows = Vec::new();
    let mut at = range.start;
    while at < end {
        let from = geometry.position_for_index(at);
        // The first place that is on a row below, which a longer range never comes back from.
        let (mut here, mut below) = (at, end + 1);
        while here + 1 < below {
            let middle = here + (below - here) / 2;
            if geometry.position_for_caret(Caret::upstream(middle)).y > from.y {
                below = middle;
            } else {
                here = middle;
            }
        }
        if here == at {
            break;
        }
        let to = geometry.position_for_caret(Caret::upstream(here));
        rows.push(Bounds::from_corners(from, point(to.x, from.y + height)));
        at = here;
    }
    rows
}

/// What a link's popover says of where the link goes.
fn link_label(address: &str) -> String {
    if let Some(tag) = reading::tag_target(address) {
        return format!("#{tag}");
    }
    match reading::wiki_target(address) {
        Some((target, Some(heading))) if target.is_empty() => heading,
        Some((target, Some(heading))) => format!("{target} › {heading}"),
        Some((target, None)) => target,
        None => inline::shortened(address, ADDRESS_LENGTH),
    }
}

/// Something that floats over the note: the sheet's colour, edge and shadow, as the
/// find bar has them, and the interface's type.
pub(super) fn floating(id: &'static str, palette: &Palette) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .occlude()
        .rounded(px(9.))
        .bg(palette.bg)
        .shadow(palette.sheet_shadow())
        .font_family(SANS)
        .text_size(px(12.5))
        .line_height(px(18.))
        .text_color(palette.fg)
}

/// The list of what is offered while something is typed, as the source view's list shows it.
/// A long heading is cut short, so that what is said of it is still in the list.
fn offered(offer: &Offer, palette: &Palette, cx: &mut Context<InlineEditor>) -> AnyElement {
    floating("inline-offer", palette)
        .flex()
        .flex_col()
        .min_w(px(220.))
        .max_w(px(460.))
        .p(px(4.))
        .children(offer.items.iter().enumerate().map(|(ix, item)| {
            div()
                .id(("inline-offer-row", ix))
                .role(Role::Button)
                .aria_label(item.label.clone())
                .flex()
                .items_center()
                .justify_between()
                .gap(px(18.))
                .h(px(26.))
                .px(px(8.))
                .rounded(px(5.))
                .when(ix == offer.selected, |row| row.bg(palette.selection))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .child(SharedString::from(item.label.clone())),
                )
                .children(item.detail.clone().map(|detail| {
                    div()
                        .flex_none()
                        .whitespace_nowrap()
                        .italic()
                        .text_color(palette.muted)
                        .child(SharedString::from(detail))
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        this.accept(ix, window, cx);
                        cx.stop_propagation();
                    }),
                )
        }))
        .into_any_element()
}

/// A link's popover: where the link goes, and the way to its markdown.
fn link_popover(link: &LinkHit, palette: &Palette, cx: &mut Context<InlineEditor>) -> AnyElement {
    floating("inline-link", palette)
        .flex()
        .items_center()
        .gap(px(10.))
        .pl(px(11.))
        .pr(px(5.))
        .py(px(5.))
        .on_hover(cx.listener(|this, over: &bool, _, cx| {
            if let Some(hover) = this.hover.as_mut() {
                hover.over_popover = *over;
            }
            if !*over {
                this.leave_soon(cx);
            }
        }))
        .child(
            div()
                .whitespace_nowrap()
                .text_color(palette.secondary)
                .child(SharedString::from(link_label(&link.address))),
        )
        .child(
            div()
                .id("inline-link-edit")
                .role(Role::Button)
                .aria_label(lang::inline::edit_link())
                .px(px(9.))
                .py(px(2.))
                .rounded(px(6.))
                .bg(palette.field)
                .hover(|edit| edit.bg(palette.hover))
                .active(|edit| edit.bg(palette.pressed))
                .cursor_pointer()
                .child(lang::common::edit())
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        this.edit_link(window, cx);
                        cx.stop_propagation();
                    }),
                ),
        )
        .into_any_element()
}

/// The title bar of a drawn code block, as the read view has it. The Kit writes the
/// language's name in the block's corner itself when it is given nothing else to put
/// there, which it cannot be here, so the bar is drawn over it on the block's own
/// colour. `at` is where the block's code begins in the note.
fn code_corner(at: usize, code: &Code, palette: &Palette, cx: &App) -> AnyElement {
    let edit = EditCode { at, drawn: false };
    div()
        // Each block's buttons are its own: two that shared a name would share a press.
        .id(("inline-code-bar", at))
        .w_full()
        .rounded_t(px(10.))
        .bg(palette.code_background)
        .child(reader::code_bar(
            code.lang.clone(),
            code.text.clone(),
            edit,
            cx,
        ))
        .into_any_element()
}

/// A block as its markdown: one leaf holding `shown`. `marker` is a highlight's ink.
fn raw_node(
    kind: Kind,
    shown: &str,
    key: u64,
    composing: Option<Range<usize>>,
    styled: &[(Range<usize>, markdown::Style)],
    marker: Hsla,
    separator: bool,
) -> BlockNode {
    if matches!(kind, Kind::Code | Kind::Diagram | Kind::FrontMatter) {
        let code = CodeBlock::from_code(shown.to_owned(), None::<SharedString>);
        return BlockNode::CodeBlock(code.with_leaf_key(key));
    }
    let paragraph = raw_paragraph(shown, key, composing, styled, marker);
    match kind {
        Kind::Heading(level) => BlockNode::Heading {
            level,
            children: paragraph,
            span: None,
        },
        _ => BlockNode::Paragraph(paragraph.with_separator(separator)),
    }
}

/// Whether the row at `range` is the blank line that separates two blocks, which both
/// views draw shorter than a line of text: the first of the blank lines after a block. The
/// parser says the same of a row it draws (`patches/gpui-base/0007-separator-lines.patch`).
fn separates(text: &str, range: &Range<usize>) -> bool {
    !text.is_empty()
        && text[range.clone()].trim().is_empty()
        && text[..range.start]
            .lines()
            .next_back()
            .is_none_or(|line| !line.trim().is_empty())
}

/// Markdown as it is written, as one keyed leaf: the text between two marks drawn as the
/// marks make it, and what an input method is composing underlined.
fn raw_paragraph(
    shown: &str,
    key: u64,
    composing: Option<Range<usize>>,
    styled: &[(Range<usize>, markdown::Style)],
    marker: Hsla,
) -> Paragraph {
    let sound = |range: &Range<usize>| {
        range.start < range.end
            && range.end <= shown.len()
            && shown.is_char_boundary(range.start)
            && shown.is_char_boundary(range.end)
    };
    let composing = composing.filter(|range| sound(range));
    // The text between two marks is drawn as the marks make it, as the source view
    // draws it, and what an input method is composing is underlined. The stretches are
    // cut where either begins or ends, so that no two overlap.
    let mut cuts: Vec<usize> = styled
        .iter()
        .filter(|(range, _)| sound(range))
        .flat_map(|(range, _)| [range.start, range.end])
        .chain(composing.iter().flat_map(|range| [range.start, range.end]))
        .collect();
    cuts.sort_unstable();
    cuts.dedup();
    let marks: Vec<(Range<usize>, TextMark)> = cuts
        .windows(2)
        .filter_map(|cut| {
            let range = cut[0]..cut[1];
            let style = styled
                .iter()
                .find(|(styled, _)| styled.start <= range.start && range.end <= styled.end)
                .map(|(_, style)| *style)
                .unwrap_or_default();
            let underline = composing.as_ref().is_some_and(|composing| {
                composing.start <= range.start && range.end <= composing.end
            });
            let mark = TextMark {
                bold: style.bold,
                italic: style.italic,
                strikethrough: style.strike,
                code: style.code && !style.muted,
                highlight: (style.highlight && !style.muted).then_some(marker),
                underline,
                ..TextMark::default()
            };
            (mark != TextMark::default()).then_some((range, mark))
        })
        .collect();
    let mut run = InlineNode::new(shown.to_owned());
    if !marks.is_empty() {
        run = run.marks(marks);
    }
    let mut paragraph = Paragraph::default();
    paragraph.push(run);
    paragraph.with_leaf_key(key)
}

/// The key of a cell of a table drawn as a grid: the part's place in the note, the row
/// and the column, above every key [`parts`] gives out.
fn grid_key(part: usize, row: usize, column: usize) -> u64 {
    (1 << 60) | ((part as u64) << 32) | ((row as u64) << 16) | column as u64
}

/// Stretches of a leaf's text and how each is drawn.
type Marked = Vec<(Range<usize>, markdown::Style)>;
/// Stretches of a leaf's text and the colour each is drawn in.
type Coloured = Vec<(Range<usize>, Hsla)>;

/// The note's styled stretches inside `range`, as places in it, and the colours of
/// those that are marks, links or tags, as the source view colours them.
fn styles_in(scan: &Scan, range: &Range<usize>, palette: &Palette) -> (Marked, Coloured) {
    let styled: Vec<(Range<usize>, markdown::Style)> = scan
        .spans
        .iter()
        .skip_while(|span| span.range.end <= range.start)
        .take_while(|span| span.range.start < range.end)
        .filter_map(|span| {
            let from = span.range.start.max(range.start) - range.start;
            let to = span.range.end.min(range.end) - range.start;
            (from < to).then_some((from..to, span.style))
        })
        .collect();
    let dimmed = styled
        .iter()
        .filter_map(|(range, style)| {
            let colour = if style.muted {
                palette.muted
            } else if style.link {
                palette.accent
            } else if style.tag {
                palette.secondary
            } else {
                return None;
            };
            Some((range.clone(), colour))
        })
        .collect();
    (styled, dimmed)
}

/// The stretches of `ranges`, which are in order, that overlap `within`.
fn overlapping<'a>(
    ranges: &'a [Range<usize>],
    within: &Range<usize>,
) -> impl Iterator<Item = &'a Range<usize>> {
    let first = ranges.partition_point(|range| range.end <= within.start);
    let end = within.end;
    ranges[first..]
        .iter()
        .take_while(move |range| range.start < end)
}

impl Render for InlineEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(feature = "driver")]
        let started = std::time::Instant::now();
        let palette = Palette::global(cx).clone();
        let note_type = NoteType::global(cx);
        let (text, mut selection, mut reversed, mut head, focus) = {
            let editor = self.editor.read(cx);
            (
                editor.value(),
                editor.selected_range(),
                editor.is_selection_reversed(),
                editor.cursor(),
                editor.focus_handle(cx),
            )
        };
        let composing = self
            .editor
            .update(cx, |editor, cx| editor.marked_text_range(window, cx))
            .map(|units| {
                inline::from_utf16(&text, units.start)..inline::from_utf16(&text, units.end)
            });
        // What the workspace knows of the note: its styles, its misspelt words, what
        // Find has found, and where its images are.
        struct Known {
            folding: Folding,
            embeds: Embeds,
            extensions: Arc<MarkdownExtensions>,
            scan: Option<Rc<Scan>>,
            misspelt: Vec<Range<usize>>,
            found: Vec<Range<usize>>,
            current: Option<Range<usize>>,
            root: std::path::PathBuf,
            note: std::path::PathBuf,
            editing: bool,
            /// The line with the caret goes to the middle of the page when it moves.
            held: bool,
            /// The lines being written, when the other blocks are to step back.
            lit: Option<Range<usize>>,
        }
        let Some(mut known) = self
            .workspace
            .read_with(cx, |workspace, cx| {
                let current = text == workspace.text;
                let (found, at) = workspace.found();
                self.places = workspace.note_folder.clone();
                let (root, note) = workspace
                    .place_on_show()
                    .unwrap_or_else(|| (workspace.root.clone(), Default::default()));
                if workspace.doc.is_some() {
                    workspace.note_folder.set(&root, &note);
                }
                Known {
                    folding: workspace.folding(&text, cx),
                    embeds: workspace.embeds(),
                    extensions: Arc::new(workspace.read_extensions.clone()),
                    scan: current.then(|| workspace.scan.clone()),
                    misspelt: if current {
                        russmd_core::spelling::to_underline(
                            &workspace.misspelt,
                            workspace.seen_caret,
                        )
                    } else {
                        Vec::new()
                    },
                    found: if current { found.to_vec() } else { Vec::new() },
                    current: at.and_then(|at| found.get(at).cloned()).filter(|_| current),
                    root,
                    note,
                    editing: workspace.mode == Mode::Edit,
                    held: workspace.steady.is_held(),
                    lit: workspace.steady.lit().filter(|_| current).cloned(),
                }
            })
            .ok()
        else {
            return div().into_any_element();
        };
        let changed = self
            .parsed
            .as_ref()
            .is_none_or(|parsed| parsed.text != text);
        let new_note = self.note.as_ref() != Some(&known.note);
        if new_note {
            self.note = Some(known.note.clone());
            self.scroll.set_offset(point(px(0.), px(0.)));
            self.seen = None;
            self.seen_tail = None;
            self.leave();
        }
        let loaded = !new_note && self.parsed.is_some();
        let grown = self
            .parsed
            .as_ref()
            .is_some_and(|parsed| parsed.text.len() < text.len());
        self.parse(&text, &known.extensions, &known.embeds, cx);
        // An image or a file the caret has come to is selected whole, and stays drawn,
        // unless its markdown is what is being typed.
        if known.editing && composing.is_none() {
            self.follow_writing(head, changed, grown);
            if focus.is_focused(window)
                && let Some((whole, backwards)) = self.whole_pictures(&selection, reversed)
            {
                self.editor.update(cx, |editor, cx| {
                    editor.set_selected_range_with_direction(whole.clone(), backwards, cx);
                });
                let to = if backwards { whole.start } else { whole.end };
                if self.placed == Some(head) {
                    self.placed = Some(to);
                }
                (selection, reversed, head) = (whole, backwards, to);
            }
        }
        if let Some((_, animation)) = &mut self.tick
            && !animation.advance(window)
        {
            self.tick = None;
        }
        #[cfg(feature = "driver")]
        let parsed_at = started.elapsed();

        // In a table drawn as a grid the caret is kept in a cell's text. A key that puts
        // it on a bar, in the spaces round a cell or on the row of dashes moves it on to
        // the next cell the way it went, or back to the one before. A space typed at the
        // end of a cell stays where it was typed: the cell is drawn with it.
        let grid = self.parsed.as_ref().and_then(|parsed| {
            let cells = parsed.tables.at(head)?;
            // Only top-level tables are editable grids. A nested table is part of
            // its parent's raw markdown, including the pipes and separator row.
            let ix = parsed.parts.partition_point(|part| part.source.end <= head);
            let part = parsed.parts.get(ix).or_else(|| parsed.parts.last())?;
            (part.kind == Kind::Table && (part.content.start..=part.content.end).contains(&head))
                .then_some(cells)
        });
        let typed_in_cell = changed
            && grid.is_some_and(|cells| {
                cells
                    .between
                    .iter()
                    .flatten()
                    .any(|cell| cell.start <= head && head <= cell.end)
            });
        // It stays there until the caret goes somewhere else, however often it is drawn.
        if typed_in_cell {
            self.spaced = Some(head);
        } else if self.spaced != Some(head) {
            self.spaced = None;
        }
        let snapped = (known.editing
            && selection.is_empty()
            && composing.is_none()
            && !self.dragging
            && self.spaced.is_none())
        .then(|| grid?.snap(head, self.seen.is_none_or(|seen| head >= seen)))
        .flatten();
        let (head, selection) = match snapped {
            Some(to) => {
                self.editor
                    .update(cx, |editor, cx| editor.set_selected_range(to..to, cx));
                (to, to..to)
            }
            None => (head, selection),
        };

        // A caret this view did not put where it is has been moved by a key of the
        // editor's, by typing or by the workspace: it is on the later row of a wrap, and
        // keeps no column.
        if self.placed != Some(head) {
            self.placed = None;
            self.column = None;
            self.affinity = CaretAffinity::Downstream;
        }
        // The view follows the caret, and the moving end of a selection while its other
        // end stays put, as a selection grows by the keyboard or a drag. A selection made
        // all at once, a word or all of the note, is left where it is drawn.
        let tail = if reversed {
            selection.end
        } else {
            selection.start
        };
        let in_view = std::mem::take(&mut self.in_view);
        let on_picture = self.picture_selected(cx).is_some();
        let reveal = !in_view
            && (self.seen, self.seen_tail) != (Some(head), Some(tail))
            && (selection.is_empty()
                || on_picture
                || (self.seen_tail == Some(tail) && selection != (0..text.len())));
        // The caret moves with what is typed or deleted at it, and stays where it was for
        // a change made elsewhere, as a task ticked with the mouse.
        let moved = self.seen != Some(head);
        let selection_changed = moved || self.seen_tail != Some(tail);
        if selection_changed || changed {
            self.dismissed_bar = false;
        }
        self.seen = Some(head);
        self.seen_tail = Some(tail);

        let focused = focus.is_focused(window) && known.editing;
        // Blink only while idle. Keep the caret geometry for scrolling, completions
        // and input methods even during the invisible half of a blink.
        let blink = focused && selection.is_empty() && composing.is_none() && !motion::still();
        if !blink || changed || selection_changed || self.blink.is_none() {
            self.caret_hidden = false;
            self.blink = blink.then(|| {
                cx.spawn(async move |this, cx| {
                    for _ in 0..10 {
                        cx.background_executor()
                            .timer(Duration::from_millis(500))
                            .await;
                        if this
                            .update(cx, |this, cx| {
                                this.caret_hidden = !this.caret_hidden;
                                cx.notify();
                            })
                            .is_err()
                        {
                            break;
                        }
                    }
                })
            });
        }
        if changed {
            // What was offered, and what the pointer was on, were of the text as it was.
            // Notes are offered for what is typed, as the source view offers them.
            self.first_click = None;
            self.hover = None;
            self.offer = None;
            if loaded && focused && moved && selection.is_empty() && composing.is_none() {
                let today = Session::global(cx).clock.today();
                let columns = Session::global(cx).settings.board_columns();
                let items = self
                    .linked
                    .offer(self.editor.read(cx).text(), head, today, &columns);
                if !items.is_empty() {
                    self.offer = Some(Offer {
                        at: head,
                        items,
                        selected: 0,
                    });
                }
            }
        } else if self.offer.as_ref().is_some_and(|offer| offer.at != head) {
            self.offer = None;
        }
        self.keep_about(window, cx);
        self.keep_board(window, cx);
        // A diagram whose source is shown has its drawing under it.
        let mut previews: HashMap<usize, AnyElement> = HashMap::new();
        if known.editing
            && let Some(ix) = self.parsed.as_ref().map(|parsed| {
                parsed
                    .parts
                    .partition_point(|part| part.source.end <= head)
                    .min(parsed.parts.len().saturating_sub(1))
            })
            && self
                .parsed
                .as_ref()
                .and_then(|parsed| parsed.parts.get(ix))
                .is_some_and(|part| !self.stays_drawn(part))
            && let Some(preview) = self.preview(ix, &palette, &note_type)
        {
            previews.insert(ix, preview);
        }
        // The caret is where it can be seen: whatever took it under a folded heading, a key
        // or Undo or a change made elsewhere, opens the heading.
        if known.editing && known.folding.open_at(head) {
            let workspace = self.workspace.clone();
            cx.defer(move |cx| {
                let _ = workspace.update(cx, |workspace, cx| workspace.open_folds_at(head, cx));
            });
        }
        let folded = known.folding.hidden();
        let describing = self.describing(window, cx);
        let Some(parsed) = self.parsed.as_ref() else {
            return div().into_any_element();
        };
        // The parts that are under a folded heading, and draw nothing.
        let hidden: Vec<bool> = parsed
            .parts
            .iter()
            .map(|part| {
                let after = folded.partition_point(|range| range.start <= part.content.start);
                after > 0 && part.content.start < folded[after - 1].end
            })
            .collect();
        let last = parsed.parts.len().saturating_sub(1);
        // The place whose block shows its markdown. It is the caret's. What is selected is
        // shown as it is drawn, so that a format can be seen to change, unless it is the
        // markdown itself that is selected. Nothing changes while the mouse button is
        // down, so the words do not move from under the pointer.
        let revealed = if self.dragging && composing.is_none() {
            self.revealed
        } else if selection.is_empty()
            || composing.is_some()
            || parsed.is_markdown(&selection, &self.linked.scan().literal_lines())
        {
            Some(head)
        } else {
            None
        };
        self.revealed = revealed;
        // The parts that show their markdown, and how much of each: the block, and any
        // blank lines after it as far as the caret or the selection goes into them.
        let shown: Vec<Option<Range<usize>>> = parsed
            .parts
            .iter()
            .enumerate()
            .map(|(ix, part)| {
                if hidden[ix] || self.stays_drawn(part) {
                    return None;
                }
                let holds = |offset: usize| {
                    part.source.contains(&offset) || (ix == last && offset >= part.source.end)
                };
                let at = revealed.filter(|at| holds(*at));
                if (at.is_none() && !part.pending) || !known.editing {
                    return (part.kind == Kind::Loose).then(|| part.content.clone());
                }
                let touches =
                    selection.start < part.source.end && selection.end > part.source.start;
                let within = if touches || holds(selection.start) {
                    selection.clone()
                } else {
                    at.map_or(part.content.clone(), |at| at..at)
                };
                let from = within.start.clamp(part.source.start, part.content.start);
                let to = within
                    .end
                    .clamp(part.content.end, part.source.end.max(part.content.end));
                // The line break that ends the block has no row of its own: shown, it
                // would push down all that is below for as long as it is selected.
                let to = match text.get(part.content.end..to) {
                    Some("\n" | "\r\n") if ix != last => part.content.end,
                    _ => to,
                };
                Some(from..to)
            })
            .collect();
        // The parts that are drawn as the read view draws them and have the caret, while the
        // mouse button is down on them, or some of the selection.
        let selected: Vec<bool> = parsed
            .parts
            .iter()
            .enumerate()
            .map(|(ix, part)| {
                let holds_head =
                    part.source.contains(&head) || (ix == last && head >= part.source.end);
                known.editing
                    && !hidden[ix]
                    && shown[ix].is_none()
                    && !self.stays_drawn(part)
                    && (holds_head
                        || (selection.start < part.source.end && selection.end > part.source.start))
            })
            .collect();
        let style = reader::style(&palette, cx);
        let (root, note) = (known.root.clone(), known.note.clone());
        let dark = if palette.dark {
            reading::dark_pictures(&text)
        } else {
            Default::default()
        };
        let mut context = RenderContext::from_app(cx)
            .with_style(style)
            .with_markdown_extensions(known.extensions.clone())
            .with_body_font_size(px(note_type.size))
            .with_image_source(move |address| reader::themed_image(&root, &note, &dark, address))
            // A link in a drawn block is followed as the read view follows it.
            .on_link_click(|address, _, window, cx| {
                window.dispatch_action(
                    Box::new(OpenLink {
                        address: address.clone(),
                    }),
                    cx,
                );
            });

        // A table the caret or the selection is in stays a grid, each cell showing its
        // own markdown. With the caret in the blank lines after it, it shows its markdown
        // as any block does, since a grid has nowhere to draw the caret there.
        let grids: Vec<Option<table::Cells>> = parsed
            .parts
            .iter()
            .zip(&shown)
            .map(|(part, shown)| {
                let inside = revealed
                    .is_some_and(|at| (part.content.start..=part.content.end).contains(&at));
                let mut cells = (part.kind == Kind::Table && shown.is_some() && inside)
                    .then(|| parsed.tables.at(part.content.start).cloned())
                    .flatten()?;
                // A caret in the spaces round a cell's text is drawn in the cell, with the
                // spaces between it and the text.
                for (row, whole) in cells.rows.iter_mut().zip(&cells.between) {
                    for (cell, whole) in row.iter_mut().zip(whole) {
                        if whole.start <= head && head <= whole.end {
                            *cell = cell.start.min(head)..cell.end.max(head);
                        }
                    }
                }
                Some(cells)
            })
            .collect();
        let mut behind: HashMap<u64, Tints> = HashMap::new();
        let mut wavy: Vec<(u64, Range<usize>, Hsla)> = Vec::new();
        // After measuring once, one spacer per distant run keeps scroll
        // coordinates exact. Always lay out a block changing presentation,
        // and the destination of a jump even if it is far off screen.
        let viewport = self.scroll.bounds();
        let measured = (note_type, viewport.size.width);
        let previous = self.frame.borrow();
        let reuse = !new_note
            && parsed.parts.len() > 150
            && !previous.parts.is_empty()
            && self.measured == Some(measured)
            && viewport.size.height > px(0.);
        self.measured = Some(measured);
        // A split or join changes indices. Match unchanged blocks by
        // source position until the two frames agree again.
        let same_count = previous.parts.len() == parsed.parts.len();
        let old_delta = previous.length as isize - text.len() as isize;
        let mut past_edit = false;
        let mut y = self.scroll.offset().y;
        let reach = viewport.size.height.max(px(400.));
        let mut skipped = vec![false; parsed.parts.len()];
        let mut frame_parts = Vec::with_capacity(parsed.parts.len());
        let mut raws: Vec<Option<BlockNode>> = Vec::with_capacity(parsed.parts.len());
        let mut caret = None;
        for (ix, (part, shown)) in parsed.parts.iter().zip(&shown).enumerate() {
            if hidden[ix] {
                past_edit |= part.pending;
                skipped[ix] = true;
                frame_parts.push(Shown {
                    bounds: Bounds::default(),
                    source: part.source.clone(),
                    content: part.content.clone(),
                    raw: None,
                    grid: false,
                    hidden: true,
                    leaves: Vec::new(),
                });
                raws.push(None);
                continue;
            }
            if reuse {
                past_edit |= part.pending;
                let old_ix = if same_count {
                    ix
                } else {
                    let offset = if past_edit {
                        part.source.start.saturating_add_signed(old_delta)
                    } else {
                        part.source.start
                    };
                    previous.part_at(offset).unwrap_or(0)
                };
                let old = &previous.parts[old_ix];
                let top = y;
                y += old.bounds.size.height;
                if (y < -reach * 2. || top > reach * 3.)
                    && shown.is_none()
                    // The bar and the view go by where a selection begins and ends.
                    && !(selected[ix]
                        && [head, selection.start]
                            .iter()
                            .any(|at| part.source.contains(at)))
                    && old.raw.is_none()
                    // It has no height to go by.
                    && !old.hidden
                    && !old.grid
                    && !part.pending
                    && (changed || old.content == part.content)
                {
                    skipped[ix] = true;
                    frame_parts.push(Shown {
                        bounds: old.bounds,
                        source: part.source.clone(),
                        content: part.content.clone(),
                        raw: None,
                        grid: false,
                        hidden: false,
                        leaves: Vec::new(),
                    });
                    raws.push(None);
                    continue;
                }
            }
            let grid = grids[ix].as_ref();
            // Keep complex blocks, selections and composition fully editable.
            let focused = shown.as_ref().and_then(|range| {
                if grid.is_some()
                    || composing.is_some()
                    || !matches!(part.kind, Kind::Heading(_) | Kind::Text)
                {
                    return None;
                }
                // A block that has just been formatted is not read again at once in a long
                // note. Its marks stay out of sight until it has been.
                let formatted = part.pending && !selection.is_empty();
                let is_plain = part.leaves.len() == 1 && part.leaves[0].task.is_none();
                if !formatted && (part.pending || !is_plain) {
                    return None;
                }
                let at = revealed.unwrap_or(text.len());
                inline::focused_markup(
                    &text[range.clone()],
                    at.checked_sub(range.start).unwrap_or(usize::MAX),
                    matches!(part.kind, Kind::Heading(_)),
                )
            });
            let leaves: Vec<ShownLeaf> = match (grid, shown) {
                (Some(cells), _) => cells
                    .rows
                    .iter()
                    .enumerate()
                    .flat_map(|(row, cells)| {
                        cells
                            .iter()
                            .enumerate()
                            .map(move |(column, cell)| ShownLeaf {
                                key: grid_key(ix, row, column),
                                base: cell.start,
                                align: Arc::new(Alignment::same(cell.len())),
                                task: None,
                                links: Arc::default(),
                            })
                    })
                    .collect(),
                (None, Some(range)) => vec![ShownLeaf {
                    key: part.raw_key,
                    base: range.start,
                    align: Arc::new(
                        focused
                            .as_ref()
                            .map_or_else(|| Alignment::same(range.len()), |(_, map)| map.clone()),
                    ),
                    task: None,
                    links: Arc::default(),
                }],
                (None, None) => part
                    .leaves
                    .iter()
                    .map(|leaf| ShownLeaf {
                        key: leaf.key,
                        base: leaf.base,
                        align: leaf.align.clone(),
                        task: leaf.task.clone(),
                        links: leaf.links.clone(),
                    })
                    .collect(),
            };
            // What is painted behind the text and under it, leaf by leaf.
            for leaf in &leaves {
                let within = leaf.base..leaf.base + leaf.align.to_source(leaf.align.drawn_len());
                let within = within.start..within.end.max(within.start + 1);
                let local = |range: &Range<usize>| {
                    let from = range.start.max(leaf.base) - leaf.base;
                    let to = range.end.max(leaf.base) - leaf.base;
                    leaf.align.drawn_range(&(from..to))
                };
                let mut tints = Vec::new();
                for found in overlapping(&known.found, &within) {
                    let strong = known.current.as_ref() == Some(found);
                    let range = local(found);
                    if !range.is_empty() {
                        tints.push((
                            range,
                            if strong {
                                palette.current_match
                            } else {
                                palette.accent_wash
                            },
                        ));
                    }
                }
                if (shown.is_some() || selected[ix]) && !selection.is_empty() {
                    let range = local(&selection);
                    if !range.is_empty() {
                        tints.push((range, palette.text_selection));
                    }
                }
                if !tints.is_empty() {
                    behind.insert(leaf.key, tints);
                }
                for word in overlapping(&known.misspelt, &within) {
                    let range = local(word);
                    let stepped_back = known
                        .lit
                        .as_ref()
                        .is_some_and(|lit| word.start >= lit.end || word.end <= lit.start);
                    let colour = if stepped_back {
                        palette.misspelling.opacity(DIMMED)
                    } else {
                        palette.misspelling
                    };
                    if !range.is_empty() {
                        wavy.push((leaf.key, range, colour));
                    }
                }
            }
            if let Some(cells) = grid {
                let composing_in = |cell: &Range<usize>| {
                    composing.as_ref().and_then(|composing| {
                        (composing.start >= cell.start && composing.end <= cell.end)
                            .then(|| composing.start - cell.start..composing.end - cell.start)
                    })
                };
                let mut rows = Vec::with_capacity(cells.rows.len());
                for (row, cells_of_row) in cells.rows.iter().enumerate() {
                    let mut drawn = Vec::with_capacity(cells_of_row.len());
                    for (column, cell) in cells_of_row.iter().enumerate() {
                        let key = grid_key(ix, row, column);
                        let mut styled = Vec::new();
                        if let Some(scan) = &known.scan {
                            let dimmed;
                            (styled, dimmed) = styles_in(scan, cell, &palette);
                            if !dimmed.is_empty() {
                                context =
                                    std::mem::replace(&mut context, RenderContext::from_app(cx))
                                        .with_foreground_ranges(key, dimmed);
                            }
                        }
                        drawn.push(raw_paragraph(
                            &text[cell.clone()],
                            key,
                            composing_in(cell),
                            &styled,
                            palette.marker(),
                        ));
                        if caret.is_none() && cell.start <= head && head <= cell.end {
                            caret = Some((
                                key,
                                Caret {
                                    index: head - cell.start,
                                    affinity: self.affinity,
                                },
                            ));
                        }
                    }
                    rows.push(drawn);
                }
                let aligns = cells
                    .aligns
                    .iter()
                    .map(|align| match align {
                        table::Align::None => ColumnAlign::None,
                        table::Align::Left => ColumnAlign::Left,
                        table::Align::Centre => ColumnAlign::Center,
                        table::Align::Right => ColumnAlign::Right,
                    })
                    .collect();
                raws.push(Some(BlockNode::Table(Table::new(rows, aligns))));
                frame_parts.push(Shown {
                    bounds: Bounds::default(),
                    source: part.source.clone(),
                    content: part.content.clone(),
                    raw: None,
                    grid: true,
                    hidden: false,
                    leaves,
                });
                continue;
            }
            raws.push(shown.as_ref().map(|range| {
                let composing = composing.as_ref().and_then(|composing| {
                    (composing.start >= range.start && composing.end <= range.end)
                        .then(|| composing.start - range.start..composing.end - range.start)
                });
                // The marks are dimmed, and the text between them drawn as they make it,
                // as the source view does both.
                let mut styled: Vec<(Range<usize>, markdown::Style)> = Vec::new();
                if let Some(scan) = &known.scan {
                    let mut dimmed;
                    (styled, dimmed) = styles_in(scan, range, &palette);
                    if let Some((_, map)) = &focused {
                        for (r, _) in &mut styled {
                            *r = map.drawn_range(r);
                        }
                        for (r, _) in &mut dimmed {
                            *r = map.drawn_range(r);
                        }
                        dimmed.retain(|(r, _)| !r.is_empty());
                    }
                    if part.kind == Kind::FrontMatter {
                        context = std::mem::replace(&mut context, RenderContext::from_app(cx))
                            .with_foreground_ranges(
                                part.raw_key,
                                vec![(0..range.len(), palette.secondary)],
                            );
                    } else if !dimmed.is_empty() {
                        context = std::mem::replace(&mut context, RenderContext::from_app(cx))
                            .with_foreground_ranges(part.raw_key, dimmed);
                    }
                }
                raw_node(
                    part.kind,
                    focused
                        .as_ref()
                        .map_or(&text[range.clone()], |(s, _)| s.as_str()),
                    part.raw_key,
                    composing,
                    &styled,
                    palette.marker(),
                    separates(&text, range),
                )
            }));
            if let Some(range) = shown
                && (range.start..=range.end).contains(&head)
                && caret.is_none()
                && (part.source.contains(&head) || head >= part.source.end)
            {
                caret = Some((
                    part.raw_key,
                    Caret {
                        index: focused.as_ref().map_or(head - range.start, |(_, map)| {
                            map.to_drawn(head - range.start)
                        }),
                        affinity: self.affinity,
                    },
                ));
            }
            if selected[ix] && caret.is_none() {
                // Where the caret is in what is drawn: the view follows it.
                let after = leaves.partition_point(|leaf| leaf.base <= head);
                caret = leaves.get(after.saturating_sub(1)).map(|leaf| {
                    let index = leaf.align.to_drawn(head.saturating_sub(leaf.base));
                    let affinity = self.affinity;
                    (leaf.key, Caret { index, affinity })
                });
            }
            frame_parts.push(Shown {
                bounds: Bounds::default(),
                source: part.source.clone(),
                content: part.content.clone(),
                raw: shown.clone(),
                grid: false,
                hidden: false,
                leaves,
            });
        }
        // A block with no text of its own to be tinted, such as a rule or a formula.
        let washed: Vec<usize> = parsed
            .parts
            .iter()
            .enumerate()
            .filter(|(ix, part)| {
                selected[*ix]
                    && part.leaves.is_empty()
                    && selection.start < part.content.end
                    && selection.end > part.content.start
            })
            .map(|(ix, _)| ix)
            .collect();

        drop(previous);
        let nodes: Vec<&BlockNode> = parsed
            .parts
            .iter()
            .zip(&raws)
            .map(|(part, raw)| raw.as_ref().unwrap_or(&part.node))
            .collect();
        // The blocks are made with the note's type in force, as the read view makes
        // them: the Kit sizes a task's box and a list's marker from it.
        let note_text = TextStyleRefinement {
            font_family: Some(note_type.family.into()),
            font_size: Some(px(note_type.size).into()),
            line_height: Some(relative(reader::BODY_LEADING)),
            color: Some(palette.fg),
            ..TextStyleRefinement::default()
        };
        let plain = context.clone().with_style(reader::raw_style(&palette, cx));
        let mut sections = [None, None];
        let mounted = self.mount.and_then(|mount| {
            let ix = self
                .parsed
                .as_ref()?
                .parts
                .iter()
                .position(|part| mount.is_for(part))?;
            raws[ix].is_some().then_some((ix, mount))
        });
        let bare: Vec<bool> = parsed
            .parts
            .iter()
            .zip(&raws)
            .map(|(part, raw)| {
                raw.is_some() && matches!(part.kind, Kind::Code | Kind::Diagram | Kind::FrontMatter)
            })
            .collect();
        // What is not being written steps back, with all that is drawn in it.
        let dims: Vec<bool> = parsed
            .parts
            .iter()
            .map(|part| {
                known.lit.as_ref().is_some_and(|lit| {
                    part.content.start >= lit.end || part.content.end <= lit.start
                })
            })
            .collect();
        let step_back = |ix: usize, drawn: AnyElement| {
            if dims[ix] {
                div()
                    .w_full()
                    .opacity(DIMMED)
                    .child(drawn)
                    .into_any_element()
            } else {
                drawn
            }
        };
        let blocks = window.with_text_style(Some(note_text), |window| {
            let mut next = 0;
            nodes
                .iter()
                .enumerate()
                .filter_map(|(ix, node)| {
                    if ix < next {
                        return None;
                    }
                    if skipped[ix] {
                        let mut height = px(0.);
                        next = ix;
                        while next < skipped.len() && skipped[next] {
                            height += frame_parts[next].bounds.size.height;
                            next += 1;
                        }
                        return Some((ix..next, div().flex_none().h(height).into_any_element()));
                    }
                    Some((ix..ix + 1, {
                        let block = node.render_with_id(
                            ("inline-block", ix),
                            FlowPosition::at(&nodes, ix, ix + 1 == nodes.len()),
                            // Code that shows its markdown has no title bar.
                            if bare.get(ix).copied().unwrap_or(false) {
                                &plain
                            } else if raws[ix].is_some()
                                && let BlockNode::Custom { node, .. } = &parsed.parts[ix].node
                                && let Some(line) = node.data::<reader::HeadingLine>()
                            {
                                sections[usize::from(line.first)].get_or_insert_with(|| {
                                    context.clone().with_style(line.edit_style(&palette, cx))
                                })
                            } else {
                                &context
                            },
                            window,
                            cx,
                        );
                        if raws[ix].is_some()
                            && let Some(preview) = previews.remove(&ix)
                        {
                            return Some((
                                ix..ix + 1,
                                div()
                                    .w_full()
                                    .child(block)
                                    .child(preview)
                                    .into_any_element(),
                            ));
                        }
                        let block = match mounted.filter(|(mounted, _)| *mounted == ix) {
                            Some((_, mount)) => mount.hold(block, &palette),
                            None => block,
                        };
                        step_back(ix, block)
                    }))
                })
                .collect()
        });
        // Copy, in the corner of each code block that is drawn.
        let mut corners: Vec<(usize, u64, AnyElement)> = Vec::new();
        for (ix, (part, raw)) in parsed.parts.iter().zip(&raws).enumerate() {
            if skipped[ix] || raw.is_some() {
                continue;
            }
            for leaf in &part.leaves {
                if let Some(code) = &leaf.code {
                    let corner = code_corner(leaf.base, code, &palette, cx);
                    // It covers the reader's own bar, faded or not.
                    let corner = div()
                        .rounded_t(px(10.))
                        .bg(palette.bg)
                        .child(step_back(ix, corner));
                    corners.push((ix, leaf.key, corner.into_any_element()));
                }
            }
        }
        let mut floats: Vec<(Pin, AnyElement)> = Vec::new();
        if let Some(offer) = self.offer.as_ref().filter(|_| focused) {
            let height = px(offer.items.len() as f32 * 26. + 8.);
            floats.push((Pin::Caret { height }, offered(offer, &palette, cx)));
        }
        // The list after `/` is the workspace's, as it is in the source style.
        if focused
            && let Ok(Some((list, height))) = self
                .workspace
                .update(cx, |workspace, cx| workspace.render_slash(&palette, cx))
        {
            floats.push((Pin::Caret { height }, list));
        }
        let selected = self.picture_selected(cx).filter(|_| known.editing);
        if let Some((ix, _)) = selected {
            if (focused || describing)
                && !self.dragging
                && !self.dismissed_bar
                && let Some(bar) = self
                    .about_bar(&palette, cx)
                    .or_else(|| self.board_bar(&palette, cx))
            {
                floats.push((Pin::Picture(ix), bar));
            }
            floats.extend(self.board_field(&palette));
        } else if focused
            && !selection.is_empty()
            && !self.dragging
            && !self.dismissed_bar
            && composing.is_none()
            && formatting::has_words(
                &self.editor.read(cx).value(),
                &selection,
                &self.linked.scan().literal_lines(),
            )
        {
            floats.push((
                Pin::Above(selection.clone()),
                format_bar::bar(
                    &self
                        .workspace
                        .read_with(cx, |workspace, cx| workspace.formats(&selection, cx))
                        .unwrap_or_default(),
                    &palette,
                ),
            ));
        }
        // Where a link goes, while it is typed, in the bar's place.
        if known.editing
            && let Ok(Some((over, bar))) = self
                .workspace
                .update(cx, |workspace, cx| workspace.address_bar(&palette, cx))
        {
            floats.push((Pin::Above(over), bar));
        }
        if let Some(hover) = self.hover.as_ref().filter(|hover| hover.shown) {
            floats.push((
                Pin::Leaf {
                    key: hover.link.key,
                    index: hover.link.range.start,
                },
                link_popover(&hover.link, &palette, cx),
            ));
        }

        let rings = if known.editing {
            // What Find is on may be in a picture's description, which is not drawn.
            let found = known.current.clone().unwrap_or_default();
            let mut rings = self.ringed(&selection);
            rings.extend(self.ringed(&found));
            rings.dedup();
            rings
        } else {
            Vec::new()
        };
        let head_picture = (caret.is_none() && known.editing)
            .then(|| self.picture_part(head).map(|(ix, _)| ix))
            .flatten();
        let overlay = self.overlay(&palette).filter(|_| known.editing);
        let places = self.places.clone();
        places.set_editing(known.editing);
        places.set_outlined(!rings.is_empty());
        places.forget_places();

        let end_space = if Session::global(cx).settings.typewriter {
            (self.scroll.bounds().size.height / 2.).max(px(reader::END_SPACE))
        } else {
            px(reader::END_SPACE)
        };
        let weak = cx.weak_entity();
        let workspace = self.workspace.clone();
        div()
            .id("inline-editor")
            .capture_action(cx.listener(|this, action: &OpenLink, window, cx| {
                if let Some(at) = action
                    .address
                    .strip_prefix('#')
                    .and_then(|key| this.parsed.as_ref()?.targets.get(key))
                    .copied()
                {
                    this.move_to(at, CaretAffinity::Downstream, false, cx);
                    this.editor
                        .update(cx, |editor, cx| editor.focus(window, cx));
                    cx.stop_propagation();
                }
            }))
            // A click anywhere on a file's card opens it in the read view. Here it selects
            // the card, and only the card's button opens the file.
            .capture_action(cx.listener(|_, action: &OpenFile, _, cx| {
                if action.whole_card {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|_, action: &OpenClip, _, cx| {
                if action.whole_card {
                    cx.stop_propagation();
                }
            }))
            .on_action(cx.listener(|this, _: &EditDiagramLabel, window, cx| {
                this.open_field(false, None, window, cx);
            }))
            .on_action(cx.listener(|this, _: &EditDiagramDetails, window, cx| {
                this.open_field(true, None, window, cx);
            }))
            .on_action(cx.listener(|this, _: &EditDiagramSource, window, cx| {
                this.edit_source(window, cx);
            }))
            .on_action(cx.listener(|this, action: &AddToDiagram, window, cx| {
                this.add_to_board(action.key, window, cx);
            }))
            .on_action(cx.listener(|this, action: &ChooseInDiagram, window, cx| {
                this.choose_in_board(action.key, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ReverseDiagramLine, window, cx| {
                this.change_piece(|part| Edit::Reverse { part }, window, cx);
            }))
            .on_action(cx.listener(|this, _: &RemoveDiagramPart, window, cx| {
                this.change_piece(|part| Edit::Remove { part }, window, cx);
            }))
            .on_action(cx.listener(|this, _: &MoveDiagramPartUp, window, cx| {
                this.change_piece(|part| Edit::Move { part, later: false }, window, cx);
            }))
            .on_action(cx.listener(|this, _: &MoveDiagramPartDown, window, cx| {
                this.change_piece(|part| Edit::Move { part, later: true }, window, cx);
            }))
            .on_action(cx.listener(|this, _: &EditImageMarkdown, window, cx| {
                this.edit_picture_markdown(window, cx);
            }))
            .on_action(cx.listener(|this, _: &DescribeImage, window, cx| {
                this.focus_description(window, cx);
            }))
            // A picture is stepped over whole, by whichever key comes to it.
            .capture_action(cx.listener(|this, _: &MoveLeft, window, cx| {
                if this.step_board(-1., 0., window, cx)
                    || this.step_off(false, false, false, window, cx)
                {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveRight, window, cx| {
                if this.step_board(1., 0., window, cx)
                    || this.step_off(true, false, false, window, cx)
                {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveToPreviousWord, window, cx| {
                if this.step_off(false, false, false, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveToNextWord, window, cx| {
                if this.step_off(true, false, false, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(
                |this, _: &gpui_kit::base::actions::SelectLeft, window, cx| {
                    if this.step_off(false, false, true, window, cx) || this.grow(false, cx) {
                        cx.stop_propagation();
                    }
                },
            ))
            .capture_action(cx.listener(
                |this, _: &gpui_kit::base::actions::SelectRight, window, cx| {
                    if this.step_off(true, false, true, window, cx) || this.grow(true, cx) {
                        cx.stop_propagation();
                    }
                },
            ))
            // What is pasted, or brought back, is not being typed: it is drawn at once.
            .capture_action(cx.listener(|this, _: &Paste, window, cx| {
                if !this.line_beside(true, window, cx) {
                    this.replace_drawn("", window, cx);
                }
                this.settle();
            }))
            // The rest of it is the workspace's to do, with the marks in one step.
            .capture_action(cx.listener(|this, _: &PasteWithFormatting, window, cx| {
                this.line_beside(true, window, cx);
                this.settle();
            }))
            .capture_action(cx.listener(|this, _: &Undo, _, _| this.settle()))
            .capture_action(cx.listener(|this, _: &Redo, _, cx| {
                this.settle();
                let _ = this.workspace.update(cx, |workspace, _| workspace.redoes());
            }))
            .size_full()
            .relative()
            // The note scrolls under the same margin below the header as the read view.
            .pt(px(reader::PAGE_TOP))
            // The moves that depend on how the text is laid out here are taken before
            // the editor state, which would make them in its own layout, sees them.
            .capture_action(cx.listener(|this, _: &MoveUp, window, cx| {
                if this.choose(false, cx)
                    || this.step_board(0., -1., window, cx)
                    || this.step_off(false, true, false, window, cx)
                    || (!this.describing(window, cx) && this.vertical(false, false, None, cx))
                {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveDown, window, cx| {
                if this.choose(true, cx)
                    || this.step_board(0., 1., window, cx)
                    || this.step_off(true, true, false, window, cx)
                    || (!this.describing(window, cx) && this.vertical(true, false, None, cx))
                {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(
                |this, _: &gpui_kit::base::actions::SelectUp, window, cx| {
                    if this.step_off(false, true, true, window, cx)
                        || (!this.describing(window, cx) && this.vertical(false, true, None, cx))
                    {
                        cx.stop_propagation();
                    }
                },
            ))
            .capture_action(cx.listener(
                |this, _: &gpui_kit::base::actions::SelectDown, window, cx| {
                    if this.step_off(true, true, true, window, cx)
                        || (!this.describing(window, cx) && this.vertical(true, true, None, cx))
                    {
                        cx.stop_propagation();
                    }
                },
            ))
            .capture_action(cx.listener(|this, _: &MovePageUp, window, cx| {
                if this.describing(window, cx) {
                    return;
                }
                let page = this.frame.borrow().viewport.size.height * 0.9;
                if this.vertical(false, false, Some(page), cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &MovePageDown, window, cx| {
                if this.describing(window, cx) {
                    return;
                }
                let page = this.frame.borrow().viewport.size.height * 0.9;
                if this.vertical(true, false, Some(page), cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveHome, _, cx| {
                if this.row_edge(false, false, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveEnd, _, cx| {
                if this.row_edge(true, false, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &SelectToStartOfLine, _, cx| {
                if this.row_edge(false, true, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &SelectToEndOfLine, _, cx| {
                if this.row_edge(true, true, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &Copy, _, cx| {
                this.tidy(cx);
                let html = this.copied_as_html(cx);
                let words = this.copied(cx);
                if html.is_some() || words.is_some() {
                    let words = words.unwrap_or_else(|| this.selected(cx));
                    rich::keep(words, html, cx);
                    cx.stop_propagation();
                }
            }))
            // A driver run can ask for the user's clipboard to be left alone, as Copy on
            // drawn code does, and is told what the editor state would have copied.
            .when(
                cfg!(feature = "driver")
                    && std::env::var_os("RUSSMD_DRIVER_KEEP_CLIPBOARD").is_some(),
                |this| {
                    this.capture_action(cx.listener(|this, _: &Copy, _, cx| {
                        let editor = this.editor.read(cx);
                        let text = editor.value();
                        let copied = text.get(editor.selected_range()).unwrap_or_default();
                        eprintln!("russmd: copied: {}", copied.replace('\n', "\\n"));
                        cx.stop_propagation();
                    }))
                },
            )
            // While notes are offered, the keys that choose among them are the list's.
            .capture_action(cx.listener(|this, _: &Enter, window, cx| {
                if let Some(chosen) = this.offer.as_ref().map(|offer| offer.selected) {
                    this.accept(chosen, window, cx);
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                if this.is_linking(window, cx) {
                    // The field's own.
                } else if this.leave_piece(window, cx) {
                    cx.stop_propagation();
                } else if this.describing(window, cx) {
                    this.leave_description(window, cx);
                    cx.stop_propagation();
                } else if this.offer.is_none() && (this.leave_markdown(cx) || this.leave_source(cx))
                {
                    cx.stop_propagation();
                } else if this.offer.take().is_some()
                    || this.hover.take().is_some_and(|hover| hover.shown)
                {
                    cx.notify();
                    cx.stop_propagation();
                } else if !this.dismissed_bar && !this.editor.read(cx).selected_range().is_empty() {
                    this.dismissed_bar = true;
                    cx.notify();
                    cx.stop_propagation();
                }
            }))
            // In a table drawn as a grid, deleting stops at the edges of a cell, so that
            // two cells are not run together by taking the bar between them.
            .capture_action(cx.listener(|this, _: &Backspace, window, cx| {
                if this.piece_with_keys(window, cx).is_some() {
                    window.dispatch_action(Box::new(RemoveDiagramPart), cx);
                    cx.stop_propagation();
                    return;
                }
                let head = this.editor.read(cx).cursor();
                if this
                    .cell_at_caret(cx)
                    .is_some_and(|cell| head == cell.start)
                    || this.delete_reaches_picture(false, window, cx)
                    || this.replace_drawn("", window, cx)
                {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &Delete, window, cx| {
                if this.piece_with_keys(window, cx).is_some() {
                    window.dispatch_action(Box::new(RemoveDiagramPart), cx);
                    cx.stop_propagation();
                    return;
                }
                let head = this.editor.read(cx).cursor();
                if this.cell_at_caret(cx).is_some_and(|cell| head == cell.end)
                    || this.delete_reaches_picture(true, window, cx)
                    || this.replace_drawn("", window, cx)
                {
                    cx.stop_propagation();
                }
            }))
            // In a table `⇥`, `⇧⇥` and `↩` move through it, as in the source style.
            .capture_action(cx.listener(|this, _: &IndentInline, window, cx| {
                if this.board.is_some() && this.cycle_board(true, window, cx) {
                    cx.stop_propagation();
                } else if this.picture_with_keys(window, cx).is_some() {
                    // On to the bar, as `⇥` goes on to a field anywhere else.
                    cx.stop_propagation();
                    window.dispatch_action(Box::new(DescribeImage), cx);
                } else if this.takes_table_keys(cx) {
                    cx.stop_propagation();
                    window.dispatch_action(Box::new(NextTableCell), cx);
                }
            }))
            .capture_action(cx.listener(|this, _: &OutdentInline, window, cx| {
                if this.board.is_some() && this.cycle_board(false, window, cx) {
                    cx.stop_propagation();
                } else if this.takes_table_keys(cx) {
                    cx.stop_propagation();
                    window.dispatch_action(Box::new(PreviousTableCell), cx);
                }
            }))
            .capture_action(cx.listener(|this, action: &Enter, window, cx| {
                if this.piece_with_keys(window, cx).is_some() {
                    this.open_field(false, None, window, cx);
                    cx.stop_propagation();
                } else if this.leave_markdown(cx) || this.line_beside(!action.shift, window, cx) {
                    cx.stop_propagation();
                } else if !action.secondary && !action.shift && this.takes_table_keys(cx) {
                    cx.stop_propagation();
                    window.dispatch_action(Box::new(NewTableRow), cx);
                } else if !action.secondary && !action.shift && this.takes_list_keys(cx) {
                    cx.stop_propagation();
                    window.dispatch_action(Box::new(NextListItem), cx);
                } else if this.replace_drawn("\n", window, cx) {
                    cx.stop_propagation();
                }
            }))
            // The other keys that delete take what is selected first, as ⌫ does.
            .capture_action(
                cx.listener(|this, _: &DeleteToPreviousWordStart, window, cx| {
                    if this.replace_drawn("", window, cx) {
                        cx.stop_propagation();
                    }
                }),
            )
            .capture_action(cx.listener(|this, _: &DeleteToNextWordEnd, window, cx| {
                if this.replace_drawn("", window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &Cut, window, cx| {
                this.tidy(cx);
                let words = this.copied(cx).unwrap_or_else(|| this.selected(cx));
                let html = this.copied_as_html(cx);
                if this.replace_drawn("", window, cx) {
                    rich::keep(words, html, cx);
                    cx.stop_propagation();
                } else if html.is_some() {
                    rich::keep(words, html, cx);
                    this.editor
                        .update(cx, |editor, cx| editor.replace("", window, cx));
                    cx.stop_propagation();
                }
            }))
            // The editor state, out of sight. It has the keyboard, so its keys, its
            // clipboard and its undo are the ones in force. It is laid out, at a size of
            // its own, because it does nothing when it is not; nothing of it is seen.
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w(px(320.))
                    .h(px(120.))
                    .opacity(0.)
                    .child(
                        Editor::new(&self.editor)
                            .aria_label(lang::common::note_label())
                            .on_paste(move |item, window, cx| {
                                workspace
                                    .update(cx, |this, cx| this.pasted(item, window, cx))
                                    .unwrap_or(false)
                            })
                            .appearance(false)
                            .bordered(false),
                    ),
            )
            .child(
                div()
                    .id("inline-scroll")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .cursor_text()
                    .occlude()
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
                    .on_mouse_down(MouseButton::Right, cx.listener(Self::secondary_down))
                    .on_mouse_move(cx.listener(Self::mouse_move))
                    // Before a link has it, which lets no one else see it: a selection can end
                    // on one.
                    .capture_any_mouse_up(cx.listener(|this, event: &MouseUpEvent, window, cx| {
                        if event.button == MouseButton::Left {
                            this.mouse_up(event, window, cx);
                        }
                    }))
                    .on_mouse_up_out(MouseButton::Left, cx.listener(Self::mouse_up))
                    .on_hover(cx.listener(|this, over: &bool, _, cx| {
                        if !*over {
                            this.point_at(None, cx);
                        }
                    }))
                    .child(
                        div()
                            .flex()
                            .justify_center()
                            // The note ends with the read view's space below it, or enough
                            // for its last line to be at the middle.
                            .pb(end_space)
                            .px(px(reader::PAGE_SIDE))
                            .child(
                                reader::body(note_type.column(), &note_type)
                                    .text_color(palette.fg)
                                    .child(Host {
                                        #[cfg(feature = "driver")]
                                        timings: (started, parsed_at, started.elapsed(), changed),
                                        blocks,
                                        behind,
                                        parts: frame_parts,
                                        length: text.len(),
                                        frame: self.frame.clone(),
                                        view: weak,
                                        focus,
                                        // The caret is drawn while the note has the
                                        // keyboard and nothing is selected; the head of
                                        // the selection is brought into view whenever it
                                        // moves, as Find moves it from its own field.
                                        caret: caret.filter(|_| focused && selection.is_empty()),
                                        head: caret,
                                        caret_hidden: self.caret_hidden,
                                        tick: self.tick.map(|(at, animation)| {
                                            (at, animation.drawn, palette.bg)
                                        }),
                                        caret_colour: palette.accent,
                                        type_size: px(note_type.size),
                                        wavy,
                                        reveal,
                                        held: known.held,
                                        scroll: self.scroll.clone(),
                                        floats,
                                        corners,
                                        folding: known.folding.clone(),
                                        anchor: self.anchor.clone(),
                                        head_picture,
                                        rings,
                                        // With a part of a diagram selected, the ring
                                        // that counts is the part's.
                                        ring_colour: if self.on_piece() {
                                            palette.hairline
                                        } else {
                                            palette.secondary
                                        },
                                        overlay,
                                        tints: Vec::new(),
                                        washed,
                                        wash: palette.text_selection,
                                        places,
                                    }),
                            ),
                    ),
            )
            // The viewport spans the page, independently of the writing width.
            .child(
                div()
                    .absolute()
                    .top(px(reader::PAGE_TOP))
                    .bottom_0()
                    .left_0()
                    .right_0()
                    .child(
                        Scrollbar::vertical(&self.scroll)
                            .id("inline-scrollbar")
                            .viewport_from_layout(),
                    ),
            )
            .into_any_element()
    }
}

/// What stands where an editor's own element would: it lays the blocks out inside the
/// host module's scope, keeps the geometry that comes back, gives macOS the view to send
/// text to, and paints the caret and the wavy lines.
struct Host {
    #[cfg(feature = "driver")]
    timings: (std::time::Instant, Duration, Duration, bool),
    blocks: Vec<(Range<usize>, AnyElement)>,
    behind: HashMap<u64, Tints>,
    parts: Vec<Shown>,
    length: usize,
    frame: Rc<RefCell<Frame>>,
    view: WeakEntity<InlineEditor>,
    focus: FocusHandle,
    /// The caret as it is drawn.
    caret: Option<(u64, Caret)>,
    /// Where the head of the selection is, drawn or not: what `reveal` brings into view.
    head: Option<(u64, Caret)>,
    caret_hidden: bool,
    tick: Option<(usize, f32, Hsla)>,
    caret_colour: Hsla,
    type_size: Pixels,
    /// The words with a wavy line under them, and its colour.
    wavy: Vec<(u64, Range<usize>, Hsla)>,
    /// The caret has moved since the last frame: bring it into view.
    reveal: bool,
    /// Bring it to the middle of the page, wherever it is.
    held: bool,
    scroll: ScrollHandle,
    /// What floats over the note, and what each is put under.
    floats: Vec<(Pin, AnyElement)>,
    /// What goes in the corner of a code block: the block's part, its leaf, and the thing.
    corners: Vec<(usize, u64, AnyElement)>,
    /// The headings that have an arrow before them, and which are folded.
    folding: Folding,
    /// A place to scroll to, as the view is laid out next.
    anchor: Rc<Cell<Option<Anchor>>>,
    /// The part the head of the selection is in, when it is a picture, which has no
    /// caret to bring into view.
    head_picture: Option<usize>,
    /// The pictures that are selected: each one's part, and its place in `places`.
    rings: Vec<(usize, usize)>,
    ring_colour: Hsla,
    /// What is painted over the diagram that is selected.
    overlay: Option<diagrams::Overlay>,
    /// Those of `behind` that are painted here.
    tints: Vec<(u64, Tints)>,
    /// The parts that are selected and have no text to show it, and the colour it is
    /// shown in behind them.
    washed: Vec<usize>,
    wash: Hsla,
    /// Where the reader has put each picture.
    places: reader::NoteFolder,
}

/// What the host keeps between laying out and painting.
struct Laid {
    blocks: Vec<(Range<usize>, AnyElement, LayoutId)>,
    /// Which blocks are near enough the visible part of the note to be drawn.
    near: Vec<bool>,
    floats: Vec<AnyElement>,
    corners: Vec<AnyElement>,
    arrows: Vec<AnyElement>,
}

impl Element for Host {
    type RequestLayoutState = Laid;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let blocks: Vec<(Range<usize>, AnyElement, LayoutId)> = std::mem::take(&mut self.blocks)
            .into_iter()
            .map(|(range, mut block)| {
                let layout = block.request_layout(window, cx);
                (range, block, layout)
            })
            .collect();
        let mut style = Style {
            display: gpui_kit::Display::Flex,
            flex_direction: gpui_kit::FlexDirection::Column,
            ..Style::default()
        };
        style.size.width = relative(1.).into();
        let layout = window.request_layout(style, blocks.iter().map(|(_, _, layout)| *layout), cx);
        (
            layout,
            Laid {
                blocks,
                near: Vec::new(),
                floats: Vec::new(),
                corners: Vec::new(),
                arrows: Vec::new(),
            },
        )
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        laid: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        // A block a screen or more away is laid out, so the note keeps its height, and
        // is not drawn.
        #[cfg(feature = "driver")]
        if std::env::var_os("RUSSMD_DRIVER_PROFILE").is_some() && self.length > 10000 {
            let (start, parsed, built, changed) = self.timings;
            eprintln!(
                "inline bytes={} blocks={} changed={changed} parse={:?} build={:?} layout={:?}",
                self.length,
                self.parts.len(),
                parsed,
                built - parsed,
                start.elapsed() - built
            );
        }
        let viewport = self.scroll.bounds();
        let reach = viewport.size.height.max(px(400.));
        let mut bounds = Vec::with_capacity(self.parts.len());
        for (range, _, layout) in &laid.blocks {
            let mut area = window.layout_bounds(*layout);
            if range.len() == 1 {
                bounds.push(area);
                continue;
            }
            for part in &self.parts[range.clone()] {
                area.size.height = part.bounds.size.height;
                bounds.push(area);
                area.origin.y += area.size.height;
            }
        }
        laid.near = bounds
            .iter()
            .map(|bounds| {
                bounds.bottom() >= viewport.top() - reach
                    && bounds.top() <= viewport.bottom() + reach
            })
            .collect();
        // The block the caret has gone to is drawn wherever it is, so that it can be
        // scrolled to: a jump to the end of a long note, or a match Find has gone to.
        if self.reveal
            && let Some((key, _)) = self.head
            && let Some(ix) = self
                .parts
                .iter()
                .position(|part| part.leaves.iter().any(|leaf| leaf.key == key))
            && let Some(near) = laid.near.get_mut(ix)
        {
            *near = true;
        }
        let behind = std::mem::take(&mut self.behind);
        // A second-level heading is drawn by the reader, which says where its words are and
        // is not told what goes behind them.
        self.tints = behind
            .iter()
            .filter(|(key, _)| **key & reader::HEADING_KEY != 0)
            .map(|(key, tints)| (*key, tints.clone()))
            .collect();
        let near = laid.near.clone();
        let blocks = &mut laid.blocks;
        let ((), leaves) = collect_leaf_geometry(behind, || {
            for (range, block, _) in blocks.iter_mut() {
                if near[range.start] {
                    block.prepaint(window, cx);
                }
            }
        });
        let mut parts = std::mem::take(&mut self.parts);
        for (part, bounds) in parts.iter_mut().zip(&bounds) {
            part.bounds = *bounds;
        }
        // A place given by the read view as `⌘E` came here is put at the top, where the
        // read view had it. The caret is left where it is, and is not scrolled to.
        let jumped = if let Some(anchor) = self.anchor.take()
            && let Some(ix) = parts
                .iter()
                .rposition(|part| part.content.start <= anchor.at)
            && let Some(block) = bounds.get(ix)
        {
            let mut offset = self.scroll.offset();
            offset.y += viewport.top() - (block.top() + anchor.within);
            let lowest = -self.scroll.max_offset().y;
            offset.y = offset.y.clamp(lowest.min(px(0.)), px(0.));
            if offset != self.scroll.offset() {
                self.scroll.set_offset(offset);
                window.refresh();
            }
            true
        } else {
            false
        };
        // The caret has moved: if it is not in view, the note scrolls until it is. The
        // scroll is seen in the next frame, which is asked for.
        if self.reveal
            && !jumped
            && let Some((key, caret)) = self.head
            && let Some(geometry) = leaves.get(&key)
        {
            let at = geometry.position_for_caret(caret);
            let row = geometry.line_height();
            let margin = px(REVEAL_MARGIN).min(viewport.size.height / 4.);
            // No caret is drawn where there is a selection, or where Find has the keyboard
            // and will leave what it found selected.
            let above = if self.caret.is_some() {
                margin
            } else {
                px(BAR_ROOM).min(viewport.size.height / 4.)
            };
            let mut offset = self.scroll.offset();
            if self.held {
                offset.y += viewport.center().y - (at.y + row / 2.);
            } else if at.y < viewport.top() + above {
                offset.y += viewport.top() + above - at.y;
            } else if at.y + row > viewport.bottom() - margin {
                offset.y -= at.y + row - (viewport.bottom() - margin);
            }
            let lowest = -self.scroll.max_offset().y;
            offset.y = offset.y.clamp(lowest.min(px(0.)), px(0.));
            if offset != self.scroll.offset() {
                self.scroll.set_offset(offset);
                window.refresh();
            }
        }
        if self.reveal
            && !jumped
            && let Some(picture) = self.head_picture.and_then(|ix| parts.get(ix))
        {
            let area = picture.bounds;
            let top = viewport.top() + px(BAR_ROOM).min(viewport.size.height / 4.);
            let foot = viewport.bottom() - px(REVEAL_MARGIN).min(viewport.size.height / 4.);
            let mut offset = self.scroll.offset();
            // One that is taller than the view and fills most of it already is not
            // moved: its top may be a long way up.
            let seen = area.bottom().min(foot) - area.top().max(top);
            if area.size.height > foot - top && seen > (foot - top) / 2. {
            } else if area.top() < top {
                offset.y += top - area.top();
            } else if area.bottom() > foot {
                // One taller than the view is shown from its top.
                offset.y -= (area.bottom() - foot).min(area.top() - top);
            }
            let lowest = -self.scroll.max_offset().y;
            offset.y = offset.y.clamp(lowest.min(px(0.)), px(0.));
            if offset != self.scroll.offset() {
                self.scroll.set_offset(offset);
                window.refresh();
            }
        }
        *self.frame.borrow_mut() = Frame {
            rem: window.rem_size(),
            length: self.length,
            parts,
            leaves,
            viewport,
        };
        let frame = self.frame.borrow();
        for (ix, key, mut corner) in std::mem::take(&mut self.corners) {
            if !laid.near.get(ix).copied().unwrap_or(false) {
                continue;
            }
            let (Some(geometry), Some(part)) = (frame.leaves.get(&key), frame.parts.get(ix)) else {
                continue;
            };
            // The code is set in from the block's edges by its padding, and begins
            // below the bar.
            let code = geometry.bounds();
            let side = px(reader::CODE_SIDE);
            let left = (code.left() - side).max(part.bounds.left());
            let width = (code.right() + side).min(part.bounds.right()) - left;
            corner.layout_as_root(
                size(AvailableSpace::Definite(width), AvailableSpace::MinContent),
                window,
                cx,
            );
            corner.prepaint_at(point(left, code.top() - px(reader::CODE_TOP)), window, cx);
            laid.corners.push(corner);
        }
        let headings: Vec<_> = frame
            .parts
            .iter()
            .filter(|part| {
                part.bounds.bottom() >= viewport.top() && part.bounds.top() <= viewport.bottom()
            })
            .filter_map(|part| {
                let (_, folded) = self.folding.heading_at(part.content.start)?;
                let geometry = frame.leaves.get(&part.leaves.first()?.key)?;
                let bounds = geometry.bounds();
                let line = Bounds::new(
                    point(part.bounds.left(), bounds.top()),
                    size(part.bounds.size.width, geometry.line_height()),
                );
                Some((part.content.start, folded, line))
            })
            .collect();
        laid.arrows = folding::arrows(headings, viewport, window, cx);
        for (anchor, float) in std::mem::take(&mut self.floats) {
            // Where it goes, and which of its corners goes there.
            let (at, corner) = match anchor {
                Pin::Caret { height } => {
                    let placed = self.caret.and_then(|(key, caret)| {
                        let geometry = frame.leaves.get(&key)?;
                        let at = geometry.position_for_caret(caret);
                        let row = Bounds::new(at, size(px(0.), geometry.line_height()));
                        let foot = window.viewport_size().height;
                        Some(format_bar::under(row, height, foot))
                    });
                    match placed {
                        Some((at, corner)) => (Some(at), corner),
                        None => (None, Corner::TopLeft),
                    }
                }
                Pin::Leaf { key, index } => (
                    frame.leaves.get(&key).map(|geometry| {
                        let at = geometry.position_for_index(index.min(geometry.len()));
                        point(at.x, at.y + geometry.line_height() + px(3.))
                    }),
                    Corner::TopLeft,
                ),
                Pin::Above(selection) => {
                    let row = |offset: usize, caret: fn(usize) -> Caret| {
                        let place = frame.place_at(offset)?;
                        let at = place.geometry.position_for_caret(caret(place.index));
                        Some(Bounds::new(at, size(px(0.), place.geometry.line_height())))
                    };
                    let last = row(selection.end, Caret::upstream);
                    let placed = row(selection.start, Caret::new)
                        .map(|row| format_bar::over(row, last, frame.viewport));
                    match placed {
                        Some((at, corner)) => (Some(at), corner),
                        None => (None, Corner::BottomLeft),
                    }
                }
                Pin::Picture(ix) => (
                    frame.parts.get(ix).map(|part| {
                        let highest = frame.viewport.top() + px(BAR_ROOM - 4.);
                        let lowest = frame.viewport.bottom() - px(8.);
                        let top = part.bounds.top() - px(8.);
                        point(part.bounds.left(), top.clamp(highest, lowest.max(highest)))
                    }),
                    Corner::BottomLeft,
                ),
                Pin::Piece {
                    place,
                    spot,
                    size,
                    width,
                } => (
                    diagrams::field_place(&self.places, place, &spot, size, width),
                    Corner::TopLeft,
                ),
            };
            let Some(at) = at else {
                continue;
            };
            // Drawn after everything else in the window, and kept inside it.
            let mut float = deferred(
                anchored()
                    .position(at)
                    .anchor(corner)
                    .snap_to_window_with_margin(px(8.))
                    .child(float),
            )
            .with_priority(1)
            .into_any_element();
            float.prepaint_as_root(at, AvailableSpace::min_size(), window, cx);
            laid.floats.push(float);
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        laid: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        // After the editor state's own element, which is earlier in the tree: the last
        // to offer itself is the one macOS talks to.
        if let Some(view) = self.view.upgrade() {
            window.handle_input(&self.focus, ElementInputHandler::new(bounds, view), cx);
        }
        for ix in &self.washed {
            if laid.near.get(*ix).copied().unwrap_or(false)
                && let Some(part) = self.frame.borrow().parts.get(*ix)
            {
                window.paint_quad(fill(part.bounds, self.wash).corner_radii(px(4.)));
            }
        }
        for (key, tints) in &self.tints {
            if let Some(geometry) = self.frame.borrow().leaves.get(key) {
                for (range, colour) in tints {
                    for row in rows(geometry, range) {
                        window.paint_quad(fill(row, *colour));
                    }
                }
            }
        }
        for (range, block, _) in &mut laid.blocks {
            if laid.near[range.start] {
                block.paint(window, cx);
            }
        }
        if let Some((marker, drawn, stroke)) = self.tick
            && let Some(rect) = self.frame.borrow().tick_box(marker)
        {
            super::reading::paint_tick(
                rect,
                drawn,
                crate::motion::still(),
                self.caret_colour,
                stroke,
                window,
            );
        }
        for corner in &mut laid.corners {
            corner.paint(window, cx);
        }
        for arrow in &mut laid.arrows {
            arrow.paint(window, cx);
        }
        for (ix, at) in &self.rings {
            if laid.near.get(*ix).copied().unwrap_or(false)
                && let Some(picture) = self.places.place_of(*at)
            {
                pictures::paint_ring(picture, self.ring_colour, window);
            }
        }
        if let Some(overlay) = &self.overlay {
            overlay.paint(&self.places, window);
        }
        for float in &mut laid.floats {
            float.paint(window, cx);
        }
        let frame = self.frame.borrow();
        for (key, range, colour) in &self.wavy {
            let Some(geometry) = frame.leaves.get(key) else {
                continue;
            };
            let from = geometry.position_for_index(range.start.min(geometry.len()));
            let to = geometry.position_for_caret(Caret::upstream(range.end.min(geometry.len())));
            if to.y != from.y || to.x <= from.x {
                continue;
            }
            let row = geometry.line_height();
            let under = from.y + row / 2. + geometry.caret_height() / 2. - px(1.);
            window.paint_underline(
                point(from.x, under),
                to.x - from.x,
                &UnderlineStyle {
                    thickness: px(1.),
                    color: Some(*colour),
                    wavy: true,
                },
            );
        }
        let Some((key, caret)) = self.caret.filter(|_| !self.caret_hidden) else {
            return;
        };
        let Some(geometry) = frame.leaves.get(&key) else {
            return;
        };
        // The caret is as tall as the type and sits in the middle of its row.
        let at = geometry.position_for_caret(caret);
        // In the gap between two blocks, which is shorter than a line, it would be a dot.
        let height = if geometry.caret_height() < self.type_size * 0.6 {
            self.type_size * 1.2
        } else {
            geometry.caret_height()
        };
        let top = at.y + (geometry.line_height() - height) / 2.;
        window.paint_quad(fill(
            Bounds::new(
                point(at.x - px(CARET_WIDTH / 2.), top),
                size(px(CARET_WIDTH), height),
            ),
            self.caret_colour,
        ));
    }
}

/// macOS asks the view with the keyboard about its text, most of all while an input
/// method composes. The text is the editor state's, which answers; where the text is on
/// the screen is this view's to say.
impl EntityInputHandler for InlineEditor {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<String> {
        self.editor.update(cx, |editor, cx| {
            editor.text_for_range(range_utf16, adjusted, window, cx)
        })
    }

    fn selected_text_range(
        &mut self,
        ignore_disabled_input: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        self.editor.update(cx, |editor, cx| {
            editor.selected_text_range(ignore_disabled_input, window, cx)
        })
    }

    fn marked_text_range(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.editor
            .update(cx, |editor, cx| editor.marked_text_range(window, cx))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.editor
            .update(cx, |editor, cx| editor.unmark_text(window, cx));
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A `|` typed in a cell of a table drawn as a grid is written `\|`, so that it
        // stays in its cell and does not make a new one.
        let text = if text == "|" && self.cell_at_caret(cx).is_some() {
            "\\|"
        } else {
            text
        };
        if range_utf16.is_none() && !text.is_empty() {
            // With a part of a diagram selected, what is typed goes on it.
            if self.piece_with_keys(window, cx).is_some()
                && self.open_field(false, Some(text), window, cx)
            {
                return;
            }
            if !self.line_beside(true, window, cx) && self.replace_drawn(text, window, cx) {
                return;
            }
        }
        self.editor.update(cx, |editor, cx| {
            editor.replace_text_in_range(range_utf16, text, window, cx);
        });
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if range_utf16.is_none() && !new_text.is_empty() && !self.line_beside(true, window, cx) {
            self.replace_drawn("", window, cx);
        }
        self.editor.update(cx, |editor, cx| {
            editor.replace_and_mark_text_in_range(
                range_utf16,
                new_text,
                new_selected_range_utf16,
                window,
                cx,
            );
        });
    }

    /// Where a stretch of the text is on screen: an input method puts its list of
    /// candidates under it. The places are the last frame's, which is the frame the
    /// stretch was drawn in unless the text has changed since; then its start, which
    /// composing does not move, is still right.
    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let text = self.editor.read(cx).value();
        let start = inline::from_utf16(&text, range_utf16.start);
        let end = inline::from_utf16(&text, range_utf16.end);
        let frame = self.frame.borrow();
        let Spotted {
            leaf,
            index,
            geometry,
            ..
        } = frame.place_at(start)?;
        let from = geometry.position_for_index(index);
        let last = leaf.align.to_drawn(end.saturating_sub(leaf.base));
        let to = geometry.position_for_caret(Caret::upstream(last.min(geometry.len())));
        // A stretch that runs over a row's end is answered with its first row.
        let right = if to.y == from.y {
            to.x
        } else {
            geometry.bounds().right()
        };
        Some(Bounds::from_corners(
            from,
            point(right.max(from.x), from.y + geometry.line_height()),
        ))
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<usize> {
        let offset = self.frame.borrow().hit(point)?.offset;
        Some(inline::to_utf16(&self.editor.read(cx).value(), offset))
    }

    fn accepts_text_input(&self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.editor.read(cx).focus_handle(cx).is_focused(window)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wrapper_tag_takes_no_room_and_a_comment_is_shown() {
        let ext = Arc::new(MarkdownExtensions::default().preserve_line_breaks());
        let text = "<div align=\"center\">\n\n### Title\n\n</div>\n\n<!-- kept -->\n\n[a]: b.md\n";
        let parsed = Parsed::new(text.into(), &ext);
        let kinds: Vec<_> = parsed
            .parts
            .iter()
            .filter(|part| !part.content.is_empty())
            .map(|part| (&text[part.content.clone()], part.kind))
            .collect();
        assert_eq!(
            kinds,
            [
                ("<div align=\"center\">", Kind::Wrapper),
                ("### Title", Kind::Text),
                ("</div>", Kind::Wrapper),
                ("<!-- kept -->", Kind::Loose),
                ("[a]: b.md", Kind::Loose),
            ]
        );
    }

    #[test]
    fn reader_and_editor_keep_source_rows_and_caret_stops() -> Result<(), SharedString> {
        let ext = Arc::new(
            MarkdownExtensions::default()
                .frontmatter()
                .preserve_line_breaks(),
        );
        for text in [
            "\nOne\nTwo\n\n\nThree\n\n",
            "One\r\nTwo\r\n\r\n\r\nThree\r\n\r\n",
            "一\n二\n\n\nThree\n\n",
        ] {
            let parsed = Parsed::new(text.into(), &ext);
            let read = reading::prepare(text);
            let blocks = parse_markdown(read.text(), ext.clone())?;
            let BlockNode::Paragraph(body) = &blocks[usize::from(text.starts_with('\n'))] else {
                panic!()
            };
            let drawn = drawn_of(body).0;
            assert!(drawn == "One\nTwo" || drawn == "一\n二", "{drawn:?}");
            let blanks: Vec<_> = parsed
                .parts
                .iter()
                .filter(|p| p.content.is_empty())
                .map(|p| {
                    let leaf = &p.leaves[0];
                    assert_eq!(leaf.align.to_source(1), 0);
                    p.content.start
                })
                .collect();
            let wanted: Vec<_> = std::iter::once(0)
                .chain(text.match_indices('\n').map(|(at, _)| at + 1))
                .filter(|at| text[*at..].lines().next().unwrap_or_default().is_empty())
                .collect();
            assert_eq!(blanks, wanted, "{text:?}");
            // The row that shows its markdown is as tall as the one the parser drew.
            for part in parsed.parts.iter().filter(|p| p.content.is_empty()) {
                let BlockNode::Paragraph(drawn) = &part.node else {
                    panic!()
                };
                let short = separates(text, &part.content);
                assert_eq!(*drawn, drawn.clone().with_separator(short), "{text:?}");
                let before = &text[..part.content.start];
                assert_eq!(
                    short,
                    !(before.ends_with("\n\n") || before.ends_with("\n\r\n"))
                );
            }
            assert_eq!(blocks.len(), parsed.parts.len() + 1);
        }
        Ok(())
    }

    #[test]
    fn blank_lines_do_not_split_code_or_create_front_matter_rows() -> Result<(), SharedString> {
        let ext = Arc::new(
            MarkdownExtensions::default()
                .frontmatter()
                .preserve_line_breaks(),
        );
        for prefix in ["---\ntags: [one]\n---\n", "---\ntitle: title\n---\n", ""] {
            let text = format!("{prefix}Before\n\n```\nfirst\n\nlast\n```\n\nAfter");
            let parsed = Parsed::new(text.clone().into(), &ext);
            assert_eq!(
                parsed.parts.iter().filter(|p| p.kind == Kind::Code).count(),
                1
            );
            assert_eq!(
                parsed.parts.iter().filter(|p| p.content.is_empty()).count(),
                2
            );
            let read = reading::prepare(&text);
            let blocks = parse_markdown(read.text(), ext.clone())?;
            assert_eq!(
                blocks
                    .iter()
                    .filter(|b| matches!(b,BlockNode::Paragraph(p) if drawn_of(p).0==" "))
                    .count(),
                2
            );
        }
        Ok(())
    }

    #[test]
    fn front_matter_is_one_block_of_its_tags_and_its_other_fields() {
        let ext = Arc::new(reader::field_extensions());
        let body = "# Title\n\nText\n";
        for (front, tags, fields) in [
            ("tags: [a]\nby: Sam\n", true, true),
            ("tags: [a]\n", true, false),
            ("by: Sam\ncode: \"```\"\n", false, true),
            ("tags: []\n", false, false),
        ] {
            let text = format!("---\n{front}---\n{body}");
            let parsed = Parsed::new(text.clone().into(), &ext);
            let part = &parsed.parts[0];
            assert_eq!(part.kind, Kind::FrontMatter);
            assert_eq!(&text[part.content.clone()], format!("---\n{front}---"));
            let is_tags = |node: &BlockNode| matches!(node, BlockNode::Paragraph(_));
            let is_fields = |node: &BlockNode| matches!(node, BlockNode::Custom { node, .. } if node.name() == "russmd-fields");
            let drawn = match &part.node {
                BlockNode::Root { children, .. } => &children[..],
                BlockNode::Unknown => &[],
                only => std::slice::from_ref(only),
            };
            assert_eq!(drawn.iter().any(is_tags), tags, "{front}");
            assert_eq!(drawn.iter().any(is_fields), fields, "{front}");
            assert_eq!(drawn.len(), usize::from(tags) + usize::from(fields));
            // The title is the next block, where it is in the note.
            let title = &parsed.parts[1];
            assert_eq!(title.kind, Kind::Heading(1));
            assert_eq!(&text[title.content.clone()], "# Title");
        }
    }

    #[test]
    fn tables_and_lists_leave_the_blank_row_after_them() {
        let ext = Arc::new(MarkdownExtensions::default().preserve_line_breaks());
        for body in [
            "- [ ] one\n- [x] two",
            "| a | b |\n| --- | --- |\n| 1 | 2 |",
            "> a",
            "## Section",
        ] {
            let text = format!("{body}\n\nAfter");
            let parsed = Parsed::new(text.into(), &ext);
            assert!(
                parsed
                    .parts
                    .iter()
                    .any(|p| p.content.is_empty() && p.content.start == body.len() + 1),
                "{body:?} {:?}",
                parsed.parts.iter().map(|p| &p.content).collect::<Vec<_>>()
            );
        }
    }

    fn parse_sample(text: &str) -> Parsed {
        Parsed::new(
            text.to_owned().into(),
            &Arc::new(MarkdownExtensions::default()),
        )
    }

    #[test]
    fn checking_a_distant_list_keeps_both_tasks_and_their_offsets() {
        let before = "# First\n\nA paragraph.\n\n- [ ] Task one\n- [x] Done\n\n## Next\n";
        let mut parsed = parse_sample(before);
        let ext = Arc::new(MarkdownExtensions::default());
        let marker = "# First\n\nA paragraph.\n\n- ".len();
        assert_eq!(parsed.flipped(&before.replace("Task", "Talk")), None);
        for text in [before.replace("[ ]", "[x]"), before.to_owned()] {
            assert_eq!(parsed.flipped(&text), Some(marker));
            let exact = parse_sample(&text);
            assert!(parsed.refresh_list(&text.into(), marker, &ext));
            assert_eq!(parsed.parts.len(), exact.parts.len());
            for (a, b) in parsed.parts.iter().zip(exact.parts) {
                assert_eq!(a.source, b.source);
                assert_eq!(a.leaves.len(), b.leaves.len());
                for (leaf, expected) in a.leaves.iter().zip(b.leaves) {
                    assert_eq!(
                        (leaf.key, leaf.base, &leaf.task),
                        (expected.key, expected.base, &expected.task)
                    );
                }
            }
        }
    }

    #[test]
    fn deleting_a_blank_line_can_join_blocks_without_a_full_parse() {
        let ext = Arc::new(MarkdownExtensions::default().preserve_line_breaks());
        let mut parsed = Parsed::new("First\n\nLast\n\nEnd".into(), &ext);
        assert!(parsed.stage(&"First\nLast\n\nEnd".into(), 7));
        assert_eq!(parsed.parts[1].content, 6..10);
        assert!(parsed.stage(&"FirstLast\n\nEnd".into(), 6));
        assert_eq!(parsed.parts[0].content, 0..9);
        assert_eq!(parsed.parts.last().map(|p| p.content.clone()), Some(11..14));
    }

    #[test]
    fn staged_typing_shifts_following_blocks_cells_tasks_and_footnotes() {
        let original = "First\n\n- [ ] task\n\n| a | b |\n| --- | --- |\n| c | d |\n\nSee[^x] again[^x]\n\n[^x]: end";
        let mut parsed = parse_sample(original);
        for first in ["First café", "F", "First\n\nMore"] {
            let text: SharedString = original.replacen("First", first, 1).into();
            assert!(parsed.stage(&text, 1));
            let exact = parse_sample(&text);
            assert_eq!(parsed.targets, exact.targets);
            assert_eq!(parsed.targets.len(), 3);
            assert_eq!(Some(parsed.targets["fnref-1-2"]), text.rfind("[^x]\n"));
            for (part, fresh) in parsed
                .parts
                .iter()
                .rev()
                .zip(exact.parts.iter().rev())
                .take(parsed.parts.len() - 1)
            {
                assert_eq!(part.source, fresh.source);
                assert_eq!(part.content, fresh.content);
                assert_eq!(
                    parsed.tables.at(part.content.start),
                    exact.tables.at(part.content.start)
                );
                for (leaf, new) in part.leaves.iter().zip(&fresh.leaves) {
                    assert_eq!((leaf.base, &leaf.task), (new.base, &new.task));
                }
            }
        }
        let unchanged = parsed.text.clone();
        assert!(!parsed.stage(&"some other document".into(), 1));
        assert_eq!(unchanged, parsed.text);
    }

    #[test]
    fn clicks_after_nested_marks_images_and_escaped_pipes_land_on_the_visible_word() {
        let text = "**bold _inner_**word\n\nbefore ![alt](word.png)word\n\n| a | b |\n| --- | --- |\n| x\\|word | d |\n\ncafe\u{301}word";
        let parsed = parse_sample(text);
        assert_eq!(parsed.parts.len(), 4);
        for (part, prefix) in
            parsed
                .parts
                .iter()
                .zip(["bold inner", "before \u{fffc}", "x|", "cafe\u{301}"])
        {
            let leaf = &part.leaves[if part.kind == Kind::Table { 2 } else { 0 }];
            let at = leaf.base + leaf.align.to_source(prefix.len());
            assert!(
                text[at..].starts_with("word"),
                "{prefix} mapped to {:?}",
                &text[at..]
            );
        }
    }

    #[test]
    fn rendered_clicks_skip_hidden_link_destinations_in_paragraphs_and_cells() {
        let text = SharedString::from(
            "---\ntags: [test]\n---\n\n[A](same)same **bold** &amp; café\n\n| Name | City |\n| --- | --- |\n| [A](same)same | Rome |",
        );
        let tables = table::TableIndex::new(&text);
        let blocks = parts(
            &text,
            &Arc::new(MarkdownExtensions::default()),
            &Embeds::default(),
            &mut HashMap::new(),
            &tables,
            1,
        );
        let mut checked = 0;
        for part in &blocks {
            if !matches!(part.kind, Kind::Text | Kind::Table) {
                continue;
            }
            let leaf = &part.leaves[if part.kind == Kind::Table { 2 } else { 0 }];
            let start = leaf.base + leaf.align.to_source(1);
            assert_eq!(text.get(start.saturating_sub(1)..start + 4), Some(")same"));
            if part.kind == Kind::Text {
                let at = leaf.base + leaf.align.to_source("Asame bold & ".len());
                assert!(text[at..].starts_with("café"));
            }
            checked += 1;
        }
        assert_eq!(checked, 2);
    }

    fn paragraph_of(node: &BlockNode) -> Option<&Paragraph> {
        match node {
            BlockNode::Paragraph(paragraph) => Some(paragraph),
            BlockNode::Root { children, .. }
            | BlockNode::Blockquote { children, .. }
            | BlockNode::List { children, .. }
            | BlockNode::ListItem { children, .. } => children.iter().find_map(paragraph_of),
            _ => None,
        }
    }

    #[test]
    fn the_views_pair_the_marks_of_a_highlight_as_the_rest_of_the_app_does() {
        let ext = Arc::new(
            gpui_kit::base::text::MarkdownExtensions::default()
                .preserve_line_breaks()
                .highlight_marks(gpui_kit::black().opacity(0.3)),
        );
        for (text, wanted) in russmd_core::marker::CASES {
            // In a list and a quotation the text is somewhere else in the note.
            for before in ["", "> ", "Above\n\n- "] {
                let note = format!("{before}{text}");
                let parsed = Parsed::new(note.clone().into(), &ext);
                let part = parsed.parts.last();
                let Some(paragraph) = part.and_then(|part| paragraph_of(&part.node)) else {
                    panic!("no text in {note}");
                };
                let mut shown = String::new();
                let mut inside = false;
                let mut from = 0;
                for node in paragraph.children() {
                    for (at, character) in node.text().char_indices() {
                        let here = node
                            .mark_runs()
                            .iter()
                            .any(|(range, mark)| range.contains(&at) && mark.highlight.is_some());
                        if here != inside {
                            shown.push(if here { '[' } else { ']' });
                            inside = here;
                        }
                        shown.push(character);
                    }
                    for (visible, source, linear) in node.markdown_segments() {
                        assert!(source.start >= from, "{note}");
                        from = source.start;
                        if linear {
                            assert_eq!(&node.text()[visible], &note[source], "{note}");
                        }
                    }
                }
                if inside {
                    shown.push(']');
                }
                // One highlight in another is drawn as one.
                let mut depth = 0;
                let wanted: String = wanted
                    .chars()
                    .filter(|c| match c {
                        '[' => {
                            depth += 1;
                            depth == 1
                        }
                        ']' => {
                            depth -= 1;
                            depth == 0
                        }
                        _ => true,
                    })
                    .collect();
                assert_eq!(shown, wanted, "{note}");
            }
        }
    }

    #[test]
    fn a_card_for_the_web_is_a_picture_and_any_other_link_is_not() {
        let ext = Arc::new(reader::image_extensions());
        let video = "[![a](a.jpg)](https://youtu.be/jNQXAC9IVRw \"b\")";
        let badge = "[![a](a.jpg)](https://example.com)";
        let page = "[![a](a.jpg)](https://example.com \"example.com\")";
        let words = "[Just *words*](https://example.com \"example.com \u{b7} About\")";
        let link = "[Just words](https://example.com)";
        // Text typed on the next line leaves the card as it is.
        let text = format!(
            "{video}\nafter\n\n{badge}\n\nIn {video} a line\n\n{page}\n\n{words}\n\n{link}\n\nIn {words} a line"
        );
        let parsed = Parsed::new(text.clone().into(), &ext);
        let pictures: Vec<&str> = parsed
            .parts
            .iter()
            .filter(|part| part.kind == Kind::Picture)
            .map(|part| &text[part.content.clone()])
            .collect();
        assert_eq!(pictures, [video, page, words]);
    }

    #[test]
    fn an_image_with_a_line_to_itself_is_a_picture_and_the_text_round_it_is_not() {
        let ext = Arc::new(reader::image_extensions());
        for ending in ["\n", "\r\n"] {
            let text = [
                "![a](a.png)",
                "caf\u{e9}",
                "![b](b.pdf)",
                "![c](c.zip)",
                "two **words**",
                "",
                "In ![d](d.png) a line",
                "",
                "- ![e](e.png)",
            ]
            .join(ending);
            let parsed = Parsed::new(text.clone().into(), &ext);
            let at = |kind: Kind| -> Vec<&str> {
                parsed
                    .parts
                    .iter()
                    .filter(|part| part.kind == kind && !part.content.is_empty())
                    .map(|part| &text[part.content.clone()])
                    .collect()
            };
            assert_eq!(
                at(Kind::Picture),
                ["![a](a.png)", "![b](b.pdf)", "![c](c.zip)"]
            );
            assert_eq!(
                at(Kind::Text),
                [
                    "caf\u{e9}",
                    "two **words**",
                    "In ![d](d.png) a line",
                    "- ![e](e.png)"
                ]
            );
            // The parts still cover the note, each place in one of them.
            let mut from = 0;
            for part in &parsed.parts {
                assert_eq!(part.source.start, from);
                from = part.source.end;
            }
            assert_eq!(from, text.len());
        }
    }

    #[test]
    fn a_formula_by_itself_is_a_part_and_one_in_a_line_is_a_mark_in_it() -> Result<(), String> {
        let ext = Arc::new(reader::diagram_extensions()?);
        let text = "Area $x^2$ for $5 and $10\n\n$$\nx^2\n$$\n\n$$y$$\n\n$$\n\\nosuch\n$$";
        let parsed = Parsed::new(text.to_owned().into(), &ext);
        let of = |kind: Kind| -> Vec<&str> {
            parsed
                .parts
                .iter()
                .filter(|part| part.kind == kind)
                .map(|part| text[part.content.clone()].trim_end())
                .collect()
        };
        assert_eq!(of(Kind::Code), ["$$\nx^2\n$$", "$$y$$", "$$\n\\nosuch\n$$"]);
        let BlockNode::Paragraph(first) = &parsed.parts[0].node else {
            return Err("the first part is not a paragraph".to_owned());
        };
        assert_eq!(
            drawn_of(first).0,
            format!("Area {} for $5 and $10", inline::ATOM)
        );
        // A caret after the drawing is after the formula in the note.
        let leaf = &parsed.parts[0].leaves[0];
        let after = "Area ".len() + inline::ATOM.len_utf8();
        assert_eq!(leaf.align.to_source(after), "Area $x^2$".len());
        Ok(())
    }

    #[test]
    fn a_second_level_heading_knows_which_of_its_formulas_can_be_drawn() -> Result<(), String> {
        let ext = Arc::new(reader::diagram_extensions()?);
        for (text, drawn) in [
            ("## Area $x^2$ and **so $y$**", vec!["$x^2$", "$y$"]),
            ("One\n\n## Caf\u{e9} $$x^2$$", vec!["$x^2$"]),
            ("## It costs $5 and $10", vec![]),
            ("## Not one: $\\nosuch$", vec![]),
            ("## Plain", vec![]),
        ] {
            let parsed = Parsed::new(text.to_owned().into(), &ext);
            let line = parsed
                .parts
                .iter()
                .find_map(|part| match &part.node {
                    BlockNode::Custom { node, .. } => node.data::<reader::HeadingLine>(),
                    _ => None,
                })
                .ok_or_else(|| format!("no heading in {text}"))?;
            let found: Vec<&str> = line
                .formulas
                .iter()
                .map(|(range, _)| &line.text[range.clone()])
                .collect();
            assert_eq!(found, drawn, "{text}");
        }
        Ok(())
    }

    #[test]
    fn a_diagram_that_draws_is_a_part_of_its_own_and_one_that_does_not_is_code()
    -> Result<(), String> {
        let ext = Arc::new(reader::diagram_extensions()?);
        for ending in ["\n", "\r\n"] {
            let drawn = "```mermaid\nflowchart LR\n    a --> b\n```".replace('\n', ending);
            let broken = "```mermaid\nflowchart LR\n    a --> [\n```".replace('\n', ending);
            let text = ["One", "", &drawn, "", &broken, "", "Two"].join(ending);
            let parsed = Parsed::new(text.clone().into(), &ext);
            let at = |kind: Kind| -> Vec<&str> {
                parsed
                    .parts
                    .iter()
                    .filter(|part| part.kind == kind)
                    .map(|part| text[part.content.clone()].trim_end())
                    .collect()
            };
            assert_eq!(at(Kind::Diagram), [drawn.as_str()]);
            assert_eq!(at(Kind::Code), [broken.as_str()]);
        }
        Ok(())
    }

    #[test]
    fn a_footnote_is_drawn_once_where_it_is_written() {
        for text in [
            "One[^1]\n\n[^1]: Said\n",
            "One[^1]\n\n[^1]: Said",
            "One[^1]\n\n[^1]: Said\n\nAfter\n",
            "One[^1] two[^b]\n\n[^1]: Said\n[^b]: So\n",
        ] {
            let parsed = parse_sample(text);
            let drawn: Vec<_> = parsed
                .parts
                .iter()
                .filter(|part| text[part.content.clone()].contains("Said"))
                .map(|part| (part.kind, part.content.clone()))
                .collect();
            assert_eq!(drawn.len(), 1, "{text:?} {drawn:?}");
        }
    }
}

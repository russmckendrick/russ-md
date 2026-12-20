// Changed by Russ.MD: see patches/gpui-base/ and vendor/README.md in its source.
//! An input's or a text view's text as AccessKit text runs.
//!
//! AccessKit gives an assistive client a field's text, caret and selection only when the
//! field's node has `Role::TextRun` children (`accesskit_consumer` `supports_text_ranges`):
//! the macOS adapter then answers `AXNumberOfCharacters`, `AXSelectedTextRange` and the text
//! range calls, the AT-SPI adapter offers the Text interface, and the UIA adapter offers the
//! Text pattern. Without runs a screen reader cannot read what was typed.
//!
//! The runs are captured at render time from the editor's text and active selection and
//! pushed as synthetic children with `a11y_synthetic_children`. A character is a grapheme
//! cluster, as the editor moves its caret. Character positions come from the previous frame's
//! layout and are given only while that layout holds exactly the current text, so a run is
//! never described with another text's geometry; the next frame brings them. A multi-line
//! editor gets one run per line (a line keeps its line break). Its layout covers only the
//! visible, possibly wrapped, lines, so only those lines get character positions, and each
//! of them is split into one run per visual row, as a run's positions lie along one row.
use super::{InputBaseState, kind::InputModeKind};
use crate::input::{Rope, RopeExt as _};
use gpui::{Bounds, Pixels, Window, accesskit, point, px, size};
use std::cell::RefCell;
use sum_tree::Bias;
use unicode_segmentation::UnicodeSegmentation as _;

/// Multi-line editors above this many UTF-8 bytes expose only an excerpt around
/// the caret, without the full value or whole-document SetValue, so assistive
/// technology does not copy multi-megabyte documents every frame (#4086).
pub(super) const FULL_ACCESSIBILITY_TEXT_LIMIT: usize = 1024 * 1024;

// Keep the number of possible text nodes bounded even for mostly empty lines.
const MAX_ACCESSIBILITY_EXCERPT_BYTES: usize = 4 * 1024;

impl<M: InputModeKind> InputBaseState<M> {
    fn accessibility_text_limit(&self) -> Option<usize> {
        self.is_multi_line()
            .then_some(FULL_ACCESSIBILITY_TEXT_LIMIT)
    }

    pub(super) fn exposes_full_accessibility_text(&self) -> bool {
        self.accessibility_text_limit()
            .is_none_or(|limit| self.text.len() <= limit)
    }

    /// The runs for this frame, or None where the field gives no text: no accessibility
    /// client, or a masked or unexposed value.
    /// `full_text` shares the copy made for the accessible value. Large bounded
    /// fields copy only their excerpt and leave the full value absent.
    pub(super) fn accessibility_text_runs(
        &self,
        full_text: Option<&str>,
        window: &Window,
    ) -> Option<A11yTextRuns> {
        let accessibility = self.accessibility.as_ref()?;
        if !window.is_a11y_active() || !accessibility.value_exposed() || self.masked {
            return None;
        }
        let range = self.selected_range();
        let selection = if self.is_selection_reversed() {
            (range.end, range.start)
        } else {
            (range.start, range.end)
        };
        let scale = window.scale_factor();
        let Some(text) = full_text else {
            let limit = self.accessibility_text_limit()?;
            return capture_excerpt(&self.text, selection, limit, scale);
        };
        // The previous frame's layout describes this text only while its one line has
        // exactly this text's length.
        let has_layout = !self.is_multi_line()
            && self.last_layout.as_ref().is_some_and(|layout| {
                layout.lines.len() == 1
                    && layout.visible_line_byte_offsets.first() == Some(&0)
                    && layout.lines[0].len() == text.len()
            });
        let rows = if self.is_multi_line() {
            self.accessibility_visible_rows()
        } else {
            None
        };
        A11yTextRuns::capture(text, Some(selection), scale, |bytes| {
            if has_layout {
                return self.range_to_bounds(&bytes);
            }
            self.accessibility_grapheme_bounds(rows.as_deref()?, text, bytes)
        })
    }

    /// The previous frame's laid-out buffer lines, or None where that layout no longer holds
    /// this text's lines at the same offsets and lengths.
    fn accessibility_visible_rows(&self) -> Option<Vec<VisibleRow>> {
        let layout = self.last_layout.as_ref()?;
        let mut top = layout.visible_top;
        let mut rows = Vec::with_capacity(layout.lines.len());
        for (index, line) in layout.lines.iter().enumerate() {
            let (above, below) = layout.spacers(index);
            top += above;
            let row = *layout.visible_buffer_lines.get(index)?;
            let start = *layout.visible_line_byte_offsets.get(index)?;
            if row >= self.text.lines_len()
                || self.text.line_start_offset(row) != start
                || self.text.line_len(row) != line.len()
            {
                return None;
            }
            rows.push(VisibleRow {
                start,
                end: start + line.len(),
                top,
                index,
            });
            top += line.size(layout.line_height).height + below;
        }
        Some(rows)
    }

    /// One grapheme's laid-out bounds in window coordinates, on the visual row where it
    /// starts. A line break is a zero-width box at the end of its line.
    fn accessibility_grapheme_bounds(
        &self,
        rows: &[VisibleRow],
        text: &str,
        bytes: std::ops::Range<usize>,
    ) -> Option<Bounds<Pixels>> {
        let layout = self.last_layout.as_ref()?;
        let origin = self.last_bounds?.origin;
        let row = rows.get(rows.partition_point(|row| row.end < bytes.start))?;
        if bytes.start < row.start || bytes.start > row.end {
            return None;
        }
        let line = layout.lines.get(row.index)?;
        let local_start = bytes.start - row.start;
        let local_end = if is_line_break(text.get(bytes.clone())?) {
            local_start
        } else {
            (bytes.end - row.start).min(line.len())
        };
        let start = line.position_for_index(local_start, layout, false)?;
        let end = line
            .position_for_index(local_end, layout, true)
            .filter(|end| end.y == start.y)
            .unwrap_or(start);
        Some(Bounds::new(
            point(
                origin.x + layout.text_origin_x + start.x,
                origin.y + row.top + start.y,
            ),
            size((end.x - start.x).max(px(0.)), layout.line_height),
        ))
    }
}

/// The byte offset of the `index`-th grapheme of `text`, or the end of the text.
pub(super) fn byte_offset(text: &str, index: usize) -> usize {
    text.grapheme_indices(true)
        .nth(index)
        .map_or(text.len(), |(offset, _)| offset)
}

/// A laid-out buffer line: its bytes in the text, its top relative to the editor's bounds,
/// and its index in the layout.
struct VisibleRow {
    start: usize,
    end: usize,
    top: Pixels,
    index: usize,
}

fn capture_excerpt(
    text: &Rope,
    (anchor, focus): (usize, usize),
    limit: usize,
    scale: f32,
) -> Option<A11yTextRuns> {
    let budget = limit.min(MAX_ACCESSIBILITY_EXCERPT_BYTES);
    let before = budget / 2;
    let focus = text.clip_offset(focus, Bias::Left);
    let start = text.clip_offset(focus.saturating_sub(before), Bias::Right);
    let end = text.clip_offset(focus.saturating_add(budget - before), Bias::Left);
    let selection = (anchor.clamp(start, end) - start, focus - start);
    let excerpt = text.slice(start..end).to_string();
    A11yTextRuns::capture(&excerpt, Some(selection), scale, |_| None)
}

/// AccessKit's per-run lists hold `u8`s, so a run holds at most this many characters.
const RUN_CHARACTERS: usize = u8::MAX as usize;

/// One run's share of the field's text.
struct Run {
    text: String,
    character_lengths: Vec<u8>,
    word_starts: Vec<u8>,
    /// Each character's left edge and advance, in physical pixels, relative to `bounds.x0`.
    geometry: Option<(Vec<f32>, Vec<f32>)>,
    bounds: Option<accesskit::Rect>,
    /// The index of this run's first character in the whole text.
    start: usize,
    /// Whether the next run continues this run's line (a line longer than one run).
    continues: bool,
}

/// The field's text runs and its selection, as character positions in those runs.
pub(crate) struct A11yTextRuns {
    runs: Vec<Run>,
    /// The (anchor, focus) character indices, or None where nothing is selected and there
    /// is no caret, as in read-only text.
    selection: Option<(usize, usize)>,
}

/// One grapheme of the field: its bytes in the text and, when known, its laid-out bounds.
pub(crate) struct Grapheme<'a> {
    pub(crate) text: &'a str,
    pub(crate) is_word_start: bool,
    pub(crate) bounds: Option<Bounds<Pixels>>,
}

impl A11yTextRuns {
    /// `selection` is the active selection as byte offsets (anchor, focus), or None; `bounds_of`
    /// gives a byte range's laid-out bounds in window coordinates, or None.
    pub(crate) fn capture(
        text: &str,
        selection: Option<(usize, usize)>,
        scale: f32,
        bounds_of: impl Fn(std::ops::Range<usize>) -> Option<Bounds<Pixels>>,
    ) -> Option<Self> {
        // Stream the text one line at a time: only the current line's graphemes are held, so
        // a large document costs its runs, not a record per grapheme of the whole text.
        let mut runs: Vec<Run> = Vec::new();
        let mut start = 0;
        let mut line: Vec<Grapheme<'_>> = Vec::new();
        let mut was_space = true;
        let flush = |line: &mut Vec<Grapheme<'_>>, runs: &mut Vec<Run>, start: &mut usize| {
            if line.is_empty() {
                return;
            }
            let has_geometry = line.iter().all(|g| g.bounds.is_some());
            // A run lies on one visual row: split at the run size limit and, where the
            // geometry is known, at each soft wrap. Only a split at the size limit continues
            // the same visual row.
            let row_of = |g: &Grapheme<'_>| g.bounds.map(|b| b.origin.y);
            let mut first = 0;
            for end in 1..=line.len() {
                let at_end = end == line.len();
                let full = end - first == RUN_CHARACTERS;
                let wraps =
                    !at_end && has_geometry && row_of(&line[end]) != row_of(&line[end - 1]);
                if at_end || full || wraps {
                    let mut run = Run::new(&line[first..end], has_geometry, scale);
                    run.start = *start;
                    run.continues = !at_end && full && !wraps;
                    *start += end - first;
                    runs.push(run);
                    first = end;
                }
            }
            line.clear();
        };
        for (offset, grapheme) in text.grapheme_indices(true) {
            // A grapheme longer than a u8 of bytes cannot be described; expose nothing rather
            // than a run whose lengths do not add up to its text.
            if grapheme.len() > usize::from(u8::MAX) {
                return None;
            }
            // A word starts at the first character after whitespace, so trailing whitespace
            // stays with the word before it (AccessKit's `word_starts` convention).
            let is_space = grapheme.chars().all(char::is_whitespace);
            let is_word_start = was_space && !is_space && offset != 0;
            was_space = is_space;
            line.push(Grapheme {
                text: grapheme,
                is_word_start,
                bounds: bounds_of(offset..offset + grapheme.len()),
            });
            if is_line_break(grapheme) {
                flush(&mut line, &mut runs, &mut start);
            }
        }
        flush(&mut line, &mut runs, &mut start);
        if runs.last().is_none_or(Run::ends_line) {
            // An empty field, or a text ending in a line break, still has a caret after its
            // last character, and a caret needs a run to sit in.
            let mut run = Run::new(&[], false, scale);
            run.start = start;
            runs.push(run);
        }
        Some(Self {
            runs,
            selection: selection.map(|(anchor, focus)| {
                (character_index(text, anchor), character_index(text, focus))
            }),
        })
    }

    /// The whole text, as the runs hold it.
    #[cfg(test)]
    pub(crate) fn text(&self) -> String {
        self.runs.iter().map(|run| run.text.as_str()).collect()
    }

    /// The (anchor, focus) character indices of the selection, if any.
    #[cfg(test)]
    pub(crate) fn selection(&self) -> Option<(usize, usize)> {
        self.selection
    }

    /// Push the runs as children of the field's node. `starts`, when given, receives each
    /// run's node id and the index of its first character, so that a text position an
    /// assistive client sends back can be mapped to the text.
    pub(crate) fn push(
        &self,
        builder: &mut gpui::A11ySubtreeBuilder,
        starts: Option<&RefCell<Vec<(accesskit::NodeId, usize)>>>,
    ) {
        let ids: Vec<_> = (0..self.runs.len())
            .map(|index| builder.synthetic_node_id(("text-run", index)))
            .collect();
        if let Some(starts) = starts {
            *starts.borrow_mut() = ids
                .iter()
                .zip(&self.runs)
                .map(|(id, run)| (*id, run.start))
                .collect();
        }
        let selection = self
            .selection
            .map(|(anchor, focus)| accesskit::TextSelection {
                anchor: position(&self.runs, &ids, anchor),
                focus: position(&self.runs, &ids, focus),
            });
        let mut previous_continues = false;
        for (index, run) in self.runs.iter().enumerate() {
            let id = ids[index];
            let mut node = accesskit::Node::new(accesskit::Role::TextRun);
            node.set_text_direction(accesskit::TextDirection::LeftToRight);
            if run.continues {
                node.set_next_on_line(ids[index + 1]);
            }
            if previous_continues {
                node.set_previous_on_line(ids[index - 1]);
            }
            previous_continues = run.continues;
            node.set_value(run.text.as_str());
            node.set_character_lengths(run.character_lengths.as_slice());
            node.set_word_starts(run.word_starts.as_slice());
            if let Some((positions, widths)) = &run.geometry {
                node.set_character_positions(positions.as_slice());
                node.set_character_widths(widths.as_slice());
            }
            if let Some(bounds) = run.bounds {
                node.set_bounds(bounds);
            }
            builder.push_child(id, node);
        }
        if let Some(selection) = selection {
            builder.parent_node().set_text_selection(selection);
        }
    }
}

impl Run {
    fn new(chunk: &[Grapheme<'_>], has_geometry: bool, scale: f32) -> Self {
        let text: String = chunk.iter().map(|g| g.text).collect();
        let character_lengths = chunk.iter().map(|g| g.text.len() as u8).collect();
        let word_starts = chunk
            .iter()
            .enumerate()
            .filter(|(_, g)| g.is_word_start)
            .map(|(index, _)| index as u8)
            .collect();
        let bounds: Option<Vec<Bounds<Pixels>>> =
            has_geometry.then(|| chunk.iter().filter_map(|g| g.bounds).collect());
        let run_bounds = bounds.as_ref().and_then(|all| union(all, scale));
        let geometry = bounds.zip(run_bounds).map(|(all, run)| {
            let positions = all
                .iter()
                .map(|b| f32::from(b.origin.x) * scale - run.x0 as f32)
                .collect();
            let widths = all
                .iter()
                .map(|b| f32::from(b.size.width) * scale)
                .collect();
            (positions, widths)
        });
        Self {
            text,
            character_lengths,
            word_starts,
            geometry,
            bounds: run_bounds,
            start: 0,
            continues: false,
        }
    }

    fn len(&self) -> usize {
        self.character_lengths.len()
    }

    /// Whether this run ends its line with a line break.
    fn ends_line(&self) -> bool {
        self.text.ends_with(['\n', '\r'])
    }
}

fn is_line_break(grapheme: &str) -> bool {
    matches!(grapheme, "\n" | "\r\n" | "\r")
}

/// The grapheme index at byte `offset`, counting a grapheme the offset falls inside as before it.
fn character_index(text: &str, offset: usize) -> usize {
    text.grapheme_indices(true)
        .take_while(|(start, _)| *start < offset)
        .count()
}

/// The position of the `index`-th character of the whole text, in its run. An index at the
/// end of a run that does not end in a line break sits at that run's end, never at the start
/// of the next run; after a line break it sits at the start of the next line.
fn position(runs: &[Run], ids: &[accesskit::NodeId], index: usize) -> accesskit::TextPosition {
    let last = runs.len() - 1;
    let run = runs
        .iter()
        .position(|run| {
            let end = run.start + run.len();
            index < end || (index == end && !run.ends_line())
        })
        .unwrap_or(last);
    accesskit::TextPosition {
        node: ids[run],
        character_index: index.saturating_sub(runs[run].start).min(runs[run].len()),
    }
}

/// The physical-pixel rectangle around every bounds in `all`.
fn union(all: &[Bounds<Pixels>], scale: f32) -> Option<accesskit::Rect> {
    let first = all.first()?;
    let mut rect = *first;
    for bounds in &all[1..] {
        rect = rect.union(bounds);
    }
    Some(accesskit::Rect {
        x0: f64::from(f32::from(rect.origin.x) * scale),
        y0: f64::from(f32::from(rect.origin.y) * scale),
        x1: f64::from(f32::from(rect.origin.x + rect.size.width) * scale),
        y1: f64::from(f32::from(rect.origin.y + rect.size.height) * scale),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn capture(text: &str, selection: (usize, usize)) -> A11yTextRuns {
        A11yTextRuns::capture(text, Some(selection), 1.0, |_| None).unwrap()
    }

    fn anchor(runs: &A11yTextRuns) -> usize {
        runs.selection.unwrap().0
    }

    fn focus(runs: &A11yTextRuns) -> usize {
        runs.selection.unwrap().1
    }

    fn texts(runs: &A11yTextRuns) -> Vec<&str> {
        runs.runs.iter().map(|run| run.text.as_str()).collect()
    }

    fn at(runs: &A11yTextRuns, index: usize) -> (usize, usize) {
        let ids: Vec<_> = (0..runs.runs.len() as u64).map(accesskit::NodeId).collect();
        let p = position(&runs.runs, &ids, index);
        (p.node.0 as usize, p.character_index)
    }

    #[test]
    fn a_single_line_is_one_run() {
        let runs = capture("abc", (1, 1));
        assert_eq!(texts(&runs), ["abc"]);
        assert_eq!(at(&runs, focus(&runs)), (0, 1));
        assert_eq!(at(&runs, 3), (0, 3));
    }

    #[test]
    fn an_empty_text_has_a_run_for_the_caret() {
        let runs = capture("", (0, 0));
        assert_eq!(texts(&runs), [""]);
        assert_eq!(at(&runs, 0), (0, 0));
    }

    #[test]
    fn each_line_is_a_run_keeping_its_break() {
        let runs = capture("ab\ncd\r\ne", (0, 0));
        assert_eq!(texts(&runs), ["ab\n", "cd\r\n", "e"]);
        assert_eq!(runs.runs[1].character_lengths, [1, 1, 2]);
        // After a break the caret is at the next line's start.
        assert_eq!(at(&runs, 3), (1, 0));
        assert_eq!(at(&runs, 2), (0, 2));
        assert_eq!(at(&runs, 6), (2, 0));
        assert_eq!(at(&runs, 7), (2, 1));
    }

    #[test]
    fn a_trailing_break_gets_an_empty_last_line() {
        let runs = capture("ab\n", (3, 3));
        assert_eq!(texts(&runs), ["ab\n", ""]);
        assert_eq!(at(&runs, focus(&runs)), (1, 0));
    }

    #[test]
    fn a_selection_across_lines_maps_both_ends() {
        let text = "one\ntwo";
        // Reversed: anchor after "tw", focus after "o".
        let runs = capture(text, (6, 1));
        assert_eq!(at(&runs, anchor(&runs)), (1, 2));
        assert_eq!(at(&runs, focus(&runs)), (0, 1));
    }

    #[test]
    fn a_long_line_continues_over_runs() {
        let line = "x".repeat(RUN_CHARACTERS + 3);
        let text = format!("{line}\ny");
        let runs = capture(&text, (0, 0));
        assert_eq!(runs.runs.len(), 3);
        assert!(runs.runs[0].continues);
        assert!(!runs.runs[1].continues);
        assert_eq!(runs.runs[1].text, "xxx\n");
        // The end of a full run stays in it.
        assert_eq!(at(&runs, RUN_CHARACTERS), (0, RUN_CHARACTERS));
        assert_eq!(at(&runs, RUN_CHARACTERS + 4), (2, 0));
    }

    #[test]
    fn a_wrapped_line_with_geometry_is_a_run_per_row() {
        // "abc def" wraps after "abc "; each grapheme is one pixel wide, rows ten apart.
        let text = "abc def\nx";
        let runs = A11yTextRuns::capture(text, Some((0, 0)), 1.0, |bytes| {
            let row = if bytes.start < 4 { 0. } else { 10. };
            let column = if bytes.start < 4 { bytes.start } else { bytes.start - 4 };
            Some(Bounds::new(
                point(px(column as f32), px(row)),
                size(px(1.), px(10.)),
            ))
        })
        .unwrap();
        assert_eq!(texts(&runs), ["abc ", "def\n", "x"]);
        assert!(!runs.runs[0].continues);
        assert!(runs.runs.iter().all(|run| run.bounds.is_some()));
        assert_eq!(runs.runs[1].bounds.map(|b| b.y0), Some(10.));
        assert_eq!(
            runs.runs[1].geometry.as_ref().map(|(positions, _)| positions.clone()),
            Some(vec![0., 1., 2., 3.])
        );
    }

    #[test]
    fn a_character_index_maps_to_its_byte_offset() {
        assert_eq!(byte_offset("a🎉b", 0), 0);
        assert_eq!(byte_offset("a🎉b", 2), 5);
        assert_eq!(byte_offset("a🎉b", 3), 6);
        assert_eq!(byte_offset("a🎉b", 9), 6);
    }

    #[test]
    fn text_without_a_selection_has_no_caret() {
        let runs = A11yTextRuns::capture("ab\ncd", None, 1.0, |_| None).unwrap();
        assert_eq!(texts(&runs), ["ab\n", "cd"]);
        assert!(runs.selection.is_none());
    }

    #[test]
    fn characters_are_grapheme_clusters() {
        let runs = capture("a🎉\nğ", (0, 0));
        assert_eq!(runs.runs[0].character_lengths, [1, 4, 1]);
        assert_eq!(runs.runs[1].character_lengths, [2]);
    }

    #[test]
    fn a_large_document_is_navigable_from_start_to_end() {
        let lines = 20_000;
        let text: String = (0..lines).map(|i| format!("line {i}\n")).collect();
        let middle = text.find("line 10000\n").unwrap();
        let runs = capture(&text, (middle, middle));
        // One run per line plus the empty last line after the trailing break.
        assert_eq!(runs.runs.len(), lines + 1);
        assert_eq!(runs.runs[0].text, "line 0\n");
        assert_eq!(runs.runs[10_000].text, "line 10000\n");
        assert_eq!(runs.runs[lines - 1].text, format!("line {}\n", lines - 1));
        assert_eq!(at(&runs, 0), (0, 0));
        assert_eq!(at(&runs, focus(&runs)), (10_000, 0));
        assert_eq!(at(&runs, text.len()), (lines, 0));
        // Words keep starting after whitespace across run boundaries.
        assert_eq!(runs.runs[1].word_starts, [0, 5]);
    }

    #[test]
    fn bounded_excerpt_preserves_unicode_and_clips_reversed_selection() {
        let prefix = "界".repeat(3000);
        let focus = prefix.len();
        let text = Rope::from(format!("{prefix}here{}", "🦀".repeat(3000)));
        let runs = capture_excerpt(&text, (text.len(), focus), 16 * 1024, 1.).unwrap();
        let excerpt = runs.text();
        assert!(excerpt.len() <= MAX_ACCESSIBILITY_EXCERPT_BYTES);
        assert!(excerpt.ends_with('🦀'));
        let (anchor, focus) = runs.selection().unwrap();
        assert_eq!(anchor, excerpt.graphemes(true).count());
        assert_eq!(excerpt.graphemes(true).nth(focus), Some("h"));
    }
}

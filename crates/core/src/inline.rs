//! The text an inline editor holds, and what typing does to it (the plan, section 5.2).
//!
//! The inline style keeps the markdown source as the document: every key press is an
//! edit to the source, and nothing is ever written back out from a rendered form. A
//! [`Buffer`] is that source with a selection in it and, while an input method is
//! composing, the stretch it has not committed yet.
//!
//! Offsets are bytes of UTF-8 and always lie on a character boundary; an offset that
//! does not is moved back to the boundary before it, so that nothing here can stop on a
//! bad one. macOS speaks to a text view in UTF-16 units, and the two conversions are
//! here so that they are tested without a window.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

/// The source, the selection, and what an input method is still composing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Buffer {
    text: String,
    /// Where the selection was begun.
    anchor: usize,
    /// Where the caret is. Equal to `anchor` when nothing is selected.
    head: usize,
    /// What an input method has put in the text and may still replace.
    marked: Option<Range<usize>>,
}

impl Buffer {
    /// A buffer holding `text`, with the caret at its end.
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        let end = text.len();
        Buffer {
            text,
            anchor: end,
            head: end,
            marked: None,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn len(&self) -> usize {
        self.text.len()
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Where the caret is.
    pub fn head(&self) -> usize {
        self.head
    }

    /// Where the selection was begun.
    pub fn anchor(&self) -> usize {
        self.anchor
    }

    /// The selection, lower end first. Empty when there is only a caret.
    pub fn selection(&self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }

    /// The caret is at the lower end of the selection.
    pub fn reversed(&self) -> bool {
        self.head < self.anchor
    }

    /// What an input method is composing, if anything.
    pub fn marked(&self) -> Option<Range<usize>> {
        self.marked.clone()
    }

    /// The offset moved back to the character boundary at or before it.
    pub fn floor(&self, offset: usize) -> usize {
        let mut offset = offset.min(self.text.len());
        while !self.text.is_char_boundary(offset) {
            offset -= 1;
        }
        offset
    }

    fn floor_range(&self, range: Range<usize>) -> Range<usize> {
        let start = self.floor(range.start);
        let end = self.floor(range.end).max(start);
        start..end
    }

    // ----- The selection ------------------------------------------------------------------

    /// Selects from `anchor` to `head`.
    pub fn select(&mut self, anchor: usize, head: usize) {
        self.anchor = self.floor(anchor);
        self.head = self.floor(head);
    }

    /// Moves the caret to `offset`, taking the selection with it or stretching it.
    pub fn move_to(&mut self, offset: usize, extend: bool) {
        self.head = self.floor(offset);
        if !extend {
            self.anchor = self.head;
        }
    }

    pub fn select_all(&mut self) {
        self.anchor = 0;
        self.head = self.text.len();
    }

    /// One character to the left. With a selection and no stretching, the caret goes to
    /// the selection's left end and stays there, as it does everywhere on macOS.
    pub fn left(&mut self, extend: bool) {
        let to = if extend || self.anchor == self.head {
            self.before(self.head)
        } else {
            self.selection().start
        };
        self.move_to(to, extend);
    }

    /// One character to the right.
    pub fn right(&mut self, extend: bool) {
        let to = if extend || self.anchor == self.head {
            self.after(self.head)
        } else {
            self.selection().end
        };
        self.move_to(to, extend);
    }

    /// To the start of the word the caret is in or after.
    pub fn word_left(&mut self, extend: bool) {
        let to = self.word_start_before(self.head);
        self.move_to(to, extend);
    }

    /// To the end of the word the caret is in or before.
    pub fn word_right(&mut self, extend: bool) {
        let to = self.word_end_after(self.head);
        self.move_to(to, extend);
    }

    /// The word at `offset`, or the run of whatever else is there: what a double click
    /// selects.
    pub fn word_at(&self, offset: usize) -> Range<usize> {
        let offset = self.floor(offset);
        let mut last = 0..0;
        for (start, piece) in self.text.split_word_bound_indices() {
            let range = start..start + piece.len();
            if offset < range.end {
                return range;
            }
            last = range;
        }
        last
    }

    /// The boundary of the character (the whole of what a reader takes for one: a letter
    /// with its accents, an emoji with its modifiers) before `offset`.
    pub fn before(&self, offset: usize) -> usize {
        let offset = self.floor(offset);
        self.text[..offset]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(start, _)| start)
    }

    /// The boundary of the character after `offset`.
    pub fn after(&self, offset: usize) -> usize {
        let offset = self.floor(offset);
        self.text[offset..]
            .graphemes(true)
            .next()
            .map_or(offset, |character| offset + character.len())
    }

    fn word_start_before(&self, offset: usize) -> usize {
        let offset = self.floor(offset);
        self.text[..offset]
            .unicode_word_indices()
            .next_back()
            .map_or(0, |(start, _)| start)
    }

    fn word_end_after(&self, offset: usize) -> usize {
        let offset = self.floor(offset);
        self.text[offset..]
            .unicode_word_indices()
            .next()
            .map_or(self.text.len(), |(start, word)| offset + start + word.len())
    }

    // ----- Changing the text --------------------------------------------------------------

    /// Puts `new` in place of `range`; with no range, in place of what is being composed,
    /// or else of the selection. The caret is left after it and nothing is being
    /// composed any more. This is typing, pasting, and an input method committing.
    pub fn replace(&mut self, range: Option<Range<usize>>, new: &str) {
        let range = self.target(range);
        self.text.replace_range(range.clone(), new);
        let caret = range.start + new.len();
        self.anchor = caret;
        self.head = caret;
        self.marked = None;
    }

    /// Puts `new` in place of `range` (chosen as [`replace`](Self::replace) chooses) and
    /// keeps it as what is being composed. `selected` is the selection the input method
    /// asks for inside `new`, in UTF-16 units from its start; without one the caret goes
    /// to its end. Composing nothing ends the composition.
    pub fn replace_and_mark(
        &mut self,
        range: Option<Range<usize>>,
        new: &str,
        selected: Option<Range<usize>>,
    ) {
        let range = self.target(range);
        self.text.replace_range(range.clone(), new);
        let end = range.start + new.len();
        self.marked = (!new.is_empty()).then_some(range.start..end);
        let (anchor, head) = match selected {
            Some(selected) => (
                range.start + utf8_offset(new, selected.start),
                range.start + utf8_offset(new, selected.end),
            ),
            None => (end, end),
        };
        self.anchor = anchor.min(end);
        self.head = head.min(end);
    }

    /// Ends a composition, keeping the text as it stands.
    pub fn unmark(&mut self) {
        self.marked = None;
    }

    /// Removes the selection, or the character before the caret.
    pub fn delete_backward(&mut self) {
        let range = if self.anchor == self.head {
            self.before(self.head)..self.head
        } else {
            self.selection()
        };
        self.replace(Some(range), "");
    }

    /// Removes the selection, or the character after the caret.
    pub fn delete_forward(&mut self) {
        let range = if self.anchor == self.head {
            self.head..self.after(self.head)
        } else {
            self.selection()
        };
        self.replace(Some(range), "");
    }

    fn target(&self, range: Option<Range<usize>>) -> Range<usize> {
        match range {
            Some(range) => self.floor_range(range),
            None => self.marked.clone().unwrap_or_else(|| self.selection()),
        }
    }

    // ----- UTF-16, for macOS --------------------------------------------------------------

    /// The text's length in UTF-16 units.
    pub fn len_utf16(&self) -> usize {
        self.text.encode_utf16().count()
    }

    /// A byte offset as a count of UTF-16 units.
    pub fn to_utf16(&self, offset: usize) -> usize {
        self.text[..self.floor(offset)].encode_utf16().count()
    }

    /// A count of UTF-16 units as a byte offset. One that falls inside a character, or
    /// past the end, gives the boundary before it.
    pub fn from_utf16(&self, units: usize) -> usize {
        utf8_offset(&self.text, units)
    }

    pub fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.to_utf16(range.start)..self.to_utf16(range.end)
    }

    pub fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        let start = self.from_utf16(range.start);
        start..self.from_utf16(range.end).max(start)
    }
}

/// The byte offset in `text` of the character that begins at or before `units` UTF-16
/// units from its start.
/// Where the caret goes to edit the code block that begins at `at`: the start of its
/// first line of code, past the fence that opens it. A block with no fence, and a fence
/// with nothing after it, begins where it begins.
pub fn code_start(text: &str, at: usize) -> usize {
    let at = floor(text, at);
    let Some(end) = text[at..].find('\n').map(|end| at + end) else {
        return at;
    };
    let line = text[at..end].trim_start_matches([' ', '\t']);
    if line.starts_with("```") || line.starts_with("~~~") {
        end + 1
    } else {
        at
    }
}

/// `offset` moved back to the start of the character it falls in, and to the end of
/// `text` if it is past it.
pub fn floor(text: &str, offset: usize) -> usize {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

/// The place on the other side of the line break that a deletion at `offset` would take:
/// the one after it going `forward`, or the one before it. `None` when what is there is
/// not a line break.
pub fn over_line_break(text: &str, offset: usize, forward: bool) -> Option<usize> {
    if forward {
        let rest = text.get(offset..)?;
        let len = if rest.starts_with("\r\n") {
            2
        } else if rest.starts_with('\n') {
            1
        } else {
            return None;
        };
        Some(offset + len)
    } else {
        let before = text.get(..offset)?.strip_suffix('\n')?;
        Some(before.strip_suffix('\r').unwrap_or(before).len())
    }
}

/// The word, the run of spaces or the mark at `offset` in `text`: what a double click
/// selects.
pub fn word_at(text: &str, offset: usize) -> Range<usize> {
    let offset = floor(text, offset);
    // Word boundaries cannot cross a line break. A drag near the end of a long
    // note should only segment the line under the pointer.
    let from = text[..offset].rfind('\n').map_or(0, |i| i + 1);
    let mut last = from..from;
    for (start, piece) in text[from..].split_word_bound_indices() {
        let start = from + start;
        let range = start..start + piece.len();
        if offset < range.end {
            return range;
        }
        last = range;
    }
    last
}

/// The line of `text` that `offset` is on, without the line break that ends it.
pub fn line_at(text: &str, offset: usize) -> Range<usize> {
    let offset = floor(text, offset);
    let start = text[..offset].rfind('\n').map_or(0, |at| at + 1);
    let end = text[offset..]
        .find('\n')
        .map_or(text.len(), |at| offset + at);
    start..end.saturating_sub(usize::from(text[start..end].ends_with('\r')))
}

/// A double or triple click followed by a drag keeps the original word or line
/// selected, including when the pointer crosses back over it.
pub fn drag_selection(
    text: &str,
    origin: &Range<usize>,
    offset: usize,
    lines: bool,
) -> (Range<usize>, bool) {
    let target = if lines {
        line_at(text, offset)
    } else {
        word_at(text, offset)
    };
    let backwards = target.start < origin.start;
    (
        target.start.min(origin.start)..target.end.max(origin.end),
        backwards,
    )
}

/// The stretches of `text` that hold more than white space and that none of `blocks`
/// covers, each from its first character that is not white space to its last.
///
/// `blocks` are where the drawn blocks of the note are, in order. What falls between
/// them is not always blank: the markdown parser takes a footnote's definition out of
/// the note, to draw it at the end of the page or, if nothing refers to it, not at all.
/// The inline style shows each such stretch as its markdown where it is written, so
/// that nothing in the file is out of sight.
pub fn uncovered(text: &str, blocks: &[Range<usize>]) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut take = |gap: Range<usize>| {
        let Some(between) = text.get(gap.clone()) else {
            return;
        };
        let lead = between.len() - between.trim_start().len();
        let held = between.trim().len();
        if held > 0 {
            found.push(gap.start + lead..gap.start + lead + held);
        }
    };
    let mut from = 0;
    for block in blocks {
        if block.start > from {
            take(from..block.start.min(text.len()));
        }
        from = from.max(block.end);
    }
    if text.len() > from {
        take(from..text.len());
    }
    found
}

/// What stands in a rendered block's text where an image or another drawn thing is:
/// the object replacement character.
pub const ATOM: char = '\u{fffc}';

/// Where each character of a block as it is drawn came from in the block's markdown.
///
/// A drawn block has lost its marks: `**bold** and [a link](there)` is drawn as "bold
/// and a link". Where a plugin supplies no source spans, the fallback works it out: the drawn characters are looked for in the source in
/// order, each from where the last was found, and white space matches any white space,
/// since a line break in a paragraph is drawn as a space. It is an estimate. Where a
/// drawn character is not in the source as itself (`&amp;` drawn as `&`) it is taken to
/// be where the search stood, and the characters after it line up again. It decides
/// only where a click puts the caret and where a found word is marked in a block that is
/// not being edited; no text is changed by it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Alignment {
    /// The source offset of each byte of the drawn text, and of its end.
    source: Vec<u32>,
}

impl Alignment {
    /// Lines `drawn` up with `source`, the stretch of markdown it was drawn from.
    pub fn new(source: &str, drawn: &str) -> Self {
        let mut offsets = Vec::with_capacity(drawn.len() + 1);
        let mut at = 0;
        for character in drawn.chars() {
            let found = if character == ATOM {
                // An image is drawn where its mark begins, and the mark is all of it.
                source[at..].find("![").map(|skip| {
                    let from = at + skip;
                    let rest = &source[from..];
                    let length = rest
                        .find(')')
                        .or_else(|| rest.rfind(']'))
                        .map_or(2, |close| close + 1);
                    (from, length)
                })
            } else if character.is_whitespace() {
                source[at..]
                    .char_indices()
                    .find(|(_, candidate)| candidate.is_whitespace())
                    .map(|(skip, candidate)| (at + skip, candidate.len_utf8()))
            } else {
                source[at..]
                    .find(character)
                    .map(|skip| (at + skip, character.len_utf8()))
            };
            let from = match found {
                Some((from, length)) => {
                    at = from + length;
                    from
                }
                None => at,
            };
            offsets.extend(std::iter::repeat_n(from as u32, character.len_utf8()));
        }
        offsets.push(at as u32);
        Alignment { source: offsets }
    }

    /// Use the parser's spans wherever available. Bound the fallback for a gap
    /// (a soft break or an inline object) by the next known source position so
    /// repeated words and hidden link destinations cannot shift later clicks.
    pub fn from_segments(
        source: &str,
        drawn: &str,
        segments: impl IntoIterator<Item = (Range<usize>, Range<usize>, bool)>,
    ) -> Self {
        let mut offsets = Vec::with_capacity(drawn.len() + 1);
        let mut at = 0;
        for (visible, original, linear) in segments {
            if visible.start < offsets.len()
                || original.start < at
                || visible.is_empty()
                || drawn.get(visible.clone()).is_none()
                || source.get(original.clone()).is_none()
                || (linear && visible.len() != original.len())
            {
                continue;
            }
            if offsets.len() < visible.start {
                let gap = Self::new(
                    &source[at..original.start],
                    &drawn[offsets.len()..visible.start],
                );
                offsets.extend(gap.source[..gap.drawn_len()].iter().map(|n| n + at as u32));
            }
            if linear {
                offsets.extend(original.clone().map(|byte| byte as u32));
            } else {
                offsets.extend(std::iter::repeat_n(original.start as u32, visible.len()));
            }
            at = original.end;
        }
        if offsets.len() == drawn.len() {
            offsets.push(at as u32);
        } else {
            let end = Self::new(&source[at..], &drawn[offsets.len()..]);
            offsets.extend(end.source.into_iter().map(|n| n + at as u32));
        }
        Self { source: offsets }
    }

    /// The same alignment with every source offset passed through `map`, for a source
    /// that itself stands for another text. A place `map` puts before the one in front
    /// of it stays where that one is, so the order is kept.
    pub fn mapped(&self, map: impl Fn(usize) -> usize) -> Self {
        let mut last = 0;
        Alignment {
            source: self
                .source
                .iter()
                .map(|&offset| {
                    last = last.max(map(offset as usize) as u32);
                    last
                })
                .collect(),
        }
    }

    /// For a block drawn as its own source: every character is where it is.
    pub fn same(length: usize) -> Self {
        Alignment {
            source: (0..=length as u32).collect(),
        }
    }

    /// The length of the drawn text.
    pub fn drawn_len(&self) -> usize {
        self.source.len().saturating_sub(1)
    }

    /// The source offset of the drawn text's byte `index`.
    pub fn to_source(&self, index: usize) -> usize {
        let last = self.source.len().saturating_sub(1);
        self.source.get(index.min(last)).copied().unwrap_or(0) as usize
    }

    /// The index in the drawn text of the first character that came from `offset` or
    /// after it.
    pub fn to_drawn(&self, offset: usize) -> usize {
        let drawn = self.drawn_len();
        self.source[..drawn].partition_point(|&from| (from as usize) < offset)
    }

    /// The stretch of the drawn text that came from `range` of the source. Empty when
    /// none of it is drawn.
    pub fn drawn_range(&self, range: &Range<usize>) -> Range<usize> {
        let start = self.to_drawn(range.start);
        start..self.to_drawn(range.end).max(start)
    }
}

/// `text` in at most `most` characters: one longer than that loses its middle to an
/// ellipsis, so an address keeps its site and its last part.
pub fn shortened(text: &str, most: usize) -> String {
    let length = text.chars().count();
    if length <= most || most < 3 {
        return text.to_owned();
    }
    let kept = most - 1;
    let head = kept.div_ceil(2);
    let tail = kept - head;
    let mut short: String = text.chars().take(head).collect();
    short.push('…');
    short.extend(text.chars().skip(length - tail));
    short
}

/// `offset` in `text` counted in UTF-16 code units, as macOS counts.
pub fn to_utf16(text: &str, offset: usize) -> usize {
    text[..floor(text, offset)].encode_utf16().count()
}

/// The offset in `text` of a place counted in UTF-16 code units.
pub fn from_utf16(text: &str, units: usize) -> usize {
    utf8_offset(text, units)
}

fn utf8_offset(text: &str, units: usize) -> usize {
    let mut seen = 0;
    for (offset, character) in text.char_indices() {
        let next = seen + character.len_utf16();
        if next > units {
            return offset;
        }
        seen = next;
    }
    text.len()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_deletion_at_the_edge_of_a_line_reaches_the_next_one() {
        let over = super::over_line_break;
        assert_eq!(over("a\nb", 1, true), Some(2));
        assert_eq!(over("a\nb", 2, false), Some(1));
        assert_eq!(over("a\r\nb", 1, true), Some(3));
        assert_eq!(over("a\r\nb", 3, false), Some(1));
        assert_eq!(over("a\nb", 0, true), None);
        assert_eq!(over("a\nb", 0, false), None);
        assert_eq!(over("a\nb", 3, true), None);
        assert_eq!(over("é", 1, true), None);
    }

    #[test]
    fn the_caret_for_a_code_block_goes_past_its_fence() {
        let text = "Before.\n\n```rust\nfn main() {}\n```\n";
        assert_eq!(super::code_start(text, 9), 17);
        assert_eq!(&text[super::code_start(text, 9)..][..2], "fn");
        // Tildes and a fence that is set in open a block too.
        assert_eq!(super::code_start("~~~\ncode\n~~~", 0), 4);
        assert_eq!(super::code_start("- item\n\n  ```sh\n  ls\n  ```", 8), 16);
        // Code that is indented has no fence, and a fence may be all there is.
        assert_eq!(super::code_start("    code\nmore", 4), 4);
        assert_eq!(super::code_start("```rust", 0), 0);
        // A place past the end, or inside a character, is brought back.
        assert_eq!(super::code_start("é", 1), 0);
        assert_eq!(super::code_start("abc", 10), 3);
    }

    use super::*;

    fn caret(buffer: &Buffer) -> usize {
        assert_eq!(buffer.anchor(), buffer.head(), "nothing should be selected");
        buffer.head()
    }

    #[test]
    fn a_drawn_block_is_lined_up_with_its_marks_left_out() {
        let source = "**bold** and [a link](https://example.com/a) here";
        let drawn = "bold and a link here";
        let alignment = Alignment::new(source, drawn);
        assert_eq!(alignment.drawn_len(), drawn.len());
        // The b of bold is after the two stars, and the d before the closing two.
        assert_eq!(alignment.to_source(0), 2);
        assert_eq!(alignment.to_source(3), 5);
        // "a link" is inside the square brackets, and "here" after the address.
        assert_eq!(alignment.to_source(9), 14);
        assert_eq!(&source[alignment.to_source(16)..], "here");
        // The end of the drawn text is the end of the last word.
        assert_eq!(alignment.to_source(drawn.len()), source.len());
        // And back: a word found in the source is marked where it is drawn.
        let link = source.find("link").unwrap_or_default();
        let found = alignment.drawn_range(&(link..link + 4));
        assert_eq!(&drawn[found], "link");
        // Marks alone are drawn as nothing.
        assert!(alignment.drawn_range(&(0..2)).is_empty());
    }

    #[test]
    fn a_line_break_in_a_paragraph_lines_up_with_the_space_it_is_drawn_as() {
        let source = "one\ntwo  three";
        let drawn = "one two three";
        let alignment = Alignment::new(source, drawn);
        assert_eq!(alignment.to_source(3), 3);
        assert_eq!(alignment.to_source(4), 4);
        assert_eq!(&source[alignment.to_source(8)..], "three");
    }

    #[test]
    fn a_character_that_is_not_in_the_source_does_not_throw_the_rest_out() {
        let source = "fish &amp; chips, **twice**";
        let drawn = "fish & chips, twice";
        let alignment = Alignment::new(source, drawn);
        assert_eq!(&source[alignment.to_source(7)..], "chips, **twice**");
        assert_eq!(&source[alignment.to_source(14)..], "twice**");
        // Nothing of the drawn text is in the source at all: every character is at the
        // start, and nothing is out of range.
        let nothing = Alignment::new("---", "abc");
        assert_eq!(nothing.to_source(0), 0);
        assert_eq!(nothing.to_source(3), 0);
        assert_eq!(nothing.to_source(99), 0);
    }

    #[test]
    fn an_image_is_where_its_mark_begins() {
        let source = "See ![a cat](cat.png) there";
        let drawn = "See \u{fffc} there";
        let alignment = Alignment::new(source, drawn);
        assert_eq!(alignment.to_source(4), 4);
        assert_eq!(&source[alignment.to_source(8)..], "there");
    }

    #[test]
    fn a_block_drawn_as_its_source_lines_up_with_itself() {
        let alignment = Alignment::same(5);
        assert_eq!(alignment.to_source(0), 0);
        assert_eq!(alignment.to_source(5), 5);
        assert_eq!(alignment.to_source(9), 5);
        assert_eq!(alignment.drawn_range(&(1..3)), 1..3);
        assert_eq!(alignment.drawn_range(&(4..9)), 4..5);
        let empty = Alignment::same(0);
        assert_eq!(empty.to_source(0), 0);
        assert_eq!(empty.to_drawn(3), 0);
    }

    #[test]
    fn exact_spans_skip_hidden_addresses_and_decoded_entities() {
        let text = "[a](same)same &amp; é";
        let map = Alignment::from_segments(
            text,
            "asame & é",
            [
                (0..1, 1..2, true),
                (1..6, 9..14, true),
                (6..7, 14..19, false),
                (7..10, 19..22, true),
            ],
        );
        assert_eq!(map.to_source(1), 9);
        assert_eq!(map.to_source(6), 14);
        assert_eq!(map.to_source(7), 19);
        assert_eq!(map.to_source(10), text.len());
        assert_eq!(map.drawn_range(&(9..13)), 1..5);
    }

    #[test]
    fn the_word_and_the_line_at_an_offset() {
        let text = "one two\nthree é four\n";
        assert_eq!(word_at(text, 5), 4..7);
        assert_eq!(word_at(text, 3), 3..4);
        assert_eq!(line_at(text, 5), 0..7);
        assert_eq!(line_at(text, 7), 0..7);
        assert_eq!(line_at(text, 8), 8..21);
        // Inside the two bytes of the accented letter.
        assert_eq!(line_at(text, 15), 8..21);
        assert_eq!(line_at(text, text.len()), 22..22);
        assert_eq!(line_at("", 0), 0..0);
    }

    #[test]
    fn dragging_keeps_whole_words_and_lines_in_both_directions() -> std::io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("drag.md");
        std::fs::write(&path, "one café\r\ntwo three")?;
        let text = std::fs::read_to_string(path)?;
        let origin = word_at(&text, 6);
        assert_eq!(drag_selection(&text, &origin, 1, false), (0..9, true));
        assert_eq!(drag_selection(&text, &origin, 12, false), (4..14, false));
        assert_eq!(drag_selection(&text, &origin, 7, false), (4..9, false));
        assert_eq!(line_at(&text, 1), 0..9);
        assert_eq!(
            drag_selection(&text, &line_at(&text, 12), 1, true),
            (0..text.len(), true)
        );
        Ok(())
    }

    #[test]
    fn text_between_the_blocks_is_found() {
        // Footnote definitions after the last block, which the parser draws elsewhere.
        let text = "# Title\n\nA note.[^a]\n\n[^a]: The first.\n[^b]: The second.\n";
        let blocks = [0..7, 9..20];
        let found = uncovered(text, &blocks);
        assert_eq!(found, vec![22..56]);
        assert_eq!(
            &text[found[0].clone()],
            "[^a]: The first.\n[^b]: The second."
        );
        // One between two blocks, and one before the first.
        let text = "[^x]: Early.\n\nOne.\n\n  [^y]: Set in.\n\nTwo.";
        let found = uncovered(text, &[14..18, 37..41]);
        let found: Vec<&str> = found.into_iter().map(|range| &text[range]).collect();
        assert_eq!(found, ["[^x]: Early.", "[^y]: Set in."]);
        // Blank lines and a note with nothing outside its blocks have none.
        assert!(uncovered("One.\n\n \t\n\nTwo.\n\n", &[0..4, 10..14]).is_empty());
        assert!(uncovered("", &[]).is_empty());
        assert_eq!(uncovered("Only.", &[]), vec![0..5]);
        // Blocks that overlap, or reach past the end, take nothing twice.
        assert_eq!(
            uncovered("abc def", &[0..4, 1..3, 4..20]),
            Vec::<Range<usize>>::new()
        );
        // A gap that would cut a character is passed over rather than cut.
        assert!(uncovered("é", std::slice::from_ref(&(1..2))).is_empty());
    }

    #[test]
    fn typing_goes_in_at_the_caret_and_moves_it() {
        let mut buffer = Buffer::new("");
        for letter in ["n", "o", "t", "e"] {
            buffer.replace(None, letter);
        }
        assert_eq!(buffer.text(), "note");
        assert_eq!(caret(&buffer), 4);

        buffer.move_to(0, false);
        buffer.replace(None, "A ");
        assert_eq!(buffer.text(), "A note");
        assert_eq!(caret(&buffer), 2);
    }

    #[test]
    fn typing_replaces_what_is_selected() {
        let mut buffer = Buffer::new("one two three");
        buffer.select(4, 7);
        buffer.replace(None, "2");
        assert_eq!(buffer.text(), "one 2 three");
        assert_eq!(caret(&buffer), 5);

        // Selected backwards, the same text goes.
        buffer.select(11, 6);
        assert!(buffer.reversed());
        assert_eq!(buffer.selection(), 6..11);
        buffer.replace(None, "3");
        assert_eq!(buffer.text(), "one 2 3");
    }

    #[test]
    fn deleting_takes_a_whole_character_as_a_reader_sees_it() {
        // An e with a combining acute, a flag (two scalars) and a family (seven).
        let mut buffer = Buffer::new("e\u{301}🇬🇧👨‍👩‍👧");
        buffer.delete_backward();
        assert_eq!(buffer.text(), "e\u{301}🇬🇧");
        buffer.delete_backward();
        assert_eq!(buffer.text(), "e\u{301}");
        buffer.delete_backward();
        assert_eq!(buffer.text(), "");
        // Nothing left: neither direction does anything.
        buffer.delete_backward();
        buffer.delete_forward();
        assert_eq!(buffer.text(), "");

        let mut buffer = Buffer::new("🇬🇧ab");
        buffer.move_to(0, false);
        buffer.delete_forward();
        assert_eq!(buffer.text(), "ab");
        assert_eq!(caret(&buffer), 0);
    }

    #[test]
    fn deleting_with_a_selection_takes_the_selection_alone() {
        let mut buffer = Buffer::new("one two three");
        buffer.select(3, 7);
        buffer.delete_backward();
        assert_eq!(buffer.text(), "one three");
        assert_eq!(caret(&buffer), 3);

        buffer.select(3, 9);
        buffer.delete_forward();
        assert_eq!(buffer.text(), "one");
    }

    #[test]
    fn the_arrows_step_by_character_and_stop_at_the_ends() {
        let mut buffer = Buffer::new("a🇬🇧é");
        buffer.left(false);
        assert_eq!(caret(&buffer), 9, "before the é");
        buffer.left(false);
        assert_eq!(caret(&buffer), 1, "before the flag, not inside it");
        buffer.left(false);
        buffer.left(false);
        assert_eq!(caret(&buffer), 0);
        buffer.right(false);
        buffer.right(false);
        assert_eq!(caret(&buffer), 9);
        buffer.right(false);
        buffer.right(false);
        assert_eq!(caret(&buffer), buffer.len());
    }

    #[test]
    fn an_arrow_with_shift_stretches_the_selection_from_where_it_began() {
        let mut buffer = Buffer::new("hello");
        buffer.move_to(2, false);
        buffer.right(true);
        buffer.right(true);
        assert_eq!((buffer.anchor(), buffer.head()), (2, 4));
        buffer.left(true);
        buffer.left(true);
        buffer.left(true);
        assert_eq!((buffer.anchor(), buffer.head()), (2, 1));
        assert!(buffer.reversed());
        assert_eq!(buffer.selection(), 1..2);
    }

    #[test]
    fn an_arrow_without_shift_goes_to_the_end_of_the_selection_it_points_at() {
        let mut buffer = Buffer::new("hello");
        buffer.select(1, 4);
        buffer.left(false);
        assert_eq!(caret(&buffer), 1);
        buffer.select(1, 4);
        buffer.right(false);
        assert_eq!(caret(&buffer), 4);
        // The same whichever way it was selected.
        buffer.select(4, 1);
        buffer.right(false);
        assert_eq!(caret(&buffer), 4);
    }

    #[test]
    fn moving_by_word_goes_to_the_words_edges() {
        let mut buffer = Buffer::new("One two,  three.");
        buffer.word_left(false);
        assert_eq!(caret(&buffer), 10, "the start of three, past the full stop");
        buffer.word_left(false);
        assert_eq!(caret(&buffer), 4);
        buffer.word_left(false);
        buffer.word_left(false);
        assert_eq!(caret(&buffer), 0);
        buffer.word_right(false);
        assert_eq!(caret(&buffer), 3);
        buffer.word_right(true);
        assert_eq!(
            buffer.selection(),
            3..7,
            "the space and the word, not the comma"
        );
        buffer.word_right(false);
        buffer.word_right(false);
        assert_eq!(
            caret(&buffer),
            buffer.len(),
            "past the full stop, at the end"
        );
    }

    #[test]
    fn a_double_click_takes_the_word_or_the_run_between_words() {
        let buffer = Buffer::new("One two,  three");
        assert_eq!(buffer.word_at(0), 0..3);
        assert_eq!(buffer.word_at(2), 0..3);
        assert_eq!(buffer.word_at(5), 4..7);
        assert_eq!(buffer.word_at(7), 7..8, "the comma");
        assert_eq!(buffer.word_at(8), 8..10, "the two spaces together");
        assert_eq!(
            buffer.word_at(buffer.len()),
            10..15,
            "at the end, the last word"
        );
        assert_eq!(Buffer::new("").word_at(0), 0..0);
    }

    #[test]
    fn an_alignment_follows_a_source_that_stands_for_another() {
        // The source is the read view's text, where `[[b]]` is written `[b](x:b)`.
        let align = Alignment::new("a [b](x:b) c", "a b c");
        // In the note the link is five characters at 2; everything in it is its start.
        let to_note = |offset: usize| match offset {
            0..=2 => offset,
            3..=9 => 2,
            _ => offset - 3,
        };
        let mapped = align.mapped(to_note);
        assert_eq!(mapped.to_source(0), 0);
        assert_eq!(mapped.to_source(2), 2);
        assert_eq!(mapped.to_source(4), 8);
        assert_eq!(mapped.to_source(5), 9);
        // A map that goes backwards does not take the alignment backwards.
        let backwards = align.mapped(|offset| 10usize.saturating_sub(offset));
        assert!((0..5).all(|at| backwards.to_source(at) <= backwards.to_source(at + 1)));
    }

    #[test]
    fn a_long_address_loses_its_middle() {
        assert_eq!(shortened("short", 10), "short");
        assert_eq!(
            shortened("https://example.com/a/long/way/down", 15),
            "https:/…ay/down"
        );
        assert_eq!(
            shortened("https://example.com/a/long/way/down", 15)
                .chars()
                .count(),
            15
        );
        assert_eq!(shortened("ünïcödé text here", 8), "ünïc…ere");
        assert_eq!(shortened("abc", 2), "abc");
    }

    #[test]
    fn an_offset_inside_a_character_is_moved_back_to_its_start() {
        let mut buffer = Buffer::new("aé🇬🇧");
        // é is bytes 1 and 2.
        buffer.move_to(2, false);
        assert_eq!(caret(&buffer), 1);
        buffer.select(2, 400);
        assert_eq!((buffer.anchor(), buffer.head()), (1, buffer.len()));
        // A range whose ends split characters runs between the boundaries before them:
        // 2 falls back to 1 and 5, inside the flag, to 3, so it is the é that goes.
        buffer.replace(Some(2..5), "-");
        assert_eq!(buffer.text(), "a-🇬🇧");
    }

    #[test]
    fn offsets_convert_to_utf16_and_back() {
        // a: 1 byte, 1 unit. é: 2 bytes, 1 unit. 你: 3 bytes, 1 unit. 😀: 4 bytes, 2 units.
        let buffer = Buffer::new("aé你😀b");
        let bytes = [0, 1, 3, 6, 10, 11];
        let units = [0, 1, 2, 3, 5, 6];
        for (byte, unit) in bytes.into_iter().zip(units) {
            assert_eq!(buffer.to_utf16(byte), unit, "byte {byte}");
            assert_eq!(buffer.from_utf16(unit), byte, "unit {unit}");
        }
        assert_eq!(buffer.len_utf16(), 6);
        // Half way through the emoji's two units, and past the end.
        assert_eq!(buffer.from_utf16(4), 6);
        assert_eq!(buffer.from_utf16(99), buffer.len());
        assert_eq!(buffer.range_to_utf16(&(3..10)), 2..5);
        assert_eq!(buffer.range_from_utf16(&(2..5)), 3..10);
        // A range given backwards is empty, not inside out.
        let backwards = Range { start: 5, end: 2 };
        assert_eq!(buffer.range_from_utf16(&backwards), 10..10);
    }

    /// What macOS sends while a Pinyin input method composes "你好" after "A ": each
    /// stroke replaces the marked text with a longer one, then the choice commits.
    #[test]
    fn an_input_method_composes_in_place_and_then_commits() {
        let mut buffer = Buffer::new("A  B");
        buffer.move_to(2, false);

        buffer.replace_and_mark(None, "n", Some(1..1));
        assert_eq!(buffer.text(), "A n B");
        assert_eq!(buffer.marked(), Some(2..3));
        assert_eq!(caret(&buffer), 3);

        buffer.replace_and_mark(None, "ni", Some(2..2));
        buffer.replace_and_mark(None, "ni h", Some(4..4));
        buffer.replace_and_mark(None, "ni hao", Some(6..6));
        assert_eq!(buffer.text(), "A ni hao B");
        assert_eq!(buffer.marked(), Some(2..8));
        assert_eq!(caret(&buffer), 8);

        // The candidate window shows 你好; choosing it commits.
        buffer.replace(None, "你好");
        assert_eq!(buffer.text(), "A 你好 B");
        assert_eq!(buffer.marked(), None);
        assert_eq!(caret(&buffer), 8, "2 + two characters of three bytes");
        assert_eq!(buffer.to_utf16(buffer.head()), 4);
    }

    #[test]
    fn a_composition_replaces_the_selection_and_can_be_abandoned() {
        let mut buffer = Buffer::new("one two three");
        buffer.select(4, 7);
        buffer.replace_and_mark(None, "に", Some(1..1));
        assert_eq!(buffer.text(), "one に three");
        assert_eq!(buffer.marked(), Some(4..7));

        // Escape in the input method: it marks nothing, which takes the text away.
        buffer.replace_and_mark(None, "", None);
        assert_eq!(buffer.text(), "one  three");
        assert_eq!(buffer.marked(), None);
        assert_eq!(caret(&buffer), 4);
    }

    #[test]
    fn a_composition_can_be_left_as_it_stands() {
        let mut buffer = Buffer::new("");
        buffer.replace_and_mark(None, "´", Some(1..1));
        assert_eq!(buffer.marked(), Some(0..2));
        buffer.unmark();
        assert_eq!(buffer.text(), "´");
        assert_eq!(buffer.marked(), None);
        // The next thing typed goes after it and does not replace it.
        buffer.replace(None, "e");
        assert_eq!(buffer.text(), "´e");
    }

    /// A dead key: ⌥E then E. macOS marks the accent, then replaces it with the letter.
    #[test]
    fn a_dead_key_marks_the_accent_and_replaces_it_with_the_letter() {
        let mut buffer = Buffer::new("caf");
        buffer.replace_and_mark(None, "´", Some(1..1));
        assert_eq!(buffer.text(), "caf´");
        buffer.replace(None, "é");
        assert_eq!(buffer.text(), "café");
        assert_eq!(buffer.marked(), None);
    }

    #[test]
    fn the_selection_an_input_method_asks_for_is_inside_what_it_composed() {
        let mut buffer = Buffer::new("x");
        // Units, not bytes: the selection is after the first of two characters.
        buffer.replace_and_mark(None, "你好", Some(1..2));
        assert_eq!(buffer.text(), "x你好");
        assert_eq!((buffer.anchor(), buffer.head()), (4, 7));
        // One past the end of what was composed is held to its end.
        buffer.replace_and_mark(None, "ab", Some(9..9));
        assert_eq!(caret(&buffer), 3);
    }

    #[test]
    fn a_range_named_by_macos_wins_over_the_selection_and_the_composition() {
        // Press and hold a key: the accent menu replaces the letter already typed.
        let mut buffer = Buffer::new("cafe!");
        buffer.move_to(4, false);
        buffer.replace(Some(3..4), "é");
        assert_eq!(buffer.text(), "café!");
        assert_eq!(caret(&buffer), 5);
    }
}

/// Display the formatting around the caret, leaving other inline syntax
/// hidden. All offsets remain byte offsets into the shared editor buffer.
pub fn focused_markup(text: &str, caret: usize, heading: bool) -> Option<(String, Alignment)> {
    use pulldown_cmark::{Event, Options, Parser, Tag};
    if text.len() > 8192 {
        return None;
    }
    let mut hide = Vec::new();
    if heading {
        let hashes = text.bytes().take_while(|&b| b == b'#').count();
        if (1..=6).contains(&hashes) && text.as_bytes().get(hashes) == Some(&b' ') && caret > hashes
        {
            hide.push(0..hashes + 1);
        }
    }
    let options =
        Options::ENABLE_STRIKETHROUGH | Options::ENABLE_WIKILINKS | Options::ENABLE_FOOTNOTES;
    for (event, span) in Parser::new_ext(text, options).into_offset_iter() {
        if (span.start..=span.end).contains(&caret) {
            continue;
        }
        let chunk = &text[span.clone()];
        let (left, right) = match event {
            Event::Start(Tag::Link { .. }) if chunk.starts_with('<') && chunk.ends_with('>') => {
                (1, 1)
            }
            Event::InlineHtml(_) if matches!(chunk, "<kbd>" | "</kbd>") => {
                hide.push(span);
                continue;
            }
            Event::FootnoteReference(_) if chunk.starts_with("[^") => (2, 1),
            Event::Start(Tag::Emphasis) => (1, 1),
            Event::Start(Tag::Strong) => (2, 2),
            Event::Start(Tag::Strikethrough) => {
                let n = if chunk.starts_with("~~") { 2 } else { 1 };
                (n, n)
            }
            Event::Code(_) => {
                let n = chunk.bytes().take_while(|&b| b == b'`').count();
                (n, n)
            }
            Event::Start(Tag::Link { .. }) if chunk.starts_with("[[") && chunk.ends_with("]]") => {
                (chunk.find('|').map_or(2, |i| i + 1), 2)
            }
            Event::Start(Tag::Link { .. }) if chunk.starts_with('[') && chunk.ends_with(')') => {
                let Some(end) = chunk.find("](") else {
                    continue;
                };
                (1, chunk.len() - end)
            }
            _ => continue,
        };
        if left + right < chunk.len() && left > 0 {
            hide.push(span.start..span.start + left);
            hide.push(span.end - right..span.end);
        }
    }
    if hide.is_empty() {
        return None;
    }
    hide.sort_unstable_by_key(|r| r.start);
    let mut output = String::new();
    let mut segments = Vec::new();
    let mut cursor = 0;
    for r in hide
        .into_iter()
        .chain(std::iter::once(text.len()..text.len()))
    {
        if cursor < r.start {
            let start = output.len();
            output.push_str(text.get(cursor..r.start)?);
            segments.push((start..output.len(), cursor..r.start, true));
        }
        cursor = cursor.max(r.end);
    }
    let map = Alignment::from_segments(text, &output, segments);
    Some((output, map))
}

#[cfg(test)]
mod focused_tests {
    use super::*;
    #[test]
    fn only_the_active_marks_show_and_offsets_still_address_the_original()
    -> std::result::Result<(), &'static str> {
        let text = "**same** and *same* 🐈 [site](https://example.org) [[Note]]";
        let (drawn, map) = focused_markup(text, 3, false).ok_or("missing mapping")?;
        assert_eq!(drawn, "**same** and same 🐈 site Note");
        for (i, c) in drawn.char_indices() {
            let at = map.to_source(i);
            assert_eq!(text[at..].chars().next(), Some(c));
            assert_eq!(map.to_drawn(at), i);
        }
        let (keys, _) = focused_markup("Tap <kbd>E</kbd> <https://example.com>", 0, false)
            .ok_or("missing keys")?;
        assert_eq!(keys, "Tap E https://example.com");
        let (title, map) = focused_markup("## René", 5, true).ok_or("missing title")?;
        assert_eq!(title, "René");
        assert_eq!(map.to_source(0), 3);
        Ok(())
    }
}

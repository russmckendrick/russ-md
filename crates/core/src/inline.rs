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
    use super::*;

    fn caret(buffer: &Buffer) -> usize {
        assert_eq!(buffer.anchor(), buffer.head(), "nothing should be selected");
        buffer.head()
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

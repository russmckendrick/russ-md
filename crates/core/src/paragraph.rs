//! Which paragraph is being written, so that the others can step back (the plan, section
//! 3.41). The app and the terminal version both ask here, so that the same lines are at
//! full strength in both, and in Source as in Inline.
//!
//! A paragraph is what markdown makes a block of: lines with none empty between them, a
//! heading by itself, all of a list, a fenced block or the front matter. It is found by
//! going out from the caret, so that a long note is not read for it. Nothing here touches
//! the disk or an editor.

use std::ops::Range;

use crate::inline::floor;
use crate::markdown::Scan;

/// How much of its strength the text of the other paragraphs keeps.
pub const DIMMED: f32 = 0.38;

/// The lines being written: those of the paragraph the caret is in, or of every paragraph
/// that some of the selection is in, from where the first begins to where the last ends.
/// The line break that ends them is not in it.
pub fn at(text: &str, scan: &Scan, selection: &Range<usize>) -> Range<usize> {
    let from = floor(text, selection.start);
    let mut to = floor(text, selection.end).max(from);
    // A whole line that is selected ends where the next one begins, which is not in it.
    if to > from && text[..to].ends_with('\n') {
        to -= 1;
    }
    let literal = literal_bytes(text, scan, from, to);
    let first = around(text, from, &literal);
    if (first.start..=first.end).contains(&to) {
        return first;
    }
    first.start..around(text, to, &literal).end
}

/// The blocks the ends of a selection may be in, and those beside them, that are not read
/// as markdown. A line is counted once however many there are.
fn literal_bytes(text: &str, scan: &Scan, from: usize, to: usize) -> Vec<Range<usize>> {
    let lines = scan.literal_lines();
    if lines.is_empty() {
        return Vec::new();
    }
    let breaks = |part: &str| part.bytes().filter(|byte| *byte == b'\n').count();
    let here = breaks(&text[..from]);
    let there = here + breaks(&text[from..to]);
    // The nearest before the first line and the nearest after the last, and any between:
    // a list or a paragraph stops at them.
    let first = lines.partition_point(|block| block.end <= here);
    let last = lines.partition_point(|block| block.start <= there);
    let near = &lines[first.saturating_sub(1)..(last + 1).min(lines.len())];
    let start_of = |line: usize| {
        let mut at = line_at(text, from).start;
        for _ in line..here {
            at = line_at(text, at - 1).start;
        }
        for _ in here..line {
            at = (line_at(text, at).end + 1).min(text.len());
        }
        at
    };
    near.iter()
        .map(|block| {
            let start = start_of(block.start);
            let mut end = start;
            for line in block.clone() {
                let line_end = line_at(text, end).end;
                end = if line + 1 == block.end {
                    line_end
                } else {
                    (line_end + 1).min(text.len())
                };
            }
            start..end
        })
        .collect()
}

/// The paragraph the line at `offset` is in, or that line alone when it is empty.
fn around(text: &str, offset: usize, literal: &[Range<usize>]) -> Range<usize> {
    let mut whole = lines_around(text, offset, literal);
    if text[whole.clone()].trim().is_empty() || is_literal(&whole, literal) {
        return whole;
    }
    // The items of a list can have empty lines between them, and what is under an item.
    let Some(mut kind) = list(&text[whole.clone()]) else {
        return whole;
    };
    while let Some(above) = beside(text, &whole, false, literal) {
        match (kind, list(&text[above.clone()])) {
            (_, None) => break,
            (Part::Under, Some(found)) => kind = found,
            (Part::Item(_), Some(Part::Under)) => {}
            (Part::Item(mark), Some(Part::Item(other))) if mark == other => {}
            _ => break,
        }
        whole.start = above.start;
    }
    // Lines that are set in belong to nothing without an item over them.
    if kind == Part::Under {
        return lines_around(text, offset, literal);
    }
    while let Some(below) = beside(text, &whole, true, literal) {
        match list(&text[below.clone()]) {
            Some(Part::Under) => {}
            Some(found) if found == kind => {}
            _ => break,
        }
        whole.end = below.end;
    }
    whole
}

/// What a run of lines is to a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    /// It begins with an item, with this mark. Another mark is another list.
    Item(u8),
    /// It is set in, as what is under an item is.
    Under,
}

fn list(lines: &str) -> Option<Part> {
    let set_in = lines.starts_with("  ") || lines.starts_with('\t');
    if set_in {
        return Some(Part::Under);
    }
    let line = lines.lines().next()?.trim_start();
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let mark = *line.as_bytes().get(digits)?;
    let is_mark = match mark {
        b'-' | b'*' | b'+' => digits == 0,
        b'.' | b')' => (1..=9).contains(&digits),
        _ => false,
    };
    let ends = matches!(line.as_bytes().get(digits + 1), None | Some(b' ' | b'\t'));
    (is_mark && ends).then_some(Part::Item(mark))
}

/// The run of lines over or under `whole`, past the empty lines between them.
fn beside(
    text: &str,
    whole: &Range<usize>,
    below: bool,
    literal: &[Range<usize>],
) -> Option<Range<usize>> {
    let mut line = whole.clone();
    loop {
        line = next_line(text, &line, below)?;
        if !text[line.clone()].trim().is_empty() {
            let found = lines_around(text, line.start, literal);
            return (!is_literal(&found, literal)).then_some(found);
        }
    }
}

/// The line that `offset` is on, up to the break that ends it. A `\r` before that is in it,
/// so that the byte after the end is always where the next line begins.
fn line_at(text: &str, offset: usize) -> Range<usize> {
    let offset = floor(text, offset);
    let start = text[..offset].rfind('\n').map_or(0, |at| at + 1);
    let end = text[offset..]
        .find('\n')
        .map_or(text.len(), |at| offset + at);
    start..end
}

fn next_line(text: &str, line: &Range<usize>, below: bool) -> Option<Range<usize>> {
    if below {
        (line.end < text.len()).then(|| line_at(text, line.end + 1))
    } else {
        (line.start > 0).then(|| line_at(text, line.start - 1))
    }
}

fn is_literal(lines: &Range<usize>, literal: &[Range<usize>]) -> bool {
    literal
        .iter()
        .any(|block| block.start <= lines.start && lines.start <= block.end)
}

/// The lines with none empty between them that `offset` is in: a heading by itself, and a
/// block that is not markdown whole.
fn lines_around(text: &str, offset: usize, literal: &[Range<usize>]) -> Range<usize> {
    let line = line_at(text, offset);
    if let Some(block) = literal
        .iter()
        .find(|block| block.start <= line.start && line.start <= block.end)
    {
        return block.clone();
    }
    let alone = |line: &Range<usize>| {
        let written = &text[line.clone()];
        written.trim().is_empty() || is_heading(written) || is_literal(line, literal)
    };
    if alone(&line) {
        return line;
    }
    let mut whole = line;
    while let Some(above) = next_line(text, &whole, false).filter(|above| !alone(above)) {
        whole.start = above.start;
    }
    while let Some(below) = next_line(text, &whole, true).filter(|below| !alone(below)) {
        whole.end = below.end;
    }
    whole
}

fn is_heading(line: &str) -> bool {
    let line = line.trim_end();
    let marks = line.trim_start_matches(' ');
    let level = marks.bytes().take_while(|byte| *byte == b'#').count();
    line.len() - marks.len() < 4
        && (1..=6).contains(&level)
        && matches!(marks.as_bytes().get(level), None | Some(b' ' | b'\t'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::scan;

    /// What is at full strength with the caret at the `|`, or with what is between two of
    /// them selected.
    fn lit(marked: &str) -> String {
        let from = marked.find('|').unwrap_or(0);
        let text = marked.replacen('|', "", 1);
        let to = text.find('|').unwrap_or(from);
        let text = text.replacen('|', "", 1);
        text[at(&text, &scan(&text), &(from..to))].to_owned()
    }

    #[test]
    fn a_paragraph_is_the_lines_with_none_empty_between_them() {
        let note = "# Plan\n\nOne line\nand an|other.\n\nThe next.\n";
        assert_eq!(lit(note), "One line\nand another.");
        assert_eq!(lit("|One.\n\nTwo."), "One.");
        assert_eq!(lit("One.\n\nTwo.|"), "Two.");
        assert_eq!(lit("One.|\n\nTwo."), "One.");
        // A line that only looks empty is empty.
        assert_eq!(lit("One.\n  \t\nTw|o."), "Two.");
        assert_eq!(lit("|"), "");
    }

    #[test]
    fn an_empty_line_is_by_itself_so_that_a_new_paragraph_starts_alone() {
        assert_eq!(lit("One.\n\n|"), "");
        assert_eq!(lit("One.\n|\nTwo."), "");
        assert_eq!(lit("- one\n|\n- two"), "");
    }

    #[test]
    fn a_heading_is_by_itself_whatever_is_beside_it() {
        assert_eq!(lit("# Pl|an\nWritten under it."), "# Plan");
        assert_eq!(lit("# Plan\nWritten un|der it."), "Written under it.");
        assert_eq!(lit("Before.\n## Next\nAf|ter."), "After.");
        // A tag is not a heading, and nor are seven marks.
        assert_eq!(lit("#tag|\nand more"), "#tag\nand more");
        assert_eq!(lit("####### no|\nand more"), "####### no\nand more");
    }

    #[test]
    fn a_list_is_whole_with_or_without_empty_lines_in_it() {
        assert_eq!(lit("Before.\n\n- one\n- t|wo\n\nAfter."), "- one\n- two");
        let loose = "Before.\n\n- one\n\n  more of it\n\n- tw|o\n\n- three\n\nAfter.";
        let whole = "- one\n\n  more of it\n\n- two\n\n- three";
        assert_eq!(lit(loose), whole);
        assert_eq!(
            lit(&loose.replace("tw|o", "two").replace("more", "mo|re")),
            whole
        );
        // Another kind of mark is another list, and numbers are one kind.
        assert_eq!(lit("- one\n\n1. t|wo\n\n2. three"), "1. two\n\n2. three");
        // Set in with nothing over it, it is a paragraph.
        assert_eq!(lit("One.\n\n    co|de\n\nTwo."), "    code");
        // Emphasis, a rule and a date are not items.
        assert_eq!(lit("*o*ne|\n\n*two*"), "*o*ne");
        assert_eq!(lit("2026 w|as\n\n2027 is"), "2026 was");
    }

    #[test]
    fn a_fenced_block_and_the_front_matter_are_whole() {
        let note = "---\ntags: [a]\n\ntitle: b\n---\nText.\n\n```rust\nfn a() {}\n\nfn b|() {}\n```\nAfter.";
        assert_eq!(lit(note), "```rust\nfn a() {}\n\nfn b() {}\n```");
        assert_eq!(
            lit(&note.replace('|', "").replace("tags", "ta|gs")),
            "---\ntags: [a]\n\ntitle: b\n---"
        );
        // What touches one is not in it.
        assert_eq!(
            lit(&note.replace('|', "").replace("Text", "Te|xt")),
            "Text."
        );
        assert_eq!(
            lit(&note.replace('|', "").replace("After", "Af|ter")),
            "After."
        );
        // Nor is a block in the list before it.
        assert_eq!(lit("- on|e\n\n```\n- two\n```\n\n- three"), "- one");
        // One that was never closed goes on to the end.
        assert_eq!(lit("One.\n\n```\na\n\nb|"), "```\na\n\nb");
    }

    #[test]
    fn a_selection_has_every_paragraph_it_touches() {
        let note = "One.\n\nT|wo\nmore.\n\nThr|ee.\n\nFour.";
        assert_eq!(lit(note), "Two\nmore.\n\nThree.");
        // A paragraph selected with its line break ends where the next line begins.
        assert_eq!(lit("One.\n\n|Two.\n|\nThree."), "Two.");
        assert_eq!(lit("|One.\n|Two."), "One.\nTwo.");
    }

    #[test]
    fn letters_of_several_bytes_and_the_end_of_the_text_are_no_trouble() {
        assert_eq!(lit("Café.\n\nÉt|é 🏖️\nnaïve.\n"), "Été 🏖️\nnaïve.");
        let text = "é";
        assert_eq!(at(text, &scan(text), &(1..9)), 0..2);
        // A file with both kinds of line end keeps them while it is written in.
        assert_eq!(
            lit("One.\r\n\r\nTw|o\r\nmore.\r\n\nThree."),
            "Two\r\nmore.\r"
        );
    }
}

//! What a line is: a heading, an item of a list, or a quotation. Each is a mark at the
//! start of the line, and choosing the one that a line has already takes it off, so that
//! the line is a paragraph again.
//!
//! What a line becomes can change what the line beside it is read as. A paragraph straight
//! under an item is part of that item, and a line of dashes straight under a paragraph
//! makes a heading of it. An empty line goes between them where that would happen.

use std::borrow::Cow;
use std::ops::Range;

use super::{Change, Edit, in_code, moved, prefix, sound};
use crate::callout::Callout;
use crate::table;

/// What the lines of a selection can be made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    /// `# `, and as many more as its level.
    Heading(u8),
    /// `- `
    Bulleted,
    /// `1. `
    Numbered,
    /// `> `
    Quotation,
}

/// A line of the note and what it is now.
struct Row<'a> {
    number: usize,
    start: usize,
    /// Without its line ending.
    text: &'a str,
    /// The end of any quotation marks and the space after them.
    quoted: usize,
    /// The end of the indentation after those.
    lead: usize,
    /// The end of a list's marker, without a todo's box. `lead` if there is none.
    marker: usize,
    /// Where the line's own words begin.
    words: usize,
    level: u8,
    /// The line of `=` or `-` under it that makes it a heading.
    underline: Option<Range<usize>>,
}

impl Row<'_> {
    fn is_blank(&self) -> bool {
        self.text[self.quoted..].trim().is_empty()
    }

    fn is_item(&self) -> bool {
        self.marker > self.lead
    }

    fn is_numbered(&self) -> bool {
        self.is_item() && self.text.as_bytes()[self.lead].is_ascii_digit()
    }

    fn is_todo(&self) -> bool {
        self.is_item() && self.words > self.marker
    }

    fn is(&self, block: Block) -> bool {
        match block {
            Block::Heading(level) => self.level == level,
            Block::Bulleted => self.is_item() && !self.is_numbered() && !self.is_todo(),
            Block::Numbered => self.is_numbered() && !self.is_todo(),
            Block::Quotation => self.quoted > 0,
        }
    }

    /// Words that would run on into a paragraph, an item or a quotation above them.
    fn runs_on(&self) -> bool {
        !self.is_blank() && self.quoted == 0 && !self.is_item() && self.level == 0 && {
            let text = self.text.trim_start();
            !(text.starts_with("```")
                || text.starts_with("~~~")
                || text.starts_with("$$")
                || text.starts_with('|')
                || is_rule(text))
        }
    }

    fn at(&self, offset: usize) -> usize {
        self.start + offset
    }
}

pub(super) fn is_rule(text: &str) -> bool {
    let marks: Vec<char> = text.chars().filter(|c| !c.is_whitespace()).collect();
    marks.len() >= 3
        && matches!(marks[0], '-' | '*' | '_')
        && marks.iter().all(|mark| *mark == marks[0])
}

/// The level that a line of `=` or `-` gives the paragraph above it.
fn underlines(text: &str) -> Option<u8> {
    let sign = text.trim();
    let level = match sign.bytes().next()? {
        b'=' => 1,
        b'-' => 2,
        _ => return None,
    };
    let first = sign.as_bytes()[0];
    (text.len() - text.trim_start().len() <= 3 && sign.bytes().all(|byte| byte == first))
        .then_some(level)
}

fn rows(text: &str) -> Vec<Row<'_>> {
    let mut start = 0;
    let mut rows: Vec<Row<'_>> = text
        .split('\n')
        .enumerate()
        .map(|(number, line)| {
            let written = line.strip_suffix('\r').unwrap_or(line);
            let own = prefix(written);
            let quoted = written[..own.lead].rfind('>').map_or(0, |at| {
                at + 1 + usize::from(written[at + 1..].starts_with(' '))
            });
            let level = if own.marker == own.lead && own.text > own.lead {
                let hashes = written[own.lead..]
                    .bytes()
                    .take_while(|byte| *byte == b'#')
                    .count();
                u8::try_from(hashes).unwrap_or(0)
            } else {
                0
            };
            let row = Row {
                number,
                start,
                text: written,
                quoted,
                lead: own.lead,
                marker: own.marker,
                words: own.text,
                level,
                underline: None,
            };
            start += line.len() + 1;
            row
        })
        .collect();
    for at in 1..rows.len() {
        let below = &rows[at];
        let line = below.text;
        let underline = rows[at - 1].start + rows[at - 1].text.len()..below.start + line.len();
        if below.quoted == 0
            && let Some(level) = underlines(line)
            && let above = &mut rows[at - 1]
            && above.runs_on()
        {
            above.level = level;
            above.underline = Some(underline);
        }
    }
    rows
}

/// Which rows a selection is on: the first and the last.
fn touched(rows: &[Row<'_>], selection: &Range<usize>) -> Range<usize> {
    let on = |offset: usize| {
        rows.partition_point(|row| row.start <= offset)
            .saturating_sub(1)
    };
    let first = on(selection.start);
    let mut last = on(selection.end);
    // A selection that ends at the very start of a line does not touch it.
    if last > first && selection.end == rows[last].start {
        last -= 1;
    }
    first..last + 1
}

/// The rows of `selection` that can be made something else.
fn chosen<'a, 'b>(
    text: &str,
    rows: &'b [Row<'a>],
    selection: &Range<usize>,
    code_blocks: &[Range<usize>],
) -> Vec<&'b Row<'a>> {
    let on = &rows[touched(rows, selection)];
    let one = on.len() == 1;
    on.iter()
        .filter(|row| one || !row.is_blank())
        .filter(|row| {
            !in_code(
                &super::Line {
                    start: row.start,
                    text: row.text,
                    number: row.number,
                },
                code_blocks,
            )
        })
        // The line under a heading, and not a line of its own.
        .filter(|row| {
            row.number == 0
                || rows[row.number - 1]
                    .underline
                    .as_ref()
                    .is_none_or(|underline| underline.end != row.start + row.text.len())
        })
        .filter(|row| !table::is_in_table(text, row.start))
        .collect()
}

/// Whether there are lines in the selection that can be something else, what all of them
/// are, and whether they are todos.
pub(super) fn blocks(
    text: &str,
    selection: &Range<usize>,
    code_blocks: &[Range<usize>],
) -> (bool, Vec<Block>, bool) {
    let rows = rows(text);
    let chosen = chosen(text, &rows, selection, code_blocks);
    if chosen.is_empty() {
        return (false, Vec::new(), false);
    }
    let all = |block: Block| chosen.iter().all(|row| row.is(block));
    let blocks = (1..=6)
        .map(Block::Heading)
        .chain([Block::Bulleted, Block::Numbered, Block::Quotation])
        .filter(|block| all(*block))
        .collect();
    (true, blocks, chosen.iter().all(|row| row.is_todo()))
}

/// Makes the lines that the selection touches headings, items or a quotation, or takes
/// that off them when all of them are that already. What they are otherwise goes, but a
/// quotation keeps what is in it: a list can be quoted.
///
/// `None` if there is nothing to change: every line touched is in a code block or a table.
pub fn toggle_block(
    text: &str,
    selection: Range<usize>,
    block: Block,
    code_blocks: &[Range<usize>],
) -> Option<Change> {
    let selection = sound(text, selection)?;
    let rows = rows(text);
    let chosen = chosen(text, &rows, &selection, code_blocks);
    let (first, last) = (chosen.first()?.number, chosen.last()?.number);
    let on = !chosen.iter().all(|row| row.is(block));
    let ending = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let is_callout = block == Block::Quotation && callout(&rows, first).is_some();
    let mut edits = match block {
        Block::Quotation if on => quoted(&rows[first..=last]),
        Block::Quotation => unquoted(&rows, first, last),
        _ => remade(&rows, &chosen, on.then_some(block)),
    };
    let empty = |row: &Row<'_>| {
        // Inside a quotation that stays, an empty line has its mark.
        let quote = if block == Block::Quotation {
            0
        } else {
            row.quoted
        };
        row.text[..quote].trim_end().to_owned()
    };
    let row = &rows[first];
    if !on
        && let Some(above) = first.checked_sub(1).map(|at| &rows[at])
        && !above.is_blank()
        && (above.is_item()
            || above.lead > above.quoted
            || above.quoted > row.quoted
            || (block == Block::Quotation && above.quoted > 0 && !is_callout))
    {
        edits.push(edit(row.start..row.start, empty(row) + ending));
    }
    let row = &rows[last];
    let (end, next) = match &row.underline {
        Some(underline) => (underline.end, last + 2),
        None => (row.at(row.text.len()), last + 1),
    };
    if let Some(below) = rows.get(next) {
        // Words that were a paragraph of their own would be part of the item.
        let joined = on
            && !matches!(block, Block::Heading(_))
            && !row.is_item()
            && (row.quoted == 0 || block != Block::Quotation)
            && below.runs_on();
        // After a paragraph, numbers that do not begin at 1 are read as words.
        let number = &below.text[below.lead..];
        let numbered =
            !on && below.is_numbered() && !number.starts_with("1.") && !number.starts_with("1)");
        let ruled = !on && underlines(below.text).is_some();
        if joined || numbered || ruled {
            edits.push(edit(end..end, ending.to_owned() + &empty(row)));
        }
    }
    // What is put in at a place goes before what is taken out from there on, and an empty
    // line before both.
    edits.sort_by_key(|edit| (edit.range.start, edit.range.end, !edit.with.ends_with('\n')));
    let select = moved(selection.start, &edits, true)..moved(selection.end, &edits, true);
    let change = super::change(text, &edits, select.start..select.end.max(select.start))?;
    (text.get(change.range.clone())? != change.with).then_some(change)
}

fn edit(range: Range<usize>, with: impl Into<Cow<'static, str>>) -> Edit {
    Edit {
        range,
        with: with.into(),
    }
}

/// A quotation mark before each line. Empty lines among them have one too, so that it is
/// one quotation.
fn quoted(rows: &[Row<'_>]) -> Vec<Edit> {
    rows.iter()
        .filter(|row| row.quoted == 0)
        .map(|row| {
            let mark = if row.is_blank() && rows.len() > 1 {
                ">"
            } else {
                "> "
            };
            edit(row.start..row.start, mark)
        })
        .collect()
}

/// The lines of the callout that row `at` is in, if it is in one.
fn callout(rows: &[Row<'_>], at: usize) -> Option<Range<usize>> {
    let is_quoted = |row: &&Row<'_>| row.quoted > 0;
    let start = at - rows[..at].iter().rev().take_while(is_quoted).count();
    let end = at + rows[at..].iter().take_while(is_quoted).count();
    let kind = &rows[start];
    Callout::from_marker(&kind.text[kind.quoted..]).map(|_| start..end)
}

/// The outer quotation mark off each line. A callout is a quotation with its kind on the
/// first line, and is nothing without it, so all of it is taken.
fn unquoted(rows: &[Row<'_>], first: usize, last: usize) -> Vec<Edit> {
    let callout = callout(rows, first);
    let lines = callout.clone().unwrap_or(first..last + 1);
    let mut edits = Vec::new();
    for row in &rows[lines] {
        if callout
            .as_ref()
            .is_some_and(|lines| lines.start == row.number)
        {
            let next = rows
                .get(row.number + 1)
                .map_or(row.at(row.text.len()), |next| next.start);
            edits.push(edit(row.start..next, ""));
        } else if let Some(at) = row.text[..row.quoted].find('>') {
            let space = usize::from(row.text[at + 1..].starts_with(' '));
            edits.push(edit(row.start..row.at(at + 1 + space), ""));
        }
    }
    edits
}

/// Each of `chosen` made what `block` says, or a paragraph. What is under an item moves with
/// the item's words, so that it stays under them.
fn remade(rows: &[Row<'_>], chosen: &[&Row<'_>], block: Option<Block>) -> Vec<Edit> {
    let mut edits = Vec::new();
    let is_list = matches!(block, Some(Block::Bulleted | Block::Numbered));
    let (Some(first), Some(last)) = (chosen.first(), chosen.last()) else {
        return edits;
    };
    // The items that the line is under: where the words of each began, and how far they
    // have moved.
    let mut over: Vec<(usize, isize)> = Vec::new();
    // The indentation of each list that the line is in, and the number it has come to.
    let mut counts: Vec<(usize, usize)> = Vec::new();
    for row in &rows[first.number..] {
        let indent = row.lead - row.quoted;
        if !row.is_blank() {
            over.retain(|(words, _)| indent >= *words);
        }
        if over.is_empty() && row.number > last.number {
            break;
        }
        let shift = over.last().map_or(0, |(_, by)| *by);
        let is_chosen = chosen.iter().any(|chosen| chosen.number == row.number);
        let stays_put = !is_chosen || (is_list && row.is_item());
        if stays_put && !row.is_blank() {
            edits.extend(indented(row, shift));
        }
        if !is_chosen {
            continue;
        }
        let mark = match block {
            Some(Block::Heading(level)) => "#".repeat(usize::from(level.clamp(1, 6))) + " ",
            Some(Block::Bulleted) => "- ".to_owned(),
            Some(Block::Numbered) => {
                counts.retain(|(at, _)| *at <= indent);
                let number = match counts.last() {
                    Some((at, number)) if *at == indent => number + 1,
                    _ => number_above(rows, row) + 1,
                };
                counts.retain(|(at, _)| *at < indent);
                counts.push((indent, number));
                format!("{number}. ")
            }
            Some(Block::Quotation) | None => String::new(),
        };
        if row.is_item() {
            let words = row.marker - row.quoted;
            let now = if is_list {
                indent.saturating_add_signed(shift) + mark.len()
            } else {
                0
            };
            over.push((words, now as isize - words as isize));
        }
        let from = if stays_put { row.lead } else { row.quoted };
        edits.push(edit(row.at(from)..row.at(row.words), mark));
        if let Some(underline) = &row.underline {
            edits.push(edit(underline.clone(), ""));
        }
    }
    edits
}

/// The indentation of `row` made longer or shorter. One with a tab in it is left alone.
fn indented(row: &Row<'_>, by: isize) -> Option<Edit> {
    let at = row.at(row.quoted);
    let blanks = &row.text[row.quoted..row.lead];
    if by == 0 || blanks.contains('\t') {
        return None;
    }
    if by > 0 {
        return Some(edit(at..at, " ".repeat(by.unsigned_abs())));
    }
    let less = by.unsigned_abs().min(blanks.len());
    (less > 0).then(|| edit(at..at + less, ""))
}

/// The number of the item that `row` comes after in a list, or 0.
fn number_above(rows: &[Row<'_>], row: &Row<'_>) -> usize {
    let indent = row.lead - row.quoted;
    rows[..row.number]
        .iter()
        .rev()
        .take_while(|above| !above.is_blank())
        // What is under an item is passed over.
        .find(|above| above.lead - above.quoted <= indent)
        .filter(|above| above.is_numbered() && above.lead - above.quoted == indent)
        .and_then(|above| {
            let digits = above.text[above.lead..].bytes();
            let count = digits.take_while(u8::is_ascii_digit).count();
            above.text[above.lead..above.lead + count].parse().ok()
        })
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown;

    /// The note with `‹` and `›` round what is selected, or `|` at the caret, before and
    /// after.
    fn made(block: Block, note: &str) -> String {
        let (start, end) = match (note.find('‹'), note.find('›')) {
            (Some(start), Some(end)) => (start, end - '‹'.len_utf8()),
            _ => {
                let caret = note.find('|').unwrap_or(note.len());
                (caret, caret)
            }
        };
        let text = match note.contains('‹') {
            true => note.replace(['‹', '›'], ""),
            false => note.replace('|', ""),
        };
        let literal = markdown::scan(&text).literal_lines();
        let Some(change) = toggle_block(&text, start..end, block, &literal) else {
            return "nothing".to_owned();
        };
        let mut new = text;
        new.replace_range(change.range, &change.with);
        if change.select.is_empty() {
            new.insert(change.select.start, '|');
        } else {
            new.insert(change.select.end, '›');
            new.insert(change.select.start, '‹');
        }
        new
    }

    #[test]
    fn a_line_is_a_heading_and_a_paragraph_again() {
        let h2 = |note| made(Block::Heading(2), note);
        assert_eq!(h2("a ‹big› plan"), "## a ‹big› plan");
        assert_eq!(h2("‹a› plan"), "## ‹a› plan");
        assert_eq!(h2("## a ‹big› plan"), "a ‹big› plan");
        assert_eq!(h2("# a ‹big› plan"), "## a ‹big› plan");
        assert_eq!(h2("- [x] a| plan"), "## a| plan");
        assert_eq!(h2("  3. a| plan"), "## a| plan");
        assert_eq!(h2("> a| plan"), "> ## a| plan");
        assert_eq!(h2("|"), "## |");
        assert_eq!(h2("‹one\n\ntwo›"), "## ‹one\n\n## two›");
        // Under a line of dashes or equals signs.
        assert_eq!(h2("a| plan\n---\nmore"), "a| plan\nmore");
        assert_eq!(h2("a| plan\n===\nmore"), "## a| plan\nmore");
        assert_eq!(h2("```\na|\n```"), "nothing");
        assert_eq!(h2("a| \r\nb"), "## a| \r\nb");
    }

    #[test]
    fn lines_are_a_list_and_paragraphs_again() {
        let (list, numbers) = (
            |note| made(Block::Bulleted, note),
            |note| made(Block::Numbered, note),
        );
        assert_eq!(list("‹one\ntwo›"), "- ‹one\n- two›");
        assert_eq!(list("- ‹one\n- two›"), "‹one\ntwo›");
        assert_eq!(list("- [ ] ‹one›"), "- ‹one›");
        assert_eq!(list("## ‹one›"), "- ‹one›");
        assert_eq!(list("* o|ne"), "o|ne");
        assert_eq!(list("> o|ne"), "> - o|ne");
        assert_eq!(
            numbers("‹one\n\ntwo\nthree›"),
            "1. ‹one\n\n2. two\n3. three›"
        );
        assert_eq!(numbers("- ‹one\n- two›"), "1. ‹one\n2. two›");
        assert_eq!(
            numbers("1. one\n2. two\nth|ree"),
            "1. one\n2. two\n3. th|ree"
        );
        assert_eq!(numbers("1. o|ne"), "o|ne");
    }

    #[test]
    fn what_is_under_an_item_stays_under_it() {
        let numbers = |note| made(Block::Numbered, note);
        assert_eq!(
            numbers("- o|ne\n  - in\n\n    more\n- two"),
            "1. o|ne\n   - in\n\n     more\n- two"
        );
        assert_eq!(
            numbers("- ‹one\n  - in\n    - deep\n- two›"),
            "1. ‹one\n   1. in\n      1. deep\n2. two›"
        );
        assert_eq!(
            made(Block::Bulleted, "10. o|ne\n    - in"),
            "- o|ne\n  - in"
        );
        assert_eq!(
            made(Block::Bulleted, "- o|ne\n  - in\n    - deep"),
            "o|ne\n- in\n  - deep"
        );
    }

    #[test]
    fn a_line_is_kept_apart_from_what_is_beside_it() {
        let list = |note| made(Block::Bulleted, note);
        // What is under an item would be part of it.
        assert_eq!(list("o|ne\ntwo"), "- o|ne\n\ntwo");
        assert_eq!(list("# o|ne\ntwo"), "- o|ne\n\ntwo");
        assert_eq!(list("- one\n- t|wo\n- three"), "- one\n\nt|wo\n- three");
        assert_eq!(
            made(Block::Numbered, "1. one\n2. t|wo\n3. three"),
            "1. one\n\nt|wo\n\n3. three"
        );
        assert_eq!(made(Block::Heading(1), "- one\n# t|wo"), "- one\n\nt|wo");
        // A line of dashes under a paragraph makes a heading of it.
        assert_eq!(made(Block::Heading(1), "# o|ne\n---"), "o|ne\n\n---");
        assert_eq!(list("> - a\n> - b|"), "> - a\n>\n> b|");
    }

    #[test]
    fn lines_are_a_quotation_and_not() {
        let quote = |note| made(Block::Quotation, note);
        assert_eq!(quote("‹one\n\ntwo›"), "> ‹one\n>\n> two›");
        assert_eq!(quote("> ‹one\n>\n> two›"), "‹one\n\ntwo›");
        assert_eq!(quote("- o|ne"), "> - o|ne");
        assert_eq!(quote("> > o|ne"), "> o|ne");
        assert_eq!(quote("o|ne\ntwo"), "> o|ne\n\ntwo");
        assert_eq!(quote("> one\n> t|wo\n> three"), "> one\n\nt|wo\n> three");
        // A callout is one by its first line, and the rest is nothing without it.
        assert_eq!(
            quote("a\n\n> [!NOTE]\n> one\n> t|wo\n\nb"),
            "a\n\none\nt|wo\n\nb"
        );
    }

    #[test]
    fn code_and_tables_are_left_alone() {
        assert_eq!(
            made(Block::Bulleted, "| a | b |\n| - | - |\n| c‹d› | e |"),
            "nothing"
        );
        assert_eq!(made(Block::Quotation, "```\na|\n```"), "nothing");
    }
}

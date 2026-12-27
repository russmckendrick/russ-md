//! What `↩` does in a list: the next line is another item of it, with the same marker and,
//! for a todo, an empty box. On an item with nothing in it `↩` takes the marker away, so that
//! pressing it twice ends the list (the plan, section 3.38).

use std::ops::Range;

use super::{Change, Edit, Line, Prefix, change, in_code, lines_of, moved, prefix, sound};
use crate::table;

/// An item of a list: its line and what begins it.
struct Item<'a> {
    line: Line<'a>,
    /// Without its line ending.
    text: &'a str,
    own: Prefix,
    /// The end of any quotation marks and the space after them.
    quoted: usize,
}

impl<'a> Item<'a> {
    /// The item on `line`, if it is one: a bullet or a number with a space after it, and not
    /// a line of `- - -`, which is drawn across the page.
    fn on(line: Line<'a>) -> Option<Self> {
        let text = line.text.strip_suffix('\r').unwrap_or(line.text);
        let own = prefix(text);
        let is_item = own.marker > own.lead
            && text.as_bytes()[own.marker - 1].is_ascii_whitespace()
            && !super::lines::is_rule(text);
        is_item.then(|| Item {
            quoted: quoted(&text[..own.lead]),
            line,
            text,
            own,
        })
    }

    fn is_empty(&self) -> bool {
        self.text[self.own.text..].trim().is_empty()
    }

    fn at(&self, offset: usize) -> usize {
        self.line.start + offset
    }

    fn end(&self) -> usize {
        self.at(self.text.len())
    }

    /// Its number, if it has one, and where in the line that is written.
    fn number(&self) -> Option<(usize, Range<usize>)> {
        let digits = self.text[self.own.lead..]
            .bytes()
            .take_while(u8::is_ascii_digit)
            .count();
        let place = self.own.lead..self.own.lead + digits;
        Some((self.text[place.clone()].parse().ok()?, place))
    }

    /// What another item after this one begins with. `number` is for a numbered list.
    fn beginning(&self, number: Option<usize>) -> String {
        let mut beginning = match (number, self.number()) {
            (Some(number), Some((_, place))) => {
                let (before, after) = (&self.text[..place.start], place.end..self.own.marker);
                format!("{before}{number}{}", &self.text[after])
            }
            _ => self.text[..self.own.marker].to_owned(),
        };
        if self.own.task.is_some() {
            beginning.push_str("[ ] ");
        }
        beginning
    }
}

/// The end of the quotation marks in what a line begins with, and of the space after them.
fn quoted(lead: &str) -> usize {
    lead.rfind('>').map_or(0, |at| {
        at + 1 + usize::from(lead[at + 1..].starts_with(' '))
    })
}

/// Carries a list on to the next line, or ends it, when `↩` is pressed at the caret.
///
/// What is after the caret goes on to the new line with it, and with the caret before the
/// first word an empty item goes in above. The numbers after a new item go up by one.
///
/// `None` when `↩` is only a new line: something is selected, or the caret is not in an
/// item's words, or is in a table or in code.
pub fn next_item(
    text: &str,
    selection: Range<usize>,
    code_blocks: &[Range<usize>],
) -> Option<Change> {
    let selection = sound(text, selection)?;
    if !selection.is_empty() {
        return None;
    }
    let caret = selection.start;
    let line = lines_of(text, &selection).pop()?;
    if in_code(&line, code_blocks) || table::is_in_table(text, caret) {
        return None;
    }
    let item = Item::on(line)?;
    if caret < item.at(item.own.text).min(item.end()) {
        return None;
    }
    let ending = if text.contains("\r\n") { "\r\n" } else { "\n" };
    if item.is_empty() {
        return Some(ended(text, &item, ending));
    }
    let (number, mut edits) = match item.number() {
        Some((number, _)) => {
            let (next, edits) = counted(text, &item, number);
            (Some(next), edits)
        }
        None => (None, Vec::new()),
    };
    if text[item.at(item.own.text)..caret].trim().is_empty() {
        // Before its first word: it moves down, and the new one takes its place.
        let above = item.beginning(item.number().map(|(number, _)| number)) + ending;
        let start = item.line.start;
        if let (Some(next), Some((_, place))) = (number, item.number()) {
            edits.push(Edit {
                range: item.at(place.start)..item.at(place.end),
                with: next.to_string().into(),
            });
        }
        edits.push(Edit {
            range: start..start,
            with: above.into(),
        });
        edits.sort_by_key(|edit| (edit.range.start, edit.range.end));
        let caret = moved(caret, &edits, true);
        return change(text, &edits, caret..caret);
    }
    // The spaces on both sides of the caret would be left at the ends of two lines.
    let blank = [' ', '\t'];
    let from = item.line.start + text[item.line.start..caret].trim_end_matches(blank).len();
    let rest = &text[caret..item.end()];
    let to = caret + rest.len() - rest.trim_start_matches(blank).len();
    let begun = ending.to_owned() + &item.beginning(number);
    let caret = from + begun.len();
    edits.push(Edit {
        range: from..to,
        with: begun.into(),
    });
    edits.sort_by_key(|edit| (edit.range.start, edit.range.end));
    change(text, &edits, caret..caret)
}

/// Takes the marker off an item with nothing in it. An empty line is left between the list
/// and what is written next, which would be part of the item above it otherwise.
fn ended(text: &str, item: &Item<'_>, ending: &str) -> Change {
    let quote = &item.text[..item.quoted];
    let between = quote.trim_end();
    let is_blank = |line: &str| {
        let line = line.trim_end();
        line[quoted(line).min(line.len())..].trim().is_empty()
    };
    let is_heading = |line: &str| {
        let own = prefix(line);
        own.marker == own.lead && own.text > own.lead
    };
    let above = text[..item.line.start].strip_suffix('\n');
    let above = above.and_then(|above| above.rsplit('\n').next());
    let below = text[item.line.start + item.line.text.len()..].strip_prefix('\n');
    let below = below.and_then(|below| below.split('\n').next());
    let mut with = String::new();
    if above.is_some_and(|above| !is_blank(above) && !is_heading(above)) {
        with.push_str(between);
        with.push_str(ending);
    }
    with.push_str(quote);
    let caret = item.line.start + with.len();
    if below.is_some_and(|below| !is_blank(below)) {
        with.push_str(ending);
        with.push_str(between);
    }
    Change {
        range: item.line.start..item.end(),
        with,
        select: caret..caret,
    }
}

/// The number of an item that is put in after `item`, and what that makes of the numbers
/// that follow. A list whose items all have the same number is left to be counted by
/// whatever draws it.
fn counted(text: &str, item: &Item<'_>, number: usize) -> (usize, Vec<Edit>) {
    let after = item.line.start + item.line.text.len() + 1;
    let mut edits = Vec::new();
    let mut last = number;
    let mut start = after;
    let mut lines = text.get(after..).unwrap_or_default().split('\n').peekable();
    while let Some(line) = lines.next() {
        let here = start;
        start += line.len() + 1;
        let own = prefix(line);
        if line.trim().is_empty() || own.lead > item.own.lead {
            // Under the item before it, or between two.
            continue;
        }
        let next = Item::on(Line {
            start: here,
            text: line,
            number: 0,
        });
        let Some((next, (found, place))) = next.and_then(|next| {
            let number = next.number()?;
            (next.own.lead == item.own.lead).then_some((next, number))
        }) else {
            break;
        };
        if found == number && edits.is_empty() {
            return (number, Vec::new());
        }
        if found != last + 1 {
            break;
        }
        // What is under an item is under its first word, which a longer number moves.
        let longer = (found + 1).to_string().len() > place.len();
        let has_more = lines
            .peek()
            .is_some_and(|line| !line.trim().is_empty() && prefix(line).lead > next.own.lead);
        if longer && has_more {
            break;
        }
        edits.push(Edit {
            range: next.at(place.start)..next.at(place.end),
            with: (found + 1).to_string().into(),
        });
        last = found;
    }
    (number + 1, edits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown;

    /// The text after `↩` at the `‸`, with the `‸` where the caret is then.
    fn entered(text: &str) -> String {
        let caret = text.find('‸').unwrap_or(text.len());
        let mut text = text.replace('‸', "");
        let literal = markdown::scan(&text).literal_lines();
        let Some(change) = next_item(&text, caret..caret, &literal) else {
            return "a new line".to_owned();
        };
        text.replace_range(change.range, &change.with);
        text.insert(change.select.start, '‸');
        text
    }

    #[test]
    fn a_todo_is_followed_by_another_until_one_is_left_empty() {
        let one = entered("- [ ] Milk‸");
        assert_eq!(one, "- [ ] Milk\n- [ ] ‸");
        assert_eq!(entered(&one), "- [ ] Milk\n\n‸");
        // One that is done is followed by one to do.
        assert_eq!(entered("- [x] Milk‸"), "- [x] Milk\n- [ ] ‸");
        assert_eq!(entered("  * [ ] Milk‸"), "  * [ ] Milk\n  * [ ] ‸");
        assert_eq!(entered("- [ ] Milk‸\r\n"), "- [ ] Milk\r\n- [ ] ‸\r\n");
    }

    #[test]
    fn bullets_and_numbers_carry_on_too() {
        assert_eq!(entered("- a‸"), "- a\n- ‸");
        assert_eq!(entered("+ a‸"), "+ a\n+ ‸");
        assert_eq!(entered("1. a‸"), "1. a\n2. ‸");
        assert_eq!(entered("9) a‸"), "9) a\n10) ‸");
        assert_eq!(entered("> - a‸"), "> - a\n> - ‸");
        assert_eq!(entered("> - a\n> - ‸"), "> - a\n>\n> ‸");
    }

    #[test]
    fn what_is_after_the_caret_goes_with_it() {
        assert_eq!(
            entered("- [ ] Milk ‸and eggs"),
            "- [ ] Milk\n- [ ] ‸and eggs"
        );
        assert_eq!(
            entered("- [ ] Milk‸ and eggs"),
            "- [ ] Milk\n- [ ] ‸and eggs"
        );
        assert_eq!(entered("- [x] ‸Milk"), "- [ ] \n- [x] ‸Milk");
        assert_eq!(entered("1. ‸a\n2. b"), "1. \n2. ‸a\n3. b");
    }

    #[test]
    fn the_numbers_after_a_new_one_go_up() {
        assert_eq!(entered("1. a‸\n2. b\n3. c"), "1. a\n2. ‸\n3. b\n4. c");
        assert_eq!(
            entered("1. a‸\n   - under\n2. b\n\nWords 3. c"),
            "1. a\n2. ‸\n   - under\n3. b\n\nWords 3. c"
        );
        // One that is numbered by whatever draws it stays so.
        assert_eq!(entered("1. a‸\n1. b"), "1. a\n1. ‸\n1. b");
        // Another list, further down.
        assert_eq!(entered("1. a‸\n\n1. b"), "1. a\n1. ‸\n\n1. b");
        assert_eq!(
            entered("1. a‸\n\nWords\n\n2. b"),
            "1. a\n2. ‸\n\nWords\n\n2. b"
        );
        // What is under the ninth would not be under the tenth.
        assert_eq!(
            entered("8. a‸\n9. b\n   - under"),
            "8. a\n9. ‸\n9. b\n   - under"
        );
    }

    #[test]
    fn a_list_that_ends_is_kept_apart_from_what_is_next() {
        assert_eq!(entered("- [ ] ‸"), "‸");
        assert_eq!(entered("## Todo\n- [ ] ‸"), "## Todo\n‸");
        assert_eq!(entered("- a\n- ‸\n- b"), "- a\n\n‸\n\n- b");
        assert_eq!(entered("- a\n  - ‸"), "- a\n\n‸");
        assert_eq!(entered("- a\n\n- ‸\n\nWords"), "- a\n\n‸\n\nWords");
    }

    #[test]
    fn anywhere_else_it_is_a_new_line() {
        for text in [
            "Words‸",
            "",
            "-‸",
            "‸- a",
            "-‸ a",
            "- [‸ ] a",
            "- - -‸",
            "# Heading‸",
            "> Words‸",
            "```\n- a‸\n```",
            "---\n- a‸\n---\n",
        ] {
            assert_eq!(entered(text), "a new line", "{text:?}");
        }
        assert!(next_item("- abc", 2..4, &[]).is_none());
    }
}

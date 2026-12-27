//! What the editor's formatting does to the source: `⌘L` for a task, `⌘B` for bold and
//! `⌘I` for italic (the plan, sections 3.7 and 3.9), `⇧⌘H` for a highlight, and
//! strikethrough, code and a link, which have no keys and are in the Format menu and the inline style's formatting bar.
//!
//! Each function is given the note's text and the selection and returns one change: the
//! stretch to replace, what replaces it, and where the selection is afterwards. One
//! change is one step for undo. Nothing here touches the disk or the editor.
//!
//! Lines inside a fenced code block are left alone: a `- [ ]` or a `**` there is code.

mod items;
mod lines;
mod links;
mod marks;

use std::borrow::Cow;
use std::ops::Range;

use crate::{marker, markup};

pub use items::next_item;
pub use lines::{Block, toggle_block};
pub use links::{Link, can_link, link_at, set_link, unlink};

/// One replacement in a note, and the selection to leave behind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    /// The bytes of the note to replace. Empty when only the caret moves.
    pub range: Range<usize>,
    /// What goes there.
    pub with: String,
    /// The selection afterwards, as bytes of the changed note.
    pub select: Range<usize>,
}

/// The kinds of emphasis: a mark either side of the words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emphasis {
    /// `**bold**`
    Bold,
    /// `*italic*`
    Italic,
    /// `~~struck through~~`
    Strike,
    /// `` `code` ``
    Code,
    /// `==highlighted==`
    Highlight,
}

impl Emphasis {
    fn mark(self) -> &'static str {
        match self {
            Emphasis::Bold => "**",
            Emphasis::Italic => "*",
            Emphasis::Strike => "~~",
            Emphasis::Code => "`",
            Emphasis::Highlight => marker::MARK,
        }
    }

    /// The character its mark is written with.
    fn sign(self) -> u8 {
        match self {
            Emphasis::Bold | Emphasis::Italic => b'*',
            Emphasis::Strike => b'~',
            Emphasis::Code => b'`',
            Emphasis::Highlight => b'=',
        }
    }

    /// Whether a run of `stars` of its sign holds this emphasis: two or three asterisks
    /// for bold, one or three for italic, two tildes or more, one backtick or more, and
    /// two equals signs.
    fn in_run(self, stars: usize) -> bool {
        match self {
            Emphasis::Bold | Emphasis::Strike => stars >= 2,
            Emphasis::Italic => stars % 2 == 1,
            Emphasis::Code => stars >= 1,
            Emphasis::Highlight => stars == 2,
        }
    }
}

/// One line of the note: where it is, and its number counted from 0.
struct Line<'a> {
    start: usize,
    text: &'a str,
    number: usize,
}

/// The lines the selection touches. A selection that ends at the very start of a line
/// does not touch that line, as when whole lines are selected by dragging down.
fn lines_of<'a>(text: &'a str, selection: &Range<usize>) -> Vec<Line<'a>> {
    let start = selection.start.min(text.len());
    let mut end = selection.end.clamp(start, text.len());
    if end > start && text[..end].ends_with('\n') {
        end -= 1;
    }
    let first = text[..start].rfind('\n').map_or(0, |at| at + 1);
    let last = text[end..].find('\n').map_or(text.len(), |at| end + at);
    let number = text[..first].matches('\n').count();
    let mut at = first;
    let mut lines = Vec::new();
    for (index, line) in text[first..last].split('\n').enumerate() {
        lines.push(Line {
            start: at,
            text: line,
            number: number + index,
        });
        at += line.len() + 1;
    }
    lines
}

/// The selection brought inside the text. `None` if it does not fall between characters,
/// which an editor never gives.
fn sound(text: &str, selection: Range<usize>) -> Option<Range<usize>> {
    let start = selection.start.min(text.len());
    let end = selection.end.clamp(start, text.len());
    (text.is_char_boundary(start) && text.is_char_boundary(end)).then_some(start..end)
}

fn in_code(line: &Line, code_blocks: &[Range<usize>]) -> bool {
    code_blocks.iter().any(|block| block.contains(&line.number))
}

/// What a line starts with before its own text.
#[derive(Debug, PartialEq, Eq)]
struct Prefix {
    /// The end of the indentation and any block-quote marks.
    lead: usize,
    /// The end of the list marker and the space after it. `lead` if there is none.
    marker: usize,
    /// The task's box, if the line is a task: where its `[` is, and whether it is ticked.
    task: Option<(usize, bool)>,
    /// Where the line's own text starts: after the box, or a heading's `#`s.
    text: usize,
}

fn prefix(line: &str) -> Prefix {
    let bytes = line.as_bytes();
    let blanks = |mut at: usize| {
        while matches!(bytes.get(at), Some(b' ' | b'\t')) {
            at += 1;
        }
        at
    };
    // Indentation and block quotes, in any mixture.
    let mut lead = blanks(0);
    while bytes.get(lead) == Some(&b'>') {
        lead = blanks(lead + 1);
    }
    // A bullet or a number, with at least one space after it.
    let after_marker = match bytes.get(lead) {
        Some(b'-' | b'*' | b'+') => Some(lead + 1),
        Some(b'0'..=b'9') => {
            let digits = bytes[lead..]
                .iter()
                .take_while(|byte| byte.is_ascii_digit())
                .count();
            (digits <= 9 && matches!(bytes.get(lead + digits), Some(b'.' | b')')))
                .then_some(lead + digits + 1)
        }
        _ => None,
    };
    let marker = match after_marker {
        Some(at) if matches!(bytes.get(at), Some(b' ' | b'\t')) => blanks(at),
        // A bullet with nothing after it is still a list item.
        Some(at) if at == trimmed_len(line) => at,
        _ => lead,
    };
    let mut task = None;
    let mut text = marker;
    if marker > lead && bytes.get(marker) == Some(&b'[') && bytes.get(marker + 2) == Some(&b']') {
        let ticked = match bytes.get(marker + 1) {
            Some(b' ') => Some(false),
            Some(b'x' | b'X') => Some(true),
            _ => None,
        };
        let closed = matches!(bytes.get(marker + 3), None | Some(b' ' | b'\t' | b'\r'));
        if let (Some(ticked), true) = (ticked, closed) {
            task = Some((marker, ticked));
            text = blanks(marker + 3);
        }
    }
    if marker == lead {
        // A heading's marks are not part of what it says.
        let hashes = bytes[lead..]
            .iter()
            .take_while(|byte| **byte == b'#')
            .count();
        if (1..=6).contains(&hashes) && matches!(bytes.get(lead + hashes), Some(b' ' | b'\t')) {
            text = blanks(lead + hashes);
        }
    }
    Prefix {
        lead,
        marker,
        task,
        text,
    }
}

/// The length of a line without the carriage return a Windows line ending leaves on it
/// and without trailing blanks.
fn trimmed_len(line: &str) -> usize {
    line.trim_end_matches([' ', '\t', '\r']).len()
}

/// An edit inside a larger change: these bytes go, and this text comes.
struct Edit {
    range: Range<usize>,
    with: Cow<'static, str>,
}

/// Where `at` is once `edits`, which are in order, have been made. Text put in exactly at
/// `at` comes before it if `after` is set and stays after it otherwise.
fn moved(at: usize, edits: &[Edit], after: bool) -> usize {
    let mut to = at as isize;
    for edit in edits {
        let counts = if edit.range.is_empty() && edit.range.start == at {
            after
        } else {
            edit.range.end <= at
        };
        if counts {
            to += edit.with.len() as isize - edit.range.len() as isize;
        }
    }
    to.max(0) as usize
}

/// Makes `edits`, which are in order and do not overlap, into one change of the stretch
/// from the first to the last.
fn change(text: &str, edits: &[Edit], select: Range<usize>) -> Option<Change> {
    let (first, last) = (edits.first()?, edits.last()?);
    let range = first.range.start..last.range.end;
    let mut with = String::new();
    let mut at = range.start;
    for edit in edits {
        with.push_str(text.get(at..edit.range.start)?);
        with.push_str(&edit.with);
        at = edit.range.end;
    }
    Some(Change {
        range,
        with,
        select,
    })
}

/// `⌘L`: toggles the task on the line the caret is on, or on every line the selection
/// touches.
///
/// A line that is not a task becomes an open one: a list item gains a box, and any other
/// line gains `- [ ]` after its indentation. An open task is ticked and a ticked one is
/// opened again. With several lines, lines that are not tasks are made into tasks first;
/// when all are tasks they are all ticked, unless all are ticked already, and then they
/// are all opened. Blank lines among several are passed over. `code_blocks` holds the
/// lines, counted from 0, of each fenced code block, as `markdown::scan` gives them.
///
/// `None` if there is nothing to change: every line touched is in a code block.
pub fn toggle_task(
    text: &str,
    selection: Range<usize>,
    code_blocks: &[Range<usize>],
) -> Option<Change> {
    let selection = sound(text, selection)?;
    let lines = lines_of(text, &selection);
    let one = lines.len() == 1;
    let lines: Vec<(Line, Prefix)> = lines
        .into_iter()
        .filter(|line| !in_code(line, code_blocks))
        // The line the caret is on becomes a task even if it is empty.
        .filter(|line| one || trimmed_len(line.text) > 0)
        .map(|line| {
            let prefix = prefix(line.text);
            (line, prefix)
        })
        .collect();
    let all_tasks = lines.iter().all(|(_, prefix)| prefix.task.is_some());
    let all_ticked = lines
        .iter()
        .all(|(_, prefix)| matches!(prefix.task, Some((_, true))));

    let mut edits = Vec::new();
    for (line, prefix) in &lines {
        match prefix.task {
            None if prefix.marker > prefix.lead => {
                let at = line.start + prefix.marker;
                // A bullet with nothing after it has no space yet for the box to follow.
                let with = if line.text[..prefix.marker].ends_with([' ', '\t']) {
                    "[ ] "
                } else {
                    " [ ] "
                };
                edits.push(Edit {
                    range: at..at,
                    with: with.into(),
                });
            }
            None => {
                let at = line.start + prefix.lead;
                edits.push(Edit {
                    range: at..at,
                    with: "- [ ] ".into(),
                });
            }
            Some((at, ticked)) if all_tasks => {
                let with = if all_ticked { " " } else { "x" };
                if ticked == all_ticked {
                    let at = line.start + at + 1;
                    edits.push(Edit {
                        range: at..at + 1,
                        with: with.into(),
                    });
                }
            }
            Some(_) => {}
        }
    }
    // A caret keeps its place in the words. A selection goes on covering the lines it
    // covered, with what was put in at its start inside it.
    let start = moved(selection.start, &edits, selection.is_empty());
    let select = start..moved(selection.end, &edits, true);
    change(text, &edits, select)
}

/// How many asterisks end `text`.
fn stars_before(text: &str, sign: u8) -> usize {
    text.bytes().rev().take_while(|byte| *byte == sign).count()
}

/// How many asterisks start `text`.
fn stars_after(text: &str, sign: u8) -> usize {
    text.bytes().take_while(|byte| *byte == sign).count()
}

/// Whether the end of `line_before`, the part of a line before the caret, is inside this
/// emphasis: an odd number of marks for it have been written on the line so far.
fn is_open(line_before: &str, kind: Emphasis) -> bool {
    let mut marks = 0;
    let mut run = 0;
    for byte in line_before.bytes().chain(std::iter::once(b' ')) {
        if byte == kind.sign() {
            run += 1;
        } else {
            if run > 0 && kind.in_run(run) {
                marks += 1;
            }
            run = 0;
        }
    }
    marks % 2 == 1
}

/// Whether an empty pair at `at` would be more than two marks with nothing between them.
/// On a line of its own, `====` makes a heading of the paragraph above it, and `~~~~`
/// makes code of everything below.
fn is_read_as_more(text: &str, line: &Line, at: usize, kind: Emphasis) -> bool {
    let is_blank = |line: &str| trimmed_len(line) <= prefix(line).text;
    let own = prefix(line.text);
    if !is_blank(line.text) || at < line.start + own.text {
        return false;
    }
    match kind {
        Emphasis::Highlight => {
            let above = text[..line.start].strip_suffix('\n');
            let above = above.and_then(|above| above.rsplit('\n').next());
            own.marker == own.lead && above.is_some_and(|above| !is_blank(above))
        }
        Emphasis::Strike => own.task.is_none(),
        Emphasis::Bold | Emphasis::Italic | Emphasis::Code => false,
    }
}

/// What is selected on each line, without the line's prefix and without blanks at either
/// end.
fn stretches(
    text: &str,
    selection: &Range<usize>,
    code_blocks: &[Range<usize>],
) -> Vec<Range<usize>> {
    let mut stretches: Vec<Range<usize>> = Vec::new();
    for line in &lines_of(text, selection) {
        if in_code(line, code_blocks) {
            continue;
        }
        let own = line.start + prefix(line.text).text;
        let start = selection.start.max(own);
        let end = selection.end.min(line.start + line.text.len());
        if start >= end {
            continue;
        }
        let part = &text[start..end];
        let inner = part.trim_matches([' ', '\t', '\r']);
        if inner.is_empty() {
            continue;
        }
        let start = start + (part.len() - part.trim_start_matches([' ', '\t', '\r']).len());
        stretches.push(start..start + inner.len());
    }
    stretches
}

/// `⌘B` and `⌘I`: makes the selection bold or italic, or takes that away if it is so
/// already.
///
/// With a selection, the marks go round what is selected on each line, inside any list
/// marker, box, quote mark or heading mark and inside any spaces at either end, since a
/// mark beside a space is not emphasis. If all the words have the emphasis already it is
/// taken away from them, and from no others that share their marks. The words stay
/// selected.
///
/// With only a caret, an empty pair is written with the caret in the middle. Pressed
/// again there it takes the pair away, and pressed at the end of emphasised words it
/// steps over the closing mark, so the key turns the emphasis on and off as it is typed.
/// Where an empty pair would be read as something else, it has a space in it that is
/// selected, so that what is typed takes its place.
///
/// `None` if there is nothing to change: the selection is blank, or is in a code block.
pub fn toggle_emphasis(
    text: &str,
    selection: Range<usize>,
    kind: Emphasis,
    code_blocks: &[Range<usize>],
) -> Option<Change> {
    let selection = sound(text, selection)?;
    let mark = kind.mark();
    let sign = kind.sign();
    let size = mark.len();
    let lines = lines_of(text, &selection);
    if selection.is_empty() {
        let line = lines.first()?;
        if in_code(line, code_blocks) {
            return None;
        }
        let at = selection.start;
        let (before, after) = (
            stars_before(&text[..at], sign),
            stars_after(&text[at..], sign),
        );
        // Between the two halves of an empty pair: take the pair away.
        if kind.in_run(before) && kind.in_run(after) && before == after {
            return Some(Change {
                range: at - size..at + size,
                with: String::new(),
                select: at - size..at - size,
            });
        }
        // At the end of emphasised words: step over the mark that closes them.
        if before == 0 && kind.in_run(after) && is_open(&text[line.start..at], kind) {
            return Some(Change {
                range: at..at,
                with: String::new(),
                select: at + after..at + after,
            });
        }
        let space = if is_read_as_more(text, line, at, kind) {
            " "
        } else {
            ""
        };
        return Some(Change {
            range: at..at,
            with: format!("{mark}{space}{mark}"),
            select: at + size..at + size + space.len(),
        });
    }
    // The space of an empty pair is still selected: take the pair away.
    let pair = selection.start.saturating_sub(size)..selection.end + size;
    let spaced = matches!(kind, Emphasis::Highlight | Emphasis::Strike);
    if spaced
        && !lines.iter().any(|line| in_code(line, code_blocks))
        && text.get(pair.clone()) == Some(format!("{mark} {mark}").as_str())
    {
        return Some(Change {
            range: pair.clone(),
            with: String::new(),
            select: pair.start..pair.start,
        });
    }

    let stretches = stretches(text, &selection, code_blocks);
    if stretches.is_empty() {
        return None;
    }
    marks::toggle(text, &stretches, kind, code_blocks)
}

/// What the words that are selected are now, for a bar that shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// The formats that all of the words have.
    formats: Vec<Emphasis>,
    /// What all of the lines are.
    blocks: Vec<Block>,
    /// All of the lines are todos.
    pub todo: bool,
    /// The lines can be made headings and lists: they are not in a table.
    pub lines: bool,
    /// Some of the words are a link.
    pub link: bool,
}

impl State {
    pub fn has(&self, kind: Emphasis) -> bool {
        self.formats.contains(&kind)
    }

    /// The level of the heading that the lines are, if they are headings of one level.
    pub fn heading(&self) -> Option<u8> {
        self.blocks.iter().find_map(|block| match block {
            Block::Heading(level) => Some(*level),
            _ => None,
        })
    }

    pub fn is(&self, block: Block) -> bool {
        self.blocks.contains(&block)
    }
}

/// What the selection has. A press on what it has takes it away.
pub fn state(text: &str, selection: &Range<usize>, code_blocks: &[Range<usize>]) -> State {
    let Some(selection) = sound(text, selection.clone()) else {
        return State::default();
    };
    let stretches = stretches(text, &selection, code_blocks);
    let spans = markup::around(text, &selection, code_blocks);
    let groups = marks::Groups::new(&spans);
    let (lines, blocks, todo) = lines::blocks(text, &selection, code_blocks);
    State {
        lines,
        blocks,
        todo,
        link: link_at(text, &selection, code_blocks).is_some(),
        formats: [
            Emphasis::Bold,
            Emphasis::Italic,
            Emphasis::Strike,
            Emphasis::Code,
            Emphasis::Highlight,
        ]
        .into_iter()
        .filter(|kind| marks::has(text, &stretches, *kind, &groups))
        .collect(),
    }
}

/// What to do when `with` is typed over the selection, or when it is deleted and `with` is
/// empty, so that no mark is left without its partner. `None` when there is no such mark,
/// and the editor can replace what is selected as it is.
pub fn replace(
    text: &str,
    selection: Range<usize>,
    with: &str,
    code_blocks: &[Range<usize>],
) -> Option<Change> {
    let selection = sound(text, selection)?;
    if selection.is_empty() {
        return None;
    }
    marks::replace(text, &selection, with, code_blocks)
}

/// What an address begins with, for [`link`] to tell one from words.
const SCHEMES: [&str; 3] = ["https://", "http://", "mailto:"];

/// Link: writes a link round what is selected on one line. Words become the link's
/// text, `[words]()`, with the caret where its address goes. An address becomes the
/// link's address, `[](address)`, with the caret where its text goes. With nothing
/// selected an empty link is written, with the caret in its text.
///
/// `None` if the selection is on more than one line or in a code block.
pub fn link(text: &str, selection: Range<usize>, code_blocks: &[Range<usize>]) -> Option<Change> {
    let selection = sound(text, selection)?;
    let chosen = &text[selection.clone()];
    if chosen.contains('\n') {
        return None;
    }
    let lines = lines_of(text, &selection);
    if in_code(lines.first()?, code_blocks) {
        return None;
    }
    let words = chosen.trim();
    if words.is_empty() {
        let at = selection.start + 1;
        return Some(Change {
            range: selection.start..selection.start,
            with: "[]()".to_owned(),
            select: at..at,
        });
    }
    let start = selection.start + (chosen.len() - chosen.trim_start().len());
    let range = start..start + words.len();
    let address = SCHEMES.iter().any(|scheme| words.starts_with(scheme))
        && !words.contains(char::is_whitespace);
    if address {
        Some(Change {
            range,
            with: format!("[]({words})"),
            select: start + 1..start + 1,
        })
    } else {
        let at = start + words.len() + 3;
        Some(Change {
            range,
            with: format!("[{words}]()"),
            select: at..at,
        })
    }
}

/// Whether there is something in `selection` to format: words, and not only code or front
/// matter, which are left as they were written. `literal` has the lines that are those.
pub fn has_words(text: &str, selection: &Range<usize>, literal: &[Range<usize>]) -> bool {
    let Some(selected) = text.get(selection.clone()) else {
        return false;
    };
    let words = selected.trim();
    if words.is_empty() {
        return false;
    }
    if literal.is_empty() {
        return true;
    }
    let from = selection.start + (selected.len() - selected.trim_start().len());
    let first = text[..from].matches('\n').count();
    let last = first + words.matches('\n').count();
    !literal
        .iter()
        .any(|lines| lines.start <= first && last < lines.end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_words_that_can_be_formatted_have_the_bar() {
        let text = "---\ntitle: x\n---\n\nSome words.\n\n```\nlet code = 1;\n```\n\nMore.\n";
        let literal = crate::markdown::scan(text).literal_lines();
        let words = |selected: &str| {
            let start = text.find(selected).unwrap_or_default();
            has_words(text, &(start..start + selected.len()), &literal)
        };
        assert!(words("words"));
        assert!(words("words.\n\n```\nlet"));
        assert!(words("More"));
        assert!(!words("title"));
        assert!(!words("code"));
        assert!(!words("\n\n"));
        assert!(!words(" "));
    }

    /// Applies a change, and marks the selection it leaves with `‹` and `›`, or the
    /// caret with `|`.
    fn applied(text: &str, change: Option<Change>) -> String {
        let Some(change) = change else {
            return "nothing".to_owned();
        };
        let mut out = String::new();
        out.push_str(&text[..change.range.start]);
        out.push_str(&change.with);
        out.push_str(&text[change.range.end..]);
        if change.select.is_empty() {
            out.insert(change.select.start, '|');
        } else {
            out.insert(change.select.end, '›');
            out.insert(change.select.start, '‹');
        }
        out
    }

    /// Reads a text with the selection marked as above, and gives the text without the
    /// marks and the selection.
    fn marked(text: &str) -> (String, Range<usize>) {
        if let Some(at) = text.find('|') {
            return (text.replacen('|', "", 1), at..at);
        }
        let start = text.find('‹').unwrap_or(0);
        let without = text.replacen('‹', "", 1);
        let end = without.find('›').unwrap_or(without.len());
        (without.replacen('›', "", 1), start..end)
    }

    fn task(text: &str) -> String {
        let (text, selection) = marked(text);
        applied(&text, toggle_task(&text, selection, &[]))
    }

    fn bold(text: &str) -> String {
        let (text, selection) = marked(text);
        applied(
            &text,
            toggle_emphasis(&text, selection, Emphasis::Bold, &[]),
        )
    }

    fn strike(text: &str) -> String {
        let (text, selection) = marked(text);
        applied(
            &text,
            toggle_emphasis(&text, selection, Emphasis::Strike, &[]),
        )
    }

    fn code(text: &str) -> String {
        let (text, selection) = marked(text);
        applied(
            &text,
            toggle_emphasis(&text, selection, Emphasis::Code, &[]),
        )
    }

    fn linked(text: &str) -> String {
        let (text, selection) = marked(text);
        applied(&text, link(&text, selection, &[]))
    }

    #[test]
    fn a_selection_is_highlighted_and_not() {
        let toggled = |text: &str, selection: Range<usize>| {
            let Some(change) = toggle_emphasis(text, selection, Emphasis::Highlight, &[]) else {
                panic!("nothing to change in {text}");
            };
            let mut out = text.to_owned();
            out.replace_range(change.range, &change.with);
            (out, change.select)
        };
        assert_eq!(toggled("one two", 4..7), ("one ==two==".into(), 6..9));
        assert_eq!(toggled("one ==two==", 6..9), ("one two".into(), 4..7));
        assert_eq!(toggled("- [ ] a\n- b", 0..11).0, "- [ ] ==a==\n- ==b==");
        assert_eq!(toggled("a ", 2..2), ("a ====".into(), 4..4));
    }

    #[test]
    fn a_selection_is_struck_through_and_restored() {
        assert_eq!(strike("one ‹two› three"), "one ~~‹two›~~ three");
        assert_eq!(strike("one ~~‹two›~~ three"), "one ‹two› three");
        assert_eq!(strike("one ‹~~two~~› three"), "one ‹two› three");
        // Inside a list marker and a box, as bold is.
        assert_eq!(strike("‹- [ ] done with›"), "- [ ] ~~‹done with›~~");
        // Asterisks are not its marks, and its marks are not bold's.
        assert_eq!(strike("**‹two›**"), "**~~‹two›~~**");
        assert_eq!(bold("~~‹two›~~"), "~~**‹two›**~~");
        // With only a caret: an empty pair, and out of it again.
        assert_eq!(strike("one |"), "one ~~|~~");
        assert_eq!(strike("one ~~|~~"), "one |");
    }

    #[test]
    fn a_selection_becomes_code_and_words_again() {
        assert_eq!(code("run ‹cargo test› now"), "run `‹cargo test›` now");
        assert_eq!(code("run `‹cargo test›` now"), "run ‹cargo test› now");
        assert_eq!(code("run ‹`cargo test`› now"), "run ‹cargo test› now");
        assert_eq!(code("run |"), "run `|`");
        assert_eq!(code("run `|`"), "run |");
        // On each line of several, as bold is.
        assert_eq!(code("‹one\ntwo›"), "`‹one`\n`two›`");
        // Not in a code block.
        let text = "```\nlet a;\n```";
        let fenced = vec![Range { start: 0, end: 3 }];
        assert_eq!(toggle_emphasis(text, 4..7, Emphasis::Code, &fenced), None);
    }

    #[test]
    fn a_link_is_written_round_words_or_an_address() {
        // Words become the link's text, and the caret waits for the address.
        assert_eq!(linked("see ‹the plan› today"), "see [the plan](|) today");
        // An address becomes the link's address, and the caret waits for the text.
        assert_eq!(
            linked("see ‹https://example.com/a› today"),
            "see [|](https://example.com/a) today"
        );
        assert_eq!(
            linked("‹mailto:a@example.com›"),
            "[|](mailto:a@example.com)"
        );
        // Blanks at either end stay outside the link.
        assert_eq!(linked("see‹ the plan ›today"), "see [the plan](|) today");
        // Words that only begin like an address are words.
        assert_eq!(linked("‹https://a and b›"), "[https://a and b](|)");
        // Nothing selected: an empty link.
        assert_eq!(linked("see |"), "see [|]()");
        // Not across lines, and not in a code block.
        assert_eq!(linked("‹one\ntwo›"), "nothing");
        let fenced = vec![Range { start: 0, end: 3 }];
        assert_eq!(link("```\nabc\n```", 4..7, &fenced), None);
    }

    fn italic(text: &str) -> String {
        let (text, selection) = marked(text);
        applied(
            &text,
            toggle_emphasis(&text, selection, Emphasis::Italic, &[]),
        )
    }

    #[test]
    fn a_task_is_ticked_and_opened_again() {
        assert_eq!(task("- [ ] Buy mi|lk"), "- [x] Buy mi|lk");
        assert_eq!(task("- [x] Buy mi|lk"), "- [ ] Buy mi|lk");
        assert_eq!(task("- [X] Buy milk|"), "- [ ] Buy milk|");
        // Only the line the caret is on.
        assert_eq!(
            task("- [ ] one\n- [ ] t|wo\n- [ ] three"),
            "- [ ] one\n- [x] t|wo\n- [ ] three"
        );
        // Other bullets, numbers, indentation and quotes.
        assert_eq!(task("* [ ] a|"), "* [x] a|");
        assert_eq!(task("  1. [ ] a|"), "  1. [x] a|");
        assert_eq!(task("> - [ ] a|"), "> - [x] a|");
        assert_eq!(task("\t+ [x] a|"), "\t+ [ ] a|");
    }

    #[test]
    fn a_line_that_is_not_a_task_becomes_one() {
        assert_eq!(task("Buy mi|lk"), "- [ ] Buy mi|lk");
        // The caret keeps its place in the words, wherever the box went in.
        assert_eq!(task("|Buy milk"), "- [ ] |Buy milk");
        assert_eq!(task("- Buy mi|lk"), "- [ ] Buy mi|lk");
        assert_eq!(task("  - Buy milk|"), "  - [ ] Buy milk|");
        assert_eq!(task("3) Buy| milk"), "3) [ ] Buy| milk");
        assert_eq!(task("    indent|ed"), "    - [ ] indent|ed");
        assert_eq!(task("> quot|ed"), "> - [ ] quot|ed");
        // An empty line, and a bullet with nothing after it yet.
        assert_eq!(task("one\n|\nthree"), "one\n- [ ] |\nthree");
        assert_eq!(task("-|"), "- [ ] |");
        assert_eq!(task("- |"), "- [ ] |");
        // Things that only look like a list or a box.
        assert_eq!(task("**bold** li|ne"), "- [ ] **bold** li|ne");
        assert_eq!(task("--|-"), "- [ ] --|-");
        assert_eq!(task("- [link](a)|"), "- [ ] [link](a)|");
        assert_eq!(task("- [y] od|d"), "- [ ] [y] od|d");
        assert_eq!(task("- [ ]tight|"), "- [ ] [ ]tight|");
    }

    #[test]
    fn several_lines_are_changed_together() {
        // Lines that are not tasks are made into tasks; the tasks there are left alone.
        assert_eq!(
            task("‹one\n- two\n- [x] three›"),
            "‹- [ ] one\n- [ ] two\n- [x] three›"
        );
        // All tasks: all ticked.
        assert_eq!(
            task("- [ ] o‹ne\n- [x] two\n- [ ] th›ree"),
            "- [x] o‹ne\n- [x] two\n- [x] th›ree"
        );
        // All ticked: all opened.
        assert_eq!(task("‹- [x] one\n- [x] two›"), "‹- [ ] one\n- [ ] two›");
        // Blank lines among them are passed over.
        assert_eq!(task("‹one\n\ntwo›"), "‹- [ ] one\n\n- [ ] two›");
        // A selection that stops at the start of a line does not touch that line.
        assert_eq!(task("‹one\n›two"), "‹- [ ] one\n›two");
    }

    #[test]
    fn code_is_left_alone() {
        let text = "one\n```\n- [ ] code\n```\nfive";
        let third = text.find("- [ ]").unwrap_or(0) + 8;
        // Lines 1 to 3 are the block, fences included, as the scan gives them.
        let code = crate::markdown::scan(text).code_blocks;
        assert_eq!(code, vec![1..4]);
        assert_eq!(toggle_task(text, third..third, &code), None);
        // Around the block, the prose lines change and the block does not.
        let all = toggle_task(text, 0..text.len(), &code);
        assert_eq!(
            applied(text, all),
            "‹- [ ] one\n```\n- [ ] code\n```\n- [ ] five›"
        );
        assert_eq!(
            toggle_emphasis(text, third..third, Emphasis::Bold, &code),
            None
        );
        assert_eq!(
            toggle_emphasis(text, third - 4..third, Emphasis::Bold, &code),
            None
        );
    }

    #[test]
    fn windows_line_endings_are_kept() {
        assert_eq!(task("one|\r\ntwo\r\n"), "- [ ] one|\r\ntwo\r\n");
        assert_eq!(
            task("‹- [ ] one\r\n- [ ] two\r\n›"),
            "‹- [x] one\r\n- [x] two\r\n›"
        );
        assert_eq!(bold("‹one\r\ntwo\r\n›"), "**‹one**\r\n**two›**\r\n");
    }

    #[test]
    fn a_selection_is_made_bold_or_italic_and_stays_selected() {
        assert_eq!(bold("a ‹big› cat"), "a **‹big›** cat");
        assert_eq!(italic("a ‹big› cat"), "a *‹big›* cat");
        // Spaces at the ends of the selection are left outside the marks.
        assert_eq!(bold("a‹ big ›cat"), "a **‹big›** cat");
        // Other alphabets and accents: the offsets are bytes, the marks go between letters.
        assert_eq!(bold("‹café› ☕"), "**‹café›** ☕");
        assert_eq!(italic("日本‹語›"), "日本*‹語›*");
        assert_eq!(bold("a ‹  › cat"), "nothing");
    }

    #[test]
    fn emphasis_that_is_there_is_taken_away() {
        // The marks just outside the selection.
        assert_eq!(bold("a **‹big›** cat"), "a ‹big› cat");
        assert_eq!(italic("a *‹big›* cat"), "a ‹big› cat");
        // The marks selected with the words.
        assert_eq!(bold("a ‹**big**› cat"), "a ‹big› cat");
        assert_eq!(italic("a ‹*big*› cat"), "a ‹big› cat");
        // Bold and italic together are told apart by counting the asterisks.
        assert_eq!(italic("a **‹big›** cat"), "a ***‹big›*** cat");
        assert_eq!(bold("a *‹big›* cat"), "a ***‹big›*** cat");
        assert_eq!(italic("a ***‹big›*** cat"), "a **‹big›** cat");
        assert_eq!(bold("a ***‹big›*** cat"), "a *‹big›* cat");
        // The same with the marks selected too, as a drag across a drawn block in the
        // inline style often leaves them: italic on bold is bold italic, and back.
        assert_eq!(italic("a ‹**big**› cat"), "a *‹**big**›* cat");
        assert_eq!(italic("a ‹***big***› cat"), "a ‹**big**› cat");
        assert_eq!(bold("a ‹***big***› cat"), "a ‹*big*› cat");
        // Part of the marks selected: still a change, never nothing.
        assert_eq!(italic("a **‹big**› cat"), "a ***‹big**›* cat");
        // Four asterisks with more round them would be read as a rule: nothing is done.
        assert_eq!(bold("‹****›"), "nothing");
    }

    #[test]
    fn a_caret_writes_a_pair_and_the_key_again_steps_out_or_takes_it_back() {
        assert_eq!(bold("a | cat"), "a **|** cat");
        assert_eq!(italic("a | cat"), "a *|* cat");
        // Pressed again with nothing typed: the pair goes.
        assert_eq!(bold("a **|** cat"), "a | cat");
        assert_eq!(italic("a *|* cat"), "a | cat");
        // Pressed after typing: the caret steps over the closing mark.
        assert_eq!(bold("a **big|** cat"), "a **big**| cat");
        assert_eq!(italic("a *big|* cat"), "a *big*| cat");
        // Italic inside an empty bold pair, and the other way about.
        assert_eq!(italic("a **|** cat"), "a ***|*** cat");
        assert_eq!(bold("a *|* cat"), "a ***|*** cat");
        // Before emphasis that has not been opened, it is a new pair.
        assert_eq!(bold("a |**big** cat"), "a **|****big** cat");
        assert_eq!(bold("|"), "**|**");
        assert_eq!(italic("end|"), "end*|*");
    }

    #[test]
    fn an_empty_pair_on_a_line_of_its_own_changes_nothing_round_it() {
        use pulldown_cmark::{Event, Options, Parser, Tag};
        let highlight = |text: &str| {
            let (text, selection) = marked(text);
            applied(
                &text,
                toggle_emphasis(&text, selection, Emphasis::Highlight, &[]),
            )
        };
        // Under a paragraph, where four equals signs would make it a heading.
        assert_eq!(highlight("above\n|"), "above\n==‹ ›==");
        assert_eq!(
            highlight("above\r\n|\r\nbelow"),
            "above\r\n==‹ ›==\r\nbelow"
        );
        assert_eq!(highlight("> above\n> |"), "> above\n> ==‹ ›==");
        assert_eq!(highlight("- above\n  |"), "- above\n  ==‹ ›==");
        // Pressed again with nothing typed: the pair goes, and its space with it.
        assert_eq!(highlight("above\n==‹ ›=="), "above\n|");
        // Pressed after typing: the caret steps over the closing mark.
        assert_eq!(highlight("above\n==big|=="), "above\n==big==|");
        // Nothing to make a heading of.
        assert_eq!(highlight("|"), "==|==");
        assert_eq!(highlight("above\n\n|"), "above\n\n==|==");
        assert_eq!(highlight("above\n- |"), "above\n- ==|==");
        assert_eq!(highlight("above\nbeside |"), "above\nbeside ==|==");
        // Four tildes would begin a block of code, whatever is above them.
        assert_eq!(strike("|\nbelow"), "~~‹ ›~~\nbelow");
        assert_eq!(strike("- |"), "- ~~‹ ›~~");
        assert_eq!(strike("- [ ] |"), "- [ ] ~~|~~");
        assert_eq!(strike("~~‹ ›~~\nbelow"), "|\nbelow");

        // In code, and for the marks that never have a space, it is only a space.
        let block = 0..3;
        let code = std::slice::from_ref(&block);
        assert_eq!(
            toggle_emphasis("```\n== ==\n```", 6..7, Emphasis::Highlight, code),
            None
        );
        assert_eq!(toggle_emphasis("* * *", 1..2, Emphasis::Italic, &[]), None);

        for written in [highlight("above\n|\nbelow"), strike("above\n|\nbelow")] {
            let written = written.replace(['‹', '›', '|'], "");
            let more = Parser::new_ext(&written, Options::all()).any(|event| {
                matches!(event, Event::Start(Tag::Heading { .. } | Tag::CodeBlock(_)))
            });
            assert!(!more, "{written}");
        }
    }

    #[test]
    fn each_line_of_a_selection_is_emphasised_inside_its_prefix() {
        assert_eq!(
            bold("‹- one\n- [ ] two\n\n## Three\n> four›"),
            "- **‹one**\n- [ ] **two**\n\n## **Three**\n> **four›**"
        );
        // All of them emphasised already: all are cleared.
        assert_eq!(bold("‹- **one**\n- **two**›"), "- ‹one\n- two›");
        // Some emphasised and some not: the rest are emphasised.
        assert_eq!(bold("‹**one**\ntwo›"), "**‹one**\n**two›**");
        // A selection that starts part of the way through a line.
        assert_eq!(italic("one t‹wo\nthr›ee"), "one t*‹wo*\n*thr›*ee");
    }

    #[test]
    fn positions_past_the_end_are_brought_in() {
        assert_eq!(
            toggle_task("one", 50..60, &[]).map(|c| c.with),
            Some("- [ ] ".into())
        );
        assert!(toggle_emphasis("one", 50..50, Emphasis::Bold, &[]).is_some());
    }

    /// The marks of a long note are looked at a group at a time, which must not change what
    /// is found or written.
    #[test]
    fn a_format_does_the_same_in_a_long_note_as_in_a_short_one() {
        let part = "Some **bold *words* here**, ==lit== and a [link **in** it](https://a.b).\n\n";
        let before = part.repeat(40);
        let long = [before.as_str(), part, &part.repeat(40)].concat();
        let kinds = [
            Emphasis::Bold,
            Emphasis::Italic,
            Emphasis::Strike,
            Emphasis::Code,
            Emphasis::Highlight,
        ];
        let words = part.trim_end().len();
        for start in 0..words {
            for end in start + 1..=words {
                let (short, there) = (start..end, before.len() + start..before.len() + end);
                assert_eq!(
                    state(part, &short, &[]),
                    state(&long, &there, &[]),
                    "{short:?}"
                );
                for kind in kinds {
                    let here = toggle_emphasis(part, short.clone(), kind, &[]);
                    let moved = |at: Range<usize>| before.len() + at.start..before.len() + at.end;
                    let here = here.map(|change| Change {
                        range: moved(change.range),
                        select: moved(change.select),
                        ..change
                    });
                    let there = toggle_emphasis(&long, there.clone(), kind, &[]);
                    assert_eq!(here, there, "{kind:?} {short:?}");
                }
            }
        }
    }
}

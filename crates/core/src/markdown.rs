//! The line scan behind the edit view's styled source (the plan, section 5.2, stage 1).
//!
//! The edit view shows a note's markdown as it is, with the marks dimmed, heading lines
//! bold, done tasks struck through, wiki links in the accent and tags in the secondary
//! colour. This finds where those are. It also says which text is prose, so that
//! spelling is checked there and nowhere else: not in front matter, code, URLs, wiki link
//! targets, tags or the marks themselves (section 3.11).
//!
//! It is a scan of lines and of marks within a line, not a markdown parser: it has no
//! tree, and where markdown is ambiguous it leaves the text plain. The read view parses
//! properly.

pub mod colour;

use std::ops::Range;

use crate::callout::Callout;
use crate::marker;
use crate::{board, due, maths, repeat};

/// How a stretch of the source is drawn. A stretch may be several at once: a done task
/// inside a heading is bold, muted and struck through.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Style {
    /// A markdown mark, or the text of a done task: the muted colour.
    pub muted: bool,
    /// A heading line, or text between `**`.
    pub bold: bool,
    /// Text between `*` or `_`.
    pub italic: bool,
    /// The text of a done task, or text between `~~`.
    pub strike: bool,
    /// A wiki link: the accent.
    pub link: bool,
    /// Inline code: the code background.
    pub code: bool,
    /// A tag (decision 31): the secondary colour.
    pub tag: bool,
    /// Text between `==`: the marker's ink behind it.
    pub highlight: bool,
}

/// A stretch of the source with one style, as a range of bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub range: Range<usize>,
    pub style: Style,
}

/// What the scan found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scan {
    /// The styled stretches, in order. They do not overlap, and plain text has none.
    pub spans: Vec<Span>,
    /// The lines, counted from 0, of each fenced code block, fence lines included.
    pub code_blocks: Vec<Range<usize>>,
    /// How many lines at the top of the note are YAML front matter, its two rules
    /// included. 0 when the note has none.
    pub front_matter: usize,
    /// One flag for every byte of the text: whether it is prose.
    prose: Vec<bool>,
}

const MUTED: u16 = 1;
const BOLD: u16 = 1 << 1;
const ITALIC: u16 = 1 << 2;
const STRIKE: u16 = 1 << 3;
const LINK: u16 = 1 << 4;
const CODE: u16 = 1 << 5;
/// Not prose: spelling is not checked here.
const SKIP: u16 = 1 << 6;
const TAG: u16 = 1 << 7;
const HIGHLIGHT: u16 = 1 << 8;
const STYLES: u16 = MUTED | BOLD | ITALIC | STRIKE | LINK | CODE | TAG | HIGHLIGHT;

impl Scan {
    /// Reuse the rest of the scan for an edit contained in one ordinary line.
    /// Return the new line range as well so spelling can reuse the same boundary.
    pub fn rescan_line(&self, old: &str, new: &str, caret: usize) -> Option<(Self, Range<usize>)> {
        let start = new.get(..caret)?.rfind('\n').map_or(0, |n| n + 1);
        let end = new[caret..].find('\n').map_or(new.len(), |n| caret + n);
        let delta = new.len() as isize - old.len() as isize;
        let previous = end.checked_add_signed(-delta)?;
        let line = &new[start..end];
        if self.prose.len() != old.len()
            || old.get(start..previous)?.contains('\n')
            || old[..start] != new[..start]
            || old[previous..] != new[end..]
            || Fence::open(line).is_some()
            // A block of maths begins or ends with a line like this.
            || line.trim_start().starts_with("$$")
            || old[start..previous].trim_start().starts_with("$$")
            || (start == 0 && line.trim_end() == "---")
            || (self.front_matter == 0 && old.split('\n').next()?.trim_end() == "---")
        {
            return None;
        }
        if self.front_matter != 0 || !self.code_blocks.is_empty() {
            let row = old[..start].bytes().filter(|&b| b == b'\n').count();
            if row < self.front_matter || self.code_blocks.iter().any(|r| r.contains(&row)) {
                return None;
            }
        }
        let mut replacement = scan(line);
        for span in &mut replacement.spans {
            span.range.start += start;
            span.range.end += start;
        }
        let mut result = self.clone();
        result.prose.splice(start..previous, replacement.prose);
        let first = self.spans.partition_point(|s| s.range.end <= start);
        let last = self.spans.partition_point(|s| s.range.start < previous);
        for span in &mut result.spans[last..] {
            span.range.start = span.range.start.checked_add_signed(delta)?;
            span.range.end = span.range.end.checked_add_signed(delta)?;
        }
        result.spans.splice(first..last, replacement.spans);
        Some((result, start..end))
    }

    /// Whether the byte at `offset` is prose.
    pub fn is_prose(&self, offset: usize) -> bool {
        self.prose.get(offset).copied().unwrap_or(false)
    }

    /// The lines, counted from 0, that are not markdown to be formatted: the front
    /// matter and every fenced code block.
    pub fn literal_lines(&self) -> Vec<Range<usize>> {
        let mut lines = Vec::with_capacity(self.code_blocks.len() + 1);
        if self.front_matter > 0 {
            lines.push(0..self.front_matter);
        }
        lines.extend(self.code_blocks.iter().cloned());
        lines
    }

    /// `line`, which starts at byte `start` of the text, with everything that is not
    /// prose replaced by spaces. The result has the same length in bytes, so a range in
    /// it is a range in the line.
    pub fn prose_of(&self, line: &str, start: usize) -> String {
        let mut masked = String::with_capacity(line.len());
        for (offset, character) in line.char_indices() {
            if self.is_prose(start + offset) {
                masked.push(character);
            } else {
                for _ in 0..character.len_utf8() {
                    masked.push(' ');
                }
            }
        }
        masked
    }
}

/// Scans a note's text. The text has `\n` line ends, as the editor holds it.
pub fn scan(text: &str) -> Scan {
    let mut flags = vec![0u16; text.len()];
    let mut code_blocks = Vec::new();

    let mut lines = Vec::new();
    let mut offset = 0;
    for line in text.split('\n') {
        lines.push(offset..offset + line.len());
        offset += line.len() + 1;
    }

    // YAML front matter: an opening `---` on the first line and a closing line.
    let mut first_body_line = 0;
    if lines.first().map(|range| text[range.clone()].trim_end()) == Some("---")
        && let Some(end) = lines
            .iter()
            .skip(1)
            .position(|range| matches!(text[range.clone()].trim_end(), "---" | "..."))
    {
        first_body_line = end + 2;
        for range in &lines[..first_body_line] {
            mark(&mut flags, range.clone(), SKIP);
        }
    }

    let mut fence: Option<(Fence, usize)> = None;
    for (index, range) in lines.iter().enumerate().skip(first_body_line) {
        let line = &text[range.clone()];
        if let Some((open, first_line)) = &fence {
            if open.closed_by(line) {
                mark(&mut flags, range.clone(), MUTED | SKIP);
                code_blocks.push(*first_line..index + 1);
                fence = None;
            } else {
                mark(&mut flags, range.clone(), SKIP);
            }
            continue;
        }
        if let Some(open) = Fence::open(line) {
            mark(&mut flags, range.clone(), MUTED | SKIP);
            fence = Some((open, index));
            continue;
        }
        scan_line(line, range.start, &mut flags);
    }
    // A fence that is never closed runs to the end of the note, as markdown has it.
    if let Some((_, first_line)) = fence {
        code_blocks.push(first_line..lines.len());
    }

    let mut spans: Vec<Span> = Vec::new();
    let mut start = 0;
    while start < flags.len() {
        let style = flags[start] & STYLES;
        let mut end = start + 1;
        while end < flags.len() && flags[end] & STYLES == style {
            end += 1;
        }
        // A line end carries no style of its own, so a run never crosses one unless the
        // lines either side share it.
        if style != 0 {
            spans.push(Span {
                range: start..end,
                style: Style {
                    muted: style & MUTED != 0,
                    bold: style & BOLD != 0,
                    italic: style & ITALIC != 0,
                    strike: style & STRIKE != 0,
                    link: style & LINK != 0,
                    code: style & CODE != 0,
                    tag: style & TAG != 0,
                    highlight: style & HIGHLIGHT != 0,
                },
            });
        }
        start = end;
    }

    Scan {
        spans,
        code_blocks,
        front_matter: first_body_line,
        prose: flags.iter().map(|flag| flag & SKIP == 0).collect(),
    }
}

fn mark(flags: &mut [u16], range: Range<usize>, flag: u16) {
    for slot in &mut flags[range] {
        *slot |= flag;
    }
}

/// An open fence: its character and how many of them. One of `$` is round a formula.
struct Fence {
    character: u8,
    length: usize,
}

/// Whether a line opens or closes a formula that stands by itself: `$$`, alone but for what
/// follows an opening one.
fn is_maths_fence(line: &str) -> bool {
    let trimmed = line.trim_start_matches(' ');
    line.len() - trimmed.len() <= 3
        && trimmed
            .strip_prefix("$$")
            .is_some_and(|rest| !rest.contains('$'))
}

impl Fence {
    fn open(line: &str) -> Option<Fence> {
        let trimmed = line.trim_start_matches(' ');
        if line.len() - trimmed.len() > 3 {
            return None;
        }
        let character = *trimmed.as_bytes().first()?;
        if is_maths_fence(line) {
            return Some(Fence {
                character: b'$',
                length: 2,
            });
        }
        if character != b'`' && character != b'~' {
            return None;
        }
        let length = trimmed
            .bytes()
            .take_while(|byte| *byte == character)
            .count();
        // A backtick fence's info string cannot hold a backtick: that is inline code.
        let info = &trimmed[length..];
        (length >= 3 && !(character == b'`' && info.contains('`')))
            .then_some(Fence { character, length })
    }

    fn closed_by(&self, line: &str) -> bool {
        let trimmed = line.trim_start_matches(' ');
        if line.len() - trimmed.len() > 3 {
            return false;
        }
        let length = trimmed
            .bytes()
            .take_while(|byte| *byte == self.character)
            .count();
        length >= self.length && trimmed[length..].trim().is_empty()
    }
}

/// One line outside front matter and fenced code. `base` is where it starts in the text.
fn scan_line(line: &str, base: usize, flags: &mut [u16]) {
    let bytes = line.as_bytes();
    let mut at = bytes.iter().take_while(|byte| **byte == b' ').count();
    let indent = at;

    // Block quote marks, which may be stacked: `> > text`.
    while indent <= 3 && bytes.get(at) == Some(&b'>') {
        let mut end = at + 1;
        if bytes.get(end) == Some(&b' ') {
            end += 1;
        }
        mark(flags, base + at..base + end, MUTED | SKIP);
        at = end;
        at += bytes[at..].iter().take_while(|byte| **byte == b' ').count();
    }

    let rest = &line[at..];

    // The marker of a callout, alone on a quotation's line: `> [!NOTE]`.
    if at > indent && Callout::from_marker(rest).is_some() {
        mark(flags, base + at..base + line.len(), MUTED | SKIP);
        return;
    }

    // A rule: three or more of `-`, `*` or `_`, with nothing else but spaces.
    if indent <= 3 && is_rule(rest) {
        mark(flags, base + at..base + line.len(), MUTED | SKIP);
        return;
    }

    // An ATX heading: the whole line is bold, the mark muted.
    if indent <= 3 {
        let level = rest.bytes().take_while(|byte| *byte == b'#').count();
        let after = &rest[level..];
        if (1..=6).contains(&level) && (after.is_empty() || after.starts_with([' ', '\t'])) {
            let mark_end = at + level + usize::from(!after.is_empty());
            mark(flags, base..base + line.len(), BOLD);
            mark(flags, base + at..base + mark_end, MUTED | SKIP);
            scan_inline(line, mark_end, base, flags, true);
            return;
        }
    }

    // A list item, and a task box after it.
    let (mut done, mut task) = (false, false);
    if let Some(length) = list_mark(rest) {
        let mut end = at + length;
        let after = &line[end..];
        let boxed = after.as_bytes();
        if boxed.len() >= 3
            && boxed[0] == b'['
            && matches!(boxed[1], b' ' | b'x' | b'X')
            && boxed[2] == b']'
            && (boxed.len() == 3 || boxed[3] == b' ')
        {
            done = boxed[1] != b' ';
            task = true;
            end += (boxed.len()).min(4);
        }
        mark(flags, base + at..base + end, MUTED | SKIP);
        at = end;
    }

    if done {
        mark(flags, base + at..base + line.len(), MUTED | STRIKE);
    }
    // When a todo is due, how often it comes round and where it is on the board are for the
    // app to read.
    if task {
        let text = &line[at..];
        let due = due::find(text).map(|found| found.range);
        let every = repeat::find(text).map(|(range, _)| range);
        let status = board::find(text).map(|(range, _)| range);
        for range in due.into_iter().chain(every).chain(status) {
            mark(flags, base + at + range.start..base + at + range.end, SKIP);
        }
    }
    scan_inline(line, at, base, flags, true);
}

fn is_rule(rest: &str) -> bool {
    let Some(first) = rest.bytes().next() else {
        return false;
    };
    matches!(first, b'-' | b'*' | b'_')
        && rest.bytes().all(|byte| byte == first || byte == b' ')
        && rest.bytes().filter(|byte| *byte == first).count() >= 3
}

/// The length of a list mark at the start of `rest`, with the space after it: `- `, `* `,
/// `+ `, `1. ` or `1) `.
fn list_mark(rest: &str) -> Option<usize> {
    let bytes = rest.as_bytes();
    let mark = match bytes.first()? {
        b'-' | b'*' | b'+' => 1,
        byte if byte.is_ascii_digit() => {
            let digits = bytes
                .iter()
                .take_while(|byte| byte.is_ascii_digit())
                .count();
            if digits > 9 || !matches!(bytes.get(digits), Some(b'.' | b')')) {
                return None;
            }
            digits + 1
        }
        _ => return None,
    };
    (bytes.get(mark) == Some(&b' ')).then_some(mark + 1)
}

/// The marks inside a line, from byte `from`: code, links, wiki links, URLs, tags and
/// emphasis. `tags` is false inside a link's text, where a tag is not one.
fn scan_inline(line: &str, from: usize, base: usize, flags: &mut [u16], tags: bool) {
    let bytes = line.as_bytes();
    // Emphasis is paired after everything else on the line is known, so that a `*` inside
    // code or a URL is never taken for a mark.
    let mut delimiters: Vec<Delimiter> = Vec::new();
    let mut markers = Vec::new();
    let mut at = from;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' if bytes.get(at + 1).is_some_and(u8::is_ascii_punctuation) => {
                mark(flags, base + at..base + at + 1, MUTED | SKIP);
                at += 2;
            }
            b'`' => {
                let ticks = bytes[at..].iter().take_while(|byte| **byte == b'`').count();
                match closing_ticks(bytes, at + ticks, ticks) {
                    Some(close) => {
                        mark(flags, base + at..base + at + ticks, MUTED | SKIP);
                        mark(flags, base + at + ticks..base + close, CODE | SKIP);
                        mark(flags, base + close..base + close + ticks, MUTED | SKIP);
                        at = close + ticks;
                    }
                    None => at += ticks,
                }
            }
            b'$' => match maths::at(line, at) {
                Some((whole, inside)) => {
                    mark(flags, base + whole.start..base + inside.start, MUTED | SKIP);
                    mark(flags, base + inside.start..base + inside.end, SKIP);
                    mark(flags, base + inside.end..base + whole.end, MUTED | SKIP);
                    at = whole.end;
                }
                None => at += 1,
            },
            b'[' if bytes.get(at + 1) == Some(&b'[') => match line[at + 2..].find("]]") {
                Some(length) if length > 0 && !line[at + 2..at + 2 + length].contains('[') => {
                    let inner = at + 2..at + 2 + length;
                    let end = inner.end + 2;
                    mark(flags, base + at..base + end, LINK);
                    mark(flags, base + at..base + inner.start, MUTED | SKIP);
                    mark(flags, base + inner.end..base + end, MUTED | SKIP);
                    // The target is a note's name, not prose; a label after `|` is.
                    match line[inner.clone()].find('|') {
                        Some(bar) => mark(
                            flags,
                            base + inner.start..base + inner.start + bar + 1,
                            SKIP,
                        ),
                        None => mark(flags, base + inner.start..base + inner.end, SKIP),
                    }
                    at = end;
                }
                _ => at += 2,
            },
            b'[' => match link_at(line, at) {
                Some((text_end, end)) => {
                    let image = at > from && bytes[at - 1] == b'!';
                    let start = if image { at - 1 } else { at };
                    mark(flags, base + start..base + at + 1, MUTED | SKIP);
                    mark(flags, base + text_end..base + end, MUTED | SKIP);
                    // The label is scanned in its own right; what follows it is done.
                    scan_inline(&line[..text_end], at + 1, base, flags, false);
                    at = end;
                }
                None => at += 1,
            },
            b'<' => match autolink_or_tag(line, at) {
                Some(end) => {
                    mark(flags, base + at..base + end, SKIP);
                    at = end;
                }
                None => at += 1,
            },
            b'#' if tags => match crate::tags::at(line, at) {
                Some(end) => {
                    mark(flags, base + at..base + end, TAG | SKIP);
                    at = end;
                }
                None => at += 1,
            },
            b'h' | b'w' if at == from || !bytes[at - 1].is_ascii_alphanumeric() => {
                match bare_url(line, at) {
                    Some(end) => {
                        mark(flags, base + at..base + end, SKIP);
                        at = end;
                    }
                    None => at += 1,
                }
            }
            b'=' => {
                let (length, run) = marker::run(line, at);
                markers.extend(run);
                at += length;
            }
            b'*' | b'_' | b'~' => {
                let character = bytes[at];
                let run = bytes[at..]
                    .iter()
                    .take_while(|byte| **byte == character)
                    .count();
                let before = line[..at].chars().next_back();
                let after = line[at + run..].chars().next();
                let space = |c: Option<char>| c.is_none_or(char::is_whitespace);
                let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
                let mut opens = !space(after);
                let mut closes = !space(before);
                // An underscore inside a word is part of it: snake_case is not emphasis.
                if character == b'_' {
                    opens &= !word(before);
                    closes &= !word(after);
                }
                if character != b'~' || run == 2 {
                    delimiters.push(Delimiter {
                        at,
                        character,
                        run,
                        opens,
                        closes,
                    });
                }
                at += run;
            }
            _ => at += 1,
        }
    }
    pair_emphasis(&mut delimiters, base, flags);
    for (open, close) in marker::pairs(line, &markers) {
        let inside = open + marker::MARK.len();
        mark(flags, base + open..base + inside, MUTED | SKIP);
        mark(flags, base + inside..base + close, HIGHLIGHT);
        let end = close + marker::MARK.len();
        mark(flags, base + close..base + end, MUTED | SKIP);
    }
}

/// Where the run of `ticks` backticks that closes inline code starts, looking from `from`.
fn closing_ticks(bytes: &[u8], from: usize, ticks: usize) -> Option<usize> {
    let mut at = from;
    while at < bytes.len() {
        if bytes[at] == b'`' {
            let run = bytes[at..].iter().take_while(|byte| **byte == b'`').count();
            if run == ticks {
                return Some(at);
            }
            at += run;
        } else {
            at += 1;
        }
    }
    None
}

/// An inline link or image whose `[` is at `at`: where its label ends (the `]`) and where
/// the whole link ends. `[label](destination)` and `[label][reference]` are links; a
/// bare `[label]` is left as text.
fn link_at(line: &str, at: usize) -> Option<(usize, usize)> {
    let bytes = line.as_bytes();
    let mut depth = 0usize;
    let mut text_end = None;
    let mut index = at;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => index += 1,
            b'[' => depth += 1,
            b']' => {
                depth -= 1;
                if depth == 0 {
                    text_end = Some(index);
                    break;
                }
            }
            _ => {}
        }
        index += 1;
    }
    let text_end = text_end?;
    let (open, close) = match bytes.get(text_end + 1)? {
        b'(' => (b'(', b')'),
        b'[' => (b'[', b']'),
        _ => return None,
    };
    let mut depth = 0usize;
    let mut index = text_end + 1;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'\\' {
            index += 1;
        } else if byte == open {
            depth += 1;
        } else if byte == close {
            depth -= 1;
            if depth == 0 {
                return Some((text_end, index + 1));
            }
        }
        index += 1;
    }
    None
}

/// `<https://example.com>`, `<sam@example.com>` or an HTML tag at `at`: where it ends.
fn autolink_or_tag(line: &str, at: usize) -> Option<usize> {
    let rest = &line[at + 1..];
    let first = rest.chars().next()?;
    if !(first.is_ascii_alphabetic() || first == '/' || first == '!') {
        return None;
    }
    let length = rest.find('>')?;
    (!rest[..length].contains('<')).then_some(at + 1 + length + 1)
}

/// A URL written out with no marks, at `at`: where it ends.
fn bare_url(line: &str, at: usize) -> Option<usize> {
    let rest = &line[at..];
    let scheme = ["https://", "http://", "www."]
        .into_iter()
        .find(|scheme| rest.starts_with(scheme))?;
    let mut end = rest
        .find(|character: char| character.is_whitespace() || matches!(character, '<' | '>'))
        .unwrap_or(rest.len());
    // Punctuation at the end belongs to the sentence, not the address.
    while end > scheme.len()
        && rest[..end].ends_with(['.', ',', ';', ':', '!', '?', ')', '"', '\'', '*', '_'])
    {
        end -= 1;
    }
    (end > scheme.len()).then_some(at + end)
}

struct Delimiter {
    at: usize,
    character: u8,
    /// How many of the run are still unpaired.
    run: usize,
    opens: bool,
    closes: bool,
}

/// Pairs emphasis marks: each closing run with the nearest opening run before it of the
/// same character. Two of a kind are bold (or struck through, for `~~`), one is italic.
fn pair_emphasis(delimiters: &mut [Delimiter], base: usize, flags: &mut [u16]) {
    for closer in 0..delimiters.len() {
        while delimiters[closer].closes && delimiters[closer].run > 0 {
            let character = delimiters[closer].character;
            let Some(opener) = (0..closer).rev().find(|index| {
                let candidate = &delimiters[*index];
                candidate.character == character && candidate.opens && candidate.run > 0
            }) else {
                break;
            };
            let take = if character == b'~' {
                2
            } else {
                delimiters[opener].run.min(delimiters[closer].run).min(2)
            };
            if delimiters[opener].run < take || delimiters[closer].run < take {
                break;
            }
            // The opener's marks are taken from its inner end, the closer's from its
            // start, so that what is left of a longer run stays on the outside.
            let open_end = delimiters[opener].at + delimiters[opener].run;
            let close_start = delimiters[closer].at;
            let style = match (character, take) {
                (b'~', _) => STRIKE,
                (_, 2) => BOLD,
                _ => ITALIC,
            };
            mark(flags, base + open_end - take..base + open_end, MUTED | SKIP);
            mark(flags, base + open_end..base + close_start, style);
            mark(
                flags,
                base + close_start..base + close_start + take,
                MUTED | SKIP,
            );
            delimiters[opener].run -= take;
            delimiters[closer].run -= take;
            delimiters[closer].at += take;
            // Runs between the pair can no longer pair across it.
            for between in &mut delimiters[opener + 1..closer] {
                between.run = 0;
            }
        }
    }
}

#[cfg(test)]
// A list of one range is what these tests mean to compare with.
#[allow(clippy::single_range_in_vec_init)]
mod tests {
    use super::*;

    /// The scan as text: each styled stretch as its letters and the text it covers.
    /// `m` muted, `b` bold, `i` italic, `s` struck through, `l` link, `c` code, `t` tag.
    fn styled(text: &str) -> Vec<String> {
        scan(text)
            .spans
            .iter()
            .map(|span| {
                let style = span.style;
                let mut letters = String::new();
                for (on, letter) in [
                    (style.muted, 'm'),
                    (style.bold, 'b'),
                    (style.italic, 'i'),
                    (style.strike, 's'),
                    (style.highlight, 'h'),
                    (style.link, 'l'),
                    (style.code, 'c'),
                    (style.tag, 't'),
                ] {
                    if on {
                        letters.push(letter);
                    }
                }
                format!("{letters}:{}", &text[span.range.clone()])
            })
            .collect()
    }

    /// The prose of a text: everything else as spaces.
    fn prose(text: &str) -> String {
        scan(text).prose_of(text, 0)
    }

    /// `text` with each of `hidden` blanked out, first occurrence each, in order.
    fn without(text: &str, hidden: &[&str]) -> String {
        let mut result = text.to_owned();
        let mut from = 0;
        for part in hidden {
            let at = from + result[from..].find(part).unwrap_or(0);
            result.replace_range(at..at + part.len(), &" ".repeat(part.len()));
            from = at + part.len();
        }
        result
    }

    #[test]
    fn words_between_two_equals_signs_are_highlighted() {
        assert_eq!(
            styled("a ==b *c*== d"),
            ["m:==", "h:b ", "mh:*", "ih:c", "mh:*", "m:=="]
        );
        assert_eq!(styled("## ==a=="), ["mb:## ==", "bh:a", "mb:=="]);
        assert!(
            styled("`==a==` x==1 and y==2 ===a===")[1..]
                .iter()
                .all(|span| !span.contains('h'))
        );
        let found = scan("==helo==");
        assert!(!found.is_prose(1) && found.is_prose(2) && !found.is_prose(6));
    }

    #[test]
    fn incremental_scan_matches_full_scan_or_rejects_structural_edits() {
        for (before, after) in [
            ("**one**", "é #tag"),
            ("", "*two*"),
            ("# x", ""),
            ("- [ ] x", "- [x] x"),
        ] {
            for prefix in ["", "# Heading\n", "---\na: b\n---\n"] {
                let old = format!("{prefix}{before}\n**tail**");
                let new = format!("{prefix}{after}\n**tail**");
                let Some((updated, line)) = scan(&old).rescan_line(&old, &new, prefix.len()) else {
                    panic!("ordinary edit rejected for {new:?}")
                };
                assert_eq!(updated, scan(&new));
                assert_eq!(&new[line], after);
            }
        }
        for (before, after, at) in [
            ("a", "a\nb", 3),
            ("a", "```", 3),
            ("---\na", "---\n---", 5),
            ("~~~\na", "~~~\nb", 5),
            ("a\nb", "ab", 1),
        ] {
            assert!(scan(before).rescan_line(before, after, at).is_none());
        }
    }

    #[test]
    fn plain_text_has_no_style_and_is_all_prose() {
        let text = "Sketched the capture panel on paper.\nOne text box.";
        assert!(styled(text).is_empty());
        assert_eq!(prose(text), text);
        assert!(scan("").spans.is_empty());
    }

    #[test]
    fn the_mockup_s_note_is_styled_as_the_mockup_shows() {
        assert_eq!(
            styled("# Saturday 19 December 2026"),
            ["mb:# ", "b:Saturday 19 December 2026"]
        );
        assert_eq!(styled("## 09:15"), ["mb:## ", "b:09:15"]);
        assert_eq!(
            styled("- [x] Global hotkey"),
            ["m:- [x] ", "ms:Global hotkey"]
        );
        assert_eq!(styled("- [ ] Remember unsent text"), ["m:- [ ] "]);
        assert_eq!(
            styled(
                "Call with Sam: **budget approved**, start on the 6th. See [[Project kickoff]]."
            ),
            [
                "m:**",
                "b:budget approved",
                "m:**",
                "ml:[[",
                "l:Project kickoff",
                "ml:]]"
            ]
        );
    }

    #[test]
    fn a_fenced_block_is_code_with_muted_fences() {
        let text = "Before\n```rust\nfn today() {}\n// **not bold**\n```\nAfter";
        assert_eq!(styled(text), ["m:```rust", "m:```"]);
        assert_eq!(scan(text).code_blocks, [1..5]);
        assert_eq!(
            prose(text),
            without(
                text,
                &["```rust", "fn today() {}", "// **not bold**", "```"]
            )
        );
    }

    #[test]
    fn fences_close_only_with_their_own_kind_and_length() {
        let text = "````\n```\nstill code\n~~~\n````\ntext\n~~~\ncode\n~~~";
        assert_eq!(scan(text).code_blocks, [0..5, 6..9]);
        // Never closed: code to the end of the note.
        assert_eq!(scan("a\n```\nb\nc").code_blocks, [1..4]);
        // Three backticks with a backtick after them are inline code, not a fence.
        assert!(scan("```not a fence``` here").code_blocks.is_empty());
    }

    #[test]
    fn front_matter_is_not_prose_and_not_styled() {
        let text = "---\ntitle: Nrothwind **x**\n---\n# Title\n";
        assert_eq!(styled(text), ["mb:# ", "b:Title"]);
        assert_eq!(
            prose(text),
            without(text, &["---", "title: Nrothwind **x**", "---", "# "])
        );
        assert_eq!(scan(text).front_matter, 3);
        assert_eq!(
            scan("---\na: b\n---\n```\ncode\n```\n").literal_lines(),
            [0..3, 3..6]
        );
        // An opening rule with no close is a rule, not front matter.
        assert_eq!(styled("---\ntitle: x\n"), ["m:---"]);
        assert_eq!(scan("---\ntitle: x\n").front_matter, 0);
    }

    #[test]
    fn headings_need_a_space_and_at_most_six_marks() {
        assert_eq!(styled("###### Six"), ["mb:###### ", "b:Six"]);
        assert!(styled("####### Seven").is_empty());
        // With no space it is not a heading, and is a tag.
        assert_eq!(styled("#tag"), ["t:#tag"]);
        assert_eq!(styled("#"), ["mb:#"]);
        assert_eq!(
            styled("# A **b** c"),
            ["mb:# ", "b:A ", "mb:**", "b:b", "mb:**", "b: c"]
        );
    }

    #[test]
    fn lists_quotes_and_rules_have_muted_marks() {
        assert_eq!(styled("- item"), ["m:- "]);
        assert_eq!(styled("  * item"), ["m:* "]);
        assert_eq!(styled("12. item"), ["m:12. "]);
        assert_eq!(styled("3) item"), ["m:3) "]);
        assert_eq!(styled("> quoted"), ["m:> "]);
        assert_eq!(styled("> [!NOTE]"), ["m:> [!NOTE]"]);
        assert_eq!(prose("> [!NOTE]").trim(), "");
        assert_eq!(styled("> - [X] done"), ["m:> - [X] ", "ms:done"]);
        assert_eq!(styled("***"), ["m:***"]);
        assert_eq!(styled("- - -"), ["m:- - -"]);
        // Not marks.
        assert!(styled("-item").is_empty());
        assert!(styled("1.5 metres").is_empty());
        assert_eq!(styled("- [y] not a task"), ["m:- "]);
    }

    #[test]
    fn emphasis_is_paired() {
        assert_eq!(styled("an *italic* word"), ["m:*", "i:italic", "m:*"]);
        assert_eq!(styled("an _italic_ word"), ["m:_", "i:italic", "m:_"]);
        assert_eq!(styled("a __bold__ word"), ["m:__", "b:bold", "m:__"]);
        assert_eq!(styled("~~gone~~"), ["m:~~", "s:gone", "m:~~"]);
        // The marks of the inner pair take the style of the pair around them.
        assert_eq!(
            styled("***both***"),
            ["m:*", "mi:**", "bi:both", "mi:**", "m:*"]
        );
        assert_eq!(
            styled("**bold *and italic* here**"),
            [
                "m:**",
                "b:bold ",
                "mb:*",
                "bi:and italic",
                "mb:*",
                "b: here",
                "m:**"
            ]
        );
    }

    #[test]
    fn marks_that_do_not_pair_are_left_as_text() {
        assert!(styled("2 * 3 * 4").is_empty());
        assert!(styled("snake_case_name and file_name").is_empty());
        assert!(styled("a lone * star").is_empty());
        assert!(styled("**never closed").is_empty());
        assert!(styled("~one tilde~").is_empty());
        assert_eq!(styled("\\*not italic\\*"), ["m:\\", "m:\\"]);
    }

    #[test]
    fn inline_code_is_code_and_hides_marks_inside_it() {
        assert_eq!(
            styled("run `cargo **test**` now"),
            ["m:`", "c:cargo **test**", "m:`"]
        );
        assert_eq!(styled("``a ` b``"), ["m:``", "c:a ` b", "m:``"]);
        assert!(styled("a lone ` tick").is_empty());
        let text = "run `cargo test` now";
        assert_eq!(prose(text), without(text, &["`cargo test`"]));
    }

    #[test]
    fn links_keep_their_text_as_prose_and_hide_their_address() {
        let text = "See [the *site*](https://example.com/a_b) and ![alt](pic.png).";
        assert_eq!(
            styled(text),
            [
                "m:[",
                "m:*",
                "i:site",
                "m:*](https://example.com/a_b)",
                "m:![",
                "m:](pic.png)"
            ]
        );
        assert_eq!(
            prose(text),
            without(
                text,
                &[
                    "[",
                    "*",
                    "*",
                    "](https://example.com/a_b)",
                    "![",
                    "](pic.png)"
                ]
            )
        );
        assert_eq!(styled("[text][ref]"), ["m:[", "m:][ref]"]);
        assert!(styled("[just brackets]").is_empty());
        assert!(styled("[unclosed](http://x").is_empty());
        assert!(prose("[unclosed](http://x").contains("unclosed"));
    }

    #[test]
    fn wiki_links_are_links_and_their_targets_are_not_prose() {
        assert_eq!(
            styled("[[Project kickoff]]"),
            ["ml:[[", "l:Project kickoff", "ml:]]"]
        );
        let text = "See [[Nrothwind]].";
        assert_eq!(prose(text), without(text, &["[[Nrothwind]]"]));
        let text = "See [[Nrothwind|the client]].";
        assert_eq!(prose(text), without(text, &["[[Nrothwind|", "]]"]));
        assert!(styled("[[]]").is_empty());
        assert!(styled("[[never closed").is_empty());
    }

    #[test]
    fn urls_and_tags_are_not_prose() {
        let text = "Go to https://example.com/teh-page. Then <br/> www.example.com, ok";
        assert_eq!(
            prose(text),
            without(
                text,
                &["https://example.com/teh-page", "<br/>", "www.example.com"]
            )
        );
        let text = "<https://example.com> and <sam@example.com>";
        assert_eq!(
            prose(text),
            without(text, &["<https://example.com>", "<sam@example.com>"])
        );
        assert_eq!(prose("a < b and c > d"), "a < b and c > d");
        assert_eq!(prose("show https"), "show https");
    }

    #[test]
    fn a_formula_is_not_prose_and_holds_no_emphasis() {
        let text = "So $a_1 * b_2 * c_3$ it is, for $5 and $6.";
        assert_eq!(prose(text), without(text, &["$a_1 * b_2 * c_3$"]));
        assert_eq!(styled(text), ["m:$", "m:$"]);
        let block = "Before\n\n$$\na_1 * b *\n$$\n\nafter *all*";
        assert_eq!(styled(block), ["m:$$", "m:$$", "m:*", "i:all", "m:*"]);
        assert_eq!(scan(block).literal_lines(), vec![2..5]);
        // Taking a mark away is not an edit inside one line.
        let was = scan("$$\nx\n$$\n");
        assert!(was.rescan_line("$$\nx\n$$\n", "$\nx\n$$\n", 1).is_none());
    }

    #[test]
    fn when_a_todo_is_due_is_not_prose() {
        let text = "- [ ] Bins due:2026-12-25 every:friday status:doing";
        assert_eq!(prose(text).trim(), "Bins");
        // Only a todo is due.
        assert_eq!(prose("Bins every:friday"), "Bins every:friday");
        assert_eq!(prose("Bins status:doing"), "Bins status:doing");
    }

    #[test]
    fn tags_are_tinted_and_not_prose() {
        let text = "Sketched it #desgin and **#work/clients**, issue #123.";
        assert_eq!(
            prose(text),
            without(text, &["#desgin", "**", "#work/clients", "**"])
        );
        assert_eq!(
            styled(text),
            ["t:#desgin", "m:**", "bt:#work/clients", "m:**"]
        );
        assert_eq!(styled("## Notes #work"), ["mb:## ", "b:Notes ", "bt:#work"]);
        // Not in code, a link's text or address, a wiki link or a URL.
        for text in [
            "`#code`",
            "[#label](https://example.com/#x)",
            "[[Note#Heading]]",
            "https://example.com/page#section",
            "C# and a#b",
        ] {
            assert!(
                !styled(text).iter().any(|span| span.starts_with('t')),
                "{text}"
            );
        }
    }

    #[test]
    fn text_in_other_scripts_keeps_its_offsets() {
        let text = "# 日本語 **太字** と `コード`\n- [x] 完了 🦀";
        assert_eq!(
            styled(text),
            [
                "mb:# ",
                "b:日本語 ",
                "mb:**",
                "b:太字",
                "mb:**",
                "b: と ",
                "mb:`",
                "bc:コード",
                "mb:`",
                "m:- [x] ",
                "ms:完了 🦀"
            ]
        );
        let masked = prose(text);
        assert_eq!(masked.len(), text.len());
        assert!(masked.contains("日本語"));
        assert!(!masked.contains("コード"));
    }

    #[test]
    fn spans_are_in_order_and_do_not_overlap() {
        let text = "# H *a* `b`\n\n- [x] **c** [[d|e]] https://f.g\n> ~~h~~ [i](j)\n```\nk\n```\n";
        let scan = scan(text);
        let mut end = 0;
        for span in &scan.spans {
            assert!(span.range.start >= end && span.range.end > span.range.start);
            assert!(text.is_char_boundary(span.range.start));
            assert!(text.is_char_boundary(span.range.end));
            end = span.range.end;
        }
        assert!(end <= text.len());
    }

    /// Anything at all can be typed into a note. No input may panic the scan or make a
    /// span that is not on a character boundary.
    #[test]
    fn any_text_can_be_scanned() {
        let pieces = [
            "*", "_", "~", "`", "[", "]", "(", ")", "<", ">", "#", "-", " ", "\n", "\\", "!", "|",
            "a", "é", "日", "🦀", "http://", "www.", "x]", "[[", "]]", "```", "---", "1.", "> ",
        ];
        // A small deterministic generator: no extra dependency for one test.
        let mut state = 0x2545_f491_4f6c_dd1du64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        for _ in 0..4000 {
            let length = (next() % 24) as usize;
            let text: String = (0..length)
                .map(|_| pieces[(next() % pieces.len() as u64) as usize])
                .collect();
            let scan = scan(&text);
            let mut end = 0;
            for span in &scan.spans {
                assert!(span.range.start >= end, "{text:?}");
                assert!(text.is_char_boundary(span.range.start), "{text:?}");
                assert!(text.is_char_boundary(span.range.end), "{text:?}");
                end = span.range.end;
            }
            assert_eq!(scan.prose_of(&text, 0).len(), text.len(), "{text:?}");
        }
    }
}

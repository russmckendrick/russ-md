//! What a note says about itself: its title, a snippet for the note list, and the file
//! name its title asks for.
//!
//! This is a line scan, not a markdown parser. It is enough for the list; the read view
//! and the index parse properly.

use std::borrow::Cow;
use std::ops::Range;

use crate::callout::Callout;
use crate::html::{self, Piece};
use crate::{emoji, marker};

/// A note's title and the start of its text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub title: String,
    pub snippet: String,
}

/// The longest snippet kept, in characters. Two lines of the note list show far less.
const SNIPPET_LENGTH: usize = 240;

/// Works out a note's title and snippet (the plan, section 3.5).
///
/// The title is the first `# ` heading. With no heading it is the first non-empty line,
/// and with no text at all it is `fallback`, which callers set to the file's name. YAML
/// front matter at the top is skipped. The snippet is the rest of the text with the
/// markdown marks taken out.
pub fn summarise(text: &str, fallback: &str) -> Summary {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let lines: Vec<&str> = body_lines(text);

    let mut in_fence = false;
    let mut markup = Markup::default();
    let mut heading = None;
    let mut first_text = None;
    for (index, line) in lines.iter().enumerate() {
        if is_fence(line) {
            in_fence = !in_fence;
            continue;
        }
        if in_fence
            || markup.says_nothing(line)
            || line.trim().is_empty()
            || is_callout_marker(line)
        {
            continue;
        }
        if first_text.is_none() {
            first_text = Some(index);
        }
        if heading_level(line) == Some(1) {
            heading = Some(index);
            break;
        }
    }
    let title_line = heading.or(first_text);

    let snippet = snippet_of(&lines, title_line);
    let title = title_line
        .map(|index| clean(&spoken(lines[index])))
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| fallback.to_string());
    Summary { title, snippet }
}

/// Whether a heading's text is a time of day, as an entry's is: `14:32`, or `14:32 · Claude`
/// for one an assistant made.
pub(crate) fn is_time(text: &str) -> bool {
    // An entry an assistant made is signed after the time: `14:32 · Claude`.
    let text = text.split_once(" · ").map_or(text, |(time, _)| time);
    let Some((hour, minute)) = text.split_once(':') else {
        return false;
    };
    let number = |part: &str, most: u8| {
        (1..=2).contains(&part.len())
            && part.bytes().all(|byte| byte.is_ascii_digit())
            && part.parse::<u8>().is_ok_and(|value| value <= most)
    };
    number(hour, 23) && minute.len() == 2 && number(minute, 59)
}

/// Whether the line is only the marker of a callout, `> [!NOTE]`, which is not something
/// the note says.
fn is_callout_marker(line: &str) -> bool {
    line.trim_start()
        .strip_prefix('>')
        .is_some_and(|rest| Callout::from_marker(rest).is_some())
}

/// Whether the line is the one under the header of a table, such as `| --- | ---: |`.
fn is_table_rule(line: &str) -> bool {
    let line = line.trim();
    line.contains('|')
        && line.contains('-')
        && line
            .chars()
            .all(|mark| matches!(mark, '|' | '-' | ':' | ' ' | '\t'))
}

/// What the cells of a table's row say, without the lines between them. A line that is part
/// of a cell is written `\|`, and stays.
fn cells_said(row: &str) -> String {
    row.split("\\|")
        .map(|part| part.replace('|', " "))
        .collect::<Vec<_>>()
        .join("|")
}

/// The lines as one run of plain text, without the line at `skip`, cut to the length the
/// note list can use.
pub(crate) fn snippet_of(lines: &[&str], skip: Option<usize>) -> String {
    let mut snippet = String::new();
    let mut length = 0;
    let mut in_fence = false;
    let mut in_table = false;
    let mut markup = Markup::default();
    for (index, line) in lines.iter().enumerate() {
        if is_fence(line) {
            in_fence = !in_fence;
            continue;
        }
        if !in_fence && markup.says_nothing(line) {
            continue;
        }
        // The line under a table's header says only that it is a table.
        if in_table && is_table_rule(line) {
            continue;
        }
        let begins = |under: &&str| is_table_rule(under);
        in_table = !in_fence
            && line.contains('|')
            && (in_table || lines.get(index + 1).is_some_and(begins));
        if Some(index) == skip {
            continue;
        }
        // Code is shown as it is written: a `#` in it is not a heading mark.
        if !in_fence && is_callout_marker(line) {
            continue;
        }
        let cleaned = if in_fence {
            line.split_whitespace().collect::<Vec<_>>().join(" ")
        } else if in_table {
            clean(&emoji::shown(&cells_said(line)))
        } else {
            clean(&emoji::shown(&spoken(line)))
        };
        if cleaned.is_empty() {
            continue;
        }
        if !snippet.is_empty() {
            snippet.push(' ');
            length += 1;
        }
        for character in cleaned.chars() {
            if length >= SNIPPET_LENGTH {
                break;
            }
            snippet.push(character);
            length += 1;
        }
        if length >= SNIPPET_LENGTH {
            break;
        }
    }
    snippet
}

/// The line that holds the note's title, as a byte range of `text` without its line end:
/// the first `# ` heading, or with no such heading the first line with text on it. YAML
/// front matter and fenced code are skipped. `None` when the note has no text.
pub fn title_line(text: &str) -> Option<Range<usize>> {
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut offset = text.len() - body.len();
    let mut lines = body.split_inclusive('\n').map(move |line| {
        let start = offset;
        offset += line.len();
        let body = line.strip_suffix('\n').unwrap_or(line);
        let body = body.strip_suffix('\r').unwrap_or(body);
        start..start + body.len()
    });
    let mut probe = lines.clone();
    if probe.next().is_some_and(|r| text[r].trim_end() == "---")
        && probe.any(|r| matches!(text[r].trim_end(), "---" | "..."))
    {
        lines = probe;
    }

    let mut in_fence = false;
    let mut markup = Markup::default();
    let mut first_text = None;
    for range in lines {
        let line = &text[range.clone()];
        if is_fence(line) {
            in_fence = !in_fence;
            continue;
        }
        if in_fence
            || markup.says_nothing(line)
            || line.trim().is_empty()
            || is_callout_marker(line)
        {
            continue;
        }
        if first_text.is_none() {
            first_text = Some(range.clone());
        }
        if heading_level(line) == Some(1) {
            return Some(range);
        }
    }
    first_text
}

/// The note's title with its markdown marks taken out, as [`summarise`] gives it. `None`
/// when the note has no text, or its title line is nothing but marks (`# `).
pub fn title(text: &str) -> Option<String> {
    let title = clean(&spoken(&text[title_line(text)?]));
    (!title.is_empty()).then_some(title)
}

/// The note with a new title: the line that holds its title is replaced, keeping the
/// marks of a heading if it has them. A note with no text is given the title as its
/// heading. Front matter is before the title line and is not touched.
pub fn retitled(whole: &str, title: &str) -> String {
    match title_line(whole) {
        Some(line) => {
            let marks: String = whole[line.clone()]
                .chars()
                .take_while(|mark| *mark == '#')
                .collect();
            let heading = if marks.is_empty() {
                title.to_owned()
            } else {
                format!("{marks} {title}")
            };
            format!("{}{heading}{}", &whole[..line.start], &whole[line.end..])
        }
        None => format!("{whole}# {title}\n"),
    }
}

/// The note with the line that holds its title put to `line`, as it is written, or
/// without that line when there was none. `None` when the title line is not `expected`:
/// it has been changed since, and is not to be written over.
pub fn with_title_line(whole: &str, expected: Option<&str>, line: Option<&str>) -> Option<String> {
    let at = title_line(whole);
    if at.clone().map(|at| &whole[at]) != expected {
        return None;
    }
    let Some(at) = at else {
        return Some(match line {
            Some(line) => format!("{whole}{line}\n"),
            None => whole.to_owned(),
        });
    };
    let (line, end) = match line {
        Some(line) => (line, at.end),
        // The line goes with its end.
        None => {
            let rest = &whole[at.end..];
            let ending = ["\r\n", "\n"]
                .into_iter()
                .find(|ending| rest.starts_with(ending))
                .map_or(0, str::len);
            ("", at.end + ending)
        }
    };
    Some(format!("{}{line}{}", &whole[..at.start], &whole[end..]))
}

/// The longest file name a title gives, in characters, without the extension. Long
/// enough for a sentence, and well inside the 255 bytes a file name may have even when
/// every character takes four.
const FILE_STEM_LENGTH: usize = 60;

/// The file name a title asks for, without its extension (the plan, section 3.5).
///
/// Characters that are unsafe in a file name are removed: `/`, `:`, `\` and control
/// characters, and full stops at the start, which would hide the file. So are the
/// characters a wiki link reads as its own marks, `#`, `|`, `[` and `]`: a file named
/// `Q# Plan.md` could not be linked to, since `[[Q# Plan]]` is the heading "Plan" of a
/// note "Q", and a rename would write links that point elsewhere. The result is trimmed
/// and cut to a sensible length. `None` when nothing is left.
pub fn file_stem(title: &str) -> Option<String> {
    let kept: String = title
        .chars()
        .filter(|character| {
            !matches!(character, '/' | ':' | '\\' | '#' | '|' | '[' | ']')
                && !character.is_control()
        })
        .collect();
    // Runs of white space, which removing a character can leave, become one space.
    let kept = kept.split_whitespace().collect::<Vec<_>>().join(" ");
    let kept = kept.trim_start_matches(['.', ' ']);
    let cut: String = kept.chars().take(FILE_STEM_LENGTH).collect();
    let cut = cut.trim_end();
    (!cut.is_empty()).then(|| cut.to_owned())
}

/// The lines of the note after any YAML front matter.
fn body_lines(text: &str) -> Vec<&str> {
    let lines: Vec<&str> = text.lines().collect();
    if lines.first().map(|line| line.trim_end()) != Some("---") {
        return lines;
    }
    match lines
        .iter()
        .skip(1)
        .position(|line| matches!(line.trim_end(), "---" | "..."))
    {
        // `position` counted from the second line; skip the closing line as well.
        Some(end) => lines[end + 2..].to_vec(),
        // An opening rule with no close is not front matter.
        None => lines,
    }
}

/// The lines of a note after its front matter, and the number of the first of them, counted
/// from 1.
pub(crate) fn numbered_lines(text: &str) -> (usize, Vec<&str>) {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let lines = body_lines(text);
    (text.lines().count() - lines.len() + 1, lines)
}

/// Whether a note that is not a daily note has nothing in it: no words, picture or code.
/// Only the mark of a heading, which is what a new note begins with, is as good as nothing.
pub fn is_blank(text: &str) -> bool {
    numbered_lines(text)
        .1
        .iter()
        .all(|line| line.trim().trim_start_matches('#').is_empty())
}

pub(crate) fn is_fence(line: &str) -> bool {
    let trimmed = line.trim_start();
    line.len() - trimmed.len() <= 3 && (trimmed.starts_with("```") || trimmed.starts_with("~~~"))
}

/// The level of an ATX heading (`# ` to `###### `), if the line is one.
pub(crate) fn heading_level(line: &str) -> Option<usize> {
    let trimmed = line.trim_start();
    if line.len() - trimmed.len() > 3 {
        return None;
    }
    let level = trimmed.bytes().take_while(|byte| *byte == b'#').count();
    let rest = &trimmed[level..];
    ((1..=6).contains(&level) && (rest.is_empty() || rest.starts_with([' ', '\t'])))
        .then_some(level)
}

/// A line with its markdown marks removed, for showing as plain text.
/// One line of a note as plain words, as the note list shows it: without its list mark,
/// its box, and the marks of links and emphasis.
pub fn plain_line(line: &str) -> String {
    clean(&emoji::shown(line))
}

pub(crate) fn clean(line: &str) -> String {
    let mut rest = line.trim();

    // Block marks, outermost first: quotes, then one heading or list mark, then a task box.
    while let Some(inner) = rest.strip_prefix('>') {
        rest = inner.trim_start();
    }
    if let Some(level) = heading_level(rest) {
        rest = rest[level..].trim().trim_end_matches('#').trim_end();
    } else if let Some(inner) = ["- ", "* ", "+ "]
        .iter()
        .find_map(|mark| rest.strip_prefix(mark))
    {
        rest = inner.trim_start();
    } else {
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0
            && let Some(inner) = rest[digits..]
                .strip_prefix(". ")
                .or_else(|| rest[digits..].strip_prefix(") "))
        {
            rest = inner.trim_start();
        }
    }
    for task in ["[ ] ", "[x] ", "[X] "] {
        if let Some(inner) = rest.strip_prefix(task) {
            rest = inner.trim_start();
            break;
        }
    }

    // Underscores mark emphasis only in pairs around a word; leave single ones alone.
    let out = words(&marker::without(rest)).replace("__", "");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Which lines are only HTML or a comment, such as those that open many a README. They
/// are not a note's title, nor part of the excerpt under it.
#[derive(Default)]
struct Markup {
    comment: bool,
    tag: bool,
}

impl Markup {
    /// Whether this line, the next of the note, says nothing for being markup.
    fn says_nothing(&mut self, line: &str) -> bool {
        if self.comment {
            self.comment = !line.contains("-->");
            return true;
        }
        if self.tag {
            self.tag = !line.contains('>');
            return true;
        }
        let line = line.trim();
        if !line.starts_with('<') {
            return false;
        }
        if line.starts_with("<!--") && !line.contains("-->") {
            self.comment = true;
            return true;
        }
        // A tag written over several lines.
        let opens = line[1..].starts_with(|next: char| next.is_ascii_alphabetic());
        if opens && !line.contains('>') {
            self.tag = true;
            return true;
        }
        !line.is_empty() && spoken(line).trim().is_empty()
    }
}

/// A line that begins with HTML, without its tags and comments. Any other line is as it
/// is, so that `Vec<T>` in a sentence stays.
fn spoken(line: &str) -> Cow<'_, str> {
    if !line.trim_start().starts_with('<') {
        return Cow::Borrowed(line);
    }
    let said = html::pieces(line)
        .into_iter()
        .filter_map(|piece| match piece {
            Piece::Text(range) => Some(&line[range]),
            _ => None,
        })
        .collect::<String>();
    Cow::Owned(
        said.replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&amp;", "&"),
    )
}

/// What is said in a piece of a line, without the marks in it.
fn words(piece: &str) -> String {
    let mut out = String::with_capacity(piece.len());
    let mut remaining = piece;
    while let Some(character) = remaining.chars().next() {
        // Wiki links: [[Target]] and [[Target|shown text]], and ![[Target]] for a note shown.
        if let Some(after) = remaining
            .strip_prefix("[[")
            .or_else(|| remaining.strip_prefix("![["))
            && let Some(end) = after.find("]]")
        {
            // As it is where the note is read.
            out.push_str(&crate::links::parts(&after[..end]).shown());
            remaining = &after[end + 2..];
            continue;
        }
        // A comment is not shown anywhere. Bear writes one after a file.
        if remaining.starts_with("<!--")
            && let Some(end) = remaining.find("-->")
        {
            remaining = &remaining[end + 3..];
            continue;
        }
        // The elements an import writes for a highlight and an underline.
        if let Some(after) = ["<mark>", "</mark>", "<u>", "</u>"]
            .iter()
            .find_map(|tag| remaining.strip_prefix(tag))
        {
            remaining = after;
            continue;
        }
        // Links and images: [text](address) and ![text](address), and one in the other.
        let link = remaining
            .strip_prefix("![")
            .or_else(|| remaining.strip_prefix('['));
        if let Some((text, after)) = link.and_then(link_parts) {
            out.push_str(&words(text));
            remaining = after;
            continue;
        }
        // A mark that is written to be seen.
        if let Some(after) = remaining.strip_prefix('\\')
            && let Some(mark) = after.chars().next().filter(char::is_ascii_punctuation)
        {
            out.push(mark);
            remaining = &after[1..];
            continue;
        }
        if !matches!(character, '*' | '`' | '~') {
            out.push(character);
        }
        remaining = &remaining[character.len_utf8()..];
    }
    out
}

/// The text of a link, and what follows it, from just after the `[` it begins with.
fn link_parts(after: &str) -> Option<(&str, &str)> {
    let close = closing(after, '[', ']')?;
    let address = after[close + 1..].strip_prefix('(')?;
    let end = closing(address, '(', ')')?;
    Some((&after[..close], &address[end + 1..]))
}

/// Where the bracket is that closes one just opened. One in a link's title, between
/// quotation marks, closes nothing.
fn closing(text: &str, open: char, close: char) -> Option<usize> {
    let (mut depth, mut escaped, mut quoted, mut before) = (0usize, false, false, ' ');
    for (at, c) in text.char_indices() {
        let was = std::mem::replace(&mut before, c);
        if std::mem::take(&mut escaped) {
            continue;
        }
        match c {
            '\\' => escaped = true,
            '"' if open == '(' && (quoted || was == ' ') => quoted = !quoted,
            _ if quoted => {}
            c if c == open => depth += 1,
            c if c == close => {
                if depth == 0 {
                    return Some(at);
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_at_the_top_of_a_note_is_not_its_title() {
        let readme = "<!-- lint off\n-->\n<div align=\"center\">\n<picture>\n  <source media=\"x\"\n    srcset=\"d.svg\">\n  <img src=\"l.svg\">\n</picture>\n\n### See your estate\n\n</div>\n\nReads `Vec<T>` &amp; more\n";
        assert_eq!(title(readme).as_deref(), Some("See your estate"));
        let summary = summarise(readme, "README");
        assert_eq!(summary.title, "See your estate");
        assert_eq!(summary.snippet, "Reads Vec<T> &amp; more");
        assert_eq!(
            title("<h1 align=\"center\">Tide &amp; time</h1>\n").as_deref(),
            Some("Tide & time")
        );
        assert_eq!(title("<div>\n</div>\n"), None);
    }

    #[test]
    fn a_highlight_and_an_underline_are_shown_as_plain_words() {
        assert_eq!(
            plain_line("a <mark>b</mark> <u>c</u> <x> 1 < 2"),
            "a b c <x> 1 < 2"
        );
        assert_eq!(plain_line("- [ ] a ==b *c*== x==1 y==2"), "a b c x==1 y==2");
    }

    #[test]
    fn a_link_is_shown_as_its_words() {
        for (line, shown) in [
            (
                "[![A \\[b\\] \\*c\\*](p.png)](https://a.com/x_(y) \"a.com \u{b7} d :) e\") f",
                "A [b] *c* f",
            ),
            ("a ![b](c) [d](e) g", "a b d g"),
            ("[x](y", "[x](y"),
            ("[1] and (2) [", "[1] and (2) ["),
            ("C:\\dir", "C:\\dir"),
            ("[*bold* [in]](a)", "bold [in]"),
        ] {
            assert_eq!(plain_line(line), shown, "{line}");
        }
    }

    #[test]
    fn a_callout_s_marker_is_neither_a_title_nor_in_the_snippet() {
        let text =
            "> [!NOTE]\n> Read this :tada:\n\nThen :rocket: `:rocket:` :white_check_mark:.\n";
        let summary = summarise(text, "File");
        assert_eq!(summary.title, "Read this :tada:");
        assert_eq!(summary.snippet, "Then 🚀 :rocket: ✅.");
        assert_eq!(title(text).as_deref(), Some("Read this :tada:"));
    }

    #[test]
    fn the_title_is_the_first_heading() {
        let summary = summarise(
            "# Project kickoff\n\nAgreed the scope with Sam.\nThree workstreams.\n",
            "file",
        );
        assert_eq!(summary.title, "Project kickoff");
        assert_eq!(
            summary.snippet,
            "Agreed the scope with Sam. Three workstreams."
        );
    }

    #[test]
    fn a_note_with_only_a_heading_mark_is_blank() {
        for blank in [
            "",
            "# ",
            "#\n\n",
            "\u{feff}\r\n",
            "---\ntags: [a]\n---\n\n# \n",
        ] {
            assert!(is_blank(blank), "{blank:?}");
        }
        for written in ["# Plan\n", "Milk", "![](a.png)", "```\n```\n", "- [ ] \n"] {
            assert!(!is_blank(written), "{written:?}");
        }
    }

    #[test]
    fn text_before_the_heading_goes_to_the_snippet() {
        let summary = summarise("Draft, do not share.\n\n# Plan\n\nStep one.\n", "file");
        assert_eq!(summary.title, "Plan");
        assert_eq!(summary.snippet, "Draft, do not share. Step one.");
    }

    #[test]
    fn with_no_heading_the_first_line_is_the_title() {
        let summary = summarise("\n\nMilk, eggs, **bread**\nand butter\n", "Shopping");
        assert_eq!(summary.title, "Milk, eggs, bread");
        assert_eq!(summary.snippet, "and butter");
    }

    #[test]
    fn a_second_level_heading_is_not_the_title_when_a_first_level_one_follows() {
        let summary = summarise("## 09:15\n\n# Saturday\n", "file");
        assert_eq!(summary.title, "Saturday");
        assert_eq!(summary.snippet, "09:15");
    }

    #[test]
    fn an_empty_note_takes_the_file_name() {
        assert_eq!(summarise("", "Untitled").title, "Untitled");
        assert_eq!(summarise("\n  \n", "Untitled").title, "Untitled");
        assert_eq!(summarise("", "Untitled").snippet, "");
    }

    #[test]
    fn front_matter_is_skipped() {
        let summary = summarise(
            "---\ntitle: Not this\ntags: [a, b]\n---\n# Real title\n\nBody.\n",
            "file",
        );
        assert_eq!(summary.title, "Real title");
        assert_eq!(summary.snippet, "Body.");
    }

    #[test]
    fn a_rule_with_no_close_is_not_front_matter() {
        let summary = summarise("---\n# Title\nBody\n", "file");
        assert_eq!(summary.title, "Title");
        assert_eq!(summary.snippet, "--- Body");
    }

    #[test]
    fn a_hash_inside_a_code_block_is_not_a_heading() {
        let summary = summarise("```sh\n# a comment\n```\n\n# Title\n", "file");
        assert_eq!(summary.title, "Title");
        assert_eq!(summary.snippet, "# a comment");
    }

    #[test]
    fn a_link_to_a_heading_reads_as_it_does_in_a_note() {
        let text = "# Sam\n\nRuns [[Plan#Costs]] and [[#Dates]], not [[Plan#Costs|money]].\n";
        let said = "Runs Plan › Costs and Dates, not money.";
        assert_eq!(summarise(text, "file").snippet, said);
    }

    #[test]
    fn marks_are_removed_from_the_snippet() {
        let summary = summarise(
            concat!(
                "# Saturday 19 December 2026\n",
                "## 14:32\n",
                "Call with Sam: **budget approved**, start on the 6th. See [[Project kickoff]].\n",
                "- [x] Global hotkey\n",
                "- [ ] Remember unsent text\n",
                "1. First `code`\n",
                "> A quote with a [link](https://example.com) and ![an image](a.png)\n",
                "[[Reading list|the list]] and snake_case\n",
            ),
            "file",
        );
        assert_eq!(
            summary.snippet,
            "14:32 Call with Sam: budget approved, start on the 6th. See Project kickoff. \
             Global hotkey Remember unsent text First code \
             A quote with a link and an image the list and snake_case"
        );
    }

    #[test]
    fn a_table_is_its_words_in_the_snippet() {
        let said = |text: &str| summarise(text, "").snippet;
        assert_eq!(
            said(
                "# Costs\n\nSo far:\n\n| What | **2027** |\n| --- | ---: |\n| [[Hosting\\|Servers]] | 2,900 |\n| | 1,500 |\n\nThat is all."
            ),
            "So far: What 2027 Servers 2,900 1,500 That is all."
        );
        assert_eq!(said("# T\n\nA | B\n--- | ---\n1 | 2"), "A B 1 2");
        // A line on its own is not a table, and neither is one in code.
        assert_eq!(said("# T\n\ncat a | sort"), "cat a | sort");
        assert_eq!(said("# T\n\n```\n| a |\n| - |\n```\n"), "| a | | - |");
    }

    #[test]
    fn the_snippet_is_cut_to_a_fixed_length() {
        let text = format!("# Title\n{}\n", "word ".repeat(200));
        let summary = summarise(&text, "file");
        assert_eq!(summary.snippet.chars().count(), SNIPPET_LENGTH);
    }

    #[test]
    fn the_title_line_is_found_where_the_summary_finds_the_title() {
        for text in [
            "# Project kickoff\n\nAgreed the scope.\n",
            "Draft, do not share.\n\n# Plan\n\nStep one.\n",
            "\n\nMilk, eggs, **bread**\nand butter\n",
            "## 09:15\n\n# Saturday\n",
            "---\ntitle: Not this\n---\n# Real title\n\nBody.\n",
            "---\n# Title\nBody\n",
            "```sh\n# a comment\n```\n\n# Title\n",
            "\u{feff}# Title\r\n\r\nBody text\r\n",
            "# 日本語のノート\n\n本文\n",
            "No line end",
        ] {
            let summary = summarise(text, "fallback");
            assert_eq!(
                title(text).as_deref(),
                Some(summary.title.as_str()),
                "{text:?}"
            );
        }
        assert_eq!(title_line("# One\n\nTwo\n"), Some(0..5));
        assert_eq!(title_line("Intro\n# One\n"), Some(6..11));
        assert_eq!(title_line("---\na: b\n---\n# One\r\nTwo"), Some(13..18));
        assert_eq!(title_line("\u{feff}# One\n"), Some(3..8));
    }

    #[test]
    fn a_note_with_no_text_has_no_title() {
        assert_eq!(title(""), None);
        assert_eq!(title("\n  \n"), None);
        assert_eq!(title_line(""), None);
        // A heading mark with nothing after it yet: a line, but no title.
        assert_eq!(title("# "), None);
        assert_eq!(title_line("# "), Some(0..2));
        assert_eq!(title("---\na: b\n---\n"), None);
    }

    #[test]
    fn a_file_name_is_the_title_without_what_a_file_name_cannot_hold() {
        assert_eq!(
            file_stem("Project kickoff").as_deref(),
            Some("Project kickoff")
        );
        assert_eq!(
            file_stem("Q3/Q4: plan\\draft").as_deref(),
            Some("Q3Q4 plandraft")
        );
        assert_eq!(file_stem("  .hidden  ").as_deref(), Some("hidden"));
        assert_eq!(file_stem("...").as_deref(), None);
        assert_eq!(file_stem("a\tb\u{7}c").as_deref(), Some("abc"));
        assert_eq!(file_stem("Call: / Sam").as_deref(), Some("Call Sam"));
        assert_eq!(file_stem(" / : ").as_deref(), None);
        assert_eq!(file_stem("").as_deref(), None);
        assert_eq!(
            file_stem("日本語のノート 🦀").as_deref(),
            Some("日本語のノート 🦀")
        );
        assert_eq!(file_stem("v1.2 notes.").as_deref(), Some("v1.2 notes."));
    }

    #[test]
    fn a_file_name_holds_nothing_a_wiki_link_reads_as_a_mark() {
        assert_eq!(
            file_stem("Q# Project kickoff").as_deref(),
            Some("Q Project kickoff")
        );
        assert_eq!(file_stem("Issue #42").as_deref(), Some("Issue 42"));
        assert_eq!(file_stem("Plan | draft").as_deref(), Some("Plan draft"));
        assert_eq!(file_stem("Plan ]] draft").as_deref(), Some("Plan draft"));
        assert_eq!(
            file_stem("[[Kickoff]] [draft]").as_deref(),
            Some("Kickoff draft")
        );
        assert_eq!(file_stem("# | [ ] ]]").as_deref(), None);
    }

    #[test]
    fn a_long_title_is_cut_between_characters() {
        let long = "word ".repeat(40);
        let stem = file_stem(&long).unwrap_or_default();
        assert_eq!(stem.chars().count(), FILE_STEM_LENGTH - 1);
        assert!(stem.ends_with("word"));
        let wide = "🦀".repeat(200);
        let stem = file_stem(&wide).unwrap_or_default();
        assert_eq!(stem.chars().count(), FILE_STEM_LENGTH);
        assert!(stem.len() < 250);
    }

    #[test]
    fn windows_line_endings_and_a_byte_order_mark_are_handled() {
        let summary = summarise("\u{feff}# Title\r\n\r\nBody text\r\n", "file");
        assert_eq!(summary.title, "Title");
        assert_eq!(summary.snippet, "Body text");
    }

    #[test]
    fn text_in_other_scripts_is_not_split_inside_a_character() {
        let summary = summarise("# 日本語のノート\n\n本文は**ここ**から。🦀\n", "file");
        assert_eq!(summary.title, "日本語のノート");
        assert_eq!(summary.snippet, "本文はここから。🦀");
    }

    #[test]
    fn a_signed_entry_is_an_entry() {
        assert!(is_time("14:32"));
        assert!(is_time("14:32 · Claude"));
        assert!(is_time("9:05 · Claude Code"));
        assert!(!is_time("Claude · 14:32"));
        assert!(!is_time("14:32 Claude"));
        assert!(!is_time("25:00 · Claude"));
    }

    #[test]
    fn a_new_title_replaces_the_line_that_holds_it() {
        assert_eq!(retitled("# Old\n\nText\n", "New"), "# New\n\nText\n");
        assert_eq!(
            retitled("---\ntags: [a]\n---\n# Old\r\nText\n", "New"),
            "---\ntags: [a]\n---\n# New\r\nText\n"
        );
        assert_eq!(retitled("Old first line\nMore\n", "New"), "New\nMore\n");
        assert_eq!(retitled("", "New"), "# New\n");
    }

    #[test]
    fn a_title_line_is_put_back_only_while_it_is_the_one_expected() {
        let back = |whole, expected, line| with_title_line(whole, expected, line);
        assert_eq!(
            back("# New\r\nText", Some("# New"), Some("# **Old**")).as_deref(),
            Some("# **Old**\r\nText")
        );
        // A note that had no text has none again.
        assert_eq!(back("# New\n", Some("# New"), None).as_deref(), Some(""));
        // Changed since.
        assert_eq!(back("# Newer\n", Some("# New"), Some("# Old")), None);
        assert_eq!(back("", Some("# New"), Some("# Old")), None);
        assert_eq!(back("", None, Some("# New")).as_deref(), Some("# New\n"));
    }

    #[test]
    fn a_note_shown_in_the_note_is_named_in_the_snippet() {
        let summary = summarise("# Week\n\nWhat there is:\n\n![[Plan|The plan]]\n", "Week");
        assert_eq!(summary.snippet, "What there is: The plan");
    }
}

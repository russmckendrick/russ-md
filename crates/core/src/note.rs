//! What a note says about itself: its title, a snippet for the note list, and the file
//! name its title asks for.
//!
//! This is a line scan, not a markdown parser. It is enough for the list; the read view
//! and the index parse properly.

use std::ops::Range;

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
    let mut heading = None;
    let mut first_text = None;
    for (index, line) in lines.iter().enumerate() {
        if is_fence(line) {
            in_fence = !in_fence;
            continue;
        }
        if in_fence || line.trim().is_empty() {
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
        .map(|index| clean(lines[index]))
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| fallback.to_string());
    Summary { title, snippet }
}

/// The latest entry of a daily note, for the note list: the time of its last `## 14:32`
/// heading and the text under it, as `14:32 Call with Sam`. `None` when the note has no
/// such heading.
///
/// `text` may be the end of a long note and start in the middle of a line.
pub fn latest_entry(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut in_fence = false;
    let mut last = None;
    for (index, line) in lines.iter().enumerate() {
        if is_fence(line) {
            in_fence = !in_fence;
            continue;
        }
        if !in_fence && heading_level(line) == Some(2) && is_time(&clean(line)) {
            last = Some(index);
        }
    }
    let last = last?;
    Some(snippet_of(&lines[last..], None))
}

/// Whether a heading's text is a time of day, as an entry's is: `14:32`, or `14:32 · Claude`
/// for one an assistant made.
fn is_time(text: &str) -> bool {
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

/// The lines as one run of plain text, without the line at `skip`, cut to the length the
/// note list can use.
fn snippet_of(lines: &[&str], skip: Option<usize>) -> String {
    let mut snippet = String::new();
    let mut length = 0;
    let mut in_fence = false;
    for (index, line) in lines.iter().enumerate() {
        if is_fence(line) {
            in_fence = !in_fence;
            continue;
        }
        if Some(index) == skip {
            continue;
        }
        // Code is shown as it is written: a `#` in it is not a heading mark.
        let cleaned = if in_fence {
            line.split_whitespace().collect::<Vec<_>>().join(" ")
        } else {
            clean(line)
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
    let mut offset = 0;
    let mut lines = Vec::new();
    for line in text.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let body = line.strip_suffix('\n').unwrap_or(line);
        let body = body.strip_suffix('\r').unwrap_or(body);
        lines.push(start..start + body.len());
    }
    let line = |range: &Range<usize>| &text[range.clone()];
    // A byte order mark is not part of the first line.
    if let Some(first) = lines.first_mut()
        && text[first.clone()].starts_with('\u{feff}')
    {
        first.start += '\u{feff}'.len_utf8();
    }
    let mut skip = 0;
    if lines.first().map(|range| line(range).trim_end()) == Some("---")
        && let Some(end) = lines
            .iter()
            .skip(1)
            .position(|range| matches!(line(range).trim_end(), "---" | "..."))
    {
        skip = end + 2;
    }

    let mut in_fence = false;
    let mut first_text = None;
    for range in lines.iter().skip(skip) {
        let line = line(range);
        if is_fence(line) {
            in_fence = !in_fence;
            continue;
        }
        if in_fence || line.trim().is_empty() {
            continue;
        }
        if first_text.is_none() {
            first_text = Some(range.clone());
        }
        if heading_level(line) == Some(1) {
            return Some(range.clone());
        }
    }
    first_text
}

/// The note's title with its markdown marks taken out, as [`summarise`] gives it. `None`
/// when the note has no text, or its title line is nothing but marks (`# `).
pub fn title(text: &str) -> Option<String> {
    let title = clean(&text[title_line(text)?]);
    (!title.is_empty()).then_some(title)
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

fn is_fence(line: &str) -> bool {
    let trimmed = line.trim_start();
    line.len() - trimmed.len() <= 3 && (trimmed.starts_with("```") || trimmed.starts_with("~~~"))
}

/// The level of an ATX heading (`# ` to `###### `), if the line is one.
fn heading_level(line: &str) -> Option<usize> {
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
    clean(line)
}

fn clean(line: &str) -> String {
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

    let mut out = String::with_capacity(rest.len());
    let mut remaining = rest;
    while let Some(character) = remaining.chars().next() {
        // Wiki links: [[Target]] and [[Target|shown text]].
        if let Some(after) = remaining.strip_prefix("[[")
            && let Some(end) = after.find("]]")
        {
            let inner = &after[..end];
            out.push_str(inner.rsplit('|').next().unwrap_or(inner));
            remaining = &after[end + 2..];
            continue;
        }
        // Links and images: [text](address) and ![text](address).
        let link = remaining
            .strip_prefix("![")
            .or_else(|| remaining.strip_prefix('['));
        if let Some(after) = link
            && let Some(close) = after.find("](")
            && let Some(end) = after[close + 2..].find(')')
            && !after[..close].contains('[')
        {
            out.push_str(&after[..close]);
            remaining = &after[close + 2 + end + 1..];
            continue;
        }
        if !matches!(character, '*' | '`' | '~') {
            out.push(character);
        }
        remaining = &remaining[character.len_utf8()..];
    }
    // Underscores mark emphasis only in pairs around a word; leave single ones alone.
    let out = out.replace("__", "");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn the_latest_entry_of_a_daily_note_is_its_last_time_heading() {
        let note = "# Saturday 19 December 2026\n\n## 09:15\n\nStand-up.\n\n## 14:32\n\n\
                    Call with **Sam**: budget approved.\nSee [[Project kickoff]].\n";
        assert_eq!(
            latest_entry(note).as_deref(),
            Some("14:32 Call with Sam: budget approved. See Project kickoff.")
        );
        // The end of a long note may start in the middle of a line.
        assert_eq!(
            latest_entry("f a sentence.\n\n## 7:05\n\nEarly.").as_deref(),
            Some("7:05 Early.")
        );
    }

    #[test]
    fn a_heading_that_is_not_a_time_is_not_an_entry() {
        assert_eq!(latest_entry("# Saturday\n\nNothing yet.\n"), None);
        assert_eq!(
            latest_entry("## Plans\n\n## 25:00\n\n## 14:3\n\n### 14:32\n"),
            None
        );
        // A time heading inside a code block is code.
        assert_eq!(latest_entry("```\n## 14:32\n```\n"), None);
        // An entry with nothing under it yet is still the latest.
        assert_eq!(
            latest_entry("## 09:00\n\nOne.\n\n## 10:00\n").as_deref(),
            Some("10:00")
        );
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
}

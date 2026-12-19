//! What a note says about itself: its title and a snippet for the note list.
//!
//! This is a line scan, not a markdown parser. It is enough for the list; the read view
//! and the index parse properly.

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

    let mut snippet = String::new();
    let mut length = 0;
    let mut in_fence = false;
    for (index, line) in lines.iter().enumerate() {
        if is_fence(line) {
            in_fence = !in_fence;
            continue;
        }
        if Some(index) == title_line {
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

    let title = title_line
        .map(|index| clean(lines[index]))
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| fallback.to_string());
    Summary { title, snippet }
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
}

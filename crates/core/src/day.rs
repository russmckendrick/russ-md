//! What a daily note says (the plan, section 3.2): what was written in it, a line for each
//! entry, for the calendar of the days, and whether anything was written in it at all.
//!
//! Like [`crate::note`] this is a line scan and not a markdown parser.

use crate::lang;
use crate::note::{clean, heading_level, is_fence, is_time, numbered_lines, snippet_of};
use crate::todo;

/// One thing written in a daily note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The line it begins on, counted from 1.
    pub line: usize,
    /// The time over it, `14:32`, if it is an entry made at one.
    pub time: Option<String>,
    /// What it says, as one run of plain text cut to the length of a snippet.
    pub text: String,
}

/// What a run of lines is of.
enum Part {
    /// What is under the title, and what is before any heading.
    Loose,
    /// The Todo section. Its items are left out: they are listed as todos.
    Todo,
    /// An entry, headed with its time.
    At(String),
    /// Anything under another heading, which is the first of its words.
    Headed,
}

/// What was written in a daily note, in the order it is there. The title says only which
/// day it is and the items of the Todo section are todos, so neither is here.
pub fn entries(text: &str) -> Vec<Entry> {
    let (first, lines) = numbered_lines(text);
    let mut entries = Vec::new();
    let mut part = Part::Loose;
    let (mut from, mut titled, mut in_fence) = (0, false, false);
    for (at, line) in lines.iter().enumerate() {
        if is_fence(line) {
            in_fence = !in_fence;
            continue;
        }
        let Some(level) = heading_level(line).filter(|level| !in_fence && *level <= 2) else {
            continue;
        };
        entries.extend(entry(&part, first + from, &lines[from..at]));
        from = at;
        let said = clean(line);
        part = if level == 1 && !titled {
            titled = true;
            from = at + 1;
            Part::Loose
        } else if todo::is_heading(&said) {
            Part::Todo
        } else if level == 2 && is_time(&said) {
            let time = said.split(" · ").next().unwrap_or_default();
            Part::At(time.to_owned())
        } else {
            Part::Headed
        };
    }
    entries.extend(entry(&part, first + from, &lines[from..]));
    entries
}

/// The entry that `lines` make, the first of which is line `line` of the note. `None` when
/// they say nothing.
fn entry(part: &Part, line: usize, lines: &[&str]) -> Option<Entry> {
    // The heading of an entry is its time, and that of the Todo section says nothing.
    let under = lines.get(1..).unwrap_or_default();
    let (said, time) = match part {
        Part::Loose => (lines.to_vec(), None),
        Part::Headed => (lines.to_vec(), None),
        Part::At(time) => (under.to_vec(), Some(time.clone())),
        Part::Todo => (not_items(under), None),
    };
    let mut text = snippet_of(&said, None);
    if text.is_empty() && has_picture(&said) {
        text = PICTURE.to_owned();
    }
    if text.is_empty() && time.is_none() {
        return None;
    }
    // Loose text is gone to where it begins, and not at the empty line above it.
    let above = match part {
        Part::Loose => lines
            .iter()
            .take_while(|line| line.trim().is_empty())
            .count(),
        _ => 0,
    };
    Some(Entry {
        line: line + above,
        time,
        text,
    })
}

/// What is said of a picture that has no words of its own.
const PICTURE: &str = lang::notes::picture();

fn has_picture(lines: &[&str]) -> bool {
    lines.iter().any(|line| line.contains("!["))
}

/// The lines that are neither the items of a list nor under one.
fn not_items<'a>(lines: &[&'a str]) -> Vec<&'a str> {
    let mut in_item = false;
    lines
        .iter()
        .copied()
        .filter(|line| {
            let start = line.trim_start();
            if ["- ", "* ", "+ "]
                .iter()
                .any(|mark| start.starts_with(mark))
            {
                in_item = true;
            } else if !start.is_empty() && start.len() == line.len() {
                in_item = false;
            }
            !in_item
        })
        .collect()
}

/// Whether a line is the mark of an item, or its box, with nothing after it.
fn is_empty_item(line: &str) -> bool {
    matches!(line.trim(), "-" | "*" | "+" | "- [ ]" | "* [ ]" | "+ [ ]")
}

/// Whether nothing has been written in a daily note: it has its title, its Todo section
/// with no items, and perhaps a comment, which is how one is made.
pub fn is_blank(text: &str) -> bool {
    let (_, lines) = numbered_lines(text);
    let (mut titled, mut in_comment) = (false, false);
    lines.iter().all(|line| {
        let said = line.trim();
        if in_comment || said.starts_with("<!--") {
            in_comment = !said.contains("-->");
            return true;
        }
        match heading_level(line) {
            Some(1) if !titled => {
                titled = true;
                true
            }
            Some(_) => {
                let heading = clean(line);
                heading.is_empty() || todo::is_heading(&heading)
            }
            None => said.is_empty() || is_empty_item(said),
        }
    })
}

/// The line under a daily note in the note list when it has no entry with a time: the start
/// of what it says, without the heading of the Todo section, which every one of them has.
pub fn snippet(text: &str) -> String {
    let (_, lines) = numbered_lines(text);
    let (mut titled, mut in_fence) = (false, false);
    let said: Vec<&str> = lines
        .into_iter()
        .filter(|line| {
            if is_fence(line) {
                in_fence = !in_fence;
            }
            match heading_level(line).filter(|_| !in_fence) {
                Some(1) if !titled => {
                    titled = true;
                    false
                }
                Some(_) => !todo::is_heading(&clean(line)),
                None => in_fence || !is_empty_item(line),
            }
        })
        .collect();
    let snippet = snippet_of(&said, None);
    if snippet.is_empty() && has_picture(&said) {
        return PICTURE.to_owned();
    }
    snippet
}

/// The latest entry of a daily note, for the note list: its time and what is under it, as
/// `14:32 Call with Sam`. `None` when the note has no entry with a time.
///
/// `text` may be the end of a long note and start in the middle of a line.
pub fn latest(text: &str) -> Option<String> {
    let last = entries(text)
        .into_iter()
        .rfind(|entry| entry.time.is_some())?;
    let time = last.time?;
    Some(if last.text.is_empty() {
        time
    } else {
        format!("{time} {}", last.text)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str) -> Vec<(usize, Option<String>, String)> {
        entries(text)
            .into_iter()
            .map(|entry| (entry.line, entry.time, entry.text))
            .collect()
    }

    fn line(line: usize, time: &str, text: &str) -> (usize, Option<String>, String) {
        let time = (!time.is_empty()).then(|| time.to_owned());
        (line, time, text.to_owned())
    }

    #[test]
    fn a_day_is_read_an_entry_at_a_time() {
        let text = concat!(
            "# Saturday 19 December 2026\n",
            "\n",
            "A quiet one.\n",
            "\n",
            "## Todo\n",
            "\n",
            "- [x] Ring Sam\n",
            "  about the budget\n",
            "- [ ] Post the parcel\n",
            "\n",
            "## 09:15\n",
            "\n",
            "Call with **Sam**: budget approved.\n",
            "\n",
            "### After it\n",
            "\n",
            "Wrote it up.\n",
            "\n",
            "## 14:32 · Claude\n",
            "\n",
            "Filed the notes.\n",
            "\n",
            "## Dentist\n",
            "\n",
            "Bring the form.\n",
        );
        assert_eq!(
            said(text),
            [
                line(3, "", "A quiet one."),
                line(
                    11,
                    "09:15",
                    "Call with Sam: budget approved. After it Wrote it up."
                ),
                line(19, "14:32", "Filed the notes."),
                line(23, "", "Dentist Bring the form."),
            ]
        );
    }

    #[test]
    fn a_picture_with_no_words_says_that_it_is_one() {
        let text = "# Sunday\n\n## Todo\n\n- [x] Done\n\n![](a.png)\n\n## 19:29\n\n![](b.png)\n";
        assert_eq!(
            said(text),
            [line(3, "", "Picture"), line(9, "19:29", "Picture")]
        );
        assert_eq!(latest(text).as_deref(), Some("19:29 Picture"));
        assert_eq!(snippet("# Sunday\n\n## Todo\n\n![](a.png)\n"), "Picture");
    }

    #[test]
    fn a_time_with_nothing_under_it_is_an_entry_and_code_is_not_a_heading() {
        assert_eq!(said("## 10:00\n"), [line(1, "10:00", "")]);
        assert_eq!(
            latest("## 09:00\n\nOne.\n\n## 10:00\n").as_deref(),
            Some("10:00")
        );
        assert_eq!(said("```\n## 14:32\n```\n"), [line(1, "", "## 14:32")]);
        assert_eq!(latest("```\n## 14:32\n```\n"), None);
        assert_eq!(latest("## Plans\n\n## 25:00\n\n### 14:32\n"), None);
    }

    #[test]
    fn the_latest_is_the_last_time_heading_of_the_text_there_is() {
        let note = "# Saturday 19 December 2026\n\n## 09:15\n\nStand-up.\n\n## 14:32\n\n\
                    Call with **Sam**: budget approved.\nSee [[Project kickoff]].\n";
        assert_eq!(
            latest(note).as_deref(),
            Some("14:32 Call with Sam: budget approved. See Project kickoff.")
        );
        // The end of a long note may start in the middle of a line.
        assert_eq!(
            latest("f a sentence.\n\n## 7:05\n\nEarly.").as_deref(),
            Some("7:05 Early.")
        );
        assert_eq!(latest("# Saturday\n\nNothing yet.\n"), None);
    }

    #[test]
    fn lines_are_counted_from_the_top_of_the_file() {
        let text = "---\nmood: good\n---\n# Monday\n\n## 08:00\n\nUp early.\n";
        assert_eq!(said(text), [line(6, "08:00", "Up early.")]);
    }

    #[test]
    fn a_day_nobody_wrote_in_is_blank() {
        for blank in [
            "",
            "# Saturday 26 December 2026\n\n## Todo\n\n",
            "\u{feff}# Saturday 26 December 2026\r\n\r\n## Todo\r\n\r\n",
            "---\nmood:\n---\n# Saturday\n\n## To do\n\n- [ ] \n-\n",
            "# Saturday\n\n<!-- What\nwent well? -->\n\n## Todo\n",
        ] {
            assert!(is_blank(blank), "{blank:?}");
            assert_eq!(snippet(blank), "", "{blank:?}");
        }
        for written in [
            "# Saturday\n\n## Todo\n\n- [ ] Ring Sam\n",
            "# Saturday\n\n## 14:32\n",
            "# Saturday\n\n## Dentist\n",
            "# Saturday\n\n![](a.png)\n",
            "# Saturday\n\n<img src=\"a.png\">\n",
            "# Saturday\n\n```\n```\n",
            "# Saturday\n\n# Another\n",
        ] {
            assert!(!is_blank(written), "{written:?}");
        }
    }

    #[test]
    fn the_line_in_the_list_leaves_out_the_todo_heading() {
        let text = "# Wednesday\n\n## Todo\n\n- [x] Sort the website\n\nAnd a walk.\n";
        assert_eq!(snippet(text), "Sort the website And a walk.");
        assert_eq!(snippet("# Todo\n\nText\n"), "Text");
    }
}

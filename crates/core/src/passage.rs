//! Parts of a note, and the changes an assistant may make to one (the plan, section 3.10).
//!
//! Everything here works on a note's text as the editor holds it, with `\n` line ends and
//! no byte order mark ([`crate::text::decode`]), and touches nothing on the disk. The MCP
//! server reads the file, calls one of these, and saves the result the way the app saves
//! (`vault::save_note`), so line endings come back as they were. None of them changes
//! YAML front matter.

use crate::reading::only_tags;
use std::ops::Range;

use pulldown_cmark::{Event, HeadingLevel, Parser, Tag, TagEnd};

use crate::daily;
use crate::{links, marker};

/// A token for a file's contents: the same contents always give the same token, and a
/// change gives another. `read_note` hands it out and `replace_text` asks for it back, so
/// that a passage is never replaced in a note that has changed since it was read. It is
/// not a secret and not a signature, only a way to notice a change (FNV-1a, 64 bits,
/// with the length).
pub fn version(contents: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in contents.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}-{:x}", contents.len())
}

/// The YAML front matter at the top of a note, closing line and its line break included.
pub fn front_matter(text: &str) -> Option<Range<usize>> {
    let mut lines = text.split_inclusive('\n');
    let first = lines.next()?;
    if first.trim_end() != "---" {
        return None;
    }
    let mut end = first.len();
    for line in lines {
        end += line.len();
        if matches!(line.trim_end(), "---" | "...") {
            return Some(0..end);
        }
    }
    // An opening rule with no close is not front matter.
    None
}

/// Where a note's body begins: after its front matter and the blank lines below it, or
/// at the start when it has none. A note opens with the caret here.
pub fn body_start(text: &str) -> usize {
    let Some(front) = front_matter(text) else {
        return 0;
    };
    let mut start = front.end;
    for line in text[front.end..].split_inclusive('\n') {
        if !line.trim().is_empty() || !line.ends_with('\n') {
            break;
        }
        start += line.len();
    }
    start
}

/// Where the caret goes in a note that has just been opened: where its body begins, or,
/// when the body opens with blocks that are HTML tags and nothing else, as many a README
/// does, on the blank line after them. None of them is then shown as markup before
/// anything has been done.
pub fn opening_caret(text: &str) -> usize {
    let body = body_start(text);
    let length = |from: usize, blank: bool| -> usize {
        text[from..]
            .split_inclusive('\n')
            .take_while(|line| line.trim().is_empty() == blank)
            .map(str::len)
            .sum()
    };
    let (mut caret, mut from) = (body, body);
    loop {
        let start = from + length(from, true);
        let end = start + length(start, false);
        if start == end {
            // There is nothing but tags, so there is nowhere better than the top.
            return body;
        }
        if !only_tags(&text[start..end]) {
            return caret;
        }
        (caret, from) = (end, end);
    }
}

/// One heading in a note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heading {
    /// 1 for `#` to 6 for `######`.
    pub level: u8,
    /// What the heading says, without its marks.
    pub text: String,
    /// The heading's line, in bytes of the note, without its line break.
    pub range: Range<usize>,
    /// The line it is on, counted from 1.
    pub line: usize,
}

/// The headings of a note, in order. A `#` in a code block or in front matter is not one.
pub fn headings(text: &str) -> Vec<Heading> {
    let mut line_at = line_counter(text);
    let mut found = Vec::new();
    let mut inside: Option<(u8, Range<usize>, String)> = None;
    for (event, range) in Parser::new_ext(text, links::options()).into_offset_iter() {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                inside = Some((level_number(level), range, String::new()));
            }
            Event::Text(piece) | Event::Code(piece) => {
                if let Some((_, _, said)) = inside.as_mut() {
                    said.push_str(&piece);
                }
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some((level, range, said)) = inside.take() {
                    let line = text[range.clone()].trim_end_matches(['\n', '\r']);
                    found.push(Heading {
                        level,
                        text: marker::without(said.trim()),
                        range: range.start..range.start + line.len(),
                        line: line_at(range.start),
                    });
                }
            }
            _ => {}
        }
    }
    found
}

/// Whether the first of a note's `headings` is its own title: a `#` heading with nothing
/// before it but the front matter.
pub fn opens_with_title(text: &str, headings: &[Heading]) -> bool {
    headings.first().is_some_and(|first| {
        first.level == 1
            && text
                .get(body_start(text)..first.range.start)
                .is_none_or(|before| before.trim().is_empty())
    })
}

fn level_number(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

/// Count each newline just once as the parser walks the note.
fn line_counter(text: &str) -> impl FnMut(usize) -> usize + '_ {
    let (mut previous, mut line) = (0, 1);
    move |at| {
        if at < previous {
            line = 1;
            previous = 0;
        }
        line += text.as_bytes()[previous..at]
            .iter()
            .filter(|&&b| b == b'\n')
            .count();
        previous = at;
        line
    }
}

/// The line a byte of the text is on, counted from 1.
pub fn line_of(text: &str, offset: usize) -> usize {
    let offset = offset.min(text.len());
    text.as_bytes()[..offset]
        .iter()
        .filter(|byte| **byte == b'\n')
        .count()
        + 1
}

/// A heading and everything under it, up to the next heading of the same level or a
/// higher one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub heading: Heading,
    /// From the start of the heading's line to the start of the next section, or to the
    /// end of the note.
    pub range: Range<usize>,
}

/// The section a heading opens. The heading is named as a link names one: without regard
/// to case or to how much space is between the words, and with or without its `#` marks.
/// The first heading that matches is the one meant.
pub fn section(text: &str, wanted: &str) -> Option<Section> {
    let wanted = fold(wanted.trim_start_matches('#'));
    if wanted.is_empty() {
        return None;
    }
    let headings = headings(text);
    let at = headings
        .iter()
        .position(|heading| fold(&heading.text) == wanted)?;
    let heading = headings[at].clone();
    let end = headings[at + 1..]
        .iter()
        .find(|next| next.level <= heading.level)
        .map_or(text.len(), |next| next.range.start);
    Some(Section {
        range: heading.range.start..end,
        heading,
    })
}

fn fold(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Lines `from` to `to` of a note, both counted from 1 and both included, and how many
/// lines the note has. A range past the end gives what there is.
pub fn lines(text: &str, from: usize, to: usize) -> (String, usize) {
    let all: Vec<&str> = text.split_inclusive('\n').collect();
    let from = from.max(1);
    let picked = all
        .iter()
        .skip(from - 1)
        .take(to.saturating_sub(from - 1))
        .copied()
        .collect();
    (picked, all.len())
}

/// The note with text added at its end, one empty line below what is there. `None` when
/// there is nothing but white space to add. The note ends in a line break afterwards only
/// if it did before; an empty note is given one.
pub fn append(text: &str, addition: &str) -> Option<String> {
    let body = daily::captured(addition)?;
    let gap = if text.is_empty() || text.ends_with("\n\n") {
        ""
    } else if text.ends_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    let end = if text.is_empty() || text.ends_with('\n') {
        "\n"
    } else {
        ""
    };
    Some(format!("{text}{gap}{body}{end}"))
}

/// Why text could not be added under a heading.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoSection {
    /// There is nothing but white space to add.
    Nothing,
    /// The note has no such heading.
    NoHeading,
}

/// The note with text added at the end of one heading's section: after what the section
/// already holds, one empty line below it, and one empty line above whatever follows.
pub fn append_to_section(text: &str, heading: &str, addition: &str) -> Result<String, NoSection> {
    let body = daily::captured(addition).ok_or(NoSection::Nothing)?;
    let section = section(text, heading).ok_or(NoSection::NoHeading)?;
    let before = text[..section.range.end].trim_end_matches('\n');
    let after = &text[section.range.end..];
    let end = if !after.is_empty() {
        "\n\n"
    } else if text.ends_with('\n') {
        "\n"
    } else {
        ""
    };
    Ok(format!("{before}\n\n{body}{end}{after}"))
}

/// Why a passage was not replaced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoReplace {
    /// No passage was given to look for.
    Empty,
    /// The passage is not in the note.
    NotFound,
    /// The passage is in the note this many times, so which one is meant is not known.
    Several(usize),
    /// The passage is in the note's front matter, or runs into it.
    FrontMatter,
    /// The replacement is the passage itself.
    Same,
}

/// A passage replaced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replaced {
    /// The note afterwards.
    pub text: String,
    /// The line the passage started on, counted from 1.
    pub line: usize,
    /// The lines the passage was in, as they were and as they are now: what a preview
    /// shows.
    pub before: String,
    pub after: String,
}

/// Replaces one exact passage of a note with another. The passage must be in the note
/// exactly once and must not touch the front matter. Line ends in what is given are read
/// as `\n`, which is what the text has.
pub fn replace_once(text: &str, old: &str, new: &str) -> Result<Replaced, NoReplace> {
    let old = plain_line_ends(old);
    let new = plain_line_ends(new);
    if old.is_empty() {
        return Err(NoReplace::Empty);
    }
    let mut places = text.match_indices(old.as_str()).map(|(at, _)| at);
    let Some(at) = places.next() else {
        return Err(NoReplace::NotFound);
    };
    let more = places.count();
    if more > 0 {
        return Err(NoReplace::Several(more + 1));
    }
    if front_matter(text).is_some_and(|front| at < front.end) {
        return Err(NoReplace::FrontMatter);
    }
    if old == new {
        return Err(NoReplace::Same);
    }
    let end = at + old.len();
    // The whole lines the passage is in, for showing the change.
    let line_start = text[..at].rfind('\n').map_or(0, |found| found + 1);
    let line_end = text[end..]
        .find('\n')
        .map_or(text.len(), |found| end + found);
    let before = text[line_start..line_end].to_owned();
    let after = format!("{}{new}{}", &text[line_start..at], &text[end..line_end]);
    Ok(Replaced {
        text: format!("{}{new}{}", &text[..at], &text[end..]),
        line: line_of(text, at),
        before,
        after,
    })
}

fn plain_line_ends(given: &str) -> String {
    given.replace("\r\n", "\n").replace('\r', "\n")
}

/// One checkbox item in a note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    /// The line its box is on, counted from 1.
    pub line: usize,
    pub done: bool,
    /// The rest of the box's line, as written.
    pub text: String,
    /// The box itself, `[ ]` or `[x]`, in bytes of the note.
    pub marker: Range<usize>,
}

/// The checkbox items of a note, in order. A box in a code block is not one.
pub fn tasks(text: &str) -> Vec<Task> {
    if !text.contains('[') {
        return Vec::new();
    }
    let mut line_at = line_counter(text);
    Parser::new_ext(text, links::options())
        .into_offset_iter()
        .filter_map(|(event, range)| {
            let Event::TaskListMarker(done) = event else {
                return None;
            };
            // Only a box that reads as one is offered: it is what gets written to.
            if !matches!(text.get(range.clone()), Some("[ ]" | "[x]" | "[X]")) {
                return None;
            }
            let line_end = text[range.end..]
                .find('\n')
                .map_or(text.len(), |found| range.end + found);
            Some(Task {
                line: line_at(range.start),
                done,
                text: text[range.end..line_end].trim().to_owned(),
                marker: range,
            })
        })
        .collect()
}

/// Why a checkbox item was not ticked or unticked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoTask {
    /// The note has no item with that text (on that line, if a line was given).
    NotFound,
    /// Several items have that text and no line said which.
    Several(Vec<usize>),
    /// The item is already as asked.
    Already,
}

/// One checkbox item, named by its text, as [`tasks`] gives it, so that a note which has
/// changed since it was listed cannot have the wrong item changed; `line` chooses between
/// items with the same text.
pub fn find_task(text: &str, wanted: &str, line: Option<usize>) -> Result<Task, NoTask> {
    let wanted = wanted.trim();
    let mut matching: Vec<Task> = tasks(text)
        .into_iter()
        .filter(|task| task.text == wanted && line.is_none_or(|line| task.line == line))
        .collect();
    match (matching.pop(), matching.is_empty()) {
        (None, _) => Err(NoTask::NotFound),
        (Some(task), true) => Ok(task),
        (Some(last), false) => {
            matching.push(last);
            Err(NoTask::Several(
                matching.iter().map(|task| task.line).collect(),
            ))
        }
    }
}

/// Ticks or unticks one checkbox item, which [`find_task`] finds.
pub fn set_task(
    text: &str,
    wanted: &str,
    line: Option<usize>,
    done: bool,
) -> Result<String, NoTask> {
    let task = find_task(text, wanted, line)?;
    if task.done == done {
        return Err(NoTask::Already);
    }
    let mark = task.marker.start + 1;
    Ok(format!(
        "{}{}{}",
        &text[..mark],
        if done { "x" } else { " " },
        &text[mark + 1..]
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_that_opens_with_html_starts_below_it() {
        let at = |text: &str| opening_caret(text);
        let readme = "<div align=\"center\">\n\n<p>\n  <img src=\"a.png\">\n</p>\n\n### Title\n";
        assert_eq!(at(readme), readme.find("\n### ").unwrap_or(0));
        assert_eq!(at("<br>\r\n\r\nWords\r\n"), 6);
        // Nothing to move past, or nowhere to go.
        for text in [
            "# Title\n",
            "\n\nWords\n",
            "<b>Bold</b>\n",
            "<div>\n",
            "<br>\n\n",
            "",
        ] {
            assert_eq!(at(text), 0, "{text:?}");
        }
        assert_eq!(at("---\na: 1\n---\n\n<br>\n\nWords\n"), 19);
    }

    #[test]
    fn the_body_begins_after_front_matter_and_the_blank_lines_below_it() {
        assert_eq!(body_start("# Title\n"), 0);
        assert_eq!(body_start("---\ntags: [a]\n---\n# Title\n"), 18);
        assert_eq!(body_start("---\ntags: [a]\n---\n\n\n# Title\n"), 20);
        assert_eq!(body_start("---\r\na: 1\r\n---\r\n\r\nText"), 18);
        // A note that is only front matter, and one whose last line is blank.
        assert_eq!(body_start("---\na: 1\n---\n"), 13);
        assert_eq!(body_start("---\na: 1\n---\n\n  "), 14);
        // An opening rule with no close is not front matter.
        assert_eq!(body_start("---\nnot closed\n"), 0);
    }

    const NOTE: &str = "---\ntitle: Kickoff\ntags: [work]\n---\n# Kickoff\n\nIntro.\n\n## Decisions\n\n- Start on the 8th\n\n### Open\n\n- [ ] Book the room\n- [x] Send the agenda\n\n## Actions\n\n- [ ] Book the room\n\n```\n## Not a heading\n- [ ] Not a task\n```\n";

    #[test]
    fn the_same_contents_give_the_same_version() {
        assert_eq!(version("one\n"), version("one\n"));
        assert_ne!(version("one\n"), version("one\r\n"));
        assert_ne!(version("one\n"), version("two\n"));
        assert_ne!(version(""), version("\n"));
    }

    #[test]
    fn front_matter_is_found_only_when_it_is_closed() {
        assert_eq!(front_matter(NOTE), Some(0..36));
        assert_eq!(&NOTE[36..45], "# Kickoff");
        assert_eq!(front_matter("---\ntitle: x\n...\nBody\n"), Some(0..17));
        assert_eq!(front_matter("---\ntitle: never closed\n"), None);
        assert_eq!(front_matter("# Title\n\n---\n"), None);
        assert_eq!(front_matter(""), None);
    }

    #[test]
    fn headings_are_listed_with_their_levels_and_lines() {
        let found = headings(NOTE);
        let said: Vec<(u8, &str, usize)> = found
            .iter()
            .map(|heading| (heading.level, heading.text.as_str(), heading.line))
            .collect();
        assert_eq!(
            said,
            [
                (1, "Kickoff", 5),
                (2, "Decisions", 9),
                (3, "Open", 13),
                (2, "Actions", 18),
            ]
        );
        assert_eq!(&NOTE[found[1].range.clone()], "## Decisions");
    }

    #[test]
    fn a_section_runs_to_the_next_heading_of_its_level() {
        let decisions = section(NOTE, "decisions").map(|section| &NOTE[section.range]);
        assert_eq!(
            decisions,
            Some(
                "## Decisions\n\n- Start on the 8th\n\n### Open\n\n- [ ] Book the room\n- [x] Send the agenda\n\n"
            )
        );
        let open = section(NOTE, "### Open").map(|section| &NOTE[section.range]);
        assert_eq!(
            open,
            Some("### Open\n\n- [ ] Book the room\n- [x] Send the agenda\n\n")
        );
        // The last section runs to the end of the note.
        let actions = section(NOTE, "  ACTIONS ").map(|section| section.range.end);
        assert_eq!(actions, Some(NOTE.len()));
        assert_eq!(section(NOTE, "Not a heading"), None);
        assert_eq!(section(NOTE, ""), None);
        assert_eq!(section(NOTE, "##"), None);
    }

    #[test]
    fn lines_are_counted_from_one_and_stop_at_the_end() {
        let text = "one\ntwo\nthree\n";
        assert_eq!(lines(text, 1, 2), ("one\ntwo\n".to_owned(), 3));
        assert_eq!(lines(text, 3, 99), ("three\n".to_owned(), 3));
        assert_eq!(lines(text, 0, 1), ("one\n".to_owned(), 3));
        assert_eq!(lines(text, 5, 9), (String::new(), 3));
        assert_eq!(lines(text, 3, 2), (String::new(), 3));
        assert_eq!(
            lines("no line break", 1, 1),
            ("no line break".to_owned(), 1)
        );
    }

    #[test]
    fn text_is_added_one_empty_line_below_the_end() {
        assert_eq!(append("# A\n", "More").as_deref(), Some("# A\n\nMore\n"));
        assert_eq!(append("# A\n\n", "More").as_deref(), Some("# A\n\nMore\n"));
        assert_eq!(append("# A", "More").as_deref(), Some("# A\n\nMore"));
        assert_eq!(append("", "More").as_deref(), Some("More\n"));
        assert_eq!(
            append("# A\n", "\n\nTwo\r\nlines  \n\n").as_deref(),
            Some("# A\n\nTwo\nlines\n")
        );
        assert_eq!(append("# A\n", "  \n "), None);
    }

    #[test]
    fn text_is_added_at_the_end_of_a_section_and_nowhere_else() {
        let added = append_to_section(NOTE, "Open", "- [ ] Order lunch");
        let expected = NOTE.replace(
            "- [x] Send the agenda\n\n## Actions",
            "- [x] Send the agenda\n\n- [ ] Order lunch\n\n## Actions",
        );
        assert_eq!(added.as_deref(), Ok(expected.as_str()));

        // The last section: the note still ends as it did.
        let last = append_to_section("# A\n\n## B\n\nText\n", "B", "More");
        assert_eq!(last.as_deref(), Ok("# A\n\n## B\n\nText\n\nMore\n"));
        let bare = append_to_section("# A\n\n## B", "B", "More");
        assert_eq!(bare.as_deref(), Ok("# A\n\n## B\n\nMore"));

        assert_eq!(
            append_to_section(NOTE, "Nowhere", "More"),
            Err(NoSection::NoHeading)
        );
        assert_eq!(
            append_to_section(NOTE, "Open", " \n"),
            Err(NoSection::Nothing)
        );
    }

    #[test]
    fn a_passage_is_replaced_only_when_it_is_there_once() {
        let done = replace_once(NOTE, "Start on the 8th", "Start on the 9th");
        let done = done.unwrap_or_else(|refused| panic!("{refused:?}"));
        assert_eq!(done.text, NOTE.replace("the 8th", "the 9th"));
        assert_eq!(done.line, 11);
        assert_eq!(done.before, "- Start on the 8th");
        assert_eq!(done.after, "- Start on the 9th");

        assert_eq!(
            replace_once(NOTE, "- [ ] Book the room", "- [x] Book the room"),
            Err(NoReplace::Several(2))
        );
        assert_eq!(
            replace_once(NOTE, "Start on the 10th", "x"),
            Err(NoReplace::NotFound)
        );
        assert_eq!(replace_once(NOTE, "", "x"), Err(NoReplace::Empty));
        assert_eq!(replace_once(NOTE, "Intro.", "Intro."), Err(NoReplace::Same));
    }

    #[test]
    fn a_passage_may_span_lines_and_be_given_with_any_line_ends() {
        let done = replace_once(NOTE, "Intro.\r\n\r\n## Decisions", "## Decisions");
        let done = done.unwrap_or_else(|refused| panic!("{refused:?}"));
        assert_eq!(done.text, NOTE.replace("Intro.\n\n", ""));
        assert_eq!(done.before, "Intro.\n\n## Decisions");
        assert_eq!(done.after, "## Decisions");
    }

    #[test]
    fn front_matter_is_never_replaced() {
        assert_eq!(
            replace_once(NOTE, "title: Kickoff", "title: Other"),
            Err(NoReplace::FrontMatter)
        );
        // Nor a passage that starts in it and runs on into the note.
        assert_eq!(
            replace_once(NOTE, "---\n# Kickoff", "# Kickoff"),
            Err(NoReplace::FrontMatter)
        );
        // The same words in a note without front matter are ordinary text.
        let plain = replace_once("title: Kickoff\n", "title: Kickoff", "Other");
        assert_eq!(plain.map(|done| done.text).as_deref(), Ok("Other\n"));
    }

    #[test]
    fn tasks_are_listed_with_their_lines_and_not_from_code() {
        let found: Vec<(usize, bool, String)> = tasks(NOTE)
            .into_iter()
            .map(|task| (task.line, task.done, task.text))
            .collect();
        assert_eq!(
            found,
            [
                (15, false, "Book the room".to_owned()),
                (16, true, "Send the agenda".to_owned()),
                (20, false, "Book the room".to_owned()),
            ]
        );
        for task in tasks(NOTE) {
            assert!(matches!(&NOTE[task.marker], "[ ]" | "[x]"));
        }
        assert!(tasks("No boxes here\n").is_empty());
    }

    #[test]
    fn a_task_is_ticked_by_its_text() {
        let ticked = set_task(NOTE, "Send the agenda", None, false);
        assert_eq!(
            ticked.as_deref(),
            Ok(NOTE
                .replace("- [x] Send the agenda", "- [ ] Send the agenda")
                .as_str())
        );
        assert_eq!(
            set_task(NOTE, "Send the agenda", None, true),
            Err(NoTask::Already)
        );
        assert_eq!(
            set_task(NOTE, "Order lunch", None, true),
            Err(NoTask::NotFound)
        );
        // Two items say the same thing: the line chooses.
        assert_eq!(
            set_task(NOTE, "Book the room", None, true),
            Err(NoTask::Several(vec![15, 20]))
        );
        let second = set_task(NOTE, "Book the room", Some(20), true);
        assert_eq!(
            second.as_deref(),
            Ok(NOTE
                .replace(
                    "## Actions\n\n- [ ] Book the room",
                    "## Actions\n\n- [x] Book the room"
                )
                .as_str())
        );
        // A line that no longer holds that item changes nothing.
        assert_eq!(
            set_task(NOTE, "Book the room", Some(16), true),
            Err(NoTask::NotFound)
        );
    }
}

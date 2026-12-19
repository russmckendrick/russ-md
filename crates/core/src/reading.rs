//! What the read view needs worked out from a note before it is drawn.
//!
//! The read view is GPUI Kit's `TextView`, which parses markdown with the `markdown` crate.
//! This module reads the note with the same parser and the same options, so the two agree
//! about what is a task, a code block or the end of the note. It does four things:
//!
//! - [`prepare`] builds the text the read view is given. It is the note, with the text of
//!   each done task wrapped in `~~` so that it is drawn struck through (the design
//!   document, section 6.2), and a marker after the last line that the view turns into the
//!   space below the note. The note itself is never changed by this.
//! - [`ReadSource::to_note`] maps a place in that text back to the note, which is how a
//!   click on a checkbox finds the character to change.
//! - [`flip_task`] says which single character a checkbox click changes.
//! - [`link_target`] and [`image_target`] say what a link or an image in the note points
//!   at, without touching the disk or the network.

use std::ops::Range;
use std::path::{Component, Path, PathBuf};

use markdown::ParseOptions;
use markdown::mdast::Node;

/// The language of the fenced block [`prepare`] puts after the note. The read view draws
/// it as empty space; it is never written to a file.
pub const END_OF_NOTE: &str = "russmd-end-of-note";

/// The language that marks a fenced block as a Mermaid diagram.
pub const MERMAID: &str = "mermaid";

const STRIKE: &str = "~~";

/// The parser options GPUI Kit's `TextView` uses when front matter is switched on.
fn options() -> ParseOptions {
    let mut options = ParseOptions::gfm();
    options.constructs.frontmatter = true;
    options.constructs.math_text = true;
    options.constructs.math_flow = true;
    options
}

/// Parses `text`, or returns `None` where the parser cannot. `markdown` 1.0.0 panics on
/// some inputs, and a note must never take the app down.
fn parse(text: &str) -> Option<Node> {
    std::panic::catch_unwind(|| markdown::to_mdast(text, &options()))
        .ok()
        .and_then(Result::ok)
}

/// The text given to the read view, and how it lines up with the note.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReadSource {
    text: String,
    /// Where characters were added, as places in `text`, in order, with their lengths.
    added: Vec<(usize, usize)>,
    /// The length of the note this was made from.
    note_len: usize,
    /// The source of each Mermaid block in the note, in order.
    diagrams: Vec<String>,
}

impl ReadSource {
    /// The text for the read view.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The Mermaid blocks in the note, so they can be drawn before the view asks.
    pub fn diagrams(&self) -> &[String] {
        &self.diagrams
    }

    /// The place in the note that `offset` in [`text`](Self::text) stands for.
    pub fn to_note(&self, offset: usize) -> usize {
        let mut shift = 0;
        for &(at, len) in &self.added {
            if at >= offset {
                break;
            }
            shift += len.min(offset - at);
        }
        (offset - shift).min(self.note_len)
    }

    /// The range in the note that `range` in [`text`](Self::text) stands for.
    pub fn range_to_note(&self, range: Range<usize>) -> Range<usize> {
        self.to_note(range.start)..self.to_note(range.end)
    }
}

/// Builds the read view's text from a note. This parses the whole note, so it is called
/// off the main thread.
pub fn prepare(note: &str) -> ReadSource {
    let end = format!("\n\n```{END_OF_NOTE}\n```\n");
    let candidate = format!("{note}{end}");
    let Some(root) = parse(&candidate) else {
        return ReadSource {
            text: note.to_owned(),
            added: Vec::new(),
            note_len: note.len(),
            diagrams: Vec::new(),
        };
    };

    // The marker counts only where it is a block of its own after the note. A note that
    // ends inside an unclosed fence or comment swallows it, and then it is left off.
    let marked = root
        .children()
        .and_then(|children| children.last())
        .is_some_and(|last| {
            matches!(last, Node::Code(code) if code.lang.as_deref() == Some(END_OF_NOTE)
            && code.position.as_ref().is_some_and(|position| position.start.offset >= note.len()))
        });

    let mut found = Found::default();
    collect(&root, note, &mut found);
    found.done.sort_by_key(|range| range.start);

    let mut text = String::with_capacity(candidate.len() + found.done.len() * 4);
    let mut added = Vec::with_capacity(found.done.len() * 2);
    let mut copied = 0;
    for range in &found.done {
        // Paragraphs do not overlap, but nothing here depends on the parser keeping to that.
        if range.start < copied {
            continue;
        }
        text.push_str(&note[copied..range.start]);
        added.push((text.len(), STRIKE.len()));
        text.push_str(STRIKE);
        text.push_str(&note[range.clone()]);
        added.push((text.len(), STRIKE.len()));
        text.push_str(STRIKE);
        copied = range.end;
    }
    text.push_str(&note[copied..]);
    if marked {
        text.push_str(&end);
    }
    ReadSource {
        text,
        added,
        note_len: note.len(),
        diagrams: found.diagrams,
    }
}

#[derive(Default)]
struct Found {
    /// The text of each done task, as a range in the note.
    done: Vec<Range<usize>>,
    diagrams: Vec<String>,
}

fn collect(node: &Node, note: &str, found: &mut Found) {
    match node {
        Node::ListItem(item) if item.checked == Some(true) => {
            if let Some(Node::Paragraph(paragraph)) = item.children.first()
                && let Some(position) = &paragraph.position
                && let Some(range) = strikeable(note, position.start.offset..position.end.offset)
            {
                found.done.push(range);
            }
        }
        Node::Code(code) if code.lang.as_deref() == Some(MERMAID) => {
            found.diagrams.push(code.value.clone());
        }
        _ => {}
    }
    if let Some(children) = node.children() {
        for child in children {
            collect(child, note, found);
        }
    }
}

/// The part of a done task's paragraph that can be wrapped in `~~`, or `None` where
/// wrapping it would change what the text means.
fn strikeable(note: &str, paragraph: Range<usize>) -> Option<Range<usize>> {
    let text = note.get(paragraph.clone())?;
    // The parser may or may not count the box as part of the paragraph.
    let after_box = ["[x]", "[X]"]
        .iter()
        .find_map(|mark| text.strip_prefix(mark))
        .unwrap_or(text);
    let body = after_box.trim_start();
    let start = paragraph.start + (text.len() - body.len());
    let body = body.trim_end();
    let wraps_cleanly = !body.is_empty()
        // A tilde inside would pair with ours, and a trailing backslash would escape it.
        && !body.contains('~')
        && !body.ends_with('\\')
        // An unclosed code span or a line of HTML would take the closing mark as its own.
        && body.matches('`').count() % 2 == 0
        && !body.contains('<')
        && !body.contains('$');
    wraps_cleanly.then(|| start..start + body.len())
}

/// The change a click on a task's checkbox makes to the note: the one character between
/// the brackets, and what replaces it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskFlip {
    /// The character to replace, as a range in the note.
    pub range: Range<usize>,
    /// What goes there: `"x"` to tick the task, `" "` to clear it.
    pub with: &'static str,
}

/// Works out the change for a click on the checkbox whose box (`[ ]` or `[x]`) is at
/// `marker` in `note`. Returns `None` if there is no box there, which means the note has
/// changed since the view was drawn and the click should be ignored.
pub fn flip_task(note: &str, marker: Range<usize>) -> Option<TaskFlip> {
    let with = match note.get(marker.clone())? {
        "[ ]" => "x",
        "[x]" | "[X]" => " ",
        _ => return None,
    };
    Some(TaskFlip {
        range: marker.start + 1..marker.start + 2,
        with,
    })
}

/// What a link in a note points at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkTarget {
    /// A web page or an email address, opened by the system when the link is clicked.
    Web(String),
    /// A file in the notes folder that looks like a note, as a path relative to the folder.
    Note(PathBuf),
    /// A heading in the same note.
    Anchor,
    /// Anything else: another scheme, or a path outside the notes folder.
    Other,
}

/// Classifies the address of a link found in the note at `note` (a path relative to the
/// notes folder). Nothing is read from the disk; whether a note exists is for the caller.
pub fn link_target(note: &Path, address: &str) -> LinkTarget {
    let address = address.trim();
    if address.starts_with('#') {
        return LinkTarget::Anchor;
    }
    match scheme(address) {
        Some("http" | "https" | "mailto") => return LinkTarget::Web(address.to_owned()),
        Some(_) => return LinkTarget::Other,
        None => {}
    }
    if address.starts_with("//") {
        return LinkTarget::Other;
    }
    let Some(mut path) = resolve(note, address) else {
        return LinkTarget::Other;
    };
    match path.extension().and_then(|extension| extension.to_str()) {
        Some(extension) if is_markdown(extension) => LinkTarget::Note(path),
        Some(_) => LinkTarget::Other,
        // `[the plan](Project kickoff)` names a note without its extension.
        None => {
            path.set_extension("md");
            LinkTarget::Note(path)
        }
    }
}

/// What an image in a note points at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImageTarget {
    /// A file inside the notes folder, as a path relative to the folder. It may not exist.
    File(PathBuf),
    /// An address on the network. The read view does not fetch these.
    Remote,
    /// Anything else: another scheme, an embedded image, or a path outside the folder.
    Other,
}

/// Classifies the address of an image found in the note at `note` (a path relative to the
/// notes folder). Nothing is read from the disk or the network.
pub fn image_target(note: &Path, address: &str) -> ImageTarget {
    let address = address.trim();
    match scheme(address) {
        Some("http" | "https") => return ImageTarget::Remote,
        Some(_) => return ImageTarget::Other,
        None => {}
    }
    if address.starts_with("//") {
        return ImageTarget::Remote;
    }
    match resolve(note, address) {
        Some(path) => ImageTarget::File(path),
        None => ImageTarget::Other,
    }
}

fn is_markdown(extension: &str) -> bool {
    ["md", "markdown"]
        .iter()
        .any(|known| extension.eq_ignore_ascii_case(known))
}

/// The scheme of an address, in lower case, if it has one. A single letter is a Windows
/// drive, not a scheme.
fn scheme(address: &str) -> Option<&'static str> {
    let (name, _) = address.split_once(':')?;
    let mut characters = name.chars();
    let valid = name.len() > 1
        && characters
            .next()
            .is_some_and(|first| first.is_ascii_alphabetic())
        && characters.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    if !valid {
        return None;
    }
    Some(match name.to_ascii_lowercase().as_str() {
        "http" => "http",
        "https" => "https",
        "mailto" => "mailto",
        "data" => "data",
        "file" => "file",
        _ => "other",
    })
}

/// Resolves a relative address against the folder of `note`, giving a path relative to
/// the notes folder. An address that starts with `/` is taken from the notes folder
/// itself. Returns `None` for an empty address or one that climbs out of the folder.
fn resolve(note: &Path, address: &str) -> Option<PathBuf> {
    let address = address.split(['#', '?']).next().unwrap_or_default();
    let decoded = percent_decode(address);
    let (from_root, rest) = match decoded.strip_prefix('/') {
        Some(rest) => (true, rest),
        None => (false, decoded.as_str()),
    };
    if rest.is_empty() {
        return None;
    }
    let mut parts: Vec<&std::ffi::OsStr> = Vec::new();
    if !from_root && let Some(folder) = note.parent() {
        for component in folder.components() {
            match component {
                Component::Normal(part) => parts.push(part),
                Component::CurDir => {}
                _ => return None,
            }
        }
    }
    for component in Path::new(rest).components() {
        match component {
            Component::Normal(part) => parts.push(part),
            Component::CurDir => {}
            Component::ParentDir => {
                parts.pop()?;
            }
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    if parts.is_empty() {
        return None;
    }
    Some(parts.iter().collect())
}

/// Turns `%20` and the like back into the characters they stand for.
fn percent_decode(address: &str) -> String {
    let bytes = address.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let hex = |at: usize| bytes.get(at).and_then(|byte| (*byte as char).to_digit(16));
        if bytes[index] == b'%'
            && let (Some(high), Some(low)) = (hex(index + 1), hex(index + 2))
        {
            decoded.push((high * 16 + low) as u8);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn end() -> String {
        format!("\n\n```{END_OF_NOTE}\n```\n")
    }

    #[test]
    fn a_note_with_no_done_tasks_only_gains_the_end_marker() {
        let note = "# Title\n\nSome text.\n\n- [ ] Not done\n- A plain item\n";
        let read = prepare(note);
        assert_eq!(read.text(), format!("{note}{}", end()));
        assert_eq!(read.to_note(10), 10);
        assert_eq!(read.to_note(read.text().len()), note.len());
    }

    #[test]
    fn done_tasks_are_wrapped_and_open_ones_are_not() {
        let note = "- [x] Book the room\n- [ ] Send the agenda\n- [X] Call Sam\n";
        let read = prepare(note);
        assert_eq!(
            read.text(),
            format!(
                "- [x] ~~Book the room~~\n- [ ] Send the agenda\n- [X] ~~Call Sam~~\n{}",
                end()
            )
        );
    }

    #[test]
    fn every_box_maps_back_to_its_place_in_the_note() {
        let note = "Intro\n\n- [x] One\n  - [x] Nested **bold**\n  - [ ] Open\n- [x] Three\n\n> - [x] Quoted\n";
        let read = prepare(note);
        let boxes = |text: &str| -> Vec<usize> {
            text.match_indices('[')
                .filter(|(at, _)| matches!(text.get(*at..*at + 3), Some("[x]" | "[ ]" | "[X]")))
                .map(|(at, _)| at)
                .collect()
        };
        let in_note = boxes(note);
        let in_read = boxes(read.text());
        assert_eq!(in_note.len(), 5);
        assert_eq!(in_read.len(), 5);
        for (note_at, read_at) in in_note.iter().zip(&in_read) {
            assert_eq!(
                read.range_to_note(*read_at..*read_at + 3),
                *note_at..*note_at + 3
            );
        }
        // Taking the added marks out gives the note back.
        let mut stripped = read.text().replace(STRIKE, "");
        stripped.truncate(note.len());
        assert_eq!(stripped, note);
    }

    #[test]
    fn a_done_task_over_two_lines_is_wrapped_whole() {
        let note = "- [x] First line\n  second line\n- [ ] Next\n";
        let read = prepare(note);
        assert!(
            read.text()
                .starts_with("- [x] ~~First line\n  second line~~\n- [ ] Next\n")
        );
    }

    #[test]
    fn text_that_would_not_wrap_cleanly_is_left_alone() {
        for note in [
            "- [x] Already ~~struck~~ here\n",
            "- [x] Ends with a backslash\\\n",
            "- [x] An odd `tick\n",
            "- [x] Some <b>html</b>\n",
            "- [x]\n",
        ] {
            let read = prepare(note);
            assert!(
                read.text().starts_with(note),
                "{note:?} became {:?}",
                read.text()
            );
        }
    }

    #[test]
    fn tasks_inside_code_are_not_tasks() {
        let note = "```\n- [x] Not a task\n```\n\n    - [x] Nor this\n";
        let read = prepare(note);
        assert!(read.text().starts_with(note));
        assert!(!read.text()[..note.len()].contains(STRIKE));
    }

    #[test]
    fn front_matter_is_left_as_written() {
        let note = "---\ntitle: A note\ntags: [x]\n---\n\n- [x] Done\n";
        let read = prepare(note);
        assert!(
            read.text()
                .starts_with("---\ntitle: A note\ntags: [x]\n---\n\n- [x] ~~Done~~\n")
        );
    }

    #[test]
    fn carriage_returns_do_not_end_up_inside_the_marks() {
        let note = "- [x] One\r\n- [x] Two\r\n";
        let read = prepare(note);
        assert!(
            read.text()
                .starts_with("- [x] ~~One~~\r\n- [x] ~~Two~~\r\n")
        );
    }

    #[test]
    fn a_note_that_ends_inside_a_fence_gets_no_end_marker() {
        let note = "Text\n\n```rust\nfn main() {}\n";
        let read = prepare(note);
        assert_eq!(read.text(), note);
    }

    #[test]
    fn a_note_with_no_final_newline_still_gets_the_end_marker() {
        let read = prepare("- [x] Done");
        assert_eq!(read.text(), format!("- [x] ~~Done~~{}", end()));
        assert_eq!(read.to_note(read.text().len()), "- [x] Done".len());
    }

    #[test]
    fn mermaid_blocks_are_listed_in_order() {
        let note = "```mermaid\nflowchart LR\n  a --> b\n```\n\n```rust\nlet a = 1;\n```\n\n~~~mermaid\npie\n  \"a\" : 1\n~~~\n";
        let read = prepare(note);
        assert_eq!(
            read.diagrams(),
            ["flowchart LR\n  a --> b", "pie\n  \"a\" : 1"]
        );
    }

    #[test]
    fn flipping_changes_one_character() {
        let note = "- [ ] One\n- [x] Two\n- [X] Three\n";
        assert_eq!(
            flip_task(note, 2..5),
            Some(TaskFlip {
                range: 3..4,
                with: "x"
            })
        );
        assert_eq!(
            flip_task(note, 12..15),
            Some(TaskFlip {
                range: 13..14,
                with: " "
            })
        );
        assert_eq!(flip_task(note, 22..25).map(|flip| flip.with), Some(" "));
    }

    #[test]
    fn a_click_that_no_longer_points_at_a_box_does_nothing() {
        let note = "- [ ] One\n";
        assert_eq!(flip_task(note, 0..3), None);
        assert_eq!(flip_task(note, 2..4), None);
        assert_eq!(flip_task(note, 8..40), None);
        // A range that would split a character.
        assert_eq!(flip_task("é[ ]", 1..4), None);
    }

    #[test]
    fn a_click_in_the_read_text_finds_the_box_in_the_note() {
        let note = "---\ntitle: T\n---\n- [x] One\n- [ ] Two\n- [x] Three\n";
        let read = prepare(note);
        let at = read.text().find("[ ] Two").unwrap_or_default();
        let marker = read.range_to_note(at..at + 3);
        let flip = flip_task(note, marker).unwrap_or(TaskFlip {
            range: 0..0,
            with: "",
        });
        let mut changed = note.to_owned();
        changed.replace_range(flip.range, flip.with);
        assert_eq!(
            changed,
            "---\ntitle: T\n---\n- [x] One\n- [x] Two\n- [x] Three\n"
        );
    }

    #[test]
    fn links_are_told_apart() {
        let note = Path::new("Work/Projects/Plan.md");
        assert_eq!(
            link_target(note, "https://example.com/a?b=1#c"),
            LinkTarget::Web("https://example.com/a?b=1#c".into())
        );
        assert_eq!(
            link_target(note, "mailto:sam@example.com"),
            LinkTarget::Web("mailto:sam@example.com".into())
        );
        assert_eq!(
            link_target(note, "HTTP://example.com"),
            LinkTarget::Web("HTTP://example.com".into())
        );
        assert_eq!(link_target(note, "#budget"), LinkTarget::Anchor);
        assert_eq!(link_target(note, "file:///etc/passwd"), LinkTarget::Other);
        assert_eq!(link_target(note, "javascript:alert(1)"), LinkTarget::Other);
        assert_eq!(link_target(note, "//example.com/x.md"), LinkTarget::Other);
        assert_eq!(
            link_target(note, "Kickoff.md"),
            LinkTarget::Note("Work/Projects/Kickoff.md".into())
        );
        assert_eq!(
            link_target(note, "../Clients/Acme%20Ltd.md#notes"),
            LinkTarget::Note("Work/Clients/Acme Ltd.md".into())
        );
        assert_eq!(
            link_target(note, "/Inbox/Idea.MD"),
            LinkTarget::Note("Inbox/Idea.MD".into())
        );
        assert_eq!(
            link_target(note, "Kickoff"),
            LinkTarget::Note("Work/Projects/Kickoff.md".into())
        );
        assert_eq!(link_target(note, "../../../outside.md"), LinkTarget::Other);
        assert_eq!(link_target(note, "report.pdf"), LinkTarget::Other);
        assert_eq!(link_target(note, ""), LinkTarget::Other);
    }

    #[test]
    fn images_are_told_apart() {
        let note = Path::new("Work/Plan.md");
        assert_eq!(
            image_target(note, "../assets/sketch.png"),
            ImageTarget::File("assets/sketch.png".into())
        );
        assert_eq!(
            image_target(note, "pictures/a%20b.jpg"),
            ImageTarget::File("Work/pictures/a b.jpg".into())
        );
        assert_eq!(
            image_target(note, "/assets/sketch.png"),
            ImageTarget::File("assets/sketch.png".into())
        );
        assert_eq!(
            image_target(Path::new("Top.md"), "assets/x.png"),
            ImageTarget::File("assets/x.png".into())
        );
        assert_eq!(
            image_target(note, "https://example.com/a.png"),
            ImageTarget::Remote
        );
        assert_eq!(
            image_target(note, "//example.com/a.png"),
            ImageTarget::Remote
        );
        assert_eq!(
            image_target(note, "file:///Users/someone/a.png"),
            ImageTarget::Other
        );
        assert_eq!(
            image_target(note, "data:image/png;base64,AAAA"),
            ImageTarget::Other
        );
        assert_eq!(image_target(note, "../../secret.png"), ImageTarget::Other);
        assert_eq!(image_target(note, ""), ImageTarget::Other);
    }
}

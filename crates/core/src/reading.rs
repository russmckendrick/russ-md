//! What the read view needs worked out from a note before it is drawn.
//!
//! The read view is GPUI Kit's `TextView`, which parses markdown with the `markdown` crate.
//! This module reads the note with the same parser and the same options, so the two agree
//! about what is a task, a code block or the end of the note. It does four things:
//!
//! - [`prepare`] builds the text the read view is given. It is the note, with the text
//!   of each done task wrapped in `~~` so that it is drawn struck through (the design
//!   document, section 6.2), a space that counts as text in an item of a list with no
//!   words, so that its box or bullet is drawn, each wiki link written as an ordinary
//!   link with an address of its own ([`WIKI_SCHEME`]) so that the view draws it as a
//!   link and reports a click on it, each tag written as a link with an address of its
//!   own ([`TAG_SCHEME`]) so that the view draws it as a chip, the front matter given
//!   as a row of its tags in the same form with its other fields below them ([`FIELDS`]),
//!   or as nothing when it has neither, and a marker after the last line that the view turns into the space below the note. The
//!   note itself is never changed by this.
//! - [`ReadSource::to_note`] maps a place in that text back to the note, which is how a
//!   click on a checkbox finds the character to change.
//! - [`flip_task`] says which single character a checkbox click changes.
//! - [`link_target`] and [`image_target`] say what a link or an image in the note points
//!   at, without touching the disk or the network.

use std::collections::HashMap;
use std::ops::Range;
use std::path::{Component, Path, PathBuf};

use markdown::ParseOptions;
use markdown::mdast::Node;

use crate::embed::{self, EMBED, Embeds};
use crate::front_matter::fields;
use crate::links::{self, Parts};
use crate::{emoji, folds, passage, tags};

/// The language of the fenced block [`prepare`] puts after the note. The read view draws
/// it as empty space; it is never written to a file.
pub const END_OF_NOTE: &str = "russmd-end-of-note";

/// The language that marks a fenced block as a Mermaid diagram.
pub const MERMAID: &str = "mermaid";

/// The language of the fenced block that stands for a note's front matter, with the front
/// matter in it. The read view draws its fields ([`crate::front_matter::fields`]). It is
/// never written to a file.
pub const FIELDS: &str = "russmd-fields";

const STRIKE: &str = "~~";

/// What an item of a list with no words is given, so that the view has something there: a
/// space that is not white space to its parser, and is drawn as nothing.
const BLANK: &str = "\u{A0}";

/// The scheme of the address a wiki link is given in the read view's text. What follows
/// it is the link's target and heading, percent-encoded. It is never written to a file.
pub const WIKI_SCHEME: &str = "russmd-wikilink";

/// The scheme of the address a tag is given in the read view's text. What follows it is
/// the tag's name, percent-encoded. It is never written to a file.
pub const TAG_SCHEME: &str = "russmd-tag";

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
pub(crate) fn parse(text: &str) -> Option<Node> {
    std::panic::catch_unwind(|| markdown::to_mdast(text, &options()))
        .ok()
        .and_then(Result::ok)
}

/// The text given to the read view, and how it lines up with the note.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReadSource {
    text: String,
    /// Where the text differs from the note, in order: a place in `text`, how long the
    /// piece there is, and how long the piece of the note it stands for is. Added marks
    /// stand for nothing; a wiki link's link stands for the wiki link as written.
    changed: Vec<(usize, usize, usize)>,
    /// How much longer the text is than the note before each piece in `changed`, so that
    /// a place can be found by halving rather than by walking every piece before it.
    longer: Vec<isize>,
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

    /// The place in the note that `offset` in [`text`](Self::text) stands for. A place
    /// inside a piece the note does not hold as written is the start of what it stands for.
    pub fn to_note(&self, offset: usize) -> usize {
        // The pieces are in order and do not overlap, so only the last that begins
        // before `offset` can hold it.
        let before = self.changed.partition_point(|&(at, ..)| at < offset);
        let mut longer = 0isize;
        if let Some(ix) = before.checked_sub(1)
            && let (Some(&(at, len, stands_for)), Some(&up_to)) =
                (self.changed.get(ix), self.longer.get(ix))
        {
            if offset < at + len {
                return (at as isize - up_to).max(0) as usize;
            }
            longer = up_to + len as isize - stands_for as isize;
        }
        ((offset as isize - longer).max(0) as usize).min(self.note_len)
    }

    /// The place in [`text`](Self::text) that stands for `offset` in the note. A place
    /// inside a wiki link is the start of the link that stands for it.
    pub fn from_note(&self, offset: usize) -> usize {
        let offset = offset.min(self.note_len);
        let mut longer = 0isize;
        for &(at, len, stands_for) in &self.changed {
            // Where this piece begins in the note.
            let begins = (at as isize - longer).max(0) as usize;
            if begins > offset || (begins == offset && stands_for > 0) {
                break;
            }
            if offset < begins + stands_for {
                return at;
            }
            longer += len as isize - stands_for as isize;
        }
        (offset as isize + longer).max(0) as usize
    }

    /// The range in [`text`](Self::text) that stands for `range` in the note. A range
    /// that begins or ends inside a wiki link takes in the whole link that stands for
    /// it, so a word found in a link's target marks the link in the view.
    pub fn range_from_note(&self, range: Range<usize>) -> Range<usize> {
        let start = self.from_note(range.start);
        let end = range.end.min(self.note_len);
        let mut longer = 0isize;
        for &(at, len, stands_for) in &self.changed {
            let begins = (at as isize - longer).max(0) as usize;
            if begins >= end {
                break;
            }
            if end < begins + stands_for {
                return start..at + len;
            }
            longer += len as isize - stands_for as isize;
        }
        start..self.from_note(range.end).max(start)
    }

    /// The range in the note that `range` in [`text`](Self::text) stands for.
    pub fn range_to_note(&self, range: Range<usize>) -> Range<usize> {
        self.to_note(range.start)..self.to_note(range.end)
    }
}

/// Builds the read view's text from a note. This parses the whole note, so it is called
/// off the main thread.
pub fn prepare(note: &str) -> ReadSource {
    prepare_with(note, &Embeds::default(), &[])
}

/// As [`prepare`], with the notes that this one shows (`core::embed`), each as a quotation
/// that begins with the marker of the card it is drawn in, and without what is `hidden`
/// under its folded headings (`core::folds`).
pub fn prepare_with(note: &str, embeds: &Embeds, hidden: &[Range<usize>]) -> ReadSource {
    // One separator puts the marker on a fresh line. A second would now
    // create a visible blank row the writer never typed.
    let end = format!("\n```{END_OF_NOTE}\n```\n");
    let candidate = format!("{note}{end}");
    let Some(root) = parse(&candidate) else {
        return ReadSource {
            text: note.to_owned(),
            changed: Vec::new(),
            longer: Vec::new(),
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

    // What is put into the note's text, as ranges of the note and what stands there: the
    // marks either side of a done task and what gives an item with no words its bullet or
    // box, which replace nothing, and each wiki link.
    let mut pieces: Vec<(Range<usize>, String)> = Vec::new();
    let hidden = folds::without_definitions(note, hidden);
    let is_hidden = |at: usize| {
        let after = hidden.partition_point(|range| range.start <= at);
        after > 0 && at < hidden[after - 1].end
    };
    for range in found.done.iter().filter(|done| !is_hidden(done.start)) {
        pieces.push((range.start..range.start, STRIKE.to_owned()));
        pieces.push((range.end..range.end, STRIKE.to_owned()));
    }
    for at in found.blank.iter().filter(|at| !is_hidden(**at)) {
        let space = if note[..*at].ends_with([' ', '\t']) {
            ""
        } else {
            " "
        };
        pieces.push((*at..*at, format!("{space}{BLANK}")));
    }
    // Whatever else is made of the text in one of these is passed over with it.
    for range in hidden.iter().cloned() {
        let followed = note[range.end..].starts_with(['\n', '\r']) || range.end == note.len();
        let with = if followed { "" } else { "\n\n" };
        pieces.push((range, with.to_owned()));
    }
    let mut shown_diagrams = Vec::new();
    let shown = embeds.find(note);
    let is_shown = |at: usize| {
        let after = shown.partition_point(|shown| shown.range.start <= at);
        after > 0 && at < shown[after - 1].range.end
    };
    for shown in &shown {
        let mut read = prepare(&shown.text);
        // Without the end of the note, which is not the end of this one.
        if let Some(body) = read.text.strip_suffix(&end) {
            read.text.truncate(body.len());
        }
        shown_diagrams.extend(read.diagrams);
        let card = embed::quoted(&format!("[!{EMBED}]\n{}", read.text));
        pieces.push((shown.range.clone(), card));
    }
    for link in links::find(note) {
        if is_shown(link.range.start) {
            continue;
        }
        // Not where this parser, which is the view's, has code, a link or anything else
        // that is not running text. The two parsers agree almost everywhere; where they
        // do not, the link is left as written.
        let in_text = !found
            .opaque
            .iter()
            .any(|opaque| opaque.start < link.range.end && link.range.start < opaque.end);
        if in_text && let Some(written) = wiki_link(&link.parts(note)) {
            pieces.push((link.range.clone(), written));
        }
    }
    // The front matter is not drawn. Its tags stand in its place as a row of chips, and
    // with none, nothing does (the plan, section 3.13). Its other keys are not shown, as
    // an exported page leaves them out.
    if let Some(front) = front_matter(note) {
        pieces.push((front, front_matter_row(note)));
    }
    for tag in tags::find(note) {
        let in_text = !is_shown(tag.range.start)
            && !found
                .opaque
                .iter()
                .any(|opaque| opaque.start < tag.range.end && tag.range.start < opaque.end);
        if in_text {
            pieces.push((tag.range, tag_link(&tag.name)));
        }
    }
    // An emoji written as its shortcode is shown as the emoji.
    for text in &found.texts {
        let written = note.get(text.clone()).unwrap_or_default();
        for (range, emoji) in emoji::find(written) {
            if is_shown(text.start + range.start) {
                continue;
            }
            pieces.push((
                text.start + range.start..text.start + range.end,
                emoji.to_owned(),
            ));
        }
    }
    pieces.sort_by_key(|(range, _)| (range.start, range.end));

    let mut text = String::with_capacity(candidate.len() + pieces.len() * 16);
    let mut changed = Vec::with_capacity(pieces.len());
    let mut copied = 0;
    for (range, with) in &pieces {
        // Nothing overlaps, but nothing here depends on the parsers keeping to that.
        if range.start < copied {
            continue;
        }
        text.push_str(&note[copied..range.start]);
        changed.push((text.len(), with.len(), range.len()));
        text.push_str(with);
        copied = range.end;
    }
    text.push_str(&note[copied..]);
    if marked {
        text.push_str(&end);
    }
    let longer = changed
        .iter()
        .scan(0isize, |longer, &(_, len, stands_for)| {
            let before = *longer;
            *longer += len as isize - stands_for as isize;
            Some(before)
        })
        .collect();
    ReadSource {
        text,
        changed,
        longer,
        note_len: note.len(),
        diagrams: found.diagrams.into_iter().chain(shown_diagrams).collect(),
    }
}

/// A wiki link as the read view is given it: `[shown text](<russmd-wikilink:target>)`.
/// `None` for a link to nothing.
fn wiki_link(parts: &Parts<'_>) -> Option<String> {
    if parts.target.is_empty() && parts.heading.is_none() {
        return None;
    }
    let mut shown = String::new();
    for character in parts.shown().chars() {
        // Everything markdown could read as a mark is escaped, so the text is shown as
        // it was typed.
        if character.is_ascii_punctuation() {
            shown.push('\\');
        }
        shown.push(character);
    }
    Some(format!(
        "[{shown}]({})",
        wiki_address(parts.target, parts.heading)
    ))
}

/// Where a note's front matter is, after a byte order mark if it has one.
fn front_matter(note: &str) -> Option<Range<usize>> {
    let bom = if note.starts_with('\u{feff}') {
        '\u{feff}'.len_utf8()
    } else {
        0
    };
    passage::front_matter(&note[bom..]).map(|front| front.start + bom..front.end + bom)
}

/// What the read view is given in place of a note's front matter: its tags, each once,
/// as tags in the text are given, and below them the front matter itself in a block of its
/// own, when it has other fields. A non-rendering HTML comment ends them
/// without adding a blank line and stands alone when there is neither:
/// were it empty, the place where the text after it begins would also be where the
/// front matter begins, and map back there.
fn front_matter_row(note: &str) -> String {
    let mut keys = Vec::new();
    let mut row = Vec::new();
    for name in tags::front_matter(note) {
        let key = tags::key(&name);
        if !keys.contains(&key) {
            keys.push(key);
            row.push(tag_link(&name));
        }
    }
    let mut shown = row.join(" ");
    if !shown.is_empty() {
        shown.push('\n');
    }
    if let Some(front) = front_matter(note)
        && !fields(note).is_empty()
    {
        let front = note[front].trim_end();
        // Longer than any fence that is written in it.
        let longest = front
            .split(|letter| letter != '`')
            .map(str::len)
            .max()
            .unwrap_or(0);
        let fence = "`".repeat(longest.max(2) + 1);
        shown.push_str(&format!("{fence}{FIELDS}\n{front}\n{fence}\n"));
    }
    shown.push_str("<!-- -->\n");
    shown
}

/// A tag as the read view is given it: `[#name](russmd-tag:name)`, drawn as a chip. The
/// text is not escaped: a name holds only letters, digits, `_`, `-` and `/`, and an
/// escape would split the link's text in two, where the view's plugin looks for it whole.
fn tag_link(name: &str) -> String {
    format!("[#{name}]({TAG_SCHEME}:{})", percent_encode(name))
}

/// The name of a tag, from the address [`prepare`] gave it in the read view's text.
/// `None` for any other address.
pub fn tag_target(address: &str) -> Option<String> {
    let (scheme, rest) = address.trim().split_once(':')?;
    if !scheme.eq_ignore_ascii_case(TAG_SCHEME) {
        return None;
    }
    let name = percent_decode(rest);
    tags::is_name(&name).then_some(name)
}

/// The address a wiki link to `target`, and to a heading in it if one is given, is
/// carried in. [`wiki_target`] reads it back.
pub fn wiki_address(target: &str, heading: Option<&str>) -> String {
    let mut address = String::from(target);
    if let Some(heading) = heading {
        address.push('#');
        address.push_str(heading);
    }
    format!("{WIKI_SCHEME}:{}", percent_encode(&address))
}

/// The target and heading of a wiki link, from the address [`prepare`] gave it in the
/// read view's text. `None` for any other address.
pub fn wiki_target(address: &str) -> Option<(String, Option<String>)> {
    let (scheme, rest) = address.trim().split_once(':')?;
    if !scheme.eq_ignore_ascii_case(WIKI_SCHEME) {
        return None;
    }
    let decoded = percent_decode(rest);
    Some(match decoded.split_once('#') {
        Some((target, heading)) => (target.to_owned(), Some(heading.to_owned())),
        None => (decoded, None),
    })
}

/// Everything but letters and digits as `%XX`, so that nothing in a link's target can
/// end the address it is carried in.
fn percent_encode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

#[derive(Default)]
struct Found {
    /// The text of each done task, as a range in the note.
    done: Vec<Range<usize>>,
    /// Where the words would begin in each item of a list that has none, after the bullet,
    /// number or box and its space.
    blank: Vec<usize>,
    diagrams: Vec<String>,
    /// What is not running text, as ranges in the note: code, links, images, HTML, maths
    /// and the front matter.
    opaque: Vec<Range<usize>>,
    /// Text that is shown as it is written, as ranges in the note, a link's label
    /// included. The text of a bare address is not: it is the address.
    texts: Vec<Range<usize>>,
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
        // The view's parser takes a box with nothing after it for text, where the list of
        // todos and the terminal version have it as a task. An item with nothing in it is
        // one to the parser, but the view draws no bullet or number without a text.
        Node::ListItem(item) if item.checked.is_none() => {
            let begins = match item.children.first() {
                Some(Node::Paragraph(paragraph)) => paragraph.position.as_ref(),
                None => item.position.as_ref(),
                Some(_) => None,
            };
            if let Some(position) = begins
                && let Some(written) = note.get(position.start.offset..position.end.offset)
                && let mark = written.trim_end()
                && (item.children.is_empty() || matches!(mark, "[ ]" | "[x]" | "[X]"))
                && let after = &note[position.start.offset + mark.len()..]
                && after.starts_with([' ', '\t', '\n', '\r'])
            {
                let space = usize::from(after.starts_with([' ', '\t']));
                found.blank.push(note.len() - after.len() + space);
            }
        }
        Node::Code(code) if code.lang.as_deref() == Some(MERMAID) => {
            found.diagrams.push(code.value.clone());
        }
        _ => {}
    }
    if matches!(
        node,
        Node::Code(_)
            | Node::InlineCode(_)
            | Node::Html(_)
            | Node::Yaml(_)
            | Node::Toml(_)
            | Node::Math(_)
            | Node::InlineMath(_)
            | Node::Link(_)
            | Node::LinkReference(_)
            | Node::Image(_)
            | Node::ImageReference(_)
            | Node::Definition(_)
            | Node::FootnoteReference(_)
    ) && let Some(position) = node.position()
    {
        found
            .opaque
            .push(position.start.offset..position.end.offset);
    }
    if let Node::Text(text) = node
        && let Some(position) = &text.position
    {
        found.texts.push(position.start.offset..position.end.offset);
    }
    let bare_address = matches!(node, Node::Link(_))
        && node
            .position()
            .is_some_and(|position| !note[position.start.offset..].starts_with('['));
    if let Some(children) = node.children()
        && !bare_address
    {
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
    /// A wiki link, as [`prepare`] wrote it for the view: the note is found by name
    /// (`links::Names::resolve`), not by path.
    Wiki {
        target: String,
        heading: Option<String>,
    },
    /// A heading in the same note.
    Anchor,
    /// A tag, as [`prepare`] wrote it for the view: its name.
    Tag(String),
    /// One of the app's own addresses, `russmd://…`, which the app answers itself.
    App(String),
    /// A file in the notes folder that is not a note, such as a PDF beside the images, as
    /// a path relative to the folder. It may not exist.
    File(PathBuf),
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
    if let Some((target, heading)) = wiki_target(address) {
        return LinkTarget::Wiki { target, heading };
    }
    if let Some(name) = tag_target(address) {
        return LinkTarget::Tag(name);
    }
    match scheme(address) {
        Some("http" | "https" | "mailto") => return LinkTarget::Web(address.to_owned()),
        Some(crate::address::SCHEME) => return LinkTarget::App(address.to_owned()),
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
        // Markdown filed with the images is an attachment, and so a file as well.
        Some(extension) if is_markdown(extension) && !crate::images::is_filed(&path) => {
            LinkTarget::Note(path)
        }
        Some(_) => LinkTarget::File(path),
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

/// The pictures of a note that have another image for a dark theme: for each `<picture>`,
/// the address its `<img>` names, with that of its first `<source>` for a dark colour
/// scheme.
///
/// A scan of the text and not a parse, since it is asked for as a note is drawn. A
/// `<picture>` shown as code is read too, which changes nothing unless the image it names
/// is also drawn.
pub fn dark_pictures(text: &str) -> HashMap<String, String> {
    let mut found = HashMap::new();
    let mut inside = false;
    let mut dark = None;
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        rest = &rest[at + 1..];
        if inside && rest.starts_with("!--") {
            rest = rest.find("-->").map_or("", |end| &rest[end + 3..]);
        } else if tag(rest, "picture").is_some() {
            inside = true;
            dark = None;
        } else if !inside {
            continue;
        } else if tag(rest, "/picture").is_some() {
            inside = false;
        } else if let Some(source) = tag(rest, "source") {
            let media: String = attribute(source, "media")
                .unwrap_or_default()
                .split_whitespace()
                .collect();
            if dark.is_none()
                && media
                    .to_ascii_lowercase()
                    .contains("prefers-color-scheme:dark")
            {
                // The first of a list, without the size it is for.
                dark = attribute(source, "srcset").and_then(|set| {
                    let first = set.split_whitespace().next()?.trim_end_matches(',');
                    Some(first.to_owned())
                });
            }
        } else if let Some(image) = tag(rest, "img") {
            if let (Some(light), Some(dark)) = (attribute(image, "src"), dark.take()) {
                found.insert(light, dark);
            }
            inside = false;
        }
    }
    found
}

/// Whether `text` is HTML tags and nothing else, such as the `<div align="center">` that
/// opens many a README and the `</div>` that closes it. A comment is not a tag: what it
/// says is there to be read.
pub fn only_tags(text: &str) -> bool {
    let mut rest = text.trim();
    if rest.is_empty() {
        return false;
    }
    while !rest.is_empty() {
        let Some(tag) = rest.strip_prefix('<') else {
            return false;
        };
        let name = tag.strip_prefix('/').unwrap_or(tag);
        if !name.starts_with(|next: char| next.is_ascii_alphabetic()) {
            return false;
        }
        // A `>` in a quoted value does not end the tag.
        let mut quote = None;
        let end = tag.char_indices().find(|&(_, next)| match quote {
            Some(open) => {
                if next == open {
                    quote = None;
                }
                false
            }
            None => {
                if next == '"' || next == '\'' {
                    quote = Some(next);
                }
                next == '>'
            }
        });
        let Some((end, _)) = end else {
            return false;
        };
        rest = tag[end + 1..].trim_start();
    }
    true
}

/// What follows `name` in `text`, where `text` begins with a tag of that name.
fn tag<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let start = text.get(..name.len())?;
    let rest = &text[name.len()..];
    let ends = rest
        .chars()
        .next()
        .is_none_or(|next| next.is_whitespace() || next == '/' || next == '>');
    (start.eq_ignore_ascii_case(name) && ends).then_some(rest)
}

/// The value of the attribute `name` in what follows a tag's name, up to the tag's end. A
/// `>` in a quoted value does not end it.
fn attribute(mut text: &str, name: &str) -> Option<String> {
    loop {
        text = text.trim_start_matches(|next: char| next.is_whitespace() || next == '/');
        if text.is_empty() || text.starts_with(['>', '<']) {
            return None;
        }
        let end = text
            .find(|next: char| next.is_whitespace() || matches!(next, '=' | '>' | '/'))
            .unwrap_or(text.len());
        if end == 0 {
            text = &text[1..];
            continue;
        }
        let (key, after) = text.split_at(end);
        let Some(value) = after.trim_start().strip_prefix('=') else {
            text = after;
            continue;
        };
        let value = value.trim_start();
        let (value, after) = match value.chars().next() {
            Some(quote @ ('"' | '\'')) => value[1..].split_once(quote)?,
            _ => value.split_at(
                value
                    .find(|next: char| next.is_whitespace() || next == '>')
                    .unwrap_or(value.len()),
            ),
        };
        if key.eq_ignore_ascii_case(name) {
            return Some(value.replace("&amp;", "&"));
        }
        text = after;
    }
}

/// Whether a file whose name ends in this is a note.
pub fn is_markdown(extension: &str) -> bool {
    ["md", "markdown"]
        .iter()
        .any(|known| extension.eq_ignore_ascii_case(known))
}

/// The scheme of an address, in lower case, if it has one. A single letter is a Windows
/// drive, not a scheme.
pub(crate) fn scheme(address: &str) -> Option<&'static str> {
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
        crate::address::SCHEME => crate::address::SCHEME,
        "data" => "data",
        "file" => "file",
        _ => "other",
    })
}

/// Resolves a relative address against the folder of `note`, giving a path relative to
/// the notes folder. An address that starts with `/` is taken from the notes folder
/// itself. Returns `None` for an empty address or one that climbs out of the folder.
pub(crate) fn resolve(note: &Path, address: &str) -> Option<PathBuf> {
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
pub fn percent_decode(address: &str) -> String {
    String::from_utf8_lossy(&percent_bytes(address)).into_owned()
}

/// The same as bytes, for a path, which need not be text.
pub(crate) fn percent_bytes(address: &str) -> Vec<u8> {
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
    decoded
}

#[cfg(test)]
mod tests {
    use super::*;

    fn end() -> String {
        format!("\n```{END_OF_NOTE}\n```\n")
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
    fn every_place_maps_back_as_walking_the_pieces_finds_it() {
        // What `to_note` worked out before it searched: every piece walked in turn.
        fn walked(read: &ReadSource, offset: usize) -> usize {
            let mut longer = 0isize;
            for &(at, len, stands_for) in &read.changed {
                if at >= offset {
                    break;
                }
                if offset < at + len {
                    return (at as isize - longer).max(0) as usize;
                }
                longer += len as isize - stands_for as isize;
            }
            ((offset as isize - longer).max(0) as usize).min(read.note_len)
        }
        let mut note = String::from("# Many links\n\n");
        for n in 0..60 {
            note.push_str(&format!(
                "- [{}] Call [[Sam {n}]] about [[Project {n}#Plan|the plan]] and é\n",
                if n % 3 == 0 { "x" } else { " " }
            ));
        }
        let read = prepare(&note);
        assert!(read.changed.len() > 100);
        for offset in 0..=read.text().len() + 2 {
            assert_eq!(read.to_note(offset), walked(&read, offset), "at {offset}");
        }
        // And a note with nothing in it that differs.
        let plain = prepare("Plain text.");
        for offset in 0..=plain.text().len() {
            assert_eq!(plain.to_note(offset), walked(&plain, offset));
        }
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
    fn a_task_with_no_words_is_a_task_wherever_the_list_of_todos_has_one() {
        /// The box of each task that the view's parser finds, as `true` for a done one.
        fn boxes(node: &Node, found: &mut Vec<bool>) {
            if let Node::ListItem(item) = node {
                found.extend(item.checked);
            }
            for child in node.children().into_iter().flatten() {
                boxes(child, found);
            }
        }
        for note in [
            "- [ ] \n",
            "- [ ]\n",
            "- [ ]",
            "- [x] \n- [ ] \n- [ ] One\n",
            "## Three things\n\n- [ ] \n- [ ] \n- [ ] \n\n## Notes\n",
            "1. [ ] \n",
            "- [ ] \n  - [X] \n",
            "- [ ] \r\n- [ ] Two\r\n",
            "> - [ ] \n",
            "- [ ] \n\n  More of it.\n",
            "- [] \n- [  ] \n- \\[ ] \n[ ] \n",
            "```\n- [ ] \n```\n",
        ] {
            let read = prepare(note);
            let mut seen = Vec::new();
            if let Some(root) = parse(read.text()) {
                boxes(&root, &mut seen);
            }
            let listed: Vec<bool> = crate::passage::tasks(note)
                .iter()
                .map(|task| task.done)
                .collect();
            assert_eq!(seen, listed, "{note:?}");
        }
        // The box is still the note's, so a click ticks it, and a click beside it is a click
        // after its space, where the words go.
        let note = "- [x] One\n- [ ] \n";
        let read = prepare(note);
        let words = read.text().find(BLANK).unwrap_or_default();
        assert_eq!(read.to_note(words), note.len() - 1);
        assert_eq!(read.to_note(words + BLANK.len()), note.len() - 1);
        let at = read.text().find("[ ]").unwrap_or_default();
        assert_eq!(
            flip_task(note, read.range_to_note(at..at + 3)).map(|flip| flip.with),
            Some("x")
        );
    }

    #[test]
    fn an_item_with_no_words_has_something_after_its_bullet() {
        for (note, read_as) in [
            ("- \n", "- \u{A0}\n"),
            ("One\n\n-\n", "One\n\n- \u{A0}\n"),
            ("1. One\n2. \n", "1. One\n2. \u{A0}\n"),
            ("- One\n- \n- Three\n", "- One\n- \u{A0}\n- Three\n"),
            // What is not an item, or has something in it, is left as it is.
            ("One\n- \n", "One\n- \n"),
            ("- ```\n  code\n  ```\n", "- ```\n  code\n  ```\n"),
            ("```\n- \n```\n", "```\n- \n```\n"),
        ] {
            assert_eq!(
                prepare(note).text(),
                format!("{read_as}{}", end()),
                "{note:?}"
            );
        }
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
    fn front_matter_is_given_as_a_row_of_its_tags() {
        let note = "---\ntitle: A note\ntags: [x, Work/Clients, X]\n---\n\n- [x] Done\n";
        let read = prepare(note);
        let row = format!(
            "[#x]({TAG_SCHEME}:x) [#Work/Clients]({TAG_SCHEME}:Work%2FClients)\n\
             ```{FIELDS}\n---\ntitle: A note\ntags: [x, Work/Clients, X]\n---\n```\n<!-- -->\n"
        );
        assert!(read.text().starts_with(&format!("{row}\n- [x] ~~Done~~\n")));
        // The row stands for the whole front matter, and the body after it maps back.
        let body = note.find("- [x]").unwrap_or_default();
        assert_eq!(read.from_note(body), row.len() + 1);
        assert_eq!(read.to_note(row.len() + 1), body);
        assert_eq!(read.to_note(3), 0);
        assert_eq!(read.from_note(10), 0);
        let links = links_in(read.text());
        assert_eq!(links.len(), 2);
        assert_eq!(links[1].0, "#Work/Clients");
        assert_eq!(tag_target(&links[1].1), Some("Work/Clients".to_owned()));
    }

    #[test]
    fn front_matter_with_nothing_in_it_is_given_as_nothing() {
        let note = "---\ntags: []\n---\n# A note\n\nText\n";
        let read = prepare(note);
        assert_eq!(
            read.text(),
            format!("<!-- -->\n# A note\n\nText\n{}", end())
        );
        let note = "---\ntitle: A `note`\nlink: [[Front]]\ncode: \"````\"\n---\n# A note\n\nText\n";
        let read = prepare(note);
        let front = "---\ntitle: A `note`\nlink: [[Front]]\ncode: \"````\"\n---";
        let row = format!("`````{FIELDS}\n{front}\n`````\n<!-- -->\n");
        assert_eq!(read.text(), format!("{row}# A note\n\nText\n{}", end()));
        // The heading begins where it begins in the note, not where the front matter does.
        let body = note.find("# A note").unwrap_or_default();
        let after = row.len();
        assert_eq!(read.from_note(body), after);
        assert_eq!(read.to_note(after), body);
        assert_eq!(read.to_note(0), 0);
        assert_eq!(read.to_note(after + 2), body + 2);
        // A list of lines, and text straight after the front matter, make their own block.
        let note = "\u{feff}---\ntags:\n  - one\n---\nText\n";
        let read = prepare(note);
        assert_eq!(
            read.text(),
            format!(
                "\u{feff}[#one]({TAG_SCHEME}:one)\n<!-- -->\nText\n{}",
                end()
            )
        );
        // Front matter with no close is not front matter, and is left as written.
        let note = "---\ntags: [x]\n\nText\n";
        assert_eq!(prepare(note).text(), format!("{note}{}", end()));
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

    fn links_in(text: &str) -> Vec<(String, String)> {
        fn walk(node: &Node, found: &mut Vec<(String, String)>) {
            if let Node::Link(link) = node {
                let shown: String = link
                    .children
                    .iter()
                    .filter_map(|child| match child {
                        Node::Text(text) => Some(text.value.as_str()),
                        _ => None,
                    })
                    .collect();
                found.push((shown, link.url.clone()));
            }
            for child in node.children().into_iter().flatten() {
                walk(child, found);
            }
        }
        let mut found = Vec::new();
        if let Some(root) = parse(text) {
            walk(&root, &mut found);
        }
        found
    }

    #[test]
    fn a_wiki_link_is_given_to_the_view_as_a_link() {
        let source = prepare("See [[Project kickoff]].\n");
        assert_eq!(
            source.text(),
            format!(
                "See [Project kickoff]({WIKI_SCHEME}:Project%20kickoff).\n{}",
                end()
            )
        );
        // The view's parser reads it as a link showing the target.
        assert_eq!(
            links_in(source.text()),
            [(
                "Project kickoff".to_owned(),
                format!("{WIKI_SCHEME}:Project%20kickoff")
            )]
        );
    }

    #[test]
    fn a_wiki_link_shows_its_label_and_carries_its_heading() {
        let source = prepare("[[Kickoff#Agenda|the *agenda*]] and [[Budget: 2027 (v2)#Totals]]\n");
        let links = links_in(source.text());
        assert_eq!(links[0].0, "the *agenda*");
        assert_eq!(
            wiki_target(&links[0].1),
            Some(("Kickoff".to_owned(), Some("Agenda".to_owned())))
        );
        assert_eq!(links[1].0, "Budget: 2027 (v2) › Totals");
        assert_eq!(
            wiki_target(&links[1].1),
            Some(("Budget: 2027 (v2)".to_owned(), Some("Totals".to_owned())))
        );
        assert_eq!(
            link_target(Path::new("Inbox/A.md"), &links[0].1),
            LinkTarget::Wiki {
                target: "Kickoff".to_owned(),
                heading: Some("Agenda".to_owned())
            }
        );
        assert_eq!(wiki_target("https://example.com"), None);
        assert_eq!(wiki_target("Project kickoff.md"), None);
    }

    #[test]
    fn a_tag_is_given_to_the_view_as_a_link_of_its_own() {
        let note = "Sketched it. #design and **#work/clients**\n";
        let source = prepare(note);
        assert_eq!(
            source.text(),
            format!(
                "Sketched it. [#design]({TAG_SCHEME}:design) and \
                 **[#work/clients]({TAG_SCHEME}:work%2Fclients)**\n{}",
                end()
            )
        );
        // The view's parser reads each as a link showing the tag as written.
        let links = links_in(source.text());
        assert_eq!(links[0].0, "#design");
        assert_eq!(links[1].0, "#work/clients");
        assert_eq!(tag_target(&links[1].1), Some("work/clients".to_owned()));
        assert_eq!(
            link_target(Path::new("A.md"), &links[0].1),
            LinkTarget::Tag("design".to_owned())
        );
        assert_eq!(tag_target(&format!("{TAG_SCHEME}:123")), None);
        assert_eq!(tag_target("https://example.com/#design"), None);
        // A place in the note still maps to the same place across a tag.
        let after = source.text().find(" and").unwrap_or_default();
        assert_eq!(source.to_note(after), note.find(" and").unwrap_or_default());
    }

    #[test]
    fn a_tag_in_code_or_a_link_is_left_as_written() {
        let note = "---\nnote: \"#front\"\n---\n\n`#inline` [#label](https://example.com/#x) \
                    [[Note#Heading]]\n\n```\n#fenced\n```\n";
        let source = prepare(note);
        assert!(!source.text().contains(TAG_SCHEME));
        assert_eq!(links_in(source.text()).len(), 2);
    }

    #[test]
    fn a_wiki_link_in_code_or_front_matter_is_not_a_link() {
        let body = "\n`[[inline]]`\n\n```\n[[fenced]]\n```\n";
        let note = format!("---\nlink: [[Front]]\n---\n{body}");
        let row = format!("```{FIELDS}\n---\nlink: [[Front]]\n---\n```\n<!-- -->\n");
        assert_eq!(prepare(&note).text(), format!("{row}{body}{}", end()));
        assert!(links_in(prepare(&note).text()).is_empty());
    }

    #[test]
    fn a_wiki_link_in_a_done_task_is_struck_and_still_a_link() {
        let source = prepare("- [x] Read [[Kickoff]]\n- [ ] Next\n");
        assert_eq!(
            source.text(),
            format!(
                "- [x] ~~Read [Kickoff]({WIKI_SCHEME}:Kickoff)~~\n- [ ] Next\n{}",
                end()
            )
        );
        assert_eq!(links_in(source.text()).len(), 1);
    }

    #[test]
    fn a_box_after_a_wiki_link_still_maps_back_to_the_note() {
        let note = "See [[Project kickoff|the kickoff]] first.\n\n- [x] Done [[A]]\n- [ ] Open\n";
        let source = prepare(note);
        let text = source.text();
        for mark in ["[x]", "[ ]"] {
            let at = text.find(mark).unwrap_or(usize::MAX);
            let range = source.range_to_note(at..at + 3);
            assert_eq!(&note[range], mark);
        }
        // A place inside a link is the start of the wiki link it stands for, and the
        // places after it line up again.
        let inside = text.find("the kickoff").map(|at| source.to_note(at));
        assert!(inside.is_some());
        assert_eq!(inside, note.find("[[Project"));
        let after = text.find(" first.").map(|at| source.to_note(at));
        assert!(after.is_some());
        assert_eq!(after, note.find(" first."));
    }

    #[test]
    fn an_emoji_s_shortcode_is_given_to_the_view_as_the_emoji() {
        let note = "Out :tada: now [:rocket: go](a.md) `:tada:` https://a.b/:tada: end\n";
        let read = prepare(note);
        assert!(
            read.text()
                .starts_with("Out 🎉 now [🚀 go](a.md) `:tada:` https://a.b/:tada: end\n"),
            "{}",
            read.text()
        );
        // What follows it still maps back to its own place, and the emoji to its start.
        let word = read.text().find("now").unwrap_or_default();
        assert_eq!(Some(read.to_note(word)), note.find("now"));
        assert_eq!(read.to_note(5), 4);
        let done = prepare("- [x] :tada:\n");
        assert!(done.text().contains("~~🎉~~"), "{}", done.text());
    }

    #[test]
    fn a_place_in_the_note_is_found_in_the_view_s_text() {
        let note =
            "See [[Project kickoff|the kickoff]] first.\n\n- [x] Done [[A]] now\n- [ ] Open\n";
        let source = prepare(note);
        let text = source.text();
        for word in ["See", " first.", "Done", "now", "Open", "- [ ]"] {
            let in_note = note.find(word).unwrap_or(usize::MAX);
            let in_text = source.from_note(in_note);
            assert!(
                text[in_text..].starts_with(word),
                "{word}: {:?}",
                &text[in_text..]
            );
            // And back again.
            assert_eq!(source.to_note(in_text), in_note, "{word}");
        }
        // Inside a wiki link is the start of the link that stands for it.
        let inside = note.find("kickoff|").unwrap_or(usize::MAX);
        assert!(text[source.from_note(inside)..].starts_with("[the kickoff]("));
        assert_eq!(source.from_note(usize::MAX), text.len() - end().len());
    }

    #[test]
    fn a_range_inside_a_wiki_link_is_the_whole_link_in_the_view() {
        let note = "See [[Project kickoff|the kickoff]] first, then [[A]].\n";
        let source = prepare(note);
        let text = source.text();
        let of = |word: &str| {
            let at = note.find(word).unwrap_or(usize::MAX);
            &text[source.range_from_note(at..at + word.len())]
        };
        // Outside a link a word is itself.
        assert_eq!(of("first"), "first");
        assert_eq!(of("See"), "See");
        // Inside one it is the link, whichever part of it the word is in.
        let link = "[the kickoff](russmd-wikilink:Project%20kickoff)";
        assert_eq!(of("Project"), link);
        assert_eq!(of("the kick"), link);
        assert_eq!(of("[[Project kickoff|the kickoff]]"), link);
        // Across a link's edge it runs from the link's start, or to its end.
        assert_eq!(of("See [[Proj"), format!("See {link}"));
        assert_eq!(of("kickoff]] first"), format!("{link} first"));
        assert!(of("[[A]]").starts_with("[A]("));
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
        assert_eq!(
            link_target(note, "russmd://today"),
            LinkTarget::App("russmd://today".into())
        );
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
        assert_eq!(
            link_target(note, "report.pdf"),
            LinkTarget::File("Work/Projects/report.pdf".into())
        );
        assert_eq!(link_target(note, "../../../report.pdf"), LinkTarget::Other);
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

    #[test]
    fn a_note_it_shows_is_one_piece_that_stands_for_the_link() {
        let index = crate::index::Index::of_texts([(
            "B.md",
            "# B\n\nSome #tag :smile:\n\n- [x] done\n\n```mermaid\nflowchart LR\n```\n",
        )]);
        let embeds = Embeds::new(std::sync::Arc::new(index), Path::new("A.md"));
        let note = "Before\n\n![[B]]\n\nAfter #x\n";
        let read = prepare_with(note, &embeds, &[]);
        let card = "> [!russmd-embed]\n> [B](russmd-wikilink:B)\n>\n> Some [#tag](russmd-tag:tag) \u{1f604}\n>\n> - [x] ~~done~~\n>\n> ```mermaid\n> flowchart LR\n> ```";
        assert!(read.text().contains(card), "{}", read.text());
        assert_eq!(read.text().matches(END_OF_NOTE).count(), 1);
        assert_eq!(read.diagrams(), ["flowchart LR"]);
        let at = |text: &str| read.text().find(text).map(|at| read.to_note(at));
        assert_eq!(at("done"), Some(8));
        assert_eq!(at("After"), note.find("After"));
        assert_eq!(read.from_note(8), 8);
        // With nothing to show it is the link it was.
        assert_eq!(prepare(note).text().matches("russmd-wikilink").count(), 1);
    }

    #[test]
    fn what_is_under_a_folded_heading_is_left_out() {
        let note = "# T\n\n## One\n\nText [[A]] #tag\n\n- [x] done\n\n## Two\n\nLast[^1]\n\n## Notes\n\n[^1]: Said\n";
        let sections = folds::sections(note);
        let hidden: Vec<_> = [0, 2].map(|at| sections[at].hides.clone()).into();
        let read = prepare_with(note, &Embeds::default(), &hidden);
        assert!(
            read.text()
                .starts_with("# T\n\n## One\n\n## Two\n\nLast[^1]\n\n## Notes\n\n[^1]: Said\n"),
            "{}",
            read.text()
        );
        // A place under it is where the heading ends, and those after it are found.
        let one = note.find("## One").map(|at| at + 6);
        assert_eq!(note.find("done").map(|at| read.from_note(at)), one);
        let last = read.text().find("Last").map(|at| read.to_note(at));
        assert_eq!(last, note.find("Last"));
    }

    #[test]
    fn a_picture_gives_its_dark_image() {
        let readme = r#"<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.svg">
    <img src="assets/banner.svg" width="560" alt="a > b">
  </picture>
</h1>

<PICTURE><SOURCE srcset='d@2x.png 2x, d.png' media='(PREFERS-COLOR-SCHEME:DARK)'/><IMG alt=x src=l.png></PICTURE>
"#;
        let found = dark_pictures(readme);
        assert_eq!(found.len(), 2);
        assert_eq!(found["assets/banner.svg"], "assets/banner-dark.svg");
        assert_eq!(found["l.png"], "d@2x.png");
    }

    #[test]
    fn tags_with_nothing_between_them_are_told_from_what_says_something() {
        for text in [
            "<div align=\"center\">",
            "</div>",
            "  <DIV data-x='a>b'>\n</DIV>  ",
            "<br/><a name=\"top\"></a>",
        ] {
            assert!(only_tags(text), "{text}");
        }
        for text in [
            "",
            "<!-- a note to self -->",
            "</div> <!-- and one here -->",
            "<b>words</b>",
            "[a]: <https://example.com>",
            "< not a tag >",
            "<div align=\"center",
        ] {
            assert!(!only_tags(text), "{text}");
        }
    }

    #[test]
    fn what_has_no_dark_image_gives_none() {
        for text in [
            "",
            "![a](a.png) <img src=\"a.png\">",
            // A light source only, and one commented out.
            "<picture><source media=\"(prefers-color-scheme: light)\" srcset=\"l.png\"><img src=\"a.png\"></picture>",
            "<picture><!-- <source media=\"(prefers-color-scheme: dark)\" srcset=\"d.png\"> --><img src=\"a.png\"></picture>",
            // A source outside a picture, and a picture cut off.
            "<source media=\"(prefers-color-scheme: dark)\" srcset=\"d.png\"><img src=\"a.png\">",
            "<picture><source media=\"(prefers-color-scheme: dark)\" srcset=\"d.png\"><img src=\"a",
            "<picture></picture><img src=\"a.png\"> < é <",
        ] {
            assert!(dark_pictures(text).is_empty(), "{text}");
        }
    }
}

//! Text that was copied with its formatting, from a web page or a word processor, as
//! markdown (the plan, section 3.39).
//!
//! What another app puts on the clipboard is HTML, and hardly two write it alike: Google
//! Docs says "bold" in a style, Word writes a list as paragraphs that look like one, and a
//! browser puts the page's own colours on every word. [`markdown`] takes from it what
//! markdown has marks for and leaves the rest.
//!
//! The tags are read by [`crate::article`], which reads pages for Links. That one looks for
//! the part of a page that is its text. Here all of it is wanted, since somebody selected it.
//!
//! What is copied is untrusted, and its words are only words: a mark that markdown or the
//! app would act on is written with a backslash, so that a page cannot make a tag of the
//! user's, or a heading out of what looked like text. A backslash that changes nothing is
//! taken out again, because this is text that somebody will go on writing in.

use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use markdown::mdast;
use pulldown_cmark::{Event, Parser, TextMergeWithOffset};

use crate::article::{self, Kind, Node, Tree, is_block};
use crate::dates::Date;
use crate::error::{Error, Result};
use crate::formatting::Change;
use crate::images::{self, Added};
use crate::{fetch, library, link, links, marker, page, reading, table, tags, text, vault};

/// The most HTML that is read, in bytes. More than this is pasted as its words alone.
const LONGEST: usize = 24 * 1024 * 1024;
/// How deep lists and quotations go into one another.
const DEEP: usize = 8;
/// The most pictures of one paste that are fetched, and how many at a time.
const MOST_PICTURES: usize = 100;
const TOGETHER: usize = 4;
/// How often a note is written again when something else changes it at the same moment.
const TRIES: usize = 4;
/// How much is parsed, in bytes, to find which backslashes are not needed.
const CHECKED: usize = 6 * 1024 * 1024;

/// What was copied, as markdown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pasted {
    pub text: String,
    /// The pictures in it, in the order they come.
    pub pictures: Vec<Picture>,
    /// Whether there are words in it, and not pictures alone.
    pub has_words: bool,
    /// Whether the first block, and the last, are words that can go on a line with others.
    begins_with_words: bool,
    ends_with_words: bool,
}

/// A picture in what was copied, which is not in the notes folder yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// What stands for its address in the text.
    pub written: String,
    /// Where it is: an address on the web, or the picture itself in a `data:` address.
    pub address: String,
}

impl Pasted {
    /// Whether some of its pictures came with it, and are not on the web.
    pub fn holds_pictures(&self) -> bool {
        self.pictures.iter().any(Picture::is_held)
    }

    /// Whether it is a picture and nothing else.
    pub fn is_one_picture(&self) -> bool {
        !self.has_words && self.pictures.len() == 1
    }

    /// Asks `keep` for a place for each picture that came with what was copied, and writes
    /// it in the text. One that has none leaves its description.
    pub fn keep_held(&mut self, mut keep: impl FnMut(&Picture) -> Option<String>) {
        for picture in std::mem::take(&mut self.pictures) {
            if !picture.is_held() {
                self.pictures.push(picture);
                continue;
            }
            let end = format!("]({})", picture.written);
            let Some(at) = self.text.find(&end) else {
                continue;
            };
            match keep(&picture) {
                Some(place) => self
                    .text
                    .replace_range(at..at + end.len(), &format!("]({place})")),
                None => {
                    let start = self.text[..at].rfind("![").unwrap_or(at);
                    let alt = self.text.get(start + 2..at).unwrap_or_default().to_owned();
                    self.text.replace_range(start..at + end.len(), &alt);
                }
            }
        }
    }
}

impl Picture {
    /// Whether this is the picture itself, and not where it is on the web.
    pub fn is_held(&self) -> bool {
        self.address
            .get(..5)
            .is_some_and(|start| start.eq_ignore_ascii_case("data:"))
    }

    /// Saves the picture in `assets/`, fetching it first if it is on the web. It is filed
    /// under `date`, and one that has no name of its own is named with `stamp`. Blocks until
    /// it is there, so it is called off the main thread.
    pub fn save(&self, root: &Path, date: Date, stamp: &str) -> Result<Added> {
        let Some((kind, bytes)) = held(&self.address) else {
            return fetch::add_image(root, date, &self.address);
        };
        images::save(root, date, &images::pasted_name(stamp, kind), &bytes)
    }
}

/// Where the pictures of a paste are saved.
#[derive(Clone, Debug)]
pub struct Keep {
    /// The notes folder.
    pub root: PathBuf,
    /// The note they are for, in the notes folder.
    pub note: PathBuf,
    pub today: Date,
    /// What a picture with no name of its own is named with, as [`images::pasted_name`] has it.
    pub stamp: String,
}

/// As [`markdown`], with the pictures that came with the text saved: they are not on the web
/// to be fetched later. Without a place to `keep` them they are left out, and so is one that
/// cannot be saved, which `failed` is told of. A picture and nothing else is left as it is,
/// since it is on the clipboard as well. Blocks, so it is called off the main thread when
/// there is much to read.
pub fn read(html: &str, keep: Option<&Keep>, mut failed: impl FnMut(Error)) -> Option<Pasted> {
    let mut pasted = markdown(html)?;
    if pasted.holds_pictures() && !pasted.is_one_picture() {
        pasted.keep_held(|picture| {
            let keep = keep?;
            let added = picture.save(&keep.root, keep.today, &keep.stamp);
            let added = added.map_err(&mut failed).ok()?;
            Some(images::address(&keep.note, &added.rel))
        });
    }
    Some(pasted)
}

/// Fetches the pictures and saves them, each address once and a few at a time. Gives those
/// that are saved, and why the others are not. One that has only been left, because there
/// are more than [`MOST_PICTURES`], is among them. Blocks until all have arrived or failed.
pub fn save_all(pictures: &[Picture], keep: &Keep) -> (Saved, Vec<Error>) {
    let mut wanted: Vec<&Picture> = Vec::new();
    for picture in pictures {
        if !wanted.iter().any(|one| one.address == picture.address) {
            wanted.push(picture);
        }
    }
    let mut failed: Vec<Error> = wanted
        .iter()
        .skip(MOST_PICTURES)
        .map(|picture| Error::Fetch {
            address: picture.address.clone(),
            detail: String::new(),
        })
        .collect();
    let left = Mutex::new(wanted.iter().take(MOST_PICTURES));
    let done = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..TOGETHER.min(wanted.len()) {
            scope.spawn(|| {
                loop {
                    let next = left.lock().ok().and_then(|mut left| left.next());
                    let Some(picture) = next else { return };
                    let added = picture.save(&keep.root, keep.today, &keep.stamp);
                    if let Ok(mut done) = done.lock() {
                        done.push((picture.address.as_str(), added));
                    }
                }
            });
        }
    });
    let mut found = HashMap::new();
    for (address, added) in done.into_inner().unwrap_or_default() {
        match added {
            Ok(added) => {
                found.insert(address, added.rel);
            }
            Err(error) => failed.push(error),
        }
    }
    let saved = pictures
        .iter()
        .filter_map(|one| Some((one.written.clone(), found.get(&*one.address)?.clone())))
        .collect();
    (saved, failed)
}

/// The picture in a `data:` address, if it is one that the app knows.
pub(crate) fn held(address: &str) -> Option<(images::Kind, Vec<u8>)> {
    let (about, data) = address.get(5..)?.split_once(',')?;
    if !address[..5].eq_ignore_ascii_case("data:") || !about.trim_end().ends_with(";base64") {
        return None;
    }
    let mut bytes = Vec::with_capacity(data.len() / 4 * 3);
    let (mut bits, mut have) = (0u32, 0u32);
    for letter in data.bytes() {
        let value = match letter {
            b'A'..=b'Z' => letter - b'A',
            b'a'..=b'z' => letter - b'a' + 26,
            b'0'..=b'9' => letter - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            letter if letter.is_ascii_whitespace() => continue,
            _ => return None,
        };
        bits = bits << 6 | u32::from(value);
        have += 6;
        if have >= 8 {
            have -= 8;
            bytes.push((bits >> have) as u8);
            bits &= (1 << have) - 1;
        }
    }
    Some((images::Kind::sniff(&bytes)?, bytes))
}

/// What `html` says, as markdown. `None` when there are no words or pictures in it.
pub fn markdown(html: &str) -> Option<Pasted> {
    if html.len() > LONGEST {
        return None;
    }
    let tree = Tree::parse(html);
    let mut writer = Writer {
        tree: &tree,
        sheet: sheet(html),
        pictures: Vec::new(),
    };
    let mut blocks = Vec::new();
    writer.blocks(0, &Around::default(), 0, &mut blocks);
    while blocks.last().is_some_and(|block| block.kind == Is::Rule) {
        blocks.pop();
    }
    let mut left = CHECKED;
    let texts: Vec<String> = blocks
        .iter()
        .map(|block| lighter(&block.text, &mut left))
        .collect();
    let (first, last) = (blocks.first()?, blocks.last()?);
    let has_words = tree
        .0
        .iter()
        .any(|node| matches!(&node.kind, Kind::Text(words) if !words.trim().is_empty()));
    Some(Pasted {
        text: texts.join("\n\n"),
        has_words,
        pictures: writer.pictures,
        begins_with_words: first.kind == Is::Words,
        ends_with_words: last.kind == Is::Words,
    })
}

// ----- Into a note ----------------------------------------------------------------------------

/// The change that puts `pasted` in `note` in place of `selection`. `literal` are the
/// lines, counted from 0, that are code or front matter. `None` in those and in a table,
/// where only the words can go.
pub fn change(
    note: &str,
    selection: Range<usize>,
    pasted: &Pasted,
    literal: &[Range<usize>],
) -> Option<Change> {
    let first = note[..selection.start].matches('\n').count();
    let last = first + note[selection.clone()].matches('\n').count();
    let is_literal = literal
        .iter()
        .any(|lines| lines.start <= last && first < lines.end);
    if is_literal || table::is_in_table(note, selection.start) {
        return None;
    }
    let line = note[..selection.start].rfind('\n').map_or(0, |at| at + 1);
    let before = &note[line..selection.start];
    let after = note[selection.end..].split('\n').next().unwrap_or_default();
    let above = note[..line].trim_end_matches('\n').len() + 1 < line || line == 0;
    let (set_in, begun) = within(before);
    let mut range = selection.clone();
    let mut text = pasted.text.as_str();
    let mut start = String::new();
    if begun.trim().is_empty() {
        // On an empty line, or in an item or a quotation with nothing in it yet.
        let alone = pasted.begins_with_words && !text.contains("\n\n");
        if set_in.is_empty() {
            if !above && !alone {
                start.push('\n');
            }
        } else if !pasted.begins_with_words && is_item(before) {
            // A list pasted in an empty item takes the item's place.
            let indent = before.len() - before.trim_start().len();
            range.start = line + indent;
        }
    } else if !pasted.begins_with_words {
        start.push_str("\n\n");
        // Text before it that ends in a space would end in a line break.
        range.start -= before.len() - before.trim_end().len();
    }
    if start.is_empty() && !begun.trim().is_empty() && begun.ends_with(' ') {
        text = text.trim_start();
    }
    let set_in = if range.start < selection.start && start.is_empty() {
        before[..range.start - line].to_owned()
    } else {
        set_in
    };
    let text = text
        .split('\n')
        .enumerate()
        .map(|(at, line)| match at {
            0 if start.is_empty() => line.to_owned(),
            _ if line.is_empty() => set_in.trim_end().to_owned(),
            _ => format!("{set_in}{line}"),
        })
        .collect::<Vec<_>>()
        .join("\n");
    let below = note[selection.end + after.len()..].strip_prefix('\n');
    let end = if !after.trim().is_empty() {
        if pasted.ends_with_words { "" } else { "\n\n" }
    } else if below.is_some_and(|below| {
        !below.is_empty()
            && !below
                .split('\n')
                .next()
                .unwrap_or_default()
                .trim()
                .is_empty()
    }) && !(pasted.ends_with_words && !pasted.text.contains("\n\n"))
    {
        "\n"
    } else {
        ""
    };
    let caret = range.start + start.len() + text.len();
    Some(Change {
        range,
        with: format!("{start}{text}{end}"),
        select: caret..caret,
    })
}

/// What stands before each line of the item or the quotation that `before`, the start of a
/// line, is in, and what is written there after its mark.
fn within(before: &str) -> (String, &str) {
    let mut set_in = String::new();
    let mut rest = before;
    loop {
        let trimmed = rest.trim_start_matches([' ', '\t']);
        set_in.push_str(&rest[..rest.len() - trimmed.len()]);
        if let Some(quoted) = trimmed.strip_prefix('>') {
            set_in.push('>');
            rest = quoted;
            continue;
        }
        let Some(mark) = item_mark(trimmed) else {
            let has_mark = set_in.contains('>') || before.len() > rest.len();
            return (if has_mark { set_in } else { String::new() }, trimmed);
        };
        set_in.push_str(&" ".repeat(mark));
        rest = &trimmed[mark..];
        // A box is part of the item's text: what is under it stands under the box.
        for ticked in ["[ ] ", "[x] ", "[X] "] {
            rest = rest.strip_prefix(ticked).unwrap_or(rest);
        }
    }
}

/// How long the mark of a list's item is that `text` begins with, with the space after it.
fn item_mark(text: &str) -> Option<usize> {
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    let mark = if digits == 0 {
        text.starts_with(['-', '*', '+']).then_some(1)
    } else {
        text[digits..].starts_with(['.', ')']).then_some(digits + 1)
    }?;
    text[mark..].starts_with(' ').then_some(mark + 1)
}

fn is_item(before: &str) -> bool {
    item_mark(before.trim_start()).is_some()
}

/// The pictures of a paste that are in the notes folder now: what stood for each in the
/// text, and where it is.
pub type Saved = Vec<(String, PathBuf)>;

/// What puts the pictures' new addresses in a note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Swap {
    /// From the first of the addresses to the end of the last.
    pub range: Range<usize>,
    pub with: String,
    /// Each address, and how long what takes its place is.
    places: Vec<(Range<usize>, usize)>,
}

impl Swap {
    /// Where a place in the note is afterwards.
    pub fn moved(&self, offset: usize) -> usize {
        let mut now = offset;
        for (place, long) in &self.places {
            if place.end <= offset {
                now = now + long - place.len();
            } else if place.start < offset {
                now = now - (offset - place.start) + long;
            }
        }
        now
    }
}

/// What puts the addresses of the pictures that are `saved` in the text of the note at
/// `rel`. `near` is where they were pasted. `None` when none of them is there any more.
pub fn swap(text: &str, rel: &Path, near: usize, saved: &Saved) -> Option<Swap> {
    let mut found: Vec<(Range<usize>, String)> = Vec::new();
    for (written, now) in saved {
        let wanted = format!("]({written})");
        let place = text
            .match_indices(&wanted)
            .map(|(at, _)| at + 2..at + 2 + written.len())
            .filter(|place| !found.iter().any(|(taken, _)| taken == place))
            .min_by_key(|place| place.start.abs_diff(near));
        found.extend(place.map(|place| (place, images::address(rel, now))));
    }
    found.sort_by_key(|(place, _)| place.start);
    let range = found.first()?.0.start..found.last()?.0.end;
    let mut with = String::new();
    let mut from = range.start;
    let mut places = Vec::with_capacity(found.len());
    for (place, now) in found {
        with.push_str(&text[from..place.start]);
        with.push_str(&now);
        from = place.end;
        places.push((place, now.len()));
    }
    Some(Swap {
        range,
        with,
        places,
    })
}

/// As [`swap`], in the note's file: for a note that was closed before its pictures had
/// arrived. Returns whether they were still wanted there.
pub fn swap_in_file(root: &Path, rel: &Path, near: usize, saved: &Saved) -> Result<bool> {
    let path = vault::resolve(root, rel)?;
    for _ in 0..TRIES {
        let contents = library::read_note(&path)?;
        let (mut whole, format) = text::decode(&contents);
        let Some(swap) = swap(&whole, rel, near, saved) else {
            return Ok(false);
        };
        whole.replace_range(swap.range, &swap.with);
        match vault::save_note(&path, &text::encode(&whole, format), Some(&contents))? {
            vault::Saved::Changed { .. } => continue,
            vault::Saved::Written => return Ok(true),
        }
    }
    Err(vault::changed_meanwhile(&path))
}

// ----- Its blocks -----------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Is {
    Words,
    List,
    Rule,
    Other,
}

struct Block {
    kind: Is,
    text: String,
}

/// How the words of a run are marked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Marks {
    bold: bool,
    italic: bool,
    struck: bool,
    marked: bool,
}

/// What the words are in: marks, and the link they are part of.
#[derive(Clone, Default)]
struct Around {
    marks: Marks,
    link: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum What {
    Words(String),
    Code(String),
    Maths(String),
    Picture { alt: String, written: String },
    Break,
}

#[derive(Clone, Debug)]
struct Run {
    what: What,
    marks: Marks,
    link: Option<String>,
}

/// What the page's own style sheet says of a class, by the name of the tag and the class.
type Sheet = HashMap<String, Vec<(String, String)>>;

struct Writer<'a> {
    tree: &'a Tree,
    sheet: Sheet,
    pictures: Vec<Picture>,
}

impl<'a> Writer<'a> {
    fn node(&self, at: usize) -> &'a Node {
        &self.tree.0[at]
    }

    fn children(&self, at: usize) -> impl Iterator<Item = usize> + use<'a> {
        let tree = self.tree;
        let children = tree.0[at].children.iter().copied();
        children.filter(move |child| !is_left_out(&tree.0[*child]))
    }

    fn has_block(&self, at: usize) -> bool {
        let mut look: Vec<usize> = self.children(at).collect();
        while let Some(at) = look.pop() {
            if is_block(self.node(at).name()) {
                return true;
            }
            look.extend(self.children(at));
        }
        false
    }

    fn is_empty(&self, at: usize) -> bool {
        self.plain(at).trim().is_empty()
    }

    /// Whether `at` is a line in letters of one width, as macOS writes what was copied from
    /// Xcode or Terminal.
    fn is_typed(&self, at: usize) -> bool {
        let node = self.node(at);
        node.name() == "p"
            && looks(node, &self.sheet)
                .any(|(name, value)| name.starts_with("font") && is_of_one_width(&value))
            && !self.is_empty(at)
    }

    /// The line, or the lines, of a paragraph that [`Self::is_typed`]. The spaces that count
    /// are the ones that cannot be broken at.
    fn typed(&self, at: usize) -> String {
        let mut said = String::new();
        let mut look = vec![at];
        while let Some(at) = look.pop() {
            match &self.node(at).kind {
                Kind::Text(words) => {
                    for c in words.chars() {
                        let is_space = c.is_ascii_whitespace();
                        if !is_space {
                            said.push(if c == '\u{a0}' { ' ' } else { c });
                        } else if !said.is_empty() && !said.ends_with('\n') {
                            said.push(' ');
                        }
                    }
                }
                Kind::Element(name) if name == "br" => said.push('\n'),
                Kind::Element(_) => {
                    let children: Vec<usize> = self.children(at).collect();
                    look.extend(children.into_iter().rev());
                }
            }
        }
        // A line break at the end of a paragraph makes no line of its own.
        let said = said.strip_suffix('\n').unwrap_or(&said);
        let lines = said.split('\n').map(str::trim_end);
        lines.collect::<Vec<_>>().join("\n")
    }

    /// The words in `at` with nothing done to them. A block is on lines of its own.
    fn plain(&self, at: usize) -> String {
        let mut said = String::new();
        let mut look = vec![(at, false)];
        while let Some((at, ends)) = look.pop() {
            let node = self.node(at);
            let is_line = is_block(node.name()) && !said.is_empty() && !said.ends_with('\n');
            if ends || is_line {
                if !said.ends_with('\n') && !said.is_empty() {
                    said.push('\n');
                }
                if ends {
                    continue;
                }
            }
            match &node.kind {
                Kind::Text(words) => said.push_str(words),
                Kind::Element(name) if name == "br" => said.push('\n'),
                Kind::Element(name) => {
                    if is_block(name) {
                        look.push((at, true));
                    }
                    let children: Vec<usize> = self.children(at).collect();
                    look.extend(children.into_iter().rev().map(|child| (child, false)));
                }
            }
        }
        said
    }

    fn blocks(&mut self, at: usize, around: &Around, depth: usize, into: &mut Vec<Block>) {
        let around = around.with(self.node(at), &self.sheet);
        let children: Vec<usize> = self.children(at).collect();
        let mut words = Vec::new();
        let mut ix = 0;
        while let Some(&child) = children.get(ix) {
            ix += 1;
            if word_item(self.node(child)).is_some() {
                self.words(&mut words, into);
                let mut items = vec![child];
                while let Some(&next) = children.get(ix) {
                    let node = self.node(next);
                    let is_space =
                        matches!(&node.kind, Kind::Text(words) if words.trim().is_empty());
                    if word_item(node).is_some() {
                        items.push(next);
                    } else if !is_space {
                        break;
                    }
                    ix += 1;
                }
                self.word_list(&items, &around, into);
                continue;
            }
            if self.is_typed(child) {
                self.words(&mut words, into);
                let mut lines = self.typed(child);
                while let Some(&next) = children.get(ix) {
                    let is_space = self.node(next).name().is_empty() && self.is_empty(next);
                    // An empty line in the code may have lost the letters it is in.
                    let is_gap = self.node(next).name() == "p" && self.is_empty(next);
                    if self.is_typed(next) || is_gap {
                        lines.push('\n');
                        lines.push_str(&self.typed(next));
                    } else if !is_space {
                        break;
                    }
                    ix += 1;
                }
                let lines = lines.trim_matches('\n').trim_end();
                into.push(match lines.contains('\n') {
                    true => Block {
                        kind: Is::Other,
                        text: fenced(lines, ""),
                    },
                    false => Block {
                        kind: Is::Words,
                        text: article::code_words(lines.trim()),
                    },
                });
                continue;
            }
            if !is_block(self.node(child).name()) && !self.has_block(child) {
                self.inline(child, &around, &mut words);
                continue;
            }
            self.words(&mut words, into);
            self.block(child, &around, depth, into);
        }
        self.words(&mut words, into);
    }

    /// Ends a run of words: a paragraph, or several where there was an empty line in it.
    fn words(&mut self, runs: &mut Vec<Run>, into: &mut Vec<Block>) {
        into.extend(paragraphs(std::mem::take(runs)).into_iter().map(|runs| {
            let text = lines(&written(&runs));
            Block {
                kind: Is::Words,
                text,
            }
        }));
    }

    /// The words in `at` on one line, for a heading or a cell.
    fn line(&mut self, at: usize, around: &Around, bold: bool) -> String {
        let mut runs = Vec::new();
        let around = around.with(self.node(at), &self.sheet);
        let children: Vec<usize> = self.children(at).collect();
        for child in children {
            self.inline(child, &around, &mut runs);
        }
        for run in &mut runs {
            run.marks.bold &= bold;
        }
        let parts: Vec<String> = paragraphs(runs)
            .iter()
            .map(|runs| written(runs).replace('\n', " "))
            .collect();
        parts.join(" ").trim().to_owned()
    }

    fn block(&mut self, at: usize, around: &Around, depth: usize, into: &mut Vec<Block>) {
        let node = self.node(at);
        let mut put = |kind: Is, text: String| {
            if !text.is_empty() {
                into.push(Block { kind, text });
            }
        };
        let is_title = has_class(node, "MsoTitle");
        match node.name() {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "p" if node.name() != "p" || is_title => {
                let level = node.name()[1..].parse().unwrap_or(1);
                let words = self.line(at, around, false);
                if !words.is_empty() {
                    // A number sign at the end would be taken for part of the mark.
                    put(Is::Other, format!("{} {words}", "#".repeat(level)));
                }
            }
            "hr" => {
                // Not first or twice, where it divides nothing.
                if into.last().is_some_and(|last| last.kind != Is::Rule) {
                    into.push(Block {
                        kind: Is::Rule,
                        text: "***".to_owned(),
                    });
                }
            }
            "pre" => put(Is::Other, self.code(at)),
            _ if is_code(node, &self.sheet) => {
                let code = self.plain(at).replace('\u{a0}', " ");
                let code = code.trim_matches('\n');
                if code.contains('\n') {
                    put(Is::Other, fenced(code, ""));
                } else if !code.trim().is_empty() {
                    put(Is::Words, article::code_words(code.trim()));
                }
            }
            "ul" | "ol" if depth < DEEP => {
                let list = self.list(at, around, depth);
                put(Is::List, list);
            }
            "blockquote" if depth < DEEP => {
                let mut inside = Vec::new();
                self.blocks(at, around, depth + 1, &mut inside);
                let text = joined(&inside, "\n\n");
                let quoted: Vec<String> = text
                    .split('\n')
                    .map(|line| format!("> {line}").trim_end().to_owned())
                    .collect();
                if !text.is_empty() {
                    put(Is::Other, quoted.join("\n"));
                }
            }
            "table" => match self.table(at, around) {
                Some(table) => put(Is::Other, table),
                None => self.blocks(at, around, depth, into),
            },
            "div" | "span" if has_class(node, "katex-display") => {
                if let Some(maths) = self.maths(at) {
                    put(Is::Other, format!("$$\n{maths}\n$$"));
                }
            }
            _ => self.blocks(at, around, depth, into),
        }
    }

    fn code(&self, at: usize) -> String {
        let code = self.plain(at).replace('\u{a0}', " ");
        let code = code.trim_matches('\n').trim_end();
        if code.trim().is_empty() {
            return String::new();
        }
        let mut look = vec![at, self.node(at).parent];
        look.extend(self.children(at));
        let language = look.into_iter().find_map(|at| {
            let class = self.node(at).attribute("class");
            // MDN's say `brush: css`.
            let mut words = class.split_whitespace();
            if words.any(|word| word == "brush:") {
                return words.next().map(str::to_ascii_lowercase);
            }
            class.split_whitespace().find_map(|word| {
                ["language-", "lang-", "highlight-source-"]
                    .iter()
                    .find_map(|start| word.strip_prefix(start))
                    .map(str::to_ascii_lowercase)
            })
        });
        // A name the app uses for blocks of its own is not for what is pasted.
        let language = language.filter(|language| {
            language.len() <= 20
                && !language.starts_with("russmd")
                && language
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '#' | '_' | '-'))
        });
        fenced(code, &language.unwrap_or_default())
    }

    // ----- Lists ---------------------------------------------------------------------------

    fn list(&mut self, at: usize, around: &Around, depth: usize) -> String {
        let node = self.node(at);
        let ordered = node.name() == "ol";
        let start: u32 = node.attribute("start").parse().unwrap_or(1);
        let around = around.with(node, &self.sheet);
        let mut items: Vec<(Option<bool>, Vec<Block>)> = Vec::new();
        let children: Vec<usize> = self.children(at).collect();
        for child in children {
            let node = self.node(child);
            let mut inside = Vec::new();
            match node.name() {
                "" => {}
                // Google Docs has a list in a list where it should be in an item.
                "ul" | "ol" => {
                    self.block(child, &around, depth + 1, &mut inside);
                    match items.last_mut() {
                        Some((_, item)) => item.append(&mut inside),
                        None => items.push((None, inside)),
                    }
                }
                _ => {
                    self.blocks(child, &around, depth + 1, &mut inside);
                    let ticked = self.ticked(child).or_else(|| drawn_box(&mut inside));
                    if !inside.is_empty() || ticked.is_some() {
                        items.push((ticked, inside));
                    }
                }
            }
        }
        let items = items.into_iter().enumerate().map(|(nth, (ticked, item))| {
            let nth = u32::try_from(nth).unwrap_or(u32::MAX);
            let mark = match ordered {
                true => format!("{}. ", start.saturating_add(nth)),
                false => "- ".to_owned(),
            };
            let tight = item.iter().skip(1).all(|block| block.kind == Is::List);
            let text = joined(&item, if tight { "\n" } else { "\n\n" });
            let ticked = match ticked {
                Some(true) => "[x] ",
                Some(false) => "[ ] ",
                None => "",
            };
            format!("{mark}{ticked}{}", article::indented(&text, mark.len()))
        });
        items.collect::<Vec<_>>().join("\n")
    }

    /// Whether the item has a box, and whether it is ticked.
    fn ticked(&self, item: usize) -> Option<bool> {
        let node = self.node(item);
        if node.attribute("role") == "checkbox" {
            return Some(node.attribute("aria-checked") == "true");
        }
        let mut look: Vec<usize> = self.node(item).children.clone();
        while let Some(at) = look.pop() {
            let node = self.node(at);
            if node.name() == "input" && node.attribute("type").eq_ignore_ascii_case("checkbox") {
                return Some(node.attributes.iter().any(|(name, _)| name == "checked"));
            }
            if !matches!(node.name(), "ul" | "ol") {
                look.extend(&node.children);
            }
        }
        None
    }

    /// Word's paragraphs that are drawn as a list.
    fn word_list(&mut self, items: &[usize], around: &Around, into: &mut Vec<Block>) {
        let mut out: Vec<String> = Vec::new();
        // The width of the mark, and the number reached, at each level that is open.
        let mut open: Vec<(usize, u32)> = Vec::new();
        for &at in items {
            let level = word_item(self.node(at)).unwrap_or(1).min(DEEP);
            let number = self.word_number(at);
            let words = self.line(at, around, true);
            if words.is_empty() {
                continue;
            }
            open.truncate(level);
            while open.len() < level {
                open.push((2, 0));
            }
            let indent: usize = open[..level - 1].iter().map(|(width, _)| width).sum();
            let here = &mut open[level - 1];
            let mark = match number {
                Some(said) => {
                    here.1 = said.unwrap_or(here.1.saturating_add(1));
                    format!("{}. ", here.1)
                }
                None => "- ".to_owned(),
            };
            here.0 = mark.len();
            out.push(format!("{}{mark}{words}", " ".repeat(indent)));
        }
        if !out.is_empty() {
            into.push(Block {
                kind: Is::List,
                text: out.join("\n"),
            });
        }
    }

    /// Whether Word's item has a number, and what it is if it is written in digits.
    fn word_number(&self, at: usize) -> Option<Option<u32>> {
        let mut look = self.node(at).children.clone();
        while let Some(at) = look.pop() {
            let node = self.node(at);
            if is_word_mark(node) {
                let mark = self.node(at).children.iter().map(|at| self.plain(*at));
                let mark: String = mark.collect();
                let number = mark.trim().strip_suffix(['.', ')'])?;
                return Some(number.rsplit('.').next().and_then(|n| n.parse().ok()));
            }
            look.extend(&node.children);
        }
        None
    }

    // ----- Tables --------------------------------------------------------------------------

    /// A table of words, or `None` for one that lays a page out or holds more than words.
    fn table(&mut self, at: usize, around: &Around) -> Option<String> {
        let mut rows: Vec<Vec<String>> = Vec::new();
        let mut look: Vec<usize> = self.children(at).collect();
        look.reverse();
        while let Some(at) = look.pop() {
            match self.node(at).name() {
                "thead" | "tbody" | "tfoot" => {
                    let mut inside: Vec<usize> = self.children(at).collect();
                    inside.reverse();
                    look.extend(inside);
                }
                "tr" => {
                    let mut row = Vec::new();
                    let cells: Vec<usize> = self.children(at).collect();
                    for cell in cells {
                        let node = self.node(cell);
                        if !matches!(node.name(), "td" | "th") {
                            continue;
                        }
                        if self.has_large_block(cell) {
                            return None;
                        }
                        let across = node.attribute("colspan").parse().unwrap_or(1usize);
                        // The first row is a table's headings, which are bold already.
                        let bold = !rows.is_empty() && node.name() != "th";
                        row.push(self.line(cell, around, bold));
                        row.extend((1..across.min(50)).map(|_| String::new()));
                    }
                    if row.iter().any(|cell| !cell.is_empty()) {
                        rows.push(row);
                    }
                }
                _ => {}
            }
        }
        let across = rows.iter().map(Vec::len).max()?;
        if across < 2 || rows.len() < 2 {
            return None;
        }
        let line = |row: &[String]| {
            let cells = (0..across).map(|at| row.get(at).map_or("", String::as_str));
            format!("| {} |", cells.collect::<Vec<_>>().join(" | "))
        };
        let mut lines = vec![line(&rows[0]), format!("|{}", " --- |".repeat(across))];
        lines.extend(rows[1..].iter().map(|row| line(row)));
        Some(lines.join("\n"))
    }

    fn has_large_block(&self, at: usize) -> bool {
        let mut look: Vec<usize> = self.children(at).collect();
        while let Some(at) = look.pop() {
            let name = self.node(at).name();
            if is_block(name) && !matches!(name, "p" | "div") {
                return true;
            }
            look.extend(self.children(at));
        }
        false
    }

    // ----- Words ---------------------------------------------------------------------------

    fn inline(&mut self, at: usize, around: &Around, runs: &mut Vec<Run>) {
        let node = self.node(at);
        let run = |what: What, around: &Around| Run {
            what,
            marks: around.marks,
            link: around.link.clone(),
        };
        let name = match &node.kind {
            Kind::Text(words) => {
                runs.push(run(What::Words(words.clone()), around));
                return;
            }
            Kind::Element(name) => name.as_str(),
        };
        let mut around = around.with(node, &self.sheet);
        match name {
            "br" => return runs.push(run(What::Break, &around)),
            "img" => return runs.extend(self.picture(at).map(|what| run(what, &around))),
            "code" | "kbd" | "samp" | "tt" => {
                let words = self.plain(at);
                let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
                if !words.is_empty() {
                    runs.push(run(What::Code(words), &around));
                }
                return;
            }
            "sup" | "sub" => {
                let words = self.plain(at);
                let raised = in_small(words.trim(), name == "sup");
                runs.push(run(What::Words(raised.unwrap_or(words)), &around));
                return;
            }
            "math" => {
                let words = match self.maths(at) {
                    Some(maths) => What::Maths(maths),
                    None => What::Words(self.plain(at)),
                };
                return runs.push(run(words, &around));
            }
            _ if has_class(node, "katex") => {
                if let Some(maths) = self.maths(at) {
                    return runs.push(run(What::Maths(maths), &around));
                }
            }
            "a" if around.link.is_none() => around.link = address(node.attribute("href")),
            _ => {}
        }
        if name == "q" {
            runs.push(run(What::Words("“".to_owned()), &around));
        }
        let children: Vec<usize> = self.children(at).collect();
        for child in children {
            self.inline(child, &around, runs);
        }
        if name == "q" {
            runs.push(run(What::Words("”".to_owned()), &around));
        }
        if is_block(name) {
            runs.push(run(What::Break, &Around::default()));
        }
    }

    /// The formula a page has drawn, in the notation it was written in, which KaTeX and
    /// MathJax leave beside the drawing.
    fn maths(&self, at: usize) -> Option<String> {
        let mut look = vec![at];
        while let Some(at) = look.pop() {
            let node = self.node(at);
            if node.name() == "annotation" && node.attribute("encoding").contains("tex") {
                let written = self.plain(at);
                let written = written.split_whitespace().collect::<Vec<_>>().join(" ");
                return (!written.is_empty() && !written.contains('$')).then_some(written);
            }
            look.extend(&node.children);
        }
        None
    }

    fn picture(&mut self, at: usize) -> Option<What> {
        let node = self.node(at);
        let alt = node.attribute("alt").trim();
        // An emoji drawn as a picture is still an emoji.
        let is_emoji = !alt.is_empty()
            && alt.chars().count() <= 8
            && alt
                .chars()
                .all(|c| !c.is_ascii() && !c.is_alphanumeric() && !c.is_whitespace());
        if is_emoji {
            return Some(What::Words(alt.to_owned()));
        }
        // A picture of one dot is there to tell somebody that the page was read.
        let is_dot = ["width", "height"].iter().any(|side| {
            let side = node.attribute(side).trim_end_matches("px");
            side.parse::<f32>().is_ok_and(|side| side <= 2.)
        });
        let address = &in_full(node.attribute("src"));
        let is_data = address
            .get(..11)
            .is_some_and(|start| start.eq_ignore_ascii_case("data:image/"));
        let is_there = match is_data {
            true => held(address).is_some(),
            false => page::is_public(address),
        };
        if is_dot || !is_there {
            return None;
        }
        let written = if is_data {
            format!("pasted-picture-{}", self.pictures.len() + 1)
        } else {
            link::destination(address)
        };
        self.pictures.push(Picture {
            written: written.clone(),
            address: address.to_owned(),
        });
        let alt = alt.split_whitespace().collect::<Vec<_>>().join(" ");
        Some(What::Picture { alt, written })
    }
}

impl Around {
    /// What is around the words inside `node`.
    fn with(&self, node: &Node, sheet: &Sheet) -> Around {
        let mut around = self.clone();
        let marks = &mut around.marks;
        match node.name() {
            "" => return around,
            "b" | "strong" => marks.bold = true,
            "i" | "em" | "cite" | "dfn" | "var" => marks.italic = true,
            "s" | "strike" | "del" => marks.struck = true,
            "mark" => marks.marked = true,
            _ => {}
        }
        for (name, value) in looks(node, sheet) {
            match name.as_str() {
                "font-weight" => {
                    marks.bold = match value.as_str() {
                        "bold" | "bolder" => true,
                        weight => weight.parse::<f32>().is_ok_and(|weight| weight >= 600.),
                    }
                }
                "font-style" => marks.italic = matches!(value.as_str(), "italic" | "oblique"),
                "text-decoration" | "text-decoration-line" => {
                    marks.struck |= value.contains("line-through");
                }
                _ => {}
            }
        }
        around
    }
}

/// The styles written on a tag, in lower case.
fn styles(node: &Node) -> impl Iterator<Item = (String, String)> + '_ {
    said_in(node.attribute("style"))
}

fn said_in(styles: &str) -> impl Iterator<Item = (String, String)> + '_ {
    styles.split(';').filter_map(|style| {
        let (name, value) = style.split_once(':')?;
        Some((
            name.trim().to_ascii_lowercase(),
            value.trim().to_ascii_lowercase(),
        ))
    })
}

fn has_class(node: &Node, wanted: &str) -> bool {
    node.attribute("class")
        .split_whitespace()
        .any(|class| class == wanted)
}

/// What is not seen where it was copied, or does something and says nothing.
fn is_left_out(node: &Node) -> bool {
    const NEVER: [&str; 12] = [
        "head", "button", "select", "svg", "canvas", "video", "audio", "object", "map", "progress",
        "meter", "datalist",
    ];
    if node.name().is_empty() {
        return false;
    }
    let is_maths = node.name() == "annotation";
    NEVER.contains(&node.name())
        || is_maths
        || is_word_mark(node)
        || node.attribute("aria-hidden") == "true"
        || node.attributes.iter().any(|(name, _)| name == "hidden")
        || styles(node).any(|(name, value)| name == "display" && value.starts_with("none"))
}

/// The level of the list a paragraph of Word's is an item of.
fn word_item(node: &Node) -> Option<usize> {
    if node.name().is_empty() {
        return None;
    }
    let (_, list) = styles(node).find(|(name, _)| name == "mso-list")?;
    let level = list
        .split_whitespace()
        .find_map(|word| word.strip_prefix("level"))?;
    level.parse().ok().filter(|level| *level > 0)
}

/// The bullet or the number that Word writes at the start of an item, as text.
fn is_word_mark(node: &Node) -> bool {
    styles(node).any(|(name, value)| name == "mso-list" && value == "ignore")
}

/// Whether a block is code as an editor copies it: its spaces kept, in letters of one width.
fn is_code(node: &Node, sheet: &Sheet) -> bool {
    let mut kept = false;
    let mut even = false;
    for (name, value) in looks(node, sheet) {
        kept |= name == "white-space" && value.starts_with("pre");
        even |= name == "font-family" && is_of_one_width(&value);
    }
    kept && even && is_block(node.name())
}

/// Whether a font has letters of one width, by its name.
fn is_of_one_width(font: &str) -> bool {
    ["mono", "courier", "consolas", "menlo", "monaco"]
        .iter()
        .any(|face| font.contains(face))
}

/// The styles of a tag: what the page's style sheet says of its class, then its own.
fn looks<'n>(node: &'n Node, sheet: &'n Sheet) -> impl Iterator<Item = (String, String)> + use<'n> {
    let classes = node.attribute("class").split_whitespace();
    let named = classes
        .filter(|_| !sheet.is_empty())
        .flat_map(|class| [format!(".{class}"), format!("{}.{class}", node.name())])
        .filter_map(|name| sheet.get(&name))
        .flatten()
        .cloned();
    named.chain(styles(node))
}

/// The rules for one class in the page's style sheets, which is how macOS and Word say much
/// of what a tag does not. Any other rule is passed over.
fn sheet(html: &str) -> Sheet {
    let mut sheet = Sheet::new();
    let mut rest = html;
    while let Some(at) = page::find_ignoring_case(rest, "<style") {
        rest = &rest[at..];
        let Some(start) = rest.find('>') else { break };
        let end = page::find_ignoring_case(rest, "</style").unwrap_or(rest.len());
        let rules = rest.get(start + 1..end).unwrap_or_default();
        rest = &rest[end..];
        for rule in rules.split('}') {
            let Some((names, says)) = rule.split_once('{') else {
                continue;
            };
            let says: Vec<(String, String)> = said_in(says)
                .filter(|(name, _)| {
                    name.starts_with("font")
                        || name.starts_with("text-decoration")
                        || name == "white-space"
                })
                .collect();
            if says.is_empty() || sheet.len() > 5_000 {
                continue;
            }
            for name in names.split(',') {
                // What is before it can be a comment.
                let name = name.split_whitespace().next_back().unwrap_or_default();
                if name.matches('.').count() == 1 && !name.contains([':', '#', '>', '[', '*']) {
                    sheet
                        .entry(name.to_owned())
                        .or_default()
                        .extend(says.clone());
                }
            }
        }
    }
    sheet
}

/// Where a link goes, if it is somewhere that can be gone to from a note.
fn address(written: &str) -> Option<String> {
    let written = &in_full(written);
    let is_mail = written
        .get(..7)
        .is_some_and(|start| start.eq_ignore_ascii_case("mailto:"));
    let goes = is_mail || page::host(written).is_some();
    (goes && !written.chars().any(char::is_control)).then(|| written.to_owned())
}

/// An address that leaves out how it is asked for, `//example.com/a`, with that.
fn in_full(written: &str) -> String {
    let written = written.trim();
    match written.strip_prefix("//") {
        Some(rest) => format!("https://{rest}"),
        None => written.to_owned(),
    }
}

/// `words` in the small letters there are for a power or an index, if there is one for each.
fn in_small(words: &str, raised: bool) -> Option<String> {
    const PLAIN: &str = "0123456789+-=()";
    let small = if raised {
        "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾"
    } else {
        "₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎"
    };
    let is_number = words.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '+' | '-'));
    let letters = words.chars().map(|c| {
        small
            .chars()
            .nth(PLAIN.chars().position(|plain| plain == c)?)
    });
    is_number.then(|| letters.collect())?
}

/// Whether an item begins with a box that is a letter, as [`crate::copied`] writes a todo's,
/// and whether it is ticked. The letter is taken out.
fn drawn_box(item: &mut [Block]) -> Option<bool> {
    let first = item.first_mut().filter(|block| block.kind == Is::Words)?;
    let ticked = match first.text.chars().next()? {
        '☐' => false,
        '☑' | '☒' => true,
        _ => return None,
    };
    let rest = first.text.get('☐'.len_utf8()..)?.trim_start();
    first.text = rest.to_owned();
    Some(ticked)
}

fn joined(blocks: &[Block], between: &str) -> String {
    let texts: Vec<&str> = blocks.iter().map(|block| block.text.as_str()).collect();
    texts.join(between)
}

fn fenced(code: &str, language: &str) -> String {
    let runs = code.split(|c| c != '`').map(str::len);
    let fence = "`".repeat(runs.max().unwrap_or(0).max(2) + 1);
    format!("{fence}{language}\n{code}\n{fence}")
}

// ----- Runs of words as markdown -----------------------------------------------------------------

/// The runs with one space where there were any, those beside each other that are alike made
/// one, and a new paragraph where a line was left empty.
fn paragraphs(runs: Vec<Run>) -> Vec<Vec<Run>> {
    let mut all: Vec<Vec<Run>> = vec![Vec::new()];
    let mut space = false;
    let mut breaks = 0;
    for run in runs {
        let words = match &run.what {
            What::Break => {
                breaks += 1;
                space = false;
                continue;
            }
            What::Words(words) if words.trim().is_empty() => {
                space |= !words.is_empty();
                continue;
            }
            What::Words(words) => {
                space |= words.starts_with(char::is_whitespace);
                let one = words.split_whitespace().collect::<Vec<_>>().join(" ");
                What::Words(one)
            }
            other => other.clone(),
        };
        let ends = matches!(&run.what, What::Words(words) if words.ends_with(char::is_whitespace));
        if breaks > 1 && all.last().is_some_and(|last| !last.is_empty()) {
            all.push(Vec::new());
        }
        let is_break = breaks == 1;
        breaks = 0;
        let Some(last) = all.last_mut() else {
            continue;
        };
        if last.is_empty() {
            space = false;
        }
        let gap = |what: &str, last: &mut Vec<Run>| match last.last_mut() {
            Some(Run {
                what: What::Words(before),
                ..
            }) => before.push_str(what),
            // What a space or a break belongs to is no matter: it is put outside the marks.
            Some(_) => last.push(Run {
                what: What::Words(what.to_owned()),
                marks: Marks::default(),
                link: None,
            }),
            None => {}
        };
        if is_break {
            gap("\n", last);
        } else if space {
            gap(" ", last);
        }
        match (last.last_mut(), &words) {
            (
                Some(Run {
                    what: What::Words(before),
                    marks,
                    link,
                }),
                What::Words(more),
            ) if *marks == run.marks && *link == run.link => before.push_str(more),
            _ => last.push(Run { what: words, ..run }),
        }
        space = ends;
    }
    all.retain(|runs| !runs.is_empty());
    all
}

/// One paragraph as markdown. If its marks would not be read as they are meant, which can be
/// so where words run into one another, it is written without them.
fn written(runs: &[Run]) -> String {
    let mut text = String::new();
    write(runs, Marks::default(), false, None, &mut text);
    if runs.iter().all(|run| run.marks == Marks::default()) || says(&text) == plainly(runs) {
        return text;
    }
    let unmarked: Vec<Run> = runs
        .iter()
        .map(|run| Run {
            marks: Marks::default(),
            ..run.clone()
        })
        .collect();
    let mut text = String::new();
    write(&unmarked, Marks::default(), false, None, &mut text);
    text
}

/// The letters of the words in some markdown.
fn says(text: &str) -> String {
    let events = Parser::new_ext(text, links::options()).into_offset_iter();
    let events = marker::events(text, events);
    let mut said = String::new();
    for (event, _) in events {
        if let Event::Text(words) | Event::Code(words) | Event::InlineMath(words) = event {
            said.extend(words.chars().filter(|c| !c.is_whitespace()));
        }
    }
    said
}

fn plainly(runs: &[Run]) -> String {
    let mut said = String::new();
    for run in runs {
        if let What::Words(words) | What::Code(words) | What::Maths(words) = &run.what {
            said.extend(words.chars().filter(|c| !c.is_whitespace()));
        }
        if let What::Picture { alt, .. } = &run.what {
            said.extend(alt.chars().filter(|c| !c.is_whitespace()));
        }
    }
    said
}

/// The marks, in the order they are looked for.
const MARKS: [&str; 4] = ["**", "*", "~~", "=="];

impl Marks {
    fn has(self, mark: usize) -> bool {
        [self.bold, self.italic, self.struck, self.marked][mark]
    }

    fn and(mut self, mark: usize) -> Marks {
        match mark {
            0 => self.bold = true,
            1 => self.italic = true,
            2 => self.struck = true,
            _ => self.marked = true,
        }
        self
    }
}

/// Writes the runs, of which `done` and `linked` say what is round them already. `next` is
/// the letter that comes after them.
fn write(runs: &[Run], done: Marks, linked: bool, next: Option<char>, out: &mut String) {
    let mut at = 0;
    while let Some(run) = runs.get(at) {
        // What goes on for longest is outside the rest.
        let extent =
            |same: &dyn Fn(&Run) -> bool| runs[at..].iter().take_while(|run| same(run)).count();
        let link = run.link.as_ref().filter(|_| !linked);
        let mut widest = link.map(|link| (extent(&|run| run.link.as_ref() == Some(link)), 4));
        for mark in 0..MARKS.len() {
            if run.marks.has(mark) && !done.has(mark) {
                let long = extent(&|run| run.marks.has(mark));
                if widest.is_none_or(|(most, _)| long > most) {
                    widest = Some((long, mark));
                }
            }
        }
        let Some((long, what)) = widest else {
            match &run.what {
                What::Words(words) => out.push_str(&article::escaped(words)),
                What::Code(words) => out.push_str(&article::code_words(words)),
                What::Maths(words) => out.push_str(&format!("${words}$")),
                What::Picture { alt, written } => {
                    out.push_str(&format!("![{}]({written})", article::escaped(alt)));
                }
                What::Break => {}
            }
            at += 1;
            continue;
        };
        let inside = &runs[at..at + long];
        at += long;
        let after = runs.get(at).map_or(next, first_letter);
        let mut text = String::new();
        if let (4, Some(link)) = (what, link) {
            write(inside, done, true, None, &mut text);
            write_link(inside, &text, link, after, out);
        } else {
            write(inside, done.and(what), linked, after, &mut text);
            write_marked(&text, MARKS[what], after, out);
        }
    }
}

fn first_letter(run: &Run) -> Option<char> {
    match &run.what {
        What::Words(words) => words.chars().next(),
        What::Code(_) => Some('`'),
        What::Maths(_) => Some('$'),
        What::Picture { .. } => Some('!'),
        What::Break => Some('\n'),
    }
}

fn write_link(inside: &[Run], text: &str, link: &str, after: Option<char>, out: &mut String) {
    let words = text.trim();
    let (before, behind) = text.split_at(text.len() - text.trim_start().len());
    out.push_str(before);
    let is_picture = inside
        .iter()
        .any(|run| matches!(run.what, What::Picture { .. }));
    if words.is_empty() || is_picture {
        // A picture is not made a link: a click on it shows it.
        out.push_str(words);
    } else if let [
        Run {
            what: What::Words(said),
            ..
        },
    ] = inside
        && said.trim().trim_end_matches('/') == link.trim_end_matches('/')
    {
        // An address that is a link to itself is only written.
        let plain = |c: Option<char>| c.is_none_or(|c| c.is_whitespace());
        let ends_well = !said
            .trim()
            .ends_with(|c: char| c.is_ascii_punctuation() && c != '/');
        let is_alone = plain(out.chars().last()) && plain(after);
        match is_alone && ends_well && !link.starts_with("mailto:") {
            true => out.push_str(said.trim()),
            false => out.push_str(&format!("<{}>", said.trim())),
        }
    } else {
        // A link is one line, or its next could begin with what is taken for a mark.
        let words = words.replace('\n', " ");
        out.push_str(&format!("[{words}]({})", link::destination(link)));
    }
    out.push_str(&behind[words.len()..]);
}

/// `text` between marks. A space at either end stays outside them, and so does a full stop
/// or a bracket where the marks would not be read with it inside.
fn write_marked(text: &str, mark: &str, after: Option<char>, out: &mut String) {
    let is_word = |c: Option<char>| {
        c.is_some_and(|c| !c.is_whitespace() && !c.is_ascii_punctuation() && c.is_alphanumeric())
    };
    let trimmed = text.trim();
    let start = text.len() - text.trim_start().len();
    let (mut from, mut to) = (start, start + trimmed.len());
    if is_word(text[..from].chars().last().or(out.chars().last())) {
        while text[from..to].starts_with(|c: char| c.is_ascii_punctuation() && c != '`') {
            from += if text[from..to].starts_with('\\') {
                2
            } else {
                1
            };
        }
    }
    if is_word(text[to..].chars().next().or(after)) {
        while from < to && text[from..to].ends_with(|c: char| c.is_ascii_punctuation() && c != '`')
        {
            to -= 1;
            if text[from..to].ends_with('\\') {
                to -= 1;
            }
        }
    }
    let words = text.get(from..to).unwrap_or_default();
    let can_be = !words.trim().is_empty()
        && (mark != "=="
            || marker::holds(
                text[..from].chars().last().or(out.chars().last()),
                words,
                text[to..].chars().next().or(after),
            ));
    if !can_be {
        out.push_str(text);
        return;
    }
    // Two marks of the same kind side by side would be read as one longer one.
    let mark =
        if mark == "*" && (out.ends_with('*') || words.starts_with('*') && !words.ends_with('*')) {
            "_"
        } else {
            mark
        };
    out.push_str(&text[..from]);
    out.push_str(mark);
    out.push_str(words);
    out.push_str(mark);
    out.push_str(&text[to..]);
}

/// A paragraph's lines, with nothing at the start of one that would make a list of it.
fn lines(text: &str) -> String {
    let lines = text
        .split('\n')
        .map(str::trim)
        .filter(|line| !line.is_empty());
    lines
        .map(article::not_a_mark)
        .collect::<Vec<_>>()
        .join("\n")
}

// ----- Fewer backslashes ---------------------------------------------------------------------------

/// How a block of markdown is read, by both of the parsers the app has, and the tags in it.
fn reads(text: &str) -> (Vec<Event<'static>>, Vec<String>, usize) {
    let events = Parser::new_ext(text, links::options()).into_offset_iter();
    let events = marker::events(text, events).into_iter();
    let events = TextMergeWithOffset::new(events)
        .map(|(event, _)| event.into_static())
        .collect();
    let mut seen = Vec::new();
    if let Some(root) = reading::parse(text) {
        see(&root, &mut seen);
    }
    (events, seen, tags::find(text).len())
}

fn see(node: &mdast::Node, seen: &mut Vec<String>) {
    use mdast::Node;
    seen.push(match node {
        Node::Text(text) => format!("text {}", text.value),
        Node::InlineCode(code) => format!("code {}", code.value),
        Node::InlineMath(maths) => format!("maths {}", maths.value),
        Node::Math(maths) => format!("maths-block {}", maths.value),
        Node::Code(code) => format!("code-block {}", code.value),
        Node::Html(html) => format!("html {}", html.value),
        Node::Link(link) => format!("link {}", link.url),
        Node::Image(image) => format!("image {}", image.url),
        other => format!("{:?}", std::mem::discriminant(other)),
    });
    for child in node.children().into_iter().flatten() {
        see(child, seen);
    }
    seen.push("end".to_owned());
}

/// `text` without the backslashes that make no difference to how it is read. `left` is how
/// much may still be parsed to find out.
fn lighter(text: &str, left: &mut usize) -> String {
    let marks = |text: &str| -> Vec<(usize, char)> {
        let mut found = Vec::new();
        let mut letters = text.char_indices().peekable();
        while let Some((at, letter)) = letters.next() {
            if letter == '\\'
                && let Some((_, next)) = letters.next_if(|(_, next)| next.is_ascii_punctuation())
            {
                found.push((at, next));
            }
        }
        found
    };
    let without = |text: &str, places: &[usize]| {
        let mut out = String::with_capacity(text.len());
        let mut from = 0;
        for at in places {
            out.push_str(&text[from..*at]);
            from = at + 1;
        }
        out.push_str(&text[from..]);
        out
    };
    let found = marks(text);
    if found.is_empty() || *left < text.len() * 2 {
        return text.to_owned();
    }
    let wanted = reads(text);
    let mut same = |try_out: &str| {
        let cost = try_out.len().max(1);
        if *left < cost {
            return false;
        }
        *left -= cost;
        reads(try_out) == wanted
    };
    // All of them, then all of one kind, and then one at a time.
    let all: Vec<usize> = found.iter().map(|(at, _)| *at).collect();
    let bare = without(text, &all);
    if same(&bare) {
        return bare;
    }
    let mut text = text.to_owned();
    let mut kinds: Vec<char> = found.iter().map(|(_, mark)| *mark).collect();
    kinds.sort_unstable();
    kinds.dedup();
    let mut needed = Vec::new();
    for kind in kinds {
        let of_kind = marks(&text).into_iter().filter(|(_, mark)| *mark == kind);
        let places: Vec<usize> = of_kind.map(|(at, _)| at).collect();
        let bare = without(&text, &places);
        if same(&bare) {
            text = bare;
        } else {
            needed.push(kind);
        }
    }
    let mut at = 0;
    while let Some((place, _)) = marks(&text)
        .into_iter()
        .find(|(place, mark)| *place >= at && needed.contains(mark))
    {
        let bare = without(&text, &[place]);
        if same(&bare) {
            text = bare;
            at = place + 1;
        } else {
            at = place + 2;
        }
    }
    text
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::images::tests::PNG;

    fn text(html: &str) -> String {
        markdown(html).map(|pasted| pasted.text).unwrap_or_default()
    }

    #[test]
    fn a_page_in_a_browser() {
        // Safari and Chrome put the page's own style on everything.
        let html = r##"<meta charset='utf-8'><h2 style="color: rgb(31, 35, 40); font-weight: 600; font-style: normal;">Set it up</h2><p style="font-size: 16px; font-weight: 400;">Install <strong style="font-weight: 600;">two</strong> things, <em>slowly</em>, from <a href="https://example.com/get?a=1&amp;b=2">the site</a>.</p><ul><li>One</li><li>Two<ol start="3"><li>Three</li><li>Four</li></ol></li></ul><hr><blockquote><p>Said.</p><p>Again.</p></blockquote><p>Last</p>"##;
        assert_eq!(
            text(html),
            "## Set it up\n\nInstall **two** things, *slowly*, from [the site](https://example.com/get?a=1&b=2).\n\n- One\n- Two\n  3. Three\n  4. Four\n\n***\n\n> Said.\n>\n> Again.\n\nLast"
        );
    }

    #[test]
    fn a_few_words_from_the_middle_of_a_line() {
        assert_eq!(
            text("<meta charset='utf-8'><span style=\"color: red\">some words</span>"),
            "some words"
        );
        assert_eq!(text("<b>bold</b> and plain"), "**bold** and plain");
        assert_eq!(text("one<b> two </b>three"), "one **two** three");
        assert_eq!(text("<p>one<br>two</p>"), "one\ntwo");
        assert_eq!(text("<p>one<br><br>two</p>"), "one\n\ntwo");
        assert_eq!(text("  <p>  </p> \n"), "");
        assert_eq!(markdown(""), None);
    }

    #[test]
    fn marks_that_touch_words() {
        assert_eq!(text("un<b>believ</b>able"), "un**believ**able");
        assert_eq!(text("<b>Note:</b>this"), "**Note**:this");
        assert_eq!(text("<b><i>both</i></b>"), "***both***");
        assert_eq!(text("<i>one <b>two</b></i> three"), "*one **two*** three");
        assert_eq!(
            text("<del>gone</del> <mark>seen</mark>"),
            "~~gone~~ ==seen=="
        );
        // However it is marked, the words are all there.
        for html in [
            "a<b>(b)</b>c",
            "<b>a</b><i>b</i>",
            "<i>a</i><b>b</b><i>c</i>",
            "<b>a <i>b</i></b><i> c</i>",
            "x<i>y</i><b>z</b>",
            "<s>a</s><b>b</b>",
            "<b>*a*</b>",
        ] {
            let said = says(&text(html));
            let wanted: String = Tree::parse(html)
                .0
                .iter()
                .filter_map(|node| match &node.kind {
                    Kind::Text(words) => Some(words.replace(' ', "")),
                    Kind::Element(_) => None,
                })
                .collect();
            assert_eq!(said, wanted, "{html} gave {}", text(html));
        }
    }

    #[test]
    fn google_docs() {
        // Everything is in a `<b>` that is not bold, and a list in a list is beside its item.
        let html = r##"<meta charset='utf-8'><b style="font-weight:normal;" id="docs-internal-guid-1"><h1 dir="ltr" style="line-height:1.38;"><span style="font-size:20pt;font-weight:400;">Title</span></h1><p dir="ltr"><span style="font-weight:400;font-style:normal;">Plain, </span><span style="font-weight:700;">bold</span><span style="font-weight:400;"> and </span><span style="font-style:italic;">italic</span><span style="text-decoration:line-through;"> gone</span></p><br><ul><li dir="ltr" aria-level="1"><p dir="ltr" role="presentation"><span>One</span></p></li><ul><li dir="ltr" aria-level="2"><p><span>Inside</span></p></li></ul><li><p><span>Two</span></p></li></ul></b><br class="Apple-interchange-newline">"##;
        assert_eq!(
            text(html),
            "# Title\n\nPlain, **bold** and *italic* ~~gone~~\n\n- One\n  - Inside\n- Two"
        );
    }

    #[test]
    fn word() {
        let html = r##"<html xmlns:o="urn:schemas-microsoft-com:office:office"><head><meta name=Generator content="Microsoft Word 15"><style><!-- p.MsoNormal {margin:0cm;} --></style></head><body lang=EN-GB><!--StartFragment--><h1>Report<o:p></o:p></h1><p class=MsoNormal>Some <b>bold</b> text.<o:p></o:p></p><p class=MsoListParagraphCxSpFirst style='text-indent:-18.0pt;mso-list:l0 level1 lfo1'><![if !supportLists]><span style='font-family:Symbol'><span style='mso-list:Ignore'>·<span style='font:7.0pt "Times New Roman"'>&nbsp;&nbsp; </span></span></span><![endif]>First<o:p></o:p></p><p class=MsoListParagraphCxSpMiddle style='mso-list:l0 level2 lfo1'><span style='mso-list:Ignore'>o<span>&nbsp;</span></span>Deeper</p><p class=MsoListParagraphCxSpLast style='mso-list:l0 level1 lfo1'><span style='mso-list:Ignore'>·<span>&nbsp;</span></span>Second</p><p class=MsoNormal>Then</p><p class=MsoListParagraph style='mso-list:l1 level1 lfo2'><span style='mso-list:Ignore'>1.<span>&nbsp;</span></span>Number</p><p class=MsoListParagraph style='mso-list:l1 level1 lfo2'><span style='mso-list:Ignore'>2.<span>&nbsp;</span></span>Another</p><!--EndFragment--></body></html>"##;
        assert_eq!(
            text(html),
            "# Report\n\nSome **bold** text.\n\n- First\n  - Deeper\n- Second\n\nThen\n\n1. Number\n2. Another"
        );
    }

    #[test]
    fn rich_text_as_macos_writes_it() {
        let html = "<html><head><style type=\"text/css\">\n p.p1 {margin: 0.0px; font: 12.0px Helvetica}\n p.p4 {font: 12.0px Menlo; -webkit-text-stroke: #000000}\n p.p5 {font: 12.0px Menlo; min-height: 14.0px}\n span.s2 {text-decoration: line-through ; font-kerning: none}\n li.li3 {font: 12.0px Helvetica}\n</style></head><body>\n<p class=\"p1\">Some <b>bold</b>, <span class=\"s2\">gone</span></p>\n<ul class=\"ul1\">\n  <li class=\"li3\">Two</li>\n  <ul class=\"ul2\">\n    <li class=\"li3\">Inside</li>\n  </ul>\n</ul>\n<p class=\"p4\">if a {</p>\n<p class=\"p4\"><span class=\"Apple-converted-space\">\u{a0}\u{a0} </span>b()<br>\n\u{a0} c()</p>\n<p class=\"p5\"><br></p>\n<p class=\"p4\">}</p>\n<p class=\"p1\">End</p>\n</body></html>";
        assert_eq!(
            text(html),
            "Some **bold**, ~~gone~~\n\n- Two\n  - Inside\n\n```\nif a {\n   b()\n  c()\n\n}\n```\n\nEnd"
        );
    }

    #[test]
    fn code_from_a_page_and_from_an_editor() {
        let html = r##"<div class="highlight highlight-source-rust"><pre>fn main() {
    println!(<span class="pl-s">"hi"</span>);
}
</pre></div><p>Run <code>cargo run</code>.</p>"##;
        assert_eq!(
            text(html),
            "```rust\nfn main() {\n    println!(\"hi\");\n}\n```\n\nRun `cargo run`."
        );
        let code = r##"<meta charset='utf-8'><div style="color: #ccc;font-family: Menlo, Monaco, 'Courier New', monospace;font-weight: normal;white-space: pre;"><div><span>let a = 1;</span></div><div><span>  let b = 2;</span></div></div>"##;
        assert_eq!(text(code), "```\nlet a = 1;\n  let b = 2;\n```");
        // A block the app draws in its own way is not made by a page.
        let html = r#"<pre><code class="language-russmd-fields">a: b</code></pre>"#;
        assert_eq!(text(html), "```\na: b\n```");
        assert_eq!(
            text(r#"<pre class="brush: css notranslate"><code>a {}</code></pre>"#),
            "```css\na {}\n```"
        );
        assert_eq!(text("<pre>a ``` b</pre>"), "````\na ``` b\n````");
    }

    #[test]
    fn tables() {
        let html = "<table><thead><tr><th>Name</th><th>Cost</th></tr></thead><tbody><tr><td><p>A | B</p></td><td><b>3</b></td></tr><tr><td colspan=2>All</td></tr></tbody></table>";
        assert_eq!(
            text(html),
            "| Name | Cost |\n| --- | --- |\n| A \\| B | **3** |\n| All |  |"
        );
        // One that lays out a page is what is in it.
        assert_eq!(
            text("<table><tr><td><h2>Side</h2></td><td><p>Text</p></td></tr></table>"),
            "## Side\n\nText"
        );
    }

    #[test]
    fn todos() {
        let html = r#"<ul class="contains-task-list"><li class="task-list-item"><input type="checkbox" class="task-list-item-checkbox" checked> Done</li><li><input type="checkbox"> Not done</li></ul>"#;
        assert_eq!(text(html), "- [x] Done\n- [ ] Not done");
    }

    #[test]
    fn links_go_only_to_the_web_and_to_mail() {
        assert_eq!(text(r#"<a href="javascript:alert(1)">x</a>"#), "x");
        assert_eq!(text(r#"<a href="file:///etc/passwd">x</a>"#), "x");
        assert_eq!(text(r##"<a href="#part">x</a>"##), "x");
        assert_eq!(
            text(r#"<a href="mailto:a@example.com">Write</a>"#),
            "[Write](mailto:a@example.com)"
        );
        assert_eq!(
            text(r#"See <a href="https://example.com/">https://example.com/</a>"#),
            "See https://example.com/"
        );
        assert_eq!(
            text(r#"<a href="//example.com/a">one<br># two</a>"#),
            "[one # two](https://example.com/a)"
        );
        assert_eq!(
            text(r#"<a href="https://example.com/a_(b)">a [b]</a>"#),
            "[a [b]](https://example.com/a_(b))"
        );
    }

    #[test]
    fn words_stay_words() {
        for words in [
            "# not a heading",
            "- not a list",
            "1. not a number",
            "> not a quotation",
            "a #tag and [[a note]]",
            "*stars* and _lines_ and `ticks`",
            "==not marked==",
            "&lt;b&gt;not bold&lt;/b&gt;",
            "$x$ is not maths",
            "![not](a-picture.png)",
        ] {
            let pasted = text(&format!("<p>{words}</p>"));
            let (events, _, tags) = reads(&pasted);
            let is_plain = events.iter().all(|event| {
                matches!(
                    event,
                    Event::Text(_)
                        | Event::Start(pulldown_cmark::Tag::Paragraph)
                        | Event::End(pulldown_cmark::TagEnd::Paragraph)
                )
            });
            assert!(is_plain, "{words} became {pasted}: {events:?}");
            assert_eq!(tags, 0, "{pasted}");
        }
    }

    #[test]
    fn a_backslash_that_does_nothing_is_not_written() {
        assert_eq!(
            text("<p>snake_case, 2 * 3 = 6 (a [b] c) - and C# too!</p>"),
            "snake_case, 2 * 3 = 6 (a [b] c) - and C# too!"
        );
    }

    #[test]
    fn pictures() {
        let one = crate::export::base64(PNG);
        let html = r#"<p>Look <img src="https://example.com/a b.png" alt="A  cat"> here</p><img src="data:image/png;base64,AAAA"><img src="https://example.com/dot.gif" width="1" height="1"><img src="file:///tmp/a.png"><img src="http://192.168.1.1/a.png"><img alt="🎉" src="https://example.com/e.png">"#;
        let html = html.replace("AAAA", &one) + "<img src='data:image/png;base64,AAAA'>";
        let mut pasted = markdown(&html).unwrap();
        assert_eq!(pasted.pictures.len(), 2);
        assert!(pasted.holds_pictures());
        assert!(
            pasted
                .text
                .contains(&format!("![A cat]({})", pasted.pictures[0].written))
        );
        assert!(
            pasted.text.contains("](pasted-picture-2)"),
            "{}",
            pasted.text
        );
        assert!(pasted.text.contains('🎉'));
        assert!(!pasted.text.contains("file:"));
        let saved: Saved = pasted
            .pictures
            .iter()
            .zip(["assets/a.png", "assets/b.png"])
            .map(|(picture, now)| (picture.written.clone(), now.into()))
            .collect();
        let whole = &pasted.text;
        let change = swap(whole, Path::new("Work/a.md"), 0, &saved).unwrap();
        let mut after = whole.clone();
        after.replace_range(change.range.clone(), &change.with);
        assert!(after.contains("![A cat](../assets/a.png)"), "{after}");
        assert!(after.contains("](../assets/b.png)"), "{after}");
        // The caret stays with the words it is beside.
        assert_eq!(change.moved(0), 0);
        for words in ["here", "🎉"] {
            let (was, now) = (whole.find(words).unwrap(), after.find(words).unwrap());
            assert_eq!(change.moved(was), now, "{words}");
        }
        assert_eq!(swap("gone", Path::new("a.md"), 0, &saved), None);
        // One that came with the text is saved before the text goes in.
        let folder = tempfile::tempdir().unwrap();
        let date = Date::new(2026, 12, 31).unwrap();
        let mut without = pasted.clone();
        pasted.keep_held(|picture| {
            let added = picture.save(folder.path(), date, "now").unwrap();
            assert_eq!(std::fs::read(folder.path().join(&added.rel)).unwrap(), PNG);
            Some(images::address(Path::new("a.md"), &added.rel))
        });
        assert!(
            pasted.text.contains("](assets/2026/12/now.png)"),
            "{}",
            pasted.text
        );
        assert_eq!(pasted.pictures.len(), 1);
        // In a file, for a note that is closed by then.
        std::fs::write(folder.path().join("a.md"), &pasted.text).unwrap();
        let there = vec![(pasted.pictures[0].written.clone(), "assets/c.png".into())];
        assert!(swap_in_file(folder.path(), Path::new("a.md"), 0, &there).unwrap());
        assert!(!swap_in_file(folder.path(), Path::new("a.md"), 0, &there).unwrap());
        let now = std::fs::read_to_string(folder.path().join("a.md")).unwrap();
        assert!(now.contains("![A cat](assets/c.png)"), "{now}");
        without.keep_held(|_| None);
        assert!(!without.text.contains("pasted-picture"), "{}", without.text);
    }

    #[test]
    fn maths_and_small_numbers() {
        let html = r#"<p>So <span class="katex"><span class="katex-mathml"><math><semantics><mrow><mi>x</mi></mrow><annotation encoding="application/x-tex">x^2</annotation></semantics></math></span><span class="katex-html" aria-hidden="true">x2</span></span> is 10<sup>2</sup> of H<sub>2</sub>O</p>"#;
        assert_eq!(text(html), "So $x^2$ is 10² of H₂O");
    }

    #[test]
    fn what_is_not_seen_is_left_out() {
        assert_eq!(
            text("<p>a<span style='display:none'>b</span><script>c</script><button>d</button></p>"),
            "a"
        );
    }

    #[test]
    fn deep_and_broken_html_is_read() {
        let deep = format!("{}x{}", "<ul><li>".repeat(400), "</li></ul>".repeat(400));
        assert!(text(&deep).contains('x'));
        let spans = format!("{}x", "<span>".repeat(20_000));
        assert_eq!(text(&spans), "x");
        assert_eq!(text("<p>one<p>two</b></i>"), "one\n\ntwo");
        assert_eq!(text("<table><tr><td>a"), "a");
    }

    fn put(note: &str, html: &str) -> Option<String> {
        let at = note.find('|').unwrap();
        let end = note.rfind('|').unwrap();
        let (text, selection) = if at == end {
            (note.replacen('|', "", 1), at..at)
        } else {
            (note.replace('|', ""), at..end - 1)
        };
        let literal = crate::markdown::scan(&text).literal_lines();
        let change = change(&text, selection, &markdown(html).unwrap(), &literal)?;
        let mut after = text;
        after.replace_range(change.range.clone(), &change.with);
        after.insert(change.select.start, '|');
        Some(after)
    }

    #[test]
    fn put_in_a_note() {
        let list = "<ul><li>a</li><li>b</li></ul>";
        let words = "<b>a</b> b";
        assert_eq!(put("one | two", words).unwrap(), "one **a** b| two");
        assert_eq!(put("one |x| two", words).unwrap(), "one **a** b| two");
        assert_eq!(put("|", list).unwrap(), "- a\n- b|");
        assert_eq!(put("one|", list).unwrap(), "one\n\n- a\n- b|");
        assert_eq!(put("one |two", list).unwrap(), "one\n\n- a\n- b|\n\ntwo");
        assert_eq!(put("one\n|\ntwo", list).unwrap(), "one\n\n- a\n- b|\n\ntwo");
        assert_eq!(
            put("one\n\n|\n\ntwo", list).unwrap(),
            "one\n\n- a\n- b|\n\ntwo"
        );
        assert_eq!(put("- |", list).unwrap(), "- a\n- b|");
        assert_eq!(put("- x\n  - |", list).unwrap(), "- x\n  - a\n  - b|");
        assert_eq!(put("- |", words).unwrap(), "- **a** b|");
        assert_eq!(put("> |", "<p>a</p><p>b</p>").unwrap(), "> a\n>\n> b|");
        assert_eq!(put("- x|", "<p>a</p><p>b</p>").unwrap(), "- xa\n\n  b|");
        assert_eq!(put("- [ ] |", words).unwrap(), "- [ ] **a** b|");
    }

    #[test]
    fn not_put_in_code_or_a_table() {
        assert_eq!(put("```\n|\n```", "<b>a</b>"), None);
        assert_eq!(put("---\na: |\n---\n", "<b>a</b>"), None);
        let note = "| a | b |\n| --- | --- |\n| c | d |\n";
        let pasted = markdown("<b>a</b>").unwrap();
        assert_eq!(change(note, 30..30, &pasted, &[]), None);
    }

    #[test]
    fn a_long_page_takes_no_time() {
        let part = "<h2>A # title</h2><p>Some <b>bold</b> * words_and [more] of <a href='https://example.com/x'>them</a>.</p><ul><li>a_b</li><li>c*d</li></ul>";
        let html = part.repeat(4_000);
        let started = std::time::Instant::now();
        let pasted = markdown(&html).unwrap();
        assert!(pasted.text.len() > 100_000);
        assert!(started.elapsed().as_secs() < 20, "{:?}", started.elapsed());
        eprintln!("{} bytes in {:?}", html.len(), started.elapsed());
    }
}

//! From an exported page to the text of a Word document.
//!
//! The page is this app's own, so its elements and classes are known: `export` says what
//! each one is. HTML that was written in the note is in it too, though only the tags that
//! `export` keeps, so anything that is not known here is gone through for the text in it.

use std::collections::HashMap;
use std::fmt::Write as _;

use super::package::{BULLETS, Contents, LEVELS, Media, Numbered, Relations, STEP, escape};
use super::{Drawer, Palette, hex};
use crate::article::{Kind as Is, Tree, is_block};
use crate::callout::Callout;
use crate::colour::Rgb;
use crate::images::Kind;
use crate::theme::{Appearance, Contrast};
use crate::{lang, pasted, picture};

/// The measure drawings are in: English Metric Units, to a twentieth of a point and to a
/// pixel of a web page, of which there are 96 to the inch.
const EMU_PER_TWIP: i64 = 635;
const EMU_PER_PIXEL: f64 = 9525.;

/// How far a quotation is set in, and what its style has already.
const QUOTE: i32 = 300;
/// The same for a block of code, whose outline stands outside its text.
const CODE: i32 = 170;
/// Four letters of code, which is how wide a tab is in the read view.
const TAB: i32 = 433;
/// What is clear at the sides of a cell in a table, and in a box.
const CELL: i32 = 140;
const BOX: i32 = 220;
/// How wide the card of a file is, and the most that its picture is high: 440 and 268 pixels,
/// as in the page.
const CARD: i32 = 6600;
const CARD_PICTURE: i32 = 4020;
/// The most columns that Word has in a table.
const COLUMNS: usize = 63;
/// The longest address Word takes, and the longest note on a link.
const ADDRESS: usize = 2000;
const TOOLTIP: usize = 250;

/// How many times its size a diagram is painted, and a formula, whose drawing is larger than
/// it is shown. The side that no picture of a drawing is longer than, in pixels.
const DIAGRAM: f32 = 3.;
const FORMULA: f32 = 2.;
const LONGEST: u32 = 4000;

/// A line with nothing in it, where Word has to have a paragraph.
const LINE: &str = "<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"200\" \
     w:lineRule=\"exact\"/></w:pPr></w:p>";

/// How many of each could not go in after all.
#[derive(Default)]
pub(super) struct Lost {
    pub(super) images: usize,
    pub(super) formulas: usize,
}

pub(super) fn contents(
    html: &str,
    palette: &Palette,
    drawer: &dyn Drawer,
    (width, height): (i32, i32),
) -> (Contents, Lost) {
    let main = html
        .split_once("<main>")
        .and_then(|(_, rest)| rest.rsplit_once("</main>"))
        .map_or(html, |(main, _)| main);
    let (text, drawings) = without_drawings(main);
    let tree = Tree::parse_up_to(&text, usize::MAX);
    let mut walk = Walk::new(&tree, drawings, palette, drawer, height);
    let flow = Flow::new(width);
    walk.blocks(&tree.0[0].children, &flow);
    // Word has a paragraph after the last table, and so has a document.
    walk.end_box();
    let body = std::mem::take(&mut walk.out);
    walk.in_notes = true;
    let mut at = 0;
    // One footnote cannot have another in Word, so the list does not grow here.
    while let Some(&(id, note)) = walk.notes.get(at) {
        walk.note(id, note, &flow);
        at += 1;
    }
    let contents = Contents {
        body,
        notes: walk.out,
        relations: walk.relations,
        note_relations: walk.note_relations,
        media: walk.media,
        numbered: walk.numbered,
    };
    (contents, walk.lost)
}

/// The page with each drawing in it taken out, and those drawings. One is not HTML, and is
/// painted from just what was written. `<svg` is nothing else in a page: a `<` in its text is
/// written `&lt;`.
pub(super) fn without_drawings(html: &str) -> (String, Vec<&str>) {
    let mut out = String::with_capacity(html.len());
    let mut drawings = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find("<svg") {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        // One drawing can hold another.
        let (mut depth, mut end) = (0usize, 0);
        while let Some(next) = rest[end..].find("<svg").map(|at| end + at) {
            match rest[end..].find("</svg>").map(|at| end + at) {
                Some(close) if close < next => {
                    depth = depth.saturating_sub(1);
                    end = close + "</svg>".len();
                    if depth == 0 {
                        break;
                    }
                }
                _ => {
                    depth += 1;
                    end = next + "<svg".len();
                }
            }
        }
        while depth > 0 {
            match rest[end..].find("</svg>") {
                Some(close) => {
                    depth -= 1;
                    end += close + "</svg>".len();
                }
                None => {
                    depth = 0;
                    end = rest.len();
                }
            }
        }
        let _ = write!(out, "<img drawing=\"{}\">", drawings.len());
        drawings.push(&rest[..end]);
        rest = &rest[end..];
    }
    out.push_str(rest);
    (out, drawings)
}

/// What marks some text.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Format {
    bold: bool,
    italic: bool,
    strike: bool,
    underline: bool,
    highlight: bool,
    code: bool,
    key: bool,
    small: bool,
    raised: Option<bool>,
    colour: Option<Rgb>,
    link: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Align {
    Left,
    Centre,
    Right,
}

/// Where in the document something is written.
#[derive(Clone, Copy)]
struct Flow {
    /// Between the margins, or the sides of a cell.
    width: i32,
    /// How far in from the left it begins, for all that is around it.
    indent: i32,
    /// The style of a paragraph, and the size of its text in half points.
    style: &'static str,
    size: i32,
    align: Align,
    /// How many lists it is in.
    lists: usize,
    /// Whether the items of the list have space between them.
    is_loose: bool,
    /// Whether it stays on the page of what follows it.
    keep: bool,
    /// The most a picture is high here, if that is less than a page.
    picture: i32,
    format: Format,
}

impl Flow {
    fn new(width: i32) -> Flow {
        Flow {
            width,
            indent: 0,
            style: "Normal",
            size: 22,
            align: Align::Left,
            lists: 0,
            is_loose: false,
            keep: false,
            picture: i32::MAX,
            format: Format::default(),
        }
    }

    fn inside(self, width: i32) -> Flow {
        Flow {
            format: self.format,
            align: self.align,
            ..Flow::new(width)
        }
    }

    /// How far in the style has it already.
    fn of_style(&self) -> i32 {
        match self.style {
            "Quote" => QUOTE,
            _ => 0,
        }
    }
}

/// What the next paragraph begins with.
enum Marker {
    /// The mark or the number of an item: which list, and how deep.
    Item(usize, usize),
    /// The box of a todo.
    Task(bool),
    /// The number of a footnote, as Word counts it or as text.
    Note,
    Number(String),
}

/// A paragraph as it is being written.
#[derive(Default)]
struct Paragraph {
    out: String,
    /// Text that is waiting, for more that has the same marks.
    run: Option<(Format, String)>,
    /// A space that is waiting, since none is written at the end of a line.
    space: Option<Format>,
    /// Whether anything has been written on its line.
    begun: bool,
    link: Option<usize>,
}

impl Paragraph {
    fn is_empty(&self) -> bool {
        self.out.is_empty() && self.run.is_none()
    }
}

struct Link {
    /// Where it goes, as `<w:hyperlink` has it.
    to: String,
}

struct Walk<'a> {
    tree: &'a Tree,
    /// Whether each node has a block somewhere in it.
    holds_block: Vec<bool>,
    drawings: Vec<&'a str>,
    palette: &'a Palette,
    drawer: &'a dyn Drawer,
    /// The most a picture is high.
    height: i32,
    out: String,
    marker: Option<Marker>,
    in_notes: bool,
    relations: Relations,
    note_relations: Relations,
    links: Vec<Link>,
    media: Vec<Media>,
    /// The pictures that are in the file, by the node they came from or what they were.
    known: HashMap<&'a str, Option<(usize, u32, u32)>>,
    numbered: Vec<Numbered>,
    /// The headings that something links to, by their id: the name of each in Word.
    bookmarks: HashMap<&'a str, String>,
    /// The footnotes, by the id the page gives them, and how often each is referred to.
    footnotes: HashMap<&'a str, (usize, usize)>,
    /// Those that have been referred to, in order, as Word counts them: the number, and
    /// the node of its text.
    notes: Vec<(usize, usize)>,
    numbers: HashMap<&'a str, usize>,
    /// The last number given to a picture or a bookmark. Each has one of its own.
    last: usize,
    lost: Lost,
}

impl<'a> Walk<'a> {
    fn new(
        tree: &'a Tree,
        drawings: Vec<&'a str>,
        palette: &'a Palette,
        drawer: &'a dyn Drawer,
        height: i32,
    ) -> Walk<'a> {
        let nodes = &tree.0;
        // What is in a node comes after it.
        let mut holds_block = vec![false; nodes.len()];
        for at in (1..nodes.len()).rev() {
            if holds_block[at] || is_block(nodes[at].name()) {
                holds_block[nodes[at].parent] = true;
            }
        }
        let mut footnotes = HashMap::new();
        let mut bookmarks = HashMap::new();
        for (at, node) in nodes.iter().enumerate() {
            if node.attribute("class") == "note" && !node.attribute("id").is_empty() {
                footnotes.insert(node.attribute("id"), (at, 0));
            }
        }
        for (at, node) in nodes.iter().enumerate() {
            let Some(to) = node.attribute("href").strip_prefix('#') else {
                continue;
            };
            if nodes[node.parent].attribute("class") == "fn" {
                if let Some((_, times)) = footnotes.get_mut(to) {
                    *times += 1;
                }
            } else {
                let name = format!("_Heading{}", at);
                bookmarks.entry(to).or_insert(name);
            }
        }
        // A link to a heading that is not there goes nowhere.
        let there: Vec<&str> = nodes
            .iter()
            .filter(|node| heading(node.name()).is_some())
            .map(|node| node.attribute("id"))
            .collect();
        let there: std::collections::HashSet<&str> = there.into_iter().collect();
        bookmarks.retain(|id, _| there.contains(id));
        Walk {
            tree,
            holds_block,
            drawings,
            palette,
            drawer,
            height,
            out: String::new(),
            marker: None,
            in_notes: false,
            relations: Relations::of_the_note(),
            note_relations: Relations::default(),
            links: Vec::new(),
            media: Vec::new(),
            known: HashMap::new(),
            numbered: Vec::new(),
            bookmarks,
            footnotes,
            notes: Vec::new(),
            numbers: HashMap::new(),
            last: 0,
            lost: Lost::default(),
        }
    }

    fn name(&self, at: usize) -> &'a str {
        self.tree.0[at].name()
    }

    fn attribute(&self, at: usize, name: &str) -> &'a str {
        self.tree.0[at].attribute(name)
    }

    fn children(&self, at: usize) -> &'a [usize] {
        &self.tree.0[at].children
    }

    fn has_class(&self, at: usize, wanted: &str) -> bool {
        let class = self.attribute(at, "class");
        class.split_ascii_whitespace().any(|is| is == wanted)
    }

    /// All the text in a node, as it is.
    fn text(&self, at: usize) -> String {
        let mut out = String::new();
        self.add_text(at, &mut out);
        out
    }

    fn add_text(&self, at: usize, out: &mut String) {
        if let Is::Text(text) = &self.tree.0[at].kind {
            out.push_str(text);
        }
        for child in self.children(at) {
            self.add_text(*child, out);
        }
    }

    /// The first node in `at` that is `wanted`.
    fn find(&self, at: usize, wanted: &dyn Fn(usize) -> bool) -> Option<usize> {
        self.children(at).iter().find_map(|child| {
            if wanted(*child) {
                Some(*child)
            } else {
                self.find(*child, wanted)
            }
        })
    }

    fn relate(&mut self, kind: &'static str, target: &str, is_outside: bool) -> String {
        let relations = if self.in_notes {
            &mut self.note_relations
        } else {
            &mut self.relations
        };
        relations.add(kind, target, is_outside)
    }

    fn next(&mut self) -> usize {
        self.last += 1;
        self.last
    }

    // ----- Blocks --------------------------------------------------------------------------

    /// Writes what is in a block. Text and what marks it is gathered into paragraphs, which
    /// end where a block begins.
    fn blocks(&mut self, children: &[usize], flow: &Flow) {
        let mut paragraph = Paragraph::default();
        for &child in children {
            let is_a_block = is_block(self.name(child));
            if !is_a_block && !self.holds_block[child] {
                self.inline(child, flow.format, flow, &mut paragraph);
                continue;
            }
            self.finish(std::mem::take(&mut paragraph), flow);
            if is_a_block {
                self.block(child, flow);
            } else {
                // `<b>` round a paragraph marks what is in the paragraph.
                let format = self.marked(child, flow.format);
                self.blocks(self.children(child), &Flow { format, ..*flow });
            }
        }
        self.finish(paragraph, flow);
    }

    fn block(&mut self, at: usize, flow: &Flow) {
        let flow = &Flow {
            align: aligned(self.attribute(at, "style")).unwrap_or(flow.align),
            ..*flow
        };
        let children = self.children(at);
        let name = self.name(at);
        if let Some(level) = heading(name) {
            return self.heading(at, level, flow);
        }
        match name {
            "p" if self.has_class(at, "files") => self.cards(at, flow),
            "p" => self.paragraph(at, flow),
            "ul" | "ol" => self.list(at, flow),
            "blockquote" => self.quotation(at, flow),
            "pre" => self.code(at, flow),
            "hr" => self.rule(flow),
            "table" => self.table(at, flow),
            "section" if self.has_class(at, "footnotes") => self.unused_notes(at, flow),
            "figure" if self.has_class(at, "diagram") => {
                let centred = Flow {
                    align: Align::Centre,
                    ..*flow
                };
                self.blocks(children, &centred);
            }
            // The name of a language is not part of the code.
            "figcaption" => {}
            "div" if self.has_class(at, "callout") => self.callout(at, flow),
            "div" if self.has_class(at, "embed") => {
                let (line, inner) = (self.palette.line, *flow);
                self.boxed(flow, Sides::All(line), None, |walk, room| {
                    let inside = Flow {
                        width: room,
                        ..inner.inside(room)
                    };
                    walk.blocks(children, &inside);
                });
            }
            "div" if self.has_class(at, "keep") => {
                // Everything but the last of them leads in to it.
                let last = children
                    .iter()
                    .rposition(|child| !self.name(*child).is_empty());
                let (before, rest) = children.split_at(last.unwrap_or(0));
                self.blocks(
                    before,
                    &Flow {
                        keep: true,
                        ..*flow
                    },
                );
                self.blocks(rest, flow);
            }
            "dt" | "summary" => {
                let mut inner = *flow;
                inner.format.bold = true;
                inner.keep = name == "dt";
                self.blocks(children, &inner);
            }
            "dd" => {
                let indent = flow.indent + STEP;
                self.blocks(children, &Flow { indent, ..*flow });
            }
            _ => self.blocks(children, flow),
        }
    }

    fn heading(&mut self, at: usize, level: usize, flow: &Flow) {
        const STYLES: [&str; 6] = [
            "Heading1", "Heading2", "Heading3", "Heading4", "Heading5", "Heading6",
        ];
        const SIZES: [i32; 6] = [48, 32, 26, 22, 20, 20];
        self.empty_item(flow);
        let flow = Flow {
            style: STYLES[level - 1],
            size: SIZES[level - 1],
            lists: 0,
            ..*flow
        };
        let mut paragraph = Paragraph::default();
        let mark = self.bookmarks.get(self.attribute(at, "id")).cloned();
        let number = self.next();
        if let Some(name) = &mark {
            let _ = write!(
                paragraph.out,
                "<w:bookmarkStart w:id=\"{number}\" w:name=\"{name}\"/>"
            );
        }
        for &child in self.children(at) {
            self.inline(child, flow.format, &flow, &mut paragraph);
        }
        self.flush(&mut paragraph, &flow);
        if mark.is_some() {
            let _ = write!(paragraph.out, "<w:bookmarkEnd w:id=\"{number}\"/>");
        }
        self.finish(paragraph, &flow);
    }

    fn paragraph(&mut self, at: usize, flow: &Flow) {
        let children = self.children(at);
        let mut flow = *flow;
        if self.has_class(at, "picture") {
            flow.align = Align::Centre;
            // Its title goes with it.
            let beside = self.children(self.tree.0[at].parent);
            let next = beside.iter().skip_while(|child| **child != at).skip(1);
            let mut next = next.filter(|child| !self.name(**child).is_empty());
            flow.keep |= next
                .next()
                .is_some_and(|next| self.has_class(*next, "caption"));
        } else if self.has_class(at, "caption") {
            flow.style = "Caption";
            flow.size = 18;
        } else if self.has_class(at, "diagram-error") {
            flow.format.colour = Some(self.palette.muted);
        }
        let is_displayed = |child: usize| self.has_class(child, "display");
        let mut shown = children
            .iter()
            .filter(|child| match &self.tree.0[**child].kind {
                Is::Text(text) => !text.trim().is_empty(),
                Is::Element(_) => true,
            });
        if let (Some(first), None) = (shown.next(), shown.next())
            && is_displayed(*first)
        {
            flow.align = Align::Centre;
        }
        self.blocks(children, &flow);
    }

    fn rule(&mut self, flow: &Flow) {
        self.empty_item(flow);
        let line = hex(self.palette.line);
        let look = format!(
            "<w:pBdr><w:bottom w:val=\"single\" w:sz=\"6\" w:space=\"1\" w:color=\"{line}\"/></w:pBdr>\
             <w:spacing w:before=\"120\" w:after=\"320\"/>"
        );
        let _ = write!(self.out, "<w:p><w:pPr>{look}</w:pPr></w:p>");
    }

    fn list(&mut self, at: usize, flow: &Flow) {
        let level = flow.lists.min(LEVELS - 1);
        let items: Vec<usize> = self.children(at).to_vec();
        let number = if self.name(at) == "ol" {
            let start = self.attribute(at, "start").parse().unwrap_or(1);
            self.numbered.push(Numbered { level, start });
            BULLETS + self.numbered.len()
        } else {
            BULLETS
        };
        let tree = self.tree;
        let is_item = |child: usize| tree.0[child].name() == "li";
        let is_loose = items
            .iter()
            .filter(|child| is_item(**child))
            .any(|item| self.children(*item).iter().any(|at| self.name(*at) == "p"));
        let inner = Flow {
            style: if flow.style == "FootnoteText" {
                flow.style
            } else {
                "ListParagraph"
            },
            lists: flow.lists + 1,
            is_loose,
            align: Align::Left,
            keep: false,
            ..*flow
        };
        // A list that begins an item takes nothing from it.
        self.empty_item(flow);
        for item in items {
            if !is_item(item) {
                if !self.name(item).is_empty() {
                    self.blocks(&[item], &inner);
                }
                continue;
            }
            self.marker = Some(if self.has_class(item, "task") {
                Marker::Task(self.has_class(item, "done"))
            } else {
                Marker::Item(number, level)
            });
            self.blocks(self.children(item), &inner);
            self.empty_item(&inner);
        }
    }

    /// Writes the mark of an item by itself, if it is waiting: the item has nothing in it, or
    /// something that a mark cannot be beside.
    fn empty_item(&mut self, flow: &Flow) {
        if self.marker.is_some() {
            self.put(String::new(), flow);
        }
    }

    fn quotation(&mut self, at: usize, flow: &Flow) {
        let children = self.children(at);
        self.empty_item(flow);
        if self.is_only_paragraphs(at) {
            let inner = Flow {
                style: "Quote",
                indent: flow.indent + QUOTE + flow.lists as i32 * STEP,
                lists: 0,
                ..*flow
            };
            return self.blocks(children, &inner);
        }
        // A list or some code is set in as far as it has to be, so the line beside it cannot
        // be part of each paragraph.
        let (line, mut inner) = (self.palette.line, *flow);
        inner.format.colour = inner.format.colour.or(Some(self.palette.secondary));
        self.boxed(flow, Sides::Left(line), None, |walk, room| {
            walk.blocks(children, &inner.inside(room));
        });
    }

    /// Whether a quotation is words, or quotations that are.
    fn is_only_paragraphs(&self, at: usize) -> bool {
        self.children(at)
            .iter()
            .all(|child| match self.name(*child) {
                "p" => !self.has_class(*child, "files"),
                "blockquote" => self.is_only_paragraphs(*child),
                name => !is_block(name) && !self.holds_block[*child],
            })
    }

    fn callout(&mut self, at: usize, flow: &Flow) {
        let of = |callout: &&Callout| self.has_class(at, callout.name());
        let callout = Callout::ALL.iter().find(of).unwrap_or(&Callout::Note);
        let tint = callout
            .accent()
            .tint_at(Appearance::Light, Contrast::Standard);
        let edge = tint.edge.rgb.mix(Rgb::WHITE, tint.edge.alpha);
        let wash = tint.wash.rgb.mix(Rgb::WHITE, tint.wash.alpha);
        let inner = *flow;
        self.boxed(flow, Sides::All(edge), Some(wash), |walk, room| {
            let inner = inner.inside(room);
            for &child in walk.children(at) {
                if walk.has_class(child, "title") {
                    let mut title = inner;
                    title.keep = true;
                    title.format.bold = true;
                    title.format.colour = Some(tint.mark);
                    let words = walk.text(child);
                    let mut paragraph = Paragraph::default();
                    walk.say(words.trim(), title.format, &title, &mut paragraph);
                    walk.finish(paragraph, &title);
                }
            }
            let rest: Vec<usize> = walk.children(at).to_vec();
            let is_title = |child: &usize| walk.has_class(*child, "title");
            let rest: Vec<usize> = rest.into_iter().filter(|child| !is_title(child)).collect();
            walk.blocks(&rest, &inner);
        });
    }

    fn code(&mut self, at: usize, flow: &Flow) {
        self.empty_item(flow);
        let mut paragraph = Paragraph::default();
        self.verbatim(at, Format::default(), flow, &mut paragraph);
        if let Some((_, text)) = &mut paragraph.run {
            let end = text.trim_end_matches('\n').len();
            text.truncate(end);
        }
        let indent = flow.indent + flow.lists as i32 * STEP;
        let flow = Flow {
            style: "HTMLPreformatted",
            indent: if indent > 0 { indent + CODE } else { 0 },
            lists: 0,
            align: Align::Left,
            size: 18,
            ..*flow
        };
        self.finish(paragraph, &flow);
    }

    /// Code as it is written, in the four colours it can have.
    fn verbatim(&mut self, at: usize, format: Format, flow: &Flow, into: &mut Paragraph) {
        for &child in self.children(at) {
            if let Is::Text(text) = &self.tree.0[child].kind {
                self.add(&text.replace('\r', ""), format, flow, into);
                continue;
            }
            if self.name(child) == "br" {
                self.add("\n", format, flow, into);
                continue;
            }
            let colour = match self.attribute(child, "class") {
                "k" => Some(self.palette.keyword),
                "f" => Some(self.palette.function),
                "t" => Some(self.palette.type_),
                "s" => Some(self.palette.string),
                _ => format.colour,
            };
            self.verbatim(child, Format { colour, ..format }, flow, into);
        }
    }

    // ----- Boxes and tables ----------------------------------------------------------------

    /// How far in from the left what is written here begins.
    fn left(flow: &Flow) -> i32 {
        flow.indent + flow.lists as i32 * STEP
    }

    /// A table begins. Two that touch are one table to Word, so a line goes between them.
    fn begin_table(&mut self, flow: &Flow) {
        self.empty_item(flow);
        if self.out.ends_with("</w:tbl>") {
            self.out.push_str(LINE);
        }
    }

    /// Ends what cannot be empty or end with a table: a cell, a footnote and the document.
    fn end_box(&mut self) {
        let ends = ["</w:tbl>", "</w:tcPr>"];
        if self.out.is_empty() || ends.iter().any(|end| self.out.ends_with(end)) {
            self.out.push_str(LINE);
        }
    }

    /// Writes a table with one cell, for what has an outline: Word can work on whatever is in
    /// one. `inside` is told how much room there is.
    fn boxed(
        &mut self,
        flow: &Flow,
        sides: Sides,
        fill: Option<Rgb>,
        inside: impl FnOnce(&mut Self, i32),
    ) {
        self.begin_table(flow);
        let left = Self::left(flow);
        let width = (flow.width - left).max(4 * BOX);
        let (line, all, size) = match sides {
            Sides::All(line) => (hex(line), true, 4),
            Sides::Left(line) => (hex(line), false, 18),
        };
        let borders: String = ["top", "left", "bottom", "right"]
            .into_iter()
            .map(|side| {
                if all || side == "left" {
                    format!("<w:{side} w:val=\"single\" w:sz=\"{size}\" w:space=\"0\" w:color=\"{line}\"/>")
                } else {
                    format!("<w:{side} w:val=\"nil\"/>")
                }
            })
            .collect();
        let shade = fill.map_or(String::new(), |fill| {
            format!(
                "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{}\"/>",
                hex(fill)
            )
        });
        let top = if all { 160 } else { 20 };
        let _ = write!(
            self.out,
            "<w:tbl><w:tblPr><w:tblW w:w=\"{width}\" w:type=\"dxa\"/><w:tblInd w:w=\"{left}\" \
             w:type=\"dxa\"/><w:tblBorders>{borders}</w:tblBorders><w:tblLayout w:type=\"fixed\"/>\
             <w:tblCellMar><w:top w:w=\"{top}\" w:type=\"dxa\"/><w:left w:w=\"{BOX}\" w:type=\"dxa\"/>\
             <w:bottom w:w=\"0\" w:type=\"dxa\"/><w:right w:w=\"{BOX}\" w:type=\"dxa\"/></w:tblCellMar>\
             </w:tblPr><w:tblGrid><w:gridCol w:w=\"{width}\"/></w:tblGrid><w:tr><w:tc><w:tcPr>\
             <w:tcW w:w=\"{width}\" w:type=\"dxa\"/>{shade}</w:tcPr>"
        );
        inside(self, width - 2 * BOX);
        self.end_box();
        self.out.push_str("</w:tc></w:tr></w:tbl>");
    }

    fn table(&mut self, at: usize, flow: &Flow) {
        let mut rows = Vec::new();
        self.rows(at, false, &mut rows);
        let caption = self
            .children(at)
            .iter()
            .find(|at| self.name(**at) == "caption");
        if let Some(&caption) = caption {
            let above = Flow {
                style: "Caption",
                size: 18,
                keep: true,
                ..*flow
            };
            self.blocks(self.children(caption), &above);
        }
        let rows = laid_out(rows);
        let columns = rows.iter().map(|row| width_of(row)).max().unwrap_or(0);
        if columns == 0 {
            return;
        }
        if columns > COLUMNS {
            return self.too_wide(&rows, flow);
        }
        self.begin_table(flow);
        let left = Self::left(flow);
        let width = (flow.width - left).max(columns as i32 * 2 * CELL);
        let widths = self.widths(&rows, columns, width);
        let grid: String = widths
            .iter()
            .map(|width| format!("<w:gridCol w:w=\"{width}\"/>"))
            .collect();
        let has_head = rows.first().is_some_and(|row| is_head(row));
        let _ = write!(
            self.out,
            "<w:tbl><w:tblPr><w:tblStyle w:val=\"NoteTable\"/><w:tblW w:w=\"{width}\" \
             w:type=\"dxa\"/><w:tblInd w:w=\"{left}\" w:type=\"dxa\"/><w:tblLook w:val=\"{}\" \
             w:firstRow=\"{}\" w:lastRow=\"0\" w:firstColumn=\"0\" w:lastColumn=\"0\" \
             w:noHBand=\"1\" w:noVBand=\"1\"/></w:tblPr><w:tblGrid>{grid}</w:tblGrid>",
            if has_head { "0620" } else { "0600" },
            u8::from(has_head),
        );
        let mut in_head = true;
        for row in &rows {
            in_head &= is_head(row);
            self.out.push_str("<w:tr><w:trPr><w:cantSplit/>");
            if in_head {
                self.out.push_str("<w:tblHeader/>");
            }
            self.out.push_str("</w:trPr>");
            let mut column = 0;
            for cell in row {
                let to = (column + cell.columns).min(columns);
                self.cell(cell, widths[column..to].iter().sum(), flow);
                column = to;
            }
            // Every row is as wide as the table.
            if column < columns {
                let rest = Cell::empty(columns - column);
                self.cell(&rest, widths[column..].iter().sum(), flow);
            }
            self.out.push_str("</w:tr>");
        }
        self.out.push_str("</w:tbl>");
    }

    fn cell(&mut self, cell: &Cell, width: i32, flow: &Flow) {
        let _ = write!(
            self.out,
            "<w:tc><w:tcPr><w:tcW w:w=\"{width}\" w:type=\"dxa\"/>"
        );
        if cell.columns > 1 {
            let _ = write!(self.out, "<w:gridSpan w:val=\"{}\"/>", cell.columns);
        }
        match cell.runs_down {
            Down::No => {}
            Down::Begins => self.out.push_str("<w:vMerge w:val=\"restart\"/>"),
            Down::GoesOn => self.out.push_str("<w:vMerge/>"),
        }
        if cell.is_head {
            let tint = hex(self.palette.tint);
            let _ = write!(
                self.out,
                "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{tint}\"/>"
            );
        }
        self.out.push_str("</w:tcPr>");
        let mut inner = Flow {
            style: "TableText",
            size: 20,
            align: Align::Left,
            ..flow.inside(width - 2 * CELL)
        };
        inner.format.bold |= cell.is_head;
        if let Some(at) = cell.at {
            inner.align = aligned(self.attribute(at, "style")).unwrap_or(Align::Left);
            self.blocks(self.children(at), &inner);
        }
        if self.out.ends_with("</w:tcPr>") {
            self.put(String::new(), &inner);
        }
        self.end_box();
        self.out.push_str("</w:tc>");
    }

    /// The rows of a table, wherever in it they are.
    fn rows(&self, at: usize, in_head: bool, rows: &mut Vec<Vec<Cell>>) {
        for &child in self.children(at) {
            match self.name(child) {
                name @ ("thead" | "tbody" | "tfoot") => self.rows(child, name == "thead", rows),
                "tr" => {
                    let cells = self.children(child).iter();
                    let cells = cells.filter(|at| matches!(self.name(**at), "td" | "th"));
                    rows.push(
                        cells
                            .map(|&at| Cell {
                                at: Some(at),
                                is_head: in_head || self.name(at) == "th",
                                columns: self.spans(at, "colspan"),
                                rows: self.spans(at, "rowspan"),
                                runs_down: Down::No,
                            })
                            .collect(),
                    );
                }
                _ => {}
            }
        }
    }

    fn spans(&self, at: usize, name: &str) -> usize {
        let number = self.attribute(at, name).parse().unwrap_or(1);
        number.clamp(1, 1000)
    }

    /// Shares the width of a table out by how much is in each column. Word goes on from there
    /// by what has to fit.
    fn widths(&self, rows: &[Vec<Cell>], columns: usize, width: i32) -> Vec<i32> {
        let mut most = vec![4usize; columns];
        for row in rows {
            let mut column = 0;
            for cell in row {
                if let Some(at) = cell.at.filter(|_| cell.columns == 1) {
                    let text = self.text(at);
                    let longest = text.split_whitespace().map(|word| word.chars().count());
                    let longest = longest.max().unwrap_or(0).min(30);
                    let all = text.chars().count().min(48);
                    most[column] = most[column].max(all).max(longest);
                }
                column = (column + cell.columns).min(columns - 1);
            }
        }
        let all: usize = most.iter().map(|most| most + 4).sum();
        let mut widths: Vec<i32> = most
            .iter()
            .map(|most| (width as i64 * (*most as i64 + 4) / all as i64) as i32)
            .collect();
        let given: i32 = widths.iter().sum();
        if let Some(last) = widths.last_mut() {
            *last += width - given;
        }
        widths
    }

    /// A table with more columns than Word has: a line for each row, with tabs.
    fn too_wide(&mut self, rows: &[Vec<Cell>], flow: &Flow) {
        for row in rows {
            let mut paragraph = Paragraph::default();
            for (at, cell) in row.iter().enumerate() {
                if at > 0 {
                    paragraph.space = None;
                    self.add("\t", flow.format, flow, &mut paragraph);
                }
                let words = cell.at.map(|at| self.text(at)).unwrap_or_default();
                self.say(words.trim(), flow.format, flow, &mut paragraph);
            }
            self.finish(paragraph, flow);
        }
    }

    /// The cards of files and of web pages, one under the other.
    fn cards(&mut self, at: usize, flow: &Flow) {
        for &card in self.children(at) {
            if self.name(card).is_empty() {
                continue;
            }
            let is = |name: &'static str| move |walk: &Self, at: usize| walk.name(at) == name;
            let says = |walk: &Self, at: usize| walk.has_class(at, "says");
            let picture = self.find(card, &|at| {
                is("img")(self, at) && !self.attribute(at, "src").is_empty()
            });
            let title = self.find(card, &|at| is("b")(self, at));
            let about = self.find(card, &|at| says(self, at));
            let detail = self.find(card, &|at| is("small")(self, at));
            let link = self.link(card);
            let inner = *flow;
            let line = self.palette.line;
            let muted = self.palette.muted;
            let width = flow.width.min(Self::left(flow) + CARD);
            self.boxed(
                &Flow { width, ..*flow },
                Sides::All(line),
                None,
                |walk, room| {
                    let mut inner = inner.inside(room);
                    inner.keep = true;
                    inner.align = Align::Left;
                    inner.picture = CARD_PICTURE;
                    if let Some(picture) = picture {
                        let mut paragraph = Paragraph::default();
                        let format = Format {
                            link,
                            ..Format::default()
                        };
                        walk.image(picture, format, &inner, &mut paragraph);
                        walk.finish(paragraph, &inner);
                    }
                    let lines = [
                        (title, true, None),
                        (about, false, None),
                        (detail, false, Some(muted)),
                    ];
                    let last = lines.iter().rposition(|(at, ..)| at.is_some());
                    let mut paragraph = Paragraph::default();
                    for (at, bold, colour) in
                        lines.into_iter().take(last.map_or(0, |last| last + 1))
                    {
                        let Some(at) = at else { continue };
                        if !paragraph.is_empty() {
                            paragraph.space = None;
                            walk.add("\n", Format::default(), &inner, &mut paragraph);
                            paragraph.begun = false;
                        }
                        let format = Format {
                            bold,
                            colour,
                            link: link.filter(|_| bold),
                            small: !bold,
                            ..inner.format
                        };
                        let words = walk.text(at);
                        walk.say(words.trim(), format, &inner, &mut paragraph);
                    }
                    inner.keep = false;
                    walk.finish(paragraph, &inner);
                },
            );
        }
    }

    // ----- Footnotes -----------------------------------------------------------------------

    fn note(&mut self, id: usize, at: usize, flow: &Flow) {
        let _ = write!(self.out, "<w:footnote w:id=\"{id}\">");
        self.marker = Some(Marker::Note);
        self.note_text(at, flow);
        self.out.push_str("</w:footnote>");
    }

    fn note_text(&mut self, at: usize, flow: &Flow) {
        let flow = Flow {
            style: "FootnoteText",
            size: 18,
            ..*flow
        };
        // Its number is beside its text.
        let body = self.children(at).iter().find(|at| self.name(**at) == "div");
        if let Some(&body) = body {
            self.blocks(self.children(body), &flow);
        }
        self.empty_item(&flow);
        if self.out.ends_with("</w:tbl>") {
            self.end_box();
        }
    }

    /// The footnotes that nothing in the text refers to. Word has no place for those, so they
    /// are at the end, as they are in the page.
    fn unused_notes(&mut self, at: usize, flow: &Flow) {
        let mut is_first = true;
        for &note in self.children(at) {
            let id = self.attribute(note, "id");
            if id.is_empty() || self.numbers.contains_key(id) {
                continue;
            }
            if std::mem::take(&mut is_first) {
                self.rule(flow);
            }
            let number = self.children(note).first();
            let number = number.map(|at| self.text(*at)).unwrap_or_default();
            self.marker = Some(Marker::Number(format!("{number}. ")));
            self.note_text(note, flow);
        }
    }

    /// The number that stands for a footnote.
    fn reference(&mut self, at: usize, format: Format, flow: &Flow, into: &mut Paragraph) {
        let link = self.find(at, &|at| self.name(at) == "a");
        let id = link.map_or("", |link| self.attribute(link, "href"));
        let id = id.strip_prefix('#').unwrap_or_default();
        let Some(&(note, times)) = self.footnotes.get(id).filter(|_| !self.in_notes) else {
            // One that is nowhere, or in a footnote, which Word has no notes in.
            let words = self.text(at);
            let raised = Format {
                raised: Some(true),
                ..format
            };
            return self.say(&words, raised, flow, into);
        };
        self.write_space(flow, into);
        self.flush(into, flow);
        self.follow(None, into);
        into.begun = true;
        if let Some(number) = self.numbers.get(id) {
            // Word counts each reference as a note of its own, so another to the same one
            // says what the first says.
            let _ = write!(
                into.out,
                "<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText \
                 xml:space=\"preserve\"> NOTEREF _Note{number} \\f \\h </w:instrText></w:r><w:r>\
                 <w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:rPr><w:rStyle \
                 w:val=\"FootnoteReference\"/></w:rPr><w:t>{number}</w:t></w:r><w:r><w:fldChar \
                 w:fldCharType=\"end\"/></w:r>"
            );
            return;
        }
        let number = self.notes.len() + 1;
        self.notes.push((number, note));
        self.numbers.insert(id, number);
        let mark = self.next();
        let (begins, ends) = if times > 1 {
            (
                format!("<w:bookmarkStart w:id=\"{mark}\" w:name=\"_Note{number}\"/>"),
                format!("<w:bookmarkEnd w:id=\"{mark}\"/>"),
            )
        } else {
            Default::default()
        };
        let _ = write!(
            into.out,
            "{begins}<w:r><w:rPr><w:rStyle w:val=\"FootnoteReference\"/></w:rPr>\
             <w:footnoteReference w:id=\"{number}\"/></w:r>{ends}"
        );
    }

    // ----- Text ----------------------------------------------------------------------------

    /// What an element adds to the marks of the text in it.
    fn marked(&mut self, at: usize, format: Format) -> Format {
        let mut format = format;
        match self.name(at) {
            "b" | "strong" => format.bold = true,
            "i" | "em" => format.italic = true,
            "s" | "del" => format.strike = true,
            "u" | "ins" => format.underline = true,
            "mark" => format.highlight = true,
            "code" => format.code = true,
            "kbd" => format.key = true,
            "small" => format.small = true,
            "sup" => format.raised = Some(true),
            "sub" => format.raised = Some(false),
            "a" => format.link = self.link(at).or(format.link),
            "span" if self.has_class(at, "tag") => format.colour = Some(self.palette.secondary),
            "span" if self.has_class(at, "missing") => format.colour = Some(self.palette.muted),
            // The words of a todo that is done.
            "span"
                if self.has_class(at, "label")
                    && self.has_class(self.tree.0[at].parent, "done") =>
            {
                format.strike = true;
                format.colour = Some(self.palette.muted);
            }
            _ => {}
        }
        format
    }

    fn inline(&mut self, at: usize, format: Format, flow: &Flow, into: &mut Paragraph) {
        let name = match &self.tree.0[at].kind {
            Is::Text(text) => return self.say(text, format, flow, into),
            Is::Element(name) => name.as_str(),
        };
        match name {
            "br" => {
                into.space = None;
                self.add("\n", format, flow, into);
                into.begun = false;
            }
            "img" => self.image(at, format, flow, into),
            "sup" if self.has_class(at, "fn") => self.reference(at, format, flow, into),
            // The box of a todo is written with its paragraph.
            "span" if self.has_class(at, "box") => {}
            _ if self.has_class(at, "file") => {
                // In a sentence a file is its name.
                let link = self.link(at).or(format.link);
                let title = self.find(at, &|at| self.name(at) == "b");
                let words = title.map(|at| self.text(at)).unwrap_or_default();
                self.say(&words, Format { link, ..format }, flow, into);
            }
            _ => {
                let format = self.marked(at, format);
                for &child in self.children(at) {
                    self.inline(child, format, flow, into);
                }
            }
        }
    }

    /// Adds text in which any run of spaces is one, as in a web page.
    fn say(&mut self, text: &str, format: Format, flow: &Flow, into: &mut Paragraph) {
        let is_space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\r');
        let mut rest = text;
        while !rest.is_empty() {
            let after = rest.trim_start_matches(is_space);
            if after.len() < rest.len() {
                if into.begun && into.space.is_none() {
                    into.space = Some(format);
                }
                rest = after;
                continue;
            }
            let end = rest.find(is_space).unwrap_or(rest.len());
            self.write_space(flow, into);
            self.add(&rest[..end], format, flow, into);
            into.begun = true;
            rest = &rest[end..];
        }
    }

    fn write_space(&mut self, flow: &Flow, into: &mut Paragraph) {
        if let Some(format) = into.space.take() {
            self.add(" ", format, flow, into);
        }
    }

    /// Adds text just as it is. A line break and a tab in it are Word's own.
    fn add(&mut self, text: &str, format: Format, flow: &Flow, into: &mut Paragraph) {
        match &mut into.run {
            Some((is, run)) if *is == format => run.push_str(text),
            _ => {
                self.flush(into, flow);
                into.run = Some((format, text.to_owned()));
            }
        }
    }

    /// Writes the text that has been waiting.
    fn flush(&mut self, into: &mut Paragraph, flow: &Flow) {
        let Some((format, text)) = into.run.take() else {
            return;
        };
        self.follow(format.link, into);
        into.out.push_str("<w:r>");
        self.properties(&format, flow, &mut into.out);
        let mut rest = text.as_str();
        while !rest.is_empty() {
            let end = rest.find(['\n', '\t']).unwrap_or(rest.len());
            if end > 0 {
                let _ = write!(
                    into.out,
                    "<w:t xml:space=\"preserve\">{}</w:t>",
                    escape(&rest[..end])
                );
            }
            match rest[end..].chars().next() {
                Some('\n') => into.out.push_str("<w:br/>"),
                Some(_) => into.out.push_str("<w:tab/>"),
                None => break,
            }
            rest = &rest[end + 1..];
        }
        into.out.push_str("</w:r>");
    }

    /// Ends the link that is being written, and begins `link`, unless they are the same.
    fn follow(&self, link: Option<usize>, into: &mut Paragraph) {
        if into.link == link {
            return;
        }
        if into.link.take().is_some() {
            into.out.push_str("</w:hyperlink>");
        }
        if let Some(at) = link {
            let _ = write!(
                into.out,
                "<w:hyperlink {} w:history=\"1\">",
                self.links[at].to
            );
            into.link = link;
        }
    }

    /// The marks of a piece of text, in the order Word wants them.
    fn properties(&self, format: &Format, flow: &Flow, out: &mut String) {
        let at = out.len();
        out.push_str("<w:rPr>");
        let style = if format.code {
            Some("HTMLCode")
        } else if format.key {
            Some("HTMLKeyboard")
        } else {
            format.link.map(|_| "Hyperlink")
        };
        if let Some(style) = style {
            let _ = write!(out, "<w:rStyle w:val=\"{style}\"/>");
        }
        for (is_on, mark) in [
            (format.bold, "<w:b/><w:bCs/>"),
            (format.italic, "<w:i/><w:iCs/>"),
            (format.strike, "<w:strike/>"),
        ] {
            if is_on {
                out.push_str(mark);
            }
        }
        // The style of the code has no colour, so a link that is code is given the link's.
        let link = (format.code || format.key) && format.link.is_some();
        let colour = if link {
            Some(self.palette.accent)
        } else {
            format.colour.filter(|_| format.link.is_none())
        };
        if let Some(colour) = colour {
            let _ = write!(out, "<w:color w:val=\"{}\"/>", hex(colour));
        }
        if format.small {
            let size = flow.size * 9 / 10;
            let _ = write!(out, "<w:sz w:val=\"{size}\"/><w:szCs w:val=\"{size}\"/>");
        }
        if format.underline || link {
            out.push_str("<w:u w:val=\"single\"/>");
        }
        if format.highlight {
            let ink = hex(self.palette.highlight);
            let _ = write!(
                out,
                "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{ink}\"/>"
            );
        }
        if let Some(up) = format.raised {
            let way = if up { "superscript" } else { "subscript" };
            let _ = write!(out, "<w:vertAlign w:val=\"{way}\"/>");
        }
        if out.len() == at + "<w:rPr>".len() {
            out.truncate(at);
        } else {
            out.push_str("</w:rPr>");
        }
    }

    /// Where the link `at` goes, if it goes anywhere.
    fn link(&mut self, at: usize) -> Option<usize> {
        let to = self.attribute(at, "href");
        let mut to = if let Some(id) = to.strip_prefix('#') {
            format!("w:anchor=\"{}\"", self.bookmarks.get(id)?)
        } else {
            let address = address(to)?;
            let id = self.relate("hyperlink", &address, true);
            format!("r:id=\"{id}\"")
        };
        let title: String = self.attribute(at, "title").chars().take(TOOLTIP).collect();
        if !title.trim().is_empty() {
            let _ = write!(to, " w:tooltip=\"{}\"", escape(title.trim()));
        }
        self.links.push(Link { to });
        Some(self.links.len() - 1)
    }

    /// Ends a paragraph and writes it, if there is anything in it.
    fn finish(&mut self, mut paragraph: Paragraph, flow: &Flow) {
        self.flush(&mut paragraph, flow);
        self.follow(None, &mut paragraph);
        if !paragraph.out.is_empty() {
            self.put(paragraph.out, flow);
        }
    }

    /// Writes a paragraph, with the mark of the item it begins.
    fn put(&mut self, content: String, flow: &Flow) {
        let marker = self.marker.take();
        let after_table = self.out.ends_with("</w:tbl>");
        self.out.push_str("<w:p><w:pPr>");
        if flow.style != "Normal" {
            let _ = write!(self.out, "<w:pStyle w:val=\"{}\"/>", flow.style);
        }
        if flow.keep {
            self.out.push_str("<w:keepNext/>");
        }
        if let Some(Marker::Item(number, level)) = marker {
            let _ = write!(
                self.out,
                "<w:numPr><w:ilvl w:val=\"{level}\"/><w:numId w:val=\"{number}\"/></w:numPr>"
            );
        }
        // What is after the box of a todo begins where the lines under it do.
        let left = flow.indent + flow.lists as i32 * STEP;
        if let Some(Marker::Task(_)) = marker {
            let _ = write!(
                self.out,
                "<w:tabs><w:tab w:val=\"left\" w:pos=\"{left}\"/></w:tabs>"
            );
        }
        if flow.style == "HTMLPreformatted" && content.contains("<w:tab/>") {
            let from = left.max(CODE);
            let stops = (1..=16).map(|stop| {
                let at = from + stop * TAB;
                format!("<w:tab w:val=\"left\" w:pos=\"{at}\"/>")
            });
            let stops: String = stops.collect();
            let _ = write!(self.out, "<w:tabs>{stops}</w:tabs>");
        }
        // A table has nothing under it, and a heading leaves room above itself.
        if after_table && !flow.style.starts_with("Heading") {
            self.out.push_str("<w:spacing w:before=\"240\"/>");
        }
        match marker {
            // The list has the place of its own items.
            Some(Marker::Item(_, level)) if flow.indent == 0 && level + 1 == flow.lists => {}
            Some(Marker::Item(..) | Marker::Task(_)) => {
                let _ = write!(self.out, "<w:ind w:left=\"{left}\" w:hanging=\"{STEP}\"/>");
            }
            _ if left != flow.of_style() && left > 0 => {
                let _ = write!(self.out, "<w:ind w:left=\"{left}\"/>");
            }
            _ => {}
        }
        if flow.style == "ListParagraph" && flow.is_loose {
            self.out.push_str("<w:contextualSpacing w:val=\"0\"/>");
        }
        match flow.align {
            Align::Left => {}
            Align::Centre => self.out.push_str("<w:jc w:val=\"center\"/>"),
            Align::Right => self.out.push_str("<w:jc w:val=\"right\"/>"),
        }
        if self.out.ends_with("<w:pPr>") {
            self.out.truncate(self.out.len() - "<w:pPr>".len());
        } else {
            self.out.push_str("</w:pPr>");
        }
        match marker {
            Some(Marker::Task(is_done)) => self.tick_box(is_done),
            Some(Marker::Note) => self.out.push_str(
                "<w:r><w:rPr><w:rStyle w:val=\"FootnoteReference\"/></w:rPr><w:footnoteRef/></w:r>\
                 <w:r><w:t xml:space=\"preserve\"> </w:t></w:r>",
            ),
            Some(Marker::Number(number)) => {
                let _ = write!(
                    self.out,
                    "<w:r><w:t xml:space=\"preserve\">{}</w:t></w:r>",
                    escape(&number)
                );
            }
            Some(Marker::Item(..)) | None => {}
        }
        self.out.push_str(&content);
        self.out.push_str("</w:p>");
    }

    /// A box that Word ticks when it is clicked. Anything else shows the character in it.
    fn tick_box(&mut self, is_done: bool) {
        let id = self.next();
        let (ticked, shown) = if is_done {
            (1, "\u{2612}")
        } else {
            (0, "\u{2610}")
        };
        let _ = write!(
            self.out,
            "<w:sdt><w:sdtPr><w:id w:val=\"{id}\"/><w14:checkbox><w14:checked w14:val=\"{ticked}\"/>\
             <w14:checkedState w14:val=\"2612\" w14:font=\"MS Gothic\"/><w14:uncheckedState \
             w14:val=\"2610\" w14:font=\"MS Gothic\"/></w14:checkbox></w:sdtPr><w:sdtContent><w:r>\
             <w:rPr><w:rFonts w:ascii=\"MS Gothic\" w:eastAsia=\"MS Gothic\" w:hAnsi=\"MS Gothic\" \
             w:hint=\"eastAsia\"/></w:rPr><w:t>{shown}</w:t></w:r></w:sdtContent></w:sdt><w:r>\
             <w:tab/></w:r>"
        );
    }

    // ----- Pictures ------------------------------------------------------------------------

    fn image(&mut self, at: usize, format: Format, flow: &Flow, into: &mut Paragraph) {
        if let Ok(drawing) = self.attribute(at, "drawing").parse::<usize>() {
            return self.drawing(at, drawing, format, flow, into);
        }
        let alt = self.attribute(at, "alt");
        let Some((media, width, height)) = self.media(self.attribute(at, "src")) else {
            self.lost.images += 1;
            let muted = Format {
                colour: Some(self.palette.muted),
                ..format
            };
            return self.say(alt, muted, flow, into);
        };
        let room = f64::from((flow.width - Self::left(flow)).max(200)) * EMU_PER_TWIP as f64;
        // The size the note gives it, in pixels or as a part of the width.
        let given = |name: &str| {
            let value = self.attribute(at, name);
            match value.strip_suffix('%') {
                Some(part) => part.parse::<f64>().ok().map(|part| room * part / 100.),
                None => value.parse::<f64>().ok().map(|size| size * EMU_PER_PIXEL),
            }
            .filter(|size| *size > 0.)
        };
        let (wide, high) = (f64::from(width), f64::from(height));
        let size = match (given("width"), given("height")) {
            (Some(width), Some(height)) => (width, height),
            (Some(width), None) => (width, width * high / wide),
            (None, Some(height)) => (height * wide / high, height),
            (None, None) => (wide * EMU_PER_PIXEL, high * EMU_PER_PIXEL),
        };
        self.show(media, size, alt, 0, format, flow, into);
    }

    /// The picture that `address` carries, put in the file once however often it is shown.
    fn media(&mut self, address: &'a str) -> Option<(usize, u32, u32)> {
        if let Some(known) = self.known.get(address) {
            return *known;
        }
        let read = self.read(address);
        self.known.insert(address, read);
        read
    }

    fn read(&mut self, address: &str) -> Option<(usize, u32, u32)> {
        let (_, bytes) = pasted::held(address)?;
        let kind = Kind::sniff(&bytes)?;
        if kind == Kind::Svg {
            let svg = std::str::from_utf8(&bytes).ok()?;
            let painted = self.drawer.paint(svg, DIAGRAM, LONGEST)?;
            let size = |side: f32| (side.round() as u32).max(1);
            let (width, height) = (size(painted.width), size(painted.height));
            return Some((self.keep("png", painted.png), width, height));
        }
        let about = picture::facts(&bytes)?;
        // Word shows these three as they are. The rest it may not know, and it takes no
        // notice of how a photograph says it is to be turned.
        let (kind, bytes) = match kind {
            Kind::Jpeg if about.is_turned => ("jpeg", picture::upright(&bytes, true)?),
            Kind::Jpeg => ("jpeg", bytes),
            Kind::Png if !about.is_turned => ("png", bytes),
            Kind::Gif => ("gif", bytes),
            _ => ("png", picture::upright(&bytes, false)?),
        };
        Some((self.keep(kind, bytes), about.width, about.height))
    }

    fn keep(&mut self, kind: &str, bytes: Vec<u8>) -> usize {
        let name = format!("image{}.{kind}", self.media.len() + 1);
        self.media.push(Media { name, bytes });
        self.media.len() - 1
    }

    /// A diagram, or a formula, which is as large as the text it is in and stands on its line.
    fn drawing(
        &mut self,
        at: usize,
        drawing: usize,
        format: Format,
        flow: &Flow,
        into: &mut Paragraph,
    ) {
        let Some(svg) = self.drawings.get(drawing).copied() else {
            return;
        };
        let parent = self.tree.0[at].parent;
        if self.has_class(parent, "math") {
            let head = svg.split('>').next().unwrap_or_default();
            let (attributes, _) = crate::page::attributes(&head["<svg".len()..]);
            let of = |wanted: &str| {
                let found = attributes.iter().find(|(name, _)| name == wanted);
                found.map_or("", |(_, value)| value.as_str())
            };
            let notation = crate::page::decoded(of("aria-label"));
            let ems = |wanted: &str| {
                let mut parts = of("style")
                    .split(';')
                    .filter_map(|part| part.split_once(':'));
                let (_, value) = parts.find(|(name, _)| name.trim() == wanted)?;
                value.trim().strip_suffix("em")?.parse::<f64>().ok()
            };
            let ink = format.colour.unwrap_or(self.palette.fg);
            let svg = as_a_file(svg).replace("currentColor", &ink.to_string());
            let painted = self.drawer.paint(&svg, FORMULA, LONGEST);
            let (Some(painted), Some(wide), Some(high)) = (painted, ems("width"), ems("height"))
            else {
                self.lost.formulas += 1;
                let code = Format {
                    code: true,
                    ..format
                };
                return self.say(&notation, code, flow, into);
            };
            // A half point is 6350 of them.
            let em = f64::from(flow.size) * 6350.;
            let down = ems("vertical-align").unwrap_or(0.) * f64::from(flow.size);
            let media = self.keep("png", painted.png);
            let size = (wide * em, high * em);
            let down = down.round() as i32;
            return self.show(media, size, &notation, down, format, flow, into);
        }
        // The other drawings are the icons of cards and callouts, which words stand for.
        if !self.has_class(parent, "diagram") {
            return;
        }
        let name = lang::common::diagram();
        match self.drawer.paint(&as_a_file(svg), DIAGRAM, LONGEST) {
            Some(painted) => {
                let media = self.keep("png", painted.png);
                let size = |side: f32| f64::from(side) * EMU_PER_PIXEL;
                let size = (size(painted.width), size(painted.height));
                self.show(media, size, name, 0, format, flow, into);
            }
            None => {
                self.lost.images += 1;
                self.say(name, format, flow, into);
            }
        }
    }

    /// Writes a picture in a line, no larger than there is room for. `down` is how far under
    /// the line it goes, in half points.
    #[allow(clippy::too_many_arguments)]
    fn show(
        &mut self,
        media: usize,
        (wide, high): (f64, f64),
        alt: &str,
        down: i32,
        format: Format,
        flow: &Flow,
        into: &mut Paragraph,
    ) {
        let room = i64::from((flow.width - Self::left(flow)).max(200)) * EMU_PER_TWIP;
        // A line for a caption has to fit under it.
        let most = i64::from((self.height * 9 / 10).min(flow.picture)) * EMU_PER_TWIP;
        let scale = (room as f64 / wide).min(most as f64 / high).min(1.);
        let size = |side: f64| ((side * scale) as i64).max(1);
        let (wide, high) = (size(wide), size(high));
        self.write_space(flow, into);
        self.flush(into, flow);
        self.follow(format.link, into);
        into.begun = true;
        let name = self.media[media].name.clone();
        let id = self.relate("image", &format!("media/{name}"), false);
        let number = self.next();
        let alt = escape(alt.trim());
        let place = if down == 0 {
            String::new()
        } else {
            format!("<w:rPr><w:position w:val=\"{down}\"/></w:rPr>")
        };
        const DRAWN: &str = "http://schemas.openxmlformats.org/drawingml/2006";
        let _ = write!(
            into.out,
            "<w:r>{place}<w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\">\
             <wp:extent cx=\"{wide}\" cy=\"{high}\"/><wp:docPr id=\"{number}\" name=\"{name}\" \
             descr=\"{alt}\"/><wp:cNvGraphicFramePr><a:graphicFrameLocks xmlns:a=\"{DRAWN}/main\" \
             noChangeAspect=\"1\"/></wp:cNvGraphicFramePr><a:graphic xmlns:a=\"{DRAWN}/main\">\
             <a:graphicData uri=\"{DRAWN}/picture\"><pic:pic xmlns:pic=\"{DRAWN}/picture\">\
             <pic:nvPicPr><pic:cNvPr id=\"{number}\" name=\"{name}\" descr=\"{alt}\"/><pic:cNvPicPr/>\
             </pic:nvPicPr><pic:blipFill><a:blip r:embed=\"{id}\"/><a:stretch><a:fillRect/>\
             </a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext \
             cx=\"{wide}\" cy=\"{high}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>\
             </pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"
        );
    }
}

/// Which sides of a box have a line, and its colour.
enum Sides {
    All(Rgb),
    Left(Rgb),
}

/// A cell of a table as Word has it: one that runs down over several rows is in each of them.
#[derive(Clone)]
struct Cell {
    at: Option<usize>,
    is_head: bool,
    columns: usize,
    rows: usize,
    runs_down: Down,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Down {
    No,
    Begins,
    GoesOn,
}

impl Cell {
    fn empty(columns: usize) -> Cell {
        Cell {
            at: None,
            is_head: false,
            columns,
            rows: 1,
            runs_down: Down::No,
        }
    }
}

fn width_of(row: &[Cell]) -> usize {
    row.iter().map(|cell| cell.columns).sum()
}

fn is_head(row: &[Cell]) -> bool {
    !row.is_empty() && row.iter().all(|cell| cell.is_head)
}

/// Puts what goes on from the rows above in each row, in its place.
fn laid_out(rows: Vec<Vec<Cell>>) -> Vec<Vec<Cell>> {
    let mut out: Vec<Vec<Cell>> = Vec::with_capacity(rows.len());
    // What runs down, by the column it begins in: the cell, and how many rows are left.
    let mut down: Vec<(usize, Cell, usize)> = Vec::new();
    for row in rows {
        let mut laid = Vec::new();
        let mut column = 0;
        let mut begun = Vec::new();
        let mut cells = row.into_iter().peekable();
        loop {
            if let Some((_, cell, _)) = down.iter().find(|(at, ..)| *at == column) {
                let mut on = cell.clone();
                on.runs_down = Down::GoesOn;
                on.at = None;
                column += on.columns;
                laid.push(on);
                continue;
            }
            let Some(mut cell) = cells.next() else {
                // Something further to the right may still run down past an empty place.
                match down
                    .iter()
                    .map(|(at, ..)| *at)
                    .filter(|at| *at > column)
                    .min()
                {
                    Some(next) => {
                        laid.push(Cell::empty(next - column));
                        column = next;
                        continue;
                    }
                    None => break,
                }
            };
            // One that is wider than what is left before another that runs down is cut short.
            let next = down
                .iter()
                .map(|(at, ..)| *at)
                .filter(|at| *at > column)
                .min();
            if let Some(next) = next {
                cell.columns = cell.columns.min(next - column);
            }
            if cell.rows > 1 {
                cell.runs_down = Down::Begins;
                begun.push((column, cell.clone(), cell.rows));
            }
            column += cell.columns;
            laid.push(cell);
        }
        down.extend(begun);
        down.retain_mut(|(_, _, left)| {
            *left -= 1;
            *left > 0
        });
        out.push(laid);
    }
    out
}

/// The level of a heading.
fn heading(name: &str) -> Option<usize> {
    let level = name.strip_prefix('h')?.parse().ok()?;
    (1..=6).contains(&level).then_some(level)
}

/// Which side a style sets text to.
fn aligned(style: &str) -> Option<Align> {
    let (name, value) = style.split_once(':')?;
    match (name.trim(), value.trim().trim_end_matches(';')) {
        ("text-align", "center") => Some(Align::Centre),
        ("text-align", "right") => Some(Align::Right),
        ("text-align", "left") => Some(Align::Left),
        _ => None,
    }
}

/// A drawing from a page as a file of its own, which has to say what language it is in.
fn as_a_file(svg: &str) -> String {
    let head = svg.split('>').next().unwrap_or_default();
    if head.contains("xmlns=") {
        return svg.to_owned();
    }
    svg.replacen("<svg", "<svg xmlns=\"http://www.w3.org/2000/svg\"", 1)
}

/// An address as a Word file can hold it. One that is not written as addresses are, and Word
/// says that the file is damaged. `None` for one that is too long to go in.
fn address(written: &str) -> Option<String> {
    let written = written.trim();
    let (scheme, _) = written.split_once(':')?;
    // What is after a `[` in a host is its number, and anywhere else it is only a letter.
    let host = written.find("//").map_or(0, |at| {
        let from = at + 2;
        written[from..]
            .find(['/', '?', '#'])
            .map_or(written.len(), |end| from + end)
    });
    let bytes = written.as_bytes();
    let mut out = String::with_capacity(written.len());
    let mut has_part = false;
    for (at, &byte) in bytes.iter().enumerate() {
        let is_code = |at: usize| bytes.get(at).is_some_and(u8::is_ascii_hexdigit);
        let stays = match byte {
            b'%' => is_code(at + 1) && is_code(at + 2),
            b'[' | b']' => at < host,
            // It has one part that it goes to.
            b'#' => !std::mem::replace(&mut has_part, true),
            byte if byte.is_ascii_alphanumeric() => true,
            byte => b"-._~:/?@!$&'()*+,;=".contains(&byte),
        };
        if stays {
            out.push(byte as char);
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    let is_plain = scheme.bytes().all(|byte| byte.is_ascii_alphanumeric());
    (is_plain && !scheme.is_empty() && out.len() <= ADDRESS).then_some(out)
}

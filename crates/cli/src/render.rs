//! A note drawn for a terminal: markdown in, styled lines out (the design document,
//! section 7.24). Both `russmd show` and the terminal version use it.

use std::collections::{BTreeSet, HashMap};
use std::ops::Range;

use pulldown_cmark::{
    Alignment, BlockQuoteKind, CodeBlockKind, Event, HeadingLevel, LinkType, Options, Parser, Tag,
    TagEnd, TextMergeWithOffset,
};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use russmd_core::callout::Callout;
use russmd_core::embed::{self, Embeds};
use russmd_core::folds::{self, Folded, Section};
use russmd_core::front_matter::{self, Value};
use russmd_core::{clip, emoji, lang, marker, tags};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::colouring;
use crate::look::Look;
use crate::notes::is_direction;
use crate::tui::row_of;

/// The least a column can be squeezed to by what it is inside.
const NARROWEST: usize = 12;
/// The least a table's column can be squeezed to.
const NARROWEST_CELL: usize = 4;

/// A line as drawn, and where in the note what is on it was written.
#[derive(Clone, Debug)]
pub struct Drawn {
    pub line: Line<'static>,
    pub at: usize,
    /// What on it can be followed or ticked, from the left.
    pub marks: Vec<Mark>,
    /// Where the text on it is from: from this byte of the line on it is what the note has
    /// from this place on, or nothing the note has.
    seams: Vec<(usize, Option<usize>)>,
}

impl Drawn {
    /// Where in the note what is on the line is from, from the first of it to the last.
    pub fn comes_from(&self) -> Option<Range<usize>> {
        let whole: usize = self.line.spans.iter().map(|span| span.content.len()).sum();
        let mut from: Option<Range<usize>> = None;
        for (nth, &(start, at)) in self.seams.iter().enumerate() {
            let to = self.seams.get(nth + 1).map_or(whole, |next| next.0);
            let Some(at) = at else { continue };
            let part = at..at + (to - start);
            from = Some(from.map_or(part.clone(), |from| {
                from.start.min(part.start)..from.end.max(part.end)
            }));
        }
        from
    }

    /// The bytes of the line that are from the note, a piece at a time, each with the place
    /// in the note it is from.
    pub fn parts(&self) -> impl Iterator<Item = (Range<usize>, usize)> + '_ {
        let whole: usize = self.line.spans.iter().map(|span| span.content.len()).sum();
        let ends = self.seams.iter().skip(1).map(|seam| seam.0);
        let seams = self.seams.iter().zip(ends.chain([whole]));
        seams.filter_map(|(&(from, at), to)| Some((from..to, at?)))
    }

    /// The bytes of the line that show what the note has at `range`.
    pub fn shows(&self, range: &Range<usize>) -> Vec<Range<usize>> {
        let whole: usize = self.line.spans.iter().map(|span| span.content.len()).sum();
        let mut shown: Vec<Range<usize>> = Vec::new();
        for (nth, &(from, at)) in self.seams.iter().enumerate() {
            let to = self.seams.get(nth + 1).map_or(whole, |next| next.0);
            let Some(at) = at else { continue };
            let start = range.start.max(at);
            let end = range.end.min(at + (to - from));
            if start >= end {
                continue;
            }
            let part = from + start - at..from + end - at;
            match shown.last_mut() {
                Some(last) if last.end == part.start => last.end = part.end,
                _ => shown.push(part),
            }
        }
        shown
    }
}

/// A link or a box on a line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    /// The cells it is in, from the start of the line.
    pub cells: Range<usize>,
    /// Which of the note's it is, from the top. A link that is folded is one on each line.
    pub nth: usize,
    pub goes: Goes,
}

/// A picture the terminal has, by its number, and the cells it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    pub id: u32,
    pub columns: usize,
    pub rows: usize,
}

/// Where the pictures of a note come from, in a terminal that draws them. `None` for one
/// that is not here, or not yet: it is named instead.
pub trait Gallery {
    /// No wider than `width` and, if `rows` is given, no taller than that.
    fn image(&mut self, address: &str, width: usize, rows: Option<usize>) -> Option<Placed>;
    fn diagram(&mut self, source: &str, width: usize) -> Option<Placed>;
}

/// What a link or a box is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Goes {
    /// To the note named between the brackets, with the heading if there is one.
    Wiki(String),
    /// To an address, as it is written in the note.
    Address(String),
    /// It is the box of the item whose marker begins here in the note.
    Box(usize),
    /// It is the heading that begins here, which can be folded.
    Heading(usize),
    /// To these words, which are marked in the text of a saved page.
    Passage(String),
    /// It is this code, which can be copied.
    Code(String),
    /// It is the diagram that this draws, which has a page of its own.
    Diagram(String),
    /// It is the image at this address, which can be saved.
    Image(String),
}

/// A run of text in one style, and where it is in the note.
#[derive(Clone, Debug)]
struct Piece {
    text: String,
    style: Style,
    at: usize,
    /// The link it is part of.
    link: Option<usize>,
}

/// Something that what is inside it is set in from: a list item, a quotation.
struct Inset {
    /// What stands before its first line, until that is drawn.
    first: Option<Vec<Span<'static>>>,
    rest: Vec<Span<'static>>,
    /// The box that its first line begins with.
    ticks: Option<usize>,
}

#[derive(Default)]
struct Table {
    alignments: Vec<Alignment>,
    rows: Vec<Vec<Vec<Piece>>>,
    at: Vec<usize>,
}

struct Renderer<'a> {
    look: &'a Look,
    pictures: Option<&'a mut (dyn Gallery + 'a)>,
    width: usize,
    out: Vec<Drawn>,
    insets: Vec<Inset>,
    /// The text of the paragraph, heading or cell being read.
    line: Vec<Piece>,
    styles: Vec<Style>,
    /// For each list that is open, the number of its next item, if it has numbers.
    lists: Vec<Option<u64>>,
    /// A blank line is owed before the next block.
    gap: bool,
    /// How many lines there were when the note's title had been drawn.
    titled: Option<usize>,
    /// Where each quotation that is open begins: its first line, how far in it is set, and
    /// what is behind it.
    cards: Vec<(usize, usize, Option<Style>)>,
    table: Option<Table>,
    code: Option<Vec<(String, usize)>>,
    /// The language its fence names.
    language: String,
    /// The code is a diagram, which begins here.
    diagram: Option<usize>,
    html: Option<(String, usize)>,
    /// How many links and images the text is inside.
    linked: usize,
    /// The links and boxes so far, and the link the text is inside.
    goes: Vec<Goes>,
    link: Option<usize>,
    /// Between the marks of a highlight.
    highlighted: bool,
    /// In a wiki link with no words of its own, which shows what it goes to.
    bare: bool,
    images: Vec<(String, usize)>,
    tags: Vec<Range<usize>>,
    /// Where a card that has been drawn ends in the note, which is not drawn again as text.
    carded: usize,
}

/// The card of a web page or a video, as a note has it (`core::clip`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preview {
    pub title: String,
    /// The address of its picture, as it is written.
    picture: Option<String>,
    card: clip::Card,
}

/// The card that a line of a note is, if it is one and nothing more. What is one is as the
/// app has it: a picture with a link round it, or for a page with no picture a link, whose
/// title says so.
pub fn preview(line: &str) -> Option<Preview> {
    if !line.starts_with('[') {
        return None;
    }
    let mut events = Parser::new_ext(line.trim_end(), options());
    let (
        Some(Event::Start(Tag::Paragraph)),
        Some(Event::Start(Tag::Link {
            dest_url, title, ..
        })),
    ) = (events.next(), events.next())
    else {
        return None;
    };
    let card = clip::card(&dest_url, &title)?;
    let (mut words, mut picture, mut in_picture) = (String::new(), None, false);
    loop {
        match events.next()? {
            Event::Start(Tag::Image { dest_url, .. }) if picture.is_none() && words.is_empty() => {
                picture = Some(dest_url.into_string());
                in_picture = true;
            }
            Event::End(TagEnd::Image) => in_picture = false,
            Event::End(TagEnd::Link) => break,
            // Words beside the picture make it something else.
            Event::Text(text) | Event::Code(text) if in_picture || picture.is_none() => {
                words.push_str(&text);
            }
            Event::Start(Tag::Emphasis | Tag::Strong)
            | Event::End(TagEnd::Emphasis | TagEnd::Strong) => {}
            _ => return None,
        }
    }
    let ends = matches!(events.next(), Some(Event::End(TagEnd::Paragraph)));
    if !ends || events.next().is_some() || (card.is_video && picture.is_none()) {
        return None;
    }
    Some(Preview {
        title: if words.trim().is_empty() {
            card.address.clone()
        } else {
            words
        },
        picture,
        card,
    })
}

/// How wide the picture of a card may be, and how tall: a page's, and a video's.
const PAGE_PICTURE: (usize, usize) = (28, 8);
const VIDEO_PICTURE: (usize, usize) = (44, 13);
/// How wide a card is before it has room for a picture beside its words.
const PICTURED: usize = 44;

/// Draws a card `width` wide: its picture at the left, and beside it the title, what the page
/// says it is about, and where it is. It is as tall as it needs, or no taller than `rows`.
pub fn card(
    preview: &Preview,
    width: usize,
    rows: Option<usize>,
    look: &Look,
    pictures: Option<&mut (dyn Gallery + '_)>,
) -> Vec<Vec<Span<'static>>> {
    let ground = Style {
        bg: look.block.bg,
        ..Style::new()
    };
    let on = |style: Style| Style {
        bg: ground.bg,
        ..style
    };
    let (widest, tallest) = if preview.card.is_video {
        VIDEO_PICTURE
    } else {
        PAGE_PICTURE
    };
    let tallest = rows.unwrap_or(tallest);
    let placed = (width >= PICTURED && tallest >= 3)
        .then_some(preview.picture.as_deref())
        .flatten()
        .zip(pictures)
        .and_then(|(address, from)| from.image(address, widest.min(width * 2 / 5), Some(tallest)));
    // With no colour behind it, a bar says that it is one thing.
    let edge = if ground.bg.is_some() { " " } else { "▎" };
    let set_in = placed.map_or(1, |placed| placed.columns + 2);
    let room = width.saturating_sub(set_in + 1).max(1);
    let wrapped = |text: &str, style: Style, most: usize| -> Vec<Vec<Span<'static>>> {
        let piece = |text: &str| {
            [Piece {
                text: text.to_owned(),
                style: on(style),
                at: 0,
                link: None,
            }]
        };
        let lines = fold(&piece(text), room);
        let last = most
            .checked_sub(1)
            .and_then(|last| lines.get(last))
            .map(|line| line.at);
        let too_many = lines.len() > most;
        let mut lines: Vec<_> = lines
            .into_iter()
            .take(most)
            .map(|line| line.spans)
            .collect();
        if let (true, Some(at), Some(line)) = (too_many, last, lines.last_mut()) {
            *line = shorten(&piece(&text[at..]), room).spans;
        }
        lines
    };
    let most = rows.unwrap_or(tallest.max(5));
    let mut words = wrapped(&preview.title, look.strong, if most >= 5 { 2 } else { 1 });
    let spare = most.saturating_sub(words.len() + 1);
    words.extend(wrapped(&preview.card.about, look.secondary, spare.min(3)));
    let beside = |line: &mut Vec<Span<'static>>, text: &str, style: Style| {
        let left = room.saturating_sub(wide(line) + 2);
        if left > 10 && !text.is_empty() {
            let text = Piece {
                text: text.to_owned(),
                style: on(style),
                at: 0,
                link: None,
            };
            line.push(Span::styled("  ", ground));
            line.extend(shorten(&[text], left).spans);
        }
    };
    if most > 1 {
        let mut place = wrapped(&preview.card.detail, look.link, 1);
        // With no line for it, what it is about is beside where it is.
        if let (0, Some(line)) = (spare, place.last_mut()) {
            beside(line, &preview.card.about, look.muted);
        }
        words.extend(place);
    } else if let Some(line) = words.last_mut() {
        beside(line, &preview.card.detail, look.link);
    }
    let tall = words.len().max(placed.map_or(0, |placed| placed.rows));
    let mut words = words.into_iter();
    (0..tall)
        .map(|row| {
            let mut line = Vec::new();
            match placed {
                Some(placed) if row < placed.rows => {
                    line.push(row_of(placed, row));
                    line.push(Span::styled("  ", ground));
                }
                Some(placed) => line.push(Span::styled(" ".repeat(placed.columns + 2), ground)),
                None => line.push(Span::styled(edge, on(look.rule))),
            }
            line.extend(words.next().unwrap_or_default());
            let left = width.saturating_sub(wide(&line));
            line.push(Span::styled(" ".repeat(left), ground));
            line
        })
        .collect()
}

/// Where the addresses of web pages are in some text, without what ends a sentence.
fn addresses(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find("http") {
        let start = from + at;
        let rest = &text[start..];
        let length = rest
            .find(|c: char| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '"'))
            .unwrap_or(rest.len());
        let mut address = &rest[..length];
        loop {
            let open = address.matches('(').count() < address.matches(')').count();
            let ends = |c: char| ".,:;!?'’”*_~]".contains(c) || (c == ')' && open);
            match address.strip_suffix(ends) {
                Some(shorter) => address = shorter,
                None => break,
            }
        }
        let after = address
            .strip_prefix("https://")
            .or_else(|| address.strip_prefix("http://"));
        let begins = !text[..start].ends_with(char::is_alphanumeric);
        if begins && after.is_some_and(|after| after.starts_with(char::is_alphanumeric)) {
            found.push(start..start + address.len());
            from = start + address.len();
        } else {
            from = start + "http".len();
        }
    }
    found
}

fn options() -> Options {
    Options::ENABLE_WIKILINKS
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
        | Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_MATH
        | Options::ENABLE_GFM
}

/// Draws `note` in a column `width` cells wide.
pub fn render<'a>(
    note: &str,
    width: usize,
    look: &'a Look,
    pictures: Option<&'a mut (dyn Gallery + 'a)>,
) -> Vec<Drawn> {
    // A byte order mark would hide the front matter from the parser.
    let shift = note.len() - note.trim_start_matches('\u{feff}').len();
    let body = &note[shift..];
    let mut renderer = Renderer {
        look,
        pictures,
        width,
        out: Vec::new(),
        insets: Vec::new(),
        line: Vec::new(),
        styles: vec![look.text],
        lists: Vec::new(),
        gap: false,
        titled: None,
        cards: Vec::new(),
        table: None,
        code: None,
        language: String::new(),
        diagram: None,
        html: None,
        linked: 0,
        goes: Vec::new(),
        link: None,
        highlighted: false,
        bare: false,
        images: Vec::new(),
        tags: tags::find(body).into_iter().map(|tag| tag.range).collect(),
        carded: 0,
    };
    renderer.front_matter(body);
    let mut in_front_matter = false;
    let events = marker::events(body, Parser::new_ext(body, options()).into_offset_iter());
    for (event, range) in TextMergeWithOffset::new(events.into_iter()) {
        match event {
            Event::Start(Tag::MetadataBlock(_)) => in_front_matter = true,
            Event::End(TagEnd::MetadataBlock(_)) => in_front_matter = false,
            _ if in_front_matter => {}
            event => renderer.event(event, range, body),
        }
    }
    renderer.flush();
    for drawn in &mut renderer.out {
        drawn.at += shift;
        for (_, at) in &mut drawn.seams {
            *at = at.map(|at| at + shift);
        }
        for mark in &mut drawn.marks {
            if let Goes::Box(at) | Goes::Heading(at) = &mut mark.goes {
                *at += shift;
            }
        }
    }
    renderer.out
}

/// As [`render`], with the notes that `note` shows drawn in it.
pub fn render_with<'a>(
    note: &str,
    embeds: &Embeds,
    width: usize,
    look: &'a Look,
    pictures: Option<&'a mut (dyn Gallery + 'a)>,
) -> Vec<Drawn> {
    let whole = embed::expand(note, embeds);
    let mut lines = render(&whole.text, width, look, pictures);
    for line in &mut lines {
        line.at = whole.to_note(line.at);
        // A box in a note that is shown in this one is ticked in its own.
        line.marks.retain_mut(|mark| match &mut mark.goes {
            Goes::Box(at) => {
                let shown = whole.quotes.iter().any(|(quote, _)| quote.contains(at));
                *at = whole.to_note(*at);
                !shown
            }
            _ => true,
        });
        // What is in the other note is not in this one.
        for (_, at) in &mut line.seams {
            *at = at.filter(|at| !whole.quotes.iter().any(|(quote, _)| quote.contains(at)));
            *at = at.map(|at| whole.to_note(at));
        }
    }
    lines
}

/// The last line that begins at or before `at` in the note.
pub fn line_at(lines: &[Drawn], at: usize) -> usize {
    lines
        .partition_point(|drawn| drawn.at <= at)
        .saturating_sub(1)
}

/// Makes each heading that has something under it one that can be folded, and takes out what
/// is under those that are. `sections` and `folded` are `core::folds`' for the note.
pub fn fold_headings(
    lines: Vec<Drawn>,
    sections: &[Section],
    folded: &BTreeSet<Folded>,
    look: &Look,
) -> Vec<Drawn> {
    let hidden = folds::hidden(sections, folded);
    let is_hidden = |at: usize| hidden.iter().any(|hidden| folds::holds(hidden, at));
    // A line with nothing on it goes with what is under it, so that one that is folded has
    // the room before the next heading, and no more.
    let is_blank = |drawn: &Drawn| {
        drawn
            .line
            .spans
            .iter()
            .all(|span| span.content.trim().is_empty())
    };
    let mut keep = vec![true; lines.len()];
    let mut under = None;
    for (at, drawn) in lines.iter().enumerate().rev() {
        let kept = match under {
            Some(under) if is_blank(drawn) => under,
            _ => !is_hidden(drawn.at),
        };
        (keep[at], under) = (kept, Some(kept));
    }
    let mut left = sections.iter().peekable();
    let mut numbers: HashMap<usize, usize> = HashMap::new();
    let mut count = 0;
    let mut out = Vec::new();
    for (mut drawn, keep) in lines.into_iter().zip(keep) {
        while left
            .next_if(|section| section.heading.end <= drawn.at)
            .is_some()
        {}
        let on = left.next_if(|section| section.heading.contains(&drawn.at));
        // The numbers go on from what is hidden, so that folding changes none above it.
        let heading = on.map(|section| {
            count += 1;
            (count - 1, section)
        });
        for mark in &mut drawn.marks {
            mark.nth = *numbers.entry(mark.nth).or_insert_with(|| {
                count += 1;
                count - 1
            });
        }
        if !keep {
            continue;
        }
        if let Some((nth, section)) = heading {
            if folded.contains(&section.key) {
                drawn.begin_with(Span::styled("▸ ", look.secondary));
            }
            drawn.marks.insert(
                0,
                Mark {
                    cells: 0..drawn.line.width(),
                    nth,
                    goes: Goes::Heading(section.heading.start),
                },
            );
        }
        out.push(drawn);
    }
    out
}

impl Drawn {
    /// Puts something before the whole line that is not in the note.
    fn begin_with(&mut self, span: Span<'static>) {
        let (cells, bytes) = (span.content.width(), span.content.len());
        self.line.spans.insert(0, span);
        for mark in &mut self.marks {
            mark.cells = mark.cells.start + cells..mark.cells.end + cells;
        }
        for (from, _) in &mut self.seams {
            *from += bytes;
        }
        self.seams.insert(0, (0, None));
    }
}

/// What a line is as plain text, for a test or a terminal with no styles.
#[cfg(test)]
pub fn plain(drawn: &[Drawn]) -> Vec<String> {
    drawn
        .iter()
        .map(|drawn| drawn.line.to_string().trim_end().to_owned())
        .collect()
}

fn callout(kind: BlockQuoteKind) -> Callout {
    match kind {
        BlockQuoteKind::Note => Callout::Note,
        BlockQuoteKind::Tip => Callout::Tip,
        BlockQuoteKind::Important => Callout::Important,
        BlockQuoteKind::Warning => Callout::Warning,
        BlockQuoteKind::Caution => Callout::Caution,
    }
}

/// The text of some HTML without its tags and comments.
fn without_tags(html: &str) -> String {
    let mut text = String::new();
    let mut rest = html;
    while let Some(open) = rest.find('<') {
        text.push_str(&rest[..open]);
        let (end, skip) = if rest[open..].starts_with("<!--") {
            ("-->", 3)
        } else {
            (">", 1)
        };
        match rest[open..].find(end) {
            Some(close) => rest = &rest[open + close + skip..],
            None => return text,
        }
    }
    text.push_str(rest);
    text
}

/// The last part of an address, which names a file.
fn file_name(address: &str) -> String {
    let address = address.split(['?', '#']).next().unwrap_or_default();
    let name = address.trim_end_matches('/').rsplit('/').next();
    russmd_core::reading::percent_decode(name.unwrap_or_default())
}

fn wide(spans: &[Span<'_>]) -> usize {
    spans.iter().map(|span| span.content.width()).sum()
}

impl Renderer<'_> {
    fn event(&mut self, event: Event<'_>, range: Range<usize>, note: &str) {
        if range.start < self.carded && !matches!(event, Event::End(TagEnd::Paragraph)) {
            return;
        }
        match event {
            Event::Start(Tag::Paragraph) => {
                self.before_block();
                self.card(range, note);
            }
            Event::Start(tag) => self.start(tag, range),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => {
                if let Some((html, _)) = &mut self.html {
                    html.push_str(&text);
                } else if let Some(code) = &mut self.code {
                    code.push((text.into_string(), range.start));
                } else if let Some((target, heading)) = text.split_once('#').filter(|_| self.bare) {
                    // A heading in a note is said as the app says it, and not by its mark.
                    let style = self.style();
                    self.push(target.trim_end(), style, range.start);
                    let mark = range.start + target.len();
                    if !target.trim().is_empty() {
                        self.push(" › ", style, mark);
                    }
                    let gap = heading.len() - heading.trim_start().len();
                    self.push(heading.trim_start(), style, mark + 1 + gap);
                } else {
                    self.words(&text, range, note);
                }
            }
            Event::Code(text) | Event::InlineMath(text) | Event::DisplayMath(text) => {
                let style = self.style().patch(self.look.code);
                self.push(&text, style, range.start);
            }
            Event::Html(html) => {
                if let Some((text, _)) = &mut self.html {
                    text.push_str(&html);
                }
            }
            Event::InlineHtml(html) => {
                if html.to_ascii_lowercase().starts_with("<br") {
                    self.push("\n", self.style(), range.start);
                } else if let Some(opens) = marker::tag(&html) {
                    self.highlighted = opens;
                }
            }
            Event::FootnoteReference(name) => {
                self.push(&format!("[^{name}]"), self.look.muted, range.start);
            }
            // After a picture the text begins on a line of its own.
            Event::SoftBreak if self.line.is_empty() => {}
            Event::SoftBreak => self.push(" ", self.style(), range.start),
            Event::HardBreak => self.push("\n", self.style(), range.start),
            Event::Rule => {
                self.before_block();
                let rule = Span::styled("─".repeat(self.inner()), self.look.rule);
                self.draw(vec![rule], range.start);
                self.gap = true;
            }
            Event::TaskListMarker(done) => {
                // The box takes the place of the item's bullet.
                let (mark, style) = if done {
                    ("☑ ", self.look.ticked)
                } else {
                    ("☐ ", self.look.muted)
                };
                let nth = self.goes.len();
                if let Some(inset) = self.insets.last_mut()
                    && let Some(first) = &mut inset.first
                {
                    *first = vec![Span::styled(mark, style)];
                    inset.ticks = Some(nth);
                    self.goes.push(Goes::Box(range.start));
                }
                if done && let Some(style) = self.styles.last_mut() {
                    *style = self.look.done;
                }
            }
        }
    }

    fn start(&mut self, tag: Tag<'_>, range: Range<usize>) {
        match tag {
            Tag::Heading { level, .. } => {
                let under_title = self.titled == Some(self.out.len());
                self.before_block();
                // A section stands apart from the one before it, on a page that has room.
                if self.look.filled
                    && level == HeadingLevel::H2
                    && self.insets.is_empty()
                    && !self.out.is_empty()
                    && !under_title
                {
                    self.gap = true;
                    self.before_block();
                }
                // There is one size of type, so the smaller ones are quieter.
                let style = match level {
                    HeadingLevel::H1 | HeadingLevel::H2 | HeadingLevel::H3 => self.look.strong,
                    HeadingLevel::H4 | HeadingLevel::H5 => {
                        self.look.secondary.add_modifier(Modifier::BOLD)
                    }
                    HeadingLevel::H6 => self.look.muted.add_modifier(Modifier::BOLD),
                };
                self.styles.push(style);
            }
            Tag::BlockQuote(kind) => {
                self.before_block();
                let kind = kind.map(callout);
                let style = kind.map_or(self.look.muted, |kind| self.look.callout(kind));
                let set_in = self.insets.iter().map(|inset| wide(&inset.rest)).sum();
                let wash = kind.and_then(|kind| self.look.wash(kind));
                self.cards.push((self.out.len(), set_in, wash));
                self.insets.push(Inset {
                    first: None,
                    rest: vec![Span::styled("▎ ", style)],
                    ticks: None,
                });
                if let Some(kind) = kind {
                    let label = style.add_modifier(Modifier::BOLD);
                    self.draw(vec![Span::styled(kind.label(), label)], range.start);
                }
            }
            Tag::CodeBlock(kind) => {
                self.before_block();
                self.code = Some(Vec::new());
                self.language.clear();
                if let CodeBlockKind::Fenced(info) = kind {
                    let named = info.split([' ', '\t', ',', '{']).next();
                    self.language.push_str(named.unwrap_or_default());
                    if named == Some(russmd_core::reading::MERMAID) {
                        self.diagram = Some(range.start);
                    }
                }
            }
            Tag::HtmlBlock => self.html = Some((String::new(), range.start)),
            Tag::List(first) => {
                if self.lists.is_empty() {
                    self.before_block();
                } else {
                    self.flush();
                    self.gap = false;
                }
                self.lists.push(first);
            }
            Tag::Item => {
                self.flush();
                self.gap = false;
                let mark = match self.lists.last_mut() {
                    Some(Some(number)) => {
                        let mark = format!("{number}. ");
                        *number += 1;
                        mark
                    }
                    _ => "• ".to_owned(),
                };
                self.insets.push(Inset {
                    rest: vec![Span::raw(" ".repeat(mark.width()))],
                    first: Some(vec![Span::styled(mark, self.look.muted)]),
                    ticks: None,
                });
                // Not the style it is in: an open item under a done one is not done.
                self.styles.push(self.look.text);
            }
            Tag::FootnoteDefinition(name) => {
                self.before_block();
                let mark = format!("[^{name}] ");
                self.insets.push(Inset {
                    rest: vec![Span::raw(" ".repeat(mark.width()))],
                    first: Some(vec![Span::styled(mark, self.look.muted)]),
                    ticks: None,
                });
            }
            Tag::Table(alignments) => {
                self.before_block();
                self.table = Some(Table {
                    alignments,
                    ..Table::default()
                });
            }
            Tag::TableHead | Tag::TableRow => {
                if let Some(table) = &mut self.table {
                    table.rows.push(Vec::new());
                    table.at.push(range.start);
                }
            }
            Tag::Emphasis => self.with(Modifier::ITALIC),
            Tag::Strong => self.with(Modifier::BOLD),
            Tag::Strikethrough => self.with(Modifier::CROSSED_OUT),
            Tag::Link {
                link_type,
                dest_url,
                ..
            } => {
                self.linked += 1;
                self.link = Some(self.goes.len());
                let has_words = LinkType::WikiLink { has_pothole: true };
                self.bare =
                    matches!(link_type, LinkType::WikiLink { .. }) && link_type != has_words;
                self.goes.push(match link_type {
                    LinkType::WikiLink { .. } => Goes::Wiki(dest_url.into_string()),
                    LinkType::Email => Goes::Address(format!("mailto:{dest_url}")),
                    _ => Goes::Address(dest_url.into_string()),
                });
                self.styles.push(self.style().patch(self.look.link));
            }
            Tag::Image { dest_url, .. } => {
                self.linked += 1;
                self.images.push((dest_url.into_string(), self.line.len()));
                self.styles.push(self.look.muted);
                self.push("[", self.look.muted, range.start);
            }
            _ => {}
        }
    }

    /// Draws the card that a paragraph begins with, if it does, on a page. Text on the line
    /// under one is a paragraph of its own, as in the app.
    fn card(&mut self, range: Range<usize>, note: &str) {
        let Some(line) = note.get(range.clone()).and_then(|text| text.lines().next()) else {
            return;
        };
        if !self.look.filled || self.table.is_some() {
            return;
        }
        let Some(found) = preview(line) else {
            return;
        };
        let width = self.inner();
        let pictures = self
            .pictures
            .as_mut()
            .map(|from| &mut **from as &mut dyn Gallery);
        let rows = card(&found, width, None, self.look, pictures);
        let nth = self.goes.len();
        self.goes.push(Goes::Address(found.card.address));
        for row in rows {
            self.draw_linked(row, range.start, &[(nth, 0..width)], Vec::new());
        }
        self.carded = range.start + line.len();
        if range.end > self.carded + 1 {
            self.gap = true;
            self.before_block();
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => {
                self.highlighted = false;
                self.flush();
                self.gap = true;
            }
            TagEnd::Heading(level) => {
                self.highlighted = false;
                self.styles.pop();
                self.flush();
                // The title stands apart; what is under any other heading is close to it.
                self.gap = level == HeadingLevel::H1;
                self.titled = self.gap.then_some(self.out.len());
            }
            TagEnd::BlockQuote(_) | TagEnd::FootnoteDefinition => {
                self.flush();
                self.insets.pop();
                if matches!(tag, TagEnd::BlockQuote(_))
                    && let Some((from, set_in, Some(wash))) = self.cards.pop()
                {
                    for drawn in &mut self.out[from..] {
                        lay_on_card(&mut drawn.line, set_in, self.width, wash, self.look);
                    }
                }
                self.gap = true;
            }
            TagEnd::CodeBlock => self.code_block(),
            TagEnd::HtmlBlock => {
                if let Some((html, at)) = self.html.take() {
                    let text = without_tags(&html);
                    let text = text.trim();
                    if !text.is_empty() {
                        self.before_block();
                        self.push(text, self.look.text, at);
                        self.flush();
                        self.gap = true;
                    }
                }
            }
            TagEnd::List(_) => {
                self.lists.pop();
                self.gap = self.lists.is_empty();
            }
            TagEnd::Item => {
                self.flush();
                // An item with nothing in it still has its mark.
                if self
                    .insets
                    .last()
                    .is_some_and(|inset| inset.first.is_some())
                {
                    let at = self.out.last().map_or(0, |drawn| drawn.at);
                    self.draw(Vec::new(), at);
                }
                self.insets.pop();
                self.styles.pop();
            }
            TagEnd::TableCell => {
                self.highlighted = false;
                let cell = std::mem::take(&mut self.line);
                if let Some(row) = self.table.as_mut().and_then(|table| table.rows.last_mut()) {
                    row.push(cell);
                }
            }
            TagEnd::Table => {
                if let Some(table) = self.table.take() {
                    self.table(table);
                }
                self.gap = true;
            }
            TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough => {
                self.styles.pop();
            }
            TagEnd::Link => {
                self.bare = false;
                self.linked = self.linked.saturating_sub(1);
                self.link = None;
                self.styles.pop();
            }
            TagEnd::Image => {
                self.linked = self.linked.saturating_sub(1);
                self.styles.pop();
                if let Some((address, from)) = self.images.pop()
                    && let goes = self.saves(&address)
                    && !self.hang(&address, from, goes)
                {
                    let at = self.line.last().map_or(0, |piece| piece.at);
                    // Its description, and the file's name: that is all a terminal shows.
                    let described = self.line.len() > from + 1;
                    let name = file_name(&address);
                    let end = match (described, name.is_empty()) {
                        (true, false) => format!(", {name}]"),
                        (true, true) => "]".to_owned(),
                        (false, false) => format!("{name}]"),
                        (false, true) => "image]".to_owned(),
                    };
                    self.push(&end, self.look.muted, at);
                    let name = self.line.iter_mut().skip(from);
                    name.for_each(|piece| piece.link = piece.link.or(goes));
                }
            }
            _ => {}
        }
    }

    /// The image that has just been read as something to go to, if it is one that can be
    /// saved: a file, and not in a link, which is what it is there for, or in a table.
    fn saves(&mut self, address: &str) -> Option<usize> {
        let is_file = !address.contains("://") && !address.starts_with("data:");
        (is_file && self.linked == 0 && self.link.is_none() && self.table.is_none())
            .then(|| self.goes_to(Goes::Image(address.to_owned())))
    }

    fn goes_to(&mut self, goes: Goes) -> usize {
        self.goes.push(goes);
        self.goes.len() - 1
    }

    // ----- Text ------------------------------------------------------------------------------

    fn style(&self) -> Style {
        let style = self.styles.last().copied().unwrap_or(self.look.text);
        if self.highlighted {
            style.patch(self.look.highlight)
        } else {
            style
        }
    }

    fn with(&mut self, modifier: Modifier) {
        self.styles.push(self.style().add_modifier(modifier));
    }

    /// Running text, with its tags marked and its emoji shown.
    fn words(&mut self, text: &str, range: Range<usize>, note: &str) {
        let style = self.style();
        // Where the parser gives the text as something other than what was written, as it
        // does an escaped mark, there is no telling where a tag in it is.
        let written = note.get(range.clone()).unwrap_or_default();
        if self.linked > 0 || written != text {
            self.push_written(text, written, style, range.start);
            return;
        }
        let inside: Vec<Range<usize>> = self
            .tags
            .iter()
            .filter(|tag| range.start <= tag.start && tag.end <= range.end)
            .cloned()
            .collect();
        // An address by itself is followed like any other link.
        let written = addresses(text).into_iter();
        let written = written.map(|part| range.start + part.start..range.start + part.end);
        let mut marked: Vec<(Range<usize>, bool)> = written.map(|part| (part, true)).collect();
        let within = |tag: &Range<usize>| {
            let mut addresses = marked.iter();
            addresses.any(|(part, _)| part.start < tag.end && tag.start < part.end)
        };
        let free: Vec<_> = inside.into_iter().filter(|tag| !within(tag)).collect();
        marked.extend(free.into_iter().map(|tag| (tag, false)));
        marked.sort_by_key(|(part, _)| part.start);
        let mut from = range.start;
        for (part, address) in marked {
            self.push_shown(&note[from..part.start], style, from);
            let written = &note[part.clone()];
            if address {
                self.link = Some(self.goes.len());
                self.goes.push(Goes::Address(written.to_owned()));
                self.push(written, style.patch(self.look.link), part.start);
                self.link = None;
            } else {
                self.push(written, style.patch(self.look.tag), part.start);
            }
            from = part.end;
        }
        self.push_shown(&note[from..range.end], style, from);
    }

    /// Text as the note has it, with its emoji shown. What is on each side of one is a piece
    /// of its own, so that where it was written is known.
    fn push_shown(&mut self, text: &str, style: Style, at: usize) {
        let mut from = 0;
        for (place, emoji) in emoji::find(text) {
            self.push(&text[from..place.start], style, at + from);
            self.push(emoji, style, at + place.start);
            from = place.end;
        }
        self.push(&text[from..], style, at + from);
    }

    /// The same for text that the parser gives as something other than what was `written`,
    /// which is in parts: what is between two escaped marks or named letters.
    fn push_written(&mut self, text: &str, written: &str, style: Style, at: usize) {
        for (part, from) in in_parts(text, written) {
            self.push_shown(part, style, at + from);
        }
    }

    fn push(&mut self, text: &str, style: Style, at: usize) {
        if !text.is_empty() {
            self.line.push(Piece {
                text: text.to_owned(),
                style,
                at,
                link: self.link,
            });
        }
    }

    /// The tags in the front matter, and its other fields below them.
    fn front_matter(&mut self, note: &str) {
        let mut row = Vec::new();
        for name in tags::front_matter(note) {
            if !row.is_empty() {
                row.push(Span::raw(" "));
            }
            row.push(Span::styled(format!("#{name}"), self.look.tag));
        }
        if !row.is_empty() {
            self.draw(row, 0);
            self.gap = true;
        }
        let fields = front_matter::fields(note);
        // The names are as wide as the widest of them, so that the values line up, and
        // never take more than a third of the page.
        let names = fields
            .iter()
            .map(|field| visible(&field.name).width())
            .max()
            .unwrap_or(0)
            .min(self.inner() / 3);
        // None of it says where it is from: it is not where it is in the note.
        let piece = |text: &str, style| Piece {
            text: visible(text),
            style,
            at: 0,
            link: None,
        };
        for field in &fields {
            if !field.name.is_empty() {
                let name = piece(&field.name, self.look.muted);
                let mut name = shorten(&[name], names).spans;
                name.push(Span::raw(
                    " ".repeat((names + 2).saturating_sub(wide(&name))),
                ));
                self.insets.push(Inset {
                    first: Some(name),
                    rest: vec![Span::raw(" ".repeat(names + 2))],
                    ticks: None,
                });
            }
            let shown = field.value.shown();
            let style = self.look.secondary;
            if shown.trim().is_empty() {
                // A field with nothing in it still has its line.
                self.draw(Vec::new(), 0);
            } else if matches!(field.value, Value::Source(_)) {
                let width = self.inner();
                for line in shown.lines().flat_map(|line| cut(line, width)) {
                    self.draw(vec![Span::styled(line, style)], 0);
                }
            } else {
                for laid in fold(&[piece(&shown, style)], self.inner()) {
                    self.draw(laid.spans, 0);
                }
            }
            if !field.name.is_empty() {
                self.insets.pop();
            }
            self.gap = true;
        }
    }

    // ----- Lines -----------------------------------------------------------------------------

    /// How wide what is inside every inset can be.
    fn inner(&self) -> usize {
        let taken: usize = self.insets.iter().map(|inset| wide(&inset.rest)).sum();
        self.width.saturating_sub(taken).max(NARROWEST)
    }

    fn before_block(&mut self) {
        self.flush();
        if std::mem::take(&mut self.gap) {
            let line: Vec<Span<'static>> = self
                .insets
                .iter()
                .filter(|inset| inset.first.is_none())
                .flat_map(|inset| inset.rest.clone())
                .collect();
            let at = self.out.last().map_or(0, |drawn| drawn.at);
            self.out.push(Drawn {
                line: Line::from(line),
                at,
                marks: Vec::new(),
                seams: Vec::new(),
            });
        }
    }

    fn draw(&mut self, spans: Vec<Span<'static>>, at: usize) {
        self.draw_linked(spans, at, &[], Vec::new());
    }

    /// Draws a line that has links in it, each by its number and the cells it is in. `seams`
    /// says where its text is from, as in [`Drawn`].
    fn draw_linked(
        &mut self,
        spans: Vec<Span<'static>>,
        at: usize,
        links: &[Linked],
        mut seams: Vec<(usize, Option<usize>)>,
    ) {
        let mut line = Vec::new();
        let mut marks = Vec::new();
        for inset in &mut self.insets {
            let from = wide(&line);
            let first = inset.first.take();
            if first.is_some()
                && let Some(nth) = inset.ticks
            {
                marks.push((nth, from..from + first.as_deref().map_or(0, wide)));
            }
            line.extend(first.unwrap_or_else(|| inset.rest.clone()));
        }
        let from = wide(&line);
        marks.extend(
            links
                .iter()
                .map(|(nth, cells)| (*nth, from + cells.start..from + cells.end)),
        );
        let before: usize = line.iter().map(|span: &Span<'_>| span.content.len()).sum();
        for (from, _) in &mut seams {
            *from += before;
        }
        line.extend(spans);
        // What a card puts after it is not of the note.
        if !seams.is_empty() {
            seams.push((line.iter().map(|span| span.content.len()).sum(), None));
        }
        self.out.push(Drawn {
            line: Line::from(line),
            at,
            seams,
            marks: marks
                .into_iter()
                .filter_map(|(nth, cells)| {
                    let goes = self.goes.get(nth)?.clone();
                    Some(Mark { cells, nth, goes })
                })
                .collect(),
        });
    }

    /// Draws the text that has been read, folded to the column.
    fn flush(&mut self) {
        // A cell's text is kept for its table.
        if self.line.is_empty() || self.table.is_some() {
            return;
        }
        let pieces = std::mem::take(&mut self.line);
        for laid in fold(&pieces, self.inner()) {
            self.draw_linked(laid.spans, laid.at, &laid.links, laid.seams);
        }
    }

    /// Draws the image whose name is the line's from `from` on, in its place. `false` if it
    /// is not here to be drawn, and in a table, where a line is one of text.
    fn hang(&mut self, address: &str, from: usize, goes: Option<usize>) -> bool {
        let width = self.inner();
        if self.table.is_some() {
            return false;
        }
        let pictures = self.pictures.as_mut();
        let Some(placed) = pictures.and_then(|from| from.image(address, width, None)) else {
            return false;
        };
        let mut name = self.line.split_off(from.min(self.line.len()));
        let at = name.first().map_or(0, |piece| piece.at);
        if self.line.iter().all(|piece| piece.text.trim().is_empty()) {
            self.line.clear();
        }
        self.flush();
        self.picture(placed, at, self.link.or(goes));
        // The card of a page says which page it is. The first piece is the bracket.
        if self.link.is_some() && name.len() > 1 {
            self.line = name.split_off(1);
            self.push("\n", self.look.muted, at);
        }
        true
    }

    fn picture(&mut self, placed: Placed, at: usize, link: Option<usize>) {
        let links: Vec<Linked> = link
            .map(|link| (link, 0..placed.columns))
            .into_iter()
            .collect();
        for row in 0..placed.rows {
            self.draw_linked(vec![row_of(placed, row)], at, &links, Vec::new());
        }
    }

    fn code_block(&mut self) {
        let Some(code) = self.code.take() else {
            return;
        };
        let width = self.inner();
        let mut label = visible(&self.language);
        let mut written: String = code.iter().map(|(text, _)| text.as_str()).collect();
        let is_diagram = self.diagram.is_some();
        // What a block has in its corner in the app. A command prints it and has no keys.
        let goes = self.look.filled.then(|| {
            if is_diagram {
                return self.goes_to(Goes::Diagram(written.clone()));
            }
            written.truncate(written.trim_end_matches(['\n', '\r']).len());
            self.goes_to(Goes::Code(written.clone()))
        });
        if let Some(at) = self.diagram.take() {
            let pictures = self.pictures.as_mut();
            if let Some(placed) = pictures.and_then(|from| from.diagram(&written, width)) {
                self.picture(placed, at, goes);
                self.gap = true;
                return;
            }
            if self.look.filled {
                label = lang::common::diagram().to_owned();
            } else {
                self.draw(
                    vec![Span::styled(lang::common::diagram(), self.look.muted)],
                    at,
                );
            }
        }
        let room = width.saturating_sub(2).max(1);
        // The bar over the code, which says what it is in and has its button.
        if let Some(goes) = goes {
            let at = code.first().map_or_else(
                || self.out.last().map_or(0, |drawn| drawn.at),
                |(_, at)| *at,
            );
            let button = if is_diagram {
                lang::common::open()
            } else {
                lang::common::copy()
            };
            let left = room.saturating_sub(button.width() + 1);
            let label = cut(&label, left.max(1)).swap_remove(0);
            let fill = " ".repeat(left.saturating_sub(label.width()) + 1);
            let style = self.look.block.patch(self.look.muted);
            let from = 1 + label.width() + fill.width();
            let bar = vec![
                Span::styled(format!(" {label}{fill}"), style),
                Span::styled(button, self.look.block.patch(self.look.secondary)),
                Span::styled(" ", style),
            ];
            let cells = from..from + button.width();
            self.draw_linked(bar, at, &[(goes, cells)], Vec::new());
        }
        // The block as it will be shown, so that the colours are of what is drawn.
        let mut shown = String::new();
        let mut lines = Vec::new();
        for (text, start) in code {
            let mut at = start;
            for written in text.split_inclusive('\n') {
                let line = written.trim_end_matches(['\n', '\r']);
                let from = shown.len();
                // A tab is four cells, and what is after it is still where it was written.
                let mut seams = Vec::new();
                let mut place = 0;
                for part in line.split_inclusive('\t') {
                    seams.push((shown.len(), Some(at + place)));
                    shown.push_str(&visible(&part.replace('\t', "    ")));
                    if part.ends_with('\t') {
                        // The first of the four is the tab, and the others are nothing.
                        seams.push((shown.len() - 3, None));
                    }
                    place += part.len();
                }
                lines.push((from..shown.len(), at, seams));
                shown.push('\n');
                at += written.len();
            }
        }
        let colours = colouring::code(&self.language, &shown);
        let block = self.look.block;
        for (line, at, written) in lines {
            let mut from = line.start;
            for part in cut(&shown[line], room) {
                let end = from + part.len();
                // After the cell before the code, and to where the fill begins.
                let first = written.partition_point(|(place, _)| *place <= from);
                let mut seams: Vec<(usize, Option<usize>)> = written[first.saturating_sub(1)..]
                    .iter()
                    .take_while(|(place, _)| *place < end)
                    .map(|&(place, at)| {
                        let into = from.saturating_sub(place);
                        (1 + place.max(from) - from, at.map(|at| at + into))
                    })
                    .collect();
                seams.push((1 + end - from, None));
                let mut spans = vec![Span::styled(" ", block)];
                let first = colours.partition_point(|(range, _)| range.end <= from);
                for (range, colour) in colours[first..]
                    .iter()
                    .take_while(|(range, _)| range.start < end)
                {
                    let (start, stop) = (range.start.max(from), range.end.min(end));
                    if from < start {
                        spans.push(Span::styled(shown[from..start].to_owned(), block));
                    }
                    let style = block.patch(self.look.code_colour(*colour));
                    spans.push(Span::styled(shown[start..stop].to_owned(), style));
                    from = stop;
                }
                if from < end {
                    spans.push(Span::styled(shown[from..end].to_owned(), block));
                }
                if self.look.filled {
                    let fill = " ".repeat(room.saturating_sub(part.width()) + 1);
                    spans.push(Span::styled(fill, block));
                }
                self.draw_linked(spans, at, &[], seams);
                from = end;
            }
        }
        self.gap = true;
    }

    fn table(&mut self, table: Table) {
        let columns = table.rows.iter().map(Vec::len).max().unwrap_or(0);
        if columns == 0 {
            return;
        }
        let cell_width = |cell: &Vec<Piece>| -> usize {
            cell.iter().map(|piece| visible(&piece.text).width()).sum()
        };
        let mut widths: Vec<usize> = (0..columns)
            .map(|column| {
                table
                    .rows
                    .iter()
                    .filter_map(|row| row.get(column))
                    .map(cell_width)
                    .max()
                    .unwrap_or(0)
                    .max(1)
            })
            .collect();
        // The widest column gives way first, until the table fits or none can.
        let room = self.inner().saturating_sub(3 * (columns - 1));
        while widths.iter().sum::<usize>() > room {
            match widths.iter_mut().max() {
                Some(widest) if *widest > NARROWEST_CELL => *widest -= 1,
                _ => break,
            }
        }
        for (index, row) in table.rows.iter().enumerate() {
            let mut line = Vec::new();
            let mut links: Vec<Linked> = Vec::new();
            let mut seams = Vec::new();
            for (column, &width) in widths.iter().enumerate() {
                if column > 0 {
                    line.push(Span::styled(" │ ", self.look.rule));
                }
                let empty = Vec::new();
                let laid = shorten(row.get(column).unwrap_or(&empty), width);
                let (mut cell, in_cell) = (laid.spans, laid.links);
                if index == 0 {
                    for span in &mut cell {
                        span.style = span.style.add_modifier(Modifier::BOLD);
                    }
                }
                let spare = width.saturating_sub(wide(&cell));
                let before = match table.alignments.get(column) {
                    Some(Alignment::Right) => spare,
                    Some(Alignment::Center) => spare / 2,
                    _ => 0,
                };
                line.push(Span::raw(" ".repeat(before)));
                let bytes = |spans: &[Span<'_>]| -> usize {
                    spans.iter().map(|span| span.content.len()).sum()
                };
                let begins = bytes(&line);
                seams.extend(laid.seams.iter().map(|(from, at)| (begins + from, *at)));
                seams.push((begins + bytes(&cell), None));
                let from = wide(&line);
                links.extend(
                    in_cell
                        .into_iter()
                        .map(|(nth, cells)| (nth, from + cells.start..from + cells.end)),
                );
                line.extend(cell);
                line.push(Span::raw(" ".repeat(spare - before)));
            }
            let at = table.at.get(index).copied().unwrap_or(0);
            self.draw_linked(line, at, &links, seams);
            if index == 0 {
                let rule: Vec<String> = widths.iter().map(|&width| "─".repeat(width)).collect();
                self.draw(vec![Span::styled(rule.join("─┼─"), self.look.rule)], at);
            }
        }
    }
}

/// Puts a line of a callout on its card: from `from` cells in to the edge of the column. What
/// has a background of its own, as code does, keeps it.
fn lay_on_card(line: &mut Line<'static>, from: usize, width: usize, wash: Style, look: &Look) {
    let mut at = 0;
    for span in &mut line.spans {
        if at >= from && (span.style.bg.is_none() || span.style.bg == look.text.bg) {
            span.style = span.style.patch(wash);
        }
        at += span.content.width();
    }
    if at < width {
        line.spans.push(Span::styled(" ".repeat(width - at), wash));
    }
}

/// `text` without the characters a terminal would act on. See [`crate::notes::clean`];
/// this keeps line breaks, which are taken out before it is drawn.
fn visible(text: &str) -> String {
    text.chars()
        .filter(|&character| !character.is_control() && !is_direction(character))
        .collect()
}

/// One character as a reader sees it, to be put on a line.
struct Cell<'a> {
    text: &'a str,
    style: Style,
    at: usize,
    width: usize,
    link: Option<usize>,
}

/// A link by its number, and the cells it is in.
type Linked = (usize, Range<usize>);

fn links_in(cells: &[Cell<'_>]) -> Vec<Linked> {
    let mut links: Vec<Linked> = Vec::new();
    let mut from = 0;
    for cell in cells {
        let to = from + cell.width;
        match (cell.link, links.last_mut()) {
            (Some(link), Some((last, cells))) if *last == link && cells.end == from => {
                cells.end = to;
            }
            (Some(link), _) => links.push((link, from..to)),
            (None, _) => {}
        }
        from = to;
    }
    links
}

fn cells(pieces: &[Piece]) -> impl Iterator<Item = Cell<'_>> {
    pieces.iter().flat_map(|piece| {
        piece
            .text
            .grapheme_indices(true)
            .filter(|(_, text)| {
                matches!(*text, "\n" | "\t")
                    || !text
                        .chars()
                        .any(|character| character.is_control() || is_direction(character))
            })
            .map(|(offset, text)| Cell {
                text: if text == "\t" { " " } else { text },
                style: piece.style,
                at: piece.at + offset,
                width: text.width(),
                link: piece.link,
            })
    })
}

/// Text on one line: how it is drawn, where in the note it begins, its links, and where each
/// part of it is from.
struct Laid {
    spans: Vec<Span<'static>>,
    at: usize,
    links: Vec<Linked>,
    seams: Vec<(usize, Option<usize>)>,
}

impl Laid {
    fn of(cells: &[Cell<'_>]) -> Laid {
        let mut seams = Vec::new();
        let (mut from, mut next) = (0, None);
        for cell in cells {
            if next != Some(cell.at) {
                seams.push((from, Some(cell.at)));
            }
            from += cell.text.len();
            next = Some(cell.at + cell.text.len());
        }
        Laid {
            spans: joined(cells),
            at: cells.first().map_or(0, |cell| cell.at),
            links: links_in(cells),
            seams,
        }
    }
}

/// `text` in parts, each with where it is in what was `written` for it. A mark that is
/// written with a backslash and a letter that is written by its name begin another.
fn in_parts<'a>(text: &'a str, written: &str) -> Vec<(&'a str, usize)> {
    let mut parts = Vec::new();
    // Where the part that is being gone through begins, in the text and in what was written.
    let (mut from, mut begins, mut place) = (0, 0, 0);
    for (at, character) in text.char_indices() {
        let rest = written.get(place..).unwrap_or_default();
        let named = rest.starts_with('&')
            && (character != '&' || AMPERSANDS.iter().any(|name| rest.starts_with(name)));
        let name = rest.find(';').filter(|_| named);
        let escaped = rest
            .strip_prefix('\\')
            .is_some_and(|rest| character != '\\' && rest.starts_with(character))
            || rest.starts_with("\\\\");
        if name.is_none() && !escaped {
            place += character.len_utf8();
            continue;
        }
        if from < at {
            parts.push((&text[from..at], begins));
        }
        let end = at + character.len_utf8();
        if let Some(name) = name {
            // The whole of a name is one letter.
            parts.push((&text[at..end], place));
            place += name + 1;
            (from, begins) = (end, place);
        } else {
            place += 1;
            (from, begins) = (at, place);
            place += character.len_utf8();
        }
    }
    if from < text.len() {
        parts.push((&text[from..], begins));
    }
    parts
}

/// How the one letter is written by name that begins every name.
const AMPERSANDS: [&str; 4] = ["&amp;", "&#38;", "&#x26;", "&#X26;"];

fn joined(cells: &[Cell<'_>]) -> Vec<Span<'static>> {
    let mut spans: Vec<Span<'static>> = Vec::new();
    for cell in cells {
        match spans.last_mut() {
            Some(last) if last.style == cell.style => last.content.to_mut().push_str(cell.text),
            _ => spans.push(Span::styled(cell.text.to_owned(), cell.style)),
        }
    }
    spans
}

/// Folds text to lines of `width` at its spaces, or inside a word that is longer than a
/// line. A line break in the text always ends a line.
fn fold(pieces: &[Piece], width: usize) -> Vec<Laid> {
    let cells: Vec<Cell<'_>> = cells(pieces).collect();
    let mut lines = Vec::new();
    let mut start = 0;
    while start < cells.len() {
        let mut used = 0;
        let mut end = start;
        // Where the line can end, and where the next then begins.
        let mut space = None;
        let mut next = None;
        while let Some(cell) = cells.get(end) {
            if cell.text == "\n" {
                next = Some((end, end + 1));
                break;
            }
            if cell.text == " " {
                space = Some((end, end + 1));
            } else if used + cell.width > width && end > start {
                next = Some(space.unwrap_or((end, end)));
                break;
            }
            used += cell.width;
            end += 1;
        }
        let (stop, from) = next.unwrap_or((end, end));
        let line = &cells[start..stop];
        let kept = line
            .iter()
            .rposition(|cell| cell.text != " ")
            .map_or(0, |last| last + 1);
        lines.push(Laid {
            at: cells[start].at,
            ..Laid::of(&line[..kept])
        });
        start = from;
        // Spaces the fold fell on are not carried to the next line.
        while cells.get(start).is_some_and(|cell| cell.text == " ") {
            start += 1;
        }
    }
    lines
}

/// Cuts a line of code into parts no wider than `width`. One with nothing in it is one
/// empty part.
fn cut(line: &str, width: usize) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut used = 0;
    for grapheme in visible(line).graphemes(true) {
        let wide = grapheme.width();
        if used + wide > width && used > 0 {
            parts.push(String::new());
            used = 0;
        }
        if let Some(part) = parts.last_mut() {
            part.push_str(grapheme);
        }
        used += wide;
    }
    parts
}

/// The text on one line of at most `width`, with `…` where it was cut, and its links.
fn shorten(pieces: &[Piece], width: usize) -> Laid {
    let mut cells: Vec<Cell<'_>> = cells(pieces).collect();
    for cell in &mut cells {
        if cell.text == "\n" {
            cell.text = " ";
            cell.width = 1;
        }
    }
    if cells.iter().map(|cell| cell.width).sum::<usize>() <= width {
        return Laid::of(&cells);
    }
    let mut used = 0;
    let fits = cells
        .iter()
        .take_while(|cell| {
            used += cell.width;
            used < width
        })
        .count();
    let style = cells.get(fits).map_or(Style::new(), |cell| cell.style);
    let mut laid = Laid::of(&cells[..fits]);
    let end = laid.spans.iter().map(|span| span.content.len()).sum();
    laid.seams.push((end, None));
    laid.spans.push(Span::styled("…", style));
    laid
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(note: &str, width: usize) -> Vec<String> {
        plain(&render(note, width, &Look::plain(), None))
    }

    #[test]
    fn a_daily_note_reads_as_one() {
        let note = "# Thursday 24 December 2026\n\n## Todo\n\n- [ ] Call the plumber\n- [x] Post the cards\n\n## 14:32\n\nCall with **Sam**. See [[Work/Plan|the plan]]. #work\n";
        assert_eq!(
            drawn(note, 60),
            [
                "Thursday 24 December 2026",
                "",
                "Todo",
                "☐ Call the plumber",
                "☑ Post the cards",
                "",
                "14:32",
                "Call with Sam. See the plan. #work",
            ]
        );
    }

    #[test]
    fn a_highlight_is_drawn_without_its_marks() {
        let look = Look::plain();
        let lines = render(
            "A ==b **c**== d x==1 y==2\n\nAfter <mark>e\n\nf\n",
            60,
            &look,
            None,
        );
        assert_eq!(plain(&lines), ["A b c d x==1 y==2", "", "After e", "", "f"]);
        let inked = |line: usize| -> String {
            let marked = lines[line].line.spans.iter();
            marked
                .filter(|span| span.style.add_modifier.contains(Modifier::REVERSED))
                .map(|span| &*span.content)
                .collect()
        };
        assert_eq!((inked(0).as_str(), inked(4).as_str()), ("b c", ""));
    }

    #[test]
    fn a_long_item_is_folded_under_its_own_text() {
        assert_eq!(
            drawn(
                "- one two three four\n  - five six seven eight\n1. nine\n",
                17
            ),
            [
                "• one two three",
                "  four",
                "  • five six",
                "    seven eight",
                "",
                "1. nine",
            ]
        );
        // A word longer than the line is cut, and nothing is lost.
        assert_eq!(drawn("abcdefghijklmnopq\n", 12), ["abcdefghijkl", "mnopq"]);
    }

    #[test]
    fn quotations_and_callouts_have_a_bar() {
        assert_eq!(
            drawn("> [!WARNING]\n> Mind the gap\n>\n> twice\n\n> said\n", 40),
            ["▎ Warning", "▎ Mind the gap", "▎", "▎ twice", "", "▎ said",]
        );
    }

    #[test]
    fn a_table_fits_the_column() {
        assert_eq!(
            drawn(
                "| Name | Cost |\n|---|--:|\n| Tea | 3 |\n| Biscuits | 12 |\n",
                40
            ),
            [
                "Name     │ Cost",
                "─────────┼─────",
                "Tea      │    3",
                "Biscuits │   12",
            ]
        );
        let narrow = drawn(
            "| Name | About |\n|---|---|\n| Tea | A long description of it |\n",
            20,
        );
        assert!(narrow.iter().all(|line| line.width() <= 20), "{narrow:?}");
        assert!(narrow[2].ends_with('…'), "{narrow:?}");
    }

    #[test]
    fn code_images_and_front_matter() {
        assert_eq!(
            drawn(
                "---\ntags: [work]\n---\n# T\n\n```rust\nfn a() {}\n\n\tb\n```\n\n![A chart](assets/my%20chart.png) ![](b.pdf)\n\n<!-- hidden -->\n\n```mermaid\nflowchart LR\n```\n",
                40
            ),
            [
                "#work",
                "",
                "T",
                "",
                " fn a() {}",
                "",
                "     b",
                "",
                "[A chart, my chart.png] [b.pdf]",
                "",
                "Diagram",
                " flowchart LR",
            ]
        );
    }

    #[test]
    fn the_fields_of_front_matter_are_under_its_tags() {
        let note = "---\ntitle: A plan\ntags: [work]\npeople:\n  - Sam\n  - Priya\nmood:\n\
                    summary: What we agreed, and what is still to do\nat:\n  town: York\n---\n# T\n";
        assert_eq!(
            drawn(note, 34),
            [
                "#work",
                "title    A plan",
                "people   Sam, Priya",
                "mood",
                "summary  What we agreed, and what",
                "         is still to do",
                "at       town: York",
                "",
                "T",
            ]
        );
        // A long name leaves room for the value, and what a terminal would act on is taken out.
        assert_eq!(
            drawn("---\na rather long name: \u{1b}[31mred\n---\nText\n", 24),
            ["a rathe…  [31mred", "", "Text"]
        );
    }

    /// What the terminal version draws in.
    fn dressed() -> Look {
        let tokens = russmd_core::theme::ThemeTokens::pro_dark(None);
        Look::theme(&tokens, crate::look::Depth::Full)
    }

    #[test]
    fn a_page_has_room_between_its_sections_and_names_its_code() {
        let note =
            "# T\n\n## One\n\nWords.\n\n## Two\n\n```rust\nfn a() {}\n```\n\n```\nplain\n```\n";
        let look = dressed();
        let lines = plain(&render(note, 20, &look, None));
        assert_eq!(
            lines,
            [
                "T",
                "",
                "One",
                "Words.",
                "",
                "",
                "Two",
                " rust          Copy",
                " fn a() {}",
                "",
                "               Copy",
                " plain"
            ]
        );
        // The bar cannot be used to say something to the terminal.
        let sly = render("```a\u{1b}[2J\nb\n```\n", 20, &look, None);
        assert!(!plain(&sly)[0].contains('\u{1b}'));
    }

    #[test]
    fn a_callout_is_on_a_card_as_wide_as_the_column() {
        let look = dressed();
        let lines = render("- a\n\n  > [!TIP]\n  > b `c`\n\nd\n", 20, &look, None);
        let wash = look.wash(Callout::Tip).and_then(|wash| wash.bg);
        assert!(wash.is_some());
        let card: Vec<_> = lines
            .iter()
            .filter(|drawn| drawn.line.spans.iter().any(|span| span.style.bg == wash))
            .collect();
        assert_eq!(card.len(), 2);
        for drawn in card {
            assert_eq!(drawn.line.width(), 20);
            // What it is set in by is not part of it, and code keeps what is behind it.
            assert_ne!(drawn.line.spans[0].style.bg, wash);
            for span in &drawn.line.spans {
                assert!(span.content != "c" || span.style.bg == look.code.bg);
            }
        }
        // A plain quotation has no card, and nor has anything a command prints.
        assert!(look.wash(Callout::Note) != look.wash(Callout::Tip));
        assert!(Look::terminal().wash(Callout::Tip).is_none());
    }

    #[test]
    fn nothing_a_terminal_acts_on_gets_through() {
        let note = "a\u{1b}]0;title\u{7}b `c\u{1b}[2J`\n\n```\nd\u{1b}[H\u{202e}\n```\n\n| \u{9b}x |\n|---|\n";
        for line in drawn(note, 40) {
            assert!(
                !line.chars().any(|c| c.is_control() || is_direction(c)),
                "{line:?}"
            );
        }
    }

    #[test]
    fn a_line_knows_where_it_was_written() {
        let note = "# Title\n\nfirst words here\n\n- [ ] an item of several words\n";
        let drawn = render(note, 8, &Look::plain(), None);
        let item = drawn.last().map(|drawn| drawn.at);
        assert!(item.is_some_and(|at| note[at..].starts_with("words")));
        // The places never go back, so that one can be looked for.
        assert!(drawn.windows(2).all(|pair| pair[0].at <= pair[1].at));
    }

    #[test]
    fn odd_notes_are_drawn_without_a_fault() {
        for note in [
            "",
            "\u{feff}",
            "---\n",
            "- \n- \n",
            "> ",
            "|||\n|---|\n",
            "[[",
            "```",
            "![](",
            "1. ```\n   x\n   ```\n",
            "| a |\n|---|\n| 👩‍👩‍👧‍👦 |\n",
            "\\#not #yes\n",
            "[^1]\n\n[^1]: note\n",
            "<b>x</b>\n\n<div>\ny\n",
            "- > - a\n",
        ] {
            for width in [0, 1, 7, 80] {
                let _ = render(note, width, &Look::plain(), None);
            }
        }
    }

    /// Each mark by what is in its cells, its number and where it goes.
    fn marks(lines: &[Drawn]) -> Vec<(String, usize, Goes)> {
        lines
            .iter()
            .flat_map(|drawn| {
                let line = drawn.line.to_string();
                drawn.marks.iter().map(move |mark| {
                    let text: String = line
                        .chars()
                        .skip(mark.cells.start)
                        .take(mark.cells.len())
                        .collect();
                    (text, mark.nth, mark.goes.clone())
                })
            })
            .collect()
    }

    #[test]
    fn links_and_boxes_are_marked_where_they_are_drawn() {
        let note = "See [[Plan#Costs|the plan]] and [a page](https://example.com).\n\n- [ ] Ask [[Sam]]\n  - [x] Done\n\n| Who | Where |\n|---|---|\n| Sam | [[Office]] |\n";
        let wiki = |to: &str| Goes::Wiki(to.to_owned());
        let at = |marker: &str| note.find(marker).unwrap_or(usize::MAX);
        assert_eq!(
            marks(&render(note, 60, &Look::plain(), None)),
            [
                ("the plan".to_owned(), 0, wiki("Plan#Costs")),
                (
                    "a page".to_owned(),
                    1,
                    Goes::Address("https://example.com".to_owned())
                ),
                ("☐ ".to_owned(), 2, Goes::Box(at("[ ]"))),
                ("Sam".to_owned(), 3, wiki("Sam")),
                ("☑ ".to_owned(), 4, Goes::Box(at("[x]"))),
                ("Office".to_owned(), 5, wiki("Office")),
            ]
        );
    }

    #[test]
    fn a_link_to_a_heading_is_shown_as_in_the_app() {
        let note = "[[Plan#Costs]], [[#Dates]] and [[Plan#Costs|money]]";
        let lines = render(note, 60, &Look::plain(), None);
        assert_eq!(lines[0].line.to_string(), "Plan › Costs, Dates and money");
        assert_eq!(shown_as(note, "Dates", 60), ["Dates"]);
    }

    #[test]
    fn a_link_that_is_folded_is_one_link_on_two_lines() {
        let found = marks(&render(
            "Before it [[Plan|a long name for the plan]]",
            20,
            &Look::plain(),
            None,
        ));
        let parts: Vec<(&str, usize)> = found
            .iter()
            .map(|(text, nth, _)| (text.as_str(), *nth))
            .collect();
        assert_eq!(parts, [("a long", 0), ("name for the plan", 0)]);
    }

    /// The part of the page that shows what `word` is in the note, in brackets.
    fn shown_as(text: &str, word: &str, width: usize) -> Vec<String> {
        let at = text
            .rfind(word)
            .unwrap_or_else(|| panic!("{word} is not in {text}"));
        let place = at..at + word.len();
        let lines = render(text, width, &Look::plain(), None);
        let shown = lines.iter().flat_map(|drawn| {
            let line = drawn.line.to_string();
            let parts = drawn.shows(&place).into_iter();
            parts
                .map(move |part| line[part].to_owned())
                .collect::<Vec<_>>()
        });
        shown.collect()
    }

    #[test]
    fn a_place_in_the_note_is_known_on_the_page() {
        for (text, word) in [
            ("# Paint\n\nBuy **paint** now", "paint"),
            ("Some \\*wet\\* paint", "wet"),
            ("Salt &amp; vinegar :rocket: here", "vinegar"),
            ("Salt &amp; vinegar :rocket: here", "here"),
            ("Salt & vinegar &copy; me", "vinegar"),
            ("A \\\\ and \\& then &lt;it&gt; here", "here"),
            ("- one\n  - two paint", "paint"),
            ("> [!NOTE]\n> The paint", "paint"),
            ("```rust\nlet\tpaint = 1;\n```", "paint"),
            ("| A | B |\n| --- | --: |\n| x | paint |", "paint"),
            ("See [the paint](https://a.b)", "the paint"),
            ("Caf\u{e9} paint", "paint"),
        ] {
            assert_eq!(shown_as(text, word, 40), [word], "{text}");
        }
        // Over the end of a line it is in two, and what is not drawn is nowhere.
        assert_eq!(shown_as("one two three", "two three", 8), ["two", "three"]);
        assert!(shown_as("See [it](https://paint.com)", "paint", 40).is_empty());
    }
}

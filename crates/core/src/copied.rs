//! What is copied from a note with its formatting, as HTML for another app to paste (the
//! plan, section 3.39).
//!
//! It is written for Mail, Word and Pages, and so with few tags, no fonts and no colours of
//! its own: the words take the look of the document they go into. [`crate::export`] writes
//! the page that is a note as the app shows it, which is another thing.
//!
//! What goes out is what is selected. A link to another note is only its words, since it
//! goes nowhere from there, and a picture that is in the notes folder is only its
//! description.

use std::fmt::Write as _;
use std::ops::Range;

use pulldown_cmark::{Alignment, CodeBlockKind, Event, Parser, Tag, TagEnd};

use crate::embed::EMBED;
use crate::export::escape;
use crate::{callout::Callout, html, links, marker, page};

/// The tags that a note's own HTML keeps, when both ends of it are there.
const KEPT: [&str; 14] = [
    "b", "strong", "i", "em", "u", "s", "del", "ins", "sub", "sup", "small", "kbd", "code", "mark",
];

/// The part of `note` that is `selection`, with its formatting. `None` where there is
/// nothing to say, as in front matter.
pub fn html(note: &str, selection: &Range<usize>) -> Option<String> {
    written(note, selection, false)
}

/// As [`html`], where `text` is what [`crate::reading::prepare`] made of a note for the read
/// view, and `selection` is a part of that. What it put in is left out again.
pub fn html_of_read(text: &str, selection: &Range<usize>) -> Option<String> {
    written(text, selection, true)
}

fn written(note: &str, selection: &Range<usize>, is_read: bool) -> Option<String> {
    let selected = note.get(selection.clone())?;
    let start = selection.start + (selected.len() - selected.trim_start().len());
    let wanted = start..start + selected.trim().len();
    if wanted.is_empty() {
        return None;
    }
    let events = Parser::new_ext(note, links::options()).into_offset_iter();
    let events = marker::events(note, events);
    let inside = inside(note, &events, &wanted);
    let mut writer = Writer {
        note,
        wanted,
        inside,
        is_read,
        out: String::new(),
        ..Writer::default()
    };
    let mut at = 0;
    while at < events.len() {
        at = writer.event(&events, at);
    }
    let out = writer.out.trim();
    (!out.is_empty()).then(|| out.to_owned())
}

/// Where in the note's blocks a selection is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Inside {
    /// It goes over several, or is a whole one with its mark.
    #[default]
    Blocks,
    /// It is words of one paragraph, item, cell or line of code.
    Words,
    /// It is all the words of a heading.
    Heading,
}

/// Whether what is selected is only words of one block. What is pasted then goes on in the
/// line it is pasted in.
fn inside(note: &str, events: &[(Event, Range<usize>)], wanted: &Range<usize>) -> Inside {
    let mut run: Option<Range<usize>> = None;
    let mut heading = false;
    let mut is_all = true;
    for (event, range) in events {
        let starts = matches!(event, Event::Start(tag) if is_block(&tag.to_end()));
        let ends = matches!(event, Event::End(tag) if is_block(tag));
        if starts || ends || matches!(event, Event::Rule) {
            if let Some(run) = run.take()
                && run.start <= wanted.start
                && wanted.end <= run.end
            {
                let has_lines = note[wanted.clone()].contains('\n');
                return match event {
                    Event::End(TagEnd::Heading(_)) if heading && is_all => Inside::Heading,
                    Event::End(TagEnd::CodeBlock) if has_lines => Inside::Blocks,
                    _ => Inside::Words,
                };
            }
            heading = matches!(event, Event::Start(Tag::Heading { .. }));
            is_all = true;
            continue;
        }
        if range.start > wanted.end && run.is_none() {
            break;
        }
        // A box is not one of the words.
        if matches!(event, Event::TaskListMarker(_)) {
            continue;
        }
        if let Event::Text(_) | Event::Code(_) = event {
            let before = range.start..range.end.min(wanted.start).max(range.start);
            let after = range.start.max(wanted.end).min(range.end)..range.end;
            is_all &= [before, after]
                .iter()
                .all(|rest| note[rest.clone()].trim_matches(['`', ' ', '\n']).is_empty());
        }
        run = Some(match run {
            Some(run) => run.start.min(range.start)..run.end.max(range.end),
            None => range.clone(),
        });
    }
    Inside::Blocks
}

fn is_block(tag: &TagEnd) -> bool {
    !matches!(
        tag,
        TagEnd::Emphasis
            | TagEnd::Strong
            | TagEnd::Strikethrough
            | TagEnd::Superscript
            | TagEnd::Subscript
            | TagEnd::Link
            | TagEnd::Image
    )
}

#[derive(Default)]
struct Writer<'a> {
    note: &'a str,
    wanted: Range<usize>,
    inside: Inside,
    /// Whether the text is the read view's.
    is_read: bool,
    /// The line through a todo that is done, which the read view draws and nobody wrote.
    drawn_line: Option<Range<usize>>,
    out: String,
    /// Each list that is open, and the number its next item has.
    lists: Vec<Option<u64>>,
    /// How many paragraphs the item has, for each item that is open.
    items: Vec<usize>,
    aligned: Vec<Alignment>,
    column: usize,
    in_head: bool,
    /// Whether each link that is open goes somewhere from another app.
    links: Vec<bool>,
    /// Where the marker of a callout ends, whose words are not the note's.
    marker: usize,
    /// The places at which a tag of the note's own HTML closes.
    closing: Vec<usize>,
}

impl Writer<'_> {
    fn is_wanted(&self, range: &Range<usize>) -> bool {
        range.start < self.wanted.end && self.wanted.start < range.end
    }

    /// Writes the event at `at`, and says which is next.
    fn event(&mut self, events: &[(Event, Range<usize>)], at: usize) -> usize {
        let (event, range) = &events[at];
        let is_wanted = self.is_wanted(range);
        match event {
            Event::Start(tag) if !is_wanted || matches!(tag, Tag::MetadataBlock(_)) => {
                if let (Tag::Item, Some(Some(number))) = (tag, self.lists.last_mut()) {
                    *number += 1;
                }
                return after(events, at);
            }
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(language)))
                if self.is_read && language.starts_with("russmd-") =>
            {
                return after(events, at);
            }
            Event::Start(Tag::Strikethrough) if self.drawn_line.as_ref() == Some(range) => {}
            Event::End(TagEnd::Strikethrough) if self.drawn_line.as_ref() == Some(range) => {}
            Event::Start(Tag::Image { dest_url, .. }) => {
                let end = after(events, at);
                self.image(dest_url, &events[at + 1..end]);
                return end;
            }
            Event::Start(Tag::BlockQuote(_)) if self.inside == Inside::Blocks => {
                self.out.push_str("<blockquote>");
                self.callout(range);
            }
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::InlineHtml(tag) => self.tag(tag, events, at),
            _ if !is_wanted && !matches!(event, Event::TaskListMarker(_)) => {}
            Event::Text(text) if range.start >= self.marker => {
                let words = self.part(text, range);
                self.out.push_str(&words);
            }
            Event::Code(text) => {
                let source = &self.note[range.clone()];
                let from = source.find(&**text).map(|at| range.start + at);
                let words = match from {
                    Some(from) => self.part(text, &(from..from + text.len())),
                    None => escape(text),
                };
                if !words.is_empty() {
                    let _ = write!(self.out, "<code>{words}</code>");
                }
            }
            Event::InlineMath(maths) => {
                let _ = write!(self.out, "${}$", escape(maths));
            }
            Event::DisplayMath(maths) => {
                let _ = write!(self.out, "$${}$$", escape(maths));
            }
            Event::FootnoteReference(name) => {
                let _ = write!(self.out, "<sup>{}</sup>", escape(name));
            }
            Event::SoftBreak | Event::HardBreak if range.start >= self.marker => {
                self.out.push_str("<br>");
            }
            Event::Rule => self.out.push_str("<hr>"),
            Event::TaskListMarker(ticked) => {
                self.box_of(*ticked);
                if let Some((Event::Start(Tag::Strikethrough), line)) = events.get(at + 1)
                    && self.is_read
                    && *ticked
                {
                    self.drawn_line = Some(line.clone());
                }
            }
            Event::Html(written) => {
                for piece in html::pieces(written) {
                    if let html::Piece::Text(range) = piece {
                        self.out.push_str(&escape(&written[range]));
                    }
                }
            }
            _ => {}
        }
        at + 1
    }

    /// The part of `text`, which is `range` of the note, that is selected.
    fn part(&self, text: &str, range: &Range<usize>) -> String {
        if self.note.get(range.clone()) != Some(text) {
            return if self.is_wanted(range) {
                escape(text)
            } else {
                String::new()
            };
        }
        let start = range.start.max(self.wanted.start);
        let end = range.end.min(self.wanted.end).max(start);
        escape(self.note.get(start..end).unwrap_or_default())
    }

    /// A todo's box. It is drawn beside the words, and so can be outside what is selected.
    fn box_of(&mut self, ticked: bool) {
        if self.inside == Inside::Blocks {
            self.out.push_str(if ticked { "☑ " } else { "☐ " });
        }
    }

    /// The name of the kind a callout is, in place of its marker. The card that the read
    /// view draws another note in has a marker as well, and no name.
    fn callout(&mut self, range: &Range<usize>) {
        let source = &self.note[range.clone()];
        let line = source.split('\n').next().unwrap_or_default();
        let marker = line.trim_start_matches(['>', ' ']);
        let callout = Callout::from_marker(marker);
        if callout.is_some() || self.is_read && marker == format!("[!{EMBED}]") {
            self.marker = (range.start + line.len() + 1).min(self.note.len());
        }
        if let Some(callout) = callout {
            let _ = write!(self.out, "<p><b>{}</b></p>", callout.label());
        }
    }

    /// A tag of the note's own, if it is one that is kept and it is closed again.
    fn tag(&mut self, written: &str, events: &[(Event, Range<usize>)], at: usize) {
        if let Some(ix) = self.closing.iter().position(|closes| *closes == at) {
            self.closing.remove(ix);
            if let Some(html::Piece::Tag(tag)) = html::pieces(written).into_iter().next() {
                let _ = write!(self.out, "</{}>", tag.name);
            }
            return;
        }
        let Some(html::Piece::Tag(tag)) = html::pieces(written).into_iter().next() else {
            return;
        };
        if tag.name == "br" && self.is_wanted(&events[at].1) {
            self.out.push_str("<br>");
        }
        if tag.closing || !KEPT.contains(&tag.name.as_str()) {
            return;
        }
        let mut depth = 0usize;
        for (ix, (event, _)) in events.iter().enumerate().skip(at + 1) {
            match event {
                Event::Start(_) => depth += 1,
                Event::End(_) if depth == 0 => return,
                Event::End(_) => depth -= 1,
                Event::InlineHtml(other) if depth == 0 => {
                    let closes = html::pieces(other).into_iter().any(|piece| {
                        matches!(piece, html::Piece::Tag(other) if other.closing && other.name == tag.name)
                    });
                    if closes {
                        // What is selected can be inside the two, and without them.
                        if !self.is_wanted(&(events[at].1.start..events[ix].1.end)) {
                            return;
                        }
                        self.closing.push(ix);
                        let _ = write!(self.out, "<{}>", tag.name);
                        return;
                    }
                }
                _ => {}
            }
        }
    }

    fn image(&mut self, address: &str, inside: &[(Event, Range<usize>)]) {
        let mut alt = String::new();
        for (event, _) in inside {
            if let Event::Text(words) | Event::Code(words) = event {
                alt.push_str(words);
            }
        }
        if page::is_public(address) {
            let (address, alt) = (escape(address), escape(&alt));
            let _ = write!(self.out, "<img src=\"{address}\" alt=\"{alt}\">");
        } else {
            self.out.push_str(&escape(&alt));
        }
    }

    fn start(&mut self, tag: &Tag) {
        let is_words = self.inside != Inside::Blocks;
        match tag {
            Tag::Emphasis => return self.out.push_str("<i>"),
            Tag::Strong => return self.out.push_str("<b>"),
            Tag::Strikethrough => return self.out.push_str("<s>"),
            Tag::Link { dest_url, .. } => {
                let goes = page::host(dest_url).is_some() || dest_url.starts_with("mailto:");
                self.links.push(goes);
                if goes {
                    let _ = write!(self.out, "<a href=\"{}\">", escape(dest_url));
                }
                return;
            }
            Tag::Heading { level, .. } if self.inside != Inside::Words => {
                let _ = write!(self.out, "<{level}>");
                return;
            }
            Tag::List(number) => self.lists.push(*number),
            Tag::Item => self.items.push(0),
            _ => {}
        }
        if is_words {
            return;
        }
        match tag {
            Tag::Paragraph => {
                // The first paragraph of an item is the item's own words.
                if let Some(count) = self.items.last_mut() {
                    *count += 1;
                    if *count == 1 {
                        return;
                    }
                }
                self.out.push_str("<p>");
            }
            Tag::CodeBlock(kind) => {
                let language = match kind {
                    CodeBlockKind::Fenced(language) => {
                        language.split_whitespace().next().unwrap_or_default()
                    }
                    CodeBlockKind::Indented => "",
                };
                match language {
                    "" => self.out.push_str("<pre><code>"),
                    language => {
                        let language = escape(language);
                        let _ = write!(self.out, "<pre><code class=\"language-{language}\">");
                    }
                }
            }
            // An item says which number the list begins at, as the first may not be there.
            Tag::List(None) => self.out.push_str("<ul>"),
            Tag::List(Some(_)) => self.out.push_str("<ol>"),
            Tag::Item => {
                if let Some(Some(number)) = self.lists.last_mut() {
                    if self.out.ends_with("<ol>") && *number != 1 {
                        self.out.truncate(self.out.len() - 1);
                        let _ = write!(self.out, " start=\"{number}\">");
                    }
                    *number += 1;
                }
                self.out.push_str("<li>");
            }
            Tag::Table(aligned) => {
                self.aligned = aligned.clone();
                self.out.push_str(
                    "<table border=\"1\" cellspacing=\"0\" cellpadding=\"4\" style=\"border-collapse: collapse\">",
                );
            }
            Tag::TableHead | Tag::TableRow => {
                self.in_head = matches!(tag, Tag::TableHead);
                self.column = 0;
                self.out.push_str("<tr>");
            }
            Tag::TableCell => {
                let side = match self.aligned.get(self.column) {
                    Some(Alignment::Left) => " align=\"left\"",
                    Some(Alignment::Center) => " align=\"center\"",
                    Some(Alignment::Right) => " align=\"right\"",
                    _ => "",
                };
                self.column += 1;
                let name = if self.in_head { "th" } else { "td" };
                let _ = write!(self.out, "<{name}{side}>");
            }
            Tag::FootnoteDefinition(name) => {
                let _ = write!(self.out, "<p>{}.</p>", escape(name));
            }
            _ => {}
        }
    }

    fn end(&mut self, tag: &TagEnd) {
        match tag {
            TagEnd::Emphasis => return self.out.push_str("</i>"),
            TagEnd::Strong => return self.out.push_str("</b>"),
            TagEnd::Strikethrough => return self.out.push_str("</s>"),
            TagEnd::Link => {
                if self.links.pop() == Some(true) {
                    self.out.push_str("</a>");
                }
                return;
            }
            TagEnd::Heading(level) if self.inside != Inside::Words => {
                let _ = write!(self.out, "</{level}>");
                return;
            }
            _ => {}
        }
        if self.inside != Inside::Blocks {
            return;
        }
        match tag {
            TagEnd::Paragraph if self.items.last() == Some(&1) => {}
            TagEnd::Paragraph => self.out.push_str("</p>"),
            TagEnd::CodeBlock => {
                let written = self.out.trim_end_matches('\n').len();
                self.out.truncate(written);
                self.out.push_str("</code></pre>");
            }
            TagEnd::List(ordered) => {
                self.lists.pop();
                self.out.push_str(if *ordered { "</ol>" } else { "</ul>" });
            }
            TagEnd::Item => {
                self.items.pop();
                self.out.push_str("</li>");
            }
            TagEnd::BlockQuote(_) => self.out.push_str("</blockquote>"),
            TagEnd::Table => self.out.push_str("</table>"),
            TagEnd::TableHead | TagEnd::TableRow => self.out.push_str("</tr>"),
            TagEnd::TableCell => {
                self.out
                    .push_str(if self.in_head { "</th>" } else { "</td>" });
            }
            _ => {}
        }
    }
}

/// The event after the end of what begins at `at`.
fn after(events: &[(Event, Range<usize>)], at: usize) -> usize {
    let mut depth = 0usize;
    for (ix, (event, _)) in events.iter().enumerate().skip(at) {
        match event {
            Event::Start(_) => depth += 1,
            Event::End(_) => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return ix + 1;
        }
    }
    events.len()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    /// The HTML of what is between the bars.
    fn copied(note: &str) -> String {
        let (start, end) = (note.find('¦').unwrap(), note.rfind('¦').unwrap());
        let text = note.replace('¦', "");
        html(&text, &(start..end - '¦'.len_utf8())).unwrap_or_default()
    }

    #[test]
    fn a_few_words() {
        assert_eq!(
            copied("Some ¦**bold** and *it¦alic* words"),
            "<b>bold</b> and <i>it</i>"
        );
        assert_eq!(copied("Some **b¦ol¦d** words"), "<b>ol</b>");
        assert_eq!(copied("## A ¦few¦ words"), "few");
        assert_eq!(copied("- an ¦item¦ here"), "item");
        assert_eq!(copied("- ¦an item¦"), "an item");
        assert_eq!(copied("a ==¦marked¦== b"), "<mark>marked</mark>");
        assert_eq!(copied("a `co¦de¦` b"), "<code>de</code>");
        assert_eq!(copied("one ¦ ¦ two"), "");
    }

    #[test]
    fn whole_blocks() {
        assert_eq!(
            copied("¦## A **title**¦\n\nText"),
            "<h2>A <b>title</b></h2>"
        );
        assert_eq!(
            copied("## ¦A **title¦**\n\nText"),
            "<h2>A <b>title</b></h2>"
        );
        assert_eq!(
            copied("¦One & two\n\nThr¦ee"),
            "<p>One &amp; two</p><p>Thr</p>"
        );
        assert_eq!(copied("O¦ne\ntwo¦"), "ne<br>two");
        assert_eq!(copied("¦a\n\n---\n\nb¦"), "<p>a</p><hr><p>b</p>");
    }

    #[test]
    fn lists() {
        assert_eq!(
            copied("¦- a\n- b\n  1. c\n  2. d¦\n- e"),
            "<ul><li>a</li><li>b<ol><li>c</li><li>d</li></ol></li></ul>"
        );
        assert_eq!(
            copied("1. a\n2. ¦b\n3. c¦"),
            "<ol start=\"2\"><li>b</li><li>c</li></ol>"
        );
        assert_eq!(
            copied("¦- [ ] a\n- [x] b¦"),
            "<ul><li>☐ a</li><li>☑ b</li></ul>"
        );
        assert_eq!(
            copied("¦- a\n\n  more\n\n- b¦"),
            "<ul><li>a<p>more</p></li><li>b</li></ul>"
        );
    }

    #[test]
    fn code_tables_and_callouts() {
        assert_eq!(
            copied("¦```rust\nlet a = \"<b>\";\nlet b;\n```¦"),
            "<pre><code class=\"language-rust\">let a = &quot;&lt;b&gt;&quot;;\nlet b;</code></pre>"
        );
        assert_eq!(copied("```\nlet ¦a¦ = 1;\n```"), "a");
        assert_eq!(
            copied("```\na\n¦b\nc¦\n```"),
            "<pre><code>b\nc</code></pre>"
        );
        let table = copied("¦| A | B |\n| --- | ---: |\n| 1 | **2** |¦");
        assert!(table.starts_with("<table border"), "{table}");
        assert!(
            table.ends_with("<tr><th>A</th><th align=\"right\">B</th></tr><tr><td>1</td><td align=\"right\"><b>2</b></td></tr></table>"),
            "{table}"
        );
        assert_eq!(copied("| A | B |\n| --- | --- |\n| ¦one¦ | 2 |"), "one");
        assert_eq!(
            copied("¦> [!note]\n> Words\n\nAfter¦"),
            "<blockquote><p><b>Note</b></p><p>Words</p></blockquote><p>After</p>"
        );
    }

    #[test]
    fn links_and_pictures() {
        assert_eq!(
            copied(
                "¦See [it](https://example.com/?a=1&b=2) and [[A note]] and [[A note|that]] and [x](Work/a.md)¦"
            ),
            "See <a href=\"https://example.com/?a=1&amp;b=2\">it</a> and A note and that and x"
        );
        assert_eq!(
            copied("¦![a cat](assets/a.png) ![b](https://example.com/b.png)¦"),
            "a cat <img src=\"https://example.com/b.png\" alt=\"b\">"
        );
    }

    #[test]
    fn html_in_a_note() {
        assert_eq!(
            copied("¦a <u>b</u> <span onclick=\"x\">c</span> <script>d</script> <b>e¦"),
            "a <u>b</u> c d e"
        );
        assert_eq!(copied("---\n¦a: b¦\n---\n\nText"), "");
        assert_eq!(copied("¦---\na: b\n---\n\nText¦"), "<p>Text</p>");
    }

    #[test]
    fn from_the_read_view() {
        let note = "---\ntags: [a]\nstatus: open\n---\n# Title\n\n- [x] Done #home\n- [ ] Not [[A note|that]] :tada:\n\nEnd";
        let read = crate::reading::prepare(note);
        let all = html_of_read(read.text(), &(0..read.text().len())).unwrap();
        assert_eq!(
            all,
            "<p>#a</p>\n<h1>Title</h1><ul><li>☑ Done #home</li><li>☐ Not that 🎉</li></ul><p>End</p>"
        );
    }

    #[test]
    fn a_box_beside_what_is_selected() {
        assert_eq!(
            copied("- [ ] ¦a\n- [x] b¦"),
            "<ul><li>☐ a</li><li>☑ b</li></ul>"
        );
    }

    /// What goes out and comes back is the same note.
    #[test]
    fn copied_and_pasted_again() {
        let note = "# Title\n\nSome **bold**, *italic*, ~~gone~~ and ==marked== `code`.\n\n- [ ] One\n- [x] Two\n  1. Three\n  2. Four\n\n> Said\n>\n> twice\n\n```rust\nlet a = 1;\n\nlet b = 2;\n```\n\n| A | B |\n| --- | --- |\n| 1 | [2](https://example.com/) |\n\nEnd";
        let html = html(note, &(0..note.len())).unwrap();
        assert_eq!(crate::pasted::markdown(&html).unwrap().text, note);
    }
}

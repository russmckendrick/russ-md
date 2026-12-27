//! The marks inside a paragraph: where each pair is and what it goes round (the plan,
//! section 3.37).
//!
//! `**bold**` is drawn as "bold", and in the inline style the marks are out of sight for
//! most of the time. A selection made on what is drawn can then begin or end at a mark
//! that nobody sees, or take one of a pair and not the other. What changes such a
//! selection has to know which marks belong together, and asks here.

use std::ops::Range;

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

use crate::marker;

/// What a pair of marks makes of the words between them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Bold,
    Italic,
    Strike,
    Code,
    Highlight,
    /// The words of a link. The mark that closes it has the address in it.
    Link,
    /// An image, a formula, a footnote's number or a tag of HTML: one thing, and no marks
    /// can go inside it.
    Fixed,
}

/// A pair of marks, as bytes of the text they were looked for in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub form: Form,
    pub open: Range<usize>,
    pub close: Range<usize>,
    /// What is between the marks is not words that other marks can go into: code, a bare
    /// address, or a link to a note by its own name.
    pub solid: bool,
}

impl Span {
    /// The words and their marks.
    pub fn outer(&self) -> Range<usize> {
        self.open.start..self.close.end
    }

    /// What is between the marks.
    pub fn inner(&self) -> Range<usize> {
        self.open.end..self.close.start
    }
}

/// How the marks of a paragraph are read. It is what the read view goes by.
fn options() -> Options {
    Options::ENABLE_WIKILINKS
        | Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_MATH
}

/// Every pair of marks in `text`, in the order they open. One inside another comes after
/// it, and no two cross.
pub fn spans(text: &str) -> Vec<Span> {
    let mut found: Vec<Span> = Vec::new();
    // The link that is open, and how far what is inside it goes.
    let mut link: Option<(usize, usize)> = None;
    let mut highlights: Vec<Range<usize>> = Vec::new();
    // Inside an image's description, which is not drawn as words.
    let mut in_image = 0usize;
    let events = Parser::new_ext(text, options()).into_offset_iter();
    for (event, range) in marker::events(text, events) {
        if in_image > 0 {
            match event {
                Event::Start(Tag::Image { .. }) => in_image += 1,
                Event::End(TagEnd::Image) => in_image -= 1,
                _ => {}
            }
            continue;
        }
        if matches!(event, Event::End(TagEnd::Link)) {
            if let Some((at, end)) = link.take()
                && let Some(span) = found.get_mut(at)
            {
                span.close.start = end.clamp(span.open.end, span.close.end);
            }
            continue;
        }
        if let Some((_, end)) = &mut link {
            *end = (*end).max(range.end);
        }
        let written = &text[range.clone()];
        let marks = |form: Form, open: usize, close: usize, solid: bool| Span {
            form,
            open: range.start..range.start + open,
            close: range.end - close..range.end,
            solid,
        };
        let span = match event {
            Event::Start(Tag::Emphasis) => marks(Form::Italic, 1, 1, false),
            Event::Start(Tag::Strong) => marks(Form::Bold, 2, 2, false),
            Event::Start(Tag::Strikethrough) => {
                let length = if written.starts_with("~~") { 2 } else { 1 };
                marks(Form::Strike, length, length, false)
            }
            Event::Code(_) => {
                let ticks = written.bytes().take_while(|byte| *byte == b'`').count();
                marks(Form::Code, ticks, ticks, true)
            }
            Event::Start(Tag::Link { .. }) => {
                if written.starts_with("[[") && written.ends_with("]]") {
                    let words = written.find('|').map(|at| at + 1);
                    marks(Form::Link, words.unwrap_or(2), 2, words.is_none())
                } else if written.starts_with('<') {
                    marks(Form::Link, 1, 1, true)
                } else if written.starts_with('[') {
                    // Where it closes is known once what is inside it has been seen.
                    link = Some((found.len(), range.start + 1));
                    marks(Form::Link, 1, 0, false)
                } else {
                    continue;
                }
            }
            // The marks of a highlight, which come out of the parser's text as tags.
            Event::InlineHtml(tag) if written == marker::MARK => {
                if &*tag == marker::OPEN {
                    highlights.push(range);
                    continue;
                }
                let Some(open) = highlights.pop() else {
                    continue;
                };
                Span {
                    form: Form::Highlight,
                    open,
                    close: range,
                    solid: false,
                }
            }
            Event::Start(Tag::Image { .. }) => {
                in_image = 1;
                marks(Form::Fixed, written.len(), 0, true)
            }
            Event::InlineMath(_)
            | Event::DisplayMath(_)
            | Event::FootnoteReference(_)
            | Event::InlineHtml(_) => marks(Form::Fixed, written.len(), 0, true),
            _ => continue,
        };
        if span.open.end <= span.close.start {
            found.push(span);
        }
    }
    found.sort_by_key(|span| (span.open.start, std::cmp::Reverse(span.close.end)));
    found
}

/// The paragraphs that `range` touches, whole, as bytes of the note, and the number of the
/// line they begin on. `literal` has the lines, counted from 0, that are code or front
/// matter, as [`crate::markdown::Scan::literal_lines`] gives them.
pub fn paragraphs(
    text: &str,
    range: &Range<usize>,
    literal: &[Range<usize>],
) -> (Range<usize>, usize) {
    let from = crate::inline::floor(text, range.start);
    let to = crate::inline::floor(text, range.end).max(from);
    let mut start = text[..from].rfind('\n').map_or(0, |at| at + 1);
    let mut number = text[..start].matches('\n').count();
    // Back to the blank line before it, or to where the code it is in begins.
    while start > 0 {
        let above = text[..start - 1].rfind('\n').map_or(0, |at| at + 1);
        let in_code = literal
            .iter()
            .any(|lines| lines.start < number && number < lines.end);
        if !in_code && text[above..start].trim().is_empty() {
            break;
        }
        start = above;
        number -= 1;
    }
    let mut end = text[to..].find('\n').map_or(text.len(), |at| to + at);
    while end < text.len() {
        let below = text[end + 1..]
            .find('\n')
            .map_or(text.len(), |at| end + 1 + at);
        if text[end + 1..below].trim().is_empty() {
            break;
        }
        end = below;
    }
    (start..end, number)
}

/// The pairs of marks in the paragraphs that `range` touches, as bytes of the note. What
/// is in `literal` lines is no mark.
pub fn around(text: &str, range: &Range<usize>, literal: &[Range<usize>]) -> Vec<Span> {
    let (Range { start, end }, number) = paragraphs(text, range, literal);
    let mut code: Vec<Range<usize>> = Vec::new();
    if !literal.is_empty() {
        let mut at = start;
        for (line, written) in (number..).zip(text[start..end].split('\n')) {
            if literal.iter().any(|lines| lines.contains(&line)) {
                code.push(at..at + written.len());
            }
            at += written.len() + 1;
        }
    }
    let mut found = spans(&text[start..end]);
    for span in &mut found {
        for mark in [&mut span.open, &mut span.close] {
            *mark = mark.start + start..mark.end + start;
        }
    }
    found.retain(|span| !code.iter().any(|line| line.contains(&span.open.start)));
    found
}

/// Whether a selection is of the marks themselves: it is inside one, or it begins or ends
/// inside one. What is drawn without its marks has no such place, so whoever made this
/// selection could see them, and is changing them.
pub fn is_on_marks(selection: &Range<usize>, spans: &[Span]) -> bool {
    let inside = |mark: &Range<usize>, at: usize| mark.start < at && at < mark.end;
    spans
        .iter()
        .flat_map(|span| [&span.open, &span.close])
        .any(|mark| {
            inside(mark, selection.start)
                || inside(mark, selection.end)
                || (!selection.is_empty()
                    && mark.start <= selection.start
                    && selection.end <= mark.end)
        })
}

/// `selection` without a mark at either end whose partner is not in it. It is the words
/// that are seen to be selected.
pub fn tidy(selection: &Range<usize>, spans: &[Span]) -> Range<usize> {
    let mut range = selection.clone();
    for _ in 0..=spans.len() {
        let before = range.clone();
        for span in spans.iter().filter(|span| span.form != Form::Fixed) {
            let whole = span.outer();
            if range.is_empty() || (range.start <= whole.start && whole.end <= range.end) {
                continue;
            }
            for mark in [&span.open, &span.close] {
                if mark.start <= range.start && range.start < mark.end {
                    range.start = mark.end.min(range.end);
                }
                if mark.start < range.end && range.end <= mark.end {
                    range.end = mark.start.max(range.start);
                }
            }
        }
        if range == before {
            break;
        }
    }
    range
}

/// The markdown of `selection` by itself, which makes what was seen to be selected. A pair
/// of marks with only one of the two in the selection is given the other.
pub fn completed(text: &str, selection: &Range<usize>, spans: &[Span]) -> String {
    let holds = |mark: &Range<usize>| selection.start <= mark.start && mark.end <= selection.end;
    let halves = |span: &&Span| span.form != Form::Fixed && holds(&span.open) != holds(&span.close);
    let mut before: Vec<&Span> = Vec::new();
    let mut after: Vec<&Span> = Vec::new();
    for span in spans.iter().filter(halves) {
        if holds(&span.open) {
            after.push(span);
        } else {
            before.push(span);
        }
    }
    // The pair that is outermost is written outermost.
    before.sort_by_key(|span| std::cmp::Reverse(span.close.start));
    after.sort_by_key(|span| std::cmp::Reverse(span.open.start));
    let mark = |mark: &Range<usize>| text.get(mark.clone()).unwrap_or_default();
    let mut whole: String = before.iter().map(|span| mark(&span.open)).collect();
    whole.push_str(text.get(selection.clone()).unwrap_or_default());
    whole.extend(after.iter().map(|span| mark(&span.close)));
    whole
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each pair of marks as it is written: what opens it, the words, and what closes it.
    fn pairs(text: &str) -> Vec<(Form, &str, &str, &str)> {
        spans(text)
            .into_iter()
            .map(|span| {
                (
                    span.form,
                    &text[span.open.clone()],
                    &text[span.inner()],
                    &text[span.close.clone()],
                )
            })
            .collect()
    }

    #[test]
    fn each_kind_of_mark_is_found_with_what_it_goes_round() {
        assert_eq!(
            pairs("**a** _b_ ~~c~~ `d` ==e=="),
            [
                (Form::Bold, "**", "a", "**"),
                (Form::Italic, "_", "b", "_"),
                (Form::Strike, "~~", "c", "~~"),
                (Form::Code, "`", "d", "`"),
                (Form::Highlight, "==", "e", "=="),
            ]
        );
        assert_eq!(
            pairs("[a **b**](c \"d\") [[E]] [[F#g|h]] <https://i.j> [k][l]\n\n[l]: m"),
            [
                (Form::Link, "[", "a **b**", "](c \"d\")"),
                (Form::Bold, "**", "b", "**"),
                (Form::Link, "[[", "E", "]]"),
                (Form::Link, "[[F#g|", "h", "]]"),
                (Form::Link, "<", "https://i.j", ">"),
                (Form::Link, "[", "k", "][l]"),
            ]
        );
        assert_eq!(
            pairs("![a *b*](c) $d*e*$ `*f*` \\*g\\*"),
            [
                (Form::Fixed, "![a *b*](c)", "", ""),
                (Form::Fixed, "$d*e*$", "", ""),
                (Form::Code, "`", "*f*", "`"),
            ]
        );
        assert_eq!(
            pairs("[![a](b)](c)"),
            [
                (Form::Link, "[", "![a](b)", "](c)"),
                (Form::Fixed, "![a](b)", "", ""),
            ]
        );
    }

    #[test]
    fn only_the_paragraphs_a_range_touches_are_read_and_code_never_is() {
        let text = "**a**\n\nb *c*\nd ~~e~~\n\n```\n*f*\n\n*g*\n```\n*h*\n";
        let literal = crate::markdown::scan(text).literal_lines();
        let at = |found: &str| {
            let from = text.find(found).unwrap_or(text.len());
            around(text, &(from..from), &literal)
                .into_iter()
                .map(|span| &text[span.inner()])
                .collect::<Vec<_>>()
        };
        assert_eq!(at("**a"), ["a"]);
        assert_eq!(at("d ~"), ["c", "e"]);
        assert_eq!(at("*g*"), ["h"]);
        assert_eq!(at("*h*"), ["h"]);
        assert_eq!(around(text, &(0..text.len()), &literal).len(), 4);
    }

    #[test]
    fn a_selection_loses_a_mark_that_has_no_partner_in_it() {
        let tidied = |note: &str| {
            let text = note.replace(['‹', '›'], "");
            let start = note.find('‹').unwrap_or(0);
            let end = note.find('›').map_or(text.len(), |at| at - '‹'.len_utf8());
            let spans = spans(&text);
            let range = tidy(&(start..end), &spans);
            (text[range].to_owned(), is_on_marks(&(start..end), &spans))
        };
        assert_eq!(tidied("a **‹bold** ›b"), ("bold** ".into(), false));
        assert_eq!(tidied("a **‹bold**› b"), ("bold".into(), false));
        assert_eq!(tidied("a ‹**bold**› b"), ("**bold**".into(), false));
        assert_eq!(tidied("a ***‹x***› b"), ("x".into(), false));
        assert_eq!(tidied("[‹it](https://a.b)› b"), ("it".into(), false));
        assert!(tidied("[it](‹https›://a.b) b").1);
        assert!(tidied("a ‹**›bold** b").1);
        assert!(tidied("a *‹*bo›ld** b").1);
    }

    #[test]
    fn what_is_copied_has_both_marks_of_a_pair() {
        let copied = |note: &str| {
            let text = note.replace(['‹', '›'], "");
            let start = note.find('‹').unwrap_or(0);
            let end = note.find('›').map_or(text.len(), |at| at - '‹'.len_utf8());
            let spans = spans(&text);
            completed(&text, &tidy(&(start..end), &spans), &spans)
        };
        assert_eq!(copied("‹Anna **B›**"), "Anna **B**");
        assert_eq!(copied("wit‹h ==lit== and `co›de` in"), "h ==lit== and `co`");
        assert_eq!(
            copied("a **bo‹ld** and [it› is](https://a.b) b"),
            "**ld** and [it](https://a.b)"
        );
        assert_eq!(copied("a ***b‹oth* one› two**"), "*oth* one");
        assert_eq!(copied("a **b‹ol›d** b"), "ol");
        assert_eq!(copied("a ‹**bold**› b"), "**bold**");
    }
}

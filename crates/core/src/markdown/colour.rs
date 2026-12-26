//! The colours the source view adds to what the scan marks: headings, the text of links,
//! addresses written out, inline code, HTML, and the code in fenced blocks (the design
//! document, section 6.3).
//!
//! These lie under the scan's own styles. Where the scan gives a colour, the muted marks,
//! wiki links and tags, that colour is the one drawn. So the address in `[text](address)`
//! stays muted.

use std::ops::Range;

use super::{Fence, Scan, bare_url, link_at};
use crate::export::{Highlighter, Token};

/// Which of the theme's colours a stretch of the source takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colour {
    /// Headings, HTML tag names, and keywords in code.
    Keyword,
    /// A link's text, and functions in code.
    Function,
    /// HTML attribute names, and types in code.
    Type,
    /// Addresses, attribute values, inline code, and strings in code.
    String,
    /// HTML brackets and comments.
    Muted,
}

impl From<Token> for Colour {
    fn from(token: Token) -> Self {
        match token {
            Token::Keyword => Colour::Keyword,
            Token::Function => Colour::Function,
            Token::Type => Colour::Type,
            Token::String => Colour::String,
        }
    }
}

/// The coloured stretches of `text`, as ranges of bytes in order, none overlapping.
/// `scan` is the scan of the same text, and `code` reads the fenced blocks.
pub fn colours(text: &str, scan: &Scan, code: &dyn Highlighter) -> Vec<(Range<usize>, Colour)> {
    let mut paint: Vec<Option<Colour>> = vec![None; text.len()];
    // What is not markdown or HTML to be read: front matter, fenced blocks and inline code.
    let mut literal = vec![false; text.len()];

    let mut lines = Vec::new();
    let mut offset = 0;
    for line in text.split('\n') {
        lines.push(offset..offset + line.len());
        offset += line.len() + 1;
    }
    for rows in scan.literal_lines() {
        if let (Some(first), Some(last)) =
            (lines.get(rows.start), lines.get(rows.end.wrapping_sub(1)))
        {
            literal[first.start..last.end].fill(true);
        }
    }
    for rows in &scan.code_blocks {
        fenced(text, &lines, rows.clone(), code, &mut paint);
    }
    for span in scan.spans.iter().filter(|span| span.style.code) {
        fill(&mut paint, span.range.clone(), Colour::String);
        if let Some(bytes) = literal.get_mut(span.range.clone()) {
            bytes.fill(true);
        }
    }
    for range in &lines {
        if literal.get(range.start) != Some(&true) || !literal[range.clone()].iter().all(|l| *l) {
            markdown(&text[range.clone()], range.start, &literal, &mut paint);
        }
    }
    html(text, &literal, &mut paint);
    runs(&paint)
}

/// The colours of a piece that is HTML from end to end, such as a block of it.
pub fn html_colours(text: &str) -> Vec<(Range<usize>, Colour)> {
    let mut paint = vec![None; text.len()];
    html(text, &vec![false; text.len()], &mut paint);
    runs(&paint)
}

/// The stretches of one colour.
fn runs(paint: &[Option<Colour>]) -> Vec<(Range<usize>, Colour)> {
    let mut found = Vec::new();
    let mut start = 0;
    while start < paint.len() {
        let colour = paint[start];
        let mut end = start + 1;
        while end < paint.len() && paint[end] == colour {
            end += 1;
        }
        if let Some(colour) = colour {
            found.push((start..end, colour));
        }
        start = end;
    }
    found
}

fn fill(paint: &mut [Option<Colour>], range: Range<usize>, colour: Colour) {
    if let Some(bytes) = paint.get_mut(range) {
        bytes.fill(Some(colour));
    }
}

/// The code inside one fenced block, in the colours of the language its fence names.
fn fenced(
    text: &str,
    lines: &[Range<usize>],
    rows: Range<usize>,
    code: &dyn Highlighter,
    paint: &mut [Option<Colour>],
) {
    let line = |row: usize| lines.get(row).map(|range| &text[range.clone()]);
    let Some(open) = line(rows.start) else {
        return;
    };
    let info = open.trim_start();
    let language = info
        .trim_start_matches(['`', '~'])
        .trim_start()
        .split([' ', '\t', ',', '{'])
        .next()
        .unwrap_or_default();
    if language.is_empty() {
        return;
    }
    // The last row is the closing fence, unless the note ends before there is one.
    let mut end = rows.end;
    if end > rows.start + 1
        && let Some(fence) = Fence::open(open)
        && line(end - 1).is_some_and(|last| fence.closed_by(last))
    {
        end -= 1;
    }
    let (Some(first), Some(last)) = (lines.get(rows.start + 1), lines.get(end.wrapping_sub(1)))
    else {
        return;
    };
    if first.start >= last.end {
        return;
    }
    for (range, token) in code.highlight(language, &text[first.start..last.end]) {
        fill(
            paint,
            first.start + range.start..first.start + range.end,
            token.into(),
        );
    }
}

/// A line's heading and links.
fn markdown(line: &str, base: usize, literal: &[bool], paint: &mut [Option<Colour>]) {
    let rest = line.trim_start_matches([' ', '>']);
    let level = rest.bytes().take_while(|byte| *byte == b'#').count();
    if (1..=6).contains(&level) && rest[level..].chars().next().is_none_or(char::is_whitespace) {
        fill(paint, base..base + line.len(), Colour::Keyword);
    }
    // `[reference]: address`
    if rest.starts_with('[')
        && let Some(colon) = rest.find("]:")
    {
        let start = line.len() - rest.len() + colon + 2;
        fill(paint, base + start..base + line.len(), Colour::String);
        return;
    }
    let bytes = line.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        if literal.get(base + at) == Some(&true) {
            at += 1;
            continue;
        }
        if bytes[at] == b'['
            && bytes.get(at + 1) != Some(&b'[')
            && let Some((text_end, end)) = link_at(line, at)
        {
            fill(paint, base + at + 1..base + text_end, Colour::Function);
            // The address is a mark, and muted. A link's text may hold an image, which
            // is a link too.
            at = if line[at + 1..text_end].contains('[') {
                at + 1
            } else {
                end
            };
            continue;
        }
        if bytes[at].is_ascii_alphabetic()
            && line.is_char_boundary(at)
            && let Some(end) = bare_url(line, at)
        {
            fill(paint, base + at..base + end, Colour::String);
            at = end;
            continue;
        }
        at += 1;
    }
}

/// HTML tags and comments. A tag may run over several lines, but not over a blank one,
/// and is coloured once its `>` is there.
fn html(text: &str, literal: &[bool], paint: &mut [Option<Colour>]) {
    let mut at = 0;
    while let Some(found) = text.get(at..).and_then(|rest| rest.find('<')) {
        let start = at + found;
        at = start + 1;
        if literal[start] {
            continue;
        }
        if text[start..].starts_with("<!--") {
            if let Some(length) = text[start..].find("-->") {
                at = start + length + 3;
                fill(paint, start..at, Colour::Muted);
            }
            continue;
        }
        if let Some((pieces, end)) = tag(text, start) {
            for (range, colour) in pieces {
                fill(paint, range, colour);
            }
            at = end;
        }
    }
}

/// The pieces of a tag, and where it ends.
type Tag = (Vec<(Range<usize>, Colour)>, usize);

/// The tag whose `<` is at `start`, if there is one there.
fn tag(text: &str, start: usize) -> Option<Tag> {
    let bytes = text.as_bytes();
    let byte = |at: usize| bytes.get(at).copied();
    let while_from = |mut at: usize, keep: fn(u8) -> bool| {
        while byte(at).is_some_and(keep) {
            at += 1;
        }
        at
    };
    let name = start + 1 + usize::from(byte(start + 1) == Some(b'/'));
    if !byte(name)?.is_ascii_alphabetic() {
        return None;
    }
    let mut at = while_from(name, |b| b.is_ascii_alphanumeric() || b == b'-');
    // `<https://…>` and `<a@b.com>` are addresses, not tags.
    if !matches!(byte(at)?, b'>' | b'/' | b' ' | b'\t' | b'\n') {
        return None;
    }
    let mut pieces = vec![(start..name, Colour::Muted), (name..at, Colour::Keyword)];
    loop {
        let from = at;
        at = while_from(at, |b| b.is_ascii_whitespace());
        if text[from..at].matches('\n').count() > 1 {
            return None;
        }
        match byte(at)? {
            b'>' => {
                pieces.push((at..at + 1, Colour::Muted));
                return Some((pieces, at + 1));
            }
            b'<' => return None,
            b'/' => {
                pieces.push((at..at + 1, Colour::Muted));
                at += 1;
                continue;
            }
            _ => {}
        }
        let end = while_from(at, |b| {
            !b.is_ascii_whitespace() && !matches!(b, b'=' | b'>' | b'/' | b'<')
        });
        // A stray `=` is stepped over.
        if end == at {
            at += 1;
            continue;
        }
        pieces.push((at..end, Colour::Type));
        at = while_from(end, |b| b == b' ' || b == b'\t');
        if byte(at) != Some(b'=') {
            continue;
        }
        pieces.push((at..at + 1, Colour::Muted));
        at = while_from(at + 1, |b| b.is_ascii_whitespace());
        let end = match byte(at)? {
            // Not past a blank line, so that a quote left open costs little.
            quote @ (b'"' | b'\'') => {
                let rest = &text[at + 1..];
                let paragraph = &rest[..rest.find("\n\n").unwrap_or(rest.len())];
                at + 2 + paragraph.find(char::from(quote))?
            }
            _ => while_from(at, |b| !b.is_ascii_whitespace() && b != b'>'),
        };
        pieces.push((at..end, Colour::String));
        at = end;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::scan;

    /// Calls `let` a keyword, and says which language it was asked for.
    struct Lets;

    impl Highlighter for Lets {
        fn highlight(&self, language: &str, code: &str) -> Vec<(Range<usize>, Token)> {
            assert_eq!(language, "rust");
            code.match_indices("let")
                .map(|(at, word)| (at..at + word.len(), Token::Keyword))
                .collect()
        }
    }

    fn found(text: &str) -> Vec<(&str, Colour)> {
        colours(text, &scan(text), &Lets)
            .into_iter()
            .map(|(range, colour)| (&text[range], colour))
            .collect()
    }

    #[test]
    fn html_is_coloured_over_lines() {
        use Colour::{Keyword, Muted, String, Type};
        assert_eq!(
            found("<img src=\"a.png\"\n  width=560 hidden/>\n<!-- a\n<b> -->"),
            [
                ("<", Muted),
                ("img", Keyword),
                ("src", Type),
                ("=", Muted),
                ("\"a.png\"", String),
                ("width", Type),
                ("=", Muted),
                ("560", String),
                ("hidden", Type),
                ("/>", Muted),
                ("<!-- a\n<b> -->", Muted),
            ]
        );
        assert_eq!(found("</p>"), [("</", Muted), ("p", Keyword), (">", Muted)]);
    }

    #[test]
    fn what_only_looks_like_html_is_left() {
        for text in [
            "a < b > c",
            "<p align=\"x\n\ny\">",
            "<p",
            "<!-- open",
            "é <é> <",
            "<sam@example.com>",
        ] {
            assert!(
                found(text).iter().all(|(_, c)| *c == Colour::String),
                "{text}"
            );
        }
        // Code is code, whatever it looks like.
        assert_eq!(found("`<p>`")[0], ("<p>", Colour::String));
        assert_eq!(found("`<p>`").len(), 1);
    }

    #[test]
    fn markdown_takes_colours() {
        use Colour::{Function, Keyword, String};
        assert_eq!(found("## Aims"), [("## Aims", Keyword)]);
        assert_eq!(found("#tag"), []);
        assert_eq!(
            found("see [the page](a.md), https://x.io/a."),
            [("the page", Function), ("https://x.io/a", String)]
        );
        assert_eq!(found("[ref]: a.png"), [(" a.png", String)]);
        let badge = found("[![badge](b.svg)](c.md)");
        assert!(badge.iter().all(|(_, colour)| *colour == Function));
        assert_eq!(found("[[Note]]"), []);
    }

    #[test]
    fn fenced_code_is_read_in_its_language() {
        let text = "```rust\nlet a = 1;\n<p>\n```\nlet";
        assert_eq!(found(text), [("let", Colour::Keyword)]);
        // Unclosed, it runs to the end of the note.
        assert_eq!(found("```rust\nlet"), [("let", Colour::Keyword)]);
        // With no language or no code, there is nothing to read.
        assert_eq!(found("```\nlet\n```"), []);
        assert_eq!(found("```rust\n```"), []);
        assert_eq!(found("```rust"), []);
    }
}

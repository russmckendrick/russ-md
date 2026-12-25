//! Highlighted words, `==like this==` (the plan, section 3.7).
//!
//! CommonMark has no mark for a highlight. Two equals signs either side is what other
//! markdown editors use, so a note keeps its highlights in them. The marks pair as `~~`
//! does, with one rule more, so that code written in a sentence stays as it is: in
//! `x==1 and y==2` both marks are up against a word on their outer side and there is a
//! space between them, and that is no highlight.
//!
//! Every place that draws a note goes by what is here, apart from the text view of the
//! read and inline views, which has the same rules in `patches/gpui-base/`.

use std::ops::Range;

use pulldown_cmark::{CowStr, Event, Tag};

pub const MARK: &str = "==";

/// What stands for the marks among a parser's events. A highlight that was written as
/// HTML, which is how an import from Bear once wrote one, comes out the same.
pub const OPEN: &str = "<mark>";
pub const CLOSE: &str = "</mark>";

/// Two equals signs that may begin a highlight, end one, or both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub at: usize,
    opens: bool,
    closes: bool,
    after_word: bool,
    before_word: bool,
}

/// How many equals signs there are at `at`, and the mark they are, if they are one.
pub fn run(text: &str, at: usize) -> (usize, Option<Run>) {
    let length = text[at..].bytes().take_while(|byte| *byte == b'=').count();
    let before = text[..at].chars().next_back();
    let after = text[at + length..].chars().next();
    let space = |c: Option<char>| c.is_none_or(char::is_whitespace);
    let word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric());
    let slashes = text[..at].bytes().rev().take_while(|byte| *byte == b'\\');
    let mark = length == MARK.len() && before != Some('=') && slashes.count() % 2 == 0;
    let run = mark.then(|| Run {
        at,
        opens: !space(after),
        closes: !space(before),
        after_word: word(before),
        before_word: word(after),
    });
    (length, run)
}

/// The highlights that `runs`, in order, make: where each one's two marks are.
pub fn pairs(text: &str, runs: &[Run]) -> Vec<(usize, usize)> {
    let mut open: Vec<Run> = Vec::new();
    let mut pairs = Vec::new();
    for run in runs {
        if run.closes
            && let Some(at) = open.iter().rposition(|open| goes_round(text, open, run))
        {
            pairs.push((open[at].at, run.at));
            // What was opened inside cannot be closed outside.
            open.truncate(at);
        } else if run.opens {
            open.push(*run);
        }
    }
    pairs.sort_unstable();
    pairs
}

fn goes_round(text: &str, open: &Run, close: &Run) -> bool {
    let inside = &text[open.at + MARK.len()..close.at];
    !(open.after_word && close.before_word && inside.contains(char::is_whitespace))
}

/// The marks in one line of a note, in order, leaving out what is in backticks.
fn in_line(line: &str) -> Vec<usize> {
    let bytes = line.as_bytes();
    let mut runs = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        at += match bytes[at] {
            b'`' => {
                let ticks = bytes[at..].iter().take_while(|byte| **byte == b'`').count();
                let rest = &line[at + ticks..];
                rest.find(&line[at..at + ticks])
                    .map_or(ticks, |end| ticks + end + ticks)
            }
            b'=' => {
                let (length, run) = run(line, at);
                runs.extend(run);
                length
            }
            _ => 1,
        };
    }
    let mut marks: Vec<usize> = pairs(line, &runs)
        .into_iter()
        .flat_map(|(open, close)| [open, close])
        .collect();
    marks.sort_unstable();
    marks
}

/// A line without the marks of its highlights.
pub fn without(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut from = 0;
    for at in in_line(line) {
        out.push_str(&line[from..at]);
        from = at + MARK.len();
    }
    out.push_str(&line[from..]);
    out
}

/// Whether words with these marks round them are a highlight, between what is before and
/// after them.
pub fn holds(before: Option<char>, words: &str, after: Option<char>) -> bool {
    let word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric());
    !(words.is_empty()
        || words.starts_with(char::is_whitespace)
        || words.ends_with(char::is_whitespace)
        || (word(before) && word(after) && words.contains(char::is_whitespace)))
}

/// A parser's events with the marks of highlights taken out of the text and [`OPEN`] and
/// [`CLOSE`] in their places. Both marks of one are in the same paragraph, and in the same
/// link or emphasis if they are in one.
pub fn events<'a>(
    source: &str,
    events: impl Iterator<Item = (Event<'a>, Range<usize>)>,
) -> Vec<(Event<'a>, Range<usize>)> {
    let events: Vec<_> = events.collect();
    if !source.contains(MARK) {
        return events;
    }
    // The marks in the text straight inside each element that is open.
    let mut within: Vec<(bool, Vec<Run>)> = vec![(false, Vec::new())];
    let mut marks: Vec<(usize, &str)> = Vec::new();
    let mut settle = |runs: &[Run]| {
        for (open, close) in pairs(source, runs) {
            marks.extend([(open, OPEN), (close, CLOSE)]);
        }
    };
    for (event, range) in &events {
        match event {
            Event::Start(tag) => {
                let literal = matches!(
                    tag,
                    Tag::CodeBlock(_) | Tag::HtmlBlock | Tag::MetadataBlock(_)
                );
                within.push((literal, Vec::new()));
            }
            Event::End(_) => {
                if within.len() > 1
                    && let Some((_, runs)) = within.pop()
                {
                    settle(&runs);
                }
            }
            Event::Text(text) if source.get(range.clone()) == Some(&**text) => {
                if let Some((false, runs)) = within.last_mut() {
                    let mut at = range.start;
                    while let Some(next) = source[at..range.end].find('=') {
                        let (length, run) = run(source, at + next);
                        runs.extend(run);
                        at = (at + next + length).min(range.end);
                    }
                }
            }
            _ => {}
        }
    }
    for (_, runs) in &within {
        settle(runs);
    }
    if marks.is_empty() {
        return events;
    }
    marks.sort_unstable();
    let mut marks = marks.into_iter().peekable();
    let mut out = Vec::with_capacity(events.len() + 8);
    for (event, range) in events {
        let Event::Text(text) = &event else {
            out.push((event, range));
            continue;
        };
        let mut from = range.start;
        while let Some((at, tag)) = marks.next_if(|(at, _)| *at < range.end) {
            if at > from {
                let piece = text[from - range.start..at - range.start].to_owned();
                out.push((Event::Text(CowStr::from(piece)), from..at));
            }
            from = at + MARK.len();
            out.push((Event::InlineHtml(CowStr::from(tag.to_owned())), at..from));
        }
        if from == range.start {
            out.push((event, range));
        } else if from < range.end {
            let piece = text[from - range.start..].to_owned();
            out.push((Event::Text(CowStr::from(piece)), from..range.end));
        }
    }
    out
}

/// Whether some inline HTML begins a highlight, or ends one.
pub fn tag(html: &str) -> Option<bool> {
    let name = html.trim_start_matches(['<', '/']);
    let named = name
        .get(..4)
        .is_some_and(|name| name.eq_ignore_ascii_case("mark"))
        && !name[4..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '-');
    named.then(|| !html.starts_with("</"))
}

/// What the tests here and of the text view, which has its own copy of these rules, are
/// both held to: a note, and what is shown with `[` and `]` round its highlights.
#[doc(hidden)]
pub const CASES: [(&str, &str); 16] = [
    ("a ==b== c", "a [b] c"),
    ("==b c==, ==d==", "[b c], [d]"),
    ("un==believ==able", "un[believ]able"),
    ("x==1 and y==2", "x==1 and y==2"),
    ("a == b == c", "a == b == c"),
    ("==a", "==a"),
    ("===a===", "===a==="),
    ("\\==a==", "==a=="),
    ("==a `==` b==", "[a == b]"),
    ("==a **b** c==", "[a b c]"),
    ("==a **b== c**", "==a b== c"),
    ("**==b==**", "[b]"),
    ("==**b**==", "[b]"),
    ("[a ==b==](c)", "a [b]"),
    ("==日本 語==です", "[日本 語]です"),
    ("==a ==b== c==", "[a [b] c]"),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(text: &str) -> String {
        let parser = pulldown_cmark::Parser::new_ext(text, crate::links::options());
        let mut out = String::new();
        for (event, _) in events(text, parser.into_offset_iter()) {
            match event {
                Event::Text(text) | Event::Code(text) => out.push_str(&text),
                Event::InlineHtml(html) => match tag(&html) {
                    Some(true) => out.push('['),
                    Some(false) => out.push(']'),
                    None => {}
                },
                _ => {}
            }
        }
        out
    }

    #[test]
    fn two_equals_signs_either_side_are_a_highlight() {
        for (text, wanted) in CASES {
            assert_eq!(shown(text), wanted, "{text}");
        }
        assert_eq!(shown("```\n==a==\n```\n"), "==a==\n");
        assert_eq!(shown("==a\nb=="), "[ab]");
        assert_eq!(shown("==a\n\nb=="), "==ab==");
        assert_eq!(shown("a <MARK>b</mark> <marker>"), "a [b] ");
    }

    #[test]
    fn a_line_is_shown_without_its_marks() {
        assert_eq!(
            without("a ==b== `==c==` x==1 y==2"),
            "a b `==c==` x==1 y==2"
        );
        assert_eq!(without("a `b ==c=="), "a `b c");
    }

    #[test]
    fn the_places_in_the_note_are_kept() {
        let text = "a ==b== c";
        let parser = pulldown_cmark::Parser::new_ext(text, crate::links::options());
        for (event, range) in events(text, parser.into_offset_iter()) {
            if let Event::Text(words) = event {
                assert_eq!(&text[range], &*words);
            }
        }
    }
}

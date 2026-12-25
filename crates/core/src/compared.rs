//! The lines of a comparison as they are drawn: each for what it is, a heading or a task
//! or a quotation, with its markdown marks taken out as in the read view (the plan,
//! section 3.25).
//!
//! A line whose only change is in something that would not be seen, such as the address of
//! a link, is drawn as its markdown, so that a line marked as changed always shows how.

use std::ops::Range;

use pulldown_cmark::{Event, Parser, Tag, TagEnd};

use crate::compare::{Comparison, Kind, Line};
use crate::{links, markdown, marker, text};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Blank,
    Text,
    Heading(u8),
    /// A line of a list, and how far in it is.
    Item(u8),
    Task {
        depth: u8,
        done: bool,
    },
    Quote,
    /// Code, front matter and tables, which are shown as they are written.
    Source,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    /// The words that changed.
    pub marked: bool,
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub highlight: bool,
    pub link: bool,
    pub code: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drawn {
    pub kind: Kind,
    pub shape: Shape,
    /// What stands before a line of a list that is not a task: a bullet, or its number.
    pub bullet: Option<String>,
    pub text: String,
    /// In order, without overlaps. A stretch with nothing to it is left out.
    pub looks: Vec<(Range<usize>, Look)>,
}

/// Makes the lines of a comparison of these two texts ready to be drawn.
pub fn draw(was: &str, now: &str, comparison: &Comparison) -> Vec<Drawn> {
    let mut was = Literal::of(was);
    let mut now = Literal::of(now);
    comparison
        .lines
        .iter()
        .map(|line| {
            let literal = match line.kind {
                Kind::Same => {
                    was.next();
                    now.next()
                }
                Kind::Added => now.next(),
                Kind::Removed => was.next(),
            };
            draw_line(line, literal)
        })
        .collect()
}

/// The lines that differ between two texts, ready to be drawn.
pub fn changed(was: &str, now: &str) -> Vec<Drawn> {
    draw(was, now, &crate::compare::compare(was, now))
        .into_iter()
        .filter(|line| line.kind != Kind::Same)
        .collect()
}

impl Drawn {
    /// The same line, as one that has not changed.
    pub fn unmarked(mut self) -> Drawn {
        self.kind = Kind::Same;
        for (_, look) in &mut self.looks {
            look.marked = false;
        }
        self
    }
}

/// Whether each line of a text, taken in order, is code or front matter.
struct Literal {
    lines: Vec<Range<usize>>,
    at: usize,
}

impl Literal {
    fn of(note: &str) -> Literal {
        let mut lines = markdown::scan(&text::decode(note).0).literal_lines();
        lines.reverse();
        Literal { lines, at: 0 }
    }

    fn next(&mut self) -> bool {
        while self.lines.last().is_some_and(|lines| lines.end <= self.at) {
            self.lines.pop();
        }
        let literal = self
            .lines
            .last()
            .is_some_and(|lines| lines.contains(&self.at));
        self.at += 1;
        literal
    }
}

/// Makes one line ready. `literal` says that it is code or front matter.
pub fn draw_line(line: &Line, literal: bool) -> Drawn {
    let source = line.text.as_str();
    let as_written = |shape| Drawn {
        kind: line.kind,
        shape,
        bullet: None,
        text: source.to_owned(),
        looks: line
            .marks
            .iter()
            .map(|range| {
                let look = Look {
                    marked: true,
                    ..Look::default()
                };
                (range.clone(), look)
            })
            .collect(),
    };
    if source.trim().is_empty() {
        return Drawn {
            text: String::new(),
            looks: Vec::new(),
            ..as_written(Shape::Blank)
        };
    }
    if literal || source.trim_start().starts_with('|') {
        return as_written(Shape::Source);
    }
    let (shape, bullet, start) = shape_of(source);
    let Some(pieces) = pieces(&source[start..], start) else {
        return as_written(Shape::Text);
    };
    let told = matches!(shape, Shape::Heading(_) | Shape::Task { .. });
    let seen = line.marks.iter().all(|mark| {
        source[mark.clone()].trim().is_empty()
            || (told && mark.start < start)
            || pieces.iter().any(|piece| overlap(&piece.source, mark))
    });
    if !seen {
        return as_written(Shape::Text);
    }

    let mut text = String::new();
    let mut looks: Vec<(Range<usize>, Look)> = Vec::new();
    let mut push = |words: &str, look: Look| {
        let start = text.len();
        text.push_str(words);
        if words.is_empty() || look == Look::default() {
            return;
        }
        match looks.last_mut() {
            Some((range, last)) if range.end == start && *last == look => range.end = text.len(),
            _ => looks.push((start..text.len(), look)),
        }
    };
    for piece in &pieces {
        let whole = piece.source.len() == piece.text.len();
        if !whole {
            // Something written another way, such as `&amp;`: marked whole or not at all.
            let marked = line.marks.iter().any(|mark| overlap(&piece.source, mark));
            push(
                &piece.text,
                Look {
                    marked,
                    ..piece.look
                },
            );
            continue;
        }
        let mut at = piece.source.start;
        for mark in line
            .marks
            .iter()
            .filter(|mark| overlap(&piece.source, mark))
        {
            let from = mark.start.max(at);
            let to = mark.end.min(piece.source.end);
            let words = |range: Range<usize>| {
                &piece.text[range.start - piece.source.start..range.end - piece.source.start]
            };
            push(words(at..from), piece.look);
            push(
                words(from..to),
                Look {
                    marked: true,
                    ..piece.look
                },
            );
            at = to;
        }
        push(&piece.text[at - piece.source.start..], piece.look);
    }
    Drawn {
        kind: line.kind,
        shape,
        bullet,
        text,
        looks,
    }
}

fn overlap(one: &Range<usize>, other: &Range<usize>) -> bool {
    one.start < other.end && other.start < one.end
}

/// What a line is, what stands before it if it is in a list, and where its words start.
fn shape_of(source: &str) -> (Shape, Option<String>, usize) {
    let rest = source.trim_start();
    let indent = source.len() - rest.len();
    let across: usize = source[..indent]
        .chars()
        .map(|character| if character == '\t' { 4 } else { 1 })
        .sum();
    let depth = (across / 2).min(5) as u8;
    let after = |marker: usize| {
        let words = &rest[marker..];
        indent + marker + (words.len() - words.trim_start().len())
    };
    let hashes = rest.bytes().take_while(|byte| *byte == b'#').count();
    if (1..=6).contains(&hashes) && rest[hashes..].starts_with([' ', '\t']) {
        return (Shape::Heading(hashes as u8), None, after(hashes));
    }
    if rest.starts_with('>') {
        let marks = rest.len() - rest.trim_start_matches(['>', ' ']).len();
        return (Shape::Quote, None, after(marks));
    }
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let marker = if rest.starts_with(['-', '*', '+']) {
        Some(1)
    } else if (1..=9).contains(&digits) && rest[digits..].starts_with(['.', ')']) {
        Some(digits + 1)
    } else {
        None
    };
    if let Some(marker) = marker.filter(|marker| rest[*marker..].starts_with([' ', '\t'])) {
        let words = after(marker);
        let bytes = &source.as_bytes()[words..];
        let boxed = bytes.len() >= 3
            && bytes[0] == b'['
            && matches!(bytes[1], b' ' | b'x' | b'X')
            && bytes[2] == b']'
            && bytes.get(3).is_none_or(|byte| matches!(byte, b' ' | b'\t'));
        if boxed {
            let done = bytes[1] != b' ';
            return (Shape::Task { depth, done }, None, after(words - indent + 3));
        }
        // A rule, `- - -`, has nothing else on its line and is not a list.
        if !source[words..].trim_matches(['-', '*', ' ']).is_empty() || source[words..].is_empty() {
            let bullet = if digits > 0 { &rest[..marker] } else { "•" };
            return (Shape::Item(depth), Some(bullet.to_owned()), words);
        }
    }
    (Shape::Text, None, indent)
}

/// Words that are seen, and where they are in the line.
struct Piece {
    source: Range<usize>,
    text: String,
    look: Look,
}

/// The words of a line with its marks taken out. `None` when it has something that
/// cannot be shown as words, and is to be shown as it is written.
fn pieces(body: &str, start: usize) -> Option<Vec<Piece>> {
    let mut pieces: Vec<Piece> = Vec::new();
    let mut look = Look::default();
    let mut outer = Vec::new();
    let parser = Parser::new_ext(body, links::options()).into_offset_iter();
    for (event, range) in marker::events(body, parser) {
        let mut push = |range: Range<usize>, text: String, look| {
            pieces.push(Piece {
                source: start + range.start..start + range.end,
                text,
                look,
            });
        };
        match event {
            Event::Start(tag) => {
                outer.push(look);
                match tag {
                    Tag::Strong => look.bold = true,
                    Tag::Emphasis => look.italic = true,
                    Tag::Strikethrough => look.strike = true,
                    Tag::Link { .. } => look.link = true,
                    Tag::Image { .. } | Tag::CodeBlock(_) | Tag::MetadataBlock(_) => return None,
                    _ => {}
                }
            }
            Event::End(TagEnd::Image) => return None,
            Event::End(_) => look = outer.pop().unwrap_or_default(),
            Event::Text(text) => push(range, text.into_string(), look),
            Event::Code(code) => {
                let inside = body[range.clone()].find(&*code).map(|at| range.start + at);
                let range = inside.map_or(range, |at| at..at + code.len());
                push(range, code.into_string(), Look { code: true, ..look });
            }
            Event::InlineHtml(html) if marker::tag(&html).is_some() => {
                look.highlight = marker::tag(&html) == Some(true);
            }
            Event::InlineHtml(_)
            | Event::InlineMath(_)
            | Event::DisplayMath(_)
            | Event::FootnoteReference(_) => {
                let text = body[range.clone()].to_owned();
                push(range, text, look);
            }
            Event::Html(_) | Event::Rule | Event::TaskListMarker(_) => return None,
            Event::SoftBreak | Event::HardBreak => {}
        }
    }
    let nothing = pieces.iter().all(|piece| piece.text.trim().is_empty());
    (!nothing || body.trim().is_empty()).then_some(pieces)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compare::compare;

    fn drawn(was: &str, now: &str) -> Vec<Drawn> {
        draw(was, now, &compare(was, now))
    }

    fn one(source: &str) -> Drawn {
        let line = Line {
            kind: Kind::Same,
            text: source.into(),
            marks: Vec::new(),
        };
        draw_line(&line, false)
    }

    fn marked(line: &Drawn) -> Vec<&str> {
        line.looks
            .iter()
            .filter(|(_, look)| look.marked)
            .map(|(range, _)| &line.text[range.clone()])
            .collect()
    }

    #[test]
    fn a_line_is_drawn_for_what_it_is() {
        let shapes: Vec<(Shape, String)> = [
            "# Plan",
            "### Deeper",
            "#tag at the start",
            "- [ ] Book it",
            "  * [x] Booked",
            "- a point",
            "12. twelfth",
            "> said",
            "| a | b |",
            "Words",
            "",
            "---",
            "2026 was a year",
        ]
        .map(|source| {
            let line = one(source);
            (line.shape, line.text)
        })
        .into();
        let expected = [
            (Shape::Heading(1), "Plan"),
            (Shape::Heading(3), "Deeper"),
            (Shape::Text, "#tag at the start"),
            (
                Shape::Task {
                    depth: 0,
                    done: false,
                },
                "Book it",
            ),
            (
                Shape::Task {
                    depth: 1,
                    done: true,
                },
                "Booked",
            ),
            (Shape::Item(0), "a point"),
            (Shape::Item(0), "twelfth"),
            (Shape::Quote, "said"),
            (Shape::Source, "| a | b |"),
            (Shape::Text, "Words"),
            (Shape::Blank, ""),
            (Shape::Text, "---"),
            (Shape::Text, "2026 was a year"),
        ]
        .map(|(shape, text)| (shape, text.to_owned()));
        assert_eq!(shapes, expected);
        assert_eq!(one("12. twelfth").bullet.as_deref(), Some("12."));
    }

    #[test]
    fn marks_are_taken_out_and_what_they_mean_is_kept() {
        let line =
            one("The **money** is in [[Budget 2027|the budget]], *not* `here` &amp; ~~there~~");
        assert_eq!(line.text, "The money is in the budget, not here & there");
        let looks: Vec<(&str, Look)> = line
            .looks
            .iter()
            .map(|(range, look)| (&line.text[range.clone()], *look))
            .collect();
        assert_eq!(looks.len(), 5);
        assert!(looks[0].0 == "money" && looks[0].1.bold);
        assert!(looks[1].0 == "the budget" && looks[1].1.link);
        assert!(looks[2].0 == "not" && looks[2].1.italic);
        assert!(looks[3].0 == "here" && looks[3].1.code);
        assert!(looks[4].0 == "there" && looks[4].1.strike);
        let line = one("a ==b== c");
        assert_eq!(line.text, "a b c");
        assert!(line.looks.len() == 1 && line.looks[0].0 == (2..3) && line.looks[0].1.highlight);
    }

    #[test]
    fn the_words_that_changed_are_marked_in_what_is_drawn() {
        let lines = drawn(
            "- [ ] Send the [[Migration plan]] to Priya today\n",
            "- [ ] Send the [[Migration plan]] to **Joe** today\n",
        );
        assert_eq!(marked(&lines[0]), ["Priya"]);
        assert_eq!(marked(&lines[1]), ["Joe"]);
        assert_eq!(lines[1].text, "Send the Migration plan to Joe today");
    }

    #[test]
    fn a_change_that_would_not_be_seen_is_shown_as_markdown() {
        let lines = drawn(
            "Read [the guide](https://example.com/one) before the call with Sam\n",
            "Read [the guide](https://example.com/two) before the call with Sam\n",
        );
        assert!(lines[0].text.contains("example.com/one"), "{lines:?}");
        assert!(lines[1].text.contains("example.com/two"), "{lines:?}");
        // A box that was ticked is seen in the box.
        let lines = drawn("- [ ] Book the room\n", "- [x] Book the room\n");
        assert_eq!(lines[1].text, "Book the room");
        assert_eq!(
            lines[1].shape,
            Shape::Task {
                depth: 0,
                done: true
            }
        );
    }

    #[test]
    fn code_and_front_matter_are_shown_as_they_are_written() {
        let was = "---\ntags: [a]\n---\n# Plan\n```sh\n# not a heading\n```\n- end\n";
        let now = was.replace("[a]", "[b]").replace("not a", "still not a");
        let shapes: Vec<Shape> = drawn(was, &now).iter().map(|line| line.shape).collect();
        let source = |count| vec![Shape::Source; count];
        let expected = [
            source(4),
            vec![Shape::Heading(1)],
            source(4),
            vec![Shape::Item(0)],
        ]
        .concat();
        assert_eq!(shapes, expected);
    }

    #[test]
    fn no_line_of_any_kind_makes_it_fail() {
        for source in [
            "[",
            "[[",
            "[[a",
            "**",
            "`",
            "- ",
            "- [",
            "- [x]",
            "-",
            ">",
            "> ",
            "#",
            "# ",
            "&",
            "![a](b)",
            "<b>x</b>",
            "<!-- x -->",
            "[a]: http://x",
            "é**ü**",
            "\t- [x] ü",
            "$$x$$",
            "- - -",
            "* * *",
            "1.",
            "1. ",
            "[^1]",
            "[^1]: note",
            "\\*x\\*",
            "- # x",
            "    code",
        ] {
            for end in 0..=source.len() {
                if !source.is_char_boundary(end) {
                    continue;
                }
                let line = Line {
                    kind: Kind::Added,
                    text: source.into(),
                    marks: std::iter::once(0..end)
                        .filter(|mark| !mark.is_empty())
                        .collect(),
                };
                let drawn = draw_line(&line, false);
                for (range, _) in &drawn.looks {
                    assert!(drawn.text.get(range.clone()).is_some(), "{source}");
                }
                if !source.trim().is_empty() {
                    assert!(
                        !drawn.text.is_empty()
                            || drawn.bullet.is_some()
                            || matches!(
                                drawn.shape,
                                Shape::Task { .. } | Shape::Heading(_) | Shape::Quote
                            ),
                        "{source:?} shows nothing"
                    );
                }
            }
        }
    }
}

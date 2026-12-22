//! A note at a glance: its headings, its figures and a small picture of it (the plan,
//! section 3.23).
//!
//! The picture is rows of short runs, a run for a word, in the ink its part of the note
//! is drawn in. It is made from the lines of the markdown and needs no layout, so it is
//! the same for every view and can be made off the main thread. A long line takes as many
//! rows as it would take on the page, more or less, so that the picture has the note's
//! proportions.

use crate::links;
use crate::passage::{self, Heading};

/// How many words are read in a minute.
pub const READING_SPEED: usize = 230;
/// How many characters wide the picture is.
pub const COLUMNS: usize = 64;
/// How many rows an image or a diagram takes.
const PICTURE_ROWS: usize = 9;

/// What a run is drawn as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Heading,
    Text,
    /// Marks, quotations, front matter and what is done.
    Quiet,
    Link,
    /// The box of a task that is done, and of one that is not.
    Done,
    Open,
    Code,
    Keyword,
    Function,
    Type,
    String,
    Picture,
}

/// A run of characters: where it starts across the row, and how many there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub start: u8,
    pub len: u8,
    pub ink: Ink,
}

/// One row of the picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// Where in the note it begins, in bytes.
    pub at: usize,
    pub runs: Vec<Run>,
}

/// A note's figures.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Figures {
    pub words: usize,
    pub characters: usize,
    /// Minutes to read it, at least one if there is anything to read.
    pub minutes: usize,
    pub tasks: usize,
    pub done: usize,
    /// Links to notes, pages and files.
    pub links: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Overview {
    pub headings: Vec<Heading>,
    pub figures: Figures,
    pub rows: Vec<Row>,
    /// How long the note was, in bytes.
    pub length: usize,
}

impl Overview {
    pub fn of(text: &str) -> Overview {
        let body = &text[passage::body_start(text)..];
        let words = body
            .split_whitespace()
            .filter(|word| word.contains(char::is_alphanumeric))
            .count();
        let tasks = passage::tasks(text);
        Overview {
            headings: passage::headings(text),
            figures: Figures {
                words,
                characters: body.trim().chars().count(),
                minutes: words.div_ceil(READING_SPEED),
                tasks: tasks.len(),
                done: tasks.iter().filter(|task| task.done).count(),
                links: links::find(text).len() + links::addresses(text).len(),
            },
            rows: rows(text),
            length: text.len(),
        }
    }

    /// How far down the picture a place in the note is, in rows and parts of a row.
    pub fn row_of(&self, at: usize) -> f32 {
        let next = self.rows.partition_point(|row| row.at <= at);
        let Some(row) = next.checked_sub(1) else {
            return 0.;
        };
        let start = self.rows[row].at;
        let end = self.rows.get(next).map_or(self.length, |row| row.at);
        let part = (at - start) as f32 / end.saturating_sub(start).max(1) as f32;
        row as f32 + part.min(1.)
    }

    /// The place in the note that is `row` rows down the picture.
    pub fn place_of(&self, row: f32) -> usize {
        let row = row.max(0.);
        let whole = row as usize;
        let Some(start) = self.rows.get(whole).map(|row| row.at) else {
            return self.length;
        };
        let end = self.rows.get(whole + 1).map_or(self.length, |row| row.at);
        start + (end.saturating_sub(start) as f32 * row.fract()) as usize
    }

    /// The heading a place in the note is under.
    pub fn heading_at(&self, at: usize) -> Option<usize> {
        self.headings
            .partition_point(|heading| heading.range.start <= at)
            .checked_sub(1)
    }
}

/// Lays the words of a line out in rows.
struct Setter {
    rows: Vec<Row>,
}

impl Setter {
    fn blank(&mut self, at: usize) {
        self.rows.push(Row {
            at,
            runs: Vec::new(),
        });
    }

    /// Adds a line's words, each with its place in the note and its ink, in a column that
    /// starts `indent` in.
    fn line<'a>(
        &mut self,
        at: usize,
        indent: usize,
        words: impl Iterator<Item = (usize, &'a str, Ink)>,
    ) {
        let indent = indent.min(COLUMNS / 2);
        let mut row = Row {
            at,
            runs: Vec::new(),
        };
        let mut across = indent;
        for (from, word, ink) in words {
            let len = word.chars().count().min(COLUMNS - indent);
            if len == 0 {
                continue;
            }
            if across + len > COLUMNS {
                let full = Row {
                    at: from,
                    runs: Vec::new(),
                };
                self.rows.push(std::mem::replace(&mut row, full));
                across = indent;
            }
            // Both fit: neither is more than `COLUMNS`.
            row.runs.push(Run {
                start: across as u8,
                len: len as u8,
                ink,
            });
            across += len + 1;
        }
        self.rows.push(row);
    }
}

/// The words of `line`, with where each starts in it.
fn words(line: &str) -> impl Iterator<Item = (usize, &str)> {
    line.split_whitespace()
        .map(move |word| (word.as_ptr() as usize - line.as_ptr() as usize, word))
}

const KEYWORDS: &[&str] = &[
    "async",
    "await",
    "break",
    "case",
    "class",
    "const",
    "def",
    "do",
    "done",
    "echo",
    "elif",
    "else",
    "enum",
    "export",
    "false",
    "fi",
    "fn",
    "for",
    "from",
    "func",
    "function",
    "if",
    "impl",
    "import",
    "in",
    "interface",
    "let",
    "match",
    "mod",
    "mut",
    "new",
    "nil",
    "null",
    "package",
    "pub",
    "return",
    "select",
    "self",
    "static",
    "struct",
    "then",
    "this",
    "true",
    "type",
    "use",
    "var",
    "where",
    "while",
    "with",
    "yield",
];

/// The ink of a word of code. It is a guess that looks like the code from a distance.
fn code_ink(word: &str) -> Ink {
    let bare = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '_');
    if word.contains(['"', '\'']) {
        Ink::String
    } else if KEYWORDS.contains(&bare.to_lowercase().as_str()) {
        Ink::Keyword
    } else if word.contains('(') {
        Ink::Function
    } else if bare.starts_with(char::is_uppercase) {
        Ink::Type
    } else {
        Ink::Code
    }
}

fn rows(text: &str) -> Vec<Row> {
    let mut set = Setter { rows: Vec::new() };
    let front = passage::front_matter(text).map_or(0, |range| range.end);
    // The marks that will close the code block, and whether it is a diagram.
    let mut fence: Option<(char, usize, bool)> = None;
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let start = at;
        at += line.len();
        let line = line.trim_end_matches(['\n', '\r']);
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        let from = start + indent;
        let placed = |(offset, word)| (from + offset, word);
        let mark = trimmed.chars().next().unwrap_or(' ');
        let marks = trimmed.chars().take_while(|c| *c == mark).count();
        if let Some((closes, count, diagram)) = fence {
            if mark == closes && marks >= count && trimmed.len() == marks {
                fence = None;
                set.blank(start);
            } else if !diagram {
                set.line(
                    start,
                    indent + 2,
                    words(trimmed)
                        .map(placed)
                        .map(|(at, word)| (at, word, code_ink(word))),
                );
            }
            continue;
        }
        if start < front {
            let quiet = words(trimmed).map(placed);
            set.line(start, 0, quiet.map(|(at, word)| (at, word, Ink::Quiet)));
        } else if trimmed.is_empty() {
            set.blank(start);
        } else if matches!(mark, '`' | '~') && marks >= 3 {
            let diagram = trimmed[marks..].trim().eq_ignore_ascii_case("mermaid");
            fence = Some((mark, marks, diagram));
            if diagram {
                picture(&mut set, start);
            } else {
                set.blank(start);
            }
        } else if mark == '#' && marks <= 6 && trimmed[marks..].starts_with([' ', '\t']) {
            let said = words(&trimmed[marks..]).map(|(at, word)| (from + marks + at, word));
            // A little further in for each level, as an outline is.
            set.line(
                start,
                (marks - 1) * 2,
                said.map(|(at, word)| (at, word, Ink::Heading)),
            );
        } else if trimmed.starts_with("![") {
            picture(&mut set, start);
        } else {
            prose(&mut set, start, from, indent, trimmed);
        }
    }
    set.rows
}

fn picture(set: &mut Setter, at: usize) {
    for _ in 0..PICTURE_ROWS {
        set.rows.push(Row {
            at,
            runs: vec![Run {
                start: 6,
                len: (COLUMNS - 12) as u8,
                ink: Ink::Picture,
            }],
        });
    }
}

/// A line of a paragraph, a list, a table or a quotation. What is in a link's brackets has
/// its ink; its address, which is not seen on the page, is left out.
fn prose(set: &mut Setter, start: usize, from: usize, indent: usize, line: &str) {
    let item = line
        .strip_prefix(['-', '*', '+'])
        .and_then(|rest| rest.strip_prefix(' '));
    let task = item.and_then(|item| {
        let done = item.starts_with("[x] ") || item.starts_with("[X] ");
        (done || item.starts_with("[ ] ")).then_some(done)
    });
    let plain = if task == Some(true) || line.starts_with('>') {
        Ink::Quiet
    } else {
        Ink::Text
    };
    let mut found: Vec<(usize, &str, Ink)> = Vec::new();
    let mut rest = 0;
    if let Some(done) = task {
        found.push((from, "xx", if done { Ink::Done } else { Ink::Open }));
        rest = 6;
    }
    let mut take = |range: std::ops::Range<usize>, ink| {
        let piece = &line[range.clone()];
        found.extend(
            words(piece)
                .filter(|(_, word)| *word != "|")
                .map(|(at, word)| (from + range.start + at, word, ink)),
        );
    };
    while let Some(open) = line[rest..].find('[').map(|at| rest + at) {
        let wiki = line[open..].starts_with("[[");
        let shut = if wiki { "]]" } else { "](" };
        let Some(close) = line[open..].find(shut).map(|at| open + at) else {
            break;
        };
        let end = if wiki {
            close + 2
        } else {
            line[close..]
                .find(')')
                .map_or(line.len(), |at| close + at + 1)
        };
        take(rest..open, plain);
        take(open + if wiki { 2 } else { 1 }..close, Ink::Link);
        rest = end;
    }
    take(rest..line.len(), plain);
    set.line(start, indent, found.into_iter());
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE: &str = "---\ntags: a\n---\n# Kickoff\n\nAgreed with [[People/Sam|Sam]] and [the site](https://example.com).\n\n## Next\n\n- [x] Book a room\n- [ ] Send the plan\n\n```rust\nfn today() -> PathBuf {\n```\n\n![Plan](plan.png)\n";

    fn inks(row: &Row) -> Vec<Ink> {
        row.runs.iter().map(|run| run.ink).collect()
    }

    fn row_with(overview: &Overview, words: &str) -> Row {
        let at = NOTE.find(words).unwrap_or_default();
        overview.rows[overview.row_of(at) as usize].clone()
    }

    #[test]
    fn a_note_has_its_figures() {
        let overview = Overview::of(NOTE);
        let figures = overview.figures;
        assert_eq!((figures.tasks, figures.done), (2, 1));
        assert_eq!(figures.minutes, 1);
        assert_eq!(figures.links, 3);
        let said: Vec<_> = overview.headings.iter().map(|h| h.text.as_str()).collect();
        assert_eq!(said, ["Kickoff", "Next"]);
        assert_eq!(Overview::of("").figures, Figures::default());
        // Marks are not words, and front matter is not read.
        assert_eq!(
            Overview::of("---\na: b\n---\n# One\n\n- two\n")
                .figures
                .words,
            2
        );
    }

    #[test]
    fn each_part_of_the_note_has_its_ink() {
        let overview = Overview::of(NOTE);
        assert_eq!(inks(&row_with(&overview, "# Kickoff")), [Ink::Heading]);
        let agreed = inks(&row_with(&overview, "Agreed"));
        assert_eq!(agreed.iter().filter(|ink| **ink == Ink::Link).count(), 3);
        assert_eq!(inks(&row_with(&overview, "- [x]"))[0], Ink::Done);
        assert_eq!(inks(&row_with(&overview, "- [ ]"))[0], Ink::Open);
        assert_eq!(
            inks(&row_with(&overview, "fn today")),
            [Ink::Keyword, Ink::Function, Ink::Code, Ink::Type, Ink::Code]
        );
        assert_eq!(inks(&row_with(&overview, "![Plan")), [Ink::Picture]);
        assert_eq!(inks(&row_with(&overview, "tags: a")), [Ink::Quiet; 2]);
    }

    #[test]
    fn a_long_line_wraps_and_nothing_is_wider_than_the_picture() {
        let text = format!("{}\n{}\n", "some words ".repeat(40), "é".repeat(500));
        let overview = Overview::of(&text);
        assert!(overview.rows.len() > 5);
        for run in overview.rows.iter().flat_map(|row| &row.runs) {
            assert!(usize::from(run.start) + usize::from(run.len) <= COLUMNS);
        }
    }

    #[test]
    fn places_and_rows_go_both_ways() {
        let overview = Overview::of(NOTE);
        for (at, _) in NOTE.char_indices() {
            let row = overview.row_of(at);
            assert!(row >= 0. && row <= overview.rows.len() as f32);
            let back = overview.place_of(row);
            assert!(back.abs_diff(at) <= 2, "{at} came back as {back}");
        }
        assert_eq!(overview.place_of(-4.), 0);
        assert_eq!(overview.place_of(1e6), NOTE.len());
        assert_eq!(Overview::default().row_of(10), 0.);
        let next = NOTE.find("- [x]").unwrap_or_default();
        assert_eq!(overview.heading_at(next), Some(1));
        assert_eq!(overview.heading_at(0), None);
    }

    #[test]
    fn unclosed_and_odd_marks_are_only_words() {
        for text in [
            "[", "[[", "[a](", "```", "~~~\nx", "#", "- [", "> [x", "![", "\r\n", "é[é](",
        ] {
            Overview::of(text);
        }
    }
}

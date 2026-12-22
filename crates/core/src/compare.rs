//! What differs between two versions of a note, line by line (the plan, section 3.25).
//!
//! Lines are compared first, then the words of a line that was changed and not replaced.
//! It is for reading, so line endings do not count as a difference.

use std::ops::Range;
use std::time::{Duration, Instant};

use similar::{Algorithm, DiffOp, capture_diff_slices, capture_diff_slices_deadline};

use crate::text;

/// How long to look for the smallest difference before settling for a larger one.
const LONG_ENOUGH: Duration = Duration::from_millis(400);
/// How alike two lines have to be to be shown as one that was changed.
const ALIKE: f32 = 0.45;
/// Past this many lines in one change, each is paired with the one at the same place.
const MATCHED: usize = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Same,
    Added,
    Removed,
}

/// A line of either version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub kind: Kind,
    pub text: String,
    /// The words that changed, when most of the line did not.
    pub marks: Vec<Range<usize>>,
}

/// A line to show, or how many are left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    Line(usize),
    Gap(usize),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Comparison {
    /// Every line of both, in order. A line that was changed is the old one, then the new.
    pub lines: Vec<Line>,
}

/// Compares what a note held with what it holds.
pub fn compare(was: &str, now: &str) -> Comparison {
    let (was, now) = (text::decode(was).0, text::decode(now).0);
    let was: Vec<&str> = was.lines().collect();
    let now: Vec<&str> = now.lines().collect();
    let line = |kind, text: &str, marks| Line {
        kind,
        text: text.to_owned(),
        marks,
    };
    let mut lines = Vec::with_capacity(was.len().max(now.len()));
    let until = Instant::now() + LONG_ENOUGH;
    for op in capture_diff_slices_deadline(Algorithm::Myers, &was, &now, Some(until)) {
        if let DiffOp::Equal { old_index, len, .. } = op {
            let same = &was[old_index..old_index + len];
            lines.extend(same.iter().map(|text| line(Kind::Same, text, Vec::new())));
            continue;
        }
        let (old, new) = (&was[op.old_range()], &now[op.new_range()]);
        let mut from = (0, 0);
        for (at, to) in pairs(old, new).into_iter().chain([(old.len(), new.len())]) {
            let gone = &old[from.0..at];
            lines.extend(gone.iter().map(|text| line(Kind::Removed, text, vec![])));
            let come = &new[from.1..to];
            lines.extend(come.iter().map(|text| line(Kind::Added, text, vec![])));
            if let (Some(old), Some(new)) = (old.get(at), new.get(to)) {
                let words = Words::of(old, new);
                lines.push(line(Kind::Removed, old, words.old));
                lines.push(line(Kind::Added, new, words.new));
            }
            from = (at + 1, to + 1);
        }
    }
    Comparison { lines }
}

impl Comparison {
    /// How many lines were added and taken away. Blank ones count only when there is
    /// nothing else to count.
    pub fn counts(&self) -> (usize, usize) {
        let count = |blank: bool, kind| {
            self.lines
                .iter()
                .filter(|line| line.kind == kind && (blank || !line.text.trim().is_empty()))
                .count()
        };
        match (count(false, Kind::Added), count(false, Kind::Removed)) {
            (0, 0) => (count(true, Kind::Added), count(true, Kind::Removed)),
            counts => counts,
        }
    }

    /// The lines that differ with one either side, and how many are left out between.
    /// Blank lines are neither shown nor counted, unless nothing else differs.
    pub fn excerpt(&self) -> Vec<Piece> {
        let blank = |line: &Line| line.text.trim().is_empty();
        let only_blank = !self
            .lines
            .iter()
            .any(|line| line.kind != Kind::Same && !blank(line));
        let worth: Vec<usize> = (0..self.lines.len())
            .filter(|&at| {
                let line = &self.lines[at];
                !blank(line) || (only_blank && line.kind != Kind::Same)
            })
            .collect();
        let differs = |at: usize| {
            worth
                .get(at)
                .is_some_and(|&line| self.lines[line].kind != Kind::Same)
        };
        let mut pieces = Vec::new();
        let mut left_out = 0;
        for (at, &line) in worth.iter().enumerate() {
            if differs(at) || differs(at + 1) || (at > 0 && differs(at - 1)) {
                if left_out > 0 {
                    pieces.push(Piece::Gap(left_out));
                    left_out = 0;
                }
                pieces.push(Piece::Line(line));
            } else {
                left_out += 1;
            }
        }
        if left_out > 0 && !pieces.is_empty() {
            pieces.push(Piece::Gap(left_out));
        }
        pieces
    }
}

/// The words that differ between two lines, and how much of them is the same.
struct Words {
    old: Vec<Range<usize>>,
    new: Vec<Range<usize>>,
    alike: f32,
}

/// The words of a line, its spaces, and each other character on its own.
fn words(line: &str) -> Vec<&str> {
    let kind = |character: char| {
        if character.is_alphanumeric() || character == '_' || character == '\'' {
            1
        } else if character.is_whitespace() {
            2
        } else {
            0
        }
    };
    let mut words = Vec::new();
    let mut start = 0;
    let mut last = 0;
    for (at, character) in line.char_indices() {
        let this = kind(character);
        if at > start && (this != last || this == 0) {
            words.push(&line[start..at]);
            start = at;
        }
        last = this;
    }
    if start < line.len() {
        words.push(&line[start..]);
    }
    words
}

impl Words {
    fn of(old: &str, new: &str) -> Words {
        let (a, b) = (words(old), words(new));
        let mut changed = (vec![true; a.len()], vec![true; b.len()]);
        let mut same = 0;
        for op in capture_diff_slices(Algorithm::Myers, &a, &b) {
            if let DiffOp::Equal {
                old_index,
                new_index,
                len,
            } = op
            {
                changed.0[old_index..old_index + len].fill(false);
                changed.1[new_index..new_index + len].fill(false);
                same += a[old_index..old_index + len]
                    .iter()
                    .filter(|word| !word.trim().is_empty())
                    .map(|word| word.len())
                    .sum::<usize>();
            }
        }
        let size = |words: &[&str]| -> usize {
            words
                .iter()
                .filter(|word| !word.trim().is_empty())
                .map(|word| word.len())
                .sum()
        };
        let whole = size(&a) + size(&b);
        Words {
            old: marks(&a, &changed.0),
            new: marks(&b, &changed.1),
            alike: if whole == 0 {
                0.
            } else {
                2. * same as f32 / whole as f32
            },
        }
    }
}

/// Where the changed words are. A space is marked with the words either side of it, and
/// not at the end of a mark.
fn marks(words: &[&str], changed: &[bool]) -> Vec<Range<usize>> {
    let mut marks: Vec<Range<usize>> = Vec::new();
    let mut at = 0;
    for (index, word) in words.iter().enumerate() {
        let range = at..at + word.len();
        at = range.end;
        let space = word.trim().is_empty();
        let marked = if space {
            index > 0 && changed[index - 1] && changed.get(index + 1) == Some(&true)
        } else {
            changed[index]
        };
        if !marked {
            continue;
        }
        match marks.last_mut() {
            Some(last) if last.end == range.start => last.end = range.end,
            _ => marks.push(range),
        }
    }
    marks
}

/// Which old lines became which new ones, in order: the pairs that are alike, as many as
/// can be had without crossing.
fn pairs(old: &[&str], new: &[&str]) -> Vec<(usize, usize)> {
    if old.is_empty() || new.is_empty() {
        return Vec::new();
    }
    let alike = |one: usize, other: usize| {
        let (one, other) = (old[one], new[other]);
        if one.trim().is_empty() || other.trim().is_empty() {
            return 0.;
        }
        let alike = Words::of(one, other).alike;
        if alike >= ALIKE { alike } else { 0. }
    };
    if old.len() > MATCHED || new.len() > MATCHED {
        return (0..old.len().min(new.len()))
            .filter(|&at| alike(at, at) > 0.)
            .map(|at| (at, at))
            .collect();
    }
    let (rows, columns) = (old.len(), new.len());
    let likeness: Vec<Vec<f32>> = (0..rows)
        .map(|row| (0..columns).map(|column| alike(row, column)).collect())
        .collect();
    let mut best = vec![vec![0f32; columns + 1]; rows + 1];
    for row in (0..rows).rev() {
        for column in (0..columns).rev() {
            let together = match likeness[row][column] {
                0. => 0.,
                alike => alike + best[row + 1][column + 1],
            };
            best[row][column] = together
                .max(best[row + 1][column])
                .max(best[row][column + 1]);
        }
    }
    let mut pairs = Vec::new();
    let (mut row, mut column) = (0, 0);
    while row < rows && column < columns {
        if best[row][column] == best[row + 1][column] {
            row += 1;
        } else if best[row][column] == best[row][column + 1] {
            column += 1;
        } else {
            pairs.push((row, column));
            row += 1;
            column += 1;
        }
    }
    pairs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(comparison: &Comparison) -> Vec<String> {
        comparison
            .lines
            .iter()
            .map(|line| {
                let mut text = line.text.clone();
                for mark in line.marks.iter().rev() {
                    text.insert(mark.end, '}');
                    text.insert(mark.start, '{');
                }
                let sign = match line.kind {
                    Kind::Same => ' ',
                    Kind::Added => '+',
                    Kind::Removed => '-',
                };
                format!("{sign}{text}")
            })
            .collect()
    }

    #[test]
    fn the_words_of_a_changed_line_are_marked() {
        let was = "# Plan\n\nPriya and Joe run the build and Sam has the budget.\n";
        let now = "# Plan\n\nPriya runs the build and Sam has the budget.\nMore.\n";
        let compared = compare(was, now);
        assert_eq!(
            shown(&compared),
            [
                " # Plan",
                " ",
                "-Priya {and Joe run} the build and Sam has the budget.",
                "+Priya {runs} the build and Sam has the budget.",
                "+More.",
            ]
        );
        assert_eq!(compared.counts(), (2, 1));
    }

    #[test]
    fn a_line_that_was_replaced_is_not_marked() {
        let compared = compare("Afterwards\n", "The main risks are in Risks.\n");
        assert_eq!(
            shown(&compared),
            ["-Afterwards", "+The main risks are in Risks."]
        );
    }

    #[test]
    fn a_ticked_task_marks_its_box() {
        let compared = compare("- [ ] Send it round\n", "- [x] Send it round\n");
        assert_eq!(
            shown(&compared),
            ["-- [ ] Send it round", "+- [{x}] Send it round"]
        );
    }

    #[test]
    fn line_endings_are_not_a_difference() {
        let compared = compare("\u{feff}One\r\nTwo\r\n", "One\nTwo");
        assert_eq!(shown(&compared), [" One", " Two"]);
        assert_eq!(compared.counts(), (0, 0));
        assert!(compared.excerpt().is_empty());
    }

    #[test]
    fn an_excerpt_has_a_line_either_side_and_says_what_is_left_out() {
        let was = "a\n\nb\n\nc\n\nd\n\ne\n\nf\n";
        let now = was.replace('d', "D");
        let compared = compare(was, &now);
        let texts: Vec<String> = compared
            .excerpt()
            .into_iter()
            .map(|piece| match piece {
                Piece::Line(at) => compared.lines[at].text.clone(),
                Piece::Gap(count) => format!("({count})"),
            })
            .collect();
        assert_eq!(texts, ["(2)", "c", "d", "D", "e", "(1)"]);
    }

    #[test]
    fn a_blank_line_alone_is_still_shown() {
        let compared = compare("a\nb\n", "a\n\nb\n");
        assert_eq!(compared.counts(), (1, 0));
        assert_eq!(compared.excerpt().len(), 3);
    }

    #[test]
    fn a_long_note_changed_all_through_is_compared_in_good_time() {
        let was: String = (0..10_000)
            .map(|n| format!("Line {n} was this\n"))
            .collect();
        let now: String = (0..10_000).map(|n| format!("Now {n} is other\n")).collect();
        let started = Instant::now();
        let compared = compare(&was, &now);
        assert_eq!(compared.counts(), (10_000, 10_000));
        assert!(started.elapsed() < Duration::from_secs(8));
    }
}

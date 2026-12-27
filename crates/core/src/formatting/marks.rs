//! Formats put on a selection and taken off it, by what is drawn and not by which marks
//! are beside the selection. A selection can begin or end anywhere: in the middle of
//! words that are bold already, or at a mark that the inline style has out of sight.
//!
//! The marks of two formats never cross. A stretch that would cross one, such as words
//! that begin in a link and end after it, is given marks of its own on each side.

use std::ops::Range;

use super::{Change, Edit, Emphasis, lines_of, moved, prefix};
use crate::marker;
use crate::markup::{self, Form, Span};

const BLANKS: [char; 4] = [' ', '\t', '\r', '\n'];

impl Emphasis {
    fn form(self) -> Form {
        match self {
            Emphasis::Bold => Form::Bold,
            Emphasis::Italic => Form::Italic,
            Emphasis::Strike => Form::Strike,
            Emphasis::Code => Form::Code,
            Emphasis::Highlight => Form::Highlight,
        }
    }
}

fn overlaps(a: &Range<usize>, b: &Range<usize>) -> bool {
    a.start < b.end && b.start < a.end
}

fn holds(outer: &Range<usize>, inner: &Range<usize>) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

/// Pairs of marks in groups that touch each other. What is done to some of the text only
/// concerns those of the groups that it touches, and a long note has a great many.
pub(super) struct Groups<'a> {
    spans: &'a [Span],
    /// Where each group is in the text, and which of the pairs are in it.
    groups: Vec<(Range<usize>, Range<usize>)>,
}

impl<'a> Groups<'a> {
    /// `spans` are in the order that they begin in.
    pub(super) fn new(spans: &'a [Span]) -> Self {
        let mut groups: Vec<(Range<usize>, Range<usize>)> = Vec::new();
        for (nth, span) in spans.iter().enumerate() {
            let outer = span.outer();
            match groups.last_mut() {
                Some((place, within)) if outer.start <= place.end => {
                    place.end = place.end.max(outer.end);
                    within.end = nth + 1;
                }
                _ => groups.push((outer, nth..nth + 1)),
            }
        }
        Self { spans, groups }
    }

    /// The pairs in the groups that `range` is in or up against.
    fn at(&self, range: &Range<usize>) -> &'a [Span] {
        let from = self
            .groups
            .partition_point(|(place, _)| place.end < range.start);
        let to = self
            .groups
            .partition_point(|(place, _)| place.start <= range.end);
        match self.groups.get(from..to) {
            Some([(_, first), .., (_, last)]) => &self.spans[first.start..last.end],
            Some([(_, only)]) => &self.spans[only.clone()],
            _ => &[],
        }
    }
}

/// `range` without the blanks at either end.
fn trimmed(text: &str, range: Range<usize>) -> Range<usize> {
    let part = &text[range.clone()];
    let start = range.start + (part.len() - part.trim_start_matches(BLANKS).len());
    start..start + part.trim_matches(BLANKS).len()
}

/// What of `range` is words, line by line: without what each line starts with, such as a
/// list's marker, and without blanks at either end.
fn stretches(text: &str, range: &Range<usize>) -> Vec<Range<usize>> {
    if range.is_empty() {
        return Vec::new();
    }
    lines_of(text, range)
        .iter()
        .filter_map(|line| {
            let own = line.start + prefix(line.text).text;
            let start = range.start.max(own);
            let end = range.end.min(line.start + line.text.len());
            (start < end).then(|| trimmed(text, start..end))
        })
        .filter(|stretch| !stretch.is_empty())
        .collect()
}

/// The words between a pair of marks, without the marks of others that are just inside.
fn core(span: &Span, spans: &[Span]) -> Range<usize> {
    let mut core = span.inner();
    while let Some(inside) = spans
        .iter()
        .find(|other| other.open.start == core.start && !other.open.is_empty() && *other != span)
        .filter(|other| other.open.end <= core.end && other.form != Form::Fixed)
    {
        core.start = inside.open.end;
    }
    while let Some(inside) = spans
        .iter()
        .find(|other| other.close.end == core.end && !other.close.is_empty() && *other != span)
        .filter(|other| other.close.start >= core.start)
    {
        core.end = inside.close.start;
    }
    core
}

/// `range` so that neither end is in a mark, that all of a pair's words have their marks
/// with them when there is more than those words, and that nothing solid is cut.
fn settled(text: &str, range: Range<usize>, spans: &[Span], solid: bool) -> Range<usize> {
    let mut range = trimmed(text, range);
    // Each turn that changes something deals with one pair for good.
    for _ in 0..=2 * spans.len() {
        let before = range.clone();
        for span in spans {
            let outer = span.outer();
            if range.is_empty() || !overlaps(&range, &outer) {
                continue;
            }
            if span.solid && solid {
                range = range.start.min(outer.start)..range.end.max(outer.end);
                continue;
            }
            let core = core(span, spans);
            if holds(&range, &core) && !core.is_empty() {
                if range != core {
                    range = range.start.min(outer.start)..range.end.max(outer.end);
                }
                continue;
            }
            if span.open.contains(&range.start) {
                range.start = span.open.end.min(range.end);
            } else if span.close.contains(&range.start) {
                range.start = span.close.end.min(range.end);
            }
            if span.close.start < range.end && range.end <= span.close.end {
                range.end = span.close.start.max(range.start);
            } else if span.open.start < range.end && range.end <= span.open.end {
                range.end = span.open.start.max(range.start);
            }
        }
        range = trimmed(text, range);
        if range == before {
            break;
        }
    }
    range
}

/// `range` with all of each pair of marks that it has some of, for something that goes
/// round it and cannot be in two pieces, as a link cannot.
pub(super) fn whole(text: &str, range: Range<usize>, spans: &[Span]) -> Range<usize> {
    let mut range = settled(text, range, spans, true);
    while let Some(span) = spans.iter().find(|span| {
        let outer = span.outer();
        overlaps(&range, &outer) && !holds(&range, &outer) && !holds(&span.inner(), &range)
    }) {
        let outer = span.outer();
        range = range.start.min(outer.start)..range.end.max(outer.end);
    }
    range
}

/// `range` cut wherever `others` has a mark whose partner is outside it, or, for code, a
/// link, since a link's address would be read as code.
fn segments(text: &str, range: Range<usize>, others: &[Span], is_code: bool) -> Vec<Range<usize>> {
    let range = settled(text, range, others, !is_code);
    let mut cuts: Vec<Range<usize>> = others
        .iter()
        .filter(|span| overlaps(&range, &span.outer()))
        .filter(|span| {
            !holds(&range, &span.outer())
                || (is_code && matches!(span.form, Form::Link | Form::Fixed))
        })
        .flat_map(|span| [span.open.clone(), span.close.clone()])
        .collect();
    cuts.sort_unstable_by_key(|cut| cut.start);
    cuts.push(range.end..range.end);
    let mut from = range.start;
    let mut found = Vec::new();
    for cut in cuts {
        let to = cut.start.min(range.end);
        if from < to {
            let piece = from..to;
            let piece = settled(text, piece, others, !is_code);
            if !piece.is_empty() {
                found.push(piece);
            }
        }
        from = from.max(cut.end);
    }
    found
}

/// Where each character of `range` is that is drawn: all but blanks and marks.
fn seen<'a>(
    text: &'a str,
    range: &Range<usize>,
    spans: &[Span],
) -> impl Iterator<Item = usize> + 'a {
    let start = range.start;
    let mut marks: Vec<Range<usize>> = spans
        .iter()
        .filter(|span| span.form != Form::Fixed)
        .flat_map(|span| [&span.open, &span.close])
        .filter(|mark| overlaps(mark, range))
        .cloned()
        .collect();
    marks.sort_unstable_by_key(|mark| (mark.start, mark.end));
    let mut next = 0;
    text[range.clone()]
        .char_indices()
        .filter(|(_, character)| !BLANKS.contains(character))
        .map(move |(at, _)| start + at)
        .filter(move |at| {
            while marks.get(next).is_some_and(|mark| mark.end <= *at) {
                next += 1;
            }
            !marks.get(next).is_some_and(|mark| mark.contains(at))
        })
}

/// Whether everything that is drawn of `range` is inside one of `same`.
fn is_covered(text: &str, range: &Range<usize>, same: &[&Span], spans: &[Span]) -> bool {
    seen(text, range, spans).all(|at| same.iter().any(|span| span.inner().contains(&at)))
}

/// Those of `spans` that are of this format, and those that are not.
fn parted(spans: &[Span], kind: Emphasis) -> (Vec<&Span>, Vec<Span>) {
    let same = spans.iter().filter(|span| span.form == kind.form());
    let others = spans.iter().filter(|span| span.form != kind.form());
    (same.collect(), others.cloned().collect())
}

/// The words of a selection for a format, in order, and whether all of them have it.
struct Found {
    targets: Vec<Range<usize>>,
    has: bool,
}

fn find(text: &str, words: &[Range<usize>], kind: Emphasis, groups: &Groups<'_>) -> Option<Found> {
    let mut targets = Vec::new();
    let mut has = true;
    for stretch in words {
        let spans = groups.at(stretch);
        let (same, others) = parted(spans, kind);
        for target in segments(text, stretch.clone(), &others, kind == Emphasis::Code) {
            if seen(text, &target, spans).next().is_some() {
                has = has && is_covered(text, &target, &same, spans);
                targets.push(target);
            }
        }
    }
    (!targets.is_empty()).then_some(Found { targets, has })
}

/// Whether everything that is drawn of the selection has this format.
pub(super) fn has(text: &str, words: &[Range<usize>], kind: Emphasis, groups: &Groups<'_>) -> bool {
    find(text, words, kind, groups).is_some_and(|found| found.has)
}

/// What is to be written at a place, and whether it closes a pair.
struct Mark {
    at: usize,
    closes: bool,
}

/// Puts the format on what is selected, or takes it off when all of it has it. `words` is
/// the selection line by line. The words stay selected.
///
/// Markdown has no way to write some of these: `x**,**y` is not bold, since a mark beside a
/// comma has to have a space on its other side. The words that the selection is part of are
/// taken whole then, and if that is no better nothing is done.
pub(super) fn toggle(
    text: &str,
    words: &[Range<usize>],
    kind: Emphasis,
    literal: &[Range<usize>],
) -> Option<Change> {
    let spans = markup::around(text, &(words.first()?.start..words.last()?.end), literal);
    let groups = Groups::new(&spans);
    let had = has(text, words, kind, &groups);
    let is_read = |change: &Change| {
        let new = [
            &text[..change.range.start],
            &change.with,
            &text[change.range.end..],
        ]
        .concat();
        let written = change.range.start..change.range.start + change.with.len();
        let spans = markup::around(&new, &written, literal);
        let now = super::stretches(&new, &change.select, literal);
        has(&new, &now, kind, &Groups::new(&spans)) != had
            && drawn(&new, &written, literal) == drawn(text, &change.range, literal)
    };
    written(text, words, kind, &groups)
        .filter(is_read)
        .or_else(|| {
            let letter = |character: char| character.is_alphanumeric();
            let mut whole: Vec<Range<usize>> = Vec::new();
            for stretch in words {
                let start = text[..stretch.start].trim_end_matches(letter).len();
                let rest = &text[stretch.end..];
                let end = text.len() - rest.trim_start_matches(letter).len();
                whole.push(start..end);
            }
            written(text, &whole, kind, &groups).filter(is_read)
        })
}

/// What is drawn of the paragraphs that `range` touches.
fn drawn(text: &str, range: &Range<usize>, literal: &[Range<usize>]) -> String {
    let (paragraphs, _) = markup::paragraphs(text, range, literal);
    let spans = markup::around(text, range, literal);
    seen(text, &paragraphs, &spans)
        .filter_map(|at| text[at..].chars().next())
        .collect()
}

fn written(
    text: &str,
    words: &[Range<usize>],
    kind: Emphasis,
    groups: &Groups<'_>,
) -> Option<Change> {
    let Found { targets, has } = find(text, words, kind, groups)?;
    let (same, others) = parted(groups.spans, kind);
    let is_code = kind == Emphasis::Code;
    // Where the marks are to go round, and which of those there are go.
    let mut rounds: Vec<Range<usize>> = Vec::new();
    let mut gone: Vec<Range<usize>> = Vec::new();
    let mut take = |span: &Span| {
        gone.extend([span.open.clone(), span.close.clone()]);
    };
    if has {
        for span in &same {
            let inner = span.inner();
            let first = targets.partition_point(|target| target.end <= inner.start);
            let chosen: Vec<_> = targets[first..]
                .iter()
                .take_while(|target| target.start < inner.end)
                .collect();
            if chosen.is_empty() {
                continue;
            }
            take(span);
            // What of it was not selected keeps the format.
            let mut from = inner.start;
            let mut left = Vec::new();
            for target in chosen {
                left.push(from..target.start.max(from));
                from = from.max(target.end);
            }
            left.push(from..inner.end.max(from));
            for piece in left.iter().flat_map(|piece| stretches(text, piece)) {
                let (_, others) = parted(groups.at(&piece), kind);
                rounds.extend(segments(text, piece, &others, is_code));
            }
        }
    } else {
        for target in targets {
            let spans = groups.at(&target);
            let (same, _) = parted(spans, kind);
            if is_covered(text, &target, &same, spans) {
                continue;
            }
            // Those it reaches, or is up against, become one with it.
            let mut round = target;
            while let Some(span) = same.iter().find(|span| {
                let outer = span.outer();
                outer.start <= round.end && round.start <= outer.end && !holds(&round, &outer)
            }) {
                let outer = span.outer();
                round = round.start.min(outer.start)..round.end.max(outer.end);
            }
            // From inside one word to inside another is no highlight (`marker`), so the
            // first word is taken whole.
            if kind == Emphasis::Highlight {
                let before = &text[..round.start];
                let next = text[round.end..].chars().next();
                if !marker::holds(before.chars().next_back(), &text[round.clone()], next) {
                    let word = |c: char| c.is_ascii_alphanumeric();
                    round.start = before.trim_end_matches(word).len();
                }
            }
            while let Some(last) = rounds.pop_if(|last| overlaps(last, &round)) {
                round = round.start.min(last.start)..round.end.max(last.end);
            }
            rounds.push(round);
        }
        let is_held = |span: &Span| {
            let outer = span.outer();
            let after = rounds.partition_point(|round| round.start <= outer.start);
            after > 0 && holds(&rounds[after - 1], &outer)
        };
        for span in &same {
            if is_held(span) {
                take(span);
            }
        }
        if is_code {
            // What is written in code is drawn as it is written, marks and all.
            for span in &others {
                if span.form != Form::Fixed && is_held(span) {
                    take(span);
                }
            }
        }
    }
    let mut marks: Vec<Mark> = rounds
        .iter()
        .flat_map(|round| {
            [
                Mark {
                    at: round.start,
                    closes: false,
                },
                Mark {
                    at: round.end,
                    closes: true,
                },
            ]
        })
        .collect();
    marks.sort_by_key(|mark| (mark.at, !mark.closes));
    gone.retain(|gone| !gone.is_empty());
    gone.sort_unstable_by_key(|gone| gone.start);
    let sign = kind.mark();
    let mut edits: Vec<Edit> = marks
        .iter()
        .map(|mark| Edit {
            range: mark.at..mark.at,
            with: sign.into(),
        })
        .chain(gone.into_iter().map(|range| Edit {
            range,
            with: "".into(),
        }))
        .collect();
    // What is written at a place goes before what is taken out from there on.
    edits.sort_by_key(|edit| (edit.range.start, edit.range.end));
    // The words stay selected, and not the marks round them.
    let (mut start, mut end) = (words.first()?.start, words.last()?.end);
    for span in same {
        if span.open.contains(&start) && span.open.end < end {
            start = span.open.end;
        }
        if span.close.contains(&(end - 1)) && span.close.start > start {
            end = span.close.start;
        }
    }
    let select = moved(start, &edits, true)..moved(end, &edits, false);
    super::change(text, &edits, select.start..select.end.max(select.start))
}

/// What takes the place of `selection` when `with` is typed over it, or when it is deleted
/// and `with` is empty. A pair of marks whose words all go goes with them, and one that
/// goes round words that stay keeps both of its marks.
///
/// `None` when the selection can be replaced as it is.
pub(super) fn replace(
    text: &str,
    selection: &Range<usize>,
    with: &str,
    literal: &[Range<usize>],
) -> Option<Change> {
    let mut from = text.to_owned();
    let mut chosen = selection.clone();
    let (new, caret) = loop {
        let spans = markup::around(&from, &chosen, literal);
        let (new, caret, broken) = replaced(&from, &chosen, with, &spans, literal);
        let Some(span) = broken else {
            break (new, caret);
        };
        // Up against a word, a mark with another mark beside it is no mark. The words that
        // stay lose the format then, which is better than being shown the marks.
        for mark in [&span.close, &span.open] {
            let before = |at: usize| mark.len().min(at.saturating_sub(mark.start));
            chosen = chosen.start - before(chosen.start)..chosen.end - before(chosen.end);
            from.replace_range(mark.clone(), "");
        }
    };
    let simple = [&text[..selection.start], with, &text[selection.end..]].concat();
    if new == simple {
        return None;
    }
    // The one stretch that is different.
    let same = |a: &mut dyn Iterator<Item = (char, char)>| {
        a.take_while(|(a, b)| a == b)
            .map(|(a, _)| a.len_utf8())
            .sum::<usize>()
    };
    let start = same(&mut text.chars().zip(new.chars())).min(caret);
    let end = same(&mut text[start..].chars().rev().zip(new[start..].chars().rev()));
    Some(Change {
        range: start..text.len() - end,
        with: new[start..new.len() - end].to_owned(),
        select: caret..caret,
    })
}

/// The whole text with `selection` replaced, where the caret is in it, and a pair of marks
/// that is no pair there any more although its words stay, if there is one.
fn replaced(
    text: &str,
    selection: &Range<usize>,
    with: &str,
    spans: &[Span],
    literal: &[Range<usize>],
) -> (String, usize, Option<Span>) {
    let is_blank = |part: Range<usize>| text[part].trim_matches(BLANKS).is_empty();
    let mut range = selection.clone();
    // The marks in the selection whose words stay: they are written again after what is
    // typed, those that close first.
    let mut closes: Vec<&Span> = Vec::new();
    let mut opens: Vec<&Span> = Vec::new();
    let groups = Groups::new(spans);
    for span in spans.iter().filter(|span| span.form != Form::Fixed) {
        let outer = span.outer();
        if !overlaps(selection, &outer) {
            continue;
        }
        let core = core(span, groups.at(&outer));
        if !overlaps(selection, &core) {
            // Only its marks, which were not what was meant if there is more.
            if !holds(&outer, selection) {
                if selection.start < outer.start {
                    range.end = range.end.min(span.open.start);
                } else {
                    range.start = range.start.max(span.close.end);
                }
            }
            continue;
        }
        let left = core.start < selection.start && !is_blank(core.start..selection.start);
        let right = selection.end < core.end && !is_blank(selection.end..core.end);
        match (left, right) {
            (true, true) => {}
            (true, false) => closes.push(span),
            (false, true) => opens.push(span),
            // All of its words. What is typed over them and no more has their format.
            (false, false) if holds(&outer, selection) && !with.is_empty() => {
                range = range.start.max(core.start)..range.end.min(core.end);
            }
            (false, false) => {
                range = range.start.min(outer.start)..range.end.max(outer.end);
            }
        }
    }
    range.end = range.end.max(range.start);
    if with.is_empty() && closes.is_empty() && opens.is_empty() {
        // Nothing is left between two pairs, whose marks would run together.
        let ends = spans.iter().find(|span| span.outer().end == range.start);
        let begins = spans.iter().find(|span| span.open.start == range.end);
        if let (Some(ends), Some(begins)) = (ends, begins)
            && ends.form != Form::Link
            && !ends.close.is_empty()
            && text[ends.close.clone()] == text[begins.open.clone()]
        {
            range = ends.close.start..begins.open.end;
            closes.push(ends);
            opens.push(begins);
        }
    }
    closes.sort_by_key(|span| span.close.start);
    opens.sort_by_key(|span| span.open.start);
    if let Some(span) = closes.last() {
        range.end = range.end.max(span.close.end);
    }
    if let Some(span) = opens.first() {
        range.start = range.start.min(span.open.start);
    }
    let kept: Vec<Span> = closes
        .iter()
        .chain(&opens)
        .map(|span| (*span).clone())
        .collect();
    // Two of a kind that meet become one.
    while let (Some(close), Some(open)) = (closes.last(), opens.first())
        && close.form != Form::Link
        && text[close.close.clone()] == text[open.open.clone()]
    {
        closes.pop();
        opens.remove(0);
    }
    // A mark that closes cannot follow a blank, nor one that opens come before one.
    let typed = with.trim_end_matches(BLANKS);
    let mut before = "";
    if !closes.is_empty() && typed.is_empty() {
        let start = text[..range.start].trim_end_matches([' ', '\t']).len();
        before = &text[start..range.start];
        range.start = start;
    }
    let mut after = "";
    if !opens.is_empty() {
        let rest = &text[range.end..];
        after = &rest[..rest.len() - rest.trim_start_matches([' ', '\t']).len()];
        range.end += after.len();
    }
    let closes: String = closes
        .iter()
        .map(|span| &text[span.close.clone()])
        .collect();
    let opens: String = opens.iter().map(|span| &text[span.open.clone()]).collect();
    let whole = |new: &str| [&text[..range.start], new, &text[range.end..]].concat();
    // Whether every pair that was to be kept is one still, or part of one.
    let broken = |new: &str| {
        if kept.is_empty() {
            return None;
        }
        let whole = whole(new);
        let now = markup::around(&whole, &(range.start..range.start + new.len()), literal);
        let end = |at: usize| (at + whole.len()).checked_sub(text.len());
        kept.iter()
            .find(|span| {
                !now.iter().any(|now| {
                    now.form == span.form
                        && (now.open.start == span.open.start
                            || Some(now.close.end) == end(span.close.end))
                })
            })
            .cloned()
    };
    let rest = &with[typed.len()..];
    let head = [typed, &closes, before, rest].concat();
    let mut caret = if rest.is_empty() && before.is_empty() {
        typed.len()
    } else {
        head.len()
    };
    let mut new = [&head, after, &opens].concat();
    let mut missing = broken(&new);
    if missing.is_some() && !opens.is_empty() && !typed.is_empty() {
        // What was typed can go after the marks that open.
        let inside = [&closes, before, after, &opens, with].concat();
        if broken(&inside).is_none() {
            caret = inside.len();
            new = inside;
            missing = None;
        }
    }
    (whole(&new), range.start + caret, missing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown;

    const KINDS: [Emphasis; 5] = [
        Emphasis::Bold,
        Emphasis::Italic,
        Emphasis::Strike,
        Emphasis::Code,
        Emphasis::Highlight,
    ];

    const FORMS: [Form; 6] = [
        Form::Bold,
        Form::Italic,
        Form::Strike,
        Form::Code,
        Form::Highlight,
        Form::Link,
    ];

    /// What is drawn of a text: each character that is no mark, and the forms it has.
    fn drawn(text: &str) -> Vec<(char, Vec<Form>)> {
        let literal = markdown::scan(text).literal_lines();
        let spans = markup::around(text, &(0..text.len()), &literal);
        text.char_indices()
            .filter(|(at, _)| {
                !spans.iter().any(|span| {
                    span.form != Form::Fixed && (span.open.contains(at) || span.close.contains(at))
                })
            })
            .map(|(at, character)| {
                let forms = FORMS
                    .into_iter()
                    .filter(|form| {
                        spans
                            .iter()
                            .any(|span| span.form == *form && span.inner().contains(&at))
                    })
                    .collect();
                (character, forms)
            })
            .collect()
    }

    fn words(text: &str) -> String {
        drawn(text)
            .into_iter()
            .map(|(character, _)| character)
            .collect()
    }

    fn after(text: &str, change: &Change) -> String {
        let mut text = text.to_owned();
        text.replace_range(change.range.clone(), &change.with);
        text
    }

    const NOTES: [&str; 9] = [
        "one **two three** four",
        "one *two **three** four* five",
        "- [ ] a **b c** ~~d e~~ f",
        "see [the *new* plan](a.md) and `some code` now",
        "a ==b c== d **e ==f g== h** i",
        "**one\ntwo three**\nfour",
        "> a ***b c*** d",
        "x **a** **b** y",
        "a [[Note|b c]] d [[E]] f",
    ];

    /// Every selection there can be in every note, with every format: the words stay as
    /// they are, what was selected has the format or has lost it, and nothing else
    /// changes. A second press undoes the first.
    #[test]
    fn a_format_changes_what_is_selected_and_nothing_else() {
        for note in NOTES {
            for (start, _) in note.char_indices() {
                for (end, _) in note.char_indices().filter(|(end, _)| *end > start) {
                    for kind in KINDS {
                        each(note, start..end, kind);
                    }
                }
            }
        }
    }

    fn each(note: &str, selection: Range<usize>, kind: Emphasis) {
        let literal = markdown::scan(note).literal_lines();
        let Some(change) =
            crate::formatting::toggle_emphasis(note, selection.clone(), kind, &literal)
        else {
            return;
        };
        let new = after(note, &change);
        let what = format!(
            "{kind:?} on {:?} of {note:?} gave {new:?}",
            &note[selection.clone()]
        );
        let (before, now) = (drawn(note), drawn(&new));
        assert_eq!(words(note), words(&new), "{what}");
        let has = crate::formatting::state(note, &selection, &literal).has(kind);
        let still = crate::formatting::state(&new, &change.select, &literal).has(kind);
        assert_ne!(has, still, "{what}");
        for ((character, old), (_, new)) in before.iter().zip(&now) {
            if character.is_whitespace() {
                continue;
            }
            for form in FORMS {
                // Code has no other formats in it.
                if form == kind.form() || (kind == Emphasis::Code && form != Form::Link) {
                    continue;
                }
                assert_eq!(
                    old.contains(&form),
                    new.contains(&form),
                    "{character} {form:?}: {what}"
                );
            }
        }
    }

    /// Every selection in every note deleted, and typed over: what is not selected is
    /// drawn as it was, and no mark is left without its partner.
    #[test]
    fn what_is_deleted_leaves_no_mark_behind() {
        for note in NOTES {
            for (start, _) in note.char_indices() {
                for (end, _) in note.char_indices().filter(|(end, _)| *end > start) {
                    let literal = markdown::scan(note).literal_lines();
                    let spans = markup::around(note, &(0..note.len()), &literal);
                    // Where a mark itself was selected, it was in sight.
                    let in_mark = |at: usize| {
                        spans.iter().any(|span| {
                            [&span.open, &span.close]
                                .iter()
                                .any(|mark| mark.start < at && at < mark.end)
                        })
                    };
                    if in_mark(start) || in_mark(end) || note[start..end].contains('\n') {
                        continue;
                    }
                    let is_marks = (start..end).all(|at| {
                        spans
                            .iter()
                            .any(|span| span.open.contains(&at) || span.close.contains(&at))
                    });
                    if is_marks {
                        continue;
                    }
                    for with in ["", "x"] {
                        let new = match replace(note, &(start..end), with, &literal) {
                            Some(change) => after(note, &change),
                            None => format!("{}{with}{}", &note[..start], &note[end..]),
                        };
                        let kept = |range: Range<usize>| {
                            note[range.clone()]
                                .char_indices()
                                .filter(|(at, _)| {
                                    !spans.iter().any(|span| {
                                        span.form != Form::Fixed
                                            && (span.open.contains(&(range.start + at))
                                                || span.close.contains(&(range.start + at)))
                                    })
                                })
                                .map(|(_, character)| character)
                                .collect::<String>()
                        };
                        let wanted = format!("{}{with}{}", kept(0..start), kept(end..note.len()));
                        assert_eq!(
                            words(&new),
                            wanted,
                            "{with:?} over {:?} of {note:?} gave {new:?}",
                            &note[start..end]
                        );
                    }
                }
            }
        }
    }
}

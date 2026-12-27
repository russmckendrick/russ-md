//! A link put on words, given another address, and taken off again, so that nobody has to
//! see its brackets to do it.

use std::ops::Range;

use super::{Change, Edit, lines_of, marks, moved, sound};
use crate::link::{self, destination};
use crate::links::destination_at;
use crate::markup::{self, Form, Span};
use crate::{attachment, images, library, reading};

/// A link in the note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// All of it, marks and address.
    pub range: Range<usize>,
    /// Its words, as they are written.
    pub words: Range<usize>,
    /// Where it goes: an address, or a note as `[[Note]]`.
    pub address: String,
}

/// The links that a selection has words of, or that a caret is in. An address written by
/// itself is not one of them: its words are the address.
fn at(text: &str, selection: &Range<usize>, literal: &[Range<usize>]) -> Vec<Span> {
    markup::around(text, selection, literal)
        .into_iter()
        .filter(|span| span.form == Form::Link && !text[span.open.clone()].starts_with('<'))
        .filter(|span| {
            if selection.is_empty() {
                (span.open.start..=span.close.end).contains(&selection.start)
            } else {
                selection.start < span.close.end && span.open.start < selection.end
            }
        })
        .collect()
}

fn is_note(text: &str, span: &Span) -> bool {
    text[span.open.clone()].starts_with("[[")
}

/// Where the address of a link is, between its brackets.
fn address_of(text: &str, span: &Span) -> Option<Range<usize>> {
    let close = &text[span.close.clone()];
    let from = close.find('(')? + 1;
    if close[from..].trim_start().starts_with(')') {
        return Some(span.close.start + from..span.close.start + from);
    }
    let (range, angled) = destination_at(close, from)?;
    let start = span.close.start + range.start;
    let end = span.close.start + range.end;
    Some(if angled {
        start - 1..end + 1
    } else {
        start..end
    })
}

/// The link that the selection or the caret is in, or the first that it touches.
pub fn link_at(text: &str, selection: &Range<usize>, literal: &[Range<usize>]) -> Option<Link> {
    let selection = sound(text, selection.clone())?;
    let span = at(text, &selection, literal).into_iter().next()?;
    let address = if is_note(text, &span) {
        let open = &text[span.open.clone()];
        let name = open.trim_start_matches('[').trim_end_matches('|');
        let name = if name.is_empty() {
            &text[span.inner()]
        } else {
            name
        };
        format!("[[{name}]]")
    } else {
        let written = &text[address_of(text, &span)?];
        let plain = written
            .strip_prefix('<')
            .and_then(|written| written.strip_suffix('>'));
        crate::links::unescaped(plain.unwrap_or(written))
    };
    Some(Link {
        range: span.outer(),
        words: span.inner(),
        address,
    })
}

/// Whether the selection is words that can be made a link: on one line, and not an address,
/// which [`super::link`] makes the address of a link whose words are to be typed.
pub fn can_link(text: &str, selection: &Range<usize>, literal: &[Range<usize>]) -> bool {
    let Some(selection) = sound(text, selection.clone()) else {
        return false;
    };
    let words = text[selection.clone()].trim();
    let is_address = super::SCHEMES
        .iter()
        .any(|scheme| words.starts_with(scheme))
        && !words.contains(char::is_whitespace);
    !words.contains('\n') && !is_address && !super::stretches(text, &selection, literal).is_empty()
}

/// An address as it is typed, as a link has it. A site without its `https://` is given it,
/// unless it looks like the name of a file. A note's name ends as the sites of a country do,
/// so it is one only if `is_beside` knows of a note with that name in the same folder.
fn typed(address: &str, is_beside: impl Fn(&str) -> bool) -> String {
    let is_file = address.contains(char::is_whitespace)
        || address.starts_with(['/', '.', '#'])
        || reading::scheme(address).is_some()
        || match note_file(address) {
            Some(name) => name.contains('%') || is_beside(name),
            None => is_named_as_file(address),
        };
    if is_file {
        return address.to_owned();
    }
    link::address(address).unwrap_or_else(|_| address.to_owned())
}

/// The name of the file, if that is all that was typed and it is a note's.
fn note_file(address: &str) -> Option<&str> {
    let name = address.split(['#', '?']).next().unwrap_or_default();
    (!address.contains('/') && library::is_note_name(name)).then_some(name)
}

fn is_named_as_file(address: &str) -> bool {
    let name = address.split(['#', '?']).next().unwrap_or_default();
    !address.contains('/')
        && (images::Kind::of_name(name).is_some()
            || attachment::describe(name).0 != attachment::Sort::Other)
}

/// The name in `[[Note]]`, if that is what was typed.
fn note_named(address: &str) -> Option<&str> {
    let name = address.strip_prefix("[[")?;
    let name = name.strip_suffix("]]").unwrap_or(name);
    let name = name.split('|').next().unwrap_or(name).trim();
    (!name.is_empty() && !name.contains(['[', ']', '\n'])).then_some(name)
}

/// Gives the link in the selection this address, or makes the words that are selected a
/// link to it. An empty address takes the link off. The words stay selected. `is_beside`
/// says whether there is a note of this file name in the folder of the one written in.
///
/// `None` if nothing changes: the selection has no words, is on more than one line or is
/// in code.
pub fn set_link(
    text: &str,
    selection: Range<usize>,
    address: &str,
    literal: &[Range<usize>],
    is_beside: impl Fn(&str) -> bool,
) -> Option<Change> {
    let selection = sound(text, selection)?;
    let address = address.trim();
    if address.is_empty() {
        return unlink(text, selection, literal);
    }
    if link_at(text, &selection, literal).is_some_and(|link| link.address == address) {
        return None;
    }
    let note = note_named(address);
    let written = destination(&typed(address, is_beside));
    let words;
    let (outer, open, close) = if let Some(span) = at(text, &selection, literal).first() {
        words = if selection.is_empty() {
            None
        } else {
            Some(span.inner())
        };
        let inner = &text[span.inner()];
        let named = is_note(text, span);
        let (open, close) = match note {
            // A note by its own name needs no other words.
            Some(name) if named && (span.solid || name == inner) => {
                return changed(
                    text,
                    vec![Edit {
                        range: span.inner().start.min(span.open.start + 2)..span.close.start,
                        with: name.to_owned().into(),
                    }],
                    &selection,
                );
            }
            Some(name) => (format!("[[{name}|"), "]]".to_owned()),
            None if named => ("[".to_owned(), format!("]({written})")),
            None => {
                let at = address_of(text, span)?;
                let close = [
                    &text[span.close.start..at.start],
                    &written,
                    &text[at.end..span.close.end],
                ];
                (text[span.open.clone()].to_owned(), close.concat())
            }
        };
        (span.clone(), open, close)
    } else {
        let lines = lines_of(text, &selection);
        if selection.is_empty() || text[selection.clone()].trim().contains('\n') {
            return None;
        }
        if super::in_code(lines.first()?, literal) {
            return None;
        }
        let words_at = super::stretches(text, &selection, literal)
            .into_iter()
            .next()?;
        let spans = markup::around(text, &selection, literal);
        // Formats that begin or end inside the words go round the link, or into it.
        let inner = marks::whole(text, words_at, &spans);
        words = Some(inner.clone());
        let (open, close) = match note {
            Some(name) if name == &text[inner.clone()] => ("[[".to_owned(), "]]".to_owned()),
            Some(name) => (format!("[[{name}|"), "]]".to_owned()),
            None => ("[".to_owned(), format!("]({written})")),
        };
        let span = Span {
            form: Form::Link,
            open: inner.start..inner.start,
            close: inner.end..inner.end,
            solid: false,
        };
        (span, open, close)
    };
    let edits = vec![
        Edit {
            range: outer.open.clone(),
            with: open.into(),
        },
        Edit {
            range: outer.close.clone(),
            with: close.into(),
        },
    ];
    changed(text, edits, &words.unwrap_or(selection))
}

/// Takes the links off the words that are selected, or that the caret is in. The words
/// stay.
pub fn unlink(text: &str, selection: Range<usize>, literal: &[Range<usize>]) -> Option<Change> {
    let selection = sound(text, selection)?;
    let edits: Vec<Edit> = at(text, &selection, literal)
        .iter()
        .flat_map(|span| [span.open.clone(), span.close.clone()])
        .map(|range| Edit {
            range,
            with: "".into(),
        })
        .collect();
    changed(text, edits, &selection)
}

fn changed(text: &str, edits: Vec<Edit>, select: &Range<usize>) -> Option<Change> {
    // A place in a mark that goes is at that mark's end.
    let out = |at: usize| {
        edits
            .iter()
            .find(|edit| edit.range.start < at && at < edit.range.end)
            .map_or(at, |edit| edit.range.end)
    };
    let (start, end) = (out(select.start), out(select.end));
    let start_to = moved(start, &edits, true);
    let end_to = moved(end, &edits, select.is_empty()).max(start_to);
    let change = super::change(text, &edits, start_to..end_to)?;
    (text.get(change.range.clone())? != change.with).then_some(change)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(note: &str) -> (String, Range<usize>) {
        let (start, end) = match (note.find('‹'), note.find('›')) {
            (Some(start), Some(end)) => (start, end - '‹'.len_utf8()),
            _ => {
                let caret = note.find('¦').unwrap_or(note.len());
                (caret, caret)
            }
        };
        (note.replace(['‹', '›', '¦'], ""), start..end)
    }

    fn shown(text: &str, change: Option<Change>) -> String {
        let Some(change) = change else {
            return "nothing".to_owned();
        };
        let mut new = text.to_owned();
        new.replace_range(change.range, &change.with);
        if change.select.is_empty() {
            new.insert(change.select.start, '¦');
        } else {
            new.insert(change.select.end, '›');
            new.insert(change.select.start, '‹');
        }
        new
    }

    fn linked(note: &str, address: &str) -> String {
        let (text, selection) = parts(note);
        let is_beside = |name: &str| name == "Plan.md";
        shown(&text, set_link(&text, selection, address, &[], is_beside))
    }

    #[test]
    fn a_name_that_ends_as_a_note_does_is_a_site_unless_there_is_that_note() {
        assert_eq!(linked("‹it›", "russ.md"), "[‹it›](https://russ.md)");
        assert_eq!(linked("‹it›", "russ.md/a"), "[‹it›](https://russ.md/a)");
        assert_eq!(linked("‹it›", "Plan.md"), "[‹it›](Plan.md)");
        assert_eq!(linked("‹it›", "Plan.md#Next"), "[‹it›](Plan.md#Next)");
        assert_eq!(linked("‹it›", "../Shed.md"), "[‹it›](../Shed.md)");
        assert_eq!(linked("‹it›", "Old%20plan.md"), "[‹it›](Old%20plan.md)");
        assert_eq!(linked("‹it›", "tides.pdf"), "[‹it›](tides.pdf)");
        // Left as it was, it is not another address.
        assert_eq!(linked("[‹it›](russ.md)", "russ.md"), "nothing");
    }

    fn freed(note: &str) -> String {
        let (text, selection) = parts(note);
        shown(&text, unlink(&text, selection, &[]))
    }

    fn goes_to(note: &str) -> Option<String> {
        let (text, selection) = parts(note);
        link_at(&text, &selection, &[]).map(|link| link.address)
    }

    #[test]
    fn words_become_a_link_and_stay_selected() {
        let site = "https://a.b/c";
        assert_eq!(
            linked("see ‹the plan› now", site),
            "see [‹the plan›](https://a.b/c) now"
        );
        assert_eq!(
            linked("- [ ] ‹the plan ›", site),
            "- [ ] [‹the plan›](https://a.b/c) "
        );
        assert_eq!(linked("see ‹it›", "a.b/c"), "see [‹it›](https://a.b/c)");
        assert_eq!(linked("see ‹it›", "Plan.md"), "see [‹it›](Plan.md)");
        assert_eq!(linked("see ‹it›", "report.pdf"), "see [‹it›](report.pdf)");
        assert_eq!(
            linked("see ‹it›", "My Notes/Plan (2).md"),
            "see [‹it›](<My Notes/Plan (2).md>)"
        );
        assert_eq!(linked("see ‹it›", "[[Plan]]"), "see [[Plan|‹it›]]");
        assert_eq!(linked("see ‹Plan›", "[[Plan]]"), "see [[‹Plan›]]");
        assert_eq!(linked("‹one\ntwo›", site), "nothing");
        assert_eq!(linked("see ‹it›", "  "), "nothing");
        assert_eq!(linked("see ¦", site), "nothing");
        // A format that begins or ends inside the words is taken whole.
        assert_eq!(
            linked("a **b ‹c** d›", site),
            "a [‹**b c** d›](https://a.b/c)"
        );
        assert_eq!(
            linked("a **b ‹c› d**", site),
            "a **b [‹c›](https://a.b/c) d**"
        );
    }

    #[test]
    fn a_link_is_given_another_address() {
        let site = "https://a.b";
        assert_eq!(
            linked("see [‹it›](c.md) now", site),
            "see [‹it›](https://a.b) now"
        );
        assert_eq!(
            linked("see [it¦](c.md \"T\")", site),
            "see [it¦](https://a.b \"T\")"
        );
        assert_eq!(
            linked("see [i¦t](<c d.md>)", site),
            "see [i¦t](https://a.b)"
        );
        assert_eq!(linked("see [i¦t]()", site), "see [i¦t](https://a.b)");
        assert_eq!(linked("see [[Pl¦an]]", "[[Budget]]"), "see [[Budget¦]]");
        assert_eq!(
            linked("see [[Plan|i¦t]]", "[[Budget]]"),
            "see [[Budget|i¦t]]"
        );
        assert_eq!(linked("see [[Plan|i¦t]]", site), "see [i¦t](https://a.b)");
        assert_eq!(linked("see [i¦t](c.md)", "[[Plan]]"), "see [[Plan|i¦t]]");
        assert_eq!(linked("see [i¦t](https://a.b)", site), "nothing");
    }

    #[test]
    fn a_link_is_taken_off_its_words() {
        assert_eq!(freed("see [‹it›](c.md) now"), "see ‹it› now");
        assert_eq!(freed("see [**i¦t**](c.md)"), "see **i¦t**");
        assert_eq!(freed("‹[a](b) and [[C|d]] and [[E]]›"), "‹a and d and E›");
        assert_eq!(linked("see [‹it›](c.md) now", ""), "see ‹it› now");
        assert_eq!(freed("no ‹link›"), "nothing");
    }

    #[test]
    fn a_link_says_where_it_goes() {
        assert_eq!(goes_to("[i¦t](c.md \"T\")").as_deref(), Some("c.md"));
        assert_eq!(goes_to("[i¦t](<c d.md>)").as_deref(), Some("c d.md"));
        assert_eq!(goes_to("[[Pl¦an]]").as_deref(), Some("[[Plan]]"));
        assert_eq!(goes_to("[[Plan#h|i¦t]]").as_deref(), Some("[[Plan#h]]"));
        assert_eq!(goes_to("a ‹b [c](d) e›").as_deref(), Some("d"));
        assert_eq!(goes_to("<https://a¦.b>"), None);
        assert_eq!(goes_to("no l¦ink"), None);
    }
}

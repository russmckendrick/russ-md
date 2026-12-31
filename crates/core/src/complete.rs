//! What is offered while something is typed in a note, for the app's editor and for the
//! terminal version's: the notes there are after `[[`, and the headings of one after
//! `[[Note#`, the five callouts after `> [!`, the days to come after `due:` in a todo and how
//! often after `every:`, the tags there are after `#` and a letter, and emoji after `:` and two
//! letters.
//!
//! Each kind knows for itself when it is being typed ([`links::typing`], [`tags::typing`] and
//! the others). This puts them in their order and says what each writes. That the caret is
//! not in code is for the caller to know.

use std::collections::HashSet;
use std::ops::Range;
use std::path::Path;

use crate::board::{self, Columns};
use crate::callout::{self, Callout};
use crate::dates::{self, Date};
use crate::index::{Called, Index};
use crate::{due, emoji, lang, links, passage, rank, repeat, tags};

/// How many notes, headings, tags and emoji are offered.
const NOTES: usize = 12;
const HEADINGS: usize = 12;
const TAGS: usize = 8;
const EMOJI: usize = 8;

/// One thing that can take the place of what is being typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub label: String,
    /// What is said of it beside its name.
    pub detail: Option<String>,
    /// What is written.
    pub with: String,
    /// It is a note, by the name a link has for it.
    pub note: bool,
}

/// What is offered at the caret, and the byte of its line that what it takes the place of
/// begins at. That goes to the caret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offered {
    pub at: usize,
    pub all: Vec<Offer>,
}

/// The line that is being typed in, on each side of the caret.
#[derive(Clone, Copy, Debug)]
pub struct Typed<'a> {
    pub before: &'a str,
    pub after: &'a str,
    /// The whole note as it is now, which the index may not have yet.
    pub note: &'a str,
    /// How the lines of the note end.
    pub ending: &'a str,
}

/// What is offered for what is typed in the note at `from`. `None` if nothing is.
/// `columns` are the user's own on the board.
pub fn offer(
    index: &Index,
    from: &Path,
    typed: Typed<'_>,
    today: Date,
    columns: &Columns,
) -> Option<Offered> {
    let before = typed.before;
    let (at, all) = if let Some(at) = links::typing(before) {
        (at, notes(index, from, typed, at))
    } else if let Some((target, at)) = links::typing_heading(before) {
        headings(index, from, typed, target, at)
    } else if let Some(at) = callout::typing(before) {
        (at, callouts(&before[at..], typed))
    } else if let Some(at) = due::typing(before) {
        (at, days(&before[at..], today))
    } else if let Some(at) = repeat::typing(before) {
        (at, named(repeat::offer(&before[at..])))
    } else if let Some(at) = board::typing(before) {
        (at, named(columns.offer(&before[at..])))
    } else if let Some(at) = tags::typing(before) {
        (at, tagged(index, &before[at..]))
    } else {
        let at = emoji::typing(before)?;
        (at, pictures(&before[at..]))
    };
    (!all.is_empty()).then_some(Offered { at, all })
}

fn plain(label: String, detail: Option<String>, with: String) -> Offer {
    Offer {
        label,
        detail,
        with,
        note: false,
    }
}

/// What ends a link, unless it has been closed already further along the line.
fn ending(after: &str) -> &'static str {
    if links::is_closed(after) { "" } else { "]]" }
}

/// A note that what was typed matches.
struct Matched<'a> {
    rel: &'a Path,
    title: &'a str,
    /// The name of its file.
    stem: String,
    /// Another name it has, when what was typed matches that better than its own.
    alias: Option<&'a str>,
}

/// The notes that are called something like what was typed, the best first.
fn matching<'a>(index: &'a Index, typed: &str, most: usize) -> Vec<Matched<'a>> {
    let notes: Vec<(Called<'a>, String)> = index
        .called()
        .map(|note| {
            let stem = note.rel.file_stem().unwrap_or_default().to_string_lossy();
            (note, stem.into_owned())
        })
        .collect();
    let mut names: Vec<((usize, Option<&'a str>), &str)> = Vec::new();
    for (at, (note, stem)) in notes.iter().enumerate() {
        names.push(((at, None), stem));
        if !note.title.eq_ignore_ascii_case(stem) {
            names.push(((at, None), note.title));
        }
        // With nothing typed every name matches, and a note is offered by its own.
        if !typed.trim().is_empty() {
            let aliases = note.aliases.iter().map(String::as_str);
            names.extend(aliases.map(|alias| ((at, Some(alias)), alias)));
        }
    }
    let most_names = names.len();
    let mut found: Vec<(usize, Option<&'a str>)> = Vec::new();
    for (name, _) in rank::rank(typed, names, most_names) {
        if !found.iter().any(|(at, _)| *at == name.0) {
            found.push(name);
        }
        if found.len() == most {
            break;
        }
    }
    let matched = |(at, alias): (usize, Option<&'a str>)| Matched {
        rel: notes[at].0.rel,
        title: notes[at].0.title,
        stem: notes[at].1.clone(),
        alias,
    };
    found.into_iter().map(matched).collect()
}

/// A note is offered by its file name, which is what a link is written with, and found by its
/// title too where the two differ, as they do for a daily note. Found by another name it has,
/// it is offered by that, and the link is to its file and shows the name, since other apps
/// find a note by its file alone.
fn notes(index: &Index, from: &Path, typed: Typed<'_>, at: usize) -> Vec<Offer> {
    let end = ending(typed.after);
    // There may be words already for the link to show, or a heading that it is to.
    let has_more = end.is_empty() && !typed.after.starts_with("]]");
    let in_table = links::in_table(typed.before);
    matching(index, &typed.before[at..], NOTES)
        .into_iter()
        .map(|note| {
            let Matched {
                rel, title, stem, ..
            } = note;
            let target = index.names().target_for(from, rel, false, false);
            if let Some(alias) = note.alias {
                let inner = if has_more {
                    target.clone()
                } else {
                    links::showing(&target, alias, in_table)
                };
                return Offer {
                    label: alias.to_owned(),
                    detail: Some(target),
                    with: format!("{inner}{end}"),
                    note: true,
                };
            }
            let folder = rel
                .parent()
                .map(|folder| folder.to_string_lossy().into_owned())
                .filter(|folder| !folder.is_empty());
            Offer {
                label: target.clone(),
                detail: if title.eq_ignore_ascii_case(&stem) {
                    folder
                } else {
                    Some(title.to_owned())
                },
                with: format!("{target}{end}"),
                note: true,
            }
        })
        .collect()
}

/// The headings of the note a link is to, in their order until something is typed. `target` is
/// where the note is named on the line, and `at` where the heading begins. The answer is where
/// what is offered goes, which is there too, and what is offered.
///
/// A name that is not a note's yet, because only some of it is typed, stands for the note that
/// would be offered first for it, and is written whole with the heading.
fn headings(
    index: &Index,
    from: &Path,
    typed: Typed<'_>,
    target: Range<usize>,
    at: usize,
) -> (usize, Vec<Offer>) {
    let name = &typed.before[target.clone()];
    let end = ending(typed.after);
    let is_here = |rel: &Path| rel == from;
    let (rel, whole) = if name.is_empty() {
        (from, None)
    } else if let Some(rel) = index.names().resolve(from, name) {
        (rel, None)
    } else if let Some(Matched { rel, .. }) = matching(index, name, 1).pop() {
        (rel, Some(index.names().target_for(from, rel, false, false)))
    } else {
        return (at, Vec::new());
    };
    let text = if is_here(rel) {
        typed.note
    } else {
        index.text(rel).unwrap_or_default()
    };
    let mut found = passage::headings(text);
    // A link to the note goes to its title as it is.
    if passage::opens_with_title(text, &found) {
        found.remove(0);
    }
    // Of two that say the same, a link finds the first.
    let mut seen = HashSet::new();
    found.retain(|heading| {
        links::can_name(&heading.text) && seen.insert(links::fold(&heading.text))
    });
    let names = found.iter().map(|heading| (heading, heading.text.as_str()));
    let offered = rank::rank(typed.before[at..].trim_start(), names, HEADINGS)
        .into_iter()
        .map(|(heading, _)| {
            let said = &heading.text;
            match &whole {
                Some(note) => plain(
                    said.clone(),
                    Some(note.clone()),
                    format!("{note}#{said}{end}"),
                ),
                None => plain(
                    said.clone(),
                    Some(lang::common::heading_of_level(heading.level)),
                    format!("{said}{end}"),
                ),
            }
        })
        .collect();
    (if whole.is_some() { target.start } else { at }, offered)
}

fn callouts(written: &str, typed: Typed<'_>) -> Vec<Offer> {
    // The rest of the line may already have the bracket that closes it.
    let end = match typed.after.trim_end() {
        "" => format!("]{}> ", typed.ending),
        "]" => String::new(),
        _ => return Vec::new(),
    };
    let written = written.to_ascii_lowercase();
    Callout::ALL
        .into_iter()
        .filter(|callout| callout.name().starts_with(&written))
        .map(|callout| {
            let name = callout.name().to_ascii_uppercase();
            plain(callout.label().to_owned(), None, format!("{name}{end}"))
        })
        .collect()
}

fn days(typed: &str, today: Date) -> Vec<Offer> {
    due::offer(typed, today)
        .into_iter()
        .map(|(name, date)| {
            let written = dates::daily_stem(date);
            plain(name, Some(written.clone()), written)
        })
        .collect()
}

/// What can follow a mark, from how each is written and how it is said.
fn named(offered: Vec<(String, String)>) -> Vec<Offer> {
    offered
        .into_iter()
        .map(|(written, label)| plain(label, Some(written.clone()), written))
        .collect()
}

fn tagged(index: &Index, typed: &str) -> Vec<Offer> {
    let known: Vec<(&str, usize)> = index
        .tags()
        .iter()
        .map(|tag| (tag.name.as_str(), tag.notes + tag.links))
        .collect();
    tags::offer(typed, &known, TAGS)
        .into_iter()
        .map(|place| {
            let (name, count) = known[place];
            plain(format!("#{name}"), Some(count.to_string()), name.to_owned())
        })
        .collect()
}

fn pictures(typed: &str) -> Vec<Offer> {
    emoji::offer(typed, EMOJI)
        .into_iter()
        .map(|offered| {
            plain(
                format!("{}  {}", offered.emoji, offered.shortcode),
                None,
                format!("{}:", offered.shortcode),
            )
        })
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn index() -> Index {
        Index::of_texts([
            (
                "Work/Project kickoff.md",
                "# Project kickoff\n\n#work/clients",
            ),
            (
                "Garage door.md",
                "---\naliases: [The shutter, \"Up ]] over\"]\n---\n\n# Garage door\n\n#home #work",
            ),
            ("Daily/2026-12-27.md", "# Sunday 27 December 2026\n"),
            (
                "Work/Plan.md",
                "# Plan\n\n## Goals\n\n### Out of *scope*\n\n## goals\n\n## A | B\n\n\
                 ```\n# not one\n```\n\n## C# and [this](x)\n",
            ),
        ])
    }

    /// What is typed in is not the text the index has.
    const HERE: &str = "# Here\n\n## First\n\n## Second\n";

    fn columns() -> Columns {
        Columns::typed("Doing, On hold").unwrap()
    }

    fn on(before: &str, after: &str) -> Vec<(String, Option<String>, String)> {
        let typed = Typed {
            before,
            after,
            note: HERE,
            ending: "\n",
        };
        let today = jiff::civil::date(2026, 12, 27);
        let offered = offer(&index(), Path::new("Here.md"), typed, today, &columns());
        let offered = offered.map(|offered| offered.all).unwrap_or_default();
        let said = |offer: Offer| (offer.label, offer.detail, offer.with);
        offered.into_iter().map(said).collect()
    }

    fn some(text: &str) -> Option<String> {
        Some(text.to_owned())
    }

    #[test]
    fn a_note_is_offered_by_its_file_and_found_by_its_title() {
        assert_eq!(
            on("See [[kick", ""),
            [(
                "Project kickoff".to_owned(),
                some("Work"),
                "Project kickoff]]".to_owned()
            )]
        );
        // The link is closed already, and a day is found by its name.
        assert_eq!(
            on("See [[sunday", "]] then"),
            [(
                "2026-12-27".to_owned(),
                some("Sunday 27 December 2026"),
                "2026-12-27".to_owned()
            )]
        );
        assert_eq!(on("See [[", "").len(), 4);
        // What comes after the name is kept, and its brackets are the link's.
        assert_eq!(on("See [[kick", "|the start]]")[0].2, "Project kickoff");
        assert_eq!(on("See [[kick", "#Agenda]]")[0].2, "Project kickoff");
        assert_eq!(on("See [[kick", "| and [[Plan]]")[0].2, "Project kickoff]]");
    }

    #[test]
    fn the_headings_of_a_note_are_offered_after_its_name() {
        let said = |before: &str, after: &str| -> Vec<(String, String)> {
            let all = on(before, after).into_iter();
            all.map(|(label, _, with)| (label, with)).collect()
        };
        let pair = |label: &str, with: &str| (label.to_owned(), with.to_owned());
        // In their order, without the title, one that says what another did, one that cannot
        // be written in a link and what is in code.
        assert_eq!(
            said("See [[plan#", ""),
            [
                pair("Goals", "Goals]]"),
                pair("Out of scope", "Out of scope]]"),
                pair("C# and this", "C# and this]]"),
            ]
        );
        assert_eq!(on("See [[plan#", "")[1].1, some("Heading 3"));
        assert_eq!(
            said("[[Plan#sco", "]]"),
            [pair("Out of scope", "Out of scope")]
        );
        assert_eq!(
            said("[[Plan#C# an", ""),
            [pair("C# and this", "C# and this]]")]
        );
        assert_eq!(said("[[Plan#go", "|why]]"), [pair("Goals", "Goals")]);
        // The note itself, as it is now.
        assert_eq!(
            said("[[#", ""),
            [pair("First", "First]]"), pair("Second", "Second]]")]
        );
        for none in [
            "`[[Plan#",
            "[[Plan#Goals]] ",
            "[[Plan#Goals|",
            "[[Garage door#",
            "[[zzz#",
        ] {
            assert!(on(none, "").is_empty(), "{none}");
        }
    }

    #[test]
    fn a_note_is_offered_by_another_name_when_that_is_what_was_typed() {
        let one =
            |label: &str, with: &str| [(label.to_owned(), some("Garage door"), with.to_owned())];
        // The link is to the file, which every app finds, and shows the name.
        assert_eq!(
            on("[[shut", ""),
            one("The shutter", "Garage door|The shutter]]")
        );
        assert_eq!(
            on("[[shut", "]]"),
            one("The shutter", "Garage door|The shutter")
        );
        // There are words for it to show already.
        assert_eq!(
            on("[[shut", "|that door]]"),
            one("The shutter", "Garage door")
        );
        // In a table the bar would end the cell.
        assert_eq!(
            on("| [[shut", " |"),
            one("The shutter", "Garage door\\|The shutter]]")
        );
        // A link cannot show its own closing brackets, so it is to the note alone.
        assert_eq!(on("[[over", ""), one("Up ]] over", "Garage door]]"));
        // Its own name is offered as it was, and with nothing typed it is there once.
        assert_eq!(on("[[gar", "")[0].2, "Garage door]]");
        assert_eq!(on("[[", "").len(), 4);
    }

    #[test]
    fn a_name_that_is_begun_stands_for_the_note_offered_first() {
        let typed = Typed {
            before: "See [[pla#go",
            after: "",
            note: HERE,
            ending: "\n",
        };
        let today = jiff::civil::date(2026, 12, 27);
        let offered = offer(&index(), Path::new("Here.md"), typed, today, &columns()).unwrap();
        // The name is written whole, so it goes where the name began.
        assert_eq!(offered.at, "See [[".len());
        assert_eq!(offered.all[0].with, "Plan#Goals]]");
        assert_eq!(offered.all[0].label, "Goals");
        assert_eq!(offered.all[0].detail, some("Plan"));
    }

    #[test]
    fn callouts_days_and_times_are_offered_where_they_are_typed() {
        // Tip is the only one that begins with a t.
        assert_eq!(on("> [!t", ""), [("Tip".into(), None, "TIP]\n> ".into())]);
        assert_eq!(on("> [!t", "]"), [("Tip".into(), None, "TIP".into())]);
        assert!(on("> [!t", "rest").is_empty());
        assert_eq!(on("- [ ] Call due:tod", "")[0].2, "2026-12-27");
        assert!(!on("- [ ] Water every:", "").is_empty());
        assert_eq!(
            on("- [ ] Write status:o", ""),
            [("On hold".into(), some("on-hold"), "on-hold".into())]
        );
        assert!(on("Write status:o", "").is_empty());
    }

    #[test]
    fn tags_and_emoji_are_offered_by_what_they_begin_with() {
        let tags: Vec<String> = on("About #wo", "").into_iter().map(|tag| tag.2).collect();
        assert_eq!(tags, ["work", "work/clients"]);
        // A whole one ends the offer, so that `↩` ends the line.
        assert!(on("About #home", "").is_empty());
        assert!(on(":tad", "").iter().any(|one| one.2 == "tada:"));
        assert!(on("Nothing here", "").is_empty());
    }
}

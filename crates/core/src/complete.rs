//! What is offered while something is typed in a note, for the app's editor and for the
//! terminal version's: the notes there are after `[[`, the five callouts after `> [!`, the
//! days to come after `due:` in a todo and how often after `every:`, the tags there are after
//! `#` and a letter, and emoji after `:` and two letters.
//!
//! Each kind knows for itself when it is being typed ([`links::typing`], [`tags::typing`] and
//! the others). This puts them in their order and says what each writes. That the caret is
//! not in code is for the caller to know.

use std::path::Path;

use crate::callout::{self, Callout};
use crate::dates::{self, Date};
use crate::index::Index;
use crate::{due, emoji, links, rank, repeat, tags};

/// How many notes, tags and emoji are offered.
const NOTES: usize = 12;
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
    /// How the lines of the note end.
    pub ending: &'a str,
}

/// What is offered for what is typed in the note at `from`. `None` if nothing is.
pub fn offer(index: &Index, from: &Path, typed: Typed<'_>, today: Date) -> Option<Offered> {
    let Typed { before, after, .. } = typed;
    let (at, all) = if let Some(at) = links::typing(before) {
        let closed = after.starts_with("]]");
        (at, notes(index, from, &before[at..], closed))
    } else if let Some(at) = callout::typing(before) {
        (at, callouts(&before[at..], typed))
    } else if let Some(at) = due::typing(before) {
        (at, days(&before[at..], today))
    } else if let Some(at) = repeat::typing(before) {
        (at, times(&before[at..]))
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

/// A note is offered by its file name, which is what a link is written with, and found by its
/// title too where the two differ, as they do for a daily note.
fn notes(index: &Index, from: &Path, typed: &str, closed: bool) -> Vec<Offer> {
    let notes: Vec<(&Path, &str, String)> = index
        .titles()
        .map(|(rel, title)| {
            let stem = rel.file_stem().unwrap_or_default().to_string_lossy();
            (rel, title, stem.into_owned())
        })
        .collect();
    let candidates = notes.iter().enumerate().flat_map(|(at, (_, title, stem))| {
        let by_title = (!title.eq_ignore_ascii_case(stem)).then_some((at, *title));
        std::iter::once((at, stem.as_str())).chain(by_title)
    });
    let mut offered: Vec<usize> = Vec::new();
    for (at, _) in rank::rank(typed, candidates, NOTES * 3) {
        if !offered.contains(&at) {
            offered.push(at);
        }
        if offered.len() == NOTES {
            break;
        }
    }
    offered
        .into_iter()
        .map(|at| {
            let (rel, title, stem) = &notes[at];
            let target = index.names().target_for(from, rel, false, false);
            let folder = rel
                .parent()
                .map(|folder| folder.to_string_lossy().into_owned())
                .filter(|folder| !folder.is_empty());
            Offer {
                label: target.clone(),
                detail: if title.eq_ignore_ascii_case(stem) {
                    folder
                } else {
                    Some((*title).to_owned())
                },
                with: if closed {
                    target
                } else {
                    format!("{target}]]")
                },
                note: true,
            }
        })
        .collect()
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

fn times(typed: &str) -> Vec<Offer> {
    repeat::offer(typed)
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
            ("Garage door.md", "# Garage door\n\n#home #work"),
            ("Daily/2026-12-27.md", "# Sunday 27 December 2026\n"),
        ])
    }

    fn on(before: &str, after: &str) -> Vec<(String, Option<String>, String)> {
        let typed = Typed {
            before,
            after,
            ending: "\n",
        };
        let today = jiff::civil::date(2026, 12, 27);
        let offered = offer(&index(), Path::new("Plan.md"), typed, today);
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
        assert_eq!(on("See [[", "").len(), 3);
    }

    #[test]
    fn callouts_days_and_times_are_offered_where_they_are_typed() {
        // Tip is the only one that begins with a t.
        assert_eq!(on("> [!t", ""), [("Tip".into(), None, "TIP]\n> ".into())]);
        assert_eq!(on("> [!t", "]"), [("Tip".into(), None, "TIP".into())]);
        assert!(on("> [!t", "rest").is_empty());
        assert_eq!(on("- [ ] Call due:tod", "")[0].2, "2026-12-27");
        assert!(!on("- [ ] Water every:", "").is_empty());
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

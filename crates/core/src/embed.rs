//! A note shown inside another (the plan, decision 67 and section 3.7).
//!
//! `![[Note]]` alone on a line stands for the note it names, and `![[Note#Heading]]` for the
//! section under that heading. The file holds the link and nothing more: what is shown is
//! read from the index each time a note is drawn, so it is always what the other note says.
//!
//! What stands for the link is a quotation: the note's title as a link to it, then its text.
//! Its links and pictures are written as the note that shows it needs them. A note shown
//! inside another shows no notes of its own, only links to them, so nothing goes round.

use std::borrow::Cow;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::index::Index;
use crate::links::{self, WikiLink};
use crate::passage;

/// The name of the card the read view draws one in: the marker its quotation begins with.
/// It is never written to a file.
pub const EMBED: &str = "russmd-embed";

/// The most of a note that is shown inside another, in bytes. The rest is a click away.
const LONGEST: usize = 24 * 1024;
/// The most notes one note shows.
const MOST: usize = 40;

/// The notes that can be shown in one note.
#[derive(Clone, Default)]
pub struct Embeds {
    index: Option<Arc<Index>>,
    /// The note they are shown in.
    host: PathBuf,
}

/// A note to be shown in place of a link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    /// The link, as a range of the note it is in.
    pub range: Range<usize>,
    /// The title, as a wiki link to the note, and then its text.
    pub text: String,
}

impl Embeds {
    pub fn new(index: Arc<Index>, host: &Path) -> Self {
        Self {
            index: Some(index),
            host: host.to_path_buf(),
        }
    }

    /// The notes `note` shows, in order.
    pub fn find(&self, note: &str) -> Vec<Shown> {
        let Some(index) = self.index.as_ref().filter(|_| may_show(note)) else {
            return Vec::new();
        };
        links::find(note)
            .into_iter()
            .filter(|link| link.embed && is_alone(note, &link.range))
            .filter_map(|link| {
                Some(Shown {
                    text: self.shown(index, note, &link)?,
                    range: link.range,
                })
            })
            .take(MOST)
            .collect()
    }

    /// Something that is another number when what `note` shows of others has changed.
    pub fn stamp(&self, note: &str) -> u64 {
        let shown = self.find(note);
        if shown.is_empty() {
            return 0;
        }
        let mut hasher = DefaultHasher::new();
        for shown in shown {
            shown.text.hash(&mut hasher);
        }
        hasher.finish()
    }

    /// The title and the text of the note a link names, or `None` when there is no such note
    /// or no such heading in it. The link then stays the link it is.
    fn shown(&self, index: &Index, note: &str, link: &WikiLink) -> Option<String> {
        let parts = link.parts(note);
        if parts.target.is_empty() {
            return None;
        }
        let rel = index.names().resolve(&self.host, parts.target)?;
        if rel == self.host {
            return None;
        }
        let whole = index.text(rel)?;
        let title = index.title(rel).unwrap_or(parts.target);
        let (body, name) = match parts.heading {
            Some(heading) => {
                let section = passage::section(whole, heading)?;
                let under = &whole[section.range];
                let rest = under.split_once('\n').map_or("", |(_, rest)| rest);
                (rest, format!("{title} › {}", section.heading.text))
            }
            None => (
                without_title(&whole[passage::body_start(whole)..]),
                title.to_owned(),
            ),
        };
        let (body, is_cut) = cut(body.trim_matches(['\n', '\r']));
        let body = links::read_from(body, rel, &self.host, index.names());
        // A bracket or a bar would end the link its title is written as.
        let name = match parts.label {
            Some(label) if !label.is_empty() => label.to_owned(),
            _ => name.replace(['[', ']', '|', '\n'], " "),
        };
        let heading = parts.heading.map(|heading| format!("#{heading}"));
        let to = format!("{}{}", parts.target, heading.unwrap_or_default());
        let mut text = format!("[[{to}|{name}]]");
        if !body.trim().is_empty() {
            text.push_str("\n\n");
            text.push_str(body.trim_end());
        }
        if is_cut {
            text.push_str(&format!(
                "\n\n[[{to}|{}]]",
                crate::lang::reading::the_rest_is_in_the_note()
            ));
        }
        Some(text)
    }
}

/// A note with the notes it shows written out in it, for a page that is not the read view.
pub struct Expanded<'a> {
    pub text: Cow<'a, str>,
    /// Where each quotation is in `text`, and the link it stands for in the note.
    pub quotes: Vec<(Range<usize>, Range<usize>)>,
}

impl Expanded<'_> {
    /// The place in the note that `offset` in the text stands for.
    pub fn to_note(&self, offset: usize) -> usize {
        let before = self
            .quotes
            .partition_point(|(quote, _)| quote.start <= offset);
        match before.checked_sub(1).and_then(|at| self.quotes.get(at)) {
            None => offset,
            Some((quote, link)) if offset < quote.end => link.start,
            Some((quote, link)) => link.end + (offset - quote.end),
        }
    }
}

/// Writes out the notes that `note` shows, each as a quotation.
pub fn expand<'a>(note: &'a str, embeds: &Embeds) -> Expanded<'a> {
    let shown = embeds.find(note);
    if shown.is_empty() {
        return Expanded {
            text: Cow::Borrowed(note),
            quotes: Vec::new(),
        };
    }
    let mut text = String::with_capacity(note.len() * 2);
    let mut quotes = Vec::with_capacity(shown.len());
    let mut copied = 0;
    for one in shown {
        text.push_str(&note[copied..one.range.start]);
        let from = text.len();
        text.push_str(&quoted(&one.text));
        quotes.push((from..text.len(), one.range.clone()));
        copied = one.range.end;
    }
    text.push_str(&note[copied..]);
    Expanded {
        text: Cow::Owned(text),
        quotes,
    }
}

/// `text` as a quotation, with no line break after it.
pub fn quoted(text: &str) -> String {
    let lines: Vec<String> = text
        .lines()
        .map(|line| {
            if line.is_empty() {
                ">".to_owned()
            } else {
                format!("> {line}")
            }
        })
        .collect();
    lines.join("\n")
}

/// Whether a note could show another. Most have none, and nothing more is done for them.
pub fn may_show(note: &str) -> bool {
    note.contains("![[")
}

/// Whether the link has its line to itself, from the first column, with nothing on the
/// lines above and below. A quotation in its place is then a block of its own.
fn is_alone(note: &str, link: &Range<usize>) -> bool {
    let above = &note[..link.start];
    let below = &note[link.end..];
    let (rest, after) = below.split_once('\n').unwrap_or((below, ""));
    let next = after.split('\n').next().unwrap_or_default();
    let Some(before) = above.strip_suffix('\n') else {
        return above.trim_start_matches('\u{feff}').is_empty()
            && rest.trim().is_empty()
            && next.trim().is_empty();
    };
    let last = before.rsplit('\n').next().unwrap_or_default();
    // The line that closes the front matter is as good as a blank one.
    let opens = passage::front_matter(note).is_some_and(|front| front.end == link.start);
    (last.trim().is_empty() || opens) && rest.trim().is_empty() && next.trim().is_empty()
}

/// The text of a note after its title, which stands over it already.
fn without_title(body: &str) -> &str {
    let from = body.len() - body.trim_start().len();
    match body[from..].strip_prefix("# ") {
        Some(rest) => rest.split_once('\n').map_or("", |(_, rest)| rest),
        None => body,
    }
}

/// As much of a long text as is shown, up to the end of a line, and whether that is less
/// than all of it.
fn cut(text: &str) -> (&str, bool) {
    if text.len() <= LONGEST {
        return (text, false);
    }
    let mut end = LONGEST;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let end = text[..end].rfind('\n').unwrap_or(end);
    (&text[..end], true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn embeds(host: &str, notes: &[(&str, &str)]) -> Embeds {
        let index = Index::of_texts(notes.iter().copied());
        Embeds::new(Arc::new(index), Path::new(host))
    }

    fn shown(host: &str, note: &str, others: &[(&str, &str)]) -> Vec<String> {
        embeds(host, others)
            .find(note)
            .into_iter()
            .map(|shown| shown.text)
            .collect()
    }

    const PLAN: &str = "---\ntags: [work]\n---\n# The plan\n\nBegin.\n\n## Money\n\nTen pounds.\n\n### More\n\nTwo.\n\n## People\n\nSam.\n";

    #[test]
    fn a_link_alone_on_its_line_shows_the_note() {
        let notes = [("Work/Plan.md", PLAN)];
        assert_eq!(
            shown("Today.md", "Before\n\n![[Plan]]\n\nAfter\n", &notes),
            [
                "[[Plan|The plan]]\n\nBegin.\n\n## Money\n\nTen pounds.\n\n### More\n\nTwo.\n\n## People\n\nSam."
            ]
        );
        // One section is what is under its heading, up to the next of its level.
        assert_eq!(
            shown("Today.md", "![[Plan#money]]", &notes),
            ["[[Plan#money|The plan › Money]]\n\nTen pounds.\n\n### More\n\nTwo."]
        );
        assert_eq!(
            shown("Today.md", "![[Plan#People|Who]]", &notes),
            ["[[Plan#People|Who]]\n\nSam."]
        );
    }

    #[test]
    fn only_one_that_has_its_line_to_itself_is_shown() {
        let notes = [("Plan.md", PLAN)];
        for note in [
            "See ![[Plan]]",
            "![[Plan]] says",
            "Above\n![[Plan]]",
            "![[Plan]]\nBelow",
            "- ![[Plan]]",
            "  ![[Plan]]",
            "> ![[Plan]]",
            "```\n\n![[Plan]]\n\n```",
            "[[Plan]]",
            // Not there, or no such heading.
            "![[Gone]]",
            "![[Plan#Gone]]",
            "![[#Money]]",
        ] {
            assert_eq!(shown("Today.md", note, &notes), [""; 0], "{note}");
        }
        for note in [
            "![[Plan]]",
            "---\na: b\n---\n![[Plan]]\n",
            "\n![[Plan]]  \n",
        ] {
            assert_eq!(shown("Today.md", note, &notes).len(), 1, "{note}");
        }
    }

    #[test]
    fn a_note_does_not_show_itself_and_what_it_shows_shows_nothing() {
        let notes = [
            ("A.md", "# A\n\n![[B]]\n"),
            ("B.md", "# B\n\n![[A]]\n\nEnd\n"),
        ];
        assert_eq!(shown("A.md", "![[A]]", &notes), [""; 0]);
        assert_eq!(shown("A.md", "![[B]]", &notes), ["[[B|B]]\n\n[[A]]\n\nEnd"]);
    }

    #[test]
    fn what_it_links_to_is_found_from_the_note_that_shows_it() {
        let notes = [
            (
                "Work/Plan.md",
                "# Plan\n\n![](../assets/a.png) [b](Notes/b.md#x) [w](https://x.y/z) [[Sam]] [[#Money]] `[[#Money]]`\n\nSo[^1].\n\n[^1]: Said.\n",
            ),
            ("Work/Sam.md", "# Sam\n"),
            ("Home/Sam.md", "# Sam\n"),
        ];
        assert_eq!(
            shown("Home/Today.md", "![[Plan]]", &notes),
            [
                "[[Plan|Plan]]\n\n![](../assets/a.png) [b](../Work/Notes/b.md#x) [w](https://x.y/z) [[Work/Sam]] [[Work/Plan#Money]] `[[#Money]]`\n\nSo\\[^1].\n\n\\[^1]: Said."
            ]
        );
    }

    #[test]
    fn a_long_note_is_cut_at_a_line_and_says_so() {
        let long = format!("# Long\n\n{}", "A line of words\n".repeat(4000));
        let text = &shown("A.md", "![[Long]]", &[("Long.md", &long)])[0];
        assert!(text.len() < LONGEST + 200);
        assert!(text.ends_with("A line of words\n\n[[Long|The rest is in the note]]"));
    }

    #[test]
    fn the_whole_note_can_be_written_out_and_places_found_in_it() {
        let embeds = embeds("Today.md", &[("B.md", "# B\n\nOne\n\n\nTwo\n")]);
        let note = "Before\n\n![[B]]\n\nAfter";
        let out = expand(note, &embeds);
        assert_eq!(
            out.text,
            "Before\n\n> [[B|B]]\n>\n> One\n>\n>\n> Two\n\nAfter"
        );
        let at = |text: &str| out.text.find(text).map(|at| out.to_note(at));
        assert_eq!(at("Before"), Some(0));
        assert_eq!(at("Two"), Some(8));
        assert_eq!(at("After"), note.find("After"));
        assert!(matches!(expand("No links", &embeds).text, Cow::Borrowed(_)));
    }

    #[test]
    fn the_stamp_changes_with_what_is_shown_and_nothing_else() {
        let note = "![[B]]";
        let stamp = |b: &str, c: &str| embeds("Today.md", &[("B.md", b), ("C.md", c)]).stamp(note);
        assert_eq!(stamp("one", "x"), stamp("one", "y"));
        assert_ne!(stamp("one", "x"), stamp("two", "x"));
        assert_eq!(embeds("Today.md", &[]).stamp(note), 0);
    }
}

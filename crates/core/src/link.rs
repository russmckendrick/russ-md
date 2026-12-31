//! A saved web page: one markdown file in the links folder (the plan, decision 56 and
//! section 3.31).
//!
//! ```markdown
//! ---
//! saved: 2026-12-25T14:32:00
//! ---
//! # Practical Typography
//!
//! [![Practical Typography](../assets/2026/12/Practical%20Typography.jpg)](https://practicaltypography.com "practicaltypography.com · A book on setting text well")
//!
//! #type #reference
//!
//! Read the chapter on line length again.
//!
//! ## Highlights
//!
//! > A line should be between 45 and 90 characters long.
//!
//! ## Page text
//!
//! What the page itself says, as markdown.
//! ```
//!
//! The last two parts are there only when there is something in them. What is under
//! [`PAGE_TEXT`] is the page's and not the user's: [`crate::article`] made it.
//!
//! The card is the one [`crate::clip`] makes of an address pasted in a note, so any
//! markdown app shows it. A file in the links folder is a link when the first thing in it,
//! after its heading, is such a card. Anything else there is an ordinary note.
//!
//! A link is edited by its fields and not as text. [`changed`] changes one of them and
//! leaves every other byte of the file as it is, whoever wrote it.

use std::ops::Range;
use std::path::{Path, PathBuf};

use pulldown_cmark::{Event, Parser, Tag, TagEnd};

use crate::article::Marked;
use crate::clip::{self, BETWEEN, Clip};
use crate::dates::{Date, LocalTime};
use crate::library::SavedLink;
use crate::retag::{NotExactly, Retag};
use crate::vault::{self, Saved};
use crate::{
    Error, Result, article, fs, images, lang, library, links, note, page, passage, tags, text,
};

/// The folder links are kept in, unless Settings names another.
pub const LINKS_FOLDER: &str = "Links";

/// The headings of the passages the user marked, and of the text of the page, which is
/// last because it has headings of its own.
pub const HIGHLIGHTS: &str = "## Highlights";
pub const PAGE_TEXT: &str = "## Page text";

/// How many times a change is made again when something else writes the file between
/// reading it and writing it.
const TRIES: usize = 5;

/// What a link's file says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Page {
    pub title: String,
    pub address: String,
    pub is_video: bool,
    /// The line that says where it is from: a server's name, or `YouTube · jawed`.
    pub detail: String,
    /// What the page says it is about. A video has nothing here.
    pub about: String,
    /// The tags on the line under the card, as they were written, without their marks.
    pub tags: Vec<String>,
    /// What the user wrote under it.
    pub words: String,
    /// When it was saved, if the file says.
    pub saved: Option<LocalTime>,
    /// Its picture, as a path inside the notes folder.
    pub picture: Option<PathBuf>,
    /// The passages of the page that the user marked, as plain words.
    pub highlights: Vec<String>,
    /// How many minutes the page's text takes to read, if it is saved here.
    pub minutes: Option<usize>,
}

impl Page {
    /// Whether it has the tag, by its key, or one nested under it: among its tags, or in
    /// the user's note.
    pub fn has_tag(&self, key: &str) -> bool {
        let is = |name: &str| tags::is_under(&tags::key(name), key);
        self.tags.iter().any(|name| is(name))
            || tags::find(&self.words).iter().any(|tag| is(&tag.name))
    }

    /// The name of the server, for sorting and for the letter a card with no picture has.
    pub fn host(&self) -> String {
        page::host(&self.address).unwrap_or_default()
    }
}

/// One change to a link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Title(String),
    About(String),
    /// The tags on the line under the card: all of them, in order.
    Tags(Vec<String>),
    Words(String),
    /// The page's text, as markdown.
    Text(String),
    /// A passage of the page to mark, or one to mark no more.
    Highlight(String),
    Unhighlight(String),
    /// What the site said when it was asked: a title and a description where the link has
    /// none of its own yet, its picture, a path inside the notes folder, and its text if
    /// that is not saved yet.
    Answer {
        title: String,
        by: String,
        picture: Option<PathBuf>,
        text: Option<String>,
    },
}

/// Whether a link's page can be read here: one whose text is saved, or that may be asked
/// for it.
pub fn can_be_read(link: &SavedLink) -> bool {
    !link.cloud && (link.page.minutes.is_some() || article::may_be_read(&link.page.address).is_ok())
}

/// An address as it is read: without what every one begins with.
pub fn shown_address(address: &str) -> String {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    rest.strip_prefix("www.")
        .unwrap_or(rest)
        .trim_end_matches('/')
        .to_owned()
}

/// The letter that stands where a link has no picture.
pub fn first_letter(title: &str) -> String {
    title
        .chars()
        .find(|letter| letter.is_alphanumeric())
        .map(|letter| letter.to_uppercase().to_string())
        .unwrap_or_default()
}

/// The passage that is marked already and has all of what is selected in it.
pub fn marked_at<'a>(marks: &'a [Marked], selected: &Range<usize>) -> Option<&'a str> {
    marks
        .iter()
        .find(|(at, _)| at.start <= selected.start && selected.end <= at.end)
        .map(|(_, words)| words.as_str())
}

/// The changes that mark what is selected in `text`, or that take the mark off what has
/// one. Passages that meet become one.
pub fn marking(text: &str, marks: &[Marked], selected: Range<usize>) -> Vec<Change> {
    if let Some(words) = marked_at(marks, &selected) {
        return vec![Change::Unhighlight(words.to_owned())];
    }
    let mut changes = Vec::new();
    let mut whole = selected;
    for (at, words) in marks {
        if at.start < whole.end && whole.start < at.end {
            whole = whole.start.min(at.start)..whole.end.max(at.end);
            changes.push(Change::Unhighlight(words.clone()));
        }
    }
    match text.get(whole).filter(|words| !words.trim().is_empty()) {
        Some(words) => changes.push(Change::Highlight(words.to_owned())),
        None => changes.clear(),
    }
    changes
}

/// Where the parts of a link's file are, as byte ranges of its text.
struct Parts {
    /// The line of the heading, if there is one, without its line end.
    heading: Option<Range<usize>>,
    /// The line the card is on.
    card: Range<usize>,
    /// The line of tags.
    tags: Option<Range<usize>>,
    /// The user's note, without the blank lines round it. Empty and at the end of the
    /// text when there is none.
    words: Range<usize>,
}

/// The card on one line.
struct CardLine {
    /// The words of the link, or the description of its picture.
    title: String,
    address: String,
    /// The link's own title.
    by: String,
    /// The picture as it is written: `![Title](../assets/…)`.
    picture: Option<String>,
}

// ----- Reading ---------------------------------------------------------------------------

/// Reads the text of a file in the links folder, at `rel` inside the notes folder. `None`
/// if it is not a link. The text may have any line ends and a byte order mark.
pub fn read(contents: &str, rel: &Path) -> Option<Page> {
    let (whole, _) = text::decode(contents);
    let ends = ends(&whole);
    let text = &whole[..ends.body];
    let (parts, line) = parts(text)?;
    let card = clip::card(&line.address, &line.by)?;
    Some(Page {
        title: title_of(text, &parts, &line),
        address: line.address,
        is_video: card.is_video,
        detail: card.detail,
        about: card.about,
        tags: parts
            .tags
            .map(|at| tag_names(&text[at]).unwrap_or_default())
            .unwrap_or_default(),
        words: text[parts.words].to_owned(),
        saved: saved_in(text),
        highlights: ends
            .highlights
            .map(|at| {
                quotes(&whole[at])
                    .into_iter()
                    .map(|(_, words)| words)
                    .collect()
            })
            .unwrap_or_default(),
        minutes: ends
            .text
            .map(|at| whole[at].trim())
            .filter(|text| !text.is_empty())
            .map(article::minutes),
        picture: line
            .picture
            .and_then(|picture| links::images_shown(&picture, rel).into_iter().next()),
    })
}

/// Where in a link's file the text of its page is, if it is saved there.
pub fn page_text_at(contents: &str) -> Option<Range<usize>> {
    // The marks of an encoding are before all of it, and line ends take the room they do.
    let mark = contents.len() - contents.trim_start_matches('\u{feff}').len();
    let text = ends(&contents[mark..]).text?;
    Some(text.start + mark..text.end + mark)
}

/// The passages that are marked, and where in a link's file each of them is written down.
pub fn highlights_at(contents: &str) -> Vec<(Range<usize>, String)> {
    let mark = contents.len() - contents.trim_start_matches('\u{feff}').len();
    let Some(at) = ends(&contents[mark..]).highlights else {
        return Vec::new();
    };
    let from = at.start + mark;
    quotes(&contents[from..at.end + mark])
        .into_iter()
        .map(|(at, words)| (at.start + from..at.end + from, words))
        .collect()
}

/// The text of the page that is saved in a link's file, if it is.
pub fn page_text(contents: &str) -> Option<String> {
    let (whole, _) = text::decode(contents);
    let text = whole[ends(&whole).text?].trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// Where what comes after the user's note is.
struct Ends {
    /// Where the first of them begins, or the end of the file.
    body: usize,
    /// What is under each heading.
    highlights: Option<Range<usize>>,
    text: Option<Range<usize>>,
}

fn ends(text: &str) -> Ends {
    let start = passage::front_matter(text).map_or(0, |range| range.end);
    let (mut marked, mut page) = (None, None);
    let mut fence: Option<&str> = None;
    for line in lines_from(text, start) {
        let words = text[line.clone()].trim();
        match fence {
            Some(open) => {
                if words.starts_with(open) && words.trim_start_matches(&open[..1]).is_empty() {
                    fence = None;
                }
            }
            None if words.starts_with("```") || words.starts_with("~~~") => {
                let long = words.len() - words.trim_start_matches(&words[..1]).len();
                fence = Some(&words[..long]);
            }
            None if text[line.clone()].trim_end() == PAGE_TEXT => {
                page = Some(line);
                break;
            }
            None if text[line.clone()].trim_end() == HIGHLIGHTS => marked = Some(line),
            None => {}
        }
    }
    let last = page.as_ref().map_or(text.len(), |line| line.start);
    // Under a heading of the user's own with that name there can be anything, and then it
    // is part of their note.
    let marked = marked.filter(|line| {
        text[line.end..last]
            .lines()
            .all(|line| line.trim().is_empty() || line.starts_with('>'))
    });
    Ends {
        body: marked.as_ref().map_or(last, |line| line.start),
        highlights: marked.map(|line| line.end..last),
        text: page.map(|line| line.end..text.len()),
    }
}

/// Each quotation in `text`, and where it is, as plain words with a line for a paragraph.
fn quotes(text: &str) -> Vec<(Range<usize>, String)> {
    let mut found = Vec::new();
    let mut at: Option<Range<usize>> = None;
    for line in lines_from(text, 0).chain(std::iter::once(text.len()..text.len())) {
        if text[line.clone()].starts_with('>') {
            at = Some(at.map_or(line.start, |at| at.start)..line.end);
        } else if let Some(at) = at.take() {
            let mut words = String::new();
            for event in Parser::new(&text[at.clone()]) {
                match event {
                    Event::Text(said) | Event::Code(said) => words.push_str(&said),
                    Event::SoftBreak | Event::HardBreak => words.push(' '),
                    Event::End(TagEnd::Paragraph | TagEnd::Item | TagEnd::Heading(_)) => {
                        words.push('\n');
                    }
                    _ => {}
                }
            }
            let words = words.trim().to_owned();
            if !words.is_empty() {
                found.push((at, words));
            }
        }
    }
    found
}

/// A passage as it is compared: one line for each paragraph, with single spaces.
fn passage_lines(words: &str) -> Vec<String> {
    words
        .lines()
        .map(page::one_line)
        .filter(|line| !line.is_empty())
        .collect()
}

/// The heading counts, since it is what another app would change. It is read without its
/// marks, which cannot tell `C#` from a heading closed with one, so where the card says
/// the same thing the card's words are used.
fn title_of(text: &str, parts: &Parts, line: &CardLine) -> String {
    let plain = |heading: &str| note::title(heading).unwrap_or_default();
    let Some(heading) = parts.heading.clone() else {
        return line.title.clone();
    };
    let shown = plain(&text[heading]);
    if shown.is_empty() || shown == plain(&heading_for(&line.title)) {
        line.title.clone()
    } else {
        shown
    }
}

fn parts(text: &str) -> Option<(Parts, CardLine)> {
    let start = passage::front_matter(text).map_or(0, |range| range.end);
    let mut lines = lines_from(text, start)
        .filter(|line| !text[line.clone()].trim().is_empty())
        .peekable();
    let heading = lines.next_if(|line| text[line.clone()].starts_with("# "));
    let card = lines.next()?;
    let line = card_line(&text[card.clone()])?;
    // A line straight under the card would be the same paragraph.
    let below = &text[card.end..];
    if !below.is_empty() && !below[1..].split('\n').next()?.trim().is_empty() {
        return None;
    }
    let tags = lines.next_if(|line| {
        let after = text[line.end..].get(1..).unwrap_or_default();
        tag_names(&text[line.clone()]).is_some()
            && after
                .split('\n')
                .next()
                .is_none_or(|next| next.trim().is_empty())
    });
    let words = match lines.next() {
        Some(first) => first.start..text.trim_end().len().max(first.start),
        None => text.len()..text.len(),
    };
    Some((
        Parts {
            heading,
            card,
            tags,
            words,
        },
        line,
    ))
}

/// The lines of `text` from `start`, each without its line end.
fn lines_from(text: &str, start: usize) -> impl Iterator<Item = Range<usize>> + '_ {
    let mut at = start;
    text[start..].split_inclusive('\n').map(move |line| {
        let from = at;
        at += line.len();
        from..from + line.strip_suffix('\n').unwrap_or(line).len()
    })
}

/// The card on `line`, if that is a link with a picture or words in it and nothing more.
fn card_line(line: &str) -> Option<CardLine> {
    if line.starts_with([' ', '\t']) {
        return None;
    }
    let mut found: Option<CardLine> = None;
    let mut in_link = false;
    let mut in_picture = false;
    for (event, range) in Parser::new(line).into_offset_iter() {
        match event {
            Event::Start(Tag::Paragraph) | Event::End(TagEnd::Paragraph) => {}
            Event::Start(Tag::Link {
                dest_url, title, ..
            }) if found.is_none() => {
                in_link = true;
                found = Some(CardLine {
                    title: String::new(),
                    address: dest_url.into_string(),
                    by: title.into_string(),
                    picture: None,
                });
            }
            Event::End(TagEnd::Link) => in_link = false,
            Event::Start(Tag::Image { .. }) if in_link => {
                let card = found.as_mut()?;
                if card.picture.is_some() || !card.title.is_empty() {
                    return None;
                }
                card.picture = Some(line[range].to_owned());
                in_picture = true;
            }
            Event::End(TagEnd::Image) => in_picture = false,
            Event::Text(words) | Event::Code(words) if in_link => {
                let card = found.as_mut()?;
                // Words beside the picture are not part of a card.
                if card.picture.is_some() && !in_picture {
                    return None;
                }
                card.title.push_str(&words);
            }
            Event::Start(_) | Event::End(_) if in_link => {}
            Event::Text(words) if words.trim().is_empty() => {}
            _ => return None,
        }
    }
    let card = found?;
    clip::card(&card.address, &card.by)?;
    Some(card)
}

/// The tags on `line`, if it holds tags and nothing else.
fn tag_names(line: &str) -> Option<Vec<String>> {
    let names: Vec<String> = line
        .split_whitespace()
        .map(|word| {
            word.strip_prefix('#')
                .filter(|name| tags::is_name(name))
                .map(str::to_owned)
        })
        .collect::<Option<_>>()?;
    (!names.is_empty()).then_some(names)
}

fn saved_in(text: &str) -> Option<LocalTime> {
    let front = &text[passage::front_matter(text)?];
    let written = front.lines().find_map(|line| line.strip_prefix("saved:"))?;
    let written = written.trim().trim_matches(['"', '\'']);
    let (date, time) = written.split_once(['T', ' ']).unwrap_or((written, "00:00"));
    let date: Date = date.parse().ok()?;
    let mut time = time
        .trim()
        .split(':')
        .map(|part| part.get(..2)?.parse::<i8>().ok());
    let hour = time.next()??;
    let minute = time.next()??;
    ((0..24).contains(&hour) && (0..60).contains(&minute)).then_some(LocalTime {
        date,
        hour,
        minute,
    })
}

// ----- Writing ---------------------------------------------------------------------------

/// The text of a link's file with one thing changed and every other byte as it was. `None`
/// if the text is not a link.
pub fn changed(contents: &str, rel: &Path, change: &Change) -> Option<String> {
    let (mut text, format) = text::decode(contents);
    let whole_len = text.len();
    let ends = ends(&text);
    // What is after the user's note is left as it is by a change to what is before it.
    let mut after = text.split_off(ends.body);
    let (parts, line) = parts(&text)?;
    let under = |at: Option<Range<usize>>| at.map(|at| at.start - ends.body..at.end - ends.body);
    let (highlights, page_text) = (under(ends.highlights), under(ends.text));
    match change {
        Change::Title(title) => {
            let title = page::one_line(title);
            if title.is_empty() {
                return Some(contents.to_owned());
            }
            put_title(&mut text, &parts, line, &title);
        }
        Change::About(about) => {
            let card = clip::card(&line.address, &line.by)?;
            // A video's line says who made it, and has no room for anything else.
            if !card.is_video {
                let by = by_of(&card.detail, &page::one_line(about));
                let written = CardLine { by, ..line }.written();
                text.replace_range(parts.card, &written);
            }
        }
        Change::Tags(names) => {
            let line = written_tags(names);
            match (parts.tags, line.is_empty()) {
                (Some(at), false) => text.replace_range(at, &line),
                // The line goes, with the blank lines between it and what follows.
                (Some(at), true) => {
                    let end = parts.words.start;
                    let end = if parts.words.is_empty() {
                        text.len()
                    } else {
                        end
                    };
                    let from = if parts.words.is_empty() {
                        text[..at.start].trim_end().len()
                    } else {
                        at.start
                    };
                    let left = if parts.words.is_empty() { "\n" } else { "" };
                    text.replace_range(from..end, left);
                }
                (None, false) => {
                    let after = if text[parts.card.end..].is_empty() {
                        "\n"
                    } else {
                        ""
                    };
                    text.insert_str(parts.card.end, &format!("\n\n{line}{after}"));
                }
                (None, true) => {}
            }
        }
        Change::Words(words) => {
            let words = words.trim();
            if !parts.words.is_empty() {
                let mut at = parts.words;
                if words.is_empty() {
                    at.start = text[..at.start].trim_end().len();
                }
                text.replace_range(at, words);
            } else if !words.is_empty() {
                text.truncate(text.trim_end().len());
                text.push_str(&format!("\n\n{words}\n"));
            }
        }
        Change::Text(new) => put_page_text(&mut after, page_text, new),
        Change::Highlight(words) => {
            let lines = passage_lines(words);
            let had = highlights.as_ref().is_some_and(|at| {
                quotes(&after[at.clone()])
                    .iter()
                    .any(|(_, had)| passage_lines(had) == lines)
            });
            if !lines.is_empty() && !had {
                let lines: Vec<String> = lines.iter().map(|line| article::plainly(line)).collect();
                let quote = format!("> {}", lines.join("\n>\n> "));
                match highlights {
                    Some(at) => {
                        let end = at.start + after[at.clone()].trim_end().len();
                        after.insert_str(end, &format!("\n\n{quote}"));
                    }
                    None => {
                        let end = if after.is_empty() { "\n" } else { "\n\n" };
                        after.insert_str(0, &format!("{HIGHLIGHTS}\n\n{quote}{end}"));
                    }
                }
            }
        }
        Change::Unhighlight(words) => {
            let lines = passage_lines(words);
            if let Some(at) = highlights {
                let all = quotes(&after[at.clone()]);
                let gone = all.iter().position(|(_, had)| passage_lines(had) == lines);
                if let Some(gone) = gone {
                    if all.len() == 1 {
                        after.replace_range(0..at.end, "");
                    } else {
                        let from = at.start + all[gone].0.start;
                        let to = at.start + all[gone].0.end;
                        let next = to + after[to..].len() - after[to..].trim_start().len();
                        after.replace_range(from..next, "");
                    }
                }
            }
        }
        Change::Answer {
            title,
            by,
            picture,
            text: said,
        } => {
            if let Some(said) = said
                && page_text
                    .as_ref()
                    .is_none_or(|at| after[at.clone()].trim().is_empty())
            {
                put_page_text(&mut after, page_text, said);
            }
            let card = clip::card(&line.address, &line.by)?;
            let now = title_of(&text, &parts, &line);
            let mut next = line;
            let has_own = if card.is_video {
                !next.by.is_empty()
            } else {
                !card.about.is_empty()
            };
            let by = page::one_line(by);
            if !has_own && clip::card(&next.address, &by).is_some() {
                next.by = by;
            }
            if let Some(picture) = picture {
                next.picture = Some(images::markdown(rel, picture, ""));
            }
            let title = page::one_line(title);
            let title = if title.is_empty() || now != stand_in(&next.address) {
                now
            } else {
                title
            };
            put_title(&mut text, &parts, next, &title);
        }
    }
    if !after.trim().is_empty() && !text.ends_with("\n\n") {
        text.truncate(text.trim_end().len());
        text.push_str("\n\n");
    }
    text.push_str(&after);
    if text.ends_with("\n\n") && after.is_empty() && ends.body < whole_len {
        text.truncate(text.trim_end().len());
        text.push('\n');
    }
    Some(text::encode(&text, format))
}

/// Puts the page's text, which is last in the file, under its heading.
fn put_page_text(after: &mut String, at: Option<Range<usize>>, text: &str) {
    let text = text.trim();
    match at {
        Some(at) if text.is_empty() => {
            let heading = after[..at.start].rfind(PAGE_TEXT).unwrap_or(at.start);
            after.truncate(heading);
        }
        Some(at) => after.replace_range(at, &format!("\n\n{text}\n")),
        None if text.is_empty() => {}
        None => {
            if !after.is_empty() {
                after.truncate(after.trim_end().len());
                after.push_str("\n\n");
            }
            after.push_str(&format!("{PAGE_TEXT}\n\n{text}\n"));
        }
    }
}

/// The title a link has until its page has said another: the name of its server.
fn stand_in(address: &str) -> String {
    page::host(address).unwrap_or_else(|| address.to_owned())
}

/// Puts `title` in the heading, making one if there is none, and in the card, `line`.
fn put_title(text: &mut String, parts: &Parts, line: CardLine, title: &str) {
    let written = CardLine {
        title: title.to_owned(),
        ..line
    }
    .written();
    text.replace_range(parts.card.clone(), &written);
    // The heading is before the card, so its place has not moved.
    match parts.heading.clone() {
        Some(at) => text.replace_range(at, &heading_for(title)),
        None => text.insert_str(parts.card.start, &format!("{}\n\n", heading_for(title))),
    }
}

fn heading_for(title: &str) -> String {
    let mut heading = format!("# {}", images::plainly(title));
    // A word in a page's title that begins with a hash is not a tag of the user's.
    for tag in tags::find(&heading).into_iter().rev() {
        heading.insert(tag.range.start, '\\');
    }
    heading
}

fn written_tags(names: &[String]) -> String {
    let mut line = String::new();
    for name in names.iter().filter(|name| tags::is_name(name)) {
        if !line.is_empty() {
            line.push(' ');
        }
        line.push('#');
        line.push_str(name);
    }
    line
}

pub(crate) fn by_of(host: &str, about: &str) -> String {
    if about.is_empty() {
        host.to_owned()
    } else {
        format!("{host}{BETWEEN}{about}")
    }
}

impl CardLine {
    fn written(&self) -> String {
        let words = match &self.picture {
            Some(picture) => {
                images::described(picture, &self.title).unwrap_or_else(|| picture.clone())
            }
            None => images::plainly(&self.title),
        };
        format!(
            "[{words}]({}{})",
            destination(&self.address),
            clip::titled(&self.by)
        )
    }
}

/// An address as markdown has it. One that markdown would end early is put in angle
/// brackets.
pub(crate) fn destination(address: &str) -> String {
    let mut open = 0i32;
    let paired = address.chars().all(|c| {
        open += i32::from(c == '(') - i32::from(c == ')');
        open >= 0
    }) && open == 0;
    let angled = !paired || address.contains(|c: char| c.is_whitespace() || matches!(c, '<' | '>'));
    let mut written = String::with_capacity(address.len() + 2);
    for (at, c) in address.char_indices() {
        let marks =
            matches!(c, '\\' | '<' | '>') || (c == '&' && page::entity(&address[at..]).is_some());
        if marks {
            written.push('\\');
        }
        written.push(c);
    }
    if angled {
        format!("<{written}>")
    } else {
        written
    }
}

// ----- Addresses -------------------------------------------------------------------------

/// The address the user gave, if it is one that can be kept: on the web, with a server.
/// `example.com/page`, as it is often copied and typed, is taken as `https`.
pub fn address(typed: &str) -> Result<String> {
    let typed = typed.trim();
    let refuse = |detail: &str| Error::Fetch {
        address: typed.to_owned(),
        detail: detail.to_owned(),
    };
    let whole = if typed.contains("://") || typed.is_empty() {
        typed.to_owned()
    } else {
        let host = typed.split(['/', '?', '#']).next().unwrap_or_default();
        let name = host.split(':').next().unwrap_or_default();
        if !name.contains('.') || name.starts_with('.') || name.ends_with('.') || name.contains('@')
        {
            return Err(refuse(lang::links::it_is_not_a_web_address()));
        }
        format!("https://{typed}")
    };
    let whole = crate::fetch::address(&whole)?;
    if whole.contains(char::is_control) || page::host(&whole).is_none() {
        return Err(refuse(lang::links::it_is_not_a_web_address()));
    }
    Ok(whole)
}

/// The address in what was typed, and the rest of the words, which are the user's note. An
/// address written whole is taken wherever it is; one without its `https://` only when it
/// is what the text begins with.
pub fn from_words(typed: &str) -> Option<(String, String)> {
    let mut words = typed
        .split_whitespace()
        .map(|word| word.trim_matches(['<', '>']));
    let word = words
        .clone()
        .find(|word| word.starts_with("https://") || word.starts_with("http://"))
        .or_else(|| words.next())?;
    let found = address(word).ok()?;
    let (before, after) = typed.split_once(word)?;
    let before = before.trim_end_matches('<').trim();
    let after = after.trim_start_matches('>').trim();
    let between = match (before.is_empty() || after.is_empty(), typed.contains('\n')) {
        (true, _) => "",
        (false, true) => "\n",
        (false, false) => " ",
    };
    Some((found, format!("{before}{between}{after}")))
}

/// What is the same for two addresses of one page: without `http` or `https`, `www.`, a
/// `/` at the end, and a place in the page after `#`. An app that keeps where it is after
/// `#/` has a page for each, so that stays.
pub fn key(address: &str) -> String {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let rest = match rest.split_once('#') {
        Some((before, after)) if !after.starts_with(['/', '!']) => before,
        _ => rest,
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = rest[..end].to_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    format!("{host}{}", rest[end..].trim_end_matches('/'))
}

// ----- The page --------------------------------------------------------------------------

/// Which links are shown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Place {
    #[default]
    All,
    /// Those in no collection: their files are in the links folder itself.
    Unsorted,
    /// A collection, as a path inside the notes folder, with the ones inside it.
    Collection(PathBuf),
    /// Those with a tag, by its key, or with one nested under it.
    Tag(String),
    /// Those whose pages have gone, which [`crate::reach`] knows and not the link.
    Dead,
}

impl Place {
    /// Whether a link is one of them. `folder` is the links folder.
    pub fn holds(&self, link: &SavedLink, folder: &Path) -> bool {
        match self {
            Place::All | Place::Dead => true,
            Place::Unsorted => link.folder() == folder,
            Place::Collection(collection) => link.rel.starts_with(collection),
            Place::Tag(key) => link.page.has_tag(key),
        }
    }
}

/// What the links are in order of, in the order the menu shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SortBy {
    /// When they were saved, the last one first.
    #[default]
    Saved,
    Title,
    /// The name of the server, and the last one saved first in each.
    Site,
}

impl SortBy {
    pub const ALL: [SortBy; 3] = [SortBy::Saved, SortBy::Title, SortBy::Site];

    /// How it is written in the settings file.
    pub fn id(self) -> &'static str {
        match self {
            SortBy::Saved => "saved",
            SortBy::Title => "title",
            SortBy::Site => "site",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SortBy::Saved => lang::links::date_saved(),
            SortBy::Title => lang::common::title(),
            SortBy::Site => lang::links::site(),
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|by| by.id() == id)
    }

    /// The two directions of this order, as the menu names them, the usual one first.
    pub fn directions(self) -> [&'static str; 2] {
        match self {
            SortBy::Saved => [lang::common::newest_first(), lang::common::oldest_first()],
            SortBy::Title | SortBy::Site => [lang::common::a_to_z(), lang::common::z_to_a()],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Order {
    pub by: SortBy,
    pub reversed: bool,
}

/// The links in `place` that `typed` finds, in this order, as places in `links`, which come
/// with the last one saved first. `folder` is the links folder. A link is found by what its
/// card says, or when `in_its_text` says the page's own text has it ([`in_text`]).
pub fn listed(
    links: &[SavedLink],
    folder: &Path,
    place: &Place,
    order: Order,
    typed: &str,
    in_its_text: impl Fn(&SavedLink) -> bool,
) -> Vec<usize> {
    let words = words_of(typed);
    let mut listed: Vec<usize> = links
        .iter()
        .enumerate()
        .filter(|(_, link)| {
            place.holds(link, folder) && (finds(&words, &link.page, "") || in_its_text(link))
        })
        .map(|(at, _)| at)
        .collect();
    match order.by {
        SortBy::Saved => {}
        SortBy::Title => {
            listed.sort_by_cached_key(|at| library::title_key(&links[*at].page.title));
        }
        SortBy::Site => listed.sort_by_cached_key(|at| {
            let host = links[*at].page.host().to_lowercase();
            host.strip_prefix("www.").map(str::to_owned).unwrap_or(host)
        }),
    }
    if order.reversed {
        listed.reverse();
    }
    listed
}

fn words_of(typed: &str) -> Vec<String> {
    typed.split_whitespace().map(str::to_lowercase).collect()
}

/// Whether what is typed finds a link by the page's text that is saved in its file, whose
/// contents these are, and by the first line of it that says one of the words. `None` when
/// it does not, and when the card says it all without. This reads all of a page, so it is
/// not for the main thread.
pub fn in_text(page: &Page, contents: &str, typed: &str) -> Option<String> {
    let words = words_of(typed);
    if finds(&words, page, "") {
        return None;
    }
    let text = page_text(contents)?;
    if !finds(&words, page, &text.to_lowercase()) {
        return None;
    }
    let missing: Vec<&String> = words
        .iter()
        .filter(|word| !finds(std::slice::from_ref(*word), page, ""))
        .collect();
    let line = text.lines().map(note::plain_line).find(|line| {
        let line = line.to_lowercase();
        missing.iter().any(|word| line.contains(word.as_str()))
    })?;
    // A paragraph is one long line, so it is begun a little before the word.
    let lower = line.to_lowercase();
    let at = missing
        .iter()
        .filter_map(|word| lower.find(word.as_str()))
        .min()?;
    let begin = lower[..at].chars().count().saturating_sub(BEFORE);
    let begun: String = line.chars().skip(begin).take(SHOWN).collect();
    Some(match begin {
        0 => begun,
        // Not in the middle of a word.
        _ => format!(
            "…{}",
            begun
                .split_once(' ')
                .map_or(begun.as_str(), |(_, rest)| rest)
        ),
    })
}

/// How much of a page's line is shown where it was found, and how much of that is before
/// the word, in characters.
const SHOWN: usize = 200;
const BEFORE: usize = 40;

/// Whether every word is somewhere in what the link says, or in `text`, which is in lower
/// case. A word that begins with `#` is a tag, or one that a tag is nested in.
fn finds(words: &[String], page: &Page, text: &str) -> bool {
    if words.is_empty() {
        return true;
    }
    let said = [
        &page.title,
        &page.about,
        &page.detail,
        &page.address,
        &page.words,
    ]
    .map(|part| part.to_lowercase());
    let keys: Vec<String> = page.tags.iter().map(|tag| tags::key(tag)).collect();
    words.iter().all(|word| match word.strip_prefix('#') {
        Some(tag) => keys.iter().any(|key| key.starts_with(tag)),
        None => {
            said.iter().any(|part| part.contains(word.as_str()))
                || keys.iter().any(|key| key.contains(word.as_str()))
                || text.contains(word.as_str())
        }
    })
}

/// The link that is saved for this address already, if one is.
pub fn already<'a>(links: &'a [SavedLink], address: &str) -> Option<&'a SavedLink> {
    let wanted = key(address);
    links
        .iter()
        .find(|link| !link.cloud && key(&link.page.address) == wanted)
}

/// Makes a collection inside `parent`, which is the links folder or another collection, and
/// returns its path inside the notes folder. It is called "New Collection", to be named.
pub fn new_collection(root: &Path, parent: &Path) -> Result<PathBuf> {
    make_folder_of(root, parent)?;
    vault::create_folder_called(root, parent, "New Collection")
}

/// The same with the name it has been given. One that is taken is an error.
pub fn new_collection_named(root: &Path, parent: &Path, name: &str) -> Result<PathBuf> {
    make_folder_of(root, parent)?;
    vault::create_folder_named(root, parent, name)
}

/// The links folder is there once something is to go in it.
fn make_folder_of(root: &Path, parent: &Path) -> Result<()> {
    let dir = vault::resolve(root, parent)?;
    std::fs::create_dir_all(&dir).map_err(|error| Error::io(lang::doing::to_create(), &dir, error))
}

// ----- Files -----------------------------------------------------------------------------

/// A link to be made.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct New {
    pub address: String,
    /// Its title, if it is known: a browser says it, and so does a card in a note.
    pub title: String,
    /// The link's own title, as [`clip::Clip::by`] has it, if it is known.
    pub by: String,
    /// A picture that is in the notes folder already.
    pub picture: Option<PathBuf>,
    pub tags: Vec<String>,
    pub words: String,
}

impl New {
    fn text(&self, rel: &Path, when: LocalTime) -> String {
        let host = page::host(&self.address).unwrap_or_default();
        let title = Some(page::one_line(&self.title))
            .filter(|title| !title.is_empty())
            .unwrap_or_else(|| stand_in(&self.address));
        let by = page::one_line(&self.by);
        let by = if clip::card(&self.address, &by).is_some() {
            by
        } else {
            host
        };
        let card = CardLine {
            title: title.clone(),
            address: self.address.clone(),
            by,
            picture: self
                .picture
                .as_deref()
                .map(|picture| images::markdown(rel, picture, "")),
        };
        let mut text = format!(
            "---\nsaved: {}T{:02}:{:02}:00\n---\n{}\n\n{}\n",
            when.date,
            when.hour,
            when.minute,
            heading_for(&title),
            card.written()
        );
        for part in [written_tags(&self.tags), self.words.trim().to_owned()] {
            if !part.is_empty() {
                text.push_str(&format!("\n{part}\n"));
            }
        }
        text
    }
}

/// Makes a link's file in `folder`, a path inside the notes folder, and returns its path
/// there. The folder is made if it is not there. Nothing is asked of the site.
pub fn create(root: &Path, folder: &Path, new: &New, when: LocalTime) -> Result<PathBuf> {
    let address = address(&new.address)?;
    let new = New {
        address,
        ..new.clone()
    };
    let title = Some(page::one_line(&new.title))
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| stand_in(&new.address));
    let stem = note::file_stem(&title).unwrap_or_else(|| "Link".to_owned());
    let dir = vault::resolve(root, folder)?;
    std::fs::create_dir_all(&dir)
        .map_err(|error| Error::io(lang::doing::to_create(), &dir, error))?;
    let mut number = 1u32;
    loop {
        let name = match number {
            1 => format!("{stem}.md"),
            number => format!("{stem} {number}.md"),
        };
        let rel = folder.join(name);
        // It fails if the name is taken, so nothing is ever written over.
        if fs::create_atomic(
            &vault::resolve(root, &rel)?,
            new.text(&rel, when).as_bytes(),
        )? {
            return Ok(rel);
        }
        number += 1;
    }
}

/// Makes one change to the link at `rel`, and names the file for its title if that is what
/// changed. If something else writes the file meanwhile, the change is made again on what
/// is there. Returns where the file is, or `None` when it is no longer a link.
pub fn change(root: &Path, rel: &Path, change: &Change) -> Result<Option<PathBuf>> {
    let path = vault::resolve(root, rel)?;
    for _ in 0..TRIES {
        let contents = library::read_note(&path)?;
        let Some(next) = changed(&contents, rel, change) else {
            return Ok(None);
        };
        if next != contents
            && let Saved::Changed { .. } = vault::save_note(&path, &next, Some(&contents))?
        {
            continue;
        }
        let titles = matches!(change, Change::Title(_) | Change::Answer { .. });
        let renamed = match read(&next, rel) {
            Some(page) if titles => vault::rename_for_title(root, rel, &page.title)?,
            _ => None,
        };
        return Ok(Some(renamed.unwrap_or_else(|| rel.to_path_buf())));
    }
    Err(vault::changed_meanwhile(&path))
}

/// Puts what the site answered in the link at `rel`: its picture, which is saved first,
/// and its title and description where the link has none of its own.
pub fn fill(root: &Path, rel: &Path, clip: &Clip, date: Date) -> Result<Option<PathBuf>> {
    let path = vault::resolve(root, rel)?;
    if read(&library::read_note(&path)?, rel).is_none() {
        return Ok(None);
    }
    let picture = clip.save(root, date)?.map(|added| added.rel);
    change(
        root,
        rel,
        &Change::Answer {
            title: clip.title.clone(),
            by: clip.by.clone(),
            picture,
            text: clip.text.clone(),
        },
    )
}

/// A link's text with a tag renamed or removed, or `None` if it does not have it. Its line
/// of tags is a list and not running text, so a tag can be the only one on it and go, and
/// two that become one are written once. Everything else is as in a note.
pub fn retagged(
    contents: &str,
    rel: &Path,
    retag: &Retag,
) -> std::result::Result<Option<String>, NotExactly> {
    let whole = retag.apply(contents);
    let Some(page) = read(contents, rel) else {
        return whole;
    };
    let mut names: Vec<String> = Vec::new();
    for name in &page.tags {
        let now = match tags::is_under(&tags::key(name), &tags::key(retag.from())) {
            true => retag.named(name),
            false => Some(name.clone()),
        };
        let Some(now) = now else {
            continue;
        };
        if !names.iter().any(|had| tags::key(had) == tags::key(&now)) {
            names.push(now);
        }
    }
    // A line that has lost its only tag goes, which is not something to do to a note.
    let line_goes = names.is_empty() && !page.tags.is_empty();
    if !line_goes
        && let Ok(next) = &whole
        && next
            .as_deref()
            .is_none_or(|next| read(next, rel).is_some_and(|next| next.tags == names))
    {
        return whole;
    }
    // The line of tags by itself, and then the rest.
    let without = changed(contents, rel, &Change::Tags(Vec::new())).ok_or(NotExactly)?;
    let rest = retag.apply(&without)?.unwrap_or(without);
    changed(&rest, rel, &Change::Tags(names))
        .map(Some)
        .ok_or(NotExactly)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    const REL: &str = "Links/Design/Practical Typography.md";
    const WHOLE: &str = "---\nsaved: 2026-12-25T14:32:00\n---\n# Practical Typography\n\n[![Practical Typography](../../assets/2026/12/Practical%20Typography.jpg)](https://practicaltypography.com \"practicaltypography.com \u{b7} A book on setting text well\")\n\n#type #reference\n\nRead the chapter on line length again.\n\n- one\n- two\n";

    fn rel() -> &'static Path {
        Path::new(REL)
    }

    fn when() -> LocalTime {
        LocalTime {
            date: "2026-12-25".parse().unwrap(),
            hour: 14,
            minute: 32,
        }
    }

    fn after(text: &str, change: Change) -> (String, Page) {
        let next = changed(text, rel(), &change).expect("a link");
        let page = read(&next, rel()).unwrap_or_else(|| panic!("no longer a link: {next}"));
        (next, page)
    }

    fn new(address: &str) -> New {
        New {
            address: address.to_owned(),
            ..New::default()
        }
    }

    #[test]
    fn an_address_is_found_in_what_was_typed() {
        let found = |typed: &str| from_words(typed);
        let is = |address: &str, words: &str| Some((address.to_owned(), words.to_owned()));
        assert_eq!(found("example.com"), is("https://example.com", ""));
        assert_eq!(
            found("https://example.com/a\nRead this again"),
            is("https://example.com/a", "Read this again")
        );
        assert_eq!(
            found("From Sam: <https://example.com/a> for the shop"),
            is("https://example.com/a", "From Sam: for the shop")
        );
        assert_eq!(
            found("One\nhttp://example.com\nTwo"),
            is("http://example.com", "One\nTwo")
        );
        // A name in a sentence is not an address that was given.
        for typed in ["", "  ", "Call Sam", "See example.com", "e.g. this"] {
            assert_eq!(found(typed), None, "{typed}");
        }
    }

    #[test]
    fn a_tag_is_changed_on_its_line_and_in_the_note() {
        let removed = |text: &str, from: &str| {
            retagged(text, rel(), &Retag::remove(from).unwrap()).expect("exactly")
        };
        let renamed = |text: &str, from: &str, to: &str| {
            retagged(text, rel(), &Retag::rename(from, to).unwrap()).expect("exactly")
        };
        let one = WHOLE.replace("#type #reference", "#type");
        // The only tag on the line goes, and the line with it.
        assert_eq!(
            removed(&one, "type"),
            Some(WHOLE.replace("#type #reference\n\n", ""))
        );
        assert_eq!(
            removed(WHOLE, "type"),
            Some(WHOLE.replace("#type #reference", "#reference"))
        );
        assert_eq!(removed(WHOLE, "other"), None);
        // Under itself, it is changed once and not twice.
        assert_eq!(
            renamed(WHOLE, "type", "type/web"),
            Some(WHOLE.replace("#type", "#type/web"))
        );
        // Two that become one are written once, and the note's own is changed too.
        let both = WHOLE.replace("length again.", "length again #type.");
        assert_eq!(
            renamed(&both, "type", "Reference"),
            Some(
                both.replace("#type #reference", "#Reference")
                    .replace("again #type.", "again #Reference.")
            )
        );
        // A page's own words are not the user's tags.
        let page = read(&both, rel()).unwrap();
        assert!(page.has_tag("type") && !page.has_tag("typ"));
    }

    #[test]
    fn every_field_is_read() {
        let page = read(WHOLE, rel()).unwrap();
        assert_eq!(page.title, "Practical Typography");
        assert_eq!(page.address, "https://practicaltypography.com");
        assert_eq!(page.detail, "practicaltypography.com");
        assert_eq!(page.about, "A book on setting text well");
        assert_eq!(page.tags, ["type", "reference"]);
        assert_eq!(
            page.words,
            "Read the chapter on line length again.\n\n- one\n- two"
        );
        assert_eq!(page.saved, Some(when()));
        assert_eq!(
            page.picture,
            Some(PathBuf::from("assets/2026/12/Practical Typography.jpg"))
        );
        assert!(!page.is_video);
    }

    #[test]
    fn a_note_in_the_folder_is_not_a_link() {
        for note in [
            "",
            "# Links to look at\n\nSome of these are old.\n",
            // An ordinary link has no title that names its server.
            "# Rust\n\n[Rust](https://rust-lang.org)\n",
            "Text first.\n\n[Example](https://example.com \"example.com\")\n",
            "See [Example](https://example.com \"example.com\") for more.\n",
            // Text straight under the card is the same paragraph.
            "[Example](https://example.com \"example.com\")\nand more\n",
            "## Deeper\n\n[Example](https://example.com \"example.com\")\n",
            "[One](https://example.com \"example.com\") [Two](https://example.com \"example.com\")\n",
            "- [Example](https://example.com \"example.com\")\n",
        ] {
            assert_eq!(read(note, rel()), None, "{note:?}");
            assert_eq!(changed(note, rel(), &Change::Words("x".into())), None);
        }
    }

    #[test]
    fn the_least_a_link_can_be() {
        let page = read("[Example](https://example.com \"example.com\")", rel()).unwrap();
        assert_eq!(page.title, "Example");
        assert_eq!((page.saved, page.picture), (None, None));
        assert!(page.tags.is_empty() && page.words.is_empty() && page.about.is_empty());
    }

    #[test]
    fn each_change_leaves_the_rest_alone() {
        let (text, page) = after(WHOLE, Change::Title("On type".into()));
        assert_eq!(page.title, "On type");
        assert_eq!(
            text,
            WHOLE
                .replace("# Practical Typography", "# On type")
                .replace("![Practical Typography]", "![On type]")
        );

        let (text, page) = after(WHOLE, Change::About("Set \"well\"\nand \\ read".into()));
        assert_eq!(page.about, "Set \"well\" and \\ read");
        assert_eq!(text.lines().count(), WHOLE.lines().count());

        let (text, page) = after(WHOLE, Change::About(String::new()));
        assert_eq!(page.about, "");
        assert!(text.contains("\"practicaltypography.com\")"));

        let (text, _) = after(
            WHOLE,
            Change::Tags(vec!["type".into(), "not one".into(), "a/b".into()]),
        );
        assert_eq!(text, WHOLE.replace("#type #reference", "#type #a/b"));

        let (text, page) = after(WHOLE, Change::Words("  Short.\n".into()));
        assert_eq!(page.words, "Short.");
        assert!(text.ends_with("#type #reference\n\nShort.\n"));
    }

    #[test]
    fn tags_and_words_are_taken_away_and_put_back() {
        let (text, page) = after(WHOLE, Change::Tags(Vec::new()));
        assert_eq!(text, WHOLE.replace("#type #reference\n\n", ""));
        assert!(page.tags.is_empty());
        let (text, _) = after(&text, Change::Tags(vec!["type".into(), "reference".into()]));
        assert_eq!(text, WHOLE);

        let bare = "[Example](https://example.com \"example.com\")";
        let (text, _) = after(bare, Change::Tags(vec!["x".into()]));
        assert_eq!(text, format!("{bare}\n\n#x\n"));
        let (text, _) = after(&text, Change::Words("Why".into()));
        assert_eq!(text, format!("{bare}\n\n#x\n\nWhy\n"));
        let (text, page) = after(&text, Change::Words(" ".into()));
        assert_eq!(page.words, "");
        assert_eq!(text, format!("{bare}\n\n#x\n"));
        let (text, _) = after(&text, Change::Tags(Vec::new()));
        assert_eq!(text, format!("{bare}\n"));
    }

    #[test]
    fn line_ends_a_mark_and_other_front_matter_are_kept() {
        let whole = format!(
            "\u{feff}{}",
            WHOLE
                .replace("saved:", "rating: 5 # mine\nsaved:")
                .replace('\n', "\r\n")
        );
        let (text, page) = after(&whole, Change::Title("On type".into()));
        assert_eq!(page.saved, Some(when()));
        assert!(text.starts_with("\u{feff}---\r\nrating: 5 # mine\r\n"));
        assert_eq!(text.matches('\n').count(), text.matches("\r\n").count());
        let (back, _) = after(&text, Change::Title("Practical Typography".into()));
        assert_eq!(back, whole);
    }

    #[test]
    fn a_title_of_any_kind_comes_back_as_it_was() {
        for title in [
            "C#",
            "The #rust tag, and *stars* and `code`",
            "[Solved] a_b __init__.py <T> ~x~",
            "Back\\slash \"quoted\" & &amp; done",
            "1. First ![not](an image)",
            "\u{65e5}\u{672c}\u{8a9e} \u{1f600}",
            "- [ ] a box",
        ] {
            let (text, page) = after(WHOLE, Change::Title(title.into()));
            assert_eq!(page.title, title, "{text}");
            assert_eq!(tags::of_note(&text), ["type", "reference"], "{title}");
            let made = New {
                title: title.into(),
                ..new("https://example.com/a")
            }
            .text(rel(), when());
            assert_eq!(read(&made, rel()).expect(&made).title, title, "{made}");
        }
    }

    #[test]
    fn a_heading_changed_somewhere_else_is_the_title() {
        let text = WHOLE.replace("# Practical Typography", "# My *own* name");
        assert_eq!(read(&text, rel()).unwrap().title, "My own name");
    }

    #[test]
    fn any_address_that_is_kept_is_read_back() {
        for typed in [
            "https://en.wikipedia.org/wiki/Rust_(programming_language)",
            "https://example.com/a)b(c",
            "https://example.com/?a=1&copy;=2&b=<x>",
            "https://example.com/back\\slash*_x_",
            "http://localhost:8080/admin",
            "http://192.168.1.10/",
            "https://example.com/reset?token=abc",
            "https://EXAMPLE.com/Case",
        ] {
            let made = new(&address(typed).unwrap()).text(rel(), when());
            let page = read(&made, rel()).unwrap_or_else(|| panic!("not read back: {made}"));
            assert_eq!(page.address, typed, "{made}");
        }
    }

    #[test]
    fn which_addresses_are_taken() {
        assert_eq!(address(" example.com/a ").unwrap(), "https://example.com/a");
        assert_eq!(address("gpui.rs").unwrap(), "https://gpui.rs");
        for refused in [
            "",
            "words",
            "two words.com",
            "ftp://example.com",
            "javascript:alert(1)",
            "mailto:sam@example.com",
            "sam@example.com",
            "https://",
            "https://good.com@bad.com/",
            "file:///etc/passwd",
            ".hidden",
        ] {
            assert!(address(refused).is_err(), "{refused:?}");
        }
    }

    #[test]
    fn two_addresses_of_one_page_have_one_key() {
        let one = key("https://www.Example.com/Page/");
        for same in ["http://example.com/Page", "https://example.com/Page#part"] {
            assert_eq!(key(same), one, "{same}");
        }
        for other in ["https://example.com/page", "https://example.com/Page?x=1"] {
            assert_ne!(key(other), one, "{other}");
        }
        assert_ne!(key("https://a.com/#/one"), key("https://a.com/#/two"));
    }

    #[test]
    fn an_answer_fills_what_is_missing_and_no_more() {
        let answer = || Change::Answer {
            title: "Example Domain".into(),
            by: "example.com \u{b7} For examples".into(),
            picture: Some(PathBuf::from("assets/2026/12/Example.jpg")),
            text: None,
        };
        let made = new("https://example.com/a").text(rel(), when());
        assert_eq!(read(&made, rel()).unwrap().title, "example.com");
        let (text, page) = after(&made, answer());
        assert_eq!(page.title, "Example Domain");
        assert_eq!(page.about, "For examples");
        assert_eq!(
            page.picture,
            Some(PathBuf::from("assets/2026/12/Example.jpg"))
        );

        let (text, _) = after(&text, Change::Title("Mine".into()));
        let (text, _) = after(&text, Change::About("My words".into()));
        let (_, page) = after(&text, answer());
        assert_eq!(
            (page.title.as_str(), page.about.as_str()),
            ("Mine", "My words")
        );
    }

    #[test]
    fn a_pages_text_and_what_is_marked_are_kept_apart_from_the_note() {
        let rel = Path::new(REL);
        let make = |text: &str, change: Change| changed(text, rel, &change).unwrap();
        let words = read(WHOLE, rel).unwrap().words;
        let page = "Said here.\n\n## Highlights\n\n> Not one\n\n## Page text\n\nMore.";
        let with = make(WHOLE, Change::Text(page.into()));
        assert_eq!(with, format!("{WHOLE}\n## Page text\n\n{page}\n"));
        assert_eq!(page_text(&with).as_deref(), Some(page));
        let said = read(&with, rel).unwrap();
        assert_eq!(
            (said.words.as_str(), said.minutes),
            (words.as_str(), Some(1))
        );
        assert!(said.highlights.is_empty());

        // Two passages, one of them of two paragraphs and full of marks.
        let odd = "1. A *line* of #type\n\n  between 45  and 90 ";
        let one = make(&with, Change::Highlight("One".into()));
        let two = make(&one, Change::Highlight(odd.into()));
        assert_eq!(
            two,
            format!(
                "{WHOLE}\n## Highlights\n\n> One\n\n> 1\\. A \\*line\\* of \\#type\n>\n> between 45 \
                 and 90\n\n## Page text\n\n{page}\n"
            )
        );
        let said = read(&two, rel).unwrap();
        assert_eq!(
            said.highlights,
            ["One", "1. A *line* of #type\nbetween 45 and 90"]
        );
        assert_eq!(said.words, words);
        // One that is marked already is not marked twice, and each can go.
        assert_eq!(make(&two, Change::Highlight("One".into())), two);
        assert_eq!(
            make(&two, Change::Unhighlight(said.highlights[1].clone())),
            one
        );
        assert_eq!(make(&one, Change::Unhighlight("One".into())), with);

        // The other fields change as if none of it were there.
        for change in [
            Change::Words("New.".into()),
            Change::Words(String::new()),
            Change::Tags(Vec::new()),
            Change::Tags(vec!["a".into()]),
            Change::Title("Another".into()),
        ] {
            let alone = make(WHOLE, change.clone());
            let after = two.strip_prefix(WHOLE).unwrap();
            assert_eq!(
                make(&two, change),
                format!("{}\n\n{}", alone.trim_end(), &after[1..])
            );
        }
        // The text is replaced, and goes, and what is marked stays.
        let next = make(&one, Change::Text("Later.".into()));
        assert_eq!(page_text(&next).as_deref(), Some("Later."));
        assert_eq!(read(&next, rel).unwrap().highlights, ["One"]);
        assert_eq!(make(&with, Change::Text(String::new())), WHOLE);
        let only = make(WHOLE, Change::Highlight("One".into()));
        assert_eq!(only, format!("{WHOLE}\n## Highlights\n\n> One\n"));
        assert_eq!(make(&only, Change::Unhighlight("One".into())), WHOLE);
        // Line ends are kept.
        let windows = two.replace('\n', "\r\n");
        assert_eq!(read(&windows, rel).unwrap().highlights.len(), 2);
        assert!(
            !make(&windows, Change::Highlight("Three".into()))
                .replace("\r\n", "")
                .contains('\n')
        );
    }

    #[test]
    fn a_heading_of_the_users_own_is_theirs() {
        let rel = Path::new(REL);
        let own = format!("{WHOLE}\n## Highlights\n\nThe best bits:\n\n> One\n");
        let said = read(&own, rel).unwrap();
        assert!(said.highlights.is_empty());
        assert!(said.words.ends_with("The best bits:\n\n> One"));
        let code = format!("{WHOLE}\n```\n## Page text\n```\n");
        assert_eq!(page_text(&code), None);
    }

    #[test]
    fn an_answer_brings_the_text_once() {
        let rel = Path::new(REL);
        let answer = |text: &str| Change::Answer {
            title: String::new(),
            by: String::new(),
            picture: None,
            text: Some(text.into()),
        };
        let first = changed(WHOLE, rel, &answer("First.")).unwrap();
        assert_eq!(page_text(&first).as_deref(), Some("First."));
        assert_eq!(changed(&first, rel, &answer("Second.")).unwrap(), first);
    }

    #[test]
    fn a_video_keeps_who_made_it() {
        let made = New {
            title: "Me at the zoo".into(),
            by: "jawed".into(),
            ..new("https://youtu.be/jNQXAC9IVRw")
        }
        .text(rel(), when());
        let (_, page) = after(&made, Change::About("something else".into()));
        assert!(page.is_video);
        assert_eq!(page.detail, "YouTube \u{b7} jawed");
        assert_eq!(page.about, "");
    }

    #[test]
    fn files_are_made_changed_and_named_for_their_title() -> Result<()> {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let folder = Path::new("Links/Design");
        let first = create(root, folder, &new("example.com/a"), when())?;
        let second = create(root, folder, &new("example.com/b"), when())?;
        assert_eq!(first, Path::new("Links/Design/example.com.md"));
        assert_eq!(second, Path::new("Links/Design/example.com 2.md"));

        let named = change(root, &first, &Change::Title("What: a/title?".into()))?.unwrap();
        assert_eq!(named, Path::new("Links/Design/What atitle?.md"));
        assert!(!root.join(&first).exists());
        let page = read(&library::read_note(&root.join(&named))?, &named).unwrap();
        assert_eq!(page.title, "What: a/title?");
        assert_eq!(page.address, "https://example.com/a");

        std::fs::write(root.join(&named), "# Now a note\n").unwrap();
        assert_eq!(change(root, &named, &Change::Title("x".into()))?, None);
        assert_eq!(library::read_note(&root.join(&named))?, "# Now a note\n");
        assert!(create(root, Path::new("../out"), &new("example.com"), when()).is_err());
        Ok(())
    }

    fn saved(rel: &str, title: &str, address: &str, tags: &[&str], words: &str) -> SavedLink {
        SavedLink {
            path: PathBuf::from("/notes").join(rel),
            rel: PathBuf::from(rel),
            page: Page {
                title: title.into(),
                address: address.into(),
                tags: tags.iter().map(|tag| (*tag).to_owned()).collect(),
                words: words.into(),
                ..Page::default()
            },
            modified: std::time::UNIX_EPOCH,
            created: None,
            cloud: false,
        }
    }

    #[test]
    fn links_are_listed_by_place_order_and_what_is_typed() {
        let folder = Path::new("Links");
        let links = [
            saved(
                "Links/B.md",
                "Week 10",
                "https://www.zed.dev",
                &["Code/rust"],
                "an \u{c9}clair",
            ),
            saved("Links/Design/A.md", "week 9", "https://alpha.com", &[], ""),
            saved(
                "Links/Design/Type/C.md",
                "Type",
                "https://mid.org/x",
                &["design"],
                "",
            ),
            saved(
                "Links/Designs/D.md",
                "Other",
                "https://alpha.com/2",
                &[],
                "",
            ),
        ];
        let list = |place: &Place, by, reversed, typed: &str| {
            listed(&links, folder, place, Order { by, reversed }, typed, |_| {
                false
            })
        };
        let design = Place::Collection("Links/Design".into());
        assert_eq!(list(&Place::All, SortBy::Saved, false, ""), [0, 1, 2, 3]);
        assert_eq!(list(&Place::All, SortBy::Saved, true, ""), [3, 2, 1, 0]);
        assert_eq!(list(&Place::Unsorted, SortBy::Saved, false, ""), [0]);
        assert_eq!(list(&design, SortBy::Saved, false, ""), [1, 2]);
        assert_eq!(list(&Place::All, SortBy::Title, false, ""), [3, 2, 1, 0]);
        assert_eq!(list(&Place::All, SortBy::Site, false, ""), [1, 3, 2, 0]);
        assert_eq!(list(&Place::All, SortBy::Saved, false, "WEEK zed"), [0]);
        assert_eq!(list(&Place::All, SortBy::Saved, false, "\u{e9}clair"), [0]);
        assert_eq!(list(&Place::All, SortBy::Saved, false, "#code"), [0]);
        assert_eq!(
            list(&Place::All, SortBy::Saved, false, "#rust"),
            [0usize; 0]
        );
        assert_eq!(list(&design, SortBy::Saved, false, "zed"), [0usize; 0]);
        assert_eq!(
            already(&links, "http://zed.dev/#top").map(|link| link.rel.as_path()),
            Some(Path::new("Links/B.md"))
        );
        assert!(already(&links, "https://zed.dev/other").is_none());
    }

    #[test]
    fn a_collection_is_made_with_the_links_folder_if_need_be() -> Result<()> {
        let dir = tempfile::tempdir().unwrap();
        let folder = Path::new("Links");
        let first = new_collection(dir.path(), folder)?;
        assert_eq!(first, Path::new("Links/New Collection"));
        assert_eq!(
            new_collection(dir.path(), folder)?,
            Path::new("Links/New Collection 2")
        );
        assert!(dir.path().join(first).is_dir());
        assert!(new_collection(dir.path(), Path::new("../x")).is_err());

        // With a name, one that is taken or cannot be one is refused.
        let named = |name: &str| new_collection_named(dir.path(), folder, name);
        assert_eq!(named(" Recipes ")?, Path::new("Links/Recipes"));
        for name in ["Recipes", "", "a/b", "[x]"] {
            assert!(named(name).is_err(), "{name}");
        }
        Ok(())
    }

    #[test]
    fn a_link_that_is_moved_still_shows_its_picture() -> Result<()> {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("assets")).unwrap();
        std::fs::write(root.join("assets/one.png"), b"x").unwrap();
        let picture = Some(PathBuf::from("assets/one.png"));
        let new = New {
            picture: picture.clone(),
            ..new("https://example.com")
        };
        let from = create(root, Path::new("Links"), &new, when())?;
        std::fs::create_dir_all(root.join("Links/A/B")).unwrap();
        let places = library::Places::default();
        let index = crate::index::Index::build(&library::scan(root, places)?);
        let to = vault::move_note(root, &from, Path::new("Links/A/B"))?.unwrap();
        let renames = links::Renames::new(index.names().clone(), vec![(from, to.clone())]);
        assert!(!renames.is_empty());
        links::rewrite_on_disk(root, index.linking(&renames), &renames, None);
        let page = read(&library::read_note(&root.join(&to))?, &to).unwrap();
        assert_eq!(page.picture, picture);
        assert_eq!(page.address, "https://example.com");

        // And when the collection it is in is moved.
        let index = crate::index::Index::build(&library::scan(root, places)?);
        let was = Path::new("Links/A/B");
        let now = vault::move_folder(root, was, Path::new("Links"))?.unwrap();
        let renames = links::Renames::folder(index.names().clone(), was, &now);
        assert!(!renames.is_empty(), "{:?}", index.linking(&renames));
        links::rewrite_on_disk(root, index.linking(&renames), &renames, None);
        let to = now.join(to.file_name().unwrap());
        let page = read(&library::read_note(&root.join(&to))?, &to).unwrap();
        assert_eq!(page.picture, picture);
        Ok(())
    }

    #[test]
    fn a_link_is_found_by_the_text_of_its_page_and_shows_where() {
        let page = Page {
            title: "Slate".to_owned(),
            address: "https://example.org/slate".to_owned(),
            tags: vec!["roof".to_owned()],
            ..Page::default()
        };
        let contents = "# [Slate](https://example.org/slate)\n\n## Page text\n\nA short start.\n\n\
            The quarry in the valley was worked for two hundred years, and its **Heather Blue** went to Paris.\n";
        let found = |typed| in_text(&page, contents, typed);
        let shown = found("heather").unwrap();
        assert!(
            shown.starts_with('…') && shown.contains("Heather Blue went"),
            "{shown}"
        );
        // Words can be on the card and in the text.
        assert!(found("slate PARIS").is_some());
        assert!(found("#roof paris").is_some());
        assert!(found("#wall paris").is_none());
        assert!(found("paris london").is_none());
        // What the card says already is not looked for in the text.
        assert!(found("slate").is_none());
        assert!(in_text(&page, "# Slate\n", "paris").is_none());
        // Where a letter is longer in lower case than it was, nothing is cut wrongly.
        let turkish = "x\n\n## Page text\n\nİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİ paris\n";
        assert!(in_text(&page, turkish, "paris").is_some());
    }

    #[test]
    fn a_mark_takes_in_those_it_meets_and_comes_off_whole() {
        let text = "One two three four five";
        let marks = [(4..13, "two three".to_owned())];
        let marked = |words: &str| Change::Highlight(words.to_owned());
        let gone = Change::Unhighlight("two three".to_owned());
        assert_eq!(marking(text, &marks, 19..23), [marked("five")]);
        assert_eq!(
            marking(text, &marks, 8..18),
            [gone.clone(), marked("two three four")]
        );
        assert_eq!(marking(text, &marks, 8..13), [gone]);
        assert_eq!(marking(text, &marks, 3..4), []);
    }

    #[test]
    fn an_address_is_shown_without_what_they_all_have() {
        assert_eq!(shown_address("https://www.zed.dev/"), "zed.dev");
        assert_eq!(shown_address("http://a.org/b?c=1"), "a.org/b?c=1");
    }

    #[test]
    fn the_text_of_a_page_is_found_in_its_file() {
        let whole = "\u{feff}# One\r\n\r\n[One](https://a.org \"a.org\")\r\n\r\n## Page text\r\n\r\nSaid.\r\n";
        let at = page_text_at(whole).unwrap_or_default();
        assert_eq!(whole[at].trim(), "Said.");
    }

    #[test]
    fn a_link_with_no_picture_has_a_letter() {
        assert_eq!(first_letter("“éclair”"), "É");
        assert_eq!(first_letter("…"), "");
    }
}

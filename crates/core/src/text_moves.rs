//! Text that goes from one note to another (the plan, section 3.7): the whole of a note
//! merged into another, and a passage moved to a note of its own. Links go on leading to
//! what they led to.
//!
//! Nothing is written here. What each file holds and is to hold is worked out from the
//! files, as a [`TextMove`], and [`filing`](crate::filing) writes it so that it can be taken
//! back.

use std::collections::HashSet;
use std::ops::Range;
use std::path::{Path, PathBuf};

use pulldown_cmark::{Event, LinkType, Parser, Tag};

use crate::filing::{Act, stem_of};
use crate::index::Index;
use crate::library::{self, Library};
use crate::links::{self, Names, Renames, fold};
use crate::passage::{self, Heading};
use crate::text::{self, Format};
use crate::{Error, Result, emoji, front_matter, lang, note, rank, table, tags, vault};

/// A piece of a text and what goes in its place.
type Edit = (Range<usize>, String);

// ----- What it comes to -----------------------------------------------------------------------

/// Text that goes from one note to another, as what each file holds and is to hold.
#[derive(Clone, Debug, PartialEq)]
pub struct TextMove {
    /// Whether the note the text was in goes, and is not one that is made for it.
    pub merges: bool,
    /// The note that goes or is made, then the one that takes the text or gives it, and
    /// after them those whose links follow.
    pub notes: Vec<PathBuf>,
    /// What each of `notes` holds, and is to hold. A note that is to be made holds nothing.
    pub edits: Vec<(String, String)>,
    /// The heading the text is under, in the note it was merged into.
    pub heading: String,
}

impl TextMove {
    /// What does it. `discard` makes the act that deletes the note at a path.
    pub fn acts(self, discard: impl FnOnce(PathBuf) -> Act) -> Vec<Act> {
        let merges = self.merges;
        let mut each = self.notes.into_iter().zip(self.edits);
        let (Some((other, (held, text))), Some((note, (was, now)))) = (each.next(), each.next())
        else {
            return Vec::new();
        };
        let written = Act::Rewrite {
            note,
            was,
            now,
            retag: None,
            moves_text: true,
        };
        // The text is in the one before it leaves the other: see `filing::in_order`.
        let mut acts = if merges {
            let mut goes = discard(other);
            if let Act::Discard { holds, .. } = &mut goes {
                *holds = Some(held);
            }
            vec![written, goes]
        } else {
            vec![Act::Create { note: other, text }, written]
        };
        acts.extend(each.map(|(note, (was, now))| Act::Rewrite {
            note,
            was,
            now,
            retag: None,
            moves_text: false,
        }));
        acts
    }
}

/// A note as its file has it, and as the editor would.
struct File {
    whole: String,
    text: String,
    format: Format,
}

impl File {
    fn read(root: &Path, rel: &Path) -> Result<Self> {
        let whole = vault::read_whole(root, rel)?;
        let (text, format) = text::decode(&whole);
        Ok(Self {
            whole,
            text,
            format,
        })
    }

    /// What it holds, and is to hold with `text` in it.
    fn with(self, text: &str) -> (String, String) {
        let now = text::encode(text, self.format);
        (self.whole, now)
    }
}

// ----- Links that follow ------------------------------------------------------------------------

/// Where text was and is, and with that where the links to it go.
struct Follow<'a> {
    from: &'a Path,
    to: &'a Path,
    before: &'a Names,
    after: Names,
    addresses: Renames,
    /// Whether what a link to `from` leads to has moved, by the heading it names, and if so
    /// the heading it is under now, if it is under one.
    place: &'a dyn Fn(Option<&str>) -> Option<Option<String>>,
}

impl Follow<'_> {
    /// What changes in the links of `text` that `wanted` picks out. The text was written in
    /// the note at `was`, and is in the one at `host`.
    fn edits(
        &self,
        text: &str,
        was: &Path,
        host: &Path,
        wanted: impl Fn(&Range<usize>) -> bool,
    ) -> Vec<Edit> {
        let mut edits: Vec<Edit> = links::address_edits(text, host, was, &self.addresses);
        for link in links::find(text) {
            let parts = link.parts(text);
            let pointed = match parts.target {
                "" => Some(was),
                target => self.before.resolve(was, target),
            };
            let Some(pointed) = pointed else {
                continue;
            };
            let moved = (pointed == self.from).then(|| (self.place)(parts.heading));
            let (note, heading) = match moved.flatten() {
                Some(heading) => (self.to, heading),
                None if parts.target.is_empty() && was == host => continue,
                None if self.after.resolve(host, parts.target) == Some(pointed)
                    && !parts.target.is_empty() =>
                {
                    continue;
                }
                None => (pointed, parts.heading.map(str::to_owned)),
            };
            let mut now = match parts.target {
                _ if note == host && heading.is_some() => String::new(),
                "" => self.after.target_for(host, note, false, false),
                target => {
                    let (folders, extension) = links::written_with(target, pointed);
                    self.after.target_for(host, note, folders, extension)
                }
            };
            if let Some(heading) = heading {
                now.push('#');
                now.push_str(&heading);
            }
            let range = link.target.start..link.heading.map_or(link.target.end, |at| at.end);
            if text[range.clone()] != now {
                edits.push((range, now));
            }
        }
        edits.retain(|(range, _)| wanted(range));
        edits
    }

    /// The other notes with a link that has to change, and what they are to hold.
    fn others(&self, root: &Path, index: &Index) -> (Vec<PathBuf>, Vec<(String, String)>) {
        let others = index.linking(&Renames::default()).into_iter();
        let others = others.filter(|rel| rel != self.from && rel != self.to);
        let follow = |rel: PathBuf| {
            let Ok(file) = File::read(root, &rel) else {
                // Writing it fails as reading it did, and that says which note it is.
                return Some((rel, (String::new(), String::new())));
            };
            let edits = self.edits(&file.text, &rel, &rel, |_| true);
            let now = (!edits.is_empty()).then(|| links::edited(&file.text, edits))?;
            Some((rel, file.with(&now)))
        };
        others.filter_map(follow).unzip()
    }
}

/// The heading a link can name, if it is one that a link can.
fn nameable(heading: &str) -> Option<String> {
    links::can_name(heading).then(|| heading.to_owned())
}

fn folded(headings: &[Heading]) -> HashSet<String> {
    headings.iter().map(|heading| fold(&heading.text)).collect()
}

// ----- Headings ---------------------------------------------------------------------------------

/// Puts a heading at another level.
fn put_at(text: &str, heading: &Heading, level: u8, edits: &mut Vec<Edit>) {
    if heading.level == level {
        return;
    }
    let range = heading.range.clone();
    let written = &text[range.clone()];
    let marks = "#".repeat(level.into());
    let mut lines = written.lines();
    let first = lines.next().unwrap_or_default();
    if note::heading_level(first).is_some() {
        let start = range.start + first.len() - first.trim_start().len();
        edits.push((start..start + usize::from(heading.level), marks));
        return;
    }
    // Written with a line of `=` or `-` under it, which has only the first two levels.
    let Some(under) = written.trim_end().rfind(['\n', ' ', '>']).map(|at| at + 1) else {
        return;
    };
    let line = range.start + under..range.start + written.trim_end().len();
    match level {
        1 => edits.push((line.clone(), "=".repeat(line.len()))),
        2 => edits.push((line.clone(), "-".repeat(line.len()))),
        // One of several lines cannot be written the other way.
        _ if lines.count() == 1 => {
            edits.push((range.start..range.start, marks + " "));
            edits.push((range.start + first.len()..range.end, String::new()));
        }
        _ => {}
    }
}

/// Moves headings down or up together, so that the highest of them is at `level`. None goes
/// past the sixth.
fn put_under(text: &str, headings: &[Heading], level: u8, edits: &mut Vec<Edit>) {
    let highest = headings.iter().map(|heading| heading.level).min();
    let Some(by) = highest.map(|highest| level as i8 - highest as i8) else {
        return;
    };
    for heading in headings {
        let to = (heading.level as i8 + by).clamp(1, 6);
        put_at(text, heading, to as u8, edits);
    }
}

// ----- Footnotes, and links by reference ----------------------------------------------------------

/// A name that is given in one place of a note and used in others: `[^1]` and its `[^1]: …`,
/// or `[text][site]` and its `[site]: https://…`.
struct Label {
    footnote: bool,
    name: String,
    /// Whether it is given here, and not used.
    gives: bool,
    /// All that is written there.
    whole: Range<usize>,
    /// Where another name goes. `alone` when nothing but the words of the link is written, so
    /// that the name goes after them in brackets of its own.
    at: Range<usize>,
    alone: bool,
}

fn labels(text: &str) -> Vec<Label> {
    if !text.contains("]:") {
        return Vec::new();
    }
    let events = Parser::new_ext(text, links::options()).into_offset_iter();
    let mut found = Vec::new();
    for (name, given) in events.reference_definitions().iter() {
        let written = &text[given.span.clone()];
        let (Some(open), Some(close)) = (written.find('['), written.find("]:")) else {
            continue;
        };
        found.push(Label {
            footnote: false,
            name: fold(name),
            gives: true,
            at: given.span.start + open + 1..given.span.start + close,
            whole: given.span.clone(),
            alone: false,
        });
    }
    for (event, whole) in events {
        let written = text[whole.clone()].trim_end();
        let whole = whole.start..whole.start + written.len();
        let (footnote, gives, name, at, alone) = match event {
            Event::FootnoteReference(name) => {
                let at = whole.start + 2..whole.end - 1;
                (true, false, name, at, false)
            }
            Event::Start(Tag::FootnoteDefinition(name)) => {
                let Some(open) = written.find("[^") else {
                    continue;
                };
                let start = whole.start + open + 2;
                let at = start..start + name.len();
                (true, true, name, at, false)
            }
            Event::Start(Tag::Link { link_type, id, .. } | Tag::Image { link_type, id, .. }) => {
                let end = whole.end;
                match link_type {
                    LinkType::Reference => {
                        let at = end.saturating_sub(1 + id.len())..end - 1;
                        (false, false, id, at, false)
                    }
                    // Its range is that of the words, and the empty brackets are after it.
                    LinkType::Collapsed if text[end..].starts_with("[]") => {
                        (false, false, id, end + 1..end + 1, false)
                    }
                    LinkType::Shortcut => (false, false, id, end..end, true),
                    _ => continue,
                }
            }
            _ => continue,
        };
        found.push(Label {
            footnote,
            name: fold(&name),
            gives,
            whole,
            at,
            alone,
        });
    }
    found
}

/// Gives another name to what `text` and the note it goes into both have a name for, since
/// the first in a note is the one that counts.
fn told_apart(text: &str, into: &str, edits: &mut Vec<Edit>) {
    let (own, there) = (labels(text), labels(into));
    let is_given = |labels: &[Label], footnote: bool, name: &str| {
        let is_it = |label: &Label| label.gives && label.footnote == footnote && label.name == name;
        labels.iter().any(is_it)
    };
    let mut named: Vec<(bool, String, String)> = Vec::new();
    for label in own.iter().filter(|label| label.gives) {
        let (footnote, name) = (label.footnote, &label.name);
        if !is_given(&there, footnote, name)
            || named
                .iter()
                .any(|(kind, was, _)| (*kind, was) == (footnote, name))
        {
            continue;
        }
        let free = |new: &String| {
            !is_given(&own, footnote, new)
                && !is_given(&there, footnote, new)
                && !named
                    .iter()
                    .any(|(kind, _, now)| (*kind, now) == (footnote, new))
        };
        // A number goes on from the others. A word is given one.
        let mut numbers = 2u32..;
        let new = match name.parse::<u32>() {
            Ok(_) => numbers.map(|number| number.to_string()).find(free),
            Err(_) => numbers.find_map(|number| Some(format!("{name}-{number}")).filter(&free)),
        };
        if let Some(new) = new {
            named.push((footnote, name.clone(), new));
        }
    }
    for label in own {
        let new = named
            .iter()
            .find(|(footnote, was, _)| *footnote == label.footnote && *was == label.name);
        if let Some((_, _, new)) = new {
            let new = if label.alone {
                format!("[{new}]")
            } else {
                new.clone()
            };
            edits.push((label.at, new));
        }
    }
}

// ----- Merging a note into another ------------------------------------------------------------------

/// What a note has in its front matter, which is not added to the note it is merged into:
/// each name with what it is given.
pub fn left_behind(text: &str) -> Vec<(String, String)> {
    let tags = tags::front_matter(text);
    let tags = (!tags.is_empty()).then(|| ("tags".to_owned(), tags.join(", ")));
    let fields = front_matter::fields(text).into_iter();
    let fields = fields.map(|field| {
        let shown = field.value.shown();
        let shown = shown.split_whitespace().collect::<Vec<_>>().join(" ");
        (field.name, shown)
    });
    tags.into_iter().chain(fields).collect()
}

/// The first few of those, and how many more there are.
pub fn first_of(left: &[(String, String)], most: usize) -> (&[(String, String)], usize) {
    // One more takes the room of saying that there is one.
    let shown = if left.len() > most + 1 {
        most
    } else {
        left.len()
    };
    (&left[..shown], left.len() - shown)
}

/// What the sheet says that merging does, once the note to add to has been chosen and before.
pub fn merge_words(into: Option<&str>) -> String {
    into.map_or_else(
        || lang::moving_text::its_text_goes_at_the_end().to_owned(),
        lang::moving_text::its_text_goes_at_the_end_of,
    )
}

/// What the sheet says that moving what is selected does.
pub fn new_note_words(daily: &str, from: &Path) -> String {
    let folder = folder_for(daily, from);
    let shown = if folder.as_os_str().is_empty() {
        lang::folders::notes_folder().to_owned()
    } else {
        format!("“{}”", folder.display().to_string().replace('/', " / "))
    };
    lang::moving_text::what_is_selected_goes_to(shown)
}

/// The name of the file of a note that is moved out of the one at `from`, if that is not its
/// title since there is a note called that.
pub fn other_name(library: &Library, daily: &str, from: &Path, title: &str) -> Option<String> {
    let folder = folder_for(daily, from);
    let stem = note::file_stem(title)?;
    let beside = library.notes.iter().map(|note| note.rel.as_path());
    let taken: Vec<String> = beside
        .filter(|rel| rel.parent() == Some(&folder))
        .map(|rel| stem_of(rel).to_lowercase())
        .collect();
    let is_free = |name: &String| !taken.contains(&name.to_lowercase());
    if is_free(&stem.to_string()) {
        return None;
    }
    (2..).map(|nth| format!("{stem} {nth}")).find(is_free)
}

/// A note that another can be merged into, by one of its names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offered {
    pub rel: PathBuf,
    pub name: String,
    /// Its title where that is not the name, or else the folder it is in.
    pub about: String,
}

/// The notes that the one at `note` can be merged into and that match what is typed, the best
/// match first. With nothing typed they are those that were changed last.
pub fn offered(
    library: &Library,
    templates: &str,
    note: &Path,
    typed: &str,
    most: usize,
) -> Vec<Offered> {
    let notes = library
        .notes
        .iter()
        .filter(|other| other.rel != note && !crate::template::is_template(templates, &other.rel));
    let mut names = Vec::new();
    for other in notes {
        names.push(((other, None), other.title.as_str()));
        if !typed.trim().is_empty() {
            let aliases = other.aliases.iter().map(String::as_str);
            names.extend(aliases.map(|alias| ((other, Some(alias)), alias)));
        }
    }
    let mut seen = HashSet::new();
    let ranked = rank::rank(typed, names, usize::MAX).into_iter();
    ranked
        .filter(|((other, _), _)| seen.insert(other.rel.as_path()))
        .take(most)
        .map(|((other, alias), _)| {
            let folder = other.rel.parent().unwrap_or(Path::new(""));
            let folder = folder.display().to_string().replace('/', " / ");
            let title = emoji::shown(&other.title).into_owned();
            Offered {
                rel: other.rel.clone(),
                about: alias.map_or(folder, |_| title.clone()),
                name: alias.map_or(title, |alias| emoji::shown(alias).into_owned()),
            }
        })
        .collect()
}

/// A note's text as it goes in another: under a heading that is its title, at the second
/// level, with its own headings under that. Its front matter is left out. `titled` says that
/// the first of its headings is the title.
fn as_section(
    text: &str,
    title: &str,
    titled: bool,
    headings: &[Heading],
    mut edits: Vec<Edit>,
) -> String {
    let start = passage::body_start(text);
    let rest = &headings[usize::from(titled)..];
    // They go down as far as it takes, and not up.
    let highest = rest.iter().map(|heading| heading.level).min();
    if highest.is_some_and(|highest| highest < 3) {
        put_under(text, rest, 3, &mut edits);
    }
    edits.push((0..start, String::new()));
    if titled {
        put_at(text, &headings[0], 2, &mut edits);
    } else {
        let line = text[start..].lines().next().unwrap_or_default();
        let after = &text[start + line.len()..];
        // A first line that is the title and nothing more becomes the heading.
        let alone = after.trim().is_empty() || after.starts_with("\n\n");
        let heading = if line == title && alone {
            "## ".to_owned()
        } else {
            format!("## {title}\n\n")
        };
        edits.push((start..start, heading));
    }
    links::edited(text, edits)
}

/// Puts the text of the note at `from` at the end of the one at `into`, under its title. The
/// note then goes, and its front matter with it.
pub fn merge(root: &Path, index: &Index, from: &Path, into: &Path) -> Result<TextMove> {
    let (goes, takes) = (File::read(root, from)?, File::read(root, into)?);
    let own = passage::headings(&goes.text);
    let title = note::title(&goes.text).unwrap_or_else(|| stem_of(from));
    let titled = own.first().is_some_and(|first| {
        passage::opens_with_title(&goes.text, &own)
            || first.range.start == passage::body_start(&goes.text)
                && fold(&first.text) == fold(&title)
    });
    let title = match own.first() {
        Some(first) if titled => first.text.clone(),
        _ => title,
    };
    let had = folded(&own[usize::from(titled)..]);
    let there = folded(&passage::headings(&takes.text));
    // A link names the first heading that says what it does, so one that the other note has
    // as well leads to the text as a whole.
    let place = |heading: Option<&str>| {
        let kept = heading.filter(|heading| {
            let heading = fold(heading);
            had.contains(&heading) && !there.contains(&heading)
        });
        Some(nameable(kept.unwrap_or(&title)))
    };
    let follow = Follow {
        from,
        to: into,
        before: index.names(),
        after: index.names().without(from),
        addresses: Renames::merged(index.names(), from, into),
        place: &place,
    };
    let start = passage::body_start(&goes.text);
    let mut edits = follow.edits(&goes.text, from, into, |at| at.start >= start);
    told_apart(&goes.text, &takes.text, &mut edits);
    let section = as_section(&goes.text, &title, titled, &own, edits);

    let edits = follow.edits(&takes.text, into, into, |_| true);
    let before = links::edited(&takes.text, edits);
    let now = passage::append(&before, &section).unwrap_or(before.clone());
    let is_there = |at: &Heading| at.range.start >= before.trim_end().len();
    if !passage::headings(&now).iter().any(is_there) {
        return Err(Error::Format {
            what: lang::common::the_note(),
            path: into.to_path_buf(),
            detail: lang::moving_text::it_ends_in_a_block_that().into(),
        });
    }
    let (notes, texts) = follow.others(root, index);
    Ok(TextMove {
        merges: true,
        notes: [from.to_path_buf(), into.to_path_buf()]
            .into_iter()
            .chain(notes)
            .collect(),
        edits: [(goes.whole, String::new()), takes.with(&now)]
            .into_iter()
            .chain(texts)
            .collect(),
        heading: title,
    })
}

// ----- Moving a passage to a note of its own --------------------------------------------------------

/// What moves of a selection, and the title that is offered for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passage {
    pub range: Range<usize>,
    /// The heading that the passage begins with, if it does.
    pub title: Option<String>,
    /// Whether it is whole lines, and not words in one.
    lines: bool,
}

/// What moves when `selection` is moved to a new note, or `None` when nothing can be.
///
/// More than one line is taken as whole lines, since the marks at the start of a line are not
/// shown in the inline style. What has no meaning in part, such as a table or a block of code,
/// goes whole. The note keeps its front matter and the line that is its title.
pub fn passage(text: &str, selection: Range<usize>) -> Option<Passage> {
    let start = selection.start.max(passage::body_start(text));
    let range = start..selection.end.min(text.len());
    let title = note::title_line(text).unwrap_or(0..0);
    // Without the title: what is after it, or else what is before.
    let without_title = |range: Range<usize>| {
        if range.start >= title.end || range.end <= title.start {
            range
        } else if trimmed(text, title.end..range.end).is_some() {
            title.end..range.end
        } else {
            range.start..title.start
        }
    };
    let several = text[trimmed(text, range.clone())?].contains('\n');
    let mut range = trimmed(text, without_title(range))?;
    let wholes = wholes(text);
    loop {
        let before = range.clone();
        let line = line_of(text, &range);
        if several || text[range.clone()].contains('\n') || range == trimmed(text, line.clone())? {
            range = line;
        }
        for (whole, is_open) in &wholes {
            let meet = whole.start < range.end && range.start < whole.end;
            let holds = whole.start <= range.start && range.end <= whole.end;
            let held = range.start <= whole.start && whole.end <= range.end;
            if meet && !held && !(holds && is_open(&text[range.clone()])) {
                range = range.start.min(whole.start)..range.end.max(whole.end);
            }
        }
        range = without_title(range);
        if range == before {
            break;
        }
    }
    let line = line_of(text, &range);
    let lines = trimmed(text, line.clone())? == trimmed(text, range.clone())?;
    let range = if lines { line } else { range };
    let first = passage::headings(text)
        .into_iter()
        .find(|heading| heading.range.end > range.start);
    let title = first
        .filter(|first| {
            lines
                && text[range.start..first.range.start.max(range.start)]
                    .trim()
                    .is_empty()
        })
        .map(|first| first.text)
        .filter(|title| !title.is_empty());
    Some(Passage {
        range,
        title,
        lines,
    })
}

/// `range` without the white space at its ends, or `None` when it is nothing else.
fn trimmed(text: &str, range: Range<usize>) -> Option<Range<usize>> {
    let said = text.get(range.clone())?;
    let start = range.start + said.len() - said.trim_start().len();
    let end = start + said.trim().len();
    (start < end).then_some(start..end)
}

/// The lines that what is said in `range` is on, from the start of the first to the end of
/// the last.
fn line_of(text: &str, range: &Range<usize>) -> Range<usize> {
    let range = trimmed(text, range.clone()).unwrap_or(range.clone());
    let start = text[..range.start].rfind('\n').map_or(0, |at| at + 1);
    let end = text[range.end..]
        .find('\n')
        .map_or(text.len(), |at| range.end + at);
    start..end
}

/// Whether a part of it, given what that says, can be taken out of it.
type IsOpen = fn(&str) -> bool;

/// What goes whole if any of it does.
fn wholes(text: &str) -> Vec<(Range<usize>, IsOpen)> {
    let closed: IsOpen = |_| false;
    let words: IsOpen = |_| true;
    // A cell can lose words. More than that is the table.
    let cell: IsOpen = |said| !said.contains(['\n', '|']);
    let events = Parser::new_ext(text, links::options()).into_offset_iter();
    let whole = |(event, range): (Event<'_>, Range<usize>)| {
        let is_open = match event {
            Event::Code(_)
            | Event::InlineMath(_)
            | Event::DisplayMath(_)
            | Event::InlineHtml(_)
            | Event::FootnoteReference(_)
            | Event::Start(
                Tag::CodeBlock(_) | Tag::HtmlBlock | Tag::Link { .. } | Tag::Image { .. },
            ) => closed,
            Event::Start(Tag::Table(_)) => cell,
            Event::Start(Tag::Emphasis | Tag::Strong | Tag::Strikethrough) => words,
            _ => return None,
        };
        Some((trimmed(text, range)?, is_open))
    };
    events.filter_map(whole).collect()
}

/// The folder that a passage of the note at `from` goes to: the note's own, or where unsorted
/// notes go for one from a daily note, since that folder has only the days.
pub fn folder_for(daily: &str, from: &Path) -> PathBuf {
    if library::daily_date(daily, from).is_some() {
        PathBuf::from(library::INBOX_FOLDER)
    } else {
        from.parent().unwrap_or(Path::new("")).to_path_buf()
    }
}

/// What a line begins with before its words: how far it is in, the marks of a quotation, and
/// that of a list.
fn begins(line: &str) -> (&str, &str) {
    let within = line.len() - line.trim_start_matches([' ', '\t', '>']).len();
    let (before, rest) = line.split_at(within);
    let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let after = match digits {
        0 => rest.strip_prefix(['-', '*', '+']),
        _ => rest[digits..].strip_prefix(['.', ')']),
    };
    let spaces = after.map(|after| after.len() - after.trim_start().len());
    match (after, spaces) {
        (Some(after), Some(spaces)) if spaces > 0 => {
            (before, &rest[..rest.len() - after.len() + spaces])
        }
        _ => (before, ""),
    }
}

/// The marks that stay before the link when whole lines go: how far in they were, and the mark
/// of the item of a list, while there is more of the list beside it.
fn stays<'a>(text: &'a str, range: &Range<usize>) -> (&'a str, &'a str) {
    let (before, mark) = begins(&text[range.clone()]);
    let is_list = |line: Option<&str>| {
        line.is_some_and(|line| line.starts_with([' ', '\t']) || !begins(line).1.is_empty())
    };
    let is_said = |line: &&str| !line.trim().is_empty();
    let above = text[..range.start].lines().rev().find(is_said);
    let below = text[range.end..].lines().find(is_said);
    if is_list(above) || is_list(below) {
        (before, mark)
    } else {
        (before, "")
    }
}

/// Moves what is selected in the note at `from`, which says `whole`, to a new note called
/// `title`, and leaves a link to that in its place.
pub fn to_new_note(
    root: &Path,
    index: &Index,
    daily: &str,
    (from, whole): (&Path, &str),
    selection: Range<usize>,
    title: &str,
) -> Result<TextMove> {
    let file = File::read(root, from)?;
    if file.text != whole {
        return Err(vault::changed_meanwhile(&root.join(from)));
    }
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let place = vault::place_for(root, &folder_for(daily, from), &title)?;
    let (Some(new), Some(passage)) = (place, passage(whole, selection)) else {
        return Err(Error::Format {
            what: lang::common::the_note(),
            path: root.join(from),
            detail: lang::moving_text::there_is_nothing_to_move().into(),
        });
    };
    let Passage {
        range,
        title: heads,
        lines,
    } = passage;
    let is_in = |at: &Range<usize>| range.start <= at.start && at.end <= range.end;
    let (inside, outside): (Vec<Heading>, Vec<Heading>) = passage::headings(whole)
        .into_iter()
        .partition(|heading| is_in(&heading.range));
    // The first heading that a link can mean is the one it goes to.
    let moved = |wanted: &str| {
        let is_it = |heading: &&Heading| fold(&heading.text) == fold(wanted);
        let there = outside
            .iter()
            .find(is_it)
            .map(|heading| heading.range.start);
        let here = inside.iter().find(is_it)?;
        there
            .is_none_or(|there| here.range.start < there)
            .then_some(here)
    };
    let first = inside.first().filter(|_| heads.is_some());
    let follow = Follow {
        from,
        to: &new,
        before: index.names(),
        after: index.names().with(&new),
        addresses: Renames::none(index.names()),
        place: &|heading| {
            let heading = moved(heading?)?;
            // The one that is the title now is the note itself.
            Some((Some(heading) != first).then(|| heading.text.clone()))
        },
    };

    // What the new note holds.
    let mut edits = follow.edits(whole, from, &new, is_in);
    if let Some(first) = first {
        edits.push((first.range.clone(), String::new()));
        put_under(whole, &inside[1..], 2, &mut edits);
    }
    let said = &whole[range.clone()];
    if lines {
        // Moved left as far as all of it goes.
        let indent = said
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| line.len() - line.trim_start_matches([' ', '\t']).len())
            .min()
            .unwrap_or(0);
        let mut start = range.start;
        for line in said.split_inclusive('\n') {
            let blank = line.len() - line.trim_start_matches([' ', '\t']).len();
            edits.push((start..start + indent.min(blank), String::new()));
            start += line.len();
        }
    }
    let labels = labels(whole);
    let text = part(whole, &range, edits);
    let given = needed(whole, &labels, |at| is_in(at));
    let text = [format!("# {title}"), text.trim().to_owned()]
        .into_iter()
        .filter(|piece| !piece.is_empty())
        .chain(given)
        .collect::<Vec<_>>()
        .join("\n\n")
        + "\n";

    // The link in its place.
    let target = follow.after.target_for(from, &new, false, false);
    let parts = links::parts(&title);
    let is_plain = parts.target == title && follow.after.resolve(from, &title) == Some(&*new);
    let link = if is_plain {
        title.clone()
    } else if fold(&target) == fold(&title) {
        target
    } else {
        links::showing(&target, &title, table::is_in_table(whole, range.start))
    };
    let (before, mark) = if lines {
        stays(whole, &range)
    } else {
        ("", "")
    };
    let mut edits = follow.edits(whole, from, from, |at| !is_in(at));
    edits.push((range.clone(), format!("{before}{mark}[[{link}]]")));
    let mut left = links::edited(whole, edits);
    for given in needed(whole, &labels, |at| !is_in(at)) {
        left = passage::append(&left, &given).unwrap_or(left);
    }

    let format = Format {
        bom: false,
        ..file.format
    };
    let (notes, texts) = follow.others(root, index);
    Ok(TextMove {
        merges: false,
        notes: [new.clone(), from.to_path_buf()]
            .into_iter()
            .chain(notes)
            .collect(),
        edits: [
            (String::new(), text::encode(&text, format)),
            file.with(&left),
        ]
        .into_iter()
        .chain(texts)
        .collect(),
        heading: String::new(),
    })
}

/// The part of a text at `range`, with what changes in it.
fn part(text: &str, range: &Range<usize>, edits: Vec<Edit>) -> String {
    let moved = |(at, with): Edit| (at.start - range.start..at.end - range.start, with);
    let edits = edits.into_iter().map(moved).collect();
    links::edited(&text[range.clone()], edits)
}

/// The footnotes and addresses that the part `is_in` picks out has a name for, and that are
/// given in the other part, as they are written there.
fn needed(text: &str, labels: &[Label], is_in: impl Fn(&Range<usize>) -> bool) -> Vec<String> {
    let given = labels
        .iter()
        .filter(|label| label.gives && !is_in(&label.whole));
    let is_used = |given: &&Label| {
        labels.iter().any(|label| {
            !label.gives
                && is_in(&label.whole)
                && (label.footnote, &label.name) == (given.footnote, &given.name)
        })
    };
    given
        .filter(is_used)
        .map(|given| text[given.whole.clone()].trim_end().to_owned())
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::fs;
    use std::sync::Arc;
    use std::time::SystemTime;

    use super::*;
    use crate::deleted::Trash;
    use crate::filing::{Outcome, Step, Steps, Tools, Way};

    /// A notes folder with files in it.
    struct Sample {
        dir: tempfile::TempDir,
        steps: Steps,
    }

    impl Sample {
        fn new(files: &[(&str, &str)]) -> Self {
            let sample = Self {
                dir: tempfile::tempdir().unwrap(),
                steps: Steps::default(),
            };
            for (rel, text) in files {
                sample.write(rel, text);
            }
            sample
        }

        fn root(&self) -> PathBuf {
            self.dir.path().join("notes")
        }

        fn write(&self, rel: &str, text: &str) {
            let path = self.root().join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }

        fn read(&self, rel: &str) -> String {
            fs::read_to_string(self.root().join(rel)).unwrap()
        }

        /// Every markdown file, with what it holds.
        fn all(&self) -> Vec<(String, String)> {
            fn into(dir: &Path, root: &Path, all: &mut Vec<(String, String)>) {
                for entry in fs::read_dir(dir).unwrap() {
                    let path = entry.unwrap().path();
                    if path.is_dir() {
                        into(&path, root, all);
                    } else if path.extension().is_some_and(|extension| extension == "md") {
                        let rel = path.strip_prefix(root).unwrap().display().to_string();
                        all.push((rel, fs::read_to_string(&path).unwrap()));
                    }
                }
            }
            let mut all = Vec::new();
            into(&self.root(), &self.root(), &mut all);
            all.sort();
            all
        }

        fn index(&self) -> Index {
            let all = self.all();
            Index::of_texts(all.iter().map(|(rel, text)| (rel.as_str(), text.as_str())))
        }

        fn discard(rel: PathBuf) -> Act {
            Act::Discard {
                rel,
                folder: false,
                read: true,
                pins: Vec::new(),
                holds: None,
            }
        }

        fn run(&mut self, way: Way, acts: Vec<Act>) -> Outcome {
            let tools = Tools {
                root: self.root(),
                bin: Trash::new(&self.dir.path().join("data")),
                index: Arc::new(self.index()),
                open_text: None,
                now: SystemTime::now(),
                links: PathBuf::from("Links"),
                templates: "Templates".to_owned(),
            };
            let mut done = tools.run(acts, None, None);
            let step = Step {
                name: "Merge",
                retag: None,
                changes: std::mem::take(&mut done.changes),
            };
            self.steps.done(way, step);
            done
        }

        fn turn(&mut self, way: Way) -> Outcome {
            let changes = self.steps.take(way).unwrap().changes.into_iter().rev();
            let acts = changes.map(|change| change.back(|rel, _| Self::discard(rel)));
            self.run(way, acts.collect())
        }

        fn merge(&mut self, from: &str, into: &str) -> Outcome {
            let merge = merge(&self.root(), &self.index(), from.as_ref(), into.as_ref());
            self.run(Way::Forward, merge.unwrap().acts(Self::discard))
        }

        /// Moves what is between `«` and `»`, which are not in the file.
        fn move_out(&mut self, from: &str, marked: &str, title: &str) -> Outcome {
            let (whole, selection) = marked_in(marked);
            self.write(from, &whole);
            let note = (Path::new(from), whole.as_str());
            let index = self.index();
            let moved = to_new_note(&self.root(), &index, "Daily", note, selection, title);
            self.run(Way::Forward, moved.unwrap().acts(Self::discard))
        }
    }

    fn marked_in(marked: &str) -> (String, Range<usize>) {
        let start = marked.find('«').unwrap();
        let end = marked.find('»').unwrap() - '«'.len_utf8();
        (marked.replace(['«', '»'], ""), start..end)
    }

    fn merged(from: &str, into: &str) -> String {
        let mut sample = Sample::new(&[("Old.md", from), ("New.md", into)]);
        assert!(sample.merge("Old.md", "New.md").problems.is_empty());
        sample.read("New.md")
    }

    #[test]
    fn a_note_goes_at_the_end_of_another_under_its_title() {
        assert_eq!(
            merged(
                "---\ntags: [work]\n---\n\n# Old\n\nHello.\n\n## Agenda\n\n### Tea\n",
                "# New\n\nText.\n"
            ),
            "# New\n\nText.\n\n## Old\n\nHello.\n\n### Agenda\n\n#### Tea\n"
        );
        // One whose sections are at the first level, and one with a line under its title.
        assert_eq!(
            merged("# Old\n\n# One\n\n###### Deep\n", "# New\n"),
            "# New\n\n## Old\n\n### One\n\n###### Deep\n"
        );
        assert_eq!(
            merged("Old\n===\n\nPart\n----\n\nText\n", "# New"),
            "# New\n\nOld\n---\n\n### Part\n\nText"
        );
        // Without a heading the title is its first line, which is not said twice.
        assert_eq!(merged("Buy milk\n", "# New\n"), "# New\n\n## Buy milk\n");
        assert_eq!(
            merged("Buy milk\nand eggs\n", "# New\n"),
            "# New\n\n## Buy milk\n\nBuy milk\nand eggs\n"
        );
        // Line ends are those of the note it goes to.
        assert_eq!(
            merged("# Old\n\nText\n", "# New\r\n\r\nText\r\n"),
            "# New\r\n\r\nText\r\n\r\n## Old\r\n\r\nText\r\n"
        );
    }

    #[test]
    fn links_to_a_merged_note_lead_to_where_its_text_is() {
        let mut sample = Sample::new(&[
            (
                "Work/Old.md",
                "---\naliases: [Kick]\n---\n\n# Old\n\n[[#Agenda]] [[#Notes]] [[Plan]] [[New]] \
                 ![a](../assets/a.png) [b](Plan.md)\n\n## Agenda\n\n## Notes\n",
            ),
            (
                "New.md",
                "# New\n\n[[Old]] and [it](Work/Old.md)\n\n## Notes\n",
            ),
            (
                "Work/Plan.md",
                "# Plan\n\n[[Old#Agenda]] [[old#notes]] [c](Old.md#agenda)\n",
            ),
            (
                "Plan.md",
                "# Plan\n\n[[Kick]] [[Work/Old|that]] ![[Old]] `[[Old]]`\n",
            ),
            ("Other.md", "# Other\n\n[[New]] [[Nowhere]]\n"),
        ]);
        let before = sample.all();
        let done = sample.merge("Work/Old.md", "New.md");
        assert!(done.problems.is_empty() && done.moved_on.is_empty());
        assert_eq!(
            sample.read("New.md"),
            "# New\n\n[[#Old]] and [it](New.md)\n\n## Notes\n\n## Old\n\n[[#Agenda]] [[#Old]] \
             [[Work/Plan]] [[New]] ![a](assets/a.png) [b](Work/Plan.md)\n\n### Agenda\n\n### Notes\n"
        );
        // A heading that the other note had already is not the one that was meant.
        assert_eq!(
            sample.read("Work/Plan.md"),
            "# Plan\n\n[[New#Agenda]] [[New#Old]] [c](../New.md#agenda)\n"
        );
        assert_eq!(
            sample.read("Plan.md"),
            "# Plan\n\n[[New#Old]] [[New#Old|that]] ![[New#Old]] `[[Old]]`\n"
        );
        assert_eq!(sample.read("Other.md"), "# Other\n\n[[New]] [[Nowhere]]\n");
        assert!(!sample.root().join("Work/Old.md").exists());

        // All of it is taken back, and done again.
        let after = sample.all();
        assert!(sample.turn(Way::Back).problems.is_empty());
        assert_eq!(sample.all(), before);
        assert!(sample.turn(Way::Again).problems.is_empty());
        assert_eq!(sample.all(), after);
        sample.turn(Way::Back);
        assert_eq!(sample.all(), before);
    }

    #[test]
    fn the_pictures_of_a_merged_note_stay_where_they_are() {
        let mut sample = Sample::new(&[
            ("Old.md", "# Old\n\n![](assets/2026/a.png)\n"),
            ("New.md", "# New\n"),
        ]);
        sample.write("assets/2026/a.png", "a picture");
        let is_there = |sample: &Sample| sample.root().join("assets/2026/a.png").exists();
        sample.merge("Old.md", "New.md");
        assert!(is_there(&sample));
        sample.turn(Way::Back);
        assert!(is_there(&sample));
        sample.turn(Way::Again);
        assert!(is_there(&sample) && !sample.root().join("Old.md").exists());
    }

    #[test]
    fn footnotes_and_addresses_that_two_notes_have_are_told_apart() {
        assert_eq!(
            merged(
                "# Old\n\nOne[^1], [x][Site], [site] and [Site][].\n\n[^1]: Old.\n\n[site]: https://old.example\n",
                "# New\n\nOne[^1] and two[^2]. [y][site]\n\n[^1]: New.\n[^2]: Two.\n\n[site]: https://new.example\n"
            ),
            "# New\n\nOne[^1] and two[^2]. [y][site]\n\n[^1]: New.\n[^2]: Two.\n\n[site]: https://new.example\n\n\
             ## Old\n\nOne[^3], [x][site-2], [site][site-2] and [Site][site-2].\n\n[^3]: Old.\n\n[site-2]: https://old.example\n"
        );
    }

    #[test]
    fn nothing_is_done_when_one_of_the_two_notes_has_changed() {
        let files = [
            ("Old.md", "# Old\n\nText\n"),
            ("New.md", "# New\n"),
            ("Link.md", "[[Old]]\n"),
        ];
        for changed in ["Old.md", "New.md"] {
            let mut sample = Sample::new(&files);
            let merge = merge(
                &sample.root(),
                &sample.index(),
                Path::new("Old.md"),
                Path::new("New.md"),
            );
            sample.write(changed, "# Written since\n");
            let before = sample.all();
            let done = sample.run(Way::Forward, merge.unwrap().acts(Sample::discard));
            assert_eq!(done.moved_on, [Path::new(changed)]);
            assert_eq!(sample.all(), before);
            assert_eq!(sample.steps.names(), (None, None));
        }
    }

    #[test]
    fn text_is_never_in_neither_note_when_a_merge_is_taken_back() {
        let files = [("Old.md", "# Old\n\nText\n"), ("New.md", "# New\n")];
        // The note it went to has been written in: the other comes back, and it stays.
        let mut sample = Sample::new(&files);
        sample.merge("Old.md", "New.md");
        let written = sample.read("New.md") + "\nMore.\n";
        sample.write("New.md", &written);
        let done = sample.turn(Way::Back);
        assert_eq!(done.moved_on, [Path::new("New.md")]);
        assert_eq!(sample.read("Old.md"), files[0].1);
        assert_eq!(sample.read("New.md"), written);

        // The Trash has been emptied: there is nothing to take back.
        let mut sample = Sample::new(&files);
        sample.merge("Old.md", "New.md");
        sample.steps.only_in_trash(|_| false);
        assert_eq!(sample.steps.names(), (None, None));

        // What came back has been written in: it does not go again.
        let mut sample = Sample::new(&files);
        sample.merge("Old.md", "New.md");
        sample.turn(Way::Back);
        sample.write("Old.md", "# Old\n\nText, and more\n");
        let before = sample.all();
        assert_eq!(sample.turn(Way::Again).moved_on, [Path::new("Old.md")]);
        assert_eq!(sample.all(), before);
    }

    #[test]
    fn a_note_that_ends_in_an_open_block_takes_nothing() {
        let sample = Sample::new(&[("Old.md", "# Old\n"), ("New.md", "# New\n\n```\ncode\n")]);
        let merge = merge(
            &sample.root(),
            &sample.index(),
            Path::new("Old.md"),
            Path::new("New.md"),
        );
        assert!(merge.is_err());
    }

    fn moved(marked: &str) -> Option<String> {
        let (whole, selection) = marked_in(marked);
        passage(&whole, selection).map(|passage| whole[passage.range].to_owned())
    }

    #[test]
    fn a_selection_is_words_or_whole_lines() {
        let said = |marked: &str| moved(marked).unwrap_or_default();
        assert_eq!(said("# T\n\nWe « talk to Bob »today.\n"), "talk to Bob");
        // Of more than one line, all of each.
        assert_eq!(said("# T\n\n- o«ne\n  - tw»o\n- three\n"), "- one\n  - two");
        // A line that is selected but for the white space round it is a whole line.
        assert_eq!(said("# T\n\n  «words»\n"), "  words");
        // What has no meaning in part goes whole.
        assert_eq!(
            said("# T\n\n```\na\nb«\nc\n```\n\nte»xt\n"),
            "```\na\nb\nc\n```\n\ntext"
        );
        assert_eq!(said("# T\n\n```\na «b» c\n```\n"), "```\na b c\n```");
        assert_eq!(
            said("# T\n\nSee [the «plan»](p.md) now\n"),
            "[the plan](p.md)"
        );
        assert_eq!(said("# T\n\nSay **it «now** and» then\n"), "**it now** and");
        assert_eq!(said("# T\n\nSay **it «now»** then\n"), "now");
        let table = "| a | b |\n| - | - |\n| c d | e |";
        assert_eq!(
            said(&format!("# T\n\n{}\n", table.replace("c d", "c «d»"))),
            "d"
        );
        assert_eq!(
            said(&format!("# T\n\n{}\n", table.replace("d | e", "«d | e»"))),
            table
        );
        // The title and the front matter stay.
        assert_eq!(said("«---\na: b\n---\n\n# T\n\ntext\n»"), "text");
        assert_eq!(said("intro «here\n\n# T\n» text\n"), "intro here");
        for nothing in [
            "# «T»\n\ntext\n",
            "# T\n\n« »text\n",
            "---\n«a: b»\n---\n\n# T\n",
        ] {
            assert_eq!(moved(nothing), None, "{nothing}");
        }
    }

    #[test]
    fn a_heading_is_offered_as_the_title() {
        let title = |marked: &str| {
            let (whole, selection) = marked_in(marked);
            passage(&whole, selection).unwrap().title
        };
        assert_eq!(
            title("# T\n\n«## Agenda\n\nTea»\n").as_deref(),
            Some("Agenda")
        );
        assert_eq!(
            title("# T\n\n## Age«nda\n\nTe»a\n").as_deref(),
            Some("Agenda")
        );
        assert_eq!(title("# T\n\n«Tea\n\n## Agenda»\n"), None);
    }

    #[test]
    fn a_passage_becomes_a_note_and_leaves_a_link() {
        let mut sample = Sample::new(&[]);
        let whole = "---\ntags: [work]\n---\n\n# Plan\n\nBefore.\n\n«## Agenda\n\nTea.\n\n#### Point»\n\nAfter.\n";
        sample.move_out("Work/Plan.md", whole, "Agenda for May");
        assert_eq!(
            sample.read("Work/Plan.md"),
            "---\ntags: [work]\n---\n\n# Plan\n\nBefore.\n\n[[Agenda for May]]\n\nAfter.\n"
        );
        assert_eq!(
            sample.read("Work/Agenda for May.md"),
            "# Agenda for May\n\nTea.\n\n## Point\n"
        );

        // Words in a line, from a daily note, with a name that a file cannot have.
        sample.move_out(
            "Daily/2026-12-31.md",
            "# Thursday\n\nWe «talk to [Bob](../Work/Plan.md)» today.\n",
            "Q&A: Bob",
        );
        assert_eq!(
            sample.read("Daily/2026-12-31.md"),
            "# Thursday\n\nWe [[Q&A: Bob]] today.\n"
        );
        assert_eq!(
            sample.read("Inbox/Q&A Bob.md"),
            "# Q&A: Bob\n\ntalk to [Bob](../Work/Plan.md)\n"
        );

        // Another note has the name.
        sample.move_out("Work/Two.md", "# Two\n\n«text»\n", "Plan");
        assert_eq!(sample.read("Work/Two.md"), "# Two\n\n[[Plan 2|Plan]]\n");
        assert_eq!(sample.read("Work/Plan 2.md"), "# Plan\n\ntext\n");
    }

    #[test]
    fn a_link_stays_in_the_list_that_an_item_was_in() {
        let mut sample = Sample::new(&[]);
        let mut left = |marked: &str| {
            sample.move_out("A.md", marked, "New");
            let texts = (sample.read("A.md"), sample.read("New.md"));
            sample.turn(Way::Back);
            texts
        };
        let (a, new) = left("# A\n\n- one\n  - [ ] t«wo\n    - three»\n- four\n");
        assert_eq!(a, "# A\n\n- one\n  - [[New]]\n- four\n");
        assert_eq!(new, "# New\n\n- [ ] two\n  - three\n");
        let (a, _) = left("# A\n\n1. one\n2. «two\n3. three»\n");
        assert_eq!(a, "# A\n\n1. one\n2. [[New]]\n");
        // All of a list leaves a link by itself, and a quotation stays one.
        assert_eq!(
            left("# A\n\n«- one\n- two»\n\nText\n").0,
            "# A\n\n[[New]]\n\nText\n"
        );
        assert_eq!(
            left("# A\n\n> one\n> «two»\n").0,
            "# A\n\n> one\n> [[New]]\n"
        );
    }

    #[test]
    fn links_to_a_heading_that_moves_go_with_it() {
        let mut sample = Sample::new(&[(
            "Other.md",
            "# Other\n\n[[A#Agenda]] [[A#tea]] [[A#Rest]] [[A]] [[A#None]]\n",
        )]);
        let whole = "# A\n\n[[#Agenda]] [[#Tea]] [[#Rest]]\n\n«## Agenda\n\n[[#Tea]] [[A#Tea]] \
                     [[#Rest]] [[#Agenda]] [[A]]\n\n### Tea»\n\n## Rest\n";
        sample.write("A.md", &whole.replace(['«', '»'], ""));
        let before = sample.all();
        sample.move_out("A.md", whole, "Agenda");
        assert_eq!(
            sample.read("A.md"),
            "# A\n\n[[Agenda]] [[Agenda#Tea]] [[#Rest]]\n\n[[Agenda]]\n\n## Rest\n"
        );
        assert_eq!(
            sample.read("Agenda.md"),
            "# Agenda\n\n[[#Tea]] [[#Tea]] [[A#Rest]] [[Agenda]] [[A]]\n\n## Tea\n"
        );
        assert_eq!(
            sample.read("Other.md"),
            "# Other\n\n[[Agenda]] [[Agenda#Tea]] [[A#Rest]] [[A]] [[A#None]]\n"
        );
        let after = sample.all();
        sample.turn(Way::Back);
        assert_eq!(sample.all(), before);
        sample.turn(Way::Again);
        assert_eq!(sample.all(), after);
        // Written in since, the new note does not go, and so its text stays there.
        sample.write("Agenda.md", "# Agenda\n\nMore\n");
        let before = sample.all();
        assert_eq!(sample.turn(Way::Back).moved_on, [Path::new("Agenda.md")]);
        assert_eq!(sample.all(), before);
    }

    #[test]
    fn a_footnote_goes_with_the_words_it_is_for() {
        let mut sample = Sample::new(&[]);
        sample.move_out(
            "A.md",
            "# A\n\nOne[^1] and two[^2].\n\n«Three[^1].\n\n[^2]: Two.»\n\n[^1]: One.\n",
            "New",
        );
        assert_eq!(
            sample.read("New.md"),
            "# New\n\nThree[^1].\n\n[^2]: Two.\n\n[^1]: One.\n"
        );
        assert_eq!(
            sample.read("A.md"),
            "# A\n\nOne[^1] and two[^2].\n\n[[New]]\n\n[^1]: One.\n\n[^2]: Two.\n"
        );
    }

    #[test]
    fn what_is_left_behind_is_the_front_matter() {
        assert_eq!(
            left_behind(
                "---\ntags:\n  - work\n  - plan\naliases: [Kick]\nstatus: draft\n---\n# T\n#x\n"
            ),
            [
                ("tags", "work, plan"),
                ("aliases", "Kick"),
                ("status", "draft")
            ]
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
        );
        assert!(left_behind("# T\n\n#work\n").is_empty());
    }

    #[test]
    fn a_file_name_that_is_taken_is_known_from_the_library() {
        let sample = Sample::new(&[
            ("Work/Plan.md", "# Plan\n"),
            ("Work/plan 2.md", "# Plan\n"),
            ("Inbox/Costs.md", "# Costs\n"),
        ]);
        let library = crate::library::scan(&sample.root(), Default::default()).unwrap();
        let name = |from: &str, title: &str| other_name(&library, "Daily", from.as_ref(), title);
        assert_eq!(name("Work/Plan.md", "PLAN").as_deref(), Some("PLAN 3"));
        assert_eq!(name("Work/Plan.md", "Costs"), None);
        assert_eq!(name("Work/Plan.md", " "), None);
        // From a daily note it goes to the Inbox.
        let named = name("Daily/2026-12-31.md", "costs");
        assert_eq!(named.as_deref(), Some("costs 2"));
    }

    #[test]
    #[ignore = "a measurement: run it with --release --ignored --nocapture"]
    fn how_long_a_merge_takes_in_a_large_folder() {
        let old = "# Old\n\n## Agenda\n\nText.\n";
        let sample = Sample::new(&[("Old.md", old), ("New.md", "# New\n")]);
        let body = "Words that say something and go on for a while.\n\n".repeat(20);
        for nth in 0..5000 {
            let link = if nth % 10 == 0 {
                "[[Old]]"
            } else {
                "[[New#Dates]]"
            };
            let text = format!("# Note {nth}\n\n{link}\n\n{body}");
            sample.write(&format!("Notes/{nth}.md"), &text);
        }
        let index = sample.index();
        let start = std::time::Instant::now();
        let moved = merge(&sample.root(), &index, "Old.md".as_ref(), "New.md".as_ref());
        let took = start.elapsed();
        assert_eq!(moved.unwrap().notes.len(), 502);
        println!("5,000 notes, 500 of them with a link to it: {took:?}");
    }
}

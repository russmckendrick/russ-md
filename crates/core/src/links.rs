//! Wiki links: `[[Note title]]` and `[[Note title|shown text]]` (the plan, section 3.7).
//!
//! Three things live here, all of them plain functions over text and paths so that the
//! app, the index and later the MCP server agree about them:
//!
//! - **Finding** the links in a note. The note is parsed, so a `[[...]]` inside a code
//!   block, inline code or the front matter is not a link.
//! - **Resolving** a link to a note. As in Obsidian the target is a file name, found
//!   anywhere in the notes folder whatever folder the linking note is in. Case and the
//!   amount of white space do not matter. A target may carry folders
//!   (`[[Projects/Kickoff]]`), a heading (`[[Kickoff#Agenda]]`) and shown text
//!   (`[[Kickoff|the kickoff]]`).
//! - **Rewriting** the links that pointed at a note when it is renamed or moved, in the
//!   same step, so they keep pointing at it (section 3.5).
//!
//! Rewriting also keeps ordinary markdown links and images working (milestone 6). Their
//! addresses are paths relative to the note they are in, so they break in two ways a
//! wiki link does not: when the thing they point at moves, and when the note itself
//! moves to another folder and the same address starts from somewhere else. Both are
//! put right in the same pass. See [`edits`].

use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};

use pulldown_cmark::{Event, LinkType, Options, Parser, Tag, TagEnd};

use crate::dates::{self, Date};
use crate::library::Library;
use crate::vault::{self, Saved};
use crate::{Error, Result, daily, lang, marker, note, table};

/// How many times a rewrite is tried again when something else writes the note between
/// reading it and writing it. Each try reads the note afresh, so nothing is overwritten.
const TRIES: usize = 5;

// ----- The inside of a link ----------------------------------------------------------------

/// The pieces between `[[` and `]]`, as written apart from the white space around them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parts<'a> {
    /// The note linked to. Empty for a link to a heading of the same note: `[[#Agenda]]`.
    pub target: &'a str,
    /// The heading after `#`, if there is one.
    pub heading: Option<&'a str>,
    /// The text shown in place of the target, after `|`.
    pub label: Option<&'a str>,
}

impl Parts<'_> {
    /// What the read view shows for the link: the label, or the target as written.
    pub fn shown(&self) -> String {
        match (self.label, self.heading) {
            (Some(label), _) if !label.is_empty() => label.to_owned(),
            (_, Some(heading)) if self.target.is_empty() => heading.to_owned(),
            (_, Some(heading)) => format!("{} › {heading}", self.target),
            _ => self.target.to_owned(),
        }
    }
}

/// Splits the inside of a wiki link into its target, heading and label.
pub fn parts(inner: &str) -> Parts<'_> {
    let ranges = part_ranges(inner);
    Parts {
        target: &inner[ranges.target],
        heading: ranges.heading.map(|range| &inner[range]),
        label: ranges.label.map(|range| &inner[range]),
    }
}

struct PartRanges {
    target: Range<usize>,
    heading: Option<Range<usize>>,
    label: Option<Range<usize>>,
}

fn part_ranges(inner: &str) -> PartRanges {
    let (address, label) = match inner.find('|') {
        Some(bar) => {
            // In a table the bar is written `\|`; the backslash is not part of the target.
            let end = if inner[..bar].ends_with('\\') {
                bar - 1
            } else {
                bar
            };
            (0..end, Some(trimmed(inner, bar + 1..inner.len())))
        }
        None => (0..inner.len(), None),
    };
    let (target, heading) = match inner[address.clone()].find('#') {
        Some(hash) => (
            address.start..address.start + hash,
            Some(trimmed(inner, address.start + hash + 1..address.end)),
        ),
        None => (address, None),
    };
    PartRanges {
        target: trimmed(inner, target),
        heading,
        label,
    }
}

/// `range` without the white space at either end of what it covers.
fn trimmed(text: &str, range: Range<usize>) -> Range<usize> {
    let piece = &text[range.clone()];
    let start = range.start + (piece.len() - piece.trim_start().len());
    let end = start + piece.trim().len();
    start..end
}

// ----- Finding -----------------------------------------------------------------------------

/// One wiki link in a note. Every range is in bytes of the note's text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WikiLink {
    /// The whole link, brackets included: `[[Kickoff|the kickoff]]`.
    pub range: Range<usize>,
    /// What is between the brackets.
    pub inner: Range<usize>,
    /// The note linked to, without the white space around it. Empty for `[[#Heading]]`.
    pub target: Range<usize>,
    pub heading: Option<Range<usize>>,
    pub label: Option<Range<usize>>,
    /// Written `![[...]]`, which asks for the target to be shown in place.
    pub embed: bool,
}

impl WikiLink {
    /// The link's pieces, read from the text it was found in.
    pub fn parts<'a>(&self, text: &'a str) -> Parts<'a> {
        Parts {
            target: &text[self.target.clone()],
            heading: self.heading.clone().map(|range| &text[range]),
            label: self.label.clone().map(|range| &text[range]),
        }
    }
}

/// The wiki links in a note, in order.
///
/// Nothing inside a code block, inline code, an HTML block or the YAML front matter is a
/// link. Neither is a link whose shown text is written with a bare `|` inside a table,
/// where the bar ends the cell before it can belong to the link.
pub fn find(text: &str) -> Vec<WikiLink> {
    // A byte order mark would hide the front matter's opening rule from the parser.
    let shift = if text.starts_with('\u{feff}') {
        '\u{feff}'.len_utf8()
    } else {
        0
    };
    let body = &text[shift..];
    if !body.contains("[[") {
        return Vec::new();
    }
    let mut links = Vec::new();
    for (event, range) in Parser::new_ext(body, options()).into_offset_iter() {
        let embed = match event {
            Event::Start(Tag::Link {
                link_type: LinkType::WikiLink { .. },
                ..
            }) => false,
            Event::Start(Tag::Image {
                link_type: LinkType::WikiLink { .. },
                ..
            }) => true,
            _ => continue,
        };
        let range = range.start + shift..range.end + shift;
        let open = if embed { "![[" } else { "[[" };
        let written = &text[range.clone()];
        if !written.starts_with(open) || !written.ends_with("]]") {
            continue;
        }
        let inner = range.start + open.len()..range.end - 2;
        // The edit view styles a link within one line only, so that is all a link is.
        if text[inner.clone()].contains(['\n', '\r']) {
            continue;
        }
        let pieces = part_ranges(&text[inner.clone()]);
        let at = |piece: Range<usize>| inner.start + piece.start..inner.start + piece.end;
        links.push(WikiLink {
            range,
            target: at(pieces.target),
            heading: pieces.heading.map(at),
            label: pieces.label.map(at),
            inner,
            embed,
        });
    }
    links
}

/// The wiki link on one line of a note that the position `column`, in bytes from the
/// start of the line, is inside or at the edge of: where it is on the line, brackets
/// included, and what is between the brackets.
///
/// This looks at the line alone, which is what a pointer moving over the editor can
/// afford; it does not know whether the line is code. [`at`] reads the whole note and
/// does.
pub fn on_line(line: &str, column: usize) -> Option<(Range<usize>, &str)> {
    let mut from = 0;
    while let Some(open) = line[from..].find("[[") {
        let open = from + open;
        if open > column {
            return None;
        }
        let inner = open + 2;
        let close = inner + line[inner..].find("]]")?;
        // A second `[[` before the `]]` starts the link afresh.
        if let Some(again) = line[inner..close].rfind("[[") {
            from = inner + again;
            continue;
        }
        if column <= close + 2 {
            let between = &line[inner..close];
            return (!between.trim().is_empty()).then_some((open..close + 2, between));
        }
        from = close + 2;
    }
    None
}

/// Every place `typed` is in `text`, whatever its case, in order and without overlaps:
/// what find-in-note marks. Nothing typed finds nothing.
pub fn occurrences(text: &str, typed: &str) -> Vec<Range<usize>> {
    crate::index::occurrences(text, typed)
}

/// `text` with `new` in the place of each of the `matches`, which are in order: what
/// find-in-note replaces.
pub fn replaced(text: &str, matches: &[Range<usize>], new: &str) -> String {
    let mut whole = String::with_capacity(text.len());
    let mut from = 0;
    for range in matches {
        whole.push_str(&text[from..range.start]);
        whole.push_str(new);
        from = range.end;
    }
    whole.push_str(&text[from..]);
    whole
}

/// Where the heading a link names is in a note: the range of the heading's line, without
/// its line break. Headings are compared as note names are, without regard to case or to
/// how much space is between the words. `None` when the note has no such heading.
pub fn heading(text: &str, wanted: &str) -> Option<Range<usize>> {
    let shift = if text.starts_with('\u{feff}') {
        '\u{feff}'.len_utf8()
    } else {
        0
    };
    let body = &text[shift..];
    let wanted = fold(wanted);
    if wanted.is_empty() {
        return None;
    }
    let mut inside: Option<(Range<usize>, String)> = None;
    for (event, range) in Parser::new_ext(body, options()).into_offset_iter() {
        match event {
            Event::Start(Tag::Heading { .. }) => inside = Some((range, String::new())),
            Event::Text(piece) | Event::Code(piece) => {
                if let Some((_, said)) = inside.as_mut() {
                    said.push_str(&piece);
                }
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some((range, said)) = inside.take()
                    && fold(&marker::without(&said)) == wanted
                {
                    let line = body[range.clone()].trim_end_matches(['\n', '\r']);
                    return Some(range.start + shift..range.start + shift + line.len());
                }
            }
            _ => {}
        }
    }
    None
}

/// The wiki link the position `offset` is inside or at the edge of, if any.
pub fn at(text: &str, offset: usize) -> Option<WikiLink> {
    find(text)
        .into_iter()
        .find(|link| link.range.start <= offset && offset <= link.range.end)
}

pub(crate) fn options() -> Options {
    Options::ENABLE_WIKILINKS
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
        | Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_MATH
}

/// The unfinished link the caret is typing, for offering notes after `[[`.
///
/// `before` is the text of the caret's line up to the caret. The answer is where the
/// typed target starts in it, when the nearest `[[` before the caret has not been closed
/// and the caret is still in its target: not past a `|` or a `#`.
pub fn typing(before: &str) -> Option<usize> {
    let open = before.rfind("[[")?;
    let typed = &before[open + 2..];
    if typed.contains("]]") || typed.contains(['|', '#', '[', ']']) {
        return None;
    }
    // Inside inline code the brackets are just text.
    if before[..open].matches('`').count() % 2 == 1 {
        return None;
    }
    Some(open + 2)
}

/// The unfinished link the caret is typing the heading of, for offering headings after
/// `[[Note#`: where the target is in `before`, and where the typed heading starts.
///
/// The target is empty in a link to a heading of the same note, `[[#`.
pub fn typing_heading(before: &str) -> Option<(Range<usize>, usize)> {
    let open = before.rfind("[[")?;
    let start = open + 2;
    let typed = &before[start..];
    let hash = start + typed.find('#')?;
    if typed.contains(['|', '[', ']']) || before[..open].matches('`').count() % 2 == 1 {
        return None;
    }
    Some((trimmed(before, start..hash), hash + 1))
}

/// Whether a link to a heading that says `heading` can be written: one with a `|` or a
/// bracket in it cannot, since those are the link's own marks.
pub fn can_name(heading: &str) -> bool {
    let link = format!("[[#{heading}]]");
    matches!(find(&link).as_slice(), [one] if one.range == (0..link.len())
        && one.parts(&link).heading == Some(heading) && one.parts(&link).label.is_none())
}

/// What goes between the brackets of a link to `target` that shows another name of the note.
/// The bar is escaped in a table, where it would end the cell. A name that a link cannot show
/// is left out.
pub fn showing(target: &str, name: &str, in_table: bool) -> String {
    if !can_show(name) {
        return target.to_owned();
    }
    let inner = format!("{target}|{name}");
    if in_table {
        table::in_cell(&inner)
    } else {
        inner
    }
}

/// Whether what is before the caret on its line is of a row of a table.
pub fn in_table(before: &str) -> bool {
    before.trim_start_matches(['>', ' ', '\t']).starts_with('|')
}

/// Whether a link can show `words` in place of the name it is to.
fn can_show(words: &str) -> bool {
    let link = format!("[[a|{words}]]");
    matches!(find(&link).as_slice(), [one] if one.range == (0..link.len())
        && one.parts(&link).label == Some(words))
}

/// Whether the link the caret is in is closed further along its line, `after` being what
/// is after the caret: by its brackets, or by a heading or shown text and then those.
pub fn is_closed(after: &str) -> bool {
    let rest = after.strip_prefix('\\').unwrap_or(after);
    after.starts_with("]]")
        || rest.starts_with(['|', '#'])
            && rest
                .find("]]")
                .is_some_and(|close| !rest[..close].contains("[["))
}

// ----- Resolving ---------------------------------------------------------------------------

/// The names a link can resolve to: every note in the notes folder, by its path, and by the
/// other names its front matter gives it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Names {
    notes: Vec<Name>,
    by_stem: HashMap<String, Vec<usize>>,
    by_alias: HashMap<String, Vec<usize>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Name {
    rel: PathBuf,
    /// The path's pieces, folded, the last one without its extension.
    pieces: Vec<String>,
    /// The file name with its extension, folded.
    file: String,
    /// Its other names, folded.
    aliases: Vec<String>,
}

impl Names {
    /// The names of the notes at these paths inside the notes folder.
    pub fn new<P: AsRef<Path>>(rels: impl IntoIterator<Item = P>) -> Self {
        Self::made_of(
            rels.into_iter()
                .filter_map(|rel| Name::new(rel.as_ref(), Vec::new())),
        )
    }

    /// The same, each note with the other names it has.
    pub fn with_aliases<'a>(notes: impl IntoIterator<Item = (&'a Path, &'a [String])>) -> Self {
        Self::made_of(notes.into_iter().filter_map(|(rel, aliases)| {
            Name::new(rel, aliases.iter().map(|alias| fold(alias)).collect())
        }))
    }

    fn made_of(notes: impl Iterator<Item = Name>) -> Self {
        let mut notes: Vec<Name> = notes.collect();
        notes.sort_by(|a, b| a.pieces.cmp(&b.pieces).then_with(|| a.rel.cmp(&b.rel)));
        notes.dedup_by(|a, b| a.rel == b.rel);
        let mut by_stem: HashMap<String, Vec<usize>> = HashMap::new();
        let mut by_alias: HashMap<String, Vec<usize>> = HashMap::new();
        for (index, name) in notes.iter().enumerate() {
            if let Some(stem) = name.pieces.last() {
                by_stem.entry(stem.clone()).or_default().push(index);
            }
            for alias in &name.aliases {
                by_alias.entry(alias.clone()).or_default().push(index);
            }
        }
        Self {
            notes,
            by_stem,
            by_alias,
        }
    }

    /// The names of every note a scan found.
    pub fn of(library: &Library) -> Self {
        Self::with_aliases(
            library
                .notes
                .iter()
                .map(|note| (note.rel.as_path(), note.aliases.as_slice())),
        )
    }

    /// The same names after some notes moved: each pair is a note's path before and after.
    pub fn after(&self, moved: &[(PathBuf, PathBuf)]) -> Self {
        Self::made_of(self.notes.iter().filter_map(|name| {
            match moved.iter().find(|(from, _)| *from == name.rel) {
                Some((_, to)) => Name::new(to, name.aliases.clone()),
                None => Some(name.clone()),
            }
        }))
    }

    /// The names once the note at `gone` is not there any more.
    pub(crate) fn without(&self, gone: &Path) -> Self {
        Self::made_of(self.notes.iter().filter(|name| name.rel != gone).cloned())
    }

    /// The names once there is a note at `new` as well.
    pub(crate) fn with(&self, new: &Path) -> Self {
        let new = Name::new(new, Vec::new());
        Self::made_of(self.notes.iter().cloned().chain(new))
    }

    /// The names as they were before some notes moved, whether these are from before that or
    /// from after it.
    fn before(&self, moved: &[(PathBuf, PathBuf)]) -> Self {
        let aliases = |rel: &Path| {
            let name = self.notes.iter().find(|name| name.rel == rel)?;
            Some(name.aliases.clone())
        };
        let stayed = self
            .notes
            .iter()
            .filter(|name| !moved.iter().any(|(_, to)| *to == name.rel))
            .cloned();
        Self::made_of(stayed.chain(moved.iter().filter_map(|(from, to)| {
            let aliases = aliases(from).or_else(|| aliases(to)).unwrap_or_default();
            Name::new(from, aliases)
        })))
    }

    /// Every note's path inside the notes folder, in order of path.
    pub fn rels(&self) -> impl Iterator<Item = &Path> {
        self.notes.iter().map(|name| name.rel.as_path())
    }

    pub fn len(&self) -> usize {
        self.notes.len()
    }

    /// Whether there is a note at `rel`, whatever the case the path is written in.
    fn holds(&self, rel: &Path) -> bool {
        let Some(wanted) = Name::new(rel, Vec::new()) else {
            return false;
        };
        wanted.pieces.last().is_some_and(|stem| {
            self.by_stem.get(stem).is_some_and(|indexes| {
                indexes
                    .iter()
                    .filter_map(|&index| self.notes.get(index))
                    .any(|name| name.pieces == wanted.pieces && name.file == wanted.file)
            })
        })
    }

    pub fn is_empty(&self) -> bool {
        self.notes.is_empty()
    }

    /// The note a link in the note at `from` points at, if there is one.
    ///
    /// The target is a file name without its extension, matched whatever its case, found
    /// in any folder. Folders before it narrow the match: `Projects/Kickoff` is a note
    /// called Kickoff in a folder called Projects, at any depth. A target that names
    /// characters a file name cannot hold (`Budget: 2027`) finds the note whose name was
    /// made from that title.
    ///
    /// A target that ends in `.md` or `.markdown` names that file when there is one, and
    /// is otherwise a title that happens to end that way: `[[Russ.MD]]` is the note
    /// `Russ.MD.md` unless a file called `Russ.md` is there to take it.
    ///
    /// When more than one note has the name, the one chosen is, in order: for a target
    /// with folders, the note at exactly that path from the top of the notes folder; a
    /// note in the linking note's own folder; the note nearest the top of the notes
    /// folder; and then the first by path. An empty target is the linking note itself.
    ///
    /// A name that is no file's is looked for among the other names that notes give
    /// themselves, and the same order is kept when two give the same one.
    pub fn resolve(&self, from: &Path, target: &str) -> Option<&Path> {
        let target = target.trim();
        if target.is_empty() {
            return self
                .notes
                .iter()
                .find(|name| name.rel == from)
                .map(|name| name.rel.as_path());
        }
        let wanted: Vec<String> = target
            .split('/')
            .map(fold)
            .filter(|piece| !piece.is_empty() && piece != ".")
            .collect();
        let last = wanted.last()?;
        let stem_of = |name: &Name| -> String { name.pieces.last().unwrap_or(&name.file).clone() };
        // A target written with its extension names one file exactly.
        let mut found = if has_note_extension(last) {
            self.matching(&wanted, strip_note_extension(last), |name| {
                name.file.clone()
            })
        } else {
            Vec::new()
        };
        // Otherwise it is a title, which may end as an extension does: `Russ.MD`.
        if found.is_empty() {
            found = self.matching(&wanted, last, stem_of);
        }
        if found.is_empty() && wanted.len() == 1 {
            // `[[Budget: 2027]]` is the note whose file is `Budget 2027.md`.
            if let Some(stem) = note::file_stem(target).map(|stem| fold(&stem))
                && stem != *last
            {
                found = self.matching(std::slice::from_ref(&stem), &stem, stem_of);
            }
        }
        // The name of a file comes first, so a note cannot take another's links by calling
        // itself the same. The whole target is the name: one can have a `/` in it.
        let mut depth = (wanted.len() > 1).then_some(wanted.len());
        if found.is_empty()
            && let Some(called) = self.by_alias.get(&fold(target))
        {
            found = called.iter().filter_map(|&at| self.notes.get(at)).collect();
            depth = None;
        }
        let folder = from.parent().unwrap_or(Path::new(""));
        found
            .into_iter()
            .min_by_key(|name| {
                (
                    depth.is_some_and(|depth| name.pieces.len() != depth),
                    name.rel.parent().unwrap_or(Path::new("")) != folder,
                    name.pieces.len(),
                )
            })
            .map(|name| name.rel.as_path())
    }

    /// The notes whose path ends with the pieces `wanted`, comparing the last piece with
    /// what `last` picks out of the name, among the notes whose file is called `stem`
    /// without its extension. In order of path.
    fn matching(
        &self,
        wanted: &[String],
        stem: &str,
        last: impl Fn(&Name) -> String,
    ) -> Vec<&Name> {
        let Some((wanted_last, folders)) = wanted.split_last() else {
            return Vec::new();
        };
        let candidates: Box<dyn Iterator<Item = &Name>> = match self.by_stem.get(stem) {
            Some(indexes) => Box::new(indexes.iter().filter_map(|&index| self.notes.get(index))),
            None => Box::new(std::iter::empty()),
        };
        candidates
            .filter(|name| last(name) == *wanted_last)
            .filter(|name| {
                let own = &name.pieces[..name.pieces.len().saturating_sub(1)];
                own.len() >= folders.len() && own[own.len() - folders.len()..] == *folders
            })
            .collect()
    }

    /// The shortest target that, written in the note at `from`, resolves to the note at
    /// `rel`: its name alone where that is enough, and its path from the top of the
    /// notes folder where another note shares the name. `with_folders` asks for the path
    /// anyway, and `with_extension` for the extension, as a link that was written that
    /// way keeps them.
    pub fn target_for(
        &self,
        from: &Path,
        rel: &Path,
        with_folders: bool,
        with_extension: bool,
    ) -> String {
        let stem = rel
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        let file = rel
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let folders: Vec<String> = rel
            .parent()
            .into_iter()
            .flat_map(|parent| parent.components())
            .map(|piece| piece.as_os_str().to_string_lossy().into_owned())
            .collect();
        let path = |last: &str| {
            let mut pieces = folders.clone();
            pieces.push(last.to_owned());
            pieces.join("/")
        };
        let mut choices = Vec::new();
        if !with_folders && !with_extension {
            choices.push(stem.clone());
        }
        if !with_extension {
            choices.push(path(&stem));
        }
        if !with_folders {
            choices.push(file.clone());
        }
        choices.push(path(&file));
        let last = choices.len() - 1;
        choices
            .into_iter()
            .enumerate()
            .find(|(index, choice)| *index == last || self.resolve(from, choice) == Some(rel))
            .map(|(_, choice)| choice)
            .unwrap_or_default()
    }
}

impl Name {
    fn new(rel: &Path, aliases: Vec<String>) -> Option<Self> {
        let mut pieces: Vec<String> = rel
            .components()
            .map(|piece| fold(&piece.as_os_str().to_string_lossy()))
            .collect();
        let file = pieces.pop()?;
        pieces.push(fold(&rel.file_stem()?.to_string_lossy()));
        Some(Self {
            rel: rel.to_path_buf(),
            pieces,
            file,
            aliases,
        })
    }
}

/// A name as links compare it: lower case, with each run of white space as one space.
pub(crate) fn fold(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn has_note_extension(folded: &str) -> bool {
    strip_note_extension(folded).len() != folded.len()
}

fn strip_note_extension(folded: &str) -> &str {
    [".md", ".markdown"]
        .iter()
        .find_map(|extension| folded.strip_suffix(extension))
        .filter(|stem| !stem.is_empty())
        .unwrap_or(folded)
}

/// Whether a link target is written with folders, and with the extension of `note`, the
/// note it leads to. A title that only ends as an extension does, `[[Russ.MD]]` for the
/// note `Russ.MD.md`, is written without one.
pub(crate) fn written_with(target: &str, note: &Path) -> (bool, bool) {
    let last = target.rsplit('/').next().unwrap_or(target);
    let file = note
        .file_name()
        .map(|file| fold(&file.to_string_lossy()))
        .unwrap_or_default();
    (target.contains('/'), fold(last) == file)
}

// ----- Creating on follow ------------------------------------------------------------------

/// Where following a link to a note that does not exist makes it, and what it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewNote {
    /// The folder inside the notes folder the note is made in.
    pub folder: PathBuf,
    /// The title the note is given; its file name follows from it.
    pub title: String,
    /// The day, when the target is a date: the note made is that day's daily note.
    pub day: Option<Date>,
}

/// The note that following `target` from the note at `from` would make, or `None` when
/// the target names nothing that can be a file.
///
/// A target that is a date as daily notes are named (`2026-12-25`) is that day's daily
/// note. A target with folders is made in those folders, from the top of the notes
/// folder. Any other is made beside the note the link is in; a link in a daily note makes
/// its note in the Inbox, because the daily folder holds only the days. `daily` is the
/// name of that folder.
pub fn new_note(daily: &str, from: &Path, target: &str) -> Option<NewNote> {
    let mut pieces: Vec<&str> = target
        .split('/')
        .map(str::trim)
        .filter(|piece| !piece.is_empty() && *piece != "." && *piece != "..")
        .collect();
    let last = pieces.pop()?;
    // `[[Plan.md]]` asks for the file Plan.md, titled Plan. An ending written any other
    // way is part of the title: `[[Russ.MD]]` asks for a note called Russ.MD.
    let title = [".md", ".markdown"]
        .iter()
        .find_map(|extension| last.strip_suffix(extension))
        .filter(|stem| !stem.trim().is_empty())
        .unwrap_or(last);
    let title = title.trim();
    note::file_stem(title)?;
    let daily_folder = pieces.is_empty()
        || (pieces.len() == 1 && pieces[0].to_lowercase() == daily.to_lowercase());
    if daily_folder && let Some(day) = dates::parse_daily_stem(title) {
        return Some(NewNote {
            folder: PathBuf::from(daily),
            title: title.to_owned(),
            day: Some(day),
        });
    }
    let folder = if pieces.is_empty() {
        if crate::library::daily_date(daily, from).is_some() {
            PathBuf::from(crate::library::INBOX_FOLDER)
        } else {
            from.parent().unwrap_or(Path::new("")).to_path_buf()
        }
    } else {
        pieces
            .iter()
            .filter_map(|piece| note::file_stem(piece))
            .collect()
    };
    Some(NewNote {
        folder,
        title: title.to_owned(),
        day: None,
    })
}

/// Makes the note a followed link asked for and returns its path inside the notes
/// folder. The note holds its title as a heading and an empty line to write on; a daily
/// note is made as daily notes are. If a file of that name is already there it is left
/// exactly as it is, and its path is returned: the link was to that file all along.
pub fn create(root: &Path, new: &NewNote, days: &daily::Days) -> Result<PathBuf> {
    if let Some(day) = new.day {
        daily::ensure(root, days, day)?;
        return Ok(daily::rel(&days.folder, day));
    }
    let stem = note::file_stem(&new.title).ok_or_else(|| Error::Format {
        what: lang::problems::the_link(),
        path: new.folder.join(&new.title),
        detail: lang::problems::it_names_nothing_a_file_can().into(),
    })?;
    let rel = new.folder.join(format!("{stem}.md"));
    let path = vault::resolve(root, &rel)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| Error::io(lang::doing::to_create(), parent, error))?;
    }
    crate::fs::create_atomic(&path, format!("# {}\n\n", new.title).as_bytes())?;
    Ok(rel)
}

// ----- Rewriting ---------------------------------------------------------------------------

/// Notes that have been renamed or moved, and the names before and after.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Renames {
    before: Names,
    after: Names,
    /// Each note's path before and after.
    moved: Vec<(PathBuf, PathBuf)>,
    /// Each folder that was renamed or moved, before and after. Everything in it went
    /// with it, the images as well as the notes.
    folders: Vec<(PathBuf, PathBuf)>,
}

impl Renames {
    /// The change when the notes in `moved` went from the first path of each pair to the
    /// second.
    ///
    /// `names` may have been read before the move or after it. The app learns of a move
    /// when the job that made it ends, and the watcher may or may not have read the
    /// folder again by then, so both are taken: a name that is a note's new path is put
    /// back to its old one before anything is worked out.
    pub fn new(names: Names, moved: Vec<(PathBuf, PathBuf)>) -> Self {
        let moved: Vec<_> = moved.into_iter().filter(|(from, to)| from != to).collect();
        let before = names.before(&moved);
        let after = before.after(&moved);
        Self {
            before,
            after,
            moved,
            folders: Vec::new(),
        }
    }

    /// One note renamed or moved.
    pub fn one(names: Names, from: &Path, to: &Path) -> Self {
        Self::new(names, vec![(from.to_path_buf(), to.to_path_buf())])
    }

    /// The note at `from` made part of the one at `into`, for the addresses that lead to it.
    pub(crate) fn merged(names: &Names, from: &Path, into: &Path) -> Self {
        Self {
            before: names.clone(),
            after: names.without(from),
            moved: vec![(from.to_path_buf(), into.to_path_buf())],
            folders: Vec::new(),
        }
    }

    /// Nothing renamed, for text that is written in another note than it was.
    pub(crate) fn none(names: &Names) -> Self {
        Self {
            before: names.clone(),
            after: names.clone(),
            ..Self::default()
        }
    }

    /// A folder renamed or moved: every note under `from` is now under `to`. As with
    /// [`Renames::new`], `names` may be from before the move or after it.
    pub fn folder(names: Names, from: &Path, to: &Path) -> Self {
        let mut moved: Vec<(PathBuf, PathBuf)> = names
            .rels()
            .filter_map(|rel| {
                if let Ok(rest) = rel.strip_prefix(from) {
                    Some((rel.to_path_buf(), to.join(rest)))
                } else if let Ok(rest) = rel.strip_prefix(to) {
                    Some((from.join(rest), rel.to_path_buf()))
                } else {
                    None
                }
            })
            .collect();
        moved.sort();
        moved.dedup();
        let mut renames = Self::new(names, moved);
        if from != to {
            renames.folders.push((from.to_path_buf(), to.to_path_buf()));
        }
        renames
    }

    /// Whether nothing moved. A folder that holds no notes still counts as a move: a
    /// note elsewhere may show an image that is in it.
    pub fn is_empty(&self) -> bool {
        self.moved.is_empty() && self.folders.is_empty()
    }

    /// The names as they are after the change.
    pub fn names(&self) -> &Names {
        &self.after
    }

    /// Where the note now at `rel` was before the change. A saved link is not among the
    /// names, and is known to have moved by the folder it is in.
    fn was(&self, rel: &Path) -> PathBuf {
        if let Some((from, _)) = self.moved.iter().find(|(_, to)| to == rel) {
            return from.clone();
        }
        self.folders
            .iter()
            .find_map(|(from, to)| Some(from.join(rel.strip_prefix(to).ok()?)))
            .unwrap_or_else(|| rel.to_path_buf())
    }

    /// Where the note that was at `rel` is now.
    pub fn now<'a>(&'a self, rel: &'a Path) -> Cow<'a, Path> {
        if let Some((_, to)) = self.moved.iter().find(|(from, _)| from == rel) {
            return to.into();
        }
        self.folders
            .iter()
            .find_map(|(from, to)| Some(to.join(rel.strip_prefix(from).ok()?).into()))
            .unwrap_or_else(|| rel.into())
    }

    /// Where the file that was at `rel` is now, whether it is a note or anything else in
    /// the notes folder. A note is found whatever the case its path was written in, as
    /// the disk finds it. A file that is not a note moved only if a folder above it did.
    fn file_now(&self, rel: &Path) -> PathBuf {
        let folded = rel.to_string_lossy().to_lowercase();
        if let Some((_, to)) = self
            .moved
            .iter()
            .find(|(from, _)| from.to_string_lossy().to_lowercase() == folded)
        {
            return to.clone();
        }
        for (from, to) in &self.folders {
            if let Ok(rest) = rel.strip_prefix(from) {
                return to.join(rest);
            }
        }
        rel.to_path_buf()
    }

    /// Whether a note was at `rel` before the change, whatever the case it is written in.
    fn was_note(&self, rel: &Path) -> bool {
        self.before.holds(rel)
    }
}

/// The changes that bring the links in the note now at `rel` up to date: each is a range
/// of `text` and what goes in its place, in order. Empty when nothing needs to change.
///
/// A wiki link is rewritten when the note it pointed at before the change is not the
/// note it would point at now. Only the target is replaced: a heading and the shown text
/// stay. A link that pointed at nothing is left as it is.
///
/// An ordinary link or image, `[text](address)` and `![alt](address)`, is rewritten when
/// its address is a path inside the notes folder and that path no longer leads where it
/// led: because the note or the folder it names moved, or because the note it is written
/// in moved and the path starts from somewhere else now. Only the path is replaced; a
/// heading after `#`, a title, and whether the address was written in `<` and `>` stay.
/// Addresses on the web, links by reference, and paths that leave the notes folder are
/// left as they are.
pub fn edits(text: &str, rel: &Path, renames: &Renames) -> Vec<(Range<usize>, String)> {
    if renames.is_empty() {
        return Vec::new();
    }
    let was = renames.was(rel);
    let mut edits = Vec::new();
    for link in find(text) {
        let target = &text[link.target.clone()];
        if target.is_empty() {
            continue;
        }
        let Some(pointed_at) = renames.before.resolve(&was, target) else {
            continue;
        };
        let wanted = renames.now(pointed_at);
        if renames.after.resolve(rel, target) == Some(&*wanted) {
            continue;
        }
        let (with_folders, with_extension) = written_with(target, pointed_at);
        let replacement = renames
            .after
            .target_for(rel, &wanted, with_folders, with_extension);
        if replacement != target {
            edits.push((link.target, replacement));
        }
    }
    edits.extend(address_edits(text, rel, &was, renames));
    edits.sort_by_key(|(range, _)| range.start);
    edits
}

// ----- Ordinary links and images -------------------------------------------------------------

/// The address of one ordinary link or image in a note, `[text](address)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    /// The address as written, in bytes of the note's text, without the `<` and `>` it
    /// may be written in and without a title.
    pub range: Range<usize>,
    /// Written `<like this>`, which lets it hold spaces as they are.
    pub angled: bool,
    /// An image, `![alt](address)`.
    pub image: bool,
    /// Inside a link, as the picture on the card of a web page is:
    /// `[![alt](address)](https://…)`.
    pub linked: bool,
}

/// The addresses of the ordinary links and images in a note, in order. Wiki links,
/// links by reference (`[text][name]`), bare addresses and anything inside code or the
/// front matter are not among them.
pub fn addresses(text: &str) -> Vec<Address> {
    let shift = if text.starts_with('\u{feff}') {
        '\u{feff}'.len_utf8()
    } else {
        0
    };
    let body = &text[shift..];
    if !body.contains("](") {
        return Vec::new();
    }
    let mut found = Vec::new();
    // Links do not nest, but one by reference is a link too.
    let mut in_link = false;
    for (event, range) in Parser::new_ext(body, options()).into_offset_iter() {
        let linked = in_link;
        match event {
            Event::Start(Tag::Link { .. }) => in_link = true,
            Event::End(TagEnd::Link) => in_link = false,
            _ => {}
        }
        let (image, dest_url) = match event {
            Event::Start(Tag::Link {
                link_type: LinkType::Inline,
                dest_url,
                ..
            }) => (false, dest_url),
            Event::Start(Tag::Image {
                link_type: LinkType::Inline,
                dest_url,
                ..
            }) => (true, dest_url),
            _ => continue,
        };
        let written = &body[range.clone()];
        if let Some((within, angled)) = destination(written, &dest_url) {
            let start = shift + range.start;
            found.push(Address {
                range: start + within.start..start + within.end,
                angled,
                image,
                linked,
            });
        }
    }
    found.sort_by_key(|address| address.range.start);
    found.dedup_by(|a, b| a.range == b.range);
    found
}

/// The files in the notes folder that the ordinary images in `text`, the note at `rel`,
/// show, as paths inside the notes folder, each once, in the order they come. Images on
/// the web and addresses that leave the notes folder are not among them.
pub fn images_shown(text: &str, rel: &Path) -> Vec<PathBuf> {
    shown(text, rel, |address| address.image)
}

/// The same without the pictures that are links, which are the cards of web pages and
/// videos: the files that are the user's own.
pub fn files_shown(text: &str, rel: &Path) -> Vec<PathBuf> {
    shown(text, rel, |address| address.image && !address.linked)
}

fn shown(text: &str, rel: &Path, wanted: impl Fn(&Address) -> bool) -> Vec<PathBuf> {
    let mut shown: Vec<PathBuf> = Vec::new();
    for address in addresses(text)
        .into_iter()
        .filter(|address| wanted(address))
    {
        if let Some(file) = file_at(text, rel, &address)
            && !shown.contains(&file)
        {
            shown.push(file);
        }
    }
    shown
}

/// The file in the notes folder that an address in `text`, the note at `rel`, names.
fn file_at(text: &str, rel: &Path, address: &Address) -> Option<PathBuf> {
    let plain = unescaped(&text[address.range.clone()]);
    if plain.is_empty()
        || crate::reading::scheme(&plain).is_some()
        || plain.starts_with("//")
        || plain.contains('\\')
    {
        return None;
    }
    crate::reading::resolve(rel, &plain)
}

/// Where `text`, the note at `rel`, first shows `file`, one of [`files_shown`]: the whole
/// `![name](address)`, in bytes.
pub fn place_of_file(text: &str, rel: &Path, file: &Path) -> Option<Range<usize>> {
    let address = addresses(text).into_iter().find(|address| {
        address.image && !address.linked && file_at(text, rel, address).as_deref() == Some(file)
    })?;
    let start = text[..address.range.start]
        .rfind("![")
        .unwrap_or(address.range.start);
    let end = text[address.range.end..]
        .find(')')
        .map_or(address.range.end, |at| address.range.end + at + 1);
    Some(start..end)
}

/// Where the address is in a link as written, `[text](address "title")`, given the
/// address the parser read from it. The link's text may itself hold brackets, another
/// image or `](`, so each `](` is tried, the last first, until one gives that address.
fn destination(written: &str, dest_url: &str) -> Option<(Range<usize>, bool)> {
    let mut end = written.len();
    while let Some(at) = written[..end].rfind("](") {
        if let Some((range, angled)) = destination_at(written, at + 2)
            && unescaped(&written[range.clone()]) == dest_url
        {
            return Some((range, angled));
        }
        end = at;
    }
    None
}

/// The address that starts at or after `from` in a link as written: up to the first
/// space or the bracket that closes the link, or everything between `<` and `>`.
pub(crate) fn destination_at(written: &str, from: usize) -> Option<(Range<usize>, bool)> {
    let bytes = written.as_bytes();
    let mut start = from;
    while bytes.get(start).is_some_and(u8::is_ascii_whitespace) {
        start += 1;
    }
    if bytes.get(start) == Some(&b'<') {
        let mut at = start + 1;
        while at < bytes.len() {
            match bytes[at] {
                b'\\' => at += 2,
                b'>' => return Some((start + 1..at, true)),
                b'\n' | b'\r' | b'<' => return None,
                _ => at += 1,
            }
        }
        return None;
    }
    let mut depth = 0usize;
    let mut at = start;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' if bytes.get(at + 1).is_some_and(u8::is_ascii_punctuation) => at += 2,
            b'(' => {
                depth += 1;
                at += 1;
            }
            b')' if depth == 0 => break,
            b')' => {
                depth -= 1;
                at += 1;
            }
            byte if byte.is_ascii_whitespace() || byte.is_ascii_control() => break,
            _ => at += 1,
        }
    }
    (at > start).then_some((start..at, false))
}

/// An address without the backslashes that escape punctuation in it.
pub(crate) fn unescaped(written: &str) -> String {
    let mut out = String::with_capacity(written.len());
    let mut characters = written.chars().peekable();
    while let Some(c) = characters.next() {
        if c == '\\' && characters.peek().is_some_and(char::is_ascii_punctuation) {
            continue;
        }
        out.push(c);
    }
    out
}

/// The changes to the ordinary links and images in the note now at `rel`, which was at
/// `was`. See [`edits`].
pub(crate) fn address_edits(
    text: &str,
    rel: &Path,
    was: &Path,
    renames: &Renames,
) -> Vec<(Range<usize>, String)> {
    let mut edits = Vec::new();
    for address in addresses(text) {
        let written = &text[address.range.clone()];
        // A heading or a query after the path stays exactly as it is.
        let cut = written.find(['#', '?']).unwrap_or(written.len());
        let (path, rest) = written.split_at(cut);
        let plain = unescaped(path);
        if plain.is_empty()
            || crate::reading::scheme(&plain).is_some()
            || plain.starts_with("//")
            || plain.contains('\\')
        {
            continue;
        }
        let Some(pointed_at) = crate::reading::resolve(was, &plain) else {
            continue;
        };
        // `[the plan](Project kickoff)` names a note without its extension.
        let without_extension = !address.image
            && pointed_at.extension().is_none()
            && renames.was_note(&pointed_at.with_extension("md"));
        let full = |path: PathBuf| {
            if without_extension {
                path.with_extension("md")
            } else {
                path
            }
        };
        let wanted = renames.file_now(&full(pointed_at));
        if crate::reading::resolve(rel, &plain).map(full).as_deref() == Some(wanted.as_path()) {
            continue;
        }
        let wanted = if without_extension {
            wanted.with_extension("")
        } else {
            wanted
        };
        let mut replacement = if plain.starts_with('/') {
            format!("/{}", write_address(Path::new(""), &wanted, address.angled))
        } else {
            write_address(rel, &wanted, address.angled)
        };
        replacement.push_str(rest);
        if replacement != written {
            edits.push((address.range, replacement));
        }
    }
    edits
}

/// `text`, which is part of the note at `rel`, as the note at `host` needs it to be shown
/// there: its links and pictures lead where they did. Three things that would be taken for
/// the host's own are changed too: a note it shows is a link to that note, a footnote is
/// its mark as written, and a callout is a quotation that begins with its name.
pub fn read_from(text: &str, rel: &Path, host: &Path, names: &Names) -> String {
    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    for link in find(text) {
        if link.embed {
            edits.push((link.range.start..link.range.start + 1, String::new()));
        }
        let target = &text[link.target.clone()];
        let to = if target.is_empty() {
            Some(rel)
        } else {
            names.resolve(rel, target)
        };
        if let Some(to) = to
            && (target.is_empty() || names.resolve(host, target) != Some(to))
        {
            let target = names.target_for(host, to, true, false);
            edits.push((link.target, target));
        }
    }
    edits.extend(carried_edits(text, rel, host));
    let options = options() | Options::ENABLE_GFM;
    for (event, range) in Parser::new_ext(text, options).into_offset_iter() {
        match event {
            Event::FootnoteReference(_) | Event::Start(Tag::FootnoteDefinition(_)) => {
                edits.push((range.start..range.start, "\\".to_owned()));
            }
            Event::Start(Tag::BlockQuote(Some(_))) => {
                let marker = text[range.clone()]
                    .find("[!")
                    .and_then(|open| Some((open, text[range.start + open..].find(']')?)));
                if let Some((open, length)) = marker {
                    let marker = range.start + open..range.start + open + length + 1;
                    if let Some(kind) = crate::callout::Callout::from_marker(&text[marker.clone()])
                    {
                        edits.push((marker, format!("**{}:**", kind.label())));
                    }
                }
            }
            _ => {}
        }
    }
    edited(text, edits)
}

/// `text`, which was written for the note at `rel`, as it is written in the note at `host`:
/// the addresses of its links and pictures lead where they did. Its wiki links, which go by
/// a note's name, are left as they are.
pub fn carried(text: &str, rel: &Path, host: &Path) -> String {
    edited(text, carried_edits(text, rel, host))
}

/// What the addresses of `text`, in the note at `rel`, are to be for the note at `host`.
fn carried_edits(text: &str, rel: &Path, host: &Path) -> Vec<(Range<usize>, String)> {
    if rel.parent() == host.parent() {
        return Vec::new();
    }
    let edit = |address: Address| {
        let written = &text[address.range.clone()];
        let cut = written.find(['#', '?']).unwrap_or(written.len());
        let (path, rest) = written.split_at(cut);
        let plain = unescaped(path);
        // One from the top of the notes folder is the same from anywhere, and one with a
        // word of a template in it is not known yet.
        if plain.is_empty()
            || crate::reading::scheme(&plain).is_some()
            || plain.starts_with('/')
            || plain.contains('\\')
            || plain.contains("{{")
        {
            return None;
        }
        let file = crate::reading::resolve(rel, &plain)?;
        Some((
            address.range,
            write_address(host, &file, address.angled) + rest,
        ))
    };
    addresses(text).into_iter().filter_map(edit).collect()
}

/// `text` with each of the ranges replaced. One that begins inside another is left out.
pub(crate) fn edited(text: &str, mut edits: Vec<(Range<usize>, String)>) -> String {
    edits.sort_by_key(|(range, _)| (range.start, range.end));
    let mut out = String::with_capacity(text.len() + 64);
    let mut copied = 0;
    for (range, with) in edits {
        if range.start < copied {
            continue;
        }
        out.push_str(&text[copied..range.start]);
        out.push_str(&with);
        copied = range.end;
    }
    out.push_str(&text[copied..]);
    out
}

/// The address that names the file at `to` from the note at `from`, as it is written
/// between `<` and `>`, where spaces stay, or bare, where they are `%20`.
pub(crate) fn write_address(from: &Path, to: &Path, angled: bool) -> String {
    let encoded = crate::images::address(from, to);
    if !angled {
        return encoded;
    }
    // Between `<` and `>` everything is itself but those two and a line break.
    let plain = String::from_utf8_lossy(&percent_decoded(&encoded)).into_owned();
    plain.replace('<', "%3C").replace('>', "%3E")
}

fn percent_decoded(address: &str) -> Vec<u8> {
    let bytes = address.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let hex = |at: usize| bytes.get(at).and_then(|byte| (*byte as char).to_digit(16));
        if bytes[index] == b'%'
            && let (Some(high), Some(low)) = (hex(index + 1), hex(index + 2))
        {
            decoded.push((high * 16 + low) as u8);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    decoded
}

/// The text of the note now at `rel` with its links brought up to date, or `None` when
/// none of them needs to change. Everything but the targets and addresses of the links
/// that change is kept byte for byte. See [`edits`].
pub fn rewrite(text: &str, rel: &Path, renames: &Renames) -> Option<String> {
    let edits = edits(text, rel, renames);
    if edits.is_empty() {
        return None;
    }
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    for (range, replacement) in edits {
        out.push_str(&text[copied..range.start]);
        out.push_str(&replacement);
        copied = range.end;
    }
    out.push_str(&text[copied..]);
    Some(out)
}

/// The text of a capture written for the note at `rel`, the one it is being saved into.
///
/// An image pasted into the capture panel or the quick entry box is linked before anyone
/// knows which note the text will go to, so its address is written from the top of the
/// notes folder: `![](assets/2026/12/chart.png)`. Each image address that names a file in
/// `assets/` that way is written here as the note at `rel` needs it,
/// `![](../assets/2026/12/chart.png)` for a note one folder down. Every other address,
/// and everything else in the text, is kept byte for byte.
pub fn assets_for(text: &str, rel: &Path) -> String {
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    for address in addresses(text).into_iter().filter(|address| address.image) {
        let written = &text[address.range.clone()];
        let cut = written.find(['#', '?']).unwrap_or(written.len());
        let (path, rest) = written.split_at(cut);
        let plain = unescaped(path);
        if plain.is_empty()
            || plain.starts_with('/')
            || plain.contains('\\')
            || crate::reading::scheme(&plain).is_some()
        {
            continue;
        }
        // From the top, an address that climbs out of the notes folder resolves to
        // nothing; one that climbs and comes back in was not written by the app.
        if plain.split('/').any(|piece| piece == "..") {
            continue;
        }
        let Some(image) = crate::reading::resolve(Path::new(""), &plain) else {
            continue;
        };
        if !image.starts_with(crate::images::ASSETS_FOLDER) {
            continue;
        }
        out.push_str(&text[copied..address.range.start]);
        out.push_str(&write_address(rel, &image, address.angled));
        out.push_str(rest);
        copied = address.range.end;
    }
    out.push_str(&text[copied..]);
    out
}

/// What became of rewriting the links in the notes folder.
#[derive(Debug, Default)]
pub struct Rewritten {
    /// The notes whose links were changed, by their path inside the notes folder.
    pub changed: Vec<PathBuf>,
    /// The notes that could not be read or written, and why. Each is as it was.
    pub failed: Vec<(PathBuf, Error)>,
}

/// Brings the links in the notes at `rels` up to date on disk after `renames`.
///
/// Each note is read, rewritten and written back with one atomic rename, and only if it
/// still holds what was read, so nothing another program wrote in between is lost; the
/// note is then read again and tried afresh. Front matter, line endings, a byte order
/// mark and a missing final line break all stay as they were, because only the targets
/// of the links are replaced. A note that fails is reported and the rest carry on, so a
/// failure part-way never leaves a note half written.
///
/// `skip` is a note the caller rewrites itself: the one open in the editor, whose unsaved
/// text is not on disk.
pub fn rewrite_on_disk<P: AsRef<Path>>(
    root: &Path,
    rels: impl IntoIterator<Item = P>,
    renames: &Renames,
    skip: Option<&Path>,
) -> Rewritten {
    let mut done = Rewritten::default();
    if renames.is_empty() {
        return done;
    }
    for rel in rels {
        let rel = rel.as_ref();
        if skip == Some(rel) {
            continue;
        }
        match rewrite_note(root, rel, renames) {
            Ok(true) => done.changed.push(rel.to_path_buf()),
            Ok(false) => {}
            Err(error) => done.failed.push((rel.to_path_buf(), error)),
        }
    }
    done
}

fn rewrite_note(root: &Path, rel: &Path, renames: &Renames) -> Result<bool> {
    let path = vault::resolve(root, rel)?;
    for _ in 0..TRIES {
        let contents = crate::library::read_note(&path)?;
        let Some(rewritten) = rewrite(&contents, rel, renames) else {
            return Ok(false);
        };
        match vault::save_note(&path, &rewritten, Some(&contents))? {
            Saved::Written => return Ok(true),
            Saved::Changed { .. } => continue,
        }
    }
    Err(Error::Format {
        what: lang::common::the_note(),
        path,
        detail: lang::problems::it_kept_changing_while_its_links().into(),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use std::fs;

    fn names(rels: &[&str]) -> Names {
        Names::new(rels.iter().map(Path::new))
    }

    #[test]
    fn the_images_a_note_shows_are_found_each_once() {
        let text = "![a](../assets/a.png) ![b](<../assets/b c.png>) ![a again](../assets/a.png)\n\
                    ![web](https://example.com/w.png) [not an image](../assets/x.png)\n\
                    ![from the top](/assets/t.png) ![out](../../out.png)\n\
                    `![in code](../assets/code.png)`\n";
        assert_eq!(
            images_shown(text, Path::new("Work/Plan.md")),
            [
                PathBuf::from("assets/a.png"),
                PathBuf::from("assets/b c.png"),
                PathBuf::from("assets/t.png"),
            ]
        );
    }

    fn targets(text: &str) -> Vec<&str> {
        find(text)
            .iter()
            .map(|link| &text[link.target.clone()])
            .collect()
    }

    #[test]
    fn the_inside_of_a_link_splits_into_target_heading_and_label() {
        assert_eq!(
            parts("Project kickoff"),
            Parts {
                target: "Project kickoff",
                heading: None,
                label: None
            }
        );
        assert_eq!(
            parts(" Kickoff # Agenda | the agenda "),
            Parts {
                target: "Kickoff",
                heading: Some("Agenda"),
                label: Some("the agenda")
            }
        );
        assert_eq!(parts("#Agenda").target, "");
        assert_eq!(parts("#Agenda").heading, Some("Agenda"));
        // A `#` in the shown text is not a heading, and a second bar is shown text.
        assert_eq!(parts("Kickoff|#1 | priority").heading, None);
        assert_eq!(parts("Kickoff|#1 | priority").label, Some("#1 | priority"));
        // In a table the bar is escaped.
        assert_eq!(parts("Kickoff\\|shown").target, "Kickoff");
    }

    #[test]
    fn what_a_link_shows() {
        assert_eq!(parts("Kickoff").shown(), "Kickoff");
        assert_eq!(parts("Kickoff|the kickoff").shown(), "the kickoff");
        assert_eq!(parts("Kickoff#Agenda").shown(), "Kickoff › Agenda");
        assert_eq!(parts("#Agenda").shown(), "Agenda");
        assert_eq!(parts("Work/Kickoff").shown(), "Work/Kickoff");
    }

    #[test]
    fn links_are_found_with_their_ranges() {
        let text = "See [[Kickoff#Agenda|the agenda]] and ![[Diagram]].";
        let links = find(text);
        assert_eq!(links.len(), 2);
        assert_eq!(
            &text[links[0].range.clone()],
            "[[Kickoff#Agenda|the agenda]]"
        );
        assert_eq!(&text[links[0].inner.clone()], "Kickoff#Agenda|the agenda");
        assert_eq!(
            links[0].parts(text),
            Parts {
                target: "Kickoff",
                heading: Some("Agenda"),
                label: Some("the agenda")
            }
        );
        assert!(!links[0].embed);
        assert_eq!(&text[links[1].range.clone()], "![[Diagram]]");
        assert!(links[1].embed);
    }

    #[test]
    fn a_note_is_found_by_its_other_names_after_the_names_of_files() {
        let kick = ["Kick".to_owned(), "AC/DC".to_owned(), "Shed".to_owned()];
        let other = ["kick".to_owned()];
        let names = Names::with_aliases([
            (Path::new("Work/Project kickoff.md"), kick.as_slice()),
            (Path::new("Home/Deep/Other.md"), other.as_slice()),
            (Path::new("Home/Shed.md"), &[]),
        ]);
        let to = |from: &str, target: &str| {
            let found = names.resolve(Path::new(from), target);
            found.map(|rel| rel.to_string_lossy().into_owned())
        };
        assert_eq!(to("A.md", " KICK ").unwrap(), "Work/Project kickoff.md");
        assert_eq!(to("Home/Deep/A.md", "Kick").unwrap(), "Home/Deep/Other.md");
        assert_eq!(to("A.md", "ac/dc").unwrap(), "Work/Project kickoff.md");
        // A file of that name has it, and a folder before another name is no address.
        assert_eq!(to("Work/A.md", "Shed").unwrap(), "Home/Shed.md");
        assert_eq!(to("A.md", "Work/Kick"), None);
    }

    #[test]
    fn a_link_that_shows_another_name_is_one_in_a_table_too() {
        assert_eq!(showing("Kickoff", "The start", false), "Kickoff|The start");
        let row = format!(
            "| A |\n| --- |\n| [[{}]] |\n",
            showing("Kickoff", "The start", true)
        );
        let link = &find(&row)[0];
        assert_eq!(link.parts(&row).target, "Kickoff");
        assert_eq!(link.parts(&row).label, Some("The start"));
        assert!(in_table("> | a | [[") && !in_table("a | [["));
    }

    #[test]
    fn a_link_by_another_name_goes_with_the_note() {
        let kick = ["Kick".to_owned()];
        let names = Names::with_aliases([
            (Path::new("Project kickoff.md"), kick.as_slice()),
            (Path::new("Boiler.md"), &[]),
        ]);
        let text = "See [[Kick]] and [[Boiler]].";
        let said = |from: &str, to: &str| {
            let renames = Renames::one(names.clone(), Path::new(from), Path::new(to));
            rewrite(text, Path::new("Plan.md"), &renames)
        };
        // The name goes with the note, so the link is right as it is.
        assert_eq!(said("Project kickoff.md", "Work/The start.md"), None);
        // Another note has taken it, so the link names the file.
        assert_eq!(
            said("Boiler.md", "Kick.md").unwrap(),
            "See [[Project kickoff]] and [[Kick]]."
        );
    }

    #[test]
    fn nothing_in_code_or_front_matter_is_a_link() {
        let text = "---\nrelated: \"[[Front]]\"\n---\n\n# A [[Heading link]]\n\n\
                    Inline `[[code]]` and [[Real]].\n\n```\n[[fenced]]\n```\n\n\
                    ~~~md\n[[tilde]]\n~~~\n\n    [[indented]]\n\n- [ ] a task with [[Task link]]\n\
                    > quoted [[Quote link]]\n";
        assert_eq!(
            targets(text),
            ["Heading link", "Real", "Task link", "Quote link"]
        );
    }

    #[test]
    fn front_matter_is_still_skipped_behind_a_byte_order_mark() {
        let text = "\u{feff}---\nlink: [[Front]]\n---\nBody [[Real]]\r\n";
        let links = find(text);
        assert_eq!(links.len(), 1);
        assert_eq!(&text[links[0].range.clone()], "[[Real]]");
    }

    #[test]
    fn brackets_that_are_not_links_are_left_alone() {
        for text in [
            "[[]]",
            "[single]",
            "\\[[escaped]]",
            "[[open",
            "[[two\nlines]]",
        ] {
            assert!(find(text).is_empty(), "{text:?}");
        }
        assert!(find("no links here").is_empty());
    }

    #[test]
    fn the_link_at_a_position() {
        let text = "a [[One]] b [[Two]]";
        assert_eq!(at(text, 0), None);
        assert_eq!(at(text, 4).map(|link| link.target), Some(4..7));
        assert_eq!(at(text, 9).map(|link| link.target), Some(4..7));
        assert_eq!(at(text, 14).map(|link| link.target), Some(14..17));
    }

    #[test]
    fn an_unfinished_link_is_being_typed() {
        assert_eq!(typing("See [["), Some(6));
        assert_eq!(typing("See [[Proj"), Some(6));
        assert_eq!(typing("See [[One]] and [[Tw"), Some(18));
        assert_eq!(typing("See [[One]] and"), None);
        assert_eq!(typing("See [[One|sh"), None);
        assert_eq!(typing("See [[One#he"), None);
        assert_eq!(typing("See `[[co"), None);
        assert_eq!(typing("See [single"), None);
    }

    #[test]
    fn a_link_resolves_by_file_name_in_any_folder() {
        let names = names(&[
            "Inbox/Shopping.md",
            "Work/Projects/Project kickoff.md",
            "Daily/2026-12-19.md",
        ]);
        let from = Path::new("Daily/2026-12-19.md");
        assert_eq!(
            names.resolve(from, "Project kickoff"),
            Some(Path::new("Work/Projects/Project kickoff.md"))
        );
        assert_eq!(names.resolve(from, "Nothing"), None);
    }

    #[test]
    fn case_and_white_space_do_not_matter() {
        let names = names(&["Work/Project kickoff.md"]);
        let from = Path::new("Inbox/A.md");
        for target in [
            "project KICKOFF",
            "  Project kickoff  ",
            "Project   kickoff",
            "Project\tkickoff",
            "Project kickoff.md",
            "work/project kickoff",
        ] {
            assert_eq!(
                names.resolve(from, target),
                Some(Path::new("Work/Project kickoff.md")),
                "{target:?}"
            );
        }
        assert_eq!(names.resolve(from, "Projectkickoff"), None);
    }

    #[test]
    fn the_same_file_name_in_two_folders() {
        let names = names(&[
            "Home/Plan.md",
            "Work/Plan.md",
            "Work/Archive/Old/Plan.md",
            "Plan.md",
        ]);
        // The linking note's own folder comes first.
        assert_eq!(
            names.resolve(Path::new("Work/Notes.md"), "Plan"),
            Some(Path::new("Work/Plan.md"))
        );
        assert_eq!(
            names.resolve(Path::new("Home/Notes.md"), "Plan"),
            Some(Path::new("Home/Plan.md"))
        );
        // Then the note nearest the top of the notes folder.
        assert_eq!(
            names.resolve(Path::new("Inbox/Notes.md"), "Plan"),
            Some(Path::new("Plan.md"))
        );
        // Folders narrow it, from any depth.
        assert_eq!(
            names.resolve(Path::new("Inbox/Notes.md"), "Old/Plan"),
            Some(Path::new("Work/Archive/Old/Plan.md"))
        );
        assert_eq!(
            names.resolve(Path::new("Home/Notes.md"), "Work/Plan"),
            Some(Path::new("Work/Plan.md"))
        );
        assert_eq!(
            names.resolve(Path::new("Home/Notes.md"), "Nowhere/Plan"),
            None
        );
    }

    #[test]
    fn two_names_first_by_path_when_nothing_else_tells_them_apart() {
        let names = names(&["B/Plan.md", "A/Plan.md"]);
        assert_eq!(
            names.resolve(Path::new("Inbox/Notes.md"), "Plan"),
            Some(Path::new("A/Plan.md"))
        );
    }

    #[test]
    fn a_heading_and_shown_text_do_not_change_what_a_link_resolves_to() {
        let names = names(&["Work/Kickoff.md"]);
        let text = "[[Kickoff#Agenda|the agenda]]";
        let link = &find(text)[0];
        assert_eq!(
            names.resolve(Path::new("A.md"), link.parts(text).target),
            Some(Path::new("Work/Kickoff.md"))
        );
        // A link to a heading of the same note is the note itself.
        assert_eq!(
            names.resolve(Path::new("Work/Kickoff.md"), ""),
            Some(Path::new("Work/Kickoff.md"))
        );
    }

    #[test]
    fn a_title_with_characters_a_file_name_drops_still_finds_its_note() {
        let names = names(&["Work/Budget 2027.md"]);
        assert_eq!(
            names.resolve(Path::new("A.md"), "Budget: 2027"),
            Some(Path::new("Work/Budget 2027.md"))
        );
    }

    #[test]
    fn a_daily_note_is_linked_by_its_date() {
        let names = names(&["Daily/2026-12-19.md", "Inbox/2026-12-19.md"]);
        // From anywhere else the two share a name, and the first by path wins.
        assert_eq!(
            names.resolve(Path::new("Work/A.md"), "2026-12-19"),
            Some(Path::new("Daily/2026-12-19.md"))
        );
        assert_eq!(
            names.resolve(Path::new("Work/A.md"), "Daily/2026-12-19"),
            Some(Path::new("Daily/2026-12-19.md"))
        );
    }

    #[test]
    fn a_target_written_with_its_extension_names_one_file() {
        let names = names(&["A/Plan.md", "A/Plan.markdown"]);
        assert_eq!(
            names.resolve(Path::new("X.md"), "Plan.markdown"),
            Some(Path::new("A/Plan.markdown"))
        );
        assert_eq!(
            names.resolve(Path::new("X.md"), "Plan.md"),
            Some(Path::new("A/Plan.md"))
        );
    }

    #[test]
    fn a_title_that_ends_as_an_extension_does_is_still_a_title() {
        // The app's own name: `[[Russ.MD]]` is the note Russ.MD.md.
        let one = names(&[
            "russ-md/Russ.MD.md",
            "russ-md/Russ.MD releases.md",
            "Notes.markdown.md",
        ]);
        let from = Path::new("russ-md/Russ.MD releases.md");
        let note = Some(Path::new("russ-md/Russ.MD.md"));
        assert_eq!(one.resolve(from, "Russ.MD"), note);
        assert_eq!(one.resolve(from, "russ.md"), note);
        assert_eq!(one.resolve(from, "russ-md/Russ.MD"), note);
        assert_eq!(one.resolve(from, "Russ.MD.md"), note);
        assert_eq!(
            one.resolve(from, "Notes.markdown"),
            Some(Path::new("Notes.markdown.md"))
        );
        // The shortest link to it is its title.
        assert_eq!(
            one.target_for(from, Path::new("russ-md/Russ.MD.md"), false, false),
            "Russ.MD"
        );

        // A file that the target names with its extension comes first.
        let both = names(&["Russ.md", "russ-md/Russ.MD.md"]);
        assert_eq!(both.resolve(from, "Russ.MD"), Some(Path::new("Russ.md")));
        assert_eq!(
            both.resolve(from, "Russ.MD.md"),
            Some(Path::new("russ-md/Russ.MD.md"))
        );
        assert_eq!(
            both.target_for(from, Path::new("russ-md/Russ.MD.md"), false, false),
            "russ-md/Russ.MD"
        );
    }

    #[test]
    fn the_shortest_target_that_still_finds_the_note() {
        let alone = names(&["Work/Kickoff.md", "Inbox/A.md"]);
        assert_eq!(
            alone.target_for(
                Path::new("Inbox/A.md"),
                Path::new("Work/Kickoff.md"),
                false,
                false
            ),
            "Kickoff"
        );
        assert_eq!(
            alone.target_for(
                Path::new("Inbox/A.md"),
                Path::new("Work/Kickoff.md"),
                true,
                false
            ),
            "Work/Kickoff"
        );
        assert_eq!(
            alone.target_for(
                Path::new("Inbox/A.md"),
                Path::new("Work/Kickoff.md"),
                false,
                true
            ),
            "Kickoff.md"
        );
        let shared = names(&["Work/Kickoff.md", "Home/Kickoff.md", "Home/A.md"]);
        // From Home the bare name is the Home note, so the Work note needs its folder.
        assert_eq!(
            shared.target_for(
                Path::new("Home/A.md"),
                Path::new("Work/Kickoff.md"),
                false,
                false
            ),
            "Work/Kickoff"
        );
        assert_eq!(
            shared.target_for(
                Path::new("Home/A.md"),
                Path::new("Home/Kickoff.md"),
                false,
                false
            ),
            "Kickoff"
        );
    }

    #[test]
    fn the_link_under_the_pointer_is_found_on_its_line() {
        let line = "See [[Kickoff|the plan]] and [[Budget 2027#Totals]].";
        let first = line.find("[[").unwrap_or_default();
        let found =
            |column: usize| on_line(line, column).map(|(range, inner)| (&line[range], inner));
        assert_eq!(
            found(first),
            Some(("[[Kickoff|the plan]]", "Kickoff|the plan"))
        );
        assert_eq!(
            found(first + 10),
            Some(("[[Kickoff|the plan]]", "Kickoff|the plan"))
        );
        // The edge after the closing brackets still counts; the space after does not.
        assert_eq!(
            found(first + 20),
            Some(("[[Kickoff|the plan]]", "Kickoff|the plan"))
        );
        assert_eq!(found(first + 21), None);
        assert_eq!(found(0), None);
        assert_eq!(
            found(line.len() - 3),
            Some(("[[Budget 2027#Totals]]", "Budget 2027#Totals"))
        );
        assert_eq!(on_line("[[ ]] and [[open", 2), None);
        assert_eq!(on_line("[[ ]] and [[open", 14), None);
        assert_eq!(
            on_line("a [[b [[c]] d", 9).map(|(_, inner)| inner),
            Some("c")
        );
    }

    #[test]
    fn a_heading_is_found_by_what_it_says() {
        let text = "# Kickoff\r\n\r\n## The  *Agenda*\r\n\r\n```\n## agenda\n```\n\nRisks\n-----\n";
        let found = heading(text, "the agenda");
        assert_eq!(
            found.clone().map(|range| &text[range]),
            Some("## The  *Agenda*")
        );
        assert_eq!(
            heading(text, "RISKS").map(|range| &text[range]),
            Some("Risks\n-----")
        );
        assert_eq!(heading(text, "Budget"), None);
        assert_eq!(heading(text, ""), None);
        // A heading inside a code block is not one.
        assert_eq!(heading("```\n## agenda\n```\n", "agenda"), None);
    }

    #[test]
    fn where_following_a_missing_link_makes_its_note() {
        let made = |from: &str, target: &str| {
            new_note("Daily", Path::new(from), target).map(|new| (new.folder, new.title))
        };
        assert_eq!(
            made("Work/Projects/Kickoff.md", "Retrospective"),
            Some((PathBuf::from("Work/Projects"), "Retrospective".into()))
        );
        // The daily folder holds only the days.
        assert_eq!(
            made("Daily/2026-12-19.md", "Retrospective"),
            Some((PathBuf::from("Inbox"), "Retrospective".into()))
        );
        assert_eq!(
            made("Top.md", "Retrospective"),
            Some((PathBuf::new(), "Retrospective".into()))
        );
        // Folders in the target are from the top of the notes folder, and cannot climb
        // out of it.
        assert_eq!(
            made("Work/A.md", "../Home/Ideas/Garden.md"),
            Some((PathBuf::from("Home/Ideas"), "Garden".into()))
        );
        assert_eq!(made("Work/A.md", " / "), None);
        assert_eq!(made("Work/A.md", "::"), None);
        // An extension written in lower case names the file; any other ending is part
        // of the title.
        assert_eq!(
            made("Work/A.md", "Plan.md"),
            Some((PathBuf::from("Work"), "Plan".into()))
        );
        assert_eq!(
            made("Work/A.md", "Russ.MD"),
            Some((PathBuf::from("Work"), "Russ.MD".into()))
        );
    }

    #[test]
    fn following_a_link_to_a_title_that_ends_as_an_extension_does_makes_that_note() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let new = new_note("Daily", Path::new("russ-md/Plan.md"), "Russ.MD").unwrap();
        let rel = create(root, &new, &"Daily".into()).unwrap();
        assert_eq!(rel, PathBuf::from("russ-md/Russ.MD.md"));
        assert_eq!(
            fs::read_to_string(root.join(&rel)).unwrap(),
            "# Russ.MD\n\n"
        );
        // Following the same link again finds it, and does not make another.
        let names = names(&["russ-md/Plan.md", "russ-md/Russ.MD.md"]);
        assert_eq!(
            names.resolve(Path::new("russ-md/Plan.md"), "Russ.MD"),
            Some(rel.as_path())
        );
    }

    #[test]
    fn a_link_to_a_date_makes_that_day_s_daily_note() {
        let day = Date::new(2026, 12, 25).unwrap();
        for target in ["2026-12-25", "Daily/2026-12-25", "daily/2026-12-25.md"] {
            let new = new_note("Daily", Path::new("Work/A.md"), target).unwrap();
            assert_eq!(new.day, Some(day), "{target}");
            assert_eq!(new.folder, PathBuf::from("Daily"));
        }
        // In any other folder a date is just a title.
        assert_eq!(
            new_note("Daily", Path::new("Work/A.md"), "Trips/2026-12-25")
                .unwrap()
                .day,
            None
        );

        let dir = tempfile::tempdir().unwrap();
        let new = new_note("Daily", Path::new("Work/A.md"), "2026-12-25").unwrap();
        let rel = create(dir.path(), &new, &"Daily".into()).unwrap();
        assert_eq!(rel, PathBuf::from("Daily/2026-12-25.md"));
        assert_eq!(
            fs::read_to_string(dir.path().join(&rel)).unwrap(),
            daily::new_text(day)
        );
        // And the link now resolves to it.
        let names = names(&["Work/A.md", "Daily/2026-12-25.md"]);
        assert_eq!(
            names.resolve(Path::new("Work/A.md"), "2026-12-25"),
            Some(rel.as_path())
        );
    }

    #[test]
    fn following_a_missing_link_makes_a_note_with_its_title() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let new = new_note(
            "Daily",
            Path::new("Work/Projects/Kickoff.md"),
            "Budget: 2027",
        )
        .unwrap();
        let rel = create(root, &new, &"Daily".into()).unwrap();
        assert_eq!(rel, PathBuf::from("Work/Projects/Budget 2027.md"));
        assert_eq!(
            fs::read_to_string(root.join(&rel)).unwrap(),
            "# Budget: 2027\n\n"
        );
        // The link that made it finds it, and so does its title.
        let names = names(&["Work/Projects/Kickoff.md", "Work/Projects/Budget 2027.md"]);
        assert_eq!(
            names.resolve(Path::new("Work/Projects/Kickoff.md"), "Budget: 2027"),
            Some(rel.as_path())
        );
        assert_eq!(
            note::title(&fs::read_to_string(root.join(&rel)).unwrap()).as_deref(),
            Some("Budget: 2027")
        );

        // A file that is already there is never replaced.
        fs::write(root.join(&rel), "kept").unwrap();
        assert_eq!(create(root, &new, &"Daily".into()).unwrap(), rel);
        assert_eq!(fs::read_to_string(root.join(&rel)).unwrap(), "kept");

        // Nor can a link make a note outside the notes folder or a hidden one.
        let hidden = NewNote {
            folder: PathBuf::from(".git"),
            title: "x".into(),
            day: None,
        };
        assert!(create(root, &hidden, &"Daily".into()).is_err());
    }

    #[test]
    fn a_rename_rewrites_only_the_target() {
        let before = names(&["Work/Kickoff.md", "Inbox/A.md"]);
        let renames = Renames::one(
            before,
            Path::new("Work/Kickoff.md"),
            Path::new("Work/Project kickoff.md"),
        );
        let text = "---\nsee: [[Kickoff]]\n---\r\nSee [[Kickoff]], [[kickoff#Agenda|the agenda]] \
                    and `[[Kickoff]]`.\r\n![[ Kickoff ]] [[Other]]";
        assert_eq!(
            rewrite(text, Path::new("Inbox/A.md"), &renames).as_deref(),
            Some(
                "---\nsee: [[Kickoff]]\n---\r\nSee [[Project kickoff]], \
                 [[Project kickoff#Agenda|the agenda]] and `[[Kickoff]]`.\r\n\
                 ![[ Project kickoff ]] [[Other]]"
            )
        );
        // A note with no link to it is left alone.
        assert_eq!(
            rewrite("[[Other]] text", Path::new("Inbox/A.md"), &renames),
            None
        );
        assert_eq!(rewrite("no links", Path::new("Inbox/A.md"), &renames), None);
    }

    #[test]
    fn a_link_written_with_folders_or_an_extension_keeps_them() {
        let before = names(&["Work/Kickoff.md", "Inbox/A.md"]);
        let renames = Renames::one(
            before,
            Path::new("Work/Kickoff.md"),
            Path::new("Home/Start.md"),
        );
        assert_eq!(
            rewrite(
                "[[Work/Kickoff]] [[Kickoff.md]]",
                Path::new("Inbox/A.md"),
                &renames
            )
            .as_deref(),
            Some("[[Home/Start]] [[Start.md]]")
        );
    }

    #[test]
    fn a_title_that_ends_as_an_extension_does_is_rewritten_as_a_title() {
        let before = names(&["russ-md/Russ.MD.md", "Inbox/A.md"]);
        let renamed = Renames::one(
            before,
            Path::new("russ-md/Russ.MD.md"),
            Path::new("russ-md/Russ.MD app.md"),
        );
        assert_eq!(
            rewrite(
                "[[Russ.MD]] [[Russ.MD.md]]",
                Path::new("Inbox/A.md"),
                &renamed
            )
            .as_deref(),
            Some("[[Russ.MD app]] [[Russ.MD app.md]]")
        );

        // And a note renamed to such a title is linked by it.
        let before = names(&["Notes.md", "Inbox/A.md"]);
        let renamed = Renames::one(before, Path::new("Notes.md"), Path::new("Russ.MD.md"));
        assert_eq!(
            rewrite("[[Notes]]", Path::new("Inbox/A.md"), &renamed).as_deref(),
            Some("[[Russ.MD]]")
        );
    }

    #[test]
    fn a_move_leaves_a_bare_link_alone_unless_it_would_point_elsewhere() {
        let before = names(&["Work/Kickoff.md", "Inbox/A.md"]);
        let moved = Renames::one(
            before,
            Path::new("Work/Kickoff.md"),
            Path::new("Archive/Kickoff.md"),
        );
        assert_eq!(
            rewrite("[[Kickoff]]", Path::new("Inbox/A.md"), &moved),
            None
        );
        assert_eq!(
            rewrite("[[Work/Kickoff]]", Path::new("Inbox/A.md"), &moved).as_deref(),
            Some("[[Archive/Kickoff]]")
        );

        // Two notes share the name; the linking note's own folder decided between them.
        let before = names(&["Work/Plan.md", "Home/Plan.md", "Work/A.md"]);
        let moved = Renames::one(before, Path::new("Work/A.md"), Path::new("Home/A.md"));
        // `A` moved beside the other Plan, so its link needs the folder to stay true.
        assert_eq!(
            rewrite("[[Plan]]", Path::new("Home/A.md"), &moved).as_deref(),
            Some("[[Work/Plan]]")
        );
    }

    #[test]
    fn a_renamed_folder_rewrites_links_written_with_it() {
        let before = names(&["Work/Projects/Kickoff.md", "Work/Projects/Plan.md", "A.md"]);
        let renames = Renames::folder(before, Path::new("Work/Projects"), Path::new("Work/Active"));
        assert_eq!(
            rewrite("[[Projects/Kickoff]] [[Plan]]", Path::new("A.md"), &renames).as_deref(),
            Some("[[Work/Active/Kickoff]] [[Plan]]")
        );
        // A note that moved with the folder keeps its links to its neighbours.
        assert_eq!(
            rewrite("[[Plan]]", Path::new("Work/Active/Kickoff.md"), &renames),
            None
        );
    }

    #[test]
    fn the_names_may_have_been_read_after_the_move() {
        // The watcher read the folder again before the app heard the rename was done.
        let after = names(&["Work/Project kickoff.md", "Inbox/A.md"]);
        let renames = Renames::one(
            after,
            Path::new("Work/Kickoff.md"),
            Path::new("Work/Project kickoff.md"),
        );
        assert_eq!(
            rewrite("[[Kickoff]]", Path::new("Inbox/A.md"), &renames).as_deref(),
            Some("[[Project kickoff]]")
        );
        let after = names(&["Work/Active/Kickoff.md", "A.md"]);
        let renames = Renames::folder(after, Path::new("Work/Projects"), Path::new("Work/Active"));
        assert_eq!(
            rewrite("[[Projects/Kickoff]]", Path::new("A.md"), &renames).as_deref(),
            Some("[[Work/Active/Kickoff]]")
        );
    }

    #[test]
    fn the_changes_are_given_as_ranges_for_an_editor() {
        let renames = Renames::one(
            names(&["Kickoff.md", "A.md"]),
            Path::new("Kickoff.md"),
            Path::new("Start.md"),
        );
        let text = "One [[Kickoff]] two [[Kickoff|k]] [[Other]]";
        assert_eq!(
            edits(text, Path::new("A.md"), &renames),
            [(6..13, "Start".to_owned()), (22..29, "Start".to_owned())]
        );
    }

    #[test]
    fn a_link_to_nothing_is_left_as_written() {
        let before = names(&["Work/Kickoff.md", "A.md"]);
        let renames = Renames::one(
            before,
            Path::new("Work/Kickoff.md"),
            Path::new("Work/Missing.md"),
        );
        // `[[Missing]]` pointed at nothing before; it is not this rename's to touch.
        assert_eq!(
            rewrite("[[Missing]] [[#Top]]", Path::new("A.md"), &renames),
            None
        );
    }

    #[test]
    fn links_are_rewritten_on_disk_and_everything_else_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("Work")).unwrap();
        fs::create_dir_all(root.join("Inbox")).unwrap();
        fs::write(root.join("Work/Project kickoff.md"), "# Project kickoff\n").unwrap();
        // A byte order mark, front matter, CRLF line endings and no final line break.
        let linking = "\u{feff}---\ntags: [a]\n---\r\n# A\r\n\r\nSee [[Kickoff|it]].\r\nEnd";
        fs::write(root.join("Inbox/A.md"), linking).unwrap();
        fs::write(root.join("Inbox/B.md"), "Nothing to change [[Other]]\n").unwrap();
        fs::write(root.join("Inbox/Open.md"), "Open [[Kickoff]]\n").unwrap();

        let before = names(&[
            "Work/Kickoff.md",
            "Inbox/A.md",
            "Inbox/B.md",
            "Inbox/Open.md",
        ]);
        let renames = Renames::one(
            before,
            Path::new("Work/Kickoff.md"),
            Path::new("Work/Project kickoff.md"),
        );
        let done = rewrite_on_disk(
            root,
            ["Inbox/A.md", "Inbox/B.md", "Inbox/Open.md", "Inbox/Gone.md"],
            &renames,
            Some(Path::new("Inbox/Open.md")),
        );
        assert_eq!(done.changed, [PathBuf::from("Inbox/A.md")]);
        assert_eq!(done.failed.len(), 1);
        assert_eq!(done.failed[0].0, PathBuf::from("Inbox/Gone.md"));
        assert_eq!(
            fs::read_to_string(root.join("Inbox/A.md")).unwrap(),
            "\u{feff}---\ntags: [a]\n---\r\n# A\r\n\r\nSee [[Project kickoff|it]].\r\nEnd"
        );
        assert_eq!(
            fs::read_to_string(root.join("Inbox/B.md")).unwrap(),
            "Nothing to change [[Other]]\n"
        );
        // The open note is the caller's to rewrite.
        assert_eq!(
            fs::read_to_string(root.join("Inbox/Open.md")).unwrap(),
            "Open [[Kickoff]]\n"
        );
        // Nothing but the notes is left in the folder.
        let mut left: Vec<_> = fs::read_dir(root.join("Inbox"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(left, ["A.md", "B.md", "Open.md"]);
    }

    #[test]
    fn renaming_back_rewrites_the_links_back() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::write(root.join("A.md"), "See [[Kickoff]].\n").unwrap();
        let before = names(&["Kickoff.md", "A.md"]);
        let there = Renames::one(before, Path::new("Kickoff.md"), Path::new("Start.md"));
        rewrite_on_disk(root, ["A.md"], &there, None);
        assert_eq!(
            fs::read_to_string(root.join("A.md")).unwrap(),
            "See [[Start]].\n"
        );
        let back = Renames::one(
            there.names().clone(),
            Path::new("Start.md"),
            Path::new("Kickoff.md"),
        );
        rewrite_on_disk(root, ["A.md"], &back, None);
        assert_eq!(
            fs::read_to_string(root.join("A.md")).unwrap(),
            "See [[Kickoff]].\n"
        );
    }

    #[test]
    fn a_title_with_a_link_s_marks_in_it_still_leaves_every_link_finding_its_note() {
        // A "Q" typed before a heading's `#` once named the file `Q# Project kickoff.md`,
        // and the rename wrote `[[Q# Project kickoff]]`, a link to the heading "Project
        // kickoff" of a note "Q". Renaming back then found nothing to rewrite.
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("Projects")).unwrap();
        fs::create_dir_all(root.join("Work")).unwrap();
        let mut rel = PathBuf::from("Projects/Project kickoff.md");
        fs::write(root.join(&rel), "# Project kickoff\n").unwrap();
        let linking = ["A.md", "Work/B.md", "C.md"];
        fs::write(
            root.join("A.md"),
            "See [[Project kickoff]], and again [[ Project kickoff ]].\n",
        )
        .unwrap();
        fs::write(
            root.join("Work/B.md"),
            "Agenda: [[Project kickoff#Agenda]]. Also [[project  KICKOFF|the kickoff]].\n",
        )
        .unwrap();
        fs::write(
            root.join("C.md"),
            "From the list: [[Projects/Project kickoff.md]] and ![[Project kickoff]]\n",
        )
        .unwrap();

        for title in [
            "Q# Project kickoff",
            "Project kickoff | draft",
            "Project kickoff ]] notes",
            "[draft] Project kickoff #2",
            "Project kickoff",
        ] {
            fs::write(root.join(&rel), format!("# {title}\n")).unwrap();
            let names =
                Names::of(&crate::library::scan(root, crate::library::Places::default()).unwrap());
            let to = vault::rename_for_title(root, &rel, title)
                .unwrap()
                .unwrap_or_else(|| panic!("{title:?} did not rename the note"));
            let name = to.to_string_lossy().into_owned();
            assert!(!name.contains(['#', '|', '[', ']']), "{name}");
            let renames = Renames::one(names, &rel, &to);
            let done = rewrite_on_disk(root, linking, &renames, None);
            assert!(done.failed.is_empty(), "{:?}", done.failed);
            assert_eq!(done.changed.len(), linking.len(), "{title:?}");
            rel = to;

            // Every link, read back from disk, finds the note under its new name, by the
            // names a fresh scan reads.
            let names =
                Names::of(&crate::library::scan(root, crate::library::Places::default()).unwrap());
            assert_eq!(names.len(), 4);
            for from in linking {
                let text = fs::read_to_string(root.join(from)).unwrap();
                let links = find(&text);
                assert_eq!(links.len(), 2, "{title:?}: {text}");
                for link in &links {
                    let target = &text[link.target.clone()];
                    assert_eq!(
                        names.resolve(Path::new(from), target),
                        Some(rel.as_path()),
                        "{title:?}: {text}"
                    );
                }
            }
        }

        assert_eq!(rel, Path::new("Projects/Project kickoff.md"));
        assert_eq!(
            fs::read_to_string(root.join("A.md")).unwrap(),
            "See [[Project kickoff]], and again [[ Project kickoff ]].\n"
        );
        // A heading and shown text stay; only the target was ever replaced.
        assert_eq!(
            fs::read_to_string(root.join("Work/B.md")).unwrap(),
            "Agenda: [[Project kickoff#Agenda]]. Also [[Project kickoff|the kickoff]].\n"
        );
        assert_eq!(
            fs::read_to_string(root.join("C.md")).unwrap(),
            "From the list: [[Projects/Project kickoff.md]] and ![[Project kickoff]]\n"
        );
    }

    // ----- Ordinary links and images ---------------------------------------------------------

    fn written(text: &str) -> Vec<&str> {
        addresses(text)
            .iter()
            .map(|address| &text[address.range.clone()])
            .collect()
    }

    #[test]
    fn the_addresses_of_ordinary_links_and_images_are_found() {
        let text = "See [the plan](Work/Plan.md#Goals \"A title\"), ![a chart](<../assets/my chart.png>) \
                    and [![badge](a.png)](b.md). Also [a (b)](c\\).md) and [x](d(e).md).";
        assert_eq!(
            written(text),
            [
                "Work/Plan.md#Goals",
                "../assets/my chart.png",
                "a.png",
                "b.md",
                "c\\).md",
                "d(e).md"
            ]
        );
        let found = addresses(text);
        assert!(!found[0].image && !found[0].angled);
        assert!(found[1].image && found[1].angled);
        assert!(found[2].image);
        assert!(!found[3].image);
    }

    #[test]
    fn what_is_not_an_ordinary_link_has_no_address() {
        let text = "---\nlink: [a](b.md)\n---\n`[a](b.md)` and [[Wiki]] and [by name][ref] and \
                    <https://example.com>\n\n```\n[a](b.md)\n```\n\n[ref]: c.md\n";
        assert_eq!(written(text), Vec::<&str>::new());
        // Behind a byte order mark the positions are still the note's.
        let text = "\u{feff}# T\n\n![x](a.png)\n";
        let found = addresses(text);
        assert_eq!(&text[found[0].range.clone()], "a.png");
    }

    #[test]
    fn a_note_that_moves_folder_keeps_its_images_and_links() {
        let before = names(&["Work/Plan.md", "Work/Other.md", "Home/List.md"]);
        let renames = Renames::one(
            before,
            Path::new("Work/Plan.md"),
            Path::new("Home/Trips/Plan.md"),
        );
        let text = "![chart](../assets/chart.png) and ![local](pictures/a%20b.png) and \
                    [other](Other.md#Notes) and [list](../Home/List.md) and \
                    [web](https://example.com/a.png) and [top](#Top) and [mail](mailto:a@example.com)\n";
        assert_eq!(
            rewrite(text, Path::new("Home/Trips/Plan.md"), &renames).unwrap(),
            "![chart](../../assets/chart.png) and ![local](../../Work/pictures/a%20b.png) and \
             [other](../../Work/Other.md#Notes) and [list](../List.md) and \
             [web](https://example.com/a.png) and [top](#Top) and [mail](mailto:a@example.com)\n"
        );
    }

    #[test]
    fn a_rename_in_the_same_folder_leaves_the_note_s_own_addresses_alone() {
        let before = names(&["Work/Plan.md", "Work/Other.md"]);
        let renames = Renames::one(
            before,
            Path::new("Work/Plan.md"),
            Path::new("Work/Roadmap.md"),
        );
        let text = "![chart](../assets/chart.png) [other](Other.md)\n";
        assert_eq!(rewrite(text, Path::new("Work/Roadmap.md"), &renames), None);
    }

    #[test]
    fn a_link_to_a_note_that_moved_follows_it() {
        let before = names(&["Work/Plan.md", "Inbox/A.md", "B.md"]);
        let renames = Renames::one(
            before,
            Path::new("Work/Plan.md"),
            Path::new("Home/Roadmap.md"),
        );
        assert_eq!(
            rewrite(
                "[plan](../Work/Plan.md#Goals \"The plan\") [again](<../Work/Plan.md>) [root](/Work/Plan.md)\n",
                Path::new("Inbox/A.md"),
                &renames
            )
            .unwrap(),
            "[plan](../Home/Roadmap.md#Goals \"The plan\") [again](<../Home/Roadmap.md>) [root](/Home/Roadmap.md)\n"
        );
        // A link written without the extension keeps going without it, and the case the
        // path was written in does not stop it being found.
        assert_eq!(
            rewrite("[plan](work/plan)\n", Path::new("B.md"), &renames).unwrap(),
            "[plan](Home/Roadmap)\n"
        );
        // A link to some other note is left exactly as it is.
        assert_eq!(
            rewrite("[a](Inbox/A.md)\n", Path::new("B.md"), &renames),
            None
        );
    }

    #[test]
    fn a_name_with_spaces_is_written_as_the_link_was() {
        let before = names(&["Plan.md", "A.md"]);
        let renames = Renames::one(before, Path::new("Plan.md"), Path::new("Work/The plan.md"));
        assert_eq!(
            rewrite("[p](Plan.md) [q](<Plan.md>)\n", Path::new("A.md"), &renames).unwrap(),
            "[p](Work/The%20plan.md) [q](<Work/The plan.md>)\n"
        );
    }

    #[test]
    fn a_renamed_folder_takes_its_images_with_it() {
        let before = names(&["Work/Plan.md", "Inbox/A.md"]);
        let renames = Renames::folder(before, Path::new("Work"), Path::new("Projects/Work"));
        // A note outside the folder that shows an image inside it.
        assert_eq!(
            rewrite(
                "![p](../Work/pictures/a.png) [plan](../Work/Plan.md)\n",
                Path::new("Inbox/A.md"),
                &renames
            )
            .unwrap(),
            "![p](../Projects/Work/pictures/a.png) [plan](../Projects/Work/Plan.md)\n"
        );
        // The note inside it: what went with it still has the same address, and what
        // stayed behind is one folder further away.
        assert_eq!(
            rewrite(
                "![p](pictures/a.png) ![c](../assets/chart.png) [a](../Inbox/A.md)\n",
                Path::new("Projects/Work/Plan.md"),
                &renames
            )
            .unwrap(),
            "![p](pictures/a.png) ![c](../../assets/chart.png) [a](../../Inbox/A.md)\n"
        );
    }

    #[test]
    fn a_folder_of_images_alone_still_counts_as_a_move() {
        let before = names(&["A.md"]);
        let renames = Renames::folder(before, Path::new("pictures"), Path::new("img"));
        assert!(!renames.is_empty());
        assert_eq!(
            rewrite("![p](pictures/a.png)\n", Path::new("A.md"), &renames).unwrap(),
            "![p](img/a.png)\n"
        );
    }

    #[test]
    fn an_address_that_leaves_the_notes_folder_is_left_alone() {
        let before = names(&["Work/Plan.md"]);
        let renames = Renames::one(before, Path::new("Work/Plan.md"), Path::new("Plan.md"));
        assert_eq!(
            rewrite(
                "![x](../../elsewhere/a.png) ![y](file:///tmp/a.png)\n",
                Path::new("Plan.md"),
                &renames
            ),
            None
        );
    }

    #[test]
    fn wiki_links_and_addresses_are_rewritten_together_in_order() {
        let before = names(&["Work/Plan.md", "Work/Kickoff.md", "A.md"]);
        let renames = Renames::new(
            before,
            vec![
                (PathBuf::from("Work/Plan.md"), PathBuf::from("Home/Plan.md")),
                (
                    PathBuf::from("Work/Kickoff.md"),
                    PathBuf::from("Work/Start.md"),
                ),
            ],
        );
        let text = "![c](../assets/c.png) then [[Kickoff]] then [k](Kickoff.md)\n";
        let edits = edits(text, Path::new("Home/Plan.md"), &renames);
        assert!(
            edits
                .windows(2)
                .all(|pair| pair[0].0.end <= pair[1].0.start)
        );
        assert_eq!(
            rewrite(text, Path::new("Home/Plan.md"), &renames).unwrap(),
            "![c](../assets/c.png) then [[Start]] then [k](../Work/Start.md)\n"
        );
    }

    #[test]
    fn addresses_are_rewritten_on_disk_and_everything_else_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("Home")).unwrap();
        // The note has just moved up a folder; its image is in `assets` at the top.
        fs::write(
            root.join("Home/Plan.md"),
            "\u{feff}---\nimage: ../../assets/c.png\n---\r\n# Plan\r\n\r\n![c](../../assets/c.png)\r\nEnd",
        )
        .unwrap();
        let before = names(&["Work/2026/Plan.md"]);
        let renames = Renames::one(
            before,
            Path::new("Work/2026/Plan.md"),
            Path::new("Home/Plan.md"),
        );
        let done = rewrite_on_disk(root, ["Home/Plan.md"], &renames, None);
        assert_eq!(done.changed, [PathBuf::from("Home/Plan.md")]);
        // The front matter, the line endings, the byte order mark and the missing last
        // line break are all as they were.
        assert_eq!(
            fs::read_to_string(root.join("Home/Plan.md")).unwrap(),
            "\u{feff}---\nimage: ../../assets/c.png\n---\r\n# Plan\r\n\r\n![c](../assets/c.png)\r\nEnd"
        );
    }

    #[test]
    fn a_link_to_a_date_follows_the_folder_named_for_the_days() {
        let day = Date::new(2026, 12, 25).unwrap();
        for target in ["2026-12-25", "Journal/2026-12-25", "journal/2026-12-25.md"] {
            let new = new_note("Journal", Path::new("Work/A.md"), target).unwrap();
            assert_eq!(new.day, Some(day), "{target}");
            assert_eq!(new.folder, PathBuf::from("Journal"));
        }
        // `Daily` is then a folder like any other.
        let other = new_note("Journal", Path::new("Work/A.md"), "Daily/2026-12-25").unwrap();
        assert_eq!(other.day, None);
        assert_eq!(other.folder, PathBuf::from("Daily"));
        // A link in a daily note makes its note in the Inbox.
        let from_day = new_note("Journal", Path::new("Journal/2026-12-19.md"), "Retro").unwrap();
        assert_eq!(from_day.folder, PathBuf::from("Inbox"));

        let dir = tempfile::tempdir().unwrap();
        let new = new_note("Journal", Path::new("Work/A.md"), "2026-12-25").unwrap();
        let rel = create(dir.path(), &new, &"Journal".into()).unwrap();
        assert_eq!(rel, PathBuf::from("Journal/2026-12-25.md"));
        assert_eq!(
            fs::read_to_string(dir.path().join(&rel)).unwrap(),
            daily::new_text(day)
        );
    }

    #[test]
    fn a_pasted_image_is_linked_for_the_note_the_capture_goes_into() {
        let typed = "Look at this\n\n![](assets/2026/12/20261220-101500.png)\n";
        let daily = Path::new("Daily/2026-12-20.md");
        assert_eq!(
            assets_for(typed, daily),
            "Look at this\n\n![](../assets/2026/12/20261220-101500.png)\n"
        );
        // A note at the top of the folder takes the address as it is.
        assert_eq!(assets_for(typed, Path::new("Note.md")), typed);
        // A daily folder further down climbs further.
        assert_eq!(
            assets_for(typed, Path::new("Journal/Days/2026-12-20.md")),
            "Look at this\n\n![](../../assets/2026/12/20261220-101500.png)\n"
        );
    }

    #[test]
    fn a_captured_image_keeps_its_alt_spaces_and_angles() {
        let typed =
            "- [ ] ![a chart](assets/2026/12/my%20chart.png) and ![b](<assets/2026/12/b c.png>)";
        assert_eq!(
            assets_for(typed, Path::new("Inbox/Note.md")),
            "- [ ] ![a chart](../assets/2026/12/my%20chart.png) and ![b](<../assets/2026/12/b c.png>)"
        );
    }

    #[test]
    fn only_images_in_assets_from_the_top_are_rewritten_in_a_capture() {
        let typed = concat!(
            "[a note](Projects/Plan.md) ",
            "[a file](assets/2026/12/a.png) ",
            "![web](https://example.com/a.png) ",
            "![rooted](/assets/2026/12/a.png) ",
            "![already](../assets/2026/12/a.png) ",
            "![elsewhere](Pictures/a.png) ",
            "`![code](assets/2026/12/a.png)`",
        );
        assert_eq!(assets_for(typed, Path::new("Inbox/Note.md")), typed);
    }
}

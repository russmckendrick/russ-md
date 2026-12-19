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

use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};

use pulldown_cmark::{Event, LinkType, Options, Parser, Tag};

use crate::library::Library;
use crate::vault::{self, Saved};
use crate::{Error, Result, note};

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

/// The wiki link the position `offset` is inside or at the edge of, if any.
pub fn at(text: &str, offset: usize) -> Option<WikiLink> {
    find(text)
        .into_iter()
        .find(|link| link.range.start <= offset && offset <= link.range.end)
}

fn options() -> Options {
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

// ----- Resolving ---------------------------------------------------------------------------

/// The names a link can resolve to: every note in the notes folder, by its path.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Names {
    notes: Vec<Name>,
    by_stem: HashMap<String, Vec<usize>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Name {
    rel: PathBuf,
    /// The path's pieces, folded, the last one without its extension.
    pieces: Vec<String>,
    /// The file name with its extension, folded.
    file: String,
}

impl Names {
    /// The names of the notes at these paths inside the notes folder.
    pub fn new<P: AsRef<Path>>(rels: impl IntoIterator<Item = P>) -> Self {
        let mut notes: Vec<Name> = rels
            .into_iter()
            .filter_map(|rel| Name::new(rel.as_ref()))
            .collect();
        notes.sort_by(|a, b| a.pieces.cmp(&b.pieces).then_with(|| a.rel.cmp(&b.rel)));
        notes.dedup_by(|a, b| a.rel == b.rel);
        let mut by_stem: HashMap<String, Vec<usize>> = HashMap::new();
        for (index, name) in notes.iter().enumerate() {
            if let Some(stem) = name.pieces.last() {
                by_stem.entry(stem.clone()).or_default().push(index);
            }
        }
        Self { notes, by_stem }
    }

    /// The names of every note a scan found.
    pub fn of(library: &Library) -> Self {
        Self::new(library.notes.iter().map(|note| note.rel.as_path()))
    }

    /// The same names after some notes moved: each pair is a note's path before and after.
    pub fn after(&self, moved: &[(PathBuf, PathBuf)]) -> Self {
        Self::new(self.notes.iter().map(|name| {
            moved
                .iter()
                .find(|(from, _)| *from == name.rel)
                .map_or(name.rel.as_path(), |(_, to)| to.as_path())
        }))
    }

    /// Every note's path inside the notes folder, in order of path.
    pub fn rels(&self) -> impl Iterator<Item = &Path> {
        self.notes.iter().map(|name| name.rel.as_path())
    }

    pub fn len(&self) -> usize {
        self.notes.len()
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
    /// When more than one note has the name, the one chosen is, in order: for a target
    /// with folders, the note at exactly that path from the top of the notes folder; a
    /// note in the linking note's own folder; the note nearest the top of the notes
    /// folder; and then the first by path. An empty target is the linking note itself.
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
        // A target written with its extension names one file exactly.
        let named_file = has_note_extension(last);
        let found = if named_file {
            self.matching(&wanted, |name| &name.file)
        } else {
            self.matching(&wanted, |name| name.pieces.last().unwrap_or(&name.file))
        };
        let found = if found.is_empty() && wanted.len() == 1 && !named_file {
            // `[[Budget: 2027]]` is the note whose file is `Budget 2027.md`.
            match note::file_stem(target).map(|stem| fold(&stem)) {
                Some(stem) if stem != *last => {
                    self.matching(&[stem], |name| name.pieces.last().unwrap_or(&name.file))
                }
                _ => found,
            }
        } else {
            found
        };
        let folder = from.parent().unwrap_or(Path::new(""));
        found
            .into_iter()
            .min_by_key(|name| {
                (
                    wanted.len() > 1 && name.pieces.len() != wanted.len(),
                    name.rel.parent().unwrap_or(Path::new("")) != folder,
                    name.pieces.len(),
                )
            })
            .map(|name| name.rel.as_path())
    }

    /// The notes whose path ends with the pieces `wanted`, comparing the last piece with
    /// what `last` picks out of the name. In order of path.
    fn matching(&self, wanted: &[String], last: impl Fn(&Name) -> &String) -> Vec<&Name> {
        let Some((wanted_last, folders)) = wanted.split_last() else {
            return Vec::new();
        };
        let candidates: Box<dyn Iterator<Item = &Name>> = match self
            .by_stem
            .get(strip_note_extension(wanted_last))
        {
            Some(indexes) => Box::new(indexes.iter().filter_map(|&index| self.notes.get(index))),
            None => Box::new(std::iter::empty()),
        };
        candidates
            .filter(|name| last(name) == wanted_last)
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
    fn new(rel: &Path) -> Option<Self> {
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
        })
    }
}

/// A name as links compare it: lower case, with each run of white space as one space.
fn fold(name: &str) -> String {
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

/// Whether a link target is written with folders, and with an extension.
fn written_with(target: &str) -> (bool, bool) {
    (target.contains('/'), has_note_extension(&fold(target)))
}

// ----- Creating on follow ------------------------------------------------------------------

/// Where following a link to a note that does not exist makes it, and what it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewNote {
    /// The folder inside the notes folder the note is made in.
    pub folder: PathBuf,
    /// The title the note is given; its file name follows from it.
    pub title: String,
}

/// The note that following `target` from the note at `from` would make, or `None` when
/// the target names nothing that can be a file.
///
/// A target with folders is made in those folders, from the top of the notes folder. Any
/// other is made beside the note the link is in; a link in a daily note makes its note in
/// the Inbox, because the daily folder holds only the days.
pub fn new_note(from: &Path, target: &str) -> Option<NewNote> {
    let mut pieces: Vec<&str> = target
        .split('/')
        .map(str::trim)
        .filter(|piece| !piece.is_empty() && *piece != "." && *piece != "..")
        .collect();
    let last = pieces.pop()?;
    let folded = fold(last);
    let title = if has_note_extension(&folded) {
        &last[..last.len() - (folded.len() - strip_note_extension(&folded).len())]
    } else {
        last
    };
    let title = title.trim();
    note::file_stem(title)?;
    let folder = if pieces.is_empty() {
        if crate::library::daily_date(from).is_some() {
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
    })
}

// ----- Rewriting ---------------------------------------------------------------------------

/// Notes that have been renamed or moved, and the names before and after.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Renames {
    before: Names,
    after: Names,
    /// Each note's path before and after.
    moved: Vec<(PathBuf, PathBuf)>,
}

impl Renames {
    /// The change from `before`, when the notes in `moved` went from the first path of
    /// each pair to the second.
    pub fn new(before: Names, moved: Vec<(PathBuf, PathBuf)>) -> Self {
        let moved: Vec<_> = moved.into_iter().filter(|(from, to)| from != to).collect();
        let after = before.after(&moved);
        Self {
            before,
            after,
            moved,
        }
    }

    /// One note renamed or moved.
    pub fn one(before: Names, from: &Path, to: &Path) -> Self {
        Self::new(before, vec![(from.to_path_buf(), to.to_path_buf())])
    }

    /// A folder renamed or moved: every note under `from` is now under `to`.
    pub fn folder(before: Names, from: &Path, to: &Path) -> Self {
        let moved = before
            .rels()
            .filter_map(|rel| {
                let rest = rel.strip_prefix(from).ok()?;
                Some((rel.to_path_buf(), to.join(rest)))
            })
            .collect();
        Self::new(before, moved)
    }

    pub fn is_empty(&self) -> bool {
        self.moved.is_empty()
    }

    /// The names as they are after the change.
    pub fn names(&self) -> &Names {
        &self.after
    }

    /// Where the note now at `rel` was before the change.
    fn was(&self, rel: &Path) -> PathBuf {
        self.moved
            .iter()
            .find(|(_, to)| to == rel)
            .map_or_else(|| rel.to_path_buf(), |(from, _)| from.clone())
    }

    /// Where the note that was at `rel` is now.
    pub fn now<'a>(&'a self, rel: &'a Path) -> &'a Path {
        self.moved
            .iter()
            .find(|(from, _)| from == rel)
            .map_or(rel, |(_, to)| to.as_path())
    }
}

/// The text of the note now at `rel` with its wiki links brought up to date, or `None`
/// when none of them needs to change.
///
/// A link is rewritten when the note it pointed at before the change is not the note it
/// would point at now. Only the target is replaced: a heading and the shown text stay,
/// and so does everything else in the note, byte for byte. A link that pointed at nothing
/// is left as it is.
pub fn rewrite(text: &str, rel: &Path, renames: &Renames) -> Option<String> {
    if renames.is_empty() {
        return None;
    }
    let was = renames.was(rel);
    let mut out = String::new();
    let mut copied = 0;
    for link in find(text) {
        let target = &text[link.target.clone()];
        if target.is_empty() {
            continue;
        }
        let Some(pointed_at) = renames.before.resolve(&was, target) else {
            continue;
        };
        let wanted = renames.now(pointed_at);
        if renames.after.resolve(rel, target) == Some(wanted) {
            continue;
        }
        let (with_folders, with_extension) = written_with(target);
        let replacement = renames
            .after
            .target_for(rel, wanted, with_folders, with_extension);
        out.push_str(&text[copied..link.target.start]);
        out.push_str(&replacement);
        copied = link.target.end;
    }
    if copied == 0 {
        return None;
    }
    out.push_str(&text[copied..]);
    (out != text).then_some(out)
}

/// What became of rewriting the links in the notes folder.
#[derive(Debug, Default)]
pub struct Rewritten {
    /// The notes whose links were changed, by their path inside the notes folder.
    pub changed: Vec<PathBuf>,
    /// The notes that could not be read or written, and why. Each is as it was.
    pub failed: Vec<(PathBuf, Error)>,
}

/// Brings the wiki links in the notes at `rels` up to date on disk after `renames`.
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
        what: "the note",
        path,
        detail: "it kept changing while its links were being updated".into(),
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
    fn where_following_a_missing_link_makes_its_note() {
        assert_eq!(
            new_note(Path::new("Work/Projects/Kickoff.md"), "Retrospective"),
            Some(NewNote {
                folder: PathBuf::from("Work/Projects"),
                title: "Retrospective".into()
            })
        );
        // The daily folder holds only the days.
        assert_eq!(
            new_note(Path::new("Daily/2026-12-19.md"), "Retrospective"),
            Some(NewNote {
                folder: PathBuf::from("Inbox"),
                title: "Retrospective".into()
            })
        );
        assert_eq!(
            new_note(Path::new("Top.md"), "Retrospective").map(|new| new.folder),
            Some(PathBuf::new())
        );
        // Folders in the target are from the top of the notes folder, and cannot climb
        // out of it.
        assert_eq!(
            new_note(Path::new("Work/A.md"), "../Home/Ideas/Garden.md"),
            Some(NewNote {
                folder: PathBuf::from("Home/Ideas"),
                title: "Garden".into()
            })
        );
        assert_eq!(new_note(Path::new("Work/A.md"), " / "), None);
        assert_eq!(new_note(Path::new("Work/A.md"), "::"), None);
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
}

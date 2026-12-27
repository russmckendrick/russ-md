//! Links brought in from somewhere else (the plan, section 3.31).
//!
//! Two kinds of file are read. One is the bookmarks file every browser exports, which
//! Raindrop, Pocket and Pinboard write too: a web page of nested lists, known as the
//! Netscape format. The other is a table of comma-separated values with a column for the
//! address, which is Raindrop's other export. Its columns are found by their names, so one
//! that is missing, or new, does no harm.
//!
//! Folders become collections. An address that is saved already, or is in the file twice, is
//! brought once. No site is asked for anything: what the file says is what the link has.

use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::dates::{self, LocalTime};
use crate::library::SavedLink;
use crate::link::{self, Change, New};
use crate::{Error, Result, lang, note, page, tags};

/// The largest file that is read. A bookmarks file with a picture in every entry for tens of
/// thousands of pages is smaller.
const LARGEST: u64 = 200 * 1024 * 1024;
/// The most folders deep a collection is made. Those further in go in the last of them.
const DEEPEST: usize = 6;

/// A link in the file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bookmark {
    pub address: String,
    pub title: String,
    /// What the page says it is about.
    pub about: String,
    /// What the user wrote about it.
    pub words: String,
    /// The folders it is in, the outermost first.
    pub folders: Vec<String>,
    pub tags: Vec<String>,
    pub highlights: Vec<String>,
    pub saved: Option<LocalTime>,
}

/// What a file has in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bookmarks {
    links: Vec<Bookmark>,
    /// How many entries are not pages on the web, such as a script or a file on a disk.
    pub not_web: usize,
}

/// What an import would do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Amount {
    pub links: usize,
    pub collections: usize,
    pub tags: usize,
    /// Those that are saved already.
    pub saved: usize,
    /// Those whose address is in the file before.
    pub twice: usize,
}

/// What an import did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Done {
    pub links: usize,
    pub collections: usize,
    /// What was not brought, and why.
    pub problems: Vec<String>,
}

impl Bookmarks {
    /// Reads the file at `path`.
    pub fn open(path: &Path) -> Result<Bookmarks> {
        let refuse = |detail: &str| Error::Format {
            what: lang::importing::the_bookmarks(),
            path: path.to_path_buf(),
            detail: detail.to_owned(),
        };
        let size = std::fs::metadata(path)
            .map_err(|error| Error::io(lang::doing::to_read(), path, error))?
            .len();
        if size > LARGEST {
            return Err(refuse(lang::importing::it_is_too_large_to_be()));
        }
        let bytes =
            std::fs::read(path).map_err(|error| Error::io(lang::doing::to_read(), path, error))?;
        // It can as well be a table, which does not begin as a page does.
        let text = page::decode_file(&bytes)
            .ok_or_else(|| refuse(lang::importing::it_is_not_a_file_of()))?;
        read(&text).ok_or_else(|| refuse(lang::importing::there_are_no_links_in_it()))
    }

    /// The links that would be brought, with the collection each would go in.
    fn wanted<'a>(
        &'a self,
        existing: &[SavedLink],
        by_folder: bool,
    ) -> (Vec<(&'a Bookmark, PathBuf)>, Amount) {
        let mut amount = Amount::default();
        let have: HashSet<String> = existing
            .iter()
            .filter(|link| !link.cloud)
            .map(|link| link::key(&link.page.address))
            .collect();
        let mut seen = HashSet::new();
        let mut names = BTreeSet::new();
        let mut folders = BTreeSet::new();
        let mut wanted = Vec::new();
        for link in &self.links {
            let key = link::key(&link.address);
            if have.contains(&key) {
                amount.saved += 1;
                continue;
            }
            if !seen.insert(key) {
                amount.twice += 1;
                continue;
            }
            names.extend(link.tags.iter().map(|tag| tags::key(tag)));
            let folder = if by_folder {
                collection(&link.folders)
            } else {
                PathBuf::new()
            };
            folders.extend(
                folder
                    .ancestors()
                    .filter(|folder| !folder.as_os_str().is_empty())
                    .map(Path::to_path_buf),
            );
            wanted.push((link, folder));
        }
        amount.links = wanted.len();
        amount.collections = folders.len();
        amount.tags = names.len();
        (wanted, amount)
    }

    /// What an import would do now.
    pub fn amount(&self, existing: &[SavedLink], by_folder: bool) -> Amount {
        self.wanted(existing, by_folder).1
    }

    /// Whether any of the links is in a folder.
    pub fn has_folders(&self) -> bool {
        self.links.iter().any(|link| !link.folders.is_empty())
    }

    /// Makes the links in the links folder, `folder` inside the notes folder at `root`. One
    /// whose file does not say when it was saved is saved `now`. `written` is told how many
    /// have been done after each.
    pub fn import(
        &self,
        root: &Path,
        folder: &Path,
        existing: &[SavedLink],
        by_folder: bool,
        now: LocalTime,
        written: &dyn Fn(usize),
    ) -> Done {
        let (wanted, amount) = self.wanted(existing, by_folder);
        let mut done = Done {
            collections: amount.collections,
            ..Done::default()
        };
        for (at, (bookmark, within)) in wanted.into_iter().enumerate() {
            match bookmark.make(root, &folder.join(within), now) {
                Ok(()) => done.links += 1,
                Err(error) => done.problems.push(format!("{}: {error}", bookmark.named())),
            }
            written(at + 1);
        }
        done
    }
}

impl Bookmark {
    fn named(&self) -> &str {
        if self.title.is_empty() {
            &self.address
        } else {
            &self.title
        }
    }

    fn make(&self, root: &Path, folder: &Path, now: LocalTime) -> Result<()> {
        let new = New {
            address: self.address.clone(),
            title: self.title.clone(),
            by: link::by_of(
                &page::host(&self.address).unwrap_or_default(),
                &page::one_line(&self.about),
            ),
            picture: None,
            tags: self.tags.clone(),
            words: self.words.clone(),
        };
        let rel = link::create(root, folder, &new, self.saved.unwrap_or(now))?;
        for passage in &self.highlights {
            link::change(root, &rel, &Change::Highlight(passage.clone()))?;
        }
        Ok(())
    }
}

/// The collection for a link in these folders, inside the links folder. A name that a folder
/// cannot have is made into one that it can, and one with nothing left is passed over.
fn collection(folders: &[String]) -> PathBuf {
    folders
        .iter()
        .filter_map(|name| note::file_stem(name))
        .take(DEEPEST)
        .collect()
}

/// What the text of a file has in it. `None` when there are no links in it.
fn read(text: &str) -> Option<Bookmarks> {
    let found = match text.trim_start().starts_with('<') {
        true => from_html(text),
        false => from_table(text)?,
    };
    let mut bookmarks = Bookmarks::default();
    for mut link in found {
        let Some(address) = web(&link.address) else {
            bookmarks.not_web += 1;
            continue;
        };
        link.address = address;
        link.title = page::one_line(&link.title);
        link.tags = link.tags.iter().filter_map(|tag| tag_name(tag)).collect();
        link.tags.dedup();
        bookmarks.links.push(link);
    }
    (!bookmarks.links.is_empty() || bookmarks.not_web > 0).then_some(bookmarks)
}

/// An address that is written whole and is a page on the web.
fn web(address: &str) -> Option<String> {
    let start = address.get(..8).unwrap_or(address).to_ascii_lowercase();
    (start.starts_with("https://") || start.starts_with("http://"))
        .then(|| link::address(address).ok())
        .flatten()
}

/// A tag as it can be written in a note: `machine learning` is `machine-learning`.
fn tag_name(tag: &str) -> Option<String> {
    let name = tag
        .trim()
        .trim_start_matches('#')
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("-");
    let name: String = name
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '/'))
        .collect();
    let name = name.trim_matches('/').to_owned();
    tags::is_name(&name).then_some(name)
}

/// A time as a file gives it: seconds since 1970, or thousandths or millionths of one, or
/// written out as `2024-05-01T09:30:00.000Z`.
fn time(written: &str) -> Option<LocalTime> {
    let written = written.trim();
    if let Ok(count) = written.parse::<u64>() {
        let seconds = match count {
            0 => return None,
            1..100_000_000_000 => count,
            100_000_000_000..100_000_000_000_000 => count / 1_000,
            _ => count / 1_000_000,
        };
        return dates::local(SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(seconds))?);
    }
    let when: jiff::Timestamp = written.parse().ok()?;
    let seconds = u64::try_from(when.as_second()).ok()?;
    dates::local(SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(seconds))?)
}

// ----- The bookmarks file of a browser ---------------------------------------------------

/// The links in a bookmarks file. It is a list, `<DL>`, of links, `<DT><A>`, and folders,
/// `<DT><H3>`, each folder with a list of its own after it. Nothing in it is closed but the
/// lists, the links and the names.
fn from_html(text: &str) -> Vec<Bookmark> {
    let mut links: Vec<Bookmark> = Vec::new();
    // The folders open now, one for each list; one that has no name is not a folder.
    let mut open: Vec<Option<String>> = Vec::new();
    let mut next: Option<String> = None;
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        rest = &rest[at + 1..];
        if let Some(after) = rest.strip_prefix("!--") {
            rest = after.split_once("-->").map_or("", |(_, after)| after);
            continue;
        }
        let end = rest
            .find(|c: char| c.is_whitespace() || c == '>')
            .unwrap_or(rest.len());
        let name = rest[..end].to_ascii_lowercase();
        let (attributes, after) = page::attributes(&rest[end..]);
        let value = |wanted: &str| {
            attributes
                .iter()
                .find(|(name, _)| name == wanted)
                .map(|(_, value)| value.as_str())
        };
        rest = after;
        match name.as_str() {
            "dl" => open.push(next.take()),
            "/dl" => {
                open.pop();
            }
            "h3" => {
                let (words, after) = up_to(rest, &["</h3"]);
                rest = after;
                // The bar and the menu are places in the browser and not folders of the
                // user's.
                let own = value("personal_toolbar_folder").is_none()
                    && value("unfiled_bookmarks_folder").is_none();
                next = Some(plain(words)).filter(|name| own && !name.is_empty());
            }
            "a" => {
                let (words, after) = up_to(rest, &["</a"]);
                rest = after;
                links.push(Bookmark {
                    address: value("href").unwrap_or_default().trim().to_owned(),
                    title: plain(words),
                    folders: open.iter().flatten().cloned().collect(),
                    tags: value("tags")
                        .unwrap_or_default()
                        .split(',')
                        .map(str::to_owned)
                        .collect(),
                    saved: value("add_date").and_then(time),
                    ..Bookmark::default()
                });
            }
            "dd" => {
                // What the user wrote about the link before it. A folder can have one too.
                let (words, after) = up_to(rest, &["<dt", "<dl", "</dl", "<dd"]);
                rest = after;
                if next.is_none()
                    && let Some(link) = links.last_mut()
                {
                    link.words = lines(words);
                }
            }
            _ => {}
        }
    }
    links
}

/// The text before the first of the tags in `ends`, and what is from that on.
fn up_to<'a>(text: &'a str, ends: &[&str]) -> (&'a str, &'a str) {
    // Looked for from tag to tag, so that a file with an unclosed one is still read once.
    let mut at = 0;
    while let Some(found) = text[at..].find('<') {
        at += found;
        let here = &text.as_bytes()[at..];
        if ends.iter().any(|end| {
            here.len() >= end.len() && here[..end.len()].eq_ignore_ascii_case(end.as_bytes())
        }) {
            return text.split_at(at);
        }
        at += 1;
    }
    (text, "")
}

/// Words without the tags among them, on one line.
fn plain(words: &str) -> String {
    page::one_line(&lines(words))
}

/// Words without the tags among them. `<br>` begins a line.
fn lines(words: &str) -> String {
    let mut out = String::with_capacity(words.len());
    let mut rest = words;
    while let Some((before, after)) = rest.split_once('<') {
        out.push_str(before);
        let Some((tag, after)) = after.split_once('>') else {
            // A `<` that begins no tag is a character like any other.
            out.push('<');
            rest = after;
            continue;
        };
        if tag.trim_end_matches(['/', ' ']).eq_ignore_ascii_case("br") {
            out.push('\n');
        }
        rest = after;
    }
    out.push_str(rest);
    page::decoded(&out).trim().to_owned()
}

// ----- A table ---------------------------------------------------------------------------

/// The links in a table of comma-separated values. `None` when no column is for the address.
fn from_table(text: &str) -> Option<Vec<Bookmark>> {
    let mut rows = rows(text.trim_start_matches('\u{feff}')).into_iter();
    let head: Vec<String> = rows
        .next()?
        .iter()
        .map(|name| name.trim().to_lowercase())
        .collect();
    let column = |names: &[&str]| {
        names
            .iter()
            .find_map(|name| head.iter().position(|head| head == name))
    };
    let address = column(&["url", "link", "address", "href"])?;
    let title = column(&["title", "name"]);
    let about = column(&["excerpt", "description"]);
    let words = column(&["note", "notes"]);
    let folder = column(&["folder", "collection"]);
    let tags = column(&["tags", "tag"]);
    let created = column(&["created", "added", "time_added", "date"]);
    let highlights = column(&["highlights"]);
    let links = rows
        .filter(|row| row.iter().any(|cell| !cell.trim().is_empty()))
        .map(|row| {
            let cell = |column: Option<usize>| {
                column
                    .and_then(|column| row.get(column))
                    .map(|cell| cell.trim())
                    .unwrap_or_default()
            };
            Bookmark {
                address: cell(Some(address)).to_owned(),
                title: cell(title).to_owned(),
                about: cell(about).to_owned(),
                words: cell(words).to_owned(),
                folders: cell(folder)
                    .split('/')
                    .map(|name| name.trim().to_owned())
                    // Where Raindrop has what is in no collection.
                    .filter(|name| !name.is_empty() && name != "Unsorted")
                    .collect(),
                tags: cell(tags).split([',', '|']).map(str::to_owned).collect(),
                highlights: passages(cell(highlights)),
                saved: time(cell(created)),
            }
        })
        .collect();
    Some(links)
}

/// The passages in a cell of highlights: those with an empty line between them. How Raindrop
/// writes them is not documented, so a name before one is taken off and nothing else is.
fn passages(cell: &str) -> Vec<String> {
    cell.replace("\r\n", "\n")
        .split("\n\n")
        .map(|passage| {
            let passage = passage.trim();
            passage
                .strip_prefix("Highlight:")
                .unwrap_or(passage)
                .trim()
                .to_owned()
        })
        .filter(|passage| !passage.is_empty())
        .collect()
}

/// The rows of a table. A cell in quotes can have commas and lines in it, and a quote in one
/// is written twice.
fn rows(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cell.push('"');
                chars.next();
            }
            '"' if quoted => quoted = false,
            '"' if cell.is_empty() => quoted = true,
            ',' if !quoted => row.push(std::mem::take(&mut cell)),
            '\r' if !quoted && chars.peek() == Some(&'\n') => {}
            '\n' if !quoted => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows
}

#[cfg(test)]
mod tests {
    use std::error::Error as Any;

    use super::*;
    use crate::library::{self, Places};

    const BROWSER: &str = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
<!-- This is an automatically generated file.
     It will be read and overwritten. <DT><A HREF="https://no.example/">No</A> -->
<META HTTP-EQUIV="Content-Type" CONTENT="text/html; charset=UTF-8">
<TITLE>Bookmarks</TITLE>
<H1>Bookmarks</H1>
<DL><p>
    <DT><H3 ADD_DATE="1700000000" PERSONAL_TOOLBAR_FOLDER="true">Bookmarks bar</H3>
    <DL><p>
        <DT><A HREF="https://one.example/a?b=1&amp;c=2" ADD_DATE="1700000000" ICON="data:image/png;base64,AAAA">One &amp; only</A>
        <DT><H3>Design</H3>
        <DL><p>
            <DT><A HREF="https://two.example/" TAGS="type,machine learning,123">Two</A>
            <DD>Read this <again
            <DT><H3>Type / faces</H3>
            <DD>About the folder
            <DL><p>
                <DT><A HREF="https://three.example/">Three</A>
            </DL><p>
        </DL><p>
        <DT><A HREF="javascript:alert(1)">Script</A>
        <DT><A HREF="http://www.one.example/a?b=1&amp;c=2">One again</A>
    </DL><p>
    <DT><A HREF="https://four.example/">Four</A>
</DL><p>
"#;

    const TABLE: &str = "\u{feff}id,title,note,excerpt,url,folder,tags,created,cover,highlights,favorite\r\n\
        1,\"Setting, \"\"well\"\"\",\"Two\nlines\",About type,https://a.example/,Reading / Type,\"type, web design\",2024-05-01T09:30:00.000Z,,\"One passage\n\nHighlight: Another\",false\r\n\
        2,,,,https://b.example/,Unsorted,,,,,true\r\n\
        3,A file,,,file:///etc/hosts,Unsorted,,,,,false\r\n";

    fn bookmarks(text: &str) -> std::result::Result<Bookmarks, Box<dyn Any>> {
        Ok(read(text).ok_or("no links")?)
    }

    #[test]
    fn a_browser_s_bookmarks_are_read_with_their_folders() -> std::result::Result<(), Box<dyn Any>>
    {
        let found = bookmarks(BROWSER)?;
        let seen: Vec<(&str, &str, String)> = found
            .links
            .iter()
            .map(|link| {
                (
                    link.title.as_str(),
                    link.address.as_str(),
                    link.folders.join(">"),
                )
            })
            .collect();
        assert_eq!(
            seen,
            [
                ("One & only", "https://one.example/a?b=1&c=2", String::new()),
                ("Two", "https://two.example/", "Design".to_owned()),
                (
                    "Three",
                    "https://three.example/",
                    "Design>Type / faces".to_owned()
                ),
                (
                    "One again",
                    "http://www.one.example/a?b=1&c=2",
                    String::new()
                ),
                ("Four", "https://four.example/", String::new()),
            ]
        );
        assert_eq!(found.not_web, 1);
        assert_eq!(found.links[1].tags, ["type", "machine-learning"]);
        assert_eq!(found.links[1].words, "Read this <again");
        assert_eq!(found.links[2].words, "");
        assert!(found.links[0].saved.is_some());
        assert_eq!(
            found.amount(&[], true),
            Amount {
                links: 4,
                collections: 2,
                tags: 2,
                saved: 0,
                twice: 1
            }
        );
        Ok(())
    }

    #[test]
    fn a_table_is_read_by_the_names_of_its_columns() -> std::result::Result<(), Box<dyn Any>> {
        let found = bookmarks(TABLE)?;
        assert_eq!(found.links.len(), 2);
        assert_eq!(found.not_web, 1);
        let one = &found.links[0];
        assert_eq!(one.title, "Setting, \"well\"");
        assert_eq!(one.words, "Two\nlines");
        assert_eq!(one.about, "About type");
        assert_eq!(one.folders, ["Reading", "Type"]);
        assert_eq!(one.tags, ["type", "web-design"]);
        assert_eq!(one.highlights, ["One passage", "Another"]);
        assert!(one.saved.is_some());
        assert!(found.links[1].folders.is_empty());
        // The columns Raindrop asks of a file made by hand.
        let own = bookmarks(
            "folder,url,title,note,tags,created\n\"a/b\",http://google.com,Google,\"Note\",\"search, app\",1629980125\n",
        )?;
        assert_eq!(own.links[0].folders, ["a", "b"]);
        assert!(own.links[0].saved.is_some());
        Ok(())
    }

    #[test]
    fn a_file_with_no_links_is_said_to_have_none() {
        for text in [
            "",
            "# A note\n\nWords, with a comma",
            "<html><p>Hello",
            "a,b\n1,2",
        ] {
            assert_eq!(read(text), None, "{text}");
        }
        // Cut short, it is read as far as it goes.
        for cut in 0..BROWSER.len() {
            if BROWSER.is_char_boundary(cut) {
                read(&BROWSER[..cut]);
            }
        }
        for cut in 0..TABLE.len() {
            if TABLE.is_char_boundary(cut) {
                read(&TABLE[..cut]);
            }
        }
    }

    #[test]
    fn a_time_is_read_however_it_is_written() {
        let seconds = time("1700000000");
        assert!(seconds.is_some());
        assert_eq!(time("1700000000000"), seconds);
        assert_eq!(time("1700000000000000"), seconds);
        assert_eq!(time("2023-11-14T22:13:20Z"), seconds);
        assert_eq!(time("0"), None);
        assert_eq!(time("yesterday"), None);
    }

    #[test]
    fn links_are_made_in_their_collections_and_once() -> std::result::Result<(), Box<dyn Any>> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let places = Places {
            daily: "Daily",
            links: "Links",
            templates: "Templates",
        };
        let now = LocalTime {
            date: jiff::civil::date(2026, 12, 25),
            hour: 9,
            minute: 5,
        };
        let links = Path::new("Links");
        let counted = std::cell::Cell::new(0);
        let done = bookmarks(TABLE)?.import(root, links, &[], true, now, &|at| counted.set(at));
        assert_eq!((done.links, done.collections, counted.get()), (2, 2, 2));
        assert!(done.problems.is_empty(), "{:?}", done.problems);

        let library = library::scan(root, places)?;
        let mut rels: Vec<_> = library.links.iter().map(|link| link.rel.clone()).collect();
        rels.sort();
        assert_eq!(
            rels,
            [
                PathBuf::from("Links/Reading/Type/Setting, \"well\".md"),
                PathBuf::from("Links/b.example.md"),
            ]
        );
        let one = library
            .links
            .iter()
            .find(|link| link.page.address == "https://a.example/")
            .ok_or("not there")?;
        assert_eq!(one.page.title, "Setting, \"well\"");
        assert_eq!(one.page.about, "About type");
        assert_eq!(one.page.words, "Two\nlines");
        assert_eq!(one.page.tags, ["type", "web-design"]);
        assert_eq!(one.page.highlights, ["One passage", "Another"]);

        // Again, there is nothing to bring; and without the folders all are in one place.
        let again = bookmarks(TABLE)?.amount(&library.links, true);
        assert_eq!((again.links, again.saved), (0, 2));
        let flat = bookmarks(BROWSER)?;
        assert_eq!(flat.amount(&library.links, false).collections, 0);
        flat.import(root, links, &library.links, false, now, &|_| {});
        assert!(root.join("Links/Three.md").is_file());
        // A folder's name that is not one for a folder is made into one.
        flat.import(root, links, &[], true, now, &|_| {});
        assert_eq!(library::scan(root, places)?.collections.len(), 2);
        Ok(())
    }
}

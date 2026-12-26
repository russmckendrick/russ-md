//! The files a markdown file from elsewhere takes with it into the notes folder (the plan,
//! section 3.35): the pictures it shows, in markdown or in HTML, and the documents it
//! links to. Each is copied into `assets/`, as a file dropped on a note is, and the
//! address that names it is rewritten. Nothing else in the text is changed.
//!
//! The file came from somewhere else and may name anything, and the notes folder may be
//! synced and read by AI assistants. So only what is inside the folder the file's images
//! are looked for in ([`outside::base`]) is copied, after links are resolved, and never a
//! hidden file. A link to another note is left as it was written.

use std::collections::HashMap;
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};

use jiff::civil::Date;
use pulldown_cmark::{Event, Parser, Tag};

use crate::attachment::{self, Sort};
use crate::html::{self, Piece};
use crate::{images, links, outside, reading};

/// An address in the text that may name a file.
struct Reference {
    /// Where it is written.
    range: Range<usize>,
    /// What it says, with the marks of the text it is in taken out.
    address: String,
    /// It is shown in the note, and not only linked to.
    shown: bool,
    /// Written `<like this>` in markdown.
    angled: bool,
}

/// `text`, the file at `from`, as the note in `folder` should say it, with the files it
/// names copied into the notes folder at `root`. Also the addresses of the files that are
/// there but were not copied.
pub(crate) fn carry(
    root: &Path,
    from: &Path,
    folder: &Path,
    text: &str,
    date: Date,
) -> (String, Vec<String>) {
    let base = outside::base(from);
    let (Ok(inside), Some(beside)) = (from.strip_prefix(&base), from.parent()) else {
        return (text.to_owned(), Vec::new());
    };
    // The note's name does not come into an address, only the folder it is in.
    let note = folder.join("note.md");
    let mut copied: HashMap<PathBuf, Option<PathBuf>> = HashMap::new();
    let mut left = Vec::new();
    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    for reference in references(text) {
        let written = &text[reference.range.clone()];
        let address = reference.address.trim();
        // What follows `#` or `?` is not part of the file's name, and stays.
        let path = address.split(['#', '?']).next().unwrap_or_default();
        if path.is_empty()
            || reading::scheme(address).is_some()
            || address.starts_with("//")
            || address.contains('\\')
        {
            continue;
        }
        let file = match reading::resolve(inside, path) {
            Some(rel) => base.join(rel),
            // It climbs out of the folder.
            None => beside.join(reading::percent_decode(path)),
        };
        if !file.is_file() || !wanted(&file, reference.shown) {
            continue;
        }
        let rel = copied
            .entry(file.clone())
            .or_insert_with(|| {
                let allowed = allowed(&base, &file)?;
                images::add_file(root, date, &allowed)
                    .ok()
                    .map(|added| added.rel)
            })
            .clone();
        let Some(rel) = rel else {
            if !left.iter().any(|one| one == path) {
                left.push(path.to_owned());
            }
            continue;
        };
        let end = written.find(['#', '?']).unwrap_or(written.len());
        edits.push((
            reference.range.start..reference.range.start + end,
            links::write_address(&note, &rel, reference.angled),
        ));
    }

    edits.sort_by_key(|(range, _)| range.start);
    let mut out = String::with_capacity(text.len() + 64);
    let mut done = 0;
    for (range, with) in edits {
        if range.start >= done {
            out.push_str(&text[done..range.start]);
            out.push_str(&with);
            done = range.end;
        }
    }
    out.push_str(&text[done..]);
    (out, left)
}

/// Whether the file is one that goes with a note. A picture, or whatever else the note
/// shows, does; a link takes a document or a recording, and not another note, a page or a
/// file of code.
fn wanted(file: &Path, shown: bool) -> bool {
    let Some(name) = file.file_name().map(|name| name.to_string_lossy()) else {
        return false;
    };
    let extension = file.extension().map(|one| one.to_string_lossy());
    let Some(extension) = extension else {
        return false;
    };
    if reading::is_markdown(&extension) {
        return false;
    }
    shown
        || images::Kind::of_name(&name).is_some()
        || matches!(
            attachment::describe(&name).0,
            Sort::Text | Sort::Sheet | Sort::Archive | Sort::Audio | Sort::Video
        )
}

/// The file with its links resolved, if it may be copied: it is in `base`, and nothing
/// from there down to it is hidden unless it is a picture, as one in `.github` is.
fn allowed(base: &Path, file: &Path) -> Option<PathBuf> {
    let base = fs::canonicalize(base).ok()?;
    let file = fs::canonicalize(file).ok()?;
    let inside = file.strip_prefix(&base).ok()?;
    let hidden = |name: &std::ffi::OsStr| name.to_string_lossy().starts_with('.');
    let name = inside.file_name()?;
    if hidden(name) || inside.iter().any(|part| part == ".git") {
        return None;
    }
    let picture = images::Kind::of_name(&name.to_string_lossy()).is_some();
    if !picture && inside.iter().any(hidden) {
        return None;
    }
    Some(file)
}

/// Every address in the text that may name a file, in markdown and in HTML. Code is left
/// alone.
fn references(text: &str) -> Vec<Reference> {
    let mut found: Vec<Reference> = links::addresses(text)
        .into_iter()
        .map(|address| Reference {
            address: links::unescaped(&text[address.range.clone()]),
            range: address.range,
            shown: address.image,
            angled: address.angled,
        })
        .collect();

    let shift = if text.starts_with('\u{feff}') {
        '\u{feff}'.len_utf8()
    } else {
        0
    };
    let body = &text[shift..];
    let parser = Parser::new_ext(body, links::options());
    // `[name]: address`, for links and images written by reference.
    for (_, definition) in parser.reference_definitions().iter() {
        let written = &body[definition.span.clone()];
        let Some(colon) = written.find("]:") else {
            continue;
        };
        if let Some((within, angled)) = links::destination_at(written, colon + 2) {
            let start = shift + definition.span.start;
            let range = start + within.start..start + within.end;
            found.push(Reference {
                address: links::unescaped(&text[range.clone()]),
                range,
                shown: false,
                angled,
            });
        }
    }
    for (event, range) in parser.into_offset_iter() {
        if matches!(event, Event::Start(Tag::HtmlBlock) | Event::InlineHtml(_)) {
            let start = shift + range.start;
            in_html(&body[range], start, &mut found);
        }
    }
    found
}

/// The addresses in the tags of `html`, which begins at `start` in the note.
fn in_html(html: &str, start: usize, found: &mut Vec<Reference>) {
    for piece in html::pieces(html) {
        let Piece::Tag(tag) = piece else {
            continue;
        };
        if tag.closing {
            continue;
        }
        let mut add = |within: Range<usize>, shown: bool| {
            if !within.is_empty() {
                found.push(Reference {
                    address: html[within.clone()].replace("&amp;", "&"),
                    range: start + within.start..start + within.end,
                    shown,
                    angled: false,
                });
            }
        };
        match tag.name.as_str() {
            "img" | "source" | "video" | "audio" => {
                for name in ["src", "poster"] {
                    if let Some(value) = tag.value(name) {
                        add(value, true);
                    }
                }
                if let Some(value) = tag.value("srcset") {
                    for address in candidates(&html[value.clone()]) {
                        add(value.start + address.start..value.start + address.end, true);
                    }
                }
            }
            "a" => {
                if let Some(value) = tag.value("href") {
                    add(value, false);
                }
            }
            _ => {}
        }
    }
}

/// Where each address is in a `srcset`: a list, each with the size it is for.
fn candidates(set: &str) -> Vec<Range<usize>> {
    // A picture written into the address has commas of its own.
    if set.trim_start().starts_with("data:") {
        return Vec::new();
    }
    let mut found = Vec::new();
    let mut at = 0;
    for candidate in set.split(',') {
        let from = at + (candidate.len() - candidate.trim_start().len());
        if let Some(address) = candidate.split_whitespace().next() {
            found.push(from..from + address.len());
        }
        at += candidate.len() + 1;
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nnot really";

    fn put(root: &Path, rel: &str, bytes: &[u8]) {
        let path = root.join(rel);
        let folder = path
            .parent()
            .unwrap_or_else(|| panic!("no folder for {rel}"));
        fs::create_dir_all(folder).unwrap_or_else(|error| panic!("{error}"));
        fs::write(path, bytes).unwrap_or_else(|error| panic!("{error}"));
    }

    fn folder() -> tempfile::TempDir {
        tempfile::tempdir().unwrap_or_else(|error| panic!("{error}"))
    }

    fn date() -> Date {
        jiff::civil::date(2026, 12, 26)
    }

    #[test]
    fn pictures_and_documents_go_with_the_note_and_nothing_else_changes() {
        let (notes, away) = (folder(), folder());
        let (root, project) = (notes.path(), away.path());
        fs::create_dir(project.join(".git")).unwrap_or_else(|error| panic!("{error}"));
        for rel in ["docs/one.png", "docs/two words.png", ".github/logo.png"] {
            put(project, rel, PNG);
        }
        put(project, "docs/dark.png", b"\x89PNG\r\n\x1a\ndark");
        put(project, "docs/spec.pdf", b"%PDF-1.7");
        put(project, "docs/other.md", b"# Other\n");
        put(project, "LICENSE", b"MIT");
        let text = "<div align=\"center\">\r\n<picture>\r\n  <source media=\"x\" srcset=\"docs/dark.png 2x, docs/one.png\">\r\n  <img src=\"docs/one.png?raw=true\">\r\n</picture>\r\n</div>\r\n\r\n![a](<docs/two words.png> \"T\") ![b](.github/logo.png)\r\n[spec](docs/spec.pdf#page=2) [other](docs/other.md) [licence](LICENSE)\r\n[web](https://a.com/x.png) [c][ref] `![d](docs/one.png)`\r\n\r\n[ref]: docs/one.png\r\n";
        put(project, "README.md", text.as_bytes());

        let (said, left) = carry(
            root,
            &project.join("README.md"),
            Path::new("Inbox"),
            text,
            date(),
        );
        assert!(left.is_empty(), "{left:?}");
        let expected = text
            .replace(
                "docs/dark.png 2x, docs/one.png\"",
                "../assets/2026/12/dark.png 2x, ../assets/2026/12/one.png\"",
            )
            .replace("docs/one.png?raw", "../assets/2026/12/one.png?raw")
            .replace("<docs/two words.png>", "<../assets/2026/12/two words.png>")
            .replace(".github/logo.png", "../assets/2026/12/logo.png")
            .replace("docs/spec.pdf#", "../assets/2026/12/spec.pdf#")
            .replace("[ref]: docs/one.png", "[ref]: ../assets/2026/12/one.png");
        assert_eq!(said, expected);
        for name in [
            "one.png",
            "dark.png",
            "two words.png",
            "logo.png",
            "spec.pdf",
        ] {
            assert!(root.join("assets/2026/12").join(name).is_file(), "{name}");
        }
        assert!(!root.join("assets/2026/12/other.md").exists());
    }

    #[test]
    fn nothing_outside_the_folder_or_hidden_is_taken() {
        let (notes, away) = (folder(), folder());
        let (root, outer) = (notes.path(), away.path());
        put(outer, "secret.pdf", b"%PDF-1.7");
        put(outer, "project/.env.txt", b"KEY=1");
        put(outer, "project/.private/plan.pdf", b"%PDF-1.7");
        put(outer, "project/fake.png", b"not a picture");
        std::os::unix::fs::symlink(outer.join("secret.pdf"), outer.join("project/linked.pdf"))
            .unwrap_or_else(|error| panic!("{error}"));
        let text = "[a](../secret.pdf) [b](linked.pdf) ![c](.env.txt) [d](.private/plan.pdf)\n![e](fake.png) ![gone](gone.png)\n";

        let (said, left) = carry(
            root,
            &outer.join("project/README.md"),
            Path::new("Inbox"),
            text,
            date(),
        );
        assert_eq!(said, text);
        assert_eq!(
            left,
            [
                "../secret.pdf",
                "linked.pdf",
                ".env.txt",
                ".private/plan.pdf",
                "fake.png"
            ]
        );
        assert!(!root.join("assets").exists());
    }
}

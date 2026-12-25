//! Bear's own markdown, rewritten as the markdown Russ.MD reads.
//!
//! Most of a Bear note is ordinary markdown and is kept byte for byte. What changes:
//!
//! | Bear | Here |
//! |------|------|
//! | `==highlight==` | the same, unless Russ.MD would not read it as one: then `<mark>highlight</mark>` |
//! | `~underline~` | `<u>underline</u>` |
//! | `#two words#` | `#two-words` |
//! | `#a.b` | `#a-b` |
//! | `> [!TIP] A title` | `> [!TIP]`, and the title in bold on the next line |
//! | `[[Title/Heading]]` | `[[Title#Heading]]` |
//! | `[text](bear://…open-note?id=…)` | `[[Title\|text]]` |
//! | `![](assets/photo.png)` | the image's place in the notes folder |
//!
//! Nothing in a code block, inline code or front matter is touched, nor anything written
//! with a backslash before it.
//!
//! What to look for was checked against the Bear importer in Obsidian's Importer plugin
//! (github.com/obsidianmd/obsidian-importer, MIT); the code here is this project's own.

use std::ops::Range;

use pulldown_cmark::{Event, Parser, Tag};

use crate::{links, marker, tags};

/// A file that a note shows or links to, once it has a place in the notes folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Attached {
    /// The address to write in the note.
    pub address: String,
    /// The file's name, for a link that would otherwise have no words.
    pub name: String,
    pub image: bool,
}

/// What the conversion asks of the import it is part of.
pub(super) trait Surroundings {
    /// The file the address `written` in the note names, if it came with the note.
    fn file(&mut self, written: &str) -> Option<Attached>;
    /// The wiki link target for the note titled `title`, if it is being imported.
    fn titled(&self, title: &str) -> Option<String>;
    /// The wiki link target for the note Bear knows as `id`, if it is being imported.
    fn identified(&self, id: &str) -> Option<String>;
}

/// `text` as Russ.MD would have it written.
pub(super) fn convert(text: &str, around: &mut dyn Surroundings) -> String {
    let shift = if text.starts_with('\u{feff}') {
        '\u{feff}'.len_utf8()
    } else {
        0
    };
    let mut kept: Vec<Range<usize>> = Vec::new();
    let mut tables: Vec<Range<usize>> = Vec::new();
    for (event, range) in Parser::new_ext(&text[shift..], links::options()).into_offset_iter() {
        let range = range.start + shift..range.end + shift;
        match event {
            Event::Start(Tag::CodeBlock(_) | Tag::MetadataBlock(_)) | Event::Code(_) => {
                // They arrive in order, and none is inside another.
                if kept.last().is_none_or(|last| last.end <= range.start) {
                    kept.push(range);
                }
            }
            Event::Start(Tag::Table(_)) => tables.push(range),
            _ => {}
        }
    }
    let mut converter = Converter {
        text,
        kept,
        tables,
        out: String::with_capacity(text.len() + text.len() / 16),
        around,
    };
    converter.run(0..text.len());
    converter.out
}

struct Converter<'a> {
    text: &'a str,
    /// Code and front matter, which are copied as they are. In order.
    kept: Vec<Range<usize>>,
    tables: Vec<Range<usize>>,
    out: String,
    around: &'a mut dyn Surroundings,
}

impl Converter<'_> {
    fn run(&mut self, range: Range<usize>) {
        let end = range.end;
        let mut at = range.start;
        while at < end {
            if let Some(kept) = self.kept_at(at) {
                let stop = kept.min(end);
                self.out.push_str(&self.text[at..stop]);
                at = stop;
                continue;
            }
            let rest = &self.text[at..end];
            let taken = match rest.as_bytes()[0] {
                b'\\' => {
                    let next = rest[1..].chars().next().map_or(0, char::len_utf8);
                    self.copy(at, 1 + next)
                }
                b'h' if self.starts_word(at)
                    && (rest.starts_with("https://") || rest.starts_with("http://")) =>
                {
                    self.copy(at, address_length(rest))
                }
                b'b' if self.starts_word(at) && rest.starts_with("bear://") => {
                    self.bare_address(at, address_length(rest))
                }
                b'<' if rest.starts_with("<bear://") => match rest.find(['>', '\n']) {
                    Some(close) if rest.as_bytes()[close] == b'>' => {
                        match self.note_at(&rest[1..close]) {
                            Some(target) => {
                                self.out.push_str(&format!("[[{target}]]"));
                                close + 1
                            }
                            None => self.copy(at, close + 1),
                        }
                    }
                    _ => self.copy(at, 1),
                },
                b'!' if rest.starts_with("![") && !rest.starts_with("![[") => self
                    .link(at, at + 1, end)
                    .unwrap_or_else(|| self.copy(at, 1)),
                b'[' if rest.starts_with("[!") => {
                    self.callout(at, end).unwrap_or_else(|| self.copy(at, 1))
                }
                b'[' if rest.starts_with("[[") => {
                    self.wiki(at, end).unwrap_or_else(|| self.copy(at, 2))
                }
                b'[' => self.link(at, at, end).unwrap_or_else(|| self.copy(at, 1)),
                b'=' => self.marked(at, end, b'=', 2, "mark"),
                b'~' => self.marked(at, end, b'~', 1, "u"),
                b'#' => self.tag(at, end),
                _ => {
                    let first = rest.chars().next().map_or(1, char::len_utf8);
                    self.copy(at, first)
                }
            };
            at += taken;
        }
    }

    /// Copies `length` bytes as they are, and says how many that was.
    fn copy(&mut self, at: usize, length: usize) -> usize {
        self.out.push_str(&self.text[at..at + length]);
        length
    }

    /// Where the code or front matter that holds the byte at `at` ends.
    fn kept_at(&self, at: usize) -> Option<usize> {
        let next = self.kept.partition_point(|range| range.end <= at);
        self.kept
            .get(next)
            .filter(|range| range.start <= at)
            .map(|range| range.end)
    }

    fn starts_word(&self, at: usize) -> bool {
        self.text[..at]
            .chars()
            .next_back()
            .is_none_or(|before| !before.is_alphanumeric())
    }

    /// The first place from `from`, on the same line and before `end`, where `found` is
    /// true of the byte there, passing over code and anything with a backslash before it.
    fn seek(&self, from: usize, end: usize, found: impl Fn(usize, u8) -> bool) -> Option<usize> {
        let bytes = self.text.as_bytes();
        let mut at = from;
        while at < end {
            if let Some(kept) = self.kept_at(at) {
                at = kept;
                continue;
            }
            match bytes[at] {
                b'\n' => return None,
                b'\\' => at += 2,
                byte if found(at, byte) => return Some(at),
                _ => at += 1,
            }
        }
        None
    }

    /// Text between two runs of `mark`, each `length` long, as an element of its own.
    fn marked(&mut self, at: usize, end: usize, mark: u8, length: usize, name: &str) -> usize {
        let bytes = self.text.as_bytes();
        let run = |from: usize| {
            bytes[from..end]
                .iter()
                .take_while(|byte| **byte == mark)
                .count()
        };
        let opened = run(at);
        let start = at + length;
        let spaced = |character: Option<char>| character.is_none_or(char::is_whitespace);
        if opened != length || spaced(self.text[start..end].chars().next()) {
            return self.copy(at, opened);
        }
        // The next run of the mark closes it, or nothing does.
        let close = self.seek(start, end, |_, byte| byte == mark);
        match close {
            Some(close)
                if run(close) == length && !spaced(self.text[start..close].chars().next_back()) =>
            {
                let after = self.text[close + length..].chars().next();
                let before = self.text[..at].chars().next_back();
                if mark == b'=' && marker::holds(before, &self.text[start..close], after) {
                    self.out.push_str(marker::MARK);
                    self.run(start..close);
                    self.out.push_str(marker::MARK);
                } else {
                    self.out.push_str(&format!("<{name}>"));
                    self.run(start..close);
                    self.out.push_str(&format!("</{name}>"));
                }
                close + length - at
            }
            _ => self.copy(at, length),
        }
    }

    /// The first line of a callout with a title of its own, which Bear has and GitHub,
    /// whose callouts these are, does not. The title goes on a line under the mark.
    fn callout(&mut self, at: usize, end: usize) -> Option<usize> {
        let line = self.text[..at].rfind('\n').map_or(0, |newline| newline + 1);
        let before = &self.text[line..at];
        if !before.contains('>') || !before.chars().all(|c| matches!(c, '>' | ' ' | '\t')) {
            return None;
        }
        let rest = self.text[at..end].lines().next()?;
        let mark = rest.find(']')? + 1;
        let kinds = ["note", "tip", "important", "warning", "caution"];
        let title = rest[mark..].trim();
        if !kinds.contains(&rest[2..mark - 1].to_ascii_lowercase().as_str()) || title.is_empty() {
            return None;
        }
        let ending = if self.text[at + rest.len()..].starts_with("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        self.out
            .push_str(&format!("{}{ending}{before}**", &rest[..mark]));
        let start = at + rest.len() - rest[mark..].trim_start().len();
        self.run(start..start + title.len());
        self.out.push_str("**");
        Some(rest.len())
    }

    // ----- Tags ------------------------------------------------------------------------

    fn tag(&mut self, at: usize, end: usize) -> usize {
        let rest = &self.text[at..end];
        let hashes = rest.bytes().take_while(|byte| *byte == b'#').count();
        let opens = self.text[..at]
            .chars()
            .next_back()
            .is_none_or(|before| before.is_whitespace() || matches!(before, '(' | '*' | '_'));
        if hashes != 1 || !opens {
            return self.copy(at, hashes);
        }
        if let Some((name, length)) = self.closed_tag(at, end) {
            self.out.push('#');
            self.out.push_str(&name);
            return length;
        }
        let word = &rest[1..];
        let stop = word
            .find(|c: char| {
                c.is_whitespace()
                    || matches!(
                        c,
                        '#' | '[' | ']' | '(' | ')' | '<' | '>' | '*' | '~' | '`' | '"' | '\\'
                    )
            })
            .unwrap_or(word.len());
        let written = word[..stop].trim_end_matches(|c: char| !c.is_alphanumeric() && c != '_');
        if !written.is_empty() && !tags::is_name(written) {
            let name = tag_name(written);
            if tags::is_name(&name) {
                self.out.push('#');
                self.out.push_str(&name);
                return 1 + written.len();
            }
        }
        self.copy(at, 1 + written.len())
    }

    /// A tag that ends in a second `#`, which is how Bear writes one with a space in it:
    /// its name here, and how long it was.
    fn closed_tag(&self, at: usize, end: usize) -> Option<(String, usize)> {
        let start = at + 1;
        let close = self.seek(start, end, |_, byte| {
            matches!(byte, b'#' | b',' | b';' | b'[' | b']' | b'<' | b'>')
        })?;
        let body = &self.text[start..close];
        let after = self.text[close + 1..end].chars().next();
        if self.text.as_bytes()[close] != b'#'
            || body.is_empty()
            || body.starts_with(char::is_whitespace)
            || body.ends_with(char::is_whitespace)
            || after.is_some_and(|after| after.is_alphanumeric() || matches!(after, '#' | '_'))
        {
            return None;
        }
        let name = tag_name(body);
        (!name.is_empty()).then_some((name, close + 1 - at))
    }

    // ----- Links -----------------------------------------------------------------------

    /// `[[Title/Heading|words]]`.
    fn wiki(&mut self, at: usize, end: usize) -> Option<usize> {
        let start = at + 2;
        let bytes = self.text.as_bytes();
        let close = self.seek(start, end, |here, byte| {
            byte == b']' && bytes.get(here + 1) == Some(&b']')
        })?;
        if close + 2 > end {
            return None;
        }
        let inner = &self.text[start..close];
        let length = close + 2 - at;
        // In a table the bar has a backslash before it, which is not part of the title.
        let (address, label) = match inner.split_once('|') {
            Some((address, label)) => (address.trim_end_matches('\\'), Some(label.trim())),
            None => (inner, None),
        };
        let address = address.trim();
        let plain = address.replace("\\/", "/");
        let (target, heading) = if let Some(target) = self.around.titled(&plain) {
            (target, None)
        } else if let Some(heading) = address.strip_prefix('/') {
            (String::new(), Some(heading))
        } else {
            // The title may have a `/` of its own, so the longest one that is a note is
            // the title.
            let split = address.rmatch_indices('/').find_map(|(slash, _)| {
                self.around
                    .titled(&address[..slash].replace("\\/", "/"))
                    .map(|target| (target, Some(&address[slash + 1..])))
            });
            match split {
                Some(split) => split,
                None => return Some(self.copy(at, length)),
            }
        };
        let label = label
            .map(str::to_owned)
            .or_else(|| (heading.is_none() && target != plain).then_some(plain));
        self.write_wiki(at, &target, heading, label.as_deref());
        Some(length)
    }

    fn write_wiki(&mut self, at: usize, target: &str, heading: Option<&str>, label: Option<&str>) {
        let clean = |words: &str| {
            words
                .chars()
                .map(|c| match c {
                    '[' | ']' | '|' | '\n' | '\r' => ' ',
                    c => c,
                })
                .collect::<String>()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        };
        self.out.push_str("[[");
        self.out.push_str(target);
        if let Some(heading) = heading.map(clean).filter(|heading| !heading.is_empty()) {
            self.out.push('#');
            self.out.push_str(heading.trim_start_matches(['#', ' ']));
        }
        if let Some(label) = label.map(clean).filter(|label| !label.is_empty()) {
            let table = self.tables.iter().any(|table| table.contains(&at));
            self.out.push_str(if table { "\\|" } else { "|" });
            self.out.push_str(&label);
        }
        self.out.push_str("]]");
    }

    fn bare_address(&mut self, at: usize, length: usize) -> usize {
        match self.note_at(&self.text[at..at + length]) {
            Some(target) => {
                self.write_wiki(at, &target, None, None);
                length
            }
            None => self.copy(at, length),
        }
    }

    /// The note one of Bear's own addresses opens: `bear://x-callback-url/open-note?id=…`.
    fn note_at(&self, address: &str) -> Option<String> {
        let (action, query) = address.strip_prefix("bear://")?.split_once('?')?;
        if !action.trim_end_matches('/').ends_with("open-note") {
            return None;
        }
        let value = |name: &str| {
            query
                .split('&')
                .filter_map(|pair| pair.split_once('='))
                .find(|(key, _)| *key == name)
                .map(|(_, value)| crate::reading::percent_decode(value))
        };
        value("id")
            .and_then(|id| self.around.identified(&id))
            .or_else(|| value("title").and_then(|title| self.around.titled(&title)))
    }

    /// `[words](address)` or, when `open` is past an `!` at `at`, an image.
    fn link(&mut self, at: usize, open: usize, end: usize) -> Option<usize> {
        let bytes = self.text.as_bytes();
        let depth = std::cell::Cell::new(0usize);
        let close = self.seek(open, end, |_, byte| {
            match byte {
                b'[' => depth.set(depth.get() + 1),
                b']' => depth.set(depth.get().saturating_sub(1)),
                _ => {}
            }
            byte == b']' && depth.get() == 0
        })?;
        if bytes.get(close + 1) != Some(&b'(') || close + 1 >= end {
            return None;
        }
        let start = close + 2;
        let line = start + self.text[start..end].find('\n').unwrap_or(end - start);
        let stop = start + address_end(&self.text[start..line])?;
        let written = &self.text[start..stop];
        let label = open + 1..close;
        let image = open > at;
        let after = stop + 1;

        if !image && let Some(target) = self.note_at(written.trim()) {
            let words = self.text[label].to_owned();
            let words = (words != target).then_some(words);
            self.write_wiki(at, &target, None, words.as_deref());
            return Some(after - at);
        }
        // An address with a space in it is not markdown, but Bear may have written one,
        // so the whole of what is between the brackets is tried as well.
        let found = choices(written)
            .into_iter()
            .find_map(|part| self.around.file(&written[part.clone()]).map(|f| (part, f)));
        // Bear keeps what it knows of a file in a comment after the link: an image's
        // size, which means nothing here, and whether a file is shown or only linked to.
        let note = &self.text[after..end];
        let comment = note
            .strip_prefix("<!--")
            .filter(|inside| inside.trim_start().starts_with('{'))
            .and_then(|inside| inside.find("-->"))
            .filter(|length| !note[..4 + length].contains('\n'))
            .map_or("", |length| &note[..length + 7]);
        let shown = image || found.is_some() && says_embed(comment);
        if shown {
            self.out.push('!');
        }
        self.out.push('[');
        match &found {
            Some((_, file)) if label.is_empty() && !file.image => {
                let name = file.name.replace(['[', ']'], " ");
                self.out.push_str(name.trim());
            }
            _ => self.run(label),
        }
        self.out.push_str("](");
        let Some((part, file)) = found else {
            self.out.push_str(written);
            self.out.push(')');
            return Some(after - at);
        };
        self.out.push_str(&file.address);
        // A title after the address stays; the angle brackets around the address do not.
        self.out
            .push_str(written[part.end..].trim_start_matches('>'));
        self.out.push(')');
        Some(after + comment.len() - at)
    }
}

/// Whether the comment Bear leaves after a link says that the file is shown in the note.
fn says_embed(comment: &str) -> bool {
    let details = comment
        .strip_prefix("<!--")
        .and_then(|inside| inside.strip_suffix("-->"))
        .and_then(|inside| serde_json::from_str::<serde_json::Value>(inside.trim()).ok());
    match details.as_ref().and_then(|details| details.get("embed")) {
        Some(serde_json::Value::Bool(on)) => *on,
        Some(serde_json::Value::String(on)) => on == "true",
        _ => false,
    }
}

/// The parts of what a link has between its round brackets that may be the address: all
/// of it, and all but a title in quotes at the end.
fn choices(written: &str) -> Vec<Range<usize>> {
    let trimmed = |range: Range<usize>| {
        let piece = &written[range.clone()];
        let start = range.start + (piece.len() - piece.trim_start().len());
        start..start + piece.trim().len()
    };
    let whole = trimmed(0..written.len());
    if written[whole.clone()].starts_with('<') {
        return written[whole.start..]
            .find('>')
            .map(|close| whole.start + 1..whole.start + close)
            .into_iter()
            .collect();
    }
    let mut parts = vec![whole.clone()];
    if let Some(quote) = [" \"", " '"]
        .iter()
        .filter_map(|quote| written[whole.clone()].find(quote))
        .min()
    {
        parts.push(trimmed(whole.start..whole.start + quote));
    }
    parts
}

/// Where the round bracket that closes a link's address is in `rest`, a single line that
/// starts after the one that opens it.
fn address_end(rest: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut escaped = false;
    let mut angled = false;
    for (at, character) in rest.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match character {
            '\\' => escaped = true,
            '<' if rest[..at].trim().is_empty() => angled = true,
            '>' => angled = false,
            _ if angled => {}
            '(' => depth += 1,
            ')' if depth == 0 => return Some(at),
            ')' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// How much of `rest` is the web address it starts with.
fn address_length(rest: &str) -> usize {
    let end = rest
        .find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | ')' | ']' | '`' | '"' | '\\'))
        .unwrap_or(rest.len());
    // An image can follow an address with no space between them.
    rest[..end].find("![").unwrap_or(end)
}

/// A tag's name with everything a name cannot hold made into a hyphen.
fn tag_name(written: &str) -> String {
    written
        .split('/')
        .map(|piece| {
            let mut name = String::with_capacity(piece.len());
            for character in piece.chars() {
                if character.is_alphanumeric() || character == '_' {
                    name.push(character);
                } else if !name.ends_with('-') {
                    name.push('-');
                }
            }
            name.trim_matches('-').to_owned()
        })
        .filter(|piece| !piece.is_empty())
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Sample;

    impl Surroundings for Sample {
        fn file(&mut self, written: &str) -> Option<Attached> {
            let name = crate::reading::percent_decode(written);
            let name = name.strip_prefix("assets/")?;
            (name != "missing.png" && !name.contains('"')).then(|| Attached {
                address: format!("../assets/2026/12/{}", name.replace(' ', "%20")),
                name: name.to_owned(),
                image: name.ends_with(".png"),
            })
        }

        fn titled(&self, title: &str) -> Option<String> {
            match title {
                "Kickoff" | "TCP/IP" | "Plans" => Some(title.replace('/', "")),
                _ => None,
            }
        }

        fn identified(&self, id: &str) -> Option<String> {
            (id == "ID-1").then(|| "Kickoff".to_owned())
        }
    }

    fn check(written: &str, wanted: &str) {
        assert_eq!(convert(written, &mut Sample), wanted, "from {written:?}");
    }

    fn unchanged(written: &str) {
        check(written, written);
    }

    #[test]
    fn ordinary_markdown_is_kept_byte_for_byte() {
        unchanged(
            "# Title\r\n\r\n- [ ] one\r\n- [x] two\r\n\r\n> [!NOTE]\r\n> **Bold**, *it*, ~~gone~~\r\n",
        );
        unchanged("---\ntags: [a]\nx: ==y==\n---\n\nSetext\n======\n\nA[^1]\n\n[^1]: Foot\n");
        unchanged("| a | b |\n|---|:--|\n| 1 | 2 |\n");
        unchanged("");
        unchanged("\u{feff}# Bom 🎉 é");
    }

    #[test]
    fn highlights_and_underlines_become_elements() {
        check("a ==b *c*== d", "a ==b *c*== d");
        check("==~both~==", "==<u>both</u>==");
        check("**B~U~**", "**B<u>U</u>**");
        unchanged("if a == b or c == d");
        unchanged("Look in ~/notes and ~/drafts");
        unchanged("~~struck~~ and ~~~");
        unchanged("\\~literal\\~ and \\==literal\\==");
        unchanged("==open\nnext==");
        unchanged("https://example.com/~me~/?a==b== and [x](https://e.com/~a~)");
    }

    #[test]
    fn a_callouts_own_title_goes_under_its_mark() {
        check(
            "> [!TIP] Trams ==x==\n> Buy\n",
            "> [!TIP]\n> **Trams ==x==**\n> Buy\n",
        );
        check("> [!note] A\r\n> b", "> [!note]\r\n> **A**\r\n> b");
        unchanged("> [!TIP]\n> Buy");
        unchanged("> [!ODD] Trams\n\n[!TIP] Trams");
    }

    #[test]
    fn tags_are_written_as_names() {
        check("#two words#", "#two-words");
        check(
            "x #school projects/biology 101# y",
            "x #school-projects/biology-101 y",
        );
        check("#bad!tag, #ok.", "#bad-tag, #ok.");
        check("#2024#", "#2024");
        check("#done# and #more", "#done and #more");
        unchanged("#one #two #nested/tag");
        unchanged("\\#not a tag\\# and a#b#");
        unchanged("## Heading\n#hashtag\n# Title #");
        unchanged("#one, then C# too");
        unchanged("[jump](#some heading#)");
    }

    #[test]
    fn code_is_left_alone() {
        unchanged("`==a== #b c# [[Kickoff/x]]`");
        unchanged("```\n==a==\n#b c#\n![](assets/a.png)\n```\n");
        unchanged("    ==a==\n");
        check("==a `==` b==", "==a `==` b==");
    }

    #[test]
    fn wiki_links_find_their_notes_and_headings() {
        unchanged("[[Kickoff]] and [[Unknown/Heading]]");
        check("[[Kickoff/Agenda]]", "[[Kickoff#Agenda]]");
        check("[[Kickoff/Agenda|then]]", "[[Kickoff#Agenda|then]]");
        check("[[/Agenda]]", "[[#Agenda]]");
        // A title whose file cannot be called that still reads as it did.
        check("[[TCP/IP]]", "[[TCPIP|TCP/IP]]");
        check("[[TCP/IP/Ports]]", "[[TCPIP#Ports]]");
        check(
            "| a |\n|---|\n| [[TCP/IP]] |\n",
            "| a |\n|---|\n| [[TCPIP\\|TCP/IP]] |\n",
        );
        unchanged("[[open");
    }

    #[test]
    fn bears_own_addresses_become_wiki_links() {
        check(
            "[the plan](bear://x-callback-url/open-note?id=ID-1&edit=yes)",
            "[[Kickoff|the plan]]",
        );
        check(
            "[Kickoff](bear://x-callback-url/open-note?id=ID-1)",
            "[[Kickoff]]",
        );
        check(
            "See bear://x-callback-url/open-note?title=Plans now",
            "See [[Plans]] now",
        );
        check("<bear://x-callback-url/open-note?id=ID-1>", "[[Kickoff]]");
        unchanged("[x](bear://x-callback-url/open-note?id=GONE)");
    }

    #[test]
    fn files_take_their_new_address() {
        check(
            "![](assets/a%20b.png)<!-- {\"width\":200} --> after",
            "![](../assets/2026/12/a%20b.png) after",
        );
        check(
            "![alt](assets/a b.png)",
            "![alt](../assets/2026/12/a%20b.png)",
        );
        check(
            "![](<assets/a (1).png> \"T\")",
            "![](../assets/2026/12/a%20(1).png \"T\")",
        );
        check(
            "![](assets/a.png \"T\")",
            "![](../assets/2026/12/a.png \"T\")",
        );
        // A file that is shown stays shown, with its name for words.
        check(
            "https://e.com/x![](assets/a.png)",
            "https://e.com/x![](../assets/2026/12/a.png)",
        );
        check(
            "![](assets/r.pdf)<!-- {\"embed\":\"true\"} -->",
            "![r.pdf](../assets/2026/12/r.pdf)",
        );
        check(
            "[Report](assets/r.pdf)",
            "[Report](../assets/2026/12/r.pdf)",
        );
        check(
            "[![](assets/a.png)](https://e.com)",
            "[![](../assets/2026/12/a.png)](https://e.com)",
        );
        unchanged("![](assets/missing.png)<!-- {\"width\":2} -->");
        unchanged("![w](https://e.com/a.png) [ ] [x] [ref][1] [a](b");
    }
}

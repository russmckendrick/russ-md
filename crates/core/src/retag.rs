//! Renaming a tag, or taking it out, in the text of a note (the plan, decision 46 and
//! section 3.13).
//!
//! This is the one place that changes front matter, and it changes nothing there but the
//! tag. The note is given as it is on the disk, with its own line endings, and every byte
//! that is not part of a tag, or of what separates it from the next, is left as it is.
//!
//! What comes out is read again before it is given back: it must have exactly the tags
//! that were meant, and the same headings, lists and blocks as before. A note that would
//! not is refused whole, so that no note is left half changed.

use std::ops::Range;

use pulldown_cmark::{Event, Parser, Tag, TagEnd};

use crate::{links, passage, tags};

/// A tag and what is to become of it, with every tag nested under it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Retag {
    from: String,
    to: Option<String>,
}

/// The note could not be changed without changing something else in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotExactly;

impl Retag {
    /// Gives the tag `from` the name `to`. There is none when `to` is not a name that a
    /// tag can have.
    pub fn rename(from: &str, to: &str) -> Option<Retag> {
        (tags::is_name(from) && tags::is_name(to)).then(|| Retag {
            from: tags::key(from),
            to: Some(to.to_owned()),
        })
    }

    /// Takes the tag `from` out.
    pub fn remove(from: &str) -> Option<Retag> {
        tags::is_name(from).then(|| Retag {
            from: tags::key(from),
            to: None,
        })
    }

    pub fn from(&self) -> &str {
        &self.from
    }

    pub fn to(&self) -> Option<&str> {
        self.to.as_deref()
    }

    /// The other way about, for what follows a tag's name when a change is taken back.
    pub fn back(&self) -> Option<Retag> {
        Retag::rename(self.to()?, &self.from)
    }

    fn touches(&self, name: &str) -> bool {
        tags::is_under(&tags::key(name), &self.from)
    }

    /// The name that a tag written `name` is to have: the part below the tag stays as it
    /// is written. None for one that goes, or that this is not about.
    pub fn named(&self, name: &str) -> Option<String> {
        let to = self.to()?;
        if !self.touches(name) {
            return None;
        }
        // By its parts, since a name in lower case can have another length.
        let below = name.split('/').skip(self.from.split('/').count());
        Some(
            std::iter::once(to)
                .chain(below)
                .collect::<Vec<_>>()
                .join("/"),
        )
    }

    /// The note `text` with the tag changed, or None when it does not have the tag.
    pub fn apply(&self, text: &str) -> Result<Option<String>, NotExactly> {
        let had_front = tags::front_matter(text);
        let found = tags::find(text);
        if !had_front.iter().any(|name| self.touches(name))
            && !found.iter().any(|found| self.touches(&found.name))
        {
            return Ok(None);
        }
        // The text first, from the places that were found in the note as it is: the front
        // matter is above it, so its own places stay as they were.
        let changed = self.in_front_matter(&self.in_text(text, &found));

        let names = found.iter().map(|found| found.name.as_str());
        if tags::find(&changed)
            .into_iter()
            .map(|found| found.name)
            .ne(self.meant(names))
            || tags::front_matter(&changed) != self.meant_in_front(&had_front)
            || shape(&changed) != shape(text)
        {
            return Err(NotExactly);
        }
        Ok((changed != text).then_some(changed))
    }

    /// The tags that should be left of `names`.
    fn meant<'a>(&self, names: impl Iterator<Item = &'a str>) -> Vec<String> {
        names
            .filter_map(|name| match self.touches(name) {
                true => self.named(name),
                false => Some(name.to_owned()),
            })
            .collect()
    }

    fn meant_in_front(&self, names: &[String]) -> Vec<String> {
        let twice = self.twice(names);
        self.meant(
            names
                .iter()
                .zip(&twice)
                .filter(|(_, twice)| !**twice)
                .map(|(name, _)| name.as_str()),
        )
    }

    /// Which of the names in the front matter would say what another there says already,
    /// once they are changed. One that was there twice before is not this command's to
    /// tidy, unless it is what changes.
    fn twice(&self, names: &[String]) -> Vec<bool> {
        let mut there: Vec<String> = names
            .iter()
            .filter(|name| !self.touches(name))
            .map(|name| tags::key(name))
            .collect();
        names
            .iter()
            .map(|name| {
                let Some(now) = self.named(name) else {
                    return false;
                };
                let key = tags::key(&now);
                let twice = there.contains(&key);
                there.push(key);
                twice
            })
            .collect()
    }

    fn in_text(&self, text: &str, found: &[tags::Found]) -> String {
        let mut out = String::with_capacity(text.len());
        let mut at = 0;
        for tag in found.iter().filter(|tag| self.touches(&tag.name)) {
            out.push_str(&text[at..tag.range.start]);
            at = tag.range.end;
            if let Some(name) = self.named(&tag.name) {
                out.push('#');
                out.push_str(&name);
                continue;
            }
            // One space goes with it: the one after it, or before it where a line or a
            // clause ends with the tag.
            if text[at..].starts_with(' ') {
                at += 1;
            } else if out.ends_with(' ') && !starts_line(&out) {
                out.pop();
            }
        }
        out.push_str(&text[at..]);
        out
    }

    fn in_front_matter(&self, text: &str) -> String {
        let mut text = text.to_owned();
        let names: Vec<String> = entries(&text).into_iter().map(|entry| entry.name).collect();
        let twice = self.twice(&names);
        // From the last to the first, so that the places of those above do not move.
        for (ix, name) in names.iter().enumerate().rev() {
            if !self.touches(name) {
                continue;
            }
            let all = entries(&text);
            let Some(entry) = all.get(ix) else {
                break;
            };
            match self.named(name).filter(|_| !twice[ix]) {
                Some(now) => {
                    let (range, now) = if entry.quoted || !entry.whole_value || !misread(&now) {
                        (entry.range.clone(), now)
                    } else {
                        (entry.written.clone(), format!("\"{now}\""))
                    };
                    text.replace_range(range, &now);
                }
                None => {
                    let gone = entry.goes.clone();
                    text.replace_range(gone, "");
                    // What is left on the line may now be the whole of it.
                    if let Some(only) = entries(&text)
                        .into_iter()
                        .find(|entry| entry.list == all[ix].list && entry.plain)
                        && only.whole_value
                        && !only.quoted
                        && misread(&only.name)
                    {
                        text.replace_range(only.written.clone(), &format!("\"{}\"", only.name));
                    }
                }
            }
        }
        text
    }
}

/// Whether what has been written of the last line is only white space, which is how far in
/// the line is and not a space beside a tag.
fn starts_line(out: &str) -> bool {
    out.rsplit('\n')
        .next()
        .is_some_and(|line| line.trim().is_empty())
}

/// The blocks a note is made of, by which it is known that taking a tag out has not made
/// something else of the line it was on: `#work - and so on` would become a list.
fn shape(text: &str) -> Vec<String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    Parser::new_ext(text, links::options())
        .filter_map(|event| match event {
            // Paragraphs are left out: one that was only the tag is gone, as it should be.
            Event::Start(Tag::Paragraph) | Event::End(TagEnd::Paragraph) => None,
            Event::Start(
                tag @ (Tag::Heading { .. }
                | Tag::BlockQuote(_)
                | Tag::CodeBlock(_)
                | Tag::HtmlBlock
                | Tag::List(_)
                | Tag::Item
                | Tag::Table(_)
                | Tag::TableRow
                | Tag::TableCell
                | Tag::FootnoteDefinition(_)
                | Tag::MetadataBlock(_)
                | Tag::Link { .. }
                | Tag::Image { .. }),
            ) => Some(format!("{tag:?}")),
            Event::Rule => Some("rule".to_owned()),
            Event::Code(code) => Some(format!("code {code}")),
            Event::TaskListMarker(done) => Some(format!("task {done}")),
            _ => None,
        })
        .collect()
}

/// Whether YAML would take a name, written without quotes, for something that is not
/// text: true, nothing, or a number. Names have letters, so only some can be.
fn misread(name: &str) -> bool {
    let name = name.to_lowercase();
    if matches!(
        name.as_str(),
        "true" | "false" | "yes" | "no" | "on" | "off" | "y" | "n" | "null"
    ) {
        return true;
    }
    let number: String = name
        .strip_prefix('-')
        .unwrap_or(&name)
        .chars()
        .filter(|character| *character != '_')
        .collect();
    let all = |digits: &str, one: fn(&char) -> bool| {
        !digits.is_empty() && digits.chars().all(|digit| one(&digit))
    };
    let decimal = |digits: &str| all(digits, char::is_ascii_digit);
    if let Some((digits, power)) = number.split_once('e')
        && decimal(digits)
        && decimal(power.strip_prefix('-').unwrap_or(power))
    {
        return true;
    }
    number
        .strip_prefix("0x")
        .is_some_and(|digits| all(digits, char::is_ascii_hexdigit))
        || number
            .strip_prefix("0o")
            .is_some_and(|digits| all(digits, |digit| digit.is_digit(8)))
        || number
            .strip_prefix("0b")
            .is_some_and(|digits| all(digits, |digit| digit.is_digit(2)))
}

/// One tag in the front matter, and where it is in the note.
#[derive(Clone, Debug)]
struct Entry {
    name: String,
    /// The name alone.
    range: Range<usize>,
    /// The name as it is written, with its quotes and its `#`.
    written: Range<usize>,
    /// What goes when the tag does: itself, and what sets it apart from the next.
    goes: Range<usize>,
    quoted: bool,
    /// Whether YAML reads it as a value of its own. In `tags: work, home` it does not: the
    /// line is one text.
    whole_value: bool,
    /// Whether it is written straight after the key.
    plain: bool,
    /// Which key it is under, of those there are.
    list: usize,
}

/// A piece of the note, `range`, without the white space around it.
fn trimmed(text: &str, range: Range<usize>) -> Range<usize> {
    let piece = &text[range.clone()];
    let start = range.start + (piece.len() - piece.trim_start().len());
    start..(start + piece.trim().len())
}

/// The tag that `range` holds, if it is one, read as [`tags::front_matter`] reads it.
fn entry(text: &str, range: Range<usize>, goes: Range<usize>, list: usize) -> Option<Entry> {
    let written = trimmed(text, range);
    let mut inner = written.clone();
    let whole = &text[written.clone()];
    let quoted = whole.len() > 1
        && ['"', '\'']
            .iter()
            .any(|quote| whole.starts_with(*quote) && whole.ends_with(*quote));
    if quoted {
        inner = trimmed(text, inner.start + 1..inner.end - 1);
    }
    if text[inner.clone()].starts_with('#') {
        inner.start += 1;
    }
    let name = text[inner.clone()].to_owned();
    tags::is_name(&name).then_some(Entry {
        name,
        range: inner,
        written,
        goes,
        quoted,
        whole_value: true,
        plain: false,
        list,
    })
}

/// The tags in the front matter, in the order [`tags::front_matter`] gives them.
fn entries(text: &str) -> Vec<Entry> {
    let mark = text.len() - text.strip_prefix('\u{feff}').unwrap_or(text).len();
    let Some(front) = passage::front_matter(&text[mark..]) else {
        return Vec::new();
    };
    let mut lines: Vec<Range<usize>> = Vec::new();
    let mut at = mark;
    for line in text[mark..mark + front.end].split_inclusive('\n') {
        lines.push(at..at + line.len());
        at += line.len();
    }
    // Without the rules above and below.
    let lines = lines.get(1..lines.len().saturating_sub(1)).unwrap_or(&[]);

    let mut found = Vec::new();
    let mut list = 0;
    let mut ix = 0;
    while ix < lines.len() {
        let line = lines[ix].clone();
        ix += 1;
        let Some(colon) = text[line.clone()].find(':') else {
            continue;
        };
        if !matches!(&text[line.start..line.start + colon], "tags" | "tag") {
            continue;
        }
        list += 1;
        let after = line.start + colon + 1;
        let value = trimmed(text, after..line.end);
        let said = &text[value.clone()];
        if said.starts_with('[') {
            let end = lines.last().map_or(line.end, |last| last.end);
            let close = text[value.start..end]
                .find(']')
                .map_or(end, |close| value.start + close);
            found.extend(in_brackets(text, value.start + 1..close, list));
            while ix < lines.len() && lines[ix].start <= close {
                ix += 1;
            }
        } else if said.is_empty()
            || said.starts_with('#') && entry(text, value.clone(), value.clone(), list).is_none()
        {
            while ix < lines.len() {
                let item = trimmed(text, lines[ix].clone());
                let Some(rest) = text[item.clone()].strip_prefix('-') else {
                    break;
                };
                if !rest.is_empty() && !rest.starts_with([' ', '\t']) {
                    break;
                }
                found.extend(entry(
                    text,
                    item.start + 1..item.end,
                    lines[ix].clone(),
                    list,
                ));
                ix += 1;
            }
        } else {
            found.extend(after_the_key(text, after, value, list));
        }
    }
    found
}

/// `[work, reading]`, which may run over several lines.
fn in_brackets(text: &str, inside: Range<usize>, list: usize) -> Vec<Entry> {
    let mut pieces: Vec<Range<usize>> = Vec::new();
    let mut start = inside.start;
    for (at, separator) in text[inside.clone()].match_indices([',', '\n']) {
        pieces.push(start..inside.start + at);
        start = inside.start + at + separator.len();
    }
    pieces.push(start..inside.end);
    pieces
        .into_iter()
        .filter_map(|piece| {
            let written = trimmed(text, piece);
            let after = &text[written.end..inside.end];
            let comma = after
                .trim_start()
                .starts_with(',')
                .then(|| written.end + (after.len() - after.trim_start().len()) + 1);
            let goes = match comma {
                Some(comma) => {
                    let rest = &text[comma..inside.end];
                    let spaces = rest.len() - rest.trim_start_matches([' ', '\t']).len();
                    let line = text[..written.start].rfind('\n').map_or(0, |at| at + 1);
                    let ends = ["\n", "\r\n"]
                        .into_iter()
                        .find(|end| rest[spaces..].starts_with(end));
                    match ends {
                        // Alone on its line, which goes with it.
                        Some(end) if text[line..written.start].trim().is_empty() => {
                            line..comma + spaces + end.len()
                        }
                        _ => written.start..comma + spaces,
                    }
                }
                // The last: the comma before it goes instead.
                None => {
                    let before = text[inside.start..written.start].trim_end();
                    match before.strip_suffix(',') {
                        Some(before) => inside.start + before.len()..written.end,
                        None => written.clone(),
                    }
                }
            };
            entry(text, written, goes, list)
        })
        .collect()
}

/// `tags: work, reading` or `tags: work reading`, which YAML reads as one text.
fn after_the_key(text: &str, key: usize, value: Range<usize>, list: usize) -> Vec<Entry> {
    let mut words: Vec<Range<usize>> = Vec::new();
    let mut start = value.start;
    for word in
        text[value.clone()].split(|character: char| character == ',' || character.is_whitespace())
    {
        if !word.is_empty() {
            words.push(start..start + word.len());
        }
        // Every separator that is met here is one byte, or white space of several.
        start += word.len();
        start += text[start..value.end]
            .chars()
            .next()
            .map_or(0, char::len_utf8);
    }
    let alone = words.len() == 1;
    words
        .iter()
        .enumerate()
        .filter_map(|(ix, word)| {
            let goes = match (ix.checked_sub(1), words.get(ix + 1)) {
                (_, Some(next)) => word.start..next.start,
                (Some(before), None) => words[before].end..word.end,
                (None, None) => key..word.end,
            };
            entry(text, word.clone(), goes, list).map(|entry| Entry {
                whole_value: alone,
                plain: true,
                ..entry
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rename(from: &str, to: &str, text: &str) -> Result<Option<String>, NotExactly> {
        Retag::rename(from, to).ok_or(NotExactly)?.apply(text)
    }

    fn remove(from: &str, text: &str) -> Result<Option<String>, NotExactly> {
        Retag::remove(from).ok_or(NotExactly)?.apply(text)
    }

    fn becomes(text: &str) -> Result<Option<String>, NotExactly> {
        Ok(Some(text.to_owned()))
    }

    #[test]
    fn the_tags_in_front_matter_are_where_they_are_read() {
        for text in [
            "---\ntags: [sample, export]\n---\n",
            "---\ntitle: x\ntags:\n  - one\n  - \"two\"\n- '#three'\nother: y\n---\n",
            "---\ntags: work, home\n---\n",
            "---\ntags: work home  other,,more\n---\n",
            "---\ntag: solo\n---\n",
            "---\ntags: [a,\n  b]\ntag: c\n---\n",
            "---\r\ntags: [a,\r\n  b]\r\ntag: c\r\n---\r\n",
            "---\ntags: [\"#a/b\", 123, 'with space']\n---\n",
            "---\ntags: [a, b\n---\n",
            "---\ntags: #\n- a\n-b\n---\n",
            "---\ntags: # which\n- a\n---\n",
            "---\ntags: #hash\n---\n",
            "---\ntags: [a] # and b\n---\n",
            "---\ntags: \"\n---\n",
            "---\ntags: [\"]\n---\n",
            "---\ntags:\n---\n",
            "\u{feff}---\ntags: a\u{3000}b\n---\n",
            "---\ntags: [ü, ' 日本 ']\n---\n",
            "tags: [a]\n",
        ] {
            let found = entries(text);
            let names: Vec<_> = found.iter().map(|entry| entry.name.clone()).collect();
            assert_eq!(names, tags::front_matter(text), "{text:?}");
            for entry in found {
                assert_eq!(text[entry.range], entry.name, "{text:?}");
            }
        }
    }

    #[test]
    fn a_tag_is_renamed_where_it_is_a_tag() {
        assert_eq!(
            rename(
                "work",
                "job",
                "A #work day, #Work. `#work` [[#work]] #workshop\n"
            ),
            becomes("A #job day, #job. `#work` [[#work]] #workshop\n")
        );
        assert_eq!(rename("work", "job", "Only `#work` in code\n"), Ok(None));
        assert_eq!(rename("work", "work", "A #work day\n"), Ok(None));
        assert_eq!(
            rename("work", "Work", "A #work day\n"),
            becomes("A #Work day\n")
        );
        assert!(Retag::rename("work", "two words").is_none());
        assert!(Retag::rename("work", "123").is_none());
    }

    #[test]
    fn the_tags_under_it_go_with_it() {
        assert_eq!(
            rename("work", "job", "#work/Clients/acme and #work\n"),
            becomes("#job/Clients/acme and #job\n")
        );
        assert_eq!(
            rename("work/clients", "people", "#work/clients/acme #work\n"),
            becomes("#people/acme #work\n")
        );
        assert_eq!(
            rename(
                "work",
                "work/old",
                "---\ntags: [work, work/new]\n---\n#work\n"
            ),
            becomes("---\ntags: [work/old, work/old/new]\n---\n#work/old\n")
        );
        assert_eq!(
            remove("work", "x #work/clients y\n#workshop\n"),
            becomes("x y\n#workshop\n")
        );
    }

    #[test]
    fn a_tag_taken_out_takes_one_space_with_it() {
        for (before, after) in [
            ("#work and more\n", "and more\n"),
            ("Some #work, and more\n", "Some, and more\n"),
            ("Ends in #work\n", "Ends in\n"),
            ("Ends in #work\r\nmore\r\n", "Ends in\r\nmore\r\n"),
            ("In #work  \na break\n", "In  \na break\n"),
            ("x #work #work/clients\n", "x\n"),
            ("x #work #work/clients y\n", "x y\n"),
            ("(#work) and (#work too)\n", "() and (too)\n"),
            ("- one #work\n- #work two\n", "- one\n- two\n"),
            ("- one\n  #work\n", "- one\n  \n"),
            ("- [ ] call #work\n", "- [ ] call\n"),
            ("## Notes #work\n", "## Notes\n"),
            ("#work", ""),
        ] {
            assert_eq!(remove("work", before), becomes(after), "{before:?}");
        }
    }

    #[test]
    fn a_note_that_would_become_something_else_is_left_alone() {
        for text in [
            // A list, a heading and a quotation where there was text.
            "#work - and so on\n",
            "#work # Not a title\n",
            "#work > said\n",
            // An empty item under a paragraph is a line under a heading.
            "Some text\n- #work\n",
            // A tag that has another written straight against what is left.
            "text\n\n**#work**\n",
        ] {
            assert_eq!(remove("work", text), Err(NotExactly), "{text:?}");
            assert!(matches!(rename("work", "job", text), Ok(Some(_))));
        }
    }

    #[test]
    fn front_matter_is_changed_in_each_form() {
        for (before, renamed, removed) in [
            ("tags: [work, home]", "tags: [job, home]", "tags: [home]"),
            ("tags: [home, work]", "tags: [home, job]", "tags: [home]"),
            ("tags: [a,work , b]", "tags: [a,job , b]", "tags: [a,b]"),
            ("tags: [ work ]", "tags: [ job ]", "tags: [  ]"),
            ("tags: [work,]", "tags: [job,]", "tags: []"),
            (
                "tags: [\"work\", '#work/x'] # mine",
                "tags: [\"job\", '#job/x'] # mine",
                "tags: [] # mine",
            ),
            (
                "tags: [\n  a,\n  work,\n  b\n]",
                "tags: [\n  a,\n  job,\n  b\n]",
                "tags: [\n  a,\n  b\n]",
            ),
            (
                "tags: [\n  a,\n  work\n]",
                "tags: [\n  a,\n  job\n]",
                "tags: [\n  a\n]",
            ),
            (
                "tags:\n  - a\n  -  'work'\n  - b\nz: 1",
                "tags:\n  - a\n  -  'job'\n  - b\nz: 1",
                "tags:\n  - a\n  - b\nz: 1",
            ),
            ("tags:\n- work", "tags:\n- job", "tags:"),
            ("tags: work, home", "tags: job, home", "tags: home"),
            ("tags: home  work", "tags: home  job", "tags: home"),
            ("tag:  work ", "tag:  job ", "tag: "),
            (
                "title: work\ntags: [work]\nabout: 'work'",
                "title: work\ntags: [job]\nabout: 'work'",
                "title: work\ntags: []\nabout: 'work'",
            ),
        ] {
            for end in ["\n", "\r\n"] {
                for mark in ["", "\u{feff}"] {
                    let note = |front: &str| {
                        format!("{mark}---\n{front}\n---\n\nText\n").replace('\n', end)
                    };
                    assert_eq!(
                        rename("work", "job", &note(before)),
                        Ok(Some(note(renamed))),
                        "{before:?}"
                    );
                    assert_eq!(
                        remove("work", &note(before)),
                        Ok(Some(note(removed))),
                        "{before:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_tag_that_would_be_there_twice_is_written_once() {
        for (before, after) in [
            ("tags: [work, home, job]", "tags: [home, job]"),
            ("tags: [Job, work]", "tags: [Job]"),
            ("tags: [work, Work]", "tags: [job]"),
            ("tags:\n- job\n- work", "tags:\n- job"),
            ("tags: job work", "tags: job"),
            // Twice before, and not what changes.
            ("tags: [home, home, work]", "tags: [home, home, job]"),
        ] {
            let note = |front: &str| format!("---\n{front}\n---\n#work #job\n");
            let after = note(after).replace("#work", "#job");
            assert_eq!(rename("work", "job", &note(before)), Ok(Some(after)));
        }
    }

    #[test]
    fn a_name_yaml_would_misread_is_put_in_quotes() {
        for (before, name, after) in [
            ("tags: [work]", "true", "tags: [\"true\"]"),
            ("tags: ['work']", "true", "tags: ['true']"),
            ("tags:\n- work", "1e3", "tags:\n- \"1e3\""),
            ("tag: work", "No", "tag: \"No\""),
            ("tags: work, home", "no", "tags: no, home"),
            ("tags: [work/a]", "true", "tags: [true/a]"),
        ] {
            let note = |front: &str| format!("---\n{front}\n---\n");
            assert_eq!(
                rename("work", name, &note(before)),
                Ok(Some(note(after))),
                "{before:?}"
            );
        }
        // What is left alone on the line is read by itself now.
        assert_eq!(
            remove("work", "---\ntags: work, true\n---\n"),
            becomes("---\ntags: \"true\"\n---\n")
        );
        for name in [
            "TRUE", "null", "y", "0x1f", "0o17", "0b11", "1_0e-3", "-1e3",
        ] {
            assert!(misread(name), "{name}");
        }
        for name in ["truth", "e3", "1e", "v2", "0xg", "3d", "on-call"] {
            assert!(!misread(name), "{name}");
        }
    }

    /// Notes put together from pieces in every sort of order: what is read in them is
    /// always where it is said to be, and nothing but tags is ever changed.
    #[test]
    fn whatever_the_note_only_tags_change() {
        const PIECES: [&str; 26] = [
            "tags:", "tag:", " ", "  ", "\n", "\n", "\n", "\r\n", "- ", "[", "]", ",", ", ", "\"",
            "'", "#", "#work", "work", "work/ü", "job", "a", "---\n", "`", "# ", "**", "ß",
        ];
        let mut seed: u64 = 7;
        let mut next = |below: usize| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 33) as usize % below
        };
        let (mut changed, mut refused) = (0, 0);
        for _ in 0..40_000 {
            let mut text = String::from(if next(4) == 0 { "" } else { "---\ntags:" });
            for _ in 0..next(14) {
                text.push_str(PIECES[next(PIECES.len())]);
            }
            text.push_str(if next(4) == 0 { "" } else { "\n---\n#work a\n" });
            let names: Vec<_> = entries(&text).into_iter().map(|entry| entry.name).collect();
            assert_eq!(names, tags::front_matter(&text), "{text:?}");
            let others = |text: &str| -> Vec<String> {
                let names = tags::of_note(text).into_iter();
                names
                    .filter(|name| !name.starts_with("work") && name != "new")
                    .collect()
            };
            for retag in [Retag::rename("work", "new"), Retag::remove("work")] {
                let Some(Ok(Some(after))) = retag.as_ref().map(|retag| retag.apply(&text)) else {
                    refused += usize::from(matches!(retag.map(|it| it.apply(&text)), Some(Err(_))));
                    continue;
                };
                changed += 1;
                assert!(
                    !tags::of_note(&after)
                        .iter()
                        .any(|name| tags::is_under(&tags::key(name), "work"))
                );
                let kept: Vec<_> = others(&after)
                    .into_iter()
                    .filter(|name| !name.starts_with("new/"))
                    .collect();
                assert_eq!(kept, others(&text), "{text:?} {after:?}");
                assert!(!after.replace("\r\n", "").contains('\r'), "{after:?}");
                if retag.is_some_and(|retag| retag.to().is_none()) {
                    // The same characters in the same order, with some taken out. Quotes
                    // may have been put round what is left.
                    let mut before = text.chars();
                    let mut left = after.chars().filter(|character| *character != '"');
                    assert!(left.all(|character| before.any(|was| was == character)));
                }
            }
        }
        assert!(changed > 20_000, "{changed} changed, {refused} refused");
        assert!(
            refused * 20 < changed,
            "{changed} changed, {refused} refused"
        );
    }

    #[test]
    fn a_rename_can_be_followed_and_turned_about() {
        let retag = Retag::rename("work", "Job");
        let named = |name| retag.as_ref().and_then(|retag| retag.named(name));
        assert_eq!(named("work"), Some("Job".to_owned()));
        assert_eq!(named("work/clients"), Some("Job/clients".to_owned()));
        assert_eq!(named("workshop"), None);
        assert_eq!(
            retag.as_ref().and_then(Retag::back),
            Retag::rename("job", "work")
        );
        assert_eq!(Retag::remove("work").and_then(|retag| retag.back()), None);
    }
}

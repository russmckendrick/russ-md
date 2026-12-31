//! Tags (the plan, decision 31 and section 3.13).
//!
//! A tag is `#` and a name written in a note's running text, `#work`, or a nested one,
//! `#work/clients`. The tags written in a note's YAML front matter count too. Tags are
//! read from what the notes say; nothing here writes a note. Renaming a tag or
//! taking it out is [`crate::retag`]'s.
//!
//! What is a tag:
//!
//! - `#` at the start of a line, or after white space, `(` or an emphasis mark (`*`,
//!   `_`, `~`), followed by letters,
//!   digits, `_`, `-` and `/`. The name ends at the first other character, and a `/` at
//!   its end, or a second `/` in a row, is not part of it.
//! - The name has at least one letter. So `#123`, an issue or a number, is not a tag.
//!   `#fff` is, as in other notes apps: a colour written as a tag is written in code.
//! - Not in code, inline code, maths, HTML, a link (its text or its address), a wiki
//!   link, an image or the front matter's text, all found by parsing the note. A
//!   heading's own `#` marks are not tags, since a space follows them; `#Heading` with
//!   no space is not a heading in markdown, and is a tag.
//! - Not after a backslash: `\#tag` is the text `#tag`.
//! - A tag with spaces in it, as Bear writes `#two words#`, is not read: it would make
//!   ordinary text ambiguous, and other markdown tools do not read it.
//!
//! Two tags that differ only in case are the same tag. Its [`key`] is the name in lower
//! case, and a nested tag is also under each tag above it: a note tagged
//! `#work/clients` is listed under `work`.

use std::ops::Range;

use pulldown_cmark::{Event, Parser, Tag, TagEnd};

use crate::links;
use crate::passage;

/// One tag in a note's text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// Where it is in the note, `#` included.
    pub range: Range<usize>,
    /// Its name as written, without the `#`.
    pub name: String,
}

/// Whether `character` can be part of a tag's name.
fn in_name(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, '_' | '-' | '/')
}

/// Whether `name` is a tag's name as it would be written after `#`: only the characters
/// a name can hold, at least one letter, and no `/` at either end or two in a row.
pub fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().all(in_name)
        && name.chars().any(char::is_alphabetic)
        && !name.starts_with('/')
        && !name.ends_with('/')
        && !name.contains("//")
}

/// The tags in what was typed in a field of them, with a space or a comma between, and
/// with or without their marks. What cannot be a tag is left out.
pub fn typed(typed: &str) -> Vec<String> {
    typed
        .split(|c: char| c.is_whitespace() || c == ',')
        .map(|word| word.trim_start_matches('#'))
        .filter(|word| is_name(word))
        .map(str::to_owned)
        .collect()
}

/// The tag that begins with the `#` at byte `at` of `text`, if one does: where its name
/// ends. This looks at the characters only; [`find`] knows which text is running text.
pub fn at(text: &str, at: usize) -> Option<usize> {
    if text.as_bytes().get(at) != Some(&b'#') {
        return None;
    }
    let before = text[..at].chars().next_back();
    if before
        .is_some_and(|before| !before.is_whitespace() && !matches!(before, '(' | '*' | '_' | '~'))
    {
        return None;
    }
    let start = at + 1;
    let mut end = start;
    for (offset, character) in text[start..].char_indices() {
        if !in_name(character) {
            break;
        }
        // A second `/` in a row ends the name before the first.
        if character == '/' && text[start..start + offset].ends_with('/') {
            end = start + offset - 1;
            break;
        }
        end = start + offset + character.len_utf8();
    }
    while text[start..end].ends_with('/') {
        end -= 1;
    }
    is_name(&text[start..end]).then_some(end)
}

/// The tag being typed at the caret. `before` is the caret's line up to the caret; the
/// answer is where the name after its `#` starts. A `#` alone is not one yet, since it may
/// be a heading's.
pub fn typing(before: &str) -> Option<usize> {
    let hash = before.rfind('#')?;
    let typed = &before[hash + 1..];
    let begins = typed.chars().next().is_some_and(char::is_alphanumeric);
    if !begins || !typed.chars().all(in_name) || typed.contains("//") {
        return None;
    }
    // What `at` asks of the character before, by asking it of a tag that is whole.
    at(&format!("{}#a", &before[..hash]), hash)?;
    // Inside inline code a hash is a hash, and in a link's address it is part of it.
    let in_code = before[..hash].matches('`').count() % 2 == 1;
    let in_address = before[..hash]
        .rfind("](")
        .is_some_and(|open| !before[open..hash].contains(')'));
    (!in_code && !in_address).then_some(hash + 1)
}

/// The tags that finish what has been typed, as places in `known`, which holds each tag's
/// name and how many notes and links have it. Those that begin with it come first, then
/// those with a part that does, as `clients` in `work/clients`; the most used first in
/// each. Nothing is offered once a whole tag has been typed, so that `↩` ends the line.
pub fn offer(typed: &str, known: &[(&str, usize)], most: usize) -> Vec<usize> {
    let typed = key(typed);
    let mut offered: Vec<(bool, usize, usize)> = Vec::new();
    for (place, (name, count)) in known.iter().enumerate() {
        let name = key(name);
        if name == typed {
            return Vec::new();
        }
        let begins = name.starts_with(&typed);
        if begins
            || name
                .match_indices('/')
                .any(|(at, _)| name[at + 1..].starts_with(&typed))
        {
            offered.push((begins, *count, place));
        }
    }
    offered.sort_by_key(|(begins, count, place)| (!begins, std::cmp::Reverse(*count), *place));
    offered.truncate(most);
    offered.into_iter().map(|(_, _, place)| place).collect()
}

/// The tags in a note's running text, in order. Front matter is not running text; its
/// tags are [`front_matter`]'s.
pub fn find(text: &str) -> Vec<Found> {
    if !text.contains('#') {
        return Vec::new();
    }
    // A byte order mark would hide the front matter's opening rule from the parser.
    let shift = if text.starts_with('\u{feff}') {
        '\u{feff}'.len_utf8()
    } else {
        0
    };
    let body = &text[shift..];
    let mut found: Vec<Found> = Vec::new();
    // How deep the parser is inside something whose text is not running text.
    let mut inside = 0usize;
    for (event, range) in Parser::new_ext(body, links::options()).into_offset_iter() {
        match event {
            Event::Start(
                Tag::Link { .. }
                | Tag::Image { .. }
                | Tag::CodeBlock(_)
                | Tag::HtmlBlock
                | Tag::MetadataBlock(_),
            ) => inside += 1,
            Event::End(
                TagEnd::Link
                | TagEnd::Image
                | TagEnd::CodeBlock
                | TagEnd::HtmlBlock
                | TagEnd::MetadataBlock(_),
            ) => inside = inside.saturating_sub(1),
            Event::Text(_) if inside == 0 => {
                let range = range.start + shift..range.end + shift;
                let written = &text[range.clone()];
                for (offset, _) in written.match_indices('#') {
                    let hash = range.start + offset;
                    // A tag the text before already found, or one met again where the
                    // parser split the text.
                    if found.last().is_some_and(|last| hash < last.range.end) {
                        continue;
                    }
                    if let Some(end) = at(text, hash) {
                        found.push(Found {
                            range: hash..end,
                            name: text[hash + 1..end].to_owned(),
                        });
                    }
                }
            }
            _ => {}
        }
    }
    found
}

/// The tags in a note's YAML front matter, as written there, in order: the `tags` key
/// (or `tag`), as a list in brackets, `tags: [work, reading]`, as a list of lines each
/// starting `- `, or as names after the key separated by commas or spaces. Quotes and a
/// leading `#` are taken off. A name that could not be written as a tag is left out.
pub fn front_matter(text: &str) -> Vec<String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Some(front) = passage::front_matter(text) else {
        return Vec::new();
    };
    let lines: Vec<&str> = text[front]
        .lines()
        .skip(1)
        .map(|line| line.trim_end_matches('\r'))
        .collect();
    // The closing rule is the last line.
    let lines = &lines[..lines.len().saturating_sub(1)];
    let mut names = Vec::new();
    let mut ix = 0;
    while ix < lines.len() {
        let line = lines[ix];
        ix += 1;
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        if !matches!(key, "tags" | "tag") {
            continue;
        }
        let value = value.trim();
        if let Some(flow) = value.strip_prefix('[') {
            // A list in brackets, which may run on to the lines below.
            let mut items = String::from(flow);
            while !items.contains(']') && ix < lines.len() {
                items.push(',');
                items.push_str(lines[ix]);
                ix += 1;
            }
            let items = items.split(']').next().unwrap_or_default();
            names.extend(items.split(',').filter_map(item));
        } else if value.is_empty() || value.starts_with('#') && item(value).is_none() {
            // A list of lines below the key, each `- name`, indented or not.
            while ix < lines.len() {
                let Some(entry) = lines[ix].trim_start().strip_prefix('-') else {
                    break;
                };
                if !entry.is_empty() && !entry.starts_with([' ', '\t']) {
                    break;
                }
                names.extend(item(entry));
                ix += 1;
            }
        } else {
            names.extend(
                value
                    .split(|character: char| character == ',' || character.is_whitespace())
                    .filter_map(item),
            );
        }
    }
    names
}

/// One name from a list in front matter, without quotes or a leading `#`.
fn item(written: &str) -> Option<String> {
    let written = written.trim();
    let unquoted = written
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .or_else(|| {
            written
                .strip_prefix('\'')
                .and_then(|rest| rest.strip_suffix('\''))
        })
        .unwrap_or(written)
        .trim();
    let name = unquoted.strip_prefix('#').unwrap_or(unquoted);
    is_name(name).then(|| name.to_owned())
}

/// The tag a name stands for: the name in lower case. Two names with the same key are
/// one tag.
pub fn key(name: &str) -> String {
    name.to_lowercase()
}

/// Every tag a note has, front matter first and then its text, each once, by its
/// [`key`], as first written.
pub fn of_note(text: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    let body = find(text).into_iter().map(|found| found.name);
    for name in front_matter(text).into_iter().chain(body) {
        let key = key(&name);
        if !keys.contains(&key) {
            keys.push(key);
            names.push(name);
        }
    }
    names
}

/// The keys of these tags, each once, with every tag above a nested one.
pub fn keys(names: &[String]) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    for name in names {
        let key = key(name);
        for above in with_parents(&key) {
            if !keys.iter().any(|known| known == above) {
                keys.push(above.to_owned());
            }
        }
    }
    keys
}

/// The tags of a note but for those that are in the lines of its todos, as written.
pub fn beside_todos(text: &str, todos: &[passage::Task]) -> Vec<String> {
    let mut names = front_matter(text);
    let in_a_todo = |at: usize| {
        // The last box before it, if the line has not ended since.
        let last = todos.partition_point(|todo| todo.marker.start < at);
        let todo = last.checked_sub(1).and_then(|last| todos.get(last));
        todo.is_some_and(|todo| !text[todo.marker.end..at].contains('\n'))
    };
    let body = find(text).into_iter();
    let body = body.filter(|found| !in_a_todo(found.range.start));
    names.extend(body.map(|found| found.name));
    names
}

/// The tag `key` and each tag above it, the highest first: `work`, then `work/clients`.
pub fn with_parents(key: &str) -> impl Iterator<Item = &str> {
    key.match_indices('/')
        .map(|(at, _)| &key[..at])
        .chain(std::iter::once(key))
}

/// Whether a note with the tag `has` is listed under the tag `wanted`: the same tag, or
/// one nested under it. Both are keys.
pub fn is_under(has: &str, wanted: &str) -> bool {
    has == wanted
        || has
            .strip_prefix(wanted)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// The tag being typed in a search: a word that is `#` and a name. Its key.
pub fn searched(word: &str) -> Option<String> {
    let name = word.strip_prefix('#')?;
    is_name(name).then(|| key(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(text: &str) -> Vec<String> {
        find(text).into_iter().map(|found| found.name).collect()
    }

    #[test]
    fn a_tag_being_typed_is_found_and_a_heading_or_an_address_is_not() {
        assert_eq!(typing("See #wor"), Some(5));
        assert_eq!(typing("#w"), Some(1));
        assert_eq!(typing("(#work/cl"), Some(2));
        for not in [
            "#", "##", "## Head", "# Head", "C#s", "page#sec", "\\#wor", "`#wor", "[a](b #c",
            "#wor k", "#-a", "#a//b",
        ] {
            assert_eq!(typing(not), None, "{not}");
        }
        assert_eq!(typing("[a](b) #c"), Some(8));
    }

    #[test]
    fn the_most_used_tag_that_begins_with_what_is_typed_is_offered_first() {
        let known = [
            ("Work", 3),
            ("work/clients", 1),
            ("home", 9),
            ("workshop", 7),
            ("team/work", 20),
        ];
        assert_eq!(offer("wor", &known, 8), [3, 0, 1, 4]);
        assert_eq!(offer("WOR", &known, 2), [3, 0]);
        assert_eq!(offer("cl", &known, 8), [1]);
        assert_eq!(offer("work/", &known, 8), [1]);
        // A whole tag is left as it is, and one nobody has is a new one.
        assert!(offer("work", &known, 8).is_empty());
        assert!(offer("garden", &known, 8).is_empty());
    }

    #[test]
    fn a_tag_is_a_hash_and_a_name_in_running_text() {
        assert_eq!(names("#work"), ["work"]);
        assert_eq!(
            names("Sketched it. #design and #work/clients."),
            ["design", "work/clients"]
        );
        assert_eq!(
            names("(#aside) and - #in_list, #with-dash"),
            ["aside", "in_list", "with-dash"]
        );
        assert_eq!(names("Ünïcode #café #日本"), ["café", "日本"]);
        let found = find("See #work.");
        assert_eq!(found[0].range, 4..9);
    }

    #[test]
    fn a_heading_mark_is_not_a_tag_but_a_tag_in_a_heading_is() {
        assert!(names("# Heading\n\n## Another\n").is_empty());
        assert_eq!(names("## Notes #work\n"), ["work"]);
        // With no space, `#Heading` is not a heading in markdown, and is a tag.
        assert_eq!(names("#Heading\n"), ["Heading"]);
    }

    #[test]
    fn numbers_are_not_tags_and_colours_are() {
        assert!(names("Fixed in #123 and #4/5, ticket #2024").is_empty());
        assert_eq!(names("#v2 and #fff"), ["v2", "fff"]);
    }

    #[test]
    fn code_links_html_maths_and_front_matter_hold_no_tags() {
        let text = "---\ntags: [front]\ntitle: \"#not\"\n---\n\
            `#inline` and $#maths$\n\n\
            ```\n#fenced\n```\n\n    #indented\n\n\
            <div>#html</div>\n\n\
            [#label](https://example.com/#fragment) ![#alt](a.png)\n\n\
            [[Note#Heading]] [[#Heading]] [[Some #thing]]\n\n\
            https://example.com/page#section <https://example.com/#auto>\n\n\
            \\#escaped and #real\n";
        assert_eq!(names(text), ["real"]);
    }

    #[test]
    fn a_hash_inside_a_word_or_after_a_mark_is_not_a_tag() {
        assert!(names("C#, F#m, a#b, issue#12, ##double").is_empty());
        assert!(names("#/slash #-dash-only-no #_").contains(&"-dash-only-no".to_owned()));
        assert!(!names("#/slash").contains(&"/slash".to_owned()));
    }

    #[test]
    fn a_name_ends_before_a_slash_at_its_end_or_two_in_a_row() {
        assert_eq!(names("#work/ and #a//b"), ["work", "a"]);
        assert_eq!(names("#work/clients/acme"), ["work/clients/acme"]);
    }

    #[test]
    fn emphasis_and_lists_and_quotes_and_tables_hold_tags() {
        let text = "- [ ] task #todo\n> quoted #quote\n\n**#bold** and *#em*\n\n\
            | a | b |\n|---|---|\n| #cell | x |\n\n[^1]\n\n[^1]: note #foot\n";
        assert_eq!(names(text), ["todo", "quote", "bold", "em", "cell", "foot"]);
    }

    #[test]
    fn a_byte_order_mark_and_windows_line_ends_change_nothing() {
        let text = "\u{feff}---\r\ntags: [a]\r\n---\r\nText #b\r\n";
        let found = find(text);
        assert_eq!(found.len(), 1);
        assert_eq!(&text[found[0].range.clone()], "#b");
        assert_eq!(front_matter(text), ["a"]);
    }

    #[test]
    fn front_matter_tags_are_read_in_each_form() {
        assert_eq!(
            front_matter("---\ntags: [sample, export]\n---\n"),
            ["sample", "export"]
        );
        assert_eq!(
            front_matter("---\ntitle: x\ntags:\n  - one\n  - \"two\"\n- '#three'\nother: y\n---\n"),
            ["one", "two", "three"]
        );
        assert_eq!(
            front_matter("---\ntags: work, home\n---\n"),
            ["work", "home"]
        );
        assert_eq!(front_matter("---\ntag: solo\n---\n"), ["solo"]);
        assert_eq!(front_matter("---\ntags: [a,\n  b]\n---\n"), ["a", "b"]);
        assert_eq!(
            front_matter("---\ntags: [\"#a/b\", 123, 'with space']\n---\n"),
            ["a/b"]
        );
        // No front matter, or front matter with no tags.
        assert!(front_matter("tags: [a]\n").is_empty());
        assert!(front_matter("---\ntitle: x\n---\n").is_empty());
        assert!(front_matter("---\nmytags: [a]\n---\n").is_empty());
    }

    #[test]
    fn a_notes_tags_are_each_once_whatever_their_case() {
        let text = "---\ntags: [Work]\n---\n#work and #Reading and #reading/books\n";
        assert_eq!(of_note(text), ["Work", "Reading", "reading/books"]);
    }

    #[test]
    fn a_nested_tag_is_under_each_tag_above_it() {
        assert_eq!(
            with_parents("a/b/c").collect::<Vec<_>>(),
            ["a", "a/b", "a/b/c"]
        );
        assert_eq!(with_parents("a").collect::<Vec<_>>(), ["a"]);
        assert!(is_under("work/clients", "work"));
        assert!(is_under("work", "work"));
        assert!(!is_under("workshop", "work"));
        assert!(!is_under("work", "work/clients"));
    }

    #[test]
    fn a_tag_typed_in_a_search_is_read_as_one() {
        assert_eq!(searched("#Work"), Some("work".to_owned()));
        assert_eq!(searched("#123"), None);
        assert_eq!(searched("work"), None);
    }

    #[test]
    fn nothing_is_found_in_a_note_with_no_hash() {
        assert!(find("plain text").is_empty());
        assert!(of_note("").is_empty());
    }

    #[test]
    fn tags_are_typed_with_or_without_their_marks() {
        assert_eq!(typed("#type, code/rust  12 "), ["type", "code/rust"]);
    }
}

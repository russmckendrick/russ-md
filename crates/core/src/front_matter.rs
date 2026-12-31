//! The fields of a note's YAML front matter, as they are shown under its tags (the plan,
//! section 3.13).
//!
//! This is not a YAML parser. It reads the shapes that people write by hand, a word, a
//! number, a date, a sentence or a list, and gives back as [`Value::Source`] whatever is
//! more than that, so that nothing in the front matter is shown as something it is not.
//!
//! The one thing here that changes a note is [`with_status`], for the board of notes: it gives
//! a note a status, or takes it away, and leaves every other byte as it is.

use std::borrow::Cow;

use crate::links::fold;
use crate::{passage, retag, tags};

/// One field of a note's front matter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    /// Its name as written, without quotes. Empty for lines that belong to no field.
    pub name: String,
    pub value: Value,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    /// One value on one line, without the quotes round it. Empty when none is given.
    Plain(String),
    /// A list of such values.
    List(Vec<String>),
    /// Anything more, as it is written, moved left as far as it goes.
    Source(String),
}

impl Value {
    /// The value as it is shown, a list with commas between its items.
    pub fn shown(&self) -> Cow<'_, str> {
        match self {
            Self::Plain(value) | Self::Source(value) => Cow::Borrowed(value),
            Self::List(values) => Cow::Owned(values.join(", ")),
        }
    }
}

/// The fields of a note's front matter, in order, but for its tags, which are shown as
/// tags are ([`crate::tags::front_matter`]).
pub fn fields(note: &str) -> Vec<Field> {
    let note = note.strip_prefix('\u{feff}').unwrap_or(note);
    let Some(front) = passage::front_matter(note) else {
        return Vec::new();
    };
    let lines: Vec<&str> = note[front].lines().skip(1).collect();
    // The closing rule is the last line.
    let lines = &lines[..lines.len().saturating_sub(1)];
    let mut fields: Vec<Field> = Vec::new();
    let mut ix = 0;
    while let Some(line) = lines.get(ix) {
        ix += 1;
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((name, value)) = named(line) else {
            // It belongs to no field, so it is shown as it is, with the rest like it.
            match fields.last_mut() {
                Some(Field {
                    name,
                    value: Value::Source(source),
                }) if name.is_empty() => {
                    source.push('\n');
                    source.push_str(line.trim_end());
                }
                _ => fields.push(Field {
                    name: String::new(),
                    value: Value::Source(line.trim_end().to_owned()),
                }),
            }
            continue;
        };
        let below = ix;
        let mut is_open = value.starts_with('[') && !value.contains(']');
        while let Some(line) = lines.get(ix).filter(|line| goes_on(line, value, is_open)) {
            is_open &= !line.contains(']');
            ix += 1;
        }
        if !matches!(name, "tags" | "tag") {
            fields.push(Field {
                name: name.to_owned(),
                value: read(value, &lines[below..ix]),
            });
        }
    }
    fields
}

/// The other names a note has, as Obsidian writes them: the list in `aliases:`, or one name
/// or several with commas between them. In order, each once whatever its case.
pub fn aliases(note: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for field in fields(note) {
        if !["aliases", "alias"]
            .iter()
            .any(|name| field.name.eq_ignore_ascii_case(name))
        {
            continue;
        }
        let given: Vec<String> = match field.value {
            Value::List(given) => given,
            Value::Plain(given) => given.split(',').map(str::to_owned).collect(),
            Value::Source(_) => Vec::new(),
        };
        for name in given {
            let name = name.trim();
            let is_known = names.iter().any(|known| fold(known) == fold(name));
            if !name.is_empty() && !is_known {
                names.push(name.to_owned());
            }
        }
    }
    names
}

/// The field that says which column of a board a note is in ([`crate::note_board`]).
const STATUS: &str = "status";

fn is_status(name: &str) -> bool {
    name.eq_ignore_ascii_case(STATUS)
}

/// What a note says its status is, on one line. `None` when it says nothing.
pub fn status(note: &str) -> Option<String> {
    let field = fields(note)
        .into_iter()
        .find(|field| is_status(&field.name));
    let shown = field?.value.shown().into_owned();
    let line = shown.split_whitespace().collect::<Vec<_>>().join(" ");
    (!line.is_empty()).then_some(line)
}

/// The front matter of the note is written in a way that this cannot change without changing
/// more than was asked for, so the note is left alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotExactly;

/// `note`, which has plain line endings, with its status as `to`, or with none. `Ok(None)` when
/// it says so already. A note with no front matter is given some, and one whose front matter
/// was only its status loses it.
pub fn with_status(note: &str, to: Option<&str>) -> Result<Option<String>, NotExactly> {
    if status(note).as_deref() == to {
        return Ok(None);
    }
    let changed = put_status(note, to).ok_or(NotExactly)?;
    let others = |note: &str| {
        let mut others = fields(note);
        others.retain(|field| !is_status(&field.name));
        others
    };
    let body = |note: &str| {
        let front = passage::front_matter(note).map_or(0, |front| front.end);
        note[front..].to_owned()
    };
    let is_exact = status(&changed).as_deref() == to
        && others(&changed) == others(note)
        && tags::front_matter(&changed) == tags::front_matter(note)
        && body(&changed) == body(note);
    is_exact.then_some(Some(changed)).ok_or(NotExactly)
}

fn put_status(note: &str, to: Option<&str>) -> Option<String> {
    let Some(front) = passage::front_matter(note) else {
        return to.map(|to| format!("---\n{STATUS}: {}\n---\n{note}", in_yaml(to, false)));
    };
    let all = fields(note);
    // Something in it belongs to no field, so it is not a list of fields.
    if all.iter().any(|field| field.name.is_empty()) {
        return None;
    }
    let mut lines: Vec<&str> = note[front.clone()].split_inclusive('\n').collect();
    let at = lines
        .iter()
        .position(|line| named(line.trim_end()).is_some_and(|(name, _)| is_status(name)));
    let line: String;
    match (at, to) {
        (Some(at), to) => {
            let is_plain = all.iter().find(|field| is_status(&field.name));
            if !matches!(is_plain?.value, Value::Plain(_)) {
                return None;
            }
            match to {
                Some(to) => {
                    line = valued(lines[at], to)?;
                    lines[at] = &line;
                }
                None => {
                    lines.remove(at);
                    // The rules are left, and nothing between them.
                    let inside = &lines[1..lines.len() - 1];
                    if inside.iter().all(|line| line.trim().is_empty()) {
                        lines.clear();
                    }
                }
            }
        }
        (None, Some(to)) => {
            line = format!("{STATUS}: {}\n", in_yaml(to, false));
            lines.insert(lines.len() - 1, &line);
        }
        (None, None) => return None,
    }
    Some(lines.concat() + &note[front.end..])
}

/// The line of a field with another value on it. What is around the value stays.
fn valued(line: &str, to: &str) -> Option<String> {
    let (_, value) = named(line.trim_end())?;
    let (name, rest) = line.split_at(line.find(':')? + 1);
    if value.is_empty() {
        let after = if rest.trim().is_empty() { "\n" } else { rest };
        return Some(format!("{name} {}{after}", in_yaml(to, false)));
    }
    let start = rest.len() - rest.trim_start().len();
    let quoted = value.starts_with(['"', '\'']);
    Some(format!(
        "{name}{}{}{}",
        &rest[..start],
        in_yaml(to, quoted),
        &rest[start + value.len()..]
    ))
}

/// A value as YAML has it: in quotes where it would be read as something else without them, or
/// where they are wanted.
fn in_yaml(value: &str, quoted: bool) -> String {
    let is_word = value.starts_with(char::is_alphanumeric)
        && !value.ends_with(':')
        && !value.contains(": ")
        && !value.contains(" #")
        && value.parse::<f64>().is_err()
        && !retag::misread(value);
    if is_word && !quoted {
        value.to_owned()
    } else if value.contains(['"', '\\']) {
        format!("'{}'", value.replace('\'', "''"))
    } else {
        format!("\"{value}\"")
    }
}

/// The name of the field a line begins, and what follows it on the line.
fn named(line: &str) -> Option<(&str, &str)> {
    if line.starts_with([' ', '\t', '-', '[', '{', '?']) {
        return None;
    }
    let (name, value) = match quoted(line) {
        Some((name, rest)) => (name, rest.trim_start().strip_prefix(':')?),
        // A colon with no space after it is part of the name, as in an address.
        None => line.char_indices().find_map(|(at, letter)| {
            let rest = &line[at + letter.len_utf8()..];
            (letter == ':' && (rest.is_empty() || rest.starts_with([' ', '\t', '\r'])))
                .then(|| (line[..at].trim_end(), rest))
        })?,
    };
    (!name.is_empty()).then(|| (name, without_comment(value)))
}

/// Whether a line below a field with `value` beside its name is part of that field. A list
/// may stand as far to the left as the name does, and so may one in brackets while its
/// bracket `is_open`.
fn goes_on(line: &str, value: &str, is_open: bool) -> bool {
    line.trim().is_empty()
        || line.starts_with([' ', '\t', '#'])
        || (value.is_empty() && (line == "-" || line.starts_with("- ")))
        || (is_open && named(line).is_none())
}

/// The value of a field, from what is beside its name and the lines below that are its own.
fn read(value: &str, below: &[&str]) -> Value {
    // What is after its last line is between this field and the next.
    let says = |line: &&str| !line.trim().is_empty() && !line.starts_with('#');
    let below = &below[..below.iter().rposition(says).map_or(0, |last| last + 1)];
    let simple = if below.is_empty() {
        match value.strip_prefix('[') {
            Some(list) => in_brackets(list).map(Value::List),
            None => plain(value).map(Value::Plain),
        }
    } else if value.is_empty() {
        below
            .iter()
            .filter(|line| !without_comment(line).is_empty())
            .map(|line| {
                let item = line.trim_start().strip_prefix('-')?;
                let item = without_comment(item);
                // A list in a list, or fields in one, is more than a list of values.
                let is_more = item.starts_with("- ") || named(item).is_some();
                (!is_more).then(|| plain(item))?
            })
            .collect::<Option<Vec<_>>>()
            .map(|items| match items.is_empty() {
                // There was only a comment.
                true => Value::Plain(String::new()),
                false => Value::List(items),
            })
    } else {
        // A list in brackets may run on to the lines below.
        value.strip_prefix('[').and_then(|list| {
            let below = below.iter().map(|line| without_comment(line));
            let whole: Vec<&str> = std::iter::once(list).chain(below).collect();
            in_brackets(&whole.join(" ")).map(Value::List)
        })
    };
    simple.unwrap_or_else(|| Value::Source(as_written(value, below)))
}

/// The values of a list in brackets, from after the bracket that opens it.
fn in_brackets(list: &str) -> Option<Vec<String>> {
    let mut rest = list.trim_start();
    let mut items = Vec::new();
    loop {
        if let Some(after) = rest.strip_prefix(']') {
            return after.trim().is_empty().then_some(items);
        }
        let end = match quoted(rest) {
            Some((_, after)) => rest.len() - after.trim_start().len(),
            None => rest.find([',', ']'])?,
        };
        let item = rest[..end].trim();
        if item.contains(['[', '{', '}']) && quoted(item).is_none() {
            return None;
        }
        items.push(plain(item)?);
        rest = rest[end..].trim_start();
        match rest.strip_prefix(',') {
            Some(after) => rest = after.trim_start(),
            None if rest.starts_with(']') => {}
            None => return None,
        }
    }
}

/// One value as it is to be read: without its quotes, or `None` when it is more than that.
fn plain(value: &str) -> Option<String> {
    if let Some((inside, after)) = quoted(value) {
        // An escape is left for whoever wrote it to read.
        let has_escape = value.starts_with('"') && inside.contains('\\');
        return (after.trim().is_empty() && !has_escape).then(|| inside.replace("''", "'"));
    }
    // These begin a mapping, a block of text, a reference or a type in YAML.
    let begins_more =
        value.starts_with(['"', '\'', '{', '[', '|', '>', '&', '*', '!', '%', '@', '`']);
    (!begins_more).then(|| value.to_owned())
}

/// What is between the quotes `text` begins with, and what comes after them.
fn quoted(text: &str) -> Option<(&str, &str)> {
    let quote = text
        .chars()
        .next()
        .filter(|first| matches!(first, '"' | '\''))?;
    let inside = &text[1..];
    let mut letters = inside.char_indices().peekable();
    while let Some((at, letter)) = letters.next() {
        if letter == '\\' && quote == '"' {
            letters.next();
        } else if letter == quote {
            // Two single quotes are one in the text.
            if quote == '\'' && letters.next_if(|(_, next)| *next == '\'').is_some() {
                continue;
            }
            return Some((&inside[..at], &inside[at + 1..]));
        }
    }
    None
}

/// `text` without the space round it and a comment at its end.
fn without_comment(text: &str) -> &str {
    let text = text.trim();
    let from = quoted(text).map_or(0, |(_, after)| text.len() - after.len());
    if from == 0 && text.starts_with('#') {
        return "";
    }
    let comment = text[from..]
        .match_indices('#')
        .find(|(at, _)| text[..from + at].ends_with([' ', '\t']));
    comment.map_or(text, |(at, _)| text[..from + at].trim_end())
}

/// A field's value as it is written, the lines below moved left by what they all have.
fn as_written(value: &str, below: &[&str]) -> String {
    let indent = |line: &&str| line.len() - line.trim_start_matches([' ', '\t']).len();
    let shared = below
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(indent)
        .min()
        .unwrap_or(0);
    let below = below
        .iter()
        .map(|line| line.get(shared..).unwrap_or_default().trim_end());
    std::iter::once(value)
        .filter(|value| !value.is_empty())
        .chain(below)
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(front: &str) -> Vec<(String, Value)> {
        fields(&format!("---\n{front}\n---\n# Note\n"))
            .into_iter()
            .map(|field| (field.name, field.value))
            .collect()
    }

    fn plain(name: &str, value: &str) -> (String, Value) {
        (name.to_owned(), Value::Plain(value.to_owned()))
    }

    fn list(name: &str, values: &[&str]) -> (String, Value) {
        let values = values.iter().map(|value| (*value).to_owned()).collect();
        (name.to_owned(), Value::List(values))
    }

    fn source(name: &str, value: &str) -> (String, Value) {
        (name.to_owned(), Value::Source(value.to_owned()))
    }

    #[test]
    fn a_value_is_given_as_it_is_written() {
        assert_eq!(
            of(
                "title: Kickoff\n\n# About it\ndate: 2026-12-31\nrating: 4.50\ndone: false\n\
                summary: What we agreed, and why: a start\nsource: https://example.com/a#b\n\
                saved: 2026-12-25T14:32:00\nReading time: 4 min\nmood:"
            ),
            [
                plain("title", "Kickoff"),
                plain("date", "2026-12-31"),
                plain("rating", "4.50"),
                plain("done", "false"),
                plain("summary", "What we agreed, and why: a start"),
                plain("source", "https://example.com/a#b"),
                plain("saved", "2026-12-25T14:32:00"),
                plain("Reading time", "4 min"),
                plain("mood", ""),
            ]
        );
    }

    #[test]
    fn quotes_and_comments_are_left_out() {
        assert_eq!(
            of(
                "# Not a field\na: \"Saturday: late\" # why\nb: 'It''s on'\nc: \"[[Kickoff]]\"\n\
                \"d e\": 1 # one\nf: # nothing yet\n  # nor here\ng: \"a # b\"\nh: C#"
            ),
            [
                plain("a", "Saturday: late"),
                plain("b", "It's on"),
                plain("c", "[[Kickoff]]"),
                plain("d e", "1"),
                plain("f", ""),
                plain("g", "a # b"),
                plain("h", "C#"),
            ]
        );
    }

    #[test]
    fn a_list_is_read_however_it_is_written() {
        let both = ["Sam", "Priya, on Fridays"];
        for written in [
            "people: [Sam, \"Priya, on Fridays\"]",
            "people: [Sam, 'Priya, on Fridays',] # two",
            "people: [\n  Sam,\n  \"Priya, on Fridays\"\n]",
            "people: [\nSam,\n'Priya, on Fridays']",
            "people:\n  - Sam\n  - Priya, on Fridays",
            "people:\n- Sam\n\n# and\n- \"Priya, on Fridays\"\n",
        ] {
            assert_eq!(
                of(&format!("{written}\nnext: 1")),
                [list("people", &both), plain("next", "1")],
                "{written}"
            );
        }
        assert_eq!(of("people: []"), [list("people", &[])]);
    }

    #[test]
    fn anything_more_is_given_as_its_source() {
        assert_eq!(
            of(
                "author:\n  name: Sam\n  sites:\n    - a\nplace: {town: York}\n\
                text: |\n  One\n\n  Two\nlong: a\n  b\nesc: \"a\\tb\"\npairs:\n  - a: 1\n    b: 2\n\
                nested: [[a, b], c]\nopen: [a, b\nlink: [[Kickoff]]\nref: *a\nlast: 1"
            ),
            [
                source("author", "name: Sam\nsites:\n  - a"),
                source("place", "{town: York}"),
                source("text", "|\nOne\n\nTwo"),
                source("long", "a\nb"),
                source("esc", "\"a\\tb\""),
                source("pairs", "- a: 1\n  b: 2"),
                source("nested", "[[a, b], c]"),
                source("open", "[a, b"),
                source("link", "[[Kickoff]]"),
                source("ref", "*a"),
                plain("last", "1"),
            ]
        );
    }

    #[test]
    fn a_line_that_is_no_field_is_not_lost() {
        assert_eq!(
            of("Just some words\nand more\na: 1\n{b: 2}"),
            [
                source("", "Just some words\nand more"),
                plain("a", "1"),
                source("", "{b: 2}"),
            ]
        );
    }

    #[test]
    fn tags_are_not_among_the_fields() {
        for tags in [
            "tags: [a, b]",
            "tags:\n  - a\n- b",
            "tag: a",
            "tags: [\na\n]",
        ] {
            assert_eq!(of(&format!("{tags}\nx: 1")), [plain("x", "1")], "{tags}");
        }
        assert_eq!(fields("# No front matter\na: 1\n"), []);
        assert_eq!(fields("---\na: 1\n"), []);
        assert_eq!(fields("---\n---\n"), []);
        // A byte order mark, and the line endings of Windows.
        let field = Field {
            name: "a".to_owned(),
            value: Value::Plain("1".to_owned()),
        };
        assert_eq!(fields("\u{feff}---\r\na: 1\r\n---\r\nText"), [field]);
    }

    /// Whatever is written there, reading it ends and does not stop the app.
    #[test]
    fn nothing_written_there_is_a_fault() {
        let bits = [
            "a:", " ", "\n", "- ", "[", "]", "\"", "'", ",", "#", "é", "\t", "\\", "|", "{", ":",
            "\r", "tags:",
        ];
        let mut state = 7usize;
        for _ in 0..20_000 {
            let mut front = String::new();
            for _ in 0..12 {
                state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345) & 0x7fff_ffff;
                front.push_str(bits[(state >> 8) % bits.len()]);
            }
            of(&front);
        }
    }

    #[test]
    fn the_other_names_of_a_note_are_a_list_or_words_with_commas_between_them() {
        let named = |fields: &str| aliases(&format!("---\n{fields}\n---\n\n# Title\n"));
        assert_eq!(named("aliases: [Kick, \"AC/DC\"]"), ["Kick", "AC/DC"]);
        assert_eq!(
            named("aliases:\n  - Kick off\n  - Smith, John"),
            ["Kick off", "Smith, John"]
        );
        assert_eq!(named("Aliases: Kick, The start"), ["Kick", "The start"]);
        assert_eq!(
            named("alias: Kick\naliases:\n- kick\n- Start"),
            ["Kick", "Start"]
        );
        assert!(named("aliases:").is_empty());
        assert!(named("aliases:\n  first: Kick").is_empty());
        assert!(aliases("# Title\n\naliases: Kick\n").is_empty());
    }

    // ----- The status -------------------------------------------------------------------

    const BODY: &str = "# Note\n\nstatus: not this\n";

    /// What the lines between the rules are once the status is `to`. The body never changes.
    fn set(front: &str, to: Option<&str>) -> Result<String, NotExactly> {
        let changed = with_status(&format!("---\n{front}---\n{BODY}"), to)?;
        let changed = changed.unwrap_or_default();
        let front = changed.strip_suffix(BODY).unwrap_or("the body changed");
        let front = front.strip_prefix("---\n").unwrap_or(front);
        Ok(front.strip_suffix("---\n").unwrap_or(front).to_owned())
    }

    #[test]
    fn a_status_is_changed_and_nothing_round_it() {
        for (front, now) in [
            ("status: draft\n", "status: done\n"),
            (
                "title: A\nstatus: draft\ndue: 1\n",
                "title: A\nstatus: done\ndue: 1\n",
            ),
            ("status:   draft  # so far\n", "status:   done  # so far\n"),
            ("status: \"in review\"\n", "status: \"done\"\n"),
            ("status: 'draft'\n", "status: \"done\"\n"),
            ("Status: draft\n", "Status: done\n"),
            ("status:\ntags: [a]\n", "status: done\ntags: [a]\n"),
            ("status: # none yet\n", "status: done # none yet\n"),
            (
                "tags:\n  - a\n  - b\n",
                "tags:\n  - a\n  - b\nstatus: done\n",
            ),
            (
                "text: |\n  status: draft\n",
                "text: |\n  status: draft\nstatus: done\n",
            ),
        ] {
            assert_eq!(set(front, Some("done")).as_deref(), Ok(now), "{front}");
        }
    }

    #[test]
    fn a_status_is_taken_away_with_its_line() {
        let kept = set("title: A\nstatus: draft\n# more\n", None);
        assert_eq!(kept.as_deref(), Ok("title: A\n# more\n"));
        // The rules go when nothing else was between them.
        assert_eq!(set("status: draft\n", None).as_deref(), Ok(""));
        assert_eq!(with_status("# Note\n", None), Ok(None));
    }

    #[test]
    fn a_status_that_yaml_would_misread_is_in_quotes() {
        for (to, written) in [
            ("In progress", "In progress"),
            ("on hold", "on hold"),
            ("yes", "\"yes\""),
            ("10", "\"10\""),
            ("#1", "\"#1\""),
            ("next: week", "\"next: week\""),
            ("a #b", "\"a #b\""),
            ("“so far”", "\"“so far”\""),
            ("5\" wide", "5\" wide"),
            ("Pete's \"copy\"", "Pete's \"copy\""),
            ("\"Pete's\" copy", "'\"Pete''s\" copy'"),
        ] {
            let now = format!("status: {written}\n");
            assert_eq!(set("status: draft\n", Some(to)), Ok(now.clone()), "{to}");
            assert_eq!(status(&format!("---\n{now}---\n")).as_deref(), Some(to));
        }
    }

    #[test]
    fn what_is_more_than_a_word_is_not_changed() {
        for front in [
            "status: [draft, late]\n",
            "status:\n  - draft\n",
            "status: |\n  draft\n",
            "status:\n  now: draft\n",
            // Not a list of fields at all.
            "- a\n- b\n",
            "{title: A}\n",
        ] {
            assert_eq!(set(front, Some("done")), Err(NotExactly), "{front}");
        }
        // Another one would count once the first had gone.
        assert_eq!(set("status: a\nstatus: b\n", None), Err(NotExactly));
    }

    #[test]
    fn a_status_is_read_from_every_form() {
        let read = |front: &str| status(&format!("---\n{front}\n---\n"));
        assert_eq!(read("STATUS: Draft").as_deref(), Some("Draft"));
        assert_eq!(
            read("status: [draft, late]").as_deref(),
            Some("draft, late")
        );
        assert_eq!(
            read("status: |\n  still\n  open").as_deref(),
            Some("| still open")
        );
        assert_eq!(read("status:"), None);
        assert_eq!(status("status: draft\n"), None);
    }
}

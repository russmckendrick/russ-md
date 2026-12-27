//! What a line that begins with `/` offers: a table, a list, an image and the other things
//! a note is made of, by name (the plan, section 3.36). The app and the terminal version
//! both ask here what to offer for what has been typed and what choosing one writes, so
//! that they offer the same things in the same order.
//!
//! The slash and what is typed after it are taken out again in the same change that puts
//! the thing in, so undo takes back one step. Nothing here touches the disk or an editor.

use crate::lang;
use std::ops::Range;

use crate::callout::{self, Callout};
use crate::dates::{self, LocalTime};
use crate::formatting::Change;
use crate::sketch::{self, Family};
use crate::table::{self, Size};

/// The most that is typed after a slash before it is taken to be writing.
const LONGEST: usize = 24;

/// Something that can be put in at a slash.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Insertion {
    /// A heading of the first, second or third level.
    Heading(u8),
    BulletedList,
    NumberedList,
    Task,
    Quotation,
    Table,
    /// An image or another file, which the user chooses.
    File,
    /// An image fetched from the web.
    ImageAddress,
    /// A link to another note, which is chosen from the list that comes after `[[`.
    NoteLink,
    Callout(Callout),
    Diagram(Family),
    CodeBlock,
    Formula,
    Divider,
    /// Today in words.
    Day,
    /// Today as `2026-12-27`.
    Date,
    Time,
}

/// Everything there is, in the order it is offered.
const ALL: [Insertion; 28] = [
    Insertion::Heading(1),
    Insertion::Heading(2),
    Insertion::Heading(3),
    Insertion::BulletedList,
    Insertion::NumberedList,
    Insertion::Task,
    Insertion::Quotation,
    Insertion::Table,
    Insertion::File,
    Insertion::ImageAddress,
    Insertion::NoteLink,
    Insertion::Callout(Callout::Note),
    Insertion::Callout(Callout::Tip),
    Insertion::Callout(Callout::Important),
    Insertion::Callout(Callout::Warning),
    Insertion::Callout(Callout::Caution),
    Insertion::Diagram(Family::Flowchart),
    Insertion::Diagram(Family::Sequence),
    Insertion::Diagram(Family::State),
    Insertion::Diagram(Family::Class),
    Insertion::Diagram(Family::Entity),
    Insertion::Diagram(Family::MindMap),
    Insertion::CodeBlock,
    Insertion::Formula,
    Insertion::Divider,
    Insertion::Day,
    Insertion::Date,
    Insertion::Time,
];

impl Insertion {
    /// Its name, as the app and the terminal version say it. One that asks for something
    /// more ends in an ellipsis.
    pub fn name(self) -> String {
        match self {
            Insertion::Heading(1) => lang::common::heading_1().into(),
            Insertion::Heading(2) => lang::common::heading_2().into(),
            Insertion::Heading(_) => lang::common::heading_3().into(),
            Insertion::BulletedList => lang::common::bulleted_list().into(),
            Insertion::NumberedList => lang::common::numbered_list().into(),
            Insertion::Task => lang::common::todo().into(),
            Insertion::Quotation => lang::common::quotation().into(),
            Insertion::Table => lang::inserting::table().into(),
            Insertion::File => lang::inserting::image_or_file().into(),
            Insertion::ImageAddress => lang::inserting::image_from_address().into(),
            Insertion::NoteLink => lang::inserting::link_to_note().into(),
            Insertion::Callout(callout) => lang::inserting::callout(callout.label()),
            Insertion::Diagram(family) => family.name().into(),
            Insertion::CodeBlock => lang::inserting::code_block().into(),
            Insertion::Formula => lang::inserting::formula().into(),
            Insertion::Divider => lang::inserting::divider().into(),
            Insertion::Day => lang::inserting::day().into(),
            Insertion::Date => lang::inserting::date().into(),
            Insertion::Time => lang::inserting::time().into(),
        }
    }

    /// What it is written with, shown beside its name so that it can be typed next time.
    /// A day is shown as it would be written, which in a template is as a word that is
    /// filled in later: `when` is `None` there.
    pub fn hint(self, when: Option<LocalTime>) -> String {
        match self {
            Insertion::Heading(level) => "#".repeat(usize::from(level)),
            Insertion::BulletedList => "-".into(),
            Insertion::NumberedList => "1.".into(),
            Insertion::Task => "- [ ]".into(),
            Insertion::Quotation => ">".into(),
            Insertion::Table => "| |".into(),
            Insertion::File | Insertion::ImageAddress => "![ ]( )".into(),
            Insertion::NoteLink => "[[ ]]".into(),
            Insertion::Callout(callout) => format!("> {}", callout.marker()),
            Insertion::Diagram(_) => "```mermaid".into(),
            Insertion::CodeBlock => "```".into(),
            Insertion::Formula => "$$".into(),
            Insertion::Divider => "---".into(),
            Insertion::Day | Insertion::Date | Insertion::Time => self.moment(when),
        }
    }

    /// Whether the front end has to ask for something before there is anything to write.
    pub fn asks(self) -> bool {
        matches!(self, Insertion::File | Insertion::ImageAddress)
    }

    /// Whether it is there before anything is typed. Of the callouts and the diagrams only
    /// the first is, since there are eleven of them; the others come up by name.
    fn is_common(self) -> bool {
        !matches!(
            self,
            Insertion::Callout(
                Callout::Tip | Callout::Important | Callout::Warning | Callout::Caution
            ) | Insertion::Diagram(
                Family::Sequence | Family::State | Family::Class | Family::Entity | Family::MindMap
            ) | Insertion::ImageAddress
        )
    }

    /// Other words that find it.
    fn words(self) -> &'static [&'static str] {
        match self {
            Insertion::Heading(1) => &["h1", "title"],
            Insertion::Heading(2) => &["h2", "section"],
            Insertion::Heading(_) => &["h3"],
            Insertion::BulletedList => &["ul", "unordered", "points"],
            Insertion::NumberedList => &["ol", "ordered"],
            Insertion::Task => &["task", "checkbox", "tick", "box"],
            Insertion::Quotation => &["quote", "blockquote"],
            Insertion::Table => &["grid", "columns"],
            Insertion::File => &["picture", "photo", "attachment", "pdf"],
            Insertion::ImageAddress => &["picture", "photo", "url", "web"],
            Insertion::NoteLink => &["wiki"],
            Insertion::Callout(_) => &["alert", "admonition"],
            Insertion::Diagram(_) => &["diagram", "mermaid", "chart"],
            Insertion::CodeBlock => &["fence", "pre", "snippet"],
            Insertion::Formula => &["maths", "math", "equation", "latex"],
            Insertion::Divider => &["hr", "rule", "line", "separator"],
            Insertion::Day | Insertion::Date => &["today"],
            Insertion::Time => &["now"],
        }
    }

    /// How well it answers to what was typed, in lower case; less is better.
    fn rank(self, typed: &str) -> Option<u8> {
        let name = self.name().to_lowercase();
        if name.starts_with(typed) {
            Some(0)
        } else if name.split(' ').any(|word| word.starts_with(typed)) {
            Some(1)
        } else {
            self.words()
                .iter()
                .any(|word| word.starts_with(typed))
                .then_some(2)
        }
    }

    fn moment(self, when: Option<LocalTime>) -> String {
        match (self, when) {
            (Insertion::Day, Some(when)) => dates::long_date(when.date),
            (Insertion::Day, None) => "{{day}}".into(),
            (Insertion::Date, Some(when)) => dates::daily_stem(when.date),
            (Insertion::Date, None) => "{{date}}".into(),
            (_, Some(when)) => format!("{:02}:{:02}", when.hour, when.minute),
            (_, None) => "{{time}}".into(),
        }
    }

    /// Puts it on the empty line at `at`, which is where the caret is.
    fn put(
        self,
        text: &str,
        at: usize,
        literal: &[Range<usize>],
        when: Option<LocalTime>,
    ) -> Option<Change> {
        let ending = if text.contains("\r\n") { "\r\n" } else { "\n" };
        // `caret` is where the caret is left, from the start of what is written.
        let write = |with: String, caret: usize| {
            let select = at + caret..at + caret;
            Some(Change {
                range: at..at,
                with,
                select,
            })
        };
        let mark = |mark: &str| write(mark.to_owned(), mark.len());
        // A block with the caret on the line between its marks.
        let fenced = |fence: &str| {
            write(
                format!("{fence}{ending}{ending}{fence}"),
                fence.len() + ending.len(),
            )
        };
        match self {
            Insertion::Heading(level) => {
                mark(&format!("{} ", "#".repeat(usize::from(level.clamp(1, 6)))))
            }
            Insertion::BulletedList => mark("- "),
            Insertion::NumberedList => mark("1. "),
            Insertion::Task => mark("- [ ] "),
            Insertion::Quotation => mark("> "),
            Insertion::Table => table::insert(text, at..at, literal, Size::USUAL),
            Insertion::NoteLink => mark("[["),
            Insertion::Callout(callout) => callout::insert(text, at..at, literal, callout),
            Insertion::Diagram(family) => sketch::insert(text, at..at, literal, family),
            Insertion::CodeBlock => fenced("```"),
            Insertion::Formula => fenced("$$"),
            Insertion::Divider => {
                // Straight under a line of text, three dashes make that line a heading.
                let above = text[..at].strip_suffix('\n').unwrap_or_default();
                let above = above.rsplit('\n').next().unwrap_or_default();
                let space = if above.trim().is_empty() { "" } else { ending };
                let rule = format!("{space}---{ending}");
                // On to the line after it, which is written if there is none.
                let caret = rule.len();
                if text[at..].starts_with(ending) {
                    let rule = rule.trim_end_matches(ending).to_owned();
                    write(rule, caret)
                } else {
                    write(rule, caret)
                }
            }
            Insertion::Day | Insertion::Date | Insertion::Time => mark(&self.moment(when)),
            Insertion::File | Insertion::ImageAddress => write(String::new(), 0),
        }
    }
}

/// The slash at the caret and what has been typed after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Typing {
    /// Where the slash and what follows it are, up to the caret, in bytes of the note.
    pub range: Range<usize>,
    /// What follows the slash.
    pub typed: String,
}

/// What is being typed at `caret`, when its line has nothing in it but a slash and what
/// follows it. `before` is the caret's line up to the caret, `after` the rest of it, and
/// `start` where the line begins in the note. Whether the line is code is for the caller
/// to know.
pub fn typing(before: &str, after: &str, start: usize) -> Option<Typing> {
    if !after.trim().is_empty() {
        return None;
    }
    let slash = before.len() - before.trim_start().len();
    let typed = before[slash..].strip_prefix('/')?;
    let is_name = typed.len() <= LONGEST
        && !typed.starts_with(' ')
        && typed
            .chars()
            .all(|character| character.is_alphanumeric() || character == ' ');
    is_name.then(|| Typing {
        range: start + slash..start + before.len(),
        typed: typed.to_owned(),
    })
}

/// What to offer for what was typed after the slash, the best first. With nothing typed
/// it is the common ones, in their own order. Empty when nothing answers to it.
pub fn offer(typed: &str) -> Vec<Insertion> {
    let typed = typed.trim_end().to_lowercase();
    let all = ALL.into_iter();
    if typed.is_empty() {
        return all.filter(|insertion| insertion.is_common()).collect();
    }
    let mut found: Vec<(u8, Insertion)> = all
        .filter_map(|insertion| Some((insertion.rank(&typed)?, insertion)))
        .collect();
    // A stable sort, so that those that answer as well stay in their own order.
    found.sort_by_key(|(rank, _)| *rank);
    found.into_iter().map(|(_, insertion)| insertion).collect()
}

/// Puts `insertion` where the slash is, and takes out the slash and what was typed after
/// it. One that [`Insertion::asks`] only takes those out, and leaves the caret on the
/// empty line. `literal` has the lines that are code or front matter, and `when` is `None`
/// in a template, whose days are filled in later.
pub fn insert(
    text: &str,
    typing: &Typing,
    insertion: Insertion,
    literal: &[Range<usize>],
    when: Option<LocalTime>,
) -> Option<Change> {
    put_at(text, typing, |without, at| {
        insertion.put(without, at, literal, when)
    })
}

/// The same for a table of a size that was asked for. The slash and what was typed after it
/// stay until the size is known.
pub fn insert_table(
    text: &str,
    typing: &Typing,
    size: Size,
    literal: &[Range<usize>],
) -> Option<Change> {
    put_at(text, typing, |without, at| {
        table::insert(without, at..at, literal, size)
    })
}

/// Makes one change of taking the slash out and of what `put` does to the empty line that
/// is left.
fn put_at(
    text: &str,
    typing: &Typing,
    put: impl FnOnce(&str, usize) -> Option<Change>,
) -> Option<Change> {
    let slash = typing.range.clone();
    text.get(slash.clone())?;
    let mut without = text.to_owned();
    without.replace_range(slash.clone(), "");
    let put = put(&without, slash.start)?;
    // One change that does both: what lies between the slash and the place that was
    // written in stays as it is.
    let start = put.range.start.min(slash.start);
    let end = put.range.end.max(slash.start);
    let mut with = without[start..put.range.start].to_owned();
    with.push_str(&put.with);
    with.push_str(&without[put.range.end..end]);
    Some(Change {
        range: start..end + slash.len(),
        with,
        select: put.select,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown;
    use jiff::civil::date;

    const WHEN: LocalTime = LocalTime {
        date: date(2026, 12, 27),
        hour: 9,
        minute: 5,
    };

    /// Chooses the first thing offered for what is typed at the `‸` in the text, and marks
    /// where the caret is afterwards, or `«` and `»` round what is selected.
    fn chosen(text: &str, when: Option<LocalTime>) -> String {
        made(text, when).unwrap_or_else(|| format!("nothing for {text:?}"))
    }

    fn made(text: &str, when: Option<LocalTime>) -> Option<String> {
        let caret = text.find('‸')?;
        let text = text.replace('‸', "");
        let start = text[..caret].rfind('\n').map_or(0, |at| at + 1);
        let end = text[caret..].find('\n').map_or(text.len(), |at| caret + at);
        let typing = typing(&text[start..caret], &text[caret..end], start)?;
        let first = offer(&typing.typed)[0];
        let literal = markdown::scan(&text).literal_lines();
        let change = insert(&text, &typing, first, &literal, when)?;
        let mut made = text.clone();
        made.replace_range(change.range, &change.with);
        if change.select.is_empty() {
            made.insert(change.select.start, '‸');
        } else {
            made.insert(change.select.end, '»');
            made.insert(change.select.start, '«');
        }
        Some(made)
    }

    #[test]
    fn a_slash_is_only_one_on_a_line_of_its_own() {
        let typed = |before: &str, after: &str| typing(before, after, 10).map(|it| it.typed);
        assert_eq!(typed("/", ""), Some(String::new()));
        assert_eq!(typed("/tab", ""), Some("tab".into()));
        assert_eq!(typed("  /heading 2", "\r"), Some("heading 2".into()));
        assert_eq!(typing("  /t", "", 10).map(|it| it.range), Some(12..14));
        for (before, after) in [
            ("", ""),
            ("and/or", ""),
            ("a /table", ""),
            ("/usr/bin", ""),
            ("/ ", ""),
            ("/table", " of contents"),
            ("/this is a whole sentence of writing", ""),
            ("//", ""),
        ] {
            assert_eq!(typed(before, after), None, "{before:?}");
        }
    }

    #[test]
    fn a_table_of_a_size_takes_the_place_of_the_slash() {
        let text = "Before\n/tab\nAfter";
        let made = typing("/tab", "", 7)
            .and_then(|typing| insert_table(text, &typing, Size::of(1, 2), &[]))
            .map(|change| {
                let mut made = text.to_owned();
                made.replace_range(change.range, &change.with);
                made.insert(change.select.start, '‸');
                made
            });
        let table = "Before\n\n| ‸ |\n| --- |\n|  |\n\nAfter";
        assert_eq!(made.as_deref(), Some(table));
    }

    #[test]
    fn what_is_typed_finds_things_by_name_and_by_other_words() {
        let first = |typed: &str| offer(typed).first().map(|found| found.name());
        for (typed, name) in [
            ("tab", "Table…"),
            ("IMG", ""),
            ("image", "Image or File…"),
            ("photo", "Image or File…"),
            ("h2", "Heading 2"),
            ("heading 3", "Heading 3"),
            ("todo", "Todo"),
            ("task", "Todo"),
            ("list", "Bulleted List"),
            ("warn", "Warning Callout"),
            ("callout", "Note Callout"),
            ("mermaid", "Flowchart"),
            ("mind", "Mind Map"),
            ("maths", "Formula"),
            ("hr", "Divider"),
            ("today", "Day"),
            ("date", "Date"),
        ] {
            let found = first(typed).unwrap_or_default();
            assert_eq!(found, name, "{typed}");
        }
        assert_eq!(offer("callout").len(), 5);
        assert_eq!(offer("diagram").len(), 6);
        assert!(offer("nothing").is_empty());
    }

    #[test]
    fn with_nothing_typed_the_common_ones_are_offered_once_each() {
        let common = offer("");
        assert_eq!(common.len(), 18);
        assert_eq!(common[0], Insertion::Heading(1));
        for (at, one) in common.iter().enumerate() {
            assert!(!common[at + 1..].contains(one), "{one:?}");
        }
    }

    #[test]
    fn choosing_one_takes_the_slash_out() {
        for (text, made) in [
            ("One\n\n/head‸\n\nTwo\n", "One\n\n# ‸\n\nTwo\n"),
            ("/bul‸", "- ‸"),
            ("/num‸", "1. ‸"),
            ("/todo‸", "- [ ] ‸"),
            ("/quote‸", "> ‸"),
            ("a\n\n/link‸\n", "a\n\n[[‸\n"),
            ("/code‸\n", "```\n‸\n```\n"),
            ("/math‸", "$$\n‸\n$$"),
            ("/day‸", "Sunday 27 December 2026‸"),
            ("/date‸", "2026-12-27‸"),
            ("/time‸", "09:05‸"),
            ("One\n\n/image‸\n\nTwo\n", "One\n\n‸\n\nTwo\n"),
            ("  /h1‸", "  # ‸"),
        ] {
            assert_eq!(chosen(text, Some(WHEN)), made, "{text:?}");
        }
    }

    #[test]
    fn blocks_go_where_the_slash_was() {
        let table = chosen("One\n\n/table‸\n\nTwo\n", Some(WHEN));
        assert!(table.starts_with("One\n\n| "), "{table}");
        assert!(table.ends_with("\n\nTwo\n"), "{table}");
        assert!(!table.contains("/table"), "{table}");
        let callout = chosen("One\n\n/warning‸\n\nTwo\n", Some(WHEN));
        assert_eq!(callout, "One\n\n> [!WARNING]\n> ‸\n\nTwo\n");
        let diagram = chosen("One\n\n/mind‸\n\nTwo\n", Some(WHEN));
        assert!(
            diagram.starts_with("One\n\n«```mermaid\nmindmap"),
            "{diagram}"
        );
        assert!(diagram.ends_with("```»\n\nTwo\n"), "{diagram}");
    }

    #[test]
    fn a_divider_never_makes_the_line_above_a_heading() {
        for (text, made) in [
            ("One\n/div‸", "One\n\n---\n‸"),
            ("One\n\n/div‸\nTwo\n", "One\n\n---\n‸Two\n"),
            ("/div‸", "---\n‸"),
            ("One\r\n/div‸\r\nTwo\r\n", "One\r\n\r\n---\r\n‸Two\r\n"),
        ] {
            assert_eq!(chosen(text, Some(WHEN)), made, "{text:?}");
        }
    }

    #[test]
    fn a_template_gets_the_word_and_not_the_day() {
        assert_eq!(chosen("/day‸", None), "{{day}}‸");
        assert_eq!(chosen("/date‸", None), "{{date}}‸");
        assert_eq!(chosen("/time‸", None), "{{time}}‸");
        assert_eq!(Insertion::Day.hint(None), "{{day}}");
    }

    #[test]
    fn nothing_is_put_in_code() {
        assert_eq!(made("```\n/table‸\n```\n", Some(WHEN)), None);
        assert_eq!(made("```\n/callout‸\n```\n", Some(WHEN)), None);
    }
}

//! The todos as a board (the plan, section 6.2, part 34a).
//!
//! The column a todo is in is written in the todo's own line, as the day it is due is, so
//! that it goes wherever the line goes and any other app shows it:
//!
//! ```markdown
//! - [ ] Write the copy status:doing due:2027-01-04
//! ```
//!
//! One with no mark is in To do and one that is ticked is in Done, whatever its mark says, so
//! nothing that was written before there was a board has to change. The columns between those
//! two are the user's own, named in Settings. A mark that is none of theirs, because it was
//! typed or came from another Mac, has a column of its own after Done, so that no todo is out
//! of sight.

use std::collections::BTreeMap;
use std::ops::Range;

use crate::due::{self, Time};
use crate::lang;
use crate::todo::{Group, Item};

/// What stands before the status.
pub const MARK: &str = "status:";

/// The words for the first column and the last. They are not a status: a todo is in To do
/// when it has none, and in Done when its box is ticked.
const RESERVED: [&str; 3] = ["to-do", "todo", "done"];

/// Whether `character` can be in a status as it is written.
fn in_key(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, '-' | '_')
}

/// A column's name as it is written after the mark: in lower case, with a hyphen for each
/// space and for anything else that a mark cannot hold. `On hold` is `on-hold`.
pub fn key(name: &str) -> String {
    let lower = name.to_lowercase();
    let words = lower.split(|character: char| !in_key(character));
    let words: Vec<&str> = words.filter(|word| !word.is_empty()).collect();
    words.join("-")
}

/// The marks in the text of a todo: where each is, and the status it gives.
fn marks(text: &str) -> impl Iterator<Item = (Range<usize>, String)> {
    due::marked(text, MARK).filter_map(|(range, word)| {
        let is_status = !word.is_empty() && word.chars().all(in_key);
        let key = word.to_lowercase();
        // A word for To do or Done says nothing that the box does not. It is left as it is.
        (is_status && !RESERVED.contains(&key.as_str())).then(|| {
            let end = range.start + MARK.len() + word.len();
            (range.start..end, key)
        })
    })
}

/// Where the todo that says `text` has its status, and what it is. The first counts.
pub fn find(text: &str) -> Option<(Range<usize>, String)> {
    marks(text).next()
}

/// A todo's text without its status, and with everything else it says.
pub fn without(text: &str) -> String {
    let mut bare = text.to_owned();
    // A second one would count once the first had gone.
    while let Some((range, _)) = find(&bare) {
        bare = due::cut(&bare, range);
    }
    bare
}

/// A todo's text given a status, or none. `None` when it says so already.
pub fn with(text: &str, status: Option<&str>) -> Option<String> {
    let changed = match (find(text), status) {
        (Some((_, had)), Some(status)) if had == status => return None,
        (Some((range, _)), Some(status)) => {
            format!(
                "{}{MARK}{status}{}",
                &text[..range.start],
                &text[range.end..]
            )
        }
        (None, Some(status)) => {
            let text = text.trim_end();
            let space = if text.is_empty() { "" } else { " " };
            format!("{text}{space}{MARK}{status}")
        }
        (_, None) => without(text),
    };
    (changed != text).then_some(changed)
}

/// Where the status being typed after the mark starts in `before`, the caret's line up to the
/// caret, when the line is a todo's.
pub fn typing(before: &str) -> Option<usize> {
    due::typing_after(before, MARK)
}

// ----- The columns ----------------------------------------------------------------------

/// A column of the board.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Column {
    /// Those with no status.
    ToDo,
    /// Those with this one, as it is written.
    Status(String),
    /// Those that are ticked.
    Done,
}

impl Column {
    /// The one that an item is in.
    pub fn of(item: &Item) -> Column {
        if item.done {
            Column::Done
        } else {
            Column::while_open(item)
        }
    }

    /// The one that it is in while it is not ticked, and goes back to when the tick is taken
    /// off.
    pub fn while_open(item: &Item) -> Column {
        match &item.status {
            Some(status) => Column::Status(status.clone()),
            None => Column::ToDo,
        }
    }
}

/// Why the names typed for the columns were not taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// It has no letter or number to be written as.
    Unwritable(String),
    /// It is a name for To do or Done, which are there already.
    Taken(String),
    /// Two of them would be written alike.
    Twice(String),
}

impl Refused {
    pub fn said(&self) -> String {
        match self {
            Refused::Unwritable(name) => lang::todos::a_column_needs_a_letter(name),
            Refused::Taken(name) => lang::todos::that_column_is_there_already(name),
            Refused::Twice(name) => lang::todos::two_columns_are_called(name),
        }
    }
}

/// The user's own columns, in order: each as it is written and as it is shown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Columns(Vec<(String, String)>);

impl Columns {
    /// Those named in the settings. A name that cannot be one, which only a file written by
    /// hand can hold, is passed over.
    pub fn named<'a>(names: impl IntoIterator<Item = &'a String>) -> Columns {
        let mut columns = Columns::default();
        for name in names {
            let _ = columns.add(name);
        }
        columns
    }

    /// Reads what was typed: the names with commas between them. Nothing typed is no columns
    /// between To do and Done.
    pub fn typed(typed: &str) -> Result<Columns, Refused> {
        let mut columns = Columns::default();
        for name in typed.split(',').filter(|name| !name.trim().is_empty()) {
            columns.add(name)?;
        }
        Ok(columns)
    }

    fn add(&mut self, name: &str) -> Result<(), Refused> {
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        let key = key(&name);
        if !key.chars().any(char::is_alphanumeric) {
            return Err(Refused::Unwritable(name));
        }
        if RESERVED.contains(&key.as_str()) {
            return Err(Refused::Taken(name));
        }
        if self.0.iter().any(|(known, _)| *known == key) {
            return Err(Refused::Twice(name));
        }
        self.0.push((key, name));
        Ok(())
    }

    /// Their names, as the settings keep them.
    pub fn names(&self) -> Vec<String> {
        self.0.iter().map(|(_, name)| name.clone()).collect()
    }

    /// The same as they are typed.
    pub fn written(&self) -> String {
        self.names().join(", ")
    }

    /// The columns a todo can be put in, in the order the board has them.
    pub fn all(&self) -> Vec<Column> {
        let own = self.0.iter().map(|(key, _)| Column::Status(key.clone()));
        [Column::ToDo]
            .into_iter()
            .chain(own)
            .chain([Column::Done])
            .collect()
    }

    /// The columns to choose from for a todo: those there are, and its own when that is none
    /// of them.
    pub fn for_item(&self, item: &Item) -> Vec<Column> {
        let mut all = self.all();
        let own = Column::while_open(item);
        if !all.contains(&own) {
            all.push(own);
        }
        all
    }

    /// What a column is called. One that the user has not named is called what its mark says,
    /// `on-hold` as `On hold`.
    pub fn name(&self, column: &Column) -> String {
        let status = match column {
            Column::ToDo => return lang::todos::to_do().to_owned(),
            Column::Done => return lang::common::done().to_owned(),
            Column::Status(status) => status,
        };
        if let Some((_, name)) = self.0.iter().find(|(key, _)| key == status) {
            return name.clone();
        }
        let words = status.replace(['-', '_'], " ");
        let mut letters = words.chars();
        let first = letters.next().into_iter().flat_map(char::to_uppercase);
        first.chain(letters).collect()
    }

    /// The status of an item as it is shown beside it in a list. `None` when it has none, or
    /// when its box says more.
    pub fn status(&self, item: &Item) -> Option<String> {
        (!item.done && item.status.is_some()).then(|| self.name(&Column::while_open(item)))
    }

    /// The column that is called this, or written so: `Doing`, `on hold`, `on-hold`, `to do`.
    pub fn called(&self, name: &str) -> Option<Column> {
        let key = key(name);
        match key.as_str() {
            "to-do" | "todo" => Some(Column::ToDo),
            "done" => Some(Column::Done),
            _ => {
                let known = self.0.iter().any(|(known, _)| *known == key);
                known.then_some(Column::Status(key))
            }
        }
    }

    /// What may be going to be typed after the mark, each as it is written and as it is shown.
    pub fn offer(&self, typed: &str) -> Vec<(String, String)> {
        let typed = typed.to_lowercase();
        let starts = |(key, name): &&(String, String)| {
            *key != typed && (key.starts_with(&typed) || name.to_lowercase().starts_with(&typed))
        };
        self.0.iter().filter(starts).cloned().collect()
    }
}

// ----- The board ------------------------------------------------------------------------

/// A column with the todos in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lane {
    pub column: Column,
    pub name: String,
    /// Each as the place of its group in the list of them, and its own in that group.
    pub items: Vec<(usize, usize)>,
}

/// The columns of the board, with the items that `column_of` puts in one: those with a day
/// first, by the day and the time, and then the others, in the order their notes have. A
/// status that is none of the user's has a column at the end.
pub fn board(
    groups: &[Group],
    columns: &Columns,
    column_of: impl Fn(&Group, &Item) -> Option<Column>,
) -> Vec<Lane> {
    type Due = (bool, Option<crate::dates::Date>, Time);
    type Place = (usize, usize);
    let mut found: BTreeMap<Column, Vec<(Due, Place)>> = BTreeMap::new();
    for (at, group) in groups.iter().enumerate() {
        for (number, item) in group.items.iter().enumerate() {
            if let Some(column) = column_of(group, item) {
                let due = (item.due.is_none(), item.due, item.time.unwrap_or((24, 0)));
                found.entry(column).or_default().push((due, (at, number)));
            }
        }
    }
    let mut lanes: Vec<Column> = columns.all();
    let others = found.keys().filter(|column| !lanes.contains(column));
    let others: Vec<Column> = others.cloned().collect();
    lanes.extend(others);
    lanes
        .into_iter()
        .map(|column| {
            let mut items = found.remove(&column).unwrap_or_default();
            items.sort_by_key(|(due, _)| *due);
            Lane {
                name: columns.name(&column),
                items: items.into_iter().map(|(_, at)| at).collect(),
                column,
            }
        })
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn columns(names: &str) -> Columns {
        Columns::typed(names).unwrap()
    }

    fn status(text: &str) -> Option<String> {
        find(text).map(|(_, status)| status)
    }

    #[test]
    fn a_status_is_read_from_the_line() {
        for (text, said) in [
            ("Write the copy status:doing due:2027-01-04", Some("doing")),
            ("status:on-hold Write", Some("on-hold")),
            ("Write (STATUS:Doing).", None),
            ("Write STATUS:Doing.", Some("doing")),
            ("Write status:in_review, then rest", Some("in_review")),
            // What is no status is only words.
            ("Ask for the status: it is late", None),
            ("Write status:done", None),
            ("Write status:to-do", None),
            ("Run `git status:doing` again", None),
            ("Read status:a/b", None),
            ("Nothing", None),
        ] {
            assert_eq!(status(text).as_deref(), said, "{text}");
        }
    }

    #[test]
    fn a_status_is_written_changed_and_taken_off() {
        assert_eq!(
            with("Write the copy", Some("doing")).as_deref(),
            Some("Write the copy status:doing")
        );
        assert_eq!(
            with("Write status:doing due:2027-01-04", Some("on-hold")).as_deref(),
            Some("Write status:on-hold due:2027-01-04")
        );
        assert_eq!(
            with("Write status:doing due:2027-01-04", None).as_deref(),
            Some("Write due:2027-01-04")
        );
        assert_eq!(with("status:doing Write", None).as_deref(), Some("Write"));
        assert_eq!(with("", Some("doing")).as_deref(), Some("status:doing"));
        // It says so already, whatever the case.
        assert_eq!(with("Write status:doing", Some("doing")), None);
        assert_eq!(with("Write", None), None);
        // A second one does not take the place of the first.
        assert_eq!(
            with("Write status:doing status:late", None).as_deref(),
            Some("Write")
        );
        // The day and the rest of the line are not touched.
        assert_eq!(
            without("A  b status:doing at:09:00 due:2027-01-04"),
            "A  b at:09:00 due:2027-01-04"
        );
    }

    #[test]
    fn the_names_typed_for_the_columns_are_read_or_refused() {
        let named = columns(" Doing ,, On  hold,Review ");
        assert_eq!(named.names(), ["Doing", "On hold", "Review"]);
        assert_eq!(named.written(), "Doing, On hold, Review");
        assert_eq!(columns("").all(), [Column::ToDo, Column::Done]);
        for (typed, refused) in [
            ("Doing, Done", Refused::Taken("Done".to_owned())),
            ("to do", Refused::Taken("to do".to_owned())),
            ("On hold, on-hold", Refused::Twice("on-hold".to_owned())),
            ("Doing, !?", Refused::Unwritable("!?".to_owned())),
            ("-", Refused::Unwritable("-".to_owned())),
        ] {
            assert_eq!(Columns::typed(typed), Err(refused), "{typed}");
        }
        // From a file written by hand, what can be used is.
        let by_hand = ["Doing", "Done", "doing", "Late"].map(str::to_owned);
        assert_eq!(Columns::named(&by_hand).names(), ["Doing", "Late"]);
    }

    #[test]
    fn a_column_has_the_name_the_user_gave_it_or_what_its_mark_says() {
        let named = columns("Doing, R&D");
        let name = |status: &str| named.name(&Column::Status(status.to_owned()));
        assert_eq!(name("doing"), "Doing");
        assert_eq!(name("r-d"), "R&D");
        assert_eq!(name("on-hold"), "On hold");
        assert_eq!(name("élan"), "Élan");
        assert_eq!(named.called("r&d"), Some(Column::Status("r-d".to_owned())));
        assert_eq!(named.called("To do"), Some(Column::ToDo));
        assert_eq!(named.called("done"), Some(Column::Done));
        assert_eq!(named.called("late"), None);
        // A todo with a status of its own can still be put back in it.
        let odd = Item::saying(1, false, "Wait status:late".to_owned());
        assert_eq!(
            named.for_item(&odd).last(),
            Some(&Column::Status("late".to_owned()))
        );
        assert_eq!(named.status(&odd).as_deref(), Some("Late"));
    }

    #[test]
    fn the_columns_are_offered_as_a_status_is_typed() {
        let named = columns("Doing, On hold");
        let offered = |typed: &str| -> Vec<String> {
            let offered = named.offer(typed).into_iter();
            offered.map(|(written, _)| written).collect()
        };
        assert_eq!(offered(""), ["doing", "on-hold"]);
        assert_eq!(offered("On"), ["on-hold"]);
        assert_eq!(offered("on h"), ["on-hold"]);
        // Nothing once it is whole.
        assert!(offered("doing").is_empty());
        assert_eq!(
            typing("- [ ] Write status:do"),
            Some("- [ ] Write status:".len())
        );
        assert_eq!(typing("Write status:do"), None);
    }

    #[test]
    fn the_board_has_every_todo_in_a_column_by_its_day() {
        let of = |title: &str, items: &[(bool, &str)]| Group {
            rel: format!("{title}.md").into(),
            title: title.to_owned(),
            daily: None,
            items: items
                .iter()
                .enumerate()
                .map(|(at, (done, text))| Item::saying(at + 1, *done, (*text).to_owned()))
                .collect(),
        };
        let groups = [
            of(
                "One",
                &[
                    (false, "Plain"),
                    (false, "Later due:2027-02-01"),
                    (false, "Write status:doing"),
                    (true, "Ticked status:doing"),
                    (false, "Wait status:late"),
                ],
            ),
            of(
                "Two",
                &[
                    (false, "Sooner due:2027-01-04"),
                    (false, "First due:2027-01-04 at:09:00"),
                    (false, "Send status:doing due:2027-01-05"),
                    (true, "Old"),
                ],
            ),
        ];
        let shown = |lanes: Vec<Lane>| -> Vec<(String, Vec<String>)> {
            let words = |(group, item): &(usize, usize)| groups[*group].items[*item].shown.clone();
            let lane = |lane: Lane| (lane.name, lane.items.iter().map(words).collect());
            lanes.into_iter().map(lane).collect()
        };
        let lane = |name: &str, items: &[&str]| {
            let items = items.iter().map(|item| (*item).to_owned()).collect();
            (name.to_owned(), items)
        };
        let all = board(&groups, &columns("Doing, Review"), |_, item| {
            Some(Column::of(item))
        });
        assert_eq!(
            shown(all),
            [
                lane("To do", &["First", "Sooner", "Later", "Plain"]),
                lane("Doing", &["Send", "Write"]),
                lane("Review", &[]),
                lane("Done", &["Ticked", "Old"]),
                lane("Late", &["Wait"]),
            ]
        );
        // What is not listed is on no column, and Done is there all the same.
        let open = board(&groups, &columns(""), |_, item| {
            (!item.done).then(|| Column::of(item))
        });
        assert_eq!(
            open.iter().map(|lane| lane.items.len()).collect::<Vec<_>>(),
            [4, 0, 2, 1]
        );
    }
}

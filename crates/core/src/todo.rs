//! Todos: the Todo section at the top of a daily note, the items added to it, and every
//! checkbox item in the notes gathered into one list (the plan, section 3.14).
//!
//! A new daily note is made with a Todo section under its date:
//!
//! ```markdown
//! # Sunday 20 December 2026
//!
//! ## Todo
//!
//! - [ ] Book the room
//! - [ ] Send the agenda
//! ```
//!
//! An item is added at the top of the list in that section, so the latest comes first. A
//! daily note made before the section existed, or one where it was taken out, is given the
//! section only when an item is added to it: under the note's title, or at the top of its
//! body when it has none.
//! Nothing else in the note changes. Front matter, a byte order mark and Windows line
//! endings are kept.
//!
//! Nothing here reads a clock: the date is an argument.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use jiff::civil::Date;

use crate::board::{self, Column};
use crate::due::When;
use crate::library::{self, Library, Places};
use crate::lines::Lines;
use crate::passage::{self, Task};
use crate::repeat::{self, Every, Followed};
use crate::vault::{self, Saved};
use crate::{Error, Result, daily, dates, due, lang, note, outside, template, text};

/// What the section is headed. A heading that says `Todo`, `To do`, `To-do` or `Todos`,
/// in any case and at any level, is taken as the section.
pub const HEADING: &str = "Todo";

/// How many times an item is tried again when something else writes the note between
/// reading it and writing it, as an entry is.
const TRIES: usize = 5;

/// The section's heading line, as a new daily note has it.
pub fn heading_line() -> String {
    format!("## {HEADING}")
}

/// Whether a heading's text names the Todo section.
pub fn is_heading(text: &str) -> bool {
    let folded: String = text
        .trim()
        .chars()
        .filter(|character| !matches!(character, ' ' | '-'))
        .flat_map(char::to_lowercase)
        .collect();
    matches!(folded.as_str(), "todo" | "todos")
}

/// The items in what was typed: one for each line with something on it, with white space
/// taken off and any list mark or box typed out of habit dropped, so that `- [ ] Call Sam`
/// is the item `Call Sam` and not `- [ ] - [ ] Call Sam`.
pub fn items(typed: &str) -> Vec<String> {
    typed
        .lines()
        .filter_map(|line| {
            let mut rest = line.trim();
            for mark in ["- ", "* ", "+ "] {
                if let Some(inner) = rest.strip_prefix(mark) {
                    rest = inner.trim_start();
                    break;
                }
            }
            for task in ["[ ]", "[x]", "[X]"] {
                if let Some(inner) = rest.strip_prefix(task) {
                    rest = inner.trim_start();
                    break;
                }
            }
            (!rest.is_empty()).then(|| rest.to_owned())
        })
        .collect()
}

/// Text to put into a note, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Insertion {
    /// In bytes of the note.
    pub at: usize,
    pub text: String,
}

impl Insertion {
    /// The note with this put in.
    pub fn apply(&self, note: &str) -> String {
        let mut changed = String::with_capacity(note.len() + self.text.len());
        changed.push_str(&note[..self.at]);
        changed.push_str(&self.text);
        changed.push_str(&note[self.at..]);
        changed
    }
}

/// What to put into `note` to add what was typed to its Todo section, making the section
/// if the note has none. `note` is the note's text as the editor holds it, with `\n` line
/// ends. A day typed as a word after `due:` becomes its date, counted from `today`.
/// `None` when nothing but white space was typed.
pub fn insertion(note: &str, typed: &str, today: Date) -> Option<Insertion> {
    let items = items(&due::settle(typed, today));
    if items.is_empty() {
        return None;
    }
    let headings = passage::headings(note);
    let found = headings
        .iter()
        .enumerate()
        .find(|(_, heading)| is_heading(&heading.text));
    let Some((number, heading)) = found else {
        return Some(new_section(note, &headings, &items));
    };
    // The section runs to the next heading at its level or above, or to the end.
    let end = headings[number + 1..]
        .iter()
        .find(|next| next.level <= heading.level)
        .map_or(note.len(), |next| next.range.start);
    let after_heading = line_end(note, heading.range.end);
    let block = |marker: char| {
        items
            .iter()
            .map(|item| format!("{marker} [ ] {item}"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    // The new items go first in the section's list, as items of it, so the latest is at
    // the top.
    let mut start = after_heading;
    for line in note[after_heading..end].split_inclusive('\n') {
        if !line.starts_with([' ', '\t'])
            && let Some(marker) = list_marker(line)
        {
            return Some(Insertion {
                at: start,
                text: format!("{}\n", block(marker)),
            });
        }
        start += line.len();
    }
    // With no list yet, the items go after anything else in the section: the last line in
    // it with anything on it, or where an empty section's blank lines end.
    let mut last: Option<usize> = None;
    let mut start = after_heading;
    for line in note[after_heading..end].split_inclusive('\n') {
        if !line.trim().is_empty() {
            last = Some(start + line.len());
        }
        start += line.len();
    }
    let at = last.unwrap_or(end);
    Some(Insertion {
        at,
        text: join(&note[..at], &block('-'), &note[at..]),
    })
}

/// A Todo section with the items in it, for a note that has none: under the note's title
/// when its body begins with one, and at the top of its body otherwise.
fn new_section(note: &str, headings: &[passage::Heading], items: &[String]) -> Insertion {
    let body = passage::body_start(note);
    let first_line = note[body..]
        .split_inclusive('\n')
        .scan(body, |start, line| {
            let at = *start;
            *start += line.len();
            Some((at, line))
        })
        .find(|(_, line)| !line.trim().is_empty())
        .map(|(at, _)| at);
    let title = first_line.and_then(|first| {
        headings
            .iter()
            .find(|heading| heading.range.start == first && heading.level == 1)
    });
    let at = match title {
        Some(title) => line_end(note, title.range.end),
        None => body,
    };
    let list = items
        .iter()
        .map(|item| format!("- [ ] {item}"))
        .collect::<Vec<_>>()
        .join("\n");
    let block = format!("{}\n\n{list}", heading_line());
    Insertion {
        at,
        text: join(&note[..at], &block, &note[at..]),
    }
}

/// Where the line that `offset` is on ends, after its line break.
fn line_end(text: &str, offset: usize) -> usize {
    text[offset..]
        .find('\n')
        .map_or(text.len(), |found| offset + found + 1)
}

/// The bullet a list item's line starts with, when it is a bullet item, and `-` for a
/// numbered one or the indented lines of an item. `None` for a line that is not in a list.
fn list_marker(line: &str) -> Option<char> {
    if line.starts_with([' ', '\t']) {
        return Some('-');
    }
    let trimmed = line.trim_end();
    for marker in ['-', '*', '+'] {
        if let Some(rest) = trimmed.strip_prefix(marker)
            && (rest.is_empty() || rest.starts_with(' '))
        {
            return Some(marker);
        }
    }
    let digits = trimmed.bytes().take_while(u8::is_ascii_digit).count();
    (digits > 0 && trimmed[digits..].starts_with(['.', ')'])).then_some('-')
}

/// `block` between `before` and `after`, with the line breaks it needs: a blank line on
/// each side. A note that did not end in a
/// line break still does not.
fn join(before: &str, block: &str, after: &str) -> String {
    let lead = if before.is_empty() {
        ""
    } else if before.ends_with("\n\n") {
        if before.ends_with('\n') { "" } else { "\n" }
    } else if before.ends_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    let trail = if after.is_empty() {
        if before.is_empty() || before.ends_with('\n') {
            "\n"
        } else {
            ""
        }
    } else if after.starts_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    format!("{lead}{block}{trail}")
}

/// The contents of a note's file with what was typed added to its Todo section.
/// `contents` is what the file holds, byte order mark and line endings included, and so
/// is what comes back. `None` when there is nothing to add.
pub fn with_items(contents: &str, typed: &str, today: Date) -> Option<String> {
    let (note, format) = text::decode(contents);
    let insertion = insertion(&note, typed, today)?;
    Some(text::encode(&insertion.apply(&note), format))
}

/// Adds what was typed, one item a line, to the Todo section of the daily note for
/// `date`, making the note first if there is none, and returns the note's path inside the
/// notes folder. `None` when nothing but white space was typed; nothing is made or
/// written then.
///
/// As with an entry, the note is written only if it still holds what was read, so an
/// edit made by something else in between is never overwritten.
pub fn add(
    root: &Path,
    days: impl Into<daily::Days>,
    date: Date,
    typed: &str,
) -> Result<Option<PathBuf>> {
    if items(typed).is_empty() {
        return Ok(None);
    }
    let days = days.into();
    let rel = daily::rel(&days.folder, date);
    let path = vault::resolve(root, &rel)?;
    for _ in 0..TRIES {
        daily::ensure(root, &days, date)?;
        let contents = library::read_note(&path)?;
        let Some(added) = with_items(&contents, typed, date) else {
            return Ok(None);
        };
        match vault::save_note(&path, &added, Some(&contents))? {
            Saved::Written => return Ok(Some(rel)),
            Saved::Changed { .. } => {}
        }
    }
    Err(Error::io(
        lang::doing::to_add_to(),
        &path,
        std::io::Error::other(lang::common::the_note_kept_changing_while_it()),
    ))
}

/// Ticks or clears the item on `line` of the note at `path` whose text is `wanted`, as
/// [`passage::set_task`] does, and writes the note if it still holds what was read. An
/// item that is already as asked is left alone. One that comes round again is followed by its
/// next ([`repeat::follow`]). Gives back the lines that were changed, if any were.
pub fn set(
    path: &Path,
    wanted: &str,
    line: usize,
    done: bool,
    today: Date,
) -> Result<Option<Lines>> {
    set_with(path, wanted, line, done, today, &|contents, before| {
        vault::save_note(path, contents, Some(before))
    })
}

/// The same in a file from outside the notes folder, which is saved with the care that one
/// takes ([`crate::outside::save`]).
pub fn set_outside(
    path: &Path,
    wanted: &str,
    line: usize,
    done: bool,
    today: Date,
) -> Result<Option<Lines>> {
    set_with(path, wanted, line, done, today, &|contents, before| {
        outside::save(path, contents, Some(before)).and_then(|saved| match saved {
            outside::Saved::Written => Ok(Saved::Written),
            outside::Saved::Changed { on_disk } => Ok(Saved::Changed { on_disk }),
            outside::Saved::Gone => Err(Error::io(
                lang::doing::to_find(),
                path,
                std::io::ErrorKind::NotFound.into(),
            )),
        })
    })
}

fn set_with(
    path: &Path,
    wanted: &str,
    line: usize,
    done: bool,
    today: Date,
    save: &dyn Fn(&str, &str) -> Result<Saved>,
) -> Result<Option<Lines>> {
    for _ in 0..TRIES {
        let contents = library::read_note(path)?;
        let (whole, format) = text::decode(&contents);
        let changed = match passage::set_task(&whole, wanted, Some(line), done) {
            Ok(changed) => match repeat::follow(&whole, &changed, today) {
                Some((followed, _)) => followed,
                None => changed,
            },
            Err(passage::NoTask::Already) => return Ok(None),
            Err(passage::NoTask::NotFound | passage::NoTask::Several(_)) => {
                return Err(Error::io(
                    lang::doing::to_tick_an_item_in(),
                    path,
                    std::io::Error::other(lang::todos::the_item_is_no_longer_in()),
                ));
            }
        };
        match save(&text::encode(&changed, format), &contents)? {
            Saved::Written => return Ok(Lines::between(&whole, &changed)),
            Saved::Changed { .. } => {}
        }
    }
    Err(Error::io(
        lang::doing::to_tick_an_item_in(),
        path,
        std::io::Error::other(lang::common::the_note_kept_changing_while_it()),
    ))
}

/// What to change about when an item is due.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    /// The day it is due, or none.
    Due(Option<Date>),
    /// How often it comes round, or only once.
    Repeat(Option<Every>),
}

impl Plan {
    /// What Undo calls the change.
    pub fn name(self) -> &'static str {
        match self {
            Plan::Due(_) => lang::todos::change_due_date(),
            Plan::Repeat(_) => lang::todos::change_repeat(),
        }
    }

    /// An item's text with the change made. `None` when it says so already.
    pub fn applied(self, text: &str, today: Date) -> Option<String> {
        match self {
            Plan::Due(due) => due::with(text, due),
            Plan::Repeat(every) => repeat::with(text, every, today),
        }
    }
}

/// `whole`, a note's text with plain line endings, with the change made to the item on `line`
/// that says `wanted`. `None` when it says so already; an error when the item is no longer
/// there.
pub fn planned(
    whole: &str,
    wanted: &str,
    line: usize,
    plan: Plan,
    today: Date,
) -> std::result::Result<Option<String>, passage::NoTask> {
    let task = passage::find_task(whole, wanted, Some(line))?;
    let new = plan.applied(&task.text, today);
    Ok(new.map(|new| saying(whole, &task, &new)))
}

/// A note's text with an item of it in another column of the board.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moved {
    pub whole: String,
    /// What else was done, for one that comes round again.
    pub followed: Vec<Followed>,
}

/// `whole` with the item on `line` that says `wanted` in another column of the board, as
/// [`planned`] changes when one is due. Its status is written or taken off, its box is ticked
/// for Done and cleared for the others, and one that comes round again is followed by its next
/// ([`repeat::follow`]). In Done it keeps the status it had.
pub fn moved(
    whole: &str,
    wanted: &str,
    line: usize,
    to: &Column,
    today: Date,
) -> std::result::Result<Option<Moved>, passage::NoTask> {
    let task = passage::find_task(whole, wanted, Some(line))?;
    // The status first: the box is then the only thing that `follow` sees change.
    let marked = in_column(&task.text, to).map(|new| saying(whole, &task, &new));
    let done = *to == Column::Done;
    let before = marked.as_deref().unwrap_or(whole);
    if task.done == done {
        let followed = Vec::new();
        return Ok(marked.map(|whole| Moved { whole, followed }));
    }
    let mark = task.marker.start + 1;
    let ticked = format!(
        "{}{}{}",
        &before[..mark],
        if done { "x" } else { " " },
        &before[mark + 1..]
    );
    let (whole, followed) = repeat::follow(before, &ticked, today).unwrap_or((ticked, Vec::new()));
    Ok(Some(Moved { whole, followed }))
}

/// An item's text with the status of a column. `None` when nothing in it changes, as for Done.
pub fn in_column(text: &str, to: &Column) -> Option<String> {
    match to {
        Column::ToDo => board::with(text, None),
        Column::Status(status) => board::with(text, Some(status)),
        Column::Done => None,
    }
}

/// `whole` with what an item says changed to `new`.
fn saying(whole: &str, task: &Task, new: &str) -> String {
    // The text is the rest of the box's line without the white space round it.
    let after = task.marker.end;
    let start = after + whole[after..].find(task.text.as_str()).unwrap_or_default();
    // A box with nothing after it needs the space that makes it one.
    let space = if start == after { " " } else { "" };
    let end = start + task.text.len();
    format!("{}{space}{new}{}", &whole[..start], &whole[end..])
}

/// Changes when the item on `line` of the note at `path` is due, as [`set`] ticks one. Gives
/// back what it changed.
pub fn set_plan(
    path: &Path,
    wanted: &str,
    line: usize,
    plan: Plan,
    today: Date,
) -> Result<Option<Lines>> {
    change_item(path, |whole| planned(whole, wanted, line, plan, today))
}

/// Puts the item on `line` of the note at `path` in another column of the board, as
/// [`moved`] does. Gives back what it changed.
pub fn set_column(
    path: &Path,
    wanted: &str,
    line: usize,
    to: &Column,
    today: Date,
) -> Result<Option<Lines>> {
    change_item(path, |whole| {
        moved(whole, wanted, line, to, today).map(|moved| moved.map(|moved| moved.whole))
    })
}

fn change_item(
    path: &Path,
    change: impl Fn(&str) -> std::result::Result<Option<String>, passage::NoTask>,
) -> Result<Option<Lines>> {
    for _ in 0..TRIES {
        let contents = library::read_note(path)?;
        let (whole, format) = text::decode(&contents);
        let changed = match change(&whole) {
            Ok(Some(changed)) => changed,
            Ok(None) => return Ok(None),
            Err(_) => {
                return Err(Error::io(
                    lang::doing::to_change_an_item_in(),
                    path,
                    std::io::Error::other(lang::todos::the_item_is_no_longer_in()),
                ));
            }
        };
        match vault::save_note(path, &text::encode(&changed, format), Some(&contents))? {
            Saved::Written => return Ok(Lines::between(&whole, &changed)),
            Saved::Changed { .. } => {}
        }
    }
    Err(Error::io(
        lang::doing::to_change_an_item_in(),
        path,
        std::io::Error::other(lang::common::the_note_kept_changing_while_it()),
    ))
}

/// A todo's text without what the app shows beside it: when it is due, how often it comes
/// round, and where it is on the board.
pub fn bare(text: &str) -> String {
    board::without(&due::without(text))
}

/// One item in the list of todos.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// The line its box is on, counted from 1.
    pub line: usize,
    pub done: bool,
    /// The rest of the box's line, as written: what [`set`] is given to find it again.
    pub text: String,
    /// The same as plain words, without what is shown beside it ([`bare`]) and the marks of
    /// links and emphasis.
    pub shown: String,
    /// The day it is due, if it says one ([`crate::due`]).
    pub due: Option<Date>,
    /// The time on that day, if it says one.
    pub time: Option<due::Time>,
    /// How often it comes round, if it does ([`crate::repeat`]).
    pub every: Option<Every>,
    /// Where it is on the board while it is not done, as it is written ([`crate::board`]).
    /// `None` is in To do.
    pub status: Option<String>,
}

impl Item {
    pub fn of(task: &Task) -> Self {
        Item::saying(task.line, task.done, task.text.clone())
    }

    /// The item on `line` that says `text`.
    pub fn saying(line: usize, done: bool, text: String) -> Self {
        Item {
            line,
            done,
            shown: note::plain_line(&bare(&text)),
            due: due::date(&text),
            time: due::time(&text),
            every: repeat::every(&text),
            status: board::find(&text).map(|(_, status)| status),
            text,
        }
    }

    /// When it is due, as it is shown: `Today`, `Monday 15:30`.
    pub fn due_label(&self, today: Date) -> Option<String> {
        let label = due::label(self.due?, today);
        Some(match self.time {
            Some(time) => format!("{label} {}", due::clock(time)),
            None => label,
        })
    }
}

/// The items of one note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub rel: PathBuf,
    pub title: String,
    /// The day this note is the daily note for, if it is one.
    pub daily: Option<Date>,
    pub items: Vec<Item>,
}

impl Group {
    /// How many of its items are not done.
    pub fn open(&self) -> usize {
        self.items.iter().filter(|item| !item.done).count()
    }

    /// Ticks or clears the item at `place`, with what [`repeat::follow`] will do to the note
    /// done to the list as well, so that it is right until the note is read again. Says what
    /// that was, with the line it was on in the list.
    pub fn tick(&mut self, place: usize, done: bool, today: Date) -> Option<Followed> {
        let item = self.items.get(place)?;
        // The item and the one above it are all that is looked at, as two lines of a note.
        let above = place.checked_sub(1).and_then(|above| self.items.get(above));
        let above = above.filter(|above| above.line + 1 == item.line);
        let mark = |done: bool| if done { "[x]" } else { "[ ]" };
        let note = |done: bool| {
            let above = above.map_or_else(String::new, |above| {
                format!("- {} {}\n", mark(above.done), above.text)
            });
            format!("{above}- {} {}\n", mark(done), item.text)
        };
        let followed = repeat::follow(&note(!done), &note(done), today);
        let line = item.line;
        self.items[place].done = done;
        match followed.and_then(|(_, mut done)| done.pop()) {
            Some(Followed::Added { text, .. }) => {
                for item in self.items.iter_mut().filter(|item| item.line >= line) {
                    item.line += 1;
                }
                self.items
                    .insert(place, Item::saying(line, false, text.clone()));
                Some(Followed::Added { line, text })
            }
            Some(Followed::Removed { .. }) => {
                self.items.remove(place - 1);
                for item in self.items.iter_mut().filter(|item| item.line >= line) {
                    item.line -= 1;
                }
                Some(Followed::Removed { line: line - 1 })
            }
            None => None,
        }
    }
}

impl Group {
    /// Puts the item at `place` in another column, as [`moved`] will in the note.
    pub fn move_to(&mut self, place: usize, to: &Column, today: Date) -> Option<Followed> {
        let item = self.items.get_mut(place)?;
        if let Some(new) = in_column(&item.text, to) {
            *item = Item::saying(item.line, item.done, new);
        }
        let done = *to == Column::Done;
        (item.done != done)
            .then(|| self.tick(place, done, today))
            .flatten()
    }
}

/// Every note's items, a group to a note, for the Todo view: the daily notes first, the
/// newest day at the top, then the other notes in the library's order, newest edit
/// first. A note with no items is left out, and so is a template, whose boxes are for the
/// notes made from it. `items_of` gives a note's items; a note it has nothing for, such as
/// one not yet read, is left out too.
pub fn gather<'a>(
    library: &Library,
    places: Places,
    mut items_of: impl FnMut(&Path) -> Option<&'a [Task]>,
) -> Vec<Group> {
    let mut days = Vec::new();
    let mut others = Vec::new();
    for listed in &library.notes {
        if template::is_template(places.templates, &listed.rel) {
            continue;
        }
        let Some(tasks) = items_of(&listed.rel).filter(|tasks| !tasks.is_empty()) else {
            continue;
        };
        let daily = library::daily_date(places.daily, &listed.rel);
        let group = Group {
            rel: listed.rel.clone(),
            title: listed.title.clone(),
            daily,
            items: tasks.iter().map(Item::of).collect(),
        };
        if daily.is_some() {
            days.push(group);
        } else {
            others.push(group);
        }
    }
    days.sort_by_key(|group| std::cmp::Reverse(group.daily));
    days.extend(others);
    days
}

/// An item's place: its group's in the list of them, and its own in that group.
type Place = (usize, usize);

/// The items that say when they are due and that `listed` picks out, which is those still to
/// do: the soonest first, each as the place of its group in `groups` and its place in that
/// group. Those due on one day stay in the order their notes have.
pub fn dated(
    groups: &[Group],
    today: Date,
    listed: impl Fn(&Group, &Item) -> bool,
) -> Vec<(When, Vec<Place>)> {
    // Those with a time come in the order of their times, before those with none.
    let mut found: Vec<(Date, due::Time, Place)> = Vec::new();
    for (at, group) in groups.iter().enumerate() {
        for (number, item) in group.items.iter().enumerate() {
            if let Some(due) = item.due.filter(|_| listed(group, item)) {
                found.push((due, item.time.unwrap_or((24, 0)), (at, number)));
            }
        }
    }
    found.sort_by_key(|(due, time, _)| (*due, *time));
    When::ALL
        .into_iter()
        .map(|when| {
            let items = found
                .iter()
                .filter(|(due, _, _)| When::of(*due, today) == when)
                .map(|(_, _, at)| *at)
                .collect::<Vec<_>>();
            (when, items)
        })
        .filter(|(_, items)| !items.is_empty())
        .collect()
}

/// An item on a day of the calendar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OnDay {
    /// The place of its group in the list of them, and its own in that group.
    pub at: (usize, usize),
    /// It is not due that day yet: it repeats, and will be once it has been done until then.
    pub again: bool,
}

/// The items that `listed` picks out, by the days from `first` to `last` that they are due.
/// Those that repeat are on the days they will come round too, after the others of the day.
/// On one day, those with a time come first, in the order of their times.
pub fn by_day(
    groups: &[Group],
    (first, last): (Date, Date),
    listed: impl Fn(&Group, &Item) -> bool,
) -> BTreeMap<Date, Vec<OnDay>> {
    let mut days: BTreeMap<Date, Vec<(bool, due::Time, OnDay)>> = BTreeMap::new();
    for (group_at, group) in groups.iter().enumerate() {
        for (item_at, item) in group.items.iter().enumerate() {
            let Some(due) = item.due.filter(|_| listed(group, item)) else {
                continue;
            };
            let time = item.time.unwrap_or((24, 0));
            let mut put = |date: Date, again: bool| {
                let at = (group_at, item_at);
                let on = OnDay { at, again };
                days.entry(date).or_default().push((again, time, on));
            };
            if (first..=last).contains(&due) {
                put(due, false);
            }
            let Some(every) = item.every.filter(|_| !item.done) else {
                continue;
            };
            // Passing over what is before the first day shown is `next`'s to do.
            let mut date = every.next(due, first.max(dates::add_days(due, 1)));
            while date > due && date <= last {
                put(date, true);
                // Counted from the day it is due, as `next` is when it is ticked.
                let after = every.next(due, dates::add_days(date, 1));
                if after <= date {
                    break;
                }
                date = after;
            }
        }
    }
    days.into_iter()
        .map(|(date, mut items)| {
            items.sort_by_key(|(again, time, _)| (*again, *time));
            (date, items.into_iter().map(|(_, _, on)| on).collect())
        })
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use std::fs;
    use std::time::SystemTime;

    use jiff::civil::date;

    use super::*;
    use crate::library::Note;

    #[test]
    fn the_calendar_has_each_item_on_its_day_and_repeats_after_it() {
        let groups = vec![Group {
            rel: "Plan.md".into(),
            title: "Plan".into(),
            daily: None,
            items: [
                "No time due:2026-12-28",
                "Late due:2026-12-28 at:17:00",
                "Early due:2026-12-28 at:08:00",
                "Weekly due:2026-12-21 every:week",
                "Whenever",
                "Far due:2027-03-01",
                "End due:2026-10-31 every:month",
            ]
            .iter()
            .enumerate()
            .map(|(line, text)| Item::saying(line + 1, false, (*text).to_owned()))
            .collect(),
        }];
        let range = (date(2026, 12, 21), date(2027, 1, 31));
        let days = by_day(&groups, range, |_, _| true);
        let on = |day: Date| -> Vec<(usize, bool)> {
            days.get(&day)
                .into_iter()
                .flatten()
                .map(|on| (on.at.1, on.again))
                .collect()
        };
        assert_eq!(on(date(2026, 12, 21)), [(3, false)]);
        assert_eq!(
            on(date(2026, 12, 28)),
            [(2, false), (1, false), (0, false), (3, true)]
        );
        assert_eq!(on(date(2027, 1, 25)), [(3, true)]);
        // One overdue from before the days shown comes round on those it will.
        assert_eq!(on(date(2026, 12, 31)), [(6, true)]);
        assert_eq!(on(date(2027, 1, 31)), [(6, true)]);
        assert_eq!(days.len(), 8);
        assert!(by_day(&groups, range, |_, item| item.done).is_empty());
    }

    #[test]
    fn an_item_is_moved_from_column_to_column_as_one_change() {
        let today = date(2026, 12, 31);
        let doing = Column::Status("doing".to_owned());
        let go = |note: &str, line: usize, to: &Column| {
            let wanted = passage::tasks(note)
                .into_iter()
                .find(|task| task.line == line)
                .unwrap()
                .text;
            // What the list shows until the note is read again is what the note will hold.
            let mut group = Group {
                rel: "Plan.md".into(),
                title: "Plan".into(),
                daily: None,
                items: passage::tasks(note).iter().map(Item::of).collect(),
            };
            let place = group.items.iter().position(|item| item.line == line);
            group.move_to(place.unwrap(), to, today);
            let changed = moved(note, &wanted, line, to, today).unwrap();
            let changed = changed.map(|moved| moved.whole);
            let now = changed.clone().unwrap_or_else(|| note.to_owned());
            let read: Vec<Item> = passage::tasks(&now).iter().map(Item::of).collect();
            assert_eq!(group.items, read, "{now}");
            changed
        };
        let note = "# Plan\n\n- [ ] Write due:2027-01-04\n- [ ] Send\n";
        let begun = go(note, 3, &doing).unwrap();
        assert_eq!(
            begun,
            "# Plan\n\n- [ ] Write due:2027-01-04 status:doing\n- [ ] Send\n"
        );
        assert_eq!(go(&begun, 3, &doing), None);
        // The status stays with one that is done, and it goes back there or where it is put.
        let done = go(&begun, 3, &Column::Done).unwrap();
        assert!(done.contains("- [x] Write due:2027-01-04 status:doing\n"));
        assert_eq!(go(&done, 3, &doing).as_deref(), Some(begun.as_str()));
        assert_eq!(go(&done, 3, &Column::ToDo).as_deref(), Some(note));
        assert_eq!(
            go(&done, 3, &Column::Status("late".to_owned())).unwrap(),
            note.replace("04\n", "04 status:late\n")
        );
        assert_eq!(
            moved(note, "Gone", 3, &doing, today),
            Err(passage::NoTask::NotFound)
        );
    }

    #[test]
    fn the_next_of_one_that_repeats_begins_in_to_do() {
        let today = date(2026, 12, 31);
        let note = "- [ ] Bins due:2026-12-31 every:week status:doing\n- [ ] Else\n";
        let text = "Bins due:2026-12-31 every:week status:doing";
        let moved = |note: &str, line: usize, to: &Column| {
            let moved = moved(note, text, line, to, today).unwrap();
            moved.unwrap().whole
        };
        let done = moved(note, 1, &Column::Done);
        assert_eq!(
            done,
            "- [ ] Bins due:2027-01-07 every:week\n- [x] Bins due:2026-12-31 every:week status:doing\n- [ ] Else\n"
        );
        // Taken out of Done, the next goes again, unless it has been begun.
        assert_eq!(
            moved(&done, 2, &Column::ToDo),
            "- [ ] Bins due:2026-12-31 every:week\n- [ ] Else\n"
        );
        let begun = done.replace("07 every:week", "07 every:week status:doing");
        let back = moved(&begun, 2, &Column::ToDo);
        assert!(back.starts_with("- [ ] Bins due:2027-01-07 every:week status:doing\n"));
        assert_eq!(passage::tasks(&back).len(), 3);
    }

    #[test]
    fn what_is_shown_beside_an_item_is_not_in_its_words() {
        let item = Item::saying(
            1,
            false,
            "Write the [[Site]] copy status:on-hold due:2027-01-04 at:09:00".to_owned(),
        );
        assert_eq!(item.shown, "Write the Site copy");
        assert_eq!(item.status.as_deref(), Some("on-hold"));
        // The day can go without the status.
        assert_eq!(
            due::with(&item.text, None).as_deref(),
            Some("Write the [[Site]] copy status:on-hold")
        );
    }

    #[test]
    fn a_column_is_written_to_the_file_as_it_is() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("Plan.md");
        let today = date(2026, 12, 31);
        fs::write(
            &path,
            "\u{feff}---\r\na: 1\r\n---\r\n- [ ] One\r\n- [ ] Two",
        )
        .unwrap();
        let doing = Column::Status("doing".to_owned());
        assert!(
            set_column(&path, "Two", 5, &doing, today)
                .unwrap()
                .is_some()
        );
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "\u{feff}---\r\na: 1\r\n---\r\n- [ ] One\r\n- [ ] Two status:doing"
        );
        assert!(
            set_column(&path, "Two status:doing", 5, &doing, today)
                .unwrap()
                .is_none()
        );
        assert!(set_column(&path, "Two", 5, &doing, today).is_err());
    }

    fn added(note: &str, typed: &str) -> String {
        insertion(note, typed, date(2026, 12, 25))
            .expect("something to add")
            .apply(note)
    }

    #[test]
    fn a_new_daily_note_has_an_empty_todo_section_under_its_date() {
        assert_eq!(
            daily::new_text(date(2026, 12, 20)),
            "# Sunday 20 December 2026\n\n## Todo\n\n"
        );
    }

    #[test]
    fn the_first_item_goes_into_the_empty_section() {
        let note = daily::new_text(date(2026, 12, 20));
        assert_eq!(
            added(&note, "Book the room"),
            "# Sunday 20 December 2026\n\n## Todo\n\n- [ ] Book the room\n"
        );
    }

    #[test]
    fn later_items_go_at_the_top_of_the_list() {
        let note = "# Day\n\n## Todo\n\n- [ ] One\n- [x] Two\n\n## 09:15\n\nStand-up.\n";
        assert_eq!(
            added(note, "Three"),
            "# Day\n\n## Todo\n\n- [ ] Three\n- [ ] One\n- [x] Two\n\n## 09:15\n\nStand-up.\n"
        );
        // Several at once keep the order they were typed in, above the rest.
        assert_eq!(
            added("# Day\n\n## Todo\n\n- [ ] One", "Two\nThree"),
            "# Day\n\n## Todo\n\n- [ ] Two\n- [ ] Three\n- [ ] One"
        );
    }

    #[test]
    fn an_empty_section_followed_by_entries_keeps_them_below() {
        let note = "# Day\n\n## Todo\n\n## 09:15\n\nStand-up.\n";
        assert_eq!(
            added(note, "One"),
            "# Day\n\n## Todo\n\n- [ ] One\n\n## 09:15\n\nStand-up.\n"
        );
        // With no blank line between the two headings.
        assert_eq!(
            added("# Day\n## Todo\n## 09:15\n", "One"),
            "# Day\n## Todo\n\n- [ ] One\n\n## 09:15\n"
        );
    }

    #[test]
    fn several_lines_are_several_items_and_marks_typed_out_of_habit_go() {
        let note = "# Day\n\n## Todo\n\n";
        assert_eq!(
            added(note, "- [ ] One\n\n  * Two  \n[x] Three\n"),
            "# Day\n\n## Todo\n\n- [ ] One\n- [ ] Two\n- [ ] Three\n"
        );
        assert_eq!(insertion(note, "  \n\n", date(2026, 12, 25)), None);
        assert_eq!(insertion(note, "- [ ] ", date(2026, 12, 25)), None);
    }

    #[test]
    fn the_list_keeps_its_own_bullet() {
        let note = "# Day\n\n## Todo\n\n* [ ] One\n";
        assert_eq!(
            added(note, "Two"),
            "# Day\n\n## Todo\n\n* [ ] Two\n* [ ] One\n"
        );
    }

    #[test]
    fn text_in_the_section_that_is_not_a_list_stays_above_it() {
        let note = "# Day\n\n## Todo\n\nThings for today.\n\n## 09:15\n";
        assert_eq!(
            added(note, "One"),
            "# Day\n\n## Todo\n\nThings for today.\n\n- [ ] One\n\n## 09:15\n"
        );
        // Once there is a list, the text stays above it and the item goes first in it.
        let note = "# Day\n\n## Todo\n\nThings for today:\n- [ ] One\n  more on one\n";
        assert_eq!(
            added(note, "Two"),
            "# Day\n\n## Todo\n\nThings for today:\n- [ ] Two\n- [ ] One\n  more on one\n"
        );
    }

    #[test]
    fn a_section_with_sub_headings_runs_to_the_next_heading_at_its_level() {
        let note = "# Day\n\n## Todo\n\n- [ ] One\n\n### Later\n\n- [ ] Two\n\n## 09:15\n";
        assert_eq!(
            added(note, "Three"),
            "# Day\n\n## Todo\n\n- [ ] Three\n- [ ] One\n\n### Later\n\n- [ ] Two\n\n## 09:15\n"
        );
    }

    #[test]
    fn the_section_is_found_by_any_of_its_spellings() {
        for heading in ["## Todo", "## TODO", "### To do", "## To-do", "# Todos"] {
            let note = format!("# Day\n\n{heading}\n\n- [ ] One\n");
            assert_eq!(
                added(&note, "Two"),
                format!("# Day\n\n{heading}\n\n- [ ] Two\n- [ ] One\n"),
                "{heading}"
            );
        }
        assert!(!is_heading("Todo list"));
        assert!(!is_heading("Today"));
    }

    #[test]
    fn a_heading_in_code_is_not_the_section() {
        let note = "# Day\n\n```\n## Todo\n```\n";
        assert_eq!(
            added(note, "One"),
            "# Day\n\n## Todo\n\n- [ ] One\n\n```\n## Todo\n```\n"
        );
    }

    #[test]
    fn a_note_without_the_section_is_given_one_under_its_title() {
        let note = "# Saturday 19 December 2026\n\n## 14:32\n\nCall with Sam.\n";
        assert_eq!(
            added(note, "Follow up"),
            "# Saturday 19 December 2026\n\n## Todo\n\n- [ ] Follow up\n\n## 14:32\n\nCall with Sam.\n"
        );
        // Only a title, with no line break after it.
        assert_eq!(added("# Day", "One"), "# Day\n\n## Todo\n\n- [ ] One");
        assert_eq!(added("# Day\n", "One"), "# Day\n\n## Todo\n\n- [ ] One\n");
    }

    #[test]
    fn without_a_title_the_section_starts_the_body_and_front_matter_is_kept() {
        assert_eq!(
            added("Some text.\n", "One"),
            "## Todo\n\n- [ ] One\n\nSome text.\n"
        );
        assert_eq!(added("", "One"), "## Todo\n\n- [ ] One\n");
        let note = "---\ntags: [day]\n---\n\n# Day\n\nText.\n";
        assert_eq!(
            added(note, "One"),
            "---\ntags: [day]\n---\n\n# Day\n\n## Todo\n\n- [ ] One\n\nText.\n"
        );
        let note = "---\ntags: [day]\n---\nText.\n";
        assert_eq!(
            added(note, "One"),
            "---\ntags: [day]\n---\n\n## Todo\n\n- [ ] One\n\nText.\n"
        );
    }

    #[test]
    fn a_title_lower_down_is_not_taken_for_the_notes_own() {
        assert_eq!(
            added("Intro.\n\n# Heading\n", "One"),
            "## Todo\n\n- [ ] One\n\nIntro.\n\n# Heading\n"
        );
    }

    #[test]
    fn windows_line_endings_and_a_byte_order_mark_are_kept() {
        let contents = "\u{feff}# Day\r\n\r\n## Todo\r\n\r\n- [ ] One\r\n";
        assert_eq!(
            with_items(contents, "Two", date(2026, 12, 25)).as_deref(),
            Some("\u{feff}# Day\r\n\r\n## Todo\r\n\r\n- [ ] Two\r\n- [ ] One\r\n")
        );
    }

    fn folder() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    #[test]
    fn adding_makes_todays_note_when_there_is_none() -> Result<()> {
        let root = folder();
        let day = date(2026, 12, 20);
        let rel = add(root.path(), "Daily", day, "Book the room")?;
        assert_eq!(rel.as_deref(), Some(Path::new("Daily/2026-12-20.md")));
        assert_eq!(
            fs::read_to_string(root.path().join("Daily/2026-12-20.md")).unwrap(),
            "# Sunday 20 December 2026\n\n## Todo\n\n- [ ] Book the room\n"
        );
        add(root.path(), "Daily", day, "Send the agenda")?;
        assert_eq!(
            fs::read_to_string(root.path().join("Daily/2026-12-20.md")).unwrap(),
            "# Sunday 20 December 2026\n\n## Todo\n\n- [ ] Send the agenda\n- [ ] Book the room\n"
        );
        Ok(())
    }

    #[test]
    fn adding_nothing_makes_nothing() -> Result<()> {
        let root = folder();
        assert_eq!(add(root.path(), "Daily", date(2026, 12, 20), " \n")?, None);
        assert!(!root.path().join("Daily").exists());
        Ok(())
    }

    #[test]
    fn an_older_daily_note_is_given_the_section_when_an_item_is_added() -> Result<()> {
        let root = folder();
        let path = root.path().join("Daily/2026-12-19.md");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "# Saturday 19 December 2026\n\n## 14:32\n\nCall.\n").unwrap();
        add(root.path(), "Daily", date(2026, 12, 19), "Follow up")?;
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "# Saturday 19 December 2026\n\n## Todo\n\n- [ ] Follow up\n\n## 14:32\n\nCall.\n"
        );
        Ok(())
    }

    #[test]
    fn an_item_is_ticked_and_cleared_in_its_file() -> Result<()> {
        let root = folder();
        let path = root.path().join("Plan.md");
        fs::write(&path, "# Plan\r\n\r\n- [ ] One\r\n- [ ] Two\r\n").unwrap();
        assert!(set(&path, "Two", 4, true, date(2026, 12, 25))?.is_some());
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "# Plan\r\n\r\n- [ ] One\r\n- [x] Two\r\n"
        );
        // Already ticked: nothing is written.
        assert!(set(&path, "Two", 4, true, date(2026, 12, 25))?.is_none());
        assert!(set(&path, "Two", 4, false, date(2026, 12, 25))?.is_some());
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "# Plan\r\n\r\n- [ ] One\r\n- [ ] Two\r\n"
        );
        // An item that has changed since it was listed is not ticked.
        assert!(set(&path, "Three", 4, true, date(2026, 12, 25)).is_err());
        assert!(set(&path, "Two", 3, true, date(2026, 12, 25)).is_err());
        Ok(())
    }

    fn listed(rel: &str, title: &str, daily: Option<Date>) -> Note {
        Note {
            aliases: Vec::new(),
            path: PathBuf::from("/notes").join(rel),
            rel: PathBuf::from(rel),
            title: title.to_owned(),
            snippet: String::new(),
            modified: SystemTime::UNIX_EPOCH,
            created: None,
            cloud: false,
            daily,
            template: false,
            blank: false,
        }
    }

    #[test]
    fn the_days_come_first_newest_at_the_top_then_the_other_notes() {
        let library = Library {
            root: PathBuf::from("/notes"),
            folders: Vec::new(),
            notes: vec![
                listed("Work/Plan.md", "Plan", None),
                listed("Daily/2026-12-18.md", "Friday", None),
                listed("Empty.md", "Empty", None),
                listed("Daily/2026-12-20.md", "Sunday", None),
                listed("Home.md", "Home", None),
                listed("Templates/Meeting.md", "Meeting", None),
            ],
            problems: Vec::new(),
            ..Library::default()
        };
        let texts = [
            ("Work/Plan.md", "- [ ] Draft the **plan** with [[Sam]]\n"),
            ("Daily/2026-12-18.md", "- [x] Old\n"),
            ("Empty.md", "No boxes.\n"),
            ("Daily/2026-12-20.md", "- [ ] New\n- [x] Done\n"),
            ("Home.md", "- [ ] Paint\n"),
            ("Templates/Meeting.md", "- [ ] Send the notes\n"),
        ];
        let tasks: Vec<(PathBuf, Vec<Task>)> = texts
            .iter()
            .map(|(rel, text)| (PathBuf::from(rel), passage::tasks(text)))
            .collect();
        let groups = gather(&library, Places::default(), |rel| {
            tasks
                .iter()
                .find(|(known, _)| known == rel)
                .map(|(_, tasks)| tasks.as_slice())
        });
        let order: Vec<&str> = groups.iter().map(|group| group.title.as_str()).collect();
        assert_eq!(order, ["Sunday", "Friday", "Plan", "Home"]);
        assert_eq!(groups[0].daily, Some(date(2026, 12, 20)));
        assert_eq!(groups[0].open(), 1);
        assert_eq!(groups[1].open(), 0);
        let plan = &groups[2].items[0];
        assert_eq!(plan.text, "Draft the **plan** with [[Sam]]");
        assert_eq!(plan.shown, "Draft the plan with Sam");
        assert_eq!(plan.line, 1);
    }

    #[test]
    fn a_day_typed_as_a_word_is_saved_as_its_date() {
        assert_eq!(
            added("# Day\n\n## Todo\n\n", "Post the form due:tomorrow"),
            "# Day\n\n## Todo\n\n- [ ] Post the form due:2026-12-26\n"
        );
    }

    #[test]
    fn an_item_is_given_another_day_in_its_file_and_nothing_else_changes() -> Result<()> {
        let root = folder();
        let path = root.path().join("Plan.md");
        fs::write(&path, "# Plan\r\n\r\n- [ ]  One  \r\n- [x] One\r\n").unwrap();
        let read = || fs::read_to_string(&path).unwrap();
        assert!(
            set_plan(
                &path,
                "One",
                3,
                Plan::Due(Some(date(2027, 1, 4))),
                date(2026, 12, 25)
            )?
            .is_some()
        );
        assert_eq!(
            read(),
            "# Plan\r\n\r\n- [ ]  One due:2027-01-04  \r\n- [x] One\r\n"
        );
        // The same day again writes nothing, and a stale line is refused.
        assert!(
            set_plan(
                &path,
                "One due:2027-01-04",
                3,
                Plan::Due(Some(date(2027, 1, 4))),
                date(2026, 12, 25)
            )?
            .is_none()
        );
        assert!(set_plan(&path, "One", 3, Plan::Due(None), date(2026, 12, 25)).is_err());
        assert!(
            set_plan(
                &path,
                "One due:2027-01-04",
                3,
                Plan::Due(None),
                date(2026, 12, 25)
            )?
            .is_some()
        );
        assert_eq!(read(), "# Plan\r\n\r\n- [ ]  One  \r\n- [x] One\r\n");
        Ok(())
    }

    #[test]
    fn what_is_due_is_gathered_soonest_first_and_done_items_are_not() {
        let group = |title: &str, text: &str| Group {
            rel: PathBuf::from(format!("{title}.md")),
            title: title.to_owned(),
            daily: None,
            items: passage::tasks(text).iter().map(Item::of).collect(),
        };
        let groups = [
            group(
                "A",
                "- [ ] a due:2027-01-04\n- [ ] b\n- [ ] c due:2026-12-25\n",
            ),
            group(
                "B",
                "- [ ] d due:2026-12-20\n- [x] e due:2026-12-01\n- [ ] f due:2026-12-28\n",
            ),
        ];
        assert_eq!(
            dated(&groups, date(2026, 12, 25), |_, item| !item.done),
            [
                (When::Overdue, vec![(1, 0)]),
                (When::Today, vec![(0, 2)]),
                (When::Upcoming, vec![(1, 2), (0, 0)]),
            ]
        );
        assert_eq!(groups[0].items[0].shown, "a");
        assert!(dated(&[group("C", "- [ ] g\n")], date(2026, 12, 25), |_, _| true).is_empty());
    }

    #[test]
    fn ticking_one_that_comes_round_writes_its_next() -> Result<()> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Home.md");
        let today = date(2026, 12, 25);
        // Front matter, a byte order mark and Windows line endings stay as they are.
        let note = "\u{feff}---\r\na: 1\r\n---\r\n- [ ] Bins due:2026-12-25 every:week\r\n";
        fs::write(&path, note).unwrap();
        assert!(set(&path, "Bins due:2026-12-25 every:week", 4, true, today)?.is_some());
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "\u{feff}---\r\na: 1\r\n---\r\n- [ ] Bins due:2027-01-01 every:week\r\n- [x] Bins due:2026-12-25 every:week\r\n"
        );
        assert!(set(&path, "Bins due:2026-12-25 every:week", 5, false, today)?.is_some());
        assert_eq!(fs::read_to_string(&path).unwrap(), note);

        let every = Plan::Repeat(Every::read("month"));
        assert!(set_plan(&path, "Bins due:2026-12-25 every:week", 4, every, today)?.is_some());
        assert!(
            fs::read_to_string(&path)
                .unwrap()
                .contains("every:month\r\n")
        );
        Ok(())
    }

    #[test]
    fn a_list_is_ticked_as_its_note_is() {
        let today = date(2026, 12, 25);
        let note = "- [ ] One\n- [ ] Bins due:2026-12-25 every:week\n- [ ] Three\n";
        let items =
            |note: &str| -> Vec<Item> { passage::tasks(note).iter().map(Item::of).collect() };
        let mut group = Group {
            rel: "Home.md".into(),
            title: "Home".into(),
            daily: None,
            items: items(note),
        };
        group.tick(1, true, today);
        let ticked = note.replace("[ ] Bins", "[x] Bins");
        let (ticked, _) = repeat::follow(note, &ticked, today).unwrap();
        assert_eq!(group.items, items(&ticked));
        group.tick(2, false, today);
        assert_eq!(group.items, items(note));
        group.tick(0, true, today);
        assert!(group.items[0].done && group.items.len() == 3);
    }

    #[test]
    fn on_one_day_those_with_a_time_come_first_in_its_order() {
        let items = [
            "- [ ] No time due:2026-12-25",
            "- [ ] Late due:2026-12-25 at:16:00",
            "- [ ] Early due:2026-12-25 at:09:00",
        ];
        let group = Group {
            rel: "Day.md".into(),
            title: "Day".into(),
            daily: None,
            items: passage::tasks(&items.join("\n"))
                .iter()
                .map(Item::of)
                .collect(),
        };
        assert_eq!(
            group.items[1].due_label(date(2026, 12, 25)).as_deref(),
            Some("Today 16:00")
        );
        let found = dated(&[group], date(2026, 12, 25), |_, _| true);
        assert_eq!(found, [(When::Today, vec![(0, 2), (0, 1), (0, 0)])]);
    }
}

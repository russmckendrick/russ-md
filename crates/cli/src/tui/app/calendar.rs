//! The daily notes and the todos as calendars, a week or a month at a time (the plan,
//! sections 3.2 and 3.14). The days are on the page where a note would be: those of the
//! daily notes while Today has none chosen, and those of Todo in the place of its list.
//!
//! The keys are at a day, at something on it, or at one of the rows under the days.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use ratatui::crossterm::event::{KeyCode, KeyEvent, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Position;
use russmd_core::calendar::{self, Span, UNDATED, fitting, name_of};
use russmd_core::dates::{self, Date};
use russmd_core::settings::TodoView;
use russmd_core::todo::{self, Group, Item, Plan};
use russmd_core::todo_scope::TodoScope;
use russmd_core::{daily, due, emoji, lang};

use super::commands::{Command, Thing};
use super::lanes::Card;
use super::mouse::{Grip, Held};
use super::picking::{Choice, For, Offer, Picker};
use super::{App, Ask, Column, Place, Spot, To, line_start};
use crate::notes::Setting;

/// Whose days a calendar has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Days,
    Todos,
}

/// Where the keys are on a calendar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum At {
    Day(Date),
    /// Something on a day, by its number.
    Entry(Date, usize),
    /// The line that says how much more there is on a day of a month.
    More(Date),
    /// A row under the days.
    Under(usize),
}

impl At {
    fn day(self) -> Option<Date> {
        match self {
            At::Day(day) | At::Entry(day, _) | At::More(day) => Some(day),
            At::Under(_) => None,
        }
    }
}

/// How one of the two was left.
#[derive(Clone, Debug, Default)]
pub struct Calendar {
    /// A day of the month or the week on show, or `None` for the one with today in it.
    shown: Option<Date>,
    /// Where the keys are, if they have been anywhere.
    at: Option<At>,
    /// The day that was opened from it, which goes back to the days it was opened from. That
    /// is not always its own month: a month has days of the ones either side.
    opened: Option<Date>,
    /// How far down it is, and whether it has been scrolled away from the keys.
    pub top: usize,
    pub loose: bool,
}

/// Something on a day: an entry of a daily note, or a todo.
#[derive(Clone, Debug)]
pub struct Entry {
    pub rel: PathBuf,
    /// The line it is on, counted from 1.
    pub line: usize,
    pub time: Option<String>,
    pub text: String,
    /// Whether it is done, if it is a todo.
    pub done: Option<bool>,
    /// The todo itself, on the Todo page.
    pub item: Option<Item>,
    /// It is there because it repeats, and is not due that day yet.
    pub again: bool,
    pub late: bool,
    /// The title of its note, on the Todo page.
    pub from: String,
}

/// A row under the days of the Todo page.
#[derive(Clone, Debug)]
pub enum Under {
    /// A todo of the month again, with room for all of it: its day and its number there.
    Due(Date, usize),
    /// One with no day.
    Undated(Entry),
    /// Shows the rest of those, or fewer.
    More,
}

/// What a calendar has on it.
#[derive(Clone, Debug)]
pub struct Page {
    pub kind: Which,
    pub span: Span,
    pub days: BTreeMap<Date, Vec<Entry>>,
    pub under: Vec<Under>,
    /// How many todos have no day, listed or not, and whether they all are.
    pub undated: usize,
    pub whole: bool,
}

impl Page {
    pub fn on(&self, day: Date) -> &[Entry] {
        self.days.get(&day).map_or(&[], Vec::as_slice)
    }

    pub fn entry(&self, at: At) -> Option<&Entry> {
        match at {
            At::Entry(day, nth) => self.on(day).get(nth),
            At::Under(nth) => match self.under.get(nth)? {
                Under::Due(day, nth) => self.on(*day).get(*nth),
                Under::Undated(entry) => Some(entry),
                Under::More => None,
            },
            At::Day(_) | At::More(_) => None,
        }
    }

    /// How many things are shown on a day, and how many are not. A week has all of them.
    pub fn fitting(&self, day: Date, room: usize) -> (usize, usize) {
        let count = self.on(day).len();
        if self.span.by_week {
            (count, 0)
        } else {
            fitting(count, room)
        }
    }

    /// Everywhere that the keys can be, in order.
    fn stops(&self, room: usize) -> Vec<At> {
        let mut stops = Vec::new();
        for day in self.span.weeks().into_iter().flatten() {
            let (shown, more) = self.fitting(day, room);
            stops.push(At::Day(day));
            stops.extend((0..shown).map(|nth| At::Entry(day, nth)));
            stops.extend((more > 0).then_some(At::More(day)));
        }
        stops.extend((0..self.under.len()).map(At::Under));
        stops
    }

    /// Shows a todo as ticked, or as not, before the notes have been read again.
    fn tick(&mut self, rel: &Path, ticked: &Item, done: bool) {
        let under = self.under.iter_mut().filter_map(|under| match under {
            Under::Undated(entry) => Some(entry),
            Under::Due(..) | Under::More => None,
        });
        for entry in self.days.values_mut().flatten().chain(under) {
            let Some(item) = entry.item.as_mut().filter(|_| entry.rel == rel) else {
                continue;
            };
            if item.line == ticked.line {
                (item.done, entry.done) = (done, Some(done));
            }
            // The next of one that comes round is written above it, which moves the rest down.
            if done && ticked.every.is_some() && item.line >= ticked.line {
                item.line += 1;
                entry.line += 1;
            }
        }
    }
}

/// What a page is made from. It is made again when any of it has changed.
#[derive(Clone, Debug, PartialEq)]
struct Key {
    kind: Which,
    span: Span,
    today: Date,
    scan: u64,
    with_done: bool,
    whole: bool,
    /// Which todos those are, on the Todo page.
    scope: TodoScope,
}

/// The two of them, and what is on the one that is on show.
#[derive(Default)]
pub struct Calendars {
    days: Calendar,
    todos: Calendar,
    /// Every todo with no day is listed.
    whole: bool,
    made: Option<(Key, Rc<Page>)>,
    /// How many things there was room for on a day of a month when it was last drawn.
    pub room: usize,
    /// The todo that is being dragged, and the day that it is over.
    held: Option<Held<At>>,
    pub over: Option<At>,
}

impl Calendars {
    pub fn of(&mut self, kind: Which) -> &mut Calendar {
        match kind {
            Which::Days => &mut self.days,
            Which::Todos => &mut self.todos,
        }
    }
}

impl App {
    // ----- Which is on show ------------------------------------------------------------------

    /// The calendar that is on the page.
    pub fn calendar_kind(&self) -> Option<Which> {
        if self.found.is_none() || self.shown.is_some() || self.has_selected() {
            return None;
        }
        match self.place {
            Place::Today if self.unchosen && self.query.is_empty() => Some(Which::Days),
            Place::Todo if self.settings.todo_view() == TodoView::Calendar => Some(Which::Todos),
            _ => None,
        }
    }

    fn span_of(&self, kind: Which) -> Span {
        let (calendar, by_week) = match kind {
            Which::Days => (&self.calendars.days, self.settings.days_by_week),
            Which::Todos => (&self.calendars.todos, self.settings.todos_by_week),
        };
        Span {
            day: calendar.shown.unwrap_or(self.today),
            by_week,
        }
    }

    /// What is on the calendar that is on the page.
    pub fn calendar_page(&mut self) -> Option<Rc<Page>> {
        let kind = self.calendar_kind()?;
        let key = Key {
            kind,
            span: self.span_of(kind),
            today: self.today,
            scan: self.scan,
            with_done: self.show_done,
            whole: self.calendars.whole,
            scope: match kind {
                Which::Days => TodoScope::All,
                Which::Todos => self.todo_scope(),
            },
        };
        if let Some((_, page)) = self.calendars.made.as_ref().filter(|(of, _)| *of == key) {
            return Some(page.clone());
        }
        let page = Rc::new(match kind {
            Which::Days => self.days_written(key.span),
            Which::Todos => self.todos_due(key.span),
        });
        self.calendars.made = Some((key, page.clone()));
        Some(page)
    }

    fn days_written(&self, span: Span) -> Page {
        let groups = self.groups();
        let mut days = BTreeMap::new();
        if let Some(found) = &self.found {
            for day in span.weeks().into_iter().flatten() {
                let written = calendar::written_on(day, &found.library, &found.index, &groups);
                let Some(written) = written else {
                    continue;
                };
                let entries = written.lines.into_iter().map(|line| Entry {
                    rel: written.note.clone(),
                    line: line.line,
                    time: line.time,
                    text: line.text,
                    done: line.todo,
                    item: None,
                    again: false,
                    late: false,
                    from: String::new(),
                });
                days.insert(day, entries.collect());
            }
        }
        Page {
            kind: Which::Days,
            span,
            days,
            under: Vec::new(),
            undated: 0,
            whole: false,
        }
    }

    fn todos_due(&self, span: Span) -> Page {
        let groups = self.todos_in_scope();
        let entry = |group: &Group, item: &Item, again| Entry {
            rel: group.rel.clone(),
            line: item.line,
            time: item.time.map(due::clock),
            text: emoji::shown(name_of(item)).into_owned(),
            done: Some(item.done),
            again,
            late: !item.done && !again && item.due.is_some_and(|due| due < self.today),
            from: emoji::shown(&group.title).into_owned(),
            item: Some(item.clone()),
        };
        // One that has just been ticked stays where it is until the page is left.
        let just_ticked = |group: &Group, item: &Item| {
            let mut ticked = self.just_ticked.iter();
            ticked.any(|(rel, text)| *rel == group.rel && *text == item.text)
        };
        let listed =
            |group: &Group, item: &Item| self.show_done || !item.done || just_ticked(group, item);
        let due = todo::by_day(&groups, span.ends(), listed);
        let days: BTreeMap<Date, Vec<Entry>> = due
            .into_iter()
            .map(|(day, items)| {
                let items = items.into_iter().filter_map(|on| {
                    let group = groups.get(on.at.0)?;
                    Some(entry(group, group.items.get(on.at.1)?, on.again))
                });
                (day, items.collect())
            })
            .collect();
        let mut under = Vec::new();
        // What is cut short in a month is whole under it, as in the app.
        if !span.by_week {
            let of_month = days.iter().filter(|(day, _)| span.is_of(**day));
            under
                .extend(of_month.flat_map(|(day, entries)| {
                    (0..entries.len()).map(|nth| Under::Due(*day, nth))
                }));
        }
        let undated: Vec<Entry> = calendar::undated(&groups)
            .map(|(group, item)| entry(group, item, false))
            .collect();
        let (count, whole) = (undated.len(), self.calendars.whole);
        let listed = if whole { count } else { UNDATED };
        under.extend(undated.into_iter().take(listed).map(Under::Undated));
        under.extend((count > UNDATED).then_some(Under::More));
        Page {
            kind: Which::Todos,
            span,
            days,
            under,
            undated: count,
            whole,
        }
    }

    /// Where the keys are on it. What they were at may have gone since.
    pub fn at_on(&self, page: &Page) -> At {
        let calendar = match page.kind {
            Which::Days => &self.calendars.days,
            Which::Todos => &self.calendars.todos,
        };
        let begin = if page.span.has(self.today) {
            self.today
        } else {
            page.span.day
        };
        let at = calendar.at.unwrap_or(At::Day(begin));
        if at.day().is_some_and(|day| !page.span.has(day)) {
            return At::Day(begin);
        }
        match at {
            At::Entry(day, nth) => {
                let (shown, more) = page.fitting(day, self.calendars.room);
                match nth {
                    _ if nth < shown => at,
                    _ if more > 0 => At::More(day),
                    _ => shown
                        .checked_sub(1)
                        .map_or(At::Day(day), |last| At::Entry(day, last)),
                }
            }
            At::More(day) if page.fitting(day, self.calendars.room).1 == 0 => At::Day(day),
            At::Under(nth) if nth >= page.under.len() => match page.under.len().checked_sub(1) {
                Some(last) => At::Under(last),
                None => At::Day(begin),
            },
            _ => at,
        }
    }

    /// Where the keys are on the one that is on the page.
    pub fn calendar_at(&self) -> Option<At> {
        self.calendar_kind()?;
        let (_, page) = self.calendars.made.as_ref()?;
        Some(self.at_on(page))
    }

    /// The todo that the keys are at on the Todo page, however it is shown.
    pub(super) fn chosen_todo(&self) -> Option<(PathBuf, Item)> {
        if self.place != Place::Todo {
            return None;
        }
        if self.calendar_kind().is_some() {
            let (_, page) = self.calendars.made.as_ref()?;
            let entry = page.entry(self.calendar_at()?)?;
            return Some((entry.rel.clone(), entry.item.clone()?));
        }
        if self.is_on_board() {
            return self.card_at_keys().map(|card| (card.rel, card.item));
        }
        match self.rows.get(self.row) {
            Some(super::Row::Item { rel, item })
                if !self.unchosen && self.todo_view() == Some(TodoView::List) =>
            {
                Some((rel.clone(), item.clone()))
            }
            _ => None,
        }
    }

    /// Ticks the one that the keys are at, or clears it.
    pub(super) fn tick_on_calendar(&mut self) -> Option<Ask> {
        let (rel, item) = self.chosen_todo()?;
        let done = !item.done;
        self.just_ticked.push((rel.clone(), item.text.clone()));
        if let Some((_, page)) = &mut self.calendars.made {
            Rc::make_mut(page).tick(&rel, &item, done);
        }
        self.changing(Ask::Tick { rel, item, done })
    }

    // ----- Going to one, and to a day --------------------------------------------------------

    /// The day whose note is on the page, or that has none.
    pub(super) fn day_on_show(&self) -> Option<Date> {
        if self.place != Place::Today || self.is_visiting() {
            return None;
        }
        let shown = self.shown.as_ref().map(|shown| &shown.rel);
        shown.and_then(|rel| self.day_of(rel)).or(self.empty_day)
    }

    /// Has the calendar of the daily notes begin at the day that is on the page. From one
    /// that was opened on it, it is as it was left.
    pub(super) fn lay_out_days(&mut self) {
        let day = self.day_on_show();
        let opened = self.calendars.days.opened.take();
        let span = self.span_of(Which::Days);
        let as_left = day.is_some_and(|day| opened == Some(day) && span.has(day));
        let (today, by_week) = (self.today, self.settings.days_by_week);
        let days = &mut self.calendars.days;
        if !as_left {
            days.shown = calendar::opens_at(day, today, by_week);
            (days.top, days.loose) = (0, false);
        }
        if !as_left || days.at.and_then(At::day) != day {
            days.at = day.map(At::Day);
        }
        self.empty_day = None;
    }

    /// Shows the calendar of the daily notes, with the keyboard in it.
    pub(super) fn show_days(&mut self) {
        if self.place != Place::Today || !self.query.is_empty() {
            self.go(Place::Today, Column::Note);
            self.calendars.days.at = None;
            self.calendars.days.shown = None;
        } else if self.calendar_kind() != Some(Which::Days) {
            self.home();
            self.let_go_of_selected();
            self.lay_out_days();
        }
        self.let_go_of_info();
        (self.unchosen, self.column) = (true, Column::Note);
    }

    /// `esc` on a day goes to the calendar. Note info goes first, one thing at a time.
    /// `false` if it is not a day that is on the page.
    pub(super) fn back_to_days(&mut self) -> bool {
        if self.day_on_show().is_none() {
            return false;
        }
        if self.info.is_some() {
            self.close_info();
        } else {
            self.show_days();
        }
        true
    }

    /// Shows the note of a day, or that it has none. `line` is where in it to begin, counted
    /// from 1.
    pub(super) fn show_day(&mut self, day: Date, line: Option<usize>) {
        let from_calendar = self.calendar_kind() == Some(Which::Days);
        self.go(Place::Today, Column::Note);
        self.calendars.days.opened = from_calendar.then_some(day);
        match self.row_of_day(day) {
            Some(at) => (self.hit, self.unchosen, self.empty_day) = (at, false, None),
            None => (self.unchosen, self.empty_day) = (true, Some(day)),
        }
        self.aim();
        let from = line.and_then(|line| {
            let shown = self.shown.as_ref()?;
            Some(line_start(self.text_of(&shown.rel)?, line))
        });
        if let Some(shown) = self.shown.as_mut().filter(|_| from.is_some()) {
            shown.from = from;
        }
    }

    /// Where a day is in the list. One that was left out, with nothing written in it, is
    /// brought into it to be chosen.
    fn row_of_day(&mut self, day: Date) -> Option<usize> {
        let row = |app: &App| {
            let mut hits = app.hits.iter();
            hits.position(|hit| app.day_of(&hit.rel) == Some(day))
        };
        let listed = row(self);
        if listed.is_some() {
            return listed;
        }
        let note = self.found.as_ref()?.library.daily_note(day);
        let note = note.filter(|note| self.leaves_out(note))?.rel.clone();
        self.unchosen = false;
        self.search_at(Some(note));
        row(self)
    }

    /// The day `by` days on from the one on the page, whether or not it has a note. From any
    /// other note they are counted from today, as in the app.
    pub(super) fn step_day(&mut self, by: i64) {
        let from = self.day_on_show().unwrap_or(self.today);
        self.show_day(dates::add_days(from, by), None);
    }

    /// Where the note of a day is, or would be.
    pub(super) fn rel_of_day(&self, day: Date) -> PathBuf {
        let found = self.found.as_ref();
        let note = found.and_then(|found| found.library.daily_note(day));
        note.map_or_else(|| daily::rel(&self.daily, day), |note| note.rel.clone())
    }

    /// A day that had no note may have been given one, here or in the app.
    pub(super) fn day_was_begun(&mut self) {
        let Some(day) = self.empty_day.filter(|_| self.place == Place::Today) else {
            return;
        };
        if let Some(at) = self.row_of_day(day) {
            (self.hit, self.unchosen, self.empty_day) = (at, false, None);
        }
    }

    /// Goes to a line of a note, from a calendar or the menu of a day.
    pub(super) fn show_line(&mut self, rel: PathBuf, line: usize) {
        match self.day_of(&rel).filter(|_| self.place == Place::Today) {
            Some(day) => self.show_day(day, Some(line)),
            None => {
                let from = self.text_of(&rel).map(|text| line_start(text, line));
                self.visit(rel, from);
            }
        }
    }

    // ----- What the keys do ------------------------------------------------------------------

    /// The calendar that has the keyboard.
    pub fn calendar_has_keys(&self) -> Option<Which> {
        self.calendar_kind().filter(|_| self.column == Column::Note)
    }

    pub(super) fn calendar_key(&mut self, key: KeyEvent) -> Option<Option<Ask>> {
        let kind = self.calendar_has_keys()?;
        let page = self.calendar_page()?;
        let at = self.at_on(&page);
        self.calendars.of(kind).loose = false;
        match key.code {
            KeyCode::Tab => self.next_entry(&page, at, true),
            KeyCode::BackTab => self.next_entry(&page, at, false),
            KeyCode::Up | KeyCode::Char('k') => self.step_on_calendar(&page, at, -1),
            KeyCode::Down | KeyCode::Char('j') => self.step_on_calendar(&page, at, 1),
            KeyCode::Left | KeyCode::Char('h') => {
                let before = at
                    .day()
                    .filter(|day| !page.span.by_week && !is_monday(*day));
                match before {
                    Some(day) => self.put_at(kind, At::Day(dates::add_days(day, -1))),
                    None => self.turn(2),
                }
            }
            KeyCode::Right | KeyCode::Char('l') => {
                let next = at.day().map(|day| dates::add_days(day, 1));
                if let Some(day) = next.filter(|day| page.span.has(*day)) {
                    self.put_at(kind, At::Day(day));
                }
            }
            KeyCode::PageUp | KeyCode::Char('[') => self.step_span(-1),
            KeyCode::PageDown | KeyCode::Char(']') => self.step_span(1),
            KeyCode::Home | KeyCode::Char('g') => self.show_now(),
            KeyCode::Char('w') => return Some(self.show_by_week(kind, !page.span.by_week)),
            KeyCode::Char('c') if kind == Which::Todos => self.toggle_done(),
            KeyCode::Char(' ' | 'x') if kind == Which::Todos => {
                return Some(self.tick_on_calendar());
            }
            KeyCode::Char(' ') => {
                self.scroll_calendar(self.whole_note());
            }
            KeyCode::Char('e') if kind == Which::Days => {
                let day = at.day()?;
                self.show_day(day, None);
                return Some(self.write());
            }
            KeyCode::Enter => return Some(self.open_on_calendar(&page, at)),
            KeyCode::Esc | KeyCode::Backspace => match (at, kind) {
                (At::Entry(day, _) | At::More(day), _) => self.put_at(kind, At::Day(day)),
                (At::Under(_), _) => self.calendars.of(kind).at = None,
                (At::Day(_), Which::Days) => self.column = Column::List,
                (At::Day(_), Which::Todos) => {}
            },
            _ => return None,
        }
        Some(None)
    }

    fn put_at(&mut self, kind: Which, at: At) {
        let calendar = self.calendars.of(kind);
        (calendar.at, calendar.loose) = (Some(at), false);
    }

    /// Goes to the next thing on a day or under them, and past the last to the next column.
    fn next_entry(&mut self, page: &Page, at: At, on: bool) {
        let stops = page.stops(self.calendars.room);
        let is_entry = |at: &&At| !matches!(at, At::Day(_));
        let now = stops.iter().position(|stop| *stop == at).unwrap_or(0);
        let next = if on {
            stops[now..].iter().skip(1).find(is_entry)
        } else {
            stops[..now].iter().rfind(is_entry)
        };
        match next {
            Some(at) => self.put_at(page.kind, *at),
            None => self.turn(if on { 1 } else { 2 }),
        }
    }

    /// Up and down. In a week they go through everything on it, which is a line or more to
    /// itself. In a month they go to the week over or under, and then to what is under the
    /// days.
    fn step_on_calendar(&mut self, page: &Page, at: At, by: i32) {
        let to = match at {
            At::Day(day) | At::Entry(day, _) | At::More(day) if !page.span.by_week => {
                let to = dates::add_days(day, i64::from(by) * 7);
                if page.span.has(to) {
                    Some(At::Day(to))
                } else {
                    (by > 0 && !page.under.is_empty()).then_some(At::Under(0))
                }
            }
            At::Under(0) if by < 0 && !page.span.by_week => {
                page.span.weeks().last().map(|week| At::Day(week[0]))
            }
            _ => {
                let stops = page.stops(self.calendars.room);
                let now = stops.iter().position(|stop| *stop == at);
                let next = now.and_then(|now| now.checked_add_signed(by as isize));
                next.and_then(|next| stops.get(next).copied())
            }
        };
        if let Some(to) = to {
            self.put_at(page.kind, to);
        }
    }

    /// The week or the month `by` further on.
    pub(super) fn step_span(&mut self, by: i32) {
        let Some(kind) = self.calendar_kind() else {
            return;
        };
        let to = self.span_of(kind).step(by);
        let now = Span {
            day: self.today,
            by_week: self.span_of(kind).by_week,
        };
        let calendar = self.calendars.of(kind);
        calendar.shown = (!now.is_of(to)).then_some(to);
        (calendar.at, calendar.top, calendar.loose) = (None, 0, false);
    }

    /// The one with today in it, at today.
    pub(super) fn show_now(&mut self) {
        if let Some(kind) = self.calendar_kind() {
            let calendar = self.calendars.of(kind);
            (calendar.shown, calendar.at) = (None, None);
            (calendar.top, calendar.loose) = (0, false);
        }
    }

    /// Shows a week at a time, or a month, at the day that the keys are at.
    pub(super) fn show_by_week(&mut self, kind: Which, on: bool) -> Option<Ask> {
        let day = self
            .calendar_page()
            .and_then(|page| self.at_on(&page).day());
        let today = self.today;
        let calendar = self.calendars.of(kind);
        if day.is_some() {
            calendar.shown = calendar::opens_at(day, today, on);
            calendar.at = day.map(At::Day);
        }
        calendar.top = 0;
        match kind {
            Which::Days => {
                let ask = self.set(Setting::DaysByWeek(on));
                self.show_days();
                ask
            }
            Which::Todos => {
                let ask = self.set(Setting::TodosByWeek(on));
                self.go(Place::Todo, Column::List);
                ask
            }
        }
    }

    /// Shows Todo as a list, a calendar or a board.
    pub(super) fn show_todos_as(&mut self, view: TodoView) -> Option<Ask> {
        let ask = self.set(Setting::TodosAs(view));
        self.go(Place::Todo, Column::List);
        self.home();
        self.column = Column::List;
        ask
    }

    fn open_on_calendar(&mut self, page: &Page, at: At) -> Option<Ask> {
        if let Some(entry) = page.entry(at) {
            self.show_line(entry.rel.clone(), entry.line);
            return None;
        }
        match (at, page.kind) {
            (At::Day(day), Which::Days) => self.show_day(day, None),
            (At::Day(day), Which::Todos) => self.begin_todo_on(day),
            (At::More(day), _) => self.offer_day(page, day),
            (At::Under(_), _) => self.calendars.whole = !self.calendars.whole,
            (At::Entry(..), _) => {}
        }
        None
    }

    /// A line at the foot for a todo that is due then, with its day after the caret.
    fn begin_todo_on(&mut self, day: Date) {
        self.run_on(Command::AddTodo, None);
        if let Some((To::Todo, input)) = &mut self.typing
            && let Some(due) = due::with("", Some(day))
        {
            input.insert(&format!(" {}", due.trim_start()));
            input.key(KeyCode::Home.into());
        }
    }

    /// Lists everything on a day of a month that has more than there is room for.
    fn offer_day(&mut self, page: &Page, day: Date) {
        let offers = page.on(day).iter().map(|entry| {
            let line = calendar::Line {
                line: entry.line,
                time: entry.time.clone(),
                text: entry.text.clone(),
                todo: entry.done,
            };
            let command = Command::ShowLine(entry.rel.clone(), entry.line);
            Offer::new(line.menu_name(), "", Choice::Do(command))
        });
        let what = For::Menu {
            all: offers.collect(),
            on: None,
        };
        let mut picker = Picker::new(dates::long_date(day), what, self.today);
        picker.near = self.spot_of(&Spot::On(At::More(day)));
        self.picker = Some(picker);
    }

    /// What the menu of the calendar is of, where the keys are: a todo, or the note of a day.
    pub(super) fn calendar_menu(&mut self) -> Option<(Thing, Spot)> {
        let kind = self.calendar_kind()?;
        let page = self.calendar_page()?;
        let at = self.at_on(&page);
        let thing = match kind {
            Which::Todos => page.entry(at).map(|_| Thing::Todo),
            Which::Days => {
                let rel = self.rel_of_day(at.day()?);
                self.has(&rel).then_some(Thing::File(rel))
            }
        };
        Some((thing?, Spot::On(at)))
    }

    // ----- The mouse -------------------------------------------------------------------------

    /// The todo that is being dragged, as a card of the board has it, with where on the
    /// calendar it is from and where it is held.
    pub fn held_on_calendar(&self, page: &Page) -> Option<(At, Card, Grip)> {
        let held = self.calendars.held?;
        let grip = held.drag()?;
        let entry = page.entry(held.what)?;
        let card = Card {
            rel: entry.rel.clone(),
            item: entry.item.clone()?,
            from: entry.from.clone(),
        };
        Some((held.what, card, grip))
    }

    /// A click goes to what it is on, and a second does what `↩` does. A todo can be dragged
    /// to another day, or to those that have none, so that a second click on one waits until the
    /// button is up. `None` when it is about something else.
    pub(super) fn calendar_mouse(&mut self, event: &MouseEvent) -> Option<Option<Ask>> {
        let kind = self.calendar_kind()?;
        let at = Position::new(event.column, event.row);
        let on = match self.spot(at) {
            Some(Spot::On(at)) => Some(*at),
            _ => None,
        };
        match event.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                let page = self.calendar_page()?;
                let again = self.column == Column::Note && on == Some(self.at_on(&page));
                let on = on?;
                let is_todo = page.entry(on).is_some_and(|entry| !entry.again);
                let can_go = kind == Which::Todos && is_todo;
                self.calendars.held = can_go.then(|| self.hold(on, &Spot::On(on), at, again));
                self.calendars.over = None;
                self.column = Column::Note;
                self.put_at(kind, on);
                // What only says how much more there is has nothing else a click could be for.
                let opens = matches!(on, At::More(_))
                    || matches!(on, At::Under(nth)
                        if matches!(page.under.get(nth), Some(Under::More)));
                Some(if (again && !can_go) || opens {
                    self.open_on_calendar(&page, on)
                } else {
                    None
                })
            }
            MouseEventKind::Drag(MouseButton::Left) if self.calendars.held.is_some() => {
                let held = self.calendars.held.as_mut()?;
                held.moves(at);
                let over = on.filter(|on| *on != held.what);
                self.calendars.over = over.map(|on| on.day().map_or(on, At::Day));
                Some(None)
            }
            MouseEventKind::Up(MouseButton::Left) => {
                let (held, over) = (self.calendars.held.take(), self.calendars.over.take());
                let page = self.calendar_page()?;
                let held = held?;
                if held.opens() {
                    return Some(self.open_on_calendar(&page, held.what));
                }
                let entry = page.entry(held.what)?;
                let due = match over? {
                    At::Under(nth) => match page.under.get(nth)? {
                        Under::Due(day, _) => Some(*day),
                        Under::Undated(_) | Under::More => None,
                    },
                    at => at.day(),
                };
                let item = entry.item.clone().filter(|item| item.due != due)?;
                Some(self.changing(Ask::Plan {
                    rel: entry.rel.clone(),
                    item,
                    plan: Plan::Due(due),
                }))
            }
            MouseEventKind::Down(MouseButton::Right) => {
                let thing = on.and_then(|on| {
                    self.column = Column::Note;
                    self.put_at(kind, on);
                    self.calendar_menu()
                });
                let near = ratatui::layout::Rect::new(at.x, at.y, 1, 1);
                let (thing, _) = thing?;
                self.show_menu(thing, Some(near));
                Some(None)
            }
            _ => None,
        }
    }

    pub(super) fn scroll_calendar(&mut self, by: isize) {
        if let Some(kind) = self.calendar_kind() {
            let calendar = self.calendars.of(kind);
            calendar.top = calendar.top.saturating_add_signed(by);
            calendar.loose = true;
        }
    }

    /// Shows the completed todos too, or only those that are to be done.
    pub(super) fn toggle_done(&mut self) {
        self.show_done = !self.show_done;
        self.just_ticked.clear();
        self.list_todos();
    }

    /// What is said of the calendar over its days: what the keys are at in a month, where it
    /// is cut short, or how much there is.
    pub fn said_of_calendar(&self, page: &Page) -> String {
        let at = self.at_on(page);
        if let (At::Entry(..), false) = (at, page.span.by_week)
            && let Some(entry) = page.entry(at)
        {
            let time = entry.time.iter().map(String::as_str);
            let words = time
                .chain([entry.text.as_str()])
                .filter(|word| !word.is_empty());
            let said = words.collect::<Vec<_>>().join(" ");
            return if entry.from.is_empty() {
                said
            } else {
                format!("{said} · {}", entry.from)
            };
        }
        match page.kind {
            Which::Days => {
                let days = page.days.keys().filter(|day| page.span.is_of(**day));
                calendar::written_in(days.count())
            }
            Which::Todos => match self.open_in_scope() {
                (0, _) => lang::todos::everything_is_done().to_owned(),
                (open, notes) => lang::terminal::to_do_in(lang::common::notes(notes), open),
            },
        }
    }
}

fn is_monday(day: Date) -> bool {
    day.weekday().to_monday_zero_offset() == 0
}

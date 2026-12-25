//! The state of the terminal version, and what each key does to it. Nothing here touches
//! the disk or the terminal: a key gives back what is to be done as [`Ask`]s, and what
//! came of them arrives as [`Told`].

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use russmd_core::dates::Date;
use russmd_core::index::{Limits, Line as FoundLine};
use russmd_core::library::Note;
use russmd_core::settings::KeptSearch;
use russmd_core::todo::{Group, Item};
use russmd_core::{address, daily, library};

use super::input::Input;
use crate::look::Look;
use crate::notes::Found;
use crate::render::{self, Drawn};

/// How long what was said stays at the foot.
const SAID_FOR: Duration = Duration::from_secs(4);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Today,
    Todo,
    Notes,
}

impl Page {
    pub const ALL: [Page; 3] = [Page::Today, Page::Todo, Page::Notes];

    pub fn name(self) -> &'static str {
        match self {
            Page::Today => "Today",
            Page::Todo => "Todo",
            Page::Notes => "Notes",
        }
    }
}

/// Where a line typed at the foot goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum To {
    Entry,
    Todo,
    Inbox,
}

impl To {
    pub fn label(self) -> &'static str {
        match self {
            To::Entry => "Add to today",
            To::Todo => "Todo for today",
            To::Inbox => "New note in the Inbox",
        }
    }

    fn next(self) -> To {
        match self {
            To::Entry => To::Todo,
            To::Todo => To::Inbox,
            To::Inbox => To::Entry,
        }
    }
}

/// Something to be done outside the app's state.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Add(To, String),
    Tick {
        rel: PathBuf,
        item: Item,
        done: bool,
    },
    /// Give the note to the user's editor.
    Edit(PathBuf),
    /// Give the app an address.
    Open(String),
    Quit,
}

/// What came of it.
pub enum Told {
    Scanned(Box<Found>),
    /// It was done, and what to say of it, if anything.
    Did(Option<String>),
    Failed(String),
}

pub struct Said {
    pub text: String,
    pub trouble: bool,
    until: Instant,
}

/// A row of the Todo page.
#[derive(Clone, Debug)]
pub enum Row {
    Note {
        rel: PathBuf,
        title: String,
        place: String,
    },
    Item {
        rel: PathBuf,
        item: Item,
    },
    Gap,
}

/// A row of the list of notes.
#[derive(Clone, Debug)]
pub struct Hit {
    pub rel: PathBuf,
    pub title: String,
    pub title_ranges: Vec<std::ops::Range<usize>>,
    /// The first line that matched, or with nothing searched for, how the note begins.
    pub line: Option<FoundLine>,
    pub snippet: String,
}

/// A note opened over the page.
pub struct Reader {
    pub rel: PathBuf,
    pub scroll: usize,
    /// A place in the note to begin at, until it has been drawn once.
    pub from: Option<usize>,
}

/// A note as it was last drawn, so that it is not drawn afresh for every key.
struct Kept {
    rel: PathBuf,
    width: usize,
    scan: u64,
    lines: Vec<Drawn>,
}

pub struct App {
    pub look: Look,
    pub daily: String,
    /// The folder templates are in, whose boxes are not todos.
    pub templates: String,
    pub today: Date,
    pub page: Page,
    /// `None` until the folder has been read once.
    pub found: Option<Box<Found>>,
    scan: u64,
    kept: Option<Kept>,

    pub day: Date,
    pub day_scroll: usize,

    pub rows: Vec<Row>,
    pub row: usize,
    pub rows_top: usize,
    pub show_done: bool,
    /// Items ticked since the page was opened, which stay on it.
    just_ticked: Vec<(PathBuf, String)>,

    pub query: Input,
    pub searching: bool,
    /// The searches kept in the app's sidebar.
    pub searches: Vec<KeptSearch>,
    pub hits: Vec<Hit>,
    pub matched: usize,
    /// What was searched for in place of a word with a slip in it.
    pub instead: Vec<String>,
    pub hit: usize,
    pub hits_top: usize,

    pub reader: Option<Reader>,
    pub typing: Option<(To, Input)>,
    pub help: bool,
    pub said: Option<Said>,
    /// How many lines the page had when it was last drawn, for the keys that turn a page.
    pub height: usize,
}

impl App {
    pub fn new(look: Look, daily: String, today: Date, show_done: bool) -> App {
        App {
            look,
            daily,
            templates: russmd_core::template::TEMPLATES_FOLDER.to_owned(),
            today,
            page: Page::Today,
            found: None,
            scan: 0,
            kept: None,
            day: today,
            day_scroll: 0,
            rows: Vec::new(),
            row: 0,
            rows_top: 0,
            show_done,
            just_ticked: Vec::new(),
            query: Input::default(),
            searching: false,
            searches: Vec::new(),
            hits: Vec::new(),
            matched: 0,
            instead: Vec::new(),
            hit: 0,
            hits_top: 0,
            reader: None,
            typing: None,
            help: false,
            said: None,
            height: 1,
        }
    }

    /// Draws everything in other colours.
    pub fn restyle(&mut self, look: Look) {
        self.look = look;
        self.kept = None;
    }

    // ----- What there is ---------------------------------------------------------------------

    /// The daily note on the Today page, whether it has been made or not.
    pub fn day_rel(&self) -> PathBuf {
        daily::rel(&self.daily, self.day)
    }

    pub fn has(&self, rel: &Path) -> bool {
        self.listed(rel).is_some()
    }

    pub fn listed(&self, rel: &Path) -> Option<&Note> {
        self.found.as_ref()?.library.note_at(rel)
    }

    /// The note the page is on: what `e` and `o` are for.
    fn note_in_view(&self) -> Option<PathBuf> {
        if let Some(reader) = &self.reader {
            return Some(reader.rel.clone());
        }
        match self.page {
            Page::Today => Some(self.day_rel()),
            Page::Todo => self.rows[..self.rows.len().min(self.row + 1)]
                .iter()
                .rev()
                .find_map(|row| match row {
                    Row::Note { rel, .. } | Row::Item { rel, .. } => Some(rel.clone()),
                    Row::Gap => None,
                }),
            Page::Notes => self.hits.get(self.hit).map(|hit| hit.rel.clone()),
        }
    }

    pub fn open_todos(&self) -> (usize, usize) {
        let groups = self.groups();
        let open = groups.iter().map(Group::open).sum();
        (open, groups.iter().filter(|group| group.open() > 0).count())
    }

    fn groups(&self) -> Vec<Group> {
        self.found
            .as_ref()
            .map(|found| {
                let places = library::Places {
                    daily: &self.daily,
                    templates: &self.templates,
                    ..library::Places::default()
                };
                found.index.todos(&found.library, places)
            })
            .unwrap_or_default()
    }

    /// The note at `rel` drawn `width` wide. `None` if its text is not here, as when a
    /// sync client has not downloaded it.
    pub fn drawn(&mut self, rel: &Path, width: usize) -> Option<&[Drawn]> {
        let current = self
            .kept
            .as_ref()
            .is_some_and(|kept| kept.rel == rel && kept.width == width && kept.scan == self.scan);
        if !current {
            let text = self.found.as_ref()?.index.text(rel)?;
            self.kept = Some(Kept {
                rel: rel.to_path_buf(),
                width,
                scan: self.scan,
                lines: render::render(text, width, &self.look),
            });
        }
        self.kept.as_ref().map(|kept| kept.lines.as_slice())
    }

    // ----- What comes in ---------------------------------------------------------------------

    pub fn told(&mut self, told: Told) {
        match told {
            Told::Scanned(found) => {
                self.found = Some(found);
                self.scan += 1;
                self.list_todos();
                self.search();
                if let Some(reader) = &self.reader
                    && !self.has(&reader.rel)
                {
                    self.reader = None;
                    self.say("That note is no longer there".to_owned(), true);
                }
            }
            Told::Did(Some(text)) => self.say(text, false),
            Told::Did(None) => {}
            Told::Failed(text) => self.say(text, true),
        }
    }

    pub fn say(&mut self, text: String, trouble: bool) {
        // A problem is worded to follow the program's name, as a command says it.
        let mut letters = text.chars();
        let text = letters
            .next()
            .map(|first| first.to_uppercase().chain(letters).collect())
            .unwrap_or_default();
        self.said = Some(Said {
            text,
            trouble,
            until: Instant::now() + SAID_FOR,
        });
    }

    /// Lets time pass. Says whether there is something new to draw.
    pub fn tick(&mut self, today: Date) -> bool {
        let mut changed = false;
        if self
            .said
            .as_ref()
            .is_some_and(|said| said.until <= Instant::now())
        {
            self.said = None;
            changed = true;
        }
        if today != self.today {
            // A page left on today goes on to the new day at midnight.
            if self.day == self.today {
                self.day = today;
                self.day_scroll = 0;
            }
            self.today = today;
            self.list_todos();
            changed = true;
        }
        changed
    }

    fn list_todos(&mut self) {
        let before = self.rows.get(self.row).cloned();
        let mut rows = Vec::new();
        for group in self.groups() {
            let items: Vec<Item> = group
                .items
                .iter()
                .filter(|item| {
                    !item.done
                        || self.show_done
                        || self
                            .just_ticked
                            .iter()
                            .any(|(rel, text)| *rel == group.rel && *text == item.text)
                })
                .cloned()
                .collect();
            if items.is_empty() {
                continue;
            }
            if !rows.is_empty() {
                rows.push(Row::Gap);
            }
            rows.push(Row::Note {
                rel: group.rel.clone(),
                place: crate::print::place(&group, self.today),
                title: group.title,
            });
            rows.extend(items.into_iter().map(|item| Row::Item {
                rel: group.rel.clone(),
                item,
            }));
        }
        self.rows = rows;
        // The same item stays chosen, wherever it is now.
        if let Some(Row::Item { rel, item }) = before
            && let Some(at) = self.rows.iter().position(|row| {
                matches!(row, Row::Item { rel: r, item: i } if *r == rel && i.text == item.text)
            })
        {
            self.row = at;
        }
        self.settle_row(true);
    }

    /// Moves the choice off a row that is not an item, on or back.
    fn settle_row(&mut self, on: bool) {
        self.row = self.row.min(self.rows.len().saturating_sub(1));
        let is_item = |row: &Row| matches!(row, Row::Item { .. });
        let after = self.rows[self.row.min(self.rows.len())..]
            .iter()
            .position(is_item)
            .map(|more| self.row + more);
        let before = self.rows[..self.rows.len().min(self.row + 1)]
            .iter()
            .rposition(is_item);
        self.row = if on {
            after.or(before)
        } else {
            before.or(after)
        }
        .unwrap_or(0);
    }

    fn search(&mut self) {
        let Some(found) = &self.found else {
            return;
        };
        let chosen = self.hits.get(self.hit).map(|hit| hit.rel.clone());
        let typed = self.query.text();
        if typed.trim().is_empty() {
            self.hits = found
                .library
                .notes
                .iter()
                .map(|note| Hit {
                    rel: note.rel.clone(),
                    title: note.title.clone(),
                    title_ranges: Vec::new(),
                    line: None,
                    snippet: note.snippet.clone(),
                })
                .collect();
            self.matched = self.hits.len();
            self.instead.clear();
        } else {
            let results = found.index.search(&typed, Limits::default());
            self.matched = results.notes;
            self.instead = results.instead.into_iter().map(|(_, used)| used).collect();
            self.hits = results
                .found
                .into_iter()
                .map(|found| Hit {
                    rel: found.rel,
                    title: found.title,
                    title_ranges: found.title_ranges,
                    line: found.lines.into_iter().next(),
                    snippet: String::new(),
                })
                .collect();
        }
        self.hit = chosen
            .and_then(|rel| self.hits.iter().position(|hit| hit.rel == rel))
            .unwrap_or(0);
    }

    // ----- Keys ------------------------------------------------------------------------------

    pub fn paste(&mut self, text: &str) {
        if let Some((_, input)) = &mut self.typing {
            input.insert(text);
        } else if self.searching {
            self.query.insert(&text.replace(['\n', '\r'], " "));
            self.searched_anew();
        }
    }

    fn searched_anew(&mut self) {
        // The best match is the first, so the choice goes back to the top.
        self.hits.clear();
        self.hits_top = 0;
        self.search();
    }

    pub fn key(&mut self, key: KeyEvent) -> Option<Ask> {
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        if control && key.code == KeyCode::Char('c') {
            // The first puts away what is being typed, so that a slip loses only that.
            if self.typing.take().is_some() {
                return None;
            }
            return Some(Ask::Quit);
        }
        if self.help {
            self.help = false;
            return None;
        }
        if self.typing.is_some() {
            return self.typing_key(key);
        }
        if self.searching {
            self.search_key(key);
            return None;
        }
        if control {
            match key.code {
                KeyCode::Char('d') => self.move_by(self.half()),
                KeyCode::Char('u') => self.move_by(-self.half()),
                _ => {}
            }
            return None;
        }
        match key.code {
            KeyCode::Char('q') => return Some(Ask::Quit),
            KeyCode::Char('?') => self.help = true,
            KeyCode::Char('1') => self.go(Page::Today),
            KeyCode::Char('2') => self.go(Page::Todo),
            KeyCode::Char('3') => self.go(Page::Notes),
            KeyCode::Tab => self.turn(1),
            KeyCode::BackTab => self.turn(2),
            KeyCode::Char('a') => self.typing = Some((To::Entry, Input::default())),
            KeyCode::Char('t') => self.typing = Some((To::Todo, Input::default())),
            KeyCode::Char('n') => self.typing = Some((To::Inbox, Input::default())),
            KeyCode::Char('/') => {
                self.go(Page::Notes);
                self.searching = true;
            }
            KeyCode::Char('e') => return self.edit(),
            KeyCode::Char('o') => return self.open_in_app(),
            KeyCode::Up | KeyCode::Char('k') => self.move_by(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_by(1),
            KeyCode::PageUp => self.move_by(-self.whole()),
            KeyCode::PageDown => self.move_by(self.whole()),
            KeyCode::Home | KeyCode::Char('g') => self.move_by(isize::MIN / 2),
            KeyCode::End | KeyCode::Char('G') => self.move_by(isize::MAX / 2),
            _ if self.reader.is_some() => match key.code {
                KeyCode::Esc | KeyCode::Backspace | KeyCode::Left | KeyCode::Char('h') => {
                    self.reader = None;
                }
                KeyCode::Char(' ') => self.move_by(self.whole()),
                _ => {}
            },
            _ => return self.page_key(key),
        }
        None
    }

    fn page_key(&mut self, key: KeyEvent) -> Option<Ask> {
        match (self.page, key.code) {
            (Page::Today, KeyCode::Left | KeyCode::Char('h')) => self.other_day(false),
            (Page::Today, KeyCode::Right | KeyCode::Char('l')) => self.other_day(true),
            (Page::Today, KeyCode::Esc) => self.go(Page::Today),
            (Page::Today, KeyCode::Char(' ')) => self.move_by(self.whole()),
            (Page::Todo, KeyCode::Char(' ' | 'x')) => return self.tick_chosen(),
            (Page::Todo, KeyCode::Char('c')) => {
                self.show_done = !self.show_done;
                self.just_ticked.clear();
                self.list_todos();
            }
            (Page::Notes, KeyCode::Char('s')) => self.next_kept_search(),
            (Page::Notes, KeyCode::Esc) if !self.query.is_empty() => {
                self.query = Input::default();
                self.searched_anew();
            }
            (Page::Todo | Page::Notes, KeyCode::Enter | KeyCode::Right | KeyCode::Char('l')) => {
                self.read_chosen();
            }
            _ => {}
        }
        None
    }

    /// The kept search that is on show, by its place among them.
    pub fn kept_search(&self) -> Option<usize> {
        let typed = self.query.text();
        self.searches
            .iter()
            .position(|search| search.words == typed.trim())
    }

    /// Goes to the next search kept in the app, and after the last to every note.
    fn next_kept_search(&mut self) {
        if self.searches.is_empty() {
            self.say(
                "No searches are kept. Keep one in Russ.MD and it is here too".to_owned(),
                false,
            );
            return;
        }
        let next = self.kept_search().map_or(0, |at| at + 1);
        self.query = Input::default();
        if let Some(search) = self.searches.get(next) {
            self.query.insert(&search.words.replace(['\n', '\r'], " "));
        }
        self.searched_anew();
    }

    fn typing_key(&mut self, key: KeyEvent) -> Option<Ask> {
        let (to, input) = self.typing.as_mut()?;
        match key.code {
            KeyCode::Esc => self.typing = None,
            KeyCode::Tab => *to = to.next(),
            KeyCode::Enter => {
                let (to, input) = self.typing.take()?;
                let text = input.text();
                if !text.trim().is_empty() {
                    return Some(Ask::Add(to, text));
                }
            }
            _ => {
                input.key(key);
            }
        }
        None
    }

    fn search_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.searching = false;
                self.query = Input::default();
                self.searched_anew();
            }
            KeyCode::Enter | KeyCode::Tab => self.searching = false,
            KeyCode::Down => self.move_by(1),
            KeyCode::Up => self.move_by(-1),
            _ => {
                let before = self.query.text();
                self.query.key(key);
                if self.query.text() != before {
                    self.searched_anew();
                }
            }
        }
    }

    fn whole(&self) -> isize {
        let rows = match (&self.reader, self.page) {
            // Two lines to a note.
            (None, Page::Notes) => self.height / 2,
            _ => self.height,
        };
        isize::try_from(rows.saturating_sub(2).max(1)).unwrap_or(1)
    }

    fn half(&self) -> isize {
        (self.whole() / 2).max(1)
    }

    fn go(&mut self, page: Page) {
        self.reader = None;
        if self.page == Page::Today || page == Page::Today {
            self.day = self.today;
            self.day_scroll = 0;
        }
        if self.page != page {
            self.just_ticked.clear();
            self.list_todos();
            self.row = 0;
            self.settle_row(true);
        }
        self.page = page;
    }

    fn turn(&mut self, by: usize) {
        let at = Page::ALL
            .iter()
            .position(|&page| page == self.page)
            .unwrap_or(0);
        self.go(Page::ALL[(at + by) % Page::ALL.len()]);
    }

    fn move_by(&mut self, by: isize) {
        // Scrolling is kept to the note when it is drawn, which is when its length is known.
        if let Some(reader) = &mut self.reader {
            reader.scroll = reader.scroll.saturating_add_signed(by);
            return;
        }
        match self.page {
            Page::Today => self.day_scroll = self.day_scroll.saturating_add_signed(by),
            Page::Todo => {
                self.row = self
                    .row
                    .saturating_add_signed(by)
                    .min(self.rows.len().saturating_sub(1));
                self.settle_row(by > 0);
            }
            Page::Notes => {
                self.hit = self
                    .hit
                    .saturating_add_signed(by)
                    .min(self.hits.len().saturating_sub(1));
            }
        }
    }

    /// The daily note before or after the one on show. Today is one of them even when
    /// nothing is written in it yet.
    fn other_day(&mut self, on: bool) {
        let days = self
            .found
            .iter()
            .flat_map(|found| &found.library.notes)
            .filter_map(|note| library::daily_date(&self.daily, &note.rel))
            .chain([self.today]);
        let next = if on {
            days.filter(|&day| day > self.day).min()
        } else {
            days.filter(|&day| day < self.day).max()
        };
        if let Some(day) = next {
            self.day = day;
            self.day_scroll = 0;
        }
    }

    fn tick_chosen(&mut self) -> Option<Ask> {
        let Some(Row::Item { rel, item }) = self.rows.get_mut(self.row) else {
            return None;
        };
        let listed = item.clone();
        let done = !item.done;
        // Shown at once. The scan after the write says how it really is.
        item.done = done;
        let rel = rel.clone();
        self.just_ticked.push((rel.clone(), listed.text.clone()));
        // The next of one that comes round is written above it, which moves the rest of the
        // note's down. They may be ticked too before the note is read again.
        if done && listed.every.is_some() {
            for row in &mut self.rows {
                if let Row::Item { rel: note, item } = row
                    && *note == rel
                    && item.line >= listed.line
                {
                    item.line += 1;
                }
            }
        }
        Some(Ask::Tick {
            rel,
            item: listed,
            done,
        })
    }

    fn read_chosen(&mut self) {
        let (rel, from) = match self.page {
            Page::Today => return,
            Page::Todo => match self.rows.get(self.row) {
                Some(Row::Item { rel, item }) => {
                    let text = self.found.as_ref().and_then(|found| found.index.text(rel));
                    (rel.clone(), text.map(|text| line_start(text, item.line)))
                }
                _ => return,
            },
            Page::Notes => match self.hits.get(self.hit) {
                Some(hit) => (hit.rel.clone(), hit.line.as_ref().map(|line| line.at.start)),
                None => return,
            },
        };
        self.reader = Some(Reader {
            rel,
            scroll: 0,
            from,
        });
    }

    fn edit(&mut self) -> Option<Ask> {
        let rel = self.note_in_view()?;
        // Today's note is made if it has to be. No other day's is.
        if self.has(&rel) || rel == daily::rel(&self.daily, self.today) {
            return Some(Ask::Edit(rel));
        }
        None
    }

    fn open_in_app(&mut self) -> Option<Ask> {
        let rel = self.note_in_view()?;
        Some(Ask::Open(if self.has(&rel) {
            address::of_note(&rel)
        } else {
            format!("{}://today", address::SCHEME)
        }))
    }
}

/// Where line `number`, counted from 1, begins in `text`.
fn line_start(text: &str, number: usize) -> usize {
    text.split_inclusive('\n')
        .take(number.saturating_sub(1))
        .map(str::len)
        .sum()
}

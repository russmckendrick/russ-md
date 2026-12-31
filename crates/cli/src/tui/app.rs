//! The state of the terminal version, and what each key does to it. Nothing here touches
//! the disk or the terminal: a key gives back what is to be done as [`Ask`]s, and what
//! came of them arrives as [`Told`].
//!
//! There are three columns, as in the app: the places notes are in, what is in the one that
//! is chosen, and the note. The place and the row are the whole of the choice. The note is
//! worked out from them, so it is never one that the list does not have.

mod calendar;
mod commands;
mod diagrams;
mod exploring;
mod exporting;
mod filing;
mod finding;
mod folding;
mod form;
mod going;
mod importing;
mod info;
mod lanes;
mod listing;
mod marking;
mod mentioning;
mod mouse;
mod moving_text;
mod note_board;
mod organising;
mod outside;
mod past;
mod picking;
mod preferences;
mod saved;
mod spelling;
mod tagging;
mod writing;

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use russmd_core::clip::Link;
use russmd_core::connecting::{Client, Pending};
use russmd_core::dates::{Clock, Date, LocalTime};
use russmd_core::deleted::Entry;
use russmd_core::embed::{self, Embeds};
use russmd_core::explore::Map;
use russmd_core::fetch::Fetched;
use russmd_core::file_text::{Kind, Texts};
use russmd_core::filing::{Step, Steps};
use russmd_core::folders::{Details, Folders};
use russmd_core::folds::{Folded, Folds};
use russmd_core::history::By;
use russmd_core::importing::{Done, Found as Importable, Kind as ImportKind};
use russmd_core::index::{self, Limits, Line as FoundLine};
use russmd_core::layout::InfoTab;
use russmd_core::library::{Folder, INBOX_FOLDER, Note, SavedLink};
use russmd_core::links::{self, NewNote};
use russmd_core::mentions;
use russmd_core::outside::Saved as OutsideSaved;
use russmd_core::past::{Against, Shown as Version, Whose};
use russmd_core::pasted::{Pasted, Picture, Saved};
use russmd_core::pins::Pins;
use russmd_core::reach::{Checks, Tally};
use russmd_core::retag::Retag;
use russmd_core::retagging::{Has, Ready, Tagged};
use russmd_core::settings::{Settings, TodoView};
use russmd_core::spelling::Checked;
use russmd_core::theme::Accent;
use russmd_core::timeline;
use russmd_core::todo::{Group, Item, Plan};
use russmd_core::vault::Brought;
use russmd_core::{address, daily, dates, lang, library, link, tags, template, todo};

use self::calendar::Calendars;
pub use self::calendar::{At, Entry as OnDay, Page, Under, Which};
pub use self::commands::Command as Do;
use self::commands::Command;
pub use self::diagrams::{Board, Row as Part, View};
pub use self::exploring::{Beside, CELL, Explore};
pub use self::exporting::{Outcome, Saving};
use self::filing::{Doing, Wanted};
pub use self::finding::Finding;
pub use self::form::{Field, Form, Holds, Tint};
use self::going::Before;
pub use self::importing::{Import, Stage};
pub use self::info::{Info, MapPlace, no_links};
#[cfg(test)]
pub use self::lanes::Lane;
use self::lanes::Lanes;
pub use self::lanes::{Along, Card as TodoCard};
pub use self::listing::Selected;
use self::marking::{Marking, PageText};
pub use self::mentioning::Mentions;
pub use self::mouse::{Grip, Spot, matters};
pub use self::note_board::{Card as NoteCard, NoteLanes, On as OnNotes};
pub use self::outside::{Errand, File};
pub use self::past::{Past, Sheet, is_told};
pub use self::picking::Picker;
pub use self::preferences::{Has as PaneHas, Line as PaneLine, Pane, Panes, Row as PaneRow, Words};
use self::saved::Checking;
use self::spelling::{Guesses, Spelling};
pub use self::tagging::TagSheet;
pub use self::writing::Card;
use self::writing::Opening;
use super::backdrop::Backdrop;
use super::editor::{Editor, Replacements, Save};
use super::input::Input;
use super::pictures::{Came, Pictures};
use crate::look::Look;
use crate::notes::{Binned, Facts, Filed, Found, Job, Led, Pair, Setting};
use crate::render::{self, Drawn, Gallery};

/// How long what was said stays at the foot.
const SAID_FOR: Duration = Duration::from_secs(4);

/// How many letters are read in that time, and how much longer each one more has it stay.
const READ_IN_THAT: usize = 80;
const READ_A_LETTER: Duration = Duration::from_millis(50);

/// A row of the sidebar that can be chosen: whose notes the list has.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    Today,
    All,
    Todo,
    /// Every saved page, those of one collection, and those in none.
    Links,
    Collection(PathBuf),
    Unsorted,
    /// Those whose pages have gone.
    DeadLinks,
    /// The map of the notes and the links between them.
    Explore,
    Folder(PathBuf),
    /// A search kept in the app, by its words.
    Search(String),
    /// A tag, by its key.
    Tag(String),
    /// The notes that link to this one. It is not in the sidebar.
    LinksTo(PathBuf),
    Trash,
}

impl Place {
    fn inbox() -> Place {
        Place::Folder(PathBuf::from(INBOX_FOLDER))
    }
}

/// A row of the sidebar.
#[derive(Clone, Debug)]
pub enum Side {
    Gap,
    Heading(&'static str),
    Place {
        place: Place,
        name: String,
        depth: usize,
        count: Option<usize>,
        /// Whether it is open, for one that has others in it.
        open: Option<bool>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    Sidebar,
    List,
    Note,
}

/// Where a line typed at the foot goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum To {
    Entry,
    Todo,
    /// A note, in the folder that is on show.
    Note,
    /// A template, by its name.
    Template,
    /// The address of a web page, to be saved.
    Link,
    /// Another name for a note or a folder.
    Name,
    /// A folder or a collection, by its name. The saved page at `link` goes in it.
    Folder {
        link: Option<PathBuf>,
    },
    /// The name of a search for these words, which is to be kept.
    Search {
        words: String,
    },
    /// Where this is to be saved, outside the notes.
    File(Box<Saving>),
    /// A markdown file that is to be opened, by its path.
    Path,
    /// The name of a new column of the board of notes.
    Column,
}

impl To {
    fn next(self) -> To {
        match self {
            To::Entry => To::Todo,
            To::Todo => To::Note,
            To::Note => To::Link,
            To::Link | To::Template => To::Entry,
            To::Name
            | To::Folder { .. }
            | To::Search { .. }
            | To::File(_)
            | To::Path
            | To::Column => self,
        }
    }
}

/// Something to be done outside the app's state.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// Open the markdown file at this path, which may be a note.
    OpenFile(PathBuf),
    /// Open the file at this path in Russ.MD, as Open With does.
    OpenInApp(PathBuf),
    /// Leave the file that the page is of, and do this in the notes.
    LeaveFile(Option<Errand>),
    /// Copy the file into the Inbox.
    BringIn(PathBuf),
    /// Write the file with this in it, though it has gone.
    MakeFileAgain(String),
    /// Let go of what was kept of a file because it could not be saved.
    ForgetUnsaved,
    /// Save a file as its page is left, or keep what is typed if it cannot be. `asked` is that
    /// the user has not said what to keep.
    PutAwayFile {
        contents: String,
        expected: String,
        asked: bool,
    },
    /// Forget which files have been opened.
    ClearRecent,
    /// Read what is to be imported.
    ReadImport {
        kind: ImportKind,
        paths: Vec<PathBuf>,
    },
    /// Import what was read, which the state has.
    Import,
    /// Save this outside the notes.
    SaveOutside {
        saving: Box<Saving>,
        to: PathBuf,
        replaces: bool,
    },
    /// Make the map of the notes for the Explore page, as they were read this time.
    MakeMap(u64),
    /// Show a file that was saved there in the Finder.
    ShowFile(PathBuf),
    Add(To, String),
    Tick {
        rel: PathBuf,
        item: Item,
        done: bool,
    },
    /// Change when a todo is due.
    Plan {
        rel: PathBuf,
        item: Item,
        plan: Plan,
    },
    /// Put a todo in another column of the board.
    Move {
        rel: PathBuf,
        item: Item,
        to: russmd_core::board::Column,
    },
    /// Give notes a status, as a column of their board does, or take it away.
    SetStatus {
        notes: Vec<PathBuf>,
        to: Option<String>,
    },
    /// Keep how a folder or the notes with a tag are shown as a board.
    KeepBoard {
        place: russmd_core::note_board::Place,
        board: russmd_core::note_board::Board,
    },
    /// Make the note a link names, and go to it.
    Make(NewNote),
    /// Make a note from a template, and go to it.
    FromTemplate {
        template: PathBuf,
        folder: PathBuf,
    },
    /// Make a note in this folder, whose title is the first line of the text, and go to it.
    AddNote {
        folder: PathBuf,
        text: String,
    },
    /// Make a template of the note, and go to that.
    SaveAsTemplate(PathBuf),
    /// Read the note, to be written in here. Today's is made if it has to be.
    Write(PathBuf),
    /// Write it as it is now.
    Save(Save),
    /// Ask the sites what is at these addresses, which are in this note.
    Preview {
        rel: PathBuf,
        links: Vec<Link>,
    },
    /// Save the picture of a card for the note that is written in, and say what the card is.
    MakeCard(Card),
    /// Put a card in its note.
    PutCard(Card),
    /// Fetch the image at this address, for the note that is written in.
    FetchImage {
        rel: PathBuf,
        address: String,
    },
    /// Save what was fetched, and say what shows it.
    SaveImage {
        rel: PathBuf,
        address: String,
        fetched: Box<Fetched>,
    },
    /// Copy a file into the notes folder, for the same.
    AddFile {
        rel: PathBuf,
        file: PathBuf,
    },
    /// Read what was copied, with its formatting, for the text that is written in.
    PasteFormatted {
        rel: PathBuf,
        is_note: bool,
    },
    /// Fetch and save the pictures of what was pasted `near` a place in the note.
    FetchPictures {
        rel: PathBuf,
        near: usize,
        pictures: Vec<Picture>,
    },
    /// Put the addresses of those in the note, which has been closed since.
    PutPictures {
        rel: PathBuf,
        near: usize,
        saved: Saved,
    },
    /// Ask which words in these lines are misspelt.
    Spell(Vec<String>),
    /// Teach the checker a word, for every app.
    Learn(String),
    /// Keep which headings of a note are folded.
    Fold {
        note: PathBuf,
        folded: BTreeSet<Folded>,
    },
    /// Give the note to the user's own editor.
    Edit(PathBuf),
    /// Move, rename, copy or delete notes, or take that back.
    File(Job),
    Pin {
        notes: Vec<PathBuf>,
        pinned: bool,
    },
    ReadTrash,
    /// Put back what this is in the Trash.
    PutBack(Entry),
    /// Delete something in the Trash for good, by its id.
    DeleteNow(String),
    EmptyTrash,
    /// Show the file in the Finder.
    Reveal(PathBuf),
    /// Read the notes that have a tag, for the sheet that renames it or takes it out.
    ReadTagged {
        key: String,
        notes: Vec<Has>,
    },
    /// Read the notes that name this one and have no link to it.
    ReadMentions(PathBuf),
    /// Work out what that would change in them.
    GoThrough {
        key: String,
        tagged: Arc<Vec<Tagged>>,
        retag: Option<Retag>,
    },
    /// Save the page at an address in a collection, or in none.
    SavePage {
        folder: Option<PathBuf>,
        text: String,
    },
    /// Make a folder or a collection in `parent`, and put the saved page at `link` in it.
    NewFolder {
        parent: PathBuf,
        name: String,
        link: Option<PathBuf>,
    },
    /// Change a saved link, and then put it in the collection at `into`.
    ChangeLink {
        rel: PathBuf,
        changes: Vec<link::Change>,
        into: Option<PathBuf>,
    },
    /// Ask a saved page again what it is, or for its text.
    FetchPage {
        rel: PathBuf,
        address: String,
    },
    FetchText {
        rel: PathBuf,
        address: String,
    },
    /// Ask the sites whether what is at these addresses is still there, and stop asking.
    CheckLinks(Vec<String>),
    StopChecking,
    /// Keep what they said, for the app too.
    KeepChecks(Tally),
    /// Give a folder its icon, colour, description and template.
    Customise {
        folder: PathBuf,
        details: Details,
    },
    /// Read what has happened to a note.
    ReadHistory(Whose),
    /// Count the lines that some changes of it added and took away.
    CountLines {
        note: PathBuf,
        pairs: Vec<Pair>,
        now: String,
    },
    /// Compare the note with a version of it or with its conflict copy.
    Compare {
        note: PathBuf,
        against: Against,
        /// The version after it, for what one change did.
        next: Option<String>,
        now: String,
    },
    /// Put the text of a version in a note that holds `expected`.
    PutText {
        rel: PathBuf,
        version: String,
        expected: String,
        by: By,
    },
    /// Take that back, or do it again.
    TurnText {
        rel: PathBuf,
        version: String,
        expected: String,
    },
    /// Delete every version of a note, or of them all.
    ClearHistory(Option<PathBuf>),
    /// Keep something that was chosen, for the app too.
    Set(Setting),
    /// Look at what Settings shows that is not among the settings.
    ReadFacts,
    /// Have the notes be in this folder.
    UseFolder(PathBuf),
    /// Work out what connecting an assistant's app would change, or disconnecting it, and
    /// make that change.
    Propose {
        client: Client,
        connect: bool,
    },
    Connect(Pending),
    /// Go to the note for assistants, or to a template of the app's own daily note, which are
    /// made for it.
    Instructions,
    DailyTemplate,
    /// Show the folder for the user's own themes in the Finder.
    ShowThemes,
    /// Read the folder again: where some of the notes are has another name.
    ReadAgain,
    /// Give the app an address.
    Open(String),
    Quit,
}

impl Ask {
    /// Whether the notes are as they were once it is done, and need not be read again.
    pub fn leaves_notes(&self) -> bool {
        matches!(
            self,
            Ask::ReadTrash
                | Ask::OpenFile(_)
                | Ask::OpenInApp(_)
                | Ask::Pin { .. }
                | Ask::DeleteNow(_)
                | Ask::EmptyTrash
                | Ask::Reveal(_)
                | Ask::SaveOutside { .. }
                | Ask::ShowFile(_)
                | Ask::MakeMap(_)
                | Ask::ClearRecent
                | Ask::ForgetUnsaved
                | Ask::PutAwayFile { .. }
                | Ask::ReadImport { .. }
                | Ask::ReadTagged { .. }
                | Ask::ReadMentions(_)
                | Ask::GoThrough { .. }
                | Ask::Customise { .. }
                | Ask::KeepBoard { .. }
                | Ask::Set(_)
                | Ask::ReadFacts
                | Ask::Propose { .. }
                | Ask::Connect(_)
                | Ask::ShowThemes
                | Ask::Fold { .. }
                | Ask::Spell(_)
                | Ask::Learn(_)
                | Ask::ReadHistory(_)
                | Ask::CountLines { .. }
                | Ask::Compare { .. }
                | Ask::ClearHistory(_)
                | Ask::KeepChecks(_)
                | Ask::Open(_)
        )
    }
}

/// What came of it.
pub enum Told {
    /// A todo was changed, or could not be: what was done, if anything was.
    Changed(Result<Option<Step>, String>),
    /// Notes were given a status: what was done, if anything was, and why some were not.
    StatusSet {
        step: Option<Step>,
        problems: Vec<String>,
    },
    /// Where a path leads that was to be opened.
    Led(Led),
    /// What became of saving a file from outside the notes, and that what was typed in one
    /// has been kept as its page was left.
    FileSaved(Result<OutsideSaved, String>),
    KeptUnsaved,
    /// A file has been copied into the notes.
    Brought(Brought),
    /// The files that have been opened, the latest first.
    Recent(Vec<PathBuf>),
    /// What was copied, as markdown if it had its formatting, and its words.
    Formatted {
        rel: PathBuf,
        pasted: Option<Box<Pasted>>,
        words: Option<String>,
    },
    /// The pictures of a paste that are saved now, and how many are not.
    Pictures {
        rel: PathBuf,
        near: usize,
        saved: Saved,
        lost: usize,
    },
    /// What there is to import, or why it cannot be, and the folder that it would go in.
    ImportRead {
        found: Result<Box<Importable>, String>,
        folder: String,
    },
    /// How many notes or links have been written, and what came of it in the end.
    ImportWritten(usize),
    Imported(Result<Done, String>),
    /// The map of the notes, or a better one of the same.
    Mapped {
        of: u64,
        map: Box<Map>,
        first: bool,
    },
    /// Something was to be saved outside the notes, and what became of it.
    SavedOutside {
        saving: Box<Saving>,
        to: PathBuf,
        outcome: Outcome,
    },
    Scanned(Box<Found>),
    /// What the PDFs and pictures in the notes say, as far as the app has read them.
    FileTexts(Texts),
    /// A picture for a note, or that there is none.
    Picture(Box<Came>),
    /// It was done, and what to say of it, if anything.
    Did(Option<String>),
    /// Something that was chosen was kept or could not be, and the settings as they are.
    Kept {
        now: Option<Box<Settings>>,
        problem: Option<String>,
    },
    /// What Settings looks up.
    Facts(Box<Facts>),
    /// The notes are in another folder from now on.
    UsesFolder,
    Proposed {
        client: Client,
        change: Result<Option<Pending>, String>,
    },
    Connected {
        client: Client,
        done: Result<String, String>,
    },
    /// Notes were moved, renamed, copied or deleted. The notes as they are since come with
    /// it, so that there is no moment at which what moved is known by a path that is not.
    Filed {
        filed: Box<Filed>,
        found: Option<Box<Found>>,
    },
    Pinned(Pins),
    /// What the folders have been given now.
    Folders(Folders),
    /// A folder was made, and what is to go in it.
    MadeFolder {
        rel: PathBuf,
        link: Option<PathBuf>,
    },
    /// What is in the Trash now.
    Trash(Vec<Binned>),
    /// The notes that have the tag `key`, and how many of them could not be read.
    Tagged {
        key: String,
        tagged: Arc<Vec<Tagged>>,
        unread: usize,
    },
    GoneThrough {
        key: String,
        ready: Box<Ready>,
    },
    /// The notes that name `note`.
    Mentions {
        note: PathBuf,
        found: mentions::Found,
    },
    /// A note was made, to be gone to once the folder has been read.
    Made(PathBuf),
    /// The same with something in it, and the addresses there that can be cards.
    MadeWith {
        rel: PathBuf,
        links: Vec<Link>,
    },
    /// A note was read, to be written in.
    Opened {
        rel: PathBuf,
        contents: String,
    },
    /// What was written in a note is saved, in the note at this path. It is another than was
    /// asked for if that had been changed by something else.
    Stored(PathBuf),
    /// It could not be, and why.
    NotStored(String),
    /// Something was added to a note, and what to say of it. The addresses in it that can be
    /// cards are still to be asked about.
    Added {
        said: String,
        rel: PathBuf,
        links: Vec<Link>,
    },
    /// The markdown of a card for the note that is written in.
    Card {
        address: String,
        card: String,
    },
    /// The image or the file is in the notes folder, and this shows it in the note at `rel`.
    Image {
        rel: PathBuf,
        markdown: String,
    },
    /// It could not be put there, and why.
    NoImage(String),
    /// What has happened to a note, and what of it could not be read.
    History {
        note: PathBuf,
        rows: Vec<timeline::Row>,
        problem: Option<String>,
    },
    Counted {
        note: PathBuf,
        counts: Vec<(Pair, (usize, usize))>,
    },
    Compared {
        against: Against,
        shown: Result<Box<Version>, String>,
    },
    /// The text of a version is in a note, or was taken out again.
    TextPut {
        rel: PathBuf,
        before: String,
        after: String,
    },
    TextTurned {
        rel: PathBuf,
        before: String,
        after: String,
    },
    HistoryCleared,
    /// Which words in some lines are misspelt.
    Spelt(Checked),
    /// The checker has learned a word.
    Learned,
    /// A card was put in a note, which may have a name from it now.
    Carded {
        from: PathBuf,
        to: PathBuf,
    },
    /// A saved link was changed, and may have another name now. `into` is where it is still
    /// to go.
    LinkChanged {
        from: PathBuf,
        to: PathBuf,
        into: Option<PathBuf>,
    },
    /// Which links are dead now.
    Checks(Checks),
    /// A web page was saved, and is still to be asked what it is.
    Saved {
        rel: PathBuf,
        address: String,
    },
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
    /// What stands over a group: when its items are due, or the note they are in.
    Head {
        title: String,
        place: String,
    },
    Item {
        rel: PathBuf,
        item: Item,
    },
    /// The note of the item above it, in a group that is not of one note.
    From(String),
    Gap,
}

/// A row of the list of notes.
#[derive(Clone, Debug)]
pub struct Hit {
    pub rel: PathBuf,
    pub title: String,
    pub title_ranges: Vec<std::ops::Range<usize>>,
    /// The first line that matched, when something is searched for.
    pub line: Option<FoundLine>,
    /// The file that matched, for a note that is only here because of one.
    pub file: Option<HitFile>,
    /// What is under the title otherwise.
    pub under: String,
    /// When it was last changed, or saved, in as few words as say it.
    pub when: String,
    /// It is a link whose page has gone, which is said in the place of its day.
    pub dead: bool,
    /// The group that begins with it, in a list that is parted by date.
    pub group: Option<String>,
    /// It is a folder, which only the Trash lists.
    pub folder: bool,
}

/// A PDF or a picture that a note was found by, with the first line of it that matched.
#[derive(Clone, Debug)]
pub struct HitFile {
    pub rel: PathBuf,
    pub name: String,
    /// The page the line is on, in a PDF.
    pub page: Option<usize>,
    pub text: String,
    pub ranges: Vec<std::ops::Range<usize>>,
}

impl Hit {
    fn plain(rel: &Path, title: &str, under: String) -> Hit {
        Hit {
            rel: rel.to_path_buf(),
            title: title.to_owned(),
            title_ranges: Vec::new(),
            line: None,
            file: None,
            under,
            when: String::new(),
            dead: false,
            group: None,
            folder: false,
        }
    }

    fn of(found: index::Found) -> Hit {
        let line = found.lines.into_iter().next();
        let wanted = found.by_files || line.is_none();
        let file = found.files.into_iter().next().filter(|_| wanted);
        let file = file.and_then(|file| {
            let name = file.name();
            let line = file.lines.into_iter().next()?;
            Some(HitFile {
                rel: file.rel,
                name,
                page: (file.kind == Kind::Pdf).then_some(line.page),
                text: line.text,
                ranges: line.ranges,
            })
        });
        Hit {
            rel: found.rel,
            title: found.title,
            title_ranges: found.title_ranges,
            // The file is what says why the note is here.
            line: line.filter(|_| file.is_none()),
            file,
            under: String::new(),
            when: String::new(),
            dead: false,
            group: None,
            folder: false,
        }
    }

    /// How many rows of the list it takes: its title and a line, and the name of the file
    /// between them when the line is from one.
    pub fn lines(&self) -> usize {
        if self.file.is_some() { 3 } else { 2 }
    }

    /// The same with what stands over it: the name of the group it begins, and a blank row
    /// before that.
    pub fn height(&self) -> usize {
        self.lines() + if self.group.is_some() { 2 } else { 0 }
    }
}

/// What a note says under its title when nothing is written in it.
const NOTHING_WRITTEN: &str = lang::notes::nothing_written_yet_label();

fn under_title(note: &Note) -> &str {
    if note.blank {
        NOTHING_WRITTEN
    } else {
        &note.snippet
    }
}

/// When something was, in a cell or two: `14:32`, `Tue`, `12 Dec`. `parted` is for a list
/// whose groups already say which day yesterday is.
fn briefly(when: LocalTime, today: Date, parted: bool) -> String {
    let short = |name: &str| name.chars().take(3).collect::<String>();
    let day = when.date;
    match day.until(today).map(|span| span.get_days()) {
        Ok(0) => format!("{:02}:{:02}", when.hour, when.minute),
        Ok(1) if parted => format!("{:02}:{:02}", when.hour, when.minute),
        Ok(1) => lang::common::yesterday().to_owned(),
        Ok(2..=6) => short(dates::day_name(day)),
        _ if day.year() == today.year() => {
            format!("{} {}", day.day(), short(dates::month_name(day)))
        }
        _ => format!(
            "{} {} {}",
            day.day(),
            short(dates::month_name(day)),
            day.year()
        ),
    }
}

/// The note in the third column, and how far down it is.
pub struct Shown {
    pub rel: PathBuf,
    /// What led to it: the todo, or the words searched for. Another is another place in it.
    by: String,
    pub scroll: usize,
    /// A place in the note to begin at, until it has been drawn once. It is a little way down
    /// the page, or at its top.
    pub from: Option<usize>,
    pub at_top: bool,
    /// The name of the file that a search found it by, which is marked in it.
    pub file: Option<String>,
    /// The link, the box or the heading in it that is chosen, by its number.
    pub chosen: Option<usize>,
    /// Folded headings that are open while it is shown, since something under them was gone
    /// to.
    pub lifted: BTreeSet<Folded>,
}

impl Shown {
    /// The note from its beginning, with nothing that led to it.
    fn new(rel: PathBuf) -> Shown {
        Shown {
            rel,
            by: String::new(),
            scroll: 0,
            from: None,
            at_top: false,
            file: None,
            chosen: None,
            lifted: BTreeSet::new(),
        }
    }
}

/// A note as it was last drawn, so that it is not drawn afresh for every key.
struct Kept {
    rel: PathBuf,
    width: usize,
    scan: u64,
    lines: Vec<Drawn>,
    /// The text of the page, if it is a saved one whose text is here.
    page: Option<PageText>,
}

pub struct App {
    pub look: Look,
    /// What the user has chosen, here and in the app.
    pub settings: Settings,
    pub daily: String,
    /// The folder templates are in, whose boxes are not todos.
    pub templates: String,
    /// The folder saved pages are in.
    pub links: String,
    pub today: Date,
    pub place: Place,
    pub column: Column,
    /// Whether the sidebar and the list are on show, where there is room for them. One that
    /// is not is there while it has the keyboard.
    pub sidebar: bool,
    pub list: bool,
    /// The folders and tags whose rows are open.
    open: HashSet<Place>,
    /// The notes folder, and what the app has been told of the folders in it.
    pub root: PathBuf,
    pub folders: Folders,
    pub pins: Pins,
    /// The headings that are folded, in the notes that are read.
    folds: Folds,
    /// How many of the list, at its top, are pinned.
    pinned: usize,
    pub trash: Vec<Binned>,
    /// What can be taken back, what is still to be done, and how far that has got.
    steps: Steps,
    waiting: VecDeque<Wanted>,
    doing: Doing,
    /// The todos that are being changed, whose steps are not kept for Undo yet.
    changing: usize,
    /// A note that a job brought, until it has been read.
    reveal: Option<PathBuf>,
    /// The heading that is gone to in it.
    under: Option<String>,
    /// The note that is being given another name at the foot.
    naming: Option<PathBuf>,
    /// The note that was chosen in each place when it was left.
    left: HashMap<Place, PathBuf>,
    pub side_top: usize,
    /// `None` until the folder has been read once.
    pub found: Option<Box<Found>>,
    file_texts: Texts,
    pub scan: u64,
    kept: Option<Kept>,
    /// The pictures, in a terminal that draws them, and whether they are wanted.
    pub pictures: Option<Pictures>,
    pub show_pictures: bool,

    /// For a day or a time that is put in a note.
    pub clock: Clock,
    /// Nothing in the list is chosen, which `esc` in it does.
    pub unchosen: bool,
    /// The day that is shown as one with no note.
    pub empty_day: Option<Date>,
    /// What is where the note would be then.
    pub backdrop: Backdrop,
    pub calendars: Calendars,
    pub lanes: Lanes,
    pub note_lanes: NoteLanes,
    /// Notes that were given a status here, until the notes have been read again.
    given: HashMap<PathBuf, Option<String>>,

    pub rows: Vec<Row>,
    pub row: usize,
    pub rows_top: usize,
    pub show_done: bool,
    /// Items ticked since the page was opened, which stay on it.
    just_ticked: Vec<(PathBuf, String)>,

    pub query: Input,
    pub searching: bool,
    /// Where a search was begun from, which it goes back to.
    searched_from: Option<Place>,
    pub hits: Vec<Hit>,
    /// The empty days that are among them because they are chosen or selected.
    kept_days: Vec<PathBuf>,
    pub matched: usize,
    /// What was searched for in place of a word with a slip in it.
    pub instead: Vec<String>,
    /// Why nothing was found, when it is that there is no folder of that name.
    pub no_folder: Option<String>,
    pub hit: usize,
    pub hits_top: usize,
    /// The notes in the list that are selected together.
    selected: Selected,

    pub shown: Option<Shown>,
    /// What was shown before each link that was followed. The first is the list's.
    trail: Vec<Option<Shown>>,
    /// Where to go back to from what links to a note.
    befores: Vec<Before>,
    /// The note that following a link again will make.
    offered: Option<NewNote>,
    /// A note that has been made and not yet been read.
    made: Option<PathBuf>,
    /// Note info, while it is on show, and the versions of the note that it is about.
    pub info: Option<Info>,
    /// The tab it was at when it was last put away.
    info_tab: InfoTab,
    pub past: Past,
    /// The note that is to be gone to once the one that is written in is closed.
    going: Option<(PathBuf, Option<usize>)>,
    pub picker: Option<Picker>,
    pub tag_sheet: Option<TagSheet>,
    pub mentions: Option<Mentions>,
    pub form: Option<Form>,
    /// The file that the page is of, if that is not of the notes.
    pub file: Option<File>,
    /// The files that have been opened from outside the notes, the latest first.
    pub recent: Vec<PathBuf>,
    /// What is to be said once the program has ended.
    pub parting: Option<String>,
    /// Something that is being imported, from the path of it to what came of it.
    pub importing: Option<Import>,
    /// Settings, while it is open, and how many changes of a setting are being kept.
    pub panes: Option<Panes>,
    pub keeping: usize,
    /// The Explore page.
    pub explore: Explore,
    /// A PDF is being made. One is made at a time.
    saving_pdf: bool,
    /// The folder that something was last saved in, outside the notes, and what that was.
    saved_in: Option<PathBuf>,
    saved_last: Option<PathBuf>,
    /// Which links are dead, the check that is being done, and how the last one went.
    checks: Checks,
    checking: Option<Checking>,
    checked: Option<String>,
    /// The link whose page has been asked for its text, and one whose text has come and is to
    /// be gone to.
    text_asked: Option<PathBuf>,
    text_wanted: Option<PathBuf>,
    /// The words of a saved page that are being chosen, the word that the pointer was pressed
    /// on, and where the page was last drawn.
    marking: Option<Marking>,
    pressed: Option<usize>,
    pub page_area: Option<Rect>,
    /// A folder that has been made and not yet been read.
    made_folder: Option<PathBuf>,
    /// The folder that the line at the foot is for, if it is not that of the place.
    line_in: Option<PathBuf>,
    /// What the last menu was beside, for one that opens from it.
    menu_near: Option<Rect>,
    /// The tag that a job has changed, until the notes have been read since.
    retagged: Option<Retag>,
    pub typing: Option<(To, Input)>,
    /// The bar that finds in the note.
    pub finding: Option<Finding>,
    spelling: Spelling,
    /// What a misspelt word may have been meant to be. The system answers it at once.
    pub guesses: Guesses,
    /// Asks what the user's text replacements have for the words of a piece of text.
    pub replacements: Replacements,
    /// The note that is written in, and one that has been asked for.
    pub editor: Option<Editor>,
    /// The diagram that has the page to itself.
    pub board: Option<Board>,
    opening: Option<Opening>,
    /// Whether a note has been written since the folder was last read.
    unread: bool,
    /// What is still to be asked for that no key asked for.
    asks: VecDeque<Ask>,
    /// How many pages have been asked what they are, for a card, and have not answered.
    pub asking: usize,
    /// Those that have, until there is a place for their cards.
    cards: VecDeque<Card>,
    /// A card is being made for the note that is written in.
    placing: bool,
    /// What something done in the editor asks for, until the key that did it is answered.
    wished: Option<Ask>,
    /// Text for the clipboard, until it is put there.
    pub copied: Option<String>,
    /// The same with its formatting, which goes beside it.
    pub copied_html: Option<String>,
    /// Whether the clipboard is this Mac's, and what is on it can be read.
    pub has_clipboard: bool,
    pub help: bool,
    /// How far down the list of keys is, in a window too short for it.
    pub help_top: usize,
    pub said: Option<Said>,
    /// How many lines the list and the note had when they were last drawn, for the keys that
    /// turn a page.
    pub list_height: usize,
    pub note_height: usize,

    /// Whether the mouse is ours. When it is not, the terminal selects text with it.
    pub mouse_on: bool,
    /// Where each thing that can be clicked was last drawn, the top one last.
    pub spots: Vec<(Rect, Spot)>,
    /// Whether the sidebar and the list have been scrolled away from what is chosen.
    pub side_loose: bool,
    pub list_loose: bool,
}

impl App {
    pub fn new(look: Look, settings: Settings, today: Date) -> App {
        App {
            look,
            daily: settings.daily_folder().to_owned(),
            templates: settings.templates_folder().to_owned(),
            links: settings.links_folder().to_owned(),
            today,
            place: Place::Today,
            column: Column::Note,
            sidebar: settings.terminal_sidebar,
            list: settings.terminal_list,
            open: HashSet::new(),
            root: PathBuf::new(),
            folders: Folders::default(),
            pins: Pins::default(),
            folds: Folds::default(),
            pinned: 0,
            trash: Vec::new(),
            steps: Steps::default(),
            waiting: VecDeque::new(),
            doing: Doing::Nothing,
            changing: 0,
            reveal: None,
            under: None,
            naming: None,
            left: HashMap::new(),
            side_top: 0,
            found: None,
            file_texts: Texts::default(),
            scan: 0,
            kept: None,
            pictures: None,
            show_pictures: true,
            clock: Clock::default(),
            unchosen: false,
            empty_day: None,
            backdrop: Backdrop::new(),
            calendars: Calendars::default(),
            lanes: Lanes::default(),
            note_lanes: NoteLanes::default(),
            given: HashMap::new(),
            rows: Vec::new(),
            row: 0,
            rows_top: 0,
            show_done: settings.show_done_todos,
            just_ticked: Vec::new(),
            query: Input::default(),
            searching: false,
            searched_from: None,
            hits: Vec::new(),
            kept_days: Vec::new(),
            matched: 0,
            instead: Vec::new(),
            no_folder: None,
            hit: 0,
            hits_top: 0,
            selected: Selected::default(),
            shown: None,
            trail: Vec::new(),
            befores: Vec::new(),
            offered: None,
            made: None,
            info: None,
            info_tab: InfoTab::default(),
            past: Past::default(),
            going: None,
            picker: None,
            tag_sheet: None,
            mentions: None,
            importing: None,
            file: None,
            recent: Vec::new(),
            parting: None,
            form: None,
            panes: None,
            keeping: 0,
            explore: Explore::default(),
            saving_pdf: false,
            saved_in: None,
            saved_last: None,
            checks: Checks::default(),
            checking: None,
            checked: None,
            text_asked: None,
            text_wanted: None,
            marking: None,
            pressed: None,
            page_area: None,
            made_folder: None,
            line_in: None,
            menu_near: None,
            retagged: None,
            typing: None,
            finding: None,
            spelling: Spelling::default(),
            guesses: |_| Vec::new(),
            replacements: |_| Vec::new(),
            editor: None,
            board: None,
            opening: None,
            unread: false,
            asks: VecDeque::new(),
            asking: 0,
            cards: VecDeque::new(),
            placing: false,
            wished: None,
            copied: None,
            copied_html: None,
            has_clipboard: false,
            help: false,
            help_top: 0,
            said: None,
            list_height: 1,
            note_height: 1,
            mouse_on: true,
            spots: Vec::new(),
            side_loose: false,
            list_loose: false,
            settings,
        }
    }

    /// Draws everything in other colours.
    pub fn restyle(&mut self, look: Look) {
        if let Some(pictures) = &mut self.pictures {
            pictures.restyle(look.tokens.clone());
        }
        self.look = look;
        self.kept = None;
        self.past.redraw();
    }

    /// The note is drawn afresh the next time.
    fn forget_drawn(&mut self) {
        self.kept = None;
    }

    /// The page has been cleared, and with it perhaps the pictures.
    pub fn cleared(&mut self) {
        if let Some(pictures) = &mut self.pictures {
            pictures.send_again();
            self.kept = None;
        }
    }

    // ----- What there is ---------------------------------------------------------------------

    fn today_rel(&self) -> PathBuf {
        daily::rel(&self.daily, self.today)
    }

    pub fn has(&self, rel: &Path) -> bool {
        self.listed(rel).is_some()
    }

    pub fn listed(&self, rel: &Path) -> Option<&Note> {
        self.found.as_ref()?.library.note_at(rel)
    }

    pub fn saved(&self, rel: &Path) -> Option<&SavedLink> {
        self.found.as_ref()?.library.link_at(rel)
    }

    /// Whether there are daily notes, which All notes can leave out.
    pub fn has_days(&self) -> bool {
        let mut notes = self.found.iter().flat_map(|found| &found.library.notes);
        notes.any(|note| note.daily.is_some())
    }

    fn in_all_notes(&self, note: &Note) -> bool {
        let scope = self.settings.all_notes();
        scope.holds(&note.rel, note.kind())
    }

    /// The day the note at `rel` is for, if it is a daily note.
    pub fn day_of(&self, rel: &Path) -> Option<Date> {
        library::daily_date(&self.daily, rel)
    }

    /// The note the third column is to show, what led to it and where in it to begin.
    fn wanted(&self) -> Option<Shown> {
        if self.file.is_some() {
            let note = self.found.as_ref()?.library.notes.first()?;
            return Some(Shown::new(note.rel.clone()));
        }
        if self.has_selected() || self.is_whole_page() {
            return None;
        }
        let shown = |rel: &Path, by: String, from| Shown {
            by,
            from,
            ..Shown::new(rel.to_path_buf())
        };
        if let Some(day) = self.empty_day.filter(|_| self.place == Place::Today) {
            return Some(shown(&self.rel_of_day(day), String::new(), None));
        }
        if self.unchosen {
            return None;
        }
        if self.place == Place::Todo {
            return match self.rows.get(self.row)? {
                Row::Item { rel, item } => {
                    let text = self.found.as_ref()?.index.text(rel);
                    let from = text.map(|text| line_start(text, item.line));
                    Some(shown(rel, item.text.clone(), from))
                }
                Row::Head { .. } | Row::From(_) | Row::Gap => None,
            };
        }
        let hit = self.hits.get(self.hit)?;
        let from = match &hit.file {
            Some(file) => {
                let text = self.found.as_ref()?.index.text(&hit.rel);
                text.and_then(|text| links::place_of_file(text, &hit.rel, &file.rel))
                    .map(|place| place.start)
            }
            None => hit.line.as_ref().map(|line| line.at.start),
        };
        Some(Shown {
            file: hit.file.as_ref().map(|file| file.name.clone()),
            ..shown(&hit.rel, self.query.text(), from)
        })
    }

    /// Turns the third column to the note that is chosen. One that is there already stays
    /// where it was scrolled to, and so do those its links were followed to.
    fn aim(&mut self) {
        self.tidy_days();
        self.aim_at_list();
        // A file has the page to itself.
        if self.file.is_some() {
            self.column = Column::Note;
        }
        // Todo as a calendar has no list beside it for the keyboard to be in, nor has Explore.
        if self.is_whole_page() && self.column == Column::List {
            self.column = Column::Note;
        }
        self.tidy_find();
        self.tidy_marking();
        self.follow_board();
    }

    fn aim_at_list(&mut self) {
        let wanted = self.wanted();
        let listed = self.trail.first().unwrap_or(&self.shown);
        let same = match (listed, &wanted) {
            (Some(shown), Some(wanted)) => shown.rel == wanted.rel && shown.by == wanted.by,
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        self.trail.clear();
        self.shown = wanted;
    }

    // ----- The sidebar -----------------------------------------------------------------------

    /// The sidebar's rows, from the top.
    pub fn side(&self) -> Vec<Side> {
        let row = |place, name: &str, count: usize| Side::Place {
            place,
            name: name.to_owned(),
            depth: 0,
            count: (count > 0).then_some(count),
            open: None,
        };
        let library = self.found.as_ref().map(|found| &found.library);
        let notes = library.map_or(0, |library| {
            let notes = library.notes.iter();
            notes.filter(|note| self.in_all_notes(note)).count()
        });
        let inbox = library.map_or(0, |library| {
            let inbox = Path::new(INBOX_FOLDER);
            let notes = library.notes.iter();
            notes.filter(|note| note.rel.starts_with(inbox)).count()
        });
        let links = library.map_or(0, |library| library.links.len());
        let mut rows = vec![
            row(Place::Today, lang::common::today(), 0),
            row(Place::All, lang::common::all_notes(), notes),
            row(Place::inbox(), lang::common::inbox(), inbox),
            row(Place::Todo, lang::common::todo(), self.open_todos().0),
        ];
        let has_collections =
            library.is_some_and(|library| !library.collections.is_empty()) || self.dead_links() > 0;
        rows.push(Side::Place {
            place: Place::Links,
            name: lang::common::links_label().to_owned(),
            depth: 0,
            count: (links > 0).then_some(links),
            open: has_collections.then(|| self.open.contains(&Place::Links)),
        });
        self.collection_rows(&mut rows);
        rows.push(row(Place::Explore, lang::common::explore(), 0));
        let section = |rows: &mut Vec<Side>, name| rows.extend([Side::Gap, Side::Heading(name)]);
        // The Inbox has its own row above.
        let folders: Vec<&Folder> = library
            .iter()
            .flat_map(|library| library.sidebar_folders(&self.templates))
            .filter(|folder| folder.rel != Path::new(INBOX_FOLDER))
            .collect();
        if !folders.is_empty() {
            section(&mut rows, lang::notes::folders());
            for folder in folders {
                self.folder_rows(folder, 0, &mut rows);
            }
        }
        if !self.settings.searches.is_empty() {
            section(&mut rows, lang::notes::searches());
            rows.extend(
                self.settings
                    .searches
                    .iter()
                    .map(|search| row(Place::Search(search.words.clone()), &search.name, 0)),
            );
        }
        let all = self
            .found
            .as_ref()
            .map_or(&[][..], |found| found.index.tags());
        if !all.is_empty() {
            section(&mut rows, lang::common::tags());
        }
        for (at, tag) in all.iter().enumerate() {
            // The key of a tag comes first of those it can be nested under, and is itself.
            let hidden = tags::with_parents(&tag.key)
                .any(|above| above != tag.key && !self.open.contains(&Place::Tag(above.into())));
            if hidden {
                continue;
            }
            let place = Place::Tag(tag.key.clone());
            let parent = all
                .get(at + 1)
                .is_some_and(|next| tags::is_under(&next.key, &tag.key));
            rows.push(Side::Place {
                open: parent.then(|| self.open.contains(&place)),
                place,
                name: format!("#{}", tag.leaf()),
                depth: tag.depth(),
                count: Some(tag.notes + tag.links),
            });
        }
        rows.push(Side::Gap);
        rows.push(row(Place::Trash, lang::common::trash(), self.trash.len()));
        rows
    }

    fn folder_rows(&self, folder: &Folder, depth: usize, rows: &mut Vec<Side>) {
        let place = Place::Folder(folder.rel.clone());
        let open = self.open.contains(&place);
        rows.push(Side::Place {
            place,
            name: folder.name.clone(),
            depth,
            count: None,
            open: (!folder.children.is_empty()).then_some(open),
        });
        if open {
            for child in &folder.children {
                self.folder_rows(child, depth + 1, rows);
            }
        }
    }

    /// The colour the user has given a folder's icon in the app.
    pub fn folder_colour(&self, folder: &Path) -> Option<Accent> {
        self.folders.get(&self.root, folder)?.colour
    }

    /// What the list is of.
    pub fn place_name(&self) -> String {
        match &self.place {
            Place::Today => lang::common::daily_notes().to_owned(),
            Place::All => lang::common::all_notes().to_owned(),
            Place::Todo => lang::common::todo().to_owned(),
            Place::Links => lang::common::links_label().to_owned(),
            Place::Unsorted => lang::links::unsorted().to_owned(),
            Place::DeadLinks => lang::links::dead_links().to_owned(),
            Place::Collection(folder) => {
                crate::notes::shown(folder.strip_prefix(&self.links).unwrap_or(folder))
                    .replace('/', " / ")
            }
            Place::Folder(folder) => folder
                .iter()
                .map(|part| part.to_string_lossy())
                .collect::<Vec<_>>()
                .join(" / "),
            Place::Search(words) => self
                .settings
                .kept_search(words)
                .map_or_else(|| words.clone(), |search| search.name.clone()),
            Place::Tag(key) => format!("#{key}"),
            Place::Explore => lang::common::explore().to_owned(),
            Place::Trash => lang::common::trash().to_owned(),
            Place::LinksTo(rel) => {
                let title = self.found.as_ref().and_then(|found| found.index.title(rel));
                lang::terminal::links_to(title.unwrap_or_default())
            }
        }
    }

    /// Goes to a place. The keyboard goes with `column`.
    fn go(&mut self, place: Place, column: Column) {
        self.let_go_of_info();
        self.column = column;
        (self.unchosen, self.empty_day) = (false, None);
        self.searched_from = None;
        self.home();
        self.let_go_of_selected();
        self.befores.clear();
        if place != self.place {
            self.checked = None;
        }
        if place == self.place && place != Place::Today && self.query.is_empty() {
            self.unchosen = self.shows_notes_as_board();
            return;
        }
        if place == Place::Todo && self.place != Place::Todo {
            self.just_ticked.clear();
            self.list_todos();
            self.row = 0;
            self.settle_row(true);
        }
        if self.query.is_empty()
            && let Some(hit) = self.hits.get(self.hit)
        {
            self.left.insert(self.place.clone(), hit.rel.clone());
        }
        self.query = Input::default();
        if let Place::Search(words) = &place {
            self.query.insert(&words.replace(['\n', '\r'], " "));
        }
        self.place = place;
        if self.place == Place::Trash {
            self.asks.push_back(Ask::ReadTrash);
        }
        self.searched_anew();
        // Back to the note that was read there. Today always begins at today.
        if self.place != Place::Today
            && let Some(rel) = self.left.get(&self.place)
            && let Some(at) = self.hits.iter().position(|hit| hit.rel == *rel)
        {
            self.hit = at;
        }
    }

    /// Goes to the row of the sidebar `by` rows down.
    fn move_side(&mut self, by: isize) {
        let places: Vec<Place> = self
            .side()
            .into_iter()
            .filter_map(|row| match row {
                Side::Place { place, .. } => Some(place),
                Side::Gap | Side::Heading(_) => None,
            })
            .collect();
        let at = places.iter().position(|place| *place == self.place);
        let to = at
            .map_or(0, |at| at.saturating_add_signed(by))
            .min(places.len().saturating_sub(1));
        if let Some(place) = places.get(to)
            && *place != self.place
        {
            self.go(place.clone(), Column::Sidebar);
        }
    }

    /// Whether the chosen place has others in it, and is open.
    fn branch(&self) -> Option<bool> {
        self.side().into_iter().find_map(|row| match row {
            Side::Place { place, open, .. } if place == self.place => open,
            _ => None,
        })
    }

    fn toggle_branch(&mut self) {
        if self.branch().is_some() && !self.open.remove(&self.place) {
            self.open.insert(self.place.clone());
        }
    }

    /// `←` in the sidebar: closes what is open, or goes to what this is in.
    fn close_branch(&mut self) {
        if self.branch() == Some(true) {
            self.open.remove(&self.place);
            return;
        }
        let above = match &self.place {
            Place::Folder(folder) | Place::Collection(folder) => folder
                .parent()
                .filter(|above| !above.as_os_str().is_empty())
                .map(|above| self.place_of_folder(above)),
            Place::Unsorted | Place::DeadLinks => Some(Place::Links),
            Place::Tag(key) => key
                .rsplit_once('/')
                .map(|(above, _)| Place::Tag(above.to_owned())),
            _ => None,
        };
        if let Some(above) = above {
            self.go(above, Column::Sidebar);
        }
    }

    pub fn open_todos(&self) -> (usize, usize) {
        App::to_do_in(&self.groups())
    }

    /// The same of those that the Todo page shows.
    pub fn open_in_scope(&self) -> (usize, usize) {
        App::to_do_in(&self.todos_in_scope())
    }

    fn to_do_in(groups: &[Group]) -> (usize, usize) {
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
            let ready = self.ready_made(rel);
            let index = &self.found.as_ref()?.index;
            let binned = binned_in(&self.trash, rel);
            let text = match binned {
                Some(binned) => binned.text.as_deref()?,
                None => index.text(rel).or(ready)?,
            };
            let in_trash = binned.is_some();
            // Where it was is what the pictures in it are found from.
            let at = binned.map_or(rel, |binned| &binned.entry.rel).to_owned();
            // The index is copied for them, so only for a note that may show another.
            let embeds = if embed::may_show(text) {
                Embeds::new(index.clone(), &at)
            } else {
                Embeds::default()
            };
            let shown = self.pictures.as_mut().filter(|_| self.show_pictures);
            let mut hung = shown.map(|pictures| pictures.hang(&at, self.scan));
            let pictures = hung.as_mut().map(|hung| hung as &mut dyn Gallery);
            let mut lines = render::render_with(text, &embeds, width, &self.look, pictures);
            // What is in the Trash is only read. Its links and boxes do nothing.
            if in_trash {
                lines.iter_mut().for_each(|line| line.marks.clear());
            } else if self.has(rel) {
                lines = self.with_folds(rel, text, lines);
            }
            let page = self.saved(rel).and_then(|saved| {
                let at = link::page_text_at(text)?;
                Some(PageText::of(text, &at, &lines, &saved.page.highlights))
            });
            if page.is_some() {
                marking::lead_to_passages(&mut lines, &link::highlights_at(text));
            }
            self.kept = Some(Kept {
                rel: rel.to_path_buf(),
                width,
                scan: self.scan,
                lines,
                page,
            });
        }
        self.kept.as_ref().map(|kept| kept.lines.as_slice())
    }

    // ----- What comes in ---------------------------------------------------------------------

    pub fn told(&mut self, told: Told) {
        match told {
            Told::Mapped { of, map, first } => self.mapped(of, *map, first),
            Told::Formatted { rel, pasted, words } => self.formatted(&rel, pasted, words),
            Told::Pictures {
                rel,
                near,
                saved,
                lost,
            } => self.pictures_saved(rel, near, saved, lost),
            Told::ImportRead { found, folder } => self.import_read(found, folder),
            Told::FileSaved(saved) => self.file_saved(saved),
            Told::Led(led) => self.led(led),
            // It is said once the page has been left.
            Told::KeptUnsaved => {}
            Told::Brought(brought) => self.brought(brought),
            Told::Recent(files) => self.recent = files,
            Told::ImportWritten(count) => self.import_written(count),
            Told::Imported(done) => self.imported(done),
            Told::SavedOutside {
                saving,
                to,
                outcome,
            } => self.saved_outside(*saving, to, outcome),
            Told::Scanned(found) if self.file.is_some() => self.file_read(found),
            Told::Scanned(found) => {
                let on = self.template_chosen();
                // The file learns the same: see `Notes::keep_own_templates`.
                self.settings.keep_own_templates(&found.library);
                self.found = Some(found);
                self.stay_on_template(on);
                self.scan += 1;
                if self.doing == Doing::Reading {
                    self.doing = Doing::Nothing;
                }
                self.list_todos();
                self.follow_tag();
                self.statuses_are_read();
                self.leave_what_has_gone();
                self.show_what_was_made();
                self.search();
                self.day_was_begun();
                self.read_while_writing();
                // Today's need not be there.
                let gone = self
                    .shown
                    .as_ref()
                    .is_some_and(|shown| !self.is_there(&shown.rel));
                if gone {
                    let read = self.column == Column::Note && self.editor.is_none();
                    if !self.back() && read {
                        self.column = Column::List;
                    }
                    if read {
                        self.say(
                            lang::terminal::that_note_is_no_longer_there().to_owned(),
                            true,
                        );
                    }
                }
                self.aim();
                if let Some(made) = self.made.take_if(|made| found_at(&self.found, made)) {
                    self.visit(made, None);
                }
                self.show_what_came();
                self.show_text_that_came();
                self.look_again();
                // Something was put back, or it changed in the app.
                if self.place == Place::Trash {
                    self.asks.push_back(Ask::ReadTrash);
                }
            }
            Told::FileTexts(texts) => {
                self.file_texts = texts;
                if !self.query.is_empty() {
                    self.search();
                    self.aim();
                }
            }
            Told::Picture(came) => {
                let pictures = self.pictures.as_mut();
                if pictures.is_some_and(|pictures| pictures.came(*came)) {
                    self.kept = None;
                }
            }
            Told::Did(Some(text)) => self.say(text, false),
            Told::Changed(changed) => self.changed(changed),
            Told::StatusSet { step, problems } => self.statuses_set(step, problems),
            Told::Kept { now, problem } => {
                self.keeping = self.keeping.saturating_sub(1);
                // While another is on its way to the file, what is here is newer.
                if let Some(now) = now.filter(|_| self.keeping == 0) {
                    self.settings_are(*now);
                }
                if let Some(problem) = problem {
                    self.say(problem, true);
                }
                self.look_again();
            }
            Told::Facts(facts) => self.facts_came(*facts),
            // The program opens again in it: see `run`.
            Told::UsesFolder => {}
            Told::Proposed { client, change } => self.proposed(client, change),
            Told::Connected { client, done } => self.connected(client, done),
            Told::Did(None) => {}
            Told::Filed { filed, found } => {
                self.filed(*filed);
                if let Some(found) = found {
                    self.told(Told::Scanned(found));
                }
            }
            Told::Pinned(pins) => self.pins_are(pins),
            Told::Folders(folders) => {
                self.folders = folders;
                self.lay_out_note_board();
            }
            Told::MadeFolder { rel, link: None } => self.made_folder = Some(rel),
            Told::MadeFolder {
                rel,
                link: Some(link),
            } => {
                let job = Job::Move {
                    notes: vec![link],
                    folder: rel,
                };
                let ask = self.file(Wanted::Job(job));
                self.asks.extend(ask);
            }
            Told::Trash(trash) => self.trash_read(trash),
            Told::Tagged {
                key,
                tagged,
                unread,
            } => self.tagged(&key, tagged, unread),
            Told::GoneThrough { key, ready } => self.gone_through(&key, *ready),
            Told::Mentions { note, found } => self.mentions_read(&note, found),
            Told::Made(rel) => self.was_made(rel),
            Told::MadeWith { rel, links } => {
                self.was_made(rel.clone());
                self.preview(rel, links);
            }
            Told::LinkChanged { from, to, into } => self.link_changed(&from, to, into),
            Told::Checks(checks) => self.checks_are(checks),
            Told::Saved { rel, .. } => {
                let saved = crate::notes::shown(&rel);
                self.say(lang::terminal::saved_asking_the_page_for_its(&saved), false);
            }
            Told::Opened { rel, contents } => self.opened(rel, contents),
            Told::Added { said, rel, links } => {
                let said = if std::mem::take(&mut self.lanes.unlisted) {
                    let note = crate::notes::shown(&rel);
                    lang::terminal::added_but_not_listed(note, self.todo_scope_name())
                } else {
                    said
                };
                self.say(said, false);
                self.preview(rel, links);
            }
            Told::Card { address, card } => self.card_made(&address, &card),
            Told::Image { rel, markdown } => self.image_added(&rel, &markdown),
            Told::NoImage(problem) => self.no_image(problem),
            Told::History {
                note,
                rows,
                problem,
            } => self.history_read(&note, rows, problem),
            Told::Counted { note, counts } => self.lines_counted(&note, counts),
            Told::Compared { against, shown } => {
                self.was_compared(&against, shown.map(|shown| *shown));
            }
            Told::TextPut { rel, before, after } => self.text_put(rel, before, after),
            Told::TextTurned { rel, before, after } => self.text_turned(&rel, &before, &after),
            Told::HistoryCleared => {
                self.history_cleared();
                self.look_again();
            }
            Told::Spelt(checked) => self.spelt(checked),
            Told::Learned => self.learned(),
            // A note that was named for an address is named for its card now.
            Told::Carded { from, to } => self.follow(&from, &to),
            Told::Stored(rel) => self.stored(rel),
            Told::NotStored(problem) => self.not_stored(&problem),
            Told::Failed(text) => {
                // It may be what was to open a note, or to read the folder after a save.
                self.opening = None;
                (self.unread, self.placing) = (false, false);
                // It may be about something else, while a job is still being done.
                if self.doing == Doing::Reading {
                    self.doing = Doing::Nothing;
                }
                self.say(text, true);
            }
        }
    }

    fn was_made(&mut self, rel: PathBuf) {
        let made = crate::notes::shown(&rel);
        self.say(lang::terminal::made_press_e_to_write_in(&made), false);
        self.made = Some(rel);
    }

    pub fn say(&mut self, text: String, trouble: bool) {
        // A problem is worded to follow the program's name, as a command says it.
        let mut letters = text.chars();
        let text: String = letters
            .next()
            .map(|first| first.to_uppercase().chain(letters).collect())
            .unwrap_or_default();
        let more = text.chars().count().saturating_sub(READ_IN_THAT);
        let more = READ_A_LETTER * u32::try_from(more).unwrap_or(0);
        self.said = Some(Said {
            text,
            trouble,
            until: Instant::now() + SAID_FOR + more,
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
        if self.info_is_due() {
            self.look_at_info();
            changed = true;
        }
        if today != self.today {
            // A page left on today goes on to the new day at midnight.
            let was = self.today_rel();
            let on_today = self.place == Place::Today
                && self.trail.is_empty()
                && self.hits.get(self.hit).is_some_and(|hit| hit.rel == was);
            self.today = today;
            self.list_todos();
            if on_today {
                self.hits.clear();
            }
            self.search();
            self.aim();
            changed = true;
        }
        changed
    }

    fn list_todos(&mut self) {
        let before = self.rows.get(self.row).cloned();
        let mut rows = Vec::new();
        let groups = self.todos_in_scope();
        // One that has just been ticked stays where it is until the page is left.
        let to_do = |group: &Group, item: &Item| {
            !item.done
                || self
                    .just_ticked
                    .iter()
                    .any(|(rel, text)| *rel == group.rel && *text == item.text)
        };
        // What has a day to be done by comes first, by how soon that is, as in the app, and
        // is not repeated under its note.
        for (when, places) in todo::dated(&groups, self.today, to_do) {
            if !rows.is_empty() {
                rows.push(Row::Gap);
            }
            rows.push(Row::Head {
                title: when.label().to_owned(),
                place: String::new(),
            });
            for (group, item) in places {
                let group = &groups[group];
                rows.push(Row::Item {
                    rel: group.rel.clone(),
                    item: group.items[item].clone(),
                });
                rows.push(Row::From(group.title.clone()));
            }
        }
        for group in &groups {
            let items: Vec<Item> = group
                .items
                .iter()
                .filter(|item| {
                    let to_do = to_do(group, item);
                    (self.show_done || to_do) && !(to_do && item.due.is_some())
                })
                .cloned()
                .collect();
            if items.is_empty() {
                continue;
            }
            if !rows.is_empty() {
                rows.push(Row::Gap);
            }
            rows.push(Row::Head {
                place: crate::print::place(group, self.today),
                title: group.title.clone(),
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

    /// A folder or a tag that is not there any more is not a place to be.
    fn leave_what_has_gone(&mut self) {
        let Some(found) = &self.found else {
            return;
        };
        let there = match &self.place {
            // The templates' own is not in the sidebar: Settings has what is in it.
            Place::Folder(folder) if template::is_template(&self.templates, folder) => false,
            Place::Folder(folder) => {
                folder == Path::new(INBOX_FOLDER) || is_folder(&found.library.folders, folder)
            }
            Place::Tag(key) => found.index.tags().iter().any(|tag| tag.key == *key),
            Place::Collection(folder) => found.library.collection_at(folder).is_some(),
            Place::LinksTo(rel) => found.index.text(rel).is_some(),
            Place::DeadLinks => self.dead_links() > 0,
            _ => true,
        };
        if !there {
            let is_links = self.place.links().is_some();
            let next = if is_links { Place::Links } else { Place::All };
            self.go(next, self.column);
        }
    }

    /// Lists what is in the place, or what is searched for.
    fn search(&mut self) {
        let chosen = self.hits.get(self.hit).map(|hit| hit.rel.clone());
        self.search_at(chosen);
    }

    /// The same, with the row of this note for the one that is chosen.
    fn search_at(&mut self, chosen: Option<PathBuf>) {
        self.kept_days = self.days_to_keep(chosen.as_deref());
        let Some(found) = &self.found else {
            return;
        };
        let typed = self.query.text();
        self.instead.clear();
        self.no_folder = None;
        if typed.trim().is_empty() {
            (self.hits, self.pinned) = self.pin_first(self.in_place(found));
            self.part();
            self.matched = self.hits.len();
        } else {
            let limits = Limits {
                today: Some(self.today),
                ..Limits::default()
            };
            let of = self.place.links();
            let mut results = if of.is_some() {
                found.index.search_links(&typed, limits)
            } else {
                found.index.search_with(&typed, limits, &self.file_texts)
            };
            if let Some(of) = of.filter(|of| *of != link::Place::All) {
                results.found.retain(|result| {
                    let saved = found.library.link_at(&result.rel);
                    saved.is_some_and(|saved| self.is_among(&of, saved))
                });
                results.notes = results.found.len();
            }
            self.matched = results.notes;
            self.no_folder = results.no_folder_label();
            self.instead = results.instead.into_iter().map(|(_, used)| used).collect();
            // Beside what was found, what the lists say of it.
            let known = |rel: &Path| match self.listed(rel) {
                Some(note) => Some(self.note_hit(note, Path::new(""), false)),
                None => self.saved(rel).map(|saved| self.link_hit(saved)),
            };
            let hits = results.found.into_iter().map(|result| {
                let known = known(&result.rel);
                let (under, when, dead) = known
                    .map(|hit| (hit.under, hit.when, hit.dead))
                    .unwrap_or_default();
                Hit {
                    under,
                    when,
                    dead,
                    ..Hit::of(result)
                }
            });
            self.hits = hits.collect();
        }
        self.tidy_selected();
        let at = |rel: &Path| self.hits.iter().position(|hit| hit.rel == rel);
        self.hit = match chosen {
            // With the one that was chosen gone, it is the one that has its place.
            Some(rel) => {
                let last = self.hits.len().saturating_sub(1);
                at(&rel).unwrap_or(self.hit.min(last))
            }
            // The daily notes begin at today, which one written ahead is above.
            None => at(&self.today_rel())
                .filter(|_| self.place == Place::Today)
                .unwrap_or(0),
        };
        self.lay_out_note_board();
    }

    /// Which notes are pinned now. The list is put in order again.
    pub fn pins_are(&mut self, pins: Pins) {
        if self.pins != pins {
            self.pins = pins;
            self.search();
            if self.editor.is_none() {
                self.aim();
            }
        }
    }

    /// Puts the pinned notes first, as the app does in a list of notes.
    fn pin_first(&self, hits: Vec<Hit>) -> (Vec<Hit>, usize) {
        match self.place {
            Place::Today | Place::All | Place::Folder(_) | Place::Tag(_) => {
                self.pins
                    .pinned_first(&self.root, hits, |hit| hit.rel.as_path())
            }
            _ => (hits, 0),
        }
    }

    /// Names the groups of the list, as the app does: the daily notes by month, and notes by
    /// when they were last changed. Links are one list, and in a tag come after its notes.
    fn part(&mut self) {
        let (order, days) = (self.order(), self.lists_days());
        // Without dates to part them by, the notes have a name only to part them from the
        // pinned ones and from the links.
        let others = self.pinned > 0 || self.hits.iter().any(|hit| self.saved(&hit.rel).is_some());
        let mut last = None;
        for at in 0..self.hits.len() {
            let rel = &self.hits[at].rel;
            let group = match self.place {
                _ if at < self.pinned => Some(lang::terminal::pinned().to_owned()),
                _ if days => {
                    let month = self.day_of(rel).map(dates::month_label);
                    Some(month.unwrap_or_else(|| lang::terminal::other_notes().to_owned()))
                }
                Place::All | Place::Folder(_) | Place::Tag(_) => match self.listed(rel) {
                    Some(note) if order.is_by_date() => dates::local(order.date_of(note))
                        .map(|when| dates::group_label(when.date, self.today)),
                    Some(_) => others.then(|| lang::common::notes_label().to_owned()),
                    None => Some(lang::common::links_label().to_owned()),
                },
                _ => None,
            };
            if group != last {
                self.hits[at].group.clone_from(&group);
            }
            last = group;
        }
    }

    /// A row for a note, in a list of `folder`. `parted` is as for [`briefly`].
    fn note_hit(&self, note: &Note, folder: &Path, parted: bool) -> Hit {
        // Where it is, unless it is in the very folder the list is of.
        let place = note.rel.parent().filter(|place| *place != folder);
        let place = place.map(crate::notes::shown).unwrap_or_default();
        let said = under_title(note);
        let under = match (place.is_empty(), said.is_empty()) {
            (false, false) => format!("{place} · {said}"),
            (false, true) => place,
            (true, _) => said.to_owned(),
        };
        let when = dates::local(self.order().date_of(note));
        Hit {
            when: when
                .map(|when| briefly(when, self.today, parted))
                .unwrap_or_default(),
            ..Hit::plain(&note.rel, &note.title, under)
        }
    }

    fn link_hit(&self, saved: &SavedLink) -> Hit {
        let page = &saved.page;
        let under = match (page.detail.is_empty(), page.about.is_empty()) {
            (false, false) => format!("{} · {}", page.detail, page.about),
            (false, true) => page.detail.clone(),
            (true, _) => page.about.clone(),
        };
        let day = saved.when().map(|when| briefly(when, self.today, false));
        let dead = self.dead(saved).is_some();
        Hit {
            when: if dead {
                lang::links::dead_link().to_owned()
            } else {
                day.unwrap_or_default()
            },
            dead,
            ..Hit::plain(&saved.rel, &page.title, under)
        }
    }

    /// The rows of the daily notes' folder, whose `notes` come in their order: the days, and
    /// then what is in it that is for no day. Today is one of the days even when nothing is
    /// written in it yet.
    fn days(&self, notes: &[&Note]) -> Vec<Hit> {
        let day_hit = |rel: &Path, day: Date, under: &str| {
            // The title has the day. These two are what is worth saying again.
            let near = [self.today, dates::add_days(self.today, -1)].contains(&day);
            let when = near.then(|| dates::relative_day(day, self.today));
            Hit {
                when: when.unwrap_or_default(),
                ..Hit::plain(rel, &dates::long_date(day), under.to_owned())
            }
        };
        let day_of = |note: &Note| self.day_of(&note.rel);
        let hit = |note: &&Note| match day_of(note) {
            Some(day) => day_hit(&note.rel, day, under_title(note)),
            None => self.note_hit(note, Path::new(&self.daily), false),
        };
        let mut hits: Vec<Hit> = notes.iter().map(hit).collect();
        if !notes.iter().any(|note| day_of(note) == Some(self.today)) {
            let oldest_first = self.order().is_reversed();
            let is_after = |day: Date| {
                if oldest_first {
                    day > self.today
                } else {
                    day < self.today
                }
            };
            let at = notes
                .iter()
                .position(|note| day_of(note).is_none_or(is_after));
            let today = day_hit(&self.today_rel(), self.today, NOTHING_WRITTEN);
            hits.insert(at.unwrap_or(hits.len()), today);
        }
        hits
    }

    /// The notes or the links of the place, with nothing searched for.
    fn in_place(&self, found: &Found) -> Vec<Hit> {
        let folder = match &self.place {
            Place::Folder(folder) => folder.as_path(),
            _ => Path::new(""),
        };
        let hit = Hit::plain;
        let order = self.order();
        let note = |note: &Note| self.note_hit(note, folder, order.is_by_date());
        let library = &found.library;
        let in_order = |holds: &dyn Fn(&Note) -> bool| {
            let mut notes: Vec<&Note> = library.notes.iter().filter(|note| holds(note)).collect();
            order.arrange(&mut notes, |note| *note);
            notes
        };
        if self.lists_days() {
            return self.days(&in_order(&|note| {
                note.rel.starts_with(&self.daily) && !self.leaves_out(note)
            }));
        }
        match &self.place {
            Place::Links | Place::Unsorted | Place::Collection(_) | Place::DeadLinks => {
                let of = self.place.links().unwrap_or_default();
                let (links, top) = (&library.links, Path::new(&self.links));
                let order = self.settings.links_order();
                let listed = link::listed(links, top, &of, order, "", |_| false);
                let links = listed.into_iter().filter_map(|at| links.get(at));
                let links = links.filter(|saved| self.is_among(&of, saved));
                links.map(|saved| self.link_hit(saved)).collect()
            }
            Place::Tag(key) => {
                let (tagged, pages) = (found.index.tagged(key), found.index.links_tagged(key));
                let notes = in_order(&|note| tagged.contains(&note.rel)).into_iter();
                let links = library.links.iter();
                let link = |saved: &SavedLink| self.link_hit(saved);
                notes
                    .map(note)
                    .chain(links.filter(|saved| pages.contains(&saved.rel)).map(link))
                    .collect()
            }
            Place::Folder(folder) => {
                let notes = in_order(&|note| note.rel.starts_with(folder));
                notes.into_iter().map(note).collect()
            }
            Place::LinksTo(rel) => {
                let mut hits: Vec<Hit> = Vec::new();
                for link in found.index.backlinks(rel) {
                    // The first of the links in a note stands for them.
                    if hits.last().is_some_and(|last| last.rel == link.from) {
                        continue;
                    }
                    let text = found.index.text(&link.from).unwrap_or_default();
                    let at = line_start(text, link.line);
                    hits.push(Hit {
                        line: Some(FoundLine {
                            number: link.line,
                            at: at..at,
                            column: 0..0,
                            text: link.text,
                            ranges: Vec::new(),
                        }),
                        ..hit(&link.from, &link.title, String::new())
                    });
                }
                hits
            }
            Place::All => {
                let notes = in_order(&|note| self.in_all_notes(note));
                notes.into_iter().map(note).collect()
            }
            Place::Today | Place::Todo | Place::Search(_) => {
                library.notes.iter().map(note).collect()
            }
            Place::Trash => self.trash_hits(),
            // It has a page of its own.
            Place::Explore => Vec::new(),
        }
    }

    // ----- Keys ------------------------------------------------------------------------------

    pub fn paste(&mut self, text: &str) {
        if self.import_box().is_some() {
            return self.import_paste(text);
        }
        if self.tag_sheet.is_some() {
            return self.tag_sheet_paste(text);
        }
        if self.mentions.is_some() {
            return;
        }
        if self.panes.is_some() && self.picker.is_none() {
            return self.panes_paste(text);
        }
        if self.form.is_some() && self.picker.is_none() {
            return self.form_paste(text);
        }
        if self.board_has_keys() {
            // A path that is typed at the foot is over it.
            if let Some((_, input)) = &mut self.typing {
                input.insert(text);
            }
            return;
        }
        if self.picker.is_none() && self.finding.is_some() {
            return self.finding_paste(text);
        }
        if self.picker.is_none() && self.writing_paste(text) {
            return;
        }
        if self.picker.is_some() {
            self.picker_paste(text);
        } else if let Some((_, input)) = &mut self.typing {
            input.insert(text);
        } else if self.searching {
            self.query.insert(&text.replace(['\n', '\r'], " "));
            self.searched_anew();
        } else {
            self.dropped(text);
        }
    }

    fn begin_search(&mut self) {
        // Links have a search of their own. Anywhere else it is of every note.
        if self.place.links().is_none() {
            let from = self.searched_from.take().unwrap_or(self.place.clone());
            self.go(Place::All, Column::List);
            self.searched_from = Some(from);
        }
        self.column = Column::List;
        self.searching = true;
    }

    /// Puts a search away and goes back to where it was begun, as the app does.
    fn end_search(&mut self) {
        self.searching = false;
        match (self.searched_from.take(), &self.place) {
            (Some(from), _) => self.go(from, Column::List),
            (None, place) if place.links().is_some() => self.go(place.clone(), Column::List),
            (None, _) => self.go(Place::All, Column::List),
        }
    }

    fn searched_anew(&mut self) {
        // The best match is the first, so the choice goes back to the top. A place that is
        // shown as a board begins with that, and none of its notes.
        self.unchosen = self.shows_notes_as_board();
        self.let_go_of_selected();
        self.hits.clear();
        self.hits_top = 0;
        self.search();
        self.aim();
    }

    pub fn key(&mut self, key: KeyEvent) -> Option<Ask> {
        let ask = self.act_on(key);
        self.aim();
        ask
    }

    fn help_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Down | KeyCode::Char('j') => self.help_top += 1,
            KeyCode::Up | KeyCode::Char('k') => {
                self.help_top = self.help_top.saturating_sub(1);
            }
            _ => self.help = false,
        }
    }

    fn act_on(&mut self, key: KeyEvent) -> Option<Ask> {
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        // It can be over Settings, which has a button for it.
        if self.import_box().is_some() && !self.help {
            return self.import_key(key);
        }
        if self.panes.is_some() && self.picker.is_none() && !self.help {
            return self.panes_key(key);
        }
        // What is under the page of a diagram is the text of its note, which has no part in it.
        if self.help && self.board.is_some() {
            self.help_key(key);
            return None;
        }
        if self.board_has_keys() {
            return if self.form.is_some() && !(control && key.code == KeyCode::Char('c')) {
                self.form_key(key)
            } else if self.form.take().is_some() {
                None
            } else if self.typing.is_some() {
                self.typing_key(key)
            } else {
                self.board_key(key)
            };
        }
        // A box that is up over a note that is written in is for that, and has the keys.
        if self.picker.is_none() {
            if self.finding.is_some() {
                return self.finding_key(key);
            }
            if control && key.code == KeyCode::Char('f') && self.editor.is_some() {
                return self.run(Command::Find);
            }
            if let Some(done) = self.beside_key(key) {
                return done;
            }
            let is_free = !self.help && self.typing.is_none() && self.form.is_none();
            if is_free && let Some(done) = self.marking_key(key) {
                return done;
            }
            if self.writing_key(key) {
                return self.wished.take();
            }
        }
        (self.side_loose, self.list_loose) = (false, false);
        if key.code != KeyCode::Enter {
            self.offered = None;
        }
        if control && key.code == KeyCode::Char('c') {
            // The first puts away what is being typed, so that a slip loses only that.
            if self.typing.take().is_some()
                || self.picker.take().is_some()
                || self.tag_sheet.take().is_some()
                || self.mentions.take().is_some()
                || self.form.take().is_some()
            {
                return None;
            }
            return Some(Ask::Quit);
        }
        if self.help {
            self.help_key(key);
            return None;
        }
        if self.picker.is_some() {
            return self.picker_key(key);
        }
        if self.tag_sheet.is_some() {
            return self.tag_sheet_key(key);
        }
        if self.mentions.is_some() {
            return self.mentions_key(key);
        }
        if self.form.is_some() {
            return self.form_key(key);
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
                KeyCode::Char('z') => return self.run(Command::Undo),
                KeyCode::Char('y') => return self.run(Command::Redo),
                KeyCode::Char('a') => return self.run(Command::SelectAll),
                KeyCode::Char('s') => return self.run(Command::KeepSearch),
                KeyCode::Char('f') => return self.run(Command::Find),
                _ => {}
            }
            return None;
        }
        if let Some(done) = self.lanes_key(key) {
            return done;
        }
        if let Some(done) = self.note_board_key(key) {
            return done;
        }
        if let Some(done) = self.calendar_key(key) {
            return done;
        }
        if let Some(done) = self.explore_key(key) {
            return done;
        }
        if let KeyCode::Char(letter) = key.code
            && let Some(command) = Command::of_key(letter)
        {
            return self.run(command);
        }
        let more = self.column == Column::List && key.modifiers.contains(KeyModifiers::SHIFT);
        match key.code {
            // In a note they go through its links and boxes first, as in a browser.
            KeyCode::Tab if self.column == Column::Note && self.next_mark(true) => {}
            KeyCode::BackTab if self.column == Column::Note && self.next_mark(false) => {}
            // Note info is after the note, as if it were a column of its own.
            KeyCode::Tab if self.column == Column::Note && self.info_is_there() => {
                self.show_info(None);
            }
            KeyCode::Tab => self.turn(1),
            KeyCode::BackTab => self.turn(2),
            KeyCode::Up if more => self.select_by(-1),
            KeyCode::Down if more => self.select_by(1),
            KeyCode::Up | KeyCode::Char('k') => self.move_by(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_by(1),
            KeyCode::PageUp => self.move_by(-self.whole()),
            KeyCode::PageDown => self.move_by(self.whole()),
            KeyCode::Home | KeyCode::Char('g') => self.move_by(isize::MIN / 2),
            KeyCode::End | KeyCode::Char('G') => self.move_by(isize::MAX / 2),
            _ => return self.column_key(key.code),
        }
        None
    }

    /// What a key does in note info or in the comparison, while one of them has the keyboard.
    /// `None` for a key that is for the page.
    fn beside_key(&mut self, key: KeyEvent) -> Option<Option<Ask>> {
        let boxed = self.help || self.typing.is_some() || self.searching;
        if boxed || self.tag_sheet.is_some() || self.mentions.is_some() || self.form.is_some() {
            return None;
        }
        if self.info_has_keys() {
            return self.info_key(key);
        }
        if self.comparing() && self.column == Column::Note {
            let done = self.comparison_key(key);
            // The note that is written in is under it, and nothing is changed there unseen.
            let is_way_out = key.modifiers.contains(KeyModifiers::CONTROL)
                && matches!(key.code, KeyCode::Char('c' | 's'));
            return done.or((!is_way_out && self.editor.is_some()).then_some(None));
        }
        None
    }

    /// The keys that do something else in each column.
    fn column_key(&mut self, code: KeyCode) -> Option<Ask> {
        use KeyCode::{Backspace, Char, Enter, Esc, Left, Right};
        if self.file.is_some() && matches!(code, Esc | Backspace) {
            return self.run(Command::CloseFile);
        }
        match (self.column, code) {
            (Column::Sidebar, Right | Char('l')) if self.branch() == Some(false) => {
                self.toggle_branch();
            }
            (Column::Sidebar, Char(' ')) => self.toggle_branch(),
            (Column::Sidebar, Left | Char('h')) => self.close_branch(),
            (Column::Sidebar, Right | Char('l') | Enter) => self.column = Column::List,

            // The calendar is beside the days while none of them is chosen.
            (Column::List, Right | Char('l')) if self.calendar_kind().is_some() => {
                self.column = Column::Note;
            }
            // With nothing chosen, the first of these chooses what was.
            (Column::List, Char(' ' | 'x' | 'l') | Right | Enter) if self.unchosen => {
                self.unchosen = false;
            }
            (Column::List, Char(' ' | 'x')) if self.place == Place::Todo => {
                return self.tick_chosen();
            }
            (Column::List, Char('c')) if self.place == Place::Todo => self.toggle_done(),
            (Column::List, Char('c')) => {
                let empty = self.empty_days().map(|on| Setting::ShowEmptyDays(!on));
                let days = || {
                    self.days_in_all_notes()
                        .map(|on| Setting::DaysInAllNotes(!on))
                };
                let setting = empty.or_else(days)?;
                return self.set(setting);
            }
            // Reads on in the note beside the list.
            (Column::List, Char(' ')) => self.scroll_note(self.whole_note()),
            (Column::List, Right | Char('l') | Enter) if self.shown.is_some() => {
                self.column = Column::Note;
            }
            (Column::List, Char('x')) => self.toggle_selected(self.hit),
            (Column::List, Char('J')) => self.select_by(1),
            (Column::List, Char('K')) => self.select_by(-1),
            (Column::List, Esc) if self.has_selected() => self.let_go_of_selected(),
            (Column::List, Esc) if !self.query.is_empty() => self.end_search(),
            (Column::List, Esc) if matches!(self.place, Place::LinksTo(_)) => {
                self.leave_links_here();
            }
            (Column::List, Esc) => self.choose_nothing(),
            (Column::List, Backspace) if !self.unchosen => match self.place {
                // On the Todo page it is a todo that is chosen, and not its note.
                Place::Todo => {}
                Place::Trash => return self.run(Command::DeleteNow),
                _ => return self.run(Command::MoveToTrash),
            },
            (Column::List, Left | Char('h')) => self.column = Column::Sidebar,

            (Column::Note, Esc | Backspace) => {
                if !self.back() && !self.back_to_days() && !self.back_to_note_board() {
                    self.column = Column::List;
                }
            }
            (Column::Note, Left | Char('h')) => self.column = Column::List,
            (Column::Note, Right | Char('l')) if self.info_is_there() => {
                self.show_info(None);
            }
            (Column::Note, Enter) if self.empty_day.is_some() => return self.write(),
            (Column::Note, Enter) => {
                let goes = self.chosen_mark()?.goes.clone();
                return self.act(&goes);
            }
            (Column::Note, Char(' ' | 'x')) if self.is_on_box_or_heading() => {
                let goes = self.chosen_mark()?.goes.clone();
                return self.act(&goes);
            }
            (Column::Note, Char(' ')) => self.scroll_note(self.whole_note()),
            _ => {}
        }
        None
    }

    /// Lets go of what is chosen in the list. The note goes from the third column, and what
    /// was chosen is where the next key begins.
    /// Under Today the calendar of the days is there then.
    pub(super) fn choose_nothing(&mut self) {
        self.home();
        if self.place == Place::Today && !self.unchosen {
            self.lay_out_days();
        }
        (self.unchosen, self.empty_day) = (true, None);
    }

    /// Goes to the next search kept in the app, and after the last to every note.
    fn next_kept_search(&mut self) {
        let searches = &self.settings.searches;
        if searches.is_empty() {
            self.say(
                lang::terminal::no_searches_are_kept_keep_one().to_owned(),
                false,
            );
            return;
        }
        let at = searches
            .iter()
            .position(|search| self.place == Place::Search(search.words.clone()));
        let next = searches.get(at.map_or(0, |at| at + 1));
        let place = next.map_or(Place::All, |search| Place::Search(search.words.clone()));
        self.go(place, Column::List);
    }

    /// What the line typed at the foot makes.
    pub fn typing_label(&self, to: &To) -> String {
        match to {
            To::Entry => lang::capture::add_to_today().to_owned(),
            To::Todo => lang::terminal::todo_for_today().to_owned(),
            To::Note => self.new_note_label(&self.folder_for_line()),
            To::Template => lang::terminal::new_template().to_owned(),
            To::Link => self.collection_for_line().map_or_else(
                || lang::terminal::save_a_page_in_links().to_owned(),
                |folder| {
                    let name = folder.file_name().unwrap_or_default().to_string_lossy();
                    lang::terminal::save_a_page_in(name)
                },
            ),
            To::Folder { .. } => self.new_folder_label(),
            To::Name => lang::common::rename().to_owned(),
            To::Search { .. } => lang::search::name_of_the_search().to_owned(),
            To::File(saving) => saving.label().to_owned(),
            To::Path => lang::common::open().to_owned(),
            To::Column => lang::board::name_of_the_column().to_owned(),
        }
    }

    fn typing_key(&mut self, key: KeyEvent) -> Option<Ask> {
        let (to, input) = self.typing.as_mut()?;
        match key.code {
            KeyCode::Esc => self.typing = None,
            KeyCode::Tab => *to = to.clone().next(),
            KeyCode::Enter => {
                let (to, input) = self.typing.take()?;
                let text = input.text();
                if let To::Search { words } = to {
                    return self.keep_search(text, words);
                }
                // A todo that was begun on a day of the calendar has its day already.
                let is_todo = to == To::Todo;
                self.lanes.unlisted = is_todo && self.hides_a_new_todo(&text);
                if text.trim().is_empty() || is_todo && todo::bare(&text).trim().is_empty() {
                    return None;
                }
                return Some(match to {
                    To::Name => return self.named(&text),
                    To::File(saving) => return self.save_at(*saving, &text),
                    To::Path => return App::file_at(&text),
                    To::Column => return self.add_column(&text),
                    To::Note => Ask::AddNote {
                        folder: self.folder_for_line(),
                        text,
                    },
                    To::Link => Ask::SavePage {
                        folder: self.collection_for_line(),
                        text,
                    },
                    To::Folder { link } => Ask::NewFolder {
                        parent: self.line_in.clone().unwrap_or_default(),
                        name: text,
                        link,
                    },
                    to => Ask::Add(to, text),
                });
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
                self.end_search();
            }
            KeyCode::Enter | KeyCode::Tab => self.searching = false,
            KeyCode::Down => self.move_by(1),
            KeyCode::Up => self.move_by(-1),
            KeyCode::Char('s') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                if let Some(words) = self.words_to_keep() {
                    self.begin_keeping(words);
                }
            }
            _ => {
                let before = self.query.text();
                self.query.key(key);
                if self.query.text() != before {
                    if self.place.links().is_none() {
                        self.place = Place::All;
                    }
                    self.searched_anew();
                }
            }
        }
    }

    fn whole_note(&self) -> isize {
        isize::try_from(self.note_height.saturating_sub(2).max(1)).unwrap_or(1)
    }

    /// How far the keys that turn a page go.
    fn whole(&self) -> isize {
        let rows = match self.column {
            Column::Note => return self.whole_note(),
            Column::List if self.place != Place::Todo => self.list_height / 2,
            Column::List | Column::Sidebar => self.list_height,
        };
        isize::try_from(rows.saturating_sub(2).max(1)).unwrap_or(1)
    }

    fn half(&self) -> isize {
        (self.whole() / 2).max(1)
    }

    /// The keyboard goes on from a column that has just been hidden.
    fn leave_hidden(&mut self) {
        if self.column == Column::Sidebar && !self.sidebar {
            self.column = Column::List;
        }
        if self.column == Column::List && !self.list && self.shown.is_some() {
            self.column = Column::Note;
        }
    }

    /// Goes round the columns.
    fn turn(&mut self, by: usize) {
        let columns: &[Column] = if self.is_whole_page() {
            &[Column::Sidebar, Column::Note]
        } else {
            &[Column::Sidebar, Column::List, Column::Note]
        };
        let at = columns.iter().position(|&column| column == self.column);
        let by = if by == 1 { 1 } else { columns.len() - 1 };
        self.column = columns[(at.unwrap_or(0) + by) % columns.len()];
    }

    fn scroll_note(&mut self, by: isize) {
        // Kept to the note when it is drawn, which is when its length is known.
        if let Some(shown) = &mut self.shown {
            shown.scroll = shown.scroll.saturating_add_signed(by);
        }
    }

    fn move_by(&mut self, by: isize) {
        match self.column {
            Column::Sidebar => self.move_side(by),
            Column::Note => self.scroll_note(by),
            Column::List if self.unchosen => (self.unchosen, self.empty_day) = (false, None),
            Column::List if self.place == Place::Todo => {
                self.row = self
                    .row
                    .saturating_add_signed(by)
                    .min(self.rows.len().saturating_sub(1));
                self.settle_row(by > 0);
            }
            Column::List => {
                self.hit = self
                    .hit
                    .saturating_add_signed(by)
                    .min(self.hits.len().saturating_sub(1));
            }
        }
    }

    fn tick_chosen(&mut self) -> Option<Ask> {
        match self.todo_view() {
            Some(TodoView::Calendar) => return self.tick_on_calendar(),
            Some(TodoView::Board) => return self.tick_on_board(),
            _ => {}
        }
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
        self.changing(Ask::Tick {
            rel,
            item: listed,
            done,
        })
    }

    /// Opens a note in the app, or a saved page in the browser.
    fn open_elsewhere(&mut self, rel: &Path) -> Option<Ask> {
        if let Some(file) = &self.file {
            return Some(Ask::OpenInApp(file.path.clone()));
        }
        if self.binned(rel).is_some() {
            self.say(lang::terminal::that_is_in_the_trash().to_owned(), false);
            return None;
        }
        if let Some(saved) = self.saved(rel) {
            // It is read from a file, so it is looked at again: only the web is opened.
            return match link::address(&saved.page.address) {
                Ok(address) => Some(Ask::Open(address)),
                Err(problem) => {
                    self.say(problem.to_string(), true);
                    None
                }
            };
        }
        // The app has no address for a template that has no file.
        if self.ready_made(rel).is_some() {
            self.a_note(Some(rel.to_path_buf()));
            return None;
        }
        Some(Ask::Open(if self.has(rel) {
            address::of_note(rel)
        } else {
            format!("{}://today", address::SCHEME)
        }))
    }
}

/// What has this id in the Trash. The id is what stands for its path here.
fn binned_in<'a>(trash: &'a [Binned], id: &Path) -> Option<&'a Binned> {
    trash
        .iter()
        .find(|binned| Path::new(&binned.entry.id) == id)
}

fn found_at(found: &Option<Box<Found>>, rel: &Path) -> bool {
    let library = found.as_ref().map(|found| &found.library);
    library.is_some_and(|library| library.note_at(rel).is_some())
}

fn is_folder(folders: &[Folder], rel: &Path) -> bool {
    folders
        .iter()
        .any(|folder| folder.rel == rel || is_folder(&folder.children, rel))
}

/// Where line `number`, counted from 1, begins in `text`.
fn line_start(text: &str, number: usize) -> usize {
    text.split_inclusive('\n')
        .take(number.saturating_sub(1))
        .map(str::len)
        .sum()
}

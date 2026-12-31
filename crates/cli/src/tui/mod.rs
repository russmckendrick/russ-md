//! The version of the app that runs in a terminal (the plan, section 3.30).
//!
//! [`app::App`] is the state, and changes with keys and with what [`work`] tells it;
//! [`draw`] draws it. Reading and writing notes is done on a thread of its own, one thing
//! after another, so that the page never waits for the disk and two writes never cross.

mod app;
mod backdrop;
mod clipboard;
mod draw;
mod editor;
mod input;
mod pictures;
#[cfg(test)]
mod tests;

use russmd_core::lang;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{
    self, DisableBracketedPaste, DisableFocusChange, DisableMouseCapture, EnableBracketedPaste,
    EnableFocusChange, EnableMouseCapture, Event, KeyEventKind,
};
use ratatui::crossterm::execute;
use russmd_core::article::Why;
use russmd_core::clip::{self, Clip, Link};
use russmd_core::explore::Map;
use russmd_core::fetch::Fetched;
use russmd_core::file_text::Texts;
use russmd_core::filing::stem_of;
use russmd_core::folders::Folders;
use russmd_core::folds::Folds;
use russmd_core::history::By;
use russmd_core::importing::{Choices, Found as Importable, Kind as ImportKind};
use russmd_core::index::Index;
use russmd_core::mentions;
use russmd_core::outside::Opened;
use russmd_core::pins::Pins;
use russmd_core::reach::{self, Checks};
use russmd_core::recent::Recent;
use russmd_core::retagging;
use russmd_core::settings::{self, Settings};
#[cfg(target_os = "macos")]
use russmd_core::speller;
use russmd_core::watch::{self, FolderWatcher};

use self::app::{App, Ask, Card, Errand, Outcome, Pane, Saving, To, Told};
use self::pictures::Pictures;
pub use self::pictures::row_of;
use crate::args::Places;
use crate::commands::{open_file_in_app, open_in_app, show_in_finder};
use crate::look::Look;
use crate::notes::{Found, Led, Notes, shown};

/// How long the loop waits for a key before it looks at anything else.
const WAIT: Duration = Duration::from_millis(60);
/// How long the folder has to be quiet before it is read again. A save is several events.
const SETTLE: Duration = Duration::from_millis(150);

/// How often the settings are looked at for another theme, and what the app has read of the
/// files in the notes for more of it.
const LOOK_EVERY: Duration = Duration::from_secs(1);

/// How long a page that was saved is waited for when the program ends.
const LAST_WAIT: Duration = Duration::from_secs(3);

/// What a page that was saved said it is, if it did.
struct Answer {
    rel: PathBuf,
    clip: Option<Clip>,
    /// It had been asked before.
    again: bool,
}

/// What a page has said, and what that is for.
enum Came {
    /// A page in Links.
    Saved(Answer),
    /// The text of a saved page, or why there is none.
    Text(Result<String, Why>),
    /// Whether a saved page is still there, and that every one has been asked.
    Checked(String, reach::Answer),
    CheckEnded,
    /// The card of an address in a note.
    Card(PathBuf, Link, Option<Clip>),
    /// An image that a note asked for by its address, or why there is none.
    Image {
        rel: PathBuf,
        address: String,
        fetched: Result<Box<Fetched>, String>,
    },
}

/// Something for the thread that reads and writes.
enum Job {
    /// The folder has changed.
    Scan,
    Do(Ask),
    /// A saved page has answered.
    Fill(Answer),
    /// Bring in what was read from an export.
    Import(Box<Importable>, Choices),
}

/// How it ended.
enum Ended {
    Quit,
    /// Another notes folder was chosen, and it is to open again in that.
    Elsewhere,
    /// The page of a file was left, to do this with the notes.
    Back(Option<Errand>),
}

pub fn run(mut places: Places) -> Result<(), String> {
    let mut pane = None;
    loop {
        match run_in(Notes::open(places.clone())?, pane)? {
            Ended::Quit | Ended::Back(_) => return Ok(()),
            // Choosing a folder is a decision for this run too, and is made in Settings,
            // which is still open.
            Ended::Elsewhere => (places.notes, pane) = (None, Some(Pane::NotesFolder)),
        }
    }
}

fn run_in(notes: Notes, pane: Option<Pane>) -> Result<Ended, String> {
    let mut page = Page::open(Arc::new(notes));
    let _ = page.jobs.send(Job::Do(Ask::ReadTrash));
    if let Some(ask) = pane.and_then(|pane| page.app.open_settings(pane)) {
        let _ = page.jobs.send(Job::Do(ask));
    }
    {
        let (notes, tell) = (page.notes.clone(), page.tell.clone());
        // Not waited for at the end, as with the pictures: it only reads.
        std::thread::spawn(move || follow_file_texts(&notes, &tell));
    }
    let mut terminal = start(page.app.mouse_on).map_err(|problem| terminal_problem(&problem))?;
    let ended = main_loop(&mut page, &mut terminal);
    stop(&mut page.app);
    let parting = page.app.parting.take();
    let trouble = page.close();
    let ended = ended.map_err(|problem| terminal_problem(&problem))?;
    trouble?;
    // What became of a file that was open over the notes.
    parting.map_or(Ok(ended), Err)
}

/// A page, with what reads and writes for it: that of the notes, or over it one of a file
/// from outside them.
struct Page {
    app: App,
    notes: Arc<Notes>,
    jobs: Sender<Job>,
    wants: Sender<pictures::Want>,
    tell: Sender<Told>,
    told: Receiver<Told>,
    pages: Pages,
    worker: JoinHandle<()>,
    _watcher: Option<FolderWatcher>,
}

impl Page {
    fn open(notes: Arc<Notes>) -> Page {
        let settings = notes.settings();
        let look = Look::of_settings(&settings, &notes.data_dir);
        let look_has_colour = look.tokens.is_some();
        let mut app = App::new(look, Settings::clone(&settings), notes.clock.today());
        app.root.clone_from(&notes.root);
        app.folders = notes.folders();
        app.pins = notes.pins();
        app.folds_are(notes.folds());
        app.checks_are(notes.checks());
        app.recent = notes.recent_files();
        #[cfg(target_os = "macos")]
        {
            app.guesses = speller::guesses;
            app.replacements = speller::replacements;
        }
        app.clock = notes.clock;
        app.has_clipboard = clipboard::is_here();
        app.backdrop.still = backdrop::reduce_motion();
        let (jobs, todo) = mpsc::channel();
        let (tell, told) = mpsc::channel();
        // Without a watcher the notes are still read when something is written from here.
        let changed = jobs.clone();
        let on_change = move || {
            let _ = changed.send(Job::Scan);
        };
        let watcher = match notes.one_file() {
            Some(rel) => watch::watch_file(&notes.root.join(rel), on_change),
            None => watch::watch(&notes.root, on_change),
        };
        if watcher.is_err() {
            app.say(
                lang::terminal::changes_made_elsewhere_will_not_show().to_owned(),
                true,
            );
        }
        let _ = jobs.send(Job::Scan);
        let worker = {
            let (notes, tell) = (notes.clone(), tell.clone());
            std::thread::spawn(move || work(&notes, &todo, &tell))
        };
        let (wants, wanted) = mpsc::channel();
        if look_has_colour && pictures::can_draw() {
            app.pictures = Some(Pictures::new(app.look.tokens.clone()));
            let (root, tell) = (notes.root.clone(), tell.clone());
            // Not waited for at the end: it only reads.
            std::thread::spawn(move || pictures::draw_all(&root, &wanted, &tell));
        }
        Page {
            app,
            jobs,
            wants,
            tell,
            told,
            pages: Pages::new(settings.links_keep_text),
            worker,
            _watcher: watcher.ok(),
            notes,
        }
    }

    /// Writes what is still to be written, and waits for it. Gives back what went wrong after
    /// the page was last drawn, which nobody saw.
    fn close(mut self) -> Result<(), String> {
        // As when the terminal has gone from under a note that was being written in.
        for ask in self.app.last() {
            let _ = self.jobs.send(Job::Do(ask));
        }
        self.pages.wait(&self.jobs);
        // What was asked for before the last key is written before the program ends.
        drop(self._watcher);
        drop(self.jobs);
        if self.worker.join().is_err() {
            return Err(lang::terminal::something_went_wrong_while_the_notes().to_owned());
        }
        last_trouble(&self.app, &self.told).map_or(Ok(()), Err)
    }
}

/// Has a file from outside the notes on a page of its own, over that of `under`, until it is
/// left. Gives back how the page under it ends, if it does with that.
fn over(
    under: &mut Page,
    terminal: &mut DefaultTerminal,
    file: Arc<Notes>,
    opened: Opened,
) -> io::Result<Option<Ended>> {
    let Some(saves) = under.app.may_leave() else {
        return Ok(None);
    };
    for save in saves {
        let _ = under.jobs.send(Job::Do(save));
    }
    let mut page = Page::open(file);
    if let Some(rel) = page.notes.one_file().map(Path::to_path_buf) {
        let notes = page.notes.notes_folder().to_path_buf();
        page.app.show_file(rel, notes, opened);
    }
    page.app.as_in(&under.app);
    if let Some(pictures) = &mut under.app.pictures {
        write_codes(&pictures.let_go());
    }
    terminal.clear()?;
    let ended = main_loop(&mut page, terminal);
    if let Some(pictures) = &mut page.app.pictures {
        write_codes(&pictures.let_go());
    }
    under.app.as_in(&page.app);
    let parting = page.app.parting.take();
    let trouble = page.close().err().or(parting);
    terminal.clear()?;
    under.app.cleared();
    Ok(match ended? {
        Ended::Back(errand) => {
            if let Some(trouble) = trouble {
                under.app.say(trouble, true);
            }
            match errand {
                // It is for the page of the notes, which may be under another file.
                Some(errand) if under.notes.one_file().is_some() => Some(Ended::Back(Some(errand))),
                Some(errand) => {
                    if let Some(ask) = under.app.run_errand(errand) {
                        let _ = under.jobs.send(Job::Do(ask));
                    }
                    None
                }
                None => None,
            }
        }
        ended => {
            under.app.parting = trouble;
            Some(ended)
        }
    })
}

fn terminal_problem(problem: &io::Error) -> String {
    lang::terminal::the_terminal_could_not_be_used(problem)
}

/// Something that went wrong after the last time the page was drawn, which nobody saw.
fn last_trouble(app: &App, told: &Receiver<Told>) -> Option<String> {
    told.try_iter()
        .filter_map(|told| match told {
            Told::KeptUnsaved => app.kept_unsaved(),
            Told::Failed(problem)
            | Told::NotStored(problem)
            | Told::Changed(Err(problem))
            | Told::Imported(Err(problem)) => Some(problem),
            _ => None,
        })
        .last()
}

/// Takes over the terminal. It is given back if the program panics.
fn start(mouse: bool) -> io::Result<DefaultTerminal> {
    let terminal = ratatui::try_init()?;
    // That gives the terminal back, and knows nothing of the mouse.
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        follow_mouse(false);
        let _ = execute!(io::stdout(), DisableFocusChange);
        usual(panic);
    }));
    let _ = execute!(io::stdout(), EnableBracketedPaste, EnableFocusChange);
    follow_mouse(mouse);
    Ok(terminal)
}

/// Gives the terminal back as it was, without our pictures in it.
fn stop(app: &mut App) {
    if let Some(pictures) = &mut app.pictures {
        write_codes(&pictures.let_go());
    }
    follow_mouse(false);
    let _ = execute!(io::stdout(), DisableBracketedPaste, DisableFocusChange);
    ratatui::restore();
}

/// Writes what is not text. Nothing is said of a failure: the page that follows would fail in
/// the same way, and that is said.
fn write_codes(codes: &[u8]) {
    let mut out = io::stdout();
    let _ = out.write_all(codes).and_then(|()| out.flush());
}

/// Has the terminal tell of the mouse, or keep it for selecting text.
fn follow_mouse(on: bool) {
    let _ = if on {
        execute!(io::stdout(), EnableMouseCapture)
    } else {
        execute!(io::stdout(), DisableMouseCapture)
    };
}

/// The pages that have been saved and are being asked what they are. Each is asked on a
/// thread of its own, since a site can take its time, and what it says is written with
/// everything else.
struct Pages {
    keep_text: bool,
    asked: usize,
    answer: Sender<Came>,
    answers: Receiver<Came>,
    /// Stops the check of the links that is being done.
    stop: Arc<AtomicBool>,
}

impl Pages {
    fn new(keep_text: bool) -> Pages {
        let (answer, answers) = mpsc::channel();
        Pages {
            keep_text,
            asked: 0,
            answer,
            answers,
            stop: Arc::default(),
        }
    }

    fn ask(&mut self, rel: PathBuf, address: String, again: bool) {
        let (answer, text) = (self.answer.clone(), self.keep_text);
        self.asked += 1;
        std::thread::spawn(move || {
            let clip = Notes::ask(&address, text);
            let _ = answer.send(Came::Saved(Answer { rel, clip, again }));
        });
    }

    /// Asks a page for its text.
    fn text(&mut self, address: String) {
        let answer = self.answer.clone();
        self.asked += 1;
        std::thread::spawn(move || {
            let _ = answer.send(Came::Text(Notes::text_of_page(&address)));
        });
    }

    /// Asks whether these pages are still there. It can take minutes, and is not waited for
    /// when the program ends.
    fn check(&mut self, addresses: Vec<String>) -> io::Result<()> {
        let answer = self.answer.clone();
        let stop = Arc::new(AtomicBool::new(false));
        self.stop = stop.clone();
        let check = move || {
            Notes::check(addresses, &stop, &|address, said| {
                let _ = answer.send(Came::Checked(address, said));
            });
            let _ = answer.send(Came::CheckEnded);
        };
        let named = std::thread::Builder::new().name("link-checks".to_owned());
        named.spawn(check).map(|_| ())
    }

    /// The check ends once the pages that are being asked have answered.
    fn stop_checking(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    /// Asks about the addresses in a note, one after another.
    fn preview(&mut self, rel: PathBuf, links: Vec<Link>) {
        let answer = self.answer.clone();
        self.asked += links.len();
        std::thread::spawn(move || {
            for link in links {
                let clip = Notes::look_up(&link);
                let _ = answer.send(Came::Card(rel.clone(), link, clip));
            }
        });
    }

    /// Fetches an image for a note that is written in.
    fn fetch(&mut self, rel: PathBuf, address: String) {
        let answer = self.answer.clone();
        self.asked += 1;
        std::thread::spawn(move || {
            let fetched = Notes::fetch_image(&address).map(Box::new);
            let _ = answer.send(Came::Image {
                rel,
                address,
                fetched,
            });
        });
    }

    /// Says whether there is something new to draw.
    fn pass_on(&mut self, jobs: &Sender<Job>, app: &mut App) -> bool {
        let mut new = false;
        for answer in self.answers.try_iter() {
            if !matches!(answer, Came::Checked(..) | Came::CheckEnded) {
                self.asked -= 1;
            }
            match answer {
                Came::Text(text) => {
                    if let Some(ask) = app.text_came(text) {
                        let _ = jobs.send(Job::Do(ask));
                    }
                    new = true;
                }
                Came::Checked(address, said) => {
                    app.answered_check(address, said);
                    new = true;
                }
                Came::CheckEnded => {
                    if let Some(ask) = app.check_ended(None) {
                        let _ = jobs.send(Job::Do(ask));
                    }
                    new = true;
                }
                Came::Saved(answer) => {
                    let _ = jobs.send(Job::Fill(answer));
                }
                Came::Card(rel, link, clip) => {
                    app.answered(rel, link, clip);
                    new = true;
                }
                Came::Image {
                    rel,
                    address,
                    fetched,
                } => match fetched {
                    Ok(fetched) => {
                        let _ = jobs.send(Job::Do(Ask::SaveImage {
                            rel,
                            address,
                            fetched,
                        }));
                    }
                    Err(problem) => {
                        app.told(Told::NoImage(problem));
                        new = true;
                    }
                },
            }
        }
        new
    }

    /// Waits a little for those that have not answered. Their links are saved either way.
    fn wait(&mut self, jobs: &Sender<Job>) {
        self.stop_checking();
        let until = Instant::now() + LAST_WAIT;
        while self.asked > 0 {
            let left = until.saturating_duration_since(Instant::now());
            let Ok(answer) = self.answers.recv_timeout(left) else {
                return;
            };
            if matches!(answer, Came::Checked(..) | Came::CheckEnded) {
                continue;
            }
            self.asked -= 1;
            let _ = match answer {
                Came::Saved(answer) => jobs.send(Job::Fill(answer)),
                Came::Card(rel, link, Some(clip)) => {
                    jobs.send(Job::Do(Ask::PutCard(Card { rel, link, clip })))
                }
                // An image has no note to go in once the note is closed, and a text has
                // nobody to read it.
                Came::Card(_, _, None) | Came::Image { .. } | Came::Text(_) => Ok(()),
                Came::Checked(..) | Came::CheckEnded => Ok(()),
            };
        }
    }
}

fn main_loop(page: &mut Page, terminal: &mut DefaultTerminal) -> io::Result<Ended> {
    let mut stale = true;
    let mut watch = SettingsWatch::new(&page.notes);
    let mut dressed = page.app.settings.clone();
    let mut led = None;
    loop {
        if let Some((file, opened)) = led.take() {
            if let Some(ended) = over(page, terminal, file, opened)? {
                return Ok(ended);
            }
            stale = true;
        }
        let Page {
            app,
            notes,
            jobs,
            wants,
            tell,
            told,
            pages,
            ..
        } = &mut *page;
        if stale {
            terminal.draw(|frame| {
                draw::draw(app, frame);
                // The page is written after this, and what it has in it is there by then.
                if let Some(pictures) = &mut app.pictures {
                    write_codes(&pictures.take_codes());
                    for want in pictures.take_wants() {
                        let _ = wants.send(want);
                    }
                }
            })?;
            stale = false;
        }
        // Every key that is waiting is taken before the page is drawn again.
        let mut wait = WAIT;
        while event::poll(wait)? {
            wait = Duration::ZERO;
            let mouse = app.mouse_on;
            let event = event::read()?;
            app.backdrop.touched = Instant::now();
            let ask = match event {
                Event::FocusLost | Event::FocusGained => {
                    app.backdrop.away = event == Event::FocusLost;
                    continue;
                }
                Event::Key(key) if key.kind != KeyEventKind::Release => app.key(key),
                Event::Paste(text) => {
                    app.paste(&text);
                    None
                }
                Event::Mouse(event) if app.mouse_on && app::matters(&event) => app.mouse(event),
                Event::Resize(..) => {
                    app.cleared();
                    None
                }
                _ => continue,
            };
            stale = true;
            if let Some(text) = app.copied.take() {
                let html = app.copied_html.take();
                if !html.is_some_and(|html| clipboard::copy(&text, &html)) {
                    write_codes(&editor::clipboard(&text));
                }
            }
            if app.mouse_on != mouse {
                follow_mouse(app.mouse_on);
            }
            match ask {
                None => {}
                Some(Ask::Quit) => return Ok(Ended::Quit),
                Some(Ask::LeaveFile(errand)) => return Ok(Ended::Back(errand)),
                Some(Ask::Edit(rel)) => {
                    stop(app);
                    let said = edit(notes, &rel);
                    *terminal = start(app.mouse_on)?;
                    terminal.clear()?;
                    app.cleared();
                    if let Err(problem) = said {
                        app.say(problem, true);
                    }
                    let _ = jobs.send(Job::Scan);
                }
                Some(Ask::FetchImage { rel, address }) => pages.fetch(rel, address),
                Some(Ask::FetchPage { rel, address }) => pages.ask(rel, address, true),
                Some(Ask::FetchText { address, .. }) => pages.text(address),
                Some(Ask::CheckLinks(addresses)) => {
                    if let Err(problem) = pages.check(addresses) {
                        app.check_ended(Some(problem.to_string()));
                    }
                }
                Some(Ask::StopChecking) => pages.stop_checking(),
                Some(Ask::SaveOutside {
                    saving,
                    to,
                    replaces,
                }) => save_outside(notes, tell, saving, to, replaces),
                Some(Ask::PasteFormatted { rel, is_note }) => {
                    clipboard::read(notes, tell, rel, is_note);
                }
                Some(Ask::ReadImport { kind, paths }) => read_import(notes, tell, kind, paths),
                Some(Ask::Import) => {
                    if let Some((found, choices)) = app.import_to_write() {
                        let _ = jobs.send(Job::Import(found, choices));
                    }
                }
                Some(ask) => {
                    let _ = jobs.send(Job::Do(ask));
                }
            }
        }
        for told in told.try_iter() {
            // `core` writes about a history it cannot keep to standard error, which is the
            // page here, so the page is drawn afresh.
            if matches!(told, Told::Failed(_) | Told::Changed(Err(_))) {
                terminal.clear()?;
                app.cleared();
            }
            if let Told::Saved { rel, address } = &told {
                pages.ask(rel.clone(), address.clone(), false);
            }
            if matches!(told, Told::UsesFolder) {
                return Ok(Ended::Elsewhere);
            }
            let told = match told {
                Told::Led(Led::File {
                    file,
                    opened,
                    recent,
                }) => {
                    app.recent_are(recent);
                    led = Some((file, opened));
                    continue;
                }
                told => told,
            };
            app.told(told);
            stale = true;
        }
        // Another theme has to be read. The colours that are chosen for a few things, and
        // everything else, are there already.
        if !same_theme(&dressed, &app.settings) && app.keeping == 0 {
            app.restyle(Look::of_settings(&app.settings, &notes.data_dir));
            dressed.clone_from(&app.settings);
        }
        pages.keep_text = app.settings.links_keep_text;
        stale |= pages.pass_on(jobs, app);
        let writing = app.editor.is_some();
        match app.due(Instant::now()) {
            Some(Ask::Preview { rel, links }) => pages.preview(rel, links),
            Some(Ask::Spell(lines)) => spell(lines, tell),
            Some(Ask::FetchPictures {
                rel,
                near,
                pictures,
            }) => clipboard::fetch(notes, tell, rel, near, pictures),
            Some(Ask::LeaveFile(errand)) => return Ok(Ended::Back(errand)),
            Some(Ask::MakeMap(of)) => {
                if let Some(found) = &app.found {
                    make_map(notes, tell, of, found, app.explore.on.map.clone());
                }
            }
            Some(ask) => {
                let _ = jobs.send(Job::Do(ask));
            }
            None => {}
        }
        stale |= writing != app.editor.is_some();
        stale |= app.tick(notes.clock.today());
        stale |= app.backdrop.moves(Instant::now());
        // While a change of a setting is on its way to the file, what it has is out of date.
        if app.keeping == 0
            && let Some(settings) = watch.changed()
        {
            app.restyle(Look::of_settings(&settings, &notes.data_dir));
            dressed.clone_from(&settings);
            notes.settings_are(settings.clone());
            app.settings_are(settings);
            app.folders = notes.folders();
            app.pins_are(notes.pins());
            app.folds_are(notes.folds());
            app.checks_are(notes.checks());
            app.recent = notes.recent_files();
            // Something may have been put back or deleted in the app.
            if notes.one_file().is_none() {
                let _ = jobs.send(Job::Do(Ask::ReadTrash));
            }
            stale = true;
        }
    }
}

/// Whether the page is in the same theme with these settings as with those.
fn same_theme(one: &Settings, other: &Settings) -> bool {
    let theme = |settings: &Settings| {
        let chosen = [
            &settings.theme,
            &settings.light_theme,
            &settings.dark_theme,
            &settings.terminal_theme,
        ];
        let how = (settings.follow_system, settings.terminal_follows_app);
        (chosen.map(String::clone), how, settings.accent)
    };
    theme(one) == theme(other)
}

/// Saves something outside the notes, on a thread of its own: a long note takes seconds to be
/// laid out as pages, and nothing that is written in the notes waits for it.
fn save_outside(
    notes: &Arc<Notes>,
    tell: &Sender<Told>,
    saving: Box<Saving>,
    to: PathBuf,
    replaces: bool,
) {
    let (notes, tell) = (notes.clone(), tell.clone());
    std::thread::spawn(move || {
        let _ = tell.send(save_there(&notes, saving, to, replaces));
    });
}

fn save_there(notes: &Notes, saving: Box<Saving>, to: PathBuf, replaces: bool) -> Told {
    let made = match &*saving {
        _ if !replaces && to.exists() => None,
        Saving::Note { kind, rel, .. } => Some(notes.export(*kind, rel, &to, replaces)),
        Saving::Diagram { source, .. } => Some(notes.save_diagram(source, &to)),
        Saving::Image(rel) => Some(notes.copy_image(rel, &to)),
    };
    let outcome = match made {
        None => Outcome::InTheWay,
        Some(Ok(left_out)) => Outcome::Saved(left_out),
        Some(Err(why)) => Outcome::Failed(why),
    };
    Told::SavedOutside {
        saving,
        to,
        outcome,
    }
}

/// Makes the map of the notes on a thread of its own, since among thousands of them it takes
/// a second or more to find them their places.
fn make_map(notes: &Arc<Notes>, tell: &Sender<Told>, of: u64, found: &Found, before: Arc<Map>) {
    let (notes, tell) = (notes.clone(), tell.clone());
    let (library, index) = (found.library.clone(), found.index.clone());
    std::thread::spawn(move || {
        let mut first = true;
        let mut answer = |map| {
            let first = std::mem::take(&mut first);
            let map = Box::new(map);
            tell.send(Told::Mapped { of, map, first }).is_ok()
        };
        let map = notes.map(&library, &index, &before, &mut answer);
        answer(map);
    });
}

/// Reads what is to be imported on a thread of its own: a backup can hold years of notes and
/// their images. Nothing is written.
fn read_import(notes: &Arc<Notes>, tell: &Sender<Told>, kind: ImportKind, paths: Vec<PathBuf>) {
    let (notes, tell) = (notes.clone(), tell.clone());
    std::thread::spawn(move || {
        let (found, folder) = notes.read_import(kind, &paths);
        let _ = tell.send(Told::ImportRead { found, folder });
    });
}

/// Asks macOS which words are misspelt. It answers on a thread of its own.
fn spell(lines: Vec<String>, tell: &Sender<Told>) {
    #[cfg(target_os = "macos")]
    {
        let tell = tell.clone();
        speller::check(lines, move |checked| {
            let _ = tell.send(Told::Spelt(checked));
        });
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (lines, tell);
}

/// Watches for what the app keeps being saved: the settings, which have the theme and the
/// searches that are kept, the folders' colours, the pinned notes, the folded headings and
/// the dead links and the files that have been opened, which have a file of their own each,
/// and the Trash.
struct SettingsWatch {
    data_dir: PathBuf,
    kept: [PathBuf; 7],
    looked: Instant,
    saved: [Option<SystemTime>; 7],
}

impl SettingsWatch {
    fn new(notes: &Notes) -> SettingsWatch {
        let kept = [
            settings::file(&notes.data_dir),
            Folders::file(&notes.data_dir),
            Pins::file(&notes.data_dir),
            Folds::file(&notes.data_dir),
            Checks::file(&notes.data_dir),
            Recent::file(&notes.data_dir),
            notes.trash_folder(),
        ];
        SettingsWatch {
            data_dir: notes.data_dir.clone(),
            looked: Instant::now(),
            saved: kept.each_ref().map(|file| modified(file)),
            kept,
        }
    }

    /// The settings, once any of it has been saved again.
    fn changed(&mut self) -> Option<Settings> {
        if self.looked.elapsed() < LOOK_EVERY {
            return None;
        }
        self.looked = Instant::now();
        let saved = self.kept.each_ref().map(|file| modified(file));
        if saved == self.saved {
            return None;
        }
        self.saved = saved;
        Settings::load(&self.data_dir).ok()
    }
}

/// Tells what the files in the notes say, and tells it again when the app has read more of
/// them or the setting for it is changed. It ends with the program.
fn follow_file_texts(notes: &Notes, tell: &Sender<Told>) {
    let folder = notes.file_texts_folder();
    let mut known = Texts::default();
    let mut looked = None;
    loop {
        let read = std::fs::metadata(&folder).and_then(|folder| folder.modified());
        let now = (read.ok(), saved(&notes.data_dir));
        if looked != Some(now) {
            looked = Some(now);
            let texts = notes.file_texts();
            if !texts.same_as(&known) {
                known = texts.clone();
                if tell.send(Told::FileTexts(texts)).is_err() {
                    return;
                }
            }
        }
        std::thread::sleep(LOOK_EVERY);
    }
}

fn saved(data_dir: &Path) -> Option<SystemTime> {
    modified(&settings::file(data_dir))
}

fn modified(file: &Path) -> Option<SystemTime> {
    std::fs::metadata(file)
        .and_then(|file| file.modified())
        .ok()
}

/// Runs the user's editor on a note and waits for it. As git does, `$VISUAL` or `$EDITOR`
/// is given to the shell, since it may hold options: `code --wait`.
fn edit(notes: &Notes, rel: &Path) -> Result<(), String> {
    let editor = ["VISUAL", "EDITOR"]
        .into_iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|editor| !editor.trim().is_empty())
        .unwrap_or_else(|| "vi".to_owned());
    let ran = notes.while_edited(rel, |path| {
        std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg(format!("{editor} \"$@\""))
            .arg(&editor)
            .arg(path)
            .status()
    })?;
    match ran {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err(lang::terminal::ended_with_an_error(&editor)),
        Err(problem) => Err(lang::terminal::could_not_be_started(&editor, &problem)),
    }
}

/// Reads and writes notes until there is nobody left to ask for it.
fn work(notes: &Notes, jobs: &Receiver<Job>, tell: &Sender<Told>) {
    let mut index = Arc::new(Index::default());
    while let Ok(first) = jobs.recv() {
        let mut job = first;
        let mut stale = false;
        // What was moved is told of along with the notes as they are since.
        let mut moved = None;
        // What is asked for is done at once. The folder is read once it has settled.
        loop {
            stale |= !matches!(&job, Job::Do(ask) if ask.leaves_notes());
            let quiet = match job {
                Job::Do(_) | Job::Fill(_) | Job::Import(..) => {
                    let done = match job {
                        Job::Do(ask) => perform(notes, &index, ask),
                        Job::Fill(answer) => fill(notes, &answer),
                        Job::Import(found, choices) => {
                            Told::Imported(notes.import(*found, choices, &|written| {
                                let _ = tell.send(Told::ImportWritten(written));
                            }))
                        }
                        Job::Scan => Told::Did(None),
                    };
                    match done {
                        Told::Filed { filed, .. } => {
                            if let Some(filed) = moved.replace(filed) {
                                let _ = tell.send(Told::Filed { filed, found: None });
                            }
                        }
                        done => {
                            let _ = tell.send(done);
                        }
                    }
                    if let Some(trouble) = notes.trouble() {
                        let _ = tell.send(Told::Failed(trouble));
                    }
                    Duration::ZERO
                }
                Job::Scan if index.is_empty() => Duration::ZERO,
                Job::Scan => SETTLE,
            };
            match jobs.recv_timeout(quiet) {
                Ok(next) => job = next,
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        if !stale {
            continue;
        }
        let found = notes.scan(&index).map(|found| {
            index = found.index.clone();
            if let Some(filed) = &mut moved
                && let Some(retag) = &filed.retag
            {
                let order = notes.order_follows(retag, &index);
                let board = notes.board_follows(retag, &index);
                if let Err(problem) = order.and(board.map(|folders| filed.folders = folders)) {
                    let _ = tell.send(Told::Failed(problem));
                }
            }
            if let Err(problem) = notes.keep_own_templates(&found.library) {
                let _ = tell.send(Told::Failed(problem));
            }
            Box::new(found)
        });
        let _ = match (moved, found) {
            (Some(filed), Ok(found)) => tell.send(Told::Filed {
                filed,
                found: Some(found),
            }),
            (None, Ok(found)) => tell.send(Told::Scanned(found)),
            (Some(filed), Err(problem)) => tell
                .send(Told::Filed { filed, found: None })
                .and_then(|()| tell.send(Told::Failed(problem))),
            (None, Err(problem)) => tell.send(Told::Failed(problem)),
        };
    }
}

/// Puts what a page said in its link, and says what it is called.
fn fill(notes: &Notes, answer: &Answer) -> Told {
    let rel = &answer.rel;
    let Some(clip) = &answer.clip else {
        if answer.again {
            return Told::Did(Some(lang::links::its_page_did_not_answer().to_owned()));
        }
        return Told::Did(Some(lang::terminal::saved_its_title_could_not_be(shown(
            rel,
        ))));
    };
    match notes.fill(rel, clip) {
        Ok(filled) => Told::Did(filled.map(|rel| lang::terminal::saved_label(shown(&rel)))),
        Err(problem) => Told::Failed(problem),
    }
}

/// Does what was asked for. `index` is of the notes as they were last read.
fn perform(notes: &Notes, index: &Arc<Index>, ask: Ask) -> Told {
    let done = match ask {
        Ask::OpenFile(path) => return Told::Led(notes.look_for(&path)),
        Ask::OpenInApp(path) => open_file_in_app(&path).map(|()| None),
        Ask::BringIn(path) => match notes.bring_in(&path) {
            Ok(brought) => return Told::Brought(brought),
            Err(problem) => Err(problem),
        },
        Ask::MakeFileAgain(contents) => {
            return Told::FileSaved(notes.save_file(&contents, None));
        }
        Ask::ForgetUnsaved => notes.forget_unsaved().map(|()| None),
        Ask::PutAwayFile {
            contents,
            expected,
            asked,
        } => match notes.put_away_file(&contents, &expected, asked) {
            Ok(true) => return Told::KeptUnsaved,
            Ok(false) => Ok(None),
            Err(problem) => Err(problem),
        },
        Ask::ClearRecent => match notes.change_recent(Recent::clear) {
            Ok(recent) => return Told::Recent(recent),
            Err(problem) => Err(problem),
        },
        Ask::SavePage { folder, text } => match notes.save_page(&text, folder.as_deref()) {
            Ok(page) if page.already => Ok(Some(lang::terminal::that_page_is_saved_already(
                shown(&page.rel),
            ))),
            Ok(page) => {
                return Told::Saved {
                    rel: page.rel,
                    address: page.address,
                };
            }
            Err(problem) => Err(problem),
        },
        Ask::Add(to, text) => {
            let links = if to == To::Entry {
                clip::captured(&text)
            } else {
                Vec::new()
            };
            let (what, added) = match to {
                To::Entry => (
                    lang::assistants::added_an_entry_to(),
                    notes.add_entry(&text),
                ),
                To::Todo => (lang::assistants::added_to(), notes.add_todo(&text)),
                To::Template => return made(notes.add_template(&text)),
                // The others have a folder or a note with them, and are asked for in ways of
                // their own.
                To::Note
                | To::Link
                | To::Name
                | To::Folder { .. }
                | To::Search { .. }
                | To::File(_)
                | To::Path
                | To::Column => (lang::terminal::made(), notes.add_note(&text, "")),
            };
            match added {
                Ok(Some(rel)) => {
                    let said = format!("{what} {}", shown(&rel));
                    return Told::Added { said, rel, links };
                }
                other => other.map(|_| None),
            }
        }
        Ask::Tick { rel, item, done } => return Told::Changed(notes.tick(&rel, &item, done)),
        Ask::Plan { rel, item, plan } => return Told::Changed(notes.plan(&rel, &item, plan)),
        Ask::Move { rel, item, to } => {
            return Told::Changed(notes.put_in_column(&rel, &item, &to));
        }
        Ask::SetStatus { notes: which, to } => {
            let (step, problems) = notes.set_statuses(&which, to.as_deref());
            return Told::StatusSet { step, problems };
        }
        Ask::KeepBoard { place, board } => match notes.keep_board(&place, board) {
            Ok(folders) => return Told::Folders(folders),
            Err(problem) => Err(problem),
        },
        Ask::Make(new) => return made(notes.make(&new)),
        Ask::FromTemplate { template, folder } => {
            return made(notes.note_from(&template, &folder));
        }
        Ask::SaveAsTemplate(note) => return made(notes.template_of(&note)),
        Ask::AddNote { folder, text } => {
            // The first line is the title, as it is in the app.
            let (title, rest) = text.split_once('\n').unwrap_or((&text, ""));
            match notes.add_note_in(&folder, title, rest) {
                Ok(Some(rel)) => {
                    return Told::MadeWith {
                        rel,
                        links: clip::captured(&text),
                    };
                }
                other => other.map(|_| None),
            }
        }
        Ask::Write(rel) => match notes.to_write_in(&rel) {
            Ok(contents) => return Told::Opened { rel, contents },
            Err(problem) => Err(problem),
        },
        Ask::Save(save) if notes.one_file().is_some() => {
            return Told::FileSaved(notes.save_file(&save.contents, Some(&save.expected)));
        }
        Ask::Save(save) => {
            let apart = save.apart.as_ref();
            return match notes.save_apart(&save.rel, &save.contents, &save.expected, apart) {
                Ok(rel) => Told::Stored(rel),
                Err(problem) => Told::NotStored(problem),
            };
        }
        Ask::Open(address) => open_in_app(&address).map(|()| None),
        Ask::MakeCard(Card { rel, link, clip }) => match notes.make_card(&rel, &link, &clip) {
            Ok(card) => {
                return Told::Card {
                    address: link.address,
                    card,
                };
            }
            Err(problem) => Err(problem),
        },
        Ask::PutCard(Card { rel, link, clip }) => match notes.put_card(&rel, &link, &clip) {
            Ok(Some(to)) => return Told::Carded { from: rel, to },
            other => other.map(|_| None),
        },
        Ask::NewFolder { parent, name, link } => {
            return match notes.new_folder(&parent, &name) {
                Ok(rel) => Told::MadeFolder { rel, link },
                Err(problem) => Told::Failed(problem),
            };
        }
        Ask::ChangeLink { rel, changes, into } => match notes.change_link(&rel, &changes) {
            Ok(Some(to)) => {
                return Told::LinkChanged {
                    from: rel,
                    to,
                    into,
                };
            }
            Ok(None) => Ok(None),
            Err(problem) => Err(problem),
        },
        Ask::KeepChecks(tally) => match notes.keep_checks(&tally) {
            Ok(checks) => return Told::Checks(checks),
            Err(problem) => Err(problem),
        },
        Ask::Customise { folder, details } => match notes.customise(&folder, details) {
            Ok(folders) => return Told::Folders(folders),
            Err(problem) => Err(problem),
        },
        Ask::ReadHistory(whose) => {
            let (rows, problem) = notes.happened(&whose);
            return Told::History {
                note: whose.note,
                rows,
                problem,
            };
        }
        Ask::CountLines { note, pairs, now } => {
            let counts = notes.count_lines(&note, pairs, &now);
            return Told::Counted { note, counts };
        }
        Ask::Compare {
            note,
            against,
            next,
            now,
        } => {
            let shown = notes.compare(&note, against.clone(), next.as_deref(), &now);
            return Told::Compared {
                against,
                shown: shown.map(Box::new),
            };
        }
        Ask::PutText {
            rel,
            version,
            expected,
            by,
        } => match notes.put_text(&rel, &version, &expected, by) {
            Ok(after) => {
                return Told::TextPut {
                    rel,
                    before: expected,
                    after,
                };
            }
            Err(problem) => Err(problem),
        },
        Ask::TurnText {
            rel,
            version,
            expected,
        } => match notes.put_text(&rel, &version, &expected, By::You) {
            Ok(after) => {
                return Told::TextTurned {
                    rel,
                    before: expected,
                    after,
                };
            }
            Err(problem) => Err(problem),
        },
        Ask::ClearHistory(note) => {
            let cleared = note.map_or_else(
                || notes.clear_every_history(),
                |note| notes.clear_history(&note),
            );
            match cleared {
                Ok(()) => return Told::HistoryCleared,
                Err(problem) => Err(problem),
            }
        }
        Ask::Set(setting) => {
            let (now, problem) = match notes.set(&setting) {
                Ok(now) => (Some(now), None),
                // It is shown as the file has it.
                Err(problem) => (Settings::load(&notes.data_dir).ok(), Some(problem)),
            };
            return Told::Kept {
                now: now.map(Box::new),
                problem,
            };
        }
        Ask::ReadFacts => return Told::Facts(Box::new(notes.facts(index))),
        Ask::UseFolder(folder) => match notes.use_folder(&folder) {
            Ok(()) => return Told::UsesFolder,
            Err(problem) => Err(problem),
        },
        Ask::Propose { client, connect } => {
            let change = notes.propose(client, connect);
            return Told::Proposed { client, change };
        }
        Ask::Connect(pending) => {
            let (client, done) = (pending.client, notes.connect(&pending));
            return Told::Connected { client, done };
        }
        Ask::Instructions => return made(notes.instructions()),
        Ask::DailyTemplate => return made(notes.daily_template()),
        Ask::ShowThemes => notes
            .themes_folder()
            .and_then(|folder| show_in_finder(&folder))
            .map(|()| None),
        Ask::ReadAgain => Ok(None),
        Ask::File(job) => {
            return Told::Filed {
                filed: Box::new(notes.file(index, job)),
                found: None,
            };
        }
        Ask::Pin {
            notes: which,
            pinned,
        } => match notes.pin(&which, pinned) {
            Ok(pins) => return Told::Pinned(pins),
            Err(problem) => Err(problem),
        },
        Ask::ReadTrash => return Told::Trash(notes.trash()),
        Ask::ReadTagged { key, notes: has } => {
            let (tagged, unread) = retagging::read(&notes.root, has);
            return Told::Tagged {
                key,
                tagged: Arc::new(tagged),
                unread,
            };
        }
        Ask::ReadMentions(note) => {
            let found = mentions::read(&notes.root, index, &note);
            return Told::Mentions { note, found };
        }
        Ask::GoThrough { key, tagged, retag } => {
            let ready = Box::new(retagging::go_through(&tagged, &key, retag));
            return Told::GoneThrough { key, ready };
        }
        Ask::PutBack(entry) => match notes.put_back(&entry.id) {
            // Put back where it was, it goes without saying. Under another name it would not
            // be found where it is looked for.
            Ok(back) => match back.problems.first() {
                Some(problem) => Err(problem.to_string()),
                None if back.rel.file_name() == entry.rel.file_name() => Ok(None),
                None => Ok(Some(lang::trash::was_put_back_as(
                    stem_of(&back.rel),
                    &entry.title,
                ))),
            },
            Err(problem) => Err(problem),
        },
        Ask::DeleteNow(id) => match notes.delete_now(&id) {
            Ok(()) => return Told::Trash(notes.trash()),
            Err(problem) => Err(problem),
        },
        Ask::EmptyTrash => match notes.empty_trash() {
            Ok(()) => return Told::Trash(notes.trash()),
            Err(problem) => Err(problem),
        },
        Ask::Reveal(rel) => show_in_finder(&notes.root.join(rel)).map(|()| None),
        Ask::ShowFile(file) => show_in_finder(&file).map(|()| None),
        Ask::Fold { note, folded } => notes.fold(&note, &folded).map(|()| None),
        Ask::SaveImage {
            rel,
            address,
            fetched,
        } => {
            let added = notes.add_image(&rel, &address, &fetched);
            return image(rel, added);
        }
        Ask::PutPictures { rel, near, saved } => {
            notes.put_pictures(&rel, near, &saved).map(|()| None)
        }
        Ask::AddFile { rel, file } => {
            let added = notes.add_file(&rel, &file);
            return image(rel, added);
        }
        #[cfg(target_os = "macos")]
        Ask::Learn(word) => {
            speller::learn(&word);
            return Told::Learned;
        }
        #[cfg(not(target_os = "macos"))]
        Ask::Learn(_) => Ok(None),
        // These are the loop's to do.
        Ask::Edit(_)
        | Ask::LeaveFile(_)
        | Ask::Preview { .. }
        | Ask::FetchImage { .. }
        | Ask::FetchPage { .. }
        | Ask::FetchText { .. }
        | Ask::CheckLinks(_)
        | Ask::StopChecking
        | Ask::SaveOutside { .. }
        | Ask::MakeMap(_)
        | Ask::ReadImport { .. }
        | Ask::PasteFormatted { .. }
        | Ask::FetchPictures { .. }
        | Ask::Import
        | Ask::Spell(_)
        | Ask::Quit => Ok(None),
    };
    match done {
        // A tick, or a note opened in the app, is seen without being told of.
        Ok(said) => Told::Did(said),
        Err(problem) => Told::Failed(problem),
    }
}

fn image(rel: PathBuf, added: Result<String, String>) -> Told {
    added.map_or_else(Told::NoImage, |markdown| Told::Image { rel, markdown })
}

fn made(rel: Result<PathBuf, String>) -> Told {
    rel.map_or_else(Told::Failed, Told::Made)
}

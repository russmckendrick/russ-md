//! The version of the app that runs in a terminal (the plan, section 3.30).
//!
//! [`app::App`] is the state, and changes with keys and with what [`work`] tells it;
//! [`draw`] draws it. Reading and writing notes is done on a thread of its own, one thing
//! after another, so that the page never waits for the disk and two writes never cross.

mod app;
mod draw;
mod input;
#[cfg(test)]
mod tests;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant, SystemTime};

use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{
    self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyEventKind,
};
use ratatui::crossterm::execute;
use russmd_core::index::Index;
use russmd_core::settings::{self, Settings};
use russmd_core::watch;

use self::app::{App, Ask, To, Told};
use crate::commands::open_in_app;
use crate::look::Look;
use crate::notes::{Notes, shown};

/// How long the loop waits for a key before it looks at anything else.
const WAIT: Duration = Duration::from_millis(60);
/// How long the folder has to be quiet before it is read again. A save is several events.
const SETTLE: Duration = Duration::from_millis(150);

/// How often the settings are looked at for another theme.
const LOOK_EVERY: Duration = Duration::from_secs(1);

/// Something for the thread that reads and writes.
enum Job {
    /// The folder has changed.
    Scan,
    Do(Ask),
}

pub fn run(notes: Notes) -> Result<(), String> {
    let notes = Arc::new(notes);
    let look = Look::of_settings(&notes.settings, &notes.data_dir);
    let mut app = App::new(
        look,
        notes.settings.daily_folder().to_owned(),
        notes.clock.today(),
        notes.settings.show_done_todos,
    );
    app.templates = notes.settings.templates_folder().to_owned();
    app.searches = notes.settings.searches.clone();
    app.sidebar = notes.settings.terminal_sidebar;
    app.list = notes.settings.terminal_list;
    let (jobs, todo) = mpsc::channel();
    let (tell, told) = mpsc::channel();
    // Without a watcher the notes are still read when something is written from here.
    let changed = jobs.clone();
    let watcher = watch::watch(&notes.root, move || {
        let _ = changed.send(Job::Scan);
    });
    if watcher.is_err() {
        app.say(
            "Changes made elsewhere will not show by themselves".to_owned(),
            true,
        );
    }
    let _ = jobs.send(Job::Scan);
    let worker = {
        let notes = notes.clone();
        std::thread::spawn(move || work(&notes, &todo, &tell))
    };

    let mut terminal = start().map_err(|problem| terminal_problem(&problem))?;
    let ended = main_loop(&mut app, &mut terminal, &notes, &jobs, &told);
    stop();
    // What was asked for before the last key is written before the program ends.
    drop(watcher);
    drop(jobs);
    let finished = worker.join();
    let trouble = last_trouble(&told);
    ended.map_err(|problem| terminal_problem(&problem))?;
    if finished.is_err() {
        return Err("something went wrong while the notes were being read".to_owned());
    }
    trouble.map_or(Ok(()), Err)
}

fn terminal_problem(problem: &io::Error) -> String {
    format!("the terminal could not be used: {problem}")
}

/// Something that went wrong after the last time the page was drawn, which nobody saw.
fn last_trouble(told: &Receiver<Told>) -> Option<String> {
    told.try_iter()
        .filter_map(|told| match told {
            Told::Failed(problem) => Some(problem),
            _ => None,
        })
        .last()
}

/// Takes over the terminal. It is given back if the program panics.
fn start() -> io::Result<DefaultTerminal> {
    let terminal = ratatui::try_init()?;
    let _ = execute!(io::stdout(), EnableBracketedPaste);
    Ok(terminal)
}

fn stop() {
    let _ = execute!(io::stdout(), DisableBracketedPaste);
    ratatui::restore();
}

fn main_loop(
    app: &mut App,
    terminal: &mut DefaultTerminal,
    notes: &Notes,
    jobs: &Sender<Job>,
    told: &Receiver<Told>,
) -> io::Result<()> {
    let mut stale = true;
    let mut settings = SettingsWatch::new(&notes.data_dir);
    let mut columns = (app.sidebar, app.list);
    loop {
        if stale {
            terminal.draw(|frame| draw::draw(app, frame))?;
            stale = false;
        }
        // Every key that is waiting is taken before the page is drawn again.
        let mut wait = WAIT;
        while event::poll(wait)? {
            wait = Duration::ZERO;
            let ask = match event::read()? {
                Event::Key(key) if key.kind != KeyEventKind::Release => app.key(key),
                Event::Paste(text) => {
                    app.paste(&text);
                    None
                }
                Event::Resize(..) => None,
                _ => continue,
            };
            stale = true;
            match ask {
                None => {}
                Some(Ask::Quit) => return Ok(()),
                Some(Ask::Edit(rel)) => {
                    stop();
                    let said = edit(notes, &rel);
                    *terminal = start()?;
                    terminal.clear()?;
                    if let Err(problem) = said {
                        app.say(problem, true);
                    }
                    let _ = jobs.send(Job::Scan);
                }
                Some(ask) => {
                    let _ = jobs.send(Job::Do(ask));
                }
            }
        }
        for told in told.try_iter() {
            // `core` writes about a history it cannot keep to standard error, which is the
            // page here, so the page is drawn afresh.
            if matches!(told, Told::Failed(_)) {
                terminal.clear()?;
            }
            app.told(told);
            stale = true;
        }
        stale |= app.tick(notes.clock.today());
        if let Some(settings) = settings.changed() {
            app.restyle(Look::of_settings(&settings, &notes.data_dir));
            // What b and v did here stays, until it is this that is changed in Settings.
            let chosen = (settings.terminal_sidebar, settings.terminal_list);
            if chosen != columns {
                columns = chosen;
                (app.sidebar, app.list) = chosen;
            }
            app.keep_searches(settings.searches);
            stale = true;
        }
    }
}

/// Watches for the settings being saved: another theme, or another search kept.
struct SettingsWatch {
    data_dir: PathBuf,
    looked: Instant,
    saved: Option<SystemTime>,
}

impl SettingsWatch {
    fn new(data_dir: &Path) -> SettingsWatch {
        SettingsWatch {
            data_dir: data_dir.to_path_buf(),
            looked: Instant::now(),
            saved: saved(data_dir),
        }
    }

    /// The settings, once they have been saved again.
    fn changed(&mut self) -> Option<Settings> {
        if self.looked.elapsed() < LOOK_EVERY {
            return None;
        }
        self.looked = Instant::now();
        let saved = saved(&self.data_dir);
        if saved == self.saved {
            return None;
        }
        self.saved = saved;
        Settings::load(&self.data_dir).ok()
    }
}

fn saved(data_dir: &Path) -> Option<SystemTime> {
    std::fs::metadata(settings::file(data_dir))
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
        Ok(_) => Err(format!("{editor} ended with an error")),
        Err(problem) => Err(format!("{editor} could not be started: {problem}")),
    }
}

/// Reads and writes notes until there is nobody left to ask for it.
fn work(notes: &Notes, jobs: &Receiver<Job>, tell: &Sender<Told>) {
    let mut index = Index::default();
    while let Ok(first) = jobs.recv() {
        let mut job = first;
        // What is asked for is done at once. The folder is read once it has settled.
        loop {
            let quiet = match job {
                Job::Do(ask) => {
                    let _ = tell.send(perform(notes, ask));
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
        let _ = tell.send(match notes.scan(&index) {
            Ok(found) => {
                index = found.index.clone();
                Told::Scanned(Box::new(found))
            }
            Err(problem) => Told::Failed(problem),
        });
    }
}

fn perform(notes: &Notes, ask: Ask) -> Told {
    let done = match ask {
        Ask::Add(to, text) => {
            let (what, added) = match to {
                To::Entry => ("Added an entry to", notes.add_entry(&text)),
                To::Todo => ("Added to", notes.add_todo(&text)),
                To::Inbox => {
                    // The first line is the title, as it is in the app.
                    let (title, rest) = text.split_once('\n').unwrap_or((&text, ""));
                    ("Made", notes.add_note(title, rest))
                }
            };
            added.map(|rel| rel.map(|rel| format!("{what} {}", shown(&rel))))
        }
        Ask::Tick { rel, item, done } => notes.tick(&rel, &item, done).map(|()| None),
        Ask::Open(address) => open_in_app(&address).map(|()| None),
        Ask::Edit(_) | Ask::Quit => Ok(None),
    };
    match done {
        // A tick, or a note opened in the app, is seen without being told of.
        Ok(said) => Told::Did(said),
        Err(problem) => Told::Failed(problem),
    }
}

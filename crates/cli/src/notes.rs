//! The notes folder as the command sees it: the one place it is read and written, for the
//! commands and for the terminal version alike.
//!
//! It acts as the user. What it writes goes through the functions in `core` that the app's
//! capture and todos use, and is kept in the history as the user's own change.

mod adding;
mod exporting;
mod filing;
mod importing;
mod outside;
mod past;
mod preferences;
mod saved;
mod setting;

use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError, RwLock};

use russmd_core::board::Column;
use russmd_core::clients;
use russmd_core::clip::{self, Clip, Link};
use russmd_core::dates::Clock;
use russmd_core::explore::Map;
use russmd_core::file_text::{self, Texts};
use russmd_core::filing::Step;
use russmd_core::folders::Folders;
use russmd_core::history::{self, By, History};
use russmd_core::index::Index;
use russmd_core::library::{self, Library};
use russmd_core::lines::Lines;
use russmd_core::links::{self, NewNote};
use russmd_core::pasted::{self, Keep, Pasted, Picture};
use russmd_core::settings::{self, Settings};
use russmd_core::todo::{self, Group, Item, Plan};
use russmd_core::vault::Saved;
use russmd_core::{
    APP_NAME, Error, daily, images, lang, link, note_board, shared, template, vault,
};

pub use self::adding::{file_typed, files_typed};
pub use self::filing::{Binned, Filed, Job};
pub use self::outside::Led;
pub use self::past::{Apart, Pair};
pub use self::preferences::Facts;
pub use self::setting::Setting;
use crate::args::Places;

pub struct Notes {
    pub root: PathBuf,
    /// As they are now: the app and Settings here can change them while the program runs.
    settings: RwLock<Arc<Settings>>,
    pub data_dir: PathBuf,
    /// The folder for what the app can make again. Only the places of the notes on the map of
    /// the Explore page are written there, which are the same for both.
    caches: PathBuf,
    pub clock: Clock,
    history: History,
    /// Where the apps of assistants are looked for, and the folders that this run was given,
    /// for the server that they start.
    clients: clients::Places,
    given: Vec<String>,
    /// The app's own program, which makes the exports, if it is beside this one.
    pub app: Option<PathBuf>,
    /// The one file it is of, if `root` is not the notes folder.
    file: Option<outside::OneFile>,
}

/// What a scan of the folder found, and the text of every note.
#[derive(Default)]
pub struct Found {
    pub library: Library,
    pub index: Arc<Index>,
}

/// A web page that is in Links.
pub struct SavedPage {
    pub rel: PathBuf,
    pub address: String,
    /// It was there before, and nothing was changed.
    pub already: bool,
}

/// Where the app keeps its settings, and what it can make again: a development build has
/// folders of its own, as a development build of the app does, so that neither ever opens an
/// installed copy's notes.
fn usual_dirs() -> Result<(PathBuf, PathBuf), String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or(lang::command_line::the_home_folder_is_not_set())?;
    Ok(if cfg!(debug_assertions) {
        (
            settings::dev_data_dir(&home),
            settings::dev_cache_dir(&home),
        )
    } else {
        (settings::data_dir(&home), settings::cache_dir(&home))
    })
}

impl Notes {
    pub fn open(places: Places) -> Result<Notes, String> {
        // The files that the app shares name a folder by its whole path.
        let whole = |path: PathBuf| std::path::absolute(&path).unwrap_or(path);
        let own_data = places.data_dir.is_some();
        let (data_dir, caches) = match places.data_dir.map(whole) {
            Some(given) => {
                let caches = settings::cache_dir_in(&given);
                (given, caches)
            }
            None => usual_dirs()?,
        };
        let settings = Settings::load(&data_dir).map_err(|problem| problem.to_string())?;
        let clients = preferences::clients(places.clients_home, own_data, &data_dir);
        let notes = places.notes.map(whole);
        let given = [
            ("--data-dir", own_data.then_some(&data_dir)),
            ("--notes", notes.as_ref()),
        ];
        let given = given
            .into_iter()
            .filter_map(|(name, folder)| Some([name.to_owned(), folder?.display().to_string()]))
            .flatten()
            .collect();
        let root = notes
            .or_else(|| settings.notes_folder.clone())
            .ok_or_else(|| lang::command_line::no_notes_folder_has_been_chosen(APP_NAME))?;
        // Looked at first, because a capture makes the folders it needs. A folder on a
        // disk that is not connected must not be made again in its place.
        if let Err(problem) = std::fs::read_dir(&root) {
            return Err(lang::command_line::the_notes_folder_cannot_be_opened(
                root.display(),
                &problem,
            ));
        }
        let clock = places.now.unwrap_or_default();
        Ok(Notes {
            history: History::new(&data_dir, &root).with_clock(clock),
            root,
            settings: RwLock::new(Arc::new(settings)),
            data_dir,
            caches,
            clock,
            clients,
            given,
            app: std::env::current_exe()
                .ok()
                .and_then(|own| russmd_core::exporting::app_beside(&own)),
            file: None,
        })
    }

    pub fn settings(&self) -> Arc<Settings> {
        let held = self.settings.read();
        held.unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn settings_are(&self, settings: Settings) {
        let held = self.settings.write();
        *held.unwrap_or_else(PoisonError::into_inner) = Arc::new(settings);
    }

    /// The earlier versions, which are kept while the settings say so.
    pub fn history(&self) -> History {
        // A file that is not a note has none.
        let keeps = self.settings().keep_history && self.file.is_none();
        self.history.clone().keeping(keeps)
    }

    fn as_the_user<T>(&self, job: impl FnOnce() -> russmd_core::Result<T>) -> Result<T, String> {
        history::writing(&self.history(), By::You, job).map_err(|problem| problem.to_string())
    }

    /// What the app has been told of the folders. With none, or a file that cannot be read,
    /// they are as they come.
    pub fn folders(&self) -> Folders {
        Folders::load(&self.data_dir).unwrap_or_default()
    }

    /// Where the daily notes are, and what a new one begins from. The template is as it is
    /// in the file: it may have been moved a moment ago, from here or in the app.
    fn days(&self) -> daily::Days {
        let days = self.settings().days(&self.root);
        match Settings::load(&self.data_dir) {
            Ok(now) => daily::Days {
                folder: days.folder,
                ..now.days(&self.root)
            },
            Err(_) => days,
        }
    }

    /// The text of the ready-made template that is offered at `rel`, while it has no file.
    fn ready_made(&self, rel: &Path) -> Option<&'static str> {
        let text = self.settings().ready_made_at(&self.root, rel)?;
        let path = vault::resolve(&self.root, rel).ok()?;
        (!path.exists()).then_some(text)
    }

    /// Remembers which of the ready-made templates the user has their own of, so that one
    /// that is deleted does not come back.
    pub fn keep_own_templates(&self, library: &Library) -> Result<(), String> {
        let mut settings = Settings::clone(&self.settings());
        if self.file.is_some() || !settings.keep_own_templates(library) {
            return Ok(());
        }
        shared::change::<Settings>(&self.data_dir, |now| now.keep_own_templates(library))
            .map(|_| ())
            .map_err(|problem| problem.to_string())
    }

    /// Adds an entry to today's note. `None` when there was nothing but white space, as
    /// with the next two.
    pub fn add_entry(&self, text: &str) -> Result<Option<PathBuf>, String> {
        let days = self.days();
        self.as_the_user(|| daily::capture(&self.root, days, self.clock.now(), text))
    }

    /// Adds each line as a todo to today's note.
    pub fn add_todo(&self, text: &str) -> Result<Option<PathBuf>, String> {
        let days = self.days();
        self.as_the_user(|| todo::add(&self.root, days, self.clock.today(), text))
    }

    /// Makes a note in the Inbox.
    pub fn add_note(&self, title: &str, text: &str) -> Result<Option<PathBuf>, String> {
        self.as_the_user(|| daily::capture_to_inbox_titled(&self.root, title, text))
    }

    /// Makes a note in `folder`, from the template that its notes begin from if it has been
    /// given one, as the app does.
    pub fn add_note_in(
        &self,
        folder: &Path,
        title: &str,
        text: &str,
    ) -> Result<Option<PathBuf>, String> {
        let settings = self.settings();
        let begins = self
            .folders()
            .get(&self.root, folder)
            .and_then(|said| said.template.clone())
            .filter(|template| {
                template::is_template(settings.templates_folder(), template)
                    && (self.ready_made(template).is_some()
                        || vault::resolve(&self.root, template).is_ok_and(|file| file.is_file()))
            });
        let when = self.clock.now();
        self.as_the_user(|| match &begins {
            Some(template) => {
                template::create_titled(&self.root, template, folder, (title, text), when).map(Some)
            }
            None => daily::capture_in(&self.root, folder, title, text),
        })
    }

    /// Ticks or clears an item as it was listed. An error if the note has changed so that
    /// the item is no longer there. Gives back what was done, from which it can be taken back.
    pub fn tick(&self, rel: &Path, item: &Item, done: bool) -> Result<Option<Step>, String> {
        let name = if done {
            lang::common::mark_as_done()
        } else {
            lang::todos::mark_as_not_done()
        };
        self.change_todo(name, rel, |path| {
            let set = if self.file.is_some() {
                todo::set_outside
            } else {
                todo::set
            };
            set(path, &item.text, item.line, done, self.clock.today())
        })
    }

    /// Changes when an item is due, in the same way.
    pub fn plan(&self, rel: &Path, item: &Item, plan: Plan) -> Result<Option<Step>, String> {
        self.change_todo(plan.name(), rel, |path| {
            todo::set_plan(path, &item.text, item.line, plan, self.clock.today())
        })
    }

    /// Puts an item in another column of the board, in the same way.
    pub fn put_in_column(
        &self,
        rel: &Path,
        item: &Item,
        to: &Column,
    ) -> Result<Option<Step>, String> {
        self.change_todo(lang::todos::change_status(), rel, |path| {
            todo::set_column(path, &item.text, item.line, to, self.clock.today())
        })
    }

    /// Gives notes a status, as a column of their board does, or takes it away. What was
    /// changed is one step to take back, and what could not be is said.
    pub fn set_statuses(&self, notes: &[PathBuf], to: Option<&str>) -> (Option<Step>, Vec<String>) {
        let (mut changed, mut problems) = (Vec::new(), Vec::new());
        for rel in notes {
            let set = vault::resolve(&self.root, rel).and_then(|path| {
                history::writing(&self.history(), By::You, || {
                    note_board::set_status(&path, to)
                })
            });
            match set {
                Ok(lines) => changed.extend(lines.map(|lines| (rel.clone(), lines))),
                // Its whole path would hide why.
                Err(Error::Io { action, source, .. }) => {
                    let path = rel.clone();
                    let problem = Error::Io {
                        action,
                        path,
                        source,
                    };
                    problems.push(problem.to_string());
                }
                Err(problem) => problems.push(problem.to_string()),
            }
        }
        let name = lang::todos::change_status();
        let step = (!changed.is_empty()).then(|| Step::of_notes(name, changed));
        (step, problems)
    }

    fn change_todo(
        &self,
        name: &'static str,
        rel: &Path,
        change: impl FnOnce(&Path) -> russmd_core::Result<Option<Lines>>,
    ) -> Result<Option<Step>, String> {
        let path = vault::resolve(&self.root, rel).map_err(|problem| problem.to_string())?;
        history::writing(&self.history(), By::You, || change(&path))
            // What is done to a file from outside the notes is not kept for Undo.
            .map(|lines| {
                Some(Step::of_lines(
                    name,
                    rel,
                    lines.filter(|_| self.file.is_none())?,
                ))
            })
            .map_err(|problem| {
                // Which note it is has just been shown, and its whole path would hide the rest.
                let why = match &problem {
                    Error::Io { source, .. } => source.to_string(),
                    other => other.to_string(),
                };
                lang::command_line::that_todo_could_not_be_changed(&why)
            })
    }

    /// Makes the note a link asked for.
    pub fn make(&self, new: &NewNote) -> Result<PathBuf, String> {
        self.as_the_user(|| links::create(&self.root, new, &self.days()))
    }

    /// Makes a note in `folder` from a template.
    pub fn note_from(&self, template: &Path, folder: &Path) -> Result<PathBuf, String> {
        let when = self.clock.now();
        self.as_the_user(|| template::create(&self.root, template, folder, when))
            .map(|(rel, _)| rel)
    }

    /// Makes a template with this name, to be written.
    pub fn add_template(&self, name: &str) -> Result<PathBuf, String> {
        let settings = self.settings();
        let folder = Path::new(settings.templates_folder());
        self.as_the_user(|| template::create_template_called(&self.root, folder, name))
    }

    /// Makes a template of a note, which is not changed.
    pub fn template_of(&self, note: &Path) -> Result<PathBuf, String> {
        let settings = self.settings();
        let folder = settings.templates_folder();
        self.as_the_user(|| template::create_from_note(&self.root, folder, note))
    }

    /// Saves the web page whose address is in `typed`, with the rest of the words as the
    /// user's note about it. The page itself is not asked for anything: see [`Self::ask`].
    pub fn save_page(&self, typed: &str, folder: Option<&Path>) -> Result<SavedPage, String> {
        let (address, words) =
            link::from_words(typed).ok_or(lang::command_line::that_has_no_address_of_a())?;
        let settings = self.settings();
        let library =
            library::scan(&self.root, settings.places()).map_err(|problem| problem.to_string())?;
        if let Some(saved) = link::already(&library.links, &address) {
            return Ok(SavedPage {
                rel: saved.rel.clone(),
                address,
                already: true,
            });
        }
        let new = link::New {
            address: address.clone(),
            words,
            ..link::New::default()
        };
        let folder = folder.unwrap_or(Path::new(settings.links_folder()));
        let when = self.clock.now();
        let rel = self.as_the_user(|| link::create(&self.root, folder, &new, when))?;
        Ok(SavedPage {
            rel,
            address,
            already: false,
        })
    }

    /// Asks a page what it is, which waits for the site. `None` if it does not say, or is one
    /// that is not asked: on this Mac or its network, or with what looks like a key in its
    /// address.
    pub fn ask(address: &str, text: bool) -> Option<Clip> {
        clip::fetch_with(&clip::pasted(address)?, text).ok()
    }

    /// Puts what the page said in its link, which may give it another name. `None` if the
    /// link has gone.
    pub fn fill(&self, rel: &Path, clip: &Clip) -> Result<Option<PathBuf>, String> {
        self.as_the_user(|| link::fill(&self.root, rel, clip, self.clock.today()))
    }

    /// Where today's note is, whether it is there or not.
    pub fn today(&self) -> PathBuf {
        daily::rel(self.settings().daily_folder(), self.clock.today())
    }

    /// The text of a note, as its file holds it.
    pub fn read(&self, rel: &Path) -> Result<String, String> {
        vault::resolve(&self.root, rel)
            .and_then(|path| library::read_note(&path))
            .map_err(|problem| problem.to_string())
    }

    /// Reads the folder, and of the notes the ones that have changed since `before`.
    pub fn scan(&self, before: &Index) -> Result<Found, String> {
        let settings = self.settings();
        let library = match &self.file {
            Some(file) => outside::scan(self, &file.rel)?,
            None => library::scan(&self.root, settings.places())
                .map_err(|problem| problem.to_string())?,
        };
        let index = Arc::new(before.updated(&library));
        Ok(Found { library, index })
    }

    /// What the PDFs and pictures in the notes say, as far as the app has read them (the
    /// plan, section 3.34). Nothing while the setting for it is off.
    pub fn file_texts(&self) -> Texts {
        // As it is now: the terminal version may have been open since before it was changed.
        let on = Settings::load(&self.data_dir)
            .map_or(self.settings().search_files, |now| now.search_files);
        if on {
            file_text::kept(&self.caches, &self.root)
        } else {
            Texts::default()
        }
    }

    /// Makes the map of the notes for the Explore page, beginning with the places of the one
    /// `before`. One that can be looked at already is told of first, and `tell` says whether
    /// a better one is still wanted.
    pub fn map(
        &self,
        library: &Library,
        index: &Index,
        before: &Map,
        tell: impl FnMut(Map) -> bool,
    ) -> Map {
        Map::progressive(library, index, before, &self.caches, tell)
    }

    /// The folder that changes when the app has read another file.
    pub fn file_texts_folder(&self) -> PathBuf {
        file_text::folder(&self.caches, &self.root)
    }

    /// The text of a note that is to be written in. The note of a day is made if it is not
    /// there. A ready-made template is not: its first change does that.
    pub fn to_write_in(&self, rel: &Path) -> Result<String, String> {
        if self.file.is_none()
            && let Some(text) = self.ready_made(rel)
        {
            return Ok(text.to_owned());
        }
        let days = self.days();
        if self.file.is_none()
            && let Some(day) = library::daily_date(&days.folder, rel)
            && rel == daily::rel(&days.folder, day)
        {
            self.as_the_user(|| daily::ensure(&self.root, days, day))?;
        }
        self.read(rel)
    }

    /// Asks the site what the video or the page at an address in a note is, for its card.
    /// `None` if it does not say. It blocks, and nothing is written.
    pub fn look_up(link: &Link) -> Option<Clip> {
        clip::fetch(link).ok()
    }

    /// Saves the picture of a card for the note at `rel`, and gives back its markdown.
    pub fn make_card(&self, rel: &Path, link: &Link, clip: &Clip) -> Result<String, String> {
        let added = clip.save(&self.root, self.clock.today());
        let added = added.map_err(|problem| problem.to_string())?;
        Ok(clip.markdown(link, rel, added.as_ref().map(|added| added.rel.as_path())))
    }

    /// Reads HTML that was copied, as markdown. The pictures that came with it are saved for
    /// the note at `rel`, and are left out where there is no such note.
    pub fn read_pasted(&self, html: &str, rel: Option<&Path>) -> Option<Pasted> {
        let keep = rel.map(|rel| self.keep_for(rel));
        let mut pasted = pasted::read(html, keep.as_ref(), |_| {})?;
        // One by itself has nowhere else to be pasted from in a terminal.
        pasted.keep_held(|picture| {
            let keep = keep.as_ref()?;
            let added = picture.save(&keep.root, keep.today, &keep.stamp).ok()?;
            Some(images::address(&keep.note, &added.rel))
        });
        Some(pasted)
    }

    fn keep_for(&self, rel: &Path) -> Keep {
        Keep {
            root: self.root.clone(),
            note: rel.to_path_buf(),
            today: self.clock.today(),
            stamp: self.clock.stamp(),
        }
    }

    /// Fetches the pictures of a paste and saves them. Gives those that are there now, and how
    /// many are not.
    pub fn save_pictures(&self, rel: &Path, pictures: &[Picture]) -> (pasted::Saved, usize) {
        let (saved, failed) = pasted::save_all(pictures, &self.keep_for(rel));
        (saved, failed.len())
    }

    /// Puts the pictures' new addresses in a note that was closed before they had arrived. One
    /// that has gone since has no need of them.
    pub fn put_pictures(
        &self,
        rel: &Path,
        near: usize,
        saved: &pasted::Saved,
    ) -> Result<(), String> {
        if !self.root.join(rel).is_file() {
            return Ok(());
        }
        self.as_the_user(|| pasted::swap_in_file(&self.root, rel, near, saved))
            .map(|_| ())
    }

    /// Puts a card where its address is in the note at `rel`, and gives back where the note
    /// is now: one that was named for the address is named for the card. `None` if the
    /// address is not there any more.
    pub fn put_card(
        &self,
        rel: &Path,
        link: &Link,
        clip: &Clip,
    ) -> Result<Option<PathBuf>, String> {
        self.as_the_user(|| clip.put_in_file(link, &self.root, rel, self.clock.today()))
    }

    /// Saves a note that held `expected` when it was last read or written, and gives back
    /// where. If something else has changed it since, it is left as it is, and `contents`
    /// goes beside it, as the app has it (the plan, section 3.6).
    pub fn save(&self, rel: &Path, contents: &str, expected: &str) -> Result<PathBuf, String> {
        let path = vault::resolve(&self.root, rel).map_err(|problem| problem.to_string())?;
        let saved = self.as_the_user(|| vault::save_note(&path, contents, Some(expected)))?;
        match saved {
            Saved::Written => Ok(rel.to_path_buf()),
            Saved::Changed { .. } => self.as_the_user(|| {
                vault::save_conflict_copy(&self.root, rel, contents, self.clock.now())
            }),
        }
    }

    /// Runs `job`, which hands the note at `rel` to another program, and keeps what the
    /// note said before if that changed it.
    pub fn while_edited<T>(&self, rel: &Path, job: impl FnOnce(&Path) -> T) -> Result<T, String> {
        let path = vault::resolve(&self.root, rel).map_err(|problem| problem.to_string())?;
        if self.file.is_none() && rel == self.today() {
            daily::ensure(&self.root, self.days(), self.clock.today())
                .map_err(|problem| problem.to_string())?;
        }
        let before = library::read_note(&path).map_err(|problem| problem.to_string())?;
        let done = job(&path);
        let changed = library::read_note(&path).is_ok_and(|after| after != before);
        if changed && self.file.is_none() {
            self.history()
                .keep(rel, &before, Some(By::You))
                .map_err(|problem| problem.to_string())?;
        }
        Ok(done)
    }

    /// What went wrong with keeping an earlier version, if anything did. It never stops a
    /// note being written.
    pub fn trouble(&self) -> Option<String> {
        self.history.trouble().map(|problem| problem.to_string())
    }
}

impl Found {
    pub fn todos(&self, notes: &Notes) -> Vec<Group> {
        self.index.todos(&self.library, notes.settings().places())
    }

    /// The note `named` names: by its path in the notes folder, or as a wiki link does.
    pub fn note(&self, named: &str) -> Option<PathBuf> {
        let named = named.trim();
        if named.is_empty() {
            return None;
        }
        let rel = Path::new(named);
        if self.library.note_at(rel).is_some() {
            return Some(rel.to_path_buf());
        }
        self.index
            .names()
            .resolve(Path::new(""), named)
            .map(Path::to_path_buf)
    }
}

/// The words of `typed`, for [`holds`].
pub fn words(typed: &str) -> Vec<String> {
    typed.split_whitespace().map(str::to_lowercase).collect()
}

/// Whether an item holds every one of the words, whatever their case.
pub fn holds(item: &Item, words: &[String]) -> bool {
    let shown = item.shown.to_lowercase();
    words.iter().all(|word| shown.contains(word.as_str()))
}

/// A path in the notes folder as a person writes it.
pub fn shown(rel: &Path) -> String {
    clean(&rel.to_string_lossy())
}

/// `text` without what a terminal would act on. A note can hold text from anywhere, and an
/// escape sequence in it could move the caret, change the window's title or worse.
pub fn clean(text: &str) -> String {
    text.chars()
        .filter_map(|character| match character {
            '\t' | '\n' => Some(' '),
            other if other.is_control() || is_direction(other) => None,
            other => Some(other),
        })
        .collect()
}

/// The marks that turn the direction of text round, which can make a line read as
/// something it is not.
pub fn is_direction(character: char) -> bool {
    matches!(character, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_terminal_acts_on_is_taken_out() {
        assert_eq!(clean("a\u{1b}[31mb\u{7}\tc\u{9b}d"), "a[31mb cd");
        assert_eq!(clean("caf\u{e9} \u{1f389}"), "caf\u{e9} \u{1f389}");
        assert_eq!(clean("a\u{202e}b"), "ab");
    }

    #[test]
    fn an_item_is_found_by_words_in_any_order_and_case() {
        let item = Item::saying(1, false, "Call the **Plumber** back".to_owned());
        assert!(holds(&item, &words("plumber CALL")));
        assert!(!holds(&item, &words("plumber tomorrow")));
    }

    #[test]
    #[allow(clippy::unwrap_used)]
    fn a_folder_that_is_given_from_here_is_known_by_its_whole_path() {
        let data = tempfile::tempdir().unwrap();
        let places = Places {
            notes: Some("src".into()),
            data_dir: Some(data.path().to_path_buf()),
            clients_home: None,
            now: None,
        };
        // The app looks for the pins and the colours of a folder under this.
        let notes = Notes::open(places).unwrap();
        assert_eq!(notes.root, std::env::current_dir().unwrap().join("src"));
    }
}

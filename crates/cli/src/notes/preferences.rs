//! What Settings has to look up, and what it does besides changing a setting (the plan,
//! section 3.12).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use russmd_core::activity::{self, Entry};
use russmd_core::clients::{Places, Server, State};
use russmd_core::connecting::{self, Client, Pending};
use russmd_core::dates::Date;
use russmd_core::file_text::{self, Store};
use russmd_core::index::Index;
use russmd_core::locations::{self, Location};
use russmd_core::theme::{self, Themes};
use russmd_core::update::{self, Install};
use russmd_core::{assistant, template};

use super::{Notes, Setting};

/// What Settings shows that is not among the settings, as it was when it was looked at.
pub struct Facts {
    pub themes: Themes,
    /// The bytes that the earlier versions of notes take.
    pub history: u64,
    /// The PDFs and pictures there are, how many of them the app has read, and the bytes
    /// that what they say takes.
    pub files: (usize, usize, u64),
    /// What assistants have changed, by the day.
    pub changes: BTreeMap<Date, Vec<Entry>>,
    /// Whether the note for assistants is there.
    pub instructions: bool,
    /// How an assistant's app is to start the server, if that is here.
    pub server: Option<Server>,
    /// Whether each of them starts it, and whether that can be changed from here.
    pub clients: [(Client, State, bool); 2],
    /// Where a notes folder can be.
    pub locations: Vec<Location>,
    pub home: PathBuf,
    /// Where the app keeps the settings, and what it can make again.
    pub data_dir: PathBuf,
    pub caches: PathBuf,
    /// How the app was installed, which says who looks for a new release.
    pub install: Install,
}

/// Where the apps of assistants are looked for. One that is tried out, with folders of its
/// own or as a development build, never comes near those that the user has.
pub(super) fn clients(given: Option<PathBuf>, own_data: bool, data_dir: &Path) -> Places {
    match given {
        Some(folder) => Places::under(&folder),
        None if cfg!(debug_assertions) || own_data => Places::under(&data_dir.join("clients")),
        None => Places::of_this_mac(&home(), std::env::var("PATH").ok().as_deref()),
    }
}

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default()
}

/// This program, where it is: what a shell runs is a link to it.
fn program() -> Option<PathBuf> {
    std::env::current_exe().ok()?.canonicalize().ok()
}

fn said(problem: russmd_core::Error) -> String {
    problem.to_string()
}

impl Notes {
    /// Looks at everything that Settings shows. `index` is of the notes as they were last
    /// read.
    pub fn facts(&self, index: &Index) -> Facts {
        let settings = self.settings();
        let files = if settings.search_files {
            let store = Store::open(&self.caches, &self.root);
            let survey = store.survey(&file_text::wanted(index));
            let read = survey.files.saturating_sub(survey.to_read.len());
            (survey.files, read, store.takes())
        } else {
            (0, 0, 0)
        };
        let listed = activity::recent(&self.data_dir, usize::MAX).unwrap_or_default();
        let server = self.server();
        let instructions = assistant::instructions_rel(settings.ai_folder());
        let prefixes = update::BREW_PREFIXES.map(Path::new);
        let home = home();
        Facts {
            themes: Themes::with_folder(&theme::themes_folder(&self.data_dir)),
            history: self.history.size(),
            files,
            changes: activity::by_day(listed),
            instructions: self.root.join(instructions).is_file(),
            clients: Client::ALL.map(|client| {
                let state = client.state(&self.clients, server.as_ref());
                (client, state, client.can_change(&self.clients))
            }),
            server,
            locations: locations::detect(&home),
            home,
            data_dir: self.data_dir.clone(),
            caches: self.caches.clone(),
            install: program().map_or(Install::NotInstalled, |program| {
                update::install_kind(&program, &prefixes)
            }),
        }
    }

    /// How an assistant's app is to start the server: with the folders that this run was
    /// given, so that one that is tried out connects a server for the same sample.
    fn server(&self) -> Option<Server> {
        Some(Server {
            command: Server::beside(&program()?)?,
            args: self.given.clone(),
        })
    }

    /// Works out what connecting an assistant's app would change, or disconnecting it.
    pub fn propose(&self, client: Client, connect: bool) -> Result<Option<Pending>, String> {
        connecting::propose(client, connect, &self.clients, self.server().as_ref())
    }

    /// Makes that change, and says what was done.
    pub fn connect(&self, pending: &Pending) -> Result<String, String> {
        pending.make(&self.data_dir, &self.clock.stamp())
    }

    /// Makes the note for assistants if it is not there, and gives back where it is.
    pub fn instructions(&self) -> Result<PathBuf, String> {
        let settings = self.settings();
        let (folder, daily) = (settings.ai_folder(), settings.daily_folder());
        assistant::ensure_instructions(&self.root, folder, daily).map_err(said)?;
        Ok(assistant::instructions_rel(folder))
    }

    /// Makes a template of the app's own daily note, and begins the daily notes from it.
    pub fn daily_template(&self) -> Result<PathBuf, String> {
        let folder = self.settings().templates_folder().to_owned();
        let made = self.as_the_user(|| template::create_daily_template(&self.root, &folder))?;
        let within = made.strip_prefix(&folder).unwrap_or(&made).to_path_buf();
        self.set(&Setting::changed(&self.settings(), |settings| {
            settings.daily_template = Some(within);
        }))?;
        Ok(made)
    }

    /// The folder for the user's own themes, which is made if it is not there.
    pub fn themes_folder(&self) -> Result<PathBuf, String> {
        theme::ensure_themes_folder(&self.data_dir).map_err(said)
    }

    /// Makes `folder` the notes folder, for the app too. It is made if it is not there, and
    /// nothing is moved to it.
    pub fn use_folder(&self, folder: &Path) -> Result<(), String> {
        locations::prepare(folder).map_err(said)?;
        std::fs::read_dir(folder).map_err(|problem| problem.to_string())?;
        self.set(&Setting::changed(&self.settings(), |settings| {
            settings.notes_folder = Some(folder.to_path_buf());
        }))
        .map(|_| ())
    }
}

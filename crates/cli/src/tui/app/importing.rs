//! Bringing in notes from Bear, and links from a browser or Raindrop (the plan, sections 3.20
//! and 3.31): the app's window for it, as a box. It asks for the file first, in place of the
//! app's open panel. What is said of an import is `core::importing`'s, for the app too.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use russmd_core::importing::{self, Choices, Done, Found, Kind, Switch};
use russmd_core::preferences::sentence;

use super::{App, Ask, Column, Input, Place};
use crate::notes::files_typed;

pub struct Import {
    pub kind: Kind,
    pub stage: Stage,
    /// The name of what was chosen, and the folder that it goes in.
    pub name: String,
    pub folder: String,
    pub choices: Choices,
    /// Which of the switches the keys are on.
    pub at: usize,
    /// The first of the lines that is in view, and how many there are and fit.
    pub top: usize,
    pub lines: (usize, usize),
    /// It has been put away while it goes on.
    hidden: bool,
}

pub enum Stage {
    /// Its path is being typed.
    Asking(Input),
    Reading,
    /// What was chosen could not be read, and why.
    Failed(String),
    Ready(Box<Found>),
    Writing {
        written: usize,
        of: usize,
    },
    Done(Done),
}

impl Import {
    fn new(kind: Kind) -> Import {
        Import {
            kind,
            stage: Stage::Asking(Input::default()),
            name: String::new(),
            folder: String::new(),
            choices: Choices::default(),
            at: 0,
            top: 0,
            lines: (0, 0),
            hidden: false,
        }
    }

    pub fn switches(&self) -> Vec<Switch> {
        match &self.stage {
            Stage::Ready(found) => found.switches(),
            _ => Vec::new(),
        }
    }

    /// Whether `↩` does anything.
    pub fn can_go_on(&self) -> bool {
        match &self.stage {
            Stage::Asking(input) => !input.text().trim().is_empty(),
            Stage::Ready(found) => found.count(self.choices) > 0,
            Stage::Failed(_) | Stage::Done(_) => true,
            Stage::Reading | Stage::Writing { .. } => false,
        }
    }

    /// Whether a click beside it loses nothing.
    fn is_untouched(&self) -> bool {
        !matches!(&self.stage, Stage::Asking(input) if !input.text().is_empty())
    }

    fn scroll(&mut self, by: isize) {
        let (all, fit) = self.lines;
        let last = all.saturating_sub(fit);
        self.top = self.top.saturating_add_signed(by).min(last);
    }

    /// Goes through the switches, and then on through what is under them.
    fn move_by(&mut self, by: isize) {
        let last = self.switches().len().saturating_sub(1);
        if by > 0 && self.at < last {
            self.at += 1;
        } else if by < 0 && self.top == 0 {
            self.at = self.at.saturating_sub(1);
        } else {
            self.scroll(by);
        }
    }

    fn turn(&mut self, at: usize) {
        if let Some(switch) = self.switches().get(at).copied() {
            self.at = at;
            self.choices.set(switch, !self.choices.is_on(switch));
        }
    }
}

impl App {
    /// The box, while it is up.
    pub fn import_box(&self) -> Option<&Import> {
        self.importing.as_ref().filter(|import| !import.hidden)
    }

    /// Asks for what is to be imported. One that is being written is brought back instead.
    pub(super) fn begin_import(&mut self, kind: Kind) {
        match &mut self.importing {
            Some(import) if matches!(import.stage, Stage::Writing { .. }) => import.hidden = false,
            importing => *importing = Some(Import::new(kind)),
        }
    }

    /// Puts it away. An import that is being written goes on.
    pub(super) fn close_import(&mut self) {
        match &mut self.importing {
            Some(import) if matches!(import.stage, Stage::Writing { .. }) => import.hidden = true,
            importing => *importing = None,
        }
    }

    pub(super) fn import_key(&mut self, key: KeyEvent) -> Option<Ask> {
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        let import = self.importing.as_mut()?;
        let page = isize::try_from(import.lines.1).unwrap_or(1).max(1);
        let at = import.at;
        match key.code {
            KeyCode::Esc => self.close_import(),
            KeyCode::Char('c') if control => self.close_import(),
            KeyCode::Enter => return self.go_on_with_import(),
            code => match &mut import.stage {
                Stage::Asking(input) => {
                    input.key(key);
                }
                _ => match code {
                    KeyCode::Down | KeyCode::Char('j') | KeyCode::Tab => import.move_by(1),
                    KeyCode::Up | KeyCode::Char('k') | KeyCode::BackTab => import.move_by(-1),
                    KeyCode::PageDown => import.scroll(page),
                    KeyCode::PageUp => import.scroll(-page),
                    KeyCode::Char(' ') | KeyCode::Left | KeyCode::Right => import.turn(at),
                    _ => {}
                },
            },
        }
        None
    }

    /// A file that is dropped on a terminal comes as its path.
    pub(super) fn import_paste(&mut self, text: &str) {
        if let Some(Import {
            stage: Stage::Asking(input),
            ..
        }) = &mut self.importing
        {
            input.insert(&text.replace(['\n', '\r'], " "));
        }
    }

    pub(super) fn import_wheel(&mut self, by: isize) {
        if let Some(import) = &mut self.importing {
            import.scroll(by);
        }
    }

    pub(super) fn turn_import_switch(&mut self, at: usize) {
        if let Some(import) = &mut self.importing {
            import.turn(at);
        }
    }

    /// A click beside the box.
    pub(super) fn click_beside_import(&mut self) {
        if self.import_box().is_some_and(Import::is_untouched) {
            self.close_import();
        }
    }

    /// Does what the button in the box says.
    pub(super) fn go_on_with_import(&mut self) -> Option<Ask> {
        let import = self.importing.as_mut()?;
        if !import.can_go_on() {
            return None;
        }
        match &import.stage {
            Stage::Asking(input) => {
                let home = std::env::home_dir();
                let mut paths = files_typed(&input.text(), home.as_deref());
                if !import.kind.takes_several() {
                    paths.truncate(1);
                }
                import.name = importing::name_of(&paths);
                import.stage = Stage::Reading;
                let kind = import.kind;
                Some(Ask::ReadImport { kind, paths })
            }
            Stage::Failed(_) => {
                self.importing = Some(Import::new(import.kind));
                None
            }
            Stage::Ready(_) => Some(Ask::Import),
            Stage::Done(done) => {
                let place = match done {
                    Done::Bear(done) => Place::Folder(done.folder.clone()),
                    Done::Links(_) => Place::Links,
                };
                (self.importing, self.panes) = (None, None);
                self.go(place, Column::List);
                None
            }
            Stage::Reading | Stage::Writing { .. } => None,
        }
    }

    /// What was read. It may have been put away since, or something else be asked for.
    pub(super) fn import_read(&mut self, found: Result<Box<Found>, String>, folder: String) {
        if let Some(import) = &mut self.importing
            && matches!(import.stage, Stage::Reading)
        {
            import.folder = folder;
            import.stage = match found {
                Ok(found) if found.kind() != import.kind => return,
                Ok(found) => Stage::Ready(found),
                Err(problem) => Stage::Failed(sentence(&problem)),
            };
        }
    }

    /// Hands over what is to be written, and shows how far that is from now on.
    pub fn import_to_write(&mut self) -> Option<(Box<Found>, Choices)> {
        let import = self.importing.as_mut()?;
        let choices = import.choices;
        let of = match &import.stage {
            Stage::Ready(found) => found.count(choices),
            _ => return None,
        };
        let writing = Stage::Writing { written: 0, of };
        match std::mem::replace(&mut import.stage, writing) {
            Stage::Ready(found) => Some((found, choices)),
            _ => None,
        }
    }

    pub(super) fn import_written(&mut self, count: usize) {
        if let Some(Import {
            stage: Stage::Writing { written, .. },
            ..
        }) = &mut self.importing
        {
            *written = count;
        }
    }

    /// It is done. When the box has been put away, the foot says so.
    pub(super) fn imported(&mut self, done: Result<Done, String>) {
        let Some(import) = &mut self.importing else {
            return;
        };
        if !import.hidden {
            (import.at, import.top) = (0, 0);
            import.stage = match done {
                Ok(done) => Stage::Done(done),
                Err(problem) => Stage::Failed(sentence(&problem)),
            };
            return;
        }
        let folder = std::mem::take(&mut import.folder);
        self.importing = None;
        match done {
            Ok(done) => {
                let problems = done.problems();
                let mut said = format!("{}. {}", done.title(), done.place(&folder));
                for problem in &problems {
                    said = format!("{said}. {problem}");
                }
                self.say(said, !problems.is_empty());
            }
            Err(problem) => self.say(sentence(&problem), true),
        }
    }
}

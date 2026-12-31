//! What the app and the terminal version both keep in the app's data folder: the settings,
//! the pinned notes, what folders have been given, what is folded, which links are dead and
//! which files have been opened from outside the notes (the plan, section 3.30).
//!
//! Each file is read whole and written whole, and the app has a copy of its own in memory.
//! Two programs that did only that would each undo what the other had changed. So nothing
//! is written over a file without looking at what it holds now: [`change`] reads, changes
//! and writes in one go, and [`save`] puts in the file only what is different from what the
//! writer last knew of it. [`Held`] is a program's knowledge of the file, by which its copy
//! takes in what another program wrote and keeps what it has changed itself.

use std::fs::{File, TryLockError};
use std::path::Path;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::folders::Folders;
use crate::folds::Folds;
use crate::pins::Pins;
use crate::reach::Checks;
use crate::recent::Recent;
use crate::settings::Settings;
use crate::{Error, Result};

/// The file that is locked while one of the others is read and written.
const LOCK: &str = ".lock";
/// How long another program is waited for. It needs a few milliseconds, and one that hangs
/// must not keep this one from saving.
///
/// A test is about what the lock does, and on a busy Mac three writers can keep a
/// fourth waiting for longer than that.
const WAIT_AT_MOST: Duration = Duration::from_secs(if cfg!(test) { 60 } else { 1 });
const LOOK_AGAIN: Duration = Duration::from_millis(5);

/// A file in the data folder that both programs write.
pub trait State: Serialize + DeserializeOwned + Clone + Default + PartialEq {
    fn load(dir: &Path) -> Result<Self>;
    fn save(&self, dir: &Path) -> Result<()>;
}

macro_rules! state {
    ($($kind:ty),*) => {$(
        impl State for $kind {
            fn load(dir: &Path) -> Result<Self> {
                <$kind>::load(dir)
            }
            fn save(&self, dir: &Path) -> Result<()> {
                <$kind>::save(self, dir)
            }
        }
    )*};
}

state!(Checks, Folders, Folds, Pins, Recent, Settings);

/// Holds the lock until it is dropped. Without one, as on a disk that has no locks, the
/// file is still read just before it is written.
fn lock(dir: &Path) -> Option<File> {
    std::fs::create_dir_all(dir).ok()?;
    let file = File::create(dir.join(LOCK)).ok()?;
    let until = Instant::now() + WAIT_AT_MOST;
    loop {
        match file.try_lock() {
            Ok(()) => return Some(file),
            Err(TryLockError::WouldBlock) if Instant::now() < until => {
                std::thread::sleep(LOOK_AGAIN);
            }
            Err(_) => return None,
        }
    }
}

/// Changes the file in `dir` as it is now. `change` says whether it changed anything; if it
/// did not, nothing is written. Gives back what the file holds. It blocks.
pub fn change<T: State>(dir: &Path, change: impl FnOnce(&mut T) -> bool) -> Result<T> {
    let _lock = lock(dir);
    let mut state = T::load(dir)?;
    if change(&mut state) {
        state.save(dir)?;
    }
    Ok(state)
}

/// Puts in the file in `dir` what is different in `mine` from `known`, which is what the
/// file held when it was last read or written here. Gives back what it holds then. It
/// blocks.
///
/// A file that cannot be understood is replaced, as it always has been.
pub fn save<T: State>(dir: &Path, known: &T, mine: &T) -> Result<T> {
    let _lock = lock(dir);
    let state = match T::load(dir) {
        Ok(theirs) => joined(known, mine, &theirs),
        Err(Error::Format { .. }) => mine.clone(),
        Err(error) => return Err(error),
    };
    state.save(dir)?;
    Ok(state)
}

/// `theirs`, with what `mine` has changed since both were `known`. Where both have changed
/// the same thing it is as in `mine`.
pub fn joined<T: State>(known: &T, mine: &T, theirs: &T) -> T {
    if theirs == known {
        return mine.clone();
    }
    let value = |state: &T| serde_json::to_value(state).ok();
    let (Some(known), Some(mine_value), Some(theirs)) = (value(known), value(mine), value(theirs))
    else {
        return mine.clone();
    };
    join(Some(&known), Some(&mine_value), Some(&theirs))
        .and_then(|joined| serde_json::from_value(joined).ok())
        .unwrap_or_else(|| mine.clone())
}

fn join(known: Option<&Value>, mine: Option<&Value>, theirs: Option<&Value>) -> Option<Value> {
    if mine == known {
        return theirs.cloned();
    }
    if theirs == known {
        return mine.cloned();
    }
    let (Some(mine), Some(theirs)) = (mine, theirs) else {
        return mine.cloned();
    };
    match (mine, theirs) {
        (Value::Object(mine), Value::Object(theirs)) => {
            let nothing = Map::new();
            let known = known.and_then(Value::as_object).unwrap_or(&nothing);
            let mut out = Map::new();
            for key in theirs.keys().chain(mine.keys()) {
                if out.contains_key(key) {
                    continue;
                }
                if let Some(value) = join(known.get(key), mine.get(key), theirs.get(key)) {
                    out.insert(key.clone(), value);
                }
            }
            Some(Value::Object(out))
        }
        // A set, such as the pinned notes: what was added and taken out is, in theirs.
        (Value::Array(mine), Value::Array(theirs))
            if mine.iter().chain(theirs).all(Value::is_string) =>
        {
            let nothing = Vec::new();
            let known = known.and_then(Value::as_array).unwrap_or(&nothing);
            let mut out: Vec<Value> = theirs
                .iter()
                .filter(|item| mine.contains(item) || !known.contains(item))
                .cloned()
                .collect();
            for item in mine {
                if !known.contains(item) && !out.contains(item) {
                    out.push(item.clone());
                }
            }
            Some(Value::Array(out))
        }
        _ => Some(mine.clone()),
    }
}

/// What a program knows a file to hold, beside the copy that it draws from and changes.
#[derive(Clone, Debug)]
pub struct Held<T> {
    known: T,
}

impl<T: State> Held<T> {
    /// The file has just been read, and `known` was in it.
    pub fn new(known: T) -> Held<T> {
        Held { known }
    }

    /// What to give [`save`] beside the copy.
    pub fn known(&self) -> &T {
        &self.known
    }

    /// The copy was saved as it was in `sent`, and the file holds `holds` now. What has been
    /// changed in `copy` since then stays. Says whether it brought anything new.
    pub fn saved(&mut self, copy: &mut T, sent: &T, holds: T) -> bool {
        let now = joined(sent, copy, &holds);
        self.known = holds;
        let new = now != *copy;
        *copy = now;
        new
    }

    /// The file was read again and holds `holds`. The same is done, and said.
    pub fn found(&mut self, copy: &mut T, holds: T) -> bool {
        let known = std::mem::replace(&mut self.known, holds.clone());
        let now = joined(&known, copy, &holds);
        let new = now != *copy;
        *copy = now;
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Outcome = std::result::Result<(), Box<dyn std::error::Error>>;

    fn pins(notes: &[&str]) -> Pins {
        let mut pins = Pins::default();
        for note in notes {
            pins.set(Path::new("/notes"), Path::new(note), true);
        }
        pins
    }

    #[test]
    fn what_two_programs_change_is_all_kept() -> Outcome {
        let dir = tempfile::tempdir()?;
        let first = Settings::default();
        first.save(dir.path())?;
        // The app turns spelling off, and does not know that something else kept a search.
        let mut mine = first.clone();
        mine.spell_check = false;
        change::<Settings>(dir.path(), |settings| {
            settings.keep_search("Work", "#work");
            settings.show_done_todos = true;
            true
        })?;
        let holds = save(dir.path(), &first, &mine)?;
        assert!(!holds.spell_check && holds.show_done_todos);
        assert_eq!(holds.searches.len(), 1);
        assert_eq!(Settings::load(dir.path())?, holds);
        // What both changed is as the one who saves has it.
        let mut mine = holds.clone();
        mine.set_text_size(20);
        change::<Settings>(dir.path(), |settings| {
            settings.set_text_size(14);
            true
        })?;
        assert_eq!(save(dir.path(), &holds, &mine)?.text_size(), 20);
        Ok(())
    }

    #[test]
    fn a_pin_that_is_added_and_one_that_is_taken_out_meet() {
        let known = pins(&["A.md", "B.md"]);
        let mine = pins(&["B.md", "C.md"]);
        let theirs = pins(&["A.md", "B.md", "D.md"]);
        assert_eq!(
            joined(&known, &mine, &theirs),
            pins(&["B.md", "C.md", "D.md"])
        );
        // One that they took out does not come back because it is still here.
        assert_eq!(joined(&known, &known, &pins(&["B.md"])), pins(&["B.md"]));
    }

    #[test]
    fn a_folder_that_has_moved_takes_nothing_of_the_others_with_it() {
        use crate::folders::Details;
        let root = Path::new("/notes");
        let given = |text: &str| Details::new(None, text);
        let mut known = Folders::default();
        known.set(root, Path::new("Work"), given("Work"));
        let mut mine = known.clone();
        mine.moved(root, Path::new("Work"), Path::new("Jobs"));
        let mut theirs = known.clone();
        theirs.set(root, Path::new("Home"), given("Home"));
        let both = joined(&known, &mine, &theirs);
        assert!(both.get(root, Path::new("Work")).is_none());
        assert!(both.get(root, Path::new("Jobs")).is_some());
        assert!(both.get(root, Path::new("Home")).is_some());
    }

    #[test]
    fn a_change_that_is_turned_back_while_it_is_saved_stays_turned_back() {
        let none = pins(&[]);
        let mut held = Held::new(none.clone());
        // Pinned, and unpinned again before that was written.
        let sent = pins(&["A.md"]);
        let mut copy = none.clone();
        assert!(!held.saved(&mut copy, &sent, sent.clone()));
        assert_eq!(copy, none);
        // What is to be written next takes it out of the file.
        assert_eq!(joined(held.known(), &copy, &sent), none);
    }

    #[test]
    fn what_another_program_wrote_is_taken_in_beside_what_is_not_saved() {
        let mut held = Held::new(pins(&["A.md"]));
        let mut copy = pins(&["A.md", "Mine.md"]);
        assert!(held.found(&mut copy, pins(&["A.md", "Theirs.md"])));
        assert_eq!(copy, pins(&["A.md", "Mine.md", "Theirs.md"]));
        // The same again is nothing new.
        assert!(!held.found(&mut copy, pins(&["A.md", "Theirs.md"])));
    }

    #[test]
    fn many_at_once_lose_nothing() -> Outcome {
        let dir = tempfile::tempdir()?;
        std::thread::scope(|scope| {
            for writer in 0..4 {
                let dir = dir.path();
                scope.spawn(move || {
                    for note in 0..10 {
                        let note = format!("{writer}-{note}.md");
                        let _ = change::<Pins>(dir, |pins| {
                            pins.set(Path::new("/notes"), Path::new(&note), true)
                        });
                    }
                });
            }
        });
        let pins = Pins::load(dir.path())?;
        assert_eq!(pins.at(Path::new("/notes"), Path::new("")).len(), 40);
        Ok(())
    }

    #[test]
    fn a_file_that_cannot_be_understood_is_replaced_and_not_changed() -> Outcome {
        let dir = tempfile::tempdir()?;
        std::fs::write(Pins::file(dir.path()), "not json")?;
        assert!(change::<Pins>(dir.path(), |_| true).is_err());
        assert_eq!(std::fs::read_to_string(Pins::file(dir.path()))?, "not json");
        let mine = pins(&["A.md"]);
        assert_eq!(save(dir.path(), &Pins::default(), &mine)?, mine);
        Ok(())
    }
}

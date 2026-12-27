//! Bringing in notes and links from elsewhere, as the app does (the plan, sections 3.20 and
//! 3.31).

use std::path::PathBuf;

use russmd_core::importing::{self, Choices, Done, Found, Kind};

use super::Notes;

impl Notes {
    /// Reads what was chosen, with the folder that it would go in. Nothing is written.
    pub fn read_import(
        &self,
        kind: Kind,
        paths: &[PathBuf],
    ) -> (Result<Box<Found>, String>, String) {
        let (found, folder) = importing::read(kind, paths, &self.root, &self.settings());
        let found = found.map(Box::new).map_err(|problem| problem.to_string());
        (found, folder)
    }

    /// Writes it in the notes folder. `written` is told how many have been done after each.
    pub fn import(
        &self,
        found: Found,
        choices: Choices,
        written: &dyn Fn(usize),
    ) -> Result<Done, String> {
        let (settings, now) = (self.settings(), self.clock.now());
        let done = found.import(&self.root, &settings, choices, now, written);
        done.map_err(|problem| problem.to_string())
    }
}

//! Saved links: changing one, asking for the text of its page, and which of them are dead
//! (the plan, section 3.31).

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use russmd_core::article::{self, Why};
use russmd_core::library::{self, SavedLink};
use russmd_core::link::{self, Change};
use russmd_core::reach::{self, Answer, Checks, Tally};
use russmd_core::shared;

use super::Notes;

impl Notes {
    /// Changes a link, one thing after another. Gives back where it is then, since another
    /// title gives it another name, or `None` if it has gone.
    pub fn change_link(&self, rel: &Path, changes: &[Change]) -> Result<Option<PathBuf>, String> {
        let mut at = rel.to_path_buf();
        for change in changes {
            match self.as_the_user(|| link::change(&self.root, &at, change))? {
                Some(now) => at = now,
                None => return Ok(None),
            }
        }
        Ok(Some(at))
    }

    /// Asks a page for its text, which waits for the site.
    pub fn text_of_page(address: &str) -> Result<String, Why> {
        article::fetch(address).map(|page| page.text)
    }

    /// Asks each of these addresses whether it is still there, and tells of every answer.
    /// It waits for the sites.
    pub fn check(
        addresses: Vec<String>,
        stop: &AtomicBool,
        each: &(dyn Fn(String, Answer) + Sync),
    ) {
        reach::check(addresses, stop, each);
    }

    /// Which links are dead, as the last checks found. With a file that cannot be read none
    /// is known to be.
    pub fn checks(&self) -> Checks {
        Checks::load(&self.data_dir).unwrap_or_default()
    }

    /// Keeps what a check found, for the app too.
    pub fn keep_checks(&self, tally: &Tally) -> Result<Checks, String> {
        let library = library::scan(&self.root, self.settings().places())
            .map_err(|problem| problem.to_string())?;
        let is_saved = |address: &str| {
            let mut links = library.links.iter();
            links.any(|link: &SavedLink| link.page.address == address)
        };
        shared::change::<Checks>(&self.data_dir, |checks| {
            let before = checks.clone();
            checks.take(tally, self.clock.today(), is_saved);
            *checks != before
        })
        .map_err(|problem| problem.to_string())
    }
}

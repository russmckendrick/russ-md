//! Making a file outside the notes (the plan, section 3.30).
//!
//! A web page and a PDF are made by the app's own program, which sits beside this one, so
//! that they are the same whichever of the two is asked. A diagram and an image need nothing
//! that is not here.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use russmd_core::diagram::{self, DiagramTheme};
use russmd_core::exporting::{Answer, FLAG, Kind, LeftOut, Order};
use russmd_core::{APP_NAME, fs, lang, vault};

use super::Notes;
use crate::look;

impl Notes {
    /// Exports the note at `rel` to the file at `to`. It takes as long as macOS takes to lay
    /// out the pages, and nothing is written in the notes.
    pub fn export(&self, kind: Kind, rel: &Path, to: &Path, replaces: bool) -> Answer {
        let program = self
            .app
            .as_ref()
            .ok_or_else(|| lang::terminal::the_app_makes_the_exports(APP_NAME))?;
        let settings = self.settings();
        let order = Order {
            kind,
            root: self.root.clone(),
            rel: rel.to_path_buf(),
            text: self.read(rel)?,
            theme: look::theme_in_use(&settings, &self.data_dir),
            data_dir: self.data_dir.clone(),
            caches: self.caches.clone(),
            to: to.to_path_buf(),
            replaces,
        };
        let order = serde_json::to_vec(&order).map_err(|problem| problem.to_string())?;
        let failed =
            |problem: std::io::Error| lang::terminal::could_not_be_started(APP_NAME, &problem);
        let mut making = Command::new(program)
            .arg(FLAG)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            // The page is on the terminal.
            .stderr(Stdio::null())
            .spawn()
            .map_err(failed)?;
        // It reads the whole of it before it writes anything.
        let given = match making.stdin.take() {
            Some(mut asked) => asked.write_all(&order),
            None => Ok(()),
        };
        let made = making.wait_with_output().map_err(failed)?;
        given.map_err(failed)?;
        serde_json::from_slice::<Answer>(&made.stdout)
            .unwrap_or_else(|_| Err(lang::terminal::ended_with_an_error(APP_NAME)))
    }

    /// Draws a diagram and saves it as a picture, in the colours of the theme in use.
    pub fn save_diagram(&self, source: &str, to: &Path) -> Answer {
        let tokens = look::tokens_in_use(&self.settings(), &self.data_dir);
        let drawn = DiagramTheme::new(&tokens, look::DIAGRAM_FONT)
            .and_then(|theme| diagram::render(source, &theme))?;
        saved(fs::write_atomic(to, drawn.svg.as_bytes()))
    }

    /// Saves a copy of an image that is in the notes.
    pub fn copy_image(&self, rel: &Path, to: &Path) -> Answer {
        let from: PathBuf = vault::resolve(&self.root, rel).map_err(|why| why.to_string())?;
        saved(fs::copy_atomic(&from, to))
    }
}

fn saved(done: russmd_core::Result<()>) -> Answer {
    done.map(|()| LeftOut::default())
        .map_err(|problem| problem.to_string())
}

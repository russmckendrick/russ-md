//! The markdown files from outside the notes folder that have been opened, and those
//! whose windows are open (the plan, section 3.35).
//!
//! Both are kept in `outside.json` in the folder the app keeps its state in, never in the
//! notes folder and never beside the files. They are paths and places on the screen:
//! nothing of what a file says is in them.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::layout::Frame;
use crate::{Error, Result, lang};

const FILE_NAME: &str = "outside.json";

/// How many files Open Recent offers.
pub const MOST: usize = 10;

/// What a window was showing: the view, and how far down the file it was.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct View {
    /// The Read view, and not the editor. Which editor is a setting of the app's.
    pub reading: bool,
    /// The byte of the file that was at the top. A place in the text, so that it holds in
    /// another view and at another width.
    pub at: usize,
    /// How far into what starts there the top of the view was, in points.
    pub within: f32,
}

/// Each file with what the menu calls it: its name, and its folder too where another has
/// the same name.
pub fn labelled(files: &[PathBuf], home: &Path) -> Vec<(String, PathBuf)> {
    let name = |path: &Path| {
        path.file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string())
    };
    files
        .iter()
        .map(|path| {
            let own = name(path);
            let shared = files
                .iter()
                .any(|other| other != path && name(other) == own);
            let label = if shared {
                format!("{own} — {}", folder_shown(path, home))
            } else {
                own
            };
            (label, path.clone())
        })
        .collect()
}

/// The folder a file is in, with the home folder written `~`.
pub fn folder_shown(path: &Path, home: &Path) -> String {
    let folder = path.parent().unwrap_or(path);
    match folder.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => folder.display().to_string(),
    }
}

/// Whether `path` is on a drive that is not connected. macOS has a folder in `/Volumes`
/// for each drive and share, and takes it away when the drive goes.
pub fn is_away(path: &Path) -> bool {
    is_away_from(path, Path::new("/Volumes"))
}

fn is_away_from(path: &Path, volumes: &Path) -> bool {
    path.strip_prefix(volumes)
        .ok()
        .and_then(|rest| rest.components().next())
        .is_some_and(|drive| !volumes.join(drive).exists())
}

/// A window that is open on such a file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OpenWindow {
    pub path: PathBuf,
    /// Where it is and how big, once the window has said.
    #[serde(default)]
    pub frame: Option<Frame>,
    /// What it was showing when the app was last quit.
    #[serde(default)]
    pub view: Option<View>,
}

/// The files opened and the windows open.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Recent {
    /// The files last opened, the latest first.
    files: Vec<PathBuf>,
    /// The windows that are open, in the order they were last in front.
    windows: Vec<OpenWindow>,
    /// One of them was in front when the app was last used, and not the main window.
    in_front: bool,
}

impl Recent {
    /// Where they are kept, given the folder the app keeps its state in.
    pub fn file(dir: &Path) -> PathBuf {
        dir.join(FILE_NAME)
    }

    /// Reads them from `dir`. A missing file gives none and is not an error. A file that
    /// cannot be read or understood is an error, which the caller may report and then
    /// carry on with none.
    pub fn load(dir: &Path) -> Result<Recent> {
        let path = Recent::file(dir);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Recent::default()),
            Err(error) => return Err(Error::io(lang::doing::to_read(), &path, error)),
        };
        serde_json::from_str(&text).map_err(|error| Error::Format {
            what: lang::problems::the_recent_files_list(),
            path,
            detail: error.to_string(),
        })
    }

    /// Writes them into `dir`, atomically, creating the folder if it is not there.
    pub fn save(&self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir).map_err(|error| Error::io(lang::doing::to_create(), dir, error))?;
        let path = Recent::file(dir);
        let mut text = serde_json::to_string_pretty(self).map_err(|error| Error::Format {
            what: lang::problems::the_recent_files(),
            path: path.clone(),
            detail: error.to_string(),
        })?;
        text.push('\n');
        crate::fs::write_atomic(&path, text.as_bytes())
    }

    /// The files last opened, the latest first.
    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }

    /// The windows that are open, the one last in front at the end.
    pub fn windows(&self) -> &[OpenWindow] {
        &self.windows
    }

    /// Whether one of the windows was in front, rather than the main window.
    pub fn in_front(&self) -> bool {
        self.in_front && !self.windows.is_empty()
    }

    /// The user has opened the file at `path`. Returns whether the list changed.
    pub fn opened(&mut self, path: &Path) -> bool {
        if self.files.first().is_some_and(|first| first == path) {
            return false;
        }
        self.files.retain(|file| file != path);
        self.files.insert(0, path.to_path_buf());
        self.files.truncate(MOST);
        true
    }

    /// The file is not offered again: there is nothing there.
    pub fn forget(&mut self, path: &Path) -> bool {
        let before = self.files.len();
        self.files.retain(|file| file != path);
        self.files.len() != before
    }

    /// Clear Menu: no file is offered. The windows that are open stay as they are.
    pub fn clear(&mut self) -> bool {
        let any = !self.files.is_empty();
        self.files.clear();
        any
    }

    fn window(&mut self, path: &Path) -> Option<&mut OpenWindow> {
        self.windows.iter_mut().find(|open| open.path == path)
    }

    /// There is a window on the file, at `frame` if it is known.
    pub fn window_at(&mut self, path: &Path, frame: Option<Frame>) -> bool {
        match self.window(path) {
            Some(open) if frame.is_none() || open.frame == frame => false,
            Some(open) => {
                open.frame = frame;
                true
            }
            None => {
                self.windows.push(OpenWindow {
                    path: path.to_path_buf(),
                    frame,
                    view: None,
                });
                true
            }
        }
    }

    /// What is remembered of a window on the file: one that is open, or one from before
    /// that has not come back.
    pub fn remembered(&self, path: &Path) -> Option<&OpenWindow> {
        self.windows.iter().find(|open| open.path == path)
    }

    /// What the window on the file is showing.
    pub fn showing(&mut self, path: &Path, view: View) -> bool {
        match self.window(path) {
            Some(open) if open.view != Some(view) => {
                open.view = Some(view);
                true
            }
            _ => false,
        }
    }

    /// The window on the file has been closed.
    pub fn window_closed(&mut self, path: &Path) -> bool {
        let before = self.windows.len();
        self.windows.retain(|open| open.path != path);
        self.windows.len() != before
    }

    /// The window on the file has come to the front, or with `None` the main window has.
    pub fn brought_forward(&mut self, path: Option<&Path>) -> bool {
        let Some(path) = path else {
            return std::mem::replace(&mut self.in_front, false);
        };
        let Some(at) = self.windows.iter().position(|open| open.path == path) else {
            return false;
        };
        let changed = !self.in_front || at + 1 != self.windows.len();
        let open = self.windows.remove(at);
        self.windows.push(open);
        self.in_front = true;
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(x: f32) -> Frame {
        Frame {
            x,
            y: 40.,
            width: 720.,
            height: 720.,
        }
    }

    fn open(recent: &Recent) -> Vec<&Path> {
        recent.windows().iter().map(|w| w.path.as_path()).collect()
    }

    #[test]
    fn the_latest_file_is_first_and_the_list_is_short() {
        let mut recent = Recent::default();
        for n in 0..MOST + 3 {
            assert!(recent.opened(&PathBuf::from(format!("/p/{n}.md"))));
        }
        assert_eq!(recent.files().len(), MOST);
        assert_eq!(recent.files()[0], PathBuf::from("/p/12.md"));

        assert!(recent.opened(Path::new("/p/5.md")));
        assert_eq!(recent.files()[0], PathBuf::from("/p/5.md"));
        assert_eq!(recent.files().len(), MOST);
        assert!(!recent.opened(Path::new("/p/5.md")), "it is first already");

        assert!(recent.forget(Path::new("/p/5.md")));
        assert!(!recent.forget(Path::new("/p/5.md")));
        assert!(recent.clear());
        assert!(recent.files().is_empty());
    }

    #[test]
    fn windows_are_kept_in_the_order_they_were_in_front() {
        let mut recent = Recent::default();
        let (a, b) = (Path::new("/p/a.md"), Path::new("/p/b.md"));
        assert!(recent.window_at(a, None));
        assert!(recent.window_at(b, Some(frame(10.))));
        assert!(recent.window_at(a, Some(frame(20.))));
        assert!(!recent.window_at(a, None), "where it was is not forgotten");
        assert_eq!(recent.windows()[0].frame, Some(frame(20.)));
        assert!(!recent.in_front());

        assert!(recent.brought_forward(Some(a)));
        assert_eq!(open(&recent), [b, a]);
        assert!(recent.in_front());
        assert!(!recent.brought_forward(Some(a)));
        assert!(recent.brought_forward(None));
        assert!(!recent.in_front());
        assert!(!recent.brought_forward(Some(Path::new("/p/none.md"))));

        assert!(recent.window_closed(a));
        assert_eq!(open(&recent), [b]);
    }

    #[test]
    fn what_a_window_shows_is_remembered_with_it() {
        let mut recent = Recent::default();
        let a = Path::new("/p/a.md");
        let view = View {
            reading: true,
            at: 120,
            within: 4.,
        };
        assert!(!recent.showing(a, view), "there is no window");
        recent.window_at(a, Some(frame(10.)));
        assert!(recent.showing(a, view));
        assert!(!recent.showing(a, view));
        recent.window_at(a, Some(frame(30.)));
        assert_eq!(recent.remembered(a).and_then(|w| w.view), Some(view));
        recent.window_closed(a);
        assert_eq!(recent.remembered(a), None);
    }

    #[test]
    fn a_file_on_a_drive_that_has_gone_is_away_and_not_deleted() {
        let dir = tempfile::tempdir().unwrap_or_else(|error| panic!("no folder: {error}"));
        let volumes = dir.path();
        assert!(fs::create_dir(volumes.join("Stick")).is_ok());
        let away = |path: PathBuf| is_away_from(&path, volumes);
        assert!(!away(volumes.join("Stick/notes/a.md")), "deleted, not away");
        assert!(away(volumes.join("Card/notes/a.md")));
        assert!(!away(PathBuf::from("/Users/me/a.md")));
        assert!(!away(volumes.to_path_buf()));
    }

    #[test]
    fn what_is_saved_is_read_again() {
        let dir = tempfile::tempdir().unwrap_or_else(|error| panic!("no folder: {error}"));
        let read = || Recent::load(dir.path()).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(read(), Recent::default());

        let mut recent = Recent::default();
        recent.opened(Path::new("/p/a.md"));
        recent.window_at(Path::new("/p/a.md"), Some(frame(10.)));
        recent.brought_forward(Some(Path::new("/p/a.md")));
        assert!(recent.save(dir.path()).is_ok());
        assert_eq!(read(), recent);

        assert!(fs::write(Recent::file(dir.path()), "not json").is_ok());
        assert!(Recent::load(dir.path()).is_err());
    }

    #[test]
    fn files_with_one_name_are_told_apart_by_their_folders() {
        let files = [
            PathBuf::from("/Users/me/Code/app/README.md"),
            PathBuf::from("/tmp/README.md"),
            PathBuf::from("/Users/me/notes.md"),
        ];
        let labels: Vec<String> = labelled(&files, Path::new("/Users/me"))
            .into_iter()
            .map(|(label, _)| label)
            .collect();
        assert_eq!(
            labels,
            ["README.md — ~/Code/app", "README.md — /tmp", "notes.md"]
        );
    }
}

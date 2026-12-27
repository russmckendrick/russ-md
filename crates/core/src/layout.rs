//! The main window's layout, remembered between launches: where the window is, how big
//! it is, how wide the sidebar and the note list are, and which of them are on show (the
//! plan, sections 3.1 and 3.4).
//!
//! It is kept in `window.json` in the folder the app keeps its state in, beside the
//! settings file and never in the notes folder. It is apart from the settings because it
//! changes with every drag of a divider, and the MCP server, which reads the settings
//! before every call, has no use for it. A file that is missing or cannot be read gives
//! the defaults: nothing in it is worth stopping a launch for.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{Error, Result, lang};

const FILE_NAME: &str = "window.json";

/// The sidebar's width until it is dragged (the design document, section 3).
pub const SIDEBAR_DEFAULT: f32 = 198.;
/// The narrowest the sidebar may be dragged: the rows still read.
pub const SIDEBAR_MIN: f32 = 180.;
pub const SIDEBAR_MAX: f32 = 340.;
/// The note list's width until it is dragged.
pub const LIST_DEFAULT: f32 = 280.;
pub const LIST_MIN: f32 = 220.;
pub const LIST_MAX: f32 = 460.;
/// The least room the sheet is left, margins included, however the columns are dragged.
pub const SHEET_MIN: f32 = 440.;
/// How much of a remembered window must be on a display for it to be opened there.
const VISIBLE_MIN: f32 = 120.;

/// A rectangle on the desktop, in points, as the window system gives it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Frame {
    /// Whether a window here could be seen and moved on one of `displays`, and is at
    /// least `least` in size.
    pub fn is_shown_on(&self, displays: &[Frame], least: (f32, f32)) -> bool {
        self.is_finite()
            && self.width >= least.0
            && self.height >= least.1
            && displays.iter().any(|display| {
                let (width, height) = self.overlap(display);
                // The top of the window is what it is moved by, so that must be on show.
                let top_on_display = self.y >= display.y && self.y < display.y + display.height;
                width >= VISIBLE_MIN && height >= VISIBLE_MIN && top_on_display
            })
    }

    fn is_finite(&self) -> bool {
        [self.x, self.y, self.width, self.height]
            .iter()
            .all(|value| value.is_finite())
    }

    /// How much of this rectangle lies inside `other`, as a width and a height.
    fn overlap(&self, other: &Frame) -> (f32, f32) {
        let width = (self.x + self.width).min(other.x + other.width) - self.x.max(other.x);
        let height = (self.y + self.height).min(other.y + other.height) - self.y.max(other.y);
        (width.max(0.), height.max(0.))
    }
}

/// The widths the two columns are drawn at: nothing for a column that is hidden.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Columns {
    pub sidebar: f32,
    pub list: f32,
}

/// The parts of the note info overlay.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InfoTab {
    #[default]
    Contents,
    Stats,
    Links,
    History,
}

impl InfoTab {
    pub const ALL: [InfoTab; 4] = [
        InfoTab::Contents,
        InfoTab::Stats,
        InfoTab::Links,
        InfoTab::History,
    ];

    pub fn label(self) -> &'static str {
        match self {
            InfoTab::Contents => lang::notes::contents(),
            InfoTab::Stats => lang::notes::stats(),
            InfoTab::Links => lang::common::links_label(),
            InfoTab::History => lang::common::history(),
        }
    }
}

/// Everything remembered about the main window.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    /// Where the window was and how big, when it was last an ordinary window. `None`
    /// until it has been opened once: it is then centred at the reference size.
    pub frame: Option<Frame>,
    /// The sidebar's width when it is on show. Read it with [`Layout::columns`].
    pub sidebar_width: f32,
    /// The note list's width when it is on show.
    pub list_width: f32,
    /// Whether the sidebar is on show.
    pub sidebar: bool,
    /// Disclosure state of the sidebar's sections.
    pub folders_closed: bool,
    pub searches_closed: bool,
    pub tags_closed: bool,
    /// Whether the note list is on show.
    pub list: bool,
    /// Whether leaving focus mode brings the sidebar back: it was on show when focus
    /// mode was entered.
    pub focus_restores_sidebar: bool,
    /// The same for the note list.
    pub focus_restores_list: bool,
    /// Whether the note info overlay is open, and which part of it is on show.
    pub note_info: bool,
    pub info_tab: InfoTab,
}

impl Default for Layout {
    fn default() -> Self {
        Layout {
            frame: None,
            sidebar_width: SIDEBAR_DEFAULT,
            list_width: LIST_DEFAULT,
            sidebar: true,
            folders_closed: false,
            searches_closed: false,
            tags_closed: true,
            list: true,
            focus_restores_sidebar: true,
            focus_restores_list: true,
            note_info: false,
            info_tab: InfoTab::Contents,
        }
    }
}

/// A width from the file, brought into its range. One that is not a number at all, which
/// only a hand-edited file can hold, gives the default.
fn width(value: f32, least: f32, most: f32, default: f32) -> f32 {
    if value.is_finite() {
        value.clamp(least, most)
    } else {
        default
    }
}

impl Layout {
    /// Where the layout file is, in the folder the app keeps its state in.
    pub fn file(dir: &Path) -> PathBuf {
        dir.join(FILE_NAME)
    }

    /// Reads the layout from `dir`. A missing file gives the defaults and is not an
    /// error. A file that cannot be read or understood is an error, which the caller may
    /// report and then carry on with the defaults.
    pub fn load(dir: &Path) -> Result<Layout> {
        let path = Layout::file(dir);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Layout::default()),
            Err(error) => return Err(Error::io(lang::doing::to_read(), &path, error)),
        };
        let layout: Layout = serde_json::from_str(&text).map_err(|error| Error::Format {
            what: lang::notes::the_window_layout_file(),
            path,
            detail: error.to_string(),
        })?;
        Ok(layout.tidied())
    }

    /// Writes the layout into `dir`, creating the folder if it is not there. The write
    /// is atomic, as every write of the app's is.
    pub fn save(&self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir).map_err(|error| Error::io(lang::doing::to_create(), dir, error))?;
        let path = Layout::file(dir);
        let mut text = serde_json::to_string_pretty(self).map_err(|error| Error::Format {
            what: lang::notes::the_window_layout(),
            path: path.clone(),
            detail: error.to_string(),
        })?;
        text.push('\n');
        crate::fs::write_atomic(&path, text.as_bytes())
    }

    /// The layout with its widths in range and a frame that is not a rectangle dropped.
    fn tidied(mut self) -> Layout {
        self.sidebar_width = width(
            self.sidebar_width,
            SIDEBAR_MIN,
            SIDEBAR_MAX,
            SIDEBAR_DEFAULT,
        );
        self.list_width = width(self.list_width, LIST_MIN, LIST_MAX, LIST_DEFAULT);
        self.frame = self
            .frame
            .filter(|frame| frame.is_finite() && frame.width > 0. && frame.height > 0.);
        self
    }

    /// The widths to draw the columns at in a window `window_width` wide. A hidden column
    /// has none. In a narrow window the columns give way so that the sheet keeps
    /// [`SHEET_MIN`]: the note list first, down to its least width, then the sidebar.
    /// The remembered widths are not changed, so a wider window has them back.
    pub fn columns(&self, window_width: f32) -> Columns {
        let mut sidebar = if self.sidebar {
            width(
                self.sidebar_width,
                SIDEBAR_MIN,
                SIDEBAR_MAX,
                SIDEBAR_DEFAULT,
            )
        } else {
            0.
        };
        let mut list = if self.list {
            width(self.list_width, LIST_MIN, LIST_MAX, LIST_DEFAULT)
        } else {
            0.
        };
        let mut over = sidebar + list + SHEET_MIN - window_width;
        if over > 0. && self.list {
            let give = over.min(list - LIST_MIN);
            list -= give;
            over -= give;
        }
        if over > 0. && self.sidebar {
            sidebar -= over.min(sidebar - SIDEBAR_MIN);
        }
        Columns { sidebar, list }
    }

    /// Sets the sidebar's width from a drag of its edge to `edge`, measured from the
    /// window's left side, in a window `window_width` wide.
    pub fn drag_sidebar(&mut self, edge: f32, window_width: f32) {
        if !self.sidebar || !edge.is_finite() {
            return;
        }
        let list = self.columns(window_width).list;
        let most = (window_width - list - SHEET_MIN).clamp(SIDEBAR_MIN, SIDEBAR_MAX);
        self.sidebar_width = edge.clamp(SIDEBAR_MIN, most);
    }

    /// Sets the note list's width from a drag of its right edge to `edge`, measured from
    /// the window's left side.
    pub fn drag_list(&mut self, edge: f32, window_width: f32) {
        if !self.list || !edge.is_finite() {
            return;
        }
        let sidebar = self.columns(window_width).sidebar;
        let most = (window_width - sidebar - SHEET_MIN).clamp(LIST_MIN, LIST_MAX);
        self.list_width = (edge - sidebar).clamp(LIST_MIN, most);
    }

    /// Shows the sidebar, or hides it.
    pub fn toggle_sidebar(&mut self) {
        self.sidebar = !self.sidebar;
    }

    /// Shows the note list, or hides it.
    pub fn toggle_list(&mut self) {
        self.list = !self.list;
    }

    /// Whether the window is the sheet alone.
    pub fn is_focus_mode(&self) -> bool {
        !self.sidebar && !self.list
    }

    /// Enters focus mode, hiding whichever columns are on show, or leaves it, bringing
    /// back the ones that were on show when it was entered. Focus mode reached by hiding
    /// the columns one at a time is left with both back.
    pub fn toggle_focus_mode(&mut self) {
        if self.is_focus_mode() {
            let (sidebar, list) = (self.focus_restores_sidebar, self.focus_restores_list);
            // Nothing to bring back would leave the keys doing nothing.
            let neither = !sidebar && !list;
            self.sidebar = sidebar || neither;
            self.list = list || neither;
        } else {
            self.focus_restores_sidebar = self.sidebar;
            self.focus_restores_list = self.list;
            self.sidebar = false;
            self.list = false;
        }
    }

    /// The remembered frame, if a window opened there could be seen and reached: enough
    /// of it lies on one of `displays`, and it is no smaller than the window may be.
    /// A display that has been unplugged, or a file from another Mac, gives `None`, and
    /// the window is then centred as on a first launch.
    pub fn frame_on(&self, displays: &[Frame], least: (f32, f32)) -> Option<Frame> {
        self.frame
            .filter(|frame| frame.is_shown_on(displays, least))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary() -> Result<tempfile::TempDir> {
        tempfile::tempdir().map_err(|e| Error::io("create", Path::new("a temporary folder"), e))
    }

    const DISPLAY: Frame = Frame {
        x: 0.,
        y: 0.,
        width: 1728.,
        height: 1117.,
    };

    #[test]
    fn a_missing_file_gives_the_defaults() -> Result<()> {
        let dir = temporary()?;
        let layout = Layout::load(dir.path())?;
        assert_eq!(layout, Layout::default());
        assert_eq!(layout.frame, None);
        assert_eq!(
            layout.columns(1200.),
            Columns {
                sidebar: 198.,
                list: 280.
            }
        );
        assert!(!layout.is_focus_mode());
        Ok(())
    }

    #[test]
    fn a_layout_survives_a_save_and_a_load() -> Result<()> {
        let dir = temporary()?;
        let state = dir.path().join("Application Support").join("Russ.MD");
        let layout = Layout {
            frame: Some(Frame {
                x: 120.,
                y: 80.,
                width: 1300.,
                height: 820.,
            }),
            sidebar_width: 240.,
            list_width: 320.,
            folders_closed: true,
            searches_closed: true,
            tags_closed: false,
            sidebar: false,
            list: true,
            focus_restores_sidebar: false,
            focus_restores_list: true,
            note_info: true,
            info_tab: InfoTab::History,
        };
        layout.save(&state)?;
        assert_eq!(Layout::load(&state)?, layout);
        // Only the one file is written, and nothing is left behind by the atomic write.
        let names: Vec<_> = fs::read_dir(&state)
            .map_err(|e| Error::io("list", &state, e))?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name())
            .collect();
        assert_eq!(names, ["window.json"]);
        Ok(())
    }

    #[test]
    fn a_file_from_an_older_version_takes_defaults_for_what_it_lacks() -> Result<()> {
        let dir = temporary()?;
        let path = Layout::file(dir.path());
        fs::write(&path, r#"{ "sidebar_width": 250, "something_else": 1 }"#)
            .map_err(|e| Error::io("write", &path, e))?;
        let layout = Layout::load(dir.path())?;
        assert_eq!(layout.sidebar_width, 250.);
        assert_eq!(layout.list_width, LIST_DEFAULT);
        assert!(layout.sidebar && layout.list);
        assert!(!layout.note_info);
        Ok(())
    }

    #[test]
    fn a_damaged_file_is_an_error_and_widths_out_of_range_are_brought_in() -> Result<()> {
        let dir = temporary()?;
        let path = Layout::file(dir.path());
        fs::write(&path, "not json").map_err(|e| Error::io("write", &path, e))?;
        assert!(Layout::load(dir.path()).is_err());
        fs::write(
            &path,
            r#"{ "sidebar_width": 12, "list_width": 9000,
                "frame": { "x": 0, "y": 0, "width": -5, "height": 100 } }"#,
        )
        .map_err(|e| Error::io("write", &path, e))?;
        let layout = Layout::load(dir.path())?;
        assert_eq!(layout.sidebar_width, SIDEBAR_MIN);
        assert_eq!(layout.list_width, LIST_MAX);
        assert_eq!(layout.frame, None);
        Ok(())
    }

    #[test]
    fn hidden_columns_take_no_room() {
        let mut layout = Layout::default();
        layout.toggle_sidebar();
        assert_eq!(
            layout.columns(1200.),
            Columns {
                sidebar: 0.,
                list: 280.
            }
        );
        layout.toggle_list();
        assert!(layout.is_focus_mode());
        assert_eq!(
            layout.columns(1200.),
            Columns {
                sidebar: 0.,
                list: 0.
            }
        );
        // The widths are kept for when the columns come back.
        layout.toggle_sidebar();
        assert_eq!(layout.columns(1200.).sidebar, 198.);
    }

    #[test]
    fn the_columns_give_way_in_a_narrow_window() {
        let layout = Layout {
            sidebar_width: 300.,
            list_width: 400.,
            ..Layout::default()
        };
        // Room for everything.
        assert_eq!(
            layout.columns(1400.),
            Columns {
                sidebar: 300.,
                list: 400.
            }
        );
        // The note list gives way first.
        assert_eq!(
            layout.columns(1040.),
            Columns {
                sidebar: 300.,
                list: 300.
            }
        );
        // Then the sidebar. At the window's least width of 860 both are at their least
        // and the sheet still has its room.
        let narrow = layout.columns(860.);
        assert_eq!(
            narrow,
            Columns {
                sidebar: 200.,
                list: 220.
            }
        );
        assert!(860. - narrow.sidebar - narrow.list >= SHEET_MIN);
        // The remembered widths were not touched.
        assert_eq!(layout.sidebar_width, 300.);
        assert_eq!(layout.list_width, 400.);
    }

    #[test]
    fn a_drag_keeps_each_column_in_its_range_and_the_sheet_its_room() {
        let mut layout = Layout::default();
        layout.drag_sidebar(250., 1200.);
        assert_eq!(layout.sidebar_width, 250.);
        layout.drag_sidebar(20., 1200.);
        assert_eq!(layout.sidebar_width, SIDEBAR_MIN);
        layout.drag_sidebar(900., 1200.);
        assert_eq!(layout.sidebar_width, SIDEBAR_MAX);
        // In a narrow window the sheet's room is the limit. The note list has given way
        // to its least width by then: 900 - 220 - 440.
        layout.drag_sidebar(900., 900.);
        assert_eq!(layout.sidebar_width, 240.);

        let mut layout = Layout::default();
        // The list's edge is measured from the window's side, past the sidebar.
        layout.drag_list(198. + 350., 1200.);
        assert_eq!(layout.list_width, 350.);
        layout.drag_list(0., 1200.);
        assert_eq!(layout.list_width, LIST_MIN);
        layout.drag_list(5000., 1200.);
        assert_eq!(layout.list_width, LIST_MAX);
        layout.drag_list(5000., 900.);
        assert_eq!(layout.list_width, 900. - 198. - SHEET_MIN);
        // With the sidebar hidden the list starts at the window's side.
        layout.toggle_sidebar();
        layout.drag_list(300., 1200.);
        assert_eq!(layout.list_width, 300.);
        // A hidden column is not dragged.
        layout.drag_sidebar(250., 1200.);
        assert_eq!(layout.sidebar_width, SIDEBAR_DEFAULT);
        layout.drag_list(f32::NAN, 1200.);
        assert_eq!(layout.list_width, 300.);
    }

    #[test]
    fn focus_mode_hides_both_columns_and_brings_back_what_was_there() {
        let mut layout = Layout::default();
        layout.toggle_focus_mode();
        assert!(layout.is_focus_mode());
        layout.toggle_focus_mode();
        assert!(layout.sidebar && layout.list);

        // Entered with only the note list on show, it is left with only the note list.
        layout.toggle_sidebar();
        layout.toggle_focus_mode();
        assert!(layout.is_focus_mode());
        layout.toggle_focus_mode();
        assert!(!layout.sidebar && layout.list);

        // Reached by hiding the columns one at a time, with nothing remembered to bring
        // back, it is left with both.
        let mut layout = Layout {
            sidebar: false,
            list: false,
            focus_restores_sidebar: false,
            focus_restores_list: false,
            ..Layout::default()
        };
        layout.toggle_focus_mode();
        assert!(layout.sidebar && layout.list);
    }

    #[test]
    fn a_remembered_frame_is_used_only_where_it_can_be_seen() {
        let least = (860., 480.);
        let at = |x: f32, y: f32, width: f32, height: f32| Layout {
            frame: Some(Frame {
                x,
                y,
                width,
                height,
            }),
            ..Layout::default()
        };
        // On the display.
        assert!(
            at(100., 60., 1200., 760.)
                .frame_on(&[DISPLAY], least)
                .is_some()
        );
        // Partly off the right-hand side, with plenty still on show.
        assert!(
            at(1400., 60., 1200., 760.)
                .frame_on(&[DISPLAY], least)
                .is_some()
        );
        // On a second display to the left that is no longer there.
        assert_eq!(
            at(-1800., 60., 1200., 760.).frame_on(&[DISPLAY], least),
            None
        );
        // The same, with that display plugged in.
        let left = Frame {
            x: -1920.,
            y: 0.,
            width: 1920.,
            height: 1080.,
        };
        assert!(
            at(-1800., 60., 1200., 760.)
                .frame_on(&[DISPLAY, left], least)
                .is_some()
        );
        // Its top above the display, where it could not be taken hold of.
        assert_eq!(
            at(100., -300., 1200., 760.).frame_on(&[DISPLAY], least),
            None
        );
        // Only a sliver on show.
        assert_eq!(
            at(1700., 60., 1200., 760.).frame_on(&[DISPLAY], least),
            None
        );
        // Smaller than the window may be.
        assert_eq!(at(100., 60., 400., 300.).frame_on(&[DISPLAY], least), None);
        // Nothing remembered, and no displays known.
        assert_eq!(Layout::default().frame_on(&[DISPLAY], least), None);
        assert_eq!(at(100., 60., 1200., 760.).frame_on(&[], least), None);
    }
}

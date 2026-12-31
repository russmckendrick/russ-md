//! Everything in Russ.MD that is not UI.
//!
//! The notes folder, notes, the index, markdown, diagrams, export and settings live here
//! so they can be tested without a window and shared by the app and the MCP server.
//! This crate never depends on GPUI or Tokio.
//!
//! Modules arrive with the milestones that need them (see `docs/development/plan.md`,
//! section 5.3). Milestone 1 brought the theme colours, the first-run folder detection,
//! the settings file, the scan of the notes folder, dates and the file watcher. Milestone 2
//! brought saving, the note and folder operations, the Trash, the line scan behind the
//! styled source, and the spelling cache. Milestone 3 brought what the read view needs
//! from a note (`reading`) and the drawing of Mermaid diagrams (`diagram`). Milestone 4
//! brought the daily note and the two ways a capture is saved (`daily`), the clock the
//! app reads the date from, and system-wide shortcuts as the settings hold them
//! (`shortcut`), and the capture panel's unsent text (`draft`). Milestone 5 brought wiki
//! links (`links`: finding them, resolving them, and rewriting them when a note is renamed),
//! the index of every note's text that search reads (`index`), and the fuzzy ranking
//! behind the jump-to palette (`rank`). Milestone 6 brought images added to a note
//! (`images`), the one fetch from the network that adding an image by its address makes
//! (`fetch`), a note as a web page that stands alone (`export`), and the paper colour of
//! a PDF printed from that page (`paper`); `links` learnt to fix ordinary links and images
//! when a note moves. Milestone 7 brought what AI access needs that is not the protocol
//! itself: how much an assistant may do and which paths it may name (`access`), the parts
//! of a note and the changes an assistant may make to one (`passage`), the assistant's
//! folder and its instructions note (`assistant`), the list of what assistants have
//! changed (`activity`), and telling a client how to start the server (`clients`). The
//! MCP server in `crates/mcp` is built from these and from what was already here.
//! Milestone 8's window features brought what the editor's formatting keys change
//! (`formatting`), what is remembered of the window (`layout`), the pinned notes (`pins`)
//! and telling a note that a sync client has not downloaded (`cloud`); `dates` learnt the
//! month calendar, `vault` to move a folder into another, and `library` and `index` to
//! leave an undownloaded note unread. Milestone 8's settings brought the note the app was
//! last on (`resume`) and what the system's answer about opening at login means (`login`);
//! the settings learnt the note's font, size and column, the name of
//! the daily folder and whether the last note is opened again. Milestone 8's polish
//! brought the clearing of what a save that was cut short leaves behind (`stray`), and
//! `theme` learnt what macOS Increase Contrast asks for. Milestone 9 brought the text and
//! the selection of the inline editing style (`inline`). The Todo view and quick add
//! brought the Todo section of a daily note and the gathering of every note's items
//! (`todo`). The diagram editor brought the reading of a Mermaid diagram into parts that
//! can be changed one at a time, and where each is drawn (`sketch`).

pub mod access;
pub mod activity;
pub mod address;
pub mod article;
pub mod assistant;
pub mod attachment;
pub mod bear;
pub mod board;
pub mod bookmarks;
pub mod calendar;
pub mod callout;
mod carried;
pub mod clients;
pub mod clip;
#[cfg(target_os = "macos")]
pub mod clipboard;
pub mod cloud;
pub mod colour;
#[cfg(unix)]
pub mod command;
pub mod compare;
pub mod compared;
pub mod complete;
pub mod connecting;
pub mod contours;
pub mod copied;
pub mod daily;
pub mod dates;
pub mod day;
pub mod deleted;
pub mod diagram;
pub mod draft;
pub mod due;
pub mod embed;
pub mod emoji;
pub mod error;
pub mod explore;
pub mod exploring;
pub mod export;
pub mod exporting;
pub mod fetch;
pub mod file_text;
pub mod filing;
pub mod flipbook;
pub mod folder_icons;
pub mod folders;
pub mod folds;
pub mod formatting;
pub mod front_matter;
pub mod fs;
pub mod history;
mod html;
pub mod images;
pub mod importing;
pub mod index;
pub mod inline;
pub mod lang;
pub mod layout;
pub mod library;
pub mod lines;
pub mod link;
pub mod links;
pub mod locations;
pub mod login;
pub mod markdown;
pub mod marker;
pub mod markup;
pub mod maths;
pub mod mentions;
pub mod note;
pub mod note_board;
pub mod outside;
pub mod overview;
pub mod page;
pub mod paper;
pub mod paragraph;
pub mod passage;
pub mod past;
pub mod pasted;
#[cfg(target_os = "macos")]
pub mod picture;
pub mod pins;
pub mod preferences;
pub mod rank;
pub mod reach;
pub mod reading;
pub mod recent;
pub mod remind;
pub mod repeat;
pub mod replacement;
pub mod resume;
pub mod retag;
pub mod retagging;
pub mod settings;
pub mod share;
pub mod shared;
pub mod shortcut;
pub mod sketch;
pub mod slash;
#[cfg(target_os = "macos")]
pub mod speller;
pub mod spelling;
pub mod stray;
pub mod table;
pub mod tags;
pub mod template;
pub mod terrain;
pub mod text;
pub mod text_moves;
pub mod theme;
pub mod theme_file;
pub mod timeline;
pub mod todo;
pub mod todo_scope;
pub mod trash;
pub mod update;
pub mod vault;
pub mod watch;
#[cfg(target_os = "macos")]
pub mod word;
pub mod words;

pub use error::{Error, Result};

/// The app's name as shown to the user.
pub const APP_NAME: &str = "Russ.MD";

/// The macOS bundle identifier (decision 9 in the plan).
pub const BUNDLE_IDENTIFIER: &str = "md.russ.RussMD";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundle_identifier_is_reverse_dns_of_the_domain() {
        assert_eq!(APP_NAME.to_lowercase(), "russ.md");
        assert!(BUNDLE_IDENTIFIER.starts_with("md.russ."));
    }
}

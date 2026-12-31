//! The app's own icons, with GPUI Kit's assets behind them.
//!
//! The icons are the mockup's: 16-point line icons with a 1.4 stroke, round caps and
//! joins and no fills (the design document, section 7.1). GPUI paints an SVG as a mask in
//! the element's text colour, so an icon takes its colour from the theme like any text.

use std::borrow::Cow;

use gpui_kit::{AssetSource, Result, SharedString};
use russmd_core::attachment::Sort;
use russmd_core::callout::Callout;
use russmd_core::folder_icons;

macro_rules! icons {
    ($($name:literal),+ $(,)?) => {
        &[$((
            concat!("icons/", $name, ".svg"),
            include_bytes!(concat!("../assets/icons/", $name, ".svg")).as_slice(),
        )),+]
    };
}

const ICONS: &[(&str, &[u8])] = icons![
    "sidebar",
    "note-list",
    "calendar",
    "compare",
    "notes",
    "inbox",
    "folder",
    "search",
    "play",
    "plus",
    "compose",
    "chevron-right",
    "chevron-left",
    "chevron-down",
    "info",
    "success",
    "warning",
    "error",
    "close",
    "image",
    "settings",
    "cloud",
    "tag",
    "trash",
    "todo",
    "update",
    "more",
    "keyboard",
    "spark",
    "explore",
    "history",
    "links",
    "grid",
    "rows",
    "board",
    "copy",
    "read",
    "highlight",
    "bulleted",
    "numbered",
    "quote",
    "template",
    "repeat",
    "keep",
    "kept",
    "eye",
];

/// The asset path of the icon of a callout in a note. The drawings are in `core`, which
/// writes them into an exported page as well.
pub fn callout_icon(callout: Callout) -> &'static str {
    match callout {
        Callout::Note => "icons/callout-note.svg",
        Callout::Tip => "icons/callout-tip.svg",
        Callout::Important => "icons/callout-important.svg",
        Callout::Warning => "icons/callout-warning.svg",
        Callout::Caution => "icons/callout-caution.svg",
    }
}

/// Where the icons a folder can be given are, apart from the app's own, some of which have
/// the same names.
const FOLDER_ICONS: &str = "folder-icons/";

/// The asset path of a folder's icon, by the name it is kept under. With no name, or one
/// this version does not have, it is the plain folder's.
pub fn folder_icon(name: Option<&str>) -> SharedString {
    match name.and_then(folder_icons::known) {
        Some(name) => format!("{FOLDER_ICONS}{name}.svg").into(),
        None => Icon::Folder.path().into(),
    }
}

/// The asset path of the mark on a file's card.
pub fn file_icon(sort: Sort) -> &'static str {
    match sort {
        Sort::Text => "icons/file-text.svg",
        Sort::Sheet => "icons/file-sheet.svg",
        Sort::Archive => "icons/file-archive.svg",
        Sort::Audio => "icons/file-audio.svg",
        Sort::Video => "icons/file-video.svg",
        Sort::Code => "icons/file-code.svg",
        Sort::Other => "icons/file-other.svg",
    }
}

/// An icon's asset path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Calendar,
    Notes,
    Inbox,
    Folder,
    Search,
    Plus,
    /// A pen on a sheet: the button for a new note.
    Compose,
    Sidebar,
    NoteList,
    ChevronRight,
    ChevronLeft,
    ChevronDown,
    Info,
    Success,
    Warning,
    Error,
    Close,
    Image,
    /// Two sliders: the Settings button beside the window buttons, and the General pane.
    Settings,
    /// A cloud: beside the date of a note that has not been downloaded.
    Cloud,
    /// A hash: a row in the sidebar's list of tags.
    Tag,
    /// A bin: the Trash row at the foot of the sidebar.
    Trash,
    /// A short checklist: the Todo row under Inbox.
    Todo,
    /// An arrow down into a circle: the update row at the foot of the sidebar.
    Update,
    /// Three dots in a circle: the button for a note's menu.
    More,
    /// A keyboard: the Shortcuts pane in Settings.
    Keyboard,
    /// A four-pointed star: what an AI assistant did to a note.
    Spark,
    /// Dots joined to one in the middle: the Explore row under Todo.
    Explore,
    /// A clock with an arrow running back round it: an earlier version of a note.
    History,
    /// Two halves of a box: the two sides of a conflict.
    Compare,
    /// A solid triangle: on the still of a video.
    Play,
    /// Two links of a chain: the Links row under Todo.
    Links,
    /// Four squares, and three lines: the links as cards and as a list.
    Grid,
    Rows,
    /// Three columns: the todos as a board.
    Board,
    /// One sheet over another: copy a link's address.
    Copy,
    /// An open book: read a saved page here.
    Read,
    /// A marker pen: highlight what is selected.
    Highlight,
    /// Lines with a dot, or a number, before each, and a pair of quotation marks: what the
    /// formatting bar makes of a line.
    Bulleted,
    Numbered,
    Quote,
    /// A page with its parts marked out: the Templates pane in Settings.
    Template,
    /// Two arrows going round: a todo that comes round again.
    Repeat,
    /// A bookmark, and one filled in: keep a search, and one that is kept.
    Keep,
    Kept,
    /// An eye: shows what a list leaves out, or leaves it out again.
    Eye,
}

impl Icon {
    pub fn path(self) -> &'static str {
        match self {
            Icon::Calendar => "icons/calendar.svg",
            Icon::Notes => "icons/notes.svg",
            Icon::Inbox => "icons/inbox.svg",
            Icon::Folder => "icons/folder.svg",
            Icon::Search => "icons/search.svg",
            Icon::Play => "icons/play.svg",
            Icon::Plus => "icons/plus.svg",
            Icon::Compose => "icons/compose.svg",
            Icon::Sidebar => "icons/sidebar.svg",
            Icon::NoteList => "icons/note-list.svg",
            Icon::ChevronRight => "icons/chevron-right.svg",
            Icon::ChevronLeft => "icons/chevron-left.svg",
            Icon::ChevronDown => "icons/chevron-down.svg",
            Icon::Info => "icons/info.svg",
            Icon::Success => "icons/success.svg",
            Icon::Warning => "icons/warning.svg",
            Icon::Error => "icons/error.svg",
            Icon::Close => "icons/close.svg",
            Icon::Image => "icons/image.svg",
            Icon::Cloud => "icons/cloud.svg",
            Icon::Tag => "icons/tag.svg",
            Icon::Settings => "icons/settings.svg",
            Icon::Trash => "icons/trash.svg",
            Icon::Todo => "icons/todo.svg",
            Icon::Update => "icons/update.svg",
            Icon::More => "icons/more.svg",
            Icon::Keyboard => "icons/keyboard.svg",
            Icon::Spark => "icons/spark.svg",
            Icon::Explore => "icons/explore.svg",
            Icon::History => "icons/history.svg",
            Icon::Compare => "icons/compare.svg",
            Icon::Links => "icons/links.svg",
            Icon::Grid => "icons/grid.svg",
            Icon::Rows => "icons/rows.svg",
            Icon::Board => "icons/board.svg",
            Icon::Copy => "icons/copy.svg",
            Icon::Read => "icons/read.svg",
            Icon::Highlight => "icons/highlight.svg",
            Icon::Bulleted => "icons/bulleted.svg",
            Icon::Numbered => "icons/numbered.svg",
            Icon::Quote => "icons/quote.svg",
            Icon::Template => "icons/template.svg",
            Icon::Repeat => "icons/repeat.svg",
            Icon::Keep => "icons/keep.svg",
            Icon::Kept => "icons/kept.svg",
            Icon::Eye => "icons/eye.svg",
        }
    }
}

/// Serves the app's icons, and anything else from GPUI Kit's bundled assets.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some((_, bytes)) = ICONS.iter().find(|(name, _)| *name == path) {
            return Ok(Some(Cow::Borrowed(bytes)));
        }
        if let Some(callout) = Callout::ALL
            .into_iter()
            .find(|callout| callout_icon(*callout) == path)
        {
            return Ok(Some(Cow::Borrowed(callout.svg().as_bytes())));
        }
        if let Some(sort) = Sort::ALL.into_iter().find(|sort| file_icon(*sort) == path) {
            return Ok(Some(Cow::Borrowed(sort.svg().as_bytes())));
        }
        if let Some(name) = path.strip_prefix(FOLDER_ICONS) {
            return gpui_kit::assets::AllAssets.load(&format!("icons/{name}"));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut names = gpui_kit::assets::Assets.list(path)?;
        names.extend(
            ICONS
                .iter()
                .filter(|(name, _)| name.starts_with(path))
                .map(|(name, _)| SharedString::from(*name)),
        );
        Ok(names)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sort_of_file_has_its_icon() {
        for sort in Sort::ALL {
            let path = file_icon(sort);
            assert!(path.contains(sort.name()), "{path}");
            assert!(matches!(Assets.load(path), Ok(Some(_))), "{path}");
        }
    }

    #[test]
    fn every_icon_a_folder_can_have_is_bundled() {
        for name in folder_icons::all() {
            let path = folder_icon(Some(name));
            assert!(path.contains(name), "{path}");
            assert!(matches!(Assets.load(&path), Ok(Some(_))), "{path}");
        }
        assert_eq!(folder_icon(None), Icon::Folder.path());
        assert_eq!(folder_icon(Some("no-such-icon")), Icon::Folder.path());
    }

    #[test]
    fn every_callout_has_its_icon() {
        for callout in Callout::ALL {
            let path = callout_icon(callout);
            assert!(path.contains(callout.name()), "{path}");
            assert!(matches!(Assets.load(path), Ok(Some(_))), "{path}");
        }
    }

    #[test]
    fn every_icon_is_bundled() {
        for icon in [
            Icon::Calendar,
            Icon::Notes,
            Icon::Inbox,
            Icon::Folder,
            Icon::Search,
            Icon::Play,
            Icon::Plus,
            Icon::Compose,
            Icon::Sidebar,
            Icon::NoteList,
            Icon::ChevronRight,
            Icon::ChevronLeft,
            Icon::ChevronDown,
            Icon::Info,
            Icon::Success,
            Icon::Warning,
            Icon::Error,
            Icon::Close,
            Icon::Image,
            Icon::Settings,
            Icon::Cloud,
            Icon::Keyboard,
            Icon::Links,
            Icon::Highlight,
            Icon::Bulleted,
            Icon::Numbered,
            Icon::Quote,
            Icon::Template,
            Icon::Repeat,
            Icon::Eye,
        ] {
            let loaded = Assets.load(icon.path()).ok().flatten();
            assert!(
                loaded.is_some_and(|bytes| bytes.starts_with(b"<svg")),
                "{}",
                icon.path()
            );
        }
    }
}

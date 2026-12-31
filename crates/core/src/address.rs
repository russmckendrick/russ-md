//! The app's own addresses, `russmd://…`, and what macOS asks the app to open (the plan,
//! section 3.17).
//!
//! An address can come from anywhere: a shortcut the user made, but also a web page. So
//! none of them changes a note. They show something, or put words in a box for the user to
//! save. `shared` alone has words added to a note, and has none of its own: it names the
//! pasteboard that the app's extension for the Share menu has left them on, which a web page
//! cannot make. A note is only ever found by name among the notes there are, never by a path on
//! the disk, so an address cannot reach a file that is not a note.
//!
//! | Address | What it does |
//! |---|---|
//! | `russmd://today` | Shows today's note |
//! | `russmd://todo` | Shows the Todo view |
//! | `russmd://open?note=Work/Plan` | Shows a note, named as a wiki link names one |
//! | `russmd://search?text=budget` | Searches all notes |
//! | `russmd://capture?text=Call%20Sam` | Opens the capture panel with the words in it |
//! | `russmd://add-todo?text=Call%20Sam` | Opens the box that adds a todo, the same way |
//! | `russmd://save-link?url=…&title=…&note=…` | Opens the box that saves a web page to Links |
//! | `russmd://shared?on=…` | Adds what the Share menu's extension has left to today's note |

use std::path::{Path, PathBuf};

use crate::reading::percent_bytes;
use crate::{link, text};

pub const SCHEME: &str = "russmd";

/// The most text an address can bring, in bytes. macOS passes longer ones on, and the
/// boxes the words go in are for notes and not for files.
const LONGEST: usize = 64 * 1024;

/// What the name of a pasteboard from the Share menu's extension begins with. The rest is
/// different each time.
pub const SHARED_BOARD: &str = "md.russ.RussMD.shared.";

/// The type of what is on it. No other app has words of this type, so an address cannot have
/// the app take in somebody else's pasteboard, such as the clipboard.
pub const SHARED_TYPE: &str = "md.russ.RussMD.shared";

/// The bookmark that sends the page a browser is on, with its title and what is selected
/// on it. It only opens an address of the app's, so nothing is saved until the user says.
/// What is selected is cut, because browsers refuse an address that is very long.
pub const BOOKMARK: &str = "javascript:(()=>{const e=encodeURIComponent;\
    location.href='russmd://save-link?url='+e(location.href)+'&title='+e(document.title)\
    +'&note='+e([...String(getSelection())].slice(0,4000).join(''))})()";

/// What the app was asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    Today,
    Todo,
    /// A note, by its path in the notes folder or by its name.
    Note(String),
    Search(String),
    Capture(String),
    AddTodo(String),
    /// A web page to put in the box that saves one: its address, its title, and the words
    /// that were selected on it.
    SaveLink {
        address: String,
        title: String,
        words: String,
    },
    /// Words that the Share menu's extension has left on the pasteboard of this name.
    Shared(String),
    /// A file, by its full path: opened from Finder or with Open With.
    File(PathBuf),
}

/// A path from its bytes, which on a Mac need not be text.
#[cfg(unix)]
fn path_of(bytes: Vec<u8>) -> PathBuf {
    use std::os::unix::ffi::OsStringExt;
    std::ffi::OsString::from_vec(bytes).into()
}

/// `crates/web` builds this crate for a browser, where there are no files to open.
#[cfg(not(unix))]
fn path_of(bytes: Vec<u8>) -> PathBuf {
    String::from_utf8_lossy(&bytes).into_owned().into()
}

/// Reads an address macOS has given the app. `None` if it is not one the app answers.
pub fn read(address: &str) -> Option<Asked> {
    let (scheme, rest) = address.trim().split_once(':')?;
    let rest = rest.split('#').next().unwrap_or_default();
    if scheme.eq_ignore_ascii_case("file") {
        // `file:///Users/…`, or with a host, which is this Mac.
        let path = rest.strip_prefix("//").unwrap_or(rest);
        let path = path.strip_prefix("localhost").unwrap_or(path);
        let path = path.split('?').next().unwrap_or_default();
        return path
            .starts_with('/')
            .then(|| Asked::File(path_of(percent_bytes(path))));
    }
    if !scheme.eq_ignore_ascii_case(SCHEME) {
        return None;
    }
    let (what, query) = rest.split_once('?').unwrap_or((rest, ""));
    let value = |name: &str| {
        query
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| words(value))
            .unwrap_or_default()
    };
    let one_line = |text: String| text.split_whitespace().collect::<Vec<_>>().join(" ");
    match what.trim_matches('/').to_ascii_lowercase().as_str() {
        // The address with nothing after it is the app itself.
        "" | "today" => Some(Asked::Today),
        "todo" => Some(Asked::Todo),
        "open" => Some(one_line(value("note")))
            .filter(|note| !note.is_empty())
            .map(Asked::Note),
        "search" => Some(Asked::Search(one_line(value("text")))),
        "capture" => Some(Asked::Capture(value("text"))),
        "add-todo" => Some(Asked::AddTodo(one_line(value("text")))),
        "save-link" => {
            let page = value("url");
            // A browser always sends it whole, so nothing is made of half of one.
            let whole = page.split_once("://").is_some();
            Some(Asked::SaveLink {
                address: link::address(&page).ok().filter(|_| whole)?,
                title: one_line(value("title")),
                words: value("note").trim().to_owned(),
            })
        }
        "shared" => Some(value("on"))
            .filter(|board| is_shared(board))
            .map(Asked::Shared),
        _ => None,
    }
}

/// Whether this is a name that the extension gives a pasteboard, and not another's.
fn is_shared(board: &str) -> bool {
    board.strip_prefix(SHARED_BOARD).is_some_and(|rest| {
        !rest.is_empty()
            && rest
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    })
}

/// The words in a value: decoded, without characters that cannot be seen, and no longer
/// than [`LONGEST`].
fn words(value: &str) -> String {
    let mut text = text::plain(&String::from_utf8_lossy(&percent_bytes(value)));
    let mut end = text.len().min(LONGEST);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
    text
}

/// The address that shows the note at `rel`, for pasting into another app.
pub fn of_note(rel: &Path) -> String {
    format!("{SCHEME}://open?note={}", escaped(&rel.to_string_lossy()))
}

/// The address that has the app collect what was shared from the pasteboard of this name,
/// which begins with [`SHARED_BOARD`].
pub fn to_shared(board: &str) -> String {
    format!("{SCHEME}://shared?on={}", escaped(board))
}

/// The address that puts a web page in the box that saves one to Links. `None` if the note
/// is more than an address can bring.
pub fn to_save_link(page: &str, title: &str, note: &str) -> Option<String> {
    [page, title, note]
        .iter()
        .all(|value| value.len() <= LONGEST)
        .then(|| {
            format!(
                "{SCHEME}://save-link?url={}&title={}&note={}",
                escaped(page),
                escaped(title),
                escaped(note)
            )
        })
}

/// A value as an address has it.
fn escaped(value: &str) -> String {
    let mut written = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            written.push(byte as char);
        } else {
            written.push_str(&format!("%{byte:02X}"));
        }
    }
    written
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn each_address_says_what_it_asks_for() {
        assert_eq!(read("russmd://today"), Some(Asked::Today));
        assert_eq!(read("RUSSMD://Today/"), Some(Asked::Today));
        assert_eq!(read("russmd://"), Some(Asked::Today));
        assert_eq!(read("russmd:todo"), Some(Asked::Todo));
        assert_eq!(
            read("russmd://open?note=Work/Project%20kickoff"),
            Some(Asked::Note("Work/Project kickoff".into()))
        );
        assert_eq!(
            read("russmd://search?x=1&text=caf%C3%A9"),
            Some(Asked::Search("café".into()))
        );
        assert_eq!(
            read("russmd://capture?text=One%0D%0ATwo"),
            Some(Asked::Capture("One\nTwo".into()))
        );
        assert_eq!(
            read("russmd://add-todo?text=Call%0ASam"),
            Some(Asked::AddTodo("Call Sam".into()))
        );
    }

    #[test]
    fn a_page_a_browser_sends_is_read() {
        assert_eq!(
            read(
                "russmd://save-link?url=https%3A%2F%2Fexample.com%2Fa%3Fb%3D1%26c%3D2%23d\
                 &title=One%0ATwo&note=Some%20words%0A"
            ),
            Some(Asked::SaveLink {
                address: "https://example.com/a?b=1&c=2#d".into(),
                title: "One Two".into(),
                words: "Some words".into(),
            })
        );
        for page in [
            "",
            "example.com",
            "file%3A%2F%2F%2Fetc%2Fhosts",
            "javascript%3Aalert(1)",
            "javascript%3A%2F%2Falert(1)",
            "russmd%3A%2F%2Ftoday",
        ] {
            assert_eq!(
                read(&format!("russmd://save-link?url={page}")),
                None,
                "{page}"
            );
        }
    }

    /// What the bookmark runs is what `read` reads.
    #[test]
    fn the_bookmark_sends_what_is_read() {
        assert!(BOOKMARK.starts_with("javascript:"));
        assert!(BOOKMARK.contains("'russmd://save-link?url='"));
        assert!(BOOKMARK.contains("'&title='") && BOOKMARK.contains("'&note='"));
        // A browser may decode these when the bookmark is pasted.
        assert!(!BOOKMARK.contains(['%', '\n', '"']));
    }

    #[test]
    fn what_is_not_an_address_of_the_app_is_left_alone() {
        for address in [
            "",
            "russmd",
            "https://russ.md",
            "russmd://delete?note=Plan",
            "russmd://open",
            "russmd://open?note=%20",
            "russmd-wikilink:Plan",
            "file:relative.md",
        ] {
            assert_eq!(read(address), None, "{address}");
        }
    }

    #[test]
    fn words_are_bounded_and_can_be_seen() {
        assert_eq!(
            read("russmd://capture?text=a%00b%1Bc%09d"),
            Some(Asked::Capture("abc\td".into()))
        );
        // Not text at all, and an escape cut short.
        assert_eq!(
            read("russmd://capture?text=%FF%4"),
            Some(Asked::Capture("\u{fffd}%4".into()))
        );
        let long = format!("russmd://capture?text=a{}", "%C3%A9".repeat(LONGEST));
        let Some(Asked::Capture(text)) = read(&long) else {
            panic!("not read");
        };
        assert_eq!(text.len(), LONGEST - 1);
    }

    #[test]
    fn a_file_is_its_path() {
        let file = |path: &str| Some(Asked::File(PathBuf::from(path)));
        assert_eq!(
            read("file:///Users/sam/My%20notes/a%23b.md"),
            file("/Users/sam/My notes/a#b.md")
        );
        assert_eq!(read("file://localhost/a.md"), file("/a.md"));
    }

    #[test]
    fn a_note_s_address_leads_back_to_it() {
        for rel in ["Plan.md", "Work/Q&A = 100% #1?.md", "Café/Zoë.md"] {
            let address = of_note(Path::new(rel));
            assert_eq!(read(&address), Some(Asked::Note(rel.into())), "{address}");
        }
    }

    #[test]
    fn what_is_shared_arrives_whole() {
        let page = "https://example.com/a?b=1&c=caf%C3%A9#d";
        let address = to_save_link(page, "This & that", "One\nTwo #tag").unwrap();
        assert_eq!(
            read(&address),
            Some(Asked::SaveLink {
                address: page.into(),
                title: "This & that".into(),
                words: "One\nTwo #tag".into(),
            })
        );
    }

    #[test]
    fn only_a_pasteboard_of_the_extension_s_can_be_named() {
        let board = format!("{SHARED_BOARD}1B4E28BA-2FA1-11D2");
        assert_eq!(read(&to_shared(&board)), Some(Asked::Shared(board)));
        // The clipboard, another app's, and one with more in its name than there should be.
        for board in [
            "",
            "Apple CFPasteboard general",
            "com.example.board",
            SHARED_BOARD,
            "md.russ.RussMD.shared.a b",
            "md.russ.RussMD.shared.../x",
        ] {
            assert_eq!(read(&to_shared(board)), None, "{board}");
        }
    }

    #[test]
    fn an_address_is_not_made_of_more_than_it_can_bring() {
        assert!(to_save_link("https://example.com", "", &"a".repeat(LONGEST)).is_some());
        assert!(to_save_link("https://example.com", "", &"a".repeat(LONGEST + 1)).is_none());
    }
}

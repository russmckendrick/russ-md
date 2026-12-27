//! Files a note has with it that are not images (the plan, section 3.21 and decision 39).
//!
//! `![Lease](../assets/2026/12/lease.pdf)` is how a note shows a file, the same mark as an
//! image has, so that another app at least keeps the link. A PDF is drawn as its first
//! page over a card with its name, and a video as a still from it; an image macOS can read and the app cannot, such as a
//! photo from an iPhone, is drawn as an image; anything else is the card alone.

use crate::lang;
use std::time::Duration;

use crate::images;

/// How a file is shown where a note has `![…](…)` for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    /// An image the app draws itself, or something not known to be a file.
    Image,
    /// An image that macOS has to read first.
    Photo,
    /// The first page over a card.
    Pdf,
    /// A still over a card: a video of a kind macOS plays.
    Video,
    /// A card with the file's name, kind and size.
    Card,
}

impl Shown {
    /// Whether it is shown as a file, with its name, and not as an image.
    pub fn is_file(self) -> bool {
        matches!(self, Shown::Pdf | Shown::Video | Shown::Card)
    }
}

/// Whether a file with this name is opened in the app macOS has for it. What opening
/// anything but a PDF or a video would do is not the note's to say, so any other file is
/// shown in Finder.
pub fn opens(name: &str) -> bool {
    shown(name) == Shown::Pdf || describe(name).0 == Sort::Video
}

/// Whether a file that begins like this is a movie of its own, by the first part it says
/// it has. A list of addresses to play from the web can be called `.mp4` too, and what
/// reads a video would fetch them.
pub fn is_movie(head: &[u8]) -> bool {
    let kinds = [
        b"ftyp", b"moov", b"mdat", b"wide", b"free", b"skip", b"pnot",
    ];
    head.get(4..8)
        .is_some_and(|kind| kinds.iter().any(|known| kind == *known))
}

/// How much there is of a file, besides its size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extent {
    Pages(usize),
    Time(Duration),
}

impl Extent {
    /// `3 pages`, or `1:23`.
    pub fn label(self) -> String {
        match self {
            Extent::Pages(1) => lang::files::one_page().into(),
            Extent::Pages(pages) => lang::files::pages(pages),
            Extent::Time(time) => {
                // Nothing that plays is said to last no time at all.
                let seconds = (time.as_secs_f64().round() as u64).max(1);
                let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
                if hours > 0 {
                    format!("{hours}:{minutes:02}:{seconds:02}")
                } else {
                    format!("{minutes}:{seconds:02}")
                }
            }
        }
    }
}

/// How the file an address names is shown. Only the address is looked at.
pub fn shown(address: &str) -> Shown {
    let address = address.trim();
    if crate::reading::scheme(address).is_some() || address.starts_with("//") {
        return Shown::Image;
    }
    let path = address.split(['#', '?']).next().unwrap_or_default();
    let extension = extension(path);
    match extension.as_str() {
        "" => Shown::Image,
        _ if images::Kind::of_name(path).is_some() => Shown::Image,
        "heic" | "heif" | "avif" => Shown::Photo,
        "pdf" => Shown::Pdf,
        "mp4" | "mov" | "m4v" | "3gp" => Shown::Video,
        _ => Shown::Card,
    }
}

fn extension(name: &str) -> String {
    let name = name.rsplit('/').next().unwrap_or(name);
    name.rsplit_once('.')
        .map(|(_, extension)| extension)
        .filter(|extension| {
            (1..=12).contains(&extension.len())
                && extension.bytes().all(|byte| byte.is_ascii_alphanumeric())
        })
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// The sort of file, which decides the mark on its card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Text,
    Sheet,
    Archive,
    Audio,
    Video,
    Code,
    Other,
}

impl Sort {
    pub const ALL: [Sort; 7] = [
        Sort::Text,
        Sort::Sheet,
        Sort::Archive,
        Sort::Audio,
        Sort::Video,
        Sort::Code,
        Sort::Other,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Sort::Text => "text",
            Sort::Sheet => "sheet",
            Sort::Archive => "archive",
            Sort::Audio => "audio",
            Sort::Video => "video",
            Sort::Code => "code",
            Sort::Other => "other",
        }
    }

    /// The mark: a page with its corner turned down, and what it holds. Drawn on the same
    /// grid and with the same stroke as the app's other icons.
    pub fn svg(self) -> &'static str {
        macro_rules! page {
            ($inside:literal) => {
                concat!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M14 2.75H7A2.25 2.25 0 0 0 4.75 5v14A2.25 2.25 0 0 0 7 21.25h10A2.25 2.25 0 0 0 19.25 19V8Z"/><path d="M14 2.75V8h5.25"/>"#,
                    $inside,
                    "</svg>"
                )
            };
        }
        match self {
            Sort::Text => page!(r#"<path d="M8.25 12h7.5M8.25 14.75h7.5M8.25 17.5h4.5"/>"#),
            Sort::Sheet => {
                page!(r#"<path d="M8 11.75h8v6H8ZM8 14.75h8M12 11.75v6"/>"#)
            }
            Sort::Archive => {
                page!(
                    r#"<path d="M10 3v1.5M10 7v1.5M10 11v1.5"/><rect x="8.5" y="14.5" width="3" height="3.5" rx="1"/>"#
                )
            }
            Sort::Audio => {
                page!(r#"<path d="M8.5 13.5v2M11 11.75v5.5M13.5 13v3M16 14v1"/>"#)
            }
            Sort::Video => page!(r#"<path d="M10 11.75v5.5l4.75-2.75Z"/>"#),
            Sort::Code => {
                page!(r#"<path d="M10 12l-2.25 2.5L10 17M14 12l2.25 2.5L14 17"/>"#)
            }
            Sort::Other => page!(""),
        }
    }
}

/// The sort of the file with this name, and what to call it: `Word document`.
pub fn describe(name: &str) -> (Sort, String) {
    let extension = extension(name);
    let upper = extension.to_ascii_uppercase();
    let (sort, called) = match extension.as_str() {
        "pdf" => (Sort::Text, lang::common::pdf().to_owned()),
        "doc" | "docx" => (Sort::Text, lang::files::word_document().into()),
        "pages" => (Sort::Text, lang::files::pages_document().into()),
        "txt" => (Sort::Text, lang::files::plain_text().into()),
        "md" | "markdown" => (Sort::Text, lang::common::markdown().into()),
        "rtf" | "odt" | "epub" => (Sort::Text, lang::files::document(&upper)),
        "ppt" | "pptx" => (Sort::Text, lang::files::powerpoint_presentation().into()),
        "key" => (Sort::Text, lang::files::keynote_presentation().into()),
        "xls" | "xlsx" => (Sort::Sheet, lang::files::excel_workbook().into()),
        "numbers" => (Sort::Sheet, lang::files::numbers_spreadsheet().into()),
        "csv" | "tsv" => (Sort::Sheet, lang::files::table(&upper)),
        "zip" | "gz" | "tgz" | "tar" | "7z" | "rar" | "bz2" | "xz" | "zst" => {
            (Sort::Archive, lang::files::archive(&upper))
        }
        "dmg" | "iso" => (Sort::Archive, lang::files::disk_image().into()),
        "mp3" | "m4a" | "wav" | "aac" | "flac" | "aif" | "aiff" | "ogg" | "opus" => {
            (Sort::Audio, lang::files::audio(&upper))
        }
        "mp4" | "mov" | "m4v" | "3gp" | "mkv" | "webm" | "avi" | "mpg" | "mpeg" | "wmv" => {
            (Sort::Video, lang::files::video(&upper))
        }
        "html" | "htm" => (Sort::Code, lang::files::web_page().into()),
        "json" | "yaml" | "yml" | "toml" | "xml" | "plist" | "js" | "ts" | "css" | "py" | "rs"
        | "swift" | "sh" | "go" | "rb" | "c" | "h" | "cpp" | "sql" | "tf" | "entitlements" => {
            (Sort::Code, lang::files::file(&upper))
        }
        "" => (Sort::Other, lang::common::file().into()),
        _ if extension.len() > 5 => (Sort::Other, lang::common::file().into()),
        _ => (Sort::Other, lang::files::file(&upper)),
    };
    (sort, called)
}

/// The line under a file's name: `PDF · 3 pages · 1.2 MB`.
pub fn detail(name: &str, size: u64, extent: Option<Extent>) -> String {
    let mut parts = vec![describe(name).1];
    parts.extend(extent.map(Extent::label));
    parts.push(size_label(size));
    parts.join(" \u{b7} ")
}

/// A size as Finder writes it, in thousands.
pub fn size_label(size: u64) -> String {
    match size {
        1 => lang::files::one_byte().into(),
        0..1_000 => lang::files::bytes(size),
        1_000..999_500 => lang::files::kb(format_args!("{:.0}", size as f64 / 1e3)),
        999_500..999_950_000 => lang::common::mb(format_args!("{:.1}", size as f64 / 1e6)),
        _ => lang::files::gb(format_args!("{:.2}", size as f64 / 1e9)),
    }
}

/// Where a file dropped at `offset` goes: after the line it was dropped on, as a block of
/// its own. Gives the place, and what has to be written before and after the link there.
/// Front matter is never written in.
pub fn drop_place(text: &str, offset: usize) -> (usize, &'static str, &'static str) {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    let start = crate::passage::body_start(text);
    let offset = offset.max(start);
    let line = text[start..offset]
        .rfind('\n')
        .map_or(start, |at| start + at + 1);
    let end = text[offset..]
        .find('\n')
        .map_or(text.len(), |at| offset + at);
    let end = if text[..end].ends_with('\r') && end > line {
        end - 1
    } else {
        end
    };
    let blank = |text: &str| text.trim().is_empty();
    let before = if !blank(&text[line..end]) {
        "\n\n"
    } else {
        let above = text[start..line].trim_end_matches(['\n', '\r']);
        let above = &text[start + above.len()..line];
        if line == start || above.matches('\n').count() > 1 {
            ""
        } else {
            "\n"
        }
    };
    let below = text[end..].trim_start_matches('\r');
    let mut lines = below.strip_prefix('\n').unwrap_or(below).split('\n');
    let after = if lines.next().is_none_or(blank) {
        ""
    } else {
        "\n"
    };
    (end, before, after)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_shown_by_its_kind() {
        assert_eq!(shown("../assets/a%20b.PDF"), Shown::Pdf);
        assert_eq!(shown("a.svg"), Shown::Image);
        assert_eq!(shown("IMG_1.HEIC"), Shown::Photo);
        assert_eq!(shown("a.zip#x"), Shown::Card);
        // Nothing on the network is a file, and a name with no kind is left as it was.
        assert_eq!(shown("https://example.com/a.pdf"), Shown::Image);
        assert_eq!(shown("//example.com/a.pdf"), Shown::Image);
        assert_eq!(shown("notes/plan"), Shown::Image);
    }

    #[test]
    fn a_file_is_described_in_words() {
        assert_eq!(
            detail("a.pdf", 1_234_567, Some(Extent::Pages(3))),
            "PDF · 3 pages · 1.2 MB"
        );
        assert_eq!(
            detail("a.pdf", 999, Some(Extent::Pages(1))),
            "PDF · 1 page · 999 bytes"
        );
        assert_eq!(detail("a.docx", 45_300, None), "Word document · 45 KB");
        assert_eq!(detail("a.cer", 1, None), "CER file · 1 byte");
        assert_eq!(detail("a.certSigningRequest", 0, None), "File · 0 bytes");
        assert_eq!(describe("film.MP4"), (Sort::Video, "MP4 video".into()));
    }

    #[test]
    fn a_video_is_a_card_with_its_length_and_opens() {
        assert_eq!(shown("../assets/a.MP4"), Shown::Video);
        // Not one macOS can take a still from, but there may be an app that plays it.
        assert_eq!(shown("a.mkv"), Shown::Card);
        assert!(opens("a.mov") && opens("a.mkv") && opens("a.pdf"));
        assert!(!opens("a.command") && !opens("a.mp3") && !opens("a.mp4.app"));
        let of = |seconds| Extent::Time(Duration::from_secs_f64(seconds)).label();
        assert_eq!(
            [of(0.2), of(62.6), of(600.), of(3_725.)],
            ["0:01", "1:03", "10:00", "1:02:05"]
        );
        assert_eq!(
            detail(
                "a.mp4",
                2_000_000,
                Some(Extent::Time(Duration::from_secs(5)))
            ),
            "MP4 video · 0:05 · 2.0 MB"
        );
    }

    #[test]
    fn a_playlist_with_a_video_s_name_is_not_a_movie() {
        assert!(is_movie(b"\0\0\0\x20ftypisom"));
        assert!(is_movie(b"\0\0\0\x08wide\0\0"));
        assert!(!is_movie(
            b"#EXTM3U\n#EXT-X-VERSION:3\nhttps://example.com/a.ts"
        ));
        assert!(!is_movie(b"ftyp"));
    }

    #[test]
    fn a_dropped_file_is_a_block_of_its_own() {
        let put = |text: &str, at: usize| {
            let (at, before, after) = drop_place(text, at);
            format!("{}{before}@{after}{}", &text[..at], &text[at..])
        };
        assert_eq!(put("", 0), "@");
        assert_eq!(put("One\nTwo", 1), "One\n\n@\n\nTwo");
        assert_eq!(put("One\n\nTwo\n", 1), "One\n\n@\n\nTwo\n");
        assert_eq!(put("One\n\nTwo\n", 9), "One\n\nTwo\n\n@");
        assert_eq!(put("One\n\n\nTwo", 5), "One\n\n@\n\nTwo");
        assert_eq!(put("One\r\nTwo", 1), "One\n\n@\n\r\nTwo");
        assert_eq!(put("---\na: 1\n---\nOne", 2), "---\na: 1\n---\nOne\n\n@");
    }
}

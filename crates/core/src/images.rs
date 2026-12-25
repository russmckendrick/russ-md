//! Images added to a note: pasted, dropped, or fetched once from an address (the plan,
//! sections 3.4 and 3.7, and decision 26).
//!
//! Every image the app adds is a file in `assets/` at the top of the notes folder, filed
//! by the year and month it was added (`assets/2026/12/`), and linked from the note with
//! an ordinary markdown image whose address is relative to the note.
//! Nothing here reads the network; [`crate::fetch`] does that, once, when the user adds
//! an image by its address, and hands the bytes to [`save`].
//!
//! - A pasted image has no name, so it is named for the moment it was pasted:
//!   `2026-12-19-143212.png`.
//! - A dropped file and a fetched one keep their own name, made safe for a file.
//! - A file is never replaced. A name that is taken gets a number (`chart 2.png`), unless
//!   the file of that name already holds exactly these bytes, in which case it is used as
//!   it is and nothing is written.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};

use crate::dates::Date;
use crate::{Error, Result, vault};

/// The folder in the notes folder that holds the images notes show.
pub const ASSETS_FOLDER: &str = "assets";

/// The folder an image added on `date` goes in, inside the notes folder: `assets/2026/12`.
/// Filing by year and month keeps any one folder to a month's images, and a note that is
/// renamed or moved leaves its images where they are.
pub fn folder_for(date: Date) -> PathBuf {
    Path::new(ASSETS_FOLDER)
        .join(format!("{:04}", date.year()))
        .join(format!("{:02}", date.month()))
}

/// Whether a path inside the notes folder is in one of the folders [`folder_for`] names.
/// Markdown there is a file some note has with it, and not a note.
pub fn is_filed(rel: &Path) -> bool {
    let mut pieces = rel.iter().map(|piece| piece.to_string_lossy());
    let digits = |piece: Option<std::borrow::Cow<'_, str>>, length: usize| {
        piece.is_some_and(|piece| {
            piece.len() == length && piece.bytes().all(|byte| byte.is_ascii_digit())
        })
    };
    pieces.next().is_some_and(|first| first == ASSETS_FOLDER)
        && digits(pieces.next(), 4)
        && digits(pieces.next(), 2)
}

/// The kinds of image a note can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Png,
    Jpeg,
    Gif,
    Webp,
    Svg,
    Bmp,
    Tiff,
    Ico,
}

impl Kind {
    /// The extension a file of this kind is saved with.
    pub fn extension(self) -> &'static str {
        match self {
            Kind::Png => "png",
            Kind::Jpeg => "jpg",
            Kind::Gif => "gif",
            Kind::Webp => "webp",
            Kind::Svg => "svg",
            Kind::Bmp => "bmp",
            Kind::Tiff => "tiff",
            Kind::Ico => "ico",
        }
    }

    /// The media type, as an exported page names an image it carries.
    pub fn mime(self) -> &'static str {
        match self {
            Kind::Png => "image/png",
            Kind::Jpeg => "image/jpeg",
            Kind::Gif => "image/gif",
            Kind::Webp => "image/webp",
            Kind::Svg => "image/svg+xml",
            Kind::Bmp => "image/bmp",
            Kind::Tiff => "image/tiff",
            Kind::Ico => "image/x-icon",
        }
    }

    /// The kind a file name's extension claims, whatever its case.
    pub fn of_name(name: &str) -> Option<Kind> {
        let (_, extension) = name.rsplit_once('.')?;
        Some(match extension.to_ascii_lowercase().as_str() {
            "png" | "apng" => Kind::Png,
            "jpg" | "jpeg" => Kind::Jpeg,
            "gif" => Kind::Gif,
            "webp" => Kind::Webp,
            "svg" => Kind::Svg,
            "bmp" => Kind::Bmp,
            "tif" | "tiff" => Kind::Tiff,
            "ico" => Kind::Ico,
            _ => return None,
        })
    }

    /// The kind of image these bytes are, read from how they begin. A file's name and
    /// what a server says about it are not believed: this is.
    pub fn sniff(bytes: &[u8]) -> Option<Kind> {
        if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]) {
            return Some(Kind::Png);
        }
        if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
            return Some(Kind::Jpeg);
        }
        if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
            return Some(Kind::Gif);
        }
        if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
            return Some(Kind::Webp);
        }
        if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") {
            return Some(Kind::Tiff);
        }
        // A bitmap begins `BM`, its size, and four bytes that are always nothing.
        if bytes.len() >= 26 && bytes.starts_with(b"BM") && bytes[6..10] == [0, 0, 0, 0] {
            return Some(Kind::Bmp);
        }
        if bytes.len() >= 22 && bytes.starts_with(&[0, 0, 1, 0]) && bytes[4] != 0 && bytes[5] == 0 {
            return Some(Kind::Ico);
        }
        if is_svg(bytes) {
            return Some(Kind::Svg);
        }
        None
    }
}

/// Whether a PNG says it is animated. Its parts are stepped over until the one that says
/// so, which has to come before the picture, so little of a large file is read.
pub fn is_animated_png(file: &mut (impl Read + Seek)) -> std::io::Result<bool> {
    let mut head = [0; 8];
    file.read_exact(&mut head)?;
    if head != [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a] {
        return Ok(false);
    }
    loop {
        // How long the part is and what it is, then the part, then four bytes of checksum.
        file.read_exact(&mut head)?;
        let [a, b, c, d, kind @ ..] = head;
        match &kind {
            b"acTL" => return Ok(true),
            b"IDAT" | b"IEND" => return Ok(false),
            _ => {
                let long = i64::from(u32::from_be_bytes([a, b, c, d]));
                file.seek(SeekFrom::Current(long + 4))?;
            }
        }
    }
}

/// Whether the bytes are an SVG drawing: text whose first element is `<svg`.
fn is_svg(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(4096)];
    let head = String::from_utf8_lossy(head);
    let mut rest = head.trim_start_matches('\u{feff}').trim_start();
    loop {
        if rest.starts_with("<svg") {
            return true;
        }
        // An XML declaration, a document type and comments may come first.
        let skipped = if rest.starts_with("<?") {
            rest.find("?>").map(|end| end + 2)
        } else if rest.starts_with("<!--") {
            rest.find("-->").map(|end| end + 3)
        } else if rest.starts_with("<!") {
            rest.find('>').map(|end| end + 1)
        } else {
            None
        };
        match skipped {
            Some(skipped) => rest = rest[skipped..].trim_start(),
            None => return false,
        }
    }
}

/// An image that is now a file in the notes folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Added {
    /// Where it is, as a path inside the notes folder: `assets/2026/12/chart.png`.
    pub rel: PathBuf,
    /// Whether a file was written. `false` when a file holding exactly these bytes was
    /// there already, or the image was in the notes folder to begin with.
    pub written: bool,
}

/// The name a pasted image is given: the moment it was pasted, as [`crate::dates::Clock::stamp`]
/// writes it, and the extension of its kind.
pub fn pasted_name(stamp: &str, kind: Kind) -> String {
    format!("{stamp}.{}", kind.extension())
}

/// Saves an image added on `date` into its month's folder in `assets/`, under `name` or a
/// name close to it, and says where.
///
/// The bytes must be an image; anything else is refused, whatever it is called. The
/// name is made safe for a file and given the extension of what the bytes are, so a PNG
/// called `photo.jpg` is saved as `photo.png`. The file appears whole or not at all, and
/// no file is ever replaced.
pub fn save(root: &Path, date: Date, name: &str, bytes: &[u8]) -> Result<Added> {
    let kind = Kind::sniff(bytes).ok_or_else(|| Error::Format {
        what: "the image",
        path: PathBuf::from(name),
        detail: "it is not an image Russ.MD can show (PNG, JPEG, GIF, WebP, SVG, BMP, TIFF or ICO)"
            .into(),
    })?;
    save_named(
        root,
        date,
        &safe_stem(name),
        kind.extension(),
        bytes,
        "the image",
    )
}

/// Saves a file that came with a note into the folder for `date`, as [`save`] does an
/// image. One that is an image is saved as one; any other keeps the extension it has.
/// The importer uses this: a note from another app may have a PDF or a recording with it.
pub fn save_file(root: &Path, date: Date, name: &str, bytes: &[u8]) -> Result<Added> {
    if Kind::sniff(bytes).is_some() {
        return save(root, date, name, bytes);
    }
    let extension: String = Path::new(name)
        .extension()
        .map(|extension| extension.to_string_lossy().into_owned())
        .unwrap_or_default()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(12)
        .collect();
    let extension = if extension.is_empty() {
        "bin"
    } else {
        &extension
    };
    save_named(root, date, &safe_stem(name), extension, bytes, "the file")
}

/// Writes `bytes` to the folder for `date` as `stem.extension`, or under that name with a
/// number when another file has it.
fn save_named(
    root: &Path,
    date: Date,
    stem: &str,
    extension: &str,
    bytes: &[u8],
    what: &'static str,
) -> Result<Added> {
    let folder = folder_for(date);
    let dir = vault::resolve(root, &folder)?;
    std::fs::create_dir_all(&dir).map_err(|error| Error::io("create", &dir, error))?;
    let mut number = 1u32;
    loop {
        let file = if number == 1 {
            format!("{stem}.{extension}")
        } else {
            format!("{stem} {number}.{extension}")
        };
        let rel = folder.join(&file);
        let path = vault::resolve(root, &rel)?;
        if crate::fs::create_atomic(&path, bytes)? {
            return Ok(Added { rel, written: true });
        }
        // The name is taken. If it is this very image, there is nothing to add.
        if std::fs::read(&path).is_ok_and(|there| there == bytes) {
            return Ok(Added {
                rel,
                written: false,
            });
        }
        number += 1;
        if number > 10_000 {
            return Err(Error::Format {
                what,
                path,
                detail: "no free name could be found for it in assets".into(),
            });
        }
    }
}

/// The images that go to the Trash with a note: those in `assets/` that `text`, the note
/// at `rel`, shows and that none of `others` mentions. `others` are the texts of every
/// other note, or `None` when they could not all be read, and then none go.
///
/// An image counts as mentioned when its file name is anywhere in another note, written
/// plainly or as an address writes it. That keeps an image another note shows in a way
/// the app does not read, such as HTML or a wiki link, at the cost of now and then
/// keeping one that only shares a name with something written elsewhere. An image
/// outside `assets/` was put there by someone, not by the app, and is never taken.
pub fn going_with(text: &str, rel: &Path, others: Option<&[&str]>) -> Vec<PathBuf> {
    let Some(others) = others else {
        return Vec::new();
    };
    crate::links::images_shown(text, rel)
        .into_iter()
        .filter(|image| image.starts_with(ASSETS_FOLDER) && image.components().count() > 1)
        .filter(|image| {
            let Some(name) = image.file_name().map(|name| name.to_string_lossy()) else {
                return false;
            };
            let written = address(Path::new(""), Path::new(name.as_ref()));
            !others
                .iter()
                .any(|other| other.contains(name.as_ref()) || other.contains(&written))
        })
        .collect()
}

/// The largest file that is copied into the notes folder. Notes are often synced, and a
/// film does not belong with them.
const LARGEST_ADDED: u64 = 500_000_000;

/// Adds the file at `source`, which may be anywhere on the disk, to the notes folder. A
/// file that is already inside the notes folder is used where it is, and nothing is
/// copied; one from elsewhere is copied into the folder for `date`. A file named as an
/// image that holds something else is refused, and so is a folder.
pub fn add_file(root: &Path, date: Date, source: &Path) -> Result<Added> {
    let refused = |detail: &str| Error::Format {
        what: "the file",
        path: source.to_path_buf(),
        detail: detail.into(),
    };
    let about = std::fs::metadata(source).map_err(|error| Error::io("read", source, error))?;
    if about.is_dir() {
        return Err(refused(
            "it is a folder, and only files can be added to a note",
        ));
    }
    let name = source
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let rel = inside(root, source);
    if rel.is_none() && about.len() > LARGEST_ADDED {
        return Err(refused(
            "it is larger than 500 MB, the most that is copied into the notes folder",
        ));
    }
    let named_image = Kind::of_name(&name).is_some();
    if let Some(rel) = rel.as_ref().filter(|_| !named_image) {
        return Ok(Added {
            rel: rel.clone(),
            written: false,
        });
    }
    let bytes = std::fs::read(source).map_err(|error| Error::io("read", source, error))?;
    if named_image && Kind::sniff(&bytes).is_none() {
        return Err(refused(
            "it is not an image Russ.MD can show (PNG, JPEG, GIF, WebP, SVG, BMP, TIFF or ICO)",
        ));
    }
    match rel {
        Some(rel) => Ok(Added {
            rel,
            written: false,
        }),
        None => save_file(root, date, &name, &bytes),
    }
}

/// The path of `path` inside the notes folder, when it is in it and not hidden.
fn inside(root: &Path, path: &Path) -> Option<PathBuf> {
    let root = std::fs::canonicalize(root).ok()?;
    let path = std::fs::canonicalize(path).ok()?;
    let rel = path.strip_prefix(&root).ok()?;
    vault::resolve(&root, rel).ok()?;
    Some(rel.to_path_buf())
}

/// A file name's stem made safe to save under: no folders, no characters a file system
/// or a sync client objects to, no leading dot, and not empty.
fn safe_stem(name: &str) -> String {
    // Only the last piece of a path is a name; an address may have handed over more.
    let name = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let stem = match name.rsplit_once('.') {
        Some((stem, extension))
            if !stem.is_empty() && extension.len() <= 5 && !extension.contains(' ') =>
        {
            stem
        }
        _ => name,
    };
    let cleaned: String = stem
        .chars()
        .map(|c| match c {
            ':' | '*' | '?' | '"' | '<' | '>' | '|' | '#' | '%' | '[' | ']' | '(' | ')' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    let cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let cleaned = cleaned.trim_matches(['.', ' ']).to_owned();
    let cleaned: String = cleaned.chars().take(80).collect();
    let cleaned = cleaned.trim_end().to_owned();
    if cleaned.is_empty() {
        "image".to_owned()
    } else {
        cleaned
    }
}

/// The address that, written in the note at `from`, names the file at `to`. Both are
/// paths inside the notes folder. The address is relative to the note's own folder
/// (`../assets/chart.png`), with `/` between its pieces and anything a markdown address
/// cannot hold written as `%XX`.
pub fn address(from: &Path, to: &Path) -> String {
    let names = |path: &Path| -> Vec<String> {
        path.components()
            .filter_map(|piece| match piece {
                Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect()
    };
    let mut folder = names(from);
    folder.pop();
    let target = names(to);
    let shared = folder
        .iter()
        .zip(target.iter().take(target.len().saturating_sub(1)))
        .take_while(|(a, b)| a == b)
        .count();
    let mut pieces: Vec<String> = vec!["..".to_owned(); folder.len() - shared];
    pieces.extend(target[shared..].iter().map(|piece| encode(piece)));
    pieces.join("/")
}

/// One piece of a path as an address holds it. Letters, digits and the marks that mean
/// nothing to markdown or to an address stay; a space and everything else become `%XX`.
fn encode(piece: &str) -> String {
    let mut encoded = String::with_capacity(piece.len());
    for c in piece.chars() {
        let plain = c.is_alphanumeric()
            || matches!(
                c,
                '-' | '_' | '.' | '~' | '!' | '$' | '&' | '\'' | '+' | ',' | ';' | '=' | '@'
            );
        if plain {
            encoded.push(c);
        } else {
            let mut buffer = [0u8; 4];
            for byte in c.encode_utf8(&mut buffer).bytes() {
                encoded.push_str(&format!("%{byte:02X}"));
            }
        }
    }
    encoded
}

/// The markdown that shows the image at `image` in the note at `note`, both paths inside
/// the notes folder: `![alt](../assets/chart.png)`.
pub fn markdown(note: &Path, image: &Path, alt: &str) -> String {
    let alt: String = alt
        .chars()
        .map(|c| match c {
            '[' | ']' | '\n' | '\r' => ' ',
            c => c,
        })
        .collect();
    format!("![{}]({})", alt.trim(), address(note, image))
}

/// An image's markdown, `![old](…)`, with `alt` for its description. `None` when `written`
/// is not an image with an address of its own: in `![chart]` the words are also the name
/// of where the image is. An image with a link round it keeps the link, and a link with no
/// image in it has its words changed.
pub fn described(written: &str, alt: &str) -> Option<String> {
    if let Some(linked) = written
        .strip_prefix('[')
        .filter(|rest| rest.starts_with("!["))
    {
        return described(linked, alt).map(|image| format!("[{image}"));
    }
    let mark = if written.starts_with('!') { "![" } else { "[" };
    let inner = written.strip_prefix(mark)?;
    let mut depth = 0usize;
    let mut escaped = false;
    let end = inner.char_indices().find_map(|(at, c)| {
        if std::mem::take(&mut escaped) {
            return None;
        }
        match c {
            '\\' => escaped = true,
            '[' => depth += 1,
            ']' if depth == 0 => return Some(at),
            ']' => depth -= 1,
            _ => {}
        }
        None
    })?;
    let rest = &inner[end + 1..];
    let own_address = rest.starts_with('(') || (rest.starts_with('[') && !rest.starts_with("[]"));
    if !own_address {
        return None;
    }
    Some(format!("{mark}{}]{rest}", plainly(alt.trim())))
}

/// `words` written so that markdown shows them as they are, on one line and in brackets.
/// A mark that would mean nothing where it is, as in `a_b`, is left alone.
pub(crate) fn plainly(words: &str) -> String {
    let mut clean = String::with_capacity(words.len());
    let mut before = None;
    for (at, c) in words.char_indices() {
        let rest = &words[at + c.len_utf8()..];
        let marks = match c {
            '[' | ']' | '\\' | '*' | '`' | '<' | '~' | '^' => true,
            '_' => {
                let letter = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
                !(letter(before) && letter(rest.chars().next()))
            }
            '&' => crate::page::entity(&words[at..]).is_some(),
            _ => false,
        };
        if marks {
            clean.push('\\');
        }
        clean.push(if matches!(c, '\n' | '\r') { ' ' } else { c });
        before = Some(c);
    }
    clean
}

/// The text shown in place of an image when it cannot be seen: the file's name without
/// its extension. A file that is not an image is called by its whole name.
pub fn alt_for(image: &Path) -> String {
    use crate::attachment::shown;
    let name = image.file_name().map(|name| name.to_string_lossy());
    if let Some(name) = name
        && shown(&name).is_file()
    {
        return name.into_owned();
    }
    image
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
pub(crate) mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn a_png_is_known_to_be_animated_by_what_comes_before_its_picture() {
        let png = |parts: &[(&[u8; 4], usize)]| {
            let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
            for (kind, long) in parts {
                bytes.extend(u32::try_from(*long).unwrap().to_be_bytes());
                bytes.extend(*kind);
                bytes.extend(vec![0; long + 4]);
            }
            std::io::Cursor::new(bytes)
        };
        let animated =
            |parts: &[(&[u8; 4], usize)]| is_animated_png(&mut png(parts)).unwrap_or_default();
        assert!(animated(&[(b"IHDR", 13), (b"iCCP", 900), (b"acTL", 8)]));
        assert!(!animated(&[(b"IHDR", 13), (b"IDAT", 40), (b"acTL", 8)]));
        // One that is cut short, and something else.
        assert!(is_animated_png(&mut png(&[(b"IHDR", 13)])).is_err());
        assert!(!is_animated_png(&mut std::io::Cursor::new(b"GIF89a, and more")).unwrap());
        assert_eq!(Kind::of_name("a.APNG"), Some(Kind::Png));
    }

    #[test]
    fn a_description_is_changed_and_the_address_is_not() {
        let to = |written, alt| described(written, alt);
        assert_eq!(
            to("![](a.png)", "A cat").as_deref(),
            Some("![A cat](a.png)")
        );
        assert_eq!(
            to("![a [b] c\\]](x(1).png \"T\")", " new\n").as_deref(),
            Some("![new](x(1).png \"T\")")
        );
        assert_eq!(to("![a](b)", "x[1]").as_deref(), Some("![x\\[1\\]](b)"));
        assert_eq!(to("![a][ref]", "b").as_deref(), Some("![b][ref]"));
        assert_eq!(to("![ref]", "b"), None);
        assert_eq!(to("![ref][]", "b"), None);
        assert_eq!(to("text", "b"), None);
        assert_eq!(
            to("[a](https://a.com \"a.com\")", "*b_c* & &amp; _d").as_deref(),
            Some("[\\*b_c\\* & \\&amp; \\_d](https://a.com \"a.com\")")
        );
    }

    /// The smallest PNG there is: one transparent pixel.
    pub(crate) const PNG: &[u8] = &[
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f,
        0x15, 0xc4, 0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x00,
        0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0d, 0x0a, 0x2d, 0xb4, 0x00, 0x00, 0x00, 0x00, 0x49,
        0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ];

    #[test]
    fn the_kind_of_an_image_is_read_from_its_bytes() {
        assert_eq!(Kind::sniff(PNG), Some(Kind::Png));
        assert_eq!(
            Kind::sniff(&[0xff, 0xd8, 0xff, 0xe0, 0, 0]),
            Some(Kind::Jpeg)
        );
        assert_eq!(Kind::sniff(b"GIF89a...."), Some(Kind::Gif));
        assert_eq!(Kind::sniff(b"RIFF\x10\0\0\0WEBPVP8 "), Some(Kind::Webp));
        assert_eq!(Kind::sniff(b"II*\0rest"), Some(Kind::Tiff));
        assert_eq!(
            Kind::sniff(b"<?xml version=\"1.0\"?>\n<!-- drawn -->\n<svg xmlns=\"x\"></svg>"),
            Some(Kind::Svg)
        );
        assert_eq!(Kind::sniff(b"<svg viewBox=\"0 0 1 1\"/>"), Some(Kind::Svg));
        // A page that mentions a drawing is not one, and neither is plain text.
        assert_eq!(Kind::sniff(b"<html><body><svg></svg></body></html>"), None);
        assert_eq!(Kind::sniff(b"# A note\n"), None);
        assert_eq!(Kind::sniff(b""), None);
    }

    #[test]
    fn the_kind_a_name_claims() {
        assert_eq!(Kind::of_name("Photo.JPEG"), Some(Kind::Jpeg));
        assert_eq!(Kind::of_name("a.b.png"), Some(Kind::Png));
        assert_eq!(Kind::of_name("notes.md"), None);
        assert_eq!(Kind::of_name("png"), None);
    }

    fn day() -> Date {
        Date::new(2026, 12, 20).unwrap()
    }

    #[test]
    fn images_are_filed_by_year_and_month() {
        assert_eq!(folder_for(day()), Path::new("assets/2026/12"));
        assert_eq!(
            folder_for(Date::new(2027, 1, 3).unwrap()),
            Path::new("assets/2027/01")
        );
        let folder = tempfile::tempdir().unwrap();
        let december = save(folder.path(), day(), "chart.png", PNG).unwrap();
        let january = save(
            folder.path(),
            Date::new(2027, 1, 3).unwrap(),
            "chart.png",
            PNG,
        )
        .unwrap();
        assert_eq!(december.rel, Path::new("assets/2026/12/chart.png"));
        assert_eq!(january.rel, Path::new("assets/2027/01/chart.png"));
        assert!(january.written);
    }

    #[test]
    fn an_image_is_saved_into_assets_whole() {
        let folder = tempfile::tempdir().unwrap();
        let added = save(folder.path(), day(), "chart.png", PNG).unwrap();
        assert_eq!(added.rel, Path::new("assets/2026/12/chart.png"));
        assert!(added.written);
        assert_eq!(
            fs::read(folder.path().join("assets/2026/12/chart.png")).unwrap(),
            PNG
        );
        // Nothing else is left in the folder: no temporary file, no hidden file.
        let left: Vec<_> = fs::read_dir(folder.path().join("assets/2026/12"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(left, ["chart.png"]);
    }

    #[test]
    fn the_same_image_twice_is_one_file_and_another_of_the_name_gets_a_number() {
        let folder = tempfile::tempdir().unwrap();
        save(folder.path(), day(), "chart.png", PNG).unwrap();
        let again = save(folder.path(), day(), "chart.png", PNG).unwrap();
        assert_eq!(again.rel, Path::new("assets/2026/12/chart.png"));
        assert!(!again.written);

        let mut other = PNG.to_vec();
        other.push(0);
        let second = save(folder.path(), day(), "chart.png", &other).unwrap();
        assert_eq!(second.rel, Path::new("assets/2026/12/chart 2.png"));
        assert!(second.written);
        // The first is exactly as it was.
        assert_eq!(
            fs::read(folder.path().join("assets/2026/12/chart.png")).unwrap(),
            PNG
        );
        let third = save(folder.path(), day(), "chart.png", &other).unwrap();
        assert_eq!(third.rel, Path::new("assets/2026/12/chart 2.png"));
        assert!(!third.written);
    }

    #[test]
    fn the_extension_follows_what_the_bytes_are() {
        let folder = tempfile::tempdir().unwrap();
        let added = save(folder.path(), day(), "photo.jpg", PNG).unwrap();
        assert_eq!(added.rel, Path::new("assets/2026/12/photo.png"));
        let added = save(folder.path(), day(), "download", PNG).unwrap();
        assert_eq!(added.rel, Path::new("assets/2026/12/download.png"));
    }

    #[test]
    fn what_is_not_an_image_is_refused_and_nothing_is_written() {
        let folder = tempfile::tempdir().unwrap();
        let error = save(folder.path(), day(), "page.png", b"<html></html>").unwrap_err();
        assert!(error.to_string().contains("not an image"), "{error}");
        assert!(!folder.path().join("assets/2026/12/page.png").exists());
    }

    #[test]
    fn only_images_in_assets_that_no_other_note_mentions_go_with_a_note() {
        let note = Path::new("Work/Plan.md");
        let text = "![](../assets/2026/12/a.png) ![b](../assets/2026/12/b%20c.png)\n\
                    ![again](../assets/2026/12/b%20c.png) ![web](https://example.com/w.png)\n\
                    ![mine](pictures/p.png) [a link](../assets/2026/12/d.png) ![](../assets)\n\
                    ![shared](../assets/2026/12/e.png) ![in html](../assets/old.png)\n";
        let others = [
            "# Other\n\n![](assets/2026/12/a.png)\n",
            "<img src=\"../assets/old.png\">",
            "Mentions e.png in passing.",
        ];
        assert_eq!(
            going_with(text, note, Some(&others)),
            [PathBuf::from("assets/2026/12/b c.png")]
        );
        // When not every other note could be read, nothing goes.
        assert!(going_with(text, note, None).is_empty());
        // A name written as an address writes it counts as mentioned.
        assert!(going_with(text, note, Some(&["see assets/2026/12/b%20c.png"])).len() == 3);
    }

    #[test]
    fn a_name_is_made_safe_for_a_file() {
        assert_eq!(safe_stem("chart.png"), "chart");
        assert_eq!(safe_stem("../../etc/passwd"), "passwd");
        assert_eq!(safe_stem(".hidden.png"), "hidden");
        assert_eq!(safe_stem("a:b*c?.png"), "a b c");
        assert_eq!(
            safe_stem("Screenshot 2026-12-19 at 14.32.12.png"),
            "Screenshot 2026-12-19 at 14.32.12"
        );
        assert_eq!(safe_stem("v1.2 release notes"), "v1.2 release notes");
        assert_eq!(safe_stem("...."), "image");
        assert_eq!(safe_stem(""), "image");
        assert_eq!(safe_stem("100%[done](x).png"), "100 done x");
    }

    #[test]
    fn a_pasted_image_is_named_for_the_moment() {
        assert_eq!(
            pasted_name("2026-12-19-143212", Kind::Png),
            "2026-12-19-143212.png"
        );
    }

    #[test]
    fn a_dropped_file_is_copied_and_the_original_is_left() {
        let folder = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        let source = elsewhere.path().join("Team photo.png");
        fs::write(&source, PNG).unwrap();
        let added = add_file(folder.path(), day(), &source).unwrap();
        assert_eq!(added.rel, Path::new("assets/2026/12/Team photo.png"));
        assert!(added.written);
        assert_eq!(fs::read(&source).unwrap(), PNG);

        let text = elsewhere.path().join("notes.txt");
        fs::write(&text, "hello").unwrap();
        let added = add_file(folder.path(), day(), &text).unwrap();
        assert_eq!(added.rel, Path::new("assets/2026/12/notes.txt"));
        // Not a folder, nor something else under an image's name.
        assert!(add_file(folder.path(), day(), elsewhere.path()).is_err());
        let false_image = elsewhere.path().join("false.png");
        fs::write(&false_image, "hello").unwrap();
        assert!(add_file(folder.path(), day(), &false_image).is_err());
        assert!(add_file(folder.path(), day(), &elsewhere.path().join("gone.png")).is_err());
    }

    #[test]
    fn a_file_already_in_the_notes_folder_is_used_where_it_is() {
        let folder = tempfile::tempdir().unwrap();
        fs::create_dir_all(folder.path().join("Work/pictures")).unwrap();
        let source = folder.path().join("Work/pictures/plan.png");
        fs::write(&source, PNG).unwrap();
        let added = add_file(folder.path(), day(), &source).unwrap();
        assert_eq!(added.rel, Path::new("Work/pictures/plan.png"));
        assert!(!added.written);
        assert!(!folder.path().join("assets").exists());
    }

    #[test]
    fn the_address_is_relative_to_the_note() {
        let image = Path::new("assets/chart.png");
        assert_eq!(address(Path::new("Note.md"), image), "assets/chart.png");
        assert_eq!(
            address(Path::new("Work/Note.md"), image),
            "../assets/chart.png"
        );
        assert_eq!(
            address(Path::new("Work/2026/Note.md"), image),
            "../../assets/chart.png"
        );
        assert_eq!(address(Path::new("assets/Note.md"), image), "chart.png");
        assert_eq!(
            address(
                Path::new("Work/Note.md"),
                Path::new("Work/pictures/a b.png")
            ),
            "pictures/a%20b.png"
        );
        assert_eq!(
            address(Path::new("Note.md"), Path::new("assets/café (1).png")),
            "assets/café%20%281%29.png"
        );
    }

    #[test]
    fn the_markdown_for_an_image() {
        assert_eq!(
            markdown(
                Path::new("Work/Note.md"),
                Path::new("assets/Team photo.png"),
                "Team photo"
            ),
            "![Team photo](../assets/Team%20photo.png)"
        );
        assert_eq!(
            markdown(Path::new("Note.md"), Path::new("assets/a.png"), ""),
            "![](assets/a.png)"
        );
        assert_eq!(
            markdown(Path::new("Note.md"), Path::new("assets/a.png"), "a [b]\nc"),
            "![a  b  c](assets/a.png)"
        );
        assert_eq!(alt_for(Path::new("assets/Team photo.png")), "Team photo");
    }

    #[test]
    fn the_address_written_is_one_the_read_view_resolves_back() {
        use crate::reading::{ImageTarget, image_target};
        for (note, image) in [
            ("Note.md", "assets/chart.png"),
            ("Work/2026/Note.md", "assets/Team photo (1).png"),
            ("Work/Note.md", "Work/pictures/café.png"),
        ] {
            let written = address(Path::new(note), Path::new(image));
            assert_eq!(
                image_target(Path::new(note), &written),
                ImageTarget::File(PathBuf::from(image)),
                "{written}"
            );
        }
    }
}

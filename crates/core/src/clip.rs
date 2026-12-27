//! A video on YouTube or Vimeo, or any other web page, shown in a note as a card (the
//! plan, sections 3.28 and 3.29, and decisions 50 and 51).
//!
//! In the note it is a picture with a link round it, which any markdown app shows as a
//! picture that can be clicked:
//!
//! `[![Me at the zoo](../assets/2026/12/Me at the zoo.jpg)](https://youtu.be/… "jawed")`
//!
//! A page's link has a title that begins with the name of its server, which is what tells
//! a card from any other picture with a link round it, such as a badge. A page with no
//! picture is a link with such a title and nothing round it:
//!
//! `[Example Domain](https://example.com "example.com · What it is about")`
//!
//! The title, who made it and the picture are fetched once, when the address is pasted
//! on a line of its own, or when a capture it was pasted in is saved, and the picture is
//! saved in `assets/`. Nothing is fetched when a
//! note is read: a card is drawn from what is written in the note.
//!
//! YouTube and Vimeo each have a public address that answers with a video's title and picture, and asks
//! for no account. It is told which video, and none of what else was in the address, such
//! as the mark that says who shared it. Any other page is asked for itself, as a browser
//! would, and [`crate::page`] reads what it says of itself.

use std::ops::Range;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::fetch::{self, Limits};
use crate::images::{self, Added, Kind};
use crate::vault::{self, Saved};
use crate::{Error, Result, article, lang, library, markdown, note, page, text};

/// How many times a card is put in a note again when something else writes the note
/// between reading it and writing it, as an entry is.
const TRIES: usize = 5;

/// The limits what a site says about a video is fetched within, and its picture.
const ABOUT: Limits = Limits {
    bytes: 1024 * 1024,
    quiet: 10.,
    total: 20.,
};
const PAGE: Limits = Limits {
    bytes: 5 * 1024 * 1024,
    quiet: 10.,
    total: 20.,
};
const PICTURE: Limits = Limits {
    bytes: 5 * 1024 * 1024,
    quiet: 10.,
    total: 30.,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Site {
    YouTube,
    Vimeo,
    /// Any other page.
    Web,
}

impl Site {
    fn name(self) -> &'static str {
        match self {
            Site::YouTube => "YouTube",
            Site::Vimeo => "Vimeo",
            Site::Web => "",
        }
    }
}

/// The address of one video, or of a page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub site: Site,
    /// As it was written, with the time to start at and anything else it had.
    pub address: String,
    /// What the site calls the video. One on Vimeo that is not listed has a second part.
    /// Nothing for a page.
    id: String,
}

/// What a card can be made for: the video or the page that `written` is the address of,
/// if it is that and nothing more.
pub fn pasted(written: &str) -> Option<Link> {
    video(written).or_else(|| {
        let address = written.trim();
        let ends_early =
            |c: char| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '"' | '\\');
        // Brackets are part of a markdown address as long as they are in pairs.
        let mut open = 0i32;
        let paired = address.chars().all(|c| {
            open += i32::from(c == '(') - i32::from(c == ')');
            open >= 0
        }) && open == 0;
        let asked = paired && !address.contains(ends_early) && page::may_be_asked(address);
        asked.then(|| Link {
            site: Site::Web,
            address: address.to_owned(),
            id: String::new(),
        })
    })
}

/// A card as it is drawn, but for its title and its picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub address: String,
    pub is_video: bool,
    /// The line under the title: `YouTube · jawed`, or a page's server.
    pub detail: String,
    /// What a page says it is about.
    pub about: String,
}

/// The card that a link to `address` with this `title` is, if it is one.
pub fn card(address: &str, title: &str) -> Option<Card> {
    if let Some(video) = video(address) {
        return Some(Card {
            is_video: true,
            detail: video.detail(title),
            about: String::new(),
            address: video.address,
        });
    }
    let host = page::host(address)?;
    let about = match title.trim().strip_prefix(host.as_str())? {
        "" => "",
        after => after.strip_prefix(BETWEEN)?,
    };
    Some(Card {
        address: address.to_owned(),
        is_video: false,
        about: about.trim().to_owned(),
        detail: host,
    })
}

/// What is between the parts of a card's line.
pub(crate) const BETWEEN: &str = " \u{b7} ";

fn video(written: &str) -> Option<Link> {
    let address = written.trim();
    // Any of these would end the address early where markdown has it.
    if address.contains(|c: char| {
        c.is_whitespace() || c.is_control() || matches!(c, '(' | ')' | '<' | '>' | '"' | '\\')
    }) {
        return None;
    }
    let (scheme, rest) = address.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("https") && !scheme.eq_ignore_ascii_case("http") {
        return None;
    }
    let rest = rest.split('#').next()?;
    let (place, query) = rest.split_once('?').unwrap_or((rest, ""));
    let (host, path) = place.split_once('/').unwrap_or((place, ""));
    let host = host.to_ascii_lowercase();
    let mut path = path.split('/').filter(|piece| !piece.is_empty());
    let (site, id) = match host.as_str() {
        "youtu.be" => (Site::YouTube, path.next()?.to_owned()),
        "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com" => {
            let id = match path.next()? {
                "watch" => query.split('&').find_map(|pair| pair.strip_prefix("v="))?,
                "shorts" | "live" | "embed" => path.next()?,
                _ => return None,
            };
            (Site::YouTube, id.to_owned())
        }
        "vimeo.com" | "www.vimeo.com" => {
            let number = path.next()?;
            let id = match path.next() {
                Some(key) => format!("{number}/{key}"),
                None => number.to_owned(),
            };
            (Site::Vimeo, id)
        }
        "player.vimeo.com" => {
            if path.next()? != "video" {
                return None;
            }
            (Site::Vimeo, path.next()?.to_owned())
        }
        _ => return None,
    };
    if path.next().is_some() {
        return None;
    }
    let real = match site {
        Site::Web => false,
        Site::YouTube => {
            id.len() == 11
                && id
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        }
        Site::Vimeo => {
            let (number, key) = id.split_once('/').unwrap_or((&id, "0"));
            !number.is_empty()
                && number.bytes().all(|byte| byte.is_ascii_digit())
                && key.bytes().all(|byte| byte.is_ascii_hexdigit())
        }
    };
    real.then(|| Link {
        site,
        address: address.to_owned(),
        id,
    })
}

impl Link {
    /// The line under the title: `YouTube · jawed`. A site's own channel is not named twice.
    fn detail(&self, by: &str) -> String {
        match by.trim() {
            by if by.is_empty() || by == self.site.name() => self.site.name().to_owned(),
            by => format!("{}{BETWEEN}{by}", self.site.name()),
        }
    }

    /// Where the site says what the video is.
    pub(crate) fn about(&self) -> String {
        // An id has nothing in it that a query would have to have written another way,
        // but for the `/` in one of Vimeo's.
        let id = self.id.replace('/', "%2F");
        match self.site {
            Site::YouTube => format!(
                "https://www.youtube.com/oembed?format=json&url=https%3A%2F%2Fwww.youtube.com%2Fwatch%3Fv%3D{id}"
            ),
            // The picture comes at the width asked for: twice the card's, for the display.
            Site::Vimeo => format!(
                "https://vimeo.com/api/oembed.json?width=960&url=https%3A%2F%2Fvimeo.com%2F{id}"
            ),
            Site::Web => self.address.clone(),
        }
    }

    /// Where the video's picture may be, the best first.
    fn pictures(&self, about: &About) -> Vec<String> {
        match self.site {
            // Every video has the second. It has black above and below if the video is
            // wide, which the card does not show.
            Site::YouTube => ["maxresdefault", "hqdefault"]
                .map(|size| format!("https://i.ytimg.com/vi/{}/{size}.jpg", self.id))
                .into(),
            // This one is the site's to say, so it is held to the site's own pictures.
            Site::Web => Vec::new(),
            Site::Vimeo => about
                .thumbnail_url
                .iter()
                .filter(|address| address.starts_with("https://i.vimeocdn.com/"))
                .cloned()
                .collect(),
        }
    }
}

/// What a site says of a video, as far as it is wanted.
#[derive(Deserialize)]
struct About {
    title: String,
    #[serde(default)]
    author_name: String,
    #[serde(default)]
    thumbnail_url: Option<String>,
}

/// What a card is made from, before its picture is saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clip {
    pub title: String,
    /// The title its link has: the channel, or whoever put a video there; or a page's
    /// server and what it is about.
    pub by: String,
    /// Every video has one, and not every page.
    picture: Option<Vec<u8>>,
    /// The page's text as markdown, if it was wanted and has any.
    pub text: Option<String>,
}

/// Asks the site what the video or the page is, and fetches its picture. Blocks, so it is
/// called off the main thread. Nothing is written.
pub fn fetch(link: &Link) -> Result<Clip> {
    fetch_with(link, false)
}

/// The same, with the page's text too if `text`. It is in what the page answers, so nothing
/// more is asked.
pub fn fetch_with(link: &Link, text: bool) -> Result<Clip> {
    if link.site == Site::Web {
        return fetch_page(&link.address, text);
    }
    let address = link.about();
    let answer = fetch::get(&address, ABOUT, &mut |_, _| {})?;
    let about = read(&answer.bytes).ok_or_else(|| Error::Fetch {
        address,
        detail: lang::fetching::the_site_did_not_say_what().to_owned(),
    })?;
    let picture = first_picture(&link.pictures(&about))?;
    Ok(Clip {
        title: about.title,
        by: about.author_name,
        picture: Some(picture),
        text: None,
    })
}

fn fetch_page(address: &str, text: bool) -> Result<Clip> {
    let nothing = |detail: &str| Error::Fetch {
        address: address.to_owned(),
        detail: detail.to_owned(),
    };
    let answer = fetch::get(address, PAGE, &mut |_, _| {})?;
    if page::is_sign_in(address, &answer.address) {
        return Err(nothing(lang::fetching::the_page_asks_for_a_sign()));
    }
    let host = page::host(address)
        .ok_or_else(|| nothing(lang::fetching::the_address_names_no_server()))?;
    let said = page::read(&answer.bytes)
        .ok_or_else(|| nothing(lang::fetching::what_is_there_does_not_say()))?;
    let text = text
        .then(|| article::read(&answer.bytes, &answer.address))
        .flatten()
        .map(|article| article.text);
    // Where the picture is, is the page's to say, and may be anywhere on the web. A page
    // without one, or with one that does not come, still has a card.
    let picture = said
        .picture
        .and_then(|written| page::join(&answer.address, &written))
        .filter(|picture| page::is_public(picture))
        .and_then(|picture| first_picture(&[picture]).ok());
    Ok(Clip {
        title: said.title,
        by: match said.description.as_str() {
            "" => host,
            about => format!("{host}{BETWEEN}{about}"),
        },
        picture,
        text,
    })
}

fn read(answer: &[u8]) -> Option<About> {
    let mut about: About = serde_json::from_slice(answer).ok()?;
    about.title = page::one_line(&about.title);
    about.author_name = page::one_line(&about.author_name);
    (!about.title.is_empty()).then_some(about)
}

fn first_picture(addresses: &[String]) -> Result<Vec<u8>> {
    let mut failed = None;
    for address in addresses {
        match fetch::get(address, PICTURE, &mut |_, _| {}) {
            Ok(fetched) if Kind::sniff(&fetched.bytes).is_some_and(|kind| kind != Kind::Svg) => {
                return Ok(fetched.bytes);
            }
            Ok(_) => {}
            Err(error) => failed = Some(error),
        }
    }
    Err(failed.unwrap_or_else(|| Error::Fetch {
        address: addresses.first().cloned().unwrap_or_default(),
        detail: lang::fetching::the_site_has_no_picture_of().to_owned(),
    }))
}

impl Clip {
    /// What a page is, told and not asked: for a test, which asks no site anything.
    pub fn told(title: &str, by: &str, picture: Option<Vec<u8>>) -> Clip {
        Clip {
            title: title.to_owned(),
            by: by.to_owned(),
            picture,
            text: None,
        }
    }

    /// The picture the site gave, as it came.
    pub fn picture(&self) -> Option<&[u8]> {
        self.picture.as_deref()
    }

    /// Saves the picture, if there is one, into the folder in `assets/` for `date`, named
    /// for the video or the page.
    pub fn save(&self, root: &Path, date: crate::dates::Date) -> Result<Option<Added>> {
        let Some(picture) = &self.picture else {
            return Ok(None);
        };
        // A `/` in a title is not a folder, and what follows a full stop is not a kind.
        let name = format!("{}.jpg", self.title.replace(['/', '\\'], " "));
        images::save(root, date, &name, picture).map(Some)
    }

    /// The markdown for the card in the note at `note`, with its picture at `picture`.
    pub fn markdown(&self, link: &Link, note: &Path, picture: Option<&Path>) -> String {
        let shown = picture.map_or(String::new(), |picture| images::markdown(note, picture, ""));
        let by = titled(&self.by);
        let plain = format!("[{shown}]({}{by})", link.address);
        images::described(&plain, &self.title).unwrap_or(plain)
    }

    /// Puts the card where the address of `link` is in the note at `rel`, in its file: for
    /// an address that was captured into a note no window has open. The picture is saved
    /// only if the address is still there. A note that was named for the address, because
    /// it was the note's first line, is named for the card.
    ///
    /// Returns where the note is now, or `None` when there was no place for the card.
    pub fn put_in_file(
        &self,
        link: &Link,
        root: &Path,
        rel: &Path,
        date: crate::dates::Date,
    ) -> Result<Option<PathBuf>> {
        let path = vault::resolve(root, rel)?;
        let mut added = None;
        for _ in 0..TRIES {
            let contents = library::read_note(&path)?;
            let (whole, format) = text::decode(&contents);
            // The latest entry is at the end of a daily note.
            let near = whole.len();
            if put(&whole, &link.address, near, "").is_none() {
                return Ok(None);
            }
            if added.is_none() {
                added = self.save(root, date)?;
            }
            let picture = added.as_ref().map(|added| added.rel.as_path());
            let card = self.markdown(link, rel, picture);
            let Some((line, with)) = put(&whole, &link.address, near, &card) else {
                return Ok(None);
            };
            let mut changed = whole.clone();
            changed.replace_range(line, &with);
            match vault::save_note(&path, &text::encode(&changed, format), Some(&contents))? {
                Saved::Changed { .. } => continue,
                Saved::Written => {}
            }
            let named_for = note::title(&whole).and_then(|title| note::file_stem(&title));
            let has_its_name =
                named_for.as_deref() == rel.file_stem().and_then(|stem| stem.to_str());
            let renamed = match note::title(&changed) {
                Some(title) if has_its_name => vault::rename_for_title(root, rel, &title)?,
                _ => None,
            };
            return Ok(Some(renamed.unwrap_or_else(|| rel.to_path_buf())));
        }
        Err(vault::changed_meanwhile(&path))
    }
}

/// The title of a link, as markdown has it after the address: a space and the words in
/// quotation marks, or nothing when there are none.
pub(crate) fn titled(words: &str) -> String {
    let mut title = String::with_capacity(words.len());
    for (at, c) in words.char_indices() {
        if matches!(c, '\\' | '"') || (c == '&' && page::entity(&words[at..]).is_some()) {
            title.push('\\');
        }
        title.push(c);
    }
    if title.is_empty() {
        return title;
    }
    format!(" \"{title}\"")
}

/// The addresses in a capture that are to become cards now that `text` is being saved:
/// those that have a line to themselves, at the edge of the page and outside code, pasted
/// or typed. Each is there once, however often it was written.
pub fn captured(text: &str) -> Vec<Link> {
    let literal = markdown::scan(text).literal_lines();
    let mut found: Vec<Link> = Vec::new();
    for (at, line) in text.lines().enumerate() {
        let address = line.trim_end();
        let Some(link) = pasted(address).filter(|link| link.address == address) else {
            continue;
        };
        if !literal.iter().any(|lines| lines.contains(&at))
            && !found.iter().any(|other| other.address == link.address)
        {
            found.push(link);
        }
    }
    found
}

/// Whether something pasted over `selection` would have a line to itself, at the edge of
/// the page and not in one of the `literal` lines, counted from 0, that are code or front
/// matter.
pub fn has_own_line(text: &str, selection: &Range<usize>, literal: &[Range<usize>]) -> bool {
    let (Some(before), Some(after)) = (text.get(..selection.start), text.get(selection.end..))
    else {
        return false;
    };
    let line = before.matches('\n').count();
    (before.is_empty() || before.ends_with('\n'))
        && after.lines().next().unwrap_or_default().trim().is_empty()
        && !literal.iter().any(|lines| lines.contains(&line))
}

/// What is to be changed to put `card` where `address` was pasted: the line nearest to
/// `near` that is the address and nothing more, and what goes there, with the empty lines
/// that make it a block of its own. `None` when there is no such line any more.
pub fn put(text: &str, address: &str, near: usize, card: &str) -> Option<(Range<usize>, String)> {
    let mut start = 0;
    let line = text
        .split_inclusive('\n')
        .filter_map(|line| {
            let at = start;
            start += line.len();
            (line.trim_end() == address).then_some(at..at + address.len())
        })
        .min_by_key(|line| line.start.abs_diff(near))?;
    let ending = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let above = text[..line.start].lines().next_back().unwrap_or_default();
    let below = text[line.end..].lines().nth(1).unwrap_or_default();
    let gap = |beside: &str| {
        if beside.trim().is_empty() { "" } else { ending }
    };
    let with = format!("{}{card}{}", gap(above), gap(below));
    Some((line, with))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::images::tests::PNG;
    use std::path::PathBuf;

    #[test]
    fn a_video_is_known_by_its_address() {
        let id = |written: &str| video(written).map(|link| (link.site, link.id));
        for written in [
            "https://www.youtube.com/watch?v=jNQXAC9IVRw",
            "http://youtube.com/watch?app=desktop&v=jNQXAC9IVRw&t=4s",
            " https://youtu.be/jNQXAC9IVRw?si=abc \n",
            "https://m.youtube.com/shorts/jNQXAC9IVRw#x",
            "https://www.youtube.com/live/jNQXAC9IVRw/",
        ] {
            assert_eq!(
                id(written),
                Some((Site::YouTube, "jNQXAC9IVRw".into())),
                "{written}"
            );
        }
        assert_eq!(
            id("https://vimeo.com/76979871"),
            Some((Site::Vimeo, "76979871".into()))
        );
        assert_eq!(
            id("https://vimeo.com/76979871/0a1b2c?share=copy"),
            Some((Site::Vimeo, "76979871/0a1b2c".into()))
        );
        assert_eq!(
            id("https://player.vimeo.com/video/76979871"),
            Some((Site::Vimeo, "76979871".into()))
        );
        for other in [
            "",
            "youtu.be/jNQXAC9IVRw",
            "https://www.youtube.com/@jawed",
            "https://www.youtube.com/watch?list=PL123",
            "https://www.youtube.com/watch?v=short",
            "https://www.youtube.com/watch?v=jNQXAC9IVR%",
            "https://www.youtube.com@example.com/watch?v=jNQXAC9IVRw",
            "https://youtube.com.example.com/watch?v=jNQXAC9IVRw",
            "https://vimeo.com/about",
            "https://vimeo.com/76979871/settings",
            "https://example.com/watch?v=jNQXAC9IVRw",
            "https://youtu.be/jNQXAC9IVRw https://youtu.be/jNQXAC9IVRw",
            "https://youtu.be/jNQXAC9IVRw?a=)",
            "file://youtu.be/jNQXAC9IVRw",
        ] {
            assert_eq!(id(other), None, "{other}");
        }
    }

    #[test]
    fn the_site_is_told_the_video_and_nothing_else() {
        let link = video("https://youtu.be/jNQXAC9IVRw?si=who-shared-it&t=4").unwrap();
        assert!(link.about().ends_with("%3Fv%3DjNQXAC9IVRw"));
        assert!(!link.about().contains("who-shared-it"));
        assert_eq!(
            link.address,
            "https://youtu.be/jNQXAC9IVRw?si=who-shared-it&t=4"
        );
        let vimeo = super::video("https://vimeo.com/7/ab").unwrap();
        assert!(vimeo.about().ends_with("vimeo.com%2F7%2Fab"));
    }

    #[test]
    fn a_picture_comes_only_from_the_site_s_own() {
        let about = |picture: &str| {
            let answer = format!(r#"{{"title":"A\n  film","thumbnail_url":"{picture}"}}"#);
            read(answer.as_bytes()).unwrap()
        };
        assert_eq!(about("").title, "A film");
        let vimeo = video("https://vimeo.com/7").unwrap();
        let own = "https://i.vimeocdn.com/video/1_960";
        assert_eq!(vimeo.pictures(&about(own)), [own]);
        assert!(
            vimeo
                .pictures(&about("https://example.com/a.jpg"))
                .is_empty()
        );
        assert!(first_picture(&[]).is_err());
        assert!(read(b"Bad Request").is_none() && read(br#"{"title":" "}"#).is_none());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_picture_that_is_not_there_gives_way_to_the_next() {
        use crate::fetch::tests::serve;
        let (none, first) = serve("404 Not Found", "", b"no".to_vec());
        let (page, second) = serve("200 OK", "", b"<html></html>".to_vec());
        let (there, third) = serve("200 OK", "", PNG.to_vec());
        assert_eq!(first_picture(&[none, page, there]).unwrap(), PNG);
        for server in [first, second, third] {
            server.join().unwrap();
        }
    }

    #[test]
    fn a_card_is_a_picture_with_a_link_round_it() {
        let folder = tempfile::tempdir().unwrap();
        let link = video("https://youtu.be/jNQXAC9IVRw").unwrap();
        let clip = Clip {
            title: "AC/DC [live] v2.0".into(),
            by: "The \"real\" one".into(),
            picture: Some(PNG.to_vec()),
            text: None,
        };
        let date = crate::dates::Date::new(2026, 12, 23).unwrap();
        let added = clip.save(folder.path(), date).unwrap().unwrap();
        assert_eq!(
            added.rel,
            PathBuf::from("assets/2026/12/AC DC live v2.0.png")
        );
        let written = clip.markdown(&link, Path::new("Inbox/A.md"), Some(&added.rel));
        assert_eq!(
            written,
            "[![AC/DC \\[live\\] v2.0](../assets/2026/12/AC%20DC%20live%20v2.0.png)](https://youtu.be/jNQXAC9IVRw \"The \\\"real\\\" one\")"
        );
        // The picture is the note's own, and goes where the note goes.
        assert_eq!(
            crate::links::images_shown(&written, Path::new("Inbox/A.md")),
            [added.rel]
        );
        // Its description can be changed, with the link left as it is.
        assert_eq!(
            images::described("[![a](b.png)](https://youtu.be/x \"c\")", "d").as_deref(),
            Some("[![d](b.png)](https://youtu.be/x \"c\")")
        );
        assert_eq!(link.detail(&clip.by), "YouTube · The \"real\" one");
        assert_eq!(link.detail(""), "YouTube");
        assert_eq!(link.detail("YouTube"), "YouTube");
    }

    #[test]
    fn a_page_is_a_card_by_the_title_of_its_link() {
        let web = |written: &str| pasted(written).map(|link| (link.site, link.address));
        let rust = "https://en.wikipedia.org/wiki/Rust_(programming_language)";
        assert_eq!(web(rust), Some((Site::Web, rust.into())));
        assert_eq!(
            pasted("https://youtu.be/jNQXAC9IVRw").unwrap().site,
            Site::YouTube
        );
        for other in [
            "https://a.com/)(",
            "https://a.com/(",
            "https://a.com and b",
            "a.com",
            "https://nas",
        ] {
            assert_eq!(web(other), None, "{other}");
        }
        let clip = |by: &str| Clip {
            title: "A *page* [1]".into(),
            by: by.into(),
            picture: None,
            text: None,
        };
        let link = pasted("https://www.a.com/x").unwrap();
        let written =
            clip("a.com \u{b7} Say \"hi\" &amp;").markdown(&link, Path::new("A.md"), None);
        assert_eq!(
            written,
            "[A \\*page\\* \\[1\\]](https://www.a.com/x \"a.com \u{b7} Say \\\"hi\\\" \\&amp;\")"
        );
        let shown = card("https://www.a.com/x", "a.com \u{b7} About").unwrap();
        assert_eq!(
            (shown.detail.as_str(), shown.about.as_str()),
            ("a.com", "About")
        );
        assert!(!shown.is_video);
        assert_eq!(card("https://a.com", "a.com").unwrap().about, "");
        // A badge, a link with a title of its own, and one that says it goes elsewhere.
        for title in ["", "Build status", "a.community", "b.com \u{b7} About"] {
            assert_eq!(card("https://a.com", title), None, "{title}");
        }
        assert_eq!(card("../a.md", "a"), None);
    }

    #[test]
    fn only_an_address_on_a_line_of_its_own_becomes_a_card() {
        let own = |text: &str, at: Range<usize>| has_own_line(text, &at, &[]);
        assert!(own("", 0..0));
        assert!(own("a\n\nb", 2..2));
        assert!(own("a\nold\nb", 2..5));
        assert!(!own("a\n\nb", 1..1));
        assert!(!own("- ", 2..2));
        assert!(!own("a\n b", 2..2));
        assert!(!has_own_line(
            "```\n\n```",
            &(4..4),
            std::slice::from_ref(&(0..3))
        ));
    }

    #[test]
    fn a_card_goes_where_the_address_is_by_now() {
        let put = |text: &str, near| {
            let (range, with) = put(text, "u://x", near, "CARD")?;
            let mut text = text.to_owned();
            text.replace_range(range, &with);
            Some(text)
        };
        assert_eq!(put("u://x", 0).unwrap(), "CARD");
        assert_eq!(put("a\n\nu://x\n\nb", 0).unwrap(), "a\n\nCARD\n\nb");
        assert_eq!(put("- a\nu://x\nb", 4).unwrap(), "- a\n\nCARD\n\nb");
        assert_eq!(put("a\r\nu://x\r\nb", 3).unwrap(), "a\r\n\r\nCARD\r\n\r\nb");
        // The one that was pasted, and not another like it.
        assert_eq!(put("u://x\n\nu://x", 7).unwrap(), "u://x\n\nCARD");
        // It was taken away, or written on, before the site answered.
        assert_eq!(put("a\n\nu://x and more", 3), None);
        assert_eq!(put("", 0), None);
    }

    #[test]
    fn an_address_on_its_own_line_in_a_capture_is_made_a_card() {
        let made = |text: &str| -> Vec<String> {
            captured(text)
                .into_iter()
                .map(|link| link.address)
                .collect()
        };
        assert_eq!(made("https://russ.md/"), ["https://russ.md/"]);
        assert_eq!(
            made(
                "Watch\nhttps://youtu.be/jNQXAC9IVRw \n\nhttps://example.com/a\nhttps://example.com/a"
            ),
            ["https://youtu.be/jNQXAC9IVRw", "https://example.com/a"]
        );
        assert!(made("See https://example.com/a").is_empty());
        assert!(made("- https://example.com/a").is_empty());
        assert!(made("    https://example.com/a").is_empty());
        assert!(made("```\nhttps://example.com/a\n```").is_empty());
        // Not a page, or not one to ask for.
        assert!(made("example.com").is_empty());
        assert!(made("http://localhost:3000/").is_empty());
        assert!(made("https://example.com/reset?token=abc").is_empty());
    }

    #[test]
    fn a_card_is_put_in_a_note_that_is_not_open() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        let date = crate::dates::Date::new(2026, 12, 25).unwrap();
        let link = pasted("https://youtu.be/jNQXAC9IVRw").unwrap();
        let clip = Clip {
            title: "Me at the zoo".into(),
            by: "jawed".into(),
            picture: Some(PNG.to_vec()),
            text: None,
        };
        let card = "[![Me at the zoo](../assets/2026/12/Me%20at%20the%20zoo.png)](https://youtu.be/jNQXAC9IVRw \"jawed\")";
        let write = |rel: &str, text: &str| {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        let read = |rel: &Path| std::fs::read_to_string(root.join(rel)).unwrap();

        // The address has gone: nothing is written, the picture included.
        write("Daily/2026-12-25.md", "# Friday\n\n## 08:00\n\nNothing\n");
        let daily = Path::new("Daily/2026-12-25.md");
        assert_eq!(clip.put_in_file(&link, root, daily, date).unwrap(), None);
        assert!(!root.join("assets").exists());

        // The latest entry's, with the note's own line endings, and under its own name.
        let before = "# Friday\r\n\r\nhttps://youtu.be/jNQXAC9IVRw\r\n\r\n## 08:00\r\n\r\nSee\r\nhttps://youtu.be/jNQXAC9IVRw\r\n";
        write("Daily/2026-12-25.md", before);
        assert_eq!(
            clip.put_in_file(&link, root, daily, date)
                .unwrap()
                .as_deref(),
            Some(daily)
        );
        assert_eq!(
            read(daily),
            format!(
                "# Friday\r\n\r\nhttps://youtu.be/jNQXAC9IVRw\r\n\r\n## 08:00\r\n\r\nSee\r\n\r\n{card}\r\n"
            )
        );

        // A note named for the address is named for the video.
        let rel = crate::daily::capture_to_inbox(root, &link.address)
            .unwrap()
            .unwrap();
        let now = clip.put_in_file(&link, root, &rel, date).unwrap().unwrap();
        assert_eq!(now, Path::new("Inbox/Me at the zoo.md"));
        assert_eq!(read(&now), format!("{card}\n"));
        assert!(!root.join(rel).exists());

        // One with a title keeps its name.
        let rel = crate::daily::capture_to_inbox_titled(root, "Watch later", &link.address)
            .unwrap()
            .unwrap();
        assert_eq!(
            clip.put_in_file(&link, root, &rel, date).unwrap(),
            Some(rel)
        );
    }
}

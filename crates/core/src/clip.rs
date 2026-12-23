//! A video on YouTube or Vimeo, shown in a note as a card (the plan, section 3.28 and
//! decision 50).
//!
//! In the note it is a picture with a link round it, which any markdown app shows as a
//! picture that can be clicked:
//!
//! `[![Me at the zoo](../assets/2026/12/Me at the zoo.jpg)](https://youtu.be/… "jawed")`
//!
//! The title, who made it and the picture are fetched once, when the address is pasted
//! on a line of its own, and the picture is saved in `assets/`. Nothing is fetched when a
//! note is read: a card is drawn from what is written in the note.
//!
//! Each site has a public address that answers with a video's title and picture, and asks
//! for no account. It is told which video, and none of what else was in the address, such
//! as the mark that says who shared it.

use std::ops::Range;
use std::path::Path;

use serde::Deserialize;

use crate::fetch::{self, Limits};
use crate::images::{self, Added, Kind};
use crate::{Error, Result};

/// The limits what a site says about a video is fetched within, and its picture.
const ABOUT: Limits = Limits {
    bytes: 1024 * 1024,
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
}

impl Site {
    pub fn name(self) -> &'static str {
        match self {
            Site::YouTube => "YouTube",
            Site::Vimeo => "Vimeo",
        }
    }
}

/// The address of one video.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub site: Site,
    /// As it was written, with the time to start at and anything else it had.
    pub address: String,
    /// What the site calls the video. One on Vimeo that is not listed has a second part.
    id: String,
}

/// The video that `written` is the address of, if it is that and nothing more.
pub fn link(written: &str) -> Option<Link> {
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
    pub fn detail(&self, by: &str) -> String {
        match by.trim() {
            by if by.is_empty() || by == self.site.name() => self.site.name().to_owned(),
            by => format!("{} \u{b7} {by}", self.site.name()),
        }
    }

    /// Where the site says what the video is.
    fn about(&self) -> String {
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
    /// The channel, or whoever put it there.
    pub by: String,
    picture: Vec<u8>,
}

/// Asks the site what the video is, and fetches its picture. Blocks, so it is called off
/// the main thread. Nothing is written.
pub fn fetch(link: &Link) -> Result<Clip> {
    let address = link.about();
    let answer = fetch::get(&address, ABOUT, &mut |_, _| {})?;
    let about = read(&answer.bytes).ok_or_else(|| Error::Fetch {
        address,
        detail: "the site did not say what the video is".to_owned(),
    })?;
    let picture = first_picture(&link.pictures(&about))?;
    Ok(Clip {
        title: about.title,
        by: about.author_name,
        picture,
    })
}

fn read(answer: &[u8]) -> Option<About> {
    let mut about: About = serde_json::from_slice(answer).ok()?;
    about.title = one_line(&about.title);
    about.author_name = one_line(&about.author_name);
    (!about.title.is_empty()).then_some(about)
}

/// Words from outside, with nothing in them that is not seen.
fn one_line(words: &str) -> String {
    let seen: String = words
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    seen.split_whitespace().collect::<Vec<_>>().join(" ")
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
        detail: "the site has no picture of the video".to_owned(),
    }))
}

impl Clip {
    /// Saves the picture into the folder in `assets/` for `date`, named for the video.
    pub fn save(&self, root: &Path, date: crate::dates::Date) -> Result<Added> {
        // A `/` in a title is not a folder, and what follows a full stop is not a kind.
        let name = format!("{}.jpg", self.title.replace(['/', '\\'], " "));
        images::save(root, date, &name, &self.picture)
    }

    /// The markdown for the card in the note at `note`, with its picture at `picture`.
    pub fn markdown(&self, link: &Link, note: &Path, picture: &Path) -> String {
        let plain = images::markdown(note, picture, "");
        let picture = images::described(&plain, &self.title).unwrap_or(plain);
        let by = match self.by.replace('\\', "\\\\").replace('"', "\\\"") {
            by if by.is_empty() => by,
            by => format!(" \"{by}\""),
        };
        format!("[{picture}]({}{by})", link.address)
    }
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
        let id = |written: &str| link(written).map(|link| (link.site, link.id));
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
        let link = link("https://youtu.be/jNQXAC9IVRw?si=who-shared-it&t=4").unwrap();
        assert!(link.about().ends_with("%3Fv%3DjNQXAC9IVRw"));
        assert!(!link.about().contains("who-shared-it"));
        assert_eq!(
            link.address,
            "https://youtu.be/jNQXAC9IVRw?si=who-shared-it&t=4"
        );
        let vimeo = super::link("https://vimeo.com/7/ab").unwrap();
        assert!(vimeo.about().ends_with("vimeo.com%2F7%2Fab"));
    }

    #[test]
    fn a_picture_comes_only_from_the_site_s_own() {
        let about = |picture: &str| {
            let answer = format!(r#"{{"title":"A\n  film","thumbnail_url":"{picture}"}}"#);
            read(answer.as_bytes()).unwrap()
        };
        assert_eq!(about("").title, "A film");
        let vimeo = link("https://vimeo.com/7").unwrap();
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
        let link = link("https://youtu.be/jNQXAC9IVRw").unwrap();
        let clip = Clip {
            title: "AC/DC [live] v2.0".into(),
            by: "The \"real\" one".into(),
            picture: PNG.to_vec(),
        };
        let date = crate::dates::Date::new(2026, 12, 23).unwrap();
        let added = clip.save(folder.path(), date).unwrap();
        assert_eq!(
            added.rel,
            PathBuf::from("assets/2026/12/AC DC live v2.0.png")
        );
        let written = clip.markdown(&link, Path::new("Inbox/A.md"), &added.rel);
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
}

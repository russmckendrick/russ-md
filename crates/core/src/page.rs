//! What a web page says about itself, for its card (the plan, section 3.29 and decision
//! 51): which addresses may be asked, and the title, description and picture in what comes
//! back. Nothing here goes to the network; [`crate::clip`] does.
//!
//! A page says these things in its head, for whoever links to it, most often as Open Graph
//! tags: `<meta property="og:title" content="…">`. Only the head is read, and only its
//! `<meta>` and `<title>` tags. What it says is text from outside, and is kept as text.

use std::net::IpAddr;

/// The longest title and description that are kept, in characters.
const TITLE: usize = 200;
const DESCRIPTION: usize = 300;

/// What a page says about itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Page {
    pub title: String,
    pub description: String,
    /// The address of its picture, as the page writes it.
    pub picture: Option<String>,
}

/// The server an address names, as it is shown: in lower case, without `www.`. `None` for
/// anything but an address on the web with a plain server name.
pub fn host(address: &str) -> Option<String> {
    let (_, authority, _) = split(address)?;
    let host = authority.to_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    // A name and a password can come before the server's name, to pass for one.
    (!host.is_empty() && !host.contains('@')).then(|| host.to_owned())
}

/// The scheme, the server and the rest of a web address.
fn split(address: &str) -> Option<(&str, &str, &str)> {
    let (scheme, rest) = address.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("https") && !scheme.eq_ignore_ascii_case("http") {
        return None;
    }
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    Some((scheme, &rest[..end], &rest[end..]))
}

/// Whether a page at `address` is asked for its card. Not one on this Mac or the network
/// it is on, and not one whose address looks to hold a key: asking for it could use up a
/// link that works once.
pub(crate) fn may_be_asked(address: &str) -> bool {
    is_public(address) && !holds_a_key(address)
}

/// Whether the server is one on the web, as far as its name says.
pub(crate) fn is_public(address: &str) -> bool {
    let Some(host) = host(address) else {
        return false;
    };
    if host.starts_with('[') {
        // Few links to a page have a number of this kind, and many of those are at home.
        return false;
    }
    let name = host.split(':').next().unwrap_or_default();
    let name = name.trim_end_matches('.');
    if let Ok(IpAddr::V4(number)) = name.parse() {
        return !(number.is_private()
            || number.is_loopback()
            || number.is_link_local()
            || number.is_unspecified()
            || number.is_broadcast());
    }
    let last = name.rsplit('.').next().unwrap_or_default();
    // A number written another way, such as `0x7f.1`, is no name.
    let is_name = name.contains('.') && !last.starts_with(|c: char| c.is_ascii_digit());
    is_name
        && ![
            "local",
            "localhost",
            "internal",
            "lan",
            "home",
            "arpa",
            "test",
        ]
        .contains(&last)
}

fn holds_a_key(address: &str) -> bool {
    let after = address.split_once('?').map_or("", |(_, query)| query);
    let hidden = address.split_once('#').map_or("", |(_, hidden)| hidden);
    after
        .split(['&', '#', ';'])
        .chain(hidden.split('&'))
        .any(|pair| {
            let Some((name, value)) = pair.split_once('=') else {
                return false;
            };
            let name = name.to_ascii_lowercase();
            !value.is_empty()
                && ([
                    "token",
                    "secret",
                    "password",
                    "signature",
                    "credential",
                    "apikey",
                    "api_key",
                ]
                .iter()
                .any(|part| name.contains(part))
                    || [
                        "sig", "otp", "code", "key", "auth", "ticket", "jwt", "hash", "invite",
                    ]
                    .contains(&name.as_str()))
        })
}

/// Whether the page that answered is one to sign in at, in place of the one asked for.
pub(crate) fn is_sign_in(asked: &str, answered: &str) -> bool {
    let signs = |address: &str| {
        let Some((_, authority, rest)) = split(address) else {
            return false;
        };
        let host = authority.to_ascii_lowercase();
        let first = host.split('.').next().unwrap_or_default();
        let path = rest.split(['?', '#']).next().unwrap_or_default();
        ["accounts", "login", "signin", "auth", "sso", "id"].contains(&first)
            || path.to_ascii_lowercase().split(['/', '.']).any(|piece| {
                ["login", "signin", "sign-in", "sign_in", "sso", "auth"].contains(&piece)
            })
    };
    signs(answered) && !signs(asked)
}

/// The address that `written` is on the page at `page`.
pub(crate) fn join(page: &str, written: &str) -> Option<String> {
    let written = written.trim();
    if written.is_empty() || written.contains(char::is_whitespace) {
        return None;
    }
    if split(written).is_some() {
        return Some(written.to_owned());
    }
    let (scheme, authority, rest) = split(page)?;
    if written.starts_with("//") {
        return Some(format!("{scheme}:{written}"));
    }
    if written.starts_with('/') {
        return Some(format!("{scheme}://{authority}{written}"));
    }
    if crate::reading::scheme(written).is_some() || written.starts_with("data:") {
        return None;
    }
    let path = rest.split(['?', '#']).next().unwrap_or_default();
    if written.starts_with('?') {
        return Some(format!("{scheme}://{authority}{path}{written}"));
    }
    let mut folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
    let mut written = written;
    loop {
        if let Some(rest) = written.strip_prefix("./") {
            written = rest;
        } else if let Some(rest) = written.strip_prefix("../") {
            written = rest;
            folder = folder.rsplit_once('/').map_or("", |(above, _)| above);
        } else {
            break;
        }
    }
    Some(format!("{scheme}://{authority}{folder}/{written}"))
}

/// What the page in `bytes` says about itself. `None` when it is not a page, has no title,
/// or is written in letters that are not read here.
pub(crate) fn read(bytes: &[u8]) -> Option<Page> {
    let text = decode(bytes)?;
    let mut said = Said::default();
    let mut rest = text.as_str();
    while let Some(at) = rest.find('<') {
        rest = &rest[at + 1..];
        if let Some(comment) = rest.strip_prefix("!--") {
            rest = comment.split_once("-->").map_or("", |(_, after)| after);
            continue;
        }
        let end = rest
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '/')
            .unwrap_or(rest.len());
        let name = rest[..end].to_ascii_lowercase();
        match name.as_str() {
            "meta" => {
                let (attributes, after) = attributes(&rest[end..]);
                said.meta(&attributes);
                rest = after;
            }
            "title" | "script" | "style" | "noscript" | "template" => {
                let (_, after) = attributes(&rest[end..]);
                let close = format!("</{name}");
                let to = find_ignoring_case(after, &close).unwrap_or(after.len());
                // A drawing in the page can have a title too, but not in the head.
                if name == "title" && said.title.is_empty() {
                    said.title = decoded(&after[..to]);
                }
                rest = &after[to..];
            }
            "body" | "/head" => break,
            _ => rest = &rest[end..],
        }
    }
    said.page()
}

/// Each thing a page may say, by the tag that says it.
#[derive(Default)]
struct Said {
    title: String,
    description: String,
    open_graph: [Option<String>; 3],
    twitter: [Option<String>; 3],
}

impl Said {
    fn meta(&mut self, attributes: &[(String, String)]) {
        let value = |wanted: &str| {
            attributes
                .iter()
                .find(|(name, _)| name == wanted)
                .map(|(_, value)| value.as_str())
        };
        let Some(content) = value("content").filter(|content| !content.trim().is_empty()) else {
            return;
        };
        for name in [value("property"), value("name")].into_iter().flatten() {
            let slot = match name.trim().to_ascii_lowercase().as_str() {
                "og:title" => &mut self.open_graph[0],
                "og:description" => &mut self.open_graph[1],
                "og:image" | "og:image:url" | "og:image:secure_url" => &mut self.open_graph[2],
                "twitter:title" => &mut self.twitter[0],
                "twitter:description" => &mut self.twitter[1],
                "twitter:image" | "twitter:image:src" => &mut self.twitter[2],
                "description" => {
                    if self.description.is_empty() {
                        self.description = content.to_owned();
                    }
                    continue;
                }
                _ => continue,
            };
            // The first of several pictures is the one a page puts first.
            slot.get_or_insert_with(|| content.to_owned());
        }
    }

    fn page(self) -> Option<Page> {
        let [title, description, picture] = self.open_graph;
        let [twitter_title, twitter_description, twitter_picture] = self.twitter;
        let title = cut(&title.or(twitter_title).unwrap_or(self.title), TITLE);
        let description = description
            .or(twitter_description)
            .unwrap_or(self.description);
        let description = cut(&description, DESCRIPTION);
        (!title.is_empty()).then(|| Page {
            description: if description == title {
                String::new()
            } else {
                description
            },
            title,
            picture: picture.or(twitter_picture),
        })
    }
}

/// `words` on one line, with nothing in them that is not seen, and no more than `most`
/// characters, ending at a word.
pub(crate) fn cut(words: &str, most: usize) -> String {
    let line = one_line(words);
    let Some((end, _)) = line.char_indices().nth(most) else {
        return line;
    };
    let kept = &line[..end];
    let kept = kept.rsplit_once(' ').map_or(kept, |(kept, _)| kept);
    format!("{}…", kept.trim_end_matches([',', '.', ' ', ';', ':']))
}

/// Words from outside on one line. Marks that turn the direction of writing round go with
/// the control characters: they could make an address or a name read as another.
pub(crate) fn one_line(words: &str) -> String {
    let seen: String = words
        .chars()
        .filter(|c| !is_unseen(*c))
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    seen.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether this is a mark that turns the direction of writing, or has no width.
pub(crate) fn is_unseen(c: char) -> bool {
    matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200b}' | '\u{feff}')
}

/// The attributes of a tag, from just after its name, and what follows the tag.
pub(crate) fn attributes(tag: &str) -> (Vec<(String, String)>, &str) {
    let mut found = Vec::new();
    let mut rest = tag;
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        let Some(first) = rest.chars().next() else {
            return (found, rest);
        };
        if first == '>' {
            return (found, &rest[1..]);
        }
        let end = rest
            .char_indices()
            .skip(1)
            .find(|(_, c)| c.is_whitespace() || matches!(c, '=' | '>' | '/'))
            .map_or(rest.len(), |(at, _)| at);
        let name = rest[..end].to_ascii_lowercase();
        rest = rest[end..].trim_start();
        let Some(value) = rest.strip_prefix('=') else {
            found.push((name, String::new()));
            continue;
        };
        let value = value.trim_start();
        let (written, after) = match value.chars().next() {
            Some(quote @ ('"' | '\'')) => {
                let inside = &value[1..];
                inside.split_once(quote).unwrap_or((inside, ""))
            }
            _ => {
                let end = value
                    .find(|c: char| c.is_whitespace() || c == '>')
                    .unwrap_or(value.len());
                value.split_at(end)
            }
        };
        found.push((name, decoded(written)));
        rest = after;
    }
}

pub(crate) fn find_ignoring_case(text: &str, wanted: &str) -> Option<usize> {
    text.as_bytes()
        .windows(wanted.len())
        .position(|piece| piece.eq_ignore_ascii_case(wanted.as_bytes()))
}

/// `written` with each `&amp;`, `&#39;` and the like as the character it stands for. The
/// markdown parser has the whole list, so it is asked.
pub(crate) fn decoded(written: &str) -> String {
    use pulldown_cmark::{Event, Parser};
    let mut out = String::with_capacity(written.len());
    let mut rest = written;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(entity) = entity(rest) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        for event in Parser::new(entity) {
            if let Event::Text(text) = event {
                out.push_str(&text);
            }
        }
        // A space of any kind is trimmed from the end of a paragraph.
        if matches!(entity, "&nbsp;" | "&#160;" | "&#32;" | "&#xa0;" | "&#xA0;") {
            out.push(' ');
        }
        rest = &rest[entity.len()..];
    }
    out.push_str(rest);
    out
}

/// What `text`, which begins with `&`, begins with, if it is written as `&amp;` is.
pub(crate) fn entity(text: &str) -> Option<&str> {
    let end = text.bytes().take(34).position(|byte| byte == b';')?;
    let inside = text.get(1..end)?;
    let written = inside
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'#');
    (written && !inside.is_empty()).then(|| &text[..=end])
}

/// The page as text, or nothing when it is not a page.
pub(crate) fn decode(bytes: &[u8]) -> Option<String> {
    decode_file(bytes).filter(|text| looks_like_a_page(text))
}

/// A file as text, whether or not it is a page. Nearly all are UTF-8; an older one may have
/// a byte for each letter.
pub(crate) fn decode_file(bytes: &[u8]) -> Option<String> {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    if bytes.contains(&0) {
        return None;
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        return Some(text.to_owned());
    }
    let as_letters: String = bytes.iter().map(|byte| char::from(*byte)).collect();
    let head = as_letters.get(..4096).unwrap_or(&as_letters);
    let head = head.to_ascii_lowercase();
    let named = head.split_once("charset=").map(|(_, rest)| {
        rest.trim_start_matches(['"', '\''])
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_')
            .next()
            .unwrap_or_default()
            .to_owned()
    });
    match named.as_deref() {
        Some("iso-8859-1" | "latin1" | "windows-1252") => Some(bytes.iter().map(old).collect()),
        // One wrong byte far down a page does not matter to its head.
        None | Some("utf-8" | "utf8") => Some(String::from_utf8_lossy(bytes).into_owned()),
        Some(_) => None,
    }
}

/// A byte of Windows-1252, whose marks are the ones a Latin-1 page uses in truth.
fn old(byte: &u8) -> char {
    match byte {
        0x80 => '€',
        0x85 => '…',
        0x91 => '‘',
        0x92 => '’',
        0x93 => '“',
        0x94 => '”',
        0x95 => '•',
        0x96 => '–',
        0x97 => '—',
        0x99 => '™',
        byte => char::from(*byte),
    }
}

/// Whether this begins as a page does. What is at an address can as well be a file.
fn looks_like_a_page(text: &str) -> bool {
    let start: String = text.trim_start().chars().take(1024).collect();
    let start = start.to_ascii_lowercase();
    start.starts_with('<')
        && ["<!doctype html", "<html", "<head", "<meta", "<title"]
            .iter()
            .any(|tag| start.contains(tag))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_known_by_its_open_graph_tags() {
        let page = read(
            br#"<!DOCTYPE html><html><head>
            <!-- <meta property="og:title" content="Not this"> -->
            <script>var a = '<meta property="og:title" content="Nor this">';</script>
            <title>Plain title | Site</title>
            <META content='Tea &amp; "cake" &rsquo;til&nbsp;10 &#8212; &lt;b&gt;' property=og:title />
            <meta name="description" content="Plain">
            <meta property="og:description" content="What
              it is &unknown; about">
            <meta property="og:image" content="/a.png?x=1&amp;y=2"><meta property="og:image" content="/b.png">
            </head><body><meta property="og:image" content="/c.png"></body></html>"#,
        )
        .unwrap();
        assert_eq!(page.title, "Tea & \"cake\" \u{2019}til 10 \u{2014} <b>");
        assert_eq!(page.description, "What it is &unknown; about");
        assert_eq!(page.picture.as_deref(), Some("/a.png?x=1&y=2"));
    }

    #[test]
    fn a_page_with_none_is_known_by_what_it_has() {
        let page = |html: &str| read(html.as_bytes());
        let plain = page("<html><title>\n A  page </TITLE><meta name=description content=Short>");
        assert_eq!(
            plain,
            Some(Page {
                title: "A page".into(),
                description: "Short".into(),
                picture: None
            })
        );
        let twitter = page(
            "<html><head><title>T</title><meta name='twitter:title' content='W'>\
             <meta name='twitter:image' content='https://a.com/w.png'><meta name='description' content='W'>",
        )
        .unwrap();
        // A description that only says the title again is no description.
        assert_eq!(
            (twitter.title.as_str(), twitter.description.as_str()),
            ("W", "")
        );
        assert_eq!(twitter.picture.as_deref(), Some("https://a.com/w.png"));
        assert_eq!(page("<html><head></head><title>After</title>"), None);
        assert_eq!(page("{\"title\":\"x\"}"), None);
        assert_eq!(read(b"%PDF-1.7\xff\xfe"), None);
        assert_eq!(page(""), None);
        // Cut short part-way through a tag.
        assert_eq!(page("<html><meta property=\"og:title"), None);
        assert_eq!(page("<html><title>Half").unwrap().title, "Half");
    }

    #[test]
    fn a_page_in_older_letters_is_read() {
        let latin = b"<html><meta charset=iso-8859-1><title>Caf\xe9 \x96 menu</title>";
        assert_eq!(read(latin).unwrap().title, "Caf\u{e9} \u{2013} menu");
        assert_eq!(
            read(b"<html><meta charset=shift_jis><title>\x83\x65</title>"),
            None
        );
    }

    #[test]
    fn long_words_are_cut_at_a_word() {
        assert_eq!(cut("one two, three", 9), "one two…");
        assert_eq!(cut("one\u{202e} two\n", 9), "one two");
        assert_eq!(cut(&"é".repeat(12), 10), format!("{}…", "é".repeat(10)));
    }

    #[test]
    fn only_pages_on_the_web_are_asked() {
        for yes in [
            "https://example.com",
            "http://www.example.co.uk:8080/a?b=c#d",
            "https://en.wikipedia.org/wiki/Rust_(programming_language)",
            "https://8.8.8.8/",
            "https://example.com/?tokenless&v=1&token=",
        ] {
            assert!(may_be_asked(yes), "{yes}");
        }
        for no in [
            "ftp://example.com",
            "https://localhost:3000",
            "http://127.0.0.1/",
            "http://127.1/",
            "http://0x7f.1/",
            "http://2130706433/",
            "http://192.168.1.1/admin",
            "http://169.254.169.254/latest",
            "http://[::1]/",
            "http://nas/",
            "http://nas.local./",
            "https://user:pass@example.com/",
            "https://example.com/reset?reset_token=abc",
            "https://example.com/in?a=1&CODE=abc",
            "https://example.com/#access_token=abc",
            "https://a.s3.amazonaws.com/f?X-Amz-Signature=abc",
        ] {
            assert!(!may_be_asked(no), "{no}");
        }
        assert_eq!(host("https://WWW.Example.com/A").unwrap(), "example.com");
    }

    #[test]
    fn a_page_to_sign_in_at_is_not_the_one_asked_for() {
        let mail = "https://mail.google.com";
        assert!(is_sign_in(
            mail,
            "https://accounts.google.com/v3/signin/identifier?x"
        ));
        assert!(is_sign_in(
            "https://a.com/doc",
            "https://a.com/users/sign_in"
        ));
        assert!(!is_sign_in(
            "https://bit.ly/x",
            "https://example.com/login-design"
        ));
        assert!(!is_sign_in("https://a.com/login", "https://a.com/login/"));
    }

    #[test]
    fn a_picture_s_address_is_the_page_s_own() {
        let at = |written| join("https://a.com/b/c?d/e", written);
        assert_eq!(at("https://x.com/i.png").unwrap(), "https://x.com/i.png");
        assert_eq!(at("//x.com/i.png").unwrap(), "https://x.com/i.png");
        assert_eq!(at("/i.png").unwrap(), "https://a.com/i.png");
        assert_eq!(at("i.png").unwrap(), "https://a.com/b/i.png");
        assert_eq!(
            join("https://a.com", "i.png").unwrap(),
            "https://a.com/i.png"
        );
        assert_eq!(at("data:image/png;base64,AA"), None);
        assert_eq!(at("file:///etc/passwd"), None);
        assert_eq!(at(" "), None);
    }
}

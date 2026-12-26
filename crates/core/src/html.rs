//! The HTML written in a note, read as tags and the text between them. Not a parser of
//! HTML: enough to copy the files a note's tags name (`carried`) and to write the tags an
//! exported page keeps (`export`).

use std::ops::Range;

/// One tag, opening or closing.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Tag {
    /// The whole tag, from `<` to `>`, in bytes of what was read.
    pub range: Range<usize>,
    /// Its name in lower case.
    pub name: String,
    pub closing: bool,
    /// Each attribute's name in lower case, and where its value is, without quotes. An
    /// attribute with no value has an empty range.
    pub attributes: Vec<(String, Range<usize>)>,
}

impl Tag {
    /// Where the value of the attribute `name` is.
    pub fn value(&self, name: &str) -> Option<Range<usize>> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Piece {
    /// Anything that is not a tag or a comment, including a `<` that opens neither.
    Text(Range<usize>),
    Tag(Tag),
    Comment(Range<usize>),
}

/// What `html` is made of, in order, with nothing left out.
pub(crate) fn pieces(html: &str) -> Vec<Piece> {
    let mut found = Vec::new();
    let mut text_from = 0;
    let mut at = 0;
    while let Some(open) = html[at..].find('<') {
        let start = at + open;
        let rest = &html[start..];
        let piece = if rest.starts_with("<!--") {
            // A comment that is never closed takes the rest.
            let end = rest.find("-->").map_or(html.len(), |end| start + end + 3);
            Some((Piece::Comment(start..end), end))
        } else {
            tag_at(html, start).map(|tag| {
                let end = tag.range.end;
                (Piece::Tag(tag), end)
            })
        };
        match piece {
            Some((piece, end)) => {
                if text_from < start {
                    found.push(Piece::Text(text_from..start));
                }
                found.push(piece);
                at = end;
                text_from = end;
            }
            None => at = start + 1,
        }
    }
    if text_from < html.len() {
        found.push(Piece::Text(text_from..html.len()));
    }
    found
}

/// The tag that starts at `start`, where `html` has a `<`. `None` when what follows is not
/// a tag, or is one that is never closed.
fn tag_at(html: &str, start: usize) -> Option<Tag> {
    let bytes = html.as_bytes();
    let mut at = start + 1;
    let closing = bytes.get(at) == Some(&b'/');
    if closing {
        at += 1;
    }
    let skip_space = |mut at: usize| {
        while bytes.get(at).is_some_and(u8::is_ascii_whitespace) {
            at += 1;
        }
        at
    };
    let word = |mut at: usize, stops: &[u8]| {
        while bytes
            .get(at)
            .is_some_and(|byte| !byte.is_ascii_whitespace() && !stops.contains(byte))
        {
            at += 1;
        }
        at
    };
    if !bytes.get(at).is_some_and(u8::is_ascii_alphabetic) {
        return None;
    }
    let end = word(at, b"/>");
    let name = &html[at..end];
    // `<https://…>` and `<a@b.com>` are addresses.
    if !name
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    {
        return None;
    }
    let name = name.to_ascii_lowercase();
    at = end;
    let mut attributes = Vec::new();
    loop {
        at = skip_space(at);
        match bytes.get(at)? {
            b'>' => {
                return Some(Tag {
                    range: start..at + 1,
                    name,
                    closing,
                    attributes,
                });
            }
            b'/' => at += 1,
            b'<' => return None,
            _ => {
                // At least one byte, so that a stray `=` or quote is stepped over.
                let end = word(at + 1, b"=/>");
                let key = html.get(at..end)?.to_ascii_lowercase();
                at = skip_space(end);
                if bytes.get(at) != Some(&b'=') {
                    attributes.push((key, end..end));
                    continue;
                }
                at = skip_space(at + 1);
                let value = match bytes.get(at)? {
                    quote @ (b'"' | b'\'') => {
                        let from = at + 1;
                        let to = from + html[from..].find(*quote as char)?;
                        at = to + 1;
                        from..to
                    }
                    _ => {
                        let to = word(at, b">");
                        let value = at..to;
                        at = to;
                        value
                    }
                };
                attributes.push((key, value));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether it closes, its name, and each attribute with its value.
    type Read<'a> = (bool, String, Vec<(String, &'a str)>);

    fn tags(html: &str) -> Vec<Read<'_>> {
        pieces(html)
            .into_iter()
            .filter_map(|piece| match piece {
                Piece::Tag(tag) => Some((
                    tag.closing,
                    tag.name,
                    tag.attributes
                        .into_iter()
                        .map(|(key, value)| (key, &html[value]))
                        .collect(),
                )),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn tags_and_their_values_are_found() {
        let html = "<DIV align=center>\n<img\n  src=\"a b.png\" alt='>' hidden/></div>";
        assert_eq!(
            tags(html),
            [
                (false, "div".into(), vec![("align".into(), "center")]),
                (
                    false,
                    "img".into(),
                    vec![
                        ("src".into(), "a b.png"),
                        ("alt".into(), ">"),
                        ("hidden".into(), "")
                    ]
                ),
                (true, "div".into(), vec![]),
            ]
        );
    }

    #[test]
    fn what_is_not_a_tag_is_text() {
        let html = "a < b <https://a.com> <!-- <img> --> <p é=\"";
        assert!(tags(html).is_empty());
        let whole: String = pieces(html)
            .iter()
            .map(|piece| match piece {
                Piece::Text(range) | Piece::Comment(range) => &html[range.clone()],
                Piece::Tag(tag) => &html[tag.range.clone()],
            })
            .collect();
        assert_eq!(whole, html);
    }
}

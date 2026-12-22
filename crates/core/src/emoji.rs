//! Emoji written as GitHub writes them: `:tada:` is 🎉 (the plan, section 3.19).
//!
//! The note keeps what was typed. The views and an export show the emoji in its place,
//! and typing `:` and two letters offers the names that fit. The names are GitHub's, from
//! the `emojis` crate; a word between two colons that is not one of them is left alone.

use std::borrow::Cow;
use std::ops::Range;

use crate::rank;

/// How many letters are typed after the `:` before anything is offered.
const LEAST: usize = 2;

/// An emoji and the name it is offered by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offered {
    pub emoji: &'static str,
    pub shortcode: &'static str,
}

fn in_name(byte: u8) -> bool {
    byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b'+' | b'-')
}

/// Every shortcode in `text` that names an emoji: where it is, with its colons, and the
/// emoji. One that touches a letter, a digit or a colon before it, or that follows a
/// slash or a backslash, is ordinary text, so that `10:30:45` and `a::b::c` are.
pub fn find(text: &str) -> Vec<(Range<usize>, &'static str)> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(open) = text[at..].find(':').map(|offset| at + offset) {
        at = open + 1;
        let free = text[..open]
            .chars()
            .next_back()
            // Two shortcodes may stand side by side.
            .is_none_or(|before| {
                found
                    .last()
                    .is_some_and(|(last, _): &(Range<usize>, _)| last.end == open)
                    || !(before.is_alphanumeric() || matches!(before, ':' | '\\' | '/'))
            });
        if !free {
            continue;
        }
        let length = bytes[at..]
            .iter()
            .take_while(|byte| in_name(**byte))
            .count();
        let close = at + length;
        if length == 0 || bytes.get(close) != Some(&b':') {
            continue;
        }
        if let Some(emoji) = emojis::get_by_shortcode(&text[at..close]) {
            found.push((open..close + 1, emoji.as_str()));
            at = close + 1;
        }
    }
    found
}

/// `text`, a line of a note or a title, with every shortcode shown as its emoji, for
/// where it is not drawn as markdown. Those in inline code are left as they are.
pub fn shown(text: &str) -> Cow<'_, str> {
    let mut found = find(text);
    found.retain(|(range, _)| text[..range.start].matches('`').count().is_multiple_of(2));
    put_in(text, found)
}

/// The same for text that is known to hold no code, as the parser gives it.
pub fn shown_in_text(text: &str) -> Cow<'_, str> {
    put_in(text, find(text))
}

fn put_in<'a>(text: &'a str, found: Vec<(Range<usize>, &'static str)>) -> Cow<'a, str> {
    if found.is_empty() {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    for (range, emoji) in found {
        out.push_str(&text[copied..range.start]);
        out.push_str(emoji);
        copied = range.end;
    }
    out.push_str(&text[copied..]);
    Cow::Owned(out)
}

/// The shortcode being typed at the caret. `before` is the caret's line up to the caret;
/// the answer is where the name after its `:` starts.
pub fn typing(before: &str) -> Option<usize> {
    let open = before.rfind(':')?;
    let typed = &before[open + 1..];
    let free = before[..open]
        .chars()
        .next_back()
        .is_none_or(|before| !(before.is_alphanumeric() || matches!(before, ':' | '\\' | '/')));
    // Inside inline code a colon is a colon.
    let in_code = before[..open].matches('`').count() % 2 == 1;
    (free && !in_code && typed.len() >= LEAST && typed.bytes().all(in_name)).then_some(open + 1)
}

/// The emoji whose names fit what has been typed, the best first.
pub fn offer(typed: &str, most: usize) -> Vec<Offered> {
    let names: Vec<Offered> = emojis::iter()
        .flat_map(|emoji| {
            emoji.shortcodes().map(|shortcode| Offered {
                emoji: emoji.as_str(),
                shortcode,
            })
        })
        .collect();
    let candidates = names
        .iter()
        .enumerate()
        .map(|(at, offered)| (at, offered.shortcode));
    let mut offered: Vec<Offered> = Vec::new();
    for (at, _) in rank::rank(typed, candidates, most * 3) {
        // An emoji with several names is offered once, by the one that fits best.
        if !offered.iter().any(|other| other.emoji == names[at].emoji) {
            offered.push(names[at]);
        }
        if offered.len() == most {
            break;
        }
    }
    offered
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcode_is_shown_as_its_emoji() {
        assert_eq!(shown("Shipped :tada:"), "Shipped 🎉");
        assert_eq!(shown(":+1::rocket: (:tada:)"), "👍🚀 (🎉)");
        assert_eq!(shown("Ünïcode :tada: é"), "Ünïcode 🎉 é");
    }

    #[test]
    fn what_only_looks_like_one_is_left_alone() {
        for text in [
            "10:30:45",
            "std::rocket::fuel",
            ":no_such_emoji:",
            "\\:tada:",
            "a:tada:",
            ": tada :",
            ":Tada:",
            "`:tada:`",
            "::",
            ":",
            "",
        ] {
            assert_eq!(shown(text), text);
            assert!(matches!(shown(text), Cow::Borrowed(_)));
        }
    }

    #[test]
    fn a_name_being_typed_is_found_after_a_colon_of_its_own() {
        assert_eq!(typing("Done :ta"), Some(6));
        assert_eq!(typing(":roc"), Some(1));
        for other in [
            "Done :t",
            "10:30",
            "Note: ta",
            "`:ta",
            "https://a:ro",
            ":tada:",
            "a::ta",
        ] {
            assert_eq!(typing(other), None, "{other}");
        }
    }

    #[test]
    fn the_best_fit_is_offered_first_and_each_emoji_once() {
        let offered = offer("roc", 8);
        assert_eq!(offered.first().map(|first| first.shortcode), Some("rock"));
        assert!(offered.iter().any(|one| one.emoji == "🚀"), "{offered:?}");
        let mut emoji: Vec<&str> = offered.iter().map(|one| one.emoji).collect();
        emoji.sort_unstable();
        emoji.dedup();
        assert_eq!(emoji.len(), offered.len());
        assert!(offered.len() <= 8);
    }
}

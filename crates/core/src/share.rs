//! What the Share menu of another app gives Russ.MD, and what is made of it (the plan,
//! section 3.17). `crates/share` is the box that menu opens.
//!
//! An app shares a web page as its address, words as words, and either with a title, in
//! parts that arrive one at a time and in no order. What is made of them is text that the
//! user can change before it is added.

use crate::{address, link, text};

/// What has arrived so far.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shared {
    page: Option<String>,
    title: String,
    words: String,
}

impl Shared {
    /// Takes an address. One that is not of a web page is kept as words, so that nothing
    /// that was shared is lost without being seen.
    pub fn take_address(&mut self, given: &str) {
        let given = given.trim();
        let whole = given.contains("://");
        match link::address(given).ok().filter(|_| whole) {
            Some(page) if self.page.is_none() => {
                // Some apps give the address as words as well.
                if self.words == page {
                    self.words.clear();
                }
                self.page = Some(page);
            }
            _ => self.take_words(given),
        }
    }

    /// Takes words. An app may give the same ones twice, as its text and as a part.
    pub fn take_words(&mut self, given: &str) {
        let given = text::plain(given);
        let given = given.trim_matches('\n').trim_end();
        if given.trim().is_empty()
            || self.page.as_deref() == Some(given.trim())
            || self.words == given
        {
            return;
        }
        if !self.words.is_empty() {
            self.words.push_str("\n\n");
        }
        self.words.push_str(given);
    }

    pub fn take_title(&mut self, given: &str) {
        let given = text::plain(given);
        self.title = given.split_whitespace().collect::<Vec<_>>().join(" ");
    }

    /// Whether there is a web page, which can go to Links as well as in a note.
    pub fn is_a_page(&self) -> bool {
        self.page.is_some()
    }

    /// What the box shows, for the user to change: the words, and then the address on a line
    /// of its own, which today's note shows as a card.
    pub fn text(&self) -> String {
        match &self.page {
            Some(page) if self.words.is_empty() => page.clone(),
            Some(page) => format!("{}\n\n{page}", self.words),
            None => self.words.clone(),
        }
    }

    /// The address that puts the page in the app's box for a link, with the rest of what is
    /// in this one, `typed`, as its note. `None` if there is no page, or if there is more
    /// than an address can bring.
    pub fn to_links(&self, typed: &str) -> Option<String> {
        let page = self.page.as_deref()?;
        // The user may have put another address in its place, or taken it out.
        let (page, note) = match typed.split_once(page) {
            Some((before, after)) => (page.to_owned(), joined(before, after)),
            None => link::from_words(typed)
                .filter(|_| typed.contains("://"))
                .unwrap_or_else(|| (page.to_owned(), typed.trim().to_owned())),
        };
        address::to_save_link(&page, &self.title, &note)
    }
}

/// What was before the address and after it, without the space that was round it.
fn joined(before: &str, after: &str) -> String {
    let (before, after) = (before.trim(), after.trim());
    if before.is_empty() || after.is_empty() {
        format!("{before}{after}")
    } else {
        format!("{before}\n\n{after}")
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::address::Asked;

    const PAGE: &str = "https://example.com/a?b=1&c=caf%C3%A9";

    fn links(shared: &Shared, typed: &str) -> (String, String, String) {
        match address::read(&shared.to_links(typed).unwrap()) {
            Some(Asked::SaveLink {
                address,
                title,
                words,
            }) => (address, title, words),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_page_is_its_address() {
        let mut shared = Shared::default();
        shared.take_address(PAGE);
        assert!(shared.is_a_page());
        assert_eq!(shared.text(), PAGE);
        assert_eq!(links(&shared, PAGE), (PAGE.into(), "".into(), "".into()));
    }

    #[test]
    fn words_come_before_the_address_whichever_arrives_first() {
        let (mut one, mut other) = (Shared::default(), Shared::default());
        one.take_address(PAGE);
        one.take_words("What it says\r\n");
        other.take_words("What it says\r\n");
        other.take_address(PAGE);
        assert_eq!(one, other);
        assert_eq!(one.text(), format!("What it says\n\n{PAGE}"));
    }

    #[test]
    fn what_is_given_twice_is_shown_once() {
        let mut shared = Shared::default();
        shared.take_words(PAGE);
        shared.take_address(PAGE);
        shared.take_words(PAGE);
        assert_eq!(shared.text(), PAGE);
        let mut shared = Shared::default();
        shared.take_words("Call Sam");
        shared.take_words("Call Sam\n");
        assert_eq!(shared.text(), "Call Sam");
        assert!(!shared.is_a_page());
        assert_eq!(shared.to_links("Call Sam"), None);
    }

    #[test]
    fn an_address_that_is_not_of_a_web_page_is_kept_as_words() {
        for given in ["mailto:sam@example.com", "file:///etc/hosts", "Call Sam"] {
            let mut shared = Shared::default();
            shared.take_address(given);
            assert!(!shared.is_a_page(), "{given}");
            assert_eq!(shared.text(), given);
        }
        let mut shared = Shared::default();
        shared.take_words(" \n\u{7}");
        assert_eq!(shared.text(), "");
    }

    #[test]
    fn what_was_typed_round_the_address_is_the_note_of_the_link() {
        let mut shared = Shared::default();
        shared.take_address(PAGE);
        shared.take_title("  This &\nthat ");
        let made = links(&shared, &format!("Read this\n\n{PAGE}\n\nfor Friday"));
        assert_eq!(
            made,
            (
                PAGE.into(),
                "This & that".into(),
                "Read this\n\nfor Friday".into()
            )
        );
        // The address taken out, and another in its place.
        assert_eq!(links(&shared, "Read this").0, PAGE);
        assert_eq!(links(&shared, "Read this").2, "Read this");
        let (page, _, note) = links(&shared, "Read this https://example.org/other");
        assert_eq!(
            (page.as_str(), note.as_str()),
            ("https://example.org/other", "Read this")
        );
    }
}

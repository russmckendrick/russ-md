//! What the Share menu of another app gives Russ.MD, and what is made of it (the plan,
//! section 3.17). `crates/share` is the box that menu opens.
//!
//! An app shares a web page as its address, words as words, and either with a title, in
//! parts that arrive one at a time and in no order. The box shows the page as a card, and
//! the words in a field, where the user can change them or write a note about the page.

use crate::{address, link, page, text};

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

    /// The web page, which can go to Links as well as in a note.
    pub fn page(&self) -> Option<Page<'_>> {
        let address = self.page.as_deref()?;
        let shown = link::shown_address(address);
        let title = match page::host(address) {
            _ if !self.title.is_empty() => self.title.clone(),
            Some(host) => host,
            None => shown.clone(),
        };
        Some(Page {
            letter: link::first_letter(&title),
            title,
            shown,
            address,
        })
    }

    /// What the field begins with.
    pub fn words(&self) -> &str {
        &self.words
    }

    /// What goes in today's note: what is in the field, `typed`, and then the page's address
    /// on a line of its own, which the note shows as a card. Empty if there is neither.
    pub fn text(&self, typed: &str) -> String {
        let typed = if typed.trim().is_empty() { "" } else { typed };
        match self.page.as_deref() {
            Some(page) if typed.is_empty() => page.to_owned(),
            Some(page) => format!("{}\n\n{page}", typed.trim_end()),
            None => typed.to_owned(),
        }
    }

    /// The address that puts the page in the app's box for a link, with what is in the field,
    /// `typed`, as its note. `None` if there is no page, or if there is more than an address
    /// can bring.
    pub fn to_links(&self, typed: &str) -> Option<String> {
        address::to_save_link(self.page.as_deref()?, &self.title, typed.trim())
    }
}

/// A web page that was shared, as the card in the box says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page<'a> {
    /// Its title, or the name of its server if the app gave none.
    pub title: String,
    /// The letter that stands where there is no picture.
    pub letter: String,
    /// Its address as it is read.
    pub shown: String,
    pub address: &'a str,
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
    fn a_page_is_a_card_and_its_address() {
        let mut shared = Shared::default();
        assert_eq!(shared.page(), None);
        assert_eq!(shared.text(" \n"), "");
        shared.take_address("https://www.example.com/a?b=1");
        let page = shared.page().unwrap();
        assert_eq!(
            (&*page.title, &*page.letter, &*page.shown, page.address),
            (
                "example.com",
                "E",
                "example.com/a?b=1",
                "https://www.example.com/a?b=1"
            )
        );
        assert_eq!(shared.words(), "");
        assert_eq!(shared.text(" \n"), "https://www.example.com/a?b=1");
        shared.take_title("  “This” &\nthat ");
        let page = shared.page().unwrap();
        assert_eq!((&*page.title, &*page.letter), ("“This” & that", "T"));
    }

    #[test]
    fn a_name_that_passes_for_a_server_is_not_shown_as_one() {
        let mut shared = Shared::default();
        shared.take_address("https://example.com@evil.example/a");
        if let Some(page) = shared.page() {
            assert_eq!(page.title, "example.com@evil.example/a");
        }
    }

    #[test]
    fn words_come_before_the_address_whichever_arrives_first() {
        let (mut one, mut other) = (Shared::default(), Shared::default());
        one.take_address(PAGE);
        one.take_words("What it says\r\n");
        other.take_words("What it says\r\n");
        other.take_address(PAGE);
        assert_eq!(one, other);
        assert_eq!(one.words(), "What it says");
        assert_eq!(one.text(one.words()), format!("What it says\n\n{PAGE}"));
    }

    #[test]
    fn what_is_given_twice_is_shown_once() {
        let mut shared = Shared::default();
        shared.take_words(PAGE);
        shared.take_address(PAGE);
        shared.take_words(PAGE);
        assert_eq!(shared.words(), "");
        assert_eq!(shared.text(""), PAGE);
        let mut shared = Shared::default();
        shared.take_words("Call Sam");
        shared.take_words("Call Sam\n");
        assert_eq!(shared.words(), "Call Sam");
        assert_eq!(shared.page(), None);
        assert_eq!(shared.to_links("Call Sam"), None);
    }

    #[test]
    fn an_address_that_is_not_of_a_web_page_is_kept_as_words() {
        for given in ["mailto:sam@example.com", "file:///etc/hosts", "Call Sam"] {
            let mut shared = Shared::default();
            shared.take_address(given);
            assert_eq!(shared.page(), None, "{given}");
            assert_eq!(shared.words(), given);
            assert_eq!(shared.text(given), given);
        }
        let mut shared = Shared::default();
        shared.take_words(" \n\u{7}");
        assert_eq!(shared.words(), "");
    }

    #[test]
    fn what_was_typed_is_the_note_of_the_link() {
        let mut shared = Shared::default();
        shared.take_address(PAGE);
        shared.take_title("  This &\nthat ");
        assert_eq!(
            links(&shared, "Read this\n\nfor Friday\n"),
            (
                PAGE.into(),
                "This & that".into(),
                "Read this\n\nfor Friday".into()
            )
        );
        assert_eq!(links(&shared, " ").2, "");
        // An address in the note is a part of the note.
        assert_eq!(links(&shared, "See https://example.org").0, PAGE);
    }
}

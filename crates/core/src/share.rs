//! What the Share menu of another app gives Russ.MD, and what is made of it (the plan,
//! section 3.17). `crates/share` is the box that menu opens.
//!
//! An app shares a web page as its address, words as words, and either with a title, in
//! parts that arrive one at a time and in no order. The box shows the page as a card, and
//! the words in a field, where the user can change them or write a note about the page.
//! Some apps, such as Instapaper, put a page's address in the words, and it is looked for.

use crate::{address, link, page, text};

/// What has arrived so far. What is made of it does not depend on what came first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shared {
    address: Option<String>,
    title: String,
    words: Vec<String>,
    said: Option<Said>,
    found: Option<Found>,
}

/// What a page said of itself, when Safari asked it (`packaging/SharePage.js`).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Said {
    address: String,
    title: String,
    /// What was selected in it.
    words: String,
}

/// A page whose address was in the words, when no other was given.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Found {
    address: String,
    /// The line above the address, if it can be the page's title.
    title: String,
    /// The words without those two lines.
    words: Vec<String>,
}

impl Shared {
    /// Takes an address. One that is not of a web page is kept as words, so that nothing
    /// that was shared is lost without being seen.
    pub fn take_address(&mut self, given: &str) {
        let given = given.trim();
        match web_page(given) {
            Some(page) if self.address.is_none() => self.address = Some(page),
            _ => self.take_words(given),
        }
        self.look();
    }

    pub fn take_words(&mut self, given: &str) {
        let given = tidy(given);
        if !given.trim().is_empty() {
            self.words.push(given);
        }
        self.look();
    }

    pub fn take_title(&mut self, given: &str) {
        self.title = one_line(given);
        self.look();
    }

    /// Takes what the page says of itself. It is the page that is open, which is not what was
    /// shared if that is a link in it, so it counts only when the two have one address.
    pub fn take_page(&mut self, address: &str, title: &str, selected: &str) {
        if let Some(address) = web_page(address.trim()) {
            self.said = Some(Said {
                address,
                title: one_line(title),
                words: tidy(selected),
            });
        }
        self.look();
    }

    /// Looks for a page in the words, which counts only while nothing else says which it is.
    fn look(&mut self) {
        let given = self.address.is_some() || self.said.is_some();
        self.found = (!given).then(|| find(&self.words, &self.title)).flatten();
    }

    fn said(&self) -> Option<&Said> {
        self.said.as_ref().filter(|said| {
            self.address
                .as_deref()
                .is_none_or(|address| link::key(address) == link::key(&said.address))
        })
    }

    fn address(&self) -> Option<&str> {
        let said = || self.said().map(|said| said.address.as_str());
        let found = || self.found.as_ref().map(|found| found.address.as_str());
        self.address.as_deref().or_else(said).or_else(found)
    }

    fn title(&self) -> &str {
        let said = self.said().map(|said| said.title.as_str());
        let found = self.found.as_ref().map(|found| found.title.as_str());
        [said, Some(&self.title), found]
            .into_iter()
            .flatten()
            .find(|title| !title.is_empty())
            .unwrap_or_default()
    }

    /// The web page, which can go to Links as well as in a note.
    pub fn page(&self) -> Option<Page<'_>> {
        let address = self.address()?;
        let shown = link::shown_address(address);
        let title = match page::host(address) {
            _ if !self.title().is_empty() => self.title().to_owned(),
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

    /// What the field begins with: the words that were shared, each once. An app may give the
    /// same ones twice, as its text and as a part, and a page's address or title as words.
    pub fn words(&self) -> String {
        let selected = self.said().map(|said| said.words.as_str());
        let words = self
            .found
            .as_ref()
            .map_or(&self.words, |found| &found.words);
        let mut kept: Vec<&str> = Vec::new();
        for words in words.iter().map(String::as_str).chain(selected) {
            let of_the_page = self
                .address()
                .is_some_and(|address| words.trim() == address || same(words, self.title()));
            if !words.trim().is_empty() && !of_the_page && !kept.iter().any(|had| same(had, words))
            {
                kept.push(words);
            }
        }
        kept.join("\n\n")
    }

    /// What goes in today's note: what is in the field, `typed`, and then the page's address
    /// on a line of its own, which the note shows as a card. Empty if there is neither.
    ///
    /// The line that was taken for a title is put back above the address. It may be something
    /// else, and what was shared is not to be lost on a guess.
    pub fn text(&self, typed: &str) -> String {
        let typed = if typed.trim().is_empty() { "" } else { typed };
        let Some(address) = self.address() else {
            return typed.to_owned();
        };
        let page = match &self.found {
            Some(Found { title, .. }) if !title.is_empty() && !typed.contains(title.as_str()) => {
                format!("{title}\n{address}")
            }
            _ => address.to_owned(),
        };
        if typed.is_empty() {
            page
        } else {
            format!("{}\n\n{page}", typed.trim_end())
        }
    }

    /// The address that puts the page in the app's box for a link, with what is in the field,
    /// `typed`, as its note. `None` if there is no page, or if there is more than an address
    /// can bring.
    pub fn to_links(&self, typed: &str) -> Option<String> {
        address::to_save_link(self.address()?, self.title(), typed.trim())
    }
}

/// The address of a web page, if this is a whole one.
fn web_page(given: &str) -> Option<String> {
    given
        .contains("://")
        .then(|| link::address(given).ok())
        .flatten()
}

/// The longest line that is taken for a title, in characters.
const TITLE: usize = 200;

/// The one page that is in the words, on a line of its own. With two pages there is no
/// saying which is meant, and an address inside a sentence belongs to the sentence.
/// `title` is the one that the app gave, if it gave one.
fn find(words: &[String], title: &str) -> Option<Found> {
    let mut found: Option<Found> = None;
    let mut rest = Vec::new();
    for words in words {
        let lines: Vec<&str> = words.lines().collect();
        let mut taken = vec![false; lines.len()];
        for (at, line) in lines.iter().enumerate() {
            let line = line.trim();
            let one = !line.contains(char::is_whitespace);
            let Some(address) = one.then(|| web_page(line)).flatten() else {
                continue;
            };
            let found = found.get_or_insert_with(|| Found {
                address: address.clone(),
                title: String::new(),
                words: Vec::new(),
            });
            if link::key(&found.address) != link::key(&address) {
                return None;
            }
            taken[at] = true;
            let Some(above) = title_above(&lines[..at]) else {
                continue;
            };
            let known = if title.is_empty() {
                &found.title
            } else {
                title
            };
            if known.is_empty() || same(known, above) {
                found.title = one_line(above);
                taken[at - 1] = true;
            }
        }
        rest.push(without(&lines, &taken));
    }
    found.map(|found| Found {
        words: rest,
        ..found
    })
}

/// The last of these lines, if it can be the title of the page whose address comes next: a
/// line that stands by itself, and not the end of a paragraph or what leads up to a link.
fn title_above<'a>(lines: &[&'a str]) -> Option<&'a str> {
    let (last, before) = lines.split_last()?;
    let last = last.trim();
    let alone = before.last().is_none_or(|line| line.trim().is_empty());
    let can_be = !last.is_empty() && !last.ends_with(':') && last.chars().count() <= TITLE;
    (alone && can_be && web_page(last).is_none()).then_some(last)
}

/// The lines that were not taken, with one gap where there were two.
fn without(lines: &[&str], taken: &[bool]) -> String {
    let mut kept: Vec<&str> = Vec::new();
    let mut cut = false;
    for (line, taken) in lines.iter().zip(taken) {
        let gap = |line: &&str| line.trim().is_empty();
        if *taken {
            cut = true;
        } else if !(cut && gap(line) && kept.last().is_none_or(gap)) {
            cut = false;
            kept.push(line);
        }
    }
    tidy(&kept.join("\n"))
}

fn tidy(given: &str) -> String {
    text::plain(given).trim_matches('\n').trim_end().to_owned()
}

fn one_line(given: &str) -> String {
    let given = text::plain(given);
    given.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether these are the same words, however they are spaced.
fn same(one: &str, other: &str) -> bool {
    one.split_whitespace().eq(other.split_whitespace())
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
        assert_eq!(one.text(&one.words()), format!("What it says\n\n{PAGE}"));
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
    fn a_page_says_its_title_and_what_is_selected() {
        let (mut one, mut other) = (Shared::default(), Shared::default());
        one.take_address(PAGE);
        one.take_page(PAGE, " This &\nthat ", "What it says\n");
        other.take_page(PAGE, " This &\nthat ", "What it says\n");
        // Safari may give the selection too, spaced in its own way, and the title as words.
        other.take_words("What  it says");
        other.take_words("This & that");
        other.take_address(PAGE);
        for shared in [&one, &other] {
            assert_eq!(shared.page().unwrap().title, "This & that");
            assert_eq!(shared.words().split_whitespace().count(), 3);
        }
        assert_eq!(
            links(&one, &one.words()),
            (PAGE.into(), "This & that".into(), "What it says".into())
        );
        // With nothing else, what the page says is enough.
        let mut alone = Shared::default();
        alone.take_page(PAGE, "", "");
        assert_eq!(alone.text(""), PAGE);
        assert_eq!(alone.page().unwrap().title, "example.com");
    }

    #[test]
    fn a_link_does_not_take_the_title_of_the_page_it_is_on() {
        let mut shared = Shared::default();
        shared.take_page("https://example.com/all", "All of them", "One of them");
        shared.take_address(PAGE);
        assert_eq!(shared.page().unwrap().title, "example.com");
        assert_eq!(shared.words(), "");
        assert_eq!(links(&shared, "").1, "");
        // Nor is a page that is not on the web one.
        let mut shared = Shared::default();
        shared.take_page("about:blank", "Nothing", "Words");
        assert_eq!(shared.page(), None);
    }

    #[test]
    fn a_page_in_the_words_is_a_card() {
        // As Instapaper shares it.
        let mut shared = Shared::default();
        shared.take_words(&format!(
            "“What it says.”\n\nThis & that\n{PAGE}\nvia Instapaper"
        ));
        assert_eq!(shared.page().unwrap().title, "This & that");
        assert_eq!(shared.page().unwrap().address, PAGE);
        assert_eq!(shared.words(), "“What it says.”\n\nvia Instapaper");
        assert_eq!(
            links(&shared, "“What it says.”"),
            (PAGE.into(), "This & that".into(), "“What it says.”".into())
        );
        // The line above may not be a title, so the note has it.
        assert_eq!(
            shared.text("“What it says.”"),
            format!("“What it says.”\n\nThis & that\n{PAGE}")
        );
        assert_eq!(
            shared.text("This & that, again"),
            format!("This & that, again\n\n{PAGE}")
        );
        // An app may give the same words twice, or the address once more.
        let before = shared.clone();
        shared.take_words(PAGE);
        shared.take_words(&format!("This & that\n{PAGE}"));
        assert_eq!(shared.words(), before.words());
        assert_eq!(shared.page(), before.page());
        // An address that is given counts for more, and the words are whole again.
        shared.take_address("https://example.com/other");
        assert_eq!(shared.page().unwrap().title, "example.com");
        assert!(shared.words().contains(PAGE));
    }

    #[test]
    fn the_line_above_an_address_is_not_always_a_title() {
        let shared = |words: &str| {
            let mut shared = Shared::default();
            shared.take_words(words);
            shared
        };
        let long = "word ".repeat(60);
        for before in ["Have a look:", "A paragraph that\nruns on", long.trim()] {
            let shared = shared(&format!("{before}\n{PAGE}"));
            assert_eq!(shared.page().unwrap().title, "example.com", "{before}");
            assert_eq!(shared.words(), before);
        }
        let alone = shared(PAGE);
        assert_eq!(
            (alone.words(), alone.text("")),
            (String::new(), PAGE.into())
        );
        let apart = shared(&format!("One\n\n{PAGE}\n\nTwo"));
        assert_eq!(apart.words(), "One\n\nTwo");
        // The title that the app gives is the title, and another line stays.
        let mut given = shared(&format!("Another\n{PAGE}"));
        given.take_title("Its title");
        assert_eq!(given.page().unwrap().title, "Its title");
        assert_eq!(given.words(), "Another");
    }

    #[test]
    fn words_with_two_pages_or_an_address_in_a_sentence_are_words() {
        for words in [
            format!("{PAGE}\nhttps://example.com/other"),
            format!("See {PAGE} for more"),
            format!("- {PAGE}"),
            "example.com".to_owned(),
        ] {
            let mut shared = Shared::default();
            shared.take_words(&words);
            assert_eq!(shared.page(), None, "{words}");
            assert_eq!(shared.words(), words);
            assert_eq!(shared.text(&words), words);
        }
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

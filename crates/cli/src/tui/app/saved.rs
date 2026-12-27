//! Saved links: the details of one, the text of its page, and which of them are dead (the
//! plan, section 3.31).

use std::path::{Path, PathBuf};

use russmd_core::article::{self, Why};
use russmd_core::dates::{self, Date};
use russmd_core::library::SavedLink;
use russmd_core::link::{self, Change, Page};
use russmd_core::reach::{self, Answer, Checks, Dead, Tally};
use russmd_core::{clip, lang, page, tags};

use super::filing::{Into, Wanted};
use super::form::{About, Above, Field, Form, Holds, Named};
use super::{App, Ask, Column, Input, Place};
use crate::notes::Job;

/// The fields of a link, in the app's order. A video has no description.
pub(super) const TITLE: usize = 0;
const WORDS: usize = 1;
const COLLECTION: usize = 2;
pub(super) const TAGS: usize = 3;
const ABOUT: usize = 4;

/// What a check of the links has said so far.
pub(super) struct Checking {
    tally: Tally,
    total: usize,
}

impl Form {
    /// What was changed of a link, one thing at a time. A title is not taken away.
    pub(super) fn link_changes(&self, had: &Page) -> Vec<Change> {
        let said = |nth: usize| self.fields.get(nth).map(Field::said);
        let mut changes = Vec::new();
        let is_new = |typed: &String, had: &str| typed.trim() != had.trim();
        if let Some(title) = said(TITLE).filter(|title| is_new(title, &had.title))
            && !title.trim().is_empty()
        {
            changes.push(Change::Title(title));
        }
        if let Some(words) = said(WORDS).filter(|words| is_new(words, &had.words)) {
            changes.push(Change::Words(words));
        }
        if let Some(names) = said(TAGS).map(|typed| tags::typed(&typed))
            && names != had.tags
        {
            changes.push(Change::Tags(names));
        }
        if let Some(about) = said(ABOUT).filter(|about| is_new(about, &had.about)) {
            changes.push(Change::About(about));
        }
        changes
    }

    /// The collection that was chosen, if it is not the one the link is in.
    pub(super) fn chosen_collection(&self, had: &Path, all: &[PathBuf]) -> Option<PathBuf> {
        let Holds::One { at, .. } = &self.fields.get(COLLECTION)?.holds else {
            return None;
        };
        all.get(*at).filter(|into| *into != had).cloned()
    }
}

impl App {
    // ----- The details -----------------------------------------------------------------------

    /// The saved page at `on`, if there is one and it is on this Mac.
    fn a_page(&mut self, on: &Path) -> Option<SavedLink> {
        let saved = self.saved(on)?.clone();
        if saved.cloud {
            self.say(lang::links::not_downloaded().to_owned(), false);
            return None;
        }
        Some(saved)
    }

    /// Opens the box for a link's title, note, collection, tags and description, at one of
    /// them.
    pub(super) fn show_details(&mut self, on: &Path, at: usize) {
        let Some(saved) = self.a_page(on) else {
            return;
        };
        let Some(library) = self.library() else {
            return;
        };
        let had = saved.page.clone();
        let text = |text: &str, hint, rows, breaks| {
            let mut input = Input::default();
            input.insert(text);
            Holds::Text {
                input,
                hint,
                rows,
                breaks,
            }
        };
        let top = (PathBuf::from(&self.links), lang::links::unsorted());
        let into = Into::all(top, &library.collections);
        let folder = saved.folder().to_path_buf();
        let named = |into: &Into| Named {
            name: if into.above.is_empty() {
                into.name.clone()
            } else {
                format!("{} / {}", into.above, into.name)
            },
            tint: None,
        };
        let marked: Vec<String> = had.tags.iter().map(|name| format!("#{name}")).collect();
        let mut fields = vec![
            Field {
                name: lang::common::title(),
                holds: text(&had.title, "", 1, false),
            },
            Field {
                name: lang::links::your_note(),
                holds: text(&had.words, lang::links::why_you_kept_it(), 4, true),
            },
            Field {
                name: lang::links::collection(),
                holds: Holds::One {
                    all: into.iter().map(named).collect(),
                    at: into.iter().position(|into| into.rel == folder).unwrap_or(0),
                },
            },
            Field {
                name: lang::common::tags(),
                holds: text(&marked.join(" "), lang::common::add_a_tag(), 1, false),
            },
        ];
        if !had.is_video {
            let hint = lang::links::none_given_by_the_page();
            fields.push(Field {
                name: lang::common::description(),
                holds: text(&had.about, hint, 3, false),
            });
        }
        let quiet = |text: String| Above { text, warns: false };
        let mut above = vec![quiet(link::shown_address(&had.address))];
        if let Some(when) = saved.when() {
            let day = dates::long_date(when.date);
            above.push(quiet(lang::links::saved(day)));
        }
        above.extend(
            self.why_dead(&saved)
                .map(|text| Above { text, warns: true }),
        );
        self.form = Some(Form {
            title: lang::links::details().to_owned(),
            above,
            at: at.min(fields.len() - 1),
            fields,
            top: 0,
            about: About::Link {
                rel: saved.rel,
                had: Box::new(had),
                folder,
                collections: into.into_iter().map(|into| into.rel).collect(),
            },
        });
    }

    /// Keeps what was changed in the details.
    pub(super) fn change_link(
        &mut self,
        rel: PathBuf,
        changes: Vec<Change>,
        into: Option<PathBuf>,
    ) -> Option<Ask> {
        match (changes.is_empty(), into) {
            (false, into) => Some(Ask::ChangeLink { rel, changes, into }),
            (true, Some(folder)) => self.file(Wanted::Job(Job::Move {
                notes: vec![rel],
                folder,
            })),
            (true, None) => None,
        }
    }

    /// A link was changed, which may have given it another name, and `into` is the collection
    /// that it is still to go in.
    pub(super) fn link_changed(&mut self, from: &Path, to: PathBuf, into: Option<PathBuf>) {
        self.follow(from, &to);
        if let Some(folder) = into {
            let job = Job::Move {
                notes: vec![to],
                folder,
            };
            let ask = self.file(Wanted::Job(job));
            self.asks.extend(ask);
        }
    }

    // ----- The page --------------------------------------------------------------------------

    /// Goes to the text of a link's page, and asks the site for it if it is not here.
    pub(super) fn read_page(&mut self, on: &Path) -> Option<Ask> {
        let saved = self.a_page(on)?;
        if let Err(why) = article::may_be_read(&saved.page.address)
            && !link::can_be_read(&saved)
        {
            self.say_why(&why);
            return None;
        }
        if let Some(at) = self.hits.iter().position(|hit| hit.rel == on) {
            self.home();
            (self.hit, self.unchosen) = (at, false);
            self.aim();
        } else if self.shown.as_ref().is_none_or(|shown| shown.rel != on) {
            self.visit(on.to_path_buf(), None);
        }
        self.column = Column::Note;
        if saved.page.minutes.is_some() {
            self.go_to_page_text();
            return None;
        }
        self.fetch_text(on)
    }

    /// Has the first line of the page's text at the top of the view.
    fn go_to_page_text(&mut self) {
        let shown = self.shown.as_ref().map(|shown| shown.rel.clone());
        let at = shown.and_then(|rel| link::page_text_at(self.text_of(&rel)?));
        if let (Some(at), Some(shown)) = (at, &mut self.shown) {
            // The heading over it is what ends just before it.
            (shown.from, shown.at_top) = (Some(at.start.saturating_sub(1)), true);
        }
    }

    /// Asks a page for its text, again if it is here.
    pub(super) fn fetch_text(&mut self, on: &Path) -> Option<Ask> {
        let saved = self.a_page(on)?;
        let address = saved.page.address;
        if let Err(why) = article::may_be_read(&address) {
            self.say_why(&why);
            return None;
        }
        if self.text_asked.is_some() {
            return None;
        }
        self.text_asked = Some(saved.rel.clone());
        let host = page::host(&address).unwrap_or_default();
        self.say(lang::links::asking_for_its_text(host), false);
        Some(Ask::FetchText {
            rel: saved.rel,
            address,
        })
    }

    /// A page has given its text, or has none to give.
    pub fn text_came(&mut self, text: Result<String, Why>) -> Option<Ask> {
        // It is known by where the link is now, which may have been moved since.
        let rel = self.text_asked.take()?;
        let saved = self.saved(&rel)?.clone();
        match text {
            Ok(text) => {
                self.text_wanted = Some(rel.clone());
                Some(Ask::ChangeLink {
                    rel,
                    changes: vec![Change::Text(text)],
                    into: None,
                })
            }
            Err(_) if saved.page.minutes.is_some() => {
                let host = saved.page.host();
                self.say(lang::links::it_could_not_be_fetched_again(host), true);
                None
            }
            Err(why) => {
                self.say_why(&why);
                None
            }
        }
    }

    /// Goes to the text that was asked for, once it is in its file and that has been read.
    pub(super) fn show_text_that_came(&mut self) {
        let Some(wanted) = &self.text_wanted else {
            return;
        };
        let is_there = self
            .saved(wanted)
            .is_none_or(|saved| saved.page.minutes.is_some());
        let shown = self.shown.as_ref().map(|shown| &shown.rel);
        let is_read = shown == Some(wanted) && self.column == Column::Note;
        if is_there {
            self.text_wanted = None;
            if is_read {
                self.go_to_page_text();
            }
        }
    }

    fn say_why(&mut self, why: &Why) {
        let (title, about) = why.said();
        self.say(format!("{title}. {about}"), true);
    }

    /// Asks a page again what it is called, what it is about and for its picture.
    pub(super) fn fetch_again(&mut self, on: &Path) -> Option<Ask> {
        let saved = self.a_page(on)?;
        let address = saved.page.address;
        if clip::pasted(&address).is_none() {
            let said = lang::links::this_address_is_never_asked_for();
            self.say(said.to_owned(), false);
            return None;
        }
        let host = page::host(&address).unwrap_or_default();
        self.say(lang::links::asking(host), false);
        Some(Ask::FetchPage {
            rel: saved.rel,
            address,
        })
    }

    // ----- Dead links ------------------------------------------------------------------------

    /// Why a link is dead, and since what day it has been known to be.
    pub fn dead(&self, link: &SavedLink) -> Option<(Dead, Date)> {
        self.checks.dead(&link.page.address)
    }

    pub(super) fn why_dead(&self, link: &SavedLink) -> Option<String> {
        let (dead, day) = self.dead(link)?;
        let about = if link.page.minutes.is_some() {
            lang::links::its_text_is_saved_so_you()
        } else {
            ""
        };
        let day = dates::long_date(day);
        Some(lang::links::known_since(about, day, dead.why()))
    }

    pub fn dead_links(&self) -> usize {
        let links = self.library().map(|library| library.links.as_slice());
        self.checks.count(links.unwrap_or_default())
    }

    pub fn is_checking(&self) -> bool {
        self.checking.is_some()
    }

    /// What stands in the place of the count: how far a check is, or how the last one went.
    pub fn check_said(&self) -> Option<String> {
        match &self.checking {
            Some(checking) if checking.total == 1 => Some(lang::links::checking().to_owned()),
            Some(checking) => Some(lang::links::checking_of(
                checking.tally.done,
                checking.total,
            )),
            None => self.checked.clone(),
        }
    }

    /// Whether a link can be asked for now.
    pub(super) fn can_check(&self, link: &SavedLink) -> bool {
        !link.cloud && !self.is_checking() && reach::may_be_checked(&link.page.address)
    }

    pub(super) fn check_links(&mut self) -> Option<Ask> {
        if self.place.links().is_none() {
            self.go(Place::Links, Column::List);
        }
        let addresses = self
            .library()
            .map(|library| reach::addresses(&library.links));
        let addresses = addresses.unwrap_or_default();
        if addresses.is_empty() {
            let said = lang::links::there_is_no_link_to_check();
            self.say(said.to_owned(), false);
            return None;
        }
        self.begin_check(addresses)
    }

    pub(super) fn check_link(&mut self, on: &Path) -> Option<Ask> {
        let saved = self.saved(on).filter(|saved| self.can_check(saved))?;
        let address = saved.page.address.clone();
        self.begin_check(vec![address])
    }

    fn begin_check(&mut self, addresses: Vec<String>) -> Option<Ask> {
        if self.is_checking() {
            return None;
        }
        self.checked = None;
        self.checking = Some(Checking {
            tally: Tally::default(),
            total: addresses.len(),
        });
        Some(Ask::CheckLinks(addresses))
    }

    /// A site has said whether a page is there, or has not.
    pub fn answered_check(&mut self, address: String, answer: Answer) {
        if let Some(checking) = &mut self.checking {
            checking.tally.add(address, answer);
        }
    }

    /// The check has ended, or could not begin. What it found is to be kept.
    pub fn check_ended(&mut self, problem: Option<String>) -> Option<Ask> {
        let Checking { tally, total } = self.checking.take()?;
        if let Some(problem) = problem {
            self.say(lang::links::the_check_could_not_begin(problem), true);
            return None;
        }
        let mut checks = self.checks.clone();
        let links = self.library().map(|library| library.links.clone());
        let links = links.unwrap_or_default();
        checks.take(&tally, self.today, |address| {
            links.iter().any(|link| link.page.address == address)
        });
        let said = tally.how_it_went(total, checks.count(&links));
        self.say(said.clone(), false);
        self.checked = Some(said);
        self.checks_are(checks);
        // So that the row for them is there to be seen.
        if self.dead_links() > 0 {
            self.open.insert(Place::Links);
        }
        Some(Ask::KeepChecks(tally))
    }

    /// Which links are dead now, by a check here or in the app.
    pub fn checks_are(&mut self, checks: Checks) {
        if self.checks == checks {
            return;
        }
        self.checks = checks;
        self.leave_what_has_gone();
        self.search();
        if self.editor.is_none() {
            self.aim();
        }
    }
}

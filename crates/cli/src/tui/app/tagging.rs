//! Putting tags in notes and taking them off, and the sheet that renames a tag everywhere or
//! takes it out (the plan, section 3.13). What is offered, what would change and what is said
//! of it is `core::retagging`'s, for the app too.

use std::path::PathBuf;
use std::sync::Arc;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use russmd_core::retagging::{self, Ready, Sheet, Tagged};
use russmd_core::{lang, rank, tags};

use super::filing::Wanted;
use super::picking::{Choice, For, Offer, Picker};
use super::{App, Ask, Input, Place, saved};
use crate::notes::Job;

/// The sheet while it is open.
pub struct TagSheet {
    pub sheet: Sheet,
    /// The new name. There is none when the tag is to go.
    pub input: Option<Input>,
    /// The first of the lines that is in view, and how many there are and fit.
    pub top: usize,
    pub lines: (usize, usize),
    /// The notes with the tag are still to be read, or what changes in them worked out.
    reading: bool,
    working: bool,
}

impl TagSheet {
    pub fn typed(&self) -> Option<String> {
        self.input.as_ref().map(Input::text)
    }

    fn scroll(&mut self, by: isize) {
        let (all, fit) = self.lines;
        let last = all.saturating_sub(fit);
        self.top = self.top.saturating_add_signed(by).min(last);
    }

    /// Whether a click beside it loses nothing that was typed.
    pub(super) fn is_untouched(&self) -> bool {
        self.typed().is_none_or(|typed| {
            let typed = retagging::named(&typed);
            typed.is_empty() || typed == self.sheet.name
        })
    }
}

/// A tag in the box, with whether every note it is for has it.
pub(super) struct Known {
    name: String,
    notes: usize,
    on: bool,
    /// It is listed before anything is typed.
    first: bool,
}

impl App {
    // ----- The tags of a note ----------------------------------------------------------------

    /// Offers the tags for notes: those most used and those they have, ticked if all of them do, and any other as
    /// it is typed. A name that is no tag yet is offered too.
    pub(super) fn offer_tags(&mut self, on: Option<PathBuf>) {
        if let Some(link) = on.as_deref().filter(|rel| self.saved(rel).is_some()) {
            return self.show_details(link, saved::TAGS);
        }
        let Some(notes) = self.notes_at(on) else {
            return;
        };
        let Some(found) = &self.found else {
            return;
        };
        let (known, index) = (found.index.tags(), &found.index);
        let first = retagging::in_menu(known, index, &notes);
        let on = |key: &str| {
            let has = |note: &PathBuf| {
                index
                    .tags_of(note)
                    .iter()
                    .any(|name| tags::key(name) == key)
            };
            notes.iter().all(has)
        };
        let all = known
            .iter()
            .filter(|tag| tag.notes > 0)
            .map(|tag| Known {
                name: tag.name.clone(),
                notes: tag.notes,
                on: on(&tag.key),
                first: first.iter().any(|(listed, _)| listed.key == tag.key),
            })
            .collect();
        let title = lang::common::tags().to_owned();
        self.picker = Some(Picker::new(title, For::Tags { notes, all }, self.today));
    }

    // ----- The sheet -------------------------------------------------------------------------

    /// The tag that is on show, by its key.
    pub(super) fn shown_tag(&self) -> Option<String> {
        match &self.place {
            Place::Tag(key) => Some(key.clone()),
            _ => None,
        }
    }

    /// Opens the sheet for a tag, to give it another name or to take it out.
    pub(super) fn open_tag_sheet(&mut self, tag: &str, rename: bool) {
        let Some(found) = &self.found else {
            return;
        };
        let Some(sheet) = Sheet::new(found.index.tags(), &found.library, tag) else {
            return;
        };
        let has = retagging::with_tag(&found.library, &found.index, &sheet.key);
        let input = rename.then(|| {
            let mut input = Input::default();
            input.insert(&sheet.name);
            input
        });
        self.asks.push_back(Ask::ReadTagged {
            key: sheet.key.clone(),
            notes: has,
        });
        self.tag_sheet = Some(TagSheet {
            sheet,
            input,
            top: 0,
            lines: (0, 0),
            reading: true,
            working: false,
        });
    }

    pub(super) fn tagged(&mut self, key: &str, tagged: Arc<Vec<Tagged>>, unread: usize) {
        if let Some(open) = self.tag_sheet.as_mut().filter(|open| open.sheet.key == key) {
            (open.sheet.tagged, open.sheet.unread) = (tagged, unread);
            open.reading = false;
        }
    }

    pub(super) fn gone_through(&mut self, key: &str, ready: Ready) {
        if let Some(open) = self.tag_sheet.as_mut().filter(|open| open.sheet.key == key) {
            open.sheet.ready = Some(ready);
            open.working = false;
            open.scroll(0);
        }
    }

    /// Asks what the change that is typed would do, once what was typed before it has been
    /// worked out.
    pub(super) fn next_look_at_tags(&mut self) -> Option<Ask> {
        let open = self.tag_sheet.as_mut()?;
        let retag = open.sheet.asked(open.typed().as_deref()).ok();
        let known = open.sheet.ready.as_ref();
        if open.reading || open.working || known.is_some_and(|ready| ready.retag == retag) {
            return None;
        }
        open.working = true;
        Some(Ask::GoThrough {
            key: open.sheet.key.clone(),
            tagged: open.sheet.tagged.clone(),
            retag,
        })
    }

    pub(super) fn tag_sheet_key(&mut self, key: KeyEvent) -> Option<Ask> {
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        let open = self.tag_sheet.as_mut()?;
        let page = isize::try_from(open.lines.1).unwrap_or(1).max(1);
        match key.code {
            KeyCode::Esc => self.tag_sheet = None,
            KeyCode::Enter => return self.change_tag(),
            KeyCode::Down => open.scroll(1),
            KeyCode::Up => open.scroll(-1),
            KeyCode::PageDown => open.scroll(page),
            KeyCode::PageUp => open.scroll(-page),
            KeyCode::Char('n') if control => open.scroll(1),
            KeyCode::Char('p') if control => open.scroll(-1),
            code => match &mut open.input {
                Some(input) => {
                    input.key(key);
                }
                None if code == KeyCode::Char('j') => open.scroll(1),
                None if code == KeyCode::Char('k') => open.scroll(-1),
                None => {}
            },
        }
        None
    }

    pub(super) fn tag_sheet_paste(&mut self, text: &str) {
        let input = self.tag_sheet.as_mut().and_then(|open| open.input.as_mut());
        if let Some(input) = input {
            input.insert(&text.replace(['\n', '\r'], " "));
        }
    }

    pub(super) fn tag_sheet_wheel(&mut self, by: isize) {
        if let Some(open) = &mut self.tag_sheet {
            open.scroll(by);
        }
    }

    /// Does what the sheet says, as a job that can be taken back. While it is still being
    /// worked out, or what is typed is no name, the sheet stays.
    pub(super) fn change_tag(&mut self) -> Option<Ask> {
        let open = self.tag_sheet.as_ref()?;
        open.sheet.to_do(open.typed().as_deref())?;
        let ready = self.tag_sheet.take()?.sheet.ready?;
        self.file(Wanted::Job(Job::Retag {
            retag: ready.retag?,
            notes: ready.notes,
            edits: ready.edits,
        }))
    }

    /// A tag that was on show, or open in the sidebar, goes on so under the name it has been
    /// given, once no note has the old one.
    pub(super) fn follow_tag(&mut self) {
        let (Some(retag), Some(found)) = (self.retagged.take(), &self.found) else {
            return;
        };
        let now = |key: &str| retagging::follows(&retag, found.index.tags(), key);
        let moved = |place: &Place| match place {
            Place::Tag(key) => now(key).map(Place::Tag),
            _ => None,
        };
        let open: Vec<Place> = self.open.iter().filter_map(moved).collect();
        self.open.extend(open);
        if let Some(place) = moved(&self.place) {
            if let Place::Tag(key) = &place {
                let above = tags::with_parents(key).filter(|above| above != key);
                self.open
                    .extend(above.map(|above| Place::Tag(above.into())));
            }
            self.place = place;
        }
    }
}

/// What the box lists for what is typed.
pub(super) fn offers(all: &[Known], typed: &str) -> Vec<Offer> {
    let typed = retagging::named(typed);
    let offer = |known: &Known| {
        let choice = Choice::Tag {
            tag: known.name.clone(),
            on: !known.on,
        };
        let name = format!("#{}", known.name);
        Offer::new(name, &known.notes.to_string(), choice).ticked(known.on)
    };
    if typed.is_empty() {
        return all.iter().filter(|known| known.first).map(offer).collect();
    }
    let mut most_used: Vec<&Known> = all.iter().collect();
    most_used.sort_by_key(|known| std::cmp::Reverse(known.notes));
    let named = most_used.iter().map(|known| (*known, known.name.as_str()));
    let ranked = rank::rank(typed, named, all.len());
    let mut offers: Vec<Offer> = ranked.into_iter().map(|(known, _)| offer(known)).collect();
    let is_known = all
        .iter()
        .any(|known| tags::key(&known.name) == tags::key(typed));
    if tags::is_name(typed) && !is_known {
        let choice = Choice::Tag {
            tag: typed.to_owned(),
            on: true,
        };
        let offer = Offer::new(format!("#{typed}"), lang::terminal::new_tag(), choice);
        offers.push(offer.ticked(false));
    }
    offers
}

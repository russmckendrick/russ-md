//! Writing in a note, in its own column. The editor has the keyboard until it is closed, so
//! that nothing typed in a note is taken for a key of the page.

use russmd_core::lang;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::time::Instant;

use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Position;
use russmd_core::clip::{Clip, Link};
use russmd_core::template;

use super::{App, Ask, Column, Place};
use crate::notes::shown;
use crate::tui::editor::{self, Editor, State, Wish};

/// A note that has been asked for, and what was typed before it came.
pub struct Opening {
    rel: PathBuf,
    /// The line to begin at, from 0.
    line: Option<usize>,
    typed: Vec<Typed>,
}

/// What the page at an address in a note has said it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub rel: PathBuf,
    pub link: Link,
    pub clip: Clip,
}

enum Typed {
    Key(KeyEvent),
    Paste(String),
}

impl App {
    /// The note that is shown, if it is one that can be written in.
    pub(super) fn editable(&mut self) -> Option<PathBuf> {
        let rel = self.shown.as_ref()?.rel.clone();
        // Today's note is made if it has to be. No other day's is.
        if self.has(&rel) || rel == self.today_rel() {
            return Some(rel);
        }
        if self.binned(&rel).is_some() {
            self.say(lang::terminal::that_is_in_the_trash().to_owned(), false);
        }
        if self.saved(&rel).is_some() {
            self.say(
                lang::terminal::a_saved_page_is_changed_in().to_owned(),
                false,
            );
        }
        None
    }

    pub(super) fn write(&mut self) -> Option<Ask> {
        let rel = self.editable()?;
        self.opening = Some(Opening {
            line: self.reading_at(),
            rel: rel.clone(),
            typed: Vec::new(),
        });
        Some(Ask::Write(rel))
    }

    /// The line of the note that is being read, from 0: the one that was looked for while it
    /// is in view, or the first that is once the note has been scrolled.
    fn reading_at(&self) -> Option<usize> {
        let shown = self.shown.as_ref()?;
        let text = self.found.as_ref()?.index.text(&shown.rel)?;
        let kept = self.kept.as_ref().filter(|kept| kept.rel == shown.rel)?;
        let mut view = kept.lines.iter().skip(shown.scroll).take(self.note_height);
        let first = view.clone().next()?.at;
        let last = view.next_back()?.at;
        let sought = self
            .wanted()
            .filter(|wanted| wanted.rel == shown.rel)
            .and_then(|wanted| wanted.from)
            .filter(|from| (first..=last).contains(from));
        let at = sought.or((shown.scroll > 0).then_some(first))?;
        Some(editor::line_of(text, at))
    }

    /// The note has been read, to be written in.
    pub(super) fn opened(&mut self, rel: PathBuf, contents: String) {
        let Some(opening) = self.opening.take_if(|opening| opening.rel == rel) else {
            return;
        };
        if editor::too_long(&contents) {
            self.say(lang::terminal::that_note_is_too_long_to().to_owned(), true);
            return;
        }
        let template = template::is_template(&self.templates, &rel);
        let mut editor = Editor::new(rel, contents, opening.line);
        (editor.clock, editor.template) = (self.clock, template);
        if let Some(found) = &self.found {
            let notes = found.library.notes.iter();
            editor.beside = notes
                .filter(|note| note.rel.parent() == editor.rel.parent())
                .filter_map(|note| Some(note.rel.file_name()?.to_str()?.to_owned()))
                .collect();
        }
        // A day is written on from where it ends.
        if self.place == Place::Today && opening.line.is_none() {
            editor.go_to_end();
        }
        self.editor = Some(editor);
        self.column = Column::Note;
        self.said = None;
        for typed in opening.typed {
            match typed {
                Typed::Key(key) => self.editor_key(key),
                Typed::Paste(text) => self.editor_paste(&text),
            }
        }
    }

    /// Whether a key is for the editor, or for the note that is on its way to it.
    pub(super) fn writing_key(&mut self, key: KeyEvent) -> bool {
        if self.editor.is_some() {
            self.editor_key(key);
            return true;
        }
        let Some(opening) = &mut self.opening else {
            return false;
        };
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        if key.code == KeyCode::Esc || (control && key.code == KeyCode::Char('c')) {
            self.opening = None;
        } else {
            opening.typed.push(Typed::Key(key));
        }
        true
    }

    pub(super) fn writing_paste(&mut self, text: &str) -> bool {
        if self.editor.is_some() {
            self.editor_paste(text);
            return true;
        }
        let Some(opening) = &mut self.opening else {
            return false;
        };
        opening.typed.push(Typed::Paste(text.to_owned()));
        true
    }

    fn editor_paste(&mut self, text: &str) {
        let Some(editor) = &mut self.editor else {
            return;
        };
        if let Some(link) = editor.paste(text, Instant::now()) {
            let rel = editor.rel.clone();
            self.preview(rel, vec![link]);
        }
    }

    fn editor_key(&mut self, key: KeyEvent) {
        let Some(editor) = &mut self.editor else {
            return;
        };
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        let wish = editor.key(key, Instant::now());
        self.grant(wish, control);
    }

    /// Does what a key or a press in the editor asks for. `control` is whether `⌃` was down.
    fn grant(&mut self, wish: Option<Wish>, control: bool) {
        let Some(editor) = &mut self.editor else {
            return;
        };
        match wish {
            None => {}
            Some(Wish::Say(text)) => self.say(text.to_owned(), false),
            Some(Wish::ChooseNote) => self.offer_notes(),
            Some(Wish::Save) => editor.save_now(),
            // There has to be a way out of a note that cannot be saved. The foot says it.
            Some(Wish::Close) if control && editor.is_stuck() => {
                self.editor = None;
                self.say(lang::terminal::closed_without_saving().to_owned(), true);
            }
            Some(Wish::Close) => editor.close(),
            Some(Wish::Copy(text)) => self.copied = Some(text),
            Some(Wish::Ask(link)) => {
                let rel = editor.rel.clone();
                self.preview(rel, vec![link]);
            }
        }
    }

    /// The mouse, while a note is written in. A click beside the note does nothing, as with
    /// a line that is being typed.
    pub(super) fn writing_mouse(&mut self, event: &MouseEvent) -> bool {
        let Some(editor) = &mut self.editor else {
            return self.opening.is_some();
        };
        let at = Position::new(event.column, event.row);
        match event.kind {
            MouseEventKind::Down(MouseButton::Left) => match editor.press(at, Instant::now()) {
                ControlFlow::Break(wish) => self.grant(wish, false),
                ControlFlow::Continue(()) => editor.point(at, false),
            },
            MouseEventKind::Drag(_) => editor.point(at, true),
            MouseEventKind::ScrollUp if editor.turn_offers(at, -1) => {}
            MouseEventKind::ScrollDown if editor.turn_offers(at, 1) => {}
            MouseEventKind::ScrollUp => editor.scroll(-super::mouse::TURN),
            MouseEventKind::ScrollDown => editor.scroll(super::mouse::TURN),
            _ => {}
        }
        true
    }

    /// What of a note is to be written now, if anything. It is asked for all the time, since
    /// a note is saved by itself a moment after the last change. A note that was to be closed
    /// is, once it is saved and has been read as it is now.
    pub fn due(&mut self, now: Instant) -> Option<Ask> {
        if let Some(ask) = self.asks.pop_front().or_else(|| self.place_card()) {
            return Some(ask);
        }
        // Undo or a rename that was asked for while the last job was being done.
        if let Some(ask) = self.next_job() {
            return Some(ask);
        }
        if let Some(ask) = self.next_look_at_tags() {
            return Some(ask);
        }
        let editor = self.editor.as_mut()?;
        if let Some(save) = editor.due(now) {
            return Some(Ask::Save(save));
        }
        if editor.is_done() && !self.unread && !self.placing {
            self.close_editor();
        }
        None
    }

    /// What is still to be written when the program ends.
    pub fn last(&mut self) -> Vec<Ask> {
        let editor = self.editor.as_mut().and_then(Editor::last);
        let cards = self.cards.drain(..).map(Ask::PutCard);
        editor.map(Ask::Save).into_iter().chain(cards).collect()
    }

    // ----- Cards -----------------------------------------------------------------------------

    /// Has the pages at some addresses in a note asked what they are, as the app does.
    pub(super) fn preview(&mut self, rel: PathBuf, links: Vec<Link>) {
        if !links.is_empty() {
            self.asking += links.len();
            self.asks.push_back(Ask::Preview { rel, links });
        }
    }

    /// A page has answered, or will not. Its address then stays as it is, and nothing is said:
    /// it is what was written.
    pub fn answered(&mut self, rel: PathBuf, link: Link, clip: Option<Clip>) {
        self.asking = self.asking.saturating_sub(1);
        self.cards.extend(clip.map(|clip| Card { rel, link, clip }));
    }

    /// Takes the next card to where it goes: through the editor if its note is written in, so
    /// that it can be undone, and otherwise straight into the file.
    fn place_card(&mut self) -> Option<Ask> {
        let card = self.cards.front()?;
        let coming = |opening: &Opening| opening.rel == card.rel;
        if self.placing || self.opening.as_ref().is_some_and(coming) {
            return None;
        }
        let Some(editor) = self.editor.as_mut().filter(|editor| editor.rel == card.rel) else {
            return self.cards.pop_front().map(Ask::PutCard);
        };
        // What is selected would not be any more.
        if editor.is_selecting() {
            return None;
        }
        let has_place = editor.has_place(&card.link.address);
        let card = self.cards.pop_front().filter(|_| has_place)?;
        self.placing = true;
        Some(Ask::MakeCard(card))
    }

    pub(super) fn card_made(&mut self, address: &str, card: &str) {
        self.placing = false;
        if let Some(editor) = &mut self.editor {
            editor.put_card(address, card, Instant::now());
        }
    }

    /// Back to reading, where the caret was.
    fn close_editor(&mut self) {
        let Some(editor) = self.editor.take() else {
            return;
        };
        let from = Some(editor.place());
        if let Some(shown) = &mut self.shown
            && shown.rel == editor.rel
        {
            shown.from = from;
            shown.chosen = None;
        } else if self.is_there(&editor.rel) {
            // The list has gone on to another, as when a search no longer finds this one.
            self.visit(editor.rel, from);
        }
    }

    /// The note has been written, at `rel`. That is beside where it was if something else had
    /// changed it.
    pub(super) fn stored(&mut self, rel: PathBuf) {
        self.unread = true;
        let Some(editor) = &mut self.editor else {
            return;
        };
        if editor.rel != rel {
            let text = lang::terminal::that_note_was_changed_elsewhere_and(shown(&rel));
            editor.saved(rel);
            self.say(text, true);
            return;
        }
        editor.saved(rel);
    }

    pub(super) fn not_stored(&mut self, problem: &str) {
        if let Some(editor) = &mut self.editor {
            editor.not_saved();
        }
        self.say(lang::terminal::that_note_was_not_saved(problem), true);
    }

    /// The folder has been read again while a note is written in.
    pub(super) fn read_while_writing(&mut self) {
        self.unread = false;
        let (Some(editor), Some(found)) = (&mut self.editor, &self.found) else {
            return;
        };
        match found.index.text(&editor.rel) {
            Some(text) => editor.read_again(text),
            // Gone, or moved. Unsaved text is still written, where it was.
            None if editor.state() == State::Saved
                && !editor.is_saving()
                && found.library.note_at(&editor.rel).is_none() =>
            {
                self.editor = None;
                self.say(
                    lang::terminal::that_note_is_no_longer_there().to_owned(),
                    true,
                );
            }
            None => {}
        }
    }
}

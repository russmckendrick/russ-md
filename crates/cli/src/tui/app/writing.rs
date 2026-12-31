//! Writing in a note, in its own column. The editor has the keyboard until it is closed, so
//! that nothing typed in a note is taken for a key of the page.

use russmd_core::lang;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::time::Instant;

use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::{Position, Rect};
use russmd_core::clip::{Clip, Link};
use russmd_core::pasted::{Pasted, Saved};
use russmd_core::{fetch, note, template, vault};

use super::filing::Wanted;
use super::{App, Ask, Column, Place};
use crate::notes::{Job, file_typed, shown};
use crate::tui::editor::{self, Adding, Editor, Make, State, Wish};

/// A note that has been asked for, and what was typed before it came.
pub struct Opening {
    rel: PathBuf,
    /// The line to begin at, from 0.
    line: Option<usize>,
    typed: Vec<Typed>,
    /// The diagram on that line is to be over it, which has this source.
    diagram: Option<String>,
}

impl Opening {
    pub(super) fn of_diagram(rel: PathBuf, line: usize, source: &str) -> Opening {
        Opening {
            rel,
            line: Some(line),
            typed: Vec::new(),
            diagram: Some(source.to_owned()),
        }
    }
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
        // The note of the day that is shown is made if it has to be, and a ready-made template
        // has a file once something in it is changed.
        let is_empty_day = self
            .empty_day
            .is_some_and(|day| rel == self.rel_of_day(day));
        let is_ready = self.ready_made(&rel).is_some();
        if self.has(&rel) || rel == self.today_rel() || is_empty_day || is_ready {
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
        self.let_go_of_info();
        self.leave_comparison();
        self.let_go_of_info();
        self.opening = Some(Opening {
            line: self.line_read(),
            rel: rel.clone(),
            typed: Vec::new(),
            diagram: None,
        });
        Some(Ask::Write(rel))
    }

    /// The line of the note that is being read, from 0: the one that was looked for while it
    /// is in view, or the first that is once the note has been scrolled.
    fn line_read(&self) -> Option<usize> {
        let text = self.text_of(&self.shown.as_ref()?.rel)?;
        Some(editor::line_of(text, self.reading_at()?))
    }

    /// Where in the note the first and the last line that are in view begin.
    pub(super) fn reading_view(&self) -> Option<(usize, usize)> {
        let shown = self.shown.as_ref()?;
        let kept = self.kept.as_ref().filter(|kept| kept.rel == shown.rel)?;
        let mut view = kept.lines.iter().skip(shown.scroll).take(self.note_height);
        let first = view.clone().next()?.at;
        Some((first, view.next_back()?.at))
    }

    /// The same as a place in the note.
    pub(super) fn reading_at(&self) -> Option<usize> {
        let shown = self.shown.as_ref()?;
        let (first, last) = self.reading_view()?;
        let sought = self
            .wanted()
            .filter(|wanted| wanted.rel == shown.rel)
            .and_then(|wanted| wanted.from)
            .filter(|from| (first..=last).contains(from));
        sought.or((shown.scroll > 0).then_some(first))
    }

    /// The note has been read, to be written in.
    pub(super) fn opened(&mut self, rel: PathBuf, contents: String) {
        let Some(opening) = self.opening.take_if(|opening| opening.rel == rel) else {
            return;
        };
        if editor::too_long(&contents) {
            if let Some(source) = &opening.diagram {
                self.look_at_diagram(rel, source);
            }
            self.say(lang::terminal::that_note_is_too_long_to().to_owned(), true);
            return;
        }
        let template = self.file.is_none() && template::is_template(&self.templates, &rel);
        let mut editor = Editor::new(rel, contents, opening.line);
        (editor.clock, editor.template) = (self.clock, template);
        editor.columns = self.settings.board_columns();
        if let Some(found) = &self.found {
            editor.index = found.index.clone();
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
        if let Some(source) = opening.diagram {
            let line = opening.line.unwrap_or_default();
            if !self.put_diagram_over(line) {
                // It is not in the text of this note, or not where it can be changed.
                if let Some(editor) = self.editor.take() {
                    self.look_at_diagram(editor.rel, &source);
                }
            }
            for typed in opening.typed {
                if let Typed::Key(key) = typed {
                    let ask = self.key(key);
                    self.asks.extend(ask);
                }
            }
            return;
        }
        for typed in opening.typed {
            match typed {
                Typed::Key(key) => self.editor_key(key),
                Typed::Paste(text) => self.editor_paste(&text),
            }
        }
        // It may have been opened for something in it to be replaced.
        self.find_again();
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
        let replaces = self.settings.text_replacements;
        editor.replaces = replaces.then_some(self.replacements);
        let wish = editor.key(key, Instant::now());
        self.grant(wish, control);
    }

    /// Asks for an image or a file to be put in the notes folder. The line that it was typed
    /// in stays until it is there.
    fn add(&mut self, adding: Adding) -> Option<Ask> {
        // A file in somebody else's folder is not given one for its images.
        if self.file.is_some() {
            let title = lang::opening::images_and_files_are_not_added();
            let why = lang::opening::this_file_is_outside_your_notes();
            self.say(format!("{title}. {why}"), true);
            return None;
        }
        let rel = self.editor.as_ref()?.rel.clone();
        let ask = match adding {
            Adding::File(typed) => {
                let home = std::env::home_dir();
                let file = file_typed(&typed, home.as_deref());
                Ask::AddFile { rel, file }
            }
            Adding::Address(typed) => match fetch::address(&typed) {
                Ok(address) => Ask::FetchImage { rel, address },
                Err(problem) => {
                    self.say(problem.to_string(), true);
                    return None;
                }
            },
        };
        self.editor.as_mut()?.wait_for_it(true);
        Some(ask)
    }

    /// The image or the file is in the notes folder.
    pub(super) fn image_added(&mut self, rel: &Path, markdown: &str) {
        match self.editor.as_mut().filter(|editor| editor.rel == rel) {
            Some(editor) => editor.put_image(markdown, Instant::now()),
            None => self.say(lang::editing::the_file_was_saved_but_not().to_owned(), true),
        }
    }

    pub(super) fn no_image(&mut self, problem: String) {
        if let Some(editor) = &mut self.editor {
            editor.wait_for_it(false);
        }
        self.say(problem, true);
    }

    // ----- With its formatting ---------------------------------------------------------------

    pub(super) fn copy_formatted(&mut self, words: String, html: Option<String>) {
        self.copied = Some(words);
        self.copied_html = html;
        self.say(lang::common::copied().to_owned(), false);
    }

    /// What was copied has been read. It goes in with its formatting, or as `⌘V` pastes it
    /// where only words can go and when it had none.
    pub(super) fn formatted(
        &mut self,
        rel: &Path,
        pasted: Option<Box<Pasted>>,
        words: Option<String>,
    ) {
        let Some(editor) = self.editor.as_mut().filter(|editor| editor.rel == rel) else {
            return;
        };
        let near = editor.selection().start;
        let pasted = pasted.filter(|pasted| editor.put_formatted(pasted, Instant::now()));
        let Some(pasted) = pasted else {
            return match words {
                Some(words) => self.editor_paste(&words),
                None => self.say(lang::terminal::nothing_has_been_copied().to_owned(), true),
            };
        };
        // Beside a file that is not a note there is no place for them: they stay on the web.
        if self.file.is_none() && !pasted.pictures.is_empty() {
            self.asks.push_back(Ask::FetchPictures {
                rel: rel.to_path_buf(),
                near,
                pictures: pasted.pictures,
            });
        }
    }

    /// The pictures of a paste have arrived: their addresses go in the text, so that it can be
    /// undone, or straight into the file if it is not written in any more.
    pub(super) fn pictures_saved(&mut self, rel: PathBuf, near: usize, saved: Saved, lost: usize) {
        if lost > 0 {
            let what = lang::editing::pictures_were_not_saved(lost);
            let why = lang::editing::the_website_did_not_send_them(lost);
            self.say(format!("{what}. {why}"), true);
        }
        if saved.is_empty() {
            return;
        }
        match self.editor.as_mut().filter(|editor| editor.rel == rel) {
            Some(editor) => {
                editor.put_pictures(near, &saved, Instant::now());
            }
            None => self.asks.push_back(Ask::PutPictures { rel, near, saved }),
        }
    }

    /// Does a command in the text of the note that is written in.
    pub(super) fn make(&mut self, make: &Make) -> Option<Ask> {
        let wish = self.editor.as_mut()?.carry_out(make, Instant::now());
        self.grant(wish, false);
        self.wished.take()
    }

    /// Does what a key or a press in the editor asks for. `control` is whether `⌃` was down.
    fn grant(&mut self, wish: Option<Wish>, control: bool) {
        if self.file.is_some() && matches!(wish, Some(Wish::Save | Wish::Close)) {
            let is_stuck = self.editor.as_ref().is_some_and(Editor::is_stuck);
            // What is typed is kept in the app's own folder then.
            if control && matches!(wish, Some(Wish::Close)) && (is_stuck || self.has_clash()) {
                self.wished = Some(Ask::LeaveFile(None));
                return;
            }
            if self.has_clash() {
                return self.ask_what_to_keep();
            }
        }
        let Some(editor) = &mut self.editor else {
            return;
        };
        match wish {
            None => {}
            Some(Wish::ChooseNote) => self.offer_notes(),
            Some(Wish::Menu) => self.open_text_menu(None),
            Some(Wish::Add(adding)) => self.wished = self.add(adding),
            Some(Wish::Save) => editor.save_now(),
            // There has to be a way out of a note that cannot be saved. The foot says it.
            Some(Wish::Close) if control && editor.is_stuck() => {
                self.editor = None;
                self.say(lang::terminal::closed_without_saving().to_owned(), true);
            }
            Some(Wish::Close) => {
                // From the source of a diagram it is back to the drawing first.
                if control || !self.leave_source() {
                    self.close_what_is_written();
                }
            }
            Some(Wish::Copy(text)) => self.copied = Some(text),
            Some(Wish::CopyFormatted(text, html)) => self.copy_formatted(text, Some(html)),
            Some(Wish::PasteFormatted) => {
                self.wished = Some(Ask::PasteFormatted {
                    rel: editor.rel.clone(),
                    is_note: self.file.is_none(),
                });
            }
            Some(Wish::Ask(link)) => {
                let rel = editor.rel.clone();
                self.preview(rel, vec![link]);
            }
        }
    }

    pub(super) fn close_what_is_written(&mut self) {
        if let Some(editor) = &mut self.editor {
            editor.close();
        }
    }

    /// A key that is for the text under a diagram: undo, redo and saving.
    pub(super) fn key_for_text(&mut self, key: KeyEvent) -> Option<Ask> {
        self.editor_key(key);
        self.wished.take()
    }

    /// The mouse, while a note is written in. A click beside the note does nothing, as with
    /// a line that is being typed.
    pub(super) fn writing_mouse(&mut self, event: &MouseEvent) -> bool {
        let Some(editor) = &mut self.editor else {
            return self.opening.is_some();
        };
        let at = Position::new(event.column, event.row);
        match event.kind {
            MouseEventKind::Down(MouseButton::Right) => {
                // What is selected stays so, for the menu to be about.
                let is_selecting = editor.is_selecting();
                if !is_selecting {
                    editor.point(at, false);
                }
                self.open_text_menu(Some(Rect::new(at.x, at.y, 1, 1)));
            }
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
        if let Some(ask) = self.check_spelling() {
            return Some(ask);
        }
        if let Some(ask) = self.asks.pop_front().or_else(|| self.place_card()) {
            return Some(ask);
        }
        // Undo or a rename that was asked for while the last job was being done.
        if let Some(ask) = self.next_job() {
            return Some(ask);
        }
        if let Some(ask) = self
            .next_look_at_tags()
            .or_else(|| self.next_look_at_past())
            .or_else(|| self.map_to_make())
        {
            return Some(ask);
        }
        if self.has_clash() {
            return None;
        }
        let editor = self.editor.as_mut()?;
        if let Some(save) = editor.due(now) {
            return Some(Ask::Save(save));
        }
        if editor.is_done() && !self.unread && !self.placing {
            self.close_editor();
            // What waited for it is done now.
            return self.asks.pop_front().or_else(|| self.next_job());
        }
        None
    }

    /// What is still to be written when the program ends.
    pub fn last(&mut self) -> Vec<Ask> {
        if self.file.is_some() {
            return self.last_of_file().into_iter().collect();
        }
        let editor = self.editor.as_mut().and_then(Editor::last);
        let named = self.editor.as_ref().and_then(|editor| {
            let (was, now) = editor.titles();
            self.title_to_follow(&editor.rel, was, now)
        });
        let cards = self.cards.drain(..).map(Ask::PutCard);
        let editor = editor.map(Ask::Save).into_iter().chain(cards);
        editor.chain(named.map(Ask::File)).collect()
    }

    /// Names a note's file for its title, once that has been changed. A daily note is named
    /// by its date, a template by its file, and a conflict copy by the note it is of.
    pub(super) fn title_to_follow(
        &self,
        note: &Path,
        was: Option<&str>,
        now: Option<String>,
    ) -> Option<Job> {
        if self.file.is_some() {
            return None;
        }
        let title = now.filter(|now| was != Some(now) && note::file_stem(now).is_some())?;
        let is_copy = vault::conflict_original(note).is_some();
        let follows = self.has(note) && !is_copy && vault::follows_title(self.kinds(), note);
        follows.then(|| Job::FollowTitle {
            note: note.to_path_buf(),
            title,
        })
    }

    // ----- Cards -----------------------------------------------------------------------------

    /// Has the pages at some addresses in a note asked what they are, as the app does.
    pub(super) fn preview(&mut self, rel: PathBuf, links: Vec<Link>) {
        // The picture of a card has no place beside a file that is not a note.
        if !links.is_empty() && self.file.is_none() {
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
        let (was, now) = editor.titles();
        let job = self.title_to_follow(&editor.rel, was, now);
        if let Some(shown) = &mut self.shown
            && shown.rel == editor.rel
        {
            shown.from = from;
            shown.chosen = None;
        } else if self.is_there(&editor.rel) {
            // The list has gone on to another, as when a search no longer finds this one.
            self.visit(editor.rel, from);
        }
        let ask = job.and_then(|job| self.file(Wanted::Job(job)));
        self.asks.extend(ask);
        // It was closed to go to another.
        if let Some((rel, from)) = self.going.take() {
            self.visit(rel, from);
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
        self.going = None;
        self.say(lang::terminal::that_note_was_not_saved(problem), true);
    }

    /// The folder has been read again while a note is written in.
    pub(super) fn read_while_writing(&mut self) {
        self.unread = false;
        let (Some(editor), Some(found)) = (&mut self.editor, &self.found) else {
            return;
        };
        editor.index = found.index.clone();
        match found.index.text(&editor.rel) {
            Some(text) => editor.read_again(text),
            // A ready-made template that has not been changed yet has no file.
            None if self
                .settings
                .ready_made_at(&self.root, &editor.rel)
                .is_some() => {}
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

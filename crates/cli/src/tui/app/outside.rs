//! A markdown file from outside the notes folder (the plan, section 3.35): the page that has
//! it, what is asked when something else has changed it, and the way there and back.
//!
//! It has an [`App`] of its own over the one with the notes, as it has a window of its own in
//! the app. That one is of the file alone, so what is for the notes is not done there.

use std::path::{Path, PathBuf};
use std::time::Instant;

use russmd_core::exporting::Kind;
use russmd_core::outside::{Clash, Opened, Saved};
use russmd_core::recent;
use russmd_core::vault::Brought;
use russmd_core::{lang, tags};

use super::commands::Command;
use super::picking::{Choice, For, Offer, Picker};
use super::{App, Ask, Column, Input, Place, To};
use crate::notes::{Found, Led, files_typed};
use crate::tui::editor::{Editor, State};

/// The file that the page is of.
pub struct File {
    /// Its full path, and its path in the folder that its links are looked for in.
    pub path: PathBuf,
    rel: PathBuf,
    /// The notes folder, under which it is kept what is folded in the file.
    pub(super) notes: PathBuf,
    /// What the user has been asked, and has not answered. Nothing is saved until then.
    clash: Option<Clash>,
}

impl File {
    pub fn name(&self) -> String {
        let name = self.path.file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    }

    pub fn folder(&self) -> String {
        recent::folder_shown(&self.path, &std::env::home_dir().unwrap_or_default())
    }
}

/// What is to be done with the notes once the page of a file has been left.
#[derive(Clone, Debug, PartialEq)]
pub enum Errand {
    /// Show this note.
    Note(PathBuf),
    /// Copy this file into the Inbox.
    BringIn(PathBuf),
    /// Go where a link in the file leads: a tag, or a note by its name.
    Tag(String),
    Wiki(String),
}

impl Command {
    /// Whether it can be done to a file that is not a note.
    pub(super) fn is_for_a_file(&self) -> bool {
        use Command as Do;
        matches!(
            self,
            Do::Edit
                | Do::EditElsewhere
                | Do::Open
                | Do::Find
                | Do::Replace
                | Do::Fold(_)
                | Do::FoldAll(_)
                | Do::Export(_)
                | Do::ShowSaved
                | Do::ShowInFinder
                | Do::Text(_)
                | Do::TableMenu
                | Do::Diagram(_)
                | Do::TextCommands
                | Do::Learn(_)
                | Do::Ignore(_)
                | Do::HighlightColours
                | Do::Set(_)
                | Do::Pictures
                | Do::Mouse
                | Do::Menu
                | Do::Commands
                | Do::Help
                | Do::Nothing
                | Do::Quit
                | Do::OpenPath
                | Do::OpenFile(_)
                | Do::OpenRecent
                | Do::ClearRecent
                | Do::AddFileToInbox
                | Do::KeepMyText
                | Do::UseFileText
                | Do::CloseFile
        )
    }
}

impl App {
    // ----- The way there ---------------------------------------------------------------------

    /// Asks for the path of a file.
    pub(super) fn ask_for_file(&mut self) {
        self.typing = Some((To::Path, Input::default()));
    }

    /// The file at the path that was typed.
    pub(super) fn file_at(typed: &str) -> Option<Ask> {
        let home = std::env::home_dir();
        let mut paths = files_typed(typed, home.as_deref());
        (!paths.is_empty()).then(|| Ask::OpenFile(paths.swap_remove(0)))
    }

    /// Opens a markdown file that has been dropped on the terminal, which types its path.
    pub(super) fn dropped(&mut self, text: &str) {
        let path = files_typed(text, None).into_iter().next();
        let is_there = |path: &PathBuf| path.is_absolute() && path.is_file();
        if let Some(path) = path.filter(is_there) {
            self.asks.push_back(Ask::OpenFile(path));
        }
    }

    /// Lists the files that have been opened, here and in the app.
    pub(super) fn offer_recent(&mut self) {
        let home = std::env::home_dir().unwrap_or_default();
        let files = recent::labelled(&self.recent, &home).into_iter();
        let item = |name: String, command| Offer::new(name, "", Choice::Do(command));
        let mut all: Vec<Offer> = files
            .map(|(name, path)| item(name, Command::OpenFile(path)))
            .collect();
        all.push(Offer::rule());
        let clear = lang::common::clear_menu().to_owned();
        all.push(item(clear, Command::ClearRecent));
        let title = lang::menus::open_recent().to_owned();
        self.picker = Some(Picker::new(title, For::Menu { all, on: None }, self.today));
    }

    /// What a path led to. A file is opened over this page, which is the loop's to do.
    pub(super) fn led(&mut self, led: Led) {
        match led {
            Led::Note(rel) if self.file.is_some() => {
                self.asks.push_back(Ask::LeaveFile(Some(Errand::Note(rel))));
            }
            Led::Note(rel) => self.visit(rel, None),
            Led::File { recent, .. } => self.recent_are(recent),
            Led::Nowhere { problem, recent } => {
                self.recent_are(recent);
                self.say(problem, true);
            }
        }
    }

    /// The files that have been opened now, if they are known.
    pub fn recent_are(&mut self, recent: Option<Vec<PathBuf>>) {
        if let Some(recent) = recent {
            self.recent = recent;
        }
    }

    /// Whether another page may be opened over this one. What is typed is saved first, and
    /// what has been asked about it is answered first.
    pub fn may_leave(&mut self) -> Option<Vec<Ask>> {
        if self.has_clash() {
            self.ask_what_to_keep();
            return None;
        }
        let save = self.editor.as_mut().and_then(Editor::last);
        Some(save.into_iter().map(Ask::Save).collect())
    }

    /// Takes over from another page how the terminal is used, and what is there to be read.
    pub fn as_in(&mut self, other: &App) {
        self.mouse_on = other.mouse_on;
        self.show_pictures = other.show_pictures;
        self.recent.clone_from(&other.recent);
    }

    /// Has the page be of the file at `rel`, from what it holds. `notes` is the notes folder.
    pub fn show_file(&mut self, rel: PathBuf, notes: PathBuf, opened: Opened) {
        self.place = Place::All;
        self.column = Column::Note;
        let clash = opened.kept.is_some();
        let clash = clash.then(|| Clash::Unsaved(opened.contents.clone()));
        if let Some(kept) = opened.kept {
            let mut editor = Editor::new(rel.clone(), opened.contents, None);
            editor.clock = self.clock;
            editor.columns = self.settings.board_columns();
            editor.hold(&kept);
            self.editor = Some(editor);
        }
        self.file = Some(File {
            path: self.root.join(&rel),
            rel,
            notes,
            clash,
        });
        if !opened.writable {
            let title = lang::opening::this_file_is_read_only();
            let why = lang::opening::changes_made_here_cannot_be_saved();
            self.say(format!("{title}. {why}"), true);
        }
        self.ask_what_to_keep();
    }

    // ----- Reading and saving ----------------------------------------------------------------

    /// The file has been read again, or has gone.
    pub(super) fn file_read(&mut self, found: Box<Found>) {
        self.unread = false;
        let Some(file) = &self.file else {
            return;
        };
        let (rel, clash) = (file.rel.clone(), file.clash.clone());
        let Some(text) = found.index.text(&rel).map(str::to_owned) else {
            // What it said stays, to be saved again.
            if clash != Some(Clash::Gone) {
                self.clash_is(Clash::Gone);
            }
            return;
        };
        self.found = Some(found);
        self.scan += 1;
        self.aim();
        let is_known = self
            .editor
            .as_ref()
            .is_none_or(|editor| editor.on_disk() == text);
        match clash {
            // It is back, or it is as it was before whatever changed it.
            Some(Clash::Gone) => self.stop_asking(),
            Some(Clash::Changed(_)) if is_known => self.stop_asking(),
            Some(Clash::Unsaved(theirs)) if theirs == text => return,
            _ => {}
        }
        let Some(editor) = &mut self.editor else {
            return;
        };
        if let Some(found) = &self.found {
            editor.index = found.index.clone();
        }
        if is_known || editor.is_saving() {
            return;
        }
        if editor.contents() == text {
            // Changed to exactly what is here.
            editor.is_in_file(&text);
            self.stop_asking();
        } else if editor.state() == State::Saved {
            editor.read_again(&text);
        } else {
            self.clash_is(Clash::Changed(text));
        }
    }

    /// What became of a save.
    pub(super) fn file_saved(&mut self, saved: Result<Saved, String>) {
        let clash = match saved {
            Ok(Saved::Written) => {
                self.unread = true;
                if let Some(file) = &self.file
                    && let Some(editor) = &mut self.editor
                {
                    editor.saved(file.rel.clone());
                }
                return;
            }
            Ok(Saved::Changed { on_disk }) => Clash::Changed(on_disk),
            Ok(Saved::Gone) => Clash::Gone,
            Err(problem) => return self.not_stored(&problem),
        };
        if let Some(editor) = &mut self.editor {
            editor.not_saved();
        }
        self.clash_is(clash);
    }

    /// Whether what is typed waits for the user to say what to keep.
    pub(super) fn has_clash(&self) -> bool {
        self.file.as_ref().is_some_and(|file| file.clash.is_some())
    }

    fn clash_is(&mut self, clash: Clash) {
        if let Some(file) = &mut self.file {
            file.clash = Some(clash);
        }
        self.ask_what_to_keep();
    }

    /// Puts the question over the page. With `esc` it is put off: nothing is written, and it is
    /// asked again when the file is to be saved or left.
    pub(super) fn ask_what_to_keep(&mut self) {
        let Some(clash) = self.file.as_ref().and_then(|file| file.clash.as_ref()) else {
            return;
        };
        let item = |name: &str, command| Offer::new(name.to_owned(), "", Choice::Do(command));
        let all = vec![
            item(clash.keep(), Command::KeepMyText),
            match clash.theirs() {
                Some(_) => item(lang::opening::use_the_files(), Command::UseFileText),
                None => item(lang::terminal::close_the_file(), Command::CloseFile),
            },
        ];
        let detail = match clash {
            Clash::Gone => lang::terminal::save_it_again_or_close(),
            _ => clash.about(),
        };
        let title = clash.title().to_owned();
        let mut picker = Picker::new(title, For::Menu { all, on: None }, self.today);
        detail.clone_into(&mut picker.detail);
        self.picker = Some(picker);
    }

    /// There is nothing to ask any more.
    fn stop_asking(&mut self) {
        let clash = self.file.as_mut().and_then(|file| file.clash.take());
        let title = clash.as_ref().map(Clash::title);
        if self.picker.as_ref().map(|picker| picker.title.as_str()) == title {
            self.picker = None;
        }
    }

    /// Keep Mine, and Save It Again: what is here goes into the file.
    pub(super) fn keep_my_text(&mut self) -> Option<Ask> {
        let file = self.file.as_mut()?;
        let clash = file.clash.take()?;
        let rel = file.rel.clone();
        match (clash.theirs(), &mut self.editor) {
            // What it holds now is what the save expects to replace.
            (Some(theirs), Some(editor)) => {
                editor.expects(theirs);
                None
            }
            (None, Some(editor)) => Some(Ask::MakeFileAgain(editor.save_whole())),
            (None, None) => {
                let text = self.text_of(&rel)?.to_owned();
                Some(Ask::MakeFileAgain(text))
            }
            (Some(_), None) => None,
        }
    }

    /// Use the File’s: what the file holds is taken, as an edit that `⌃Z` takes back.
    pub(super) fn use_file_text(&mut self) -> Option<Ask> {
        let clash = self.file.as_mut()?.clash.take()?;
        let theirs = clash.theirs()?;
        self.editor.as_mut()?.take_from_file(theirs, Instant::now());
        Some(Ask::ForgetUnsaved)
    }

    // ----- What can be done with it ----------------------------------------------------------

    /// Leaves the file, and has a copy of it put in the Inbox and shown.
    pub(super) fn add_file_to_inbox(&mut self) -> Option<Ask> {
        // The copy is of the file, which is not what is here until the question is answered.
        if self.has_clash() {
            self.ask_what_to_keep();
            return None;
        }
        let path = self.file.as_ref()?.path.clone();
        Some(Ask::LeaveFile(Some(Errand::BringIn(path))))
    }

    /// The menu of the file.
    pub(super) fn outside_menu() -> Vec<Offer> {
        use Command as Do;
        let item = |name: &str, key, command| Offer::new(name.to_owned(), key, Choice::Do(command));
        vec![
            item(lang::opening::add_to_inbox(), "", Do::AddFileToInbox),
            Offer::rule(),
            item(Kind::Html.label(), "", Do::Export(Kind::Html)),
            item(Kind::Pdf.label(), "", Do::Export(Kind::Pdf)),
            item(Kind::Word.label(), "", Do::Export(Kind::Word)),
            item(lang::common::show_in_finder(), "", Do::ShowInFinder),
            Offer::rule(),
            item(lang::terminal::close_the_file(), "esc", Do::CloseFile),
        ]
    }

    /// Follows a link in the file to another one.
    pub(super) fn follow_to_file(&mut self, rel: &Path) -> Option<Ask> {
        let path = self.root.join(rel);
        if !path.is_file() {
            let what = lang::opening::could_not_be_found(rel.display());
            self.say(what, true);
            return None;
        }
        Some(Ask::OpenFile(path))
    }

    // ----- Back with the notes ---------------------------------------------------------------

    /// Does what a file was left for.
    pub fn run_errand(&mut self, errand: Errand) -> Option<Ask> {
        match errand {
            Errand::Note(rel) => self.visit(rel, None),
            Errand::BringIn(path) => return Some(Ask::BringIn(path)),
            Errand::Tag(tag) => self.go(Place::Tag(tags::key(&tag)), Column::List),
            Errand::Wiki(inner) => self.find_note_called(&inner),
        }
        None
    }

    /// The file is a note now.
    pub(super) fn brought(&mut self, brought: Brought) {
        self.go(Place::inbox(), Column::Note);
        self.was_made(brought.rel);
        if !brought.left.is_empty() {
            let title = lang::folders::some_files_were_not_copied();
            let names = lang::folders::still_where_they_were(brought.left.join(", "));
            self.say(format!("{title}. {names}"), false);
        }
    }

    /// What is typed in a file that is still to be saved as its page is left.
    pub(super) fn last_of_file(&mut self) -> Option<Ask> {
        let asked = self.has_clash();
        let editor = self.editor.as_mut()?;
        let (contents, expected) = match editor.last() {
            Some(save) => (save.contents, save.expected),
            // What is being written is looked at again: if something else had changed the
            // file it was not, and there is nobody left to ask.
            None => {
                let writing = editor.being_saved()?.to_owned();
                (writing.clone(), writing)
            }
        };
        Some(Ask::PutAwayFile {
            contents,
            expected,
            asked,
        })
    }

    /// That what was typed could not be saved, as it is said once the page has been left.
    pub fn kept_unsaved(&self) -> Option<String> {
        let title = lang::opening::your_changes_to_were_not_saved(self.file.as_ref()?.name());
        let kept = lang::opening::russ_md_has_kept_them_and();
        Some(format!("{title}. {kept}"))
    }
}

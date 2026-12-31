//! The box that offers a few things to choose from: the days a todo can be due, the
//! templates a note can begin from, the folders it can go to, and every command there is.
//! What is typed narrows them down. The menu of a thing and a question that has to be
//! answered are the same box with nothing to type in.

use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::Instant;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use russmd_core::dates::Date;
use russmd_core::index::Called;
use russmd_core::library::INBOX_FOLDER;
use russmd_core::template::{self, Template};
use russmd_core::todo::{Item, Plan};
use russmd_core::{dates, due, folder_icons, lang, rank, retagging};

use super::commands::Command;
use super::filing::{Going, Into, Wanted};
use super::form::{Named as Listed, Tint, icon_name};
use super::tagging::{self, Known};
use super::{App, Ask, Column, Input, Pane, Place, Row, To};
use crate::notes::{Job, shown};

/// The most notes that are offered for a link.
const NOTES: usize = 50;

/// Where the box is when nothing in it is chosen.
pub(super) const NONE: usize = usize::MAX;

/// What is being chosen.
pub(super) enum For {
    Due {
        rel: PathBuf,
        item: Item,
    },
    Template {
        folder: PathBuf,
        all: Vec<Begin>,
    },
    /// The note that a link goes to, written in the note at `from`.
    Link {
        from: PathBuf,
        all: Vec<Named>,
    },
    /// Where notes, a saved page or a folder go.
    Into {
        going: Going,
        all: Vec<Into>,
    },
    /// The tags that notes have, and could have.
    Tags {
        notes: Vec<PathBuf>,
        all: Vec<Known>,
    },
    /// What a field of a box can be.
    Field(Vec<Listed>),
    /// The icon of a folder.
    Icon,
    /// What to do, by its name. It is done to what is at `on`.
    Commands {
        all: Vec<Offer>,
        on: Option<PathBuf>,
    },
    /// The same for one thing: its menu.
    Menu {
        all: Vec<Offer>,
        on: Option<PathBuf>,
    },
    /// The note that another is added to. What is offered is [`App::offer_again`]'s.
    Merge {
        note: PathBuf,
    },
    /// The title of the note that a part of another goes to, which says `text`.
    NewNote {
        from: PathBuf,
        text: String,
        range: Range<usize>,
    },
    /// Whether to do something that cannot be taken back.
    Sure {
        all: Vec<Offer>,
        ask: Ask,
    },
}

#[derive(Clone)]
pub(super) enum Choice {
    Due(Option<Date>),
    Begin(Begin),
    /// A note, and the other name of it that a link to it shows.
    Link(PathBuf, Option<String>),
    Into(PathBuf),
    /// Make a collection for a saved page.
    NewCollection,
    /// One of what a field can be, by its place among them.
    Nth(usize),
    Icon(Option<&'static str>),
    /// Put a tag in the notes, or take it off them.
    Tag {
        tag: String,
        on: bool,
    },
    /// Add the note to this one.
    Merge(PathBuf),
    /// Move what is selected to a note with this title.
    MoveTo(String),
    Do(Command),
    Yes,
    No,
}

/// A note, by the name of its file, with its title where that is another, or its folder.
pub(super) struct Named {
    rel: PathBuf,
    name: String,
    about: String,
    /// The other names it has.
    aliases: Vec<String>,
}

/// What a new note can begin from, and what there is to do about templates.
#[derive(Clone)]
pub(super) enum Begin {
    Empty,
    From(Template),
    NewTemplate,
    /// Make a template of the note that is shown.
    Save(PathBuf),
    /// Open Settings at the templates.
    Manage,
}

impl Begin {
    /// The name, as the app has it, and what is said of it.
    fn offer(&self) -> Offer {
        let (name, about) = match self {
            Begin::Empty => (lang::templates::empty_note().to_owned(), String::new()),
            Begin::From(template) => (template.name.clone(), String::new()),
            Begin::NewTemplate => (lang::common::new_template().to_owned(), String::new()),
            Begin::Save(note) => {
                let name = note.file_stem().unwrap_or_default().to_string_lossy();
                (
                    lang::folders::save_as_template().to_owned(),
                    name.into_owned(),
                )
            }
            Begin::Manage => (lang::common::manage_templates().to_owned(), String::new()),
        };
        Offer::new(name, &about, Choice::Begin(self.clone()))
    }
}

/// A row of the box: what it is, and something about it at the right.
#[derive(Clone)]
pub struct Offer {
    pub name: String,
    pub about: String,
    /// Whether it is on, for one of a few that can be.
    pub is_on: Option<bool>,
    /// The colour of the mark before it, if it has one.
    pub tint: Option<Tint>,
    /// It is there, and cannot be chosen now.
    pub is_off: bool,
    /// None for the line between two groups of a menu.
    choice: Option<Choice>,
}

impl Offer {
    pub(super) fn new(name: String, about: &str, choice: Choice) -> Offer {
        Offer {
            name,
            about: about.to_owned(),
            is_on: None,
            tint: None,
            is_off: false,
            choice: Some(choice),
        }
    }

    /// The line between two groups.
    pub(super) fn rule() -> Offer {
        Offer {
            name: String::new(),
            about: String::new(),
            is_on: None,
            tint: None,
            is_off: true,
            choice: None,
        }
    }

    pub(super) fn usable(self, usable: bool) -> Offer {
        Offer {
            is_off: !usable,
            ..self
        }
    }

    /// The same with a tick before it, or the room for one.
    pub(super) fn ticked(self, is_on: bool) -> Offer {
        Offer {
            is_on: Some(is_on),
            ..self
        }
    }

    pub(super) fn tinted(self, tint: Tint) -> Offer {
        Offer {
            tint: Some(tint),
            ..self
        }
    }

    /// What is before its name: the tick, and the mark that is in a colour.
    pub fn marks(&self) -> (&'static str, &'static str) {
        let tick = match self.is_on {
            Some(true) => "✓ ",
            Some(false) => "  ",
            None => "",
        };
        (tick, if self.tint.is_some() { "■ " } else { "" })
    }

    pub fn is_rule(&self) -> bool {
        self.choice.is_none()
    }
}

pub struct Picker {
    pub title: String,
    /// What is said under the title of a question.
    pub detail: String,
    /// What a menu is beside. Without it the box is in the middle.
    pub near: Option<Rect>,
    pub input: Input,
    pub offers: Vec<Offer>,
    pub at: usize,
    pub top: usize,
    /// How many there are with nothing typed, which is how tall the box stays.
    pub all: usize,
    pub(super) what: For,
}

impl Picker {
    pub(super) fn new(title: String, what: For, today: Date) -> Picker {
        let mut picker = Picker {
            title,
            detail: String::new(),
            near: None,
            input: Input::default(),
            offers: Vec::new(),
            at: 0,
            top: 0,
            all: 0,
            what,
        };
        picker.offer(today);
        picker.all = picker.offers.len();
        picker
    }

    /// What can be typed, for the empty line.
    pub fn hint(&self) -> &'static str {
        match self.what {
            For::Due { .. } => lang::terminal::friday_or_2027_01_31(),
            For::NewNote { .. } => lang::terminal::its_title(),
            _ => lang::terminal::its_name(),
        }
    }

    /// Whether this can be chosen in it.
    fn offers(&self, command: &Command) -> bool {
        let is_it = |offer: &Offer| matches!(&offer.choice, Some(Choice::Do(it)) if it == command);
        !self.has_field() && self.offers.iter().any(is_it)
    }

    /// Whether what is offered can be narrowed down by typing.
    pub fn has_field(&self) -> bool {
        !matches!(self.what, For::Menu { .. } | For::Sure { .. })
    }

    pub fn none(&self) -> &'static str {
        match self.what {
            For::Due { .. } => lang::terminal::that_is_not_a_day(),
            For::Template { .. } => lang::terminal::no_template_is_called_that(),
            For::Link { .. } | For::Merge { .. } => lang::terminal::no_note_is_called_that(),
            For::NewNote { .. } => lang::terminal::type_its_title(),
            For::Into { .. } => lang::terminal::no_folder_is_called_that(),
            For::Tags { .. } => {
                let typed = self.input.text();
                retagging::trouble(retagging::named(&typed), "")
                    .unwrap_or(lang::terminal::type_the_name_of_a_tag())
            }
            For::Icon => lang::folders::no_icons_match(),
            For::Field(_) => lang::terminal::there_is_nothing_called_that(),
            For::Commands { .. } | For::Menu { .. } | For::Sure { .. } => {
                lang::terminal::no_command_is_called_that()
            }
        }
    }

    /// Lists what fits what is typed.
    fn offer(&mut self, today: Date) {
        let typed = self.input.text().trim().to_lowercase();
        self.offers = match &self.what {
            For::Due { item, .. } => days(&typed, item.due, today),
            For::Template { all, .. } => all
                .iter()
                .map(Begin::offer)
                .filter(|offer| offer.name.to_lowercase().contains(&typed))
                .collect(),
            For::Link { all, .. } => {
                let mut named: Vec<((&Named, Option<&String>), &str)> = Vec::new();
                for note in all {
                    named.push(((note, None), &note.name));
                    named.push(((note, None), &note.about));
                    if !typed.is_empty() {
                        let aliases = note.aliases.iter();
                        named.extend(aliases.map(|alias| ((note, Some(alias)), alias.as_str())));
                    }
                }
                let most = named.len();
                let mut offers: Vec<Offer> = Vec::new();
                for ((note, alias), _) in rank::rank(&typed, named, most) {
                    let is_there = |offer: &Offer| matches!(&offer.choice, Some(Choice::Link(rel, _)) if *rel == note.rel);
                    if offers.len() == NOTES {
                        break;
                    }
                    if offers.iter().any(is_there) {
                        continue;
                    }
                    let choice = Choice::Link(note.rel.clone(), alias.cloned());
                    offers.push(match alias {
                        Some(alias) => Offer::new(alias.clone(), &note.name, choice),
                        None => Offer::new(note.name.clone(), &note.about, choice),
                    });
                }
                offers
            }
            // Under one another as in the sidebar, until they are looked for by name.
            For::Into { all, going } if typed.is_empty() => {
                let listed = all.iter().map(|into| {
                    let name = format!("{}{}", "  ".repeat(into.depth), into.name);
                    Offer::new(name, "", Choice::Into(into.rel.clone()))
                });
                let new = matches!(going, Going::Link(_)).then(|| {
                    let name = lang::links::new_collection().to_owned();
                    [Offer::rule(), Offer::new(name, "", Choice::NewCollection)]
                });
                listed.chain(new.into_iter().flatten()).collect()
            }
            For::Field(all) => {
                let offer = |nth: usize, one: &Listed| {
                    let offer = Offer::new(one.name.clone(), "", Choice::Nth(nth));
                    match one.tint {
                        Some(tint) => offer.tinted(tint),
                        None => offer,
                    }
                };
                let named = all.iter().enumerate();
                if typed.is_empty() {
                    named.map(|(nth, one)| offer(nth, one)).collect()
                } else {
                    let named = named.map(|one| (one, one.1.name.as_str()));
                    let ranked = rank::rank(&typed, named, all.len()).into_iter();
                    ranked.map(|((nth, one), _)| offer(nth, one)).collect()
                }
            }
            For::Icon => folder_icons::offered(&typed)
                .into_iter()
                .map(|icon| Offer::new(icon_name(icon), "", Choice::Icon(icon)))
                .collect(),
            For::Into { all, .. } => {
                let named = all.iter().map(|into| (into, into.name.as_str()));
                let offer = |into: &Into| {
                    let choice = Choice::Into(into.rel.clone());
                    Offer::new(into.name.clone(), &into.above, choice)
                };
                rank::rank(&typed, named, NOTES)
                    .into_iter()
                    .map(|(into, _)| offer(into))
                    .collect()
            }
            For::Tags { all, .. } => tagging::offers(all, &self.input.text()),
            For::Commands { all, .. } => {
                let named = all.iter().map(|offer| (offer, offer.name.as_str()));
                rank::rank(&typed, named, all.len())
                    .into_iter()
                    .map(|(offer, _)| offer.clone())
                    .collect()
            }
            For::Menu { all, .. } | For::Sure { all, .. } => all.clone(),
            For::Merge { .. } | For::NewNote { .. } => Vec::new(),
        };
        self.at = self
            .offers
            .iter()
            .position(|offer| !offer.is_off)
            .unwrap_or(0);
        self.top = 0;
    }

    /// Goes to another of what is offered, past the lines and what cannot be chosen.
    pub(super) fn move_by(&mut self, by: isize) {
        let can = |at: usize| self.offers.get(at).is_some_and(|offer| !offer.is_off);
        let last = self.offers.len().saturating_sub(1);
        let to = match self.at {
            NONE => 0,
            at => at.saturating_add_signed(by).min(last),
        };
        let on = (to..=last).find(|&at| can(at));
        let back = (0..=to).rev().find(|&at| can(at));
        let next = if by > 0 { on.or(back) } else { back.or(on) };
        self.at = next.unwrap_or(self.at);
    }

    /// Goes to the next whose name begins with a letter, as in a menu of macOS. `false` if
    /// none does.
    fn go_to_letter(&mut self, letter: char) -> bool {
        let begins = |offer: &Offer| {
            let first = offer.name.chars().next();
            !offer.is_off
                && first.is_some_and(|first| first.to_lowercase().eq(letter.to_lowercase()))
        };
        let count = self.offers.len();
        let next = (1..=count)
            .map(|on| (self.at + on) % count)
            .find(|&at| begins(&self.offers[at]));
        self.at = next.unwrap_or(self.at);
        next.is_some()
    }
}

/// The days that fit what is typed, and none if it has one now.
fn days(typed: &str, now: Option<Date>, today: Date) -> Vec<Offer> {
    let offer = |name: String, date: Date| {
        let about = if now == Some(date) {
            lang::terminal::now().to_owned()
        } else {
            format!("{} {}", date.day(), dates::month_name(date))
        };
        Offer::new(name, &about, Choice::Due(Some(date)))
    };
    let mut offers: Vec<Offer> = due::offer(typed, today)
        .into_iter()
        .map(|(name, date)| offer(name, date))
        .collect();
    if let Some(date) = due::day(&typed.replace(' ', "-"), today)
        && !offers
            .iter()
            .any(|offer| matches!(offer.choice, Some(Choice::Due(Some(day))) if day == date))
    {
        offers.insert(0, offer(due::label(date, today), date));
    }
    if now.is_some() && (lang::terminal::no_due_date().starts_with(typed) || typed == "none") {
        let name = lang::terminal::no_due_date_label().to_owned();
        offers.push(Offer::new(name, "", Choice::Due(None)));
    }
    offers
}

impl App {
    /// Offers the days for the todo that is chosen, in the list or in the note.
    pub(super) fn offer_days(&mut self) {
        let chosen = match self.column {
            _ if self.calendar_kind().is_some() || self.is_on_board() => self.chosen_todo(),
            Column::Note => self.chosen_box(),
            Column::List => self.chosen_todo(),
            Column::Sidebar => None,
        };
        let Some((rel, item)) = chosen.filter(|(rel, _)| self.has(rel)) else {
            if self.column == Column::Note {
                self.say(
                    lang::terminal::which_todo_tab_goes_to_the().to_owned(),
                    false,
                );
            }
            return;
        };
        let what = For::Due { rel, item };
        self.picker = Some(Picker::new(
            lang::terminal::due().to_owned(),
            what,
            self.today,
        ));
    }

    /// The folder a new note goes in: the one on show, or where unsorted notes go.
    pub(super) fn folder_for_new(&self) -> PathBuf {
        match &self.place {
            Place::Folder(folder) => folder.clone(),
            _ => Path::new(INBOX_FOLDER).to_path_buf(),
        }
    }

    /// The folder of the note that is typed at the foot: the one whose menu asked for it, or
    /// that of the place.
    pub(super) fn folder_for_line(&self) -> PathBuf {
        let asked = self.line_in.clone();
        let asked = asked.filter(|folder| !folder.starts_with(&self.links));
        asked.unwrap_or_else(|| self.folder_for_new())
    }

    /// The same for a page that is to be saved, which goes in a collection or in none.
    pub(super) fn collection_for_line(&self) -> Option<PathBuf> {
        let on_show = || match &self.place {
            Place::Collection(folder) => Some(folder.clone()),
            _ => None,
        };
        let asked = self.line_in.clone();
        asked.or_else(on_show).filter(|rel| self.is_collection(rel))
    }

    pub(super) fn new_note_label(&self, folder: &Path) -> String {
        if folder == Path::new(INBOX_FOLDER) {
            lang::terminal::new_note_in_the_inbox().to_owned()
        } else {
            lang::terminal::new_note_in(shown(folder))
        }
    }

    /// Offers what a note can begin from: nothing, or one of the templates, as the app's
    /// panel does. Under them is what else there is to do.
    pub(super) fn offer_templates(&mut self, folder: PathBuf) {
        let Some(found) = &self.found else {
            return;
        };
        let templates = self.settings.templates(&found.library);
        let mut all = vec![Begin::Empty];
        all.extend(templates.into_iter().map(Begin::From));
        all.push(Begin::NewTemplate);
        let note = self.shown.as_ref().map(|shown| shown.rel.clone());
        all.extend(
            note.filter(|note| self.has(note) && !template::is_template(&self.templates, note))
                .map(Begin::Save),
        );
        all.push(Begin::Manage);
        // An empty note is what `n` makes, so `↩` begins from the template of the folder or
        // the first there is.
        let own = self
            .folders
            .get(&self.root, &folder)
            .and_then(|said| said.template.clone());
        let at = all
            .iter()
            .position(|begin| matches!(begin, Begin::From(one) if Some(&one.rel) == own.as_ref()))
            .unwrap_or(1);
        let title = self.new_note_label(&folder);
        let mut picker = Picker::new(title, For::Template { folder, all }, self.today);
        picker.at = at;
        self.picker = Some(picker);
    }

    pub(super) fn picker_key(&mut self, key: KeyEvent) -> Option<Ask> {
        let today = self.today;
        let picker = self.picker.as_mut()?;
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => self.picker = None,
            KeyCode::Enter => return self.pick(),
            KeyCode::Down | KeyCode::Tab => picker.move_by(1),
            KeyCode::Up | KeyCode::BackTab => picker.move_by(-1),
            // With a box to type in they are for that.
            KeyCode::Home | KeyCode::PageUp if !picker.has_field() => picker.move_by(isize::MIN),
            KeyCode::End | KeyCode::PageDown if !picker.has_field() => picker.move_by(isize::MAX),
            KeyCode::Char('n') if control => picker.move_by(1),
            KeyCode::Char('p') if control => picker.move_by(-1),
            KeyCode::Char('o') if control && !picker.has_field() => self.picker = None,
            // Every command is a key away from the few that a menu has of them.
            KeyCode::Char(':') if picker.offers(&Command::TextCommands) => {
                self.picker = None;
                return self.run(Command::TextCommands);
            }
            KeyCode::Char(letter) if !picker.has_field() => {
                // The key that opened the menu puts it away again.
                if letter == '.' {
                    self.picker = None;
                } else if !picker.go_to_letter(letter) {
                    match letter {
                        'j' => picker.move_by(1),
                        'k' => picker.move_by(-1),
                        _ => {}
                    }
                }
            }
            _ if !picker.has_field() => {}
            _ => {
                if picker.input.key(key) {
                    picker.offer(today);
                    self.offer_again();
                }
            }
        }
        None
    }

    pub(super) fn picker_paste(&mut self, text: &str) {
        if let Some(picker) = self.picker.as_mut().filter(|picker| picker.has_field()) {
            picker.input.insert(&text.replace(['\n', '\r'], " "));
            picker.offer(self.today);
            self.offer_again();
        }
    }

    /// Takes what is chosen in the box. With nothing to choose the box stays.
    pub(super) fn pick(&mut self) -> Option<Ask> {
        let picker = self.picker.as_ref()?;
        let offer = picker.offers.get(picker.at).filter(|offer| !offer.is_off)?;
        let choice = offer.choice.clone()?;
        let picker = self.picker.take()?;
        self.menu_near = picker.near;
        match (picker.what, choice) {
            (For::Due { rel, item }, Choice::Due(due)) => self.plan(rel, item, Plan::Due(due)),
            (For::Template { folder, .. }, Choice::Begin(begin)) => {
                let to = match begin {
                    Begin::From(Template { rel, .. }) => {
                        return Some(Ask::FromTemplate {
                            template: rel,
                            folder,
                        });
                    }
                    Begin::Save(note) => return Some(Ask::SaveAsTemplate(note)),
                    Begin::Manage => return self.open_settings(Pane::Templates),
                    Begin::Empty => To::Note,
                    Begin::NewTemplate => To::Template,
                };
                // What it is called is typed at the foot, as after `n`.
                self.begin_line_in(to, Some(folder));
                None
            }
            (For::Link { from, .. }, Choice::Link(rel, shown)) => {
                let found = self.found.as_ref()?;
                let target = found.index.names().target_for(&from, &rel, false, false);
                if let Some(editor) = &mut self.editor {
                    editor.put_link(&target, shown.as_deref(), Instant::now());
                }
                None
            }
            (For::Into { going, .. }, Choice::Into(into)) => self.take_into(going, into),
            (
                For::Into {
                    going: Going::Link(link),
                    ..
                },
                Choice::NewCollection,
            ) => {
                self.begin_folder(PathBuf::from(&self.links), Some(link));
                None
            }
            (For::Field(_), Choice::Nth(nth)) => {
                self.form.as_mut()?.take(nth);
                None
            }
            (For::Icon, Choice::Icon(name)) => {
                self.form.as_mut()?.take_icon(name);
                None
            }
            (For::Tags { notes, .. }, Choice::Tag { tag, on }) => {
                self.file(Wanted::Job(Job::Tag { notes, tag, on }))
            }
            (For::Commands { on, .. } | For::Menu { on, .. }, Choice::Do(command)) => {
                self.run_on(command, on)
            }
            (For::Merge { note }, Choice::Merge(into)) => self.merge(&note, into),
            (For::NewNote { from, text, range }, Choice::MoveTo(title)) => {
                self.move_to_new_note(Job::MoveToNewNote {
                    note: from,
                    text,
                    range,
                    title,
                })
            }
            (For::Sure { ask, .. }, Choice::Yes) => {
                self.is_asked(&ask);
                Some(ask)
            }
            _ => None,
        }
    }

    /// Offers the notes for a link in the one that is written in.
    pub(super) fn offer_notes(&mut self) {
        let (Some(found), Some(editor)) = (&self.found, &self.editor) else {
            return;
        };
        let named = |Called {
                         rel,
                         title,
                         aliases,
                     }: Called<'_>| {
            let name = rel.file_stem().unwrap_or_default().to_string_lossy();
            let folder = rel.parent().unwrap_or(Path::new("")).to_string_lossy();
            Named {
                rel: rel.to_path_buf(),
                about: if title.eq_ignore_ascii_case(&name) {
                    folder.into_owned()
                } else {
                    title.to_owned()
                },
                name: name.into_owned(),
                aliases: aliases.to_vec(),
            }
        };
        let what = For::Link {
            from: editor.rel.clone(),
            all: found.index.called().map(named).collect(),
        };
        self.picker = Some(Picker::new(
            lang::terminal::link_to_note().to_owned(),
            what,
            self.today,
        ));
    }

    fn plan(&mut self, rel: PathBuf, item: Item, plan: Plan) -> Option<Ask> {
        // `None` when it is due then already.
        let text = plan.applied(&item.text, self.today)?;
        // Shown at once, as a tick is.
        for row in &mut self.rows {
            if let Row::Item {
                rel: note,
                item: listed,
            } = row
                && *note == rel
                && listed.line == item.line
            {
                *listed = Item::saying(item.line, item.done, text.clone());
            }
        }
        for (note, ticked) in &mut self.just_ticked {
            if *note == rel && *ticked == item.text {
                ticked.clone_from(&text);
            }
        }
        self.changing(Ask::Plan { rel, item, plan })
    }
}

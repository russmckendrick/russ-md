//! A box with a few things in it to fill in, which are kept together with `↩`: what a folder
//! or a collection is given, and the details of a saved link (the plan, sections 3.22 and
//! 3.31; the design document, section 7.24).

use std::path::PathBuf;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use russmd_core::folders::Details;
use russmd_core::link::Page;
use russmd_core::sketch::Part;
use russmd_core::theme::{Accent, Highlight};
use russmd_core::{folder_icons, lang, template};

use super::picking::{For, Picker};
use super::{App, Ask, Input};

/// A colour that something is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    /// Of an icon, with none for the one it has by itself.
    Icon(Option<Accent>),
    /// Of the pen that words are highlighted with.
    Pen(Highlight),
}

/// One of a few things that a field can be.
#[derive(Clone)]
pub struct Named {
    pub name: String,
    pub tint: Option<Tint>,
}

pub enum Holds {
    Text {
        input: Input,
        hint: &'static str,
        /// How many lines there are for it, and whether a line can be broken in it.
        rows: u16,
        breaks: bool,
    },
    One {
        all: Vec<Named>,
        at: usize,
    },
    /// An icon of a folder, by its name. None is the plain folder.
    Icon(Option<String>),
}

pub struct Field {
    pub name: &'static str,
    pub holds: Holds,
}

/// Something that is said over the fields.
pub struct Above {
    pub text: String,
    /// It is something wrong, and in the colour for that.
    pub warns: bool,
}

pub struct Form {
    pub title: String,
    pub above: Vec<Above>,
    pub fields: Vec<Field>,
    pub at: usize,
    pub top: usize,
    pub(super) about: About,
}

/// What it is of, and what that had.
pub(super) enum About {
    Folder {
        folder: PathBuf,
        had: Details,
        /// What its new notes can begin from, as the field lists them.
        templates: Vec<Option<PathBuf>>,
    },
    /// A saved link, the collection it is in, and all of them as the field lists them.
    Link {
        rel: PathBuf,
        had: Box<Page>,
        folder: PathBuf,
        collections: Vec<PathBuf>,
    },
    /// A part of the diagram that is on the page: the words on it, or the lines in it.
    Part {
        part: Part,
        details: bool,
        had: String,
    },
}

/// The fields of a folder, in order. The last is not always there.
const ICON: usize = 0;
const COLOUR: usize = 1;
const DESCRIPTION: usize = 2;
const TEMPLATE: usize = 3;

impl Field {
    /// What it is now, in words.
    pub fn said(&self) -> String {
        match &self.holds {
            Holds::Text { input, .. } => input.text(),
            Holds::One { all, at } => all.get(*at).map_or(String::new(), |one| one.name.clone()),
            Holds::Icon(icon) => icon_name(icon.as_deref()),
        }
    }

    /// How many lines of the box it takes.
    pub fn rows(&self) -> u16 {
        match &self.holds {
            Holds::Text { rows, .. } => *rows,
            Holds::One { .. } | Holds::Icon(_) => 1,
        }
    }

    pub fn tint(&self) -> Option<Tint> {
        match &self.holds {
            Holds::One { all, at } => all.get(*at)?.tint,
            _ => None,
        }
    }

    fn step(&mut self, by: isize) {
        match &mut self.holds {
            Holds::Text { .. } => {}
            Holds::One { all, at } => {
                *at = at
                    .saturating_add_signed(by)
                    .min(all.len().saturating_sub(1));
            }
            Holds::Icon(icon) => {
                let all = folder_icons::offered("");
                let at = all.iter().position(|name| *name == icon.as_deref());
                let to = at.unwrap_or(0).saturating_add_signed(by);
                if let Some(next) = all.get(to) {
                    *icon = next.map(str::to_owned);
                }
            }
        }
    }
}

pub(super) fn icon_name(icon: Option<&str>) -> String {
    icon.map_or_else(
        || lang::folders::plain_folder().to_owned(),
        folder_icons::label,
    )
}

/// The colours an icon can have: the one it has by itself, then the accents.
pub(super) fn colours() -> impl Iterator<Item = Option<Accent>> {
    std::iter::once(None).chain(Accent::ALL.into_iter().map(Some))
}

impl Form {
    fn move_by(&mut self, by: isize) {
        let last = self.fields.len().saturating_sub(1);
        self.at = self.at.saturating_add_signed(by).min(last);
    }

    /// Takes one of the things that a field was offered.
    pub(super) fn take(&mut self, nth: usize) {
        if let Some(Field {
            holds: Holds::One { at, .. },
            ..
        }) = self.fields.get_mut(self.at)
        {
            *at = nth;
        }
    }

    pub(super) fn take_icon(&mut self, name: Option<&'static str>) {
        if let Some(Field {
            holds: Holds::Icon(icon),
            ..
        }) = self.fields.get_mut(self.at)
        {
            *icon = name.map(str::to_owned);
        }
    }

    /// What the folder is to have. What a field does not show, such as a template that has
    /// gone, is left as it was.
    fn details(&self, had: &Details, templates: &[Option<PathBuf>]) -> Details {
        let holds = |nth: usize| self.fields.get(nth).map(|field| &field.holds);
        let icon = match holds(ICON) {
            Some(Holds::Icon(icon)) => icon.clone(),
            _ => had.icon.clone(),
        };
        let colour = match holds(COLOUR) {
            Some(Holds::One { at, .. }) => colours().nth(*at).flatten(),
            _ => had.colour,
        };
        let description = self.fields.get(DESCRIPTION).map(Field::said);
        let template = match holds(TEMPLATE) {
            Some(Holds::One { at, .. }) if *at != listed(templates, had) => {
                templates.get(*at).cloned().flatten()
            }
            _ => had.template.clone(),
        };
        Details::new(icon.as_deref(), &description.unwrap_or_default())
            .coloured(colour)
            .begun_from(template)
    }

    /// Whether a click beside it loses nothing.
    pub(super) fn is_untouched(&self) -> bool {
        match &self.about {
            About::Folder { had, templates, .. } => self.details(had, templates) == *had,
            About::Link {
                had,
                folder,
                collections,
                ..
            } => {
                let into = self.chosen_collection(folder, collections);
                into.is_none() && self.link_changes(had).is_empty()
            }
            About::Part { had, .. } => {
                let field = self.fields.first();
                field.is_none_or(|field| field.said().trim() == had.trim())
            }
        }
    }
}

/// Where the template of a folder is among those that are listed. One that has gone is none.
fn listed(templates: &[Option<PathBuf>], had: &Details) -> usize {
    let at = templates.iter().position(|one| *one == had.template);
    at.unwrap_or(0)
}

impl App {
    /// Opens the box for what a folder or a collection is given: its icon and colour, which
    /// the app shows, what it is for, and what its new notes begin from.
    pub(super) fn customise(&mut self, folder: PathBuf) {
        let is_collection = self.is_collection(&folder);
        let had = self.folders.get(&self.root, &folder);
        let had = had.cloned().unwrap_or_default();
        let mut description = Input::default();
        description.insert(had.description.as_deref().unwrap_or_default());
        let colour_of = |colour: Option<Accent>| Named {
            name: colour
                .map_or(lang::folders::no_colour(), Accent::label)
                .to_owned(),
            tint: Some(Tint::Icon(colour)),
        };
        let colour = colours().position(|colour| colour == had.colour);
        let mut fields = vec![
            Field {
                name: lang::folders::icon(),
                holds: Holds::Icon(had.icon.clone()),
            },
            Field {
                name: lang::folders::colour(),
                holds: Holds::One {
                    all: colours().map(colour_of).collect(),
                    at: colour.unwrap_or(0),
                },
            },
            Field {
                name: lang::common::description(),
                holds: Holds::Text {
                    input: description,
                    hint: if is_collection {
                        lang::folders::what_this_collection_is_for()
                    } else {
                        lang::folders::what_this_folder_is_for()
                    },
                    rows: 1,
                    breaks: false,
                },
            },
        ];
        // Those of a collection and of the templates' own folder are made in another way.
        let begins = !is_collection && !template::is_template(&self.templates, &folder);
        let library = self.found.as_ref().map(|found| &found.library);
        let yours = library.filter(|_| begins);
        let yours = yours.map_or(Vec::new(), |library| {
            template::list(library, &self.templates)
        });
        let mut templates = vec![None];
        if !yours.is_empty() {
            let named = |name: &str| Named {
                name: name.to_owned(),
                tint: None,
            };
            let mut all = vec![named(lang::folders::an_empty_note())];
            for template in yours {
                all.push(named(&template.name));
                templates.push(Some(template.rel));
            }
            fields.push(Field {
                name: lang::folders::new_notes_begin_from_label(),
                holds: Holds::One {
                    all,
                    at: listed(&templates, &had),
                },
            });
        }
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        self.form = Some(Form {
            title: lang::folders::customise(name),
            above: Vec::new(),
            fields,
            at: 0,
            top: 0,
            about: About::Folder {
                folder,
                had,
                templates,
            },
        });
    }

    pub(super) fn form_key(&mut self, key: KeyEvent) -> Option<Ask> {
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        let form = self.form.as_mut()?;
        // `⌥↩` where the terminal tells it from `↩`, and `⌃J` where it does not.
        let breaks = match key.code {
            KeyCode::Enter => key
                .modifiers
                .intersects(KeyModifiers::ALT | KeyModifiers::SHIFT),
            KeyCode::Char('j') => control,
            _ => false,
        };
        if breaks {
            let field = form.fields.get_mut(form.at)?;
            if let Holds::Text { input, breaks, .. } = &mut field.holds
                && *breaks
            {
                input.insert("\n");
            }
            return None;
        }
        match key.code {
            KeyCode::Esc => self.form = None,
            KeyCode::Enter => return self.keep_form(),
            KeyCode::Down | KeyCode::Tab => form.move_by(1),
            KeyCode::Up | KeyCode::BackTab => form.move_by(-1),
            KeyCode::Char('n') if control => form.move_by(1),
            KeyCode::Char('p') if control => form.move_by(-1),
            code => {
                let field = form.fields.get_mut(form.at)?;
                match (&mut field.holds, code) {
                    (Holds::Text { input, .. }, _) => {
                        input.key(key);
                    }
                    (_, KeyCode::Left) => field.step(-1),
                    (_, KeyCode::Right) => field.step(1),
                    (_, KeyCode::Char(' ')) => self.offer_for_field(None),
                    // What it is can be typed at once.
                    (_, KeyCode::Char(_)) if !control => self.offer_for_field(Some(key)),
                    _ => {}
                }
            }
        }
        None
    }

    /// Lists what the chosen field can be, narrowed by the first letter of it.
    pub(super) fn offer_for_field(&mut self, typed: Option<KeyEvent>) {
        let form = self.form.as_ref();
        let Some(field) = form.and_then(|form| form.fields.get(form.at)) else {
            return;
        };
        let (what, at) = match &field.holds {
            Holds::Text { .. } => return,
            Holds::One { all, at } => (For::Field(all.clone()), *at),
            Holds::Icon(icon) => {
                let all = folder_icons::offered("");
                let at = all.iter().position(|name| *name == icon.as_deref());
                (For::Icon, at.unwrap_or(0))
            }
        };
        let mut picker = Picker::new(field.name.to_owned(), what, self.today);
        picker.at = at;
        self.picker = Some(picker);
        if let Some(key) = typed {
            self.picker_key(key);
        }
    }

    pub(super) fn form_paste(&mut self, text: &str) {
        let form = self.form.as_mut();
        let field = form.and_then(|form| form.fields.get_mut(form.at));
        match field.map(|field| &mut field.holds) {
            Some(Holds::Text { input, breaks, .. }) if *breaks => input.insert(text),
            Some(Holds::Text { input, .. }) => input.insert(&text.replace(['\n', '\r'], " ")),
            _ => {}
        }
    }

    pub(super) fn keep_form(&mut self) -> Option<Ask> {
        let form = self.form.take()?;
        if form.is_untouched() {
            return None;
        }
        match &form.about {
            About::Folder {
                folder,
                had,
                templates,
            } => Some(Ask::Customise {
                folder: folder.clone(),
                details: form.details(had, templates),
            }),
            About::Link {
                rel,
                had,
                folder,
                collections,
            } => {
                let into = form.chosen_collection(folder, collections);
                self.change_link(rel.clone(), form.link_changes(had), into)
            }
            About::Part { .. } => {
                self.keep_words(form);
                None
            }
        }
    }
}

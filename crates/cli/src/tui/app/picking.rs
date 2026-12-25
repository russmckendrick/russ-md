//! The box that offers a few things to choose from: the days a todo can be due, and the
//! templates a note can begin from. What is typed narrows them down.

use std::path::{Path, PathBuf};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use russmd_core::dates::Date;
use russmd_core::library::INBOX_FOLDER;
use russmd_core::template::{self, Template};
use russmd_core::todo::{Item, Plan};
use russmd_core::{dates, due};

use super::{App, Ask, Column, Input, Place, Row};
use crate::notes::shown;

/// What is being chosen.
enum For {
    Due { rel: PathBuf, item: Item },
    Template { folder: PathBuf, all: Vec<Template> },
}

#[derive(Clone)]
enum Choice {
    Due(Option<Date>),
    Template(PathBuf),
}

/// A row of the box: what it is, and something about it at the right.
pub struct Offer {
    pub name: String,
    pub about: String,
    choice: Choice,
}

pub struct Picker {
    pub title: String,
    pub input: Input,
    pub offers: Vec<Offer>,
    pub at: usize,
    pub top: usize,
    /// How many there are with nothing typed, which is how tall the box stays.
    pub all: usize,
    what: For,
}

impl Picker {
    fn new(title: String, what: For, today: Date) -> Picker {
        let mut picker = Picker {
            title,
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
            For::Due { .. } => "friday, or 2027-01-31",
            For::Template { .. } => "its name",
        }
    }

    pub fn none(&self) -> &'static str {
        match self.what {
            For::Due { .. } => "That is not a day",
            For::Template { .. } => "No template is called that",
        }
    }

    /// Lists what fits what is typed.
    fn offer(&mut self, today: Date) {
        let typed = self.input.text().trim().to_lowercase();
        self.offers = match &self.what {
            For::Due { item, .. } => days(&typed, item.due, today),
            For::Template { all, .. } => all
                .iter()
                .filter(|template| template.name.to_lowercase().contains(&typed))
                .map(|template| Offer {
                    name: template.name.clone(),
                    about: String::new(),
                    choice: Choice::Template(template.rel.clone()),
                })
                .collect(),
        };
        self.at = 0;
        self.top = 0;
    }

    pub(super) fn move_by(&mut self, by: isize) {
        let last = self.offers.len().saturating_sub(1);
        self.at = self.at.saturating_add_signed(by).min(last);
    }
}

/// The days that fit what is typed, and none if it has one now.
fn days(typed: &str, now: Option<Date>, today: Date) -> Vec<Offer> {
    let offer = |name: String, date: Date| Offer {
        name,
        about: if now == Some(date) {
            "now".to_owned()
        } else {
            format!("{} {}", date.day(), dates::month_name(date))
        },
        choice: Choice::Due(Some(date)),
    };
    let mut offers: Vec<Offer> = due::offer(typed, today)
        .into_iter()
        .map(|(name, date)| offer(name, date))
        .collect();
    if let Some(date) = due::day(&typed.replace(' ', "-"), today)
        && !offers
            .iter()
            .any(|offer| matches!(offer.choice, Choice::Due(Some(day)) if day == date))
    {
        offers.insert(0, offer(due::label(date, today), date));
    }
    if now.is_some() && ("no due date".starts_with(typed) || typed == "none") {
        offers.push(Offer {
            name: "No due date".to_owned(),
            about: String::new(),
            choice: Choice::Due(None),
        });
    }
    offers
}

impl App {
    /// Offers the days for the todo that is chosen, in the list or in the note.
    pub(super) fn offer_days(&mut self) {
        let chosen = match (self.column, self.rows.get(self.row)) {
            (Column::Note, _) => self.chosen_box(),
            (Column::List, Some(Row::Item { rel, item })) if self.place == Place::Todo => {
                Some((rel.clone(), item.clone()))
            }
            _ => None,
        };
        let Some((rel, item)) = chosen.filter(|(rel, _)| self.has(rel)) else {
            if self.column == Column::Note {
                self.say("Which todo? tab goes to the next one".to_owned(), false);
            }
            return;
        };
        let what = For::Due { rel, item };
        self.picker = Some(Picker::new("Due".to_owned(), what, self.today));
    }

    /// Offers the templates, for a note in the folder that is chosen or in the Inbox.
    pub(super) fn offer_templates(&mut self) {
        let Some(found) = &self.found else {
            return;
        };
        let all = template::list(&found.library, &self.templates);
        if all.is_empty() {
            self.say(
                "There are no templates yet. Settings → Templates in Russ.MD has some to add"
                    .to_owned(),
                false,
            );
            return;
        }
        let folder = match &self.place {
            Place::Folder(folder) if !template::is_template(&self.templates, folder) => {
                folder.clone()
            }
            _ => Path::new(INBOX_FOLDER).to_path_buf(),
        };
        let title = format!("New note in {} from", shown(&folder));
        let what = For::Template { folder, all };
        self.picker = Some(Picker::new(title, what, self.today));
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
            KeyCode::Char('n') if control => picker.move_by(1),
            KeyCode::Char('p') if control => picker.move_by(-1),
            _ => {
                if picker.input.key(key) {
                    picker.offer(today);
                }
            }
        }
        None
    }

    pub(super) fn picker_paste(&mut self, text: &str) {
        if let Some(picker) = &mut self.picker {
            picker.input.insert(&text.replace(['\n', '\r'], " "));
            picker.offer(self.today);
        }
    }

    /// Takes what is chosen in the box. With nothing to choose the box stays.
    pub(super) fn pick(&mut self) -> Option<Ask> {
        let picker = self.picker.as_ref()?;
        let choice = picker.offers.get(picker.at)?.choice.clone();
        let picker = self.picker.take()?;
        match (picker.what, choice) {
            (For::Due { rel, item }, Choice::Due(due)) => self.plan(rel, item, Plan::Due(due)),
            (For::Template { folder, .. }, Choice::Template(template)) => {
                Some(Ask::FromTemplate { template, folder })
            }
            _ => None,
        }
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
        Some(Ask::Plan { rel, item, plan })
    }
}

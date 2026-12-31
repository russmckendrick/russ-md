//! What is chosen here and kept in the app's settings, one thing at a time. The same change
//! is made to the settings that are on show and to the file, which has whatever else the app
//! has saved in it since.

use russmd_core::library::SortBy;
use russmd_core::settings::{ListKey, Settings, SidebarRow, TodoView};
use russmd_core::shared;
use russmd_core::theme::{Accent, Highlight};
use russmd_core::todo_scope::TodoScope;
use russmd_core::{file_text, link};

use super::Notes;

#[derive(Clone, Debug, PartialEq)]
pub enum Setting {
    /// The colour of the icon of a row of the sidebar, or its own again.
    IconColour(SidebarRow, Option<Accent>),
    /// The pen that highlighted words are marked with.
    Highlight(Highlight),
    /// What a list of notes is in order of, and whether that is turned round.
    Sort(ListKey, SortBy),
    Reversed(ListKey, bool),
    /// The same for the links.
    SortLinks(link::SortBy),
    LinksReversed(bool),
    DaysInAllNotes(bool),
    /// Whether the list of the days has those with nothing written in them.
    ShowEmptyDays(bool),
    /// Whether the calendars have a week or a month, how Todo is shown and which of them it
    /// shows.
    DaysByWeek(bool),
    TodosByWeek(bool),
    TodosAs(TodoView),
    TodosShown(TodoScope),
    /// Keep a search, or give one that is kept another name.
    KeepSearch {
        name: String,
        words: String,
    },
    /// Keep the search for these words no more.
    DropSearch(String),
    /// Anything that is changed in Settings: the settings as they were, and as they are to
    /// be. Only what is different is changed.
    Changed {
        from: Box<Settings>,
        to: Box<Settings>,
    },
}

impl Setting {
    /// What `change` does to the settings as they are in `from`.
    pub fn changed(from: &Settings, change: impl FnOnce(&mut Settings)) -> Setting {
        let mut to = from.clone();
        change(&mut to);
        Setting::Changed {
            from: Box::new(from.clone()),
            to: Box::new(to),
        }
    }

    /// Makes the change. `false` if it was so already.
    pub fn put(&self, settings: &mut Settings) -> bool {
        let before = settings.clone();
        match self {
            Setting::IconColour(row, colour) => settings.set_sidebar_colour(*row, *colour),
            Setting::Highlight(highlight) => settings.highlight = *highlight,
            Setting::Sort(list, by) => settings.set_note_sort(list, *by),
            Setting::Reversed(list, on) => settings.set_note_order_reversed(list, *on),
            Setting::SortLinks(by) => settings.set_links_sort(*by),
            Setting::LinksReversed(on) => settings.links_reversed = *on,
            Setting::DaysInAllNotes(on) => settings.days_in_all_notes = *on,
            Setting::ShowEmptyDays(on) => settings.show_empty_days = *on,
            Setting::DaysByWeek(on) => settings.days_by_week = *on,
            // Either of them is asked for from a list too, and shows the calendar.
            Setting::TodosByWeek(on) => {
                settings.todos_by_week = *on;
                settings.set_todo_view(TodoView::Calendar);
            }
            Setting::TodosAs(view) => settings.set_todo_view(*view),
            Setting::TodosShown(scope) => settings.set_todo_scope(scope),
            Setting::KeepSearch { name, words } => settings.keep_search(name, words),
            Setting::DropSearch(words) => settings.drop_search(words),
            Setting::Changed { from, to } => *settings = shared::joined(from.as_ref(), to, &before),
        }
        *settings != before
    }
}

impl Notes {
    /// Keeps something that was chosen, and does what goes with it: the text of the PDFs and
    /// pictures is let go of when they are not to be searched, and assistants have their
    /// note once they are let in. Gives back the settings as they are then.
    pub fn set(&self, setting: &Setting) -> Result<Settings, String> {
        let mut before = None;
        let now = shared::change::<Settings>(&self.data_dir, |settings| {
            before = Some(settings.clone());
            setting.put(settings)
        })
        .map_err(|problem| problem.to_string())?;
        self.settings_are(now.clone());
        let before = before.unwrap_or_default();
        if before.search_files && !now.search_files {
            file_text::clear(&self.caches).map_err(|problem| problem.to_string())?;
        }
        if !before.ai_access && now.ai_access {
            self.instructions()?;
        }
        Ok(now)
    }
}

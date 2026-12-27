//! What is chosen here and kept in the app's settings, one thing at a time. The same change
//! is made to the settings that are on show and to the file, which has whatever else the app
//! has saved in it since.

use russmd_core::library::SortBy;
use russmd_core::link;
use russmd_core::settings::{ListKey, Settings, SidebarRow};
use russmd_core::shared;
use russmd_core::theme::{Accent, Highlight};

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
    /// Whether the calendars have a week or a month, and Todo is one.
    DaysByWeek(bool),
    TodosByWeek(bool),
    TodosAsCalendar(bool),
    /// Keep a search, or give one that is kept another name.
    KeepSearch {
        name: String,
        words: String,
    },
    /// Keep the search for these words no more.
    DropSearch(String),
}

impl Setting {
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
            Setting::DaysByWeek(on) => settings.days_by_week = *on,
            // Either of them is asked for from a list too, and shows the calendar.
            Setting::TodosByWeek(on) => {
                (settings.todos_by_week, settings.todos_as_calendar) = (*on, true);
            }
            Setting::TodosAsCalendar(on) => settings.todos_as_calendar = *on,
            Setting::KeepSearch { name, words } => settings.keep_search(name, words),
            Setting::DropSearch(words) => settings.drop_search(words),
        }
        *settings != before
    }
}

impl Notes {
    pub fn set(&self, setting: &Setting) -> Result<(), String> {
        shared::change::<Settings>(&self.data_dir, |settings| setting.put(settings))
            .map(|_| ())
            .map_err(|problem| problem.to_string())
    }
}

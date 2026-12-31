//! What Settings says and offers, for the app's window and the terminal version's page (the
//! plan, section 3.12). The settings themselves are in [`crate::settings`].

use std::path::{Path, PathBuf};

use crate::attachment::size_label;
use crate::due::Time;
use crate::lang;
use crate::lang::grouped;
use crate::library::{Folder, Library};
use crate::remind;
use crate::settings::{Hotkey, Settings};

/// What a system-wide shortcut does, for under its name.
pub fn purpose(hotkey: Hotkey) -> &'static str {
    match hotkey {
        Hotkey::Capture => lang::settings::opens_the_capture_panel_over_any(),
        Hotkey::Today => lang::settings::brings_up_todays_note_ready_to(),
        Hotkey::Todo => lang::settings::opens_a_box_that_adds_a(),
        Hotkey::Link => lang::settings::opens_a_box_with_the_address_you_copied_over_any(),
    }
}

/// How long before its time a todo's reminder is, in words.
pub fn ahead_label(minutes: u16) -> String {
    match minutes {
        0 => lang::settings::at_its_time().to_owned(),
        1 => lang::settings::one_minute_before().to_owned(),
        60 => lang::settings::one_hour_before().to_owned(),
        minutes => lang::settings::minutes_before(minutes),
    }
}

/// How long before its time that can be. One written in the settings file by hand is kept
/// in the list, here and in the next.
pub fn aheads(now: u16) -> Vec<u16> {
    with(now, remind::AHEAD.to_vec())
}

/// When the day's reminder can be.
pub fn reminder_times(now: Time) -> Vec<Time> {
    let morning = (6..=12).flat_map(|hour| [(hour, 0), (hour, 30)]);
    with(now, morning.chain([(17, 0), (18, 0), (20, 0)]).collect())
}

fn with<T: Ord>(now: T, mut offered: Vec<T>) -> Vec<T> {
    if !offered.contains(&now) {
        offered.push(now);
        offered.sort_unstable();
    }
    offered
}

/// What can be written in a todo to say when it is due, and what each does.
pub fn todo_words() -> [(&'static str, &'static str); 5] {
    [
        ("due:friday", lang::settings::the_day_it_is_due()),
        ("at:15:30", lang::settings::a_time_with_a_reminder_then()),
        ("every:week", lang::settings::again_each_time_it_is_done()),
        ("every:2-months", lang::settings::and_so_on_for_days_to()),
        ("status:doing", lang::settings::the_column_of_the_board_it()),
    ]
}

/// How reading the PDFs and pictures stands: how many there are, how many of them have been
/// read, and the bytes that what they say takes. `None` until it is known.
pub fn files_read(on: bool, stands: Option<(usize, usize, u64)>) -> String {
    match stands {
        _ if !on => lang::settings::none_the_text_that_was_kept().to_owned(),
        None => String::new(),
        Some((0, ..)) => lang::settings::there_are_none_in_your_notes().to_owned(),
        Some((files, read, takes)) => lang::settings::of_their_text_takes_on_this(
            grouped(read),
            size_label(takes),
            grouped(files),
        ),
    }
}

/// How much the earlier versions take, in bytes. `None` until it is known.
pub fn history_takes(size: Option<u64>) -> String {
    match size {
        None => String::new(),
        Some(0) => lang::settings::there_are_none_on_this_mac().to_owned(),
        Some(size) => lang::settings::they_take_on_this_mac(size_label(size)),
    }
}

/// What is said of the folder that links are kept in, when `count` of them are.
pub fn links_kept(count: usize) -> String {
    let kept = match count {
        0 => lang::settings::each_link_is_a_file_in().to_owned(),
        1 => lang::settings::the_1_link_you_have_saved().to_owned(),
        many => lang::settings::the_links_you_have_saved_are(many),
    };
    lang::settings::a_new_name_does_not_rename(&kept)
}

/// What the Templates pane says beside Put Back: the ready-made ones that are not listed.
pub fn templates_not_listed(missing: &[&str]) -> String {
    let names: Vec<String> = missing.iter().map(|name| (*name).to_owned()).collect();
    lang::templates::not_listed(crate::retagging::in_a_row(&names))
}

/// What a template is used for, in a few words. `None` when it is only there to be chosen.
/// `folders` are those whose new notes begin from it.
pub fn template_used_for(daily: bool, folders: &[PathBuf]) -> Option<String> {
    let folders = match folders {
        [] => return daily.then(|| lang::common::for_daily_notes().to_owned()),
        [folder] => {
            let name = folder.file_name().unwrap_or_default();
            name.to_string_lossy().into_owned()
        }
        several => lang::templates::folders(several.len()),
    };
    Some(if daily {
        lang::templates::for_daily_notes_and(&folders)
    } else {
        lang::templates::for_it(&folders)
    })
}

/// One folder, as the list of private folders shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Private {
    pub rel: PathBuf,
    /// How far inside the notes folder it is: 0 for a folder at the top.
    pub depth: usize,
    /// It is itself kept from assistants.
    pub private: bool,
    /// A folder it is inside is.
    pub covered: bool,
    /// It is listed as private and is no longer in the notes folder.
    pub gone: bool,
}

impl Private {
    /// What it is called in the list. One that has gone has its whole path.
    pub fn name(&self) -> String {
        match self.rel.file_name() {
            Some(name) if !self.gone => name.to_string_lossy().into_owned(),
            _ => note_path(&self.rel),
        }
    }

    /// What is said beside its name.
    pub fn about(&self) -> Option<&'static str> {
        if self.gone {
            Some(lang::settings::not_in_the_notes_folder_now())
        } else {
            self.covered.then(lang::settings::inside_a_private_folder)
        }
    }
}

/// Every folder in the notes folder: those in the tree, and the links folder with its
/// collections, which is not in the tree while it holds only links.
pub fn folders_of(library: &Library, links: &str) -> Vec<PathBuf> {
    let all = |folders| {
        let all = Folder::all(folders).into_iter();
        all.map(|(folder, _)| folder.rel.clone())
    };
    let links = Path::new(links);
    let mut paths: Vec<PathBuf> = all(&library.folders).collect();
    if !library.links.is_empty() || !library.collections.is_empty() {
        paths.retain(|path| !path.starts_with(links));
        paths.push(links.to_path_buf());
        paths.extend(all(&library.collections));
    }
    paths
}

/// The folders that can be kept from assistants, of all those in the notes folder.
pub fn private_folders(folders: &[PathBuf], settings: &Settings) -> Vec<Private> {
    // The assistant's own folder is left out: kept from assistants, it would be no use to
    // them.
    let own = Path::new(settings.ai_folder());
    let mut rows: Vec<Private> = folders
        .iter()
        .filter(|rel| !rel.starts_with(own))
        .map(|rel| {
            let private = settings.ai_private_folders.contains(rel);
            Private {
                rel: rel.clone(),
                depth: rel.components().count().saturating_sub(1),
                private,
                covered: !private && settings.is_private(rel),
                gone: false,
            }
        })
        .collect();
    // One that was made private and has since gone can still be let go of.
    let gone = settings.ai_private_folders.iter();
    rows.extend(
        gone.filter(|rel| !folders.contains(rel))
            .map(|rel| Private {
                rel: rel.clone(),
                depth: 0,
                private: true,
                covered: false,
                gone: true,
            }),
    );
    rows
}

/// A note as Settings names it: its path inside the notes folder, without the `.md`.
pub fn note_name(rel: &Path) -> String {
    note_path(&rel.with_extension(""))
}

/// A path inside the notes folder, written with `/` whatever the system uses.
pub fn note_path(rel: &Path) -> String {
    let parts = rel.components();
    let parts = parts.map(|part| part.as_os_str().to_string_lossy());
    parts.collect::<Vec<_>>().join("/")
}

/// A reason as it is given, which starts in lower case, as a sentence of its own.
pub fn sentence(reason: &str) -> String {
    let mut letters = reason.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_written_by_hand_is_offered_too() {
        assert_eq!(aheads(10), remind::AHEAD);
        assert_eq!(aheads(20), [0, 5, 10, 15, 20, 30, 60]);
        let times = reminder_times((9, 15));
        assert_eq!(times.len(), 18);
        assert!(times.is_sorted() && times.contains(&(9, 15)));
    }

    #[test]
    fn a_folder_in_a_private_one_is_private_with_it() {
        let settings = Settings {
            ai_private_folders: vec!["Home".into(), "Gone".into()],
            ..Settings::default()
        };
        let folders = ["AI", "Home", "Home/Money", "Work"].map(PathBuf::from);
        let rows = private_folders(&folders, &settings);
        let said: Vec<_> = rows
            .iter()
            .map(|row| (row.name(), row.depth, row.private, row.about()))
            .collect();
        assert_eq!(
            said,
            [
                ("Home".to_owned(), 0, true, None),
                (
                    "Money".to_owned(),
                    1,
                    false,
                    Some("Inside a private folder")
                ),
                ("Work".to_owned(), 0, false, None),
                (
                    "Gone".to_owned(),
                    0,
                    true,
                    Some("Not in the notes folder now")
                ),
            ]
        );
    }

    #[test]
    fn a_note_is_named_by_its_path_without_the_extension() {
        assert_eq!(note_name(Path::new("Work/Plan.md")), "Work/Plan");
        assert_eq!(note_name(Path::new("v1.2 notes.md")), "v1.2 notes");
    }

    #[test]
    fn a_reason_starts_with_a_capital() {
        assert_eq!(sentence("a name is needed"), "A name is needed");
        assert_eq!(sentence(""), "");
    }
}

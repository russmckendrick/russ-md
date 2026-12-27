//! What has happened to a note, as the History tab lists it: its versions, what the
//! assistants say they changed, and when it was made (the plan, section 3.25).

use crate::lang;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::activity::{self, Change};
use crate::history::{By, Version};

/// How far apart a version and an assistant's change can be and still be one change: the
/// list of changes keeps whole seconds.
const SAME_CHANGE: i64 = 3000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    /// The note as it is.
    Now,
    /// A change that has the version from before it.
    Changed {
        /// The version from before it.
        id: String,
        /// The version after it. `None` when that is the note as it is.
        next: Option<String>,
        by: By,
        /// How many of the changes listed came after it.
        later: usize,
    },
    /// A change an assistant made with no version from before it: a move, or one from
    /// when none were kept.
    Assisted {
        name: String,
        change: Change,
    },
    Created,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub at: Option<SystemTime>,
    pub what: What,
}

/// The rows, the latest first. `versions` and `changes` are newest first too.
///
/// `settled` says that the note holds what its newest version does: the version was kept
/// as the user left the note, and is no change of its own.
pub fn rows(
    versions: &[Version],
    settled: bool,
    changes: &[activity::Entry],
    created: Option<SystemTime>,
    modified: Option<SystemTime>,
) -> Vec<Row> {
    let mut dated: Vec<(i64, What)> = Vec::new();
    let mut later = 0;
    for (index, version) in versions.iter().enumerate() {
        if index == 0 && settled && version.by.is_none() {
            continue;
        }
        let what = What::Changed {
            id: version.id.clone(),
            next: index.checked_sub(1).map(|next| versions[next].id.clone()),
            by: version.by.clone().unwrap_or(By::Outside),
            later,
        };
        dated.push((version.at, what));
        later += 1;
    }
    let mut unpaired: Vec<i64> = versions
        .iter()
        .filter(|version| matches!(version.by, Some(By::Assistant { .. })))
        .map(|version| version.at)
        .collect();
    let mut made_by_assistant = false;
    for entry in changes {
        made_by_assistant |= entry.change == Change::Created;
        let at = entry.at.saturating_mul(1000);
        let pair = unpaired
            .iter()
            .position(|version| (version - at).abs() <= SAME_CHANGE);
        if let Some(pair) = pair
            && entry.change != Change::Moved
        {
            unpaired.remove(pair);
            continue;
        }
        let what = What::Assisted {
            name: entry.assistant.clone(),
            change: entry.change,
        };
        dated.push((at, what));
    }
    // A stable sort, so that changes of the same moment stay in the order they were in.
    dated.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    let mut rows = vec![Row {
        at: modified,
        what: What::Now,
    }];
    rows.extend(dated.into_iter().map(|(at, what)| {
        Row {
            at: u64::try_from(at)
                .ok()
                .and_then(|at| UNIX_EPOCH.checked_add(Duration::from_millis(at))),
            what,
        }
    }));
    if !made_by_assistant && created.is_some() {
        rows.push(Row {
            at: created,
            what: What::Created,
        });
    }
    rows
}

/// What a change was, as its row says it.
pub fn said(by: &By) -> String {
    match by {
        By::You => lang::history::you_edited().into(),
        By::Restore => lang::history::you_restored_a_version().into(),
        By::Mine => lang::history::you_used_your_version().into(),
        By::Tag => lang::history::you_changed_a_tag().into(),
        By::Links => lang::history::links_were_updated().into(),
        By::Outside => lang::history::changed_by_another_app().into(),
        By::Assistant { name, change } => format!("{name} {}", change.to_this_note()),
    }
}

/// The same where there is little room.
pub fn said_shortly(by: &By) -> String {
    match by {
        By::Restore => lang::history::you_restored().into(),
        By::Links => lang::history::links_updated().into(),
        By::Outside => lang::history::another_app().into(),
        By::Assistant { name, .. } => name.clone(),
        by => said(by),
    }
}

/// What the version from before the change is.
pub fn before(by: &By) -> String {
    match by {
        By::You => lang::history::before_your_edit().into(),
        By::Restore => lang::history::before_you_restored_a_version().into(),
        By::Mine => lang::history::before_you_used_your_version().into(),
        By::Tag => lang::history::before_you_changed_a_tag().into(),
        By::Links => lang::history::before_links_were_updated().into(),
        By::Outside => lang::history::before_another_apps_change().into(),
        By::Assistant { name, .. } => lang::history::before_s_change(name),
    }
}

/// What restoring the version from before a change does to the changes after it.
pub fn undoes(later: usize) -> String {
    match later {
        0 => lang::history::this_is_the_latest_change().into(),
        1 => lang::history::restoring_also_undoes_1_later_change().into(),
        _ => lang::history::restoring_also_undoes_later_changes(later),
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::*;
    use crate::history::History;

    fn entry(at: i64, change: Change) -> activity::Entry {
        activity::Entry {
            at,
            assistant: "Claude".into(),
            change,
            note: PathBuf::from("Plan.md"),
            from: None,
        }
    }

    fn told(rows: &[Row]) -> Vec<String> {
        rows.iter()
            .map(|row| match &row.what {
                What::Now => "now".into(),
                What::Created => "created".into(),
                What::Assisted { name, change } => format!("({name} {})", change.to_this_note()),
                What::Changed {
                    by, next, later, ..
                } => format!(
                    "{}, {later} later{}",
                    said(by),
                    if next.is_none() { ", latest" } else { "" }
                ),
            })
            .collect()
    }

    #[test]
    fn an_assistants_change_and_the_version_before_it_are_one_row() -> crate::Result<()> {
        let dir = tempfile::tempdir()
            .map_err(|e| crate::Error::io("create", Path::new("a temporary folder"), e))?;
        let history = History::new(dir.path(), Path::new("/notes"));
        let rel = Path::new("Plan.md");
        let by = By::Assistant {
            name: "Claude".into(),
            change: Change::Replaced,
        };
        history.keep(rel, "one", Some(By::You))?;
        history.keep(rel, "two", Some(by))?;
        let versions = history.versions(rel)?;
        let at = versions[0].at / 1000;
        let changes = [
            entry(at, Change::Replaced),
            entry(at, Change::Moved),
            entry(at - 9000, Change::Appended),
        ];
        let now = Some(SystemTime::now());
        let rows = rows(&versions, false, &changes, now, now);
        let told = told(&rows);
        assert_eq!(told[0], "now");
        assert!(told.contains(&"Claude changed some text, 0 later, latest".into()));
        assert!(told.contains(&"You edited, 1 later".into()));
        assert!(told.contains(&"(Claude moved this note)".into()));
        assert!(told.contains(&"(Claude added to this note)".into()));
        assert_eq!(told.last().map(String::as_str), Some("created"));
        assert_eq!(told.len(), 6);
        Ok(())
    }

    #[test]
    fn a_version_kept_as_the_note_was_left_is_no_change_until_something_changes_it()
    -> crate::Result<()> {
        let dir = tempfile::tempdir()
            .map_err(|e| crate::Error::io("create", Path::new("a temporary folder"), e))?;
        let history = History::new(dir.path(), Path::new("/notes"));
        let rel = Path::new("Plan.md");
        history.keep(rel, "one", Some(By::You))?;
        history.keep(rel, "two", None)?;
        let versions = history.versions(rel)?;
        let settled = rows(&versions, true, &[], None, None);
        assert_eq!(told(&settled), ["now", "You edited, 0 later"]);
        let changed = rows(&versions, false, &[], None, None);
        assert_eq!(
            told(&changed),
            [
                "now",
                "Changed by another app, 0 later, latest",
                "You edited, 1 later"
            ]
        );
        Ok(())
    }

    #[test]
    fn a_note_an_assistant_made_is_not_said_to_have_been_created_twice() {
        let rows = rows(
            &[],
            false,
            &[entry(1_700_000_000, Change::Created)],
            Some(UNIX_EPOCH),
            None,
        );
        assert_eq!(told(&rows), ["now", "(Claude created this note)"]);
    }
}

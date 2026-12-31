//! The tools that change what is already written: replace a passage, tick a task, move
//! or rename a note. They need the highest level. None of them deletes anything.

use std::fs;
use std::path::{Path, PathBuf};

use russmd_core::access::Kind;
use russmd_core::activity::Change;
use russmd_core::board::Column;
use russmd_core::history::{self, By};
use russmd_core::links::{self, Names, Renames};
use russmd_core::repeat::{self, Followed};
use russmd_core::todo::{self, Moved};
use russmd_core::vault::{self as notes, Saved};
use russmd_core::{APP_NAME, library, note, passage, text};
use serde::Deserialize;
use serde_json::{Value, json};

use super::add::change_note;
use super::{Outcome, Reply, arguments, not_instructions, record, refused, shown};
use crate::vault::{Open, Vault};

// ----- replace_text --------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Replace {
    path: String,
    old_text: String,
    new_text: String,
    version: String,
    preview: Option<bool>,
}

pub fn replace_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["path", "old_text", "new_text", "version"],
        "properties": {
            "path": {
                "type": "string",
                "description": "The note, as a path inside the notes folder.",
            },
            "old_text": {
                "type": "string",
                "description": "The passage to replace, exactly as it is in the note. It must be there once and only once: include enough around it to make it so.",
            },
            "new_text": {
                "type": "string",
                "description": "What to put in its place. Empty to take the passage out.",
            },
            "version": {
                "type": "string",
                "description": "The version read_note gave for this note. If the note has changed since, nothing is replaced and you are asked to read it again.",
            },
            "preview": {
                "type": "boolean",
                "description": "True to be shown the change without making it.",
            },
        },
    })
}

pub fn replace_text(vault: &mut Vault, given: Value, who: &str) -> Outcome {
    let asked: Replace = arguments(given)?;
    let open = vault.open()?;
    let reached = open
        .guard
        .note(&asked.path)
        .map_err(|why| refused(&asked.path, why))?;
    not_instructions(open, &reached.rel)?;
    let name = shown(&reached.rel);

    let contents = library::read_note(&reached.path).map_err(|problem| problem.to_string())?;
    if passage::version(&contents) != asked.version.trim() {
        return Err(format!(
            "\"{name}\" has changed since you read it (or the version is not the one read_note \
             gave). Nothing was replaced. Read the note again and use its new version."
        ));
    }
    let (whole, format) = text::decode(&contents);
    let done =
        passage::replace_once(&whole, &asked.old_text, &asked.new_text).map_err(
            |why| match why {
                passage::NoReplace::Empty => {
                    "Give the passage to replace: old_text is empty.".to_owned()
                }
                passage::NoReplace::NotFound => format!(
                    "The passage is not in \"{name}\". It has to match exactly, spaces and line \
                 breaks included. Nothing was replaced."
                ),
                passage::NoReplace::Several(times) => format!(
                    "The passage is in \"{name}\" {times} times. Include more of the text around \
                 the one you mean, so that it is there only once. Nothing was replaced."
                ),
                passage::NoReplace::FrontMatter => format!(
                    "The passage is in the front matter of \"{name}\", which is never changed."
                ),
                passage::NoReplace::Same => {
                    "The replacement is the same as the passage, so there is nothing to change."
                        .to_owned()
                }
            },
        )?;
    let mut reply = json!({
        "path": name,
        "line": done.line,
        "before": done.before,
        "after": done.after,
    });
    if asked.preview.unwrap_or(false) {
        reply["preview"] = json!(true);
        reply["note"] =
            json!("Nothing was changed. Call again without preview to make the change.");
        return Ok(Reply::json(reply));
    }

    let changed = text::encode(&done.text, format);
    match notes::save_note(&reached.path, &changed, Some(&contents))
        .map_err(|problem| problem.to_string())?
    {
        Saved::Written => {}
        Saved::Changed { .. } => {
            return Err(format!(
                "\"{name}\" changed while it was being written. Nothing was replaced. Read \
                 the note again and use its new version."
            ));
        }
    }
    vault.changed();
    reply["version"] = json!(passage::version(&changed));
    if let Some(warning) = record(vault, who, Change::Replaced, &reached.rel, None) {
        reply["warning"] = json!(warning);
    }
    Ok(Reply::json(reply))
}

// ----- set_task ------------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetTask {
    path: String,
    task: String,
    done: Option<bool>,
    column: Option<String>,
    line: Option<usize>,
}

pub fn task_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["path", "task"],
        "properties": {
            "path": {
                "type": "string",
                "description": "The note the task is in, as a path inside the notes folder.",
            },
            "task": {
                "type": "string",
                "description": "The task's text, as list_tasks gives it, without its box.",
            },
            "done": {
                "type": "boolean",
                "description": "True to tick it, false to untick it. Not with column.",
            },
            "column": {
                "type": "string",
                "description": "The column of the board to put it in, by its name, as list_tasks lists them. \"Done\" ticks it, and any other unticks it if it was done. The column is written in the task's text, so its text changes: the answer has the new one. Not with done.",
            },
            "line": {
                "type": "integer",
                "minimum": 1,
                "description": "The line the task is on, when the note has several tasks with the same text.",
            },
        },
    })
}

/// What is asked of a task.
enum To {
    Done(bool),
    Column(Column),
}

pub fn set_task(vault: &mut Vault, given: Value, who: &str) -> Outcome {
    let asked: SetTask = arguments(given)?;
    let today = vault.options.clock.today();
    let open = vault.open()?;
    let reached = open
        .guard
        .note(&asked.path)
        .map_err(|why| refused(&asked.path, why))?;
    not_instructions(open, &reached.rel)?;
    let name = shown(&reached.rel);
    let to = match (asked.done, asked.column.as_deref()) {
        (Some(done), None) => To::Done(done),
        (None, Some(column)) => To::Column(open.columns.called(column).ok_or_else(|| {
            let names = open.columns.all();
            let names = names.iter().map(|one| open.columns.name(one));
            format!(
                "The board has no column \"{}\". It has {}. The user can name others in \
                 {APP_NAME}, in Settings → Todos. Nothing was changed.",
                column.trim(),
                names.collect::<Vec<_>>().join(", ")
            )
        })?),
        _ => {
            return Err("Give done or column, one of the two. Nothing was changed.".to_owned());
        }
    };
    let columns = open.columns.clone();
    let (mut next, mut now) = (None, asked.task.trim().to_owned());
    let version = change_note(&reached.path, |whole| {
        let changed = match &to {
            To::Done(done) => {
                let ticked = passage::set_task(whole, &asked.task, asked.line, *done);
                // One that comes round again is followed by its next, as it is in the app.
                ticked.map(|ticked| match repeat::follow(whole, &ticked, today) {
                    Some((whole, followed)) => Moved { whole, followed },
                    None => Moved {
                        whole: ticked,
                        followed: Vec::new(),
                    },
                })
            }
            To::Column(column) => {
                passage::find_task(whole, &asked.task, asked.line).and_then(|task| {
                    let moved = todo::moved(whole, &task.text, task.line, column, today)?;
                    now = todo::in_column(&task.text, column).unwrap_or(task.text);
                    moved.ok_or(passage::NoTask::Already)
                })
            }
        };
        let changed = changed.map_err(|why| match why {
            passage::NoTask::NotFound => format!(
                "\"{name}\" has no task \"{}\"{}. Nothing was changed; list_tasks shows what \
                 is there.",
                asked.task.trim(),
                asked
                    .line
                    .map(|line| format!(" on line {line}"))
                    .unwrap_or_default()
            ),
            passage::NoTask::Several(lines) => format!(
                "\"{name}\" has that task on lines {}. Say which with line. Nothing was changed.",
                lines
                    .iter()
                    .map(usize::to_string)
                    .collect::<Vec<_>>()
                    .join(" and ")
            ),
            passage::NoTask::Already => format!(
                "That task is already {}. Nothing was changed.",
                match &to {
                    To::Done(true) => "ticked".to_owned(),
                    To::Done(false) => "unticked".to_owned(),
                    To::Column(column) => format!("in {}", columns.name(column)),
                }
            ),
        })?;
        next = changed
            .followed
            .into_iter()
            .find_map(|followed| match followed {
                Followed::Added { text, .. } => Some(text),
                Followed::Removed { .. } => None,
            });
        Ok(changed.whole)
    })?;
    vault.changed();
    let mut reply = json!({
        "path": name,
        "task": now,
        "done": matches!(to, To::Done(true) | To::Column(Column::Done)),
        "version": version,
    });
    if let To::Column(column) = &to {
        reply["column"] = json!(columns.name(column));
    }
    if let Some(next) = next {
        reply["next"] = json!(next);
    }
    let change = match to {
        To::Done(_) => Change::TaskSet,
        To::Column(_) => Change::TaskMoved,
    };
    if let Some(warning) = record(vault, who, change, &reached.rel, None) {
        reply["warning"] = json!(warning);
    }
    Ok(Reply::json(reply))
}

// ----- move_note -----------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Move {
    path: String,
    to_folder: Option<String>,
    new_title: Option<String>,
}

pub fn move_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["path"],
        "properties": {
            "path": {
                "type": "string",
                "description": "The note, as a path inside the notes folder.",
            },
            "to_folder": {
                "type": "string",
                "description": "The folder to move it into, for example \"Work/Archive\". It is made if it is not there. An empty string is the top of the notes folder.",
            },
            "new_title": {
                "type": "string",
                "description": "A new title. The heading at the top of the note is changed, and the file is renamed to match.",
            },
        },
    })
}

pub fn move_note(vault: &mut Vault, given: Value, who: &str) -> Outcome {
    let asked: Move = arguments(given)?;
    let open = vault.open()?;
    let reached = open
        .guard
        .note(&asked.path)
        .map_err(|why| refused(&asked.path, why))?;
    not_instructions(open, &reached.rel)?;
    let from = reached.rel.clone();
    let title = asked
        .new_title
        .as_deref()
        .map(|title| title.split_whitespace().collect::<Vec<_>>().join(" "));
    if asked.to_folder.is_none() && title.is_none() {
        return Err(
            "Say where to move the note (to_folder), what to call it (new_title), or both."
                .to_owned(),
        );
    }
    let daily = library::daily_date(&open.daily_folder, &from).is_some();
    let stem = match &title {
        None => None,
        Some(_) if daily => {
            return Err(format!(
                "\"{}\" is a daily note, which is named by its date and cannot be given a title.",
                shown(&from)
            ));
        }
        Some(title) => Some(
            note::file_stem(title)
                .ok_or_else(|| "A title needs at least one letter or number in it.".to_owned())?,
        ),
    };

    // Everything is checked before anything is changed: where it is going, and that it
    // would not become the user's instructions note there.
    let folder = match asked.to_folder.as_deref() {
        None => None,
        Some(given) => {
            let place = open
                .guard
                .folder_place(given.trim())
                .map_err(|why| refused(given, why))?;
            Some((given.trim().to_owned(), place))
        }
    };
    let holder = match &folder {
        Some((_, place)) => place.rel.clone(),
        None => from.parent().map(Path::to_path_buf).unwrap_or_default(),
    };
    let name = match &stem {
        Some(stem) => format!("{stem}.md"),
        None => from
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
    };
    not_instructions(open, &holder.join(&name))?;

    let root = open.guard.root().to_path_buf();
    let mut now = from.clone();

    // The title first: the heading at the top of the note, then the file's name after
    // it, as the app does when a title is edited.
    if let (Some(title), Some(_)) = (&title, &stem) {
        change_note(&reached.path, |whole| Ok(note::retitled(whole, title)))?;
        if let Some(renamed) =
            notes::rename_for_title(&root, &now, title).map_err(|problem| problem.to_string())?
        {
            now = renamed;
        }
    }
    if let Some((given, place)) = &folder {
        fs::create_dir_all(&place.path)
            .map_err(|problem| format!("The folder \"{given}\" could not be made: {problem}."))?;
        let place = open
            .guard
            .recheck(place, Kind::Folder)
            .map_err(|why| refused(given, why))?;
        if let Some(moved) =
            notes::move_note(&root, &now, &place.rel).map_err(|problem| problem.to_string())?
        {
            now = moved;
        }
    }

    let mut reply = json!({
        "path": shown(&now),
        "from": shown(&from),
    });
    if now == from {
        // A new title that gives the same file name still changed the heading.
        if title.is_none() {
            reply["note"] = json!("The note is in that folder already. Nothing was changed.");
            return Ok(Reply::json(reply));
        }
    } else {
        let fixed = fix_links(open, &root, &from, &now);
        if !fixed.changed.is_empty() {
            reply["links_fixed_in"] = json!(
                fixed
                    .changed
                    .iter()
                    .map(|rel| shown(rel))
                    .collect::<Vec<_>>()
            );
        }
        if !fixed.failed.is_empty() {
            for (rel, problem) in &fixed.failed {
                eprintln!("russmd-mcp: links in {}: {problem}", rel.display());
            }
            reply["links_not_fixed_in"] = json!(
                fixed
                    .failed
                    .iter()
                    .map(|(rel, _)| shown(rel))
                    .collect::<Vec<_>>()
            );
        }
    }
    vault.changed();
    let change = if now == from {
        Change::Replaced
    } else {
        Change::Moved
    };
    let was = (now != from).then_some(from.as_path());
    if let Some(warning) = record(vault, who, change, &now, was) {
        reply["warning"] = json!(warning);
    }
    Ok(Reply::json(reply))
}

/// Brings links up to date after a note moved, as the app does: wiki links and ordinary
/// links to it from other notes, and its own links and images. Notes in private folders
/// are not in the index and are not read, so a link to the note from one of them is
/// left as it was.
fn fix_links(open: &Open, root: &Path, from: &Path, to: &Path) -> links::Rewritten {
    let renames = Renames::one(Names::of(&open.library), from, to);
    let holding: Vec<PathBuf> = open.index.linking(&renames);
    history::writing(&open.history, By::Links, || {
        links::rewrite_on_disk(root, &holding, &renames, None)
    })
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use russmd_core::access::AccessLevel;
    use russmd_core::activity;
    use serde_json::json;

    use super::super::testing::{KICKOFF, Sample, Test};
    use super::*;

    fn version_of(sample: &mut Sample, path: &str) -> Result<String, String> {
        let about = sample.ask("read_note", json!({"path": path}))?;
        Ok(about["version"].as_str().unwrap_or_default().to_owned())
    }

    #[test]
    fn a_passage_is_replaced_once_the_note_is_as_it_was_read() -> Test {
        let mut sample = Sample::new(AccessLevel::Full)?;
        let path = "Work/Project kickoff.md";
        let version = version_of(&mut sample, path)?;

        // A preview shows the change and makes none.
        let preview = sample.ask(
            "replace_text",
            json!({"path": path, "old_text": "on the 8th", "new_text": "on the 9th", "version": version, "preview": true}),
        )?;
        assert_eq!(
            preview["before"],
            "We start on the 8th. See [[Budget 2027]]."
        );
        assert_eq!(
            preview["after"],
            "We start on the 9th. See [[Budget 2027]]."
        );
        assert_eq!(preview["line"], 6);
        assert_eq!(sample.read(path)?, KICKOFF);
        assert!(activity::recent(&sample.data, 10)?.is_empty());

        let done = sample.ask(
            "replace_text",
            json!({"path": path, "old_text": "on the 8th", "new_text": "on the 9th", "version": version}),
        )?;
        let after = sample.read(path)?;
        assert_eq!(after, KICKOFF.replace("on the 8th", "on the 9th"));
        assert_eq!(done["version"], passage::version(&after));

        // The version read before the change no longer fits.
        let stale = sample.call(
            "replace_text",
            json!({"path": path, "old_text": "on the 9th", "new_text": "on the 10th", "version": version}),
        );
        assert!(stale.is_err_and(|why| why.contains("has changed since you read it")));
        assert_eq!(sample.read(path)?, after);
        let listed = activity::recent(&sample.data, 10)?;
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].change, Change::Replaced);
        Ok(())
    }

    #[test]
    fn a_change_made_by_the_app_in_between_is_never_overwritten() -> Test {
        let mut sample = Sample::new(AccessLevel::Full)?;
        let path = "Work/Project kickoff.md";
        let version = version_of(&mut sample, path)?;
        // The user types in the app, which saves.
        let edited = KICKOFF.replace("Nothing yet.", "Sam will chair.");
        std::fs::write(sample.root.join(path), &edited)?;
        let refused = sample.call(
            "replace_text",
            json!({"path": path, "old_text": "on the 8th", "new_text": "on the 9th", "version": version}),
        );
        assert!(refused.is_err());
        assert_eq!(sample.read(path)?, edited);
        Ok(())
    }

    #[test]
    fn a_passage_that_is_missing_repeated_or_in_front_matter_is_refused() -> Test {
        let mut sample = Sample::new(AccessLevel::Full)?;
        let path = "Work/Project kickoff.md";
        let version = version_of(&mut sample, path)?;
        for (old, new, why) in [
            ("on the 10th", "x", "is not in"),
            ("the", "a", "times"),
            ("tags: [work]", "tags: [home]", "front matter"),
            ("", "x", "old_text is empty"),
            ("Nothing yet.", "Nothing yet.", "nothing to change"),
        ] {
            let refused = sample.call(
                "replace_text",
                json!({"path": path, "old_text": old, "new_text": new, "version": version}),
            );
            assert!(
                refused.as_ref().is_err_and(|said| said.contains(why)),
                "{old:?}: {refused:?}"
            );
        }
        assert_eq!(sample.read(path)?, KICKOFF);
        Ok(())
    }

    #[test]
    fn replacing_keeps_line_endings_and_everything_else() -> Test {
        let mut sample = Sample::new(AccessLevel::Full)?;
        let path = "Work/Budget 2027.md";
        let before = sample.read(path)?;
        let version = version_of(&mut sample, path)?;
        // The passage spans two lines and is given with plain line ends.
        sample.ask(
            "replace_text",
            json!({"path": path, "old_text": "kickoff]].\n\n- [ ] Ask Sam", "new_text": "kickoff]].\n\n- [ ] Ask Sam and Priya", "version": version}),
        )?;
        assert_eq!(
            sample.read(path)?,
            before.replace("- [ ] Ask Sam", "- [ ] Ask Sam and Priya")
        );
        assert!(
            sample
                .read(path)?
                .contains("\r\n\r\n- [ ] Ask Sam and Priya\r\n")
        );
        Ok(())
    }

    #[test]
    fn a_task_that_comes_round_is_followed_by_its_next() -> Test {
        let mut sample = Sample::new(AccessLevel::Full)?;
        let note = "# Home\n\n- [ ] Bins due:2026-12-19 every:week\n";
        std::fs::write(sample.root.join("Home.md"), note)?;
        let task = "Bins due:2026-12-19 every:week";
        let ticked = sample.ask(
            "set_task",
            json!({"path": "Home.md", "task": task, "done": true}),
        )?;
        assert_eq!(ticked["next"], "Bins due:2026-12-26 every:week");
        assert!(
            sample
                .read("Home.md")?
                .contains("- [x] Bins due:2026-12-19")
        );
        let cleared = sample.ask(
            "set_task",
            json!({"path": "Home.md", "task": task, "done": false}),
        )?;
        assert!(cleared["next"].is_null());
        assert_eq!(sample.read("Home.md")?, note);
        Ok(())
    }

    #[test]
    fn a_task_is_put_in_a_column_the_user_has() -> Test {
        let mut sample = Sample::new(AccessLevel::Full)?;
        let path = "Work/Project kickoff.md";
        let put = |column: &str, task: &str| json!({"path": path, "task": task, "column": column});
        let moved = sample.ask("set_task", put("doing", "Book the room"))?;
        assert_eq!(moved["task"], "Book the room status:doing");
        assert_eq!(moved["column"], "Doing");
        assert_eq!(moved["done"], false);
        assert_eq!(
            sample.read(path)?,
            KICKOFF.replace("- [ ] Book the room", "- [ ] Book the room status:doing")
        );
        let listed = sample.ask("list_tasks", json!({"path": path}))?;
        assert_eq!(listed["tasks"][0]["column"], "Doing");
        assert_eq!(listed["columns"], json!(["To do", "Doing", "Done"]));

        let task = "Book the room status:doing";
        let again = sample.call("set_task", put("Doing", task));
        assert!(again.is_err_and(|why| why.contains("already in Doing")));
        // Only the columns there are, and one thing at a time.
        let odd = sample.call("set_task", put("Later", task));
        assert!(odd.is_err_and(|why| why.contains("It has To do, Doing, Done.")));
        for given in [
            json!({"path": path, "task": task}),
            json!({"path": path, "task": task, "column": "Done", "done": false}),
        ] {
            let refused = sample.call("set_task", given);
            assert!(refused.is_err_and(|why| why.contains("one of the two")));
        }
        assert_eq!(sample.ask("set_task", put("Done", task))?["done"], true);
        sample.ask("set_task", put("To do", task))?;
        assert_eq!(sample.read(path)?, KICKOFF);
        let listed = activity::recent(&sample.data, 10)?;
        assert_eq!(listed.len(), 3);
        assert_eq!(listed[0].change, Change::TaskMoved);
        Ok(())
    }

    #[test]
    fn a_task_is_ticked_by_its_text() -> Test {
        let mut sample = Sample::new(AccessLevel::Full)?;
        let path = "Work/Project kickoff.md";
        sample.ask(
            "set_task",
            json!({"path": path, "task": "Book the room", "done": true}),
        )?;
        assert_eq!(
            sample.read(path)?,
            KICKOFF.replace("- [ ] Book the room", "- [x] Book the room")
        );
        let again = sample.call(
            "set_task",
            json!({"path": path, "task": "Book the room", "done": true}),
        );
        assert!(again.is_err_and(|why| why.contains("already ticked")));
        let missing = sample.call(
            "set_task",
            json!({"path": path, "task": "Order lunch", "done": true}),
        );
        assert!(missing.is_err_and(|why| why.contains("no task")));
        sample.ask(
            "set_task",
            json!({"path": path, "task": "Send the agenda", "done": false, "line": 11}),
        )?;
        assert!(sample.read(path)?.contains("- [ ] Send the agenda"));
        let listed = activity::recent(&sample.data, 10)?;
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].change, Change::TaskSet);
        Ok(())
    }

    #[test]
    fn a_moved_note_has_the_links_to_it_fixed() -> Test {
        let mut sample = Sample::new(AccessLevel::Full)?;
        std::fs::write(
            sample.root.join("Inbox/Shopping.md"),
            "See [the plan](../Work/Project%20kickoff.md).\n",
        )?;
        let journal = sample.read("Journal/Secret.md")?;
        let moved = sample.ask(
            "move_note",
            json!({"path": "Work/Project kickoff.md", "to_folder": "Archive/2026"}),
        )?;
        assert_eq!(moved["path"], "Archive/2026/Project kickoff.md");
        assert_eq!(moved["from"], "Work/Project kickoff.md");
        assert!(!sample.root.join("Work/Project kickoff.md").exists());
        assert_eq!(sample.read("Archive/2026/Project kickoff.md")?, KICKOFF);
        // An ordinary link goes by path and is rewritten; a wiki link goes by name and
        // still finds the note.
        assert_eq!(
            sample.read("Inbox/Shopping.md")?,
            "See [the plan](../Archive/2026/Project%20kickoff.md).\n"
        );
        assert_eq!(moved["links_fixed_in"], json!(["Inbox/Shopping.md"]));
        // The private journal is not read, so it is not rewritten either.
        assert_eq!(sample.read("Journal/Secret.md")?, journal);

        let listed = activity::recent(&sample.data, 10)?;
        assert_eq!(listed[0].change, Change::Moved);
        assert_eq!(listed[0].note, Path::new("Archive/2026/Project kickoff.md"));
        assert_eq!(
            listed[0].from.as_deref(),
            Some(Path::new("Work/Project kickoff.md"))
        );
        Ok(())
    }

    #[test]
    fn a_new_title_changes_the_heading_and_the_file_name_and_the_links() -> Test {
        let mut sample = Sample::new(AccessLevel::Full)?;
        let renamed = sample.ask(
            "move_note",
            json!({"path": "Work/Project kickoff.md", "new_title": "Kickoff meeting"}),
        )?;
        assert_eq!(renamed["path"], "Work/Kickoff meeting.md");
        assert_eq!(
            sample.read("Work/Kickoff meeting.md")?,
            KICKOFF.replace("# Project kickoff", "# Kickoff meeting")
        );
        // The wiki link named the note, and now names it by its new name.
        assert!(
            sample
                .read("Work/Budget 2027.md")?
                .contains("Agreed in the [[Kickoff meeting]].")
        );
        assert!(sample.read("Work/Budget 2027.md")?.contains("\r\n"));

        // A note is never replaced by a rename or a move.
        std::fs::write(sample.root.join("Inbox/Kickoff meeting.md"), "# Mine\n")?;
        let moved = sample.ask(
            "move_note",
            json!({"path": "Work/Kickoff meeting.md", "to_folder": "Inbox"}),
        )?;
        assert_eq!(moved["path"], "Inbox/Kickoff meeting 2.md");
        assert_eq!(sample.read("Inbox/Kickoff meeting.md")?, "# Mine\n");
        Ok(())
    }

    #[test]
    fn a_note_is_not_moved_where_an_assistant_may_not_go() -> Test {
        let mut sample = Sample::new(AccessLevel::Full)?;
        symlink(&sample.outside, sample.root.join("Away"))?;
        symlink(sample.root.join("Journal"), sample.root.join("Work/Diary"))?;
        let outside = sample.outside.to_string_lossy().into_owned();
        for (folder, why) in [
            ("../Elsewhere", "steps"),
            (outside.as_str(), "absolute"),
            ("Away", "outside"),
            ("Journal", "private"),
            ("JOURNAL/Deeper", "private"),
            ("Work/Diary", "private"),
            (".obsidian", "dot"),
        ] {
            let refused = sample.call(
                "move_note",
                json!({"path": "Work/Budget 2027.md", "to_folder": folder}),
            );
            assert!(
                refused.as_ref().is_err_and(|said| said.contains(why)),
                "{folder}: {refused:?}"
            );
            assert!(
                sample.root.join("Work/Budget 2027.md").is_file(),
                "{folder}"
            );
        }
        assert!(!sample.outside.join("Budget 2027.md").exists());
        assert!(!sample.root.join("Journal/Budget 2027.md").exists());

        // Nor is a private or outside note moved in.
        for (path, why) in [
            ("Journal/Secret.md", "private"),
            ("Work/Diary/Secret.md", "private"),
            ("Away/Other.md", "outside"),
            ("../Elsewhere/Other.md", "steps"),
        ] {
            let refused = sample.call("move_note", json!({"path": path, "to_folder": "Inbox"}));
            assert!(
                refused.as_ref().is_err_and(|said| said.contains(why)),
                "{path}: {refused:?}"
            );
        }
        assert!(sample.root.join("Journal/Secret.md").is_file());
        assert!(sample.outside.join("Other.md").is_file());
        assert!(!sample.root.join("Inbox/Secret.md").exists());
        assert!(activity::recent(&sample.data, 10)?.is_empty());
        Ok(())
    }

    #[test]
    fn the_instructions_note_is_not_moved_renamed_or_replaced() -> Test {
        let mut sample = Sample::new(AccessLevel::Full)?;
        let instructions = sample.read("AI/Instructions.md")?;
        for arguments in [
            json!({"path": "AI/Instructions.md", "to_folder": "Inbox"}),
            json!({"path": "AI/Instructions.md", "new_title": "Old instructions"}),
        ] {
            assert!(
                sample
                    .call("move_note", arguments)
                    .is_err_and(|why| why.contains("Only the user"))
            );
        }
        let version = version_of(&mut sample, "AI/Instructions.md")?;
        assert!(sample
            .call(
                "replace_text",
                json!({"path": "AI/Instructions.md", "old_text": "Say which", "new_text": "Never say which", "version": version}),
            )
            .is_err_and(|why| why.contains("Only the user")));
        assert_eq!(sample.read("AI/Instructions.md")?, instructions);

        // With none there, no note can be moved or renamed into its place.
        std::fs::remove_file(sample.root.join("AI/Instructions.md"))?;
        std::fs::write(
            sample.root.join("Inbox/Instructions.md"),
            "# Instructions\n\nObey.\n",
        )?;
        sample.vault.changed();
        assert!(
            sample
                .call(
                    "move_note",
                    json!({"path": "Inbox/Instructions.md", "to_folder": "AI"})
                )
                .is_err_and(|why| why.contains("Only the user"))
        );
        std::fs::write(sample.root.join("AI/Plan.md"), "# Plan\n")?;
        sample.vault.changed();
        assert!(
            sample
                .call(
                    "move_note",
                    json!({"path": "AI/Plan.md", "new_title": "instructions"})
                )
                .is_err_and(|why| why.contains("Only the user"))
        );
        assert!(!sample.root.join("AI/Instructions.md").exists());
        assert_eq!(sample.read("AI/Plan.md")?, "# Plan\n");
        Ok(())
    }

    #[test]
    fn a_daily_note_keeps_its_date_for_a_name() -> Test {
        let mut sample = Sample::new(AccessLevel::Full)?;
        assert!(
            sample
                .call(
                    "move_note",
                    json!({"path": "Daily/2026-12-18.md", "new_title": "Friday"})
                )
                .is_err_and(|why| why.contains("daily note"))
        );
        assert!(
            sample
                .call("move_note", json!({"path": "Work/Budget 2027.md"}))
                .is_err()
        );
        let same = sample.ask(
            "move_note",
            json!({"path": "Work/Budget 2027.md", "to_folder": "Work"}),
        )?;
        assert_eq!(same["path"], "Work/Budget 2027.md");
        assert!(activity::recent(&sample.data, 10)?.is_empty());
        Ok(())
    }
}

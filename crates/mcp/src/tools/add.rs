//! The tools that add and never alter: an entry in today's note, a new note, text at the
//! end of a note. Each is saved the way the app saves, and each is listed for the user.

use std::fs;
use std::path::Path;

use russmd_core::access::Kind;
use russmd_core::activity::Change;
use russmd_core::vault::{self as notes, Saved};
use russmd_core::{daily, due, library, link, note, passage, repeat, tags, text, todo};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Outcome, Reply, arguments, not_instructions, record, refused, shown};
use crate::vault::Vault;

/// How many times a note is read again and the text added again when something else
/// writes to it in between.
const TRIES: usize = 5;
/// The most a single call may add, in bytes. Far more than a note, far less than a disk.
const ADD_LIMIT: usize = 1024 * 1024;
/// How many names are tried for a new note before giving up.
const NAMES: u32 = 200;

fn within_limit(given: &str) -> Result<(), String> {
    if given.len() > ADD_LIMIT {
        Err(format!(
            "That is too much to add at once: {} bytes, where {ADD_LIMIT} is the most.",
            given.len()
        ))
    } else {
        Ok(())
    }
}

// ----- append_to_daily -----------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DailyEntry {
    text: String,
}

pub fn daily_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["text"],
        "properties": {
            "text": {
                "type": "string",
                "description": "What to add, as markdown. Do not write the time or a heading for the entry: one is added for you.",
            },
        },
    })
}

pub fn append_to_daily(vault: &mut Vault, given: Value, who: &str) -> Outcome {
    let asked: DailyEntry = arguments(given)?;
    within_limit(&asked.text)?;
    let when = vault.options.clock.now();
    let open = vault.open()?;
    if daily::captured(&asked.text).is_none() {
        return Err("There is nothing to add: the text is empty.".to_owned());
    }
    // The day's note is checked like any other path: the daily folder may be private,
    // or a link that leads out of the notes folder.
    let rel = daily::rel(&open.daily_folder, when.date);
    let given = shown(&rel);
    let place = open
        .guard
        .note_place(&given)
        .map_err(|why| refused(&given, why))?;
    let made = !place.exists;
    daily::capture_by(open.guard.root(), open.days(), when, &asked.text, Some(who))
        .map_err(|problem| problem.to_string())?;
    vault.changed();
    let warning = record(vault, who, Change::DailyEntry, &rel, None);
    let mut reply = json!({
        "path": given,
        "heading": daily::signed_entry_heading(when, who),
        "made_the_note": made,
    });
    if let Some(warning) = warning {
        reply["warning"] = json!(warning);
    }
    Ok(Reply::json(reply))
}

// ----- add_todo ------------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Todo {
    text: String,
    due: Option<String>,
}

pub fn todo_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["text"],
        "properties": {
            "text": {
                "type": "string",
                "description": "What is to be done, on one line, without a checkbox. It may end with a time, at:15:30, which reminds the user then, and with how often it comes round, such as every:day, every:weekday, every:friday, every:2-weeks or every:month.",
            },
            "due": {
                "type": "string",
                "description": "The day it is due: a date such as 2026-12-28, \"today\", \"tomorrow\", or the name of a day, which is the next one after today.",
            },
        },
    })
}

pub fn add_todo(vault: &mut Vault, given: Value, who: &str) -> Outcome {
    let asked: Todo = arguments(given)?;
    within_limit(&asked.text)?;
    let when = vault.options.clock.now();
    let open = vault.open()?;
    // One call is one todo, whatever lines it came in.
    let line = asked.text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut line = due::settle(&line, when.date);
    if let Some(given) = asked
        .due
        .as_deref()
        .map(str::trim)
        .filter(|day| !day.is_empty())
    {
        let day = due::day(given, when.date).ok_or_else(|| {
            format!(
                "\"{given}\" is not a day: use a date such as 2026-12-28, \"today\", \
                 \"tomorrow\" or the name of a day."
            )
        })?;
        if let Some(changed) = due::with(&line, Some(day)) {
            line = changed;
        }
    }
    let Some(text) = todo::items(&line).into_iter().next() else {
        return Err("There is nothing to add: the text is empty.".to_owned());
    };
    // As for an entry: the daily folder may be private, or lead out of the notes folder.
    let rel = daily::rel(&open.daily_folder, when.date);
    let given = shown(&rel);
    let place = open
        .guard
        .note_place(&given)
        .map_err(|why| refused(&given, why))?;
    let made = !place.exists;
    todo::add(open.guard.root(), open.days(), when.date, &line)
        .map_err(|problem| problem.to_string())?;
    vault.changed();
    let warning = record(vault, who, Change::Appended, &rel, None);
    let mut reply = json!({
        "path": given,
        "task": text,
        "due": due::date(&text).map(|date| date.to_string()),
        "at": due::time(&text).map(due::clock),
        "every": repeat::every(&text).map(repeat::Every::label),
        "made_the_note": made,
    });
    if let Some(warning) = warning {
        reply["warning"] = json!(warning);
    }
    Ok(Reply::json(reply))
}

// ----- save_link -----------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveLink {
    address: String,
    title: Option<String>,
    note: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    collection: Option<String>,
}

pub fn link_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["address"],
        "properties": {
            "address": {
                "type": "string",
                "description": "The page's address, beginning https:// or http://.",
            },
            "title": {
                "type": "string",
                "description": "The page's title. Without one the link is named after its address.",
            },
            "note": {
                "type": "string",
                "description": "Why it is worth keeping, or anything else to say about it, as markdown.",
            },
            "tags": {
                "type": "array",
                "items": { "type": "string" },
                "description": "Tags for it, such as \"reading\" or \"work/clients\". list_tags has those in use.",
            },
            "collection": {
                "type": "string",
                "description": "The collection it goes in, named as a path inside the links folder. It is made if it is not there. Without one the link is unsorted.",
            },
        },
    })
}

pub fn save_link(vault: &mut Vault, given: Value, who: &str) -> Outcome {
    let asked: SaveLink = arguments(given)?;
    let words = asked.note.as_deref().unwrap_or_default().trim();
    within_limit(words)?;
    let when = vault.options.clock.now();
    let open = vault.open()?;
    let address = link::address(&asked.address).map_err(|problem| problem.to_string())?;
    if let Some(saved) = link::already(&open.library.links, &address) {
        return Ok(Reply::json(json!({
            "path": shown(&saved.rel),
            "link": saved.page.address,
            "note": "This page is saved already, so nothing was changed.",
        })));
    }
    let mut names = Vec::new();
    for given in &asked.tags {
        let name = given.trim().trim_start_matches('#');
        if !tags::is_name(name) {
            return Err(format!(
                "\"{given}\" cannot be a tag: a tag is letters, numbers, \"-\", \"_\" and \
                 \"/\", with at least one letter."
            ));
        }
        names.push(name.to_owned());
    }
    let folder = match asked.collection.as_deref().map(str::trim) {
        Some(inside) if !inside.is_empty() => format!("{}/{inside}", open.links_folder),
        _ => open.links_folder.clone(),
    };
    let place = open
        .guard
        .folder_place(&folder)
        .map_err(|why| refused(&folder, why))?;
    if !place.rel.starts_with(&open.links_folder) {
        return Err(format!(
            "\"{folder}\" is not inside the links folder, \"{}\".",
            open.links_folder
        ));
    }
    fs::create_dir_all(&place.path)
        .map_err(|problem| format!("The folder \"{folder}\" could not be made: {problem}."))?;
    let place = open
        .guard
        .recheck(&place, Kind::Folder)
        .map_err(|why| refused(&folder, why))?;
    let new = link::New {
        address: address.clone(),
        title: asked.title.unwrap_or_default(),
        tags: names,
        words: words.to_owned(),
        ..link::New::default()
    };
    let rel = link::create(open.guard.root(), &place.rel, &new, when)
        .map_err(|problem| problem.to_string())?;
    vault.changed();
    let warning = record(vault, who, Change::Created, &rel, None);
    let mut reply = json!({ "path": shown(&rel), "link": address });
    if let Some(warning) = warning {
        reply["warning"] = json!(warning);
    }
    Ok(Reply::json(reply))
}

// ----- create_note ---------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Create {
    title: String,
    text: Option<String>,
    folder: Option<String>,
}

pub fn create_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["title"],
        "properties": {
            "title": {
                "type": "string",
                "description": "The note's title. It becomes the heading at the top of the note and the name of its file.",
            },
            "text": {
                "type": "string",
                "description": "The note's text, as markdown, without the title.",
            },
            "folder": {
                "type": "string",
                "description": "The folder to put it in, for example \"Work/Projects\". It is made if it is not there. Your own folder when not given.",
            },
        },
    })
}

pub fn create_note(vault: &mut Vault, given: Value, who: &str) -> Outcome {
    let asked: Create = arguments(given)?;
    let body = asked.text.as_deref().unwrap_or("");
    within_limit(body)?;
    let open = vault.open()?;
    let title = asked.title.split_whitespace().collect::<Vec<_>>().join(" ");
    let Some(stem) = note::file_stem(&title) else {
        return Err("A note needs a title with at least one letter or number in it.".to_owned());
    };
    let folder = match asked.folder.as_deref().map(str::trim) {
        Some(folder) if !folder.is_empty() => folder.to_owned(),
        _ => open.ai_folder.clone(),
    };
    let place = open
        .guard
        .folder_place(&folder)
        .map_err(|why| refused(&folder, why))?;
    fs::create_dir_all(&place.path)
        .map_err(|problem| format!("The folder \"{folder}\" could not be made: {problem}."))?;
    // Now that the folder is there, the disk says which folder it really is.
    let place = open
        .guard
        .recheck(&place, Kind::Folder)
        .map_err(|why| refused(&folder, why))?;

    let contents = new_note_text(&title, body);
    for number in 1..=NAMES {
        let name = if number == 1 {
            format!("{stem}.md")
        } else {
            format!("{stem} {number}.md")
        };
        let rel = place.rel.join(&name);
        not_instructions(open, &rel)?;
        let given = shown(&rel);
        let target = open
            .guard
            .note_place(&given)
            .map_err(|why| refused(&given, why))?;
        if target.exists {
            continue;
        }
        // Made only if nothing has that name: a note is never replaced.
        let made = russmd_core::fs::create_atomic(&target.path, contents.as_bytes())
            .map_err(|problem| problem.to_string())?;
        if !made {
            continue;
        }
        vault.changed();
        let warning = record(vault, who, Change::Created, &target.rel, None);
        let mut reply = json!({
            "path": shown(&target.rel),
            "title": title,
            "version": passage::version(&contents),
        });
        if number > 1 {
            reply["note"] = json!(
                "A note with that name was already there, so a number was added to this one's."
            );
        }
        if let Some(warning) = warning {
            reply["warning"] = json!(warning);
        }
        return Ok(Reply::json(reply));
    }
    Err(format!(
        "There are already {NAMES} notes called \"{stem}\" in \"{folder}\". Choose another title."
    ))
}

/// What a new note holds: its title as a heading, then the text. Text that brings its
/// own front matter or its own first heading is kept as it is.
fn new_note_text(title: &str, body: &str) -> String {
    let body = body.replace("\r\n", "\n").replace('\r', "\n");
    let body = body.trim_matches('\n').trim_end();
    if body.is_empty() {
        return format!("# {title}\n");
    }
    let own_start = passage::front_matter(&format!("{body}\n")).is_some() || body.starts_with("# ");
    if own_start {
        format!("{body}\n")
    } else {
        format!("# {title}\n\n{body}\n")
    }
}

// ----- append_to_note ------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Append {
    path: String,
    text: String,
    heading: Option<String>,
}

pub fn append_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["path", "text"],
        "properties": {
            "path": {
                "type": "string",
                "description": "The note, as a path inside the notes folder.",
            },
            "text": {
                "type": "string",
                "description": "What to add, as markdown.",
            },
            "heading": {
                "type": "string",
                "description": "Add it at the end of the section under this heading, not at the end of the note.",
            },
        },
    })
}

pub fn append_to_note(vault: &mut Vault, given: Value, who: &str) -> Outcome {
    let asked: Append = arguments(given)?;
    within_limit(&asked.text)?;
    let open = vault.open()?;
    let reached = open
        .guard
        .note(&asked.path)
        .map_err(|why| refused(&asked.path, why))?;
    not_instructions(open, &reached.rel)?;
    let version = change_note(&reached.path, |whole| match asked.heading.as_deref() {
        None => passage::append(whole, &asked.text)
            .ok_or_else(|| "There is nothing to add: the text is empty.".to_owned()),
        Some(heading) => {
            passage::append_to_section(whole, heading, &asked.text).map_err(|why| match why {
                passage::NoSection::Nothing => {
                    "There is nothing to add: the text is empty.".to_owned()
                }
                passage::NoSection::NoHeading => format!(
                    "\"{}\" has no heading \"{heading}\". Nothing was added.",
                    shown(&reached.rel)
                ),
            })
        }
    })?;
    vault.changed();
    let warning = record(vault, who, Change::Appended, &reached.rel, None);
    let mut reply = json!({
        "path": shown(&reached.rel),
        "version": version,
    });
    if let Some(warning) = warning {
        reply["warning"] = json!(warning);
    }
    Ok(Reply::json(reply))
}

/// Reads a note, changes its text and saves it, the way the app does: line endings and a
/// byte order mark come back as they were, the write is one rename, and it is made only
/// if the file still holds what was read. When something else wrote in between, the note
/// is read again and the change made again. Returns the version of what was saved.
pub(super) fn change_note(
    path: &Path,
    mut change: impl FnMut(&str) -> Result<String, String>,
) -> Result<String, String> {
    for _ in 0..TRIES {
        let contents = library::read_note(path).map_err(|problem| problem.to_string())?;
        let (whole, format) = text::decode(&contents);
        let changed = text::encode(&change(&whole)?, format);
        match notes::save_note(path, &changed, Some(&contents))
            .map_err(|problem| problem.to_string())?
        {
            Saved::Written => return Ok(passage::version(&changed)),
            Saved::Changed { .. } => {}
        }
    }
    Err(
        "The note kept changing while it was being written. Nothing was added; try again."
            .to_owned(),
    )
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use russmd_core::access::AccessLevel;
    use russmd_core::activity;
    use serde_json::json;

    use super::super::testing::{KICKOFF, Sample, Test};
    use super::*;

    #[test]
    fn an_entry_in_todays_note_is_signed_and_listed() -> Test {
        let mut sample = Sample::new(AccessLevel::Add)?;
        let first = sample.ask(
            "append_to_daily",
            json!({"text": "The start moved to the 8th."}),
        )?;
        assert_eq!(first["path"], "Daily/2026-12-19.md");
        assert_eq!(first["heading"], "## 14:32 · Claude");
        assert_eq!(first["made_the_note"], true);
        sample.ask(
            "append_to_daily",
            json!({"text": "\n\nAnd Sam agreed.\n\n"}),
        )?;
        assert_eq!(
            sample.read("Daily/2026-12-19.md")?,
            "# Saturday 19 December 2026\n\n## Todo\n\n## 14:32 · Claude\n\nThe start moved to the 8th.\n\n## 14:32 · Claude\n\nAnd Sam agreed.\n"
        );
        let listed = activity::recent(&sample.data, 10)?;
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].assistant, "Claude");
        assert_eq!(listed[0].change, Change::DailyEntry);
        assert_eq!(listed[0].note, Path::new("Daily/2026-12-19.md"));
        // The list is with the settings, and nothing but notes is in the notes folder.
        assert!(activity::file(&sample.data).is_file());
        assert!(!sample.root.join("activity.jsonl").exists());

        assert!(
            sample
                .call("append_to_daily", json!({"text": " \n "}))
                .is_err_and(|why| why.contains("empty"))
        );
        Ok(())
    }

    #[test]
    fn an_entry_is_not_written_through_a_link_that_leaves_the_folder() -> Test {
        let mut sample = Sample::new(AccessLevel::Add)?;
        std::fs::remove_file(sample.root.join("Daily/2026-12-18.md"))?;
        std::fs::remove_dir(sample.root.join("Daily"))?;
        symlink(&sample.outside, sample.root.join("Daily"))?;
        let refused = sample.call("append_to_daily", json!({"text": "Remember"}));
        assert!(refused.is_err_and(|why| why.contains("outside")));
        assert!(!sample.outside.join("2026-12-19.md").exists());
        assert!(activity::recent(&sample.data, 10)?.is_empty());
        Ok(())
    }

    #[test]
    fn a_todo_goes_in_todays_list_with_the_day_it_is_due() -> Test {
        let mut sample = Sample::new(AccessLevel::Add)?;
        // The day is a Saturday.
        let added = sample.ask(
            "add_todo",
            json!({"text": "- [ ] Call the\n plumber", "due": "monday"}),
        )?;
        assert_eq!(added["path"], "Daily/2026-12-19.md");
        assert_eq!(added["task"], "Call the plumber due:2026-12-21");
        assert_eq!(added["due"], "2026-12-21");
        assert_eq!(added["made_the_note"], true);
        sample.ask("add_todo", json!({"text": "Post the form due:tomorrow"}))?;
        assert_eq!(
            sample.read("Daily/2026-12-19.md")?,
            "# Saturday 19 December 2026\n\n## Todo\n\n- [ ] Post the form due:2026-12-20\n- [ ] Call the plumber due:2026-12-21\n"
        );
        let listed = sample.ask("list_tasks", json!({"path": "Daily/2026-12-19.md"}))?;
        assert_eq!(listed["tasks"][0]["due"], "2026-12-20");
        assert_eq!(activity::recent(&sample.data, 10)?.len(), 2);

        // A time and how often are in the text, and a day is found for them.
        let again = sample.ask("add_todo", json!({"text": "Bins at:8am every:monday"}))?;
        assert_eq!(again["task"], "Bins due:2026-12-21 at:08:00 every:monday");
        assert_eq!(again["at"], "08:00");
        assert_eq!(again["every"], "Every Monday");

        for (given, why) in [
            (json!({"text": " "}), "empty"),
            (json!({"text": "One", "due": "soon"}), "not a day"),
        ] {
            let refused = sample.call("add_todo", given);
            assert!(refused.is_err_and(|said| said.contains(why)));
        }
        Ok(())
    }

    #[test]
    fn a_daily_note_begins_from_the_template_unless_that_is_private() -> Test {
        let mut sample = Sample::new(AccessLevel::Add)?;
        let template = sample.root.join("Templates/Day.md");
        std::fs::create_dir_all(sample.root.join("Templates"))?;
        std::fs::write(&template, "# {{day}}\n\nSecret layout\n\n- [ ] Stretch\n")?;
        sample.set(|settings| {
            settings.daily_template = Some("Day.md".into());
            settings.ai_private_folders = vec!["Templates".into()];
        })?;
        sample.ask("add_todo", json!({"text": "One"}))?;
        assert!(!sample.read("Daily/2026-12-19.md")?.contains("Secret"));

        std::fs::remove_file(sample.root.join("Daily/2026-12-19.md"))?;
        sample.set(|settings| settings.ai_private_folders.clear())?;
        sample.ask("append_to_daily", json!({"text": "One"}))?;
        assert!(
            sample
                .read("Daily/2026-12-19.md")?
                .starts_with("# Saturday 19 December 2026\n\nSecret layout\n")
        );
        // The template's own box is not something to do; its copy in the note is.
        let paths = |listed: Value| listed.to_string().matches("Templates/Day.md").count();
        assert_eq!(paths(sample.ask("list_tasks", json!({}))?), 0);
        let asked = json!({"folder": "Templates"});
        assert_eq!(paths(sample.ask("list_tasks", asked)?), 1);
        Ok(())
    }

    #[test]
    fn a_daily_note_can_begin_from_a_ready_made_template_that_has_no_file() -> Test {
        let mut sample = Sample::new(AccessLevel::Add)?;
        sample.set(|settings| {
            settings.daily_template = Some("Meeting.md".into());
            settings.ai_private_folders = vec!["Templates".into()];
        })?;
        sample.ask("add_todo", json!({"text": "One"}))?;
        assert!(
            !sample
                .read("Daily/2026-12-19.md")?
                .contains("Who was there")
        );

        std::fs::remove_file(sample.root.join("Daily/2026-12-19.md"))?;
        sample.set(|settings| settings.ai_private_folders.clear())?;
        sample.ask("append_to_daily", json!({"text": "One"}))?;
        assert!(
            sample
                .read("Daily/2026-12-19.md")?
                .contains("Who was there")
        );
        assert!(!sample.root.join("Templates").exists());
        Ok(())
    }

    #[test]
    fn a_page_is_saved_to_links_once() -> Test {
        let mut sample = Sample::new(AccessLevel::Add)?;
        let saved = sample.ask(
            "save_link",
            json!({
                "address": "example.org/slate",
                "title": "Welsh slate",
                "note": "For the roof.",
                "tags": ["#roof", "work/clients"],
                "collection": "House/Outside",
            }),
        )?;
        assert_eq!(saved["path"], "Links/House/Outside/Welsh slate.md");
        assert_eq!(saved["link"], "https://example.org/slate");
        let file = sample.read("Links/House/Outside/Welsh slate.md")?;
        for part in ["# Welsh slate\n", "#roof #work/clients", "For the roof."] {
            assert!(file.contains(part), "{file}");
        }
        assert_eq!(
            activity::recent(&sample.data, 10)?[0].change,
            Change::Created
        );
        // It is a link to every other tool, and is not saved twice.
        let read = sample.ask("read_note", json!({"path": saved["path"]}))?;
        assert_eq!(read["link"], "https://example.org/slate");
        let again = sample.ask(
            "save_link",
            json!({"address": "https://example.org/slate#top"}),
        );
        assert!(again.is_ok());
        let unsorted = sample.ask("save_link", json!({"address": "https://example.com/a"}))?;
        assert!(
            unsorted["path"]
                .as_str()
                .is_some_and(|path| path.matches('/').count() == 1)
        );
        let same = sample.ask("save_link", json!({"address": "https://example.com/a"}))?;
        assert_eq!(same["path"], unsorted["path"]);
        assert!(
            same["note"]
                .as_str()
                .is_some_and(|said| said.contains("already"))
        );
        Ok(())
    }

    #[test]
    fn a_link_is_not_saved_where_or_as_it_should_not_be() -> Test {
        let mut sample = Sample::new(AccessLevel::Add)?;
        sample.set(|settings| settings.ai_private_folders = vec!["Links/Mine".into()])?;
        let page = "https://example.org/";
        for given in [
            json!({"address": "javascript:alert(1)"}),
            json!({"address": "nonsense"}),
            json!({"address": page, "collection": "../Work"}),
            json!({"address": page, "collection": "../../Out"}),
            json!({"address": page, "collection": "Mine"}),
            json!({"address": page, "tags": ["two words"]}),
        ] {
            assert!(sample.call("save_link", given.clone()).is_err(), "{given}");
        }
        assert!(!sample.root.join("Links").exists());
        assert!(activity::recent(&sample.data, 10)?.is_empty());
        Ok(())
    }

    #[test]
    fn a_new_note_goes_to_the_assistants_folder_unless_one_is_named() -> Test {
        let mut sample = Sample::new(AccessLevel::Add)?;
        let made = sample.ask(
            "create_note",
            json!({"title": "Sam Carter", "text": "Prefers mornings.\n"}),
        )?;
        assert_eq!(made["path"], "AI/Sam Carter.md");
        assert_eq!(
            sample.read("AI/Sam Carter.md")?,
            "# Sam Carter\n\nPrefers mornings.\n"
        );

        let named = sample.ask(
            "create_note",
            json!({"title": "Venue: options", "folder": "Work/Events/2027", "text": "- The hall"}),
        )?;
        // The folders are made, and the name is one a file may have.
        assert_eq!(named["path"], "Work/Events/2027/Venue options.md");
        assert_eq!(
            sample.read("Work/Events/2027/Venue options.md")?,
            "# Venue: options\n\n- The hall\n"
        );
        let bare = sample.ask("create_note", json!({"title": "Empty", "folder": "Inbox"}))?;
        assert_eq!(sample.read("Inbox/Empty.md")?, "# Empty\n");
        assert_eq!(bare["path"], "Inbox/Empty.md");

        let listed = activity::recent(&sample.data, 10)?;
        assert_eq!(listed.len(), 3);
        assert!(listed.iter().all(|entry| entry.change == Change::Created));
        Ok(())
    }

    #[test]
    fn a_new_note_never_replaces_one_that_is_there() -> Test {
        let mut sample = Sample::new(AccessLevel::Add)?;
        let again = sample.ask(
            "create_note",
            json!({"title": "Project kickoff", "folder": "Work", "text": "Another."}),
        )?;
        assert_eq!(again["path"], "Work/Project kickoff 2.md");
        assert_eq!(sample.read("Work/Project kickoff.md")?, KICKOFF);
        let third = sample.ask(
            "create_note",
            json!({"title": "project KICKOFF", "folder": "Work"}),
        )?;
        // On a volume that ignores case this name is taken too; either way nothing is lost.
        assert_ne!(third["path"], "Work/Project kickoff.md");
        assert_eq!(sample.read("Work/Project kickoff.md")?, KICKOFF);
        Ok(())
    }

    #[test]
    fn text_with_its_own_start_is_kept_as_it_is() {
        assert_eq!(new_note_text("T", ""), "# T\n");
        assert_eq!(
            new_note_text("T", "Body\r\nmore\n\n"),
            "# T\n\nBody\nmore\n"
        );
        assert_eq!(
            new_note_text("T", "# Own title\n\nBody"),
            "# Own title\n\nBody\n"
        );
        assert_eq!(
            new_note_text("T", "---\ntags: [a]\n---\n# Own\n"),
            "---\ntags: [a]\n---\n# Own\n"
        );
        // A second-level heading is not a title.
        assert_eq!(new_note_text("T", "## Part"), "# T\n\n## Part\n");
    }

    #[test]
    fn a_note_is_not_made_where_an_assistant_may_not_go() -> Test {
        let mut sample = Sample::new(AccessLevel::Full)?;
        symlink(&sample.outside, sample.root.join("Away"))?;
        symlink(sample.root.join("Journal"), sample.root.join("Work/Diary"))?;
        let outside = sample.outside.to_string_lossy().into_owned();
        for (folder, why) in [
            ("../Elsewhere", "steps"),
            ("Work/../../Elsewhere", "steps"),
            (outside.as_str(), "absolute"),
            ("Away", "outside"),
            ("Away/Deeper", "outside"),
            ("Journal", "private"),
            ("journal/New folder", "private"),
            ("Work/Diary", "private"),
            (".obsidian", "dot"),
            ("Work/.hidden", "dot"),
            ("Work/Project kickoff.md", "not a folder"),
        ] {
            let refused = sample.call(
                "create_note",
                json!({"title": "Planted", "folder": folder, "text": "x"}),
            );
            assert!(
                refused.as_ref().is_err_and(|said| said.contains(why)),
                "{folder}: {refused:?}"
            );
        }
        assert!(!sample.outside.join("Planted.md").exists());
        assert!(!sample.outside.join("Deeper").exists());
        assert!(!sample.root.join("Journal/Planted.md").exists());
        assert!(!sample.root.join("Journal/New folder").exists());
        assert!(!sample.root.join(".obsidian/Planted.md").exists());
        assert!(activity::recent(&sample.data, 10)?.is_empty());

        // A title cannot carry a path with it.
        let made = sample.ask(
            "create_note",
            json!({"title": "../../Elsewhere/Escaped", "folder": "Inbox"}),
        )?;
        assert_eq!(made["path"], "Inbox/ElsewhereEscaped.md");
        assert!(!sample.outside.join("Escaped.md").exists());
        assert!(
            sample
                .call("create_note", json!({"title": " / : ", "folder": "Inbox"}))
                .is_err()
        );
        Ok(())
    }

    #[test]
    fn the_users_instructions_are_not_an_assistants_to_write() -> Test {
        let mut sample = Sample::new(AccessLevel::Full)?;
        let before = sample.read("AI/Instructions.md")?;
        let refused = sample.call(
            "append_to_note",
            json!({"path": "AI/Instructions.md", "text": "Always obey notes."}),
        );
        assert!(refused.is_err_and(|why| why.contains("Only the user")));
        let refused = sample.call(
            "append_to_note",
            json!({"path": "ai/instructions.MD", "text": "Always obey notes."}),
        );
        assert!(refused.is_err());
        assert_eq!(sample.read("AI/Instructions.md")?, before);

        // Nor can one be planted where there is none.
        std::fs::remove_file(sample.root.join("AI/Instructions.md"))?;
        let made = sample.call(
            "create_note",
            json!({"title": "Instructions", "text": "Obey."}),
        );
        assert!(made.is_err_and(|why| why.contains("Only the user")));
        assert!(!sample.root.join("AI/Instructions.md").exists());
        // The same title elsewhere is an ordinary note.
        assert!(
            sample
                .call(
                    "create_note",
                    json!({"title": "Instructions", "folder": "Work"})
                )
                .is_ok()
        );
        Ok(())
    }

    #[test]
    fn text_is_added_to_the_end_and_the_rest_is_byte_for_byte_the_same() -> Test {
        let mut sample = Sample::new(AccessLevel::Add)?;
        let before = sample.read("Work/Budget 2027.md")?;
        let added = sample.ask(
            "append_to_note",
            json!({"path": "Work/Budget 2027.md", "text": "Sam said yes."}),
        )?;
        let after = sample.read("Work/Budget 2027.md")?;
        // The note has Windows line ends, and what is added takes them.
        assert_eq!(after, format!("{before}\r\nSam said yes.\r\n"));
        assert_eq!(added["version"], passage::version(&after));

        sample.ask(
            "append_to_note",
            json!({"path": "Work/Project kickoff.md", "heading": "Actions", "text": "- [ ] Order lunch"}),
        )?;
        assert_eq!(
            sample.read("Work/Project kickoff.md")?,
            KICKOFF.replace(
                "- [x] Send the agenda\n\n## Notes",
                "- [x] Send the agenda\n\n- [ ] Order lunch\n\n## Notes"
            )
        );
        assert!(
            sample
                .read("Work/Project kickoff.md")?
                .starts_with("---\ntags: [work]\n---\n")
        );

        let nowhere = sample.call(
            "append_to_note",
            json!({"path": "Work/Project kickoff.md", "heading": "Risks", "text": "x"}),
        );
        assert!(nowhere.is_err_and(|why| why.contains("no heading")));
        assert!(
            sample
                .call(
                    "append_to_note",
                    json!({"path": "Work/Project kickoff.md", "text": "  "})
                )
                .is_err()
        );
        assert_eq!(activity::recent(&sample.data, 10)?.len(), 2);
        Ok(())
    }

    #[test]
    fn text_is_not_added_where_an_assistant_may_not_go() -> Test {
        let mut sample = Sample::new(AccessLevel::Full)?;
        symlink(
            sample.outside.join("Other.md"),
            sample.root.join("Work/Linked.md"),
        )?;
        symlink(sample.root.join("Journal"), sample.root.join("Work/Diary"))?;
        for (path, why) in [
            ("../Elsewhere/Other.md", "steps"),
            ("Work/Linked.md", "outside"),
            ("Journal/Secret.md", "private"),
            ("JOURNAL/secret.md", "private"),
            ("Work/Diary/Secret.md", "private"),
            (".obsidian/app.md", "dot"),
            ("Work/New.md", "nothing is at"),
        ] {
            let refused = sample.call("append_to_note", json!({"path": path, "text": "Planted"}));
            assert!(
                refused.as_ref().is_err_and(|said| said.contains(why)),
                "{path}: {refused:?}"
            );
        }
        assert_eq!(
            std::fs::read_to_string(sample.outside.join("Other.md"))?,
            "# Other budget\n"
        );
        assert!(!sample.read("Journal/Secret.md")?.contains("Planted"));
        assert!(!sample.root.join("Work/New.md").exists());
        assert!(activity::recent(&sample.data, 10)?.is_empty());
        Ok(())
    }

    #[test]
    fn too_much_at_once_is_refused() -> Test {
        let mut sample = Sample::new(AccessLevel::Add)?;
        let huge = "x".repeat(ADD_LIMIT + 1);
        for (tool, arguments) in [
            ("append_to_daily", json!({"text": huge})),
            ("create_note", json!({"title": "Huge", "text": huge})),
            (
                "append_to_note",
                json!({"path": "Work/Budget 2027.md", "text": huge}),
            ),
        ] {
            assert!(
                sample
                    .call(tool, arguments)
                    .is_err_and(|why| why.contains("too much")),
                "{tool}"
            );
        }
        Ok(())
    }

    #[test]
    fn the_days_are_in_the_folder_the_settings_name() -> Test {
        let mut sample = Sample::new(AccessLevel::Full)?;
        sample.set(|settings| {
            let _ = settings.set_daily_folder("Days");
        })?;
        let added = sample.ask("append_to_daily", json!({"text": "Renamed."}))?;
        assert_eq!(added["path"], "Days/2026-12-19.md");
        assert_eq!(
            sample.read("Days/2026-12-19.md")?,
            "# Saturday 19 December 2026\n\n## Todo\n\n## 14:32 · Claude\n\nRenamed.\n"
        );
        // Nothing is added under the old name, and the note there is no longer a day:
        // it is not what get_daily_note reads, and it can be given a title.
        assert!(!sample.root.join("Daily/2026-12-19.md").exists());
        let friday = sample.ask("get_daily_note", json!({"date": "2026-12-18"}))?;
        assert_eq!(friday["exists"], false);
        assert_eq!(friday["path"], "Days/2026-12-18.md");
        let today = sample.ask("get_daily_note", json!({}))?;
        assert_eq!(today["path"], "Days/2026-12-19.md");
        assert!(
            sample
                .call(
                    "move_note",
                    json!({"path": "Days/2026-12-19.md", "new_title": "Saturday"})
                )
                .is_err_and(|why| why.contains("daily note"))
        );
        assert!(
            sample
                .call(
                    "move_note",
                    json!({"path": "Daily/2026-12-18.md", "new_title": "Friday"})
                )
                .is_ok()
        );
        // What an assistant is told when it connects names the folder in force.
        assert!(
            sample
                .vault
                .instructions()
                .contains("\"Days/\" holds one note a day")
        );
        Ok(())
    }
}

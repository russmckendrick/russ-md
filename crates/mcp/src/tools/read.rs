//! The tools that only read: search, read, list, the daily note, links and tasks.

use std::path::{Path, PathBuf};

use russmd_core::board::Column;
use russmd_core::dates::{self, Date};
use russmd_core::folders::Folders;
use russmd_core::index::{Limits, Results};
use russmd_core::library::{self, Folder, Note, SavedLink};
use russmd_core::reading::{self, LinkTarget};
use russmd_core::todo::Item;
use russmd_core::{daily, due, links, note, passage, repeat, text};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Outcome, Reply, arguments, date, date_text, page, paging, refused, shown, time_text};
use crate::vault::{Open, Vault};

/// The most of a note's text one call returns, in bytes. A longer note comes in parts.
const TEXT_LIMIT: usize = 60_000;
/// The most days one call to `get_daily_note` covers.
const DAYS_LIMIT: i64 = 31;
/// The matching lines shown for each note a search finds.
const SEARCH_LINES: usize = 3;

// ----- search_notes --------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Search {
    query: String,
    folder: Option<String>,
    since: Option<String>,
    until: Option<String>,
    limit: Option<usize>,
    cursor: Option<String>,
}

pub fn search_schema() -> Value {
    let (limit, cursor) = paging(20, 50);
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["query"],
        "properties": {
            "query": {
                "type": "string",
                "description": "The words to look for. A note must hold all of them. \"Double quotes\" keep a phrase together, and -word leaves out the notes with a word.",
            },
            "folder": {
                "type": "string",
                "description": "Only search this folder and the folders inside it, for example \"Work\".",
            },
            "since": {
                "type": "string",
                "description": "Only notes from this date on, as 2026-12-19. A daily note counts by its day, any other note by when it was last changed.",
            },
            "until": {
                "type": "string",
                "description": "Only notes up to and including this date, as 2026-12-19.",
            },
            "limit": limit,
            "cursor": cursor,
        },
    })
}

pub fn search_notes(vault: &mut Vault, given: Value, _who: &str) -> Outcome {
    let asked: Search = arguments(given)?;
    let open = vault.open()?;
    if asked.query.trim().is_empty() {
        return Err("Give at least one word to search for.".to_owned());
    }
    let folder = folder_filter(open, asked.folder.as_deref())?;
    let since = asked
        .since
        .as_deref()
        .map(|given| date(given, "since"))
        .transpose()?;
    let until = asked
        .until
        .as_deref()
        .map(|given| date(given, "until"))
        .transpose()?;

    let limits = || Limits {
        notes: usize::MAX,
        lines: SEARCH_LINES,
        today: None,
    };
    let mut notes = open.index.search(&asked.query, limits());
    // The saved web pages come after the notes, each with the address it is of.
    let mut links = open.index.search_links(&asked.query, limits());
    // What one of them has as it was typed is not taken for a slip in the other.
    if notes.notes > 0 && notes.instead.is_empty() && !links.instead.is_empty() {
        links = Results::default();
    } else if links.notes > 0 && links.instead.is_empty() && !notes.instead.is_empty() {
        notes = Results::default();
    }
    let mut instead = std::mem::take(&mut notes.instead);
    instead.append(&mut links.instead);
    instead.sort_unstable();
    instead.dedup();
    let matching: Vec<Value> = notes
        .found
        .into_iter()
        .chain(links.found)
        .filter_map(|found| {
            if folder
                .as_deref()
                .is_some_and(|folder| !found.rel.starts_with(folder))
            {
                return None;
            }
            let (mut entry, day) = match open.library.note_at(&found.rel) {
                Some(note) => (note_entry(note), day_of(note)),
                None => {
                    let link = open.library.link_at(&found.rel)?;
                    (link_entry(link), link.when().map(|when| when.date))
                }
            };
            if since.is_some_and(|since| day.is_none_or(|day| day < since))
                || until.is_some_and(|until| day.is_none_or(|day| day > until))
            {
                return None;
            }
            let lines: Vec<Value> = found
                .lines
                .iter()
                .map(|line| json!({"line": line.number, "text": line.text}))
                .collect();
            entry["lines"] = json!(lines);
            if found.more > 0 {
                entry["more_lines"] = json!(found.more);
            }
            Some(entry)
        })
        .collect();
    let page = page(matching, asked.cursor.as_deref(), asked.limit, 20, 50)?;
    let mut reply = json!({
        "query": asked.query,
        "total": page.total,
        "notes": page.items,
    });
    if !instead.is_empty() && page.total > 0 {
        reply["instead"] = instead
            .into_iter()
            .map(|(typed, searched)| json!({"typed": typed, "searched": searched}))
            .collect();
    }
    if let Some(next) = page.next {
        reply["next_cursor"] = json!(next);
    }
    Ok(Reply::json(reply))
}

/// The day a note belongs to, for a range of dates: a daily note's own day, and any
/// other note's the day it was last changed.
fn day_of(note: &Note) -> Option<Date> {
    note.daily_date()
        .or_else(|| dates::local(note.modified).map(|when| when.date))
}

/// A note as a list shows it.
fn note_entry(note: &Note) -> Value {
    let mut entry = json!({
        "path": shown(&note.rel),
        "title": note.title,
    });
    if let Some(when) = dates::local(note.modified) {
        entry["modified"] = json!(time_text(when));
    }
    entry
}

/// A saved web page as a list shows it. That it is one, and not something the user wrote,
/// is said by its address.
fn link_entry(link: &SavedLink) -> Value {
    let mut entry = json!({
        "path": shown(&link.rel),
        "title": link.page.title,
        "link": link.page.address,
    });
    if let Some(when) = link.when() {
        entry["saved"] = json!(time_text(when));
    }
    entry
}

/// The folder a list or a search is limited to, checked. `None` for the whole folder.
fn folder_filter(open: &Open, given: Option<&str>) -> Result<Option<PathBuf>, String> {
    let Some(given) = given.filter(|given| !given.trim().is_empty()) else {
        return Ok(None);
    };
    let reached = open
        .guard
        .folder(given)
        .map_err(|why| refused(given, why))?;
    Ok((!reached.rel.as_os_str().is_empty()).then_some(reached.rel))
}

// ----- read_note -----------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Read {
    path: String,
    from_line: Option<usize>,
    to_line: Option<usize>,
    heading: Option<String>,
}

pub fn read_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["path"],
        "properties": {
            "path": {
                "type": "string",
                "description": "The note, as a path inside the notes folder: \"Work/Project kickoff.md\".",
            },
            "from_line": {
                "type": "integer",
                "minimum": 1,
                "description": "The first line wanted, counted from 1.",
            },
            "to_line": {
                "type": "integer",
                "minimum": 1,
                "description": "The last line wanted, included.",
            },
            "heading": {
                "type": "string",
                "description": "Read only the section under this heading, up to the next heading of the same level. Not with from_line or to_line.",
            },
        },
    })
}

pub fn read_note(vault: &mut Vault, given: Value, _who: &str) -> Outcome {
    let asked: Read = arguments(given)?;
    let open = vault.open()?;
    let reached = open
        .guard
        .note(&asked.path)
        .map_err(|why| refused(&asked.path, why))?;
    let contents = library::read_note(&reached.path).map_err(|problem| problem.to_string())?;
    let link = open.library.link_at(&reached.rel);
    reply_with_text(
        &reached.rel,
        &contents,
        link.map(|link| link.page.address.as_str()),
        asked.heading.as_deref(),
        asked.from_line,
        asked.to_line,
        TEXT_LIMIT,
    )
}

/// A note's text, or part of it, with what an assistant needs to know about it first.
fn reply_with_text(
    rel: &Path,
    contents: &str,
    link: Option<&str>,
    heading: Option<&str>,
    from_line: Option<usize>,
    to_line: Option<usize>,
    limit: usize,
) -> Outcome {
    let (whole, _) = text::decode(contents);
    let fallback = rel
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    let total = whole.split_inclusive('\n').count();

    let (mut first, mut last) = match heading {
        Some(_) if from_line.is_some() || to_line.is_some() => {
            return Err("Give a heading or a range of lines, not both.".to_owned());
        }
        Some(wanted) => {
            let section = passage::section(&whole, wanted).ok_or_else(|| {
                let there: Vec<String> = passage::headings(&whole)
                    .into_iter()
                    .map(|heading| heading.text)
                    .collect();
                format!(
                    "\"{}\" has no heading \"{wanted}\". Its headings are: {}.",
                    shown(rel),
                    if there.is_empty() {
                        "none".to_owned()
                    } else {
                        there.join("; ")
                    }
                )
            })?;
            let lines = whole[section.range.clone()].split_inclusive('\n').count();
            (
                section.heading.line,
                section.heading.line + lines.max(1) - 1,
            )
        }
        None => (from_line.unwrap_or(1).max(1), to_line.unwrap_or(usize::MAX)),
    };
    last = last.min(total);
    if first > last && total > 0 && (from_line.is_some() || to_line.is_some()) {
        return Err(format!(
            "\"{}\" has {total} lines; lines {first} to {} are not in it.",
            shown(rel),
            to_line.unwrap_or(total)
        ));
    }
    first = first.min(total.max(1));

    // No more than the limit at once, cut at the end of a line.
    let (mut part, _) = passage::lines(&whole, first, last);
    let mut shown_to = last;
    if part.len() > limit {
        let mut kept = 0;
        let mut lines = 0;
        for line in part.split_inclusive('\n') {
            if kept + line.len() > limit && lines > 0 {
                break;
            }
            kept += line.len();
            lines += 1;
        }
        // One line longer than the limit is cut inside itself.
        let mut cut = kept.min(limit.max(1)).min(part.len());
        while !part.is_char_boundary(cut) {
            cut -= 1;
        }
        part.truncate(cut);
        shown_to = first + lines - 1;
    }

    let mut about = json!({
        "path": shown(rel),
        "title": note::summarise(&whole, &fallback).title,
        "version": passage::version(contents),
        "lines": total,
    });
    if let Some(link) = link {
        about["link"] = json!(link);
    }
    if total > 0 {
        about["from_line"] = json!(first);
        about["to_line"] = json!(shown_to);
    }
    if shown_to < last {
        about["next_from_line"] = json!(shown_to + 1);
        about["note"] = json!(
            "Only part of what was asked for is here. Ask again from next_from_line for the rest."
        );
    }
    Ok(Reply::json(about).and_text(part))
}

// ----- list_notes ----------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ListNotes {
    folder: Option<String>,
    recursive: Option<bool>,
    sort: Option<String>,
    limit: Option<usize>,
    cursor: Option<String>,
}

pub fn list_notes_schema() -> Value {
    let (limit, cursor) = paging(50, 200);
    json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "folder": {
                "type": "string",
                "description": "List the notes in this folder, for example \"Work\". Every note when not given.",
            },
            "recursive": {
                "type": "boolean",
                "description": "Whether to include the folders inside it. True when not given.",
            },
            "sort": {
                "type": "string",
                "enum": ["modified", "title"],
                "description": "\"modified\" (the usual) puts the most recently changed first; \"title\" sorts by title.",
            },
            "limit": limit,
            "cursor": cursor,
        },
    })
}

pub fn list_notes(vault: &mut Vault, given: Value, _who: &str) -> Outcome {
    let asked: ListNotes = arguments(given)?;
    let open = vault.open()?;
    let folder = folder_filter(open, asked.folder.as_deref())?;
    let recursive = asked.recursive.unwrap_or(true);
    let by_title = match asked.sort.as_deref() {
        None | Some("modified") => false,
        Some("title") => true,
        Some(other) => {
            return Err(format!(
                "\"{other}\" is not a way to sort: use \"modified\" or \"title\"."
            ));
        }
    };
    let top = Path::new("");
    let listed_in = |rel: &Path| {
        let holder = rel.parent().unwrap_or(top);
        match (&folder, recursive) {
            (Some(folder), true) => rel.starts_with(folder),
            (Some(folder), false) => holder == folder,
            (None, true) => true,
            (None, false) => holder == top,
        }
    };
    let notes = open
        .library
        .notes
        .iter()
        .filter(|note| listed_in(&note.rel));
    let mut listed: Vec<(&str, Value)> = notes
        .map(|note| (note.title.as_str(), note_entry(note)))
        .collect();
    // Saved web pages are listed only when their folder is what was asked for: every note
    // is not to be every page somebody kept.
    if folder
        .as_deref()
        .is_some_and(|folder| folder.starts_with(&open.links_folder))
    {
        let links = open
            .library
            .links
            .iter()
            .filter(|link| listed_in(&link.rel));
        listed.extend(links.map(|link| (link.page.title.as_str(), link_entry(link))));
    }
    // A scan lists the newest edit first already, and the last link saved.
    if by_title {
        listed.sort_by_key(|(title, _)| title.to_lowercase());
    }
    let listed = listed.into_iter().map(|(_, entry)| entry).collect();
    let page = page(listed, asked.cursor.as_deref(), asked.limit, 50, 200)?;
    let mut reply = json!({
        "total": page.total,
        "notes": page.items,
    });
    if let Some(next) = page.next {
        reply["next_cursor"] = json!(next);
    }
    Ok(Reply::json(reply))
}

// ----- list_folders --------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ListFolders {
    limit: Option<usize>,
    cursor: Option<String>,
}

pub fn list_folders_schema() -> Value {
    let (limit, cursor) = paging(200, 500);
    json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "limit": limit,
            "cursor": cursor,
        },
    })
}

pub fn list_folders(vault: &mut Vault, given: Value, _who: &str) -> Outcome {
    let asked: ListFolders = arguments(given)?;
    // What the user has written of each folder. Without it the folders can still be listed.
    let said = Folders::load(&vault.options.data_dir).unwrap_or_else(|problem| {
        eprintln!("russmd-mcp: {problem}");
        Folders::default()
    });
    let open = vault.open()?;
    let mut folders = Vec::new();
    flatten(&open.library.folders, &mut folders);
    let top = Path::new("");
    let directly_in = |folder: &Path| {
        open.library
            .notes
            .iter()
            .filter(|note| note.rel.parent().unwrap_or(top) == folder)
            .count()
    };
    let mut listed: Vec<Value> = folders
        .iter()
        .map(|folder| {
            let mut listed = json!({"path": shown(folder), "notes": directly_in(folder)});
            let details = said.get(&open.named, folder);
            if let Some(description) = details.and_then(|said| said.description.as_ref()) {
                listed["description"] = json!(description);
            }
            listed
        })
        .collect();
    // The links folder and its collections, if there is anything in them, after the notes'.
    if !open.library.links.is_empty() || !open.library.collections.is_empty() {
        let mut collections = vec![PathBuf::from(&open.links_folder)];
        flatten(&open.library.collections, &mut collections);
        for collection in collections {
            let links = &open.library.links;
            let count = links
                .iter()
                .filter(|link| link.folder() == collection)
                .count();
            // One that holds ordinary notes as well is listed already.
            let path = shown(&collection);
            match listed.iter_mut().find(|had| had["path"] == json!(path)) {
                Some(had) => had["links"] = json!(count),
                None => {
                    let mut entry = json!({"path": path, "links": count});
                    let details = said.get(&open.named, &collection);
                    if let Some(about) = details.and_then(|said| said.description.as_ref()) {
                        entry["description"] = json!(about);
                    }
                    listed.push(entry);
                }
            }
        }
    }
    let page = page(listed, asked.cursor.as_deref(), asked.limit, 200, 500)?;
    let mut reply = json!({
        "total": page.total,
        "folders": page.items,
        "notes_at_the_top": directly_in(top),
        "your_folder": open.ai_folder,
    });
    if let Some(next) = page.next {
        reply["next_cursor"] = json!(next);
    }
    Ok(Reply::json(reply))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ListTags {
    limit: Option<usize>,
    cursor: Option<String>,
}

pub fn list_tags_schema() -> Value {
    let (limit, cursor) = paging(200, 500);
    json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "limit": limit,
            "cursor": cursor,
        },
    })
}

/// Every tag the notes have (decision 31), as the app's sidebar lists them. The index it
/// reads was built without the private folders, so a tag only they have is not here.
pub fn list_tags(vault: &mut Vault, given: Value, _who: &str) -> Outcome {
    let asked: ListTags = arguments(given)?;
    let open = vault.open()?;
    let listed: Vec<Value> = open
        .index
        .tags()
        .iter()
        .map(|tag| {
            let mut listed = json!({"tag": format!("#{}", tag.name), "notes": tag.notes});
            if tag.links > 0 {
                listed["links"] = json!(tag.links);
            }
            listed
        })
        .collect();
    let page = page(listed, asked.cursor.as_deref(), asked.limit, 200, 500)?;
    let mut reply = json!({
        "total": page.total,
        "tags": page.items,
    });
    if let Some(next) = page.next {
        reply["next_cursor"] = json!(next);
    }
    Ok(Reply::json(reply))
}

/// The folder tree as a list of paths, each folder before the folders inside it.
fn flatten(folders: &[Folder], into: &mut Vec<PathBuf>) {
    for folder in folders {
        into.push(folder.rel.clone());
        flatten(&folder.children, into);
    }
}

// ----- get_daily_note ------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Daily {
    date: Option<String>,
    until: Option<String>,
}

pub fn daily_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "date": {
                "type": "string",
                "description": "The day, as 2026-12-19. Today when not given.",
            },
            "until": {
                "type": "string",
                "description": "With date, read every daily note from date to this day, both included. A month at the most.",
            },
        },
    })
}

pub fn get_daily_note(vault: &mut Vault, given: Value, _who: &str) -> Outcome {
    let asked: Daily = arguments(given)?;
    let today = vault.options.clock.today();
    let open = vault.open()?;
    let first = match asked.date.as_deref() {
        Some(given) => date(given, "date")?,
        None => today,
    };
    let Some(until) = asked.until.as_deref() else {
        // One day: the note as read_note gives it, or word that there is none.
        let rel = daily::rel(&open.daily_folder, first);
        let given = shown(&rel);
        let place = open
            .guard
            .note_place(&given)
            .map_err(|why| refused(&given, why))?;
        if !place.exists {
            return Ok(Reply::json(json!({
                "date": date_text(first),
                "path": given,
                "exists": false,
                "today": date_text(today),
            })));
        }
        let contents = library::read_note(&place.path).map_err(|problem| problem.to_string())?;
        return reply_with_text(&place.rel, &contents, None, None, None, None, TEXT_LIMIT);
    };

    let last = date(until, "until")?;
    if last < first {
        return Err(format!(
            "The range ends ({}) before it starts ({}).",
            date_text(last),
            date_text(first)
        ));
    }
    let span = i64::from((last - first).get_days()) + 1;
    if span > DAYS_LIMIT {
        return Err(format!(
            "That is {span} days. Ask for {DAYS_LIMIT} at the most at a time."
        ));
    }
    let mut days = Vec::new();
    let mut texts = Vec::new();
    let mut room = TEXT_LIMIT;
    let mut day = first;
    loop {
        let rel = daily::rel(&open.daily_folder, day);
        let given = shown(&rel);
        let place = open
            .guard
            .note_place(&given)
            .map_err(|why| refused(&given, why))?;
        if place.exists {
            let contents =
                library::read_note(&place.path).map_err(|problem| problem.to_string())?;
            let (whole, _) = text::decode(&contents);
            let included = whole.len() <= room;
            let mut entry = json!({
                "date": date_text(day),
                "path": given,
                "included": included,
            });
            if included {
                room -= whole.len();
                texts.push(format!("{given}\n\n{whole}"));
            } else {
                entry["note"] = json!("Too long to include here. Read it on its own.");
            }
            days.push(entry);
        }
        if day >= last {
            break;
        }
        day = day.tomorrow().map_err(|problem| problem.to_string())?;
    }
    let mut reply = Reply::json(json!({
        "from": date_text(first),
        "until": date_text(last),
        "days_with_a_note": days,
    }));
    for text in texts {
        reply = reply.and_text(text);
    }
    Ok(reply)
}

// ----- get_backlinks -------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Backlinks {
    path: String,
    limit: Option<usize>,
    cursor: Option<String>,
}

pub fn backlinks_schema() -> Value {
    let (limit, cursor) = paging(50, 200);
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["path"],
        "properties": {
            "path": {
                "type": "string",
                "description": "The note, as a path inside the notes folder.",
            },
            "limit": limit,
            "cursor": cursor,
        },
    })
}

pub fn get_backlinks(vault: &mut Vault, given: Value, _who: &str) -> Outcome {
    let asked: Backlinks = arguments(given)?;
    let open = vault.open()?;
    let reached = open
        .guard
        .note(&asked.path)
        .map_err(|why| refused(&asked.path, why))?;

    let from: Vec<Value> = open
        .index
        .backlinks(&reached.rel)
        .into_iter()
        .map(|link| {
            json!({
                "path": shown(&link.from),
                "title": link.title,
                "line": link.line,
                "text": link.text,
            })
        })
        .collect();
    let page = page(from, asked.cursor.as_deref(), asked.limit, 50, 200)?;

    // What the note itself links to: wiki links by name, ordinary links by path.
    let contents = library::read_note(&reached.path).map_err(|problem| problem.to_string())?;
    let (whole, _) = text::decode(&contents);
    let mut to: Vec<PathBuf> = Vec::new();
    let mut nowhere: Vec<String> = Vec::new();
    for link in links::find(&whole) {
        let target = whole[link.target.clone()].trim();
        if target.is_empty() {
            continue;
        }
        match open.index.names().resolve(&reached.rel, target) {
            Some(found) => to.push(found.to_path_buf()),
            None => nowhere.push(target.to_owned()),
        }
    }
    for address in links::addresses(&whole) {
        if address.image {
            continue;
        }
        if let LinkTarget::Note(found) = reading::link_target(&reached.rel, &whole[address.range])
            && open.library.note_at(&found).is_some()
        {
            to.push(found);
        }
    }
    to.retain(|found| *found != reached.rel);
    to.sort();
    to.dedup();
    nowhere.sort();
    nowhere.dedup();
    let links_to: Vec<Value> = to
        .iter()
        .map(|found| {
            json!({
                "path": shown(found),
                "title": open.index.title(found).unwrap_or_default(),
            })
        })
        .collect();

    let mut reply = json!({
        "path": shown(&reached.rel),
        "linked_from_total": page.total,
        "linked_from": page.items,
        "links_to": links_to,
    });
    if !nowhere.is_empty() {
        reply["links_to_no_note"] = json!(nowhere);
    }
    if let Some(next) = page.next {
        reply["next_cursor"] = json!(next);
    }
    Ok(Reply::json(reply))
}

// ----- list_tasks ----------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tasks {
    path: Option<String>,
    folder: Option<String>,
    status: Option<String>,
    limit: Option<usize>,
    cursor: Option<String>,
}

pub fn tasks_schema() -> Value {
    let (limit, cursor) = paging(50, 200);
    json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "path": {
                "type": "string",
                "description": "List the tasks in this one note.",
            },
            "folder": {
                "type": "string",
                "description": "List the tasks in the notes of this folder and the folders inside it. Not with path.",
            },
            "status": {
                "type": "string",
                "enum": ["open", "done", "all"],
                "description": "Which tasks: \"open\" (the usual), \"done\" or \"all\".",
            },
            "limit": limit,
            "cursor": cursor,
        },
    })
}

pub fn list_tasks(vault: &mut Vault, given: Value, _who: &str) -> Outcome {
    let asked: Tasks = arguments(given)?;
    let open = vault.open()?;
    let wanted = match asked.status.as_deref() {
        None | Some("open") => Some(false),
        Some("done") => Some(true),
        Some("all") => None,
        Some(other) => {
            return Err(format!(
                "\"{other}\" is not a status: use \"open\", \"done\" or \"all\"."
            ));
        }
    };
    let mut found = Vec::new();
    let columns = &open.columns;
    let mut tasks_of = |rel: &Path, contents: &str| {
        let (whole, _) = text::decode(contents);
        for task in passage::tasks(&whole) {
            if wanted.is_none_or(|done| task.done == done) {
                let column = Column::of(&Item::of(&task));
                found.push(json!({
                    "path": shown(rel),
                    "line": task.line,
                    "done": task.done,
                    "column": columns.name(&column),
                    "task": task.text,
                    "due": due::date(&task.text).map(|date| date.to_string()),
                    "at": due::time(&task.text).map(due::clock),
                    "every": repeat::every(&task.text).map(repeat::Every::label),
                }));
            }
        }
    };
    match (asked.path.as_deref(), asked.folder.as_deref()) {
        (Some(_), Some(_)) => {
            return Err("Give a note or a folder, not both.".to_owned());
        }
        (Some(given), None) => {
            let reached = open.guard.note(given).map_err(|why| refused(given, why))?;
            let contents =
                library::read_note(&reached.path).map_err(|problem| problem.to_string())?;
            tasks_of(&reached.rel, &contents);
        }
        (None, folder) => {
            let folder = folder_filter(open, folder)?;
            // A template's boxes are for the notes made from it, so they are listed only
            // when its folder is asked for.
            let templates = Path::new(&open.templates_folder);
            let among_templates = folder
                .as_deref()
                .is_some_and(|folder| folder.starts_with(templates));
            for listed in &open.library.notes {
                if folder
                    .as_deref()
                    .is_some_and(|folder| !listed.rel.starts_with(folder))
                    || (!among_templates && listed.rel.starts_with(templates))
                {
                    continue;
                }
                // The index holds every note's text already.
                if let Some(contents) = open.index.text(&listed.rel)
                    && contents.contains("[")
                {
                    tasks_of(&listed.rel, contents);
                }
            }
        }
    }
    let page = page(found, asked.cursor.as_deref(), asked.limit, 50, 200)?;
    let names: Vec<String> = columns.all().iter().map(|one| columns.name(one)).collect();
    let mut reply = json!({
        "total": page.total,
        "tasks": page.items,
        "columns": names,
    });
    if let Some(next) = page.next {
        reply["next_cursor"] = json!(next);
    }
    Ok(Reply::json(reply))
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use russmd_core::access::AccessLevel;
    use russmd_core::folders::Details;
    use serde_json::json;

    use super::super::testing::{KICKOFF, Sample, Test};
    use super::*;

    fn paths(reply: &Value, key: &str) -> Vec<String> {
        reply[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|entry| entry["path"].as_str().map(str::to_owned))
            .collect()
    }

    #[test]
    fn a_search_finds_lines_and_never_a_private_or_hidden_note() -> Test {
        let mut sample = Sample::new(AccessLevel::Read)?;
        let found = sample.ask("search_notes", json!({"query": "budget"}))?;
        let mut where_found = paths(&found, "notes");
        where_found.sort();
        assert_eq!(
            where_found,
            [
                "Daily/2026-12-18.md",
                "Work/Budget 2027.md",
                "Work/Project kickoff.md"
            ]
        );
        // The note titled for the word comes first, with the line it is on.
        assert_eq!(found["notes"][0]["path"], "Work/Budget 2027.md");
        assert_eq!(found["notes"][0]["title"], "Budget 2027");
        let whole = found.to_string();
        assert!(!whole.contains("Secret"), "{whole}");
        assert!(!whole.contains("worry"), "{whole}");
        assert!(!whole.contains("Hidden"), "{whole}");
        assert!(!whole.contains("Other budget"), "{whole}");

        // A word only the private note has finds nothing at all.
        let none = sample.ask("search_notes", json!({"query": "worry"}))?;
        assert_eq!(none["total"], 0);
        // Nor is one near it given away.
        let slip = sample.ask("search_notes", json!({"query": "wrory"}))?;
        assert_eq!(slip["total"], 0);
        assert!(slip.get("instead").is_none());
        let slip = sample.ask("search_notes", json!({"query": "budgte"}))?;
        assert_eq!(slip["total"], 3);
        assert_eq!(
            slip["instead"],
            json!([{"typed": "budgte", "searched": "budget"}])
        );
        assert!(sample.call("search_notes", json!({"query": "  "})).is_err());
        Ok(())
    }

    #[test]
    fn what_narrows_a_search_says_nothing_of_a_private_folder() -> Test {
        let mut sample = Sample::new(AccessLevel::Read)?;
        let mut ask = |query: &str| sample.ask("search_notes", json!({"query": query}));
        assert_eq!(ask("budget in:Work")?["total"], 2);
        // A private folder answers as one that is not there does.
        let without = |mut reply: Value| {
            reply["query"] = Value::Null;
            reply
        };
        assert_eq!(without(ask("in:Journal")?), without(ask("in:Nowhere")?));
        assert_eq!(ask("in:Journal")?["total"], 0);
        // Nor does leaving something out bring in what is private.
        for query in ["-budget", "-in:Work", "-in:Journal", "-todo:open", "-worry"] {
            let whole = ask(query)?.to_string();
            assert!(!whole.contains("Secret"), "{query}: {whole}");
            assert!(!whole.contains("Hidden"), "{query}: {whole}");
        }
        Ok(())
    }

    #[test]
    fn a_search_can_be_kept_to_a_folder_and_to_dates() -> Test {
        let mut sample = Sample::new(AccessLevel::Read)?;
        let work = sample.ask("search_notes", json!({"query": "budget", "folder": "Work"}))?;
        assert_eq!(work["total"], 2);
        // The daily note counts by its day, whenever its file was written.
        let friday = sample.ask(
            "search_notes",
            json!({"query": "budget", "folder": "Daily", "since": "2026-12-18", "until": "2026-12-18"}),
        )?;
        assert_eq!(paths(&friday, "notes"), ["Daily/2026-12-18.md"]);
        let later = sample.ask(
            "search_notes",
            json!({"query": "budget", "folder": "Daily", "since": "2026-12-19"}),
        )?;
        assert_eq!(later["total"], 0);

        for (folder, why) in [
            ("Journal", "private"),
            ("journal", "private"),
            ("../Elsewhere", "steps"),
            (".obsidian", "dot"),
            ("Nowhere", "nothing is at"),
        ] {
            let refused = sample.call("search_notes", json!({"query": "budget", "folder": folder}));
            assert!(
                refused.as_ref().is_err_and(|said| said.contains(why)),
                "{folder}: {refused:?}"
            );
        }
        assert!(
            sample
                .call(
                    "search_notes",
                    json!({"query": "budget", "since": "last week"})
                )
                .is_err()
        );
        Ok(())
    }

    #[test]
    fn a_search_comes_a_page_at_a_time() -> Test {
        let mut sample = Sample::new(AccessLevel::Read)?;
        let first = sample.ask("search_notes", json!({"query": "budget", "limit": 2}))?;
        assert_eq!(first["total"], 3);
        assert_eq!(paths(&first, "notes").len(), 2);
        assert_eq!(first["next_cursor"], "2");
        let second = sample.ask(
            "search_notes",
            json!({"query": "budget", "limit": 2, "cursor": "2"}),
        )?;
        assert_eq!(paths(&second, "notes").len(), 1);
        assert!(second.get("next_cursor").is_none());
        Ok(())
    }

    #[test]
    fn a_note_is_read_with_its_version_and_without_its_line_endings_changed() -> Test {
        let mut sample = Sample::new(AccessLevel::Read)?;
        let reply = sample.call("read_note", json!({"path": "Work/Project kickoff.md"}))?;
        let about: Value = serde_json::from_str(&reply.blocks[0])?;
        assert_eq!(about["path"], "Work/Project kickoff.md");
        assert_eq!(about["title"], "Project kickoff");
        assert_eq!(about["lines"], 15);
        assert_eq!(about["version"], passage::version(KICKOFF));
        assert_eq!(reply.blocks[1], KICKOFF);

        // A note with Windows line ends is read as plain lines; its version is the file's.
        let reply = sample.call("read_note", json!({"path": "Work/Budget 2027.md"}))?;
        let about: Value = serde_json::from_str(&reply.blocks[0])?;
        assert!(!reply.blocks[1].contains('\r'));
        assert_eq!(
            about["version"],
            passage::version(&sample.read("Work/Budget 2027.md")?)
        );
        Ok(())
    }

    #[test]
    fn part_of_a_note_is_read_by_lines_or_by_heading() -> Test {
        let mut sample = Sample::new(AccessLevel::Read)?;
        let lines = sample.call(
            "read_note",
            json!({"path": "Work/Project kickoff.md", "from_line": 4, "to_line": 6}),
        )?;
        assert_eq!(
            lines.blocks[1],
            "# Project kickoff\n\nWe start on the 8th. See [[Budget 2027]].\n"
        );
        let section = sample.call(
            "read_note",
            json!({"path": "Work/Project kickoff.md", "heading": "actions"}),
        )?;
        assert_eq!(
            section.blocks[1],
            "## Actions\n\n- [ ] Book the room\n- [x] Send the agenda\n\n"
        );
        let about: Value = serde_json::from_str(&section.blocks[0])?;
        assert_eq!(
            (about["from_line"].clone(), about["to_line"].clone()),
            (json!(8), json!(12))
        );

        let missing = sample.call(
            "read_note",
            json!({"path": "Work/Project kickoff.md", "heading": "Risks"}),
        );
        assert!(missing.is_err_and(|why| why.contains("Actions; Notes")));
        assert!(
            sample
                .call(
                    "read_note",
                    json!({"path": "Work/Project kickoff.md", "heading": "Notes", "from_line": 2}),
                )
                .is_err()
        );
        assert!(
            sample
                .call(
                    "read_note",
                    json!({"path": "Work/Project kickoff.md", "from_line": 40}),
                )
                .is_err()
        );
        Ok(())
    }

    #[test]
    fn a_long_note_comes_in_parts() {
        let long: String = (1..=100).map(|n| format!("Line {n:03}\n")).collect();
        let reply = reply_with_text(Path::new("Long.md"), &long, None, None, None, None, 95);
        let reply = reply.unwrap_or_else(|why| panic!("{why}"));
        let about: Value = serde_json::from_str(&reply.blocks[0]).unwrap_or_default();
        // Nine bytes a line: ten lines fit in 95.
        assert_eq!(reply.blocks[1].lines().count(), 10);
        assert_eq!(about["to_line"], 10);
        assert_eq!(about["next_from_line"], 11);
        assert_eq!(about["lines"], 100);

        let rest = reply_with_text(Path::new("Long.md"), &long, None, None, Some(95), None, 95);
        let rest = rest.unwrap_or_else(|why| panic!("{why}"));
        let about: Value = serde_json::from_str(&rest.blocks[0]).unwrap_or_default();
        assert_eq!(rest.blocks[1].lines().count(), 6);
        assert!(about.get("next_from_line").is_none());

        // One line longer than the limit is cut, not left out.
        let wide = "é".repeat(200);
        let cut = reply_with_text(Path::new("Wide.md"), &wide, None, None, None, None, 95);
        let cut = cut.unwrap_or_else(|why| panic!("{why}"));
        assert_eq!(cut.blocks[1].len(), 94);
    }

    #[test]
    fn what_cannot_be_read_is_refused_with_the_reason() -> Test {
        let mut sample = Sample::new(AccessLevel::Full)?;
        symlink(
            sample.outside.join("Other.md"),
            sample.root.join("Work/Linked.md"),
        )?;
        symlink(&sample.outside, sample.root.join("Away"))?;
        symlink(sample.root.join("Journal"), sample.root.join("Work/Diary"))?;
        let outside = sample.outside.join("Other.md");
        let inside = sample.root.join("Work/Budget 2027.md");
        for (path, why) in [
            ("../Elsewhere/Other.md", "steps"),
            ("Work/../../Elsewhere/Other.md", "steps"),
            (outside.to_str().unwrap_or_default(), "absolute"),
            (inside.to_str().unwrap_or_default(), "absolute"),
            ("Work/Linked.md", "outside"),
            ("Away/Other.md", "outside"),
            ("Journal/Secret.md", "private"),
            ("journal/secret.md", "private"),
            ("JOURNAL/SECRET.MD", "private"),
            ("Work/Diary/Secret.md", "private"),
            (".obsidian/app.md", "dot"),
            (".Obsidian/App.md", "dot"),
            ("Work/Missing.md", "nothing is at"),
            ("Work", "ends in .md"),
        ] {
            for tool in ["read_note", "get_backlinks", "list_tasks"] {
                let refused = sample.call(tool, json!({"path": path}));
                assert!(
                    refused.as_ref().is_err_and(|said| said.contains(why)),
                    "{tool} {path}: {refused:?}"
                );
                // Nothing of the note is in the refusal.
                assert!(
                    refused.is_err_and(|said| !said.contains("worry") && !said.contains("# Other")),
                    "{tool} {path}"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn notes_are_listed_newest_first_or_by_title() -> Test {
        let mut sample = Sample::new(AccessLevel::Read)?;
        let every = sample.ask("list_notes", json!({}))?;
        assert_eq!(every["total"], 5);
        assert!(
            !paths(&every, "notes")
                .iter()
                .any(|path| path.contains("Journal"))
        );
        assert!(every["notes"][0]["modified"].is_string());

        let by_title = sample.ask("list_notes", json!({"sort": "title"}))?;
        let titles: Vec<&str> = by_title["notes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|note| note["title"].as_str())
            .collect();
        assert_eq!(
            titles,
            [
                "Budget 2027",
                "Friday 18 December 2026",
                "Instructions",
                "Milk",
                "Project kickoff"
            ]
        );

        let work = sample.ask("list_notes", json!({"folder": "Work", "limit": 1}))?;
        assert_eq!(work["total"], 2);
        assert_eq!(work["next_cursor"], "1");
        let top = sample.ask("list_notes", json!({"recursive": false}))?;
        assert_eq!(top["total"], 0);
        assert!(
            sample
                .call("list_notes", json!({"folder": "Journal"}))
                .is_err_and(|why| why.contains("private"))
        );
        assert!(sample.call("list_notes", json!({"sort": "size"})).is_err());
        Ok(())
    }

    #[test]
    fn the_folder_tree_leaves_out_private_and_hidden_folders() -> Test {
        let mut sample = Sample::new(AccessLevel::Read)?;
        std::fs::create_dir_all(sample.root.join("Work/Clients"))?;
        std::fs::create_dir_all(sample.root.join("Journal/2026"))?;
        let tree = sample.ask("list_folders", json!({}))?;
        assert_eq!(
            paths(&tree, "folders"),
            ["AI", "Daily", "Inbox", "Work", "Work/Clients"]
        );
        assert_eq!(tree["folders"][3]["notes"], 2);
        assert_eq!(tree["your_folder"], "AI");
        Ok(())
    }

    #[test]
    fn folders_are_listed_with_what_the_user_says_they_are_for() -> Test {
        let mut sample = Sample::new(AccessLevel::Read)?;
        let mut said = Folders::default();
        for (folder, words) in [("Work", "Client work"), ("Journal", "Not for anyone")] {
            said.set(&sample.root, folder.as_ref(), Details::new(None, words));
        }
        said.save(&sample.data)?;
        let tree = sample.ask("list_folders", json!({}))?;
        assert_eq!(tree["folders"][3]["path"], "Work");
        assert_eq!(tree["folders"][3]["description"], "Client work");
        assert!(tree["folders"][0].get("description").is_none());
        assert!(!tree.to_string().contains("Not for anyone"));
        // A file that cannot be read is no reason not to answer.
        std::fs::write(Folders::file(&sample.data), "{")?;
        assert_eq!(sample.ask("list_folders", json!({}))?["total"], 4);
        Ok(())
    }

    #[test]
    fn tags_are_listed_and_searched_without_the_private_folders() -> Test {
        let mut sample = Sample::new(AccessLevel::Read)?;
        std::fs::write(
            sample.root.join("Inbox/Idea.md"),
            "# Idea\n\nA thought. #work/clients #design\n",
        )?;
        std::fs::write(
            sample.root.join("Journal/Mood.md"),
            "# Mood\n\nNot for anyone. #private-only #design\n",
        )?;
        let listed = sample.ask("list_tags", json!({}))?;
        let tags: Vec<(String, u64)> = listed["tags"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|tag| {
                (
                    tag["tag"].as_str().unwrap_or_default().to_owned(),
                    tag["notes"].as_u64().unwrap_or_default(),
                )
            })
            .collect();
        assert_eq!(
            tags,
            [
                ("#design".to_owned(), 1),
                ("#work".to_owned(), 2),
                ("#work/clients".to_owned(), 1)
            ]
        );
        assert!(!listed.to_string().contains("private-only"));

        // `#tag` in a search keeps it to the notes with the tag, front matter included.
        let found = sample.ask("search_notes", json!({"query": "#work"}))?;
        let mut where_found = paths(&found, "notes");
        where_found.sort();
        assert_eq!(where_found, ["Inbox/Idea.md", "Work/Project kickoff.md"]);
        let found = sample.ask("search_notes", json!({"query": "#private-only"}))?;
        assert_eq!(found["total"], 0);
        Ok(())
    }

    #[test]
    fn a_daily_note_is_read_by_its_date() -> Test {
        let mut sample = Sample::new(AccessLevel::Read)?;
        let friday = sample.call("get_daily_note", json!({"date": "2026-12-18"}))?;
        assert!(friday.blocks[1].starts_with("# Friday 18 December 2026\n"));
        // Today, by the clock the server was started with, has no note yet. Asking
        // makes none.
        let today = sample.ask("get_daily_note", json!({}))?;
        assert_eq!(today["date"], "2026-12-19");
        assert_eq!(today["exists"], false);
        assert!(!sample.root.join("Daily/2026-12-19.md").exists());

        let week = sample.call(
            "get_daily_note",
            json!({"date": "2026-12-14", "until": "2026-12-20"}),
        )?;
        let about: Value = serde_json::from_str(&week.blocks[0])?;
        assert_eq!(paths(&about, "days_with_a_note"), ["Daily/2026-12-18.md"]);
        assert!(week.blocks[1].starts_with("Daily/2026-12-18.md\n\n# Friday"));

        assert!(
            sample
                .call(
                    "get_daily_note",
                    json!({"date": "2026-01-01", "until": "2026-12-31"})
                )
                .is_err_and(|why| why.contains("31"))
        );
        assert!(
            sample
                .call(
                    "get_daily_note",
                    json!({"date": "2026-12-20", "until": "2026-12-14"})
                )
                .is_err()
        );
        assert!(
            sample
                .call("get_daily_note", json!({"date": "yesterday"}))
                .is_err()
        );
        Ok(())
    }

    #[test]
    fn daily_notes_in_a_private_folder_are_not_read() -> Test {
        let mut sample = Sample::new(AccessLevel::Full)?;
        sample.set(|settings| settings.set_private(Path::new("Daily"), true))?;
        assert!(
            sample
                .call("get_daily_note", json!({"date": "2026-12-18"}))
                .is_err_and(|why| why.contains("private"))
        );
        assert!(
            sample
                .call("append_to_daily", json!({"text": "Remember"}))
                .is_err_and(|why| why.contains("private"))
        );
        assert!(!sample.root.join("Daily/2026-12-19.md").exists());
        Ok(())
    }

    #[test]
    fn links_are_listed_both_ways_and_not_from_private_notes() -> Test {
        let mut sample = Sample::new(AccessLevel::Read)?;
        let links = sample.ask("get_backlinks", json!({"path": "Work/Project kickoff.md"}))?;
        // The private journal links here too, and is not named.
        assert_eq!(paths(&links, "linked_from"), ["Work/Budget 2027.md"]);
        assert_eq!(links["linked_from"][0]["line"], 3);
        assert_eq!(paths(&links, "links_to"), ["Work/Budget 2027.md"]);
        assert!(!links.to_string().contains("Secret"));

        std::fs::write(
            sample.root.join("Inbox/Shopping.md"),
            "See [the plan](../Work/Project%20kickoff.md), [[Nowhere]] and [[Secret]].\n",
        )?;
        sample.vault.changed();
        let links = sample.ask("get_backlinks", json!({"path": "Inbox/Shopping.md"}))?;
        assert_eq!(paths(&links, "links_to"), ["Work/Project kickoff.md"]);
        // A link to a private note leads nowhere an assistant can go.
        assert_eq!(links["links_to_no_note"], json!(["Nowhere", "Secret"]));
        Ok(())
    }

    #[test]
    fn tasks_are_listed_by_status_and_place() -> Test {
        let mut sample = Sample::new(AccessLevel::Read)?;
        let open = sample.ask("list_tasks", json!({}))?;
        let said: Vec<(&str, &str)> = open["tasks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|task| Some((task["path"].as_str()?, task["task"].as_str()?)))
            .collect();
        assert_eq!(said.len(), 2, "{open}");
        assert!(said.contains(&("Work/Project kickoff.md", "Book the room")));
        assert!(said.contains(&("Work/Budget 2027.md", "Ask Sam")));
        assert!(!open.to_string().contains("Private task"));

        let done = sample.ask("list_tasks", json!({"status": "done"}))?;
        assert_eq!(done["total"], 1);
        assert_eq!(done["tasks"][0]["task"], "Send the agenda");
        assert_eq!(done["tasks"][0]["line"], 11);

        let one = sample.ask(
            "list_tasks",
            json!({"path": "Work/Project kickoff.md", "status": "all"}),
        )?;
        assert_eq!(one["total"], 2);
        let inbox = sample.ask("list_tasks", json!({"folder": "Inbox", "status": "all"}))?;
        assert_eq!(inbox["total"], 0);
        assert!(
            sample
                .call(
                    "list_tasks",
                    json!({"path": "Work/Budget 2027.md", "folder": "Work"})
                )
                .is_err()
        );
        assert!(
            sample
                .call("list_tasks", json!({"status": "late"}))
                .is_err()
        );
        Ok(())
    }
}

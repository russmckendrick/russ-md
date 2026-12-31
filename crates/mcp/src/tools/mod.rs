//! The tools the server offers (the plan, section 3.10).
//!
//! Each tool is a plain function from the notes folder and the arguments to a reply or a
//! refusal. Nothing here knows about the protocol; `server` turns a reply into a result
//! and a refusal into an error the assistant can read. What is common to all of them is
//! here: the list of tools with the level each needs, the check of that level on every
//! call, and the shapes of arguments and pages.

mod add;
mod edit;
mod read;

use std::path::Path;

use russmd_core::access::{AccessLevel, Refused};
use russmd_core::activity::{self, Change, Entry};
use russmd_core::dates::{self, LocalTime};
use russmd_core::history::{self, By};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::vault::{Open, State, Vault};

/// What a tool hands back: one or more pieces of text. The first is JSON that says what
/// was found or done; a note's own text follows as it is, not wrapped in JSON.
#[derive(Debug, Default, PartialEq)]
pub struct Reply {
    pub blocks: Vec<String>,
}

impl Reply {
    pub fn json(value: Value) -> Reply {
        Reply {
            blocks: vec![pretty(&value)],
        }
    }

    pub fn and_text(mut self, text: impl Into<String>) -> Reply {
        self.blocks.push(text.into());
        self
    }
}

fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string())
}

/// A tool's answer, or the reason it did nothing, worded for the assistant.
pub type Outcome = Result<Reply, String>;

/// One tool: what it is called, what it needs and what to tell an assistant about it.
pub struct Spec {
    pub name: &'static str,
    /// A name for showing to a person.
    pub title: &'static str,
    /// The access level it needs.
    pub level: AccessLevel,
    pub description: &'static str,
    /// The JSON Schema of its arguments.
    pub schema: fn() -> Value,
    run: fn(&mut Vault, Value, &str) -> Outcome,
    /// Whether calling it again with the same arguments changes nothing more.
    pub idempotent: bool,
}

impl Spec {
    /// Whether the tool only reads. Every tool at the first level does, and no other.
    pub fn read_only(&self) -> bool {
        self.level == AccessLevel::Read
    }
}

/// Every tool, in the order an assistant is shown them.
pub fn all() -> &'static [Spec] {
    &[
        Spec {
            name: "search_notes",
            title: "Search notes",
            level: AccessLevel::Read,
            description: "Search the text and titles of the user's notes. Every word given must \
                          be in a note for it to match; put a phrase in double quotes to keep it \
                          together and exactly as written. Other forms of a word match too: \
                          invoices finds invoice. A word that is in no note is taken for a \
                          misspelling, and \"instead\" says what was searched for in its place. \
                          A word written as a tag, #work, matches only the notes with \
                          that tag or one nested under it, such as #work/clients. \
                          changed:today, changed:week, changed:month or changed:2026-12 \
                          matches only the notes changed then. in:Work or \
                          in:\"Big Project\" matches only the notes in a folder of that name \
                          or in one inside it. todo:open and todo:done match only the notes \
                          with such a todo, and list them when no word is given. A - before \
                          any of these, or before a word or a phrase, leaves out the notes it \
                          would match: budget -draft -#work. Notes whose \
                          title matches come first, then the most recently changed. Returns \
                          paths, titles and the matching lines, a page at a time. Can be limited \
                          to a folder and to a range of dates. Web pages the user has saved to \
                          Links are searched too and come last; those have a \"link\", the \
                          address of the page.",
            schema: read::search_schema,
            run: read::search_notes,
            idempotent: true,
        },
        Spec {
            name: "read_note",
            title: "Read a note",
            level: AccessLevel::Read,
            description: "Read a note's text: all of it, a range of lines, or the section under \
                          one heading. A long note comes a part at a time. The reply gives the \
                          note's version, which replace_text asks for, and for a saved web \
                          page its address, as \"link\".",
            schema: read::read_schema,
            run: read::read_note,
            idempotent: true,
        },
        Spec {
            name: "list_notes",
            title: "List notes",
            level: AccessLevel::Read,
            description: "List notes with their titles and the date each was last changed: every \
                          note, or those in one folder. The most recently changed come first \
                          unless sorted by title. Web pages the user has saved are listed only \
                          when the folder is the one they are kept in, or a collection in it.",
            schema: read::list_notes_schema,
            run: read::list_notes,
            idempotent: true,
        },
        Spec {
            name: "list_folders",
            title: "List folders",
            level: AccessLevel::Read,
            description: "List every folder in the notes folder, with how many notes each holds and, \
                          where the user has written one, a description of what it is for. A \
                          folder with \"links\" holds web pages the user has saved, and the \
                          folders in it are their collections.",
            schema: read::list_folders_schema,
            run: read::list_folders,
            idempotent: true,
        },
        Spec {
            name: "list_tags",
            title: "List tags",
            level: AccessLevel::Read,
            description: "List the tags the user's notes have, written as #tag in a note or under \
                          tags in its front matter, with how many notes have each, and how many \
                          saved web pages, as \"links\". A nested tag, \
                          #work/clients, also counts for the tag above it. Use search_notes with \
                          a tag to find its notes.",
            schema: read::list_tags_schema,
            run: read::list_tags,
            idempotent: true,
        },
        Spec {
            name: "get_daily_note",
            title: "Read a daily note",
            level: AccessLevel::Read,
            description: "Read the daily note for a date (today when none is given), or the \
                          daily notes for a range of days.",
            schema: read::daily_schema,
            run: read::get_daily_note,
            idempotent: true,
        },
        Spec {
            name: "get_backlinks",
            title: "Links to and from a note",
            level: AccessLevel::Read,
            description: "List the notes that link to a note, with the line each link is on, and \
                          the notes it links to.",
            schema: read::backlinks_schema,
            run: read::get_backlinks,
            idempotent: true,
        },
        Spec {
            name: "list_tasks",
            title: "List todos",
            level: AccessLevel::Read,
            description: "List checkbox items (\"- [ ]\" and \"- [x]\"): open ones, done ones or \
                          both, in one note, in one folder or everywhere. An item written \
                          with a day it is due, such as due:2026-12-28, has it as \"due\". \
                          Each has the column it is in on the user's board as \"column\".",
            schema: read::tasks_schema,
            run: read::list_tasks,
            idempotent: true,
        },
        Spec {
            name: "append_to_daily",
            title: "Add to today's note",
            level: AccessLevel::Add,
            description: "Add an entry to today's daily note, making the note if there is none. \
                          The entry is headed with the time and your name. Use it for things the \
                          user asks you to remember or note down.",
            schema: add::daily_schema,
            run: add::append_to_daily,
            idempotent: false,
        },
        Spec {
            name: "add_todo",
            title: "Add a todo",
            level: AccessLevel::Add,
            description: "Add one todo to the Todo section of today's daily note, making the note \
                          if there is none, with the day it is due if there is one. Use it for \
                          things the user asks to be reminded of or has to do.",
            schema: add::todo_schema,
            run: add::add_todo,
            idempotent: false,
        },
        Spec {
            name: "save_link",
            title: "Save a web page to Links",
            level: AccessLevel::Add,
            description: "Save the address of a web page to the user's Links, with a title, a \
                          note about it and tags if you have them. The page itself is not \
                          fetched, so give its title when you know it. Goes in a collection, \
                          which is a folder in the links folder, when one is named. An address \
                          that is saved already is not saved again.",
            schema: add::link_schema,
            run: add::save_link,
            idempotent: true,
        },
        Spec {
            name: "create_note",
            title: "Create a note",
            level: AccessLevel::Add,
            description: "Create a new note with a title and text, in a named folder or, when \
                          none is named, in your own folder. A note is never replaced: if the \
                          name is taken, a number is added to it. The reply gives the path.",
            schema: add::create_schema,
            run: add::create_note,
            idempotent: false,
        },
        Spec {
            name: "append_to_note",
            title: "Add to a note",
            level: AccessLevel::Add,
            description: "Add text to the end of a note, or to the end of the section under one \
                          heading. Nothing already in the note is changed.",
            schema: add::append_schema,
            run: add::append_to_note,
            idempotent: false,
        },
        Spec {
            name: "replace_text",
            title: "Replace text in a note",
            level: AccessLevel::Full,
            description: "Replace one exact passage of a note with another. The passage must be \
                          in the note exactly once, and the note must not have changed since you \
                          read it: pass the version read_note gave. Set preview to see the change \
                          without making it. Front matter cannot be changed.",
            schema: edit::replace_schema,
            run: edit::replace_text,
            idempotent: false,
        },
        Spec {
            name: "set_task",
            title: "Tick, untick or move a todo",
            level: AccessLevel::Full,
            description: "Tick or untick one checkbox item in a note, or put it in another column \
                          of the user's board of todos, such as Doing. Name the item by its text, \
                          as list_tasks gives it.",
            schema: edit::task_schema,
            run: edit::set_task,
            idempotent: true,
        },
        Spec {
            name: "move_note",
            title: "Move or rename a note",
            level: AccessLevel::Full,
            description: "Move a note into another folder, give it a new title, or both. A note's \
                          file is named after its title, so a new title renames it. Links to the \
                          note from other notes, and the note's own links and images, are fixed \
                          to match.",
            schema: edit::move_schema,
            run: edit::move_note,
            idempotent: false,
        },
    ]
}

/// The tools the settings allow at this moment: none with access off, and otherwise
/// those the level covers.
pub fn offered(vault: &mut Vault) -> Vec<&'static Spec> {
    match vault.refresh() {
        State::Off(_) => Vec::new(),
        State::On(open) => {
            let level = open.level;
            all()
                .iter()
                .filter(|spec| level.allows(spec.level))
                .collect()
        }
    }
}

/// Calls a tool. `None` when there is no tool of that name. The settings are read again
/// first, and the level is checked here, on every call, whatever the assistant was shown.
pub fn call(vault: &mut Vault, name: &str, arguments: Value, who: &str) -> Option<Outcome> {
    let spec = all().iter().find(|spec| spec.name == name)?;
    let outcome = match vault.refresh() {
        State::Off(why) => Err(why.clone()),
        State::On(open) if !open.level.allows(spec.level) => Err(format!(
            "{name} is not allowed: it needs the access level \"{}\", and the user has set \
             \"{}\". The user can change this in Settings → AI access.",
            spec.level.label(),
            open.level.label()
        )),
        State::On(open) => {
            // Whatever the tool writes, what was there before is kept (the plan, section
            // 3.25). No tool reads what is kept.
            let history = open.history.clone();
            let by = By::Assistant {
                name: who.to_owned(),
                change: change_by(name, &arguments),
            };
            let mut outcome = history::writing(&history, by, || (spec.run)(vault, arguments, who));
            if history.trouble().is_some()
                && let Ok(reply) = &mut outcome
            {
                reply.blocks.push(
                    "The change was made, but the note as it was before could not be kept in \
                     its history. Tell the user what you changed."
                        .to_owned(),
                );
            }
            outcome
        }
    };
    vault.answered();
    Some(outcome)
}

/// What the tool called `name` does to a note, asked for this.
fn change_by(name: &str, asked: &Value) -> Change {
    match name {
        "set_task" if asked.get("column").is_some_and(|column| !column.is_null()) => {
            Change::TaskMoved
        }
        "append_to_daily" => Change::DailyEntry,
        "append_to_note" | "add_todo" => Change::Appended,
        "create_note" | "save_link" => Change::Created,
        "move_note" => Change::Moved,
        "set_task" => Change::TaskSet,
        _ => Change::Replaced,
    }
}

// ----- What the tools share ------------------------------------------------------------------

/// Reads a tool's arguments. A key the tool does not know is refused, so that a
/// misspelt one is not silently ignored.
fn arguments<T: DeserializeOwned>(given: Value) -> Result<T, String> {
    serde_json::from_value(given)
        .map_err(|problem| format!("The arguments were not understood: {problem}."))
}

/// A refusal of a path, worded with the path that was given.
fn refused(given: &str, why: Refused) -> String {
    format!("\"{given}\" was refused: {why}.")
}

/// A path inside the notes folder as an assistant is shown it, with `/` between its parts.
fn shown(rel: &Path) -> String {
    rel.components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

fn date_text(date: dates::Date) -> String {
    dates::daily_stem(date)
}

fn time_text(when: LocalTime) -> String {
    format!(
        "{} {:02}:{:02}",
        date_text(when.date),
        when.hour,
        when.minute
    )
}

/// Reads a date an assistant gave, `2026-12-19`.
fn date(given: &str, what: &str) -> Result<dates::Date, String> {
    dates::parse_daily_stem(given.trim())
        .ok_or_else(|| format!("\"{given}\" is not a date for {what}: write it as 2026-12-19."))
}

/// One page of a list.
struct Page<T> {
    items: Vec<T>,
    /// How many there are in all.
    total: usize,
    /// What to pass as `cursor` for the next page, when there is one.
    next: Option<String>,
}

/// Cuts a page out of a list. `cursor` is where the last page stopped; `limit` is how
/// many are wanted, held between 1 and `most`.
fn page<T>(
    items: Vec<T>,
    cursor: Option<&str>,
    limit: Option<usize>,
    usual: usize,
    most: usize,
) -> Result<Page<T>, String> {
    let start = match cursor {
        None => 0,
        Some(cursor) => cursor.trim().parse::<usize>().map_err(|_| {
            format!("\"{cursor}\" is not a cursor: pass the next_cursor of the page before.")
        })?,
    };
    let limit = limit.unwrap_or(usual).clamp(1, most);
    let total = items.len();
    let items: Vec<T> = items.into_iter().skip(start).take(limit).collect();
    let end = start + items.len();
    Ok(Page {
        next: (end < total).then(|| end.to_string()),
        items,
        total,
    })
}

/// The schema of the two arguments every paged tool takes.
fn paging(usual: usize, most: usize) -> (Value, Value) {
    (
        json!({
            "type": "integer",
            "minimum": 1,
            "maximum": most,
            "description": format!("How many to return. {usual} when not given, {most} at the most."),
        }),
        json!({
            "type": "string",
            "description": "The next_cursor of the page before, to get the page after it.",
        }),
    )
}

/// Adds a change to the activity list. The change has been made by now, so a list that
/// cannot be written does not undo it; the assistant is told, and so is the log.
fn record(
    vault: &Vault,
    who: &str,
    change: Change,
    note: &Path,
    from: Option<&Path>,
) -> Option<String> {
    let entry = Entry {
        at: vault.options.clock.seconds(),
        assistant: who.to_owned(),
        change,
        note: note.to_path_buf(),
        from: from.map(Path::to_path_buf),
    };
    match activity::record(&vault.options.data_dir, &entry) {
        Ok(()) => None,
        Err(problem) => {
            eprintln!("russmd-mcp: {problem}");
            Some(
                "The change was made, but it could not be added to the list of changes the \
                 user sees. Tell the user what you changed."
                    .to_owned(),
            )
        }
    }
}

/// Refuses a change to the user's instructions note.
fn not_instructions(open: &Open, rel: &Path) -> Result<(), String> {
    if open.is_instructions(rel) {
        Err(format!(
            "\"{}\" holds the user's instructions to assistants. Only the user changes it.",
            shown(rel)
        ))
    } else {
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod testing {
    //! A notes folder in a temporary place, with settings beside it, for the tools' tests.

    use std::fs;
    use std::path::{Path, PathBuf};

    use russmd_core::access::AccessLevel;
    use russmd_core::dates::Clock;
    use russmd_core::settings::Settings;
    use serde_json::Value;

    use super::{Outcome, call};
    use crate::vault::{Options, Vault};

    pub type Test = Result<(), Box<dyn std::error::Error>>;

    pub struct Sample {
        _dir: tempfile::TempDir,
        pub root: PathBuf,
        pub data: PathBuf,
        pub outside: PathBuf,
        pub vault: Vault,
    }

    pub const KICKOFF: &str = "---\ntags: [work]\n---\n# Project kickoff\n\nWe start on the 8th. See [[Budget 2027]].\n\n## Actions\n\n- [ ] Book the room\n- [x] Send the agenda\n\n## Notes\n\nNothing yet.\n";

    impl Sample {
        /// A folder with a few notes, a private `Journal`, a hidden folder, and a folder
        /// beside it that is not part of it. Access is on at `level`.
        pub fn new(level: AccessLevel) -> Result<Sample, Box<dyn std::error::Error>> {
            let dir = tempfile::tempdir()?;
            let root = dir.path().join("Notes");
            let data = dir.path().join("data");
            let outside = dir.path().join("Elsewhere");
            for folder in ["Work", "Journal", "Daily", "Inbox", ".obsidian", "AI"] {
                fs::create_dir_all(root.join(folder))?;
            }
            fs::create_dir_all(&outside)?;
            fs::write(root.join("Work/Project kickoff.md"), KICKOFF)?;
            fs::write(
                root.join("Work/Budget 2027.md"),
                "# Budget 2027\r\n\r\nAgreed in the [[Project kickoff]].\r\n\r\n- [ ] Ask Sam\r\n",
            )?;
            fs::write(
                root.join("Daily/2026-12-18.md"),
                "# Friday 18 December 2026\n\n## 09:10\n\nCalled Sam about the budget.\n",
            )?;
            fs::write(root.join("Inbox/Shopping.md"), "Milk\nBread\n")?;
            fs::write(
                root.join("Journal/Secret.md"),
                "# Secret\n\nThe budget is a worry. [[Project kickoff]]\n\n- [ ] Private task\n",
            )?;
            fs::write(root.join(".obsidian/app.md"), "# Hidden budget\n")?;
            fs::write(
                root.join("AI/Instructions.md"),
                "# Instructions\n\nSay which note an answer came from.\n",
            )?;
            fs::write(outside.join("Other.md"), "# Other budget\n")?;

            let mut settings = Settings {
                ai_access: true,
                ai_access_level: level,
                // The settings name another folder; this run is pointed at the sample.
                notes_folder: Some(outside.clone()),
                ..Settings::default()
            };
            settings.set_private(Path::new("Journal"), true);
            settings.save(&data)?;

            let vault = Vault::new(Options {
                data_dir: data.clone(),
                notes: Some(root.clone()),
                clock: Clock::starting_at("2026-12-19T14:32:00").ok_or("clock")?,
            });
            Ok(Sample {
                _dir: dir,
                root,
                data,
                outside,
                vault,
            })
        }

        /// Calls a tool as an assistant called Claude would.
        pub fn call(&mut self, name: &str, arguments: Value) -> Outcome {
            call(&mut self.vault, name, arguments, "Claude")
                .unwrap_or_else(|| Err(format!("no tool called {name}")))
        }

        /// Calls a tool that should answer, and reads its first block as JSON.
        pub fn ask(&mut self, name: &str, arguments: Value) -> Result<Value, String> {
            let reply = self.call(name, arguments)?;
            let first = reply.blocks.first().ok_or("an empty reply")?;
            serde_json::from_str(first).map_err(|problem| problem.to_string())
        }

        pub fn read(&self, rel: &str) -> Result<String, std::io::Error> {
            fs::read_to_string(self.root.join(rel))
        }

        /// Changes the settings as the app would.
        pub fn set(&mut self, change: impl FnOnce(&mut Settings)) -> Test {
            let mut settings = Settings::load(&self.data)?;
            change(&mut settings);
            settings.save(&self.data)?;
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use russmd_core::history::History;
    use serde_json::json;

    use super::testing::{KICKOFF, Sample, Test};
    use super::*;

    #[test]
    fn every_tool_in_the_plan_is_here_once_at_its_level() {
        let listed: Vec<(&str, AccessLevel)> =
            all().iter().map(|spec| (spec.name, spec.level)).collect();
        assert_eq!(
            listed,
            [
                ("search_notes", AccessLevel::Read),
                ("read_note", AccessLevel::Read),
                ("list_notes", AccessLevel::Read),
                ("list_folders", AccessLevel::Read),
                ("list_tags", AccessLevel::Read),
                ("get_daily_note", AccessLevel::Read),
                ("get_backlinks", AccessLevel::Read),
                ("list_tasks", AccessLevel::Read),
                ("append_to_daily", AccessLevel::Add),
                ("add_todo", AccessLevel::Add),
                ("save_link", AccessLevel::Add),
                ("create_note", AccessLevel::Add),
                ("append_to_note", AccessLevel::Add),
                ("replace_text", AccessLevel::Full),
                ("set_task", AccessLevel::Full),
                ("move_note", AccessLevel::Full),
            ]
        );
    }

    #[test]
    fn every_schema_is_an_object_that_takes_no_other_keys() {
        for spec in all() {
            let schema = (spec.schema)();
            assert_eq!(schema["type"], "object", "{}", spec.name);
            assert_eq!(schema["additionalProperties"], false, "{}", spec.name);
            assert!(schema["properties"].is_object(), "{}", spec.name);
            // Whatever is required is described.
            for key in schema["required"].as_array().into_iter().flatten() {
                let key = key.as_str().unwrap_or_default();
                assert!(
                    schema["properties"][key]["description"].is_string(),
                    "{}: {key}",
                    spec.name
                );
            }
        }
    }

    #[test]
    fn only_the_tools_the_level_covers_are_offered() -> Test {
        for (level, count) in [
            (AccessLevel::Read, 8),
            (AccessLevel::Add, 13),
            (AccessLevel::Full, 16),
        ] {
            let mut sample = Sample::new(level)?;
            let offered = offered(&mut sample.vault);
            assert_eq!(offered.len(), count, "{level:?}");
            assert!(offered.iter().all(|spec| level.allows(spec.level)));
        }
        Ok(())
    }

    #[test]
    fn a_tool_above_the_level_is_refused_even_when_called_by_name() -> Test {
        let mut sample = Sample::new(AccessLevel::Read)?;
        for (name, arguments) in [
            ("append_to_daily", json!({"text": "Remember this"})),
            ("create_note", json!({"title": "New", "text": "Text"})),
            (
                "append_to_note",
                json!({"path": "Work/Project kickoff.md", "text": "More"}),
            ),
            (
                "replace_text",
                json!({"path": "Work/Project kickoff.md", "old_text": "8th", "new_text": "9th", "version": "x"}),
            ),
            (
                "set_task",
                json!({"path": "Work/Project kickoff.md", "task": "Book the room", "done": true}),
            ),
            (
                "move_note",
                json!({"path": "Work/Project kickoff.md", "to_folder": "Inbox"}),
            ),
        ] {
            let refused = sample.call(name, arguments);
            assert!(
                refused
                    .as_ref()
                    .is_err_and(|why| why.contains("is not allowed")),
                "{name}: {refused:?}"
            );
        }
        // Nothing was made or changed, and nothing was listed as a change.
        assert_eq!(
            sample.read("Work/Project kickoff.md")?,
            super::testing::KICKOFF
        );
        assert!(!sample.root.join("Daily/2026-12-19.md").exists());
        assert!(!sample.root.join("AI/New.md").exists());
        assert!(activity::recent(&sample.data, 10)?.is_empty());

        // "Read and add" still stops short of changing what is written.
        let mut sample = Sample::new(AccessLevel::Add)?;
        let refused = sample.call(
            "set_task",
            json!({"path": "Work/Project kickoff.md", "task": "Book the room", "done": true}),
        );
        assert!(refused.is_err_and(|why| why.contains("Full editing")));
        Ok(())
    }

    #[test]
    fn a_change_in_settings_is_taken_up_without_a_restart() -> Test {
        let mut sample = Sample::new(AccessLevel::Read)?;
        assert_eq!(offered(&mut sample.vault).len(), 8);
        sample.set(|settings| settings.ai_access_level = AccessLevel::Full)?;
        assert_eq!(offered(&mut sample.vault).len(), 16);

        sample.set(|settings| settings.ai_access = false)?;
        assert!(offered(&mut sample.vault).is_empty());
        let refused = sample.call("list_notes", json!({}));
        assert!(refused.is_err_and(|why| why.contains("turned off")));

        sample.set(|settings| settings.ai_access = true)?;
        assert!(sample.call("list_notes", json!({})).is_ok());
        Ok(())
    }

    #[test]
    fn settings_that_cannot_be_read_mean_no_access() -> Test {
        let mut sample = Sample::new(AccessLevel::Full)?;
        assert!(sample.call("list_notes", json!({})).is_ok());
        std::fs::write(
            russmd_core::settings::file(&sample.data),
            "{\"ai_access\": true, \"ai_access_level\": \"everything\"}",
        )?;
        assert!(offered(&mut sample.vault).is_empty());
        assert!(sample.call("list_notes", json!({})).is_err());
        // And no settings at all is a first run, where access has never been turned on.
        std::fs::remove_file(russmd_core::settings::file(&sample.data))?;
        assert!(offered(&mut sample.vault).is_empty());
        Ok(())
    }

    #[test]
    fn a_folder_made_private_later_disappears_at_once() -> Test {
        let mut sample = Sample::new(AccessLevel::Full)?;
        let before = sample.ask("search_notes", json!({"query": "budget"}))?;
        assert_eq!(before["total"], 3, "{before}");
        sample.set(|settings| settings.set_private(Path::new("Work"), true))?;
        let after = sample.ask("search_notes", json!({"query": "budget"}))?;
        assert_eq!(after["total"], 1, "{after}");
        assert!(
            sample
                .call("read_note", json!({"path": "Work/Budget 2027.md"}))
                .is_err_and(|why| why.contains("private"))
        );
        Ok(())
    }

    #[test]
    fn saved_links_are_not_given_as_notes() -> Test {
        let mut sample = Sample::new(AccessLevel::Full)?;
        fs::create_dir_all(sample.root.join("Links/Money"))?;
        fs::write(
            sample.root.join("Links/Money/Budget.md"),
            "# Budget\n\n[Budget](https://example.com \"example.com\")\n\nA budget to copy.\n",
        )?;
        // A search says which of what it found is one, and it is after the notes.
        let found = sample.ask("search_notes", json!({"query": "budget"}))?;
        assert_eq!(found["total"], 4, "{found}");
        assert_eq!(found["notes"][3]["link"], "https://example.com", "{found}");
        assert!(found["notes"][0]["link"].is_null(), "{found}");
        // Every note does not take them in. Their own folder does.
        let every = sample.ask("list_notes", json!({}))?;
        assert!(!every.to_string().contains("example.com"), "{every}");
        for folder in ["Links", "Links/Money"] {
            let there = sample.ask("list_notes", json!({"folder": folder}))?;
            assert_eq!(there["total"], 1, "{there}");
            assert_eq!(there["notes"][0]["link"], "https://example.com");
        }
        let here = json!({"folder": "Links", "recursive": false});
        assert_eq!(sample.ask("list_notes", here)?["total"], 0);
        let folders = sample.ask("list_folders", json!({}))?;
        let money = json!({"path": "Links/Money", "links": 1});
        assert!(
            folders["folders"]
                .as_array()
                .is_some_and(|all| all.contains(&money)),
            "{folders}"
        );
        let read = sample.call("read_note", json!({"path": "Links/Money/Budget.md"}))?;
        assert!(
            read.blocks[0].contains("\"link\": \"https://example.com\""),
            "{:?}",
            read.blocks
        );
        Ok(())
    }

    /// A collection is made private as a folder is, and nothing then says it is there.
    #[test]
    fn a_private_collection_is_not_seen() -> Test {
        let mut sample = Sample::new(AccessLevel::Full)?;
        fs::create_dir_all(sample.root.join("Links/Money"))?;
        fs::write(
            sample.root.join("Links/Money/Budget.md"),
            "# Budget\n\n[Budget](https://example.com \"example.com\")\n\n#hidden\n",
        )?;
        let settings = russmd_core::settings::Settings {
            ai_private_folders: vec!["Links/Money".into()],
            ..russmd_core::settings::Settings::load(&sample.data)?
        };
        settings.save(&sample.data)?;
        for (tool, given) in [
            ("search_notes", json!({"query": "budget"})),
            ("list_folders", json!({})),
            ("list_tags", json!({})),
            ("list_notes", json!({"folder": "Links"})),
        ] {
            let said = sample.ask(tool, given)?.to_string();
            assert!(!said.contains("example.com"), "{tool}: {said}");
            assert!(!said.contains("Money"), "{tool}: {said}");
            assert!(!said.contains("hidden"), "{tool}: {said}");
        }
        Ok(())
    }

    #[test]
    fn what_an_assistant_changes_is_kept_as_it_was() -> Test {
        let mut sample = Sample::new(AccessLevel::Full)?;
        let history = History::new(&sample.data, &sample.root);
        let kickoff = Path::new("Work/Project kickoff.md");
        sample.ask(
            "set_task",
            json!({"path": "Work/Project kickoff.md", "task": "Book the room", "done": true}),
        )?;
        sample.ask(
            "append_to_note",
            json!({"path": "Work/Project kickoff.md", "text": "More."}),
        )?;
        sample.ask("append_to_daily", json!({"text": "One."}))?;
        sample.ask("append_to_daily", json!({"text": "Two."}))?;
        let versions = history.versions(kickoff)?;
        assert_eq!(versions.len(), 2);
        assert_eq!(history.read(kickoff, &versions[1].id)?, KICKOFF);
        assert_eq!(
            versions[0].by,
            Some(By::Assistant {
                name: "Claude".to_owned(),
                change: Change::Appended
            })
        );
        // The day's note was made, then added to twice.
        assert_eq!(history.versions(Path::new("Daily/2026-12-19.md"))?.len(), 2);

        // A move takes the history along, and a note whose link was changed has its own.
        sample.ask(
            "move_note",
            json!({"path": "Work/Project kickoff.md", "to_folder": "Inbox", "new_title": "Kickoff"}),
        )?;
        assert!(history.versions(kickoff)?.is_empty());
        assert_eq!(history.versions(Path::new("Inbox/Kickoff.md"))?.len(), 3);
        let linking = history.versions(Path::new("Work/Budget 2027.md"))?;
        assert_eq!(linking.len(), 1);
        assert_eq!(linking[0].by, Some(By::Links));
        Ok(())
    }

    #[test]
    fn no_version_is_kept_when_that_is_off_and_no_tool_reaches_them() -> Test {
        let mut sample = Sample::new(AccessLevel::Full)?;
        sample.set(|settings| settings.keep_history = false)?;
        sample.ask(
            "append_to_note",
            json!({"path": "Inbox/Shopping.md", "text": "Tea"}),
        )?;
        let history = History::new(&sample.data, &sample.root);
        assert!(history.versions(Path::new("Inbox/Shopping.md"))?.is_empty());
        assert!(
            all()
                .iter()
                .all(|spec| !spec.name.contains("version") && !spec.name.contains("history"))
        );
        Ok(())
    }

    #[test]
    fn an_assistant_is_told_when_a_version_could_not_be_kept() -> Test {
        let mut sample = Sample::new(AccessLevel::Full)?;
        std::fs::write(sample.data.join("History"), "in the way")?;
        let reply = sample.call(
            "append_to_note",
            json!({"path": "Inbox/Shopping.md", "text": "Tea"}),
        )?;
        assert!(sample.read("Inbox/Shopping.md")?.contains("Tea"));
        assert!(
            reply
                .blocks
                .last()
                .is_some_and(|said| said.contains("could not be kept"))
        );
        Ok(())
    }

    #[test]
    fn an_argument_the_tool_does_not_know_is_refused() -> Test {
        let mut sample = Sample::new(AccessLevel::Full)?;
        let refused = sample.call(
            "read_note",
            json!({"path": "Work/Budget 2027.md", "pth": 1}),
        );
        assert!(refused.is_err_and(|why| why.contains("not understood")));
        let refused = sample.call("read_note", json!({}));
        assert!(refused.is_err_and(|why| why.contains("path")));
        Ok(())
    }

    #[test]
    fn pages_are_cut_where_the_last_one_stopped() -> Result<(), String> {
        let first = page((1..=5).collect(), None, Some(2), 50, 200)?;
        assert_eq!((first.items, first.total), (vec![1, 2], 5));
        assert_eq!(first.next.as_deref(), Some("2"));
        let last = page((1..=5).collect(), Some("4"), Some(2), 50, 200)?;
        assert_eq!((last.items, last.next), (vec![5], None));
        // More than the most is the most, and none is one.
        let capped = page((1..=500).collect::<Vec<_>>(), None, Some(10_000), 50, 200)?;
        assert_eq!(capped.items.len(), 200);
        let one = page((1..=5).collect::<Vec<_>>(), None, Some(0), 50, 200)?;
        assert_eq!(one.items.len(), 1);
        assert!(page(vec![1], Some("next"), None, 50, 200).is_err());
        Ok(())
    }
}

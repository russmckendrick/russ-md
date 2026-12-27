//! Telling an AI client how to start the MCP server (the plan, sections 3.10 and 5.7).
//!
//! Connect in Settings → AI access does one of three things. For Claude Desktop it adds
//! one entry to that app's configuration file, a JSON file the user may have other
//! entries in: the file is read, the entry is merged in, and the result is shown before
//! anything is written ([`connect`] makes the change, [`apply`] writes it, keeping a copy
//! of the file as it was). For Claude Code it runs that program's own command for adding
//! a server ([`Server::claude_code_add`]). For anything else there is a snippet to copy
//! ([`Server::snippet`]).
//!
//! Every function here is told which file to work on. Nothing in this module knows where
//! a client keeps its configuration except [`claude_desktop_config`] and
//! [`claude_code_config`], which the app calls for a real run and which a test or a
//! development run never needs to.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Map, Value, json};

use crate::{Error, Result, lang};

/// The name the server is registered under in a client's configuration.
pub const SERVER_NAME: &str = "russmd";
/// The MCP server's program, which sits beside the app's own.
pub const SERVER_PROGRAM: &str = "russmd-mcp";
/// The key a client's configuration keeps its servers under.
const SERVERS: &str = "mcpServers";
/// How many copies of a client's configuration are kept.
const BACKUPS: usize = 10;

/// Claude Desktop's configuration file, under the given home folder.
pub fn claude_desktop_config(home: &Path) -> PathBuf {
    home.join("Library")
        .join("Application Support")
        .join("Claude")
        .join("claude_desktop_config.json")
}

/// The file Claude Code keeps the servers added at user scope in, under the given home
/// folder. The app only reads it, to say whether the server is connected; changes go
/// through Claude Code's own command.
pub fn claude_code_config(home: &Path) -> PathBuf {
    home.join(".claude.json")
}

/// Where the Claude Code command is likely to be: on the search path as the app sees it,
/// which for an app opened from the Finder is short, and then the places its installers
/// put it.
pub fn find_claude_code(home: &Path, search_path: Option<&str>) -> Option<PathBuf> {
    let on_path = search_path
        .into_iter()
        .flat_map(|path| path.split(':'))
        .filter(|folder| !folder.is_empty())
        .map(PathBuf::from);
    let usual = [
        home.join(".local").join("bin"),
        home.join(".claude").join("local"),
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/usr/local/bin"),
    ];
    on_path
        .chain(usual)
        .map(|folder| folder.join("claude"))
        .find(|program| program.is_file())
}

/// Where the clients the app can connect keep their configuration, and the program that
/// changes Claude Code's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Places {
    /// Claude Desktop's configuration file.
    pub claude_desktop: PathBuf,
    /// The file Claude Code keeps its user-scope servers in. It is only read.
    pub claude_code: PathBuf,
    /// The Claude Code command, if it was found.
    pub claude_code_program: Option<PathBuf>,
}

impl Places {
    /// The real places on this Mac, for the user whose home folder this is.
    pub fn of_this_mac(home: &Path, search_path: Option<&str>) -> Places {
        Places {
            claude_desktop: claude_desktop_config(home),
            claude_code: claude_code_config(home),
            claude_code_program: find_claude_code(home, search_path),
        }
    }

    /// The same layout under a folder that stands in for a home folder, for a test or a
    /// development run. Nothing outside the folder is looked at: the Claude Code command
    /// is the one at `.local/bin/claude` inside it or none, never the one that is
    /// installed, so such a run cannot change the user's own configuration.
    pub fn under(folder: &Path) -> Places {
        let program = folder.join(".local").join("bin").join("claude");
        Places {
            claude_desktop: claude_desktop_config(folder),
            claude_code: claude_code_config(folder),
            claude_code_program: program.is_file().then_some(program),
        }
    }
}

/// Whether Claude Code is on this Mac at all: its command was found, or it has left its
/// file behind.
pub fn claude_code_found(places: &Places) -> bool {
    places.claude_code_program.is_some() || places.claude_code.is_file()
}

/// How a client is to start the server: the program and what to pass it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Server {
    /// The server's program, as a full path. A client does not start it from any
    /// particular folder, so a relative path would not be found.
    pub command: PathBuf,
    /// What to pass it. Nothing for an installed copy; a development run passes the
    /// folders it was itself started with.
    pub args: Vec<String>,
}

impl Server {
    /// The server beside the app's own program, where the bundle and a build both put
    /// it. `None` when it is not there.
    pub fn beside(app: &Path) -> Option<PathBuf> {
        let program = app.parent()?.join(SERVER_PROGRAM);
        program.is_file().then_some(program)
    }

    /// The entry as a client's JSON configuration holds it.
    pub fn entry(&self) -> Value {
        json!({
            "command": self.command.to_string_lossy(),
            "args": self.args,
        })
    }

    /// A whole configuration holding only this server, for a client the app does not
    /// connect itself: Cursor, VS Code and others read this shape.
    pub fn snippet(&self) -> String {
        pretty(&json!({ SERVERS: { SERVER_NAME: self.entry() } }))
    }

    /// What to pass the Claude Code command to add the server for every project of the
    /// user's (`claude mcp add`, checked against Claude Code's own help in December 2026).
    pub fn claude_code_add(&self) -> Vec<String> {
        let mut args: Vec<String> = [
            "mcp",
            "add",
            "--scope",
            "user",
            "--transport",
            "stdio",
            SERVER_NAME,
            "--",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        args.push(self.command.to_string_lossy().into_owned());
        args.extend(self.args.iter().cloned());
        args
    }

    /// The same as a line to paste into a terminal.
    pub fn claude_code_line(&self) -> String {
        command_line(&self.claude_code_add())
    }
}

/// The Claude Code command with what is passed to it, as a line to read or to paste
/// into a terminal.
pub fn command_line(args: &[String]) -> String {
    std::iter::once("claude")
        .chain(args.iter().map(String::as_str))
        .map(quoted)
        .collect::<Vec<_>>()
        .join(" ")
}

/// What to pass the Claude Code command to take the server out again.
pub fn claude_code_remove() -> Vec<String> {
    ["mcp", "remove", "--scope", "user", SERVER_NAME]
        .into_iter()
        .map(str::to_owned)
        .collect()
}

/// A word as a shell reads it back unchanged.
fn quoted(word: &str) -> String {
    let plain = !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/' | ':' | '='));
    if plain {
        word.to_owned()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

/// Runs the Claude Code command with what [`Server::claude_code_add`] or
/// [`claude_code_remove`] gave, and returns what it said. It is not run through a shell.
pub fn run_claude_code(program: &Path, args: &[String]) -> Result<String> {
    let ran = Command::new(program)
        .args(args)
        .output()
        .map_err(|error| Error::io(lang::doing::to_run(), program, error))?;
    let said = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_owned();
    if ran.status.success() {
        Ok(said(&ran.stdout))
    } else {
        let mut detail = said(&ran.stderr);
        if detail.is_empty() {
            detail = said(&ran.stdout);
        }
        if detail.is_empty() {
            detail = lang::assistants::it_ended_with(ran.status);
        }
        Err(Error::io(
            lang::doing::to_run(),
            program,
            std::io::Error::other(detail),
        ))
    }
}

/// Whether a client is set up to start the server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// The client is not on this Mac: the folder its configuration lives in is not there.
    Absent,
    /// The client is here and has no entry for the server.
    NotConnected,
    /// The client starts this copy of the server, as this run would have it started.
    Connected,
    /// The client has an entry, and it starts something else: a copy that was moved or
    /// removed, or one started another way. Connecting again repairs it.
    Elsewhere { command: String },
    /// The configuration is there and could not be read as one.
    Unreadable(String),
}

/// Reads a client's configuration and says whether it starts `server`.
pub fn state(config: &Path, server: &Server) -> State {
    let text = match fs::read_to_string(config) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            let here = config.parent().is_some_and(Path::is_dir);
            return if here {
                State::NotConnected
            } else {
                State::Absent
            };
        }
        Err(error) => return State::Unreadable(error.to_string()),
    };
    let whole = match parse(config, &text) {
        Ok(whole) => whole,
        Err(error) => return State::Unreadable(error.to_string()),
    };
    let Some(entry) = whole
        .get(SERVERS)
        .and_then(Value::as_object)
        .and_then(|servers| servers.get(SERVER_NAME))
    else {
        return State::NotConnected;
    };
    let command = entry.get("command").and_then(Value::as_str).unwrap_or("");
    let args: Vec<&str> = entry
        .get("args")
        .and_then(Value::as_array)
        .map(|args| args.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    if Path::new(command) == server.command && args == server.args {
        State::Connected
    } else {
        State::Elsewhere {
            command: command.to_owned(),
        }
    }
}

/// A change to a client's configuration file, worked out and not yet made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    /// The file.
    pub path: PathBuf,
    /// What it holds now. `None` when there is no file yet.
    pub before: Option<String>,
    /// What it will hold.
    pub after: String,
}

/// The change that adds the server to a client's configuration, or puts its entry right.
/// Every other entry and every other key is kept, in the order they were in. A file that
/// is not a JSON object, or whose servers are not one, is refused: nothing is guessed.
pub fn connect(config: &Path, server: &Server) -> Result<Change> {
    let before = read(config)?;
    let mut whole = match &before {
        Some(text) if !text.trim().is_empty() => parse(config, text)?,
        _ => Map::new(),
    };
    let servers = whole
        .entry(SERVERS)
        .or_insert_with(|| Value::Object(Map::new()));
    let Some(servers) = servers.as_object_mut() else {
        return Err(not_understood(
            config,
            lang::assistants::mcpservers_is_not_an_object(),
        ));
    };
    servers.insert(SERVER_NAME.to_owned(), server.entry());
    Ok(Change {
        path: config.to_path_buf(),
        before,
        after: pretty(&Value::Object(whole)),
    })
}

/// The change that takes the server out of a client's configuration. `None` when it is
/// not in it, which leaves nothing to do.
pub fn disconnect(config: &Path) -> Result<Option<Change>> {
    let Some(before) = read(config)? else {
        return Ok(None);
    };
    if before.trim().is_empty() {
        return Ok(None);
    }
    let mut whole = parse(config, &before)?;
    let removed = whole
        .get_mut(SERVERS)
        .and_then(Value::as_object_mut)
        // Not `remove`, which would move the last entry into its place.
        .and_then(|servers| servers.shift_remove(SERVER_NAME));
    if removed.is_none() {
        return Ok(None);
    }
    Ok(Some(Change {
        path: config.to_path_buf(),
        before: Some(before),
        after: pretty(&Value::Object(whole)),
    }))
}

/// Makes a change: keeps a copy of the file as it is in `backups`, named with `stamp`
/// (a date and time), then writes the new contents in one step. Returns where the copy
/// is, if there was a file to copy.
///
/// The change is refused if the file no longer holds what it held when the change was
/// worked out, so that an edit made in between, by the client or by hand, is never lost.
pub fn apply(change: &Change, backups: &Path, stamp: &str) -> Result<Option<PathBuf>> {
    if read(&change.path)? != change.before {
        return Err(Error::io(
            lang::doing::to_change(),
            &change.path,
            std::io::Error::other(lang::assistants::the_file_changed_after_it_was()),
        ));
    }
    let backup = match &change.before {
        Some(before) => {
            fs::create_dir_all(backups)
                .map_err(|error| Error::io(lang::doing::to_create(), backups, error))?;
            let stem = change
                .path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("configuration");
            let copy = backups.join(format!("{stem}-{stamp}.json"));
            crate::fs::write_atomic(&copy, before.as_bytes())?;
            prune(backups, stem);
            Some(copy)
        }
        None => None,
    };
    if let Some(parent) = change.path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| Error::io(lang::doing::to_create(), parent, error))?;
    }
    crate::fs::write_atomic(&change.path, change.after.as_bytes())?;
    Ok(backup)
}

/// Keeps the latest copies of one file and removes the rest. The names sort by their
/// date. A copy that cannot be removed is left; it is only tidying.
fn prune(backups: &Path, stem: &str) {
    let Ok(listed) = fs::read_dir(backups) else {
        return;
    };
    let prefix = format!("{stem}-");
    let mut copies: Vec<PathBuf> = listed
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(&prefix) && name.ends_with(".json"))
        })
        .collect();
    copies.sort();
    let extra = copies.len().saturating_sub(BACKUPS);
    for old in copies.into_iter().take(extra) {
        let _ = fs::remove_file(old);
    }
}

fn read(config: &Path) -> Result<Option<String>> {
    match fs::read_to_string(config) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Error::io(lang::doing::to_read(), config, error)),
    }
}

fn parse(config: &Path, text: &str) -> Result<Map<String, Value>> {
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(whole)) => Ok(whole),
        Ok(_) => Err(not_understood(
            config,
            lang::assistants::it_is_not_a_json_object(),
        )),
        Err(error) => Err(not_understood(config, &error.to_string())),
    }
}

fn not_understood(config: &Path, detail: &str) -> Error {
    Error::Format {
        what: lang::assistants::the_configuration_file(),
        path: config.to_path_buf(),
        detail: detail.to_owned(),
    }
}

fn pretty(value: &Value) -> String {
    // A value built from strings and maps of strings always serialises.
    let mut text = serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string());
    text.push('\n');
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A configuration as a user might have it: other servers, and settings that have
    /// nothing to do with servers, in an order of their own.
    const EXISTING: &str = r#"{
  "zeta": true,
  "mcpServers": {
    "filesystem": {
      "command": "npx",
      "args": ["-y", "@modelcontextprotocol/server-filesystem", "/Users/someone/Desktop"],
      "env": { "TOKEN": "kept as it is" }
    },
    "another": { "command": "/usr/local/bin/another" }
  },
  "alpha": { "nested": [1, 2, 3] }
}
"#;

    fn temporary() -> Result<tempfile::TempDir> {
        tempfile::tempdir().map_err(|e| Error::io("create", Path::new("a temporary folder"), e))
    }

    fn server() -> Server {
        Server {
            command: PathBuf::from("/Applications/Russ.MD.app/Contents/MacOS/russmd-mcp"),
            args: Vec::new(),
        }
    }

    fn write(path: &Path, text: &str) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| Error::io("create", parent, error))?;
        }
        fs::write(path, text).map_err(|error| Error::io("write", path, error))
    }

    #[test]
    fn a_stand_in_home_never_reaches_the_real_clients() -> Result<()> {
        let dir = temporary()?;
        let places = Places::under(dir.path());
        assert!(places.claude_desktop.starts_with(dir.path()));
        assert!(places.claude_code.starts_with(dir.path()));
        // Whatever is installed on this Mac, the command is not looked for outside.
        assert_eq!(places.claude_code_program, None);
        assert!(!claude_code_found(&places));

        let program = dir.path().join(".local/bin/claude");
        write(&program, "#!/bin/sh\n")?;
        let places = Places::under(dir.path());
        assert_eq!(places.claude_code_program, Some(program));
        assert!(claude_code_found(&places));

        let real = Places::of_this_mac(Path::new("/Users/someone"), None);
        assert_eq!(
            real.claude_desktop,
            Path::new(
                "/Users/someone/Library/Application Support/Claude/claude_desktop_config.json"
            )
        );
        assert_eq!(real.claude_code, Path::new("/Users/someone/.claude.json"));
        Ok(())
    }

    fn read_back(path: &Path) -> Result<String> {
        fs::read_to_string(path).map_err(|error| Error::io("read", path, error))
    }

    fn json(text: &str) -> Result<Value> {
        serde_json::from_str(text).map_err(|error| Error::Format {
            what: "a test's JSON",
            path: PathBuf::new(),
            detail: error.to_string(),
        })
    }

    #[test]
    fn connecting_keeps_every_other_entry_and_their_order() -> Result<()> {
        let dir = temporary()?;
        let config = dir.path().join("Claude/claude_desktop_config.json");
        write(&config, EXISTING)?;
        assert_eq!(state(&config, &server()), State::NotConnected);

        let change = connect(&config, &server())?;
        assert_eq!(change.before.as_deref(), Some(EXISTING));
        // Nothing is written until the change is applied.
        assert_eq!(read_back(&config)?, EXISTING);

        let after = json(&change.after)?;
        let before = json(EXISTING)?;
        assert_eq!(after["zeta"], before["zeta"]);
        assert_eq!(after["alpha"], before["alpha"]);
        assert_eq!(
            after["mcpServers"]["filesystem"],
            before["mcpServers"]["filesystem"]
        );
        assert_eq!(
            after["mcpServers"]["another"],
            before["mcpServers"]["another"]
        );
        assert_eq!(
            after["mcpServers"]["russmd"],
            json(
                r#"{"command": "/Applications/Russ.MD.app/Contents/MacOS/russmd-mcp", "args": []}"#
            )?
        );
        // The keys come back in the order they were in, with the new entry last.
        let order = |value: &Value| -> Vec<String> {
            value
                .as_object()
                .map(|map| map.keys().cloned().collect())
                .unwrap_or_default()
        };
        assert_eq!(order(&after), ["zeta", "mcpServers", "alpha"]);
        assert_eq!(
            order(&after["mcpServers"]),
            ["filesystem", "another", "russmd"]
        );
        Ok(())
    }

    #[test]
    fn applying_writes_the_change_and_keeps_a_copy() -> Result<()> {
        let dir = temporary()?;
        let config = dir.path().join("Claude/claude_desktop_config.json");
        let backups = dir.path().join("data/backups");
        write(&config, EXISTING)?;

        let change = connect(&config, &server())?;
        let copy = apply(&change, &backups, "2026-12-19-143200")?;
        assert_eq!(
            copy,
            Some(backups.join("claude_desktop_config-2026-12-19-143200.json"))
        );
        assert_eq!(
            read_back(&backups.join("claude_desktop_config-2026-12-19-143200.json"))?,
            EXISTING
        );
        assert_eq!(read_back(&config)?, change.after);
        assert_eq!(state(&config, &server()), State::Connected);
        // No temporary file is left beside the client's configuration.
        let left: Vec<_> = fs::read_dir(dir.path().join("Claude"))
            .map_err(|error| Error::io("list", dir.path(), error))?
            .filter_map(|entry| entry.ok().map(|entry| entry.file_name()))
            .collect();
        assert_eq!(left, ["claude_desktop_config.json"]);
        Ok(())
    }

    #[test]
    fn disconnecting_puts_the_configuration_back() -> Result<()> {
        let dir = temporary()?;
        let config = dir.path().join("Claude/claude_desktop_config.json");
        let backups = dir.path().join("backups");
        write(&config, EXISTING)?;
        apply(&connect(&config, &server())?, &backups, "1")?;

        let change = disconnect(&config)?.ok_or_else(|| not_understood(&config, "nothing"))?;
        apply(&change, &backups, "2")?;
        // The same values in the same order as before the server was ever added.
        assert_eq!(json(&read_back(&config)?)?, json(EXISTING)?);
        assert_eq!(read_back(&config)?, pretty(&json(EXISTING)?));
        assert_eq!(state(&config, &server()), State::NotConnected);
        // With nothing of ours left, there is nothing to do.
        assert_eq!(disconnect(&config)?, None);
        Ok(())
    }

    #[test]
    fn disconnecting_from_the_middle_keeps_the_order_of_the_rest() -> Result<()> {
        let dir = temporary()?;
        let config = dir.path().join("c.json");
        write(
            &config,
            r#"{"mcpServers": {"one": {"command": "1"}, "russmd": {"command": "x"}, "two": {"command": "2"}, "three": {"command": "3"}}}"#,
        )?;
        let change = disconnect(&config)?.ok_or_else(|| not_understood(&config, "nothing"))?;
        let after = json(&change.after)?;
        let names: Vec<&String> = after["mcpServers"]
            .as_object()
            .map(|servers| servers.keys().collect())
            .unwrap_or_default();
        assert_eq!(names, ["one", "two", "three"]);
        Ok(())
    }

    #[test]
    fn a_client_with_no_configuration_yet_gets_one() -> Result<()> {
        let dir = temporary()?;
        let config = dir.path().join("Claude/claude_desktop_config.json");
        // The client's folder is not there: it is not on this Mac.
        assert_eq!(state(&config, &server()), State::Absent);
        fs::create_dir_all(dir.path().join("Claude"))
            .map_err(|error| Error::io("create", dir.path(), error))?;
        assert_eq!(state(&config, &server()), State::NotConnected);

        let change = connect(&config, &server())?;
        assert_eq!(change.before, None);
        let copy = apply(&change, &dir.path().join("backups"), "1")?;
        // There was nothing to keep a copy of.
        assert_eq!(copy, None);
        assert!(!dir.path().join("backups").exists());
        assert_eq!(read_back(&config)?, server().snippet());
        assert_eq!(state(&config, &server()), State::Connected);

        // An empty file is a configuration with nothing in it.
        write(&config, "")?;
        assert_eq!(connect(&config, &server())?.after, server().snippet());
        assert_eq!(disconnect(&config)?, None);
        Ok(())
    }

    #[test]
    fn a_configuration_that_cannot_be_understood_is_left_alone() -> Result<()> {
        let dir = temporary()?;
        let config = dir.path().join("c.json");
        for damaged in [
            "{ not json",
            "[1, 2, 3]",
            "\"text\"",
            r#"{"mcpServers": ["a list"]}"#,
        ] {
            write(&config, damaged)?;
            assert!(connect(&config, &server()).is_err(), "{damaged}");
            assert_eq!(read_back(&config)?, damaged);
        }
        write(&config, "{ not json")?;
        assert!(matches!(state(&config, &server()), State::Unreadable(_)));
        assert!(disconnect(&config).is_err());
        Ok(())
    }

    #[test]
    fn a_file_that_changed_in_between_is_not_overwritten() -> Result<()> {
        let dir = temporary()?;
        let config = dir.path().join("c.json");
        write(&config, EXISTING)?;
        let change = connect(&config, &server())?;
        // The client, or the user, saves the file before the change is confirmed.
        let edited = EXISTING.replace("true", "false");
        write(&config, &edited)?;
        assert!(apply(&change, &dir.path().join("backups"), "1").is_err());
        assert_eq!(read_back(&config)?, edited);
        assert!(!dir.path().join("backups").exists());

        // The same for a file that appeared where there was none.
        let fresh = dir.path().join("fresh.json");
        let change = connect(&fresh, &server())?;
        write(&fresh, "{}")?;
        assert!(apply(&change, &dir.path().join("backups"), "1").is_err());
        assert_eq!(read_back(&fresh)?, "{}");
        Ok(())
    }

    #[test]
    fn an_entry_for_another_copy_is_noticed_and_repaired() -> Result<()> {
        let dir = temporary()?;
        let config = dir.path().join("c.json");
        write(
            &config,
            r#"{"mcpServers": {"russmd": {"command": "/old/place/russmd-mcp", "args": [], "env": {"X": "1"}}}}"#,
        )?;
        assert_eq!(
            state(&config, &server()),
            State::Elsewhere {
                command: "/old/place/russmd-mcp".to_owned()
            }
        );
        apply(&connect(&config, &server())?, &dir.path().join("b"), "1")?;
        assert_eq!(state(&config, &server()), State::Connected);

        // Different things passed to the same program are a different entry too.
        let development = Server {
            args: vec!["--data-dir".to_owned(), "/tmp/data".to_owned()],
            ..server()
        };
        assert!(matches!(
            state(&config, &development),
            State::Elsewhere { .. }
        ));
        Ok(())
    }

    #[test]
    fn only_the_latest_copies_are_kept() -> Result<()> {
        let dir = temporary()?;
        let config = dir.path().join("c.json");
        let backups = dir.path().join("backups");
        write(&backups.join("other-file-0.json"), "{}")?;
        for round in 0..(BACKUPS + 4) {
            write(&config, &format!("{{\"round\": {round}}}"))?;
            apply(
                &connect(&config, &server())?,
                &backups,
                &format!("{round:04}"),
            )?;
        }
        let mut kept: Vec<String> = fs::read_dir(&backups)
            .map_err(|error| Error::io("list", &backups, error))?
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            .collect();
        kept.sort();
        assert_eq!(kept.len(), BACKUPS + 1);
        assert_eq!(kept[0], "c-0004.json");
        // A copy of some other file is not this file's to remove.
        assert_eq!(kept[BACKUPS], "other-file-0.json");
        Ok(())
    }

    #[test]
    fn the_snippet_is_a_whole_configuration() -> Result<()> {
        let snippet = Server {
            command: PathBuf::from("/Applications/Russ.MD.app/Contents/MacOS/russmd-mcp"),
            args: vec!["--data-dir".to_owned(), "/tmp/with space".to_owned()],
        }
        .snippet();
        assert_eq!(
            snippet,
            "{\n  \"mcpServers\": {\n    \"russmd\": {\n      \"command\": \"/Applications/Russ.MD.app/Contents/MacOS/russmd-mcp\",\n      \"args\": [\n        \"--data-dir\",\n        \"/tmp/with space\"\n      ]\n    }\n  }\n}\n"
        );
        Ok(())
    }

    #[test]
    fn claude_code_is_asked_in_its_own_words() {
        let development = Server {
            command: PathBuf::from("/Users/some one/russmd-mcp"),
            args: vec!["--notes".to_owned(), "/tmp/it's here".to_owned()],
        };
        assert_eq!(
            server().claude_code_add(),
            [
                "mcp",
                "add",
                "--scope",
                "user",
                "--transport",
                "stdio",
                "russmd",
                "--",
                "/Applications/Russ.MD.app/Contents/MacOS/russmd-mcp",
            ]
        );
        assert_eq!(
            development.claude_code_line(),
            "claude mcp add --scope user --transport stdio russmd -- \
             '/Users/some one/russmd-mcp' --notes '/tmp/it'\\''s here'"
        );
        assert_eq!(
            claude_code_remove(),
            ["mcp", "remove", "--scope", "user", "russmd"]
        );
    }

    #[test]
    fn the_command_is_run_as_given_and_its_failure_is_reported() -> Result<()> {
        use std::os::unix::fs::PermissionsExt;

        let dir = temporary()?;
        // A stand-in for the Claude Code command: it writes down what it was passed.
        let program = dir.path().join("claude");
        let record = dir.path().join("passed");
        write(
            &program,
            &format!(
                "#!/bin/sh\nfor word in \"$@\"; do printf '%s\\n' \"$word\" >> '{}'; done\n\
                 if [ \"$2\" = remove ]; then echo 'No such server' >&2; exit 3; fi\necho Added\n",
                record.display()
            ),
        )?;
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755))
            .map_err(|error| Error::io("change", &program, error))?;

        let server = Server {
            command: PathBuf::from("/tmp/with space/russmd-mcp"),
            args: vec!["--notes".to_owned(), "a; rm -rf b".to_owned()],
        };
        assert_eq!(
            run_claude_code(&program, &server.claude_code_add())?,
            "Added"
        );
        // Each word arrives whole: nothing is read by a shell on the way.
        assert_eq!(
            read_back(&record)?,
            "mcp\nadd\n--scope\nuser\n--transport\nstdio\nrussmd\n--\n/tmp/with space/russmd-mcp\n--notes\na; rm -rf b\n"
        );
        let failed = run_claude_code(&program, &claude_code_remove());
        assert!(
            failed
                .as_ref()
                .is_err_and(|error| error.to_string().contains("No such server")),
            "{failed:?}"
        );
        assert!(run_claude_code(&dir.path().join("missing"), &[]).is_err());
        Ok(())
    }

    #[test]
    fn claude_code_is_looked_for_where_it_is_installed() -> Result<()> {
        let dir = temporary()?;
        let home = dir.path().join("home");
        write(&home.join(".local/bin/claude"), "#!/bin/sh\n")?;
        assert_eq!(
            find_claude_code(&home, None),
            Some(home.join(".local/bin/claude"))
        );
        // The search path comes first.
        let other = dir.path().join("tools");
        write(&other.join("claude"), "#!/bin/sh\n")?;
        let path = format!("/nowhere::{}", other.display());
        assert_eq!(
            find_claude_code(&home, Some(&path)),
            Some(other.join("claude"))
        );
        Ok(())
    }

    #[test]
    fn the_server_is_looked_for_beside_the_app() -> Result<()> {
        let dir = temporary()?;
        let app = dir.path().join("MacOS/russmd");
        write(&app, "")?;
        assert_eq!(Server::beside(&app), None);
        write(&dir.path().join("MacOS/russmd-mcp"), "")?;
        assert_eq!(
            Server::beside(&app),
            Some(dir.path().join("MacOS/russmd-mcp"))
        );
        Ok(())
    }

    #[test]
    fn the_real_locations_are_under_the_home_folder_given() {
        let home = Path::new("/Users/someone");
        assert_eq!(
            claude_desktop_config(home),
            Path::new(
                "/Users/someone/Library/Application Support/Claude/claude_desktop_config.json"
            )
        );
        assert_eq!(
            claude_code_config(home),
            Path::new("/Users/someone/.claude.json")
        );
    }
}

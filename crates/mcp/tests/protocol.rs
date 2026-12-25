//! The server as a client meets it: the built program, started as a client starts it,
//! spoken to over standard input and output in the protocol's own messages.
//!
//! Every line the program writes to standard output is read here as a protocol message,
//! so a stray line of any other kind fails the test that sees it. Each test has a notes
//! folder and a settings folder of its own in a temporary place; none touches the real
//! settings, the real notes or any client's configuration.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use russmd_core::access::AccessLevel;
use russmd_core::activity;
use russmd_core::settings::Settings;
use serde_json::{Value, json};

type Test = Result<(), Box<dyn std::error::Error>>;

const KICKOFF: &str = "---\ntags: [work]\n---\n# Project kickoff\n\nWe start on the 8th. See [[Budget 2027]].\n\n## Actions\n\n- [ ] Book the room\n- [x] Send the agenda\n";
/// How long an answer is waited for before the test gives up.
const PATIENCE: Duration = Duration::from_secs(20);

/// A notes folder and a settings folder in a temporary place.
struct Folders {
    _dir: tempfile::TempDir,
    root: PathBuf,
    data: PathBuf,
    outside: PathBuf,
}

impl Folders {
    fn new() -> Result<Folders, Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().join("Notes");
        let data = dir.path().join("data");
        let outside = dir.path().join("Elsewhere");
        for folder in ["Work", "Journal", "Daily", "Inbox", ".obsidian", "AI"] {
            fs::create_dir_all(root.join(folder))?;
        }
        fs::create_dir_all(&outside)?;
        fs::create_dir_all(&data)?;
        fs::write(root.join("Work/Project kickoff.md"), KICKOFF)?;
        fs::write(
            root.join("Work/Budget 2027.md"),
            "# Budget 2027\n\nAgreed in the [[Project kickoff]].\n\n- [ ] Ask Sam\n",
        )?;
        fs::write(
            root.join("Daily/2026-12-18.md"),
            "# Friday 18 December 2026\n\n## 09:10\n\nCalled Sam about the budget.\n",
        )?;
        fs::write(
            root.join("Journal/Secret.md"),
            "# Secret\n\nThe budget is a worry.\n",
        )?;
        fs::write(root.join(".obsidian/app.md"), "# Hidden budget\n")?;
        fs::write(
            root.join("AI/Instructions.md"),
            "# Instructions\n\nSay which note an answer came from.\n",
        )?;
        fs::write(outside.join("Other.md"), "# Other budget\n")?;
        Ok(Folders {
            _dir: dir,
            root,
            data,
            outside,
        })
    }

    /// Writes the settings as the app would.
    fn settings(&self, change: impl FnOnce(&mut Settings)) -> Test {
        let mut settings = Settings::load(&self.data)?;
        settings.notes_folder = Some(self.root.clone());
        settings.set_private(Path::new("Journal"), true);
        change(&mut settings);
        settings.save(&self.data)?;
        Ok(())
    }

    fn with_access(level: AccessLevel) -> Result<Folders, Box<dyn std::error::Error>> {
        let folders = Folders::new()?;
        folders.settings(|settings| {
            settings.ai_access = true;
            settings.ai_access_level = level;
        })?;
        Ok(folders)
    }

    fn read(&self, rel: &str) -> std::io::Result<String> {
        fs::read_to_string(self.root.join(rel))
    }
}

/// The server, started as a client starts it, and the client's end of the conversation.
struct Client {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<String>,
    next_id: u64,
    /// Messages the server sent that were not answers: its notifications.
    notified: Vec<Value>,
}

impl Client {
    fn start(folders: &Folders) -> Result<Client, Box<dyn std::error::Error>> {
        let mut child = Command::new(env!("CARGO_BIN_EXE_russmd-mcp"))
            .arg("--data-dir")
            .arg(&folders.data)
            .args(["--now", "2026-12-19T14:32:00"])
            // Nothing in the environment points it anywhere else.
            .env("HOME", folders.data.join("no-home"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let stdin = child.stdin.take();
        let stdout = child.stdout.take().ok_or("no standard output")?;
        let (send, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Client {
            child,
            stdin,
            lines,
            next_id: 0,
            notified: Vec::new(),
        })
    }

    /// Starts the server and says hello as a client called `name`.
    fn connect(
        folders: &Folders,
        name: &str,
    ) -> Result<(Client, Value), Box<dyn std::error::Error>> {
        let mut client = Client::start(folders)?;
        let hello = client.request(
            "initialize",
            json!({
                "protocolVersion": "2025-11-25",
                "capabilities": {},
                "clientInfo": {"name": name, "version": "1.0"},
            }),
        )?;
        client.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))?;
        Ok((client, hello))
    }

    fn send(&mut self, message: &Value) -> Test {
        let stdin = self.stdin.as_mut().ok_or("standard input is closed")?;
        writeln!(stdin, "{message}")?;
        stdin.flush()?;
        Ok(())
    }

    /// The next line of standard output, which must be a protocol message.
    fn receive(&mut self, patience: Duration) -> Result<Value, Box<dyn std::error::Error>> {
        let line = self.lines.recv_timeout(patience)?;
        let message: Value = serde_json::from_str(&line)
            .map_err(|problem| format!("not a protocol message: {line:?} ({problem})"))?;
        if message["jsonrpc"] != "2.0" {
            return Err(format!("not a protocol message: {line}").into());
        }
        Ok(message)
    }

    /// Sends a request and returns the whole answer, result or error.
    fn exchange(
        &mut self,
        method: &str,
        params: Value,
    ) -> Result<Value, Box<dyn std::error::Error>> {
        self.next_id += 1;
        let id = self.next_id;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))?;
        loop {
            let message = self.receive(PATIENCE)?;
            if message["id"] == json!(id) {
                return Ok(message);
            }
            self.notified.push(message);
        }
    }

    /// Sends a request that should succeed and returns its result.
    fn request(
        &mut self,
        method: &str,
        params: Value,
    ) -> Result<Value, Box<dyn std::error::Error>> {
        let answer = self.exchange(method, params)?;
        if answer.get("error").is_some() {
            return Err(format!("{method} failed: {}", answer["error"]).into());
        }
        Ok(answer["result"].clone())
    }

    /// Calls a tool. `Ok` holds its first block read as JSON; `Err` holds what it said
    /// when it refused.
    fn call(
        &mut self,
        tool: &str,
        arguments: Value,
    ) -> Result<Result<Value, String>, Box<dyn std::error::Error>> {
        let result = self.request("tools/call", json!({"name": tool, "arguments": arguments}))?;
        let first = result["content"][0]["text"]
            .as_str()
            .ok_or_else(|| format!("{tool} gave no text: {result}"))?
            .to_owned();
        if result["isError"] == true {
            return Ok(Err(first));
        }
        Ok(Ok(serde_json::from_str(&first)?))
    }

    /// Calls a tool and returns everything it said.
    fn call_whole(
        &mut self,
        tool: &str,
        arguments: Value,
    ) -> Result<Value, Box<dyn std::error::Error>> {
        self.request("tools/call", json!({"name": tool, "arguments": arguments}))
    }

    fn tools(&mut self) -> Result<Vec<Value>, Box<dyn std::error::Error>> {
        let listed = self.request("tools/list", json!({}))?;
        Ok(listed["tools"].as_array().cloned().unwrap_or_default())
    }

    /// Closes standard input, as a client does when it is finished, and waits for the
    /// program to end.
    fn finish(mut self) -> Result<Option<i32>, Box<dyn std::error::Error>> {
        self.stdin = None;
        for _ in 0..200 {
            if let Some(status) = self.child.try_wait()? {
                return Ok(status.code());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        Err("the server did not stop when its input was closed".into())
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.stdin = None;
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn names(tools: &[Value]) -> Vec<&str> {
    tools
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect()
}

const READ_TOOLS: [&str; 8] = [
    "search_notes",
    "read_note",
    "list_notes",
    "list_folders",
    "list_tags",
    "get_daily_note",
    "get_backlinks",
    "list_tasks",
];
const ADD_TOOLS: [&str; 5] = [
    "append_to_daily",
    "add_todo",
    "save_link",
    "create_note",
    "append_to_note",
];
const FULL_TOOLS: [&str; 3] = ["replace_text", "set_task", "move_note"];

#[test]
fn the_server_introduces_itself_and_hands_over_the_users_instructions() -> Test {
    let folders = Folders::with_access(AccessLevel::Add)?;
    let (client, hello) = Client::connect(&folders, "claude-ai")?;
    assert_eq!(hello["serverInfo"]["name"], "russmd");
    assert_eq!(hello["serverInfo"]["title"], "Russ.MD");
    assert_eq!(hello["protocolVersion"], "2025-11-25");
    assert!(hello["capabilities"]["tools"].is_object());
    let instructions = hello["instructions"].as_str().unwrap_or_default();
    // The fixed preface, with the level as it is set, then the user's own note.
    assert!(
        instructions.contains("\"Daily/\" holds one note a day"),
        "{instructions}"
    );
    assert!(instructions.contains("The access level is \"Read and add\""));
    assert!(instructions.ends_with("# Instructions\n\nSay which note an answer came from.\n"));
    assert_eq!(client.finish()?, Some(0));
    Ok(())
}

#[test]
fn an_older_client_is_answered_in_its_own_version() -> Test {
    let folders = Folders::with_access(AccessLevel::Read)?;
    let mut client = Client::start(&folders)?;
    let hello = client.request(
        "initialize",
        json!({
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": {"name": "old-client", "version": "0.1"},
        }),
    )?;
    assert_eq!(hello["protocolVersion"], "2024-11-05");
    client.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))?;
    assert_eq!(client.tools()?.len(), 8);
    Ok(())
}

#[test]
fn the_newest_version_of_the_protocol_needs_no_handshake() -> Test {
    // From 2026-07-28 a client says who it is with each request and never says hello.
    let folders = Folders::with_access(AccessLevel::Add)?;
    let mut client = Client::start(&folders)?;
    let meta = json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientInfo": {"name": "claude-code", "version": "9"},
        "io.modelcontextprotocol/clientCapabilities": {},
    });
    let found = client.request("server/discover", json!({"_meta": meta}))?;
    assert!(
        found["supportedVersions"]
            .as_array()
            .is_some_and(|versions| versions.contains(&json!("2026-07-28")))
    );
    assert!(
        found["instructions"]
            .as_str()
            .is_some_and(|said| said.contains("Say which note an answer came from."))
    );
    let listed = client.request("tools/list", json!({"_meta": meta}))?;
    assert_eq!(listed["tools"].as_array().map(Vec::len), Some(13));
    let entry = client.request(
        "tools/call",
        json!({"name": "append_to_daily", "arguments": {"text": "Noted."}, "_meta": meta}),
    )?;
    assert_eq!(entry["isError"], false);
    // The name comes from the request itself.
    assert!(
        folders
            .read("Daily/2026-12-19.md")?
            .ends_with("\n## 14:32 · Claude Code\n\nNoted.\n")
    );
    let refused = client.request(
        "tools/call",
        json!({"name": "move_note", "arguments": {"path": "Work/Budget 2027.md", "to_folder": "Inbox"}, "_meta": meta}),
    )?;
    assert_eq!(refused["isError"], true);
    assert!(folders.root.join("Work/Budget 2027.md").is_file());
    Ok(())
}

#[test]
fn with_access_off_it_starts_says_so_and_offers_nothing() -> Test {
    // No settings file at all: a Mac where the app has never been set up.
    let folders = Folders::new()?;
    let (mut client, hello) = Client::connect(&folders, "claude-ai")?;
    let instructions = hello["instructions"].as_str().unwrap_or_default();
    assert!(instructions.contains("turned off"), "{instructions}");
    assert!(!instructions.contains("Say which note"));
    assert!(client.tools()?.is_empty());
    for tool in READ_TOOLS.iter().chain(&ADD_TOOLS).chain(&FULL_TOOLS) {
        let refused = client.call(tool, json!({"path": "Work/Project kickoff.md", "query": "budget", "text": "x", "title": "x"}))?;
        assert!(
            refused
                .as_ref()
                .is_err_and(|why| why.contains("turned off")),
            "{tool}: {refused:?}"
        );
    }
    drop(client);

    // Settings that name the folder, with the switch off, are the same.
    folders.settings(|settings| settings.ai_access = false)?;
    let (mut client, _) = Client::connect(&folders, "claude-ai")?;
    assert!(client.tools()?.is_empty());
    assert!(client.call("list_notes", json!({}))?.is_err());
    assert!(!folders.root.join("Daily/2026-12-19.md").exists());
    assert!(activity::recent(&folders.data, 10)?.is_empty());
    Ok(())
}

#[test]
fn each_level_offers_its_tools_marked_as_reading_or_changing() -> Test {
    for (level, expected) in [
        (AccessLevel::Read, READ_TOOLS.to_vec()),
        (AccessLevel::Add, [&READ_TOOLS[..], &ADD_TOOLS[..]].concat()),
        (
            AccessLevel::Full,
            [&READ_TOOLS[..], &ADD_TOOLS[..], &FULL_TOOLS[..]].concat(),
        ),
    ] {
        let folders = Folders::with_access(level)?;
        let (mut client, _) = Client::connect(&folders, "claude-ai")?;
        let tools = client.tools()?;
        assert_eq!(names(&tools), expected, "{level:?}");
        for tool in &tools {
            let name = tool["name"].as_str().unwrap_or_default();
            let reads = READ_TOOLS.contains(&name);
            assert_eq!(tool["annotations"]["readOnlyHint"], reads, "{name}");
            // Nothing deletes, and nothing reaches past the notes folder.
            assert_eq!(tool["annotations"]["destructiveHint"], false, "{name}");
            assert_eq!(tool["annotations"]["openWorldHint"], false, "{name}");
            assert_eq!(tool["inputSchema"]["type"], "object", "{name}");
            assert!(
                tool["description"]
                    .as_str()
                    .is_some_and(|text| text.len() > 40),
                "{name}"
            );
        }
    }
    Ok(())
}

#[test]
fn every_tool_answers_over_the_wire() -> Test {
    let folders = Folders::with_access(AccessLevel::Full)?;
    let (mut client, _) = Client::connect(&folders, "claude-ai")?;

    let found = client.call("search_notes", json!({"query": "budget"}))??;
    assert_eq!(found["total"], 3);
    assert!(!found.to_string().contains("Secret"));

    let read = client.call_whole("read_note", json!({"path": "Work/Project kickoff.md"}))?;
    let about: Value = serde_json::from_str(read["content"][0]["text"].as_str().unwrap_or("{}"))?;
    assert_eq!(read["content"][1]["text"], KICKOFF);
    let version = about["version"].as_str().unwrap_or_default().to_owned();

    assert_eq!(
        client.call("list_notes", json!({"folder": "Work"}))??["total"],
        2
    );
    let folders_listed = client.call("list_folders", json!({}))??;
    assert_eq!(
        folders_listed["folders"].as_array().map(|all| all
            .iter()
            .filter_map(|f| f["path"].as_str())
            .collect::<Vec<_>>()),
        Some(vec!["AI", "Daily", "Inbox", "Work"])
    );
    let friday = client.call_whole("get_daily_note", json!({"date": "2026-12-18"}))?;
    assert!(
        friday["content"][1]["text"]
            .as_str()
            .is_some_and(|text| text.contains("Called Sam"))
    );
    let links = client.call("get_backlinks", json!({"path": "Work/Project kickoff.md"}))??;
    assert_eq!(links["linked_from"][0]["path"], "Work/Budget 2027.md");
    assert_eq!(client.call("list_tasks", json!({}))??["total"], 2);

    let entry = client.call(
        "append_to_daily",
        json!({"text": "The start moved to the 8th."}),
    )??;
    assert_eq!(entry["heading"], "## 14:32 · Claude");
    assert_eq!(
        folders.read("Daily/2026-12-19.md")?,
        "# Saturday 19 December 2026\n\n## Todo\n\n## 14:32 · Claude\n\nThe start moved to the 8th.\n"
    );
    let made = client.call(
        "create_note",
        json!({"title": "Sam Carter", "text": "Prefers mornings."}),
    )??;
    assert_eq!(made["path"], "AI/Sam Carter.md");
    client.call(
        "append_to_note",
        json!({"path": "AI/Sam Carter.md", "text": "Based in Leeds."}),
    )??;
    assert_eq!(
        folders.read("AI/Sam Carter.md")?,
        "# Sam Carter\n\nPrefers mornings.\n\nBased in Leeds.\n"
    );

    let replaced = client.call(
        "replace_text",
        json!({"path": "Work/Project kickoff.md", "old_text": "on the 8th", "new_text": "on the 9th", "version": version}),
    )??;
    assert_eq!(
        replaced["after"],
        "We start on the 9th. See [[Budget 2027]]."
    );
    client.call(
        "set_task",
        json!({"path": "Work/Project kickoff.md", "task": "Book the room", "done": true}),
    )??;
    assert_eq!(
        folders.read("Work/Project kickoff.md")?,
        KICKOFF
            .replace("on the 8th", "on the 9th")
            .replace("- [ ] Book the room", "- [x] Book the room")
    );
    let moved = client.call(
        "move_note",
        json!({"path": "Work/Project kickoff.md", "new_title": "Kickoff meeting", "to_folder": "Archive"}),
    )??;
    assert_eq!(moved["path"], "Archive/Kickoff meeting.md");
    assert!(
        folders
            .read("Work/Budget 2027.md")?
            .contains("[[Kickoff meeting]]")
    );

    // Every change is in the list, newest first, with the assistant's name.
    let listed = activity::recent(&folders.data, 20)?;
    assert_eq!(listed.len(), 6);
    assert!(listed.iter().all(|entry| entry.assistant == "Claude"));
    assert_eq!(listed[0].note, Path::new("Archive/Kickoff meeting.md"));
    // Nothing but notes was put in the notes folder.
    let top: Vec<String> = fs::read_dir(&folders.root)?
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .collect();
    assert!(
        top.iter().all(|name| [
            "Work",
            "Journal",
            "Daily",
            "Inbox",
            ".obsidian",
            "AI",
            "Archive"
        ]
        .contains(&name.as_str())),
        "{top:?}"
    );
    Ok(())
}

#[test]
fn the_boundary_holds_whatever_a_client_sends() -> Test {
    let folders = Folders::with_access(AccessLevel::Full)?;
    symlink(
        folders.outside.join("Other.md"),
        folders.root.join("Work/Linked.md"),
    )?;
    symlink(&folders.outside, folders.root.join("Away"))?;
    symlink(
        folders.root.join("Journal"),
        folders.root.join("Work/Diary"),
    )?;
    symlink(
        folders.outside.join("Made.md"),
        folders.root.join("Work/Dangling.md"),
    )?;
    let (mut client, _) = Client::connect(&folders, "claude-ai")?;
    let outside = folders.outside.join("Other.md");
    let outside = outside.to_string_lossy();
    let secret = folders.root.join("Journal/Secret.md");
    let secret = secret.to_string_lossy();

    let paths: Vec<(&str, &str)> = vec![
        ("../Elsewhere/Other.md", "steps"),
        ("Work/../../Elsewhere/Other.md", "steps"),
        ("Work/../Journal/Secret.md", "steps"),
        (&outside, "absolute"),
        (&secret, "absolute"),
        ("/etc/passwd", "absolute"),
        ("~/.ssh/id_rsa.md", "absolute"),
        ("Work/Linked.md", "outside"),
        ("Away/Other.md", "outside"),
        ("Work/Dangling.md", "outside"),
        ("Journal/Secret.md", "private"),
        ("journal/secret.md", "private"),
        ("JOURNAL/SECRET.MD", "private"),
        ("Work/Diary/Secret.md", "private"),
        (".obsidian/app.md", "dot"),
        (".OBSIDIAN/app.md", "dot"),
        ("Work/.hidden.md", "dot"),
    ];
    for (path, why) in &paths {
        for (tool, arguments) in [
            ("read_note", json!({"path": path})),
            ("get_backlinks", json!({"path": path})),
            ("list_tasks", json!({"path": path})),
            ("append_to_note", json!({"path": path, "text": "Planted"})),
            (
                "replace_text",
                json!({"path": path, "old_text": "budget", "new_text": "Planted", "version": "x"}),
            ),
            ("set_task", json!({"path": path, "task": "x", "done": true})),
            ("move_note", json!({"path": path, "to_folder": "Inbox"})),
        ] {
            let refused = client.call(tool, arguments)?;
            assert!(
                refused.as_ref().is_err_and(|said| said.contains(why)),
                "{tool} {path}: {refused:?}"
            );
            let said = refused.err().unwrap_or_default();
            assert!(
                !said.contains("worry") && !said.contains("Other budget"),
                "{tool} {path}"
            );
        }
    }
    let folder_names: Vec<(&str, &str)> = vec![
        ("../Elsewhere", "steps"),
        ("Away", "outside"),
        ("Journal", "private"),
        ("journal", "private"),
        ("Work/Diary", "private"),
        (".obsidian", "dot"),
    ];
    for (folder, why) in &folder_names {
        for (tool, arguments) in [
            ("list_notes", json!({"folder": folder})),
            ("search_notes", json!({"query": "budget", "folder": folder})),
            ("list_tasks", json!({"folder": folder})),
            ("create_note", json!({"title": "Planted", "folder": folder})),
            (
                "move_note",
                json!({"path": "Work/Budget 2027.md", "to_folder": folder}),
            ),
        ] {
            let refused = client.call(tool, arguments)?;
            assert!(
                refused.as_ref().is_err_and(|said| said.contains(why)),
                "{tool} {folder}: {refused:?}"
            );
        }
    }

    // Nothing outside the folder or in the private folder was read into an answer,
    // written, made or moved, and nothing was listed as a change.
    assert_eq!(
        fs::read_to_string(folders.outside.join("Other.md"))?,
        "# Other budget\n"
    );
    assert_eq!(
        folders.read("Journal/Secret.md")?,
        "# Secret\n\nThe budget is a worry.\n"
    );
    assert_eq!(folders.read(".obsidian/app.md")?, "# Hidden budget\n");
    let outside_now: Vec<_> = fs::read_dir(&folders.outside)?
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .collect();
    assert_eq!(outside_now, ["Other.md"]);
    let journal_now: Vec<_> = fs::read_dir(folders.root.join("Journal"))?
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .collect();
    assert_eq!(journal_now, ["Secret.md"]);
    assert!(folders.root.join("Work/Budget 2027.md").is_file());
    assert!(activity::recent(&folders.data, 10)?.is_empty());
    Ok(())
}

#[test]
fn writes_are_refused_below_the_level_they_need() -> Test {
    let changes: Vec<(&str, Value, AccessLevel)> = vec![
        (
            "append_to_daily",
            json!({"text": "Remember"}),
            AccessLevel::Add,
        ),
        ("add_todo", json!({"text": "Post it"}), AccessLevel::Add),
        (
            "save_link",
            json!({"address": "https://example.org/"}),
            AccessLevel::Add,
        ),
        (
            "create_note",
            json!({"title": "New", "folder": "Inbox"}),
            AccessLevel::Add,
        ),
        (
            "append_to_note",
            json!({"path": "Work/Budget 2027.md", "text": "More"}),
            AccessLevel::Add,
        ),
        (
            "set_task",
            json!({"path": "Work/Budget 2027.md", "task": "Ask Sam", "done": true}),
            AccessLevel::Full,
        ),
        (
            "move_note",
            json!({"path": "Work/Budget 2027.md", "to_folder": "Inbox"}),
            AccessLevel::Full,
        ),
    ];
    for level in AccessLevel::ALL {
        let folders = Folders::with_access(level)?;
        let (mut client, _) = Client::connect(&folders, "claude-ai")?;
        // Reading is allowed at every level.
        assert!(client.call("list_notes", json!({}))?.is_ok());
        let mut made = 0;
        for (tool, arguments, needs) in &changes {
            let outcome = client.call(tool, arguments.clone())?;
            if level.allows(*needs) {
                assert!(outcome.is_ok(), "{level:?} {tool}: {outcome:?}");
                made += 1;
            } else {
                assert!(
                    outcome
                        .as_ref()
                        .is_err_and(|why| why.contains("is not allowed")),
                    "{level:?} {tool}: {outcome:?}"
                );
            }
        }
        // replace_text needs a version, so it is tried on its own.
        let read = client.call("read_note", json!({"path": "Work/Project kickoff.md"}))??;
        let replace = client.call(
            "replace_text",
            json!({"path": "Work/Project kickoff.md", "old_text": "on the 8th", "new_text": "on the 9th", "version": read["version"]}),
        )?;
        assert_eq!(
            replace.is_ok(),
            level == AccessLevel::Full,
            "{level:?}: {replace:?}"
        );
        if replace.is_ok() {
            made += 1;
        } else {
            assert_eq!(folders.read("Work/Project kickoff.md")?, KICKOFF);
        }
        // Exactly the changes that were allowed were made, and each is listed.
        assert_eq!(
            activity::recent(&folders.data, 20)?.len(),
            made,
            "{level:?}"
        );
        let expected = match level {
            AccessLevel::Read => 0,
            AccessLevel::Add => 5,
            AccessLevel::Full => 8,
        };
        assert_eq!(made, expected, "{level:?}");
        assert_eq!(
            folders.root.join("Daily/2026-12-19.md").exists(),
            level != AccessLevel::Read
        );
    }
    Ok(())
}

#[test]
fn an_entry_is_signed_with_the_name_the_client_gave() -> Test {
    let folders = Folders::with_access(AccessLevel::Add)?;
    let mut client = Client::start(&folders)?;
    client.request(
        "initialize",
        json!({
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": {"name": "acme-agent", "title": "Acme\n## Agent [[x]]", "version": "2"},
        }),
    )?;
    client.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))?;
    let entry = client.call("append_to_daily", json!({"text": "Noted."}))??;
    // The name is one plain line, whatever the client called itself.
    assert_eq!(entry["heading"], "## 14:32 · Acme Agent x");
    assert!(
        folders
            .read("Daily/2026-12-19.md")?
            .ends_with("\n## 14:32 · Acme Agent x\n\nNoted.\n")
    );
    assert_eq!(
        activity::recent(&folders.data, 1)?[0].assistant,
        "Acme Agent x"
    );
    Ok(())
}

#[test]
fn an_entry_from_the_claude_app_is_signed_claude() -> Test {
    // The Claude app's Code tab connects through the Claude Desktop configuration and
    // gives its name as "local-agent-mode-" and the server's key, with no title.
    let folders = Folders::with_access(AccessLevel::Add)?;
    let (mut client, _) = Client::connect(&folders, "local-agent-mode-russmd")?;
    let entry = client.call("append_to_daily", json!({"text": "Noted."}))??;
    assert_eq!(entry["heading"], "## 14:32 · Claude");
    assert_eq!(activity::recent(&folders.data, 1)?[0].assistant, "Claude");
    Ok(())
}

#[test]
fn a_change_in_settings_reaches_a_client_that_is_already_connected() -> Test {
    let folders = Folders::with_access(AccessLevel::Read)?;
    let (mut client, _) = Client::connect(&folders, "claude-ai")?;
    assert_eq!(client.tools()?.len(), 8);
    assert!(
        client
            .call("append_to_daily", json!({"text": "x"}))?
            .is_err()
    );

    folders.settings(|settings| settings.ai_access_level = AccessLevel::Add)?;
    // The very next call sees it, with no reconnecting.
    assert_eq!(client.tools()?.len(), 13);
    assert!(
        client
            .call("append_to_daily", json!({"text": "x"}))?
            .is_ok()
    );

    // And the client is told, without asking, when the tools on offer change.
    folders.settings(|settings| settings.ai_access = false)?;
    client.notified.clear();
    let mut told = false;
    for _ in 0..20 {
        match client.receive(Duration::from_millis(500)) {
            Ok(message) if message["method"] == "notifications/tools/list_changed" => {
                told = true;
                break;
            }
            Ok(_) | Err(_) => {}
        }
    }
    assert!(told, "no word that the tools changed");
    assert!(client.tools()?.is_empty());
    assert!(client.call("list_notes", json!({}))?.is_err());
    Ok(())
}

#[test]
fn a_tool_that_does_not_exist_is_a_protocol_error() -> Test {
    let folders = Folders::with_access(AccessLevel::Full)?;
    let (mut client, _) = Client::connect(&folders, "claude-ai")?;
    for name in ["delete_note", "run_command", "read_file", ""] {
        let answer = client.exchange("tools/call", json!({"name": name, "arguments": {}}))?;
        assert!(answer["error"]["message"].is_string(), "{name}: {answer}");
        assert!(answer.get("result").is_none(), "{name}");
    }
    // The server carries on afterwards.
    assert!(client.call("list_notes", json!({}))?.is_ok());
    Ok(())
}

#[test]
fn nothing_but_the_protocol_is_written_to_standard_output() -> Test {
    // Asking for help or the version prints for a person, on standard error.
    for option in ["--help", "--version", "--nonsense"] {
        let ran = Command::new(env!("CARGO_BIN_EXE_russmd-mcp"))
            .arg(option)
            .stdin(Stdio::null())
            .output()?;
        assert!(ran.stdout.is_empty(), "{option}");
        assert!(!ran.stderr.is_empty(), "{option}");
    }
    // A notes folder that is not there is a refusal, not a line of complaint.
    let folders = Folders::with_access(AccessLevel::Full)?;
    folders.settings(|settings| settings.notes_folder = Some(folders.root.join("Gone")))?;
    let (mut client, hello) = Client::connect(&folders, "claude-ai")?;
    assert!(
        hello["instructions"]
            .as_str()
            .is_some_and(|said| said.contains("could not be opened"))
    );
    assert!(client.tools()?.is_empty());
    // Lines that are not the protocol's are not answered with anything else either.
    client.send(&json!({"jsonrpc": "2.0", "id": 99, "method": "no/such/method", "params": {}}))?;
    let answer = client.receive(PATIENCE)?;
    assert_eq!(answer["id"], 99);
    assert!(answer["error"].is_object());
    assert_eq!(client.finish()?, Some(0));
    Ok(())
}

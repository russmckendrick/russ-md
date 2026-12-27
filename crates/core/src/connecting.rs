//! Connecting an assistant's own app to the MCP server (the plan, section 3.10): which
//! ones can be connected from here, what doing it would change, and doing it. The app's
//! Settings window and the terminal version's both use it.
//!
//! A change is worked out and shown before it is made: [`propose`] changes nothing, and
//! [`Pending::make`] does what was shown.

use std::path::{Path, PathBuf};

use crate::clients::{self, Places, Server, State};
use crate::{APP_NAME, lang};

/// The folder, in the app's own data folder, that keeps copies of a client's
/// configuration as it was before the app changed it.
const BACKUPS: &str = "backups";

/// A client the app can connect itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Client {
    ClaudeDesktop,
    ClaudeCode,
}

impl Client {
    pub const ALL: [Client; 2] = [Client::ClaudeDesktop, Client::ClaudeCode];

    pub fn name(self) -> &'static str {
        match self {
            Client::ClaudeDesktop => "Claude Desktop",
            Client::ClaudeCode => "Claude Code",
        }
    }

    /// Where its configuration is.
    fn config(self, places: &Places) -> &Path {
        match self {
            Client::ClaudeDesktop => &places.claude_desktop,
            Client::ClaudeCode => &places.claude_code,
        }
    }

    /// Whether it starts the server. With no server to compare with, an entry can still be
    /// seen to be there.
    pub fn state(self, places: &Places, server: Option<&Server>) -> State {
        if self == Client::ClaudeCode && !clients::claude_code_found(places) {
            return State::Absent;
        }
        let nothing = Server {
            command: PathBuf::new(),
            args: Vec::new(),
        };
        clients::state(self.config(places), server.unwrap_or(&nothing))
    }

    /// Whether it can be changed from here. Claude Code is changed with its own command,
    /// which has to be there.
    pub fn can_change(self, places: &Places) -> bool {
        self != Client::ClaudeCode || places.claude_code_program.is_some()
    }
}

/// What confirming a change will do.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Write a client's configuration file.
    Write(clients::Change),
    /// Run Claude Code's own command, once for each list of arguments.
    Run {
        program: PathBuf,
        commands: Vec<Vec<String>>,
    },
}

/// A change to a client that has been worked out and shown, and not yet made.
#[derive(Clone, Debug, PartialEq)]
pub struct Pending {
    pub client: Client,
    /// Connecting, or disconnecting.
    pub connect: bool,
    pub step: Step,
}

/// Works out the change that connects a client, or disconnects it. `None` when there is
/// nothing to change. It reads the client's configuration, and writes nothing.
pub fn propose(
    client: Client,
    connect: bool,
    places: &Places,
    server: Option<&Server>,
) -> Result<Option<Pending>, String> {
    let server = server.ok_or(lang::assistants::the_server_russmd_mcp_is_not())?;
    let config = client.config(places);
    let step = match client {
        Client::ClaudeDesktop if connect => clients::connect(config, server)
            .map(|change| Some(Step::Write(change)))
            .map_err(|problem| problem.to_string())?,
        Client::ClaudeDesktop => clients::disconnect(config)
            .map(|change| change.map(Step::Write))
            .map_err(|problem| problem.to_string())?,
        Client::ClaudeCode => {
            let program = places
                .claude_code_program
                .clone()
                .ok_or(lang::assistants::the_claude_command_was_not_found())?;
            // Claude Code refuses to add a server it already has, and to remove one
            // it has not, so what is run follows what its file says now.
            let there = !matches!(
                clients::state(config, server),
                State::NotConnected | State::Absent
            );
            let mut commands = Vec::new();
            if there {
                commands.push(clients::claude_code_remove());
            }
            if connect {
                commands.push(server.claude_code_add());
            }
            (!commands.is_empty()).then_some(Step::Run { program, commands })
        }
    };
    Ok(step.map(|step| Pending {
        client,
        connect,
        step,
    }))
}

impl Pending {
    /// What will happen, in words.
    pub fn about(&self) -> String {
        let kept = lang::settings::the_rest_of_the_file_is(APP_NAME);
        match &self.step {
            Step::Write(change) if self.connect && change.before.is_some() => {
                lang::settings::this_will_be_merged_into(&kept, change.path.display())
            }
            Step::Write(change) if self.connect => {
                lang::settings::will_be_made(change.path.display())
            }
            Step::Write(change) => lang::settings::the_entry_will_be_taken_out(
                &kept,
                change.path.display(),
                clients::SERVER_NAME,
            ),
            Step::Run { .. } => lang::settings::this_will_be_run().to_owned(),
        }
    }

    /// What will be written or run, if there is something to see.
    pub fn shows(&self, server: &Server) -> Option<String> {
        match &self.step {
            Step::Write(_) => self.connect.then(|| server.snippet().trim_end().to_owned()),
            Step::Run { commands, .. } => {
                let lines = commands
                    .iter()
                    .map(|command| clients::command_line(command));
                Some(lines.collect::<Vec<_>>().join("\n"))
            }
        }
    }

    /// The word on the button that does it.
    pub fn verb(&self) -> &'static str {
        if self.connect {
            lang::settings::connect()
        } else {
            lang::settings::disconnect()
        }
    }

    /// Makes the change, and says what has been done. A copy of a file that it changes is
    /// kept in the app's data folder, with `stamp` in its name.
    pub fn make(&self, data_dir: &Path, stamp: &str) -> Result<String, String> {
        let backup = match &self.step {
            Step::Write(change) => clients::apply(change, &data_dir.join(BACKUPS), stamp)
                .map_err(|problem| problem.to_string())?,
            Step::Run { program, commands } => {
                for command in commands {
                    clients::run_claude_code(program, command)
                        .map_err(|problem| problem.to_string())?;
                }
                None
            }
        };
        Ok(done(self.client, self.connect, backup.as_deref()))
    }
}

/// What is said once a change has been made.
fn done(client: Client, connect: bool, backup: Option<&Path>) -> String {
    let mut said = match (client, connect) {
        (Client::ClaudeDesktop, true) => {
            lang::assistants::connected_quit_claude_desktop_and_open().to_owned()
        }
        (Client::ClaudeDesktop, false) => {
            lang::assistants::disconnected_quit_claude_desktop_and_open().to_owned()
        }
        (Client::ClaudeCode, true) => {
            lang::assistants::connected_claude_code_has_it_from().to_owned()
        }
        (Client::ClaudeCode, false) => lang::assistants::disconnected().to_owned(),
    };
    if let Some(backup) = backup {
        said.push_str(&lang::assistants::the_file_as_it_was_is(backup.display()));
    }
    said
}

#[cfg(test)]
mod tests {
    use super::*;

    type Outcome = std::result::Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn what_is_said_names_the_copy_that_was_kept() {
        assert_eq!(
            done(Client::ClaudeCode, true, None),
            "Connected. Claude Code has it from its next session."
        );
        let said = done(
            Client::ClaudeDesktop,
            true,
            Some(Path::new("/data/backups/claude_desktop_config-2026.json")),
        );
        assert!(said.starts_with("Connected. Quit Claude Desktop"));
        assert!(said.ends_with("is kept at /data/backups/claude_desktop_config-2026.json"));
        assert_eq!(done(Client::ClaudeCode, false, None), "Disconnected.");
    }

    #[test]
    fn each_client_has_its_own_file() {
        let places = Places::under(Path::new("/stand-in"));
        assert_eq!(Client::ClaudeDesktop.config(&places), places.claude_desktop);
        assert_eq!(Client::ClaudeCode.config(&places), places.claude_code);
        assert_eq!(
            Client::ALL.map(Client::name),
            ["Claude Desktop", "Claude Code"]
        );
    }

    #[test]
    fn a_change_is_shown_before_it_is_made() -> Outcome {
        let folder = tempfile::tempdir()?;
        let places = Places::under(folder.path());
        let server = Server {
            command: PathBuf::from("/Applications/Russ.MD.app/Contents/MacOS/russmd-mcp"),
            args: Vec::new(),
        };
        let desktop = Client::ClaudeDesktop;
        if let Some(parent) = places.claude_desktop.parent() {
            std::fs::create_dir_all(parent)?;
        }
        assert_eq!(propose(desktop, false, &places, Some(&server)), Ok(None));
        let pending = propose(desktop, true, &places, Some(&server))?.ok_or("nothing to do")?;
        assert!(
            pending.about().contains("will be made"),
            "{}",
            pending.about()
        );
        assert!(
            pending
                .shows(&server)
                .is_some_and(|text| text.contains("russmd-mcp"))
        );
        // Nothing has been written yet.
        assert_eq!(desktop.state(&places, Some(&server)), State::NotConnected);
        let said = pending.make(folder.path(), "2026")?;
        assert!(said.starts_with("Connected."), "{said}");
        assert_eq!(desktop.state(&places, Some(&server)), State::Connected);
        assert!(propose(desktop, true, &places, None).is_err());
        Ok(())
    }
}
